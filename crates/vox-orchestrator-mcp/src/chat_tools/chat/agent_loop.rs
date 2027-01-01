//! Task 1.3c (harness implementation spec §3.3): the real multi-turn, tool-calling
//! agent loop — the piece that finally wires together Tasks 1.1 (conversation
//! history), 1.2 (tool selection), 1.3a (tool_calls parsed from the wire response),
//! and 1.3b (tool_calls/tool_call_id carried on request messages).
//!
//! Finding F24 ("no code path in Vox ever passes tools to a model"): before this
//! module, every chat completion built its request with `tools: None`. This module
//! is the first that (a) selects a bounded tool subset for the turn
//! ([`crate::llm_bridge::tool_selection::select_tools_for_turn`]), (b) sends it to
//! the model via [`vox_actor_runtime::llm::llm_chat`] (the only call path that
//! carries `tools`/`tool_calls` end to end — see Task 1.3a/1.3b), (c) dispatches any
//! requested calls through [`crate::dispatch::handle_tool_call_with_mode`], and (d)
//! feeds the results back to the model as `role: "tool"` messages, looping until the
//! model stops requesting tools or a hard iteration bound is hit.
//!
//! Deliberately out of scope here (see Task 1.3c notes in the harness implementation
//! spec): per-turn skill-pin plumbing for `active_skill_id` (the caller can pass one
//! in if it has it cheaply at hand; this module does not go hunting for it), and any
//! new permission-mode taxonomy or dispatch mechanism — `permission_mode` is passed
//! straight through to `handle_tool_call_with_mode` exactly as that function already
//! requires (an authenticated transport-layer value, never LLM-composed).

use vox_actor_runtime::ActivityOptions;
use vox_actor_runtime::llm::{
    LlmChatMessage, LlmConfig, LlmResponse, LlmToolDef, llm_chat, llm_stream_events_activity,
};
use vox_mcp_registry::TOOL_REGISTRY;
use vox_orchestrator::events::AgentEventKind;
use vox_orchestrator::models::{ModelSpec, ProviderType};
use vox_orchestrator::types::AgentId;

use crate::input_schemas::tool_input_schema;
use crate::llm_bridge::tool_selection::{DEFAULT_RANKED_MAX_TOOLS, TurnContext};
use crate::server_state::ServerState;

/// Serializes test-only access to the process-global `OPENROUTER_BASE_URL` /
/// `OPENROUTER_API_KEY` env vars. Any `#[cfg(test)]` module in this crate that
/// mutates those vars (to point them at a `wiremock` server) must lock this —
/// a per-file lock is not enough, since `cargo test` runs test binaries'
/// tests concurrently across modules and a private per-module lock does not
/// serialize against a sibling module's private lock, letting two tests
/// stomp each other's env var value mid-request.
#[cfg(test)]
pub(crate) static CHAT_MESSAGE_ENV_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());

pub mod ast_slice_and_preflight;
mod batch_and_eval_gate;
mod context_and_memo;
pub mod lifecycle_hooks;
mod salvage_and_stream;
pub mod tool_refusal_detector;
mod turn_events;
pub mod zero_paper_and_ratchet;

pub use ast_slice_and_preflight::{
    FROZEN_PREFIX_CORE_TOOLS, PrefixLockedToolSelection, PreflightWriteReport, SymbolSlice,
    extract_symbol_slice, fold_code_to_ast_skeleton, preflight_check_write_guards,
    preflight_check_write_guards_for_repo, select_prefix_locked_tools_for_session,
    select_prefix_locked_tools_for_session_with_context, select_prefix_locked_tools_for_turn,
};
pub(crate) use context_and_memo::*;
pub use lifecycle_hooks::{
    HookDecision, HookEvent, OracleConsultationAdvisory, POST_TOOL_DECISION_PACK_SCHEMA_V1,
    PostToolDecisionPack, PostToolDirective, canonicalize_workspace_command,
    consult_oracle_model_advisory, consult_oracle_model_advisory_with_pack,
    evaluate_post_tool_batch_hook, evaluate_post_tool_batch_with_decision_pack,
    evaluate_pre_tool_use_hook, evaluate_pre_tool_use_hook_for_mode, evaluate_stop_hook,
    evaluate_stop_hook_with_decision_pack, resolve_mens_fast_apply_target,
    resolve_mens_fast_apply_target_with_pack,
};
pub use salvage_and_stream::try_parse_streaming_read_prefetch;
pub(crate) use salvage_and_stream::*;
pub use turn_events::AgentTurnOutcome;
pub(crate) use turn_events::{
    DEFAULT_MAX_ITERATIONS, model_spec_to_llm_config, receipt_turn_event, turn_event_for_result,
};
pub use zero_paper_and_ratchet::{
    TestRatchetReport, ZeroPaperAuditReport, audit_zero_paper_and_laziness,
    detect_hollow_and_stub_bodies, detect_magic_values_and_special_casing,
    detect_paper_code_symbols, extract_top_level_symbol_catalog, split_production_and_test_source,
    verify_test_ratchet_integrity,
};

pub use batch_and_eval_gate::apply_post_tool_confidence_escalation;
pub(crate) use batch_and_eval_gate::apply_repair_escalation_to_config;
#[cfg(test)]
pub(crate) use batch_and_eval_gate::begin_turn_checkpoint;
pub(crate) use batch_and_eval_gate::checkpoint_root;
#[cfg(feature = "eval-gate")]
pub use batch_and_eval_gate::eval_gate_agent_loop_terminates_check;
use batch_and_eval_gate::{
    RepairEscalationCtx, SchemaShieldAttempts, dispatch_tool_calls_batch,
    handle_repair_escalation_or_harvest_dpo, is_read_only_memoizable,
    record_harness_issue_if_crossed,
};
/// Run one user turn of the tool-calling agent loop to completion.
///
/// `messages` passed to the first `llm_chat` call is `[system] + prior_conversation
/// + [user]`; callers build `prior_conversation` via
/// [`super::conversation::load_conversation`] and the system prompt via
/// [`crate::chat_tools::build_system_prompt_with_skill`] — this function does not
///   duplicate either concern, it only takes the already-assembled strings/history.
///
/// Loops: select tools for the turn, call `llm_chat` with them, and if the response
/// carries `tool_calls`, dispatch each one and append the assistant tool-call
/// message plus one `role: "tool"` result message per call, then loop. Stops as
/// soon as a response has no tool_calls (returns its `content` as the final
/// answer), or after `max_iterations` model round-trips (whichever comes first —
/// see [`DEFAULT_MAX_ITERATIONS`] for why this bound must be real and finite).
///
/// `stream_tokens`: Task G1 (chat-harness-unification plan, Phase G). When
/// `true`, each iteration first tries [`llm_stream_activity`] instead of
/// [`llm_chat`], emitting `AgentEventKind::TokenStreamed { session_id, .. }`
/// on `state.orchestrator.event_bus()` — the SAME bus `orch_daemon` already
/// forwards to the GUI's `vox://agent-events` listener for background-task
/// streaming — as each content chunk arrives, so the GUI's quick-chat bubble
/// fills in progressively instead of only updating once the whole reply is
/// back. `vox_llm_egress::wire::stream_once` only parses `delta.content`, not
/// `delta.tool_calls`, so a turn where the model requests a tool call instead
/// of answering directly streams zero chunks; that (or any other stream
/// error) falls back to one ordinary non-streaming `llm_chat` call so tool
/// dispatch is never affected — see [`stream_final_answer`]'s doc comment.
/// `false` (every pre-existing caller) reproduces the exact prior behavior:
/// one plain `llm_chat` call per iteration, no bus emissions.
#[allow(dead_code, clippy::too_many_arguments)]
pub(crate) async fn run_agent_turn(
    state: &ServerState,
    session_id: Option<&str>,
    prior_conversation: Vec<LlmChatMessage>,
    system_prompt: String,
    user_message: String,
    permission_mode: Option<&str>,
    active_skill_id: Option<String>,
    llm_config_template: LlmConfig,
    max_iterations: usize,
    stream_tokens: bool,
) -> Result<AgentTurnOutcome, String> {
    run_agent_turn_with_cv(
        state,
        session_id,
        prior_conversation,
        system_prompt,
        user_message,
        permission_mode,
        active_skill_id,
        llm_config_template,
        max_iterations,
        stream_tokens,
        None,
        None,
    )
    .await
}

#[allow(clippy::too_many_arguments)]
pub(crate) async fn run_agent_turn_with_cv(
    state: &ServerState,
    session_id: Option<&str>,
    prior_conversation: Vec<LlmChatMessage>,
    system_prompt: String,
    user_message: String,
    permission_mode: Option<&str>,
    active_skill_id: Option<String>,
    llm_config_template: LlmConfig,
    max_iterations: usize,
    stream_tokens: bool,
    cv_policy: Option<super::cv_flywheel::CvFlywheelPolicy>,
    workspace_context: Option<vox_orchestrator::mode::ResolvedWorkspaceContext>,
) -> Result<AgentTurnOutcome, String> {
    run_agent_turn_with_governance(
        state,
        session_id,
        prior_conversation,
        system_prompt,
        user_message,
        None,
        permission_mode,
        active_skill_id,
        llm_config_template,
        max_iterations,
        stream_tokens,
        cv_policy,
        workspace_context,
        None,
        false,
    )
    .await
}

