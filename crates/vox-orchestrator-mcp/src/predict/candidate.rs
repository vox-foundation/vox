//! The private registry the prediction engine selects from.
//!
//! With the cloud flag off it holds the one pinned local base and nothing else, so no cloud
//! model exists for the selector to return (a second line of defence under the scope rule in
//! `route`). With the flag on it is the server registry plus the candidate, registered only into
//! this copy: the free local base never enters any other intent's selection.

use std::sync::LazyLock;

use vox_orchestrator::models::{ModelRegistry, PredictLocalCandidate};
use vox_populi::mens::predict_base::{PREDICT_BASE_PIN, served_model_name_of};

use super::route::PredictPrivacyCfg;

/// Context window recorded for the candidate; latency stays unmeasured until plan 06.
const CANDIDATE_MAX_CONTEXT: u32 = 4096;

fn register_candidate(reg: &mut ModelRegistry) {
    let served_model =
        served_model_name_of(PREDICT_BASE_PIN).expect("BUG: PREDICT_BASE_PIN is not Org/Repo@rev");
    reg.register_predict_local_candidate(&PredictLocalCandidate {
        base_pin: PREDICT_BASE_PIN.to_string(),
        served_model,
        max_context: CANDIDATE_MAX_CONTEXT,
        measured_ttft_p50_ms: None,
        measured_ttft_p95_ms: None,
    })
    .expect("BUG: the pinned prediction candidate is malformed");
}

static LOCAL: LazyLock<ModelRegistry> = LazyLock::new(|| {
    let mut reg = ModelRegistry::default();
    register_candidate(&mut reg);
    reg
});

/// A registry holding exactly the pinned local candidate.
#[must_use]
pub fn local_registry() -> ModelRegistry {
    LOCAL.clone()
}

/// The registry one request selects from: the private local one unless the user turned
/// prediction cloud fallback on, in which case a copy of the server registry plus the candidate.
#[must_use]
pub fn registry_for(privacy: &PredictPrivacyCfg, server_registry: &ModelRegistry) -> ModelRegistry {
    if !privacy.cloud_fallback {
        return local_registry();
    }
    let mut reg = server_registry.clone();
    register_candidate(&mut reg);
    reg
}

#[cfg(test)]
mod tests {
    use super::*;
    use vox_orchestrator::models::{ModelSpec, PricingSource, ProviderType};
    use vox_populi::mens::predict_tier::DefaultEndpoint;

    fn privacy(cloud_fallback: bool) -> PredictPrivacyCfg {
        PredictPrivacyCfg::from_parts(
            Some("http://127.0.0.1:1"),
            DefaultEndpoint::Chat,
            cloud_fallback,
            true,
        )
    }

    fn server_model(id: &str, provider_type: ProviderType) -> ModelSpec {
        ModelSpec {
            id: id.into(),
            canonical_slug: id.into(),
            provider: "test".into(),
            provider_type,
            max_tokens: 4096,
            cost_per_1k: 0.0,
            cost_per_1k_input: 0.0,
            cost_per_1k_output: 0.0,
            is_free: true,
            observed_cost_per_1k: None,
            strengths: vec![],
            capabilities: Default::default(),
            cache_creation_cost_per_1k: 0.0,
            cache_read_cost_per_1k: 0.0,
            supports_prompt_caching: false,
            pricing_source: PricingSource::UserConfig,
            supported_parameters: vec![],
        }
    }

    #[test]
    fn the_local_registry_holds_exactly_the_tagged_pinned_candidate() {
        let reg = local_registry();
        let models = reg.list_models();
        assert_eq!(models.len(), 1);
        assert_eq!(models[0].id, "predict/qwen3.5-0.8b");
        assert_eq!(models[0].canonical_slug, PREDICT_BASE_PIN);
        assert!(
            models[0]
                .supported_parameters
                .iter()
                .any(|p| p == "predict")
        );
    }

    #[test]
    fn with_the_flag_off_the_server_registry_is_never_used() {
        let mut server = ModelRegistry::default();
        server.register(server_model("test/cloud", ProviderType::OpenRouter));
        let reg = registry_for(&privacy(false), &server);
        assert_eq!(reg.list_models().len(), 1, "no cloud spec may be present");
        assert!(
            reg.list_models()
                .iter()
                .all(|m| m.id.starts_with("predict/"))
        );
    }

    #[test]
    fn with_the_flag_on_the_candidate_joins_a_copy_and_the_server_registry_is_untouched() {
        let mut server = ModelRegistry::default();
        server.register(server_model("test/cloud", ProviderType::OpenRouter));
        let before = server.list_models().len();
        let reg = registry_for(&privacy(true), &server);
        let ids: Vec<String> = reg.list_models().iter().map(|m| m.id.clone()).collect();
        assert!(ids.iter().any(|i| i == "test/cloud"));
        assert!(ids.iter().any(|i| i == "predict/qwen3.5-0.8b"));
        assert_eq!(
            server.list_models().len(),
            before,
            "the server registry is only cloned"
        );
    }
}
