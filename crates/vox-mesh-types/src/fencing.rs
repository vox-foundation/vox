//! Monotonic lease fencing tokens, task resource profiles, explicit execution
//! outcomes, and content-addressed idempotency deduplication primitives.

use std::collections::HashMap;
use std::sync::Mutex;

use serde::{Deserialize, Serialize};

/// Monotonic generation token attached to execution leases and task results so
/// stale/late workers cannot renew an expired lease or overwrite a takeover.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default, Serialize, Deserialize,
)]
#[serde(transparent)]
pub struct FencingEpoch(pub u64);

impl FencingEpoch {
    /// Return the next strictly higher generation (saturating at `u64::MAX`).
    #[must_use]
    pub fn next(self) -> Self {
        Self(self.0.saturating_add(1))
    }

    /// Return `true` when `self` predates `current` and must be rejected as stale.
    #[must_use]
    pub fn is_stale_against(self, current: Self) -> bool {
        self.0 < current.0
    }
}

/// Coarse workload placement class used by the capacity-aware mesh scheduler.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum TaskWorkloadClass {
    #[default]
    CpuBound,
    GpuInference,
    GpuHeavy,
}

/// Typed hardware & residency requirements attached to dispatched mesh tasks.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct TaskResourceProfile {
    pub workload_class: TaskWorkloadClass,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub min_vram_mb: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub required_model: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub estimated_memory_mb: Option<u64>,
}

/// Explicit terminal outcome for remote task execution (replaces silent `no-exec`
/// fake `success: true` echoes).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "status", rename_all = "snake_case")]
pub enum ExecutionOutcome {
    Completed {
        output: String,
    },
    Declined {
        reason: String,
    },
    Failed {
        error: String,
    },
    Fenced {
        expected_epoch: u64,
        received_epoch: u64,
    },
    Cancelled {
        reason: String,
    },
}

/// Result of attempting to claim an idempotent task key.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "claim", rename_all = "snake_case")]
pub enum IdempotencyClaim {
    Acquired {
        fencing_epoch: u64,
    },
    AlreadyInFlight {
        holder_node_id: String,
        fencing_epoch: u64,
    },
    AlreadyCompleted {
        fencing_epoch: u64,
        outcome: ExecutionOutcome,
    },
}

#[derive(Debug, Clone)]
struct IdempotencyEntry {
    holder_node_id: String,
    fencing_epoch: u64,
    terminal_outcome: Option<ExecutionOutcome>,
}

/// Atomic in-memory content-addressed idempotency and fencing-epoch ledger.
///
/// Prevents duplicate execution and rejects stale writes from late workers after
/// a lease timeout takeover.
#[derive(Debug, Default)]
pub struct IdempotencyLedger {
    entries: Mutex<HashMap<String, IdempotencyEntry>>,
}

impl IdempotencyLedger {
    /// Construct an empty idempotency ledger.
    #[must_use]
    pub fn new() -> Self {
        Self {
            entries: Mutex::new(HashMap::new()),
        }
    }

    /// Attempt to acquire an exclusive execution claim for `idempotency_key`.
    pub fn try_claim(&self, idempotency_key: &str, holder_node_id: &str) -> IdempotencyClaim {
        let mut map = self
            .entries
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if let Some(existing) = map.get(idempotency_key) {
            if let Some(outcome) = &existing.terminal_outcome {
                return IdempotencyClaim::AlreadyCompleted {
                    fencing_epoch: existing.fencing_epoch,
                    outcome: outcome.clone(),
                };
            }
            return IdempotencyClaim::AlreadyInFlight {
                holder_node_id: existing.holder_node_id.clone(),
                fencing_epoch: existing.fencing_epoch,
            };
        }
        let fencing_epoch = 1;
        map.insert(
            idempotency_key.to_string(),
            IdempotencyEntry {
                holder_node_id: holder_node_id.to_string(),
                fencing_epoch,
                terminal_outcome: None,
            },
        );
        IdempotencyClaim::Acquired { fencing_epoch }
    }

    /// Transfer an expired/evicted in-flight claim to `new_holder_node_id` and
    /// bump its monotonic `fencing_epoch`. Returns `None` if the key does not
    /// exist or already reached a terminal outcome.
    pub fn force_takeover(&self, idempotency_key: &str, new_holder_node_id: &str) -> Option<u64> {
        let mut map = self
            .entries
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let entry = map.get_mut(idempotency_key)?;
        if entry.terminal_outcome.is_some() {
            return None;
        }
        entry.fencing_epoch = FencingEpoch(entry.fencing_epoch).next().0;
        entry.holder_node_id = new_holder_node_id.to_string();
        Some(entry.fencing_epoch)
    }

