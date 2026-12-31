//! Orchestrator-group routes and ops for Axis (plan 07 Task 10): the persistent task hopper,
//! the chat context budget, live plan-DAG edits, the GUI-run journal and the activity timeline.
use std::collections::{HashMap, HashSet};
use std::net::SocketAddr;
use std::path::{Component, PathBuf};
use std::sync::Arc;

use axum::extract::{ConnectInfo, Path, Query, State};
use axum::http::HeaderMap;
use axum::routing::{get, post};
use axum::{Json, Router};
use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::Value;
use vox_foundation::protocol::orch_daemon_method;
use vox_orchestrator::hopper::{
    HopperIntake, HopperItemId, IntakeItem, IntakeSource, ItemState, PriorityHint,
};

use crate::gui_ops::dto::orchestrator::{
    ActivityRowDto, ContextBudgetPayload, DeletePlanNodeInput, FinishGuiRunInput, GuiRunRecord,
    HopperTaskDto, InsertPlanNodeInput, LatestPlanSessionForChat, PlanNodeDto,
    SetPlanNodeStatusInput, StartGuiRunInput, UpdatePlanNodeInput,
};
use crate::gui_ops::{api_db, enforce_route, enforce_write_route, require_db};
use crate::http_gateway::GatewayState;
use crate::params::ToolResult;
use crate::server_state::ServerState;
use crate::services::routes::{err, ok};

const HOPPER_SURFACES: &[&str] = &["tasks", "dashboard"];
const CONTROL_PLANE_SURFACES: &[&str] = &["chat", "dashboard", "tasks"];
const MISSION_CONTROL_SURFACES: &[&str] = &["sub-agents", "approvals", "tasks", "dashboard"];
const CONTEXT_SURFACES: &[&str] = &["chat"];
const PLAN_SURFACES: &[&str] = &["chat", "plan"];
const RUNS_SURFACES: &[&str] = &["runs", "models"];
const RUN_SURFACES: &[&str] = &["runs"];
const ACTIVITY_SURFACES: &[&str] = &["activity", "chat"];

/// Most-recent bound on completed items chained into the hopper list: the list is re-polled on
/// every tasks-changed event, so the done read must not grow with all-time history.
const DONE_HISTORY_LIMIT: u32 = 50;
const RUNS_DEFAULT_LIMIT: u32 = 100;
const ACTIVITY_DEFAULT_LIMIT: u32 = 50;
const ACTIVITY_MAX_LIMIT: u32 = 500;

// ─── Hopper ──────────────────────────────────────────────────────────────────

/// The gateway's task hopper: the single shared instance owned by `state.orchestrator`,
/// upgraded to `SqliteHopper` automatically by `attach_db` / `init_db`.
pub(crate) fn hopper_for(state: &ServerState) -> Arc<dyn HopperIntake> {
    state.orchestrator.hopper()
}

fn hopper_queue_reason(item: &IntakeItem) -> Option<String> {
    match &item.state {
        ItemState::Inbox if item.orch_task_id.is_none() => {
            Some("backlog_not_dispatched".to_string())
        }
        ItemState::Inbox => Some("queued".to_string()),
        ItemState::Assigned { .. } => Some("running".to_string()),
        ItemState::Done | ItemState::Cancelled | ItemState::Overridden => None,
    }
}

fn hopper_item_to_dto(item: &IntakeItem) -> HopperTaskDto {
    let agent_id = match &item.state {
        ItemState::Assigned { agent_id } => Some(agent_id.clone()),
        _ => None,
    };
    let remote_node = match &item.source {
        IntakeSource::Mesh { node_id } => Some(node_id.clone()),
        _ => None,
    };
    HopperTaskDto {
        item_id: item.item_id.0.clone(),
        intent: item.intent.clone(),
        priority: item.classified_priority as u8,
        state: item.state.kind().to_string(),
        task_id: vox_orchestrator::orchestrator::dispatch::stable_hash(&item.item_id.0),
        session_id: item.session_id.clone(),
        agent_id,
        remote_node,
        project_id: item.project_id.clone(),
        repository_id: item.repository_id.clone(),
        orch_task_id: item.orch_task_id,
        queue_reason: hopper_queue_reason(item),
    }
}

async fn hopper_list_items(hopper: &dyn HopperIntake) -> Vec<HopperTaskDto> {
    let inbox = hopper.inbox().await;
    let assigned = hopper.assigned().await;
    // Already scoped to `done`/`cancelled` at the SQL layer; this filter is defense-in-depth.
    let terminal: Vec<_> = hopper
        .history_recent_terminal(DONE_HISTORY_LIMIT)
        .await
        .into_iter()
        .filter(|i| matches!(i.state, ItemState::Done | ItemState::Cancelled))
        .collect();
    inbox
        .iter()
        .chain(assigned.iter())
        .chain(terminal.iter())
        .map(hopper_item_to_dto)
        .collect()
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct HopperSubmitParams {
    pub intent: String,
    #[serde(default)]
    pub affinity: Vec<String>,
    #[serde(default)]
    pub session_id: Option<String>,
    /// Optional `TaskPriority` wire value: 0 background, 1 normal, 2 urgent.
    #[serde(default)]
    pub priority: Option<u8>,
    #[serde(default)]
    pub project_id: Option<String>,
    #[serde(default)]
    pub repository_id: Option<String>,
    /// Optional dispatch mode: `"backlog"` (default) or `"run_now"` to enqueue into `AgentFleet`.
    #[serde(default)]
    pub dispatch_mode: Option<String>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct HopperReprioritizeParams {
    pub item_id: String,
    /// `TaskPriority` wire value: 0 background, 1 normal, 2 urgent.
    pub priority: u8,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct HopperRenameParams {
    pub item_id: String,
    #[serde(default)]
    pub intent: Option<String>,
    #[serde(default)]
    pub repository_id: Option<String>,
    #[serde(default)]
    pub clear_repository_id: Option<bool>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct HopperItemParams {
    pub item_id: String,
}

pub async fn hopper_submit(state: &ServerState, p: HopperSubmitParams) -> String {
    if let Err(e) = require_db(state) {
        return ToolResult::<HopperTaskDto>::err(e).to_json();
    }
    let project_id = p
        .project_id
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty());
    let repository_id = p
        .repository_id
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty());
    if p.dispatch_mode.as_deref() == Some("run_now") {
        let eff = if project_id.is_some() || repository_id.is_some() {
            match crate::effective_repo::resolve_effective_repo(
                state,
                project_id.as_deref(),
                repository_id.as_deref(),
                None,
            ) {
                Ok(ctx) => ctx,
                Err(e) => return ToolResult::<HopperTaskDto>::err(e).to_json(),
            }
        } else {
            crate::effective_repo::active_effective_repo(state)
        };
        if eff.access_mode == vox_orchestrator_types::project_capsule::CapsuleRepoMode::ReadOnly {
            return ToolResult::<HopperTaskDto>::err(format!(
                "READ_ONLY_REPO: repository '{}' (project: {:?}) is mounted read_only; hopper run_now dispatch is denied",
                eff.repository_id, eff.project_id
            ))
            .to_json();
        }
    }
    let priority_hint = match p
        .priority
        .map(vox_orchestrator::types::TaskPriority::from_u8)
    {
        Some(vox_orchestrator::types::TaskPriority::Background) => PriorityHint::Background,
        Some(vox_orchestrator::types::TaskPriority::Urgent) => PriorityHint::Urgent,
        Some(vox_orchestrator::types::TaskPriority::Normal) | None => PriorityHint::Normal,
    };
    let session_id = p
        .session_id
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty());
    let item = hopper_for(state)
        .submit_with_scope(
            p.intent,
            p.affinity,
            priority_hint,
            IntakeSource::Developer,
            session_id,
            None,
            project_id,
            repository_id,
        )
        .await;
    if p.dispatch_mode.as_deref() == Some("run_now") {
        return dispatch_hopper_item(state, &item.item_id.0).await;
    }
    ToolResult::ok(hopper_item_to_dto(&item)).to_json()
}

async fn dispatch_hopper_item(state: &ServerState, item_id: &str) -> String {
    let hopper = hopper_for(state);
    let hid = HopperItemId(item_id.to_string());
    let existing = hopper
        .inbox()
        .await
        .into_iter()
        .chain(hopper.assigned().await)
        .find(|i| i.item_id.0 == item_id);
    let Some(item) = existing else {
        return ToolResult::<HopperTaskDto>::err(format!("hopper item not found: {item_id}"))
            .to_json();
    };
    let eff = if item.project_id.is_some() || item.repository_id.is_some() {
        match crate::effective_repo::resolve_effective_repo(
            state,
            item.project_id.as_deref(),
            item.repository_id.as_deref(),
            None,
        ) {
            Ok(ctx) => ctx,
            Err(e) => return ToolResult::<HopperTaskDto>::err(e).to_json(),
        }
    } else {
        crate::effective_repo::active_effective_repo(state)
    };
    if eff.access_mode == vox_orchestrator_types::project_capsule::CapsuleRepoMode::ReadOnly {
        return ToolResult::<HopperTaskDto>::err(format!(
            "READ_ONLY_REPO: repository '{}' (project: {:?}) is mounted read_only; hopper dispatch is denied",
            eff.repository_id, eff.project_id
        ))
        .to_json();
    }
    if matches!(item.state, ItemState::Assigned { .. }) && item.orch_task_id.is_some() {
        return ToolResult::ok(hopper_item_to_dto(&item)).to_json();
    }
    if matches!(
        item.state,
        ItemState::Done | ItemState::Cancelled | ItemState::Overridden
    ) {
        return ToolResult::<HopperTaskDto>::err(format!(
            "cannot dispatch terminal hopper item: {item_id}"
        ))
        .to_json();
    }
    let hints = vox_orchestrator::types::TaskEnqueueHints {
        chat_session_id: item.session_id.clone(),
        project_id: item.project_id.clone().or_else(|| eff.project_id.clone()),
        repository_id: item
            .repository_id
            .clone()
            .or_else(|| Some(eff.repository_id.clone())),
        ..Default::default()
    };
    let task_id = match state
        .orchestrator
        .submit_task_with_agent(
            item.intent.clone(),
            vec![],
            Some(item.classified_priority),
            None,
            None,
            Some(hints),
            item.session_id.clone(),
            None,
        )
        .await
    {
        Ok(tid) => tid,
        Err(e) => {
            return ToolResult::<HopperTaskDto>::err(format!("dispatch failed: {e}")).to_json();
        }
    };
    let linked = match hopper.set_orch_task_id(&hid, Some(task_id.0)).await {
        Ok(it) => it,
        Err(e) => {
            return ToolResult::<HopperTaskDto>::err(format!("failed to link orch_task_id: {e}"))
                .to_json();
        }
    };
    let assigned_label = format!("orch:{}", task_id.0);
    let updated = match hopper.assign(&hid, assigned_label).await {
        Ok(it) => it,
        Err(_) => linked,
    };
    ToolResult::ok(hopper_item_to_dto(&updated)).to_json()
}

/// Promote a backlog hopper item into a live `Orchestrator` `AgentTask` (`TASK-EXEC-02`).
pub async fn hopper_dispatch(state: &ServerState, p: HopperItemParams) -> String {
    if let Err(e) = require_db(state) {
        return ToolResult::<HopperTaskDto>::err(e).to_json();
    }
    dispatch_hopper_item(state, p.item_id.trim()).await
}

pub async fn hopper_rename(state: &ServerState, p: HopperRenameParams) -> String {
    if let Err(e) = require_db(state) {
        return ToolResult::<HopperTaskDto>::err(e).to_json();
    }
    let wants_repo = p.clear_repository_id == Some(true) || p.repository_id.is_some();
    if p.intent.is_none() && !wants_repo {
        return ToolResult::<HopperTaskDto>::err("intent or repository_id update required")
            .to_json();
    }
    let trimmed_intent = match p.intent {
        Some(raw_intent) => {
            let trimmed = raw_intent.trim().to_string();
            if trimmed.is_empty() {
                return ToolResult::<HopperTaskDto>::err("intent must not be empty").to_json();
            }
            Some(trimmed)
        }
        None => None,
    };
    let hopper = hopper_for(state);
    let mut last_item = None;
    let mut prev_intent = None;
    if let Some(trimmed) = trimmed_intent {
        if wants_repo {
            prev_intent = hopper
                .inbox()
                .await
                .into_iter()
                .chain(hopper.assigned().await)
                .find(|i| i.item_id.0 == p.item_id)
                .map(|i| i.intent);
        }
        match hopper
            .rename(&HopperItemId(p.item_id.clone()), trimmed)
            .await
        {
            Ok(item) => last_item = Some(item),
            Err(e) => return ToolResult::<HopperTaskDto>::err(e.to_string()).to_json(),
        }
    }
    if wants_repo {
        let next_repo = if p.clear_repository_id == Some(true) {
            None
        } else {
            p.repository_id
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty())
        };
        match hopper
            .set_repository(&HopperItemId(p.item_id.clone()), next_repo)
            .await
        {
            Ok(item) => last_item = Some(item),
            Err(e) => {
                if let Some(orig) = prev_intent {
                    let _ = hopper.rename(&HopperItemId(p.item_id), orig).await;
                }
                return ToolResult::<HopperTaskDto>::err(e.to_string()).to_json();
            }
        }
    }
    match last_item {
        Some(item) => ToolResult::ok(hopper_item_to_dto(&item)).to_json(),
        None => {
            ToolResult::<HopperTaskDto>::err("intent or repository_id update required").to_json()
        }
    }
}

pub async fn hopper_reopen(state: &ServerState, p: HopperItemParams) -> String {
    if let Err(e) = require_db(state) {
        return ToolResult::<HopperTaskDto>::err(e).to_json();
    }
    match hopper_for(state).reopen(&HopperItemId(p.item_id)).await {
        Ok(item) => ToolResult::ok(hopper_item_to_dto(&item)).to_json(),
        Err(e) => ToolResult::<HopperTaskDto>::err(e.to_string()).to_json(),
    }
}

pub async fn hopper_reprioritize(state: &ServerState, p: HopperReprioritizeParams) -> String {
    if let Err(e) = require_db(state) {
        return ToolResult::<HopperTaskDto>::err(e).to_json();
    }
    let cap = vox_orchestrator::hopper::capability::DeveloperOverrideMint::new().mint(
        "Axis",
        "GUI Reprioritization",
        "gui-override",
    );
    let priority = vox_orchestrator::types::TaskPriority::from_u8(p.priority);
    match hopper_for(state)
        .reprioritize(&HopperItemId(p.item_id), priority, cap)
        .await
    {
        Ok(item) => ToolResult::ok(hopper_item_to_dto(&item)).to_json(),
        Err(e) => ToolResult::<HopperTaskDto>::err(e.to_string()).to_json(),
    }
}

