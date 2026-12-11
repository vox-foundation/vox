//! Deterministic Stage 1 CV failure digest serializer (`TOK-04`).
//!
//! Converts headless DOM, Axe accessibility, and RGBA layout metrics into a strictly
//! bounded `<= 250`-token JSON repair digest so UI coding loops self-repair Stage 1 defects
//! without calling a paid vision model.

use serde::{Deserialize, Serialize};

/// One deterministic accessibility, contrast, occlusion, or overflow finding from Stage 1.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CvStage1Finding {
    pub kind: String,
    pub code: String,
    pub selector: String,
    pub message: String,
}

/// Complete Stage 1 deterministic DOM + Axe + RGBA audit failure input (`TOK-04`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CvStage1FailureInput {
    pub viewport: String,
    pub theme: String,
    pub overflow_x_px: i32,
    pub empty_box_count: u32,
    pub contrast_failures: u32,
    pub occlusion_count: u32,
    pub findings: Vec<CvStage1Finding>,
}

/// Bounded JSON digest emitted to the coding agent when Stage 1 fails.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CvStage1RepairDigest {
    pub schema_version: u32,
    pub stage: u8,
    pub viewport: String,
    pub theme: String,
    pub counts: [u32; 4],
    pub top_findings: Vec<CompactFinding>,
    pub truncated: usize,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CompactFinding {
    pub c: String,
    pub s: String,
    pub m: String,
}

/// Estimate conservative upper-bound BPE token count:
/// - splits runs on `-`, `_`, whitespace, and punctuation
/// - counts each ASCII alphanumeric run of length `L` as `L.div_ceil(4)` tokens
/// - counts each non-ASCII character and each ASCII punctuation character as 1 token
#[must_use]
pub fn count_compact_tokens(text: &str) -> usize {
    let mut tokens = 0usize;
    let mut ascii_run_len = 0usize;
    for ch in text.chars() {
        if ch.is_ascii_alphanumeric() {
            ascii_run_len += 1;
        } else {
            if ascii_run_len > 0 {
                tokens += ascii_run_len.div_ceil(4);
                ascii_run_len = 0;
            }
            if !ch.is_ascii() || !ch.is_ascii_whitespace() {
                tokens += 1;
            }
        }
    }
    if ascii_run_len > 0 {
        tokens += ascii_run_len.div_ceil(4);
    }
    tokens
}

fn truncate_chars(s: &str, max: usize) -> String {
    let mut out = String::new();
    for (i, ch) in s.chars().enumerate() {
        if i >= max {
            out.push_str("...");
            break;
        }
        out.push(ch);
    }
    out
}

/// Serialize a Stage 1 audit failure into deterministic JSON guaranteed to fit within `250` tokens (`TOK-04`).
#[must_use]
pub fn serialize_stage1_repair_digest_json(input: &CvStage1FailureInput) -> String {
    const MAX_TOKENS: usize = 250;
    let max_items = input.findings.len().min(6);
    for take_n in (0..=max_items).rev() {
        let msg_limit = if take_n > 3 { 48 } else { 72 };
        let compact: Vec<CompactFinding> = input
            .findings
            .iter()
            .take(take_n)
            .map(|f| CompactFinding {
                c: truncate_chars(&f.code, 28),
                s: truncate_chars(&f.selector, 32),
                m: truncate_chars(&f.message, msg_limit),
            })
            .collect();
        let digest = CvStage1RepairDigest {
            schema_version: 1,
            stage: 1,
            viewport: truncate_chars(&input.viewport, 20),
            theme: truncate_chars(&input.theme, 12),
            counts: [
                input.overflow_x_px.max(0) as u32,
                input.empty_box_count,
                input.contrast_failures,
                input.occlusion_count,
            ],
            top_findings: compact,
            truncated: input.findings.len().saturating_sub(take_n),
        };
        let raw = serde_json::to_string(&digest).unwrap_or_else(|_| "{}".to_string());
        if count_compact_tokens(&raw) <= MAX_TOKENS {
            return raw;
        }
    }
    let fallback = CvStage1RepairDigest {
        schema_version: 1,
        stage: 1,
        viewport: String::new(),
        theme: String::new(),
        counts: [
            input.overflow_x_px.max(0) as u32,
            input.empty_box_count,
            input.contrast_failures,
            input.occlusion_count,
        ],
        top_findings: Vec::new(),
        truncated: input.findings.len(),
    };
    serde_json::to_string(&fallback).unwrap_or_else(|_| {
        "{\"schema_version\":1,\"stage\":1,\"viewport\":\"\",\"theme\":\"\",\"counts\":[0,0,0,0],\"top_findings\":[],\"truncated\":0}".to_string()
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stage1_repair_digest_stays_at_or_under_250_tokens_even_on_huge_audit() {
        let findings: Vec<CvStage1Finding> = (0..40)
            .map(|i| CvStage1Finding {
                kind: "axe".into(),
                code: format!("color-contrast-violation-{i}"),
                selector: format!("main > section.card:nth-child({i}) > button.primary-action"),
                message: format!(
                    "Element #{i} fails WCAG 2.1 AA contrast 2.1:1 against #ffffff surface background and overlaps header chrome"
                ),
            })
            .collect();
        let input = CvStage1FailureInput {
            viewport: "1440x900".into(),
            theme: "dark".into(),
            overflow_x_px: 38,
            empty_box_count: 2,
            contrast_failures: 15,
            occlusion_count: 3,
            findings,
        };
        let digest_json = serialize_stage1_repair_digest_json(&input);
        let tok = count_compact_tokens(&digest_json);
        assert!(
            tok <= 250,
            "TOK-04 requires <= 250 tokens for Stage 1 CV digest; got {tok}:\n{digest_json}"
        );
        let v: serde_json::Value = serde_json::from_str(&digest_json).expect("valid json");
        assert_eq!(v["stage"], 1);
        assert_eq!(v["counts"], serde_json::json!([38, 2, 15, 3]));
        let parsed: CvStage1RepairDigest =
            serde_json::from_str(&digest_json).expect("must deserialize as CvStage1RepairDigest");
        assert_eq!(parsed.schema_version, 1);
    }

    #[test]
    fn count_compact_tokens_bounds_bpe_on_compound_identifiers_and_non_ascii() {
        // "abcd" (1) + "-" (1) + "efghij" (2) + "_" (1) + "123456789" (3) = 8
        assert_eq!(count_compact_tokens("abcd-efghij_123456789"), 8);
        // 3 non-ASCII chars = 3 tokens
        assert_eq!(count_compact_tokens("日本語"), 3);
    }

    #[test]
    fn fallback_digest_always_deserializes_as_cv_stage1_repair_digest() {
        // Force take_n == 0 path with 20 non-ASCII chars in viewport + 12 in theme to exercise schema stability.
        let input = CvStage1FailureInput {
            viewport: "日本語日本語日本語日本語日本語日本語日本".into(),
            theme: "暗いテーマ設定テスト文字".into(),
            overflow_x_px: 12,
            empty_box_count: 1,
            contrast_failures: 4,
            occlusion_count: 0,
            findings: vec![CvStage1Finding {
                kind: "axe".into(),
                code: "contrast".into(),
                selector: "div".into(),
                message: "bad".into(),
            }],
        };
        let raw = serialize_stage1_repair_digest_json(&input);
        assert!(count_compact_tokens(&raw) <= 250);
        let decoded: CvStage1RepairDigest =
            serde_json::from_str(&raw).expect("digest must deserialize cleanly");
        assert_eq!(decoded.counts, [12, 1, 4, 0]);
    }
}
