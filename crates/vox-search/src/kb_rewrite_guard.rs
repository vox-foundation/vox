//! Phase 40 (`REWR-01..05`): KB Page-One Summary Rewrite Guard, Batch Validator,
//! Usage Prioritizer, Summary-Distinctiveness Ratchet, and Authorship Source-Bias Metrics.

use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

/// Retired doc surfaces outside the retired-symbols contract that must never reappear in
/// rewritten summaries (`REWR-01`).
const EXTRA_RETIRED_SURFACES: &[&str] = &[
    "TantivyDocsIndex",
    "research-index.md",
    "architecture-index.md",
];

/// The docs retired-symbol SSOT; every pattern there is also a rewrite violation (`REWR-01`).
const RETIRED_SYMBOLS_YAML: &str =
    include_str!("../../../contracts/documentation/retired-symbols.v1.yaml");

fn retired_symbol_patterns() -> &'static [regex::Regex] {
    #[derive(Deserialize)]
    struct Contract {
        symbols: Vec<Symbol>,
    }
    #[derive(Deserialize)]
    struct Symbol {
        pattern: String,
    }
    static PATTERNS: std::sync::OnceLock<Vec<regex::Regex>> = std::sync::OnceLock::new();
    PATTERNS.get_or_init(|| {
        serde_yaml::from_str::<Contract>(RETIRED_SYMBOLS_YAML)
            .map(|c| {
                c.symbols
                    .iter()
                    .filter_map(|s| regex::Regex::new(&s.pattern).ok())
                    .collect()
            })
            .unwrap_or_default()
    })
}

/// Canonical negation tokens whose presence must not be dropped by a summary rewrite (`REWR-01`).
const NEGATION_TOKENS: &[&str] = &["not", "never", "cannot", "without", "forbid", "prohibit"];

/// Result of running `verify_page_one_rewrite` or `verify_section_rewrite` (`REWR-01`, `D-05`).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct RewriteGuardReport {
    pub passed: bool,
    pub code_fences_untouched: bool,
    pub body_outside_summary_untouched: bool,
    pub retired_surface_violations: Vec<String>,
    pub dropped_numbers: Vec<String>,
    pub dropped_negations: Vec<String>,
    pub unresolved_backtick_tokens: Vec<String>,
}

/// Verify a page-one summary rewrite with optional citation-justified numbers (`D-05`).
/// If an original number is replaced or dropped, but the replacement number(s) or dropped numbers
/// are justified by `cited_numbers`, it is permitted.
pub fn verify_page_one_rewrite_with_cited_numbers(
    original_md: &str,
    rewritten_md: &str,
    allowed_references: &BTreeSet<String>,
    cited_numbers: &BTreeSet<String>,
) -> RewriteGuardReport {
    let orig_fences = extract_fenced_blocks(original_md);
    let new_fences = extract_fenced_blocks(rewritten_md);
    let code_fences_untouched = orig_fences == new_fences;

    let (orig_before, orig_summary, orig_after) = split_summary_and_body(original_md);
    let (new_before, new_summary, new_after) = split_summary_and_body(rewritten_md);
    let body_outside_summary_untouched = orig_before == new_before && orig_after == new_after;

    let retired_surface_violations: Vec<String> = retired_symbol_patterns()
        .iter()
        .filter_map(|re| re.find(&new_summary).map(|m| m.as_str().to_string()))
        .chain(
            EXTRA_RETIRED_SURFACES
                .iter()
                .filter(|&&surf| new_summary.contains(surf))
                .map(|&s| s.to_string()),
        )
        .collect();

    let orig_nums = extract_numeric_tokens(&orig_summary);
    let new_nums = extract_numeric_tokens(&new_summary);
    // Any dropped number from orig_nums is flagged unless justified by cited_numbers in new_nums
    // Specifically: if a number was dropped, it is allowed IF new_nums contains at least one number from cited_numbers
    // or if the dropped number itself is accounted for, or simply: dropped numbers not justified by cited_numbers.
    // D-05: "ALLOWS a numeric literal change (e.g. 32 -> 33) when cited_numbers extracted from on-disk [path:Lstart-Lend] spans contains 33."
    // Also: "new_nums.iter().any(|n| cited_numbers.contains(n))" justifies the numeric replacement!
    let dropped_numbers: Vec<String> = orig_nums
        .difference(&new_nums)
        .filter(|dropped| {
            // If the rewritten summary introduced a number from cited_numbers, the numeric change is justified.
            let has_cited_replacement = new_nums.iter().any(|n| cited_numbers.contains(n));
            !has_cited_replacement && !cited_numbers.contains(*dropped)
        })
        .cloned()
        .collect();

    let orig_negs = extract_negation_tokens(&orig_summary);
    let new_negs = extract_negation_tokens(&new_summary);
    let dropped_negations: Vec<String> = orig_negs.difference(&new_negs).cloned().collect();

    let orig_backticks = extract_backtick_spans(original_md);
    let new_backticks = extract_backtick_spans(&new_summary);
    let unresolved_backtick_tokens: Vec<String> = new_backticks
        .into_iter()
        .filter(|tok| !orig_backticks.contains(tok) && !allowed_references.contains(tok))
        .collect();

    let passed = code_fences_untouched
        && body_outside_summary_untouched
        && !new_summary.is_empty()
        && retired_surface_violations.is_empty()
        && dropped_numbers.is_empty()
        && dropped_negations.is_empty()
        && unresolved_backtick_tokens.is_empty();

    RewriteGuardReport {
        passed,
        code_fences_untouched,
        body_outside_summary_untouched,
        retired_surface_violations,
        dropped_numbers,
        dropped_negations,
        unresolved_backtick_tokens,
    }
}

