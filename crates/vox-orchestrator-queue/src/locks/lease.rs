use std::path::Path;
use std::time::Instant;

use crate::sync_lock;
use vox_orchestrator_types::AgentId;

use super::{FileLock, FileLockManager, LockConflict, LockEntry, LockKind};

/// Snapshot of a distributed lock from the DB.
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct DbLock {
    pub lock_key: String,
    pub holder_node: String,
    pub holder_agent: AgentId,
    pub fence_token: i64,
    pub acquired_at: String,
    pub expires_at: String,
    pub repository_id: String,
}

/// Attempt to acquire a distributed lock in Turso with circuit breaker protection.
pub async fn acquire_distributed_lock_with_breaker(
    db: &vox_db::VoxDb,
    lock_key: &str,
    node_id: &str,
    agent_id: AgentId,
    ttl_secs: u64,
    repository_id: &str,
) -> Result<Result<i64, String>, String> {
    db.breaker()
        .call(|| async {
            acquire_distributed_lock(db, lock_key, node_id, agent_id, ttl_secs, repository_id).await
        })
        .await
}

/// Release a distributed lock in the database with circuit breaker protection.
pub async fn release_distributed_lock_with_breaker(
    db: &vox_db::VoxDb,
    lock_key: &str,
    node_id: &str,
    repository_id: &str,
) -> Result<(), String> {
    db.breaker()
        .call(|| async { release_distributed_lock(db, lock_key, node_id, repository_id).await })
        .await
}

/// Remove all locks that have passed their `expires_at` with circuit breaker protection.
pub async fn prune_stale_distributed_locks_with_breaker(db: &vox_db::VoxDb) -> Result<u64, String> {
    db.breaker()
        .call(|| async { prune_stale_distributed_locks(db).await })
        .await
}

/// Attempt to acquire a distributed lock in Turso.
///
/// Returns `Ok(fence_token)` if successful, or `Err(holder_node_id)` if already held.
pub async fn acquire_distributed_lock(
    store: &vox_db::VoxDb,
    lock_key: &str,
    node_id: &str,
    agent_id: AgentId,
    ttl_secs: u64,
    repository_id: &str,
) -> Result<Result<i64, String>, String> {
    store
        .acquire_distributed_lock(
            lock_key,
            node_id,
            &agent_id.0.to_string(),
            ttl_secs as i64,
            repository_id,
        )
        .await
        .map_err(|e| e.to_string())
}

/// Release a distributed lock in the database.
pub async fn release_distributed_lock(
    store: &vox_db::VoxDb,
    lock_key: &str,
    node_id: &str,
    repository_id: &str,
) -> Result<(), String> {
    store
        .release_distributed_lock(lock_key, node_id, repository_id)
        .await
        .map_err(|e| e.to_string())
}

/// Remove all locks that have passed their `expires_at`.
pub async fn prune_stale_distributed_locks(store: &vox_db::VoxDb) -> Result<u64, String> {
    store
        .prune_stale_distributed_locks()
        .await
        .map_err(|e| e.to_string())
}

/// Pure lexical normalization to POSIX forward slashes with `.` and `..` collapsed.
fn lexical_normalize_posix(raw: &str) -> String {
    let s = raw.trim().replace('\\', "/");
    if s.is_empty() {
        return String::new();
    }
    let bytes = s.as_bytes();
    let (prefix, rest) = if bytes.len() >= 2 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':' {
        let drive = &s[..2];
        let after = &s[2..];
        if let Some(stripped) = after.strip_prefix('/') {
            (format!("{drive}/"), stripped)
        } else {
            (drive.to_string(), after)
        }
    } else if let Some(stripped) = s.strip_prefix('/') {
        ("/".to_string(), stripped)
    } else {
        (String::new(), s.as_str())
    };
    let is_abs = prefix.ends_with('/');
    let mut parts: Vec<&str> = Vec::new();
    for seg in rest.split('/') {
        match seg {
            "" | "." => {}
            ".." => {
                if let Some(last) = parts.last().copied() {
                    if last != ".." {
                        parts.pop();
                    } else if !is_abs {
                        parts.push("..");
                    }
                } else if !is_abs {
                    parts.push("..");
                }
            }
            other => parts.push(other),
        }
    }
    if parts.is_empty() {
        if !prefix.is_empty() {
            prefix
        } else {
            ".".to_string()
        }
    } else {
        format!("{prefix}{}", parts.join("/"))
    }
}

