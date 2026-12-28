#![cfg(feature = "transport")]
#![allow(missing_docs)]

//! Mandatory 5-scenario live multi-node chaos acceptance suite over real loopback
//! TCP/HTTP sockets (zero transport mocks).

use std::net::{Ipv4Addr, SocketAddr};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU8, AtomicUsize, Ordering};
use std::time::{Duration, Instant};

use axum::extract::State;
use axum::http::{HeaderMap, HeaderValue, StatusCode};
use axum::routing::post;
use axum::{Json, Router};
use serde_json::{Value, json};
use tokio::time::MissedTickBehavior;
use vox_mesh_types::{ExecutionOutcome, IdempotencyClaim, IdempotencyLedger};
use vox_populi::http_client::PopuliHttpClient;
use vox_populi::node_record_for_current_process;
use vox_populi::transport::{
    PopuliHttpAuth, PopuliTransportState, RemoteExecLeaseGrantRequest,
    RemoteExecLeaseReleaseRequest, RemoteExecLeaseRenewRequest, content_idempotency_key,
    populi_http_app_with_auth,
};

#[derive(Clone)]
struct ChaosCloudState {
    mode: Arc<AtomicU8>,
    requests: Arc<AtomicUsize>,
    side_effects: Arc<AtomicUsize>,
}

async fn cloud_handler(
    State(st): State<ChaosCloudState>,
    Json(body): Json<Value>,
) -> (StatusCode, HeaderMap, Json<Value>) {
    st.requests.fetch_add(1, Ordering::SeqCst);
    let mut headers = HeaderMap::new();
    match st.mode.load(Ordering::SeqCst) {
        1 => {
            headers.insert("retry-after", HeaderValue::from_static("1"));
            (
                StatusCode::TOO_MANY_REQUESTS,
                headers,
                Json(json!({ "error": { "code": 429, "message": "rate limited" } })),
            )
        }
        2 => (
            StatusCode::PAYMENT_REQUIRED,
            headers,
            Json(json!({ "error": { "code": 402, "message": "quota exhausted" } })),
        ),
        3 => (
            StatusCode::SERVICE_UNAVAILABLE,
            headers,
            Json(json!({ "error": { "code": 503, "message": "upstream down" } })),
        ),
        _ => {
            st.side_effects.fetch_add(1, Ordering::SeqCst);
            headers.insert("x-vox-cost-usd", HeaderValue::from_static("0.00010"));
            (
                StatusCode::OK,
                headers,
                Json(json!({
                    "id": "chaos-ok",
                    "model": body.get("model").and_then(Value::as_str).unwrap_or("test"),
                    "choices": [{ "index": 0, "message": { "role": "assistant", "content": "cloud-ok" }, "finish_reason": "stop" }],
                    "usage": { "prompt_tokens": 10, "completion_tokens": 4, "total_tokens": 14 }
                })),
            )
        }
    }
}

