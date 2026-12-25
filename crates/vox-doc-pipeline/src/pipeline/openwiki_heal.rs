//! Tiered Self-Updating & Self-Fixing OpenWiki Engine (`WIKI-03`, `WIKI-04`):
//! - Tier 1: Zero-LLM AST Blast-Radius Auto-Heal (`<!-- openwiki:auto:start -->` + shifted `#Lstart-Lend`)
//! - Tier 2: Grounded Narrative Heal Synthesis + Four-Gate Deterministic Verification

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::Path;

use regex::Regex;
use serde::{Deserialize, Serialize};

use crate::claims::hasher::hash_normalized_code;
use crate::claims::llm_verifier::{
    is_valid_line_range_citation, is_valid_line_range_citation_on_disk,
};
use crate::claims::self_heal_bot::{BotDraftPrSpec, BotMetricsLedger, CandidateDocPatch};
use crate::pipeline::doctest::check_doctests;
use crate::pipeline::facets::{FacetCtx, facet_issues, facet_lint_rel_path};
use crate::pipeline::lint::lint_file;
use crate::pipeline::openwiki_polyglot::{
    PolyglotWikiSnapshot, extract_openwiki_auto_regions, extract_polyglot_wiki_snapshot,
    openwiki_build, openwiki_diff, openwiki_pages_dir, openwiki_pages_rel,
};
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
pub struct ImpactedDocTarget {
    pub doc_path: String,
    pub reasons: Vec<String>,
    pub cited_symbols: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct BlastRadiusReport {
    pub changed_inputs: Vec<String>,
    pub impacted_docs: Vec<ImpactedDocTarget>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct Tier1HealReport {
    pub blast_radius: BlastRadiusReport,
    pub llm_calls: usize,
    pub updated_pages: Vec<String>,
    pub repaired_anchors: usize,
    pub auto_regions_updated: Vec<(String, Vec<String>)>,
}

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

/// Resolve affected documentation pages by tracing modified file paths and symbol names across
/// reverse `documented_in`, `cites_symbol`, and `governed_by_adr` links (`WIKI-03`).
pub fn resolve_blast_radius(
    repo_root: &Path,
    changed_paths_or_symbols: &[String],
) -> BlastRadiusReport {
    let snapshot = extract_polyglot_wiki_snapshot(repo_root);
    resolve_blast_radius_with_snapshot(repo_root, changed_paths_or_symbols, &snapshot)
}

/// Same as [`resolve_blast_radius`] but reuses a snapshot the caller already extracted (parsing the
/// whole polyglot repo is the dominant fixed cost, so callers that also need it should share it).
pub fn resolve_blast_radius_with_snapshot(
    repo_root: &Path,
    changed_paths_or_symbols: &[String],
    snapshot: &PolyglotWikiSnapshot,
) -> BlastRadiusReport {
    let mut changed_inputs: Vec<String> = changed_paths_or_symbols
        .iter()
        .map(|s| s.trim().replace('\\', "/"))
        .filter(|s| !s.is_empty())
        .collect();
    let pages_rel = openwiki_pages_rel(repo_root);
    let pages_prefix = format!("{pages_rel}/");

    if changed_inputs.is_empty() {
        // Read-only diff lookup isolated from inherited GIT_* hook variables; `vox-doc-pipeline`
        // stays decoupled from `vox-git` / `GitExec` concurrency harness.
        // vox-arch-check: allow git-exec
        let mut cmd = std::process::Command::new("git");
        for (k, _) in std::env::vars_os() {
            if k.to_string_lossy().starts_with("GIT_") {
                cmd.env_remove(&k);
            }
        }
        if let Ok(out) = cmd
            .arg("-C")
            .arg(repo_root)
            .args(["diff", "--name-only", "HEAD"])
            .output()
            && out.status.success()
        {
            for line in String::from_utf8_lossy(&out.stdout).lines() {
                let norm = line.trim().replace('\\', "/");
                if !norm.is_empty() {
                    changed_inputs.push(norm);
                }
            }
        }
        if let Ok(diff) = openwiki_diff(repo_root, None) {
            for d in diff.diffs {
                if d.changed {
                    changed_inputs.push(format!("{pages_rel}/{}", d.rel_path));
                }
            }
        }
    }
    changed_inputs.sort();
    changed_inputs.dedup();

    let mut active_symbols: BTreeSet<String> = BTreeSet::new();
    for item in snapshot
        .interfaces
        .iter()
        .chain(snapshot.schemas.iter())
        .chain(snapshot.gui_surfaces.iter())
        .chain(snapshot.workflows.iter())
    {
        if changed_inputs
            .iter()
            .any(|inp| inp == &item.rel_path || inp == &item.name)
        {
            active_symbols.insert(item.name.clone());
        }
    }
    for inp in &changed_inputs {
        if !inp.contains('/') {
            active_symbols.insert(inp.clone());
        }
    }

    let mut doc_files = Vec::new();
    for dir_rel in [pages_rel.as_str(), "docs/src", "docs", "docs/adr"] {
        let dir = repo_root.join(dir_rel);
        if dir.is_dir() {
            gather_doc_candidates(&dir, repo_root, &mut doc_files);
        }
    }
    doc_files.sort();
    doc_files.dedup();

    // One multi-pattern scan per page instead of (changed inputs x pages) separate substring
    // searches: the blast radius was O(pages * inputs * page length) and took tens of minutes on a
    // large diff. Same match semantics (plain substring containment), found in a single pass.
    let mut pattern_ids: std::collections::HashMap<String, usize> =
        std::collections::HashMap::new();
    let mut patterns: Vec<String> = Vec::new();
    let mut intern = |s: &str| -> Option<usize> {
        if s.is_empty() {
            return None;
        }
        if let Some(id) = pattern_ids.get(s) {
            return Some(*id);
        }
        let id = patterns.len();
        patterns.push(s.to_string());
        pattern_ids.insert(s.to_string(), id);
        Some(id)
    };
    let input_ids: Vec<(Option<usize>, Option<usize>)> = changed_inputs
        .iter()
        .map(|inp| {
            let basename = Path::new(inp)
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or(inp.as_str());
            (intern(inp), intern(basename))
        })
        .collect();
    let symbol_ids: Vec<(&String, Option<usize>)> = active_symbols
        .iter()
        .map(|sym| (sym, intern(sym)))
        .collect();
    let automaton = aho_corasick::AhoCorasick::new(&patterns).ok();

    let mut impacted: Vec<ImpactedDocTarget> = Vec::new();
    for doc_rel in doc_files {
        let full = repo_root.join(&doc_rel);
        let Ok(md) = fs::read_to_string(&full) else {
            continue;
        };
        let mut reasons: BTreeSet<String> = BTreeSet::new();
        let mut cited_symbols: BTreeSet<String> = BTreeSet::new();

        let mut present = vec![false; patterns.len()];
        match &automaton {
            Some(ac) => {
                for m in ac.find_overlapping_iter(md.as_str()) {
                    present[m.pattern().as_usize()] = true;
                }
            }
            None => {
                for (i, pat) in patterns.iter().enumerate() {
                    present[i] = md.contains(pat.as_str());
                }
            }
        }
        let has = |id: Option<usize>| id.is_some_and(|i| present[i]);

        for (inp, (inp_id, base_id)) in changed_inputs.iter().zip(&input_ids) {
            if inp == &doc_rel {
                reasons.insert("direct_doc_drift".to_string());
            } else if has(*inp_id) || has(*base_id) {
                reasons.insert(format!("documented_in:{inp}"));
            } else if (inp.contains("/adr/") || inp.ends_with(".adr.md"))
                && (doc_rel.starts_with(&pages_prefix) || md.contains("adr"))
            {
                reasons.insert(format!("governed_by_adr:{inp}"));
            }
        }
        for (sym, id) in &symbol_ids {
            // An empty symbol name is contained in every page (matches the old `contains`).
            if id.is_none() || has(*id) {
                reasons.insert(format!("cites_symbol:{sym}"));
                cited_symbols.insert((*sym).clone());
            }
        }

        // Fallback layer affinity for newly introduced files before any doc link existed.
        if reasons.is_empty() && doc_rel.starts_with(&pages_prefix) {
            for inp in &changed_inputs {
                let layer_file = classify_source_to_wiki_layer(inp);
                if doc_rel.ends_with(layer_file)
                    || doc_rel.ends_with(&format!("{pages_prefix}README.md"))
                {
                    reasons.insert(format!("layer_affinity:{inp}"));
                }
            }
        }

        if !reasons.is_empty() {
            impacted.push(ImpactedDocTarget {
                doc_path: doc_rel,
                reasons: reasons.into_iter().collect(),
                cited_symbols: cited_symbols.into_iter().collect(),
            });
        }
    }

    BlastRadiusReport {
        changed_inputs,
        impacted_docs: impacted,
    }
}

fn gather_doc_candidates(dir: &Path, repo_root: &Path, out: &mut Vec<String>) {
    for entry in walkdir::WalkDir::new(dir)
        .follow_links(false)
        .into_iter()
        .flatten()
    {
        let p = entry.path();
        if !p.is_file() || p.extension().and_then(|e| e.to_str()) != Some("md") {
            continue;
        }
        let rel = p
            .strip_prefix(repo_root)
            .unwrap_or(p)
            .to_string_lossy()
            .replace('\\', "/");
        if rel.contains("/archive/") || rel.ends_with(".generated.md") {
            continue;
        }
        out.push(rel);
    }
}

fn classify_source_to_wiki_layer(rel_path: &str) -> &'static str {
    if rel_path.ends_with("Cargo.toml")
        || rel_path.ends_with("package.json")
        || rel_path.ends_with("pyproject.toml")
        || rel_path.ends_with("go.mod")
        || rel_path.ends_with("Vox.toml")
        || rel_path.ends_with("layers.toml")
    {
        "architecture-topology.md"
    } else if rel_path.ends_with(".sql")
        || rel_path.contains("schema")
        || rel_path.contains("model")
    {
        "data-models-and-schemas.md"
    } else if rel_path.ends_with(".tsx")
        || rel_path.ends_with(".jsx")
        || rel_path.contains("/components/")
    {
        "gui-surfaces-and-flows.md"
    } else if rel_path.starts_with(".github/workflows/") || rel_path.starts_with("scripts/") {
        "workflows-and-runbooks.md"
    } else {
        "interfaces-and-apis.md"
    }
}

/// Repair shifted `#L<start>-L<end>` or `:L<start>-L<end>` source references in `markdown` by
/// matching adjacent symbol identifiers against the live polyglot symbol index (`WIKI-03`).
/// Symbol line spans indexed by source file, built once per run. Building it parses the whole
/// polyglot repo snapshot, so callers repairing many pages must share one index.
pub struct AnchorIndex {
    /// file -> (symbol, (start, end)) sorted by symbol, matching the old `BTreeMap` iteration order.
    by_file: std::collections::HashMap<String, Vec<(String, (usize, usize))>>,
    link_re: Regex,
}

impl AnchorIndex {
    pub fn build(repo_root: &Path) -> Option<Self> {
        Self::from_snapshot(&extract_polyglot_wiki_snapshot(repo_root))
    }

