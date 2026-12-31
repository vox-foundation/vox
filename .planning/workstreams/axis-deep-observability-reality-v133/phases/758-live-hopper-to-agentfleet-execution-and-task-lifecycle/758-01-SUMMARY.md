---
phase: 758-live-hopper-to-agentfleet-execution-and-task-lifecycle
milestone: v13.3
stream: axis-deep-observability-reality-v133
plan: 758-01
status: partial
completed_reqs: [TASK-EXEC-02, TASK-EXEC-03, TASK-EXEC-06]
pending_reqs: [TASK-EXEC-01, TASK-EXEC-04, TASK-EXEC-05]
---

# Phase 758 Plan 01 Summary

Implemented live Hopper-to-Orchestrator promotion (`vox_hopper_dispatch`, `dispatch_mode: "backlog" | "run_now"`), `orch_task_id` persistence, bidirectional completion matching, and `queue_reason`:

- **DB & Hopper store (`vox-db/src/store/ops_orchestrator.rs`, `vox-orchestrator/src/hopper/sqlite_store.rs`):** Added `hopper_set_orch_task_id` and `SqliteHopper::set_orch_task_id` with checked `i64::try_from`.
- **Orchestrator completion sync (`task_dispatch/complete/success/mod.rs`):** Matched assigned Hopper items by real `item.orch_task_id == Some(task_id.0)` in addition to legacy `stable_hash`.
- **MCP dispatch & DTOs (`gui_ops/dto/orchestrator.rs`, `gui_ops/orchestrator.rs`, `input_schemas.rs`, `input_schemas/mens_and_ops.rs`, `dispatch_domains/browser_gui_ops.rs`, `effective_repo.rs`, `http_gateway/mod.rs`):** Added `dispatch_mode`, `hopper_dispatch` / `vox_hopper_dispatch`, `queue_reason` (`backlog_not_dispatched` / `queued` / `running`), `READONLY_ALLOWED_STATE_TOOLS`, `DEFAULT_ALLOWED_TOOLS`, and `hopper_submit_backlog_run_now_and_dispatch_link_orch_task` test.
- **Catalog & TS transport (`contracts/operations/catalog.v1.yaml`, `transport.ts`, `tasksHelpers.ts`):** Added `hopper.dispatch`, ran `operations-sync --target all --write` (`operations-verify OK (1503 catalog rows)`), added `dispatchMode`, `hopperDispatch`, and `queue_reason`.
- **Note on remaining Phase 758 items (`TASK-EXEC-01`, `TASK-EXEC-04`, `TASK-EXEC-05`):** Single shared `state.orchestrator.hopper()` replacement, `vox_task_{complete,retry,edit_spec}`, and `AgentFleet` per-task `EffectiveRepoContext` binding remain queued for Plan `758-02`.
