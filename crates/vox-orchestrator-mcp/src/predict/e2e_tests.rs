//! End to end through the MCP handlers (664-08): each kind answers from a loopback model, every
//! refusal makes zero model requests, status and feedback behave as specified, and a sweep over
//! every table and trace file after real predictions finds none of the drafted or predicted text.
//!
//! The model is a wiremock loopback server speaking the serve SSE shape; the gate is the real
//! `gate_with` over a fixture result file whose digests come from this build's embedded inputs,
//! and the tier runtime is the real one over a temporary directory holding a fresh measurement.

use std::path::Path;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use serde_json::{Value, json};
use serial_test::serial;
use tempfile::TempDir;
use vox_populi::mens::predict_base::PREDICT_BASE_PIN;
use vox_populi::mens::predict_core::{Kind, LOGIC_VERSION};
use vox_populi::mens::predict_offline::{
    self, Baseline, Baselines, EmbeddedInputs, OfflineEntry, OfflineFile,
};
use vox_populi::mens::predict_score::SCORER_ID;
use vox_populi::mens::predict_tier_policy::{HostKey, Measurement, TierFile, embedded, write};
use vox_telemetry::predict_events::{EventOutcome, EventSource, EventTier, PredictEvent};
use wiremock::matchers::{method, path};
use wiremock::{Mock, MockServer, ResponseTemplate};

use super::PredictKind;
use super::deps::{PredictDeps, install_override};
use super::gate::gate_with;
use super::memo::Memo;
use super::model_check::ModelCheckCache;
use super::route::{EndpointSource, PredictPrivacyCfg};
use super::status::{predict_feedback_with, predict_status_with};
use super::supersede::SupersedeRegistry;
use super::telemetry::feedback_event;
use super::tier_runtime::{BenchFn, TierRuntime, unix_ms};
use super::tool::predict_complete_with;
use crate::capture_exempt::CAPTURE_EXEMPT_TOOLS;
use crate::capture_exempt_canary::sweep;
use crate::capture_exempt_canary::tests::{
    CONTROL_CANARY, TraceDirGuard, capturing_state, operation_rows_for, wait_for_operation,
};
use crate::server_state::ServerState;

const SID: &str = "e2e-sess";
const ASSISTANT_TURN: &str = "The migration finished without errors and all tables were copied.";

// ---- fixtures ------------------------------------------------------------------------------

fn host() -> HostKey {
    HostKey {
        os: "macos".into(),
        arch: "aarch64".into(),
        chip: "Apple M5 Max".into(),
        base_pin: PREDICT_BASE_PIN.into(),
        endpoint: "http://127.0.0.1:11436".into(),
    }
}

/// A runtime over a fresh directory; with `measured` it holds a fast measurement taken now.
fn runtime(dir: &Path, measured: bool, bench: Option<BenchFn>) -> TierRuntime {
    if measured {
        let (th, policy) = embedded();
        let m = Measurement {
            n: 20,
            live_p95: 100,
            turn_end_p95: 900,
            live_p50: 50,
            turn_end_p50: 450,
        };
        write(dir, &TierFile::new(&host(), &th, &policy, m, unix_ms())).unwrap();
    }
    TierRuntime::new(dir, host(), bench)
}

fn entry(inputs: &EmbeddedInputs, kind: Kind) -> OfflineEntry {
    OfflineEntry {
        report: "r.json".into(),
        report_blake3: "0".repeat(64),
        items: format!("contracts/mens/predict-suites/{}.gate.v1.json", kind.slug()),
        items_blake3: inputs.set_blake3[kind.index()].clone(),
        prompt_blake3: inputs.prompts_blake3.clone(),
        caps_blake3: inputs.caps_blake3.clone(),
        logic_version: LOGIC_VERSION,
        scorer: SCORER_ID.into(),
        n: 30,
        passed: 12,
        pass_rate: 0.4,
        baselines: Baselines {
            last_message_echo: Baseline {
                n: 30,
                passed: 3,
                pass_rate: 0.1,
            },
        },
        recorded_at: "2026-12-12T00:00:00Z".into(),
        hardware: "test".into(),
        build: "test".into(),
    }
}

/// A result file recording exactly `kinds`, bound to the digests this build embeds.
fn offline_text(kinds: &[PredictKind]) -> String {
    let inputs = &predict_offline::embedded().inputs;
    let mut f = OfflineFile::empty();
    for k in kinds {
        predict_offline::upsert_entry(&mut f, PREDICT_BASE_PIN, k.core(), entry(inputs, k.core()));
    }
    serde_json::to_string(&f).unwrap()
}

