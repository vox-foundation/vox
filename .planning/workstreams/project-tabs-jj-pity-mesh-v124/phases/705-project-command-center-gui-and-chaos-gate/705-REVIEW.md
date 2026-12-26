---
phase: 705-project-command-center-gui-and-chaos-gate
reviewed: 2026-12-25T11:52:00Z
depth: standard
files_reviewed: 35
files_reviewed_list:
  - crates/vox-vcs/src/types.rs
  - crates/vox-vcs/src/ignore_rules.rs
  - crates/vox-vcs/src/workspace_key.rs
  - crates/vox-vcs/src/jj_backend.rs
  - crates/vox-vcs/src/jj_workspace.rs
  - crates/vox-vcs/src/jj_curation.rs
  - crates/vox-vcs/src/jj_git_sync.rs
  - crates/vox-vcs/src/jj_actor.rs
  - crates/vox-orchestrator-types/src/project_capsule.rs
  - crates/vox-orchestrator-types/src/pity_types.rs
  - crates/vox-repository/src/project_capsule_store.rs
  - crates/vox-repository/src/ephemeral_env.rs
  - crates/vox-orchestrator-queue/src/intent_registry.rs
  - crates/vox-orchestrator-queue/src/dedup_bus.rs
  - crates/vox-orchestrator-queue/src/pity_queue.rs
  - crates/vox-orchestrator/src/cross_repo_stack.rs
  - crates/vox-orchestrator/src/conflict_workflow.rs
  - crates/vox-orchestrator/src/project_coordinator.rs
  - crates/vox-orchestrator/src/pity_dispatcher.rs
  - crates/vox-orchestrator/src/vcs_bridge.rs
  - crates/vox-orchestrator-mcp/src/project_jj_scheduler_tools.rs
  - crates/vox-orchestrator-mcp/src/permission_modes.rs
  - crates/vox-orchestrator-mcp/src/dispatch_domains/vcs_jj.rs
  - crates/vox-orchestrator-mcp/src/input_schemas/vcs_and_workspace.rs
  - crates/vox-cli/src/commands/vcs.rs
  - crates/vox-gui/ui/src/transport/projectTabsRpc.ts
  - crates/vox-gui/ui/src/components/project-tabs/JjChangeGraphPanel.tsx
  - crates/vox-gui/ui/src/components/project-tabs/PitySchedulerTelemetryStrip.tsx
  - crates/vox-gui/ui/src/components/project-tabs/ProjectCommandCenterPanel.tsx
  - crates/vox-gui/ui/src/components/project-tabs/ProjectTabContext.tsx
  - crates/vox-gui/ui/src/components/project-tabs/ProjectTabsBar.tsx
  - crates/vox-gui/ui/src/components/project-tabs/WhatWhyTooltip.tsx
  - crates/vox-gui/ui/src/components/project-tabs/WorkspaceMatrixCard.tsx
  - crates/vox-gui/ui/src/components/surfaces/Repository/RepositoryView.tsx
  - crates/vox-gui/ui/src/components/surfaces/Repository/RepositoryProbeGrid.tsx
findings:
  critical: 8
  warning: 16
  info: 6
  total: 30
status: issues_found
---

# Phase 705: Code Review Report (Milestone v12.4 Consolidated)

**Reviewed:** 2026-12-25T11:52:00Z
**Depth:** standard
**Files Reviewed:** 35 (plus 11 cross-referenced guard/manifest files)
**Status:** issues_found

## Summary

Two independent read-only adversarial reviews (`code-reviewer` + `security-auditor`) audited all 35 milestone `v12.4` source files across `vox-vcs`, `vox-orchestrator-types`, `vox-repository`, `vox-orchestrator-queue`, `vox-orchestrator`, `vox-orchestrator-mcp`, `vox-cli`, and `vox-gui/ui`. Every finding below was verified directly against disk source.

Key positives: `dedup_bus.rs` and `project_coordinator.rs` route hashing exclusively through `vox_crypto::secure_hash`; `vox-vcs` contains zero banned crypto imports and isolates `jj-lib` cleanly; `vcs.rs` performs zero shell/subprocess calls; `RISK_CLASSES` matches `permission-modes.v2.yaml` with zero alias bypasses; and `projectTabsRpc.ts` uses `callHonestMcpTool` with honest preview gating.

