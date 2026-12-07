//! Token encoding for training steps.
//!
//! Ported verbatim from vox-populi (SP3 sub-batch C).

use anyhow::Result;
use tokenizers::Tokenizer;
use vox_tensor::data::TrainingPair;

use super::types::{EncodedRejectedStep, EncodedTrainStep, TryEncodeOutcome};
use crate::config::LoraTrainingConfig;

fn encode_rejected_step(
    pair: &TrainingPair,
    messages: Option<&[vox_tensor::data::ChatmlTurn]>,
    system_prompt: &str,
    tokenizer: &Tokenizer,
    config: &LoraTrainingConfig,
) -> Result<Option<EncodedRejectedStep>> {
    if !config.orpo_lambda.is_finite() || config.orpo_lambda <= 0.0 {
        return Ok(None);
    }
    let Some(rej_resp) = pair.effective_rejected() else {
        return Ok(None);
    };
    let (rej_text, rej_prefix_text) = if let Some(turns) = messages {
        let mut rej_turns = turns.to_vec();
        let Some(last_asst) = rej_turns
            .iter_mut()
            .rev()
            .find(|t| t.role == config.chatml.role_assistant || t.role == "assistant")
        else {
            return Ok(None);
        };
        last_asst.content = rej_resp.clone();
        (
            crate::training_text::chatml_turns_text(&rej_turns, &config.chatml),
            crate::training_text::chatml_turns_prefix_open_assistant(&rej_turns, &config.chatml),
        )
    } else if let Some(p) = pair.effective_prompt() {
        (
            crate::training_text::chatml_supervised_text(
                system_prompt,
                p,
                rej_resp,
                &config.chatml,
            ),
            crate::training_text::chatml_prefix_open_assistant(
                system_prompt,
                p,
                rej_resp,
                &config.chatml,
            ),
        )
    } else {
        return Ok(None);
    };

    let prefix_len = crate::candle_qlora_train::ce_mask_align::aligned_prefix_token_len(
        tokenizer,
        rej_prefix_text.as_str(),
        rej_text.as_str(),
    )?;
    let enc = tokenizer
        .encode(rej_text, true)
        .map_err(|e| anyhow::anyhow!("{e}"))?;
    let raw_token_len = enc.get_ids().len();
    let (ids, trunc_offset) =
        crate::training_text::fit_to_seq_len(enc.get_ids().to_vec(), prefix_len, config.seq_len);
    if ids.len() < 2 {
        return Ok(None);
    }
    let mask_sum = super::forward::supervised_mask_sum_preview(
        ids.len(),
        prefix_len,
        trunc_offset,
        None,
        config.qlora_ce_last_k,
    );
    if mask_sum <= 0.0 || !mask_sum.is_finite() {
        return Ok(None);
    }
    Ok(Some(EncodedRejectedStep {
        raw_token_len,
        ids,
        prefix_len,
        trunc_offset,
    }))
}

pub fn try_encode_training_step(
    pair: &TrainingPair,
    system_prompt: &str,
    tokenizer: &Tokenizer,
    config: &LoraTrainingConfig,
    max_difficulty: u8,
) -> Result<TryEncodeOutcome> {
    if config.curriculum && pair.difficulty.unwrap_or(5) > max_difficulty {
        return Ok(TryEncodeOutcome::SkipCurriculum);
    }
    let messages = pair
        .messages
        .as_deref()
        .map(|t| crate::training_text::with_system_turn(t, system_prompt, &config.chatml));
    let text = if let Some(ref turns) = messages {
        crate::training_text::chatml_turns_text(turns, &config.chatml)
    } else if let (Some(p), Some(r)) = (pair.effective_prompt(), pair.effective_response()) {
        crate::training_text::chatml_supervised_text(system_prompt, p, r, &config.chatml)
    } else {
        return Ok(TryEncodeOutcome::SkipShortSeq);
    };
    let prefix_text = if let Some(ref turns) = messages {
        crate::training_text::chatml_turns_prefix_open_assistant(turns, &config.chatml)
    } else if let (Some(p), Some(r)) = (pair.effective_prompt(), pair.effective_response()) {
        crate::training_text::chatml_prefix_open_assistant(system_prompt, p, r, &config.chatml)
    } else {
        return Ok(TryEncodeOutcome::SkipShortSeq);
    };
    let prefix_len = crate::candle_qlora_train::ce_mask_align::aligned_prefix_token_len(
        tokenizer,
        prefix_text.as_str(),
        text.as_str(),
    )?;
    let enc = tokenizer
        .encode(text, true)
        .map_err(|e| anyhow::anyhow!("{e}"))?;
    let raw_token_len = enc.get_ids().len();
    let (ids, trunc_offset) =
        crate::training_text::fit_to_seq_len(enc.get_ids().to_vec(), prefix_len, config.seq_len);
    if ids.len() < 2 {
        return Ok(TryEncodeOutcome::SkipShortSeq);
    }
    let (sample_weight, _) = super::logic::trajectory_weight_for_pair(pair, config);
    let token_weights = pair.syntax_spans.as_ref().map(|spans| {
        crate::candle_qlora_train::ce_mask_align::align_syntax_spans_to_tokens(
            &enc,
            spans,
            trunc_offset,
        )
    });
    let rejected =
        encode_rejected_step(pair, messages.as_deref(), system_prompt, tokenizer, config)?;

    Ok(TryEncodeOutcome::Encoded(EncodedTrainStep {
        raw_token_len,
        ids,
        prefix_len,
        trunc_offset,
        sample_weight,
        token_weights,
        rejected,
    }))
}

pub fn token_ids_in_model_vocab(ids: &[u32], vocab: usize) -> bool {
    if vocab == 0 {
        return false;
    }
    ids.iter().all(|&id| (id as usize) < vocab)
}
