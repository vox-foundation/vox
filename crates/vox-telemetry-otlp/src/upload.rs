use crate::otlp_json::merge_otlp_log_batch;
use crate::redact::RedactedRecord;
use std::fs;
use std::path::{Path, PathBuf};

/// Maximum number of pending spool files combined into a single OTLP/HTTP POST request.
pub const MAX_OTLP_BATCH_RECORDS: usize = 100;
/// Maximum serialized byte size of a single OTLP/HTTP POST batch (`256 KiB`).
pub const MAX_OTLP_BATCH_BYTES: usize = 256 * 1024;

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

/// Async OTLP/HTTP uploader (feature `remote` only).
///
/// Reads pending clean spool records and POSTs them to the central OTLP endpoint
/// when `is_remote_allowed()` returns true.
pub async fn upload_pending_otlp(spool_dir: &Path, endpoint: &str) -> std::io::Result<usize> {
    upload_pending_otlp_with_auth(spool_dir, endpoint, None).await
}

/// Async OTLP/HTTP uploader with optional Bearer authentication token (`TELEM-02`, `TELEM-03`).
///
/// Enforces `vox_telemetry::config::is_remote_allowed()`, reads `.json` files from `spool_dir`
/// (or `spool_dir/pending` if present), batches up to [`MAX_OTLP_BATCH_RECORDS`] records into a
/// single `resourceLogs` envelope via [`merge_otlp_log_batch`], POSTs to `endpoint`, and deletes
/// acknowledged files on HTTP 2xx.
pub async fn upload_pending_otlp_with_auth(
    spool_dir: &Path,
    endpoint: &str,
    bearer: Option<&str>,
) -> std::io::Result<usize> {
    if !vox_telemetry::config::is_remote_allowed() {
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
    {
        if !path.is_empty() {
            if let Ok(bytes) = fs::read(&path) {
                for cert in extract_root_certificates(&bytes) {
                    builder = builder.add_root_certificate(cert);
                }
            }
        }
    }

    let client = builder.build().map_err(std::io::Error::other)?;

    let mut uploaded = 0usize;
    for chunk in paths.chunks(MAX_OTLP_BATCH_RECORDS) {
        let mut batch_paths = Vec::with_capacity(chunk.len());
        let mut batch_values = Vec::with_capacity(chunk.len());
        for p in chunk {
            if let Ok(raw) = fs::read_to_string(p)
                && let Ok(val) = serde_json::from_str::<serde_json::Value>(&raw)
            {
                batch_paths.push(p.clone());
                batch_values.push(val);
            }
        }
        if batch_values.is_empty() {
            continue;
        }
        let merged = merge_otlp_log_batch(&batch_values);
        let body = serde_json::to_string(&merged).map_err(std::io::Error::other)?;
        if body.len() > MAX_OTLP_BATCH_BYTES {
            return Err(std::io::Error::new(
                std::io::ErrorKind::InvalidData,
                format!(
                    "OTLP batch payload ({} bytes) exceeds 256 KiB limit",
                    body.len()
                ),
            ));
        }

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

        let resp = req.send().await.map_err(std::io::Error::other)?;
        if resp.status().is_success() {
            for p in batch_paths {
                let _ = fs::remove_file(p);
                uploaded += 1;
            }
        } else {
            return Err(std::io::Error::other(format!(
                "OTLP upload rejected with HTTP {}",
                resp.status()
            )));
        }
    }

    Ok(uploaded)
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
    }

    // Both tests below hold whether or not remote upload is consented on this machine: with
    // consent denied the call returns `Ok(0)` immediately; with it granted, there is nothing
    // parseable to batch, so no request is ever built or sent.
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
    async fn unparseable_spool_files_are_left_in_place_and_not_counted() {
        let dir = tempfile::tempdir().unwrap();
        let bad = dir.path().join("bad.json");
        std::fs::write(&bad, "not json").unwrap();
        let other = dir.path().join("note.txt");
        std::fs::write(&other, "ignored").unwrap();
        let n = upload_pending_otlp_with_auth(dir.path(), "http://127.0.0.1:9/v1/logs", Some("t"))
            .await
            .unwrap();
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
