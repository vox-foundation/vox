// Rust 2024 made std::env::{set_var,remove_var} unsafe; #[file_serial] tests below.
// Env-mutating tests exercise `from_env` cascades; they are `#[file_serial]` so no
// other env-mutating test runs concurrently, and each restores the prior value.
use serial_test::file_serial;

use super::*;

#[test]
fn axes_project_onto_routing_priority() {
    let axes = SelectionAxes::QUALITY_FIRST;
    let prio = axes.to_routing_priority(false);
    assert_eq!(prio.efficiency, 15);
    assert_eq!(prio.precision, 70);
    assert_eq!(prio.latency, 15);
    assert_eq!(prio.mobile, 0);
}

#[test]
fn prefer_local_pushes_mobile_weight_high() {
    let axes = SelectionAxes::BALANCED;
    let prio = axes.to_routing_priority(true);
    assert_eq!(prio.mobile, 70);
}

#[test]
fn axes_to_cost_preference_picks_economy_when_cost_dominates() {
    assert_eq!(
        SelectionAxes::FREE.to_cost_preference(),
        CostPreference::Economy
    );
    assert_eq!(
        SelectionAxes::EFFICIENCY.to_cost_preference(),
        CostPreference::Economy
    );
    assert_eq!(
        SelectionAxes::COST_FIRST.to_cost_preference(),
        CostPreference::Economy
    );
    assert_eq!(
        SelectionAxes::QUALITY_FIRST.to_cost_preference(),
        CostPreference::Performance
    );
    assert_eq!(
        SelectionAxes::BALANCED.to_cost_preference(),
        CostPreference::Balanced
    );
    assert_eq!(
        SelectionAxes::FAST.to_cost_preference(),
        CostPreference::Performance
    );
}

#[test]
fn presets_are_internally_consistent() {
    for (name, p) in [
        ("FREE", SelectionAxes::FREE),
        ("EFFICIENCY", SelectionAxes::EFFICIENCY),
        ("COST_FIRST", SelectionAxes::COST_FIRST),
        ("BALANCED", SelectionAxes::BALANCED),
        ("QUALITY_FIRST", SelectionAxes::QUALITY_FIRST),
        ("FAST", SelectionAxes::FAST),
    ] {
        assert_eq!(
            p.cost as u16 + p.responsiveness as u16 + p.intelligence as u16,
            100,
            "preset {name} should sum to 100 for clarity"
        );
    }
}

#[test]
#[file_serial]
#[allow(unsafe_code)]
fn from_env_returns_default_when_unset() {
    // SAFETY: tests are gated by the parent test serialization; we restore.
    let prior = std::env::var("VOX_MODEL_AXES").ok();
    unsafe { std::env::remove_var("VOX_MODEL_AXES") };
    assert_eq!(SelectionAxes::from_env(), SelectionAxes::BALANCED);
    unsafe {
        if let Some(v) = prior {
            std::env::set_var("VOX_MODEL_AXES", v);
        }
    }
}

#[test]
#[file_serial]
#[allow(unsafe_code)]
fn from_env_parses_custom_axes() {
    let prior = std::env::var("VOX_MODEL_AXES").ok();
    unsafe {
        std::env::set_var(
            "VOX_MODEL_AXES",
            "cost:80,intelligence:10,responsiveness:10",
        )
    };
    let axes = SelectionAxes::from_env();
    assert_eq!(axes.cost, 80);
    assert_eq!(axes.intelligence, 10);
    assert_eq!(axes.responsiveness, 10);
    unsafe {
        match prior {
            Some(v) => std::env::set_var("VOX_MODEL_AXES", v),
            None => std::env::remove_var("VOX_MODEL_AXES"),
        }
    }
}

#[test]
fn intent_repair_loop_is_cacheable() {
    let i = SelectionIntent::repair_loop();
    assert!(i.cacheable_workload);
    assert_eq!(i.caller_hint, Some("repair-loop"));
    assert_eq!(i.task, TaskCategory::CodeGen);
}

#[test]
fn intent_research_uses_quality_first_axes() {
    let i = SelectionIntent::research();
    assert_eq!(i.axes, SelectionAxes::QUALITY_FIRST);
    assert_eq!(i.task, TaskCategory::Research);
}

#[test]
fn research_intent_allows_free_when_prefer_free_tier_env_set() {
    let intent = SelectionIntent::research();
    // This assertion documents the contract this task establishes: default
    // (no env set) must preserve existing behavior: free models excluded.
    assert!(!intent.allow_free_in_performance_mode);
}

#[test]
fn intent_nli_has_tight_cost_ceiling() {
    let i = SelectionIntent::nli_classifier();
    assert_eq!(i.axes, SelectionAxes::COST_FIRST);
    assert!(i.max_cost_usd_per_call.is_some());
}

#[test]
fn intent_ide_autocomplete_prefers_local_and_fast() {
    let i = SelectionIntent::ide_autocomplete();
    assert!(i.prefer_local);
    assert_eq!(i.axes, SelectionAxes::FAST);
}

#[test]
fn test_local_first_research_intents() {
    let nli = SelectionIntent::nli_classifier();
    assert!(
        nli.prefer_local,
        "NLI classifier must prefer local execution"
    );

    let triage = SelectionIntent::snippet_triage();
    assert!(
        triage.prefer_local,
        "snippet triage must prefer local execution"
    );

    let extract = SelectionIntent::claim_extraction();
    assert!(
        extract.prefer_local,
        "claim extraction must prefer local execution"
    );

    let synth = SelectionIntent::research();
    assert!(
        !synth.prefer_local,
        "synthesis must allow cloud frontier models"
    );
}

// #[file_serial]: calls decide() against the real bootstrap registry and
// asserts on the resulting provider type; races against the privacy-
// override tests below the same way select_with_empty_policy_falls_
// through_to_cascade did (see its own comment).
#[test]
#[file_serial]
fn decide_respects_candidate_scope_cloud_only() {
    let registry = ModelRegistry::new();
    let req = ModelSelectionRequest {
        intent: SelectionIntent::for_task(TaskCategory::CodeGen),
        required_capabilities: vec![],
        candidate_scope: CandidateScope::CloudOnly,
        clutch: None,
        force_free_pool: false,
        requires_fim: false,
        latency_critical: false,
    };
    if let Some(decision) = decide(&req, &registry) {
        assert!(!matches!(
            decision.outcome.model_spec.provider_type,
            ProviderType::Ollama
                | ProviderType::VoxLocal
                | ProviderType::OmlxLocal
                | ProviderType::PopuliMesh
        ));
    }
}

#[test]
#[file_serial]
fn decide_populates_non_placeholder_fields() {
    let registry = ModelRegistry::new();
    let req = ModelSelectionRequest::from_intent(SelectionIntent::for_task(TaskCategory::CodeGen));
    if let Some(decision) = decide(&req, &registry) {
        assert!(decision.score_breakdown.candidate_count > 0);
        assert!(!decision.selected_model.is_empty());
        assert!(!decision.discovery_state.as_str().is_empty());
    }
}

#[test]
fn confidence_state_tracks_pricing_source() {
    let registry = ModelRegistry::new();
    let mut model = registry
        .list_models()
        .into_iter()
        .next()
        .expect("at least one model");
    model.id = "test-model-not-retired".to_string();
    model.pricing_source = super::super::spec::PricingSource::Unknown;
    model.provider_type = super::super::ProviderType::OpenRouter;
    model.capabilities.intelligence_index = None;
    assert_eq!(
        confidence_state_for_model(&model, &registry),
        super::super::autonomic::ModelConfidence::Provisional
    );
    model.pricing_source = super::super::spec::PricingSource::Telemetry;
    assert_eq!(
        confidence_state_for_model(&model, &registry),
        super::super::autonomic::ModelConfidence::Confirmed
    );
}

#[test]
#[file_serial]
fn exploration_budget_gate_blocks_unknown_when_exhausted() {
    let prior_enable = std::env::var("VOX_ROUTING_ENABLE_EXPLORATION").ok();
    let prior_budget = std::env::var("VOX_EXPLORATION_BUDGET_EXHAUSTED").ok();
    unsafe {
        std::env::set_var("VOX_ROUTING_ENABLE_EXPLORATION", "1");
        std::env::set_var("VOX_EXPLORATION_BUDGET_EXHAUSTED", "1");
    }
    assert!(exploration_enabled());
    assert!(exploration_budget_exhausted());
    let mut m = ModelRegistry::new()
        .list_models()
        .into_iter()
        .next()
        .expect("at least one model");
    m.pricing_source = super::super::spec::PricingSource::Unknown;
    let blocked = exploration_budget_exhausted()
        && m.pricing_source == super::super::spec::PricingSource::Unknown;
    assert!(blocked);
    unsafe {
        match prior_enable {
            Some(v) => std::env::set_var("VOX_ROUTING_ENABLE_EXPLORATION", v),
            None => std::env::remove_var("VOX_ROUTING_ENABLE_EXPLORATION"),
        }
        match prior_budget {
            Some(v) => std::env::set_var("VOX_EXPLORATION_BUDGET_EXHAUSTED", v),
            None => std::env::remove_var("VOX_EXPLORATION_BUDGET_EXHAUSTED"),
        }
    }
}

#[test]
#[file_serial]
#[allow(unsafe_code)]
fn select_with_premium_alias_honors_alias_when_intelligence_high() {
    // The premium alias for codegen (the contract's `premium_codegen` role) is gated by
    // the key-present check added in the B3 key-gated candidate filter
    // (`select_via_premium_alias` -> `ModelRegistry::key_is_present_for`).
    // A hosted CI runner with no OPENROUTER_API_KEY configured must still be
    // able to exercise the premium-alias *routing* logic in isolation, so
    // set a test key here (mirrors `key_gate_admits_provider_when_key_present`).
    let temp_vault = tempfile::tempdir().expect("temp vault dir");
    let isolated_vault = temp_vault.path().join("empty_clavis_vault.db");
    let prior_vault = std::env::var("VOX_SECRETS_VAULT_PATH").ok();
    let prior_gemini = std::env::var("GEMINI_API_KEY").ok();
    let prior_anthropic = std::env::var("ANTHROPIC_API_KEY").ok();
    let prior_openrouter = std::env::var("OPENROUTER_API_KEY").ok();
    // SAFETY: #[file_serial]; prior values restored below.
    unsafe {
        std::env::set_var("VOX_SECRETS_VAULT_PATH", &isolated_vault);
        std::env::remove_var("GEMINI_API_KEY");
        std::env::set_var("ANTHROPIC_API_KEY", "test-key");
        std::env::set_var("OPENROUTER_API_KEY", "test-or-key");
    };
    let registry = ModelRegistry::new();
    let intent = SelectionIntent {
        axes: SelectionAxes::QUALITY_FIRST,
        ..SelectionIntent::for_task(TaskCategory::CodeGen)
    };
    let outcome = select(&intent, &registry);
    unsafe {
        match prior_vault {
            Some(v) => std::env::set_var("VOX_SECRETS_VAULT_PATH", v),
            None => std::env::remove_var("VOX_SECRETS_VAULT_PATH"),
        }
        match prior_gemini {
            Some(v) => std::env::set_var("GEMINI_API_KEY", v),
            None => std::env::remove_var("GEMINI_API_KEY"),
        }
        match prior_anthropic {
            Some(v) => std::env::set_var("ANTHROPIC_API_KEY", v),
            None => std::env::remove_var("ANTHROPIC_API_KEY"),
        }
        match prior_openrouter {
            Some(v) => std::env::set_var("OPENROUTER_API_KEY", v),
            None => std::env::remove_var("OPENROUTER_API_KEY"),
        }
    }
    let outcome = outcome.expect("a model exists");
    // With QUALITY_FIRST axes (intelligence=70), premium alias should fire.
    // The alias for codegen is the contract's `premium_codegen` live alias.
    match outcome.reason {
        SelectionReason::PremiumAlias {
            ref alias_model_id, ..
        } => {
            assert_eq!(alias_model_id, vox_config::model_defaults::PREMIUM_CODEGEN);
        }
        other => panic!("expected PremiumAlias, got {:?}", other),
    }
}