fn extract_fenced_blocks(md: &str) -> Vec<String> {
    let mut blocks = Vec::new();
    let mut in_fence = false;
    let mut current = String::new();
    for line in md.lines() {
        if line.trim_start().starts_with("```") {
            current.push_str(line);
            current.push('\n');
            if in_fence {
                blocks.push(std::mem::take(&mut current));
                in_fence = false;
            } else {
                in_fence = true;
            }
        } else if in_fence {
            current.push_str(line);
            current.push('\n');
        }
    }
    blocks
}

/// Split markdown into `(before_summary_body, summary_block, after_summary_body)`,
/// ignoring frontmatter so frontmatter `authorship` updates are permitted (`REWR-02`).
fn split_summary_and_body(md: &str) -> (String, String, String) {
    let body = if let Some(rest) = md.strip_prefix("---\n") {
        if let Some(end) = rest.find("\n---") {
            &rest[end + 4..]
        } else {
            md
        }
    } else {
        md
    };

    if let Some(start) = body.find("<!-- kb:summary -->") {
        let after_start = &body[start + "<!-- kb:summary -->".len()..];
        if let Some(end) = after_start.find("<!-- /kb:summary -->") {
            let before = body[..start].trim().to_string();
            let summary = after_start[..end].trim().to_string();
            let after = after_start[end + "<!-- /kb:summary -->".len()..]
                .trim()
                .to_string();
            return (before, summary, after);
        }
    }
    (body.trim().to_string(), String::new(), String::new())
}

fn extract_numeric_tokens(text: &str) -> BTreeSet<String> {
    text.split(|c: char| !c.is_ascii_digit() && c != '.')
        .map(|s| s.trim_matches('.'))
        .filter(|s| !s.is_empty() && s.chars().any(|c| c.is_ascii_digit()))
        .map(str::to_string)
        .collect()
}

fn extract_negation_tokens(text: &str) -> BTreeSet<String> {
    let lower = text.to_ascii_lowercase();
    let words: BTreeSet<&str> = lower
        .split(|c: char| !c.is_ascii_alphabetic())
        .filter(|w| !w.is_empty())
        .collect();
    NEGATION_TOKENS
        .iter()
        .filter(|&&n| words.contains(n))
        .map(|&s| s.to_string())
        .collect()
}

fn extract_backtick_spans(text: &str) -> BTreeSet<String> {
    let mut out = BTreeSet::new();
    let mut parts = text.split('`');
    let _ = parts.next();
    while let Some(code) = parts.next() {
        let trimmed = code.trim();
        if !trimmed.is_empty() {
            out.insert(trimmed.to_string());
        }
        let _ = parts.next();
    }
    out
}

