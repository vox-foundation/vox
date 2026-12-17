use super::*;
use axum::extract::State;
use axum::response::sse::{Event, Sse};
use axum::routing::{get, post};
use axum::{Json, Router};
use clap::Parser;
use futures_util::stream;
use std::collections::HashSet;
use std::convert::Infallible;
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
use std::sync::{Arc, Mutex};
use std::time::Duration;

/// How the fake serve decides to count prefix-cache hit tokens.
#[derive(Clone, Copy)]
enum HitModel {
    /// 64 hit tokens when the system message starts like an earlier request's (real reuse).
    PrefixReuse,
    /// The counter never rises.
    Never,
    /// The counter rises on every request.
    Always,
}

struct Fake {
    hits: AtomicU64,
    requests: AtomicU64,
    /// First 64 characters of every system message seen: what the real cache would hold.
    seen: Mutex<HashSet<String>>,
    model: HitModel,
    delay_ms: u64,
}

async fn chat(
    State(f): State<Arc<Fake>>,
    Json(body): Json<serde_json::Value>,
) -> Sse<impl futures_util::Stream<Item = Result<Event, Infallible>>> {
    tokio::time::sleep(Duration::from_millis(f.delay_ms)).await;
    let system = body["messages"][0]["content"]
        .as_str()
        .unwrap_or("")
        .to_string();
    {
        let key: String = system.chars().take(64).collect();
        let reused = !f.seen.lock().unwrap().insert(key);
        let rise = match f.model {
            HitModel::PrefixReuse => reused,
            HitModel::Never => false,
            HitModel::Always => true,
        };
        if rise {
            f.hits.fetch_add(64, Relaxed);
        }
    }
    f.requests.fetch_add(1, Relaxed);
    let chunk =
        |delta: serde_json::Value, finish: Option<&str>, usage: Option<serde_json::Value>| {
            let mut v = serde_json::json!({
                "id": "x", "object": "chat.completion.chunk", "created": 0, "model": "m",
                "choices": [{ "index": 0, "delta": delta, "finish_reason": finish }],
            });
            if let Some(u) = usage {
                v["usage"] = u;
            }
            Ok(Event::default().data(v.to_string()))
        };
    let usage =
        serde_json::json!({ "prompt_tokens": 100, "completion_tokens": 1, "total_tokens": 101 });
    Sse::new(stream::iter(vec![
        chunk(serde_json::json!({ "role": "assistant" }), None, None),
        chunk(serde_json::json!({ "content": "ok" }), None, None),
        chunk(serde_json::json!({}), Some("stop"), Some(usage)),
        Ok(Event::default().data("[DONE]")),
    ]))
}

async fn metrics(State(f): State<Arc<Fake>>) -> String {
    let n = f.requests.load(Relaxed);
    format!(
        "# TYPE vox_serve_kv_prefix_cache_hit_tokens_total counter\n\
         vox_serve_kv_prefix_cache_hit_tokens_total{{model=\"m\"}} {}\n\
         vox_serve_time_to_first_token_ms_sum{{model=\"m\"}} {}\n\
         vox_serve_time_to_first_token_ms_count{{model=\"m\"}} {n}\n\
         vox_serve_requests_in_flight{{model=\"m\"}} 0\n",
        f.hits.load(Relaxed),
        n * 20,
    )
}

async fn spawn_fake(model: HitModel, delay_ms: u64) -> (String, Arc<Fake>) {
    let fake = Arc::new(Fake {
        hits: AtomicU64::new(0),
        requests: AtomicU64::new(0),
        seen: Mutex::new(HashSet::new()),
        model,
        delay_ms,
    });
    let app = Router::new()
        .route("/v1/chat/completions", post(chat))
        .route("/metrics", get(metrics))
        .with_state(fake.clone());
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("http://{}", listener.local_addr().unwrap());
    tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
    (url, fake)
}

