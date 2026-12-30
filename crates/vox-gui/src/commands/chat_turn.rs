//! The single chat dispatch command.
//!
//! Before this module the composer forked in TypeScript: `task_category ==
//! 'chat'` early-returned to `chat_send_message` (4 fields) while everything
//! else went to `submit_orchestrator_task` (16). Half the composer's controls
//! therefore did nothing on a quick chat. The fork now lives here, as one
//! `match` over one struct.
//!
//! NOTE the frontend still branches — on *store lifecycle*, not on dispatch.
//! See the spec §6: `submitResolved` is the only writer of `taskToSession`,
//! which routes every live agent event to a bubble.

use std::sync::Arc;

use serde::{Deserialize, Serialize};
use tauri::State;

use crate::commands::control_plane::SubmitTaskInput;
use crate::remote::calls::BackendCalls;

/// Routing fields that must exist on both input structs.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum Execution {
    #[default]
    Sync,
    Background,
    /// GUI's `/plan` slash command: issues `vox_plan` with `require_approval:
    /// true` instead of `vox_chat_message`, and returns a `plan_session_id`/
    /// `plan_version` the frontend points `PlanPanel` at.
    Plan,
}

#[derive(Debug, Default, Serialize, Deserialize)]
pub struct ChatTurnInput {
    pub session_id: String,
    pub content: String,
    #[serde(default)]
    pub execution: Execution,
    #[serde(default)]
    pub model_override: Option<String>,
    /// Composer "Run on" tier: local|mesh|cloud|auto. NOT `cognitive_profile`.
    #[serde(default)]
    pub tier: Option<String>,
    #[serde(default)]
    pub clutch: Option<String>,
    #[serde(default)]
    pub risk: Option<String>,
    #[serde(default)]
    pub context_files: Vec<String>,
    #[serde(default)]
    pub active_skill: Option<String>,
    #[serde(default)]
    pub skill_exclusions: Vec<String>,
    #[serde(default)]
    pub grounding_check_enabled: Option<bool>,
    #[serde(default)]
    pub priority: Option<String>,
    #[serde(default)]
    pub dry_run: Option<bool>,
    #[serde(default)]
    pub allow_duplicate: Option<bool>,
    #[serde(default)]
    pub chat_session_id: Option<String>,
    /// Interaction mode from the composer (plan|act|verify). Was dropped
    /// end-to-end pre-fix: forwarded server-side onto
    /// `SubmitTaskInput::mode` -> `enqueue_hints.mode` (see
    /// `control_plane::submit_task_params`) on the background path only —
    /// the sync path has no `mode` concept in `vox_chat_message`.
    #[serde(default)]
    pub mode: Option<String>,
    /// Composer oversight level (`1`..`5`).
    #[serde(default)]
    pub oversight_level: Option<String>,
    /// Composer knowledge retrieval scope (`auto`|`docs`|`code`|`memory`|`off`).
    #[serde(default)]
    pub kb_scope: Option<String>,
    #[serde(default)]
    pub force_research: Option<bool>,
    #[serde(default)]
    pub research_scope: Option<String>,
    #[serde(default)]
    pub research_mode: Option<String>,
    #[serde(default)]
    pub domain_mode: Option<String>,
    #[serde(default)]
    pub site_scope: Option<String>,
    #[serde(default)]
    pub waves: Option<usize>,
    /// Chat In-Place CV Flywheel mode override (`off|auto|dom|vlm|deep_audit`).
    #[serde(default)]
    pub cv_mode: Option<String>,
    /// Chat In-Place CV Flywheel pass budget override (`0..=5`).
    #[serde(default)]
    pub cv_max_passes: Option<u8>,
    /// Explicit workspace target profile override (`auto|vox_app|vox_arch|rust_external|typescript|python|go|general`).
    #[serde(default)]
    pub target_profile: Option<String>,
    /// Explicit MENS spoke routing policy (`auto|base_plus_harness|pin:<spoke>`).
    #[serde(default)]
    pub spoke_policy: Option<String>,
    /// End-to-end ChatHop / telemetry correlation (UUID). GUI mints once per send.
    #[serde(default)]
    pub trace_id: Option<String>,
    /// Per-submit turn id (UUID). Correlates Drive events with ChatHop JSONL.
    #[serde(default)]
    pub turn_id: Option<String>,
    /// Optional Project Capsule scope identifier.
    #[serde(default)]
    pub project_id: Option<String>,
    /// Optional target repository identifier within a capsule or workspace.
    #[serde(default)]
    pub repository_id: Option<String>,
    /// Optional target repository root path on disk.
    #[serde(default)]
    pub repo_root: Option<String>,
    /// Optional bounded `<task_ledger_delta>` context appended to the sync turn preamble.
    #[serde(default)]
    pub task_ledger_delta: Option<String>,
}
#[derive(Debug, Serialize)]
pub struct ChatTurnDto {
    /// `0` on the background branch: that path persists no assistant row.
    pub id: i64,
    pub role: String,
    pub content: String,
    pub created_at: String,
    pub task_id: Option<String>,
    pub model_id: Option<String>,
    pub latency_ms: Option<u64>,
    pub selection_reason: Option<String>,
    pub grounding_flagged: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub duplicate_of: Option<String>,
    /// Turn events derived from tool results this turn (Phase E Task E1) —
    /// empty on the background branch, which persists no assistant row.
    #[serde(default)]
    pub events: Vec<serde_json::Value>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub provenance: Option<vox_orchestrator_mcp::gui_ops::dto::chat::ChatTurnProvenanceDto>,
    /// Set on the `Execution::Plan` branch only — lets the frontend point
    /// `PlanPanel` at the DAG `vox_plan` just persisted.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub plan_session_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub plan_version: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub backend_message_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub compaction_audit: Option<serde_json::Value>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub posture_audit: Option<serde_json::Value>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub next_queued_follow_up: Option<serde_json::Value>,
}

/// Wrapper every real dispatch call site applies (`format!("LLM error: {e}")`
/// — see `crates/vox-orchestrator-mcp/src/chat_tools/chat/message.rs` and
/// siblings) before a backend error string reaches the GUI. Stripped before
/// classification so detection matches the wire shape, not the raw source.
const LLM_ERROR_WRAPPER_PREFIX: &str = "LLM error: ";

