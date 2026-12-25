//! Live Doubt-Driven Development (DDD) Chaos Acceptance Suite for v12.4
//! (`DDD-01`, `DDD-02`, `DDD-03`).
//!
//! Scenarios A & B run live against real temporary colocated `.git`/`.jj`
//! repositories (`#[cfg(feature = "jj")]`) with zero mocks. Scenario C runs
//! against the live `PityDispatcher` + `PityFairQueue` under continuous load.

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use vox_orchestrator::pity_dispatcher::{
    DispatchSubmitRequest, NodeResidencySnapshot, PityDispatcher, TaskPrivacyPolicy,
};
use vox_orchestrator_queue::pity_queue::QueuePityPolicy;
use vox_orchestrator_types::project_capsule::{AgentSourceKind, ProjectPriorityTier};

#[cfg(feature = "jj")]
mod jj_scenarios {
    use super::*;
    use std::path::{Path, PathBuf};
    use vox_orchestrator::conflict_workflow::{
        SiblingWorkspaceSpec, rebase_siblings_and_collect_conflicts,
    };
    use vox_orchestrator::cross_repo_stack::{CrossRepoChangeStack, StackRepoEntry};
    use vox_orchestrator::project_coordinator::ProjectCoordinator;
    use vox_orchestrator_types::TaskPriority;
    use vox_vcs::{
        BookmarkFirewallPolicy, JjRevisionMeta, PromotionGateProof, ResolveStrategy,
        SnapshotPolicy, VcsBackend, WorkspaceKey, spawn_jj_actor,
    };

