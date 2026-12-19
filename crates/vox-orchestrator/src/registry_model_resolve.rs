//! MCP-style registry resolution — canonical implementation for model pick/fallback.
//!
//! `crate::dei_shim::selection` re-exports these symbols for legacy module paths; do not duplicate logic there.

use crate::config::CostPreference;
use crate::mode::{InferenceConfig, TierProfile};
use crate::models::{ModelRegistry, ModelSpec, StrengthTag, task_category_strength};
use crate::privacy_router::model_supports_privacy_local_inference;
use crate::types::TaskCategory;
use crate::usage::RemainingBudget;

#[must_use]
pub fn infer_prompt_capability_hints(prompt: &str) -> (bool, bool) {
    let p = prompt.to_lowercase();
    let requires_vision = false;
    let latest_with_temporal_or_web_cue = p.contains("latest ")
        && (p.contains("latest news")
            || p.contains("search web")
            || p.contains("current price")
            || p.contains("today")
            || p.contains("2026")
            || p.contains("2027")
            || p.contains("news")
            || p.contains("price")
            || p.contains("web")
            || p.contains("internet")
            || p.contains("online"));
    let requires_web_search = p.contains("web search")
        || p.contains("search web")
        || p.contains("search the web")
        || p.contains("look up")
        || p.contains("lookup ")
        || p.contains(" google ")
        || p.contains("bing ")
        || p.contains(" browse ")
        || p.contains("browse the")
        || p.contains("duckduckgo")
        || p.contains("perplexity")
        || p.contains("on the internet")
        || p.contains("live data")
        || p.contains("real-time")
        || p.contains("real time")
        || p.contains("stock price")
        || p.contains("current price")
        || p.contains("weather today")
        || p.contains("latest news")
        || latest_with_temporal_or_web_cue
        || p.contains("current event")
        || p.contains("today's ")
        || p.contains(" news");
    (requires_vision, requires_web_search)
}

#[derive(Debug, Clone, Copy)]
pub struct RegistryModelResolutionParams {
    pub task: TaskCategory,
    pub complexity: u8,
    pub free_tier_latency_critical: bool,
    pub free_tier_fill_in_middle: bool,
    pub allow_cheapest_fallback: bool,
    pub force_web_search_for_task: bool,
    pub context_fill_ratio: Option<f32>,
    pub privacy_requires_local: bool,
}

impl Default for RegistryModelResolutionParams {
    fn default() -> Self {
        Self {
            task: TaskCategory::CodeGen,
            complexity: 5,
            free_tier_latency_critical: false,
            free_tier_fill_in_middle: false,
            allow_cheapest_fallback: false,
            force_web_search_for_task: false,
            context_fill_ratio: None,
            privacy_requires_local: false,
        }
    }
}

fn inference_predicate(
    m: &ModelSpec,
    cfg: &InferenceConfig,
    params: &RegistryModelResolutionParams,
    free_only: bool,
    vis: bool,
    manual_enforced_id: Option<&str>,
) -> bool {
    match &cfg.tier {
        TierProfile::Automatic => {}
        TierProfile::Manual(id) => {
            // Only pin when the manual id exists in the registry; unknown ids degrade so callers
            // can still reach Thompson / free-tier fallbacks (see P12 wiring tests).
            if manual_enforced_id == Some(id.as_str()) && &m.id != id {
                return false;
            }
        }
        TierProfile::BringYourOwnKey { provider } => {
            let needle = provider.to_ascii_lowercase();
            if !m.provider.to_ascii_lowercase().contains(&needle) {
                return false;
            }
        }
    }
    if free_only && !m.is_free {
        return false;
    }
    if vis && !m.capabilities.supports_vision {
        return false;
    }
    if cfg.modalities.web_search && !m.capabilities.supports_web_search {
        return false;
    }
    if params.privacy_requires_local && !model_supports_privacy_local_inference(m) {
        return false;
    }
    true
}

fn model_matches_task_strength(m: &ModelSpec, task: TaskCategory) -> bool {
    let strength = task_category_strength(task);
    m.strengths
        .iter()
        .any(|s| *s == strength || *s == StrengthTag::Generalist)
}

fn resolve_override_entry(models: &ModelRegistry, id: &str) -> Result<ModelSpec, String> {
    let spec = models.get(id).ok_or_else(|| {
        format!(
            "Model override '{id}' is not in the registry; clear the override or pick a valid id from the model list"
        )
    })?;
    if !models.operational_status(&spec.id).is_routable() {
        return Err(format!(
            "Model override '{id}' is currently unavailable (outage/tombstoned)"
        ));
    }
    Ok(spec)
}