type Events = Arc<Mutex<Vec<PredictEvent>>>;

fn deps(
    server: &MockServer,
    rt: TierRuntime,
    enabled: &[PredictKind],
    events: &Events,
) -> PredictDeps {
    let text = offline_text(enabled);
    let (sink_ev, fb_ev) = (events.clone(), events.clone());
    PredictDeps {
        privacy: PredictPrivacyCfg {
            cloud_fallback: false,
            privacy_any: true,
            local_endpoint: Some(server.uri()),
            endpoint_source: EndpointSource::Configured,
        },
        runtime: rt,
        gate: Box::new(gate_with(
            Some(&text),
            predict_offline::embedded().inputs.clone(),
        )),
        sink: Box::new(move |e| sink_ev.lock().unwrap().push(e)),
        feedback: Box::new(move |k, o| fb_ev.lock().unwrap().push(feedback_event(k, o))),
        offline_text: Some(text),
        // Generous: a cold first call can take seconds on a loaded machine.
        deadline: |_| Duration::from_secs(60),
        memo: Arc::new(Memo::new()),
        supersede: Arc::new(SupersedeRegistry::new()),
        model_cache: Arc::new(ModelCheckCache::new()),
    }
}

/// A loopback model: lists `listed`, answers every completion with `reply`.
async fn model_server(listed: &str, reply: &str) -> MockServer {
    let server = MockServer::start().await;
    let sse = format!(
        "data: {}\n\ndata: [DONE]\n\n",
        json!({"choices": [{"delta": {"content": reply}}]})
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
                .set_body_string(json!({"data": [{"id": listed}]}).to_string()),
        )
        .mount(&server)
        .await;
    server
}

async fn completion_bodies(server: &MockServer) -> Vec<Value> {
    server
        .received_requests()
        .await
        .expect("request recording is on")
        .iter()
        .filter(|r| r.url.path() == "/v1/chat/completions")
        .map(|r| serde_json::from_slice(&r.body).expect("json body"))
        .collect()
}

fn seed_history(state: &ServerState, sid: &str, turns: &[(&str, &str, &str)]) {
    let entries: Vec<_> = turns
        .iter()
        .enumerate()
        .map(
            |(i, (id, role, content))| crate::chat_tools::params::ChatTranscriptEntry {
                id: (*id).into(),
                role: (*role).into(),
                content: (*content).into(),
                timestamp: i as u64 + 1,
                context_files: vec![],
                model_used: None,
                tokens: None,
                thought_signature: None,
                edited_at: None,
            },
        )
        .collect();
    let json = serde_json::to_string(&entries).expect("history json");
    let ctx = state.orchestrator.context_handle();
    let ctx = ctx.write().expect("context write lock");
    ctx.set(
        vox_orchestrator::AgentId(0),
        &format!("chat_history:{sid}"),
        &json,
        0,
    );
}

fn normal_history(state: &ServerState) {
    seed_history(
        state,
        SID,
        &[
            ("u1", "user", "Please migrate the tables."),
            ("a1", "assistant", ASSISTANT_TURN),
        ],
    );
}

fn data(out: &str) -> Value {
    let v: Value = serde_json::from_str(out).expect("tool output is json");
    assert_eq!(v["success"], true, "{out}");
    v["data"].clone()
}

async fn complete(
    state: &ServerState,
    deps: &PredictDeps,
    kind: &str,
    draft: Option<&str>,
) -> Value {
    let mut args = json!({"session_id": SID, "kind": kind});
    if let Some(d) = draft {
        args["draft"] = json!(d);
    }
    data(&predict_complete_with(state, args, deps).await)
}

// ---- the three kinds -----------------------------------------------------------------------

async fn assert_one_local_request(server: &MockServer, cap: u64) {
    let bodies = completion_bodies(server).await;
    assert_eq!(bodies.len(), 1, "exactly one model request per call");
    let b = &bodies[0];
    assert_eq!(b["model"], "qwen3.5-0.8b", "{b}");
    assert_eq!(b["temperature"], json!(0.0), "{b}");
    assert_eq!(b["max_tokens"], json!(cap), "{b}");
    let wire = b.to_string() + &server.uri();
    for host in ["anthropic", "openai", "googleapis", "openrouter"] {
        assert!(!wire.contains(host), "no vendor host on the path: {host}");
    }
}

