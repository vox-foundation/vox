//! What the engine tells telemetry (664-06, PRED-05): exactly one closed-vocabulary event per run,
//! whatever path the run took, and nothing in it that could carry the conversation.

use std::sync::{Arc, Mutex};
use std::time::Duration;

use vox_orchestrator::models::ModelRegistry;
use vox_orchestrator_mcp::predict::PredictKind;
use vox_orchestrator_mcp::predict::candidate::local_registry;
use vox_orchestrator_mcp::predict::engine::{
    EngineDeps, GateRefusal, OwnedTurn, PredictOutcome, PredictRequest, TierRefusal, no_observe,
    run,
};
use vox_orchestrator_mcp::predict::memo::Memo;
use vox_orchestrator_mcp::predict::model_check::ModelCheckCache;
use vox_orchestrator_mcp::predict::route::{EndpointSource, PredictPrivacyCfg};
use vox_orchestrator_mcp::predict::supersede::SupersedeRegistry;
use vox_telemetry::TelemetryEvent;
use vox_telemetry::predict_events::{
    EventKind, EventOutcome, EventReason, EventSource, EventTier, PredictEvent,
};
use wiremock::matchers::{method, path};
use wiremock::{Mock, MockServer, ResponseTemplate};

const CANARY: &str = "canary-conversation-text-4d2e8a";

/// Points `VOX_HOME` at an empty per-process directory before any test runs.
#[ctor::ctor(unsafe)]
fn hermetic_home() {
    let dir = std::env::temp_dir().join(format!("predict-telemetry-home-{}", std::process::id()));
    let _ = std::fs::create_dir_all(&dir);
    // SAFETY: runs before main and before any test thread exists.
    unsafe { std::env::set_var("VOX_HOME", &dir) };
}

#[dtor::dtor]
fn remove_hermetic_home() {
    let _ = std::fs::remove_dir_all(
        std::env::temp_dir().join(format!("predict-telemetry-home-{}", std::process::id())),
    );
}

async fn model(pieces: &[&str], delay: Duration) -> MockServer {
    let server = MockServer::start().await;
    let mut body = String::new();
    for p in pieces {
        body.push_str(&format!(
            "data: {}\n\n",
            serde_json::json!({"choices": [{"delta": {"content": p}}]})
        ));
    }
    body.push_str("data: [DONE]\n\n");
    Mock::given(method("POST"))
        .and(path("/v1/chat/completions"))
        .respond_with(
            ResponseTemplate::new(200)
                .insert_header("content-type", "text/event-stream")
                .set_body_string(body)
                .set_delay(delay),
        )
        .mount(&server)
        .await;
    Mock::given(method("GET"))
        .and(path("/v1/models"))
        .respond_with(
            ResponseTemplate::new(200).set_body_string(r#"{"data":[{"id":"qwen3.5-0.8b"}]}"#),
        )
        .mount(&server)
        .await;
    server
}

/// A gate with no recorded result (what the production gate was before 664-08 recorded one).
fn closed_gate(_: PredictKind) -> Result<(), GateRefusal> {
    Err(GateRefusal::NoOfflineResult)
}

fn open_gate(_: PredictKind) -> Result<(), GateRefusal> {
    Ok(())
}

fn live_tier(_: PredictKind) -> Result<&'static str, TierRefusal> {
    Ok("local-live")
}

fn slow_tier(_: PredictKind) -> Result<&'static str, TierRefusal> {
    Ok("local-turn-end")
}

fn off_tier(_: PredictKind) -> Result<&'static str, TierRefusal> {
    Err(TierRefusal::Off)
}

struct Rig {
    registry: ModelRegistry,
    memo: Memo,
    supersede: SupersedeRegistry,
    cache: ModelCheckCache,
    events: Arc<Mutex<Vec<PredictEvent>>>,
}

impl Rig {
    fn new() -> Self {
        Self {
            registry: local_registry(),
            memo: Memo::new(),
            supersede: SupersedeRegistry::new(),
            cache: ModelCheckCache::new(),
            events: Arc::default(),
        }
    }

