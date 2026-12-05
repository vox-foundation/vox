# Phase 591 Summary — Baseline Census & Timing Benchmark

**Completed:** 2026-12-05
**Commit:** `a76970bad`
**Workstream:** `ci-hourglass` (`v9.10`)
**Requirements Closed:** `CENSUS-01`, `CENSUS-02`, `CENSUS-03`, `CENSUS-04`

## What Changed

1. **Repository-wide Test Health Census Tool (`scripts/ci/test-health.mjs`):**
   - Implemented `--census`, `--json`, and `--check` modes classifying all Rust `#[test]` cases (`crates/*/src/**/*.rs`), standalone and consolidated integration binaries (`crates/*/tests/`), `crates/vox-gui/ui` Vitest suites, and Playwright specs into the `50/20/30` (`Bottom / Middle / Top`) Hourglass model.
   - Added the 1–5 Quality Truth-Table rubric (`1` dead/ignored, `2` static source-grep or shallow UI boilerplate, `3` happy-path only or Hourglass mismatch, `4` hermetic + concrete assertions + edge cases, `5` Level 4 + invariant/`proptest`/`@require`/`@ensure`/golden contract) and the 0–100 Composite Score (`hourglass` 25 + `quality` 25 + `speed` 20 + `coverage` 15 + `determinism` 15).
2. **Baseline Timing & Health Capture (`.planning/workstreams/ci-hourglass/BEFORE-BENCHMARK.{json,md}`):**
   - Measured baseline `23.4 / 100` (`Hourglass 0.0`, `Quality 16.3`, `Speed 0.0`, `Coverage 7.1`, `Determinism 0.0`) on commit `986a04797` under dead-proxy isolation.
   - Recorded baseline timings: UI Vitest `186.39s` (`2489/2491`, 2 failures), Playwright Chromium `518` tests in `59` specs (`10` `waitForTimeout` calls across `5` PR-gate specs), `vox-cli` cold build `1082.63s`, Fast Rust slice `38.46s` (`313` passed, `5` skipped), Core Rust slice `652.38s` (`552.11s` compile/link tax; `2029/2030`, 1 flaky, 1 failed, 15 skipped), and `746` standalone `crates/*/tests/*.rs` binaries (`41` static-grep).