pub async fn hopper_cancel(state: &ServerState, p: HopperItemParams) -> String {
    if let Err(e) = require_db(state) {
        return ToolResult::<HopperTaskDto>::err(e).to_json();
    }
    match hopper_for(state).cancel(&HopperItemId(p.item_id)).await {
        Ok(item) => ToolResult::ok(hopper_item_to_dto(&item)).to_json(),
        Err(e) => ToolResult::<HopperTaskDto>::err(e.to_string()).to_json(),
    }
}

pub async fn hopper_mark_done(state: &ServerState, p: HopperItemParams) -> String {
    if let Err(e) = require_db(state) {
        return ToolResult::<HopperTaskDto>::err(e).to_json();
    }
    match hopper_for(state).complete(&HopperItemId(p.item_id)).await {
        Ok(item) => ToolResult::ok(hopper_item_to_dto(&item)).to_json(),
        Err(e) => ToolResult::<HopperTaskDto>::err(e.to_string()).to_json(),
    }
}

/// GET /api/v2/hopper/list — open (inbox + assigned) items plus the recent done window.
pub async fn get_hopper_list(
    State(gs): State<GatewayState>,
    connect: ConnectInfo<SocketAddr>,
    headers: HeaderMap,
) -> Json<Value> {
    if let Err(e) = enforce_route(&gs, &connect.0, &headers, HOPPER_SURFACES) {
        return e;
    }
    if let Err(e) = api_db(&gs) {
        return e;
    }
    let hopper = hopper_for(gs.server_state());
    ok(hopper_list_items(&*hopper).await)
}

// ─── Context budget ──────────────────────────────────────────────────────────

#[derive(Debug, Deserialize)]
pub struct SessionQuery {
    pub session_id: Option<String>,
}

/// GET /api/v2/orchestrator/context-budget?session_id= — the compaction budget plus the
/// session's latest interaction size. Works without a DB (`used_tokens` is then zero).
pub async fn get_context_budget(
    State(gs): State<GatewayState>,
    connect: ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    Query(q): Query<SessionQuery>,
) -> Json<Value> {
    if let Err(e) = enforce_route(&gs, &connect.0, &headers, CONTEXT_SURFACES) {
        return e;
    }
    let (cfg, _) = crate::chat_tools::chat::conversation::resolve_session_compaction_config(
        gs.server_state(),
        q.session_id.as_deref(),
        None,
    )
    .await;
    let used_tokens = match (q.session_id.as_deref(), gs.server_state().db.as_ref()) {
        (Some(sid), Some(db)) => db.latest_interaction_tokens(sid).await.unwrap_or(0) as usize,
        _ => 0,
    };
    ok(ContextBudgetPayload {
        max_context_tokens: cfg.max_context_tokens,
        reserved_tokens: cfg.reserved_tokens,
        threshold_tokens: cfg.trigger_at(),
        usable_tokens: cfg.usable_budget(),
        strategy: cfg.strategy.to_string(),
        used_tokens,
    })
}

// ─── Plan DAG ────────────────────────────────────────────────────────────────

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum PlanNodeUpsertMode {
    Update,
    Insert,
    Status,
    Delete,
}

/// `update` edits a not-yet-dispatched node's description; `insert` adds a new step;
/// `status` updates a node's lifecycle status; `delete` removes a node row.
#[derive(Debug, Deserialize, JsonSchema)]
pub struct PlanNodeUpsertParams {
    pub mode: PlanNodeUpsertMode,
    #[serde(default)]
    pub update: Option<UpdatePlanNodeInput>,
    #[serde(default)]
    pub insert: Option<InsertPlanNodeInput>,
    #[serde(default)]
    pub status: Option<SetPlanNodeStatusInput>,
    #[serde(default)]
    pub delete: Option<DeletePlanNodeInput>,
}

fn validate_plan_node_status(status: &str) -> Result<&str, String> {
    let trimmed = status.trim();
    match trimmed {
        "pending"
        | "queued"
        | "in_progress"
        | "completed"
        | "failed"
        | "cancelled"
        | "superseded"
        | "blocked_on_approval" => Ok(trimmed),
        _ => Err(format!("invalid plan node status: {trimmed}")),
    }
}

async fn set_plan_node_status_impl(
    db: &vox_db::VoxDb,
    input: SetPlanNodeStatusInput,
) -> Result<(), String> {
    let valid_status = validate_plan_node_status(&input.status)?;
    let rows = db
        .load_plan_nodes_with_status(&input.plan_session_id, input.plan_version)
        .await
        .map_err(|e| e.to_string())?;
    if !rows.iter().any(|r| r.node_id == input.node_id) {
        return Err(format!("plan node {} not found", input.node_id));
    }
    db.set_plan_node_status(
        &input.plan_session_id,
        input.plan_version,
        &input.node_id,
        valid_status,
    )
    .await
    .map_err(|e| e.to_string())
}

async fn delete_plan_node_impl(
    db: &vox_db::VoxDb,
    input: DeletePlanNodeInput,
) -> Result<bool, String> {
    db.delete_plan_node(&input.plan_session_id, input.plan_version, &input.node_id)
        .await
        .map_err(|e| e.to_string())
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct PlanNodesApproveParams {
    pub plan_session_id: String,
}

/// Writes through the same `upsert_plan_node` primitive the orchestrator's plan synthesis uses;
/// `enqueue_runnable_plan_nodes` re-reads the row before dispatch, so the edit takes effect for
/// any node the scheduler hasn't reached yet.
async fn update_plan_node(db: &vox_db::VoxDb, input: UpdatePlanNodeInput) -> Result<(), String> {
    let rows = db
        .load_plan_nodes_with_status(&input.plan_session_id, input.plan_version)
        .await
        .map_err(|e| e.to_string())?;
    let existing = rows
        .iter()
        .find(|r| r.node_id == input.node_id)
        .ok_or_else(|| format!("plan node {} not found", input.node_id))?;
    db.upsert_plan_node(
        &input.plan_session_id,
        input.plan_version,
        &input.node_id,
        &input.description,
        &existing.dependencies_json,
        &existing.execution_policy_json,
        &existing.status,
        existing.workflow_invocation.as_deref(),
    )
    .await
    .map_err(|e| e.to_string())
}

/// A node inserted into a plan that still has `blocked_on_approval` nodes is itself inserted
/// blocked — otherwise the GUI could create a node the scheduler dispatches immediately,
/// bypassing the approval gate.
async fn insert_plan_node(db: &vox_db::VoxDb, input: InsertPlanNodeInput) -> Result<(), String> {
    let deps_json = serde_json::to_string(&input.depends_on).map_err(|e| e.to_string())?;
    let existing = db
        .load_plan_nodes_with_status(&input.plan_session_id, input.plan_version)
        .await
        .map_err(|e| e.to_string())?;
    let status = if existing.iter().any(|r| r.status == "blocked_on_approval") {
        "blocked_on_approval"
    } else {
        "pending"
    };
    db.upsert_plan_node(
        &input.plan_session_id,
        input.plan_version,
        &input.node_id,
        &input.description,
        &deps_json,
        "{}",
        status,
        None,
    )
    .await
    .map_err(|e| e.to_string())
}

pub async fn plan_node_upsert(state: &ServerState, p: PlanNodeUpsertParams) -> String {
    let db = match require_db(state) {
        Ok(db) => db,
        Err(e) => return ToolResult::<()>::err(e).to_json(),
    };
    let result = match (p.mode, p.update, p.insert, p.status, p.delete) {
        (PlanNodeUpsertMode::Update, Some(input), _, _, _) => update_plan_node(db, input).await,
        (PlanNodeUpsertMode::Insert, _, Some(input), _, _) => insert_plan_node(db, input).await,
        (PlanNodeUpsertMode::Status, _, _, Some(input), _) => {
            set_plan_node_status_impl(db, input).await
        }
        (PlanNodeUpsertMode::Delete, _, _, _, Some(input)) => {
            delete_plan_node_impl(db, input).await.map(|_| ())
        }
        (mode, _, _, _, _) => Err(format!("mode {mode:?} requires its matching payload")),
    };
    match result {
        Ok(()) => ToolResult::ok(()).to_json(),
        Err(e) => ToolResult::<()>::err(e).to_json(),
    }
}

/// Update a single plan node's status (validated against allowed lifecycle states).
pub async fn plan_node_status(state: &ServerState, p: SetPlanNodeStatusInput) -> String {
    let db = match require_db(state) {
        Ok(db) => db,
        Err(e) => return ToolResult::<()>::err(e).to_json(),
    };
    match set_plan_node_status_impl(db, p).await {
        Ok(()) => ToolResult::ok(()).to_json(),
        Err(e) => ToolResult::<()>::err(e).to_json(),
    }
}

/// Delete a single plan node row; returns `true` when a row was removed.
pub async fn plan_node_delete(state: &ServerState, p: DeletePlanNodeInput) -> String {
    let db = match require_db(state) {
        Ok(db) => db,
        Err(e) => return ToolResult::<bool>::err(e).to_json(),
    };
    match delete_plan_node_impl(db, p).await {
        Ok(deleted) => ToolResult::ok(deleted).to_json(),
        Err(e) => ToolResult::<bool>::err(e).to_json(),
    }
}

/// Approve every `blocked_on_approval` node in a plan session; returns how many were released.
pub async fn plan_nodes_approve(state: &ServerState, p: PlanNodesApproveParams) -> String {
    let db = match require_db(state) {
        Ok(db) => db,
        Err(e) => return ToolResult::<u64>::err(e).to_json(),
    };
    match db.approve_all_blocked_plan_nodes(&p.plan_session_id).await {
        Ok(n) => ToolResult::ok(n).to_json(),
        Err(e) => ToolResult::<u64>::err(e.to_string()).to_json(),
    }
}

#[derive(Debug, Deserialize)]
pub struct PlanVersionQuery {
    pub version: i64,
}

#[derive(Debug, Deserialize)]
pub struct SessionIdsQuery {
    /// Comma-separated chat session ids.
    pub session_ids: Option<String>,
}

/// GET /api/v2/plan/sessions/{plan_session_id}/nodes?version=
pub async fn get_plan_nodes(
    State(gs): State<GatewayState>,
    connect: ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    Path(plan_session_id): Path<String>,
    Query(q): Query<PlanVersionQuery>,
) -> Json<Value> {
    if let Err(e) = enforce_route(&gs, &connect.0, &headers, PLAN_SURFACES) {
        return e;
    }
    let db = match api_db(&gs) {
        Ok(db) => db,
        Err(e) => return e,
    };
    match db
        .load_plan_nodes_with_status(&plan_session_id, q.version)
        .await
    {
        Ok(rows) => ok(rows.into_iter().map(PlanNodeDto::from).collect::<Vec<_>>()),
        Err(e) => err("db_error", &e.to_string()),
    }
}

/// GET /api/v2/plan/open-task-counts?session_ids=a,b — sessions with no open tasks are absent.
pub async fn get_plan_open_task_counts(
    State(gs): State<GatewayState>,
    connect: ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    Query(q): Query<SessionIdsQuery>,
) -> Json<Value> {
    if let Err(e) = enforce_route(&gs, &connect.0, &headers, PLAN_SURFACES) {
        return e;
    }
    let db = match api_db(&gs) {
        Ok(db) => db,
        Err(e) => return e,
    };
    let ids: Vec<String> = q
        .session_ids
        .as_deref()
        .unwrap_or_default()
        .split(',')
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string)
        .collect();
    match db.open_task_counts_for_sessions(&ids).await {
        Ok(counts) => ok::<HashMap<String, i64>>(counts),
        Err(e) => err("db_error", &e.to_string()),
    }
}

/// GET /api/v2/plan/latest-for-chat/{session_id} — `data: null` when the chat has no plan.
pub async fn get_latest_plan_for_chat(
    State(gs): State<GatewayState>,
    connect: ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    Path(session_id): Path<String>,
) -> Json<Value> {
    if let Err(e) = enforce_route(&gs, &connect.0, &headers, PLAN_SURFACES) {
        return e;
    }
    let db = match api_db(&gs) {
        Ok(db) => db,
        Err(e) => return e,
    };
    let plan_session_id = match db.latest_plan_session_id_for_origin(&session_id).await {
        Ok(Some(id)) => id,
        Ok(None) => return ok(None::<LatestPlanSessionForChat>),
        Err(e) => return err("db_error", &e.to_string()),
    };
    match db.get_plan_session_by_id(&plan_session_id).await {
        Ok(row) => ok(row.map(|row| LatestPlanSessionForChat {
            plan_session_id,
            plan_version: row.current_version,
        })),
        Err(e) => err("db_error", &e.to_string()),
    }
}

// ─── GUI runs ────────────────────────────────────────────────────────────────

fn blank_run(run_id: String, workflow_name: String, status: &str, ts: i64) -> vox_db::AgentRunRow {
    vox_db::AgentRunRow {
        run_id,
        workflow_name,
        command: None,
        repo: None,
        worktree: None,
        model: None,
        status: status.to_string(),
        planned_steps: 1,
        completed_steps: 0,
        cost_usd: 0.0,
        tokens_in: 0,
        tokens_out: 0,
        logs_ref: None,
        artifacts_json: "[]".to_string(),
        approval_ref: None,
        started_at_ms: ts,
        updated_at_ms: ts,
        completed_at_ms: None,
        last_error: None,
    }
}

pub async fn gui_run_start(state: &ServerState, input: StartGuiRunInput) -> String {
    let db = match require_db(state) {
        Ok(db) => db,
        Err(e) => return ToolResult::<()>::err(e).to_json(),
    };
    let ts = chrono::Utc::now().timestamp_millis();
    let row = vox_db::AgentRunRow {
        command: input.command,
        repo: input.repo,
        worktree: input.worktree,
        model: input.model,
        planned_steps: input.planned_steps.unwrap_or(1),
        ..blank_run(input.run_id, input.workflow_name, "running", ts)
    };
    match db.agent_runs_upsert(&row).await {
        Ok(()) => ToolResult::ok(()).to_json(),
        Err(e) => ToolResult::<()>::err(e.to_string()).to_json(),
    }
}

