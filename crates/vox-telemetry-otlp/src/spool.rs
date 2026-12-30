//! Atomic local telemetry upload spool and [`SpoolSink`] (`SPOOL-01..02`, `CONSENT-03`).
//!
//! Always compiled (no `reqwest` or `remote` feature required). Only surface binaries
//! (`vox-cli`, `vox-gui`, `vox-orchestrator-d`) depend on `vox-telemetry-otlp` per `layers.toml`.

use std::collections::BTreeSet;
use std::fs::{self, File};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};
use uuid::Uuid;
use vox_telemetry::{TelemetryEvent, TelemetryRecorder};

use crate::otlp_json::{TelemetryResourceContext, to_otlp_log_with_resource};
use crate::project::project_event;
use crate::redact::redact_event;

/// Default cap on pending spool size before oldest-first eviction (`10 MiB`).
pub const DEFAULT_MAX_SPOOL_BYTES: u64 = 10 * 1024 * 1024;
/// Default cap on pending file age before eviction (`7 days`).
pub const DEFAULT_MAX_SPOOL_AGE: Duration = Duration::from_secs(7 * 24 * 60 * 60);
/// Full-directory prune runs once every 64 enqueues.
pub const PRUNE_EVERY_N_ENQUEUES: u64 = 64;
/// Lightweight metadata file read in $O(1)$ by CLI exit-time flush check.
pub const SPOOL_STATE_FILENAME: &str = ".spool-state.json";

/// Optional callback providing the active account's opted-in `tsub_<32hex>` subject ID.
pub type AccountSubjectProvider = Arc<dyn Fn() -> Option<String> + Send + Sync>;

/// Compact metadata persisted alongside `pending/` for $O(1)$ opportunistic drain checks.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct SpoolState {
    pub pending_count_est: usize,
    pub oldest_enqueue_unix: u64,
    pub last_drain_attempt_unix: u64,
    pub consecutive_failures: u32,
}

fn now_unix_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

/// Canonical user spool root: `$VOX_TELEMETRY_SPOOL_DIR` override or `~/.vox/telemetry-upload-queue`.
#[must_use]
pub fn canonical_spool_root() -> PathBuf {
    if let Ok(p) = std::env::var("VOX_TELEMETRY_SPOOL_DIR") {
        let t = p.trim();
        if !t.is_empty() {
            return PathBuf::from(t);
        }
    }
    #[cfg(windows)]
    {
        if let Some(profile) = std::env::var_os("USERPROFILE") {
            return PathBuf::from(profile)
                .join(".vox")
                .join("telemetry-upload-queue");
        }
    }
    if let Some(home) = std::env::var_os("HOME") {
        return PathBuf::from(home)
            .join(".vox")
            .join("telemetry-upload-queue");
    }
    PathBuf::from(".vox").join("telemetry-upload-queue")
}

/// Ensure `<root>/pending/` exists.
pub fn ensure_spool(root: &Path) -> std::io::Result<PathBuf> {
    let pending = root.join("pending");
    fs::create_dir_all(&pending)?;
    Ok(pending)
}

/// Read `.spool-state.json` in $O(1)$; returns default state if missing/corrupt.
#[must_use]
pub fn load_spool_state(root: &Path) -> SpoolState {
    let path = root.join(SPOOL_STATE_FILENAME);
    fs::read_to_string(path)
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default()
}

/// Persist `.spool-state.json` atomically via sibling temp write + rename.
pub fn save_spool_state(root: &Path, state: &SpoolState) -> std::io::Result<()> {
    fs::create_dir_all(root)?;
    let path = root.join(SPOOL_STATE_FILENAME);
    let tmp = root.join(format!(
        ".spool-state.tmp-{}-{}",
        std::process::id(),
        Uuid::new_v4()
    ));
    let bytes = serde_json::to_vec(state).map_err(std::io::Error::other)?;
    {
        let mut f = File::create(&tmp)?;
        f.write_all(&bytes)?;
        let _ = f.sync_data();
    }
    if let Err(err) = fs::rename(&tmp, &path) {
        let _ = fs::remove_file(&tmp);
        return Err(err);
    }
    Ok(())
}

