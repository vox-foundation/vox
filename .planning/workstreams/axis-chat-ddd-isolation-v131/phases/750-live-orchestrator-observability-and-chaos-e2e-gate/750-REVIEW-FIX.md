---
phase: 750-live-orchestrator-observability-and-chaos-e2e-gate
milestone: v13.1
stream: axis-chat-ddd-isolation-v131
status: fixed
fix_scope: all
pass2_critical_fixed: 1
pass2_warning_fixed: 6
pass2_info_deferred: 8
critical_fixed: 0
warning_fixed: 11
info_fixed: 13
info_deferred: 0
review_source: 750-CODE-REVIEW.md
---

# Phase 750 + Follow-Ups — GSD Code Review Fix Report (`--fix --all`)

- **Source review:** [750-CODE-REVIEW.md](750-CODE-REVIEW.md) (`0 Critical`, `11 Warning`, `13 Info`)
- **Scope applied:** `all` — **`24/24` findings closed** (`11/11` `Warning`, `13/13` `Info`, `0` deferred).
- **Git status note:** Per `.agents/rules/00-core.md` Rule #6, zero mutating `git` commands were executed; all fixes remain in the working tree for operator commit.

## Fixed Findings (`24/24`)

| ID | Severity | File(s) | Fix Applied |
|---|---|---|---|
| **CR-1** | Warning | `crates/vox-db/src/store/ops_orchestrator.rs`, `crates/vox-orchestrator/src/hopper/sqlite_store.rs`, `crates/vox-orchestrator/src/types/tasks.rs`, `crates/vox-orchestrator/src/orchestrator/{dispatch,accessors}.rs`, `crates/vox-orchestrator/src/orch_daemon/mod.rs`, `crates/vox-orchestrator-mcp/src/gui_ops/orchestrator.rs`, `crates/vox-gui/src/commands/{hopper,control_plane}.rs`, `crates/vox-gui/ui/src/transport.ts`, `crates/vox-gui/ui/src/components/surfaces/Chat/ChatExecutionRail.tsx` | Full end-to-end persistent per-task `repository_id` mutation across both Hopper (`hopper_update_repository` -> `SqliteHopper::set_repository` -> `vox_hopper_rename` -> `hopper_rename` -> `hopperSetRepository`) and Orchestrator (`TaskEnqueueHints`/`AgentTask` -> `edit_task_repository` -> `EDIT_TASK`/`LIST_TASKS` -> `TaskRowDto` -> `edit_orchestrator_task` -> `setOrchestratorTaskRepository`), rendered live in `ChatExecutionRail` even when `onSetTaskRepo` is omitted. |
| **CR-2** | Warning | `crates/vox-orchestrator-mcp/src/gui_ops/orchestrator.rs`, `crates/vox-gui/src/commands/hopper.rs`, `crates/vox-gui/ui/src/transport.ts`, `crates/vox-gui/ui/src/components/surfaces/Chat/ChatExecutionRail.tsx`, `crates/vox-gui/tests/real_backend_harness.rs` | Added optional `project_id` / `repository_id` to `HopperSubmitParams`, `vox_hopper_submit` (`submit_with_scope`), Tauri `hopper_submit` / `submit_with_options_impl`, TS `hopperSubmit`, and `ChatExecutionRail::handleAddTask`. |
| **CR-3** | Warning | `crates/vox-db/src/store/ops_orchestrator.rs` | `row_to_hopper_inbox_row` logs `tracing::warn!` on out-of-range `orch_task_id`; `hopper_submit_scoped` returns `Err(StoreError::Serialization(...))` on `u64 > i64::MAX`. Added roundtrip, overflow, and `hopper_update_repository` tests. |
| **CR-4** | Warning | `crates/vox-orchestrator/src/hopper/sqlite_store.rs` | `submit_with_scope` emits `HopperItemAdmitted` only when `db.hopper_submit_scoped(...)` succeeds. Added reload + `set_repository` persistence test. |
| **CR-5** | Warning | `crates/vox-db/src/store/open.rs` | Added `migrate_adds_hopper_inbox_scope_columns_when_schema_version_at_baseline` keeping `schema_version` at `BASELINE_VERSION`. |
| **CR-6** | Warning | `crates/vox-orchestrator-mcp/src/project_jj_scheduler_tools.rs` | `validate_remote_capsule_allowlist_roots` fails closed when `allowlist_roots` is `None` while `in_human_remote_operator()` is true. |
| **CR-7** | Warning | `crates/vox-gui/ui/src/App.tsx` | `handleLoquelaSubmit` uses `resolvedOriginSessionId` for `makeTaskLedgerScopeKey` and `buildChatTurn({ chatSessionId })`. |
| **CR-8** | Warning | `crates/vox-gui/ui/src/App.tsx` | Forwarded active `projectId` / `repositoryId` on bootstrap and archived-session fetches. |
| **CR-9** | Warning | `crates/vox-gui/ui/src/App.tsx` | Auto-adoption matches `activeProject?.repo_bindings` before clearing `userClearedForProjectSwitchRef`. |
| **CR-10** | Warning | `crates/vox-gui/ui/src/components/surfaces/Chat/ChatExecutionRail.tsx` | Per-task `repoReqSeqRef` map prevents stale out-of-order failures from reverting newer edits. |
| **CR-11** | Warning | `crates/vox-gui/ui/src/components/surfaces/Chat/ChatExecutionRail.tsx` | Replaced silent `.catch(() => {})` on `clearSessionToolResults`, `onTriggerModeChange`, `onSaveOverlay`, and `onEvictSpoke` with state rollback + error surfacing. |
| **CR-12** | Info | `crates/vox-orchestrator/src/hopper/sqlite_store.rs` | Replaced unchecked `priority as u8`, `submitted_at as u64`, and `submitted_at as i64` casts with checked `try_from`. |
| **CR-13** | Info | `crates/vox-db/src/store/open.rs` | Moved `hopper_inbox.resource_id` `ALTER TABLE` to the unconditional `PRAGMA table_info(hopper_inbox)` block and removed the duplicate `current_version < BASELINE_VERSION` block; asserted `resource_id` in baseline migration test. |
| **CR-14** | Info | `crates/vox-gui/src/commands/chat.rs` | Forwarded `repo_root` when non-blank in `create_session_scoped_impl` and `list_sessions_scoped_impl`; updated `scoped_session_helpers_forward_project_and_repository_ids`. |
| **CR-15** | Info | `crates/vox-gui/src/commands/orchestrator.rs` | Normalized `set_orchestrator_config` `scope_enforcement` writes to canonical `"strict"` / `"warn"` / `"disabled"`; logged `vox_secrets::store_secret` errors via `tracing::warn!`. |
| **CR-16** | Info | `crates/vox-orchestrator/src/orch_daemon/mod.rs`, `crates/vox-orchestrator/src/types/tasks.rs`, `crates/vox-orchestrator/src/planning/replan.rs`, `crates/vox-orchestrator-mcp/src/task_tools/submission.rs` | Replaced raw `ledger_handle.read().unwrap()` with `crate::sync_lock::rw_read(&ledger_handle)`; plumbed `project_id` / `repository_id` through `SUBMIT_TASK`, `LIST_TASKS`, and `EDIT_TASK`. |
| **CR-17** | Info | `crates/vox-gui/ui/src/lib/mapAgentEvent.ts` | Forwarded `project_id` onto returned `metadata.projectId` + test assertion. |
| **CR-18** | Info | `crates/vox-gui/ui/src/lib/sessionChatStore.ts` | Matched `dbRoleTextKeys` only for settled (`done` / `failed`) local messages during `hydrate`; preferred repo-qualified `${repoId}:${taskId}` keys in `resolveSessionForEvent` + tests. |
| **CR-19** | Info | `crates/vox-gui/ui/src/components/surfaces/Chat/ChatSurface.tsx` | Changed `onKbScopeChange` guard to reject missing/empty `evSid` when `activeTrimmed` is set. |
| **CR-20** | Info | `crates/vox-gui/ui/src/hooks/useChatExecutionData.ts`, `crates/vox-gui/ui/src/components/surfaces/Tasks/tasksHelpers.ts` | Surfaced `activityQuery` errors via `nextError` / `sanitizeErrorForToast` instead of silent `.catch(() => [])`; added `project_id`/`repository_id` to `OrchestratorTaskDto` and propagated `repository_id` in `mapOrchestratorTasksToRows`. |
| **CR-21** | Info | `crates/vox-orchestrator-mcp/src/http_gateway/{mod,ws}.rs` | Supported `read_bearer_token` (`AccessRole::Read`) in WS first-message auth; added opt-in `WsScopeFilter` (`set_scope` / `filter_agent_events: true`) + unit test; documented outer `origin_guard` ordering above `CorsLayer`. |
| **CR-22** | Info | `.github/workflows/cr-l8-corpus-feedback.yml` | Replaced unquoted `$baseline_arg` with quoted bash array `"${baseline_args[@]}"`. |
| **CR-23** | Info | `crates/vox-orchestrator-mcp/src/project_jj_scheduler_tools.rs` | Marked test-only `project_capsule_upsert_in_store` `#[cfg(test)]`, clearing the live dead-code warning. |
| **CR-24** | Info | `crates/vox-gui/ui/src/App.tsx` | Removed dead no-op `else if ('label' in cmd || 'type' in cmd)` branch. |