async fn finish_run(db: &vox_db::VoxDb, input: FinishGuiRunInput) -> Result<(), String> {
    let ts = chrono::Utc::now().timestamp_millis();
    let status = if input.success { "completed" } else { "failed" };
    // Preserve start metadata; a run never started gets a minimal fallback row.
    let mut row = match db
        .agent_runs_get(&input.run_id)
        .await
        .map_err(|e| e.to_string())?
    {
        Some(existing) => existing,
        None => vox_db::AgentRunRow {
            planned_steps: input.completed_steps.unwrap_or(0),
            ..blank_run(input.run_id.clone(), input.run_id.clone(), status, ts)
        },
    };
    row.status = status.to_string();
    if let Some(steps) = input.completed_steps {
        row.completed_steps = steps;
    }
    if let Some(cost) = input.cost_usd {
        row.cost_usd = cost;
    }
    if let Some(tin) = input.tokens_in {
        row.tokens_in = tin;
    }
    if let Some(tout) = input.tokens_out {
        row.tokens_out = tout;
    }
    row.updated_at_ms = ts;
    row.completed_at_ms = Some(ts);
    row.last_error = input.error;

    // Best-effort joins against durable correlation data: a missing approval or a not-yet-flushed
    // telemetry event leaves the placeholder value.
    if let Some(tid) = input.task_id.as_deref().filter(|s| !s.trim().is_empty()) {
        if row.approval_ref.is_none()
            && let Some(approval_id) = db.find_approval_id_for_run(tid).await
        {
            row.approval_ref = Some(approval_id);
        }
        if row.cost_usd == 0.0
            && row.tokens_in == 0
            && row.tokens_out == 0
            && let Some((cost, tin, tout)) = db.find_task_root_summary_totals(tid).await
        {
            row.cost_usd = cost;
            row.tokens_in = tin;
            row.tokens_out = tout;
        }
    }
    db.agent_runs_upsert(&row).await.map_err(|e| e.to_string())
}

pub async fn gui_run_finish(state: &ServerState, input: FinishGuiRunInput) -> String {
    let db = match require_db(state) {
        Ok(db) => db,
        Err(e) => return ToolResult::<()>::err(e).to_json(),
    };
    match finish_run(db, input).await {
        Ok(()) => ToolResult::ok(()).to_json(),
        Err(e) => ToolResult::<()>::err(e).to_json(),
    }
}

#[derive(Debug, Deserialize)]
pub struct LimitQuery {
    pub limit: Option<u32>,
    #[serde(default)]
    pub project_id: Option<String>,
    #[serde(default)]
    pub repository_id: Option<String>,
}

fn norm_scope_path(raw: &str) -> std::path::PathBuf {
    let normalized = raw.trim().replace('\\', "/");
    let p = std::path::PathBuf::from(&normalized);
    if let Ok(canon) = std::fs::canonicalize(&p) {
        return canon;
    }
    let mut acc = std::path::PathBuf::new();
    let mut canon_locked = false;
    for comp in p.components() {
        match comp {
            std::path::Component::CurDir => {}
            std::path::Component::ParentDir => {
                acc.pop();
                if !canon_locked {
                    if let Ok(c) = std::fs::canonicalize(&acc) {
                        acc = c;
                    }
                }
            }
            other => {
                acc.push(other.as_os_str());
                if !canon_locked {
                    match std::fs::canonicalize(&acc) {
                        Ok(c) => acc = c,
                        Err(_) => canon_locked = true,
                    }
                }
            }
        }
    }
    acc
}

fn path_within_any_root(candidate: &str, roots: &[std::path::PathBuf]) -> bool {
    let cand = norm_scope_path(candidate);
    roots
        .iter()
        .any(|root| cand == *root || cand.starts_with(root))
}

/// Filter `agent_runs` rows server-side by optional `(project_id, repository_id)` scope.
pub(crate) fn filter_gui_run_rows_by_scope(
    rows: Vec<vox_db::AgentRunRow>,
    workspace_root: Option<&std::path::Path>,
    project_id: Option<&str>,
    repository_id: Option<&str>,
) -> Vec<GuiRunRecord> {
    let pid = project_id.map(str::trim).filter(|s| !s.is_empty());
    let rid = repository_id.map(str::trim).filter(|s| !s.is_empty());
    if pid.is_none() && rid.is_none() {
        return rows.into_iter().map(GuiRunRecord::from).collect();
    }
    let mut allowed_tokens: HashSet<String> = HashSet::new();
    let mut allowed_roots: Vec<std::path::PathBuf> = Vec::new();
    if let Some(p) = pid {
        let user_store = vox_repository::ProjectCapsuleStore::for_user_projects_dir(
            vox_config::paths::dot_vox_user_dir().join("projects"),
        );
        let capsules = match workspace_root {
            Some(ws) => {
                let legacy_store = vox_repository::ProjectCapsuleStore::for_workspace_root(ws);
                crate::effective_repo::load_capsules_from_stores(&user_store, &legacy_store)
                    .unwrap_or_default()
            }
            None => user_store
                .list()
                .ok()
                .unwrap_or_default()
                .into_iter()
                .filter_map(|r| vox_orchestrator::project_coordinator::capsule_from_record(r).ok())
                .collect(),
        };
        let capsule = capsules
            .into_iter()
            .find(|c| c.project_id.0 == p || c.slug == p);
        let Some(cap) = capsule else {
            return Vec::new();
        };
        if let Some(r) = rid {
            let Some(binding) = cap.repo_bindings.iter().find(|b| b.repository_id == r) else {
                return Vec::new();
            };
            allowed_tokens.insert(binding.repository_id.clone());
            let root_s = binding.root_path.to_string_lossy().into_owned();
            if !root_s.trim().is_empty() {
                allowed_tokens.insert(root_s.clone());
                allowed_roots.push(norm_scope_path(&root_s));
            }
        } else {
            allowed_tokens.insert(p.to_string());
            for b in &cap.repo_bindings {
                allowed_tokens.insert(b.repository_id.clone());
                let root_s = b.root_path.to_string_lossy().into_owned();
                if !root_s.trim().is_empty() {
                    allowed_tokens.insert(root_s.clone());
                    allowed_roots.push(norm_scope_path(&root_s));
                }
            }
        }
    } else if let Some(r) = rid {
        allowed_tokens.insert(r.to_string());
    }

    rows.into_iter()
        .filter(|row| {
            let repo_match = row.repo.as_deref().map(str::trim).is_some_and(|r| {
                allowed_tokens.contains(r) || path_within_any_root(r, &allowed_roots)
            });
            let wt_match = row
                .worktree
                .as_deref()
                .map(str::trim)
                .is_some_and(|wt| path_within_any_root(wt, &allowed_roots));
            repo_match || wt_match
        })
        .map(GuiRunRecord::from)
        .collect()
}

/// GET /api/v2/runs/gui?limit=&project_id=&repository_id=
pub async fn get_gui_runs(
    State(gs): State<GatewayState>,
    connect: ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    Query(q): Query<LimitQuery>,
) -> Json<Value> {
    if let Err(e) = enforce_route(&gs, &connect.0, &headers, RUNS_SURFACES) {
        return e;
    }
    let db = match api_db(&gs) {
        Ok(db) => db,
        Err(e) => return e,
    };
    const RUNS_MAX_LIMIT: i64 = 500;
    let limit = i64::from(q.limit.unwrap_or(RUNS_DEFAULT_LIMIT)).clamp(0, RUNS_MAX_LIMIT);
    let scoped = q
        .project_id
        .as_deref()
        .is_some_and(|s| !s.trim().is_empty())
        || q.repository_id
            .as_deref()
            .is_some_and(|s| !s.trim().is_empty());
    let fetch_limit = if scoped { RUNS_MAX_LIMIT } else { limit };
    match db.agent_runs_recent(fetch_limit).await {
        Ok(rows) => {
            let mut out = filter_gui_run_rows_by_scope(
                rows,
                gs.server_state().workspace_root.as_deref(),
                q.project_id.as_deref(),
                q.repository_id.as_deref(),
            );
            out.truncate(limit as usize);
            ok(out)
        }
        Err(e) => err("db_error", &e.to_string()),
    }
}

/// GET /api/v2/runs/gui/{run_id} — `data: null` for an unknown run.
pub async fn get_gui_run(
    State(gs): State<GatewayState>,
    connect: ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    Path(run_id): Path<String>,
) -> Json<Value> {
    if let Err(e) = enforce_route(&gs, &connect.0, &headers, RUN_SURFACES) {
        return e;
    }
    let db = match api_db(&gs) {
        Ok(db) => db,
        Err(e) => return e,
    };
    match db.agent_runs_get(&run_id).await {
        Ok(row) => ok(row.map(GuiRunRecord::from)),
        Err(e) => err("db_error", &e.to_string()),
    }
}

// ─── Activity ────────────────────────────────────────────────────────────────

#[derive(Debug, Deserialize)]
pub struct ActivityQuery {
    pub agent_id: Option<String>,
    pub kind: Option<String>,
    pub session_id: Option<String>,
    pub project_id: Option<String>,
    pub repository_id: Option<String>,
    pub task_id: Option<String>,
    pub limit: Option<u32>,
    pub before_id: Option<i64>,
}

/// GET /api/v2/activity?agent_id=&kind=&session_id=&project_id=&repository_id=&task_id=&limit=&before_id= — newest first.
pub async fn get_activity(
    State(gs): State<GatewayState>,
    connect: ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    Query(q): Query<ActivityQuery>,
) -> Json<Value> {
    if let Err(e) = enforce_route(&gs, &connect.0, &headers, ACTIVITY_SURFACES) {
        return e;
    }
    let db = match api_db(&gs) {
        Ok(db) => db,
        Err(e) => return e,
    };
    let target_limit = q
        .limit
        .unwrap_or(ACTIVITY_DEFAULT_LIMIT)
        .min(ACTIVITY_MAX_LIMIT);
    let project_filter = norm_non_empty(q.project_id);
    let repo_filter = norm_non_empty(q.repository_id);
    let task_filter = norm_non_empty(q.task_id);
    let has_detail_filter =
        project_filter.is_some() || repo_filter.is_some() || task_filter.is_some();
    let filter = vox_db::ActivityLogFilter {
        agent_id: q.agent_id,
        kind: q.kind,
        session_id: q.session_id,
        limit: if has_detail_filter {
            ACTIVITY_MAX_LIMIT
        } else {
            target_limit
        },
        before_id: q.before_id,
    };
    match db.query_activity_log(&filter).await {
        Ok(rows) => {
            let mut items: Vec<ActivityRowDto> = rows
                .into_iter()
                .map(ActivityRowDto::from)
                .filter(|row| {
                    project_filter
                        .as_deref()
                        .is_none_or(|p| row.project_id.as_deref() == Some(p))
                        && repo_filter
                            .as_deref()
                            .is_none_or(|r| row.repository_id.as_deref() == Some(r))
                        && task_filter
                            .as_deref()
                            .is_none_or(|t| row.task_id.as_deref() == Some(t))
                })
                .collect();
            items.truncate(target_limit as usize);
            ok(items)
        }
        Err(e) => err("db_error", &e.to_string()),
    }
}

// ─── Orchestrator Control Plane & Mission Control (Remote Axis Parity) ───────

async fn dispatch_orch_rpc(gs: &GatewayState, method: &str, params: Value) -> Json<Value> {
    let state = gs.server_state();
    let req = vox_foundation::protocol::DispatchRequest {
        id: "http".to_string(),
        method: method.to_string(),
        params,
        auth_token: None,
        permission_mode: None,
    };
    let resp = vox_orchestrator::orch_daemon::dispatch_request(
        &state.repository.repository_id,
        Arc::clone(&state.orchestrator),
        &req,
    )
    .await;
    match resp.payload {
        vox_foundation::protocol::DispatchPayload::Result { value } => ok(value),
        vox_foundation::protocol::DispatchPayload::Error { message, .. } => {
            err("orchestrator_error", &message)
        }
        other => err(
            "orchestrator_error",
            &format!("unexpected dispatch payload: {other:?}"),
        ),
    }
}

/// GET /api/v2/orchestrator/tasks — live queue snapshot (`orch.list_tasks`).
pub async fn get_orchestrator_tasks(
    State(gs): State<GatewayState>,
    connect: ConnectInfo<SocketAddr>,
    headers: HeaderMap,
) -> Json<Value> {
    if let Err(e) = enforce_route(&gs, &connect.0, &headers, CONTROL_PLANE_SURFACES) {
        return e;
    }
    dispatch_orch_rpc(&gs, orch_daemon_method::LIST_TASKS, serde_json::json!({})).await
}

/// POST /api/v2/orchestrator/tasks/submit — submit a task (`orch.submit_task`).
pub async fn post_submit_task(
    State(gs): State<GatewayState>,
    connect: ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    Json(body): Json<Value>,
) -> Json<Value> {
    if let Err(e) = enforce_write_route(&gs, &connect.0, &headers, CONTROL_PLANE_SURFACES) {
        return e;
    }
    dispatch_orch_rpc(&gs, orch_daemon_method::SUBMIT_TASK, body).await
}

/// POST /api/v2/orchestrator/tasks/edit — update queued task description (`orch.edit_task`).
pub async fn post_edit_task(
    State(gs): State<GatewayState>,
    connect: ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    Json(body): Json<Value>,
) -> Json<Value> {
    if let Err(e) = enforce_write_route(&gs, &connect.0, &headers, CONTROL_PLANE_SURFACES) {
        return e;
    }
    dispatch_orch_rpc(&gs, orch_daemon_method::EDIT_TASK, body).await
}

/// POST /api/v2/orchestrator/tasks/cancel — cancel a task (`orch.cancel_task`).
pub async fn post_cancel_task(
    State(gs): State<GatewayState>,
    connect: ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    Json(body): Json<Value>,
) -> Json<Value> {
    if let Err(e) = enforce_write_route(&gs, &connect.0, &headers, CONTROL_PLANE_SURFACES) {
        return e;
    }
    dispatch_orch_rpc(&gs, orch_daemon_method::CANCEL_TASK, body).await
}

/// POST /api/v2/orchestrator/tasks/interrupt — interrupt a task (`orch.interrupt_task`).
pub async fn post_interrupt_task(
    State(gs): State<GatewayState>,
    connect: ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    Json(body): Json<Value>,
) -> Json<Value> {
    if let Err(e) = enforce_write_route(&gs, &connect.0, &headers, CONTROL_PLANE_SURFACES) {
        return e;
    }
    dispatch_orch_rpc(&gs, orch_daemon_method::INTERRUPT_TASK, body).await
}

