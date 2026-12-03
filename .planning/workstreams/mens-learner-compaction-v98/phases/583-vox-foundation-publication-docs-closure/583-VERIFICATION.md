---
phase: 583-vox-foundation-publication-docs-closure
verified_at: 2026-12-03
status: passed
requirements_verified: [HUB-02]
---

# Phase 583 Verification Evidence

## 1. Non-Root Spoke Gate & Auto-Publish Wiring
- `rustfmt --edition 2024 crates/vox-ml-cli/src/commands/mens/eval_gate/run_gate.rs` -> **exit 0**.
- `rustfmt --edition 2024 crates/vox-populi/src/mens/hub_sync.rs` -> **exit 0**.
- `cargo test -p vox-ml-cli --lib eval_gate` -> **PASS** (`82 passed; 0 failed` in `6.19s`).
- `cargo test -p vox-populi --features mens-hf-hub --lib hub_sync` -> **PASS** (`30 passed; 0 failed; 1 ignored` live-network test in `0.11s`).
- `cargo clippy -p vox-populi --features mens-hf-hub --tests -- -D warnings` -> **exit 0** (`0` warnings in `18.22s`).

## 2. Hugging Face Hub Auto-Publish & `100% in_sync` (`vox-foundation/*`)
- Auto-publish run:
  `VOX_MENS_HF_NAMESPACE=vox-foundation target/debug/vox-ml-cli mens eval-gate --run-dir mens/runs/v98-harness-4b --policy mens/config/eval-gates-harness-v98.yaml` -> **exit 0**
  - `Auto-published adapter to Hugging Face Hub vox-foundation/vox-mens-qwen3.5-4b as spoke-harness-v1 (0335655c12591ec8de9fadb125674040ad43363f)` (`23` files under `spokes/harness/`).
  - Updated `vox-foundation/vox-mens-index` and `vox-foundation/vox-mens-playground`.
- `mens hub sync --namespace vox-foundation --pull` + card refresh `--push` -> **exit 0**.
- Read-only verification (`VOX_MENS_HF_NAMESPACE=vox-foundation target/debug/vox-ml-cli mens hub sync --namespace vox-foundation`) -> **exit 0**:

| Size | Status | Version | Repo | Gate |
|---|---|---|---|---|
| `0.8B` | `in_sync` | `v4` | `vox-foundation/vox-mens-qwen3.5-0.8b` | `passed` |
| `2B` | `in_sync` | `v3` | `vox-foundation/vox-mens-qwen3.5-2b` | `passed` |
| `4B` | `in_sync` | `v2` | `vox-foundation/vox-mens-qwen3.5-4b` | `passed` |
| `9B` | `in_sync` | `v2` | `vox-foundation/vox-mens-qwen3.5-9b` | `passed` |
| `27B` | `in_sync` | `v2` | `vox-foundation/vox-mens-qwen3.8-27b` | `passed` |

## 3. Documentation & Repository Hygiene Gates
- `cargo run -p vox-doc-pipeline -- --lint-only --paths architecture/mens-v98-learner-compaction-and-spokes-research-2026.md` -> **exit 0** (`vox-doc-pipeline lint complete — no hard errors.`).
- `cargo run -p vox-arch-check` -> **exit 0**.
- `git diff --stat Cargo.lock` -> **empty**.