/// Canonical repo-scoped lock key normalizing `(repository_id, repo_root, path)` purely lexically.
///
/// Collapses `.`/`..` and converts backslashes to forward slashes, strips `repo_root` when `path`
/// sits inside it, and prefixes with `"{repository_id}::"` when `repository_id` is non-empty so
/// identical relative paths across distinct repositories never collide.
#[must_use]
pub fn canonical_repo_lock_key(
    repository_id: &str,
    repo_root: Option<&Path>,
    path: &Path,
) -> std::path::PathBuf {
    let repo = repository_id.trim();
    let prefix_tag = (!repo.is_empty()).then(|| format!("{repo}::"));
    let raw = path.to_string_lossy();
    let mut stripped_raw = raw.trim();
    if let Some(tag) = prefix_tag.as_deref() {
        while let Some(rest) = stripped_raw.strip_prefix(tag) {
            stripped_raw = rest;
        }
    }
    let norm_path = lexical_normalize_posix(stripped_raw);
    let rel = if let Some(root) = repo_root {
        let resolved_root = if root.exists() {
            std::fs::canonicalize(root).unwrap_or_else(|_| root.to_path_buf())
        } else {
            root.to_path_buf()
        };
        let norm_root = lexical_normalize_posix(&resolved_root.to_string_lossy());
        let root_trimmed = norm_root.trim_end_matches('/');
        let raw_norm_root = lexical_normalize_posix(&root.to_string_lossy());
        let raw_root_trimmed = raw_norm_root.trim_end_matches('/');
        if !root_trimmed.is_empty() && norm_path == root_trimmed {
            "."
        } else if !root_trimmed.is_empty()
            && let Some(stripped) = norm_path.strip_prefix(&format!("{root_trimmed}/"))
        {
            stripped
        } else if !raw_root_trimmed.is_empty() && norm_path == raw_root_trimmed {
            "."
        } else if !raw_root_trimmed.is_empty()
            && let Some(stripped) = norm_path.strip_prefix(&format!("{raw_root_trimmed}/"))
        {
            stripped
        } else {
            norm_path.as_str()
        }
    } else {
        norm_path.as_str()
    };
    let rel = match prefix_tag.as_deref() {
        Some(tag) => {
            let mut r = rel;
            while let Some(rest) = r.strip_prefix(tag) {
                r = rest;
            }
            r
        }
        None => rel,
    };
    if repo.is_empty() {
        std::path::PathBuf::from(rel)
    } else {
        std::path::PathBuf::from(format!("{repo}::{rel}"))
    }
}

impl FileLockManager {
    /// Create a new, empty in-memory-only lock manager (no DB persistence).
    pub fn new() -> Self {
        Self {
            locks: std::sync::Arc::new(std::sync::RwLock::new(std::collections::HashMap::new())),
            queue: std::sync::Arc::new(std::sync::RwLock::new(std::collections::HashMap::new())),
            db: None,
            node_id: String::new(),
            repository_id: String::new(),
        }
    }

    /// Try to acquire a lock on a file scoped to `self.repository_id`.
    pub fn try_acquire(
        &self,
        path: &Path,
        agent: AgentId,
        kind: LockKind,
    ) -> Result<(), LockConflict> {
        self.try_acquire_in_repo(&self.repository_id, None, path, agent, kind)
    }