#[tokio::test]
async fn next_prompt_returns_a_local_prediction_through_the_handler() {
    let server = model_server("qwen3.5-0.8b", "Please also verify the row counts.").await;
    let (state, dir, events) = (
        ServerState::new_test().await,
        TempDir::new().unwrap(),
        Events::default(),
    );
    normal_history(&state);
    let d = deps(
        &server,
        runtime(dir.path(), true, None),
        &PredictKind::ALL,
        &events,
    );
    let v = complete(&state, &d, "next_prompt", None).await;
    assert_eq!(v["status"], "ok", "{v}");
    assert_eq!(
        (v["source"].as_str(), v["tier"].as_str()),
        (Some("local"), Some("local-live"))
    );
    assert!(!v["text"].as_str().unwrap_or_default().is_empty(), "{v}");
    assert!(v.get("chips").is_none(), "{v}");
    assert_one_local_request(&server, 48).await;
    let ev = events.lock().unwrap();
    assert_eq!(ev.len(), 1);
    assert_eq!(
        (ev[0].outcome, ev[0].source, ev[0].tier),
        (
            EventOutcome::Shown,
            EventSource::Local,
            EventTier::LocalLive
        )
    );
}

#[tokio::test]
async fn live_ghost_with_a_draft_returns_text() {
    let server = model_server("qwen3.5-0.8b", "check the logs first").await;
    let (state, dir, events) = (
        ServerState::new_test().await,
        TempDir::new().unwrap(),
        Events::default(),
    );
    normal_history(&state);
    let d = deps(
        &server,
        runtime(dir.path(), true, None),
        &PredictKind::ALL,
        &events,
    );
    let v = complete(&state, &d, "live_ghost", Some("let me ")).await;
    assert_eq!(v["status"], "ok", "{v}");
    assert_eq!(v["text"], "check the logs first");
    assert!(v.get("chips").is_none(), "{v}");
    assert_one_local_request(&server, 24).await;
}

#[tokio::test]
async fn reply_chips_returns_one_to_three_chips_and_no_text() {
    let server = model_server("qwen3.5-0.8b", "Sounds good\nLet's wait\nNot now").await;
    let (state, dir, events) = (
        ServerState::new_test().await,
        TempDir::new().unwrap(),
        Events::default(),
    );
    normal_history(&state);
    let d = deps(
        &server,
        runtime(dir.path(), true, None),
        &PredictKind::ALL,
        &events,
    );
    let v = complete(&state, &d, "reply_chips", None).await;
    assert_eq!(v["status"], "ok", "{v}");
    let chips = v["chips"].as_array().expect("chips");
    assert!((1..=3).contains(&chips.len()), "{v}");
    assert!(v.get("text").is_none(), "{v}");
    assert_one_local_request(&server, 48).await;
}

// ---- refusals make zero model requests -----------------------------------------------------

async fn refused(
    server: &MockServer,
    state: &ServerState,
    d: &PredictDeps,
    kind: &str,
    draft: Option<&str>,
) -> String {
    let v = complete(state, d, kind, draft).await;
    assert_eq!(v["status"], "refused", "{v}");
    assert!(
        completion_bodies(server).await.is_empty(),
        "a refusal must not reach the model"
    );
    v["reason"].as_str().unwrap().to_string()
}

#[tokio::test]
async fn a_kind_the_gate_does_not_enable_is_refused_with_a_gate_reason_and_no_request() {
    let server = model_server("qwen3.5-0.8b", "x").await;
    let (state, dir, events) = (
        ServerState::new_test().await,
        TempDir::new().unwrap(),
        Events::default(),
    );
    normal_history(&state);
    let d = deps(
        &server,
        runtime(dir.path(), true, None),
        &[PredictKind::NextPrompt],
        &events,
    );
    for k in ["live_ghost", "reply_chips"] {
        let why = refused(
            &server,
            &state,
            &d,
            k,
            (k == "live_ghost").then_some("let me "),
        )
        .await;
        assert!(why.starts_with("gate_"), "{why}");
    }
}

#[tokio::test]
async fn an_unmeasured_host_is_refused_as_tier_unmeasured_and_no_request() {
    let server = model_server("qwen3.5-0.8b", "x").await;
    let (state, dir, events) = (
        ServerState::new_test().await,
        TempDir::new().unwrap(),
        Events::default(),
    );
    normal_history(&state);
    let d = deps(
        &server,
        runtime(dir.path(), false, None),
        &PredictKind::ALL,
        &events,
    );
    assert_eq!(
        refused(&server, &state, &d, "next_prompt", None).await,
        "tier_unmeasured"
    );
}

