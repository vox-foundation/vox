# Phase 567 Plan: `4B` (`v6`) Completion Gate, Full-`166` `dogfood_v7` Pilot & Adaptive Routing Decision

**Milestone:** `v9.6` (`mens-corpus-intelligence-balance-v96`)
**Requirements:** `ROUTE-01`, `ROUTE-02`, `ROUTE-03`

## Tasks

1. **[DONE]** `ROUTE-01`: Complete `4B` (`dogfood_v6`), rebuild release `vox-ml-cli` + `mens-candle-metal` (`W-BFD` + 6-suite containment), evaluate `4B` (`42/52 = 80.8%` `heldout_bench`, `89/166 = 53.6%` `heldout_bench_v2`, +6.3..+18.8 pp `<think>` McNemar pass), merge QLoRA, and push `4B` `v2` (`660733982495a45cd597590c7b46adaaaaae6c1d`). Capture `166`-task `heldout_bench_v2` baselines for `0.8B` (`29/166`), `2B` (`40/166`), and `9B` (`71/166`).
2. **[IN PROGRESS]** `ROUTE-02`: Train `0.8B` on `target/dogfood_v7` (`2,183` rows, `seq_len = 2048`, `W-BFD`) in `mens/runs/qwen3.5-0.8b-v7-pilot` and evaluate paired item-by-item on `heldout_bench_v2` (`166`), `heldout_bench` (`52`), and `3×128` `<think>` McNemar slices (running `2B` tiebreaker if `0.8B` is borderline).
3. **[PENDING]** `ROUTE-03`: Emit `contracts/reports/mens-v96-routing-decision.json` locking Branch A (`Intelligence Gain` → promote `0.8B`, retrain `2B`/`4B` on `v7`, then confirm `9B`/`27B`) vs. Branch B (`Efficiency/Speed Gain` → keep `0.8B`/`2B`/`4B` and fast-confirm `9B` & `27B` on `v7`).
