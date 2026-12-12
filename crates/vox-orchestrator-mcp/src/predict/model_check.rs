//! Served-model identity check (T-664-33).
//!
//! The tier and the offline result describe the pinned base. Before a request is sent, the
//! endpoint's own model list must contain the name that base is served under; otherwise some
//! other model is answering and nothing is sent. The check carries no user text: it is one GET
//! of the listing against a loopback endpoint, and its outcome is cached per endpoint.

use std::collections::{HashMap, VecDeque};
use std::sync::Mutex;
use std::time::Duration;

use super::route::is_loopback_base_url;

const MAX_ENDPOINTS: usize = 16;
/// How long a confirmation is trusted.
pub const POSITIVE_TTL_MS: u64 = 60_000;
/// How long a mismatch or an unreadable answer is remembered (short, so a restart is noticed).
pub const NEGATIVE_TTL_MS: u64 = 5_000;
const MAX_LISTING_BYTES: usize = 1 << 20;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ModelCheck {
    /// The endpoint lists the expected model.
    Confirmed,
    /// The listing was readable and does not contain it.
    Mismatch,
    /// The listing could not be read (transport, status, parse) or the endpoint is not loopback.
    Unverified,
}

impl ModelCheck {
    fn ttl_ms(self) -> u64 {
        match self {
            Self::Confirmed => POSITIVE_TTL_MS,
            Self::Mismatch | Self::Unverified => NEGATIVE_TTL_MS,
        }
    }
}

#[derive(Debug, Default)]
struct Inner {
    entries: HashMap<String, (ModelCheck, u64)>,
    order: VecDeque<String>,
}

/// Per-endpoint outcomes with an expiry; at most [`MAX_ENDPOINTS`] endpoints. Time is passed in.
#[derive(Debug, Default)]
pub struct ModelCheckCache {
    inner: Mutex<Inner>,
}

impl ModelCheckCache {
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, Inner> {
        self.inner
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    fn get(&self, endpoint: &str, now_ms: u64) -> Option<ModelCheck> {
        let mut g = self.lock();
        let (check, at) = *g.entries.get(endpoint)?;
        if now_ms.saturating_sub(at) >= check.ttl_ms() {
            g.entries.remove(endpoint);
            g.order.retain(|k| k != endpoint);
            return None;
        }
        Some(check)
    }

    fn put(&self, endpoint: &str, check: ModelCheck, now_ms: u64) {
        let mut g = self.lock();
        if g.entries
            .insert(endpoint.to_string(), (check, now_ms))
            .is_none()
        {
            g.order.push_back(endpoint.to_string());
        }
        while g.entries.len() > MAX_ENDPOINTS {
            let Some(oldest) = g.order.pop_front() else {
                break;
            };
            g.entries.remove(&oldest);
        }
    }

    #[must_use]
    pub fn len(&self) -> usize {
        self.lock().entries.len()
    }

    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }
}

/// Whether a `/v1/models` body lists `expected`. `None` when the body is not the expected shape.
fn listing_contains(body: &[u8], expected: &str) -> Option<bool> {
    let v: serde_json::Value = serde_json::from_slice(body).ok()?;
    let data = v.get("data")?.as_array()?;
    Some(
        data.iter()
            .any(|m| m.get("id").and_then(|id| id.as_str()) == Some(expected)),
    )
}

/// One client for every check: the endpoint is plain-http loopback, so no TLS roots are loaded
/// (loading them blocks a worker thread for a long time on a cold start) and no proxy applies.
static CLIENT: std::sync::LazyLock<Option<reqwest::Client>> = std::sync::LazyLock::new(|| {
    reqwest::Client::builder()
        .no_proxy()
        .tls_built_in_root_certs(false)
        .build()
        .ok()
});

