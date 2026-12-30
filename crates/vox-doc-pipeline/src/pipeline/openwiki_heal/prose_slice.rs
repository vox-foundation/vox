use std::fs;
use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::claims::hasher::hash_normalized_code;
use crate::pipeline::openwiki_inplace::CodeFenceTracker;

use super::tier2_gates::{
    Tier2ProseHealCandidate, Tier2SectionEdit, render_unified_diff,
    verify_tier2_candidate_four_gates,
};

/// Slice representing an enclosing prose section / paragraph for surgical rewrite (`D-05`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProseSectionSlice {
    pub line_start: usize,
    pub line_end: usize,
    pub section_heading: Option<String>,
    pub prose_text: String,
}

/// Trait for section-scoped prose rewriting (`D-05`, `LLM-HEAL-03`).
pub trait SectionProseRewriter {
    fn rewrite_section(
        &self,
        doc_rel_path: &str,
        section: &ProseSectionSlice,
        evidence_citations: &[String],
        evidence_spans: &[crate::claims::llm_verifier::EvidenceSpan],
    ) -> Option<String>;
}

/// Locate the enclosing paragraph/section of a target line in markdown (`D-05`).
/// Returns `None` if `target_line` is inside frontmatter, a code fence, or an `openwiki:auto` fence.
pub fn extract_enclosing_prose_section(
    markdown: &str,
    target_line: usize,
) -> Option<ProseSectionSlice> {
    if target_line == 0 {
        return None;
    }
    let norm_md = markdown.replace("\r\n", "\n");
    let lines: Vec<&str> = norm_md.lines().collect();
    if target_line > lines.len() {
        return None;
    }

    // Identify frontmatter range
    let mut fm_end = 0;
    if lines.first().is_some_and(|l| l.trim() == "---") {
        for (i, line) in lines.iter().enumerate().skip(1) {
            if line.trim() == "---" {
                fm_end = i + 1;
                break;
            }
        }
    }
    if target_line <= fm_end {
        return None;
    }

    // Track fenced blocks and openwiki:auto blocks
    let mut fence_tracker = CodeFenceTracker::default();
    let mut in_auto_fence = false;
    let mut current_heading: Option<String> = None;

    // Check line by line up to target_line
    for (i, line) in lines.iter().enumerate() {
        let line_num = i + 1;
        let trimmed = line.trim();

        if fence_tracker.step(line) {
            if line_num == target_line {
                return None;
            }
            continue;
        }

        if trimmed.contains("openwiki:auto:start") {
            in_auto_fence = true;
            if line_num == target_line {
                return None;
            }
            continue;
        }
        if trimmed.contains("openwiki:auto:end") {
            in_auto_fence = false;
            if line_num == target_line {
                return None;
            }
            continue;
        }
        if in_auto_fence && line_num == target_line {
            return None;
        }

        if trimmed.starts_with('#') {
            current_heading = Some(trimmed.to_string());
            if line_num == target_line {
                return None; // Heading itself is not a prose paragraph
            }
        }
        if line_num == target_line {
            break;
        }
    }

    if fence_tracker.is_in_fence() || in_auto_fence {
        return None;
    }

    // Now expand around target_line (1-based index: target_line - 1 in 0-based lines) to find the paragraph boundaries
    let target_idx = target_line - 1;
    if lines[target_idx].trim().is_empty() {
        return None;
    }

    // Find start of paragraph (moving backwards until empty line, heading, fence, comment, or auto marker)
    let mut start_idx = target_idx;
    while start_idx > fm_end {
        let prev = start_idx - 1;
        let trimmed = lines[prev].trim();
        if trimmed.is_empty()
            || trimmed.starts_with('#')
            || trimmed.starts_with("```")
            || trimmed.starts_with("~~~")
            || trimmed.contains("openwiki:auto:start")
            || trimmed.contains("openwiki:auto:end")
            || trimmed.starts_with("<!--")
            || trimmed.starts_with("{/*")
        {
            break;
        }
        start_idx = prev;
    }

    // Find end of paragraph (moving forwards until empty line, heading, fence, comment, or auto marker)
    let mut end_idx = target_idx;
    while end_idx + 1 < lines.len() {
        let next = end_idx + 1;
        let trimmed = lines[next].trim();
        if trimmed.is_empty()
            || trimmed.starts_with('#')
            || trimmed.starts_with("```")
            || trimmed.starts_with("~~~")
            || trimmed.contains("openwiki:auto:start")
            || trimmed.contains("openwiki:auto:end")
            || trimmed.starts_with("<!--")
            || trimmed.starts_with("{/*")
        {
            break;
        }
        end_idx = next;
    }

    // In a list or table, only the item that holds the claim is rewritten.
    if let Some(item) = (start_idx..=target_idx)
        .rev()
        .find(|&i| starts_item(lines[i]))
    {
        start_idx = item;
    }
    if let Some(next) = (target_idx + 1..=end_idx).find(|&i| starts_item(lines[i])) {
        end_idx = next - 1;
    }

    let slice_lines = &lines[start_idx..=end_idx];
    let prose_text = slice_lines.join("\n");

    Some(ProseSectionSlice {
        line_start: start_idx + 1,
        line_end: end_idx + 1,
        section_heading: current_heading,
        prose_text,
    })
}

