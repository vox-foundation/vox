use crate::otlp_json::merge_otlp_log_batch;
use crate::redact::RedactedRecord;
use crate::spool::{load_spool_state, quarantine_file, save_spool_state};
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

/// Maximum number of pending spool files combined into a single OTLP/HTTP POST request.
pub const MAX_OTLP_BATCH_RECORDS: usize = 100;
/// Maximum serialized byte size of a single OTLP/HTTP POST batch (`256 KiB`).
pub const MAX_OTLP_BATCH_BYTES: usize = 256 * 1024;
/// Safe greedy batch byte ceiling leaving headroom for envelope metadata (`252 KiB`).
pub const SAFE_OTLP_BATCH_BYTES: usize = 252 * 1024;

/// Compiled-in public anonymous ingest endpoints (primary custom domain + live Helios fallback).
pub const DEFAULT_PUBLIC_OTLP_ENDPOINTS: &[&str] = &[
    "https://telemetry.voxlang.org/v1/logs",
    "https://vox-telemetry.178-156-212-19.sslip.io/v1/logs",
];

/// Compute exponential backoff window in seconds capped at 1 hour (`60..=3600`).
#[must_use]
pub fn backoff_secs_for_failures(consecutive_failures: u32) -> u64 {
    60u64
        .saturating_mul(1u64 << consecutive_failures.min(6))
        .min(3600)
}

/// Resolve OTLP ingest endpoints from process env ONLY (zero Clavis/Keychain prompts).
#[must_use]
pub fn resolve_default_endpoints() -> Vec<String> {
    if let Ok(raw) = std::env::var("VOX_TELEMETRY_UPLOAD_URL") {
        let trimmed = raw.trim();
        if !trimmed.is_empty() {
            return vec![trimmed.to_string()];
        }
    }
    DEFAULT_PUBLIC_OTLP_ENDPOINTS
        .iter()
        .map(|s| (*s).to_string())
        .collect()
}

/// Read an optional operator bearer token from process env ONLY (never touches Keychain).
#[must_use]
pub fn env_operator_bearer_token() -> Option<String> {
    for var in ["VOX_OPS_INGEST_TOKEN", "VOX_TELEMETRY_UPLOAD_TOKEN"] {
        if let Ok(raw) = std::env::var(var) {
            let trimmed = raw.trim();
            if !trimmed.is_empty() {
                return Some(trimmed.to_string());
            }
        }
    }
    None
}

fn now_unix_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

/// Extracts `reqwest::Certificate` instances from PEM-encoded bytes.
///
/// Skips invalid PEM items or malformed certificates cleanly.
pub fn extract_root_certificates(pem_bytes: &[u8]) -> Vec<reqwest::Certificate> {
    let mut reader = std::io::BufReader::new(pem_bytes);
    let mut certificates = Vec::new();
    for item in rustls_pemfile::certs(&mut reader) {
        match item {
            Ok(der) => {
                if let Ok(cert) = reqwest::Certificate::from_der(der.as_ref()) {
                    certificates.push(cert);
                }
            }
            Err(_) => {}
        }
    }
    certificates
}

/// Drain `spool_dir` automatically using compiled-in public endpoints (with `sslip.io`
/// fallback on DNS/connect failure) and optional env-only operator bearer token.
/// Never prompts macOS Keychain or invokes Clavis.
pub async fn upload_pending_otlp_auto(spool_dir: &Path) -> std::io::Result<usize> {
    if !vox_telemetry::config::is_remote_upload_active() {
        return Ok(0);
    }
    let state = load_spool_state(spool_dir);
    if state.consecutive_failures > 0 {
        let now = now_unix_secs();
        let backoff = backoff_secs_for_failures(state.consecutive_failures);
        if now.saturating_sub(state.last_drain_attempt_unix) < backoff {
            return Ok(0);
        }
    }
    let endpoints = resolve_default_endpoints();
    let bearer = env_operator_bearer_token();
    let mut last_err = None;
    for endpoint in &endpoints {
        match upload_pending_otlp_with_auth(spool_dir, endpoint, bearer.as_deref()).await {
            Ok(uploaded) => return Ok(uploaded),
            Err(err) => {
                last_err = Some(err);
            }
        }
    }
    Err(last_err.unwrap_or_else(|| std::io::Error::other("no OTLP endpoints configured")))
}

/// Async OTLP/HTTP uploader (feature `remote` only).
///
/// Reads pending clean spool records and POSTs them to the central OTLP endpoint
/// when `is_remote_upload_active()` returns true.
pub async fn upload_pending_otlp(spool_dir: &Path, endpoint: &str) -> std::io::Result<usize> {
    upload_pending_otlp_with_auth(spool_dir, endpoint, None).await
}

