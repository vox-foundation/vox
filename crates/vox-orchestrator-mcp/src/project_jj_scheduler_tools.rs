//! Typed MCP tools for One-Tab-Per-Project capsules, colocated `jj` workspace
//! status / operation restore, and pity-timer scheduler telemetry (`704-02`,
//! `CDX-03`).
//!
//! ## Security / Guard Policy (`CDX-03`)
//! - `vox_project_capsule_upsert`: registered in `permission-modes.v2.yaml` +
//!   `permission_modes.rs::RISK_CLASSES` as `class: mutating`,
//!   `reversible: true`, `always_requires_approval: false`.
//! - `vox_jj_op_restore`: registered in `permission-modes.v2.yaml` +
//!   `permission_modes.rs::RISK_CLASSES` as `class: destructive`,
//!   `reversible: false`, `always_requires_approval: true` (always parks for
//!   human approval, even under `accept_all` or persisted allowlists).
//! - **`scope_guard::WRITE_TOOLS` & `lock_guard`:** Neither write tool is added
//!   to `scope_guard::WRITE_TOOLS` because neither accepts arbitrary
//!   caller-supplied `PATH_ARG_KEYS`: `vox_project_capsule_upsert` strictly
//!   enforces `[a-z0-9_-]` slug confinement inside `<repo_root>/.vox/projects/`,
//!   and `vox_jj_op_restore` operates repo-wide behind
//!   `always_requires_approval: true`. If any future variant accepts a file path
//!   argument, it MUST be added to `scope_guard::WRITE_TOOLS`.
//! - **`tool_aliases`:** Zero aliases exist in `tool_aliases_wire.rs` for any
//!   of these 5 canonical tool names so no alternate name can bypass the gate.

use crate::params::ToolResult;
use crate::server_state::ServerState;
use serde::{Deserialize, Serialize};
use vox_orchestrator::pity_dispatcher::PityQueueItemDto;
use vox_orchestrator::project_coordinator::{capsule_from_record, capsule_to_record};
use vox_orchestrator::vcs_bridge;
use vox_orchestrator_types::pity_types::PitySchedulePolicy;
use vox_orchestrator_types::project_capsule::{ProjectCapsuleV1, validate_project_slug};
use vox_repository::ProjectCapsuleStore;

/// Wire payload returned by `vox_jj_workspace_status`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct JjWorkspaceStatusDto {
    pub repo_root: String,
    pub feature_enabled: bool,
    pub change_id: Option<String>,
    pub commit_id: Option<String>,
    pub op_id: Option<String>,
    pub conflict_count: usize,
    pub message: Option<String>,
}

/// Wire payload returned by `vox_scheduler_queue_status`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SchedulerQueueStatusDto {
    pub policy: PitySchedulePolicy,
    pub pending_count: usize,
    pub items: Vec<PityQueueItemDto>,
    pub foreground_share_pct: f32,
    pub active_local_model: Option<String>,
}

fn validate_op_hex(op_id: &str) -> Result<String, String> {
    let trimmed = op_id.trim();
    if trimmed.is_empty() || trimmed.len() > 128 || !trimmed.len().is_multiple_of(2) {
        return Err("op_id must be a non-empty even-length hex string (2..=128 chars)".to_owned());
    }
    if !trimmed.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err(format!("op_id must be hexadecimal: '{trimmed}'"));
    }
    Ok(trimmed.to_ascii_lowercase())
}

/// List all validated [`ProjectCapsuleV1`] manifests under `<repo_root>/.vox/projects/`.
pub async fn project_capsule_list(state: &ServerState) -> String {
    let store = ProjectCapsuleStore::for_workspace_root(&state.repository.root);
    match store.list() {
        Ok(records) => {
            let mut capsules = Vec::with_capacity(records.len());
            for rec in records {
                match capsule_from_record(rec) {
                    Ok(c) => capsules.push(c),
                    Err(e) => {
                        return ToolResult::<()>::err(format!("invalid capsule manifest: {e}"))
                            .to_json();
                    }
                }
            }
            ToolResult::ok(serde_json::json!({ "capsules": capsules })).to_json()
        }
        Err(e) => ToolResult::<()>::err(e).to_json(),
    }
}