## Narrative Findings (AI reviewer)

## Critical Issues

### CR-01: `vox_jj_op_restore` omitted from `HISTORY_REWRITE_TOOLS` safety floor (agent self-approval bypass)
**File:** `crates/vox-orchestrator/src/oversight/floor.rs:64-65`, `contracts/orchestration/permission-modes.v2.yaml:147-156`
**Issue:** `vox_jj_op_restore` sets `always_requires_approval: true` in `RISK_CLASSES`, but has `floor: null` in `permission-modes.v2.yaml` and is missing from `HISTORY_REWRITE_TOOLS`. `floor_gate::refuse_agent_floor_resolution` therefore allows an in-process agent calling `vox_resolve_approval` to self-approve its own repo-wide `op restore`.
**Fix:** Add `"vox_jj_op_restore"` to `HISTORY_REWRITE_TOOLS` in `floor.rs`, set `floor: history_rewrite` and add it under `floor_categories[history_rewrite].tools` in `permission-modes.v2.yaml`, and add a regression test.

### CR-02: `restore_checkpoint` and `undo` never commit a new operation head to `op_heads_store`
**File:** `crates/vox-vcs/src/jj_curation.rs:326-361`, `crates/vox-vcs/src/jj_backend.rs:453-517`
**Issue:** Both methods call `load_at(&target_op)` + `workspace.check_out(restored_op_id, ...)` and assign `st.repo = restored` in memory without committing a new transaction advancing `op_heads_store`. Any subsequent `reload_at_head()`, sibling handle, or fresh `JjBackend::open()` continues to observe the promoted bookmark. Also `jj_backend.rs:491` replaces `*repo` before `check_out`.
**Fix:** Reload at head, start a transaction, call `tx.repo_mut().set_view(target_repo.view().store_view().clone())`, commit the transaction, check out the restored wc commit against `new_repo.op_id()`, and swap `st.repo = new_repo` last. Verify the bookmark target itself reverted in `cross_repo_stack.rs`.

### CR-03: Lost-wakeup deadlock in `SingleFlightDedupBus::execute_once`
**File:** `crates/vox-orchestrator-queue/src/dedup_bus.rs:106-145`
**Issue:** Waiters clone `Arc<Notify>`, drop the mutex, and only then call `notify.notified().await`. `Notify::notify_waiters()` does not store permits for unregistered futures, so a leader completing between drop and await deadlocks waiters forever.
**Fix:** Register `let mut notified = Box::pin(notify.clone().notified_owned()); notified.as_mut().enable();` while holding the mutex before dropping it.

### CR-04: `PityDispatcher` `task_id` privacy collision leaks `LocalOnly` tasks to `CloudBurst`
**File:** `crates/vox-orchestrator/src/pity_dispatcher.rs:138-147, 163-180, 268-272`
**Issue:** Storing privacy in a `HashMap<String, TaskPrivacyPolicy>` keyed by caller-supplied `task_id` allows a second enqueue with the same `task_id` and `Balanced`/`Genius` privacy to overwrite a pending `LocalOnly` task's policy. Also `peek_queue` passes `requested_model = None` into `choose_target`, diverging from `dispatch_next`.
**Fix:** Key privacy and model maps by a monotonic internal sequence ID (or embed on `QueueTask`), enforce finite `utilization` so `NaN` cannot trigger `CloudBurst`, and pass the task's actual `requested_model` in `peek_queue`.

### CR-05: Dead `#[cfg(feature = "jj")]` branch in `vox_jj_workspace_status` (`unexpected_cfgs`)
**File:** `crates/vox-orchestrator-mcp/src/project_jj_scheduler_tools.rs:113-158`
**Issue:** `vox-orchestrator-mcp/Cargo.toml` defines no `jj` feature, so `#[cfg(feature = "jj")]` is permanently dead code and emits `unexpected_cfgs` warnings.
**Fix:** Remove the `#[cfg(feature = "jj")]` split in `project_jj_scheduler_tools.rs` and handle `vcs_bridge::VcsBridgeError::FeatureDisabled` at runtime (or add `workspace_status` helper in `vcs_bridge.rs`).