#[allow(clippy::too_many_arguments)]
pub(crate) async fn run_agent_turn_with_governance(
    state: &ServerState,
    session_id: Option<&str>,
    prior_conversation: Vec<LlmChatMessage>,
    system_prompt: String,
    user_message: String,
    raw_user_prompt: Option<String>,
    permission_mode: Option<&str>,
    active_skill_id: Option<String>,
    llm_config_template: LlmConfig,
    max_iterations: usize,
    stream_tokens: bool,
    cv_policy: Option<super::cv_flywheel::CvFlywheelPolicy>,
    workspace_context: Option<vox_orchestrator::mode::ResolvedWorkspaceContext>,
    effective_oversight_policy: Option<vox_orchestrator::oversight::EffectivePolicy>,
    json_mode: bool,
) -> Result<AgentTurnOutcome, String> {
    let mut stream_finalizer = stream_tokens.then(|| StreamTurnFinalizer::new(state, session_id));
    let raw_prompt_for_pester = raw_user_prompt.unwrap_or_else(|| {
        let base = extract_raw_utterance_for_tool_ranking(&user_message);
        base.split("\n\n## Turn Runtime Context")
            .next()
            .unwrap_or(base)
            .to_string()
    });
    let oversight_policy = effective_oversight_policy.unwrap_or_else(|| {
        let level = {
            let reg_arc = state.orchestrator.oversight_registry_handle();
            vox_orchestrator::sync_lock::rw_read(&*reg_arc).get_session_level(session_id)
        };
        vox_orchestrator::oversight::resolve(level)
    });
    let is_read_only_plan = permission_mode.is_some_and(|m| m.trim().eq_ignore_ascii_case("plan"));
    let mut had_terminal_guard_or_rejection_in_turn = false;
    let mut pester_auto_replies = 0usize;
    let mut clarification_interrupt_debited = false;
    const MAX_AUTO_PESTER_REPLIES: usize = 2;
    let mut harness_scorer = super::harness_issue_scorer::HarnessIssueScorer::new();
    // Read once per turn, not per tool call — the flag cannot change mid-turn
    // (no code path mutates it during a single `run_agent_turn` invocation).
    let harness_detection_enabled = {
        let cfg_handle = state.orchestrator.config_handle();
        crate::sync_poison::poison_rw_read(cfg_handle.read(), "orchestrator config")
            .map(|cfg| cfg.harness_issue_detection_enabled)
            .unwrap_or(false)
    };
    let trace_session_id = session_id
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or("");
    let trace_capture =
        crate::trace_log::is_training_capture_enabled(state) && !trace_session_id.is_empty();
    let system_prompt_digest = if trace_capture {
        vox_orchestrator::compute_context_blake3(&system_prompt).0
    } else {
        String::new()
    };
    let system_prompt_for_trace = if trace_capture {
        Some(system_prompt.clone())
    } else {
        None
    };
    let prior_conversation_len = prior_conversation.len();
    let mut messages: Vec<LlmChatMessage> = Vec::with_capacity(prior_conversation_len + 2);
    messages.push(LlmChatMessage {
        role: "system".into(),
        content: system_prompt,
        ..Default::default()
    });
    messages.extend(prior_conversation);
    messages.push(LlmChatMessage {
        role: "user".into(),
        content: vox_orchestrator::context_sanitizer::escape_user_prompt_special_tokens(
            &user_message,
        ),
        ..Default::default()
    });

    let (compaction_cfg, _) = super::conversation::resolve_session_compaction_config(
        state,
        session_id,
        Some(&llm_config_template.model),
    )
    .await;

    let mut turn_ctx = TurnContext {
        permission_mode: permission_mode.map(str::to_string),
        lanes: vec!["ai", "app"],
        active_skill_id: active_skill_id.clone(),
        max_tools: DEFAULT_RANKED_MAX_TOOLS,
        // Never offer chat-turn-entry tools (`vox_chat_*`, e.g. `vox_chat_message`)
        // as callable tools inside an agent turn. `select_tools_for_turn`'s
        // general-purpose skill-permission filter
        // (`skill_permissions::is_skill_infrastructure_tool`) deliberately
        // whitelists `vox_chat_*` through *skill* restrictions — that's correct for
        // other, non-recursive callers, so this exclusion is supplied here at the
        // `run_agent_turn` call site rather than being hardcoded in
        // `tool_selection.rs`. Without it, a model could dispatch
        // `vox_chat_message` via `handle_tool_call_with_mode`, which re-enters
        // `chat_message -> try_run_agent_turn -> run_agent_turn` — each re-entrant
        // call gets its own fresh `max_iterations` budget, so
        // `DEFAULT_MAX_ITERATIONS` alone would not bound the recursion depth.
        //
        // This is applied INSIDE `select_tools_for_turn`, before the `max_tools`
        // cap, so a `vox_chat_*` entry sitting within the first `DEFAULT_MAX_TOOLS`
        // registry-order entries no longer consumes a cap slot only to be
        // discarded afterward (which used to leave turns with fewer than
        // `DEFAULT_MAX_TOOLS` usable tools and could push a genuinely useful tool
        // just past the cap boundary out of reach).
        exclude_name_prefixes: vec!["vox_chat_"],
        // Registry order is alphabetical, so the plain `.take(max_tools)`
        // truncation made the delegation tools unreachable on every chat turn:
        // after the ai/app lane filter `vox_spawn_agent` is candidate ~166 of
        // ~188 and the cut lands at 40. Pin them so a chat turn can actually
        // delegate.
        //
        // This is not free: the cap is fixed, so each pin evicts the tool that
        // previously held the last slot. These three pins displaced
        // `vox_check_file_owner`, `vox_check_mood`, and `vox_check_workspace`
        // (previously slots 38-40, the cut ending at `vox_check_workspace`).
        // Pins keep the delegation tools inside the cap. The rest of the set is
        // ranked against this turn's text, so a late-alphabet tool can still be
        // offered when the message names it.
        pin_names: vec![
            "vox_spawn_agent",
            "vox_submit_task",
            "vox_task_status",
            "vox_answer_question",
            "vox_skill_use",
            "vox_repo_query_file",
        ],
        query: Some(extract_raw_utterance_for_tool_ranking(&user_message).to_string()),
    };
    if permission_mode != Some("plan") && !turn_ctx.pin_names.contains(&"vox_apply_structured_edit")
    {
        turn_ctx.pin_names.push("vox_apply_structured_edit");
    }
    let raw_ranking_utterance = extract_raw_utterance_for_tool_ranking(&user_message);
    // CTX-03: Whenever history contains compaction/CAS markers, always expose `vox_context_fetch`.
    let has_compaction_marker = messages.iter().any(|m| {
        m.content.contains("ARCHIVED TURN HANDLES")
            || m.content.contains("ANCHORED")
            || m.content.contains("context_cas")
            || m.content.contains("blake3:")
    });
    if has_compaction_marker && !turn_ctx.pin_names.contains(&"vox_context_fetch") {
        turn_ctx.pin_names.push("vox_context_fetch");
    }
    // SKILL-02: Emit a concise matching-skill hint when an installed skill clearly matches
    // the user's utterance and none is explicitly pinned yet.
    if turn_ctx.active_skill_id.is_none() {
        let lower_u = raw_ranking_utterance.to_ascii_lowercase();
        let word_matches = |haystack: &str, needle: &str| -> bool {
            if needle.is_empty() {
                return false;
            }
            haystack.match_indices(needle).any(|(start, _)| {
                let end = start + needle.len();
                let before_ok = haystack[..start]
                    .chars()
                    .next_back()
                    .is_none_or(|c| !c.is_ascii_alphanumeric());
                let after_ok = haystack[end..]
                    .chars()
                    .next()
                    .is_none_or(|c| !c.is_ascii_alphanumeric());
                before_ok && after_ok
            })
        };
        let best_skill = state
            .skill_registry
            .list(None)
            .into_iter()
            .filter_map(|m| {
                let id_l = m.id.to_ascii_lowercase();
                let name_l = m.name.to_ascii_lowercase();
                let desc_l = m.description.to_ascii_lowercase();
                let mut score = 0usize;
                if word_matches(&lower_u, &id_l) || word_matches(&lower_u, &name_l) {
                    score += 100;
                }
                for tok in lower_u.split(|c: char| !c.is_ascii_alphanumeric()) {
                    if tok.len() >= 4
                        && !matches!(
                            tok,
                            "this" | "that" | "with" | "from" | "have" | "what" | "your"
                        )
                    {
                        if word_matches(&id_l, tok) || word_matches(&name_l, tok) {
                            score += 30;
                        }
                        if word_matches(&desc_l, tok) {
                            score += 10;
                        }
                    }
                }
                (score >= 30).then_some((score, m.id))
            })
            .max_by_key(|(s, _)| *s);
        if let Some((_, matched_id)) = best_skill
            && let Some(last_msg) = messages.last_mut()
            && last_msg.role == "user"
            && !last_msg.content.contains("[MATCHING SKILL HINT:")
        {
            let args_json = serde_json::json!({ "id": matched_id }).to_string();
            last_msg.content.push_str(&format!(
                "\n\n[MATCHING SKILL HINT: call vox_skill_use {args_json} to load its workflow instructions before executing.]"
            ));
        }
    }
    // CAT-01/CAT-02 (flag `VOX_TURN_DECISION_PACKS`, default off ⇒ unchanged): compose the
    // existing skill/MCP/CLI catalogs into a top-K shortlist and let a calibrated choice hoist
    // an MCP tool into `pin_names`. Skill activation is deliberately NOT applied here: it would
    // install an allowlist that narrows the whole turn's tool surface. Fails open below threshold.
    let decision_packs_on = crate::chat_tools::skill_catalog::decision_packs_enabled();
    let mut chatarc_telemetry: Option<(bool, String)> = None;
    if decision_packs_on {
        use crate::chat_tools::skill_catalog as sc;
        let skill_entries: Vec<sc::CatalogEntry> = state
            .skill_registry
            .list(None)
            .iter()
            .map(|m| sc::CatalogEntry {
                name: m.name.clone(),
                description: m.description.clone(),
                reliability: None,
            })
            .collect();
        let shortlist = sc::build_chatarc_shortlist(
            raw_ranking_utterance,
            &skill_entries,
            TOOL_REGISTRY,
            &vox_capability_registry::bundled_index().rows,
            sc::MAX_CHATARC_SHORTLIST_K,
        );
        let choice = sc::lexical_dominance_choice(&shortlist, sc::CHATARC_DEFAULT_THRESHOLD);
        let mut probe = turn_ctx.clone();
        let outcome = sc::apply_chatarc_choice_to_turn(&shortlist, Some(&choice), &mut probe);
        turn_ctx.pin_names = probe.pin_names;
        chatarc_telemetry = Some((shortlist.has_pr_tool(), format!("{outcome:?}")));
    }
    let prior_spoke_hint = messages[1..messages.len().saturating_sub(1)]
        .iter()
        .rev()
        .find(|m| m.role == "user" && !m.content.trim().is_empty())
        .and_then(|m| {
            if let Some(ref ws_ctx) = workspace_context {
                let (spoke_opt, score, _, _, _, _, _) =
                    vox_orchestrator::models::ModelRegistry::score_conversational_turn_with_context(
                        &m.content, None, ws_ctx,
                    );
                (score >= 3).then_some(spoke_opt).flatten()
            } else {
                let (spoke, score, _, _, _, _, _) =
                    vox_orchestrator::models::ModelRegistry::score_conversational_turn_across_spokes(
                        &m.content, None,
                    );
                (score >= 3).then_some(spoke)
            }
        });
    let prefix_locked = select_prefix_locked_tools_for_session_with_context(
        trace_session_id,
        TOOL_REGISTRY,
        &state.skill_registry,
        &turn_ctx,
        raw_ranking_utterance,
        prior_spoke_hint,
        workspace_context.as_ref(),
    );
    let classified_spoke = prefix_locked.classified_spoke;
    let resolved_spoke = prefix_locked.resolved_spoke;
    let hub_mode = vox_orchestrator::subagent_dispatch::ExecutionPrivilegeMode::for_permission_wire(
        permission_mode,
    );
    let tool_defs: Vec<LlmToolDef> = prefix_locked
        .selected
        .iter()
        .filter(|e| !hub_mode.is_some_and(|m| m.strips(e.name)))
        .enumerate()
        .map(|(rank, entry)| compact_tool_def_for_rank(rank, entry, tool_input_schema(entry.name)))
        .collect();

    let activity_options = ActivityOptions::new();
    let mut model_used = String::new();
    let mut tool_calls_made = 0usize;
    let mut total_tokens = 0u64;
    let mut total_prompt_tokens = 0u64;
    let mut total_completion_tokens = 0u64;
    let mut total_cache_read_tokens = 0u64;
    let mut total_cost_usd: Option<f64> = None;
    let mut events: Vec<serde_json::Value> = Vec::new();
    let mut latency_ms: Option<u64> = None;
    let mut ttft_ms: Option<u64> = None;
    let mut tpot_ms: Option<f64> = None;
    // Task B2 salvage policy + Milestone v2.7..v3.4 SOTA harness telemetry.
    let mut telemetry: std::collections::HashMap<String, serde_json::Value> =
        std::collections::HashMap::new();
    if let Some(spoke) = resolved_spoke {
        telemetry.insert(
            "classified_spoke".to_string(),
            serde_json::Value::String(spoke.as_str().to_string()),
        );
    }
    if let Some(ref ws_ctx) = workspace_context {
        telemetry.insert(
            "workspace_target".to_string(),
            serde_json::Value::String(ws_ctx.target.as_str().to_string()),
        );
        telemetry.insert(
            "code_language".to_string(),
            serde_json::Value::String(ws_ctx.language.as_str().to_string()),
        );
        telemetry.insert(
            "spoke_policy".to_string(),
            serde_json::Value::String(ws_ctx.spoke_policy.to_label()),
        );
        telemetry.insert(
            "detection_tier".to_string(),
            serde_json::Value::String(ws_ctx.detection_tier.as_str().to_string()),
        );
    }
    telemetry.insert(
        "frozen_prefix_tools_count".to_string(),
        serde_json::json!(prefix_locked.frozen_prefix_count),
    );
    if let Some((has_pr, outcome)) = chatarc_telemetry {
        telemetry.insert(
            "chatarc_shortlist_has_pr_tool".to_string(),
            serde_json::Value::Bool(has_pr),
        );
        telemetry.insert(
            "chatarc_outcome".to_string(),
            serde_json::Value::String(outcome),
        );
    }
    if let Some(hint) = prefix_locked.deferred_catalog_hint {
        if let Some(last_msg) = messages.last_mut()
            && last_msg.role == "user"
            && !last_msg
                .content
                .contains("[DEFERRED MCP TOOLS AVAILABLE ON DEMAND:")
        {
            last_msg.content.push_str("\n\n");
            last_msg.content.push_str(&hint);
        }
        telemetry.insert(
            "deferred_tool_catalog_hint".to_string(),
            serde_json::Value::String(hint),
        );
    }
    let mut repair_loop_scorer = super::harness_issue_scorer::HarnessIssueScorer::new();
    let mut repair_escalated = false;
    let mut repair_deescalations = 0usize;
    let mut synchronous_repair_interventions = 0usize;
    let mut parallel_tool_batches_executed = 0usize;
    let mut auto_dpo_pairs_harvested = 0usize;
    let mut intraturn_observations_masked = 0usize;
    let mut intraturn_tokens_saved = 0usize;
    let mut kv_prefix_preserved_iterations = 0usize;
    let mut intraturn_read_tools_deduped = 0usize;
    let mut intraturn_read_memo_invalidations = 0usize;
    let mut read_tool_memo: std::collections::HashMap<(String, String), (usize, String, String)> =
        std::collections::HashMap::new();
    let mut tool_calls_trace: Vec<super::flight_recorder::ToolCallTraceEntry> = Vec::new();
    let mut tool_exec_total_ms: u64 = 0;
    let tool_schema_count = tool_defs.len();
    let tool_schema_est_tokens = super::flight_recorder::estimate_tool_defs_tokens(&tool_defs);
    let mut schemashield_attempts = SchemaShieldAttempts::new();
    let mut tool_msg_iterations: Vec<(usize, usize, String)> = Vec::new();
    let mut executed_tool_ledger: Vec<String> = Vec::new();
    let mut failed_tool_calls: std::collections::HashMap<String, String> =
        std::collections::HashMap::new();
    let mut stop_hook_intervened = false;
    let mut false_refusal_retries = 0usize;
    let mut search_tool_calls_in_turn = 0usize;
    let mut cv_state =
        super::cv_flywheel::CvFlywheelSessionState::new(cv_policy.unwrap_or_default());

    static NEXT_TRACE_TURN_SEQ: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);
    let turn_seq_num = NEXT_TRACE_TURN_SEQ.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let raw_trace_id = vox_telemetry::current_trace_ctx().trace_id.to_string();
    let turn_id = format!("turn-{turn_seq_num}");
    let trace_id = if raw_trace_id.trim().is_empty() {
        format!("trace-{turn_seq_num}")
    } else {
        raw_trace_id
    };
    let tool_catalog_digest = if trace_capture {
        let cat_json = serde_json::to_string(&tool_defs).unwrap_or_default();
        vox_orchestrator::compute_context_blake3(&cat_json).0
    } else {
        String::new()
    };
    let mut trace_seq: i64 = 0;
    let mut user_msg_event_id: Option<i64> = None;
    if trace_capture {
        let content_val = if let Some(ref db) = state.db {
            crate::trace_log::store_large_text_or_inline(db, &user_message).await
        } else {
            serde_json::Value::String(user_message.clone())
        };
        user_msg_event_id = crate::trace_log::emit_trace_event(
            state,
            trace_session_id,
            Some(&turn_id),
            Some(&trace_id),
            Some(trace_seq),
            None,
            "user",
            "user_msg",
            serde_json::json!({
                "content": content_val,
                "prior_turns": prior_conversation_len,
                "classified_spoke": classified_spoke.as_str(),
            }),
        )
        .await;
        if user_msg_event_id.is_some() {
            trace_seq += 1;
        }
    }

    for iteration in 0..max_iterations {
        // T3 Wave 4 (`T3-LOOP-CHECKPOINT-04`): Drain any mid-turn steer interventions promoted via
        // `ThreadRunQueue::promote_to_steer` and inject them into the active turn's message list.
        if let Some(sid) = session_id.filter(|s| !s.is_empty()) {
            let steered: Vec<String> = state.steered_prompts.lock().remove(sid).unwrap_or_default();
            if !steered.is_empty() {
                telemetry.insert(
                    "mid_turn_steers_injected".to_string(),
                    serde_json::json!(steered.len()),
                );
                for intervention in steered {
                    messages.push(LlmChatMessage {
                        role: "user".into(),
                        content: intervention,
                        ..Default::default()
                    });
                }
            }
        }
        if iteration >= 2 {
            if total_prompt_tokens >= compaction_cfg.trigger_at() as u64 {
                let (masked_now, saved_now, masked_blobs) =
                    mask_stale_intraturn_tool_messages_with_blobs(
                        &mut messages,
                        &tool_msg_iterations,
                        iteration,
                    );
                if !masked_blobs.is_empty()
                    && let Some(sid) = session_id.filter(|s| !s.is_empty())
                {
                    super::conversation::archive_context_blobs(state, sid, &masked_blobs).await;
                }
                if masked_now > 0 {
                    intraturn_observations_masked += masked_now;
                    intraturn_tokens_saved += saved_now;
                    telemetry.insert(
                        "intraturn_observations_masked".to_string(),
                        serde_json::json!(intraturn_observations_masked),
                    );
                    telemetry.insert(
                        "intraturn_tokens_saved".to_string(),
                        serde_json::json!(intraturn_tokens_saved),
                    );
                }
            } else {
                kv_prefix_preserved_iterations += 1;
                telemetry.insert(
                    "kv_prefix_preserved_iterations".to_string(),
                    serde_json::json!(kv_prefix_preserved_iterations),
                );
            }
        }
        let mut config = llm_config_template.clone();
        if repair_escalated {
            apply_repair_escalation_to_config(
                state,
                &llm_config_template,
                &mut config,
                &mut telemetry,
            );
        }
        config.tools = if tool_defs.is_empty() {
            None
        } else if search_tool_calls_in_turn >= 3 {
            telemetry.insert(
                "search_circuit_breaker_tripped".to_string(),
                serde_json::Value::Bool(true),
            );
            let filtered: Vec<LlmToolDef> = tool_defs
                .iter()
                .filter(|t| !tool_refusal_detector::is_search_circuit_breaker_tool(&t.name))
                .cloned()
                .collect();
            if filtered.is_empty() {
                None
            } else {
                Some(filtered)
            }
        } else {
            Some(tool_defs.clone())
        };

        let llm_req_event_id = if trace_capture {
            let mut req_payload = serde_json::json!({
                "iteration": iteration,
                "model_id": config.model,
                "provider": config.provider,
                "message_count": messages.len(),
                "tool_count": config.tools.as_ref().map_or(0, Vec::len),
                "repair_escalated": repair_escalated,
            });
            if iteration == 0
                && let (Some(db), Some(sys)) =
                    (state.db.as_ref(), system_prompt_for_trace.as_deref())
            {
                req_payload["system_prompt_ref"] =
                    crate::trace_log::store_large_text_or_inline(db, sys).await;
            }
            let eid = crate::trace_log::emit_trace_event(
                state,
                trace_session_id,
                Some(&turn_id),
                Some(&trace_id),
                Some(trace_seq),
                user_msg_event_id,
                "harness",
                "llm_request",
                req_payload,
            )
            .await;
            if eid.is_some() {
                trace_seq += 1;
            }
            eid
        } else {
            None
        };

        let (resp, did_emergency_compact) = run_with_overflow_retry(
            state,
            &activity_options,
            &mut messages,
            &config,
            session_id,
            stream_tokens,
            &compaction_cfg,
            &mut telemetry,
        )
        .await?;
        if did_emergency_compact {
            tool_msg_iterations.clear();
        }
        model_used = resp.model.clone();
        let iter_prompt_tokens = if resp.prompt_tokens > 0 {
            u64::from(resp.prompt_tokens)
        } else {
            messages
                .iter()
                .map(|m| {
                    vox_orchestrator::compaction::CompactionEngine::estimate_tokens(&m.content)
                        as u64
                })
                .sum()
        };
        let iter_completion_tokens = u64::from(resp.completion_tokens);
        total_prompt_tokens += iter_prompt_tokens;
        total_completion_tokens += iter_completion_tokens;
        total_tokens += u64::from(resp.prompt_tokens) + u64::from(resp.completion_tokens);
        total_cache_read_tokens += u64::from(resp.cache_read_tokens);
        if total_cache_read_tokens > 0 {
            telemetry.insert(
                "cache_read_tokens".to_string(),
                serde_json::json!(total_cache_read_tokens),
            );
        }
        if let Some(c) = resp.cost_usd {
            *total_cost_usd.get_or_insert(0.0) += c;
        }
        *latency_ms.get_or_insert(0) += resp.latency_ms;
        if ttft_ms.is_none() {
            ttft_ms = resp.ttft_ms;
        }
        tpot_ms = resp.tpot_ms.or(tpot_ms);

        // Task B2 + Phase 165 (`SOTA-UNIVERSAL-SALVAGE-01..03`) multi-format & multi-call salvage:
        // (1) structured `tool_calls` wins when present and non-empty;
        // (2) otherwise scan text content for 1..N tool-shaped JSON/XML blocks across all 5 dialects;
        // (3) otherwise this is a plain-text answer.
        let wire_calls = resp.tool_calls.unwrap_or_default();
        let (calls, salvaged) = if !wire_calls.is_empty() {
            (wire_calls, false)
        } else {
            let salvaged_candidates = salvage_tool_calls_from_text(&resp.content, &tool_defs);
            if !salvaged_candidates.is_empty() {
                let synthesized =
                    serde_json::from_value(serde_json::Value::Array(salvaged_candidates))
                        .unwrap_or_default();
                (synthesized, true)
            } else {
                (Vec::new(), false)
            }
        };

        let llm_resp_event_id = if trace_capture {
            let provenance = crate::trace_log::TraceProvenance {
                model_id: model_used.clone(),
                provider: config.provider.clone(),
                mens_adapter_digest: std::env::var("VOX_MENS_ADAPTER_DIGEST")
                    .ok()
                    .filter(|s| !s.trim().is_empty()),
                system_prompt_digest: system_prompt_digest.clone(),
                tool_catalog_digest: tool_catalog_digest.clone(),
                harness_git_sha: crate::trace_log::harness_git_sha().to_string(),
            };
            let content_val = if let Some(ref db) = state.db {
                crate::trace_log::store_large_text_or_inline(db, &resp.content).await
            } else {
                serde_json::Value::String(resp.content.clone())
            };
            let eid = crate::trace_log::emit_trace_event(
                state,
                trace_session_id,
                Some(&turn_id),
                Some(&trace_id),
                Some(trace_seq),
                llm_req_event_id,
                "assistant",
                "llm_response",
                serde_json::json!({
                    "iteration": iteration,
                    "content": content_val,
                    "tool_calls_count": calls.len(),
                    "salvaged": salvaged,
                    "prompt_tokens": iter_prompt_tokens,
                    "completion_tokens": iter_completion_tokens,
                    "did_emergency_compact": did_emergency_compact,
                    "provenance": provenance,
                }),
            )
            .await;
            if eid.is_some() {
                trace_seq += 1;
            }
            eid
        } else {
            None
        };

        if !calls.is_empty() {
            if salvaged {
                telemetry.insert(
                    "tool_call_salvaged".to_string(),
                    serde_json::Value::Bool(true),
                );
                telemetry.insert(
                    "salvaged_tool_calls_count".to_string(),
                    serde_json::json!(calls.len()),
                );
            }
            let mut tool_call_event_ids: Vec<Option<i64>> = Vec::with_capacity(calls.len());
            if trace_capture {
                for call in &calls {
                    let eid = crate::trace_log::emit_trace_event(
                        state,
                        trace_session_id,
                        Some(&turn_id),
                        Some(&trace_id),
                        Some(trace_seq),
                        llm_resp_event_id,
                        "assistant",
                        "tool_call",
                        serde_json::json!({
                            "tool_call_id": call.id,
                            "name": call.name,
                            "arguments": crate::capture_exempt::trace_value(
                                &call.name,
                                &serde_json::json!(call.arguments),
                            ),
                        }),
                    )
                    .await;
                    if eid.is_some() {
                        trace_seq += 1;
                    }
                    tool_call_event_ids.push(eid);
                }
            }
            messages.push(LlmChatMessage {
                role: "assistant".into(),
                content: resp.content,
                tool_calls: Some(calls.clone()),
                ..Default::default()
            });

            let batch_started = std::time::Instant::now();
            let dispatched_outcomes = dispatch_tool_calls_batch(
                state,
                session_id,
                Some(turn_id.as_str()),
                permission_mode,
                &calls,
                &read_tool_memo,
                &mut parallel_tool_batches_executed,
                &mut telemetry,
                &mut schemashield_attempts,
            )
            .await;
            let batch_elapsed_ms = batch_started.elapsed().as_millis() as u64;
            let batch_call_count = calls.len().max(1) as u64;
            let per_call_est_ms = batch_elapsed_ms / batch_call_count;
            tool_exec_total_ms = tool_exec_total_ms.saturating_add(batch_elapsed_ms);

            let was_repair_escalated_at_iter_start = repair_escalated;
            let mut iter_all_calls_clean = true;
            let mut iter_failed_calls = 0usize;
            for (call_idx, (call, (result, receipt))) in
                calls.iter().zip(dispatched_outcomes).enumerate()
            {
                tool_calls_made += 1;
                if tool_refusal_detector::is_search_circuit_breaker_tool(&call.name) {
                    search_tool_calls_in_turn += 1;
                }
                let dispatch_ok = result.is_ok();
                let mut content = match result {
                    Ok(s) => s,
                    Err(e) => format!("Error: {e}"),
                };
                let is_deduped_read_hit = content.contains("\"deduped_read_hit\":true");
                if is_deduped_read_hit {
                    intraturn_read_tools_deduped += 1;
                    telemetry.insert(
                        "intraturn_read_tools_deduped".to_string(),
                        serde_json::json!(intraturn_read_tools_deduped),
                    );
                }
                let call_succeeded = dispatch_ok
                    && !content.starts_with("Error:")
                    && !crate::server_state::tool_json_envelope_is_error(&content);
                tool_calls_trace.push(super::flight_recorder::ToolCallTraceEntry {
                    seq: tool_calls_made,
                    name: call.name.clone(),
                    args_preview: super::flight_recorder::truncate_preview(
                        &vox_redact::redact_args(&call.arguments).to_string(),
                        240,
                    ),
                    duration_ms: per_call_est_ms,
                    ok: call_succeeded,
                    memo_hit: is_deduped_read_hit,
                    result_bytes: content.len(),
                    result_preview: turn_events::redact_and_truncate_preview(&content, 240),
                });
                if !call_succeeded
                    && !is_read_only_memoizable(&call.name)
                    && (content.contains("was not approved (outcome:")
                        || content.contains(crate::floor_gate::FLOOR_SELF_APPROVAL_REFUSED)
                        || content.contains("READ_ONLY_REPO")
                        || content.contains("QUARANTINE GUARDRAIL")
                        || content.contains("TAINTED_FLOW_DENIED")
                        || content.contains("SYSTEM_INTERVENTION")
                        || content.contains("SCOPE_VIOLATION")
                        || content.contains("Rule of Two")
                        || content.contains("tool_not_in_profile")
                        || content.contains("PreToolUse hook blocked"))
                {
                    had_terminal_guard_or_rejection_in_turn = true;
                }
                if crate::scope_guard::WRITE_TOOLS.contains(&call.name.as_str()) {
                    let evicted =
                        invalidate_read_memo_for_write(&mut read_tool_memo, &call.arguments);
                    if evicted > 0 {
                        intraturn_read_memo_invalidations += 1;
                        telemetry.insert(
                            "intraturn_read_memo_invalidations".to_string(),
                            serde_json::json!(intraturn_read_memo_invalidations),
                        );
                    }
                } else if call_succeeded
                    && !is_deduped_read_hit
                    && is_read_only_memoizable(&call.name)
                {
                    let digest =
                        vox_crypto::hex_encode(&vox_crypto::secure_hash(content.as_bytes()));
                    let short_hash = digest.chars().take(16).collect::<String>();
                    let preview = content.chars().take(160).collect::<String>();
                    read_tool_memo.insert(
                        (
                            call.name.clone(),
                            canonicalize_tool_args_json(&call.arguments),
                        ),
                        (iteration, short_hash, preview),
                    );
                }
                let has_inline_verification_failure = content
                    .contains("\"auto_verification_failed\":true")
                    || content.contains("AUTO_VERIFICATION_FAILED");

                // SOTA-CASCADE-01..04 & SOTA-FLYWHEEL-01: Synchronous repair intervention
                // and live intra-turn Auto-DPO contrast pair harvesting.
                let is_error_or_verify_fail = !call_succeeded || has_inline_verification_failure;
                if is_error_or_verify_fail {
                    iter_all_calls_clean = false;
                    iter_failed_calls += 1;
                }
                let tool_result_event_id = if trace_capture {
                    let parent_call_eid = tool_call_event_ids.get(call_idx).copied().flatten();
                    let result_val = if crate::capture_exempt::is_exempt(&call.name) {
                        crate::capture_exempt::trace_value(&call.name, &serde_json::Value::Null)
                    } else if let Some(ref db) = state.db {
                        crate::trace_log::store_large_text_or_inline(db, &content).await
                    } else {
                        serde_json::Value::String(content.clone())
                    };
                    let eid = crate::trace_log::emit_trace_event(
                        state,
                        trace_session_id,
                        Some(&turn_id),
                        Some(&trace_id),
                        Some(trace_seq),
                        parent_call_eid,
                        "tool",
                        "tool_result",
                        serde_json::json!({
                            "tool_call_id": call.id,
                            "name": call.name,
                            "succeeded": call_succeeded,
                            "deduped_read_hit": is_deduped_read_hit,
                            "content": result_val,
                        }),
                    )
                    .await;
                    if eid.is_some() {
                        trace_seq += 1;
                    }
                    if !call_succeeded
                        && crate::trace_log::emit_trace_label_seq(
                            state,
                            trace_session_id,
                            Some(&turn_id),
                            Some(&trace_id),
                            Some(trace_seq),
                            "harness",
                            crate::trace_log::TraceLabel {
                                target_event_id: eid,
                                signal: "tool_error".to_string(),
                                value: "negative".to_string(),
                                source: "tool_dispatch".to_string(),
                                confidence: 1.0,
                                metadata: Some(serde_json::json!({
                                    "tool": call.name,
                                    "tool_call_id": call.id,
                                })),
                            },
                        )
                        .await
                        .is_some()
                    {
                        trace_seq += 1;
                    }
                    if has_inline_verification_failure
                        && crate::trace_log::emit_trace_label_seq(
                            state,
                            trace_session_id,
                            Some(&turn_id),
                            Some(&trace_id),
                            Some(trace_seq),
                            "harness",
                            crate::trace_log::TraceLabel {
                                target_event_id: eid,
                                signal: "verification_failed".to_string(),
                                value: "negative".to_string(),
                                source: "post_verification".to_string(),
                                confidence: 1.0,
                                metadata: Some(serde_json::json!({
                                    "tool": call.name,
                                    "tool_call_id": call.id,
                                })),
                            },
                        )
                        .await
                        .is_some()
                    {
                        trace_seq += 1;
                    }
                    eid
                } else {
                    None
                };
                let repair_repeated = repair_loop_scorer.record(
                    &call.name,
                    &call.arguments.to_string(),
                    if is_error_or_verify_fail {
                        &content
                    } else {
                        ""
                    },
                );
                let prev_repair_interventions = synchronous_repair_interventions;
                handle_repair_escalation_or_harvest_dpo(RepairEscalationCtx {
                    state,
                    session_id,
                    turn_id: Some(&turn_id),
                    trace_id: Some(&trace_id),
                    trace_seq: &mut trace_seq,
                    tool_result_event_id,
                    classified_spoke,
                    user_message: &user_message,
                    call,
                    content: &mut content,
                    is_error_or_verify_fail,
                    has_inline_verification_failure,
                    repair_repeated,
                    failed_tool_calls: &mut failed_tool_calls,
                    synchronous_repair_interventions: &mut synchronous_repair_interventions,
                    repair_escalated: &mut repair_escalated,
                    auto_dpo_pairs_harvested: &mut auto_dpo_pairs_harvested,
                    telemetry: &mut telemetry,
                })
                .await;
                if trace_capture && synchronous_repair_interventions > prev_repair_interventions {
                    let eid = crate::trace_log::emit_trace_event(
                        state,
                        trace_session_id,
                        Some(&turn_id),
                        Some(&trace_id),
                        Some(trace_seq),
                        tool_result_event_id,
                        "harness",
                        "harness_intervention",
                        serde_json::json!({
                            "kind": "synchronous_repair_intervention",
                            "tool": call.name,
                            "tool_call_id": call.id,
                            "count": synchronous_repair_interventions,
                        }),
                    )
                    .await;
                    if eid.is_some() {
                        trace_seq += 1;
                    }
                }

                // Derived from the RESULT (`call_succeeded`, computed above from
                // what dispatch actually did), never from `call.arguments` alone
                // — see `turn_event_for_result`'s doc comment for why that
                // distinction is security-load-bearing.
                if let Some(ev) =
                    turn_event_for_result(&call.name, &call.arguments, &content, call_succeeded)
                {
                    events.push(ev);
                }
                if let Some(r) = receipt {
                    events.push(receipt_turn_event(
                        &r,
                        state.orchestrator.verify_tool_receipt(&r.receipt_id),
                    ));
                }

                record_harness_issue_if_crossed(
                    state,
                    session_id,
                    harness_detection_enabled,
                    &mut harness_scorer,
                    call,
                    &content,
                );
                if call_succeeded
                    && cv_state.can_run_pass()
                    && let Some(ui_target) = super::cv_flywheel::extract_ui_write_target(
                        &call.name,
                        &call.arguments,
                        state.workspace_root.as_deref(),
                    )
                {
                    super::cv_flywheel::run_cv_flywheel_post_write_pass(
                        state,
                        session_id,
                        &turn_id,
                        &trace_id,
                        &mut trace_seq,
                        &mut cv_state,
                        &ui_target,
                        &user_message,
                        &mut content,
                        &mut events,
                        &mut telemetry,
                    )
                    .await;
                }

                let (capped_content, capped_tokens_saved, capped_blob) =
                    cap_and_summarize_tool_output_with_blob(&call.name, &content);
                if let Some(blob) = capped_blob
                    && let Some(sid) = session_id.filter(|s| !s.is_empty())
                {
                    super::conversation::archive_context_blobs(state, sid, &[blob]).await;
                }
                if capped_tokens_saved > 0 {
                    intraturn_tokens_saved += capped_tokens_saved;
                    telemetry.insert(
                        "intraturn_tokens_saved".to_string(),
                        serde_json::json!(intraturn_tokens_saved),
                    );
                }
                executed_tool_ledger.push(format!(
                    "{}:{}",
                    call.name,
                    if call_succeeded { "ok" } else { "err" }
                ));
                messages.push(crate::tool_images::llm_tool_message(
                    call.id.clone(),
                    call.name.clone(),
                    capped_content,
                    &vox_config::paths::browser_frames_cache_dir(),
                ));
                let pushed_idx = messages.len() - 1;
                tool_msg_iterations.push((pushed_idx, iteration, call.name.clone()));
                crate::tool_images::retain_latest_tool_image(&mut messages);
            }
            if decision_packs_on && !repair_escalated && !calls.is_empty() {
                // DEC-02: post-tool confidence = clean-call share of this batch; below the
                // threshold it re-enters the existing repair escalation (no new loop).
                let pack = PostToolDecisionPack {
                    schema_version: POST_TOOL_DECISION_PACK_SCHEMA_V1.to_string(),
                    model_still_ok_prob: 1.0 - (iter_failed_calls as f64 / calls.len() as f64),
                    confidence_threshold: 0.5,
                    directive: None,
                    block_reason: None,
                };
                if pack.should_reenter_repair_escalation() {
                    repair_escalated = true;
                    telemetry.insert(
                        "post_tool_low_confidence_escalated".to_string(),
                        serde_json::Value::Bool(true),
                    );
                    telemetry.insert(
                        "post_tool_model_still_ok_prob".to_string(),
                        serde_json::json!(pack.model_still_ok_prob),
                    );
                }
            }
            if should_deescalate_repair_cascade(
                was_repair_escalated_at_iter_start,
                iter_all_calls_clean,
            ) {
                repair_escalated = false;
                repair_deescalations += 1;
                telemetry.insert(
                    "repair_deescalations".to_string(),
                    serde_json::json!(repair_deescalations),
                );
            }
            if !executed_tool_ledger.is_empty() {
                telemetry.insert(
                    "turn_tool_ledger".to_string(),
                    serde_json::json!(executed_tool_ledger),
                );
            }

            if iteration + 1 == max_iterations {
                if trace_capture {
                    emit_turn_end_event(
                        state,
                        trace_session_id,
                        &turn_id,
                        &trace_id,
                        &mut trace_seq,
                        llm_resp_event_id,
                        true,
                        tool_calls_made,
                        total_tokens,
                        &model_used,
                        None,
                    )
                    .await;
                }
                if let Some(fin) = stream_finalizer.take() {
                    fin.finish("length");
                }
                return Ok(AgentTurnOutcome {
                    final_text: String::new(),
                    model_used,
                    tool_calls_made,
                    tool_calls_dispatched: tool_calls_made,
                    reply_text: None,
                    telemetry,
                    hit_iteration_limit: true,
                    total_tokens,
                    events,
                    latency_ms,
                    ttft_ms,
                    tpot_ms,
                    cache_read_tokens: total_cache_read_tokens,
                    cost_usd: total_cost_usd,
                    prompt_tokens: total_prompt_tokens,
                    completion_tokens: total_completion_tokens,
                    clarification_interrupt_debited,
                    pester_auto_replies,
                    tool_calls_trace,
                    tool_schema_count,
                    tool_schema_est_tokens,
                    tool_exec_total_ms,
                    repair_interventions: synchronous_repair_interventions,
                    active_skill: crate::skills_tools::current_turn_active_skill()
                        .or_else(|| active_skill_id.clone()),
                });
            }
            // Otherwise loop: ask the model again with the tool results appended.
        } else {
            if tool_refusal_detector::should_retry_false_tool_refusal(
                &resp.content,
                tool_defs.len(),
                tool_calls_made,
                false_refusal_retries >= tool_refusal_detector::MAX_REFUSAL_CORRECTIONS,
            ) && iteration + 1 < max_iterations
            {
                false_refusal_retries += 1;
                telemetry.insert(
                    "false_tool_refusal_retried".to_string(),
                    serde_json::Value::Bool(true),
                );
                telemetry.insert(
                    "false_tool_refusal_retry_count".to_string(),
                    serde_json::json!(false_refusal_retries),
                );
                if trace_capture {
                    let eid = crate::trace_log::emit_trace_event(
                        state,
                        trace_session_id,
                        Some(&turn_id),
                        Some(&trace_id),
                        Some(trace_seq),
                        llm_resp_event_id,
                        "harness",
                        "harness_intervention",
                        serde_json::json!({
                            "kind": "false_tool_refusal_retry",
                            "retry_count": false_refusal_retries,
                        }),
                    )
                    .await;
                    if eid.is_some() {
                        trace_seq += 1;
                    }
                }
                let active_names: Vec<&str> = tool_defs.iter().map(|t| t.name.as_str()).collect();
                let reminder =
                    tool_refusal_detector::build_tool_refusal_recovery_reminder(&active_names);
                if stream_tokens {
                    reset_resumable_stream_for_continuation(state, session_id);
                }
                messages.push(LlmChatMessage {
                    role: "assistant".into(),
                    content: resp.content,
                    ..Default::default()
                });
                messages.push(LlmChatMessage {
                    role: "user".into(),
                    content: reminder,
                    ..Default::default()
                });
                continue;
            }
            let unresolved_paper_warnings = telemetry
                .get("unresolved_paper_code_warnings")
                .and_then(|v| v.as_u64())
                .unwrap_or(0) as usize;
            if !stop_hook_intervened
                && unresolved_paper_warnings > 0
                && iteration + 1 < max_iterations
                && let HookDecision::Block { reason } =
                    evaluate_stop_hook(&resp.content, unresolved_paper_warnings)
            {
                stop_hook_intervened = true;
                telemetry.insert(
                    "stop_hook_intervened".to_string(),
                    serde_json::Value::Bool(true),
                );
                if trace_capture {
                    let eid = crate::trace_log::emit_trace_event(
                        state,
                        trace_session_id,
                        Some(&turn_id),
                        Some(&trace_id),
                        Some(trace_seq),
                        llm_resp_event_id,
                        "harness",
                        "harness_intervention",
                        serde_json::json!({
                            "kind": "stop_hook_block",
                            "reason": reason,
                        }),
                    )
                    .await;
                    if eid.is_some() {
                        trace_seq += 1;
                    }
                }
                if stream_tokens {
                    reset_resumable_stream_for_continuation(state, session_id);
                }
                messages.push(LlmChatMessage {
                    role: "assistant".into(),
                    content: resp.content,
                    ..Default::default()
                });
                messages.push(LlmChatMessage {
                    role: "user".into(),
                    content: format!("[STOP HOOK QUALITY GATE INTERVENTION: {reason}]"),
                    ..Default::default()
                });
                continue;
            }
            // Anti-pester attention/oversight stop gate (`PESTER-AUTO-01..05`).
            {
                let att_snap = {
                    let bm = state.orchestrator.budget_manager_handle();
                    vox_orchestrator::sync_lock::rw_read(&*bm).attention_snapshot()
                };
                let (attention_enabled, attention_alert_threshold, base_interrupt_cost_ms) =
                    state.live_attention_config();
                let trust_score = crate::attention_policy::trust_for_session(state, session_id);
                let pending_backlog =
                    crate::attention_policy::pending_backlog_for_session_async(state, session_id)
                        .await;
                let agent_id = session_id
                    .and_then(|sid| state.orchestrator.agent_for_session_id(sid))
                    .unwrap_or(AgentId(0));
                let agent_id_label = agent_id.0.to_string();
                let cal_offset = state
                    .orchestrator
                    .interruption_calibration()
                    .chat_clarification_gain_offset_bits;
                let now_ms = std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .map(|d| d.as_millis() as u64)
                    .unwrap_or(0);
                let pester_decision = {
                    let inbox_arc = state.orchestrator.attention_inbox_handle();
                    let mut inbox = vox_orchestrator::sync_lock::rw_write(&*inbox_arc);
                    vox_orchestrator::attention::evaluate_pester_gate(
                        &vox_orchestrator::attention::PesterEvaluationInput {
                            raw_user_prompt: &raw_prompt_for_pester,
                            candidate_reply: &resp.content,
                            agent_id_label: &agent_id_label,
                            is_read_only_or_plan: is_read_only_plan,
                            json_mode,
                            had_terminal_guard_or_rejection:
                                had_terminal_guard_or_rejection_in_turn,
                            auto_replies_used: pester_auto_replies,
                            max_auto_replies: MAX_AUTO_PESTER_REPLIES,
                            iteration_can_continue: iteration + 1 < max_iterations,
                            tool_calls_made,
                            attention: &att_snap,
                            attention_enabled,
                            attention_alert_threshold,
                            base_interrupt_cost_ms,
                            oversight_policy: &oversight_policy,
                            trust_score,
                            pending_backlog,
                            channel: vox_orchestrator::InterruptionChannel::ChatClarification,
                            calibration_gain_offset_bits: cal_offset,
                            now_ms,
                        },
                        Some(&mut inbox),
                    )
                };
                match pester_decision {
                    vox_orchestrator::attention::PesterGateDecision::AutoReplyAndContinue {
                        pester_kind,
                        auto_reply_message,
                        policy_reason,
                        deferred,
                        expected_gain_bits,
                    } => {
                        pester_auto_replies += 1;
                        telemetry.insert(
                            "pester_auto_replies".to_string(),
                            serde_json::json!(pester_auto_replies),
                        );
                        telemetry.insert(
                            "pester_gate_last_decision".to_string(),
                            serde_json::json!("auto_reply_and_continue"),
                        );
                        telemetry.insert(
                            "pester_gate_last_kind".to_string(),
                            serde_json::json!(format!("{pester_kind:?}")),
                        );
                        telemetry.insert(
                            "pester_gate_last_reason".to_string(),
                            serde_json::json!(policy_reason),
                        );
                        state.record_attention_event(vox_orchestrator::AttentionEvent {
                            agent_id,
                            task_id: None,
                            event_type: if deferred {
                                vox_orchestrator::AttentionEventType::PolicyDeferred
                            } else {
                                vox_orchestrator::AttentionEventType::PolicyProceedAuto
                            },
                            tier: vox_orchestrator::ApprovalTier::AutoApprove,
                            cost_ms: 0,
                            outcome: vox_orchestrator::ApprovalOutcome::AutoApproved,
                            trust_score_at_time: trust_score,
                            effective_complexity: 2.0,
                            decision_entropy_bits: expected_gain_bits,
                            timestamp_ms: now_ms,
                            channel: Some("vox_chat_message".to_string()),
                            policy_reason: Some(policy_reason.clone()),
                        });
                        let pester_kind_wire = pester_kind.as_wire_str();
                        let fid = state.feedback().register(
                            vox_orchestrator::feedback::FeedbackKind::Clarification,
                            resp.content.clone(),
                            vec![],
                            vec![],
                            None,
                            expected_gain_bits,
                            0,
                            vox_orchestrator::feedback::Surface::Withheld,
                            session_id.map(str::to_string),
                            Some(agent_id),
                            now_ms,
                            Some(serde_json::json!({
                                "channel": "vox_chat_message",
                                "pester_kind": pester_kind_wire,
                                "auto_steered": true,
                                "policy_reason": policy_reason,
                            })),
                        );
                        events.push(super::turn_events::pester_auto_steered_event(
                            pester_kind_wire,
                            oversight_policy.level.id(),
                            pester_auto_replies,
                            Some(&fid.0),
                            Some("vox_chat_message"),
                            Some(&policy_reason),
                        ));
                        if trace_capture {
                            let eid = crate::trace_log::emit_trace_event(
                                state,
                                trace_session_id,
                                Some(&turn_id),
                                Some(&trace_id),
                                Some(trace_seq),
                                llm_resp_event_id,
                                "harness",
                                "harness_intervention",
                                serde_json::json!({
                                    "kind": "anti_pester_auto_reply",
                                    "attempt": pester_auto_replies,
                                    "reason": policy_reason,
                                }),
                            )
                            .await;
                            if eid.is_some() {
                                trace_seq += 1;
                            }
                        }
                        if stream_tokens {
                            reset_resumable_stream_for_continuation(state, session_id);
                        }
                        messages.push(LlmChatMessage {
                            role: "assistant".into(),
                            content: resp.content,
                            ..Default::default()
                        });
                        messages.push(LlmChatMessage {
                            role: "user".into(),
                            content: auto_reply_message,
                            ..Default::default()
                        });
                        continue;
                    }
                    vox_orchestrator::attention::PesterGateDecision::AllowStop {
                        pester_kind,
                        debit_interrupt_ms,
                        policy_reason,
                    } => {
                        if debit_interrupt_ms > 0 {
                            let q_key = crate::chat_socrates_meta::mcp_questioning_session_key(
                                state,
                                "vox_chat_message",
                                session_id,
                            );
                            let entropy_bits = match pester_kind {
                                vox_orchestrator::attention::PesterKind::ClarificationPester {
                                    gain_bits,
                                    ..
                                } => gain_bits,
                                vox_orchestrator::attention::PesterKind::HighRiskConfirmation => {
                                    0.40
                                }
                                vox_orchestrator::attention::PesterKind::PermissionPester => 0.08,
                                vox_orchestrator::attention::PesterKind::NotPestering => 0.0,
                            };
                            let evt = vox_orchestrator::AttentionEvent {
                                agent_id,
                                task_id: None,
                                event_type: vox_orchestrator::AttentionEventType::A2AInterrupt,
                                tier: vox_orchestrator::ApprovalTier::Confirm,
                                cost_ms: debit_interrupt_ms,
                                outcome: vox_orchestrator::ApprovalOutcome::Approved,
                                trust_score_at_time: trust_score,
                                effective_complexity: 5.0,
                                decision_entropy_bits: entropy_bits,
                                timestamp_ms: now_ms,
                                channel: Some("vox_chat_message".to_string()),
                                policy_reason: Some(policy_reason.clone()),
                            };
                            state.record_clarification_interrupt(&q_key, debit_interrupt_ms, evt);
                            let pester_kind_wire = pester_kind.as_wire_str();
                            state.feedback().register(
                                vox_orchestrator::feedback::FeedbackKind::Clarification,
                                resp.content.clone(),
                                vec![],
                                vec![],
                                None,
                                entropy_bits,
                                debit_interrupt_ms,
                                vox_orchestrator::feedback::Surface::NeedsYou,
                                session_id.map(str::to_string),
                                Some(agent_id),
                                now_ms,
                                Some(serde_json::json!({
                                    "channel": "vox_chat_message",
                                    "pester_kind": pester_kind_wire,
                                    "auto_steered": false,
                                    "policy_reason": policy_reason,
                                })),
                            );
                            clarification_interrupt_debited = true;
                            telemetry.insert(
                                "pester_gate_last_decision".to_string(),
                                serde_json::json!("allow_stop_debited"),
                            );
                            telemetry.insert(
                                "pester_gate_last_kind".to_string(),
                                serde_json::json!(format!("{pester_kind:?}")),
                            );
                        }
                    }
                }
            }
            let final_text = Box::pin(super::mermaid_repair::observe_and_repair_turn_mermaid(
                state,
                &resp.content,
                permission_mode,
                &mut tool_calls_made,
                &mut events,
                &mut telemetry,
            ))
            .await;
            let (quality_metrics, quality_dpo_eligible) =
                evaluate_turn_quality_and_gate_dpo(&user_message, &final_text, None);
            telemetry.insert(
                "response_quality_score".to_string(),
                serde_json::json!(quality_metrics.quality_score),
            );
            telemetry.insert(
                "response_quality_bucket".to_string(),
                serde_json::json!(quality_metrics.bucket),
            );
            telemetry.insert(
                "response_quality_dpo_eligible".to_string(),
                serde_json::Value::Bool(quality_dpo_eligible),
            );
            {
                let models_handle = state.orchestrator.models_handle();
                if let Ok(mut reg) =
                    crate::sync_poison::poison_rw_write(models_handle.write(), "models registry")
                {
                    reg.record_response_quality_observation(
                        &model_used,
                        quality_metrics.quality_score,
                    );
                }
            }
            if trace_capture {
                emit_turn_end_event(
                    state,
                    trace_session_id,
                    &turn_id,
                    &trace_id,
                    &mut trace_seq,
                    llm_resp_event_id,
                    false,
                    tool_calls_made,
                    total_tokens,
                    &model_used,
                    Some((
                        quality_metrics.quality_score,
                        serde_json::json!(quality_metrics.bucket),
                    )),
                )
                .await;
            }
            if let Some(fin) = stream_finalizer.take() {
                fin.finish("stop");
            }
            return Ok(AgentTurnOutcome {
                final_text: final_text.clone(),
                model_used,
                tool_calls_made,
                tool_calls_dispatched: tool_calls_made,
                reply_text: Some(final_text),
                telemetry,
                hit_iteration_limit: false,
                total_tokens,
                events,
                latency_ms,
                ttft_ms,
                tpot_ms,
                cache_read_tokens: total_cache_read_tokens,
                cost_usd: total_cost_usd,
                prompt_tokens: total_prompt_tokens,
                completion_tokens: total_completion_tokens,
                clarification_interrupt_debited,
                pester_auto_replies,
                tool_calls_trace,
                tool_schema_count,
                tool_schema_est_tokens,
                tool_exec_total_ms,
                repair_interventions: synchronous_repair_interventions,
                active_skill: crate::skills_tools::current_turn_active_skill()
                    .or_else(|| active_skill_id.clone()),
            });
        }
    }

    // Unreachable in practice: the `iteration + 1 == max_iterations` check above
    // always returns before the loop would fall through here. Kept as a defensive
    // fallback so the function has no silent infinite-loop path even if the loop
    // bound logic above is ever refactored incorrectly.
    if trace_capture {
        emit_turn_end_event(
            state,
            trace_session_id,
            &turn_id,
            &trace_id,
            &mut trace_seq,
            None,
            true,
            tool_calls_made,
            total_tokens,
            &model_used,
            None,
        )
        .await;
    }
    if let Some(fin) = stream_finalizer.take() {
        fin.finish("length");
    }
    Ok(AgentTurnOutcome {
        final_text: String::new(),
        model_used,
        tool_calls_made,
        tool_calls_dispatched: tool_calls_made,
        reply_text: None,
        telemetry,
        hit_iteration_limit: true,
        total_tokens,
        events,
        latency_ms,
        ttft_ms,
        tpot_ms,
        cache_read_tokens: total_cache_read_tokens,
        cost_usd: total_cost_usd,
        prompt_tokens: total_prompt_tokens,
        completion_tokens: total_completion_tokens,
        clarification_interrupt_debited,
        pester_auto_replies,
        tool_calls_trace,
        tool_schema_count,
        tool_schema_est_tokens,
        tool_exec_total_ms,
        repair_interventions: synchronous_repair_interventions,
        active_skill: crate::skills_tools::current_turn_active_skill()
            .or_else(|| active_skill_id.clone()),
    })
}

