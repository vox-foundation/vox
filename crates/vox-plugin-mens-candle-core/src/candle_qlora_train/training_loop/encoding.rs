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
    let raw_response = if let Some(orig_turns) = pair.messages.as_deref() {
        orig_turns
            .iter()
            .rev()
            .find(|t| t.role == config.chatml.role_assistant || t.role == "assistant")
            .map(|t| t.content.as_str())
    } else {
        pair.effective_response().map(String::as_str)
    };
    let rebased_spans = match (pair.syntax_spans.as_deref(), raw_response) {
        (Some(spans), Some(resp)) => {
            crate::candle_qlora_train::ce_mask_align::rebase_syntax_spans_to_chatml_assistant(
                text.as_str(),
                config.chatml.im_end.as_str(),
                resp,
                spans,
            )
        }
        _ => None,
    };
    let skipped_syntax_spans = pair
        .syntax_spans
        .as_ref()
        .map_or(0, Vec::len)
        .saturating_sub(rebased_spans.as_ref().map_or(0, Vec::len));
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
    let token_weights = rebased_spans.as_deref().map(|spans| {
        let mut tw = crate::candle_qlora_train::ce_mask_align::align_syntax_spans_to_tokens(
            &enc,
            spans,
            trunc_offset,
        );
        tw.truncate(ids.len());
        tw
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
        skipped_syntax_spans,
    }))
}

/// How `fit_to_seq_len` treated one encoded row. Over-length rows are truncated, never
/// skipped, so this is the only place the clipping becomes countable.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TruncationFlags {
    /// The row had more tokens than `seq_len` (the answer tail was clipped).
    pub truncated: bool,
    /// The prompt middle was trimmed to make the answer fit (`trunc_offset > 0`).
    pub prompt_trimmed: bool,
}

/// Classify an encoded row. A row exactly at `seq_len` is not truncated.
pub fn truncation_flags(
    raw_token_len: usize,
    trunc_offset: usize,
    seq_len: usize,
) -> TruncationFlags {
    TruncationFlags {
        truncated: raw_token_len > seq_len,
        prompt_trimmed: trunc_offset > 0,
    }
}

pub fn token_ids_in_model_vocab(ids: &[u32], vocab: usize) -> bool {
    if vocab == 0 {
        return false;
    }
    ids.iter().all(|&id| (id as usize) < vocab)
}

#[cfg(test)]
mod tests {
    use super::*;
    use vox_tensor::data::{ChatmlTurn, SyntaxSpan};

    fn chatml_word_tokenizer() -> Tokenizer {
        let tok_json = br#"{"version":"1.0","truncation":null,"padding":null,"added_tokens":[],"normalizer":null,"pre_tokenizer":{"type":"Whitespace"},"post_processor":null,"decoder":null,"model":{"type":"WordLevel","vocab":{"<|im_start|>system":0,"<|im_start|>user":1,"<|im_start|>assistant":2,"<|im_end|>":3,"<think>":4,"</think>":5,"/no_think":6,"sys":7,"fix":8,"pub":9,"fn":10,"sq":11,"x":12,"<unk>":13},"unk_token":"<unk>"}}"#;
        Tokenizer::from_bytes(tok_json).expect("valid chatml test tokenizer")
    }

    #[test]
    fn truncation_flags_classifies_rows() {
        let f = |raw, off, seq| {
            let t = truncation_flags(raw, off, seq);
            (t.truncated, t.prompt_trimmed)
        };
        assert_eq!(f(100, 0, 128), (false, false));
        assert_eq!(f(128, 0, 128), (false, false));
        assert_eq!(f(200, 0, 128), (true, false));
        assert_eq!(f(200, 30, 128), (true, true));
    }

