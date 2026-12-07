//! Single-flight token refresh coordination across async tasks (in-process) and CLI/GUI processes (lockfile).

use std::collections::HashMap;
use std::fs::OpenOptions;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, Instant, SystemTime};

use crate::error::AccountError;

const LOCK_TIMEOUT: Duration = Duration::from_secs(5);
const STALE_LOCK_AGE: Duration = Duration::from_secs(30);
const POLL_STEP: Duration = Duration::from_millis(15);

static IN_PROCESS_LOCKS: OnceLock<Mutex<HashMap<PathBuf, Arc<tokio::sync::Mutex<()>>>>> =
    OnceLock::new();

pub(crate) fn in_process_refresh_mutex(lock_path: &Path) -> Arc<tokio::sync::Mutex<()>> {
    let map = IN_PROCESS_LOCKS.get_or_init(|| Mutex::new(HashMap::new()));
    let mut guard = map.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    guard
        .entry(lock_path.to_path_buf())
        .or_insert_with(|| Arc::new(tokio::sync::Mutex::new(())))
        .clone()
}

pub(crate) struct CrossProcessRefreshLock {
    path: PathBuf,
    token: String,
}

impl CrossProcessRefreshLock {
    pub(crate) async fn acquire(path: PathBuf, account_id: &str) -> Result<Self, AccountError> {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let token = format!("pid={};nonce={}", std::process::id(), uuid::Uuid::new_v4());
        let deadline = Instant::now() + LOCK_TIMEOUT;
        loop {
            match OpenOptions::new().write(true).create_new(true).open(&path) {
                Ok(mut f) => {
                    if let Err(e) = f.write_all(token.as_bytes()).and_then(|()| f.flush()) {
                        let _ = std::fs::remove_file(&path);
                        return Err(AccountError::Io(e));
                    }
                    return Ok(Self { path, token });
                }
                Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {
                    if let Some(stale_token) = read_stale_lock_token(&path) {
                        if std::fs::read_to_string(&path).ok().as_deref()
                            == Some(stale_token.as_str())
                        {
                            let _ = std::fs::remove_file(&path);
                        }
                        continue;
                    }
                    if Instant::now() >= deadline {
                        return Err(AccountError::RefreshLockTimeout(account_id.to_string()));
                    }
                    tokio::time::sleep(POLL_STEP).await;
                }
                Err(e) => return Err(AccountError::Io(e)),
            }
        }
    }
}

impl Drop for CrossProcessRefreshLock {
    fn drop(&mut self) {
        if std::fs::read_to_string(&self.path).ok().as_deref() == Some(self.token.as_str()) {
            let _ = std::fs::remove_file(&self.path);
        }
    }
}

fn read_stale_lock_token(path: &Path) -> Option<String> {
    let meta = std::fs::metadata(path).ok()?;
    let modified = meta.modified().ok()?;
    let age = SystemTime::now().duration_since(modified).ok()?;
    if age < STALE_LOCK_AGE {
        return None;
    }
    std::fs::read_to_string(path).ok()
}