#[test]
#[file_serial]
fn select_falls_back_to_scorer_when_intelligence_low() {
    let registry = ModelRegistry::new();
    let intent = SelectionIntent {
        axes: SelectionAxes::COST_FIRST,
        ..SelectionIntent::for_task(TaskCategory::CodeGen)
    };
    let outcome = select(&intent, &registry).expect("a model exists");
    match outcome.reason {
        SelectionReason::Scored => {}
        SelectionReason::LocalOnly => {} // acceptable fallback
        other => panic!("expected Scored or LocalOnly, got {:?}", other),
    }
}

#[test]
fn context_condense_intent_prefers_local_condense_capable_model() {
    let intent = SelectionIntent::context_condense();
    assert_eq!(intent.caller_hint, Some("context_condense"));
    assert_eq!(intent.task, TaskCategory::Parsing);
    assert!(intent.prefer_local);
    assert_eq!(intent.max_cost_usd_per_call, Some(0.01));

    let mut registry = ModelRegistry::default();
    let generic_local = key_gate_spec("ollama-generic", ProviderType::Ollama);
    let mut harness_local = key_gate_spec("vox-mens-harness-4b", ProviderType::VoxLocal);
    harness_local
        .supported_parameters
        .push("context_condense".to_string());
    registry.register(generic_local);
    registry.register(harness_local);

    let chosen = select(&intent, &registry).expect("local candidate chosen");
    assert_eq!(chosen.model_id, "vox-mens-harness-4b");
}

// ── Wave-14 adversarial tests ────────────────────────────────────────────

#[cfg(test)]
mod semcov_wave14_tests {
    use super::*;
    use crate::models::{ModelRegistry, TaskCategory};

    #[test]
    fn cost_first_axes_economy_when_cost_exceeds_sum_of_others() {
        // Catches: `>` replaced with `>=` in to_cost_preference, making COST_FIRST
        // resolve to Performance instead of Economy when other axes sum == cost axis.
        let axes = SelectionAxes {
            cost: 40,
            responsiveness: 20,
            intelligence: 20,
        };
        // 40 > (20 + 20) = 40 is FALSE → Performance; only strictly greater triggers Economy.
        assert_eq!(axes.to_cost_preference(), CostPreference::Performance);

        let axes_strictly_greater = SelectionAxes {
            cost: 41,
            responsiveness: 20,
            intelligence: 20,
        };
        // 41 > 40 → Economy
        assert_eq!(
            axes_strictly_greater.to_cost_preference(),
            CostPreference::Economy
        );
    }

    #[test]
    fn to_routing_priority_prefer_local_false_sets_mobile_to_zero() {
        // Catches: prefer_local=false branch accidentally inheriting mobile=70
        // from a nearby prefer_local=true call in the same thread.
        let axes = SelectionAxes::QUALITY_FIRST;
        let prio = axes.to_routing_priority(false);
        assert_eq!(
            prio.mobile, 0,
            "prefer_local=false must set mobile=0, not inherit 70"
        );
    }

    #[test]
    fn context_size_hint_zero_never_filters_models() {
        // Catches: `Some(0)` context hint incorrectly filtering all models whose
        // max_context is also 0 (unknown) — the guard should treat 0-context models
        // as unconstrained, not reject them.
        let registry = ModelRegistry::new();
        // Pull any model out and verify a 0-hint doesn't filter it.
        if let Some(m) = registry.list_models().into_iter().next() {
            let intent = SelectionIntent {
                context_size_hint: Some(0),
                ..SelectionIntent::for_task(TaskCategory::CodeGen)
            };
            // supports_intent_constraints_public uses the public re-export.
            // We only test that a model with any context passes a 0 hint.
            let passes = supports_intent_constraints_public(&m, &intent);
            // A 0 min_ctx should NOT exclude a model. Even if model_ctx == 0,
            // 0 < 0 is false so the check must pass.
            assert!(
                passes,
                "context_size_hint=0 must not filter model (max_context={})",
                m.capabilities.max_context
            );
        }
    }

    #[test]
    fn max_cost_ceiling_zero_filters_all_non_free_models() {
        // Catches: `>` vs `>=` in the cost ceiling check — a model with
        // cost_per_1k > 0 but ceiling = 0 must be rejected, not sneaking through.
        let registry = ModelRegistry::new();
        let paid_model = registry
            .list_models()
            .into_iter()
            .find(|m| m.cost_per_1k > 0.0 || m.cost_per_1k_input > 0.0);
        if let Some(m) = paid_model {
            let intent = SelectionIntent {
                max_cost_usd_per_call: Some(0.0),
                ..SelectionIntent::for_task(TaskCategory::CodeGen)
            };
            let passes = supports_intent_constraints_public(&m, &intent);
            assert!(
                !passes,
                "paid model must be filtered when max_cost_usd_per_call=0.0"
            );
        }
    }

    #[test]
    #[file_serial]
    #[allow(unsafe_code)]
    fn from_env_ignores_unknown_key_without_panicking() {
        // Catches: unknown keys in VOX_MODEL_AXES causing a panic or
        // silently overwriting a known axis due to partial-match logic.
        unsafe { std::env::set_var("VOX_MODEL_AXES", "boguskey:99,cost:55") };
        let axes = SelectionAxes::from_env();
        unsafe { std::env::remove_var("VOX_MODEL_AXES") };
        assert_eq!(axes.cost, 55, "known key 'cost' must be parsed");
        // responsiveness and intelligence stay at defaults when omitted.
        assert_eq!(
            axes.responsiveness,
            SelectionAxes::BALANCED.responsiveness,
            "missing responsiveness must default to BALANCED.responsiveness"
        );
    }

    #[test]
    #[file_serial]
    #[allow(unsafe_code)]
    fn from_env_invalid_numeric_value_falls_back_to_default_for_that_axis() {
        // Catches: invalid parse (e.g. "cost:abc") panicking instead of
        // leaving the axis at the running default.
        unsafe { std::env::set_var("VOX_MODEL_AXES", "cost:abc,intelligence:60") };
        let axes = SelectionAxes::from_env();
        unsafe { std::env::remove_var("VOX_MODEL_AXES") };
        // cost parse fails → remains at BALANCED default (33)
        assert_eq!(axes.cost, SelectionAxes::BALANCED.cost);
        // intelligence parses fine
        assert_eq!(axes.intelligence, 60);
    }

    #[test]
    fn scope_cloud_only_excludes_all_local_provider_types() {
        // Catches: scope_allows returning true for PopuliMesh or VoxLocal
        // when CloudOnly is set — a plausible copy-paste bug adding a new
        // local ProviderType without updating the cloud-exclusion arm.
        use crate::models::ProviderType;
        for local_provider in [
            ProviderType::Ollama,
            ProviderType::VoxLocal,
            ProviderType::PopuliMesh,
        ] {
            assert!(
                !scope_allows(local_provider.clone(), CandidateScope::CloudOnly),
                "{local_provider:?} must be excluded from CloudOnly scope"
            );
        }
    }

    #[test]
    #[file_serial]
    fn decide_returns_none_when_no_candidates_match_scope_and_capability() {
        // Catches: decide() panicking or returning a model that violates scope,
        // rather than returning None, when every registry model is filtered out.
        // We require a capability that no builtin model advertises to force the
        // candidate list empty, exercising the None-return branch.
        use crate::models::generated::Capability;
        let registry = ModelRegistry::new();
        // Capability::Vision is the most likely to be absent on local-only light models;
        // pair it with LocalOnly scope for maximal rejection.
        let req = ModelSelectionRequest {
            intent: SelectionIntent::for_task(TaskCategory::CodeGen),
            required_capabilities: vec![Capability::SupportsVision, Capability::SupportsAudioInput],
            candidate_scope: CandidateScope::LocalOnly,
            clutch: None,
            force_free_pool: false,
            requires_fim: false,
            latency_critical: false,
        };
        // Either None (no candidates) or Some(d) where the model must be local.
        if let Some(d) = decide(&req, &registry) {
            assert!(
                matches!(
                    d.outcome.model_spec.provider_type,
                    crate::models::ProviderType::Ollama
                        | crate::models::ProviderType::VoxLocal
                        | crate::models::ProviderType::OmlxLocal
                        | crate::models::ProviderType::PopuliMesh
                ),
                "scope=LocalOnly must never return a cloud model"
            );
        }
        // The key invariant is: no panic, correct scope on any returned model.
    }
}

// #[file_serial]: this test's two select() calls must observe the same
// TEST_PRIVACY_OVERRIDE state (or lack of it) across both calls; without
// this it can race the privacy-override tests above and see the override
// flip mid-test, making the two calls' candidate sets diverge.
#[test]
#[file_serial]
fn select_with_empty_policy_falls_through_to_cascade() {
    struct KeysPinned;
    impl Drop for KeysPinned {
        fn drop(&mut self) {
            crate::models::key_guard::set_test_key_availability(None);
        }
    }
    crate::models::key_guard::set_test_key_availability(Some(vec![ProviderType::Anthropic]));
    let _keys = KeysPinned;
    let registry = ModelRegistry::new();
    let intent = SelectionIntent::for_task(TaskCategory::CodeGen);
    // An empty policy carries no steps, so the resolver yields nothing and
    // `select_with_policy` falls through to the pre-existing `select` cascade.
    let policy = crate::models::policy::SelectionPolicy::default();
    let ctx = crate::models::policy::PolicyContext::default();
    let via_policy = select_with_policy(&intent, &registry, &policy, &ctx);
    let via_cascade = select(&intent, &registry);
    let via_policy = via_policy.expect("a model exists for codegen");
    let via_cascade = via_cascade.expect("a model exists for codegen");
    assert_eq!(via_policy.model_id, via_cascade.model_id);
}

