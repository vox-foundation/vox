#![cfg_attr(test, allow(unsafe_code))] // test-only std::env::set_var (edition 2024)
//! `select()` / `decide()` — single-source-of-truth model selection.
//!
//! See [`docs/src/architecture/model-selection-2026-q2.md`](../../../../docs/src/architecture/model-selection-2026-q2.md) §8.

use crate::config::CostPreference;
use crate::models::{ModelRegistry, ModelSpec, ProviderType, TaskCategory};
use vox_config::AutoRoutingPriority;
use vox_telemetry::{SelectionDecisionEvent, TelemetryEvent};

pub use super::auto_select::{
    AutoModelSelection, select_for_free_memory, select_optimal_local_model_for_host,
};

// ─── Canonical request/response (SSOT API) ─────────────────────────────────

/// Rich model-selection request consumed by the canonical selector.
#[derive(Debug, Clone)]
pub struct ModelSelectionRequest {
    pub intent: SelectionIntent,
    pub required_capabilities: Vec<super::generated::Capability>,
    pub candidate_scope: CandidateScope,
    pub clutch: Option<vox_orchestrator_types::ClutchProfile>,
    pub force_free_pool: bool,
    pub requires_fim: bool,
    pub latency_critical: bool,
}

/// Where candidate models may be drawn from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum CandidateScope {
    #[default]
    AllProviders,
    LocalOnly,
    CloudOnly,
}

/// Decision envelope returned by the canonical selector (extends [`SelectionOutcome`]).
#[derive(Debug, Clone)]
pub struct ModelSelectionDecision {
    pub selected_model: String,
    pub provider_route: super::ModelRouteBackend,
    pub score_breakdown: ScoreBreakdown,
    pub alternatives: Vec<String>,
    pub rejection_reasons: Vec<String>,
    pub pricing_confidence: super::spec::PricingSource,
    pub discovery_state: super::autonomic::ModelConfidence,
    pub outcome: SelectionOutcome,
    pub top_candidates: Vec<super::ranking::RankedModel>,
    pub exclusions: Vec<(String, super::ranking::Exclusion)>,
}

/// Lightweight score transparency for dashboard + `vox model explain`.
#[derive(Debug, Clone)]
pub struct ScoreBreakdown {
    pub effective_axes: AutoRoutingPriority,
    pub reason: SelectionReason,
    pub capability_match_count: usize,
    pub candidate_count: usize,
    pub intelligence_score: f64,
    pub efficiency_score: f64,
    pub latency_score: f64,
    pub telemetry_quality_score: Option<f64>,
}

impl ModelSelectionRequest {
    #[must_use]
    pub fn from_intent(intent: SelectionIntent) -> Self {
        Self {
            intent,
            required_capabilities: Vec::new(),
            candidate_scope: CandidateScope::AllProviders,
            clutch: None,
            force_free_pool: false,
            requires_fim: false,
            latency_critical: false,
        }
    }

    /// Request Fill-in-the-Middle (FIM) code-completion capability (`FUNNEL-02`).
    #[must_use]
    pub fn with_fim(mut self, requires_fim: bool) -> Self {
        self.requires_fim = requires_fim;
        self
    }

    /// Prioritize ultra-low-latency inference (`FUNNEL-02`).
    #[must_use]
    pub fn with_latency_critical(mut self, latency_critical: bool) -> Self {
        self.latency_critical = latency_critical;
        self
    }

    /// Attach an explicit [`vox_orchestrator_types::ClutchProfile`] detent (`MODE-01`, `MODE-02`).
    #[must_use]
    pub fn with_clutch(mut self, clutch: Option<vox_orchestrator_types::ClutchProfile>) -> Self {
        self.clutch = clutch;
        if clutch.is_some_and(|c| {
            matches!(c, vox_orchestrator_types::ClutchProfile::Free) || c.resolve().force_free_pool
        }) {
            self.force_free_pool = true;
        }
        self
    }

    /// Explicitly enforce the `$0.00` free-model pool (`MODE-01`).
    #[must_use]
    pub fn with_force_free_pool(mut self, force_free_pool: bool) -> Self {
        self.force_free_pool = force_free_pool;
        self
    }

    /// Attach T3-style turn controls (`reasoning_effort` and `include_web_search`) by
    /// requiring the corresponding model capabilities (`VOX-ROUTER-T3-02`).
    #[must_use]
    pub fn with_t3_controls(
        mut self,
        reasoning_effort: Option<super::spec::ReasoningEffort>,
        include_web_search: bool,
    ) -> Self {
        if reasoning_effort.is_some()
            && !self
                .required_capabilities
                .contains(&super::generated::Capability::SupportsReasoning)
        {
            self.required_capabilities
                .push(super::generated::Capability::SupportsReasoning);
        }
        if include_web_search
            && !self
                .required_capabilities
                .contains(&super::generated::Capability::SupportsWebSearch)
        {
            self.required_capabilities
                .push(super::generated::Capability::SupportsWebSearch);
        }
        self
    }
}

/// Canonical selector entry point with structured decision envelope.
#[must_use]
#[inline(never)]
pub fn decide(
    request: &ModelSelectionRequest,
    registry: &ModelRegistry,
) -> Option<ModelSelectionDecision> {
    decide_with_telemetry(request, registry, true)
}

/// Canonical selector entry point with optional `SelectionDecisionEvent` emission
/// (`emit_telemetry = false` for read-only dry-run surfaces such as `vox model explain`).
#[must_use]
#[inline(never)]
pub fn decide_with_telemetry(
    request: &ModelSelectionRequest,
    registry: &ModelRegistry,
    emit_telemetry: bool,
) -> Option<ModelSelectionDecision> {
    decide_inner(request, registry, emit_telemetry, true)
}