#[allow(clippy::too_many_arguments)]
async fn emit_turn_end_event(
    state: &ServerState,
    session_id: &str,
    turn_id: &str,
    trace_id: &str,
    trace_seq: &mut i64,
    parent_event_id: Option<i64>,
    hit_iteration_limit: bool,
    tool_calls_made: usize,
    total_tokens: u64,
    model_used: &str,
    quality: Option<(f64, serde_json::Value)>,
) {
    let eid = crate::trace_log::emit_trace_event(
        state,
        session_id,
        Some(turn_id),
        Some(trace_id),
        Some(*trace_seq),
        parent_event_id,
        "harness",
        "turn_end",
        serde_json::json!({
            "hit_iteration_limit": hit_iteration_limit,
            "tool_calls_made": tool_calls_made,
            "total_tokens": total_tokens,
            "model_used": model_used,
            "quality_score": quality.as_ref().map(|(s, _)| *s),
            "quality_bucket": quality.as_ref().map(|(_, b)| b.clone()),
        }),
    )
    .await;
    if eid.is_some() {
        *trace_seq += 1;
    }
}

async fn invoke_llm_once(
    state: &ServerState,
    activity_options: &ActivityOptions,
    messages: &[LlmChatMessage],
    config: &LlmConfig,
    session_id: Option<&str>,
    stream_tokens: bool,
) -> Result<LlmResponse, String> {
    // SSOT §2.1: compress XML-fenced prose only (never code), session-stable bytes.
    let compressed = crate::prose_compress::compress_messages_for_session(session_id, messages);
    let messages = compressed.as_deref().unwrap_or(messages);
    if stream_tokens
        && let Some(r) = stream_final_answer(
            state,
            activity_options,
            messages,
            config.clone(),
            session_id,
        )
        .await
    {
        return Ok(r);
    }
    match llm_chat(activity_options, messages.to_vec(), config.clone()).await {
        vox_actor_runtime::ActivityResult::Ok(Ok(r)) => {
            if stream_tokens
                && !r.content.is_empty()
                && r.tool_calls.as_ref().is_none_or(Vec::is_empty)
            {
                hydrate_resumable_stream_from_unary_fallback(state, session_id, &r.content);
            }
            Ok(r)
        }
        vox_actor_runtime::ActivityResult::Ok(Err(e)) => Err(e),
        vox_actor_runtime::ActivityResult::Failed(e) => Err(format!("{e:?}")),
        vox_actor_runtime::ActivityResult::Cancelled => {
            Err("llm_chat activity cancelled".to_string())
        }
    }
}

