//! Monolithic Odds-Ratio Preference Optimization (ORPO) forward & scalar chain rule.
//!
//! Computes:
//! `L_ORPO = NLL(chosen) + lambda * (-ln sigmoid(log_odds(chosen) - log_odds(rejected)))`
//! using assistant-only length-normalized sequence log-probs, with zero reference model in VRAM.

use anyhow::Result;
use candle_core::Device;

use super::forward::{
    ForwardCeGraph, HeadCeMode, HeadChunkNll, build_token_mask_vec, checkpoint_segment_count,
    chunked_head_backward_from_hidden, chunked_head_nll_no_grad, forward_masked_ce_with_kl,
};
use super::types::{DetachedHeadBackward, MaskedCeForward};
use crate::config::LoraTrainingConfig;

#[derive(Debug, Clone, Copy)]
pub struct OrpoLossBreakdown {
    pub sft_loss: f64,
    pub or_loss: f64,
    pub total_unweighted_loss: f64,
    pub total_weighted_loss: f64,
    pub chosen_logp: f64,
    pub rejected_logp: f64,
    pub chosen_log_odds: f64,
    pub rejected_log_odds: f64,
    pub log_odds_margin: f64,
    pub d_nll_chosen: f64,
    pub d_nll_rejected: f64,
}

#[allow(clippy::large_enum_variant)]
pub enum OrpoForward<Seg> {
    NoSupervision,
    NonFinite {
        kind: &'static str,
    },
    Finite {
        loss: Option<candle_core::Tensor>,
        breakdown: OrpoLossBreakdown,
        supervised_tokens: u64,
        theoretical_tokens: u64,
        syntax_weight_sum: f32,
        segments_chosen: Option<Vec<Seg>>,
        dh_chosen: Option<DetachedHeadBackward>,
        segments_rejected: Option<Vec<Seg>>,
        dh_rejected: Option<DetachedHeadBackward>,
    },
}

/// Numerically stable monolithic ORPO objective and exact partial derivatives w.r.t.
/// `nll_chosen` and `nll_rejected`, both assumed >= 0.0.
#[must_use]
pub fn compute_orpo_scalars(
    nll_chosen: f64,
    nll_rejected: f64,
    lambda: f64,
    effective_sample_weight: f64,
) -> OrpoLossBreakdown {
    const LOGP_CEIL: f64 = -1e-7;
    const ONE_MINUS_P_FLOOR: f64 = 1e-7;

    let logp_w = (-nll_chosen).min(LOGP_CEIL);
    let logp_l = (-nll_rejected).min(LOGP_CEIL);
    let one_minus_pw = (-logp_w.exp_m1()).max(ONE_MINUS_P_FLOOR);
    let one_minus_pl = (-logp_l.exp_m1()).max(ONE_MINUS_P_FLOOR);

    let log_odds_w = logp_w - one_minus_pw.ln();
    let log_odds_l = logp_l - one_minus_pl.ln();
    let delta = log_odds_w - log_odds_l;

    // -ln sigmoid(delta) = ln(1 + exp(-delta)) and sigmoid(-delta)
    let (or_loss, sig_neg_delta) = if delta >= 0.0 {
        let e = (-delta).exp();
        (e.ln_1p(), e / (1.0 + e))
    } else {
        let e = delta.exp();
        ((-delta) + e.ln_1p(), 1.0 / (1.0 + e))
    };

    let sft_loss = nll_chosen;
    let total_unweighted_loss = sft_loss + lambda * or_loss;
    let total_weighted_loss = effective_sample_weight * total_unweighted_loss;

    // dL/d(nll_w) = W * (1 + lambda * sigmoid(-delta) / (1 - P_w))
    // dL/d(nll_l) = -W * (lambda * sigmoid(-delta) / (1 - P_l))
    let d_nll_chosen = effective_sample_weight * (1.0 + lambda * sig_neg_delta / one_minus_pw);
    let d_nll_rejected = -effective_sample_weight * (lambda * sig_neg_delta / one_minus_pl);

    OrpoLossBreakdown {
        sft_loss,
        or_loss,
        total_unweighted_loss,
        total_weighted_loss,
        chosen_logp: logp_w,
        rejected_logp: logp_l,
        chosen_log_odds: log_odds_w,
        rejected_log_odds: log_odds_l,
        log_odds_margin: delta,
        d_nll_chosen,
        d_nll_rejected,
    }
}

