---
title: "MENS Smart-Tuning Pipeline SSOT (2026)"
description: "Reference-anchored KL and RPO, verified SyntaxSpan alignment, post-think line-LCS diff focus, leak-free compiler-diagnostic self-repair, and stratified anchor capping across Candle QLoRA and corpus distillation."
category: "Architecture SSOTs"
status: "current"
topic: "mens-training"
domain: "ml"
authorship: "llm-assisted"
authorship_model: "google-deepmind-agent"
---

# MENS Smart-Tuning Pipeline SSOT (2026)

<!-- kb:summary -->
This architecture specification defines the Milestone v11.5 MENS Smart-Tuning Pipeline across Candle QLoRA training and Rust spoke corpus distillation. It addresses the empirical root causes of base-capability regression on Qwen3.5 4B adapters by introducing zero-extra-memory frozen-base reference passes (`qlora_rs::with_lora_disabled`), chunked full-vocabulary forward-KL regularization (`--kl-beta`), Reference-Anchored RPO (`--dpo-beta`), causally shifted and ChatML-rebased `SyntaxSpan` token weighting, post-think line-LCS repair focus (`--diff-focus-weight`), leak-free one-turn `rustc` diagnostic self-repair (`--compiler-repair`), and post-filter stratified anchor capping (`--max-anchor-ratio`).
<!-- /kb:summary -->

## 1. Problem Diagnosis: Why Unanchored Offline Fine-Tuning Plateaued at 34/80

Across Milestones `v10.3` through `v11.4`, five controlled QLoRA training experiments on `Qwen/Qwen3.5-4B` against the 80-problem `rust_bench` suite (frozen base `32/80`, `40.0%`) converged on the same structural failure mode:

| Run | Mix & Objective | Score (`rust_bench`) | Gains / Losses vs Base | McNemar `p` | Failure Diagnosis |
| --- | --- | --- | --- | --- | --- |
| `v103-rust-4b-v1` | 349 on-policy rows, packed SFT (`lr=1e-5`, 2 ep) | `34/80` (`42.5%`) | `+8 / -6` | `0.39526` | Unanchored SFT gained 8 hard tasks while drifting off 6 previously passing base tasks. |
| `v103-rust-4b-v2` | 138 4B-native ORPO pairs (`lambda=0.15`, `anchor=2.0`, `lr=5e-6`) | `31/80` (`38.8%`) | `+5 / -6` | `0.72559` | Reference-free ORPO log-odds pushed shared prefixes downward when `chosen` and `rejected` shared `85-95%` of tokens. |
| `v112-rust-4b-v1` | 566 rows incl. 217 off-policy teacher completions (`lr=5e-6`) | `29/80` (`36.2%`) | `+2 / -5` | `0.93750` | Teacher reasoning trajectories were out-of-distribution relative to `4B` priors. |
| `v113-rust-4b-v1` | 856 pure-4B rows (`76.2%` greedy anchors, 123 steps, `lr=1e-5`) | `30/80` (`37.5%`) | `+6 / -8` | `0.78802` | Greedy-anchor over-concentration (`3.2:1` easy-to-hard) and 123 unanchored updates sharpened distribution drift (`compile_failed=38`). |
| `v114-rust-4b-v1` | 354 pure-4B rows (`57.6%` stochastic wins, 61 steps, `lr=5e-6`) | `31/80` (`38.8%`) | `+6 / -7` | `0.70947` | Uniform CE diluted gradient signal across long `<think>` traces rather than the specific lines fixing compiler/test defects. |

Cross-model adversarial auditing (`SM-01..10`, `CX-01..13`) additionally uncovered four latent defects in `SyntaxSpan` token-weight plumbing that had prevented span-level loss weighting from functioning reliably in production:

1. `SyntaxSpan.kind` in `crates/vox-tensor/src/data.rs` lacked `#[serde(default)]`, rejecting span annotations that omitted `kind`.
2. `rebase_spans` in `encoding.rs` shifted `SyntaxSpan` byte offsets by prompt length (`asst_byte_offset`) without accounting for the trailing ChatML `<|im_end|>\n` delimiter or verifying slice equality against `pair.response`.
3. `build_token_mask_vec` in `forward.rs` indexed `tw.get(i)` instead of `tw.get(i + 1)` on causally shifted logits (`logits[i]` predicts `target_ids[i + 1]`), shifting every span weight off by one token and weighting the first assistant token with the prompt boundary.
4. `Checkpointed` forward passes in `forward.rs` and `orpo.rs` summed weighted `mask_vec` floats into `supervised_tokens`, corrupting `--token-normalized-grad-accum` step scaling and tokens-per-second telemetry whenever any span weight differed from `1.0`.

