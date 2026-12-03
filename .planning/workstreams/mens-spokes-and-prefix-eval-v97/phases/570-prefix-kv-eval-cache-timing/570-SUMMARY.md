---
phase: 570
name: "Hybrid Prefix-KV + DeltaNet Eval Cache, Wire Timing & Failure Funnel"
milestone: v9.7
workstream: mens-spokes-and-prefix-eval-v97
requirements_completed: [CACHE-01, CACHE-02, CACHE-03, CACHE-04]
status: completed
completed_at: "2026-12-01"
---

# Phase 570 Summary: Hybrid Prefix-KV + DeltaNet Eval Cache, Wire Timing & Failure Funnel

## Verification Evidence
- **Metal Plugin Unit & Sameness Tests:** `cargo test -p vox-plugin-mens-candle-metal --lib` → **`95 passed; 0 failed`** (including `causal_mask_with_offset_exact_entries`, `multi_token_forward_over_a_populated_cache_matches_uncached`, `prefix_snapshot_restore_matches_cold_dense_qwen3`, `prefix_snapshot_restore_matches_cold_hybrid_qwen3_5_text`, and `generate_from_json_emits_wire_timing_and_reuses_prefix_cache`).
- **CUDA Plugin Parity Check:** `cargo check -p vox-plugin-mens-candle-cuda --tests` → **exit `0`** (matching `causal_mask_with_offset`, `FrozenPrefixSnapshot`, `HybridPrefixCache`, and wire timing fields).
- **`vox-ml-cli` Unit & Key-Invariance Tests:** `cargo test -p vox-ml-cli --lib commands::mens::` → **`162 passed; 0 failed`** (including `eval_failure_funnel_v1_mutually_exclusive_sum_to_n_all_stages`, `sequential_mcnemar_v1_classifies_look_1_through_4`, `checkpoint_inputs_hash_is_unchanged_after_timing_and_funnel_additions`, and `item_checkpoint_reasoning_inputs_hash_is_unchanged`).
- **Live Metal `Qwen3.5-4B` Cold vs. Warm A/B Benchmark (`contracts/reports/mens-prefix-kv-benchmark-v97.json`):**
  - **Bit-Exact Greedy Parity:** `12/12` (`100.0%`) exact completion text matches (`pass@1 = 7.0/12` cold & warm).
  - **Prefix Tokens Reused:** `7,680` tokens (`10` warm items × `768` tokens = `12 × 64` exact DeltaNet chunk boundary).
  - **Latency:** `p50_total_ms` dropped `1,822 ms -> 1,168 ms` (**`-35.9%`**, **`1.56×` speedup**); wall time dropped `50,566 ms -> 40,992 ms` (`-18.9%`).
  - **`.ckpt.jsonl` Resume Segregation:** `cached_items: 12`, `generated_items: 0`, `mean_decode_tok_s: null`, `p50_total_ms: null`.
  - **7-Stage Funnel:** `total_items: 12`, `passed: 7`, `parse: 3`, `typecheck: 2` (`7 + 3 + 2 = 12`).