fn is_poison_pill_status(status: reqwest::StatusCode) -> bool {
    matches!(
        status,
        reqwest::StatusCode::BAD_REQUEST
            | reqwest::StatusCode::PAYLOAD_TOO_LARGE
            | reqwest::StatusCode::UNPROCESSABLE_ENTITY
    )
}

/// Async OTLP/HTTP uploader with optional Bearer authentication token (`SPOOL-04`).
///
/// Enforces `is_remote_upload_active()`, quarantines corrupt JSON and HTTP 400/413/422
/// poison pills, packs greedily within [`SAFE_OTLP_BATCH_BYTES`] (`252 KiB`), and updates
/// `.spool-state.json` backoff counters.
pub async fn upload_pending_otlp_with_auth(
    spool_dir: &Path,
    endpoint: &str,
    bearer: Option<&str>,
) -> std::io::Result<usize> {
    if !vox_telemetry::config::is_remote_upload_active() {
        return Ok(0);
    }
    let endpoint = endpoint.trim();
    if endpoint.is_empty() {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            "telemetry OTLP endpoint is empty",
        ));
    }

    let pending_root = if spool_dir.join("pending").is_dir() {
        spool_dir.join("pending")
    } else {
        spool_dir.to_path_buf()
    };
    if !pending_root.is_dir() {
        return Ok(0);
    }

    let mut paths: Vec<PathBuf> = fs::read_dir(&pending_root)?
        .filter_map(|e| e.ok())
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|ext| ext == "json"))
        .collect();
    paths.sort();
    if paths.is_empty() {
        return Ok(0);
    }

    // drift-allow(reqwest-bypass): feature-gated OTLP exporter avoids vox-http-client crate edge
    let mut builder = reqwest::Client::builder()
        // drift-allow(timeout-literal): bounded OTLP telemetry batch upload timeout
        .timeout(std::time::Duration::from_secs(10));

    let lower_ep = endpoint.to_ascii_lowercase();
    if lower_ep.starts_with("http://127.0.0.1")
        || lower_ep.starts_with("https://127.0.0.1")
        || lower_ep.starts_with("http://localhost")
        || lower_ep.starts_with("https://localhost")
        || lower_ep.starts_with("http://[::1]")
        || lower_ep.starts_with("https://[::1]")
    {
        builder = builder.no_proxy();
    }

    if let Some(path) =
        std::env::var_os("SSL_CERT_FILE").or_else(|| std::env::var_os("CURL_CA_BUNDLE"))
        && !path.is_empty()
        && let Ok(bytes) = fs::read(&path)
    {
        for cert in extract_root_certificates(&bytes) {
            builder = builder.add_root_certificate(cert);
        }
    }

    let client = builder.build().map_err(std::io::Error::other)?;
    let send_one = |body: String| {
        let mut req = client.post(endpoint).body(body).header(
            reqwest::header::CONTENT_TYPE,
            "application/json; charset=utf-8",
        );
        if let Some(tok) = bearer.filter(|s| !s.trim().is_empty()) {
            req = req.header(
                reqwest::header::AUTHORIZATION,
                format!("Bearer {}", tok.trim()),
            );
        }
        req
    };

    let mut uploaded = 0usize;
    let mut had_transport_error: Option<std::io::Error> = None;
    let mut idx = 0usize;
    while idx < paths.len() {
        if !vox_telemetry::config::is_remote_upload_active() {
            return Ok(uploaded);
        }
        let mut batch_paths = Vec::new();
        let mut batch_values = Vec::new();
        let mut batch_bytes = 0usize;

        while idx < paths.len() && batch_paths.len() < MAX_OTLP_BATCH_RECORDS {
            let p = &paths[idx];
            let parsed = fs::read_to_string(p)
                .ok()
                .and_then(|raw| serde_json::from_str::<serde_json::Value>(&raw).ok());
            let Some(val) = parsed else {
                let _ = quarantine_file(spool_dir, p);
                idx += 1;
                continue;
            };
            let encoded_len = serde_json::to_string(&val).map(|s| s.len()).unwrap_or(0);
            if encoded_len > SAFE_OTLP_BATCH_BYTES {
                let _ = quarantine_file(spool_dir, p);
                idx += 1;
                continue;
            }
            if !batch_paths.is_empty() && batch_bytes + encoded_len > SAFE_OTLP_BATCH_BYTES {
                break;
            }
            batch_bytes += encoded_len;
            batch_paths.push(p.clone());
            batch_values.push(val);
            idx += 1;
        }

        if batch_values.is_empty() {
            continue;
        }

        let merged = merge_otlp_log_batch(&batch_values);
        let body = serde_json::to_string(&merged).map_err(std::io::Error::other)?;
        let resp = match send_one(body).send().await {
            Ok(r) => r,
            Err(e) => {
                had_transport_error = Some(std::io::Error::other(e));
                break;
            }
        };

        if resp.status().is_success() {
            for p in batch_paths {
                if fs::remove_file(p).is_ok() {
                    uploaded += 1;
                }
            }
        } else if is_poison_pill_status(resp.status()) {
            if batch_paths.len() == 1 {
                let _ = quarantine_file(spool_dir, &batch_paths[0]);
            } else {
                for (p, val) in batch_paths.into_iter().zip(batch_values.into_iter()) {
                    let single_merged = merge_otlp_log_batch(std::slice::from_ref(&val));
                    let Ok(single_body) = serde_json::to_string(&single_merged) else {
                        let _ = quarantine_file(spool_dir, &p);
                        continue;
                    };
                    if single_body.len() > MAX_OTLP_BATCH_BYTES {
                        let _ = quarantine_file(spool_dir, &p);
                        continue;
                    }
                    match send_one(single_body).send().await {
                        Ok(r) if r.status().is_success() => {
                            if fs::remove_file(&p).is_ok() {
                                uploaded += 1;
                            }
                        }
                        Ok(r) if is_poison_pill_status(r.status()) => {
                            let _ = quarantine_file(spool_dir, &p);
                        }
                        Ok(r) => {
                            had_transport_error = Some(std::io::Error::other(format!(
                                "OTLP single-record retry rejected with HTTP {}",
                                r.status()
                            )));
                            break;
                        }
                        Err(e) => {
                            had_transport_error = Some(std::io::Error::other(e));
                            break;
                        }
                    }
                }
            }
        } else {
            had_transport_error = Some(std::io::Error::other(format!(
                "OTLP upload rejected with HTTP {}",
                resp.status()
            )));
            break;
        }
    }

    if !vox_telemetry::config::is_remote_upload_active() {
        return Ok(uploaded);
    }

    let remaining = fs::read_dir(&pending_root)
        .map(|it| {
            it.flatten()
                .filter(|e| e.path().extension().is_some_and(|ext| ext == "json"))
                .count()
        })
        .unwrap_or(0);
    let mut state = load_spool_state(spool_dir);
    state.pending_count_est = remaining;
    state.last_drain_attempt_unix = now_unix_secs();
    if remaining == 0 {
        state.oldest_enqueue_unix = 0;
    }
    if had_transport_error.is_some() {
        state.consecutive_failures = state.consecutive_failures.saturating_add(1);
    } else {
        state.consecutive_failures = 0;
    }
    let _ = save_spool_state(spool_dir, &state);

    if let Some(err) = had_transport_error {
        Err(err)
    } else {
        Ok(uploaded)
    }
}

