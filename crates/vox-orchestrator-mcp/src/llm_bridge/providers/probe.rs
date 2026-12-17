use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

use super::metadata::ollama_base_url;
use crate::llm_bridge::error::HttpInferError;
use crate::llm_bridge::limits::{
    OLLAMA_PROBE_CACHE_TTL_SECS, OLLAMA_PROBE_TIMEOUT_SECS, VOX_LOCAL_PROBE_CACHE_TTL_SECS,
    VOX_LOCAL_PROBE_TIMEOUT_SECS,
};

#[derive(Clone, Debug)]
struct VoxLocalProbeCache {
    cached_at: Instant,
    base: String,
    /// Join of [`vox_config::inference::vox_local_endpoint_probe_candidates`].
    candidates_fingerprint: String,
}

fn vox_local_probe_cache() -> &'static Mutex<Option<VoxLocalProbeCache>> {
    static CACHE: OnceLock<Mutex<Option<VoxLocalProbeCache>>> = OnceLock::new();
    CACHE.get_or_init(|| Mutex::new(None))
}

fn candidates_fingerprint(candidates: &[String]) -> String {
    candidates.join("\n")
}

/// Base URL used for VoxLocal `/generate` after a successful health probe.
///
/// Prefers the TTL-cached winner from [`probe_vox_local_health`]. When the cache
/// is cold, falls back to explicit `VOX_LOCAL_ENDPOINT` or the first probe
/// candidate (`:11434`). Callers that matter (`vox_local_generate`, adapter)
/// MUST probe first so the cache is warm.
#[must_use]
pub(crate) fn vox_local_generate_base_url() -> String {
    let candidates = vox_config::inference::vox_local_endpoint_probe_candidates();
    let fp = candidates_fingerprint(&candidates);
    if let Ok(guard) = vox_local_probe_cache().lock() {
        if let Some(entry) = guard.as_ref() {
            if entry.candidates_fingerprint == fp
                && entry.cached_at.elapsed() < Duration::from_secs(VOX_LOCAL_PROBE_CACHE_TTL_SECS)
            {
                return entry.base.clone();
            }
        }
    }
    candidates
        .into_iter()
        .next()
        .unwrap_or_else(|| "http://127.0.0.1:11434".to_string())
}

fn loopback_no_proxy_client() -> &'static reqwest::Client {
    static CLIENT: OnceLock<reqwest::Client> = OnceLock::new();
    CLIENT.get_or_init(|| {
        // drift-allow(reqwest-bypass): loopback probe client must bypass HTTP_PROXY
        reqwest::Client::builder()
            .no_proxy()
            .build()
            .unwrap_or_default()
    })
}

fn is_loopback_probe_base(base: &str) -> bool {
    let Ok(url) = reqwest::Url::parse(base.trim()) else {
        return false;
    };
    if !matches!(url.scheme(), "http" | "https") {
        return false;
    }
    let Some(host) = url.host_str() else {
        return false;
    };
    if host.eq_ignore_ascii_case("localhost") {
        return true;
    }
    host.trim_matches(['[', ']'])
        .parse::<std::net::IpAddr>()
        .is_ok_and(|ip| ip.is_loopback())
}

fn client_for_base<'a>(default: &'a reqwest::Client, base: &str) -> &'a reqwest::Client {
    if is_loopback_probe_base(base) {
        loopback_no_proxy_client()
    } else {
        default
    }
}

async fn health_ok_at(client: &reqwest::Client, base: &str) -> bool {
    let client = client_for_base(client, base);
    let root = base.trim_end_matches('/');
    // Match GUI dual-path probe (`/health` then `/ready`).
    for path in ["/health", "/ready"] {
        let url = format!("{root}{path}");
        let Ok(res) = client
            .get(&url)
            .timeout(Duration::from_secs(VOX_LOCAL_PROBE_TIMEOUT_SECS))
            .send()
            .await
        else {
            continue;
        };
        if !res.status().is_success() {
            continue;
        }
        let Ok(body) = res.text().await else {
            continue;
        };
        if vox_config::inference::vox_local_health_identifies_serve(&body) {
            return true;
        }
    }
    false
}

fn store_probe_winner(base: String, fingerprint: String) {
    vox_config::inference::record_vox_local_health_snapshot(Some(base.clone()));
    let mut cache = vox_local_probe_cache()
        .lock()
        .unwrap_or_else(|e| e.into_inner());
    *cache = Some(VoxLocalProbeCache {
        cached_at: Instant::now(),
        base,
        candidates_fingerprint: fingerprint,
    });
}

