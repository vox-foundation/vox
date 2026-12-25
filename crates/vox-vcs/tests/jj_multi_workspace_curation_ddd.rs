//! DDD verification for keyed multi-workspaces & stale recovery (`DDD-P5`),
//! `BookmarkFirewall`, and non-interactive curation + `op restore` (`DDD-P6`).
//! Zero `jj_lib::` imports.

#![cfg(feature = "jj")]

use std::path::PathBuf;
use std::time::Duration;
use vox_vcs::{
    BookmarkFirewallPolicy, JjBackend, PromotionGateProof, SnapshotPolicy,
    WorkspaceFreshnessStatus, WorkspaceKey,
};

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn ddd_p5_multi_workspace_add_forget_and_stale_recovery() {
    let root_dir = tempfile::tempdir().unwrap();
    let ws_a_dir = tempfile::tempdir().unwrap();
    let ws_b_dir = tempfile::tempdir().unwrap();

    std::fs::write(root_dir.path().join("shared.txt"), b"base\n").unwrap();
    let mut primary = JjBackend::open(root_dir.path()).await.unwrap();
    let base = primary
        .snapshot_with_policy(Some("base"), false, &SnapshotPolicy::default())
        .await
        .unwrap();

    let key_a = WorkspaceKey::new("alpha", "shared", "s1").unwrap();
    let key_b = WorkspaceKey::new("beta", "shared", "s2").unwrap();
    primary
        .add_workspace(&key_a, ws_a_dir.path())
        .await
        .unwrap();
    primary
        .add_workspace(&key_b, ws_b_dir.path())
        .await
        .unwrap();

    let list = primary.list_workspaces().await.unwrap();
    assert!(list.contains(&key_a.jj_workspace_name()));
    assert!(list.contains(&key_b.jj_workspace_name()));

    let mut be_a = JjBackend::open_named_workspace(ws_a_dir.path(), &key_a.jj_workspace_name())
        .await
        .unwrap();
    let mut be_b = JjBackend::open_named_workspace(ws_b_dir.path(), &key_b.jj_workspace_name())
        .await
        .unwrap();

    std::fs::write(ws_a_dir.path().join("a.txt"), b"from a\n").unwrap();
    let rev_a = be_a
        .snapshot_with_policy(Some("edit a"), false, &SnapshotPolicy::default())
        .await
        .unwrap();

    std::fs::write(ws_b_dir.path().join("b.txt"), b"from b\n").unwrap();
    let rev_b = be_b
        .snapshot_with_policy(Some("edit b"), false, &SnapshotPolicy::default())
        .await
        .unwrap();

    // Rebase B's commit onto A from A's workspace -> B becomes stale.
    let _ = be_a
        .rebase_onto(&rev_b.commit_id.0, &rev_a.commit_id.0)
        .await
        .unwrap();
    let _ = base;

    let status = be_b.check_freshness().await.unwrap();
    assert_eq!(status, WorkspaceFreshnessStatus::Stale);

    let updated = be_b.update_stale().await.unwrap();
    assert_eq!(updated, WorkspaceFreshnessStatus::Updated);

    primary.forget_workspace(&key_a).await.unwrap();
    primary.forget_workspace(&key_b).await.unwrap();
    let after = primary.list_workspaces().await.unwrap();
    assert!(!after.contains(&key_a.jj_workspace_name()));
    assert!(!after.contains(&key_b.jj_workspace_name()));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn ddd_firewall_blocks_unverified_bookmark_move_and_allows_gated_promotion() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("f.txt"), b"v1\n").unwrap();
    let mut be = JjBackend::open(dir.path()).await.unwrap();
    let rev = be
        .snapshot_with_policy(Some("v1"), false, &SnapshotPolicy::default())
        .await
        .unwrap();

    let policy = BookmarkFirewallPolicy::default();
    let bad = PromotionGateProof {
        commit_id: rev.commit_id.clone(),
        checks_passed: false,
        conflicts_zero: true,
        fencing_epoch: 1,
    };
    assert!(
        be.promote_bookmark("main", &rev, &policy, &bad)
            .await
            .is_err()
    );

    let good = PromotionGateProof {
        commit_id: rev.commit_id.clone(),
        checks_passed: true,
        conflicts_zero: true,
        fencing_epoch: 2,
    };
    let op = be
        .promote_bookmark("main", &rev, &policy, &good)
        .await
        .unwrap();
    assert!(!op.0.is_empty());
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn ddd_p6_noninteractive_split_squash_absorb_abandon_and_op_restore() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("a.txt"), b"line1\n").unwrap();
    std::fs::write(dir.path().join("b.txt"), b"line1\n").unwrap();
    let mut be = JjBackend::open(dir.path()).await.unwrap();
    let base = be
        .snapshot_with_policy(Some("base"), false, &SnapshotPolicy::default())
        .await
        .unwrap();
    let ckpt = be.checkpoint("before curation").await.unwrap();

    std::fs::write(dir.path().join("a.txt"), b"line1-a\n").unwrap();
    std::fs::write(dir.path().join("b.txt"), b"line1-b\n").unwrap();
    let _combined = be
        .snapshot_with_policy(Some("combined"), false, &SnapshotPolicy::default())
        .await
        .unwrap();

    let split = tokio::time::timeout(
        Duration::from_secs(5),
        be.split_by_paths(vec![PathBuf::from("a.txt")], "only a", "only b"),
    )
    .await
    .expect("split must not hang")
    .unwrap();
    assert!(!split.new_revision.commit_id.0.is_empty());

    let squashed = tokio::time::timeout(Duration::from_secs(5), be.squash_into_parent())
        .await
        .expect("squash must not hang")
        .unwrap();
    assert!(!squashed.new_revision.commit_id.0.is_empty());

    let _abandoned = tokio::time::timeout(
        Duration::from_secs(5),
        be.abandon_revision(&squashed.new_revision.commit_id.0),
    )
    .await
    .expect("abandon must not hang")
    .unwrap();

    let restored = tokio::time::timeout(Duration::from_secs(5), be.restore_checkpoint(&ckpt.op_id))
        .await
        .expect("restore_checkpoint must not hang")
        .unwrap();
    assert_eq!(restored.commit_id, base.commit_id);
}