/// A single pending record read from the spool, ready for upload.
#[allow(dead_code)]
pub struct PendingRecord {
    pub id: String,
    pub record: RedactedRecord,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn batch_limits_match_the_documented_caps() {
        assert_eq!(MAX_OTLP_BATCH_RECORDS, 100);
        assert_eq!(MAX_OTLP_BATCH_BYTES, 262_144);
        assert_eq!(SAFE_OTLP_BATCH_BYTES, 252 * 1024);
        assert_eq!(backoff_secs_for_failures(0), 60);
        assert_eq!(backoff_secs_for_failures(1), 120);
        assert_eq!(backoff_secs_for_failures(10), 3600);
    }

    #[test]
    fn default_endpoints_include_primary_and_helios_fallback() {
        assert_eq!(
            DEFAULT_PUBLIC_OTLP_ENDPOINTS,
            &[
                "https://telemetry.voxlang.org/v1/logs",
                "https://vox-telemetry.178-156-212-19.sslip.io/v1/logs",
            ]
        );
    }

    #[tokio::test]
    async fn a_missing_spool_dir_uploads_nothing() {
        let dir = tempfile::tempdir().unwrap();
        let missing = dir.path().join("no-such-spool");
        let n = upload_pending_otlp(&missing, "http://127.0.0.1:9/v1/logs")
            .await
            .unwrap();
        assert_eq!(n, 0);
    }

