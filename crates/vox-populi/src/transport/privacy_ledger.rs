//! Offline privacy guard and bounded outbound-attempt audit ledger (`CTRL-05`).
//!
//! When strict offline mode is enabled, [`validate_outbound_endpoint`] rejects any outbound target
//! that is not an explicit loopback address (`127.0.0.0/8`, `::1`, or `localhost`), as well as
//! userinfo `@` spoofing, enabled proxies, or enabled redirects. [`PrivacyLedger`] records every
//! outbound attempt (allowed and blocked) in a bounded in-memory ring buffer exposed at
//! `GET /v1/privacy/ledger`.

use std::collections::VecDeque;
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};
use std::sync::Mutex;
use std::sync::atomic::Ordering;

use axum::Json;
use axum::extract::State;
use serde::{Deserialize, Serialize};
use thiserror::Error;

/// Maximum number of entries retained in [`PrivacyLedger`].
pub const PRIVACY_LEDGER_CAP: usize = 1024;

/// Reason an outbound network attempt violated strict offline privacy policy.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Error)]
pub enum OfflineViolation {
    /// Endpoint string was empty or structurally malformed.
    #[error("invalid or empty outbound endpoint in offline mode: {target}")]
    InvalidOrEmptyEndpoint { target: String },
    /// Authority component contained userinfo (`@` or `%40`), which can spoof host parsing.
    #[error("userinfo '@' spoofing is forbidden in offline mode: {target}")]
    UserinfoSpoofing { target: String },
    /// Host did not resolve syntactically to `127.0.0.0/8`, `::1`, or `localhost`.
    #[error("non-loopback outbound host '{host}' blocked in offline mode: {target}")]
    NonLoopbackHost { target: String, host: String },
    /// Outbound HTTP/SOCKS proxies were enabled while offline mode is active.
    #[error("outbound proxies are forbidden in offline mode")]
    ProxiesEnabledInOfflineMode,
    /// Automatic HTTP redirects were enabled while offline mode is active.
    #[error("outbound redirects are forbidden in offline mode")]
    RedirectsEnabledInOfflineMode,
}

const PROXY_ENV_VARS: &[&str] = &[
    "HTTP_PROXY",
    "http_proxy",
    "HTTPS_PROXY",
    "https_proxy",
    "ALL_PROXY",
    "all_proxy",
];

fn env_proxy_configured() -> bool {
    PROXY_ENV_VARS.iter().any(|name| {
        std::env::var(name)
            .ok()
            .is_some_and(|val| !val.trim().is_empty())
    })
}

/// Strict offline mode from the environment: `VOX_POPULI_OFFLINE=1|true|yes` (set by `--offline`; `CTRL-05`).
#[must_use]
pub fn offline_from_env() -> bool {
    std::env::var("VOX_POPULI_OFFLINE")
        .is_ok_and(|v| matches!(v.trim().to_ascii_lowercase().as_str(), "1" | "true" | "yes"))
}

