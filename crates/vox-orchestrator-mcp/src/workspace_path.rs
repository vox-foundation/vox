//! Repository-relative path resolution for MCP tools (deterministic workspace root joining).

use std::path::{Path, PathBuf};

use crate::server_state::ServerState;

/// Confirm the path is inside the MCP workspace, exists, and is readable UTF-8 text.
pub(crate) const REM_VALIDATE_IO: &str =
    "Confirm the path is inside the MCP workspace, exists, and is readable UTF-8 text.";

/// Relative path must stay under the repository root after canonicalization.
pub(crate) const REM_PATH_ESCAPE: &str =
    "Use a path relative to the MCP workspace root, or an absolute path inside the repository.";

#[derive(Debug)]
pub(crate) enum ResolveRepoPathError {
    NotFound { requested: String },
    OutsideRepository,
    CanonicalizeRoot(String),
    CanonicalizeFile(String),
    Io(String),
}

impl ResolveRepoPathError {
    pub(crate) fn remediation(&self) -> &'static str {
        match self {
            ResolveRepoPathError::NotFound { .. } => REM_VALIDATE_IO,
            ResolveRepoPathError::OutsideRepository => REM_PATH_ESCAPE,
            ResolveRepoPathError::CanonicalizeRoot(_)
            | ResolveRepoPathError::CanonicalizeFile(_)
            | ResolveRepoPathError::Io(_) => REM_PATH_ESCAPE,
        }
    }

    pub(crate) fn message(&self) -> String {
        match self {
            ResolveRepoPathError::NotFound { requested } => {
                format!("file not found: {requested}")
            }
            ResolveRepoPathError::OutsideRepository => {
                "path resolves outside the MCP repository root".to_string()
            }
            ResolveRepoPathError::CanonicalizeRoot(e) => {
                format!("failed to canonicalize repository root: {e}")
            }
            ResolveRepoPathError::CanonicalizeFile(e) => {
                format!("failed to canonicalize path: {e}")
            }
            ResolveRepoPathError::Io(e) => {
                format!("file I/O failed: {e}")
            }
        }
    }
}

/// Join `path_str` to [`ServerState::repository`] root when relative; absolute paths are used as-is.
#[cfg(test)]
#[allow(dead_code)]
#[must_use]
pub(crate) fn resolve_under_repository_root(state: &ServerState, path_str: &str) -> PathBuf {
    let p = Path::new(path_str);
    if p.is_absolute() {
        p.to_path_buf()
    } else {
        state.repository.root.join(p)
    }
}

/// Resolve `path_str` confined inside `repo_root`, walking to the deepest existing ancestor to
/// verify canonical containment and rejecting symlink escapes.
///
/// - Rejects empty paths and NUL bytes with [`ResolveRepoPathError::OutsideRepository`].
/// - When `require_exists` is `true`, returns [`ResolveRepoPathError::NotFound`] if the confined
///   target does not exist (paths escaping `repo_root` still fail with `OutsideRepository`).
/// - When `forbid_symlink_leaf` is `true`, rejects an existing symlink final component with
///   [`ResolveRepoPathError::OutsideRepository`].
pub(crate) fn resolve_confined_path_in_root(
    repo_root: &Path,
    path_str: &str,
    require_exists: bool,
    forbid_symlink_leaf: bool,
) -> Result<PathBuf, ResolveRepoPathError> {
    if path_str.trim().is_empty() || path_str.contains('\0') {
        return Err(ResolveRepoPathError::OutsideRepository);
    }
    let root_canon = std::fs::canonicalize(repo_root)
        .map_err(|e| ResolveRepoPathError::CanonicalizeRoot(e.to_string()))?;
    let raw = Path::new(path_str);
    let candidate = if raw.is_absolute() {
        raw.to_path_buf()
    } else {
        root_canon.join(raw)
    };

    let mut cur = candidate;
    let mut tail: Vec<std::ffi::OsString> = Vec::new();
    let cur_meta = loop {
        match std::fs::symlink_metadata(&cur) {
            Ok(meta) => break meta,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                let Some(name) = cur.file_name().map(std::ffi::OsStr::to_os_string) else {
                    return Err(ResolveRepoPathError::OutsideRepository);
                };
                let Some(parent) = cur.parent().map(Path::to_path_buf) else {
                    return Err(ResolveRepoPathError::OutsideRepository);
                };
                tail.push(name);
                cur = parent;
            }
            Err(e) => return Err(ResolveRepoPathError::CanonicalizeFile(e.to_string())),
        }
    };

    if tail.is_empty() && forbid_symlink_leaf && cur_meta.file_type().is_symlink() {
        return Err(ResolveRepoPathError::OutsideRepository);
    }

    let ancestor_canon = match std::fs::canonicalize(&cur) {
        Ok(canon) => canon,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            if cur_meta.file_type().is_symlink() {
                return Err(ResolveRepoPathError::OutsideRepository);
            }
            return Err(ResolveRepoPathError::NotFound {
                requested: path_str.to_string(),
            });
        }
        Err(e) => return Err(ResolveRepoPathError::CanonicalizeFile(e.to_string())),
    };

    if !ancestor_canon.starts_with(&root_canon) {
        return Err(ResolveRepoPathError::OutsideRepository);
    }

    if !tail.is_empty() {
        if require_exists {
            return Err(ResolveRepoPathError::NotFound {
                requested: path_str.to_string(),
            });
        }
        let mut resolved = ancestor_canon;
        for seg in tail.into_iter().rev() {
            if seg == ".." || seg == "." || seg.is_empty() {
                return Err(ResolveRepoPathError::OutsideRepository);
            }
            resolved.push(seg);
        }
        if !resolved.starts_with(&root_canon) {
            return Err(ResolveRepoPathError::OutsideRepository);
        }
        return Ok(resolved);
    }

    Ok(ancestor_canon)
}

