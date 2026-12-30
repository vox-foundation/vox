//! Persistent multi-repo Project Capsule manifest store (`.vox/projects/<slug>.json`).
//!
//! Uses lean serde-compatible records matching `vox_orchestrator_types::ProjectCapsuleV1`
//! fields 1:1 so `vox-repository` adds zero new workspace crate edges. Explicit
//! `TryFrom<CapsuleManifestRecord> for ProjectCapsuleV1` and
//! `From<&ProjectCapsuleV1> for CapsuleManifestRecord` conversions live in
//! `vox-orchestrator::project_coordinator`.

use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

/// Discovered project context files inside a mounted repository.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RepoContextAssets {
    pub agents_md: Option<PathBuf>,
    pub skills_dir: Option<PathBuf>,
}

/// Serde mirror of `ProjectRepoBinding` (validated at `vox-orchestrator` boundary).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RepoBindingRecord {
    pub repository_id: String,
    pub root_path: PathBuf,
    pub access_mode: String,
    pub integration_bookmark: String,
    pub verification_cmd: Option<String>,
}

/// Serde mirror of `ProjectCapsuleV1` stored under `.vox/projects/<slug>.json`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CapsuleManifestRecord {
    pub project_id: String,
    pub slug: String,
    pub display_name: String,
    pub priority_tier: String,
    pub repo_bindings: Vec<RepoBindingRecord>,
    pub scoped_instructions: String,
    pub pinned_kb_shards: Vec<String>,
    pub protected_bookmarks: Vec<String>,
    pub created_at_ms: u64,
    #[serde(default)]
    pub archived: bool,
}

fn validate_slug(slug: &str) -> Result<(), String> {
    if slug.is_empty() || slug.len() > 64 {
        return Err(format!("capsule slug length must be 1..=64: '{slug}'"));
    }
    if slug.contains("..") || slug.contains('/') || slug.contains('\\') {
        return Err(format!("capsule slug contains traversal chars: '{slug}'"));
    }
    if !slug
        .bytes()
        .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-' || b == b'_')
    {
        return Err(format!("capsule slug must match [a-z0-9_-]: '{slug}'"));
    }
    Ok(())
}

/// Discover `AGENTS.md` and `.vox/skills/` inside a mounted repository root.
#[must_use]
pub fn discover_repo_context_files(root: &Path) -> RepoContextAssets {
    let agents_path = root.join("AGENTS.md");
    let skills_path = root.join(".vox").join("skills");
    RepoContextAssets {
        agents_md: agents_path.is_file().then_some(agents_path),
        skills_dir: skills_path.is_dir().then_some(skills_path),
    }
}

/// Filesystem store for Project Capsule JSON manifests.
#[derive(Debug, Clone)]
pub struct ProjectCapsuleStore {
    projects_dir: PathBuf,
}

impl ProjectCapsuleStore {
    /// Open (lazily created on write) a store rooted at `<base>/.vox/projects`.
    #[must_use]
    pub fn for_workspace_root(base: &Path) -> Self {
        Self {
            projects_dir: base.join(".vox").join("projects"),
        }
    }

    /// Open (lazily created on write) a store rooted directly at `projects_dir`.
    #[must_use]
    pub fn for_user_projects_dir(projects_dir: impl Into<PathBuf>) -> Self {
        Self {
            projects_dir: projects_dir.into(),
        }
    }

    fn manifest_path(&self, slug: &str) -> Result<PathBuf, String> {
        validate_slug(slug)?;
        Ok(self.projects_dir.join(format!("{slug}.json")))
    }

