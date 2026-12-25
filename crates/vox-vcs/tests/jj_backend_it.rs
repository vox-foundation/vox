//! Integration tests for `JjBackend` public APIs (zero `jj_lib::` imports,
//! keeping `docs/src/architecture/layers.toml` `jj-lib-confined` intact).
//! Tests needing `#[cfg(test)]`-only helpers (`create_conflict_for_test`) or
//! direct `jj_lib::` inspection stay inside `jj_backend.rs`'s `#[cfg(test)] mod tests`.

#![cfg(feature = "jj")]

use std::path::PathBuf;
use vox_vcs::JjBackend;

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn open_snapshot_and_list_changes() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("hello.txt"), b"hi").unwrap();
    let mut be = JjBackend::open(dir.path())
        .await
        .expect("init colocated jj repo");
    let id = be
        .snapshot(Some("first"), vec![PathBuf::from("hello.txt")])
        .await
        .unwrap();
    let changes = be.changes().await.unwrap();
    assert!(
        changes.iter().any(|c| c.id == id),
        "snapshot must appear in the change/op log"
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn no_nested_runtime_panic_in_async_context() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("a.txt"), b"alpha").unwrap();
    let mut be = JjBackend::open(dir.path())
        .await
        .expect("init colocated jj repo inside tokio runtime");
    let id = be
        .snapshot(Some("regression"), vec![PathBuf::from("a.txt")])
        .await
        .expect("snapshot must not panic with nested-runtime error");
    let changes = be.changes().await.expect("changes must not panic");
    assert!(
        changes.iter().any(|c| c.id == id),
        "snapshot id must appear in the op log"
    );
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn open_loads_existing_workspace() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("f.txt"), b"v1").unwrap();

    let id1 = {
        let mut be = JjBackend::open(dir.path())
            .await
            .expect("first open (init)");
        be.snapshot(Some("first"), vec![PathBuf::from("f.txt")])
            .await
            .unwrap()
    };

    let be2 = JjBackend::open(dir.path())
        .await
        .expect("second open must LOAD existing workspace, not error");
    let changes = be2.changes().await.expect("read existing change log");
    assert!(
        changes.iter().any(|c| c.id == id1),
        "reopened workspace must expose the change made before reopen"
    );
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn undo_restores_previous_head() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("u.txt"), b"one").unwrap();
    let mut be = JjBackend::open(dir.path()).await.unwrap();

    let c1 = be
        .snapshot(Some("c1"), vec![PathBuf::from("u.txt")])
        .await
        .unwrap();
    std::fs::write(dir.path().join("u.txt"), b"two").unwrap();
    let c2 = be
        .snapshot(Some("c2"), vec![PathBuf::from("u.txt")])
        .await
        .unwrap();

    let head_before = be.changes().await.unwrap()[0].id;
    assert_eq!(head_before, c2, "head should be c2 before undo");

    let restored = be.undo().await.expect("undo must succeed");
    let head_after = be.changes().await.unwrap()[0].id;
    assert_ne!(head_after, c2, "after undo, head must no longer be c2");
    assert_eq!(
        head_after, restored,
        "current head op must equal the restored op id"
    );
    assert!(c1 != c2, "sanity: two distinct snapshots");

    let on_disk = std::fs::read(dir.path().join("u.txt")).unwrap();
    assert_eq!(
        on_disk, b"one",
        "undo must check the restored tree out to disk (file should revert to c1 content)"
    );
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn diff_lists_changed_path() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("x.txt"), b"alpha").unwrap();
    let mut be = JjBackend::open(dir.path()).await.unwrap();

    let c1 = be
        .snapshot(Some("c1"), vec![PathBuf::from("x.txt")])
        .await
        .unwrap();
    std::fs::write(dir.path().join("x.txt"), b"beta-changed").unwrap();
    let c2 = be
        .snapshot(Some("c2"), vec![PathBuf::from("x.txt")])
        .await
        .unwrap();

    let diff = be
        .diff(Some(c1), Some(c2))
        .await
        .expect("diff must succeed");
    assert!(
        diff.changed_paths.contains(&PathBuf::from("x.txt")),
        "diff must list the modified file, got {:?}",
        diff.changed_paths
    );
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn push_bookmark_to_local_bare_repo() {
    let remote_dir = tempfile::tempdir().unwrap();
    let bare = remote_dir.path().join("origin.git");
    // vox-arch-check: allow git-exec
    let init = std::process::Command::new("git")
        .args(["init", "--bare", "-b", "main"])
        .arg(&bare)
        .output()
        .expect("spawn git init --bare");
    assert!(init.status.success(), "git init --bare failed: {init:?}");

    let work = tempfile::tempdir().unwrap();
    std::fs::write(work.path().join("p.txt"), b"payload").unwrap();
    {
        let _ = JjBackend::open(work.path()).await.unwrap();
    }
    // vox-arch-check: allow git-exec
    let add = std::process::Command::new("git")
        .current_dir(work.path())
        .args(["remote", "add", "origin"])
        .arg(&bare)
        .output()
        .expect("spawn git remote add");
    assert!(add.status.success(), "git remote add failed: {add:?}");

    let mut be = JjBackend::open(work.path()).await.unwrap();
    let change = be
        .snapshot(Some("payload"), vec![PathBuf::from("p.txt")])
        .await
        .unwrap();

    be.push("origin", "feature", change)
        .await
        .expect("push to local bare repo must succeed");

    // vox-arch-check: allow git-exec
    let show = std::process::Command::new("git")
        .args(["--git-dir"])
        .arg(&bare)
        .args(["rev-parse", "refs/heads/feature"])
        .output()
        .expect("spawn git rev-parse");
    assert!(
        show.status.success(),
        "pushed bookmark 'feature' must exist in the bare remote: {}",
        String::from_utf8_lossy(&show.stderr)
    );
}
