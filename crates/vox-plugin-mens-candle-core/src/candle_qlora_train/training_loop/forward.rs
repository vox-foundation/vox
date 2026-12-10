//! `forward_masked_ce` — device-agnostic masked cross-entropy forward pass.

use super::types::{DetachedHeadBackward, MaskedCeForward};
use crate::config::LoraTrainingConfig;
use anyhow::Result;
use candle_core::Device;

/// Controls whether `lm_head` + cross-entropy runs under no-grad preflight,
/// eager full-tape autograd, or detached-boundary chunked `lm_head` backward.
#[derive(Clone, Copy)]
pub enum HeadCeMode<'a> {
    /// Preflight / validation pass (`with_no_grad`): projects active chunks via
    /// [`ForwardCeGraph::head_forward_rows`] without retaining autograd graphs.
    NoGradPreflight,
    /// Eager autograd pass (`!gradient_checkpointing`): builds live graph over
    /// active chunks and returns `loss: Some(loss)`.
    EagerTape,
    /// Detached-boundary chunked head backward (`gradient_checkpointing`):
    /// computes `head_forward_rows` + `.backward()` inside each 256-row chunk and
    /// immediately frees chunk logits before threading `d_final_hidden` back through segments.
    Checkpointed {
        trainable_vars: &'a [candle_core::Var],
        grad_accum_steps: usize,
    },
}

/// Backend model graph abstraction implemented by each device plugin (`TrainGraphModel`).
pub trait ForwardCeGraph {
    type Segment;

    /// Full transformer stack before final `norm` + `lm_head`, returning `[b, seq, d_model]`.
    fn forward_hidden_eager(&self, input_ids: &candle_core::Tensor) -> Result<candle_core::Tensor>;
    /// Packed transformer stack before final `norm` + `lm_head`, returning `[1, seq, d_model]`.
    fn forward_packed_hidden_eager(
        &self,
        input_ids: &candle_core::Tensor,
        doc_ids: &[u32],
    ) -> Result<candle_core::Tensor>;
    /// Checkpointed transformer stack returning detached final hidden state `[b, seq, d_model]`
    /// and all segment boundary inputs (`0..n_segments`) for full reverse recomputation.
    fn forward_checkpointed_hidden_segments(
        &self,
        input_ids: &candle_core::Tensor,
        n_segments: usize,
    ) -> Result<(candle_core::Tensor, Vec<Self::Segment>)>;
    /// Checkpointed packed transformer stack returning detached final hidden state
    /// `[1, seq, d_model]` and all segment boundary inputs (`0..n_segments`).
    fn forward_checkpointed_packed_hidden_segments(
        &self,
        input_ids: &candle_core::Tensor,
        doc_ids: &[u32],
        n_segments: usize,
    ) -> Result<(candle_core::Tensor, Vec<Self::Segment>)>;
    /// Final RMSNorm + `lm_head` projection + F32 cast on `[chunk_rows, d_model]` -> `[chunk_rows, vocab]`.
    fn head_forward_rows(&self, hidden_2d: &candle_core::Tensor) -> Result<candle_core::Tensor>;

    /// Synchronize accelerator command queue between chunk backwards so Metal/CUDA
    /// buffer pools prune transient `[256, vocab]` logits buffers immediately.
    fn sync_device(&self) -> Result<()> {
        Ok(())
    }

    /// Transformer layer count used to auto-scale gradient checkpoint segments.
    fn num_layers(&self) -> usize {
        0
    }
}

/// Input slice for one encoded example inside a packed training bin.
pub struct PackedSampleRef<'a> {
    pub ids: &'a [u32],
    pub prefix_len: usize,
    pub trunc_offset: usize,
    pub sample_weight: f64,
    pub token_weights: Option<&'a [f32]>,
}

/// Build the shifted next-token supervision mask (`len = ids.len() - 1`) for one sample.
pub fn build_token_mask_vec(
    ids_len: usize,
    prefix_len: usize,
    trunc_offset: usize,
    token_weights: Option<&[f32]>,
    qlora_ce_last_k: usize,
) -> Vec<f32> {
    if ids_len < 2 {
        return Vec::new();
    }
    let prompt_len = prefix_len.saturating_sub(trunc_offset);
    let ce_last_k = if qlora_ce_last_k == 0 {
        ids_len
    } else {
        qlora_ce_last_k
    };
    let last_k_start = ids_len.saturating_sub(ce_last_k);

    let mut mask_vec: Vec<f32> = (0..ids_len - 1)
        .map(|i| {
            let target_idx = i + 1;
            if target_idx >= prompt_len && target_idx >= last_k_start {
                1.0f32
            } else {
                0.0
            }
        })
        .collect();

    if let Some(tw) = token_weights {
        for (i, slot) in mask_vec.iter_mut().enumerate() {
            if let Some(&w) = tw.get(i + 1)
                && w.is_finite()
                && w > 0.0
            {
                *slot *= w;
            }
        }
    }
    mask_vec
}

/// Unweighted active supervised token count for an encoded step prior to backward.
///
/// Using the unweighted active token count (rather than the `SyntaxSpan`-boosted sum)
/// preserves per-sequence `1 / mask_sum` self-normalization under `--token-normalized-grad-accum`
/// so `--diff-focus-weight` redistributes gradient within a sequence without inflating that
/// sequence's weight relative to equal-length anchor rows.
pub fn supervised_mask_sum_preview(
    ids_len: usize,
    prefix_len: usize,
    trunc_offset: usize,
    token_weights: Option<&[f32]>,
    qlora_ce_last_k: usize,
) -> f32 {
    build_token_mask_vec(
        ids_len,
        prefix_len,
        trunc_offset,
        token_weights,
        qlora_ce_last_k,
    )
    .into_iter()
    .filter(|&w| w > 0.0)
    .count() as f32
}

/// Scale factor correcting length bias across a `grad_accum` window.
///
/// Unnormalized gradient accumulation divides each micro-step loss equally by
/// `window_len`, giving tokens in short responses `>10x` larger gradient updates
/// than tokens in long responses. Multiplying each item's loss by
/// `(item_mask_sum / window_mask_sum) * window_len` makes the accumulated
/// gradient equal the exact token-weighted mean CE across the window.
pub fn token_norm_window_scale(item_mask_sum: f32, window_mask_sum: f32, window_len: usize) -> f32 {
    if window_len == 0
        || item_mask_sum <= 0.0
        || window_mask_sum <= 0.0
        || !item_mask_sum.is_finite()
        || !window_mask_sum.is_finite()
    {
        return 1.0;
    }
    (item_mask_sum / window_mask_sum) * (window_len as f32)
}