/// Atomically enqueue a JSON envelope into `<root>/pending/<uuid>.json` using
/// sibling `.tmp-<uuid>-<pid>` write + `sync_data` + `fs::rename`.
pub fn enqueue_atomic(root: &Path, value: &serde_json::Value) -> std::io::Result<PathBuf> {
    let pending = ensure_spool(root)?;
    let id = Uuid::new_v4();
    let tmp = pending.join(format!(".tmp-{id}-{}", std::process::id()));
    let dest = pending.join(format!("{id}.json"));
    let body = serde_json::to_vec(value).map_err(std::io::Error::other)?;

    {
        let mut f = File::create(&tmp)?;
        f.write_all(&body)?;
        let _ = f.sync_data();
    }
    if let Err(err) = fs::rename(&tmp, &dest) {
        let _ = fs::remove_file(&tmp);
        return Err(err);
    }

    let now = now_unix_secs();
    let mut state = load_spool_state(root);
    state.pending_count_est = state.pending_count_est.saturating_add(1);
    if state.oldest_enqueue_unix == 0 {
        state.oldest_enqueue_unix = now;
    }
    let _ = save_spool_state(root, &state);
    Ok(dest)
}

/// Quarantine a corrupt or permanently rejected spool file under `<root>/quarantine/`.
pub fn quarantine_file(root: &Path, path: &Path) -> std::io::Result<()> {
    let qdir = root.join("quarantine");
    fs::create_dir_all(&qdir)?;
    let Some(name) = path.file_name() else {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            "missing spool filename",
        ));
    };
    let dest = qdir.join(name);
    fs::rename(path, dest)
}

/// Evict age-expired and oldest-first oversized files from `<root>/pending/`.
pub fn prune(root: &Path, max_bytes: u64, max_age: Duration) -> std::io::Result<(usize, u64)> {
    let pending = root.join("pending");
    if !pending.is_dir() {
        return Ok((0, 0));
    }
    let now = SystemTime::now();
    let mut removed_files = 0usize;
    let mut removed_bytes = 0u64;
    let mut remaining: Vec<(PathBuf, SystemTime, u64)> = Vec::new();

    for entry in fs::read_dir(&pending)?.flatten() {
        let path = entry.path();
        if path.extension().is_none_or(|ext| ext != "json") {
            continue;
        }
        let Ok(meta) = fs::metadata(&path) else {
            continue;
        };
        let mtime = meta.modified().unwrap_or(now);
        let size = meta.len();
        let age = now.duration_since(mtime).unwrap_or_default();
        if age > max_age {
            if fs::remove_file(&path).is_ok() {
                removed_files += 1;
                removed_bytes += size;
            }
            continue;
        }
        remaining.push((path, mtime, size));
    }

    remaining.sort_by_key(|(_, mtime, _)| *mtime);
    let mut total: u64 = remaining.iter().map(|(_, _, size)| *size).sum();
    for (path, _, size) in remaining {
        if total <= max_bytes {
            break;
        }
        if fs::remove_file(&path).is_ok() {
            removed_files += 1;
            removed_bytes += size;
            total = total.saturating_sub(size);
        }
    }

    Ok((removed_files, removed_bytes))
}

/// Delete `pending/*.json`, `pending/.tmp-*`, `quarantine/*.json`, and `.spool-state.json`
/// under a single spool root. Returns total removed file count.
pub fn purge_spool_root(root: &Path) -> usize {
    let mut removed = 0usize;
    for sub in ["pending", "quarantine"] {
        let dir = root.join(sub);
        let Ok(entries) = fs::read_dir(&dir) else {
            continue;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if !path.is_file() {
                continue;
            }
            let name = path
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or_default();
            if name.ends_with(".json") || name.starts_with(".tmp-") {
                if fs::remove_file(&path).is_ok() {
                    removed += 1;
                }
            }
        }
    }
    if let Ok(entries) = fs::read_dir(root) {
        for entry in entries.flatten() {
            let name = entry.file_name().to_string_lossy().into_owned();
            if name == SPOOL_STATE_FILENAME || name.starts_with(".spool-state.tmp-") {
                let path = entry.path();
                if entry
                    .file_type()
                    .is_ok_and(|ft| ft.is_file() || ft.is_symlink())
                {
                    let _ = fs::remove_file(&path);
                }
            }
        }
    }
    removed
}

/// Purge canonical `~/.vox/telemetry-upload-queue` plus any legacy/workspace roots (deduplicated).
pub fn purge_all_spools(extra_roots: &[PathBuf]) -> usize {
    let mut roots = BTreeSet::new();
    roots.insert(canonical_spool_root());
    for extra in extra_roots {
        roots.insert(extra.clone());
    }
    let mut total = 0usize;
    for root in roots {
        total += purge_spool_root(&root);
    }
    total
}