/// POST /api/v2/orchestrator/tasks/reorder — change task priority (`orch.reorder_task`).
pub async fn post_reorder_task(
    State(gs): State<GatewayState>,
    connect: ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    Json(body): Json<Value>,
) -> Json<Value> {
    if let Err(e) = enforce_write_route(&gs, &connect.0, &headers, CONTROL_PLANE_SURFACES) {
        return e;
    }
    dispatch_orch_rpc(&gs, orch_daemon_method::REORDER_TASK, body).await
}

/// POST /api/v2/orchestrator/tasks/doubt — mark a task as suspect (`orch.doubt_task`).
pub async fn post_doubt_task(
    State(gs): State<GatewayState>,
    connect: ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    Json(body): Json<Value>,
) -> Json<Value> {
    if let Err(e) = enforce_write_route(&gs, &connect.0, &headers, CONTROL_PLANE_SURFACES) {
        return e;
    }
    dispatch_orch_rpc(&gs, orch_daemon_method::DOUBT_TASK, body).await
}

/// POST /api/v2/orchestrator/tasks/overrule — overrule a doubted task (`orch.overrule_task`).
pub async fn post_overrule_task(
    State(gs): State<GatewayState>,
    connect: ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    Json(body): Json<Value>,
) -> Json<Value> {
    if let Err(e) = enforce_write_route(&gs, &connect.0, &headers, CONTROL_PLANE_SURFACES) {
        return e;
    }
    dispatch_orch_rpc(&gs, orch_daemon_method::OVERRULE_TASK, body).await
}

/// POST /api/v2/orchestrator/tasks/approve-plan — advance PAV loop (`orch.approve_plan`).
pub async fn post_approve_plan(
    State(gs): State<GatewayState>,
    connect: ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    Json(body): Json<Value>,
) -> Json<Value> {
    if let Err(e) = enforce_write_route(&gs, &connect.0, &headers, CONTROL_PLANE_SURFACES) {
        return e;
    }
    dispatch_orch_rpc(&gs, orch_daemon_method::APPROVE_PLAN, body).await
}

/// POST /api/v2/orchestrator/tasks/skip-verify — skip PAV verify (`orch.skip_verify`).
pub async fn post_skip_verify(
    State(gs): State<GatewayState>,
    connect: ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    Json(body): Json<Value>,
) -> Json<Value> {
    if let Err(e) = enforce_write_route(&gs, &connect.0, &headers, CONTROL_PLANE_SURFACES) {
        return e;
    }
    dispatch_orch_rpc(&gs, orch_daemon_method::SKIP_VERIFY, body).await
}

/// POST /api/v2/orchestrator/tasks/force-verify — force PAV verify (`orch.force_verify`).
pub async fn post_force_verify(
    State(gs): State<GatewayState>,
    connect: ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    Json(body): Json<Value>,
) -> Json<Value> {
    if let Err(e) = enforce_write_route(&gs, &connect.0, &headers, CONTROL_PLANE_SURFACES) {
        return e;
    }
    dispatch_orch_rpc(&gs, orch_daemon_method::FORCE_VERIFY, body).await
}

/// POST /api/v2/orchestrator/agents/pause — pause an agent (`orch.pause_agent`).
pub async fn post_pause_agent(
    State(gs): State<GatewayState>,
    connect: ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    Json(body): Json<Value>,
) -> Json<Value> {
    if let Err(e) = enforce_write_route(&gs, &connect.0, &headers, CONTROL_PLANE_SURFACES) {
        return e;
    }
    dispatch_orch_rpc(&gs, orch_daemon_method::PAUSE_AGENT, body).await
}

/// POST /api/v2/orchestrator/agents/resume — resume an agent (`orch.resume_agent`).
pub async fn post_resume_agent(
    State(gs): State<GatewayState>,
    connect: ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    Json(body): Json<Value>,
) -> Json<Value> {
    if let Err(e) = enforce_write_route(&gs, &connect.0, &headers, CONTROL_PLANE_SURFACES) {
        return e;
    }
    dispatch_orch_rpc(&gs, orch_daemon_method::RESUME_AGENT, body).await
}

/// GET /api/v2/orchestrator/subagent-tree — delegation tree (`orch.subagent_tree`).
pub async fn get_subagent_tree(
    State(gs): State<GatewayState>,
    connect: ConnectInfo<SocketAddr>,
    headers: HeaderMap,
) -> Json<Value> {
    if let Err(e) = enforce_route(&gs, &connect.0, &headers, MISSION_CONTROL_SURFACES) {
        return e;
    }
    dispatch_orch_rpc(
        &gs,
        orch_daemon_method::SUBAGENT_TREE,
        serde_json::json!({}),
    )
    .await
}

/// GET /api/v2/orchestrator/approvals — pending HITL approvals (`orch.list_pending_approvals`).
pub async fn get_pending_approvals(
    State(gs): State<GatewayState>,
    connect: ConnectInfo<SocketAddr>,
    headers: HeaderMap,
) -> Json<Value> {
    if let Err(e) = enforce_route(&gs, &connect.0, &headers, MISSION_CONTROL_SURFACES) {
        return e;
    }
    ok(serde_json::json!({
        "approvals": gs.server_state().pending_approvals.list(),
    }))
}

/// POST /api/v2/orchestrator/mesh-policy — update task mesh policy (`orch.set_mesh_policy`).
pub async fn post_mesh_policy(
    State(gs): State<GatewayState>,
    connect: ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    Json(body): Json<Value>,
) -> Json<Value> {
    if let Err(e) = enforce_write_route(&gs, &connect.0, &headers, MISSION_CONTROL_SURFACES) {
        return e;
    }
    dispatch_orch_rpc(&gs, orch_daemon_method::SET_MESH_POLICY, body).await
}

// ─── Task Execution & Subagent Batch Spawn (TASK-EXEC-04, SUBAGENT-02) ───────

#[derive(Debug, Deserialize, JsonSchema)]
pub struct TaskCompleteRpcParams {
    pub task_id: u64,
    #[serde(default)]
    pub completion_summary: Option<String>,
    #[serde(default)]
    pub checks_passed: Vec<String>,
    #[serde(default)]
    pub evidence_citations: Vec<String>,
    #[serde(default)]
    pub artifact_paths: Vec<String>,
    #[serde(default)]
    pub declared_non_placeholder: bool,
    #[serde(default)]
    pub force_risky: bool,
    #[serde(default)]
    pub force_risky_reason: Option<String>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct TaskRetryRpcParams {
    pub task_id: u64,
    #[serde(default)]
    pub project_id: Option<String>,
    #[serde(default)]
    pub repository_id: Option<String>,
    #[serde(default)]
    pub session_id: Option<String>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct TaskEditSpecRpcParams {
    pub task_id: u64,
    #[serde(default)]
    pub description: Option<String>,
    #[serde(default)]
    pub repository_id: Option<String>,
    #[serde(default)]
    pub clear_repository_id: Option<bool>,
    #[serde(default)]
    pub priority: Option<u8>,
    #[serde(default)]
    pub write_files: Option<Vec<String>>,
    #[serde(default)]
    pub read_files: Option<Vec<String>>,
    #[serde(default)]
    pub depends_on: Option<Vec<u64>>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct SubagentBatchChildInput {
    pub name: String,
    pub prompt: String,
    pub worktree_path: String,
    pub branch: String,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct SubagentBatchSpawnParams {
    pub children: Vec<SubagentBatchChildInput>,
    #[serde(default)]
    pub project_id: Option<String>,
    #[serde(default)]
    pub repository_id: Option<String>,
    #[serde(default)]
    pub session_id: Option<String>,
}

fn norm_non_empty(raw: Option<String>) -> Option<String> {
    raw.map(|s| s.trim().to_string()).filter(|s| !s.is_empty())
}

/// Complete a live task via `complete_task_with_attestation` (`TASK-EXEC-04`).
pub async fn task_complete(state: &ServerState, p: TaskCompleteRpcParams) -> String {
    let has_attestation = p.completion_summary.is_some()
        || !p.checks_passed.is_empty()
        || !p.evidence_citations.is_empty()
        || !p.artifact_paths.is_empty()
        || p.declared_non_placeholder
        || p.force_risky
        || p.force_risky_reason.is_some();
    let attestation = has_attestation.then(|| vox_orchestrator::types::CompletionAttestation {
        completion_summary: p.completion_summary,
        checks_passed: p.checks_passed,
        evidence_citations: p.evidence_citations,
        artifact_paths: p.artifact_paths.into_iter().map(PathBuf::from).collect(),
        declared_non_placeholder: p.declared_non_placeholder,
        force_risky: p.force_risky,
        force_risky_reason: p.force_risky_reason,
        ..Default::default()
    });
    match state
        .orchestrator
        .complete_task_with_attestation(vox_orchestrator::types::TaskId(p.task_id), attestation)
        .await
    {
        Ok(()) => ToolResult::ok(serde_json::json!({
            "ok": true,
            "task_id": p.task_id,
        }))
        .to_json(),
        Err(e) => ToolResult::<Value>::err(e.to_string()).to_json(),
    }
}

/// Re-submit a task (preserving description, priority, file manifest, and scope hints)
/// and re-link any hopper item pointing at the old `task_id` (`TASK-EXEC-04`).
pub async fn task_retry(state: &ServerState, p: TaskRetryRpcParams) -> String {
    let hopper = state.orchestrator.hopper();
    let live_task = state
        .orchestrator
        .all_tasks()
        .into_iter()
        .find(|t| t.id.0 == p.task_id);
    let linked_item = hopper
        .inbox()
        .await
        .into_iter()
        .chain(hopper.assigned().await)
        .chain(hopper.history().await)
        .find(|item| {
            item.orch_task_id == Some(p.task_id)
                || vox_orchestrator::orchestrator::dispatch::stable_hash(&item.item_id.0)
                    == p.task_id
        });

    let (description, priority, file_manifest, task_proj, task_repo, task_session) =
        if let Some(t) = live_task {
            (
                t.description,
                t.priority,
                t.file_manifest,
                t.project_id,
                t.repository_id,
                t.chat_session_id.or(t.session_id),
            )
        } else if let Some(ref item) = linked_item {
            (
                item.intent.clone(),
                item.classified_priority,
                vec![],
                item.project_id.clone(),
                item.repository_id.clone(),
                item.session_id.clone(),
            )
        } else {
            return ToolResult::<Value>::err(format!("task not found: {}", p.task_id)).to_json();
        };

    let project_id = norm_non_empty(p.project_id)
        .or(task_proj)
        .or_else(|| linked_item.as_ref().and_then(|i| i.project_id.clone()));
    let repository_id = norm_non_empty(p.repository_id)
        .or(task_repo)
        .or_else(|| linked_item.as_ref().and_then(|i| i.repository_id.clone()));
    let session_id = norm_non_empty(p.session_id)
        .or(task_session)
        .or_else(|| linked_item.as_ref().and_then(|i| i.session_id.clone()));

    let hints = vox_orchestrator::types::TaskEnqueueHints {
        chat_session_id: session_id.clone(),
        project_id: project_id.clone(),
        repository_id: repository_id.clone(),
        ..Default::default()
    };
    let new_task_id = match state
        .orchestrator
        .submit_task_with_agent(
            description,
            file_manifest,
            Some(priority),
            None,
            None,
            Some(hints),
            session_id.clone(),
            None,
        )
        .await
    {
        Ok(tid) => tid,
        Err(e) => return ToolResult::<Value>::err(format!("retry submit failed: {e}")).to_json(),
    };

    let hopper_item_id = if let Some(item) = linked_item {
        if let Err(e) = hopper
            .set_orch_task_id(&item.item_id, Some(new_task_id.0))
            .await
        {
            return ToolResult::<Value>::err(format!(
                "task retried as {} but failed to relink hopper item {}: {e}",
                new_task_id.0, item.item_id.0
            ))
            .to_json();
        }
        Some(item.item_id.0)
    } else {
        None
    };

    ToolResult::ok(serde_json::json!({
        "ok": true,
        "old_task_id": p.task_id,
        "task_id": new_task_id.0,
        "hopper_item_id": hopper_item_id,
        "project_id": project_id,
        "repository_id": repository_id,
        "session_id": session_id,
    }))
    .to_json()
}

/// Edit a queued task's spec fields via `orch.edit_task` (`TASK-EXEC-04`).
pub async fn task_edit_spec(state: &ServerState, p: TaskEditSpecRpcParams) -> String {
    let mut params = serde_json::Map::new();
    params.insert("task_id".to_string(), Value::from(p.task_id));

    if let Some(desc) = p.description {
        let trimmed = desc.trim();
        if trimmed.is_empty() {
            return ToolResult::<Value>::err("description must be non-empty").to_json();
        }
        params.insert(
            "description".to_string(),
            Value::String(trimmed.to_string()),
        );
    }
    if p.clear_repository_id == Some(true) {
        params.insert("repository_id".to_string(), Value::Null);
    } else if let Some(repo) = p.repository_id {
        let trimmed = repo.trim();
        if trimmed.is_empty() {
            params.insert("repository_id".to_string(), Value::Null);
        } else {
            params.insert(
                "repository_id".to_string(),
                Value::String(trimmed.to_string()),
            );
        }
    }
    if let Some(prio) = p.priority {
        params.insert("priority".to_string(), Value::from(prio));
    }
    if let Some(ws) = p.write_files {
        params.insert(
            "write_files".to_string(),
            Value::Array(ws.into_iter().map(Value::String).collect()),
        );
    }
    if let Some(rs) = p.read_files {
        params.insert(
            "read_files".to_string(),
            Value::Array(rs.into_iter().map(Value::String).collect()),
        );
    }
    if let Some(deps) = p.depends_on {
        params.insert(
            "depends_on".to_string(),
            Value::Array(deps.into_iter().map(Value::from).collect()),
        );
    }

    let req = vox_foundation::protocol::DispatchRequest {
        id: "mcp".to_string(),
        method: orch_daemon_method::EDIT_TASK.to_string(),
        params: Value::Object(params),
        auth_token: None,
        permission_mode: None,
    };
    let resp = vox_orchestrator::orch_daemon::dispatch_request(
        &state.repository.repository_id,
        Arc::clone(&state.orchestrator),
        &req,
    )
    .await;
    match resp.payload {
        vox_foundation::protocol::DispatchPayload::Result { value } => {
            ToolResult::ok(value).to_json()
        }
        vox_foundation::protocol::DispatchPayload::Error { message, .. } => {
            ToolResult::<Value>::err(message).to_json()
        }
        other => {
            ToolResult::<Value>::err(format!("unexpected dispatch payload: {other:?}")).to_json()
        }
    }
}

fn validate_worktree_rel_path(raw: &str) -> Result<PathBuf, String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err("worktree_path must not be empty".to_string());
    }
    if trimmed.contains('\0') {
        return Err("worktree_path must not contain null bytes".to_string());
    }
    let path = PathBuf::from(trimmed);
    if path.is_absolute() {
        return Err(format!(
            "worktree_path '{trimmed}' must be relative to .vox/worktrees"
        ));
    }
    let mut normalized = PathBuf::new();
    for comp in path.components() {
        match comp {
            Component::Normal(seg) => normalized.push(seg),
            Component::CurDir => {}
            Component::ParentDir | Component::RootDir | Component::Prefix(_) => {
                return Err(format!(
                    "worktree_path '{trimmed}' must not escape .vox/worktrees"
                ));
            }
        }
    }
    if normalized.as_os_str().is_empty() {
        return Err(format!(
            "worktree_path '{trimmed}' must name a subdirectory"
        ));
    }
    Ok(normalized)
}

fn validate_branch_name(raw: &str) -> Result<String, String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err("branch must not be empty".to_string());
    }
    if trimmed == "@"
        || trimmed.starts_with('-')
        || trimmed.starts_with('.')
        || trimmed.starts_with('/')
        || trimmed.ends_with('.')
        || trimmed.ends_with('/')
        || trimmed.ends_with(".lock")
        || trimmed.contains("..")
        || trimmed.contains("//")
        || trimmed.contains("@{")
    {
        return Err(format!("invalid branch name: '{trimmed}'"));
    }
    if trimmed.chars().any(|c| {
        c.is_whitespace() || c.is_control() || matches!(c, '\\' | '~' | '^' | ':' | '?' | '*' | '[')
    }) {
        return Err(format!("invalid branch name: '{trimmed}'"));
    }
    for seg in trimmed.split('/') {
        if seg.is_empty() || seg == "@" || seg.starts_with('.') || seg.ends_with(".lock") {
            return Err(format!(
                "invalid branch name segment '{seg}' in '{trimmed}'"
            ));
        }
    }
    Ok(trimmed.to_string())
}