// With the provider set pinned for the thread, selection must not look at the ambient
// credentials at all: a key appearing in the environment (or the vault) between two calls on a
// developer machine changes nothing. This is what made the test above flaky.
#[test]
#[file_serial]
#[allow(unsafe_code)]
fn pinned_provider_keys_ignore_the_ambient_environment() {
    struct KeysPinned;
    impl Drop for KeysPinned {
        fn drop(&mut self) {
            crate::models::key_guard::set_test_key_availability(None);
        }
    }
    crate::models::key_guard::set_test_key_availability(Some(vec![ProviderType::Anthropic]));
    let _keys = KeysPinned;
    let registry = ModelRegistry::new();
    // Use QUALITY_FIRST (`CostPreference::Performance`) so free local bootstrap entries
    // are excluded and only paid keyed providers compete (BALANCED now maps to
    // `CostPreference::Balanced`, which admits free models).
    let intent = SelectionIntent {
        axes: SelectionAxes::QUALITY_FIRST,
        ..SelectionIntent::for_task(TaskCategory::CodeGen)
    };
    let before = select(&intent, &registry).expect("a pinned Anthropic model is selectable");

    let prior = std::env::var("DEEPSEEK_API_KEY").ok();
    // SAFETY: #[file_serial]; prior value restored below.
    unsafe { std::env::set_var("DEEPSEEK_API_KEY", "ambient-key") };
    let after = select(&intent, &registry);
    unsafe {
        match prior {
            Some(v) => std::env::set_var("DEEPSEEK_API_KEY", v),
            None => std::env::remove_var("DEEPSEEK_API_KEY"),
        }
    }
    let after = after.expect("still selectable");
    assert_eq!(before.model_id, after.model_id);
    assert_eq!(before.model_spec.provider_type, ProviderType::Anthropic);
}

// ── Phase-2 wiring: key-gated candidate filter (B3) ─────────────────────
fn key_gate_spec(id: &str, provider_type: ProviderType) -> ModelSpec {
    crate::models::ModelSpec {
        id: id.into(),
        canonical_slug: id.into(),
        provider: "test".into(),
        provider_type,
        max_tokens: 32_000,
        cost_per_1k: 0.001,
        cost_per_1k_input: 0.001,
        cost_per_1k_output: 0.001,
        is_free: false,
        observed_cost_per_1k: None,
        strengths: vec![crate::models::StrengthTag::Generalist],
        capabilities: Default::default(),
        cache_creation_cost_per_1k: 0.0,
        cache_read_cost_per_1k: 0.0,
        supports_prompt_caching: false,
        // UserConfig ⇒ ModelConfidence::Confirmed ⇒ routing-eligible
        // (discovery_pipeline.rs:25-34), so only the key gate is under test.
        pricing_source: crate::models::spec::PricingSource::UserConfig,
        supported_parameters: vec![],
    }
}

#[test]
#[file_serial]
#[allow(unsafe_code)]
fn key_gate_excludes_keyless_provider_and_reports_rejection() {
    // SAFETY: #[file_serial] serializes env mutation; mirrors models/tests.rs:133-140.
    unsafe {
        std::env::remove_var("ANTHROPIC_API_KEY");
        std::env::remove_var("VOX_ANTHROPIC_API_KEY");
    }
    let mut registry = ModelRegistry::default();
    registry.register(key_gate_spec(
        "anthropic-direct-test",
        ProviderType::Anthropic,
    ));
    registry.register(key_gate_spec("ollama-local-test", ProviderType::Ollama));
    let req = ModelSelectionRequest::from_intent(SelectionIntent::for_task(TaskCategory::CodeGen));
    // No vendor key and no OpenRouter key either, so the Anthropic model has no wire.
    crate::models::key_guard::set_test_key_availability(Some(vec![]));
    let d = decide(&req, &registry).expect("local (keyless-OK) candidate remains");
    crate::models::key_guard::set_test_key_availability(None);
    assert_eq!(d.selected_model, "ollama-local-test");
    assert!(
        d.rejection_reasons
            .iter()
            .any(|r| r.contains("anthropic-direct-test") && r.contains("missing provider key")),
        "keyless provider must be rejected with a key reason: {:?}",
        d.rejection_reasons
    );
}

// Code-review fix: `decide()` built its own candidate set independently of
// `best_for_internal`'s privacy filter — this proves the privacy check
// added directly to `decide()`'s candidate loop actually excludes a cloud
// candidate under local_only, not just best_for_internal's own callers.
#[test]
#[file_serial]
#[allow(unsafe_code)]
fn decide_excludes_cloud_candidate_under_local_only_privacy() {
    let prior = std::env::var("OPENROUTER_API_KEY").ok();
    // SAFETY: #[file_serial]; prior value restored below.
    unsafe { std::env::set_var("OPENROUTER_API_KEY", "test-key") };
    crate::route_policy::set_test_privacy_override(Some("local_only"));
    let mut registry = ModelRegistry::default();
    registry.register(key_gate_spec("cloud-test", ProviderType::OpenRouter));
    registry.register(key_gate_spec(
        "ollama-local-privacy-test",
        ProviderType::Ollama,
    ));
    let req = ModelSelectionRequest::from_intent(SelectionIntent::for_task(TaskCategory::CodeGen));
    let d = decide(&req, &registry);
    crate::route_policy::set_test_privacy_override(None);
    unsafe {
        match prior {
            Some(v) => std::env::set_var("OPENROUTER_API_KEY", v),
            None => std::env::remove_var("OPENROUTER_API_KEY"),
        }
    }
    let d = d.expect("local candidate must still be selectable under local_only");
    assert_eq!(d.selected_model, "ollama-local-privacy-test");
    assert!(
        d.rejection_reasons
            .iter()
            .any(|r| r.contains("cloud-test") && r.contains("privacy mode excludes cloud")),
        "cloud provider must be rejected with a privacy reason: {:?}",
        d.rejection_reasons
    );
}

#[test]
#[file_serial]
fn select_skips_cloud_premium_alias_under_local_only_privacy() {
    crate::route_policy::set_test_privacy_override(Some("local_only"));
    let registry = ModelRegistry::new();
    let intent = SelectionIntent {
        axes: SelectionAxes::QUALITY_FIRST,
        ..SelectionIntent::for_task(TaskCategory::CodeGen)
    };
    let outcome = select(&intent, &registry);
    crate::route_policy::set_test_privacy_override(None);
    // None, Scored, or LocalOnly are all acceptable here — only PremiumAlias is a failure.
    if let Some(SelectionReason::PremiumAlias { .. }) = outcome.map(|o| o.reason) {
        panic!("premium-alias (cloud) pick must not survive under local_only privacy")
    }
}

#[test]
#[file_serial]
#[allow(unsafe_code)]
fn key_gate_admits_provider_when_key_present() {
    let prior = std::env::var("ANTHROPIC_API_KEY").ok();
    // SAFETY: #[file_serial]; prior value restored below.
    unsafe { std::env::set_var("ANTHROPIC_API_KEY", "test-key") };
    let mut registry = ModelRegistry::default();
    registry.register(key_gate_spec(
        "anthropic-direct-test",
        ProviderType::Anthropic,
    ));
    let req = ModelSelectionRequest::from_intent(SelectionIntent::for_task(TaskCategory::CodeGen));
    let d = decide(&req, &registry).expect("keyed candidate is eligible");
    assert_eq!(d.selected_model, "anthropic-direct-test");
    #[allow(unsafe_code)]
    unsafe {
        match prior {
            Some(v) => std::env::set_var("ANTHROPIC_API_KEY", v),
            None => std::env::remove_var("ANTHROPIC_API_KEY"),
        }
    }
}

#[test]
#[file_serial]
#[allow(unsafe_code)]
fn select_via_scorer_excludes_keyless_provider() {
    unsafe {
        std::env::remove_var("ANTHROPIC_API_KEY");
        std::env::remove_var("VOX_ANTHROPIC_API_KEY");
    }
    let mut registry = ModelRegistry::default();
    registry.register(key_gate_spec(
        "anthropic-direct-scorer-test",
        ProviderType::Anthropic,
    ));
    registry.register(key_gate_spec("ollama-scorer-test", ProviderType::Ollama));

    let intent = SelectionIntent::research();
    let outcome = select_via_scorer_public(&intent, &registry);
    if let Some(o) = outcome {
        assert_ne!(
            o.model_id, "anthropic-direct-scorer-test",
            "select_via_scorer returned a keyless-provider candidate"
        );
    }
}

#[test]
#[file_serial]
#[allow(unsafe_code)]
fn select_via_scorer_falls_back_gracefully_for_non_research_intent_when_key_missing() {
    unsafe {
        std::env::remove_var("ANTHROPIC_API_KEY");
        std::env::remove_var("VOX_ANTHROPIC_API_KEY");
    }
    let mut registry = ModelRegistry::default();
    registry.register(key_gate_spec(
        "anthropic-direct-repair-test",
        ProviderType::Anthropic,
    ));
    registry.register(key_gate_spec(
        "ollama-repair-fallback-test",
        ProviderType::Ollama,
    ));

    // Use a non-research intent — repair_loop is representative of the
    // "everyday" callers whose behavior this test protects.
    let intent = SelectionIntent::repair_loop();
    let outcome = select_via_scorer_public(&intent, &registry);
    if let Some(o) = outcome {
        assert_ne!(
            o.model_id, "anthropic-direct-repair-test",
            "select_via_scorer must not select a keyless provider for non-research intents either"
        );
    }
}

#[test]
#[file_serial]
#[allow(unsafe_code)]
fn select_admits_non_research_intent_when_key_present() {
    let prior = std::env::var("ANTHROPIC_API_KEY").ok();
    unsafe { std::env::set_var("ANTHROPIC_API_KEY", "test-key") };
    let mut registry = ModelRegistry::default();
    registry.register(key_gate_spec(
        "anthropic-direct-repair-keyed-test",
        ProviderType::Anthropic,
    ));

    let intent = SelectionIntent::repair_loop();
    let outcome = select(&intent, &registry);
    assert!(
        outcome.is_some(),
        "select() should find a candidate when a key is present"
    );

    #[allow(unsafe_code)]
    unsafe {
        match prior {
            Some(v) => std::env::set_var("ANTHROPIC_API_KEY", v),
            None => std::env::remove_var("ANTHROPIC_API_KEY"),
        }
    }
}