#[must_use]
#[inline(never)]
fn decide_inner(
    request: &ModelSelectionRequest,
    registry: &ModelRegistry,
    emit_telemetry: bool,
    honor_active_policy: bool,
) -> Option<ModelSelectionDecision> {
    use std::collections::HashSet;
    use vox_orchestrator_types::ClutchProfile;

    let all = registry.list_models();
    let mut rejection_reasons: Vec<String> = Vec::new();
    let mut candidates: Vec<ModelSpec> = Vec::new();
    let privacy_local_only = crate::route_policy::inference_privacy_local_only_from_env();

    let is_free_clutch = matches!(request.clutch, Some(ClutchProfile::Free))
        || request.force_free_pool
        || request.intent.axes == SelectionAxes::FREE;
    let is_efficiency_clutch = !is_free_clutch
        && (matches!(request.clutch, Some(ClutchProfile::Efficiency))
            || request.intent.axes == SelectionAxes::EFFICIENCY);
    let is_genius_clutch = !is_free_clutch
        && !is_efficiency_clutch
        && (matches!(request.clutch, Some(ClutchProfile::Genius))
            || (!request.latency_critical && request.intent.axes.intelligence >= 50));
    let is_balanced_clutch = !is_free_clutch
        && !is_efficiency_clutch
        && !is_genius_clutch
        && matches!(request.clutch, Some(ClutchProfile::Balanced));

    for m in all {
        if !registry.operational_status(&m.id).is_routable() {
            rejection_reasons.push(format!("{} rejected: operational_status=outage", m.id));
            continue;
        }
        if m.strengths.is_empty()
            && (m.supported_parameters.iter().any(|p| p == "embedding")
                || (!m.capabilities.supports_json && m.provider_type == ProviderType::GoogleDirect))
        {
            rejection_reasons.push(format!(
                "{} rejected: non-text/embedding specialty endpoint",
                m.id
            ));
            continue;
        }
        if !scope_allows(m.provider_type.clone(), request.candidate_scope) {
            rejection_reasons.push(format!("{} rejected: outside candidate_scope", m.id));
            continue;
        }
        if is_free_clutch && !is_strictly_zero_cost(&m) {
            rejection_reasons.push(format!(
                "{} rejected: paid model excluded by Free clutch",
                m.id
            ));
            continue;
        }
        if !request
            .required_capabilities
            .iter()
            .all(|cap| m.capabilities.supports(*cap))
        {
            rejection_reasons.push(format!("{} rejected: missing required capability", m.id));
            continue;
        }
        if !supports_intent_constraints(&m, &request.intent) {
            rejection_reasons.push(format!("{} rejected: intent constraints", m.id));
            continue;
        }
        if !ModelRegistry::key_is_present_for(&m) {
            rejection_reasons.push(format!("{} rejected: missing provider key", m.id));
            continue;
        }
        if !crate::route_policy::privacy_allows_model_for_mode(&m, privacy_local_only) {
            rejection_reasons.push(format!("{} rejected: privacy mode excludes cloud", m.id));
            continue;
        }
        let conf = confidence_state_for_model(&m, registry);
        let bootstrap_curated_ok = m.pricing_source == super::spec::PricingSource::Bootstrap
            && conf == super::autonomic::ModelConfidence::Shadowed
            && registry
                .bench_evidence(&m.id)
                .and_then(super::bench_evidence::BenchEvidence::verdict)
                .is_none();
        if !is_routing_eligible(conf) && !bootstrap_curated_ok {
            rejection_reasons.push(format!(
                "{} gated: confidence_state={}",
                m.id,
                conf.as_str()
            ));
            continue;
        }
        candidates.push(m);
    }

    if candidates.is_empty() {
        // Controlled exploration fallback for unconfirmed models when explicitly enabled.
        if exploration_enabled() {
            for m in registry.list_models() {
                if !registry.operational_status(&m.id).is_routable() {
                    continue;
                }
                if !scope_allows(m.provider_type.clone(), request.candidate_scope) {
                    continue;
                }
                if is_free_clutch && !is_strictly_zero_cost(&m) {
                    continue;
                }
                if !request
                    .required_capabilities
                    .iter()
                    .all(|cap| m.capabilities.supports(*cap))
                {
                    continue;
                }
                if !supports_intent_constraints(&m, &request.intent) {
                    continue;
                }
                if !ModelRegistry::key_is_present_for(&m) {
                    continue;
                }
                if !crate::route_policy::privacy_allows_model_for_mode(&m, privacy_local_only) {
                    continue;
                }
                let conf = confidence_state_for_model(&m, registry);
                if conf == super::autonomic::ModelConfidence::Deprecated {
                    continue;
                }
                if exploration_budget_exhausted()
                    && m.pricing_source == super::spec::PricingSource::Unknown
                {
                    continue;
                }
                candidates.push(m);
            }
        }
    }

    if candidates.is_empty()
        && let Some(force) = vox_config::inference::forced_model()
        && let Some(model) = registry.get(&force)
        && registry.operational_status(&model.id).is_routable()
        && scope_allows(model.provider_type.clone(), request.candidate_scope)
        && (!is_free_clutch || is_strictly_zero_cost(&model))
        && crate::route_policy::privacy_allows_model_for_mode(&model, privacy_local_only)
    {
        candidates.push(model);
    }

    if candidates.is_empty() {
        return None;
    }

    // VOX-ROUTER-T3-01: When at least one candidate is Operational, demote Degraded models
    // out of the primary candidate pool so healthy models win; if all candidates are Degraded,
    // retain them as a graceful fallback tier.
    if candidates
        .iter()
        .any(|m| registry.operational_status(&m.id).is_operational())
    {
        let mut healthy = Vec::with_capacity(candidates.len());
        for m in candidates {
            if registry.operational_status(&m.id).is_operational() {
                healthy.push(m);
            } else {
                rejection_reasons.push(format!(
                    "{} demoted: operational_status=degraded (healthy alternatives available)",
                    m.id
                ));
            }
        }
        candidates = healthy;
    }

    // MODE-04: When `!request.intent.prefer_local`, do not let `ProviderType::VoxLocal` preempt
    // keyed cloud models unless a local VoxLocal endpoint is actually configured or reachable.
    // (`prefer_local == true` spoke/flywheel callers remain 100% untouched.)
    if !request.intent.prefer_local
        && candidates
            .iter()
            .any(|m| !is_local_provider(&m.provider_type))
        && candidates
            .iter()
            .any(|m| m.provider_type == ProviderType::VoxLocal)
        && !vox_local_endpoint_configured_or_reachable()
    {
        let mut reachable = Vec::with_capacity(candidates.len());
        for m in candidates {
            if m.provider_type == ProviderType::VoxLocal {
                rejection_reasons.push(format!(
                    "{} demoted: VoxLocal endpoint not configured/reachable (keyed cloud candidates available)",
                    m.id
                ));
            } else {
                reachable.push(m);
            }
        }
        candidates = reachable;
    }

    // FUNNEL-02: FIM & latency_critical candidate shaping with graceful fallback on tiny synthetic registries.
    if request.requires_fim && candidates.iter().any(model_supports_fim) {
        let mut fim_ready = Vec::with_capacity(candidates.len());
        for m in candidates {
            if model_supports_fim(&m) {
                fim_ready.push(m);
            } else {
                rejection_reasons.push(format!(
                    "{} demoted: does not advertise FIM support (requires_fim=true)",
                    m.id
                ));
            }
        }
        candidates = fim_ready;
    }
    if request.latency_critical
        && !matches!(request.clutch, Some(ClutchProfile::Genius))
        && !request.intent.prefer_local
        && candidates.iter().any(is_low_latency_preferred)
    {
        let mut fast = Vec::with_capacity(candidates.len());
        for m in candidates {
            if is_low_latency_preferred(&m) {
                fast.push(m);
            } else {
                rejection_reasons.push(format!(
                    "{} demoted: latency_critical prefers Fast/Groq/Cerebras/flash-lite tier",
                    m.id
                ));
            }
        }
        candidates = fast;
    }

    // Apply 4-clutch tier shaping (`MODE-01`, `MODE-02`, `MODE-03`) with graceful non-empty
    // fallback so small synthetic test registries never starve while multi-tier catalogs separate cleanly.
    let complexity = request.intent.complexity;
    if is_free_clutch && complexity >= 4 && !request.intent.prefer_local {
        let non_tiny_free = candidates
            .iter()
            .any(|m| !is_tiny_unbenchmarked_local(m, 2.0));
        if non_tiny_free {
            let mut filtered = Vec::with_capacity(candidates.len());
            for m in candidates {
                if is_tiny_unbenchmarked_local(&m, 2.0) {
                    rejection_reasons.push(format!(
                        "{} demoted: <2.0B unbenchmarked local model under Free clutch at complexity >= 4",
                        m.id
                    ));
                } else {
                    filtered.push(m);
                }
            }
            candidates = filtered;
        }
    } else if is_efficiency_clutch && !request.intent.prefer_local {
        // 1. Exclude Elite when any Fast or Pro (or non-Elite) candidate exists.
        if candidates
            .iter()
            .any(|m| m.capabilities.tier != super::ModelTier::Elite)
        {
            let mut non_elite = Vec::with_capacity(candidates.len());
            for m in candidates {
                if m.capabilities.tier == super::ModelTier::Elite {
                    rejection_reasons.push(format!(
                        "{} demoted: Elite tier excluded by Efficiency clutch",
                        m.id
                    ));
                } else {
                    non_elite.push(m);
                }
            }
            candidates = non_elite;
        }
        // 2. Exclude < 2.0B local models on complexity >= 4 when a >= 2B or cloud Fast/Pro model is eligible.
        if complexity >= 4
            && candidates.iter().any(|m| {
                (!is_local_provider(&m.provider_type)
                    && matches!(
                        m.capabilities.tier,
                        super::ModelTier::Fast | super::ModelTier::Pro | super::ModelTier::Light
                    ))
                    || (is_local_provider(&m.provider_type)
                        && m.capabilities.param_count_b.is_some_and(|b| b >= 2.0))
            })
        {
            let mut sized = Vec::with_capacity(candidates.len());
            for m in candidates {
                if is_local_provider(&m.provider_type)
                    && m.capabilities.param_count_b.is_some_and(|b| b < 2.0)
                {
                    rejection_reasons.push(format!(
                        "{} demoted: <2.0B local model excluded by Efficiency clutch at complexity >= 4",
                        m.id
                    ));
                } else {
                    sized.push(m);
                }
            }
            candidates = sized;
        }
        // 3. Prefer Fast / light-cost cloud or fast verified (>= 2B) local models over Free/Pro when present.
        let is_eff_preferred = |m: &ModelSpec| {
            (!m.is_free
                && matches!(
                    m.capabilities.tier,
                    super::ModelTier::Fast | super::ModelTier::Light
                ))
                || (is_local_provider(&m.provider_type)
                    && has_verified_quality_signal(m, registry)
                    && !m.capabilities.param_count_b.is_some_and(|b| b < 2.0))
        };
        if candidates.iter().any(is_eff_preferred) {
            candidates.retain(is_eff_preferred);
        } else if candidates
            .iter()
            .any(|m| m.capabilities.tier == super::ModelTier::Fast)
        {
            candidates.retain(|m| m.capabilities.tier == super::ModelTier::Fast);
        }
    } else if is_balanced_clutch && !request.intent.prefer_local {
        // 1. Exclude Elite when any non-Elite candidate exists.
        if candidates
            .iter()
            .any(|m| m.capabilities.tier != super::ModelTier::Elite)
        {
            let mut non_elite = Vec::with_capacity(candidates.len());
            for m in candidates {
                if m.capabilities.tier == super::ModelTier::Elite {
                    rejection_reasons.push(format!(
                        "{} demoted: Elite tier excluded by Balanced clutch",
                        m.id
                    ));
                } else {
                    non_elite.push(m);
                }
            }
            candidates = non_elite;
        }
        // 2. On complexity >= 4, prefer ModelTier::Pro (or intelligence_index >= 55.0 / gate-passed >= 9.0B local)
        // over ModelTier::Fast, Free, and < 9.0B unbenchmarked local models.
        if complexity >= 4 {
            let is_bal_preferred = |m: &ModelSpec| {
                (!m.is_free && m.capabilities.tier == super::ModelTier::Pro)
                    || (!is_local_provider(&m.provider_type)
                        && m.capabilities.tier != super::ModelTier::Elite
                        && m.capabilities
                            .intelligence_index
                            .is_some_and(|idx| idx >= 55.0))
                    || (is_local_provider(&m.provider_type)
                        && m.capabilities.param_count_b.is_some_and(|b| b >= 9.0)
                        && has_verified_quality_signal(m, registry))
            };
            if candidates.iter().any(is_bal_preferred) {
                let mut preferred = Vec::with_capacity(candidates.len());
                for m in candidates {
                    if is_bal_preferred(&m) {
                        preferred.push(m);
                    } else {
                        rejection_reasons.push(format!(
                            "{} demoted: Balanced clutch prefers Pro / verified >=9B tier at complexity >= 4",
                            m.id
                        ));
                    }
                }
                candidates = preferred;
            } else if candidates.iter().any(|m| {
                !(is_local_provider(&m.provider_type)
                    && !has_verified_quality_signal(m, registry)
                    && m.capabilities.param_count_b.is_none_or(|b| b < 9.0))
            }) {
                candidates.retain(|m| {
                    !(is_local_provider(&m.provider_type)
                        && !has_verified_quality_signal(m, registry)
                        && m.capabilities.param_count_b.is_none_or(|b| b < 9.0))
                });
            }
        } else if candidates.iter().any(|m| {
            !(is_local_provider(&m.provider_type)
                && !has_verified_quality_signal(m, registry)
                && m.capabilities.param_count_b.is_some_and(|b| b < 2.0))
        }) {
            candidates.retain(|m| {
                !(is_local_provider(&m.provider_type)
                    && !has_verified_quality_signal(m, registry)
                    && m.capabilities.param_count_b.is_some_and(|b| b < 2.0))
            });
        }
    }

    let candidate_ids: HashSet<String> = candidates.iter().map(|m| m.id.clone()).collect();
    let intent = &request.intent;
    let mut effective_axes = intent.axes.to_routing_priority(intent.prefer_local);
    if request.latency_critical {
        effective_axes.latency = effective_axes.latency.saturating_add(55).max(85);
    }
    let effective_cost_pref = if is_free_clutch || is_efficiency_clutch {
        CostPreference::Economy
    } else if is_balanced_clutch {
        CostPreference::Balanced
    } else if is_genius_clutch {
        CostPreference::Performance
    } else {
        intent.axes.to_cost_preference()
    };
    let allow_free_in_perf = intent.allow_free_in_performance_mode
        || is_free_clutch
        || candidates.iter().all(|m| m.is_free);
    let exclude_elite_in_rank = !is_genius_clutch
        && intent.axes.intelligence < 50
        && candidates
            .iter()
            .any(|m| m.capabilities.tier != super::ModelTier::Elite);

    // Build the canonical ranked candidate list under this request's axes and clutch filters.
    let scored = {
        let _axes = crate::models::scoring::AxesOverrideGuard::set(effective_axes);
        let routing_task = intent.context_fill_ratio.map(|ratio| super::RoutingTask {
            category: intent.task,
            complexity: intent.complexity,
            context_fill_ratio: Some(ratio),
            ..Default::default()
        });
        registry.rank_with_filter(
            intent.task,
            intent.complexity,
            effective_cost_pref,
            allow_free_in_perf,
            |m| {
                if !candidate_ids.contains(&m.id) {
                    if is_free_clutch && !is_strictly_zero_cost(m) {
                        Some(super::ranking::Exclusion::NotFree)
                    } else if !ModelRegistry::key_is_present_for(m) {
                        Some(super::ranking::Exclusion::NoProviderKey)
                    } else if !crate::route_policy::privacy_allows_model_for_mode(
                        m,
                        privacy_local_only,
                    ) {
                        Some(super::ranking::Exclusion::PrivacyLocalOnly)
                    } else if (is_efficiency_clutch || is_balanced_clutch || exclude_elite_in_rank)
                        && m.capabilities.tier == super::ModelTier::Elite
                    {
                        Some(super::ranking::Exclusion::FlagshipExcludedByMode)
                    } else if registry
                        .bench_evidence(&m.id)
                        .and_then(super::bench_evidence::BenchEvidence::verdict)
                        == Some(super::autonomic::ModelConfidence::Shadowed)
                    {
                        Some(super::ranking::Exclusion::FailedBenchmark)
                    } else if exploration_budget_exhausted()
                        && m.pricing_source == super::spec::PricingSource::Unknown
                    {
                        Some(super::ranking::Exclusion::ExplorationBudgetSpent)
                    } else {
                        Some(super::ranking::Exclusion::Filtered)
                    }
                } else if exclude_elite_in_rank && m.capabilities.tier == super::ModelTier::Elite {
                    Some(super::ranking::Exclusion::FlagshipExcludedByMode)
                } else {
                    None
                }
            },
            routing_task.as_ref(),
        )
    };

    let forced_override = vox_config::inference::forced_model().and_then(|force| {
        let model = registry.get(&force)?;
        if !registry.operational_status(&model.id).is_routable()
            || !scope_allows(model.provider_type.clone(), request.candidate_scope)
            || (is_free_clutch && !is_strictly_zero_cost(&model))
            || !crate::route_policy::privacy_allows_model_for_mode(&model, privacy_local_only)
        {
            return None;
        }
        Some(SelectionOutcome {
            model_id: force,
            model_spec: model,
            reason: SelectionReason::EnvOverride {
                env_var: "VOX_MODEL_FORCE",
            },
            effective_axes,
        })
    });

    // Resolve the winning SelectionOutcome:
    // 0. Ordered active policy (if installed and yields an eligible candidate).
    // 1. VOX_MODEL_FORCE strict env pin (if routable + privacy/scope-eligible).
    // 2. prefer_local local-first path (preserves 5-spoke / 8-spoke MENS flywheel ratchets 100%).
    // 3. Genius empirical scorer + premium_alias tie-breaker (no blind short-circuit!).
    // 4. General ranked scorer winner.
    let selected: SelectionOutcome = if honor_active_policy
        && let Some(policy) = super::policy::active_policy()
        && let Some(o) = super::policy::resolve_policy(
            &policy,
            intent,
            registry,
            &super::policy::PolicyContext::from_env(),
        )
        .filter(|o| candidate_ids.contains(&o.model_id))
    {
        o
    } else if let Some(forced) = forced_override {
        forced
    } else if intent.prefer_local
        && let Some(local_out) = select_local_first_in_set(intent, registry, &candidate_ids)
    {
        local_out
    } else if is_genius_clutch {
        let alias_key = crate::models::task_category_premium_key(intent.task);
        let resolved_alias: Option<(String, String)> = registry
            .premium_alias_for(alias_key)
            .map(str::to_string)
            .and_then(|raw| {
                if vox_config::is_retired_model_id(&raw) {
                    return None;
                }
                if let Some(stripped) = raw.strip_prefix('~') {
                    let family = super::family::family_key(stripped);
                    let healthy_family_ranked: Vec<&super::ranking::RankedModel> = scored
                        .ranked
                        .iter()
                        .filter(|r| {
                            !r.spec.id.starts_with('~')
                                && super::family::family_key_for_spec(&r.spec) == family
                                && super::family::endpoint_health_for_spec(&r.spec, registry)
                                    != super::family::EndpointHealth::Regressed
                        })
                        .collect();
                    if !healthy_family_ranked.is_empty() {
                        let any_proven = healthy_family_ranked.iter().any(|r| {
                            super::family::endpoint_health_for_spec(&r.spec, registry)
                                == super::family::EndpointHealth::ProvenHealthy
                        });
                        let pool: Vec<&super::ranking::RankedModel> = if any_proven {
                            healthy_family_ranked
                                .into_iter()
                                .filter(|r| {
                                    super::family::endpoint_health_for_spec(&r.spec, registry)
                                        == super::family::EndpointHealth::ProvenHealthy
                                })
                                .collect()
                        } else {
                            healthy_family_ranked
                        };
                        let max_ver = pool
                            .iter()
                            .map(|r| super::family::version_tuple_for_spec(&r.spec))
                            .max()
                            .unwrap_or_default();
                        let best_in_family = pool
                            .into_iter()
                            .filter(|r| {
                                max_ver.is_empty()
                                    || super::family::version_tuple_for_spec(&r.spec) == max_ver
                            })
                            .max_by(|a, b| registry.rank_order(a, b))?;
                        return Some((raw, best_in_family.spec.id.clone()));
                    }

                    let healthy_family_cands: Vec<&ModelSpec> = candidates
                        .iter()
                        .filter(|c| {
                            !c.id.starts_with('~')
                                && super::family::family_key_for_spec(c) == family
                                && super::family::endpoint_health_for_spec(c, registry)
                                    != super::family::EndpointHealth::Regressed
                        })
                        .collect();
                    if let Some(target) = healthy_family_cands.into_iter().max_by_key(|c| {
                        let proven = u8::from(
                            super::family::endpoint_health_for_spec(c, registry)
                                == super::family::EndpointHealth::ProvenHealthy,
                        );
                        (
                            proven,
                            super::family::version_tuple_for_spec(c),
                            c.capabilities.released_at.unwrap_or(0),
                            c.id.clone(),
                        )
                    }) && !registry.is_superseded_in_registry(target)
                    {
                        return Some((raw, target.id.clone()));
                    }
                }

                let alias_spec = registry.get(&raw)?;
                if !registry.operational_status(&alias_spec.id).is_routable()
                    || super::family::endpoint_health_for_spec(&alias_spec, registry)
                        == super::family::EndpointHealth::Regressed
                    || !scope_allows(alias_spec.provider_type.clone(), request.candidate_scope)
                    || (is_free_clutch && !is_strictly_zero_cost(&alias_spec))
                    || !request
                        .required_capabilities
                        .iter()
                        .all(|cap| alias_spec.capabilities.supports(*cap))
                    || !supports_intent_constraints(&alias_spec, intent)
                    || !ModelRegistry::key_is_present_for(&alias_spec)
                    || !crate::route_policy::privacy_allows_model_for_mode(
                        &alias_spec,
                        privacy_local_only,
                    )
                {
                    return None;
                }
                if candidate_ids.contains(&alias_spec.id) {
                    if registry.is_superseded_in_registry(&alias_spec) {
                        return None;
                    }
                    return Some((raw, alias_spec.id));
                }
                None
            });
        if !scored.ranked.is_empty() {
            let has_empirical_evidence = scored.ranked.iter().any(|r| {
                has_verified_quality_signal(&r.spec, registry)
                    || registry
                        .get_score(&r.spec.id)
                        .is_some_and(|s| s.n_calls > 0)
            });
            let alias_weight = if has_empirical_evidence { 0.08 } else { 0.35 };
            let genius_bonus = |m: &ModelSpec| -> f64 {
                let tier_bonus = match m.capabilities.tier {
                    super::ModelTier::Elite => 0.12,
                    super::ModelTier::Pro => 0.05,
                    super::ModelTier::Fast => 0.0,
                    _ => -0.05,
                };
                let reasoning_bonus = if m.capabilities.supports_reasoning {
                    0.05
                } else {
                    0.0
                };
                let alias_bonus = if resolved_alias
                    .as_ref()
                    .is_some_and(|(_, target_id)| target_id == &m.id)
                {
                    alias_weight
                } else {
                    0.0
                };
                tier_bonus + reasoning_bonus + alias_bonus
            };
            let best = scored
                .ranked
                .iter()
                .max_by(|a, b| {
                    let sa = a.parts.total + genius_bonus(&a.spec);
                    let sb = b.parts.total + genius_bonus(&b.spec);
                    sa.total_cmp(&sb).then_with(|| registry.rank_order(a, b))
                })
                .expect("non-empty scored.ranked");
            let reason = if let Some((ref raw_alias, ref target_id)) = resolved_alias
                && target_id == &best.spec.id
            {
                SelectionReason::PremiumAlias {
                    task: intent.task,
                    alias_model_id: raw_alias.clone(),
                }
            } else {
                SelectionReason::Scored
            };
            SelectionOutcome {
                model_id: best.spec.id.clone(),
                model_spec: best.spec.clone(),
                reason,
                effective_axes,
            }
        } else if let Some((raw_alias, target_id)) = resolved_alias
            && let Some(model) = registry.get(&target_id)
        {
            SelectionOutcome {
                model_id: model.id.clone(),
                model_spec: model,
                reason: SelectionReason::PremiumAlias {
                    task: intent.task,
                    alias_model_id: raw_alias,
                },
                effective_axes,
            }
        } else {
            let model = candidates.first()?.clone();
            SelectionOutcome {
                model_id: model.id.clone(),
                model_spec: model,
                reason: SelectionReason::Scored,
                effective_axes,
            }
        }
    } else if let Some(first) = scored.ranked.first() {
        SelectionOutcome {
            model_id: first.spec.id.clone(),
            model_spec: first.spec.clone(),
            reason: SelectionReason::Scored,
            effective_axes,
        }
    } else {
        // Fallback when strength tags excluded every candidate in `scored`: pick best remaining candidate,
        // preferring non-regressed endpoints and deterministic lexicographical ID tie-breaking.
        let _axes = crate::models::scoring::AxesOverrideGuard::set(effective_axes);
        let model = candidates.iter().cloned().max_by(|a, b| {
            let ha = u8::from(
                super::family::endpoint_health_for_spec(a, registry)
                    != super::family::EndpointHealth::Regressed,
            );
            let hb = u8::from(
                super::family::endpoint_health_for_spec(b, registry)
                    != super::family::EndpointHealth::Regressed,
            );
            let sa = super::scoring::auto_score_model(
                a,
                intent.complexity,
                false,
                intent.context_fill_ratio,
                effective_cost_pref,
                None,
                registry.scoreboard_snapshot().get(&a.id),
            );
            let sb = super::scoring::auto_score_model(
                b,
                intent.complexity,
                false,
                intent.context_fill_ratio,
                effective_cost_pref,
                None,
                registry.scoreboard_snapshot().get(&b.id),
            );
            ha.cmp(&hb)
                .then_with(|| sa.total_cmp(&sb))
                .then_with(|| b.id.cmp(&a.id))
        })?;
        SelectionOutcome {
            model_id: model.id.clone(),
            model_spec: model,
            reason: SelectionReason::Scored,
            effective_axes,
        }
    };

    if emit_telemetry {
        emit_decision_event(intent, &selected);
    }

    let alternatives: Vec<String> = scored
        .ranked
        .iter()
        .filter(|r| r.spec.id != selected.model_id)
        .take(5)
        .map(|r| r.spec.id.clone())
        .collect();

    let cap_match = request
        .required_capabilities
        .iter()
        .filter(|cap| selected.model_spec.capabilities.supports(**cap))
        .count();

    // Assemble top candidates (up to 10), ensuring selected is at index 0 with computed ScoreParts.
    let mut top_candidates: Vec<super::ranking::RankedModel> = Vec::with_capacity(10);
    if let Some(pos) = scored
        .ranked
        .iter()
        .position(|r| r.spec.id == selected.model_id)
    {
        top_candidates.push(scored.ranked[pos].clone());
        for (i, r) in scored.ranked.iter().enumerate() {
            if i != pos && top_candidates.len() < 10 {
                top_candidates.push(r.clone());
            }
        }
    } else {
        let parts = super::scoring::auto_score_parts(
            &selected.model_spec,
            intent.complexity,
            false,
            intent.context_fill_ratio,
            effective_cost_pref,
            registry.credit_budget_hints().as_deref(),
            registry
                .score_for_task(&selected.model_id, intent.task)
                .or_else(|| registry.scoreboard_snapshot().get(&selected.model_id)),
        );
        top_candidates.push(super::ranking::RankedModel {
            spec: selected.model_spec.clone(),
            parts,
        });
        for r in &scored.ranked {
            if top_candidates.len() >= 10 {
                break;
            }
            if r.spec.id != selected.model_id {
                top_candidates.push(r.clone());
            }
        }
    }

    Some(ModelSelectionDecision {
        selected_model: selected.model_id.clone(),
        provider_route: super::route_backend_for_model(&selected.model_spec),
        score_breakdown: ScoreBreakdown {
            effective_axes: selected.effective_axes,
            reason: selected.reason.clone(),
            capability_match_count: cap_match,
            candidate_count: candidates.len(),
            intelligence_score: super::scoring::quality_score(&selected.model_spec),
            efficiency_score: super::scoring::efficiency_score(&selected.model_spec),
            latency_score: super::scoring::latency_score(&selected.model_spec),
            telemetry_quality_score: registry
                .scoreboard_snapshot()
                .get(&selected.model_id)
                .map(|s| s.quality_score),
        },
        alternatives,
        rejection_reasons,
        pricing_confidence: selected.model_spec.pricing_source.clone(),
        discovery_state: confidence_state_for_model(&selected.model_spec, registry),
        outcome: selected,
        top_candidates,
        exclusions: scored.excluded,
    })
}