    pub fn from_snapshot(snapshot: &PolyglotWikiSnapshot) -> Option<Self> {
        let mut by_file_and_symbol: BTreeMap<(String, String), (usize, usize)> = BTreeMap::new();
        for item in snapshot
            .interfaces
            .iter()
            .chain(snapshot.schemas.iter())
            .chain(snapshot.gui_surfaces.iter())
            .chain(snapshot.workflows.iter())
        {
            by_file_and_symbol.insert(
                (item.rel_path.clone(), item.name.clone()),
                (item.start_line, item.end_line),
            );
            if let Some(short) = item.name.rsplit("::").next() {
                by_file_and_symbol.insert(
                    (item.rel_path.clone(), short.to_string()),
                    (item.start_line, item.end_line),
                );
            }
        }
        let mut by_file: std::collections::HashMap<String, Vec<(String, (usize, usize))>> =
            std::collections::HashMap::new();
        for ((file, sym), span) in by_file_and_symbol {
            by_file.entry(file).or_default().push((sym, span));
        }
        let link_re = Regex::new(r"\[([^\]]+)\]\(([^)\s]+)#L(\d+)(?:-L(\d+))?\)").ok()?;
        Some(Self { by_file, link_re })
    }
}

pub fn repair_shifted_line_anchors_in_markdown(
    repo_root: &Path,
    doc_rel_path: &str,
    markdown: &str,
) -> (String, usize) {
    match AnchorIndex::build(repo_root) {
        Some(index) => repair_shifted_line_anchors_with_index(&index, doc_rel_path, markdown),
        None => (markdown.to_string(), 0),
    }
}

pub fn repair_shifted_line_anchors_with_index(
    index: &AnchorIndex,
    doc_rel_path: &str,
    markdown: &str,
) -> (String, usize) {
    let link_re = &index.link_re;
    let mut repairs = 0usize;
    let mut out = String::with_capacity(markdown.len());
    for line in markdown.lines() {
        let mut updated = line.to_string();
        // Anchors always contain "#L"; skip the regex on every other line.
        if !line.contains("#L") {
            out.push_str(&updated);
            out.push('\n');
            continue;
        }
        for caps in link_re.captures_iter(line) {
            let full_match = caps.get(0).map(|m| m.as_str()).unwrap_or("");
            let label = &caps[1];
            let target_href = &caps[2];
            let old_start = caps[3].parse::<usize>().unwrap_or(0);
            let old_end = caps
                .get(4)
                .and_then(|m| m.as_str().parse::<usize>().ok())
                .unwrap_or(old_start);

            let normalized_target = resolve_relative_href(doc_rel_path, target_href);
            // Match either symbol cited in the label (`fn foo` / `foo`) or any known symbol on that line.
            let candidate_span = index.by_file.get(&normalized_target).and_then(|syms| {
                syms.iter()
                    .find(|(sym, _)| {
                        label.contains(sym.as_str()) || line.contains(&format!("`{sym}`"))
                    })
                    .map(|(_, span)| *span)
            });

            if let Some((new_start, new_end)) = candidate_span
                && (new_start != old_start || new_end != old_end)
            {
                let new_frag = if new_end > new_start {
                    format!("#L{new_start}-L{new_end}")
                } else {
                    format!("#L{new_start}")
                };
                let replacement = format!("[{label}]({target_href}{new_frag})");
                if updated.contains(full_match) {
                    updated = updated.replace(full_match, &replacement);
                    repairs += 1;
                }
            }
        }
        out.push_str(&updated);
        out.push('\n');
    }
    if !markdown.ends_with('\n') && out.ends_with('\n') {
        out.pop();
    }
    (out, repairs)
}

fn resolve_relative_href(doc_rel_path: &str, href: &str) -> String {
    let mut doc_parts: Vec<String> = Path::new(doc_rel_path)
        .parent()
        .map(|p| {
            p.iter()
                .filter_map(|c| c.to_str().map(str::to_string))
                .collect()
        })
        .unwrap_or_default();
    for seg in href.replace('\\', "/").split('/') {
        match seg {
            "" | "." => {}
            ".." => {
                let _ = doc_parts.pop();
            }
            other => doc_parts.push(other.to_string()),
        }
    }
    doc_parts.join("/")
}

/// Check or heal shifted `#Lstart-Lend` code anchors in documentation pages affected by git-diff edits (`D-02`).
///
/// When `auto_heal` is false (e.g. CI check), returns an `Err` describing shifted anchors if any doc pages
/// have out-of-sync line anchors pointing to modified source files.
/// When `auto_heal` is true (e.g. local pre-push / `wiki-sync --write`), writes the repaired line anchors
/// in-place to disk with zero LLM calls, returning the list of repaired page paths.
pub fn check_or_heal_git_diff_anchors(
    repo_root: &Path,
    changed_files: &[String],
    auto_heal: bool,
) -> Result<Vec<String>, String> {
    if changed_files.is_empty() {
        return Ok(Vec::new());
    }

    let snapshot = extract_polyglot_wiki_snapshot(repo_root);
    let blast_radius = resolve_blast_radius_with_snapshot(repo_root, changed_files, &snapshot);
    let mut candidate_docs: Vec<(String, std::path::PathBuf)> = Vec::new();

    for imp in &blast_radius.impacted_docs {
        candidate_docs.push((imp.doc_path.clone(), repo_root.join(&imp.doc_path)));
    }

    let mut anchor_index: Option<Option<AnchorIndex>> = None;
    let mut repaired_pages = Vec::new();
    let mut drift_errors = Vec::new();

    for (rel, path) in candidate_docs {
        if !path.is_file() {
            continue;
        }
        let Ok(raw) = fs::read_to_string(&path) else {
            continue;
        };
        let Some(index) = anchor_index
            .get_or_insert_with(|| AnchorIndex::from_snapshot(&snapshot))
            .as_ref()
        else {
            continue;
        };
        let (repaired, count) = repair_shifted_line_anchors_with_index(index, &rel, &raw);
        if count > 0 && repaired != raw {
            if auto_heal {
                fs::write(&path, &repaired)
                    .map_err(|e| format!("failed to write {}: {e}", path.display()))?;
                repaired_pages.push(rel);
            } else {
                drift_errors.push(format!(
                    "{rel}: {count} shifted code anchor(s) detected pointing to modified source files"
                ));
            }
        }
    }

    if !auto_heal && !drift_errors.is_empty() {
        return Err(format!(
            "Shifted code line anchor drift detected in {} page(s):\n{}\nRun `vox ci wiki-sync --write` to auto-heal line anchors.",
            drift_errors.len(),
            drift_errors.join("\n")
        ));
    }

    repaired_pages.sort();
    repaired_pages.dedup();
    Ok(repaired_pages)
}

/// Execute Tier 1 deterministic self-healing: resolve blast radius, rebuild deterministic
/// `openwiki:auto` blocks with zero LLM calls, and repair shifted line anchors (`WIKI-03`).
pub fn heal_tier1_deterministic(
    repo_root: &Path,
    changed_paths_or_symbols: &[String],
    write: bool,
    output_override: Option<&Path>,
) -> Result<Tier1HealReport, String> {
    let snapshot = extract_polyglot_wiki_snapshot(repo_root);
    let blast_radius =
        resolve_blast_radius_with_snapshot(repo_root, changed_paths_or_symbols, &snapshot);
    let build = openwiki_build(repo_root, write, output_override)?;

    let mut updated_pages: BTreeSet<String> = build.updated_pages.iter().cloned().collect();
    let mut repaired_anchors = 0usize;

    let wiki_dir = match output_override {
        Some(dir) => dir.join("wiki"),
        None => openwiki_pages_dir(repo_root),
    };
    let pages_prefix = format!("{}/", openwiki_pages_rel(repo_root));
    let mut candidate_docs: Vec<(String, std::path::PathBuf)> = Vec::new();
    for page in &build.generated_pages {
        let rel_within_wiki = page.strip_prefix(&pages_prefix).unwrap_or(page.as_str());
        candidate_docs.push((page.clone(), wiki_dir.join(rel_within_wiki)));
    }
    if output_override.is_none() {
        for imp in &blast_radius.impacted_docs {
            if !candidate_docs.iter().any(|(r, _)| r == &imp.doc_path) {
                candidate_docs.push((imp.doc_path.clone(), repo_root.join(&imp.doc_path)));
            }
        }
    }

    let mut anchor_index: Option<Option<AnchorIndex>> = None;
    for (rel, path) in candidate_docs {
        if !path.is_file() {
            continue;
        }
        let Ok(raw) = fs::read_to_string(&path) else {
            continue;
        };
        let Some(index) = anchor_index
            .get_or_insert_with(|| AnchorIndex::build(repo_root))
            .as_ref()
        else {
            continue;
        };
        let (repaired, count) = repair_shifted_line_anchors_with_index(index, &rel, &raw);
        if count > 0 && repaired != raw {
            repaired_anchors += count;
            updated_pages.insert(rel);
            if write {
                fs::write(&path, repaired)
                    .map_err(|e| format!("failed to write {}: {e}", path.display()))?;
            }
        }
    }

    Ok(Tier1HealReport {
        blast_radius,
        llm_calls: 0,
        updated_pages: updated_pages.into_iter().collect(),
        repaired_anchors,
        auto_regions_updated: build.updated_regions,
    })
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

/// Synthesize a minimal grounded prose patch outside `openwiki:auto` fences, verify all 4
/// gates, render unified diff, and optionally prepare a guarded `BotDraftPrSpec` (`WIKI-04`).
/// Surgical, line-scoped Tier-2 fix (`LLM-HEAL-03`): replace one backticked token on one line
/// with `new_token`, leaving every other byte of the document alone. The result is gated by
/// [`verify_tier2_candidate_four_gates`] against `evidence_citation`.
pub fn synthesize_line_scoped_fix(
    repo_root: &Path,
    doc_rel_path: &str,
    line_no: usize,
    old_token: &str,
    new_token: &str,
    evidence_citation: &str,
) -> Result<Tier2ProseHealCandidate, String> {
    let full = repo_root.join(doc_rel_path);
    let original_md =
        fs::read_to_string(&full).map_err(|e| format!("failed to read {}: {e}", full.display()))?;
    let norm_orig = original_md.replace("\r\n", "\n");
    let mut lines: Vec<String> = norm_orig.split('\n').map(str::to_string).collect();
    let idx = line_no
        .checked_sub(1)
        .filter(|i| *i < lines.len())
        .ok_or_else(|| format!("line {line_no} is out of range in {doc_rel_path}"))?;
    let from = format!("`{old_token}`");
    let to = format!("`{new_token}`");
    if !lines[idx].contains(&from) {
        return Err(format!(
            "line {line_no} of {doc_rel_path} does not contain {from}; refusing to guess"
        ));
    }
    lines[idx] = lines[idx].replace(&from, &to);
    let replacement_line = lines[idx].clone();
    let patched_markdown = lines.join("\n");

    let evidence_citations = vec![evidence_citation.to_string()];
    let gate_report = verify_tier2_candidate_four_gates(
        repo_root,
        doc_rel_path,
        &norm_orig,
        &patched_markdown,
        &evidence_citations,
    );
    Ok(Tier2ProseHealCandidate {
        doc_path: doc_rel_path.to_string(),
        summary: format!(
            "{doc_rel_path}:{line_no}: replace {from} with {to} ({evidence_citation})"
        ),
        unified_diff: render_unified_diff(&norm_orig, &patched_markdown, doc_rel_path),
        original_hash: hash_normalized_code(&original_md),
        patched_markdown,
        evidence_citations,
        gate_report,
        draft_pr: None,
        section_edit: Some(Tier2SectionEdit {
            line_start: line_no,
            line_end: line_no,
            replacement_prose: replacement_line,
        }),
    })
}

fn is_plain_replacement_token(s: &str) -> bool {
    !s.is_empty()
        && s.len() <= 120
        && s.chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '-' | ':' | '.' | '/'))
}

