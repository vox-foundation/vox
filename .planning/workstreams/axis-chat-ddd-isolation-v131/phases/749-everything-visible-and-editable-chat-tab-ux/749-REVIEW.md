# Phase 749 — Fresh-Context Adversarial DDD Review (`749-REVIEW.md`)

**Reviewer:** `Phase 749 Stage 3 Adversarial DDD Reviewer` (`a7202f91-bb83-49ab-a3b6-fa18325b5a2a`, read-only)  
**Scope:** All 16 Phase 749 Stage-1 files (`VIS-01..05`) plus cross-checks in `chatSend.ts`, `useChatSessions.ts`, `ContextWindowMeter.tsx`, `BreadcrumbBar.tsx`, `e2e/review/audits.ts`, and `commands/chat.rs`.  
**Remediation:** Parallel Stage-4 `/workflows` pipeline (`v131_phase749_stage4.py`).

## Findings Table

| ID | Severity | File:Line | Concrete Failure Scenario | Disposition |
|---|---|---|---|---|
| **C1** | Critical | `App.tsx:693,1471,1707`; `chatCorrelation.ts:14-44`; `chatSend.ts:24-35`; `commands/chat.rs:480-496` | `compaction_audit` and `posture_audit` live only in ephemeral React `turnAuditsBySession` and are lost on reload. | Remediating in Stage 4 (honest FE/BE persistence via `reply_metadata_json` or tracked if `vox-db` schema differs) |
| **C2** | Critical | `AppShell.tsx:189-195`; `ProjectTabsBar.tsx:115`; `BreadcrumbBar.tsx:91`; `ChatSurface.tsx:2000` | `ProjectTabsBar` + empty `BreadcrumbBar` wrapper + `chat-top-header-bar` exceed `headerChromeHeightPx <= 56`. | Remediating in Stage 4 (compact header chrome; hide empty wrapper on `chat`) |
| **H1** | High | `ProjectTabsBar.tsx:120-217` | Non-`tab` `<button data-project-settings>` placed inside `role="tablist"` violates WAI-ARIA `aria-required-children`. | Remediating in Stage 4 (move settings trigger outside `role="tablist"`) |
| **H2** | High | `ChatSurface.tsx:503-532`; `App.tsx:2362-2374` | `displaySessionTitle` defaults to raw `activeId`; no rollback on failed rename; `onBlur` commits half-typed draft during session switch. | Remediating in Stage 4 |
| **H3** | High | `ChatExecutionRail.tsx:1265-1290` | Compaction strategy change lacks rollback on error and `strategyReqSeqRef` stale-response guard. | Remediating in Stage 4 |
| **H4** | High | `ChatExecutionRail.tsx:1704-1721,1902-1942` | Substring-heuristic fake Spoke badge and hardcoded `Goal Anchor: Kept · 4,000 BPE` defaults shown without turn audit. | Remediating in Stage 4 |
| **H5** | High | `ProjectTabContext.tsx:86-90,153` | Archived capsule IDs leak into `activeProjectId` when `showArchived === false`. | Remediating in Stage 4 |
| **H6** | High | `ChatExecutionRail.tsx:86-96,1502-1615` | `ChatExecutionTask` lacks per-task `repositoryId` / target repo selector. | Tracked follow-up / session-scoped target repo selector already live (add optional display badge when present) |
| **M1** | Medium | `projectTabsMutationsRpc.ts:105-124` | `createProjectCapsule` deterministically overwrites duplicate/archived slug. | Remediating in Stage 4 |
| **M2** | Medium | `ProjectRepoPopover.tsx:89-105` | Stale unsaved drafts persist across popover close/reopen. | Remediating in Stage 4 |
| **M3** | Medium | `ChatExecutionRail.tsx:752-755`; `ChatSurface.tsx:969-990` | `setSessionContextPins` swallows errors without rollback or notice. | Remediating in Stage 4 |
| **M4** | Medium | `App.tsx:2098` | Toast body contains retired `"Loquela"` copy (`-> Loquela`). | Remediating in Stage 4 |
| **M5** | Medium | `ChatExecutionRail.tsx:1796-1840`; `ChatSurface.tsx:1224-1236` | Duplicate compaction strategy controls + `sr-only` focusable `kb-context-inspector-toggle`. | Remediating in Stage 4 |
| **L1** | Low | `ProjectTabsBar.tsx:156` | Unescaped CSS attribute selector in keyboard nav. | Remediating in Stage 4 |
| **L2** | Low | `chatCorrelation.ts`; `ChatExecutionRail.tsx` | Internal retired identifiers/comments (not user-visible copy). | Deferred cleanup |
| **L3** | Low | `ChatExecutionRail.tsx:860-1180` | Optimistic `recordTaskLedgerOp` called before IPC resolves. | Remediating key handlers in Stage 4 |