fn is_local_provider(provider_type: &ProviderType) -> bool {
    matches!(
        provider_type,
        ProviderType::Ollama
            | ProviderType::VoxLocal
            | ProviderType::OmlxLocal
            | ProviderType::PopuliMesh
    )
}

fn model_supports_fim(m: &ModelSpec) -> bool {
    let p = m.provider.to_ascii_lowercase();
    let id = m.id.to_ascii_lowercase();
    let slug = m.canonical_slug.to_ascii_lowercase();
    matches!(
        m.provider_type,
        ProviderType::Mistral | ProviderType::DeepSeek
    ) || p == "mistral"
        || p == "deepseek"
        || id.contains("codestral")
        || slug.contains("codestral")
        || id.contains("deepseek")
        || slug.contains("deepseek")
        || (id.contains("qwen") && id.contains("coder"))
        || (slug.contains("qwen") && slug.contains("coder"))
        || m.supported_parameters
            .iter()
            .any(|s| s.eq_ignore_ascii_case("fim"))
}

fn is_low_latency_preferred(m: &ModelSpec) -> bool {
    let id = m.id.to_ascii_lowercase();
    matches!(
        m.capabilities.tier,
        super::ModelTier::Fast | super::ModelTier::Light
    ) || matches!(m.provider_type, ProviderType::Groq | ProviderType::Cerebras)
        || id.contains("flash-lite")
        || id.contains("flash_lite")
        || id.contains("groq")
        || id.contains("cerebras")
        || m.capabilities.latency_p50_ms.is_some_and(|ms| ms <= 600)
}

