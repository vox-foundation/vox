---
phase: 750-live-orchestrator-observability-and-chaos-e2e-gate
milestone: v13.1
stream: axis-chat-ddd-isolation-v131
status: fixed
fix_scope: critical_warning
critical_fixed: 0
warning_fixed: 11
info_fixed: 1
info_deferred: 12
review_source: 750-CODE-REVIEW.md
---

# Phase 750 + Follow-Ups — GSD Code Review Fix Report

- **Source review:** [750-CODE-REVIEW.md](750-CODE-REVIEW.md) (`0 Critical`, `11 Warning`, `13 Info`)
- **Scope applied:** `critical_warning` (`CR-1..CR-11`) plus `CR-23` (`#[cfg(test)]` dead-code warning cleanup).
- **Git status note:** Per `.agents/rules/00-core.md` Rule #6, zero mutating `git` commands were executed; all fixes remain in the working tree for operator commit.

## Fixed Findings

| ID | Severity | File(s) | Fix Applied |
|---|---|---|---|
| **CR-1** | Warning | `crates/vox-gui/ui/src/components/surfaces/Chat/ChatExecutionRail.tsx` | Guarded inline per-task Repo `<VoxSelect>` on `capsuleRepos && capsuleRepos.length > 0 && onSetTaskRepo` so ghost local-only edits cannot occur when no backend handler is wired. |
| **CR-2** | Warning | `crates/vox-orchestrator-mcp/src/gui_ops/orchestrator.rs`, `crates/vox-gui/src/commands/hopper.rs`, `crates/vox-gui/ui/src/transport.ts`, `crates/vox-gui/ui/src/components/surfaces/Chat/ChatExecutionRail.tsx`, `crates/vox-gui/tests/real_backend_harness.rs` | Added optional `project_id` / `repository_id` to `HopperSubmitParams`, `vox_hopper_submit` (`submit_with_scope`), Tauri `hopper_submit` / `submit_with_options_impl`, TS `hopperSubmit`, and `ChatExecutionRail::handleAddTask`. Updated all 4 test struct literals and added scope roundtrip assertions. |
| **CR-3** | Warning | `crates/vox-db/src/store/ops_orchestrator.rs` | `row_to_hopper_inbox_row` logs `tracing::warn!` on negative/out-of-range `orch_task_id`; `hopper_submit_scoped` returns `Err(StoreError::Serialization(...))` on `u64 > i64::MAX`. Added `hopper_submit_scoped_roundtrips_scope_and_rejects_overflow` test. |
| **CR-4** | Warning | `crates/vox-orchestrator/src/hopper/sqlite_store.rs` | `submit_with_scope` emits `HopperItemAdmitted` only when `db.hopper_submit_scoped(...)` returns `Ok(())`. Added `submit_with_scope_roundtrips_project_and_repo_on_reopen` test. |
| **CR-5** | Warning | `crates/vox-db/src/store/open.rs` | Added `migrate_adds_hopper_inbox_scope_columns_when_schema_version_at_baseline` keeping `schema_version` at `BASELINE_VERSION` to prove the unconditional migration path fires directly. |
| **CR-6** | Warning | `crates/vox-orchestrator-mcp/src/project_jj_scheduler_tools.rs` | `validate_remote_capsule_allowlist_roots` fails closed when `allowlist_roots` is `None` while `in_human_remote_operator()` is true. Extended `remote_capsule_allowlist_allows_inside_and_rejects_outside_roots` to assert `None` is rejected. |
| **CR-7** | Warning | `crates/vox-gui/ui/src/App.tsx` | `handleLoquelaSubmit` uses `resolvedOriginSessionId` instead of pre-create `activeSessionId` for `makeTaskLedgerScopeKey` and `buildChatTurn({ chatSessionId })`. |
| **CR-8** | Warning | `crates/vox-gui/ui/src/App.tsx` | Forwarded active `projectId` / `repositoryId` on bootstrap `chat_list_sessions`/`chat_create_session` and archived-session fetches (`onUnarchiveSession` / `onToggleArchivedSessions`). |
| **CR-9** | Warning | `crates/vox-gui/ui/src/App.tsx` | Updated the empty-session auto-adoption effect to match `activeProject?.repo_bindings` (or `sessions[0]` when unbound), clearing `userClearedForProjectSwitchRef` only once a matching session for the target project arrives. |
| **CR-10** | Warning | `crates/vox-gui/ui/src/components/surfaces/Chat/ChatExecutionRail.tsx` | Added per-task `repoReqSeqRef` map cleared on scope change; guarded `handleSetTaskRepo` rollback/error reporting against superseded out-of-order responses. |
| **CR-11** | Warning | `crates/vox-gui/ui/src/components/surfaces/Chat/ChatExecutionRail.tsx` | Replaced silent `.catch(() => {})` on `clearSessionToolResults`, `onTriggerModeChange`, `onSaveOverlay`, and `onEvictSpoke` with state rollback + `setStrategyNotice` / `reportTaskError`. |
| **CR-23** | Info | `crates/vox-orchestrator-mcp/src/project_jj_scheduler_tools.rs` | Marked test-only `project_capsule_upsert_in_store` `#[cfg(test)]`, eliminating the live dead-code compiler warning. |