/// Reference-Anchored Preference Optimization (`RPO`, `L = NLL(chosen) + lambda * L_DPO`)
/// using length-normalized masked per-token mean NLL log-ratios against frozen base `pi_ref`:
/// `r_w = nll_ref_chosen - nll_chosen`, `r_l = nll_ref_rejected - nll_rejected`,
/// `delta = dpo_beta * (r_w - r_l)`.
///
/// Unlike reference-free ORPO, at `ΔW = 0` (`nll == nll_ref`) the margin `delta` is identically
/// `0.0` regardless of base sharpness, and `dL/d(nll_l) = -W * lambda * dpo_beta * sigmoid(-delta)`
/// stays bounded without `1 / (1 - P_l)` gradient explosion.
#[must_use]
pub fn compute_rpo_scalars(
    nll_chosen: f64,
    nll_rejected: f64,
    nll_ref_chosen: f64,
    nll_ref_rejected: f64,
    lambda: f64,
    dpo_beta: f64,
    effective_sample_weight: f64,
) -> OrpoLossBreakdown {
    let logp_w = -nll_chosen;
    let logp_l = -nll_rejected;
    let r_w = nll_ref_chosen - nll_chosen;
    let r_l = nll_ref_rejected - nll_rejected;
    let scaled_w = dpo_beta * r_w;
    let scaled_l = dpo_beta * r_l;
    let delta = scaled_w - scaled_l;

    let (or_loss, sig_neg_delta) = if delta >= 0.0 {
        let e = (-delta).exp();
        (e.ln_1p(), e / (1.0 + e))
    } else {
        let e = delta.exp();
        ((-delta) + e.ln_1p(), 1.0 / (1.0 + e))
    };

    let sft_loss = nll_chosen;
    let total_unweighted_loss = sft_loss + lambda * or_loss;
    let total_weighted_loss = effective_sample_weight * total_unweighted_loss;

    let d_nll_chosen = effective_sample_weight * (1.0 + lambda * dpo_beta * sig_neg_delta);
    let d_nll_rejected = -effective_sample_weight * (lambda * dpo_beta * sig_neg_delta);

    OrpoLossBreakdown {
        sft_loss,
        or_loss,
        total_unweighted_loss,
        total_weighted_loss,
        chosen_logp: logp_w,
        rejected_logp: logp_l,
        chosen_log_odds: scaled_w,
        rejected_log_odds: scaled_l,
        log_odds_margin: delta,
        d_nll_chosen,
        d_nll_rejected,
    }
}

#[allow(clippy::too_many_arguments)]
fn eval_frozen_ref_pair_nlls<M: ForwardCeGraph>(
    model: &M,
    chosen_ids: &[u32],
    chosen_prefix_len: usize,
    chosen_trunc_offset: usize,
    chosen_token_weights: Option<&[f32]>,
    rejected_ids: &[u32],
    rejected_prefix_len: usize,
    rejected_trunc_offset: usize,
    config: &LoraTrainingConfig,
    device: &Device,
) -> Result<std::result::Result<(f64, f64), OrpoForward<M::Segment>>> {
    let ref_w = qlora_rs::with_lora_disabled(|| {
        forward_masked_ce_with_kl(
            model,
            chosen_ids,
            chosen_prefix_len,
            chosen_trunc_offset,
            1.0,
            chosen_token_weights,
            config,
            HeadCeMode::NoGradPreflight,
            0.0,
            device,
        )
    })?;
    let nll_ref_w = match ref_w {
        MaskedCeForward::NoSupervision => return Ok(Err(OrpoForward::NoSupervision)),
        MaskedCeForward::NonFinite { kind, .. } => {
            return Ok(Err(OrpoForward::NonFinite { kind }));
        }
        MaskedCeForward::Finite { loss_scalar, .. } => loss_scalar as f64,
    };

    let ref_l = qlora_rs::with_lora_disabled(|| {
        forward_masked_ce_with_kl(
            model,
            rejected_ids,
            rejected_prefix_len,
            rejected_trunc_offset,
            1.0,
            None,
            config,
            HeadCeMode::NoGradPreflight,
            0.0,
            device,
        )
    })?;
    let nll_ref_l = match ref_l {
        MaskedCeForward::NoSupervision => return Ok(Err(OrpoForward::NoSupervision)),
        MaskedCeForward::NonFinite { kind, .. } => {
            return Ok(Err(OrpoForward::NonFinite { kind }));
        }
        MaskedCeForward::Finite { loss_scalar, .. } => loss_scalar as f64,
    };

    Ok(Ok((nll_ref_w, nll_ref_l)))
}

