//! Local JSON file queue for optional telemetry upload (`vox telemetry …`).
//!
//! Previously a re-export of `vox_spool::queue`; inlined here when `vox-spool` was
//! deleted (scheduled removal noted in 0.6). See ADR 023 and
//! `docs/src/architecture/telemetry-remote-sink-spec.md`.

use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

use anyhow::{Context, Result, anyhow};
use serde::Serialize;

const MAX_BATCH_BYTES: usize = 262_144;
const SAFE_BATCH_PAYLOAD_BUDGET: usize = MAX_BATCH_BYTES - 4096;

/// Default cap on total pending-spool size before `prune` starts deleting
/// files (oldest first). Fixed rather than configurable — bump if a real
/// deployment needs a different ceiling.
// ponytail: fixed cap, no env knob; add VOX_TELEMETRY_SPOOL_MAX_BYTES if ever needed.
pub const DEFAULT_MAX_SPOOL_BYTES: u64 = 10 * 1024 * 1024; // 10 MiB
/// Default cap on pending-file age; anything older is pruned regardless of size.
pub const DEFAULT_MAX_SPOOL_AGE: Duration = Duration::from_secs(7 * 24 * 60 * 60); // 7 days

fn default_spool_root() -> PathBuf {
    vox_telemetry_otlp::spool::canonical_spool_root()
}

/// Legacy workspace-local spool directory purged on opt-out (`CONSENT-03`).
#[must_use]
pub fn legacy_workspace_spool_root() -> PathBuf {
    vox_config::paths::repo_dot_vox_dir().join("telemetry-upload-queue")
}

/// Resolved spool directory.
#[must_use]
pub fn spool_root() -> PathBuf {
    default_spool_root()
}

fn pending_dir(root: &Path) -> PathBuf {
    root.join("pending")
}

/// Quarantine an unparseable telemetry file.
pub fn quarantine(root: &Path, path: &Path) -> Result<()> {
    let quarantine_dir = root.join("quarantine");
    fs::create_dir_all(&quarantine_dir).context("create quarantine dir")?;
    let dest = quarantine_dir.join(path.file_name().context("no filename")?);
    fs::rename(path, dest).with_context(|| format!("quarantine {}", path.display()))?;
    Ok(())
}

/// Ensure `pending/` exists under `root`.
pub fn ensure_spool(root: &Path) -> Result<PathBuf> {
    let p = pending_dir(root);
    fs::create_dir_all(&p).with_context(|| format!("create {}", p.display()))?;
    Ok(p)
}

/// Append one JSON value atomically via sibling `.tmp` + `sync_data` + `fs::rename`,
/// then enforce the spool's size/age caps.
pub fn enqueue(root: &Path, value: &impl Serialize) -> Result<PathBuf> {
    let val = serde_json::to_value(value).context("serialize telemetry payload")?;
    let path = vox_telemetry_otlp::spool::enqueue_atomic(root, &val)
        .with_context(|| format!("atomic enqueue under {}", root.display()))?;
    let _ = prune(root, DEFAULT_MAX_SPOOL_BYTES, DEFAULT_MAX_SPOOL_AGE);
    Ok(path)
}

