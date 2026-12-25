//! Global Cross-Tab Intent Lease Registry (`COORD-01`).
//!
//! Tracks active `(repository_id, File|Symbol|Contract, normalized_scope)` leases
//! across Project Tabs and external agents with TTL expiry and monotonic
//! `fencing_epoch` rejection for stale holders.

use parking_lot::RwLock;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering};

/// Scope granularity of an intent lease.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum QueueIntentScope {
    File,
    Symbol,
    Contract,
}

/// Key addressing a contested edit/contract surface inside a repository.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct IntentKey {
    pub repository_id: String,
    pub scope_kind: QueueIntentScope,
    pub normalized_scope: String,
}

/// Active lease record stored in [`CrossTabIntentRegistry`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct IntentLease {
    pub key: IntentKey,
    pub project_id: String,
    pub agent_source: String,
    pub jj_change_id: String,
    pub fencing_epoch: u64,
    pub expires_at_ms: u64,
}

/// Conflict warning emitted when a second tab/agent requests an overlapping scope.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct IntentConflictWarning {
    pub key: IntentKey,
    pub holder_project_id: String,
    pub holder_agent_source: String,
    pub holder_jj_change_id: String,
    pub holder_fencing_epoch: u64,
    pub holder_expires_at_ms: u64,
}

/// Result of attempting to acquire an intent lease.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LeaseAcquireOutcome {
    Acquired(IntentLease),
    Conflict(IntentConflictWarning),
}

/// Lock-safe registry of active cross-tab intent leases.
pub struct CrossTabIntentRegistry {
    next_epoch: AtomicU64,
    leases: RwLock<HashMap<IntentKey, IntentLease>>,
}

impl Default for CrossTabIntentRegistry {
    fn default() -> Self {
        Self::new()
    }
}

impl CrossTabIntentRegistry {
    /// Construct an empty registry.
    #[must_use]
    pub fn new() -> Self {
        Self {
            next_epoch: AtomicU64::new(1),
            leases: RwLock::new(HashMap::new()),
        }
    }

    /// Acquire a lease if free/expired (or already held by the same project/change),
    /// otherwise return an [`IntentConflictWarning`] identifying the current holder.
    pub fn acquire(
        &self,
        key: IntentKey,
        project_id: impl Into<String>,
        agent_source: impl Into<String>,
        jj_change_id: impl Into<String>,
        now_ms: u64,
        ttl_ms: u64,
    ) -> LeaseAcquireOutcome {
        let project_id = project_id.into();
        let agent_source = agent_source.into();
        let jj_change_id = jj_change_id.into();
        let mut map = self.leases.write();
        map.retain(|_, v| v.expires_at_ms > now_ms);

        if let Some(existing) = map.get(&key) {
            let expired = existing.expires_at_ms <= now_ms;
            let same_holder = existing.project_id == project_id
                && existing.agent_source == agent_source
                && existing.jj_change_id == jj_change_id;
            if !expired && !same_holder {
                return LeaseAcquireOutcome::Conflict(IntentConflictWarning {
                    key: existing.key.clone(),
                    holder_project_id: existing.project_id.clone(),
                    holder_agent_source: existing.agent_source.clone(),
                    holder_jj_change_id: existing.jj_change_id.clone(),
                    holder_fencing_epoch: existing.fencing_epoch,
                    holder_expires_at_ms: existing.expires_at_ms,
                });
            }
        }

        let fencing_epoch = self.next_epoch.fetch_add(1, Ordering::SeqCst);
        let lease = IntentLease {
            key: key.clone(),
            project_id,
            agent_source,
            jj_change_id,
            fencing_epoch,
            expires_at_ms: now_ms.saturating_add(ttl_ms),
        };
        map.insert(key, lease.clone());
        LeaseAcquireOutcome::Acquired(lease)
    }