## 2. Pillar 1: Frozen-Base Reference Pass, Chunked Full-Vocab Forward KL, and RPO

### 2.1 Zero-Extra-Memory Frozen Reference Forward (`qlora_rs::with_lora_disabled`)

Every QLoRA model in `vox-plugin-mens-candle-core` already holds the frozen NF4 quantized base weights inside `qlora_rs::QuantizedLinear`, adding `lora.forward(x)` on top of the frozen base projection. Instead of allocating a second base model in unified Metal or CUDA VRAM:

- `patches/qlora-rs-1.0.5/src/qlora.rs` defines a thread-local `LORA_BYPASS: Cell<bool>` flag with a panic-safe RAII `LoraBypassGuard` exposed via `qlora_rs::with_lora_disabled(|| ...)` and `qlora_rs::is_lora_disabled()`.
- All three `QuantizedLinear` forward entrypoints (`forward`, `forward_padded_gemm`, and `forward_f32_head`) check `is_lora_disabled()` and short-circuit directly to the frozen base projection when active, constructing zero LoRA adapter graph nodes and allocating zero duplicate base weights.

### 2.2 Chunked Full-Vocabulary Forward-KL Anchor (`--kl-beta`)

When `kl_beta > 0.0`, `forward_masked_ce_with_kl` in `crates/vox-plugin-mens-candle-core/src/candle_qlora_train/training_loop/forward.rs` executes a detached frozen-base trunk pass inside `qlora_rs::with_lora_disabled` before the policy pass:

- Reference full-vocabulary log-probabilities $\log \pi_{\text{ref}}(\cdot \mid x, y_{<t})$ are evaluated chunk-by-chunk (`CE_ROW_CHUNK_SIZE = 256`) in `eval_frozen_ref_chunk_log_softmax` and dropped immediately after each 256-row chunk so no full-sequence `[seq, vocab]` tensor is ever materialized in VRAM.
- Per-token loss combines target negative log-likelihood with exact full-vocabulary forward KL $D_{\text{KL}}(\pi_{\text{ref}} \| \pi_\theta)$, anchoring all $|V|$ non-target logits toward the frozen base distribution with strictly bounded $O(1)$ logit gradients:

$$
D_{\text{KL}}\!\left(\pi_{\text{ref}, t} \,\|\, \pi_{\theta, t}\right) = \sum_{v \in V} \pi_{\text{ref}}(v) \left(\log \pi_{\text{ref}}(v) - \log \pi_{\theta}(v)\right), \qquad
\ell_t = -\log \pi_{\theta}(y_t) + \beta_{\text{KL}} D_{\text{KL}}\!\left(\pi_{\text{ref}, t} \,\|\, \pi_{\theta, t}\right)
$$

- Because at initialization (`lora_b = 0`) $\pi_\theta = \pi_{\text{ref}}$, the forward-KL penalty is identically zero at step 0, achieves its unique optimum at the regularized mixture $(1 + \beta_{\text{KL}})^{-1}(\mathbb{1}_{y_t} + \beta_{\text{KL}}\pi_{\text{ref}})$, and resists distribution drift smoothly across `Checkpointed`, `EagerTape`, `NoGradPreflight`, and `--sequence-packing` modes.

### 2.3 Reference-Anchored Preference Optimization (`--dpo-beta`)

Unanchored ORPO (`log(p_w / (1 - p_w)) - log(p_l / (1 - p_l))`) penalizes tokens shared between `chosen` and `rejected` because `rejected` is an on-policy sample from the model's own high-probability syntax prior. When `--dpo-beta > 0.0` alongside `--orpo-lambda > 0.0`, `crates/vox-plugin-mens-candle-core/src/candle_qlora_train/training_loop/orpo.rs` replaces the reference-free odds ratio with Reference-Anchored RPO (`SFT + KL + DPO`):

$$
\mathcal{L}_{\text{RPO}} = \mathcal{L}_{\text{SFT+KL}}(y_w) - \lambda_{\text{ORPO}} \log \sigma\!\left(\beta_{\text{DPO}} \left[\left(\log \pi_\theta(y_w) - \log \pi_{\text{ref}}(y_w)\right) - \left(\log \pi_\theta(y_l) - \log \pi_{\text{ref}}(y_l)\right)\right]\right)
$$

Key invariants enforced in `orpo.rs`:

