//! Atomic multi-repo `CrossRepoChangeStack` with Bookmark Firewall enforcement
//! and coordinated two-phase `jj op restore` rollback (`CAPSULE-04`, `DDD-P9`, `CDX-01`).

use serde::{Deserialize, Serialize};
#[cfg(feature = "jj")]
use vox_vcs::{
    BookmarkFirewallPolicy, JjActorHandle, JjOperationId, JjRevisionMeta, PromotionGateProof,
};

/// Receipt returned when every repository in a cross-repo stack passes gates
/// and promotes its target bookmark cleanly.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StackPromotionReceipt {
    pub promoted_repos: Vec<String>,
    pub op_ids: Vec<(String, String)>,
}

/// Report returned when a preflight gate or mid-stack promotion fails and
/// triggers coordinated `op restore` rollback across every repository.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StackRollbackReport {
    pub failed_repo_id: String,
    pub reason: String,
    pub promoted_then_reverted: Vec<String>,
    pub rolled_back_repos: Vec<String>,
    pub rollback_errors: Vec<(String, String)>,
}

/// One repository participating in a [`CrossRepoChangeStack`].
#[cfg(feature = "jj")]
#[derive(Clone, Debug)]
pub struct StackRepoEntry {
    pub repository_id: String,
    pub handle: JjActorHandle,
    pub bookmark: String,
    pub revision: JjRevisionMeta,
    pub checkpoint_op: Option<JjOperationId>,
    pub firewall_policy: BookmarkFirewallPolicy,
}

/// Coordinates atomic Bookmark Firewall promotion across `>= 1` colocated `jj` repositories.
#[cfg(feature = "jj")]
#[derive(Default)]
pub struct CrossRepoChangeStack {
    entries: Vec<StackRepoEntry>,
}

#[cfg(feature = "jj")]
impl CrossRepoChangeStack {
    /// Construct a new stack containing `entries`.
    #[must_use]
    pub fn new(entries: Vec<StackRepoEntry>) -> Self {
        Self { entries }
    }

    /// Read-only view of participating repository entries.
    #[must_use]
    pub fn entries(&self) -> &[StackRepoEntry] {
        &self.entries
    }

    /// Record pre-flight `OpCheckpoint`s across every repository in the stack.
    pub async fn begin_stack_checkpoints(&mut self, label: &str) -> Result<(), String> {
        for entry in &mut self.entries {
            let ck = entry
                .handle
                .checkpoint(label)
                .await
                .map_err(|e| format!("checkpoint({}): {e}", entry.repository_id))?;
            entry.checkpoint_op = Some(ck.op_id);
        }
        Ok(())
    }

    async fn rollback_all(
        &self,
        failed_repo_id: String,
        reason: String,
        promoted_then_reverted: Vec<String>,
    ) -> StackRollbackReport {
        let mut rolled_back_repos = Vec::new();
        let mut rollback_errors = Vec::new();
        for entry in &self.entries {
            let Some(ref op_id) = entry.checkpoint_op else {
                rollback_errors.push((
                    entry.repository_id.clone(),
                    "missing pre-flight checkpoint_op".to_owned(),
                ));
                continue;
            };
            match entry.handle.restore_checkpoint(op_id.clone()).await {
                Ok(_) => rolled_back_repos.push(entry.repository_id.clone()),
                Err(e) => rollback_errors.push((entry.repository_id.clone(), e.to_string())),
            }
        }
        StackRollbackReport {
            failed_repo_id,
            reason,
            promoted_then_reverted,
            rolled_back_repos,
            rollback_errors,
        }
    }

    /// Verify every repository's gate proof and zero-conflict state (Phase 1),
    /// then advance every repository's bookmark (Phase 2). Any failure in
    /// Phase 1 or Phase 2 rolls back ALL repositories (including already-promoted
    /// ones) to their pre-flight `OpCheckpoint`.
    pub async fn verify_and_promote(
        &self,
        gates: &dyn Fn(&StackRepoEntry) -> PromotionGateProof,
    ) -> Result<StackPromotionReceipt, StackRollbackReport> {
        self.verify_and_promote_with_fault(gates, None).await
    }