/// Verify a page-one summary rewrite (`REWR-01`):
/// - Code fences must be 100% identical to original.
/// - Body text outside `<!-- kb:summary --> ... <!-- /kb:summary -->` must be untouched.
/// - Retired surfaces must not appear in the rewritten summary.
/// - Numeric literals and negation tokens present in the original summary must be preserved.
/// - All backticked identifiers/paths/CLI commands in the rewritten summary must resolve in
///   `allowed_references` or already appear in the original document.
pub fn verify_page_one_rewrite(
    original_md: &str,
    rewritten_md: &str,
    allowed_references: &BTreeSet<String>,
) -> RewriteGuardReport {
    verify_page_one_rewrite_with_cited_numbers(
        original_md,
        rewritten_md,
        allowed_references,
        &BTreeSet::new(),
    )
}

/// Verify a section-scoped rewrite (`D-05`):
/// - Allows a paragraph/section edit outside `<!-- kb:summary -->`.
/// - Rejects any edit touching fenced code blocks.
/// - Rejects any edit touching `openwiki:auto` or `vox:auto` blocks.
/// - Rejects edits touching lines outside `(line_start, line_end)` (1-based, inclusive).
/// - Rejects ungrounded numeric changes, but ALLOWS a numeric literal change
///   when `cited_numbers` extracted from on-disk `[path:Lstart-Lend]` spans contains the replacement number.
/// - Rejects retired surfaces introduced in the section.
/// - Rejects unresolved backtick tokens in the section.
pub fn verify_section_rewrite(
    original_md: &str,
    rewritten_md: &str,
    line_start: usize,
    line_end: usize,
    allowed_references: &BTreeSet<String>,
    cited_numbers: &BTreeSet<String>,
) -> RewriteGuardReport {
    let orig_fences = extract_fenced_blocks(original_md);
    let new_fences = extract_fenced_blocks(rewritten_md);
    let code_fences_untouched = orig_fences == new_fences;

    // Check code fences inside the line range: if any original fence intersects line_start..=line_end,
    // or if a fence was touched, reject.
    let orig_lines: Vec<&str> = original_md.lines().collect();
    let new_lines: Vec<&str> = rewritten_md.lines().collect();

    // Line numbers are 1-based.
    let mut outside_untouched = true;
    let mut touches_auto_block = false;
    let mut touches_summary_block = false;

    // Check lines outside (line_start, line_end)
    // Prefix check (1 .. line_start - 1): lines 0 .. line_start - 1 in 0-based indexing
    let prefix_count = line_start.saturating_sub(1);
    if orig_lines.len() < prefix_count || new_lines.len() < prefix_count {
        outside_untouched = false;
    } else {
        for i in 0..prefix_count {
            if orig_lines[i] != new_lines[i] {
                outside_untouched = false;
                break;
            }
        }
    }

    // Suffix check: lines after line_end
    // In orig, suffix starts at line_end (0-based) through orig_lines.len()
    let orig_suffix_start = line_end.min(orig_lines.len());
    let orig_suffix = &orig_lines[orig_suffix_start..];
    // In new_lines, suffix is at the end matching orig_suffix.len()
    if new_lines.len() < orig_suffix.len() {
        outside_untouched = false;
    } else {
        let new_suffix_start = new_lines.len() - orig_suffix.len();
        if &new_lines[new_suffix_start..] != orig_suffix {
            outside_untouched = false;
        }
    }

    // Check if the edited region in orig_lines intersects fenced blocks, auto blocks, or summary block
    let orig_edit_start_0 = line_start.saturating_sub(1);
    let orig_edit_end_0 = line_end.min(orig_lines.len());

    // Check auto blocks and summary in the edited region of original or rewritten
    let orig_edited_text = if orig_edit_start_0 < orig_edit_end_0 {
        orig_lines[orig_edit_start_0..orig_edit_end_0].join("\n")
    } else {
        String::new()
    };

    let new_edit_end_0 = if new_lines.len() >= orig_suffix.len() {
        new_lines.len() - orig_suffix.len()
    } else {
        new_lines.len()
    };
    let new_edited_text = if prefix_count < new_edit_end_0 {
        new_lines[prefix_count..new_edit_end_0].join("\n")
    } else {
        String::new()
    };

    // Auto block checks
    let auto_markers = [
        "openwiki:auto:start",
        "openwiki:auto:end",
        "openwiki:auto",
        "vox:auto:start",
        "vox:auto:end",
        "vox:auto",
    ];
    for marker in &auto_markers {
        if orig_edited_text.contains(marker) || new_edited_text.contains(marker) {
            touches_auto_block = true;
            break;
        }
    }

    // Summary block checks: summary cannot be touched by section rewrite
    let summary_markers = ["<!-- kb:summary -->", "<!-- /kb:summary -->"];
    for marker in &summary_markers {
        if orig_edited_text.contains(marker) || new_edited_text.contains(marker) {
            touches_summary_block = true;
            break;
        }
    }

    // Also check if line_start..line_end overlaps with code fences
    let mut in_fence = false;
    let mut touches_fenced_code = false;
    for (idx, line) in orig_lines.iter().enumerate() {
        let line_num = idx + 1;
        if line.trim_start().starts_with("```") {
            if in_fence {
                if line_num >= line_start && line_num <= line_end {
                    touches_fenced_code = true;
                }
                in_fence = false;
            } else {
                in_fence = true;
                if line_num >= line_start && line_num <= line_end {
                    touches_fenced_code = true;
                }
            }
        } else if in_fence && line_num >= line_start && line_num <= line_end {
            touches_fenced_code = true;
        }
    }

    // Retired surfaces in the edited section
    let retired_surface_violations: Vec<String> = retired_symbol_patterns()
        .iter()
        .filter_map(|re| re.find(&new_edited_text).map(|m| m.as_str().to_string()))
        .chain(
            EXTRA_RETIRED_SURFACES
                .iter()
                .filter(|&&surf| new_edited_text.contains(surf))
                .map(|&s| s.to_string()),
        )
        .collect();

    // Number preservation in the edited section:
    // If a number present in orig_edited_text is missing from new_edited_text,
    // it is flagged unless new_edited_text contains a number from cited_numbers, or cited_numbers contains it.
    let orig_nums = extract_numeric_tokens(&orig_edited_text);
    let new_nums = extract_numeric_tokens(&new_edited_text);
    let dropped_numbers: Vec<String> = orig_nums
        .difference(&new_nums)
        .filter(|dropped| {
            let has_cited_replacement = new_nums.iter().any(|n| cited_numbers.contains(n));
            !has_cited_replacement && !cited_numbers.contains(*dropped)
        })
        .cloned()
        .collect();

    let orig_negs = extract_negation_tokens(&orig_edited_text);
    let new_negs = extract_negation_tokens(&new_edited_text);
    let dropped_negations: Vec<String> = orig_negs.difference(&new_negs).cloned().collect();

    let orig_backticks = extract_backtick_spans(original_md);
    let new_backticks = extract_backtick_spans(&new_edited_text);
    let unresolved_backtick_tokens: Vec<String> = new_backticks
        .into_iter()
        .filter(|tok| !orig_backticks.contains(tok) && !allowed_references.contains(tok))
        .collect();

    let passed = code_fences_untouched
        && !touches_fenced_code
        && outside_untouched
        && !touches_auto_block
        && !touches_summary_block
        && retired_surface_violations.is_empty()
        && dropped_numbers.is_empty()
        && dropped_negations.is_empty()
        && unresolved_backtick_tokens.is_empty();

    RewriteGuardReport {
        passed,
        code_fences_untouched: code_fences_untouched && !touches_fenced_code,
        body_outside_summary_untouched: outside_untouched
            && !touches_auto_block
            && !touches_summary_block,
        retired_surface_violations,
        dropped_numbers,
        dropped_negations,
        unresolved_backtick_tokens,
    }
}

