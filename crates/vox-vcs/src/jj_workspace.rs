//! Bounded snapshotting, triple identity, lock-free read-only queries,
//! keyed multi-workspace provisioning, stale recovery, and Bookmark Firewall
//! enforcement for [`JjBackend`] (`JJ-02..06`, `DDD-P2..P5`).
//!
//! Explicitly authorized under `docs/src/architecture/layers.toml` `jj-lib-confined`.

use crate::backend::VcsError;
use crate::ignore_rules::build_ignore_patterns;
use crate::jj_backend::{JjBackend, JjState, op_hex_to_change_id};
use crate::types::{
    BookmarkFirewallPolicy, Change, Conflict, JjChangeId, JjCommitId, JjOperationId,
    JjRevisionMeta, PromotionGateProof, SnapshotPolicy, WorkspaceFreshnessStatus,
};
use crate::workspace_key::WorkspaceKey;
use futures::TryStreamExt;
use jj_lib::conflicts::{MaterializedTreeValue, materialize_tree_value};
use jj_lib::default_backend_factories::{
    default_backend_factories, default_working_copy_factories, default_working_copy_factory,
};
use jj_lib::gitignore::GitIgnoreFile;
use jj_lib::matchers::{EverythingMatcher, NothingMatcher};
use jj_lib::object_id::ObjectId;
use jj_lib::op_store::RefTarget;
use jj_lib::op_walk;
use jj_lib::ref_name::{RefName, WorkspaceName, WorkspaceNameBuf};
use jj_lib::repo::Repo;
use jj_lib::repo_path::RepoPath;
use jj_lib::working_copy::SnapshotOptions;
use jj_lib::workspace::{
    DefaultWorkspaceLoaderFactory, WorkingCopyFreshness, Workspace, WorkspaceLoaderFactory,
    create_and_check_out_recovery_commit,
};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;

pub(crate) fn revision_meta(
    repo: &jj_lib::repo::ReadonlyRepo,
    commit: &jj_lib::commit::Commit,
) -> JjRevisionMeta {
    JjRevisionMeta {
        change_id: JjChangeId(commit.change_id().reverse_hex()),
        commit_id: JjCommitId(commit.id().hex()),
        op_id: JjOperationId(repo.op_id().hex()),
    }
}

fn build_base_ignores(
    root: &Path,
    policy: &SnapshotPolicy,
) -> Result<Arc<GitIgnoreFile>, VcsError> {
    let patterns = build_ignore_patterns(root, policy);
    let mut joined = patterns.join("\n");
    if !joined.is_empty() {
        joined.push('\n');
    }
    let synthetic = root.join(".vox_snapshot_ignores");
    GitIgnoreFile::empty()
        .chain(RepoPath::root(), &synthetic, joined.as_bytes())
        .map_err(|e| VcsError::Unavailable(format!("jj ignore rules: {e}")))
}

impl JjBackend {
    /// Open an existing named workspace (e.g. `ws-<proj>-<repo>-<slot>`), verifying its name matches `ws_name`.
    pub async fn open_named_workspace(root: &Path, ws_name: &str) -> Result<Self, VcsError> {
        let settings = Self::bot_settings()?;
        let store_factories = default_backend_factories();
        let wc_factories = default_working_copy_factories();
        let workspace = DefaultWorkspaceLoaderFactory
            .create(root)
            .and_then(|loader| loader.load(&settings, &store_factories, &wc_factories))
            .map_err(|e| VcsError::Unavailable(format!("jj open_named_workspace: {e}")))?;
        let actual = workspace.workspace_name().as_str();
        if actual != ws_name {
            return Err(VcsError::Unavailable(format!(
                "jj open_named_workspace: expected '{ws_name}', found '{actual}'"
            )));
        }
        let repo = workspace
            .load_at_head()
            .await
            .map_err(|e| VcsError::Unavailable(format!("jj load_at_head: {e}")))?;
        Ok(Self {
            state: tokio::sync::Mutex::new(JjState {
                workspace,
                repo,
                commits: HashMap::new(),
            }),
            settings,
        })
    }

