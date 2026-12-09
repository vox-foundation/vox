//! [`SpoolSink`] — serializes `TelemetryEvent` to the local upload queue.
//!
//! Only S0–S1 events should reach this sink by default. The spool is drained
//! by `vox telemetry upload` when the user has configured upload credentials
//! (ADR 023).

use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};

use anyhow::Context;
use uuid::Uuid;
use vox_telemetry::{TelemetryEvent, TelemetryRecorder};
use vox_telemetry_otlp::{otlp_json::to_otlp_log, project::project_event, redact::redact_event};

const PRUNE_EVERY_N_ENQUEUES: u64 = 64;

/// `TelemetryRecorder` sink that writes redacted OTLP JSON files to the local spool.
///
/// `record` performs a synchronous, non-dropping file write so short-lived CLI commands
/// never drop final telemetry envelopes on process exit, while amortizing full-directory
/// `prune` scans to once every 64 enqueues. Errors are logged at DEBUG (spool failure is
/// non-critical).
pub struct SpoolSink {
    root: PathBuf,
    enqueue_count: AtomicU64,
}

impl SpoolSink {
    pub fn new(root: PathBuf) -> Self {
        Self {
            root,
            enqueue_count: AtomicU64::new(0),
        }
    }

    fn enqueue_with_amortized_prune(&self, value: &serde_json::Value) -> anyhow::Result<PathBuf> {
        let pending = crate::telemetry_spool::ensure_spool(&self.root)?;
        let id = Uuid::new_v4();
        let path = pending.join(format!("{id}.json"));
        let body = serde_json::to_vec_pretty(value).context("serialize telemetry payload")?;
        fs::write(&path, body).with_context(|| format!("write {}", path.display()))?;
        if self
            .enqueue_count
            .fetch_add(1, Ordering::Relaxed)
            .is_multiple_of(PRUNE_EVERY_N_ENQUEUES)
        {
            let _ = crate::telemetry_spool::prune(
                &self.root,
                crate::telemetry_spool::DEFAULT_MAX_SPOOL_BYTES,
                crate::telemetry_spool::DEFAULT_MAX_SPOOL_AGE,
            );
        }
        Ok(path)
    }
}

impl TelemetryRecorder for SpoolSink {
    fn record(&self, event: &TelemetryEvent) {
        // Two-layer privacy pipeline (redact-before-spool — spec §3):
        //   1. project_event: variant→(category, flat_map), drops free-form strings.
        //   2. redact_event: taxonomy-allowlist guard, drops fields not in contract.
        // If either layer returns None, the event is silently dropped (not spooled).
        // The spool ONLY ever holds clean OTLP-shaped JSON — no raw events.
        let Some((category, flat_map)) = project_event(event) else {
            return;
        };
        let Some(record) = redact_event(&category, &flat_map) else {
            return;
        };
        let install_id = vox_telemetry::config::install_id();
        let otlp_json = to_otlp_log(&record, &install_id);

        // Write synchronously (~40 µs local 1 KiB JSON write) so short-lived CLI subcommands
        // (`vox model discover`, `vox model bench`, `vox model explain`) never drop final
        // telemetry envelopes when the Tokio runtime shuts down on process exit, while
        // amortizing full-directory `prune` scans to once every 64 enqueues.
        if let Err(err) = self.enqueue_with_amortized_prune(&otlp_json) {
            tracing::debug!(?err, "SpoolSink: enqueue failed");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs::FileTimes;
    use std::time::{Duration, SystemTime};
    use vox_telemetry::{LintFindingEvent, TelemetryEvent};

    #[test]
    fn spool_sink_is_recorder() {
        fn _assert_recorder<T: vox_telemetry::TelemetryRecorder>() {}
        _assert_recorder::<SpoolSink>();
    }

    fn sample_event() -> TelemetryEvent {
        TelemetryEvent::LintFinding(LintFindingEvent {
            rule_id: "rule/x".into(),
            diagnostic_id: None,
            severity: "info".into(),
            relative_path: "x.vox".into(),
            line: 1,
            autofix_available: false,
            confidence: None,
            repository_id: None,
        })
    }

    /// Regression: prior to the A5 guard, `SpoolSink::record` panicked when
    /// invoked outside a Tokio runtime ("there is no reactor running").
    /// Verify the synchronous non-dropping enqueue path works outside Tokio.
    #[test]
    fn record_does_not_panic_without_tokio_runtime() {
        let tmp = tempfile::tempdir().expect("tempdir");
        let sink = SpoolSink::new(tmp.path().to_path_buf());
        sink.record(&sample_event());
        let pending = tmp.path().join("pending");
        assert!(
            pending.exists(),
            "synchronous enqueue should have created the pending/ subdirectory at {}",
            pending.display()
        );
    }

    /// Verify `SpoolSink::record` performs a synchronous, non-dropping `enqueue`
    /// inside a Tokio runtime (immediately visible on disk without yielding) and
    /// amortizes full-directory `prune` scans to once every 64 enqueues.
    #[tokio::test(flavor = "current_thread")]
    async fn record_enqueues_synchronously_with_amortized_pruning() {
        let tmp = tempfile::tempdir().expect("tempdir");
        let sink = SpoolSink::new(tmp.path().to_path_buf());

        // First enqueue (index 0: `0 % 64 == 0`) writes synchronously and runs initial prune.
        sink.record(&sample_event());
        let pending = tmp.path().join("pending");
        assert!(
            pending.exists(),
            "synchronous enqueue should immediately create pending/ at {}",
            pending.display()
        );

        // Plant an age-expired file after index 0; enqueues 1..=63 must NOT scan/evict it.
        let expired = pending.join("expired.json");
        fs::write(&expired, b"{}").expect("write expired");
        // drift-allow(timeout-literal,duplicate-numeric-literal): test fixture duration
        let old_mtime = SystemTime::now()
            - (crate::telemetry_spool::DEFAULT_MAX_SPOOL_AGE + Duration::from_secs(60));
        let f = fs::OpenOptions::new()
            .write(true)
            .open(&expired)
            .expect("open expired");
        f.set_times(FileTimes::new().set_modified(old_mtime))
            .expect("set_times");
        drop(f);

        for _ in 1..PRUNE_EVERY_N_ENQUEUES {
            sink.record(&sample_event());
        }
        assert!(
            expired.exists(),
            "enqueues 1..64 must skip full-directory prune scan"
        );

        // Enqueue index 64 (`64 % 64 == 0`) triggers the amortized prune scan.
        sink.record(&sample_event());
        assert!(
            !expired.exists(),
            "65th enqueue (index 64) must run amortized prune and evict expired file"
        );
    }
}