### CR-06: Wire schema mismatch between `projectTabsRpc.ts` and MCP handlers/schemas
**File:** `crates/vox-gui/ui/src/transport/projectTabsRpc.ts:325-390`, `crates/vox-orchestrator-mcp/src/project_jj_scheduler_tools.rs:85-188`, `crates/vox-orchestrator-mcp/src/input_schemas/vcs_and_workspace.rs:230-246`
**Issue:** `upsertProjectCapsule`, `fetchJjWorkspaceStatus`, `restoreJjCheckpoint`, and `fetchPitySchedulerStatus` mismatch the backend request/response shapes; critically, `restoreJjCheckpoint` sends `{ repository_id, op_id }` while `jj_op_restore` ignores `repository_id` entirely (risking restoring the wrong repo if schema enforcement is off).
**Fix:** Align request/response mappings in `projectTabsRpc.ts` and validate `repository_id` matches `state.repository.repository_id` in `jj_op_restore` (plus allow optional `repository_id` / `project_id` in schemas where appropriate).

### CR-07: `update_stale` creates spurious recovery commits for `Updated` / `SiblingOperation`
**File:** `crates/vox-vcs/src/jj_workspace.rs:399-467`
**Issue:** `check_freshness` drops `locked` without calling `finish`, and `update_stale` invokes `create_and_check_out_recovery_commit` for every status other than `Fresh` (including `Updated` and `SiblingOperation`).
**Fix:** Match `WorkingCopyFreshness` variants directly in `update_stale`, calling `locked.finish(op_id)` for `Updated`, only calling `create_and_check_out_recovery_commit` for `WorkingCopyStale`, and updating checkout op cleanly for `SiblingOperation`.

### CR-08: React Rules of Hooks violation in `RepositoryView`
**File:** `crates/vox-gui/ui/src/components/surfaces/Repository/RepositoryView.tsx:131-139, 206`
**Issue:** `useLabel('repo-harness')` is called conditionally inside `if (condensed)` and again unconditionally below. Toggling `condensed` crashes React.
**Fix:** Hoist `const repoHarnessLabel = useLabel('repo-harness');` above `if (condensed)` and reuse it in both branches.

## Warnings

### WR-01: `BookmarkFirewallPolicy::is_protected` wildcard overlap, multi-wildcard, case & ref-prefix bypass
**File:** `crates/vox-vcs/src/types.rs:91-131`, `crates/vox-vcs/src/jj_workspace.rs:473-507`
**Issue:** `pat.split_once('*')` fails on multi-wildcard patterns, does not guard `bookmark.len() >= prefix.len() + suffix.len()`, allows single `*` to cross `/`, skips case-folding / `refs/heads/` stripping / trim checks, and `promote_bookmark` doesn't verify `!commit.tree().has_conflict()` on the engine side.
**Fix:** Normalize bookmark (reject empty/control/whitespace, strip `refs/heads/`, ASCII lowercase for matching), implement proper segment-aware glob matching, and assert `!commit.tree().has_conflict()` in `promote_bookmark`.

### WR-02: `CrossRepoChangeStack` conflict-checks WC instead of target commit; missing `checkpoint_op` preflight & public fault hook
**File:** `crates/vox-orchestrator/src/cross_repo_stack.rs:79-205`
**Issue:** Phase 1 checks `readonly_conflicts()` (working copy) instead of `entry.revision.commit_id`, skips checking `entry.checkpoint_op.is_some()` and `proof.commit_id == entry.revision.commit_id` in Phase 1, and exposes `verify_and_promote_with_fault` unconditionally.
**Fix:** Verify `entry.checkpoint_op.is_some()`, unique `repository_id`s, and `proof.commit_id == entry.revision.commit_id` in Phase 1; check conflicts on the target revision (or enforce WC == target); gate fault injection behind `#[cfg(any(test, feature = "test-support"))]`.

### WR-03: `vox_project_capsule_upsert` / `capsule_from_record` missing bounds & path/bookmark safeguards
**File:** `crates/vox-orchestrator/src/project_coordinator.rs:111-150`, `crates/vox-orchestrator-mcp/src/input_schemas/vcs_and_workspace.rs:233-246`
**Issue:** Allows empty `protected_bookmarks`, duplicate `repository_id`s, unbounded `scoped_instructions`, missing `project_id` regex / `repo_bindings` item schema.
**Fix:** Enforce unique `repository_id`s, non-empty `protected_bookmarks` fallback (always retain `"main"`), bounded `scoped_instructions`, and tighten JSON schema pattern/item constraints.

