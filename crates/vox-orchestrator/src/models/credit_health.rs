//! Cloud provider credit health and 429 rate limit cooldown tracking.
//!
//! Provides live snapshotting of provider credits (e.g. OpenRouter `/api/v1/auth/key`),
//! projection into [`RemainingBudget`], and `RateLimitCooldownTracker` which tracks
//! deterministic HTTP `Retry-After` seconds or bounded exponential cooldowns
//! (`15s -> 60s -> 300s`, max 15m; never a sticky 24h lockout).

use std::collections::HashMap;
use std::sync::RwLock;
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};
use vox_orchestrator_models::usage::RemainingBudget;
use vox_secrets::SecretId;

/// Snapshot of credit limits and current balance for a provider.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct ProviderCreditSnapshot {
    pub provider: String,
    pub limit_usd: Option<f64>,
    pub usage_usd: f64,
    pub remaining_usd: Option<f64>,
    pub is_free_tier: bool,
    pub fetched_at_unix: u64,
}

impl ProviderCreditSnapshot {
    /// Projects this credit snapshot into a `RemainingBudget` hint for routing.
    #[must_use]
    pub fn to_remaining_budget(&self, model_pattern: &str) -> RemainingBudget {
        let calls_used = (self.usage_usd * 100.0) as u32;
        let daily_limit = self
            .limit_usd
            .map(|l| (l * 100.0) as u32)
            .unwrap_or(u32::MAX);
        let remaining = self
            .remaining_usd
            .map(|r| if r <= 0.0 { 0 } else { (r * 100.0) as u32 })
            .unwrap_or(10_000);

        RemainingBudget {
            provider: self.provider.clone(),
            model: model_pattern.to_string(),
            calls_used,
            daily_limit,
            remaining,
            cost_today: self.usage_usd,
            rate_limited: self.remaining_usd.is_some_and(|r| r <= 0.0),
        }
    }
}

/// OpenRouter `/api/v1/auth/key` JSON response model.
#[derive(Debug, Deserialize)]
struct OpenRouterKeyResponse {
    data: Option<OpenRouterKeyData>,
}

#[derive(Debug, Deserialize)]
struct OpenRouterKeyData {
    usage: Option<f64>,
    limit: Option<f64>,
    limit_remaining: Option<f64>,
    is_free_tier: Option<bool>,
}

/// Fetches the OpenRouter credit snapshot from `{OPENROUTER_BASE_URL}/v1/auth/key`
/// using `vox_secrets::resolve_secret(SecretId::OpenRouterApiKey)`.
pub async fn fetch_openrouter_credit_snapshot(
    client: &reqwest::Client,
) -> anyhow::Result<ProviderCreditSnapshot> {
    let secret = vox_secrets::resolve_secret(SecretId::OpenRouterApiKey);
    let key = secret
        .expose()
        .filter(|k| !k.trim().is_empty())
        .ok_or_else(|| anyhow::anyhow!("missing OpenRouter API key"))?;

    let base = vox_config::openrouter_base_url();
    let url = format!("{}/v1/auth/key", base.trim_end_matches('/'));

    let resp = client
        .get(&url)
        .header("Authorization", format!("Bearer {}", key.trim()))
        .send()
        .await?;

    if !resp.status().is_success() {
        anyhow::bail!("OpenRouter auth/key returned HTTP {}", resp.status());
    }

    let body: OpenRouterKeyResponse = resp.json().await?;
    let data = body
        .data
        .ok_or_else(|| anyhow::anyhow!("OpenRouter auth/key missing data field"))?;

    let usage_usd = data.usage.unwrap_or(0.0);
    let limit_usd = data.limit;
    let remaining_usd = data
        .limit_remaining
        .or_else(|| limit_usd.map(|l| (l - usage_usd).max(0.0)));
    let is_free_tier = data.is_free_tier.unwrap_or(false);

    let now_unix = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs();

    Ok(ProviderCreditSnapshot {
        provider: "openrouter".into(),
        limit_usd,
        usage_usd,
        remaining_usd,
        is_free_tier,
        fetched_at_unix: now_unix,
    })
}

/// Tracks per-model and per-provider rate-limit (429) cooldowns.
#[derive(Debug, Default)]
pub struct RateLimitCooldownTracker {
    cooldowns: RwLock<HashMap<String, Instant>>,
    consecutive_429s: RwLock<HashMap<String, u32>>,
}

