---
phase: 764-zero-mock-live-daemon-playwright-e2e-and-chaos-closeout
milestone: v13.3
stream: axis-deep-observability-reality-v133
status: resolved
critical_open: 0
warning_open: 0
---

# Phase 764 / Milestone `v13.3` GSD Code Review (`--fix`)

**Reviewer:** `Milestone v13.3 GSD Code Reviewer` (`code-reviewer` subagent, `5402d025-fc8e-44c7-bed5-cbae2160ee08`)  
**Scope:** All 6 `v13.3` follow-up slices plus adjacent boundaries (20 files + `memory_tools/*`, `schema_shield.rs`, `batch_and_eval_gate.rs`).  
**Outcome:** All **5 Critical** and **all in-scope Warning** findings fixed and verified (`0 Critical open`, `0 Warning open`).

## Critical Findings & Dispositions

1. **`gui_ops/orchestrator.rs` — String prefix collision bypass in `filter_gui_run_rows_by_scope`**
   - **Status:** Fixed (`path_within_any_root` uses canonicalized component-wise `Path::starts_with`, dual-store loader via `load_capsules_from_stores`, fail-closed on missing capsule, `RUNS_MAX_LIMIT = 500`, regression test with `/tmp/alpha2/worktree` and missing capsule).
2. **`runtime.rs` — Standalone `task.repo_root` bypassed capsule `ReadOnly` enforcement**
   - **Status:** Fixed (standalone `repo_root` scans non-archived capsule bindings, fails closed on `repository_id` mismatch or `ReadOnly` write manifest with `READ_ONLY_REPO`; regression test added).
3. **`git_tools.rs` — `git_diff_for_task` lacked project/repo ownership check**
   - **Status:** Fixed (verifies task/hopper item `(project_id, repository_id)` against `active_effective_repo`, returns `SCOPE_VIOLATION` on cross-project mismatch, returns `""` when task resolves to no paths instead of dumping full repo diff; regression tests added).
4. **`memory_tools/{config,handlers_memory}.rs` — `vox_memory_store` silently dropped project scope**
   - **Status:** Fixed (when `active_effective_repo.project_id` is non-empty, `memory_config_for_state` isolates `MEMORY.md`/logs under `<repo_root>/.vox/memory/`, and `memory_store`/`memory_recall` namespace keys by `{project_id}:{key}`; cross-project isolation test added).
5. **`crates/vox-gui/src/commands/harness.rs` — Broken 3-arg test calls to `build_git_diff_args`**
   - **Status:** Fixed (forwarded `repo_root` cleanly and updated both unit tests to pass all 5 args).

## Warning Findings & Dispositions

- **`vcs_jj.rs`:** Non-numeric `task_id` now fails closed with explicit error.
- **`harness.rs`:** `get_task_diff` now forwards `repo_root` instead of discarding it.
- **`gui_ops/orchestrator.rs`:** Uses `load_capsules_from_stores`, fails closed on missing capsule, caps `limit` to `500`.
- **`turn_events.rs`:** `redact_and_truncate_preview` delegates to canonical `vox_redact::redact_owned` prior to `sk-`/`Bearer ` scrub & truncation.
- **`PromptEnvelopeInspectorModal.tsx`:** Resets `editingFactId`/`editingFactDraft`/`newPinLabel`/`newPinValue` on `[open, trimmedSessionId, trimmedProjectId]`; passes `trimmedProjectId || null` to overlay & excluded-facts RPCs.
- **`promptEnvelopeRpc.ts`:** `updateContextMemoryFact` now uses `unwrapMcpData` + `toSanitizedRpcError`.
- **`ChatTurnEventRow.tsx`:** Receipt inspector `View Diff` now forwards `projectId`.
- **`TaskInspectorDrawer.tsx`:** Added `diffReqGenRef` race guard + exact `a/${target} b/` path-token matching in `sliceDiffForFiles`.
- **`RunsView.tsx`:** Added `refreshGenRef` race guard + clears `selectedRunId`/`fetchedRun` when switching project/scope.
- **`replan.rs`:** Preserves `project_id`/`repository_id`/`repo_root` from previous `ExecutionPolicy.enqueue_hints` onto synthesized recovery nodes.
- **`liveDaemonHarness.ts`:** Fixed `list_plan_nodes` query param from `plan_version` to `version`.

## Residual Info Notes (Non-Blocking)
- `agent_loop.rs` leaves `duration_ms: None` on `enrich_receipt_turn_event_with_scope` (deferred to avoid touching `v13.4`'s active `agent_loop.rs` timing block).
- `runtime.rs` `resolve_task_effective_repo_context` reads the user projects store; `ToolDispatcher` continues enforcing `EffectiveRepoContext` at dispatch.
- `PromptEnvelopeInspectorModal.tsx` local `normalizeSection`, `RunsView.tsx` `decision` `any` type, and literal `→` arrow in `TasksView.tsx` noted as minor style items.
