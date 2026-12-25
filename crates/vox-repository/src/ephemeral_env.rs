//! Ephemeral port, DB overlay, and bounded build-target slot allocator (`DDD-P7`, `DDD-P8`).

use serde::{Deserialize, Serialize};
use std::collections::{BTreeSet, HashMap};
use std::path::PathBuf;

/// Key identifying one workspace slot owned by a Project Tab agent.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct EphemeralSlotKey {
    pub project_slug: String,
    pub repo_slug: String,
    pub agent_slot: String,
}

/// Disjoint resource lease returned by [`EphemeralEnvAllocator`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SlotLease {
    pub slot_index: usize,
    pub port_start: u16,
    pub port_end: u16,
    pub db_path: PathBuf,
    pub target_dir: PathBuf,
    pub env_overrides: Vec<(String, String)>,
}

/// Bounded allocator preventing port, SQLite DB, and `target/` thrashing across
/// concurrent multi-repo Project Tabs.
#[derive(Debug, Clone)]
pub struct EphemeralEnvAllocator {
    root_dir: PathBuf,
    base_port: u16,
    ports_per_slot: u16,
    max_concurrent_slots: usize,
    use_sccache: bool,
    free_slots: BTreeSet<usize>,
    active: HashMap<EphemeralSlotKey, SlotLease>,
}

impl EphemeralEnvAllocator {
    /// Construct a new allocator with explicit bounds.
    #[must_use]
    pub fn new(
        root_dir: PathBuf,
        base_port: u16,
        ports_per_slot: u16,
        max_concurrent_slots: usize,
        use_sccache: bool,
    ) -> Self {
        Self {
            root_dir,
            base_port,
            ports_per_slot,
            max_concurrent_slots,
            use_sccache,
            free_slots: (0..max_concurrent_slots).collect(),
            active: HashMap::new(),
        }
    }

    /// Allocate (or return existing idempotent lease for) `key`.
    pub fn allocate(&mut self, key: EphemeralSlotKey) -> Result<SlotLease, String> {
        if let Some(existing) = self.active.get(&key) {
            return Ok(existing.clone());
        }
        if self.ports_per_slot == 0 {
            return Err("ports_per_slot must be >= 1".to_owned());
        }
        let slot_index = self
            .free_slots
            .pop_first()
            .ok_or_else(|| format!("all {} ephemeral slots in use", self.max_concurrent_slots))?;
        let slot_u16 = u16::try_from(slot_index)
            .map_err(|_| "ephemeral slot index exceeds u16::MAX".to_owned())?;
        let offset = slot_u16
            .checked_mul(self.ports_per_slot)
            .ok_or_else(|| "ephemeral port range overflow".to_owned())?;
        let port_start = self
            .base_port
            .checked_add(offset)
            .ok_or_else(|| "ephemeral port_start overflow".to_owned())?;
        let port_end = port_start
            .checked_add(self.ports_per_slot.saturating_sub(1))
            .ok_or_else(|| "ephemeral port_end overflow".to_owned())?;

        let db_path = self
            .root_dir
            .join("db")
            .join(format!("ws-slot-{slot_index}.sqlite"));
        let target_dir = self
            .root_dir
            .join("target")
            .join(format!("ws-slot-{slot_index}"));

        let mut env_overrides = vec![
            ("VOX_DB_PATH".to_owned(), db_path.display().to_string()),
            (
                "CARGO_TARGET_DIR".to_owned(),
                target_dir.display().to_string(),
            ),
            ("VOX_PORT_START".to_owned(), port_start.to_string()),
            ("VOX_PORT_END".to_owned(), port_end.to_string()),
        ];
        if self.use_sccache {
            env_overrides.push(("RUSTC_WRAPPER".to_owned(), "sccache".to_owned()));
        }

        let lease = SlotLease {
            slot_index,
            port_start,
            port_end,
            db_path,
            target_dir,
            env_overrides,
        };
        self.active.insert(key, lease.clone());
        Ok(lease)
    }

    /// Release a slot back to the free pool for deterministic reuse.
    pub fn release(&mut self, key: &EphemeralSlotKey) -> Option<SlotLease> {
        let lease = self.active.remove(key)?;
        self.free_slots.insert(lease.slot_index);
        Some(lease)
    }

    /// Snapshot of currently leased slots.
    #[must_use]
    pub fn active_leases(&self) -> Vec<(EphemeralSlotKey, SlotLease)> {
        self.active
            .iter()
            .map(|(k, v)| (k.clone(), v.clone()))
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn key(proj: &str, repo: &str, slot: &str) -> EphemeralSlotKey {
        EphemeralSlotKey {
            project_slug: proj.into(),
            repo_slug: repo.into(),
            agent_slot: slot.into(),
        }
    }

    #[test]
    fn ddd_p8_disjoint_ports_db_and_slot_reclamation() {
        let dir = tempfile::tempdir().unwrap();
        let mut alloc = EphemeralEnvAllocator::new(dir.path().to_path_buf(), 41_000, 10, 3, true);

        let l0 = alloc.allocate(key("alpha", "api", "s1")).unwrap();
        let l1 = alloc.allocate(key("beta", "api", "s2")).unwrap();
        let l2 = alloc.allocate(key("gamma", "web", "s3")).unwrap();

        // Exhaustion errors deterministically.
        assert!(alloc.allocate(key("delta", "web", "s4")).is_err());

        // Zero overlapping port ranges and distinct DB / target paths.
        assert_eq!((l0.port_start, l0.port_end), (41_000, 41_009));
        assert_eq!((l1.port_start, l1.port_end), (41_010, 41_019));
        assert_eq!((l2.port_start, l2.port_end), (41_020, 41_029));
        assert_ne!(l0.db_path, l1.db_path);
        assert_ne!(l1.db_path, l2.db_path);
        assert_ne!(l0.target_dir, l1.target_dir);
        assert!(
            l0.env_overrides
                .iter()
                .any(|(k, v)| k == "RUSTC_WRAPPER" && v == "sccache")
        );

        // Release slot 0 -> next allocation reuses slot 0 cleanly.
        assert!(alloc.release(&key("alpha", "api", "s1")).is_some());
        let reused = alloc.allocate(key("delta", "web", "s4")).unwrap();
        assert_eq!(reused.slot_index, 0);
        assert_eq!(reused.port_start, 41_000);
        assert_eq!(alloc.active_leases().len(), 3);
    }
}