/// Concatenate multiple encoded samples into one packed
/// `(ids, doc_ids, mask_vec, unweighted_mask_sum, weighted_mask_sum)` sequence,
/// zeroing `mask_vec` on every cross-document target transition (`doc_end - 1`).
pub fn build_packed_mask_and_doc_ids(
    samples: &[PackedSampleRef<'_>],
    qlora_ce_last_k: usize,
) -> (Vec<u32>, Vec<u32>, Vec<f32>, f32, f32) {
    let valid: Vec<&PackedSampleRef<'_>> = samples.iter().filter(|s| s.ids.len() >= 2).collect();
    if valid.is_empty() {
        return (Vec::new(), Vec::new(), Vec::new(), 0.0, 0.0);
    }
    let total_tokens: usize = valid.iter().map(|s| s.ids.len()).sum();
    let mut full_ids = Vec::with_capacity(total_tokens);
    let mut full_doc_ids = Vec::with_capacity(total_tokens);
    let mut full_mask = Vec::with_capacity(total_tokens.saturating_sub(1));
    let mut unweighted_mask_sum = 0.0f32;
    let mut weighted_mask_sum = 0.0f32;

    for (doc_idx, sample) in valid.iter().enumerate() {
        if doc_idx > 0 {
            // Last token of the previous doc must never be trained to predict the first
            // token of the next doc.
            full_mask.push(0.0f32);
        }
        full_ids.extend_from_slice(sample.ids);
        full_doc_ids.extend(std::iter::repeat_n(doc_idx as u32, sample.ids.len()));
        let mut mask = build_token_mask_vec(
            sample.ids.len(),
            sample.prefix_len,
            sample.trunc_offset,
            sample.token_weights,
            qlora_ce_last_k,
        );
        let doc_unweighted: f32 = mask.iter().copied().sum();
        unweighted_mask_sum += doc_unweighted;
        let sample_w = sample.sample_weight.max(0.0) as f32;
        if (sample_w - 1.0).abs() > f32::EPSILON {
            for w in &mut mask {
                *w *= sample_w;
            }
        }
        let doc_weighted: f32 = mask.iter().copied().sum();
        weighted_mask_sum += doc_weighted;
        full_mask.extend(mask);
    }

    (
        full_ids,
        full_doc_ids,
        full_mask,
        unweighted_mask_sum,
        weighted_mask_sum,
    )
}

pub fn forward_masked_ce<M: ForwardCeGraph>(
    model: &M,
    ids: &[u32],
    prefix_len: usize,
    trunc_offset: usize,
    sample_weight: f64,
    token_weights: Option<&[f32]>,
    config: &LoraTrainingConfig,
    head_mode: HeadCeMode<'_>,
    device: &Device,
) -> Result<MaskedCeForward<M::Segment>> {
    forward_masked_ce_with_kl(
        model,
        ids,
        prefix_len,
        trunc_offset,
        sample_weight,
        token_weights,
        config,
        head_mode,
        config.kl_beta,
        device,
    )
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn forward_masked_ce_with_kl<M: ForwardCeGraph>(
    model: &M,
    ids: &[u32],
    prefix_len: usize,
    trunc_offset: usize,
    sample_weight: f64,
    token_weights: Option<&[f32]>,
    config: &LoraTrainingConfig,
    head_mode: HeadCeMode<'_>,
    kl_beta: f64,
    device: &Device,
) -> Result<MaskedCeForward<M::Segment>> {
    let ids_len = ids.len();
    if ids_len < 2 {
        return Ok(MaskedCeForward::NoSupervision);
    }

    let mask_vec = build_token_mask_vec(
        ids_len,
        prefix_len,
        trunc_offset,
        token_weights,
        config.qlora_ce_last_k,
    );

    let mask_sum_cpu: f32 = mask_vec.iter().copied().sum();
    if mask_sum_cpu <= 0.0 || !mask_sum_cpu.is_finite() {
        return Ok(MaskedCeForward::NoSupervision);
    }

    run_masked_ce_with_head(
        model,
        ids,
        None,
        mask_vec,
        sample_weight,
        config,
        kl_beta,
        head_mode,
        device,
    )
}

/// Forward pass for a packed sequence bin (`sequence_packing`).
///
/// Uses `ForwardCeGraph::forward_checkpointed_packed_hidden_segments` (with
/// detached-boundary 256-row chunked `lm_head` backward when `HeadCeMode::Checkpointed`)
/// or `ForwardCeGraph::forward_packed_hidden_eager` so attention stays block-diagonal
/// per document and RoPE positions reset cleanly at every document boundary.
pub fn forward_packed_masked_ce<M: ForwardCeGraph>(
    model: &M,
    samples: &[PackedSampleRef<'_>],
    loss_scale_multiplier: f64,
    config: &LoraTrainingConfig,
    head_mode: HeadCeMode<'_>,
    device: &Device,
) -> Result<MaskedCeForward<M::Segment>> {
    let (ids, doc_ids, mut mask_vec, mut unweighted_mask_sum, mut weighted_mask_sum) =
        build_packed_mask_and_doc_ids(samples, config.qlora_ce_last_k);
    let ids_len = ids.len();
    if samples.iter().any(|s| s.token_weights.is_some()) && !mask_vec.is_empty() {
        // Normalize each document's active syntax weights inside the packed forward so a
        // `--diff-focus-weight` document contributes proportional to its unweighted active
        // token count (`n_d`) + `sample_weight` rather than its boosted raw span sum (`WARNING-03`).
        let mut cursor = 0usize;
        let mut norm_unweighted = 0.0f32;
        let mut norm_weighted = 0.0f32;
        let valid_samples: Vec<&PackedSampleRef<'_>> =
            samples.iter().filter(|s| s.ids.len() >= 2).collect();
        for (doc_idx, sample) in valid_samples.iter().enumerate() {
            if doc_idx > 0 {
                cursor += 1; // cross-doc boundary zero slot
            }
            let seg_len = sample.ids.len() - 1;
            let seg = &mut mask_vec[cursor..cursor + seg_len];
            let active_count = seg.iter().filter(|&&w| w > 0.0).count() as f32;
            let seg_weighted_sum: f32 = seg.iter().copied().sum();
            let sample_w = sample.sample_weight.max(0.0) as f32;
            if active_count > 0.0 && seg_weighted_sum > 0.0 && sample_w > 0.0 {
                let target_weighted = active_count * sample_w;
                if (seg_weighted_sum - target_weighted).abs() > 1e-6 {
                    let scale = target_weighted / seg_weighted_sum;
                    for w in seg.iter_mut() {
                        if *w > 0.0 {
                            *w *= scale;
                        }
                    }
                }
                norm_unweighted += active_count;
                norm_weighted += target_weighted;
            }
            cursor += seg_len;
        }
        unweighted_mask_sum = norm_unweighted;
        weighted_mask_sum = norm_weighted;
    }
    if ids_len < 2
        || unweighted_mask_sum <= 0.0
        || weighted_mask_sum <= 0.0
        || !unweighted_mask_sum.is_finite()
        || !weighted_mask_sum.is_finite()
    {
        return Ok(MaskedCeForward::NoSupervision);
    }

    // `run_masked_ce_with_head` divides the weighted summed logprobs by `weighted_mask_sum`;
    // scaling by `(weighted / unweighted) * loss_scale_multiplier` cancels `weighted` so
    // the resulting gradient is identically `-sum(w_i * m * logp) / unweighted * loss_scale_multiplier`.
    let effective_sample_weight =
        (weighted_mask_sum as f64 / unweighted_mask_sum as f64) * loss_scale_multiplier;

    run_masked_ce_with_head(
        model,
        &ids,
        Some(&doc_ids[..ids_len - 1]),
        mask_vec,
        effective_sample_weight,
        config,
        config.kl_beta,
        head_mode,
        device,
    )
}

/// Resolve checkpoint segment count from an optional `VOX_MENS_GC_SEGMENTS`
/// value and the model's layer count.
fn gradient_checkpoint_segments_with(env_raw: Option<&str>, num_layers: usize) -> usize {
    if let Some(n) = env_raw
        .map(str::trim)
        .and_then(|s| s.parse::<usize>().ok())
        .filter(|n| *n >= 1)
    {
        return n;
    }
    if num_layers >= 48 {
        (num_layers / 2).clamp(16, num_layers)
    } else {
        4
    }
}

/// Number of checkpoint segments to split the layer stack into.
fn gradient_checkpoint_segments(_config: &LoraTrainingConfig, num_layers: usize) -> usize {
    gradient_checkpoint_segments_with(
        std::env::var("VOX_MENS_GC_SEGMENTS").ok().as_deref(),
        num_layers,
    )
}

const CE_ROW_CHUNK_SIZE: usize = 256;

fn scalar_f32(t: &candle_core::Tensor) -> Result<f32> {
    match t.rank() {
        0 => Ok(t.to_scalar::<f32>()?),
        1 if t.dim(0)? == 1 => Ok(t.squeeze(0)?.to_scalar::<f32>()?),
        r => anyhow::bail!("unexpected loss rank: expected scalar or [1], got rank={r}"),
    }
}

fn check_max_target_vocab(max_tgt: usize, vocab_dim: usize) -> Result<()> {
    if max_tgt >= vocab_dim {
        anyhow::bail!(
            "forward_masked_ce: max target token id {max_tgt} >= logits vocab dimension {vocab_dim}"
        );
    }
    Ok(())
}

fn masked_chunk_logprob_sum(
    logits_c: &candle_core::Tensor,
    targets_c: &candle_core::Tensor,
    mask_slice: &[f32],
) -> Result<candle_core::Tensor> {
    let len = mask_slice.len();
    let mask_c = candle_core::Tensor::from_slice(mask_slice, len, logits_c.device())?;
    let log_sm = candle_nn::ops::log_softmax(logits_c, 1)?;
    let logprobs = log_sm.gather(&targets_c.unsqueeze(1)?, 1)?.flatten_all()?;
    Ok(logprobs.broadcast_mul(&mask_c)?.sum_all()?)
}

/// Evaluate detached frozen-base (`pi_ref`) full-vocabulary log-probabilities (`[len, vocab]` F32)
/// for chunk `[start..start + len]`. Computed chunk-by-chunk (`CE_ROW_CHUNK_SIZE = 256`) and
/// dropped immediately after the chunk loss so no full-sequence `[seq, vocab]` tensor is ever held.
fn eval_frozen_ref_chunk_log_softmax<M: ForwardCeGraph>(
    model: &M,
    ref_hidden_2d: &candle_core::Tensor,
    start: usize,
    len: usize,
) -> Result<candle_core::Tensor> {
    let ref_slice = ref_hidden_2d.narrow(0, start, len)?.contiguous()?;
    qlora_rs::with_lora_disabled(|| {
        candle_core::with_no_grad(|| -> Result<candle_core::Tensor> {
            let ref_logits_c = model.head_forward_rows(&ref_slice)?;
            let ref_logits_f32 = ref_logits_c.to_dtype(candle_core::DType::F32)?;
            drop(ref_logits_c);
            let log_p_ref = candle_nn::ops::log_softmax(&ref_logits_f32, 1)?;
            Ok(log_p_ref.detach())
        })
    })
}

/// Positive masked chunk cost `sum_i mask_i * (-log pi_theta(y_i) + kl_beta * D_KL(pi_ref || pi_theta)_i)`
/// using exact full-vocabulary forward KL (`sum_v pi_ref(v) * (log pi_ref(v) - log pi_theta(v))`).
///
/// Full-vocabulary forward KL anchors all `|V|` logits toward the frozen base distribution with
/// strictly bounded `O(1)` per-token logit gradients `(1 + kl_beta) * pi_theta(v) - (1[v == y_i] + kl_beta * pi_ref(v))`
/// and equals `0.0` identically when `pi_theta == pi_ref`.
fn masked_chunk_nll_plus_kl_sum(
    logits_c: &candle_core::Tensor,
    targets_c: &candle_core::Tensor,
    mask_slice: &[f32],
    ref_log_sm: &candle_core::Tensor,
    kl_beta: f64,
) -> Result<candle_core::Tensor> {
    let len = mask_slice.len();
    let logits_f32 = logits_c.to_dtype(candle_core::DType::F32)?;
    let mask_c = candle_core::Tensor::from_slice(mask_slice, len, logits_c.device())?;
    let log_sm = candle_nn::ops::log_softmax(&logits_f32, 1)?;
    let logp_pol = log_sm.gather(&targets_c.unsqueeze(1)?, 1)?.flatten_all()?;
    let nll_tok = logp_pol.neg()?;
    let p_ref = ref_log_sm.exp()?;
    let kl_tok = (p_ref * (ref_log_sm - &log_sm)?)?.sum(1)?;
    let cost_tok = (nll_tok + (kl_tok * kl_beta)?)?;
    Ok(cost_tok.broadcast_mul(&mask_c)?.sum_all()?)
}

#[cfg(test)]
fn chunked_masked_cross_entropy_sum(
    logits: &candle_core::Tensor,
    targets_flat: &candle_core::Tensor,
    mask_vec: &[f32],
    chunk_rows: usize,
) -> Result<candle_core::Tensor> {
    let n_rows = logits.dim(0)?;
    let chunk = chunk_rows.max(1);
    let mut total: Option<candle_core::Tensor> = None;
    for start in (0..n_rows).step_by(chunk) {
        let end = (start + chunk).min(n_rows);
        let mask_slice = &mask_vec[start..end];
        if mask_slice.iter().all(|&m| m == 0.0) {
            continue;
        }
        let len = end - start;
        let logits_c = logits.narrow(0, start, len)?;
        let targets_c = targets_flat.narrow(0, start, len)?;
        let sum_c = masked_chunk_logprob_sum(&logits_c, &targets_c, mask_slice)?;
        total = Some(match total {
            Some(acc) => (acc + sum_c)?,
            None => sum_c,
        });
    }
    total.ok_or_else(|| anyhow::anyhow!("chunked_masked_cross_entropy_sum: no active mask rows"))
}

pub(crate) enum HeadChunkNll {
    Finite(f32),
    NonFinite { kind: &'static str },
}

/// Evaluate chunked `lm_head` + masked negative log-likelihood on `hidden_3d` under `with_no_grad`.
pub(crate) fn chunked_head_nll_no_grad<M: ForwardCeGraph>(
    model: &M,
    hidden_3d: &candle_core::Tensor,
    targets_flat: &candle_core::Tensor,
    mask_vec: &[f32],
    mask_sum: f32,
    max_tgt: usize,
) -> Result<HeadChunkNll> {
    chunked_head_nll_no_grad_with_kl(
        model,
        hidden_3d,
        targets_flat,
        mask_vec,
        mask_sum,
        max_tgt,
        None,
    )
}

pub(crate) fn chunked_head_nll_no_grad_with_kl<M: ForwardCeGraph>(
    model: &M,
    hidden_3d: &candle_core::Tensor,
    targets_flat: &candle_core::Tensor,
    mask_vec: &[f32],
    mask_sum: f32,
    max_tgt: usize,
    ref_hidden_2d_and_beta: Option<(&candle_core::Tensor, f64)>,
) -> Result<HeadChunkNll> {
    let hidden_2d = hidden_3d.flatten_to(1)?;
    let n_rows = hidden_2d.dim(0)?;
    let mut checked_vocab = false;
    let mut cost_sum_f64 = 0.0f64;
    for start in (0..n_rows).step_by(CE_ROW_CHUNK_SIZE) {
        let end = (start + CE_ROW_CHUNK_SIZE).min(n_rows);
        let mask_slice = &mask_vec[start..end];
        if mask_slice.iter().all(|&m| m == 0.0) {
            continue;
        }
        let len = end - start;
        let targets_c = targets_flat.narrow(0, start, len)?;
        let lp_ref = if let Some((ref_h2d, _)) = ref_hidden_2d_and_beta {
            Some(eval_frozen_ref_chunk_log_softmax(
                model, ref_h2d, start, len,
            )?)
        } else {
            None
        };
        let h_slice = hidden_2d.narrow(0, start, len)?.contiguous()?;
        let logits_c = candle_core::with_no_grad(|| model.head_forward_rows(&h_slice))?;
        if !checked_vocab {
            check_max_target_vocab(max_tgt, logits_c.dim(1)?)?;
            checked_vocab = true;
        }
        if let (Some(ref_lp), Some((_, kl_beta))) = (lp_ref.as_ref(), ref_hidden_2d_and_beta) {
            let cost_c = candle_core::with_no_grad(|| {
                masked_chunk_nll_plus_kl_sum(&logits_c, &targets_c, mask_slice, ref_lp, kl_beta)
            })?;
            let cost_val = scalar_f32(&cost_c)?;
            if !cost_val.is_finite() {
                let kind = if cost_val.is_nan() { "nan" } else { "inf" };
                return Ok(HeadChunkNll::NonFinite { kind });
            }
            cost_sum_f64 += cost_val as f64;
        } else {
            let sum_c = candle_core::with_no_grad(|| {
                masked_chunk_logprob_sum(&logits_c, &targets_c, mask_slice)
            })?;
            let sum_val = scalar_f32(&sum_c)?;
            if !sum_val.is_finite() {
                let kind = if sum_val.is_nan() { "nan" } else { "inf" };
                return Ok(HeadChunkNll::NonFinite { kind });
            }
            cost_sum_f64 += -(sum_val as f64);
        }
    }
    let loss_scalar = (cost_sum_f64 / (mask_sum.max(1.0) as f64)) as f32;
    if !loss_scalar.is_finite() {
        let kind = if loss_scalar.is_nan() { "nan" } else { "inf" };
        return Ok(HeadChunkNll::NonFinite { kind });
    }
    Ok(HeadChunkNll::Finite(loss_scalar))
}

/// Chunked 256-row `lm_head` backward from detached `final_hidden_3d`, returning
/// `(unweighted_nll_scalar, DetachedHeadBackward)`.
#[allow(clippy::too_many_arguments)]
pub(crate) fn chunked_head_backward_from_hidden<M: ForwardCeGraph>(
    model: &M,
    final_hidden_3d: &candle_core::Tensor,
    targets_flat: &candle_core::Tensor,
    mask_vec: &[f32],
    mask_sum: f32,
    max_tgt: usize,
    effective_sample_weight: f64,
    trainable_vars: &[candle_core::Var],
    grad_accum_steps: usize,
    device: &Device,
) -> Result<std::result::Result<(f32, DetachedHeadBackward), &'static str>> {
    chunked_head_backward_from_hidden_with_kl(
        model,
        final_hidden_3d,
        targets_flat,
        mask_vec,
        mask_sum,
        max_tgt,
        effective_sample_weight,
        trainable_vars,
        grad_accum_steps,
        None,
        device,
    )
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn chunked_head_backward_from_hidden_with_kl<M: ForwardCeGraph>(
    model: &M,
    final_hidden_3d: &candle_core::Tensor,
    targets_flat: &candle_core::Tensor,
    mask_vec: &[f32],
    mask_sum: f32,
    max_tgt: usize,
    effective_sample_weight: f64,
    trainable_vars: &[candle_core::Var],
    grad_accum_steps: usize,
    ref_hidden_2d_and_beta: Option<(&candle_core::Tensor, f64)>,
    device: &Device,
) -> Result<std::result::Result<(f32, DetachedHeadBackward), &'static str>> {
    let hidden_shape = final_hidden_3d.dims().to_vec();
    let final_hidden_2d = final_hidden_3d.flatten_to(1)?;
    let n_rows = final_hidden_2d.dim(0)?;
    let hidden_dtype = final_hidden_2d.dtype();
    let d_model = final_hidden_2d.dim(1)?;
    let accum = grad_accum_steps.max(1) as f64;
    let denom = mask_sum.max(1.0) as f64;
    let base_scale = (effective_sample_weight / (denom * accum)) as f32;
    let scale_coeff = if ref_hidden_2d_and_beta.is_some() {
        base_scale
    } else {
        -base_scale
    };
    let scale_t = candle_core::Tensor::new(&[scale_coeff], device)?;

    let mut checked_vocab = false;
    let mut unweighted_cost_sum = 0.0f64;
    let mut head_grads: Option<candle_core::backprop::GradStore> = None;
    let mut d_hidden_chunks: Vec<candle_core::Tensor> =
        Vec::with_capacity(n_rows.div_ceil(CE_ROW_CHUNK_SIZE));

    for start in (0..n_rows).step_by(CE_ROW_CHUNK_SIZE) {
        let end = (start + CE_ROW_CHUNK_SIZE).min(n_rows);
        let len = end - start;
        let mask_slice = &mask_vec[start..end];
        if mask_slice.iter().all(|&m| m == 0.0) {
            d_hidden_chunks.push(candle_core::Tensor::zeros(
                (len, d_model),
                hidden_dtype,
                device,
            )?);
            continue;
        }

        let targets_c = targets_flat.narrow(0, start, len)?;
        let lp_ref = if let Some((ref_h2d, _)) = ref_hidden_2d_and_beta {
            Some(eval_frozen_ref_chunk_log_softmax(
                model, ref_h2d, start, len,
            )?)
        } else {
            None
        };

        let h_slice = final_hidden_2d.narrow(0, start, len)?.contiguous()?;
        let h_var = candle_core::Var::from_tensor(&h_slice)?;
        let logits_c = model.head_forward_rows(h_var.as_tensor())?;
        if !checked_vocab {
            check_max_target_vocab(max_tgt, logits_c.dim(1)?)?;
            checked_vocab = true;
        }
        let sum_c = if let (Some(ref_lp), Some((_, kl_beta))) =
            (lp_ref.as_ref(), ref_hidden_2d_and_beta)
        {
            let cost_c =
                masked_chunk_nll_plus_kl_sum(&logits_c, &targets_c, mask_slice, ref_lp, kl_beta)?;
            let cost_val = scalar_f32(&cost_c)?;
            if !cost_val.is_finite() {
                let kind = if cost_val.is_nan() { "nan" } else { "inf" };
                return Ok(Err(kind));
            }
            unweighted_cost_sum += cost_val as f64;
            cost_c
        } else {
            let lp_sum = masked_chunk_logprob_sum(&logits_c, &targets_c, mask_slice)?;
            let sum_val = scalar_f32(&lp_sum)?;
            if !sum_val.is_finite() {
                let kind = if sum_val.is_nan() { "nan" } else { "inf" };
                return Ok(Err(kind));
            }
            unweighted_cost_sum += -(sum_val as f64);
            lp_sum
        };

        let chunk_loss = sum_c.broadcast_mul(&scale_t)?;
        let mut chunk_grads = chunk_loss.backward()?;
        let d_h_c = chunk_grads.remove(h_var.as_tensor()).ok_or_else(|| {
            anyhow::anyhow!(
                "chunked head backward: missing gradient for hidden chunk [{start}..{end}]"
            )
        })?;
        d_hidden_chunks.push(d_h_c);

        if let Some(ref mut acc) = head_grads {
            qlora_rs::accumulate_grads_for_vars(acc, &chunk_grads, trainable_vars)?;
            drop(chunk_grads);
        } else {
            chunk_grads.retain_vars(trainable_vars);
            head_grads = Some(chunk_grads);
        }

        drop(chunk_loss);
        drop(sum_c);
        drop(logits_c);
        drop(h_var);
        drop(h_slice);
        drop(lp_ref);
        model.sync_device()?;
    }

    let loss_scalar = (unweighted_cost_sum / denom) as f32;
    if !loss_scalar.is_finite() {
        let kind = if loss_scalar.is_nan() { "nan" } else { "inf" };
        return Ok(Err(kind));
    }
    let d_final_hidden = candle_core::Tensor::cat(&d_hidden_chunks, 0)?.reshape(hidden_shape)?;
    Ok(Ok((
        loss_scalar,
        DetachedHeadBackward {
            head_grads,
            d_final_hidden,
        },
    )))
}

pub(crate) fn checkpoint_segment_count<M: ForwardCeGraph>(
    config: &LoraTrainingConfig,
    model: &M,
) -> usize {
    gradient_checkpoint_segments(config, model.num_layers())
}

#[allow(clippy::too_many_arguments)]
fn run_masked_ce_with_head<M: ForwardCeGraph>(
    model: &M,
    ids: &[u32],
    packed_doc_ids: Option<&[u32]>,
    mask_vec: Vec<f32>,
    effective_sample_weight: f64,
    config: &LoraTrainingConfig,
    kl_beta: f64,
    head_mode: HeadCeMode<'_>,
    device: &Device,
) -> Result<MaskedCeForward<M::Segment>> {
    let ids_len = ids.len();
    let mask_sum: f32 = mask_vec.iter().copied().sum();
    if ids_len < 2 || mask_sum <= 0.0 || !mask_sum.is_finite() {
        return Ok(MaskedCeForward::NoSupervision);
    }

    let max_tgt = ids[1..].iter().copied().max().unwrap_or(0) as usize;
    let input_ids = candle_core::Tensor::new(&ids[..ids_len - 1], device)?.unsqueeze(0)?;
    let targets_flat = candle_core::Tensor::new(&ids[1..], device)?;
    let supervised_tokens = mask_vec.iter().filter(|&&w| w > 0.0).count() as u64;
    let theoretical_tokens = (ids_len.saturating_sub(1)) as u64;
    let ref_hidden_2d = if kl_beta > 0.0 {
        let h3 = qlora_rs::with_lora_disabled(|| {
            candle_core::with_no_grad(|| match packed_doc_ids {
                Some(doc_ids) => model.forward_packed_hidden_eager(&input_ids, doc_ids),
                None => model.forward_hidden_eager(&input_ids),
            })
        })?;
        Some(h3.flatten_to(1)?)
    } else {
        None
    };
    let ref_and_beta = ref_hidden_2d.as_ref().map(|h| (h, kl_beta));

    match head_mode {
        HeadCeMode::NoGradPreflight => {
            let hidden_3d = candle_core::with_no_grad(|| match packed_doc_ids {
                Some(doc_ids) => model.forward_packed_hidden_eager(&input_ids, doc_ids),
                None => model.forward_hidden_eager(&input_ids),
            })?;
            match chunked_head_nll_no_grad_with_kl(
                model,
                &hidden_3d,
                &targets_flat,
                &mask_vec,
                mask_sum,
                max_tgt,
                ref_and_beta,
            )? {
                HeadChunkNll::NonFinite { kind } => {
                    Ok(MaskedCeForward::NonFinite { kind, mask_sum })
                }
                HeadChunkNll::Finite(loss_scalar) => Ok(MaskedCeForward::Finite {
                    loss: None,
                    loss_scalar,
                    supervised_tokens,
                    theoretical_tokens,
                    syntax_weight_sum: mask_sum,
                    segments: None,
                    detached_head: None,
                }),
            }
        }
        HeadCeMode::EagerTape => {
            let hidden_3d = match packed_doc_ids {
                Some(doc_ids) => model.forward_packed_hidden_eager(&input_ids, doc_ids)?,
                None => model.forward_hidden_eager(&input_ids)?,
            };
            let hidden_2d = hidden_3d.flatten_to(1)?;
            let n_rows = hidden_2d.dim(0)?;
            let mut checked_vocab = false;
            let mut total: Option<candle_core::Tensor> = None;
            for start in (0..n_rows).step_by(CE_ROW_CHUNK_SIZE) {
                let end = (start + CE_ROW_CHUNK_SIZE).min(n_rows);
                let mask_slice = &mask_vec[start..end];
                if mask_slice.iter().all(|&m| m == 0.0) {
                    continue;
                }
                let len = end - start;
                let targets_c = targets_flat.narrow(0, start, len)?;
                let lp_ref = if let Some((ref_h2d, _)) = ref_and_beta {
                    Some(eval_frozen_ref_chunk_log_softmax(
                        model, ref_h2d, start, len,
                    )?)
                } else {
                    None
                };
                let h_slice = hidden_2d.narrow(0, start, len)?;
                let logits_c = model.head_forward_rows(&h_slice)?;
                if !checked_vocab {
                    check_max_target_vocab(max_tgt, logits_c.dim(1)?)?;
                    checked_vocab = true;
                }
                let sum_c = if let (Some(ref_lp), Some((_, beta))) = (lp_ref.as_ref(), ref_and_beta)
                {
                    masked_chunk_nll_plus_kl_sum(&logits_c, &targets_c, mask_slice, ref_lp, beta)?
                } else {
                    masked_chunk_logprob_sum(&logits_c, &targets_c, mask_slice)?
                };
                total = Some(match total {
                    Some(acc) => (acc + sum_c)?,
                    None => sum_c,
                });
            }
            let raw_sum = total
                .ok_or_else(|| anyhow::anyhow!("run_masked_ce_with_head: no active mask rows"))?;
            let denom = mask_sum.max(1.0) as f64;
            let unweighted = if ref_and_beta.is_some() {
                (raw_sum / denom)?
            } else {
                (raw_sum / denom)?.neg()?
            };
            let w_t = candle_core::Tensor::new(&[effective_sample_weight as f32], device)?;
            let loss = unweighted.broadcast_mul(&w_t)?;
            let loss_scalar = scalar_f32(&unweighted)?;
            if !loss_scalar.is_finite() {
                let kind = if loss_scalar.is_nan() { "nan" } else { "inf" };
                return Ok(MaskedCeForward::NonFinite { kind, mask_sum });
            }
            Ok(MaskedCeForward::Finite {
                loss: Some(loss),
                loss_scalar,
                supervised_tokens,
                theoretical_tokens,
                syntax_weight_sum: mask_sum,
                segments: None,
                detached_head: None,
            })
        }
        HeadCeMode::Checkpointed {
            trainable_vars,
            grad_accum_steps,
        } => {
            let n_segments = gradient_checkpoint_segments(config, model.num_layers());
            let (final_hidden_3d, segments) = match packed_doc_ids {
                Some(doc_ids) => model
                    .forward_checkpointed_packed_hidden_segments(&input_ids, doc_ids, n_segments)?,
                None => model.forward_checkpointed_hidden_segments(&input_ids, n_segments)?,
            };
            let res = chunked_head_backward_from_hidden_with_kl(
                model,
                &final_hidden_3d,
                &targets_flat,
                &mask_vec,
                mask_sum,
                max_tgt,
                effective_sample_weight,
                trainable_vars,
                grad_accum_steps,
                ref_and_beta,
                device,
            )?;
            drop(ref_hidden_2d);
            match res {
                Err(kind) => Ok(MaskedCeForward::NonFinite { kind, mask_sum }),
                Ok((loss_scalar, detached_head)) => Ok(MaskedCeForward::Finite {
                    loss: None,
                    loss_scalar,
                    supervised_tokens,
                    theoretical_tokens,
                    syntax_weight_sum: mask_sum,
                    segments: Some(segments),
                    detached_head: Some(detached_head),
                }),
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn token_norm_window_scale_reweights_length_bias() {
        let s_short = token_norm_window_scale(10.0, 100.0, 2);
        let s_long = token_norm_window_scale(90.0, 100.0, 2);
        assert!((s_short - 0.2).abs() < 1e-6);
        assert!((s_long - 1.8).abs() < 1e-6);
        assert!((s_short + s_long - 2.0).abs() < 1e-6);
        assert!((token_norm_window_scale(0.0, 100.0, 2) - 1.0).abs() < 1e-6);
        assert!((token_norm_window_scale(10.0, 0.0, 2) - 1.0).abs() < 1e-6);
        assert!((token_norm_window_scale(10.0, 100.0, 0) - 1.0).abs() < 1e-6);
    }

    #[test]
    fn packed_mask_zeroes_cross_document_boundary() {
        let doc0_ids = [10u32, 11, 12, 13];
        let doc1_ids = [20u32, 21, 22];
        let samples = [
            PackedSampleRef {
                ids: &doc0_ids,
                prefix_len: 2,
                trunc_offset: 0,
                sample_weight: 1.0,
                token_weights: None,
            },
            PackedSampleRef {
                ids: &doc1_ids,
                prefix_len: 1,
                trunc_offset: 0,
                sample_weight: 1.0,
                token_weights: None,
            },
        ];

        let (ids, doc_ids, mask, unweighted_sum, weighted_sum) =
            build_packed_mask_and_doc_ids(&samples, 0);
        assert_eq!(ids, vec![10, 11, 12, 13, 20, 21, 22]);
        assert_eq!(doc_ids, vec![0, 0, 0, 0, 1, 1, 1]);
        assert!((unweighted_sum - 4.0).abs() < 1e-6);
        assert!((weighted_sum - 4.0).abs() < 1e-6);
        assert_eq!(mask, vec![0.0, 1.0, 1.0, 0.0, 1.0, 1.0]);
    }

    #[test]
    fn packed_mask_preserves_heterogeneous_sample_weights() {
        let doc0_ids = [1u32, 2, 3];
        let doc1_ids = [4u32, 5, 6, 7, 8];
        let samples = [
            PackedSampleRef {
                ids: &doc0_ids,
                prefix_len: 0,
                trunc_offset: 0,
                sample_weight: 1.0,
                token_weights: None,
            },
            PackedSampleRef {
                ids: &doc1_ids,
                prefix_len: 0,
                trunc_offset: 0,
                sample_weight: 3.0,
                token_weights: None,
            },
        ];

        let (_ids, _doc_ids, mask, unweighted_sum, weighted_sum) =
            build_packed_mask_and_doc_ids(&samples, 0);
        assert!((unweighted_sum - 6.0).abs() < 1e-6);
        assert!((weighted_sum - 14.0).abs() < 1e-6);
        assert_eq!(mask, vec![1.0, 1.0, 0.0, 3.0, 3.0, 3.0, 3.0]);
    }

    #[test]
    fn flush_pending_grads_steps_trailing_partial_window() {
        let mut cfg = qlora_rs::training::QLoraTrainingConfig::default();
        cfg.adapter_config.gradient_accumulation_steps = 4;
        cfg.adapter_config.weight_decay = 0.0;
        cfg.adapter_config.max_grad_norm = None;
        let mut trainer = qlora_rs::training::QLoraTrainer::new(cfg, Device::Cpu);
        let w = trainer
            .var_builder()
            .get_with_hints(1, "w", candle_nn::Init::Const(1.0))
            .unwrap();
        trainer.init_optimizer(&[]).unwrap();

        let scalar = |t: &candle_core::Tensor| -> f32 {
            t.flatten_all().unwrap().to_vec1::<f32>().unwrap()[0]
        };
        let before = scalar(&w);
        assert_eq!(trainer.pending_accumulation_steps(), 0);

        trainer
            .backward_step(&w.affine(2.0, 0.0).unwrap().sum_all().unwrap())
            .unwrap();
        assert_eq!(trainer.pending_accumulation_steps(), 1);
        assert!(
            (scalar(&w) - before).abs() < 1e-9,
            "optimizer must not step before accumulation window closes"
        );

        let flushed = trainer.flush_pending_grads(true).unwrap();
        assert!(
            flushed,
            "expected pending grads to trigger an optimizer step"
        );
        assert_eq!(trainer.pending_accumulation_steps(), 0);
        assert!(
            scalar(&w) < before - 1e-6,
            "flush_pending_grads did not update weight: before={before}, after={}",
            scalar(&w)
        );
        assert!(!trainer.flush_pending_grads(true).unwrap());
    }

    #[test]
    fn chunked_masked_ce_matches_dense_loss_and_logits_grad() {
        let dev = Device::Cpu;
        let rows = 600usize;
        let vocab = 37usize;
        let logits_data: Vec<f32> = (0..(rows * vocab))
            .map(|i| (((i * 17 + 3) % 97) as f32 - 48.0) * 0.05)
            .collect();
        let logits_base = candle_core::Tensor::from_vec(logits_data, (rows, vocab), &dev).unwrap();
        let targets_data: Vec<u32> = (0..rows).map(|i| ((i * 7 + 5) % vocab) as u32).collect();
        let targets = candle_core::Tensor::from_vec(targets_data, rows, &dev).unwrap();
        let mask_vec: Vec<f32> = (0..rows)
            .map(|i| {
                if i < 280 {
                    0.0
                } else {
                    ((i % 5) as f32 + 1.0) * 0.25
                }
            })
            .collect();
        let mask_sum: f32 = mask_vec.iter().sum();

        let v_dense = candle_core::Var::from_tensor(&logits_base).unwrap();
        let mask_t = candle_core::Tensor::from_slice(&mask_vec, rows, &dev).unwrap();
        let dense_loss = (candle_nn::ops::log_softmax(v_dense.as_tensor(), 1)
            .unwrap()
            .gather(&targets.unsqueeze(1).unwrap(), 1)
            .unwrap()
            .flatten_all()
            .unwrap()
            .broadcast_mul(&mask_t)
            .unwrap()
            .sum_all()
            .unwrap()
            / mask_t.sum_all().unwrap())
        .unwrap()
        .neg()
        .unwrap();
        let grads_dense = dense_loss.backward().unwrap();

        let v_chunk = candle_core::Var::from_tensor(&logits_base).unwrap();
        let chunk_sum = chunked_masked_cross_entropy_sum(
            v_chunk.as_tensor(),
            &targets,
            &mask_vec,
            CE_ROW_CHUNK_SIZE,
        )
        .unwrap();
        let chunk_loss = (chunk_sum / (mask_sum as f64)).unwrap().neg().unwrap();
        let grads_chunk = chunk_loss.backward().unwrap();

        let d_s = dense_loss.to_scalar::<f32>().unwrap();
        let c_s = chunk_loss.to_scalar::<f32>().unwrap();
        assert!(
            (d_s - c_s).abs() < 1e-5,
            "loss mismatch: dense={d_s}, chunked={c_s}"
        );

        let gd = grads_dense
            .get(v_dense.as_tensor())
            .unwrap()
            .flatten_all()
            .unwrap()
            .to_vec1::<f32>()
            .unwrap();
        let gc = grads_chunk
            .get(v_chunk.as_tensor())
            .unwrap()
            .flatten_all()
            .unwrap()
            .to_vec1::<f32>()
            .unwrap();
        for (i, (&a, &b)) in gd.iter().zip(gc.iter()).enumerate() {
            assert!(
                (a - b).abs() < 1e-5,
                "grad mismatch at {i}: dense={a}, chunked={b}"
            );
        }
    }

    #[test]
    fn gradient_checkpoint_segments_auto_scales_and_honors_env_override() {
        assert_eq!(gradient_checkpoint_segments_with(None, 0), 4);
        assert_eq!(gradient_checkpoint_segments_with(None, 36), 4);
        assert_eq!(gradient_checkpoint_segments_with(None, 48), 24);
        assert_eq!(gradient_checkpoint_segments_with(None, 64), 32);

        // Explicit `VOX_MENS_GC_SEGMENTS` override wins across all layer counts.
        assert_eq!(gradient_checkpoint_segments_with(Some("12"), 64), 12);
        assert_eq!(gradient_checkpoint_segments_with(Some(" 8 "), 0), 8);
        // Invalid/zero env values fall back to layer-based scaling.
        assert_eq!(gradient_checkpoint_segments_with(Some("0"), 64), 32);
        assert_eq!(gradient_checkpoint_segments_with(Some("invalid"), 36), 4);
    }

    #[test]
    fn detached_chunked_head_matches_eager_and_nograd_across_multiple_chunks() {
        use candle_core::{DType, Tensor, Var};
        struct ToySeg {
            input: Tensor,
            start: usize,
            end: usize,
        }
        struct ToyModel {
            embed: Tensor,
            layers: Vec<Var>,
            lm_head: Var,
        }
        impl ToyModel {
            fn apply_layers(&self, h: &Tensor, start: usize, end: usize) -> Tensor {
                let mut cur = h.clone();
                for w in &self.layers[start..end] {
                    let delta = cur.broadcast_matmul(w.as_tensor()).unwrap().tanh().unwrap();
                    cur = (&cur + &delta).unwrap();
                }
                cur
            }
            fn recompute(&self, seg: &ToySeg) -> (Var, Tensor) {
                let iv = Var::from_tensor(&seg.input).unwrap();
                let out = self.apply_layers(iv.as_tensor(), seg.start, seg.end);
                (iv, out)
            }
        }
        impl ForwardCeGraph for ToyModel {
            type Segment = ToySeg;

            fn forward_hidden_eager(&self, input_ids: &Tensor) -> Result<Tensor> {
                let (b, s) = input_ids.dims2()?;
                let d = self.embed.dim(1)?;
                let x = self
                    .embed
                    .index_select(&input_ids.flatten_all()?, 0)?
                    .reshape((b, s, d))?;
                Ok(self.apply_layers(&x, 0, self.layers.len()))
            }

            fn forward_packed_hidden_eager(
                &self,
                input_ids: &Tensor,
                _doc_ids: &[u32],
            ) -> Result<Tensor> {
                self.forward_hidden_eager(input_ids)
            }

            fn forward_checkpointed_hidden_segments(
                &self,
                input_ids: &Tensor,
                n_segments: usize,
            ) -> Result<(Tensor, Vec<Self::Segment>)> {
                let (b, s) = input_ids.dims2()?;
                let d = self.embed.dim(1)?;
                let x = self
                    .embed
                    .index_select(&input_ids.flatten_all()?, 0)?
                    .reshape((b, s, d))?;
                let mut segs = Vec::new();
                let mut cur = x.detach();
                let n = self.layers.len();
                let segs_n = n_segments.clamp(1, n);
                let base = n / segs_n;
                let rem = n % segs_n;
                let mut idx = 0;
                for i in 0..segs_n {
                    let end = idx + base + usize::from(i < rem);
                    segs.push(ToySeg {
                        input: cur.clone(),
                        start: idx,
                        end,
                    });
                    cur = candle_core::with_no_grad(|| {
                        candle_core::Result::Ok(self.apply_layers(&cur, idx, end))
                    })?
                    .detach();
                    idx = end;
                }
                Ok((cur, segs))
            }

            fn forward_checkpointed_packed_hidden_segments(
                &self,
                input_ids: &Tensor,
                _doc_ids: &[u32],
                n_segments: usize,
            ) -> Result<(Tensor, Vec<Self::Segment>)> {
                self.forward_checkpointed_hidden_segments(input_ids, n_segments)
            }

            fn head_forward_rows(&self, hidden_2d: &Tensor) -> Result<Tensor> {
                Ok(hidden_2d.matmul(self.lm_head.as_tensor())?)
            }

            fn num_layers(&self) -> usize {
                self.layers.len()
            }
        }

        let dev = Device::Cpu;
        let d = 6usize;
        let vocab = 19usize;
        let embed_vec: Vec<f32> = (0..(vocab * d))
            .map(|i| (((i * 13 + 7) % 53) as f32 - 26.0) * 0.04)
            .collect();
        let l0_vec: Vec<f32> = (0..(d * d))
            .map(|i| (((i * 11 + 1) % 31) as f32 - 15.0) * 0.03)
            .collect();
        let l1_vec: Vec<f32> = (0..(d * d))
            .map(|i| (((i * 17 + 5) % 37) as f32 - 18.0) * 0.03)
            .collect();
        let head_vec: Vec<f32> = (0..(d * vocab))
            .map(|i| (((i * 19 + 3) % 41) as f32 - 20.0) * 0.04)
            .collect();

        let l0 = Var::from_tensor(&Tensor::from_vec(l0_vec, (d, d), &dev).unwrap()).unwrap();
        let l1 = Var::from_tensor(&Tensor::from_vec(l1_vec, (d, d), &dev).unwrap()).unwrap();
        let lm_head =
            Var::from_tensor(&Tensor::from_vec(head_vec, (d, vocab), &dev).unwrap()).unwrap();
        let model = ToyModel {
            embed: Tensor::from_vec(embed_vec, (vocab, d), &dev).unwrap(),
            layers: vec![l0.clone(), l1.clone()],
            lm_head: lm_head.clone(),
        };

        let seq_tokens = 601usize;
        let ids: Vec<u32> = (0..seq_tokens)
            .map(|i| ((i * 7 + 3) % vocab) as u32)
            .collect();
        let prefix_len = 270usize; // > 256 -> chunk 0 completely skipped, chunks 1 & 2 active
        let sample_weight = 1.75f64;
        let grad_accum_steps = 3usize;
        let cfg = LoraTrainingConfig {
            qlora_ce_last_k: 0,
            ..Default::default()
        };

        // 1. Eager reference
        let eager_res = forward_masked_ce(
            &model,
            &ids,
            prefix_len,
            0,
            sample_weight,
            None,
            &cfg,
            HeadCeMode::EagerTape,
            &dev,
        )
        .unwrap();
        let (eager_loss_scalar, eager_grads) = match eager_res {
            MaskedCeForward::Finite {
                loss: Some(loss),
                loss_scalar,
                ..
            } => {
                let scale = Tensor::new(1.0f32 / grad_accum_steps as f32, &dev).unwrap();
                let scaled = loss.broadcast_mul(&scale).unwrap();
                (loss_scalar, scaled.backward().unwrap())
            }
            _ => panic!("expected Finite EagerTape"),
        };

        // 2. NoGradPreflight loss must match
        let preflight_res = forward_masked_ce(
            &model,
            &ids,
            prefix_len,
            0,
            sample_weight,
            None,
            &cfg,
            HeadCeMode::NoGradPreflight,
            &dev,
        )
        .unwrap();
        let preflight_loss_scalar = match preflight_res {
            MaskedCeForward::Finite {
                loss: None,
                detached_head: None,
                segments: None,
                loss_scalar,
                ..
            } => loss_scalar,
            _ => panic!("expected Finite NoGradPreflight"),
        };
        assert!((eager_loss_scalar - preflight_loss_scalar).abs() < 1e-5);

        // 3. Detached-boundary chunked head + segment recompute backward
        let trainable_vars = vec![l0.clone(), l1.clone(), lm_head.clone()];
        let ckpt_res = forward_masked_ce(
            &model,
            &ids,
            prefix_len,
            0,
            sample_weight,
            None,
            &cfg,
            HeadCeMode::Checkpointed {
                trainable_vars: &trainable_vars,
                grad_accum_steps,
            },
            &dev,
        )
        .unwrap();
        let (ckpt_loss_scalar, mut grads, mut upstream, segments) = match ckpt_res {
            MaskedCeForward::Finite {
                loss: None,
                loss_scalar,
                segments: Some(segs),
                detached_head: Some(dh),
                ..
            } => (
                loss_scalar,
                dh.head_grads.unwrap_or_else(|| {
                    Tensor::zeros((), DType::F32, &dev)
                        .unwrap()
                        .backward()
                        .unwrap()
                }),
                dh.d_final_hidden,
                segs,
            ),
            _ => panic!("expected Finite Checkpointed"),
        };
        assert!((eager_loss_scalar - ckpt_loss_scalar).abs() < 1e-5);
        for seg in segments.into_iter().rev() {
            let (iv, seg_out) = model.recompute(&seg);
            let mut sg = qlora_rs::backward_from_cotangent(&seg_out, &upstream).unwrap();
            upstream = sg.remove(iv.as_tensor()).unwrap();
            qlora_rs::accumulate_grads_for_vars(&mut grads, &sg, &trainable_vars).unwrap();
        }
        let _ = upstream;

        for (name, var) in [("l0", &l0), ("l1", &l1), ("lm_head", &lm_head)] {
            let g_ref = eager_grads
                .get(var.as_tensor())
                .unwrap()
                .flatten_all()
                .unwrap()
                .to_vec1::<f32>()
                .unwrap();
            let g_got = grads
                .get(var.as_tensor())
                .unwrap()
                .flatten_all()
                .unwrap()
                .to_vec1::<f32>()
                .unwrap();
            let max_diff = g_ref
                .iter()
                .zip(g_got.iter())
                .map(|(a, b)| (a - b).abs())
                .fold(0.0f32, f32::max);
            assert!(
                max_diff < 1e-5,
                "detached chunked head grad mismatch for {name}: max_diff={max_diff}"
            );
        }
    }

    #[test]
    fn qlora_with_lora_disabled_bypasses_all_entrypoints_and_unwinds() {
        use candle_core::{DType, Tensor};
        use qlora_rs::quantization::ComputeDType;
        use qlora_rs::{QLoraConfig, QuantizedLinear};

        let mut qcfg = QLoraConfig::preset_all_bf16(4, 8);
        qcfg.quantization.compute_dtype = ComputeDType::F32;
        let dev = Device::Cpu;
        let (out_f, in_f, rank) = (24usize, 24usize, 4usize);

        let w_vec: Vec<f32> = (0..(out_f * in_f))
            .map(|i| (((i * 23 + 7) % 97) as f32 - 48.0) * 0.01)
            .collect();
        let a_vec: Vec<f32> = (0..(rank * in_f))
            .map(|i| (((i * 11 + 3) % 41) as f32 - 20.0) * 0.05)
            .collect();
        let b_vec: Vec<f32> = (0..(out_f * rank))
            .map(|i| (((i * 19 + 5) % 31) as f32 - 15.0) * 0.05)
            .collect();
        let w = Tensor::from_vec(w_vec, (out_f, in_f), &dev).unwrap();
        let a = Tensor::from_vec(a_vec, (rank, in_f), &dev).unwrap();
        let b = Tensor::from_vec(b_vec, (out_f, rank), &dev).unwrap();

        let base = QuantizedLinear::from_weight_frozen(&w, None, &qcfg, &dev).unwrap();
        let adapted =
            QuantizedLinear::from_weight_with_lora(&w, None, &a, &b, 2.0, &qcfg, &dev).unwrap();
        let x = Tensor::ones(&[3, in_f], DType::F32, &dev).unwrap();

        assert!(!qlora_rs::is_lora_disabled());
        let diff_active = (&adapted.forward(&x).unwrap() - &base.forward(&x).unwrap())
            .unwrap()
            .abs()
            .unwrap()
            .flatten_all()
            .unwrap()
            .max(0)
            .unwrap()
            .to_scalar::<f32>()
            .unwrap();
        assert!(diff_active > 1e-2);

        qlora_rs::with_lora_disabled(|| {
            assert!(qlora_rs::is_lora_disabled());
            for (name, got, want) in [
                (
                    "forward",
                    adapted.forward(&x).unwrap(),
                    base.forward(&x).unwrap(),
                ),
                (
                    "forward_padded_gemm",
                    adapted.forward_padded_gemm(&x, 8).unwrap(),
                    base.forward_padded_gemm(&x, 8).unwrap(),
                ),
                (
                    "forward_f32_head",
                    adapted.forward_f32_head(&x).unwrap(),
                    base.forward_f32_head(&x).unwrap(),
                ),
            ] {
                let err = (&got - &want)
                    .unwrap()
                    .abs()
                    .unwrap()
                    .flatten_all()
                    .unwrap()
                    .max(0)
                    .unwrap()
                    .to_scalar::<f32>()
                    .unwrap();
                assert_eq!(
                    err, 0.0,
                    "{name} leaked LoRA delta under with_lora_disabled"
                );
            }
        });
        assert!(!qlora_rs::is_lora_disabled());

        let caught = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            qlora_rs::with_lora_disabled(|| {
                panic!("unwind check");
            });
        }));
        assert!(caught.is_err());
        assert!(!qlora_rs::is_lora_disabled());
    }

    #[test]
    fn kl_beta_matches_eager_checkpointed_nograd_and_packed_on_qlora_graph() {
        use candle_core::{DType, Tensor, Var};
        use candle_nn::{VarBuilder, VarMap};
        use qlora_rs::quantization::ComputeDType;
        use qlora_rs::{QLoraConfig, QuantizedLinear};

        struct QSeg {
            input: Tensor,
            idx: usize,
        }
        struct QModel {
            embed: Tensor,
            layers: Vec<QuantizedLinear>,
            lm_head: QuantizedLinear,
        }
        impl QModel {
            fn apply_layer(&self, h: &Tensor, idx: usize) -> Result<Tensor> {
                let delta = self.layers[idx].forward(h)?.tanh()?;
                Ok((h + delta)?)
            }
            fn recompute(&self, seg: &QSeg) -> (Var, Tensor) {
                let iv = Var::from_tensor(&seg.input).unwrap();
                let out = self.apply_layer(iv.as_tensor(), seg.idx).unwrap();
                (iv, out)
            }
        }
        impl ForwardCeGraph for QModel {
            type Segment = QSeg;
            fn forward_hidden_eager(&self, input_ids: &Tensor) -> Result<Tensor> {
                let (b, s) = input_ids.dims2()?;
                let d = self.embed.dim(1)?;
                let mut cur = self
                    .embed
                    .index_select(&input_ids.flatten_all()?, 0)?
                    .reshape((b, s, d))?;
                for i in 0..self.layers.len() {
                    cur = self.apply_layer(&cur, i)?;
                }
                Ok(cur)
            }
            fn forward_packed_hidden_eager(
                &self,
                input_ids: &Tensor,
                _doc_ids: &[u32],
            ) -> Result<Tensor> {
                self.forward_hidden_eager(input_ids)
            }
            fn forward_checkpointed_hidden_segments(
                &self,
                input_ids: &Tensor,
                _n_segments: usize,
            ) -> Result<(Tensor, Vec<Self::Segment>)> {
                let (b, s) = input_ids.dims2()?;
                let d = self.embed.dim(1)?;
                let mut cur = self
                    .embed
                    .index_select(&input_ids.flatten_all()?, 0)?
                    .reshape((b, s, d))?
                    .detach();
                let mut segs = Vec::new();
                for i in 0..self.layers.len() {
                    segs.push(QSeg {
                        input: cur.clone(),
                        idx: i,
                    });
                    cur = candle_core::with_no_grad(|| self.apply_layer(&cur, i))?.detach();
                }
                Ok((cur, segs))
            }
            fn forward_checkpointed_packed_hidden_segments(
                &self,
                input_ids: &Tensor,
                _doc_ids: &[u32],
                n_segments: usize,
            ) -> Result<(Tensor, Vec<Self::Segment>)> {
                self.forward_checkpointed_hidden_segments(input_ids, n_segments)
            }
            fn head_forward_rows(&self, hidden_2d: &Tensor) -> Result<Tensor> {
                Ok(self.lm_head.forward_f32_head(hidden_2d)?)
            }
            fn num_layers(&self) -> usize {
                self.layers.len()
            }
        }

        let dev = Device::Cpu;
        let d = 16usize;
        let vocab = 24usize;
        let mut qcfg = QLoraConfig::preset_all_bf16(4, 8);
        qcfg.quantization.compute_dtype = ComputeDType::F32;

        let varmap = VarMap::new();
        let vb = VarBuilder::from_varmap(&varmap, DType::F32, &dev);
        let mk_w = |rows: usize, cols: usize, salt: usize| -> Tensor {
            let v: Vec<f32> = (0..(rows * cols))
                .map(|i| (((i * 17 + salt) % 61) as f32 - 30.0) * 0.03)
                .collect();
            Tensor::from_vec(v, (rows, cols), &dev).unwrap()
        };
        let mut l0 =
            QuantizedLinear::from_weight_with_varbuilder(&mk_w(d, d, 3), None, &qcfg, vb.pp("l0"))
                .unwrap();
        let mut l1 =
            QuantizedLinear::from_weight_with_varbuilder(&mk_w(d, d, 9), None, &qcfg, vb.pp("l1"))
                .unwrap();
        let mut head = QuantizedLinear::from_weight_with_varbuilder(
            &mk_w(vocab, d, 15),
            None,
            &qcfg,
            vb.pp("head"),
        )
        .unwrap();
        // Activate non-zero LoRA B matrices so policy != frozen reference!
        let _ = l0.lora_mut();
        let _ = l1.lora_mut();
        let _ = head.lora_mut();
        for var in varmap.all_vars() {
            let shape = var.as_tensor().dims().to_vec();
            let n: usize = shape.iter().product();
            let vals: Vec<f32> = (0..n)
                .map(|i| (((i * 13 + 5) % 29) as f32 - 14.0) * 0.04)
                .collect();
            var.set(&Tensor::from_vec(vals, shape, &dev).unwrap())
                .unwrap();
        }

        let model = QModel {
            embed: mk_w(vocab, d, 21),
            layers: vec![l0, l1],
            lm_head: head,
        };
        let trainable_vars = varmap.all_vars();

        let ids: Vec<u32> = (0..310).map(|i| ((i * 5 + 1) % vocab) as u32).collect();
        let cfg_no_kl = LoraTrainingConfig {
            qlora_ce_last_k: 0,
            kl_beta: 0.0,
            ..Default::default()
        };
        let cfg_kl = LoraTrainingConfig {
            qlora_ce_last_k: 0,
            kl_beta: 0.2,
            ..Default::default()
        };

        let base_nll = match forward_masked_ce(
            &model,
            &ids,
            32,
            0,
            1.5,
            None,
            &cfg_no_kl,
            HeadCeMode::NoGradPreflight,
            &dev,
        )
        .unwrap()
        {
            MaskedCeForward::Finite { loss_scalar, .. } => loss_scalar,
            _ => panic!("expected finite"),
        };

        let preflight_kl = match forward_masked_ce(
            &model,
            &ids,
            32,
            0,
            1.5,
            None,
            &cfg_kl,
            HeadCeMode::NoGradPreflight,
            &dev,
        )
        .unwrap()
        {
            MaskedCeForward::Finite { loss_scalar, .. } => loss_scalar,
            _ => panic!("expected finite"),
        };
        // Nonnegative k3 KL with policy != reference must strictly increase objective over pure NLL.
        assert!(
            preflight_kl > base_nll + 1e-5,
            "expected kl_beta > 0 to add positive k3 KL penalty: base={base_nll}, kl={preflight_kl}"
        );

        let grad_accum_steps = 2usize;
        let (eager_scalar, eager_grads) = match forward_masked_ce(
            &model,
            &ids,
            32,
            0,
            1.5,
            None,
            &cfg_kl,
            HeadCeMode::EagerTape,
            &dev,
        )
        .unwrap()
        {
            MaskedCeForward::Finite {
                loss: Some(loss),
                loss_scalar,
                ..
            } => {
                let s = Tensor::new(1.0f32 / grad_accum_steps as f32, &dev).unwrap();
                (
                    loss_scalar,
                    loss.broadcast_mul(&s).unwrap().backward().unwrap(),
                )
            }
            _ => panic!("expected eager finite"),
        };
        assert!((eager_scalar - preflight_kl).abs() < 1e-5);

        let (ckpt_scalar, mut ckpt_grads, mut upstream, segs) = match forward_masked_ce(
            &model,
            &ids,
            32,
            0,
            1.5,
            None,
            &cfg_kl,
            HeadCeMode::Checkpointed {
                trainable_vars: &trainable_vars,
                grad_accum_steps,
            },
            &dev,
        )
        .unwrap()
        {
            MaskedCeForward::Finite {
                loss_scalar,
                segments: Some(segs),
                detached_head: Some(dh),
                ..
            } => (loss_scalar, dh.head_grads.unwrap(), dh.d_final_hidden, segs),
            _ => panic!("expected ckpt finite"),
        };
        assert!((ckpt_scalar - eager_scalar).abs() < 1e-5);

        for seg in segs.into_iter().rev() {
            let (iv, out) = model.recompute(&seg);
            let mut sg = qlora_rs::backward_from_cotangent(&out, &upstream).unwrap();
            upstream = sg.remove(iv.as_tensor()).unwrap();
            qlora_rs::accumulate_grads_for_vars(&mut ckpt_grads, &sg, &trainable_vars).unwrap();
        }

        for (idx, var) in trainable_vars.iter().enumerate() {
            let ge = eager_grads
                .get(var.as_tensor())
                .unwrap()
                .flatten_all()
                .unwrap()
                .to_vec1::<f32>()
                .unwrap();
            let gc = ckpt_grads
                .get(var.as_tensor())
                .unwrap()
                .flatten_all()
                .unwrap()
                .to_vec1::<f32>()
                .unwrap();
            let max_diff = ge
                .iter()
                .zip(gc.iter())
                .map(|(a, b)| (a - b).abs())
                .fold(0.0f32, f32::max);
            assert!(
                max_diff < 1e-4,
                "kl_beta EagerTape vs Checkpointed grad mismatch on var[{idx}]: {max_diff}"
            );
        }

        // Packed SFT parity with kl_beta > 0
        let s1 = PackedSampleRef {
            ids: &ids[..140],
            prefix_len: 16,
            trunc_offset: 0,
            sample_weight: 1.0,
            token_weights: None,
        };
        let s2 = PackedSampleRef {
            ids: &ids[140..290],
            prefix_len: 20,
            trunc_offset: 0,
            sample_weight: 1.25,
            token_weights: None,
        };
        let packed_samples = [s1, s2];
        let packed_eager = match forward_packed_masked_ce(
            &model,
            &packed_samples,
            1.0,
            &cfg_kl,
            HeadCeMode::EagerTape,
            &dev,
        )
        .unwrap()
        {
            MaskedCeForward::Finite { loss_scalar, .. } => loss_scalar,
            _ => panic!("expected packed eager"),
        };
        let packed_ckpt = match forward_packed_masked_ce(
            &model,
            &packed_samples,
            1.0,
            &cfg_kl,
            HeadCeMode::Checkpointed {
                trainable_vars: &trainable_vars,
                grad_accum_steps: 1,
            },
            &dev,
        )
        .unwrap()
        {
            MaskedCeForward::Finite { loss_scalar, .. } => loss_scalar,
            _ => panic!("expected packed ckpt"),
        };
        assert!((packed_eager - packed_ckpt).abs() < 1e-5);
    }

    #[test]
    fn build_token_mask_vec_shifts_token_weights_to_causal_target_and_counts_unweighted_supervised_tokens()
     {
        // Sequence: [t0, t1, t2, t3, t4], prefix_len = 2.
        // Causal prediction slots:
        //   slot 0: t0 -> t1 (masked prompt, 0.0)
        //   slot 1: t1 -> t2 (supervised, tw[2] = 1.0)
        //   slot 2: t2 -> t3 (supervised, tw[3] = 3.5)
        //   slot 3: t3 -> t4 (supervised, tw[4] = 1.0)
        let tw = [1.0f32, 1.0, 1.0, 3.5, 1.0];
        let mask = build_token_mask_vec(5, 2, 0, Some(&tw), 0);
        assert_eq!(mask, vec![0.0, 1.0, 3.5, 1.0]);

        let dev = candle_core::Device::Cpu;
        struct MiniCeGraph {
            embed: candle_core::Tensor,
            head: candle_core::Var,
        }
        impl ForwardCeGraph for MiniCeGraph {
            type Segment = candle_core::Tensor;
            fn forward_hidden_eager(
                &self,
                input_ids: &candle_core::Tensor,
            ) -> Result<candle_core::Tensor> {
                let (b, s) = input_ids.dims2()?;
                let d = self.embed.dim(1)?;
                Ok(self
                    .embed
                    .index_select(&input_ids.flatten_all()?, 0)?
                    .reshape((b, s, d))?)
            }
            fn forward_packed_hidden_eager(
                &self,
                input_ids: &candle_core::Tensor,
                _doc_ids: &[u32],
            ) -> Result<candle_core::Tensor> {
                self.forward_hidden_eager(input_ids)
            }
            fn forward_checkpointed_hidden_segments(
                &self,
                input_ids: &candle_core::Tensor,
                _n_segments: usize,
            ) -> Result<(candle_core::Tensor, Vec<Self::Segment>)> {
                let h = self.forward_hidden_eager(input_ids)?;
                Ok((h.detach(), vec![h.detach()]))
            }
            fn forward_checkpointed_packed_hidden_segments(
                &self,
                input_ids: &candle_core::Tensor,
                _doc_ids: &[u32],
                n_segments: usize,
            ) -> Result<(candle_core::Tensor, Vec<Self::Segment>)> {
                self.forward_checkpointed_hidden_segments(input_ids, n_segments)
            }
            fn head_forward_rows(
                &self,
                hidden_2d: &candle_core::Tensor,
            ) -> Result<candle_core::Tensor> {
                Ok(hidden_2d.matmul(self.head.as_tensor())?)
            }
            fn num_layers(&self) -> usize {
                1
            }
        }
        let embed = candle_core::Tensor::ones((16, 8), candle_core::DType::F32, &dev).unwrap();
        let head = candle_core::Var::from_tensor(
            &candle_core::Tensor::ones((8, 16), candle_core::DType::F32, &dev).unwrap(),
        )
        .unwrap();
        let trainable_vars = vec![head.clone()];
        let model = MiniCeGraph { embed, head };
        let cfg = LoraTrainingConfig::default();
        let ids = [1u32, 2, 3, 4, 5];

        for mode in [
            HeadCeMode::NoGradPreflight,
            HeadCeMode::EagerTape,
            HeadCeMode::Checkpointed {
                trainable_vars: &trainable_vars,
                grad_accum_steps: 1,
            },
        ] {
            match forward_masked_ce(&model, &ids, 2, 0, 1.0, Some(&tw), &cfg, mode, &dev).unwrap() {
                MaskedCeForward::Finite {
                    supervised_tokens,
                    syntax_weight_sum,
                    ..
                } => {
                    assert_eq!(
                        supervised_tokens, 3,
                        "supervised_tokens must report unweighted active target count (3), not weighted mask_sum"
                    );
                    assert!((syntax_weight_sum - 5.5).abs() < 1e-5);
                }
                _ => panic!("expected Finite"),
            }
        }

        // Verify supervised_mask_sum_preview and forward_packed_masked_ce preserve
        // per-document self-normalization under --diff-focus-weight (WARNING-03).
        let preview = supervised_mask_sum_preview(5, 2, 0, Some(&tw), 0);
        assert!(
            (preview - 3.0).abs() < 1e-6,
            "supervised_mask_sum_preview must equal unweighted active token count (3.0), got {preview}"
        );
        let anchor_ids = [6u32, 7, 8, 9, 10];
        let packed_samples = [
            PackedSampleRef {
                ids: &ids,
                prefix_len: 2,
                trunc_offset: 0,
                sample_weight: 1.0,
                token_weights: Some(&tw),
            },
            PackedSampleRef {
                ids: &anchor_ids,
                prefix_len: 2,
                trunc_offset: 0,
                sample_weight: 1.0,
                token_weights: None,
            },
        ];
        let packed_boosted = forward_packed_masked_ce(
            &model,
            &packed_samples,
            1.0,
            &cfg,
            HeadCeMode::NoGradPreflight,
            &dev,
        )
        .unwrap();
        match packed_boosted {
            MaskedCeForward::Finite {
                supervised_tokens,
                syntax_weight_sum,
                ..
            } => {
                assert_eq!(supervised_tokens, 6);
                assert!(
                    (syntax_weight_sum - 6.0).abs() < 1e-5,
                    "packed forward must normalize per-doc active weights to unweighted token count (6.0), got {syntax_weight_sum}"
                );
            }
            _ => panic!("expected Finite packed forward"),
        }
    }
}
