//! Bridges `vox-orchestrator`'s autonomous task loop (`AiTaskProcessor`) into
//! real MCP tool dispatch (T1.5 follow-up, harness reliability spec,
//! `docs/src/architecture/vox-axis-harness-reliability-spec-plan-2026-07-02.md`).
//!
//! Before this module existed, an agent's own `@tool` intent line — emitted
//! while the orchestrator autonomously executed a task — was only logged as a
//! tracing breadcrumb. It never reached [`crate::dispatch::handle_tool_call_with_mode`],
//! so dangerous-tool approvals never got `task_id` correlation for genuinely
//! autonomous calls (only GUI-invoked `orch.tool_call` calls did). See the
//! historical audit in `crates/vox-orchestrator-queue/src/oplog/mod.rs`'s
//! `OperationKind::ApprovalRequested` doc comment.
//!
//! [`crate::autonomous_tool_dispatch::McpToolDispatcher`] implements `vox_orchestrator::runtime::ToolDispatcher`
//! (defined in `vox-orchestrator`, not here — same dependency-direction
//! constraint as `daemon_extra.rs`'s `ExtraDispatch`: `vox-orchestrator` cannot
//! depend on this crate) against this crate's [`ServerState`], the same state
//! GUI-driven `orch.tool_call` calls run against.

use std::sync::Arc;

use async_trait::async_trait;
use vox_orchestrator::runtime::ToolDispatcher;
use vox_orchestrator::types::{AgentId, TaskId};

use crate::server_state::ServerState;

/// [`ToolDispatcher`] backed by an MCP [`ServerState`].
pub struct McpToolDispatcher {
    state: ServerState,
}

impl McpToolDispatcher {
    #[must_use]
    pub fn new(state: ServerState) -> Self {
        Self { state }
    }

    /// Wraps `Self::new` in an `Arc` for direct use with
    /// `AiTaskProcessor::with_tool_dispatcher`.
    #[must_use]
    pub fn new_arc(state: ServerState) -> Arc<dyn ToolDispatcher> {
        Arc::new(Self::new(state))
    }
}

#[async_trait]
impl ToolDispatcher for McpToolDispatcher {
    async fn dispatch(
        &self,
        task_id: TaskId,
        agent_id: AgentId,
        tool_name: &str,
        mut args: serde_json::Value,
        permission_mode: Option<&str>,
    ) -> anyhow::Result<String> {
        // `task_id` is threaded in here — the one place this bridge writes
        // it — rather than trusting an `args["task_id"]` the LLM's own
        // narration might (or might not) have set. `handle_tool_call_with_mode`
        // reads `args.get("task_id")` purely as a best-effort `run_id`
        // correlation fallback (see `dispatch.rs`'s `run_id_for_approval`); it
        // is never consulted for approval-bypass decisions (T0.1), so
        // overwriting it here with the caller-verified real task id is safe
        // and strictly more trustworthy than whatever the model wrote, if
        // anything.
        if let serde_json::Value::Object(ref mut map) = args {
            map.insert("task_id".to_string(), serde_json::json!(task_id.0));
            // Best-effort: also identify the calling agent, mirroring what
            // GUI-driven calls set explicitly.
            map.entry("agent_id".to_string())
                .or_insert_with(|| serde_json::json!(agent_id.0.to_string()));
        } else {
            args = serde_json::json!({
                "task_id": task_id.0,
                "agent_id": agent_id.0.to_string(),
            });
        }

        crate::skills_tools::with_turn_active_skill(
            None,
            crate::floor_gate::with_agent_origin(crate::dispatch::handle_tool_call_with_mode(
                &self.state,
                tool_name,
                args,
                permission_mode,
            )),
        )
        .await
    }

    fn select_tool_defs(
        &self,
        task_description: &str,
        permission_mode: Option<&str>,
        active_skill: Option<&str>,
    ) -> Vec<vox_actor_runtime::llm::LlmToolDef> {
        let turn_ctx = crate::llm_bridge::tool_selection::TurnContext {
            permission_mode: permission_mode.map(str::to_string),
            lanes: vec!["ai", "app"],
            active_skill_id: active_skill.map(str::to_string),
            max_tools: crate::llm_bridge::tool_selection::DEFAULT_RANKED_MAX_TOOLS,
            exclude_name_prefixes: vec!["vox_chat_", "vox_submit_task", "vox_spawn_agent"],
            pin_names: vec!["vox_repo_query_file", "vox_apply_structured_edit"],
            query: Some(task_description.to_string()),
        };
        let sel = crate::chat_tools::chat::agent_loop::select_prefix_locked_tools_for_turn(
            vox_mcp_registry::TOOL_REGISTRY,
            &self.state.skill_registry,
            &turn_ctx,
            task_description,
            None,
        );
        sel.selected
            .into_iter()
            .enumerate()
            .map(|(rank, entry)| {
                crate::chat_tools::chat::agent_loop::compact_tool_def_for_rank(
                    rank,
                    entry,
                    crate::input_schemas::tool_input_schema(entry.name),
                )
            })
            .collect()
    }

