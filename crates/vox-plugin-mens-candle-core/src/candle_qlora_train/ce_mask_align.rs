//! Token-aligned supervised-prefix length for masked CE.
//!
//! Ported verbatim from vox-populi (SP3 sub-batch C).

use anyhow::Result;
use tokenizers::Tokenizer;

/// Longest initial run where standalone `prefix_text` tokenization matches `full_text` tokenization.
pub fn aligned_prefix_token_len(
    tokenizer: &Tokenizer,
    prefix_text: &str,
    full_text: &str,
) -> Result<usize> {
    let prefix_ids = tokenizer
        .encode(prefix_text, true)
        .map_err(|e| anyhow::anyhow!("tokenizer encode prefix: {e}"))?
        .get_ids()
        .to_vec();
    let full_ids = tokenizer
        .encode(full_text, true)
        .map_err(|e| anyhow::anyhow!("tokenizer encode full: {e}"))?
        .get_ids()
        .to_vec();

    let mut matched = 0usize;
    let upper = prefix_ids.len().min(full_ids.len());
    for i in 0..upper {
        if prefix_ids[i] == full_ids[i] {
            matched = i + 1;
        } else {
            break;
        }
    }

    if matched < prefix_ids.len() {
        tracing::warn!(
            target: "vox_mens_train",
            standalone_prefix_tokens = prefix_ids.len(),
            lcp_with_full_tokens = matched,
            "ChatML prefix tokenization diverged from full-text tokenization; CE mask uses longest matching initial token run"
        );
    }

    Ok(matched)
}

/// Rebase response-relative `SyntaxSpan` UTF-8 byte offsets into `full_text` ChatML coordinates.
///
/// Verifies structurally that `raw_response` sits immediately before the trailing `im_end`
/// (`full_text.get(asst_start..asst_end) == Some(raw_response)`), which holds whether or not
/// `QWEN_EMPTY_THINK` was prepended to the assistant turn and even when `raw_response` also
/// appears verbatim inside the system or user prompt. Returns `None` if no valid spans remain
/// or if the structural suffix invariant does not match.
pub fn rebase_syntax_spans_to_chatml_assistant(
    full_text: &str,
    im_end: &str,
    raw_response: &str,
    spans: &[vox_tensor::data::SyntaxSpan],
) -> Option<Vec<vox_tensor::data::SyntaxSpan>> {
    if spans.is_empty() || raw_response.is_empty() {
        return None;
    }
    let Some(without_end) = full_text.strip_suffix(im_end) else {
        tracing::warn!(
            target: "vox_mens_train",
            "ChatML full_text missing trailing im_end; skipping syntax_spans"
        );
        return None;
    };
    let Some(asst_start) = without_end.len().checked_sub(raw_response.len()) else {
        tracing::warn!(
            target: "vox_mens_train",
            "ChatML full_text shorter than raw_response; skipping syntax_spans"
        );
        return None;
    };
    let asst_end = without_end.len();
    if full_text.get(asst_start..asst_end) != Some(raw_response) {
        tracing::warn!(
            target: "vox_mens_train",
            "ChatML assistant suffix did not match raw_response verbatim; skipping syntax_spans"
        );
        return None;
    }
    let mut rebased = Vec::with_capacity(spans.len());
    for span in spans {
        if !span.weight.is_finite()
            || span.weight <= 0.0
            || span.start >= span.end
            || span.end > raw_response.len()
        {
            continue;
        }
        rebased.push(vox_tensor::data::SyntaxSpan {
            start: asst_start + span.start,
            end: asst_start + span.end,
            weight: span.weight,
            kind: span.kind.clone(),
        });
    }
    if rebased.is_empty() {
        None
    } else {
        Some(rebased)
    }
}

/// Align byte-level syntax spans (from AST) to token indices and weights.
pub fn align_syntax_spans_to_tokens(
    encoding: &tokenizers::Encoding,
    spans: &[vox_tensor::data::SyntaxSpan],
    trunc_offset: usize,
) -> Vec<f32> {
    let mut weights = vec![1.0; encoding.len()];
    let offsets = encoding.get_offsets();

    if offsets.len() != weights.len() {
        return weights;
    }

    for span in spans {
        if !span.weight.is_finite() || span.weight <= 0.0 || span.start >= span.end {
            continue;
        }
        for (i, (start, end)) in offsets.iter().enumerate() {
            if *start < span.end && *end > span.start {
                weights[i] = weights[i].max(span.weight);
            }
        }
    }

    if trunc_offset > 0 {
        if trunc_offset < weights.len() {
            weights[trunc_offset..].to_vec()
        } else {
            vec![1.0]
        }
    } else {
        weights
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use vox_tensor::data::SyntaxSpan;

    fn test_word_tokenizer() -> Tokenizer {
        let tok_json = br#"{"version":"1.0","truncation":null,"padding":null,"added_tokens":[],"normalizer":null,"pre_tokenizer":{"type":"Whitespace"},"post_processor":null,"decoder":null,"model":{"type":"WordLevel","vocab":{"pub":0,"fn":1,"sq":2,"x":3,"<unk>":4},"unk_token":"<unk>"}}"#;
        Tokenizer::from_bytes(tok_json).expect("valid test tokenizer")
    }

    #[test]
    fn align_syntax_spans_ignores_non_finite_and_non_positive_weights() {
        let tok = test_word_tokenizer();
        let enc = tok.encode("pub fn sq x", true).expect("encode");
        let spans = vec![
            SyntaxSpan {
                start: 0,
                end: 3,
                weight: f32::INFINITY,
                kind: "inf".into(),
            },
            SyntaxSpan {
                start: 4,
                end: 6,
                weight: f32::NAN,
                kind: "nan".into(),
            },
            SyntaxSpan {
                start: 4,
                end: 6,
                weight: -2.0,
                kind: "neg".into(),
            },
            SyntaxSpan {
                start: 4,
                end: 6,
                weight: 0.0,
                kind: "zero".into(),
            },
            SyntaxSpan {
                start: 7,
                end: 9,
                weight: 2.5,
                kind: "diff_focus".into(),
            },
        ];
        let weights = align_syntax_spans_to_tokens(&enc, &spans, 0);
        assert_eq!(weights, vec![1.0, 1.0, 2.5, 1.0]);
    }
}
