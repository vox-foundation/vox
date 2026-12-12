//! Where a prediction may go. A local route is a predict-tagged model on a loopback host; the
//! host is parsed from the resolved base URL, never matched as a substring.

use std::time::Duration;

use reqwest::Url;
use vox_actor_runtime::llm::LlmConfig;
use vox_orchestrator::models::select::decide_with_telemetry;
use vox_orchestrator::models::{
    CandidateScope, ModelRegistry, ModelSelectionRequest, SelectionIntent,
};
use vox_orchestrator::route_policy::{
    InferencePrivacyMode, is_local_http_provider, is_loopback_local_provider,
};
use vox_populi::mens::predict_base::{PREDICT_BASE_PIN, served_model_name_of};
use vox_populi::mens::predict_tier::{DefaultEndpoint, default_endpoint, embedded_tiers};

use super::{PredictKind, max_output_tokens};
use crate::chat_tools::chat::agent_loop::model_spec_to_llm_config;

/// The name the endpoint must list and the name every local request carries: the pinned base's
/// served name. One function for both, so what is verified is what is asked (WR-04).
pub fn served_name() -> String {
    served_model_name_of(PREDICT_BASE_PIN).expect("BUG: PREDICT_BASE_PIN is not Org/Repo@rev")
}

const PREDICT_TAG: &str = "predict";

/// Where the local endpoint came from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EndpointSource {
    /// The user set `VOX_PREDICT_LOCAL_ENDPOINT`.
    Configured,
    /// Nothing was set and S1 recorded `dedicated`: the tracked loopback default.
    DedicatedDefault,
    /// Nothing was set and S1 recorded `shared`: the chat engine.
    SharedChat,
}

impl EndpointSource {
    #[must_use]
    pub fn slug(self) -> &'static str {
        match self {
            Self::Configured => "configured",
            Self::DedicatedDefault => "dedicated_default",
            Self::SharedChat => "shared_chat",
        }
    }
}

/// An explicit non-blank override wins; otherwise the recorded S1 verdict decides. `None` as the
/// endpoint means "the chat engine the candidate spec already carries", and is only ever the
/// answer under a `shared` verdict, never for a plain empty key (D-664-1).
#[must_use]
pub fn resolve_endpoint(
    configured: Option<&str>,
    default: DefaultEndpoint,
) -> (Option<String>, EndpointSource) {
    match configured.map(str::trim).filter(|s| !s.is_empty()) {
        Some(c) => (Some(c.to_string()), EndpointSource::Configured),
        None => match default {
            DefaultEndpoint::Dedicated(url) => (Some(url), EndpointSource::DedicatedDefault),
            DefaultEndpoint::Chat => (None, EndpointSource::SharedChat),
        },
    }
}

/// What decides where predictions go. Built only by [`PredictPrivacyCfg::from_env`] in
/// production; never from a tool argument.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PredictPrivacyCfg {
    /// The prediction cloud-fallback key; default false.
    pub cloud_fallback: bool,
    /// The inference privacy boundary is `any`.
    pub privacy_any: bool,
    /// Loopback base URL of the local serve process, without the `/v1/chat/completions` tail;
    /// `None` only under [`EndpointSource::SharedChat`].
    pub local_endpoint: Option<String>,
    pub endpoint_source: EndpointSource,
}

impl PredictPrivacyCfg {
    /// Pure constructor: the endpoint comes from [`resolve_endpoint`].
    #[must_use]
    pub fn from_parts(
        configured_endpoint: Option<&str>,
        default: DefaultEndpoint,
        cloud_fallback: bool,
        privacy_any: bool,
    ) -> Self {
        let (local_endpoint, endpoint_source) = resolve_endpoint(configured_endpoint, default);
        Self {
            cloud_fallback,
            privacy_any,
            local_endpoint,
            endpoint_source,
        }
    }

    /// The one place the cloud flag is read. The legacy chat cloud-fallback policy is not
    /// consulted: prediction consent is separate from chat consent (D-664-5).
    #[must_use]
    pub fn from_env() -> Self {
        let endpoint = vox_config::env_parse::resolve_config_str("VOX_PREDICT_LOCAL_ENDPOINT", "");
        Self::from_parts(
            Some(&endpoint),
            default_endpoint(embedded_tiers()),
            vox_config::env_parse::resolve_config_bool("VOX_PREDICT_CLOUD_FALLBACK", false),
            matches!(
                vox_orchestrator::route_policy::inference_privacy_mode(),
                InferencePrivacyMode::Any
            ),
        )
    }

    /// The base URL predictions go to; never empty. Under `shared` it is the chat engine's.
    #[must_use]
    pub fn resolved_endpoint(&self) -> String {
        self.local_endpoint
            .clone()
            .unwrap_or_else(crate::llm_bridge::providers::vox_local_generate_base_url)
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
    /// The cloud selector returned a model that is not a cloud model.
    NotCloud,
}

/// Why a cloud grant was not issued.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CloudDenied {
    /// `live_ghost` is never sent to the cloud.
    KindNotAllowed,
    /// The inference privacy boundary is not `any`.
    PrivacyNotAny,
    /// The prediction cloud-fallback key is off.
    FlagOff,
}