    /// Renew an active lease only if `fencing_epoch` matches the live holder.
    pub fn renew(
        &self,
        key: &IntentKey,
        fencing_epoch: u64,
        now_ms: u64,
        ttl_ms: u64,
    ) -> Result<IntentLease, String> {
        let mut map = self.leases.write();
        let lease = map
            .get_mut(key)
            .ok_or_else(|| "intent lease not found".to_owned())?;
        if lease.fencing_epoch != fencing_epoch {
            return Err(format!(
                "stale fencing epoch {fencing_epoch}; current is {}",
                lease.fencing_epoch
            ));
        }
        if lease.expires_at_ms <= now_ms {
            return Err("intent lease expired; must reacquire".to_owned());
        }
        lease.expires_at_ms = now_ms.saturating_add(ttl_ms);
        Ok(lease.clone())
    }

    /// Release a lease only if `fencing_epoch` matches the live holder.
    pub fn release(&self, key: &IntentKey, fencing_epoch: u64) -> Result<(), String> {
        let mut map = self.leases.write();
        let current = map
            .get(key)
            .ok_or_else(|| "intent lease not found".to_owned())?;
        if current.fencing_epoch != fencing_epoch {
            return Err(format!(
                "stale fencing epoch {fencing_epoch}; current is {}",
                current.fencing_epoch
            ));
        }
        map.remove(key);
        Ok(())
    }

    /// Drop expired leases at `now_ms`, returning the count evicted.
    pub fn evict_expired(&self, now_ms: u64) -> usize {
        let mut map = self.leases.write();
        let before = map.len();
        map.retain(|_, v| v.expires_at_ms > now_ms);
        before - map.len()
    }

    /// List active non-expired leases for a repository.
    #[must_use]
    pub fn active_overlaps_for_repo(&self, repository_id: &str, now_ms: u64) -> Vec<IntentLease> {
        self.leases
            .read()
            .values()
            .filter(|l| l.key.repository_id == repository_id && l.expires_at_ms > now_ms)
            .cloned()
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn file_key(repo: &str, path: &str) -> IntentKey {
        IntentKey {
            repository_id: repo.into(),
            scope_kind: QueueIntentScope::File,
            normalized_scope: path.into(),
        }
    }

    #[test]
    fn overlap_warns_ttl_expires_and_stale_epoch_is_rejected() {
        let reg = CrossTabIntentRegistry::new();
        let key = file_key("shared", "src/lib.rs");

        let LeaseAcquireOutcome::Acquired(l1) =
            reg.acquire(key.clone(), "alpha", "ui_tab", "chg1", 100, 500)
        else {
            panic!("expected initial acquire");
        };

        // Overlapping request before expiry returns conflict warning.
        match reg.acquire(key.clone(), "beta", "cli", "chg2", 200, 500) {
            LeaseAcquireOutcome::Conflict(warn) => {
                assert_eq!(warn.holder_project_id, "alpha");
                assert_eq!(warn.holder_agent_source, "ui_tab");
                assert_eq!(warn.holder_jj_change_id, "chg1");
                assert_eq!(warn.holder_fencing_epoch, l1.fencing_epoch);
            }
            LeaseAcquireOutcome::Acquired(_) => panic!("expected conflict"),
        }

        // After expiry, takeover gets strictly higher fencing epoch.
        let LeaseAcquireOutcome::Acquired(l2) =
            reg.acquire(key.clone(), "beta", "cli", "chg2", 600, 500)
        else {
            panic!("expected takeover after expiry");
        };
        assert!(l2.fencing_epoch > l1.fencing_epoch);

        // Stale holder cannot renew or release.
        assert!(reg.renew(&key, l1.fencing_epoch, 700, 500).is_err());
        assert!(reg.release(&key, l1.fencing_epoch).is_err());

        // Live holder renews and releases cleanly.
        assert!(reg.renew(&key, l2.fencing_epoch, 700, 500).is_ok());
        assert_eq!(reg.active_overlaps_for_repo("shared", 800).len(), 1);
        assert!(reg.release(&key, l2.fencing_epoch).is_ok());
        assert_eq!(reg.evict_expired(2000), 0);
    }
}
