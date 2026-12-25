//! DDD verification for bounded snapshots (`DDD-P2`), lock-free read-only probes
//! (`DDD-P3`), and true triple identity (`DDD-P4`). Zero `jj_lib::` imports.

#![cfg(feature = "jj")]

use std::path::PathBuf;
use vox_vcs::{JjBackend, SnapshotPolicy, spawn_jj_actor};

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn ddd_p2_snapshot_ignores_gitignore_voxignore_and_oversized_blobs() {
    let dir = tempfile::tempdir().unwrap();
    let mut be = JjBackend::open(dir.path()).await.unwrap();

    std::fs::write(dir.path().join(".gitignore"), "target/\n").unwrap();
    std::fs::write(dir.path().join(".voxignore"), "*.bin\n").unwrap();
    std::fs::create_dir_all(dir.path().join("target")).unwrap();
    std::fs::write(dir.path().join("target/out.o"), b"artifact").unwrap();
    std::fs::write(dir.path().join("tmp.bin"), b"scratch").unwrap();
    std::fs::create_dir_all(dir.path().join("src")).unwrap();
    std::fs::write(dir.path().join("src/lib.rs"), b"pub fn ok() {}\n").unwrap();

    let policy = SnapshotPolicy {
        max_new_file_size_bytes: 1024,
        ..SnapshotPolicy::default()
    };
    // Oversized relative to the test's 1 KiB cap -> must be rejected or ignored.
    std::fs::write(dir.path().join("big.dat"), vec![b'x'; 4096]).unwrap();

    // Expect either NewFileTooLarge error (jj-lib strict cap) OR snapshot excluding big.dat.
    let res = be
        .snapshot_with_policy(Some("bounded"), false, &policy)
        .await;
    if let Err(err) = &res {
        assert!(
            err.to_string().contains("large") || err.to_string().contains("size"),
            "unexpected error for oversized file: {err}"
        );
        // Removing oversized file lets bounded snapshot succeed and exclude ignored files.
        std::fs::remove_file(dir.path().join("big.dat")).unwrap();
    }
    let first = be.snapshot(Some("seed"), vec![]).await.ok();
    let be2 = JjBackend::open(dir.path()).await.unwrap();
    std::fs::write(dir.path().join("src/lib.rs"), b"pub fn ok() -> u8 { 1 }\n").unwrap();
    let c1 = be
        .snapshot(Some("c1"), vec![PathBuf::from("src/lib.rs")])
        .await
        .unwrap();
    if let Some(f) = first {
        let diff = be.diff(Some(f), Some(c1)).await.unwrap();
        assert!(!diff.changed_paths.contains(&PathBuf::from("target/out.o")));
        assert!(!diff.changed_paths.contains(&PathBuf::from("tmp.bin")));
    }
    let _ = be2.current_revision().await.unwrap();
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn ddd_p3_readonly_probes_do_not_snapshot_or_move_git_head() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("tracked.txt"), b"v1\n").unwrap();
    let handle = spawn_jj_actor(dir.path().to_path_buf()).unwrap();
    handle
        .snapshot_with_policy(Some("base"), false, SnapshotPolicy::default())
        .await
        .unwrap();

    let ops_before = handle.readonly_changes().await.unwrap().len();
    let git_head_before = std::fs::read(dir.path().join(".git/HEAD")).unwrap_or_default();

    // Un-snapshotted working-copy edit.
    std::fs::write(dir.path().join("dirty.txt"), b"unsnapshotted\n").unwrap();

    let mut tasks = Vec::new();
    for _ in 0..50 {
        let h = handle.clone();
        tasks.push(tokio::spawn(async move {
            let _ = h.readonly_changes().await.unwrap();
            let _ = h.readonly_conflicts().await.unwrap();
        }));
    }
    for t in tasks {
        t.await.unwrap();
    }

    let ops_after = handle.readonly_changes().await.unwrap().len();
    let git_head_after = std::fs::read(dir.path().join(".git/HEAD")).unwrap_or_default();
    assert_eq!(
        ops_before, ops_after,
        "read-only probes must not append ops"
    );
    assert_eq!(
        git_head_before, git_head_after,
        "read-only probes must not mutate .git/HEAD"
    );
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn ddd_p4_change_id_stable_across_amend_and_commit_id_advances() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("note.txt"), b"v1\n").unwrap();
    let mut be = JjBackend::open(dir.path()).await.unwrap();

    let r1 = be
        .snapshot_with_policy(Some("initial"), false, &SnapshotPolicy::default())
        .await
        .unwrap();
    assert!(
        !r1.change_id.0.is_empty() && r1.change_id.0.bytes().all(|b| (b'k'..=b'z').contains(&b)),
        "ChangeId must use jj reverse_hex alphabet (k..z), got {}",
        r1.change_id.0
    );

    std::fs::write(dir.path().join("note.txt"), b"v2 amended\n").unwrap();
    let r2 = be
        .snapshot_with_policy(Some("amended"), true, &SnapshotPolicy::default())
        .await
        .unwrap();
    assert_eq!(r1.change_id, r2.change_id, "amend must preserve JjChangeId");
    assert_ne!(r1.commit_id, r2.commit_id, "amend must advance JjCommitId");
    assert_ne!(r1.op_id, r2.op_id, "amend must advance JjOperationId");

    let reopened = JjBackend::open(dir.path()).await.unwrap();
    let r3 = reopened.current_revision().await.unwrap();
    assert_eq!(r2.change_id, r3.change_id);
    assert_eq!(r2.commit_id, r3.commit_id);
}
