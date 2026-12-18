//! The per-host latency tier of the prediction engine (PRED-02, D-664-4).
//!
//! The budgets and the policy numbers come from the tracked tiers file (plan 664-01 wrote the
//! budgets, this plan the `policy` section). The tier of a host is a pure function of that host's
//! own stored measurement, and every measurement that cannot be trusted - missing, unreadable,
//! expired, from the future, taken for another host key or under other budgets - is `Off`.
//! Nothing here reads a flag or an environment claim about speed.

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use super::frozen_baselines::blake3_hex;
use super::predict_tier::{Percentiles, Tiers, embedded_tiers};

/// Schema id of the per-host state file.
pub const TIER_STATE_SCHEMA: &str = "vox_predict_tier_state_v1";
/// File name of the per-host state, inside the state directory.
pub const TIER_STATE_FILE: &str = "predict-tier-state.json";
/// Separator that cannot occur in any host-key field.
const SEP: char = '\u{1f}';

/// Runtime policy numbers, the `policy` section of the tiers file. The file is strict.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Policy {
    /// A measurement with fewer samples per cell than this is `Off`.
    pub min_samples: u32,
    pub benchmark_samples: u32,
    pub benchmark_warmup: u32,
    pub measurement_ttl_hours: u32,
    /// Consecutive live requests over the live budget that demote a live host.
    pub demote_after_consecutive_over_budget: u32,
    pub benchmark_retry_backoff_secs: u32,
}

impl Policy {
    /// Internal consistency, checked by `check_tiers`: a benchmark must be able to satisfy the
    /// minimum it is judged against, and no number may be zero.
    pub fn check(&self) -> Result<(), String> {
        let zero = [
            ("min_samples", self.min_samples),
            ("benchmark_samples", self.benchmark_samples),
            ("measurement_ttl_hours", self.measurement_ttl_hours),
            (
                "demote_after_consecutive_over_budget",
                self.demote_after_consecutive_over_budget,
            ),
            (
                "benchmark_retry_backoff_secs",
                self.benchmark_retry_backoff_secs,
            ),
        ];
        if let Some((name, _)) = zero.iter().find(|(_, v)| *v == 0) {
            return Err(format!("policy.{name} must be at least 1"));
        }
        if self.benchmark_samples < self.min_samples {
            return Err("policy.benchmark_samples is below policy.min_samples".into());
        }
        Ok(())
    }

    fn ttl_ms(&self) -> u64 {
        u64::from(self.measurement_ttl_hours) * 3_600_000
    }
}

/// The two budgets in milliseconds. `None` is the tiers file's `null`: no valid budget exists.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Thresholds {
    pub live_p95_ttft_ms: Option<u32>,
    pub turn_end_p95_ttft_ms: Option<u32>,
}

fn to_ms(v: Option<u64>) -> Option<u32> {
    v.map(|v| u32::try_from(v).unwrap_or(u32::MAX))
}

impl Thresholds {
    #[must_use]
    pub fn from_tiers(t: &Tiers) -> Self {
        Self {
            live_p95_ttft_ms: to_ms(t.live_p95_ttft_ms),
            turn_end_p95_ttft_ms: to_ms(t.turn_end_p95_ttft_ms),
        }
    }

    /// Hash of the values a stored measurement was judged under; a changed budget or policy
    /// number changes it, which makes every older file invalid (D-664-4: the tracked file is the
    /// single source).
    #[must_use]
    pub fn fingerprint(&self, policy: &Policy) -> String {
        let budget = |b: Option<u32>| b.map_or_else(|| "null".to_string(), |v| v.to_string());
        blake3_hex(
            format!(
                "{}{SEP}{}{SEP}{}{SEP}{}{SEP}{}{SEP}{}{SEP}{}{SEP}{}",
                budget(self.live_p95_ttft_ms),
                budget(self.turn_end_p95_ttft_ms),
                policy.min_samples,
                policy.benchmark_samples,
                policy.benchmark_warmup,
                policy.measurement_ttl_hours,
                policy.demote_after_consecutive_over_budget,
                policy.benchmark_retry_backoff_secs,
            )
            .as_bytes(),
        )
    }
}

/// The compiled-in budgets and policy.
#[must_use]
pub fn embedded() -> (Thresholds, Policy) {
    let t = embedded_tiers();
    (Thresholds::from_tiers(t), t.policy)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tier {
    LocalLive,
    LocalTurnEnd,
    Off,
}

impl Tier {
    #[must_use]
    pub fn slug(self) -> &'static str {
        match self {
            Self::LocalLive => "local-live",
            Self::LocalTurnEnd => "local-turn-end",
            Self::Off => "off",
        }
    }
}

/// What identifies the host and the engine a measurement was taken against.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HostKey {
    pub os: String,
    pub arch: String,
    pub chip: String,
    pub base_pin: String,
    /// The resolved prediction endpoint, never empty (D-664-1).
    pub endpoint: String,
}

impl HostKey {
    #[must_use]
    pub fn hash(&self) -> String {
        let fields = [
            &self.os,
            &self.arch,
            &self.chip,
            &self.base_pin,
            &self.endpoint,
        ];
        let joined: Vec<&str> = fields.iter().map(|s| s.as_str()).collect();
        blake3_hex(joined.join(&SEP.to_string()).as_bytes())
    }
}

/// The chip, from the macOS brand string through an argv-style command; `unknown` elsewhere or
/// on any failure.
// vox:defactored-from vox-ml-cli predict_bench::detect_chip 2026-12-12
fn detect_chip() -> String {
    if cfg!(target_os = "macos")
        && let Ok(out) = std::process::Command::new("sysctl")
            .args(["-n", "machdep.cpu.brand_string"])
            .output()
        && out.status.success()
    {
        let s = String::from_utf8_lossy(&out.stdout).trim().to_string();
        if !s.is_empty() {
            return s;
        }
    }
    "unknown".to_string()
}

