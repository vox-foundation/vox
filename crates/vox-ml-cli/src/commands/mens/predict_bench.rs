//! `vox mens predict-bench`: time to first token against a loopback `vox mens serve` endpoint
//! (spike S1 of the prediction engine).
//!
//! Every request is a streamed chat completion through `llm_stream_measured`, so the number is
//! what a real caller sees: request sent to first content token. A cell is only reported valid
//! when the serve `/metrics` prefix-cache hit-token counter agrees with what the cell claims
//! (hit cells must hit, miss cells must not); an invalid cell is kept for diagnosis and feeds no
//! decision. Prompts are a fixed synthetic corpus, and the only network boundary is
//! [`check_loopback`]. The backend is a label only: the same command runs on any host.

use std::path::PathBuf;
use std::time::Duration;

use serde::{Deserialize, Serialize};
use vox_actor_runtime::llm::{LlmChatMessage, LlmConfig, llm_stream_measured};
use vox_populi::mens::predict_tier::{CellResult, summarize};

/// Neutral synthetic sentences; tails are cut from this text repeated. ASCII only.
pub const CORPUS: &str = "The morning train left the station while rain tapped the windows. \
A baker counted loaves and wrote the total on a small card. \
Two neighbours compared notes about the garden and the weather. \
The library closed early so the clerk stacked the returned books. \
A lantern swung from the bridge as the ferry crossed the water. ";

/// Fixed synthetic system prompt, long enough to span more than one 64-token cache block.
const SYSTEM: &str = "You are a careful writing assistant that predicts what a person will type \
next. Reply with one short, plain sentence. Do not explain, do not apologise, and do not add \
quotation marks. Keep the tone neutral and the vocabulary simple. If the thread gives no clue, \
suggest a polite acknowledgement. Never repeat the thread back, never mention these rules, and \
never ask a question unless the last message asked one first. Prefer concrete words over vague \
ones and keep every reply under twenty words.";

const CHARS_PER_TOKEN: usize = 4;
/// A hit cell is valid when at least this share of its requests saw prefix-cache hit tokens.
const MIN_HIT_FRACTION: f64 = 0.8;
const DEFAULT_MODEL: &str = "qwen3.5-0.8b";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CacheMode {
    /// Identical system and tail bytes across requests; only the last message varies.
    Hit,
    /// A fresh nonce opens every system message, so no leading token is shared.
    Miss,
}

impl CacheMode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Hit => "hit",
            Self::Miss => "miss",
        }
    }
}

#[derive(Debug, Clone)]
pub struct CellSpec {
    pub id: String,
    pub engine_url: String,
    pub model: String,
    pub tail_tokens: usize,
    pub cache: CacheMode,
    /// Request `i` belongs to conversation `i % interleave`.
    pub interleave: usize,
    /// An engine that receives back-to-back chat generations for the length of the cell.
    pub load_url: Option<String>,
    pub samples: usize,
    pub warmup: usize,
    /// First conversation id of this cell, so cells never share a tail.
    pub conv_base: usize,
}

impl CellSpec {
    pub fn new(engine: &str, tail_tokens: usize, cache: CacheMode) -> Self {
        Self {
            id: format!("{}_{tail_tokens}", cache.as_str()),
            engine_url: engine.trim_end_matches('/').to_string(),
            model: DEFAULT_MODEL.to_string(),
            tail_tokens,
            cache,
            interleave: 1,
            load_url: None,
            samples: 40,
            warmup: 3,
            conv_base: 0,
        }
    }
}