/// Validate an outbound URL or `host[:port]` endpoint against strict offline policy.
///
/// When `offline == false`, returns `Ok(())`.
/// When `offline == true`, allows **only** loopback targets (`127.0.0.0/8`, `::1`, `localhost`),
/// rejects enabled proxies (including `HTTP_PROXY`/`HTTPS_PROXY`/`ALL_PROXY` env vars) or redirects,
/// rejects userinfo (`@` / `%40`) in the authority, rejects control/whitespace characters anywhere in
/// the target, rejects backslashes in the authority, and rejects obfuscated/non-loopback hosts.
pub fn validate_outbound_endpoint(
    url_or_addr: &str,
    offline: bool,
    proxies_enabled: bool,
    redirects_enabled: bool,
) -> Result<(), OfflineViolation> {
    if !offline {
        return Ok(());
    }
    if proxies_enabled || env_proxy_configured() {
        return Err(OfflineViolation::ProxiesEnabledInOfflineMode);
    }
    if redirects_enabled {
        return Err(OfflineViolation::RedirectsEnabledInOfflineMode);
    }

    let trimmed = url_or_addr.trim();
    if trimmed.is_empty()
        || trimmed
            .chars()
            .any(|c| c.is_ascii_control() || c.is_whitespace())
    {
        return Err(OfflineViolation::InvalidOrEmptyEndpoint {
            target: url_or_addr.to_string(),
        });
    }

    let after_scheme = if let Some((scheme, rest)) = trimmed.split_once("://") {
        if scheme.is_empty()
            || !scheme
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'+' | b'-' | b'.'))
        {
            return Err(OfflineViolation::InvalidOrEmptyEndpoint {
                target: url_or_addr.to_string(),
            });
        }
        rest
    } else if let Some(rest) = trimmed.strip_prefix("//") {
        rest
    } else {
        trimmed
    };

    let authority_end = after_scheme
        .find(['/', '?', '#'])
        .unwrap_or(after_scheme.len());
    let authority = &after_scheme[..authority_end];

    if authority.is_empty()
        || authority.contains('\\')
        || authority.to_ascii_lowercase().contains("%5c")
    {
        return Err(OfflineViolation::InvalidOrEmptyEndpoint {
            target: url_or_addr.to_string(),
        });
    }

    if authority.contains('@') || authority.to_ascii_lowercase().contains("%40") {
        return Err(OfflineViolation::UserinfoSpoofing {
            target: url_or_addr.to_string(),
        });
    }

    let host = extract_host(authority).ok_or_else(|| OfflineViolation::InvalidOrEmptyEndpoint {
        target: url_or_addr.to_string(),
    })?;

    if is_strict_loopback_host(host) {
        Ok(())
    } else {
        Err(OfflineViolation::NonLoopbackHost {
            target: url_or_addr.to_string(),
            host: host.to_string(),
        })
    }
}

fn extract_host(authority: &str) -> Option<&str> {
    if let Some(after_open) = authority.strip_prefix('[') {
        let close_idx = after_open.find(']')?;
        let inside = &after_open[..close_idx];
        let rest = &after_open[close_idx + 1..];
        if !rest.is_empty() {
            let port_str = rest.strip_prefix(':')?;
            if port_str.is_empty() || port_str.parse::<u16>().is_err() {
                return None;
            }
        }
        // Bracketed authority must be a syntactically valid IPv6 literal.
        inside.parse::<Ipv6Addr>().ok()?;
        return Some(inside);
    }

    if authority.parse::<IpAddr>().is_ok() {
        return Some(authority);
    }

    if let Some((host, port_str)) = authority.rsplit_once(':') {
        if host.is_empty()
            || host.contains(':')
            || port_str.is_empty()
            || port_str.parse::<u16>().is_err()
        {
            return None;
        }
        return Some(host);
    }

    Some(authority)
}

fn is_strict_loopback_host(host: &str) -> bool {
    if host.eq_ignore_ascii_case("localhost") {
        return true;
    }
    // Reject octal/hex/single-integer IPv4 obfuscation (Rust Ipv4Addr::from_str rejects leading zeros,
    // hex, and single integers, and we also reject any numeric/octal/hex dotted form explicitly).
    if let Ok(v4) = host.parse::<Ipv4Addr>() {
        return v4.is_loopback();
    }
    if let Ok(v6) = host.parse::<Ipv6Addr>() {
        // Explicitly reject IPv4-mapped IPv6 variants (e.g. ::ffff:7f00:1, ::ffff:10.0.0.1).
        if v6.to_ipv4_mapped().is_some() {
            return false;
        }
        return v6.is_loopback();
    }
    false
}

/// Redact userinfo (`user:pass@`) and query/fragment tokens (`?token=...`, `#...`) before storing
/// a destination string in [`PrivacyLedgerEntry`].
fn redact_destination(raw: &str) -> String {
    let trimmed = raw.trim();
    let (prefix, rest) = if let Some(idx) = trimmed.find("://") {
        (&trimmed[..idx + 3], &trimmed[idx + 3..])
    } else if let Some(stripped) = trimmed.strip_prefix("//") {
        ("//", stripped)
    } else {
        ("", trimmed)
    };

    let authority_end = rest.find(['/', '?', '#']).unwrap_or(rest.len());
    let authority = &rest[..authority_end];
    let tail = &rest[authority_end..];

    let redacted_auth = if let Some((_, host_part)) = authority.rsplit_once('@') {
        format!("[REDACTED]@{host_part}")
    } else {
        let lower_auth = authority.to_ascii_lowercase();
        if let Some(pos) = lower_auth.rfind("%40") {
            format!("[REDACTED]@{}", &authority[pos + 3..])
        } else {
            authority.to_string()
        }
    };

    let redacted_tail = match tail.find(['?', '#']) {
        Some(q_idx) => {
            let sep = &tail[q_idx..q_idx + 1];
            format!("{}{}[REDACTED]", &tail[..q_idx], sep)
        }
        None => tail.to_string(),
    };

    let combined = format!("{prefix}{redacted_auth}{redacted_tail}");
    combined
        .chars()
        .map(|c| {
            if c.is_ascii_control() || c.is_whitespace() {
                ' '
            } else {
                c
            }
        })
        .collect()
}