    /// Try to acquire a lock on a file scoped to `(repository_id, repo_root)`.
    pub fn try_acquire_in_repo(
        &self,
        repository_id: &str,
        repo_root: Option<&Path>,
        path: &Path,
        agent: AgentId,
        kind: LockKind,
    ) -> Result<(), LockConflict> {
        let key = canonical_repo_lock_key(repository_id, repo_root, path);
        let mut locks = sync_lock::rw_write(&*self.locks);

        match (kind, locks.get(&key)) {
            // No existing lock — acquire freely
            (_, None) => {
                let lock = FileLock {
                    path: key.clone(),
                    kind,
                    holder: agent,
                    acquired_at: Instant::now(),
                };
                let entry = match kind {
                    LockKind::Exclusive => LockEntry::Exclusive(lock),
                    LockKind::SharedRead => LockEntry::SharedRead(vec![lock]),
                };
                locks.insert(key, entry);
                Ok(())
            }

            // Requesting exclusive, but file already has exclusive lock
            (LockKind::Exclusive, Some(LockEntry::Exclusive(existing))) => {
                if existing.holder == agent {
                    Ok(()) // Re-entrant: same agent already holds it
                } else {
                    Err(LockConflict::ExclusivelyHeld {
                        path: path.to_path_buf(),
                        holder: existing.holder,
                    })
                }
            }

            // Requesting exclusive, but file has shared readers
            (LockKind::Exclusive, Some(LockEntry::SharedRead(readers))) => {
                // Allow if the only reader is the same agent
                if readers.len() == 1 && readers[0].holder == agent {
                    let lock = FileLock {
                        path: key.clone(),
                        kind: LockKind::Exclusive,
                        holder: agent,
                        acquired_at: Instant::now(),
                    };
                    locks.insert(key, LockEntry::Exclusive(lock));
                    Ok(())
                } else {
                    Err(LockConflict::SharedReadersExist {
                        path: path.to_path_buf(),
                        readers: readers.iter().map(|r| r.holder).collect(),
                    })
                }
            }

            // Requesting shared read, file has exclusive lock
            (LockKind::SharedRead, Some(LockEntry::Exclusive(existing))) => {
                if existing.holder == agent {
                    Ok(()) // Same agent can read its own exclusively locked file
                } else {
                    Err(LockConflict::ExclusivelyHeld {
                        path: path.to_path_buf(),
                        holder: existing.holder,
                    })
                }
            }

            // Requesting shared read, file already has shared readers — append
            (LockKind::SharedRead, Some(LockEntry::SharedRead(readers))) => {
                if readers.iter().any(|r| r.holder == agent) {
                    Ok(()) // Already has a read lock
                } else if let Some(LockEntry::SharedRead(readers)) = locks.get_mut(&key) {
                    readers.push(FileLock {
                        path: key,
                        kind: LockKind::SharedRead,
                        holder: agent,
                        acquired_at: Instant::now(),
                    });
                    Ok(())
                } else {
                    Ok(())
                }
            }
        }
    }

    /// Release a lock held by the given agent on the given file scoped to `self.repository_id`.
    pub fn release(&self, path: &Path, agent: AgentId) {
        self.release_in_repo(&self.repository_id, None, path, agent);
    }

    /// Release a lock held by the given agent on the given file scoped to `(repository_id, repo_root)`.
    pub fn release_in_repo(
        &self,
        repository_id: &str,
        repo_root: Option<&Path>,
        path: &Path,
        agent: AgentId,
    ) {
        let key = canonical_repo_lock_key(repository_id, repo_root, path);
        let mut locks = sync_lock::rw_write(&*self.locks);
        match locks.get(&key) {
            Some(LockEntry::Exclusive(lock)) if lock.holder == agent => {
                locks.remove(&key);
            }
            Some(LockEntry::SharedRead(readers)) => {
                let remaining: Vec<FileLock> = readers
                    .iter()
                    .filter(|r| r.holder != agent)
                    .cloned()
                    .collect();
                if remaining.is_empty() {
                    locks.remove(&key);
                } else {
                    locks.insert(key, LockEntry::SharedRead(remaining));
                }
            }
            _ => {} // No lock held by this agent
        }
    }

    /// Release all locks held by the given agent.
    pub fn release_all(&self, agent: AgentId) {
        let mut locks = sync_lock::rw_write(&*self.locks);
        let mut to_remove = Vec::new();
        let mut to_update = Vec::new();

        for (path, entry) in locks.iter() {
            match entry {
                LockEntry::Exclusive(lock) if lock.holder == agent => {
                    to_remove.push(path.clone());
                }
                LockEntry::SharedRead(readers) => {
                    let remaining: Vec<FileLock> = readers
                        .iter()
                        .filter(|r| r.holder != agent)
                        .cloned()
                        .collect();
                    if remaining.is_empty() {
                        to_remove.push(path.clone());
                    } else if remaining.len() != readers.len() {
                        to_update.push((path.clone(), remaining));
                    }
                }
                _ => {}
            }
        }

        for path in to_remove {
            locks.remove(&path);
        }
        for (path, remaining) in to_update {
            locks.insert(path, LockEntry::SharedRead(remaining));
        }
    }