fn is_strictly_zero_cost(m: &ModelSpec) -> bool {
    m.is_free && m.cost_per_1k <= 0.0 && m.cost_per_1k_input <= 0.0 && m.cost_per_1k_output <= 0.0
}

fn has_verified_quality_signal(m: &ModelSpec, registry: &ModelRegistry) -> bool {
    m.capabilities.intelligence_index.is_some()
        || matches!(
            m.capabilities.quality_prior.as_ref().map(|p| &p.source),
            Some(
                super::spec::QualitySource::Measured { .. }
                    | super::spec::QualitySource::Benchmark { .. }
            )
        )
        || registry
            .bench_evidence(&m.id)
            .and_then(super::bench_evidence::BenchEvidence::verdict)
            == Some(super::autonomic::ModelConfidence::Confirmed)
}

fn is_tiny_unbenchmarked_local(m: &ModelSpec, cutoff_b: f32) -> bool {
    is_local_provider(&m.provider_type)
        && m.capabilities.param_count_b.is_some_and(|b| b < cutoff_b)
        && m.capabilities.intelligence_index.is_none()
        && !matches!(
            m.capabilities.quality_prior.as_ref().map(|p| &p.source),
            Some(
                super::spec::QualitySource::Measured { .. }
                    | super::spec::QualitySource::Benchmark { .. }
            )
        )
}

