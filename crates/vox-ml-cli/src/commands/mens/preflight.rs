//! B8.1 — Pre-flight readiness check from the data-sufficiency spike report.
//!
//! Reads `mens/data-sufficiency-spike-b2_5.json` (or an override path) and
//! determines which spokes are ready to train and which are blocked.

use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::Path;
use tracing::warn;

/// Readiness data for a single training spoke, as recorded in the B2.5
/// data-sufficiency spike report.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SpokeReadiness {
    /// Estimated training row count.
    pub rows: usize,
    /// Diversity score (0.0–1.0, higher is better).
    pub diversity: f64,
    /// Either `"PROCEED"` or `"BLOCKED"` (from `decision` field in JSON).
    pub status: String,
}

/// Top-level structure of `mens/data-sufficiency-spike-b2_5.json`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DataSufficiencySpike {
    /// Per-spoke readiness keyed by spoke name.
    pub spokes: HashMap<String, SpokeReadiness>,
    /// Whether cloud spend has been authorised by a human (gate flag).
    pub cloud_spend_authorized: bool,
}

/// The result of running `pre_flight_check`.
#[derive(Debug, Clone)]
pub struct PreFlightResult {
    pub ready: Vec<String>,
    pub blocked: Vec<String>,
    pub can_spend: bool,
}

// ---------------------------------------------------------------------------
// Public helpers
// ---------------------------------------------------------------------------

/// Load a `DataSufficiencySpike` from the JSON file at `path`.
///
/// The JSON shape mirrors `mens/data-sufficiency-spike-b2_5.json`.  Each spoke
/// entry exposes `rows`, `diversity`, and `decision`; we map `decision` →
/// `status` here so callers work with normalised `"PROCEED"` / `"BLOCKED"`.
pub fn load_spike_report(path: &Path) -> Result<DataSufficiencySpike> {
    let content = vox_bounded_fs::read_utf8_path_capped(path)
        .with_context(|| format!("reading spike report at {}", path.display()))?;

    // The on-disk JSON uses `decision` (values: "proceed" / "blocked") rather
    // than a pre-normalised `status` field.  We deserialise into an intermediate
    // representation and normalise.
    #[derive(Deserialize)]
    struct RawSpoke {
        rows: usize,
        diversity: f64,
        decision: String,
    }

    #[derive(Deserialize)]
    struct RawSpike {
        spokes: HashMap<String, RawSpoke>,
        cloud_spend_authorized: bool,
    }

    let raw: RawSpike = serde_json::from_str(&content)
        .with_context(|| format!("parsing spike report at {}", path.display()))?;

    let spokes = raw
        .spokes
        .into_iter()
        .map(|(name, s)| {
            let status = if s.decision.eq_ignore_ascii_case("proceed") {
                "PROCEED".to_string()
            } else {
                "BLOCKED".to_string()
            };
            (
                name,
                SpokeReadiness {
                    rows: s.rows,
                    diversity: s.diversity,
                    status,
                },
            )
        })
        .collect();

    Ok(DataSufficiencySpike {
        spokes,
        cloud_spend_authorized: raw.cloud_spend_authorized,
    })
}

/// Return the names of spokes whose `status` is `"PROCEED"`.
pub fn ready_spokes(spike: &DataSufficiencySpike) -> Vec<String> {
    let mut names: Vec<String> = spike
        .spokes
        .iter()
        .filter(|(_, s)| s.status == "PROCEED")
        .map(|(name, _)| name.clone())
        .collect();
    names.sort(); // deterministic order
    names
}

/// Run the complete pre-flight check.
///
/// * Reads the spike report from `spike_path`.
/// * Emits a `warn!` for each blocked spoke.
/// * Returns `Err` if there are no ready spokes (nothing to train).
pub fn pre_flight_check(spike_path: &Path) -> Result<PreFlightResult> {
    let spike = load_spike_report(spike_path)?;

    let ready = ready_spokes(&spike);
    let mut blocked: Vec<String> = spike
        .spokes
        .keys()
        .filter(|k| !ready.contains(*k))
        .cloned()
        .collect();
    blocked.sort();

    for name in &blocked {
        warn!(spoke = %name, "spoke is BLOCKED — skipping in pre-flight");
    }

    if ready.is_empty() {
        anyhow::bail!("No spokes are ready to train — all spokes are BLOCKED");
    }

    Ok(PreFlightResult {
        ready,
        blocked,
        can_spend: spike.cloud_spend_authorized,
    })
}