/// Proof that a cloud request is allowed. No public constructor, no `Clone`: the only way to
/// hold one is [`evaluate_cloud_grant`], and a cloud route consumes it.
#[derive(Debug)]
pub struct CloudGrant {
    _sealed: (),
}

/// The only producer of a [`CloudGrant`]. Its inputs are the kind and the configuration built
/// by `from_env`; nothing from tool input reaches it.
pub fn evaluate_cloud_grant(
    kind: PredictKind,
    cfg: &PredictPrivacyCfg,
) -> Result<CloudGrant, CloudDenied> {
    if kind == PredictKind::LiveGhost {
        return Err(CloudDenied::KindNotAllowed);
    }
    if !cfg.privacy_any {
        return Err(CloudDenied::PrivacyNotAny);
    }
    if !cfg.cloud_fallback {
        return Err(CloudDenied::FlagOff);
    }
    Ok(CloudGrant { _sealed: () })
}

/// A resolved route and the model behind it.
#[derive(Debug)]
pub enum PredictRoute {
    Local {
        config: LlmConfig,
        model_id: String,
    },
    Cloud {
        config: LlmConfig,
        model_id: String,
        grant: CloudGrant,
    },
}

impl PredictRoute {
    #[must_use]
    pub fn config(&self) -> &LlmConfig {
        match self {
            Self::Local { config, .. } | Self::Cloud { config, .. } => config,
        }
    }

    fn config_mut(&mut self) -> &mut LlmConfig {
        match self {
            Self::Local { config, .. } | Self::Cloud { config, .. } => config,
        }
    }