#[tokio::test]
async fn a_session_without_an_assistant_turn_is_refused_as_privacy_no_turn() {
    let server = model_server("qwen3.5-0.8b", "x").await;
    let (state, dir, events) = (
        ServerState::new_test().await,
        TempDir::new().unwrap(),
        Events::default(),
    );
    seed_history(&state, SID, &[("u1", "user", "Hello there.")]);
    let d = deps(
        &server,
        runtime(dir.path(), true, None),
        &PredictKind::ALL,
        &events,
    );
    assert_eq!(
        refused(&server, &state, &d, "next_prompt", None).await,
        "privacy_no_turn"
    );
}

#[tokio::test]
async fn live_ghost_without_a_draft_is_refused_as_draft_required() {
    let server = model_server("qwen3.5-0.8b", "x").await;
    let (state, dir, events) = (
        ServerState::new_test().await,
        TempDir::new().unwrap(),
        Events::default(),
    );
    normal_history(&state);
    let d = deps(
        &server,
        runtime(dir.path(), true, None),
        &PredictKind::ALL,
        &events,
    );
    assert_eq!(
        refused(&server, &state, &d, "live_ghost", None).await,
        "draft_required"
    );
}

#[tokio::test]
async fn a_server_listing_a_different_model_is_refused_as_model_mismatch() {
    let server = model_server("some-other-model", "x").await;
    let (state, dir, events) = (
        ServerState::new_test().await,
        TempDir::new().unwrap(),
        Events::default(),
    );
    normal_history(&state);
    let d = deps(
        &server,
        runtime(dir.path(), true, None),
        &PredictKind::ALL,
        &events,
    );
    assert_eq!(
        refused(&server, &state, &d, "next_prompt", None).await,
        "model_mismatch"
    );
}

// ---- capture over a real prediction --------------------------------------------------------

const DRAFT_CANARY: &str = "quokkadraft";
const TURN_CANARY: &str = "quokkaturn";
const REPLY_CANARY: &str = "quokkareply";

/// A real `ok` prediction (canary draft, canary assistant turn, canary completion) through
/// `handle_tool_call` with operation and trace capture on: no table or trace file gains any of
/// the three canaries, no `agent_operations` row exists for the tool, and the control is seen.
#[tokio::test]
#[serial]
async fn a_real_prediction_through_the_dispatch_leaves_no_canary_anywhere() {
    let _trace = TraceDirGuard::set();
    let server = model_server("qwen3.5-0.8b", &format!("check the {REPLY_CANARY} first")).await;
    let dir = TempDir::new().unwrap();
    let events = Events::default();
    let state = capturing_state().await;
    seed_history(
        &state,
        "cap-sess",
        &[
            ("u1", "user", "Please migrate the tables."),
            (
                "a1",
                "assistant",
                &format!("The plan is ready, {TURN_CANARY}."),
            ),
        ],
    );
    let baseline = sweep(&state, &[TURN_CANARY]).await;
    let _installed = install_override(deps(
        &server,
        runtime(dir.path(), true, None),
        &PredictKind::ALL,
        &events,
    ));
    let out = crate::dispatch::handle_tool_call(
        &state,
        "vox_predict_complete",
        json!({"session_id": "cap-sess", "kind": "live_ghost",
               "draft": format!("let me {DRAFT_CANARY} ")}),
    )
    .await
    .expect("the registered tool answers");
    let v = data(&out);
    assert_eq!(v["status"], "ok", "the prediction must be real: {out}");
    assert!(v["text"].as_str().unwrap().contains(REPLY_CANARY), "{out}");

    let control_args = json!({"session_id": "canary-sess", "note": CONTROL_CANARY});
    let _ = crate::dispatch::handle_tool_call(&state, "vox_chat_stream_cancel", control_args).await;
    wait_for_operation(&state, "vox_chat_stream_cancel").await;
    let control = sweep(&state, &[CONTROL_CANARY]).await;
    assert!(
        control.iter().any(|h| h == "table:agent_operations"),
        "the sweep is blind: {control:?}"
    );
    for canary in [DRAFT_CANARY, REPLY_CANARY] {
        let leaks = sweep(&state, &[canary]).await;
        assert!(leaks.is_empty(), "{canary} leaked into {leaks:?}");
    }
    assert_eq!(sweep(&state, &[TURN_CANARY]).await, baseline);
    assert_eq!(operation_rows_for(&state, "vox_predict_complete").await, 0);
}