/// Typed classification of a `chat_turn` dispatch failure, for a GUI toast
/// that can react to the failure kind instead of pattern-matching a raw
/// string itself. `#[serde(tag = "kind", ...)]` so a future JSON-carrying
/// error surface can round-trip this directly; today it's Rust-internal.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum ChatTurnError {
    RateLimited {
        message: String,
    },
    ContextExceeded {
        message: String,
    },
    BudgetExceeded {
        message: String,
    },
    /// Fallback: anything not recognized as one of the above.
    Backend {
        message: String,
    },
}

/// Classifies a backend error string (as it actually reaches the GUI — see
/// `LLM_ERROR_WRAPPER_PREFIX`) into a [`ChatTurnError`]. Matches against the
/// real prefixes/`Display` formats production emits:
/// - `vox_actor_runtime::llm::RATE_LIMITED_PREFIX`
/// - `vox_actor_runtime::llm::CONTEXT_EXCEEDED_PREFIX`
/// - `BudgetGuardError::Exceeded`'s Display (`"{Daily|Session} budget of $…
///   exceeded (spent $…)"`, `crates/vox-orchestrator-mcp/.../budget_guard.rs`)
pub fn classify_turn_error(text: &str) -> ChatTurnError {
    let unwrapped = text.strip_prefix(LLM_ERROR_WRAPPER_PREFIX).unwrap_or(text);
    if unwrapped.starts_with(vox_actor_runtime::llm::RATE_LIMITED_PREFIX) {
        return ChatTurnError::RateLimited {
            message: unwrapped.to_string(),
        };
    }
    if unwrapped.starts_with(vox_actor_runtime::llm::CONTEXT_EXCEEDED_PREFIX) {
        return ChatTurnError::ContextExceeded {
            message: unwrapped.to_string(),
        };
    }
    if unwrapped.starts_with("Daily budget of $") || unwrapped.starts_with("Session budget of $") {
        return ChatTurnError::BudgetExceeded {
            message: unwrapped.to_string(),
        };
    }
    ChatTurnError::Backend {
        message: text.to_string(),
    }
}

fn non_blank(v: &Option<String>) -> Option<&str> {
    v.as_deref().map(str::trim).filter(|s| !s.is_empty())
}

/// `vox_chat_message` args. `ChatMessageParams` publishes
/// `additionalProperties: true` via a hand-written literal, so unknown keys are
/// tolerated — but they are also silently ignored until the struct AND the
/// literal at `input_schemas.rs:626-628` are updated (Task A2).
pub fn sync_tool_args(input: &ChatTurnInput) -> serde_json::Value {
    let mut args = serde_json::json!({
        "prompt": input.content,
        "session_id": input.session_id,
    });
    let obj = args.as_object_mut().expect("json! object");
    if !input.context_files.is_empty() {
        obj.insert(
            "context_files".into(),
            serde_json::json!(input.context_files),
        );
    }
    if !input.skill_exclusions.is_empty() {
        obj.insert(
            "skill_exclusions".into(),
            serde_json::json!(input.skill_exclusions),
        );
    }
    for (key, val) in [
        ("model_override", non_blank(&input.model_override)),
        ("tier", non_blank(&input.tier)),
        ("clutch", non_blank(&input.clutch)),
        ("risk", non_blank(&input.risk)),
        ("active_skill", non_blank(&input.active_skill)),
        ("priority", non_blank(&input.priority)),
        ("mode", non_blank(&input.mode)),
        ("oversight_level", non_blank(&input.oversight_level)),
        ("kb_scope", non_blank(&input.kb_scope)),
    ] {
        if let Some(v) = val {
            obj.insert(key.into(), serde_json::json!(v));
        }
    }
    if let Some(v) = input.grounding_check_enabled {
        obj.insert("grounding_check_enabled".into(), serde_json::json!(v));
    }
    // `ChatMessageParams` (crates/vox-orchestrator-mcp/src/chat_tools/params.rs)
    // needs a `dry_run: Option<bool>` field for the daemon to actually read
    // this — cross-file dependency on the parallel params.rs work. Emitted
    // here regardless so the wire carries it once that lands.
    if let Some(v) = input.dry_run {
        obj.insert("dry_run".into(), serde_json::json!(v));
    }
    if let Some(v) = input.force_research {
        obj.insert("force_research".into(), serde_json::json!(v));
    }
    for (key, val) in [
        ("research_scope", non_blank(&input.research_scope)),
        ("research_mode", non_blank(&input.research_mode)),
        ("domain_mode", non_blank(&input.domain_mode)),
        ("site_scope", non_blank(&input.site_scope)),
        ("cv_mode", non_blank(&input.cv_mode)),
        ("target_profile", non_blank(&input.target_profile)),
        ("spoke_policy", non_blank(&input.spoke_policy)),
        ("trace_id", non_blank(&input.trace_id)),
        ("turn_id", non_blank(&input.turn_id)),
        ("project_id", non_blank(&input.project_id)),
        ("repository_id", non_blank(&input.repository_id)),
        ("task_ledger_delta", non_blank(&input.task_ledger_delta)),
    ] {
        if let Some(v) = val {
            obj.insert(key.into(), serde_json::json!(v));
        }
    }
    if let Some(v) = input.waves {
        obj.insert("waves".into(), serde_json::json!(v));
    }
    if let Some(v) = input.cv_max_passes {
        obj.insert("cv_max_passes".into(), serde_json::json!(v.min(5)));
    }
    args
}