    /// Atomically persist a capsule manifest (unique temp file + rename).
    pub fn save(&self, record: &CapsuleManifestRecord) -> Result<PathBuf, String> {
        use std::io::Write;
        use std::sync::atomic::{AtomicU64, Ordering};
        static TMP_SEQ: AtomicU64 = AtomicU64::new(0);

        let target = self.manifest_path(&record.slug)?;
        std::fs::create_dir_all(&self.projects_dir)
            .map_err(|e| format!("create projects dir: {e}"))?;
        let seq = TMP_SEQ.fetch_add(1, Ordering::Relaxed);
        let tmp = self.projects_dir.join(format!(
            ".{}.json.tmp.{}.{}",
            record.slug,
            std::process::id(),
            seq
        ));
        let bytes =
            serde_json::to_vec_pretty(record).map_err(|e| format!("serialize capsule: {e}"))?;
        let mut f = std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&tmp)
            .map_err(|e| format!("create temp capsule: {e}"))?;
        if let Err(e) = f.write_all(&bytes).and_then(|()| f.sync_all()) {
            let _ = std::fs::remove_file(&tmp);
            return Err(format!("write temp capsule: {e}"));
        }
        drop(f);
        if let Err(e) = std::fs::rename(&tmp, &target) {
            let _ = std::fs::remove_file(&tmp);
            return Err(format!("rename capsule: {e}"));
        }
        Ok(target)
    }

    /// Load a capsule manifest by slug.
    pub fn load(&self, slug: &str) -> Result<CapsuleManifestRecord, String> {
        let path = self.manifest_path(slug)?;
        let raw = std::fs::read_to_string(&path).map_err(|e| format!("read capsule: {e}"))?;
        serde_json::from_str(&raw).map_err(|e| format!("parse capsule: {e}"))
    }

    /// List all valid capsule manifests sorted by slug.
    pub fn list(&self) -> Result<Vec<CapsuleManifestRecord>, String> {
        if !self.projects_dir.is_dir() {
            return Ok(Vec::new());
        }
        let mut records = Vec::new();
        for entry in
            std::fs::read_dir(&self.projects_dir).map_err(|e| format!("read projects dir: {e}"))?
        {
            let entry = entry.map_err(|e| format!("dir entry: {e}"))?;
            let path = entry.path();
            if path.extension().and_then(|s| s.to_str()) != Some("json") {
                continue;
            }
            if std::fs::symlink_metadata(&path)
                .map(|m| m.file_type().is_symlink())
                .unwrap_or(true)
            {
                continue;
            }
            let Ok(raw) = std::fs::read_to_string(&path) else {
                continue;
            };
            let Ok(rec) = serde_json::from_str::<CapsuleManifestRecord>(&raw) else {
                continue;
            };
            let stem = path.file_stem().and_then(|s| s.to_str()).unwrap_or("");
            if rec.slug != stem || validate_slug(&rec.slug).is_err() {
                continue;
            }
            records.push(rec);
        }
        records.sort_by(|a, b| a.slug.cmp(&b.slug));
        Ok(records)
    }

    /// Remove a capsule manifest by slug.
    pub fn delete(&self, slug: &str) -> Result<(), String> {
        let path = self.manifest_path(slug)?;
        if path.exists() {
            std::fs::remove_file(&path).map_err(|e| format!("delete capsule: {e}"))?;
        }
        Ok(())
    }

    /// Dynamically attach or replace a repository binding inside a stored capsule.
    pub fn mount_repo(
        &self,
        slug: &str,
        binding: RepoBindingRecord,
    ) -> Result<CapsuleManifestRecord, String> {
        if binding.repository_id.trim().is_empty()
            || binding.root_path.as_os_str().is_empty()
            || binding.integration_bookmark.trim().is_empty()
        {
            return Err("repo binding requires non-empty repository_id, root_path, and integration_bookmark".to_owned());
        }
        let mut record = self.load(slug)?;
        record
            .repo_bindings
            .retain(|b| b.repository_id != binding.repository_id);
        record.repo_bindings.push(binding);
        self.save(&record)?;
        Ok(record)
    }

    /// Detach a repository binding from a stored capsule.
    pub fn unmount_repo(
        &self,
        slug: &str,
        repository_id: &str,
    ) -> Result<CapsuleManifestRecord, String> {
        let mut record = self.load(slug)?;
        record
            .repo_bindings
            .retain(|b| b.repository_id != repository_id);
        self.save(&record)?;
        Ok(record)
    }

    /// Mark a stored capsule manifest as archived or active.
    pub fn set_archived(
        &self,
        slug: &str,
        archived: bool,
    ) -> Result<CapsuleManifestRecord, String> {
        let mut record = self.load(slug)?;
        record.archived = archived;
        self.save(&record)?;
        Ok(record)
    }
}

