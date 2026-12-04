---
phase: 585
status: passed
verified_at: "2026-12-04T09:23:00Z"
---

# Phase 585 Verification

## Checks Run & Observed Results
1. All 35 baseline JSON reports verified in `mens/runs/v99_baselines/{qwen35_0_8b,qwen35_2b,qwen35_4b,qwen35_9b,qwen38_27b}/`:
   - Verified `n` counts match suite specs on all 35 files: `rust_bench=80`, `condense=20`, `patch_edit=24`, `injection_resist=24`, `skill_dispatch=24`, `agent_episodes=72`, `harness_combined=164`.
2. `target/release/vox-ml-cli mens eval-spoke --spoke harness_combined`:
   - Exited `0` across all 5 sizes: `0.8B` (`17/164`), `2B` (`76/164`), `4B` (`102/164`), `9B` (`112/164`), `27B` (`131/164`).
3. `target/release/vox-ml-cli mens eval-gate --no-hf-sync --policy <yaml> --run-dir mens/runs/v99_baselines/<dir>` across all 9 new `eval-gates-*-v99-*.yaml` files:
   - All 9 policies parsed cleanly with zero YAML schema/unknown-field errors under `#[serde(deny_unknown_fields)]`, ran held-out leakage check (`✓ leakage: no bench-answer / corpus-completion n-gram overlap detected (8 suite(s), 20 file(s))`), and correctly rejected unadapted baselines on missing telemetry / improvement floors.
