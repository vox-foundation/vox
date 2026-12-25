//! DDD verification for colocated raw-Git drift import (`DDD-P1`) and in-process
//! file annotation (`JJ-08`). Zero `jj_lib::` imports.

#![cfg(feature = "jj")]

use std::path::Path;
use vox_vcs::{JjBackend, SnapshotPolicy};

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn ddd_p1_external_git_commit_imported_without_data_loss() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("seed.txt"), b"seed\n").unwrap();
    let mut be = JjBackend::open(dir.path()).await.unwrap();
    be.snapshot_with_policy(Some("seed"), false, &SnapshotPolicy::default())
        .await
        .unwrap();

    // Simulate an external tool running raw `git` inside the colocated repo.
    std::fs::write(dir.path().join("external.txt"), b"from raw git\n").unwrap();
    // vox-arch-check: allow git-exec
    let add = std::process::Command::new("git")
        .current_dir(dir.path())
        .args(["add", "external.txt"])
        .output()
        .unwrap();
    assert!(add.status.success(), "{add:?}");
    // vox-arch-check: allow git-exec
    let commit = std::process::Command::new("git")
        .current_dir(dir.path())
        .args([
            "-c",
            "user.name=External",
            "-c",
            "user.email=ext@example.invalid",
            "commit",
            "-m",
            "external git commit",
        ])
        .output()
        .unwrap();
    assert!(commit.status.success(), "{commit:?}");

    let imported = be.reconcile_colocated_git().await.unwrap();
    assert!(
        imported,
        "expected raw git commit/HEAD update to be imported"
    );
    assert_eq!(
        std::fs::read_to_string(dir.path().join("external.txt")).unwrap(),
        "from raw git\n"
    );
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn inproc_annotate_returns_line_change_ids() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("notes.txt"), b"line one\n").unwrap();
    let mut be = JjBackend::open(dir.path()).await.unwrap();
    let r1 = be
        .snapshot_with_policy(Some("first line"), false, &SnapshotPolicy::default())
        .await
        .unwrap();

    std::fs::write(dir.path().join("notes.txt"), b"line one\nline two\n").unwrap();
    let r2 = be
        .snapshot_with_policy(Some("second line"), false, &SnapshotPolicy::default())
        .await
        .unwrap();

    let lines = be.annotate_file(Path::new("notes.txt")).await.unwrap();
    assert_eq!(lines.len(), 2, "expected 2 annotated lines, got {lines:?}");
    assert_eq!(lines[0].1, r1.change_id.0);
    assert_eq!(lines[1].1, r2.change_id.0);
    assert_ne!(lines[0].1, lines[1].1);
}