/// The dispatch route is proven without side effects: bad arguments are a structured error, and
/// neither the model nor the tier directory is touched.
#[tokio::test]
#[serial]
async fn bad_arguments_through_the_dispatch_are_a_structured_error_without_side_effects() {
    let server = model_server("qwen3.5-0.8b", "x").await;
    let (dir, events) = (TempDir::new().unwrap(), Events::default());
    let state = ServerState::new_test().await;
    let _installed = install_override(deps(
        &server,
        runtime(dir.path(), false, None),
        &PredictKind::ALL,
        &events,
    ));
    let out = crate::dispatch_domains::chat_session::dispatch(
        &state,
        "vox_predict_complete",
        json!({"session_id": SID, "kind": "poem"}),
    )
    .await
    .expect("handler answers");
    let v: Value = serde_json::from_str(&out).unwrap();
    assert_eq!(v["success"], false, "{out}");
    assert!(v["error"].as_str().unwrap().contains("kind"), "{out}");
    assert!(server.received_requests().await.unwrap().is_empty());
    assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 0);
    assert!(events.lock().unwrap().is_empty());
}

/// The registered tool over a closed gate refuses without a request, and an unknown property
/// (the cloud switch) is rejected by name. Hermetic: the production hooks would read the tracked
/// result file and the user's data directory.
#[tokio::test]
#[serial]
async fn the_registered_tool_refuses_over_a_closed_gate_and_rejects_the_cloud_switch() {
    let server = model_server("qwen3.5-0.8b", "x").await;
    let (dir, events) = (TempDir::new().unwrap(), Events::default());
    let state = ServerState::new_test().await;
    normal_history(&state);
    let _installed = install_override(deps(&server, runtime(dir.path(), true, None), &[], &events));
    let out = crate::dispatch::handle_tool_call(
        &state,
        "vox_predict_complete",
        json!({"session_id": SID, "kind": "next_prompt"}),
    )
    .await
    .expect("tool returns an envelope");
    let v = data(&out);
    assert_eq!(
        (v["status"].as_str(), v["reason"].as_str()),
        (Some("refused"), Some("gate_no_offline_result"))
    );
    assert!(completion_bodies(&server).await.is_empty());
    let bad = crate::dispatch::handle_tool_call(
        &state,
        "vox_predict_complete",
        json!({"session_id": SID, "kind": "next_prompt", "cloud_fallback": true}),
    )
    .await
    .expect("envelope");
    let v: Value = serde_json::from_str(&bad).unwrap();
    assert_eq!(v["success"], false);
    assert!(
        v["error"]
            .as_str()
            .unwrap_or_default()
            .contains("cloud_fallback")
    );
}

// ---- status --------------------------------------------------------------------------------

fn no_text_keys(v: &Value) {
    match v {
        Value::Object(m) => {
            for (k, child) in m {
                assert!(
                    !["text", "draft", "prompt", "content", "chips"].contains(&k.as_str()),
                    "status carries a `{k}` key"
                );
                no_text_keys(child);
            }
        }
        Value::Array(a) => a.iter().for_each(no_text_keys),
        _ => {}
    }
}

#[tokio::test]
async fn status_reports_tier_measurement_budgets_verdict_source_and_each_kind() {
    let server = model_server("qwen3.5-0.8b", "x").await;
    let (dir, events) = (TempDir::new().unwrap(), Events::default());
    let d = deps(
        &server,
        runtime(dir.path(), true, None),
        &[PredictKind::NextPrompt, PredictKind::ReplyChips],
        &events,
    );
    let v = data(&predict_status_with(&json!({}), &d));
    assert_eq!(v["tier"], "local-live", "{v}");
    assert_eq!(v["tier_reason"], "measured");
    assert_eq!(v["measurement"]["live_p95_ms"], 100);
    assert_eq!(v["measurement"]["turn_end_p95_ms"], 900);
    assert_eq!(v["measurement"]["n"], 20);
    assert!(v["measurement"]["measured_at_unix_ms"].as_u64().unwrap() > 0);
    let (th, _) = embedded();
    assert_eq!(v["budgets"]["live_p95_ttft_ms"], json!(th.live_p95_ttft_ms));
    assert_eq!(
        v["budgets"]["turn_end_p95_ttft_ms"],
        json!(th.turn_end_p95_ttft_ms)
    );
    assert_eq!(v["benchmark"], "idle");
    assert_eq!(v["cloud_fallback"], false);
    assert_eq!(v["sharing_verdict"], "dedicated");
    assert_eq!(v["endpoint_source"], "configured");
    assert_eq!(
        v["model"],
        json!({"served_model": "qwen3.5-0.8b", "verified_by": "served_model_id", "revision_verified": false}),
        "the result is bound to the served model id, and the status says the revision is not checked"
    );
    assert!(
        !v.to_string().contains("127.0.0.1"),
        "the endpoint is a source slug, never a URL: {v}"
    );
    let kinds = v["kinds"].as_array().unwrap();
    let slugs: Vec<_> = kinds.iter().map(|k| k["kind"].as_str().unwrap()).collect();
    assert_eq!(slugs, ["next_prompt", "live_ghost", "reply_chips"]);
    let on: Vec<_> = kinds
        .iter()
        .map(|k| k["enabled"].as_bool().unwrap())
        .collect();
    assert_eq!(on, [true, false, true], "{v}");
    let gate: Vec<_> = kinds
        .iter()
        .map(|k| k["gate_open"].as_bool().unwrap())
        .collect();
    assert_eq!(
        gate,
        [true, false, true],
        "a closed gate is reported as closed: {v}"
    );
    assert_eq!(kinds[1]["refusal"], "gate_no_offline_result");
    assert!(kinds[1]["offline"].is_null());
    assert!(kinds[0]["refusal"].is_null());
    assert_eq!(
        kinds[0]["offline"],
        json!({"n": 30, "passed": 12, "pass_rate": 0.4, "echo_pass_rate": 0.1, "beats_echo": true})
    );
    no_text_keys(&v);
}

