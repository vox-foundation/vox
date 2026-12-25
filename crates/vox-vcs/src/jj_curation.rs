//! Non-interactive curation (`rebase`, `split`, `squash`, `absorb`, `abandon`)
//! and transactional `op log` / `op restore` checkpoints for [`JjBackend`] (`JJ-07`, `DDD-P6`).
//!
//! Explicitly authorized under `docs/src/architecture/layers.toml` `jj-lib-confined`.

use crate::backend::VcsError;
use crate::jj_backend::JjBackend;
use crate::jj_workspace::revision_meta;
use crate::types::{CurationReport, JjOperationId, JjRevisionMeta, OpCheckpoint, ResolveStrategy};
use jj_lib::absorb::{AbsorbSource, absorb_hunks, split_hunks_to_trees};
use jj_lib::backend::CommitId;
use jj_lib::matchers::EverythingMatcher;
use jj_lib::merged_tree_builder::MergedTreeBuilder;
use jj_lib::object_id::ObjectId;
use jj_lib::op_store::OperationId;
use jj_lib::repo::Repo;
use jj_lib::repo_path::RepoPathBuf;
use jj_lib::revset::RevsetExpression;
use jj_lib::rewrite::rebase_commit;
use std::path::PathBuf;

impl JjBackend {
    /// Rebase `source_commit_hex` onto `dest_commit_hex`, materializing conflicts cleanly
    /// in `MergedTree` without aborting (`COORD-04`, `DDD-P6`).
    pub async fn rebase_onto(
        &mut self,
        source_commit_hex: &str,
        dest_commit_hex: &str,
    ) -> Result<CurationReport, VcsError> {
        let src_id = CommitId::try_from_hex(source_commit_hex).ok_or_else(|| {
            VcsError::Unavailable(format!("invalid source hex: {source_commit_hex}"))
        })?;
        let dst_id = CommitId::try_from_hex(dest_commit_hex)
            .ok_or_else(|| VcsError::Unavailable(format!("invalid dest hex: {dest_commit_hex}")))?;
        let mut st = self.state.lock().await;
        let ws_name = st.workspace.workspace_name().to_owned();
        st.repo = st
            .repo
            .reload_at_head(Some(&ws_name))
            .await
            .map_err(|e| VcsError::Unavailable(format!("jj rebase reload_at_head: {e}")))?;
        let old = st
            .repo
            .store()
            .get_commit(&src_id)
            .map_err(|e| VcsError::Unavailable(format!("jj rebase get source: {e}")))?;
        let mut tx = st.repo.start_transaction();
        tx.set_workspace_name(&ws_name);
        let rebased = rebase_commit(tx.repo_mut(), old, vec![dst_id])
            .await
            .map_err(|e| VcsError::Unavailable(format!("jj rebase_commit: {e}")))?;
        let rebased_descendants = tx
            .repo_mut()
            .rebase_descendants()
            .await
            .map_err(|e| VcsError::Unavailable(format!("jj rebase_descendants: {e}")))?;
        let new_repo = tx
            .commit("rebase onto")
            .await
            .map_err(|e| VcsError::Unavailable(format!("jj rebase commit: {e}")))?;
        let meta = revision_meta(&new_repo, &rebased);
        st.repo = new_repo;
        Ok(CurationReport {
            new_revision: meta,
            rebased_descendants,
            skipped_paths: Vec::new(),
        })
    }

