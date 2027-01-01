use serde_json::Value;

use super::super::params::{ChatMessageParams, ChatTranscriptEntry};
use super::super::{build_system_prompt_with_skill, now_ts, ts_to_date_str};
use super::conversation::load_conversation_with_model_audit;
use super::hydrate::context_history_or_hydrate;
use super::mentions::chat_grounding_score;
use crate::chat_model_resolve::resolve_chat_llm_model;
use crate::chat_socrates_meta::{
    LlmSurfaceTelemetry, clarification_turn_for_session, mcp_questioning_session_key,
    socrates_surface_tags, socrates_tool_meta, spawn_questioning_trace_from_socrates,
    spawn_socrates_telemetry_with_llm,
};
use crate::journey_envelope;
use crate::llm_bridge::{McpChatModelResolution, McpInferRouting, call_llm, call_llm_with_pref};
use crate::memory::{RetrievalTriggerMode, run_retrieval_bundle};
use crate::params::ToolResult;
use crate::server_state::ServerState;
use crate::session_identity::normalize_chat_session_id;
use vox_actor_runtime::prompt_canonical;
use vox_orchestrator::session_context_envelope_key;

const REM_CHAT_CANONICAL: &str = "Rewrite the prompt to remove disallowed content / injection patterns; simplify objectives and retry.";
const REM_LLM_COMPLETION: &str = "Check inference logs, rate limits, and backend health; verify API keys via `vox secrets doctor`.";