    fn load_skill_body(&self, skill_id_or_name: &str) -> Option<String> {
        let manifest = self
            .state
            .skill_registry
            .list(None)
            .into_iter()
            .find(|m| m.id == skill_id_or_name || m.name == skill_id_or_name)?;
        self.state
            .skill_registry
            .lookup(&manifest.id)
            .ok()
            .map(|s| s.body)
    }

    fn resolve_task_llm_config(
        &self,
        task_model_override: Option<&str>,
        routed_model: Option<&vox_orchestrator::models::ModelSpec>,
    ) -> Option<vox_actor_runtime::llm::LlmConfig> {
        if let Some(raw) = task_model_override.map(str::trim).filter(|s| !s.is_empty()) {
            if let Some(tag) = raw.strip_prefix("ollama/") {
                let base = vox_secrets::resolve_secret(vox_secrets::SecretId::OllamaUrl)
                    .expose()
                    .filter(|s| !s.trim().is_empty())
                    .map(str::to_string)
                    .unwrap_or_else(vox_config::inference::local_ollama_populi_base_url);
                let mut cfg = vox_actor_runtime::llm::LlmConfig::ollama(tag.to_string());
                cfg.base_url = Some(format!(
                    "{}/v1/chat/completions",
                    base.trim_end_matches('/')
                ));
                cfg.timeout_ms = Some(vox_config::timeouts::D_180S.as_millis() as u64);
                cfg.telemetry_skip_interaction = false;
                return Some(cfg);
            }
            if raw.contains('/') && !raw.starts_with("mens/") {
                let slug = raw.strip_prefix("openrouter/").unwrap_or(raw);
                return Some(vox_actor_runtime::llm::LlmConfig::openrouter(
                    slug.to_string(),
                ));
            }
            let models = self.state.orchestrator.models_handle();
            let reg = vox_orchestrator::sync_lock::rw_read(&*models);
            if let Some(spec) = reg.get(raw) {
                return crate::chat_tools::chat::agent_loop::model_spec_to_llm_config(&spec);
            }
        }
        routed_model.and_then(crate::chat_tools::chat::agent_loop::model_spec_to_llm_config)
    }

    fn notify_session_task_completed(&self, session_id: &str, task_id: TaskId, summary: &str) {
        let sid = session_id.trim();
        if sid.is_empty() {
            return;
        }
        let ctx_handle = self.state.orchestrator.context_handle();
        if let Ok(ctx) =
            crate::sync_poison::poison_rw_write(ctx_handle.write(), "orchestrator context")
        {
            ctx.set(
                AgentId(0),
                format!("task_outcome:{sid}:{}", task_id.0),
                summary,
                0,
            );
        }
        let note = format!(
            "[BACKGROUND TASK #{} COMPLETED]: {}",
            task_id.0,
            summary.chars().take(1200).collect::<String>()
        );
        self.state
            .steered_prompts
            .lock()
            .entry(sid.to_string())
            .or_default()
            .push(note);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn select_tool_defs_excludes_fork_bomb_and_chat_entry_tools() {
        let state = ServerState::new_test().await;
        let d = McpToolDispatcher::new(state);
        let defs = d.select_tool_defs("read src/lib.rs and run tests", None, None);
        assert!(!defs.is_empty());
        assert!(defs.iter().all(|t| {
            !t.name.starts_with("vox_chat_")
                && t.name != "vox_submit_task"
                && t.name != "vox_spawn_agent"
        }));
    }

    #[tokio::test]
    async fn notify_session_task_completed_records_outcome_and_steers_session() {
        let state = ServerState::new_test().await;
        let d = McpToolDispatcher::new(state.clone());
        d.notify_session_task_completed("sess-bg", TaskId(7), "verified 4/4 tests");
        let steered = state
            .steered_prompts
            .lock()
            .get("sess-bg")
            .cloned()
            .unwrap_or_default();
        assert!(steered.iter().any(
            |s| s.contains("BACKGROUND TASK #7 COMPLETED") && s.contains("verified 4/4 tests")
        ));
    }
}