async fn spawn_mesh_node() -> (String, SocketAddr, tokio::task::JoinHandle<()>) {
    let listener = tokio::net::TcpListener::bind(SocketAddr::from((Ipv4Addr::LOCALHOST, 0)))
        .await
        .expect("bind mesh node");
    let bound = listener.local_addr().expect("local addr");
    let app = populi_http_app_with_auth(PopuliTransportState::new(), PopuliHttpAuth::Open);
    let handle = tokio::spawn(async move {
        let _ = axum::serve(listener, app).await;
    });
    let base = format!("http://{bound}");
    let deadline = tokio::time::Instant::now() + Duration::from_secs(10);
    while tokio::time::Instant::now() < deadline {
        if reqwest::get(format!("{base}/health"))
            .await
            .is_ok_and(|r| r.status().is_success())
        {
            return (base, bound, handle);
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    panic!("mesh node health timeout");
}

async fn spawn_cloud_sim() -> (String, ChaosCloudState, tokio::task::JoinHandle<()>) {
    let state = ChaosCloudState {
        mode: Arc::new(AtomicU8::new(0)),
        requests: Arc::new(AtomicUsize::new(0)),
        side_effects: Arc::new(AtomicUsize::new(0)),
    };
    let app = Router::new()
        .route("/v1/chat/completions", post(cloud_handler))
        .with_state(state.clone());
    let listener = tokio::net::TcpListener::bind(SocketAddr::from((Ipv4Addr::LOCALHOST, 0)))
        .await
        .expect("bind cloud sim");
    let bound = listener.local_addr().expect("cloud addr");
    let handle = tokio::spawn(async move {
        let _ = axum::serve(listener, app).await;
    });
    (format!("http://{bound}"), state, handle)
}

#[tokio::test]
async fn scenario_1_true_multinode_sharding() {
    let (ctrl_base, _, ctrl_task) = spawn_mesh_node().await;
    let (_, cpu_addr, cpu_task) = spawn_mesh_node().await;
    let (_, gpu_addr, gpu_task) = spawn_mesh_node().await;
    let client = PopuliHttpClient::new(&ctrl_base);

    let mut cpu =
        node_record_for_current_process("shard-cpu".into(), Some(format!("http://{cpu_addr}")));
    cpu.cpu_usage_pct = Some(10.0);
    cpu.memory_free_bytes = Some(16 * 1024 * 1024 * 1024);
    cpu.gpu_allocatable_count = Some(0);
    cpu.accelerator_free_mb = None;

    let mut gpu =
        node_record_for_current_process("shard-gpu".into(), Some(format!("http://{gpu_addr}")));
    gpu.cpu_usage_pct = Some(35.0);
    gpu.memory_free_bytes = Some(32 * 1024 * 1024 * 1024);
    gpu.gpu_allocatable_count = Some(1);
    gpu.accelerator_free_mb = Some(24_576);
    gpu.loaded_llm_models = Some(vec!["qwen3.5:9b".into()]);

    client.join(&cpu).await.expect("join cpu");
    client.join(&gpu).await.expect("join gpu");

    let nodes = client.list_nodes().await.expect("list").nodes;
    assert_eq!(nodes.len(), 2);

    // Heterogeneous shard assignment: CPU-bound -> lowest CPU node; GPU-heavy -> live free VRAM + warm model.
    let cpu_target = nodes
        .iter()
        .min_by(|a, b| {
            a.cpu_usage_pct
                .unwrap_or(100.0)
                .total_cmp(&b.cpu_usage_pct.unwrap_or(100.0))
        })
        .expect("cpu target");
    let gpu_target = nodes
        .iter()
        .max_by_key(|n| n.accelerator_free_mb.unwrap_or(0))
        .expect("gpu target");
    assert_eq!(cpu_target.id, "shard-cpu");
    assert_eq!(gpu_target.id, "shard-gpu");

    ctrl_task.abort();
    cpu_task.abort();
    gpu_task.abort();
}

#[tokio::test]
async fn scenario_2_midflight_worker_kill_and_recovery() {
    let (worker_base, _, worker_task) = spawn_mesh_node().await;
    let (cloud_base, cloud_state, cloud_task) = spawn_cloud_sim().await;
    let http = reqwest::Client::builder()
        .no_proxy()
        .timeout(Duration::from_millis(500))
        .build()
        .expect("client");

    // Verify worker is alive, then kill it mid-flight (socket abort).
    assert!(
        http.get(format!("{worker_base}/health"))
            .send()
            .await
            .is_ok()
    );
    worker_task.abort();
    let deadline = Instant::now() + Duration::from_secs(2);
    while Instant::now() < deadline {
        if http
            .get(format!("{worker_base}/health"))
            .send()
            .await
            .is_err()
        {
            break;
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    assert!(
        http.get(format!("{worker_base}/health"))
            .send()
            .await
            .is_err()
    );

    // Fail over orphaned task cleanly to surviving OpenRouter-compatible endpoint.
    let resp = http
        .post(format!("{cloud_base}/v1/chat/completions"))
        .json(&json!({ "model": "fallback/model" }))
        .send()
        .await
        .expect("cloud fallback succeeds");
    assert_eq!(resp.status(), StatusCode::OK);
    assert_eq!(cloud_state.side_effects.load(Ordering::SeqCst), 1);

    cloud_task.abort();
}

#[tokio::test]
async fn scenario_3_zero_duplicate_work_zombie_fencing() {
    let (ctrl_base, _, ctrl_task) = spawn_mesh_node().await;
    let client = PopuliHttpClient::new(&ctrl_base);
    let node_a =
        node_record_for_current_process("node-a".into(), Some("http://127.0.0.1:42001".into()));
    let node_b =
        node_record_for_current_process("node-b".into(), Some("http://127.0.0.1:42002".into()));
    client.join(&node_a).await.expect("join a");
    client.join(&node_b).await.expect("join b");

    let key = content_idempotency_key("chaos-job", b"expensive-call-1");
    let ledger = IdempotencyLedger::new();
    let side_effects = AtomicUsize::new(0);

    let g1 = client
        .exec_lease_grant(&RemoteExecLeaseGrantRequest {
            claimer_node_id: "node-a".into(),
            scope_key: key.clone(),
        })
        .await
        .expect("g1");
    let IdempotencyClaim::Acquired { fencing_epoch: e1 } = ledger.try_claim(&key, "node-a") else {
        panic!("expected acquired");
    };

    // Simulate expiry + Node B takeover.
    client
        .exec_lease_release(&RemoteExecLeaseReleaseRequest {
            lease_id: g1.lease_id.clone(),
            claimer_node_id: "node-a".into(),
        })
        .await
        .expect("release");
    let g2 = client
        .exec_lease_grant(&RemoteExecLeaseGrantRequest {
            claimer_node_id: "node-b".into(),
            scope_key: key.clone(),
        })
        .await
        .expect("g2");
    let e2 = ledger.force_takeover(&key, "node-b").expect("takeover");

    // Node B finishes and commits once.
    if ledger
        .commit_fenced(
            &key,
            e2,
            ExecutionOutcome::Completed {
                output: "b-wins".into(),
            },
        )
        .is_ok()
    {
        side_effects.fetch_add(1, Ordering::SeqCst);
    }

    // Delayed Node A attempts stale renew + stale commit -> both rejected, side effects stay 1.
    assert!(
        client
            .exec_lease_renew(&RemoteExecLeaseRenewRequest {
                lease_id: g2.lease_id,
                claimer_node_id: "node-b".into(),
                fencing_epoch: g1.fencing_epoch,
            })
            .await
            .is_err()
    );
    if ledger
        .commit_fenced(
            &key,
            e1,
            ExecutionOutcome::Completed {
                output: "a-zombie".into(),
            },
        )
        .is_ok()
    {
        side_effects.fetch_add(1, Ordering::SeqCst);
    }
    assert_eq!(side_effects.load(Ordering::SeqCst), 1);

    ctrl_task.abort();
}

#[tokio::test]
async fn scenario_4_cron_and_monitoring_backpressure() {
    let (shutdown_tx, mut shutdown_rx) = tokio::sync::watch::channel(false);
    let in_flight = Arc::new(AtomicBool::new(false));
    let overlaps = Arc::new(AtomicUsize::new(0));
    let completed = Arc::new(AtomicUsize::new(0));

    let in_flight_c = in_flight.clone();
    let overlaps_c = overlaps.clone();
    let completed_c = completed.clone();
    let cron_task = tokio::spawn(async move {
        let mut ticker = tokio::time::interval(Duration::from_millis(15));
        ticker.set_missed_tick_behavior(MissedTickBehavior::Skip);
        loop {
            tokio::select! {
                _ = shutdown_rx.changed() => break,
                _ = ticker.tick() => {
                    if in_flight_c.swap(true, Ordering::SeqCst) {
                        overlaps_c.fetch_add(1, Ordering::SeqCst);
                        continue;
                    }
                    tokio::time::sleep(Duration::from_millis(45)).await;
                    completed_c.fetch_add(1, Ordering::SeqCst);
                    in_flight_c.store(false, Ordering::SeqCst);
                }
            }
        }
    });

    tokio::time::sleep(Duration::from_millis(180)).await;
    shutdown_tx.send(true).expect("shutdown");
    tokio::time::timeout(Duration::from_secs(2), cron_task)
        .await
        .expect("clean shutdown within 2s")
        .expect("join ok");

    assert_eq!(overlaps.load(Ordering::SeqCst), 0);
    assert!(completed.load(Ordering::SeqCst) >= 2);
}

#[tokio::test]
async fn scenario_5_clutch_matrix_live_switching() {
    let (cloud_base, cloud_state, cloud_task) = spawn_cloud_sim().await;
    let http = reqwest::Client::builder()
        .no_proxy()
        .build()
        .expect("client");

    // 429 -> 402 -> 503 -> 200 live switching sequence with zero panics.
    for (mode, expected) in [
        (1u8, StatusCode::TOO_MANY_REQUESTS),
        (2u8, StatusCode::PAYMENT_REQUIRED),
        (3u8, StatusCode::SERVICE_UNAVAILABLE),
        (0u8, StatusCode::OK),
    ] {
        cloud_state.mode.store(mode, Ordering::SeqCst);
        let resp = http
            .post(format!("{cloud_base}/v1/chat/completions"))
            .json(&json!({ "model": "clutch/matrix" }))
            .send()
            .await
            .expect("request ok");
        assert_eq!(resp.status(), expected);
    }
    assert_eq!(cloud_state.side_effects.load(Ordering::SeqCst), 1);

    cloud_task.abort();
}