### WR-04: `ProjectCapsuleStore::save` predictable temp file race & `list()` abort on corrupt JSON
**File:** `crates/vox-repository/src/project_capsule_store.rs:92-170`
**Issue:** Temp file `.{slug}.json.tmp.{pid}` collides across concurrent in-process writers; `list()` aborts entirely on one corrupt file and doesn't verify `rec.slug == stem`; `mount_repo` skips validation.
**Fix:** Add monotonic atomic counter to temp filename (with `create_new(true)` cleanup on error), skip symlinks and verify `rec.slug == stem` in `list()`, skip corrupt entries safely, and reject empty `repository_id`/bookmark/`root_path` in `mount_repo`.

### WR-05: `WorkspaceKey` delimiter collision & unvalidated `Deserialize` on `ProjectId` / `WorkspaceKey`
**File:** `crates/vox-vcs/src/workspace_key.rs:32-64`, `crates/vox-orchestrator-types/src/project_capsule.rs:25-26`, `crates/vox-vcs/src/jj_workspace.rs:285-351`
**Issue:** `("a", "b-c", "d")` and `("a-b", "c", "d")` both map to `"ws-a-b-c-d"`; `Deserialize` bypasses validation on `ProjectId` and `WorkspaceKey`; `add_workspace` doesn't clean up registered workspace on `check_out` failure.
**Fix:** Append a short `vox_crypto::secure_hash` suffix (Wait: zero `vox-crypto` edge in `vox-vcs`? Use length-prefixed/unambiguous separator or deterministic FNV-free encoding — e.g. `ws-<p>-<r>-<s>-<plen>-<rlen>` or disallow colliding names with explicit format) and re-validate in `jj_workspace_name()` / `add_workspace`. Roll back `remove_workspace` if `check_out` fails.

### WR-06: `JjBackend::{snapshot, undo, conflicts, create_branch}` hardcode `WorkspaceName::DEFAULT`
**File:** `crates/vox-vcs/src/jj_backend.rs:292, 455, 526, 645`
**Issue:** Ignores `st.workspace.workspace_name()` when opened via `open_named_workspace`.
**Fix:** Replace `WorkspaceName::DEFAULT.to_owned()` with `st.workspace.workspace_name().to_owned()` in all four methods.

### WR-07: `open_named_workspace` ignores `_ws_name`
**File:** `crates/vox-vcs/src/jj_workspace.rs:64-86`
**Issue:** Does not assert loaded workspace name matches requested `ws_name`.
**Fix:** Return `Err(VcsError::Unavailable(...))` if `workspace.workspace_name().as_str() != ws_name`.

### WR-08: `SingleFlightDedupBus` ambiguous `\0` delimiter & pre-execution TTL
**File:** `crates/vox-orchestrator-queue/src/dedup_bus.rs:20-34, 121-127`
**Issue:** Single `0x00` separator allows embedded-NUL collisions; TTL uses `now_ms` before `work().await`.
**Fix:** Length-prefix every field before `vox_crypto::secure_hash` and evict expired entries when inserting.

### WR-09: `PityFairQueue` monopoly cap off-by-one, ceiling tiebreak & `window < 4`
**File:** `crates/vox-orchestrator-queue/src/pity_queue.rs:124-135, 164-210`
**Issue:** `fg_count + 1` over-counts when evicting an older FG entry; `throttle_fg` applies even when both entries have `ceiling_override == true`; `recent_tiers.len() < 4` disables cap when `monopoly_window_len < 4`; non-finite `powf` is unclamped.
**Fix:** Account for evicted front entry, skip `throttle_fg` for ceiling-expired ties (oldest-first), use `window.min(4)`, and clamp `pity_bonus` to finite values.

### WR-10: `CrossTabIntentRegistry` cross-source hijack & expired `renew`
**File:** `crates/vox-orchestrator-queue/src/intent_registry.rs:77-135`
**Issue:** `same_holder` omits `agent_source`; `renew` doesn't reject already-expired leases at `now_ms`; expired leases aren't pruned on `acquire`.
**Fix:** Include `agent_source` in `same_holder`, check `lease.expires_at_ms > now_ms` in `renew`, and prune expired entries on `acquire`.