    /// Return true triple identity (`JjChangeId`, `JjCommitId`, `JjOperationId`)
    /// for this workspace's current working-copy commit without mutating the WC.
    pub async fn current_revision(&self) -> Result<JjRevisionMeta, VcsError> {
        let st = self.state.lock().await;
        let ws_name = st.workspace.workspace_name().to_owned();
        let repo = st
            .workspace
            .repo_loader()
            .load_at_head(Some(&ws_name))
            .await
            .map_err(|e| VcsError::Unavailable(format!("jj load_at_head: {e}")))?;
        let commit_id = repo
            .view()
            .get_wc_commit_id(&ws_name)
            .cloned()
            .ok_or_else(|| VcsError::Unavailable("jj current_revision: no wc commit".into()))?;
        let commit = repo
            .store()
            .get_commit(&commit_id)
            .map_err(|e| VcsError::Unavailable(format!("jj get_commit: {e}")))?;
        Ok(revision_meta(&repo, &commit))
    }

    /// Snapshot working copy with bounded ignore rules and max file size (`DDD-P2`).
    /// When `amend` is true, rewrites the current working-copy commit preserving its
    /// `JjChangeId` (`DDD-P4`).
    pub async fn snapshot_with_policy(
        &mut self,
        label: Option<&str>,
        amend: bool,
        policy: &SnapshotPolicy,
    ) -> Result<JjRevisionMeta, VcsError> {
        let mut st = self.state.lock().await;
        let ws_name = st.workspace.workspace_name().to_owned();
        let ws_root = st.workspace.workspace_root().to_path_buf();
        let base_ignores = build_base_ignores(&ws_root, policy)?;

        let new_tree = {
            let cur_op = st.repo.op_id().clone();
            let mut locked = st
                .workspace
                .start_working_copy_mutation()
                .await
                .map_err(|e| VcsError::Unavailable(format!("jj wc lock: {e}")))?;
            let options = SnapshotOptions {
                base_ignores,
                progress: None,
                start_tracking_matcher: &EverythingMatcher,
                // Must be NothingMatcher so base_ignores and max_new_file_size are enforced.
                force_tracking_matcher: &NothingMatcher,
                max_new_file_size: policy.max_new_file_size_bytes,
            };
            let (tree, _stats) = locked
                .locked_wc()
                .snapshot(&options)
                .await
                .map_err(|e| VcsError::Unavailable(format!("jj wc snapshot: {e}")))?;
            locked
                .finish(cur_op)
                .await
                .map_err(|e| VcsError::Unavailable(format!("jj wc finish: {e}")))?;
            tree
        };

        let cur_id = st
            .repo
            .view()
            .get_wc_commit_id(&ws_name)
            .cloned()
            .ok_or_else(|| VcsError::Unavailable("jj snapshot_with_policy: no wc commit".into()))?;
        let mut tx = st.repo.start_transaction();
        tx.set_workspace_name(&ws_name);

        let commit = if amend {
            let old = st
                .repo
                .store()
                .get_commit(&cur_id)
                .map_err(|e| VcsError::Unavailable(format!("jj get_commit: {e}")))?;
            let mut builder = tx.repo_mut().rewrite_commit(&old).await.set_tree(new_tree);
            if let Some(desc) = label {
                builder = builder.set_description(desc);
            }
            let rewritten = builder
                .write()
                .await
                .map_err(|e| VcsError::Unavailable(format!("jj rewrite_commit: {e}")))?;
            tx.repo_mut()
                .rebase_descendants()
                .await
                .map_err(|e| VcsError::Unavailable(format!("jj rebase_descendants: {e}")))?;
            rewritten
        } else {
            tx.repo_mut()
                .new_commit(vec![cur_id], new_tree)
                .set_description(label.unwrap_or(""))
                .write()
                .await
                .map_err(|e| VcsError::Unavailable(format!("jj new_commit: {e}")))?
        };

        let commit_id = commit.id().clone();
        tx.repo_mut()
            .set_wc_commit(ws_name.clone(), commit_id.clone())
            .map_err(|e| VcsError::Unavailable(format!("jj set_wc_commit: {e}")))?;
        let new_repo = tx
            .commit(label.unwrap_or("snapshot"))
            .await
            .map_err(|e| VcsError::Unavailable(format!("jj tx.commit: {e}")))?;
        let locked = st
            .workspace
            .start_working_copy_mutation()
            .await
            .map_err(|e| VcsError::Unavailable(format!("jj wc relock: {e}")))?;
        locked
            .finish(new_repo.op_id().clone())
            .await
            .map_err(|e| VcsError::Unavailable(format!("jj wc refinish: {e}")))?;

        let meta = revision_meta(&new_repo, &commit);
        let legacy_id = op_hex_to_change_id(&new_repo.op_id().hex());
        st.commits.insert(legacy_id, commit_id);
        st.repo = new_repo;
        Ok(meta)
    }