## Post-Fix Verification Results (Verbatim)

- `rustfmt --edition 2024`: exited `0` on all 14 modified `.rs` files
- `cargo test --broker-run-timeout 1800 -p vox-db --lib -- hopper`: `test result: ok. 7 passed; 0 failed; 0 ignored; 0 measured; 319 filtered out; finished in 3.88s`
- `cargo test --broker-run-timeout 1800 -p vox-orchestrator --lib -- hopper orch_daemon edit_task`: `test result: ok. 81 passed; 0 failed; 0 ignored; 0 measured; 1552 filtered out; finished in 2.03s`
- `cargo test --broker-run-timeout 1800 -p vox-orchestrator-mcp --lib -- project_jj_scheduler_tools gui_ops::orchestrator gui_ops::dto::chat http_gateway::ws`: `test result: ok. 37 passed; 0 failed; 0 ignored; 0 measured; 1424 filtered out; finished in 17.77s`
- `cargo test --broker-run-timeout 1800 -p vox-gui --bin vox-gui -- commands::hopper commands::chat commands::orchestrator commands::control_plane remote::manifest`: `85 passed; 1 failed` (sole failure: outdated `repo_root` expectation in `scoped_session_helpers_forward_project_and_repository_ids`); after updating assertion: `test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 456 filtered out; finished in 0.00s`
- `pnpm --dir crates/vox-gui/ui typecheck`: exited `0`
- Vitest (`mapAgentEvent.test.ts`, `sessionChatStore.test.ts`, `tasksHelpers.test.ts`, `useChatExecutionData.test.ts`, `ChatExecutionRail.test.tsx`, `ChatSurface.test.tsx`, `App.test.tsx`): `Test Files  7 passed (7) / Tests  221 passed (221)` (`104.55s`)
- Static UI guard suites (`11/11` files): `Test Files  11 passed (11) / Tests  70 passed (70)` (`9.97s`)
- Playwright Chromium `VOX_E2E_PORT=1499 e2e/axis-chat-ddd-isolation.spec.ts --project=chromium`: `1 passed (20.0s)`
- `target/debug/vox ci crate-edges`: `crate-edges: OK (677 live in-tree edges within baseline)`
- `target/debug/vox ci secret-env-guard`: `secret-env-guard OK`
- `target/debug/vox ci operations-verify`: `operations-verify OK (1498 catalog rows, inventory report updated)`
- `gui-tour-parity --write-fingerprint`: `gui-tour-parity --write-fingerprint OK (gui_source_blake3=050b0fc3bea9)`