    /// Commit a terminal outcome iff `fencing_epoch` matches the active epoch
    /// and no terminal outcome has already been recorded.
    pub fn commit_fenced(
        &self,
        idempotency_key: &str,
        fencing_epoch: u64,
        outcome: ExecutionOutcome,
    ) -> Result<(), ExecutionOutcome> {
        let mut map = self
            .entries
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let Some(entry) = map.get_mut(idempotency_key) else {
            return Err(ExecutionOutcome::Fenced {
                expected_epoch: 0,
                received_epoch: fencing_epoch,
            });
        };
        if let Some(existing) = &entry.terminal_outcome {
            return Err(existing.clone());
        }
        if fencing_epoch != entry.fencing_epoch {
            return Err(ExecutionOutcome::Fenced {
                expected_epoch: entry.fencing_epoch,
                received_epoch: fencing_epoch,
            });
        }
        entry.terminal_outcome = Some(outcome);
        Ok(())
    }

    /// Read the cached terminal outcome for `idempotency_key`, if completed.
    #[must_use]
    pub fn get_outcome(&self, idempotency_key: &str) -> Option<ExecutionOutcome> {
        let map = self
            .entries
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        map.get(idempotency_key)
            .and_then(|e| e.terminal_outcome.clone())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fencing_epoch_advances_monotonically_and_detects_staleness() {
        let e1 = FencingEpoch(1);
        let e2 = e1.next();
        assert_eq!(e2, FencingEpoch(2));
        assert!(e1.is_stale_against(e2));
        assert!(!e2.is_stale_against(e2));
        assert!(!e2.is_stale_against(e1));
        assert_eq!(FencingEpoch(u64::MAX).next(), FencingEpoch(u64::MAX));
    }

    #[test]
    fn ledger_deduplicates_in_flight_and_replays_completed_outcome() {
        let ledger = IdempotencyLedger::new();
        assert_eq!(
            ledger.try_claim("key-1", "node-a"),
            IdempotencyClaim::Acquired { fencing_epoch: 1 }
        );
        assert_eq!(
            ledger.try_claim("key-1", "node-b"),
            IdempotencyClaim::AlreadyInFlight {
                holder_node_id: "node-a".into(),
                fencing_epoch: 1
            }
        );
        let ok = ExecutionOutcome::Completed {
            output: "42".into(),
        };
        assert!(ledger.commit_fenced("key-1", 1, ok.clone()).is_ok());
        assert_eq!(ledger.get_outcome("key-1"), Some(ok.clone()));
        assert_eq!(
            ledger.try_claim("key-1", "node-c"),
            IdempotencyClaim::AlreadyCompleted {
                fencing_epoch: 1,
                outcome: ok.clone()
            }
        );
        assert_eq!(ledger.force_takeover("key-1", "node-c"), None);
        assert_eq!(
            ledger.commit_fenced(
                "key-1",
                1,
                ExecutionOutcome::Failed {
                    error: "late".into()
                }
            ),
            Err(ok)
        );
    }

    #[test]
    fn stale_worker_is_fenced_after_takeover() {
        let ledger = IdempotencyLedger::new();
        let IdempotencyClaim::Acquired { fencing_epoch: e1 } = ledger.try_claim("key-2", "node-a")
        else {
            panic!("expected acquired");
        };
        let e2 = ledger.force_takeover("key-2", "node-b").expect("takeover");
        assert!(e2 > e1);

        // Delayed Node A tries to commit with stale e1 -> deterministically fenced.
        let stale = ledger.commit_fenced(
            "key-2",
            e1,
            ExecutionOutcome::Completed {
                output: "zombie".into(),
            },
        );
        assert_eq!(
            stale,
            Err(ExecutionOutcome::Fenced {
                expected_epoch: e2,
                received_epoch: e1
            })
        );
        assert_eq!(ledger.get_outcome("key-2"), None);

        // Surviving Node B commits with e2 -> accepted once.
        let fresh = ExecutionOutcome::Completed {
            output: "winner".into(),
        };
        assert!(ledger.commit_fenced("key-2", e2, fresh.clone()).is_ok());
        assert_eq!(ledger.get_outcome("key-2"), Some(fresh));
    }
}
