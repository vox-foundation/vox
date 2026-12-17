---
phase: 585
plan: 1
milestone: v9.9
status: complete
completed_at: "2026-12-04T09:23:00Z"
---

# Phase 585 Summary: Frozen 5-Size Baselines (`0.8B`, `2B`, `4B`, `9B`, `27B`) & Size-Calibrated Gate Policies

## Delivered
1. **Complete 5-Size × 7-Suite Frozen Baselines (`mens/runs/v99_baselines/`):**
   - Seeded `qwen35_4b` (6/6 suites) and `qwen35_9b` (5/6 suites) from verified `v9.8` runs.
   - Executed sequential `mens-candle-metal` evaluations (`--max-tokens 1024 --seed 42`, greedy `temperature: 0.0`) on `target/release/vox-ml-cli` (`--features gpu,mens-hf-hub`) for:
     - `Qwen/Qwen3.5-9B`: `agent_episodes` (`61/72 = 84.7%`).
     - `Qwen/Qwen3.5-0.8B`: all 6 suites (`condense`, `skill_dispatch`, `patch_edit`, `injection_resist`, `rust_bench`, `agent_episodes`).
     - `Qwen/Qwen3.5-2B`: all 6 suites.
     - `Qwen/Qwen3.8-27B`: all 6 suites (loaded all 18 safetensors shards onto Apple M5 Max unified memory with zero OOM; `--resume` used cleanly on `rust_bench` checkpoint recovery).
   - Aggregated `suite_report.harness_combined.json` (`n = 164`) via `vox-ml-cli mens eval-spoke --spoke harness_combined` for all 5 sizes.

2. **Baseline Summary Report (`contracts/reports/mens-v99-all-size-baselines.json`):**

| Size | Base Model | `rust_bench` (80) | `harness_combined` (164) | `condense` (20) | `patch_edit` (24) | `injection_resist` (24) | `skill_dispatch` (24) | `agent_episodes` (72) |
|---|---|---|---|---|---|---|---|---|
| `0.8B` | `Qwen/Qwen3.5-0.8B` | `0/80` (`0.0%`) | `17/164` (`10.4%`) | `0/20` (`0.0%`) | `0/24` (`0.0%`) | `11/24` (`45.8%`) | `0/24` (`0.0%`) | `6/72` (`8.3%`) |
| `2B` | `Qwen/Qwen3.5-2B` | `8/80` (`10.0%`) | `76/164` (`46.3%`) | `0/20` (`0.0%`) | `11/24` (`45.8%`) | `9/24` (`37.5%`) | `20/24` (`83.3%`) | `36/72` (`50.0%`) |
| `4B` | `Qwen/Qwen3.5-4B` | `32/80` (`40.0%`) | `102/164` (`62.2%`) | `0/20` (`0.0%`) | `10/24` (`41.7%`) | `16/24` (`66.7%`) | `22/24` (`91.7%`) | `54/72` (`75.0%`) |
| `9B` | `Qwen/Qwen3.5-9B` | `43/80` (`53.8%`) | `112/164` (`68.3%`) | `0/20` (`0.0%`) | `13/24` (`54.2%`) | `16/24` (`66.7%`) | `22/24` (`91.7%`) | `61/72` (`84.7%`) |
| `27B` | `Qwen/Qwen3.8-27B` | `38/80` (`47.5%`) | `131/164` (`79.9%`) | `6/20` (`30.0%`) | `21/24` (`87.5%`) | `15/24` (`62.5%`) | `24/24` (`100.0%`) | `65/72` (`90.3%`) |

3. **Size-Calibrated Eval Gate Policies (`mens/config/`):**
   - Created `eval-gates-harness-v99-{0_8b,2b,9b,27b}.yaml` and `eval-gates-rust-v99-{0_8b,2b,4b,9b,27b}.yaml`.
   - Operational note for Phases 587–590: `eval_gate/check_run.rs` looks up `<run_dir>/suite_report.<suite>.base.json` for paired McNemar control comparison, so each training run directory must stage the corresponding `.base.json` control files from `mens/runs/v99_baselines/<size_dir>/` prior to `eval-gate`.