    async fn init_colocated_repo(
        name: &str,
    ) -> (tempfile::TempDir, StackRepoEntry, JjRevisionMeta) {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join(format!("{name}.txt"));
        std::fs::write(&file, format!("{name}-base\n")).unwrap();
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
        std::fs::write(&file, format!("{name}-feature\n")).unwrap();
        let feat_rev = handle
            .snapshot_with_policy(Some("feature"), false, SnapshotPolicy::default())
            .await
            .unwrap();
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
    async fn scenario_a_multi_repo_atomic_change_stack() {
        let (_dir_a, entry_a, _base_a) = init_colocated_repo("backend").await;
        let (_dir_b, entry_b, _base_b) = init_colocated_repo("frontend").await;

        let mut stack = CrossRepoChangeStack::new(vec![entry_a, entry_b]);
        stack
            .begin_stack_checkpoints("scenario-a-pre")
            .await
            .unwrap();
        let pre_a = stack.entries()[0].handle.current_revision().await.unwrap();
        let pre_b = stack.entries()[1].handle.current_revision().await.unwrap();

        // 1. Consumer gate fails -> zero bookmarks promoted, both rolled back.
        let preflight_err = stack
            .verify_and_promote(&|e| PromotionGateProof {
                commit_id: e.revision.commit_id.clone(),
                checks_passed: e.repository_id == "backend",
                conflicts_zero: true,
                fencing_epoch: 2,
            })
            .await
            .unwrap_err();
        println!(
            "[Scenario A][preflight-rollback] failed={} reverted={:?} rolled_back={:?} errors={:?}",
            preflight_err.failed_repo_id,
            preflight_err.promoted_then_reverted,
            preflight_err.rolled_back_repos,
            preflight_err.rollback_errors
        );
        assert_eq!(preflight_err.failed_repo_id, "frontend");
        assert!(preflight_err.promoted_then_reverted.is_empty());
        assert_eq!(preflight_err.rolled_back_repos, vec!["backend", "frontend"]);
        assert!(preflight_err.rollback_errors.is_empty());
        assert_eq!(
            stack.entries()[0]
                .handle
                .current_revision()
                .await
                .unwrap()
                .commit_id,
            pre_a.commit_id
        );
        assert_eq!(
            stack.entries()[1]
                .handle
                .current_revision()
                .await
                .unwrap()
                .commit_id,
            pre_b.commit_id
        );

        // 2. Second-repo promotion failure after backend promoted -> backend also rolled back.
        let partial_err = stack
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
        println!(
            "[Scenario A][partial-promote-rollback] failed={} reverted={:?} rolled_back={:?}",
            partial_err.failed_repo_id,
            partial_err.promoted_then_reverted,
            partial_err.rolled_back_repos
        );
        assert_eq!(partial_err.promoted_then_reverted, vec!["backend"]);
        assert_eq!(partial_err.rolled_back_repos, vec!["backend", "frontend"]);
        assert!(partial_err.rollback_errors.is_empty());

        // 3. Green run -> both bookmarks advance cleanly.
        let receipt = stack
            .verify_and_promote(&|e| PromotionGateProof {
                commit_id: e.revision.commit_id.clone(),
                checks_passed: true,
                conflicts_zero: true,
                fencing_epoch: 4,
            })
            .await
            .unwrap();
        println!(
            "[Scenario A][promoted] repos={:?} ops={:?}",
            receipt.promoted_repos, receipt.op_ids
        );
        assert_eq!(receipt.promoted_repos, vec!["backend", "frontend"]);
        assert_eq!(receipt.op_ids.len(), 2);
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn scenario_b_shared_repo_dedup_autorebase_and_conflict_smoothing() {
        let dir = tempfile::tempdir().unwrap();
        let coord = ProjectCoordinator::new(dir.path(), 44_000, 4, true);

        // 1. Cross-tab dedup: Tab A + Tab B + external CLI execute identical analysis ONCE.
        let exec_count = Arc::new(AtomicUsize::new(0));
        let bus = coord.dedup_bus();
        let mut futs = Vec::new();
        for caller in ["tab-a", "tab-b", "cli-agent"] {
            let b = bus.clone();
            let c = exec_count.clone();
            futs.push(tokio::spawn(async move {
                let key = vox_orchestrator_queue::dedup_bus::WorkDedupKey::compute(
                    "shared",
                    "tree-scenario-b",
                    "ast_analysis",
                    "symbols",
                );
                b.execute_once(key, 1_000, 10_000, || async move {
                    let n = c.fetch_add(1, Ordering::SeqCst) + 1;
                    tokio::task::yield_now().await;
                    Ok(format!("result-from-{caller}-#{n}").into_bytes())
                })
                .await
                .unwrap()
            }));
        }
        let mut outputs = Vec::new();
        for f in futs {
            outputs.push(String::from_utf8(f.await.unwrap()).unwrap());
        }
        let count = exec_count.load(Ordering::SeqCst);
        println!("[Scenario B][dedup] executions={count} outputs={outputs:?}");
        assert_eq!(count, 1, "identical work must execute exactly once");

        // 2. Non-overlapping edits across 2 workspaces auto-rebase cleanly + update_stale.
        let repo_dir = dir.path().join("shared-repo");
        std::fs::create_dir_all(&repo_dir).unwrap();
        std::fs::write(repo_dir.join("alpha.txt"), "base-a\n").unwrap();
        std::fs::write(repo_dir.join("beta.txt"), "base-b\n").unwrap();
        std::fs::write(repo_dir.join("shared.txt"), "line-1-base\n").unwrap();

        let h_a = spawn_jj_actor(repo_dir.clone()).unwrap();
        let _base = h_a
            .snapshot_with_policy(Some("base"), false, SnapshotPolicy::default())
            .await
            .unwrap();

        let ws_b_dir = dir.path().join("ws-tab-b");
        std::fs::create_dir_all(&ws_b_dir).unwrap();
        let key_b = WorkspaceKey::new("beta", "shared", "s1").unwrap();
        h_a.add_workspace(key_b, ws_b_dir.clone()).await.unwrap();
        let h_b = spawn_jj_actor(ws_b_dir.clone()).unwrap();

        // Tab A edits alpha.txt; Tab B edits beta.txt (disjoint).
        std::fs::write(repo_dir.join("alpha.txt"), "tab-a-change\n").unwrap();
        let rev_a_disjoint = h_a
            .snapshot_with_policy(Some("tab-a-alpha"), false, SnapshotPolicy::default())
            .await
            .unwrap();
        std::fs::write(ws_b_dir.join("beta.txt"), "tab-b-change\n").unwrap();
        let rev_b_disjoint = h_b
            .snapshot_with_policy(Some("tab-b-beta"), false, SnapshotPolicy::default())
            .await
            .unwrap();

        let sib_disjoint = vec![SiblingWorkspaceSpec {
            repository_id: "shared".into(),
            project_id: "beta".into(),
            intent: "Update beta docs".into(),
            source_commit: rev_b_disjoint.commit_id,
            handle: h_b.clone(),
        }];
        let (clean, conflicts) = rebase_siblings_and_collect_conflicts(
            "alpha",
            "Update alpha API",
            &rev_a_disjoint.commit_id,
            &sib_disjoint,
        )
        .await
        .unwrap();
        println!(
            "[Scenario B][disjoint-rebase] clean={} conflicts={} details={:?}",
            clean.len(),
            conflicts.len(),
            conflicts
        );
        assert_eq!(clean.len(), 1);
        assert!(conflicts.is_empty());

        // 3. Overlapping edits materialize algebraic conflict -> Urgent ConflictResolutionTask -> clean resolve.
        std::fs::write(repo_dir.join("shared.txt"), "line-1-tab-a\n").unwrap();
        let rev_a_ov = h_a
            .snapshot_with_policy(Some("tab-a-shared"), false, SnapshotPolicy::default())
            .await
            .unwrap();
        std::fs::write(ws_b_dir.join("shared.txt"), "line-1-tab-b\n").unwrap();
        let rev_b_ov = h_b
            .snapshot_with_policy(Some("tab-b-shared"), false, SnapshotPolicy::default())
            .await
            .unwrap();

        let sib_ov = vec![SiblingWorkspaceSpec {
            repository_id: "shared".into(),
            project_id: "beta".into(),
            intent: "Beta updates shared greeting".into(),
            source_commit: rev_b_ov.commit_id,
            handle: h_b.clone(),
        }];
        let (_clean2, tasks) = rebase_siblings_and_collect_conflicts(
            "alpha",
            "Alpha updates shared greeting",
            &rev_a_ov.commit_id,
            &sib_ov,
        )
        .await
        .unwrap();
        println!(
            "[Scenario B][conflict-task] count={} path={:?} change_id={}",
            tasks.len(),
            tasks.first().map(|t| &t.conflicted_path),
            tasks.first().map(|t| t.jj_change_id.as_str()).unwrap_or("")
        );
        assert_eq!(tasks.len(), 1);
        assert_eq!(tasks[0].priority, TaskPriority::Urgent);
        assert_eq!(tasks[0].conflicted_path, PathBuf::from("shared.txt"));
        assert!(tasks[0].conflict_sides.len() >= 2);

        // Resolve cleanly and confirm zero remaining conflicts + colocated git metadata intact.
        let mut h_b_mut = h_b;
        h_b_mut
            .resolve(Path::new("shared.txt"), ResolveStrategy::TakeRight)
            .await
            .unwrap();
        assert!(h_b_mut.readonly_conflicts().await.unwrap().is_empty());
        let _reconciled = h_a.reconcile_colocated_git().await.unwrap();
    }
}

#[test]
fn scenario_c_pity_timer_starvation_prevention_under_load() {
    let policy = QueuePityPolicy {
        grace_window_ms: 2_000,
        starvation_ceiling_ms: 10_000,
        foreground_monopoly_cap: 0.75,
        monopoly_window_len: 20,
        ..QueuePityPolicy::default()
    };
    let mut dispatcher = PityDispatcher::new(policy.clone());
    dispatcher.enqueue(DispatchSubmitRequest {
        task_id: "bg-tab-2".into(),
        project_id: "tab-2".into(),
        agent_source: AgentSourceKind::UiTab,
        tier: ProjectPriorityTier::ActiveBackground,
        requested_model: Some("qwen3-coder".into()),
        privacy: TaskPrivacyPolicy::LocalOnly,
        enqueued_at_ms: 0,
    });
    dispatcher.enqueue(DispatchSubmitRequest {
        task_id: "batch-tab-3".into(),
        project_id: "tab-3".into(),
        agent_source: AgentSourceKind::Cron,
        tier: ProjectPriorityTier::ScheduledBatch,
        requested_model: Some("qwen3-coder".into()),
        privacy: TaskPrivacyPolicy::Balanced,
        enqueued_at_ms: 0,
    });

    let nodes = vec![
        NodeResidencySnapshot {
            node_id: "local-gpu-0".into(),
            is_local: true,
            resident_model: Some("qwen3-coder".into()),
            utilization: 0.65,
            available: true,
        },
        NodeResidencySnapshot {
            node_id: "lan-peer-1".into(),
            is_local: false,
            resident_model: None,
            utilization: 0.35,
            available: true,
        },
    ];

    let mut events = Vec::new();
    for tick in 0..24u64 {
        let now_ms = tick * 500;
        dispatcher.enqueue(DispatchSubmitRequest {
            task_id: format!("fg-tab-1-{tick}"),
            project_id: "tab-1".into(),
            agent_source: AgentSourceKind::UiTab,
            tier: ProjectPriorityTier::ForegroundInteractive,
            requested_model: Some("qwen3-coder".into()),
            privacy: TaskPrivacyPolicy::Balanced,
            enqueued_at_ms: now_ms,
        });
        let dec = dispatcher.dispatch_next(now_ms, &nodes).unwrap();
        println!(
            "[Scenario C][tick={tick:02} t={now_ms:5}ms] task={} proj={} tier={:?} wait={}ms pity={:.2} ceil={} target={:?}",
            dec.task_id,
            dec.project_id,
            dec.breakdown.tier,
            dec.breakdown.wait_ms,
            dec.breakdown.pity_bonus,
            dec.breakdown.ceiling_override,
            dec.target
        );
        events.push((now_ms, dec));
    }

    let tab2_ms = events
        .iter()
        .find(|(_, d)| d.task_id == "bg-tab-2")
        .map(|(ms, _)| *ms)
        .expect("bg-tab-2 must be dispatched");
    let tab3_ms = events
        .iter()
        .find(|(_, d)| d.task_id == "batch-tab-3")
        .map(|(ms, _)| *ms)
        .expect("batch-tab-3 must be dispatched");
    assert!(tab2_ms <= policy.starvation_ceiling_ms);
    assert!(tab3_ms <= policy.starvation_ceiling_ms);

    let fg_in_first_8 = events
        .iter()
        .take(8)
        .filter(|(_, d)| d.breakdown.tier == ProjectPriorityTier::ForegroundInteractive)
        .count();
    assert!(
        fg_in_first_8 as f64 / 8.0 <= policy.foreground_monopoly_cap,
        "foreground rolling share exceeded 0.75: {fg_in_first_8}/8"
    );
}