    /// Same as [`Self::verify_and_promote`] with an optional repository-id fault
    /// injection hook fired during Phase 2 immediately before that repo's promotion
    /// (used to prove `CDX-01` partial-promotion rollback under DDD testing).
    pub async fn verify_and_promote_with_fault(
        &self,
        gates: &dyn Fn(&StackRepoEntry) -> PromotionGateProof,
        inject_promote_failure_repo: Option<&str>,
    ) -> Result<StackPromotionReceipt, StackRollbackReport> {
        let mut proofs = Vec::with_capacity(self.entries.len());
        let mut seen_repos = std::collections::HashSet::with_capacity(self.entries.len());

        // Phase 1: preflight checkpoint presence, uniqueness, proof match,
        // gates, and zero conflicts across ALL repos.
        for entry in &self.entries {
            if !seen_repos.insert(entry.repository_id.as_str()) {
                return Err(self
                    .rollback_all(
                        entry.repository_id.clone(),
                        format!("duplicate repository_id '{}' in stack", entry.repository_id),
                        Vec::new(),
                    )
                    .await);
            }
            if entry.checkpoint_op.is_none() {
                return Err(self
                    .rollback_all(
                        entry.repository_id.clone(),
                        "missing pre-flight checkpoint_op; call begin_stack_checkpoints first"
                            .to_owned(),
                        Vec::new(),
                    )
                    .await);
            }
            let proof = gates(entry);
            if proof.commit_id != entry.revision.commit_id {
                return Err(self
                    .rollback_all(
                        entry.repository_id.clone(),
                        format!(
                            "BOOKMARK_FIREWALL: proof commit_id {} != revision commit_id {}",
                            proof.commit_id.0, entry.revision.commit_id.0
                        ),
                        Vec::new(),
                    )
                    .await);
            }
            if let Err(err) = entry
                .firewall_policy
                .validate_promotion(&entry.bookmark, &proof)
            {
                return Err(self
                    .rollback_all(entry.repository_id.clone(), err, Vec::new())
                    .await);
            }
            let conflicts = match entry.handle.readonly_conflicts().await {
                Ok(c) => c,
                Err(e) => {
                    return Err(self
                        .rollback_all(
                            entry.repository_id.clone(),
                            format!("readonly_conflicts failed: {e}"),
                            Vec::new(),
                        )
                        .await);
                }
            };
            if !conflicts.is_empty() {
                return Err(self
                    .rollback_all(
                        entry.repository_id.clone(),
                        format!(
                            "BOOKMARK_FIREWALL: {} active conflicts block promotion",
                            conflicts.len()
                        ),
                        Vec::new(),
                    )
                    .await);
            }
            proofs.push(proof);
        }

        // Phase 2: promote sequentially, rolling back ALL repos (including
        // already-promoted ones) on any failure.
        let mut promoted_repos = Vec::with_capacity(self.entries.len());
        let mut op_ids = Vec::with_capacity(self.entries.len());

        for (entry, proof) in self.entries.iter().zip(proofs.into_iter()) {
            if inject_promote_failure_repo == Some(entry.repository_id.as_str()) {
                return Err(self
                    .rollback_all(
                        entry.repository_id.clone(),
                        "injected second-repo promote_bookmark failure".to_owned(),
                        promoted_repos,
                    )
                    .await);
            }
            match entry
                .handle
                .promote_bookmark(
                    &entry.bookmark,
                    entry.revision.clone(),
                    entry.firewall_policy.clone(),
                    proof,
                )
                .await
            {
                Ok(op_id) => {
                    promoted_repos.push(entry.repository_id.clone());
                    op_ids.push((entry.repository_id.clone(), op_id.0));
                }
                Err(e) => {
                    return Err(self
                        .rollback_all(entry.repository_id.clone(), e.to_string(), promoted_repos)
                        .await);
                }
            }
        }

        Ok(StackPromotionReceipt {
            promoted_repos,
            op_ids,
        })
    }
}

#[cfg(all(test, feature = "jj"))]
mod tests {
    use super::*;
    use std::path::PathBuf;
    use vox_vcs::{SnapshotPolicy, spawn_jj_actor};

