---
phase: 593-integration-binary-merge-and-un-quarantine
verified_at: 2026-12-05
status: passed
score: "746 -> 247 standalone test binaries (-66.9%); core slice -67.1% wall time"
requirements_verified: [HARNESS-04]
---

# Phase 593 Verification Evidence

## 1. Link-Tax Reduction & Core Slice Speedup
- Standalone `crates/*/tests/*.rs` binaries reduced from `746` to `247` (`466` tests merged into `tests/it/main.rs` across `16` crates; consolidated binaries `4 -> 25`).
- `cargo nextest run -p vox-cli -p vox-eval -p vox-corpus -p vox-populi -p vox-arch-check --profile ci-gate --locked` improved from `652.38s` (`552.11s` compile/link tax; `1` flaky, `1` failed) to **`214.56s`** (`96.42s` compile/link tax + `118.141s` exec; `2,052 passed, 15 skipped, 0 failed, 0 flaky`) — **`-67.1%` total wall time**.

## 2. Un-Quarantine & Shared Artifact Contract
- `golden_behavioral_gate` un-quarantined from `.config/nextest.toml` `[profile.ci-gate]` and passed in the core `nextest` run with `retries = 0`.
- `cargo test -p vox-cli --locked` passed all `ci_workflow_contract`, `workflow_policy_guard`, and `nested_cargo_tests_are_grouped_and_excluded_from_the_gate` checks after `.github/workflows/ci.yml` shared `vox-cli-bin` wiring.