    #[must_use]
    pub fn model_id(&self) -> &str {
        match self {
            Self::Local { model_id, .. } | Self::Cloud { model_id, .. } => model_id,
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

/// True only for an `http` URL that BOTH the egress layer's own test and a real URL parse agree
/// is `127.0.0.1`, `localhost` or `[::1]` (WR-01).
///
/// The egress layer decides which client carries a request (no-proxy and no-redirect only for
/// its loopback test), so the egress predicate must hold: a spelling it does not recognise
/// (`127.1`, `0x7f.0.0.1`, a decimal address, an expanded IPv6 literal) would be sent through
/// the proxy-aware, redirect-following client. The `Url` parse must hold too, because the
/// egress test is a text split and reads `http://evil.com\@127.0.0.1` as host `127.0.0.1` where
/// a URL parser (and so the connection) reads `evil.com`. Userinfo is refused outright.
#[must_use]
pub fn is_loopback_base_url(url: &str) -> bool {
    if !vox_actor_runtime::llm::is_loopback_http_url(url) {
        return false;
    }
    let Ok(u) = Url::parse(url.trim()) else {
        return false;
    };
    u.scheme() == "http"
        && u.username().is_empty()
        && u.password().is_none()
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

/// The local attempt's selection request. `LocalOnly` is unconditional: there is no
/// configuration in which the local attempt can select a cloud model (D-664-7).
fn local_request() -> ModelSelectionRequest {
    let mut req = ModelSelectionRequest::from_intent(SelectionIntent::chat_predict());
    req.candidate_scope = CandidateScope::LocalOnly;
    req
}

/// The cloud attempt's selection request; only reachable through a [`CloudGrant`].
fn cloud_request() -> ModelSelectionRequest {
    let mut req = ModelSelectionRequest::from_intent(SelectionIntent::chat_predict());
    req.candidate_scope = CandidateScope::CloudOnly;
    req
}

/// Resolve the cloud route. Taking the grant by value is the whole gate: there is no other way
/// to reach this function, and the route keeps the grant it consumed.
pub fn select_cloud_route(
    registry: &ModelRegistry,
    grant: CloudGrant,
) -> Result<PredictRoute, RouteRefusal> {
    let decision = decide_with_telemetry(&cloud_request(), registry, false)
        .ok_or(RouteRefusal::NoCandidate)?;
    let spec = decision.outcome.model_spec;
    if is_local_http_provider(&spec.provider_type) {
        return Err(RouteRefusal::NotCloud);
    }
    let config = model_spec_to_llm_config(&spec).ok_or(RouteRefusal::NoConfig)?;
    Ok(PredictRoute::Cloud {
        config,
        model_id: spec.id,
        grant,
    })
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

    let decision = decide_with_telemetry(&local_request(), &reduced, false)
        .ok_or(RouteRefusal::NoCandidate)?;
    let spec = decision.outcome.model_spec;
    // Defence in depth: the reduction already guarantees both.
    if !tagged(&spec) {
        return Err(RouteRefusal::MissingPredictTag);
    }
    if !is_loopback_local_provider(&spec.provider_type) {
        return Err(RouteRefusal::NotLoopback);
    }

    let mut config = model_spec_to_llm_config(&spec).ok_or(RouteRefusal::NoConfig)?;
    // The served-model check confirmed this name on the endpoint, so this is the name asked for;
    // the registry id (`predict/...`) is a routing label, not something the server lists.
    config.model = served_name();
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
            endpoint_source: EndpointSource::Configured,
        }
    }

    #[test]
    fn the_local_attempt_is_local_only_and_the_cloud_attempt_cloud_only() {
        let l = local_request();
        assert_eq!(l.candidate_scope, CandidateScope::LocalOnly);
        assert_eq!(l.intent.required_param, Some("predict"));
        assert_eq!(cloud_request().candidate_scope, CandidateScope::CloudOnly);
    }

    #[test]
    fn a_grant_needs_a_non_ghost_kind_privacy_any_and_the_flag_in_that_order() {
        let on = PredictPrivacyCfg {
            cloud_fallback: true,
            ..cfg(None)
        };
        for kind in [PredictKind::NextPrompt, PredictKind::ReplyChips] {
            assert!(evaluate_cloud_grant(kind, &on).is_ok(), "{kind:?}");
        }
        assert_eq!(
            evaluate_cloud_grant(PredictKind::LiveGhost, &on).unwrap_err(),
            CloudDenied::KindNotAllowed
        );
        assert_eq!(
            evaluate_cloud_grant(
                PredictKind::NextPrompt,
                &PredictPrivacyCfg {
                    privacy_any: false,
                    ..on.clone()
                }
            )
            .unwrap_err(),
            CloudDenied::PrivacyNotAny
        );
        assert_eq!(
            evaluate_cloud_grant(PredictKind::NextPrompt, &cfg(None)).unwrap_err(),
            CloudDenied::FlagOff
        );
        // The ghost rule outranks the others: it is never a flag or privacy matter.
        assert_eq!(
            evaluate_cloud_grant(PredictKind::LiveGhost, &cfg(None)).unwrap_err(),
            CloudDenied::KindNotAllowed
        );
    }

    #[test]
    fn a_cloud_request_finds_nothing_when_only_local_models_exist() {
        let on = PredictPrivacyCfg {
            cloud_fallback: true,
            ..cfg(None)
        };
        let grant = evaluate_cloud_grant(PredictKind::NextPrompt, &on).unwrap();
        // Only a local model is registered: a cloud-only request finds nothing.
        assert_eq!(
            select_cloud_route(&candidate_registry(), grant).unwrap_err(),
            RouteRefusal::NoCandidate
        );
    }

    #[test]
    fn resolve_endpoint_prefers_the_override_then_the_recorded_verdict() {
        let ded = || DefaultEndpoint::Dedicated("http://127.0.0.1:11436".to_string());
        assert_eq!(
            resolve_endpoint(Some(" http://127.0.0.1:5 "), ded()),
            (
                Some("http://127.0.0.1:5".to_string()),
                EndpointSource::Configured
            )
        );
        for blank in [None, Some(""), Some("  ")] {
            assert_eq!(
                resolve_endpoint(blank, ded()),
                (
                    Some("http://127.0.0.1:11436".to_string()),
                    EndpointSource::DedicatedDefault
                )
            );
            assert_eq!(
                resolve_endpoint(blank, DefaultEndpoint::Chat),
                (None, EndpointSource::SharedChat)
            );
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
            // Spellings the `url` crate normalises to loopback but the egress layer does not
            // recognise: it would send them through the proxy-aware, redirect-following client.
            "http://127.1:11436",
            "http://0x7f.0.0.1:11436",
            "http://2130706433:11436",
            "http://[0:0:0:0:0:0:0:1]:11436",
            "http://127.0.0.1:11436\\@x",
            "http://evil.com\\@127.0.0.1:11436",
            "http://user:pw@127.0.0.1:11436",
            "http://user@127.0.0.1:11436",
            "http://:pw@127.0.0.1:11436",
            "http://127.0.0.1.:11436",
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
        // The name on the wire is the one the served-model check confirmed, not the registry id.
        assert_eq!(route.config().model, served_name());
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
            "http://127.1:11436",
            "http://0x7f.0.0.1:11436",
            "http://2130706433:11436",
            "http://[0:0:0:0:0:0:0:1]:11436",
            "http://127.0.0.1:11436\\@x",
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
        // A degraded candidate ranks as `Regressed`, and the selector puts any healthy local
        // model ahead of a regressed one whatever the predict bonus.
        reg.set_operational_status("predict/qwen3.5-0.8b", ModelOperationalStatus::Degraded);
        // Premise: through the selector alone, the untagged model really does win.
        let unreduced = decide_with_telemetry(&local_request(), &reg, false).unwrap();
        assert_eq!(unreduced.outcome.model_id, "strong-local");
        // The route resolution never lets that reach the caller.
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
