//! Wire-level tests of the prediction engine (664-04): what the engine sends, and what it
//! refuses to send, counted at a loopback mock server. Every "nothing was sent" assertion has a
//! "something was sent" counterpart in this file.

use std::time::Duration;

use vox_orchestrator::models::{ModelRegistry, ModelSpec, PricingSource, ProviderType};
use vox_orchestrator_mcp::predict::PredictKind;
use vox_orchestrator_mcp::predict::candidate::{local_registry, registry_for};
use vox_orchestrator_mcp::predict::engine::{
    EngineDeps, GateRefusal, OwnedTurn, PredictOutcome, PredictRequest, PredictSource, Refusal,
    TierRefusal, default_deadline, production_gate, production_tier, run,
};
use vox_orchestrator_mcp::predict::memo::Memo;
use vox_orchestrator_mcp::predict::model_check::ModelCheckCache;
use vox_orchestrator_mcp::predict::route::{EndpointSource, PredictPrivacyCfg};
use vox_orchestrator_mcp::predict::supersede::SupersedeRegistry;
use wiremock::matchers::{method, path};
use wiremock::{Mock, MockServer, ResponseTemplate};

const SAFE_TURN: &str = "The migration finished without errors.";

/// Points `VOX_HOME` at an empty per-process directory before any test runs.
#[ctor::ctor(unsafe)]
fn hermetic_home() {
    let dir = std::env::temp_dir().join(format!("predict-engine-home-{}", std::process::id()));
    let _ = std::fs::create_dir_all(&dir);
    // SAFETY: runs before main and before any test thread exists.
    unsafe { std::env::set_var("VOX_HOME", &dir) };
}

#[dtor::dtor]
fn remove_hermetic_home() {
    let _ = std::fs::remove_dir_all(
        std::env::temp_dir().join(format!("predict-engine-home-{}", std::process::id())),
    );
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

async fn completion_requests(server: &MockServer) -> usize {
    server
        .received_requests()
        .await
        .expect("request recording is on")
        .iter()
        .filter(|r| r.url.path() == "/v1/chat/completions")
        .count()
}

fn cfg(endpoint: &str, cloud_fallback: bool) -> PredictPrivacyCfg {
    PredictPrivacyCfg {
        cloud_fallback,
        privacy_any: true,
        local_endpoint: Some(endpoint.to_string()),
        endpoint_source: EndpointSource::Configured,
    }
}

fn turn(id: &str, role: &str, content: &str) -> OwnedTurn {
    OwnedTurn {
        id: id.into(),
        role: role.into(),
        content: content.into(),
    }
}

fn request(kind: PredictKind, draft: Option<&str>, history: Vec<OwnedTurn>) -> PredictRequest {
    PredictRequest {
        session_id: "sess-1".into(),
        kind,
        draft: draft.map(str::to_string),
        request_id: None,
        history,
    }
}

fn clean_history() -> Vec<OwnedTurn> {
    vec![turn("u1", "user", "hi"), turn("a1", "assistant", SAFE_TURN)]
}

fn permissive_gate(_: PredictKind) -> Result<(), GateRefusal> {
    Ok(())
}

fn live_tier(_: PredictKind) -> Result<&'static str, TierRefusal> {
    Ok("local-live")
}

fn zero_clock() -> u64 {
    0
}

struct Harness {
    registry: ModelRegistry,
    memo: Memo,
    supersede: SupersedeRegistry,
    cache: ModelCheckCache,
}

impl Harness {
    fn new() -> Self {
        Self {
            registry: local_registry(),
            memo: Memo::new(),
            supersede: SupersedeRegistry::new(),
            cache: ModelCheckCache::new(),
        }
    }

    fn deps<'a>(
        &'a self,
        privacy: &'a PredictPrivacyCfg,
        gate: &'a vox_orchestrator_mcp::predict::engine::GateFn,
        tier: &'a vox_orchestrator_mcp::predict::engine::TierFn,
    ) -> EngineDeps<'a> {
        EngineDeps {
            privacy,
            registry: &self.registry,
            gate,
            tier,
            memo: &self.memo,
            supersede: &self.supersede,
            model_cache: &self.cache,
            clock: &zero_clock,
            deadline: default_deadline,
        }
    }
}

#[tokio::test]
async fn a_clean_request_with_open_hooks_reaches_the_mock_exactly_once() {
    let server = sse_server(&["Sounds ", "good."]).await;
    let privacy = cfg(&server.uri(), false);
    let h = Harness::new();
    let deps = h.deps(&privacy, &permissive_gate, &live_tier);

    let out = run(
        &request(PredictKind::NextPrompt, None, clean_history()),
        &deps,
    )
    .await;

    let PredictOutcome::Ok(p) = out else {
        panic!("expected a prediction, got {out:?}")
    };
    assert_eq!(p.source, PredictSource::Local);
    assert_eq!(p.text.as_deref(), Some("Sounds good."));
    assert_eq!(p.tier, "local-live");
    assert_eq!(p.model_id, "predict/qwen3.5-0.8b");
    assert_eq!(completion_requests(&server).await, 1);
}

