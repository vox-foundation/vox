---
phase: 763-scoped-actionable-orchestration-surfaces-and-deep-links
milestone: v13.3
stream: axis-deep-observability-reality-v133
status: verified
---

# Phase 763 Verification (`ORCH-SURF-01..06`)

## Requirement Status
- **ORCH-SURF-01:** Verified (`ApprovalsView.tsx` persists permission mode per project in `VoxDb`, defaults unconfigured scoped tabs to `'ask'` without bleeding global `getPermissionMode()` singleton, and supports scoped `(project_id, repository_id, tool)` allowlist revocation).
- **ORCH-SURF-02:** Verified (`ActivitySurface.tsx` renders structured scope columns, numeric `cost_usd`, and expandable `detail_json`).
- **ORCH-SURF-03:** Verified (`RunsView.tsx` adds step-by-step timelines, server-side `(project_id, repository_id)` scoping, `refreshGenRef` + `prevScopeKeyRef` race guards, and `vox_gui_run_cancel` / `vox_gui_run_retry`).
- **ORCH-SURF-04:** Verified (`AgentFlow.tsx` uses typed `vox_workflow_{list,inspect,signal,drain}` RPCs via `workflow_and_runs.rs` `448` non-blank LOC).
- **ORCH-SURF-05:** Verified (`navigateToOrchestrationEntity` deep-links across Chat, Execution Rail, Tasks, Sub-Agents, Approvals, Activity, Runs, and Flow).
- **ORCH-SURF-06:** Verified (Remote Axis `/v1/tools/call`, `/api/v2/*`, `/v1/ws` parity verified; `crates/vox-gui/ui/e2e/fixtures/remote-gate-mesh-console.json` byte-intact).

## Closed Follow-Ups & Review Notes
- Closed: Server-side `(project_id, repository_id)` scoping on `list_gui_runs` (`gui_ops/dto/orchestrator.rs`, `gui_ops/orchestrator.rs`, `commands/runs.rs`, `RunsView.tsx`, `RunsView.test.tsx`, `liveDaemonHarness.ts`) with component-wise canonicalizing `norm_scope_path` (handles macOS `/var` -> `/private/var` missing worktree descendants and rejects `..` traversal), dual-store capsule lookup, fail-closed missing capsule behavior, and `RUNS_MAX_LIMIT = 500`.
- Code review: [`764-REVIEW.md`](../764-zero-mock-live-daemon-playwright-e2e-and-chaos-closeout/764-REVIEW.md) (`0 Critical open`, `0 Warning open`).

## Commands & Verbatim Output (Post-Review)
- `RunsView.test.tsx`: `9 passed (9)` (within `6/6 files, 64/64 tests` Vitest run, `6.11s`).
- `cargo test --broker-run-timeout 900 -p vox-gui --bin vox-gui -- commands::runs commands::harness`: `test result: ok. 23 passed; 0 failed; 0 ignored; 0 measured; 436 filtered out; finished in 0.03s`.
- `cargo test --broker-run-timeout 900 -p vox-orchestrator-mcp --lib -- turn_events git_tools filter_gui_run_rows_by_scope memory_tools`: `test result: ok. 50 passed; 0 failed; 0 ignored; 0 measured; 1445 filtered out; finished in 1.17s`.
- `git diff -- crates/vox-gui/ui/e2e/fixtures/remote-gate-mesh-console.json`: empty (byte-intact).
- `VOX_E2E_PORT=1523 /opt/homebrew/bin/timeout 300s pnpm --dir crates/vox-gui/ui exec playwright test e2e/axis-deep-observability-live.spec.ts --project=chromium`: `2 passed (37.2s)`.