/// Persist a validated [`ProjectCapsuleV1`] inside `<repo_root>/.vox/projects/<slug>.json`.
pub async fn project_capsule_upsert(state: &ServerState, args: serde_json::Value) -> String {
    let capsule: ProjectCapsuleV1 = match serde_json::from_value(args) {
        Ok(c) => c,
        Err(e) => return ToolResult::<()>::err(format!("invalid capsule payload: {e}")).to_json(),
    };
    if let Err(e) = validate_project_slug(&capsule.slug) {
        return ToolResult::<()>::err(e).to_json();
    }
    if let Err(e) = validate_project_slug(&capsule.project_id.0) {
        return ToolResult::<()>::err(e).to_json();
    }
    let rec = capsule_to_record(&capsule);
    if let Err(e) = capsule_from_record(rec.clone()) {
        return ToolResult::<()>::err(e.to_string()).to_json();
    }
    let store = ProjectCapsuleStore::for_workspace_root(&state.repository.root);
    match store.save(&rec) {
        Ok(path) => ToolResult::ok(serde_json::json!({
            "slug": capsule.slug,
            "path": path.display().to_string(),
        }))
        .to_json(),
        Err(e) => ToolResult::<()>::err(e).to_json(),
    }
}

/// Return read-only Jujutsu workspace status (via `vox_orchestrator::vcs_bridge`).
pub async fn jj_workspace_status(state: &ServerState, _args: serde_json::Value) -> String {
    let root = &state.repository.root;
    let probe = vcs_bridge::probe_workspace_status(root).await;
    ToolResult::ok(JjWorkspaceStatusDto {
        repo_root: root.display().to_string(),
        feature_enabled: probe.feature_enabled,
        change_id: probe.change_id,
        commit_id: probe.commit_id,
        op_id: probe.op_id,
        conflict_count: probe.conflict_count,
        message: probe.message,
    })
    .to_json()
}

/// Restore a Jujutsu operation checkpoint across the active repository working copy.
/// Always gated behind `always_requires_approval: true` AND `HISTORY_REWRITE_TOOLS` floor.
pub async fn jj_op_restore(state: &ServerState, args: serde_json::Value) -> String {
    if let Some(req_repo) = args.get("repository_id").and_then(|v| v.as_str()) {
        if req_repo != state.repository.repository_id {
            return ToolResult::<()>::err(format!(
                "repository_id mismatch: requested '{req_repo}', active repo is '{}'",
                state.repository.repository_id
            ))
            .to_json();
        }
    }
    let raw_op = args.get("op_id").and_then(|v| v.as_str()).unwrap_or("");
    let op_hex = match validate_op_hex(raw_op) {
        Ok(h) => h,
        Err(e) => return ToolResult::<()>::err(e).to_json(),
    };
    match vcs_bridge::restore_checkpoint(&state.repository.root, &op_hex).await {
        Ok(meta) => ToolResult::ok(serde_json::json!({
            "restored": true,
            "repository_id": state.repository.repository_id,
            "op_id": op_hex,
            "revision": serde_json::to_value(meta).unwrap_or(serde_json::Value::Null),
        }))
        .to_json(),
        Err(e) => ToolResult::<()>::err(e.to_string()).to_json(),
    }
}