/// One recorded outbound attempt in [`PrivacyLedger`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PrivacyLedgerEntry {
    /// Monotonic 1-based sequence number assigned at record time.
    pub seq: u64,
    /// Unix epoch milliseconds when the attempt was recorded.
    pub timestamp_unix_ms: u64,
    /// Destination URL or socket address.
    pub destination: String,
    /// Short operation label (e.g. `"federation_announce"` or `"llm_infer"`).
    pub purpose: String,
    /// Payload size in bytes.
    pub payload_bytes: usize,
    /// First 16 lowercase hex chars of the BLAKE3 digest of the payload.
    pub payload_blake3_prefix: String,
    /// Whether strict offline mode was active for this attempt.
    pub offline_mode: bool,
    /// Whether the attempt passed the offline guard.
    pub allowed: bool,
    /// Reason the attempt was blocked, when `allowed == false`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub block_reason: Option<String>,
}

/// Response body returned by `GET /v1/privacy/ledger`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PrivacyLedgerResponse {
    /// Current state of the control plane's `offline_mode` flag.
    pub offline_mode: bool,
    /// Retained ledger entries (up to [`PRIVACY_LEDGER_CAP`], oldest-to-newest).
    pub entries: Vec<PrivacyLedgerEntry>,
    /// Total number of attempts recorded since process/state creation.
    pub total_recorded: u64,
}

#[derive(Debug, Default)]
struct PrivacyLedgerInner {
    entries: VecDeque<PrivacyLedgerEntry>,
    total_recorded: u64,
}

/// Thread-safe bounded ring buffer of outbound privacy-guard decisions.
#[derive(Debug, Default)]
pub struct PrivacyLedger {
    inner: Mutex<PrivacyLedgerInner>,
}

impl PrivacyLedger {
    /// Create a new empty ledger.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Validate an outbound endpoint and record both allowed and blocked attempts.
    pub fn record_attempt(
        &self,
        destination: &str,
        purpose: &str,
        payload: &[u8],
        offline: bool,
        proxies_enabled: bool,
        redirects_enabled: bool,
    ) -> Result<(), OfflineViolation> {
        let validation =
            validate_outbound_endpoint(destination, offline, proxies_enabled, redirects_enabled);
        let full_hex = vox_crypto::hex_encode(&vox_crypto::secure_hash(payload));
        let payload_blake3_prefix = full_hex[..16].to_string();
        let timestamp_unix_ms = crate::now_ms();
        let redacted_destination = redact_destination(destination);

        let (allowed, block_reason) = match &validation {
            Ok(()) => (true, None),
            Err(err) => {
                let raw_msg = err.to_string();
                let sanitized_msg = if destination.is_empty() {
                    raw_msg
                } else {
                    raw_msg.replace(destination, &redacted_destination)
                };
                (false, Some(sanitized_msg))
            }
        };

        let mut guard = self
            .inner
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        guard.total_recorded = guard.total_recorded.saturating_add(1);
        let seq = guard.total_recorded;
        if guard.entries.len() >= PRIVACY_LEDGER_CAP {
            guard.entries.pop_front();
        }
        guard.entries.push_back(PrivacyLedgerEntry {
            seq,
            timestamp_unix_ms,
            destination: redacted_destination,
            purpose: purpose.to_string(),
            payload_bytes: payload.len(),
            payload_blake3_prefix,
            offline_mode: offline,
            allowed,
            block_reason,
        });
        drop(guard);

        validation
    }

    /// Snapshot all retained entries along with total recorded count and current `offline_mode`.
    #[must_use]
    pub fn snapshot(&self, offline_mode: bool) -> PrivacyLedgerResponse {
        let guard = self
            .inner
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        PrivacyLedgerResponse {
            offline_mode,
            entries: guard.entries.iter().cloned().collect(),
            total_recorded: guard.total_recorded,
        }
    }