/// Atomic redact-before-spool `TelemetryRecorder` shared by `vox-cli`, `vox-gui`, and `vox-orchestrator-d`.
pub struct SpoolSink {
    root: PathBuf,
    surface: &'static str,
    subject_provider: Option<AccountSubjectProvider>,
    enqueue_count: AtomicU64,
}

impl SpoolSink {
    #[must_use]
    pub fn new(root: PathBuf, surface: &'static str) -> Self {
        Self {
            root,
            surface,
            subject_provider: None,
            enqueue_count: AtomicU64::new(0),
        }
    }

    #[must_use]
    pub fn with_subject_provider(mut self, provider: AccountSubjectProvider) -> Self {
        self.subject_provider = Some(provider);
        self
    }

    #[must_use]
    pub fn root(&self) -> &Path {
        &self.root
    }

    fn record_inner(&self, event: &TelemetryEvent) {
        if !vox_telemetry::config::is_remote_upload_active() {
            return;
        }
        let Some((category, flat_map)) = project_event(event) else {
            return;
        };
        let Some(record) = redact_event(&category, &flat_map) else {
            return;
        };
        let install_id = vox_telemetry::config::install_id();
        let account_sub = self.subject_provider.as_ref().and_then(|f| f());
        let ctx = TelemetryResourceContext::detect(&install_id, self.surface, account_sub);
        let otlp_json = to_otlp_log_with_resource(&record, &ctx, Some(Uuid::new_v4()));

        if let Err(err) = enqueue_atomic(&self.root, &otlp_json) {
            eprintln!("warn: SpoolSink enqueue failed: {err}");
            return;
        }
        if self
            .enqueue_count
            .fetch_add(1, Ordering::Relaxed)
            .is_multiple_of(PRUNE_EVERY_N_ENQUEUES)
        {
            let _ = prune(&self.root, DEFAULT_MAX_SPOOL_BYTES, DEFAULT_MAX_SPOOL_AGE);
        }
    }
}

impl TelemetryRecorder for SpoolSink {
    fn record(&self, event: &TelemetryEvent) {
        self.record_inner(event);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use vox_telemetry::CommandUsageEvent;

    #[test]
    fn enqueue_atomic_leaves_no_tmp_files_and_purge_clears_pending_quarantine_and_state() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path();
        let dest = enqueue_atomic(root, &serde_json::json!({ "ok": true })).unwrap();
        assert!(dest.is_file());
        assert!(root.join(SPOOL_STATE_FILENAME).is_file());

        // Verify no leftover .tmp- files
        let leftover_tmp = fs::read_dir(root.join("pending"))
            .unwrap()
            .flatten()
            .any(|e| e.file_name().to_string_lossy().starts_with(".tmp-"));
        assert!(!leftover_tmp);

        // Place a poisoned file in quarantine and stray .tmp- in pending
        quarantine_file(root, &dest).unwrap();
        fs::write(root.join("pending/.tmp-stale"), b"partial").unwrap();
        let _ = enqueue_atomic(root, &serde_json::json!({ "ok": 2 })).unwrap();

        let removed = purge_spool_root(root);
        assert!(
            removed >= 3,
            "must remove pending, tmp, quarantine, and state"
        );
        assert!(!root.join(SPOOL_STATE_FILENAME).exists());
        assert_eq!(fs::read_dir(root.join("pending")).unwrap().count(), 0);
        assert_eq!(fs::read_dir(root.join("quarantine")).unwrap().count(), 0);
    }

    #[test]
    #[allow(unsafe_code)]
    fn spool_sink_is_silent_when_hard_opted_out() {
        let tmp = tempfile::tempdir().unwrap();
        let prev = std::env::var_os("VOX_OFFLINE");
        unsafe {
            std::env::set_var("VOX_OFFLINE", "1");
        }
        let sink = SpoolSink::new(tmp.path().to_path_buf(), "cli");
        let ev = TelemetryEvent::CommandUsage(CommandUsageEvent {
            verb: "check".into(),
            exit_class: "success".into(),
            duration_bucket: "lt1s".into(),
        });
        sink.record(&ev);
        unsafe {
            match prev {
                Some(v) => std::env::set_var("VOX_OFFLINE", v),
                None => std::env::remove_var("VOX_OFFLINE"),
            }
        }
        assert!(!tmp.path().join("pending").exists());
    }
}