/// Invoke the LLM and, if the provider rejects the request with a context-overflow error,
/// run one emergency [`vox_orchestrator::ContextCompactor`] pass, archive dropped/masked turns
/// to CAS, update `messages`, and retry **exactly once**.
#[allow(clippy::too_many_arguments)]
async fn run_with_overflow_retry(
    state: &ServerState,
    activity_options: &ActivityOptions,
    messages: &mut Vec<LlmChatMessage>,
    config: &LlmConfig,
    session_id: Option<&str>,
    stream_tokens: bool,
    compaction_cfg: &vox_orchestrator::CompactionConfig,
    telemetry: &mut std::collections::HashMap<String, serde_json::Value>,
) -> Result<(LlmResponse, bool), String> {
    match invoke_llm_once(
        state,
        activity_options,
        messages,
        config,
        session_id,
        stream_tokens,
    )
    .await
    {
        Ok(resp) => Ok((resp, false)),
        Err(err) if vox_orchestrator::compaction::is_context_overflow_error(&err) => {
            let turns: Vec<vox_orchestrator::Turn> = messages
                .iter()
                .map(|m| vox_orchestrator::Turn {
                    role: m.role.clone(),
                    content: m.content.clone(),
                    token_estimate: vox_orchestrator::ContextCompactor::estimate_tokens_for_model(
                        &m.content,
                        Some(&config.model),
                    ),
                })
                .collect();
            let outcome = vox_orchestrator::ContextCompactor::new(compaction_cfg.clone())
                .compact_messages(&turns, 1, None, true)
                .map_err(|ce| format!("{err} (emergency compaction failed: {ce})"))?;
            if !outcome.archived_blobs.is_empty()
                && let Some(sid) = session_id.filter(|s| !s.is_empty())
            {
                super::conversation::archive_context_blobs(state, sid, &outcome.archived_blobs)
                    .await;
            }
            let mut rebuilt = Vec::with_capacity(outcome.result.retained_turns.len());
            let mut cursor = 0usize;
            for turn in outcome.result.retained_turns {
                if let Some(offset) = messages[cursor..].iter().position(|m| {
                    m.role == turn.role
                        && (m.content == turn.content
                            || (turn.role == "tool"
                                && turn.content.contains(
                                    &vox_orchestrator::compute_context_blake3(&m.content).1,
                                )))
                }) {
                    let mut msg = messages[cursor + offset].clone();
                    msg.content = turn.content;
                    rebuilt.push(msg);
                    cursor += offset + 1;
                } else {
                    rebuilt.push(LlmChatMessage {
                        role: turn.role,
                        content: turn.content,
                        ..Default::default()
                    });
                }
            }
            *messages = rebuilt;
            telemetry.insert(
                "emergency_compaction_retried".to_string(),
                serde_json::json!(true),
            );
            let retry_resp = invoke_llm_once(
                state,
                activity_options,
                messages,
                config,
                session_id,
                stream_tokens,
            )
            .await?;
            Ok((retry_resp, true))
        }
        Err(err) => Err(err),
    }
}

