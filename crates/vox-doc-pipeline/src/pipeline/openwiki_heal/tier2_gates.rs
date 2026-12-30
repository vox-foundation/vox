use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::claims::llm_verifier::{
    is_valid_line_range_citation, is_valid_line_range_citation_on_disk, load_evidence_spans_jailed,
    span_grounds_token,
};
use crate::claims::self_heal_bot::BotDraftPrSpec;
use crate::pipeline::doctest::check_doctests;
use crate::pipeline::facets::{FacetCtx, facet_issues, facet_lint_rel_path};
use crate::pipeline::lint::lint_file;
use crate::pipeline::openwiki_polyglot::extract_openwiki_auto_regions;
use crate::pipeline::{fence_issues, is_hard_lint_error};

use super::evidence_numbers::{
    check_numeric_grounding, extract_backtick_tokens, extract_cited_numbers_from_evidence,
    extract_fences, extract_kb_summary, extract_negations, extract_numbers,
};

const RETIRED_SURFACES: &[&str] = &[
    "TantivyDocsIndex",
    "research-index.md",
    "architecture-index.md",
    "ProbeOnlyExecutor",
    "vox_kb_put",
];

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct Tier2GateReport {
    pub passed: bool,
    pub rewrite_guard_passed: bool,
    pub doc_lint_passed: bool,
    pub diagram_check_passed: bool,
    pub doctest_passed: bool,
    pub diagnostics: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct Tier2SectionEdit {
    pub line_start: usize,
    pub line_end: usize,
    pub replacement_prose: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct Tier2ProseHealCandidate {
    pub doc_path: String,
    pub summary: String,
    pub unified_diff: String,
    pub original_hash: String,
    pub patched_markdown: String,
    pub evidence_citations: Vec<String>,
    pub gate_report: Tier2GateReport,
    pub draft_pr: Option<BotDraftPrSpec>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub section_edit: Option<Tier2SectionEdit>,
}

/// Produce a standard compact unified diff (`--- a/...`, `+++ b/...`, `@@ ... @@`) without extra deps.
pub fn render_unified_diff(original_md: &str, patched_md: &str, doc_path: &str) -> String {
    let norm_a = original_md.replace("\r\n", "\n");
    let norm_b = patched_md.replace("\r\n", "\n");
    if norm_a == norm_b {
        return String::new();
    }
    let a: Vec<&str> = norm_a.lines().collect();
    let b: Vec<&str> = norm_b.lines().collect();

    let mut prefix = 0usize;
    while prefix < a.len() && prefix < b.len() && a[prefix] == b[prefix] {
        prefix += 1;
    }
    let mut suffix = 0usize;
    while suffix + prefix < a.len()
        && suffix + prefix < b.len()
        && a[a.len() - 1 - suffix] == b[b.len() - 1 - suffix]
    {
        suffix += 1;
    }

    let a_start = prefix + 1;
    let a_count = a.len().saturating_sub(prefix + suffix);
    let b_start = prefix + 1;
    let b_count = b.len().saturating_sub(prefix + suffix);

    let mut diff = format!(
        "--- a/{doc_path}\n+++ b/{doc_path}\n@@ -{a_start},{a_count} +{b_start},{b_count} @@\n"
    );
    if prefix > 0 {
        diff.push_str(&format!(" {}\n", a[prefix - 1]));
    }
    for line in &a[prefix..a.len() - suffix] {
        diff.push_str(&format!("-{line}\n"));
    }
    for line in &b[prefix..b.len() - suffix] {
        diff.push_str(&format!("+{line}\n"));
    }
    if suffix > 0 {
        diff.push_str(&format!(" {}\n", a[a.len() - suffix]));
    }
    diff
}

/// Gate every Tier-2 prose heal patch through all 4 deterministic checks (`WIKI-04`):
/// 1. `kb_rewrite_guard` invariants + `[path:Lstart-Lend]` citation checks
/// 2. `vox-doc-pipeline` frontmatter + facet lint (`0` hard errors)
/// 3. `vox-diagram` structural check (`0` errors, `0` legacy Mermaid)
/// 4. `.vox` doctest compilation check (`0` errors)
pub fn verify_tier2_candidate_four_gates(
    repo_root: &Path,
    doc_rel_path: &str,
    original_md: &str,
    patched_md: &str,
    evidence_citations: &[String],
) -> Tier2GateReport {
    let mut diagnostics = Vec::new();

    // Gate 1: Rewrite Guard invariants (preserved code fences, summary + body numbers, negations,
    // symbol grounding, rewrite-ratio bounds, zero retired symbols, on-disk citations)
    let mut rewrite_guard_passed = true;
    let loaded_spans = if evidence_citations.is_empty()
        || !evidence_citations.iter().all(|c| {
            is_valid_line_range_citation(c) && is_valid_line_range_citation_on_disk(repo_root, c)
        }) {
        rewrite_guard_passed = false;
        diagnostics.push(
            "rewrite_guard: missing or invalid on-disk [path:Lstart-Lend] citation".to_string(),
        );
        Vec::new()
    } else {
        match load_evidence_spans_jailed(repo_root, doc_rel_path, evidence_citations) {
            Ok(spans) => spans,
            Err(e) => {
                rewrite_guard_passed = false;
                diagnostics.push(format!("rewrite_guard: evidence span load failed: {e}"));
                Vec::new()
            }
        }
    };
    if extract_fences(original_md) != extract_fences(patched_md) {
        rewrite_guard_passed = false;
        diagnostics.push("rewrite_guard: fenced code blocks were unexpectedly altered".to_string());
    }

    // Preservation of openwiki:auto regions
    if extract_openwiki_auto_regions(original_md) != extract_openwiki_auto_regions(patched_md) {
        rewrite_guard_passed = false;
        diagnostics
            .push("rewrite_guard: openwiki:auto regions were unexpectedly altered".to_string());
    }

    // Citation-justified numeric replacement: extract numbers from on-disk cited line ranges
    let cited_numbers = extract_cited_numbers_from_evidence(repo_root, evidence_citations);

    let orig_summary = extract_kb_summary(original_md);
    let new_summary = extract_kb_summary(patched_md);
    if !orig_summary.is_empty() {
        if new_summary.is_empty() {
            rewrite_guard_passed = false;
            diagnostics
                .push("rewrite_guard: <!-- kb:summary --> block missing in candidate".to_string());
        } else {
            let orig_nums = extract_numbers(&orig_summary);
            let new_nums = extract_numbers(&new_summary);
            let (dropped_nums, uncited_new_nums) =
                check_numeric_grounding(&orig_nums, &new_nums, &cited_numbers);
            if !dropped_nums.is_empty() {
                rewrite_guard_passed = false;
                diagnostics.push(format!(
                    "rewrite_guard: numeric literal(s) {dropped_nums:?} dropped from kb:summary without citation justification"
                ));
            }
            if !uncited_new_nums.is_empty() {
                rewrite_guard_passed = false;
                diagnostics.push(format!(
                    "rewrite_guard: uncited numeric literal(s) {uncited_new_nums:?} introduced in kb:summary"
                ));
            }
            let orig_negs = extract_negations(&orig_summary);
            let new_negs = extract_negations(&new_summary);
            if !orig_negs.is_subset(&new_negs) {
                rewrite_guard_passed = false;
                diagnostics
                    .push("rewrite_guard: negation polarity dropped from kb:summary".to_string());
            }
        }
    }

    // Body-section rewrite guard on the edited diff slice (not just kb:summary):
    // enforces rewrite-ratio, symbol-grounding, dropped-negation, and numeric-grounding invariants.
    let norm_orig = original_md.replace("\r\n", "\n");
    let norm_patched = patched_md.replace("\r\n", "\n");
    let orig_lines: Vec<&str> = norm_orig.lines().collect();
    let patched_lines: Vec<&str> = norm_patched.lines().collect();
    let mut prefix = 0usize;
    while prefix < orig_lines.len()
        && prefix < patched_lines.len()
        && orig_lines[prefix] == patched_lines[prefix]
    {
        prefix += 1;
    }
    let mut suffix = 0usize;
    while suffix + prefix < orig_lines.len()
        && suffix + prefix < patched_lines.len()
        && orig_lines[orig_lines.len() - 1 - suffix]
            == patched_lines[patched_lines.len() - 1 - suffix]
    {
        suffix += 1;
    }
    let orig_edited_lines = &orig_lines[prefix..orig_lines.len() - suffix];
    let new_edited_lines = &patched_lines[prefix..patched_lines.len() - suffix];
    let orig_edited = orig_edited_lines.join("\n");
    let new_edited = new_edited_lines.join("\n");

    if orig_edited != new_edited {
        // 1. Rewrite-ratio guard (whole-doc blast radius + edited section expansion/shrinkage)
        if orig_lines.len() >= 8 && orig_edited_lines.len() * 2 > orig_lines.len() {
            rewrite_guard_passed = false;
            diagnostics.push(format!(
                "rewrite_guard: body edit exceeds maximum document rewrite ratio ({}/{} lines modified)",
                orig_edited_lines.len(),
                orig_lines.len()
            ));
        }
        let orig_chars = orig_edited.trim().chars().count();
        let new_chars = new_edited.trim().chars().count();
        if orig_chars > 0 && new_chars == 0 {
            rewrite_guard_passed = false;
            diagnostics
                .push("rewrite_guard: edited body section deleted without replacement".to_string());
        } else if orig_chars >= 20 {
            if new_chars * 4 < orig_chars {
                rewrite_guard_passed = false;
                diagnostics.push(format!(
                    "rewrite_guard: body section rewrite ratio too small (orig={orig_chars}, new={new_chars})"
                ));
            } else if new_chars > orig_chars * 4 {
                rewrite_guard_passed = false;
                diagnostics.push(format!(
                    "rewrite_guard: body section rewrite ratio exceeds maximum expansion (orig={orig_chars}, new={new_chars})"
                ));
            }
        } else if orig_chars > 0 && new_chars > orig_chars.max(10) * 6 {
            rewrite_guard_passed = false;
            diagnostics.push(format!(
                "rewrite_guard: body section rewrite ratio exceeds maximum expansion (orig={orig_chars}, new={new_chars})"
            ));
        } else if orig_chars == 0 && (new_edited_lines.len() > 10 || new_chars > 1200) {
            rewrite_guard_passed = false;
            diagnostics.push(format!(
                "rewrite_guard: pure body insertion exceeds maximum surgical size ({} lines, {} chars)",
                new_edited_lines.len(),
                new_chars
            ));
        }

        // A correction may reword an item, never silently drop it.
        let items = |lines: &[&str]| {
            lines
                .iter()
                .map(|l| l.trim_start())
                .filter(|l| {
                    l.starts_with(['|', '-', '*', '+'])
                        || l.split_once(". ")
                            .is_some_and(|(n, _)| n.parse::<u32>().is_ok())
                })
                .count()
        };
        if items(new_edited_lines) < items(orig_edited_lines) {
            rewrite_guard_passed = false;
            diagnostics.push("rewrite_guard: list item or table row dropped".to_string());
        }

        // A correction changes a fact and leaves the rest of the passage standing.
        let words = |text: &str| -> std::collections::HashSet<String> {
            text.split(|c: char| !c.is_alphanumeric() && c != '_')
                .filter(|w| w.chars().count() >= 4)
                .map(str::to_lowercase)
                .collect()
        };
        let orig_words = words(&orig_edited);
        let kept = orig_words.intersection(&words(&new_edited)).count();
        if orig_words.len() >= 8 && kept * 3 < orig_words.len() * 2 {
            rewrite_guard_passed = false;
            diagnostics.push(format!(
                "rewrite_guard: passage replaced, only {kept} of {} words kept",
                orig_words.len()
            ));
        }

        // A correction never repeats a heading the page already has.
        let count = |lines: &[&str], h: &str| lines.iter().filter(|l| l.trim() == h).count();
        if let Some(h) = new_edited_lines.iter().map(|l| l.trim()).find(|h| {
            let was = count(&orig_lines, h);
            h.starts_with('#') && was > 0 && count(&patched_lines, h) > was
        }) {
            rewrite_guard_passed = false;
            diagnostics.push(format!("rewrite_guard: heading `{h}` repeated"));
        }

        // 2. Symbol-grounding guard: every newly introduced backticked token must appear as a
        // whole identifier token in on-disk evidence spans (or already exist in original_md).
        let orig_backticks = extract_backtick_tokens(original_md);
        let new_backticks = extract_backtick_tokens(&new_edited);
        for tok in new_backticks {
            if !orig_backticks.contains(&tok)
                && !loaded_spans.iter().any(|s| span_grounds_token(s, &tok))
            {
                rewrite_guard_passed = false;
                diagnostics.push(format!(
                    "rewrite_guard: ungrounded backtick symbol `{tok}` introduced in edited body section"
                ));
            }
        }

        // 3. Dropped-negation guard on the edited body section
        let orig_body_negs = extract_negations(&orig_edited);
        let new_body_negs = extract_negations(&new_edited);
        if !orig_body_negs.is_subset(&new_body_negs) {
            let dropped: Vec<&String> = orig_body_negs.difference(&new_body_negs).collect();
            rewrite_guard_passed = false;
            diagnostics.push(format!(
                "rewrite_guard: negation polarity {dropped:?} dropped from edited body section"
            ));
        }

        // 4. Numeric-grounding guard on the edited body section
        let orig_body_nums = extract_numbers(&orig_edited);
        let new_body_nums = extract_numbers(&new_edited);
        let (dropped_body_nums, uncited_body_nums) =
            check_numeric_grounding(&orig_body_nums, &new_body_nums, &cited_numbers);
        if !dropped_body_nums.is_empty() {
            rewrite_guard_passed = false;
            diagnostics.push(format!(
                "rewrite_guard: numeric literal(s) {dropped_body_nums:?} dropped from edited body section without citation justification"
            ));
        }
        if !uncited_body_nums.is_empty() {
            rewrite_guard_passed = false;
            diagnostics.push(format!(
                "rewrite_guard: uncited numeric literal(s) {uncited_body_nums:?} introduced in edited body section"
            ));
        }
    }
    for retired in RETIRED_SURFACES {
        if patched_md.contains(retired) && !original_md.contains(retired) {
            rewrite_guard_passed = false;
            diagnostics.push(format!(
                "rewrite_guard: retired surface `{retired}` introduced"
            ));
        }
    }

    // Gate 2: Doc frontmatter + facet lint
    let full_path = repo_root.join(doc_rel_path);
    let mut lint_errors = Vec::new();
    lint_file(&full_path, patched_md, repo_root, &mut lint_errors);
    if let Ok(ctx) = FacetCtx::load_or_embedded(repo_root)
        && let Some(rel) = facet_lint_rel_path(&full_path, repo_root)
    {
        let excused = ctx.backlog.rules_for(&rel).unwrap_or(&[]);
        for (line, issue) in facet_issues(patched_md, &ctx.taxonomy) {
            if !excused.iter().any(|r| r == issue.rule_id()) {
                lint_errors.push(crate::pipeline::types::LintError {
                    file: full_path.clone(),
                    line,
                    kind: crate::pipeline::types::LintKind::Facet(issue),
                });
            }
        }
    }
    let hard_lint: Vec<String> = lint_errors
        .iter()
        .filter(|e| is_hard_lint_error(e))
        .map(|e| format!("doc_lint line {}: {:?}", e.line, e.kind))
        .collect();
    let doc_lint_passed = hard_lint.is_empty();
    diagnostics.extend(hard_lint);

    // Gate 3: VoxDiagram check + zero legacy Mermaid
    let mut diagram_check_passed = true;
    for issue in fence_issues(patched_md) {
        diagnostics.push(format!("diagram: {issue:?}"));
        diagram_check_passed = false;
    }
    let orig_mermaid = vox_diagram::fence::extract(original_md, "mermaid");
    let patched_mermaid = vox_diagram::fence::extract(patched_md, "mermaid");
    let norm_path = doc_rel_path.replace('\\', "/");
    let is_openwiki_doc = norm_path.contains("/openwiki/") || norm_path.contains("/wiki/");

    if is_openwiki_doc {
        if !patched_mermaid.is_empty() {
            diagram_check_passed = false;
            diagnostics.push(
                "diagram: legacy ```mermaid block forbidden in healed OpenWiki page".to_string(),
            );
        }
    } else {
        // Outside openwiki/: newly-introduced mermaid is forbidden, but pre-existing ratcheted mermaid is preserved
        if patched_mermaid.len() > orig_mermaid.len()
            || patched_mermaid.iter().any(|m| !orig_mermaid.contains(m))
        {
            diagram_check_passed = false;
            diagnostics.push("diagram: newly introduced ```mermaid block forbidden".to_string());
        }
    }

    // Gate 4: Doctest compilation
    let mut dt_errors = Vec::new();
    check_doctests(&full_path, patched_md, &mut dt_errors);
    let doctest_passed = dt_errors.is_empty();
    for e in dt_errors {
        diagnostics.push(format!("doctest line {}: {:?}", e.line, e.kind));
    }

    Tier2GateReport {
        passed: rewrite_guard_passed && doc_lint_passed && diagram_check_passed && doctest_passed,
        rewrite_guard_passed,
        doc_lint_passed,
        diagram_check_passed,
        doctest_passed,
        diagnostics,
    }
}

#[cfg(test)]
mod tests {
    use std::fs;

    use super::*;

    fn setup_body_guard_fixture(name: &str) -> (std::path::PathBuf, String, String) {
        let root = std::env::temp_dir().join(format!(
            "vox-tier2-body-guard-{name}-{}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(root.join("src")).unwrap();
        fs::create_dir_all(root.join("docs/src")).unwrap();
        fs::write(
            root.join("src/lib.rs"),
            "pub const TIMEOUT_SECS: u64 = 45;\npub const FLAG_OFF: u8 = 0;\npub const FLAG_ON: u8 = 1;\npub fn real_helper() {}\n",
        )
        .unwrap();
        let doc_rel = "docs/src/guide.md".to_string();
        let orig_md = concat!(
            "---\n",
            "title: \"Guide\"\n",
            "status: \"current\"\n",
            "---\n\n",
            "# Guide\n\n",
            "Pipeline timeout must never exceed 30 seconds.\n\n",
            "Keep this second paragraph intact for ratio checks.\n",
        )
        .to_string();
        fs::write(root.join(&doc_rel), &orig_md).unwrap();
        (root, doc_rel, orig_md)
    }

    #[test]
    fn body_section_guard_rejects_a_dropped_list_item() {
        let (root, doc_rel, _) = setup_body_guard_fixture("items");
        let page = |items: &str| {
            format!(
                "---\ntitle: \"Guide\"\nstatus: \"current\"\n---\n\n# Guide\n\nIntro.\n\n{items}\nEnd.\n"
            )
        };
        let orig = page("- first thing it does\n- second thing it does\n- third thing it does\n");
        let dropped = page("- first thing it does\n- a reworded third thing\n");
        let reworded =
            page("- first thing it does\n- another thing it does\n- third thing it does\n");
        let cit = vec!["[src/lib.rs:L1-L4]".to_string()];
        let lost_item = |md: &str| {
            verify_tier2_candidate_four_gates(&root, &doc_rel, &orig, md, &cit)
                .diagnostics
                .iter()
                .any(|d| d.contains("list item or table row dropped"))
        };
        assert!(lost_item(&dropped));
        assert!(!lost_item(&reworded));
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn body_section_guard_rejects_a_replaced_passage() {
        let (root, doc_rel, _) = setup_body_guard_fixture("replaced");
        let page = |p: &str| format!("# Guide\n\n{p}\n\nEnd.\n");
        // Shortened from the first live run, which rewrote a whole page summary this way.
        let text = "Defines the audit findings, layout invariants, and modular rendering architecture across all 33 views and 14 dock panels. Establishes the reusable compositing stage for perspective-integrated legionaries, sunlit rays, water caustics, and torch pools; mandates edge-to-edge telemetry charts.";
        let orig = page(text);
        let replaced = page(
            "Defines the audit findings, layout invariants, and modular rendering architecture across the registry entries. Specifies hero screenshot generation at a fixed crop with two output widths, and tour documentation images.",
        );
        let corrected = page(&text.replace("33 views", "45 views"));
        let cit = vec!["[src/lib.rs:L1-L4]".to_string()];
        let rejected = |md: &str| {
            verify_tier2_candidate_four_gates(&root, &doc_rel, &orig, md, &cit)
                .diagnostics
                .iter()
                .any(|d| d.contains("passage replaced"))
        };
        assert!(rejected(&replaced));
        assert!(!rejected(&corrected));
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn body_section_guard_rejects_a_repeated_heading() {
        let (root, doc_rel, orig) = setup_body_guard_fixture("heading");
        let cit = vec!["[src/lib.rs:L1-L4]".to_string()];
        let good = orig.replace("30 seconds", "45 seconds");
        let echoed = good.replace("Pipeline timeout", "# Guide\nPipeline timeout");
        let repeated = |md: &str| {
            verify_tier2_candidate_four_gates(&root, &doc_rel, &orig, md, &cit)
                .diagnostics
                .iter()
                .any(|d| d.contains("repeated"))
        };
        assert!(repeated(&echoed));
        assert!(!repeated(&good));
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn body_section_guard_enforces_ratio_symbols_negation_and_no_zero_one_wildcard() {
        let (root, doc_rel, orig_md) = setup_body_guard_fixture("all");
        let cit_all = vec!["[src/lib.rs:L1-L4]".to_string()];
        let cit_zero_one = vec!["[src/lib.rs:L2-L3]".to_string()];

        // 1. Valid body edit: grounded number 45 + grounded symbol `real_helper` + preserved negation
        let good_md = orig_md.replace(
            "Pipeline timeout must never exceed 30 seconds.",
            "Pipeline timeout must never exceed 45 seconds via `real_helper`.",
        );
        let good = verify_tier2_candidate_four_gates(&root, &doc_rel, &orig_md, &good_md, &cit_all);
        assert!(good.passed, "expected valid body edit to pass: {good:?}");

        // 2. Dropped negation in body section (outside kb:summary) must fail
        let dropped_neg = orig_md.replace(
            "Pipeline timeout must never exceed 30 seconds.",
            "Pipeline timeout may exceed 45 seconds.",
        );
        let neg_rep =
            verify_tier2_candidate_four_gates(&root, &doc_rel, &orig_md, &dropped_neg, &cit_all);
        assert!(!neg_rep.rewrite_guard_passed, "{neg_rep:?}");
        assert!(
            neg_rep
                .diagnostics
                .iter()
                .any(|d| d.contains("negation polarity")),
            "{neg_rep:?}"
        );

        // 3. Ungrounded backtick symbol introduced in body section must fail
        let ungrounded_sym = orig_md.replace(
            "Pipeline timeout must never exceed 30 seconds.",
            "Pipeline timeout must never exceed 45 seconds via `hallucinated_api`.",
        );
        let sym_rep =
            verify_tier2_candidate_four_gates(&root, &doc_rel, &orig_md, &ungrounded_sym, &cit_all);
        assert!(!sym_rep.rewrite_guard_passed, "{sym_rep:?}");
        assert!(
            sym_rep
                .diagnostics
                .iter()
                .any(|d| d.contains("hallucinated_api")),
            "{sym_rep:?}"
        );

        // 4. Excessive rewrite expansion ratio in body section must fail
        let bloated = orig_md.replace(
            "Pipeline timeout must never exceed 30 seconds.",
            &format!(
                "Pipeline timeout must never exceed 45 seconds. {}",
                "Extra unrequested verbose filler prose. ".repeat(12)
            ),
        );
        let ratio_rep =
            verify_tier2_candidate_four_gates(&root, &doc_rel, &orig_md, &bloated, &cit_all);
        assert!(!ratio_rep.rewrite_guard_passed, "{ratio_rep:?}");
        assert!(
            ratio_rep
                .diagnostics
                .iter()
                .any(|d| d.contains("rewrite ratio")),
            "{ratio_rep:?}"
        );

        // 5. Numeric wildcard bypass: "0" or "1" in cited code must NOT excuse dropping "30"
        let zero_wildcard = orig_md.replace(
            "Pipeline timeout must never exceed 30 seconds.",
            "Pipeline timeout must never exceed 0 seconds.",
        );
        let zero_rep = verify_tier2_candidate_four_gates(
            &root,
            &doc_rel,
            &orig_md,
            &zero_wildcard,
            &cit_zero_one,
        );
        assert!(
            !zero_rep.rewrite_guard_passed,
            "0 in cited code must not act as wildcard excusing dropped 30: {zero_rep:?}"
        );

        let one_wildcard = orig_md.replace(
            "Pipeline timeout must never exceed 30 seconds.",
            "Pipeline timeout must never exceed 1 second.",
        );
        let one_rep = verify_tier2_candidate_four_gates(
            &root,
            &doc_rel,
            &orig_md,
            &one_wildcard,
            &cit_zero_one,
        );
        assert!(
            !one_rep.rewrite_guard_passed,
            "1 in cited code must not act as wildcard excusing dropped 30: {one_rep:?}"
        );

        // 6. Newly introduced uncited number (e.g. 999 alongside cited 45) must fail
        let uncited_num = orig_md.replace(
            "Pipeline timeout must never exceed 30 seconds.",
            "Pipeline timeout must never exceed 45 seconds or 999 ms.",
        );
        let uncited_rep =
            verify_tier2_candidate_four_gates(&root, &doc_rel, &orig_md, &uncited_num, &cit_all);
        assert!(
            !uncited_rep.rewrite_guard_passed,
            "uncited new number 999 must be rejected: {uncited_rep:?}"
        );
        assert!(
            uncited_rep
                .diagnostics
                .iter()
                .any(|d| d.contains("uncited numeric")),
            "{uncited_rep:?}"
        );

        let _ = fs::remove_dir_all(&root);
    }
}
