# Phase 748: Strict Project-Tab State Isolation & Session Scoping - Context

**Gathered:** 2026-12-29
**Status:** Ready for planning
**Mode:** Smart Discuss recommended defaults (autonomous mode)

<domain>
## Phase Boundary

Lift `ProjectTabProvider` above `App` (with standalone fallback in `AppShell`), auto-seed a default editable Project Tab when zero capsules exist, partition all UI and backend state (`active_skill_id` `CDX-04`, drafts, chips, `taskLedgerSync`, `terminalBridge`, `PlanPanel`, `taskStickyRegistry`, context pins `{ id, label, kind, value, scope }`, per-session posture/compaction, `steerChatQueue`), and correlate background `/spawn` tasks to `(project_id, chat_session_id)`.
</domain>

<decisions>
## Implementation Decisions

### First-Launch Bootstrap (Grey Area 2 Q1)
- Auto-seed a default editable Project Tab for the startup workspace repo when zero capsules exist so `ProjectTabsBar` and repo bindings are always visible and editable.

### Mid-Session Repo Switching (Grey Area 2 Q3)
- Keep one unified project-tab chat session while stamping each turn, task, and tool call with the active target `repository_id`.

### Strict Partitioning
- Lift `ProjectTabProvider` above `App.tsx` while keeping a safe fallback provider inside `AppShell.tsx` for standalone `AppShell.test.tsx`.
- Pass `active_skill_id` per request in MCP dispatch execution context (`CDX-04`) instead of mutating global `ServerState.active_skill_id`.
- Unify `SessionContextPinDto` as `{ id, label, kind, value, scope }` across `context_budget.rs` and `preamble_and_retrieval.rs:514-534`, accepting empty `[]` on switch in `ChatExecutionRail.tsx:545`.
- Key compaction strategy per session (`gui.context_budget.strategy.<session_id>`), pass real `sessionId` (plus `samplingTemp`/`groundingFloor`) in `Loquela` posture RPCs without clobbering `"gui.chat_posture.default"`, and pass real `sessionId` to `steerChatQueue`.
- Correlate background tasks and `/spawn` turns to `(project_id, chat_session_id)`, clear `agentToTask` on cancel/interrupt/timeout, reconcile DB messages on `hydrate`, and filter `SecretaryToast` to the active tab/session.
</decisions>

<code_context>
## Existing Code Insights

- `crates/vox-gui/ui/src/components/layout/AppShell.tsx` mounts `<ProjectTabProvider>` below `App.tsx`.
- `crates/vox-orchestrator-mcp/src/server_state.rs:132` holds global `active_skill_id`.
</code_context>

<specifics>
## Specific Ideas

Zero bleed under rapid tab switches mid-stream; preserve `AppShell.test.tsx`.
</specifics>

<deferred>
## Deferred Ideas

None — scoped strictly to `TAB-01..05`.
</deferred>