#[tokio::test]
async fn status_of_an_unmeasured_host_says_why_and_a_kind_without_a_result_cannot_be_enabled() {
    let server = model_server("qwen3.5-0.8b", "x").await;
    let (dir, events) = (TempDir::new().unwrap(), Events::default());
    let d = deps(&server, runtime(dir.path(), false, None), &[], &events);
    let v = data(&predict_status_with(&json!({}), &d));
    assert_eq!(v["tier"], "off");
    assert_eq!(v["tier_reason"], "unmeasured_missing");
    assert!(v["measurement"].is_null());
    for k in v["kinds"].as_array().unwrap() {
        assert_eq!(k["enabled"], false);
        assert_eq!(k["refusal"], "gate_no_offline_result");
    }
    let bad = predict_status_with(&json!({"run_benchmark": "yes"}), &d);
    assert!(
        bad.contains("\"success\":false") || bad.contains("\"success\": false"),
        "{bad}"
    );
    let bad = predict_status_with(&json!({"text": "x"}), &d);
    assert!(bad.contains("unknown field"), "{bad}");
}

#[tokio::test]
async fn run_benchmark_starts_one_benchmark_once_and_an_absent_flag_never_does() {
    use std::sync::atomic::{AtomicUsize, Ordering};
    let starts = Arc::new(AtomicUsize::new(0));
    let gate = Arc::new(tokio::sync::Notify::new());
    let bench: BenchFn = {
        let (starts, gate) = (starts.clone(), gate.clone());
        Arc::new(move || {
            starts.fetch_add(1, Ordering::SeqCst);
            let gate = gate.clone();
            Box::pin(async move {
                gate.notified().await;
                Err("test_over")
            })
        })
    };
    let server = model_server("qwen3.5-0.8b", "x").await;
    let (dir, events) = (TempDir::new().unwrap(), Events::default());
    let d = deps(
        &server,
        runtime(dir.path(), false, Some(bench)),
        &[],
        &events,
    );
    for args in [json!({}), json!({"run_benchmark": false})] {
        assert_eq!(data(&predict_status_with(&args, &d))["benchmark"], "idle");
    }
    assert_eq!(starts.load(Ordering::SeqCst), 0, "no flag, no benchmark");
    let first = data(&predict_status_with(&json!({"run_benchmark": true}), &d));
    assert_eq!(first["benchmark"], "running");
    let second = data(&predict_status_with(&json!({"run_benchmark": true}), &d));
    assert_eq!(second["benchmark"], "running");
    assert_eq!(
        starts.load(Ordering::SeqCst),
        1,
        "a second call reports running, it starts nothing"
    );
    gate.notify_waiters();
}

// ---- feedback ------------------------------------------------------------------------------

#[tokio::test]
async fn feedback_records_exactly_one_count_only_event_for_accepted_and_dismissed() {
    let server = model_server("qwen3.5-0.8b", "x").await;
    let (dir, events) = (TempDir::new().unwrap(), Events::default());
    let d = deps(&server, runtime(dir.path(), true, None), &[], &events);
    for (outcome, want) in [
        ("accepted", EventOutcome::Accepted),
        ("dismissed", EventOutcome::Dismissed),
    ] {
        events.lock().unwrap().clear();
        let out = predict_feedback_with(&json!({"kind": "next_prompt", "outcome": outcome}), &d);
        assert_eq!(data(&out)["recorded"], true);
        let ev = events.lock().unwrap();
        assert_eq!(ev.len(), 1, "{outcome}");
        assert_eq!(
            (ev[0].outcome, ev[0].source, ev[0].tier, ev[0].latency_ms),
            (want, EventSource::None, EventTier::None, 0)
        );
    }
}