/// Total mapping onto the existing background dispatch input.
pub fn background_input(input: &ChatTurnInput) -> SubmitTaskInput {
    SubmitTaskInput {
        description: input.content.clone(),
        files: input.context_files.clone(),
        priority: input.priority.clone(),
        session_id: Some(input.session_id.clone()),
        mode: input.mode.clone(),
        tier: input.tier.clone(),
        // `model_hint` is dead on the wire: the daemon's SUBMIT_TASK handler
        // never reads it. Only `tier` -> enqueue_hints.model_preference works.
        model_hint: None,
        allow_duplicate: input.allow_duplicate,
        dry_run: input.dry_run,
        active_skill: input.active_skill.clone(),
        clutch: input.clutch.clone(),
        risk: input.risk.clone(),
        model_override: input.model_override.clone(),
        task_category: None,
        grounding_check_enabled: input.grounding_check_enabled,
        // The real originating chat session when the caller sent one
        // (App.tsx's `activeSessionId`) — falls back to `session_id` only
        // when absent, since `session_id` itself can be a synthetic,
        // throwaway background-dispatch id (see `newBackgroundSessionId`
        // call sites in App.tsx) that points at no real transcript.
        chat_session_id: input
            .chat_session_id
            .clone()
            .or_else(|| Some(input.session_id.clone())),
        trace_id: input.trace_id.clone(),
        turn_id: input.turn_id.clone(),
        oversight_level: input.oversight_level.clone(),
        kb_scope: input.kb_scope.clone(),
        skill_exclusions: input.skill_exclusions.clone(),
        cv_mode: input.cv_mode.clone(),
        cv_max_passes: input.cv_max_passes.map(|v| v.min(5)),
        target_profile: input.target_profile.clone(),
        spoke_policy: input.spoke_policy.clone(),
        project_id: input.project_id.clone(),
        repository_id: input.repository_id.clone(),
        repo_root: input.repo_root.clone(),
    }
}
/// The one place a raw backend error string becomes a typed [`ChatTurnError`]
/// before crossing the Tauri IPC boundary — `run_sync`/`run_background` keep
/// returning `Result<_, String>` internally (every `?` site inside them stays
/// untouched), and this command classifies the final string once, so Tauri
/// serializes the tagged JSON (`{"kind": "...", ...}`) to the frontend
/// instead of a plain display string.
#[tauri::command]
pub async fn chat_turn(
    app_handle: tauri::AppHandle,
    input: ChatTurnInput,
    backend: State<'_, Arc<crate::remote::backend::BackendState>>,
    mens_serve: State<'_, Arc<crate::commands::mens_serve::MensServeState>>,
) -> Result<ChatTurnDto, ChatTurnError> {
    if input.session_id.trim().is_empty() {
        return Err(classify_turn_error("session_id must not be empty"));
    }
    if input.content.trim().is_empty() {
        return Err(classify_turn_error("content must not be empty"));
    }
    let is_remote = backend.is_remote();
    if !is_remote {
        maybe_auto_bootstrap_local_mens(&input, mens_serve.inner().as_ref()).await;
    }
    let result = match input.execution {
        Execution::Sync => run_sync_with_mens_serve(&backend.current().await, &input, None).await,
        Execution::Background => run_background(app_handle, input, backend).await,
        Execution::Plan => run_plan(&backend.current().await, &input).await,
    };
    result.map_err(|e| classify_turn_error(&e))
}

fn should_probe_for_auto_mens_serve(
    input: &ChatTurnInput,
    mens_running: bool,
    skip_env: bool,
) -> bool {
    if skip_env || mens_running {
        return false;
    }
    !matches!(
        input.tier.as_deref().map(str::trim),
        Some(t) if t.eq_ignore_ascii_case("cloud")
    )
}

async fn ollama_tags_reachable(base: &str) -> bool {
    let url = format!("{}/api/tags", base.trim_end_matches('/'));
    let Ok(client) = vox_http_client::client_builder()
        .no_proxy()
        .timeout(std::time::Duration::from_millis(400))
        .build()
    else {
        return false;
    };
    client
        .get(url)
        .send()
        .await
        .is_ok_and(|r| r.status().is_success())
}

async fn omlx_models_reachable(base: &str) -> bool {
    let url = format!("{}/models", base.trim_end_matches('/'));
    let Ok(client) = vox_http_client::client_builder()
        .no_proxy()
        .timeout(std::time::Duration::from_millis(350))
        .build()
    else {
        return false;
    };
    client
        .get(url)
        .send()
        .await
        .is_ok_and(|r| r.status().is_success())
}

async fn maybe_auto_bootstrap_local_mens(
    input: &ChatTurnInput,
    mens_serve: &crate::commands::mens_serve::MensServeState,
) {
    if !should_probe_for_auto_mens_serve(
        input,
        mens_serve.is_running(),
        crate::commands::mens_serve::skip_auto_mens_serve_env(),
    ) {
        return;
    }
    if omlx_models_reachable(&vox_config::omlx_base_url()).await {
        return;
    }
    let candidates = vox_config::inference::vox_local_endpoint_probe_candidates();
    let (vox_local_reachable, _) =
        vox_orchestrator_mcp::gui_ops::models::probe_vox_local_bases(&candidates).await;
    if vox_local_reachable == Some(true) {
        return;
    }
    if !matches!(
        input.tier.as_deref().map(str::trim),
        Some(t) if t.eq_ignore_ascii_case("local")
    ) {
        let ollama_base = vox_config::inference::local_ollama_populi_base_url();
        if ollama_tags_reachable(&ollama_base).await {
            return;
        }
    }
    let repo_root = vox_repository::resolve_repo_root_for_ci();
    match mens_serve.ensure_started_best_local(&repo_root).await {
        Ok(Some(port)) => {
            tracing::info!(
                target: "vox_gui::chat_turn",
                port,
                "auto-started local vox-ml-cli mens serve for chat turn"
            );
        }
        Ok(None) => {}
        Err(e) => {
            tracing::warn!(
                target: "vox_gui::chat_turn",
                error = %e,
                "auto-bootstrap of local vox-ml-cli mens serve failed; continuing chat turn"
            );
        }
    }
}

/// `vox_chat_message` (with its longer client deadline, see
/// [`crate::remote::calls::deadline_for_tool`]) and then the assistant reply into the
/// display transcript.
#[cfg_attr(not(test), allow(dead_code))]
async fn run_sync<B: BackendCalls>(b: &B, input: &ChatTurnInput) -> Result<ChatTurnDto, String> {
    run_sync_with_mens_serve(b, input, None).await
}

