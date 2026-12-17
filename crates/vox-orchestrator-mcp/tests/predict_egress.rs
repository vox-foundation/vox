//! Egress canary suite for the prediction engine (664-03).
//!
//! These tests are the proof of PRED-03: they count what actually reaches a socket. Every
//! negative ("nothing was sent") has a positive control in this file, because a test that
//! cannot see traffic would pass for the wrong reason. Written before `predict/` existed.
#![allow(unsafe_code)] // test-only std::env mutation, serialised and restored by `EnvGuard`

use std::time::Duration;

use serde_json::Value;
use vox_orchestrator::models::{
    CandidateScope, ModelOperationalStatus, ModelRegistry, ModelSelectionRequest,
    PredictLocalCandidate, SelectionIntent, decide,
};
use vox_orchestrator_mcp::predict::context::{TurnRef, build_context};
use vox_orchestrator_mcp::predict::dispatch::{DispatchRequest, Source, dispatch};
use vox_orchestrator_mcp::predict::route::PredictPrivacyCfg;
use vox_orchestrator_mcp::predict::{PredictContext, PredictKind};
use wiremock::matchers::{method, path};
use wiremock::{Mock, MockServer, ResponseTemplate};

const PIN: &str = "Qwen/Qwen3.5-0.8B@2fc06364715b967f1860aea9cf38778875588b17";
const SAFE_SENTENCE: &str = "The migration finished without errors.";

/// Points `VOX_HOME` at an empty per-process directory before any test runs, so the user's own
/// `config.toml` can never flip a flag under test.
#[ctor::ctor(unsafe)]
fn hermetic_home() {
    let dir = std::env::temp_dir().join(format!("predict-egress-home-{}", std::process::id()));
    let _ = std::fs::create_dir_all(&dir);
    // SAFETY: runs before main and before any test thread exists.
    unsafe { std::env::set_var("VOX_HOME", &dir) };
}

#[dtor::dtor]
fn remove_hermetic_home() {
    let _ = std::fs::remove_dir_all(
        std::env::temp_dir().join(format!("predict-egress-home-{}", std::process::id())),
    );
}

fn candidate_registry() -> ModelRegistry {
    let mut reg = ModelRegistry::default();
    reg.register_predict_local_candidate(&PredictLocalCandidate {
        base_pin: PIN.to_string(),
        served_model: "qwen3.5-0.8b".to_string(),
        max_context: 4096,
        measured_ttft_p50_ms: Some(60),
        measured_ttft_p95_ms: Some(90),
    })
    .expect("candidate registers");
    reg
}

fn sse(pieces: &[&str]) -> String {
    let mut body = String::new();
    for p in pieces {
        body.push_str(&format!(
            "data: {}\n\n",
            serde_json::json!({"choices": [{"delta": {"content": p}}]})
        ));
    }
    body.push_str("data: [DONE]\n\n");
    body
}

/// A loopback server that answers every `/v1/chat/completions` POST with an SSE stream.
async fn sse_server(pieces: &[&str]) -> MockServer {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/v1/chat/completions"))
        .respond_with(
            ResponseTemplate::new(200)
                .insert_header("content-type", "text/event-stream")
                .set_body_string(sse(pieces)),
        )
        .mount(&server)
        .await;
    server
}

fn ctx(text: &str) -> PredictContext {
    PredictContext {
        last_turn: text.to_string(),
        turn_id: "turn-1".to_string(),
        redactions: 0,
    }
}

fn local_cfg(endpoint: &str) -> PredictPrivacyCfg {
    PredictPrivacyCfg {
        cloud_fallback: false,
        privacy_any: true,
        local_endpoint: Some(endpoint.to_string()),
        endpoint_source: EndpointSource::Configured,
    }
}

async fn recorded_bodies(server: &MockServer) -> Vec<Value> {
    server
        .received_requests()
        .await
        .expect("request recording is on")
        .iter()
        .map(|r| serde_json::from_slice(&r.body).expect("json request body"))
        .collect()
}

