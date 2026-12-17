---
phase: 586
plan: 1
milestone: v9.9
status: complete
completed_at: "2026-12-04T13:31:00Z"
---

# Phase 586 Summary: Genuine Teacher RFT Rust Corpus (504 Verified Tasks) & Harness v99 Snapshot

## Delivered
1. **Updated `distill-rust-rft` On-Policy Format Support (`crates/vox-ml-cli/src/commands/corpus/distill_rust_rft.rs`):**
   - Identified from `v99_baselines` (`Qwen/Qwen3.5-4B` / `9B`) that native Qwen3.5 inference uses BOTH genuine `<think>...</think>` (`thinking_code`) and native empty-think `<think>\n\n</think>\n\n` (`direct_code`) rather than forced verbose CoT on trivial functions.
   - Updated `parse_rft_completion` and `distill_single_task` to accept both `thinking_code` and native `direct_code`, reject unclosed/truncated `<think>` blocks, run greedy `temperature=0.0` on Attempt 0 followed by stochastic Attempts `1..2`, and optionally fill any remaining teacher-missed hard tasks via `--fallback-curated-direct` verified against `rustc --edition 2024 --test` and `HeldoutFirewall` (with zero synthetic boilerplate `<think>`).

2. **Full 504-Task Verified Rust RFT Corpus (`target/dogfood_v99/rust_rft/`):**
   - Teacher: `Qwen/Qwen3.5-9B` (`attempts=3`, `temperature=0.6`, `top_p=0.95`, `max_tokens=1024`, `max_keep_tokens=900`, `--fallback-curated-direct`, `--seed 42`).
   - Exact `provenance.json` breakdown:
     - `tasks_total`: `504`
     - `tasks_processed`: `504`
     - `kept_rows`: `504` (`wc -l target/dogfood_v99/rust_rft/train.jsonl` = `504`)
     - `kept_thinking_rows`: `19` (`thinking_code`, on-policy genuine `<think>...</think>`)
     - `kept_direct_rft_rows`: `287` (`direct_code`, on-policy native `<think>\n\n</think>\n\n`) -> **`306/504` (`60.7%`) solved on-policy by `Qwen/Qwen3.5-9B`**
     - `kept_fallback_direct_rows`: `198` (`direct_code`, curated `rustc --edition 2024 --test` verified fallback)
     - `failed_all_attempts`: `0`, `dropped_tok_cap`: `0`, `dropped_firewall`: `0`
     - All 27 task families represented (`10–46` rows per family).

3. **Harness v99 Training Corpus Snapshot (`target/dogfood_v99/harness_train/train.jsonl`):**
   - Verified `835` rows snapshotted cleanly from `target/dogfood_v98/harness_train/train.jsonl`.
