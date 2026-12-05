---
phase: 595-retries-0-and-dead-proxy-egress-lock
verified_at: 2026-12-05
status: passed
score: "Determinism 15.0/15 (up from 0.0/15)"
requirements_verified: [TOP-03, TOP-04]
---

# Phase 595 Verification Evidence

## 1. Zero-Retry Runs (`retries = 0`)
- `cargo nextest run -p vox-cli -p vox-eval -p vox-corpus -p vox-populi -p vox-arch-check --profile ci-gate --locked` with `retries = 0`: **exit 0** (`2,052 passed, 15 skipped, 0 failed, 0 flaky` in `214.56s`).
- `NODE_V8_COVERAGE=/tmp/vox-ui-v8-after pnpm -C crates/vox-gui/ui exec vitest run --reporter=json --outputFile=/tmp/vox-ui-after.json` with `retry: 0`: **exit 0** (`951/951` suites, `2,483/2,483` passed).

## 2. Dead-Proxy Egress Lock & Determinism Score
- `node scripts/ci/test-health.mjs --check --ui-v8-dir /tmp/vox-ui-v8-after --min-ui-lines 50` verified Determinism **`15.0 / 15`** (`retries = 0`, `0` quarantined tests, `0` PR-gate E2E sleeps, dead-proxy lock configured across `.config/nextest.toml`, `.github/workflows/ci.yml`, and `crates/vox-gui/ui/vitest.config.ts`, and active `test-health.mjs --check` gate).
