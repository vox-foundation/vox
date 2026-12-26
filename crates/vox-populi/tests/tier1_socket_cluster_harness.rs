#![cfg(feature = "transport")]
#![allow(missing_docs)]

use std::net::{Ipv4Addr, SocketAddr};
use std::sync::Arc;
use std::sync::atomic::{AtomicU8, AtomicUsize, Ordering};
use std::time::{Duration, Instant};

use axum::extract::State;
use axum::http::{HeaderMap, HeaderValue, StatusCode};
use axum::routing::post;
use axum::{Json, Router};
use serde_json::{Value, json};
use vox_populi::http_client::PopuliHttpClient;
use vox_populi::node_record_for_current_process;
use vox_populi::transport::{PopuliHttpAuth, PopuliTransportState, populi_http_app_with_auth};

const FAULT_OK: u8 = 0;
const FAULT_RATE_LIMIT_429: u8 = 1;
const FAULT_UNAVAILABLE_503: u8 = 2;
const FAULT_QUOTA_402: u8 = 3;

#[derive(Clone)]
struct FakeOpenRouterState {
    mode: Arc<AtomicU8>,
    requests: Arc<AtomicUsize>,
}

async fn openrouter_completions(
    State(st): State<FakeOpenRouterState>,
    Json(body): Json<Value>,
) -> (StatusCode, HeaderMap, Json<Value>) {
    let call_num = st.requests.fetch_add(1, Ordering::SeqCst) + 1;
    let mut headers = HeaderMap::new();
    match st.mode.load(Ordering::SeqCst) {
        FAULT_RATE_LIMIT_429 => {
            headers.insert("retry-after", HeaderValue::from_static("1"));
            (
                StatusCode::TOO_MANY_REQUESTS,
                headers,
                Json(json!({ "error": { "code": 429, "message": "rate limit exceeded" } })),
            )
        }
        FAULT_UNAVAILABLE_503 => (
            StatusCode::SERVICE_UNAVAILABLE,
            headers,
            Json(json!({ "error": { "code": 503, "message": "upstream unavailable" } })),
        ),
        FAULT_QUOTA_402 => (
            StatusCode::PAYMENT_REQUIRED,
            headers,
            Json(json!({ "error": { "code": 402, "message": "insufficient credits" } })),
        ),
        _ => {
            headers.insert("x-vox-cost-usd", HeaderValue::from_static("0.00012"));
            let model = body
                .get("model")
                .and_then(Value::as_str)
                .unwrap_or("test/openrouter-model");
            (
                StatusCode::OK,
                headers,
                Json(json!({
                    "id": format!("gen-tier1-{call_num}"),
                    "model": model,
                    "choices": [{
                        "index": 0,
                        "message": { "role": "assistant", "content": "ok-from-openrouter-sim" },
                        "finish_reason": "stop"
                    }],
                    "usage": { "prompt_tokens": 11, "completion_tokens": 5, "total_tokens": 16 }
                })),
            )
        }
    }
}

