# Phase 596 Summary — `test-health` Gate, CI Hardening & AFTER Benchmark

**Completed:** 2026-12-05
**Commit:** `7d415e25c`
**Workstream:** `ci-hourglass` (`v9.10`)
**Requirements Closed:** `GATE-01`, `GATE-04`

## What Changed

1. **Enforced CI Health & UI Coverage Gates (`.github/workflows/ci.yml`, `vitest.config.ts`, `scripts/ci/test-health.mjs`):**
   - Wired `node scripts/ci/test-health.mjs --check` into `.github/workflows/ci.yml` (`linux` and `ui` jobs) plus `NODE_V8_COVERAGE` floor enforcement (`--min-ui-lines 50`).
   - Configured explicit `coverage.include` and thresholds in `crates/vox-gui/ui/vitest.config.ts` and updated `scripts/ci/test-health.mjs` to parse V8 line coverage and verify all Determinism/Coverage/Speed/Hourglass invariants.
2. **AFTER Benchmark & GSD Ledger Closure:**
   - Recorded post-hardening metrics in `.planning/workstreams/ci-hourglass/AFTER-BENCHMARK.{json,md}` showing Composite Score improvement **`23.4 -> 61.3 / 100` (+37.9)**.
   - Updated `.planning/workstreams/ci-hourglass/{REQUIREMENTS,ROADMAP,STATE}.md`.