    /// Release all locks held by `agent` scoped to `repository_id`.
    pub fn release_all_in_repo(&self, repository_id: &str, agent: AgentId) {
        let repo = repository_id.trim();
        let prefix = (!repo.is_empty()).then(|| format!("{repo}::"));
        let mut locks = sync_lock::rw_write(&*self.locks);
        let mut to_remove = Vec::new();
        let mut to_update = Vec::new();

        for (path, entry) in locks.iter() {
            let key_str = path.to_string_lossy();
            let in_repo = match prefix.as_deref() {
                Some(p) => key_str.starts_with(p),
                None => !key_str.contains("::"),
            };
            if !in_repo {
                continue;
            }
            match entry {
                LockEntry::Exclusive(lock) if lock.holder == agent => {
                    to_remove.push(path.clone());
                }
                LockEntry::SharedRead(readers) => {
                    let remaining: Vec<FileLock> = readers
                        .iter()
                        .filter(|r| r.holder != agent)
                        .cloned()
                        .collect();
                    if remaining.is_empty() {
                        to_remove.push(path.clone());
                    } else if remaining.len() != readers.len() {
                        to_update.push((path.clone(), remaining));
                    }
                }
                _ => {}
            }
        }

        for path in to_remove {
            locks.remove(&path);
        }
        for (path, remaining) in to_update {
            locks.insert(path, LockEntry::SharedRead(remaining));
        }
    }

    /// Check who holds a lock on a file (if any) scoped to `self.repository_id`.
    pub fn holder(&self, path: &Path) -> Option<(AgentId, LockKind)> {
        self.holder_in_repo(&self.repository_id, None, path)
    }

    /// Check who holds a lock on a file (if any) scoped to `(repository_id, repo_root)`.
    pub fn holder_in_repo(
        &self,
        repository_id: &str,
        repo_root: Option<&Path>,
        path: &Path,
    ) -> Option<(AgentId, LockKind)> {
        let key = canonical_repo_lock_key(repository_id, repo_root, path);
        let locks = sync_lock::rw_read(&*self.locks);
        match locks.get(&key) {
            Some(LockEntry::Exclusive(lock)) => Some((lock.holder, LockKind::Exclusive)),
            Some(LockEntry::SharedRead(readers)) => {
                readers.first().map(|r| (r.holder, LockKind::SharedRead))
            }
            None => None,
        }
    }

    /// Check whether a file is locked scoped to `self.repository_id`.
    pub fn is_locked(&self, path: &Path) -> bool {
        self.is_locked_in_repo(&self.repository_id, None, path)
    }

    /// Check whether a file is locked scoped to `(repository_id, repo_root)`.
    pub fn is_locked_in_repo(
        &self,
        repository_id: &str,
        repo_root: Option<&Path>,
        path: &Path,
    ) -> bool {
        let key = canonical_repo_lock_key(repository_id, repo_root, path);
        sync_lock::rw_read(&*self.locks).contains_key(&key)
    }

    /// List all current locks. Returns (path, holder_agent_id, exclusive).
    /// For shared read locks, one entry per holder with exclusive = false.
    pub fn list_locks(&self) -> Vec<(std::path::PathBuf, AgentId, bool)> {
        let locks = sync_lock::rw_read(&*self.locks);
        let mut out = Vec::with_capacity(locks.len());
        for (path, entry) in locks.iter() {
            match entry {
                LockEntry::Exclusive(lock) => {
                    out.push((path.clone(), lock.holder, true));
                }
                LockEntry::SharedRead(readers) => {
                    for r in readers {
                        out.push((path.clone(), r.holder, false));
                    }
                }
            }
        }
        out
    }

    /// Detect potential deadlocks: agents waiting for each other's files.
    /// Returns a list of `(agent_a, agent_b, contested_path)` triples.
    pub fn deadlock_check(&self) -> Vec<(AgentId, AgentId, std::path::PathBuf)> {
        // Simple pairwise check: if agent A holds file X and wants file Y,
        // and agent B holds file Y and wants file X, that's a deadlock.
        // For now we just report all exclusive lock pairs that could conflict.
        let locks = sync_lock::rw_read(&*self.locks);
        let mut pairs = Vec::new();
        let holders: Vec<(std::path::PathBuf, AgentId)> = locks
            .iter()
            .filter_map(|(path, entry)| match entry {
                LockEntry::Exclusive(lock) => Some((path.clone(), lock.holder)),
                _ => None,
            })
            .collect();

        for i in 0..holders.len() {
            for j in (i + 1)..holders.len() {
                if holders[i].1 != holders[j].1 {
                    pairs.push((holders[i].1, holders[j].1, holders[i].0.clone()));
                }
            }
        }
        pairs
    }