/// Delete pending files older than `max_age`, then — if the remaining files
/// still total more than `max_bytes` — delete oldest-first until under the
/// cap. Best-effort: I/O errors on individual files are skipped, not fatal.
/// Returns `(files_removed, bytes_removed)`.
pub fn prune(root: &Path, max_bytes: u64, max_age: Duration) -> Result<(usize, u64)> {
    let pending = pending_dir(root);
    if !pending.is_dir() {
        return Ok((0, 0));
    }
    let now = SystemTime::now();
    let mut removed_files = 0usize;
    let mut removed_bytes = 0u64;

    // Collect (path, mtime, size), evicting age-expired files immediately.
    let mut remaining: Vec<(PathBuf, SystemTime, u64)> = Vec::new();
    for path in list_pending(root)? {
        let meta = match fs::metadata(&path) {
            Ok(m) => m,
            Err(_) => continue,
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

    // Oldest-first eviction until total size is back under the cap.
    remaining.sort_by_key(|(_, mtime, _)| *mtime);
    let mut total: u64 = remaining.iter().map(|(_, _, size)| size).sum();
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

/// Sorted pending file paths (lexicographic by name).
pub fn list_pending(root: &Path) -> Result<Vec<PathBuf>> {
    let pending = pending_dir(root);
    if !pending.is_dir() {
        return Ok(Vec::new());
    }
    let mut paths: Vec<PathBuf> = fs::read_dir(&pending)
        .with_context(|| format!("read_dir {}", pending.display()))?
        .filter_map(|e| e.ok())
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|x| x == "json"))
        .collect();
    paths.sort();
    Ok(paths)
}

/// Read JSON from a pending file.
pub fn read_payload(path: &Path) -> Result<serde_json::Value> {
    let mut f = fs::File::open(path).with_context(|| format!("open {}", path.display()))?;
    let mut s = String::new();
    f.read_to_string(&mut s)
        .with_context(|| format!("read {}", path.display()))?;
    serde_json::from_str(&s).with_context(|| format!("parse JSON {}", path.display()))
}

/// Delete a pending file after successful upload.
pub fn ack(path: &Path) -> Result<()> {
    fs::remove_file(path).with_context(|| format!("remove {}", path.display()))
}

/// Count pending files.
#[must_use]
pub fn pending_count(root: &Path) -> usize {
    list_pending(root).map(|v| v.len()).unwrap_or(0)
}

/// Export all pending payloads as JSON Lines to `w` (does not delete).
pub fn export_jsonl(root: &Path, w: &mut dyn std::io::Write) -> Result<usize> {
    let paths = list_pending(root)?;
    let mut n = 0usize;
    for p in paths {
        let v = read_payload(&p)?;
        let line = serde_json::to_string(&v).context("serialize json line")?;
        writeln!(w, "{line}").context("write json line")?;
        n += 1;
    }
    Ok(n)
}

fn build_otlp_batch(
    envelopes: &[serde_json::Value],
    account_subject_id: Option<&str>,
) -> serde_json::Value {
    let mut merged = vox_telemetry_otlp::otlp_json::merge_otlp_log_batch(envelopes);
    if let Some(sub) = account_subject_id.map(str::trim).filter(|s| !s.is_empty())
        && let Some(rls) = merged
            .get_mut("resourceLogs")
            .and_then(serde_json::Value::as_array_mut)
    {
        for rl in rls {
            if let Some(attrs) = rl
                .pointer_mut("/resource/attributes")
                .and_then(serde_json::Value::as_array_mut)
            {
                let already_set = attrs.iter().any(|a| {
                    a.get("key").and_then(serde_json::Value::as_str)
                        == Some("vox.account_subject_id")
                });
                if !already_set {
                    attrs.push(serde_json::json!({
                        "key": "vox.account_subject_id",
                        "value": { "stringValue": sub }
                    }));
                }
            }
        }
    }
    merged
}

/// Render up to `limit` pending spool files as a batched OTLP/HTTP JSON value (`TELEM-04`).
pub fn preview_pending_json(
    root: &Path,
    limit: usize,
    account_subject_id: Option<&str>,
) -> Result<(usize, serde_json::Value)> {
    let paths = list_pending(root)?;
    let mut envelopes = Vec::new();
    for p in paths.into_iter().take(limit.max(1)) {
        envelopes.push(read_payload(&p)?);
    }
    let count = envelopes.len();
    let merged = build_otlp_batch(&envelopes, account_subject_id);
    Ok((count, merged))
}

/// Delete all pending `.json`/`.tmp-*`, `quarantine/*.json`, and `.spool-state.json`
/// files under `root` (`CONSENT-03`).
pub fn purge_pending(root: &Path) -> Result<usize> {
    Ok(vox_telemetry_otlp::spool::purge_spool_root(root))
}

/// Purge canonical `~/.vox/telemetry-upload-queue`, legacy workspace `.vox/telemetry-upload-queue`,
/// and any extra roots (`CONSENT-03`).
pub fn purge_all_user_and_workspace_spools(extra: &[PathBuf]) -> usize {
    let mut roots = vec![legacy_workspace_spool_root()];
    roots.extend_from_slice(extra);
    vox_telemetry_otlp::spool::purge_all_spools(&roots)
}

/// Render up to `limit` pending spool files as a batched OTLP/HTTP JSON preview to `w`
/// without making network calls or deleting files (`TELEM-04`).
pub fn preview_pending(root: &Path, limit: usize, w: &mut dyn std::io::Write) -> Result<usize> {
    preview_pending_with_account(root, limit, None, w)
}

/// Render preview batch including optional per-account pseudonymous `account_subject_id`.
pub fn preview_pending_with_account(
    root: &Path,
    limit: usize,
    account_subject_id: Option<&str>,
    w: &mut dyn std::io::Write,
) -> Result<usize> {
    let (count, merged) = preview_pending_json(root, limit, account_subject_id)?;
    let pretty = serde_json::to_string_pretty(&merged).context("serialize OTLP preview")?;
    writeln!(w, "{pretty}").context("write OTLP preview")?;
    Ok(count)
}

/// POST pending JSON payloads in batches of up to 100 records per request to `url` with optional
/// `Authorization: Bearer …`. Enforces `vox_telemetry::config::is_remote_allowed()` (`TELEM-02`, `TELEM-03`).
pub async fn upload_pending(
    root: &Path,
    url: &str,
    bearer: Option<&str>,
    dry_run: bool,
) -> Result<(usize, usize)> {
    upload_pending_with_account(root, url, bearer, None, dry_run).await
}

/// POST pending JSON payloads in batches of up to 100 records per request to `url`, attaching
/// optional pseudonymous `account_subject_id` when the active account opted in (`TELEM-02`).
pub async fn upload_pending_with_account(
    root: &Path,
    url: &str,
    bearer: Option<&str>,
    account_subject_id: Option<&str>,
    dry_run: bool,
) -> Result<(usize, usize)> {
    if !dry_run && !vox_telemetry::config::is_remote_allowed() {
        return Err(anyhow!(
            "remote telemetry upload is disabled (consent not granted or VOX_TELEMETRY=off; run `vox telemetry consent grant`)"
        ));
    }
    upload_pending_with_account_inner(root, url, bearer, account_subject_id, dry_run).await
}

async fn upload_pending_with_account_inner(
    root: &Path,
    url: &str,
    bearer: Option<&str>,
    account_subject_id: Option<&str>,
    dry_run: bool,
) -> Result<(usize, usize)> {
    if url.trim().is_empty() {
        return Err(anyhow!("telemetry upload URL is empty"));
    }
    let mut builder = vox_http_client::client_builder().timeout(std::time::Duration::from_secs(15));
    let lower_url = url.trim().to_ascii_lowercase();
    if lower_url.starts_with("http://127.0.0.1")
        || lower_url.starts_with("https://127.0.0.1")
        || lower_url.starts_with("http://localhost")
        || lower_url.starts_with("https://localhost")
        || lower_url.starts_with("http://[::1]")
        || lower_url.starts_with("https://[::1]")
    {
        builder = builder.no_proxy();
    }
    let client = builder.build().context("build HTTP client")?;
    let paths = list_pending(root)?;
    let mut ok = 0usize;
    let mut fail = 0usize;
    let mut transport_err: Option<anyhow::Error> = None;

    let send_payload = |body_str: String| {
        let mut req = client.post(url).body(body_str).header(
            reqwest::header::CONTENT_TYPE,
            "application/json; charset=utf-8",
        );
        if let Some(t) = bearer.filter(|s| !s.trim().is_empty())
            && let Ok(auth) = vox_http_client::bearer_auth_header(t.trim())
        {
            req = req.header(reqwest::header::AUTHORIZATION, auth);
        }
        req
    };

    let mut i = 0;
    while i < paths.len() {
        let mut batch_paths = Vec::new();
        let mut batch_payloads = Vec::new();
        let mut batch_size = 0;

        // Build greedy batch under 100 items and SAFE_BATCH_PAYLOAD_BUDGET
        while i < paths.len() && batch_paths.len() < 100 {
            let p = &paths[i];
            match read_payload(p) {
                Ok(v) => {
                    let encoded = serde_json::to_string(&v).unwrap_or_default();
                    if batch_size + encoded.len() > SAFE_BATCH_PAYLOAD_BUDGET
                        && !batch_paths.is_empty()
                    {
                        break;
                    }
                    if encoded.len() > SAFE_BATCH_PAYLOAD_BUDGET {
                        quarantine(root, p).ok();
                        i += 1;
                        fail += 1;
                        continue;
                    }
                    batch_paths.push(p.clone());
                    batch_payloads.push(v);
                    batch_size += encoded.len();
                    i += 1;
                }
                Err(_) => {
                    quarantine(root, p).ok();
                    i += 1;
                    fail += 1;
                }
            }
        }

        if batch_paths.is_empty() {
            continue;
        }

        let merged = build_otlp_batch(&batch_payloads, account_subject_id);
        let raw = serde_json::to_string(&merged).context("serialize batched OTLP body")?;

        if dry_run {
            eprintln!(
                "[dry-run] would POST {} record(s) ({} bytes) to {url}",
                batch_paths.len(),
                raw.len()
            );
            ok += batch_paths.len();
            continue;
        }

        if let Some(t) = bearer.filter(|s| !s.trim().is_empty()) {
            vox_http_client::bearer_auth_header(t.trim())
                .context("invalid telemetry upload bearer token")?;
        }

        let status = if raw.len() > MAX_BATCH_BYTES && batch_paths.len() > 1 {
            reqwest::StatusCode::PAYLOAD_TOO_LARGE
        } else {
            match send_payload(raw).send().await {
                Ok(r) => r.status(),
                Err(e) => {
                    transport_err = Some(
                        anyhow::Error::new(e)
                            .context(format!("POST batch of {} files", batch_paths.len())),
                    );
                    fail += batch_paths.len();
                    break;
                }
            }
        };

        if status.is_success() {
            for p in &batch_paths {
                ack(p)?;
                ok += 1;
            }
        } else if status == reqwest::StatusCode::BAD_REQUEST
            || status == reqwest::StatusCode::PAYLOAD_TOO_LARGE
            || status == reqwest::StatusCode::UNPROCESSABLE_ENTITY
        {
            if batch_paths.len() == 1 {
                quarantine(root, &batch_paths[0]).ok();
                fail += 1;
            } else {
                tracing::warn!(
                    status = %status,
                    count = batch_paths.len(),
                    "batch rejected with validation status; isolating poison-pill records individually"
                );
                for (p, payload) in batch_paths.iter().zip(batch_payloads.iter()) {
                    let single_merged =
                        build_otlp_batch(std::slice::from_ref(payload), account_subject_id);
                    let single_raw = match serde_json::to_string(&single_merged) {
                        Ok(s) if s.len() <= MAX_BATCH_BYTES => s,
                        _ => {
                            quarantine(root, p).ok();
                            fail += 1;
                            continue;
                        }
                    };
                    match send_payload(single_raw).send().await {
                        Ok(r) if r.status().is_success() => {
                            ack(p)?;
                            ok += 1;
                        }
                        Ok(r)
                            if r.status() == reqwest::StatusCode::BAD_REQUEST
                                || r.status() == reqwest::StatusCode::PAYLOAD_TOO_LARGE
                                || r.status() == reqwest::StatusCode::UNPROCESSABLE_ENTITY =>
                        {
                            quarantine(root, p).ok();
                            fail += 1;
                        }
                        _ => {
                            fail += 1;
                        }
                    }
                }
            }
        } else {
            tracing::warn!(status = %status, "batch upload rejected");
            fail += batch_paths.len();
        }
    }
    if !dry_run {
        let mut state = vox_telemetry_otlp::spool::load_spool_state(root);
        state.pending_count_est = pending_count(root);
        state.last_drain_attempt_unix = SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0);
        if state.pending_count_est == 0 {
            state.oldest_enqueue_unix = 0;
        }
        state.consecutive_failures = if fail > 0 && ok == 0 {
            state.consecutive_failures.saturating_add(1)
        } else {
            0
        };
        let _ = vox_telemetry_otlp::spool::save_spool_state(root, &state);
    }
    if let Some(err) = transport_err {
        return Err(err);
    }
    Ok((ok, fail))
}