### WR-11: `conflict_workflow` calls `update_stale` after `rebase_onto`
**File:** `crates/vox-orchestrator/src/conflict_workflow.rs:95-115`
**Issue:** Running `update_stale` after `rebase_onto` risks recording pre-rebase working-copy files on top of the rebased commit.
**Fix:** Call `update_stale()` before `rebase_onto()`.

### WR-12: `ProjectCoordinator::sync_scoped_kb_shards` picks a non-deterministic handle
**File:** `crates/vox-orchestrator/src/project_coordinator.rs:348-353`
**Issue:** `HashMap::iter().find(...)` selects an arbitrary `agent_slot`, making `revision_digest`/`shard_id` unstable across runs.
**Fix:** Select the lexicographically smallest `agent_slot`.

### WR-13: `EphemeralEnvAllocator` allows `ports_per_slot == 0` and unchecked `u16` cast
**File:** `crates/vox-repository/src/ephemeral_env.rs:42-73`
**Issue:** `ports_per_slot == 0` causes overlapping port ranges across every slot; `slot_index as u16` truncates silently.
**Fix:** Return error when `ports_per_slot == 0` and use `u16::try_from(slot_index)`.

### WR-14: `crates/vox-cli/src/commands/vcs.rs` mutates before bailing on `--push`
**File:** `crates/vox-cli/src/commands/vcs.rs:113-135`
**Issue:** `VcsAction::Merge { push: true }` executes `rebase_onto` before returning `Err("push must pass BookmarkFirewall gates first")`.
**Fix:** Move `if push { bail!(...); }` before `rebase_onto`.

### WR-15: Stale async race on rapid Project Tab switching & swallowed restore errors
**File:** `crates/vox-gui/ui/src/components/project-tabs/ProjectCommandCenterPanel.tsx:44-88`, `crates/vox-gui/ui/src/components/project-tabs/WorkspaceMatrixCard.tsx:34-44`
**Issue:** Rapid Tab A → B switches allow slower Tab A responses to overwrite Tab B; `handleRestoreCheckpoint` swallows errors so `WorkspaceMatrixCard` closes the confirmation dialog even on failure.
**Fix:** Add a request sequence guard (`useRef`) in `ProjectCommandCenterPanel`, rethrow from `handleRestoreCheckpoint`, and catch/display inline error inside `WorkspaceMatrixCard` while keeping the dialog open on error.

### WR-16: `ProjectTabsBar` missing roving `tabIndex` & arrow-key navigation
**File:** `crates/vox-gui/ui/src/components/project-tabs/ProjectTabsBar.tsx:52-75`
**Issue:** `role="tablist"` lacks ArrowLeft/ArrowRight/Home/End keyboard handling and roving `tabIndex`.
**Fix:** Add `tabIndex={active ? 0 : -1}` and `onKeyDown` handler cycling tabs on arrow/Home/End keys.

## Info

### IN-01: Dead helper `_prefix_matcher_check` in `jj_curation.rs:448-452`
Remove unused `#[allow(dead_code)]` stub.

### IN-02: `PitySchedulerTelemetryStrip` renders unrounded floats (`pity_bonus`, `total_score`)
Format with `.toFixed(1)`.

### IN-03: `validate_op_hex` allows odd-length hex
Tighten to even-length hex in `project_jj_scheduler_tools.rs:51-59`.

### IN-04: `scheduler_queue_status` returns static empty stub
Track as follow-up wiring to live daemon `PityDispatcher`.

### IN-05: `reconcile_colocated_git` imports raw local `git` refs silently
Document colocated import behavior clearly; zero unauthorized remote push occurs.

### IN-06: Pre-existing direct crypto crate deps in `vox-orchestrator-queue` / `vox-orchestrator-mcp` / `vox-orchestrator` manifests
`v12.4` code exclusively uses `vox_crypto::secure_hash`; existing manifest edges are outside `v12.4` scope.

---

_Reviewed: 2026-12-25T11:52:00Z_
_Reviewer: Antigravity (code-reviewer + security-auditor subagents, verified against source)_
_Depth: standard_