    /// Non-interactive split by explicit path list (zero `$EDITOR` / stdin, `DDD-P6`).
    pub async fn split_by_paths(
        &mut self,
        paths: Vec<PathBuf>,
        first_desc: &str,
        second_desc: &str,
    ) -> Result<CurationReport, VcsError> {
        let mut repo_paths = Vec::with_capacity(paths.len());
        for p in &paths {
            let s = p.to_string_lossy().replace('\\', "/");
            repo_paths.push(
                RepoPathBuf::from_internal_string(s)
                    .map_err(|e| VcsError::Unavailable(format!("jj split path: {e}")))?,
            );
        }
        let mut st = self.state.lock().await;
        let ws_name = st.workspace.workspace_name().to_owned();
        let wc_id = st
            .repo
            .view()
            .get_wc_commit_id(&ws_name)
            .cloned()
            .ok_or_else(|| VcsError::Unavailable("jj split_by_paths: no wc commit".into()))?;
        let wc_commit = st
            .repo
            .store()
            .get_commit(&wc_id)
            .map_err(|e| VcsError::Unavailable(format!("jj get_commit: {e}")))?;
        let parent_tree = wc_commit
            .parent_tree(st.repo.index())
            .await
            .map_err(|e| VcsError::Unavailable(format!("jj parent_tree: {e}")))?;
        let wc_tree = wc_commit.tree();

        // Build first tree = parent_tree with `paths` copied from wc_tree.
        let mut first_builder = MergedTreeBuilder::new(parent_tree);
        for rp in &repo_paths {
            let val = wc_tree
                .path_value(rp)
                .await
                .map_err(|e| VcsError::Unavailable(format!("jj split path_value: {e}")))?;
            first_builder
                .set_or_remove_merge(rp.clone(), val)
                .map_err(|e| VcsError::Unavailable(format!("jj split set value: {e}")))?;
        }
        let first_tree = first_builder
            .write_tree()
            .await
            .map_err(|e| VcsError::Unavailable(format!("jj split write_tree: {e}")))?;

        let mut tx = st.repo.start_transaction();
        tx.set_workspace_name(&ws_name);
        let first_commit = tx
            .repo_mut()
            .new_commit(wc_commit.parent_ids().to_vec(), first_tree)
            .set_description(first_desc)
            .write()
            .await
            .map_err(|e| VcsError::Unavailable(format!("jj split first commit: {e}")))?;
        let second_commit = tx
            .repo_mut()
            .rewrite_commit(&wc_commit)
            .await
            .set_parents(vec![first_commit.id().clone()])
            .set_tree(wc_tree)
            .set_description(second_desc)
            .write()
            .await
            .map_err(|e| VcsError::Unavailable(format!("jj split second commit: {e}")))?;
        let rebased_descendants = tx
            .repo_mut()
            .rebase_descendants()
            .await
            .map_err(|e| VcsError::Unavailable(format!("jj split rebase_descendants: {e}")))?;
        tx.repo_mut()
            .set_wc_commit(ws_name, second_commit.id().clone())
            .map_err(|e| VcsError::Unavailable(format!("jj split set_wc_commit: {e}")))?;
        let new_repo = tx
            .commit("split by paths")
            .await
            .map_err(|e| VcsError::Unavailable(format!("jj split commit: {e}")))?;
        let meta = revision_meta(&new_repo, &second_commit);
        st.repo = new_repo;
        Ok(CurationReport {
            new_revision: meta,
            rebased_descendants,
            skipped_paths: Vec::new(),
        })
    }