/// Whether a line opens a list item or is a table row.
fn starts_item(line: &str) -> bool {
    let l = line.trim_start();
    l.starts_with('|')
        || ["- ", "* ", "+ "].iter().any(|m| l.starts_with(m))
        || l.split_once(". ")
            .is_some_and(|(n, _)| n.parse::<u32>().is_ok())
}

/// Replies arrive trimmed, which would move a nested list item out to the top level.
fn with_indent_of(original: &str, replacement: String) -> String {
    let indent = &original[..original.len() - original.trim_start().len()];
    if replacement.starts_with([' ', '\t']) {
        return replacement;
    }
    format!("{indent}{replacement}")
}

/// The rewriter is shown the section's heading for context and sometimes repeats it. The heading
/// sits outside the replaced lines, so a repeated one would appear twice on the page.
fn without_echoed_heading(replacement: &str, heading: Option<&str>) -> String {
    let text = replacement.trim_start_matches('\n');
    match (text.split_once('\n'), heading) {
        (Some((first, rest)), Some(h))
            if first.trim().trim_start_matches("HEADING CONTEXT:").trim() == h =>
        {
            rest.trim_start_matches('\n').to_string()
        }
        _ => replacement.to_string(),
    }
}

/// Synthesize a surgical, section-scoped Tier-2 prose heal patch (`D-05`, `LLM-HEAL-03`).
/// Locates the enclosing paragraph of `claim_line`, executes `rewriter`, applies the section diff,
/// validates all 4 deterministic gates via `verify_tier2_candidate_four_gates`, and optionally
/// confirms that an entailment `judge` does not score the patched claim as `Drifted`.
pub fn synthesize_section_scoped_prose_heal(
    repo_root: &Path,
    doc_rel_path: &str,
    claim_line: usize,
    evidence_citations: &[String],
    evidence_spans: &[crate::claims::llm_verifier::EvidenceSpan],
    rewriter: &dyn SectionProseRewriter,
    judge: Option<&dyn crate::claims::llm_verifier::ClaimEntailmentJudge>,
) -> Result<Tier2ProseHealCandidate, String> {
    let full = repo_root.join(doc_rel_path);
    let original_md =
        fs::read_to_string(&full).map_err(|e| format!("failed to read {}: {e}", full.display()))?;
    synthesize_section_scoped_prose_heal_from_markdown(
        repo_root,
        doc_rel_path,
        &original_md,
        claim_line,
        evidence_citations,
        evidence_spans,
        rewriter,
        judge,
    )
}