/// The host key of this machine for the given model pin and endpoint. The machine part comes from
/// the standard constants and the brand string, never from a flag or an environment claim.
#[must_use]
pub fn detect_host(base_pin: &str, endpoint: &str) -> HostKey {
    HostKey {
        os: std::env::consts::OS.to_string(),
        arch: std::env::consts::ARCH.to_string(),
        chip: detect_chip(),
        base_pin: base_pin.to_string(),
        endpoint: endpoint.to_string(),
    }
}

/// What one self-benchmark measured, in milliseconds. `n` is the smaller sample count of the two
/// cells.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Measurement {
    pub n: u32,
    pub live_p95: u32,
    pub turn_end_p95: u32,
    pub live_p50: u32,
    pub turn_end_p50: u32,
}

fn narrow(v: u64) -> u32 {
    u32::try_from(v).unwrap_or(u32::MAX)
}

impl Measurement {
    /// From the two cells' summaries (`predict_tier::summarize`).
    #[must_use]
    pub fn from_cells(live: &Percentiles, turn_end: &Percentiles) -> Self {
        Self {
            n: narrow(live.n.min(turn_end.n) as u64),
            live_p95: narrow(live.p95),
            turn_end_p95: narrow(turn_end.p95),
            live_p50: narrow(live.p50),
            turn_end_p50: narrow(turn_end.p50),
        }
    }
}

/// The tier a measurement earns. Reads p95 only (p50 never grants anything), and a `null` budget
/// can never be satisfied: no turn-end budget means `Off`, no live budget caps at turn-end.
#[must_use]
pub fn tier_from_measurement(m: &Measurement, th: &Thresholds, policy: &Policy) -> Tier {
    if m.n < policy.min_samples {
        return Tier::Off;
    }
    let Some(turn_end) = th.turn_end_p95_ttft_ms else {
        return Tier::Off;
    };
    if m.turn_end_p95 > turn_end {
        return Tier::Off;
    }
    match th.live_p95_ttft_ms {
        Some(live) if m.live_p95 <= live => Tier::LocalLive,
        _ => Tier::LocalTurnEnd,
    }
}

/// The per-host state file.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TierFile {
    pub schema: String,
    pub os: String,
    pub arch: String,
    pub chip: String,
    pub base_pin: String,
    pub endpoint: String,
    pub host_key_blake3: String,
    pub thresholds_blake3: String,
    pub measured_at_unix_ms: u64,
    pub measurement: Measurement,
}

impl TierFile {
    #[must_use]
    pub fn new(
        host: &HostKey,
        th: &Thresholds,
        policy: &Policy,
        m: Measurement,
        now_ms: u64,
    ) -> Self {
        Self {
            schema: TIER_STATE_SCHEMA.to_string(),
            os: host.os.clone(),
            arch: host.arch.clone(),
            chip: host.chip.clone(),
            base_pin: host.base_pin.clone(),
            endpoint: host.endpoint.clone(),
            host_key_blake3: host.hash(),
            thresholds_blake3: th.fingerprint(policy),
            measured_at_unix_ms: now_ms,
            measurement: m,
        }
    }
}

/// Why a stored measurement was not trusted. Each one is a separate, testable case.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Invalid {
    Missing,
    Unreadable,
    Schema,
    HostKey,
    Thresholds,
    Expired,
    FromTheFuture,
}

fn state_path(dir: &Path) -> PathBuf {
    dir.join(TIER_STATE_FILE)
}

/// Write the state atomically: a sibling temporary name, then a rename, so a reader never sees a
/// partial file.
pub fn write(dir: &Path, file: &TierFile) -> Result<(), String> {
    std::fs::create_dir_all(dir).map_err(|e| format!("create state dir: {e}"))?;
    let tmp = dir.join(format!("{TIER_STATE_FILE}.tmp"));
    let json = serde_json::to_vec(file).map_err(|e| format!("serialize tier state: {e}"))?;
    std::fs::write(&tmp, json).map_err(|e| format!("write tier state: {e}"))?;
    std::fs::rename(&tmp, state_path(dir)).map_err(|e| format!("replace tier state: {e}"))
}

/// The stored measurement, only when every check passes. Expiry is judged against the passed
/// `now_ms`; there is no hidden clock.
pub fn read_valid(
    dir: &Path,
    host: &HostKey,
    th: &Thresholds,
    now_ms: u64,
    policy: &Policy,
) -> Result<TierFile, Invalid> {
    let bytes = std::fs::read(state_path(dir)).map_err(|e| match e.kind() {
        std::io::ErrorKind::NotFound => Invalid::Missing,
        _ => Invalid::Unreadable,
    })?;
    let file: TierFile = serde_json::from_slice(&bytes).map_err(|_| Invalid::Unreadable)?;
    if file.schema != TIER_STATE_SCHEMA {
        return Err(Invalid::Schema);
    }
    if file.host_key_blake3 != host.hash() {
        return Err(Invalid::HostKey);
    }
    if file.thresholds_blake3 != th.fingerprint(policy) {
        return Err(Invalid::Thresholds);
    }
    if file.measured_at_unix_ms > now_ms {
        return Err(Invalid::FromTheFuture);
    }
    if now_ms - file.measured_at_unix_ms > policy.ttl_ms() {
        return Err(Invalid::Expired);
    }
    Ok(file)
}

#[cfg(test)]
#[path = "predict_tier_policy_tests.rs"]
mod tests;