#[cfg(test)]
thread_local! {
    static TEST_VOX_LOCAL_REACHABLE_OVERRIDE: std::cell::RefCell<Option<bool>> =
        const { std::cell::RefCell::new(None) };
}

#[cfg(test)]
fn set_test_vox_local_reachable(reachable: Option<bool>) {
    TEST_VOX_LOCAL_REACHABLE_OVERRIDE.with(|c| *c.borrow_mut() = reachable);
}

fn parse_loopback_socket_addr(url: &str) -> Option<std::net::SocketAddr> {
    let stripped = url
        .trim()
        .strip_prefix("http://")
        .or_else(|| url.trim().strip_prefix("https://"))
        .unwrap_or(url.trim());
    let host_port = stripped.split('/').next()?.trim();
    if let Ok(addr) = host_port.parse::<std::net::SocketAddr>() {
        return Some(addr);
    }
    let (host, port_str) = host_port.rsplit_once(':')?;
    let port: u16 = port_str.parse().ok()?;
    if host.eq_ignore_ascii_case("localhost") {
        Some(std::net::SocketAddr::from(([127, 0, 0, 1], port)))
    } else {
        let ip: std::net::IpAddr = host.trim_matches(['[', ']']).parse().ok()?;
        Some(std::net::SocketAddr::new(ip, port))
    }
}

fn vox_local_endpoint_configured_or_reachable() -> bool {
    #[cfg(test)]
    if let Some(overridden) = TEST_VOX_LOCAL_REACHABLE_OVERRIDE.with(|c| *c.borrow()) {
        return overridden;
    }

    // drift-allow(timeout-literal): 15ms loopback TCP reachability probe per MODE-04 spec
    let timeout = std::time::Duration::from_millis(15);
    let explicit_url = std::env::var("VOX_LOCAL_ENDPOINT")
        .ok()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .or_else(|| {
            vox_secrets::resolve_secret(
                vox_secrets::SecretId::VoxOrchestratorPopuliInferenceBaseUrl,
            )
            .expose()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_string)
        });

    // Fast lock-free path: when no explicit VOX_LOCAL_ENDPOINT override is set, consult the 30s
    // out-of-band health cache first so warm `decide()` calls perform zero socket I/O.
    if explicit_url.is_none()
        && let Some(cached) =
            vox_config::inference::cached_vox_local_health_snapshot(vox_config::timeouts::D_30S)
    {
        return cached.is_some();
    }

    if let Some(url) = explicit_url {
        return match parse_loopback_socket_addr(&url) {
            Some(addr) if addr.ip().is_loopback() => {
                let ok = std::net::TcpStream::connect_timeout(&addr, timeout).is_ok();
                vox_config::inference::record_vox_local_health_snapshot(ok.then_some(url));
                ok
            }
            // Explicit non-loopback endpoint (e.g. remote host/container) configured by operator:
            // trust configuration without blocking `decide()` on external TCP I/O.
            _ => true,
        };
    }

    // When cold and no explicit VOX_LOCAL_ENDPOINT is configured, probe only the dedicated
    // `vox mens serve` conflict-free port (:11435) once and cache for 30s so an ambient Ollama
    // daemon on :11434 cannot masquerade as a live VoxLocal server and subsequent `decide()` calls do 0 I/O.
    let ok = parse_loopback_socket_addr(vox_config::VOX_LOCAL_ENDPOINT_OLLAMA_CONFLICT_ALT)
        .filter(|addr| addr.ip().is_loopback())
        .is_some_and(|addr| std::net::TcpStream::connect_timeout(&addr, timeout).is_ok());
    vox_config::inference::record_vox_local_health_snapshot(
        ok.then(|| vox_config::VOX_LOCAL_ENDPOINT_OLLAMA_CONFLICT_ALT.to_string()),
    );
    ok
}

fn select_local_first_in_set(
    intent: &SelectionIntent,
    registry: &ModelRegistry,
    allowed_ids: &std::collections::HashSet<String>,
) -> Option<SelectionOutcome> {
    let effective_axes = intent.axes.to_routing_priority(true);
    let model = registry
        .list_models()
        .into_iter()
        .filter(|m| allowed_ids.contains(&m.id))
        .filter(|m| is_local_provider(&m.provider_type))
        .filter(|m| registry.operational_status(&m.id).is_routable())
        .filter(|m| supports_intent_constraints(m, intent))
        .max_by(|a, b| {
            let ha = u8::from(
                super::family::endpoint_health_for_spec(a, registry)
                    != super::family::EndpointHealth::Regressed,
            );
            let hb = u8::from(
                super::family::endpoint_health_for_spec(b, registry)
                    != super::family::EndpointHealth::Regressed,
            );
            ha.cmp(&hb)
                .then_with(|| score_for_intent(a, intent).total_cmp(&score_for_intent(b, intent)))
                .then_with(|| b.id.cmp(&a.id))
        })?;
    Some(SelectionOutcome {
        model_id: model.id.clone(),
        model_spec: model,
        reason: SelectionReason::LocalOnly,
        effective_axes,
    })
}

fn is_local_provider(provider_type: &ProviderType) -> bool {
    matches!(
        provider_type,
        ProviderType::Ollama
            | ProviderType::VoxLocal
            | ProviderType::OmlxLocal
            | ProviderType::PopuliMesh
    )
}

fn model_supports_fim(m: &ModelSpec) -> bool {
    let p = m.provider.to_ascii_lowercase();
    let id = m.id.to_ascii_lowercase();
    let slug = m.canonical_slug.to_ascii_lowercase();
    matches!(
        m.provider_type,
        ProviderType::Mistral | ProviderType::DeepSeek
    ) || p == "mistral"
        || p == "deepseek"
        || id.contains("codestral")
        || slug.contains("codestral")
        || id.contains("deepseek")
        || slug.contains("deepseek")
        || (id.contains("qwen") && id.contains("coder"))
        || (slug.contains("qwen") && slug.contains("coder"))
        || m.supported_parameters
            .iter()
            .any(|s| s.eq_ignore_ascii_case("fim"))
}

