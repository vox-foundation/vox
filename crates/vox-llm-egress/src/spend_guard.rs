//! Hard live-spend circuit breaker and append-only JSONL spend ledger (`OBS-01..02`).
//!
//! Activated only when `VOX_LIVE_SPEND_CAP_USD` and/or `VOX_LIVE_SPEND_LEDGER_PATH`
//! are set in the process environment. Loopback endpoints (`Ollama`, `VoxLocal`,
//! local mocks) and `:free` models are never blocked by the cap.

use std::fs::OpenOptions;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};

use crate::{EgressError, wire::is_loopback_http_url};

const FALLBACK_INPUT_USD_PER_TOKEN: f64 = 0.000_005; // $5 / 1M conservative safety bound
const FALLBACK_OUTPUT_USD_PER_TOKEN: f64 = 0.000_020; // $20 / 1M conservative safety bound

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LiveSpendEntry {
    pub timestamp_ms: u64,
    pub base_url_host: String,
    pub model: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub served_model: Option<String>,
    pub is_local: bool,
    pub stream: bool,
    pub prompt_tokens: u32,
    pub completion_tokens: u32,
    pub cache_read_tokens: u32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reported_cost_usd: Option<f64>,
    pub estimated_fallback_cost_usd: f64,
    pub effective_cost_usd: f64,
    pub cumulative_cost_usd: f64,
    pub latency_ms: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ttft_ms: Option<u64>,
    pub ok: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub error_preview: Option<String>,
}

#[derive(Default)]
struct LedgerState {
    hydrated_path: Option<PathBuf>,
    cumulative_usd: f64,
}

fn ledger_state() -> &'static Mutex<LedgerState> {
    static STATE: OnceLock<Mutex<LedgerState>> = OnceLock::new();
    STATE.get_or_init(|| Mutex::new(LedgerState::default()))
}

fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

fn env_spend_cap_result() -> Result<Option<f64>, EgressError> {
    let Ok(raw) = std::env::var("VOX_LIVE_SPEND_CAP_USD") else {
        return Ok(None);
    };
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Ok(None);
    }
    match trimmed.parse::<f64>() {
        Ok(v) if v.is_finite() && v >= 0.0 => Ok(Some(v)),
        _ => Err(EgressError::Status {
            code: 402,
            body: format!(
                "LIVE_SPEND_CAP_INVALID: invalid VOX_LIVE_SPEND_CAP_USD={trimmed:?}; failing closed"
            ),
        }),
    }
}

fn env_spend_cap_usd() -> Option<f64> {
    env_spend_cap_result().ok().flatten()
}

fn redact_spend_error(raw: &str) -> String {
    let mut out = raw.to_string();
    for prefix in [
        "sk-or-v1-",
        "sk-ant-",
        "sk-",
        "AIza",
        "hf_",
        "gsk_",
        "xai-",
        "Bearer ",
        "bearer ",
        "x-api-key: ",
        "x-api-key=",
        "?key=",
        "&key=",
    ] {
        let mut cursor = 0;
        while let Some(rel) = out[cursor..].find(prefix) {
            let idx = cursor + rel;
            let val_start = idx + prefix.len();
            let end = out[val_start..]
                .find(|c: char| !c.is_ascii_alphanumeric() && c != '-' && c != '_' && c != '.')
                .map(|off| val_start + off)
                .unwrap_or(out.len());
            if prefix.ends_with(' ') || prefix.ends_with('=') {
                out.replace_range(val_start..end, "[REDACTED]");
                cursor = val_start + "[REDACTED]".len();
            } else {
                out.replace_range(idx..end, "[REDACTED]");
                cursor = idx + "[REDACTED]".len();
            }
            if cursor >= out.len() {
                break;
            }
        }
    }
    out.chars().take(240).collect()
}

fn env_ledger_path() -> Option<PathBuf> {
    std::env::var("VOX_LIVE_SPEND_LEDGER_PATH")
        .ok()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .map(PathBuf::from)
}

fn host_of(base_url: &str) -> String {
    reqwest::Url::parse(base_url)
        .ok()
        .and_then(|u| u.host_str().map(str::to_string))
        .unwrap_or_else(|| "unknown".to_string())
}