    /// Lock-free read-only change/op listing (`--ignore-working-copy` equivalent, `DDD-P3`).
    pub async fn load_readonly_changes(&self) -> Result<Vec<Change>, VcsError> {
        let st = self.state.lock().await;
        let ws_name = st.workspace.workspace_name().to_owned();
        let repo = st
            .workspace
            .repo_loader()
            .load_at_head(Some(&ws_name))
            .await
            .map_err(|e| VcsError::Unavailable(format!("jj readonly load_at_head: {e}")))?;
        let ops: Vec<jj_lib::operation::Operation> =
            op_walk::walk_ancestors(&[repo.operation().clone()])
                .try_collect()
                .await
                .map_err(|e| VcsError::Unavailable(format!("jj readonly op_walk: {e}")))?;
        Ok(ops
            .into_iter()
            .map(|op| {
                let desc = op.metadata().description.clone();
                Change {
                    id: op_hex_to_change_id(&op.id().hex()),
                    label: if desc.is_empty() { None } else { Some(desc) },
                    changed_paths: Vec::new(),
                }
            })
            .collect())
    }

    /// Lock-free read-only conflict inspection (`--ignore-working-copy` equivalent, `DDD-P3`).
    pub async fn load_readonly_conflicts(&self) -> Result<Vec<Conflict>, VcsError> {
        let st = self.state.lock().await;
        let ws_name = st.workspace.workspace_name().to_owned();
        let repo = st
            .workspace
            .repo_loader()
            .load_at_head(Some(&ws_name))
            .await
            .map_err(|e| VcsError::Unavailable(format!("jj readonly load_at_head: {e}")))?;
        let store = repo.store();
        let wc_commit_id = repo
            .view()
            .get_wc_commit_id(&ws_name)
            .cloned()
            .ok_or_else(|| VcsError::Unavailable("jj readonly conflicts: no wc commit".into()))?;
        let wc_commit = store
            .get_commit(&wc_commit_id)
            .map_err(|e| VcsError::Unavailable(format!("jj get_commit: {e}")))?;
        let tree = wc_commit.tree();
        let labels = tree.labels().clone();
        let mut out = Vec::new();
        let mut stream = tree.conflicts();
        while let Some((path, value)) = futures::StreamExt::next(&mut stream).await {
            let value =
                value.map_err(|e| VcsError::Unavailable(format!("jj conflict value: {e}")))?;
            let mat = materialize_tree_value(store, &path, value, &labels)
                .await
                .map_err(|e| VcsError::Unavailable(format!("jj materialize: {e}")))?;
            if let MaterializedTreeValue::FileConflict(file) = mat {
                let sides = file
                    .contents
                    .iter()
                    .map(|b| String::from_utf8_lossy(b).into_owned())
                    .collect();
                out.push(Conflict {
                    path: PathBuf::from(path.as_internal_file_string()),
                    sides,
                });
            }
        }
        Ok(out)
    }