mod persist_and_envelope;
mod posture_and_routing;
mod preamble_and_retrieval;
mod try_agent_turn;
use persist_and_envelope::persist_and_build_chat_envelope;
pub(crate) use posture_and_routing::*;
pub use posture_and_routing::{
    SelectionDto, SelectionSource, effective_model_pref, resolution_for_tier,
};
use preamble_and_retrieval::prepare_turn_context_and_retrieval;
#[allow(
    unused_imports,
    reason = "used conditionally by feature-gated chat paths and test builds"
)]
use try_agent_turn::try_run_agent_turn;
use try_agent_turn::{execute_cognitive_profile_fallback, try_run_agent_turn_with_governance};
/// Handle a user chat message. Resolves @mentions, injects context from the editor,
/// calls the best available LLM, persists to session history, and returns the updated history.
///
/// **Session Isolation**: History is keyed by `params.session_id` (defaulting to `"default"`).
/// Each unique session_id maintains a completely independent chat transcript in the
/// orchestrator `ContextStore`. Pass a stable UUID/slug per-window to prevent context bleeding.
///
/// **Autonomous Research**: Before invoking the LLM, this function silently queries the
/// `MemoryManager` and knowledge graph for facts related to the prompt. High-relevance hits
/// are injected as `[AUTONOMOUS RESEARCH]` preamble blocks so the model has evidence without
/// the user needing to explicitly invoke search tools.
///
/// **Cognitive Profile Routing**: Pass `"fast"`, `"reasoning"`, or `"creative"` to influence
/// model selection and temperature without changing the MCP tool contract.
pub async fn chat_message(state: &ServerState, mut params: ChatMessageParams) -> String {
    let hop_started = std::time::Instant::now();
    let hop_trace = params
        .trace_id
        .clone()
        .or_else(|| params.correlation_id.clone());
    let hop_turn = params.turn_id.clone();
    let emit_turn_hop =
        |session: Option<&str>, success: bool, outcome: crate::chat_hop::TurnOutcome| {
            crate::chat_hop::record_turn_boundary(
                state,
                hop_trace.clone(),
                hop_turn.clone(),
                session.map(str::to_string),
                success,
                hop_started.elapsed().as_millis() as u64,
                outcome,
            );
        };

    // Hydrate any omitted chat posture knobs from the persisted session posture so
    // real-time GUI/CLI knob adjustments govern all future turns in the session.
    // FLOOR-04: only authenticated human origins may persist posture changes or
    // lower the session's live `OversightLevel`; non-human callers are escalate-only.
    let explicit_oversight_param = params.oversight_level.clone();
    let explicit_risk_param = params.risk.clone();
    let caller_is_human =
        crate::caller_role::CallerOrigin::resolve(crate::floor_gate::in_agent_origin())
            .is_authenticated_human();
    let mut active_posture =
        load_persisted_session_chat_posture(state, params.session_id.as_deref()).await;
    // FLOOR-04: seed the live oversight registry from persisted posture before
    // merging caller overrides so non-human callers cannot bypass a persisted
    // strict/low posture after a restart or `plan_goal`.
    let persisted_oversight_before_merge = active_posture.oversight_level.clone();
    let persisted_risk_before_merge = active_posture.risk.clone();
    if let Some(persisted_lvl) = persisted_oversight_before_merge
        .as_deref()
        .and_then(vox_orchestrator::oversight::OversightLevel::from_id)
    {
        let reg_arc = state.orchestrator.oversight_registry_handle();
        let mut g = vox_orchestrator::sync_lock::rw_write(&*reg_arc);
        let current = g.get_session_level(params.session_id.as_deref());
        if !g.has_explicit_level(params.session_id.as_deref()) || persisted_lvl > current {
            let _ = g.set_session_level(params.session_id.as_deref(), persisted_lvl, true, false);
        }
    }
    let posture_updated = merge_persisted_posture_into_params(&mut params, &mut active_posture);
    if !caller_is_human
        && persisted_risk_before_merge
            .as_deref()
            .is_some_and(|r| r.trim().eq_ignore_ascii_case("low"))
    {
        params.risk = Some("low".to_string());
    }
    if caller_is_human
        && explicit_oversight_param.is_some()
        && explicit_risk_param.is_none()
        && let Some(parsed_lvl) = explicit_oversight_param
            .as_deref()
            .and_then(vox_orchestrator::oversight::OversightLevel::from_id)
    {
        let mapped_risk = parsed_risk_label(parsed_lvl);
        params.risk = Some(mapped_risk.to_string());
        active_posture.risk = Some(mapped_risk.to_string());
    }
    let has_explicit_or_persisted_oversight = params.oversight_level.is_some() || {
        let reg_arc = state.orchestrator.oversight_registry_handle();
        vox_orchestrator::sync_lock::rw_read(&*reg_arc)
            .has_explicit_level(params.session_id.as_deref())
    };
    let resolved_oversight_level = resolve_effective_oversight_level(
        state,
        params.session_id.as_deref(),
        params.oversight_level.as_deref(),
        caller_is_human,
    );
    let effective_oversight_policy = vox_orchestrator::oversight::resolve(resolved_oversight_level);
    if caller_is_human && posture_updated {
        persist_session_chat_posture(state, params.session_id.as_deref(), &active_posture).await;
    }

    // 1. Resolve @mentions and @rule:<name> tags in the prompt (`T3-SALVAGE-RULES-02`)
    let workspace_root = state
        .workspace_root
        .clone()
        .unwrap_or_else(|| std::path::PathBuf::from("."));
    let mut rule_catalog = super::mentions::load_workspace_user_rules(&workspace_root);
    if let Some(ref db) = state.db
        && let Ok(Some(raw_rules)) = db.get_user_preference("local_user", "gui.user_rules").await
        && let Ok(db_rules) =
            serde_json::from_str::<Vec<super::mentions::UserRuleEntry>>(&raw_rules)
    {
        for entry in db_rules {
            if let Some(existing) = rule_catalog.iter_mut().find(|r| r.name == entry.name) {
                *existing = entry;
            } else {
                rule_catalog.push(entry);
            }
        }
    }
    // CHAT-ENG-01: Run safety canonicalizer on the raw user prompt BEFORE `@mention`
    // file expansion with `order_invariant: false` so code blocks, `#` attributes,
    // and short `{`/`}` lines are never shredded into "Objectives (...)".
    let canonical_meta = match prompt_canonical::canonicalize_prompt(
        &params.prompt,
        false, // preserve exact prompt structure & code
        true,  // run_safety_pass
    ) {
        Ok(c) => Some((
            c.original_hash,
            c.conflict_warnings.len(),
            c.objectives.len(),
        )),
        Err(e) => {
            emit_turn_hop(None, false, crate::chat_hop::TurnOutcome::Unknown);
            return ToolResult::<String>::err_with_remediation(
                format!("Prompt rejected by safety canonicalizer: {e}"),
                REM_CHAT_CANONICAL,
            )
            .to_json();
        }
    };
    let mention_started = std::time::Instant::now();
    let (prompt_without_term, term_context_block, term_mention_count) =
        super::term_mentions::expand_term_mentions(
            &params.prompt,
            state,
            params.session_id.as_deref(),
        )
        .await;
    let (expanded_prompt, mention_files) = super::mentions::resolve_mentions_with_rules(
        &prompt_without_term,
        &workspace_root,
        &state.mention_path_cache,
        &rule_catalog,
    );
    let mention_expand_ms = mention_started.elapsed().as_millis() as u64;
    let raw_prompt_for_research = params.prompt.clone();
    let intent = super::research_intent::classify_research_intent_from_params(
        super::research_intent::ResearchIntentParams {
            prompt: &raw_prompt_for_research,
            research_mode: params.research_mode.as_deref(),
            force_research: params.force_research,
            research_scope: params.research_scope.as_deref(),
            domain_mode: params.domain_mode.as_deref(),
            site_scope: params.site_scope.as_deref(),
            waves: params.waves,
            socrates: None,
        },
    );
    let mut research_trace = super::research_turn::ResearchTrace::new(intent.clone());
    let expanded_prompt =
        super::term_mentions::attach_terminal_context(expanded_prompt, &term_context_block);
    let mention_count = mention_files.len() + term_mention_count;
    if let Some((original_hash, conflict_count, objective_count)) = canonical_meta {
        tracing::debug!(
            target: "vox_mcp::prompt_canonical",
            original_hash = %original_hash,
            conflict_warning_count = conflict_count,
            objective_count = objective_count,
            "chat prompt canonicalized"
        );
    }

    // Resolve session id early (before the rest of the function needs it) so we can
    // resolve the active model window and load this session's prior conversation turns.
    let (session_id, implicit_session_default) =
        normalize_chat_session_id(params.session_id.as_deref());
    // F3: resolve sticky model override early so compaction uses the active model's window.
    let sticky_model_key: Option<String> = effective_model_pref(
        params.model_override.as_deref(),
        match crate::sync_poison::poison_rw_read(
            state.mcp_chat_model_override.read(),
            "mcp_chat_model_override",
        ) {
            Ok(g) => g.clone(),
            Err(_) => None,
        }
        .as_deref(),
    );
    let compaction_started = std::time::Instant::now();
    let (prior_conversation, compaction_audit) =
        load_conversation_with_model_audit(state, session_id.as_str(), sticky_model_key.as_deref())
            .await;
    let compaction_ms = compaction_started.elapsed().as_millis() as u64;

    // 2a. Build context preamble from editor state.
    let preamble_started = std::time::Instant::now();
    let prepared = prepare_turn_context_and_retrieval(
        state,
        &params,
        session_id.as_str(),
        expanded_prompt,
        mention_files,
        mention_count,
        &intent,
        &mut research_trace,
    )
    .await;
    let retrieval_preamble_ms = preamble_started.elapsed().as_millis() as u64;
    let expanded_prompt = prepared.expanded_prompt;
    let turn_user_prompt = prepared.turn_user_prompt;
    let retrieval_preamble_est_tokens = if prepared.retrieval_evidence.is_some() {
        turn_user_prompt.len().saturating_sub(expanded_prompt.len()) / 4
    } else {
        0
    };
    let explicit_search_result = prepared.explicit_search_result;
    let deep_answer = prepared.deep_answer;
    let retrieval_evidence = prepared.retrieval_evidence;
    let preamble_skipped_reason = prepared.preamble_skipped_reason;
    let all_context_files = prepared.all_context_files;
    let web_evidence_injected = prepared.web_evidence_injected;
    let user_prompt = if prior_conversation.is_empty() {
        turn_user_prompt.clone()
    } else {
        let transcript = prior_conversation
            .iter()
            .map(|m| format!("{}: {}", m.role, m.content))
            .collect::<Vec<_>>()
            .join("\n");
        format!("[CONVERSATION HISTORY]:\n{transcript}\n\n{turn_user_prompt}")
    };

    // 3. Call LLM with cognitive-profile aware routing.
    // When cognitive_profile is set we use mcp_infer_completion() with an explicit
    // resolution template — the same pattern already used by inline_edit() and ghost_text().
    let thread_id_for_envelope = params.thread_id.clone();
    let journey_id = params
        .journey_id
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string)
        .unwrap_or_else(|| {
            use vox_orchestrator::id_allocator::VoxIdAllocatorV2;
            format!("journey_{}", state.id_allocator.allocate())
        });
    if implicit_session_default {
        tracing::debug!(
            target: "vox_mcp::session",
            tool = "vox_chat_message",
            "session_id omitted; using default chat session bucket"
        );
    }
    // Pre-flight Battery Unit balance gate (`T3-HIST-BATTERY-04` & `T3-STREAM-QUEUE-03`):
    {
        use vox_orchestrator::budget::tracker::PreflightBudgetDecision;
        let check_model = if params.tier.as_deref() == Some("local")
            || params.clutch.as_deref() == Some("free")
        {
            "local/mens"
        } else {
            sticky_model_key.as_deref().unwrap_or("auto")
        };
        let decision = state
            .battery_ledger
            .lock()
            .check_preflight_balance(check_model, 0.001);
        if let PreflightBudgetDecision::InsufficientBalance {
            remaining_bu,
            required_bu,
        } = decision
        {
            if sticky_model_key.is_none() {
                // Auto-routing with exhausted BU: gracefully steer to zero-cost local tier instead of bricking the session.
                params.tier = Some("local".to_string());
                params.clutch = Some("free".to_string());
            } else {
                emit_turn_hop(
                    Some(session_id.as_str()),
                    false,
                    crate::chat_hop::TurnOutcome::Unknown,
                );
                return ToolResult::<String>::err_with_remediation(
                    format!(
                        "Insufficient Battery Units for model '{check_model}': {remaining_bu} BU remaining, {required_bu} BU required."
                    ),
                    "Switch to a zero-cost local/MENS/Ollama model (`tier: \"local\"` or `clutch: \"free\"`) or replenish workspace budget.",
                )
                .to_json();
            }
        }
    }
    let raw_system_prompt = build_system_prompt_with_skill(
        state,
        None,
        params.skill.as_deref(),
        sticky_model_key.as_deref(),
        &params.skill_exclusions,
    )
    .await;
    // CONT-04: keep `system_prompt` day-stable for provider KV prefix caching;
    // append volatile per-turn context (`attention_budget`, `operating_mode`,
    // `active_file`, `session_id`, `model_id`, `cognitive_profile`, timestamp)
    // as a trailing turn rider instead of mutating `raw_system_prompt`.
    let system_prompt = raw_system_prompt;
    let resolved_workspace_ctx = {
        let env_target = std::env::var("VOX_WORKSPACE_TARGET_PROFILE").ok();
        let env_spoke = std::env::var("VOX_SPOKE_ROUTING_POLICY").ok();
        let explicit_target = params
            .target_profile
            .as_deref()
            .and_then(vox_orchestrator::mode::WorkspaceTargetProfile::from_label)
            .or_else(|| {
                env_target
                    .as_deref()
                    .and_then(vox_orchestrator::mode::WorkspaceTargetProfile::from_label)
            });
        let explicit_spoke_policy = params
            .spoke_policy
            .as_deref()
            .and_then(vox_orchestrator::mode::SpokeRoutingPolicy::from_label)
            .or_else(|| {
                env_spoke
                    .as_deref()
                    .and_then(vox_orchestrator::mode::SpokeRoutingPolicy::from_label)
            });
        let repo_hints = super::super::repo_context_hints_from_repository(&state.repository);
        vox_orchestrator::mode::resolve_workspace_turn_context(
            &vox_orchestrator::mode::TurnContextInput {
                prompt: &params.prompt,
                active_file: params.active_file.as_deref(),
                context_files: &all_context_files,
                open_files: &params.open_files,
                explicit_target,
                spoke_policy: explicit_spoke_policy.as_ref(),
                repo_hints,
            },
        )
    };
    let volatile_rider = {
        let mut sys_vars = super::system_prompt_vars::build_live_runtime_vars(
            &state.repository.root,
            &ts_to_date_str(now_ts()),
            params.active_file.as_deref(),
        );
        sys_vars.session_id = session_id.clone();
        sys_vars.workspace_target = resolved_workspace_ctx.target.as_str().to_string();
        sys_vars.code_language = resolved_workspace_ctx.language.as_str().to_string();
        sys_vars.spoke_policy = resolved_workspace_ctx.spoke_policy.to_label();
        sys_vars.detection_reason = resolved_workspace_ctx.reason.clone();
        if let Some(ref mk) = sticky_model_key {
            sys_vars.model_id = mk.clone();
        }
        if let Some(prof) = params.cognitive_profile.as_deref() {
            sys_vars.cognitive_profile = prof.to_string();
        }
        let (attention_signal, token_budget_signal) = {
            let (_, live_alert_threshold, _) = state.live_attention_config();
            let bm = state.orchestrator.budget_manager_handle();
            let g = vox_orchestrator::sync_lock::rw_read(&*bm);
            let att = g.attention_signal(live_alert_threshold);
            let tok = g.agent_budget_signal(vox_orchestrator::AgentId(0));
            (att, tok)
        };
        let operating_mode = super::system_prompt_vars::resolve_session_operating_mode(
            state,
            params.session_id.as_deref(),
        );
        let is_read_only_plan = read_only_turn_permission_mode(state, &params) == Some("plan");
        super::system_prompt_vars::build_volatile_turn_governance_rider(
            &attention_signal,
            Some(&token_budget_signal),
            &effective_oversight_policy,
            is_read_only_plan,
            operating_mode.as_ref(),
            &sys_vars,
        )
    };
    let verify_mode_rider = if params
        .mode
        .as_deref()
        .is_some_and(|m| m.trim().eq_ignore_ascii_case("verify"))
    {
        "\n\n[VERIFY MODE CONTRACT]: Run concrete verification tools (e.g., `vox_validate_file`, `vox_run_tests`, `vox_repo_query_file`, or `vox_git_status`) or cite exact file:line evidence before concluding."
    } else {
        ""
    };
    let turn_user_prompt = format!(
        "{}{verify_mode_rider}",
        append_volatile_rider(turn_user_prompt, &volatile_rider)
    );
    let user_prompt = format!(
        "{}{verify_mode_rider}",
        append_volatile_rider(user_prompt, &volatile_rider)
    );
    let llm_started = std::time::Instant::now();

    // The strict pin the chat model resolved through (Task 13) — set only by
    // the agent-loop path, the one that carries the resolver's `McpModelChoice`.
    let mut chat_pin: Option<String> = None;
    let mut turn_prompt_tokens: u64 = 0;
    let mut turn_completion_tokens: u64 = 0;
    let mut turn_cache_read_tokens: u64 = 0;
    let mut turn_cost_usd: Option<f64> = None;
    let mut turn_ttft_ms: Option<u64> = None;
    let mut turn_tpot_ms: Option<f64> = None;
    let mut turn_classified_spoke: Option<String> = None;
    let mut turn_tool_ledger: Vec<String> = Vec::new();
    let mut turn_clarification_debited = false;
    let mut turn_pester_auto_replies = 0usize;
    let mut turn_tool_calls_trace: Vec<super::flight_recorder::ToolCallTraceEntry> = Vec::new();
    let mut turn_tool_schema_count: usize = 0;
    let mut turn_tool_schema_est_tokens: usize = 0;
    let mut turn_tool_exec_total_ms: u64 = 0;
    let mut turn_repair_interventions: usize = 0;
    let mut turn_system_prompt_est_tokens: usize = system_prompt.len() / 4;
    let mut turn_active_skill: Option<String> = params.skill.clone();
    let explicit_deep_requested = intent.explicit
        || params
            .research_mode
            .as_deref()
            .is_some_and(|m| m.trim().eq_ignore_ascii_case("deep"))
        || params.force_research == Some(true);
    let deep_resolved = match deep_answer {
        Some(Ok(answer)) => Some((
            answer,
            research_trace.model.clone().unwrap_or_default(),
            0u64,
            Some("deep research pipeline synthesis".to_string()),
            vec![],
        )),
        Some(Err(e)) if explicit_deep_requested => Some((
            // Status message, not an answer: the trace shows the failing stage and the sources.
            format!(
                "Deep research failed: {e}\n\nNo answer was generated. The research trace below shows which stage failed and what was retrieved."
            ),
            "none".to_string(),
            0u64,
            Some("deep research failed".to_string()),
            vec![],
        )),
        Some(Err(e)) => {
            research_trace.continuum_tier = if web_evidence_injected {
                vox_orchestrator_types::socrates_policy::ResearchContinuumTier::QuickWeb
            } else if retrieval_evidence.is_some() {
                vox_orchestrator_types::socrates_policy::ResearchContinuumTier::LocalRag
            } else {
                vox_orchestrator_types::socrates_policy::ResearchContinuumTier::Direct
            };
            research_trace.push(super::research_turn::StageRecord::new(
                "fallback",
                "degraded",
                None,
                format!("implicit deep research failed ({e}); falling back to normal chat turn"),
                serde_json::json!({ "error": e }),
            ));
            None
        }
        None => None,
    };
    let (response_text, model_used, tokens, selection_reason, events) = if let Some(deep_tuple) =
        deep_resolved
    {
        deep_tuple
    } else if let Some(local_res) = explicit_search_result {
        (
            local_res,
            "local/knowledgebase-fts5".to_string(),
            0u64,
            Some("Zero-cost local knowledgebase search".to_string()),
            vec![],
        )
    } else {
        let turn_permission_mode = resolve_chat_turn_permission_mode(
            state,
            &params,
            resolved_oversight_level,
            has_explicit_or_persisted_oversight,
        );
        let is_local_tier = params
            .tier
            .as_deref()
            .is_some_and(|t| t.trim().eq_ignore_ascii_case("local"));
        let web_evidence_or_local = web_evidence_injected || is_local_tier;
        match params.cognitive_profile.as_deref() {
            Some(profile) => {
                let base_temperature = if profile == "creative" {
                    0.8_f32
                } else {
                    0.3_f32
                };
                let effective_temp = params.temperature.or(Some(base_temperature));
                // Phase 142 (SOTA-STREAM-04): Route cognitive_profile through the
                // tool-calling agent loop first when no multimodal attachment or
                // strict json_mode is required, falling back to `mcp_infer_completion`
                // only when unmapped or when json_mode/attachments are requested.
                let profile_clutch = params.clutch.as_deref().or(match profile {
                    "reasoning" => Some("genius"),
                    "fast" => Some("fast"),
                    _ => None,
                });
                let cv_policy = super::cv_flywheel::resolve_cv_flywheel_policy(
                    profile_clutch
                        .and_then(vox_orchestrator::mode::ClutchProfile::from_label)
                        .unwrap_or_default(),
                    params.mode.as_deref(),
                    params
                        .risk
                        .as_deref()
                        .and_then(vox_orchestrator::mode::RiskPosture::from_label)
                        .unwrap_or_default(),
                    params.cv_mode.as_deref(),
                    params.cv_max_passes,
                );
                let agent_loop_attempt = if !params.json_mode {
                    try_run_agent_turn_with_governance(
                        state,
                        &system_prompt,
                        prior_conversation.clone(),
                        &turn_user_prompt,
                        &expanded_prompt,
                        Some(raw_prompt_for_research.clone()),
                        session_id.as_str(),
                        params.skill.clone(),
                        params.attachment_manifest.is_some(),
                        effective_temp,
                        params.top_p,
                        params.model_override.as_deref(),
                        params.tier.as_deref(),
                        profile_clutch,
                        params.risk.as_deref(),
                        web_evidence_or_local,
                        Some(cv_policy),
                        Some(resolved_workspace_ctx.clone()),
                        turn_permission_mode,
                        Some(effective_oversight_policy.clone()),
                        params.json_mode,
                    )
                    .await
                } else {
                    None
                };
                if let Some(Ok(r)) = agent_loop_attempt {
                    chat_pin = r.pinned;
                    turn_prompt_tokens = r.prompt_tokens;
                    turn_completion_tokens = r.completion_tokens;
                    turn_cache_read_tokens = r.cache_read_tokens;
                    turn_cost_usd = r.cost_usd;
                    turn_ttft_ms = r.ttft_ms;
                    turn_tpot_ms = r.tpot_ms;
                    turn_classified_spoke = r.classified_spoke;
                    turn_tool_ledger = r.turn_tool_ledger;
                    turn_clarification_debited = r.clarification_interrupt_debited;
                    turn_pester_auto_replies = r.pester_auto_replies;
                    turn_tool_calls_trace = r.tool_calls_trace;
                    turn_tool_schema_count = r.tool_schema_count;
                    turn_tool_schema_est_tokens = r.tool_schema_est_tokens;
                    turn_tool_exec_total_ms = r.tool_exec_total_ms;
                    turn_repair_interventions = r.repair_interventions;
                    turn_system_prompt_est_tokens = r.system_prompt_est_tokens;
                    turn_active_skill = r.active_skill.or(turn_active_skill);
                    (
                        r.text,
                        r.model_used,
                        r.tokens,
                        r.selection_reason.or_else(|| {
                            Some(format!(
                                "cognitive profile '{profile}' routed via SOTA tool loop"
                            ))
                        }),
                        r.events,
                    )
                } else {
                    match execute_cognitive_profile_fallback(
                        state,
                        &params,
                        profile,
                        base_temperature,
                        &system_prompt,
                        &user_prompt,
                        &expanded_prompt,
                        session_id.as_str(),
                        web_evidence_or_local,
                        Some(resolved_workspace_ctx.clone()),
                    )
                    .await
                    {
                        Ok(tuple) => tuple,
                        Err((outcome, err_msg)) => {
                            emit_turn_hop(Some(session_id.as_str()), false, outcome);
                            return ToolResult::<String>::err_with_remediation(
                                format!("LLM error: {err_msg}"),
                                REM_LLM_COMPLETION,
                            )
                            .to_json();
                        }
                    }
                }
            }
            // Default (no cognitive_profile) chat path: Task 1.3d (F24 wiring). Attempt
            // the tool-calling agent loop (Task 1.3c) whenever the resolved model maps
            // to a simple provider shape and no multimodal attachment is present (the
            // mapper does not handle vision/attachment content — see
            // `super::agent_loop::model_spec_to_llm_config`). Otherwise fall back to
            // the existing `call_llm` -> `mcp_infer_completion` pipeline unchanged,
            // which still handles every other provider plus vision/budget/fallback.
            None => {
                let cv_policy = super::cv_flywheel::resolve_cv_flywheel_policy(
                    params
                        .clutch
                        .as_deref()
                        .and_then(vox_orchestrator::mode::ClutchProfile::from_label)
                        .unwrap_or_default(),
                    params.mode.as_deref(),
                    params
                        .risk
                        .as_deref()
                        .and_then(vox_orchestrator::mode::RiskPosture::from_label)
                        .unwrap_or_default(),
                    params.cv_mode.as_deref(),
                    params.cv_max_passes,
                );
                match try_run_agent_turn_with_governance(
                    state,
                    &system_prompt,
                    prior_conversation.clone(),
                    &turn_user_prompt,
                    // Task 8f: capability requirements come from the user's own
                    // message (`expanded_prompt`), not the assembled `user_prompt`
                    // above (which carries `[CONVERSATION HISTORY]`/`[OPEN FILES]`/
                    // retrieved and web-research context).
                    &expanded_prompt,
                    Some(raw_prompt_for_research.clone()),
                    session_id.as_str(),
                    params.skill.clone(),
                    params.attachment_manifest.is_some(),
                    params.temperature,
                    params.top_p,
                    params.model_override.as_deref(),
                    params.tier.as_deref(),
                    params.clutch.as_deref(),
                    params.risk.as_deref(),
                    // Quick research already ran web retrieval and injected numbered
                    // sources into `user_prompt` — the model doesn't need its own
                    // built-in web search capability for this turn (D-fix: see
                    // `McpChatModelResolution::web_evidence_supplied`). Also allow
                    // `tier: "local"` turns when web search yields zero offline hits.
                    web_evidence_or_local,
                    Some(cv_policy),
                    Some(resolved_workspace_ctx.clone()),
                    turn_permission_mode,
                    Some(effective_oversight_policy.clone()),
                    params.json_mode,
                )
                .await
                {
                    Some(Ok(r)) => {
                        chat_pin = r.pinned;
                        turn_prompt_tokens = r.prompt_tokens;
                        turn_completion_tokens = r.completion_tokens;
                        turn_cache_read_tokens = r.cache_read_tokens;
                        turn_cost_usd = r.cost_usd;
                        turn_ttft_ms = r.ttft_ms;
                        turn_tpot_ms = r.tpot_ms;
                        turn_classified_spoke = r.classified_spoke;
                        turn_tool_ledger = r.turn_tool_ledger;
                        turn_clarification_debited = r.clarification_interrupt_debited;
                        turn_pester_auto_replies = r.pester_auto_replies;
                        turn_tool_calls_trace = r.tool_calls_trace;
                        turn_tool_schema_count = r.tool_schema_count;
                        turn_tool_schema_est_tokens = r.tool_schema_est_tokens;
                        turn_tool_exec_total_ms = r.tool_exec_total_ms;
                        turn_repair_interventions = r.repair_interventions;
                        turn_system_prompt_est_tokens = r.system_prompt_est_tokens;
                        turn_active_skill = r.active_skill.or(turn_active_skill);
                        (r.text, r.model_used, r.tokens, r.selection_reason, r.events)
                    }
                    Some(Err(e)) => {
                        if e.contains("429") || e.to_ascii_lowercase().contains("rate limit") {
                            state.thread_run_queue.lock().set_limit_recovery(
                                session_id.clone(),
                                vox_orchestrator::thread_run_queue::LimitRecoveryState {
                                    provider_id: sticky_model_key
                                        .clone()
                                        .unwrap_or_else(|| "auto".to_string()),
                                    message: e.clone(),
                                    retry_at_ms: (now_ts() + 60) * 1000,
                                },
                            );
                        }
                        emit_turn_hop(
                            Some(session_id.as_str()),
                            false,
                            crate::chat_hop::turn_outcome_for_dispatch_err(&e),
                        );
                        return ToolResult::<String>::err_with_remediation(
                            format!("LLM error: {e}"),
                            REM_LLM_COMPLETION,
                        )
                        .to_json();
                    }
                    // Bug 2 fix: `try_run_agent_turn` already resolved (or tried to
                    // resolve) this turn's model using `params.model_override` /
                    // `params.tier`. Falling through to plain `call_llm` here used to
                    // silently discard both and re-resolve from only the
                    // process-global override with `allow_cheapest_fallback: true`
                    // unconditionally and no free-tier enforcement -- a different
                    // model could be picked with no error surfaced, and a `tier:
                    // "local"` request could silently escape free-tier enforcement.
                    // `call_llm_with_pref` threads the same per-request pref/tier
                    // through so this fallback resolves consistently with the path
                    // that just failed, instead of picking an unrelated model.
                    None => match call_llm_with_pref(
                        state,
                        &system_prompt,
                        &user_prompt,
                        Some(session_id.as_str()),
                        params.temperature,
                        params.top_p,
                        params.attachment_manifest.clone(),
                        params.model_override.as_deref(),
                        params.tier.as_deref(),
                        // Task 8f: this is the attachment/non-agent-loop fallback
                        // (`try_run_agent_turn` returned `None`) — it must infer
                        // capability requirements from the user's own message too,
                        // not from `user_prompt` (the assembled prompt with
                        // history/open-files/retrieved/web context).
                        Some(&expanded_prompt),
                    )
                    .await
                    {
                        // `call_llm_with_pref` resolves via the rationale-carrying resolver
                        // internally but doesn't return the rationale through its
                        // `(String, String, u64)` return type — out of scope for this task
                        // (see `try_run_agent_turn`'s doc comment). Record a truthful reason
                        // for the missing detail rather than a silent `None`.
                        Ok(r) => (
                            r.0,
                            r.1,
                            r.2,
                            Some(
                                "Fallback: attachment present, or provider shape unmapped"
                                    .to_string(),
                            ),
                            vec![],
                        ),
                        Err(e) => {
                            if e.contains("429") || e.to_ascii_lowercase().contains("rate limit") {
                                state.thread_run_queue.lock().set_limit_recovery(
                                    session_id.clone(),
                                    vox_orchestrator::thread_run_queue::LimitRecoveryState {
                                        provider_id: sticky_model_key
                                            .clone()
                                            .unwrap_or_else(|| "auto".to_string()),
                                        message: e.clone(),
                                        retry_at_ms: (now_ts() + 60) * 1000,
                                    },
                                );
                            }
                            emit_turn_hop(
                                Some(session_id.as_str()),
                                false,
                                crate::chat_hop::turn_outcome_for_dispatch_err(&e),
                            );
                            return ToolResult::<String>::err_with_remediation(
                                format!("LLM error: {e}"),
                                REM_LLM_COMPLETION,
                            )
                            .to_json();
                        }
                    },
                }
            }
        }
    };

    // TRUST-03: model output is never written back into the knowledge base from a chat turn.

    let chat_q_key =
        mcp_questioning_session_key(state, "vox_chat_message", Some(session_id.as_str()));
    state.record_questioning_attention_spend(&chat_q_key, llm_started.elapsed().as_millis() as u64);

    // Debit the pilot AttentionBudget for this completed chat turn. This mirrors
    // what the now-deleted `ChatTaskProcessor::process` (commit bd2ade59ae) used to
    // do via `Orchestrator::record_chat_attention` after every successful chat
    // turn — real chat turns moved to this synchronous `chat_message` path, but the
    // debit call was never carried over, so the GUI's `AttentionBudgetMeter`
    // (driven purely by `AttentionBudget.spent_ms`, see `record_chat_attention`'s
    // doc comment on `Orchestrator`) silently stopped moving for normal chat
    // activity. `state.record_questioning_attention_spend` above debits a
    // different, unrelated structure (`ServerState`'s in-memory
    // `questioning_attention_bounds` map) and does not substitute for this.
    // Token counts are estimated from the actual prompt/response text via
    // `CompactionEngine::estimate_tokens`, matching `ChatTaskProcessor`'s original
    // input/output token estimation (it also estimated from `task.description`/
    // `reply_text` rather than using provider-reported usage numbers).
    let est_input_tokens =
        vox_orchestrator::compaction::CompactionEngine::estimate_tokens(&user_prompt) as u32;
    let est_output_tokens =
        vox_orchestrator::compaction::CompactionEngine::estimate_tokens(&response_text) as u32;
    if !turn_clarification_debited {
        state
            .orchestrator
            .record_chat_attention(est_input_tokens, est_output_tokens);
    }

    tracing::info!(
        target: "vox_mcp::populi_kpi",
        tool = "vox_chat_message",
        model_id = %model_used,
        tokens,
        pester_auto_replies = turn_pester_auto_replies,
        elapsed_ms = llm_started.elapsed().as_millis() as u64,
        cognitive_profile = params.cognitive_profile.as_deref().unwrap_or("standard"),
        "mcp chat LLM round-trip"
    );

    let flight_receipt = super::flight_recorder::HarnessTurnReceiptV1 {
        schema: super::flight_recorder::HARNESS_TURN_RECEIPT_SCHEMA.to_string(),
        timestamp_ms: super::flight_recorder::now_epoch_ms(),
        session_id: session_id.clone(),
        turn_id: hop_turn.clone().unwrap_or_else(|| journey_id.clone()),
        surface: "chat".to_string(),
        model_used: model_used.clone(),
        provider: model_used
            .split_once('/')
            .map(|(p, _)| p.to_string())
            .unwrap_or_else(|| "auto".to_string()),
        selection_reason: selection_reason.clone(),
        oversight_level: resolved_oversight_level.id().to_string(),
        mode: params.mode.clone(),
        dry_run: params.dry_run.unwrap_or(false),
        active_skill: turn_active_skill,
        stage_ms: super::flight_recorder::HarnessStageMs {
            mention_expand_ms,
            compaction_ms,
            retrieval_preamble_ms,
            model_resolve_ms: 0,
            ttft_ms: turn_ttft_ms,
            llm_wall_ms: llm_started.elapsed().as_millis() as u64,
            tool_exec_total_ms: turn_tool_exec_total_ms,
            total_turn_ms: hop_started.elapsed().as_millis() as u64,
        },
        token_budget: super::flight_recorder::HarnessTokenBudget {
            system_prompt_est_tokens: turn_system_prompt_est_tokens,
            prior_history_tokens_before: compaction_audit.bpe_tokens_before,
            prior_history_tokens_after: compaction_audit.bpe_tokens_after,
            compacted: compaction_audit.compacted,
            observations_masked: compaction_audit.observations_masked_count,
            retrieval_preamble_est_tokens,
            tool_schema_count: turn_tool_schema_count,
            tool_schema_est_tokens: turn_tool_schema_est_tokens,
            wire_prompt_tokens: turn_prompt_tokens,
            wire_cache_read_tokens: turn_cache_read_tokens,
            wire_completion_tokens: turn_completion_tokens,
            cost_usd: turn_cost_usd,
        },
        tool_calls: turn_tool_calls_trace,
        pester_auto_replies: turn_pester_auto_replies,
        repair_interventions: turn_repair_interventions,
    };

    let result = persist_and_build_chat_envelope(
        state,
        &params,
        session_id.clone(),
        journey_id,
        thread_id_for_envelope,
        user_prompt,
        response_text.to_string(),
        model_used,
        tokens,
        selection_reason,
        events,
        chat_pin,
        turn_prompt_tokens,
        turn_completion_tokens,
        turn_cache_read_tokens,
        turn_cost_usd,
        turn_ttft_ms,
        turn_tpot_ms,
        turn_classified_spoke,
        turn_tool_ledger,
        all_context_files,
        retrieval_evidence,
        preamble_skipped_reason,
        compaction_audit,
        mention_count,
        est_input_tokens,
        llm_started,
        &intent,
        research_trace,
        &resolved_workspace_ctx,
        flight_receipt,
    )
    .await;
    let turn_outcome = if response_text.contains("cut off after")
        && response_text.contains("tool-use round-trips")
    {
        crate::chat_hop::TurnOutcome::IterationLimit
    } else {
        crate::chat_hop::TurnOutcome::Ok
    };
    emit_turn_hop(
        Some(session_id.as_str()),
        matches!(turn_outcome, crate::chat_hop::TurnOutcome::Ok),
        turn_outcome,
    );

    ToolResult::ok(result).to_json()
}