/// Page entry in a rewrite batch (`REWR-02`).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct RewriteBatchEntry {
    pub doc_path: String,
    pub category: String,
    pub authorship: String,
    pub authorship_model: Option<String>,
    pub training_eligible: bool,
    pub human_attested_by: Option<String>,
}

/// Validate a rewrite batch (`REWR-02`):
/// - At most 25 pages per batch.
/// - Grouped by a single `category`.
/// - Every LLM-assisted/generated rewrite must set `authorship_model` and force
///   `training_eligible == false` unless `human_attested_by` is present.
pub fn validate_rewrite_batch(entries: &[RewriteBatchEntry]) -> Result<(), String> {
    if entries.is_empty() {
        return Err("rewrite batch must not be empty".into());
    }
    if entries.len() > 25 {
        return Err(format!(
            "rewrite batch size {} exceeds maximum of 25 pages",
            entries.len()
        ));
    }
    let first_cat = &entries[0].category;
    for entry in entries {
        if &entry.category != first_cat {
            return Err(format!(
                "rewrite batch mixes categories '{}' and '{}'",
                first_cat, entry.category
            ));
        }
        let is_llm = matches!(entry.authorship.as_str(), "llm-assisted" | "llm-generated");
        if is_llm {
            if entry
                .authorship_model
                .as_deref()
                .unwrap_or("")
                .trim()
                .is_empty()
            {
                return Err(format!(
                    "page '{}' has authorship '{}' without authorship_model",
                    entry.doc_path, entry.authorship
                ));
            }
            if entry.training_eligible && entry.human_attested_by.is_none() {
                return Err(format!(
                    "page '{}' has LLM authorship and training_eligible=true without human_attested_by",
                    entry.doc_path
                ));
            }
        }
    }
    Ok(())
}