pub fn resolve_model_with_registry_fallbacks(
    models: &ModelRegistry,
    cost_preference_override: Option<CostPreference>,
    cfg: InferenceConfig,
    user_prompt: &str,
    preferred_id: Option<&str>,
    params: RegistryModelResolutionParams,
    availability_hint: Option<&[RemainingBudget]>,
) -> Result<(ModelSpec, bool), String> {
    let hard_pin_secret =
        vox_secrets::resolve_secret(vox_secrets::SecretId::VoxRoutingHardPinModel);
    resolve_model_with_registry_fallbacks_with_pin(
        models,
        cost_preference_override,
        cfg,
        user_prompt,
        preferred_id,
        hard_pin_secret.expose(),
        params,
        availability_hint,
    )
}

#[allow(clippy::too_many_arguments)]
fn resolve_model_with_registry_fallbacks_with_pin(
    models: &ModelRegistry,
    cost_preference_override: Option<CostPreference>,
    mut cfg: InferenceConfig,
    user_prompt: &str,
    preferred_id: Option<&str>,
    hard_pin_model: Option<&str>,
    params: RegistryModelResolutionParams,
    availability_hint: Option<&[RemainingBudget]>,
) -> Result<(ModelSpec, bool), String> {
    let (vis, web) = infer_prompt_capability_hints(user_prompt);
    cfg.modalities.vision |= vis;
    cfg.modalities.web_search |= web;
    if params.force_web_search_for_task || params.task == TaskCategory::Research {
        cfg.modalities.web_search = true;
    }
    let free_only = cfg.is_free_only();
    let complexity = params.complexity.clamp(1, 10);
    let preference = cost_preference_override.unwrap_or_else(|| cfg.quality.to_cost_preference());

    if let Some(id) = preferred_id.map(str::trim).filter(|s| !s.is_empty()) {
        let spec = resolve_override_entry(models, id)?;
        if params.privacy_requires_local && !model_supports_privacy_local_inference(&spec) {
            return Err(format!(
                "Model override '{id}' is not eligible for privacy-local routing"
            ));
        }
        emit_legacy_decision_event(&params, "preferred_id", preference, &spec);
        return Ok((spec, free_only));
    }

    let manual_enforced_id: Option<&str> = match &cfg.tier {
        TierProfile::Manual(id) if resolve_override_entry(models, id).is_ok() => Some(id.as_str()),
        _ => None,
    };

    if let Some(p) = hard_pin_model.map(str::trim).filter(|s| !s.is_empty()) {
        let spec = resolve_override_entry(models, p)
            .map_err(|_| format!("Pinned routing model '{p}' is unavailable or not registered"))?;
        if params.privacy_requires_local && !model_supports_privacy_local_inference(&spec) {
            return Err("Pinned routing model is not eligible for privacy-local routing".into());
        }
        if !inference_predicate(&spec, &cfg, &params, free_only, vis, manual_enforced_id) {
            return Err(format!(
                "Pinned routing model '{p}' does not satisfy active inference constraints"
            ));
        }
        emit_legacy_decision_event(&params, "hard_pin_secret", preference, &spec);
        return Ok((spec, free_only));
    }

    // TRIAGE-06: Tier-2 edge offload (LFM3 log triage / Apple SystemLanguageModel prose) when the
    // operator registered the model; otherwise fall through to the standard ladder.
    if manual_enforced_id.is_none() {
        if let Some(spec) =
            crate::models::tier1_calibrated_router::edge_offload_model_id(params.task, user_prompt)
                .and_then(|id| {
                    resolve_override_entry(models, &id).ok().or_else(|| {
                        (id == crate::models::tier1_calibrated_router::TIER2_EDGE_MODEL_ID)
                            .then(crate::models::tier1_calibrated_router::tier2_edge_url)
                            .flatten()
                            .map(|u| crate::models::tier1_calibrated_router::tier2_edge_spec(&u))
                    })
                })
                .filter(|m| {
                    inference_predicate(m, &cfg, &params, free_only, vis, manual_enforced_id)
                })
        {
            emit_legacy_decision_event(&params, "edge_offload", preference, &spec);
            return Ok((spec, free_only));
        }
    }

    // FUNNEL-03: Delegate primary scored pick through canonical `models::select::decide_with_telemetry`
    // when `!contextual_bandit_enabled()` (or whenever no manual pin / per-call budget slice overrides it),
    // falling through to predicate-filtered registry queries when synthetic/BYOK constraints require it.
    let mut selected = if manual_enforced_id.is_none()
        && availability_hint.is_none()
        && !crate::orchestration_feature_flags::orchestration_feature_flags_cached()
            .contextual_bandit_enabled()
    {
        let axes = match preference {
            CostPreference::Economy => crate::models::select::SelectionAxes::COST_FIRST,
            CostPreference::Balanced => crate::models::select::SelectionAxes::BALANCED,
            CostPreference::Performance => crate::models::select::SelectionAxes::QUALITY_FIRST,
        };
        let mut intent = crate::models::select::SelectionIntent::for_task(params.task);
        intent.axes = axes;
        intent.complexity = complexity;
        intent.context_fill_ratio = params.context_fill_ratio;
        intent.prefer_local = params.privacy_requires_local;
        intent.allow_free_in_performance_mode = free_only;
        // TRIAGE-03: calibrated Tier-1 gate; out-of-scope prompts escalate off the cheap tier.
        crate::models::tier1_calibrated_router::apply_tier1_to_intent(&mut intent, user_prompt);

        let mut req = crate::models::select::ModelSelectionRequest::from_intent(intent)
            .with_fim(params.free_tier_fill_in_middle)
            .with_latency_critical(params.free_tier_latency_critical)
            .with_force_free_pool(free_only);
        if params.privacy_requires_local {
            req.candidate_scope = crate::models::select::CandidateScope::LocalOnly;
        }
        if vis || cfg.modalities.vision {
            req.required_capabilities
                .push(crate::models::generated::Capability::SupportsVision);
        }
        if cfg.modalities.web_search {
            req.required_capabilities
                .push(crate::models::generated::Capability::SupportsWebSearch);
        }

        crate::models::select::decide_with_telemetry(&req, models, false)
            .map(|d| d.outcome.model_spec)
            .filter(|m| inference_predicate(m, &cfg, &params, free_only, vis, manual_enforced_id))
    } else {
        None
    };

    let mut registry_pred =
        |m: &ModelSpec| inference_predicate(m, &cfg, &params, free_only, vis, manual_enforced_id);

    selected = selected.or_else(|| {
        models.best_for_with_filter(
            params.task,
            complexity,
            preference,
            false,
            &mut registry_pred,
            None,
        )
    });

    selected = selected.or_else(|| {
        let candidates: Vec<ModelSpec> = models
            .list_models()
            .into_iter()
            .filter(|m| {
                models.operational_status(&m.id).is_routable()
                    && inference_predicate(m, &cfg, &params, free_only, vis, manual_enforced_id)
                    && model_matches_task_strength(m, params.task)
            })
            .collect();
        if candidates.is_empty() {
            return None;
        }
        if candidates.len() == 1 {
            return Some(candidates.into_iter().next().expect("len 1"));
        }
        let mut engine = crate::routing::ModelSelectionEngine::new(None);
        let arm_stats = models.arm_stats_snapshot().clone();
        let scoreboard = models.scoreboard_snapshot().clone();
        engine.pick_with_auto_score_thompson(
            &candidates,
            params.task,
            complexity,
            params.free_tier_latency_critical,
            params.context_fill_ratio,
            preference,
            availability_hint,
            &arm_stats,
            &scoreboard,
            0,
        )
    });

    selected = selected.or_else(|| {
        models.best_free_for_with_filter(params.task, |m| {
            inference_predicate(m, &cfg, &params, true, vis, manual_enforced_id)
        })
    });

    if params.allow_cheapest_fallback {
        selected = selected.or_else(|| models.cheapest_with_filter(&mut registry_pred));
    }
    let model = selected.ok_or_else(|| "No models available in registry".to_string())?;
    emit_legacy_decision_event(&params, "scored", preference, &model);
    Ok((model, free_only))
}

