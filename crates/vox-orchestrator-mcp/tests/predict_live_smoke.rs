//! Opt-in live smoke of the prediction engine over the production dependencies (664-09).
//!
//! Needs a loopback `vox mens serve` of the pinned Qwen3.5-0.8B base, so it is `#[ignore]`d and
//! skips (not fails) when its environment is absent:
//!
//! ```text
//! VOX_PREDICT_SMOKE=1
//! VOX_PREDICT_LOCAL_ENDPOINT=http://127.0.0.1:<port>   (loopback only)
//! VOX_DATA_DIR=<a directory under target/>             (never the real user data directory)
//! cargo nextest run -p vox-orchestrator-mcp --test predict_live_smoke --run-ignored only
//! ```
//!
//! It asserts what is deterministic (an unmeasured host answers `tier_unmeasured`, a benchmark
//! produces a measured tier, an enabled kind is answered by the local model or refused for a
//! tier reason, the older request of a supersede pair returns `superseded`). It prints, and does
//! not assert, what depends on timing: the serve `stop_cancelled` counter before and after the
//! supersede step (prefill cannot be interrupted, so a delta of zero is legitimate).

use std::path::Path;
use std::time::{Duration, Instant};

use serde_json::{Value, json};
use vox_orchestrator_mcp::ServerState;
use vox_orchestrator_mcp::chat_tools::params::ChatTranscriptEntry;
use vox_orchestrator_mcp::predict::deps::PredictDeps;
use vox_orchestrator_mcp::predict::status::predict_status_with;
use vox_orchestrator_mcp::predict::tool::predict_complete_with;

const SESSION: &str = "live-smoke";
const SUPERSEDE_SESSION: &str = "live-smoke-supersede";
const ASSISTANT_TURN: &str =
    "The migration finished without errors and all tables were copied to the new database.";
const MEASURE_WAIT: Duration = Duration::from_secs(180);
const TIERS_FILE: &str = "contracts/mens/predict-latency-tiers.v1.yaml";

fn env(name: &str) -> Option<String> {
    std::env::var(name).ok().filter(|v| !v.trim().is_empty())
}

/// The data directory must be a directory under a `target` folder, so the smoke can never write
/// the live user data (kill-safety rule 2).
fn data_dir_is_isolated(dir: &str) -> bool {
    let p = Path::new(dir);
    p.is_absolute() && p.components().any(|c| c.as_os_str() == "target")
}

fn is_loopback(endpoint: &str) -> bool {
    endpoint.starts_with("http://127.0.0.1:") || endpoint.starts_with("http://localhost:")
}