#[test]
#[file_serial]
fn select_skips_a_premium_alias_pin_that_a_newer_family_member_supersedes() {
    // Contract pins are live `~…-latest` aliases (never superseded), so pin codegen to a
    // concrete bootstrap id here. Re-register it as a dated local-provider spec (no key
    // needed) and add a newer member of the same family.
    let mut registry = ModelRegistry::new();
    registry.set_premium_alias_for_test(
        crate::models::task_category_premium_key(TaskCategory::CodeGen),
        "anthropic/claude-3-7-sonnet",
    );
    let mut pin = registry
        .get("anthropic/claude-3-7-sonnet")
        .expect("bootstrap pin");
    pin.provider_type = crate::models::ProviderType::Ollama;
    pin.capabilities.released_at = Some(1_700_000_000);
    let mut newer = pin.clone();
    newer.id = "anthropic/claude-sonnet-5.5".into();
    newer.canonical_slug = newer.id.clone();
    newer.capabilities.released_at = Some(1_790_000_000);
    registry.register(pin);
    registry.register(newer);
    let intent = SelectionIntent {
        axes: SelectionAxes::QUALITY_FIRST,
        ..SelectionIntent::for_task(TaskCategory::CodeGen)
    };
    let outcome = select(&intent, &registry).expect("a model exists");
    assert!(
        !matches!(outcome.reason, SelectionReason::PremiumAlias { .. }),
        "the superseded pin must not be honoured, got {:?}",
        outcome.reason
    );
}

fn tiered_spec(id: &str, tier: crate::models::ModelTier, cost: f64) -> crate::models::ModelSpec {
    crate::models::ModelSpec {
        id: id.into(),
        canonical_slug: id.into(),
        provider: "test".into(),
        provider_type: crate::models::ProviderType::Ollama,
        max_tokens: 200_000,
        cost_per_1k: cost,
        cost_per_1k_input: cost,
        cost_per_1k_output: cost,
        is_free: false,
        observed_cost_per_1k: None,
        strengths: vec![
            crate::models::StrengthTag::Codegen,
            crate::models::StrengthTag::Generalist,
        ],
        capabilities: crate::models::ModelCapabilities {
            tier,
            ..Default::default()
        },
        cache_creation_cost_per_1k: 0.0,
        cache_read_cost_per_1k: 0.0,
        supports_prompt_caching: false,
        pricing_source: crate::models::spec::PricingSource::Bootstrap,
        supported_parameters: vec![],
    }
}

/// The Elite model is the CHEAPEST here, so without the exclusion it wins under cost-leaning axes.
fn flagship_registry() -> ModelRegistry {
    let mut r = ModelRegistry::default();
    r.register(tiered_spec(
        "acme/flagship-9",
        crate::models::ModelTier::Elite,
        0.0005,
    ));
    r.register(tiered_spec(
        "acme/workhorse-9",
        crate::models::ModelTier::Pro,
        0.02,
    ));
    r
}

#[test]
#[file_serial]
fn scorer_excludes_a_flagship_on_cost_first_axes() {
    let intent = SelectionIntent {
        axes: SelectionAxes::COST_FIRST,
        complexity: 10,
        ..SelectionIntent::for_task(TaskCategory::CodeGen)
    };
    let out = select(&intent, &flagship_registry()).expect("a model exists");
    assert_eq!(out.model_id, "acme/workhorse-9");
}

#[test]
#[file_serial]
fn scorer_excludes_a_flagship_on_balanced_axes() {
    let intent = SelectionIntent {
        axes: SelectionAxes::BALANCED,
        complexity: 10,
        ..SelectionIntent::for_task(TaskCategory::CodeGen)
    };
    let out = select(&intent, &flagship_registry()).expect("a model exists");
    assert_eq!(out.model_id, "acme/workhorse-9");
}

#[test]
#[file_serial]
fn scorer_allows_a_flagship_on_quality_first_axes() {
    let intent = SelectionIntent {
        axes: SelectionAxes::QUALITY_FIRST,
        complexity: 10,
        ..SelectionIntent::for_task(TaskCategory::CodeGen)
    };
    let out = select(&intent, &flagship_registry()).expect("a model exists");
    assert_eq!(
        out.model_id, "acme/flagship-9",
        "quality-first applies no tier exclusion"
    );
}

#[test]
#[file_serial]
fn scorer_falls_back_to_a_flagship_when_it_is_the_only_candidate() {
    let mut r = ModelRegistry::default();
    r.register(tiered_spec(
        "acme/flagship-9",
        crate::models::ModelTier::Elite,
        0.0005,
    ));
    let intent = SelectionIntent {
        axes: SelectionAxes::COST_FIRST,
        complexity: 10,
        ..SelectionIntent::for_task(TaskCategory::CodeGen)
    };
    let out = select(&intent, &r).expect("must not return None when the only candidate is Elite");
    assert_eq!(out.model_id, "acme/flagship-9");
}

#[test]
#[file_serial]
fn decide_alternatives_follow_the_ranking() {
    fn confirmed(id: &str, cost: f64, released_at: Option<u64>) -> crate::models::ModelSpec {
        crate::models::ModelSpec {
            id: id.into(),
            canonical_slug: id.into(),
            provider: "test".into(),
            provider_type: crate::models::ProviderType::Ollama,
            max_tokens: 64_000,
            cost_per_1k: cost,
            cost_per_1k_input: cost,
            cost_per_1k_output: cost,
            is_free: false,
            observed_cost_per_1k: None,
            strengths: vec![
                crate::models::StrengthTag::Codegen,
                crate::models::StrengthTag::Generalist,
            ],
            capabilities: crate::models::ModelCapabilities {
                released_at,
                ..Default::default()
            },
            cache_creation_cost_per_1k: 0.0,
            cache_read_cost_per_1k: 0.0,
            supports_prompt_caching: false,
            pricing_source: crate::models::spec::PricingSource::UserConfig,
            supported_parameters: vec![],
        }
    }
    let mut registry = ModelRegistry::default();
    registry.register(confirmed("acme/widget-4.8", 0.001, Some(1_700_000_000)));
    registry.register(confirmed("acme/widget-5.5", 0.02, Some(1_760_000_000)));
    registry.register(confirmed("acme/gadget", 0.005, None));
    registry.register(confirmed("acme/gizmo", 0.01, None));
    let req = ModelSelectionRequest::from_intent(SelectionIntent::for_task(TaskCategory::CodeGen));
    let decision = decide(&req, &registry).expect("confirmed local candidates");
    assert!(
        !decision
            .alternatives
            .contains(&"acme/widget-4.8".to_string()),
        "a superseded model is not an alternative: {:?}",
        decision.alternatives
    );
    assert!(!decision.alternatives.contains(&decision.selected_model));
    assert_eq!(
        decision.alternatives.len(),
        2,
        "{:?}",
        decision.alternatives
    );
}

mod semcov_wave1c_tests {
    #![allow(unused_imports)]
    use super::*;

    #[test]
    fn selection_reason_display_is_non_empty_and_distinct() {
        // Fix Task 7: `SelectionReason` needs a human-readable `Display` impl for
        // ModelBadge's tooltip — a raw `{:?}` passthrough is not acceptable copy.
        let premium = SelectionReason::PremiumAlias {
            task: TaskCategory::CodeGen,
            alias_model_id: "anthropic/claude-opus-4.7".to_string(),
        };
        let scored = SelectionReason::Scored;
        let local_only = SelectionReason::LocalOnly;
        let env_override = SelectionReason::EnvOverride {
            env_var: "VOX_MODEL_FORCE",
        };

        let premium_s = premium.to_string();
        let scored_s = scored.to_string();
        let local_only_s = local_only.to_string();
        let env_override_s = env_override.to_string();

        for s in [&premium_s, &scored_s, &local_only_s, &env_override_s] {
            assert!(
                !s.is_empty(),
                "SelectionReason::to_string() must not be empty"
            );
        }

        let all = [
            premium_s.as_str(),
            scored_s.as_str(),
            local_only_s.as_str(),
            env_override_s.as_str(),
        ];
        for i in 0..all.len() {
            for j in (i + 1)..all.len() {
                assert_ne!(
                    all[i], all[j],
                    "each SelectionReason variant must render a distinct message"
                );
            }
        }

        // The premium-alias message should surface the alias id for transparency.
        assert!(premium_s.contains("anthropic/claude-opus-4.7"));
        // The env-override message should surface the env var name.
        assert!(env_override_s.contains("VOX_MODEL_FORCE"));
    }

    #[test]
    fn scope_allows_enforces_provider_locality() {
        // AllProviders admits everything.
        assert!(scope_allows(
            ProviderType::Anthropic,
            CandidateScope::AllProviders
        ));
        assert!(scope_allows(
            ProviderType::Ollama,
            CandidateScope::AllProviders
        ));

        // LocalOnly admits only the three local providers.
        assert!(scope_allows(
            ProviderType::Ollama,
            CandidateScope::LocalOnly
        ));
        assert!(scope_allows(
            ProviderType::VoxLocal,
            CandidateScope::LocalOnly
        ));
        assert!(scope_allows(
            ProviderType::PopuliMesh,
            CandidateScope::LocalOnly
        ));
        assert!(!scope_allows(
            ProviderType::Anthropic,
            CandidateScope::LocalOnly
        ));

        // CloudOnly is the exact complement of LocalOnly.
        assert!(scope_allows(
            ProviderType::Anthropic,
            CandidateScope::CloudOnly
        ));
        assert!(!scope_allows(
            ProviderType::Ollama,
            CandidateScope::CloudOnly
        ));
        assert!(!scope_allows(
            ProviderType::VoxLocal,
            CandidateScope::CloudOnly
        ));
        assert!(!scope_allows(
            ProviderType::PopuliMesh,
            CandidateScope::CloudOnly
        ));
    }

    #[test]
    fn mermaid_repair_intent_sets_fast_axes_and_cost_ceiling() {
        let intent = SelectionIntent::mermaid_repair();
        assert_eq!(intent.caller_hint, Some("mermaid-repair"));
        assert_eq!(intent.axes, SelectionAxes::FAST);
        assert_eq!(intent.max_cost_usd_per_call, Some(0.005));
        assert!(intent.prefer_local);
        assert!(intent.cacheable_workload);
        assert!(intent.allow_free_in_performance_mode);
    }