/// Paired ORPO forward pass (`chosen` + `rejected` assistant-only masked CE).
#[allow(clippy::too_many_arguments)]
pub fn forward_orpo_pair<M: ForwardCeGraph>(
    model: &M,
    chosen_ids: &[u32],
    chosen_prefix_len: usize,
    chosen_trunc_offset: usize,
    chosen_token_weights: Option<&[f32]>,
    rejected_ids: &[u32],
    rejected_prefix_len: usize,
    rejected_trunc_offset: usize,
    effective_sample_weight: f64,
    config: &LoraTrainingConfig,
    head_mode: HeadCeMode<'_>,
    device: &Device,
) -> Result<OrpoForward<M::Segment>> {
    match head_mode {
        HeadCeMode::EagerTape | HeadCeMode::NoGradPreflight => {
            let ref_nlls = if config.dpo_beta > 0.0 {
                match eval_frozen_ref_pair_nlls(
                    model,
                    chosen_ids,
                    chosen_prefix_len,
                    chosen_trunc_offset,
                    chosen_token_weights,
                    rejected_ids,
                    rejected_prefix_len,
                    rejected_trunc_offset,
                    config,
                    device,
                )? {
                    Err(early) => return Ok(early),
                    Ok(pair) => Some(pair),
                }
            } else {
                None
            };

            let res_l = forward_masked_ce_with_kl(
                model,
                rejected_ids,
                rejected_prefix_len,
                rejected_trunc_offset,
                1.0,
                None,
                config,
                head_mode,
                0.0,
                device,
            )?;
            let (loss_l, nll_l) = match res_l {
                MaskedCeForward::NoSupervision => return Ok(OrpoForward::NoSupervision),
                MaskedCeForward::NonFinite { kind, .. } => {
                    return Ok(OrpoForward::NonFinite { kind });
                }
                MaskedCeForward::Finite {
                    loss, loss_scalar, ..
                } => (loss, loss_scalar as f64),
            };

            let (loss_w, bd, sup_w, theo_w, syn_w) = if config.kl_beta > 0.0 {
                let res_w_pure = forward_masked_ce_with_kl(
                    model,
                    chosen_ids,
                    chosen_prefix_len,
                    chosen_trunc_offset,
                    1.0,
                    chosen_token_weights,
                    config,
                    HeadCeMode::NoGradPreflight,
                    0.0,
                    device,
                )?;
                let (nll_w, sup_w, theo_w, syn_w) = match res_w_pure {
                    MaskedCeForward::NoSupervision => return Ok(OrpoForward::NoSupervision),
                    MaskedCeForward::NonFinite { kind, .. } => {
                        return Ok(OrpoForward::NonFinite { kind });
                    }
                    MaskedCeForward::Finite {
                        loss_scalar,
                        supervised_tokens,
                        theoretical_tokens,
                        syntax_weight_sum,
                        ..
                    } => (
                        loss_scalar as f64,
                        supervised_tokens,
                        theoretical_tokens,
                        syntax_weight_sum,
                    ),
                };
                let mut bd = if let Some((nll_ref_w, nll_ref_l)) = ref_nlls {
                    compute_rpo_scalars(
                        nll_w,
                        nll_l,
                        nll_ref_w,
                        nll_ref_l,
                        config.orpo_lambda,
                        config.dpo_beta,
                        effective_sample_weight,
                    )
                } else {
                    compute_orpo_scalars(nll_w, nll_l, config.orpo_lambda, effective_sample_weight)
                };
                if matches!(head_mode, HeadCeMode::EagerTape) && bd.d_nll_chosen > 0.0 {
                    let eff_kl_beta = effective_sample_weight * config.kl_beta / bd.d_nll_chosen;
                    let res_w_kl = forward_masked_ce_with_kl(
                        model,
                        chosen_ids,
                        chosen_prefix_len,
                        chosen_trunc_offset,
                        1.0,
                        chosen_token_weights,
                        config,
                        HeadCeMode::EagerTape,
                        eff_kl_beta,
                        device,
                    )?;
                    match res_w_kl {
                        MaskedCeForward::NoSupervision => return Ok(OrpoForward::NoSupervision),
                        MaskedCeForward::NonFinite { kind, .. } => {
                            return Ok(OrpoForward::NonFinite { kind });
                        }
                        MaskedCeForward::Finite {
                            loss, loss_scalar, ..
                        } => {
                            let kl_term_unweighted = ((loss_scalar as f64 - nll_w)
                                * (bd.d_nll_chosen / effective_sample_weight))
                                .max(0.0);
                            bd.sft_loss += kl_term_unweighted;
                            bd.total_unweighted_loss += kl_term_unweighted;
                            bd.total_weighted_loss += effective_sample_weight * kl_term_unweighted;
                            (loss, bd, sup_w, theo_w, syn_w)
                        }
                    }
                } else {
                    let res_w_kl = forward_masked_ce_with_kl(
                        model,
                        chosen_ids,
                        chosen_prefix_len,
                        chosen_trunc_offset,
                        1.0,
                        chosen_token_weights,
                        config,
                        HeadCeMode::NoGradPreflight,
                        config.kl_beta,
                        device,
                    )?;
                    let kl_term_unweighted = match res_w_kl {
                        MaskedCeForward::NoSupervision => return Ok(OrpoForward::NoSupervision),
                        MaskedCeForward::NonFinite { kind, .. } => {
                            return Ok(OrpoForward::NonFinite { kind });
                        }
                        MaskedCeForward::Finite { loss_scalar, .. } => {
                            (loss_scalar as f64 - nll_w).max(0.0)
                        }
                    };
                    bd.sft_loss += kl_term_unweighted;
                    bd.total_unweighted_loss += kl_term_unweighted;
                    bd.total_weighted_loss += effective_sample_weight * kl_term_unweighted;
                    let zero_loss = if matches!(head_mode, HeadCeMode::EagerTape) {
                        Some(candle_core::Tensor::zeros(
                            1,
                            candle_core::DType::F32,
                            device,
                        )?)
                    } else {
                        None
                    };
                    (zero_loss, bd, sup_w, theo_w, syn_w)
                }
            } else {
                let res_w = forward_masked_ce_with_kl(
                    model,
                    chosen_ids,
                    chosen_prefix_len,
                    chosen_trunc_offset,
                    1.0,
                    chosen_token_weights,
                    config,
                    head_mode,
                    0.0,
                    device,
                )?;
                let (loss_w, nll_w, sup_w, theo_w, syn_w) = match res_w {
                    MaskedCeForward::NoSupervision => return Ok(OrpoForward::NoSupervision),
                    MaskedCeForward::NonFinite { kind, .. } => {
                        return Ok(OrpoForward::NonFinite { kind });
                    }
                    MaskedCeForward::Finite {
                        loss,
                        loss_scalar,
                        supervised_tokens,
                        theoretical_tokens,
                        syntax_weight_sum,
                        ..
                    } => (
                        loss,
                        loss_scalar as f64,
                        supervised_tokens,
                        theoretical_tokens,
                        syntax_weight_sum,
                    ),
                };
                let bd = if let Some((nll_ref_w, nll_ref_l)) = ref_nlls {
                    compute_rpo_scalars(
                        nll_w,
                        nll_l,
                        nll_ref_w,
                        nll_ref_l,
                        config.orpo_lambda,
                        config.dpo_beta,
                        effective_sample_weight,
                    )
                } else {
                    compute_orpo_scalars(nll_w, nll_l, config.orpo_lambda, effective_sample_weight)
                };
                (loss_w, bd, sup_w, theo_w, syn_w)
            };
            if !bd.total_unweighted_loss.is_finite()
                || !bd.d_nll_chosen.is_finite()
                || !bd.d_nll_rejected.is_finite()
            {
                return Ok(OrpoForward::NonFinite { kind: "non_finite" });
            }

            let loss = match (loss_w, loss_l) {
                (Some(lw), Some(ll)) => {
                    let gw = candle_core::Tensor::new(&[bd.d_nll_chosen as f32], device)?;
                    let gl = candle_core::Tensor::new(&[bd.d_nll_rejected as f32], device)?;
                    let term_w = lw.broadcast_mul(&gw)?;
                    let term_l = ll.broadcast_mul(&gl)?;
                    Some((term_w + term_l)?)
                }
                _ => None,
            };

            Ok(OrpoForward::Finite {
                loss,
                breakdown: bd,
                supervised_tokens: sup_w,
                theoretical_tokens: theo_w,
                syntax_weight_sum: syn_w,
                segments_chosen: None,
                dh_chosen: None,
                segments_rejected: None,
                dh_rejected: None,
            })
        }
        HeadCeMode::Checkpointed {
            trainable_vars,
            grad_accum_steps,
        } => {
            if chosen_ids.len() < 2 || rejected_ids.len() < 2 {
                return Ok(OrpoForward::NoSupervision);
            }
            let mask_w = build_token_mask_vec(
                chosen_ids.len(),
                chosen_prefix_len,
                chosen_trunc_offset,
                chosen_token_weights,
                config.qlora_ce_last_k,
            );
            let mask_sum_w: f32 = mask_w.iter().copied().sum();
            let mask_l = build_token_mask_vec(
                rejected_ids.len(),
                rejected_prefix_len,
                rejected_trunc_offset,
                None,
                config.qlora_ce_last_k,
            );
            let mask_sum_l: f32 = mask_l.iter().copied().sum();
            if mask_sum_w <= 0.0
                || !mask_sum_w.is_finite()
                || mask_sum_l <= 0.0
                || !mask_sum_l.is_finite()
            {
                return Ok(OrpoForward::NoSupervision);
            }

            // Evaluate detached frozen-base reference passes BEFORE retaining checkpoint segments
            // (`segs_w` + `segs_l`) in VRAM (`WARNING-05`).
            let ref_nlls = if config.dpo_beta > 0.0 {
                match eval_frozen_ref_pair_nlls(
                    model,
                    chosen_ids,
                    chosen_prefix_len,
                    chosen_trunc_offset,
                    chosen_token_weights,
                    rejected_ids,
                    rejected_prefix_len,
                    rejected_trunc_offset,
                    config,
                    device,
                )? {
                    Err(early) => return Ok(early),
                    Ok(pair) => Some(pair),
                }
            } else {
                None
            };

            let n_segments = checkpoint_segment_count(config, model);

            let max_tgt_w = chosen_ids[1..].iter().copied().max().unwrap_or(0) as usize;
            let input_ids_w =
                candle_core::Tensor::new(&chosen_ids[..chosen_ids.len() - 1], device)?
                    .unsqueeze(0)?;
            let targets_w = candle_core::Tensor::new(&chosen_ids[1..], device)?;
            let ref_hidden_w_2d = if config.kl_beta > 0.0 {
                let h3 = qlora_rs::with_lora_disabled(|| {
                    candle_core::with_no_grad(|| model.forward_hidden_eager(&input_ids_w))
                })?;
                Some(h3.flatten_to(1)?)
            } else {
                None
            };

            let (final_hidden_w, segs_w) =
                model.forward_checkpointed_hidden_segments(&input_ids_w, n_segments)?;
            let nll_w = match chunked_head_nll_no_grad(
                model,
                &final_hidden_w,
                &targets_w,
                &mask_w,
                mask_sum_w,
                max_tgt_w,
            )? {
                HeadChunkNll::NonFinite { kind } => return Ok(OrpoForward::NonFinite { kind }),
                HeadChunkNll::Finite(v) => v as f64,
            };

            let max_tgt_l = rejected_ids[1..].iter().copied().max().unwrap_or(0) as usize;
            let input_ids_l =
                candle_core::Tensor::new(&rejected_ids[..rejected_ids.len() - 1], device)?
                    .unsqueeze(0)?;
            let targets_l = candle_core::Tensor::new(&rejected_ids[1..], device)?;
            let (final_hidden_l, segs_l) =
                model.forward_checkpointed_hidden_segments(&input_ids_l, n_segments)?;
            let nll_l = match chunked_head_nll_no_grad(
                model,
                &final_hidden_l,
                &targets_l,
                &mask_l,
                mask_sum_l,
                max_tgt_l,
            )? {
                HeadChunkNll::NonFinite { kind } => return Ok(OrpoForward::NonFinite { kind }),
                HeadChunkNll::Finite(v) => v as f64,
            };

            let mut bd = if let Some((nll_ref_w, nll_ref_l)) = ref_nlls {
                compute_rpo_scalars(
                    nll_w,
                    nll_l,
                    nll_ref_w,
                    nll_ref_l,
                    config.orpo_lambda,
                    config.dpo_beta,
                    effective_sample_weight,
                )
            } else {
                compute_orpo_scalars(nll_w, nll_l, config.orpo_lambda, effective_sample_weight)
            };
            if let Some(ref rh_w) = ref_hidden_w_2d {
                let sft_kl_w = match super::forward::chunked_head_nll_no_grad_with_kl(
                    model,
                    &final_hidden_w,
                    &targets_w,
                    &mask_w,
                    mask_sum_w,
                    max_tgt_w,
                    Some((rh_w, config.kl_beta)),
                )? {
                    HeadChunkNll::NonFinite { kind } => {
                        return Ok(OrpoForward::NonFinite { kind });
                    }
                    HeadChunkNll::Finite(v) => v as f64,
                };
                let kl_term_unweighted = (sft_kl_w - nll_w).max(0.0);
                bd.sft_loss += kl_term_unweighted;
                bd.total_unweighted_loss += kl_term_unweighted;
                bd.total_weighted_loss += effective_sample_weight * kl_term_unweighted;
            }
            if !bd.total_unweighted_loss.is_finite()
                || !bd.d_nll_chosen.is_finite()
                || !bd.d_nll_rejected.is_finite()
            {
                return Ok(OrpoForward::NonFinite { kind: "non_finite" });
            }

            let eff_kl_ref = ref_hidden_w_2d.as_ref().map(|rh_w| {
                let eff_beta = if bd.d_nll_chosen > 0.0 {
                    effective_sample_weight * config.kl_beta / bd.d_nll_chosen
                } else {
                    0.0
                };
                (rh_w, eff_beta)
            });
            let (_nll_w_chk, dh_w) =
                match super::forward::chunked_head_backward_from_hidden_with_kl(
                    model,
                    &final_hidden_w,
                    &targets_w,
                    &mask_w,
                    mask_sum_w,
                    max_tgt_w,
                    bd.d_nll_chosen,
                    trainable_vars,
                    grad_accum_steps,
                    eff_kl_ref,
                    device,
                )? {
                    Err(kind) => return Ok(OrpoForward::NonFinite { kind }),
                    Ok(pair) => pair,
                };
            drop(ref_hidden_w_2d);
            drop(final_hidden_w);

            let (_nll_l_chk, dh_l) = match chunked_head_backward_from_hidden(
                model,
                &final_hidden_l,
                &targets_l,
                &mask_l,
                mask_sum_l,
                max_tgt_l,
                bd.d_nll_rejected,
                trainable_vars,
                grad_accum_steps,
                device,
            )? {
                Err(kind) => return Ok(OrpoForward::NonFinite { kind }),
                Ok(pair) => pair,
            };
            drop(final_hidden_l);

            Ok(OrpoForward::Finite {
                loss: None,
                breakdown: bd,
                supervised_tokens: mask_w.iter().filter(|&&w| w > 0.0).count() as u64,
                theoretical_tokens: (chosen_ids.len().saturating_sub(1)) as u64,
                syntax_weight_sum: mask_sum_w,
                segments_chosen: Some(segs_w),
                dh_chosen: Some(dh_w),
                segments_rejected: Some(segs_l),
                dh_rejected: Some(dh_l),
            })
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use candle_core::{DType, Tensor, Var};
    use candle_nn::ops::log_softmax;

    #[test]
    fn orpo_scalars_match_hand_formula_and_autograd_tape() {
        let dev = Device::Cpu;
        // Differentiate directly through Candle ops on logits -> log_odds -> softplus
        let logits_w = Var::from_tensor(
            &Tensor::from_vec(vec![0.4f32, -0.3, 1.2, 0.7, -0.5, 0.2], (2, 3), &dev).unwrap(),
        )
        .unwrap();
        let logits_l = Var::from_tensor(
            &Tensor::from_vec(vec![-0.2f32, 0.9, -0.4, 0.1, 0.8, -0.6], (2, 3), &dev).unwrap(),
        )
        .unwrap();
        let tgts_w = Tensor::from_vec(vec![2u32, 0u32], 2, &dev).unwrap();
        let tgts_l = Tensor::from_vec(vec![0u32, 2u32], 2, &dev).unwrap();

        let mean_lp = |logits: &Var, tgts: &Tensor| -> Tensor {
            let lsm = log_softmax(logits.as_tensor(), 1).unwrap();
            lsm.gather(&tgts.unsqueeze(1).unwrap(), 1)
                .unwrap()
                .flatten_all()
                .unwrap()
                .mean_all()
                .unwrap()
        };
        let lp_w = mean_lp(&logits_w, &tgts_w);
        let lp_l = mean_lp(&logits_l, &tgts_l);
        let nll_w = lp_w.neg().unwrap();
        let nll_l = lp_l.neg().unwrap();

        let log_odds = |lp: &Tensor| -> Tensor {
            let p = lp.exp().unwrap();
            let one_minus_p = (1.0f64 - p).unwrap();
            (lp - one_minus_p.log().unwrap()).unwrap()
        };
        let delta = (log_odds(&lp_w) - log_odds(&lp_l)).unwrap();
        let lambda = 0.25f64;
        // -ln sigmoid(delta) = ln(1 + exp(-delta))
        let exp_neg_delta = delta.neg().unwrap().exp().unwrap();
        let one_plus = (exp_neg_delta + 1.0f64).unwrap();
        let or_loss_t = one_plus.log().unwrap();
        let weight = 1.5f64;
        let scaled_or = (or_loss_t * lambda).unwrap();
        let unweighted = (&nll_w + &scaled_or).unwrap();
        let ref_loss_t = (unweighted * weight).unwrap();
        let ref_scalar = ref_loss_t.to_scalar::<f32>().unwrap() as f64;
        let ref_grads = ref_loss_t.backward().unwrap();
        let ref_gw = ref_grads
            .get(logits_w.as_tensor())
            .unwrap()
            .flatten_all()
            .unwrap()
            .to_vec1::<f32>()
            .unwrap();
        let ref_gl = ref_grads
            .get(logits_l.as_tensor())
            .unwrap()
            .flatten_all()
            .unwrap()
            .to_vec1::<f32>()
            .unwrap();

        // Now via compute_orpo_scalars + weighted nll_w + nll_l backward
        let bd = compute_orpo_scalars(
            nll_w.to_scalar::<f32>().unwrap() as f64,
            nll_l.to_scalar::<f32>().unwrap() as f64,
            lambda,
            weight,
        );
        assert!(
            (bd.total_weighted_loss - ref_scalar).abs() < 1e-5,
            "weighted loss mismatch: got {} vs ref {}",
            bd.total_weighted_loss,
            ref_scalar
        );
        let fast_loss =
            ((nll_w * bd.d_nll_chosen).unwrap() + (nll_l * bd.d_nll_rejected).unwrap()).unwrap();
        let fast_grads = fast_loss.backward().unwrap();
        let fast_gw = fast_grads
            .get(logits_w.as_tensor())
            .unwrap()
            .flatten_all()
            .unwrap()
            .to_vec1::<f32>()
            .unwrap();
        let fast_gl = fast_grads
            .get(logits_l.as_tensor())
            .unwrap()
            .flatten_all()
            .unwrap()
            .to_vec1::<f32>()
            .unwrap();

        for (i, (a, b)) in fast_gw.iter().zip(ref_gw.iter()).enumerate() {
            assert!(
                (a - b).abs() < 1e-5,
                "chosen logit grad[{i}] mismatch: {a} vs {b}"
            );
        }
        for (i, (a, b)) in fast_gl.iter().zip(ref_gl.iter()).enumerate() {
            assert!(
                (a - b).abs() < 1e-5,
                "rejected logit grad[{i}] mismatch: {a} vs {b}"
            );
        }

        // Also check negative & large positive delta branches stay finite
        let extreme_pos = compute_orpo_scalars(0.05, 12.0, 0.5, 1.0);
        assert!(extreme_pos.or_loss.is_finite() && extreme_pos.or_loss < 1e-3);
        let extreme_neg = compute_orpo_scalars(12.0, 0.05, 0.5, 1.0);
        assert!(extreme_neg.or_loss.is_finite() && extreme_neg.or_loss > 5.0);
        assert!(extreme_neg.d_nll_chosen > 1.0 && extreme_neg.d_nll_rejected < 0.0);
        let _ = DType::F32;
    }

    #[test]
    fn orpo_prompt_mask_and_rejected_encoding_never_leak_prompt_tokens() {
        let mask_w = build_token_mask_vec(10, 4, 0, None, 0);
        assert_eq!(&mask_w[..3], &[0.0, 0.0, 0.0]);
        assert_eq!(&mask_w[3..], &[1.0, 1.0, 1.0, 1.0, 1.0, 1.0]);
        let mask_l = build_token_mask_vec(12, 4, 0, None, 0);
        assert_eq!(&mask_l[..3], &[0.0, 0.0, 0.0]);
        assert!(mask_l[3..].iter().all(|&m| m == 1.0));
    }

    #[test]
    fn rpo_dpo_beta_zero_margin_at_init_and_eager_matches_checkpointed() {
        use candle_nn::{VarBuilder, VarMap};
        use qlora_rs::quantization::ComputeDType;
        use qlora_rs::{QLoraConfig, QuantizedLinear};

        // 1. At zero adapter delta (nll_w == nll_ref_w, nll_l == nll_ref_l), margin delta MUST be 0
        // and d_nll_rejected is bounded by -W * lambda * beta * 0.5 (never 1/(1 - P_l) explosion!).
        let bd_sharp = compute_rpo_scalars(0.035, 0.035, 0.035, 0.035, 0.25, 0.1, 1.0);
        assert!(bd_sharp.log_odds_margin.abs() < 1e-12);
        assert!((bd_sharp.or_loss - std::f64::consts::LN_2).abs() < 1e-12);
        assert!(
            bd_sharp.d_nll_rejected.abs() < 0.02,
            "RPO rejected derivative must remain bounded on sharp NLL=0.035, got {}",
            bd_sharp.d_nll_rejected
        );

        // 2. End-to-end QLoRA EagerTape == Checkpointed parity with dpo_beta > 0 AND kl_beta > 0
        // (verifying kl_beta is NOT injected into rejected sub-forward in orpo.rs!).
        struct RSeg {
            input: Tensor,
        }
        struct RModel {
            embed: Tensor,
            proj: QuantizedLinear,
            head: QuantizedLinear,
        }
        impl ForwardCeGraph for RModel {
            type Segment = RSeg;
            fn forward_hidden_eager(&self, input_ids: &Tensor) -> Result<Tensor> {
                let (b, s) = input_ids.dims2()?;
                let d = self.embed.dim(1)?;
                let x = self
                    .embed
                    .index_select(&input_ids.flatten_all()?, 0)?
                    .reshape((b, s, d))?;
                Ok((&x + &self.proj.forward(&x)?.tanh()?)?)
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
                let x = self
                    .embed
                    .index_select(&input_ids.flatten_all()?, 0)?
                    .reshape((b, s, d))?
                    .detach();
                let seg = RSeg { input: x.clone() };
                let out = candle_core::with_no_grad(|| {
                    candle_core::Result::Ok(
                        (&x + &self.proj.forward(&x).unwrap().tanh().unwrap()).unwrap(),
                    )
                })?
                .detach();
                Ok((out, vec![seg]))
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
                Ok(self.head.forward_f32_head(hidden_2d)?)
            }
            fn num_layers(&self) -> usize {
                1
            }
        }

        let dev = Device::Cpu;
        let (d, vocab) = (16usize, 20usize);
        let mut qcfg = QLoraConfig::preset_all_bf16(4, 8);
        qcfg.quantization.compute_dtype = ComputeDType::F32;
        let varmap = VarMap::new();
        let vb = VarBuilder::from_varmap(&varmap, DType::F32, &dev);
        let mk_w = |r: usize, c: usize, s: usize| -> Tensor {
            let v: Vec<f32> = (0..(r * c))
                .map(|i| (((i * 19 + s) % 53) as f32 - 26.0) * 0.03)
                .collect();
            Tensor::from_vec(v, (r, c), &dev).unwrap()
        };
        let mut proj =
            QuantizedLinear::from_weight_with_varbuilder(&mk_w(d, d, 3), None, &qcfg, vb.pp("p"))
                .unwrap();
        let mut head = QuantizedLinear::from_weight_with_varbuilder(
            &mk_w(vocab, d, 11),
            None,
            &qcfg,
            vb.pp("h"),
        )
        .unwrap();
        let _ = proj.lora_mut();
        let _ = head.lora_mut();
        for (name, var) in varmap.data().lock().unwrap().iter() {
            if name.contains("lora_b") {
                var.set(&var.as_tensor().zeros_like().unwrap()).unwrap();
            }
        }

        // First test at zero B: margin must be identically 0.0!
        let model = RModel {
            embed: mk_w(vocab, d, 7),
            proj,
            head,
        };
        let chosen_ids: Vec<u32> = (0..28).map(|i| ((i * 3 + 1) % vocab) as u32).collect();
        let rejected_ids: Vec<u32> = (0..34).map(|i| ((i * 5 + 2) % vocab) as u32).collect();
        let chosen_tw: Vec<f32> = (0..28)
            .map(|i| if i % 4 == 0 { 2.5 } else { 1.0 })
            .collect();
        let cfg = LoraTrainingConfig {
            qlora_ce_last_k: 0,
            orpo_lambda: 0.3,
            dpo_beta: 0.2,
            kl_beta: 0.15, // must NOT corrupt RPO margin or flip sign on rejected!
            ..Default::default()
        };

        let init_res = forward_orpo_pair(
            &model,
            &chosen_ids,
            6,
            0,
            Some(&chosen_tw),
            &rejected_ids,
            6,
            0,
            1.25,
            &cfg,
            HeadCeMode::NoGradPreflight,
            &dev,
        )
        .unwrap();
        match init_res {
            OrpoForward::Finite { breakdown, .. } => {
                assert!(
                    breakdown.log_odds_margin.abs() < 1e-6,
                    "at ΔW=0 with weighted chosen mask, RPO margin must be 0, got {}",
                    breakdown.log_odds_margin
                );
            }
            _ => panic!("expected finite"),
        }

        // Now set non-zero LoRA weights and verify EagerTape == Checkpointed gradients!
        for var in varmap.all_vars() {
            let shape = var.as_tensor().dims().to_vec();
            let n: usize = shape.iter().product();
            let vals: Vec<f32> = (0..n)
                .map(|i| (((i * 11 + 7) % 23) as f32 - 11.0) * 0.05)
                .collect();
            var.set(&Tensor::from_vec(vals, shape, &dev).unwrap())
                .unwrap();
        }
        let trainable_vars = varmap.all_vars();
        let accum = 2usize;

        let (eager_bd, eager_grads) = match forward_orpo_pair(
            &model,
            &chosen_ids,
            6,
            0,
            Some(&chosen_tw),
            &rejected_ids,
            6,
            0,
            1.25,
            &cfg,
            HeadCeMode::EagerTape,
            &dev,
        )
        .unwrap()
        {
            OrpoForward::Finite {
                loss: Some(l),
                breakdown,
                supervised_tokens,
                ..
            } => {
                assert_eq!(
                    supervised_tokens, 22,
                    "EagerTape OrpoForward supervised_tokens must count unweighted active chosen tokens (22)"
                );
                let s = Tensor::new(1.0f32 / accum as f32, &dev).unwrap();
                (breakdown, l.broadcast_mul(&s).unwrap().backward().unwrap())
            }
            _ => panic!("expected finite eager"),
        };
        assert!(eager_bd.log_odds_margin.abs() > 1e-4);
        // Verify CRITICAL-02: kl_beta > 0 actively increases chosen SFT+KL loss on RPO pairs
        // while leaving the preference log_odds_margin completely unchanged!
        let cfg_zero_kl = LoraTrainingConfig {
            kl_beta: 0.0,
            ..cfg.clone()
        };
        let no_kl_bd = match forward_orpo_pair(
            &model,
            &chosen_ids,
            6,
            0,
            Some(&chosen_tw),
            &rejected_ids,
            6,
            0,
            1.25,
            &cfg_zero_kl,
            HeadCeMode::NoGradPreflight,
            &dev,
        )
        .unwrap()
        {
            OrpoForward::Finite { breakdown, .. } => breakdown,
            _ => panic!("expected finite no-kl preflight"),
        };
        assert!(
            (eager_bd.log_odds_margin - no_kl_bd.log_odds_margin).abs() < 1e-5,
            "kl_beta must not alter RPO preference margin"
        );
        assert!(
            eager_bd.total_weighted_loss > no_kl_bd.total_weighted_loss + 1e-4,
            "kl_beta > 0 must add positive KL penalty on chosen RPO forward: kl={} vs no_kl={}",
            eager_bd.total_weighted_loss,
            no_kl_bd.total_weighted_loss
        );

        let (ckpt_bd, ckpt_grads) = match forward_orpo_pair(
            &model,
            &chosen_ids,
            6,
            0,
            Some(&chosen_tw),
            &rejected_ids,
            6,
            0,
            1.25,
            &cfg,
            HeadCeMode::Checkpointed {
                trainable_vars: &trainable_vars,
                grad_accum_steps: accum,
            },
            &dev,
        )
        .unwrap()
        {
            OrpoForward::Finite {
                breakdown,
                supervised_tokens,
                segments_chosen: Some(sw),
                dh_chosen: Some(dhw),
                segments_rejected: Some(sl),
                dh_rejected: Some(dhl),
                ..
            } => {
                assert_eq!(
                    supervised_tokens, 22,
                    "Checkpointed OrpoForward supervised_tokens must count unweighted active chosen tokens (22)"
                );
                let mut g = dhw.head_grads.unwrap();
                if let Some(gl) = dhl.head_grads {
                    qlora_rs::accumulate_grads_for_vars(&mut g, &gl, &trainable_vars).unwrap();
                }
                for (segs, mut up) in [(sw, dhw.d_final_hidden), (sl, dhl.d_final_hidden)] {
                    for seg in segs.into_iter().rev() {
                        let iv = Var::from_tensor(&seg.input).unwrap();
                        let out = (&iv.as_tensor().clone()
                            + &model.proj.forward(iv.as_tensor()).unwrap().tanh().unwrap())
                            .unwrap();
                        let _ = up;
                        let sg = qlora_rs::backward_from_cotangent(&out, &up).unwrap();
                        up = sg.get(iv.as_tensor()).unwrap().clone();
                        qlora_rs::accumulate_grads_for_vars(&mut g, &sg, &trainable_vars).unwrap();
                    }
                }
                (breakdown, g)
            }
            _ => panic!("expected finite ckpt"),
        };
        assert!((eager_bd.total_weighted_loss - ckpt_bd.total_weighted_loss).abs() < 1e-5);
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
                "RPO EagerTape vs Checkpointed grad mismatch on var[{idx}]: {max_diff}"
            );
        }
    }
}
