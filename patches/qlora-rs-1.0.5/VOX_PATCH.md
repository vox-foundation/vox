# Vox fork notes (qlora-rs 1.0.5)

Upstream: `crates.io` qlora-rs 1.0.5.

Changes in `src/training.rs`:

1. **`training_step_lm` — middle layers (pre-norm residual)**: For every `QuantizedLinear` except the last (LM head), compute `h <- h + (1/√n_mid) * F(RMSNorm(h))` with `rms_norm_slow` (γ = 1). The per-block `1/√n_mid` factor dampens deep stacks; this approximates a residual path so proxy stacks do not behave like a pure product of linear maps.
2. **`training_step_lm` — depth scale before LM head**: When `n_mid = layers.len() - 1 > 0`, multiply activations by `1/sqrt(n_mid)` again immediately before the final LM-head forward (combined with (1) for stronger magnitude control).
3. **`training_step_lm` — gradient accumulation**: Match `training_step` — scale loss by `1 / gradient_accumulation_steps` and only `backward_step` every N micro-batches.
4. **Gradient accumulation actually accumulates**: candle returns a fresh `GradStore` from every `backward()` and never sums into `Var`s, so upstream's `let _ = loss.backward()` on non-step micro-steps discarded those gradients (with `grad_accum = 8`, 7/8 of rows never trained). All step entry points (`backward_step`, `optimizer_step_with_grads`, `training_step`, `training_step_lm`) now route through `accumulate_and_maybe_step`, which sums per-`Var` grads across the window and clips + steps once. The paged-AdamW path also writes the updated param back (`training_step` previously lost it). Tests: `grad_accumulation_keeps_earlier_micro_step_grads`, `optimizer_step_with_grads_accumulates_across_micro_steps`. Run them from a copy with an empty `[workspace]` table — this crate is not a workspace member.
5. **Debug**: Set `VOX_QLORA_DEBUG_NORMS=1` to `eprintln!` mean absolute activation after each middle block (stderr; for local CUDA ablations only).

Reconcile with upstream when bumping qlora-rs.
6. **`src/qlora.rs` — DoRA + LoRA-branch dropout on training layers**: `QLoraConfig` gains `use_dora` and `train_dropout` (both `serde(default)`, off). `from_weight_with_varbuilder` with `use_dora` registers a zero-initialised `<layer>.dora_magnitude_delta.weight` var (so the trainer's VarMap optimizes, saves and reloads it) next to a detached `m0 = ||W||_row`; `forward` rescales `base + lora` by `(m0 + delta) / ||W + s*B*A||_row` (norm detached, bias added after, skipped under `with_lora_disabled`). `train_dropout > 0` drops the LoRA-branch input only when grads are tracked (`!candle_core::is_no_grad_mode()`), so `with_no_grad` validation is dropout-free. Inference constructors (`from_weight_with_lora`, padded, f32 head) never carry either; a DoRA adapter is served from merged weights.
