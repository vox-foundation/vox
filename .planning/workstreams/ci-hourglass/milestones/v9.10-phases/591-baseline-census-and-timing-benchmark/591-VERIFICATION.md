---
phase: 591-baseline-census-and-timing-benchmark
verified_at: 2026-12-05
status: passed
score: "23.4/100 (BEFORE baseline)"
requirements_verified: [CENSUS-01, CENSUS-02, CENSUS-03, CENSUS-04]
---

# Phase 591 Verification Evidence

## 1. Census Tool & Baseline Artifacts
- `scripts/ci/test-health.mjs` (`752` lines) generated `.planning/workstreams/ci-hourglass/BEFORE-BENCHMARK.json` (`751` lines) and `.planning/workstreams/ci-hourglass/BEFORE-BENCHMARK.md` (`65` lines) at commit `a76970bad`.
- Rust workspace census counted `15,083` unit tests across `2,330` files and `3,744` cases across `746` standalone `crates/*/tests/*.rs` binaries (`4` consolidated `tests/it/main.rs` binaries, `41` pure static-grep standalone binaries), yielding case-weighted Hourglass `87.7% Bottom / 6.0% Middle / 6.2% Top` and Quality mean `3.6`.

## 2. Measured Baseline Runs (Commit `986a04797`)
- `pnpm -C crates/vox-gui/ui exec vitest run --reporter=json`: `186.39s` wall (`966` suites, `2,489/2,491` passed, `2` failed: `v79CvFlywheelConvergence.test.ts` at `132.05s` timeout, `urbs/layout.test.ts` at `93.09ms` wall-clock contention).
- `npx playwright test --list --project=chromium`: `518` tests in `59` spec files (`52` PR-gate specs, `10` `waitForTimeout` calls).
- `cargo build -p vox-cli --locked`: `1082.63s` cold build.
- `cargo nextest run -p vox-arch-check -p vox-eval --profile ci-gate --locked`: `38.46s` wall (`6.684s` exec, `313` passed, `5` skipped).
- `cargo nextest run -p vox-cli -p vox-eval -p vox-corpus -p vox-populi -p vox-arch-check --profile ci-gate --locked`: `652.38s` wall (`552.11s` compile/link + `100.269s` exec; `2,029/2,030` passed, `1` flaky, `1` failed, `15` skipped).
