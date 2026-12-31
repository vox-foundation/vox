---
phase: 760-zero-paper-subagents-worktree-isolation-and-concilium-control
milestone: v13.3
stream: axis-deep-observability-reality-v133
plan: 760-01
status: partial
completed_reqs: [SUBAGENT-01]
pending_reqs: [SUBAGENT-02, SUBAGENT-03, SUBAGENT-04, SUBAGENT-05, SUBAGENT-06]
---

# Phase 760 Plan 01 Summary

- **`SubAgentsView.tsx`:** Removed hardcoded `demoChildren` (`helper-a`, `../worktree-helper-a`, `helper-b`, `../worktree-helper-b`), gated `ParallelBatchConfirm` behind explicit `New Parallel Batch` button with empty initial children, and surfaced `fetchTree()` errors via `pushToast`.
- **`ParallelBatchConfirm.tsx` & test:** Upgraded `text-[10px]` to `text-[11px]`, forwarded active `projectId` / `repositoryId` with `'run_now'`, disabled Launch on empty drafts, and stopped falsely marking children `'succeeded'` upon `hopperSubmit` resolve (leaves `'running'` until backend reports completion).
- **`ConciliumView.tsx`:** Removed `// Offline / mock fallback` catch block in `handlePilotAction` — real errors now emit error toasts + `lastReceipt` without mutating snapshot state.
- **Verified:** `typecheck` exit `0`, `SubAgentsView.test.tsx` `5/5`, `ParallelBatchConfirm.test.tsx` `2/2`, `surfaceHonesty.guard.test.ts` `1/1`.