    /// Run one request and return the events it produced (all of them, to count them).
    async fn go(
        &self,
        server: &MockServer,
        req: &PredictRequest,
        gate: &vox_orchestrator_mcp::predict::engine::GateFn,
        tier: &vox_orchestrator_mcp::predict::engine::TierFn,
        deadline: fn(PredictKind) -> Duration,
    ) -> (PredictOutcome, Vec<PredictEvent>) {
        let before = self.events.lock().unwrap().len();
        let privacy = PredictPrivacyCfg {
            cloud_fallback: false,
            privacy_any: true,
            local_endpoint: Some(server.uri()),
            endpoint_source: EndpointSource::Configured,
        };
        let sink = {
            let events = self.events.clone();
            move |e: PredictEvent| events.lock().unwrap().push(e)
        };
        let clock = || 0_u64;
        let deps = EngineDeps {
            privacy: &privacy,
            registry: &self.registry,
            gate,
            tier,
            memo: &self.memo,
            supersede: &self.supersede,
            model_cache: &self.cache,
            clock: &clock,
            deadline,
            observe: &no_observe,
            sink: &sink,
        };
        let out = run(req, &deps).await;
        let all = self.events.lock().unwrap();
        (out, all[before..].to_vec())
    }
}

fn long() -> Duration {
    Duration::from_secs(30)
}

fn history(content: &str) -> Vec<OwnedTurn> {
    vec![OwnedTurn {
        id: "a1".into(),
        role: "assistant".into(),
        content: content.into(),
    }]
}

fn request(kind: PredictKind, draft: Option<&str>, session: &str, content: &str) -> PredictRequest {
    PredictRequest {
        session_id: session.into(),
        kind,
        draft: draft.map(str::to_string),
        request_id: None,
        history: history(content),
    }
}

const SAFE: &str = "The migration finished without errors.";

fn only(events: Vec<PredictEvent>) -> PredictEvent {
    assert_eq!(events.len(), 1, "exactly one event per run: {events:?}");
    events[0]
}

#[tokio::test]
async fn a_local_prediction_is_one_shown_event_with_source_tier_and_latency_then_a_memo_hit() {
    let server = model(&["Sounds good."], Duration::ZERO).await;
    let rig = Rig::new();
    let req = request(PredictKind::NextPrompt, None, "s1", SAFE);

    let (out, events) = rig
        .go(&server, &req, &open_gate, &live_tier, |_| long())
        .await;
    assert!(matches!(out, PredictOutcome::Ok(_)), "{out:?}");
    let e = only(events);
    assert_eq!(
        (e.kind, e.outcome, e.source, e.tier, e.reason),
        (
            EventKind::NextPrompt,
            EventOutcome::Shown,
            EventSource::Local,
            EventTier::LocalLive,
            None
        )
    );

    let (_, events) = rig
        .go(&server, &req, &open_gate, &slow_tier, |_| long())
        .await;
    let e = only(events);
    assert_eq!(
        (e.outcome, e.source),
        (EventOutcome::Shown, EventSource::Memo)
    );
}

#[tokio::test]
async fn an_empty_answer_is_one_empty_event() {
    let server = model(&[" ", "\n"], Duration::ZERO).await;
    let rig = Rig::new();
    let req = request(PredictKind::NextPrompt, None, "s1", SAFE);
    let (out, events) = rig
        .go(&server, &req, &open_gate, &live_tier, |_| long())
        .await;
    assert_eq!(out, PredictOutcome::Empty);
    assert_eq!(only(events).outcome, EventOutcome::Empty);
}

#[tokio::test]
async fn every_refusal_is_one_refused_event_with_its_own_slug() {
    let server = model(&["never"], Duration::ZERO).await;
    let rig = Rig::new();
    let next = request(PredictKind::NextPrompt, None, "s1", SAFE);
    let cases: Vec<(&str, PredictRequest, bool, bool, EventReason)> = vec![
        (
            "gate",
            next.clone(),
            false,
            true,
            EventReason::GateNoOfflineResult,
        ),
        ("tier", next.clone(), true, false, EventReason::TierOff),
        (
            "draft",
            request(PredictKind::LiveGhost, None, "s1", SAFE),
            true,
            true,
            EventReason::DraftRequired,
        ),
        (
            "no turn",
            PredictRequest {
                history: vec![],
                ..next.clone()
            },
            true,
            true,
            EventReason::PrivacyNoTurn,
        ),
    ];
    for (name, req, open, tier_ok, want) in cases {
        let gate: &vox_orchestrator_mcp::predict::engine::GateFn =
            if open { &open_gate } else { &closed_gate };
        let tier: &vox_orchestrator_mcp::predict::engine::TierFn =
            if tier_ok { &live_tier } else { &off_tier };
        let (out, events) = rig.go(&server, &req, gate, tier, |_| long()).await;
        assert!(matches!(out, PredictOutcome::Refused(_)), "{name}: {out:?}");
        let e = only(events);
        assert_eq!(
            (e.outcome, e.reason, e.source, e.tier),
            (
                EventOutcome::Refused,
                Some(want),
                EventSource::None,
                EventTier::None
            ),
            "{name}"
        );
    }
    assert!(
        server
            .received_requests()
            .await
            .unwrap()
            .iter()
            .all(|r| r.url.path() != "/v1/chat/completions")
    );
}

