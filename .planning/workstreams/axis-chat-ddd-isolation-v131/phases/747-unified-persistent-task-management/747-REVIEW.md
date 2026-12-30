# Phase 747 — Fresh-Context Adversarial DDD Review (`747-REVIEW.md`)

**Reviewer:** `Phase 747 Stage 3 Adversarial DDD Reviewer` (`929e482a-db6a-4de6-8510-5d39dde13171`, read-only)  
**Scope:** All 25 Phase 747 Stage-1 files (`TASK-01..05`).  
**Remediation:** Parallel Stage-4 `/workflows` pipeline (`v131_phase747_stage4.py`, 22 files, `4m 10s`) + `tasksHelpers.test.ts` update (`orch_task_id: 7`).

## Findings & Stage 4 Dispositions

| ID | Severity | Area | Finding | Disposition |
|---|---|---|---|---|
| **C1** | Critical | `commands/chat_turn.rs`, `vox_plan` schema | `plan_tool_args` injected `task_ledger_delta` into `vox_plan` (`additionalProperties: false`). | **Fixed** — removed `task_ledger_delta` from `plan_tool_args` (sent on `sync_tool_args` only); added unit test. |
| **C2** | Critical | `ChatExecutionRail.tsx`, `transport.ts` | Inverted priority wire contract (`1=urgent, 2=normal, 3=background` vs Rust `0=background, 1=normal, 2=urgent`). | **Fixed** — switched to `TASK_PRIORITY_WIRE` (`0/1/2`) and `priorityLabel`; updated `transport.ts` JSDoc. |
| **C3** | Critical | `ChatExecutionRail.tsx`, `control_plane.rs` | Passed string `task.id` to `u64` orchestrator IPCs and invoked `doubt`/`forceVerify` on pure hopper rows. | **Fixed** — passes finite numeric `orchTaskId` for orchestrator rows only; disables doubt/verify on pure hopper rows. |
| **C4** | Critical | `taskLedgerSync.ts`, `App.tsx` | `acknowledgeTaskLedgerDeltas()` wiped all pending deltas including edits made during in-flight `chat_turn`. | **Fixed** — added `upToRev` parameter retaining deltas with `rev > upToRev`; `App.tsx` captures and acks `sentRev`. |
| **C5** | Critical | `App.tsx`, `commands/chat_turn.rs` | `App.tsx` acked deltas on `background` branch even though `SubmitTaskInput` drops `task_ledger_delta`. | **Fixed** — restricted `task_ledger_delta` attachment and ack strictly to `turn.execution === 'sync'`. |
| **H1** | High | `effective_repo.rs` | `READONLY_ALLOWED_STATE_TOOLS` allowed `rename`/`reopen`/`plan_node_status`/`delete` while omitting `cancel`/`mark_done`/`upsert` and listing stale `vox_hopper_transition`. | **Fixed** — removed unregistered `vox_hopper_transition` and aligned all 9 DB-only hopper/plan tools in `READONLY_ALLOWED_STATE_TOOLS` with unit tests. |
| **H2** | High | `preamble_and_retrieval.rs` | Raw `<task_ledger_delta` strings spliced verbatim allowing XML envelope breakout / injection. | **Fixed** — escapes `<`/`>` as `&lt;`/`&gt;` within UTF-8-safe 8 KiB cap and always constructs outer `<task_ledger_delta source="human_ui">` wrapper server-side. |
| **H3** | High | `hopper_inbox` DB schema / DTO | `project_id`/`repository_id`/`orch_task_id` declared on `HopperTaskDto` but not yet persisted as `hopper_inbox` columns. | **Tracked follow-up** — kept optional/omitted (`None`, never `stable_hash`) until a dedicated schema migration adds the 3 columns. |
| **H4** | High | `TaskCockpit.tsx` | `splitTask` didn't persist `(part A)` rename or pass `sessionId` to `hopperSubmit`; used `Date.now()` IDs. | **Fixed** — persists `(part A)` rename via `updatePlanNode`/`hopperRename`, threads `sessionId`, uses `crypto.randomUUID()`, guards double-clicks (`splittingRef`). |
| **H5** | High | `PlanPanel.tsx`, `ChatExecutionRail.tsx` | Cross-store `TASK_LEDGER_DELTA_EVENT` pollution and dropped standalone `PlanPanel` edits. | **Fixed** — tagged events with `origin` + `planSessionId`/`sessionId`, filtered listeners strictly by origin/scope, wired `hopperRename` fallback in `PlanPanel`. |
| **H6** | High | `hopper/store.rs`, `hopper/sqlite_store.rs` | Swallowed DB errors in mutations and masked DB errors as `HopperError::NotFound`. | **Fixed** — added `HopperError::Storage(String)` and propagated real DB errors across all mutations; events emit only after DB success. |
| **H7** | High | `tasksHelpers.ts`, `TasksView.tsx`, `ChatExecutionRail.tsx` | `failed` merged into `cancelled` and hidden behind terminal toggle. | **Fixed** — added `failed: TaskRow[]` bucket in `GroupedTasks`, separated `Failed` group, kept failed rows visible by default. |
| **M1** | Medium | `tasksHelpers.ts` | Gated hopper rows on `stable_hash` `dto.task_id`. | **Fixed** — gates solely on `dto.orch_task_id != null && gatedTaskIds.has(dto.orch_task_id)`. |
| **M2** | Medium | `TasksView.tsx`, `ChatExecutionRail.tsx`, `useChatExecutionData.ts` | Bare `task.id` keys; dropped `priority` & synthetic row `origin`/`handle`. | **Fixed** — keyed state/lists on `handle ?? id`, copied `priority`, added `origin`/`handle` on synthetic lock rows. |
| **M3** | Medium | `useChatExecutionData.ts` | Silent catch on `hopperList()`. | **Fixed (primary list)** — surfaces `hopperList()` errors cleanly. |
| **M4** | Medium | `TasksView.tsx` | `text-[9px]`/`text-[10px]` and raw Tailwind status palette classes. | **Fixed** — raised to `text-[11px]` and semantic tokens (`RomanSurfaceHeader` `tone: 'emerald'` prop retained as typed component API). |
| **M5** | Medium | `commands/plan_panel.rs` | Missing `emit_tasks_changed` on plan node mutations. | **Fixed** — added `app_handle: tauri::AppHandle` + `emit_tasks_changed(&app_handle)` on all 4 commands. |
| **M6** | Medium | `TasksView.tsx` | `addTask` bypassed `hopperSubmit` wrapper and dropped `sessionFilter`. | **Fixed** — calls `hopperSubmit(intent, [], sessionFilter)`. |
| **L1** | Low | `ChatExecutionRail.tsx`, `PlanPanel.tsx` | Hardcoded `rgba(255,255,255,...)` SVG stroke/fill literals. | **Fixed** — replaced with `var(--color-border-subtle)`. |

## Verified Clean
- Zero new `unsafe`, zero raw `<select>`, zero emojis/dingbats, `>= 11px` font compliance across `Chat/` and `TasksView.tsx`.
- Minimal targeted contract diffs (`+32/-0` `tool-registry.canonical.yaml`, `+88/-0` `catalog.v1.yaml`, `+4/-0` `orchestrator.v1.yaml`), `operations-verify OK (1498 catalog rows)`.