    #[test]
    fn try_encode_training_step_rebases_response_syntax_spans_past_prompt_and_empty_think() {
        let tok = chatml_word_tokenizer();
        let mut cfg = LoraTrainingConfig {
            seq_len: 128,
            ..Default::default()
        };
        cfg.chatml.user_no_think_switch = false;

        let raw_resp = "pub fn sq x";
        assert_eq!(&raw_resp[7..9], "sq");
        // User prompt echoes the full response text to prove rebasing anchors on the
        // assistant turn suffix rather than the first substring match.
        let pair = TrainingPair {
            prompt: Some("fix pub fn sq x".to_string()),
            response: Some(raw_resp.to_string()),
            syntax_spans: Some(vec![SyntaxSpan {
                start: 7,
                end: 9,
                weight: 3.5,
                kind: "diff_focus".to_string(),
            }]),
            ..Default::default()
        };

        let outcome = try_encode_training_step(&pair, "sys", &tok, &cfg, 10).expect("encode");
        let TryEncodeOutcome::Encoded(step) = outcome else {
            panic!("expected Encoded outcome");
        };
        assert_eq!(step.skipped_syntax_spans, 0, "a valid span is not skipped");
        let tw = step.token_weights.expect("token_weights present");
        assert_eq!(tw.len(), step.ids.len());

        // A span running past the response is dropped by the rebase and counted as skipped;
        // the valid one is kept.
        let mixed = TrainingPair {
            syntax_spans: Some(vec![
                SyntaxSpan {
                    start: 7,
                    end: 9,
                    weight: 3.5,
                    kind: "diff_focus".to_string(),
                },
                SyntaxSpan {
                    start: 8,
                    end: 999,
                    weight: 2.0,
                    kind: "diff_focus".to_string(),
                },
            ]),
            ..pair.clone()
        };
        let TryEncodeOutcome::Encoded(mixed_step) =
            try_encode_training_step(&mixed, "sys", &tok, &cfg, 10).expect("encode")
        else {
            panic!("expected Encoded outcome");
        };
        assert_eq!(mixed_step.skipped_syntax_spans, 1);

        // Locate the assistant's "sq" token id (11) after prefix_len and verify ONLY that
        // token carries weight 3.5 while prompt occurrences of "sq" remain 1.0.
        let sq_id = 11u32;
        let weighted_indices: Vec<usize> = tw
            .iter()
            .enumerate()
            .filter_map(|(i, &w)| ((w - 3.5).abs() < 1e-5).then_some(i))
            .collect();
        assert_eq!(
            weighted_indices.len(),
            1,
            "expected exactly one weighted token in assistant turn, got weights={tw:?} ids={:?}",
            step.ids
        );
        let asst_sq_idx = weighted_indices[0];
        assert!(
            asst_sq_idx >= step.prefix_len,
            "weighted token idx {asst_sq_idx} must lie in supervised assistant suffix (>= {})",
            step.prefix_len
        );
        assert_eq!(step.ids[asst_sq_idx], sq_id);

        // Multi-turn messages path must rebase identically.
        let pair_msgs = TrainingPair {
            messages: Some(vec![
                ChatmlTurn {
                    role: "user".to_string(),
                    content: "fix pub fn sq x".to_string(),
                },
                ChatmlTurn {
                    role: "assistant".to_string(),
                    content: raw_resp.to_string(),
                },
            ]),
            syntax_spans: pair.syntax_spans.clone(),
            ..Default::default()
        };
        let TryEncodeOutcome::Encoded(step_msgs) =
            try_encode_training_step(&pair_msgs, "sys", &tok, &cfg, 10).expect("encode msgs")
        else {
            panic!("expected Encoded outcome for messages");
        };
        assert_eq!(step_msgs.token_weights.unwrap()[asst_sq_idx], 3.5);

        // Out-of-bounds span must safely drop to None (uniform weights) instead of panicking or hitting im_end.
        let bad_pair = TrainingPair {
            prompt: Some("fix pub fn sq x".to_string()),
            response: Some(raw_resp.to_string()),
            syntax_spans: Some(vec![SyntaxSpan {
                start: 999,
                end: 1010,
                weight: 4.0,
                kind: "oob".to_string(),
            }]),
            ..Default::default()
        };
        let TryEncodeOutcome::Encoded(bad_step) =
            try_encode_training_step(&bad_pair, "sys", &tok, &cfg, 10).expect("encode oob")
        else {
            panic!("expected Encoded outcome for oob");
        };
        assert!(bad_step.token_weights.is_none());
    }
}
