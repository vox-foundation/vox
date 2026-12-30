//! Autonomic background maintenance worker and single-leader lease lock (`DAEMON-01..04`).
//!
//! Provides:
//! - Single-leader filesystem lease lock with atomic creation and stale-crash eviction (`DAEMON-01`).
//! - Air-gapped privacy gate & schedule tracking for telemetry spool draining & community intelligence sync (`DAEMON-02`).
//! - Budget-capped micro-shadow canary planner for evaluating newly shifted models (`DAEMON-03`).
//! - Hermetic unit tests (`DAEMON-04`).

use std::fs::{File, OpenOptions};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, OnceLock};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

/// Injected surface-binary telemetry spool drainer (`SPOOL-03`, preserves `layers.toml`).
#[async_trait::async_trait]
pub trait SpoolDrainer: Send + Sync {
    async fn drain_once(&self) -> anyhow::Result<usize>;
}

static GLOBAL_SPOOL_DRAINER: OnceLock<Arc<dyn SpoolDrainer>> = OnceLock::new();

/// Register the surface binary's [`SpoolDrainer`] once at startup.
pub fn register_global_spool_drainer(drainer: Arc<dyn SpoolDrainer>) {
    let _ = GLOBAL_SPOOL_DRAINER.set(drainer);
}

/// Retrieve the registered [`SpoolDrainer`], if any.
#[must_use]
pub fn global_spool_drainer() -> Option<Arc<dyn SpoolDrainer>> {
    GLOBAL_SPOOL_DRAINER.get().cloned()
}

use serde::{Deserialize, Serialize};
use vox_orchestrator_types::clutch::ClutchProfile;

use crate::models::adaptation::{CatalogDelta, bench_queue, catalog_delta};
use crate::models::bench_evidence::MIN_VERDICT_CASES;
use crate::models::{ModelRegistry, ModelSpec};

/// Default lease TTL for the autonomic worker lock file in seconds (30 minutes).
pub const DEFAULT_LEASE_TTL_SECS: u64 = 1800;

/// Default daily spend cap in USD for micro-shadow canary probes.
pub const DEFAULT_CANARY_DAILY_CAP_USD: f64 = 0.02;

/// Spool drain cadence interval in seconds (15 minutes).
pub const SPOOL_DRAIN_INTERVAL_SECS: u64 = 900;

/// Community intelligence sync interval in seconds (6 hours).
pub const BUNDLE_SYNC_INTERVAL_SECS: u64 = 21_600;

/// Lead time before bundle expiry to trigger early sync in milliseconds (1 hour).
pub const BUNDLE_EARLY_SYNC_LEAD_MS: i64 = 3_600_000;

/// Grace window before an unreadable/corrupt lock file may be evicted (5 seconds).
pub const CORRUPT_LOCK_GRACE_SECS: u64 = 5;

static LEASE_NONCE_SEQ: AtomicU64 = AtomicU64::new(1);

fn next_lease_nonce(pid: u32) -> u64 {
    let seq = LEASE_NONCE_SEQ.fetch_add(1, Ordering::Relaxed);
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos() as u64)
        .unwrap_or(0);
    let mixed = nanos ^ ((pid as u64).rotate_left(32)) ^ seq.wrapping_mul(0x9E37_79B9_7F4A_7C15);
    if mixed == 0 { seq.max(1) } else { mixed }
}

/// Lock file payload schema stored in `<lock_dir>/autonomic-worker.lock`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LockFilePayload {
    pub pid: u32,
    pub acquired_at_unix: u64,
    pub lease_ttl_secs: u64,
    #[serde(default)]
    pub lease_nonce: u64,
}

/// Single-leader filesystem lease lock managing `<lock_dir>/autonomic-worker.lock` (`DAEMON-01`).
///
/// Ensures non-blocking mutual exclusion across concurrent CLI, MCP, and GUI processes
/// without `SQLITE_BUSY` contention. Writes the full JSON payload to a unique sibling temp file
/// and atomically links into place via `hard_link` so `<lock_path>` never exists as 0 bytes.
/// `Drop` verifies both `pid` and `lease_nonce` before unlinking (`SEC-04`).
#[derive(Debug)]
pub struct AutonomicLeaseLock {
    lock_path: PathBuf,
    pid: u32,
    lease_nonce: u64,
    acquired: bool,
}