#[cfg(test)]
mod prune_tests {
    use super::*;
    use std::fs::FileTimes;

    fn write_pending_file(root: &Path, name: &str, size: usize, age: Duration) -> PathBuf {
        let pending = ensure_spool(root).unwrap();
        let path = pending.join(name);
        fs::write(&path, vec![b'x'; size]).unwrap();
        let mtime = SystemTime::now() - age;
        let times = FileTimes::new().set_modified(mtime);
        let f = fs::OpenOptions::new().write(true).open(&path).unwrap();
        f.set_times(times).unwrap();
        path
    }

    /// Regression: before the fix, nothing ever pruned the spool — it grew
    /// without bound (8,605 files / 34 MB observed in the wild).
    #[test]
    fn prune_evicts_oldest_files_over_size_cap() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path();
        // Three 100-byte files (total 300); cap at 150 bytes must evict
        // oldest-first until at or under the cap: removing just "a" leaves
        // 200 (still over), so "b" goes too, leaving only "c" at 100.
        // drift-allow(timeout-literal,duplicate-numeric-literal): test fixture duration, not an HTTP request timeout; a shared constant needs a vox-config edge
        write_pending_file(root, "a.json", 100, Duration::from_secs(300));
        write_pending_file(root, "b.json", 100, Duration::from_secs(200));
        write_pending_file(root, "c.json", 100, Duration::from_secs(100));

