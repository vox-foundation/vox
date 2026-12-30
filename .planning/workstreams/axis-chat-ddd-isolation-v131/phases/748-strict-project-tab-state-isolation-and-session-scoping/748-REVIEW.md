# Phase 748 — Fresh-Context Adversarial DDD Review (`748-REVIEW.md`)

**Reviewer:** `Phase 748 Stage 3 Adversarial DDD Reviewer` (`7d678d43-c267-4874-81fd-f6c5c77bdf44`, read-only)  
**Scope:** All 24 Phase 748 Stage-1 files (`TAB-01..05`) plus cross-checks in `skills_tools.rs`, `posture_and_routing.rs`, `batch_and_eval_gate.rs`, `useChatSessions.ts`, `buildChatTurn.ts`, `chatCorrelation.ts`, `tasksHelpers.ts`.  
**Remediation:** Parallel Stage-4 `/workflows` pipeline (`v131_phase748_stage4.py`).

## Findings Table

| ID | Severity | File:Line | Concrete Failure Scenario | Disposition |
|---|---|---|---|---|
| **C1** | Critical | `useChatSessions.ts:22-26,43-49`; `App.tsx:726-749,1012-1016,1794-1802`; `buildChatTurn.ts:11-20,99-139` | `useChatSessions` omits `projectId`/`repositoryId`; empty-project tab switch snaps back to Project A's session; `/plan` drops scope; `buildChatTurn` omits `project_id`/`repository_id`. | Remediating in Stage 4 |
| **C2** | Critical | `posture_and_routing.rs:308-339,366-386` | `persist_session_chat_posture` overwrites `"gui.chat_posture.default"` and strips `sampling_temp`/`grounding_floor`. | Remediating in Stage 4 |
| **C3** | Critical | `skills_tools.rs:227-239,255`; `dispatch.rs:21-27,308-314`; `batch_and_eval_gate.rs:341-348,511-521` | `vox_skill_use` mutates global `state.active_skill_id`; `agent_loop` never scopes `CURRENT_ACTIVE_SKILL_ID`. | Remediating in Stage 4 |
| **C4** | Critical | `App.tsx:371,417-421,1639`; `Loquela.tsx:557-579` | `chatModelOverride` is global; `chips` unpartitioned; `Loquela` local refs lost on unmount/tab switch. | Remediating in Stage 4 |
| **H1** | High | `Loquela.tsx:266-274,339-355,403-409,421-428,433-498` | Missing posture fields linger on session switch; `userTouchedControlRef` sticks forever; `resolve_default_task_policy` lacks `cancelled` guard; posture events unscoped. | Remediating in Stage 4 |
| **H2** | High | `ChatSurface.tsx:862-894,938-945`; `ChatExecutionRail.tsx:314,511-520,625,1039`; `PlanPanel.tsx:207-212`; `BottomStatusBarRoutingPopover.tsx:121` | Unscoped `vox:context-pins-change`, `vox:session-posture-change`, `vox:spoke-policy-change`, and `TASK_LEDGER_DELTA_EVENT` bleed across tabs. | Remediating in Stage 4 |
| **H3** | High | `taskLedgerSync.ts:62-66`; `App.tsx:713-715,1436,1592`; `ChatExecutionRail.tsx`; `PlanPanel.tsx`; `TaskCockpit.tsx` | Async ops rely on mutable module-level `activeScopeKey` instead of captured `scopeKey`; `useEffect` lags initial render. | Remediating in Stage 4 |
| **H4** | High | `ChatSurface.tsx:464,690,783-784`; `TaskCockpit.tsx:46-48`; `ChatExecutionRail.tsx`; `PlanPanel.tsx` | `taskStickyRegistry` unpartitioned in `ChatSurface`; `ChatExecutionRail` resets only on `sessionId` (not `projectId`), initializes `contextPins` to default fixtures, lacks `scopeGenRef`. | Remediating in Stage 4 |
| **H5** | High | `sessionChatStore.ts:304-334`; `App.tsx:1369-1404,1942-1962` | `hydrate` duplicates persisted `failed` assistant and streaming user rows, drops unpersisted `done` bubbles; `hydrateChatSession` lacks stale-response guard. | Remediating in Stage 4 |
| **H6** | High | `App.tsx:1495,1505,1544-1563,1726,1778,1807,1945`; `tasksHelpers.ts:189-192` | Background tasks use orphaned `bg-task-...` id for UI append/budget/store; `/plan` can assign `bgId` to `activeSessionId`; `filterBySession` ignores `chat_session_id`. | Remediating in Stage 4 |
| **H7** | High | `ChatSurface.tsx:701-712,2002` | `SecretaryToast` fails open when `activeId === ''` or `payload.session_id` is empty; background proposal overwrites active toast. | Remediating in Stage 4 |
| **M1** | Medium | `context_budget.rs:42-63`; `preamble_and_retrieval.rs:538-563`; `ChatExecutionRail.tsx:78-81`; `ChatSurface.tsx:904,914` | Legacy `{ id, label }` pins default `value` to `id` (`ctx-1`) instead of inferring from `label`. | Remediating in Stage 4 |
| **M2** | Medium | `ProjectTabContext.tsx:22-33,58-73,105`; `ProjectTabsBar.tsx:121-129` | `refresh()` lacks request-seq guard; `activeProjectId` masks unknown id; auto-seeded tab CRUD/new button wired in Phase `749`. | Seq guard + exact id in Stage 4; CRUD UI in Phase `749` |
| **M3** | Medium | `Loquela.tsx:399-416,1770`; `ChatExecutionRail.tsx:640,654,1615` | Empty `sessionId` writes to `.default` / global strategy keys; routing pick clears global override. | Remediating in Stage 4 |
| **M4** | Medium | `terminalBridge.ts:55-82` | `pendingConsoleFocus` and `pendingOpenRunbook` are global singletons instead of per-project. | Remediating in Stage 4 |
| **M5** | Medium | `ChatExecutionRail.tsx:464,476,489,1933` | Git checkpoints fall back to `'default-session'` when `sessionId` is empty. | Remediating in Stage 4 |
| **M6** | Medium | `App.tsx:318-329`; `chatCorrelation.ts:254-440`; `sessionChatStore.ts:242-259` | `pendingTimeout` skips `clearAgentMappingsForTask`; `chatCorrelation.ts` lacks `case 'task_cancelled':`. | Remediating in Stage 4 |
| **L1** | Low | `sessionChatStore.test.ts:127-135`; `ChatExecutionRail.test.tsx:872-883` | Tests mask numeric DB user/failed id duplication and unscoped `sessionId: undefined` pin events. | Remediating in Stage 4 |