- Both `policy_chosen` and `ref_chosen` evaluate average log-probability under the **same** `chosen_token_weights` mask so `--diff-focus-weight` cancels shared prefix drift cleanly, while `rejected` uses uniform `None` weights.
- Preference margin terms evaluate pure (`kl_beta = 0.0`) log-probabilities without double-counting KL, while `config.kl_beta` actively regularizes the primary `chosen` SFT+KL anchor term across `NoGradPreflight`, `EagerTape`, and `Checkpointed` (with reference passes executed before retaining checkpoint segments in VRAM).
- `LoraTrainingConfig::validate_smart_tuning()` rejects negative/non-finite `kl_beta` or `dpo_beta` and rejects `dpo_beta > 0.0` when `orpo_lambda <= 0.0`. Field-tagged digests in `finetune_contract_digest` and `fingerprint_file_with_objective` refuse silent objective mismatches on checkpoint resume unless `--force-restart` is passed.

## 3. Pillar 2: Verified `SyntaxSpan` Causal Alignment & Post-`</think>` Diff Focus

### 3.1 Causal Shift, Verified ChatML Rebasing, and Denominator Separation

- **Backward-compatible span schema (`SPAN-01`):** `SyntaxSpan::kind` carries `#[serde(default)]` in `crates/vox-tensor/src/data.rs`.
- **Verified ChatML assistant rebasing (`SPAN-02`):** `rebase_syntax_spans_to_chatml_assistant` in `ce_mask_align.rs` strips the trailing `<|im_end|>` suffix from the serialized ChatML turn, computes `asst_start = body.len() - raw_response.len()`, and verifies exact byte-slice equality (`full_text.get(asst_start..asst_end) == Some(raw_response)`) before rebasing span byte offsets. If tokenization or template wrapping alters bytes, spans are safely skipped with a warning rather than mis-weighting neighboring prompt tokens.
- **Non-finite weight sanitization (`SPAN-02`):** `align_syntax_spans_to_tokens` ignores spans with non-finite (`NaN`, `inf`) or `<= 0.0` weights.
- **Causal target alignment, packing self-normalization, and true token counts (`SPAN-01..03`):** `build_token_mask_vec` indexes `tw.get(i + 1)` so token `t`'s weight scales logit position `t - 1` (which predicts `ids[t]`). Per-sequence mean loss is self-normalized by `denom = mask_sum.max(1.0)`, while `supervised_tokens`, `supervised_mask_sum_preview`, and `build_packed_mask_and_doc_ids` normalize per-document active weights to the unweighted active token count so `--token-normalized-grad-accum` and `--sequence-packing` preserve intra-sequence diff focus without inflating total row weight.

### 3.2 Post-`</think>` Line-LCS Diff Spans (`--diff-focus-weight`)

In `crates/vox-ml-cli/src/commands/corpus/rust_spoke_mix.rs` (`vox-ml-cli mens corpus build-rust-spoke-mix`), passing `--diff-focus-weight <W>` (`W >= 1.0`) computes `syntax_spans` for any RFT row carrying both `response` (`chosen`) and `rejected`:

