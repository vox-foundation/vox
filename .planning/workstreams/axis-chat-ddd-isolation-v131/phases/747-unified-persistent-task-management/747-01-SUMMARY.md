---
phase: 747
plan: 01
status: complete
completed: 2026-12-30
requirements: [TASK-01, TASK-02, TASK-03, TASK-04, TASK-05]
---

# Phase 747 Plan 01 Summary: Unified Persistent Task Management

## Outcome
Completed Stage 1 parallel implementation (`v131_phase747.py`, 33 files), fresh-context Stage 3 Adversarial DDD Review (`747-REVIEW.md`, reviewer `929e482a-db6a-4de6-8510-5d39dde13171`), and Stage 4 parallel remediation (`v131_phase747_stage4.py`, 22 files) plus compile/schema follow-ups (`history.rs`, `mod.rs`, `sqlite_store.rs`, `real_backend_harness.rs`, `transport.ts`, `input_schemas.rs`).

## Delivered
- **TASK-01 (Daemon RPCs & Contracts):** Shipped `vox_hopper_rename`, `vox_hopper_reopen`, `vox_plan_node_status`, and `vox_plan_node_delete` across `vox-orchestrator`, `vox-db`, `vox-orchestrator-mcp`, `vox-gui`, and contract registries (`+32/-0` `tool-registry.canonical.yaml`, `+88/-0` `catalog.v1.yaml`, `+4/-0` `orchestrator.v1.yaml`). Re-synced via `vox ci operations-sync --target all --write` and `vox ci capability-sync --write`.
- **TASK-02 (Origin-Qualified Handles & Error Surfacing):** Unified `hopper:<item_id>` / `orch:<task_id>` / `plan:<plan_session_id>:<version>:<node_id>` handles, removed fake `Date.now()` IDs, propagated `HopperError::Storage(String)` instead of swallowing DB failures, and surfaced errors in `ChatExecutionRail`, `PlanPanel`, `TaskCockpit`, `useChatExecutionData`, and `TasksView`.
- **TASK-03 (Visibility, Deduplication & Session Titles):** Added `failed` group distinct from `cancelled` (visible by default), stopped gating hopper rows on `stable_hash` `task_id` (uses `orch_task_id` only), and aligned `TASK_PRIORITY_WIRE` (`0=background, 1=normal, 2=urgent`).
- **TASK-04 (Persistent Splits & Inline Edits):** `TaskCockpit::splitTask` persists `(part A)` rename and `(part B)` insert to origin store (`updatePlanNode`/`insertPlanNode` or `hopperRename`/`hopperSubmit`) with `crypto.randomUUID()` fallback IDs and `splittingRef` re-entrancy guard.
- **TASK-05 (`<task_ledger_delta>` Live Sync):** Wired `formatTaskLedgerDeltaBlock` and `acknowledgeTaskLedgerDeltas(upToRev)` strictly on `turn.execution === 'sync'` (retaining in-flight edits with `rev > upToRev`), escaped `<`/`>` envelope breakout inside server-side `<task_ledger_delta source="human_ui">`, and scoped events with `origin` + `planSessionId`/`sessionId`.

## Follow-Up Tracked Honestly
- **H3 (`hopper_inbox` schema migration):** `HopperTaskDto` declares optional `project_id`/`repository_id`/`orch_task_id` (`None`, never `stable_hash`). Persisting those 3 columns requires a dedicated `hopper_inbox` SQLite migration.
