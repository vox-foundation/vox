# Axis overhaul before → after REPORT

Generated: 2026-12-21T21:03:58.203Z

## Gap-closure pass (post-684)

Closes limitations called out after autonomous v12.0 ship:
- Sticky merge on ChatSurface plan fetch (TASK-03 live path)
- FreePoolRiskStrip live explain_routing + setSessionChatPosture (FREE-02/03, RISK-02/04)
- ParallelBatchConfirm hopperSubmit with worktree affinity (PAR-01)
- Needs You → river deep-link event (RIV-04)
- Sidebar dead session handlers gated; StaticBackendStatusProvider refresh real
- Playwright steppers: e2e/axis-competitive-harness.spec.ts
- FreePoolRiskStrip infinite-render bug fixed (stable DEFAULT_FREE_BUDGETS)

| Surface | before compositeCode | after compositeCode | Δ |
|---|---:|---:|---:|
| chat | 27 | 27 | 0.00 |
| tasks | 84.5 | 84.5 | 0.00 |
| sub-agents | 72 | 70 | -2.00 |
| flow | 99.4 | 99.4 | 0.00 |
| runs | 99 | 99 | 0.00 |
| needs-you | 53.5 | 53.5 | 0.00 |
| harness-health | 93.5 | 93.5 | 0.00 |
| harness-redirect | 59.9 | 58.9 | -1.00 |
| status-chrome | 56.4 | 81.4 | 25.00 |

## CV-03 honesty
compositeCode may stay flat where feature surface grew; capability wiring + fail-closed free-only + sticky cockpit + isolation + river deep-link are the ship bar. Dead-handler gate on Sidebar reduces clickable no-ops.