## Deferred Info Findings (`CR-12..CR-22`, `CR-24`)

Tracked as non-blocking follow-ups in `750-CODE-REVIEW.md`:
- `CR-12` (`sqlite_store.rs:125,149,196` unchecked integer casts)
- `CR-13` (`open.rs:222-235` `hopper_inbox.resource_id` ALTER inside `current_version < BASELINE_VERSION`)
- `CR-14` (`commands/chat.rs:37,63` unused `_repo_root`)
- `CR-15` (`commands/orchestrator.rs:746-757,807,1269-1273` `scope_enforcement` casing mismatch & discarded `store_secret` result)
- `CR-16` (`orch_daemon/mod.rs:1325` raw `rw.read().unwrap()` & `SUBMIT_TASK`/`LIST_TASKS` scope fields)
- `CR-17` (`mapAgentEvent.ts:164,319` `projectId` omission from `metadata`)
- `CR-18` (`sessionChatStore.ts:183,418-431` `taskToSession` keying & `hydrate` dedup)
- `CR-19` (`ChatSurface.tsx:1192-1194` `onKbScopeChange` empty `evSid`)
- `CR-20` (`useChatExecutionData.ts:154` `activityQuery` catch; `tasksHelpers.ts:133-146` `OrchestratorTaskDto.repository_id`)
- `CR-21` (`http_gateway/mod.rs:326-331`, `ws.rs:44-59,116-125,220-238` CORS / WS relay scoping / read token)
- `CR-22` (`.github/workflows/cr-l8-corpus-feedback.yml:245,249` unquoted `$baseline_arg`)
- `CR-24` (`App.tsx:2385-2388` dead `else if` branch)

## Post-Fix Verification Results (Verbatim)

- `rustfmt --edition 2024`: exited `0` on all 7 modified `.rs` files
- `cargo test --broker-run-timeout 1800 -p vox-db --lib -- hopper`: `test result: ok. 7 passed; 0 failed; 0 ignored; 0 measured; 319 filtered out; finished in 1.09s`
- `cargo test --broker-run-timeout 1800 -p vox-orchestrator --lib hopper`: `test result: ok. 36 passed; 0 failed; 0 ignored; 0 measured; 1595 filtered out; finished in 1.17s`
- `cargo test --broker-run-timeout 1800 -p vox-orchestrator-mcp --lib -- project_jj_scheduler_tools gui_ops::orchestrator gui_ops::dto::chat`: `test result: ok. 33 passed; 0 failed; 0 ignored; 0 measured; 1427 filtered out; finished in 17.59s` (`project_capsule_upsert_in_store` dead-code warning gone)
- `cargo test --broker-run-timeout 1800 -p vox-gui --bin vox-gui -- commands::hopper commands::chat commands::orchestrator remote::manifest`: `test result: ok. 75 passed; 0 failed; 0 ignored; 0 measured; 382 filtered out; finished in 1.75s`
- `pnpm --dir crates/vox-gui/ui typecheck`: exited `0`
- Vitest (`tasksHelpers.test.ts`, `useChatExecutionData.test.ts`, `ChatExecutionRail.test.tsx`, `App.test.tsx`): `Test Files  4 passed (4) / Tests  106 passed (106)` (`46.77s`)
- Static UI guard suites (`11/11` files): `Test Files  11 passed (11) / Tests  70 passed (70)` (`5.03s`)
- Playwright Chromium `VOX_E2E_PORT=1499 e2e/axis-chat-ddd-isolation.spec.ts --project=chromium`: `1 passed (13.0s)`
- `target/debug/vox ci crate-edges`: `crate-edges: OK (677 live in-tree edges within baseline)`
- `target/debug/vox ci secret-env-guard`: `secret-env-guard OK`
- `target/debug/vox ci operations-verify`: `operations-verify OK (1498 catalog rows, inventory report updated)` (`3 3` lines diff in `contracts/reports/operations-catalog-inventory.v1.json`)
