//! Bi-directional KB promotion from `kb_findings` and MemPalace learnings into repo-local
//! `docs/wiki/` or global `~/.vox/library/` (`KB-03`), gated by sanitization, fail-closed
//! `promotion_eligibility`, and mechanical source/line citation verification.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result, bail};
use serde::{Deserialize, Serialize};
use vox_db::kb_text::{FindingStatus, SanitizedText};
use vox_db::{NewKbHealProposal, VoxDb};

use crate::kb_rewrite_guard::{
    RewriteGuardReport, verify_page_one_rewrite_with_cited_numbers, verify_section_rewrite,
};
use crate::kb_staleness::{
    MechanicalEvidenceInput, MechanicalVerificationResult, verify_doc_mechanically,
};
use crate::trust::{PromotionEligibility, TrustLookup, promotion_eligibility};

/// Destination (or source) tier for promoted Markdown knowledge artifacts.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PromotionTargetScope {
    RepoLocalWiki,
    GlobalLibrary,
}

/// Mechanical verification result over inline file / `#Lstart-Lend` citations in a note.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MechanicalCitationCheck {
    pub checked_links: usize,
    pub invalid_links: Vec<String>,
    pub valid: bool,
}

/// Outcome of promoting a `kb_findings` row or MemPalace learning note.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PromotionOutcome {
    pub slug: String,
    pub target_scope: PromotionTargetScope,
    pub output_path: String,
    pub checked_citations: usize,
}

fn sanitize_slug(raw: &str) -> Result<String> {
    let cleaned: String = raw
        .trim()
        .to_ascii_lowercase()
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '-' || c == '_' {
                c
            } else {
                '-'
            }
        })
        .collect();
    let trimmed = cleaned.trim_matches('-').to_string();
    if trimmed.is_empty() || trimmed.contains("..") {
        bail!("invalid promotion slug `{raw}`");
    }
    Ok(trimmed)
}

fn parse_line_range(fragment: &str) -> Option<(usize, usize)> {
    let f = fragment.strip_prefix('L')?;
    if let Some((start_s, end_s)) = f.split_once("-L") {
        let start = start_s.parse::<usize>().ok()?;
        let end = end_s.parse::<usize>().ok()?;
        Some((start, end))
    } else {
        let line = f.parse::<usize>().ok()?;
        Some((line, line))
    }
}

/// Mechanically verify all repo-relative Markdown links (`[label](path)` / `#Lstart-Lend`)
/// against `repo_root`. External HTTP(S), `mailto:`, `kb://`, and in-page `#anchor` links
/// are ignored; path escapes and out-of-range line spans fail closed.
#[must_use]
pub fn verify_citations_mechanically(repo_root: &Path, markdown: &str) -> MechanicalCitationCheck {
    verify_citations_mechanically_for_doc(repo_root, None, markdown)
}

/// Mechanically verify Markdown links against `repo_root`, optionally resolving `../`
/// document-relative citations from `doc_rel_path`'s parent directory while strictly
/// enforcing canonical containment within `repo_root`.
#[must_use]
pub fn verify_citations_mechanically_for_doc(
    repo_root: &Path,
    doc_rel_path: Option<&str>,
    markdown: &str,
) -> MechanicalCitationCheck {
    let mut checked_links = 0_usize;
    let mut invalid_links = Vec::new();
    let mut cursor = markdown;
    let canon_root = repo_root.canonicalize().ok();

    while let Some(open_br) = cursor.find("](") {
        let after = &cursor[open_br + 2..];
        let Some(close_par) = after.find(')') else {
            break;
        };
        let raw_target = after[..close_par].trim();
        let target = raw_target.split_whitespace().next().unwrap_or("");
        cursor = &after[close_par + 1..];

        if target.is_empty()
            || target.starts_with('#')
            || target.starts_with("http://")
            || target.starts_with("https://")
            || target.starts_with("mailto:")
            || target.starts_with("kb://")
        {
            continue;
        }
        checked_links += 1;

        let (file_part, fragment_opt) = match target.split_once('#') {
            Some((p, frag)) => (p.trim_start_matches("./"), Some(frag)),
            None => (target.trim_start_matches("./"), None),
        };
        if file_part.is_empty() || file_part.starts_with('/') || file_part.contains('\\') {
            invalid_links.push(target.to_string());
            continue;
        }

        let full = if file_part.contains("..") {
            let Some(rel) = doc_rel_path else {
                invalid_links.push(target.to_string());
                continue;
            };
            let doc_dir = repo_root
                .join(rel)
                .parent()
                .unwrap_or(repo_root)
                .to_path_buf();
            let candidate = doc_dir.join(file_part);
            let Some(root_canon) = canon_root.as_ref() else {
                invalid_links.push(target.to_string());
                continue;
            };
            let Ok(cand_canon) = candidate.canonicalize() else {
                invalid_links.push(target.to_string());
                continue;
            };
            if !cand_canon.starts_with(root_canon) || !cand_canon.is_file() {
                invalid_links.push(target.to_string());
                continue;
            }
            cand_canon
        } else {
            let direct = repo_root.join(file_part);
            if !direct.is_file() {
                invalid_links.push(target.to_string());
                continue;
            }
            direct
        };

        if let Some(frag) = fragment_opt
            && let Some((start, end)) = parse_line_range(frag)
        {
            match vox_bounded_fs::read_utf8_path_capped(&full) {
                Ok(text) => {
                    let line_count = text.lines().count().max(1);
                    if start == 0 || start > end || end > line_count {
                        invalid_links.push(target.to_string());
                    }
                }
                Err(_) => invalid_links.push(target.to_string()),
            }
        }
    }

    let valid = invalid_links.is_empty();
    MechanicalCitationCheck {
        checked_links,
        invalid_links,
        valid,
    }
}