struct ValidatedBatchChild {
    name: String,
    prompt: String,
    rel_worktree: PathBuf,
    branch: String,
}

fn validate_batch_children(
    children: Vec<SubagentBatchChildInput>,
) -> Result<Vec<ValidatedBatchChild>, String> {
    if children.is_empty() {
        return Err("children must not be empty".to_string());
    }
    let mut names = HashSet::new();
    let mut worktrees = HashSet::new();
    let mut branches = HashSet::new();
    let mut out: Vec<ValidatedBatchChild> = Vec::with_capacity(children.len());
    for child in children {
        let name = child.name.trim().to_string();
        if name.is_empty() {
            return Err("child name must not be empty".to_string());
        }
        let prompt = child.prompt.trim().to_string();
        if prompt.is_empty() {
            return Err(format!("child '{name}' prompt must not be empty"));
        }
        let rel_worktree = validate_worktree_rel_path(&child.worktree_path)?;
        let branch = validate_branch_name(&child.branch)?;
        if !names.insert(name.clone()) {
            return Err(format!("duplicate child name: '{name}'"));
        }
        if !worktrees.insert(rel_worktree.clone()) {
            return Err(format!(
                "duplicate child worktree_path: '{}'",
                rel_worktree.display()
            ));
        }
        for prev in &out {
            if prev.rel_worktree.starts_with(&rel_worktree)
                || rel_worktree.starts_with(&prev.rel_worktree)
            {
                return Err(format!(
                    "overlapping nested worktree_path: '{}' overlaps '{}'",
                    rel_worktree.display(),
                    prev.rel_worktree.display()
                ));
            }
        }
        if !branches.insert(branch.clone()) {
            return Err(format!("duplicate child branch: '{branch}'"));
        }
        out.push(ValidatedBatchChild {
            name,
            prompt,
            rel_worktree,
            branch,
        });
    }
    Ok(out)
}

struct CreatedWorktree {
    path: PathBuf,
    branch: String,
}

fn ensure_no_symlink_escape(
    base: &std::path::Path,
    canon_base: &std::path::Path,
    rel: &std::path::Path,
) -> Result<(), String> {
    let mut cur = base.to_path_buf();
    for comp in rel.components() {
        cur.push(comp);
        match std::fs::symlink_metadata(&cur) {
            Ok(meta) => {
                if meta.file_type().is_symlink() {
                    return Err(format!(
                        "worktree path component '{}' must not be a symlink",
                        cur.display()
                    ));
                }
                let canon = cur
                    .canonicalize()
                    .map_err(|e| format!("failed to canonicalize '{}': {e}", cur.display()))?;
                if !canon.starts_with(canon_base) {
                    return Err(format!(
                        "worktree path '{}' escapes '{}'",
                        cur.display(),
                        canon_base.display()
                    ));
                }
            }
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => break,
            Err(e) => {
                return Err(format!(
                    "failed to inspect worktree path '{}': {e}",
                    cur.display()
                ));
            }
        }
    }
    Ok(())
}

async fn rollback_worktrees(
    state: &ServerState,
    repo_root: &std::path::Path,
    created: &[CreatedWorktree],
    spawned_agents: &[vox_orchestrator::AgentId],
) {
    for &agent_id in spawned_agents.iter().rev() {
        let _ = state.orchestrator.retire_agent(agent_id).await;
    }
    for prev in created.iter().rev() {
        let _ = tokio::process::Command::new("git")
            .arg("-C")
            .arg(repo_root)
            .args(["worktree", "remove", "--force", "--"])
            .arg(&prev.path)
            .output()
            .await;
        let _ = tokio::process::Command::new("git")
            .arg("-C")
            .arg(repo_root)
            .args(["branch", "-D", "--", &prev.branch])
            .output()
            .await;
    }
}

/// Spawn a batch of subagents, each with an isolated git worktree under `.vox/worktrees`
/// (`SUBAGENT-02`). Fails closed on ReadOnly repos, invalid/duplicate specs, or non-git repos.
pub async fn subagent_batch_spawn(state: &ServerState, p: SubagentBatchSpawnParams) -> String {
    let eff = crate::effective_repo::active_effective_repo(state);
    if eff.access_mode == vox_orchestrator_types::project_capsule::CapsuleRepoMode::ReadOnly {
        return ToolResult::<Value>::err(format!(
            "READ_ONLY_REPO: repository '{}' (project: {:?}) is mounted read_only; subagent batch spawn denied",
            eff.repository_id, eff.project_id
        ))
        .to_json();
    }
    let children = match validate_batch_children(p.children) {
        Ok(c) => c,
        Err(e) => return ToolResult::<Value>::err(e).to_json(),
    };
    if !eff.repo_root.join(".git").exists() {
        return ToolResult::<Value>::err(format!(
            "git repository required for isolated subagent worktrees (missing .git at '{}')",
            eff.repo_root.display()
        ))
        .to_json();
    }

    let canon_root = match eff.repo_root.canonicalize() {
        Ok(r) => r,
        Err(e) => {
            return ToolResult::<Value>::err(format!(
                "failed to canonicalize repository root '{}': {e}",
                eff.repo_root.display()
            ))
            .to_json();
        }
    };
    if let Err(e) = ensure_no_symlink_escape(
        &eff.repo_root,
        &canon_root,
        std::path::Path::new(".vox/worktrees"),
    ) {
        return ToolResult::<Value>::err(e).to_json();
    }

    let project_id = norm_non_empty(p.project_id).or(eff.project_id);
    let repository_id = norm_non_empty(p.repository_id).unwrap_or(eff.repository_id);
    let session_id = norm_non_empty(p.session_id);
    let wt_base = eff.repo_root.join(".vox").join("worktrees");
    if let Err(e) = std::fs::create_dir_all(&wt_base) {
        return ToolResult::<Value>::err(format!(
            "failed to create worktree base '{}': {e}",
            wt_base.display()
        ))
        .to_json();
    }
    let canon_wt_base = match wt_base.canonicalize() {
        Ok(b) if b.starts_with(&canon_root) => b,
        Ok(b) => {
            return ToolResult::<Value>::err(format!(
                "worktree base '{}' escapes repository root '{}'",
                b.display(),
                canon_root.display()
            ))
            .to_json();
        }
        Err(e) => {
            return ToolResult::<Value>::err(format!(
                "failed to canonicalize worktree base '{}': {e}",
                wt_base.display()
            ))
            .to_json();
        }
    };

    let mut created_worktrees: Vec<CreatedWorktree> = Vec::new();
    let mut spawned_agents: Vec<vox_orchestrator::AgentId> = Vec::new();
    let mut results: Vec<Value> = Vec::with_capacity(children.len());

    for child in children {
        let wt_path = canon_wt_base.join(&child.rel_worktree);
        if !wt_path.starts_with(&canon_wt_base) {
            rollback_worktrees(state, &eff.repo_root, &created_worktrees, &spawned_agents).await;
            return ToolResult::<Value>::err(format!(
                "worktree_path '{}' escapes '{}'",
                child.rel_worktree.display(),
                canon_wt_base.display()
            ))
            .to_json();
        }
        if let Err(e) =
            ensure_no_symlink_escape(&canon_wt_base, &canon_wt_base, &child.rel_worktree)
        {
            rollback_worktrees(state, &eff.repo_root, &created_worktrees, &spawned_agents).await;
            return ToolResult::<Value>::err(e).to_json();
        }
        if wt_path.exists() {
            rollback_worktrees(state, &eff.repo_root, &created_worktrees, &spawned_agents).await;
            return ToolResult::<Value>::err(format!(
                "worktree path already exists: '{}'",
                wt_path.display()
            ))
            .to_json();
        }
        if let Some(parent) = wt_path.parent()
            && let Err(e) = std::fs::create_dir_all(parent)
        {
            rollback_worktrees(state, &eff.repo_root, &created_worktrees, &spawned_agents).await;
            return ToolResult::<Value>::err(format!(
                "failed to create parent dir for worktree '{}': {e}",
                wt_path.display()
            ))
            .to_json();
        }

        let output = match tokio::process::Command::new("git")
            .arg("-C")
            .arg(&eff.repo_root)
            .args(["worktree", "add", "-b", &child.branch, "--"])
            .arg(&wt_path)
            .output()
            .await
        {
            Ok(out) => out,
            Err(e) => {
                rollback_worktrees(state, &eff.repo_root, &created_worktrees, &spawned_agents)
                    .await;
                return ToolResult::<Value>::err(format!(
                    "failed to invoke git worktree add for '{}': {e}",
                    child.name
                ))
                .to_json();
            }
        };
        if !output.status.success() {
            rollback_worktrees(state, &eff.repo_root, &created_worktrees, &spawned_agents).await;
            let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
            return ToolResult::<Value>::err(format!(
                "git worktree add failed for '{}' (branch '{}'): {stderr}",
                child.name, child.branch
            ))
            .to_json();
        }
        created_worktrees.push(CreatedWorktree {
            path: wt_path.clone(),
            branch: child.branch.clone(),
        });

        let agent_id = match state.orchestrator.spawn_agent(&child.name) {
            Ok(id) => id,
            Err(e) => {
                rollback_worktrees(state, &eff.repo_root, &created_worktrees, &spawned_agents)
                    .await;
                return ToolResult::<Value>::err(format!(
                    "failed to spawn agent '{}': {e}",
                    child.name
                ))
                .to_json();
            }
        };
        spawned_agents.push(agent_id);

        let hints = vox_orchestrator::types::TaskEnqueueHints {
            project_id: project_id.clone(),
            repository_id: Some(repository_id.clone()),
            chat_session_id: session_id.clone(),
            ..Default::default()
        };
        let scoped_prompt = format!(
            "[WORKTREE: {}] [BRANCH: {}]\n{}",
            wt_path.display(),
            child.branch,
            child.prompt
        );
        let task_id = match state
            .orchestrator
            .submit_task_with_agent(
                scoped_prompt,
                vec![],
                None,
                Some(child.name.clone()),
                None,
                Some(hints),
                session_id.clone(),
                None,
            )
            .await
        {
            Ok(tid) => tid,
            Err(e) => {
                rollback_worktrees(state, &eff.repo_root, &created_worktrees, &spawned_agents)
                    .await;
                return ToolResult::<Value>::err(format!(
                    "failed to submit task for child '{}': {e}",
                    child.name
                ))
                .to_json();
            }
        };
        let ctx_handle = state.orchestrator.context_handle();
        if let Ok(ctx) = crate::sync_poison::poison_rw_write(ctx_handle.write(), "ctx") {
            let meta = serde_json::json!({
                "agent_id": agent_id.0,
                "task_id": task_id.0,
                "worktree_path": wt_path.to_string_lossy(),
                "branch": child.branch,
                "repository_id": repository_id,
                "project_id": project_id,
            })
            .to_string();
            ctx.set(
                agent_id,
                format!("subagent_worktree:{}", agent_id.0),
                &meta,
                0,
            );
        }

        results.push(serde_json::json!({
            "name": child.name,
            "agent_id": agent_id.0,
            "task_id": task_id.0,
            "worktree_path": wt_path.to_string_lossy(),
            "branch": child.branch,
            "repository_id": repository_id,
            "project_id": project_id,
            "lifecycle": "running",
        }));
    }

    ToolResult::ok(serde_json::json!({ "children": results })).to_json()
}

