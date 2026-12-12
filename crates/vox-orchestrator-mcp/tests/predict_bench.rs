//! The self-benchmark and the first-chunk timing (664-06): what the benchmark sends, where it
//! sends it, and that a measurement is only ever taken of the pinned model. Counted at loopback
//! mock servers; every "nothing was sent" assertion has a "something was sent" counterpart.
#![allow(unsafe_code)] // test-only std::env mutation, serialised and restored by `EnvGuard`

use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, Instant};

use serial_test::serial;
use vox_orchestrator::models::{ModelRegistry, ModelSpec, PricingSource, ProviderType};
use vox_orchestrator_mcp::predict::PredictKind;
use vox_orchestrator_mcp::predict::benchmark::{BenchError, run_self_benchmark};
use vox_orchestrator_mcp::predict::candidate::local_registry;
use vox_orchestrator_mcp::predict::context::{TurnRef, build_context};
use vox_orchestrator_mcp::predict::dispatch::{DispatchRequest, dispatch};
use vox_orchestrator_mcp::predict::model_check::ModelCheck;
use vox_orchestrator_mcp::predict::route::{EndpointSource, PredictPrivacyCfg, RouteRefusal};
use vox_populi::mens::predict_tier_policy::Policy;
use wiremock::matchers::{method, path};
use wiremock::{Mock, MockServer, Request, Respond, ResponseTemplate};

/// Points `VOX_HOME` at an empty per-process directory before any test runs.
#[ctor::ctor(unsafe)]
fn hermetic_home() {
    let dir = std::env::temp_dir().join(format!("predict-bench-home-{}", std::process::id()));
    let _ = std::fs::create_dir_all(&dir);
    // SAFETY: runs before main and before any test thread exists.
    unsafe { std::env::set_var("VOX_HOME", &dir) };
}

#[dtor::dtor]
fn remove_hermetic_home() {
    let _ = std::fs::remove_dir_all(
        std::env::temp_dir().join(format!("predict-bench-home-{}", std::process::id())),
    );
}

const WARMUP: usize = 1;
const SAMPLES: usize = 4;

fn policy() -> Policy {
    Policy {
        min_samples: 3,
        benchmark_samples: SAMPLES as u32,
        benchmark_warmup: WARMUP as u32,
        measurement_ttl_hours: 168,
        demote_after_consecutive_over_budget: 3,
        benchmark_retry_backoff_secs: 300,
    }
}

fn cfg(endpoint: &str, cloud_fallback: bool) -> PredictPrivacyCfg {
    PredictPrivacyCfg {
        cloud_fallback,
        privacy_any: true,
        local_endpoint: Some(endpoint.to_string()),
        endpoint_source: EndpointSource::Configured,
    }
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

fn ok_stream(pieces: &[&str]) -> ResponseTemplate {
    ResponseTemplate::new(200)
        .insert_header("content-type", "text/event-stream")
        .set_body_string(sse(pieces))
}

async fn mount_models(server: &MockServer, status: u16, ids: &[&str]) {
    let data: Vec<_> = ids.iter().map(|i| serde_json::json!({"id": i})).collect();
    Mock::given(method("GET"))
        .and(path("/v1/models"))
        .respond_with(
            ResponseTemplate::new(status)
                .set_body_string(serde_json::json!({"data": data}).to_string()),
        )
        .mount(server)
        .await;
}

/// A loopback model that serves the pinned base and streams a reply.
async fn model_server() -> MockServer {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/v1/chat/completions"))
        .respond_with(ok_stream(&["fine"]))
        .mount(&server)
        .await;
    mount_models(&server, 200, &["qwen3.5-0.8b"]).await;
    server
}

async fn completion_bodies(server: &MockServer) -> Vec<Vec<u8>> {
    server
        .received_requests()
        .await
        .expect("request recording is on")
        .iter()
        .filter(|r| r.url.path() == "/v1/chat/completions")
        .map(|r| r.body.clone())
        .collect()
}

fn messages_of(body: &[u8]) -> Vec<String> {
    let v: serde_json::Value = serde_json::from_slice(body).expect("json body");
    v["messages"]
        .as_array()
        .expect("messages")
        .iter()
        .map(|m| m["content"].as_str().unwrap_or_default().to_string())
        .collect()
}

// ---- first-chunk timing ---------------------------------------------------------------------

fn ctx() -> vox_orchestrator_mcp::predict::PredictContext {
    build_context(&[TurnRef {
        id: "a1",
        role: "assistant",
        content: "The migration finished without errors.",
    }])
    .unwrap()
}

async fn dispatch_once(
    server: &MockServer,
) -> Result<vox_orchestrator_mcp::predict::dispatch::Dispatched, String> {
    let registry = local_registry();
    let privacy = cfg(&server.uri(), false);
    let context = ctx();
    dispatch(&DispatchRequest {
        kind: PredictKind::NextPrompt,
        context: &context,
        draft: None,
        registry: &registry,
        privacy: &privacy,
        deadline: Duration::from_secs(20),
        skip_local: false,
    })
    .await
    .map_err(|e| format!("{e:?}"))
}

#[tokio::test]
async fn first_chunk_is_the_delay_before_the_first_content_and_never_more_than_the_total() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/v1/chat/completions"))
        .respond_with(ok_stream(&["hello"]).set_delay(Duration::from_millis(200)))
        .mount(&server)
        .await;
    let started = Instant::now();
    let out = dispatch_once(&server).await.expect("dispatched");
    let total = u32::try_from(started.elapsed().as_millis()).unwrap();
    let first = out.first_chunk_ms.expect("a first chunk was seen");
    assert!(
        first >= 150,
        "first chunk {first} ms is under the 200 ms delay"
    );
    assert!(
        first <= total,
        "first chunk {first} ms exceeds the total {total} ms"
    );
}

