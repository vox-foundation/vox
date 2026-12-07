//! Monolithic Odds-Ratio Preference Optimization (ORPO) forward & scalar chain rule.
//!
//! Computes:
//! `L_ORPO = NLL(chosen) + lambda * (-ln sigmoid(log_odds(chosen) - log_odds(rejected)))`
//! using assistant-only length-normalized sequence log-probs, with zero reference model in VRAM.

use anyhow::Result;
use candle_core::Device;

use super::forward::{
    ForwardCeGraph, HeadCeMode, HeadChunkNll, build_token_mask_vec, checkpoint_segment_count,
    chunked_head_backward_from_hidden, chunked_head_nll_no_grad, forward_masked_ce,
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
            let res_w = forward_masked_ce(
                model,
                chosen_ids,
                chosen_prefix_len,
                chosen_trunc_offset,
                1.0,
                chosen_token_weights,
                config,
                head_mode,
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

            let res_l = forward_masked_ce(
                model,
                rejected_ids,
                rejected_prefix_len,
                rejected_trunc_offset,
                1.0,
                None,
                config,
                head_mode,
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

            let bd =
                compute_orpo_scalars(nll_w, nll_l, config.orpo_lambda, effective_sample_weight);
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

            let n_segments = checkpoint_segment_count(config, model);

            let max_tgt_w = chosen_ids[1..].iter().copied().max().unwrap_or(0) as usize;
            let input_ids_w =
                candle_core::Tensor::new(&chosen_ids[..chosen_ids.len() - 1], device)?
                    .unsqueeze(0)?;
            let targets_w = candle_core::Tensor::new(&chosen_ids[1..], device)?;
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

            let bd =
                compute_orpo_scalars(nll_w, nll_l, config.orpo_lambda, effective_sample_weight);
            if !bd.total_unweighted_loss.is_finite()
                || !bd.d_nll_chosen.is_finite()
                || !bd.d_nll_rejected.is_finite()
            {
                return Ok(OrpoForward::NonFinite { kind: "non_finite" });
            }

            let (_nll_w_chk, dh_w) = match chunked_head_backward_from_hidden(
                model,
                &final_hidden_w,
                &targets_w,
                &mask_w,
                mask_sum_w,
                max_tgt_w,
                bd.d_nll_chosen,
                trainable_vars,
                grad_accum_steps,
                device,
            )? {
                Err(kind) => return Ok(OrpoForward::NonFinite { kind }),
                Ok(pair) => pair,
            };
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
                supervised_tokens: mask_sum_w.max(0.0) as u64,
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
}