impl AutonomicLeaseLock {
    /// Canonical default lock path (`~/.vox/locks/autonomic-worker.lock`).
    #[must_use]
    pub fn default_lock_path() -> PathBuf {
        vox_config::paths::dot_vox_user_dir()
            .join("locks")
            .join("autonomic-worker.lock")
    }

    /// Try to acquire the lease lock at the specified path (or default path if `None`).
    ///
    /// If the lock is held and valid, returns `Ok(None)` immediately (non-blocking).
    /// If the lock does not exist, or exists and is expired (`now_unix >= acquired_at_unix + lease_ttl_secs`),
    /// or is unreadable/corrupt and older than [`CORRUPT_LOCK_GRACE_SECS`], atomically acquires the lease.
    pub fn try_acquire(
        custom_path: Option<PathBuf>,
        now_unix: u64,
        lease_ttl_secs: u64,
    ) -> std::io::Result<Option<Self>> {
        let lock_path = custom_path.unwrap_or_else(Self::default_lock_path);

        if let Some(parent) = lock_path.parent()
            && !parent.as_os_str().is_empty()
        {
            std::fs::create_dir_all(parent)?;
        }

        let pid = std::process::id();
        let lease_nonce = next_lease_nonce(pid);
        let payload = LockFilePayload {
            pid,
            acquired_at_unix: now_unix,
            lease_ttl_secs,
            lease_nonce,
        };
        let payload_bytes = serde_json::to_vec(&payload)
            .map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, e))?;

        let file_name = lock_path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("autonomic-worker.lock");
        let tmp_path = lock_path.with_file_name(format!("{file_name}.{pid}.{lease_nonce}.tmp"));

        {
            let mut tmp_file = OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(&tmp_path)?;
            if let Err(e) = tmp_file
                .write_all(&payload_bytes)
                .and_then(|()| tmp_file.sync_all())
            {
                let _ = std::fs::remove_file(&tmp_path);
                return Err(e);
            }
        }

        // 1. Atomically link fully-populated temp file into lock_path (never 0-byte!)
        match std::fs::hard_link(&tmp_path, &lock_path) {
            Ok(()) => {
                let _ = std::fs::remove_file(&tmp_path);
                Ok(Some(Self {
                    lock_path,
                    pid,
                    lease_nonce,
                    acquired: true,
                }))
            }
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {
                // 2. Lock already exists; inspect for stale or grace-expired corrupt lease
                let can_evict = match File::open(&lock_path) {
                    Ok(mut existing_file) => {
                        let mut content = String::new();
                        if existing_file.read_to_string(&mut content).is_ok()
                            && let Ok(existing_payload) =
                                serde_json::from_str::<LockFilePayload>(&content)
                        {
                            let expires_at = existing_payload
                                .acquired_at_unix
                                .saturating_add(existing_payload.lease_ttl_secs);
                            now_unix >= expires_at
                        } else {
                            is_older_than_corrupt_grace(&lock_path)
                        }
                    }
                    Err(open_err) if open_err.kind() == std::io::ErrorKind::NotFound => true,
                    Err(_) => is_older_than_corrupt_grace(&lock_path),
                };

                if !can_evict {
                    let _ = std::fs::remove_file(&tmp_path);
                    return Ok(None);
                }

                let _ = std::fs::remove_file(&lock_path);
                let retry_res = std::fs::hard_link(&tmp_path, &lock_path);
                let _ = std::fs::remove_file(&tmp_path);

                match retry_res {
                    Ok(()) => Ok(Some(Self {
                        lock_path,
                        pid,
                        lease_nonce,
                        acquired: true,
                    })),
                    Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => Ok(None),
                    Err(e) => Err(e),
                }
            }
            Err(e) => {
                let _ = std::fs::remove_file(&tmp_path);
                Err(e)
            }
        }
    }

    /// Explicit path of the lease lock.
    #[must_use]
    pub fn lock_path(&self) -> &Path {
        &self.lock_path
    }

    /// Unique lease nonce bound to this lock acquisition.
    #[must_use]
    pub const fn lease_nonce(&self) -> u64 {
        self.lease_nonce
    }
}

fn is_older_than_corrupt_grace(lock_path: &Path) -> bool {
    std::fs::metadata(lock_path)
        .and_then(|m| m.modified())
        .ok()
        .and_then(|mtime| SystemTime::now().duration_since(mtime).ok())
        .is_some_and(|age| age > Duration::from_secs(CORRUPT_LOCK_GRACE_SECS))
}