#[tokio::test]
async fn a_response_with_no_content_has_no_first_chunk() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/v1/chat/completions"))
        .respond_with(ok_stream(&[]))
        .mount(&server)
        .await;
    let out = dispatch_once(&server).await.expect("dispatched");
    assert_eq!(out.text, "");
    assert_eq!(out.first_chunk_ms, None);
}

// ---- the benchmark --------------------------------------------------------------------------

#[tokio::test]
async fn two_cells_of_warmup_plus_samples_one_with_a_stable_prefix_one_with_fresh_prefixes() {
    let server = model_server().await;
    let m = run_self_benchmark(&cfg(&server.uri(), false), &local_registry(), &policy())
        .await
        .expect("benchmark succeeds");
    assert_eq!(m.n as usize, SAMPLES);

    let bodies = completion_bodies(&server).await;
    let per_cell = WARMUP + SAMPLES;
    assert_eq!(bodies.len(), 2 * per_cell);
    let (live, turn_end) = bodies.split_at(per_cell);

    let live: Vec<Vec<String>> = live.iter().map(|b| messages_of(b)).collect();
    for m in &live {
        assert_eq!(
            (m[0].as_str(), m[1].as_str()),
            (live[0][0].as_str(), live[0][1].as_str())
        );
    }
    let drafts: std::collections::BTreeSet<&str> = live.iter().map(|m| m[2].as_str()).collect();
    assert!(
        drafts.len() >= 2,
        "the draft must change between live requests"
    );

    let turn_end: Vec<Vec<String>> = turn_end.iter().map(|b| messages_of(b)).collect();
    let contexts: std::collections::BTreeSet<&str> =
        turn_end.iter().map(|m| m[1].as_str()).collect();
    assert_eq!(
        contexts.len(),
        per_cell,
        "every turn-end context starts with a fresh marker"
    );
    let instructions: std::collections::BTreeSet<&str> =
        turn_end.iter().map(|m| m[2].as_str()).collect();
    assert_eq!(instructions.len(), 1);
    assert_ne!(live[0][2], turn_end[0][2], "the cells ask different kinds");
}

#[tokio::test]
async fn the_request_shape_is_the_engines_own_at_the_context_cap() {
    let server = model_server().await;
    run_self_benchmark(&cfg(&server.uri(), false), &local_registry(), &policy())
        .await
        .unwrap();
    for body in completion_bodies(&server).await {
        let m = messages_of(&body);
        assert_eq!(m.len(), 3);
        let context = m[1]
            .strip_prefix("The assistant's last message:\n")
            .expect("engine layout");
        assert!(
            context.chars().count() >= 1200,
            "worst-case shape: {}",
            context.len()
        );
        assert!(context.chars().count() <= 1500);
    }
}

