//! Egress canary suite for the prediction engine (664-03).
//!
//! These tests are the proof of PRED-03: they count what actually reaches a socket. Every
//! negative ("nothing was sent") has a positive control in this file, because a test that
//! cannot see traffic would pass for the wrong reason. Written before `predict/` existed.
#![allow(unsafe_code)] // test-only std::env mutation, serialised and restored by `EnvGuard`

use std::time::Duration;

use serde_json::Value;
use vox_orchestrator::models::{ModelRegistry, PredictLocalCandidate};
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