impl Drop for AutonomicLeaseLock {
    fn drop(&mut self) {
        if self.acquired
            && let Ok(raw) = std::fs::read_to_string(&self.lock_path)
            && let Ok(payload) = serde_json::from_str::<LockFilePayload>(&raw)
            && payload.pid == self.pid
            && payload.lease_nonce == self.lease_nonce
        {
            let _ = std::fs::remove_file(&self.lock_path);
        }
    }
}

// ── Air-Gap & Opt-In Privacy Gate (`DAEMON-02`) ─────────────────────────────

/// Pure predicate governing whether background telemetry egress is permitted.
///
/// Returns `true` IFF `privacy_mode == InferencePrivacyMode::Any && cfg.enabled && cfg.remote_upload && remote_consent_allowed`.
#[must_use]
pub fn background_telemetry_egress_allowed(
    privacy_mode: crate::route_policy::InferencePrivacyMode,
    cfg: &vox_telemetry::TelemetryConfig,
    remote_consent_allowed: bool,
) -> bool {
    privacy_mode == crate::route_policy::InferencePrivacyMode::Any
        && cfg.enabled
        && cfg.remote_upload
        && remote_consent_allowed
}

/// Cadence controller tracking background autonomic worker schedules.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct AutonomicScheduleState {
    pub last_spool_drain_unix: u64,
    pub last_bundle_sync_unix: u64,
    pub last_canary_day_utc: u32,
    pub canary_spent_today_usd: f64,
}

impl AutonomicScheduleState {
    /// Whether background telemetry spool should drain at `now_unix`.
    ///
    /// Drains every 900s (15m) when egress is allowed.
    #[must_use]
    pub fn should_drain_spool(
        &self,
        now_unix: u64,
        privacy_mode: crate::route_policy::InferencePrivacyMode,
        cfg: &vox_telemetry::TelemetryConfig,
        remote_consent_allowed: bool,
    ) -> bool {
        if !background_telemetry_egress_allowed(privacy_mode, cfg, remote_consent_allowed) {
            return false;
        }
        now_unix.saturating_sub(self.last_spool_drain_unix) >= SPOOL_DRAIN_INTERVAL_SECS
    }

    /// Record that the telemetry spool drain check triggered at `now_unix`.
    pub fn mark_spool_drained(&mut self, now_unix: u64) {
        self.last_spool_drain_unix = now_unix;
    }

    /// Whether community intelligence bundle should sync from remote.
    ///
    /// Triggers when `privacy_mode == InferencePrivacyMode::Any && is_community_intelligence_enabled()` AND either:
    /// - `now_unix - last_bundle_sync_unix >= 21_600` (6 hours), OR
    /// - `cached_expires_at_ms.is_some_and(|exp| exp - (now_unix as i64 * 1000) < 3_600_000)` (< 1h to expiry).
    #[must_use]
    pub fn should_sync_intelligence_bundle(
        &self,
        now_unix: u64,
        privacy_mode: crate::route_policy::InferencePrivacyMode,
        cached_expires_at_ms: Option<i64>,
    ) -> bool {
        if privacy_mode != crate::route_policy::InferencePrivacyMode::Any
            || !crate::models::intelligence_bundle::is_community_intelligence_enabled()
        {
            return false;
        }

        let time_since_sync = now_unix.saturating_sub(self.last_bundle_sync_unix);
        if time_since_sync >= BUNDLE_SYNC_INTERVAL_SECS {
            return true;
        }

        if let Some(expires_at_ms) = cached_expires_at_ms {
            let now_ms = (now_unix as i64).saturating_mul(1000);
            if expires_at_ms.saturating_sub(now_ms) < BUNDLE_EARLY_SYNC_LEAD_MS {
                return true;
            }
        }

        false
    }
}

/// Optional micro-shadow canary inputs supplied to [`run_autonomic_maintenance_tick`].
pub struct CanaryTickInputs<'a> {
    pub before_specs: &'a [ModelSpec],
    pub registry: &'a ModelRegistry,
    pub clutch: ClutchProfile,
    pub daily_cap_usd: f64,
}

/// Outcome of an [`run_autonomic_maintenance_tick`] execution across all 3 autonomic responsibilities.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct AutonomicTickOutcome {
    pub lease_acquired: bool,
    pub spool_drain_due: bool,
    pub bundle_synced: bool,
    pub canary_plan: Vec<CanaryPlanItem>,
}