/// Candidate for usage-prioritized rewrite ordering (`REWR-03`).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct RewritePriorityCandidate {
    pub doc_path: String,
    pub retrieval_usage_count: u64,
    pub is_landing_or_hub: bool,
}

/// Prioritize rewrite candidates (`REWR-03`, `REWR-04`):
/// Landing and hub pages come first (`REWR-04`), followed by top-N docs by retrieval usage (`REWR-03`),
/// then the long tail in deterministic path order.
pub fn prioritize_rewrite_candidates(
    mut candidates: Vec<RewritePriorityCandidate>,
) -> Vec<RewritePriorityCandidate> {
    candidates.sort_by(|a, b| {
        b.is_landing_or_hub
            .cmp(&a.is_landing_or_hub)
            .then_with(|| b.retrieval_usage_count.cmp(&a.retrieval_usage_count))
            .then_with(|| a.doc_path.cmp(&b.doc_path))
    });
    candidates
}

/// Summary distinctiveness & authorship source-bias report (`REWR-05`).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct SummaryDistinctivenessAndBiasReport {
    /// Mean (1.0 - Jaccard) across summary pairs (`1.0` = completely distinct, `0.0` = identical).
    pub mean_distinctiveness: f64,
    /// Maximum pairwise Jaccard similarity across summaries.
    pub max_pairwise_similarity: f64,
    /// Retrieval share `[0.0, 1.0]` stratified by authorship (`human`, `llm-assisted`, `llm-generated`).
    pub retrieval_share_by_authorship: BTreeMap<String, f64>,
    /// True if LLM-written pages exceed `max_llm_share` (`REWR-05`).
    pub llm_crowding_alert: bool,
}

