//! BLAKE3 single-flight work deduplication bus (`COORD-03`, `DDD-P10`).
//!
//! Uses `vox_crypto::secure_hash` and `vox_crypto::hex_encode` (zero direct
//! `blake3`/`sha2` imports). Ensures concurrent identical work across Project
//! Tabs and external CLI/MCP agents executes exactly once.

use parking_lot::Mutex;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::future::Future;
use std::sync::Arc;
use tokio::sync::Notify;

/// Content- and tree-addressed deduplication key computed via `vox_crypto`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct WorkDedupKey(pub String);

impl WorkDedupKey {
    /// Compute a canonical length-prefixed BLAKE3 hex key over `(repo_id, jj_tree_id, task_kind, payload)`.
    #[must_use]
    pub fn compute(repo_id: &str, jj_tree_id: &str, task_kind: &str, payload: &str) -> Self {
        let mut buf = Vec::with_capacity(
            repo_id.len() + jj_tree_id.len() + task_kind.len() + payload.len() + 32,
        );
        for part in [repo_id, jj_tree_id, task_kind, payload] {
            buf.extend_from_slice(&(part.len() as u64).to_le_bytes());
            buf.extend_from_slice(part.as_bytes());
        }
        let digest = vox_crypto::secure_hash(&buf);
        Self(vox_crypto::hex_encode(&digest))
    }
}

enum DedupEntry {
    InFlight(Arc<Notify>),
    Completed {
        expires_at_ms: u64,
        payload: Vec<u8>,
    },
}

/// RAII cleanup guard ensuring cancelled or failed leaders release waiters.
struct InFlightGuard<'a> {
    map: &'a Mutex<HashMap<WorkDedupKey, DedupEntry>>,
    key: WorkDedupKey,
    notify: Arc<Notify>,
    finished: bool,
}

impl Drop for InFlightGuard<'_> {
    fn drop(&mut self) {
        if !self.finished {
            self.map.lock().remove(&self.key);
            self.notify.notify_waiters();
        }
    }
}

/// Coalesces identical concurrent work into a single execution with optional TTL caching.
pub struct SingleFlightDedupBus {
    entries: Mutex<HashMap<WorkDedupKey, DedupEntry>>,
}

impl Default for SingleFlightDedupBus {
    fn default() -> Self {
        Self::new()
    }
}

impl SingleFlightDedupBus {
    /// Construct an empty single-flight bus.
    #[must_use]
    pub fn new() -> Self {
        Self {
            entries: Mutex::new(HashMap::new()),
        }
    }

    /// Execute `work` once for `key`; concurrent waiters receive the leader's
    /// bytes without re-running `work`. Failed or cancelled leaders remove the
    /// in-flight entry so subsequent callers can retry cleanly.
    pub async fn execute_once<F, Fut>(
        &self,
        key: WorkDedupKey,
        now_ms: u64,
        ttl_ms: u64,
        work: F,
    ) -> Result<Vec<u8>, String>
    where
        F: FnOnce() -> Fut,
        Fut: Future<Output = Result<Vec<u8>, String>>,
    {
        enum SlotAction {
            Cached(Vec<u8>),
            Wait(std::pin::Pin<Box<tokio::sync::futures::OwnedNotified>>),
            Lead(Arc<Notify>),
        }

        loop {
            let action = {
                let mut map = self.entries.lock();
                match map.get(&key) {
                    Some(DedupEntry::Completed {
                        expires_at_ms,
                        payload,
                    }) if *expires_at_ms > now_ms => SlotAction::Cached(payload.clone()),
                    Some(DedupEntry::InFlight(notify)) => {
                        let mut notified = Box::pin(notify.clone().notified_owned());
                        notified.as_mut().enable();
                        SlotAction::Wait(notified)
                    }
                    _ => {
                        // Prune expired completed entries on insert to bound memory.
                        map.retain(|_, v| !matches!(v, DedupEntry::Completed { expires_at_ms, .. } if *expires_at_ms <= now_ms));
                        let notify = Arc::new(Notify::new());
                        map.insert(key.clone(), DedupEntry::InFlight(notify.clone()));
                        SlotAction::Lead(notify)
                    }
                }
            };

            match action {
                SlotAction::Cached(payload) => return Ok(payload),
                SlotAction::Wait(notified) => notified.await,
                SlotAction::Lead(notify) => {
                    let mut guard = InFlightGuard {
                        map: &self.entries,
                        key: key.clone(),
                        notify: notify.clone(),
                        finished: false,
                    };
                    let result = work().await;
                    match result {
                        Ok(payload) => {
                            let mut map = self.entries.lock();
                            map.insert(
                                key.clone(),
                                DedupEntry::Completed {
                                    expires_at_ms: now_ms.saturating_add(ttl_ms),
                                    payload: payload.clone(),
                                },
                            );
                            drop(map);
                            guard.finished = true;
                            notify.notify_waiters();
                            return Ok(payload);
                        }
                        Err(err) => {
                            self.entries.lock().remove(&key);
                            guard.finished = true;
                            notify.notify_waiters();
                            return Err(err);
                        }
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};

    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn ddd_p10_three_concurrent_callers_execute_once() {
        let bus = Arc::new(SingleFlightDedupBus::new());
        let counter = Arc::new(AtomicUsize::new(0));
        let key = WorkDedupKey::compute("shared", "tree-1", "ast_scan", "payload");

        let mut handles = Vec::new();
        for _ in 0..3 {
            let b = bus.clone();
            let c = counter.clone();
            let k = key.clone();
            handles.push(tokio::spawn(async move {
                b.execute_once(k, 1_000, 5_000, || async {
                    c.fetch_add(1, Ordering::SeqCst);
                    tokio::task::yield_now().await;
                    tokio::task::yield_now().await;
                    Ok(b"scan-ok".to_vec())
                })
                .await
                .unwrap()
            }));
        }

        for h in handles {
            assert_eq!(h.await.unwrap(), b"scan-ok".to_vec());
        }
        assert_eq!(counter.load(Ordering::SeqCst), 1);

        // TTL cache hit skips re-execution.
        let cached = bus
            .execute_once(key.clone(), 2_000, 5_000, || async {
                counter.fetch_add(1, Ordering::SeqCst);
                Ok(b"should-not-run".to_vec())
            })
            .await
            .unwrap();
        assert_eq!(cached, b"scan-ok".to_vec());
        assert_eq!(counter.load(Ordering::SeqCst), 1);
    }

    #[tokio::test]
    async fn failed_leader_allows_retry() {
        let bus = SingleFlightDedupBus::new();
        let key = WorkDedupKey::compute("shared", "tree-2", "build", "x");
        assert!(
            bus.execute_once(key.clone(), 100, 1_000, || async { Err("boom".into()) })
                .await
                .is_err()
        );
        let ok = bus
            .execute_once(key, 110, 1_000, || async { Ok(b"retried".to_vec()) })
            .await
            .unwrap();
        assert_eq!(ok, b"retried".to_vec());
    }
}