    /// Count of actively locked files.
    pub fn active_lock_count(&self) -> usize {
        sync_lock::rw_read(&*self.locks).len()
    }

    /// Calculate how long a lock has been held (in milliseconds).
    pub fn lock_age(&self, path: &Path) -> Option<u128> {
        let key = canonical_repo_lock_key(&self.repository_id, None, path);
        let locks = sync_lock::rw_read(&*self.locks);
        match locks.get(&key) {
            Some(LockEntry::Exclusive(lock)) => Some(lock.acquired_at.elapsed().as_millis()),
            Some(LockEntry::SharedRead(readers)) => {
                readers.first().map(|r| r.acquired_at.elapsed().as_millis())
            }
            None => None,
        }
    }

    /// Calculate how long a lock has been held scoped to `(repository_id, repo_root)`.
    pub fn lock_age_in_repo(
        &self,
        repository_id: &str,
        repo_root: Option<&Path>,
        path: &Path,
    ) -> Option<std::time::Duration> {
        let key = canonical_repo_lock_key(repository_id, repo_root, path);
        let locks = sync_lock::rw_read(&*self.locks);
        match locks.get(&key) {
            Some(LockEntry::Exclusive(lock)) => Some(lock.acquired_at.elapsed()),
            Some(LockEntry::SharedRead(readers)) => {
                readers.first().map(|r| r.acquired_at.elapsed())
            }
            None => None,
        }
    }
}

#[cfg(test)]
mod semcov_wave2_tests {
    #![allow(unused_imports)]
    use super::*;
    use crate::locks::{FileLockManager, LockKind};
    use std::path::Path;
    use vox_orchestrator_types::AgentId;

    #[test]
    fn deadlock_check_no_locks_returns_empty() {
        let mgr = FileLockManager::new();
        assert!(mgr.deadlock_check().is_empty());
    }

    #[test]
    fn deadlock_check_single_agent_no_pairs() {
        let mgr = FileLockManager::new();
        mgr.try_acquire(Path::new("a.rs"), AgentId(1), LockKind::Exclusive)
            .unwrap();
        mgr.try_acquire(Path::new("b.rs"), AgentId(1), LockKind::Exclusive)
            .unwrap();
        // Same agent — no cross-agent pair
        assert!(mgr.deadlock_check().is_empty());
    }

    #[test]
    fn deadlock_check_two_agents_returns_pair() {
        let mgr = FileLockManager::new();
        mgr.try_acquire(Path::new("x.rs"), AgentId(1), LockKind::Exclusive)
            .unwrap();
        mgr.try_acquire(Path::new("y.rs"), AgentId(2), LockKind::Exclusive)
            .unwrap();
        let pairs = mgr.deadlock_check();
        assert_eq!(pairs.len(), 1);
        let (a, b, _) = &pairs[0];
        let ids: std::collections::HashSet<_> = [a.0, b.0].iter().copied().collect();
        assert!(ids.contains(&1) && ids.contains(&2));
    }

    #[test]
    fn active_lock_count_reflects_held_locks() {
        let mgr = FileLockManager::new();
        assert_eq!(mgr.active_lock_count(), 0);
        mgr.try_acquire(Path::new("a.rs"), AgentId(1), LockKind::Exclusive)
            .unwrap();
        assert_eq!(mgr.active_lock_count(), 1);
        mgr.try_acquire(Path::new("b.rs"), AgentId(2), LockKind::Exclusive)
            .unwrap();
        assert_eq!(mgr.active_lock_count(), 2);
        mgr.release(Path::new("a.rs"), AgentId(1));
        assert_eq!(mgr.active_lock_count(), 1);
    }

    #[test]
    fn lock_age_returns_none_for_unlocked_file() {
        let mgr = FileLockManager::new();
        assert!(mgr.lock_age(Path::new("missing.rs")).is_none());
    }