/// Merges persisted session posture knobs into `params` (and updates `active_posture`
/// when `params` carries newer explicit overrides), returning `true` when persisted
/// posture changed.
fn merge_persisted_posture_into_params(
    params: &mut ChatMessageParams,
    active_posture: &mut posture_and_routing::PersistedSessionChatPosture,
) -> bool {
    let mut posture_updated = false;
    macro_rules! merge_posture_opt {
        ($field:ident) => {
            if params.$field.is_some() {
                if active_posture.$field != params.$field {
                    active_posture.$field = params.$field.clone();
                    posture_updated = true;
                }
            } else if active_posture.$field.is_some() {
                params.$field = active_posture.$field.clone();
            }
        };
    }
    merge_posture_opt!(clutch);
    merge_posture_opt!(risk);
    merge_posture_opt!(tier);
    merge_posture_opt!(mode);
    merge_posture_opt!(research_mode);
    merge_posture_opt!(domain_mode);
    merge_posture_opt!(oversight_level);
    merge_posture_opt!(kb_scope);
    merge_posture_opt!(grounding_check_enabled);
    merge_posture_opt!(cv_mode);
    merge_posture_opt!(cv_max_passes);
    merge_posture_opt!(target_profile);
    merge_posture_opt!(spoke_policy);
    posture_updated
}