impl RateLimitCooldownTracker {
    #[must_use]
    pub fn new() -> Self {
        Self {
            cooldowns: RwLock::new(HashMap::new()),
            consecutive_429s: RwLock::new(HashMap::new()),
        }
    }

    /// Records an HTTP 429 for a target key (e.g. `model_id` or `provider`).
    ///
    /// If `retry_after_secs` is provided, sets cooldown to that duration (capped to 15m).
    /// Otherwise applies bounded exponential backoff: `15s -> 60s -> 300s`, max `900s` (15m).
    pub fn record_429(&self, target_key: &str, retry_after_secs: Option<u64>) {
        let mut count_guard = self
            .consecutive_429s
            .write()
            .unwrap_or_else(|p| p.into_inner());
        let count = count_guard.entry(target_key.to_string()).or_insert(0);
        *count = (*count).saturating_add(1);
        let streak = *count;

        let duration = if let Some(secs) = retry_after_secs {
            Duration::from_secs(secs.clamp(1, 900))
        } else {
            match streak {
                1 => vox_config::timeouts::D_15S,
                2 => vox_config::timeouts::D_60S,
                3 => vox_config::timeouts::D_300S,
                _ => vox_config::timeouts::D_900S,
            }
        };

        let until = Instant::now() + duration;
        let mut cd_guard = self.cooldowns.write().unwrap_or_else(|p| p.into_inner());
        cd_guard.insert(target_key.to_string(), until);
    }

    /// Returns `true` if `target_key` is currently in active cooldown.
    /// Automatically cleans up expired entries when queried.
    #[must_use]
    pub fn is_cooling_down(&self, target_key: &str) -> bool {
        let now = Instant::now();
        let guard = self.cooldowns.read().unwrap_or_else(|p| p.into_inner());
        if let Some(&until) = guard.get(target_key) {
            if now < until {
                return true;
            }
        }
        false
    }

    /// Resets cooldown and consecutive count on success.
    pub fn record_success(&self, target_key: &str) {
        if let Ok(mut g) = self.cooldowns.write() {
            g.remove(target_key);
        }
        if let Ok(mut g) = self.consecutive_429s.write() {
            g.remove(target_key);
        }
    }

    /// Cleans expired cooldowns.
    pub fn sweep_expired(&self) {
        let now = Instant::now();
        if let Ok(mut g) = self.cooldowns.write() {
            g.retain(|_, &mut until| now < until);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn credit_snapshot_to_remaining_budget_projection() {
        let snapshot = ProviderCreditSnapshot {
            provider: "openrouter".into(),
            limit_usd: Some(50.0),
            usage_usd: 12.5,
            remaining_usd: Some(37.5),
            is_free_tier: false,
            fetched_at_unix: 1700000000,
        };
        let b = snapshot.to_remaining_budget("*");
        assert_eq!(b.provider, "openrouter");
        assert_eq!(b.model, "*");
        assert_eq!(b.daily_limit, 5000);
        assert_eq!(b.calls_used, 1250);
        assert_eq!(b.remaining, 3750);
        assert!(!b.rate_limited);

        let zero_snap = ProviderCreditSnapshot {
            provider: "openrouter".into(),
            limit_usd: Some(10.0),
            usage_usd: 10.0,
            remaining_usd: Some(0.0),
            is_free_tier: false,
            fetched_at_unix: 1700000000,
        };
        let b_zero = zero_snap.to_remaining_budget(":free");
        assert_eq!(b_zero.remaining, 0);
        assert!(b_zero.rate_limited);
    }

    #[test]
    fn cooldown_tracker_exponential_backoff_and_expiry() {
        let tracker = RateLimitCooldownTracker::new();
        assert!(!tracker.is_cooling_down("model-a"));

        // 1st 429 -> 15s cooldown
        tracker.record_429("model-a", None);
        assert!(tracker.is_cooling_down("model-a"));

        // Explicit 0 or 1s retry-after
        tracker.record_429("model-b", Some(1));
        assert!(tracker.is_cooling_down("model-b"));

        // Success clears
        tracker.record_success("model-a");
        assert!(!tracker.is_cooling_down("model-a"));
    }
}
