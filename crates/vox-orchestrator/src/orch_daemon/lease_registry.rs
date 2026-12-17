//! Daemon Lease Registry tracking active client harnesses and connection lifetimes.
//!
//! Tracks `(lease_id, client_kind, pid, expires_at)` with heartbeat and connection-bound
//! cleanup, signaling [`Transition::FirstLeaseAcquired`] and [`Transition::LastLeaseReleased`].

use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// Transition event when active lease count crosses zero.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Transition {
    /// Active lease count transitioned from 0 to 1.
    FirstLeaseAcquired,
    /// Active lease count transitioned from 1 to 0.
    LastLeaseReleased,
}

/// Metadata recorded for an active harness lease.
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct LeaseEntry {
    /// Unique lease identifier.
    pub lease_id: String,
    /// Kind of client harness (e.g. "gui", "cli", "mcp").
    pub client_kind: String,
    /// Process ID of client harness if known.
    pub pid: Option<u32>,
    /// Connection identifier if bound to a TCP connection.
    pub conn_id: Option<u64>,
    /// Remaining TTL in seconds.
    pub ttl_secs: u64,
}

struct InternalLease {
    lease_id: String,
    client_kind: String,
    pid: Option<u32>,
    conn_id: Option<u64>,
    expires_at: Instant,
    ttl: Duration,
}

/// Callback invoked asynchronously whenever active leases cross `0 <-> 1`.
pub type TransitionHook = Arc<dyn Fn(Transition) + Send + Sync>;

/// Thread-safe registry for daemon client leases.
#[derive(Default)]
pub struct LeaseRegistry {
    leases: Mutex<HashMap<String, InternalLease>>,
    transition_hook: Mutex<Option<TransitionHook>>,
}

impl LeaseRegistry {
    /// Default TTL for leases when unspecified (30 seconds).
    pub const DEFAULT_TTL: Duration = Duration::from_secs(30);

    /// Creates a new empty lease registry.
    #[must_use]
    pub fn new() -> Self {
        Self {
            leases: Mutex::new(HashMap::new()),
            transition_hook: Mutex::new(None),
        }
    }

    /// Registers or clears a hook invoked whenever [`Transition`] occurs (`0 -> 1` or `1 -> 0`).
    pub fn set_transition_hook(&self, hook: Option<TransitionHook>) {
        if let Ok(mut guard) = self.transition_hook.lock() {
            *guard = hook;
        }
    }

    fn notify_transition(&self, transition: Option<Transition>) {
        if let Some(t) = transition
            && let Some(hook) = self.transition_hook.lock().ok().and_then(|g| g.clone())
        {
            hook(t);
        }
    }

    /// Acquires a new lease, returning the lease id and optional transition.
    pub fn acquire(
        &self,
        client_kind: impl Into<String>,
        pid: Option<u32>,
        conn_id: Option<u64>,
        ttl: Option<Duration>,
    ) -> (String, Option<Transition>) {
        let ttl = ttl.unwrap_or(Self::DEFAULT_TTL);
        let lease_id = format!("lease-{}", uuid::Uuid::new_v4());
        let transition = {
            let mut map = self.leases.lock().unwrap_or_else(|e| e.into_inner());
            self.purge_expired_locked(&mut map);
            let before_count = map.len();
            map.insert(
                lease_id.clone(),
                InternalLease {
                    lease_id: lease_id.clone(),
                    client_kind: client_kind.into(),
                    pid,
                    conn_id,
                    expires_at: Instant::now() + ttl,
                    ttl,
                },
            );
            (before_count == 0).then_some(Transition::FirstLeaseAcquired)
        };
        self.notify_transition(transition);
        (lease_id, transition)
    }

    /// Extends a lease's expiration time.
    pub fn heartbeat(&self, lease_id: &str) -> bool {
        let mut map = self.leases.lock().unwrap_or_else(|e| e.into_inner());
        self.purge_expired_locked(&mut map);
        if let Some(entry) = map.get_mut(lease_id) {
            entry.expires_at = Instant::now() + entry.ttl;
            true
        } else {
            false
        }
    }

