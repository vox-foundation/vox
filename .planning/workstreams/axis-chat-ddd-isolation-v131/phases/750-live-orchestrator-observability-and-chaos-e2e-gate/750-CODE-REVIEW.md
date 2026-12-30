---
phase: 750-live-orchestrator-observability-and-chaos-e2e-gate
milestone: v13.1
stream: axis-chat-ddd-isolation-v131
status: findings
depth: standard
critical_count: 0
warning_count: 11
info_count: 13
files_reviewed_list:
  - crates/vox-db/src/schema/domains/agents.rs
  - crates/vox-db/src/store/open.rs
  - crates/vox-db/src/store/ops_orchestrator.rs
  - crates/vox-orchestrator/src/orch_daemon/mod.rs
  - crates/vox-orchestrator/src/hopper/types.rs
  - crates/vox-orchestrator/src/hopper/store.rs
  - crates/vox-orchestrator/src/hopper/sqlite_store.rs
  - crates/vox-orchestrator-mcp/src/gui_ops/orchestrator.rs
  - crates/vox-orchestrator-mcp/src/gui_ops/dto/chat.rs
  - crates/vox-orchestrator-mcp/src/project_jj_scheduler_tools.rs
  - crates/vox-orchestrator-mcp/src/http_gateway/mod.rs
  - crates/vox-orchestrator-mcp/src/http_gateway/rpc_tools.rs
  - crates/vox-orchestrator-mcp/src/http_gateway/ws.rs
  - crates/vox-gui/src/commands/chat.rs
  - crates/vox-gui/src/commands/orchestrator.rs
  - crates/vox-gui/src/remote/manifest.rs
  - crates/vox-gui/ui/src/App.tsx
  - crates/vox-gui/ui/src/lib/mapAgentEvent.ts
  - crates/vox-gui/ui/src/lib/sessionChatStore.ts
  - crates/vox-gui/ui/src/components/project-tabs/ProjectTabsBar.tsx
  - crates/vox-gui/ui/src/components/project-tabs/ProjectRepoPopover.tsx
  - crates/vox-gui/ui/src/components/surfaces/Chat/ChatSurface.tsx
  - crates/vox-gui/ui/src/components/surfaces/Chat/ChatExecutionRail.tsx
  - crates/vox-gui/ui/src/hooks/useChatExecutionData.ts
  - crates/vox-gui/ui/src/components/surfaces/Tasks/tasksHelpers.ts
  - .github/workflows/cr-l8-corpus-feedback.yml
---

# Phase 750 + Follow-Ups — GSD Code Review (`depth: standard`)

- **Reviewer:** `code-reviewer` subagent (`9ba6c977-8c62-4383-b07f-bd133f73f21b`)
- **Overall Status:** `findings` (`0 Critical`, `11 Warning`, `13 Info`)
- **Fix Scope (`--fix`):** `critical_warning` (`CR-1..CR-11`)

## Critical

None.

## Warning

- **CR-1** (`crates/vox-gui/ui/src/components/surfaces/Chat/ChatSurface.tsx:937-958`, `ChatExecutionRail.tsx:945-960,1900-1919`): `onSetTaskRepo` is never passed from `App.tsx` / `ChatSurface.tsx` to `ChatExecutionRail`, so rendering the inline task Repo `<VoxSelect>` when `capsuleRepos.length > 0` creates a local-only ghost edit that never persists.
- **CR-2** (`crates/vox-orchestrator-mcp/src/gui_ops/orchestrator.rs:110-165`, `crates/vox-gui/ui/src/components/surfaces/Chat/ChatExecutionRail.tsx:883`): `HopperSubmitParams` / `hopper_submit` omit `project_id` and `repository_id` and call `.submit(...)` instead of `.submit_with_scope(...)`; `handleAddTask` omits `projectId`/`activeRepoId` in `hopperSubmit`, dropping scope on reload.
- **CR-3** (`crates/vox-db/src/store/ops_orchestrator.rs:275,336`): `orch_task_id` silently coerces out-of-range `u64 > i64::MAX` on write and negative `i64 < 0` on read into `None` without error or warning; lacks a `hopper_submit_scoped` roundtrip + boundary test.
- **CR-4** (`crates/vox-orchestrator/src/hopper/sqlite_store.rs:216-218,412-425`): `submit_with_scope` emits `HopperItemAdmitted` even if `db.hopper_submit_scoped` fails; lacks a `submit_with_scope` reload test.
- **CR-5** (`crates/vox-db/src/store/open.rs:771-773`, `crates/vox-orchestrator/src/hopper/sqlite_store.rs:960-962`): Both migration tests run `DELETE FROM schema_version;` before `migrate`, testing `current_version == 0` rather than `current_version == BASELINE_VERSION`.
- **CR-6** (`crates/vox-orchestrator-mcp/src/project_jj_scheduler_tools.rs:155-158,191-193,212-216`): `validate_remote_capsule_allowlist_roots` returns `Ok(())` when `allowlist_roots` is `None`, even if `in_human_remote_operator()` is true (fails open for internal callers of `project_capsule_upsert_in_store_with_allowlist`).
- **CR-7** (`crates/vox-gui/ui/src/App.tsx:1592,1633`): `handleLoquelaSubmit` computes `scopeKey` and passes `chatSessionId` using pre-create `activeSessionId` instead of `resolvedOriginSessionId`.
- **CR-8** (`crates/vox-gui/ui/src/App.tsx:1082-1091,2704-2716`): Bootstrap `chat_list_sessions`/`chat_create_session` and archived-session queries (`onUnarchiveSession` / `onToggleArchivedSessions`) omit `projectId` / `repositoryId`.
- **CR-9** (`crates/vox-gui/ui/src/App.tsx:811-831,1117-1124`): Switching to a project without cached `lastSessionByProjectRef` sets `userClearedForProjectSwitchRef.current = true` when stale sessions don't match, blocking auto-adoption once the target project's scoped sessions finish loading.
- **CR-10** (`crates/vox-gui/ui/src/components/surfaces/Chat/ChatExecutionRail.tsx:945-960`): `handleSetTaskRepo` lacks a per-task sequence counter; rapid `A -> B -> C` where `B` fails after `C` rolls back `C` to `A`.
- **CR-11** (`crates/vox-gui/ui/src/components/surfaces/Chat/ChatExecutionRail.tsx:2099-2110,2158-2192`): `clearSessionToolResults`, `onTriggerModeChange`, `onSaveOverlay`, and `onEvictSpoke` optimistically mutate state and `.catch(() => {})` with no rollback or user-visible error.