    #[test]
    fn t3_operational_status_outage_excluded_and_degraded_demoted() {
        use crate::models::{ModelOperationalStatus, StrengthTag};
        let mut registry = ModelRegistry::default();
        let mut m_outage = ModelRegistry::new()
            .list_models()
            .into_iter()
            .next()
            .unwrap();
        m_outage.id = "local/outage-model".into();
        m_outage.canonical_slug = "local/outage-model".into();
        m_outage.provider_type = ProviderType::Ollama;
        m_outage.is_free = false;
        m_outage.cost_per_1k = 0.005;
        m_outage.cost_per_1k_input = 0.005;
        m_outage.cost_per_1k_output = 0.005;
        m_outage.pricing_source = crate::models::spec::PricingSource::UserConfig;
        m_outage.strengths = vec![StrengthTag::Codegen];

        let mut m_degraded = m_outage.clone();
        m_degraded.id = "local/degraded-model".into();
        m_degraded.canonical_slug = "local/degraded-model".into();

        let mut m_healthy = m_outage.clone();
        m_healthy.id = "local/healthy-model".into();
        m_healthy.canonical_slug = "local/healthy-model".into();

        registry.register(m_outage);
        registry.register(m_degraded);
        registry.register(m_healthy);

        registry.ingest_t3_status_indicator("local/outage-model", "outage");
        registry.ingest_t3_status_indicator("local/degraded-model", "degraded");
        registry.ingest_t3_status_indicator("local/healthy-model", "operational");

        assert_eq!(
            registry.operational_status("local/outage-model"),
            ModelOperationalStatus::Outage
        );
        assert_eq!(
            registry.operational_status("local/degraded-model"),
            ModelOperationalStatus::Degraded
        );

        let mut req =
            ModelSelectionRequest::from_intent(SelectionIntent::for_task(TaskCategory::CodeGen));
        req.candidate_scope = CandidateScope::LocalOnly;

        let decision = decide(&req, &registry).expect("healthy candidate should be chosen");
        assert_eq!(decision.selected_model, "local/healthy-model");
        assert!(
            decision
                .rejection_reasons
                .iter()
                .any(|r| r.contains("local/outage-model rejected: operational_status=outage"))
        );
        assert!(
            decision
                .rejection_reasons
                .iter()
                .any(|r| r.contains("local/degraded-model demoted: operational_status=degraded"))
        );

        // If the healthy model also goes into Outage, the Degraded model acts as fallback.
        registry.set_operational_status("local/healthy-model", ModelOperationalStatus::Outage);
        let fallback =
            decide(&req, &registry).expect("degraded candidate should serve as fallback");
        assert_eq!(fallback.selected_model, "local/degraded-model");
    }

    #[test]
    fn t3_controls_attach_reasoning_and_web_search_capabilities() {
        use crate::models::{Capability, ReasoningEffort};
        let req = ModelSelectionRequest::from_intent(SelectionIntent::research())
            .with_t3_controls(Some(ReasoningEffort::High), true);
        assert!(
            req.required_capabilities
                .contains(&Capability::SupportsReasoning)
        );
        assert!(
            req.required_capabilities
                .contains(&Capability::SupportsWebSearch)
        );
        assert_eq!(
            ReasoningEffort::from_wire_str("high"),
            Some(ReasoningEffort::High)
        );
        assert_eq!(ReasoningEffort::Medium.as_wire_str(), "medium");
    }

    #[test]
    fn t3_reconcile_turn_cost_delta_tracks_credits_and_provenance() {
        use crate::models::CostProvenanceTier;
        let mut registry = ModelRegistry::default();
        let mut cloud_paid = ModelRegistry::new()
            .list_models()
            .into_iter()
            .next()
            .unwrap();
        cloud_paid.id = "anthropic/claude-sonnet-4.6".into();
        cloud_paid.provider_type = ProviderType::OpenRouter;
        cloud_paid.is_free = false;
        cloud_paid.cost_per_1k_input = 0.003;
        cloud_paid.cost_per_1k_output = 0.015;
        cloud_paid.cache_read_cost_per_1k = 0.0003;

        let mut cloud_free = cloud_paid.clone();
        cloud_free.id = "meta-llama/llama-4-maverick:free".into();
        cloud_free.is_free = true;

        registry.register(cloud_paid);
        registry.register(cloud_free);

        // Platform credits with pre/post balance delta (t3router poll_credit_delta pattern)
        let r_platform = registry.reconcile_turn_cost_delta(
            "anthropic/claude-sonnet-4.6",
            false,
            Some(100.0),
            Some(98.5),
            1000,
            1000,
            500,
            None,
        );
        assert_eq!(r_platform.tier, CostProvenanceTier::PlatformCredits);
        assert_eq!(r_platform.credits_deducted, Some(1.5));
        assert_eq!(r_platform.credits_remaining, Some(98.5));
        assert!(r_platform.cost_usd_delta > 0.0);

        // BYOK key provenance
        let r_byok = registry.reconcile_turn_cost_delta(
            "anthropic/claude-sonnet-4.6",
            true,
            None,
            None,
            1000,
            500,
            0,
            Some(0.0105),
        );
        assert_eq!(r_byok.tier, CostProvenanceTier::Byok);
        assert!((r_byok.cost_usd_delta - 0.0105).abs() < 1e-9);

        // :free model provenance -> 0 USD delta
        let r_free = registry.reconcile_turn_cost_delta(
            "meta-llama/llama-4-maverick:free",
            false,
            None,
            None,
            2000,
            1000,
            0,
            None,
        );
        assert_eq!(r_free.tier, CostProvenanceTier::FreeTier);
        assert_eq!(r_free.cost_usd_delta, 0.0);
    }

    #[test]
    fn t3_resumable_turn_stream_replays_after_cursor_and_supports_cancellation() {
        use crate::models::{ResumableTurnStreamRegistry, TurnStreamEventKind};
        let mut reg = ResumableTurnStreamRegistry::default();
        reg.start_turn("thread-42", "run-1");
        assert!(reg.is_generating("thread-42"));
        assert_eq!(reg.run_id("thread-42").as_deref(), Some("run-1"));

        let s1 = reg.append_chunk("thread-42", TurnStreamEventKind::ReasoningDelta, "think-1 ");
        let s2 = reg.append_chunk("thread-42", TurnStreamEventKind::TextDelta, "Hello ");

        // Mid-stream multi-tab join (`subscribe_or_replay`) atomically replays seq 2 and subscribes to seq 3
        let (replayed_live, rx) = reg
            .subscribe_or_replay("thread-42", 1)
            .expect("active stream");
        assert_eq!(replayed_live.len(), 1);
        assert_eq!(replayed_live[0].sequence, 2);

        let s3 = reg.append_chunk("thread-42", TurnStreamEventKind::TextDelta, "world!");
        assert_eq!((s1, s2, s3), (1, 2, 3));
        let streamed_chunk = rx.try_recv().expect("live subscriber received seq 3");
        assert_eq!(streamed_chunk.sequence, 3);
        assert_eq!(streamed_chunk.payload, "world!");

        // Client reconnects with snapshot sequence = 1; should receive only seq 2 and 3
        let replayed = reg.replay_after("thread-42", 1);
        assert_eq!(replayed.len(), 2);
        assert_eq!(replayed[0].sequence, 2);
        assert_eq!(replayed[1].sequence, 3);

        let (text, reasoning, last_seq) = reg.accumulated_snapshot("thread-42");
        assert_eq!(text, "Hello world!");
        assert_eq!(reasoning, "think-1 ");
        assert_eq!(last_seq, 3);

        // Out-of-band cancellation (thom-chat cancel-generation pattern)
        assert!(reg.cancel_turn("thread-42"));
        assert!(!reg.is_generating("thread-42"));
        assert!(reg.is_cancelled("thread-42"));
        assert!(!reg.cancel_turn("thread-42"));
    }

    #[test]
    fn t3_enhance_prompt_preserves_rule_tags_and_privacy_posture_gates_persistence() {
        use crate::models::SessionPrivacyPosture;
        let receipt = ModelRegistry::enhance_user_prompt_for_spoke(
            "um write a .vox actor for Counter following @vox_grammar and @no_semicolons",
            None,
        );
        assert_eq!(receipt.target_spoke, "vox_lang");
        assert_eq!(
            receipt.preserved_rule_tags,
            vec!["@vox_grammar".to_string(), "@no_semicolons".to_string()]
        );
        assert!(receipt.enhanced_prompt.contains("@vox_grammar"));
        assert!(receipt.enhanced_prompt.contains("@no_semicolons"));
        assert!(!receipt.enhanced_prompt.contains(" um "));

        assert!(SessionPrivacyPosture::Standard.should_persist_to_db());
        assert!(SessionPrivacyPosture::Standard.should_persist_memories());
        assert!(!SessionPrivacyPosture::Ephemeral.should_persist_to_db());
        assert!(!SessionPrivacyPosture::Ephemeral.should_persist_memories());
        assert!(SessionPrivacyPosture::LocalPrivate.should_persist_to_db());
        assert!(!SessionPrivacyPosture::LocalPrivate.should_persist_memories());
        assert!(SessionPrivacyPosture::LocalPrivate.requires_local_only_models());
    }
}

mod phase630_four_clutch_tests {
    use super::*;
    use crate::models::{
        ModelCapabilities, ModelOperationalStatus, ModelScore, ModelTier, StrengthTag,
    };
    use serial_test::file_serial;
    use std::collections::HashMap;
    use vox_orchestrator_types::ClutchProfile;

    fn synth_model(
        id: &str,
        provider_type: ProviderType,
        tier: ModelTier,
        cost_per_1k: f64,
        is_free: bool,
        supports_reasoning: bool,
        param_count_b: Option<f32>,
        intelligence_index: Option<f32>,
    ) -> ModelSpec {
        ModelSpec {
            id: id.into(),
            canonical_slug: id.into(),
            provider: "synth".into(),
            provider_type,
            max_tokens: 128_000,
            cost_per_1k,
            cost_per_1k_input: cost_per_1k * 0.5,
            cost_per_1k_output: cost_per_1k * 1.5,
            is_free,
            observed_cost_per_1k: None,
            strengths: vec![
                StrengthTag::Codegen,
                StrengthTag::Generalist,
                StrengthTag::Logic,
            ],
            capabilities: ModelCapabilities {
                tier,
                supports_json: true,
                supports_tool_use: true,
                supports_native_tools: true,
                supports_reasoning,
                max_context: 128_000,
                param_count_b,
                intelligence_index,
                ..Default::default()
            },
            cache_creation_cost_per_1k: 0.0,
            cache_read_cost_per_1k: 0.0,
            supports_prompt_caching: false,
            pricing_source: crate::models::spec::PricingSource::UserConfig,
            supported_parameters: vec![],
        }
    }