/// Run an autonomic maintenance tick (`CR-04`).
///
/// Acquires [`AutonomicLeaseLock`] and drives all three autonomic responsibilities:
/// 1. Evaluates `schedule.should_drain_spool(...)`, recording `mark_spool_drained` and `spool_drain_due`.
/// 2. Evaluates `schedule.should_sync_intelligence_bundle(...)` and syncs remote bundle if due.
/// 3. Invokes [`plan_micro_shadow_canary`] when `canary_candidates` are provided, accounting daily spend.
#[allow(clippy::too_many_arguments)]
pub async fn run_autonomic_maintenance_tick(
    schedule: &mut AutonomicScheduleState,
    lock_path: Option<PathBuf>,
    now_unix: u64,
    privacy_mode: crate::route_policy::InferencePrivacyMode,
    cached_expires_at_ms: Option<i64>,
    telemetry_cfg: &vox_telemetry::TelemetryConfig,
    remote_consent_allowed: bool,
    canary_candidates: Option<CanaryTickInputs<'_>>,
) -> anyhow::Result<AutonomicTickOutcome> {
    let drainer = global_spool_drainer();
    run_autonomic_maintenance_tick_with_drainer(
        schedule,
        lock_path,
        now_unix,
        privacy_mode,
        cached_expires_at_ms,
        telemetry_cfg,
        remote_consent_allowed,
        canary_candidates,
        drainer.as_deref(),
    )
    .await
}

/// Run an autonomic maintenance tick invoking an optional injected [`SpoolDrainer`] (`SPOOL-03`).
#[allow(clippy::too_many_arguments)]
pub async fn run_autonomic_maintenance_tick_with_drainer(
    schedule: &mut AutonomicScheduleState,
    lock_path: Option<PathBuf>,
    now_unix: u64,
    privacy_mode: crate::route_policy::InferencePrivacyMode,
    cached_expires_at_ms: Option<i64>,
    telemetry_cfg: &vox_telemetry::TelemetryConfig,
    remote_consent_allowed: bool,
    canary_candidates: Option<CanaryTickInputs<'_>>,
    spool_drainer: Option<&dyn SpoolDrainer>,
) -> anyhow::Result<AutonomicTickOutcome> {
    let Some(_lease) =
        AutonomicLeaseLock::try_acquire(lock_path, now_unix, DEFAULT_LEASE_TTL_SECS)?
    else {
        return Ok(AutonomicTickOutcome::default());
    };

    let mut outcome = AutonomicTickOutcome {
        lease_acquired: true,
        ..Default::default()
    };

    if schedule.should_drain_spool(
        now_unix,
        privacy_mode,
        telemetry_cfg,
        remote_consent_allowed,
    ) {
        schedule.mark_spool_drained(now_unix);
        outcome.spool_drain_due = true;
        if let Some(drainer) = spool_drainer
            && let Err(e) = drainer.drain_once().await
        {
            tracing::debug!(error = %e, "injected SpoolDrainer non-fatal tick error");
        }
    }

    if schedule.should_sync_intelligence_bundle(now_unix, privacy_mode, cached_expires_at_ms) {
        match crate::models::intelligence_bundle::sync_community_intelligence_from_remote(
            None, None,
        )
        .await
        {
            Ok(synced) => {
                schedule.last_bundle_sync_unix = now_unix;
                outcome.bundle_synced = synced.is_some();
            }
            Err(e) => {
                tracing::debug!(error = %e, "community intelligence sync non-fatal tick error");
            }
        }
    }

    if let Some(canary) = canary_candidates {
        let day_utc = (now_unix / 86_400) as u32;
        if schedule.last_canary_day_utc != day_utc {
            schedule.last_canary_day_utc = day_utc;
            schedule.canary_spent_today_usd = 0.0;
        }
        let plans = plan_micro_shadow_canary(
            canary.before_specs,
            canary.registry,
            canary.clutch,
            privacy_mode,
            canary.daily_cap_usd,
            schedule.canary_spent_today_usd,
        );
        let planned_spend: f64 = plans.iter().map(|p| p.estimated_cost_usd).sum();
        schedule.canary_spent_today_usd += planned_spend;
        outcome.canary_plan = plans;
    }

    Ok(outcome)
}