1. Any leading `<think>...</think>` reasoning block in `chosen` and `rejected` is excluded from diff boosting (`weight = 1.0`), preserving natural chain-of-thought entropy without false-matching `<think>` string literals inside code.
2. Within the post-`</think>` assistant payload, markdown fence delimiters (` ``` `), blank lines, and pure-deletion positions (`CX-10`) remain at `1.0`.
3. Each non-LCS inserted or modified code line in `chosen` (computed via exact trimmed-line LCS against `rejected`'s post-`</think>` code lines) emits a per-line `SyntaxSpan { start, end, weight: W, kind: "diff_focus" }` at exact byte offsets within `chosen` (`pair.response`).
4. Even when `--include-orpo-pairs=false` (pure SFT+KL output without `rejected` columns in `train.jsonl`), `build-rust-spoke-mix` runs `HeldoutFirewall` against `row.rejected` before computing diff spans (`SM-10`).

## 4. Pillar 3: Leak-Free Compiler Self-Repair & Stratified Anchor Capping

### 4.1 Leak-Free Compile-Only Verifier (`verify_standalone_rust_2024_compile_only`)

To turn near-miss stochastic samples that fail `rustc` compilation into on-policy fixes without leaking held-out or task-bank unit assertions:

- `verify_standalone_rust_2024_compile_only(impl_code, compile_timeout)` in `crates/vox-corpus/src/corpus/rust_v98_exec/mod.rs` takes **no** `test_code` parameter.
- It enforces `syn::parse_file`, AST-level module/attribute/import guards (`scan_ast_forbidden`, blocking external `mod x;`, `#[path]` / `#[cfg_attr(..., path = ...)]`, `extern`, and `std::{fs,net,process,env,os}` imports or aliases), and `scan_forbidden` first, then invokes `rustc --edition 2024 --crate-type rlib --error-format=short --color=never --remap-path-prefix <dir>=src` in an exclusive `0o700` random sandbox directory with file-backed `stdout`/`stderr` (preventing 64 KB pipe deadlocks), scrubs canonicalized paths to `src/lib.rs`, and truncates diagnostics to `<= 1,200` characters.

### 4.2 Post-Loop One-Turn `--compiler-repair` in `distill-rust-rft`

In `crates/vox-ml-cli/src/commands/corpus/distill_rust_rft.rs`, `--compiler-repair` (automatically disabled when `--anchors-only` is active):

1. Runs all `attempts` single-turn samples first; if all `attempts` fail and at least one failed parsing or `rustc` compilation (with `user_prompt` + `signature` clean under `HeldoutFirewall`), triggers one post-loop repair turn without consuming a stochastic 1-turn slot.
2. Strips `#[cfg(test)]` modules and semicolon items (`#[cfg(test)]\nuse super::*;`), bare top-level `#[test]` functions (including multi-attribute stacks and char/raw-string brace literals), and `///` doctests via `strip_cfg_test_and_doctests`.
3. Obtains leak-free diagnostics via `verify_standalone_rust_2024_compile_only` (falling back to a signature-only mismatch message if standalone `rlib` compiled cleanly and only hidden signature expectations differed).
4. Runs one repair turn against the student endpoint, verifies the repaired code against the full `verify_standalone_rust_2024` test suite + `HeldoutFirewall` + `max_keep_tokens`, and emits a clean single-turn `direct_code` (`<think>\n\n</think>`) row (`winning_attempt >= 1`) so supervised tokens never reference omitted turn-1 compiler diagnostics. If `attempt_0` exceeded `max_keep_tokens` or tripped `HeldoutFirewall`, the clean repaired `chosen` is kept as SFT while `rejected` is omitted.

### 4.3 Post-Filter Stratified Anchor Ratio (`--max-anchor-ratio`)

To prevent easy greedy anchors (`attempt_0` pass@1) from drowning out hard stochastic and compiler-repaired discoveries as the task bank scales (`v113` had `76.2%` anchors):

- `vox-ml-cli mens corpus build-rust-spoke-mix --max-anchor-ratio <r> --seed <u64>` enforces `0.0 <= r < 1.0` **after** `HeldoutFirewall` and `seq_len` filtering:

$$
A_{\max} = \left\lfloor \frac{r}{1 - r} \cdot H_{\text{sft}} \right\rfloor
$$

- When `H_sft == 0` and `r > 0.0`, `build-rust-spoke-mix` bails explicitly rather than silently emitting an empty corpus (`r == 0.0` explicitly requests zero anchors).
- Anchors are bucketed by `family` in a `BTreeMap`, sorted deterministically inside each family by `(vox_crypto::fast_hash(seed || 0xFF || prompt), task_id)`, and selected via round-robin across families up to `A_max`.

## 5. Recommended Smart-Tuning Recipe (When GPU Runs Resume)

```bash
# 1. Harvest on-policy stochastic trajectories + leak-free post-loop 1-turn compiler repairs
VOX_SECRETS_BACKEND=env_only ./target/release/vox-ml-cli mens corpus distill-rust-rft \
  --bank v113 \
  --endpoint http://127.0.0.1:18091/v1 \
  --teacher Qwen/Qwen3.5-4B \
  --attempts 8 \
  --compiler-repair \
  --output-dir target/dogfood_v115/rft_4b_smart

# 2. Assemble post-filter stratified mix (<= 35% anchors) with 2.5x post-think diff focus
VOX_SECRETS_BACKEND=env_only ./target/release/vox-ml-cli mens corpus build-rust-spoke-mix \
  --rft-ckpt target/dogfood_v115/rft_4b_smart/distill_ckpt.jsonl \
  --anchor-ckpt target/dogfood_v113/anchors_4b/distill_ckpt.jsonl \
  --max-anchor-ratio 0.35 \
  --diff-focus-weight 2.5 \
  --include-orpo-pairs=false \
  --seed 42 \
  --output-dir target/dogfood_v115/mix_4b_sft_kl

# 3. Train with frozen-base chunked full-vocab forward-KL anchor (or add --orpo-lambda 0.10 --dpo-beta 0.10 for RPO)
VOX_SECRETS_BACKEND=env_only ./target/release/vox-ml-cli mens train \
  --model Qwen/Qwen3.5-4B \
  --data-dir target/dogfood_v115/mix_4b_sft_kl \
  --output-dir mens/runs/v115-rust-4b-smart-v1 \
  --kl-beta 0.05 \
  --lr 5e-6 \
  --epochs 2 \
  --sequence-packing \
  --token-normalized-grad-accum \
  --lora-exclude-lm-head \
  --use-rslora \
  --no-hf-sync
```