/// Resolve and read a UTF-8 file confined inside `repo_root`.
pub(crate) fn read_to_string_confined_in_root(
    repo_root: &Path,
    path_str: &str,
) -> Result<(PathBuf, String), ResolveRepoPathError> {
    let root_canon = std::fs::canonicalize(repo_root)
        .map_err(|e| ResolveRepoPathError::CanonicalizeRoot(e.to_string()))?;
    let resolved = resolve_confined_path_in_root(&root_canon, path_str, true, false)?;
    let rechecked = std::fs::canonicalize(&resolved)
        .map_err(|e| ResolveRepoPathError::CanonicalizeFile(e.to_string()))?;
    if !rechecked.starts_with(&root_canon) {
        return Err(ResolveRepoPathError::OutsideRepository);
    }
    let text =
        std::fs::read_to_string(&rechecked).map_err(|e| ResolveRepoPathError::Io(e.to_string()))?;
    Ok((rechecked, text))
}

/// Atomically write `bytes` to a path confined inside `repo_root`, rejecting symlink leaves and
/// symlink escapes. Creates missing parent subdirectories only after verifying their existing
/// ancestor is inside the canonicalized `repo_root`.
pub(crate) fn write_bytes_confined_in_root(
    repo_root: &Path,
    path_str: &str,
    bytes: &[u8],
) -> Result<PathBuf, ResolveRepoPathError> {
    use std::io::Write;
    use std::sync::atomic::{AtomicU64, Ordering};

    static TMP_SEQ: AtomicU64 = AtomicU64::new(0);

    let root_canon = std::fs::canonicalize(repo_root)
        .map_err(|e| ResolveRepoPathError::CanonicalizeRoot(e.to_string()))?;
    let resolved = resolve_confined_path_in_root(&root_canon, path_str, false, true)?;
    let file_name = resolved
        .file_name()
        .ok_or(ResolveRepoPathError::OutsideRepository)?;
    let parent = resolved
        .parent()
        .ok_or(ResolveRepoPathError::OutsideRepository)?;
    if !parent.starts_with(&root_canon) {
        return Err(ResolveRepoPathError::OutsideRepository);
    }
    if !parent.exists() {
        let mut ancestor = parent;
        while !ancestor.exists() {
            ancestor = ancestor
                .parent()
                .ok_or(ResolveRepoPathError::OutsideRepository)?;
        }
        let ancestor_canon = std::fs::canonicalize(ancestor)
            .map_err(|e| ResolveRepoPathError::CanonicalizeFile(e.to_string()))?;
        if !ancestor_canon.starts_with(&root_canon) {
            return Err(ResolveRepoPathError::OutsideRepository);
        }
        std::fs::create_dir_all(parent).map_err(|e| ResolveRepoPathError::Io(e.to_string()))?;
    }
    let parent_canon = std::fs::canonicalize(parent)
        .map_err(|e| ResolveRepoPathError::CanonicalizeFile(e.to_string()))?;
    if !parent_canon.starts_with(&root_canon) {
        return Err(ResolveRepoPathError::OutsideRepository);
    }
    let dest = parent_canon.join(file_name);
    let existing_perms = match std::fs::symlink_metadata(&dest) {
        Ok(meta) => {
            if meta.file_type().is_symlink() {
                return Err(ResolveRepoPathError::OutsideRepository);
            }
            Some(meta.permissions())
        }
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => None,
        Err(e) => return Err(ResolveRepoPathError::Io(e.to_string())),
    };

    let pid = std::process::id();
    let mut last_err = None;
    for _ in 0..8 {
        let seq = TMP_SEQ.fetch_add(1, Ordering::Relaxed);
        let tmp_path = parent_canon.join(format!(".vox-tmp-{pid}-{seq}"));
        match std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&tmp_path)
        {
            Ok(mut file) => {
                let write_res = file.write_all(bytes).and_then(|()| file.sync_all());
                drop(file);
                if let Err(e) = write_res {
                    let _ = std::fs::remove_file(&tmp_path);
                    return Err(ResolveRepoPathError::Io(e.to_string()));
                }
                if let Some(perms) = existing_perms.clone() {
                    if let Err(e) = std::fs::set_permissions(&tmp_path, perms) {
                        let _ = std::fs::remove_file(&tmp_path);
                        return Err(ResolveRepoPathError::Io(e.to_string()));
                    }
                }
                if let Err(e) = std::fs::rename(&tmp_path, &dest) {
                    let _ = std::fs::remove_file(&tmp_path);
                    return Err(ResolveRepoPathError::Io(e.to_string()));
                }
                return Ok(dest);
            }
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {
                last_err = Some(e);
            }
            Err(e) => return Err(ResolveRepoPathError::Io(e.to_string())),
        }
    }
    Err(ResolveRepoPathError::Io(
        last_err
            .map(|e| e.to_string())
            .unwrap_or_else(|| "failed to allocate unique temp file".to_string()),
    ))
}