/// Pages the automatic fixer may rewrite. Decision records (`adr/`), history, the changelog and
/// any page whose file name carries an ISO date are *point-in-time records*: renaming a crate in
/// them rewrites history rather than correcting a stale claim. Those are for a human (or a
/// `status: legacy` demotion), never for `--apply`.
#[must_use]
pub fn is_autofix_eligible_path(doc_rel_path: &str) -> bool {
    let rel = doc_rel_path.replace('\\', "/");
    if rel.starts_with("docs/src/adr/")
        || rel.contains("/history/")
        || rel.contains("/archive/")
        || rel.ends_with("/changelog.md")
    {
        return false;
    }
    let name = rel.rsplit('/').next().unwrap_or(&rel);
    let bytes = name.as_bytes();
    // `YYYY-MM-DD` anywhere in the file name.
    !(0..bytes.len().saturating_sub(9)).any(|i| {
        let w = &bytes[i..i + 10];
        w[..4].iter().all(u8::is_ascii_digit)
            && w[4] == b'-'
            && w[5..7].iter().all(u8::is_ascii_digit)
            && w[7] == b'-'
            && w[8..10].iter().all(u8::is_ascii_digit)
    })
}

fn retired_symbol_entry_citation(
    repo_root: &Path,
    rel: &str,
    needle: &str,
    replacement: &str,
) -> Option<String> {
    let text = fs::read_to_string(repo_root.join(rel)).ok()?;
    let norm = text.replace("\r\n", "\n");
    let lines: Vec<&str> = norm.lines().collect();
    let needle_low = needle.to_ascii_lowercase();
    let repl_low = replacement.to_ascii_lowercase();
    let idx = lines
        .iter()
        .position(|l| l.to_ascii_lowercase().contains(&needle_low))?;
    let mut end = idx;
    for (offset, line) in lines.iter().enumerate().skip(idx + 1).take(3) {
        if line.trim_start().starts_with("- ") {
            break;
        }
        if line.to_ascii_lowercase().contains(&repl_low) {
            end = offset;
            break;
        }
    }
    Some(format!("[{rel}:L{}-L{}]", idx + 1, end + 1))
}