#[tokio::test]
async fn a_failing_model_is_an_error_event_and_a_late_one_is_a_timeout_error() {
    let rig = Rig::new();
    let req = request(PredictKind::NextPrompt, None, "s1", SAFE);

    // Listing works, completions answer with a server error: local_failed.
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/v1/chat/completions"))
        .respond_with(ResponseTemplate::new(500))
        .mount(&server)
        .await;
    Mock::given(method("GET"))
        .and(path("/v1/models"))
        .respond_with(
            ResponseTemplate::new(200).set_body_string(r#"{"data":[{"id":"qwen3.5-0.8b"}]}"#),
        )
        .mount(&server)
        .await;
    let (_, events) = rig
        .go(&server, &req, &open_gate, &live_tier, |_| long())
        .await;
    let e = only(events);
    assert_eq!(
        (e.outcome, e.reason),
        (EventOutcome::Error, Some(EventReason::LocalFailed))
    );

    // A model slower than the whole-request budget: timeout.
    let slow = model(&["late"], Duration::from_secs(3)).await;
    let (_, events) = rig
        .go(&slow, &req, &open_gate, &live_tier, |_| {
            Duration::from_millis(1500)
        })
        .await;
    let e = only(events);
    assert_eq!(
        (e.outcome, e.reason),
        (EventOutcome::Error, Some(EventReason::Timeout))
    );
}

#[tokio::test]
async fn a_superseded_request_is_one_cancelled_event_and_the_newer_one_is_shown() {
    let server = model(&["Sounds good."], Duration::from_millis(600)).await;
    let rig = Rig::new();
    let mut older = request(PredictKind::NextPrompt, None, "s1", SAFE);
    older.request_id = Some(1);
    let mut newer = older.clone();
    newer.request_id = Some(2);
    let a = rig.go(&server, &older, &open_gate, &live_tier, |_| long());
    let b = async {
        tokio::time::sleep(Duration::from_millis(100)).await;
        rig.go(&server, &newer, &open_gate, &live_tier, |_| long())
            .await
    };
    let ((a_out, _), (b_out, _)) = tokio::join!(a, b);
    assert_eq!(a_out, PredictOutcome::Superseded);
    assert!(matches!(b_out, PredictOutcome::Ok(_)), "{b_out:?}");
    let events = rig.events.lock().unwrap().clone();
    assert_eq!(events.len(), 2, "one event per run: {events:?}");
    let outcomes: Vec<EventOutcome> = events.iter().map(|e| e.outcome).collect();
    assert!(outcomes.contains(&EventOutcome::Cancelled), "{outcomes:?}");
    assert!(outcomes.contains(&EventOutcome::Shown), "{outcomes:?}");
}

#[tokio::test]
async fn no_event_carries_the_draft_the_history_the_model_output_or_the_caller_session() {
    let leaky_session = format!("session-{CANARY}");
    let content = format!("{SAFE} {CANARY}");
    let draft = format!("let me {CANARY}");
    let server = model(&[&format!("echo {CANARY}")], Duration::ZERO).await;
    let rig = Rig::new();
    let mut canary_came_back = false;
    for kind in PredictKind::ALL {
        let req = request(
            kind,
            (kind == PredictKind::LiveGhost).then_some(draft.as_str()),
            &leaky_session,
            &content,
        );
        let (out, events) = rig
            .go(&server, &req, &open_gate, &live_tier, |_| long())
            .await;
        // Control: the canary really is in play (it comes back in the prediction itself).
        if let PredictOutcome::Ok(p) = &out {
            let shown = format!("{:?} {:?}", p.text, p.chips);
            canary_came_back |= shown.contains(CANARY);
        }
        for e in events {
            let row = e.to_research_metric();
            let serialized = format!("{row:?}");
            assert!(!serialized.contains(CANARY), "{kind:?}: {serialized}");
            assert!(!serialized.contains("session-"), "{serialized}");
            assert_eq!(row.session_id, "predict");
            vox_telemetry::validate_research_metric_row(
                &row.session_id,
                &row.metric_type,
                row.metadata_json.as_deref(),
            )
            .unwrap();
        }
    }
    assert!(
        canary_came_back,
        "the control never saw the canary in a prediction"
    );
    let seen = rig.events.lock().unwrap().len();
    assert_eq!(seen, PredictKind::ALL.len(), "one event per run");
}

/// Records every research metric row the process emits.
struct Capture(Mutex<Vec<vox_telemetry::ResearchMetricEvent>>);

impl vox_telemetry::TelemetryRecorder for Capture {
    fn record(&self, event: &TelemetryEvent) {
        if let TelemetryEvent::ResearchMetric(r) = event {
            self.0.lock().unwrap().push(r.clone());
        }
    }
}

/// The only test that touches the process-wide recorder (it has its own test process).
#[tokio::test]
async fn a_benchmark_reports_once_on_success_never_on_failure_and_feedback_reports_its_outcome() {
    use vox_orchestrator_mcp::predict::telemetry::{FeedbackOutcome, emit_feedback};
    use vox_orchestrator_mcp::predict::tier_runtime::{BenchFn, TierRuntime};
    use vox_populi::mens::predict_tier_policy::{HostKey, Measurement};

    let capture = Arc::new(Capture(Mutex::default()));
    vox_telemetry::set_global_recorder(capture.clone());
    let host = HostKey {
        os: "macos".into(),
        arch: "aarch64".into(),
        chip: "Apple M5 Max".into(),
        base_pin: vox_populi::mens::predict_base::PREDICT_BASE_PIN.into(),
        endpoint: "http://127.0.0.1:11436".into(),
    };
    let run = |result: Result<Measurement, &'static str>| {
        let dir = tempfile::tempdir().unwrap();
        let f: BenchFn = Arc::new(move || Box::pin(async move { result }));
        let rt = TierRuntime::new(dir.path(), host.clone(), Some(f));
        let _ = rt.check(PredictKind::NextPrompt, 1_800_000_000_000);
        dir
    };
    let settle = || tokio::time::sleep(Duration::from_millis(300));

    let _failed = run(Err("request_failed"));
    settle().await;
    assert!(
        capture.0.lock().unwrap().is_empty(),
        "a failed benchmark reported"
    );

    let good = Measurement {
        n: 20,
        live_p95: 120,
        turn_end_p95: 900,
        live_p50: 60,
        turn_end_p50: 400,
    };
    let _ok = run(Ok(good));
    settle().await;
    emit_feedback(PredictKind::LiveGhost, FeedbackOutcome::Accepted);

    let rows = capture.0.lock().unwrap().clone();
    assert_eq!(rows.len(), 2, "{rows:?}");
    for r in &rows {
        assert_eq!(
            (r.session_id.as_str(), r.metric_type.as_str()),
            ("predict", "predict.event")
        );
        vox_telemetry::validate_research_metric_row(
            &r.session_id,
            &r.metric_type,
            r.metadata_json.as_deref(),
        )
        .unwrap();
    }
    let bench: serde_json::Value =
        serde_json::from_str(rows[0].metadata_json.as_deref().unwrap()).unwrap();
    assert_eq!(bench["outcome"], "benchmarked");
    assert_eq!(bench["tier"], "local-live");
    assert_eq!(bench["ttft_ms"], 120);
    assert_eq!(rows[0].metric_value, Some(900.0));
    let fb: serde_json::Value =
        serde_json::from_str(rows[1].metadata_json.as_deref().unwrap()).unwrap();
    assert_eq!(fb["outcome"], "accepted");
    assert_eq!(fb["kind"], "live_ghost");
}
