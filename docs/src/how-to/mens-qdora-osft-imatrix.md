---
title: "QDoRA, OSFT and calibrated GGUF quantization (Mens v11.8)"
description: "When to use QDoRA, OSFT and imatrix-calibrated GGUF quantization in Mens training and export, what is built and tested, and which steps still need an operator with weights or a GPU."
category: "How-To Guides"
status: "current"
topic: "mens-training"
domain: "ml"
authorship: "llm-assisted"
authorship_model: "claude-sonnet-5-5"
schema_type: "HowTo"
code_anchors:
  - "crates/vox-ml-cli/src/lib.rs"
---

# QDoRA, OSFT and calibrated GGUF quantization (Mens v11.8)

<!-- kb:summary -->
This guide covers three optional Mens training and export methods that the v11.8 milestone built and tested: QDoRA, which splits each adapted weight into a trained magnitude and a low-rank direction; OSFT, which freezes the main singular directions of a weight while consolidating new knowledge; and imatrix-calibrated GGUF quantization. It explains when each is worth using, the exact operator commands, and which steps still need model weights or a GPU.
<!-- /kb:summary -->

Three options that were listed as deferred research items in the v11.8
workstream. The math and the quantizer path are built and tested; this page
says when to use each and what is still an operator step.

## QDoRA (`vox_plugin_mens_candle_core::dora`)

DoRA splits each adapted weight into a trainable per-output magnitude `m` and
a LoRA-updated direction: `W' = m * (W + s*B*A) / ||W + s*B*A||_row`. `m`
starts at `||W||_row`, so at init the layer equals the base weight and the
plain LoRA layer. The row norm is detached in backward (as in the paper and
PEFT).

Recipe: `LoraTrainingConfig::default().with_qdora_recipe()` sets
`use_dora = true`, rank 16, alpha 32, `lora_dropout = 0.05`. `use_dora` is
refused unless `lora_dropout` is between 0.05 and 0.10.

**When to turn it on (`CANARY-03` trigger).** Run the 0.8B `G4`/`G5` canary
with 3 seeds. If the pass-rate spread across the seeds (max minus min) is above
7.7 percentage points, 4-bit QLoRA variance is hurting reasoning: rerun with
QDoRA. The rule is `dora::qdora_triggered(&[seed1_pp, seed2_pp, seed3_pp])`;
fewer than 3 seeds never triggers.

Status: `validate_smart_tuning` refuses `use_dora` and `lora_dropout > 0`
because the Metal/CUDA QLoRA layer build (`QuantizedLinear` in
`patches/qlora-rs-1.0.5`, built in each plugin's `candle_qlora_train/mod.rs`)
does not yet multiply its output by `m / ||W + s*B*A||`
(`dora::rescale_output`), register `m` as a trainable var, or export it.
That refusal is deliberate: a QDoRA label must not train plain QLoRA.

## OSFT (`vox_plugin_mens_candle_core::osft`)

For consolidating a spoke into dense weights. A one-time FP32 SVD per target
weight freezes the top `1 - unfreeze_rank_ratio` singular directions (default
ratio 0.25, so the top 75% are frozen). Every optimizer update is projected to
`(I - U_k U_k^T) dW (I - V_k V_k^T)`, so the frozen singular directions do not
move and `W x` is unchanged for inputs in the frozen input subspace.

Use `OsftDense::new(optimizer, target_vars, 0.25)` and call `step(&grads)` in
place of `optimizer.step(&grads)`. The projection is applied to the update,
not the gradient, so it holds for AdamW and weight decay. The config field is
`osft_unfreeze_rank_ratio` (range `(0, 1]`, exclusive with `use_dora`); the
QLoRA trainers refuse it because they train adapters, not dense weights.

## Calibrated GGUF quantization (`vox_quantize::imatrix`)

An importance matrix stores `E[x^2]` per input column of each linear, over a
calibration set. `vox_quantize::quantize_calibrated(&req, &imatrix)` uses it
to choose block scales that minimise activation-weighted error: Candle's
imatrix search for `Q4_K`/`Q5_K`/`Q6_K` (so `Q4_K_M` and its `Q6_K` tensors),
and a weighted per-block scale search for `Q8_0` that includes the
uncalibrated scale, so it is never worse on the weighted error. Tensors
without an entry quantize exactly as `quantize` does. The two-step
dequantize-and-fuse rule and the banned-tier rule run on the same code path.

Collecting the matrix needs the real model forward over a calibration set,
which is the hardware/weights-bound step. Either feed activations in-process
with `Imatrix::accumulate(name, activations, in_dim)`, or run llama.cpp on the
fp16 GGUF of the merged model:

```text
llama-imatrix -m merged-f16.gguf -f calibration.txt -o merged.imatrix --chunks 128
```

and load it with `Imatrix::load_llama_file("merged.imatrix")` (GGUF names such
as `blk.3.ffn_down.weight` are mapped to `model.layers.3.mlp.down_proj.weight`).
The quantize command in `vox-ml-cli` also accepts `--imatrix <file>` and uses the
loaded matrix to calibrate each tensor.

## Live Reference (Auto-Synced)

<!-- openwiki:auto:start id="crate-overview:vox-ml-cli" -->
- **Crate:** `vox-ml-cli` · **Layer:** `L3` · **Kind:** `binary` · **Manifest:** [`crates/vox-ml-cli/Cargo.toml`](../../../crates/vox-ml-cli/Cargo.toml) · **API:** [`vox-ml-cli`](../api/vox-ml-cli.generated.md)
- **Description:** Vox ML, AI, and Telemetry command-line interface.
<!-- openwiki:auto:end -->