fn target_dir_for_scope(
    repo_root: &Path,
    global_library_dir: &Path,
    scope: PromotionTargetScope,
) -> PathBuf {
    match scope {
        PromotionTargetScope::RepoLocalWiki => {
            if repo_root.join("docs").join("src").is_dir() {
                repo_root
                    .join("docs")
                    .join("src")
                    .join("openwiki")
                    .join("promoted")
            } else if repo_root.join("docs").join("openwiki").is_dir() {
                repo_root.join("docs").join("openwiki").join("promoted")
            } else {
                repo_root.join("docs").join("wiki").join("promoted")
            }
        }
        PromotionTargetScope::GlobalLibrary => global_library_dir.join("promoted"),
    }
}

fn render_promoted_markdown(
    title: &str,
    summary: &str,
    body: &str,
    citations: &[String],
    origin: &str,
) -> String {
    let clean_title = SanitizedText::new(title).as_str().replace('"', "'");
    let clean_summary = SanitizedText::new(summary).as_str().replace('"', "'");
    let clean_body = SanitizedText::new(body).as_str().to_string();

    let mut cite_section = String::new();
    if !citations.is_empty() {
        cite_section.push_str("\n\n## Citations\n\n");
        for c in citations {
            let clean_c = SanitizedText::new(c);
            cite_section.push_str(&format!("- [{}]({})\n", clean_c.as_str(), clean_c.as_str()));
        }
    }

    format!(
        "---\n\
         title: \"{clean_title}\"\n\
         description: \"{clean_summary}\"\n\
         category: \"Knowledge\"\n\
         status: \"current\"\n\
         origin: \"{origin}\"\n\
         ---\n\n\
         # {clean_title}\n\n\
         <!-- kb:summary -->\n\
         {clean_summary}\n\
         <!-- /kb:summary -->\n\n\
         {clean_body}{cite_section}\n"
    )
}

/// Promote a `kb_findings` row into repo-local `docs/wiki/promoted/` or global `~/.vox/library/promoted/`,
/// enforcing `SanitizedText`, fail-closed `promotion_eligibility`, and mechanical citation validation.
pub async fn promote_finding_to_kb(
    db: &VoxDb,
    repo_root: &Path,
    global_library_dir: &Path,
    finding_id: &str,
    target: PromotionTargetScope,
    reviewer: &str,
    trust_lookup: &TrustLookup,
    extra_citations: &[String],
) -> Result<PromotionOutcome> {
    if let PromotionEligibility::Ineligible { reason } = promotion_eligibility(trust_lookup) {
        bail!("finding `{finding_id}` blocked by promotion_eligibility: {reason}");
    }

    let row = db
        .kb_finding_by_id(finding_id)
        .await
        .context("lookup finding")?
        .with_context(|| format!("finding `{finding_id}` not found"))?;

    let mut body = row.summary.clone();
    if !row.quotes.is_empty() {
        body.push_str("\n\n### Quotes\n");
        for q in &row.quotes {
            body.push_str(&format!("\n> {}\n", SanitizedText::new(q).as_str()));
        }
    }
    let rendered = render_promoted_markdown(
        &row.title,
        &row.summary,
        &body,
        extra_citations,
        "kb_findings",
    );

    let check = verify_citations_mechanically(repo_root, &rendered);
    if !check.valid {
        bail!(
            "citation verification failed for `{finding_id}`: {:?}",
            check.invalid_links
        );
    }

    let slug = sanitize_slug(&row.title)?;
    let dest_dir = target_dir_for_scope(repo_root, global_library_dir, target);
    std::fs::create_dir_all(&dest_dir)
        .with_context(|| format!("create promotion dir {}", dest_dir.display()))?;
    let dest = dest_dir.join(format!("{slug}.md"));
    std::fs::write(&dest, &rendered)
        .with_context(|| format!("write promoted note {}", dest.display()))?;

    let note = dest.display().to_string();
    db.kb_finding_mark_reviewed(finding_id, FindingStatus::Promoted, reviewer, Some(&note))
        .await
        .context("mark finding promoted")?;

    Ok(PromotionOutcome {
        slug,
        target_scope: target,
        output_path: note,
        checked_citations: check.checked_links,
    })
}

/// Promote a `MemPalace` session learning note into repo-local `docs/wiki/promoted/` or
/// global `~/.vox/library/promoted/`, passing sanitization, trust, and citation gates.
pub fn promote_mempalace_learning_to_kb(
    repo_root: &Path,
    global_library_dir: &Path,
    slug: &str,
    title: &str,
    summary: &str,
    body: &str,
    citations: &[String],
    target: PromotionTargetScope,
    trust_lookup: &TrustLookup,
) -> Result<PromotionOutcome> {
    if let PromotionEligibility::Ineligible { reason } = promotion_eligibility(trust_lookup) {
        bail!("learning `{slug}` blocked by promotion_eligibility: {reason}");
    }

    let clean_slug = sanitize_slug(slug)?;
    let rendered = render_promoted_markdown(title, summary, body, citations, "mempalace");
    let check = verify_citations_mechanically(repo_root, &rendered);
    if !check.valid {
        bail!(
            "citation verification failed for learning `{clean_slug}`: {:?}",
            check.invalid_links
        );
    }

    let dest_dir = target_dir_for_scope(repo_root, global_library_dir, target);
    std::fs::create_dir_all(&dest_dir)
        .with_context(|| format!("create promotion dir {}", dest_dir.display()))?;
    let dest = dest_dir.join(format!("{clean_slug}.md"));
    std::fs::write(&dest, &rendered)
        .with_context(|| format!("write promoted learning {}", dest.display()))?;

    Ok(PromotionOutcome {
        slug: clean_slug,
        target_scope: target,
        output_path: dest.display().to_string(),
        checked_citations: check.checked_links,
    })
}