async fn fetch_listing(endpoint: &str, deadline: Duration) -> Option<Vec<u8>> {
    let resp = CLIENT
        .as_ref()?
        .get(format!("{}/v1/models", endpoint.trim_end_matches('/')))
        .timeout(deadline)
        .send()
        .await
        .ok()?;
    if !resp.status().is_success() {
        return None;
    }
    let bytes = resp.bytes().await.ok()?;
    (bytes.len() <= MAX_LISTING_BYTES).then(|| bytes.to_vec())
}

/// Confirm that `endpoint` serves `expected_served_name`. A non-loopback endpoint is
/// `Unverified` without any request. Nothing but the endpoint is sent.
pub async fn verify(
    endpoint: &str,
    expected_served_name: &str,
    now_ms: u64,
    cache: &ModelCheckCache,
    deadline: Duration,
) -> ModelCheck {
    let endpoint = endpoint.trim().trim_end_matches('/');
    if !is_loopback_base_url(endpoint) {
        return ModelCheck::Unverified;
    }
    if let Some(hit) = cache.get(endpoint, now_ms) {
        return hit;
    }
    let check = match fetch_listing(endpoint, deadline).await {
        None => ModelCheck::Unverified,
        Some(body) => match listing_contains(&body, expected_served_name) {
            Some(true) => ModelCheck::Confirmed,
            Some(false) => ModelCheck::Mismatch,
            None => ModelCheck::Unverified,
        },
    };
    cache.put(endpoint, check, now_ms);
    check
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_listing_must_contain_the_exact_served_name() {
        let ok = br#"{"object":"list","data":[{"id":"other"},{"id":"qwen3.5-0.8b"}]}"#;
        assert_eq!(listing_contains(ok, "qwen3.5-0.8b"), Some(true));
        assert_eq!(
            listing_contains(ok, "qwen3.5"),
            Some(false),
            "no prefix match"
        );
        assert_eq!(
            listing_contains(ok, "QWEN3.5-0.8B"),
            Some(false),
            "no case folding"
        );
        assert_eq!(listing_contains(br#"{"data":[]}"#, "x"), Some(false));
    }

    #[test]
    fn an_unreadable_listing_is_not_a_mismatch() {
        for bad in [
            &b""[..],
            b"not json",
            br#"{"models":[]}"#,
            br#"{"data":"x"}"#,
        ] {
            assert_eq!(listing_contains(bad, "x"), None);
        }
    }

    #[test]
    fn entries_expire_by_outcome_and_the_table_is_bounded() {
        let c = ModelCheckCache::new();
        c.put("http://127.0.0.1:1", ModelCheck::Confirmed, 0);
        c.put("http://127.0.0.1:2", ModelCheck::Mismatch, 0);
        assert_eq!(
            c.get("http://127.0.0.1:1", POSITIVE_TTL_MS - 1),
            Some(ModelCheck::Confirmed)
        );
        assert_eq!(c.get("http://127.0.0.1:1", POSITIVE_TTL_MS), None);
        assert_eq!(
            c.get("http://127.0.0.1:2", NEGATIVE_TTL_MS - 1),
            Some(ModelCheck::Mismatch)
        );
        assert_eq!(c.get("http://127.0.0.1:2", NEGATIVE_TTL_MS), None);
        for i in 0..40 {
            c.put(
                &format!("http://127.0.0.1:{}", 100 + i),
                ModelCheck::Confirmed,
                0,
            );
        }
        assert_eq!(c.len(), MAX_ENDPOINTS);
        assert!(c.get("http://127.0.0.1:100", 1).is_none(), "oldest dropped");
        assert!(c.get("http://127.0.0.1:139", 1).is_some());
    }

    #[tokio::test]
    async fn a_non_loopback_endpoint_is_refused_without_a_request() {
        let c = ModelCheckCache::new();
        for ep in [
            "http://192.168.1.5:8080",
            "https://api.example.com",
            "not a url",
            "",
        ] {
            assert_eq!(
                verify(ep, "x", 0, &c, Duration::from_millis(200)).await,
                ModelCheck::Unverified,
                "{ep}"
            );
        }
        assert!(c.is_empty(), "a refused endpoint is not cached");
    }
}