fn sum_ledger_file(path: &Path) -> Result<f64, String> {
    if !path.exists() {
        return Ok(0.0);
    }
    let raw = std::fs::read_to_string(path)
        .map_err(|e| format!("failed to read spend ledger {}: {e}", path.display()))?;
    let mut sum = 0.0;
    for (idx, line) in raw.lines().enumerate() {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        let entry: LiveSpendEntry = serde_json::from_str(trimmed).map_err(|e| {
            format!(
                "corrupt spend ledger {} at line {}: {e}",
                path.display(),
                idx + 1
            )
        })?;
        if !entry.effective_cost_usd.is_finite() || entry.effective_cost_usd < 0.0 {
            return Err(format!(
                "invalid effective_cost_usd in spend ledger {} at line {}",
                path.display(),
                idx + 1
            ));
        }
        sum += entry.effective_cost_usd;
    }
    Ok(sum)
}

fn ensure_hydrated(st: &mut LedgerState, ledger_path: Option<&Path>) {
    let Some(path) = ledger_path else {
        return;
    };
    if st.hydrated_path.as_deref() != Some(path)
        && let Ok(total) = sum_ledger_file(path)
    {
        st.cumulative_usd = total;
        st.hydrated_path = Some(path.to_path_buf());
    }
}

/// Current cumulative USD recorded by the active live-spend ledger.
#[must_use]
pub fn current_live_spend_usd() -> f64 {
    let path = env_ledger_path();
    let mut st = ledger_state().lock().unwrap_or_else(|e| e.into_inner());
    ensure_hydrated(&mut st, path.as_deref());
    st.cumulative_usd
}

/// Check the live spend circuit breaker before issuing an HTTP egress request.
///
/// Loopback endpoints (Ollama, VoxLocal, local test mocks) and `:free` OpenRouter
/// models are never blocked by `VOX_LIVE_SPEND_CAP_USD`.
pub fn check_spend_cap_before_call(base_url: &str, model: &str) -> Result<(), EgressError> {
    if is_loopback_http_url(base_url) || model.trim().ends_with(":free") {
        return Ok(());
    }
    let Some(cap) = env_spend_cap_result()? else {
        return Ok(());
    };
    let path = env_ledger_path();
    let spent = {
        let mut st = ledger_state().lock().unwrap_or_else(|e| e.into_inner());
        ensure_hydrated(&mut st, path.as_deref());
        // Re-read disk when a ledger path is active so sibling CLI processes stay synchronized.
        // Fail closed if an existing ledger file cannot be read or parsed.
        if let Some(p) = path.as_deref() {
            let disk_total = sum_ledger_file(p).map_err(|msg| EgressError::Status {
                code: 402,
                body: format!("LIVE_SPEND_LEDGER_ERROR: {msg}; failing closed"),
            })?;
            if disk_total > st.cumulative_usd {
                st.cumulative_usd = disk_total;
            }
        }
        st.cumulative_usd
    };
    if spent >= cap {
        return Err(EgressError::Status {
            code: 402,
            body: format!(
                "LIVE_SPEND_CAP_EXCEEDED: cumulative ${spent:.4} >= cap ${cap:.4} (model={model})"
            ),
        });
    }
    Ok(())
}

/// Build and append a spend record when `VOX_LIVE_SPEND_LEDGER_PATH` or `VOX_LIVE_SPEND_CAP_USD`
/// is set. Returns the computed `effective_cost_usd`.
#[allow(clippy::too_many_arguments)]
pub fn record_egress_spend_fields(
    base_url: &str,
    model: &str,
    served_model: Option<String>,
    stream: bool,
    prompt_tokens: u32,
    completion_tokens: u32,
    cache_read_tokens: u32,
    reported_cost_usd: Option<f64>,
    latency_ms: u64,
    ttft_ms: Option<u64>,
    ok: bool,
    error_preview: Option<String>,
) -> f64 {
    let path = env_ledger_path();
    let cap = env_spend_cap_usd();
    if path.is_none() && cap.is_none() {
        return reported_cost_usd.unwrap_or(0.0).max(0.0);
    }
    let is_local = is_loopback_http_url(base_url) || model.trim().ends_with(":free");
    let estimated_fallback_cost_usd = if is_local {
        0.0
    } else {
        (f64::from(prompt_tokens) * FALLBACK_INPUT_USD_PER_TOKEN)
            + (f64::from(completion_tokens) * FALLBACK_OUTPUT_USD_PER_TOKEN)
    };
    let effective_cost_usd = match reported_cost_usd {
        Some(c) if c.is_finite() && c >= 0.0 => c,
        _ => estimated_fallback_cost_usd,
    };
    let mut entry = LiveSpendEntry {
        timestamp_ms: now_ms(),
        base_url_host: host_of(base_url),
        model: model.to_string(),
        served_model,
        is_local,
        stream,
        prompt_tokens,
        completion_tokens,
        cache_read_tokens,
        reported_cost_usd,
        estimated_fallback_cost_usd,
        effective_cost_usd,
        cumulative_cost_usd: 0.0,
        latency_ms,
        ttft_ms,
        ok,
        error_preview: error_preview.map(|s| redact_spend_error(&s)),
    };
    record_egress_spend(&mut entry)
}