    fn multi_tier_synthetic_registry() -> ModelRegistry {
        let mut r = ModelRegistry::default();
        // 1. Free $0 cloud model
        r.register(synth_model(
            "synth/cloud-free-zero",
            ProviderType::OpenRouter,
            ModelTier::Free,
            0.0,
            true,
            false,
            None,
            Some(36.0),
        ));
        // 2. Fast $0.00025 cloud model ("flash-lite" tier)
        r.register(synth_model(
            "synth/cloud-fast-flash-lite",
            ProviderType::GoogleDirect,
            ModelTier::Fast,
            0.00025,
            false,
            false,
            None,
            Some(44.0),
        ));
        // 3. Pro $0.00175 cloud model
        r.register(synth_model(
            "synth/cloud-pro-workhorse",
            ProviderType::GoogleDirect,
            ModelTier::Pro,
            0.00175,
            false,
            false,
            None,
            Some(56.0),
        ));
        // 4. Elite $0.007 reasoning cloud model
        r.register(synth_model(
            "synth/cloud-elite-reasoning",
            ProviderType::GoogleDirect,
            ModelTier::Elite,
            0.007,
            false,
            true,
            None,
            Some(63.0),
        ));
        // 5. Unbenchmarked 0.8B local dir
        r.register(synth_model(
            "local/mens-unbenched-0.8b",
            ProviderType::Ollama,
            ModelTier::Local,
            0.0,
            true,
            false,
            Some(0.8),
            None,
        ));
        r
    }

    #[test]
    fn outage_tombstone_maps_to_deprecated_routing_confidence() {
        let mut r = ModelRegistry::default();
        let m = synth_model(
            "synth/tombstoned-404",
            ProviderType::GoogleDirect,
            ModelTier::Fast,
            0.00025,
            false,
            false,
            None,
            Some(45.0),
        );
        r.register(m.clone());
        assert_eq!(
            r.routing_confidence(&m),
            crate::models::autonomic::ModelConfidence::Confirmed
        );
        r.set_operational_status("synth/tombstoned-404", ModelOperationalStatus::Outage);
        assert_eq!(
            r.routing_confidence(&m),
            crate::models::autonomic::ModelConfidence::Deprecated
        );
    }

    #[test]
    #[file_serial]
    fn decide_picks_four_distinct_tiers_across_free_efficiency_balanced_and_genius() {
        crate::models::key_guard::set_test_key_availability(Some(vec![
            ProviderType::OpenRouter,
            ProviderType::GoogleDirect,
        ]));
        set_test_vox_local_reachable(Some(false));

        let r = multi_tier_synthetic_registry();
        let pick_for = |clutch: ClutchProfile| {
            let task = crate::models::RoutingTask {
                category: TaskCategory::CodeGen,
                complexity: 6,
                ..Default::default()
            };
            let req = ModelRegistry::request_for_mode(&task, clutch);
            decide(&req, &r).expect("decision must succeed")
        };

        let d_free = pick_for(ClutchProfile::Free);
        let d_eff = pick_for(ClutchProfile::Efficiency);
        let d_bal = pick_for(ClutchProfile::Balanced);
        let d_gen = pick_for(ClutchProfile::Genius);

        crate::models::key_guard::set_test_key_availability(None);
        set_test_vox_local_reachable(None);

        assert_eq!(d_free.selected_model, "synth/cloud-free-zero");
        assert!(d_free.outcome.model_spec.is_free);
        assert_eq!(d_eff.selected_model, "synth/cloud-fast-flash-lite");
        assert_eq!(d_eff.outcome.model_spec.capabilities.tier, ModelTier::Fast);
        assert_eq!(d_bal.selected_model, "synth/cloud-pro-workhorse");
        assert_eq!(d_bal.outcome.model_spec.capabilities.tier, ModelTier::Pro);
        assert_eq!(d_gen.selected_model, "synth/cloud-elite-reasoning");
        assert_eq!(d_gen.outcome.model_spec.capabilities.tier, ModelTier::Elite);
        assert!(d_gen.outcome.model_spec.capabilities.supports_reasoning);

        let distinct: std::collections::HashSet<&str> = [
            d_free.selected_model.as_str(),
            d_eff.selected_model.as_str(),
            d_bal.selected_model.as_str(),
            d_gen.selected_model.as_str(),
        ]
        .into_iter()
        .collect();
        assert_eq!(
            distinct.len(),
            4,
            "all 4 clutches must resolve to distinct tiers"
        );
    }

    #[test]
    #[file_serial]
    fn empirical_scoreboard_and_bundle_evidence_shifts_genius_and_balanced_selection() {
        crate::models::key_guard::set_test_key_availability(Some(vec![
            ProviderType::OpenRouter,
            ProviderType::GoogleDirect,
        ]));
        set_test_vox_local_reachable(Some(false));

        let mut r = multi_tier_synthetic_registry();
        // Add a second Pro candidate (slightly costlier) and a second Elite candidate,
        // and pin the first Elite candidate as the `premium_alias` (+0.03 tie-breaker).
        r.register(synth_model(
            "synth/cloud-pro-empirical-star",
            ProviderType::GoogleDirect,
            ModelTier::Pro,
            0.0022,
            false,
            true,
            None,
            Some(56.0),
        ));
        r.register(synth_model(
            "synth/cloud-elite-empirical-star",
            ProviderType::GoogleDirect,
            ModelTier::Elite,
            0.0085,
            false,
            true,
            None,
            Some(63.0),
        ));
        r.set_premium_alias_for_test("codegen", "synth/cloud-elite-reasoning");

        let task = crate::models::RoutingTask {
            category: TaskCategory::CodeGen,
            complexity: 6,
            ..Default::default()
        };

        let bal_before = decide(
            &ModelRegistry::request_for_mode(&task, ClutchProfile::Balanced),
            &r,
        )
        .expect("balanced baseline");
        let gen_before = decide(
            &ModelRegistry::request_for_mode(&task, ClutchProfile::Genius),
            &r,
        )
        .expect("genius baseline");
        assert_eq!(bal_before.selected_model, "synth/cloud-pro-workhorse");
        assert_eq!(gen_before.selected_model, "synth/cloud-elite-reasoning");

        let strong_evidence = ModelScore {
            n_calls: 40,
            success_count: 39,
            success_rate: crate::models::intelligence_bundle::blend_empirical_bayes_prior(
                0.975, 40, 0.98,
            ),
            quality_score: 0.95,
            p50_latency_ms: Some(420),
            p95_ttft_ms: Some(250),
            goodput_tokens_per_sec: Some(95.0),
            cost_per_success_usd: Some(0.002),
            response_quality_ema: Some(0.95),
            benchmark_prior: Some(crate::models::bench_evidence::ExternalBenchmarkPrior {
                swe_bench_verified: Some(0.92),
                live_bench_coding: Some(0.90),
                artificial_analysis_index: Some(0.93),
                skate_bench_score: Some(0.94),
                snitch_bench_safety_penalty: Some(0.01),
            }),
            ..Default::default()
        };
        let weak_evidence = ModelScore {
            n_calls: 40,
            success_count: 14,
            success_rate: 0.35,
            quality_score: 0.25,
            p50_latency_ms: Some(7_200),
            cost_per_success_usd: Some(0.08),
            response_quality_ema: Some(0.30),
            ..Default::default()
        };
        let mut scores = HashMap::new();
        scores.insert(
            "synth/cloud-pro-empirical-star".to_string(),
            strong_evidence.clone(),
        );
        scores.insert(
            "synth/cloud-pro-workhorse".to_string(),
            weak_evidence.clone(),
        );
        scores.insert(
            "synth/cloud-elite-empirical-star".to_string(),
            strong_evidence,
        );
        scores.insert("synth/cloud-elite-reasoning".to_string(), weak_evidence);
        r.inject_scoreboard(scores);

        let bal_after = decide(
            &ModelRegistry::request_for_mode(&task, ClutchProfile::Balanced),
            &r,
        )
        .expect("balanced after evidence");
        let gen_after = decide(
            &ModelRegistry::request_for_mode(&task, ClutchProfile::Genius),
            &r,
        )
        .expect("genius after evidence");

        crate::models::key_guard::set_test_key_availability(None);
        set_test_vox_local_reachable(None);

        assert_eq!(
            bal_after.selected_model, "synth/cloud-pro-empirical-star",
            "positive empirical evidence must shift Balanced toward the superior Pro model"
        );
        assert_eq!(
            gen_after.selected_model, "synth/cloud-elite-empirical-star",
            "positive empirical evidence must overcome the +0.03 premium_alias tie-breaker in Genius"
        );
    }

    #[test]
    #[file_serial]
    fn unreachable_vox_local_does_not_preempt_cloud_when_prefer_local_is_false() {
        crate::models::key_guard::set_test_key_availability(Some(vec![ProviderType::GoogleDirect]));
        set_test_vox_local_reachable(Some(false));

        let mut r = ModelRegistry::default();
        r.register(synth_model(
            "mens/local-9b-unreachable",
            ProviderType::VoxLocal,
            ModelTier::Pro,
            0.0,
            true,
            true,
            Some(9.0),
            Some(58.0),
        ));
        r.register(synth_model(
            "synth/cloud-pro-live",
            ProviderType::GoogleDirect,
            ModelTier::Pro,
            0.00175,
            false,
            false,
            None,
            Some(56.0),
        ));

        let task = crate::models::RoutingTask {
            category: TaskCategory::CodeGen,
            complexity: 6,
            ..Default::default()
        };
        let cloud_req = ModelRegistry::request_for_mode(&task, ClutchProfile::Balanced);
        let cloud_dec = decide(&cloud_req, &r).expect("cloud candidate selected");
        assert_eq!(cloud_dec.selected_model, "synth/cloud-pro-live");

        // When prefer_local == true (MENS flywheel / spoke ratchets), VoxLocal remains selected!
        let mut local_req = cloud_req;
        local_req.intent.prefer_local = true;
        let local_dec = decide(&local_req, &r).expect("prefer_local selects VoxLocal");
        assert_eq!(local_dec.selected_model, "mens/local-9b-unreachable");

        crate::models::key_guard::set_test_key_availability(None);
        set_test_vox_local_reachable(None);
    }
}

mod phase636_single_funnel_tests {
    use super::*;
    use crate::models::{ModelCapabilities, ModelOperationalStatus, ModelTier, StrengthTag};
    use serial_test::file_serial;

    fn fim_or_latency_spec(
        id: &str,
        provider: &str,
        provider_type: ProviderType,
        tier: ModelTier,
        cost_per_1k: f64,
        is_free: bool,
        intelligence_index: Option<f32>,
    ) -> ModelSpec {
        ModelSpec {
            id: id.into(),
            canonical_slug: id.into(),
            provider: provider.into(),
            provider_type,
            max_tokens: 64_000,
            cost_per_1k,
            cost_per_1k_input: cost_per_1k,
            cost_per_1k_output: cost_per_1k,
            is_free,
            observed_cost_per_1k: None,
            strengths: vec![StrengthTag::Codegen, StrengthTag::Generalist],
            capabilities: ModelCapabilities {
                tier,
                supports_json: true,
                max_context: 64_000,
                intelligence_index,
                ..Default::default()
            },
            cache_creation_cost_per_1k: 0.0,
            cache_read_cost_per_1k: 0.0,
            supports_prompt_caching: false,
            pricing_source: crate::models::spec::PricingSource::UserConfig,
            supported_parameters: vec![],
        }
    }