#[tokio::test]
#[serial]
async fn nothing_but_the_synthetic_corpus_is_ever_sent() {
    const CANARY: &str = "canary-session-history-7f3a91c2";
    const SECRET: &str = "sk-canary-process-secret-0000000000";
    let _env = EnvGuard::set(&[
        ("VOX_PREDICT_BENCH_CANARY", CANARY),
        ("OPENAI_API_KEY", SECRET),
    ]);
    let server = model_server().await;
    run_self_benchmark(&cfg(&server.uri(), false), &local_registry(), &policy())
        .await
        .unwrap();
    let all: Vec<u8> = completion_bodies(&server).await.concat();
    let text = String::from_utf8_lossy(&all);
    // Positive control: the search sees the bodies (the corpus is in them).
    assert!(
        text.contains("assistant's last message"),
        "the search is blind"
    );
    for needle in [CANARY, SECRET, "canary"] {
        assert!(!text.contains(needle), "{needle} reached the wire");
    }
}

#[tokio::test]
async fn a_non_loopback_endpoint_is_refused_before_anything_is_sent() {
    let server = model_server().await;
    let err = run_self_benchmark(
        &cfg("http://192.0.2.1:9", false),
        &local_registry(),
        &policy(),
    )
    .await
    .unwrap_err();
    assert_eq!(err, BenchError::Route(RouteRefusal::NotLoopback));
    assert!(server.received_requests().await.unwrap().is_empty());
}

#[tokio::test]
async fn a_model_list_without_the_pinned_model_is_refused_with_no_completion_request() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/v1/chat/completions"))
        .respond_with(ok_stream(&["fine"]))
        .mount(&server)
        .await;
    mount_models(&server, 200, &["some-other-model"]).await;
    let err = run_self_benchmark(&cfg(&server.uri(), false), &local_registry(), &policy())
        .await
        .unwrap_err();
    assert_eq!(err, BenchError::Model(ModelCheck::Mismatch));
    assert!(completion_bodies(&server).await.is_empty());
}

#[tokio::test]
async fn an_unreadable_model_list_is_refused_with_no_completion_request() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/v1/chat/completions"))
        .respond_with(ok_stream(&["fine"]))
        .mount(&server)
        .await;
    mount_models(&server, 500, &[]).await;
    let err = run_self_benchmark(&cfg(&server.uri(), false), &local_registry(), &policy())
        .await
        .unwrap_err();
    assert_eq!(err, BenchError::Model(ModelCheck::Unverified));
    assert!(completion_bodies(&server).await.is_empty());
}

/// Streams a reply, except that request number `fail_at` (0-based) is a server error.
struct FailAt {
    seen: AtomicUsize,
    fail_at: usize,
}

impl Respond for FailAt {
    fn respond(&self, _: &Request) -> ResponseTemplate {
        if self.seen.fetch_add(1, Ordering::SeqCst) == self.fail_at {
            ResponseTemplate::new(500)
        } else {
            ok_stream(&["fine"])
        }
    }
}

async fn failing_server(fail_at: usize) -> MockServer {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/v1/chat/completions"))
        .respond_with(FailAt {
            seen: AtomicUsize::new(0),
            fail_at,
        })
        .mount(&server)
        .await;
    mount_models(&server, 200, &["qwen3.5-0.8b"]).await;
    server
}

#[tokio::test]
async fn one_failed_request_anywhere_fails_the_whole_run_instead_of_a_partial_result() {
    // A warmup, a live sample and a turn-end sample: every position is covered.
    for fail_at in [0, 3, 7] {
        let server = failing_server(fail_at).await;
        let got =
            run_self_benchmark(&cfg(&server.uri(), false), &local_registry(), &policy()).await;
        assert!(
            got.is_err(),
            "a failure at request {fail_at} was ignored: {got:?}"
        );
    }
    // Control: with no failure the same setup succeeds.
    let server = failing_server(usize::MAX).await;
    assert!(
        run_self_benchmark(&cfg(&server.uri(), false), &local_registry(), &policy())
            .await
            .is_ok()
    );
}

#[tokio::test]
async fn a_response_without_a_first_chunk_fails_the_run() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/v1/chat/completions"))
        .respond_with(ok_stream(&[]))
        .mount(&server)
        .await;
    mount_models(&server, 200, &["qwen3.5-0.8b"]).await;
    let got = run_self_benchmark(&cfg(&server.uri(), false), &local_registry(), &policy()).await;
    assert!(got.is_err(), "{got:?}");
}

// ---- never the cloud ------------------------------------------------------------------------