/// Persist one [`LiveSpendEntry`] into the process ledger and optional JSONL file.
pub fn record_egress_spend(entry: &mut LiveSpendEntry) -> f64 {
    let path = env_ledger_path();
    let mut st = ledger_state().lock().unwrap_or_else(|e| e.into_inner());
    ensure_hydrated(&mut st, path.as_deref());
    if let Some(p) = path.as_deref()
        && let Ok(disk_total) = sum_ledger_file(p)
        && disk_total > st.cumulative_usd
    {
        st.cumulative_usd = disk_total;
    }
    st.cumulative_usd += entry.effective_cost_usd.max(0.0);
    entry.cumulative_cost_usd = st.cumulative_usd;

    if let Some(p) = path.as_deref() {
        if let Some(parent) = p.parent()
            && !parent.as_os_str().is_empty()
        {
            let _ = std::fs::create_dir_all(parent);
        }
        if let Ok(line) = serde_json::to_string(entry)
            && let Ok(mut f) = OpenOptions::new().create(true).append(true).open(p)
        {
            let _ = writeln!(f, "{line}");
        }
    }
    entry.effective_cost_usd
}

#[cfg(test)]
#[allow(unsafe_code)]
mod tests {
    use super::*;

    fn test_lock() -> &'static Mutex<()> {
        static L: OnceLock<Mutex<()>> = OnceLock::new();
        L.get_or_init(|| Mutex::new(()))
    }

    fn reset_state_for_test() {
        let mut st = ledger_state().lock().unwrap_or_else(|e| e.into_inner());
        *st = LedgerState::default();
    }

    #[test]
    fn cap_blocks_paid_non_loopback_after_threshold_and_never_blocks_loopback() {
        let _g = test_lock().lock().unwrap_or_else(|e| e.into_inner());
        let ledger = std::env::temp_dir().join(format!(
            "vox-spend-guard-test-cap-{}.jsonl",
            std::process::id()
        ));
        let _ = std::fs::remove_file(&ledger);
        // SAFETY: serialized by `test_lock()`.
        unsafe {
            std::env::set_var("VOX_LIVE_SPEND_CAP_USD", "0.50");
            std::env::set_var("VOX_LIVE_SPEND_LEDGER_PATH", &ledger);
        }
        reset_state_for_test();

        assert!(
            check_spend_cap_before_call(
                "https://openrouter.ai/api/v1/chat/completions",
                "openai/gpt-4.1-mini"
            )
            .is_ok()
        );
        let eff = record_egress_spend_fields(
            "https://openrouter.ai/api/v1/chat/completions",
            "openai/gpt-4.1-mini",
            Some("openai/gpt-4.1-mini".into()),
            false,
            1000,
            500,
            200,
            Some(0.55),
            120,
            None,
            true,
            None,
        );
        assert!((eff - 0.55).abs() < 1e-9);
        assert!((current_live_spend_usd() - 0.55).abs() < 1e-9);

        // Paid remote call is now blocked with HTTP 402.
        let err = check_spend_cap_before_call(
            "https://openrouter.ai/api/v1/chat/completions",
            "openai/gpt-4.1-mini",
        )
        .expect_err("must block after cap");
        assert!(
            matches!(err, EgressError::Status { code: 402, .. }),
            "unexpected error: {err:?}"
        );
        // Loopback Ollama and :free models are never blocked.
        assert!(
            check_spend_cap_before_call(
                "http://127.0.0.1:11434/v1/chat/completions",
                "qwen3.8:27b"
            )
            .is_ok()
        );
        assert!(
            check_spend_cap_before_call(
                "https://openrouter.ai/api/v1/chat/completions",
                "vendor/model:free"
            )
            .is_ok()
        );

        // Simulate a fresh process hydrating from disk ledger.
        reset_state_for_test();
        assert!((current_live_spend_usd() - 0.55).abs() < 1e-9);

        // SAFETY: serialized by `test_lock()`.
        unsafe {
            std::env::remove_var("VOX_LIVE_SPEND_CAP_USD");
            std::env::remove_var("VOX_LIVE_SPEND_LEDGER_PATH");
        }
        let _ = std::fs::remove_file(&ledger);
        reset_state_for_test();
    }

    #[test]
    fn zero_or_invalid_cap_fails_closed_and_redacts_error_tokens() {
        let _g = test_lock().lock().unwrap_or_else(|e| e.into_inner());
        unsafe {
            std::env::set_var("VOX_LIVE_SPEND_CAP_USD", "0");
        }
        let err = check_spend_cap_before_call(
            "https://openrouter.ai/api/v1/chat/completions",
            "openai/gpt-4.1-mini",
        );
        assert!(matches!(err, Err(EgressError::Status { code: 402, .. })));
        unsafe {
            std::env::set_var("VOX_LIVE_SPEND_CAP_USD", "not-a-number");
        }
        let err2 = check_spend_cap_before_call(
            "https://openrouter.ai/api/v1/chat/completions",
            "openai/gpt-4.1-mini",
        );
        assert!(matches!(err2, Err(EgressError::Status { code: 402, .. })));
        // Loopback still allowed even with invalid cap? Keep paid fail-closed verified above.
        unsafe {
            std::env::remove_var("VOX_LIVE_SPEND_CAP_USD");
        }
        let redacted = redact_spend_error("bad key sk-or-v1-abc123def456 in header");
        assert!(!redacted.contains("abc123def456"));
        assert!(redacted.contains("[REDACTED]"));
        let bearer = redact_spend_error("Authorization: Bearer secret_tok_987654?key=abcXYZ");
        assert!(!bearer.contains("secret_tok_987654"));
        assert!(!bearer.contains("abcXYZ"));
        let corrupt_ledger = std::env::temp_dir().join(format!(
            "vox-spend-guard-corrupt-{}.jsonl",
            std::process::id()
        ));
        std::fs::write(&corrupt_ledger, "{not valid json\n").unwrap();
        unsafe {
            std::env::set_var("VOX_LIVE_SPEND_CAP_USD", "10.00");
            std::env::set_var("VOX_LIVE_SPEND_LEDGER_PATH", &corrupt_ledger);
        }
        reset_state_for_test();
        let corrupt_err = check_spend_cap_before_call(
            "https://openrouter.ai/api/v1/chat/completions",
            "openai/gpt-4.1-mini",
        );
        assert!(matches!(
            corrupt_err,
            Err(EgressError::Status { code: 402, .. })
        ));
        unsafe {
            std::env::remove_var("VOX_LIVE_SPEND_CAP_USD");
            std::env::remove_var("VOX_LIVE_SPEND_LEDGER_PATH");
        }
        let _ = std::fs::remove_file(&corrupt_ledger);
        reset_state_for_test();
    }

    #[test]
    fn conservative_fallback_cost_applies_when_reported_cost_missing() {
        let _g = test_lock().lock().unwrap_or_else(|e| e.into_inner());
        let ledger = std::env::temp_dir().join(format!(
            "vox-spend-guard-test-fb-{}.jsonl",
            std::process::id()
        ));
        let _ = std::fs::remove_file(&ledger);
        // SAFETY: serialized by `test_lock()`.
        unsafe {
            std::env::set_var("VOX_LIVE_SPEND_CAP_USD", "8.00");
            std::env::set_var("VOX_LIVE_SPEND_LEDGER_PATH", &ledger);
        }
        reset_state_for_test();

        let eff = record_egress_spend_fields(
            "https://openrouter.ai/api/v1/chat/completions",
            "anthropic/claude-sonnet-4.6",
            None,
            true,
            10_000,
            1_000,
            0,
            None,
            500,
            Some(120),
            true,
            None,
        );
        // 10k * $5/1M + 1k * $20/1M = $0.05 + $0.02 = $0.07
        assert!((eff - 0.07).abs() < 1e-9, "got {eff}");

        // SAFETY: serialized by `test_lock()`.
        unsafe {
            std::env::remove_var("VOX_LIVE_SPEND_CAP_USD");
            std::env::remove_var("VOX_LIVE_SPEND_LEDGER_PATH");
        }
        let _ = std::fs::remove_file(&ledger);
        reset_state_for_test();
    }
}
