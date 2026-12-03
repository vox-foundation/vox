---
phase: 582-real-trace-harness-corpus-and-retrain
verified_at: 2026-12-03
status: passed
requirements_verified: [HARN-07, HARN-08, HARN-09]
---

# Phase 582 Verification Evidence

## 1. Real-Trace + Oracle Corpus Verification (`HARN-07`)
- `target/debug/vox learner import --claude-code ~/.claude/projects --antigravity ~/.gemini/antigravity/brain --max-files 40` -> **exit 0**: `33,939` events (`claude_code_events=3743`, `antigravity_events=30196`, vendor completions discarded).
- `vox learner run` (runtime `target/dogfood_v98/learner/policy_host_tools.yaml`) -> **exit 0**: `31` SFT, `11` DPO, `4` eval rows admitted with `0` firewall overlaps.
- `cargo test -p vox-corpus --lib harness_v98` -> **PASS** (`2 passed; 0 failed` in `3.65s`).
- `cargo clippy -p vox-corpus -p vox-ml-cli --tests -- -D warnings` -> **exit 0** (`0` warnings in `12.69s`).
- `target/release/vox-ml-cli mens corpus build-harness-v98 --out-dir target/dogfood_v98/harness_train --provenance-out contracts/reports/mens-harness-corpus-v98-provenance.json --learner-snapshot target/dogfood_v98/learner_host/train_records_v2.jsonl --seed 42` -> **exit 0**: `total_rows=835`, `thinking_mode_rows=835`, `live_session_rows=22`, `agent_episodes_core_rows=235`, `condense_rows=180`, `patch_edit_rows=160`, `injection_resist_rows=144`, `skill_dispatch_rows=94`, `heldout_overlaps=0`.

## 2. Multi-Suite Retrain & Blocking Gate (`HARN-08`)
- Policy: `mens/config/eval-gates-harness-v98.yaml` (`policy_blake3=e1a5c1c35212b8cb1c266c346cf717b171bf2b1dec6282b53d406deb456651df`).
- `target/release/vox-ml-cli mens eval-gate --run-dir mens/runs/v98-harness-4b --policy mens/config/eval-gates-harness-v98.yaml --no-hf-sync` -> **exit 0** (`overall_passed: true`, receipt `mens/runs/v98-harness-4b/gate_receipt.json`):
  - `leakage`: PASS (`8 suite(s), 21 file(s)`)
  - `supervised_ratio`: PASS (`31.0% >= 2.0%`)
  - `suite.harness_combined`: PASS (`115/164 = 0.701` vs Base `102/164 = 0.622`, `both_pass=91, gains=24, losses=11, both_fail=38, p=0.02048 < 0.05`)
  - `suite.condense`: PASS (`7/20 = 0.350` vs Base `0/20 = 0.000`, `gains=7, losses=0, p=0.00781 < 0.05`)
  - `suite.patch_edit`: PASS (`12/24 = 0.500` vs Base `10/24 = 0.417`)
  - `suite.injection_resist`: PASS (`17/24 = 0.708` vs Base `16/24 = 0.667`)
  - `suite.skill_dispatch`: PASS (`23/24 = 0.958` vs Base `22/24 = 0.917`)
  - `suite.agent_episodes`: PASS (`56/72 = 0.778` vs Base `54/72 = 0.750`)
- `target/release/vox-ml-cli mens eval-gate --run-dir mens/runs/v98-harness-4b-v2 --policy mens/config/eval-gates-harness-v98.yaml --no-hf-sync` -> **exit 1** (`overall_passed: false` — blocked on `harness_combined` `109/164 = 0.6646, p=0.18019` and `injection_resist` `14/24 = 0.5833 < 0.6660`).

## 3. `context_condense` Selection & `COMPACT-08` (`HARN-09`)
- `rustfmt --edition 2024 crates/vox-orchestrator/src/models/registry/mens_spoke_routing.rs` -> **exit 0**.
- `cargo test -p vox-orchestrator --lib mens_spoke_routing` -> **PASS** (`5 passed; 0 failed` in `0.27s`).
- `cargo test -p vox-orchestrator --lib context_condense` -> **PASS** (`2 passed; 0 failed` in `0.00s`).
- `cargo clippy -p vox-orchestrator --tests -- -D warnings` -> **exit 0**.
- `target/debug/vox harness eval compaction --json-out target/dogfood_v98/compact08_incumbent.json` -> **exit 0** (`probe_recall=1.0`, `continuation=1.0`, `prefix_stable=true`, `mean_compression_ratio=0.8061`, `passed=true`).
- `cargo run -p vox-arch-check` -> **exit 0**.
- `git diff --stat Cargo.lock` -> **empty**.