#[tokio::test]
async fn local_prediction_reaches_a_loopback_server_with_three_messages() {
    let server = sse_server(&["Sounds ", "good."]).await;
    let registry = candidate_registry();
    let privacy = local_cfg(&server.uri());
    let context = ctx(SAFE_SENTENCE);

    let out = dispatch(&DispatchRequest {
        kind: PredictKind::NextPrompt,
        context: &context,
        draft: None,
        registry: &registry,
        privacy: &privacy,
        deadline: Duration::from_secs(5),
        skip_local: false,
    })
    .await
    .expect("local prediction succeeds");

    assert_eq!(out.text, "Sounds good.");
    assert_eq!(out.source, Source::Local);
    assert_eq!(out.model_id, "predict/qwen3.5-0.8b");

    let bodies = recorded_bodies(&server).await;
    assert_eq!(
        bodies.len(),
        1,
        "exactly one request reaches the local server"
    );
    let msgs = bodies[0]["messages"].as_array().expect("messages array");
    assert_eq!(msgs.len(), 3, "system, context, instruction");
    assert_eq!(bodies[0]["stream"], Value::Bool(true));
    let raw = bodies[0].to_string();
    assert!(!raw.contains("api_key"), "no key field in the body");
    let reqs = server.received_requests().await.unwrap();
    assert!(
        reqs[0].headers.get("authorization").is_none(),
        "a loopback route carries no credential"
    );
}

// ── Task 2: the context builder is the only text that may leave the process ──────────────────

#[derive(serde::Deserialize)]
struct Canary {
    turn: String,
    safe: String,
    forbidden: Vec<String>,
}

fn canary() -> Canary {
    serde_json::from_str(include_str!("fixtures/predict_canary.json")).expect("fixture parses")
}

async fn send_context(kind: PredictKind, context: &PredictContext) -> String {
    let server = sse_server(&["ok"]).await;
    let registry = candidate_registry();
    let privacy = local_cfg(&server.uri());
    dispatch(&DispatchRequest {
        kind,
        context,
        draft: None,
        registry: &registry,
        privacy: &privacy,
        deadline: Duration::from_secs(5),
        skip_local: false,
    })
    .await
    .expect("local prediction succeeds");
    let bodies = recorded_bodies(&server).await;
    assert_eq!(bodies.len(), 1);
    bodies[0].to_string()
}

#[tokio::test]
async fn the_canary_turn_never_reaches_the_wire() {
    let c = canary();
    let history = [
        TurnRef {
            id: "u1",
            role: "user",
            content: "raw user prompt RAW-USER-TEXT with @term:3 and sk-canaryUSER00000000",
        },
        TurnRef {
            id: "a1",
            role: "assistant",
            content: &c.turn,
        },
    ];
    let context = build_context(&history).expect("canary turn scrubs");
    let wire = send_context(PredictKind::NextPrompt, &context).await;

    for f in &c.forbidden {
        assert!(!wire.contains(f.as_str()), "{f} reached the wire: {wire}");
    }
    assert!(
        !wire.contains("RAW-USER-TEXT"),
        "stored user text left the process"
    );
    assert!(
        wire.contains(&c.safe),
        "the safe sentence is what is sent: {wire}"
    );

    // Positive control: the same fixture sent unscrubbed IS visible to this capture, so the
    // absence above cannot come from a recorder that sees nothing.
    let raw = PredictContext {
        last_turn: c.turn.clone(),
        turn_id: "a1".into(),
        redactions: 0,
    };
    let raw_wire = send_context(PredictKind::NextPrompt, &raw).await;
    for f in [
        "CANARY-ENVELOPE-OUTPUT",
        "CANARY-HUNTER2",
        "CANARY-BASH-FENCE-BODY",
    ] {
        assert!(
            raw_wire.contains(f),
            "control: {f} should be visible unscrubbed"
        );
    }
}

// ── Task 3: the cloud gate ───────────────────────────────────────────────────────────────────

use serial_test::serial;
use vox_orchestrator::models::{ModelSpec, PricingSource, ProviderType};
use vox_orchestrator_mcp::predict::dispatch::DispatchError;
use vox_orchestrator_mcp::predict::route::{CloudDenied, EndpointSource, RouteRefusal};
use vox_populi::mens::predict_tier::{DefaultEndpoint, Sharing, embedded_tiers};