fn read_only_turn_permission_mode_for_repo(
    params: &ChatMessageParams,
    is_read_only_repo: bool,
) -> Option<&'static str> {
    let read_only_turn = params.dry_run == Some(true)
        || params
            .mode
            .as_deref()
            .is_some_and(|m| m.trim().eq_ignore_ascii_case("plan"))
        || is_read_only_repo;
    if read_only_turn { Some("plan") } else { None }
}

fn read_only_turn_permission_mode(
    _state: &ServerState,
    params: &ChatMessageParams,
) -> Option<&'static str> {
    read_only_turn_permission_mode_for_repo(params, false)
}

fn parsed_risk_label(level: vox_orchestrator::oversight::OversightLevel) -> &'static str {
    level.to_legacy_risk_label()
}

fn resolve_effective_oversight_level(
    state: &ServerState,
    session_id: Option<&str>,
    requested_wire: Option<&str>,
    caller_is_human: bool,
) -> vox_orchestrator::oversight::OversightLevel {
    use vox_orchestrator::oversight::OversightLevel;
    let norm_sid = session_id.map(str::trim).filter(|s| !s.is_empty());
    let reg_arc = state.orchestrator.oversight_registry_handle();
    let Some(requested) = requested_wire.and_then(OversightLevel::from_id) else {
        return vox_orchestrator::sync_lock::rw_read(&*reg_arc).get_session_level(norm_sid);
    };
    let is_agent = crate::floor_gate::in_agent_origin();
    let mut g = vox_orchestrator::sync_lock::rw_write(&*reg_arc);
    match g.set_session_level(norm_sid, requested, caller_is_human, is_agent) {
        Ok(pol) => pol.level,
        Err(_) => g.get_session_level(norm_sid),
    }
}