async fn run_sync_with_mens_serve<B: BackendCalls>(
    b: &B,
    input: &ChatTurnInput,
    mens_serve: Option<&crate::commands::mens_serve::MensServeState>,
) -> Result<ChatTurnDto, String> {
    if let Some(ms) = mens_serve {
        maybe_auto_bootstrap_local_mens(input, ms).await;
    }
    let envelope = b
        .call_tool("vox_chat_message", sync_tool_args(input))
        .await?;
    let reply = crate::commands::chat::parse_chat_message_envelope(&envelope)?;
    let grounding_flagged =
        crate::commands::chat::grounding_flag(input.grounding_check_enabled, &reply.content);
    let dto = crate::commands::chat::persist_assistant_reply(
        b,
        &input.session_id,
        &reply,
        grounding_flagged,
    )
    .await?;
    Ok(ChatTurnDto {
        id: dto.id,
        role: dto.role,
        content: dto.content,
        created_at: dto.created_at,
        // Always None today: vox_chat_message's payload has no task_id.
        // Phase D adds one; do not build correlation on this yet.
        task_id: None,
        model_id: dto.model_id,
        latency_ms: dto.latency_ms,
        selection_reason: dto.selection_reason,
        grounding_flagged: dto.grounding_flagged,
        duplicate_of: None,
        events: reply.events,
        provenance: reply.provenance,
        plan_session_id: None,
        plan_version: None,
        backend_message_id: reply.backend_message_id,
        compaction_audit: reply.compaction_audit,
        posture_audit: reply.posture_audit,
        next_queued_follow_up: reply.next_queued_follow_up,
    })
}

/// Dispatch only. Deliberately persists NOTHING: today's background path writes
/// no assistant row, and a persisted "Dispatched as task #N" receipt would
/// hydrate on reload in place of the live task bubble.
async fn run_background(
    app_handle: tauri::AppHandle,
    input: ChatTurnInput,
    backend: State<'_, Arc<crate::remote::backend::BackendState>>,
) -> Result<ChatTurnDto, String> {
    let result = crate::commands::control_plane::submit_orchestrator_task(
        app_handle,
        background_input(&input),
        backend,
    )
    .await?;
    Ok(ChatTurnDto {
        id: 0,
        role: "assistant".to_string(),
        content: String::new(),
        created_at: String::new(),
        task_id: result.task_id,
        model_id: None,
        latency_ms: None,
        selection_reason: None,
        grounding_flagged: None,
        duplicate_of: result.duplicate_of,
        events: vec![],
        plan_session_id: None,
        plan_version: None,
        backend_message_id: None,
        compaction_audit: None,
        posture_audit: None,
        next_queued_follow_up: None,
        provenance: None,
    })
}

/// `vox_plan` args for the GUI's `/plan` path. Exactly `{goal, session_id,
/// require_approval: true}` — `vox_plan`'s schema is `additionalProperties:
/// false`, so a stray `mode`/`prompt` key (present on `ChatTurnInput` for the
/// other two execution branches) is a hard reject, not a silently-ignored
/// extra.
pub fn plan_tool_args(input: &ChatTurnInput) -> serde_json::Value {
    let mut args = serde_json::json!({
        "goal": input.content,
        "session_id": input.session_id,
        "require_approval": true,
    });
    if let Some(mo) = non_blank(&input.model_override) {
        args["model_override"] = serde_json::Value::String(mo.to_string());
    }
    let obj = args.as_object_mut().expect("json! object");
    if !input.context_files.is_empty() {
        obj.insert("scope_files".into(), serde_json::json!(input.context_files));
    }
    for (key, val) in [
        ("trace_id", non_blank(&input.trace_id)),
        ("turn_id", non_blank(&input.turn_id)),
        ("project_id", non_blank(&input.project_id)),
        ("repository_id", non_blank(&input.repository_id)),
    ] {
        if let Some(v) = val {
            obj.insert(key.into(), serde_json::json!(v));
        }
    }
    args
}

/// `vox_plan`'s `ToolResult<PlanResult>` envelope has a flat `data` object
/// (unlike `vox_chat_message`'s `data.message.content`) — a dedicated,
/// minimal parser rather than overloading `parse_chat_message_envelope` with
/// a second response shape.
fn parse_plan_envelope(envelope: &serde_json::Value) -> Result<ChatTurnDto, String> {
    let success = envelope
        .get("success")
        .and_then(|v| v.as_bool())
        .unwrap_or(false);
    if !success {
        return Err(envelope
            .get("error")
            .and_then(|v| v.as_str())
            .unwrap_or("vox_plan failed with no error detail")
            .to_string());
    }
    let data = envelope
        .get("data")
        .ok_or_else(|| "vox_plan succeeded with no data".to_string())?;
    let plan_md = data
        .get("plan_md")
        .and_then(|v| v.as_str())
        .unwrap_or_default()
        .to_string();
    let plan_session_id = data
        .get("plan_session_id")
        .and_then(|v| v.as_str())
        .map(str::to_string);
    let plan_version = data.get("plan_version").and_then(|v| v.as_i64());
    Ok(ChatTurnDto {
        id: 0,
        role: "assistant".to_string(),
        content: plan_md,
        created_at: String::new(),
        task_id: None,
        model_id: None,
        latency_ms: None,
        selection_reason: None,
        grounding_flagged: None,
        duplicate_of: None,
        events: vec![],
        plan_session_id,
        plan_version,
        backend_message_id: None,
        compaction_audit: None,
        posture_audit: None,
        next_queued_follow_up: None,
        provenance: None,
    })
}

