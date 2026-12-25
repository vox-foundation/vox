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

    fn manifest_path(&self, slug: &str) -> Result<PathBuf, String> {
        validate_slug(slug)?;
        Ok(self.projects_dir.join(format!("{slug}.json")))
    }

    /// Atomically persist a capsule manifest (write temp file + rename).
    pub fn save(&self, record: &CapsuleManifestRecord) -> Result<PathBuf, String> {
        let target = self.manifest_path(&record.slug)?;
        std::fs::create_dir_all(&self.projects_dir)
            .map_err(|e| format!("create projects dir: {e}"))?;
        let tmp =
            self.projects_dir
                .join(format!(".{}.json.tmp.{}", record.slug, std::process::id()));
        let bytes =
            serde_json::to_vec_pretty(record).map_err(|e| format!("serialize capsule: {e}"))?;
        std::fs::write(&tmp, bytes).map_err(|e| format!("write temp capsule: {e}"))?;
        std::fs::rename(&tmp, &target).map_err(|e| format!("rename capsule: {e}"))?;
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
            let raw = std::fs::read_to_string(&path).map_err(|e| format!("read capsule: {e}"))?;
            let rec: CapsuleManifestRecord =
                serde_json::from_str(&raw).map_err(|e| format!("parse capsule: {e}"))?;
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
}
