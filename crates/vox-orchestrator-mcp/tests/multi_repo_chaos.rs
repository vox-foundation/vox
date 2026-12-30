//! Multi-repo chaos & isolation integration test (`SEC-DDD-03` / `OBS-05`).
//!
//! Uses two isolated tempdir `.git` repositories (Repo A & Repo B) and an
//! isolated tempdir `VOX_HOME` passed via explicit [`ProjectCapsuleStore`]
//! constructors so global process environment variables are never mutated.

use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use vox_orchestrator::AgentId;
use vox_orchestrator::locks::{FileLockManager, LockConflict, LockKind};
use vox_orchestrator::project_coordinator::{
    capsule_from_record, capsule_to_record, validate_live_capsule_bindings,
};
use vox_orchestrator_mcp::effective_repo::{
    is_repo_mutating_tool, resolve_effective_repo_from_stores,
};
use vox_orchestrator_types::project_capsule::{
    CapsuleRepoMode, ProjectCapsuleV1, ProjectId, ProjectPriorityTier, ProjectRepoBinding,
};
use vox_repository::ProjectCapsuleStore;

fn init_fake_git_repo(dir: &Path) {
    std::fs::create_dir_all(dir.join(".git")).expect("create .git dir");
    std::fs::create_dir_all(dir.join("src")).expect("create src dir");
    std::fs::write(dir.join("src/lib.rs"), "pub fn marker() {}\n").expect("write src/lib.rs");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn two_repo_capsule_lock_isolation_traversal_denial_and_concurrent_reads() {
    let vox_home = tempfile::tempdir().expect("isolated vox home tempdir");
    let repo_a_dir = tempfile::tempdir().expect("repo-a tempdir");
    let repo_b_dir = tempfile::tempdir().expect("repo-b tempdir");
    let outsider_dir = tempfile::tempdir().expect("outsider tempdir");

    init_fake_git_repo(repo_a_dir.path());
    init_fake_git_repo(repo_b_dir.path());
    std::fs::write(outsider_dir.path().join("secret.txt"), "nope").expect("write secret");

    let repo_a_canon = std::fs::canonicalize(repo_a_dir.path()).expect("canon repo-a");
    let repo_b_canon = std::fs::canonicalize(repo_b_dir.path()).expect("canon repo-b");

    let capsule = ProjectCapsuleV1 {
        project_id: ProjectId::new("chaos-dual").expect("project id"),
        slug: "chaos-dual".to_string(),
        display_name: "Chaos Dual".to_string(),
        priority_tier: ProjectPriorityTier::ForegroundInteractive,
        repo_bindings: vec![
            ProjectRepoBinding {
                repository_id: "repo-a".to_string(),
                root_path: repo_a_canon.clone(),
                access_mode: CapsuleRepoMode::WorkspaceIsolated,
                integration_bookmark: "main".to_string(),
                verification_cmd: None,
            },
            ProjectRepoBinding {
                repository_id: "repo-b".to_string(),
                root_path: repo_b_canon.clone(),
                access_mode: CapsuleRepoMode::ReadOnly,
                integration_bookmark: "main".to_string(),
                verification_cmd: None,
            },
        ],
        scoped_instructions: "isolate repos".to_string(),
        pinned_kb_shards: Vec::new(),
        protected_bookmarks: vec!["main".to_string()],
        created_at_ms: 1_700_000_000_000,
        archived: false,
    };

    let validated_roots = validate_live_capsule_bindings(&capsule).expect("valid 2-repo bindings");
    assert_eq!(
        validated_roots,
        vec![repo_a_canon.clone(), repo_b_canon.clone()]
    );

    let user_store = Arc::new(ProjectCapsuleStore::for_user_projects_dir(
        vox_home.path().join("projects"),
    ));
    let legacy_store = Arc::new(ProjectCapsuleStore::for_workspace_root(repo_a_dir.path()));

    let rec = capsule_to_record(&capsule);
    user_store.save(&rec).expect("save 2-repo capsule");
    let loaded = capsule_from_record(user_store.load("chaos-dual").expect("load capsule"))
        .expect("round-trip capsule");
    assert_eq!(loaded.repo_bindings.len(), 2);

    // 1. FileLockManager isolates identical relative paths across Repo A & Repo B.
    let locks = Arc::new(FileLockManager::new());
    let rel = Path::new("src/lib.rs");
    locks
        .try_acquire_in_repo(
            "repo-a",
            Some(&repo_a_canon),
            rel,
            AgentId(1),
            LockKind::Exclusive,
        )
        .expect("agent 1 locks repo-a src/lib.rs");
    locks
        .try_acquire_in_repo(
            "repo-b",
            Some(&repo_b_canon),
            rel,
            AgentId(2),
            LockKind::Exclusive,
        )
        .expect("agent 2 locks repo-b src/lib.rs independently");

    assert_eq!(
        locks.holder_in_repo("repo-a", Some(&repo_a_canon), rel),
        Some((AgentId(1), LockKind::Exclusive))
    );
    assert_eq!(
        locks.holder_in_repo("repo-b", Some(&repo_b_canon), rel),
        Some((AgentId(2), LockKind::Exclusive))
    );
    // Same-repo normalized alias MUST collide.
    let conflict = locks
        .try_acquire_in_repo(
            "repo-a",
            Some(&repo_a_canon),
            Path::new("./src/../src/lib.rs"),
            AgentId(3),
            LockKind::Exclusive,
        )
        .unwrap_err();
    assert!(matches!(conflict, LockConflict::ExclusivelyHeld { .. }));

    // 2. Traversal / escape / unregistered selectors fail closed.
    let traversal = format!("{}/../{}", repo_a_canon.display(), "escape");
    assert!(
        resolve_effective_repo_from_stores(
            &repo_a_canon,
            "repo-a",
            &user_store,
            &legacy_store,
            Some("chaos-dual"),
            Some("repo-a"),
            Some(&traversal),
        )
        .is_err(),
        "parent-directory traversal must fail closed"
    );
    assert!(
        resolve_effective_repo_from_stores(
            &repo_a_canon,
            "repo-a",
            &user_store,
            &legacy_store,
            Some("chaos-dual"),
            Some("repo-a"),
            Some(&repo_b_canon.display().to_string()),
        )
        .is_err(),
        "root_path escaping repo-a into repo-b must fail closed"
    );
    assert!(
        resolve_effective_repo_from_stores(
            &repo_a_canon,
            "repo-a",
            &user_store,
            &legacy_store,
            Some("chaos-dual"),
            Some("repo-a"),
            Some(&outsider_dir.path().display().to_string()),
        )
        .is_err(),
        "outsider root_path must fail closed"
    );
    assert!(
        resolve_effective_repo_from_stores(
            &repo_a_canon,
            "repo-a",
            &user_store,
            &legacy_store,
            None,
            Some("unknown-repo"),
            None,
        )
        .is_err(),
        "unregistered repository_id must fail closed"
    );
    assert!(is_repo_mutating_tool("vox_write_file"));
    assert!(is_repo_mutating_tool("vox_delete_file"));
    assert!(is_repo_mutating_tool("vox_jj_op_restore"));
    assert!(!is_repo_mutating_tool("vox_git_status"));
    assert!(!is_repo_mutating_tool("vox_checkpoint_list"));

    // CapsuleRepoMode::ReadOnly blocks mutating tools on Repo B while allowing Repo A.
    let ctx_a = resolve_effective_repo_from_stores(
        &repo_a_canon,
        "repo-a",
        &user_store,
        &legacy_store,
        Some("chaos-dual"),
        Some("repo-a"),
        None,
    )
    .expect("resolve repo-a");
    let ctx_b = resolve_effective_repo_from_stores(
        &repo_b_canon,
        "repo-b",
        &user_store,
        &legacy_store,
        Some("chaos-dual"),
        Some("repo-b"),
        None,
    )
    .expect("resolve repo-b");
    assert_eq!(ctx_a.access_mode, CapsuleRepoMode::WorkspaceIsolated);
    assert_eq!(ctx_b.access_mode, CapsuleRepoMode::ReadOnly);
    for tool in ["vox_write_file", "vox_delete_file", "vox_jj_op_restore"] {
        assert!(
            ctx_b.access_mode == CapsuleRepoMode::ReadOnly && is_repo_mutating_tool(tool),
            "ReadOnly binding on repo-b must block mutating tool '{tool}'"
        );
        assert!(
            ctx_a.access_mode != CapsuleRepoMode::ReadOnly,
            "WorkspaceIsolated binding on repo-a must permit mutating tool '{tool}'"
        );
    }

    // 3. Concurrent resolution and real try_acquire_in_repo / release_in_repo contention
    // on identical relative paths across Repo A & Repo B never cross-contaminate.
    let contention_rel = Path::new("src/contended.rs");
    let active_a = Arc::new(AtomicUsize::new(0));
    let active_b = Arc::new(AtomicUsize::new(0));
    let wins_a = Arc::new(AtomicUsize::new(0));
    let wins_b = Arc::new(AtomicUsize::new(0));
    let mut handles = Vec::new();
    for i in 0..16usize {
        let user_store = Arc::clone(&user_store);
        let legacy_store = Arc::clone(&legacy_store);
        let locks = Arc::clone(&locks);
        let root_a = repo_a_canon.clone();
        let root_b = repo_b_canon.clone();
        let active_a = Arc::clone(&active_a);
        let active_b = Arc::clone(&active_b);
        let wins_a = Arc::clone(&wins_a);
        let wins_b = Arc::clone(&wins_b);
        handles.push(tokio::spawn(async move {
            let is_a = i % 2 == 0;
            let agent_id = AgentId(100 + i as u64);
            let (rid, expected_root, expected_mode, expected_holder, my_active, my_wins) = if is_a
            {
                (
                    "repo-a",
                    root_a,
                    CapsuleRepoMode::WorkspaceIsolated,
                    AgentId(1),
                    active_a,
                    wins_a,
                )
            } else {
                (
                    "repo-b",
                    root_b,
                    CapsuleRepoMode::ReadOnly,
                    AgentId(2),
                    active_b,
                    wins_b,
                )
            };
            for _ in 0..25 {
                let ctx = resolve_effective_repo_from_stores(
                    &expected_root,
                    rid,
                    &user_store,
                    &legacy_store,
                    Some("chaos-dual"),
                    Some(rid),
                    None,
                )
                .expect("resolve effective repo");
                assert_eq!(ctx.project_id.as_deref(), Some("chaos-dual"));
                assert_eq!(ctx.repository_id, rid);
                assert_eq!(ctx.repo_root, expected_root);
                assert_eq!(ctx.access_mode, expected_mode);
                if ctx.access_mode == CapsuleRepoMode::ReadOnly {
                    assert!(is_repo_mutating_tool("vox_write_file"));
                }
                assert_eq!(
                    locks.holder_in_repo(rid, Some(&expected_root), Path::new("src/lib.rs")),
                    Some((expected_holder, LockKind::Exclusive))
                );

                match locks.try_acquire_in_repo(
                    rid,
                    Some(&expected_root),
                    contention_rel,
                    agent_id,
                    LockKind::Exclusive,
                ) {
                    Ok(()) => {
                        assert_eq!(
                            my_active.fetch_add(1, Ordering::SeqCst),
                            0,
                            "mutual exclusion violated for ({rid}, {})",
                            contention_rel.display()
                        );
                        tokio::task::yield_now().await;
                        assert_eq!(
                            locks.holder_in_repo(rid, Some(&expected_root), contention_rel),
                            Some((agent_id, LockKind::Exclusive))
                        );
                        my_wins.fetch_add(1, Ordering::Relaxed);
                        my_active.fetch_sub(1, Ordering::SeqCst);
                        locks.release_in_repo(rid, Some(&expected_root), contention_rel, agent_id);
                    }
                    Err(LockConflict::ExclusivelyHeld { holder, .. }) => {
                        assert_eq!(
                            holder.0 % 2,
                            agent_id.0 % 2,
                            "cross-repo lock conflict detected: {agent_id:?} collided with {holder:?} on {rid}"
                        );
                    }
                    Err(other) => panic!("unexpected lock conflict on {rid}: {other:?}"),
                }
                tokio::task::yield_now().await;
            }
        }));
    }
    for h in handles {
        h.await.expect("concurrent worker panicked");
    }
    assert!(
        wins_a.load(Ordering::Relaxed) > 0,
        "repo-a workers must acquire contended lock at least once"
    );
    assert!(
        wins_b.load(Ordering::Relaxed) > 0,
        "repo-b workers must acquire contended lock at least once"
    );
    assert!(!locks.is_locked_in_repo("repo-a", Some(&repo_a_canon), contention_rel));
    assert!(!locks.is_locked_in_repo("repo-b", Some(&repo_b_canon), contention_rel));

    // Releasing repo-a lock never drops repo-b lock.
    locks.release_in_repo("repo-a", Some(&repo_a_canon), rel, AgentId(1));
    assert!(!locks.is_locked_in_repo("repo-a", Some(&repo_a_canon), rel));
    assert!(locks.is_locked_in_repo("repo-b", Some(&repo_b_canon), rel));
}