/// Dispatch a `/plan` turn: calls `vox_plan` (not `vox_chat_message`) and
/// returns the `plan_session_id`/`plan_version` it persisted, instead of an
/// assistant reply — there is no chat message to persist here.
async fn run_plan<B: BackendCalls>(b: &B, input: &ChatTurnInput) -> Result<ChatTurnDto, String> {
    let envelope = b.call_tool("vox_plan", plan_tool_args(input)).await?;
    parse_plan_envelope(&envelope)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeSet;

    /// Fields both `ChatTurnInput` and `SubmitTaskInput` must carry so routing
    /// stays in sync between the two. Only this test reads it, so it lives here
    /// rather than as a crate-public const nothing else consumes.
    const ROUTING_FIELDS: &[&str] = &[
        "priority",
        "model_override",
        "tier",
        "dry_run",
        "active_skill",
        "clutch",
        "risk",
        "mode",
        "oversight_level",
        "kb_scope",
        "allow_duplicate",
        "grounding_check_enabled",
        "chat_session_id",
        "trace_id",
        "turn_id",
        "skill_exclusions",
        "cv_mode",
        "cv_max_passes",
        "target_profile",
        "spoke_policy",
        "project_id",
        "repository_id",
        "repo_root",
    ];
    fn keys_of<T: serde::Serialize>(v: &T) -> BTreeSet<String> {
        serde_json::to_value(v)
            .expect("serializes")
            .as_object()
            .expect("object")
            .keys()
            .cloned()
            .collect()
    }

    /// Reflects over BOTH structs. The first draft's version filtered
    /// SubmitTaskInput's keys BY a hand-maintained constant and then compared
    /// the result to that same constant — a tautology that passed when a field
    /// was added to one struct only. This one cannot.
    #[test]
    fn routing_fields_match_submit_task_input() {
        let turn = keys_of(&ChatTurnInput::default());
        let submit = keys_of(&crate::commands::control_plane::SubmitTaskInput::default());
        let shared: BTreeSet<String> = ROUTING_FIELDS.iter().map(|s| s.to_string()).collect();
        let missing_from_turn: Vec<_> = shared.difference(&turn).collect();
        let missing_from_submit: Vec<_> = shared.difference(&submit).collect();
        assert!(
            missing_from_turn.is_empty(),
            "ChatTurnInput is missing routing fields: {missing_from_turn:?}"
        );
        assert!(
            missing_from_submit.is_empty(),
            "SubmitTaskInput is missing routing fields: {missing_from_submit:?}"
        );
    }

    #[test]
    fn classifies_the_strings_production_actually_emits() {
        // Every error is wrapped as `format!("LLM error: {e}")` before it
        // reaches the GUI — hence `contains`, not `starts_with`.
        assert!(matches!(
            classify_turn_error("LLM error: RATE_LIMITED: openrouter free tier 50/day"),
            ChatTurnError::RateLimited { .. }
        ));
        assert!(matches!(
            classify_turn_error("LLM error: CONTEXT_LENGTH_EXCEEDED: 200000 > 128000"),
            ChatTurnError::ContextExceeded { .. }
        ));
        // Real BudgetGuardError Display, NOT the invented "budget exceeded: …".
        assert!(matches!(
            classify_turn_error("Session budget of $5.00 exceeded (spent $5.10)"),
            ChatTurnError::BudgetExceeded { .. }
        ));
        assert!(matches!(
            classify_turn_error("Daily budget of $20.00 exceeded (spent $20.03)"),
            ChatTurnError::BudgetExceeded { .. }
        ));
        assert!(matches!(
            classify_turn_error("connection refused"),
            ChatTurnError::Backend { .. }
        ));
    }

    #[test]
    fn plan_tool_args_carries_goal_session_id_require_approval_and_correlation_ids() {
        let input: ChatTurnInput = serde_json::from_value(serde_json::json!({
            "session_id": "s1", "content": "add a health endpoint", "mode": "plan",
            "trace_id": "trace-plan-1", "turn_id": "turn-plan-1"
        }))
        .expect("input");
        let args = plan_tool_args(&input);
        assert_eq!(args["goal"], "add a health endpoint");
        assert_eq!(args["session_id"], "s1");
        assert_eq!(args["require_approval"], true);
        assert_eq!(args["trace_id"], "trace-plan-1");
        assert_eq!(args["turn_id"], "turn-plan-1");
        let obj = args.as_object().expect("json! object");
        assert!(
            !obj.contains_key("mode") && !obj.contains_key("prompt"),
            "vox_plan's schema is additionalProperties:false — stray keys are hard rejects: {obj:?}"
        );
    }

    #[test]
    fn plan_tool_args_omit_blank_correlation_ids() {
        let input: ChatTurnInput = serde_json::from_value(serde_json::json!({
            "session_id": "s1", "content": "add a health endpoint", "mode": "plan",
            "trace_id": "   ", "turn_id": ""
        }))
        .expect("input");
        let args = plan_tool_args(&input);
        let obj = args.as_object().expect("json! object");
        assert_eq!(obj.len(), 3);
        assert!(obj.get("trace_id").is_none());
        assert!(obj.get("turn_id").is_none());
    }

    #[test]
    fn execution_defaults_to_sync() {
        let input: ChatTurnInput =
            serde_json::from_value(serde_json::json!({"session_id":"s","content":"hi"}))
                .expect("minimal");
        assert_eq!(input.execution, Execution::Sync);
        assert!(input.context_files.is_empty());
    }

    /// The regression this whole plan exists for.
    #[test]
    fn sync_tool_args_carry_every_composer_control() {
        let input: ChatTurnInput = serde_json::from_value(serde_json::json!({
            "session_id": "s1", "content": "harden the crypto invariants",
            "model_override": "openrouter/anthropic/claude-opus-5",
            "tier": "cloud",
            "context_files": ["crates/vox-crypto/src/lib.rs"],
            "active_skill": "ponytail",
            "clutch": "genius", "risk": "low",
            "priority": "urgent", "dry_run": true,
            "trace_id": "trace-abc", "turn_id": "turn-xyz"
        }))
        .expect("input");
        let args = sync_tool_args(&input);
        assert_eq!(args["prompt"], "harden the crypto invariants");
        assert_eq!(args["model_override"], "openrouter/anthropic/claude-opus-5");
        assert_eq!(args["tier"], "cloud");
        assert_eq!(args["context_files"][0], "crates/vox-crypto/src/lib.rs");
        assert_eq!(args["active_skill"], "ponytail");
        assert_eq!(args["clutch"], "genius");
        // Bug 2: priority/dry_run were silently dropped on the sync path.
        assert_eq!(args["priority"], "urgent");
        assert_eq!(args["dry_run"], true);
        assert_eq!(args["trace_id"], "trace-abc");
        assert_eq!(args["turn_id"], "turn-xyz");
        // `cognitive_profile` must NEVER be set from the tier: its values are
        // fast|reasoning|creative, and setting it switches the turn off the
        // agent loop onto mcp_infer_completion, killing tool calls and
        // selection_reason.
        assert!(args.get("cognitive_profile").is_none());
    }

    #[test]
    fn sync_tool_args_omit_blank_optionals() {
        let input: ChatTurnInput = serde_json::from_value(serde_json::json!({
            "session_id": "s1", "content": "hi", "model_override": "   ", "tier": ""
        }))
        .expect("input");
        let args = sync_tool_args(&input);
        assert!(args.get("model_override").is_none());
        assert!(args.get("tier").is_none());
    }

    #[test]
    fn background_input_maps_every_routing_field() {
        let input: ChatTurnInput = serde_json::from_value(serde_json::json!({
            "session_id": "s1", "content": "refactor the parser",
            "execution": "background",
            "model_override": "m1", "tier": "mesh",
            "clutch": "efficiency", "risk": "moderate",
            "context_files": ["a.rs", "b.rs"], "priority": "urgent",
            "dry_run": true, "active_skill": "ponytail", "allow_duplicate": false,
            "mode": "act",
            "trace_id": "trace-bg-1", "turn_id": "turn-bg-1"
        }))
        .expect("input");
        let out = background_input(&input);
        assert_eq!(out.description, "refactor the parser");
        assert_eq!(out.files, vec!["a.rs".to_string(), "b.rs".to_string()]);
        assert_eq!(out.model_override.as_deref(), Some("m1"));
        assert_eq!(out.tier.as_deref(), Some("mesh"));
        assert_eq!(out.clutch.as_deref(), Some("efficiency"));
        assert_eq!(out.priority.as_deref(), Some("urgent"));
        assert_eq!(out.allow_duplicate, Some(false));
        assert_eq!(out.chat_session_id.as_deref(), Some("s1"));
        // Bug 1: mode (e.g. `/spawn`'s "act") must reach SubmitTaskInput.mode
        // -> control_plane::submit_task_params -> enqueue_hints.mode.
        assert_eq!(out.mode.as_deref(), Some("act"));
        assert_eq!(out.trace_id.as_deref(), Some("trace-bg-1"));
        assert_eq!(out.turn_id.as_deref(), Some("turn-bg-1"));
        assert!(out.task_category.is_none());
    }

    /// Bug 3 regression test. The naive `assert_eq!(out.chat_session_id.as_deref(),
    /// Some("s1"))` in the test above happens to pass even with the old
    /// `chat_session_id: Some(input.session_id.clone())` bug, because its
    /// fixture's `session_id` ("s1") IS the value under test — the bug (always
    /// echoing `session_id`, ignoring any real `chat_session_id`) is invisible
    /// unless the two differ, as they do for every real background dispatch
    /// (`session_id` is a synthetic `newBackgroundSessionId()`, `chat_session_id`
    /// is the real originating chat session).
    #[test]
    fn background_input_prefers_chat_session_id_over_session_id() {
        let input: ChatTurnInput = serde_json::from_value(serde_json::json!({
            "session_id": "bg-synthetic-1", "content": "spawn a sub-agent",
            "execution": "background",
            "chat_session_id": "real-chat-session-42"
        }))
        .expect("input");
        let out = background_input(&input);
        assert_eq!(out.chat_session_id.as_deref(), Some("real-chat-session-42"));

        // Fallback: a caller that never sets chat_session_id (e.g. any future
        // dispatch path that forgets it) still gets a usable value rather than
        // None.
        let input_no_chat_session: ChatTurnInput = serde_json::from_value(serde_json::json!({
            "session_id": "bg-synthetic-2", "content": "spawn a sub-agent",
            "execution": "background"
        }))
        .expect("input");
        let out2 = background_input(&input_no_chat_session);
        assert_eq!(out2.chat_session_id.as_deref(), Some("bg-synthetic-2"));
    }

    #[test]
    fn test_sync_tool_args_carries_research_parameters() {
        let input: ChatTurnInput = serde_json::from_value(serde_json::json!({
            "session_id": "s-chat",
            "content": "Analyze memory safety in C vs Rust",
            "force_research": true,
            "research_scope": "web",
            "domain_mode": "codegen",
            "site_scope": "docs.rs"
        }))
        .expect("deserialize");

        let args = sync_tool_args(&input);
        assert_eq!(args["force_research"], true);
        assert_eq!(args["research_scope"], "web");
        assert_eq!(args["domain_mode"], "codegen");
        assert_eq!(args["site_scope"], "docs.rs");
    }

    #[test]
    fn test_sync_tool_args_forwards_research_mode_and_waves_orthogonally() {
        let input: ChatTurnInput = serde_json::from_value(serde_json::json!({
            "session_id": "s-chat-continuum",
            "content": "Compare CRAG and GraphRAG prior art",
            "research_mode": "deep",
            "research_scope": "both",
            "domain_mode": "scholarly",
            "site_scope": "arxiv.org",
            "waves": 4
        }))
        .expect("deserialize");

        let args = sync_tool_args(&input);
        assert_eq!(args["research_mode"], "deep");
        assert_eq!(args["research_scope"], "both");
        assert_eq!(args["domain_mode"], "scholarly");
        assert_eq!(args["site_scope"], "arxiv.org");
        assert_eq!(args["waves"], 4);
        assert!(args.get("force_research").is_none());
    }

    #[test]
    fn test_sync_tool_args_forwards_cv_mode_and_clamps_cv_max_passes() {
        let input: ChatTurnInput = serde_json::from_value(serde_json::json!({
            "session_id": "s-chat-cv",
            "content": "Polish the dashboard layout",
            "cv_mode": "deep_audit",
            "cv_max_passes": 9
        }))
        .expect("deserialize");

        let args = sync_tool_args(&input);
        assert_eq!(args["cv_mode"], "deep_audit");
        assert_eq!(args["cv_max_passes"], 5);
    }

    #[test]
    fn plan_tool_args_includes_model_override_when_present() {
        let input: ChatTurnInput = serde_json::from_value(serde_json::json!({
            "session_id": "s-plan-1",
            "content": "create an architecture plan",
            "model_override": "google/gemini-2.5-flash"
        }))
        .expect("deserialize");
        let args = plan_tool_args(&input);
        assert_eq!(args["goal"], "create an architecture plan");
        assert_eq!(args["session_id"], "s-plan-1");
        assert_eq!(args["require_approval"], true);
        assert_eq!(args["model_override"], "google/gemini-2.5-flash");
    }

    #[test]
    fn plan_tool_args_omits_model_override_when_none() {
        let input: ChatTurnInput = serde_json::from_value(serde_json::json!({
            "session_id": "s-plan-2",
            "content": "create another plan"
        }))
        .expect("deserialize");
        let args = plan_tool_args(&input);
        assert_eq!(args["goal"], "create another plan");
        assert_eq!(args["session_id"], "s-plan-2");
        assert_eq!(args["require_approval"], true);
        assert!(args.get("model_override").is_none());
    }

    #[tokio::test]
    async fn sync_turn_calls_chat_then_appends_the_reply() {
        use crate::remote::calls::fake::FakeBackend;
        let b = FakeBackend::new()
            .on_tool(
                "vox_chat_message",
                Ok(serde_json::json!({
                    "success": true,
                    "data": {"message": {"content": "hi"}, "model_used": "m/x", "events": [{"k": 1}]}
                })),
            )
            .on_tool(
                "vox_chat_session_append",
                Ok(serde_json::json!({"success": true, "data": {
                    "id": 4, "role": "assistant", "content": "hi",
                    "created_at": "2026-10-09 00:00:00", "task_id": null, "model_id": "m/x"
                }})),
            );
        let input: ChatTurnInput = serde_json::from_value(serde_json::json!({
            "session_id": "s-sync",
            "content": "hello"
        }))
        .expect("deserialize");
        let dto = run_sync(&b, &input).await.expect("turn");
        assert_eq!(dto.id, 4);
        assert_eq!(dto.model_id.as_deref(), Some("m/x"));
        assert_eq!(dto.events, vec![serde_json::json!({"k": 1})]);
        let calls = b.calls();
        let keys: Vec<&str> = calls.iter().map(|(k, _)| k.as_str()).collect();
        assert_eq!(
            keys,
            vec!["tool:vox_chat_message", "tool:vox_chat_session_append"]
        );
        assert_eq!(calls[1].1["session_id"], "s-sync");
        assert_eq!(calls[1].1["role"], "assistant");
    }

    #[tokio::test]
    async fn plan_turn_calls_vox_plan_and_persists_nothing() {
        use crate::remote::calls::fake::FakeBackend;
        let b = FakeBackend::new().on_tool(
            "vox_plan",
            Ok(serde_json::json!({"success": true, "data": {
                "plan_md": "# Plan", "plan_session_id": "p1", "plan_version": 2
            }})),
        );
        let input: ChatTurnInput = serde_json::from_value(serde_json::json!({
            "session_id": "s-plan",
            "content": "plan it"
        }))
        .expect("deserialize");
        let dto = run_plan(&b, &input).await.expect("plan");
        assert_eq!(dto.plan_session_id.as_deref(), Some("p1"));
        assert_eq!(b.calls().len(), 1);
        assert_eq!(b.calls()[0].0, "tool:vox_plan");
    }

    #[test]
    fn chat_turn_module_has_no_direct_db_access() {
        let src = include_str!("chat_turn.rs");
        let (body, _) = src.split_once("#[cfg(test)]").unwrap();
        assert!(!body.contains("vox_db"));
        assert!(!body.contains("GuiDbPool"));
        assert!(!body.contains("PersistentDaemon"));
    }

    #[test]
    fn full_knob_matrix_roundtrips_across_sync_background_and_plan_tracks() {
        let modes = ["plan", "act", "verify"];
        let tiers = ["local", "mesh", "cloud", "auto"];
        let clutches = ["free", "efficiency", "balanced", "genius"];
        let risks = ["high", "moderate", "low"];
        let oversights = ["1", "2", "3", "4", "5"];
        let kb_scopes = ["auto", "docs", "code", "memory", "off"];
        let priorities = ["urgent", "normal", "background"];

        let mut tested = 0usize;
        for mode in modes {
            for tier in tiers {
                for clutch in clutches {
                    for risk in risks {
                        let oversight = oversights[tested % oversights.len()];
                        let kb_scope = kb_scopes[tested % kb_scopes.len()];
                        let priority = priorities[tested % priorities.len()];
                        let dry_run = tested.is_multiple_of(2);
                        let grounding = tested % 2 == 1;
                        let input = ChatTurnInput {
                            session_id: format!("sess-{tested}"),
                            content: format!("prompt-{tested}"),
                            execution: match tested % 3 {
                                0 => Execution::Sync,
                                1 => Execution::Background,
                                _ => Execution::Plan,
                            },
                            model_override: Some("openrouter/anthropic/claude-sonnet-4.6".into()),
                            tier: Some(tier.into()),
                            clutch: Some(clutch.into()),
                            risk: Some(risk.into()),
                            context_files: vec!["crates/vox-gui/src/main.rs".into()],
                            active_skill: Some("ponytail".into()),
                            skill_exclusions: vec!["legacy-skill".into()],
                            grounding_check_enabled: Some(grounding),
                            priority: Some(priority.into()),
                            dry_run: Some(dry_run),
                            allow_duplicate: Some(false),
                            chat_session_id: Some("origin-sess".into()),
                            mode: Some(mode.into()),
                            oversight_level: Some(oversight.into()),
                            kb_scope: Some(kb_scope.into()),
                            force_research: Some(true),
                            research_scope: Some("both".into()),
                            research_mode: Some("deep".into()),
                            domain_mode: Some("codegen".into()),
                            site_scope: Some("docs.rs".into()),
                            waves: Some(3),
                            trace_id: Some(format!("trace-{tested}")),
                            turn_id: Some(format!("turn-{tested}")),
                            cv_mode: Some("auto".into()),
                            cv_max_passes: Some(2),
                            target_profile: Some("python".into()),
                            spoke_policy: Some("base_plus_harness".into()),
                            project_id: Some("proj-matrix".into()),
                            repository_id: Some("repo-matrix".into()),
                            repo_root: Some("/tmp/repo-matrix".into()),
                            task_ledger_delta: Some("- task delta".into()),
                        };

                        let sync_args = sync_tool_args(&input);
                        assert_eq!(sync_args["tier"], tier);
                        assert_eq!(sync_args["clutch"], clutch);
                        assert_eq!(sync_args["risk"], risk);
                        assert_eq!(sync_args["mode"], mode);
                        assert_eq!(sync_args["oversight_level"], oversight);
                        assert_eq!(sync_args["kb_scope"], kb_scope);
                        assert_eq!(sync_args["priority"], priority);
                        assert_eq!(sync_args["dry_run"], dry_run);
                        assert_eq!(sync_args["grounding_check_enabled"], grounding);
                        assert_eq!(sync_args["research_mode"], "deep");
                        assert_eq!(sync_args["waves"], 3);
                        assert_eq!(sync_args["cv_mode"], "auto");
                        assert_eq!(sync_args["cv_max_passes"], 2);
                        assert_eq!(sync_args["target_profile"], "python");
                        assert_eq!(sync_args["spoke_policy"], "base_plus_harness");
                        assert_eq!(sync_args["project_id"], "proj-matrix");
                        assert_eq!(sync_args["repository_id"], "repo-matrix");
                        assert_eq!(sync_args["task_ledger_delta"], "- task delta");

                        let bg = background_input(&input);
                        assert_eq!(bg.tier.as_deref(), Some(tier));
                        assert_eq!(bg.clutch.as_deref(), Some(clutch));
                        assert_eq!(bg.risk.as_deref(), Some(risk));
                        assert_eq!(bg.mode.as_deref(), Some(mode));
                        assert_eq!(bg.oversight_level.as_deref(), Some(oversight));
                        assert_eq!(bg.kb_scope.as_deref(), Some(kb_scope));
                        assert_eq!(bg.priority.as_deref(), Some(priority));
                        assert_eq!(bg.dry_run, Some(dry_run));
                        assert_eq!(bg.grounding_check_enabled, Some(grounding));
                        assert_eq!(bg.skill_exclusions, vec!["legacy-skill".to_string()]);
                        assert_eq!(bg.cv_mode.as_deref(), Some("auto"));
                        assert_eq!(bg.cv_max_passes, Some(2));
                        assert_eq!(bg.project_id.as_deref(), Some("proj-matrix"));
                        assert_eq!(bg.repository_id.as_deref(), Some("repo-matrix"));
                        assert_eq!(bg.repo_root.as_deref(), Some("/tmp/repo-matrix"));

                        let plan_args = plan_tool_args(&input);
                        assert_eq!(plan_args["goal"], format!("prompt-{tested}"));
                        assert_eq!(plan_args["scope_files"][0], "crates/vox-gui/src/main.rs");
                        assert_eq!(
                            plan_args["model_override"],
                            "openrouter/anthropic/claude-sonnet-4.6"
                        );
                        assert_eq!(plan_args["project_id"], "proj-matrix");
                        assert_eq!(plan_args["repository_id"], "repo-matrix");
                        tested += 1;
                    }
                }
            }
        }
        assert_eq!(tested, 144);
    }

    #[test]
    fn auto_mens_serve_gate_respects_cloud_tier_running_state_and_skip_env() {
        let auto_input = ChatTurnInput {
            session_id: "s1".into(),
            content: "hi".into(),
            ..Default::default()
        };
        assert!(should_probe_for_auto_mens_serve(&auto_input, false, false));
        assert!(!should_probe_for_auto_mens_serve(&auto_input, true, false));
        assert!(!should_probe_for_auto_mens_serve(&auto_input, false, true));

        let local_input = ChatTurnInput {
            tier: Some("local".into()),
            ..auto_input
        };
        assert!(should_probe_for_auto_mens_serve(&local_input, false, false));

        let cloud_input = ChatTurnInput {
            tier: Some("cloud".into()),
            ..local_input
        };
        assert!(!should_probe_for_auto_mens_serve(
            &cloud_input,
            false,
            false
        ));
    }

    #[tokio::test]
    async fn omlx_models_probe_detects_active_local_omlx_server_without_proxy() {
        use tokio::io::{AsyncReadExt, AsyncWriteExt};
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0")
            .await
            .expect("bind loopback");
        let addr = listener.local_addr().expect("local addr");
        let server_task = tokio::spawn(async move {
            if let Ok((mut stream, _)) = listener.accept().await {
                let mut buf = [0u8; 512];
                let _ = stream.read(&mut buf).await;
                let body = r#"{"object":"list","data":[{"id":"qwen3-8b"}]}"#;
                let resp = format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                    body.len(),
                    body
                );
                let _ = stream.write_all(resp.as_bytes()).await;
            }
        });

        let base = format!("http://{addr}/v1");
        assert!(omlx_models_reachable(&base).await);
        server_task.await.expect("mock omlx server");

        // Closed port returns false promptly without panicking.
        assert!(!omlx_models_reachable("http://127.0.0.1:1/v1").await);
    }

    #[test]
    fn scope_fields_forward_when_present_and_omit_when_blank() {
        let scoped = ChatTurnInput {
            session_id: "s-scope".into(),
            content: "hello".into(),
            project_id: Some("  proj-a  ".into()),
            repository_id: Some("  repo-b  ".into()),
            repo_root: Some("/tmp/repo-b".into()),
            ..Default::default()
        };
        let sync = sync_tool_args(&scoped);
        assert_eq!(sync["project_id"], "proj-a");
        assert_eq!(sync["repository_id"], "repo-b");
        let plan = plan_tool_args(&scoped);
        assert_eq!(plan["project_id"], "proj-a");
        assert_eq!(plan["repository_id"], "repo-b");
        let bg = background_input(&scoped);
        assert_eq!(bg.project_id.as_deref(), Some("  proj-a  "));
        assert_eq!(bg.repository_id.as_deref(), Some("  repo-b  "));
        assert_eq!(bg.repo_root.as_deref(), Some("/tmp/repo-b"));

        let blank = ChatTurnInput {
            session_id: "s-blank".into(),
            content: "hello".into(),
            project_id: Some("   ".into()),
            repository_id: Some("".into()),
            ..Default::default()
        };
        let sync_blank = sync_tool_args(&blank);
        assert!(sync_blank.get("project_id").is_none());
        assert!(sync_blank.get("repository_id").is_none());
        let plan_blank = plan_tool_args(&blank);
        assert!(plan_blank.get("project_id").is_none());
        assert!(plan_blank.get("repository_id").is_none());
    }

    #[test]
    fn task_ledger_delta_is_sent_on_sync_only_and_omitted_on_plan() {
        let input = ChatTurnInput {
            session_id: "s-delta".into(),
            content: "update the plan".into(),
            task_ledger_delta: Some("- [x] finished step 1".into()),
            ..Default::default()
        };
        let sync = sync_tool_args(&input);
        assert_eq!(sync["task_ledger_delta"], "- [x] finished step 1");
        let plan = plan_tool_args(&input);
        assert!(
            plan.get("task_ledger_delta").is_none(),
            "vox_plan has additionalProperties:false and does not declare task_ledger_delta"
        );
    }
}
