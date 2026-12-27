//! Bounded single-slot coalesced KB auto-refresher for `vox-orchestrator-d`.

use std::collections::BTreeMap;
use std::future::Future;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::time::Duration;
use vox_config::WorktreeKbIsolationMode;
use vox_db::VoxDb;

use crate::kb_tools::library::{
    ensure_global_library_indexed, ensure_kb_indexed_for_repo, head_commit,
};

/// Cooperative shutdown cancellation token backed by `tokio::sync::watch`.
#[derive(Clone, Debug)]
pub struct KbRefreshCancelToken(Arc<tokio::sync::watch::Sender<bool>>);

impl Default for KbRefreshCancelToken {
    fn default() -> Self {
        Self::new()
    }
}

impl KbRefreshCancelToken {
    #[must_use]
    pub fn new() -> Self {
        Self(Arc::new(tokio::sync::watch::channel(false).0))
    }
    pub fn cancel(&self) {
        let _ = self.0.send_replace(true);
    }
    #[must_use]
    pub fn is_cancelled(&self) -> bool {
        *self.0.borrow()
    }
    pub async fn cancelled(&self) {
        let mut rx = self.0.subscribe();
        while !*rx.borrow_and_update() && rx.changed().await.is_ok() {}
    }
}

/// Timing and scope settings for [`spawn_daemon_kb_auto_refresher`].
#[derive(Debug, Clone)]
pub struct KbAutoRefreshConfig {
    pub debounce: Duration,
    pub poll_interval: Duration,
    pub initial_backoff: Duration,
    pub max_backoff: Duration,
    pub include_global_library: bool,
}

impl Default for KbAutoRefreshConfig {
    fn default() -> Self {
        Self {
            debounce: Duration::from_secs(2),
            poll_interval: Duration::from_secs(15),
            initial_backoff: Duration::from_secs(2),
            max_backoff: Duration::from_secs(300),
            include_global_library: true,
        }
    }
}

/// Overflow-safe exponential backoff capped strictly at `cap`.
#[must_use]
pub fn compute_exponential_backoff(failure_streak: u32, base: Duration, cap: Duration) -> Duration {
    if failure_streak == 0 || base.is_zero() || cap.is_zero() {
        return Duration::ZERO;
    }
    let mut delay = base.min(cap);
    for _ in 1..failure_streak {
        if delay >= cap {
            return cap;
        }
        delay = delay.saturating_mul(2).min(cap);
    }
    delay
}

/// Decides whether auto-refresh spawns and whether `~/.vox/library` is included.
#[must_use]
pub fn should_spawn_kb_auto_refresh(
    enabled: bool,
    isolation: WorktreeKbIsolationMode,
) -> Option<bool> {
    match (enabled, isolation) {
        (true, WorktreeKbIsolationMode::PrimaryCheckout) => Some(true),
        (true, WorktreeKbIsolationMode::IsolatedWorktree) => Some(false),
        _ => None,
    }
}

#[derive(Debug, Default)]
struct SharedState {
    pending: AtomicBool,
    notify: tokio::sync::Notify,
    runs: AtomicUsize,
    last_staleness: AtomicUsize,
}

/// Handle for a running single-slot (`cap = 1`) coalesced KB auto-refresher.
#[derive(Clone, Debug)]
pub struct KbAutoRefreshHandle {
    shared: Arc<SharedState>,
    cancel: KbRefreshCancelToken,
    stopped_rx: tokio::sync::watch::Receiver<bool>,
}

impl KbAutoRefreshHandle {
    pub fn trigger_refresh(&self) {
        self.shared.pending.store(true, Ordering::Release);
        self.shared.notify.notify_one();
    }
    pub fn cancel(&self) {
        self.cancel.cancel();
    }
    /// Cancel the refresher and wait up to `timeout` for the background task to stop cleanly.
    /// Returns `true` if the task stopped before `timeout` elapsed.
    pub async fn shutdown(&self, timeout: Duration) -> bool {
        self.cancel.cancel();
        let mut rx = self.stopped_rx.clone();
        let wait_fut = async { while !*rx.borrow_and_update() && rx.changed().await.is_ok() {} };
        tokio::time::timeout(timeout, wait_fut).await.is_ok()
    }
    #[must_use]
    pub fn refresh_runs(&self) -> usize {
        self.shared.runs.load(Ordering::Acquire)
    }
    #[must_use]
    pub fn last_staleness_count(&self) -> usize {
        self.shared.last_staleness.load(Ordering::Acquire)
    }
    #[cfg(test)]
    async fn wait_stopped(&self) {
        let mut rx = self.stopped_rx.clone();
        while !*rx.borrow_and_update() && rx.changed().await.is_ok() {}
    }
}