    async fn setup_repo(name: &str) -> (tempfile::TempDir, StackRepoEntry, JjRevisionMeta) {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join(format!("{name}.txt"));
        std::fs::write(&file, b"base\n").unwrap();
        let handle = spawn_jj_actor(dir.path().to_path_buf()).unwrap();
        let base_rev = handle
            .snapshot_with_policy(Some("base"), false, SnapshotPolicy::default())
            .await
            .unwrap();
        let base_proof = PromotionGateProof {
            commit_id: base_rev.commit_id.clone(),
            checks_passed: true,
            conflicts_zero: true,
            fencing_epoch: 1,
        };
        handle
            .promote_bookmark(
                "main",
                base_rev.clone(),
                BookmarkFirewallPolicy::default(),
                base_proof,
            )
            .await
            .unwrap();

        // Advance working copy with an unpromoted feature commit.
        std::fs::write(&file, b"feature\n").unwrap();
        let feat_rev = handle
            .snapshot_with_policy(Some("feature"), false, SnapshotPolicy::default())
            .await
            .unwrap();
        let _ = PathBuf::from(&file);

        let entry = StackRepoEntry {
            repository_id: name.to_owned(),
            handle,
            bookmark: "main".to_owned(),
            revision: feat_rev,
            checkpoint_op: None,
            firewall_policy: BookmarkFirewallPolicy::default(),
        };
        (dir, entry, base_rev)
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn ddd_p9_partial_failure_rolls_back_all_repos_and_holds_bookmarks() {
        let (_da, entry_a, _base_a) = setup_repo("backend").await;
        let (_db, entry_b, _base_b) = setup_repo("frontend").await;
        let mut stack = CrossRepoChangeStack::new(vec![entry_a, entry_b]);
        stack.begin_stack_checkpoints("pre-stack").await.unwrap();
        let ck_a = stack.entries()[0].checkpoint_op.clone().unwrap();
        let ck_b = stack.entries()[1].checkpoint_op.clone().unwrap();

        let err = stack
            .verify_and_promote(&|e| PromotionGateProof {
                commit_id: e.revision.commit_id.clone(),
                checks_passed: e.repository_id == "backend",
                conflicts_zero: true,
                fencing_epoch: 2,
            })
            .await
            .unwrap_err();

        assert_eq!(err.failed_repo_id, "frontend");
        assert!(err.promoted_then_reverted.is_empty());
        assert_eq!(err.rolled_back_repos, vec!["backend", "frontend"]);
        assert!(err.rollback_errors.is_empty());
        assert_ne!(ck_a.0, "");
        assert_ne!(ck_b.0, "");
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn ddd_p9_second_promotion_failure_rolls_back_first_promoted_bookmark() {
        let (_da, entry_a, _base_a) = setup_repo("backend").await;
        let (_db, entry_b, _base_b) = setup_repo("frontend").await;
        let mut stack = CrossRepoChangeStack::new(vec![entry_a, entry_b]);
        stack
            .begin_stack_checkpoints("pre-stack-fault")
            .await
            .unwrap();
        let pre_rev_a = stack.entries()[0].handle.current_revision().await.unwrap();

        let err = stack
            .verify_and_promote_with_fault(
                &|e| PromotionGateProof {
                    commit_id: e.revision.commit_id.clone(),
                    checks_passed: true,
                    conflicts_zero: true,
                    fencing_epoch: 3,
                },
                Some("frontend"),
            )
            .await
            .unwrap_err();

        assert_eq!(err.failed_repo_id, "frontend");
        assert_eq!(err.promoted_then_reverted, vec!["backend"]);
        assert_eq!(err.rolled_back_repos, vec!["backend", "frontend"]);
        assert!(err.rollback_errors.is_empty());

        let post_rev_a = stack.entries()[0].handle.current_revision().await.unwrap();
        assert_eq!(post_rev_a.commit_id, pre_rev_a.commit_id);
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn all_green_stack_advances_every_repo_bookmark() {
        let (_da, entry_a, _base_a) = setup_repo("backend").await;
        let (_db, entry_b, _base_b) = setup_repo("frontend").await;
        let mut stack = CrossRepoChangeStack::new(vec![entry_a, entry_b]);
        stack.begin_stack_checkpoints("pre-green").await.unwrap();

        let receipt = stack
            .verify_and_promote(&|e| PromotionGateProof {
                commit_id: e.revision.commit_id.clone(),
                checks_passed: true,
                conflicts_zero: true,
                fencing_epoch: 4,
            })
            .await
            .unwrap();

        assert_eq!(receipt.promoted_repos, vec!["backend", "frontend"]);
        assert_eq!(receipt.op_ids.len(), 2);
    }
}