    /// Explicitly releases a lease by ID, returning optional transition.
    pub fn release(&self, lease_id: &str) -> (bool, Option<Transition>) {
        let (removed, transition) = {
            let mut map = self.leases.lock().unwrap_or_else(|e| e.into_inner());
            let purged = self.purge_expired_locked(&mut map);
            let before_count = map.len();
            let removed = map.remove(lease_id).is_some();
            let after_count = map.len();
            let transition = if before_count > 0 && after_count == 0 {
                Some(Transition::LastLeaseReleased)
            } else {
                purged
            };
            (removed, transition)
        };
        self.notify_transition(transition);
        (removed, transition)
    }

    /// Releases all leases bound to a specific connection ID upon disconnect.
    pub fn release_conn_leases(&self, conn_id: u64) -> (usize, Option<Transition>) {
        let (removed, transition) = {
            let mut map = self.leases.lock().unwrap_or_else(|e| e.into_inner());
            let purged = self.purge_expired_locked(&mut map);
            let before_count = map.len();
            let mut removed = 0;
            map.retain(|_, entry| {
                if entry.conn_id == Some(conn_id) {
                    removed += 1;
                    false
                } else {
                    true
                }
            });
            let after_count = map.len();
            let transition = if before_count > 0 && after_count == 0 {
                Some(Transition::LastLeaseReleased)
            } else {
                purged
            };
            (removed, transition)
        };
        self.notify_transition(transition);
        (removed, transition)
    }

    /// Returns current active leases snapshot.
    pub fn list(&self) -> Vec<LeaseEntry> {
        let mut map = self.leases.lock().unwrap_or_else(|e| e.into_inner());
        self.purge_expired_locked(&mut map);
        let now = Instant::now();
        map.values()
            .map(|l| LeaseEntry {
                lease_id: l.lease_id.clone(),
                client_kind: l.client_kind.clone(),
                pid: l.pid,
                conn_id: l.conn_id,
                ttl_secs: l.expires_at.saturating_duration_since(now).as_secs(),
            })
            .collect()
    }

    /// Number of active leases.
    pub fn count(&self) -> usize {
        let mut map = self.leases.lock().unwrap_or_else(|e| e.into_inner());
        self.purge_expired_locked(&mut map);
        map.len()
    }

    fn purge_expired_locked(&self, map: &mut HashMap<String, InternalLease>) -> Option<Transition> {
        let before = map.len();
        let now = Instant::now();
        map.retain(|_, v| v.expires_at > now);
        let after = map.len();
        if before > 0 && after == 0 {
            Some(Transition::LastLeaseReleased)
        } else {
            None
        }
    }
}

/// Global shared handle for daemon lease registry.
pub type SharedLeaseRegistry = Arc<LeaseRegistry>;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn acquire_heartbeat_release_transitions() {
        let reg = LeaseRegistry::new();
        assert_eq!(reg.count(), 0);

        let (id1, t1) = reg.acquire("gui", Some(1234), Some(1), Some(Duration::from_secs(10)));
        assert_eq!(t1, Some(Transition::FirstLeaseAcquired));
        assert_eq!(reg.count(), 1);

        let (id2, t2) = reg.acquire("cli", Some(5678), Some(2), Some(Duration::from_secs(10)));
        assert_eq!(t2, None);
        assert_eq!(reg.count(), 2);

        assert!(reg.heartbeat(&id1));
        assert!(!reg.heartbeat("unknown"));

        let (rel1, t_rel1) = reg.release(&id1);
        assert!(rel1);
        assert_eq!(t_rel1, None);
        assert_eq!(reg.count(), 1);

        let (rel2, t_rel2) = reg.release(&id2);
        assert!(rel2);
        assert_eq!(t_rel2, Some(Transition::LastLeaseReleased));
        assert_eq!(reg.count(), 0);
    }

    #[test]
    fn release_conn_leases() {
        let reg = LeaseRegistry::new();
        let (_id1, _) = reg.acquire("gui", None, Some(42), None);
        let (_id2, _) = reg.acquire("gui-tab", None, Some(42), None);
        let (_id3, _) = reg.acquire("cli", None, Some(99), None);
        assert_eq!(reg.count(), 3);

        let (removed, t) = reg.release_conn_leases(42);
        assert_eq!(removed, 2);
        assert_eq!(t, None);
        assert_eq!(reg.count(), 1);

        let (removed2, t2) = reg.release_conn_leases(99);
        assert_eq!(removed2, 1);
        assert_eq!(t2, Some(Transition::LastLeaseReleased));
        assert_eq!(reg.count(), 0);
    }
}
