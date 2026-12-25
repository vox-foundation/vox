# Axis overhaul before → after REPORT

Generated: 2026-12-24T07:37:58.438Z
Baseline: `before-2026-12-21` → After: `after-2026-12-24`

## Waves A–D closure summary

- **Wave A (PR hygiene + real E2E):** Rebased `f3c44bca9..31efcb6db` cleanly onto `origin/main` on `feat/axis-competitive-harness-v120`; fixed 7 `tsc --noEmit` errors; fixed `addMockInitScript(page, installTauriMock, '<viewKey>')` and removed all soft-skip guards in `e2e/axis-competitive-harness.spec.ts` (3/3 passed).
- **Wave B (`UsageTracker` free-pool budgets, FREE-02):** Added `GET /api/v2/models/free-pool-budgets` (`UsageTracker::remaining_all()` with `resolve_provider_limits()` fallback), `get_free_pool_budgets` Tauri command, and live `FreePoolRiskStrip` binding with fail-closed paid refusal.
- **Wave C (worktree provisioner + cockpit fan-out, PAR-01/03):** Added `validate_worktree_batch` + `provision_parallel_worktrees` Tauri command, `ParallelBatchConfirm` pre-launch provisioning gate, `TaskCockpit` `Run parallel` / `Force serial` controls, and `.vox-worktrees/helper-*` demo paths.
- **Wave D (POL-01 + archive):** Replaced 20 silent `.catch(() => {})` calls in Chat (`PlanPanel.tsx`, `ChatExecutionRail.tsx`, `ChatSurface.tsx`) with `console.debug(...)` diagnostics; grouped Needs You secondary approval actions (`Reject`, `Inspect Diff`) apart from the single primary `Approve` CTA and replaced test `() => {}` stubs with `vi.fn()`; refreshed `after-2026-12-24/report.json` and archived milestone v12.0 under `.planning/milestones/v12.0-*.md`.

| Surface | before compositeCode | after compositeCode | Δ |
|---|---:|---:|---:|
| chat | 27 | 57 | +30.00 |
| tasks | 84.5 | 84.5 | 0.00 |
| sub-agents | 72 | 70 | -2.00 |
| flow | 99.4 | 99.4 | 0.00 |
| runs | 99 | 99 | 0.00 |
| needs-you | 53.5 | 83.5 | +30.00 |
| harness-health | 93.5 | 93.5 | 0.00 |
| harness-redirect | 59.9 | 58.9 | -1.00 |
| status-chrome | 56.4 | 81.4 | +25.00 |

## CV-03 honesty
Static `compositeCode` deltas reflect both real cleanup (Chat silent `.catch` blocks replaced with `console.debug`, Sidebar dead session handlers gated, Needs You secondary approval actions grouped apart from primary `Approve`) and regex-level test-stub cleanup (`NeedsYou/__tests__` `() => {}` → `vi.fn()`). Minor dips on `sub-agents` (-2.00) and `harness-redirect` (-1.00) reflect newly wired `ParallelBatchConfirm` and `HarnessRiver` interactive controls. Pixel CV matrix remains optional; capability wiring + fail-closed free-only + sticky cockpit + real worktree isolation + river deep-link + hard Playwright assertions are the ship bar.