/// Pure snapshot-consistent variant of [`synthesize_section_scoped_prose_heal`] operating on an
/// already-read `original_md` snapshot so async callers never splice onto stale line numbers if
/// the file on disk mutates concurrently.
#[allow(clippy::too_many_arguments)]
pub fn synthesize_section_scoped_prose_heal_from_markdown(
    repo_root: &Path,
    doc_rel_path: &str,
    original_md: &str,
    claim_line: usize,
    evidence_citations: &[String],
    evidence_spans: &[crate::claims::llm_verifier::EvidenceSpan],
    rewriter: &dyn SectionProseRewriter,
    judge: Option<&dyn crate::claims::llm_verifier::ClaimEntailmentJudge>,
) -> Result<Tier2ProseHealCandidate, String> {
    let norm_orig = original_md.replace("\r\n", "\n");
    let section = extract_enclosing_prose_section(&norm_orig, claim_line).ok_or_else(|| {
        format!("failed to extract enclosing prose section at line {claim_line} in {doc_rel_path}")
    })?;

    let replacement = rewriter
        .rewrite_section(doc_rel_path, &section, evidence_citations, evidence_spans)
        .ok_or_else(|| "rewriter yielded no replacement prose".to_string())?
        .replace("\r\n", "\n");
    let replacement = without_echoed_heading(&replacement, section.section_heading.as_deref());
    let replacement = with_indent_of(&section.prose_text, replacement);

    let orig_lines: Vec<&str> = norm_orig.lines().collect();
    let mut new_lines = Vec::with_capacity(orig_lines.len());
    let start_0 = section.line_start - 1;
    let end_0 = section.line_end - 1;

    for i in 0..start_0 {
        if i < orig_lines.len() {
            new_lines.push(orig_lines[i].to_string());
        }
    }
    for rline in replacement.lines() {
        new_lines.push(rline.to_string());
    }
    for line in orig_lines.iter().skip(end_0 + 1) {
        new_lines.push(line.to_string());
    }
    let mut patched_markdown = new_lines.join("\n");
    if norm_orig.ends_with('\n') && !patched_markdown.ends_with('\n') {
        patched_markdown.push('\n');
    }

    let gate_report = verify_tier2_candidate_four_gates(
        repo_root,
        doc_rel_path,
        &norm_orig,
        &patched_markdown,
        evidence_citations,
    );
    if !gate_report.passed {
        return Err(format!(
            "four gates failed: {:?}; rejected text: {replacement:?}",
            gate_report.diagnostics
        ));
    }

    // Entailment check: if judge is provided, score the patched claim
    if let Some(j) = judge {
        let patched_claim = crate::claims::llm_verifier::DocClaimCandidate {
            doc_path: doc_rel_path.to_string(),
            line: section.line_start,
            claim_text: replacement.clone(),
            symbol_anchors: Vec::new(),
            symbol_span_hash: String::new(),
        };
        if let Some(out) = j.judge(&patched_claim, evidence_spans)
            && out.verdict == crate::claims::llm_verifier::ClaimVerdictKind::Drifted
        {
            return Err(format!(
                "patched prose remains drifted under entailment judge: {}",
                out.rationale
            ));
        }
    }

    let summary = format!(
        "{doc_rel_path}:L{}-L{}: section prose rewrite grounded in citations",
        section.line_start, section.line_end
    );
    let unified_diff = render_unified_diff(&norm_orig, &patched_markdown, doc_rel_path);

    Ok(Tier2ProseHealCandidate {
        doc_path: doc_rel_path.to_string(),
        summary,
        unified_diff,
        original_hash: hash_normalized_code(original_md),
        patched_markdown,
        evidence_citations: evidence_citations.to_vec(),
        gate_report,
        draft_pr: None,
        section_edit: Some(Tier2SectionEdit {
            line_start: section.line_start,
            line_end: section.line_end,
            replacement_prose: replacement,
        }),
    })
}

#[cfg(test)]
mod rewrite_scope_tests {
    use super::{extract_enclosing_prose_section, with_indent_of, without_echoed_heading};

    #[test]
    fn only_the_item_holding_the_claim_is_rewritten() {
        let md = "# T\n\nIntro line\nwraps.\n- one\n  - two\n    wraps\n  - three\n\n| a |\n|---|\n| b |\n| c |\n";
        let slice = |line| {
            extract_enclosing_prose_section(md, line)
                .unwrap()
                .prose_text
        };
        assert_eq!(slice(4), "Intro line\nwraps.");
        assert_eq!(slice(5), "- one");
        assert_eq!(slice(6), "  - two\n    wraps");
        assert_eq!(slice(7), "  - two\n    wraps");
        assert_eq!(slice(12), "| b |");
    }

    #[test]
    fn a_nested_item_keeps_its_indent() {
        assert_eq!(with_indent_of("  - two", "- 2".into()), "  - 2");
        assert_eq!(with_indent_of("  - two", "  - 2".into()), "  - 2");
        assert_eq!(with_indent_of("- two", "- 2".into()), "- 2");
    }

    #[test]
    fn only_a_repeat_of_the_section_heading_is_removed() {
        let h = Some("## References");
        assert_eq!(
            without_echoed_heading("## References\n\n- a\n- b", h),
            "- a\n- b"
        );
        assert_eq!(
            without_echoed_heading("HEADING CONTEXT: ## References\n- a", h),
            "- a"
        );
        for kept in ["- a\n- b", "## Other\n- a", "## References"] {
            assert_eq!(without_echoed_heading(kept, h), kept);
        }
        assert_eq!(
            without_echoed_heading("## References\n- a", None),
            "## References\n- a"
        );
    }
}