    /// Squash the current working-copy commit into its parent non-interactively (`DDD-P6`).
    pub async fn squash_into_parent(&mut self) -> Result<CurationReport, VcsError> {
        let mut st = self.state.lock().await;
        let ws_name = st.workspace.workspace_name().to_owned();
        let wc_id = st
            .repo
            .view()
            .get_wc_commit_id(&ws_name)
            .cloned()
            .ok_or_else(|| VcsError::Unavailable("jj squash: no wc commit".into()))?;
        let wc_commit = st
            .repo
            .store()
            .get_commit(&wc_id)
            .map_err(|e| VcsError::Unavailable(format!("jj get_commit: {e}")))?;
        let parent_id = wc_commit
            .parent_ids()
            .first()
            .cloned()
            .ok_or_else(|| VcsError::Unavailable("jj squash: wc has no parent".into()))?;
        let parent_commit = st
            .repo
            .store()
            .get_commit(&parent_id)
            .map_err(|e| VcsError::Unavailable(format!("jj squash get parent: {e}")))?;
        let tree = wc_commit.tree();
        let mut tx = st.repo.start_transaction();
        tx.set_workspace_name(&ws_name);
        let new_parent = tx
            .repo_mut()
            .rewrite_commit(&parent_commit)
            .await
            .set_tree(tree)
            .write()
            .await
            .map_err(|e| VcsError::Unavailable(format!("jj squash rewrite parent: {e}")))?;
        tx.repo_mut().record_abandoned_commit(&wc_commit);
        let rebased_descendants = tx
            .repo_mut()
            .rebase_descendants()
            .await
            .map_err(|e| VcsError::Unavailable(format!("jj squash rebase_descendants: {e}")))?;
        tx.repo_mut()
            .set_wc_commit(ws_name, new_parent.id().clone())
            .map_err(|e| VcsError::Unavailable(format!("jj squash set_wc_commit: {e}")))?;
        let new_repo = tx
            .commit("squash into parent")
            .await
            .map_err(|e| VcsError::Unavailable(format!("jj squash commit: {e}")))?;
        let meta = revision_meta(&new_repo, &new_parent);
        st.repo = new_repo;
        Ok(CurationReport {
            new_revision: meta,
            rebased_descendants,
            skipped_paths: Vec::new(),
        })
    }

    /// Absorb current commit hunks into their most relevant mutable ancestors (`DDD-P6`).
    pub async fn absorb_current(&mut self) -> Result<CurationReport, VcsError> {
        let mut st = self.state.lock().await;
        let ws_name = st.workspace.workspace_name().to_owned();
        let wc_id = st
            .repo
            .view()
            .get_wc_commit_id(&ws_name)
            .cloned()
            .ok_or_else(|| VcsError::Unavailable("jj absorb: no wc commit".into()))?;
        let wc_commit = st
            .repo
            .store()
            .get_commit(&wc_id)
            .map_err(|e| VcsError::Unavailable(format!("jj get_commit: {e}")))?;
        let source = AbsorbSource::from_commit(st.repo.as_ref(), wc_commit.clone())
            .await
            .map_err(|e| VcsError::Unavailable(format!("jj absorb source: {e}")))?;
        let destinations = RevsetExpression::commit(wc_id.clone())
            .parents()
            .ancestors();
        let selected =
            split_hunks_to_trees(st.repo.as_ref(), &source, &destinations, &EverythingMatcher)
                .await
                .map_err(|e| VcsError::Unavailable(format!("jj absorb split: {e}")))?;
        let skipped_paths = selected
            .skipped_paths
            .iter()
            .map(|(p, r)| format!("{}: {r}", p.as_internal_file_string()))
            .collect();
        let mut tx = st.repo.start_transaction();
        tx.set_workspace_name(&ws_name);
        let stats = absorb_hunks(tx.repo_mut(), &source, selected.target_commits)
            .await
            .map_err(|e| VcsError::Unavailable(format!("jj absorb_hunks: {e}")))?;
        let new_repo = tx
            .commit("absorb current")
            .await
            .map_err(|e| VcsError::Unavailable(format!("jj absorb commit: {e}")))?;
        let cur_id = new_repo
            .view()
            .get_wc_commit_id(&ws_name)
            .cloned()
            .unwrap_or(wc_id);
        let cur_commit = new_repo
            .store()
            .get_commit(&cur_id)
            .map_err(|e| VcsError::Unavailable(format!("jj absorb reload commit: {e}")))?;
        let meta = revision_meta(&new_repo, &cur_commit);
        st.repo = new_repo;
        Ok(CurationReport {
            new_revision: meta,
            rebased_descendants: stats.num_rebased,
            skipped_paths,
        })
    }