fn is_low_latency_preferred(m: &ModelSpec) -> bool {
    let id = m.id.to_ascii_lowercase();
    matches!(
        m.capabilities.tier,
        super::ModelTier::Fast | super::ModelTier::Light
    ) || matches!(m.provider_type, ProviderType::Groq | ProviderType::Cerebras)
        || id.contains("flash-lite")
        || id.contains("flash_lite")
        || id.contains("groq")
        || id.contains("cerebras")
        || m.capabilities.latency_p50_ms.is_some_and(|ms| ms <= 600)
}

fn is_strictly_zero_cost(m: &ModelSpec) -> bool {
    m.is_free && m.cost_per_1k <= 0.0 && m.cost_per_1k_input <= 0.0 && m.cost_per_1k_output <= 0.0
}

fn has_verified_quality_signal(m: &ModelSpec, registry: &ModelRegistry) -> bool {
    m.capabilities.intelligence_index.is_some()
        || matches!(
            m.capabilities.quality_prior.as_ref().map(|p| &p.source),
            Some(
                super::spec::QualitySource::Measured { .. }
                    | super::spec::QualitySource::Benchmark { .. }
            )
        )
        || registry
            .bench_evidence(&m.id)
            .and_then(super::bench_evidence::BenchEvidence::verdict)
            == Some(super::autonomic::ModelConfidence::Confirmed)
}

fn is_tiny_unbenchmarked_local(m: &ModelSpec, cutoff_b: f32) -> bool {
    is_local_provider(&m.provider_type)
        && m.capabilities.param_count_b.is_some_and(|b| b < cutoff_b)
        && m.capabilities.intelligence_index.is_none()
        && !matches!(
            m.capabilities.quality_prior.as_ref().map(|p| &p.source),
            Some(
                super::spec::QualitySource::Measured { .. }
                    | super::spec::QualitySource::Benchmark { .. }
            )
        )
}

#[cfg(test)]
thread_local! {
    static TEST_VOX_LOCAL_REACHABLE_OVERRIDE: std::cell::RefCell<Option<bool>> =
        const { std::cell::RefCell::new(None) };
}

#[cfg(test)]
fn set_test_vox_local_reachable(reachable: Option<bool>) {
    TEST_VOX_LOCAL_REACHABLE_OVERRIDE.with(|c| *c.borrow_mut() = reachable);
}

fn parse_loopback_socket_addr(url: &str) -> Option<std::net::SocketAddr> {
    let stripped = url
        .trim()
        .strip_prefix("http://")
        .or_else(|| url.trim().strip_prefix("https://"))
        .unwrap_or(url.trim());
    let host_port = stripped.split('/').next()?.trim();
    if let Ok(addr) = host_port.parse::<std::net::SocketAddr>() {
        return Some(addr);
    }
    let (host, port_str) = host_port.rsplit_once(':')?;
    let port: u16 = port_str.parse().ok()?;
    if host.eq_ignore_ascii_case("localhost") {
        Some(std::net::SocketAddr::from(([127, 0, 0, 1], port)))
    } else {
        let ip: std::net::IpAddr = host.trim_matches(['[', ']']).parse().ok()?;
        Some(std::net::SocketAddr::new(ip, port))
    }
}

fn vox_local_endpoint_configured_or_reachable() -> bool {
    #[cfg(test)]
    if let Some(overridden) = TEST_VOX_LOCAL_REACHABLE_OVERRIDE.with(|c| *c.borrow()) {
        return overridden;
    }

    // drift-allow(timeout-literal): 15ms loopback TCP reachability probe per MODE-04 spec
    let timeout = std::time::Duration::from_millis(15);
    let explicit_url = std::env::var("VOX_LOCAL_ENDPOINT")
        .ok()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .or_else(|| {
            vox_secrets::resolve_secret(
                vox_secrets::SecretId::VoxOrchestratorPopuliInferenceBaseUrl,
            )
            .expose()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_string)
        });

    // Fast lock-free path: when no explicit VOX_LOCAL_ENDPOINT override is set, consult the 30s
    // out-of-band health cache first so warm `decide()` calls perform zero socket I/O.
    if explicit_url.is_none()
        && let Some(cached) =
            vox_config::inference::cached_vox_local_health_snapshot(vox_config::timeouts::D_30S)
    {
        return cached.is_some();
    }

    if let Some(url) = explicit_url {
        return match parse_loopback_socket_addr(&url) {
            Some(addr) if addr.ip().is_loopback() => {
                let ok = std::net::TcpStream::connect_timeout(&addr, timeout).is_ok();
                vox_config::inference::record_vox_local_health_snapshot(ok.then_some(url));
                ok
            }
            // Explicit non-loopback endpoint (e.g. remote host/container) configured by operator:
            // trust configuration without blocking `decide()` on external TCP I/O.
            _ => true,
        };
    }

    // When cold and no explicit VOX_LOCAL_ENDPOINT is configured, probe only the dedicated
    // `vox mens serve` conflict-free port (:11435) once and cache for 30s so an ambient Ollama
    // daemon on :11434 cannot masquerade as a live VoxLocal server and subsequent `decide()` calls do 0 I/O.
    let ok = parse_loopback_socket_addr(vox_config::VOX_LOCAL_ENDPOINT_OLLAMA_CONFLICT_ALT)
        .filter(|addr| addr.ip().is_loopback())
        .is_some_and(|addr| std::net::TcpStream::connect_timeout(&addr, timeout).is_ok());
    vox_config::inference::record_vox_local_health_snapshot(
        ok.then(|| vox_config::VOX_LOCAL_ENDPOINT_OLLAMA_CONFLICT_ALT.to_string()),
    );
    ok
}

fn select_local_first_in_set(
    intent: &SelectionIntent,
    registry: &ModelRegistry,
    allowed_ids: &std::collections::HashSet<String>,
) -> Option<SelectionOutcome> {
    let effective_axes = intent.axes.to_routing_priority(true);
    let model = registry
        .list_models()
        .into_iter()
        .filter(|m| allowed_ids.contains(&m.id))
        .filter(|m| is_local_provider(&m.provider_type))
        .filter(|m| registry.operational_status(&m.id).is_routable())
        .filter(|m| supports_intent_constraints(m, intent))
        .max_by(|a, b| {
            let ha = u8::from(
                super::family::endpoint_health_for_spec(a, registry)
                    != super::family::EndpointHealth::Regressed,
            );
            let hb = u8::from(
                super::family::endpoint_health_for_spec(b, registry)
                    != super::family::EndpointHealth::Regressed,
            );
            ha.cmp(&hb)
                .then_with(|| score_for_intent(a, intent).total_cmp(&score_for_intent(b, intent)))
                .then_with(|| b.id.cmp(&a.id))
        })?;
    Some(SelectionOutcome {
        model_id: model.id.clone(),
        model_spec: model,
        reason: SelectionReason::LocalOnly,
        effective_axes,
    })
}

fn scope_allows(provider_type: ProviderType, scope: CandidateScope) -> bool {
    match scope {
        CandidateScope::AllProviders => true,
        CandidateScope::LocalOnly => is_local_provider(&provider_type),
        CandidateScope::CloudOnly => !is_local_provider(&provider_type),
    }
}

fn confidence_state_for_model(
    m: &ModelSpec,
    registry: &ModelRegistry,
) -> super::autonomic::ModelConfidence {
    if registry.operational_status(&m.id) == super::spec::ModelOperationalStatus::Outage {
        return super::autonomic::ModelConfidence::Deprecated;
    }
    if vox_config::is_retired_model_id(&m.id)
        || (!m.canonical_slug.is_empty() && vox_config::is_retired_model_id(&m.canonical_slug))
    {
        return super::autonomic::ModelConfidence::Deprecated;
    }
    super::discovery_pipeline::resolve_eligibility_from_evidence(
        m,
        registry.get_score(&m.id),
        registry.bench_evidence(&m.id),
    )
}

impl ModelRegistry {
    /// The routing confidence `decide()` gates on for `m` (retired → deprecated, then
    /// benchmark, external index, scoreboard, and pricing evidence).
    #[must_use]
    pub fn routing_confidence(&self, m: &ModelSpec) -> super::autonomic::ModelConfidence {
        confidence_state_for_model(m, self)
    }
}

fn exploration_enabled() -> bool {
    std::env::var("VOX_ROUTING_ENABLE_EXPLORATION")
        .map(|v| v == "1" || v.eq_ignore_ascii_case("true"))
        .unwrap_or(false)
}

fn exploration_budget_exhausted() -> bool {
    std::env::var("VOX_EXPLORATION_BUDGET_EXHAUSTED")
        .map(|v| v == "1" || v.eq_ignore_ascii_case("true"))
        .unwrap_or(false)
}

