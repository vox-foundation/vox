//! Persisted compiler-repair circuit breakers (`feedback-loop-state.json`).
//!
//! The agent loop already caps repair retries within one turn; this store carries
//! the count across turns and sessions per `(workspace, file)`, so an agent cannot
//! loop on the same broken file forever by starting new sessions. Entries expire
//! after [`BreakerStore::ttl_secs`] without a new failure, and a success resets them.
//!
//! Writes are atomic (temp file in the same directory, then rename). A corrupt or
//! unreadable state file never wedges the agent: it is moved aside to
//! `feedback-loop-state.json.corrupt` and counting starts fresh (the in-turn cap in
//! the agent loop still applies meanwhile).

use std::collections::BTreeMap;
use std::io::Write;
use std::path::{Path, PathBuf};

/// File name under `<VOX_HOME or ~/.vox>/state/`.
pub const STATE_FILE_NAME: &str = "feedback-loop-state.json";
/// Consecutive failed repair attempts on one file that open the breaker.
pub const DEFAULT_TRIP_AFTER: u32 = 5;
/// Seconds without a new failure after which an entry is forgotten.
pub const DEFAULT_TTL_SECS: u64 = 6 * 60 * 60;

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct BreakerEntry {
    pub failures: u32,
    pub first_failure_unix: u64,
    pub last_failure_unix: u64,
}

#[derive(Debug, Default, serde::Serialize, serde::Deserialize)]
struct StateFile {
    version: u32,
    /// workspace -> file -> entry
    #[serde(default)]
    repair: BTreeMap<String, BTreeMap<String, BreakerEntry>>,
}

/// What the repair path should do after recording an outcome.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BreakerStatus {
    pub failures: u32,
    pub open: bool,
    /// The state file was corrupt and has been reset on this call.
    pub recovered_from_corruption: bool,
}

pub struct BreakerStore {
    path: PathBuf,
    pub trip_after: u32,
    pub ttl_secs: u64,
}

/// One process-wide lock so concurrent turns do not lose each other's updates.
/// ponytail: in-process only; two processes sharing the file are last-writer-wins.
static LOCK: parking_lot::Mutex<()> = parking_lot::Mutex::new(());

fn now_unix() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

impl BreakerStore {
    #[must_use]
    pub fn at(path: PathBuf) -> Self {
        Self {
            path,
            trip_after: DEFAULT_TRIP_AFTER,
            ttl_secs: DEFAULT_TTL_SECS,
        }
    }

    /// The store at `~/.vox/state/feedback-loop-state.json` (honors `VOX_HOME`, so
    /// tests stay hermetic).
    #[must_use]
    pub fn default_store() -> Self {
        Self::at(
            vox_config::paths::dot_vox_user_dir()
                .join("state")
                .join(STATE_FILE_NAME),
        )
    }

    #[must_use]
    pub fn path(&self) -> &Path {
        &self.path
    }

