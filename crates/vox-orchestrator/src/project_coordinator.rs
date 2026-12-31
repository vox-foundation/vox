//! Multi-repo Project Capsule coordinator (`CAPSULE-03`, `CDX-04`).
//!
//! Owns the explicit conversions between `vox_repository::CapsuleManifestRecord`
//! (persistence DTO) and `vox_orchestrator_types::ProjectCapsuleV1` (validated
//! domain contract), and composes:
//! - `ProjectCapsuleStore` + `EphemeralEnvAllocator` (`vox-repository`)
//! - `CrossTabIntentRegistry` + `SingleFlightDedupBus` (`vox-orchestrator-queue`)
//! - Per-workspace `JjActorHandle` pool (`vox-vcs`, `#[cfg(feature = "jj")]`)

#[cfg(feature = "jj")]
use std::collections::HashMap;
use std::future::Future;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use vox_orchestrator_queue::dedup_bus::{SingleFlightDedupBus, WorkDedupKey};
use vox_orchestrator_queue::intent_registry::{
    CrossTabIntentRegistry, IntentKey, LeaseAcquireOutcome, QueueIntentScope,
};
use vox_orchestrator_types::project_capsule::{
    AgentSourceKind, CapsuleRepoMode, ProjectCapsuleV1, ProjectId, ProjectPriorityTier,
    ProjectRepoBinding, validate_project_slug,
};
use vox_repository::{
    CapsuleManifestRecord, EphemeralEnvAllocator, EphemeralSlotKey, ProjectCapsuleStore,
    RepoBindingRecord, RepoContextAssets, SlotLease, discover_repo_context_files,
};

/// Typed conversion/validation error at the capsule manifest boundary.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum CapsuleConversionError {
    #[error("invalid project_id: {0}")]
    InvalidProjectId(String),
    #[error("invalid slug: {0}")]
    InvalidSlug(String),
    #[error("unknown priority_tier: '{0}'")]
    UnknownPriorityTier(String),
    #[error("unknown access_mode: '{0}'")]
    UnknownAccessMode(String),
    #[error("empty repository_id in repo binding")]
    EmptyRepositoryId,
    #[error("empty integration_bookmark for repository '{0}'")]
    EmptyBookmark(String),
    #[error("empty repo root_path for repository '{0}'")]
    EmptyRootPath(String),
    #[error("duplicate repository_id '{0}' in capsule")]
    DuplicateRepositoryId(String),
    #[error("scoped_instructions exceeds maximum length (65536 bytes)")]
    InstructionsTooLarge,
}

fn priority_tier_to_str(tier: ProjectPriorityTier) -> &'static str {
    match tier {
        ProjectPriorityTier::ForegroundInteractive => "foreground_interactive",
        ProjectPriorityTier::ActiveBackground => "active_background",
        ProjectPriorityTier::ScheduledBatch => "scheduled_batch",
    }
}

fn parse_priority_tier(raw: &str) -> Result<ProjectPriorityTier, CapsuleConversionError> {
    match raw {
        "foreground_interactive" => Ok(ProjectPriorityTier::ForegroundInteractive),
        "active_background" => Ok(ProjectPriorityTier::ActiveBackground),
        "scheduled_batch" => Ok(ProjectPriorityTier::ScheduledBatch),
        other => Err(CapsuleConversionError::UnknownPriorityTier(
            other.to_owned(),
        )),
    }
}

fn access_mode_to_str(mode: CapsuleRepoMode) -> &'static str {
    match mode {
        CapsuleRepoMode::ReadOnly => "read_only",
        CapsuleRepoMode::WorkspaceIsolated => "workspace_isolated",
    }
}

fn parse_access_mode(raw: &str) -> Result<CapsuleRepoMode, CapsuleConversionError> {
    match raw {
        "read_only" => Ok(CapsuleRepoMode::ReadOnly),
        "workspace_isolated" => Ok(CapsuleRepoMode::WorkspaceIsolated),
        other => Err(CapsuleConversionError::UnknownAccessMode(other.to_owned())),
    }
}

