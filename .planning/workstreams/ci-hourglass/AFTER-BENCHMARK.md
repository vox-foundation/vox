# AFTER-BENCHMARK — Milestone `v9.10` (`--ws ci-hourglass`)

**Captured:** 2026-12-05 (branch `feat/ci-hourglass-v9.10`)  
**Isolation:** `HTTPS_PROXY=http://127.0.0.1:9 HTTP_PROXY=http://127.0.0.1:9 NO_PROXY=127.0.0.1,localhost`, `RUSTC_WRAPPER=sccache`

---

## 1. BEFORE vs AFTER Composite Score (`23.4` -> `61.3 / 100`)

| Dimension | BEFORE | AFTER | Max | Delta | Key Drivers |
|---|---:|---:|---:|---:|---|
| **Hourglass (`50/20/30`)** | 0.0 | **6.2** | 25 | +6.2 | Eliminated all `41` static-grep standalone binaries (`penalty 10.0 -> 0.0`); added `@require`/`@ensure` navigation contracts |
| **Quality (`1–5` Truth-Table)** | 16.3 | **16.3** | 25 | 0.0 | Mean `3.6`; pruned/merged shallow UI files (`60 -> 46` R2), strengthened `LineChartWidget`/`VerificationFunnelFooter`/`pathfinding`, added `navigation.contract.test.ts` (`68 -> 70` R5) |
| **Speed** | 0.0 | **8.8** | 20 | +8.8 | `fullWallS: 838.77s -> 360.27s` (`2.8/6`); `arch: 0/6 -> 6/6` (`746 -> 247` standalone Rust binaries, `0` static-grep binaries, shared `vox-cli-bin` artifact) |
| **Coverage** | 7.1 | **15.0** | 15 | +7.9 | Measured UI V8 coverage `89.9%` (`10.0/10`) + enforced `NODE_V8_COVERAGE` floor in `ci.yml` (`3/3`) + `vitest.config.ts` `coverage.include` (`2/2`) |
| **Determinism** | 0.0 | **15.0** | 15 | +15.0 | `retries = 0` (`nextest`/`vitest`/`playwright`); `golden_behavioral_gate` un-quarantined; `0` PR-gate E2E sleeps (`10 -> 0`); dead-proxy baked into configs; `test-health.mjs --check` wired in `ci.yml` |
| **Composite Total** | **23.4** | **61.3** | **100** | **+37.9** | — |

---

## 2. Measured Timings & Pass Rates (`BEFORE` vs `AFTER`)

| Metric | BEFORE | AFTER | Delta / Status |
|---|---:|---:|---|
| **UI Vitest wall time** | `186.39s` (`2489/2491`, **2 failed**) | `145.71s` w/ `NODE_V8_COVERAGE` (`83.56s` plain) | **`2483/2483` passed (`0` failed, `retry: 0`)** |
| **Playwright PR-gate sleeps** | `10` `waitForTimeout` calls in `5` specs | **`0` calls** | **100% removed** (`518` Chromium tests in `59` specs) |
| **Rust fast slice (`vox-arch-check` + `vox-eval`)** | `38.46s` (`313 passed, 5 skipped`) | `46.21s` (`335 passed, 5 skipped`; `21.36s` warm) | Absorbed consolidated workspace `static_contracts` (+22 tests) |
| **Rust core slice (`vox-cli` + `vox-eval` + `vox-corpus` + `vox-populi` + `vox-arch-check`)** | `652.38s` (`2029/2030`, **1 flaky, 1 failed**) | **`214.56s`** (`2052/2052`, **0 flaky, 0 failed**) | **`-67.1%` wall time** (`552.11s -> 96.42s` compile/link) under `retries = 0` |
| **Combined `fullWallS` (`core + UI`)** | `838.77s` | **`360.27s`** | **`-57.0%` wall time** |
| **Standalone `crates/*/tests/*.rs` binaries** | `746` (`41` static-grep) | **`247` (`0` static-grep)** | **`-499` standalone test binaries** (`-66.9%`) |
| **`vox ci pre-push --ci`** | — | **PASSED (`118.5s`, 9539 doc links OK)** | All 36 `ssot-drift` + `workflow_policy_guard` + `check-links` green |
| **`vox-cli::ci_workflow_contract`** | — | **PASSED (all contract tests)** | Including `nested_cargo_tests_are_grouped_and_excluded_from_the_gate` |
| **`golden_behavioral_gate`** | Quarantined in `ci-gate` | **Un-quarantined & PASSED** | Runs via shared `vox-cli-bin` artifact in `ci.yml` |
| **`node scripts/ci/test-health.mjs --check`** | Exit `1` | **Exit `0` (`uiV8Pct = 89.9%`)** | Enforced in `.github/workflows/ci.yml` (`linux` & `ui` jobs) |

---

## 3. Verification Commands Run After Final Edit

- `./target/debug/vox ci pre-push --ci` — exit `0` (`118.5s`)
- `pnpm -C crates/vox-gui/ui typecheck` — exit `0`
- `NODE_V8_COVERAGE=/tmp/vox-ui-v8-after pnpm -C crates/vox-gui/ui exec vitest run --reporter=json --outputFile=/tmp/vox-ui-after.json` — exit `0` (`951/951` suites, `2,483/2,483` tests passed in `145.71s`)
- `node scripts/ci/test-health.mjs --check --ui-v8-dir /tmp/vox-ui-v8-after --min-ui-lines 50` — exit `0` (`uiV8Pct = 89.9%`)
- `cargo nextest run -p vox-arch-check -p vox-eval --profile ci-gate --locked` — exit `0` (`335 passed, 5 skipped` in `46.21s` real / `8.094s` exec)
- `cargo nextest run -p vox-cli -p vox-eval -p vox-corpus -p vox-populi -p vox-arch-check --profile ci-gate --locked` — exit `0` (`2,052 passed, 15 skipped, 0 failed, 0 flaky` in `214.56s` real / `118.141s` exec)