    /// Load, dropping expired entries. Returns `(state, recovered_from_corruption)`.
    fn load(&self, now: u64) -> (StateFile, bool) {
        let raw = match std::fs::read(&self.path) {
            Ok(b) => b,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                return (
                    StateFile {
                        version: 1,
                        ..Default::default()
                    },
                    false,
                );
            }
            Err(e) => {
                tracing::warn!(path = %self.path.display(), error = %e, "breaker state unreadable; starting fresh");
                return (
                    StateFile {
                        version: 1,
                        ..Default::default()
                    },
                    true,
                );
            }
        };
        match serde_json::from_slice::<StateFile>(&raw) {
            Ok(mut s) if s.version == 1 => {
                for files in s.repair.values_mut() {
                    files.retain(|_, e| now.saturating_sub(e.last_failure_unix) < self.ttl_secs);
                }
                s.repair.retain(|_, f| !f.is_empty());
                (s, false)
            }
            _ => {
                let aside = self.path.with_extension("json.corrupt");
                let _ = std::fs::rename(&self.path, &aside);
                tracing::warn!(path = %self.path.display(), aside = %aside.display(), "breaker state corrupt; moved aside, starting fresh");
                (
                    StateFile {
                        version: 1,
                        ..Default::default()
                    },
                    true,
                )
            }
        }
    }

    fn store(&self, s: &StateFile) -> std::io::Result<()> {
        let dir = self.path.parent().unwrap_or_else(|| Path::new("."));
        std::fs::create_dir_all(dir)?;
        let mut tmp = tempfile::NamedTempFile::new_in(dir)?;
        tmp.write_all(&serde_json::to_vec_pretty(s).map_err(std::io::Error::other)?)?;
        tmp.as_file().sync_all()?;
        tmp.persist(&self.path).map_err(|e| e.error)?;
        Ok(())
    }

    fn status(&self, failures: u32, recovered: bool) -> BreakerStatus {
        BreakerStatus {
            failures,
            open: failures >= self.trip_after,
            recovered_from_corruption: recovered,
        }
    }

    /// Current status without changing anything.
    #[must_use]
    pub fn check(&self, workspace: &str, file: &str) -> BreakerStatus {
        let _g = LOCK.lock();
        let (s, rec) = self.load(now_unix());
        let n = s
            .repair
            .get(workspace)
            .and_then(|f| f.get(file))
            .map_or(0, |e| e.failures);
        self.status(n, rec)
    }

    /// Record one failed repair attempt on `file`; persists and returns the new status.
    pub fn record_failure(&self, workspace: &str, file: &str) -> BreakerStatus {
        self.record_failure_at(workspace, file, now_unix())
    }

    fn record_failure_at(&self, workspace: &str, file: &str, now: u64) -> BreakerStatus {
        let _g = LOCK.lock();
        let (mut s, rec) = self.load(now);
        let e = s
            .repair
            .entry(workspace.to_string())
            .or_default()
            .entry(file.to_string())
            .or_insert(BreakerEntry {
                failures: 0,
                first_failure_unix: now,
                last_failure_unix: now,
            });
        e.failures = e.failures.saturating_add(1);
        e.last_failure_unix = now;
        let n = e.failures;
        if let Err(err) = self.store(&s) {
            tracing::warn!(path = %self.path.display(), error = %err, "breaker state not persisted");
        }
        self.status(n, rec)
    }

    /// A clean result on `file` closes its breaker.
    pub fn record_success(&self, workspace: &str, file: &str) {
        let _g = LOCK.lock();
        let (mut s, _) = self.load(now_unix());
        let Some(files) = s.repair.get_mut(workspace) else {
            return;
        };
        if files.remove(file).is_none() {
            return;
        }
        if files.is_empty() {
            s.repair.remove(workspace);
        }
        if let Err(err) = self.store(&s) {
            tracing::warn!(path = %self.path.display(), error = %err, "breaker state not persisted");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn store() -> (tempfile::TempDir, BreakerStore) {
        let dir = tempfile::tempdir().unwrap();
        let mut s = BreakerStore::at(dir.path().join(STATE_FILE_NAME));
        s.trip_after = 3;
        (dir, s)
    }

    #[test]
    fn trips_after_threshold_and_persists_across_instances() {
        let (dir, s) = store();
        assert!(!s.record_failure("/ws", "a.vox").open);
        assert!(!s.record_failure("/ws", "a.vox").open);
        // A fresh store (new session/process) sees the persisted count.
        let mut s2 = BreakerStore::at(dir.path().join(STATE_FILE_NAME));
        s2.trip_after = 3;
        let st = s2.record_failure("/ws", "a.vox");
        assert!(st.open && st.failures == 3, "{st:?}");
        assert!(s2.check("/ws", "a.vox").open);
        // Scoped by (workspace, file).
        assert_eq!(s2.check("/ws", "b.vox").failures, 0);
        assert_eq!(s2.check("/other", "a.vox").failures, 0);
        let on_disk: serde_json::Value =
            serde_json::from_slice(&std::fs::read(s2.path()).unwrap()).unwrap();
        assert_eq!(on_disk["repair"]["/ws"]["a.vox"]["failures"], 3);
    }

    #[test]
    fn success_resets_and_expiry_forgets() {
        let (_d, s) = store();
        for _ in 0..3 {
            s.record_failure("/ws", "a.vox");
        }
        assert!(s.check("/ws", "a.vox").open);
        s.record_success("/ws", "a.vox");
        assert_eq!(s.check("/ws", "a.vox").failures, 0);

        let old = now_unix() - s.ttl_secs - 10;
        s.record_failure_at("/ws", "b.vox", old);
        s.record_failure_at("/ws", "b.vox", old);
        // Stale entries are dropped on load, so this is a first failure again.
        assert_eq!(s.record_failure("/ws", "b.vox").failures, 1);
    }

    #[test]
    fn corrupt_file_is_moved_aside_and_counting_restarts() {
        let (_d, s) = store();
        std::fs::write(s.path(), b"{not json").unwrap();
        let st = s.record_failure("/ws", "a.vox");
        assert!(
            st.recovered_from_corruption && st.failures == 1 && !st.open,
            "{st:?}"
        );
        assert!(s.path().with_extension("json.corrupt").exists());
        // The rewritten file is valid again.
        assert!(!s.check("/ws", "a.vox").recovered_from_corruption);
        // Wrong version also counts as corrupt, not as trusted state.
        std::fs::write(s.path(), br#"{"version":9,"repair":{"/ws":{"a.vox":{"failures":99,"first_failure_unix":0,"last_failure_unix":0}}}}"#).unwrap();
        assert!(s.check("/ws", "a.vox").recovered_from_corruption);
        // No temp files left behind by atomic writes.
        let stray = std::fs::read_dir(s.path().parent().unwrap())
            .unwrap()
            .filter_map(Result::ok)
            .filter(|e| e.file_name().to_string_lossy().starts_with(".tmp"))
            .count();
        assert_eq!(stray, 0);
    }
}
