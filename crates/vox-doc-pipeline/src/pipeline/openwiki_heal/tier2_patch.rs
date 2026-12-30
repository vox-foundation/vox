use std::fs;
use std::path::Path;

use crate::claims::hasher::hash_normalized_code;
use crate::claims::self_heal_bot::{BotMetricsLedger, CandidateDocPatch};

use super::tier2_gates::{
    Tier2ProseHealCandidate, render_unified_diff, verify_tier2_candidate_four_gates,
};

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

/// Docs area a page belongs to (`docs/src/reference/foo.md` -> `reference`), used to group many
/// page fixes into one reviewable draft PR. Pages directly under `docs/src/` share `general`.
#[must_use]
pub fn derive_doc_area(doc_rel_path: &str) -> String {
    let norm = doc_rel_path.trim().replace('\\', "/");
    let inner = norm.trim_start_matches("./");
    let inner = inner.strip_prefix("docs/src/").unwrap_or(inner);
    match inner.split_once('/') {
        Some((area, _)) => derive_doc_subsystem(area),
        None => "general".to_string(),
    }
}

#[cfg(test)]
#[test]
fn derive_doc_area_groups_pages_by_top_level_folder() {
    assert_eq!(derive_doc_area("docs/src/how-to/a.md"), "how-to");
    assert_eq!(derive_doc_area("docs/src/how-to/deep/b.mdx"), "how-to");
    assert_eq!(derive_doc_area("docs/src/index.md"), "general");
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

/// Apply a verified heal patch safely under `repo_root/docs/` (jailed, no symlinks).
pub fn apply_heal_patch_to_file(
    repo_root: &Path,
    doc_rel_path: &str,
    patched_markdown: &str,
) -> Result<(), String> {
    let canon_full =
        crate::claims::llm_verifier::validate_jailed_doc_path(repo_root, doc_rel_path)?;
    fs::write(&canon_full, patched_markdown)
        .map_err(|e| format!("failed to write {}: {e}", canon_full.display()))
}

/// Demote a stale/unfixable documentation page to `status: "legacy"` in frontmatter (`WIKI-04`).
pub fn demote_doc_to_legacy(repo_root: &Path, doc_rel_path: &str) -> Result<String, String> {
    demote_doc_to_legacy_with_target(repo_root, doc_rel_path, None)
}

fn format_yaml_superseded_by(target: &str) -> Result<String, String> {
    if target.contains('\n') || target.contains('\r') || target.contains('\0') {
        return Err("superseded_by must not contain control characters".to_string());
    }
    let quoted = serde_json::to_string(target)
        .map_err(|e| format!("failed to escape superseded_by value: {e}"))?;
    Ok(format!("superseded_by: {quoted}"))
}

/// Demote a stale/unfixable documentation page to `status: "legacy"` in frontmatter with an optional
/// `superseded_by` redirection target (`D-03`, `WIKI-04`).
pub fn demote_doc_to_legacy_with_target(
    repo_root: &Path,
    doc_rel_path: &str,
    superseded_by: Option<&str>,
) -> Result<String, String> {
    let canon_full =
        crate::claims::llm_verifier::validate_jailed_doc_path(repo_root, doc_rel_path)?;
    let superseded_line = superseded_by.map(format_yaml_superseded_by).transpose()?;
    let raw = fs::read_to_string(&canon_full)
        .map_err(|e| format!("failed to read {}: {e}", canon_full.display()))?;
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
                if let Some(ref sline) = superseded_line {
                    lines.push(sline.clone());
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
        if !had_superseded && let Some(ref sline) = superseded_line {
            lines.push(sline.clone());
        }
        format!("---\n{}\n---{}", lines.join("\n"), &rest[end + 4..])
    } else if let Some(ref sline) = superseded_line {
        format!("---\nstatus: \"legacy\"\n{sline}\n---\n\n{raw}")
    } else {
        format!("---\nstatus: \"legacy\"\n---\n\n{raw}")
    };
    fs::write(&canon_full, &updated)
        .map_err(|e| format!("failed to write {}: {e}", canon_full.display()))?;
    Ok(updated)
}