/// Pure host-parameterized helper for [`targets_apple_metal_gpu`] so unit tests are deterministic
/// on every OS.
#[must_use]
pub fn targets_apple_metal_gpu_for_host(device: &str, host_is_macos: bool) -> bool {
    let normalized = device.trim().to_ascii_lowercase();
    match normalized.as_str() {
        "metal" | "mps" => true,
        "best" | "auto" | "default" | "" => host_is_macos,
        _ => false,
    }
}

/// Returns `true` when the CLI device selector targets Apple Silicon Metal
/// (`"metal"` / `"mps"` unconditionally, or `"best"` / `"auto"` / `"default"` / `""` on macOS).
#[must_use]
pub fn targets_apple_metal_gpu(device: &str) -> bool {
    targets_apple_metal_gpu_for_host(device, cfg!(target_os = "macos"))
}

/// Probe the configured `oMLX` endpoint (`VOX_OMLX_BASE_URL` or `127.0.0.1:8000/v1`) and fail
/// closed if any model is currently loaded on Apple Silicon Metal — or if a reachable server
/// times out, rejects auth (`401`/`403`), errors (`429`/`5xx`), or emits malformed JSON — before
/// starting a Candle GPU training or eval job (`OMLX-03`).
///
/// Only connection-refused/unreachable (`err.is_connect()`) or HTTP `404` (non-oMLX endpoint with
/// no `/v1/models` route) is treated as offline `Ok(())`.
pub async fn preflight_omlx_metal_residency(base_url_override: Option<&str>) -> Result<()> {
    let base = base_url_override
        .map(vox_config::normalize_omlx_v1_base)
        .unwrap_or_else(vox_config::omlx_base_url);
    let url = format!("{}/models", base.trim_end_matches('/'));
    let client = reqwest::Client::builder()
        .no_proxy()
        .redirect(reqwest::redirect::Policy::none())
        .timeout(std::time::Duration::from_millis(800))
        .build()?;
    let mut req = client.get(&url);
    let resolved_key = if cfg!(test) {
        vox_secrets::resolve_env_only(vox_secrets::SecretId::VoxOmlxApiKey)
    } else {
        vox_secrets::resolve_secret(vox_secrets::SecretId::VoxOmlxApiKey)
    };
    if let Some(key) = resolved_key
        .expose()
        .map(str::trim)
        .filter(|k| !k.is_empty())
    {
        req = req.bearer_auth(key);
    }
    let resp = match req.send().await {
        Ok(r) => r,
        Err(err) if err.is_timeout() => {
            anyhow::bail!(
                "oMLX residency probe at {url} timed out ({err}); failing closed because a busy oMLX server may be actively holding Apple Silicon Metal unified memory"
            );
        }
        Err(err) if err.is_connect() => {
            return Ok(());
        }
        Err(err) => {
            anyhow::bail!(
                "oMLX residency probe at {url} failed ({err}); failing closed before Metal GPU allocation"
            );
        }
    };
    let status = resp.status();
    if status.as_u16() == 404 {
        return Ok(());
    }
    if !status.is_success() {
        anyhow::bail!(
            "oMLX residency probe at {url} returned HTTP {status}; failing closed because active Metal residency could not be verified (check VOX_OMLX_API_KEY or stop oMLX)"
        );
    }
    let body = resp.json::<serde_json::Value>().await.with_context(|| {
        format!("oMLX residency probe at {url} returned malformed JSON; failing closed")
    })?;
    let Some(models) = body
        .get("data")
        .or_else(|| body.get("models"))
        .and_then(serde_json::Value::as_array)
    else {
        anyhow::bail!(
            "oMLX residency probe at {url} returned JSON without a `data` or `models` array; failing closed"
        );
    };
    if !models.is_empty() {
        let ids: Vec<&str> = models
            .iter()
            .filter_map(|m| {
                m.get("id")
                    .or_else(|| m.get("name"))
                    .and_then(serde_json::Value::as_str)
            })
            .collect();
        let label = if ids.is_empty() {
            "<unnamed>".to_string()
        } else {
            ids.join(", ")
        };
        anyhow::bail!(
            "oMLX server at {base} reports {} active model(s) ({label}); stop or unload oMLX before starting Candle Metal GPU training/eval so two Metal processes do not contend for unified memory",
            models.len()
        );
    }
    Ok(())
}

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;

    /// Path to the real spike report that ships in the repo.
    fn spike_path() -> std::path::PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR"))
            // crates/vox-ml-cli  →  workspace root
            .parent()
            .unwrap()
            .parent()
            .unwrap()
            .join("mens/data-sufficiency-spike-b2_5.json")
    }

    #[test]
    fn real_spike_vox_lang_and_rust_are_ready() {
        let p = spike_path();
        let spike = load_spike_report(&p).expect("should load real spike");
        let ready = ready_spokes(&spike);
        assert!(
            ready.contains(&"vox-lang".to_string()),
            "vox-lang should be PROCEED; got ready={ready:?}"
        );
        assert!(
            ready.contains(&"rust".to_string()),
            "rust should be PROCEED; got ready={ready:?}"
        );
    }

    #[test]
    fn real_spike_tool_selection_and_arg_gen_blocked() {
        let p = spike_path();
        let spike = load_spike_report(&p).expect("should load real spike");
        let ready = ready_spokes(&spike);
        assert!(
            !ready.contains(&"tool-selection".to_string()),
            "tool-selection should be BLOCKED"
        );
        assert!(
            !ready.contains(&"argument-generation".to_string()),
            "argument-generation should be BLOCKED"
        );
    }

    #[test]
    fn pre_flight_check_returns_correct_sets() {
        let p = spike_path();
        let result = pre_flight_check(&p).expect("pre_flight_check should succeed");
        assert!(result.ready.contains(&"vox-lang".to_string()));
        assert!(result.ready.contains(&"rust".to_string()));
        assert!(result.blocked.contains(&"tool-selection".to_string()));
        assert!(result.blocked.contains(&"argument-generation".to_string()));
        // The on-disk spike has cloud_spend_authorized: false
        assert!(!result.can_spend);
    }

    #[test]
    fn pre_flight_check_err_when_all_blocked() {
        // Build an in-memory spike where every spoke is blocked, write to a
        // temp file, and confirm pre_flight_check returns Err.
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("spike.json");
        let json = serde_json::json!({
            "spokes": {
                "a": { "rows": 100, "diversity": 0.3, "decision": "blocked" },
                "b": { "rows": 200, "diversity": 0.2, "decision": "blocked" }
            },
            "cloud_spend_authorized": false
        });
        std::fs::write(&path, serde_json::to_string(&json).unwrap()).unwrap();
        let err = pre_flight_check(&path).unwrap_err();
        assert!(
            err.to_string().contains("BLOCKED"),
            "error should mention BLOCKED; got: {err}"
        );
    }

    #[test]
    fn ready_spokes_empty_returns_empty_vec() {
        let spike = DataSufficiencySpike {
            spokes: HashMap::new(),
            cloud_spend_authorized: false,
        };
        assert!(ready_spokes(&spike).is_empty());
    }

    #[test]
    fn load_spike_report_rejects_invalid_json() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("bad.json");
        std::fs::write(&path, "not json at all").unwrap();
        assert!(load_spike_report(&path).is_err());
    }

    async fn spawn_one_shot_models_server(json_body: &'static str) -> String {
        use tokio::io::{AsyncReadExt, AsyncWriteExt};
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0")
            .await
            .expect("bind mock omlx");
        let addr = listener.local_addr().unwrap();
        tokio::spawn(async move {
            if let Ok((mut stream, _)) = listener.accept().await {
                let mut buf = [0u8; 1024];
                let _ = stream.read(&mut buf).await;
                let resp = format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                    json_body.len(),
                    json_body
                );
                let _ = stream.write_all(resp.as_bytes()).await;
            }
        });
        format!("http://{addr}/v1")
    }

    #[tokio::test]
    async fn omlx_preflight_blocks_when_models_resident() {
        let base =
            spawn_one_shot_models_server(r#"{"object":"list","data":[{"id":"qwen3-8b-mlx"}]}"#)
                .await;
        let err = preflight_omlx_metal_residency(Some(&base))
            .await
            .expect_err("resident oMLX model must block Metal training");
        let msg = err.to_string();
        assert!(msg.contains("oMLX"), "got: {msg}");
        assert!(msg.contains("qwen3-8b-mlx"), "got: {msg}");
    }

    #[tokio::test]
    async fn omlx_preflight_allows_when_models_empty() {
        let base = spawn_one_shot_models_server(r#"{"object":"list","data":[]}"#).await;
        preflight_omlx_metal_residency(Some(&base))
            .await
            .expect("empty oMLX model list should allow Metal training");
    }

    #[tokio::test]
    async fn omlx_preflight_allows_when_server_offline() {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        drop(listener);
        let base = format!("http://{addr}/v1");
        preflight_omlx_metal_residency(Some(&base))
            .await
            .expect("offline oMLX server should allow Metal training");
    }

    async fn spawn_one_shot_status_server(status_line: &'static str, body: &'static str) -> String {
        use tokio::io::{AsyncReadExt, AsyncWriteExt};
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0")
            .await
            .expect("bind mock omlx");
        let addr = listener.local_addr().unwrap();
        tokio::spawn(async move {
            if let Ok((mut stream, _)) = listener.accept().await {
                let mut buf = [0u8; 1024];
                let _ = stream.read(&mut buf).await;
                let resp = format!(
                    "HTTP/1.1 {status_line}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                    body.len()
                );
                let _ = stream.write_all(resp.as_bytes()).await;
            }
        });
        format!("http://{addr}/v1")
    }

    #[test]
    fn targets_apple_metal_gpu_matches_all_metal_and_default_selectors() {
        for explicit in ["metal", "METAL", " mps ", "MPS"] {
            assert!(targets_apple_metal_gpu_for_host(explicit, true));
            assert!(targets_apple_metal_gpu_for_host(explicit, false));
        }
        for auto_sel in ["best", "auto", "default", "", "  BEST  "] {
            assert!(targets_apple_metal_gpu_for_host(auto_sel, true));
            assert!(!targets_apple_metal_gpu_for_host(auto_sel, false));
        }
        for non_metal in ["cpu", "cuda", "cuda:0"] {
            assert!(!targets_apple_metal_gpu_for_host(non_metal, true));
            assert!(!targets_apple_metal_gpu_for_host(non_metal, false));
        }
    }

    #[tokio::test]
    async fn omlx_preflight_allows_404_but_fails_closed_on_auth_5xx_malformed_and_timeout() {
        let not_found = spawn_one_shot_status_server("404 Not Found", "{}").await;
        preflight_omlx_metal_residency(Some(&not_found))
            .await
            .expect("404 means no /v1/models oMLX route is served");

        for (status_line, body) in [
            ("401 Unauthorized", r#"{"error":"auth required"}"#),
            ("403 Forbidden", r#"{"error":"forbidden"}"#),
            ("429 Too Many Requests", r#"{"error":"busy"}"#),
            ("500 Internal Server Error", r#"{"error":"boom"}"#),
            ("503 Service Unavailable", r#"{"error":"loading"}"#),
            ("200 OK", "not-valid-json"),
            ("200 OK", r#"{"unexpected":"shape"}"#),
        ] {
            let url = spawn_one_shot_status_server(status_line, body).await;
            assert!(
                preflight_omlx_metal_residency(Some(&url)).await.is_err(),
                "must fail closed on ({status_line}, {body})"
            );
        }

        // Hung TCP server (> 800ms timeout) -> must fail closed (`err.is_timeout()`).
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        tokio::spawn(async move {
            if let Ok((mut stream, _)) = listener.accept().await {
                use tokio::io::AsyncReadExt;
                let mut buf = [0u8; 512];
                let _ = stream.read(&mut buf).await;
                tokio::time::sleep(std::time::Duration::from_millis(1_500)).await;
            }
        });
        let hung_base = format!("http://{addr}/v1");
        let err = preflight_omlx_metal_residency(Some(&hung_base))
            .await
            .expect_err("hung oMLX server must fail closed");
        assert!(err.to_string().contains("timed out"), "got: {err}");
    }
}