struct EnvGuard(Vec<(&'static str, Option<String>)>);

impl EnvGuard {
    fn set(vars: &[(&'static str, &str)]) -> Self {
        let prior = vars
            .iter()
            .map(|(k, _)| (*k, std::env::var(k).ok()))
            .collect();
        for (k, v) in vars {
            // SAFETY: every test that mutates env is #[serial].
            unsafe { std::env::set_var(k, v) };
        }
        vox_config::snapshot::bump(&vars.iter().map(|(k, _)| *k).collect::<Vec<_>>());
        Self(prior)
    }
}

impl Drop for EnvGuard {
    fn drop(&mut self) {
        for (k, v) in &self.0 {
            // SAFETY: as in `set`.
            unsafe {
                match v {
                    Some(v) => std::env::set_var(k, v),
                    None => std::env::remove_var(k),
                }
            }
        }
        vox_config::snapshot::bump(&self.0.iter().map(|(k, _)| *k).collect::<Vec<_>>());
    }
}

struct CloudKey;
impl CloudKey {
    fn present() -> Self {
        vox_orchestrator::models::key_guard::set_test_key_availability(Some(vec![
            ProviderType::OpenRouter,
        ]));
        Self
    }
}
impl Drop for CloudKey {
    fn drop(&mut self) {
        vox_orchestrator::models::key_guard::set_test_key_availability(None);
    }
}

fn cloud_spec() -> ModelSpec {
    ModelSpec {
        id: "test/cloud-mini".into(),
        canonical_slug: "test/cloud-mini".into(),
        provider: "openrouter".into(),
        provider_type: ProviderType::OpenRouter,
        max_tokens: 4096,
        cost_per_1k: 0.001,
        cost_per_1k_input: 0.001,
        cost_per_1k_output: 0.001,
        is_free: false,
        observed_cost_per_1k: None,
        strengths: vec![vox_orchestrator::models::generated::StrengthTag::Generalist],
        capabilities: Default::default(),
        cache_creation_cost_per_1k: 0.0,
        cache_read_cost_per_1k: 0.0,
        supports_prompt_caching: false,
        pricing_source: PricingSource::UserConfig,
        supported_parameters: vec![],
    }
}

#[tokio::test]
#[serial]
async fn with_the_cloud_flag_on_a_failing_local_model_still_never_reaches_a_cloud_route() {
    let cloud = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/api/v1/chat/completions"))
        .respond_with(ok_stream(&["cloud"]))
        .mount(&cloud)
        .await;
    Mock::given(method("POST"))
        .and(path("/chat/completions"))
        .respond_with(ok_stream(&["cloud"]))
        .mount(&cloud)
        .await;
    let _env = EnvGuard::set(&[
        ("OPENROUTER_API_KEY", "canary-openrouter-key-0000"),
        ("OPENROUTER_BASE_URL", &cloud.uri()),
        ("VOX_CLOUD_FALLBACK_POLICY", "auto"),
    ]);
    let _key = CloudKey::present();
    let mut registry: ModelRegistry = local_registry();
    registry.register(cloud_spec());

    // The live cell (warmup + samples) succeeds locally; the turn-end cell then fails locally,
    // which is exactly where a cloud fallback for `next_prompt` would otherwise be granted.
    let local = failing_after(WARMUP + SAMPLES).await;
    let got = run_self_benchmark(&cfg(&local.uri(), true), &registry, &policy()).await;
    assert!(got.is_err(), "{got:?}");
    assert!(
        cloud.received_requests().await.unwrap().is_empty(),
        "the benchmark reached a cloud route"
    );
    // Control: the local model did receive the live cell and the first turn-end request.
    assert_eq!(completion_bodies(&local).await.len(), WARMUP + SAMPLES + 1);
}

/// Serves the first `ok` completions, then answers every later one with a server error.
struct OkThenFail {
    seen: AtomicUsize,
    ok: usize,
}

impl Respond for OkThenFail {
    fn respond(&self, _: &Request) -> ResponseTemplate {
        if self.seen.fetch_add(1, Ordering::SeqCst) < self.ok {
            ok_stream(&["fine"])
        } else {
            ResponseTemplate::new(500)
        }
    }
}

async fn failing_after(ok: usize) -> MockServer {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/v1/chat/completions"))
        .respond_with(OkThenFail {
            seen: AtomicUsize::new(0),
            ok,
        })
        .mount(&server)
        .await;
    mount_models(&server, 200, &["qwen3.5-0.8b"]).await;
    server
}
