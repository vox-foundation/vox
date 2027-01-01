//! Model registry resolution and telemetry labels.

use vox_actor_runtime::model_resolution::{ChatRouteBackend, backend_telemetry_labels};
use vox_orchestrator::Orchestrator;
use vox_orchestrator::models::{
    CandidateScope, ModelSelectionRequest, ModelSpec, ProviderType, SelectionAxes, SelectionIntent,
    decide,
};
use vox_orchestrator::route_policy::route_policy_allows_model;
use vox_orchestrator::types::TaskCategory;

use super::super::MCP_GLOBAL_LLM_AGENT;
use super::policy::{
    apply_gemini_policy, enforce_free_tier_if_needed, mcp_local_model_allowed,
    sticky_mens_vox_local_spec,
};
use super::types::McpChatModelResolution;
use crate::server_state::ServerState;

fn provider_allowed_by_route_policy(model: &ModelSpec) -> bool {
    route_policy_allows_model(model)
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn build_selection_request(
    task: TaskCategory,
    complexity: u8,
    prefer_local: bool,
    cacheable_workload: bool,
    preference: vox_orchestrator::config::CostPreference,
    required_capabilities: Vec<vox_orchestrator::models::Capability>,
    clutch: Option<vox_orchestrator::mode::ClutchProfile>,
    risk: Option<vox_orchestrator::mode::RiskPosture>,
    context_fill_ratio: Option<f32>,
) -> ModelSelectionRequest {
    let mut intent = SelectionIntent::for_task(task);
    intent.complexity = complexity;
    intent.prefer_local = prefer_local;
    intent.cacheable_workload = cacheable_workload;
    intent.context_fill_ratio = context_fill_ratio;
    intent.allow_free_in_performance_mode =
        prefer_local || matches!(clutch, Some(vox_orchestrator::mode::ClutchProfile::Free));
    intent.axes = if let Some(clutch) = clutch {
        // Task-driven axes: clutch/risk actually steer the scorer. `effective_axes`
        // returns the (cost, responsiveness, intelligence) triple AFTER risk's
        // Intelligence override — the same field order/semantics as `SelectionAxes`,
        // so this is a by-meaning identity map (cost→cost, responsiveness→
        // responsiveness, intelligence→intelligence).
        let (cost, responsiveness, intelligence) = vox_orchestrator::mode::effective_axes(
            clutch,
            risk.unwrap_or(vox_orchestrator::mode::RiskPosture::Moderate),
        );
        SelectionAxes {
            cost,
            responsiveness,
            intelligence,
        }
    } else if preference == vox_orchestrator::config::CostPreference::Economy {
        SelectionAxes::COST_FIRST
    } else {
        SelectionAxes::BALANCED
    };

    ModelSelectionRequest {
        intent,
        required_capabilities,
        candidate_scope: CandidateScope::AllProviders,
        clutch,
        force_free_pool: clutch.is_some_and(|c| {
            matches!(c, vox_orchestrator::mode::ClutchProfile::Free) || c.resolve().force_free_pool
        }),
        requires_fim: false,
        latency_critical: false,
    }
}

/// Build a [`ModelSelectionRequest`] with an optional pre-turn [`super::turn_decision_pack::TurnDecisionPack`]
/// applied upstream (`DEC-01`, `DEC-03`).
///
/// - When `pack` is `None`, returns the exact byte-for-byte output of `build_selection_request`.
/// - Patches `task`, `complexity`, and `prefer_local` only when not explicitly set by the caller.
/// - May set `intent.allow_free_in_performance_mode = true` **only when `clutch.is_none()`**
///   (`ClutchProfile::Free` already sets that flag; `ClutchProfile::Performance`, `Genius`,
///   and `Balanced` are never overridden by the pack).
/// - Note on `allow_free_in_performance_mode`: this flag only prevents `best_for_internal`
///   from skipping `:free` specs under `CostPreference::Performance`; it does **not**
///   invoke `PreferFree` or reorder `FREE_FLOOR` / `OPENROUTER_FREE_FALLBACK_MODELS`.
#[allow(clippy::too_many_arguments)]
pub fn build_selection_request_with_decision_pack(
    task: TaskCategory,
    complexity: u8,
    prefer_local: bool,
    cacheable_workload: bool,
    preference: vox_orchestrator::config::CostPreference,
    required_capabilities: Vec<vox_orchestrator::models::Capability>,
    clutch: Option<vox_orchestrator::mode::ClutchProfile>,
    risk: Option<vox_orchestrator::mode::RiskPosture>,
    context_fill_ratio: Option<f32>,
    explicit: super::turn_decision_pack::CallerExplicitRouteFlags,
    pack: Option<&super::turn_decision_pack::TurnDecisionPack>,
) -> ModelSelectionRequest {
    let patched = super::turn_decision_pack::apply_turn_decision_pack_upstream(
        task,
        complexity,
        prefer_local,
        clutch,
        explicit,
        pack,
    );
    let mut req = build_selection_request(
        patched.task,
        patched.complexity,
        patched.prefer_local,
        cacheable_workload,
        preference,
        required_capabilities,
        clutch,
        risk,
        context_fill_ratio,
    );
    if patched.allow_free_in_performance_mode_override == Some(true) && clutch.is_none() {
        req.intent.allow_free_in_performance_mode = true;
    }
    req
}

#[inline]
fn secrets_truthy(id: vox_secrets::SecretId) -> bool {
    vox_secrets::resolve_secret(id)
        .expose()
        .map(|s| s.trim().eq_ignore_ascii_case("true"))
        .unwrap_or(false)
}

fn secrets_required_capabilities() -> Vec<vox_orchestrator::models::Capability> {
    use vox_orchestrator::models::Capability;
    use vox_secrets::SecretId;
    let mut v = Vec::new();
    if secrets_truthy(SecretId::VoxCapabilityRequireToolUse) {
        v.push(Capability::SupportsToolUse);
    }
    if secrets_truthy(SecretId::VoxCapabilityRequireReasoning) {
        v.push(Capability::SupportsReasoning);
    }
    if secrets_truthy(SecretId::VoxCapabilityRequireWebSearch) {
        v.push(Capability::SupportsWebSearch);
    }
    if secrets_truthy(SecretId::VoxCapabilityRequireImageGeneration) {
        v.push(Capability::SupportsImageGeneration);
    }
    v
}

fn secrets_capability_pin_model_id(
    required: &[vox_orchestrator::models::Capability],
    task: TaskCategory,
    prompt: &str,
) -> Option<String> {
    use vox_orchestrator::models::{Capability, PromptIntent};
    use vox_secrets::SecretId;
    let pick = |id: SecretId| {
        vox_secrets::resolve_secret(id)
            .expose()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(std::string::ToString::to_string)
    };
    let intents: Vec<PromptIntent> = vox_orchestrator::models::infer_prompt_intents(prompt);
    if required.contains(&Capability::SupportsImageGeneration)
        || intents.contains(&PromptIntent::ImageGeneration)
    {
        if let Some(id) = pick(SecretId::VoxCapabilityImageGenerationModel) {
            return Some(id);
        }
    }
    if required.contains(&Capability::SupportsVision)
        || intents.contains(&PromptIntent::VisionUnderstanding)
    {
        if let Some(id) = pick(SecretId::VoxCapabilityVisionModel) {
            return Some(id);
        }
    }
    if matches!(
        task,
        TaskCategory::CodeGen
            | TaskCategory::Testing
            | TaskCategory::Parsing
            | TaskCategory::TypeChecking
    ) {
        if let Some(id) = pick(SecretId::VoxCapabilityCodeGenModel) {
            return Some(id);
        }
    }
    None
}

/// Task categories where the Vox-trained local model is preferred when available.
const VOX_LOCAL_PREFERRED_TASKS: &[TaskCategory] = &[
    TaskCategory::CodeGen,
    TaskCategory::Testing,
    TaskCategory::Parsing,
    TaskCategory::TypeChecking,
];

/// Token fill ratio for the global MCP LLM budget agent (`AgentId(0)`), if tracked.
#[must_use]
pub fn mcp_global_llm_context_fill_ratio(orch: &Orchestrator) -> Option<f32> {
    vox_orchestrator::sync_lock::rw_read(&*orch.budget_handle())
        .check_budget(MCP_GLOBAL_LLM_AGENT)
        .map(|b| b.tokens_used as f32 / b.effective_max_tokens().max(1) as f32)
}

/// Accumulated USD cost for MCP global LLM agent (in-process "session"), when budget exists.
#[must_use]
pub fn mcp_global_llm_session_spend_usd(orch: &Orchestrator) -> Option<f64> {
    vox_orchestrator::sync_lock::rw_read(&*orch.budget_handle())
        .check_budget(MCP_GLOBAL_LLM_AGENT)
        .map(|b| b.cost_usd)
}

/// Resolve a concrete [`ModelSpec`] synchronously from sticky override + orchestrator registry.
/// The model whose selection should be recorded, plus the human-readable
/// rationale when one was produced (free-tier router). `rationale` is `None`
/// for the ordinary scorer path.
pub struct McpModelChoice {
    pub model: ModelSpec,
    pub is_free: bool,
    pub rationale: Option<String>,
    /// The strict pin this choice was resolved through (routing hard pin, chat
    /// role pin, or global pin) exactly as configured — possibly an alias.
    /// `None` when the model was selected freely.
    pub pinned: Option<String>,
}

/// Public sync resolver (unchanged signature) — drops any rationale. Existing
/// callers (`resolve_chat_llm_model` + its consumers) are untouched.
pub fn resolve_mcp_chat_model_sync(
    orch: &Orchestrator,
    user_prompt: &str,
    pref: Option<&str>,
    res: McpChatModelResolution,
) -> Result<(ModelSpec, bool), String> {
    let (mut _rationale, mut _pinned) = (None, None);
    resolve_mcp_chat_model_sync_inner(orch, user_prompt, pref, res, &mut _rationale, &mut _pinned)
}

/// Sync resolver that also surfaces the selection rationale (for telemetry)
/// and the strict pin it applied, if any.
pub fn resolve_mcp_chat_model_sync_with_rationale(
    orch: &Orchestrator,
    user_prompt: &str,
    pref: Option<&str>,
    res: McpChatModelResolution,
) -> Result<McpModelChoice, String> {
    let (mut rationale, mut pinned) = (None, None);
    let (model, is_free) = resolve_mcp_chat_model_sync_inner(
        orch,
        user_prompt,
        pref,
        res,
        &mut rationale,
        &mut pinned,
    )?;
    Ok(McpModelChoice {
        model,
        is_free,
        rationale,
        pinned,
    })
}

/// Pure gate check for a strict model pin (`VOX_MODEL_FORCE` /
/// `VOX_ROUTING_HARD_PIN_MODEL`): the pin must resolve in the registry and
/// pass the local/routing/capability gates, or the request fails loudly
/// instead of silently falling through to auto-selection.
pub(crate) fn check_strict_pin(
    pin: &str,
    found: Option<&ModelSpec>,
    gates_ok: bool,
) -> Result<(), String> {
    match found {
        None => Err(format!(
            "pinned model {pin} (VOX_MODEL_FORCE_CHAT / VOX_MODEL_FORCE / VOX_ROUTING_HARD_PIN_MODEL) is not in the model registry; \
             refresh the catalog (`vox model`) or fix the pin"
        )),
        Some(_) if !gates_ok => Err(format!(
            "pinned model {pin} is not allowed for this request (local/routing/capability gate)"
        )),
        Some(_) => Ok(()),
    }
}

/// Pure check for the strict-pin free-tier swap: `enforce_free_tier_if_needed`
/// silently substitutes a different (free) model when the pin is paid but the
/// turn is free-tier-only. A strict pin must never be silently swapped, so
/// this turns that substitution into a named error instead.
pub(crate) fn check_pin_survives_free_tier(
    pin: &str,
    requested: &ModelSpec,
    enforced: &ModelSpec,
) -> Result<(), String> {
    if enforced.id != requested.id {
        return Err(format!(
            "pinned model {pin} is paid but this turn is free-tier-only (tier=local, Free clutch, or spend cap)"
        ));
    }
    Ok(())
}

fn resolve_mcp_chat_model_sync_inner(
    orch: &Orchestrator,
    user_prompt: &str,
    pref: Option<&str>,
    res: McpChatModelResolution,
    rationale_out: &mut Option<String>,
    pinned_out: &mut Option<String>,
) -> Result<(ModelSpec, bool), String> {
    if crate::llm_bridge::infer_test_stub::infer_stub_env_active() {
        return Ok((
            crate::llm_bridge::infer_test_stub::stub_plan_model_spec(),
            true,
        ));
    }

    let mut res = res;
    // Resolve task-type/source clutch+risk policy overrides, but ONLY when one
    // genuinely applies (explicit, category, or source policy resolves to
    // `Some`). Computing `resolve_task_policy` unconditionally and always
    // assigning its result would silently flip every unconfigured call from
    // today's `SelectionAxes::COST_FIRST` (Economy default, no clutch) to
    // `SelectionAxes::BALANCED` (clutch defaults to `ClutchProfile::Balanced`
    // when the compiled default tables are empty) — a real behavior change
    // with zero test failures, since `build_selection_request` only takes the
    // `effective_axes` branch when `res.clutch` is `Some`. See
    // `unconfigured_default_still_prefers_free_model_cost_first` in
    // `tests.rs`, which pins the pre-existing default and would catch a
    // regression here.
    {
        let overrides = {
            let config_handle = orch.config_handle();
            vox_orchestrator::sync_lock::rw_read(&*config_handle)
                .task_policy
                .clone()
        };
        // Category policy is intentionally NOT applied here: `res.task_category`
        // on this struct defaults to `TaskCategory::CodeGen` for a pre-existing,
        // unrelated reason (SelectionIntent/capability-pin heuristics), and most
        // real call sites (ordinary chat, ghost-text, inline-edit, plan/plan-loop,
        // db/compiler/oratio tool assists) never set their own category —
        // applying a category override here would silently misattribute all of
        // them as CodeGen. Source policy is safe to apply: every MCP call site
        // constructs this struct directly from a live interactive feature, so
        // `trigger_source` is accurate by construction (see its doc comment).
        // Category policy correctly applies to the `AgentTask`-based execution
        // path instead (`runtime.rs`/`socrates.rs`/`attention_fields.rs`), where
        // `task_category` is a real, deliberately-assigned field.
        let (source_clutch, source_risk) =
            vox_orchestrator::mode::effective_source_policy(&overrides, res.trigger_source);
        if res.clutch.is_some() || source_clutch.is_some() {
            let (clutch, risk) = vox_orchestrator::mode::resolve_task_policy(
                res.clutch,
                res.risk,
                None,
                None,
                source_clutch,
                source_risk,
            );
            res.clutch = Some(clutch);
            res.risk = Some(risk);
        }
    }
    // Task clutch with `force_free_pool` (the `Free` detent) must never pick a paid
    // model. Reuse the existing free-tier enforcement seam rather than adding a new
    // filter path: `enforce_free_tier_only` gates every return through
    // `enforce_free_tier_if_needed`, which rejects paid models.
    if let Some(clutch) = res.clutch {
        if clutch.resolve().force_free_pool {
            res.enforce_free_tier_only = true;
        }
    }
    let routing_policy = vox_orchestrator::routing::RoutingPolicy::load();
    if let (Some(cap), Some(spent)) = (
        routing_policy.max_spend_usd_per_session,
        mcp_global_llm_session_spend_usd(orch),
    ) {
        if spent >= cap {
            res.enforce_free_tier_only = true;
        }
    }

    let models_handle = orch.models_handle();
    let registry = vox_orchestrator::sync_lock::rw_read(&*models_handle);
    let routing_allows = |m: &ModelSpec| {
        (!res.exclude_local_http
            || !vox_orchestrator::route_policy::is_local_http_provider(&m.provider_type))
            && routing_policy.provider_filter_allows(m)
            && provider_allowed_by_route_policy(m)
            && crate::llm_bridge::local_health::local_candidate_allowed(m)
            // F7: VOX_INFERENCE_PRIVACY hard filter — unrelated to
            // VOX_MESH_EXEC_POLICY (mesh task placement); see
            // `local_health::privacy_allows` doc comment.
            && crate::llm_bridge::local_health::privacy_allows(m)
    };

    // Task 8f: capability *requirements* come from the user's own message for
    // this turn, never from injected context (conversation history, open
    // files, retrieved/web text) that also lives in `user_prompt`. Every
    // other use of `user_prompt` below (capability-pin model selection,
    // decide()'s complexity heuristics, the actual LLM call upstream) is
    // unaffected — only this inference call switches inputs.
    let capability_prompt = res.capability_prompt.as_deref().unwrap_or(user_prompt);
    let mut required_capabilities: Vec<vox_orchestrator::models::Capability> = {
        let mut caps = Vec::new();
        for intent in vox_orchestrator::models::infer_prompt_intents(capability_prompt) {
            for c in vox_orchestrator::models::intent_required_capabilities(intent) {
                if !caps.contains(c) {
                    caps.push(*c);
                }
            }
        }
        caps
    };
    for c in secrets_required_capabilities() {
        if !required_capabilities.contains(&c) {
            required_capabilities.push(c);
        }
    }
    // Vox already ran web retrieval and injected numbered sources for this turn
    // (quick research) — `Capability::SupportsWebSearch` means the *model's own*
    // built-in search, a different mechanism, and requiring it here would wrongly
    // exclude models with real evidence already in the prompt. Every other
    // capability requirement (tool use, reasoning, image generation, ...) stays
    // strict; `check_strict_pin` below is untouched.
    if res.web_evidence_supplied {
        required_capabilities
            .retain(|c| *c != vox_orchestrator::models::Capability::SupportsWebSearch);
    }
    let caps_ok = |m: &ModelSpec| {
        required_capabilities
            .iter()
            .all(|c| m.capabilities.supports(*c))
    };
    let sticky_caps_ok = |m: &ModelSpec| {
        required_capabilities.iter().all(|c| {
            (*c == vox_orchestrator::models::Capability::SupportsWebSearch
                && vox_orchestrator::route_policy::is_local_http_provider(&m.provider_type))
                || m.capabilities.supports(*c)
        })
    };
    let preference = {
        let config_handle = orch.config_handle();
        vox_orchestrator::sync_lock::rw_read(&*config_handle).cost_preference
    };
    let task = res.task_category;
    let explicit_non_free_clutch = matches!(
        res.clutch,
        Some(
            vox_orchestrator::mode::ClutchProfile::Efficiency
                | vox_orchestrator::mode::ClutchProfile::Balanced
                | vox_orchestrator::mode::ClutchProfile::Genius
        )
    );
    let workspace_allows_mens_fast_path = res
        .workspace_context
        .as_ref()
        .is_none_or(|ctx| ctx.preferred_mens_spoke.is_some());
    let vox_local_route_preferred = !res.exclude_local_http
        && !explicit_non_free_clutch
        && workspace_allows_mens_fast_path
        && VOX_LOCAL_PREFERRED_TASKS.contains(&task);
    // Chat role pin (Task 13): VOX_MODEL_FORCE_CHAT, then VOX_MODEL_FORCE. A
    // research-role pin never reaches chat.
    let strict_pin = routing_policy.hard_pin_model_id.clone().or_else(|| {
        vox_config::inference::forced_model_for(vox_config::inference::ModelRole::Chat)
    });
    if let Some(pin) = strict_pin.as_deref() {
        let found = registry.get(pin);
        let gates_ok = found
            .as_ref()
            .is_some_and(|m| mcp_local_model_allowed(m) && routing_allows(m) && caps_ok(m));
        check_strict_pin(pin, found.as_ref(), gates_ok)?;
        let m = found.expect("checked above");
        let enforced = enforce_free_tier_if_needed(&registry, &res, m.clone())?;
        check_pin_survives_free_tier(pin, &m, &enforced)?;
        *rationale_out = Some(format!("strict pin: {pin}"));
        *pinned_out = Some(pin.to_string());
        return Ok((m.clone(), m.is_free));
    }
    if let Some(pin) = secrets_capability_pin_model_id(&required_capabilities, task, user_prompt) {
        if let Some(m) = registry.get(&pin) {
            if mcp_local_model_allowed(&m) && routing_allows(&m) && caps_ok(&m) {
                let m = enforce_free_tier_if_needed(&registry, &res, m.clone())?;
                return Ok((m.clone(), m.is_free));
            }
        }
    }

    if let Some(raw) = pref {
        let id = raw.trim();
        if !id.is_empty() {
            let lookup = registry
                .get(id)
                .or_else(|| id.strip_prefix("ollama/").and_then(|s| registry.get(s)))
                .or_else(|| id.strip_prefix("openrouter/").and_then(|s| registry.get(s)));
            if let Some(m) = lookup {
                if !mcp_local_model_allowed(&m) {
                    return Err(
                        "Sticky MCP model uses Ollama but vox_populi::inference_PROFILE does not allow local Ollama HTTP; use desktop_ollama or lan_gateway, pick a cloud model, or clear the override (see docs/src/architecture/mobile-edge-ai-ssot.md).".into(),
                    );
                }
                if !sticky_caps_ok(&m) {
                    return Err(
                        "Sticky MCP model does not satisfy inferred capability requirements for this prompt."
                            .into(),
                    );
                }
                let m = enforce_free_tier_if_needed(&registry, &res, m.clone())?;
                return Ok((m.clone(), m.is_free));
            }
            // Drive / Loquela can pin `mens/<run>` from the GUI MensCatalog while
            // the orch registry has not yet merged that run (OpenRouter TTL can
            // skip supplemental catalog refresh). Synthesize VoxLocal so sticky
            // pins do not silently fall through to openrouter/auto.
            if let Some(m) = sticky_mens_vox_local_spec(id) {
                if !sticky_caps_ok(&m) {
                    return Err(
                        "Sticky MCP model does not satisfy inferred capability requirements for this prompt."
                            .into(),
                    );
                }
                let m = enforce_free_tier_if_needed(&registry, &res, m)?;
                *rationale_out = Some(format!(
                    "Sticky VoxLocal: `{id}` synthesized (not yet in orch registry)"
                ));
                return Ok((m.clone(), m.is_free));
            }
            // Explicit `ollama/<tag>` pins should enter the full tool-calling agent loop
            // directly instead of falling back to an unrelated cloud model.
            if let Some(tag) = id.strip_prefix("ollama/").filter(|s| !s.trim().is_empty()) {
                let mut caps = vox_orchestrator::models::ModelCapabilities {
                    tier: vox_orchestrator::models::ModelTier::Local,
                    supports_json: true,
                    supports_vision: tag.to_ascii_lowercase().contains("-vl"),
                    ..Default::default()
                };
                caps.supports_tool_use = true;
                let m = ModelSpec {
                    id: tag.to_string(),
                    canonical_slug: format!("ollama/{tag}"),
                    provider: "ollama".to_string(),
                    provider_type: ProviderType::Ollama,
                    max_tokens: 32_768,
                    cost_per_1k: 0.0,
                    cost_per_1k_input: 0.0,
                    cost_per_1k_output: 0.0,
                    is_free: true,
                    observed_cost_per_1k: None,
                    cache_creation_cost_per_1k: 0.0,
                    cache_read_cost_per_1k: 0.0,
                    supports_prompt_caching: false,
                    pricing_source: vox_orchestrator::models::spec::PricingSource::Bootstrap,
                    strengths: vec![vox_orchestrator::models::StrengthTag::Generalist],
                    capabilities: caps,
                    supported_parameters: vec!["tools".to_string()],
                };
                if mcp_local_model_allowed(&m) {
                    *rationale_out = Some(format!("Explicit Ollama model `{tag}`"));
                    return Ok((m, true));
                }
                return Err(format!(
                    "Explicit Ollama model `{tag}` is blocked by local model policy."
                ));
            }
            // Explicit OpenRouter `<vendor>/<model>` slugs enter the full tool-calling
            // agent loop directly (skipping `mens/` and `auto`) when the registry TTL
            // hasn't loaded the slug yet.
            if id.contains('/')
                && !id.starts_with("mens/")
                && !id.starts_with("ollama/")
                && !id.eq_ignore_ascii_case("openrouter/auto")
            {
                let slug = id.strip_prefix("openrouter/").unwrap_or(id);
                let is_free_slug = slug.ends_with(":free");
                let mut caps = vox_orchestrator::models::ModelCapabilities {
                    supports_json: true,
                    ..Default::default()
                };
                caps.supports_tool_use = true;
                let (cost_in, cost_out, cost_avg) = if is_free_slug {
                    (0.0, 0.0, 0.0)
                } else {
                    // Conservative non-zero fallback ($5/$20 per 1M tokens) matching spend_guard.
                    (0.005, 0.020, 0.0125)
                };
                let m = ModelSpec {
                    id: slug.to_string(),
                    canonical_slug: slug.to_string(),
                    provider: "openrouter".to_string(),
                    provider_type: ProviderType::OpenRouter,
                    max_tokens: 128_000,
                    cost_per_1k: cost_avg,
                    cost_per_1k_input: cost_in,
                    cost_per_1k_output: cost_out,
                    is_free: is_free_slug,
                    observed_cost_per_1k: None,
                    cache_creation_cost_per_1k: 0.0,
                    cache_read_cost_per_1k: 0.0,
                    supports_prompt_caching: slug.starts_with("anthropic/")
                        || slug.starts_with("openai/")
                        || slug.starts_with("google/")
                        || slug.starts_with("deepseek/"),
                    pricing_source: vox_orchestrator::models::spec::PricingSource::Bootstrap,
                    strengths: vec![vox_orchestrator::models::StrengthTag::Generalist],
                    capabilities: caps,
                    supported_parameters: vec!["tools".to_string()],
                };
                let m = enforce_free_tier_if_needed(&registry, &res, m)?;
                *rationale_out = Some(format!("Explicit OpenRouter model `{slug}`"));
                return Ok((m.clone(), m.is_free));
            }
            // Requested-but-unresolved: the pref names a model id that isn't in the
            // registry (removed, typo'd, or never existed). Previously this fell
            // through to auto-selection silently, so `ModelBadge` still read "Your
            // pick" over a model the user never got. Record the truthful reason
            // before falling through so the caller can classify this turn as a
            // fallback, not a user override.
            *rationale_out = Some(format!("Fallback: requested `{id}` is not in the registry"));
        }
    }

    let ws_allows_model = |m: &ModelSpec| -> bool {
        let Some(ref ws_ctx) = res.workspace_context else {
            return true;
        };
        let is_mens_local = matches!(
            m.provider_type,
            ProviderType::VoxLocal | ProviderType::OmlxLocal
        ) || m.id.to_ascii_lowercase().starts_with("mens/")
            || m.canonical_slug.to_ascii_lowercase().starts_with("mens/");
        if !is_mens_local {
            return true;
        }
        if ws_ctx.excludes_mens_model_id(&m.id) || ws_ctx.excludes_mens_model_id(&m.canonical_slug)
        {
            return false;
        }
        !m.supported_parameters.iter().any(|p| {
            p.strip_prefix("omlx_spoke:")
                .is_some_and(|spoke| ws_ctx.excludes_mens_model_id(spoke))
        })
    };
    let ws_prefers_model = |m: &ModelSpec| -> bool {
        let Some(ref ws_ctx) = res.workspace_context else {
            return false;
        };
        let Some(ref pref_spoke) = ws_ctx.preferred_mens_spoke else {
            return false;
        };
        let norm = pref_spoke.trim().to_ascii_lowercase();
        let norm_us = norm.replace('-', "_");
        let id_lower = m.id.to_ascii_lowercase();
        let slug_lower = m.canonical_slug.to_ascii_lowercase();
        id_lower.contains(&norm)
            || id_lower.contains(&norm_us)
            || slug_lower.contains(&norm)
            || slug_lower.contains(&norm_us)
            || m.supported_parameters.iter().any(|p| {
                p.strip_prefix("omlx_spoke:").is_some_and(|s| {
                    let sl = s.trim().to_ascii_lowercase();
                    sl == norm || sl == norm_us
                })
            })
    };

    if res.free_tier_latency_critical || res.free_tier_fill_in_middle {
        // FUNNEL-02: Route latency-critical / FIM free-tier turns through canonical
        // `models::select::decide()` using first-class `latency_critical` + `requires_fim`
        // request hints, falling back to pure `FreeTierRouter` only for synthetic keyless
        // test fixtures where `decide()`'s live Clavis key-guard filters every provider.
        let mut free_req = build_selection_request(
            res.task_category,
            res.complexity,
            false,
            false,
            vox_orchestrator::config::CostPreference::Economy,
            required_capabilities.clone(),
            Some(vox_orchestrator::mode::ClutchProfile::Free),
            res.risk,
            res.context_fill_ratio,
        )
        .with_latency_critical(res.free_tier_latency_critical)
        .with_fim(res.free_tier_fill_in_middle);
        free_req.force_free_pool = true;
        free_req.intent.workspace_context = res.workspace_context.clone();

        let has_fast_free_peer = res.free_tier_latency_critical
            && registry.free_models().into_iter().any(|m| {
                m.capabilities.tier == vox_orchestrator::models::ModelTier::Fast
                    && caps_ok(&m)
                    && mcp_local_model_allowed(&m)
                    && routing_allows(&m)
                    && ws_allows_model(&m)
            });

        if let Some(decision) = vox_orchestrator::models::select::decide(&free_req, &registry) {
            let m = decision.outcome.model_spec;
            let tier_ok = !has_fast_free_peer
                || m.capabilities.tier == vox_orchestrator::models::ModelTier::Fast;
            if m.is_free
                && tier_ok
                && caps_ok(&m)
                && mcp_local_model_allowed(&m)
                && routing_allows(&m)
            {
                let rationale = format!(
                    "decide(free, latency_critical={}, fim={}): {:?}",
                    res.free_tier_latency_critical,
                    res.free_tier_fill_in_middle,
                    decision.outcome.reason
                );
                tracing::info!(
                    model_id = %m.id,
                    provider = ?m.provider_type,
                    rationale = %rationale,
                    route = "free-tier:decide",
                    "MCP free-tier model selected via canonical decide()"
                );
                *rationale_out = Some(rationale);
                let m = enforce_free_tier_if_needed(&registry, &res, m)?;
                return Ok((m.clone(), m.is_free));
            }
        }

        if res.free_tier_latency_critical {
            let free = registry.free_models();
            if let Some((m, rationale)) = super::free_tier_adapter::route_free_tier_latency(
                &free,
                &res,
                &required_capabilities,
                |m| {
                    caps_ok(m)
                        && mcp_local_model_allowed(m)
                        && routing_allows(m)
                        && ws_allows_model(m)
                },
            ) {
                tracing::info!(
                    model_id = %m.id,
                    provider = ?m.provider_type,
                    rationale,
                    route = "free-tier:latency-critical",
                    "MCP free-tier model selected via FreeTierRouter fallback"
                );
                *rationale_out = Some(rationale.to_string());
                let m = enforce_free_tier_if_needed(&registry, &res, m)?;
                return Ok((m.clone(), m.is_free));
            }
            if res.allow_cheapest_fallback {
                if let Some(m) = registry
                    .cheapest_free_with_filter(|m| {
                        caps_ok(m)
                            && mcp_local_model_allowed(m)
                            && routing_allows(m)
                            && ws_allows_model(m)
                    })
                    .or_else(|| {
                        registry.cheapest_free_with_filter(|m| {
                            caps_ok(m) && mcp_local_model_allowed(m) && routing_allows(m)
                        })
                    })
                {
                    let m = enforce_free_tier_if_needed(&registry, &res, m.clone())?;
                    return Ok((m.clone(), m.is_free));
                }
            }
        }
    }

    // Prefer the Vox-trained local model for code-oriented tasks when workspace context allows it.
    if vox_local_route_preferred {
        if let Some(m) = registry
            .list_models()
            .into_iter()
            .filter(|m| !res.enforce_free_tier_only || m.is_free)
            .filter(|m| caps_ok(m))
            .filter(|m| {
                matches!(
                    m.provider_type,
                    ProviderType::VoxLocal | ProviderType::OmlxLocal
                )
            })
            .filter(mcp_local_model_allowed)
            .filter(|m| routing_allows(m))
            .filter(|m| ws_allows_model(m))
            .max_by(|a, b| {
                ws_prefers_model(a)
                    .cmp(&ws_prefers_model(b))
                    .then_with(|| a.max_tokens.cmp(&b.max_tokens))
            })
        {
            *rationale_out = Some(format!(
                "VoxLocal MENS fast-path preferred for {:?} ({})",
                task, m.id
            ));
            return Ok((m.clone(), m.is_free));
        }
    }

    // DEC-01: the pack (when present) patches only fields the caller left at their
    // defaults; clutch-derived axes and `allow_free` under a clutch are untouched.
    let defaults = McpChatModelResolution::default();
    let explicit = super::turn_decision_pack::CallerExplicitRouteFlags {
        caller_set_task: res.task_category != defaults.task_category,
        caller_set_complexity: res.complexity != defaults.complexity,
        caller_set_prefer_local: vox_local_route_preferred,
    };
    let mut req = build_selection_request_with_decision_pack(
        task,
        res.complexity,
        vox_local_route_preferred,
        res.free_tier_fill_in_middle,
        preference,
        required_capabilities.clone(),
        res.clutch,
        res.risk,
        res.context_fill_ratio,
        explicit,
        res.turn_decision_pack.as_ref(),
    );
    req.intent.workspace_context = res.workspace_context.clone();
    if res.exclude_local_http {
        req.candidate_scope = CandidateScope::CloudOnly;
        req.intent.prefer_local = false;
    }

    if let Some(decision) = decide(&req, &registry) {
        let mut m = decision.outcome.model_spec.clone();
        let ws_ok = ws_allows_model(&m)
            || !registry.list_models().iter().any(|cand| {
                caps_ok(cand)
                    && mcp_local_model_allowed(cand)
                    && routing_allows(cand)
                    && ws_allows_model(cand)
            });
        if caps_ok(&m) && mcp_local_model_allowed(&m) && routing_allows(&m) && ws_ok {
            let preserve_native_google_direct = m.provider_type == ProviderType::GoogleDirect
                && vox_orchestrator::models::key_guard::inference_wire_for(
                    &ProviderType::GoogleDirect,
                ) == Some(vox_orchestrator::models::key_guard::InferenceWire::Native);
            if !preserve_native_google_direct {
                m = apply_gemini_policy(&registry, m, false);
            }
            let m = enforce_free_tier_if_needed(&registry, &res, m)?;
            *rationale_out = Some(decision.outcome.reason.to_string());
            return Ok((m.clone(), m.is_free));
        }
    }

    if res.allow_cheapest_fallback {
        if let Some(m) = registry
            .cheapest_free_with_filter(|m| {
                caps_ok(m) && mcp_local_model_allowed(m) && routing_allows(m) && ws_allows_model(m)
            })
            .or_else(|| {
                registry.cheapest_with_filter(|m| {
                    caps_ok(m)
                        && mcp_local_model_allowed(m)
                        && routing_allows(m)
                        && ws_allows_model(m)
                })
            })
            .or_else(|| {
                registry.cheapest_free_with_filter(|m| {
                    caps_ok(m) && mcp_local_model_allowed(m) && routing_allows(m)
                })
            })
            .or_else(|| {
                registry.cheapest_with_filter(|m| {
                    caps_ok(m) && mcp_local_model_allowed(m) && routing_allows(m)
                })
            })
        {
            let m = enforce_free_tier_if_needed(&registry, &res, m.clone())?;
            return Ok((m.clone(), m.is_free));
        }
    }
    Err(
        "No LLM model available — set OPENROUTER_API_KEY or GEMINI_API_KEY, install Ollama when \
         vox_populi::inference_PROFILE allows local/LAN Ollama (desktop_ollama or lan_gateway), \
         or add models.toml under the Vox config directory."
            .into(),
    )
}

/// Async resolver that includes per-user provider availability when DB is attached.
pub async fn resolve_mcp_chat_model(
    state: &ServerState,
    user_prompt: &str,
    pref: Option<&str>,
    res: McpChatModelResolution,
    _user_id: Option<&str>,
) -> Result<(ModelSpec, bool), String> {
    resolve_mcp_chat_model_sync(&state.orchestrator, user_prompt, pref, res)
}

/// Async resolver that also surfaces the selection rationale (for telemetry).
pub async fn resolve_mcp_chat_model_with_rationale(
    state: &ServerState,
    user_prompt: &str,
    pref: Option<&str>,
    res: McpChatModelResolution,
    _user_id: Option<&str>,
) -> Result<McpModelChoice, String> {
    resolve_mcp_chat_model_sync_with_rationale(&state.orchestrator, user_prompt, pref, res)
}

/// Telemetry `(provider_family, route_choice)` — delegates to [`vox_actor_runtime::model_resolution::backend_telemetry_labels`]
/// so MCP and runtime chat lanes share one string SSOT.
#[must_use]
pub fn mcp_provider_telemetry_labels(provider: &ProviderType) -> (&'static str, &'static str) {
    backend_telemetry_labels(match *provider {
        ProviderType::GoogleDirect => ChatRouteBackend::GeminiDirect,
        ProviderType::OpenRouter => ChatRouteBackend::OpenRouter,
        ProviderType::Ollama => ChatRouteBackend::Ollama,
        ProviderType::PopuliMesh => ChatRouteBackend::PopuliMesh,
        ProviderType::VoxLocal => ChatRouteBackend::VoxLocal,
        ProviderType::OmlxLocal => ChatRouteBackend::OmlxLocal,
        ProviderType::Groq
        | ProviderType::Cerebras
        | ProviderType::Mistral
        | ProviderType::DeepSeek
        | ProviderType::SambaNova
        | ProviderType::Anthropic
        | ProviderType::HuggingFaceRouter
        | ProviderType::Custom(_) => ChatRouteBackend::CascadeFallback,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use vox_orchestrator::models::Capability;

    /// Fix Task 7: the common `decide()` branch of the sync resolver must populate
    /// `rationale_out` too, not just the free-tier-latency branch — otherwise
    /// ordinary chat turns (which take this branch) never get a `selection_reason`
    /// for `ModelBadge` to show.
    ///
    /// Uses a hermetic single-model registry (mirroring
    /// `vox_orchestrator::models::select`'s `key_gate_spec` test pattern) so the
    /// `decide()` branch's single pick is guaranteed to survive the MCP-specific
    /// `routing_allows`/`caps_ok`/`mcp_local_model_allowed` gates applied after it,
    /// rather than depending on the ambient bootstrap catalog + env state.
    #[test]
    fn resolve_with_rationale_populates_reason_on_decide_branch() {
        use vox_orchestrator::models::spec::PricingSource;
        use vox_orchestrator::models::{ModelRegistry, ModelSpec, ProviderType};
        // Reads the chat pin env: serialize with every pin-env writer.
        let _env = crate::chat_tools::chat::agent_loop::CHAT_MESSAGE_ENV_LOCK
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);

        let cfg = vox_orchestrator::OrchestratorConfig::for_testing();
        let groups = vox_orchestrator::AffinityGroupRegistry::new(vec![]);
        let orch = vox_orchestrator::Orchestrator::with_groups(cfg, groups);

        let spec = ModelSpec {
            id: "decide-branch-rationale-test".into(),
            canonical_slug: "decide-branch-rationale-test".into(),
            provider: "test".into(),
            provider_type: ProviderType::PopuliMesh,
            max_tokens: 32_000,
            // Not free: `best_for_internal` (the scorer's inner filter) skips free
            // models outright when `CostPreference::Performance` is in effect
            // (the default `build_selection_request` preference here), which would
            // otherwise make `decide()` fall through to `None` for this hermetic
            // single-model registry.
            cost_per_1k: 0.001,
            cost_per_1k_input: 0.001,
            cost_per_1k_output: 0.001,
            is_free: false,
            observed_cost_per_1k: None,
            // `Generalist` matches every task's strength requirement in
            // `ModelRegistry::matches_strength` — an empty vec matches none.
            strengths: vec![vox_orchestrator::models::StrengthTag::Generalist],
            capabilities: Default::default(),
            cache_creation_cost_per_1k: 0.0,
            cache_read_cost_per_1k: 0.0,
            supports_prompt_caching: false,
            // UserConfig ⇒ ModelConfidence::Confirmed ⇒ routing-eligible, and skips
            // the provider-key gate the way a locally-configured free route would.
            pricing_source: PricingSource::UserConfig,
            supported_parameters: vec![],
        };
        {
            let handle = orch.models_handle();
            let mut registry: std::sync::RwLockWriteGuard<'_, ModelRegistry> =
                vox_orchestrator::sync_lock::rw_write(&*handle);
            registry.clear();
            registry.register(spec);
        }

        let res = McpChatModelResolution {
            // Deliberately false: the cheapest-fallback branches (which don't set
            // `rationale_out`) must not be able to mask a decide()-branch failure —
            // if `decide()` doesn't resolve a model here, the test should error out
            // loudly instead of silently falling through to an unrelated branch.
            allow_cheapest_fallback: false,
            // Research is not in `VOX_LOCAL_PREFERRED_TASKS`, so this exercises the
            // general `decide()` branch rather than the vox-local-preferred shortcut.
            task_category: TaskCategory::Research,
            ..Default::default()
        };
        let mut rationale = None;
        let result = resolve_mcp_chat_model_sync_inner(
            &orch,
            "hello there",
            None,
            res,
            &mut rationale,
            &mut None,
        );
        let (model, _is_free) =
            result.expect("decide() branch should resolve the sole hermetic candidate model");
        assert_eq!(model.id, "decide-branch-rationale-test");
        assert!(
            rationale.is_some(),
            "decide() branch of the sync resolver must populate rationale_out"
        );
    }

    #[test]
    fn build_selection_request_maps_economy_to_cost_first() {
        let req = build_selection_request(
            TaskCategory::CodeGen,
            7,
            true,
            true,
            vox_orchestrator::config::CostPreference::Economy,
            vec![Capability::SupportsToolUse],
            None,
            None,
            Some(0.65),
        );
        assert_eq!(req.intent.task, TaskCategory::CodeGen);
        assert_eq!(req.intent.complexity, 7);
        assert_eq!(req.intent.axes, SelectionAxes::COST_FIRST);
        assert!(req.intent.prefer_local);
        assert!(req.intent.cacheable_workload);
        assert_eq!(req.intent.context_fill_ratio, Some(0.65));
        assert_eq!(req.required_capabilities, vec![Capability::SupportsToolUse]);
    }

    #[test]
    fn clutch_genius_maps_to_quality_first_axes() {
        // Genius clutch (15/15/70) should produce QUALITY_FIRST-like axes and
        // override the binary Performance/Economy fallback.
        let req = build_selection_request(
            TaskCategory::CodeGen,
            7,
            false,
            false,
            vox_orchestrator::config::CostPreference::Economy, // would be COST_FIRST without clutch
            vec![],
            Some(vox_orchestrator::mode::ClutchProfile::Genius),
            Some(vox_orchestrator::mode::RiskPosture::Moderate),
            None,
        );
        assert_eq!(req.intent.axes, SelectionAxes::QUALITY_FIRST);
    }

    #[test]
    fn clutch_free_maps_to_cost_first_axes() {
        // Free clutch (70/15/15) should produce COST_FIRST-like axes even when the
        // binary preference would otherwise pick BALANCED.
        let req = build_selection_request(
            TaskCategory::CodeGen,
            3,
            false,
            false,
            vox_orchestrator::config::CostPreference::Performance, // would be BALANCED without clutch
            vec![],
            Some(vox_orchestrator::mode::ClutchProfile::Free),
            Some(vox_orchestrator::mode::RiskPosture::Moderate),
            None,
        );
        assert_eq!(req.intent.axes, SelectionAxes::COST_FIRST);
    }

    #[test]
    fn low_risk_preserves_cheap_clutch_axes() {
        // RiskPosture governs grounding/Socrates/approval gates, never silently
        // overrides Free/Efficiency/Balanced clutch axes into Genius spend (`MODE-02`).
        let req = build_selection_request(
            TaskCategory::CodeGen,
            3,
            false,
            false,
            vox_orchestrator::config::CostPreference::Economy,
            vec![],
            Some(vox_orchestrator::mode::ClutchProfile::Free),
            Some(vox_orchestrator::mode::RiskPosture::Low),
            None,
        );
        assert_eq!(req.intent.axes, SelectionAxes::COST_FIRST);
        assert_eq!(
            req.clutch,
            Some(vox_orchestrator::mode::ClutchProfile::Free)
        );
        assert!(req.force_free_pool);
    }

    #[test]
    fn google_direct_selection_preserved_when_native_gemini_wire_is_active() {
        use vox_orchestrator::models::spec::PricingSource;
        use vox_orchestrator::models::{
            ModelCapabilities, ModelRegistry, ModelSpec, ModelTier, ProviderType,
        };

        let _guard = crate::chat_tools::chat::agent_loop::CHAT_MESSAGE_ENV_LOCK
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let _env = UnsetEnv::new(&[
            "VOX_ROUTE_POLICY_PROFILE",
            "VOX_INFERENCE_PRIVACY",
            "VOX_MODEL_FORCE",
            "VOX_MODEL_FORCE_CHAT",
        ]);
        vox_orchestrator::models::key_guard::set_test_key_availability(Some(vec![
            ProviderType::GoogleDirect,
            ProviderType::OpenRouter,
        ]));

        let cfg = vox_orchestrator::OrchestratorConfig::for_testing();
        let groups = vox_orchestrator::AffinityGroupRegistry::new(vec![]);
        let orch = vox_orchestrator::Orchestrator::with_groups(cfg, groups);

        let direct_gemini = ModelSpec {
            id: "direct-studio/synth-gemini-reasoning".into(),
            canonical_slug: "direct-studio/synth-gemini-reasoning".into(),
            provider: "google".into(),
            provider_type: ProviderType::GoogleDirect,
            max_tokens: 1_000_000,
            cost_per_1k: 0.007,
            cost_per_1k_input: 0.002,
            cost_per_1k_output: 0.012,
            is_free: false,
            observed_cost_per_1k: None,
            strengths: vec![vox_orchestrator::models::StrengthTag::Generalist],
            capabilities: ModelCapabilities {
                tier: ModelTier::Elite,
                supports_reasoning: true,
                max_context: 1_000_000,
                ..Default::default()
            },
            cache_creation_cost_per_1k: 0.0,
            cache_read_cost_per_1k: 0.0,
            supports_prompt_caching: true,
            pricing_source: PricingSource::UserConfig,
            supported_parameters: vec![],
        };
        let openrouter_target = ModelSpec {
            id: vox_config::gemini_route_targets_from_env().openrouter_model,
            canonical_slug: "or/fallback".into(),
            provider: "openrouter".into(),
            provider_type: ProviderType::OpenRouter,
            max_tokens: 128_000,
            cost_per_1k: 0.0005,
            cost_per_1k_input: 0.0002,
            cost_per_1k_output: 0.0008,
            is_free: false,
            observed_cost_per_1k: None,
            strengths: vec![vox_orchestrator::models::StrengthTag::Generalist],
            capabilities: ModelCapabilities {
                tier: ModelTier::Fast,
                max_context: 128_000,
                ..Default::default()
            },
            cache_creation_cost_per_1k: 0.0,
            cache_read_cost_per_1k: 0.0,
            supports_prompt_caching: false,
            pricing_source: PricingSource::UserConfig,
            supported_parameters: vec![],
        };

        {
            let handle = orch.models_handle();
            let mut registry: std::sync::RwLockWriteGuard<'_, ModelRegistry> =
                vox_orchestrator::sync_lock::rw_write(&*handle);
            registry.clear();
            registry.register(direct_gemini);
            registry.register(openrouter_target);
        }

        let (mut rationale, mut pinned) = (None, None);
        let res = resolve_mcp_chat_model_sync_inner(
            &orch,
            "architect a distributed consensus protocol",
            None,
            McpChatModelResolution {
                allow_cheapest_fallback: false,
                task_category: TaskCategory::Research,
                complexity: 8,
                clutch: Some(vox_orchestrator::mode::ClutchProfile::Genius),
                ..Default::default()
            },
            &mut rationale,
            &mut pinned,
        );
        vox_orchestrator::models::key_guard::set_test_key_availability(None);

        let (chosen, _) = res.expect("resolves GoogleDirect candidate");
        assert_eq!(chosen.provider_type, ProviderType::GoogleDirect);
        assert_eq!(chosen.id, "direct-studio/synth-gemini-reasoning");
    }

    /// Chat is what the GUI shows: on the default (cost-leaning) axes it must not resolve to a flagship
    /// while a cheaper-tier model is registered, even when the flagship is the cheapest candidate.
    /// Removes env vars for its lifetime and restores their prior values on drop. Callers hold
    /// `CHAT_MESSAGE_ENV_LOCK`, which every test that sets these variables also holds.
    struct UnsetEnv(Vec<(&'static str, Option<String>)>);

    impl UnsetEnv {
        #[allow(unsafe_code)]
        fn new(keys: &[&'static str]) -> Self {
            let prior = keys.iter().map(|k| (*k, std::env::var(k).ok())).collect();
            for k in keys {
                // SAFETY: serialized with `CHAT_MESSAGE_ENV_LOCK` (held by the caller).
                unsafe { std::env::remove_var(k) };
            }
            Self(prior)
        }
    }

    impl Drop for UnsetEnv {
        #[allow(unsafe_code)]
        fn drop(&mut self) {
            for (k, v) in &self.0 {
                // SAFETY: the same lock is still held by the caller.
                unsafe {
                    match v {
                        Some(v) => std::env::set_var(k, v),
                        None => std::env::remove_var(k),
                    }
                }
            }
        }
    }

    #[test]
    fn chat_lane_does_not_pick_a_flagship_on_default_axes() {
        use vox_orchestrator::models::spec::PricingSource;

        // The fixture models are `PopuliMesh`, a local-HTTP lane that a `restricted` route-policy profile
        // blocks. Other tests set that profile and the inference profile under
        // `CHAT_MESSAGE_ENV_LOCK`; hold it and pin those variables to unset so neither a test
        // running concurrently nor the caller's environment changes the pick.
        let _lock = crate::chat_tools::chat::agent_loop::CHAT_MESSAGE_ENV_LOCK
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let _env = UnsetEnv::new(&[
            "VOX_ROUTE_POLICY_PROFILE",
            "VOX_ROUTE_ALLOW_LOCAL_MODEL_HTTP",
            "vox_populi::inference_PROFILE",
        ]);

        use vox_orchestrator::models::{
            ModelCapabilities, ModelRegistry, ModelSpec, ModelTier, ProviderType,
        };

        let cfg = vox_orchestrator::OrchestratorConfig::for_testing();
        let groups = vox_orchestrator::AffinityGroupRegistry::new(vec![]);
        let orch = vox_orchestrator::Orchestrator::with_groups(cfg, groups);

        let mk = |id: &str, tier: ModelTier, cost: f64| ModelSpec {
            id: id.into(),
            canonical_slug: id.into(),
            provider: "test".into(),
            provider_type: ProviderType::PopuliMesh,
            max_tokens: 200_000,
            cost_per_1k: cost,
            cost_per_1k_input: cost,
            cost_per_1k_output: cost,
            is_free: false,
            observed_cost_per_1k: None,
            strengths: vec![vox_orchestrator::models::StrengthTag::Generalist],
            capabilities: ModelCapabilities {
                tier,
                ..Default::default()
            },
            cache_creation_cost_per_1k: 0.0,
            cache_read_cost_per_1k: 0.0,
            supports_prompt_caching: false,
            pricing_source: PricingSource::UserConfig,
            supported_parameters: vec![],
        };
        {
            let handle = orch.models_handle();
            let mut registry: std::sync::RwLockWriteGuard<'_, ModelRegistry> =
                vox_orchestrator::sync_lock::rw_write(&*handle);
            registry.clear();
            registry.register(mk("chat-lane-flagship", ModelTier::Elite, 0.0005));
            registry.register(mk("chat-lane-workhorse", ModelTier::Pro, 0.02));
        }
        let res = McpChatModelResolution {
            allow_cheapest_fallback: false,
            task_category: TaskCategory::Research,
            complexity: 10,
            ..Default::default()
        };
        let mut rationale = None;
        let mut pinned = None;
        let (model, _free) = resolve_mcp_chat_model_sync_inner(
            &orch,
            "explain this design",
            None,
            res,
            &mut rationale,
            &mut pinned,
        )
        .expect("a model resolves");
        assert_eq!(model.id, "chat-lane-workhorse", "picked {}", model.id);
    }

    #[test]
    fn exclude_local_http_skips_vox_local_and_selects_cloud_candidate() {
        let _guard = crate::chat_tools::chat::agent_loop::CHAT_MESSAGE_ENV_LOCK
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let _env = UnsetEnv::new(&[
            "VOX_ROUTE_POLICY_PROFILE",
            "VOX_ROUTE_ALLOW_LOCAL_MODEL_HTTP",
            "VOX_INFERENCE_PRIVACY",
            "VOX_MODEL_FORCE",
            "VOX_MODEL_FORCE_CHAT",
        ]);

        use vox_orchestrator::models::spec::PricingSource;
        use vox_orchestrator::models::{
            ModelCapabilities, ModelRegistry, ModelSpec, ModelTier, ProviderType,
        };

        let cfg = vox_orchestrator::OrchestratorConfig::for_testing();
        let groups = vox_orchestrator::AffinityGroupRegistry::new(vec![]);
        let orch = vox_orchestrator::Orchestrator::with_groups(cfg, groups);

        let mk = |id: &str, provider_type: ProviderType| ModelSpec {
            id: id.into(),
            canonical_slug: id.into(),
            provider: "test".into(),
            provider_type,
            max_tokens: 128_000,
            cost_per_1k: 0.0,
            cost_per_1k_input: 0.0,
            cost_per_1k_output: 0.0,
            is_free: true,
            observed_cost_per_1k: None,
            strengths: vec![vox_orchestrator::models::StrengthTag::Codegen],
            capabilities: ModelCapabilities {
                tier: ModelTier::Pro,
                ..Default::default()
            },
            cache_creation_cost_per_1k: 0.0,
            cache_read_cost_per_1k: 0.0,
            supports_prompt_caching: false,
            pricing_source: PricingSource::UserConfig,
            supported_parameters: vec![],
        };
        {
            let handle = orch.models_handle();
            let mut registry: std::sync::RwLockWriteGuard<'_, ModelRegistry> =
                vox_orchestrator::sync_lock::rw_write(&*handle);
            registry.clear();
            registry.register(mk("mens/local-run", ProviderType::VoxLocal));
            registry.register(mk(
                "cloud/fallback-pro",
                ProviderType::Custom("https://cloud.example".into()),
            ));
        }

        let (mut rationale, mut pinned) = (None, None);
        let (default_pick, _) = resolve_mcp_chat_model_sync_inner(
            &orch,
            "test",
            None,
            McpChatModelResolution {
                allow_cheapest_fallback: true,
                task_category: TaskCategory::CodeGen,
                ..Default::default()
            },
            &mut rationale,
            &mut pinned,
        )
        .expect("default pick resolves");
        assert_eq!(default_pick.id, "mens/local-run");

        let (cloud_pick, _) = resolve_mcp_chat_model_sync_inner(
            &orch,
            "test",
            None,
            McpChatModelResolution {
                allow_cheapest_fallback: true,
                task_category: TaskCategory::CodeGen,
                exclude_local_http: true,
                ..Default::default()
            },
            &mut rationale,
            &mut pinned,
        )
        .expect("cloud fallback resolves");
        assert_eq!(cloud_pick.id, "cloud/fallback-pro");
    }

    #[test]
    fn workspace_context_gates_vox_local_fast_path_and_excludes_mismatched_domain_loras() {
        use vox_orchestrator::mode::{
            RepoContextHints, TurnContextInput, resolve_workspace_turn_context,
        };
        use vox_orchestrator::models::spec::PricingSource;
        use vox_orchestrator::models::{ModelCapabilities, ModelRegistry, ModelSpec, ProviderType};
        let _env = crate::chat_tools::chat::agent_loop::CHAT_MESSAGE_ENV_LOCK
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let _unset = UnsetEnv::new(&[
            "VOX_ROUTE_POLICY_PROFILE",
            "VOX_ROUTE_ALLOW_LOCAL_MODEL_HTTP",
            "VOX_INFERENCE_PRIVACY",
            "VOX_MODEL_FORCE",
            "VOX_MODEL_FORCE_CHAT",
        ]);

        let cfg = vox_orchestrator::OrchestratorConfig::for_testing();
        let orch = vox_orchestrator::Orchestrator::with_groups(
            cfg,
            vox_orchestrator::AffinityGroupRegistry::new(vec![]),
        );

        let mk = |id: &str, provider: ProviderType, is_free: bool, writes_vox: bool| ModelSpec {
            id: id.into(),
            canonical_slug: id.into(),
            provider: "test".into(),
            provider_type: provider,
            max_tokens: 32_000,
            cost_per_1k: if is_free { 0.0 } else { 0.002 },
            cost_per_1k_input: if is_free { 0.0 } else { 0.002 },
            cost_per_1k_output: if is_free { 0.0 } else { 0.004 },
            is_free,
            observed_cost_per_1k: None,
            strengths: vec![
                vox_orchestrator::models::StrengthTag::Codegen,
                vox_orchestrator::models::StrengthTag::Generalist,
            ],
            capabilities: ModelCapabilities {
                max_context: 32_000,
                supports_json: true,
                writes_vox,
                ..Default::default()
            },
            cache_creation_cost_per_1k: 0.0,
            cache_read_cost_per_1k: 0.0,
            supports_prompt_caching: false,
            pricing_source: PricingSource::UserConfig,
            supported_parameters: vec![],
        };
        {
            let handle = orch.models_handle();
            let mut registry: std::sync::RwLockWriteGuard<'_, ModelRegistry> =
                vox_orchestrator::sync_lock::rw_write(&*handle);
            registry.clear();
            registry.register(mk(
                "mens/qwen3.5-9b-vox-lang",
                ProviderType::VoxLocal,
                true,
                true,
            ));
            registry.register(mk(
                "mens/qwen3.5-9b-vox-arch",
                ProviderType::VoxLocal,
                true,
                false,
            ));
            registry.register(mk(
                "mesh/polyglot-pro",
                ProviderType::PopuliMesh,
                false,
                false,
            ));
        }

        // Foreign Python turn: must NOT hit VOX_LOCAL_PREFERRED_TASKS fast-path or pick vox-lang/vox-arch!
        let py_ctx = resolve_workspace_turn_context(&TurnContextInput {
            prompt: "add pydantic schema for invoice",
            active_file: Some("api/invoice.py"),
            repo_hints: RepoContextHints {
                python_project: true,
                ..Default::default()
            },
            ..Default::default()
        });
        let py_choice = resolve_mcp_chat_model_sync_with_rationale(
            &orch,
            "add pydantic schema for invoice",
            None,
            McpChatModelResolution {
                allow_cheapest_fallback: true,
                task_category: TaskCategory::CodeGen,
                workspace_context: Some(py_ctx),
                ..Default::default()
            },
        )
        .expect("python turn resolves");
        assert_eq!(
            py_choice.model.id, "mesh/polyglot-pro",
            "foreign Python turn must skip vox-lang/vox-arch local adapters, got {}",
            py_choice.model.id
        );

        // Vox app turn: prefers mens/qwen3.5-9b-vox-lang via fast-path!
        let vox_ctx = resolve_workspace_turn_context(&TurnContextInput {
            prompt: "add actor worker",
            active_file: Some("src/main.vox"),
            repo_hints: RepoContextHints {
                vox_project: true,
                has_vox_sources: true,
                ..Default::default()
            },
            ..Default::default()
        });
        let vox_choice = resolve_mcp_chat_model_sync_with_rationale(
            &orch,
            "add actor worker",
            None,
            McpChatModelResolution {
                allow_cheapest_fallback: true,
                task_category: TaskCategory::CodeGen,
                workspace_context: Some(vox_ctx),
                ..Default::default()
            },
        )
        .expect("vox app turn resolves");
        assert_eq!(vox_choice.model.id, "mens/qwen3.5-9b-vox-lang");
    }
}