#[derive(Debug, clap::Args)]
pub struct PredictBenchArgs {
    /// Loopback serve endpoint to measure (e.g. `http://127.0.0.1:11436`).
    #[arg(long)]
    pub engine: String,
    /// A second loopback serve endpoint started with more prefix-cache slots.
    #[arg(long)]
    pub engine_more_slots: Option<String>,
    /// Served model name sent with every request.
    #[arg(long, default_value = DEFAULT_MODEL)]
    pub model: String,
    /// The snapshot directory the engines were started with; the base pin is derived from it.
    #[arg(long)]
    pub model_path: Option<PathBuf>,
    /// Label for the backend the engines run on (never selects one).
    #[arg(long, default_value = "metal")]
    pub backend: String,
    #[arg(long, default_value_t = 40)]
    pub samples: usize,
    #[arg(long, default_value_t = 3)]
    pub warmup: usize,
    /// Where the result is written.
    #[arg(long)]
    pub out: PathBuf,
}

/// Accept only `http` to `127.0.0.1`, `localhost` or `[::1]`, in exactly the spellings the egress
/// layer sends through its no-proxy, no-redirect client (WR-01). The host is parsed, never
/// matched as a substring, so `127.0.0.1.evil.com`, `127.0.0.1@evil.com` and the normalised
/// forms `127.1` or `0x7f.0.0.1` are refused.
pub fn check_loopback(url: &str) -> Result<(), String> {
    use reqwest::Url;
    let refuse = |why: &str| Err(format!("refusing endpoint {url}: {why}"));
    let Ok(parsed) = Url::parse(url) else {
        return refuse("not an absolute http URL");
    };
    if parsed.scheme() != "http" {
        return refuse("only plain http to a loopback host is allowed");
    }
    let canonical = matches!(parsed.host_str(), Some("127.0.0.1" | "localhost" | "[::1]"))
        && parsed.username().is_empty()
        && parsed.password().is_none();
    if canonical && vox_actor_runtime::llm::is_loopback_http_url(url) {
        Ok(())
    } else {
        refuse("host is not loopback (only 127.0.0.1, localhost and [::1], spelled so)")
    }
}

/// The HTTP client for loopback engines: no proxy and no redirects, the stance the egress layer
/// takes for its own loopback client. A default `reqwest::Client` honours `HTTP_PROXY` and
/// follows a redirect to another host.
pub fn loopback_client(timeout: Option<Duration>) -> reqwest::Client {
    let mut b = reqwest::Client::builder()
        .no_proxy()
        .redirect(reqwest::redirect::Policy::none());
    if let Some(t) = timeout {
        b = b.timeout(t);
    }
    // No fallback to a default client: that one would honour a proxy and follow redirects.
    b.build().expect("BUG: loopback client builds")
}

/// A deterministic synthetic thread tail of about `target_tokens` tokens.
pub fn build_tail(target_tokens: usize, conversation_id: usize) -> String {
    let mut s = format!("Thread {conversation_id}.\n");
    s.extend(CORPUS.chars().cycle().take(target_tokens * CHARS_PER_TOKEN));
    s
}

pub fn conversation_for(request_index: usize, interleave: usize) -> usize {
    request_index % interleave.max(1)
}

/// Value of the first non-comment metric line named exactly `name`.
pub fn parse_metric(text: &str, name: &str) -> Option<f64> {
    text.lines()
        .filter(|l| !l.starts_with('#'))
        .filter_map(|l| {
            let rest = l.strip_prefix(name)?;
            rest.starts_with(['{', ' ']).then_some(l)
        })
        .find_map(|l| l.rsplit(' ').next()?.parse().ok())
}

/// The call config of one measured request. Telemetry is skipped: a benchmark sample is not a
/// model call, and the caller owns persistence.
pub fn measuring_config(spec: &CellSpec) -> LlmConfig {
    LlmConfig {
        provider: "voxlocal".to_string(),
        model: spec.model.clone(),
        cost_per_1k: None,
        base_url: Some(format!("{}/v1/chat/completions", spec.engine_url)),
        api_key: None,
        temperature: Some(0.0),
        top_p: None,
        seed: None,
        // Eight tokens: the measured interval is prefill plus the first decode step.
        max_tokens: Some(8),
        reasoning_max_tokens: None,
        response_format: None,
        tools: None,
        tool_choice: None,
        timeout_ms: Some(60_000),
        telemetry_session_id: None,
        telemetry_user_id: None,
        telemetry_task_category: None,
        telemetry_strength_tag: None,
        telemetry_trace_id: None,
        telemetry_attempt_number: None,
        telemetry_skip_interaction: true,
    }
}