## Info

- **CR-12** (`crates/vox-orchestrator/src/hopper/sqlite_store.rs:125,149,196`): Unchecked casts (`row.priority as u8`, `row.submitted_at as u64`, `item.submitted_at as i64`).
- **CR-13** (`crates/vox-db/src/store/open.rs:222-235`): `hopper_inbox.resource_id` `ALTER TABLE` remains inside `if current_version < BASELINE_VERSION`.
- **CR-14** (`crates/vox-gui/src/commands/chat.rs:37,63`): `_repo_root` parameter on `create_session_scoped_impl` / `list_sessions_scoped_impl` is unused.
- **CR-15** (`crates/vox-gui/src/commands/orchestrator.rs:746-757,807,1269-1273`): `set_orchestrator_config` vs `get_orchestrator_config` enum casing mismatch for `scope_enforcement`; `:807` discards `vox_secrets::store_secret` result.
- **CR-16** (`crates/vox-orchestrator/src/orch_daemon/mod.rs:1325`): Raw `ledger_handle.read().unwrap()`; `SUBMIT_TASK`/`LIST_TASKS` do not consume/emit `project_id`/`repository_id`.
- **CR-17** (`crates/vox-gui/ui/src/lib/mapAgentEvent.ts:164,319`): `mapAgentEvent` omits `projectId` from returned `metadata`.
- **CR-18** (`crates/vox-gui/ui/src/lib/sessionChatStore.ts:183,418-431`): `taskToSession` keyed only by `taskId`; `hydrate` dedups local-only messages by `role + text.trim()`.
- **CR-19** (`crates/vox-gui/ui/src/components/surfaces/Chat/ChatSurface.tsx:1192-1194`): `onKbScopeChange` accepts events with empty/missing `evSid`.
- **CR-20** (`crates/vox-gui/ui/src/hooks/useChatExecutionData.ts:154`, `tasksHelpers.ts:133-146`): `activityQuery(...).catch(() => [])` swallows lock-activity fetch failures; `OrchestratorTaskDto` omits `repository_id`.
- **CR-21** (`crates/vox-orchestrator-mcp/src/http_gateway/mod.rs:326-331`, `ws.rs:44-59,116-125,220-238`): `CorsLayer::allow_origin(Any)` relies on outer `origin_guard`; WS live `topic_rx` and `agent_event` relays do not filter by `session_id`/project/repo server-side; WS first-message auth checks `bearer_token` + loopback `dashboard_token` only.
- **CR-22** (`.github/workflows/cr-l8-corpus-feedback.yml:245,249`): `$baseline_arg` expanded unquoted.
- **CR-23** (`crates/vox-orchestrator-mcp/src/project_jj_scheduler_tools.rs:191-193,245-249`): `project_capsule_upsert_in_store` is test-only (live dead-code warning).
- **CR-24** (`crates/vox-gui/ui/src/App.tsx:2385-2388`): Dead `else if` branch (`const action = cmd as ...;`).

## Verified Clean Areas

- `open.rs:135-161` runs `hopper_inbox` `ALTER TABLE` for `project_id`, `repository_id`, `orch_task_id` unconditionally.
- `project_jj_scheduler_tools.rs` enforces canonicalized `state.repository.root` allowlist when `in_human_remote_operator()`; `vox_jj_op_restore` excluded from `DEFAULT_ALLOWED_TOOLS` and requires approval.
- `http_gateway/rpc_tools.rs:166-175` grants `HumanRemoteOperator` only to authenticated `AccessRole::Write` callers on `vox_resolve_approval` and `vox_project_capsule_upsert`.
- `http_gateway/mod.rs` and `orch_daemon/mod.rs`: constant-time token compare, auth gate before streams, subscribe-before-replay (`OBS-02`), explicit `op_id` dedup.
- `tasksHelpers.ts` / `useChatExecutionData.ts` (F7) and `ChatExecutionRail.tsx::handleSetTaskRepo` (F3) verified clean.
- `.github/workflows/cr-l8-corpus-feedback.yml` fails closed on unknown exit codes and satisfies concurrency/timeout/cache policies.
- Policy checks: zero `unsafe`, zero raw `<select>`, zero new secret env var reads, zero retired user-visible copy, fonts `>= 11px`.
