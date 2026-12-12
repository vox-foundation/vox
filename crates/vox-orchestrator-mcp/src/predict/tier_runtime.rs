//! The engine's tier hook: this host's own stored measurement decides what is served (PRED-02).
//!
//! `check` reads the per-host file on every call, so a file edited or deleted while the process
//! runs takes effect, and expiry is judged against the `now_ms` the caller passes. A host with no
//! valid measurement is `Unmeasured` for every kind; nothing here reads a claim about speed.

use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use vox_populi::mens::predict_base::PREDICT_BASE_PIN;
use vox_populi::mens::predict_tier::{Sharing, embedded_tiers};
use vox_populi::mens::predict_tier_policy::{
    HostKey, Invalid, Policy, Thresholds, Tier, detect_host, embedded, read_valid,
    tier_from_measurement,
};

use super::PredictKind;
pub use super::refusal::TierRefusal;
use super::route::{EndpointSource, PredictPrivacyCfg};

/// Wall-clock milliseconds since the Unix epoch (the clock the stored measurement uses).
#[must_use]
pub fn unix_ms() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| u64::try_from(d.as_millis()).unwrap_or(u64::MAX))
}

/// What the status surface reports about the tier (plan 08 builds its DTO from this).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TierStatus {
    /// `local-live`, `local-turn-end` or `off`; `off` also when unmeasured.
    pub tier: &'static str,
    pub measured: bool,
    /// Why the stored measurement was not trusted, when it was not.
    pub invalid: Option<&'static str>,
    pub measured_at_unix_ms: Option<u64>,
    /// S1's recorded verdict: `shared` or `dedicated` (D-664-1).
    pub sharing_verdict: &'static str,
    /// Where the measured endpoint came from: `configured`, `dedicated_default`, `shared_chat`.
    pub endpoint_source: &'static str,
}

fn invalid_slug(i: Invalid) -> &'static str {
    match i {
        Invalid::Missing => "missing",
        Invalid::Unreadable => "unreadable",
        Invalid::Schema => "schema",
        Invalid::HostKey => "host_key",
        Invalid::Thresholds => "thresholds",
        Invalid::Expired => "expired",
        Invalid::FromTheFuture => "from_the_future",
    }
}

/// Cheap to clone; clones share nothing mutable yet, and the engine's tier hook must own one
/// (`'static`).
#[derive(Clone)]
pub struct TierRuntime {
    /// `None` when the user data directory cannot be resolved: nothing is ever measured.
    dir: Option<PathBuf>,
    host: HostKey,
    thresholds: Thresholds,
    policy: Policy,
    source: EndpointSource,
}

impl TierRuntime {
    /// A runtime over an explicit state directory. Tests pass a temporary one.
    #[must_use]
    pub fn new(dir: &Path, host: HostKey) -> Self {
        let (thresholds, policy) = embedded();
        Self {
            dir: Some(dir.to_path_buf()),
            host,
            thresholds,
            policy,
            source: EndpointSource::Configured,
        }
    }

    #[must_use]
    pub fn with_endpoint_source(mut self, source: EndpointSource) -> Self {
        self.source = source;
        self
    }

    /// The process-wide runtime, keyed on this machine, the pinned base and the endpoint the
    /// privacy configuration resolved when it was first built (restart to change it). This is the
    /// only production place that resolves the user data directory; no test calls it.
    pub fn global() -> &'static Self {
        static GLOBAL: OnceLock<TierRuntime> = OnceLock::new();
        GLOBAL.get_or_init(|| {
            let cfg = PredictPrivacyCfg::from_env();
            let host = detect_host(PREDICT_BASE_PIN, &cfg.resolved_endpoint());
            let dir = vox_config::paths::data_dir().map(|d| d.join("predict"));
            let (thresholds, policy) = embedded();
            Self {
                dir,
                host,
                thresholds,
                policy,
                source: cfg.endpoint_source,
            }
        })
    }

    /// The tier this host's stored measurement earns, or why it earns none.
    fn tier(&self, now_ms: u64) -> Result<(Tier, u64), Invalid> {
        let dir = self.dir.as_deref().ok_or(Invalid::Missing)?;
        let file = read_valid(dir, &self.host, &self.thresholds, now_ms, &self.policy)?;
        let tier = tier_from_measurement(&file.measurement, &self.thresholds, &self.policy);
        Ok((tier, file.measured_at_unix_ms))
    }

    /// `live_ghost` is served only at `local-live`; the other two at `local-live` or
    /// `local-turn-end`. No valid measurement is `Unmeasured`, a measured slow host is `Off`.
    pub fn check(&self, kind: PredictKind, now_ms: u64) -> Result<&'static str, TierRefusal> {
        let (tier, _) = self.tier(now_ms).map_err(|_| TierRefusal::Unmeasured)?;
        match (kind, tier) {
            (_, Tier::LocalLive) => Ok(Tier::LocalLive.slug()),
            (PredictKind::LiveGhost, _) | (_, Tier::Off) => Err(TierRefusal::Off),
            (_, Tier::LocalTurnEnd) => Ok(Tier::LocalTurnEnd.slug()),
        }
    }

    #[must_use]
    pub fn status(&self, now_ms: u64) -> TierStatus {
        let (tier, invalid, at) = match self.tier(now_ms) {
            Ok((t, at)) => (t, None, Some(at)),
            Err(i) => (Tier::Off, Some(invalid_slug(i)), None),
        };
        TierStatus {
            tier: tier.slug(),
            measured: invalid.is_none(),
            invalid,
            measured_at_unix_ms: at,
            sharing_verdict: match embedded_tiers().sharing_verdict {
                Sharing::Shared => "shared",
                Sharing::Dedicated => "dedicated",
            },
            endpoint_source: self.source.slug(),
        }
    }
}

#[cfg(test)]
#[path = "tier_runtime_tests.rs"]
mod tests;
