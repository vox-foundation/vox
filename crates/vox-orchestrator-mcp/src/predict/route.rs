//! Where a prediction may go. A local route is a predict-tagged model on a loopback host; the
//! host is parsed from the resolved base URL, never matched as a substring.

use std::time::Duration;

use reqwest::Url;
use vox_actor_runtime::llm::LlmConfig;
use vox_orchestrator::models::select::decide_with_telemetry;
use vox_orchestrator::models::{
    CandidateScope, ModelRegistry, ModelSelectionRequest, SelectionIntent,
};
use vox_orchestrator::route_policy::{InferencePrivacyMode, is_loopback_local_provider};

use super::{PredictKind, max_output_tokens};
use crate::chat_tools::chat::agent_loop::model_spec_to_llm_config;

const PREDICT_TAG: &str = "predict";

/// What decides where predictions go. Built only by [`PredictPrivacyCfg::from_env`] in
/// production; never from a tool argument.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PredictPrivacyCfg {
    /// `VOX_PREDICT_CLOUD_FALLBACK`; default false.
    pub cloud_fallback: bool,
    /// `VOX_INFERENCE_PRIVACY` is `any`.
    pub privacy_any: bool,
    /// Loopback base URL of the local serve process, without the `/v1/chat/completions` tail.
    pub local_endpoint: Option<String>,
}

impl PredictPrivacyCfg {
    /// The one place the cloud flag is read. The legacy chat cloud-fallback policy is not
    /// consulted: prediction consent is separate from chat consent (D-664-5).
    #[must_use]
    pub fn from_env() -> Self {
        let endpoint = vox_config::env_parse::resolve_config_str("VOX_PREDICT_LOCAL_ENDPOINT", "");
        Self {
            cloud_fallback: vox_config::env_parse::resolve_config_bool(
                "VOX_PREDICT_CLOUD_FALLBACK",
                false,
            ),
            privacy_any: matches!(
                vox_orchestrator::route_policy::inference_privacy_mode(),
                InferencePrivacyMode::Any
            ),
            local_endpoint: Some(endpoint.trim().to_string()).filter(|e| !e.is_empty()),
        }
    }
}

/// Why no route could be built. Every variant means nothing was sent.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RouteRefusal {
    /// No predict-tagged loopback local model is registered.
    MissingPredictTag,
    /// A predict-tagged model exists but its route is not a loopback host.
    NotLoopback,
    /// The selector returned nothing.
    NoCandidate,
    /// The selected model has no request mapping.
    NoConfig,
}

/// A resolved route and the model behind it.
#[derive(Debug, Clone)]
pub enum PredictRoute {
    Local { config: LlmConfig, model_id: String },
}

impl PredictRoute {
    #[must_use]
    pub fn config(&self) -> &LlmConfig {
        match self {
            Self::Local { config, .. } => config,
        }
    }

    fn config_mut(&mut self) -> &mut LlmConfig {
        match self {
            Self::Local { config, .. } => config,
        }
    }

    #[must_use]
    pub fn model_id(&self) -> &str {
        match self {
            Self::Local { model_id, .. } => model_id,
        }
    }

    /// Apply the per-request limits. No telemetry row here: the engine emits its own
    /// counts-only event (plan 05).
    #[must_use]
    pub fn tuned(mut self, kind: PredictKind, deadline: Duration) -> Self {
        let config = self.config_mut();
        config.temperature = Some(0.0);
        config.max_tokens = Some(max_output_tokens(kind));
        config.timeout_ms = Some(u64::try_from(deadline.as_millis()).unwrap_or(u64::MAX));
        config.telemetry_skip_interaction = true;
        self
    }
}

/// True only for an `http` URL whose parsed host is `127.0.0.1`, `localhost` or `::1`.
#[must_use]
pub fn is_loopback_base_url(url: &str) -> bool {
    let Ok(u) = Url::parse(url.trim()) else {
        return false;
    };
    // `host_str` is the parsed, normalised host (`127.1` becomes `127.0.0.1`, an IPv6 literal
    // keeps its brackets), compared whole: a lookalike such as `127.0.0.1.evil.com` differs.
    u.scheme() == "http"
        && u.host_str().is_some_and(|h| {
            matches!(
                h.to_ascii_lowercase().as_str(),
                "127.0.0.1" | "localhost" | "[::1]"
            )
        })
}