    #[test]
    fn lock_age_returns_some_for_locked_file() {
        let mgr = FileLockManager::new();
        mgr.try_acquire(Path::new("z.rs"), AgentId(3), LockKind::Exclusive)
            .unwrap();
        let age = mgr.lock_age(Path::new("z.rs"));
        assert!(age.is_some(), "expected age for held lock");
        // Age should be very small (just acquired)
        assert!(age.unwrap() < 5_000, "lock age should be under 5s");
    }

    #[test]
    fn canonical_repo_lock_key_is_idempotent_and_canonicalizes_existing_root() {
        let once = canonical_repo_lock_key("repo-a", None, Path::new("src/lib.rs"));
        let twice = canonical_repo_lock_key("repo-a", None, &once);
        let thrice = canonical_repo_lock_key("repo-a", None, &twice);
        assert_eq!(once, std::path::PathBuf::from("repo-a::src/lib.rs"));
        assert_eq!(once, twice);
        assert_eq!(once, thrice);

        let double_prefixed = canonical_repo_lock_key(
            "repo-a",
            None,
            Path::new("repo-a::repo-a::./src/../src/lib.rs"),
        );
        assert_eq!(double_prefixed, once);

        let tmp = tempfile::tempdir().expect("tempdir");
        let canon_root = std::fs::canonicalize(tmp.path()).expect("canonicalize tempdir");
        let file_under_canon = canon_root.join("src/main.rs");
        assert_eq!(
            canonical_repo_lock_key("repo-x", Some(tmp.path()), &file_under_canon),
            std::path::PathBuf::from("repo-x::src/main.rs")
        );
        let file_under_raw = tmp.path().join("src/main.rs");
        assert_eq!(
            canonical_repo_lock_key("repo-x", Some(tmp.path()), &file_under_raw),
            std::path::PathBuf::from("repo-x::src/main.rs")
        );
    }

    #[test]
    fn release_all_in_repo_only_releases_matching_repo_and_agent() {
        let mgr = FileLockManager::new();
        mgr.try_acquire_in_repo(
            "repo-a",
            None,
            Path::new("a.rs"),
            AgentId(1),
            LockKind::Exclusive,
        )
        .unwrap();
        mgr.try_acquire_in_repo(
            "repo-a",
            None,
            Path::new("s.rs"),
            AgentId(1),
            LockKind::SharedRead,
        )
        .unwrap();
        mgr.try_acquire_in_repo(
            "repo-a",
            None,
            Path::new("s.rs"),
            AgentId(2),
            LockKind::SharedRead,
        )
        .unwrap();
        mgr.try_acquire_in_repo(
            "repo-a",
            None,
            Path::new("b.rs"),
            AgentId(2),
            LockKind::Exclusive,
        )
        .unwrap();
        mgr.try_acquire_in_repo(
            "repo-b",
            None,
            Path::new("a.rs"),
            AgentId(1),
            LockKind::Exclusive,
        )
        .unwrap();

        mgr.release_all_in_repo("repo-a", AgentId(1));

        assert!(!mgr.is_locked_in_repo("repo-a", None, Path::new("a.rs")));
        assert_eq!(
            mgr.holder_in_repo("repo-a", None, Path::new("s.rs")),
            Some((AgentId(2), LockKind::SharedRead))
        );
        assert_eq!(
            mgr.holder_in_repo("repo-a", None, Path::new("b.rs")),
            Some((AgentId(2), LockKind::Exclusive))
        );
        assert_eq!(
            mgr.holder_in_repo("repo-b", None, Path::new("a.rs")),
            Some((AgentId(1), LockKind::Exclusive))
        );
    }

    #[test]
    fn lock_age_in_repo_scopes_by_repo() {
        let mgr = FileLockManager::new();
        let root_a = Path::new("/ws/repo-a");
        let root_b = Path::new("/ws/repo-b");
        mgr.try_acquire_in_repo(
            "repo-a",
            Some(root_a),
            Path::new("z.rs"),
            AgentId(3),
            LockKind::Exclusive,
        )
        .unwrap();
        let age_a = mgr.lock_age_in_repo("repo-a", Some(root_a), Path::new("z.rs"));
        assert!(age_a.is_some());
        assert!(age_a.unwrap() < std::time::Duration::from_secs(5));
        assert!(
            mgr.lock_age_in_repo("repo-b", Some(root_b), Path::new("z.rs"))
                .is_none()
        );
    }
}