/// Synchronize an already-promoted note bi-directionally between repo-local `docs/wiki/promoted/`
/// and global `~/.vox/library/promoted/`, re-running sanitization and citation validation.
pub fn sync_promoted_note_bidirectional(
    repo_root: &Path,
    global_library_dir: &Path,
    slug: &str,
    direction: PromotionTargetScope,
) -> Result<PathBuf> {
    let clean_slug = sanitize_slug(slug)?;
    let (src_scope, dst_scope) = match direction {
        PromotionTargetScope::GlobalLibrary => (
            PromotionTargetScope::RepoLocalWiki,
            PromotionTargetScope::GlobalLibrary,
        ),
        PromotionTargetScope::RepoLocalWiki => (
            PromotionTargetScope::GlobalLibrary,
            PromotionTargetScope::RepoLocalWiki,
        ),
    };
    let src = target_dir_for_scope(repo_root, global_library_dir, src_scope)
        .join(format!("{clean_slug}.md"));
    let raw = vox_bounded_fs::read_utf8_path_capped(&src)
        .with_context(|| format!("read promoted source {}", src.display()))?;
    let sanitized = SanitizedText::new(&raw).as_str().to_string();
    let check = verify_citations_mechanically(repo_root, &sanitized);
    if !check.valid {
        bail!(
            "bi-directional sync blocked due to invalid citations in `{clean_slug}`: {:?}",
            check.invalid_links
        );
    }
    let dst_dir = target_dir_for_scope(repo_root, global_library_dir, dst_scope);
    std::fs::create_dir_all(&dst_dir)?;
    let dst = dst_dir.join(format!("{clean_slug}.md"));
    std::fs::write(&dst, sanitized)?;
    Ok(dst)
}

/// Section rewrite target specifying 1-based start and end lines and the replacement prose (`D-05`).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct SectionRewriteTarget {
    pub line_start: usize,
    pub line_end: usize,
    pub replacement_prose: String,
}

/// External 4-gate verification verdict supplied by `openwiki_heal` or external checker (`D-05`).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ExternalFourGateVerdict {
    pub passed: bool,
    pub rewrite_guard_passed: bool,
    pub doc_lint_passed: bool,
    pub diagram_check_passed: bool,
    pub doctest_passed: bool,
    pub diagnostics: Vec<String>,
}

#[derive(Debug, Clone, Default)]
pub struct StageHealProposalInput {
    pub proposal_id: String,
    pub repository_id: String,
    pub doc_path: String,
    pub summary_claim_rewrite: Option<String>,
    pub prose_note: Option<String>,
    pub evidence_citations: Vec<String>,
    pub mechanical_input: MechanicalEvidenceInput,
    pub has_mechanical_anchors: bool,
    pub llm_config: Option<vox_actor_runtime::llm::LlmConfig>,
    pub section_target: Option<SectionRewriteTarget>,
    pub four_gate_verdict: Option<ExternalFourGateVerdict>,
    pub require_four_gates: bool,
}