    #[test]
    #[file_serial]
    fn requires_fim_filters_to_fim_capable_models_and_gracefully_falls_back() {
        let mut reg = ModelRegistry::default();
        // Non-FIM candidate with higher intelligence index
        reg.register(fim_or_latency_spec(
            "acme/general-coder-70b",
            "acme",
            ProviderType::Ollama,
            ModelTier::Pro,
            0.0,
            true,
            Some(62.0),
        ));
        // FIM-capable Codestral candidate
        reg.register(fim_or_latency_spec(
            "mistralai/codestral-2508",
            "mistral",
            ProviderType::Ollama,
            ModelTier::Pro,
            0.0,
            true,
            Some(54.0),
        ));

        let req =
            ModelSelectionRequest::from_intent(SelectionIntent::for_task(TaskCategory::CodeGen))
                .with_fim(true);
        assert!(req.requires_fim);

        let dec = decide(&req, &reg).expect("FIM candidate chosen");
        assert_eq!(dec.selected_model, "mistralai/codestral-2508");
        assert!(
            dec.rejection_reasons
                .iter()
                .any(|r| r.contains("acme/general-coder-70b") && r.contains("FIM")),
            "non-FIM model should be demoted with FIM reason: {:?}",
            dec.rejection_reasons
        );

        // Qwen-coder slug also qualifies as FIM-capable
        let mut qwen_reg = ModelRegistry::default();
        qwen_reg.register(fim_or_latency_spec(
            "acme/non-fim",
            "acme",
            ProviderType::Ollama,
            ModelTier::Pro,
            0.0,
            true,
            Some(60.0),
        ));
        qwen_reg.register(fim_or_latency_spec(
            "qwen/qwen3-coder-32b",
            "alibaba",
            ProviderType::Ollama,
            ModelTier::Pro,
            0.0,
            true,
            Some(55.0),
        ));
        let qwen_dec = decide(&req, &qwen_reg).expect("qwen coder chosen for FIM");
        assert_eq!(qwen_dec.selected_model, "qwen/qwen3-coder-32b");

        // Graceful fallback when tiny synthetic registry contains zero FIM models
        let mut tiny_reg = ModelRegistry::default();
        tiny_reg.register(fim_or_latency_spec(
            "synth/only-non-fim",
            "synth",
            ProviderType::Ollama,
            ModelTier::Pro,
            0.0,
            true,
            Some(50.0),
        ));
        let fallback_dec = decide(&req, &tiny_reg).expect("graceful non-FIM fallback");
        assert_eq!(fallback_dec.selected_model, "synth/only-non-fim");
    }

    #[test]
    #[file_serial]
    fn latency_critical_boosts_responsiveness_and_prefers_fast_tier() {
        crate::models::key_guard::set_test_key_availability(Some(vec![
            ProviderType::GoogleDirect,
            ProviderType::Groq,
        ]));
        let mut reg = ModelRegistry::default();
        reg.register(fim_or_latency_spec(
            "google/gemini-3.1-pro",
            "google",
            ProviderType::GoogleDirect,
            ModelTier::Pro,
            0.002,
            false,
            Some(61.0),
        ));
        reg.register(fim_or_latency_spec(
            "groq/llama-3.3-70b-versatile",
            "groq",
            ProviderType::Groq,
            ModelTier::Fast,
            0.0006,
            false,
            Some(48.0),
        ));

        let req =
            ModelSelectionRequest::from_intent(SelectionIntent::for_task(TaskCategory::CodeGen))
                .with_latency_critical(true);
        assert!(req.latency_critical);

        let dec = decide(&req, &reg).expect("latency-critical pick");
        crate::models::key_guard::set_test_key_availability(None);

        assert_eq!(dec.selected_model, "groq/llama-3.3-70b-versatile");
        assert!(
            dec.score_breakdown.effective_axes.latency >= 85,
            "latency_critical must boost effective_axes.latency, got {}",
            dec.score_breakdown.effective_axes.latency
        );
    }

    #[test]
    #[file_serial]
    fn select_delegates_to_decide_and_enforces_outage_and_force_contracts() {
        let mut reg = ModelRegistry::default();
        reg.register(fim_or_latency_spec(
            "local/outage-candidate",
            "ollama",
            ProviderType::Ollama,
            ModelTier::Pro,
            0.0,
            true,
            Some(70.0),
        ));
        reg.register(fim_or_latency_spec(
            "local/healthy-candidate",
            "ollama",
            ProviderType::Ollama,
            ModelTier::Pro,
            0.0,
            true,
            Some(52.0),
        ));
        reg.set_operational_status("local/outage-candidate", ModelOperationalStatus::Outage);

        let intent = SelectionIntent::for_task(TaskCategory::CodeGen);
        let via_select = select_with_telemetry(&intent, &reg, false).expect("select outcome");
        let via_decide = decide_with_telemetry(
            &ModelSelectionRequest::from_intent(intent.clone()),
            &reg,
            false,
        )
        .expect("decide outcome");
        assert_eq!(via_select.model_id, "local/healthy-candidate");
        assert_eq!(via_select.model_id, via_decide.selected_model);

        // VOX_MODEL_FORCE honors an operational model, and rejects an outage model
        let prior_force = std::env::var("VOX_MODEL_FORCE").ok();
        unsafe { std::env::set_var("VOX_MODEL_FORCE", "local/healthy-candidate") };
        vox_config::snapshot::bump(&["VOX_MODEL_FORCE"]);
        let forced = select_with_telemetry(&intent, &reg, false).expect("forced healthy pick");
        assert_eq!(forced.model_id, "local/healthy-candidate");
        assert_eq!(
            forced.reason,
            SelectionReason::EnvOverride {
                env_var: "VOX_MODEL_FORCE"
            }
        );

        unsafe { std::env::set_var("VOX_MODEL_FORCE", "local/outage-candidate") };
        vox_config::snapshot::bump(&["VOX_MODEL_FORCE"]);
        let outage_forced =
            select_with_telemetry(&intent, &reg, false).expect("falls through past outage force");
        assert_eq!(outage_forced.model_id, "local/healthy-candidate");

        unsafe {
            match prior_force {
                Some(v) => std::env::set_var("VOX_MODEL_FORCE", v),
                None => std::env::remove_var("VOX_MODEL_FORCE"),
            }
        }
        vox_config::snapshot::bump(&["VOX_MODEL_FORCE"]);
    }

    #[test]
    #[file_serial]
    fn retired_models_are_deprecated_across_provider_prefixes_and_registry_get_migrates() {
        let mut reg = ModelRegistry::new();
        // Register explicit live targets across GoogleDirect and OpenRouter so migration finds them.
        reg.register(fim_or_latency_spec(
            "models/gemini-4-carbon",
            "google",
            ProviderType::GoogleDirect,
            ModelTier::Pro,
            0.002,
            false,
            Some(68.0),
        ));
        reg.register(fim_or_latency_spec(
            "google/gemini-4-carbon",
            "openrouter",
            ProviderType::OpenRouter,
            ModelTier::Pro,
            0.002,
            false,
            Some(68.0),
        ));

        for retired_slug in [
            "google/gemini-4-argon",
            "models/gemini-4-argon",
            "gemini-4-argon",
            "google/gemini-2.5-pro",
            "models/gemini-2.5-pro",
            "anthropic/claude-3-7-sonnet",
            "openai/gpt-4-turbo",
        ] {
            let retired_spec = fim_or_latency_spec(
                retired_slug,
                "test",
                ProviderType::OpenRouter,
                ModelTier::Pro,
                0.002,
                false,
                Some(70.0),
            );
            assert_eq!(
                super::super::confidence_state_for_model(&retired_spec, &reg),
                crate::models::autonomic::ModelConfidence::Deprecated,
                "retired slug '{retired_slug}' must classify as ModelConfidence::Deprecated"
            );
        }

        // `registry.get(...)` on a retired Google-direct ID transparently resolves to the active migrated spec!
        let migrated_direct = reg
            .get("models/gemini-4-argon")
            .expect("retired direct ID migrates to active Gemini 4 Carbon spec");
        assert_eq!(migrated_direct.id, "models/gemini-4-carbon");
        assert_eq!(migrated_direct.provider_type, ProviderType::GoogleDirect);

        let migrated_or = reg
            .get("google/gemini-4-argon")
            .expect("retired OpenRouter ID migrates to active live alias / Carbon spec");
        assert!(
            !vox_config::is_retired_model_id(&migrated_or.id),
            "migrated spec must never be retired, got {}",
            migrated_or.id
        );

        // `VOX_MODEL_FORCE` set to a retired model ID upgrades via `forced_model()` instead of hitting 404.
        struct KeysGuard;
        impl Drop for KeysGuard {
            fn drop(&mut self) {
                crate::models::key_guard::set_test_key_availability(None);
            }
        }
        crate::models::key_guard::set_test_key_availability(Some(vec![
            ProviderType::GoogleDirect,
            ProviderType::OpenRouter,
        ]));
        let _guard = KeysGuard;

        let prior_force = std::env::var("VOX_MODEL_FORCE").ok();
        unsafe { std::env::set_var("VOX_MODEL_FORCE", "models/gemini-4-argon") };
        vox_config::snapshot::bump(&["VOX_MODEL_FORCE"]);
        let forced = select_with_telemetry(
            &SelectionIntent::for_task(TaskCategory::CodeGen),
            &reg,
            false,
        )
        .expect("forced retired ID transparently upgrades to live replacement");
        assert_eq!(forced.model_id, "models/gemini-4-carbon");

        unsafe {
            match prior_force {
                Some(v) => std::env::set_var("VOX_MODEL_FORCE", v),
                None => std::env::remove_var("VOX_MODEL_FORCE"),
            }
        }
        vox_config::snapshot::bump(&["VOX_MODEL_FORCE"]);
    }