pub fn api_v2_router() -> Router<GatewayState> {
    Router::new()
        .route("/hopper/list", get(get_hopper_list))
        .route("/orchestrator/context-budget", get(get_context_budget))
        .route("/orchestrator/tasks", get(get_orchestrator_tasks))
        .route("/orchestrator/tasks/submit", post(post_submit_task))
        .route("/orchestrator/tasks/edit", post(post_edit_task))
        .route("/orchestrator/tasks/cancel", post(post_cancel_task))
        .route("/orchestrator/tasks/interrupt", post(post_interrupt_task))
        .route("/orchestrator/tasks/reorder", post(post_reorder_task))
        .route("/orchestrator/tasks/doubt", post(post_doubt_task))
        .route("/orchestrator/tasks/overrule", post(post_overrule_task))
        .route("/orchestrator/tasks/approve-plan", post(post_approve_plan))
        .route("/orchestrator/tasks/skip-verify", post(post_skip_verify))
        .route("/orchestrator/tasks/force-verify", post(post_force_verify))
        .route("/orchestrator/agents/pause", post(post_pause_agent))
        .route("/orchestrator/agents/resume", post(post_resume_agent))
        .route("/orchestrator/subagent-tree", get(get_subagent_tree))
        .route("/orchestrator/approvals", get(get_pending_approvals))
        .route("/orchestrator/mesh-policy", post(post_mesh_policy))
        .route("/plan/open-task-counts", get(get_plan_open_task_counts))
        .route(
            "/plan/latest-for-chat/{session_id}",
            get(get_latest_plan_for_chat),
        )
        .route(
            "/plan/sessions/{plan_session_id}/nodes",
            get(get_plan_nodes),
        )
        .route("/runs/gui", get(get_gui_runs))
        .route("/runs/gui/{run_id}", get(get_gui_run))
        .route("/activity", get(get_activity))
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;

    use axum::extract::{Path, Query, State};
    use axum::http::HeaderMap;

    use super::*;
    use crate::gui_ops::test_support::{body, gateway_with_memory_db, peer, tool_json};

    #[test]
    fn router_builds() {
        let _ = api_v2_router();
    }

    #[test]
    fn done_history_limit_is_the_agreed_bound() {
        assert_eq!(DONE_HISTORY_LIMIT, 50);
    }

    #[test]
    fn hopper_dto_carries_persisted_session_agent_and_mesh_fields() {
        use vox_orchestrator::hopper::IntakeItem;
        use vox_orchestrator::hopper::types::{IntakeSource, ItemState, PriorityHint};
        let mut item = IntakeItem::new(
            "wired intent".to_string(),
            vec![],
            PriorityHint::Normal,
            IntakeSource::Mesh {
                node_id: "did:vox:peer-1".into(),
            },
            Some("gui-session-9".to_string()),
        );
        item.state = ItemState::Assigned {
            agent_id: "agent-42".into(),
        };
        let dto = hopper_item_to_dto(&item);
        assert_eq!(dto.session_id.as_deref(), Some("gui-session-9"));
        assert_eq!(dto.agent_id.as_deref(), Some("agent-42"));
        assert_eq!(dto.remote_node.as_deref(), Some("did:vox:peer-1"));
        assert_eq!(
            dto.task_id,
            vox_orchestrator::orchestrator::dispatch::stable_hash(&item.item_id.0)
        );
    }

    #[test]
    fn task_priority_wire_values_match_frontend_constants() {
        // Mirror of crates/vox-gui/ui/src/lib/taskPriority.ts (TASK_PRIORITY_WIRE).
        use vox_orchestrator::types::TaskPriority;
        assert_eq!(TaskPriority::Background as u8, 0);
        assert_eq!(TaskPriority::Normal as u8, 1);
        assert_eq!(TaskPriority::Urgent as u8, 2);
    }

    async fn hopper_rows(gs: &GatewayState) -> Vec<Value> {
        let out = body(get_hopper_list(State(gs.clone()), peer(), HeaderMap::new()).await).await;
        out["data"]
            .as_array()
            .cloned()
            .unwrap_or_else(|| panic!("{out}"))
    }

    #[tokio::test]
    async fn hopper_submit_list_mark_done_share_the_gateway_queue() {
        let (gs, _db) = gateway_with_memory_db().await;
        let submitted = tool_json(
            &hopper_submit(
                gs.server_state(),
                HopperSubmitParams {
                    intent: "remote intent".into(),
                    affinity: vec![],
                    session_id: Some("gui-s1".into()),
                    priority: Some(2),
                    project_id: Some("proj-a".into()),
                    repository_id: Some("repo-b".into()),
                    dispatch_mode: None,
                },
            )
            .await,
        );
        assert_eq!(submitted["success"], true, "{submitted}");
        assert_eq!(submitted["data"]["session_id"], "gui-s1", "{submitted}");
        assert_eq!(submitted["data"]["priority"], 2, "{submitted}");
        assert_eq!(submitted["data"]["project_id"], "proj-a", "{submitted}");
        assert_eq!(submitted["data"]["repository_id"], "repo-b", "{submitted}");
        assert!(submitted["data"].get("orch_task_id").is_none());
        let item_id = submitted["data"]["item_id"].as_str().unwrap().to_string();

        let rows = hopper_rows(&gs).await;
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0]["intent"], "remote intent");
        assert_eq!(rows[0]["state"], "inbox");

        let inbox = body(
            crate::http_gateway::dashboard_api::get_hopper_inbox(
                State(gs.clone()),
                peer(),
                HeaderMap::new(),
            )
            .await,
        )
        .await;
        assert_eq!(
            inbox["data"].as_array().map(Vec::len),
            Some(1),
            "the gateway's existing /hopper/inbox reads the same persistent queue: {inbox}"
        );

        let reprioritized = tool_json(
            &hopper_reprioritize(
                gs.server_state(),
                HopperReprioritizeParams {
                    item_id: item_id.clone(),
                    priority: 2,
                },
            )
            .await,
        );
        assert_eq!(reprioritized["data"]["priority"], 2, "{reprioritized}");

        let done = tool_json(
            &hopper_mark_done(
                gs.server_state(),
                HopperItemParams {
                    item_id: item_id.clone(),
                },
            )
            .await,
        );
        assert_eq!(done["data"]["state"], "done", "{done}");
        let rows = hopper_rows(&gs).await;
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0]["state"], "done");
    }

    #[tokio::test]
    async fn hopper_cancel_rename_and_reopen_round_trip() {
        let (gs, _db) = gateway_with_memory_db().await;
        let submitted = tool_json(
            &hopper_submit(
                gs.server_state(),
                HopperSubmitParams {
                    intent: "drop me".into(),
                    affinity: vec![],
                    session_id: None,
                    priority: None,
                    project_id: None,
                    repository_id: None,
                    dispatch_mode: None,
                },
            )
            .await,
        );
        let item_id = submitted["data"]["item_id"].as_str().unwrap().to_string();
        let renamed = tool_json(
            &hopper_rename(
                gs.server_state(),
                HopperRenameParams {
                    item_id: item_id.clone(),
                    intent: Some("  renamed drop  ".into()),
                    repository_id: Some("repo-x".into()),
                    clear_repository_id: None,
                },
            )
            .await,
        );
        assert_eq!(renamed["success"], true, "{renamed}");
        assert_eq!(renamed["data"]["intent"], "renamed drop");
        assert_eq!(renamed["data"]["repository_id"], "repo-x");

        let cleared_repo = tool_json(
            &hopper_rename(
                gs.server_state(),
                HopperRenameParams {
                    item_id: item_id.clone(),
                    intent: None,
                    repository_id: None,
                    clear_repository_id: Some(true),
                },
            )
            .await,
        );
        assert_eq!(cleared_repo["success"], true, "{cleared_repo}");
        assert!(cleared_repo["data"].get("repository_id").is_none());

        let cancelled = tool_json(
            &hopper_cancel(
                gs.server_state(),
                HopperItemParams {
                    item_id: item_id.clone(),
                },
            )
            .await,
        );
        assert_eq!(cancelled["success"], true, "{cancelled}");
        let rows = hopper_rows(&gs).await;
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0]["state"], "cancelled");

        let reopened =
            tool_json(&hopper_reopen(gs.server_state(), HopperItemParams { item_id }).await);
        assert_eq!(reopened["success"], true, "{reopened}");
        assert_eq!(reopened["data"]["state"], "inbox");
    }

    #[tokio::test]
    async fn hopper_ops_need_a_db() {
        let state = ServerState::new_test().await;
        let out = tool_json(
            &hopper_submit(
                &state,
                HopperSubmitParams {
                    intent: "x".into(),
                    affinity: vec![],
                    session_id: None,
                    priority: None,
                    project_id: None,
                    repository_id: None,
                    dispatch_mode: None,
                },
            )
            .await,
        );
        assert_eq!(out["success"], false, "{out}");
    }

    #[test]
    fn hopper_item_to_dto_forwards_scope_and_real_orch_task_id() {
        let mut item = IntakeItem::new(
            "scoped task".into(),
            vec![],
            PriorityHint::Normal,
            IntakeSource::Developer,
            Some("sess-1".into()),
        );
        let unset_dto = hopper_item_to_dto(&item);
        assert_eq!(unset_dto.project_id, None);
        assert_eq!(unset_dto.repository_id, None);
        assert_eq!(unset_dto.orch_task_id, None);
        assert_eq!(
            unset_dto.task_id,
            vox_orchestrator::orchestrator::dispatch::stable_hash(&item.item_id.0)
        );

        item.project_id = Some("proj-1".into());
        item.repository_id = Some("repo-2".into());
        item.orch_task_id = Some(42);
        let dto = hopper_item_to_dto(&item);
        assert_eq!(dto.project_id.as_deref(), Some("proj-1"));
        assert_eq!(dto.repository_id.as_deref(), Some("repo-2"));
        assert_eq!(dto.orch_task_id, Some(42));
        assert_ne!(dto.orch_task_id, Some(dto.task_id));
    }

    async fn seed_plan(db: &vox_db::VoxDb, id: &str, origin: Option<&str>, status: &str) {
        db.create_plan_session(id, origin, "goal", "sequential")
            .await
            .unwrap();
        db.append_plan_version(id, 1, None, None, None)
            .await
            .unwrap();
        db.upsert_plan_node(id, 1, "n1", "first step", "[]", "{}", status, None)
            .await
            .unwrap();
    }

    fn insert(id: &str, node: &str) -> PlanNodeUpsertParams {
        PlanNodeUpsertParams {
            mode: PlanNodeUpsertMode::Insert,
            update: None,
            insert: Some(InsertPlanNodeInput {
                plan_session_id: id.into(),
                plan_version: 1,
                node_id: node.into(),
                description: "a step the user added".into(),
                depends_on: vec![],
            }),
            status: None,
            delete: None,
        }
    }

    #[tokio::test]
    async fn plan_node_update_insert_list_and_approve() {
        let (gs, db) = gateway_with_memory_db().await;
        seed_plan(&db, "ps1", None, "pending").await;
        let updated = tool_json(
            &plan_node_upsert(
                gs.server_state(),
                PlanNodeUpsertParams {
                    mode: PlanNodeUpsertMode::Update,
                    update: Some(UpdatePlanNodeInput {
                        plan_session_id: "ps1".into(),
                        plan_version: 1,
                        node_id: "n1".into(),
                        description: "edited description".into(),
                    }),
                    insert: None,
                    status: None,
                    delete: None,
                },
            )
            .await,
        );
        assert_eq!(updated["success"], true, "{updated}");
        let inserted = tool_json(&plan_node_upsert(gs.server_state(), insert("ps1", "n2")).await);
        assert_eq!(inserted["success"], true, "{inserted}");

        let nodes = body(
            get_plan_nodes(
                State(gs.clone()),
                peer(),
                HeaderMap::new(),
                Path("ps1".to_string()),
                Query(PlanVersionQuery { version: 1 }),
            )
            .await,
        )
        .await;
        let nodes = nodes["data"]
            .as_array()
            .unwrap_or_else(|| panic!("{nodes}"));
        let by_id = |id: &str| nodes.iter().find(|n| n["node_id"] == id).unwrap().clone();
        assert_eq!(by_id("n1")["description"], "edited description");
        assert_eq!(by_id("n2")["status"], "pending");

        let bad_status = tool_json(
            &plan_node_status(
                gs.server_state(),
                SetPlanNodeStatusInput {
                    plan_session_id: "ps1".into(),
                    plan_version: 1,
                    node_id: "n1".into(),
                    status: "bogus".into(),
                },
            )
            .await,
        );
        assert_eq!(bad_status["success"], false, "{bad_status}");

        let set_status = tool_json(
            &plan_node_status(
                gs.server_state(),
                SetPlanNodeStatusInput {
                    plan_session_id: "ps1".into(),
                    plan_version: 1,
                    node_id: "n1".into(),
                    status: "completed".into(),
                },
            )
            .await,
        );
        assert_eq!(set_status["success"], true, "{set_status}");
        let rows = db.load_plan_nodes_with_status("ps1", 1).await.unwrap();
        assert_eq!(
            rows.iter().find(|r| r.node_id == "n1").unwrap().status,
            "completed"
        );

        let deleted = tool_json(
            &plan_node_delete(
                gs.server_state(),
                DeletePlanNodeInput {
                    plan_session_id: "ps1".into(),
                    plan_version: 1,
                    node_id: "n2".into(),
                },
            )
            .await,
        );
        assert_eq!(deleted["data"], true, "{deleted}");
        let deleted_again = tool_json(
            &plan_node_delete(
                gs.server_state(),
                DeletePlanNodeInput {
                    plan_session_id: "ps1".into(),
                    plan_version: 1,
                    node_id: "n2".into(),
                },
            )
            .await,
        );
        assert_eq!(deleted_again["data"], false, "{deleted_again}");

        seed_plan(&db, "ps-gate", None, "blocked_on_approval").await;
        tool_json(&plan_node_upsert(gs.server_state(), insert("ps-gate", "n-new")).await);
        let rows = db.load_plan_nodes_with_status("ps-gate", 1).await.unwrap();
        assert_eq!(
            rows.iter().find(|r| r.node_id == "n-new").unwrap().status,
            "blocked_on_approval",
            "a node inserted into an unapproved plan must not be immediately runnable"
        );
        let approved = tool_json(
            &plan_nodes_approve(
                gs.server_state(),
                PlanNodesApproveParams {
                    plan_session_id: "ps-gate".into(),
                },
            )
            .await,
        );
        assert_eq!(approved["data"], 2, "{approved}");
    }

    #[tokio::test]
    async fn plan_upsert_rejects_a_mode_without_its_payload() {
        let (gs, _db) = gateway_with_memory_db().await;
        let out = tool_json(
            &plan_node_upsert(
                gs.server_state(),
                PlanNodeUpsertParams {
                    mode: PlanNodeUpsertMode::Update,
                    update: None,
                    insert: None,
                    status: None,
                    delete: None,
                },
            )
            .await,
        );
        assert_eq!(out["success"], false, "{out}");
    }

    #[tokio::test]
    async fn plan_counts_and_latest_for_chat_routes() {
        let (gs, db) = gateway_with_memory_db().await;
        seed_plan(&db, "ps-count", Some("chat-x"), "pending").await;
        let counts = body(
            get_plan_open_task_counts(
                State(gs.clone()),
                peer(),
                HeaderMap::new(),
                Query(SessionIdsQuery {
                    session_ids: Some("chat-x,chat-y".into()),
                }),
            )
            .await,
        )
        .await;
        assert_eq!(counts["data"]["chat-x"], 1, "{counts}");
        assert!(counts["data"].get("chat-y").is_none());

        let latest = body(
            get_latest_plan_for_chat(
                State(gs.clone()),
                peer(),
                HeaderMap::new(),
                Path("chat-x".to_string()),
            )
            .await,
        )
        .await;
        assert_eq!(latest["data"]["plan_session_id"], "ps-count", "{latest}");
        assert_eq!(latest["data"]["plan_version"], 1);
        let none = body(
            get_latest_plan_for_chat(
                State(gs),
                peer(),
                HeaderMap::new(),
                Path("chat-none".to_string()),
            )
            .await,
        )
        .await;
        assert!(none["data"].is_null(), "{none}");
    }

    #[tokio::test]
    async fn gui_run_start_finish_list_get() {
        let (gs, _db) = gateway_with_memory_db().await;
        let started = tool_json(
            &gui_run_start(
                gs.server_state(),
                StartGuiRunInput {
                    run_id: "gui-1".into(),
                    workflow_name: "submit".into(),
                    planned_steps: Some(2),
                    command: None,
                    repo: None,
                    worktree: None,
                    model: Some("m".into()),
                },
            )
            .await,
        );
        assert_eq!(started["success"], true, "{started}");
        let finished = tool_json(
            &gui_run_finish(
                gs.server_state(),
                FinishGuiRunInput {
                    run_id: "gui-1".into(),
                    success: false,
                    completed_steps: Some(1),
                    error: Some("boom".into()),
                    cost_usd: Some(0.25),
                    tokens_in: None,
                    tokens_out: None,
                    task_id: None,
                },
            )
            .await,
        );
        assert_eq!(finished["success"], true, "{finished}");

        let list = body(
            get_gui_runs(
                State(gs.clone()),
                peer(),
                HeaderMap::new(),
                Query(LimitQuery {
                    limit: Some(10),
                    project_id: None,
                    repository_id: None,
                }),
            )
            .await,
        )
        .await;
        let runs = list["data"].as_array().unwrap_or_else(|| panic!("{list}"));
        assert_eq!(runs.len(), 1);
        assert_eq!(runs[0]["status"], "failed");
        assert_eq!(runs[0]["model"], "m");
        let one = body(
            get_gui_run(
                State(gs.clone()),
                peer(),
                HeaderMap::new(),
                Path("gui-1".to_string()),
            )
            .await,
        )
        .await;
        assert_eq!(one["data"]["last_error"], "boom", "{one}");
        assert_eq!(one["data"]["cost_usd"], 0.25);
        let missing = body(
            get_gui_run(
                State(gs),
                peer(),
                HeaderMap::new(),
                Path("nope".to_string()),
            )
            .await,
        )
        .await;
        assert!(missing["data"].is_null(), "{missing}");
    }

    #[tokio::test]
    async fn activity_route_applies_the_filter() {
        let (gs, db) = gateway_with_memory_db().await;
        for (ts, agent) in [(1, "A1"), (2, "A2"), (3, "A1")] {
            db.insert_activity_log_row(ts, Some(agent), None, "TaskCompleted", "s", "{}")
                .await
                .unwrap();
        }
        let out = body(
            get_activity(
                State(gs),
                peer(),
                HeaderMap::new(),
                Query(ActivityQuery {
                    agent_id: Some("A1".into()),
                    kind: None,
                    session_id: None,
                    project_id: None,
                    repository_id: None,
                    task_id: None,
                    limit: Some(10),
                    before_id: None,
                }),
            )
            .await,
        )
        .await;
        let ts: Vec<i64> = out["data"]
            .as_array()
            .unwrap_or_else(|| panic!("{out}"))
            .iter()
            .map(|r| r["ts_ms"].as_i64().unwrap())
            .collect();
        assert_eq!(ts, vec![3, 1]);
    }

    #[tokio::test]
    async fn activity_route_filters_project_repo_task_and_exposes_cost() {
        let (gs, db) = gateway_with_memory_db().await;
        db.insert_activity_log_row(
            10,
            Some("A1"),
            None,
            "CostIncurred",
            "hit",
            r#"{"CostIncurred":{"cost_usd":0.15,"project_id":"p1","repository_id":"r1","task_id":42}}"#,
        )
        .await
        .unwrap();
        db.insert_activity_log_row(
            20,
            Some("A1"),
            None,
            "CostIncurred",
            "miss",
            r#"{"CostIncurred":{"cost_usd":0.99,"project_id":"p2","repository_id":"r1","task_id":42}}"#,
        )
        .await
        .unwrap();
        let out = body(
            get_activity(
                State(gs),
                peer(),
                HeaderMap::new(),
                Query(ActivityQuery {
                    agent_id: None,
                    kind: None,
                    session_id: None,
                    project_id: Some("p1".into()),
                    repository_id: Some("r1".into()),
                    task_id: Some("42".into()),
                    limit: Some(10),
                    before_id: None,
                }),
            )
            .await,
        )
        .await;
        let rows = out["data"].as_array().unwrap_or_else(|| panic!("{out}"));
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0]["ts_ms"], 10);
        assert_eq!(rows[0]["cost_usd"], 0.15);
    }

    #[tokio::test]
    async fn context_budget_reads_the_latest_interaction() {
        let (gs, db) = gateway_with_memory_db().await;
        db.log_interaction("s1", None, "p", "r", "m", Some(0), Some(30), Some(12))
            .await
            .unwrap();
        let none = body(
            get_context_budget(
                State(gs.clone()),
                peer(),
                HeaderMap::new(),
                Query(SessionQuery { session_id: None }),
            )
            .await,
        )
        .await;
        assert_eq!(none["data"]["used_tokens"], 0, "{none}");
        assert!(none["data"]["max_context_tokens"].as_u64().unwrap() > 0);
        let out = body(
            get_context_budget(
                State(gs),
                peer(),
                HeaderMap::new(),
                Query(SessionQuery {
                    session_id: Some("s1".into()),
                }),
            )
            .await,
        )
        .await;
        assert_eq!(out["data"]["used_tokens"], 42, "{out}");
    }

    #[tokio::test]
    async fn orchestrator_routes_are_profile_gated() {
        let named = ServerState::new_test().await.with_profile(
            crate::profiles::ActiveProfile::resolve(&["mesh"]).expect("mesh profile"),
        );
        let gs = GatewayState::for_test_with_state(named, HashSet::new()).await;
        let denied = body(get_hopper_list(State(gs), peer(), HeaderMap::new()).await).await;
        assert_eq!(denied["error"]["code"], "tool_not_in_profile", "{denied}");
        let orch = ServerState::new_test().await.with_profile(
            crate::profiles::ActiveProfile::resolve(&["orchestrator"]).expect("orchestrator"),
        );
        let gs = GatewayState::for_test_with_state(orch, HashSet::new()).await;
        let served = body(get_hopper_list(State(gs), peer(), HeaderMap::new()).await).await;
        assert_ne!(served["error"]["code"], "tool_not_in_profile", "{served}");
    }

    #[tokio::test]
    async fn submit_list_mesh_policy_subagent_tree_and_approvals_routes_round_trip() {
        let (gs, _db) = gateway_with_memory_db().await;
        let submitted = body(
            post_submit_task(
                State(gs.clone()),
                peer(),
                HeaderMap::new(),
                Json(serde_json::json!({
                    "description": "remote routed task",
                })),
            )
            .await,
        )
        .await;
        let task_id = submitted["data"]["task_id"]
            .as_u64()
            .unwrap_or_else(|| panic!("{submitted}"));

        let listed =
            body(get_orchestrator_tasks(State(gs.clone()), peer(), HeaderMap::new()).await).await;
        assert_eq!(listed["data"]["tasks"][0]["id"], task_id, "{listed}");

        let policy_resp = body(
            post_mesh_policy(
                State(gs.clone()),
                peer(),
                HeaderMap::new(),
                Json(serde_json::json!({
                    "task_id": task_id,
                    "policy": "local_only",
                })),
            )
            .await,
        )
        .await;
        assert_eq!(policy_resp["data"]["ok"], true, "{policy_resp}");

        let tree_resp =
            body(get_subagent_tree(State(gs.clone()), peer(), HeaderMap::new()).await).await;
        assert!(tree_resp["data"]["tree"].is_array(), "{tree_resp}");

        let approvals_resp =
            body(get_pending_approvals(State(gs), peer(), HeaderMap::new()).await).await;
        assert!(
            approvals_resp["data"]["approvals"].is_array(),
            "{approvals_resp}"
        );
    }

    #[tokio::test]
    async fn hopper_submit_backlog_run_now_and_dispatch_link_orch_task() {
        let (gs, _db) = gateway_with_memory_db().await;
        let state = gs.server_state();

        // 1. Backlog default stays in inbox with backlog_not_dispatched.
        let backlog_raw = hopper_submit(
            state,
            HopperSubmitParams {
                intent: "Backlog task".into(),
                affinity: vec![],
                session_id: Some("sess-758".into()),
                priority: Some(1),
                project_id: None,
                repository_id: None,
                dispatch_mode: None,
            },
        )
        .await;
        let backlog: Value = serde_json::from_str(&backlog_raw).expect("json");
        assert_eq!(backlog["success"], true, "{backlog}");
        assert_eq!(backlog["data"]["state"], "inbox");
        assert_eq!(backlog["data"]["queue_reason"], "backlog_not_dispatched");
        assert!(backlog["data"]["orch_task_id"].is_null());
        let backlog_id = backlog["data"]["item_id"].as_str().unwrap().to_string();

        // 2. Explicit hopper_dispatch promotes backlog item into Orchestrator.
        let dispatched_raw = hopper_dispatch(
            state,
            HopperItemParams {
                item_id: backlog_id.clone(),
            },
        )
        .await;
        let dispatched: Value = serde_json::from_str(&dispatched_raw).expect("json");
        assert_eq!(dispatched["success"], true, "{dispatched}");
        assert_eq!(dispatched["data"]["state"], "assigned");
        assert_eq!(dispatched["data"]["queue_reason"], "running");
        assert!(dispatched["data"]["orch_task_id"].as_u64().is_some());

        // 3. run_now dispatches immediately on submit.
        let now_raw = hopper_submit(
            state,
            HopperSubmitParams {
                intent: "Immediate task".into(),
                affinity: vec![],
                session_id: Some("sess-758".into()),
                priority: Some(2),
                project_id: None,
                repository_id: None,
                dispatch_mode: Some("run_now".into()),
            },
        )
        .await;
        let now: Value = serde_json::from_str(&now_raw).expect("json");
        assert_eq!(now["success"], true, "{now}");
        assert_eq!(now["data"]["state"], "assigned");
        assert_eq!(now["data"]["queue_reason"], "running");
        assert!(now["data"]["orch_task_id"].as_u64().is_some());
    }

    #[tokio::test]
    async fn subagent_batch_spawn_rejects_readonly_repo() {
        let state = ServerState::new_test().await;
        let ro_ctx = crate::effective_repo::EffectiveRepoContext {
            project_id: Some("proj-ro".into()),
            repository_id: "repo-ro".into(),
            repo_root: state.repository.root.clone(),
            access_mode: vox_orchestrator_types::project_capsule::CapsuleRepoMode::ReadOnly,
            scoped_instructions: String::new(),
            pinned_kb_shards: vec![],
        };
        let out = crate::effective_repo::CURRENT_EFFECTIVE_REPO
            .scope(
                ro_ctx,
                subagent_batch_spawn(
                    &state,
                    SubagentBatchSpawnParams {
                        children: vec![SubagentBatchChildInput {
                            name: "child-a".into(),
                            prompt: "do work".into(),
                            worktree_path: "wt-a".into(),
                            branch: "feat/a".into(),
                        }],
                        project_id: None,
                        repository_id: None,
                        session_id: None,
                    },
                ),
            )
            .await;
        let json = tool_json(&out);
        assert_eq!(json["success"], false, "{json}");
        assert!(
            json["error"]
                .as_str()
                .unwrap_or_default()
                .contains("READ_ONLY_REPO"),
            "{json}"
        );
    }

    #[tokio::test]
    async fn subagent_batch_spawn_rejects_duplicates_traversal_and_bad_branch() {
        let err_empty = validate_batch_children(vec![])
            .err()
            .expect("empty rejected");
        assert!(err_empty.contains("empty"), "{err_empty}");

        let err_dup = validate_batch_children(vec![
            SubagentBatchChildInput {
                name: "dup".into(),
                prompt: "p1".into(),
                worktree_path: "wt-1".into(),
                branch: "b-1".into(),
            },
            SubagentBatchChildInput {
                name: "dup".into(),
                prompt: "p2".into(),
                worktree_path: "wt-2".into(),
                branch: "b-2".into(),
            },
        ])
        .err()
        .expect("dup name rejected");
        assert!(err_dup.contains("duplicate"), "{err_dup}");

        let err_trav = validate_batch_children(vec![SubagentBatchChildInput {
            name: "a".into(),
            prompt: "p".into(),
            worktree_path: "../escape".into(),
            branch: "b-1".into(),
        }])
        .err()
        .expect("traversal rejected");
        assert!(err_trav.contains("escape"), "{err_trav}");

        let err_abs = validate_batch_children(vec![SubagentBatchChildInput {
            name: "a".into(),
            prompt: "p".into(),
            worktree_path: "/tmp/escape".into(),
            branch: "b-1".into(),
        }])
        .err()
        .expect("absolute path rejected");
        assert!(err_abs.contains("relative"), "{err_abs}");

        for bad_branch in [
            "-flag",
            "a..b",
            "bad branch",
            "foo.lock",
            "a/.hidden",
            "a/foo.lock",
            "@",
            "a/@",
            "a//b",
            "a/",
            "/a",
        ] {
            assert!(
                validate_branch_name(bad_branch).is_err(),
                "expected branch '{bad_branch}' to be rejected"
            );
        }

        let err_nested = validate_batch_children(vec![
            SubagentBatchChildInput {
                name: "parent".into(),
                prompt: "p1".into(),
                worktree_path: "wt-a".into(),
                branch: "feat/parent".into(),
            },
            SubagentBatchChildInput {
                name: "child".into(),
                prompt: "p2".into(),
                worktree_path: "wt-a/sub".into(),
                branch: "feat/child".into(),
            },
        ])
        .err()
        .expect("nested worktree rejected");
        assert!(err_nested.contains("overlapping nested"), "{err_nested}");
    }

    #[tokio::test]
    async fn hopper_submit_run_now_rejected_on_readonly_repo() {
        let (gs, _db) = gateway_with_memory_db().await;
        let state = gs.server_state();
        let ro_ctx = crate::effective_repo::EffectiveRepoContext {
            project_id: Some("proj-ro".into()),
            repository_id: "repo-ro".into(),
            repo_root: state.repository.root.clone(),
            access_mode: vox_orchestrator_types::project_capsule::CapsuleRepoMode::ReadOnly,
            scoped_instructions: String::new(),
            pinned_kb_shards: vec![],
        };
        let out = crate::effective_repo::CURRENT_EFFECTIVE_REPO
            .scope(
                ro_ctx,
                hopper_submit(
                    state,
                    HopperSubmitParams {
                        intent: "should be denied".into(),
                        affinity: vec![],
                        session_id: None,
                        priority: None,
                        project_id: None,
                        repository_id: None,
                        dispatch_mode: Some("run_now".into()),
                    },
                ),
            )
            .await;
        let json = tool_json(&out);
        assert_eq!(json["success"], false, "{json}");
        assert!(
            json["error"]
                .as_str()
                .unwrap_or_default()
                .contains("READ_ONLY_REPO"),
            "{json}"
        );
        assert!(
            hopper_for(state).inbox().await.is_empty(),
            "rejected run_now must not persist a hopper item"
        );
        let ro_check = crate::effective_repo::EffectiveRepoContext {
            project_id: Some("proj-ro".into()),
            repository_id: "repo-ro".into(),
            repo_root: state.repository.root.clone(),
            access_mode: vox_orchestrator_types::project_capsule::CapsuleRepoMode::ReadOnly,
            scoped_instructions: String::new(),
            pinned_kb_shards: vec![],
        };
        assert!(
            crate::effective_repo::check_readonly_denial(
                "vox_hopper_dispatch",
                &serde_json::json!({}),
                &ro_check,
            )
            .is_some(),
            "vox_hopper_dispatch must be denied on ReadOnly binding"
        );
        assert!(
            crate::effective_repo::check_readonly_denial(
                "vox_hopper_submit",
                &serde_json::json!({ "dispatch_mode": "run_now" }),
                &ro_check,
            )
            .is_some(),
            "vox_hopper_submit(run_now) must be denied on ReadOnly binding"
        );
        assert!(
            crate::effective_repo::check_readonly_denial(
                "vox_hopper_submit",
                &serde_json::json!({ "dispatch_mode": "backlog" }),
                &ro_check,
            )
            .is_none(),
            "vox_hopper_submit(backlog) must stay allowed on ReadOnly binding"
        );
    }

    #[cfg(unix)]
    #[tokio::test]
    async fn subagent_batch_spawn_rejects_symlink_escape() {
        let repo = tempfile::tempdir().expect("repo");
        let outside = tempfile::tempdir().expect("outside");
        let init = std::process::Command::new("git")
            .arg("init")
            .arg(repo.path())
            .output()
            .expect("git init");
        assert!(init.status.success());
        let vox_dir = repo.path().join(".vox");
        std::fs::create_dir_all(&vox_dir).expect("mkdir .vox");
        std::os::unix::fs::symlink(outside.path(), vox_dir.join("worktrees"))
            .expect("symlink worktrees");

        let state = ServerState::new_test().await;
        let ctx = crate::effective_repo::EffectiveRepoContext {
            project_id: None,
            repository_id: "repo-sym".into(),
            repo_root: repo.path().to_path_buf(),
            access_mode:
                vox_orchestrator_types::project_capsule::CapsuleRepoMode::WorkspaceIsolated,
            scoped_instructions: String::new(),
            pinned_kb_shards: vec![],
        };
        let out = crate::effective_repo::CURRENT_EFFECTIVE_REPO
            .scope(
                ctx,
                subagent_batch_spawn(
                    &state,
                    SubagentBatchSpawnParams {
                        children: vec![SubagentBatchChildInput {
                            name: "escape".into(),
                            prompt: "do work".into(),
                            worktree_path: "wt-a".into(),
                            branch: "feat/a".into(),
                        }],
                        project_id: None,
                        repository_id: None,
                        session_id: None,
                    },
                ),
            )
            .await;
        let json = tool_json(&out);
        assert_eq!(json["success"], false, "{json}");
        assert!(
            json["error"]
                .as_str()
                .unwrap_or_default()
                .contains("symlink"),
            "{json}"
        );
    }

    #[tokio::test]
    async fn subagent_batch_spawn_rolls_back_branch_and_agent_on_failure() {
        let repo = tempfile::tempdir().expect("repo");
        assert!(
            std::process::Command::new("git")
                .args(["init"])
                .current_dir(repo.path())
                .output()
                .expect("git init")
                .status
                .success()
        );
        std::fs::write(repo.path().join("README.md"), "init\n").expect("write");
        assert!(
            std::process::Command::new("git")
                .args(["config", "user.email", "test@example.com"])
                .current_dir(repo.path())
                .output()
                .expect("git email")
                .status
                .success()
        );
        assert!(
            std::process::Command::new("git")
                .args(["config", "user.name", "Test"])
                .current_dir(repo.path())
                .output()
                .expect("git name")
                .status
                .success()
        );
        assert!(
            std::process::Command::new("git")
                .args(["add", "README.md"])
                .current_dir(repo.path())
                .output()
                .expect("git add")
                .status
                .success()
        );
        assert!(
            std::process::Command::new("git")
                .args(["commit", "-m", "init"])
                .current_dir(repo.path())
                .output()
                .expect("git commit")
                .status
                .success()
        );
        // Pre-create branch for child 2 so its `git worktree add -b feat/b` fails.
        assert!(
            std::process::Command::new("git")
                .args(["branch", "feat/b"])
                .current_dir(repo.path())
                .output()
                .expect("git branch")
                .status
                .success()
        );

        let state = ServerState::new_test().await;
        let agents_before = state.orchestrator.agent_ids().len();
        let ctx = crate::effective_repo::EffectiveRepoContext {
            project_id: Some("p-rb".into()),
            repository_id: "repo-rb".into(),
            repo_root: repo.path().to_path_buf(),
            access_mode:
                vox_orchestrator_types::project_capsule::CapsuleRepoMode::WorkspaceIsolated,
            scoped_instructions: String::new(),
            pinned_kb_shards: vec![],
        };
        let out = crate::effective_repo::CURRENT_EFFECTIVE_REPO
            .scope(
                ctx,
                subagent_batch_spawn(
                    &state,
                    SubagentBatchSpawnParams {
                        children: vec![
                            SubagentBatchChildInput {
                                name: "child-ok".into(),
                                prompt: "first".into(),
                                worktree_path: "wt-ok".into(),
                                branch: "feat/ok".into(),
                            },
                            SubagentBatchChildInput {
                                name: "child-fail".into(),
                                prompt: "second".into(),
                                worktree_path: "wt-fail".into(),
                                branch: "feat/b".into(),
                            },
                        ],
                        project_id: None,
                        repository_id: None,
                        session_id: None,
                    },
                ),
            )
            .await;
        let json = tool_json(&out);
        assert_eq!(json["success"], false, "{json}");
        assert!(!repo.path().join(".vox/worktrees/wt-ok").exists());
        let branch_check = std::process::Command::new("git")
            .args(["show-ref", "--verify", "refs/heads/feat/ok"])
            .current_dir(repo.path())
            .output()
            .expect("show-ref");
        assert!(
            !branch_check.status.success(),
            "rollback must delete branch feat/ok"
        );
        assert_eq!(
            state.orchestrator.agent_ids().len(),
            agents_before,
            "rollback must retire spawned agents"
        );
    }

    #[tokio::test]
    async fn subagent_batch_spawn_rejects_non_git_repo() {
        let dir = tempfile::tempdir().expect("tempdir");
        let state = ServerState::new_test().await;
        let ctx = crate::effective_repo::EffectiveRepoContext {
            project_id: None,
            repository_id: "repo-nogit".into(),
            repo_root: dir.path().to_path_buf(),
            access_mode:
                vox_orchestrator_types::project_capsule::CapsuleRepoMode::WorkspaceIsolated,
            scoped_instructions: String::new(),
            pinned_kb_shards: vec![],
        };
        let out = crate::effective_repo::CURRENT_EFFECTIVE_REPO
            .scope(
                ctx,
                subagent_batch_spawn(
                    &state,
                    SubagentBatchSpawnParams {
                        children: vec![SubagentBatchChildInput {
                            name: "child-a".into(),
                            prompt: "do work".into(),
                            worktree_path: "wt-a".into(),
                            branch: "feat/a".into(),
                        }],
                        project_id: None,
                        repository_id: None,
                        session_id: None,
                    },
                ),
            )
            .await;
        let json = tool_json(&out);
        assert_eq!(json["success"], false, "{json}");
        assert!(
            json["error"]
                .as_str()
                .unwrap_or_default()
                .contains("git repository required"),
            "{json}"
        );
    }

    #[tokio::test]
    async fn shared_hopper_roundtrip_and_task_edit_retry() {
        let (gs, _db) = gateway_with_memory_db().await;
        let state = gs.server_state();
        let orch_hopper = state.orchestrator.hopper();
        let submitted = tool_json(
            &hopper_submit(
                state,
                HopperSubmitParams {
                    intent: "Shared hopper task".into(),
                    affinity: vec![],
                    session_id: Some("sess-shared".into()),
                    priority: Some(1),
                    project_id: None,
                    repository_id: None,
                    dispatch_mode: Some("run_now".into()),
                },
            )
            .await,
        );
        assert_eq!(submitted["success"], true, "{submitted}");
        let item_id = submitted["data"]["item_id"].as_str().unwrap().to_string();
        let orig_task_id = submitted["data"]["orch_task_id"]
            .as_u64()
            .expect("orch_task_id");

        // Same runtime hopper instance sees the submitted item directly.
        assert!(
            orch_hopper
                .assigned()
                .await
                .iter()
                .any(|i| i.item_id.0 == item_id && i.orch_task_id == Some(orig_task_id))
        );

        let edited = tool_json(
            &task_edit_spec(
                state,
                TaskEditSpecRpcParams {
                    task_id: orig_task_id,
                    description: Some("Updated spec".into()),
                    repository_id: Some("repo-s2".into()),
                    clear_repository_id: None,
                    priority: Some(2),
                    write_files: Some(vec!["src/a.rs".into()]),
                    read_files: Some(vec!["src/b.rs".into()]),
                    depends_on: Some(vec![]),
                },
            )
            .await,
        );
        assert_eq!(edited["success"], true, "{edited}");

        let task_after = state
            .orchestrator
            .all_tasks()
            .into_iter()
            .find(|t| t.id.0 == orig_task_id)
            .expect("task present");
        assert_eq!(task_after.description, "Updated spec");
        assert_eq!(task_after.repository_id.as_deref(), Some("repo-s2"));
        assert_eq!(
            task_after.priority,
            vox_orchestrator::types::TaskPriority::Urgent
        );
        assert_eq!(task_after.file_manifest.len(), 2);

        let retried = tool_json(
            &task_retry(
                state,
                TaskRetryRpcParams {
                    task_id: orig_task_id,
                    project_id: None,
                    repository_id: None,
                    session_id: None,
                },
            )
            .await,
        );
        assert_eq!(retried["success"], true, "{retried}");
        let new_task_id = retried["data"]["task_id"].as_u64().expect("new task_id");
        assert_ne!(new_task_id, orig_task_id);
        assert_eq!(retried["data"]["hopper_item_id"], item_id);
        assert!(
            orch_hopper
                .assigned()
                .await
                .iter()
                .any(|i| i.item_id.0 == item_id && i.orch_task_id == Some(new_task_id))
        );
    }

    #[test]
    fn filter_gui_run_rows_by_scope_isolates_project_and_repo() {
        let tmp = tempfile::tempdir().expect("tempdir");
        let alpha_root = tmp.path().join("alpha");
        let beta_root = tmp.path().join("beta");
        std::fs::create_dir_all(alpha_root.join(".git")).expect("alpha git");
        std::fs::create_dir_all(beta_root.join(".git")).expect("beta git");
        let store = vox_repository::ProjectCapsuleStore::for_workspace_root(tmp.path());
        store
            .save(&vox_repository::CapsuleManifestRecord {
                project_id: "proj-alpha".into(),
                slug: "alpha".into(),
                display_name: "Alpha".into(),
                priority_tier: "foreground_interactive".into(),
                repo_bindings: vec![vox_repository::RepoBindingRecord {
                    repository_id: "repo-alpha".into(),
                    root_path: alpha_root.clone(),
                    access_mode: "workspace_isolated".into(),
                    integration_bookmark: "main".into(),
                    verification_cmd: None,
                }],
                scoped_instructions: String::new(),
                pinned_kb_shards: Vec::new(),
                protected_bookmarks: vec!["main".into()],
                created_at_ms: 1,
                archived: false,
            })
            .expect("save alpha");
        let mk_row = |id: &str, repo: Option<&str>, wt: Option<&str>| vox_db::AgentRunRow {
            run_id: id.into(),
            workflow_name: "build".into(),
            command: None,
            repo: repo.map(str::to_string),
            worktree: wt.map(str::to_string),
            model: None,
            status: "completed".into(),
            planned_steps: 1,
            completed_steps: 1,
            cost_usd: 0.0,
            tokens_in: 0,
            tokens_out: 0,
            logs_ref: None,
            artifacts_json: "[]".into(),
            approval_ref: None,
            started_at_ms: 0,
            updated_at_ms: 0,
            completed_at_ms: None,
            last_error: None,
        };
        let rows = vec![
            mk_row("r-alpha-id", Some("repo-alpha"), None),
            mk_row(
                "r-alpha-wt",
                None,
                Some(&alpha_root.join(".vox/worktrees/w1").to_string_lossy()),
            ),
            mk_row(
                "r-alpha-prefix-collision",
                None,
                Some(&tmp.path().join("alpha2/worktree").to_string_lossy()),
            ),
            mk_row(
                "r-alpha-traversal",
                None,
                Some(&alpha_root.join(".vox/../../alpha2/wt").to_string_lossy()),
            ),
            mk_row("r-beta", Some("repo-beta"), None),
        ];
        let unscoped = filter_gui_run_rows_by_scope(rows.clone(), Some(tmp.path()), None, None);
        assert_eq!(unscoped.len(), 5);
        let alpha_only =
            filter_gui_run_rows_by_scope(rows.clone(), Some(tmp.path()), Some("proj-alpha"), None);
        let ids: Vec<&str> = alpha_only.iter().map(|r| r.run_id.as_str()).collect();
        assert_eq!(ids, vec!["r-alpha-id", "r-alpha-wt"]);
        let missing_proj =
            filter_gui_run_rows_by_scope(rows.clone(), Some(tmp.path()), Some("no-such"), None);
        assert!(missing_proj.is_empty());
        let unbound = filter_gui_run_rows_by_scope(
            rows,
            Some(tmp.path()),
            Some("proj-alpha"),
            Some("repo-beta"),
        );
        assert!(unbound.is_empty());
    }
}
