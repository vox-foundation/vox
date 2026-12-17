//! The tier the engine serves comes from a per-host measurement file (664-06, PRED-02): a fast
//! file reaches the model, an over-budget file and a missing file never do. Every runtime is built
//! over a temporary directory; nothing here touches the user data directory.
// The `#[serial]` tests below mutate the process environment (`std::env::set_var` is `unsafe`).
#![allow(unsafe_code)]

use std::time::Duration;

use serial_test::serial;
use vox_orchestrator::models::ModelRegistry;
use vox_orchestrator_mcp::predict::PredictKind;
use vox_orchestrator_mcp::predict::candidate::local_registry;
use vox_orchestrator_mcp::predict::engine::{
    EngineDeps, GateRefusal, OwnedTurn, PredictOutcome, PredictRequest, Refusal, no_observe,
    no_sink, run,
};
use vox_orchestrator_mcp::predict::memo::Memo;
use vox_orchestrator_mcp::predict::model_check::ModelCheckCache;
use vox_orchestrator_mcp::predict::route::{EndpointSource, PredictPrivacyCfg};
use vox_orchestrator_mcp::predict::supersede::SupersedeRegistry;
use vox_orchestrator_mcp::predict::tier_runtime::TierRuntime;
use vox_populi::mens::predict_base::PREDICT_BASE_PIN;
use vox_populi::mens::predict_tier_policy::{HostKey, Measurement, TierFile, embedded, write};
use wiremock::matchers::{method, path};
use wiremock::{Mock, MockServer, ResponseTemplate};

const NOW: u64 = 1_800_000_000_000;

/// Points `VOX_HOME` at an empty per-process directory before any test runs.
#[ctor::ctor(unsafe)]
fn hermetic_home() {
    let dir = std::env::temp_dir().join(format!("predict-tier-home-{}", std::process::id()));
    let _ = std::fs::create_dir_all(&dir);
    // SAFETY: runs before main and before any test thread exists.
    unsafe { std::env::set_var("VOX_HOME", &dir) };
}

#[dtor::dtor]
fn remove_hermetic_home() {
    let _ = std::fs::remove_dir_all(
        std::env::temp_dir().join(format!("predict-tier-home-{}", std::process::id())),
    );
}

async fn model_server() -> MockServer {
    let server = MockServer::start().await;
    let sse = format!(
        "data: {}\n\ndata: [DONE]\n\n",
        serde_json::json!({"choices": [{"delta": {"content": "Sounds good."}}]})
    );
    Mock::given(method("POST"))
        .and(path("/v1/chat/completions"))
        .respond_with(
            ResponseTemplate::new(200)
                .insert_header("content-type", "text/event-stream")
                .set_body_string(sse),
        )
        .mount(&server)
        .await;
    Mock::given(method("GET"))
        .and(path("/v1/models"))
        .respond_with(
            ResponseTemplate::new(200)
                .set_body_string(serde_json::json!({"data": [{"id": "qwen3.5-0.8b"}]}).to_string()),
        )
        .mount(&server)
        .await;
    server
}

async fn completions(server: &MockServer) -> usize {
    server
        .received_requests()
        .await
        .expect("request recording is on")
        .iter()
        .filter(|r| r.url.path() == "/v1/chat/completions")
        .count()
}

fn host(endpoint: &str) -> HostKey {
    HostKey {
        os: "test".into(),
        arch: "test".into(),
        chip: "test".into(),
        base_pin: PREDICT_BASE_PIN.into(),
        endpoint: endpoint.into(),
    }
}

fn measurement(live_p95: u32, turn_end_p95: u32) -> Measurement {
    Measurement {
        n: 20,
        live_p95,
        turn_end_p95,
        live_p50: live_p95 / 2,
        turn_end_p50: turn_end_p95 / 2,
    }
}

fn runtime(server: &MockServer, m: Option<Measurement>) -> (TierRuntime, tempfile::TempDir) {
    let dir = tempfile::tempdir().unwrap();
    let key = host(&server.uri());
    if let Some(m) = m {
        let (th, policy) = embedded();
        write(dir.path(), &TierFile::new(&key, &th, &policy, m, NOW)).unwrap();
    }
    (TierRuntime::new(dir.path(), key, None), dir)
}

fn open_gate(_: PredictKind) -> Result<(), GateRefusal> {
    Ok(())
}

async fn serve(server: &MockServer, rt: &TierRuntime, kind: PredictKind) -> PredictOutcome {
    serve_with(server, rt, kind, &Memo::new(), &no_observe).await
}

async fn serve_with(
    server: &MockServer,
    rt: &TierRuntime,
    kind: PredictKind,
    memo: &Memo,
    observe: &vox_orchestrator_mcp::predict::engine::ObserveFn,
) -> PredictOutcome {
    let privacy = PredictPrivacyCfg {
        cloud_fallback: false,
        privacy_any: true,
        local_endpoint: Some(server.uri()),
        endpoint_source: EndpointSource::Configured,
    };
    let registry: ModelRegistry = local_registry();
    let (supersede, cache) = (SupersedeRegistry::new(), ModelCheckCache::new());
    let clock = || 0_u64;
    let owned = rt.clone();
    let tier = move |k: PredictKind| owned.check(k, NOW + 1);
    let deps = EngineDeps {
        privacy: &privacy,
        registry: &registry,
        gate: &open_gate,
        tier: &tier,
        memo,
        supersede: &supersede,
        model_cache: &cache,
        clock: &clock,
        deadline: |_| Duration::from_secs(30), // wiring under test, not timing
        observe,
        sink: &no_sink,
    };
    let req = PredictRequest {
        session_id: "s".into(),
        kind,
        draft: (kind == PredictKind::LiveGhost).then(|| "let me ".to_string()),
        request_id: None,
        history: vec![OwnedTurn {
            id: "a1".into(),
            role: "assistant".into(),
            content: "The migration finished without errors.".into(),
        }],
    };
    run(&req, &deps).await
}