/// Emit a [`vox_telemetry::SelectionDecisionEvent`] from the legacy resolver
/// so its decisions show up in the same L3 council report as the new
/// `models::select::select()` path.
///
/// `intent_caller` is set to `"legacy_registry_resolve"` to disambiguate
/// from the new SSOT in dashboards. Axes are reconstructed from the effective
/// [`CostPreference`] so overrides are reflected accurately.
fn emit_legacy_decision_event(
    params: &RegistryModelResolutionParams,
    reason: &str,
    cost_pref: CostPreference,
    model: &ModelSpec,
) {
    use vox_telemetry::{SelectionDecisionEvent, TelemetryEvent};

    let axes = match cost_pref {
        CostPreference::Economy => (70u8, 15u8, 15u8),
        CostPreference::Balanced => (33u8, 33u8, 34u8),
        CostPreference::Performance => (15u8, 15u8, 70u8),
    };
    let event = SelectionDecisionEvent {
        intent_caller: Some("legacy_registry_resolve".to_string()),
        task: format!("{:?}", params.task).to_ascii_lowercase(),
        axes,
        chosen_model: model.id.clone(),
        reason: reason.to_string(),
        premium_alias_key: None,
        repository_id: None,
    };
    vox_telemetry::record_event!(&TelemetryEvent::SelectionDecision(event));
}