    /// Abandon `commit_hex` cleanly and auto-rebase valid descendants (`DDD-P6`).
    pub async fn abandon_revision(&mut self, commit_hex: &str) -> Result<CurationReport, VcsError> {
        let target_id = CommitId::try_from_hex(commit_hex)
            .ok_or_else(|| VcsError::Unavailable(format!("invalid commit hex: {commit_hex}")))?;
        let mut st = self.state.lock().await;
        let ws_name = st.workspace.workspace_name().to_owned();
        st.repo = st
            .repo
            .reload_at_head(Some(&ws_name))
            .await
            .map_err(|e| VcsError::Unavailable(format!("jj abandon reload_at_head: {e}")))?;
        let target = st
            .repo
            .store()
            .get_commit(&target_id)
            .map_err(|e| VcsError::Unavailable(format!("jj abandon get_commit: {e}")))?;
        let mut tx = st.repo.start_transaction();
        tx.set_workspace_name(&ws_name);
        tx.repo_mut().record_abandoned_commit(&target);
        let rebased_descendants =
            tx.repo_mut().rebase_descendants().await.map_err(|e| {
                VcsError::Unavailable(format!("jj abandon rebase_descendants: {e}"))
            })?;
        let new_repo = tx
            .commit("abandon revision")
            .await
            .map_err(|e| VcsError::Unavailable(format!("jj abandon commit: {e}")))?;
        let wc_id = new_repo
            .view()
            .get_wc_commit_id(&ws_name)
            .cloned()
            .ok_or_else(|| VcsError::Unavailable("jj abandon: no wc commit".into()))?;
        let wc_commit = new_repo
            .store()
            .get_commit(&wc_id)
            .map_err(|e| VcsError::Unavailable(format!("jj abandon reload wc: {e}")))?;
        let meta = revision_meta(&new_repo, &wc_commit);
        st.repo = new_repo;
        Ok(CurationReport {
            new_revision: meta,
            rebased_descendants,
            skipped_paths: Vec::new(),
        })
    }

    /// Record the current operation ID as an undo checkpoint (`CAPSULE-04`, `DDD-P9`).
    pub async fn checkpoint(&self, description: &str) -> Result<OpCheckpoint, VcsError> {
        let st = self.state.lock().await;
        Ok(OpCheckpoint {
            op_id: JjOperationId(st.repo.op_id().hex()),
            description: description.to_owned(),
        })
    }

    /// Restore the repo view and working copy to `op_id` by committing a new
    /// operation onto `op_heads_store` (`DDD-P6`, `DDD-P9`, `CR-02`).
    pub async fn restore_checkpoint(
        &mut self,
        op_id: &JjOperationId,
    ) -> Result<JjRevisionMeta, VcsError> {
        let raw_op = OperationId::try_from_hex(&op_id.0)
            .ok_or_else(|| VcsError::Unavailable(format!("invalid op hex: {}", op_id.0)))?;
        let mut st = self.state.lock().await;
        let ws_name = st.workspace.workspace_name().to_owned();
        let head_repo = st
            .repo
            .reload_at_head(Some(&ws_name))
            .await
            .map_err(|e| VcsError::Unavailable(format!("jj restore reload_at_head: {e}")))?;
        let target_op = head_repo
            .loader()
            .load_operation(&raw_op)
            .await
            .map_err(|e| VcsError::Unavailable(format!("jj load_operation: {e}")))?;
        let target_repo = head_repo
            .loader()
            .load_at(&target_op)
            .await
            .map_err(|e| VcsError::Unavailable(format!("jj restore load_at: {e}")))?;
        let mut tx = head_repo.start_transaction();
        tx.set_workspace_name(&ws_name);
        tx.repo_mut()
            .set_view(target_repo.view().store_view().clone());
        let new_repo = tx
            .commit(format!("restore checkpoint {}", op_id.0))
            .await
            .map_err(|e| VcsError::Unavailable(format!("jj restore commit: {e}")))?;
        let wc_commit_id = new_repo
            .view()
            .get_wc_commit_id(&ws_name)
            .cloned()
            .ok_or_else(|| VcsError::Unavailable("jj restore_checkpoint: no wc commit".into()))?;
        let wc_commit = new_repo
            .store()
            .get_commit(&wc_commit_id)
            .map_err(|e| VcsError::Unavailable(format!("jj restore get_commit: {e}")))?;
        st.workspace
            .check_out(new_repo.op_id().clone(), None, &wc_commit)
            .await
            .map_err(|e| VcsError::Unavailable(format!("jj restore checkout: {e}")))?;
        let meta = revision_meta(&new_repo, &wc_commit);
        st.repo = new_repo;
        Ok(meta)
    }