        // drift-allow(timeout-literal,duplicate-numeric-literal): test fixture duration, not an HTTP request timeout; a shared constant needs a vox-config edge
        let (removed_files, removed_bytes) = prune(root, 150, Duration::from_secs(3600)).unwrap();

        assert_eq!(
            removed_files, 2,
            "should evict oldest-first until under the cap"
        );
        assert_eq!(removed_bytes, 200);
        let remaining: Vec<_> = list_pending(root)
            .unwrap()
            .into_iter()
            .map(|p| p.file_name().unwrap().to_owned())
            .collect();
        assert!(!remaining.contains(&std::ffi::OsString::from("a.json")));
        assert!(!remaining.contains(&std::ffi::OsString::from("b.json")));
        assert!(remaining.contains(&std::ffi::OsString::from("c.json")));
    }

    #[test]
    fn prune_evicts_files_older_than_max_age_regardless_of_size() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path();
        write_pending_file(root, "old.json", 1, Duration::from_secs(10 * 86400));
        // drift-allow(timeout-literal,duplicate-numeric-literal): test fixture duration, not an HTTP request timeout; a shared constant needs a vox-config edge
        write_pending_file(root, "new.json", 1, Duration::from_secs(1));

        let (removed_files, _) = prune(root, u64::MAX, Duration::from_secs(7 * 86400)).unwrap();

        assert_eq!(removed_files, 1);
        assert_eq!(pending_count(root), 1);
    }

    #[test]
    fn prune_is_noop_under_both_caps() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path();
        // drift-allow(timeout-literal,duplicate-numeric-literal): test fixture duration, not an HTTP request timeout; a shared constant needs a vox-config edge
        write_pending_file(root, "a.json", 10, Duration::from_secs(1));

        let (removed_files, removed_bytes) =
            prune(root, DEFAULT_MAX_SPOOL_BYTES, DEFAULT_MAX_SPOOL_AGE).unwrap();

        assert_eq!(removed_files, 0);
        assert_eq!(removed_bytes, 0);
        assert_eq!(pending_count(root), 1);
    }

    /// `enqueue` must self-bound the spool: a pre-existing file older than
    /// `DEFAULT_MAX_SPOOL_AGE` gets evicted as a side effect of the next
    /// write, with no separate "vox telemetry prune" step required.
    #[test]
    fn enqueue_self_prunes_age_expired_files() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path();
        write_pending_file(
            root,
            "old.json",
            5,
            // drift-allow(timeout-literal,duplicate-numeric-literal): test fixture duration, not an HTTP request timeout; a shared constant needs a vox-config edge
            DEFAULT_MAX_SPOOL_AGE + Duration::from_secs(60),
        );

        enqueue(root, &serde_json::json!({"k": "v"})).unwrap();

        let remaining: Vec<_> = list_pending(root)
            .unwrap()
            .into_iter()
            .map(|p| p.file_name().unwrap().to_owned())
            .collect();
        assert!(
            !remaining.contains(&std::ffi::OsString::from("old.json")),
            "enqueue should have pruned the age-expired file"
        );
        assert_eq!(remaining.len(), 1, "only the freshly-enqueued file remains");
    }

    #[test]
    fn preview_pending_renders_batched_otlp_envelope_without_deleting_files() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path();
        enqueue(
            root,
            &serde_json::json!({
                "resourceLogs": [{
                    "resource": { "attributes": [{ "key": "vox.install_id", "value": { "stringValue": "inst-1" } }] },
                    "scopeLogs": [{ "scope": { "name": "vox-telemetry-otlp" }, "logRecords": [{ "body": { "stringValue": "vox.command" } }] }]
                }]
            }),
        )
        .unwrap();
        enqueue(
            root,
            &serde_json::json!({
                "resourceLogs": [{
                    "resource": { "attributes": [{ "key": "vox.install_id", "value": { "stringValue": "inst-1" } }] },
                    "scopeLogs": [{ "scope": { "name": "vox-telemetry-otlp" }, "logRecords": [{ "body": { "stringValue": "vox.model_call" } }] }]
                }]
            }),
        )
        .unwrap();

        let mut buf = Vec::new();
        let count = preview_pending(root, 10, &mut buf).expect("preview_pending");
        assert_eq!(count, 2);
        assert_eq!(
            pending_count(root),
            2,
            "preview must not delete pending files"
        );
        let parsed: serde_json::Value = serde_json::from_slice(&buf).expect("valid JSON");
        let records = parsed
            .pointer("/resourceLogs/0/scopeLogs/0/logRecords")
            .and_then(|v| v.as_array())
            .expect("logRecords");
        assert_eq!(records.len(), 2);
    }

    #[test]
    fn preview_json_attaches_account_subject_id_only_when_opted_in_and_purge_empties_spool() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path();
        enqueue(
            root,
            &serde_json::json!({
                "resourceLogs": [{
                    "resource": { "attributes": [] },
                    "scopeLogs": [{ "scope": { "name": "vox-telemetry-otlp" }, "logRecords": [{ "body": { "stringValue": "vox.check" } }] }]
                }]
            }),
        )
        .unwrap();

        let find_res_attr = |v: &serde_json::Value, key: &str| -> Option<String> {
            v.pointer("/resourceLogs/0/resource/attributes")
                .and_then(|a| a.as_array())
                .and_then(|arr| {
                    arr.iter().find_map(|item| {
                        (item.get("key").and_then(|k| k.as_str()) == Some(key))
                            .then(|| {
                                item.pointer("/value/stringValue")
                                    .and_then(|s| s.as_str())
                                    .map(ToString::to_string)
                            })
                            .flatten()
                    })
                })
        };

        let (c_none, v_none) = preview_pending_json(root, 10, None).unwrap();
        assert_eq!(c_none, 1);
        assert!(find_res_attr(&v_none, "vox.account_subject_id").is_none());

        let (c_sub, v_sub) =
            preview_pending_json(root, 10, Some("tsub_0123456789abcdef0123456789abcdef")).unwrap();
        assert_eq!(c_sub, 1);
        assert_eq!(
            find_res_attr(&v_sub, "vox.account_subject_id").as_deref(),
            Some("tsub_0123456789abcdef0123456789abcdef")
        );

        let purged = purge_pending(root).unwrap();
        assert_eq!(purged, 1);
        assert_eq!(pending_count(root), 0);
    }

    #[tokio::test]
    async fn unparseable_file_is_quarantined() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path();
        let pending = ensure_spool(root).unwrap();
        let bad_path = pending.join("bad.json");
        fs::write(&bad_path, "{invalid").unwrap();
        let good_path = pending.join("good.json");
        fs::write(&good_path, r#"{"a":1}"#).unwrap();

        let _ = upload_pending_with_account(root, "http://localhost", None, None, true).await;

        assert!(root.join("quarantine").join("bad.json").exists());
        assert!(pending.join("good.json").exists());
    }

    #[tokio::test]
    async fn oversized_batch_is_split() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path();
        // create files that make batch > 256KiB
        let content = "a".repeat(100 * 1024);
        for _ in 0..5 {
            enqueue(root, &serde_json::json!({"data": content})).unwrap();
        }

        let (ok, fail) = upload_pending_with_account(root, "http://localhost", None, None, true)
            .await
            .unwrap();
        assert_eq!(ok, 5);
        assert_eq!(fail, 0);
    }

    #[tokio::test]
    async fn batch_400_isolates_poison_pill_and_acks_valid_siblings() {
        use tokio::io::{AsyncReadExt, AsyncWriteExt};

        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path();

        let pending = ensure_spool(root).unwrap();
        let make_env = |name: &str| {
            serde_json::json!({
                "resourceLogs": [{
                    "resource": { "attributes": [{ "key": "vox.install_id", "value": { "stringValue": "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef" } }] },
                    "scopeLogs": [{ "scope": { "name": "vox.telemetry" }, "logRecords": [{ "body": { "stringValue": name } }] }]
                }]
            })
        };
        fs::write(
            pending.join("01-good.json"),
            serde_json::to_vec(&make_env("vox.command")).unwrap(),
        )
        .unwrap();
        fs::write(
            pending.join("02-poison.json"),
            serde_json::to_vec(&make_env("vox.poison_pill")).unwrap(),
        )
        .unwrap();
        fs::write(
            pending.join("03-good.json"),
            serde_json::to_vec(&make_env("vox.model_call")).unwrap(),
        )
        .unwrap();

        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        let server = tokio::spawn(async move {
            for _ in 0..4 {
                let (mut stream, _) = listener.accept().await.unwrap();
                let mut buf = Vec::with_capacity(4096);
                let mut chunk = [0u8; 4096];
                let headers_end = loop {
                    if let Some(pos) = buf.windows(4).position(|w| w == b"\r\n\r\n") {
                        break pos + 4;
                    }
                    let n = stream.read(&mut chunk).await.unwrap();
                    assert!(n > 0, "unexpected EOF while reading HTTP headers");
                    buf.extend_from_slice(&chunk[..n]);
                };
                let headers_str = String::from_utf8_lossy(&buf[..headers_end]);
                let content_len = headers_str
                    .lines()
                    .find_map(|line| {
                        let (k, v) = line.split_once(':')?;
                        if k.trim().eq_ignore_ascii_case("content-length") {
                            v.trim().parse::<usize>().ok()
                        } else {
                            None
                        }
                    })
                    .unwrap_or(0);
                while buf.len() < headers_end + content_len {
                    let n = stream.read(&mut chunk).await.unwrap();
                    assert!(n > 0, "unexpected EOF while reading HTTP body");
                    buf.extend_from_slice(&chunk[..n]);
                }
                let body_str =
                    String::from_utf8_lossy(&buf[headers_end..headers_end + content_len]);
                let resp = if body_str.contains("vox.poison_pill") {
                    b"HTTP/1.1 400 Bad Request\r\nContent-Length: 19\r\nConnection: close\r\n\r\n{\"error\":\"invalid\"}"
                        .as_slice()
                } else {
                    b"HTTP/1.1 202 Accepted\r\nContent-Length: 2\r\nConnection: close\r\n\r\n{}"
                        .as_slice()
                };
                stream.write_all(resp).await.unwrap();
                let _ = stream.shutdown().await;
            }
        });

        let endpoint = format!("http://{addr}/v1/logs");
        let (ok, fail) = tokio::time::timeout(
            vox_config::timeouts::D_15S,
            upload_pending_with_account_inner(root, &endpoint, Some("tok"), None, false),
        )
        .await
        .expect("upload_pending_with_account timed out")
        .unwrap();
        tokio::time::timeout(vox_config::timeouts::D_15S, server)
            .await
            .expect("mock server task timed out")
            .unwrap();

        assert_eq!(ok, 2);
        assert_eq!(fail, 1);
        assert_eq!(pending_count(root), 0);
        assert!(root.join("quarantine").join("02-poison.json").exists());
        assert!(!root.join("quarantine").join("01-good.json").exists());
        assert!(!root.join("quarantine").join("03-good.json").exists());
    }
}