fn is_system_dir(canon: &Path) -> bool {
    const UNIX_SYSTEM_PREFIXES: &[&str] = &[
        "/etc",
        "/private/etc",
        "/System",
        "/Library",
        "/Applications",
        "/usr",
        "/bin",
        "/sbin",
        "/lib",
        "/lib64",
        "/boot",
        "/dev",
        "/proc",
        "/sys",
        "/root",
        "/var/root",
        "/private/var/root",
    ];
    for prefix in UNIX_SYSTEM_PREFIXES {
        let p = Path::new(prefix);
        if canon.starts_with(p) {
            return true;
        }
    }
    let raw = canon.to_string_lossy();
    let stripped = raw.strip_prefix(r"\\?\").unwrap_or(&raw);
    let win_norm = stripped.replace('/', "\\").to_ascii_lowercase();
    for prefix in [
        r"c:\windows",
        r"c:\system32",
        r"c:\program files",
        r"c:\program files (x86)",
        r"c:\programdata",
    ] {
        if win_norm == prefix
            || win_norm
                .strip_prefix(prefix)
                .is_some_and(|rest| rest.starts_with('\\'))
        {
            return true;
        }
    }
    false
}

fn validate_capsule_repo_root_with_env(
    raw_root: &Path,
    homes: &[PathBuf],
    vox_home: Option<&Path>,
) -> Result<PathBuf, String> {
    if raw_root.as_os_str().is_empty() || raw_root.to_string_lossy().trim().is_empty() {
        return Err("repository root path must not be empty".to_owned());
    }
    let canon = std::fs::canonicalize(raw_root).map_err(|e| {
        format!(
            "repository root '{}' is inaccessible: {e}",
            raw_root.display()
        )
    })?;
    if !canon.is_dir() {
        return Err(format!(
            "repository root '{}' is not a directory",
            canon.display()
        ));
    }
    if canon.parent().is_none() {
        return Err(format!(
            "repository root '{}' must not be a filesystem root",
            canon.display()
        ));
    }
    if is_system_dir(&canon) {
        return Err(format!(
            "repository root '{}' must not be inside a system directory",
            canon.display()
        ));
    }

    let mut sensitive_dirs = Vec::new();
    for home in homes {
        let home_canon = std::fs::canonicalize(home).unwrap_or_else(|_| home.clone());
        if canon == home_canon {
            return Err(format!(
                "repository root '{}' must not be the user home directory root",
                canon.display()
            ));
        }
        for dot_dir in [".ssh", ".gnupg", ".aws", ".kube"] {
            sensitive_dirs.push(home_canon.join(dot_dir));
        }
        for vox_sub in ["secrets", "run", "projects"] {
            sensitive_dirs.push(home_canon.join(".vox").join(vox_sub));
        }
    }
    if let Some(vh) = vox_home {
        if vh.is_absolute() {
            let vh_canon = std::fs::canonicalize(vh).unwrap_or_else(|_| vh.to_path_buf());
            for vox_sub in ["secrets", "run", "projects"] {
                sensitive_dirs.push(vh_canon.join(vox_sub));
            }
        }
    }
    for sensitive in sensitive_dirs {
        let sens_canon = std::fs::canonicalize(&sensitive).unwrap_or(sensitive);
        if canon.starts_with(&sens_canon) {
            return Err(format!(
                "repository root '{}' must not be inside sensitive directory '{}'",
                canon.display(),
                sens_canon.display()
            ));
        }
    }

    if !canon.join(".git").exists() && !canon.join(".jj").is_dir() {
        return Err(format!(
            "repository root '{}' must contain a .git entry or .jj directory",
            canon.display()
        ));
    }
    Ok(canon)
}

/// Validate a candidate capsule repository root path on disk.
///
/// Rejects empty paths, missing/non-directory paths, filesystem roots, system
/// directories, the user home root itself, sensitive dot-directories, and
/// directories lacking both `.git` and `.jj`.
pub fn validate_capsule_repo_root(raw_root: &Path) -> Result<PathBuf, String> {
    let mut homes = Vec::new();
    for key in ["HOME", "USERPROFILE"] {
        if let Some(val) = std::env::var_os(key)
            && !val.to_string_lossy().trim().is_empty()
        {
            homes.push(PathBuf::from(val));
        }
    }
    let vox_home = std::env::var_os("VOX_HOME")
        .filter(|v| !v.to_string_lossy().trim().is_empty())
        .map(PathBuf::from);
    validate_capsule_repo_root_with_env(raw_root, &homes, vox_home.as_deref())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample(slug: &str) -> CapsuleManifestRecord {
        CapsuleManifestRecord {
            project_id: format!("proj-{slug}"),
            slug: slug.into(),
            display_name: slug.into(),
            priority_tier: "foreground_interactive".into(),
            repo_bindings: Vec::new(),
            scoped_instructions: "Be thorough.".into(),
            pinned_kb_shards: vec!["kb:a".into()],
            protected_bookmarks: vec!["main".into()],
            created_at_ms: 42,
            archived: false,
        }
    }

    #[test]
    fn save_load_list_mount_unmount_delete_and_discover() {
        let dir = tempfile::tempdir().unwrap();
        let repo = dir.path().join("repo-a");
        std::fs::create_dir_all(repo.join(".vox/skills")).unwrap();
        std::fs::write(repo.join("AGENTS.md"), "# rules").unwrap();

        let assets = discover_repo_context_files(&repo);
        assert!(assets.agents_md.is_some());
        assert!(assets.skills_dir.is_some());

        let store = ProjectCapsuleStore::for_workspace_root(dir.path());
        store.save(&sample("alpha")).unwrap();
        assert_eq!(store.list().unwrap().len(), 1);

        let mounted = store
            .mount_repo(
                "alpha",
                RepoBindingRecord {
                    repository_id: "repo-a".into(),
                    root_path: repo.clone(),
                    access_mode: "workspace_isolated".into(),
                    integration_bookmark: "proj/alpha/integration".into(),
                    verification_cmd: None,
                },
            )
            .unwrap();
        assert_eq!(mounted.repo_bindings.len(), 1);

        let unmounted = store.unmount_repo("alpha", "repo-a").unwrap();
        assert!(unmounted.repo_bindings.is_empty());

        store.delete("alpha").unwrap();
        assert!(store.list().unwrap().is_empty());
    }

    #[test]
    fn rejects_traversal_slugs() {
        let dir = tempfile::tempdir().unwrap();
        let store = ProjectCapsuleStore::for_workspace_root(dir.path());
        assert!(store.save(&sample("../escape")).is_err());
        assert!(store.load("a/b").is_err());
    }

    #[test]
    fn for_user_projects_dir_writes_directly_without_nested_vox() {
        let dir = tempfile::tempdir().unwrap();
        let projects_dir = dir.path().join("custom-projects");
        let store = ProjectCapsuleStore::for_user_projects_dir(&projects_dir);
        let saved = store.save(&sample("direct")).unwrap();
        assert_eq!(saved, projects_dir.join("direct.json"));
        assert!(!dir.path().join(".vox").exists());
    }

    #[test]
    fn set_archived_persists_flag_and_defaults_false_on_legacy_json() {
        let dir = tempfile::tempdir().unwrap();
        let store = ProjectCapsuleStore::for_workspace_root(dir.path());
        let saved = store.save(&sample("beta")).unwrap();
        assert!(!store.load("beta").unwrap().archived);

        let archived = store.set_archived("beta", true).unwrap();
        assert!(archived.archived);
        assert!(store.load("beta").unwrap().archived);

        let restored = store.set_archived("beta", false).unwrap();
        assert!(!restored.archived);

        let legacy = serde_json::json!({
            "project_id": "proj-legacy",
            "slug": "legacy",
            "display_name": "Legacy",
            "priority_tier": "foreground_interactive",
            "repo_bindings": [],
            "scoped_instructions": "",
            "pinned_kb_shards": [],
            "protected_bookmarks": ["main"],
            "created_at_ms": 1
        });
        std::fs::write(saved.with_file_name("legacy.json"), legacy.to_string()).unwrap();
        assert!(!store.load("legacy").unwrap().archived);
    }

    #[test]
    fn validate_capsule_repo_root_accepts_git_and_jj_and_rejects_unsafe_paths() {
        let tmp = tempfile::tempdir().unwrap();
        let fake_home = tmp.path().join("home");
        let git_repo = fake_home.join("dev").join("git-repo");
        let jj_repo = fake_home.join("dev").join("jj-repo");
        let plain_dir = fake_home.join("dev").join("plain");
        let ssh_dir = fake_home.join(".ssh");
        let vox_home = tmp.path().join("vox-home");
        let vox_secrets = vox_home.join("secrets").join("repo");

        std::fs::create_dir_all(git_repo.join(".git")).unwrap();
        std::fs::create_dir_all(jj_repo.join(".jj")).unwrap();
        std::fs::create_dir_all(&plain_dir).unwrap();
        std::fs::create_dir_all(ssh_dir.join(".git")).unwrap();
        std::fs::create_dir_all(vox_secrets.join(".git")).unwrap();

        let homes = [fake_home.clone()];

        // Valid .git and .jj repos pass and return canonical paths.
        assert_eq!(
            validate_capsule_repo_root_with_env(&git_repo, &homes, Some(&vox_home)).unwrap(),
            std::fs::canonicalize(&git_repo).unwrap()
        );
        assert_eq!(
            validate_capsule_repo_root_with_env(&jj_repo, &homes, Some(&vox_home)).unwrap(),
            std::fs::canonicalize(&jj_repo).unwrap()
        );
        // Public wrapper succeeds on real temp repos.
        assert!(validate_capsule_repo_root(&git_repo).is_ok());
        assert!(validate_capsule_repo_root(&jj_repo).is_ok());

        // Non-repo directory rejected.
        assert!(validate_capsule_repo_root_with_env(&plain_dir, &homes, Some(&vox_home)).is_err());
        assert!(validate_capsule_repo_root(&plain_dir).is_err());

        // Empty path rejected.
        assert!(validate_capsule_repo_root(Path::new("")).is_err());

        // Home root itself rejected even if it contains .git.
        std::fs::create_dir_all(fake_home.join(".git")).unwrap();
        assert!(validate_capsule_repo_root_with_env(&fake_home, &homes, Some(&vox_home)).is_err());

        // Sensitive dot-dir and VOX_HOME/secrets rejected.
        assert!(validate_capsule_repo_root_with_env(&ssh_dir, &homes, Some(&vox_home)).is_err());
        assert!(
            validate_capsule_repo_root_with_env(&vox_secrets, &homes, Some(&vox_home)).is_err()
        );

        // /etc rejected on Unix systems where it exists.
        if Path::new("/etc").is_dir() {
            assert!(validate_capsule_repo_root(Path::new("/etc")).is_err());
        }
        // Windows system prefix helper check works on all platforms.
        assert!(is_system_dir(Path::new(r"C:\Windows")));
        assert!(is_system_dir(Path::new(r"C:\System32\drivers")));
    }
}
