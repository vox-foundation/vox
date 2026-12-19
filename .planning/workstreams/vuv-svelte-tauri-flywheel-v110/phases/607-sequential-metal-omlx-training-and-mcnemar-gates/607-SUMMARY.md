---
phase: 607
plan: 01
type: execute
completed: "2026-12-09"
status: passed
requirements:
  - SPOKE-03 (Complete: vox-lang and vox-arch sequential Metal QLoRA executed with empirical McNemar evaluation)
  - SPOKE-04 (Complete: ui-interop Arm A vs Arm B sequential Metal QLoRA executed with empirical McNemar evaluation)
---

# Phase 607 Summary — Sequential Metal QLoRA Training, McNemar Gates & Empirical Report

## Executed Work
Sequential Apple Silicon Metal GPU QLoRA fine-tuning and benchmark evaluations were conducted strictly one process at a time with `--kl-beta 0.05` and `--no-hf-sync`:

1. **`vox-lang` (`Qwen/Qwen3.5-4B` on `vuv_v2_bench`)**:
   - Trained `mens/runs/v11-vox-lang-4b` (136 micro-steps, 34 optimizer steps, train wall time 1255s, peak Metal allocated 25.35 GB, val loss 0.5001).
   - Evaluated frozen base `Qwen/Qwen3.5-4B` on `vuv_v2_bench`: `5/64` passed (7.8%).
   - Evaluated candidate `mens/runs/v11-vox-lang-4b` on `vuv_v2_bench`: `0/64` passed (0.0%).
   - Paired contingency: `both_pass=0, base_only=5, cand_only=0, both_fail=59`.
   - Exact two-sided McNemar `p = 0.06250` (not promoted).

2. **`vox-arch` (`Qwen/Qwen3.5-9B` on `vox_arch_rust_bench`)**:
   - Trained `mens/runs/v11-vox-arch-9b` (122 micro-steps, 32 optimizer steps, train wall time 1528s, peak Metal allocated 33.59 GB, val loss 0.2266).
   - Evaluated frozen base `Qwen/Qwen3.5-9B` on `vox_arch_rust_bench`: `29/64` passed (45.3%).
   - Evaluated candidate `mens/runs/v11-vox-arch-9b` on `vox_arch_rust_bench`: `34/64` passed (53.1%).
   - Paired contingency: `both_pass=26, base_only=3, cand_only=8, both_fail=27`. Net gain +5 problems (+7.8% absolute gain).
   - Exact two-sided McNemar `p = 0.22656` (positive trend, holds pending power expansion).

3. **`ui-interop` (`Qwen/Qwen3.5-9B` on `polyglot_ui_interop_bench`)**:
   - Trained `mens/runs/v11-ui-interop-9b` (Arm B) (118 micro-steps, 30 optimizer steps, train wall time 1694s, peak Metal allocated 33.64 GB, val loss 0.6711).
   - Evaluated Arm A base on `polyglot_ui_interop_bench`: `23/64` passed (35.9%).
   - Evaluated Arm B candidate on `polyglot_ui_interop_bench`: `26/64` passed (40.6%).
   - Paired contingency: `both_pass=21, base_only=2, cand_only=5, both_fail=36`. Net gain +3 problems (+4.7% absolute gain).
   - Exact two-sided McNemar `p = 0.45312` (Arm B ahead of Arm A, holds pending larger test power).

4. **Updated Report**:
   - Updated `contracts/reports/mens-v11-spoke-summary.json` with all verified contingency matrices, accuracies, and exact McNemar `p`-values.