fn is_routing_eligible(conf: super::autonomic::ModelConfidence) -> bool {
    conf.eligible_for_routing()
}

// ─── User-facing axes ──────────────────────────────────────────────────────

/// Three-axis user-facing model-selection knob (0-100 per axis), projected onto [`AutoRoutingPriority`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SelectionAxes {
    /// 0 = cost is no concern; 100 = absolutely cheapest. Maps to `efficiency`.
    pub cost: u8,
    /// 0 = latency doesn't matter; 100 = fastest. Maps to `latency`.
    pub responsiveness: u8,
    /// 0 = any model is fine; 100 = highest capability. Maps to `precision`.
    pub intelligence: u8,
}

impl SelectionAxes {
    /// **Free**: 85 / 10 / 5. Zero-spend pool (`$0.00` models only).
    pub const FREE: Self = Self {
        cost: 85,
        responsiveness: 10,
        intelligence: 5,
    };

    /// **Efficiency**: 55 / 30 / 15. Fast, low-cost cloud / verified local models.
    pub const EFFICIENCY: Self = Self {
        cost: 55,
        responsiveness: 30,
        intelligence: 15,
    };

    /// **Cost-first**: 70 / 15 / 15. Use for classifiers, CI lints, NLI checks.
    pub const COST_FIRST: Self = Self {
        cost: 70,
        responsiveness: 15,
        intelligence: 15,
    };

    /// **Balanced**: 33 / 33 / 34. Default for most callers.
    pub const BALANCED: Self = Self {
        cost: 33,
        responsiveness: 33,
        intelligence: 34,
    };

    /// **Quality-first**: 15 / 15 / 70. Use for code review, security audit,
    /// debugging, research, planning.
    pub const QUALITY_FIRST: Self = Self {
        cost: 15,
        responsiveness: 15,
        intelligence: 70,
    };

    /// **Fast**: 15 / 70 / 15. Use for IDE autocomplete, ghost-text inference,
    /// any user-facing typed-feedback loop.
    pub const FAST: Self = Self {
        cost: 15,
        responsiveness: 70,
        intelligence: 15,
    };

    /// Parse `cost:N,responsiveness:N,intelligence:N` from `VOX_MODEL_AXES` (defaults to [`SelectionAxes::BALANCED`]).
    #[must_use]
    pub fn from_env() -> Self {
        let Ok(raw) = std::env::var("VOX_MODEL_AXES") else {
            return Self::default();
        };
        let mut out = Self::default();
        for part in raw.split(',') {
            let mut it = part.splitn(2, ':');
            let key = it.next().unwrap_or("").trim().to_ascii_lowercase();
            let val = it.next().unwrap_or("").trim();
            let Ok(parsed) = val.parse::<u8>() else {
                continue;
            };
            match key.as_str() {
                "cost" | "efficiency" => out.cost = parsed,
                "responsiveness" | "latency" | "speed" => out.responsiveness = parsed,
                "intelligence" | "precision" | "quality" => out.intelligence = parsed,
                _ => {}
            }
        }
        out
    }

    /// Project the 3-axis user knob onto the 6-axis [`AutoRoutingPriority`] consumed by `auto_score_model`.
    #[must_use]
    pub fn to_routing_priority(self, prefer_local: bool) -> AutoRoutingPriority {
        AutoRoutingPriority {
            efficiency: self.cost,
            precision: self.intelligence,
            latency: self.responsiveness,
            availability: 20,
            balance: 5,
            mobile: if prefer_local { 70 } else { 0 },
        }
    }

    /// Derive a 3-way [`CostPreference`] (`Economy` / `Balanced` / `Performance`)
    /// from the 3-axis knob (`MODE-02`).
    #[must_use]
    pub fn to_cost_preference(self) -> CostPreference {
        if (25..=45).contains(&self.cost) && (25..=48).contains(&self.intelligence) {
            CostPreference::Balanced
        } else if self.cost as u16
            > (self.intelligence as u16).saturating_add(self.responsiveness as u16)
            || (self.cost > self.intelligence && self.cost >= 45)
        {
            CostPreference::Economy
        } else {
            CostPreference::Performance
        }
    }
}

impl Default for SelectionAxes {
    fn default() -> Self {
        Self::BALANCED
    }
}

// ─── Intent ─────────────────────────────────────────────────────────────────

/// Describes what the caller is trying to do for [`decide`] / [`select`].
#[derive(Debug, Clone)]
pub struct SelectionIntent {
    pub task: TaskCategory,
    pub axes: SelectionAxes,
    /// 1-10 complexity bias for `models::scoring::auto_score_model`.
    pub complexity: u8,
    /// Minimum required context window size, if constrained.
    pub context_size_hint: Option<usize>,
    /// Free-form caller identifier for telemetry and routing diagnostics.
    pub caller_hint: Option<&'static str>,
    /// True if the caller prefers local-only models.
    pub prefer_local: bool,
    /// Hard ceiling on per-call USD cost (`None` = unconstrained).
    pub max_cost_usd_per_call: Option<f64>,
    /// True for multi-turn or repeated-prompt workloads favoring KV caching.
    pub cacheable_workload: bool,
    /// Allows free-tier (`is_free`) models to compete under `CostPreference::Performance`.
    pub allow_free_in_performance_mode: bool,
    /// Optional context fill ratio (`0.0..=1.0`) for cache-aware efficiency scoring.
    pub context_fill_ratio: Option<f32>,
    /// A `supported_parameters` registry key that earns a score bonus (soft, never a filter).
    /// Callers needing a hard requirement check the selected spec themselves.
    pub required_param: Option<&'static str>,
}

impl SelectionIntent {
    /// Build an intent with sensible defaults for the given task.
    #[must_use]
    pub fn for_task(task: TaskCategory) -> Self {
        Self {
            task,
            axes: SelectionAxes::default(),
            complexity: 5,
            context_size_hint: None,
            caller_hint: None,
            prefer_local: false,
            max_cost_usd_per_call: None,
            cacheable_workload: false,
            allow_free_in_performance_mode: false,
            context_fill_ratio: None,
            required_param: None,
        }
    }

    /// Pre-baked intent for the `vox repair` 3-attempt LLM loop.
    #[must_use]
    pub fn repair_loop() -> Self {
        Self {
            caller_hint: Some("repair-loop"),
            cacheable_workload: true,
            ..Self::for_task(TaskCategory::CodeGen)
        }
    }

    /// Pre-baked intent for research / planning / claim stages.
    #[must_use]
    pub fn research() -> Self {
        Self {
            axes: SelectionAxes::QUALITY_FIRST,
            complexity: 7,
            caller_hint: Some("research"),
            allow_free_in_performance_mode: vox_config::inference::research_prefer_free_tier(),
            ..Self::for_task(TaskCategory::Research)
        }
    }

    /// Pre-baked intent for code review / judge stages.
    #[must_use]
    pub fn review() -> Self {
        Self {
            axes: SelectionAxes::QUALITY_FIRST,
            complexity: 6,
            caller_hint: Some("review"),
            cacheable_workload: true,
            ..Self::for_task(TaskCategory::Review)
        }
    }

    /// Pre-baked intent for NLI / verifier / classifier stages (cheapest tier).
    #[must_use]
    pub fn nli_classifier() -> Self {
        Self {
            axes: SelectionAxes::COST_FIRST,
            complexity: 2,
            caller_hint: Some("nli-classifier"),
            prefer_local: true,
            max_cost_usd_per_call: Some(0.01),
            ..Self::for_task(TaskCategory::Parsing)
        }
    }

    /// Pre-baked intent for snippet triage / relevance ranking in deep research.
    #[must_use]
    pub fn snippet_triage() -> Self {
        Self {
            axes: SelectionAxes::FAST,
            complexity: 2,
            caller_hint: Some("snippet-triage"),
            prefer_local: true,
            max_cost_usd_per_call: Some(0.005),
            ..Self::for_task(TaskCategory::Parsing)
        }
    }

    /// Pre-baked intent for claim extraction in deep research.
    #[must_use]
    pub fn claim_extraction() -> Self {
        Self {
            axes: SelectionAxes::FAST,
            complexity: 3,
            caller_hint: Some("claim-extraction"),
            prefer_local: true,
            max_cost_usd_per_call: Some(0.01),
            ..Self::for_task(TaskCategory::Parsing)
        }
    }

    /// Pre-baked intent for IDE autocomplete / ghost-text (fastest tier).
    #[must_use]
    pub fn ide_autocomplete() -> Self {
        Self {
            axes: SelectionAxes::FAST,
            complexity: 3,
            caller_hint: Some("ide-autocomplete"),
            prefer_local: true,
            ..Self::for_task(TaskCategory::CodeGen)
        }
    }

    /// Pre-baked intent for plan-mode / multi-step planning.
    #[must_use]
    pub fn plan_mode() -> Self {
        Self {
            axes: SelectionAxes::QUALITY_FIRST,
            complexity: 8,
            caller_hint: Some("plan-mode"),
            ..Self::for_task(TaskCategory::Planning)
        }
    }

