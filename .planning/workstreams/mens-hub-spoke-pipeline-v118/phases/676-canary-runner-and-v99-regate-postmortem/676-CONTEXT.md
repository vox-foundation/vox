# Phase 676 Context: `.vox` Canary Runner, `v9.9` Re-Gate Postmortem & `0.8B` `G4`/`G5` Canary Gate

**Date:** 2026-12-17
**Milestone:** `v11.8` (`mens-hub-spoke-pipeline-v118`)
**Requirements:** `CANARY-01`, `CANARY-02`, `CANARY-03`, `CANARY-04`

## Decisions & Constraints
1. **VoxLang-First Runner (`CANARY-01`):** `scripts/mens-canary-pipeline.vox` orchestrates `G1 -> G2 -> G4 -> G5` (`VOX_SECRETS_BACKEND=env_only`, `--no-hf-sync`) and passes `vox check`.
2. **Honest `v9.9` / `v10.3` / `v11` Postmortem (`CANARY-02`):** Evaluate recorded receipts strictly from on-disk files under `mens/runs/` (`AttemptStatus::ReGateOnly`, 0 attempts burned per `D-1`). Never fabricate GPU metrics.
3. **`G4`/`G5` Canary & `4B` Floor Recipes (`CANARY-03`, `CANARY-04`):** Encode deterministic 3-seed variance calibration, `skipped_syntax_spans == 0` enforcement, and `4B` floor SFT+KL parameters (`kl_beta >= 0.05`, `diff_focus_weight >= 2.0`, `max_anchor_ratio <= 0.35`, `alpha/r = 2.0`) in `crates/vox-eval/src/canary_ladder.rs`.