/// Plan one surgical fix per prescriptive retired-symbol mention in `doc_rel_path` that has a
/// plain canonical replacement. Evidence is the retired-symbols contract line, or the replacement
/// crate's manifest when the retirement is only known to the resolver. Nothing is written.
pub fn plan_retired_symbol_fixes(
    repo_root: &Path,
    registry: &crate::claims::GroundTruthRegistry,
    doc_rel_path: &str,
) -> Result<Vec<Tier2ProseHealCandidate>, String> {
    use crate::claims::{MentionRole, ResolutionStatus, extract_mentions};
    if !is_autofix_eligible_path(doc_rel_path) {
        return Ok(Vec::new());
    }
    let full = repo_root.join(doc_rel_path);
    let content =
        fs::read_to_string(&full).map_err(|e| format!("failed to read {}: {e}", full.display()))?;
    let mut out: Vec<Tier2ProseHealCandidate> = Vec::new();
    let mut seen: BTreeSet<(usize, String)> = BTreeSet::new();
    for m in extract_mentions(Path::new(doc_rel_path), &content) {
        let rm = registry.resolve_mention(&m);
        if rm.status != ResolutionStatus::Retired || rm.extracted.role != MentionRole::Prescribes {
            continue;
        }
        // Only a crate-name mention whose exact name is in the rename table is rewritten. Regex
        // retirements also match prefixes (`vox-dei-d`) and commands containing the name, and
        // some are ambiguous (`vox-dei`), so they are reported but never auto-fixed.
        if rm.extracted.kind != crate::claims::MentionKind::CrateName {
            continue;
        }
        let Some(replacement) = registry
            .exact_retired_crate_replacement(&rm.extracted.raw_text)
            .filter(|r| is_plain_replacement_token(r) && *r != rm.extracted.raw_text)
        else {
            continue;
        };
        if !seen.insert((rm.extracted.line_number, rm.extracted.raw_text.clone())) {
            continue;
        }
        let citation = retired_symbol_entry_citation(
            repo_root,
            "contracts/documentation/retired-symbols.v1.yaml",
            &rm.extracted.normalized_target,
            replacement,
        )
        .or_else(|| {
            let manifest = format!("crates/{replacement}/Cargo.toml");
            crate::claims::self_heal_bot::contract_line_citation(repo_root, &manifest, replacement)
                .or_else(|| {
                    repo_root
                        .join(&manifest)
                        .is_file()
                        .then(|| format!("[{manifest}:L1-L1]"))
                })
        });
        let Some(citation) = citation else { continue };
        if let Ok(c) = synthesize_line_scoped_fix(
            repo_root,
            doc_rel_path,
            rm.extracted.line_number,
            &rm.extracted.raw_text,
            replacement,
            &citation,
        ) {
            out.push(c);
        }
    }
    Ok(out)
}