fn seed_history(state: &ServerState, sid: &str) {
    let entry = |i: u64, id: &str, role: &str, content: &str| ChatTranscriptEntry {
        id: id.into(),
        role: role.into(),
        content: content.into(),
        timestamp: i,
        context_files: vec![],
        model_used: None,
        tokens: None,
        thought_signature: None,
        edited_at: None,
    };
    let entries = vec![
        entry(1, "u1", "user", "Copy the tables to the new database."),
        entry(2, "a1", "assistant", ASSISTANT_TURN),
    ];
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

/// The `data` object of a tool envelope, or the whole envelope when the call failed.
fn data(envelope: &str) -> Value {
    let v: Value = serde_json::from_str(envelope).expect("tool envelope is json");
    v.get("data").cloned().unwrap_or(v)
}

/// Sum of every sample of a Prometheus metric whose line contains `label_part`.
fn metric_sum(text: &str, name: &str, label_part: &str) -> Option<u64> {
    let mut found = false;
    let mut sum = 0u64;
    for line in text.lines() {
        if line.starts_with(name) && line.contains(label_part) {
            if let Some(v) = line.rsplit(' ').next().and_then(|s| s.parse::<f64>().ok()) {
                found = true;
                sum += v as u64;
            }
        }
    }
    found.then_some(sum)
}

async fn metrics(http: &reqwest::Client, endpoint: &str) -> String {
    http.get(format!("{endpoint}/metrics"))
        .send()
        .await
        .expect("GET /metrics")
        .text()
        .await
        .expect("metrics text")
}

fn args(session: &str, kind: &str, request_id: Option<u64>, draft: Option<&str>) -> Value {
    let mut a = json!({ "session_id": session, "kind": kind });
    if let Some(id) = request_id {
        a["request_id"] = json!(id);
    }
    if let Some(d) = draft {
        a["draft"] = json!(d);
    }
    a
}

/// `sharing_verdict: <word>` of the tracked tiers file, read from disk.
fn tracked_sharing_verdict() -> String {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let text = std::fs::read_to_string(root.join(TIERS_FILE)).expect("tiers file");
    text.lines()
        .find_map(|l| l.strip_prefix("sharing_verdict:"))
        .map(|v| v.trim().to_string())
        .expect("sharing_verdict line")
}

#[tokio::test]
#[ignore = "live: needs VOX_PREDICT_SMOKE=1, a loopback serve and an isolated VOX_DATA_DIR"]
async fn live_smoke_over_the_production_deps() {
    if env("VOX_PREDICT_SMOKE").as_deref() != Some("1") {
        eprintln!("SKIPPED: set VOX_PREDICT_SMOKE=1 to run the live prediction smoke");
        return;
    }
    let Some(endpoint) = env("VOX_PREDICT_LOCAL_ENDPOINT") else {
        eprintln!("SKIPPED: VOX_PREDICT_LOCAL_ENDPOINT is not set");
        return;
    };
    assert!(
        is_loopback(&endpoint),
        "the endpoint must be loopback, got {endpoint}"
    );
    let Some(data_dir) = env("VOX_DATA_DIR") else {
        panic!("refusing to run: VOX_DATA_DIR is unset (it would write the live user data)");
    };
    assert!(
        data_dir_is_isolated(&data_dir),
        "refusing to run: VOX_DATA_DIR must be an absolute directory under target/, got {data_dir}"
    );
    let endpoint = endpoint.trim_end_matches('/').to_string();

    let http = reqwest::Client::builder()
        .timeout(Duration::from_secs(10))
        .build()
        .expect("http client");
    let deps = PredictDeps::production();
    let state = ServerState::new_test().await;
    seed_history(&state, SESSION);
    seed_history(&state, SUPERSEDE_SESSION);

    // 1. An unmeasured host answers `tier_unmeasured` and starts one benchmark.
    let first =
        data(&predict_complete_with(&state, args(SESSION, "next_prompt", None, None), &deps).await);
    println!("FIRST CALL: {first}");
    assert_eq!(
        first["status"], "refused",
        "first call on a fresh host: {first}"
    );
    assert_eq!(first["reason"], "tier_unmeasured", "first call: {first}");

    // 2. Poll the status until the tier is measured.
    let started = Instant::now();
    let status = loop {
        let s = data(&predict_status_with(&json!({}), &deps));
        let reason = s["tier_reason"].as_str().unwrap_or_default().to_string();
        if !reason.starts_with("unmeasured") {
            break s;
        }
        assert!(
            started.elapsed() < MEASURE_WAIT,
            "no measurement within {MEASURE_WAIT:?}; last status: {s}"
        );
        tokio::time::sleep(Duration::from_secs(2)).await;
    };
    println!(
        "MEASURED after {:?}: {}",
        started.elapsed(),
        serde_json::to_string_pretty(&status).expect("status json")
    );
    assert_eq!(status["endpoint_source"], "configured", "{status}");
    assert_eq!(
        status["sharing_verdict"],
        tracked_sharing_verdict(),
        "{status}"
    );
    let tier = status["tier"].as_str().expect("tier").to_string();
    if tier == "local-live" {
        let live = status["measurement"]["live_p95_ms"]
            .as_u64()
            .expect("live p95");
        let budget = status["budgets"]["live_p95_ttft_ms"]
            .as_u64()
            .expect("live budget");
        assert!(
            live <= budget,
            "local-live needs live p95 {live} <= budget {budget}"
        );
    }

    // 3. Each kind: the gate-recorded ones are answered locally (or refused for a tier reason);
    //    the rest are refused by the gate.
    let kinds: Vec<Value> = status["kinds"].as_array().expect("kinds").clone();
    for k in &kinds {
        let kind = k["kind"].as_str().expect("kind");
        let draft = (kind == "live_ghost").then_some("Thanks, and can you also");
        let t = Instant::now();
        let r = data(&predict_complete_with(&state, args(SESSION, kind, None, draft), &deps).await);
        let ms = t.elapsed().as_millis();
        let len = r["text"]
            .as_str()
            .map(str::len)
            .or_else(|| r["chips"].as_array().map(Vec::len));
        println!(
            "KIND {kind}: enabled={} status={} source={} tier={} reason={} latency_ms={} wall_ms={ms} len_or_chips={len:?}",
            k["enabled"], r["status"], r["source"], r["tier"], r["reason"], r["latency_ms"]
        );
        if k["enabled"] == true {
            let served = r["status"] == "ok" && r["source"] == "local";
            let tier_refused = r["status"] == "refused" && r["reason"] == "tier_off";
            assert!(
                served || tier_refused || r["status"] == "empty",
                "{kind} was enabled but the answer is neither a local prediction nor a tier refusal: {r}"
            );
            if tier != "off" && !(kind == "live_ghost" && tier != "local-live") {
                assert_ne!(r["reason"], "tier_off", "{kind} at tier {tier}: {r}");
            }
        } else {
            assert_eq!(r["status"], "refused", "{kind} is not enabled: {r}");
            let reason = r["reason"].as_str().unwrap_or_default();
            assert!(reason.starts_with("gate_"), "{kind}: {reason}");
        }
    }

    // 4. Real-serve supersede step on a session with a cold memo.
    let before = metrics(&http, &endpoint).await;
    let cancelled_before = metric_sum(
        &before,
        "vox_serve_stop_reason_total",
        "reason=\"cancelled\"",
    );
    let older = predict_complete_with(
        &state,
        args(SUPERSEDE_SESSION, "next_prompt", Some(1), None),
        &deps,
    );
    let newer = async {
        let deadline = Instant::now() + Duration::from_millis(150);
        let mut saw_active: bool;
        loop {
            let active = metric_sum(
                &metrics(&http, &endpoint).await,
                "vox_serve_requests_in_flight",
                "",
            )
            .unwrap_or(0);
            saw_active = active > 0;
            if saw_active || Instant::now() >= deadline {
                break;
            }
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
        let reply = predict_complete_with(
            &state,
            args(SUPERSEDE_SESSION, "next_prompt", Some(2), None),
            &deps,
        )
        .await;
        (reply, saw_active)
    };
    let (older, (newer, saw_active)) = tokio::join!(older, newer);
    let (older, newer) = (data(&older), data(&newer));
    let requests_before = metric_sum(&before, "vox_serve_requests_total", "");
    // The cancelled count settles a moment after the dropped connection is noticed.
    tokio::time::sleep(Duration::from_millis(500)).await;
    let after = metrics(&http, &endpoint).await;
    let cancelled_after = metric_sum(
        &after,
        "vox_serve_stop_reason_total",
        "reason=\"cancelled\"",
    );
    let requests_after = metric_sum(&after, "vox_serve_requests_total", "");
    for (label, text) in [("before", &before), ("after", &after)] {
        for line in text
            .lines()
            .filter(|l| l.starts_with("vox_serve_stop_reason_total"))
        {
            println!("STOP_REASON {label}: {line}");
        }
    }
    println!(
        "SUPERSEDE: server_showed_active_request_before_newer={saw_active} requests_total before={requests_before:?} after={requests_after:?}"
    );
    println!(
        "SUPERSEDE: older={} newer={} stop_cancelled before={} after={} delta={}",
        older["status"],
        newer["status"],
        cancelled_before.map_or("metric absent".into(), |v| v.to_string()),
        cancelled_after.map_or("metric absent".into(), |v| v.to_string()),
        match (cancelled_before, cancelled_after) {
            (Some(b), Some(a)) => (a as i64 - b as i64).to_string(),
            _ => "metric absent".into(),
        }
    );
    assert_eq!(
        older["status"], "superseded",
        "the older request must be superseded: {older}"
    );
    assert_ne!(
        newer["status"], "superseded",
        "the newer request must not be superseded: {newer}"
    );
}

#[test]
fn the_isolation_and_loopback_checks_reject_unsafe_values() {
    assert!(data_dir_is_isolated("/work/vox/target/smoke-data"));
    assert!(!data_dir_is_isolated("/work/vox/data"));
    assert!(!data_dir_is_isolated("target/relative"));
    assert!(is_loopback("http://127.0.0.1:18436"));
    assert!(!is_loopback("http://10.0.0.5:18436"));
    assert!(!is_loopback("https://example.com"));
    let text = "vox_serve_stop_reason_total{model=\"m\",reason=\"cancelled\"} 3\nvox_serve_stop_reason_total{model=\"m\",reason=\"eos\"} 9\n";
    assert_eq!(
        metric_sum(text, "vox_serve_stop_reason_total", "reason=\"cancelled\""),
        Some(3)
    );
    assert_eq!(metric_sum(text, "vox_serve_missing", ""), None);
}
