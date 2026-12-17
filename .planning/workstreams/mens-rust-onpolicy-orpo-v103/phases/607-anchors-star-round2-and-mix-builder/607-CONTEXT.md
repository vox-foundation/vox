# Phase 607 Context — Anchors, STaR Round 2 & Mix Builder

**Milestone:** v10.3 (`mens-rust-onpolicy-orpo-v103`)
**Requirements:** `DATA-01`, `DATA-02`, `DATA-03`

## Scope Constraint
Code + unit tests only; no large GPU sampling runs until Phase `608` (`VERIFY-01`) passes.

## Architecture Decisions
1. **`DATA-01` (`--anchors-only` in `distill_rust_rft.rs`):** Forces `attempts = 1`, `temperature = 0.0`, `fallback_curated_direct = false`, tagging every `rustc`-verified greedy solution with `data_slice = "anchor"` and `origin = "rust_base_greedy_anchor_v103"`.
2. **`DATA-02` (`--retry-failed` in `distill_rust_rft.rs`):** Before retaining only `Kept | KeptFallback`, capture `(attempts_tried, rejected_attempts)` for all non-kept tasks. Re-run only non-kept tasks starting at `attempt_offset = prev_attempts_tried` (so Round 2 never repeats Attempt 0 greedy determinism and draws stochastic samples at `args.temperature`), seeding `rejected_attempts` with Round 1's failures so any newly solved Round 2 row immediately carries Round 1's Attempt 0 failure as `"rejected"`.
3. **`DATA-03` (`rust_spoke_mix.rs` / `vox-ml-cli mens corpus build-rust-spoke-mix`):** Single builder reading one or more `--rft-ckpt` files plus optional `--anchor-ckpt`, classifying `data_slice == "anchor"` OR `winning_attempt == Some(0)` as anchors (weighting by `--anchor-weight`, omitting anchors when `anchor_weight <= 0.0` so ablation arm B is exact), checking `HeldoutFirewall::load_all_spoke_suites` AND exact ChatML token count `<= seq_len` (via HF `tokenizer.json` when `--tokenizer-model` is passed, or `estimate_row_tokens` fallback) on BOTH `chosen` and `rejected`, and emitting `train.jsonl` + `provenance.json` (`dropped_firewall == 0`, `dropped_tok_cap == 0`, `truncated_at_seq_len == 0`).
