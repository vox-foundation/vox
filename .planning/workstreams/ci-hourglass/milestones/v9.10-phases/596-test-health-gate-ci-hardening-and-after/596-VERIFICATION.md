---
phase: 596-test-health-gate-ci-hardening-and-after
verified_at: 2026-12-05
status: passed
score: "61.3/100 AFTER Composite (+37.9 vs 23.4 BEFORE)"
requirements_verified: [GATE-01, GATE-04]
---

# Phase 596 Verification Evidence

## 1. Enforced Gates & Full Verification Suite (Post-Final-Edit)
- `./target/debug/vox ci pre-push --ci` — **exit 0** (`118.5s`, `9539` internal doc links OK, all `36` `ssot-drift` + `workflow_policy_guard` + `check-links` gates green).
- `cargo test -p vox-cli --locked` — **exit 0** (including `ci_workflow_contract`, `workflow_policy_guard`, and `nested_cargo_tests_are_grouped_and_excluded_from_the_gate`).
- `pnpm -C crates/vox-gui/ui typecheck` — **exit 0**.
- `NODE_V8_COVERAGE=/tmp/vox-ui-v8-after pnpm -C crates/vox-gui/ui exec vitest run --reporter=json --outputFile=/tmp/vox-ui-after.json` — **exit 0** (`951/951` suites, `2,483/2,483` tests passed in `145.71s`).
- `node scripts/ci/test-health.mjs --check --ui-v8-dir /tmp/vox-ui-v8-after --min-ui-lines 50` — **exit 0** (`uiV8Pct = 89.9%`, Composite Score **`61.3 / 100`**).
- `cargo nextest run -p vox-arch-check -p vox-eval --profile ci-gate --locked` — **exit 0** (`335 passed, 5 skipped` in `46.21s` real / `8.094s` exec; `21.36s` warm).
- `cargo nextest run -p vox-cli -p vox-eval -p vox-corpus -p vox-populi -p vox-arch-check --profile ci-gate --locked` — **exit 0** (`2,052 passed, 15 skipped, 0 failed, 0 flaky` in `214.56s` real / `118.141s` exec).