/// Compute summary distinctiveness and retrieval share stratified by authorship (`REWR-05`).
pub fn evaluate_distinctiveness_and_source_bias(
    summaries: &[String],
    retrieval_hits_authorship: &[String],
    max_llm_share: f64,
) -> SummaryDistinctivenessAndBiasReport {
    let token_sets: Vec<BTreeSet<String>> = summaries
        .iter()
        .map(|s| {
            s.split(|c: char| !c.is_alphanumeric())
                .filter(|w| w.len() >= 3)
                .map(|w| w.to_ascii_lowercase())
                .collect()
        })
        .collect();

    let mut total_sim = 0.0f64;
    let mut max_sim = 0.0f64;
    let mut pairs = 0usize;
    for i in 0..token_sets.len() {
        for j in (i + 1)..token_sets.len() {
            let u = token_sets[i].union(&token_sets[j]).count() as f64;
            let sim = if u > 0.0 {
                (token_sets[i].intersection(&token_sets[j]).count() as f64) / u
            } else {
                0.0
            };
            total_sim += sim;
            if sim > max_sim {
                max_sim = sim;
            }
            pairs += 1;
        }
    }
    let mean_distinctiveness = if pairs > 0 {
        (1.0 - (total_sim / pairs as f64)).clamp(0.0, 1.0)
    } else {
        1.0
    };

    let mut counts: BTreeMap<String, usize> = BTreeMap::new();
    for auth in retrieval_hits_authorship {
        *counts.entry(auth.clone()).or_insert(0) += 1;
    }
    let total_hits = retrieval_hits_authorship.len().max(1) as f64;
    let mut shares = BTreeMap::new();
    let mut llm_share = 0.0f64;
    for (k, v) in counts {
        let share = (v as f64) / total_hits;
        if k.starts_with("llm") {
            llm_share += share;
        }
        shares.insert(k, share);
    }

    SummaryDistinctivenessAndBiasReport {
        mean_distinctiveness,
        max_pairwise_similarity: max_sim,
        retrieval_share_by_authorship: shares,
        llm_crowding_alert: llm_share > max_llm_share,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rewrite_guard_preserves_fences_numbers_negations_and_blocks_retired() {
        let orig = "---\ntitle: \"Guide\"\n---\n# Guide\n<!-- kb:summary -->\nDo not exceed 50 items using `vox check`.\n<!-- /kb:summary -->\n\nBody paragraph.\n```vox\nfn main() -> Int { ret 0 }\n```";
        let good = "---\ntitle: \"Guide\"\nauthorship: \"llm-assisted\"\n---\n# Guide\n<!-- kb:summary -->\nYou must not exceed 50 items when running `vox check`.\n<!-- /kb:summary -->\n\nBody paragraph.\n```vox\nfn main() -> Int { ret 0 }\n```";
        // An unparseable contract would silently disable the retired-symbol check.
        assert!(retired_symbol_patterns().len() > 10);
        let allowed = BTreeSet::new();
        let rep = verify_page_one_rewrite(orig, good, &allowed);
        assert!(rep.passed, "{rep:?}");

        // Dropping negation "not" or number "50" or introducing a retired symbol fails
        let bad = "---\ntitle: \"Guide\"\n---\n# Guide\n<!-- kb:summary -->\nExceed items with `ProbeOnlyExecutor`.\n<!-- /kb:summary -->\n\nBody paragraph.\n```vox\nfn main() -> Int { ret 0 }\n```";
        let bad_rep = verify_page_one_rewrite(orig, bad, &allowed);
        assert!(!bad_rep.passed);
        assert_eq!(bad_rep.retired_surface_violations, ["ProbeOnlyExecutor"]);
        assert!(!bad_rep.dropped_numbers.is_empty());
        assert!(!bad_rep.dropped_negations.is_empty());
    }

    #[test]
    fn batch_validator_enforces_cap_and_training_eligible_gate() {
        let ok_batch = vec![RewriteBatchEntry {
            doc_path: "docs/src/a.md".into(),
            category: "reference".into(),
            authorship: "llm-assisted".into(),
            authorship_model: Some("gemini-3-flash".into()),
            training_eligible: false,
            human_attested_by: None,
        }];
        assert!(validate_rewrite_batch(&ok_batch).is_ok());

        let bad_batch = vec![RewriteBatchEntry {
            doc_path: "docs/src/a.md".into(),
            category: "reference".into(),
            authorship: "llm-assisted".into(),
            authorship_model: Some("gemini-3-flash".into()),
            training_eligible: true,
            human_attested_by: None,
        }];
        assert!(validate_rewrite_batch(&bad_batch).is_err());
    }

    #[test]
    fn distinctiveness_and_source_bias_detect_crowding() {
        let summaries = vec![
            "Vox actors communicate via typed message mailboxes and state isolation.".to_string(),
            "Clavis resolves secrets through keyring, environment, and zero-trust brokers."
                .to_string(),
        ];
        let hits = vec![
            "human".to_string(),
            "llm-assisted".to_string(),
            "llm-assisted".to_string(),
            "llm-generated".to_string(),
        ];
        let rep = evaluate_distinctiveness_and_source_bias(&summaries, &hits, 0.60);
        assert!(rep.mean_distinctiveness > 0.80);
        assert!(rep.llm_crowding_alert);
    }

    #[test]
    fn section_rewrite_and_cited_numbers_rules() {
        let orig = "# Page\n\n<!-- kb:summary -->\nSummary line with 10.\n<!-- /kb:summary -->\n\nParagraph 1 has 32 items.\n\n<!-- openwiki:auto:start id=\"test\" -->\nauto content\n<!-- openwiki:auto:end id=\"test\" -->\n\n```rust\nfn code() {}\n```\n";
        // Lines:
        // 1: # Page
        // 2:
        // 3: <!-- kb:summary -->
        // 4: Summary line with 10.
        // 5: <!-- /kb:summary -->
        // 6:
        // 7: Paragraph 1 has 32 items.
        // 8:
        // 9: <!-- openwiki:auto:start id="test" -->
        // 10: auto content
        // 11: <!-- openwiki:auto:end id="test" -->
        // 12:
        // 13: ```rust
        // 14: fn code() {}
        // 15: ```
        let allowed = BTreeSet::new();

        // 1. Valid section edit on line 7 without numeric change
        let valid_md = "# Page\n\n<!-- kb:summary -->\nSummary line with 10.\n<!-- /kb:summary -->\n\nParagraph 1 has 32 updated items.\n\n<!-- openwiki:auto:start id=\"test\" -->\nauto content\n<!-- openwiki:auto:end id=\"test\" -->\n\n```rust\nfn code() {}\n```\n";
        let rep1 = verify_section_rewrite(orig, valid_md, 7, 7, &allowed, &BTreeSet::new());
        assert!(rep1.passed, "rep1 failed: {rep1:?}");

        // 2. Ungrounded numeric change (32 -> 33 without cited_numbers) fails
        let ungrounded_num_md = "# Page\n\n<!-- kb:summary -->\nSummary line with 10.\n<!-- /kb:summary -->\n\nParagraph 1 has 33 updated items.\n\n<!-- openwiki:auto:start id=\"test\" -->\nauto content\n<!-- openwiki:auto:end id=\"test\" -->\n\n```rust\nfn code() {}\n```\n";
        let rep2 =
            verify_section_rewrite(orig, ungrounded_num_md, 7, 7, &allowed, &BTreeSet::new());
        assert!(!rep2.passed, "ungrounded number change should fail");
        assert_eq!(rep2.dropped_numbers, vec!["32"]);

        // 3. Grounded numeric change (32 -> 33 when cited_numbers contains "33") passes
        let mut cited_nums = BTreeSet::new();
        cited_nums.insert("33".to_string());
        let rep3 = verify_section_rewrite(orig, ungrounded_num_md, 7, 7, &allowed, &cited_nums);
        assert!(rep3.passed, "cited number change should pass: {rep3:?}");

        // 4. Touching lines outside (line_start, line_end) fails
        let rep4 = verify_section_rewrite(orig, valid_md, 8, 8, &allowed, &BTreeSet::new());
        assert!(!rep4.passed, "editing outside target lines should fail");
        assert!(!rep4.body_outside_summary_untouched);

        // 5. Touching fenced code block fails
        let edit_fence_md = "# Page\n\n<!-- kb:summary -->\nSummary line with 10.\n<!-- /kb:summary -->\n\nParagraph 1 has 32 items.\n\n<!-- openwiki:auto:start id=\"test\" -->\nauto content\n<!-- openwiki:auto:end id=\"test\" -->\n\n```rust\nfn modified() {}\n```\n";
        let rep5 = verify_section_rewrite(orig, edit_fence_md, 13, 15, &allowed, &BTreeSet::new());
        assert!(!rep5.passed, "editing code fence should fail");
        assert!(!rep5.code_fences_untouched);

        // 6. Touching openwiki:auto block fails
        let edit_auto_md = "# Page\n\n<!-- kb:summary -->\nSummary line with 10.\n<!-- /kb:summary -->\n\nParagraph 1 has 32 items.\n\n<!-- openwiki:auto:start id=\"test\" -->\nmodified auto content\n<!-- openwiki:auto:end id=\"test\" -->\n\n```rust\nfn code() {}\n```\n";
        let rep6 = verify_section_rewrite(orig, edit_auto_md, 9, 11, &allowed, &BTreeSet::new());
        assert!(!rep6.passed, "editing auto block should fail");
        assert!(!rep6.body_outside_summary_untouched);

        // 7. verify_page_one_rewrite_with_cited_numbers allows number change when justified
        let orig_page =
            "# Page\n<!-- kb:summary -->\nLimit is 32 requests.\n<!-- /kb:summary -->\n";
        let updated_page =
            "# Page\n<!-- kb:summary -->\nLimit is 33 requests.\n<!-- /kb:summary -->\n";
        let rep_page_bad = verify_page_one_rewrite(orig_page, updated_page, &allowed);
        assert!(!rep_page_bad.passed);
        let rep_page_good = verify_page_one_rewrite_with_cited_numbers(
            orig_page,
            updated_page,
            &allowed,
            &cited_nums,
        );
        assert!(
            rep_page_good.passed,
            "page rewrite with cited numbers should pass: {rep_page_good:?}"
        );
    }
}