    /// Pre-baked intent for automatic Mermaid diagram syntax repair (`MERMAID-03`).
    #[must_use]
    pub fn mermaid_repair() -> Self {
        Self {
            axes: SelectionAxes::FAST,
            complexity: 2,
            caller_hint: Some("mermaid-repair"),
            prefer_local: true,
            max_cost_usd_per_call: Some(0.005),
            cacheable_workload: true,
            allow_free_in_performance_mode: true,
            ..Self::for_task(TaskCategory::Parsing)
        }
    }

    /// Pre-baked intent for context-compaction summarization (`COMPACT-06`).
    #[must_use]
    pub fn context_condense() -> Self {
        Self {
            axes: SelectionAxes::FAST,
            complexity: 3,
            caller_hint: Some("context_condense"),
            prefer_local: true,
            max_cost_usd_per_call: Some(0.01),
            ..Self::for_task(TaskCategory::Parsing)
        }
    }
}

// ─── Outcome ────────────────────────────────────────────────────────────────

/// Result of [`select`]: the chosen model + transparency about why.
#[derive(Debug, Clone)]
pub struct SelectionOutcome {
    pub model_id: String,
    pub model_spec: ModelSpec,
    pub reason: SelectionReason,
    pub effective_axes: AutoRoutingPriority,
}

/// Why [`decide`] / [`select`] returned the model it did.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SelectionReason {
    /// Contract `premium_alias` pin selected for high-intelligence / Genius routing.
    PremiumAlias {
        task: TaskCategory,
        alias_model_id: String,
    },
    /// Highest-ranked candidate under the projected axes.
    Scored,
    /// Selected via `prefer_local: true`.
    LocalOnly,
    /// Forced by an environment override (`VOX_MODEL_FORCE` or policy pin).
    EnvOverride { env_var: &'static str },
}

/// Human-readable rendering of [`SelectionReason`], meant to show up verbatim
/// in a GUI tooltip (e.g. `ModelBadge`) — not a raw `{:?}` passthrough.
impl std::fmt::Display for SelectionReason {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            SelectionReason::PremiumAlias {
                task,
                alias_model_id,
            } => write!(
                f,
                "Pinned to {alias_model_id} — the premium alias for {} tasks",
                crate::models::task_category_premium_key(*task)
            ),
            SelectionReason::Scored => {
                write!(
                    f,
                    "Chosen by the model scorer as the best match for your request"
                )
            }
            SelectionReason::LocalOnly => {
                write!(f, "Selected the best available local (on-device) model")
            }
            SelectionReason::EnvOverride { env_var } => {
                write!(f, "Forced by the {env_var} environment variable")
            }
        }
    }
}

// ─── Entry point ────────────────────────────────────────────────────────────

/// Single-source-of-truth model selection, delegating directly through [`decide_with_telemetry`] (`FUNNEL-01`).
pub fn select(intent: &SelectionIntent, registry: &ModelRegistry) -> Option<SelectionOutcome> {
    select_with_telemetry(intent, registry, true)
}

/// [`select`] with explicit control over [`SelectionDecisionEvent`] telemetry emission.
#[must_use]
#[inline(never)]
pub fn select_with_telemetry(
    intent: &SelectionIntent,
    registry: &ModelRegistry,
    emit_telemetry: bool,
) -> Option<SelectionOutcome> {
    decide_with_telemetry(
        &ModelSelectionRequest::from_intent(intent.clone()),
        registry,
        emit_telemetry,
    )
    .map(|d| d.outcome)
}

/// Select honoring an explicit [`super::policy::SelectionPolicy`] and [`super::policy::PolicyContext`],
/// falling through to [`select`] when the policy yields nothing.
#[must_use]
#[inline(never)]
pub fn select_with_policy(
    intent: &SelectionIntent,
    registry: &ModelRegistry,
    policy: &super::policy::SelectionPolicy,
    ctx: &super::policy::PolicyContext,
) -> Option<SelectionOutcome> {
    if let Some(o) = super::policy::resolve_policy(policy, intent, registry, ctx) {
        emit_decision_event(intent, &o);
        return Some(o);
    }
    select(intent, registry)
}

/// Emit a [`SelectionDecisionEvent`] for telemetry / L3 council-report consumption.
/// No-op when no telemetry recorder is registered (zero-cost on default paths).
fn emit_decision_event(intent: &SelectionIntent, outcome: &SelectionOutcome) {
    let (reason_str, alias_key) = match &outcome.reason {
        SelectionReason::PremiumAlias { task, .. } => (
            "premium_alias",
            Some(crate::models::task_category_premium_key(*task).to_string()),
        ),
        SelectionReason::Scored => ("scored", None),
        SelectionReason::LocalOnly => ("local_only", None),
        SelectionReason::EnvOverride { .. } => ("env_override", None),
    };
    let event = SelectionDecisionEvent {
        intent_caller: intent.caller_hint.map(str::to_string),
        task: crate::models::task_category_premium_key(intent.task).to_string(),
        axes: (
            intent.axes.cost,
            intent.axes.responsiveness,
            intent.axes.intelligence,
        ),
        chosen_model: outcome.model_id.clone(),
        reason: reason_str.to_string(),
        premium_alias_key: alias_key,
        repository_id: None,
    };
    vox_telemetry::record_event!(&TelemetryEvent::SelectionDecision(event));
}

/// Crate-internal accessor for the policy resolver: run the canonical `decide` scorer path
/// without re-entering `active_policy()`.
pub(crate) fn select_via_scorer_public(
    intent: &SelectionIntent,
    registry: &ModelRegistry,
) -> Option<SelectionOutcome> {
    decide_inner(
        &ModelSelectionRequest::from_intent(intent.clone()),
        registry,
        false,
        false,
    )
    .map(|d| d.outcome)
}

/// Crate-internal accessor for the policy resolver: check intent hard filters.
#[must_use]
pub(crate) fn supports_intent_constraints_public(m: &ModelSpec, intent: &SelectionIntent) -> bool {
    supports_intent_constraints(m, intent)
}

/// True iff `m` satisfies the intent's hard filters (max-cost ceiling, context size).
fn supports_intent_constraints(m: &ModelSpec, intent: &SelectionIntent) -> bool {
    if let Some(max_cost) = intent.max_cost_usd_per_call {
        let blended = if m.cost_per_1k_input > 0.0 || m.cost_per_1k_output > 0.0 {
            (m.cost_per_1k_input + m.cost_per_1k_output) / 2.0
        } else {
            m.cost_per_1k
        };
        if blended > max_cost * 1000.0 {
            return false;
        }
    }
    if let Some(min_ctx) = intent.context_size_hint
        && let Some(model_ctx) = Some(m.capabilities.max_context as usize).filter(|&c| c > 0)
        && model_ctx < min_ctx
    {
        return false;
    }
    true
}

/// Lightweight scoring used by the `prefer_local` subset ranker.
fn score_for_intent(m: &ModelSpec, intent: &SelectionIntent) -> f64 {
    let mut s = 1.0;
    if intent.cacheable_workload && m.supports_prompt_caching {
        s += 0.5;
    }
    let want = crate::models::task_category_strength(intent.task);
    if m.strengths.contains(&want) {
        s += 0.5;
    }
    if let Some(ref prior) = m.capabilities.quality_prior {
        s += prior.value * 0.4;
    }
    if matches!(
        m.provider_type,
        ProviderType::VoxLocal | ProviderType::OmlxLocal
    ) && m.capabilities.writes_vox
    {
        s += 0.1;
    }
    if intent.caller_hint == Some("context_condense") {
        let lower_id = m.id.to_ascii_lowercase();
        let lower_slug = m.canonical_slug.to_ascii_lowercase();
        if m.supported_parameters
            .iter()
            .any(|p| p.eq_ignore_ascii_case("context_condense"))
            || lower_id.contains("condense")
        {
            s += 1.0;
        } else if lower_id.contains("harness") || lower_slug.contains("harness") {
            s += 0.4;
        }
        if m.strengths
            .contains(&crate::models::StrengthTag::LongContext)
        {
            s += 0.2;
        }
    }
    s += super::select_predict::required_param_bonus(m, intent);
    // Tie-breaker: larger context.
    s += (m.capabilities.max_context as f64).log10().max(0.0) / 100.0;
    s
}

/// Convenience: build a fresh registry from cache + run [`select`].
pub fn select_with_default_registry(intent: &SelectionIntent) -> Option<SelectionOutcome> {
    let registry = ModelRegistry::from_cache();
    select(intent, &registry)
}

#[cfg(test)]
#[allow(unsafe_code)]
#[path = "select_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "select_predict_tests.rs"]
mod predict_tests;