/// Compute deterministic Flesch-Kincaid response quality metrics (`0.0..=100.0`) and gate
/// whether a `(chosen_response, rejected_response)` pair qualifies for Auto-DPO preference
/// harvesting (`T3-ROUTER-DPO-FLY-03`).
#[must_use]
pub fn evaluate_turn_quality_and_gate_dpo(
    prompt: &str,
    chosen_response: &str,
    rejected_response: Option<&str>,
) -> (
    vox_orchestrator::models::quality_analyzer::ResponseQualityMetrics,
    bool,
) {
    let chosen_metrics = vox_orchestrator::models::quality_analyzer::analyze_response_quality(
        prompt,
        chosen_response,
    );
    let should_harvest_dpo = if let Some(rejected) = rejected_response {
        let rejected_metrics =
            vox_orchestrator::models::quality_analyzer::analyze_response_quality(prompt, rejected);
        chosen_metrics.quality_score >= 60.0
            && (chosen_metrics.quality_score - rejected_metrics.quality_score) >= 5.0
    } else {
        chosen_metrics.quality_score >= 70.0
    };
    (chosen_metrics, should_harvest_dpo)
}

#[cfg(test)]
mod tests;

#[cfg(test)]
mod overflow_retry_tests {
    use super::*;
    use std::path::PathBuf;
    use std::sync::Arc;
    use tokio::sync::Mutex;
    use vox_orchestrator::{
        AffinityGroupRegistry, CompactionConfig, CompactionStrategy, Orchestrator,
        OrchestratorConfig, SessionConfig, SessionManager,
    };
    use vox_repository::{RepoCapabilities, RepositoryContext};
    use vox_skills::new_registry_arc;
    use wiremock::matchers::method;
    use wiremock::{Mock, MockServer, ResponseTemplate};