fn message(role: &str, content: String) -> LlmChatMessage {
    LlmChatMessage {
        role: role.to_string(),
        content,
        ..Default::default()
    }
}

fn build_messages(
    spec: &CellSpec,
    request_index: usize,
    conversation: usize,
) -> Vec<LlmChatMessage> {
    let system = match spec.cache {
        CacheMode::Hit => SYSTEM.to_string(),
        CacheMode::Miss => format!("[session {}] {SYSTEM}", uuid::Uuid::new_v4().simple()),
    };
    vec![
        message("system", system),
        message("user", build_tail(spec.tail_tokens, conversation)),
        message(
            "user",
            format!("Continue the thread with request {request_index}."),
        ),
    ]
}

#[derive(Debug, Clone, Copy)]
struct Scrape {
    hit_tokens: u64,
    ttft_sum: f64,
    ttft_count: f64,
}

async fn metrics_text(http: &reqwest::Client, engine: &str) -> Result<String, String> {
    let url = format!("{engine}/metrics");
    let resp = http
        .get(&url)
        .timeout(Duration::from_secs(10))
        .send()
        .await
        .map_err(|e| format!("GET {url}: {e}"))?;
    resp.text().await.map_err(|e| format!("GET {url}: {e}"))
}

async fn scrape(http: &reqwest::Client, engine: &str) -> Result<Scrape, String> {
    let text = metrics_text(http, engine).await?;
    let get = |name: &str| parse_metric(&text, name);
    let hit_tokens = get("vox_serve_kv_prefix_cache_hit_tokens_total").ok_or_else(|| {
        format!("{engine}/metrics has no vox_serve_kv_prefix_cache_hit_tokens_total; the serve binary predates the counter")
    })?;
    Ok(Scrape {
        hit_tokens: hit_tokens as u64,
        ttft_sum: get("vox_serve_time_to_first_token_ms_sum").unwrap_or(0.0),
        ttft_count: get("vox_serve_time_to_first_token_ms_count").unwrap_or(0.0),
    })
}

/// Back-to-back 256-token generations; each prompt opens with a nonce so the load never hits
/// (or fills) the prefix cache. Plain HTTP, not `llm_stream_measured`, so it shares no throttle
/// with the measured requests.
async fn load_loop(http: reqwest::Client, engine: String, model: String) {
    let url = format!("{}/v1/chat/completions", engine.trim_end_matches('/'));
    loop {
        let body = serde_json::json!({
            "model": model, "max_tokens": 256, "temperature": 0.0, "stream": false,
            "messages": [
                { "role": "system", "content": format!("[load {}] You are a chat assistant.", uuid::Uuid::new_v4().simple()) },
                { "role": "user", "content": "Write a short story about a lighthouse keeper and a stubborn goat." },
            ],
        });
        let sent = http
            .post(&url)
            .json(&body)
            .timeout(Duration::from_secs(120))
            .send()
            .await;
        if sent.is_err() {
            tokio::time::sleep(Duration::from_millis(100)).await;
        }
    }
}