## Pass-2 Remediation (`P2-1..P2-7`)

| ID | Severity | File(s) | Fix Applied |
|---|---|---|---|
| **P2-1** | Critical | `crates/vox-orchestrator-mcp/src/http_gateway/ws.rs` | Guarded `rx.recv()` (`Ok` + `Lagged`) and `topic_rx.recv()` (`Ok` + `Lagged`) with `if role_opt.is_none() { continue; }` so unauthenticated sockets never receive live broadcasts or resync frames. |
| **P2-2** | Warning | `crates/vox-gui/ui/src/lib/sessionChatStore.ts`, `sessionChatStore.test.ts` | Added optional `repositoryId` to `submitResolved`, wrote `${repoId}:${taskId}` in both `submitResolved` and `task_started`, prevented unqualified fallback when `repoId` is present, removed unreachable line, and added regression test. |
| **P2-3** | Warning | `crates/vox-orchestrator-mcp/src/http_gateway/ws.rs` | Changed `WsScopeFilter::matches_agent_event` to fail closed on missing scope fields and check top-level `event.get("repository_id")`; extended unit test. |
| **P2-4** | Warning | `crates/vox-gui/ui/src/components/surfaces/Chat/ChatSurface.tsx` | Aligned `onKbScopeChange` guard with `onPinsSync`: `if (!activeTrimmed \|\| !evSid \|\| evSid !== activeTrimmed) return;`. |
| **P2-5** | Warning | `crates/vox-orchestrator/src/orch_daemon/mod.rs` | Matched `EDIT_TASK` `repository_id` strictly on `None` / `Value::Null` / `Value::String` (rejecting non-string/non-null before mutating `description`) and updated missing-params error message. |
| **P2-6** | Warning | `crates/vox-gui/src/commands/hopper.rs`, `crates/vox-orchestrator-mcp/src/gui_ops/orchestrator.rs` | Collapsed `hopper_rename` into a single `vox_hopper_rename` RPC; validated `intent` up front and rolled back `intent` if `set_repository` fails. |
| **P2-7** | Warning | `crates/vox-gui/ui/src/components/surfaces/Chat/ChatExecutionRail.tsx`, `crates/vox-gui/ui/src/App.tsx` | Reconciled `taskEdits[key].repositoryId` once the `tasks` prop reflects the value; added `useEffect` in `App.tsx` to clear/refetch `archivedSessions` on project/repo change while open. |

