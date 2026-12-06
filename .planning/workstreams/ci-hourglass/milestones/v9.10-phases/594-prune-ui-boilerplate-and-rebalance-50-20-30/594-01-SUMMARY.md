# Phase 594 Summary — Prune UI Boilerplate & Rebalance 50/20/30

**Completed:** 2026-12-05
**Commit:** `786ae89fb`
**Workstream:** `ci-hourglass` (`v9.10`)
**Requirements Closed:** `PRUNE-01`, `PRUNE-02`, `PRUNE-03`, `PRUNE-04`

## What Changed

1. **Pruned Shallow/Duplicate UI Suites & Fixed Wall-Clock Flakes:**
   - Pruned duplicate `Console/__tests__/BlockStreamView.test.tsx` and merged fragmented single-concern test files into consolidated component suites: `Sidebar.branding.test.tsx` -> `Sidebar.test.tsx`, `ActivitySurface.{a11y,listeners}.test.tsx` -> `ActivitySurface.test.tsx`, `SubAgentActivityStream.test.tsx` & `SubAgentGraph.test.tsx` -> `SubAgentsView.test.tsx`, and `Tasks.{composer,copy,listeners}.test.tsx` -> `TasksView.test.tsx` (reducing Rating 2 shallow boilerplate files from `60` to `46`).
   - Fixed the `132.05s` timeout in `crates/vox-gui/ui/e2e/review/v79CvFlywheelConvergence.test.ts` and wall-clock contention failures in `src/components/gamify/urbs/layout.test.ts` and `src/lib/capabilityRank.test.ts`.
   - Strengthened contract/edge assertions in `LineChartWidget.test.tsx`, `VerificationFunnelFooter.test.tsx`, and `pathfinding.test.ts`, and added `src/lib/navigation.contract.test.ts` (`@require`/`@ensure` navigation contracts; Rating 5 suites `68 -> 70`).
2. **Removed All `waitForTimeout` Sleeps in PR-Gate Playwright Specs:**
   - Replaced all `10` `waitForTimeout` calls across `5` PR-gate Playwright specs (`capability-explorer.spec.ts`, `chat-interactions.spec.ts`, `error-states.spec.ts`, `notices.spec.ts`, `screenshots.spec.ts`) with deterministic condition-based waits.