/// Apply every gate-passing retired-symbol fix to `doc_rel_path`, one at a time, re-planning
/// after each write so overlapping fixes cannot clobber each other. Returns the applied
/// summaries. Fixes that fail any of the four gates are skipped, never forced.
pub fn apply_retired_symbol_fixes(
    repo_root: &Path,
    registry: &crate::claims::GroundTruthRegistry,
    doc_rel_path: &str,
) -> Result<Vec<String>, String> {
    let full = repo_root.join(doc_rel_path);
    let mut applied = Vec::new();
    let mut skipped_at: BTreeSet<String> = BTreeSet::new();
    for _ in 0..64 {
        let plans = plan_retired_symbol_fixes(repo_root, registry, doc_rel_path)?;
        let Some(next) = plans
            .into_iter()
            .find(|c| c.gate_report.passed && !skipped_at.contains(&c.summary))
        else {
            break;
        };
        if next.patched_markdown.is_empty() {
            skipped_at.insert(next.summary);
            continue;
        }
        fs::write(&full, &next.patched_markdown)
            .map_err(|e| format!("failed to write {}: {e}", full.display()))?;
        applied.push(next.summary);
    }
    Ok(applied)
}

/// Derive a deterministic lowercase `[a-z0-9-]` subsystem slug (`<= 48` chars, no leading/trailing `-`)
/// from a documentation relative path (e.g. `docs/src/architecture/foo.md` -> `architecture-foo`).
/// When the sanitized slug exceeds 48 chars, keeps up to 39 prefix chars + `"-"` + an 8-hex
/// SHA-256 prefix of the normalized `doc_rel_path` to prevent branch-name collisions.
#[must_use]
pub fn derive_doc_subsystem(doc_rel_path: &str) -> String {
    let norm = doc_rel_path.trim().replace('\\', "/");
    let trimmed = norm.trim_start_matches("./");
    let stripped = trimmed
        .strip_prefix("docs/src/")
        .or_else(|| trimmed.strip_prefix("docs/"))
        .unwrap_or(trimmed);
    let without_ext = stripped
        .strip_suffix(".mdx")
        .or_else(|| stripped.strip_suffix(".md"))
        .unwrap_or(stripped);

    let mut slug = String::with_capacity(without_ext.len());
    let mut prev_hyphen = true;
    for ch in without_ext.chars() {
        let lower = ch.to_ascii_lowercase();
        if lower.is_ascii_lowercase() || lower.is_ascii_digit() {
            slug.push(lower);
            prev_hyphen = false;
        } else if !prev_hyphen {
            slug.push('-');
            prev_hyphen = true;
        }
    }
    while slug.ends_with('-') {
        slug.pop();
    }
    if slug.is_empty() {
        return "docs".to_string();
    }
    if slug.len() <= 48 {
        return slug;
    }
    let digest = crate::claims::llm_verifier::sha256_hex(trimmed.as_bytes());
    let hash8 = &digest[..8];
    let prefix = slug[..39].trim_end_matches('-');
    if prefix.is_empty() {
        hash8.to_string()
    } else {
        format!("{prefix}-{hash8}")
    }
}

