//! Colocated raw-Git drift import (`import_head` + `import_refs`) and in-process
//! line-level annotation for [`JjBackend`] (`JJ-08`, `DDD-P1`).
//!
//! Explicitly authorized under `docs/src/architecture/layers.toml` `jj-lib-confined`.

use crate::backend::VcsError;
use crate::jj_backend::JjBackend;
use jj_lib::annotate::FileAnnotator;
use jj_lib::git::{GitImportOptions, import_head, import_refs};
use jj_lib::repo::Repo;
use jj_lib::repo_path::RepoPathBuf;
use jj_lib::revset::RevsetExpression;
use std::collections::HashMap;
use std::path::Path;

impl JjBackend {
    /// Import out-of-band raw `git` HEAD and branch/tag updates into `.jj` (`DDD-P1`).
    /// Returns `true` when the repo operation ID changed (updates were imported).
    pub async fn reconcile_colocated_git(&mut self) -> Result<bool, VcsError> {
        let mut st = self.state.lock().await;
        let ws_name = st.workspace.workspace_name().to_owned();
        let ws_root = st.workspace.workspace_root().to_path_buf();
        let before_op = st.repo.op_id().clone();

        let mut tx = st.repo.start_transaction();
        tx.set_workspace_name(&ws_name);
        let options = GitImportOptions {
            abandon_unreachable_commits: false,
            record_synthetic_predecessors: false,
            remote_auto_track_bookmarks: HashMap::new(),
        };
        import_refs(tx.repo_mut(), &options)
            .await
            .map_err(|e| VcsError::Unavailable(format!("jj import_refs: {e}")))?;
        import_head(tx.repo_mut(), &ws_name, &ws_root)
            .await
            .map_err(|e| VcsError::Unavailable(format!("jj import_head: {e}")))?;

        if !tx.repo().has_changes() {
            return Ok(false);
        }
        let new_repo = tx
            .commit("reconcile colocated git")
            .await
            .map_err(|e| VcsError::Unavailable(format!("jj reconcile commit: {e}")))?;
        let changed = new_repo.op_id() != &before_op;
        st.repo = new_repo;
        Ok(changed)
    }

    /// Annotate `path` in-process returning `(line_no, change_id, author, content)`.
    pub async fn annotate_file(
        &self,
        path: &Path,
    ) -> Result<Vec<(usize, String, String, String)>, VcsError> {
        let rel = path.to_string_lossy().replace('\\', "/");
        let repo_path = RepoPathBuf::from_internal_string(rel)
            .map_err(|e| VcsError::Unavailable(format!("jj annotate path: {e}")))?;
        let st = self.state.lock().await;
        let ws_name = st.workspace.workspace_name().to_owned();
        let repo = st
            .workspace
            .repo_loader()
            .load_at_head(Some(&ws_name))
            .await
            .map_err(|e| VcsError::Unavailable(format!("jj annotate load_at_head: {e}")))?;
        let wc_id = repo
            .view()
            .get_wc_commit_id(&ws_name)
            .cloned()
            .ok_or_else(|| VcsError::Unavailable("jj annotate: no wc commit".into()))?;
        let wc_commit = repo
            .store()
            .get_commit(&wc_id)
            .map_err(|e| VcsError::Unavailable(format!("jj annotate get_commit: {e}")))?;
        let domain = RevsetExpression::commit(wc_id).ancestors();

        let mut annotator = FileAnnotator::from_commit(&wc_commit, &repo_path)
            .await
            .map_err(|e| VcsError::Unavailable(format!("jj annotate init: {e}")))?;
        annotator
            .compute(repo.as_ref(), &domain)
            .await
            .map_err(|e| VcsError::Unavailable(format!("jj annotate compute: {e}")))?;
        let annotation = annotator.to_annotation();
        Ok(annotation
            .lines()
            .enumerate()
            .map(|(i, (origin, content))| {
                let commit = origin.unwrap_or_else(|c| c);
                (
                    i + 1,
                    commit.change_id().reverse_hex(),
                    commit.author().name.clone(),
                    String::from_utf8_lossy(content.as_ref())
                        .trim_end_matches('\n')
                        .to_owned(),
                )
            })
            .collect())
    }
}