async fn spawn_populi_node() -> (String, SocketAddr, tokio::task::JoinHandle<()>) {
    let state = PopuliTransportState::new();
    let listener = tokio::net::TcpListener::bind(SocketAddr::from((Ipv4Addr::LOCALHOST, 0)))
        .await
        .expect("bind populi node");
    let bound = listener.local_addr().expect("node addr");
    let app = populi_http_app_with_auth(state, PopuliHttpAuth::Open);
    let handle = tokio::spawn(async move {
        let _ = axum::serve(listener, app).await;
    });
    let base = format!("http://{bound}");
    let deadline = tokio::time::Instant::now() + Duration::from_secs(10);
    loop {
        if reqwest::get(format!("{base}/health"))
            .await
            .is_ok_and(|r| r.status().is_success())
        {
            break;
        }
        assert!(tokio::time::Instant::now() < deadline, "node ready timeout");
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    (base, bound, handle)
}

async fn spawn_openrouter_sim() -> (String, FakeOpenRouterState, tokio::task::JoinHandle<()>) {
    let state = FakeOpenRouterState {
        mode: Arc::new(AtomicU8::new(FAULT_OK)),
        requests: Arc::new(AtomicUsize::new(0)),
    };
    let app = Router::new()
        .route("/v1/chat/completions", post(openrouter_completions))
        .with_state(state.clone());
    let listener = tokio::net::TcpListener::bind(SocketAddr::from((Ipv4Addr::LOCALHOST, 0)))
        .await
        .expect("bind openrouter sim");
    let bound = listener.local_addr().expect("openrouter addr");
    let handle = tokio::spawn(async move {
        let _ = axum::serve(listener, app).await;
    });
    (format!("http://{bound}"), state, handle)
}

#[tokio::test]
async fn tier1_three_node_socket_cluster_and_openrouter_fault_modes() {
    let t0 = Instant::now();

    // 3 real TCP-bound mesh nodes: 1 control plane + 2 distinct worker nodes (CPU & GPU profiles).
    let (ctrl_base, _ctrl_addr, ctrl_task) = spawn_populi_node().await;
    let (_cpu_base, cpu_addr, cpu_task) = spawn_populi_node().await;
    let (_gpu_base, gpu_addr, gpu_task) = spawn_populi_node().await;
    let (or_base, or_state, or_task) = spawn_openrouter_sim().await;

    let ctrl_client = PopuliHttpClient::new(&ctrl_base);

    let mut cpu_node =
        node_record_for_current_process("worker-cpu".into(), Some(format!("http://{cpu_addr}")));
    cpu_node.cpu_usage_pct = Some(14.5);
    cpu_node.memory_free_bytes = Some(16 * 1024 * 1024 * 1024);
    cpu_node.gpu_allocatable_count = Some(0);
    cpu_node.accelerator_free_mb = None;
    cpu_node.capabilities.labels = vec!["cpu".into(), "tier1".into()];

    let mut gpu_node =
        node_record_for_current_process("worker-gpu".into(), Some(format!("http://{gpu_addr}")));
    gpu_node.cpu_usage_pct = Some(42.0);
    gpu_node.memory_free_bytes = Some(32 * 1024 * 1024 * 1024);
    gpu_node.gpu_allocatable_count = Some(1);
    gpu_node.accelerator_free_mb = Some(20_480);
    gpu_node.loaded_llm_models = Some(vec!["qwen3.5:9b".into()]);
    gpu_node.capabilities.labels = vec!["gpu".into(), "tier1".into()];

    ctrl_client.join(&cpu_node).await.expect("join cpu worker");
    ctrl_client.join(&gpu_node).await.expect("join gpu worker");

    let nodes = ctrl_client.list_nodes().await.expect("list nodes").nodes;
    assert_eq!(nodes.len(), 2);
    assert!(
        nodes
            .iter()
            .any(|n| n.id == "worker-cpu" && n.cpu_usage_pct == Some(14.5))
    );
    assert!(
        nodes
            .iter()
            .any(|n| n.id == "worker-gpu" && n.accelerator_free_mb == Some(20_480))
    );

    // Exercise all 4 OpenRouter fault/success modes over real loopback HTTP sockets.
    let http = reqwest::Client::builder()
        .no_proxy()
        .build()
        .expect("reqwest no_proxy client");
    let url = format!("{or_base}/v1/chat/completions");

    // 1. OK + usage + cost header
    or_state.mode.store(FAULT_OK, Ordering::SeqCst);
    let r_ok = http
        .post(&url)
        .json(&json!({ "model": "test/fast", "messages": [{ "role": "user", "content": "hi" }] }))
        .send()
        .await
        .expect("openrouter ok");
    assert_eq!(r_ok.status(), StatusCode::OK);
    assert_eq!(
        r_ok.headers()
            .get("x-vox-cost-usd")
            .and_then(|v| v.to_str().ok()),
        Some("0.00012")
    );
    let ok_json: Value = r_ok.json().await.expect("parse ok json");
    assert_eq!(ok_json["usage"]["total_tokens"], 16);

    // 2. 429 Rate Limit + Retry-After header
    or_state.mode.store(FAULT_RATE_LIMIT_429, Ordering::SeqCst);
    let r_429 = http
        .post(&url)
        .json(&json!({ "model": "test/fast" }))
        .send()
        .await
        .expect("429");
    assert_eq!(r_429.status(), StatusCode::TOO_MANY_REQUESTS);
    assert_eq!(
        r_429
            .headers()
            .get("retry-after")
            .and_then(|v| v.to_str().ok()),
        Some("1")
    );

    // 3. 503 Unavailable
    or_state.mode.store(FAULT_UNAVAILABLE_503, Ordering::SeqCst);
    let r_503 = http
        .post(&url)
        .json(&json!({ "model": "test/fast" }))
        .send()
        .await
        .expect("503");
    assert_eq!(r_503.status(), StatusCode::SERVICE_UNAVAILABLE);

    // 4. 402 Quota Exhausted
    or_state.mode.store(FAULT_QUOTA_402, Ordering::SeqCst);
    let r_402 = http
        .post(&url)
        .json(&json!({ "model": "test/fast" }))
        .send()
        .await
        .expect("402");
    assert_eq!(r_402.status(), StatusCode::PAYMENT_REQUIRED);
    assert_eq!(or_state.requests.load(Ordering::SeqCst), 4);

    eprintln!(
        "tier1_cluster_ok nodes={} or_requests={} elapsed_ms={}",
        nodes.len(),
        or_state.requests.load(Ordering::SeqCst),
        t0.elapsed().as_millis()
    );

    ctrl_task.abort();
    cpu_task.abort();
    gpu_task.abort();
    or_task.abort();
}