fn tagged(spec: &vox_orchestrator::models::ModelSpec) -> bool {
    spec.supported_parameters
        .iter()
        .any(|p| p.eq_ignore_ascii_case(PREDICT_TAG))
}

/// Resolve the local route. The registry is first reduced to predict-tagged loopback models
/// (a hard filter: the selector's predict bonus is soft, so a stronger untagged local model
/// could otherwise win, be refused here, and push the request toward the cloud route), the
/// scope is `LocalOnly` unconditionally, and the resulting base URL must parse to loopback.
pub fn select_local_route(
    registry: &ModelRegistry,
    cfg: &PredictPrivacyCfg,
) -> Result<PredictRoute, RouteRefusal> {
    let mut reduced = ModelRegistry::default();
    let mut tagged_elsewhere = false;
    for spec in registry.list_models() {
        if !tagged(&spec) {
            continue;
        }
        if is_loopback_local_provider(&spec.provider_type) {
            let status = registry.operational_status(&spec.id);
            let id = spec.id.clone();
            reduced.register(spec);
            reduced.set_operational_status(id, status);
        } else {
            tagged_elsewhere = true;
        }
    }
    if reduced.list_models().is_empty() {
        return Err(if tagged_elsewhere {
            RouteRefusal::NotLoopback
        } else {
            RouteRefusal::MissingPredictTag
        });
    }

    let mut req = ModelSelectionRequest::from_intent(SelectionIntent::chat_predict());
    req.candidate_scope = CandidateScope::LocalOnly;
    let decision = decide_with_telemetry(&req, &reduced, false).ok_or(RouteRefusal::NoCandidate)?;
    let spec = decision.outcome.model_spec;
    // Defence in depth: the reduction already guarantees both.
    if !tagged(&spec) {
        return Err(RouteRefusal::MissingPredictTag);
    }
    if !is_loopback_local_provider(&spec.provider_type) {
        return Err(RouteRefusal::NotLoopback);
    }

    let mut config = model_spec_to_llm_config(&spec).ok_or(RouteRefusal::NoConfig)?;
    if let Some(endpoint) = cfg.local_endpoint.as_deref() {
        config.base_url = Some(format!(
            "{}/v1/chat/completions",
            endpoint.trim().trim_end_matches('/')
        ));
    }
    match config.base_url.as_deref() {
        Some(u) if is_loopback_base_url(u) => Ok(PredictRoute::Local {
            config,
            model_id: spec.id,
        }),
        _ => Err(RouteRefusal::NotLoopback),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use vox_orchestrator::models::{
        ModelOperationalStatus, ModelSpec, PredictLocalCandidate, PricingSource, ProviderType,
    };

    fn spec(id: &str, provider_type: ProviderType, tags: &[&str]) -> ModelSpec {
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
            strengths: vec![vox_orchestrator::models::generated::StrengthTag::Generalist],
            capabilities: Default::default(),
            cache_creation_cost_per_1k: 0.0,
            cache_read_cost_per_1k: 0.0,
            supports_prompt_caching: false,
            pricing_source: PricingSource::UserConfig,
            supported_parameters: tags.iter().map(|t| (*t).to_string()).collect(),
        }
    }

    fn cfg(endpoint: Option<&str>) -> PredictPrivacyCfg {
        PredictPrivacyCfg {
            cloud_fallback: false,
            privacy_any: true,
            local_endpoint: endpoint.map(str::to_string),
        }
    }

    fn candidate_registry() -> ModelRegistry {
        let mut reg = ModelRegistry::default();
        reg.register_predict_local_candidate(&PredictLocalCandidate {
            base_pin: "Qwen/Qwen3.5-0.8B@2fc06364715b967f1860aea9cf38778875588b17".into(),
            served_model: "qwen3.5-0.8b".into(),
            max_context: 4096,
            measured_ttft_p50_ms: Some(60),
            measured_ttft_p95_ms: Some(90),
        })
        .unwrap();
        reg
    }

    #[test]
    fn loopback_hosts_are_parsed_never_substring_matched() {
        for ok in [
            "http://127.0.0.1:1/v1/chat/completions",
            "http://localhost:1/x",
            "http://LOCALHOST:1/x",
            "http://[::1]:1/x",
        ] {
            assert!(is_loopback_base_url(ok), "{ok} is loopback");
        }
        for bad in [
            "http://192.168.1.5:11434/x",
            "https://example.com/x",
            "https://127.0.0.1:1/x",
            "http://127.0.0.1.evil.com/x",
            "http://localhost.evil.com/x",
            "http://evil.com/127.0.0.1",
            "http://user@evil.com/?h=localhost",
            "",
            "127.0.0.1:11434/x",
            "localhost",
        ] {
            assert!(!is_loopback_base_url(bad), "{bad:?} is not loopback");
        }
    }

    #[test]
    fn a_tagged_loopback_candidate_resolves_to_a_local_route_on_the_override() {
        let route = select_local_route(&candidate_registry(), &cfg(Some("http://127.0.0.1:9/")))
            .expect("route");
        assert_eq!(route.model_id(), "predict/qwen3.5-0.8b");
        assert_eq!(
            route.config().base_url.as_deref(),
            Some("http://127.0.0.1:9/v1/chat/completions")
        );
        assert_eq!(route.config().provider, "voxlocal");
    }

    #[test]
    fn tuning_sets_limits_and_skips_the_generic_telemetry_row() {
        let route = select_local_route(&candidate_registry(), &cfg(Some("http://127.0.0.1:9")))
            .unwrap()
            .tuned(PredictKind::LiveGhost, Duration::from_millis(1500));
        let c = route.config();
        assert_eq!(c.temperature, Some(0.0));
        assert_eq!(c.max_tokens, Some(24));
        assert_eq!(c.timeout_ms, Some(1500));
        assert!(c.telemetry_skip_interaction);
        assert!(c.api_key.is_none());
    }

    #[test]
    fn a_lan_override_is_not_a_local_route() {
        for lan in [
            "http://192.168.1.50:11434",
            "https://127.0.0.1:1",
            "http://localhost.evil.com",
        ] {
            assert_eq!(
                select_local_route(&candidate_registry(), &cfg(Some(lan))).unwrap_err(),
                RouteRefusal::NotLoopback,
                "{lan}"
            );
        }
    }

    #[test]
    fn an_unparsable_override_is_not_loopback() {
        let mut reg = ModelRegistry::default();
        reg.register(spec("predict/x", ProviderType::OmlxLocal, &["predict"]));
        assert_eq!(
            select_local_route(&reg, &cfg(Some("not a url"))).unwrap_err(),
            RouteRefusal::NotLoopback
        );
    }

    #[test]
    fn a_mesh_only_predict_model_is_not_loopback() {
        let mut reg = ModelRegistry::default();
        reg.register(spec("predict/mesh", ProviderType::PopuliMesh, &["predict"]));
        assert_eq!(
            select_local_route(&reg, &cfg(Some("http://127.0.0.1:9"))).unwrap_err(),
            RouteRefusal::NotLoopback
        );
    }

    #[test]
    fn an_untagged_local_model_is_missing_the_tag() {
        let mut reg = ModelRegistry::default();
        reg.register(spec("plain", ProviderType::VoxLocal, &[]));
        assert_eq!(
            select_local_route(&reg, &cfg(Some("http://127.0.0.1:9"))).unwrap_err(),
            RouteRefusal::MissingPredictTag
        );
        assert_eq!(
            select_local_route(&ModelRegistry::default(), &cfg(None)).unwrap_err(),
            RouteRefusal::MissingPredictTag
        );
    }

    #[test]
    fn a_stronger_untagged_local_model_never_displaces_the_candidate() {
        let mut reg = candidate_registry();
        let mut strong = spec("strong-local", ProviderType::VoxLocal, &[]);
        strong.supports_prompt_caching = true;
        strong.capabilities.max_context = 200_000;
        reg.register(strong);
        let route = select_local_route(&reg, &cfg(Some("http://127.0.0.1:9"))).unwrap();
        assert_eq!(route.model_id(), "predict/qwen3.5-0.8b");
    }

    #[test]
    fn an_outage_status_survives_the_reduction() {
        let mut reg = candidate_registry();
        reg.set_operational_status("predict/qwen3.5-0.8b", ModelOperationalStatus::Outage);
        assert!(select_local_route(&reg, &cfg(Some("http://127.0.0.1:9"))).is_err());
    }
}