    fn test_state() -> ServerState {
        let cfg = OrchestratorConfig::for_testing();
        let orch_cfg = cfg.clone();
        let groups = AffinityGroupRegistry::new(vec![]);
        let session_cfg = SessionConfig {
            persist: false,
            sessions_dir: std::env::temp_dir().join("vox-mcp-overflow-retry-tests"),
            ..SessionConfig::default()
        };
        let session_manager = SessionManager::new(session_cfg).expect("session manager");
        let repository = RepositoryContext {
            root: PathBuf::from("."),
            git_root: None,
            repository_id: "overflow-retry-test".into(),
            origin_url: None,
            capabilities: RepoCapabilities {
                vox_project: false,
                cargo_workspace: false,
                cargo_package: false,
                node_workspace: false,
                python_project: false,
                go_module: false,
                git: false,
            },
            has_vox_agents_dir: false,
            vox_toml: None,
        };
        ServerState::hermetic_stub(
            cfg,
            repository,
            Arc::new(Orchestrator::with_groups(orch_cfg, groups)),
            Arc::new(Mutex::new(session_manager)),
            new_registry_arc(),
        )
    }

    fn test_config(base_url: String) -> LlmConfig {
        LlmConfig {
            provider: "openrouter".into(),
            model: "test-model".into(),
            cost_per_1k: None,
            base_url: Some(base_url),
            api_key: Some("test-key".into()),
            temperature: None,
            top_p: None,
            max_tokens: None,
            reasoning_max_tokens: None,
            response_format: None,
            tools: None,
            tool_choice: None,
            timeout_ms: None,
            telemetry_session_id: None,
            telemetry_user_id: None,
            telemetry_task_category: None,
            telemetry_strength_tag: None,
            telemetry_trace_id: None,
            telemetry_attempt_number: None,
            telemetry_skip_interaction: true,
            seed: None,
        }
    }

