---
phase: 703-multi-repo-project-capsule-and-coord-bus
plan: "02"
status: complete
completed: 2026-12-25
---

# 703-02 Summary — Cross-Repo Change Stack, Conflict Workflow, Project Coordinator, Pity Dispatcher & VCS Bridge

## Built
- [cross_repo_stack.rs](file:///Users/brbrainerd/dev/vox/crates/vox-orchestrator/src/cross_repo_stack.rs): `CrossRepoChangeStack` with two-phase `BookmarkFirewall` promotion, `begin_stack_checkpoints`, and full coordinated `op restore` rollback on both preflight failure and partial mid-stack promotion failure (`CDX-01`, `DDD-P9`).
- [conflict_workflow.rs](file:///Users/brbrainerd/dev/vox/crates/vox-orchestrator/src/conflict_workflow.rs): `ConflictResolutionTask`, `detect_and_spawn_conflict_tasks`, and `rebase_siblings_and_collect_conflicts` with `update_stale` recovery and urgent two-tab intent tasks (`COORD-04..05`).
- [project_coordinator.rs](file:///Users/brbrainerd/dev/vox/crates/vox-orchestrator/src/project_coordinator.rs): `capsule_to_record` / `capsule_from_record` fail-closed manifest conversions (`CDX-04`), `ProjectCoordinator` composing `ProjectCapsuleStore`, `EphemeralEnvAllocator`, `CrossTabIntentRegistry`, `SingleFlightDedupBus`, and read-only `jj` KB shard sync (`CAPSULE-03`).
- [pity_dispatcher.rs](file:///Users/brbrainerd/dev/vox/crates/vox-orchestrator/src/pity_dispatcher.rs): unified 5-source `PityDispatcher` with VRAM warm-affinity routing and Clutch privacy-safe target selection (`SCHED-01`, `SCHED-04..06`).
- [vcs_bridge.rs](file:///Users/brbrainerd/dev/vox/crates/vox-orchestrator/src/vcs_bridge.rs): thin facade wrapping `vox_vcs::JjActorHandle` under `#[cfg(feature = "jj")]` with `FeatureDisabled` stub otherwise (`CDX-05`).
- Exported all 5 modules + `#[cfg(feature = "jj")] pub use vox_vcs;` from [lib.rs](file:///Users/brbrainerd/dev/vox/crates/vox-orchestrator/src/lib.rs). Zero `Cargo.toml` changes.

## Verification
- `cargo test -p vox-orchestrator --lib -- cross_repo_stack conflict_workflow project_coordinator pity_dispatcher vcs_bridge`: **11 passed; 0 failed**.
  - `pity_dispatcher`: 4/4
  - `cross_repo_stack`: 3/3 (incl. `ddd_p9_partial_failure_rolls_back_all_repos_and_holds_bookmarks` & `ddd_p9_second_promotion_failure_rolls_back_first_promoted_bookmark`)
  - `project_coordinator`: 2/2
  - `conflict_workflow`: 1/1 (`overlapping_rebase_spawns_urgent_two_tab_conflict_task`)
  - `vcs_bridge`: 1/1