pub fn synthesize_grounded_prose_patch(
    repo_root: &Path,
    doc_rel_path: &str,
    symbol_name: &str,
    new_fact: &str,
    evidence_citation: &str,
    draft_subsystem: Option<&str>,
    ledger: &mut BotMetricsLedger,
) -> Result<Tier2ProseHealCandidate, String> {
    let full = repo_root.join(doc_rel_path);
    let original_md =
        fs::read_to_string(&full).map_err(|e| format!("failed to read {}: {e}", full.display()))?;
    let original_hash = hash_normalized_code(&original_md);
    let note_line =
        format!("- Verified contract (`{symbol_name}`): {new_fact} {evidence_citation}");

    let marker = "## Human Architecture Notes";
    let patched_markdown = if original_md.contains(&note_line) {
        original_md.clone()
    } else if let Some(pos) = original_md.find(marker) {
        let after = &original_md[pos + marker.len()..];
        let insert_at = pos + marker.len() + after.find('\n').map(|i| i + 1).unwrap_or(after.len());
        let mut out = String::with_capacity(original_md.len() + note_line.len() + 8);
        out.push_str(&original_md[..insert_at]);
        out.push('\n');
        out.push_str(&note_line);
        out.push('\n');
        out.push_str(&original_md[insert_at..]);
        out
    } else {
        let mut out = original_md.clone();
        if !out.ends_with('\n') {
            out.push('\n');
        }
        out.push_str(&format!("\n{marker}\n\n{note_line}\n"));
        out
    };

    let evidence_citations = vec![evidence_citation.to_string()];
    let gate_report = verify_tier2_candidate_four_gates(
        repo_root,
        doc_rel_path,
        &original_md,
        &patched_markdown,
        &evidence_citations,
    );
    let unified_diff = render_unified_diff(&original_md, &patched_markdown, doc_rel_path);
    let summary =
        format!("Ground prose documentation for `{symbol_name}` against {evidence_citation}");

    let draft_pr = if gate_report.passed
        && let Some(subsystem) = draft_subsystem
        && (doc_rel_path.starts_with("docs/src/"))
    {
        ledger
            .plan_or_update_draft_pr(&CandidateDocPatch {
                subsystem: subsystem.to_string(),
                target_doc_path: doc_rel_path.to_string(),
                updated_markdown: patched_markdown.clone(),
                evidence_citations: evidence_citations.clone(),
                summary: summary.clone(),
            })
            .map_err(|e| format!("draft PR rejected: {e:?}"))?
    } else {
        None
    };

    Ok(Tier2ProseHealCandidate {
        doc_path: doc_rel_path.to_string(),
        summary,
        unified_diff,
        original_hash,
        patched_markdown,
        evidence_citations,
        gate_report,
        draft_pr,
        section_edit: None,
    })
}