#[tokio::test]
async fn feedback_rejects_shown_unknown_kinds_and_extra_properties_before_emitting() {
    let server = model_server("qwen3.5-0.8b", "x").await;
    let (dir, events) = (TempDir::new().unwrap(), Events::default());
    let d = deps(&server, runtime(dir.path(), true, None), &[], &events);
    for args in [
        json!({"kind": "next_prompt", "outcome": "shown"}),
        json!({"kind": "poem", "outcome": "accepted"}),
        json!({"kind": "next_prompt", "outcome": "accepted", "text": "x"}),
        json!({"kind": "next_prompt"}),
    ] {
        let out = predict_feedback_with(&args, &d);
        let v: Value = serde_json::from_str(&out).unwrap();
        assert_eq!(v["success"], false, "{args}: {out}");
    }
    assert!(
        events.lock().unwrap().is_empty(),
        "nothing is emitted for a rejected call"
    );
}

// ---- capture, status and feedback ----------------------------------------------------------

#[tokio::test]
#[serial]
async fn status_and_feedback_leave_no_operation_row_and_no_canary_anywhere() {
    let _trace = TraceDirGuard::set();
    let server = model_server("qwen3.5-0.8b", "x").await;
    let (dir, events) = (TempDir::new().unwrap(), Events::default());
    let state = capturing_state().await;
    let _installed = install_override(deps(&server, runtime(dir.path(), true, None), &[], &events));
    for (tool, args) in [
        ("vox_predict_status", json!({"run_benchmark": false})),
        (
            "vox_predict_feedback",
            json!({"kind": "live_ghost", "outcome": "accepted"}),
        ),
        (
            "vox_predict_feedback",
            json!({"kind": "live_ghost", "outcome": "accepted", "note": DRAFT_CANARY}),
        ),
    ] {
        let _ = crate::dispatch::handle_tool_call(&state, tool, args).await;
    }
    let control_args = json!({"session_id": "canary-sess", "note": CONTROL_CANARY});
    let _ = crate::dispatch::handle_tool_call(&state, "vox_chat_stream_cancel", control_args).await;
    wait_for_operation(&state, "vox_chat_stream_cancel").await;
    let control = sweep(&state, &[CONTROL_CANARY]).await;
    assert!(
        control.iter().any(|h| h == "table:agent_operations"),
        "the sweep is blind: {control:?}"
    );
    let leaks = sweep(&state, &[DRAFT_CANARY]).await;
    assert!(leaks.is_empty(), "feedback argument leaked into {leaks:?}");
    for tool in ["vox_predict_status", "vox_predict_feedback"] {
        assert!(CAPTURE_EXEMPT_TOOLS.contains(&tool));
        assert_eq!(operation_rows_for(&state, tool).await, 0, "{tool}");
    }
    assert_eq!(
        events.lock().unwrap().len(),
        1,
        "only the valid feedback call emitted"
    );
}

// ---- registration --------------------------------------------------------------------------

#[test]
fn both_new_tools_are_routed_and_have_closed_schemas_without_a_cloud_property() {
    for tool in [
        "vox_predict_status",
        "vox_predict_feedback",
        "vox_predict_complete",
    ] {
        assert!(
            crate::dispatch_domains::chat_session::handles(tool),
            "{tool}"
        );
        let s = crate::input_schemas::tool_input_schema(tool);
        assert_eq!(s["additionalProperties"], json!(false), "{tool}");
        for name in s["properties"]
            .as_object()
            .into_iter()
            .flat_map(|p| p.keys())
        {
            assert!(!name.contains("cloud"), "{tool}.{name}");
        }
    }
    let status = crate::input_schemas::tool_input_schema("vox_predict_status");
    assert_eq!(status["properties"]["run_benchmark"]["type"], "boolean");
    let fb = crate::input_schemas::tool_input_schema("vox_predict_feedback");
    assert_eq!(fb["required"], json!(["kind", "outcome"]));
    assert_eq!(
        fb["properties"]["outcome"]["enum"],
        json!(["accepted", "dismissed"])
    );
}