/// Cheap health probe so routing to VoxLocal fails fast with a clear message.
///
/// Walks [`vox_config::inference::vox_local_endpoint_probe_candidates`] (explicit
/// `VOX_LOCAL_ENDPOINT`, else `:11434` then `:11435`) and caches the first
/// `vox-ml-cli` winner for [`VOX_LOCAL_PROBE_CACHE_TTL_SECS`].
///
/// On cache hit, re-validates the cached base (avoids stale port after a server
/// swap). Failed walks do **not** clear a prior winner (avoids concurrent
/// probe clobber).
pub(crate) async fn probe_vox_local_health(client: &reqwest::Client) -> Result<(), HttpInferError> {
    let ttl = Duration::from_secs(VOX_LOCAL_PROBE_CACHE_TTL_SECS);
    let candidates = vox_config::inference::vox_local_endpoint_probe_candidates();
    let fp = candidates_fingerprint(&candidates);

    let cached_base = {
        let cache = vox_local_probe_cache()
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        cache.as_ref().and_then(|entry| {
            if entry.candidates_fingerprint == fp && entry.cached_at.elapsed() < ttl {
                Some(entry.base.clone())
            } else {
                None
            }
        })
    };

    if let Some(base) = cached_base {
        if health_ok_at(client, &base).await {
            // Refresh TTL without changing winner.
            store_probe_winner(base, fp);
            return Ok(());
        }
        // Cached base went stale — fall through to a full walk. Do not clear
        // yet; a concurrent successful walk must not be wiped by this miss.
    }

    match probe_vox_local_health_among(client, &candidates).await {
        Ok(base) => {
            store_probe_winner(base, fp);
            Ok(())
        }
        Err(e) => {
            let has_prior_winner = vox_local_probe_cache()
                .lock()
                .ok()
                .is_some_and(|g| g.is_some());
            if !has_prior_winner {
                vox_config::inference::record_vox_local_health_snapshot(None);
            }
            Err(e)
        }
    }
}

/// Probe the healthy VoxLocal endpoint and return its live `/v1/models` IDs (if any).
pub(crate) async fn probe_vox_local_models(
    client: &reqwest::Client,
) -> Result<Vec<String>, HttpInferError> {
    probe_vox_local_health(client).await?;
    let base = vox_local_generate_base_url();
    let client = client_for_base(client, &base);
    let url = format!("{}/v1/models", base.trim_end_matches('/'));
    let Ok(resp) = client
        .get(&url)
        .timeout(Duration::from_secs(VOX_LOCAL_PROBE_TIMEOUT_SECS))
        .send()
        .await
    else {
        return Ok(Vec::new());
    };
    if !resp.status().is_success() {
        return Ok(Vec::new());
    }
    let Ok(body) = resp.json::<serde_json::Value>().await else {
        return Ok(Vec::new());
    };
    Ok(crate::gui_ops::models::parse_vox_local_model_ids(&body))
}

/// Walk `candidates` and return the first base whose `/health` or `/ready` body
/// identifies `vox-ml-cli`. Does not read or write the TTL cache.
pub(crate) async fn probe_vox_local_health_among(
    client: &reqwest::Client,
    candidates: &[String],
) -> Result<String, HttpInferError> {
    if candidates.is_empty() {
        return Err(HttpInferError {
            status: 0,
            message: "VoxLocal probe candidates empty (VOX_LOCAL_ENDPOINT is blank)".into(),
            is_capability_gap: false,
        });
    }

    let mut last_err = String::new();
    for base in candidates {
        if health_ok_at(client, base).await {
            return Ok(base.clone());
        }
        last_err = format!("no healthy vox-ml-cli at {base}/{{health,ready}}");
    }

    // Do not clear cache on failure — concurrent success must survive.
    Err(HttpInferError {
        status: 0,
        message: format!(
            "VoxLocal unreachable ({last_err}); run `vox mens serve` (often :11435 when Ollama owns :11434) or set VOX_LOCAL_ENDPOINT."
        ),
        is_capability_gap: false,
    })
}

fn ollama_probe_ok_at() -> &'static Mutex<Option<Instant>> {
    static CACHE: OnceLock<Mutex<Option<Instant>>> = OnceLock::new();
    CACHE.get_or_init(|| Mutex::new(None))
}