// ── Budget-Capped Micro-Shadow Canary Planner (`DAEMON-03`) ─────────────────

/// Item in a micro-shadow canary evaluation plan.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CanaryPlanItem {
    pub model_id: String,
    pub route_profile: String,
    pub telemetry_skip_interaction: bool,
    pub estimated_cost_usd: f64,
}

/// Plan micro-shadow canary evaluations for newly shifted `-latest` alias targets or shadowed models.
///
/// - Returns empty immediately if `privacy_mode != InferencePrivacyMode::Any`, `matches!(clutch, ClutchProfile::Free)`,
///   or `spent_today_usd >= daily_cap_usd`.
/// - Uses `catalog_delta` and `bench_queue` to identify candidates.
/// - Limits to up to 2 models whose worst-case 8-case (`MIN_VERDICT_CASES = 8`) cost fits
///   within remaining budget `daily_cap_usd - spent_today_usd`.
/// - Tags each item with `route_profile: "canary"` and `telemetry_skip_interaction: true`
///   so synthetic probes never pollute production `model_scoreboard`.
#[must_use]
pub fn plan_micro_shadow_canary(
    before: &[ModelSpec],
    registry: &ModelRegistry,
    clutch: ClutchProfile,
    privacy_mode: crate::route_policy::InferencePrivacyMode,
    daily_cap_usd: f64,
    spent_today_usd: f64,
) -> Vec<CanaryPlanItem> {
    if privacy_mode != crate::route_policy::InferencePrivacyMode::Any
        || matches!(clutch, ClutchProfile::Free)
    {
        return Vec::new();
    }

    let remaining_budget = daily_cap_usd - spent_today_usd;
    if remaining_budget <= 0.0 {
        return Vec::new();
    }

    let current_specs: Vec<ModelSpec> = registry.models_iter().cloned().collect();
    let delta: CatalogDelta = catalog_delta(before, &current_specs);

    // Queue reachable models
    let candidates = bench_queue(
        &delta,
        registry,
        &|spec| {
            crate::route_policy::privacy_allows_model(spec, privacy_mode)
                && crate::route_policy::route_policy_allows_model(spec)
        },
        5,
    );

    let mut plans = Vec::new();
    let mut current_budget = remaining_budget;

    for model_id in candidates {
        if plans.len() >= 2 {
            break;
        }

        let Some(spec) = registry.get(&model_id) else {
            continue;
        };

        // Worst-case 8-case cost calculation (typical 2k input + 1k output tokens per case)
        let cost_per_case = if spec.cost_per_1k_input > 0.0 || spec.cost_per_1k_output > 0.0 {
            (2.0 * spec.cost_per_1k_input) + (1.0 * spec.cost_per_1k_output)
        } else if spec.cost_per_1k > 0.0 {
            3.0 * spec.cost_per_1k
        } else {
            0.0
        };

        let total_canary_cost = (MIN_VERDICT_CASES as f64) * cost_per_case;

        if total_canary_cost <= current_budget {
            current_budget -= total_canary_cost;
            plans.push(CanaryPlanItem {
                model_id: model_id.clone(),
                route_profile: "canary".to_string(),
                telemetry_skip_interaction: true,
                estimated_cost_usd: total_canary_cost,
            });
        }
    }

    plans
}

