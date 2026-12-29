//! Wire-level tests of the prediction engine (664-04): what the engine sends, and what it
//! refuses to send, counted at a loopback mock server. Every "nothing was sent" assertion has a
//! "something was sent" counterpart in this file.

use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use vox_orchestrator::models::{ModelRegistry, ModelSpec, PricingSource, ProviderType};
use vox_orchestrator_mcp::predict::PredictKind;
use vox_orchestrator_mcp::predict::candidate::{local_registry, registry_for};
use vox_orchestrator_mcp::predict::engine::{
    EngineDeps, GateRefusal, OwnedTurn, PredictOutcome, PredictRequest, PredictSource, Refusal,
    TierRefusal, no_observe, no_sink, run,
};
use vox_orchestrator_mcp::predict::memo::Memo;
use vox_orchestrator_mcp::predict::model_check::ModelCheckCache;
use vox_orchestrator_mcp::predict::route::{EndpointSource, PredictPrivacyCfg};
use vox_orchestrator_mcp::predict::supersede::SupersedeRegistry;
use vox_orchestrator_mcp::predict::tier_runtime::TierRuntime;
use vox_populi::mens::predict_tier_policy::HostKey;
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

async fn sse_only(pieces: &[&str]) -> MockServer {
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

/// The name the pinned base is served under.
const SERVED: &str = "qwen3.5-0.8b";

async fn mount_models(server: &MockServer, status: u16, body: &str) {
    Mock::given(method("GET"))
        .and(path("/v1/models"))
        .respond_with(ResponseTemplate::new(status).set_body_string(body))
        .mount(server)
        .await;
}

fn listing(ids: &[&str]) -> String {
    let data: Vec<_> = ids
        .iter()
        .map(|i| serde_json::json!({"id": i, "object": "model"}))
        .collect();
    serde_json::json!({"object": "list", "data": data}).to_string()
}

async fn models_requests(server: &MockServer) -> usize {
    server
        .received_requests()
        .await
        .expect("request recording is on")
        .iter()
        .filter(|r| r.url.path() == "/v1/models")
        .count()
}

async fn bodies(server: &MockServer) -> Vec<serde_json::Value> {
    server
        .received_requests()
        .await
        .expect("request recording is on")
        .iter()
        .filter(|r| r.url.path() == "/v1/chat/completions")
        .map(|r| serde_json::from_slice(&r.body).expect("json body"))
        .collect()
}

/// A loopback server that serves the pinned model AND streams `pieces`.
async fn sse_server(pieces: &[&str]) -> MockServer {
    let server = sse_only(pieces).await;
    mount_models(&server, 200, &listing(&[SERVED])).await;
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

/// A gate with no recorded result (what the production gate was before 664-08 recorded one).
fn closed_gate(_: PredictKind) -> Result<(), GateRefusal> {
    Err(GateRefusal::NoOfflineResult)
}

fn permissive_gate(_: PredictKind) -> Result<(), GateRefusal> {
    Ok(())
}

fn live_tier(_: PredictKind) -> Result<&'static str, TierRefusal> {
    Ok("local-live")
}

fn off_tier(_: PredictKind) -> Result<&'static str, TierRefusal> {
    Err(TierRefusal::Off)
}

struct Harness {
    registry: ModelRegistry,
    memo: Memo,
    supersede: SupersedeRegistry,
    cache: ModelCheckCache,
    now: Arc<AtomicU64>,
    clock: Box<dyn Fn() -> u64 + Send + Sync>,
}

