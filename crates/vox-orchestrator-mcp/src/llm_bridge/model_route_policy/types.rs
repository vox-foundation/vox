use vox_orchestrator::types::TaskCategory;

/// Heuristics for MCP chat model resolution from the orchestrator registry.
#[derive(Debug, Clone)]
pub struct McpChatModelResolution {
    /// When resolution fails, fall back to the cheapest free / cheapest model.
    pub allow_cheapest_fallback: bool,
    /// Task complexity hint (1–10) for registry routing.
    pub complexity: u8,
    /// Task category hint so MCP and orchestrator selection share the same
    /// intent (feeds `SelectionIntent::for_task` and the capability-pin
    /// heuristic). Defaults to `CodeGen` for that legacy purpose and most call
    /// sites never override it — NOT a reliable signal of the caller's actual
    /// task type, so the per-category cost/model policy feature deliberately
    /// does not key off this field here (see `resolve_mcp_chat_model_sync_inner`).
    pub task_category: TaskCategory,
    /// Prefer a free model with large context (ghost text / latency-sensitive paths).
    pub free_tier_latency_critical: bool,
    /// Hint that the workload is fill-in-the-middle (affects free-tier preference).
    pub free_tier_fill_in_middle: bool,
    /// When set, never return a paid model (sticky override included); errors if no free model.
    pub enforce_free_tier_only: bool,
    /// `tokens_used / effective_max` for the MCP LLM budget agent when known (raises routing complexity).
    pub context_fill_ratio: Option<f32>,
    /// Task clutch profile ("how much gas"). When `Some`, drives `SelectionAxes`
    /// from `effective_axes(clutch, risk)` and (for `Free`) constrains to the free
    /// pool. `None` keeps the legacy binary Economy/Performance fallback.
    pub clutch: Option<vox_orchestrator::mode::ClutchProfile>,
    /// Task risk posture. When `Some` alongside `clutch`, a `Low` posture's
    /// `ModelLean::Intelligence` overrides a cheap clutch toward intelligence-weighted axes.
    pub risk: Option<vox_orchestrator::mode::RiskPosture>,
    /// Who/what triggered this resolution. Every MCP tool call site constructs
    /// this struct directly from a live chat/editor feature, so `Interactive`
    /// is correct by construction here — no inference needed (contrast with
    /// `AgentTask.trigger_source`, which is genuinely optional/hinted).
    pub trigger_source: vox_orchestrator::mode::TriggerSource,
    /// `true` when Vox already ran web retrieval for this turn and injected
    /// numbered sources into the prompt (quick research, `research_turn::run_quick`).
    /// `Capability::SupportsWebSearch` means the *model itself* has built-in web
    /// search; that's a different mechanism than Vox's own retrieval, and requiring
    /// it here would wrongly exclude models (e.g. `google/gemini-3.8-flash`) whose
    /// catalog entry has `supports_web_search: false` even though the turn already
    /// has real evidence. See `resolve_mcp_chat_model_sync_inner`, which drops
    /// `Capability::SupportsWebSearch` from `required_capabilities` when this is set.
    pub web_evidence_supplied: bool,
    /// Task 8f: the user's own message for this turn — after `@mention`
    /// expansion but before conversation history, open files, retrieved
    /// context, or fetched web text are assembled into the full prompt the
    /// model actually sees. When `Some`, `resolve_mcp_chat_model_sync_inner`
    /// infers `required_capabilities` from THIS text only; every other use of
    /// `user_prompt` in the resolver (capability-pin model selection,
    /// complexity/context-length heuristics, the actual LLM call) keeps using
    /// the full prompt. `None` falls back to `user_prompt` — the pre-existing
    /// behavior — for call sites whose prompt IS the user's own message with
    /// no injected context mixed in (ghost text, inline edit, planning loops).
    pub capability_prompt: Option<String>,
    /// Optional pre-turn decision pack (`DEC-01`). `None` (default) is byte-for-byte
    /// today's routing. Patches only `task_category`/`complexity` left at their
    /// defaults; never overrides clutch or emits model ids.
    pub turn_decision_pack: Option<super::turn_decision_pack::TurnDecisionPack>,
    /// Exclude local HTTP providers (`Ollama`, `VoxLocal`, `PopuliMesh`) — set when
    /// `tier == "cloud"` or after an unpinned local endpoint fails its health probe.
    pub exclude_local_http: bool,
    /// Optional resolved workspace/turn target profile & MENS spoke routing policy (`ROUTE-01..02`).
    /// When `Some`, prevents mismatched domain LoRA adapters (`vox-lang`, `vox-arch`) from winning
    /// foreign-language turns and gates `VOX_LOCAL_PREFERRED_TASKS`.
    pub workspace_context: Option<vox_orchestrator::mode::ResolvedWorkspaceContext>,
}

impl Default for McpChatModelResolution {
    fn default() -> Self {
        Self {
            allow_cheapest_fallback: false,
            complexity: 5,
            task_category: TaskCategory::CodeGen,
            free_tier_latency_critical: false,
            free_tier_fill_in_middle: false,
            enforce_free_tier_only: false,
            context_fill_ratio: None,
            clutch: None,
            risk: None,
            trigger_source: vox_orchestrator::mode::TriggerSource::Interactive,
            web_evidence_supplied: false,
            capability_prompt: None,
            turn_decision_pack: None,
            exclude_local_http: false,
            workspace_context: None,
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_trigger_source_is_interactive() {
        let res = McpChatModelResolution::default();
        assert_eq!(
            res.trigger_source,
            vox_orchestrator::mode::TriggerSource::Interactive
        );
    }
}