    /// Number of entries currently retained in memory.
    #[must_use]
    pub fn len(&self) -> usize {
        self.inner
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .entries
            .len()
    }

    /// Whether the ledger currently holds zero entries.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// Monotonic count of all recorded attempts (including evicted entries).
    #[must_use]
    pub fn total_recorded(&self) -> u64 {
        self.inner
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .total_recorded
    }
}

/// Process-wide ledger. `PopuliTransportState::new_for_serve` serves this one at
/// `GET /v1/privacy/ledger`, and in-process outbound clients (external MCP) record into it,
/// so their egress shows up in the served ledger. ponytail: same-process only; a separate
/// MCP daemon needs its own endpoint or a shared store.
#[must_use]
pub fn process_ledger() -> std::sync::Arc<PrivacyLedger> {
    static LEDGER: std::sync::OnceLock<std::sync::Arc<PrivacyLedger>> = std::sync::OnceLock::new();
    LEDGER.get_or_init(Default::default).clone()
}

/// Axum handler for `GET /v1/privacy/ledger`.
pub(super) async fn privacy_ledger_handler(
    State(st): State<super::PopuliTransportState>,
) -> Json<PrivacyLedgerResponse> {
    let offline = st.offline_mode.load(Ordering::SeqCst);
    Json(st.privacy_ledger.snapshot(offline))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serial_test::serial;

    /// CI runs tests behind a dead egress proxy (`HTTP_PROXY=127.0.0.1:9`), which the offline
    /// guard correctly rejects. Tests that need a clean environment hold this for their scope.
    struct ProxyEnvCleared(Vec<(&'static str, Option<String>)>);

    impl ProxyEnvCleared {
        fn new() -> Self {
            let saved = PROXY_ENV_VARS
                .iter()
                .map(|k| (*k, std::env::var(k).ok()))
                .collect();
            for k in PROXY_ENV_VARS {
                #[allow(unsafe_code)]
                unsafe {
                    std::env::remove_var(k);
                }
            }
            Self(saved)
        }
    }

    impl Drop for ProxyEnvCleared {
        fn drop(&mut self) {
            for (k, v) in self.0.drain(..) {
                if let Some(v) = v {
                    #[allow(unsafe_code)]
                    unsafe {
                        std::env::set_var(k, v);
                    }
                }
            }
        }
    }

    #[test]
    #[serial]
    fn offline_guard_allows_loopback_variants() {
        let _env = ProxyEnvCleared::new();
        for ok in [
            "127.0.0.1",
            "127.0.0.1:9847",
            "http://127.0.0.1:9847/v1/populi/nodes",
            "https://127.0.1.42:8443/api",
            "::1",
            "[::1]",
            "[::1]:9847",
            "http://[::1]:9847/health",
            "localhost",
            "http://localhost:3000/v1/chat",
            "https://LOCALHOST/users/@alice",
        ] {
            assert_eq!(
                validate_outbound_endpoint(ok, true, false, false),
                Ok(()),
                "expected loopback allowed for {ok}"
            );
        }
    }

    #[test]
    #[serial]
    fn offline_guard_rejects_userinfo_proxies_redirects_and_non_loopback() {
        let _env = ProxyEnvCleared::new();
        assert!(matches!(
            validate_outbound_endpoint("http://127.0.0.1@evil.com/steal", true, false, false),
            Err(OfflineViolation::UserinfoSpoofing { .. })
        ));
        assert!(matches!(
            validate_outbound_endpoint("http://user:pass@localhost:8080", true, false, false),
            Err(OfflineViolation::UserinfoSpoofing { .. })
        ));
        assert!(matches!(
            validate_outbound_endpoint("http://127.0.0.1%40evil.com", true, false, false),
            Err(OfflineViolation::UserinfoSpoofing { .. })
        ));
        assert_eq!(
            validate_outbound_endpoint("http://127.0.0.1:9847", true, true, false),
            Err(OfflineViolation::ProxiesEnabledInOfflineMode)
        );
        assert_eq!(
            validate_outbound_endpoint("http://127.0.0.1:9847", true, false, true),
            Err(OfflineViolation::RedirectsEnabledInOfflineMode)
        );
        for bad in [
            "",
            "   ",
            "https://api.openai.com/v1/chat/completions",
            "http://169.254.169.254/latest/meta-data/",
            "http://0.0.0.0:9847",
            "http://[::]:9847",
            "http://[::ffff:127.0.0.1]:8080",
            "http://[::ffff:7f00:1]:8080",
            "http://[::ffff:10.0.0.1]:8080",
            "http://0177.0.0.1/exfil",
            "http://0x7f000001/exfil",
            "http://2130706433/exfil",
            "http://localhost.evil.com/exfil",
            "http://127.1/exfil",
            "http://127.0.0.1\\@evil.com",
            "http://127.0.0.1:9847/path\nInjected: 1",
            "http://127.0.0.1:9847/path with space",
        ] {
            assert!(
                validate_outbound_endpoint(bad, true, false, false).is_err(),
                "expected offline guard rejection for {bad}"
            );
        }
    }

    #[test]
    #[serial]
    fn offline_guard_rejects_proxy_env_vars() {
        for var in ["HTTP_PROXY", "https_proxy", "ALL_PROXY"] {
            #[allow(unsafe_code)]
            unsafe {
                std::env::set_var(var, "http://127.0.0.1:8888");
            }
            let res = validate_outbound_endpoint("http://127.0.0.1:9847", true, false, false);
            #[allow(unsafe_code)]
            unsafe {
                std::env::remove_var(var);
            }
            assert_eq!(
                res,
                Err(OfflineViolation::ProxiesEnabledInOfflineMode),
                "expected proxy env var {var} to be rejected in offline mode"
            );
        }
    }

    #[test]
    fn ledger_redacts_userinfo_and_query_fragment_tokens() {
        let ledger = PrivacyLedger::new();
        let _ = ledger.record_attempt(
            "https://alice:supersecret@api.example.com/v1/infer?api_key=sk-123#frag-tok",
            "redact_test",
            b"payload",
            true,
            false,
            false,
        );
        let snap = ledger.snapshot(true);
        assert_eq!(snap.entries.len(), 1);
        let entry = &snap.entries[0];
        assert!(!entry.destination.contains("supersecret"));
        assert!(!entry.destination.contains("alice"));
        assert!(!entry.destination.contains("sk-123"));
        assert!(!entry.destination.contains("frag-tok"));
        assert!(entry.destination.contains("[REDACTED]"));
        if let Some(reason) = &entry.block_reason {
            assert!(!reason.contains("supersecret"));
            assert!(!reason.contains("sk-123"));
        }
    }

    #[test]
    fn non_offline_allows_remote_endpoints() {
        assert_eq!(
            validate_outbound_endpoint("https://api.openai.com/v1/responses", false, true, true),
            Ok(())
        );
    }

    #[test]
    #[serial]
    fn ledger_records_allowed_and_blocked_and_caps_at_1024() {
        let _env = ProxyEnvCleared::new();
        let ledger = PrivacyLedger::new();
        assert!(ledger.is_empty());

        let ok_res = ledger.record_attempt(
            "http://127.0.0.1:9847/v1/populi/nodes",
            "loopback_poll",
            b"hello-loopback",
            true,
            false,
            false,
        );
        assert!(ok_res.is_ok());

        let err_res = ledger.record_attempt(
            "https://evil.example/leak",
            "exfil_attempt",
            b"secret-payload",
            true,
            false,
            false,
        );
        assert!(err_res.is_err());

        let snap = ledger.snapshot(true);
        assert!(snap.offline_mode);
        assert_eq!(snap.total_recorded, 2);
        assert_eq!(snap.entries.len(), 2);
        assert!(snap.entries[0].allowed);
        assert_eq!(snap.entries[0].block_reason, None);
        assert_eq!(snap.entries[0].payload_blake3_prefix.len(), 16);
        assert!(!snap.entries[1].allowed);
        assert!(snap.entries[1].block_reason.is_some());
        assert_eq!(snap.entries[1].payload_bytes, b"secret-payload".len());

        for i in 0..1028u32 {
            let _ = ledger.record_attempt(
                "http://127.0.0.1:9847/ping",
                "cap_test",
                &i.to_le_bytes(),
                true,
                false,
                false,
            );
        }
        let capped = ledger.snapshot(true);
        assert_eq!(capped.total_recorded, 1030);
        assert_eq!(capped.entries.len(), PRIVACY_LEDGER_CAP);
        assert_eq!(capped.entries.first().map(|e| e.seq), Some(7));
        assert_eq!(capped.entries.last().map(|e| e.seq), Some(1030));
    }
}