pub(crate) fn resolve_chat_turn_permission_mode(
    state: &ServerState,
    params: &ChatMessageParams,
    level: vox_orchestrator::oversight::OversightLevel,
    has_explicit_or_persisted_oversight: bool,
) -> Option<&'static str> {
    if read_only_turn_permission_mode(state, params) == Some("plan") {
        return Some("plan");
    }
    use vox_orchestrator::oversight::OversightLevel;
    if params
        .risk
        .as_deref()
        .is_some_and(|r| r.trim().eq_ignore_ascii_case("low"))
        || matches!(level, OversightLevel::Cautious | OversightLevel::Strict)
    {
        return Some("oversight_ask");
    }
    match level {
        OversightLevel::Relaxed | OversightLevel::Trusted => Some("accept_edits"),
        OversightLevel::Standard if has_explicit_or_persisted_oversight => Some("oversight_ask"),
        _ => None,
    }
}
fn append_volatile_rider(base_prompt: String, volatile_rider: &str) -> String {
    if volatile_rider.trim().is_empty() {
        base_prompt
    } else {
        format!("{base_prompt}{volatile_rider}")
    }
}

#[cfg(test)]
#[allow(
    unsafe_code,
    reason = "test-only std::env::set_var (unsafe on edition 2024); serialized via #[serial]"
)]
mod tests;