    /// Provision an isolated workspace sharing this repository's object store (`JJ-05`).
    pub async fn add_workspace(
        &mut self,
        key: &WorkspaceKey,
        target_dir: &Path,
    ) -> Result<JjRevisionMeta, VcsError> {
        key.validate()?;
        let mut st = self.state.lock().await;
        let ws_name: WorkspaceNameBuf = WorkspaceName::new(&key.jj_workspace_name()).to_owned();
        let op_ws = st.workspace.workspace_name().to_owned();
        st.repo = st
            .repo
            .reload_at_head(Some(&op_ws))
            .await
            .map_err(|e| VcsError::Unavailable(format!("jj add_workspace reload: {e}")))?;
        let base_commit_opt = st
            .repo
            .view()
            .get_wc_commit_id(&op_ws)
            .cloned()
            .and_then(|id| st.repo.store().get_commit(&id).ok());
        let repo_path = st.workspace.repo_path().to_path_buf();
        let wc_factory = default_working_copy_factory();
        let (mut new_ws, new_repo) = Workspace::init_workspace_with_existing_repo(
            target_dir,
            &repo_path,
            &st.repo,
            wc_factory.as_ref(),
            ws_name.clone(),
            Some(&op_ws),
        )
        .await
        .map_err(|e| VcsError::Unavailable(format!("jj add_workspace: {e}")))?;
        let (final_repo, commit) = if let Some(base_commit) = base_commit_opt {
            let mut tx = new_repo.start_transaction();
            tx.set_workspace_name(&op_ws);
            let wc_commit = tx
                .repo_mut()
                .new_commit(vec![base_commit.id().clone()], base_commit.tree())
                .write()
                .await
                .map_err(|e| VcsError::Unavailable(format!("jj add_workspace new_commit: {e}")))?;
            tx.repo_mut()
                .set_wc_commit(ws_name.clone(), wc_commit.id().clone())
                .map_err(|e| VcsError::Unavailable(format!("jj add_workspace set_wc: {e}")))?;
            let committed_repo = tx
                .commit(format!("add workspace {}", ws_name.as_symbol()))
                .await
                .map_err(|e| VcsError::Unavailable(format!("jj add_workspace commit: {e}")))?;
            if let Err(e) = new_ws
                .check_out(committed_repo.op_id().clone(), None, &wc_commit)
                .await
            {
                let mut cleanup = committed_repo.start_transaction();
                if cleanup.repo_mut().remove_workspace(&ws_name).await.is_ok()
                    && let Ok(cleaned) = cleanup
                        .commit(format!("rollback workspace {}", ws_name.as_symbol()))
                        .await
                {
                    st.repo = cleaned;
                }
                return Err(VcsError::Unavailable(format!(
                    "jj add_workspace check_out: {e}"
                )));
            }
            (committed_repo, wc_commit)
        } else {
            let commit_id = new_repo
                .view()
                .get_wc_commit_id(&ws_name)
                .cloned()
                .ok_or_else(|| {
                    VcsError::Unavailable("jj add_workspace: missing wc commit".into())
                })?;
            let commit = new_repo
                .store()
                .get_commit(&commit_id)
                .map_err(|e| VcsError::Unavailable(format!("jj get_commit: {e}")))?;
            (new_repo, commit)
        };
        let meta = revision_meta(&final_repo, &commit);
        drop(new_ws);
        st.repo = final_repo;
        Ok(meta)
    }

    /// List all workspace names registered in the repo view.
    pub async fn list_workspaces(&self) -> Result<Vec<String>, VcsError> {
        let st = self.state.lock().await;
        let repo = st
            .workspace
            .repo_loader()
            .load_at_head(Some(st.workspace.workspace_name()))
            .await
            .map_err(|e| VcsError::Unavailable(format!("jj list_workspaces: {e}")))?;
        Ok(repo
            .view()
            .wc_commit_ids()
            .keys()
            .map(|n| n.as_str().to_owned())
            .collect())
    }