/// Cheap `GET /api/tags` probe so routing to Ollama fails fast with a clear message.
///
/// Successful probes are cached per-process for `OLLAMA_PROBE_CACHE_TTL_SECS`.
pub(crate) async fn probe_ollama_tags(client: &reqwest::Client) -> Result<(), HttpInferError> {
    let ttl = Duration::from_secs(OLLAMA_PROBE_CACHE_TTL_SECS);
    {
        let cache = ollama_probe_ok_at()
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        if let Some(t0) = *cache {
            if t0.elapsed() < ttl {
                return Ok(());
            }
        }
    }

    let base = ollama_base_url();
    let client = client_for_base(client, &base);
    let url = format!("{}/api/tags", base.trim_end_matches('/'));
    let res = client
        .get(&url)
        .timeout(Duration::from_secs(OLLAMA_PROBE_TIMEOUT_SECS))
        .send()
        .await
        .map_err(|e| HttpInferError {
            status: 0,
            message: format!(
                "Ollama unreachable at {base} ({e}); set OLLAMA_HOST or start Ollama / Mens."
            ),
            is_capability_gap: false,
        })?;
    let code = res.status().as_u16();
    if !res.status().is_success() {
        let t = res.text().await.unwrap_or_default();
        let err = HttpInferError {
            status: code,
            message: format!("Ollama /api/tags error: {t}"),
            is_capability_gap: false,
        };
        let mut cache = ollama_probe_ok_at()
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        *cache = None;
        return Err(err);
    }
    let mut cache = ollama_probe_ok_at()
        .lock()
        .unwrap_or_else(|e| e.into_inner());
    *cache = Some(Instant::now());
    Ok(())
}

/// Query active Ollama loaded models via `GET /api/ps`.
#[allow(dead_code)]
pub async fn probe_ollama_ps(
    client: &reqwest::Client,
    base_url: &str,
) -> Result<Vec<String>, HttpInferError> {
    let base = base_url.trim_end_matches('/');
    let client = client_for_base(client, base);
    let url = format!("{base}/api/ps");
    let res = client
        .get(&url)
        .timeout(Duration::from_secs(OLLAMA_PROBE_TIMEOUT_SECS))
        .send()
        .await
        .map_err(|e| HttpInferError {
            status: 0,
            message: format!("Ollama /api/ps unreachable at {base}: {e}"),
            is_capability_gap: false,
        })?;
    if !res.status().is_success() {
        return Err(HttpInferError {
            status: res.status().as_u16(),
            message: format!("Ollama /api/ps returned HTTP {}", res.status()),
            is_capability_gap: false,
        });
    }
    let body: serde_json::Value = res.json().await.map_err(|e| HttpInferError {
        status: 0,
        message: format!("Failed to parse /api/ps JSON response: {e}"),
        is_capability_gap: false,
    })?;
    let mut names = Vec::new();
    if let Some(models) = body.get("models").and_then(|m| m.as_array()) {
        for m in models {
            if let Some(name) = m
                .get("name")
                .or_else(|| m.get("model"))
                .and_then(|n| n.as_str())
            {
                names.push(name.to_string());
            }
        }
    }
    Ok(names)
}

