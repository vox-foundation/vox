# Phase 606 Summary — On-Policy ORPO: Rejected Capture + Trainer Loss

**Status:** Complete (`ORPO-01`, `ORPO-02`, `ORPO-03`)

## What Was Built
- **`ORPO-01` ([distill_rust_rft.rs](file:///Users/brbrainerd/dev/vox/crates/vox-ml-cli/src/commands/corpus/distill_rust_rft.rs)):** Added `RejectedCandidate`, `rejected_attempts` in `DistillCkptRecord`, `orpo_paired_rows` in `DistillRustRftProvenance`, `classify_exec_failure`, `select_best_rejected`, `--backfill-rejected-greedy`, and automatic `"rejected"` / `"rejected_failure_class"` / `"rejected_attempt_index"` emission when mixed passing/failing `rustc` outcomes occur.
- **`ORPO-02` (Schema + Config + Trainer):**
  - Added `TrainingPair::rejected` + `effective_rejected()` in [crates/vox-tensor/src/data.rs](file:///Users/brbrainerd/dev/vox/crates/vox-tensor/src/data.rs).
  - Added `LoraTrainingConfig::orpo_lambda` in [vox-plugin-mens-candle-core/src/config.rs](file:///Users/brbrainerd/dev/vox/crates/vox-plugin-mens-candle-core/src/config.rs) and [vox-populi/src/mens/tensor/training_config.rs](file:///Users/brbrainerd/dev/vox/crates/vox-populi/src/mens/tensor/training_config.rs), plus `--orpo-lambda` CLI wiring through `action_populi_enum.rs`, `dispatch.rs`, `schola/train/mod.rs`, and `schola/train/gpu.rs`.
  - Implemented numerically stable monolithic ORPO in [orpo.rs](file:///Users/brbrainerd/dev/vox/crates/vox-plugin-mens-candle-core/src/candle_qlora_train/training_loop/orpo.rs) supporting both `EagerTape` and `Checkpointed` 256-row chunked `lm_head` backward via extracted helpers in [forward.rs](file:///Users/brbrainerd/dev/vox/crates/vox-plugin-mens-candle-core/src/candle_qlora_train/training_loop/forward.rs).
  - Added `checkpointed_orpo_backward_step` and unpacked pair isolation + telemetry (`orpo_sft_loss`, `orpo_or_loss`, `orpo_log_odds_margin`, `orpo_steps`) in both Metal and CUDA `training_loop/{logic,mod}.rs`. When `orpo_lambda == 0.0`, encoding skips rejected completions and execution stays on the exact unmodified SFT path.
- **`ORPO-03` (Tests):** Verified exact scalar chain-rule vs Candle autograd tape, prompt-mask zeroing, bit-for-bit SFT parity at `λ=0.0`, and Checkpointed vs Eager weight parity (`< 1e-5`) with chosen log-prob increasing and rejected log-prob decreasing.
