# Phase 568 Summary & Verification: Adaptive Ladder Execution (`Branch B: CONFIRM_9B_27B_DIRECT`)

**Status:** PASSED (`1/1` requirement verified: `ROUTE-04`)

## Verified Deliverables

1. **Root-Cause Diagnosis & `dogfood_v7` `v2` `<think>` Refresh (`2,070` rows, BLAKE3 `cf9d8df9a45c7470fb24dbd18c6027df`):**
   - Replaced 12 terse 2-bullet math templates in `traces_math.rs` with 18 exact-arithmetic-verified multi-step symbolic/competition domains (`gcd_i64`-reduced fractions + independent mathematical verification checks) and upgraded `generate_verified_vox_traces` to emit concrete per-statement intermediate state tables verified against `vox_compiler::eval::Interpreter` (`44/44` `commands::corpus` tests passing).
2. **`Qwen/Qwen3.5-9B` (`v2`) — Sequential Metal Training, Full Gate Pass & HF Promotion:**
   - Trained sequentially on `target/dogfood_v7` (`--seq-len 2048 --lr 3.0e-5 --sequence-packing --use-rslora --token-normalized-grad-accum --lora-exclude-lm-head --epochs 2`): `294` optimizer steps (`2,350` micro-steps, `0.00%` skips, `45,865` MiB peak, `avg_val_loss = 0.3511`, `final_loss_ema = 0.1352`, `48,311.0s`).
   - Passed all 5 blocking `eval-gates-ladder.yaml` gates (`mens/runs/qwen3.5-9b/gate_receipt.json`): `heldout_bench` `40/52 = 76.9%` (`+59.6 pp` vs base, `anti_stub = 1.000`, `richness_mean = 0.130`), **`heldout_bench_v2` `88/166 = 53.0%`** (`+17` tasks / `+10.2 pp` vs `9B` `v1`'s `71/166`), and `3×128` paired McNemar (`math500_think` `50.8% -> 62.5%` [$p = 0.9992$], `vox_think` `51.6% -> 91.4%` [$p = 1.000$], `gsm8k_think` `82.8%` [$p = 0.4225 \ge 0.05$]).
   - Merged via `merge-qlora --keep-merged` and pushed `v2` (`bbba2d3961eb1960e272fc963e8be21b86c18d40`).
3. **`Qwen/Qwen3.8-27B` (`v1`) — Spill-Safe Sequential Metal Training, Full Gate Pass & HF Promotion:**
   - Trained sequentially on `target/dogfood_v7` (`--seq-len 1024 --lr 2.2e-5 --sequence-packing --use-rslora --token-normalized-grad-accum --lora-exclude-lm-head --epochs 2`): `437` optimizer steps (`3,490` micro-steps, `0.00%` skips, **`28,492` MiB peak** [`-61.2%` below unpacked `73,503` MiB and far below the `115.4 GB` Metal spill cliff], `avg_val_loss = 0.2985`, `final_loss_ema = 0.1827`, `123,685.7s`).
   - Passed all 5 blocking `eval-gates-ladder.yaml` gates (`mens/runs/qwen3.8-27b/gate_receipt.json`): `heldout_bench` `45/52 = 86.5%` (`function 15/15`, `anti_stub = 1.000`, `richness_mean = 0.133`), **`heldout_bench_v2` `136/166 = 81.9%`** (`function 15/15`, `adt_match 19/20`, `endpoint_handler 9/10`, `humaneval-vox 27/31`, `algorithm 17/20`, `data_structures 15/20`, `string_parsing 14/20`, `state_machine 7/10`, `matrix_grid 13/20`), and `3×128` paired McNemar (`vox_think` **`127/128 = 99.2%`** [$p = 0.5000 \ge 0.05$], `gsm8k_think` `84.4% -> 85.2%` [$p = 0.6855$], `math500_think` `59.4% -> 60.9%` [$p = 0.7017$]).
   - Merged across 18 base shards into 11 output shards + `peft/` and pushed `v1` (`332d02fd933906b934ee83f5914f14569a97faf4`) with all `5/5` ladder rungs reporting `in_sync` and `passed`.