/// Explicit infallible conversion from validated domain capsule to persistence record.
#[must_use]
pub fn capsule_to_record(capsule: &ProjectCapsuleV1) -> CapsuleManifestRecord {
    CapsuleManifestRecord {
        project_id: capsule.project_id.0.clone(),
        slug: capsule.slug.clone(),
        display_name: capsule.display_name.clone(),
        priority_tier: priority_tier_to_str(capsule.priority_tier).to_owned(),
        repo_bindings: capsule
            .repo_bindings
            .iter()
            .map(|b| RepoBindingRecord {
                repository_id: b.repository_id.clone(),
                root_path: b.root_path.clone(),
                access_mode: access_mode_to_str(b.access_mode).to_owned(),
                integration_bookmark: b.integration_bookmark.clone(),
                verification_cmd: b.verification_cmd.clone(),
            })
            .collect(),
        scoped_instructions: capsule.scoped_instructions.clone(),
        pinned_kb_shards: capsule.pinned_kb_shards.clone(),
        protected_bookmarks: capsule.protected_bookmarks.clone(),
        created_at_ms: capsule.created_at_ms,
        archived: capsule.archived,
    }
}

/// Explicit fallible conversion from persistence record to validated domain capsule.
/// Fails closed on traversal slugs, empty bookmarks/paths, or unknown enum labels.
pub fn capsule_from_record(
    record: CapsuleManifestRecord,
) -> Result<ProjectCapsuleV1, CapsuleConversionError> {
    let project_id =
        ProjectId::new(record.project_id).map_err(CapsuleConversionError::InvalidProjectId)?;
    validate_project_slug(&record.slug).map_err(CapsuleConversionError::InvalidSlug)?;
    let priority_tier = parse_priority_tier(&record.priority_tier)?;
    if record.scoped_instructions.len() > 65_536 {
        return Err(CapsuleConversionError::InstructionsTooLarge);
    }

    let mut seen_repos = std::collections::HashSet::with_capacity(record.repo_bindings.len());
    let mut repo_bindings = Vec::with_capacity(record.repo_bindings.len());
    for b in record.repo_bindings {
        if b.repository_id.trim().is_empty() {
            return Err(CapsuleConversionError::EmptyRepositoryId);
        }
        if !seen_repos.insert(b.repository_id.clone()) {
            return Err(CapsuleConversionError::DuplicateRepositoryId(
                b.repository_id,
            ));
        }
        if b.root_path.as_os_str().is_empty() {
            return Err(CapsuleConversionError::EmptyRootPath(b.repository_id));
        }
        if b.integration_bookmark.trim().is_empty() {
            return Err(CapsuleConversionError::EmptyBookmark(b.repository_id));
        }
        let access_mode = parse_access_mode(&b.access_mode)?;
        repo_bindings.push(ProjectRepoBinding {
            repository_id: b.repository_id,
            root_path: b.root_path,
            access_mode,
            integration_bookmark: b.integration_bookmark,
            verification_cmd: b.verification_cmd,
        });
    }

    let mut protected_bookmarks = record.protected_bookmarks;
    if !protected_bookmarks.iter().any(|b| b == "main") {
        protected_bookmarks.push("main".to_owned());
    }

    Ok(ProjectCapsuleV1 {
        project_id,
        slug: record.slug,
        display_name: record.display_name,
        priority_tier,
        repo_bindings,
        scoped_instructions: record.scoped_instructions,
        pinned_kb_shards: record.pinned_kb_shards,
        protected_bookmarks,
        created_at_ms: record.created_at_ms,
        archived: record.archived,
    })
}

/// Validate live filesystem repo bindings for a capsule before activation or execution.
///
/// Rejects capsules with empty `repo_bindings` and validates every binding root via
/// [`vox_repository::validate_capsule_repo_root`].
pub fn validate_live_capsule_bindings(capsule: &ProjectCapsuleV1) -> Result<Vec<PathBuf>, String> {
    if capsule.repo_bindings.is_empty() {
        return Err("capsule requires at least one repo binding".to_owned());
    }
    let mut canonical_roots = Vec::with_capacity(capsule.repo_bindings.len());
    for b in &capsule.repo_bindings {
        let canon = vox_repository::validate_capsule_repo_root(&b.root_path)
            .map_err(|e| format!("invalid repo binding '{}': {e}", b.repository_id))?;
        canonical_roots.push(canon);
    }
    Ok(canonical_roots)
}

/// Scoped KB shard descriptor derived from a repo's read-only `jj` revision view.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct ScopedKbShardRef {
    pub shard_id: String,
    pub project_id: String,
    pub repository_id: String,
    pub revision_digest: String,
    pub context_assets: Option<PathBuf>,
    pub skills_dir: Option<PathBuf>,
}

/// Coordinates 1..N repositories owned by active Project Tabs.
pub struct ProjectCoordinator {
    store: ProjectCapsuleStore,
    env_allocator: EphemeralEnvAllocator,
    intent_registry: Arc<CrossTabIntentRegistry>,
    dedup_bus: Arc<SingleFlightDedupBus>,
    #[cfg(feature = "jj")]
    handles: HashMap<(String, String, String), vox_vcs::JjActorHandle>,
}