/// Return read-only pity-timer scheduler policy and active queue score breakdowns.
pub async fn scheduler_queue_status(state: &ServerState, _args: serde_json::Value) -> String {
    let now_ms = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as u64;
    let snap = state.orchestrator.pity_scheduler_snapshot(now_ms);
    let dto = SchedulerQueueStatusDto {
        policy: snap.policy,
        pending_count: snap.pending_count,
        items: snap.items,
        foreground_share_pct: snap.foreground_share_pct,
        active_local_model: snap.active_local_model,
    };
    ToolResult::ok(dto).to_json()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::floor_gate::plan_gate;
    use crate::permission_modes::PermissionMode;
    use std::path::Path;

    #[test]
    fn op_hex_and_slug_validation_fail_closed() {
        assert!(validate_op_hex("deadbeef0123").is_ok());
        assert!(validate_op_hex("").is_err());
        assert!(validate_op_hex("../bad").is_err());
        assert!(validate_op_hex("zzzz").is_err());
        assert!(validate_project_slug("../escape").is_err());
        assert!(validate_project_slug("alpha-1_ok").is_ok());
    }

    #[test]
    fn hitl_gates_block_op_restore_even_under_accept_all_and_upsert_under_ask() {
        let root = Path::new(".");
        let restore_args = serde_json::json!({ "op_id": "deadbeef" });
        let gate_restore = plan_gate(
            "vox_jj_op_restore",
            &restore_args,
            root,
            PermissionMode::AcceptAll,
        );
        assert!(gate_restore.gated);
        assert!(
            !gate_restore.mode_auto_approved,
            "vox_jj_op_restore must NEVER auto-approve even under AcceptAll"
        );
        assert!(!gate_restore.allowlist_eligible);

        let upsert_args = serde_json::json!({ "slug": "alpha" });
        let gate_upsert_ask = plan_gate(
            "vox_project_capsule_upsert",
            &upsert_args,
            root,
            PermissionMode::Ask,
        );
        assert!(gate_upsert_ask.gated);
        assert!(
            !gate_upsert_ask.mode_auto_approved,
            "vox_project_capsule_upsert must park under Ask"
        );

        let gate_upsert_edits = plan_gate(
            "vox_project_capsule_upsert",
            &upsert_args,
            root,
            PermissionMode::AcceptEdits,
        );
        assert!(gate_upsert_edits.gated);
        assert!(gate_upsert_edits.mode_auto_approved);
    }

    #[test]
    fn no_tool_aliases_bypass_canonical_names() {
        for name in [
            "vox_project_capsule_list",
            "vox_project_capsule_upsert",
            "vox_jj_workspace_status",
            "vox_jj_op_restore",
            "vox_scheduler_queue_status",
        ] {
            assert_eq!(crate::tool_aliases::canonical_tool_name(name), name);
        }
    }

    #[test]
    fn status_dto_serializes_cleanly() {
        let dto = SchedulerQueueStatusDto {
            policy: PitySchedulePolicy::default(),
            pending_count: 0,
            items: Vec::new(),
            foreground_share_pct: 0.0,
            active_local_model: None,
        };
        let s = serde_json::to_string(&dto).unwrap();
        let back: SchedulerQueueStatusDto = serde_json::from_str(&s).unwrap();
        assert_eq!(back.pending_count, 0);
        assert_eq!(back.policy.starvation_ceiling_ms, 15_000);
        assert_eq!(back.foreground_share_pct, 0.0);
        assert!(back.active_local_model.is_none());
    }

    #[tokio::test]
    async fn scheduler_queue_status_reads_live_orchestrator_pity_snapshot() {
        let state = ServerState::new_test().await;
        state
            .orchestrator
            .spawn_agent("pity-worker")
            .expect("spawn agent");
        state
            .orchestrator
            .submit_task(
                "live-pity-task",
                vec![],
                Some(vox_orchestrator::TaskPriority::Background),
                None,
                None,
            )
            .await
            .expect("submit task");

        let raw = scheduler_queue_status(&state, serde_json::json!({})).await;
        let parsed: serde_json::Value = serde_json::from_str(&raw).expect("valid json");
        assert_eq!(parsed["success"].as_bool(), Some(true));
        let data = &parsed["data"];
        assert_eq!(data["pending_count"].as_u64(), Some(1));
        let items = data["items"].as_array().expect("items array");
        assert_eq!(items.len(), 1);
        assert!(items[0]["task_id"].as_str().is_some());
        assert!(items[0]["agent_source"].as_str().is_some());
        assert!(items[0]["breakdown"]["total_score"].as_f64().is_some());
        assert!(data["foreground_share_pct"].as_f64().is_some());
    }

    #[test]
    fn jj_workspace_status_dto_round_trips() {
        let dto = JjWorkspaceStatusDto {
            repo_root: "/tmp/repo".into(),
            feature_enabled: false,
            change_id: None,
            commit_id: None,
            op_id: None,
            conflict_count: 0,
            message: Some("disabled".into()),
        };
        let s = serde_json::to_string(&dto).unwrap();
        let back: JjWorkspaceStatusDto = serde_json::from_str(&s).unwrap();
        assert_eq!(back, dto);
    }
}
