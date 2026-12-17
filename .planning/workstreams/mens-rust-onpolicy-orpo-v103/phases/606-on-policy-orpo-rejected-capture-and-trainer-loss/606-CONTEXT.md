# Phase 606 Context — On-Policy ORPO: Rejected Capture + Trainer Loss

**Milestone:** v10.3 (`mens-rust-onpolicy-orpo-v103`)
**Requirements:** `ORPO-01`, `ORPO-02`, `ORPO-03`

## Technical Design
1. **`ORPO-01` (`distill-rust-rft`):** Extend `DistillCkptRecord` to capture `rejected_attempts: Vec<RejectedCandidate>` (`attempt_index`, `failure_class`, `error_summary`, `response_mode`, `normalized_response`, `approx_tokens`) for every well-formed attempt within `max_keep_tokens` and clean of `HeldoutFirewall` that fails `verify_standalone_rust_2024`. When a task succeeds, attach the best rejected completion (preferring Attempt 0 greedy failure, else `compile_fail` / `test_fail`) as `"rejected"`, `"rejected_failure_class"`, `"rejected_attempt_index"`. Add `--backfill-rejected-greedy` to capture Attempt 0 failures for previously won stochastic rows.
2. **`ORPO-02` (`vox-tensor` + `candle_qlora_train`):** Implement monolithic reference-free ORPO:
   $$L = \text{NLL}(y_w) + \lambda \cdot \bigl(-\ln \sigma(\log\text{odds}(y_w) - \log\text{odds}(y_l))\bigr)$$
   using assistant-only length-normalized sequence log-probs ($\bar{\ell} = -\text{NLL}$). With gradient checkpointing enabled, two sequential detached-head checkpointed passes (`chosen` then `rejected`, weighted by exact scalar chain-rule weights $g_w, g_l$ and accumulated into one `GradStore` before `optimizer_step_with_grads`) require **zero extra peak VRAM** over plain SFT and preserve `λ == 0.0` bit-for-bit parity with the existing SFT path.
3. **`ORPO-03` (Tests):** Verify ORPO math vs hand `f64` formula & eager Candle autograd, bit-for-bit `λ=0` SFT equality, 1-step log-prob direction (`chosen` up, `rejected` down) & Checkpointed vs Eager parity, and prompt-mask / packer isolation.