impl ProjectCoordinator {
    /// Construct a coordinator rooted at `workspace_root`.
    #[must_use]
    pub fn new(workspace_root: &Path, base_port: u16, max_slots: usize, use_sccache: bool) -> Self {
        Self {
            store: ProjectCapsuleStore::for_workspace_root(workspace_root),
            env_allocator: EphemeralEnvAllocator::new(
                workspace_root.join(".vox").join("slots"),
                base_port,
                10,
                max_slots,
                use_sccache,
            ),
            intent_registry: Arc::new(CrossTabIntentRegistry::new()),
            dedup_bus: Arc::new(SingleFlightDedupBus::new()),
            #[cfg(feature = "jj")]
            handles: HashMap::new(),
        }
    }

    /// Persist a validated [`ProjectCapsuleV1`] atomically.
    pub fn upsert_capsule(&self, capsule: &ProjectCapsuleV1) -> Result<PathBuf, String> {
        let rec = capsule_to_record(capsule);
        self.store.save(&rec)
    }

    /// Load and strictly validate a [`ProjectCapsuleV1`] by slug.
    pub fn load_capsule(&self, slug: &str) -> Result<ProjectCapsuleV1, String> {
        let rec = self.store.load(slug)?;
        capsule_from_record(rec).map_err(|e| e.to_string())
    }

    /// List and strictly validate all persisted capsules.
    pub fn list_capsules(&self) -> Result<Vec<ProjectCapsuleV1>, String> {
        let records = self.store.list()?;
        records
            .into_iter()
            .map(|r| capsule_from_record(r).map_err(|e| e.to_string()))
            .collect()
    }

    /// Allocate (or return existing) ephemeral port/DB/target slot for `(project, repo, slot)`.
    pub fn allocate_slot(
        &mut self,
        project_slug: &str,
        repo_slug: &str,
        agent_slot: &str,
    ) -> Result<SlotLease, String> {
        self.env_allocator.allocate(EphemeralSlotKey {
            project_slug: project_slug.to_owned(),
            repo_slug: repo_slug.to_owned(),
            agent_slot: agent_slot.to_owned(),
        })
    }

    /// Release an ephemeral slot back to the pool.
    pub fn release_slot(
        &mut self,
        project_slug: &str,
        repo_slug: &str,
        agent_slot: &str,
    ) -> Option<SlotLease> {
        self.env_allocator.release(&EphemeralSlotKey {
            project_slug: project_slug.to_owned(),
            repo_slug: repo_slug.to_owned(),
            agent_slot: agent_slot.to_owned(),
        })
    }

    /// Acquire a cross-tab intent lease on a repository file, symbol, or contract.
    #[must_use]
    pub fn acquire_intent_lease(
        &self,
        repository_id: &str,
        scope_kind: QueueIntentScope,
        normalized_scope: &str,
        project_id: &ProjectId,
        agent_source: AgentSourceKind,
        jj_change_id: &str,
        now_ms: u64,
        ttl_ms: u64,
    ) -> LeaseAcquireOutcome {
        let src = match agent_source {
            AgentSourceKind::UiTab => "ui_tab",
            AgentSourceKind::Cli => "cli",
            AgentSourceKind::Mcp => "mcp",
            AgentSourceKind::Cron => "cron",
            AgentSourceKind::SubAgent => "sub_agent",
        };
        self.intent_registry.acquire(
            IntentKey {
                repository_id: repository_id.to_owned(),
                scope_kind,
                normalized_scope: normalized_scope.to_owned(),
            },
            project_id.0.clone(),
            src,
            jj_change_id,
            now_ms,
            ttl_ms,
        )
    }

    /// Execute an idempotent scan/build/analysis task once across concurrent tabs.
    pub async fn execute_deduped<F, Fut>(
        &self,
        repo_id: &str,
        jj_tree_id: &str,
        task_kind: &str,
        payload: &str,
        now_ms: u64,
        ttl_ms: u64,
        work: F,
    ) -> Result<Vec<u8>, String>
    where
        F: FnOnce() -> Fut,
        Fut: Future<Output = Result<Vec<u8>, String>>,
    {
        let key = WorkDedupKey::compute(repo_id, jj_tree_id, task_kind, payload);
        self.dedup_bus.execute_once(key, now_ms, ttl_ms, work).await
    }

    /// Shared handle to the underlying cross-tab single-flight dedup bus.
    #[must_use]
    pub fn dedup_bus(&self) -> Arc<SingleFlightDedupBus> {
        self.dedup_bus.clone()
    }