    fn sample_messages() -> Vec<LlmChatMessage> {
        let mut msgs = vec![LlmChatMessage {
            role: "system".into(),
            content: "Static system prefix.".into(),
            ..Default::default()
        }];
        for i in 0..8 {
            msgs.push(LlmChatMessage {
                role: "user".into(),
                content: format!("User turn {i}: {}", "payload ".repeat(25)),
                ..Default::default()
            });
            msgs.push(LlmChatMessage {
                role: "assistant".into(),
                content: format!("Assistant turn {i}: {}", "reply ".repeat(25)),
                ..Default::default()
            });
        }
        msgs
    }

    #[tokio::test]
    async fn overflow_error_triggers_single_emergency_compaction_cas_archival_and_retry() {
        let server = MockServer::start().await;
        Mock::given(method("POST"))
            .respond_with(ResponseTemplate::new(400).set_body_json(serde_json::json!({
                "error": { "message": "This model's maximum context length is 8192 tokens" }
            })))
            .up_to_n_times(1)
            .mount(&server)
            .await;
        Mock::given(method("POST"))
            .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
                "id": "chatcmpl-recovered",
                "model": "test-model",
                "choices": [{
                    "index": 0,
                    "message": { "role": "assistant", "content": "recovered after emergency compaction" },
                    "finish_reason": "stop",
                }],
                "usage": { "prompt_tokens": 20, "completion_tokens": 6 },
            })))
            .expect(1)
            .mount(&server)
            .await;

        let state = test_state();
        let config = test_config(format!("{}/chat/completions", server.uri()));
        let cfg =
            CompactionConfig::for_model_window(8_000, 1_000, 0.80, CompactionStrategy::Balanced);
        let mut messages = sample_messages();
        let original_len = messages.len();
        let dropped_sample = messages[1].content.clone();
        let mut telemetry = std::collections::HashMap::new();

        let (resp, did_compact) = run_with_overflow_retry(
            &state,
            &ActivityOptions::new(),
            &mut messages,
            &config,
            Some("sess-overflow-ok"),
            false,
            &cfg,
            &mut telemetry,
        )
        .await
        .expect("single retry should succeed after emergency compaction");

        assert!(did_compact);
        assert_eq!(resp.content, "recovered after emergency compaction");
        assert_eq!(
            telemetry.get("emergency_compaction_retried"),
            Some(&serde_json::json!(true))
        );
        assert!(messages.len() < original_len);
        assert_eq!(messages[0].content, "Static system prefix.");

        let (full, short) = vox_orchestrator::compute_context_blake3(&dropped_sample);
        let ctx_handle = state.orchestrator.context_handle();
        {
            let guard = ctx_handle.read().expect("read lock");
            assert_eq!(
                guard.get(&format!("context_cas:{full}")).as_deref(),
                Some(dropped_sample.as_str())
            );
            assert_eq!(
                guard.get(&format!("context_cas:{short}")).as_deref(),
                Some(dropped_sample.as_str())
            );
        }
        assert_eq!(server.received_requests().await.unwrap().len(), 2);
    }

    #[tokio::test]
    async fn double_overflow_fails_cleanly_after_exactly_one_retry() {
        let server = MockServer::start().await;
        Mock::given(method("POST"))
            .respond_with(ResponseTemplate::new(400).set_body_json(serde_json::json!({
                "error": { "message": "context_length_exceeded" }
            })))
            .expect(2)
            .mount(&server)
            .await;

        let state = test_state();
        let config = test_config(format!("{}/chat/completions", server.uri()));
        let cfg =
            CompactionConfig::for_model_window(8_000, 1_000, 0.80, CompactionStrategy::Balanced);
        let mut messages = sample_messages();
        let mut telemetry = std::collections::HashMap::new();

        let err = run_with_overflow_retry(
            &state,
            &ActivityOptions::new(),
            &mut messages,
            &config,
            Some("sess-overflow-fail"),
            false,
            &cfg,
            &mut telemetry,
        )
        .await
        .expect_err("second overflow must fail cleanly without looping");

        assert!(vox_orchestrator::compaction::is_context_overflow_error(
            &err
        ));
        assert_eq!(
            telemetry.get("emergency_compaction_retried"),
            Some(&serde_json::json!(true))
        );
        assert_eq!(server.received_requests().await.unwrap().len(), 2);
    }

    #[tokio::test]
    async fn non_overflow_error_does_not_trigger_emergency_compaction_retry() {
        let server = MockServer::start().await;
        Mock::given(method("POST"))
            .respond_with(ResponseTemplate::new(400).set_body_json(serde_json::json!({
                "error": { "message": "invalid api key" }
            })))
            .expect(1)
            .mount(&server)
            .await;

        let state = test_state();
        let config = test_config(format!("{}/chat/completions", server.uri()));
        let cfg =
            CompactionConfig::for_model_window(8_000, 1_000, 0.80, CompactionStrategy::Balanced);
        let mut messages = sample_messages();
        let mut telemetry = std::collections::HashMap::new();

        let err = run_with_overflow_retry(
            &state,
            &ActivityOptions::new(),
            &mut messages,
            &config,
            Some("sess-non-overflow"),
            false,
            &cfg,
            &mut telemetry,
        )
        .await
        .expect_err("non-overflow error should surface immediately");

        assert!(!vox_orchestrator::compaction::is_context_overflow_error(
            &err
        ));
        assert!(!telemetry.contains_key("emergency_compaction_retried"));
        assert_eq!(server.received_requests().await.unwrap().len(), 1);
    }
}