impl Harness {
    fn new() -> Self {
        let now = Arc::new(AtomicU64::new(0));
        Self {
            registry: local_registry(),
            memo: Memo::new(),
            supersede: SupersedeRegistry::new(),
            cache: ModelCheckCache::new(),
            now: now.clone(),
            clock: Box::new(move || now.load(Ordering::SeqCst)),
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
            clock: &*self.clock,
            deadline: |_| Duration::from_secs(10), // not timing under test; cold starts are slow
            observe: &no_observe,
            sink: &no_sink,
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
async fn a_closed_gate_and_an_unmeasured_tier_refuse_before_any_request() {
    let server = sse_server(&["never"]).await;
    let privacy = cfg(&server.uri(), false);
    let h = Harness::new();
    // The production tier reads per-host state; the test runtime reads an empty temp directory.
    let state = tempfile::tempdir().unwrap();
    let host = HostKey {
        os: "test".into(),
        arch: "test".into(),
        chip: "test".into(),
        base_pin: "test".into(),
        endpoint: server.uri(),
    };
    let runtime = TierRuntime::new(state.path(), host, None);
    let unmeasured = move |k: PredictKind| runtime.check(k, 1_800_000_000_000);

    // Both hooks closed: the gate speaks first.
    let deps = h.deps(&privacy, &closed_gate, &unmeasured);
    let out = run(
        &request(PredictKind::NextPrompt, None, clean_history()),
        &deps,
    )
    .await;
    assert_eq!(out, PredictOutcome::Refused(Refusal::GateNoOfflineResult));

    // Gate open, no measurement for this host: unmeasured, not off and never live.
    let deps = h.deps(&privacy, &permissive_gate, &unmeasured);
    let out = run(
        &request(PredictKind::NextPrompt, None, clean_history()),
        &deps,
    )
    .await;
    assert_eq!(out, PredictOutcome::Refused(Refusal::TierUnmeasured));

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
    mount_models(&server, 200, &listing(&[SERVED])).await;
    Mock::given(method("POST"))
        .and(path("/v1/chat/completions"))
        .respond_with(
            ResponseTemplate::new(200)
                .set_delay(Duration::from_millis(4000))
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
        started.elapsed() < Duration::from_millis(3000),
        "the budget did not bound the request"
    );
}

// ---- Task 3: memo, prefix stability, stop rule, filters, served-model identity ----------------

fn secret_token() -> String {
    ["sk-proj-", "TraceSecretToken1234567890abcdef"].concat()
}

async fn go(h: &Harness, privacy: &PredictPrivacyCfg, req: &PredictRequest) -> PredictOutcome {
    let deps = h.deps(privacy, &permissive_gate, &live_tier);
    run(req, &deps).await
}

/// Port 1 refuses connections. Not a port that was opened and closed: the system can give
/// that one to a test server running in parallel, which then answers.
fn dead_endpoint() -> String {
    "http://127.0.0.1:1".into()
}

#[tokio::test]
async fn a_repeated_request_in_the_same_turn_is_answered_from_the_memo() {
    let server = sse_server(&["Sounds ", "good."]).await;
    let privacy = cfg(&server.uri(), false);
    let h = Harness::new();
    let req = request(PredictKind::NextPrompt, None, clean_history());

    let PredictOutcome::Ok(first) = go(&h, &privacy, &req).await else {
        panic!("first run")
    };
    let PredictOutcome::Ok(second) = go(&h, &privacy, &req).await else {
        panic!("second run")
    };

    assert_eq!(first.source, PredictSource::Local);
    assert_eq!(second.source, PredictSource::Memo);
    assert_eq!(first.text, second.text);
    assert_eq!(
        completion_requests(&server).await,
        1,
        "one model call in total"
    );
    assert_eq!(
        models_requests(&server).await,
        1,
        "a memo hit checks nothing"
    );
}

#[tokio::test]
async fn every_part_of_the_memo_key_matters() {
    let server = sse_server(&["go on"]).await;
    let privacy = cfg(&server.uri(), false);
    let h = Harness::new();
    let ghost = |draft: &str| request(PredictKind::LiveGhost, Some(draft), clean_history());
    let mut other_turn = request(PredictKind::LiveGhost, Some("let me "), clean_history());
    other_turn
        .history
        .push(turn("a2", "assistant", "A later answer."));
    let mut other_session = ghost("let me ");
    other_session.session_id = "sess-2".into();
    let next_prompt = request(PredictKind::NextPrompt, None, clean_history());

    // (request, completion requests expected after it)
    let steps = [
        (ghost("let me "), 1),
        (ghost("let me "), 1),
        (ghost("let me go"), 2),
        (next_prompt, 3),
        (other_turn, 4),
        (other_session, 5),
        (ghost("let me "), 5),
    ];
    for (i, (req, want)) in steps.iter().enumerate() {
        let out = go(&h, &privacy, req).await;
        assert!(matches!(out, PredictOutcome::Ok(_)), "step {i}: {out:?}");
        assert_eq!(completion_requests(&server).await, *want, "step {i}");
    }
}

#[tokio::test]
async fn empty_and_filtered_out_outcomes_are_never_stored() {
    let blank = sse_server(&[" ", "\n"]).await;
    let privacy = cfg(&blank.uri(), false);
    let h = Harness::new();
    let req = request(PredictKind::NextPrompt, None, clean_history());
    assert_eq!(go(&h, &privacy, &req).await, PredictOutcome::Empty);
    assert_eq!(go(&h, &privacy, &req).await, PredictOutcome::Empty);
    assert_eq!(
        completion_requests(&blank).await,
        2,
        "an empty outcome was cached"
    );
    assert!(h.memo.is_empty());

    // A model that echoes a secret shape is filtered out, not returned and not cached.
    let leaky = sse_server(&["use ", &secret_token()]).await;
    let privacy = cfg(&leaky.uri(), false);
    let h = Harness::new();
    assert_eq!(go(&h, &privacy, &req).await, PredictOutcome::Empty);
    assert_eq!(go(&h, &privacy, &req).await, PredictOutcome::Empty);
    assert_eq!(completion_requests(&leaky).await, 2);

    // Control: a clean answer from the same kind of server is stored.
    let clean = sse_server(&["fine"]).await;
    let privacy = cfg(&clean.uri(), false);
    let h = Harness::new();
    assert!(matches!(
        go(&h, &privacy, &req).await,
        PredictOutcome::Ok(_)
    ));
    assert_eq!(h.memo.len(), 1);
}

#[tokio::test]
async fn a_refusal_is_never_stored() {
    let server = sse_server(&["x"]).await;
    let privacy = cfg(&server.uri(), false);
    let h = Harness::new();
    let no_draft = request(PredictKind::LiveGhost, None, clean_history());
    assert_eq!(
        go(&h, &privacy, &no_draft).await,
        PredictOutcome::Refused(Refusal::DraftRequired)
    );
    assert!(h.memo.is_empty());
}

#[tokio::test]
async fn a_memo_entry_expires_by_the_injected_clock() {
    let server = sse_server(&["go on"]).await;
    let privacy = cfg(&server.uri(), false);
    let mut h = Harness::new();
    h.memo = Memo::with_limits(64, 1000);
    let req = request(PredictKind::NextPrompt, None, clean_history());

    h.now.store(0, Ordering::SeqCst);
    assert!(matches!(
        go(&h, &privacy, &req).await,
        PredictOutcome::Ok(_)
    ));
    h.now.store(999, Ordering::SeqCst);
    assert!(matches!(
        go(&h, &privacy, &req).await,
        PredictOutcome::Ok(_)
    ));
    assert_eq!(
        completion_requests(&server).await,
        1,
        "still fresh at 999 ms"
    );
    h.now.store(1000, Ordering::SeqCst);
    assert!(matches!(
        go(&h, &privacy, &req).await,
        PredictOutcome::Ok(_)
    ));
    assert_eq!(completion_requests(&server).await, 2, "expired at 1000 ms");
    assert_eq!(
        models_requests(&server).await,
        1,
        "the confirmation is still cached"
    );
}

#[tokio::test]
async fn live_ghost_requests_share_a_byte_identical_prefix_and_only_the_last_message_has_the_draft()
{
    let server = sse_server(&["go on"]).await;
    let privacy = cfg(&server.uri(), false);
    let h = Harness::new();
    for draft in ["zebra quartz", "zebra quartz mango"] {
        let req = request(PredictKind::LiveGhost, Some(draft), clean_history());
        assert!(matches!(
            go(&h, &privacy, &req).await,
            PredictOutcome::Ok(_)
        ));
    }
    let sent = bodies(&server).await;
    assert_eq!(sent.len(), 2);
    let msgs = |i: usize| sent[i]["messages"].as_array().expect("messages").clone();
    let (a, b) = (msgs(0), msgs(1));
    assert!(a.len() >= 2 && a.len() == b.len());
    let last = a.len() - 1;
    assert_eq!(a[..last], b[..last], "the prefix must be byte-identical");
    assert_ne!(a[last], b[last]);
    for m in &a[..last] {
        assert!(
            !m.to_string().contains("zebra"),
            "the draft leaked into the prefix"
        );
    }
    assert!(a[last].to_string().contains("zebra quartz"));
    assert!(b[last].to_string().contains("zebra quartz mango"));
}

#[tokio::test]
async fn single_line_kinds_end_at_the_first_newline_and_chips_keep_their_lines() {
    let server = sse_server(&["first line\nsecond line"]).await;
    let privacy = cfg(&server.uri(), false);
    let h = Harness::new();
    let PredictOutcome::Ok(p) = go(
        &h,
        &privacy,
        &request(PredictKind::NextPrompt, None, clean_history()),
    )
    .await
    else {
        panic!("next_prompt")
    };
    assert_eq!(p.text.as_deref(), Some("first line"));

    let chips = sse_server(&["Yes\n- No\n3. Maybe"]).await;
    let privacy = cfg(&chips.uri(), false);
    let PredictOutcome::Ok(p) = go(
        &h,
        &privacy,
        &request(PredictKind::ReplyChips, None, clean_history()),
    )
    .await
    else {
        panic!("reply_chips")
    };
    assert_eq!(p.chips, vec!["Yes", "No", "Maybe"]);
}

#[tokio::test]
async fn the_pinned_model_listed_lets_the_request_through_with_one_check() {
    let server = sse_server(&["fine"]).await;
    let privacy = cfg(&server.uri(), false);
    let h = Harness::new();
    let req = request(PredictKind::NextPrompt, None, clean_history());
    assert!(matches!(
        go(&h, &privacy, &req).await,
        PredictOutcome::Ok(_)
    ));
    assert_eq!(models_requests(&server).await, 1);
    assert_eq!(completion_requests(&server).await, 1);
}

#[tokio::test]
async fn a_different_served_model_is_refused_with_no_completion_request() {
    let server = sse_only(&["never"]).await;
    mount_models(&server, 200, &listing(&["some-other-model"])).await;
    let privacy = cfg(&server.uri(), false);
    let h = Harness::new();
    let req = request(PredictKind::NextPrompt, None, clean_history());
    assert_eq!(
        go(&h, &privacy, &req).await,
        PredictOutcome::Refused(Refusal::ModelMismatch)
    );
    assert_eq!(completion_requests(&server).await, 0);
    assert_eq!(models_requests(&server).await, 1);

    // The mismatch is remembered for the short negative TTL only.
    assert_eq!(
        go(&h, &privacy, &req).await,
        PredictOutcome::Refused(Refusal::ModelMismatch)
    );
    assert_eq!(models_requests(&server).await, 1, "cached");
    h.now.store(5_000, Ordering::SeqCst);
    let _ = go(&h, &privacy, &req).await;
    assert_eq!(
        models_requests(&server).await,
        2,
        "re-checked after the negative TTL"
    );
    assert_eq!(completion_requests(&server).await, 0);
}

#[tokio::test]
async fn an_unreadable_model_listing_refuses_as_unverified_with_the_cloud_flag_off() {
    let req = request(PredictKind::NextPrompt, None, clean_history());
    let h = Harness::new();
    for (status, body) in [(500, "boom"), (200, "not json"), (404, "")] {
        let server = sse_only(&["never"]).await;
        mount_models(&server, status, body).await;
        let privacy = cfg(&server.uri(), false);
        assert_eq!(
            go(&h, &privacy, &req).await,
            PredictOutcome::Refused(Refusal::ModelUnverified),
            "{status} {body}"
        );
        assert_eq!(completion_requests(&server).await, 0, "{status} {body}");
    }
    // No answer at all: nothing listens.
    let privacy = cfg(&dead_endpoint(), false);
    assert_eq!(
        go(&h, &privacy, &req).await,
        PredictOutcome::Refused(Refusal::ModelUnverified)
    );
}

#[tokio::test]
async fn the_listing_is_cached_for_the_positive_ttl_then_asked_again() {
    let server = sse_server(&["fine"]).await;
    let privacy = cfg(&server.uri(), false);
    let h = Harness::new();
    let ghost = |d: &str| request(PredictKind::LiveGhost, Some(d), clean_history());
    for d in ["a", "ab"] {
        assert!(matches!(
            go(&h, &privacy, &ghost(d)).await,
            PredictOutcome::Ok(_)
        ));
    }
    assert_eq!(
        models_requests(&server).await,
        1,
        "second run is a cache hit"
    );
    h.now.store(60_000, Ordering::SeqCst);
    assert!(matches!(
        go(&h, &privacy, &ghost("abc")).await,
        PredictOutcome::Ok(_)
    ));
    assert_eq!(
        models_requests(&server).await,
        2,
        "asked again after the TTL"
    );
}

// ---- 664-05: newest request wins ----------------------------------------------------------

/// A loopback server that serves the pinned model and answers a completion only after `delay`.
async fn slow_server(pieces: &[&str], delay: Duration) -> MockServer {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/v1/chat/completions"))
        .respond_with(
            ResponseTemplate::new(200)
                .insert_header("content-type", "text/event-stream")
                .set_body_string(sse(pieces))
                .set_delay(delay),
        )
        .mount(&server)
        .await;
    mount_models(&server, 200, &listing(&[SERVED])).await;
    server
}

fn with_id(mut req: PredictRequest, id: u64) -> PredictRequest {
    req.request_id = Some(id);
    req
}

async fn wait_until(what: &str, mut cond: impl FnMut() -> bool) {
    for _ in 0..500 {
        if cond() {
            return;
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    panic!("timed out waiting for {what}");
}

#[tokio::test]
async fn a_newer_request_for_the_same_session_and_kind_supersedes_the_older_one_at_once() {
    let server = slow_server(&["Sounds good."], Duration::from_millis(2500)).await;
    let privacy = cfg(&server.uri(), false);
    let h = Harness::new();
    let older = with_id(request(PredictKind::NextPrompt, None, clean_history()), 1);
    let newer = with_id(request(PredictKind::NextPrompt, None, clean_history()), 2);

    // Measured from the moment the newer request starts: a cold first poll of the older one can
    // block the (single-threaded) test runtime for seconds under load, which says nothing about
    // whether the older call waited for the model.
    let newer_started = std::cell::Cell::new(None);
    let a = async {
        let out = go(&h, &privacy, &older).await;
        (out, std::time::Instant::now())
    };
    let b = async {
        tokio::time::sleep(Duration::from_millis(100)).await;
        newer_started.set(Some(std::time::Instant::now()));
        go(&h, &privacy, &newer).await
    };
    let ((a_out, a_done), b_out) = tokio::join!(a, b);
    let a_took = a_done.saturating_duration_since(newer_started.get().expect("newer started"));

    assert_eq!(a_out, PredictOutcome::Superseded);
    // Allow debug-mode regex redaction headroom before supersede.register runs while proving a did not wait 2500ms.
    assert!(
        a_took < Duration::from_millis(1500),
        "the older call waited for the model: {a_took:?} after the newer request started"
    );
    assert!(matches!(b_out, PredictOutcome::Ok(_)), "{b_out:?}");
    assert!(h.supersede.is_empty(), "a registry entry leaked");
}

#[tokio::test]
async fn an_older_request_arriving_late_is_refused_without_a_model_call() {
    let server = slow_server(&["Sounds good."], Duration::from_millis(800)).await;
    let privacy = cfg(&server.uri(), false);
    let h = Harness::new();
    let newer = with_id(request(PredictKind::NextPrompt, None, clean_history()), 2);
    let older = with_id(request(PredictKind::NextPrompt, None, clean_history()), 1);

    let b = go(&h, &privacy, &newer);
    let a = async {
        // The newer request is in flight (its model call has been sent) when the older arrives.
        for _ in 0..300 {
            if completion_requests(&server).await == 1 {
                break;
            }
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
        assert_eq!(completion_requests(&server).await, 1, "newer never sent");
        let out = go(&h, &privacy, &older).await;
        (out, completion_requests(&server).await)
    };
    let (b_out, (a_out, sent_after_a)) = tokio::join!(b, a);

    assert_eq!(a_out, PredictOutcome::Superseded);
    assert_eq!(sent_after_a, 1, "the stale request reached the model");
    assert!(matches!(b_out, PredictOutcome::Ok(_)), "{b_out:?}");
}

#[tokio::test]
async fn different_kinds_and_different_sessions_never_cancel_each_other() {
    let server = slow_server(&["fine"], Duration::from_millis(300)).await;
    let privacy = cfg(&server.uri(), false);
    let h = Harness::new();
    let base = with_id(request(PredictKind::NextPrompt, None, clean_history()), 1);
    let other_kind = with_id(request(PredictKind::ReplyChips, None, clean_history()), 2);
    let mut other_session = with_id(base.clone(), 2);
    other_session.session_id = "sess-2".into();

    let (a, b, c) = tokio::join!(
        go(&h, &privacy, &base),
        async {
            tokio::time::sleep(Duration::from_millis(50)).await;
            go(&h, &privacy, &other_kind).await
        },
        async {
            tokio::time::sleep(Duration::from_millis(50)).await;
            go(&h, &privacy, &other_session).await
        },
    );
    for (name, out) in [("same", a), ("other kind", b), ("other session", c)] {
        assert!(matches!(out, PredictOutcome::Ok(_)), "{name}: {out:?}");
    }
}

#[tokio::test]
async fn a_refused_request_does_not_cancel_a_good_one_in_flight() {
    let server = slow_server(&["fine"], Duration::from_millis(600)).await;
    let privacy = cfg(&server.uri(), false);
    let h = Harness::new();
    let good = with_id(request(PredictKind::NextPrompt, None, clean_history()), 1);

    let a = go(&h, &privacy, &good);
    let refusals = async {
        tokio::time::sleep(Duration::from_millis(100)).await;
        let no_turn = vec![turn("u1", "user", "hi")];
        let cases = [
            (
                "gate",
                run(
                    &with_id(request(PredictKind::NextPrompt, None, clean_history()), 2),
                    &h.deps(&privacy, &closed_gate, &live_tier),
                )
                .await,
                Refusal::GateNoOfflineResult,
            ),
            (
                "tier",
                run(
                    &with_id(request(PredictKind::NextPrompt, None, clean_history()), 3),
                    &h.deps(&privacy, &permissive_gate, &off_tier),
                )
                .await,
                Refusal::TierOff,
            ),
            (
                "input",
                go(
                    &h,
                    &privacy,
                    &with_id(request(PredictKind::NextPrompt, None, no_turn), 4),
                )
                .await,
                Refusal::PrivacyNoTurn,
            ),
        ];
        for (name, out, want) in cases {
            assert_eq!(out, PredictOutcome::Refused(want), "{name}");
        }
    };
    let (a_out, ()) = tokio::join!(a, refusals);
    assert!(
        matches!(a_out, PredictOutcome::Ok(_)),
        "a refused request cancelled the good one: {a_out:?}"
    );
}

#[tokio::test]
async fn a_superseded_call_never_populates_the_memo_and_no_exit_leaks_an_entry() {
    let server = slow_server(&["go on"], Duration::from_millis(400)).await;
    let privacy = cfg(&server.uri(), false);
    let h = Harness::new();
    let ghost = |draft: &str, id| {
        with_id(
            request(PredictKind::LiveGhost, Some(draft), clean_history()),
            id,
        )
    };
    let (first, second) = (ghost("let me ", 1), ghost("let me think ", 2));
    let (a_out, b_out) = tokio::join!(go(&h, &privacy, &first), async {
        tokio::time::sleep(Duration::from_millis(100)).await;
        go(&h, &privacy, &second).await
    });
    assert_eq!(a_out, PredictOutcome::Superseded);
    assert!(matches!(b_out, PredictOutcome::Ok(_)), "{b_out:?}");
    assert!(h.supersede.is_empty(), "supersede exit leaked an entry");

    // The superseded request's key was never stored: asking again reaches the model.
    let before = completion_requests(&server).await;
    let again = go(&h, &privacy, &ghost("let me ", 3)).await;
    assert!(matches!(again, PredictOutcome::Ok(_)), "{again:?}");
    assert_eq!(
        completion_requests(&server).await,
        before + 1,
        "the superseded call had populated the memo"
    );
    assert!(h.supersede.is_empty(), "success exit leaked an entry");

    // Timeout exit.
    let mut deps = h.deps(&privacy, &permissive_gate, &live_tier);
    deps.deadline = |_| Duration::from_millis(50);
    let out = run(&ghost("let me again ", 4), &deps).await;
    assert_eq!(out, PredictOutcome::Refused(Refusal::Timeout));
    assert!(h.supersede.is_empty(), "timeout exit leaked an entry");

    // Refusal exit (after registration there is nothing left to refuse; a pre-registration
    // refusal never registers).
    let out = go(
        &h,
        &privacy,
        &with_id(request(PredictKind::NextPrompt, None, vec![]), 5),
    )
    .await;
    assert!(matches!(out, PredictOutcome::Refused(_)), "{out:?}");
    assert!(h.supersede.is_empty(), "refusal exit leaked an entry");
}

struct Drip {
    uri: String,
    started: Arc<std::sync::atomic::AtomicBool>,
    closed: Arc<std::sync::atomic::AtomicBool>,
}

/// A model server that serves the pinned model and then streams one piece every 20 ms until the
/// client closes the connection, recording both facts.
async fn drip_server() -> Drip {
    use std::sync::atomic::AtomicBool;
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let uri = format!("http://{}", listener.local_addr().unwrap());
    let started = Arc::new(AtomicBool::new(false));
    let closed = Arc::new(AtomicBool::new(false));
    let (s, c) = (started.clone(), closed.clone());
    tokio::spawn(async move {
        while let Ok((mut sock, _)) = listener.accept().await {
            let (s, c) = (s.clone(), c.clone());
            tokio::spawn(async move {
                let mut head = Vec::new();
                let mut buf = vec![0u8; 16 * 1024];
                while !head.windows(4).any(|w| w == b"\r\n\r\n") {
                    match sock.read(&mut buf).await {
                        Ok(0) | Err(_) => return,
                        Ok(n) => head.extend_from_slice(&buf[..n]),
                    }
                }
                if head.starts_with(b"GET /v1/models") {
                    let body = listing(&[SERVED]);
                    let _ = sock
                        .write_all(
                            format!(
                                "HTTP/1.1 200 OK\r\ncontent-type: application/json\r\n\
                                 content-length: {}\r\nconnection: close\r\n\r\n{body}",
                                body.len()
                            )
                            .as_bytes(),
                        )
                        .await;
                    return;
                }
                let (mut rd, mut wr) = sock.split();
                let _ = wr
                    .write_all(
                        b"HTTP/1.1 200 OK\r\ncontent-type: text/event-stream\r\n\
                          connection: close\r\n\r\n",
                    )
                    .await;
                s.store(true, Ordering::SeqCst);
                let mut tick = tokio::time::interval(Duration::from_millis(20));
                loop {
                    tokio::select! {
                        _ = tick.tick() => {
                            let piece = serde_json::json!({"choices": [{"delta": {"content": "x "}}]});
                            if wr.write_all(format!("data: {piece}\n\n").as_bytes()).await.is_err() {
                                break;
                            }
                        }
                        n = rd.read(&mut buf) => {
                            if matches!(n, Ok(0) | Err(_)) {
                                break;
                            }
                        }
                    }
                }
                c.store(true, Ordering::SeqCst);
            });
        }
    });
    Drip {
        uri,
        started,
        closed,
    }
}

#[tokio::test]
async fn superseding_drops_the_model_stream_so_the_connection_closes() {
    let d = drip_server().await;
    let privacy = cfg(&d.uri, false);
    let h = Harness::new();
    let older = with_id(request(PredictKind::NextPrompt, None, clean_history()), 1);

    let a = go(&h, &privacy, &older);
    let canceller = async {
        wait_until("the model stream to start", || {
            d.started.load(Ordering::SeqCst)
        })
        .await;
        tokio::time::sleep(Duration::from_millis(200)).await;
        assert!(
            !d.closed.load(Ordering::SeqCst),
            "control: the stream must still be open before the supersede"
        );
        let _newer = h
            .supersede
            .register("sess-1", PredictKind::NextPrompt, Some(2))
            .expect("newer registration");
        wait_until("the connection to close", || {
            d.closed.load(Ordering::SeqCst)
        })
        .await;
    };
    let (out, ()) = tokio::join!(a, canceller);
    assert_eq!(out, PredictOutcome::Superseded);
}

// ---- WR-03: a timed-out local live ghost counts toward demotion -------------------------------

type Seen = std::sync::Mutex<Vec<(PredictKind, Option<u32>)>>;

/// One record per test: the observer hook is `'static`, so it writes to a static.
static SEEN_OUTER: Seen = std::sync::Mutex::new(Vec::new());
static SEEN_INNER: Seen = std::sync::Mutex::new(Vec::new());

fn observe_outer(k: PredictKind, ms: Option<u32>) {
    SEEN_OUTER.lock().unwrap().push((k, ms));
}

fn observe_inner(k: PredictKind, ms: Option<u32>) {
    SEEN_INNER.lock().unwrap().push((k, ms));
}

fn ghost_request() -> PredictRequest {
    request(PredictKind::LiveGhost, Some("let me "), clean_history())
}

#[tokio::test]
async fn a_live_ghost_that_runs_out_of_its_budget_is_reported_over_budget() {
    let server = slow_server(&["late"], Duration::from_millis(4000)).await;
    let seen = &SEEN_OUTER;
    let privacy = cfg(&server.uri(), false);
    let h = Harness::new();
    let mut deps = h.deps(&privacy, &permissive_gate, &live_tier);
    deps.deadline = |_| Duration::from_millis(300);
    deps.observe = &observe_outer;

    let out = run(&ghost_request(), &deps).await;
    assert!(
        matches!(out, PredictOutcome::Refused(Refusal::Timeout)),
        "{out:?}"
    );
    let first = seen.lock().unwrap().clone();
    assert_eq!(first.len(), 1, "one timeout, one observation: {first:?}");
    assert_eq!(first[0].0, PredictKind::LiveGhost);
    assert!(
        first[0].1.is_some_and(|ms| ms >= 1_000_000),
        "a timeout must read as far over any live budget: {first:?}"
    );

    // Only the live ghost is judged on speed: the same timeout for another kind says nothing.
    let out = run(
        &request(PredictKind::NextPrompt, None, clean_history()),
        &deps,
    )
    .await;
    assert!(matches!(out, PredictOutcome::Refused(Refusal::Timeout)));
    assert_eq!(
        seen.lock().unwrap().len(),
        1,
        "a next_prompt timeout counted"
    );
}

/// The first call (the engine's whole-request budget) is long, the second (the dispatch's own
/// per-attempt budget) short, so the local attempt's own deadline fires first.
fn long_then_short(_: PredictKind) -> Duration {
    static CALLS: AtomicU64 = AtomicU64::new(0);
    if CALLS.fetch_add(1, Ordering::SeqCst) == 0 {
        Duration::from_secs(20)
    } else {
        Duration::from_millis(300)
    }
}

#[tokio::test]
async fn a_live_ghost_that_hits_its_own_attempt_deadline_is_reported_over_budget_too() {
    let server = slow_server(&["late"], Duration::from_millis(4000)).await;
    let privacy = cfg(&server.uri(), false);
    let h = Harness::new();
    let mut deps = h.deps(&privacy, &permissive_gate, &live_tier);
    deps.deadline = long_then_short;
    deps.observe = &observe_inner;
    let seen = &SEEN_INNER;

    let out = run(&ghost_request(), &deps).await;
    assert!(
        matches!(out, PredictOutcome::Refused(Refusal::Timeout)),
        "{out:?}"
    );
    let seen = seen.lock().unwrap().clone();
    assert_eq!(seen.len(), 1, "{seen:?}");
    assert!(
        seen[0].1.is_some_and(|ms| ms >= 1_000_000),
        "a timeout must read as far over any live budget: {seen:?}"
    );
}

// ---- WR-04: the model that was verified is the model that is asked -----------------------------

#[tokio::test]
async fn the_completion_asks_for_the_model_the_listing_confirmed() {
    let server = sse_server(&["Sounds good."]).await;
    let privacy = cfg(&server.uri(), false);
    let h = Harness::new();
    let deps = h.deps(&privacy, &permissive_gate, &live_tier);
    let out = run(
        &request(PredictKind::NextPrompt, None, clean_history()),
        &deps,
    )
    .await;
    assert!(matches!(out, PredictOutcome::Ok(_)), "{out:?}");
    let bodies: Vec<serde_json::Value> = server
        .received_requests()
        .await
        .unwrap()
        .iter()
        .filter(|r| r.url.path() == "/v1/chat/completions")
        .map(|r| serde_json::from_slice(&r.body).unwrap())
        .collect();
    assert_eq!(bodies.len(), 1);
    assert_eq!(
        bodies[0]["model"], "qwen3.5-0.8b",
        "the body must name the served model the check verified, not the registry id"
    );
}