#[cfg(test)]
#[path = "message_turn_trace_tests.rs"]
mod turn_trace_tests;

#[cfg(test)]
#[path = "message_kb_leak_tests.rs"]
mod kb_leak_tests;

#[cfg(test)]
mod continuum_posture_tests {
    use super::*;
    use vox_orchestrator_types::socrates_policy::{ResearchContinuumMode, ResearchContinuumTier};
    use vox_research_shim::research::types::{ResearchDomainMode, ResearchScope};

    #[test]
    fn merged_posture_governs_classification_before_retrieval() {
        let mut params: ChatMessageParams =
            serde_json::from_str(r#"{"prompt": "review prior art on crag", "waves": 4}"#)
                .expect("deserialize params");
        let mut posture = posture_and_routing::PersistedSessionChatPosture {
            research_mode: Some("deep".to_string()),
            domain_mode: Some("scholarly".to_string()),
            ..Default::default()
        };
        assert!(!merge_persisted_posture_into_params(
            &mut params,
            &mut posture
        ));
        let intent = super::super::research_intent::classify_research_intent_from_params(
            super::super::research_intent::ResearchIntentParams {
                prompt: &params.prompt,
                research_mode: params.research_mode.as_deref(),
                force_research: params.force_research,
                research_scope: params.research_scope.as_deref(),
                domain_mode: params.domain_mode.as_deref(),
                site_scope: params.site_scope.as_deref(),
                waves: params.waves,
                socrates: None,
            },
        );
        assert_eq!(intent.continuum_mode, ResearchContinuumMode::Deep);
        assert_eq!(intent.initial_tier, ResearchContinuumTier::DeepMultiWave);
        assert_eq!(intent.domain_mode, ResearchDomainMode::Scholarly);
        assert_eq!(intent.scope, ResearchScope::Web);
        assert_eq!(intent.waves, 4);
    }

    #[test]
    fn volatile_rider_appends_to_turn_prompt_without_mutating_static_prefix() {
        let vars = super::super::system_prompt_vars::SystemPromptRuntimeVars {
            active_file: "crates/vox-orchestrator-mcp/src/chat_tools/chat/message.rs".into(),
            session_id: "sess-posture".into(),
            ..Default::default()
        };
        let rider = super::super::system_prompt_vars::build_volatile_turn_system_rider(
            "Normal", None, &vars,
        );
        let combined = append_volatile_rider("user turn body".into(), &rider);
        assert!(combined.starts_with("user turn body"));
        assert!(combined.contains("## Turn Runtime Context"));
        assert!(combined.contains("crates/vox-orchestrator-mcp/src/chat_tools/chat/message.rs"));
    }

    fn hermetic_openrouter_state(model_id: &str) -> ServerState {
        use std::path::PathBuf;
        use std::sync::Arc;
        use tokio::sync::Mutex;
        use vox_orchestrator::models::spec::PricingSource;
        use vox_orchestrator::models::{ModelCapabilities, ModelSpec, ProviderType};
        use vox_orchestrator::{
            AffinityGroupRegistry, Orchestrator, OrchestratorConfig, SessionConfig, SessionManager,
        };
        use vox_repository::{RepoCapabilities, RepositoryContext};
        use vox_skills::new_registry_arc;

        let cfg = OrchestratorConfig::for_testing();
        let orch_cfg = cfg.clone();
        let groups = AffinityGroupRegistry::new(vec![]);
        let session_cfg = SessionConfig {
            persist: false,
            sessions_dir: std::env::temp_dir().join("vox-mcp-continuum-test-sessions"),
            ..SessionConfig::default()
        };
        let session_manager = SessionManager::new(session_cfg).expect("session manager");
        let repository = RepositoryContext {
            root: PathBuf::from("."),
            git_root: None,
            repository_id: "continuum-posture-test".into(),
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
        let state = ServerState::hermetic_stub(
            cfg,
            repository,
            Arc::new(Orchestrator::with_groups(orch_cfg, groups)),
            Arc::new(Mutex::new(session_manager)),
            new_registry_arc(),
        );
        let spec = ModelSpec {
            id: model_id.to_string(),
            canonical_slug: model_id.to_string(),
            provider: "test".to_string(),
            provider_type: ProviderType::OpenRouter,
            max_tokens: 8192,
            cost_per_1k: 0.0,
            cost_per_1k_input: 0.0,
            cost_per_1k_output: 0.0,
            observed_cost_per_1k: None,
            cache_creation_cost_per_1k: 0.0,
            cache_read_cost_per_1k: 0.0,
            supports_prompt_caching: false,
            pricing_source: PricingSource::Bootstrap,
            is_free: false,
            strengths: Vec::new(),
            capabilities: ModelCapabilities {
                supports_web_search: true,
                ..ModelCapabilities::default()
            },
            supported_parameters: Vec::new(),
        };
        state
            .orchestrator
            .models_handle()
            .write()
            .expect("models lock")
            .register(spec);
        *state.mcp_chat_model_override.write() = Some(model_id.to_string());
        state
    }

    #[tokio::test]
    #[allow(
        unsafe_code,
        reason = "test mutates process env under global CHAT_MESSAGE_ENV_LOCK"
    )]
    #[allow(
        clippy::await_holding_lock,
        reason = "CHAT_MESSAGE_ENV_LOCK serializes process env across async test steps"
    )]
    async fn implicit_deep_research_failure_falls_back_to_llm_instead_of_bricking() {
        use wiremock::matchers::method;
        use wiremock::{Mock, MockServer, ResponseTemplate};

        let _env_guard = crate::chat_tools::chat::agent_loop::CHAT_MESSAGE_ENV_LOCK
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let server = MockServer::start().await;
        Mock::given(method("POST"))
            .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
                "id": "chatcmpl-fallback",
                "model": "test-model",
                "choices": [{
                    "index": 0,
                    "message": {"role": "assistant", "content": "llm fallback answer"},
                    "finish_reason": "stop",
                }],
                "usage": {"prompt_tokens": 10, "completion_tokens": 5},
            })))
            .mount(&server)
            .await;

        let prev_base = std::env::var("OPENROUTER_BASE_URL").ok();
        let prev_key = std::env::var("OPENROUTER_API_KEY").ok();
        unsafe {
            std::env::set_var("OPENROUTER_BASE_URL", server.uri());
            std::env::set_var("OPENROUTER_API_KEY", "test-key");
        }
        vox_config::snapshot::bump(&["OPENROUTER_BASE_URL"]);

        let state = hermetic_openrouter_state("test-openrouter-implicit-deep-fallback");
        // Comparative cue triggers ResearchMode::Deep implicitly (`explicit: false`).
        let params: ChatMessageParams = serde_json::from_value(serde_json::json!({
            "prompt": "compare SearXNG vs Tavily for offline search"
        }))
        .expect("params");
        let response_json = chat_message(&state, params).await;

        unsafe {
            match prev_base {
                Some(v) => std::env::set_var("OPENROUTER_BASE_URL", v),
                None => std::env::remove_var("OPENROUTER_BASE_URL"),
            }
            match prev_key {
                Some(v) => std::env::set_var("OPENROUTER_API_KEY", v),
                None => std::env::remove_var("OPENROUTER_API_KEY"),
            }
        }
        vox_config::snapshot::bump(&["OPENROUTER_BASE_URL"]);

        let parsed: serde_json::Value = serde_json::from_str(&response_json).expect("json");
        assert_eq!(parsed["success"], true, "{response_json}");
        let content = parsed["data"]["message"]["content"]
            .as_str()
            .unwrap_or_default();
        assert!(
            content.contains("llm fallback answer"),
            "implicit deep failure must fall through to LLM answer, got: {response_json}"
        );
        assert_ne!(
            parsed["data"]["model_used"].as_str(),
            Some("none"),
            "{response_json}"
        );
        let trace_ev = parsed["data"]["events"]
            .as_array()
            .and_then(|evs| evs.iter().find(|e| e["kind"] == "research_trace"))
            .expect("research_trace event");
        assert!(
            trace_ev["stages"]
                .as_array()
                .unwrap()
                .iter()
                .any(|s| s["stage"] == "fallback" && s["status"] == "degraded"),
            "expected fallback stage on research_trace: {trace_ev}"
        );
    }

    #[tokio::test]
    async fn explicit_deep_research_failure_remains_fail_closed() {
        let state = hermetic_openrouter_state("test-openrouter-explicit-deep-failclosed");
        let params: ChatMessageParams = serde_json::from_value(serde_json::json!({
            "prompt": "/deepresearch compare SearXNG vs Tavily"
        }))
        .expect("params");
        let response_json = chat_message(&state, params).await;
        let parsed: serde_json::Value = serde_json::from_str(&response_json).expect("json");
        assert_eq!(parsed["success"], true, "{response_json}");
        let content = parsed["data"]["message"]["content"]
            .as_str()
            .unwrap_or_default();
        assert!(
            content.starts_with("Deep research failed:"),
            "explicit /deepresearch must fail closed, got: {response_json}"
        );
        assert_eq!(
            parsed["data"]["model_used"].as_str(),
            Some("none"),
            "{response_json}"
        );
    }

    #[tokio::test]
    #[allow(
        unsafe_code,
        reason = "test mutates process env under global CHAT_MESSAGE_ENV_LOCK"
    )]
    #[allow(
        clippy::await_holding_lock,
        reason = "CHAT_MESSAGE_ENV_LOCK serializes process env across async test steps"
    )]
    async fn implicit_quick_research_zero_hits_answers_via_llm_without_deep_escalation() {
        use wiremock::matchers::method;
        use wiremock::{Mock, MockServer, ResponseTemplate};

        let _env_guard = crate::chat_tools::chat::agent_loop::CHAT_MESSAGE_ENV_LOCK
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let server = MockServer::start().await;
        Mock::given(method("POST"))
            .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
                "id": "chatcmpl-quick-zero",
                "model": "test-model",
                "choices": [{
                    "index": 0,
                    "message": {"role": "assistant", "content": "quick zero-hit llm answer"},
                    "finish_reason": "stop",
                }],
                "usage": {"prompt_tokens": 10, "completion_tokens": 5},
            })))
            .mount(&server)
            .await;

        let prev_base = std::env::var("OPENROUTER_BASE_URL").ok();
        let prev_key = std::env::var("OPENROUTER_API_KEY").ok();
        unsafe {
            std::env::set_var("OPENROUTER_BASE_URL", server.uri());
            std::env::set_var("OPENROUTER_API_KEY", "test-key");
        }
        vox_config::snapshot::bump(&["OPENROUTER_BASE_URL"]);

        let state = hermetic_openrouter_state("test-openrouter-implicit-quick-zero");
        let params: ChatMessageParams = serde_json::from_value(serde_json::json!({
            "prompt": "What is the latest release of tokio?"
        }))
        .expect("params");
        let response_json = chat_message(&state, params).await;

        unsafe {
            match prev_base {
                Some(v) => std::env::set_var("OPENROUTER_BASE_URL", v),
                None => std::env::remove_var("OPENROUTER_BASE_URL"),
            }
            match prev_key {
                Some(v) => std::env::set_var("OPENROUTER_API_KEY", v),
                None => std::env::remove_var("OPENROUTER_API_KEY"),
            }
        }
        vox_config::snapshot::bump(&["OPENROUTER_BASE_URL"]);

        let parsed: serde_json::Value = serde_json::from_str(&response_json).expect("json");
        assert_eq!(parsed["success"], true, "{response_json}");
        let content = parsed["data"]["message"]["content"]
            .as_str()
            .unwrap_or_default();
        assert!(
            content.contains("quick zero-hit llm answer"),
            "implicit quick zero-hit turn must answer via LLM, got: {response_json}"
        );
        let trace_ev = parsed["data"]["events"]
            .as_array()
            .and_then(|evs| evs.iter().find(|e| e["kind"] == "research_trace"))
            .expect("research_trace event");
        assert_ne!(
            trace_ev["continuum_tier"].as_str(),
            Some("deep_multi_wave"),
            "implicit quick zero-hit turn must not escalate to deep_multi_wave: {trace_ev}"
        );
    }
}
#[cfg(test)]
mod read_only_turn_tests {
    use super::*;
    use crate::chat_tools::chat::agent_loop::lifecycle_hooks::{
        HookDecision, evaluate_pre_tool_use_hook_for_mode,
    };

