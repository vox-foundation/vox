//! Sibling workspace auto-rebase, stale-workspace recovery, and two-tab
//! `ConflictResolutionTask` spawning (`COORD-04`, `COORD-05`).

use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use vox_orchestrator_types::TaskPriority;
#[cfg(feature = "jj")]
use vox_vcs::{JjActorHandle, JjChangeId, JjCommitId, WorkspaceFreshnessStatus};

/// Scoped, urgent task emitted whenever a materialized `jj` algebraic conflict
/// requires resolution carrying full intent context from both Project Tabs.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ConflictResolutionTask {
    pub repository_id: String,
    pub tab_a_project: String,
    pub tab_b_project: String,
    pub tab_a_intent: String,
    pub tab_b_intent: String,
    pub conflicted_path: PathBuf,
    pub conflict_sides: Vec<String>,
    pub jj_change_id: String,
    pub priority: TaskPriority,
}

/// Description of one sibling Project Tab workspace to rebase onto a landed commit.
#[cfg(feature = "jj")]
#[derive(Clone, Debug)]
pub struct SiblingWorkspaceSpec {
    pub repository_id: String,
    pub project_id: String,
    pub intent: String,
    pub source_commit: JjCommitId,
    pub handle: JjActorHandle,
}

/// Outcome for one sibling workspace that rebased without conflicts.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RebasedCleanEntry {
    pub repository_id: String,
    pub project_id: String,
    pub new_change_id: String,
    pub new_commit_id: String,
    pub was_stale: bool,
}

/// Inspect read-only conflicts on `handle` and materialize urgent
/// [`ConflictResolutionTask`]s carrying both tabs' intent context.
#[cfg(feature = "jj")]
pub async fn detect_and_spawn_conflict_tasks(
    repository_id: &str,
    tab_a_project: &str,
    tab_a_intent: &str,
    tab_b_project: &str,
    tab_b_intent: &str,
    handle: &JjActorHandle,
) -> Result<Vec<ConflictResolutionTask>, String> {
    let conflicts = handle
        .readonly_conflicts()
        .await
        .map_err(|e| format!("readonly_conflicts({repository_id}): {e}"))?;
    if conflicts.is_empty() {
        return Ok(Vec::new());
    }
    let rev = handle
        .current_revision()
        .await
        .map_err(|e| format!("current_revision({repository_id}): {e}"))?;
    let JjChangeId(change_id) = rev.change_id;

    Ok(conflicts
        .into_iter()
        .map(|c| ConflictResolutionTask {
            repository_id: repository_id.to_owned(),
            tab_a_project: tab_a_project.to_owned(),
            tab_b_project: tab_b_project.to_owned(),
            tab_a_intent: tab_a_intent.to_owned(),
            tab_b_intent: tab_b_intent.to_owned(),
            conflicted_path: c.path,
            conflict_sides: c.sides,
            jj_change_id: change_id.clone(),
            priority: TaskPriority::Urgent,
        })
        .collect())
}

/// Rebase every sibling workspace onto `landed_dest_commit`, run `update_stale`,
/// and partition results into clean rebases and urgent conflict-resolution tasks.
#[cfg(feature = "jj")]
pub async fn rebase_siblings_and_collect_conflicts(
    tab_a_project: &str,
    tab_a_intent: &str,
    landed_dest_commit: &JjCommitId,
    siblings: &[SiblingWorkspaceSpec],
) -> Result<(Vec<RebasedCleanEntry>, Vec<ConflictResolutionTask>), String> {
    let mut rebased_clean = Vec::new();
    let mut conflict_tasks = Vec::new();

    for sib in siblings {
        let freshness = sib
            .handle
            .update_stale()
            .await
            .map_err(|e| format!("update_stale({}): {e}", sib.project_id))?;
        let was_stale = matches!(
            freshness,
            WorkspaceFreshnessStatus::Updated | WorkspaceFreshnessStatus::Stale
        );
        let report = sib
            .handle
            .rebase_onto(&sib.source_commit.0, &landed_dest_commit.0)
            .await
            .map_err(|e| format!("rebase_onto({}): {e}", sib.project_id))?;

        let spawned = detect_and_spawn_conflict_tasks(
            &sib.repository_id,
            tab_a_project,
            tab_a_intent,
            &sib.project_id,
            &sib.intent,
            &sib.handle,
        )
        .await?;

        if spawned.is_empty() {
            rebased_clean.push(RebasedCleanEntry {
                repository_id: sib.repository_id.clone(),
                project_id: sib.project_id.clone(),
                new_change_id: report.new_revision.change_id.0,
                new_commit_id: report.new_revision.commit_id.0,
                was_stale,
            });
        } else {
            conflict_tasks.extend(spawned);
        }
    }

    Ok((rebased_clean, conflict_tasks))
}

#[cfg(all(test, feature = "jj"))]
mod tests {
    use super::*;
    use vox_vcs::{SnapshotPolicy, WorkspaceKey, spawn_jj_actor};

    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn overlapping_rebase_spawns_urgent_two_tab_conflict_task() {
        let root_dir = tempfile::tempdir().unwrap();
        let shared = root_dir.path().join("shared.txt");
        std::fs::write(&shared, "line-1-base\n").unwrap();

        let h_a = spawn_jj_actor(root_dir.path().to_path_buf()).unwrap();
        let base_rev = h_a
            .snapshot_with_policy(Some("base"), false, SnapshotPolicy::default())
            .await
            .unwrap();

        // Add sibling workspace for Tab B at the base commit.
        let ws_b_dir = root_dir.path().join("ws-b");
        std::fs::create_dir_all(&ws_b_dir).unwrap();
        let ws_b_key = WorkspaceKey::new("beta", "shared", "s1").unwrap();
        let _ws_b_base = h_a.add_workspace(ws_b_key, ws_b_dir.clone()).await.unwrap();
        let h_b = spawn_jj_actor(ws_b_dir.clone()).unwrap();

        // Tab A edits line 1 and commits.
        std::fs::write(&shared, "line-1-from-tab-a\n").unwrap();
        let rev_a = h_a
            .snapshot_with_policy(Some("tab-a-edit"), false, SnapshotPolicy::default())
            .await
            .unwrap();

        // Tab B independently edits the same line in its own workspace.
        std::fs::write(ws_b_dir.join("shared.txt"), "line-1-from-tab-b\n").unwrap();
        let rev_b = h_b
            .snapshot_with_policy(Some("tab-b-edit"), false, SnapshotPolicy::default())
            .await
            .unwrap();
        assert_ne!(rev_b.commit_id, base_rev.commit_id);

        let siblings = vec![SiblingWorkspaceSpec {
            repository_id: "shared-repo".into(),
            project_id: "proj-beta".into(),
            intent: "Update greeting for Beta".into(),
            source_commit: rev_b.commit_id,
            handle: h_b,
        }];

        let (clean, tasks) = rebase_siblings_and_collect_conflicts(
            "proj-alpha",
            "Rename greeting for Alpha",
            &rev_a.commit_id,
            &siblings,
        )
        .await
        .unwrap();

        assert!(clean.is_empty(), "expected conflict, got clean={clean:?}");
        assert_eq!(tasks.len(), 1);
        let task = &tasks[0];
        assert_eq!(task.priority, TaskPriority::Urgent);
        assert_eq!(task.tab_a_intent, "Rename greeting for Alpha");
        assert_eq!(task.tab_b_intent, "Update greeting for Beta");
        assert_eq!(task.conflicted_path, PathBuf::from("shared.txt"));
        assert!(task.conflict_sides.len() >= 2);
        assert!(!task.jj_change_id.is_empty());
    }
}
