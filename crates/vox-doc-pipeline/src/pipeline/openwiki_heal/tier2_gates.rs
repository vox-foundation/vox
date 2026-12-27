use std::collections::BTreeSet;
use std::fs;
use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::claims::llm_verifier::{
    is_valid_line_range_citation, is_valid_line_range_citation_on_disk,
};
use crate::claims::self_heal_bot::BotDraftPrSpec;
use crate::pipeline::doctest::check_doctests;
use crate::pipeline::facets::{FacetCtx, facet_issues, facet_lint_rel_path};
use crate::pipeline::lint::lint_file;
use crate::pipeline::openwiki_polyglot::extract_openwiki_auto_regions;
use crate::pipeline::{fence_issues, is_hard_lint_error};

const NEGATION_TOKENS: &[&str] = &["not", "never", "cannot", "without", "forbid", "prohibit"];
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

    // Gate 1: Rewrite Guard invariants (preserved code fences, summary numbers & negations, zero retired symbols, citations)
    let mut rewrite_guard_passed = true;
    if evidence_citations.is_empty()
        || !evidence_citations.iter().all(|c| {
            is_valid_line_range_citation(c) && is_valid_line_range_citation_on_disk(repo_root, c)
        })
    {
        rewrite_guard_passed = false;
        diagnostics.push(
            "rewrite_guard: missing or invalid on-disk [path:Lstart-Lend] citation".to_string(),
        );
    }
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
            // Dropped numbers are allowed if justified by cited_numbers
            let dropped_unjustified = orig_nums.difference(&new_nums).any(|dropped| {
                let has_cited_replacement = new_nums.iter().any(|n| cited_numbers.contains(n));
                !has_cited_replacement && !cited_numbers.contains(dropped)
            });
            if dropped_unjustified {
                rewrite_guard_passed = false;
                diagnostics
                    .push("rewrite_guard: numeric literal dropped from kb:summary without citation justification".to_string());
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

fn extract_fences(md: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut active = false;
    let mut cur = String::new();
    for line in md.lines() {
        if line.trim_start().starts_with("```") {
            cur.push_str(line);
            cur.push('\n');
            if active {
                out.push(std::mem::take(&mut cur));
                active = false;
            } else {
                active = true;
            }
        } else if active {
            cur.push_str(line);
            cur.push('\n');
        }
    }
    out
}

fn extract_kb_summary(md: &str) -> String {
    let Some(s) = md.find("<!-- kb:summary -->") else {
        return String::new();
    };
    let rest = &md[s + "<!-- kb:summary -->".len()..];
    rest.find("<!-- /kb:summary -->")
        .map(|e| rest[..e].trim().to_string())
        .unwrap_or_default()
}

fn extract_numbers(s: &str) -> BTreeSet<String> {
    s.split(|c: char| !c.is_ascii_digit() && c != '.')
        .map(|w| w.trim_matches('.'))
        .filter(|w| !w.is_empty() && w.chars().any(|c| c.is_ascii_digit()))
        .map(str::to_string)
        .collect()
}

fn extract_negations(s: &str) -> BTreeSet<String> {
    s.to_ascii_lowercase()
        .split(|c: char| !c.is_ascii_alphabetic())
        .filter(|w| NEGATION_TOKENS.contains(w))
        .map(str::to_string)
        .collect()
}

/// Resolve an evidence file path jailed strictly inside `repo_root`, rejecting `..`,
/// backslashes, absolute paths, and symlinks along any path component below `repo_root`.
fn resolve_jailed_repo_file(repo_root: &Path, raw_rel: &str) -> Option<std::path::PathBuf> {
    let rel = raw_rel.trim();
    if rel.is_empty() || rel.contains('\\') {
        return None;
    }
    let path = Path::new(rel);
    if path.is_absolute() {
        return None;
    }
    let mut normal_segments = Vec::new();
    for comp in path.components() {
        match comp {
            std::path::Component::Normal(seg) => normal_segments.push(seg),
            std::path::Component::CurDir => {}
            std::path::Component::ParentDir
            | std::path::Component::RootDir
            | std::path::Component::Prefix(_) => return None,
        }
    }
    if normal_segments.is_empty() {
        return None;
    }
    let canon_root = fs::canonicalize(repo_root).ok()?;
    let mut cur = repo_root.to_path_buf();
    for seg in &normal_segments {
        cur.push(seg);
        let meta = fs::symlink_metadata(&cur).ok()?;
        if meta.file_type().is_symlink() {
            return None;
        }
    }
    let canon_file = fs::canonicalize(&cur).ok()?;
    if !canon_file.starts_with(&canon_root) || !canon_file.is_file() {
        return None;
    }
    Some(canon_file)
}

/// Extract numeric literals from on-disk line spans identified by `[path:Lstart-Lend]` citations (`D-05`).
/// Paths are jailed strictly inside `repo_root` (rejecting `..`, symlinks, and absolute paths).
pub fn extract_cited_numbers_from_evidence(
    repo_root: &Path,
    evidence_citations: &[String],
) -> BTreeSet<String> {
    let mut numbers = BTreeSet::new();
    for citation in evidence_citations {
        let trimmed = citation
            .trim()
            .trim_start_matches('[')
            .trim_end_matches(']');
        let Some((path_part, range_part)) = trimmed.rsplit_once(":L") else {
            continue;
        };
        let Some(canon_file) = resolve_jailed_repo_file(repo_root, path_part) else {
            continue;
        };
        let Ok(content) = vox_bounded_fs::read_utf8_path_capped(&canon_file) else {
            continue;
        };
        let (start, end) = if let Some((s_str, e_str)) = range_part.split_once("-L") {
            let s = s_str.parse::<usize>().unwrap_or(0);
            let e = e_str.parse::<usize>().unwrap_or(0);
            (s, e)
        } else if let Ok(s) = range_part.parse::<usize>() {
            (s, s)
        } else {
            continue;
        };
        if start == 0 || end < start {
            continue;
        }
        let norm_content = content.replace("\r\n", "\n");
        for (idx, line) in norm_content.lines().enumerate() {
            let line_num = idx + 1;
            if line_num >= start && line_num <= end {
                for token in line
                    .split(|c: char| !c.is_ascii_digit() && c != '.')
                    .map(|w| w.trim_matches('.'))
                    .filter(|w| !w.is_empty() && w.chars().any(|c| c.is_ascii_digit()))
                {
                    numbers.insert(token.to_string());
                }
            }
        }
    }
    numbers
}