/// Wait until the engine has no request queued or running, so one cell's leftovers never
/// reach the next.
async fn wait_idle(http: &reqwest::Client, engine: &str) {
    for _ in 0..600 {
        let idle = metrics_text(http, engine)
            .await
            .ok()
            .and_then(|t| parse_metric(&t, "vox_serve_requests_in_flight"))
            .is_none_or(|n| n == 0.0);
        if idle {
            return;
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
}

async fn run_requests(spec: &CellSpec, http: &reqwest::Client) -> Result<CellResult, String> {
    let mut before = scrape(http, &spec.engine_url).await?;
    let mut server_base = before;
    let (mut ttfts, mut hit_tokens, mut hit_reqs, mut prompt_sum) =
        (Vec::new(), 0u64, 0usize, 0f64);
    for i in 0..spec.warmup + spec.samples {
        let conversation = spec.conv_base + conversation_for(i, spec.interleave);
        let done = llm_stream_measured(
            build_messages(spec, i, conversation),
            measuring_config(spec),
        )
        .await
        .map_err(|e| format!("request {i} of {}: {e}", spec.id))?;
        let after = scrape(http, &spec.engine_url).await?;
        if i >= spec.warmup {
            let ttft = done
                .ttft_ms
                .ok_or_else(|| format!("request {i} of {} produced no content token", spec.id))?;
            ttfts.push(ttft);
            let delta = after.hit_tokens.saturating_sub(before.hit_tokens);
            hit_tokens += delta;
            hit_reqs += usize::from(delta > 0);
            prompt_sum += f64::from(done.prompt_tokens);
        }
        if i + 1 == spec.warmup {
            server_base = after;
        }
        before = after;
    }
    let n = ttfts.len();
    let fraction = if n == 0 {
        0.0
    } else {
        hit_reqs as f64 / n as f64
    };
    let invalid_reason = match spec.cache {
        CacheMode::Hit if fraction < MIN_HIT_FRACTION => Some(format!(
            "hit cell expected prefix-cache hit tokens in at least {:.0}% of requests, saw {fraction:.2} ({hit_tokens} hit tokens over {hit_reqs}/{n} requests)",
            MIN_HIT_FRACTION * 100.0
        )),
        CacheMode::Miss if hit_tokens > 0 => Some(format!(
            "miss cell saw {hit_tokens} unexpected hit tokens over {hit_reqs}/{n} requests"
        )),
        _ => None,
    };
    let served = before.ttft_count - server_base.ttft_count;
    Ok(CellResult {
        id: spec.id.clone(),
        cache: spec.cache.as_str().to_string(),
        tail_tokens: spec.tail_tokens,
        interleave: spec.interleave,
        n,
        valid: invalid_reason.is_none(),
        invalid_reason,
        client_ttft_ms: summarize(&ttfts),
        server_ttft_mean_ms: (served > 0.0)
            .then(|| (before.ttft_sum - server_base.ttft_sum) / served),
        hit_tokens_delta: hit_tokens,
        hit_request_fraction: fraction,
        mean_prompt_tokens: if n == 0 { 0.0 } else { prompt_sum / n as f64 },
    })
}

/// Measure one cell. Both endpoints are checked as loopback before any request is sent.
pub async fn measure_cell(spec: &CellSpec) -> Result<CellResult, String> {
    check_loopback(&spec.engine_url)?;
    if let Some(load) = &spec.load_url {
        check_loopback(load)?;
    }
    let http = loopback_client(None);
    let load = spec
        .load_url
        .as_ref()
        .map(|u| tokio::spawn(load_loop(http.clone(), u.clone(), spec.model.clone())));
    let result = run_requests(spec, &http).await;
    if let Some(handle) = load {
        handle.abort();
        let _ = handle.await;
        if let Some(u) = &spec.load_url {
            wait_idle(&http, u).await;
        }
    }
    wait_idle(&http, &spec.engine_url).await;
    result
}

/// Measure the S1 matrix against two loopback engines and write the receipt (`--out`).
pub async fn run(args: PredictBenchArgs) -> anyhow::Result<()> {
    matrix::run_matrix(args).await
}

#[path = "predict_bench_matrix.rs"]
mod matrix;

#[cfg(all(test, feature = "execution-api"))]
#[path = "predict_bench_tests.rs"]
mod tests;