    /// Forget a keyed workspace from the repository view (`JJ-05`).
    pub async fn forget_workspace(&mut self, key: &WorkspaceKey) -> Result<(), VcsError> {
        key.validate()?;
        let mut st = self.state.lock().await;
        let ws_name = st.workspace.workspace_name().to_owned();
        st.repo = st
            .repo
            .reload_at_head(Some(&ws_name))
            .await
            .map_err(|e| VcsError::Unavailable(format!("jj forget_workspace reload: {e}")))?;
        let target = WorkspaceName::new(&key.jj_workspace_name()).to_owned();
        let mut tx = st.repo.start_transaction();
        tx.repo_mut()
            .remove_workspace(&target)
            .await
            .map_err(|e| VcsError::Unavailable(format!("jj forget_workspace: {e}")))?;
        let new_repo = tx
            .commit(format!("forget workspace {}", target.as_symbol()))
            .await
            .map_err(|e| VcsError::Unavailable(format!("jj forget_workspace commit: {e}")))?;
        st.repo = new_repo;
        Ok(())
    }

    /// Check whether this workspace is stale relative to the repo head (`DDD-P5`).
    pub async fn check_freshness(&mut self) -> Result<WorkspaceFreshnessStatus, VcsError> {
        let mut st = self.state.lock().await;
        let ws_name = st.workspace.workspace_name().to_owned();
        let repo = st
            .workspace
            .repo_loader()
            .load_at_head(Some(&ws_name))
            .await
            .map_err(|e| VcsError::Unavailable(format!("jj check_freshness load: {e}")))?;
        let wc_id = repo
            .view()
            .get_wc_commit_id(&ws_name)
            .cloned()
            .ok_or_else(|| VcsError::Unavailable("jj check_freshness: no wc commit".into()))?;
        let wc_commit = repo
            .store()
            .get_commit(&wc_id)
            .map_err(|e| VcsError::Unavailable(format!("jj get_commit: {e}")))?;
        let mut locked = st
            .workspace
            .start_working_copy_mutation()
            .await
            .map_err(|e| VcsError::Unavailable(format!("jj check_freshness lock: {e}")))?;
        let freshness = WorkingCopyFreshness::check_stale(locked.locked_wc(), &wc_commit, &repo)
            .await
            .map_err(|e| VcsError::Unavailable(format!("jj check_stale: {e}")))?;
        let status = match freshness {
            WorkingCopyFreshness::Fresh => WorkspaceFreshnessStatus::Fresh,
            WorkingCopyFreshness::Updated(op) => {
                locked.finish(op.id().clone()).await.map_err(|e| {
                    VcsError::Unavailable(format!("jj check_freshness finish: {e}"))
                })?;
                WorkspaceFreshnessStatus::Updated
            }
            WorkingCopyFreshness::WorkingCopyStale => WorkspaceFreshnessStatus::Stale,
            WorkingCopyFreshness::SiblingOperation => WorkspaceFreshnessStatus::SiblingOperation,
        };
        st.repo = repo;
        Ok(status)
    }

    /// Update a stale workspace cleanly, only creating a recovery commit when
    /// `WorkingCopyFreshness::WorkingCopyStale` is reported (`DDD-P5`, `CR-07`).
    pub async fn update_stale(&mut self) -> Result<WorkspaceFreshnessStatus, VcsError> {
        let mut st = self.state.lock().await;
        let ws_name = st.workspace.workspace_name().to_owned();
        let repo = st
            .workspace
            .repo_loader()
            .load_at_head(Some(&ws_name))
            .await
            .map_err(|e| VcsError::Unavailable(format!("jj update_stale load: {e}")))?;
        let wc_id = repo
            .view()
            .get_wc_commit_id(&ws_name)
            .cloned()
            .ok_or_else(|| VcsError::Unavailable("jj update_stale: no wc commit".into()))?;
        let wc_commit = repo
            .store()
            .get_commit(&wc_id)
            .map_err(|e| VcsError::Unavailable(format!("jj update_stale get_commit: {e}")))?;
        let mut locked = st
            .workspace
            .start_working_copy_mutation()
            .await
            .map_err(|e| VcsError::Unavailable(format!("jj update_stale lock: {e}")))?;
        let freshness = WorkingCopyFreshness::check_stale(locked.locked_wc(), &wc_commit, &repo)
            .await
            .map_err(|e| VcsError::Unavailable(format!("jj update_stale check_stale: {e}")))?;
        match freshness {
            WorkingCopyFreshness::Fresh => {
                st.repo = repo;
                Ok(WorkspaceFreshnessStatus::Fresh)
            }
            WorkingCopyFreshness::Updated(op) => {
                locked
                    .finish(op.id().clone())
                    .await
                    .map_err(|e| VcsError::Unavailable(format!("jj update_stale finish: {e}")))?;
                st.repo = repo;
                Ok(WorkspaceFreshnessStatus::Updated)
            }
            WorkingCopyFreshness::SiblingOperation => {
                locked
                    .finish(repo.op_id().clone())
                    .await
                    .map_err(|e| VcsError::Unavailable(format!("jj update_stale finish: {e}")))?;
                st.repo = repo;
                Ok(WorkspaceFreshnessStatus::Updated)
            }
            WorkingCopyFreshness::WorkingCopyStale => {
                let (new_repo, _recovery) = create_and_check_out_recovery_commit(
                    locked.locked_wc(),
                    &repo,
                    ws_name,
                    "vox stale-workspace recovery commit",
                )
                .await
                .map_err(|e| VcsError::Unavailable(format!("jj update_stale recover: {e}")))?;
                locked
                    .finish(new_repo.op_id().clone())
                    .await
                    .map_err(|e| VcsError::Unavailable(format!("jj update_stale finish: {e}")))?;
                st.repo = new_repo;
                Ok(WorkspaceFreshnessStatus::Updated)
            }
        }
    }