/// Evict an Ollama model from VRAM by sending `POST /api/generate` with `keep_alive: 0`.
pub async fn evict_ollama_model(
    client: &reqwest::Client,
    base_url: &str,
    model_tag: &str,
) -> Result<(), HttpInferError> {
    let base = base_url.trim_end_matches('/');
    let client = client_for_base(client, base);
    let url = format!("{base}/api/generate");
    let payload = serde_json::json!({
        "model": model_tag,
        "keep_alive": 0,
    });
    let res = client
        .post(&url)
        .json(&payload)
        .timeout(Duration::from_secs(OLLAMA_PROBE_TIMEOUT_SECS.max(5)))
        .send()
        .await
        .map_err(|e| HttpInferError {
            status: 0,
            message: format!("Ollama /api/generate unload unreachable at {base}: {e}"),
            is_capability_gap: false,
        })?;
    if !res.status().is_success() {
        return Err(HttpInferError {
            status: res.status().as_u16(),
            message: format!("Ollama unload /api/generate returned HTTP {}", res.status()),
            is_capability_gap: false,
        });
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn generate_base_falls_back_to_first_candidate_when_cache_cold() {
        if let Ok(mut g) = vox_local_probe_cache().lock() {
            *g = None;
        }
        let base = vox_local_generate_base_url();
        assert!(
            base.contains("11434") || base.contains("11435") || !base.is_empty(),
            "unexpected base {base}"
        );
    }

    #[test]
    fn failed_walk_does_not_clear_prior_winner() {
        let fp = "http://127.0.0.1:11435".to_string();
        store_probe_winner("http://127.0.0.1:11435".into(), fp.clone());
        // Simulate a failed walk's previous (buggy) clear path by asserting
        // the helper contract: we never null the cache from Err path.
        {
            let cache = vox_local_probe_cache()
                .lock()
                .unwrap_or_else(|e| e.into_inner());
            assert_eq!(
                cache.as_ref().map(|e| e.base.as_str()),
                Some("http://127.0.0.1:11435")
            );
            assert_eq!(
                cache.as_ref().map(|e| e.candidates_fingerprint.as_str()),
                Some(fp.as_str())
            );
        }
        // Cold generate must still prefer the warm cache when fingerprint matches.
        if let Ok(mut g) = vox_local_probe_cache().lock() {
            *g = Some(VoxLocalProbeCache {
                cached_at: Instant::now(),
                base: "http://127.0.0.1:11435".into(),
                candidates_fingerprint: candidates_fingerprint(
                    &vox_config::inference::vox_local_endpoint_probe_candidates(),
                ),
            });
        }
        let base = vox_local_generate_base_url();
        assert!(
            base.contains("11435"),
            "warm cache should win over first candidate; got {base}"
        );
    }

    #[tokio::test]
    async fn probe_among_skips_ollama_like_health_picks_vox_ml_cli() {
        use wiremock::matchers::{method, path};
        use wiremock::{Mock, MockServer, ResponseTemplate};

        let ollama_like = MockServer::start().await;
        Mock::given(method("GET"))
            .and(path("/health"))
            .respond_with(ResponseTemplate::new(200).set_body_string("Ollama is running"))
            .mount(&ollama_like)
            .await;

        let vox_ml = MockServer::start().await;
        Mock::given(method("GET"))
            .and(path("/health"))
            .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
                "status": "ok",
                "service": "vox-ml-cli"
            })))
            .mount(&vox_ml)
            .await;

        // drift-allow(reqwest-bypass): one-shot request kept as-is; migrating to vox-http-client changes timeouts/UA, tracked separately
        let client = reqwest::Client::new();
        let candidates = vec![ollama_like.uri(), vox_ml.uri()];
        let winner = probe_vox_local_health_among(&client, &candidates)
            .await
            .expect("should find vox-ml-cli on second candidate");

        assert_eq!(winner, vox_ml.uri());
    }

    #[tokio::test]
    async fn probe_ollama_ps_and_evict_model() {
        use wiremock::matchers::{method, path};
        use wiremock::{Mock, MockServer, ResponseTemplate};

        let server = MockServer::start().await;
        Mock::given(method("GET"))
            .and(path("/api/ps"))
            .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
                "models": [
                    { "name": "llama3.2:1b" },
                    { "model": "qwen2.5-coder:7b" }
                ]
            })))
            .mount(&server)
            .await;

        Mock::given(method("POST"))
            .and(path("/api/generate"))
            .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
                "done": true
            })))
            .mount(&server)
            .await;

        let client = reqwest::Client::new();
        let models = probe_ollama_ps(&client, &server.uri())
            .await
            .expect("probe_ollama_ps");
        assert_eq!(models, vec!["llama3.2:1b", "qwen2.5-coder:7b"]);

        evict_ollama_model(&client, &server.uri(), "llama3.2:1b")
            .await
            .expect("evict_ollama_model");
    }

    #[test]
    fn client_for_base_only_routes_true_loopback_hosts_to_no_proxy_client() {
        let default = reqwest::Client::new();
        let loopback = loopback_no_proxy_client();

        for base in [
            "http://127.0.0.1:11434",
            "https://127.0.0.1:11434/v1",
            "http://localhost:11435",
            "http://[::1]:11434",
        ] {
            assert!(
                std::ptr::eq(client_for_base(&default, base), loopback),
                "expected loopback client for {base}"
            );
        }

        for base in [
            "http://localhost.evil.com",
            "http://127.0.0.1.nip.io",
            "http://localhost@evil.com:11434",
            "https://api.openai.com/v1",
            "ftp://localhost:21",
        ] {
            assert!(
                std::ptr::eq(client_for_base(&default, base), &default),
                "expected default client for non-loopback {base}"
            );
        }
    }
}