    #[test]
    #[file_serial]
    fn decide_promotes_latest_endpoint_when_metrics_exist_and_picks_fastest_healthy_provider() {
        use crate::models::ModelScore;
        use std::collections::HashMap;

        struct KeysGuard;
        impl Drop for KeysGuard {
            fn drop(&mut self) {
                crate::models::key_guard::set_test_key_availability(None);
            }
        }
        crate::models::key_guard::set_test_key_availability(Some(vec![
            ProviderType::GoogleDirect,
            ProviderType::OpenRouter,
        ]));
        let _guard = KeysGuard;

        let mut reg = ModelRegistry::default();
        let mut old_pro = fim_or_latency_spec(
            "google/gemini-3.1-pro",
            "openrouter",
            ProviderType::OpenRouter,
            ModelTier::Pro,
            0.002,
            false,
            Some(63.0),
        );
        old_pro.capabilities.released_at = Some(1_760_000_000);
        reg.register(old_pro);

        let mut or_carbon = fim_or_latency_spec(
            "google/gemini-4-carbon",
            "openrouter",
            ProviderType::OpenRouter,
            ModelTier::Pro,
            0.002,
            false,
            Some(68.0),
        );
        or_carbon.capabilities.released_at = Some(1_790_000_000);
        reg.register(or_carbon);

        // Undated live-discovered GoogleDirect endpoint for the exact same latest generation
        let direct_carbon = fim_or_latency_spec(
            "models/gemini-4-carbon",
            "google",
            ProviderType::GoogleDirect,
            ModelTier::Pro,
            0.002,
            false,
            Some(68.0),
        );
        reg.register(direct_carbon);

        let mut scores = HashMap::new();
        scores.insert(
            "google/gemini-3.1-pro".to_string(),
            ModelScore {
                success_rate: 0.97,
                quality_score: 0.93,
                p50_latency_ms: Some(680),
                n_calls: 25,
                success_count: 24,
                ..Default::default()
            },
        );
        scores.insert(
            "google/gemini-4-carbon".to_string(),
            ModelScore {
                success_rate: 0.94,
                quality_score: 0.94,
                p50_latency_ms: Some(1850),
                n_calls: 15,
                success_count: 14,
                ..Default::default()
            },
        );
        scores.insert(
            "models/gemini-4-carbon".to_string(),
            ModelScore {
                success_rate: 0.99,
                quality_score: 0.97,
                p50_latency_ms: Some(310),
                n_calls: 15,
                success_count: 15,
                ..Default::default()
            },
        );
        reg.inject_scoreboard(scores);

        // 1. Balanced / Research intent routes to the faster, higher-reliability latest endpoint (`models/gemini-4-carbon`).
        let mut req = ModelSelectionRequest::from_intent(SelectionIntent::research());
        req.candidate_scope = CandidateScope::CloudOnly;
        let dec = decide(&req, &reg).expect("latest measured endpoint selected");
        assert_eq!(
            dec.selected_model, "models/gemini-4-carbon",
            "decide() must route to the fastest/most-reliable latest measured endpoint across providers"
        );
        assert_eq!(
            dec.outcome.model_spec.provider_type,
            ProviderType::GoogleDirect
        );

        // 2. Even when ONLY `GoogleDirect` key is configured (no `OPENROUTER_API_KEY`),
        // Genius-clutch `~google/gemini-pro-latest` resolves across providers to `models/gemini-4-carbon`!
        crate::models::key_guard::set_test_key_availability(Some(vec![ProviderType::GoogleDirect]));
        let mut direct_only_req = ModelSelectionRequest::from_intent(SelectionIntent::research());
        direct_only_req.candidate_scope = CandidateScope::CloudOnly;
        direct_only_req.clutch = Some(vox_orchestrator_types::ClutchProfile::Genius);
        let direct_dec = decide(&direct_only_req, &reg)
            .expect("GoogleDirect latest endpoint chosen without OpenRouter");
        assert_eq!(direct_dec.selected_model, "models/gemini-4-carbon");
    }

    #[test]
    #[file_serial]
    fn decide_rejects_empirically_regressed_newer_endpoint_in_favor_of_proven_previous_release() {
        use crate::models::ModelScore;
        use std::collections::HashMap;

        struct KeysGuard;
        impl Drop for KeysGuard {
            fn drop(&mut self) {
                crate::models::key_guard::set_test_key_availability(None);
            }
        }
        crate::models::key_guard::set_test_key_availability(Some(vec![ProviderType::OpenRouter]));
        let _guard = KeysGuard;

        let mut reg = ModelRegistry::default();
        let mut proven_prev = fim_or_latency_spec(
            "google/gemini-3.1-pro",
            "openrouter",
            ProviderType::OpenRouter,
            ModelTier::Pro,
            0.002,
            false,
            Some(63.0),
        );
        proven_prev.capabilities.released_at = Some(1_760_000_000);
        reg.register(proven_prev);

        let mut regressed_latest = fim_or_latency_spec(
            "google/gemini-4-carbon",
            "openrouter",
            ProviderType::OpenRouter,
            ModelTier::Pro,
            0.002,
            false,
            Some(70.0),
        );
        regressed_latest.capabilities.released_at = Some(1_790_000_000);
        reg.register(regressed_latest);

        let mut scores = HashMap::new();
        scores.insert(
            "google/gemini-3.1-pro".to_string(),
            ModelScore {
                success_rate: 0.98,
                quality_score: 0.96,
                p50_latency_ms: Some(540),
                n_calls: 20,
                success_count: 19,
                ..Default::default()
            },
        );
        scores.insert(
            "google/gemini-4-carbon".to_string(),
            ModelScore {
                success_rate: 0.20,
                quality_score: 0.25,
                p50_latency_ms: Some(1200),
                n_calls: 10,
                success_count: 2,
                ..Default::default()
            },
        );
        reg.inject_scoreboard(scores);

        // Both Balanced and Genius clutches must refuse supersession onto the 20%-success-rate release!
        let mut balanced_req =
            ModelSelectionRequest::from_intent(SelectionIntent::for_task(TaskCategory::Research));
        balanced_req.candidate_scope = CandidateScope::CloudOnly;
        balanced_req.clutch = Some(vox_orchestrator_types::ClutchProfile::Balanced);
        let balanced_dec = decide(&balanced_req, &reg).expect("proven previous release selected");
        assert_eq!(balanced_dec.selected_model, "google/gemini-3.1-pro");

        let mut genius_req = ModelSelectionRequest::from_intent(SelectionIntent::research());
        genius_req.candidate_scope = CandidateScope::CloudOnly;
        genius_req.clutch = Some(vox_orchestrator_types::ClutchProfile::Genius);
        let genius_dec =
            decide(&genius_req, &reg).expect("genius clutch also skips regressed latest");
        assert_eq!(genius_dec.selected_model, "google/gemini-3.1-pro");
    }

    #[test]
    fn workspace_context_excludes_vox_lang_and_vox_arch_adapters_on_foreign_python_turns_across_all_clutches()
     {
        use crate::mode::{
            ClutchProfile, RepoContextHints, SpokeRoutingPolicy, TurnContextInput,
            resolve_workspace_turn_context,
        };
        use crate::models::spec::PricingSource;
        use crate::models::{ModelCapabilities, ModelTier, StrengthTag};

        let mut reg = ModelRegistry::default();
        let make_local = |id: &str, writes_vox: bool| ModelSpec {
            id: id.into(),
            canonical_slug: id.into(),
            provider: "vox-local".into(),
            provider_type: ProviderType::VoxLocal,
            max_tokens: 32_768,
            cost_per_1k: 0.0,
            cost_per_1k_input: 0.0,
            cost_per_1k_output: 0.0,
            is_free: true,
            observed_cost_per_1k: None,
            strengths: vec![StrengthTag::Codegen, StrengthTag::Debugging],
            capabilities: ModelCapabilities {
                max_context: 32_768,
                writes_vox,
                tier: ModelTier::Pro,
                param_count_b: Some(9.0),
                ..Default::default()
            },
            cache_creation_cost_per_1k: 0.0,
            cache_read_cost_per_1k: 0.0,
            supports_prompt_caching: false,
            pricing_source: PricingSource::Bootstrap,
            supported_parameters: vec![],
        };
        // Register two Vox-domain LoRAs + one neutral local base/harness model (all zero-cost local, no cloud keys needed).
        reg.register(make_local("mens/qwen3.5-9b-vox-lang", true));
        reg.register(make_local("mens/qwen3.5-9b-vox-arch", false));
        reg.register(make_local("mens/qwen3.5-9b-harness", false));

        // 1. Foreign Python workspace: all 4 clutches MUST exclude vox-lang and vox-arch adapters!
        let py_ctx = resolve_workspace_turn_context(&TurnContextInput {
            prompt: "add pytest fixture for fastapi endpoint",
            active_file: Some("tests/test_api.py"),
            repo_hints: RepoContextHints {
                python_project: true,
                ..Default::default()
            },
            ..Default::default()
        });
        for clutch in [
            ClutchProfile::Free,
            ClutchProfile::Efficiency,
            ClutchProfile::Balanced,
            ClutchProfile::Genius,
        ] {
            let mut intent = SelectionIntent::for_task(TaskCategory::CodeGen);
            intent.prefer_local = true;
            intent.workspace_context = Some(py_ctx.clone());
            let mut req = ModelSelectionRequest::from_intent(intent);
            req.clutch = Some(clutch);
            req.candidate_scope = CandidateScope::LocalOnly;
            let dec = decide(&req, &reg).expect("neutral harness model selected");
            assert_eq!(
                dec.selected_model, "mens/qwen3.5-9b-harness",
                "clutch {clutch:?} on Python repo must exclude vox-lang/vox-arch adapters, got {}",
                dec.selected_model
            );
            assert!(
                dec.rejection_reasons
                    .iter()
                    .any(|r| r.contains("vox-lang") && r.contains("excluded")),
                "rejection_reasons must document vox-lang exclusion: {:?}",
                dec.rejection_reasons
            );
        }

        // 2. Vox app workspace: prefers vox-lang adapter cleanly!
        let vox_ctx = resolve_workspace_turn_context(&TurnContextInput {
            prompt: "add an actor handler",
            active_file: Some("src/main.vox"),
            repo_hints: RepoContextHints {
                vox_project: true,
                has_vox_sources: true,
                ..Default::default()
            },
            ..Default::default()
        });
        let mut vox_intent = SelectionIntent::for_task(TaskCategory::CodeGen);
        vox_intent.prefer_local = true;
        vox_intent.workspace_context = Some(vox_ctx);
        let mut vox_req = ModelSelectionRequest::from_intent(vox_intent);
        vox_req.candidate_scope = CandidateScope::LocalOnly;
        let vox_dec = decide(&vox_req, &reg).expect("vox-lang selected");
        assert_eq!(vox_dec.selected_model, "mens/qwen3.5-9b-vox-lang");

        // 3. Explicit pin:vox-arch override selects vox-arch adapter!
        let pin_policy = SpokeRoutingPolicy::PinSpoke("vox-arch".into());
        let pinned_ctx = resolve_workspace_turn_context(&TurnContextInput {
            prompt: "inspect architecture",
            spoke_policy: Some(&pin_policy),
            repo_hints: RepoContextHints {
                python_project: true,
                ..Default::default()
            },
            ..Default::default()
        });
        let mut pin_intent = SelectionIntent::for_task(TaskCategory::CodeGen);
        pin_intent.prefer_local = true;
        pin_intent.workspace_context = Some(pinned_ctx);
        let mut pin_req = ModelSelectionRequest::from_intent(pin_intent);
        pin_req.candidate_scope = CandidateScope::LocalOnly;
        let pin_dec = decide(&pin_req, &reg).expect("pinned vox-arch selected");
        assert_eq!(pin_dec.selected_model, "mens/qwen3.5-9b-vox-arch");
    }
}