fn spec(engine: &str, cache: CacheMode) -> CellSpec {
    CellSpec {
        samples: 6,
        warmup: 2,
        ..CellSpec::new(engine, 200, cache)
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn cell_returns_the_requested_samples_with_percentiles() {
    let (url, _f) = spawn_fake(HitModel::PrefixReuse, 25).await;
    let r = measure_cell(&spec(&url, CacheMode::Hit)).await.unwrap();
    assert!(r.valid, "{:?}", r.invalid_reason);
    assert_eq!(r.n, 6);
    let p = r.client_ttft_ms.unwrap();
    assert_eq!(p.n, 6);
    assert!(p.p50 >= 25 && p.p50 < 500, "p50 {}", p.p50);
    assert!(r.hit_request_fraction >= 0.8);
    assert!(r.server_ttft_mean_ms.is_some());
}

#[tokio::test(flavor = "multi_thread")]
async fn hit_cell_whose_counter_never_rises_is_invalid_but_keeps_its_numbers() {
    let (url, _f) = spawn_fake(HitModel::Never, 1).await;
    let r = measure_cell(&spec(&url, CacheMode::Hit)).await.unwrap();
    assert!(!r.valid);
    let why = r.invalid_reason.unwrap();
    assert!(why.contains("hit tokens"), "{why}");
    assert!(r.client_ttft_ms.is_some(), "numbers stay for diagnosis");
    assert_eq!(r.hit_tokens_delta, 0);
}

#[tokio::test(flavor = "multi_thread")]
async fn miss_cell_with_a_fresh_nonce_never_reuses_a_prefix() {
    // The fake counts reuse when consecutive system messages start alike, so this only passes
    // while every miss request opens with its own nonce.
    let (url, f) = spawn_fake(HitModel::PrefixReuse, 1).await;
    let r = measure_cell(&spec(&url, CacheMode::Miss)).await.unwrap();
    assert!(r.valid, "{:?}", r.invalid_reason);
    assert_eq!(r.hit_tokens_delta, 0);
    assert_eq!(f.hits.load(Relaxed), 0);
}

#[tokio::test(flavor = "multi_thread")]
async fn miss_cell_that_sees_hit_tokens_is_invalid() {
    let (url, _f) = spawn_fake(HitModel::Always, 1).await;
    let r = measure_cell(&spec(&url, CacheMode::Miss)).await.unwrap();
    assert!(!r.valid);
    assert!(r.invalid_reason.unwrap().contains("unexpected hit tokens"));
}

#[tokio::test(flavor = "multi_thread")]
async fn load_runs_against_the_load_engine_and_stops_with_the_cell() {
    let (url, _f) = spawn_fake(HitModel::PrefixReuse, 1).await;
    let (load_url, load) = spawn_fake(HitModel::Never, 5).await;
    let s = CellSpec {
        load_url: Some(load_url),
        ..spec(&url, CacheMode::Hit)
    };
    measure_cell(&s).await.unwrap();
    assert!(load.requests.load(Relaxed) > 0, "load never ran");
    tokio::time::sleep(Duration::from_millis(100)).await;
    let a = load.requests.load(Relaxed);
    tokio::time::sleep(Duration::from_millis(200)).await;
    assert_eq!(a, load.requests.load(Relaxed), "load outlived its cell");
}

#[tokio::test]
async fn a_remote_engine_is_refused_before_any_request() {
    let r = measure_cell(&spec("http://10.0.0.1:1", CacheMode::Hit)).await;
    assert!(r.unwrap_err().contains("http://10.0.0.1:1"));
}

#[test]
fn measuring_config_records_no_telemetry_and_targets_the_chat_route() {
    let cfg = measuring_config(&spec("http://127.0.0.1:9", CacheMode::Hit));
    assert!(cfg.telemetry_skip_interaction);
    assert_eq!(cfg.provider, "voxlocal");
    assert_eq!(
        cfg.base_url.as_deref(),
        Some("http://127.0.0.1:9/v1/chat/completions")
    );
    assert_eq!(cfg.max_tokens, Some(8));
    assert_eq!(cfg.temperature, Some(0.0));
}

#[test]
fn loopback_hosts_are_accepted() {
    for ok in [
        "http://127.0.0.1:8080",
        "http://localhost:1",
        "http://[::1]:1",
    ] {
        assert!(check_loopback(ok).is_ok(), "{ok}");
    }
}

#[test]
fn everything_else_is_refused_and_named() {
    for bad in [
        "http://192.168.1.5:8080",
        "https://example.com",
        "http://127.0.0.1.evil.com",
        "http://127.0.0.1@evil.com",
        "https://127.0.0.1:1",
        "127.0.0.1:8080",
        "http://127.1:11436",
        "http://0x7f.0.0.1:11436",
        "http://2130706433:11436",
        "http://[0:0:0:0:0:0:0:1]:11436",
        "http://127.0.0.1:11436\\@x",
    ] {
        let e = check_loopback(bad).unwrap_err();
        assert!(e.contains(bad), "{e}");
    }
}

#[tokio::test]
async fn the_measurement_client_never_follows_a_redirect() {
    let hits = Arc::new(AtomicU64::new(0));
    let counter = hits.clone();
    let sink = Router::new().fallback(move || {
        counter.fetch_add(1, Relaxed);
        async { "reached" }
    });
    let sink_listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let sink_url = format!("http://{}", sink_listener.local_addr().unwrap());
    tokio::spawn(async move { axum::serve(sink_listener, sink).await.unwrap() });
    let target = format!("{sink_url}/stolen");
    let origin_app = Router::new().fallback(move || {
        let t = target.clone();
        async move { (axum::http::StatusCode::FOUND, [("location", t)]) }
    });
    let origin_listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let origin = format!("http://{}", origin_listener.local_addr().unwrap());
    tokio::spawn(async move { axum::serve(origin_listener, origin_app).await.unwrap() });
    let resp = loopback_client(None)
        .get(format!("{origin}/metrics"))
        .send()
        .await
        .unwrap();
    assert_eq!(resp.status().as_u16(), 302, "the redirect was not followed");
    assert_eq!(hits.load(Relaxed), 0, "the redirect target was contacted");
}

/// Starts a loopback server that answers `body` and counts its requests.
async fn counting_server(body: &'static str) -> (String, Arc<AtomicU64>) {
    let hits = Arc::new(AtomicU64::new(0));
    let counter = hits.clone();
    let app = Router::new().fallback(move || {
        counter.fetch_add(1, Relaxed);
        async move { body }
    });
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("http://{}", listener.local_addr().unwrap());
    tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
    (url, hits)
}

#[tokio::test]
async fn the_measurement_client_ignores_a_proxy_in_the_environment() {
    let (proxy, proxy_hits) = counting_server("proxied").await;
    let (engine, engine_hits) = counting_server("engine").await;
    // SAFETY: this test is the only one that sets the proxy variables, and a client built after
    // the call reads them; nextest runs each test in its own process.
    #[allow(unsafe_code)]
    unsafe {
        std::env::set_var("HTTP_PROXY", &proxy);
        std::env::set_var("http_proxy", &proxy);
    }
    let body = loopback_client(None)
        .get(format!("{engine}/metrics"))
        .send()
        .await
        .unwrap()
        .text()
        .await
        .unwrap();
    assert_eq!(body, "engine");
    assert_eq!(
        proxy_hits.load(Relaxed),
        0,
        "the request went via the proxy"
    );
    assert_eq!(engine_hits.load(Relaxed), 1);
}

#[test]
fn tail_is_deterministic_monotonic_and_per_conversation() {
    assert_eq!(build_tail(200, 1), build_tail(200, 1));
    assert!(build_tail(200, 0).len() < build_tail(400, 0).len());
    assert!(build_tail(400, 0).len() < build_tail(800, 0).len());
    assert_ne!(build_tail(400, 0), build_tail(400, 1));
}

#[test]
fn tail_is_only_the_fixed_corpus() {
    let t = build_tail(800, 7);
    assert!(t.is_ascii());
    let body = t.strip_prefix("Thread 7.\n").expect("thread header");
    assert!(
        CORPUS.repeat(40).starts_with(body),
        "tail is not a prefix of the corpus"
    );
}

#[test]
fn metric_lines_parse_by_name() {
    let text = "# TYPE a counter\na{model=\"m\"} 12\nab{model=\"m\"} 99\nb_sum{model=\"m\"} 3.5\n";
    assert_eq!(parse_metric(text, "a"), Some(12.0));
    assert_eq!(parse_metric(text, "b_sum"), Some(3.5));
    assert_eq!(parse_metric(text, "missing"), None);
}

#[test]
fn requests_rotate_through_the_interleaved_conversations() {
    let seq: Vec<usize> = (0..6).map(|i| conversation_for(i, 4)).collect();
    assert_eq!(seq, [0, 1, 2, 3, 0, 1]);
    assert_eq!(conversation_for(5, 1), 0);
}

#[derive(clap::Parser)]
struct W {
    #[command(flatten)]
    a: PredictBenchArgs,
}

#[test]
fn clap_parses_and_a_remote_engine_is_refused_before_any_request() {
    let ok =
        W::try_parse_from(["x", "--engine", "http://127.0.0.1:1", "--out", "some.json"]).unwrap();
    assert_eq!(ok.a.samples, 40);
    assert_eq!(ok.a.warmup, 3);
    let bad =
        W::try_parse_from(["x", "--engine", "http://10.0.0.1:1", "--out", "some.json"]).unwrap();
    let rt = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap();
    let e = rt.block_on(run(bad.a)).unwrap_err().to_string();
    assert!(e.contains("http://10.0.0.1:1"), "{e}");
}

fn parsed_args(extra: &[&str]) -> PredictBenchArgs {
    let mut argv = vec!["x"];
    argv.extend_from_slice(extra);
    W::try_parse_from(argv).unwrap().a
}

#[test]
fn the_matrix_is_the_ten_planned_cells_on_the_right_engines() {
    use vox_populi::mens::predict_tier::*;
    let a = parsed_args(&[
        "--engine",
        "http://127.0.0.1:1/",
        "--out",
        "o.json",
        "--samples",
        "7",
        "--warmup",
        "2",
    ]);
    let specs = matrix::matrix_specs(&a, "http://127.0.0.1:2");
    let mut ids: Vec<&str> = specs.iter().map(|s| s.id.as_str()).collect();
    ids.sort_unstable();
    let mut want = CELL_IDS.to_vec();
    want.sort_unstable();
    assert_eq!(ids, want);
    let by = |id: &str| specs.iter().find(|s| s.id == id).unwrap();
    let live = by("idle_hit_400");
    assert_eq!(
        (live.engine_url.as_str(), live.tail_tokens, live.cache),
        ("http://127.0.0.1:1", 400, CacheMode::Hit)
    );
    assert_eq!(
        (live.samples, live.warmup, live.load_url.clone()),
        (7, 2, None)
    );
    let turn = by("idle_miss_800");
    assert_eq!((turn.tail_tokens, turn.cache), (800, CacheMode::Miss));
    assert_eq!(
        by(CELL_SHARED_LOAD).load_url.as_deref(),
        Some("http://127.0.0.1:1")
    );
    assert_eq!(by(CELL_DEDICATED_LOAD).engine_url, "http://127.0.0.1:1");
    assert_eq!(
        by(CELL_DEDICATED_LOAD).load_url.as_deref(),
        Some("http://127.0.0.1:2")
    );
    assert_eq!(
        (
            by(CELL_SLOTS_2).engine_url.as_str(),
            by(CELL_SLOTS_2).interleave
        ),
        ("http://127.0.0.1:1", 4)
    );
    assert_eq!(
        (
            by(CELL_SLOTS_8).engine_url.as_str(),
            by(CELL_SLOTS_8).interleave
        ),
        ("http://127.0.0.1:2", 4)
    );
    let mut bases: Vec<usize> = specs.iter().map(|s| s.conv_base).collect();
    bases.sort_unstable();
    bases.dedup();
    assert_eq!(bases.len(), 10, "every cell needs its own conversations");
}

#[test]
fn hardware_id_is_a_lowercase_slug() {
    assert_eq!(
        matrix::hardware_id("Apple M5 Max", "macos", "aarch64", "metal"),
        "apple-m5-max-macos-aarch64-metal"
    );
}

#[test]
fn snapshot_path_keeps_only_its_last_three_parts_and_yields_the_pin() {
    let p = std::path::Path::new("hf/hub/models--Qwen--Qwen3.5-0.8B/snapshots/abc123");
    let rel = matrix::model_snapshot_rel(p).unwrap();
    assert_eq!(rel, "models--Qwen--Qwen3.5-0.8B/snapshots/abc123");
    assert!(matrix::model_snapshot_rel(std::path::Path::new("a/b")).is_err());
    assert!(matrix::model_snapshot_rel(std::path::Path::new("x/y/z")).is_err());
}

fn plain_cell(id: &str, valid: bool) -> vox_populi::mens::predict_tier::CellResult {
    vox_populi::mens::predict_tier::CellResult {
        id: id.to_string(),
        cache: "hit".to_string(),
        tail_tokens: 400,
        interleave: 1,
        n: 40,
        valid,
        invalid_reason: None,
        client_ttft_ms: vox_populi::mens::predict_tier::summarize(&[10, 20, 30]),
        server_ttft_mean_ms: None,
        hit_tokens_delta: 1,
        hit_request_fraction: 1.0,
        mean_prompt_tokens: 1.0,
    }
}

#[test]
fn a_receipt_carries_decisions_only_when_every_cell_is_valid() {
    use vox_populi::mens::predict_tier::{CELL_IDS, Hardware};
    let a = parsed_args(&["--engine", "http://127.0.0.1:1", "--out", "o.json"]);
    let hw = || Hardware {
        id: "h".into(),
        os: "o".into(),
        arch: "a".into(),
        chip: "c".into(),
        backend: "metal".into(),
    };
    let cells = |bad: Option<&str>| -> Vec<_> {
        CELL_IDS
            .iter()
            .map(|id| plain_cell(id, Some(*id) != bad))
            .collect()
    };
    let ok = matrix::build_receipt(&a, "s".into(), "p".into(), hw(), cells(None));
    assert!(ok.decisions.is_some());
    assert_eq!(ok.unmeasured, ["cuda", "cpu"]);
    let bad = matrix::build_receipt(
        &a,
        "s".into(),
        "p".into(),
        hw(),
        cells(Some("idle_hit_200")),
    );
    assert!(bad.decisions.is_none());
}

#[tokio::test]
async fn the_matrix_needs_its_second_engine_and_a_model_path() {
    let no_more = parsed_args(&["--engine", "http://127.0.0.1:1", "--out", "o.json"]);
    assert!(
        run(no_more)
            .await
            .unwrap_err()
            .to_string()
            .contains("--engine-more-slots")
    );
    let no_path = parsed_args(&[
        "--engine",
        "http://127.0.0.1:1",
        "--engine-more-slots",
        "http://127.0.0.1:2",
        "--out",
        "o.json",
    ]);
    assert!(
        run(no_path)
            .await
            .unwrap_err()
            .to_string()
            .contains("--model-path")
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn the_matrix_against_two_fakes_writes_a_conformant_receipt() {
    use vox_populi::mens::predict_tier::{Receipt, check_s1_receipt};
    let (a, _fa) = spawn_fake(HitModel::PrefixReuse, 1).await;
    let (b, _fb) = spawn_fake(HitModel::PrefixReuse, 1).await;
    let dir = tempfile::tempdir().unwrap();
    let out = dir.path().join("receipt.json");
    let args = parsed_args(&[
        "--engine",
        &a,
        "--engine-more-slots",
        &b,
        "--model-path",
        "hf/hub/models--Qwen--Qwen3.5-0.8B/snapshots/abc123",
        "--samples",
        "40",
        "--warmup",
        "1",
        "--out",
        out.to_str().unwrap(),
    ]);
    run(args).await.unwrap();
    let text = std::fs::read_to_string(&out).unwrap();
    let r: Receipt = serde_json::from_str(&text).unwrap();
    check_s1_receipt(&r).unwrap();
    assert_eq!(r.base_pin, "Qwen/Qwen3.5-0.8B@abc123");
    assert_eq!(r.cells.len(), 10);
    assert!(!text.contains("/Users/"), "no home path in a receipt");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_matrix_with_an_invalid_cell_fails_and_writes_no_decisions() {
    use vox_populi::mens::predict_tier::Receipt;
    let (a, _fa) = spawn_fake(HitModel::Never, 1).await;
    let (b, _fb) = spawn_fake(HitModel::Never, 1).await;
    let dir = tempfile::tempdir().unwrap();
    let out = dir.path().join("receipt.json");
    let args = parsed_args(&[
        "--engine",
        &a,
        "--engine-more-slots",
        &b,
        "--model-path",
        "hf/hub/models--Qwen--Qwen3.5-0.8B/snapshots/abc123",
        "--samples",
        "5",
        "--warmup",
        "1",
        "--out",
        out.to_str().unwrap(),
    ]);
    let e = run(args).await.unwrap_err().to_string();
    assert!(e.contains("invalid"), "{e}");
    let r: Receipt = serde_json::from_str(&std::fs::read_to_string(&out).unwrap()).unwrap();
    assert!(r.decisions.is_none());
    assert!(r.cells.iter().any(|c| !c.valid));
}
