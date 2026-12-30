# Phase 747: Unified Persistent Task Management - Context

**Gathered:** 2026-12-29
**Status:** Ready for planning
**Mode:** Smart Discuss recommended defaults (autonomous mode)

<domain>
## Phase Boundary

Eliminate the 4-way task ID split-brain by shipping `vox_hopper_rename`, persistent in-place `vox_hopper_reopen`, `vox_plan_node_status`, and `vox_plan_node_delete` (plus `project_id`/`repository_id`/`session_id`/`priority` fields across Hopper, Orchestrator, and Plan DAG DTOs) in one atomic `catalog.v1.yaml` / `operations-sync` wave; migrating `ChatExecutionRail`, `PlanPanel`, `TaskCockpit`, and `TasksView` to canonical origin-qualified handles; and wiring live `<task_ledger_delta>` CAS sync into `chat_turn`.
</domain>

<decisions>
## Implementation Decisions

### Completed & Cancelled Visibility (Grey Area 1 Q1)
- Show active tasks by default in `ChatExecutionRail` and `TasksView` with an inline `Done (N)` / cancelled toggle pill to view and act on terminal rows in place.

### Reopening Completed Tasks (Grey Area 1 Q2)
- Implement an in-place reopen transition (`done -> inbox/pending`) in `SqliteHopper` and Orchestrator task ops; file locks are re-acquired only on next dispatch.

### TaskCockpit Split Persistence (Grey Area 1 Q3)
- Splitting a task creates persisted sibling tasks in the same origin store inheriting `(project_id, repository_id, session_id)`.

### Canonical Handles & CAS Sync
- Replace fake `task-${Date.now()}` IDs and `.catch(() => {})` swallows with origin-qualified handles (`hopper:<item_id>`, `orch:<task_id>`, `plan:<plan_session_id>:<version>:<node_id>`) and `sanitizeErrorForToast`.
- Deduplicate linked Hopper/Orchestrator rows via real ID link instead of `stable_hash`, fix `groupBy` for `cancelled`/`failed`, resolve real session titles from `chat_list_sessions`, and wire `formatTaskLedgerDeltaBlock` / `acknowledgeTaskLedgerDeltas` into `chat_turn`.
</decisions>

<code_context>
## Existing Code Insights

- `crates/vox-gui/src/commands/hopper.rs:16` already invokes `"vox_hopper_rename"`; the daemon MCP handler and SQLite store method are missing.
- `crates/vox-gui/ui/src/lib/taskLedgerSync.ts:88-112` exports `formatTaskLedgerDeltaBlock` and `acknowledgeTaskLedgerDeltas` with zero production callers.
</code_context>

<specifics>
## Specific Ideas

Run `vox ci operations-sync --target all --write` and `capability-sync --write` atomically in a single sequential wave.
</specifics>

<deferred>
## Deferred Ideas

None — scoped strictly to `TASK-01..05`.
</deferred>