#[tokio::test]
async fn a_fast_measurement_lets_a_live_ghost_request_reach_the_model_at_local_live() {
    let server = model_server().await;
    let (rt, _d) = runtime(&server, Some(measurement(100, 900)));
    let out = serve(&server, &rt, PredictKind::LiveGhost).await;
    let PredictOutcome::Ok(p) = out else {
        panic!("expected a prediction, got {out:?}")
    };
    assert_eq!(p.tier, "local-live");
    assert_eq!(completions(&server).await, 1);
}

#[tokio::test]
async fn an_over_budget_measurement_sends_nothing_and_is_tier_off() {
    let server = model_server().await;
    let (rt, _d) = runtime(&server, Some(measurement(100, 9000)));
    for k in PredictKind::ALL {
        assert_eq!(
            serve(&server, &rt, k).await,
            PredictOutcome::Refused(Refusal::TierOff),
            "{k:?}"
        );
    }
    assert_eq!(completions(&server).await, 0);
}

#[tokio::test]
async fn a_slow_live_tail_refuses_the_ghost_but_serves_the_turn_end_kinds() {
    let server = model_server().await;
    let (rt, _d) = runtime(&server, Some(measurement(900, 1000)));
    assert_eq!(
        serve(&server, &rt, PredictKind::LiveGhost).await,
        PredictOutcome::Refused(Refusal::TierOff)
    );
    assert_eq!(completions(&server).await, 0);
    let out = serve(&server, &rt, PredictKind::NextPrompt).await;
    let PredictOutcome::Ok(p) = out else {
        panic!("expected a prediction, got {out:?}")
    };
    assert_eq!(p.tier, "local-turn-end");
    assert_eq!(completions(&server).await, 1);
}

#[tokio::test]
async fn no_measurement_sends_nothing_and_is_tier_unmeasured() {
    let server = model_server().await;
    let (rt, _d) = runtime(&server, None);
    for k in PredictKind::ALL {
        assert_eq!(
            serve(&server, &rt, k).await,
            PredictOutcome::Refused(Refusal::TierUnmeasured),
            "{k:?}"
        );
    }
    assert_eq!(completions(&server).await, 0);
}

// ---- the demotion input ---------------------------------------------------------------------

#[tokio::test]
async fn only_a_fresh_local_live_ghost_answer_reports_its_first_chunk() {
    let server = model_server().await;
    let (rt, _d) = runtime(&server, Some(measurement(100, 900)));
    let memo = Memo::new();
    let seen = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
    let sink = seen.clone();
    let observe = move |k: PredictKind, ms: Option<u32>| sink.lock().unwrap().push((k, ms));

    serve_with(&server, &rt, PredictKind::LiveGhost, &memo, &observe).await;
    {
        let got = seen.lock().unwrap();
        assert_eq!(got.len(), 1, "{got:?}");
        assert_eq!(got[0].0, PredictKind::LiveGhost);
        assert!(got[0].1.is_some(), "a local answer has a first chunk");
    }

    // The same request again is a memo hit: nothing new is reported, nothing is sent.
    let sent = completions(&server).await;
    serve_with(&server, &rt, PredictKind::LiveGhost, &memo, &observe).await;
    assert_eq!(
        completions(&server).await,
        sent,
        "the second request was not a memo hit"
    );
    assert_eq!(seen.lock().unwrap().len(), 1, "a memo hit was reported");

    // The other kinds never feed the live demotion.
    serve_with(&server, &rt, PredictKind::NextPrompt, &memo, &observe).await;
    serve_with(&server, &rt, PredictKind::ReplyChips, &memo, &observe).await;
    assert_eq!(seen.lock().unwrap().len(), 1);
}

// ---- WR-06: production deps follow the endpoint the environment names *now* --------------------

#[test]
#[serial]
fn production_deps_key_the_tier_on_the_endpoint_the_environment_names_now() {
    use vox_orchestrator_mcp::predict::deps::PredictDeps;
    // SAFETY: serial test; no other thread reads this variable meanwhile.
    unsafe { std::env::set_var("VOX_PREDICT_LOCAL_ENDPOINT", "http://127.0.0.1:18001") };
    let first = PredictDeps::production();
    assert_eq!(first.runtime.endpoint(), "http://127.0.0.1:18001");
    unsafe { std::env::set_var("VOX_PREDICT_LOCAL_ENDPOINT", "http://127.0.0.1:18002") };
    let second = PredictDeps::production();
    assert_eq!(
        second.runtime.endpoint(),
        "http://127.0.0.1:18002",
        "the runtime kept the endpoint of the first call"
    );
    assert_eq!(
        second.privacy.resolved_endpoint(),
        second.runtime.endpoint()
    );
    unsafe { std::env::remove_var("VOX_PREDICT_LOCAL_ENDPOINT") };
}