impl StageHealProposalInput {
    pub fn new(
        proposal_id: String,
        repository_id: String,
        doc_path: String,
        mechanical_input: MechanicalEvidenceInput,
    ) -> Self {
        Self {
            proposal_id,
            repository_id,
            doc_path,
            mechanical_input,
            has_mechanical_anchors: true,
            ..Default::default()
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct StagedHealProposalOutcome {
    pub proposal_id: String,
    pub mechanical_verification: MechanicalVerificationResult,
    pub rewrite_guard: Option<RewriteGuardReport>,
    pub used_llm: bool,
    pub model_id: Option<String>,
    pub unified_diff: String,
}

fn compact_unified_diff(original: &str, patched: &str, doc_path: &str) -> String {
    let norm_a = original.replace("\r\n", "\n");
    let norm_b = patched.replace("\r\n", "\n");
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
    let mut diff = format!(
        "--- a/{doc_path}\n+++ b/{doc_path}\n@@ -{},{} +{},{} @@\n",
        prefix + 1,
        a.len().saturating_sub(prefix + suffix),
        prefix + 1,
        b.len().saturating_sub(prefix + suffix),
    );
    for l in &a[prefix..a.len() - suffix] {
        diff.push_str(&format!("-{l}\n"));
    }
    for l in &b[prefix..b.len() - suffix] {
        diff.push_str(&format!("+{l}\n"));
    }
    diff
}

fn replace_summary_block(md: &str, new_summary: &str) -> Result<String> {
    let start_tag = "<!-- kb:summary -->";
    let end_tag = "<!-- /kb:summary -->";
    let s = md
        .find(start_tag)
        .ok_or_else(|| anyhow::anyhow!("missing `{start_tag}` in candidate doc"))?;
    let after_start = s + start_tag.len();
    let e_rel = md[after_start..]
        .find(end_tag)
        .ok_or_else(|| anyhow::anyhow!("missing `{end_tag}` in candidate doc"))?;
    let mut out = String::with_capacity(md.len() + new_summary.len());
    out.push_str(&md[..after_start]);
    out.push('\n');
    out.push_str(new_summary.trim());
    out.push('\n');
    out.push_str(&md[after_start + e_rel..]);
    Ok(out)
}

/// Resolve an evidence file path jailed strictly inside `repo_root`, rejecting `..`,
/// backslashes, absolute paths, and symlinks along any path component below `repo_root`.
fn resolve_jailed_repo_file(repo_root: &Path, raw_rel: &str) -> Option<PathBuf> {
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
    let canon_root = std::fs::canonicalize(repo_root).ok()?;
    let mut cur = repo_root.to_path_buf();
    for seg in &normal_segments {
        cur.push(seg);
        let meta = std::fs::symlink_metadata(&cur).ok()?;
        if meta.file_type().is_symlink() {
            return None;
        }
    }
    let canon_file = std::fs::canonicalize(&cur).ok()?;
    if !canon_file.starts_with(&canon_root) || !canon_file.is_file() {
        return None;
    }
    Some(canon_file)
}

/// Extract numeric literals from on-disk line spans identified by `[path:Lstart-Lend]` or `path:Lstart-Lend` citations (`D-05`).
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

/// Replace a 1-based section `line_start..=line_end` in markdown with `replacement_prose` (`D-05`).
fn replace_section_lines(
    original_md: &str,
    line_start: usize,
    line_end: usize,
    replacement_prose: &str,
) -> Result<String> {
    if line_start == 0 || line_end < line_start {
        bail!("invalid section line range {line_start}..={line_end}");
    }
    let norm_orig = original_md.replace("\r\n", "\n");
    let norm_repl = replacement_prose.replace("\r\n", "\n");
    let orig_lines: Vec<&str> = norm_orig.lines().collect();
    if line_start > orig_lines.len() + 1 {
        bail!(
            "line_start {line_start} out of bounds (doc has {} lines)",
            orig_lines.len()
        );
    }
    let prefix = if line_start <= 1 {
        &[]
    } else {
        &orig_lines[..line_start - 1]
    };
    let suffix_start = line_end.min(orig_lines.len());
    let suffix = &orig_lines[suffix_start..];

    let mut out = String::new();
    for line in prefix {
        out.push_str(line);
        out.push('\n');
    }
    out.push_str(norm_repl.trim());
    out.push('\n');
    for line in suffix {
        out.push_str(line);
        out.push('\n');
    }
    Ok(out)
}

/// Detect narrative/mechanical drift, synthesize a minimal grounded candidate patch via
/// `vox_actor_runtime::llm::llm_chat` (with deterministic offline fallback), gate via
/// `verify_page_one_rewrite` + citation checks, and persist into `kb_heal_proposals` (`WIKI-04`).
pub async fn stage_verified_prose_heal_proposal(
    db: &VoxDb,
    repo_root: &Path,
    input: StageHealProposalInput,
) -> Result<StagedHealProposalOutcome> {
    let doc_rel = input.doc_path.trim().replace('\\', "/");
    if !doc_rel.starts_with("docs/") || doc_rel.contains("..") {
        bail!("refusing heal proposal for out-of-scope path `{doc_rel}`");
    }
    let full = repo_root.join(&doc_rel);
    let original_md = vox_bounded_fs::read_utf8_path_capped(&full)
        .with_context(|| format!("read target doc {}", full.display()))?;

    let mechanical_verification =
        verify_doc_mechanically(&input.mechanical_input, input.has_mechanical_anchors);

    let mut used_llm = false;
    let mut model_id = input.llm_config.as_ref().map(|c| c.model.clone());
    let mut llm_candidate_summary: Option<String> = None;

    if let Some(cfg) = input.llm_config {
        let prompt = format!(
            "Update only the factual summary claim for `{doc_rel}` while keeping every number, negation token, and backticked identifier accurate.\nCitations: {:?}\nSuggested note: {}",
            input.evidence_citations,
            input
                .summary_claim_rewrite
                .as_deref()
                .or(input.prose_note.as_deref())
                .unwrap_or("")
        );
        let msgs = vec![vox_actor_runtime::llm::LlmChatMessage {
            role: "user".to_string(),
            content: prompt,
            ..Default::default()
        }];
        let opts = vox_actor_runtime::ActivityOptions::default();
        if let vox_actor_runtime::ActivityResult::Ok(Ok(resp)) =
            vox_actor_runtime::llm::llm_chat(&opts, msgs, cfg).await
            && !resp.content.trim().is_empty()
        {
            used_llm = true;
            llm_candidate_summary = Some(resp.content.trim().to_string());
        } else {
            model_id = Some("deterministic-fallback".to_string());
        }
    }

    if input.require_four_gates {
        if let Some(ref v) = input.four_gate_verdict {
            if !v.passed
                || !v.rewrite_guard_passed
                || !v.doc_lint_passed
                || !v.diagram_check_passed
                || !v.doctest_passed
            {
                bail!(
                    "tier-2 heal blocked by require_four_gates: passed={}, rewrite_guard={}, doc_lint={}, diagram={}, doctest={}, diagnostics={:?}",
                    v.passed,
                    v.rewrite_guard_passed,
                    v.doc_lint_passed,
                    v.diagram_check_passed,
                    v.doctest_passed,
                    v.diagnostics
                );
            }
        } else {
            bail!("tier-2 heal blocked by require_four_gates: missing four_gate_verdict");
        }
    }

    let cited_numbers = extract_cited_numbers_from_evidence(repo_root, &input.evidence_citations);
    let allowed: BTreeSet<String> = input
        .mechanical_input
        .referenced_paths
        .iter()
        .chain(input.mechanical_input.referenced_symbols.iter())
        .chain(input.mechanical_input.resolved_graph_symbols.iter())
        .cloned()
        .collect();

    let mut patched_md = original_md.clone();
    let mut rewrite_guard = None;

    if let Some(ref sec) = input.section_target {
        patched_md = replace_section_lines(
            &original_md,
            sec.line_start,
            sec.line_end,
            &sec.replacement_prose,
        )?;
        let report = verify_section_rewrite(
            &original_md,
            &patched_md,
            sec.line_start,
            sec.line_end,
            &allowed,
            &cited_numbers,
        );
        if !report.passed {
            bail!("tier-2 kb_rewrite_guard rejected section candidate: {report:?}");
        }
        rewrite_guard = Some(report);
    } else if let Some(new_sum) = llm_candidate_summary
        .as_deref()
        .or(input.summary_claim_rewrite.as_deref())
    {
        patched_md = replace_summary_block(&patched_md, new_sum)?;
        let report = verify_page_one_rewrite_with_cited_numbers(
            &original_md,
            &patched_md,
            &allowed,
            &cited_numbers,
        );
        if !report.passed {
            bail!("tier-2 kb_rewrite_guard rejected candidate: {report:?}");
        }
        rewrite_guard = Some(report);
    } else if let Some(ref note) = input.prose_note {
        if !patched_md.ends_with('\n') {
            patched_md.push('\n');
        }
        let citations_str = input.evidence_citations.join(" ");
        patched_md.push_str(&format!(
            "\n- Grounded heal note: {} ({})\n",
            note.trim(),
            citations_str
        ));
    } else {
        bail!(
            "neither `section_target`, `summary_claim_rewrite`, nor `prose_note` provided for prose heal proposal"
        );
    }

    let citation_check =
        verify_citations_mechanically_for_doc(repo_root, Some(&doc_rel), &patched_md);
    if !citation_check.valid {
        bail!(
            "tier-2 heal blocked due to invalid markdown citations: {:?}",
            citation_check.invalid_links
        );
    }

    let unified_diff = compact_unified_diff(&original_md, &patched_md, &doc_rel);
    let original_hash = vox_crypto::hex_encode(&vox_crypto::secure_hash(original_md.as_bytes()));
    let gate_report_json = if let Some(ref v) = input.four_gate_verdict {
        serde_json::json!({
            "mechanical_verification": mechanical_verification,
            "rewrite_guard": rewrite_guard,
            "citation_check": citation_check,
            "rewrite_guard_passed": v.rewrite_guard_passed,
            "doc_lint_passed": v.doc_lint_passed,
            "diagram_check_passed": v.diagram_check_passed,
            "doctest_passed": v.doctest_passed,
            "four_gate_verdict": v,
        })
    } else {
        serde_json::json!({
            "mechanical_verification": mechanical_verification,
            "rewrite_guard": rewrite_guard,
            "citation_check": citation_check,
        })
    };
    let proposal_id = db
        .kb_heal_proposal_upsert(&NewKbHealProposal {
            id: input.proposal_id,
            repository_id: input.repository_id,
            doc_path: doc_rel,
            tier: 2,
            summary: input
                .prose_note
                .unwrap_or_else(|| "Verified Tier-2 semantic prose heal".to_string()),
            unified_diff: unified_diff.clone(),
            original_hash,
            patched_markdown: patched_md,
            evidence_citations: input.evidence_citations,
            gate_report_json,
            model_id: model_id.clone(),
        })
        .await?;

    Ok(StagedHealProposalOutcome {
        proposal_id,
        mechanical_verification,
        rewrite_guard,
        used_llm,
        model_id,
        unified_diff,
    })
}

/// Validate that `doc_rel_path` stays strictly inside `repo_root/docs/` with no traversal,
/// backslashes, absolute/root prefixes, or symlinks along any path component.
pub(crate) fn validate_jailed_docs_path(repo_root: &Path, doc_rel_path: &str) -> Result<PathBuf> {
    let trimmed = doc_rel_path.trim();
    if trimmed.is_empty() || trimmed.contains('\0') || trimmed.contains('\\') {
        bail!("refusing invalid proposal path `{doc_rel_path}`");
    }
    let path = Path::new(trimmed);
    if path.is_absolute() {
        bail!("refusing absolute proposal path `{doc_rel_path}`");
    }
    let mut normal_segments = Vec::new();
    for comp in path.components() {
        match comp {
            std::path::Component::Normal(seg) => normal_segments.push(seg),
            std::path::Component::CurDir => {}
            std::path::Component::ParentDir
            | std::path::Component::RootDir
            | std::path::Component::Prefix(_) => {
                bail!("refusing path traversal/root component in `{doc_rel_path}`");
            }
        }
    }
    if normal_segments.first().and_then(|s| s.to_str()) != Some("docs") || normal_segments.len() < 2
    {
        bail!("refusing out-of-scope proposal path `{doc_rel_path}`");
    }

    let canon_root = std::fs::canonicalize(repo_root)
        .with_context(|| format!("canonicalize repo root {}", repo_root.display()))?;
    let mut cur = repo_root.to_path_buf();
    for seg in &normal_segments {
        cur.push(seg);
        let meta = std::fs::symlink_metadata(&cur)
            .with_context(|| format!("stat doc path component {}", cur.display()))?;
        if meta.file_type().is_symlink() {
            bail!(
                "refusing symlink in doc path `{doc_rel_path}` at {}",
                cur.display()
            );
        }
    }
    let canon_file = std::fs::canonicalize(&cur)
        .with_context(|| format!("canonicalize doc path `{doc_rel_path}`"))?;
    if !canon_file.starts_with(&canon_root) {
        bail!("doc path `{doc_rel_path}` escapes repository root");
    }
    if !canon_file.is_file() {
        bail!("doc path `{doc_rel_path}` is not a regular file");
    }
    Ok(canon_file)
}

/// Apply an approved Tier-2 `kb_heal_proposals` diff on disk and mark status `applied` (`WIKI-04`).
pub async fn apply_staged_heal_proposal(
    db: &VoxDb,
    repo_root: &Path,
    proposal_id: &str,
    reviewed_by: &str,
    review_note: Option<&str>,
) -> Result<PathBuf> {
    let row = db
        .kb_heal_proposal_get(proposal_id)
        .await?
        .with_context(|| format!("kb_heal_proposals row `{proposal_id}` not found"))?;
    if row.status != "approved" {
        bail!(
            "refusing to apply heal proposal `{proposal_id}` with status `{}` (must be `approved`)",
            row.status
        );
    }
    let target = validate_jailed_docs_path(repo_root, &row.doc_path)?;
    let current_text = vox_bounded_fs::read_utf8_path_capped(&target)?;
    let current_hash = vox_crypto::hex_encode(&vox_crypto::secure_hash(current_text.as_bytes()));
    if current_hash != row.original_hash {
        bail!(
            "cannot apply heal proposal `{proposal_id}`: target `{}` diverged on disk (expected {}, found {})",
            row.doc_path,
            row.original_hash,
            current_hash
        );
    }
    std::fs::write(&target, &row.patched_markdown)?;
    match db
        .kb_heal_proposal_update_status(proposal_id, "applied", Some(reviewed_by), review_note)
        .await
    {
        Ok(true) => Ok(target),
        Ok(false) => {
            let _ = std::fs::write(&target, &current_text);
            bail!(
                "cannot apply heal proposal `{proposal_id}`: concurrent status change prevented transition from `approved` to `applied`"
            );
        }
        Err(err) => {
            let _ = std::fs::write(&target, &current_text);
            Err(err.into())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use vox_db::FindingTier;
    use vox_db::NewKbFinding;
    use vox_db::kb_text::{ContentHash, FindingOrigin};

    #[tokio::test]
    async fn promote_finding_and_mempalace_bidirectional_with_gates() {
        let tmp = tempfile::tempdir().unwrap();
        let repo = tmp.path().join("repo");
        let global = tmp.path().join("home/.vox/library");
        std::fs::create_dir_all(repo.join("src")).unwrap();
        std::fs::write(repo.join("src/auth.rs"), "pub fn a() {}\npub fn b() {}\n").unwrap();

        let db = VoxDb::open_memory().await.unwrap();
        let fid = db
            .insert_pending_finding(&NewKbFinding {
                dedupe_key: "k-promo-1".into(),
                tier: FindingTier::Untrusted,
                origin: FindingOrigin::WebSearch,
                title: SanitizedText::new("Auth Token Hygiene"),
                summary: SanitizedText::new("Keep JWT validation fail-closed."),
                quotes: vec![SanitizedText::new("Always verify expiry.")],
                source_url: None,
                fetched_at_ms: 1,
                content_hash: ContentHash::from_blake3_hex(&"a".repeat(64)).unwrap(),
                snapshot_relpath: None,
                provenance: serde_json::json!({}),
            })
            .await
            .unwrap()
            .unwrap();

        // Retracted trust lookup must reject promotion fail-closed.
        assert!(
            promote_finding_to_kb(
                &db,
                &repo,
                &global,
                &fid,
                PromotionTargetScope::RepoLocalWiki,
                "alice",
                &TrustLookup::Retracted,
                &["src/auth.rs#L1-L2".to_string()],
            )
            .await
            .is_err()
        );

        // Out-of-bounds line citation must fail mechanical verification.
        assert!(
            promote_finding_to_kb(
                &db,
                &repo,
                &global,
                &fid,
                PromotionTargetScope::RepoLocalWiki,
                "alice",
                &TrustLookup::Clean,
                &["src/auth.rs#L1-L99".to_string()],
            )
            .await
            .is_err()
        );

        // Valid citation promotes to repo-local docs/wiki/promoted/ and marks DB promoted.
        let outcome = promote_finding_to_kb(
            &db,
            &repo,
            &global,
            &fid,
            PromotionTargetScope::RepoLocalWiki,
            "alice",
            &TrustLookup::Clean,
            &["src/auth.rs#L1-L2".to_string()],
        )
        .await
        .unwrap();
        assert_eq!(outcome.checked_citations, 1);
        assert!(Path::new(&outcome.output_path).is_file());
        let row = db.kb_finding_by_id(&fid).await.unwrap().unwrap();
        assert_eq!(row.status, FindingStatus::Promoted);

        // Bi-directional sync replicates repo note -> ~/.vox/library/promoted/.
        let synced = sync_promoted_note_bidirectional(
            &repo,
            &global,
            &outcome.slug,
            PromotionTargetScope::GlobalLibrary,
        )
        .unwrap();
        assert!(synced.is_file());

        // MemPalace learning promotes directly to global library then syncs to repo wiki.
        let mp = promote_mempalace_learning_to_kb(
            &repo,
            &global,
            "ppr-tip",
            "Use PPR",
            "Personalized PageRank finds 2-hop ADRs.",
            "Details citing [auth](src/auth.rs#L1-L2).",
            &[],
            PromotionTargetScope::GlobalLibrary,
            &TrustLookup::NotApplicable,
        )
        .unwrap();
        assert!(Path::new(&mp.output_path).is_file());
        let back_to_repo = sync_promoted_note_bidirectional(
            &repo,
            &global,
            "ppr-tip",
            PromotionTargetScope::RepoLocalWiki,
        )
        .unwrap();
        assert!(back_to_repo.starts_with(repo.join("docs/wiki/promoted")));

        // When `docs/src/` exists, RepoLocalWiki resolves to `docs/src/openwiki/promoted` without creating `docs/wiki/`.
        let starlight_repo = tmp.path().join("starlight_repo");
        std::fs::create_dir_all(starlight_repo.join("docs/src")).unwrap();
        std::fs::create_dir_all(starlight_repo.join("src")).unwrap();
        std::fs::write(starlight_repo.join("src/auth.rs"), "pub fn a() {}\n").unwrap();
        let sl_out = promote_mempalace_learning_to_kb(
            &starlight_repo,
            &global,
            "sl-tip",
            "Starlight Wiki",
            "Promotes into docs/src/openwiki.",
            "Details citing [auth](src/auth.rs#L1-L1).",
            &[],
            PromotionTargetScope::RepoLocalWiki,
            &TrustLookup::NotApplicable,
        )
        .unwrap();
        assert!(
            Path::new(&sl_out.output_path)
                .starts_with(starlight_repo.join("docs/src/openwiki/promoted"))
        );
        assert!(!starlight_repo.join("docs/wiki").exists());
    }

    #[tokio::test]
    async fn stage_verified_prose_heal_proposal_enforces_rewrite_guard_and_applies() {
        let tmp = tempfile::tempdir().unwrap();
        let repo = tmp.path().join("repo");
        std::fs::create_dir_all(repo.join("docs/wiki")).unwrap();
        std::fs::create_dir_all(repo.join("src")).unwrap();
        std::fs::write(repo.join("src/auth.rs"), "pub fn verify() {}\n").unwrap();

        let orig = "---\ntitle: \"Auth\"\n---\n# Auth\n\n<!-- kb:summary -->\nDo not allow empty 30s tokens when calling `verify`.\n<!-- /kb:summary -->\n\nBody.\n```rust\nfn x() {}\n```\n";
        std::fs::write(repo.join("docs/wiki/interfaces.md"), orig).unwrap();

        let db = VoxDb::open_memory().await.unwrap();
        let mut mech = MechanicalEvidenceInput {
            doc_path: "docs/wiki/interfaces.md".into(),
            ..Default::default()
        };
        mech.referenced_symbols.push("verify".into());
        mech.resolved_graph_symbols.insert("verify".into());

        // Reject candidate that drops "not" or "30"
        let bad = stage_verified_prose_heal_proposal(
            &db,
            &repo,
            StageHealProposalInput {
                proposal_id: "p-bad".into(),
                repository_id: "r1".into(),
                doc_path: "docs/wiki/interfaces.md".into(),
                summary_claim_rewrite: Some("Allow tokens when calling `verify`.".into()),
                prose_note: None,
                evidence_citations: vec!["[src/auth.rs:L1-L1]".into()],
                mechanical_input: mech.clone(),
                has_mechanical_anchors: true,
                llm_config: None,
                section_target: None,
                four_gate_verdict: None,
                require_four_gates: false,
            },
        )
        .await;
        assert!(bad.is_err());

        // Stage valid grounded rewrite and apply 1-click
        let good = stage_verified_prose_heal_proposal(
            &db,
            &repo,
            StageHealProposalInput {
                proposal_id: "p-good".into(),
                repository_id: "r1".into(),
                doc_path: "docs/wiki/interfaces.md".into(),
                summary_claim_rewrite: Some(
                    "Tokens must not expire before 30s and are verified by `verify` [auth](src/auth.rs#L1-L1)."
                        .into(),
                ),
                prose_note: None,
                evidence_citations: vec!["[src/auth.rs:L1-L1]".into()],
                mechanical_input: mech,
                has_mechanical_anchors: true,
                llm_config: None,
                section_target: None,
                four_gate_verdict: None,
                require_four_gates: false,
            },
        )
        .await
        .expect("stage valid");
        assert!(good.rewrite_guard.as_ref().is_some_and(|r| r.passed));

        let unapproved =
            apply_staged_heal_proposal(&db, &repo, &good.proposal_id, "operator", Some("early"))
                .await;
        assert!(
            unapproved.is_err(),
            "pending proposal must not apply before approval"
        );
        assert!(
            db.kb_heal_proposal_update_status(
                &good.proposal_id,
                "approved",
                Some("operator"),
                None,
            )
            .await
            .unwrap()
        );
        let applied_path =
            apply_staged_heal_proposal(&db, &repo, &good.proposal_id, "operator", Some("LGTM"))
                .await
                .expect("apply");
        assert!(
            std::fs::read_to_string(applied_path)
                .unwrap()
                .contains("Tokens must not expire before 30s")
        );
        let row = db
            .kb_heal_proposal_get(&good.proposal_id)
            .await
            .unwrap()
            .unwrap();
        assert_eq!(row.status, "applied");

        // Doc-relative `../` links inside `docs/wiki/*.md` resolve inside repo_root, while escapes fail closed.
        let rel_ok = verify_citations_mechanically_for_doc(
            &repo,
            Some("docs/wiki/interfaces.md"),
            "See [auth](../../src/auth.rs#L1-L1).",
        );
        assert!(
            rel_ok.valid,
            "doc-relative citation should verify: {rel_ok:?}"
        );
        let escape_bad = verify_citations_mechanically_for_doc(
            &repo,
            Some("docs/wiki/interfaces.md"),
            "Escape [bad](../../../../etc/passwd).",
        );
        assert!(
            !escape_bad.valid,
            "path escape outside repo_root must fail closed"
        );
        // Section-scoped heal proposal and four_gate_verdict enforcement tests
        let sec_doc_orig = "# Doc\n\nParagraph 1.\n\nParagraph 2 with 5 items.\n\nParagraph 3.\n";
        std::fs::write(repo.join("docs/wiki/section_test.md"), sec_doc_orig).unwrap();

        // 1. Four-gate verdict failure rejects staging when require_four_gates is true
        let failed_four_gate = ExternalFourGateVerdict {
            passed: false,
            rewrite_guard_passed: true,
            doc_lint_passed: false,
            diagram_check_passed: true,
            doctest_passed: true,
            diagnostics: vec!["doc lint failed".into()],
        };
        let bad_four_gate_res = stage_verified_prose_heal_proposal(
            &db,
            &repo,
            StageHealProposalInput {
                proposal_id: "p-sec-bad-gate".into(),
                repository_id: "r1".into(),
                doc_path: "docs/wiki/section_test.md".into(),
                summary_claim_rewrite: None,
                prose_note: None,
                evidence_citations: vec!["[src/auth.rs:L1-L1]".into()],
                mechanical_input: MechanicalEvidenceInput {
                    doc_path: "docs/wiki/section_test.md".into(),
                    ..Default::default()
                },
                has_mechanical_anchors: false,
                llm_config: None,
                section_target: Some(SectionRewriteTarget {
                    line_start: 5,
                    line_end: 5,
                    replacement_prose: "Paragraph 2 with 5 updated items.".into(),
                }),
                four_gate_verdict: Some(failed_four_gate),
                require_four_gates: true,
            },
        )
        .await;
        assert!(
            bad_four_gate_res.is_err(),
            "failed four_gate_verdict must be rejected"
        );

        // 2. Successful section-scoped proposal with passing four-gate verdict
        let passed_four_gate = ExternalFourGateVerdict {
            passed: true,
            rewrite_guard_passed: true,
            doc_lint_passed: true,
            diagram_check_passed: true,
            doctest_passed: true,
            diagnostics: vec![],
        };
        let good_sec = stage_verified_prose_heal_proposal(
            &db,
            &repo,
            StageHealProposalInput {
                proposal_id: "p-sec-good".into(),
                repository_id: "r1".into(),
                doc_path: "docs/wiki/section_test.md".into(),
                summary_claim_rewrite: None,
                prose_note: None,
                evidence_citations: vec!["[src/auth.rs:L1-L1]".into()],
                mechanical_input: MechanicalEvidenceInput {
                    doc_path: "docs/wiki/section_test.md".into(),
                    ..Default::default()
                },
                has_mechanical_anchors: false,
                llm_config: None,
                section_target: Some(SectionRewriteTarget {
                    line_start: 5,
                    line_end: 5,
                    replacement_prose: "Paragraph 2 with 5 updated items.".into(),
                }),
                four_gate_verdict: Some(passed_four_gate),
                require_four_gates: true,
            },
        )
        .await
        .expect("stage good section");
        assert!(good_sec.rewrite_guard.as_ref().is_some_and(|r| r.passed));

        assert!(
            apply_staged_heal_proposal(&db, &repo, "p-sec-good", "operator", None)
                .await
                .is_err(),
            "pending section proposal must not apply before approval"
        );
        assert!(
            db.kb_heal_proposal_update_status("p-sec-good", "approved", Some("operator"), None)
                .await
                .unwrap()
        );

        // 3. Modifying target file on disk before applying causes hash divergence and refusal
        std::fs::write(repo.join("docs/wiki/section_test.md"), "# Diverged\n").unwrap();
        let apply_diverged =
            apply_staged_heal_proposal(&db, &repo, "p-sec-good", "operator", None).await;
        assert!(
            apply_diverged.is_err(),
            "must refuse to apply if original_hash diverged"
        );

        // Restore original content and apply succeeds
        std::fs::write(repo.join("docs/wiki/section_test.md"), sec_doc_orig).unwrap();
        let apply_ok = apply_staged_heal_proposal(&db, &repo, "p-sec-good", "operator", None).await;
        assert!(apply_ok.is_ok(), "apply should succeed once hash matches");
        let content_after =
            std::fs::read_to_string(repo.join("docs/wiki/section_test.md")).unwrap();
        assert!(content_after.contains("Paragraph 2 with 5 updated items."));
    }

    #[test]
    fn extract_cited_numbers_jails_paths_and_replace_section_normalizes_crlf() {
        let tmp = tempfile::tempdir().unwrap();
        let repo = tmp.path().join("repo");
        let outside = tmp.path().join("outside.rs");
        std::fs::create_dir_all(repo.join("src")).unwrap();
        std::fs::write(&outside, "pub const LEAK: u64 = 77777;\n").unwrap();
        std::fs::write(repo.join("src/ok.rs"), "pub const OK: u64 = 123;\r\n").unwrap();

        let mut cits = vec![
            "[src/ok.rs:L1-L1]".to_string(),
            "[../outside.rs:L1-L1]".to_string(),
            format!("[{}:L1-L1]", outside.display()),
        ];
        #[cfg(unix)]
        {
            let link = repo.join("src/link.rs");
            std::os::unix::fs::symlink(&outside, &link).unwrap();
            cits.push("[src/link.rs:L1-L1]".to_string());
        }
        let nums = extract_cited_numbers_from_evidence(&repo, &cits);
        assert!(nums.contains("123"), "{nums:?}");
        assert!(
            !nums.contains("77777"),
            "must not read escaped paths: {nums:?}"
        );

        let crlf_orig = "# Title\r\n\r\nLine 3 old.\r\n\r\nLine 5 keep.\r\n";
        let patched =
            replace_section_lines(crlf_orig, 3, 3, "Line 3 new.\r\n").expect("replace crlf");
        assert!(!patched.contains('\r'));
        assert_eq!(patched.lines().count(), crlf_orig.lines().count());
        assert!(patched.contains("Line 3 new."));
        assert!(patched.contains("Line 5 keep."));
    }
}