    /// Shared handle to the underlying cross-tab intent registry.
    #[must_use]
    pub fn intent_registry(&self) -> Arc<CrossTabIntentRegistry> {
        self.intent_registry.clone()
    }

    /// Register a live `JjActorHandle` for `(project_slug, repo_id, agent_slot)`.
    #[cfg(feature = "jj")]
    pub fn register_jj_handle(
        &mut self,
        project_slug: impl Into<String>,
        repo_id: impl Into<String>,
        agent_slot: impl Into<String>,
        handle: vox_vcs::JjActorHandle,
    ) {
        self.handles.insert(
            (project_slug.into(), repo_id.into(), agent_slot.into()),
            handle,
        );
    }

    /// Look up a registered `JjActorHandle`.
    #[cfg(feature = "jj")]
    #[must_use]
    pub fn jj_handle(
        &self,
        project_slug: &str,
        repo_id: &str,
        agent_slot: &str,
    ) -> Option<&vox_vcs::JjActorHandle> {
        self.handles.get(&(
            project_slug.to_owned(),
            repo_id.to_owned(),
            agent_slot.to_owned(),
        ))
    }

    /// Derive scoped KB shard descriptors for all repos in `capsule`, using
    /// read-only `readonly_changes()` (`--ignore-working-copy`) when a handle
    /// is registered so background indexing never races active writes.
    pub async fn sync_scoped_kb_shards(
        &self,
        capsule: &ProjectCapsuleV1,
    ) -> Result<Vec<ScopedKbShardRef>, String> {
        let mut out = Vec::with_capacity(capsule.repo_bindings.len());
        for binding in &capsule.repo_bindings {
            let assets: RepoContextAssets = discover_repo_context_files(&binding.root_path);
            #[cfg(feature = "jj")]
            let revision_digest = {
                let maybe_handle = self
                    .handles
                    .iter()
                    .filter(|((p, r, _), _)| p == &capsule.slug && r == &binding.repository_id)
                    .min_by_key(|((_, _, slot), _)| slot.as_str())
                    .map(|(_, h)| h);
                if let Some(handle) = maybe_handle {
                    let changes = handle
                        .readonly_changes()
                        .await
                        .map_err(|e| format!("readonly_changes({}): {e}", binding.repository_id))?;
                    let summary = format!(
                        "{}:{}",
                        changes.len(),
                        changes
                            .iter()
                            .map(|c| c.id.0.to_string())
                            .collect::<Vec<_>>()
                            .join(",")
                    );
                    vox_crypto::hex_encode(&vox_crypto::secure_hash(summary.as_bytes()))
                } else {
                    "unbound".to_owned()
                }
            };
            #[cfg(not(feature = "jj"))]
            let revision_digest = "no-jj".to_owned();

            out.push(ScopedKbShardRef {
                shard_id: format!(
                    "kb:{}:{}:{}",
                    capsule.project_id.0,
                    binding.repository_id,
                    &revision_digest[..revision_digest.len().min(12)]
                ),
                project_id: capsule.project_id.0.clone(),
                repository_id: binding.repository_id.clone(),
                revision_digest,
                context_assets: assets.agents_md,
                skills_dir: assets.skills_dir,
            });
        }
        Ok(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};

    fn sample_capsule(root_a: PathBuf, root_b: PathBuf) -> ProjectCapsuleV1 {
        ProjectCapsuleV1 {
            project_id: ProjectId::new("proj-alpha").unwrap(),
            slug: "alpha".into(),
            display_name: "Alpha Multi-Repo".into(),
            priority_tier: ProjectPriorityTier::ForegroundInteractive,
            repo_bindings: vec![
                ProjectRepoBinding {
                    repository_id: "backend".into(),
                    root_path: root_a,
                    access_mode: CapsuleRepoMode::WorkspaceIsolated,
                    integration_bookmark: "proj/alpha/integration".into(),
                    verification_cmd: Some("cargo test".into()),
                },
                ProjectRepoBinding {
                    repository_id: "frontend".into(),
                    root_path: root_b,
                    access_mode: CapsuleRepoMode::WorkspaceIsolated,
                    integration_bookmark: "proj/alpha/integration".into(),
                    verification_cmd: Some("pnpm test".into()),
                },
            ],
            scoped_instructions: "Keep API DTOs aligned.".into(),
            pinned_kb_shards: vec!["kb:alpha".into()],
            protected_bookmarks: vec!["main".into()],
            created_at_ms: 1234,
            archived: false,
        }
    }

    #[test]
    fn capsule_record_round_trip_and_invalid_inputs_fail_closed() {
        let dir = tempfile::tempdir().unwrap();
        let cap = sample_capsule(dir.path().join("a"), dir.path().join("b"));
        let rec = capsule_to_record(&cap);
        let back = capsule_from_record(rec.clone()).unwrap();
        assert_eq!(back, cap);

        // Traversal slug fails closed.
        let mut bad_slug = rec.clone();
        bad_slug.slug = "../escape".into();
        assert!(matches!(
            capsule_from_record(bad_slug),
            Err(CapsuleConversionError::InvalidSlug(_))
        ));

        // Empty bookmark fails closed.
        let mut bad_bm = rec.clone();
        bad_bm.repo_bindings[0].integration_bookmark = "  ".into();
        assert!(matches!(
            capsule_from_record(bad_bm),
            Err(CapsuleConversionError::EmptyBookmark(_))
        ));

        // Unknown priority tier fails closed.
        let mut bad_tier = rec;
        bad_tier.priority_tier = "turbo_invalid".into();
        assert!(matches!(
            capsule_from_record(bad_tier),
            Err(CapsuleConversionError::UnknownPriorityTier(_))
        ));
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn coordinator_dedupes_scans_and_assigns_disjoint_slots() {
        let dir = tempfile::tempdir().unwrap();
        let repo_a = dir.path().join("backend");
        let repo_b = dir.path().join("frontend");
        std::fs::create_dir_all(&repo_a).unwrap();
        std::fs::create_dir_all(&repo_b).unwrap();
        std::fs::write(repo_a.join("AGENTS.md"), "# backend").unwrap();

        let mut coord = ProjectCoordinator::new(dir.path(), 42_000, 4, true);
        let cap = sample_capsule(repo_a, repo_b);
        coord.upsert_capsule(&cap).unwrap();
        assert_eq!(coord.list_capsules().unwrap().len(), 1);

        let s1 = coord.allocate_slot("alpha", "backend", "s1").unwrap();
        let s2 = coord.allocate_slot("beta", "backend", "s2").unwrap();
        assert_ne!(s1.port_start, s2.port_start);
        assert_ne!(s1.db_path, s2.db_path);
        assert_ne!(s1.target_dir, s2.target_dir);

        let hits = Arc::new(AtomicUsize::new(0));
        let bus = coord.dedup_bus();
        let key = WorkDedupKey::compute("backend", "tree-1", "scan", "q");
        let mut tasks = Vec::new();
        for _ in 0..2 {
            let b = bus.clone();
            let h = hits.clone();
            let k = key.clone();
            tasks.push(tokio::spawn(async move {
                b.execute_once(k, 100, 5_000, || async {
                    h.fetch_add(1, Ordering::SeqCst);
                    tokio::task::yield_now().await;
                    Ok(b"ok".to_vec())
                })
                .await
                .unwrap()
            }));
        }
        for t in tasks {
            assert_eq!(t.await.unwrap(), b"ok".to_vec());
        }
        assert_eq!(hits.load(Ordering::SeqCst), 1);

        let shards = coord.sync_scoped_kb_shards(&cap).await.unwrap();
        assert_eq!(shards.len(), 2);
        assert!(shards[0].shard_id.starts_with("kb:proj-alpha:backend:"));
        assert!(shards[0].context_assets.is_some());
    }

    #[test]
    fn validate_live_capsule_bindings_enforces_non_empty_and_repo_markers() {
        let dir = tempfile::tempdir().unwrap();
        let git_repo = dir.path().join("git-repo");
        let jj_repo = dir.path().join("jj-repo");
        let plain_dir = dir.path().join("plain-dir");
        std::fs::create_dir_all(git_repo.join(".git")).unwrap();
        std::fs::create_dir_all(jj_repo.join(".jj")).unwrap();
        std::fs::create_dir_all(&plain_dir).unwrap();

        let mut empty = sample_capsule(git_repo.clone(), jj_repo.clone());
        empty.repo_bindings.clear();
        assert!(validate_live_capsule_bindings(&empty).is_err());

        let bad = sample_capsule(git_repo.clone(), plain_dir);
        assert!(validate_live_capsule_bindings(&bad).is_err());

        let mut valid = sample_capsule(git_repo.clone(), jj_repo.clone());
        valid.archived = true;
        let rec = capsule_to_record(&valid);
        assert!(rec.archived);
        assert!(capsule_from_record(rec).unwrap().archived);

        let roots = validate_live_capsule_bindings(&valid).unwrap();
        assert_eq!(roots.len(), 2);
        assert_eq!(roots[0], std::fs::canonicalize(&git_repo).unwrap());
        assert_eq!(roots[1], std::fs::canonicalize(&jj_repo).unwrap());
    }
}