    /// Resolve a materialized conflict at `path` using `TakeLeft` or `TakeRight`.
    pub(crate) async fn resolve_conflict_path(
        &mut self,
        path: &std::path::Path,
        strategy: ResolveStrategy,
    ) -> Result<(), VcsError> {
        let rel = path.to_string_lossy().replace('\\', "/");
        let rp = RepoPathBuf::from_internal_string(&rel)
            .map_err(|e| VcsError::Unavailable(format!("jj resolve invalid path '{rel}': {e}")))?;
        let mut st = self.state.lock().await;
        let ws_name = st.workspace.workspace_name().to_owned();
        st.repo = st
            .repo
            .reload_at_head(Some(&ws_name))
            .await
            .map_err(|e| VcsError::Unavailable(format!("jj resolve reload_at_head: {e}")))?;
        let wc_id = st
            .repo
            .view()
            .get_wc_commit_id(&ws_name)
            .cloned()
            .ok_or_else(|| VcsError::Unavailable("jj resolve: no wc commit".into()))?;
        let wc_commit = st
            .repo
            .store()
            .get_commit(&wc_id)
            .map_err(|e| VcsError::Unavailable(format!("jj resolve get_commit: {e}")))?;
        let wc_tree = wc_commit.tree();
        let val = wc_tree
            .path_value(&rp)
            .await
            .map_err(|e| VcsError::Unavailable(format!("jj resolve path_value: {e}")))?;
        if val.as_resolved().is_some() {
            return Ok(());
        }
        let chosen = match strategy {
            ResolveStrategy::TakeLeft => val.adds().next().cloned().flatten(),
            ResolveStrategy::TakeRight => val.adds().last().cloned().flatten(),
            ResolveStrategy::Manual => {
                return Err(VcsError::Unavailable(
                    "jj resolve: Manual strategy requires merged content".into(),
                ));
            }
        };
        let mut builder = MergedTreeBuilder::new(wc_tree);
        builder.set_or_remove(rp, chosen);
        let new_tree = builder
            .write_tree()
            .await
            .map_err(|e| VcsError::Unavailable(format!("jj resolve write_tree: {e}")))?;
        let mut tx = st.repo.start_transaction();
        tx.set_workspace_name(&ws_name);
        let rewritten = tx
            .repo_mut()
            .rewrite_commit(&wc_commit)
            .await
            .set_tree(new_tree)
            .write()
            .await
            .map_err(|e| VcsError::Unavailable(format!("jj resolve rewrite_commit: {e}")))?;
        tx.repo_mut()
            .set_wc_commit(ws_name, rewritten.id().clone())
            .map_err(|e| VcsError::Unavailable(format!("jj resolve set_wc_commit: {e}")))?;
        tx.repo_mut()
            .rebase_descendants()
            .await
            .map_err(|e| VcsError::Unavailable(format!("jj resolve rebase_descendants: {e}")))?;
        let new_repo = tx
            .commit(format!("resolve conflict {rel}"))
            .await
            .map_err(|e| VcsError::Unavailable(format!("jj resolve commit: {e}")))?;
        st.workspace
            .check_out(new_repo.op_id().clone(), None, &rewritten)
            .await
            .map_err(|e| VcsError::Unavailable(format!("jj resolve check_out: {e}")))?;
        st.repo = new_repo;
        Ok(())
    }
}