    /// Advance a named bookmark only when `BookmarkFirewallPolicy`, `PromotionGateProof`,
    /// and target-commit conflict checks all pass (`WR-01`).
    pub async fn promote_bookmark(
        &mut self,
        bookmark: &str,
        rev: &JjRevisionMeta,
        policy: &BookmarkFirewallPolicy,
        proof: &PromotionGateProof,
    ) -> Result<JjOperationId, VcsError> {
        let trimmed = bookmark.trim();
        if trimmed.is_empty()
            || trimmed != bookmark
            || bookmark
                .chars()
                .any(|c| c.is_control() || c.is_whitespace())
        {
            return Err(VcsError::Unavailable(format!(
                "BOOKMARK_FIREWALL: invalid bookmark name '{bookmark}'"
            )));
        }
        policy
            .validate_promotion(bookmark, proof)
            .map_err(VcsError::Unavailable)?;
        if proof.commit_id != rev.commit_id {
            return Err(VcsError::Unavailable(format!(
                "BOOKMARK_FIREWALL: proof commit_id {} does not match revision commit_id {}",
                proof.commit_id.0, rev.commit_id.0
            )));
        }
        let commit_id =
            jj_lib::backend::CommitId::try_from_hex(&rev.commit_id.0).ok_or_else(|| {
                VcsError::Unavailable(format!("invalid commit hex: {}", rev.commit_id.0))
            })?;
        let mut st = self.state.lock().await;
        let ws_name = st.workspace.workspace_name().to_owned();
        st.repo = st
            .repo
            .reload_at_head(Some(&ws_name))
            .await
            .map_err(|e| VcsError::Unavailable(format!("jj promote_bookmark reload: {e}")))?;
        let target_commit =
            st.repo.store().get_commit(&commit_id).map_err(|e| {
                VcsError::Unavailable(format!("jj promote_bookmark get_commit: {e}"))
            })?;
        if target_commit.has_conflict() {
            return Err(VcsError::Unavailable(format!(
                "BOOKMARK_FIREWALL: refusing to move '{bookmark}' to conflicted commit {}",
                rev.commit_id.0
            )));
        }
        let mut tx = st.repo.start_transaction();
        tx.repo_mut()
            .set_local_bookmark_target(RefName::new(bookmark), RefTarget::normal(commit_id));
        let new_repo = tx
            .commit(format!("promote bookmark {bookmark}"))
            .await
            .map_err(|e| VcsError::Unavailable(format!("jj promote_bookmark commit: {e}")))?;
        let op_id = JjOperationId(new_repo.op_id().hex());
        st.repo = new_repo;
        Ok(op_id)
    }
}