    #[tokio::test]
    #[allow(unsafe_code)]
    async fn unparseable_spool_files_are_left_in_place_when_inactive() {
        let dir = tempfile::tempdir().unwrap();
        let prev = std::env::var_os("VOX_OFFLINE");
        unsafe {
            std::env::set_var("VOX_OFFLINE", "1");
        }
        let bad = dir.path().join("bad.json");
        std::fs::write(&bad, "not json").unwrap();
        let other = dir.path().join("note.txt");
        std::fs::write(&other, "ignored").unwrap();
        let n = upload_pending_otlp_with_auth(dir.path(), "http://127.0.0.1:9/v1/logs", Some("t"))
            .await
            .unwrap();
        unsafe {
            match prev {
                Some(v) => std::env::set_var("VOX_OFFLINE", v),
                None => std::env::remove_var("VOX_OFFLINE"),
            }
        }
        assert_eq!(n, 0);
        assert!(bad.exists() && other.exists());
    }

    const TEST_CERT_PEM: &str = r#"-----BEGIN CERTIFICATE-----
MIIC6DCCAdCgAwIBAgIUQMBwaUsSteuSclpl0pFGvnsJT6cwDQYJKoZIhvcNAQEL
BQAwFDESMBAGA1UEAwwJVm94VGVzdENBMB4XDTI2MTIwODIyMTMyNloXDTI3MTIw
ODIyMTMyNlowFDESMBAGA1UEAwwJVm94VGVzdENBMIIBIjANBgkqhkiG9w0BAQEF
AAOCAQ8AMIIBCgKCAQEA1uTtO8zEiN1LUKREq8xlcb2I+eIdFvOtH4z3JzjOtUYQ
X2jC9BzfN4EzWZsUQm2xI2IEaPW5MECnpry0gMVNo9TpORRgSDtpWWBC6eyWNwV3
SHIwGiPyL6IQJcWYodXQJTIhkjSN7BWtte5ZVpAHyNGqtu6EjKmSpOFuY4v+2ewd
mJ++oAqGXw6M3njHAw0kNQJUGY9JU8n7cLabMSdcmI2uZHWkr+ZvG6b2UURXnfV3
8E0mNyOXDWPa0rVxPY82MW+jcsnnFG+rmCsWbgH2P6LgWjDo35loB6GSJ4o+wzar
OLG67NSNqiFjW6CAXR2BX9lz1fvP+jtLJTxZdW3mmwIDAQABozIwMDAdBgNVHQ4E
FgQU0W4l4KIQNrVX2bT/q5UWh6Ooqf8wDwYDVR0TAQH/BAUwAwEB/zANBgkqhkiG
9w0BAQsFAAOCAQEAfww/Pd1AwSHfvPCgWhVI4PtnQG+QOivrOsIO+8ywej+XsOKo
rNYapkemoBk5kuZAgboJlQuRTOAKamvq6uXmdKboZ/75d4c+cCHYFlk5g6pSaSMY
Tr01qIKxqfutYGmneLlKR72L+mBL0hFzPsLezQKmLPchW5LInIDhRvQTWcrUHbZO
m2PaQTc3Ct1I+/FmxZqJqcaTjbCRsWaCHjkt0rzbYipWWK9ARyzEPdZnHtPieRIe
yPsgdxjoY4FFC5NlMNfiKtVfUomrM1x4Gk7qeeNC3PQca7IjNAd6CFAw1h6oLMoR
7N0DJhiwisXYK2V0FNg+xofFjSHvotQZHC9RgA==
-----END CERTIFICATE-----
"#;

    #[test]
    fn parse_multi_cert_pem_with_malformed_block_extracts_valid_cert() {
        let multi_pem = format!(
            "{}\n-----BEGIN CERTIFICATE-----\nINVALID_BASE64_DATA\n-----END CERTIFICATE-----\n{}",
            TEST_CERT_PEM, TEST_CERT_PEM
        );
        let certs = extract_root_certificates(multi_pem.as_bytes());
        assert_eq!(certs.len(), 2);
    }

    #[tokio::test]
    #[allow(unsafe_code)]
    async fn missing_or_unreadable_ssl_cert_file_degrades_cleanly() {
        let prev = std::env::var_os("SSL_CERT_FILE");
        unsafe {
            std::env::set_var("SSL_CERT_FILE", "/nonexistent/path/to/ca.pem");
        }
        let dir = tempfile::tempdir().unwrap();
        let res = upload_pending_otlp(dir.path(), "http://127.0.0.1:9/v1/logs").await;
        unsafe {
            match prev {
                Some(v) => std::env::set_var("SSL_CERT_FILE", v),
                None => std::env::remove_var("SSL_CERT_FILE"),
            }
        }
        assert!(res.is_ok());
    }
}