#[cfg(test)]
mod semcov_wave1_tests {
    #![allow(unused_imports)]
    use super::*;

    #[test]
    fn generalist_strength_matches_any_task_category() {
        // The `|| *s == StrengthTag::Generalist` arm means a Generalist model is
        // eligible for every task, regardless of the per-category strength mapping.
        let json = r#"{
            "id": "m-generalist",
            "provider": "ollama",
            "provider_type": "ollama",
            "max_tokens": 8192,
            "cost_per_1k": 0.0,
            "is_free": true,
            "strengths": ["generalist"]
        }"#;
        let spec: ModelSpec = serde_json::from_str(json).expect("deserialize ModelSpec");
        for task in [
            TaskCategory::CodeGen,
            TaskCategory::Research,
            TaskCategory::General,
            TaskCategory::Review,
            TaskCategory::Debugging,
        ] {
            assert!(
                model_matches_task_strength(&spec, task),
                "Generalist must match task {task:?}"
            );
        }
    }

    #[test]
    fn empty_strengths_match_no_task() {
        // With no strengths the `.any(..)` predicate has nothing to satisfy, so the
        // model is never a strength-match for any category.
        let json = r#"{
            "id": "m-empty",
            "provider": "ollama",
            "provider_type": "ollama",
            "max_tokens": 8192,
            "cost_per_1k": 0.0,
            "is_free": true,
            "strengths": []
        }"#;
        let spec: ModelSpec = serde_json::from_str(json).expect("deserialize ModelSpec");
        assert!(!model_matches_task_strength(&spec, TaskCategory::CodeGen));
        assert!(!model_matches_task_strength(&spec, TaskCategory::General));
    }

    fn spec_for_pred(provider: &str, is_free: bool) -> ModelSpec {
        ModelSpec {
            id: "m".to_string(),
            canonical_slug: "m".to_string(),
            provider: provider.to_string(),
            provider_type: crate::models::ProviderType::OpenRouter,
            max_tokens: 8192,
            cost_per_1k: 0.0,
            cost_per_1k_input: 0.0,
            cost_per_1k_output: 0.0,
            observed_cost_per_1k: None,
            cache_creation_cost_per_1k: 0.0,
            cache_read_cost_per_1k: 0.0,
            supports_prompt_caching: false,
            pricing_source: crate::models::PricingSource::Bootstrap,
            is_free,
            strengths: vec![],
            capabilities: crate::models::ModelCapabilities::default(),
            supported_parameters: vec![],
        }
    }

    #[test]
    fn byok_tier_filters_on_provider_substring() {
        let params = RegistryModelResolutionParams::default();
        let cfg = InferenceConfig {
            tier: TierProfile::BringYourOwnKey {
                provider: "anthropic".to_string(),
            },
            ..Default::default()
        };

        // provider "openrouter" does not contain "anthropic" -> rejected
        let mismatch = spec_for_pred("openrouter", false);
        assert!(!inference_predicate(
            &mismatch, &cfg, &params, false, false, None
        ));

        // provider "anthropic-direct" contains "anthropic" and no other filter trips -> accepted
        let matches = spec_for_pred("anthropic-direct", false);
        assert!(inference_predicate(
            &matches, &cfg, &params, false, false, None
        ));
    }

    #[test]
    fn free_only_rejects_non_free_spec() {
        let params = RegistryModelResolutionParams::default();
        let cfg = InferenceConfig::default(); // Automatic tier, web_search off
        let paid = spec_for_pred("openrouter", false);
        assert!(!inference_predicate(
            &paid, &cfg, &params, true, false, None
        ));

        let free = spec_for_pred("openrouter", true);
        assert!(inference_predicate(&free, &cfg, &params, true, false, None));
    }

    #[test]
    fn resolve_delegates_fim_and_latency_hints_through_decide() {
        let mut reg = ModelRegistry::default();
        let mut non_fim = spec_for_pred("ollama", true);
        non_fim.id = "local/general-coder".into();
        non_fim.canonical_slug = "local/general-coder".into();
        non_fim.provider_type = crate::models::ProviderType::Ollama;
        non_fim.strengths = vec![StrengthTag::Codegen];
        non_fim.capabilities.intelligence_index = Some(60.0);

        let mut fim = non_fim.clone();
        fim.id = "mistral/codestral-local".into();
        fim.canonical_slug = "mistral/codestral-local".into();
        fim.provider = "mistral".into();
        fim.capabilities.intelligence_index = Some(52.0);

        reg.register(non_fim);
        reg.register(fim);

        let fim_params = RegistryModelResolutionParams {
            task: TaskCategory::CodeGen,
            complexity: 5,
            free_tier_fill_in_middle: true,
            ..Default::default()
        };
        let (chosen, _) = resolve_model_with_registry_fallbacks(
            &reg,
            Some(CostPreference::Balanced),
            InferenceConfig::default(),
            "complete function body",
            None,
            fim_params,
            None,
        )
        .expect("FIM resolve via decide()");
        assert_eq!(chosen.id, "mistral/codestral-local");
    }

    #[test]
    fn technical_latest_terms_do_not_force_web_search_while_temporal_cues_do() {
        assert!(!infer_prompt_capability_hints("show me the latest commit").1);
        assert!(!infer_prompt_capability_hints("bump to the latest version of serde").1);
        assert!(infer_prompt_capability_hints("what is the latest news on Rust").1);
        assert!(infer_prompt_capability_hints("what is the current price of BTC").1);
        assert!(infer_prompt_capability_hints("find the latest AI benchmarks in 2026").1);
        assert!(infer_prompt_capability_hints("latest scores today").1);
    }

    #[test]
    fn hard_pin_and_tombstone_and_cheapest_fallback_are_fail_closed() {
        let mut reg = ModelRegistry::default();
        reg.clear();
        let mut cloud = spec_for_pred("openrouter", false);
        cloud.id = "cloud/paid".into();
        cloud.canonical_slug = "cloud/paid".into();
        cloud.cost_per_1k = 0.01;
        cloud.strengths = vec![StrengthTag::Codegen];
        reg.register(cloud);

        // 1. Tombstoned override must fail closed.
        reg.set_operational_status(
            "cloud/paid",
            crate::models::spec::ModelOperationalStatus::Outage,
        );
        assert!(
            resolve_model_with_registry_fallbacks(
                &reg,
                None,
                InferenceConfig::default(),
                "write code",
                Some("cloud/paid"),
                RegistryModelResolutionParams::default(),
                None,
            )
            .is_err()
        );
        reg.set_operational_status(
            "cloud/paid",
            crate::models::spec::ModelOperationalStatus::Operational,
        );

        // 2. Non-empty hard pin that fails to resolve or fails predicate must return Err (never fall through).
        assert!(
            resolve_model_with_registry_fallbacks_with_pin(
                &reg,
                None,
                InferenceConfig::default(),
                "write code",
                None,
                Some("missing/pinned-model"),
                RegistryModelResolutionParams::default(),
                None,
            )
            .is_err()
        );

        let local_only_params = RegistryModelResolutionParams {
            allow_cheapest_fallback: true,
            privacy_requires_local: true,
            ..Default::default()
        };
        assert!(
            resolve_model_with_registry_fallbacks_with_pin(
                &reg,
                None,
                InferenceConfig::default(),
                "write code",
                None,
                Some("cloud/paid"),
                local_only_params,
                None,
            )
            .is_err()
        );

        // 3. allow_cheapest_fallback must still honor privacy_requires_local predicate!
        assert!(
            resolve_model_with_registry_fallbacks_with_pin(
                &reg,
                None,
                InferenceConfig::default(),
                "write code",
                None,
                None,
                local_only_params,
                None,
            )
            .is_err()
        );
    }
}