### Pass-2 Verification Results (Verbatim)
- `rustfmt --edition 2024`: exited `0` (4 modified `.rs` files)
- `cargo test --broker-run-timeout 1800 -p vox-orchestrator --lib -- orch_daemon::task_dispatch_tests`: `ok. 11 passed; 0 failed; 0 ignored; 0 measured; 1622 filtered out; finished in 0.08s`
- `cargo test --broker-run-timeout 1800 -p vox-orchestrator-mcp --lib -- http_gateway::ws gui_ops::orchestrator::tests::hopper`: `ok. 9 passed; 0 failed; 0 ignored; 0 measured; 1452 filtered out; finished in 1.56s`
- `cargo test --broker-run-timeout 1800 -p vox-gui --bin vox-gui -- commands::hopper`: `ok. 3 passed; 0 failed; 0 ignored; 0 measured; 454 filtered out; finished in 0.00s`
- `pnpm --dir crates/vox-gui/ui typecheck`: exit `0`
- Vitest (`sessionChatStore.test.ts`, `ChatExecutionRail.test.tsx`, `ChatSurface.test.tsx`, `App.test.tsx`): `Test Files  4 passed (4) / Tests  183 passed (183)` (`44.06s`)
- Static UI guards (`11/11` files): `Test Files  11 passed (11) / Tests  70 passed (70)` (`4.31s`)
- `target/debug/vox ci crate-edges`: `crate-edges: OK (677 live in-tree edges within baseline)`
- `target/debug/vox ci secret-env-guard`: `secret-env-guard OK`
- `target/debug/vox ci operations-verify`: `operations-verify OK (1502 catalog rows, inventory report updated)`
