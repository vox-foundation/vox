# Phase 607 Summary — Anchors, STaR Round 2 & Mix Builder

**Status:** Complete (`DATA-01`, `DATA-02`, `DATA-03`)

## What Was Built
- **`DATA-01` (`--anchors-only` in [distill_rust_rft.rs](crates/vox-ml-cli/src/commands/corpus/distill_rust_rft.rs)):** Forces `attempts = 1`, `temperature = 0.0`, disables curated fallback, and stamps `data_slice = "anchor"` + `origin = "rust_base_greedy_anchor_v103"` on every `rustc`-verified greedy completion.
- **`DATA-02` (`--retry-failed` STaR Round 2 in [distill_rust_rft.rs](crates/vox-ml-cli/src/commands/corpus/distill_rust_rft.rs)):** Added `prepare_ckpt_for_run` + `distill_single_task_core(..., attempt_offset, seed_rejected)` so Round 2 skips already-kept tasks, advances `attempt_idx` past `prev_attempts_tried` (drawing stochastic samples rather than repeating Attempt 0 greedy determinism), and preserves Round 1 greedy failures as `"rejected"` when Round 2 solves a task.
- **`DATA-03` ([rust_spoke_mix.rs](crates/vox-ml-cli/src/commands/corpus/rust_spoke_mix.rs), [corpus/mod.rs](crates/vox-ml-cli/src/commands/corpus/mod.rs), [training_text.rs](crates/vox-populi/src/mens/tensor/training_text.rs)):** Implemented `vox-ml-cli mens corpus build-rust-spoke-mix` combining RFT SFT rows, base-greedy anchors (`data_slice="anchor"` or `winning_attempt == Some(0)`), and ORPO `"rejected"` triples with `HeldoutFirewall::load_all_spoke_suites` enforcement, exact HF BPE token-length gating via `HfTokenCounter` (`truncated_at_seq_len == 0`), and `anchor_weight <= 0.0` anchor ablation support.
