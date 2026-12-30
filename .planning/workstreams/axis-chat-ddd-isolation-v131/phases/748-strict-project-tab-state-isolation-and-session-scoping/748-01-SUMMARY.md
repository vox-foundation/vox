---
phase: 748
plan: 01
status: complete
completed: 2026-12-30
requirements: [TAB-01, TAB-02, TAB-03, TAB-04, TAB-05]
---

# Phase 748 Plan 01 Summary: Strict Project-Tab State Isolation & Session Scoping

## Outcome
Completed Stage 1 parallel implementation (`v131_phase748.py`, 24 files, `3m 37s`), fresh-context Stage 3 Adversarial DDD Review (`748-REVIEW.md`, reviewer `7d678d43-c267-4874-81fd-f6c5c77bdf44`, `C1..C4`, `H1..H7`, `M1..M6`, `L1`), Stage 4 parallel remediation (`v131_phase748_stage4.py`, 25 files, `6m 20s`), and final 2-file Rust follow-up (`message/tests.rs`, `agent_loop.rs`).

## Delivered
- **TAB-01 (Provider Lift & Default Tab):** Lifted `ProjectTabProvider` above `App` with `useHasProjectTabProvider()` standalone fallback in `AppShell`, auto-seeded a default editable Project Tab when `listProjectCapsules()` returns `[]`, added `reqSeqRef` stale-response guard, and scoped `useChatSessions` by `{ projectId, repositoryId }` without snapping back to Project A on empty tab switches.
- **TAB-02 (Draft, Chip, Model, Skill & Event Partitioning):** Partitioned `activeSkill`, `skillExclusions`, `chatModelOverride`, composer drafts, prompt history, and chips per `project::session` scope in `App.tsx`/`Loquela.tsx`; eliminated global `state.active_skill_id` poisoning (`CDX-04`) via `CURRENT_ACTIVE_SKILL_ID` task-local scoping in `dispatch.rs`, `agent_loop.rs`, `batch_and_eval_gate.rs`, and `skills_tools.rs`; scoped `vox:context-pins-change`, `vox:session-posture-change`, `vox:kb-scope-change`, and `vox:spoke-policy-change` events.
- **TAB-03 (Ledger, Rail & Terminal Bridge Isolation):** Partitioned `taskLedgerSync.ts` into `Map<scopeKey, LedgerScopeState>` with explicit captured `scopeKey` passed across async boundaries; partitioned `terminalBridge.ts` snapshots, `pendingConsoleFocus`, and `pendingOpenRunbook` per project; partitioned `taskStickyRegistry` and reset `ChatExecutionRail`/`PlanPanel`/`TaskCockpit` local maps on `(projectId, sessionId)` change with `scopeGenRef` guards.
- **TAB-04 (Unified Pins, Per-Session Compaction/Posture & `steerChatQueue`):** Unified `SessionContextPinDto` `{ id, label, kind, value, scope }` with label-prefix inference (`@kb:`, `@rule:`, `@file:`) across `context_budget.rs` and `preamble_and_retrieval.rs`; cleared pins cleanly on empty `[]` switch; keyed compaction strategy (`gui.context_budget.strategy.<sid>`) and posture (`sampling_temp`/`grounding_floor`) per session without clobbering `gui.chat_posture.default` or global strategy in either `context_budget.rs` or `posture_and_routing.rs`; passed real `sessionId` to `steerChatQueue`.
- **TAB-05 (Background Correlation, `hydrate` & `SecretaryToast`):** Correlated background/spawn UI appends and store runs onto `originChatSessionId` while keeping distinct `newBackgroundSessionId()` on `chat_turn`; cleaned up `agentToTask` on `failRun`, `pendingTimeout`, `task_failed`, `task_cancelled`, `task_completed`, and `tool_timed_out`; handled `task_cancelled` bubble status in `chatCorrelation.ts`; reconciled DB rows cleanly in `hydrate`; failed `SecretaryToast` closed when `activeSessionId === ''` or mismatched.

## Follow-Up Note
- Auto-seeded default capsule CRUD / `+ New Project` button wiring lands in Phase `749` (`VIS-01`, `VIS-02`).
