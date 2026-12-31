use std::collections::{BTreeSet, HashMap};
use std::fs;
use std::path::Path;

use crate::claims::hasher::hash_normalized_code;

use super::tier2_gates::{
    Tier2ProseHealCandidate, Tier2SectionEdit, render_unified_diff,
    verify_tier2_candidate_four_gates,
};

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
    // Decision records also live outside `adr/`, e.g. `architecture/adr-042-….md`.
    if name.to_ascii_lowercase().starts_with("adr-") {
        return false;
    }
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

/// Pages the healer may touch at all: not a point-in-time record, and not generated (those are
/// fixed at their source). The PR planner separately restricts itself to `docs/src`.
fn is_bot_editable_page(doc_rel_path: &str) -> bool {
    is_autofix_eligible_path(doc_rel_path) && !doc_rel_path.ends_with(".generated.md")
}

/// Repo files by file name, honouring `.gitignore` and skipping archives and hidden folders.
#[must_use]
pub fn index_repo_files(repo_root: &Path) -> HashMap<String, Vec<String>> {
    let mut index: HashMap<String, Vec<String>> = HashMap::new();
    for entry in ignore::WalkBuilder::new(repo_root)
        .require_git(false)
        .build()
        .flatten()
    {
        if !entry.file_type().is_some_and(|t| t.is_file()) {
            continue;
        }
        let Ok(rel) = entry.path().strip_prefix(repo_root) else {
            continue;
        };
        let rel = rel.to_string_lossy().replace('\\', "/");
        if rel.split('/').any(|seg| seg == "archive") {
            continue;
        }
        let name = rel.rsplit('/').next().unwrap_or(&rel).to_string();
        index.entry(name).or_default().push(rel);
    }
    index
}

/// Where a missing file most likely moved to, or `None` when that is a guess. The new file must
/// keep the file name and either its parent folder name or its crate, and be the only such file.
fn moved_file_target<'a>(old: &str, index: &'a HashMap<String, Vec<String>>) -> Option<&'a str> {
    let segs: Vec<&str> = old.split('/').collect();
    let (name, parents) = segs.split_last()?;
    let parent = parents.last()?;
    let same_name = index.get(*name)?;
    let only = |keep: &dyn Fn(&str) -> bool| {
        let mut hits = same_name.iter().filter(|p| keep(p));
        hits.next().filter(|_| hits.next().is_none())
    };
    let crate_dir =
        (parents[0] == "crates" && parents.len() >= 2).then(|| format!("crates/{}/", parents[1]));
    let generic = matches!(
        *name,
        "mod.rs" | "lib.rs" | "main.rs" | "README.md" | "Cargo.toml"
    );
    crate_dir
        .filter(|_| !generic)
        .and_then(|dir| only(&|p| p.starts_with(&dir)))
        .or_else(|| {
            let tail = format!("/{parent}/{name}");
            // `src/lib.rs` and friends match everywhere; a shared tail there proves nothing.
            (!generic && *parent != "src").then(|| only(&|p| p.ends_with(&tail)))?
        })
        .map(String::as_str)
}