async fn sleep_or_cancel(cancel: &KbRefreshCancelToken, dur: Duration) -> bool {
    if dur.is_zero() {
        return cancel.is_cancelled();
    }
    tokio::select! { biased; () = cancel.cancelled() => true, () = tokio::time::sleep(dur) => false }
}

type StalenessCache = Arc<tokio::sync::Mutex<Option<(Option<String>, usize)>>>;

async fn run_repo_refresh(
    db: Arc<VoxDb>,
    root: PathBuf,
    global: bool,
    staleness_cache: StalenessCache,
) -> Result<usize, String> {
    let reindexed = ensure_kb_indexed_for_repo(&db, &root).await?;
    if global {
        let lib = vox_config::paths::user_home_dir()
            .join(".vox")
            .join("library");
        let _ = ensure_global_library_indexed(&db, &lib).await;
    }
    let current_head = head_commit(&root).await;
    {
        let guard = staleness_cache.lock().await;
        if !reindexed
            && let Some((prev_head, prev_count)) = guard.as_ref()
            && current_head.is_some()
            && prev_head == &current_head
        {
            return Ok(*prev_count);
        }
    }
    let today = chrono::Utc::now().format("%Y-%m-%d").to_string();
    let scan_root = root.clone();
    let count = tokio::task::spawn_blocking(move || {
        vox_search::kb_staleness::collect_repo_staleness_queue(
            &scan_root,
            &today,
            &BTreeMap::new(),
            64,
            250_000,
        )
        .len()
    })
    .await
    .map_err(|e| format!("staleness scan join error: {e}"))?;
    *staleness_cache.lock().await = Some((current_head, count));
    Ok(count)
}

fn spawn_with_hooks<H, HFut, R, RFut>(
    cancel: KbRefreshCancelToken,
    cfg: KbAutoRefreshConfig,
    read_head: H,
    run_step: R,
) -> KbAutoRefreshHandle
where
    H: Fn() -> HFut + Send + Sync + 'static,
    HFut: Future<Output = Option<String>> + Send + 'static,
    R: Fn() -> RFut + Send + Sync + 'static,
    RFut: Future<Output = Result<usize, String>> + Send + 'static,
{
    let shared = Arc::new(SharedState::default());
    shared.pending.store(true, Ordering::Release);
    let (stopped_tx, stopped_rx) = tokio::sync::watch::channel(false);
    let handle = KbAutoRefreshHandle {
        shared: Arc::clone(&shared),
        cancel: cancel.clone(),
        stopped_rx,
    };
    tokio::spawn(async move {
        let mut last_head = tokio::select! {
            biased;
            () = cancel.cancelled() => {
                let _ = stopped_tx.send(true);
                return;
            }
            h = read_head() => h,
        };
        let mut streak = 0u32;
        let mut skip_debounce = false;
        while !cancel.is_cancelled() {
            if !shared.pending.load(Ordering::Acquire) {
                let notified = shared.notify.notified();
                tokio::pin!(notified);
                notified.as_mut().enable();
                if shared.pending.load(Ordering::Acquire) {
                    continue;
                }
                tokio::select! {
                    biased;
                    () = cancel.cancelled() => break,
                    () = &mut notified => {}
                    () = tokio::time::sleep(cfg.poll_interval) => {
                        let cur = tokio::select! {
                            biased;
                            () = cancel.cancelled() => break,
                            h = read_head() => h,
                        };
                        if cur != last_head { last_head = cur; shared.pending.store(true, Ordering::Release); }
                    }
                }
                continue;
            }
            if !skip_debounce && sleep_or_cancel(&cancel, cfg.debounce).await {
                break;
            }
            skip_debounce = false;
            if !shared.pending.swap(false, Ordering::AcqRel) {
                continue;
            }
            match tokio::select! { biased; () = cancel.cancelled() => break, r = run_step() => r } {
                Ok(n) => {
                    streak = 0;
                    shared.runs.fetch_add(1, Ordering::AcqRel);
                    shared.last_staleness.store(n, Ordering::Release);
                    if n > 0 {
                        tracing::info!(
                            target: "vox.kb.auto_refresh",
                            staleness_queue_len = n,
                            "KB auto-refresh completed with overdue documents in staleness queue"
                        );
                    }
                }
                Err(err) => {
                    streak = streak.saturating_add(1);
                    let delay =
                        compute_exponential_backoff(streak, cfg.initial_backoff, cfg.max_backoff);
                    tracing::warn!(target: "vox.kb.auto_refresh", error = %err, failure_streak = streak, backoff_ms = delay.as_millis() as u64, "KB auto-refresh failed; backing off");
                    shared.pending.store(true, Ordering::Release);
                    skip_debounce = true;
                    if sleep_or_cancel(&cancel, delay).await {
                        break;
                    }
                }
            }
        }
        let _ = stopped_tx.send(true);
    });
    handle
}