#[tokio::test]
async fn the_production_hooks_refuse_before_any_request() {
    let server = sse_server(&["never"]).await;
    let privacy = cfg(&server.uri(), false);
    let h = Harness::new();

    // Both hooks closed: the gate speaks first.
    let deps = h.deps(&privacy, &production_gate, &production_tier);
    let out = run(
        &request(PredictKind::NextPrompt, None, clean_history()),
        &deps,
    )
    .await;
    assert_eq!(out, PredictOutcome::Refused(Refusal::GateNoOfflineResult));

    // Gate open, tier closed.
    let deps = h.deps(&privacy, &permissive_gate, &production_tier);
    let out = run(
        &request(PredictKind::NextPrompt, None, clean_history()),
        &deps,
    )
    .await;
    assert_eq!(out, PredictOutcome::Refused(Refusal::TierOff));

    assert_eq!(completion_requests(&server).await, 0, "a hook failed open");

    // Control: with both open the same request does reach the server.
    let deps = h.deps(&privacy, &permissive_gate, &live_tier);
    let out = run(
        &request(PredictKind::NextPrompt, None, clean_history()),
        &deps,
    )
    .await;
    assert!(matches!(out, PredictOutcome::Ok(_)), "{out:?}");
    assert_eq!(completion_requests(&server).await, 1);
}

#[tokio::test]
async fn live_ghost_needs_a_non_blank_draft() {
    let server = sse_server(&["x"]).await;
    let privacy = cfg(&server.uri(), false);
    let h = Harness::new();
    let deps = h.deps(&privacy, &permissive_gate, &live_tier);

    for draft in [None, Some(""), Some("   \n")] {
        let out = run(
            &request(PredictKind::LiveGhost, draft, clean_history()),
            &deps,
        )
        .await;
        assert_eq!(
            out,
            PredictOutcome::Refused(Refusal::DraftRequired),
            "{draft:?}"
        );
    }
    assert_eq!(completion_requests(&server).await, 0);

    let out = run(
        &request(PredictKind::LiveGhost, Some("let me "), clean_history()),
        &deps,
    )
    .await;
    assert!(matches!(out, PredictOutcome::Ok(_)), "{out:?}");
    assert_eq!(completion_requests(&server).await, 1);
}

#[tokio::test]
async fn a_history_without_a_usable_assistant_turn_is_refused_before_any_request() {
    let server = sse_server(&["x"]).await;
    let privacy = cfg(&server.uri(), false);
    let h = Harness::new();
    let deps = h.deps(&privacy, &permissive_gate, &live_tier);

    let out = run(
        &request(
            PredictKind::NextPrompt,
            None,
            vec![turn("u1", "user", "hi")],
        ),
        &deps,
    )
    .await;
    assert_eq!(out, PredictOutcome::Refused(Refusal::PrivacyNoTurn));

    // An assistant turn that is only a terminal envelope scrubs to nothing.
    let only_terminal = "<terminal_context>ls -la\ntotal 0</terminal_context>";
    let out = run(
        &request(
            PredictKind::NextPrompt,
            None,
            vec![turn("a1", "assistant", only_terminal)],
        ),
        &deps,
    )
    .await;
    assert_eq!(out, PredictOutcome::Refused(Refusal::PrivacyEmpty));
    assert_eq!(completion_requests(&server).await, 0);
}

fn untagged_stronger_local() -> ModelSpec {
    ModelSpec {
        id: "strong-local".into(),
        canonical_slug: "strong-local".into(),
        provider: "voxlocal".into(),
        provider_type: ProviderType::VoxLocal,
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
        supports_prompt_caching: true,
        pricing_source: PricingSource::UserConfig,
        supported_parameters: vec![],
    }
}

#[tokio::test]
async fn a_stronger_untagged_local_model_never_receives_the_prediction() {
    let candidate = sse_server(&["from the candidate"]).await;
    // Cloud flag on: the registry is the server registry plus the candidate.
    let privacy = cfg(&candidate.uri(), true);
    let mut server_registry = ModelRegistry::default();
    server_registry.register(untagged_stronger_local());
    let mut h = Harness::new();
    h.registry = registry_for(&privacy, &server_registry);
    assert!(
        h.registry
            .list_models()
            .iter()
            .any(|m| m.id == "strong-local"),
        "premise: the stronger model is in the registry"
    );
    let deps = h.deps(&privacy, &permissive_gate, &live_tier);

    let out = run(
        &request(PredictKind::NextPrompt, None, clean_history()),
        &deps,
    )
    .await;

    let PredictOutcome::Ok(p) = out else {
        panic!("{out:?}")
    };
    assert_eq!(p.model_id, "predict/qwen3.5-0.8b");
    assert_eq!(p.text.as_deref(), Some("from the candidate"));
    assert_eq!(completion_requests(&candidate).await, 1);
}

#[tokio::test]
async fn the_whole_request_runs_under_one_deadline() {
    // A server that answers after longer than the (shortened) budget.
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/v1/chat/completions"))
        .respond_with(
            ResponseTemplate::new(200)
                .set_delay(Duration::from_millis(1500))
                .insert_header("content-type", "text/event-stream")
                .set_body_string(sse(&["late"])),
        )
        .mount(&server)
        .await;
    let privacy = cfg(&server.uri(), false);
    let h = Harness::new();
    let mut deps = h.deps(&privacy, &permissive_gate, &live_tier);
    deps.deadline = |_| Duration::from_millis(200);

    let started = std::time::Instant::now();
    let out = run(
        &request(PredictKind::NextPrompt, None, clean_history()),
        &deps,
    )
    .await;

    assert!(
        matches!(out, PredictOutcome::Refused(Refusal::Timeout)),
        "{out:?}"
    );
    assert!(
        started.elapsed() < Duration::from_millis(1200),
        "the budget did not bound the request"
    );
}
