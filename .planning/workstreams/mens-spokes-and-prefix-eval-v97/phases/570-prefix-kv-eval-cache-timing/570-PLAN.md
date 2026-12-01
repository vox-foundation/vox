---
phase: 570
name: "Hybrid Prefix-KV + DeltaNet Eval Cache, Wire Timing & Failure Funnel"
milestone: v9.7
workstream: mens-spokes-and-prefix-eval-v97
requirements: [CACHE-01, CACHE-02, CACHE-03, CACHE-04]
waves: 2
---

# Phase 570 Plan: Hybrid Prefix-KV + DeltaNet Eval Cache, Wire Timing & Failure Funnel

## Shared Wire & Kernel Contract
- **`generate_from_json` Response (`ML_BACKEND_REVISION = 4`, additive `#[serde(default)]`):**
  - Existing: `generated_text: String`, `prompt_tokens: usize`
  - Added: `completion_tokens: usize`, `prefill_ms: u64`, `decode_ms: u64`, `total_ms: u64`, `prefill_tok_s: f64`, `decode_tok_s: f64`, `stop_reason: String` (`"eos" | "max_tokens" | "empty_prompt"`), `kv_prefix_cache_hit_tokens: usize`.
- **`HybridPrefixCache` (Non-Invertible DeltaNet State Safe):**
  - Tracks `last_prompt_tokens: Option<Vec<u32>>` + 2-slot `FrozenPrefixSnapshot` (`prefix_tokens: Vec<u32>`, per-layer narrowed contiguous `FullKvCache` `[1, n_kv_heads, snap_len, head_dim]` + detached `LinearStateCache` `conv_state` / `recurrent_state`).
  - On hit (`prompt_ids.len() > snap.len() && prompt_ids.starts_with(&snap.prefix_tokens)`): allocate fresh working `FullKvCache` buffers + `slice_set` `[0..snap_len]` + clone detached `LinearStateCache`; run suffix prefill `forward_cached_last_token(&prompt_ids[snap_len..], snap_len)` using rectangular `causal_mask_with_offset(suffix_len, snap_len + suffix_len)`.
  - On miss: compute `lcp = common_prefix_len(last_prompt_tokens, &prompt_ids)`; snap `snap_len = if uses_linear_attention { (lcp.min(prompt_len - 1) / 64) * 64 } else { lcp.min(prompt_len - 1) }`. If `snap_len > 0` and `VOX_MENS_NO_PREFIX_CACHE != "1"`, prefill `[..snap_len]` at `pos = 0`, snapshot, then prefill `[snap_len..]` at `pos = snap_len`. Always update `last_prompt_tokens = Some(prompt_ids)`.
- **Zero Checkpoint Invalidation:** `item_checkpoint.rs` (`checkpoint_inputs`, `reasoning_inputs`, `ADAPTER_SERVING`) and `mens/config/eval-gates-ladder.yaml` (`policy_blake3`) remain byte-identical.

## Wave 1 (`[PARALLEL-SAFE]`, File-Disjoint)
- **570-01 (`Metal Plugin`):** `crates/vox-plugin-mens-candle-metal/src/{model.rs,inference.rs,batch_decode.rs}` — rectangular `causal_mask_with_offset`, `FrozenPrefixSnapshot` / `HybridPrefixCache`, wire timing fields, and F32/BF16 greedy sameness unit tests (dense `qwen3` + hybrid `qwen3_5_text`).
- **570-02 (`CUDA Plugin`):** `crates/vox-plugin-mens-candle-cuda/src/{model.rs,inference.rs}` — matching rectangular `causal_mask_with_offset`, `HybridPrefixCache`, wire timing fields, and CPU unit tests.
- **570-03 (`vox-ml-cli`):** `crates/vox-ml-cli/src/commands/mens/{eval_local.rs,reasoning_eval.rs,reasoning_compare.rs}` — deserialize additive timing (`#[serde(default)]`), segregate `cached_items` vs `generated_items`, emit 7-stage mutually exclusive failure funnel (`parse`, `typecheck`, `anti_stub`, `signature`, `runtime_panic`, `assertion_failed`, `truncated`), add `eval-reasoning-compare --sequential` `3×32` Look 1..4 screening, and unit tests confirming `item_checkpoint.rs` hash invariance.

## Wave 2 (`[SEQUENTIAL]`, 1-GPU Metal Benchmark)
- **570-04:** Verify all unit tests, build release `vox-ml-cli` + `vox-plugin-mens-candle-metal`, run serial 1-GPU `Qwen3.5-4B` cold (`VOX_MENS_NO_PREFIX_CACHE=1`) vs warm prefix-cached A/B benchmark + `.ckpt.jsonl` resume check, and write `contracts/reports/mens-prefix-kv-benchmark-v97.json`.