/// Spawn the daemon's bounded single-slot KB auto-refresher for `repo_root`.
pub fn spawn_daemon_kb_auto_refresher(
    db: Arc<VoxDb>,
    repo_root: PathBuf,
    cancel: KbRefreshCancelToken,
    cfg: KbAutoRefreshConfig,
) -> Option<KbAutoRefreshHandle> {
    let iso = vox_config::detect_worktree_kb_isolation(&repo_root);
    let global = cfg.include_global_library
        && should_spawn_kb_auto_refresh(vox_config::auto_kb_reindex_enabled(), iso)?;
    let head_root = repo_root.clone();
    let staleness_cache: StalenessCache = Arc::new(tokio::sync::Mutex::new(None));
    Some(spawn_with_hooks(
        cancel,
        cfg,
        move || {
            let r = head_root.clone();
            async move { head_commit(&r).await }
        },
        move || {
            run_repo_refresh(
                Arc::clone(&db),
                repo_root.clone(),
                global,
                Arc::clone(&staleness_cache),
            )
        },
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;

    async fn git(repo: &Path, args: &[&str]) {
        let mut full = vec![
            "-c",
            "user.name=vox-test",
            "-c",
            "user.email=vox-test@example.invalid",
            "-c",
            "commit.gpgsign=false",
            "-c",
            "core.hooksPath=/dev/null",
        ];
        full.extend_from_slice(args);
        crate::git_exec::GitExec::new(repo)
            .run(&full)
            .await
            .unwrap_or_else(|e| panic!("git {args:?}: {e}"));
    }

    #[test]
    fn exponential_backoff_caps_strictly_at_five_minutes_without_overflow() {
        let base = Duration::from_secs(2);
        let cap = Duration::from_secs(300);
        assert_eq!(compute_exponential_backoff(0, base, cap), Duration::ZERO);
        assert_eq!(
            compute_exponential_backoff(1, base, cap),
            Duration::from_secs(2)
        );
        assert_eq!(
            compute_exponential_backoff(2, base, cap),
            Duration::from_secs(4)
        );
        assert!(
            compute_exponential_backoff(3, base, cap) > compute_exponential_backoff(2, base, cap)
        );
        assert_eq!(compute_exponential_backoff(10, base, cap), cap);
        assert_eq!(compute_exponential_backoff(32, base, cap), cap);
        assert_eq!(compute_exponential_backoff(1000, base, cap), cap);
    }

    #[test]
    fn unstamped_secondary_worktree_and_disabled_flag_skip_auto_refresh() {
        assert_eq!(
            should_spawn_kb_auto_refresh(false, WorktreeKbIsolationMode::PrimaryCheckout),
            None
        );
        assert_eq!(
            should_spawn_kb_auto_refresh(true, WorktreeKbIsolationMode::UnstampedSecondaryWorktree),
            None
        );
        assert_eq!(
            should_spawn_kb_auto_refresh(true, WorktreeKbIsolationMode::IsolatedWorktree),
            Some(false)
        );
        assert_eq!(
            should_spawn_kb_auto_refresh(true, WorktreeKbIsolationMode::PrimaryCheckout),
            Some(true)
        );

        let stamped = tempfile::tempdir().expect("stamped tempdir");
        std::fs::write(
            stamped.path().join(".git"),
            "gitdir: /tmp/main/.git/worktrees/wt\n",
        )
        .expect("write .git");
        let marker = stamped.path().join(vox_config::WORKTREE_SETUP_MARKER_REL);
        std::fs::create_dir_all(marker.parent().unwrap()).expect("mkdir .vox");
        std::fs::write(&marker, "worktree-setup ok\n").expect("write marker");
        let scoped = crate::kb_tools::library::scoped_lexical_dir_for_repo(
            stamped.path(),
            "repo123",
            "docs_src",
        )
        .expect("isolated scoped lexical dir");
        assert!(
            scoped.starts_with(stamped.path().join(".vox").join("cache").join("kb")),
            "expected isolated dir under <repo_root>/.vox/cache/kb, got {}",
            scoped.display()
        );
    }

    #[tokio::test]
    async fn single_slot_coalesced_refresher_debounces_burst_detects_head_change_and_stops_on_cancel()
     {
        let tmp = tempfile::tempdir().expect("tempdir");
        let repo = tmp.path().join("repo");
        let docs = repo.join("docs/src");
        tokio::fs::create_dir_all(&docs).await.expect("mkdir docs");
        let marker = repo.join(vox_config::WORKTREE_SETUP_MARKER_REL);
        tokio::fs::create_dir_all(marker.parent().unwrap())
            .await
            .expect("mkdir .vox");
        tokio::fs::write(&marker, "worktree-setup ok\n")
            .await
            .expect("write marker");
        git(&repo, &["init", "-q"]).await;
        tokio::fs::write(
            docs.join("stale.md"),
            "---\ntitle: \"Stale\"\nstatus: \"current\"\nreview_by: \"2020-01-01\"\n---\n# Stale\n## S\nbody\n",
        )
        .await
        .expect("write doc");
        git(&repo, &["add", "docs/src/stale.md"]).await;
        git(&repo, &["commit", "-q", "-m", "initial"]).await;

        let db = Arc::new(
            VoxDb::connect(vox_db::DbConfig::Memory)
                .await
                .expect("in-memory VoxDb"),
        );
        let cancel = KbRefreshCancelToken::new();
        let cfg = KbAutoRefreshConfig {
            debounce: Duration::from_millis(60),
            poll_interval: Duration::from_millis(50),
            initial_backoff: Duration::from_millis(20),
            max_backoff: Duration::from_millis(80),
            include_global_library: false,
        };
        let handle = spawn_daemon_kb_auto_refresher(db, repo.clone(), cancel.clone(), cfg)
            .expect("stamped repo should spawn isolated refresher");

        for _ in 0..5 {
            handle.trigger_refresh();
        }
        let deadline = tokio::time::Instant::now() + Duration::from_secs(5);
        while handle.refresh_runs() < 1 && tokio::time::Instant::now() < deadline {
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
        tokio::time::sleep(Duration::from_millis(120)).await;
        assert_eq!(handle.refresh_runs(), 1, "burst must coalesce to 1 run");
        assert_eq!(
            handle.last_staleness_count(),
            1,
            "overdue doc must populate staleness count"
        );

        tokio::fs::write(
            docs.join("stale2.md"),
            "---\ntitle: \"Stale2\"\nstatus: \"current\"\nreview_by: \"2020-02-01\"\n---\n# Stale2\n## S\nbody\n",
        )
        .await
        .expect("write second doc");
        git(&repo, &["add", "docs/src/stale2.md"]).await;
        git(&repo, &["commit", "-q", "-m", "second"]).await;

        let deadline2 = tokio::time::Instant::now() + Duration::from_secs(5);
        while handle.refresh_runs() < 2 && tokio::time::Instant::now() < deadline2 {
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
        tokio::time::sleep(Duration::from_millis(120)).await;
        assert_eq!(
            handle.refresh_runs(),
            2,
            "HEAD advance must trigger exactly 1 refresh"
        );
        assert_eq!(handle.last_staleness_count(), 2);

        cancel.cancel();
        tokio::time::timeout(Duration::from_millis(100), handle.wait_stopped())
            .await
            .expect("background task must stop cleanly within 100ms");

        let retry_cancel = KbRefreshCancelToken::new();
        let attempts = Arc::new(AtomicUsize::new(0));
        let attempts_hook = Arc::clone(&attempts);
        let retry_handle = spawn_with_hooks(
            retry_cancel.clone(),
            KbAutoRefreshConfig {
                debounce: Duration::from_millis(15),
                poll_interval: Duration::from_secs(10),
                initial_backoff: Duration::from_millis(25),
                max_backoff: Duration::from_millis(50),
                include_global_library: false,
            },
            || Box::pin(async { Some("fixed-head".to_string()) }),
            move || {
                let n = attempts_hook.fetch_add(1, Ordering::AcqRel);
                Box::pin(async move {
                    if n == 0 {
                        Err("transient index lock".to_string())
                    } else {
                        Ok(3usize)
                    }
                })
            },
        );
        let retry_deadline = tokio::time::Instant::now() + Duration::from_secs(2);
        while retry_handle.refresh_runs() < 1 && tokio::time::Instant::now() < retry_deadline {
            tokio::time::sleep(Duration::from_millis(15)).await;
        }
        assert!(attempts.load(Ordering::Acquire) >= 2);
        assert_eq!(retry_handle.refresh_runs(), 1);
        assert_eq!(retry_handle.last_staleness_count(), 3);
        retry_handle.cancel();
        tokio::time::timeout(Duration::from_millis(100), retry_handle.wait_stopped())
            .await
            .expect("retry task must stop cleanly within 100ms");
    }

    #[tokio::test]
    async fn backoff_retries_without_extra_debounce_and_cancel_interrupts_read_head_and_shutdown_drains()
     {
        // 1. Backoff retry must NOT add an extra cfg.debounce sleep after backoff delay
        let cancel1 = KbRefreshCancelToken::new();
        let attempts = Arc::new(AtomicUsize::new(0));
        let attempts_c = Arc::clone(&attempts);
        let first_err_at = Arc::new(tokio::sync::Mutex::new(None::<tokio::time::Instant>));
        let second_try_at = Arc::new(tokio::sync::Mutex::new(None::<tokio::time::Instant>));
        let first_err_c = Arc::clone(&first_err_at);
        let second_try_c = Arc::clone(&second_try_at);

        let handle1 = spawn_with_hooks(
            cancel1,
            KbAutoRefreshConfig {
                debounce: Duration::from_millis(400),
                poll_interval: Duration::from_secs(60),
                initial_backoff: Duration::from_millis(30),
                max_backoff: Duration::from_millis(30),
                include_global_library: false,
            },
            || Box::pin(async { Some("head".to_string()) }),
            move || {
                let n = attempts_c.fetch_add(1, Ordering::AcqRel);
                let first_err = Arc::clone(&first_err_c);
                let second_try = Arc::clone(&second_try_c);
                Box::pin(async move {
                    if n == 0 {
                        *first_err.lock().await = Some(tokio::time::Instant::now());
                        Err("boom".to_string())
                    } else {
                        *second_try.lock().await = Some(tokio::time::Instant::now());
                        Ok(0usize)
                    }
                })
            },
        );
        let deadline = tokio::time::Instant::now() + Duration::from_secs(3);
        while handle1.refresh_runs() < 1 && tokio::time::Instant::now() < deadline {
            tokio::time::sleep(Duration::from_millis(15)).await;
        }
        assert_eq!(handle1.refresh_runs(), 1);
        let t1 = first_err_at.lock().await.expect("first err timestamp");
        let t2 = second_try_at.lock().await.expect("second try timestamp");
        assert!(
            t2.saturating_duration_since(t1) < Duration::from_millis(300),
            "retry elapsed {:?} must not include extra 400ms debounce",
            t2.saturating_duration_since(t1)
        );
        assert!(
            handle1.shutdown(Duration::from_millis(200)).await,
            "shutdown() must drain cleanly"
        );

        // 2. Cancellation interrupts a hung read_head() immediately
        let cancel2 = KbRefreshCancelToken::new();
        let handle2 = spawn_with_hooks(
            cancel2,
            KbAutoRefreshConfig::default(),
            || Box::pin(std::future::pending::<Option<String>>()),
            || Box::pin(async { Ok(0usize) }),
        );
        assert!(
            handle2.shutdown(Duration::from_millis(150)).await,
            "shutdown() must cancel hung read_head() without waiting"
        );
    }
}