/// Apply a verified heal patch safely under `repo_root/docs/`.
pub fn apply_heal_patch_to_file(
    repo_root: &Path,
    doc_rel_path: &str,
    patched_markdown: &str,
) -> Result<(), String> {
    let norm = doc_rel_path.trim().replace('\\', "/");
    if !norm.starts_with("docs/") || norm.contains("..") {
        return Err(format!("refusing out-of-scope doc write `{norm}`"));
    }
    let full = repo_root.join(&norm);
    fs::write(&full, patched_markdown)
        .map_err(|e| format!("failed to write {}: {e}", full.display()))
}

/// Demote a stale/unfixable documentation page to `status: "legacy"` in frontmatter (`WIKI-04`).
pub fn demote_doc_to_legacy(repo_root: &Path, doc_rel_path: &str) -> Result<String, String> {
    demote_doc_to_legacy_with_target(repo_root, doc_rel_path, None)
}

/// Demote a stale/unfixable documentation page to `status: "legacy"` in frontmatter with an optional
/// `superseded_by` redirection target (`D-03`, `WIKI-04`).
pub fn demote_doc_to_legacy_with_target(
    repo_root: &Path,
    doc_rel_path: &str,
    superseded_by: Option<&str>,
) -> Result<String, String> {
    let norm = doc_rel_path.trim().replace('\\', "/");
    if !norm.starts_with("docs/") || norm.contains("..") {
        return Err(format!("refusing out-of-scope demotion `{norm}`"));
    }
    let full = repo_root.join(&norm);
    let raw =
        fs::read_to_string(&full).map_err(|e| format!("failed to read {}: {e}", full.display()))?;
    let updated = if let Some(rest) = raw.strip_prefix("---\n")
        && let Some(end) = rest.find("\n---")
    {
        let fm = &rest[..end];
        let mut lines: Vec<String> = Vec::new();
        let mut had_status = false;
        let mut had_superseded = false;

        for line in fm.lines() {
            let trimmed = line.trim_start();
            if trimmed.starts_with("status:") {
                lines.push("status: \"legacy\"".to_string());
                had_status = true;
            } else if trimmed.starts_with("superseded_by:") {
                if let Some(target) = superseded_by {
                    lines.push(format!("superseded_by: \"{target}\""));
                } else {
                    lines.push(line.to_string());
                }
                had_superseded = true;
            } else {
                lines.push(line.to_string());
            }
        }
        if !had_status {
            lines.push("status: \"legacy\"".to_string());
        }
        if !had_superseded && let Some(target) = superseded_by {
            lines.push(format!("superseded_by: \"{target}\""));
        }
        format!("---\n{}\n---{}", lines.join("\n"), &rest[end + 4..])
    } else {
        if let Some(target) = superseded_by {
            format!("---\nstatus: \"legacy\"\nsuperseded_by: \"{target}\"\n---\n\n{raw}")
        } else {
            format!("---\nstatus: \"legacy\"\n---\n\n{raw}")
        }
    };
    fs::write(&full, &updated).map_err(|e| format!("failed to write {}: {e}", full.display()))?;
    Ok(updated)
}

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
    let mut in_code_fence = false;
    let mut in_auto_fence = false;
    let mut current_heading: Option<String> = None;

    // Check line by line up to target_line
    for (i, line) in lines.iter().enumerate() {
        let line_num = i + 1;
        let trimmed = line.trim();

        if trimmed.starts_with("```") {
            in_code_fence = !in_code_fence;
            if line_num == target_line {
                return None;
            }
            continue;
        }
        if in_code_fence && line_num == target_line {
            return None;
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

        if trimmed.starts_with('#') && !in_code_fence {
            current_heading = Some(trimmed.to_string());
            if line_num == target_line {
                return None; // Heading itself is not a prose paragraph
            }
        }
    }

    if in_code_fence || in_auto_fence {
        return None;
    }

    // Now expand around target_line (1-based index: target_line - 1 in 0-based lines) to find the paragraph boundaries
    let target_idx = target_line - 1;
    if lines[target_idx].trim().is_empty() {
        return None;
    }

    // Find start of paragraph (moving backwards until empty line, heading, fence, or auto marker)
    let mut start_idx = target_idx;
    while start_idx > fm_end {
        let prev = start_idx - 1;
        let trimmed = lines[prev].trim();
        if trimmed.is_empty()
            || trimmed.starts_with('#')
            || trimmed.starts_with("```")
            || trimmed.contains("openwiki:auto:start")
            || trimmed.contains("openwiki:auto:end")
            || trimmed.starts_with("<!--")
        {
            break;
        }
        start_idx = prev;
    }

    // Find end of paragraph (moving forwards until empty line, heading, fence, or auto marker)
    let mut end_idx = target_idx;
    while end_idx + 1 < lines.len() {
        let next = end_idx + 1;
        let trimmed = lines[next].trim();
        if trimmed.is_empty()
            || trimmed.starts_with('#')
            || trimmed.starts_with("```")
            || trimmed.contains("openwiki:auto:start")
            || trimmed.contains("openwiki:auto:end")
            || trimmed.starts_with("<!--")
        {
            break;
        }
        end_idx = next;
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
        return Err(format!("four gates failed: {:?}", gate_report.diagnostics));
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
#[path = "openwiki_heal_tests.rs"]
mod tests;

#[cfg(test)]
mod blast_radius_scan_tests {
    use super::resolve_blast_radius;

    #[test]
    fn multi_pattern_scan_matches_plain_substring_semantics() {
        let root = std::env::temp_dir().join(format!("vox-blast-radius-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let root = root.as_path();
        std::fs::create_dir_all(root.join("docs/src")).unwrap();
        std::fs::write(
            root.join("docs/src/a.md"),
            "Mentions crates/foo/src/lib.rs directly.\n",
        )
        .unwrap();
        std::fs::write(
            root.join("docs/src/b.md"),
            "Only the basename helper.rs here.\n",
        )
        .unwrap();
        std::fs::write(root.join("docs/src/c.md"), "Nothing relevant.\n").unwrap();
        let report = resolve_blast_radius(
            root,
            &[
                "crates/foo/src/lib.rs".to_string(),
                "crates/bar/src/helper.rs".to_string(),
            ],
        );
        let docs: Vec<&str> = report
            .impacted_docs
            .iter()
            .map(|d| d.doc_path.as_str())
            .collect();
        assert!(docs.contains(&"docs/src/a.md"), "{docs:?}");
        assert!(docs.contains(&"docs/src/b.md"), "{docs:?}");
        assert!(!docs.contains(&"docs/src/c.md"), "{docs:?}");
        let a = report
            .impacted_docs
            .iter()
            .find(|d| d.doc_path == "docs/src/a.md")
            .unwrap();
        assert!(
            a.reasons
                .iter()
                .any(|r| r == "documented_in:crates/foo/src/lib.rs")
        );
        let _ = std::fs::remove_dir_all(root);
    }
}