/// Plan one surgical fix per prescriptive reference to a file that no longer exists but has
/// exactly one convincing new home (see [`moved_file_target`]). Nothing is written.
pub fn plan_moved_file_fixes(
    repo_root: &Path,
    mentions: &[crate::claims::ResolvedMention],
    index: &HashMap<String, Vec<String>>,
) -> Vec<Tier2ProseHealCandidate> {
    use crate::claims::{MentionKind, ResolutionStatus};
    let mut seen = BTreeSet::new();
    mentions
        .iter()
        .filter(|m| {
            m.is_open_finding()
                && m.status == ResolutionStatus::Missing
                && m.extracted.kind == MentionKind::FilePath
                && is_bot_editable_page(&m.extracted.source_file)
        })
        .filter_map(|m| {
            let e = &m.extracted;
            let new = moved_file_target(&e.raw_text, index)?;
            if !seen.insert((&e.source_file, e.line_number, &e.raw_text)) {
                return None;
            }
            synthesize_line_scoped_fix(
                repo_root,
                &e.source_file,
                e.line_number,
                &e.raw_text,
                new,
                &format!("[{new}:L1-L1]"),
            )
            .ok()
        })
        .collect()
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

const RETIRED_HEAL_SKIP_PHRASES: &[&str] = &[
    "no separate ",
    "there is no ",
    "do not use",
    "never use",
    "must not",
    "avoid ",
    "don't use",
    "not yet",
    "renamed from",
    "planned crate",
    "planned — not yet landed",
    "wait for / contribute",
    "retired",
    "deleted",
    "historical",
    "legacy",
];

fn line_has_non_prescriptive_retired_framing(line: &str) -> bool {
    let lower = line.to_ascii_lowercase();
    RETIRED_HEAL_SKIP_PHRASES
        .iter()
        .any(|phrase| lower.contains(phrase))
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
    if !is_bot_editable_page(doc_rel_path) {
        return Ok(Vec::new());
    }
    let full = repo_root.join(doc_rel_path);
    let content =
        fs::read_to_string(&full).map_err(|e| format!("failed to read {}: {e}", full.display()))?;
    let norm_content = content.replace("\r\n", "\n");
    let lines: Vec<&str> = norm_content.split('\n').collect();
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
        if lines
            .get(rm.extracted.line_number.saturating_sub(1))
            .is_some_and(|line| line_has_non_prescriptive_retired_framing(line))
        {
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

#[cfg(test)]
mod moved_file_tests {
    use super::*;
    use crate::claims::scan_corpus;

    #[test]
    fn index_repo_files_and_plan_moved_file_fixes_only_follow_one_convincing_move() {
        let root = std::env::temp_dir().join(format!("vox-moved-files-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        let write = |rel: &str, text: &str| {
            let p = root.join(rel);
            fs::create_dir_all(p.parent().unwrap()).unwrap();
            fs::write(p, text).unwrap();
        };
        write("crates/vox-a/src/deep/lease.rs", "pub fn lease() {}\n");
        write("crates/vox-b/src/other.rs", "pub fn other() {}\n");
        write("archive/vox-c/src/gone.rs", "pub fn gone() {}\n");
        let page = |body: &str| format!("---\ntitle: \"T\"\n---\n\n# T\n\n{body}\n");
        write(
            "docs/src/reference/a.md",
            &page("Leases live in `crates/vox-a/src/lease.rs` today."),
        );
        // Same file name in an unrelated crate, or only in the archive: a guess, so no fix.
        write(
            "docs/src/reference/b.md",
            &page("See `crates/vox-z/src/other.rs` and `crates/vox-c/src/gone.rs`."),
        );
        write(
            "docs/src/reference/c.generated.md",
            &page("Leases live in `crates/vox-a/src/lease.rs` today."),
        );

        let index = index_repo_files(&root);
        assert!(!index.contains_key("gone.rs"));
        let mentions = scan_corpus(&root, None).unwrap();
        let fixes = plan_moved_file_fixes(&root, &mentions, &index);
        assert_eq!(fixes.len(), 1, "{fixes:#?}");
        let fix = &fixes[0];
        assert_eq!(fix.doc_path, "docs/src/reference/a.md");
        assert!(
            fix.patched_markdown
                .contains("`crates/vox-a/src/deep/lease.rs`")
        );
        assert!(
            fix.gate_report.rewrite_guard_passed,
            "{:?}",
            fix.gate_report.diagnostics
        );

        // The new path is only grounded by its own citation, not by any other file.
        let wrong = synthesize_line_scoped_fix(
            &root,
            "docs/src/reference/a.md",
            7,
            "crates/vox-a/src/lease.rs",
            "crates/vox-a/src/deep/lease.rs",
            "[crates/vox-b/src/other.rs:L1-L1]",
        )
        .unwrap();
        assert!(!wrong.gate_report.rewrite_guard_passed);
        let _ = fs::remove_dir_all(&root);
    }
}