/// Resolve a path for reading files inside the bound repository (validation, codegen gates).
///
/// After verifying the path exists, canonicalizes file and repository root and rejects traversal
/// outside the repository.
pub(crate) fn resolve_existing_path_in_repository(
    state: &ServerState,
    path_str: &str,
) -> Result<PathBuf, ResolveRepoPathError> {
    resolve_confined_path_in_root(&state.repository.root, path_str, true, false)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::sync::Arc;
    use tokio::sync::Mutex;
    use vox_orchestrator::{
        AffinityGroupRegistry, Orchestrator, OrchestratorConfig, SessionConfig, SessionManager,
    };
    use vox_repository::{RepoCapabilities, RepositoryContext};
    use vox_skills::new_registry_arc;

    fn test_state_with_root(root: PathBuf) -> ServerState {
        let cfg = OrchestratorConfig::for_testing();
        let orch_cfg = cfg.clone();
        let groups = AffinityGroupRegistry::new(vec![]);
        let session_cfg = SessionConfig {
            persist: false,
            sessions_dir: std::env::temp_dir().join("vox-mcp-workspace-path-test-sessions"),
            ..SessionConfig::default()
        };
        let session_manager = SessionManager::new(session_cfg).expect("session manager");
        let repository = RepositoryContext {
            root,
            git_root: None,
            repository_id: "workspace-path-test".into(),
            origin_url: None,
            capabilities: RepoCapabilities {
                vox_project: false,
                cargo_workspace: false,
                cargo_package: false,
                node_workspace: false,
                python_project: false,
                go_module: false,
                git: false,
            },
            has_vox_agents_dir: false,
            vox_toml: None,
        };
        ServerState::hermetic_stub(
            cfg,
            repository,
            Arc::new(Orchestrator::with_groups(orch_cfg, groups)),
            Arc::new(Mutex::new(session_manager)),
            new_registry_arc(),
        )
    }

    #[test]
    fn relative_path_joins_repo_root() {
        let dir = tempfile::tempdir().expect("tempdir");
        let root = dir.path().to_path_buf();
        fs::create_dir_all(root.join("pkg")).expect("mkdir");
        let f = root.join("pkg").join("hello.vox");
        fs::write(&f, "fn main() {}\n").expect("write");
        let state = test_state_with_root(root.clone());
        let got = resolve_existing_path_in_repository(&state, "pkg/hello.vox").expect("resolve");
        assert_eq!(got, f.canonicalize().expect("canon file"));
    }

    #[test]
    fn rejects_relative_path_that_escapes_repo() {
        let parent = tempfile::tempdir().expect("parent");
        let repo = parent.path().join("repo");
        let sibling = parent.path().join("sibling");
        fs::create_dir_all(&repo).expect("repo");
        fs::create_dir_all(&sibling).expect("sibling");
        fs::write(sibling.join("leak.vox"), "fn main() {}\n").expect("write");
        let state = test_state_with_root(repo);
        let err = resolve_existing_path_in_repository(&state, "../sibling/leak.vox").unwrap_err();
        assert!(
            matches!(err, ResolveRepoPathError::OutsideRepository),
            "{err:?}"
        );
    }

    #[test]
    fn rejects_absolute_path_outside_repo() {
        let dir = tempfile::tempdir().expect("tempdir");
        let root = dir.path().to_path_buf();
        fs::create_dir_all(&root).expect("repo root");
        let outside = tempfile::tempdir().expect("out");
        let f = outside.path().join("secret.vox");
        fs::write(&f, "fn main() {}\n").expect("write");
        let state = test_state_with_root(root);
        let err = resolve_existing_path_in_repository(&state, f.to_str().expect("utf8 path"))
            .unwrap_err();
        assert!(
            matches!(err, ResolveRepoPathError::OutsideRepository),
            "{err:?}"
        );
    }

    #[tokio::test]
    async fn validate_file_accepts_repo_relative_path() {
        let dir = tempfile::tempdir().expect("tempdir");
        let root = dir.path().to_path_buf();
        fs::create_dir_all(root.join("deep")).expect("mkdir");
        fs::write(root.join("deep").join("t.vox"), "fn main() {}\n").expect("write");
        let state = test_state_with_root(root);
        let json = crate::code_validator::validate_file(
            &state,
            crate::params::ValidateFileParams {
                path: "deep/t.vox".into(),
            },
        )
        .await;
        let v: serde_json::Value = serde_json::from_str(&json).expect("json");
        assert_eq!(v["success"], true, "{json}");
    }

    #[test]
    fn rejects_empty_path_and_etc_hosts_and_double_parent_escape() {
        let dir = tempfile::tempdir().expect("tempdir");
        let root = dir.path();

        assert!(matches!(
            resolve_confined_path_in_root(root, "", false, false),
            Err(ResolveRepoPathError::OutsideRepository)
        ));
        assert!(matches!(
            resolve_confined_path_in_root(root, "   ", true, false),
            Err(ResolveRepoPathError::OutsideRepository)
        ));
        assert!(matches!(
            resolve_confined_path_in_root(root, "/etc/hosts", true, false),
            Err(ResolveRepoPathError::OutsideRepository)
        ));
        assert!(matches!(
            resolve_confined_path_in_root(root, "../../escape.vox", false, true),
            Err(ResolveRepoPathError::OutsideRepository)
        ));
        assert!(matches!(
            read_to_string_confined_in_root(root, "/etc/hosts"),
            Err(ResolveRepoPathError::OutsideRepository)
        ));
        assert!(matches!(
            write_bytes_confined_in_root(root, "../../escape.vox", b"nope"),
            Err(ResolveRepoPathError::OutsideRepository)
        ));
    }

    #[test]
    fn confined_read_write_round_trip_creates_nested_dirs_and_cleans_temp() {
        let dir = tempfile::tempdir().expect("tempdir");
        let root = dir.path();
        let written = write_bytes_confined_in_root(root, "nested/dir/note.txt", b"hello vox")
            .expect("confined write");
        assert!(written.exists());
        let (read_path, text) =
            read_to_string_confined_in_root(root, "nested/dir/note.txt").expect("confined read");
        assert_eq!(read_path, written);
        assert_eq!(text, "hello vox");
        let entries: Vec<_> = fs::read_dir(root.join("nested/dir"))
            .expect("read_dir")
            .filter_map(Result::ok)
            .collect();
        assert_eq!(entries.len(), 1, "expected no leftover .vox-tmp-* files");
    }

    #[cfg(unix)]
    #[test]
    fn rejects_parent_symlink_escape_and_symlink_leaf_write() {
        use std::os::unix::fs::symlink;

        let outer = tempfile::tempdir().expect("outer");
        let repo = outer.path().join("repo");
        let outside = outer.path().join("outside");
        fs::create_dir_all(&repo).expect("repo");
        fs::create_dir_all(&outside).expect("outside");

        let outside_file = outside.join("secret.txt");
        fs::write(&outside_file, "secret").expect("write outside");

        let parent_link = repo.join("escape_dir");
        symlink(&outside, &parent_link).expect("symlink dir");
        assert!(matches!(
            resolve_confined_path_in_root(&repo, "escape_dir/new.txt", false, true),
            Err(ResolveRepoPathError::OutsideRepository)
        ));
        assert!(matches!(
            write_bytes_confined_in_root(&repo, "escape_dir/new.txt", b"pwn"),
            Err(ResolveRepoPathError::OutsideRepository)
        ));
        assert!(!outside.join("new.txt").exists());
        assert!(matches!(
            read_to_string_confined_in_root(&repo, "escape_dir/secret.txt"),
            Err(ResolveRepoPathError::OutsideRepository)
        ));

        let inside_file = repo.join("target.txt");
        fs::write(&inside_file, "original").expect("write inside");
        let leaf_link = repo.join("leaf_link.txt");
        symlink(&inside_file, &leaf_link).expect("symlink leaf");
        assert!(matches!(
            write_bytes_confined_in_root(&repo, "leaf_link.txt", b"overwrite"),
            Err(ResolveRepoPathError::OutsideRepository)
        ));
        assert_eq!(
            fs::read_to_string(&inside_file).expect("read inside"),
            "original"
        );
    }
}