    #[test]
    fn dry_run_and_plan_mode_resolve_to_plan_and_block_mutating_and_shell_tools() {
        let dry_run_params: ChatMessageParams = serde_json::from_value(serde_json::json!({
            "prompt": "inspect code",
            "dry_run": true
        }))
        .expect("dry_run params");
        let plan_params: ChatMessageParams = serde_json::from_value(serde_json::json!({
            "prompt": "plan refactor",
            "mode": "plan"
        }))
        .expect("plan params");
        let act_params: ChatMessageParams = serde_json::from_value(serde_json::json!({
            "prompt": "apply edit",
            "mode": "act",
            "dry_run": false
        }))
        .expect("act params");

        assert_eq!(
            read_only_turn_permission_mode_for_repo(&dry_run_params, false),
            Some("plan")
        );
        assert_eq!(
            read_only_turn_permission_mode_for_repo(&plan_params, false),
            Some("plan")
        );
        assert_eq!(
            read_only_turn_permission_mode_for_repo(&act_params, false),
            None
        );
        assert_eq!(
            read_only_turn_permission_mode_for_repo(&act_params, true),
            Some("plan")
        );

        let args = serde_json::json!({"path": "src/lib.rs", "command": "echo hi"});
        for params in [&dry_run_params, &plan_params] {
            let mode = read_only_turn_permission_mode_for_repo(params, false);
            for tool in [
                "vox_apply_structured_edit",
                "vox_write_file",
                "vox_run_shell",
            ] {
                assert!(
                    matches!(
                        evaluate_pre_tool_use_hook_for_mode(tool, &args, mode),
                        HookDecision::Block { .. }
                    ),
                    "expected {tool} to be blocked under mode {mode:?}"
                );
            }
            assert!(matches!(
                evaluate_pre_tool_use_hook_for_mode(
                    "vox_read_file",
                    &serde_json::json!({"path": "Cargo.toml"}),
                    mode
                ),
                HookDecision::Allow { .. }
            ));
        }
    }
}