/// A feedback or status call must never park for approval: they run on every shown suggestion.
#[test]
fn neither_new_tool_parks_for_approval() {
    for (tool, args) in [
        ("vox_predict_status", json!({})),
        (
            "vox_predict_feedback",
            json!({"kind": "next_prompt", "outcome": "accepted"}),
        ),
    ] {
        let repo_root = std::env::temp_dir().join("test-repo");
        let plan = crate::floor_gate::plan_gate(
            tool,
            &args,
            &repo_root,
            crate::permission_modes::PermissionMode::Ask,
        );
        assert!(!plan.gated, "{tool} must not park for approval");
    }
}

// ---- status: enabled accounts for the tier and carries the quality qualifier (IN-03) -----------

/// A runtime over `dir` holding a measurement taken now.
fn measured_runtime(dir: &Path, live_p95: u32, turn_end_p95: u32) -> TierRuntime {
    let (th, policy) = embedded();
    let m = Measurement {
        n: 20,
        live_p95,
        turn_end_p95,
        live_p50: live_p95 / 2,
        turn_end_p50: turn_end_p95 / 2,
    };
    write(dir, &TierFile::new(&host(), &th, &policy, m, unix_ms())).unwrap();
    TierRuntime::new(dir, host(), None)
}

#[tokio::test]
async fn status_does_not_call_a_kind_enabled_that_the_tier_refuses() {
    let server = model_server("qwen3.5-0.8b", "x").await;
    let (dir, events) = (TempDir::new().unwrap(), Events::default());
    // Slow enough for `local-turn-end`: the ghost is refused by the tier though its gate is open.
    let d = deps(
        &server,
        measured_runtime(dir.path(), 900, 1000),
        &PredictKind::ALL,
        &events,
    );
    let v = data(&predict_status_with(&json!({}), &d));
    assert_eq!(v["tier"], "local-turn-end", "{v}");
    let kinds = v["kinds"].as_array().unwrap();
    let on: Vec<_> = kinds
        .iter()
        .map(|k| k["enabled"].as_bool().unwrap())
        .collect();
    assert_eq!(on, [true, false, true], "{v}");
    let gate_open: Vec<_> = kinds
        .iter()
        .map(|k| k["gate_open"].as_bool().unwrap())
        .collect();
    assert_eq!(
        gate_open,
        [true, true, true],
        "the gate is reported on its own: {v}"
    );
    assert_eq!(kinds[1]["refusal"], "tier_off");
    assert!(kinds[0]["refusal"].is_null());
}

#[tokio::test]
async fn status_of_an_unmeasured_host_with_open_gates_names_the_tier_and_starts_no_benchmark() {
    use std::sync::atomic::{AtomicUsize, Ordering};
    let starts = Arc::new(AtomicUsize::new(0));
    let counter = starts.clone();
    let bench: BenchFn = Arc::new(move || {
        counter.fetch_add(1, Ordering::SeqCst);
        Box::pin(async { Err("test_over") })
    });
    let server = model_server("qwen3.5-0.8b", "x").await;
    let (dir, events) = (TempDir::new().unwrap(), Events::default());
    let d = deps(
        &server,
        runtime(dir.path(), false, Some(bench)),
        &PredictKind::ALL,
        &events,
    );
    let v = data(&predict_status_with(&json!({}), &d));
    for k in v["kinds"].as_array().unwrap() {
        assert_eq!(k["enabled"], false, "{v}");
        assert_eq!(k["gate_open"], true, "{v}");
        assert_eq!(k["refusal"], "tier_unmeasured", "{v}");
    }
    assert_eq!(v["benchmark"], "idle");
    assert_eq!(
        starts.load(Ordering::SeqCst),
        0,
        "reading status started a benchmark"
    );
}

#[tokio::test]
async fn every_kind_carries_the_record_only_floor_and_whether_it_beats_the_echo() {
    let server = model_server("qwen3.5-0.8b", "x").await;
    let (dir, events) = (TempDir::new().unwrap(), Events::default());
    let d = deps(
        &server,
        runtime(dir.path(), true, None),
        &[PredictKind::NextPrompt],
        &events,
    );
    let v = data(&predict_status_with(&json!({}), &d));
    for k in v["kinds"].as_array().unwrap() {
        assert_eq!(k["quality_floor"], "record_only", "{v}");
    }
    let o = &v["kinds"][0]["offline"];
    assert_eq!(o["n"], 30);
    assert_eq!(o["pass_rate"], 0.4);
    assert_eq!(
        o["beats_echo"], true,
        "0.4 against an echo baseline of 0.1: {v}"
    );
    assert!(v["kinds"][1]["offline"].is_null());
}