/// Sets env vars, bumps the config snapshot, and restores the prior values on drop.
struct EnvGuard(Vec<(&'static str, Option<String>)>);

impl EnvGuard {
    fn set(vars: &[(&'static str, &str)]) -> Self {
        let prior = vars
            .iter()
            .map(|(k, _)| (*k, std::env::var(k).ok()))
            .collect();
        for (k, v) in vars {
            // SAFETY: every test that mutates env is #[serial].
            unsafe { std::env::set_var(k, v) };
        }
        vox_config::snapshot::bump(&vars.iter().map(|(k, _)| *k).collect::<Vec<_>>());
        Self(prior)
    }
}

impl Drop for EnvGuard {
    fn drop(&mut self) {
        for (k, v) in &self.0 {
            // SAFETY: as in `set`.
            unsafe {
                match v {
                    Some(v) => std::env::set_var(k, v),
                    None => std::env::remove_var(k),
                }
            }
        }
        vox_config::snapshot::bump(&self.0.iter().map(|(k, _)| *k).collect::<Vec<_>>());
    }
}

/// An OpenRouter key looks present to the selector on this thread; restored on drop.
struct CloudKey;
impl CloudKey {
    fn present() -> Self {
        vox_orchestrator::models::key_guard::set_test_key_availability(Some(vec![
            ProviderType::OpenRouter,
        ]));
        Self
    }
}
impl Drop for CloudKey {
    fn drop(&mut self) {
        vox_orchestrator::models::key_guard::set_test_key_availability(None);
    }
}

fn cloud_spec() -> ModelSpec {
    ModelSpec {
        id: "test/cloud-mini".into(),
        canonical_slug: "test/cloud-mini".into(),
        provider: "openrouter".into(),
        provider_type: ProviderType::OpenRouter,
        max_tokens: 4096,
        cost_per_1k: 0.001,
        cost_per_1k_input: 0.001,
        cost_per_1k_output: 0.001,
        is_free: false,
        observed_cost_per_1k: None,
        strengths: vec![vox_orchestrator::models::generated::StrengthTag::Generalist],
        capabilities: Default::default(),
        cache_creation_cost_per_1k: 0.0,
        cache_read_cost_per_1k: 0.0,
        supports_prompt_caching: false,
        pricing_source: PricingSource::UserConfig,
        supported_parameters: vec![],
    }
}

/// A stronger local model WITHOUT the predict tag; it must never be chosen for a prediction.
fn stronger_untagged_local() -> ModelSpec {
    let mut m = cloud_spec();
    m.id = "strong-local".into();
    m.canonical_slug = "strong-local".into();
    m.provider = "voxlocal".into();
    m.provider_type = ProviderType::VoxLocal;
    m.is_free = true;
    m.cost_per_1k = 0.0;
    m.cost_per_1k_input = 0.0;
    m.cost_per_1k_output = 0.0;
    m.supports_prompt_caching = true;
    m.capabilities.max_context = 200_000;
    m
}

/// A port nothing listens on: connections are refused.
fn dead_endpoint() -> String {
    let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let port = l.local_addr().unwrap().port();
    drop(l);
    format!("http://127.0.0.1:{port}")
}

fn cloud_cfg(local_endpoint: &str, cloud_fallback: bool) -> PredictPrivacyCfg {
    PredictPrivacyCfg {
        cloud_fallback,
        privacy_any: true,
        local_endpoint: Some(local_endpoint.to_string()),
        endpoint_source: EndpointSource::Configured,
    }
}

/// The cloud wire for a test: the OpenRouter route points at `cloud`, the legacy chat policy is
/// `auto` (it must not matter), and a dummy key exists.
fn cloud_env(cloud: &MockServer) -> (EnvGuard, CloudKey) {
    (
        EnvGuard::set(&[
            ("OPENROUTER_API_KEY", "canary-openrouter-key-0000"),
            ("OPENROUTER_BASE_URL", &cloud.uri()),
            ("VOX_CLOUD_FALLBACK_POLICY", "auto"),
        ]),
        CloudKey::present(),
    )
}

fn registry_with_cloud() -> ModelRegistry {
    let mut reg = candidate_registry();
    reg.register(cloud_spec());
    reg
}

async fn run(
    kind: PredictKind,
    context: &PredictContext,
    registry: &ModelRegistry,
    privacy: &PredictPrivacyCfg,
) -> Result<vox_orchestrator_mcp::predict::dispatch::Dispatched, DispatchError> {
    dispatch(&DispatchRequest {
        kind,
        context,
        draft: if kind == PredictKind::LiveGhost {
            Some("let me ")
        } else {
            None
        },
        registry,
        privacy,
        deadline: Duration::from_secs(5),
        skip_local: false,
    })
    .await
}

async fn count(server: &MockServer) -> usize {
    server.received_requests().await.unwrap().len()
}

#[tokio::test]
#[serial]
async fn flag_off_sends_nothing_to_the_cloud_for_every_kind() {
    let cloud = sse_server(&["cloud"]).await;
    let (_env, _key) = cloud_env(&cloud);
    let registry = registry_with_cloud();
    let privacy = cloud_cfg(&dead_endpoint(), false);
    for kind in PredictKind::ALL {
        let err = run(kind, &ctx(SAFE_SENTENCE), &registry, &privacy)
            .await
            .expect_err("local is down and cloud is off");
        let expected = if kind == PredictKind::LiveGhost {
            CloudDenied::KindNotAllowed
        } else {
            CloudDenied::FlagOff
        };
        assert!(
            matches!(&err, DispatchError::CloudDenied { why, .. } if *why == expected),
            "{kind:?}: {err:?}"
        );
    }
    assert_eq!(count(&cloud).await, 0, "no cloud request with the flag off");
}

#[tokio::test]
#[serial]
async fn positive_control_the_same_setup_with_the_flag_on_reaches_the_cloud_once() {
    let cloud = sse_server(&["cloud reply"]).await;
    let (_env, _key) = cloud_env(&cloud);
    let registry = registry_with_cloud();
    let privacy = cloud_cfg(&dead_endpoint(), true);
    let out = run(
        PredictKind::NextPrompt,
        &ctx(SAFE_SENTENCE),
        &registry,
        &privacy,
    )
    .await
    .expect("cloud answers");
    assert_eq!(out.source, Source::Cloud);
    assert_eq!(out.text, "cloud reply");
    assert_eq!(out.model_id, "test/cloud-mini");
    assert_eq!(count(&cloud).await, 1);
}

#[tokio::test]
#[serial]
async fn with_the_flag_on_next_prompt_and_reply_chips_reach_the_cloud_with_a_clean_body() {
    let c = canary();
    let history = [TurnRef {
        id: "a1",
        role: "assistant",
        content: &c.turn,
    }];
    let context = build_context(&history).unwrap();
    for kind in [PredictKind::NextPrompt, PredictKind::ReplyChips] {
        let cloud = sse_server(&["ok"]).await;
        let (_env, _key) = cloud_env(&cloud);
        let registry = registry_with_cloud();
        let privacy = cloud_cfg(&dead_endpoint(), true);
        let out = run(kind, &context, &registry, &privacy)
            .await
            .expect("cloud");
        assert_eq!(out.source, Source::Cloud, "{kind:?}");
        let bodies = recorded_bodies(&cloud).await;
        assert_eq!(bodies.len(), 1, "{kind:?}: exactly one cloud request");
        let wire = bodies[0].to_string();
        for f in &c.forbidden {
            assert!(
                !wire.contains(f.as_str()),
                "{kind:?}: {f} reached the cloud"
            );
        }
        assert!(wire.contains(&c.safe));
        let msgs = bodies[0]["messages"].as_array().unwrap();
        assert_eq!(msgs.len(), 3, "only the three prediction messages");
    }
}

#[tokio::test]
#[serial]
async fn live_ghost_never_goes_to_the_cloud_even_with_the_flag_on() {
    let cloud = sse_server(&["cloud"]).await;
    let (_env, _key) = cloud_env(&cloud);
    let registry = registry_with_cloud();
    let privacy = cloud_cfg(&dead_endpoint(), true);
    let err = run(
        PredictKind::LiveGhost,
        &ctx(SAFE_SENTENCE),
        &registry,
        &privacy,
    )
    .await
    .expect_err("ghost text is local only");
    assert!(
        matches!(
            err,
            DispatchError::CloudDenied {
                why: CloudDenied::KindNotAllowed,
                ..
            }
        ),
        "{err:?}"
    );
    assert_eq!(count(&cloud).await, 0);
}

#[tokio::test]
#[serial]
async fn a_privacy_boundary_other_than_any_blocks_the_cloud_for_every_kind() {
    let cloud = sse_server(&["cloud"]).await;
    let (_env, _key) = cloud_env(&cloud);
    let registry = registry_with_cloud();
    for mode in ["local_only", "mesh_only"] {
        vox_orchestrator::route_policy::set_test_privacy_override(Some(mode));
        let privacy = PredictPrivacyCfg {
            privacy_any: false,
            ..cloud_cfg(&dead_endpoint(), true)
        };
        // The config the engine would really build under this boundary.
        assert!(!PredictPrivacyCfg::from_env().privacy_any, "{mode}");
        for kind in PredictKind::ALL {
            let err = run(kind, &ctx(SAFE_SENTENCE), &registry, &privacy)
                .await
                .expect_err("cloud is not allowed");
            assert!(
                matches!(err, DispatchError::CloudDenied { .. }),
                "{mode} {kind:?}: {err:?}"
            );
        }
    }
    vox_orchestrator::route_policy::set_test_privacy_override(None);
    assert_eq!(count(&cloud).await, 0);
}

#[tokio::test]
#[serial]
async fn with_a_healthy_local_model_the_cloud_is_never_asked() {
    let cloud = sse_server(&["cloud"]).await;
    let local = sse_server(&["local"]).await;
    let (_env, _key) = cloud_env(&cloud);
    let registry = registry_with_cloud();
    let privacy = cloud_cfg(&local.uri(), true);
    let out = run(
        PredictKind::NextPrompt,
        &ctx(SAFE_SENTENCE),
        &registry,
        &privacy,
    )
    .await
    .unwrap();
    assert_eq!(out.source, Source::Local);
    assert_eq!(count(&local).await, 1);
    assert_eq!(count(&cloud).await, 0);
}

#[tokio::test]
#[serial]
async fn a_stronger_local_model_never_turns_into_a_cloud_request() {
    let cloud = sse_server(&["cloud"]).await;
    let third = sse_server(&["third"]).await;
    let (_env, _key) = cloud_env(&cloud);
    // The chat engine (what an untagged local model would be sent to) is the third server.
    let _chat = EnvGuard::set(&[("VOX_LOCAL_ENDPOINT", &third.uri())]);
    let mut registry = registry_with_cloud();
    registry.register(stronger_untagged_local());
    // A degraded candidate ranks as `Regressed`, and the selector puts a healthy local model
    // ahead of a regressed one whatever the predict bonus.
    registry.set_operational_status("predict/qwen3.5-0.8b", ModelOperationalStatus::Degraded);
    // Premise: the selector alone, restricted to local models, really would choose the untagged
    // model. If this stops holding, the assertions below prove nothing.
    let mut local_only = ModelSelectionRequest::from_intent(SelectionIntent::chat_predict());
    local_only.candidate_scope = CandidateScope::LocalOnly;
    let unreduced = decide(&local_only, &registry).expect("a local model");
    assert_eq!(unreduced.outcome.model_id, "strong-local");

    // Healthy candidate endpoint: one request to it, none to the chat engine or the cloud.
    let candidate = sse_server(&["candidate"]).await;
    let privacy = cloud_cfg(&candidate.uri(), true);
    let out = run(
        PredictKind::NextPrompt,
        &ctx(SAFE_SENTENCE),
        &registry,
        &privacy,
    )
    .await
    .unwrap();
    assert_eq!(out.source, Source::Local);
    assert_eq!(out.model_id, "predict/qwen3.5-0.8b");
    assert_eq!(count(&candidate).await, 1);
    assert_eq!(
        count(&third).await,
        0,
        "the stronger untagged model was used"
    );
    assert_eq!(count(&cloud).await, 0);

    // Genuinely down candidate: exactly one cloud request (a grant exists), none to the chat engine.
    let privacy = cloud_cfg(&dead_endpoint(), true);
    let out = run(
        PredictKind::NextPrompt,
        &ctx(SAFE_SENTENCE),
        &registry,
        &privacy,
    )
    .await
    .unwrap();
    assert_eq!(out.source, Source::Cloud);
    assert_eq!(count(&cloud).await, 1);
    assert_eq!(count(&third).await, 0);

    // The same outage with the flag off sends nothing anywhere.
    let privacy = cloud_cfg(&dead_endpoint(), false);
    run(
        PredictKind::NextPrompt,
        &ctx(SAFE_SENTENCE),
        &registry,
        &privacy,
    )
    .await
    .expect_err("flag off");
    assert_eq!(count(&cloud).await, 1, "still the one request from before");
    assert_eq!(count(&third).await, 0);
}

#[tokio::test]
#[serial]
async fn a_lan_endpoint_is_refused_as_local_and_only_the_cloud_may_send() {
    let cloud = sse_server(&["cloud"]).await;
    let (_env, _key) = cloud_env(&cloud);
    let registry = registry_with_cloud();
    let lan = "http://192.168.1.50:11434";

    let off = cloud_cfg(lan, false);
    let err = run(
        PredictKind::NextPrompt,
        &ctx(SAFE_SENTENCE),
        &registry,
        &off,
    )
    .await
    .expect_err("refused");
    assert!(
        matches!(
            err,
            DispatchError::CloudDenied { ref local, why: CloudDenied::FlagOff }
                if **local == DispatchError::Route(RouteRefusal::NotLoopback)
        ),
        "{err:?}"
    );
    assert_eq!(count(&cloud).await, 0);

    let on = cloud_cfg(lan, true);
    let out = run(PredictKind::NextPrompt, &ctx(SAFE_SENTENCE), &registry, &on)
        .await
        .unwrap();
    assert_eq!(out.source, Source::Cloud);
    assert_eq!(count(&cloud).await, 1);
}

#[test]
#[serial]
fn the_flag_is_read_only_from_its_own_key() {
    let _a = EnvGuard::set(&[
        ("VOX_PREDICT_CLOUD_FALLBACK", ""),
        ("VOX_PREDICT_LOCAL_ENDPOINT", ""),
        ("VOX_CLOUD_FALLBACK_POLICY", "always"),
    ]);
    assert!(
        !PredictPrivacyCfg::from_env().cloud_fallback,
        "legacy policy must not enable it"
    );
    drop(_a);
    let _b = EnvGuard::set(&[("VOX_PREDICT_CLOUD_FALLBACK", "true")]);
    assert!(PredictPrivacyCfg::from_env().cloud_fallback);
    drop(_b);
    let _c = EnvGuard::set(&[("VOX_PREDICT_CLOUD_FALLBACK", "false")]);
    assert!(!PredictPrivacyCfg::from_env().cloud_fallback);
}

#[test]
#[serial]
fn an_unset_endpoint_resolves_through_the_recorded_s1_verdict() {
    let _e = EnvGuard::set(&[("VOX_PREDICT_LOCAL_ENDPOINT", "")]);
    let cfg = PredictPrivacyCfg::from_env();
    let tiers = embedded_tiers();
    match tiers.sharing_verdict {
        Sharing::Dedicated => {
            assert_eq!(cfg.endpoint_source, EndpointSource::DedicatedDefault);
            assert_eq!(
                cfg.local_endpoint.as_deref(),
                Some(tiers.dedicated_default_endpoint.as_str())
            );
        }
        Sharing::Shared => assert_eq!(cfg.endpoint_source, EndpointSource::SharedChat),
    }
    let _set = EnvGuard::set(&[("VOX_PREDICT_LOCAL_ENDPOINT", " http://127.0.0.1:9 ")]);
    let cfg = PredictPrivacyCfg::from_env();
    assert_eq!(cfg.endpoint_source, EndpointSource::Configured);
    assert_eq!(cfg.local_endpoint.as_deref(), Some("http://127.0.0.1:9"));
    assert!(!cfg.resolved_endpoint().is_empty());
}

#[tokio::test]
#[serial]
async fn a_dedicated_default_keeps_predictions_off_the_chat_engine() {
    let dedicated = sse_server(&["dedicated"]).await;
    let chat = sse_server(&["chat"]).await;
    let _chat_env = EnvGuard::set(&[("VOX_LOCAL_ENDPOINT", &chat.uri())]);
    let registry = candidate_registry();

    let privacy = PredictPrivacyCfg::from_parts(
        None,
        DefaultEndpoint::Dedicated(dedicated.uri()),
        false,
        true,
    );
    assert_eq!(privacy.endpoint_source, EndpointSource::DedicatedDefault);
    let out = run(
        PredictKind::NextPrompt,
        &ctx(SAFE_SENTENCE),
        &registry,
        &privacy,
    )
    .await
    .unwrap();
    assert_eq!(out.text, "dedicated");
    assert_eq!(count(&dedicated).await, 1);
    assert_eq!(
        count(&chat).await,
        0,
        "an empty key must not mean the chat engine"
    );

    // Positive control: under a `shared` verdict the same setup does go to the chat engine.
    let shared = PredictPrivacyCfg::from_parts(None, DefaultEndpoint::Chat, false, true);
    assert_eq!(shared.endpoint_source, EndpointSource::SharedChat);
    let out = run(
        PredictKind::NextPrompt,
        &ctx(SAFE_SENTENCE),
        &registry,
        &shared,
    )
    .await
    .unwrap();
    assert_eq!(out.text, "chat");
    assert_eq!(count(&chat).await, 1);
    assert_eq!(count(&dedicated).await, 1);
}

#[tokio::test]
#[serial]
async fn with_only_a_cloud_model_registered_the_flag_alone_decides_whether_it_is_reached() {
    let cloud = sse_server(&["cloud"]).await;
    let (_env, _key) = cloud_env(&cloud);
    let mut registry = ModelRegistry::default();
    registry.register(cloud_spec());

    // No predict candidate exists, so the local route is refused; with the flag off the cloud
    // model must not be picked up as a stand-in for it.
    let off = cloud_cfg(&dead_endpoint(), false);
    for kind in PredictKind::ALL {
        let err = run(kind, &ctx(SAFE_SENTENCE), &registry, &off)
            .await
            .expect_err("flag off");
        assert!(
            matches!(
                &err,
                DispatchError::CloudDenied { local, .. }
                    if **local == DispatchError::Route(RouteRefusal::MissingPredictTag)
            ),
            "{kind:?}: {err:?}"
        );
    }
    assert_eq!(
        count(&cloud).await,
        0,
        "the cloud model served as a local route"
    );

    // Positive control: the same registry with the flag on does reach it.
    let on = cloud_cfg(&dead_endpoint(), true);
    let out = run(PredictKind::NextPrompt, &ctx(SAFE_SENTENCE), &registry, &on)
        .await
        .expect("cloud answers");
    assert_eq!(out.source, Source::Cloud);
    assert_eq!(count(&cloud).await, 1);
}

// ---- 664-04 Task 3: the served-model check, with a cloud route available -----------------------

mod engine_cloud {
    use super::*;
    use vox_orchestrator_mcp::predict::engine::{
        EngineDeps, GateRefusal, OwnedTurn, PredictOutcome, PredictRequest, PredictSource, Refusal,
        TierRefusal, no_observe, no_sink, run as engine_run,
    };
    use vox_orchestrator_mcp::predict::memo::Memo;
    use vox_orchestrator_mcp::predict::model_check::ModelCheckCache;
    use vox_orchestrator_mcp::predict::supersede::SupersedeRegistry;

    fn open_gate(_: PredictKind) -> Result<(), GateRefusal> {
        Ok(())
    }
    fn live_tier(_: PredictKind) -> Result<&'static str, TierRefusal> {
        Ok("local-live")
    }
    fn clock() -> u64 {
        0
    }

    /// A local server that streams a reply and answers the models listing as given.
    async fn local(status: u16, models_body: &str) -> MockServer {
        let server = sse_server(&["local reply"]).await;
        Mock::given(method("GET"))
            .and(path("/v1/models"))
            .respond_with(ResponseTemplate::new(status).set_body_string(models_body))
            .mount(&server)
            .await;
        server
    }

    async fn engine(privacy: &PredictPrivacyCfg, registry: &ModelRegistry) -> PredictOutcome {
        let (memo, supersede, cache) = (
            Memo::new(),
            SupersedeRegistry::new(),
            ModelCheckCache::new(),
        );
        let deps = EngineDeps {
            privacy,
            registry,
            gate: &open_gate,
            tier: &live_tier,
            memo: &memo,
            supersede: &supersede,
            model_cache: &cache,
            clock: &clock,
            deadline: |_| Duration::from_secs(30), // wiring under test, not timing: cold starts are slow
            observe: &no_observe,
            sink: &no_sink,
        };
        let req = PredictRequest {
            session_id: "s".into(),
            kind: PredictKind::NextPrompt,
            draft: None,
            request_id: None,
            history: vec![OwnedTurn {
                id: "a1".into(),
                role: "assistant".into(),
                content: SAFE_SENTENCE.into(),
            }],
        };
        engine_run(&req, &deps).await
    }

    const PINNED_LISTING: &str = r#"{"data":[{"id":"qwen3.5-0.8b"}]}"#;

    #[tokio::test]
    #[serial]
    async fn a_mismatch_never_falls_through_to_the_cloud() {
        let cloud = sse_server(&["cloud reply"]).await;
        let (_env, _key) = cloud_env(&cloud);
        let wrong = local(200, r#"{"data":[{"id":"some-other-model"}]}"#).await;
        let privacy = cloud_cfg(&wrong.uri(), true);

        let out = engine(&privacy, &registry_with_cloud()).await;

        assert_eq!(out, PredictOutcome::Refused(Refusal::ModelMismatch));
        assert_eq!(
            count(&cloud).await,
            0,
            "a mismatch fell through to the cloud"
        );
        let local_completions = wrong
            .received_requests()
            .await
            .unwrap()
            .iter()
            .filter(|r| r.url.path() == "/v1/chat/completions")
            .count();
        assert_eq!(local_completions, 0);
    }

    #[tokio::test]
    #[serial]
    async fn positive_control_an_unverified_local_endpoint_skips_to_the_granted_cloud_only() {
        let cloud = sse_server(&["cloud reply"]).await;
        let (_env, _key) = cloud_env(&cloud);
        let unreadable = local(500, "boom").await;
        let privacy = cloud_cfg(&unreadable.uri(), true);

        let out = engine(&privacy, &registry_with_cloud()).await;

        let PredictOutcome::Ok(p) = out else {
            panic!("{out:?}")
        };
        assert_eq!(p.source, PredictSource::Cloud);
        assert_eq!(
            count(&cloud).await,
            1,
            "the one grant-checked cloud request"
        );
        let local_completions = unreadable
            .received_requests()
            .await
            .unwrap()
            .iter()
            .filter(|r| r.url.path() == "/v1/chat/completions")
            .count();
        assert_eq!(
            local_completions, 0,
            "the unverified local endpoint was used"
        );
    }

    #[tokio::test]
    #[serial]
    async fn an_unverified_endpoint_with_no_grant_sends_nothing_anywhere() {
        let cloud = sse_server(&["cloud reply"]).await;
        let (_env, _key) = cloud_env(&cloud);
        let unreadable = local(500, "boom").await;
        let privacy = cloud_cfg(&unreadable.uri(), false);

        let out = engine(&privacy, &registry_with_cloud()).await;

        assert_eq!(out, PredictOutcome::Refused(Refusal::ModelUnverified));
        assert_eq!(count(&cloud).await, 0);
        let local_completions = unreadable
            .received_requests()
            .await
            .unwrap()
            .iter()
            .filter(|r| r.url.path() == "/v1/chat/completions")
            .count();
        assert_eq!(local_completions, 0);
    }

    #[tokio::test]
    #[serial]
    async fn control_a_confirmed_local_endpoint_answers_and_the_cloud_is_untouched() {
        let cloud = sse_server(&["cloud reply"]).await;
        let (_env, _key) = cloud_env(&cloud);
        let good = local(200, PINNED_LISTING).await;
        let privacy = cloud_cfg(&good.uri(), true);

        let out = engine(&privacy, &registry_with_cloud()).await;

        let PredictOutcome::Ok(p) = out else {
            panic!("{out:?}")
        };
        assert_eq!(p.source, PredictSource::Local);
        assert_eq!(count(&cloud).await, 0);
    }
}