// ── Unit Tests (`DAEMON-04`) ────────────────────────────────────────────────

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::{ModelCapabilities, ModelRegistry, ModelSpec, ProviderType};

    fn make_test_spec(id: &str, is_alias_target: bool, cost_per_1k: f64) -> ModelSpec {
        ModelSpec {
            id: id.to_string(),
            canonical_slug: id.to_string(),
            provider: "test-provider".to_string(),
            provider_type: ProviderType::OpenRouter,
            max_tokens: 4096,
            cost_per_1k,
            cost_per_1k_input: cost_per_1k,
            cost_per_1k_output: cost_per_1k,
            is_free: cost_per_1k == 0.0,
            observed_cost_per_1k: None,
            strengths: vec![],
            capabilities: ModelCapabilities {
                is_alias_target,
                ..Default::default()
            },
            cache_creation_cost_per_1k: 0.0,
            cache_read_cost_per_1k: 0.0,
            supports_prompt_caching: false,
            pricing_source: crate::models::spec::PricingSource::Bootstrap,
            supported_parameters: vec![],
        }
    }

    #[test]
    fn test_concurrent_lock_mutual_exclusion_and_drop() {
        let temp = tempfile::tempdir().expect("tempdir");
        let lock_path = temp.path().join("autonomic-worker.lock");

        let lock1 = AutonomicLeaseLock::try_acquire(Some(lock_path.clone()), 1000, 1800)
            .expect("acquire lock1");
        assert!(lock1.is_some(), "first acquire must succeed");

        // Concurrent acquire should return Ok(None)
        let lock2 = AutonomicLeaseLock::try_acquire(Some(lock_path.clone()), 1005, 1800)
            .expect("acquire lock2 attempt");
        assert!(lock2.is_none(), "second acquire must return None");

        // Drop lock1; now acquire should succeed
        drop(lock1);
        let lock3 = AutonomicLeaseLock::try_acquire(Some(lock_path.clone()), 1010, 1800)
            .expect("acquire lock3");
        assert!(lock3.is_some(), "acquire after drop must succeed");
    }

    #[test]
    fn test_stale_lock_reclaimed_cleanly() {
        let temp = tempfile::tempdir().expect("tempdir");
        let lock_path = temp.path().join("autonomic-worker.lock");

        // Manually write an expired lock file
        let expired_payload = LockFilePayload {
            pid: 99999,
            acquired_at_unix: 1000,
            lease_ttl_secs: 60,
            lease_nonce: 777,
        };
        std::fs::write(
            &lock_path,
            serde_json::to_vec(&expired_payload).expect("json"),
        )
        .expect("write lock");

        // At now_unix = 1070 (expired since 1060), acquire must succeed
        let lock = AutonomicLeaseLock::try_acquire(Some(lock_path), 1070, 1800)
            .expect("acquire expired lock");
        assert!(lock.is_some(), "must reclaim expired lease");
    }

    #[test]
    fn test_background_telemetry_egress_predicate() {
        use crate::route_policy::InferencePrivacyMode;
        let mut cfg = vox_telemetry::TelemetryConfig::default_on();
        cfg.remote_upload = true;

        // Valid conditions: all true
        assert!(background_telemetry_egress_allowed(
            InferencePrivacyMode::Any,
            &cfg,
            true
        ));

        // Blocked when privacy mode is LocalOnly or MeshOnly
        assert!(!background_telemetry_egress_allowed(
            InferencePrivacyMode::LocalOnly,
            &cfg,
            true
        ));
        assert!(!background_telemetry_egress_allowed(
            InferencePrivacyMode::MeshOnly,
            &cfg,
            true
        ));

        // Blocked when remote_upload is false
        cfg.remote_upload = false;
        assert!(!background_telemetry_egress_allowed(
            InferencePrivacyMode::Any,
            &cfg,
            true
        ));
        cfg.remote_upload = true;

        // Blocked when remote_consent_allowed is false
        assert!(!background_telemetry_egress_allowed(
            InferencePrivacyMode::Any,
            &cfg,
            false
        ));

        // Blocked when cfg.enabled is false
        cfg.enabled = false;
        assert!(!background_telemetry_egress_allowed(
            InferencePrivacyMode::Any,
            &cfg,
            true
        ));
    }

    #[test]
    fn test_should_sync_intelligence_bundle_cadence_and_privacy() {
        use crate::route_policy::InferencePrivacyMode;
        let state = AutonomicScheduleState {
            last_bundle_sync_unix: 10_000,
            ..Default::default()
        };

        // Privacy LocalOnly and MeshOnly always block remote bundle sync
        assert!(!state.should_sync_intelligence_bundle(
            40_000,
            InferencePrivacyMode::LocalOnly,
            None
        ));
        assert!(!state.should_sync_intelligence_bundle(
            40_000,
            InferencePrivacyMode::MeshOnly,
            None
        ));

        // Normal cadence: < 21600s does not trigger without expiry
        assert!(!state.should_sync_intelligence_bundle(20_000, InferencePrivacyMode::Any, None));

        // Normal cadence: >= 21600s triggers (10000 + 21600 = 31600)
        assert!(state.should_sync_intelligence_bundle(31_600, InferencePrivacyMode::Any, None));

        // Early sync: cached bundle expires in < 1h (< 3,600,000 ms)
        let now_unix = 20_000;
        let now_ms = now_unix as i64 * 1000;
        let expires_soon_ms = now_ms + 1_800_000; // 30m away
        assert!(state.should_sync_intelligence_bundle(
            now_unix,
            InferencePrivacyMode::Any,
            Some(expires_soon_ms)
        ));

        // Not expiring soon (> 1h away) and sync interval not met
        let expires_later_ms = now_ms + 7_200_000; // 2h away
        assert!(!state.should_sync_intelligence_bundle(
            now_unix,
            InferencePrivacyMode::Any,
            Some(expires_later_ms)
        ));
    }

    #[test]
    fn test_plan_micro_shadow_canary_budget_and_clutch() {
        use crate::route_policy::InferencePrivacyMode;
        let old_models = vec![make_test_spec("gpt-4o", false, 0.005)];
        let mut registry = ModelRegistry::default();
        registry.register(make_test_spec("gpt-4o", false, 0.005));

        // New model with low cost ($0.0001 per 1k tokens => 8 cases * 3k tokens * $0.0001/1k = $0.0024)
        let newcomer = make_test_spec("gpt-4o-latest", true, 0.0001);
        registry.register(newcomer);

        // 1. Blocked when Free clutch
        let plans = plan_micro_shadow_canary(
            &old_models,
            &registry,
            ClutchProfile::Free,
            InferencePrivacyMode::Any,
            0.02,
            0.0,
        );
        assert!(plans.is_empty(), "Free clutch must produce empty plans");

        // 2. Blocked when privacy mode is LocalOnly or MeshOnly
        let plans = plan_micro_shadow_canary(
            &old_models,
            &registry,
            ClutchProfile::Balanced,
            InferencePrivacyMode::LocalOnly,
            0.02,
            0.0,
        );
        assert!(plans.is_empty(), "local_only must produce empty plans");
        let plans = plan_micro_shadow_canary(
            &old_models,
            &registry,
            ClutchProfile::Balanced,
            InferencePrivacyMode::MeshOnly,
            0.02,
            0.0,
        );
        assert!(plans.is_empty(), "mesh_only must produce empty plans");

        // 3. Blocked when daily cap is exhausted
        let plans = plan_micro_shadow_canary(
            &old_models,
            &registry,
            ClutchProfile::Balanced,
            InferencePrivacyMode::Any,
            0.02,
            0.02,
        );
        assert!(plans.is_empty(), "exhausted cap must produce empty plans");

        // 4. Successful planning with remaining budget
        let plans = plan_micro_shadow_canary(
            &old_models,
            &registry,
            ClutchProfile::Balanced,
            InferencePrivacyMode::Any,
            0.02,
            0.005,
        );
        assert_eq!(plans.len(), 1);
        assert_eq!(plans[0].model_id, "gpt-4o-latest");
        assert_eq!(plans[0].route_profile, "canary");
        assert!(plans[0].telemetry_skip_interaction);
        assert!(plans[0].estimated_cost_usd <= 0.015);
    }

    #[test]
    fn unowned_drop_and_fresh_corrupt_lock_do_not_clobber_active_holder() {
        let temp = tempfile::tempdir().expect("tempdir");
        let lock_path = temp.path().join("autonomic-worker.lock");

        // Acquire initial short-TTL lease (expires at 1010).
        let stale_holder = AutonomicLeaseLock::try_acquire(Some(lock_path.clone()), 1000, 10)
            .expect("acquire1")
            .expect("lock1");

        // Second holder reclaims expired lease at 1020 with a distinct lease_nonce (same PID!).
        let new_holder = AutonomicLeaseLock::try_acquire(Some(lock_path.clone()), 1020, 1800)
            .expect("acquire2")
            .expect("lock2");
        assert_ne!(stale_holder.lease_nonce(), new_holder.lease_nonce());

        // Dropping stale_holder MUST NOT unlink new_holder's lock file!
        drop(stale_holder);
        assert!(
            lock_path.exists(),
            "dropping evicted lease must not delete new holder's lock file"
        );
        drop(new_holder);
        assert!(!lock_path.exists(), "owning holder drop removes lock file");

        // Fresh 0-byte/corrupt file (< 5s old) must NOT be evicted inside grace window.
        std::fs::write(&lock_path, b"{partial").expect("seed fresh partial");
        let blocked =
            AutonomicLeaseLock::try_acquire(Some(lock_path), 1030, 1800).expect("grace probe");
        assert!(
            blocked.is_none(),
            "fresh unreadable file within 5s grace window must not be evicted"
        );
    }

    #[tokio::test]
    async fn maintenance_tick_drives_spool_drain_bundle_cadence_and_canary_plan() {
        let temp = tempfile::tempdir().expect("tempdir");
        let lock_path = temp.path().join("tick.lock");

        let old_models = vec![make_test_spec("gpt-4o", false, 0.005)];
        let mut registry = ModelRegistry::default();
        registry.clear();
        registry.register(make_test_spec("gpt-4o", false, 0.005));
        registry.register(make_test_spec("gpt-4o-latest", true, 0.0001));

        let mut cfg = vox_telemetry::TelemetryConfig::default_on();
        cfg.remote_upload = true;

        let mut schedule = AutonomicScheduleState::default();
        let outcome = run_autonomic_maintenance_tick(
            &mut schedule,
            Some(lock_path),
            100_000,
            crate::route_policy::InferencePrivacyMode::Any,
            None,
            &cfg,
            true,
            Some(CanaryTickInputs {
                before_specs: &old_models,
                registry: &registry,
                clutch: ClutchProfile::Balanced,
                daily_cap_usd: DEFAULT_CANARY_DAILY_CAP_USD,
            }),
        )
        .await
        .expect("tick ok");

        assert!(outcome.lease_acquired);
        assert!(outcome.spool_drain_due);
        assert_eq!(schedule.last_spool_drain_unix, 100_000);
        assert_eq!(outcome.canary_plan.len(), 1);
        assert_eq!(outcome.canary_plan[0].model_id, "gpt-4o-latest");
        assert!(schedule.canary_spent_today_usd > 0.0);
    }

    #[tokio::test]
    async fn injected_spool_drainer_runs_only_when_due_leased_and_active() {
        use std::sync::atomic::AtomicUsize;

        struct CountingDrainer(Arc<AtomicUsize>);
        #[async_trait::async_trait]
        impl SpoolDrainer for CountingDrainer {
            async fn drain_once(&self) -> anyhow::Result<usize> {
                self.0.fetch_add(1, Ordering::SeqCst);
                Ok(1)
            }
        }

        let temp = tempfile::tempdir().expect("tempdir");
        let lock_path = temp.path().join("drainer.lock");
        let calls = Arc::new(AtomicUsize::new(0));
        let drainer = CountingDrainer(calls.clone());

        let mut schedule = AutonomicScheduleState::default();
        let mut cfg = vox_telemetry::TelemetryConfig::default_on();
        cfg.enabled = true;
        cfg.remote_upload = true;

        // 1. Consent inactive -> must NOT call drainer
        let out_inactive = run_autonomic_maintenance_tick_with_drainer(
            &mut schedule,
            Some(lock_path.clone()),
            10_000,
            crate::route_policy::InferencePrivacyMode::Any,
            None,
            &cfg,
            false,
            None,
            Some(&drainer),
        )
        .await
        .expect("inactive tick");
        assert!(out_inactive.lease_acquired);
        assert!(!out_inactive.spool_drain_due);
        assert_eq!(calls.load(Ordering::SeqCst), 0);

        // 2. Lease held -> must NOT call drainer
        let _held = AutonomicLeaseLock::try_acquire(Some(lock_path.clone()), 10_001, 1800)
            .expect("lock")
            .expect("held");
        let out_held = run_autonomic_maintenance_tick_with_drainer(
            &mut schedule,
            Some(lock_path.clone()),
            10_002,
            crate::route_policy::InferencePrivacyMode::Any,
            None,
            &cfg,
            true,
            None,
            Some(&drainer),
        )
        .await
        .expect("held tick");
        assert!(!out_held.lease_acquired);
        assert_eq!(calls.load(Ordering::SeqCst), 0);
        drop(_held);

        // 3. Lease acquired + due + active -> MUST invoke drainer exactly once
        let out_due = run_autonomic_maintenance_tick_with_drainer(
            &mut schedule,
            Some(lock_path),
            10_003,
            crate::route_policy::InferencePrivacyMode::Any,
            None,
            &cfg,
            true,
            None,
            Some(&drainer),
        )
        .await
        .expect("due tick");
        assert!(out_due.lease_acquired);
        assert!(out_due.spool_drain_due);
        assert_eq!(calls.load(Ordering::SeqCst), 1);
    }
}
