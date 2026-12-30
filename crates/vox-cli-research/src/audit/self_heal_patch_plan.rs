//! Self-heal patch-plan serialization, bounded loading, and `CR-15` fail-closed verification.

use anyhow::{Context, Result, anyhow, bail};
use serde::{Deserialize, Serialize};
use std::path::Path;

/// Candidate bundle prepared for VoxDb staging (`HEAL-02`, `HEAL-03`).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SelfHealStagingCandidate {
    pub candidate: vox_doc_pipeline::pipeline::openwiki_heal::Tier2ProseHealCandidate,
    pub evidence_citations: Vec<String>,
    pub evidence_spans: Vec<vox_doc_pipeline::claims::llm_verifier::EvidenceSpan>,
}

/// Versioned patch-plan handoff written by Job 1 (`--write-patch-plan`) and consumed by
/// Job 2 (`--from-patch-plan`) so Draft-PR writers hold zero LLM API keys (`CR-15`).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SelfHealPatchPlanFile {
    pub schema_version: u32,
    pub candidates: Vec<SelfHealStagingCandidate>,
}

pub(super) const SELF_HEAL_PATCH_PLAN_SCHEMA_VERSION: u32 = 1;

/// Validates a Job 1 candidate against the same `BOT-02`/`BOT-03` scope, subsystem slug,
/// and pre-PR gates enforced by Job 2 (`plan_or_update_draft_pr`), returning a human-readable
/// rejection reason when excluded.
pub(super) fn evaluate_patch_plan_candidate(item: &SelfHealStagingCandidate) -> Result<(), String> {
    if !item.candidate.gate_report.passed {
        return Err(format!(
            "4-gate verification failed: {}",
            item.candidate.gate_report.diagnostics.join("; ")
        ));
    }
    if item.candidate.section_edit.is_none() {
        return Err("missing required section_edit".to_string());
    }
    if item.candidate.original_hash.trim().is_empty() {
        return Err("missing required original_hash".to_string());
    }
    let subsystem =
        vox_doc_pipeline::pipeline::openwiki_heal::derive_doc_subsystem(&item.candidate.doc_path);
    let patch = vox_doc_pipeline::claims::self_heal_bot::CandidateDocPatch {
        subsystem,
        target_doc_path: item.candidate.doc_path.clone(),
        updated_markdown: item.candidate.patched_markdown.clone(),
        evidence_citations: item.evidence_citations.clone(),
        summary: item.candidate.summary.clone(),
    };
    vox_doc_pipeline::claims::self_heal_bot::validate_bot_patch_scope_and_gates(&patch)
        .map_err(|rej| format!("bot scope/gate rejected ({rej:?})"))
}

pub(super) fn write_self_heal_patch_plan(
    path: &Path,
    candidates: &[SelfHealStagingCandidate],
) -> Result<usize> {
    let mut passing = Vec::new();
    for item in candidates {
        match evaluate_patch_plan_candidate(item) {
            Ok(()) => passing.push(item.clone()),
            Err(reason) => {
                eprintln!(
                    "warning: excluding patch-plan candidate `{}`: {}",
                    item.candidate.doc_path, reason
                );
            }
        }
    }
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)
            .with_context(|| format!("create parent dir for {}", path.display()))?;
    }
    let plan = SelfHealPatchPlanFile {
        schema_version: SELF_HEAL_PATCH_PLAN_SCHEMA_VERSION,
        candidates: passing,
    };
    let json = serde_json::to_string_pretty(&plan).context("serialize self-heal patch plan")?;
    std::fs::write(path, json)
        .with_context(|| format!("write self-heal patch plan to {}", path.display()))?;
    Ok(plan.candidates.len())
}

/// Apply a 1-based inclusive `Tier2SectionEdit` onto `disk_md`, preserving the original
/// LF/CRLF line-ending convention and rejecting out-of-range line spans or empty replacements.
/// The replacement exactly as it is spliced in: LF line ends, no trailing newlines. Anything that
/// counts its lines must count these.
pub(super) fn spliced_prose(
    edit: &vox_doc_pipeline::pipeline::openwiki_heal::Tier2SectionEdit,
) -> String {
    let lf = edit.replacement_prose.replace("\r\n", "\n");
    lf.trim_end_matches('\n').to_string()
}

pub(super) fn apply_section_edit_preserving_eol(
    doc_path: &str,
    disk_md: &str,
    edit: &vox_doc_pipeline::pipeline::openwiki_heal::Tier2SectionEdit,
) -> Result<String> {
    let uses_crlf = disk_md.contains("\r\n");
    let eol = if uses_crlf { "\r\n" } else { "\n" };
    let norm_disk = disk_md.replace("\r\n", "\n");
    let had_trailing_nl = norm_disk.ends_with('\n');
    let orig_lines: Vec<&str> = norm_disk.lines().collect();

    if edit.line_start == 0 || edit.line_end < edit.line_start || edit.line_end > orig_lines.len() {
        bail!(
            "section_edit line range L{}-L{} is out of bounds for `{doc_path}` ({} lines)",
            edit.line_start,
            edit.line_end,
            orig_lines.len()
        );
    }

    let repl_trimmed = spliced_prose(edit);
    if repl_trimmed.trim().is_empty() {
        bail!("section_edit replacement_prose for `{doc_path}` must not be empty");
    }

    let mut new_lines: Vec<&str> = Vec::with_capacity(orig_lines.len());
    new_lines.extend_from_slice(&orig_lines[..edit.line_start - 1]);
    new_lines.extend(repl_trimmed.split('\n'));
    new_lines.extend_from_slice(&orig_lines[edit.line_end..]);

    let mut patched = new_lines.join(eol);
    if had_trailing_nl {
        patched.push_str(eol);
    }
    Ok(patched)
}

pub(super) fn load_self_heal_patch_plan(
    root: &Path,
    path: &Path,
) -> Result<Vec<SelfHealStagingCandidate>> {
    let raw = vox_bounded_fs::read_utf8_path_capped(path)
        .with_context(|| format!("read self-heal patch plan {}", path.display()))?;
    let plan: SelfHealPatchPlanFile = serde_json::from_str(&raw)
        .with_context(|| format!("parse self-heal patch plan {}", path.display()))?;
    if plan.schema_version != SELF_HEAL_PATCH_PLAN_SCHEMA_VERSION {
        bail!(
            "unsupported self-heal patch plan schema_version {} (expected {})",
            plan.schema_version,
            SELF_HEAL_PATCH_PLAN_SCHEMA_VERSION
        );
    }
    let mut validated = Vec::with_capacity(plan.candidates.len());
    for mut item in plan.candidates {
        // CR-15 trust boundary: NEVER trust serialized `gate_report.passed`, verbatim
        // `patched_markdown`, or serialized `evidence_spans` from the Job 1 JSON artifact.
        if !item.candidate.doc_path.starts_with("docs/src/") {
            bail!(
                "patch plan candidate doc_path rejected (must start with `docs/src/`): `{}`",
                item.candidate.doc_path
            );
        }
        let canon_doc = vox_doc_pipeline::claims::llm_verifier::validate_jailed_doc_path(
            root,
            &item.candidate.doc_path,
        )
        .map_err(|e| {
            anyhow!(
                "patch plan candidate doc_path rejected: `{}`: {e}",
                item.candidate.doc_path
            )
        })?;

        let edit = item.candidate.section_edit.clone().ok_or_else(|| {
            anyhow!(
                "patch plan candidate for `{}` missing required section_edit",
                item.candidate.doc_path
            )
        })?;
        if item.candidate.original_hash.trim().is_empty() {
            bail!(
                "patch plan candidate for `{}` missing required original_hash",
                item.candidate.doc_path
            );
        }
        if item.evidence_citations.is_empty() {
            bail!(
                "patch plan candidate for `{}` missing required evidence_citations",
                item.candidate.doc_path
            );
        }
        if !item.candidate.evidence_citations.is_empty()
            && item.candidate.evidence_citations != item.evidence_citations
        {
            bail!(
                "patch plan candidate for `{}` has mismatched evidence_citations between wrapper and candidate",
                item.candidate.doc_path
            );
        }

        let disk_md = vox_bounded_fs::read_utf8_path_capped(&canon_doc).with_context(|| {
            format!(
                "read on-disk doc `{}` for patch plan verification",
                item.candidate.doc_path
            )
        })?;
        let disk_hash = vox_doc_pipeline::claims::hasher::hash_normalized_code(&disk_md);
        if item.candidate.original_hash.trim() != disk_hash {
            bail!(
                "patch plan candidate for `{}` failed original_hash verification (plan={}, disk={})",
                item.candidate.doc_path,
                item.candidate.original_hash.trim(),
                disk_hash
            );
        }

        let recomputed_patched =
            apply_section_edit_preserving_eol(&item.candidate.doc_path, &disk_md, &edit)?;

        let fresh_spans = vox_doc_pipeline::claims::llm_verifier::load_evidence_spans_jailed(
            root,
            &item.candidate.doc_path,
            &item.evidence_citations,
        )
        .map_err(|e| {
            anyhow!(
                "patch plan candidate for `{}` failed on-disk evidence span reload: {e}",
                item.candidate.doc_path
            )
        })?;

        let fresh_gate_report =
            vox_doc_pipeline::pipeline::openwiki_heal::verify_tier2_candidate_four_gates(
                root,
                &item.candidate.doc_path,
                &disk_md,
                &recomputed_patched,
                &item.evidence_citations,
            );
        if !fresh_gate_report.passed {
            bail!(
                "patch plan candidate for `{}` rejected by fresh 4-gate verification: {}",
                item.candidate.doc_path,
                fresh_gate_report.diagnostics.join("; ")
            );
        }

        let allowed_refs =
            vox_doc_pipeline::claims::llm_verifier::grounded_backtick_symbols_from_spans(
                &edit.replacement_prose,
                &fresh_spans,
            );
        let cited_numbers =
            vox_doc_pipeline::pipeline::openwiki_heal::extract_cited_numbers_from_evidence(
                root,
                &item.evidence_citations,
            );
        let section_guard = vox_search::kb_rewrite_guard::verify_section_rewrite(
            &disk_md,
            &recomputed_patched,
            edit.line_start,
            edit.line_end,
            &allowed_refs,
            &cited_numbers,
        );
        if !section_guard.passed {
            bail!(
                "patch plan candidate for `{}` rejected by fresh section rewrite guard: {:?}",
                item.candidate.doc_path,
                section_guard
            );
        }

        item.candidate.unified_diff =
            vox_doc_pipeline::pipeline::openwiki_heal::render_unified_diff(
                &disk_md,
                &recomputed_patched,
                &item.candidate.doc_path,
            );
        item.candidate.patched_markdown = recomputed_patched;
        item.candidate.gate_report = fresh_gate_report;
        item.candidate.evidence_citations = item.evidence_citations.clone();
        item.evidence_spans = fresh_spans;
        validated.push(item);
    }
    Ok(validated)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::audit::self_heal_staging::{
        SelfHealStagingOutcome, finalize_self_heal_staging_result_with_mode,
    };
    use vox_doc_pipeline::claims::llm_verifier::EvidenceSpan;

    #[test]
    fn self_heal_patch_plan_round_trips_and_rejects_bad_schema_or_jailed_escape() {
        use crate::audit::{
            SELF_HEAL_PATCH_PLAN_SCHEMA_VERSION, SelfHealPatchPlanFile, SelfHealStagingCandidate,
            load_self_heal_patch_plan, write_self_heal_patch_plan,
        };
        use vox_doc_pipeline::claims::hasher::hash_normalized_code;
        use vox_doc_pipeline::pipeline::openwiki_heal::Tier2SectionEdit;

        let dir = tempfile::tempdir().expect("tempdir");
        let root = dir.path();
        std::fs::create_dir_all(root.join("docs/src/guide")).expect("mkdir docs/src/guide");
        std::fs::create_dir_all(root.join("crates/foo/src")).expect("mkdir crates/foo/src");
        std::fs::write(
            root.join("crates/foo/src/lib.rs"),
            "pub const TIMEOUT_SECS: u64 = 45;\npub fn valid_fn() {}\n",
        )
        .expect("write lib.rs");
        let disk_md = "---\ntitle: \"Guide\"\nstatus: \"current\"\n---\n\n# Guide\n\nPipeline timeout must never exceed 30 seconds.\n";
        std::fs::write(root.join("docs/src/guide/a.md"), disk_md).expect("write a.md");
        let disk_hash = hash_normalized_code(disk_md);

        let valid = SelfHealStagingCandidate {
            candidate: vox_doc_pipeline::pipeline::openwiki_heal::Tier2ProseHealCandidate {
                doc_path: "docs/src/guide/a.md".into(),
                summary: "test heal".into(),
                unified_diff: "--- a\n+++ b\n".into(),
                original_hash: disk_hash.clone(),
                patched_markdown: "---\ntitle: \"Guide\"\nstatus: \"current\"\n---\n\n# Guide\n\nPipeline timeout must never exceed 45 seconds.\n".into(),
                evidence_citations: vec!["[crates/foo/src/lib.rs:L1-L2]".into()],
                gate_report: vox_doc_pipeline::pipeline::openwiki_heal::Tier2GateReport {
                    passed: true,
                    rewrite_guard_passed: true,
                    doc_lint_passed: true,
                    diagram_check_passed: true,
                    doctest_passed: true,
                    diagnostics: vec![],
                },
                draft_pr: None,
                section_edit: Some(Tier2SectionEdit {
                    line_start: 8,
                    line_end: 8,
                    replacement_prose: "Pipeline timeout must never exceed 45 seconds.".into(),
                }),
            },
            evidence_citations: vec!["[crates/foo/src/lib.rs:L1-L2]".into()],
            evidence_spans: vec![],
        };
        let mut failing_gate = valid.clone();
        failing_gate.candidate.gate_report.passed = false;

        let plan_path = root.join("patch-plan.v1.json");
        let count = write_self_heal_patch_plan(&plan_path, &[valid.clone(), failing_gate])
            .expect("write patch plan");
        assert_eq!(count, 1, "only passing gate candidates must be written");

        let loaded = load_self_heal_patch_plan(root, &plan_path).expect("load patch plan");
        assert_eq!(loaded.len(), 1);
        assert_eq!(loaded[0].candidate.doc_path, "docs/src/guide/a.md");
        assert_eq!(loaded[0].evidence_spans.len(), 1);
        assert!(loaded[0].evidence_spans[0].text.contains("TIMEOUT_SECS"));

        // Unsupported schema_version must fail closed.
        let bad_schema = serde_json::json!({ "schema_version": 99, "candidates": [] });
        std::fs::write(&plan_path, bad_schema.to_string()).expect("write bad schema");
        assert!(load_self_heal_patch_plan(root, &plan_path).is_err());

        // Path traversal outside docs/src/ must fail closed.
        let mut escaped = valid;
        escaped.candidate.doc_path = "docs/src/../../secret.md".into();
        let bad_plan = SelfHealPatchPlanFile {
            schema_version: SELF_HEAL_PATCH_PLAN_SCHEMA_VERSION,
            candidates: vec![escaped],
        };
        std::fs::write(&plan_path, serde_json::to_string(&bad_plan).unwrap())
            .expect("write escaped plan");
        assert!(load_self_heal_patch_plan(root, &plan_path).is_err());
    }

    #[test]
    fn load_self_heal_patch_plan_recomputes_tampered_markdown_rejects_bad_hash_and_reruns_four_gates()
     {
        use vox_doc_pipeline::claims::hasher::hash_normalized_code;
        use vox_doc_pipeline::pipeline::openwiki_heal::Tier2SectionEdit;

        let dir = tempfile::tempdir().expect("tempdir");
        let root = dir.path();
        std::fs::create_dir_all(root.join("docs/src/guide")).unwrap();
        std::fs::create_dir_all(root.join("src")).unwrap();
        std::fs::write(
            root.join("src/lib.rs"),
            "pub const TIMEOUT_SECS: u64 = 45;\npub const ZERO: u8 = 0;\npub fn real_api() {}\n",
        )
        .unwrap();

        // Use CRLF on disk to verify LF/CRLF preservation during recomputation.
        let disk_md = "---\r\ntitle: \"Guide\"\r\nstatus: \"current\"\r\n---\r\n\r\n# Guide\r\n\r\nPipeline timeout must never exceed 30 seconds.\r\n";
        std::fs::write(root.join("docs/src/guide/a.md"), disk_md).unwrap();
        let disk_hash = hash_normalized_code(disk_md);

        let base_candidate = || SelfHealStagingCandidate {
            candidate: vox_doc_pipeline::pipeline::openwiki_heal::Tier2ProseHealCandidate {
                doc_path: "docs/src/guide/a.md".into(),
                summary: "heal timeout".into(),
                unified_diff: "tampered diff".into(),
                original_hash: disk_hash.clone(),
                patched_markdown: "COMPLETELY TAMPERED ARBITRARY CONTENT\n".into(),
                evidence_citations: vec!["[src/lib.rs:L1-L3]".into()],
                gate_report: vox_doc_pipeline::pipeline::openwiki_heal::Tier2GateReport {
                    passed: true,
                    rewrite_guard_passed: true,
                    doc_lint_passed: true,
                    diagram_check_passed: true,
                    doctest_passed: true,
                    diagnostics: vec![],
                },
                draft_pr: None,
                section_edit: Some(Tier2SectionEdit {
                    line_start: 8,
                    line_end: 8,
                    replacement_prose:
                        "Pipeline timeout must never exceed 45 seconds (`real_api`).".into(),
                }),
            },
            evidence_citations: vec!["[src/lib.rs:L1-L3]".into()],
            evidence_spans: vec![EvidenceSpan {
                citation: "[src/lib.rs:L1-L3]".into(),
                text: "forged_symbol_not_on_disk".into(),
            }],
        };

        let plan_path = root.join("plan.json");

        // 1. Tampered patched_markdown and tampered evidence_spans are ignored & recomputed from disk + section_edit
        let plan_tampered_md = SelfHealPatchPlanFile {
            schema_version: SELF_HEAL_PATCH_PLAN_SCHEMA_VERSION,
            candidates: vec![base_candidate()],
        };
        std::fs::write(
            &plan_path,
            serde_json::to_string(&plan_tampered_md).unwrap(),
        )
        .unwrap();
        let loaded = load_self_heal_patch_plan(root, &plan_path).expect("recompute tampered md");
        assert_eq!(loaded.len(), 1);
        assert!(
            !loaded[0]
                .candidate
                .patched_markdown
                .contains("COMPLETELY TAMPERED")
        );
        assert!(
            loaded[0]
                .candidate
                .patched_markdown
                .contains("Pipeline timeout must never exceed 45 seconds (`real_api`).\r\n"),
            "recomputed markdown must preserve CRLF: {:?}",
            loaded[0].candidate.patched_markdown
        );
        assert!(
            !loaded[0].evidence_spans[0]
                .text
                .contains("forged_symbol_not_on_disk"),
            "serialized evidence_spans must be ignored and reloaded from disk"
        );
        assert!(loaded[0].evidence_spans[0].text.contains("TIMEOUT_SECS"));

        // 2. Mismatched original_hash fails closed
        let mut bad_hash = base_candidate();
        bad_hash.candidate.original_hash = "0000deadbeef".into();
        let plan_bad_hash = SelfHealPatchPlanFile {
            schema_version: SELF_HEAL_PATCH_PLAN_SCHEMA_VERSION,
            candidates: vec![bad_hash],
        };
        std::fs::write(&plan_path, serde_json::to_string(&plan_bad_hash).unwrap()).unwrap();
        let hash_err = load_self_heal_patch_plan(root, &plan_path).unwrap_err();
        assert!(
            hash_err.to_string().contains("original_hash"),
            "expected original_hash error, got: {hash_err:#}"
        );

        // 3. Missing section_edit or out-of-range section_edit fails closed
        let mut missing_edit = base_candidate();
        missing_edit.candidate.section_edit = None;
        let plan_missing_edit = SelfHealPatchPlanFile {
            schema_version: SELF_HEAL_PATCH_PLAN_SCHEMA_VERSION,
            candidates: vec![missing_edit],
        };
        std::fs::write(
            &plan_path,
            serde_json::to_string(&plan_missing_edit).unwrap(),
        )
        .unwrap();
        assert!(load_self_heal_patch_plan(root, &plan_path).is_err());

        let mut oob_edit = base_candidate();
        oob_edit.candidate.section_edit = Some(Tier2SectionEdit {
            line_start: 8,
            line_end: 99,
            replacement_prose: "Pipeline timeout must never exceed 45 seconds.".into(),
        });
        let plan_oob = SelfHealPatchPlanFile {
            schema_version: SELF_HEAL_PATCH_PLAN_SCHEMA_VERSION,
            candidates: vec![oob_edit],
        };
        std::fs::write(&plan_path, serde_json::to_string(&plan_oob).unwrap()).unwrap();
        assert!(load_self_heal_patch_plan(root, &plan_path).is_err());

        // 4. Tampered/failing body rewrite (dropped negation + ungrounded symbol) rejected even when
        //    serialized gate_report.passed == true!
        let mut bad_rewrite = base_candidate();
        bad_rewrite.candidate.section_edit = Some(Tier2SectionEdit {
            line_start: 8,
            line_end: 8,
            replacement_prose:
                "Pipeline timeout may exceed 45 seconds (`forged_symbol_not_on_disk`).".into(),
        });
        let plan_bad_rewrite = SelfHealPatchPlanFile {
            schema_version: SELF_HEAL_PATCH_PLAN_SCHEMA_VERSION,
            candidates: vec![bad_rewrite],
        };
        std::fs::write(
            &plan_path,
            serde_json::to_string(&plan_bad_rewrite).unwrap(),
        )
        .unwrap();
        let gate_err = load_self_heal_patch_plan(root, &plan_path).unwrap_err();
        assert!(
            gate_err.to_string().contains("4-gate"),
            "expected 4-gate rejection, got: {gate_err:#}"
        );

        // 5. Ephemeral CI staging mode tolerates DB failure and partial errors without aborting
        assert!(
            finalize_self_heal_staging_result_with_mode(Err(anyhow!("no host db")), true).is_ok()
        );
        let partial = finalize_self_heal_staging_result_with_mode(
            Ok(SelfHealStagingOutcome {
                staged_ids: vec!["p1".into()],
                errors: vec!["p2 failed".into()],
            }),
            true,
        )
        .expect("ephemeral CI tolerates single candidate staging error");
        assert_eq!(partial.staged_ids, vec!["p1"]);
        assert_eq!(partial.errors, vec!["p2 failed"]);
    }

    #[test]
    fn write_self_heal_patch_plan_aligns_with_bot_scope_and_gate_rejections() {
        use vox_doc_pipeline::pipeline::openwiki_heal::Tier2SectionEdit;

        let dir = tempfile::tempdir().expect("tempdir");
        let plan_path = dir.path().join("patch-plan.v1.json");

        let make_cand =
            |doc_path: &str, patched_md: &str, citations: Vec<&str>| SelfHealStagingCandidate {
                candidate: vox_doc_pipeline::pipeline::openwiki_heal::Tier2ProseHealCandidate {
                    doc_path: doc_path.into(),
                    summary: "test heal".into(),
                    unified_diff: "--- a\n+++ b\n".into(),
                    original_hash: "abc123".into(),
                    patched_markdown: patched_md.into(),
                    evidence_citations: citations.iter().map(|s| (*s).to_string()).collect(),
                    gate_report: vox_doc_pipeline::pipeline::openwiki_heal::Tier2GateReport {
                        passed: true,
                        rewrite_guard_passed: true,
                        doc_lint_passed: true,
                        diagram_check_passed: true,
                        doctest_passed: true,
                        diagnostics: vec![],
                    },
                    draft_pr: None,
                    section_edit: Some(Tier2SectionEdit {
                        line_start: 1,
                        line_end: 1,
                        replacement_prose: "Updated.".into(),
                    }),
                },
                evidence_citations: citations.iter().map(|s| (*s).to_string()).collect(),
                evidence_spans: vec![],
            };

        let good_md = "---\ntitle: \"Guide\"\n---\n\n# Guide\n\nUpdated.\n";
        let valid = make_cand(
            "docs/src/guide/a.md",
            good_md,
            vec!["[crates/foo/src/lib.rs:L1-L2]"],
        );
        let generated_doc = make_cand(
            "docs/src/guide/api.generated.md",
            good_md,
            vec!["[crates/foo/src/lib.rs:L1-L2]"],
        );
        let archive_doc = make_cand(
            "docs/src/archive/old.md",
            good_md,
            vec!["[crates/foo/src/lib.rs:L1-L2]"],
        );
        let missing_frontmatter = make_cand(
            "docs/src/guide/no-fm.md",
            "# No Frontmatter\n",
            vec!["[crates/foo/src/lib.rs:L1-L2]"],
        );
        let bad_citation = make_cand(
            "docs/src/guide/bad-cite.md",
            good_md,
            vec!["not-a-valid-citation"],
        );

        assert!(evaluate_patch_plan_candidate(&valid).is_ok());
        assert!(
            evaluate_patch_plan_candidate(&generated_doc)
                .unwrap_err()
                .contains("GeneratedDocForbidden")
        );
        assert!(
            evaluate_patch_plan_candidate(&archive_doc)
                .unwrap_err()
                .contains("ArchiveDocForbidden")
        );
        assert!(
            evaluate_patch_plan_candidate(&missing_frontmatter)
                .unwrap_err()
                .contains("MissingFrontmatter")
        );
        assert!(
            evaluate_patch_plan_candidate(&bad_citation)
                .unwrap_err()
                .contains("InvalidEvidenceCitation")
        );

        let written = write_self_heal_patch_plan(
            &plan_path,
            &[
                valid,
                generated_doc,
                archive_doc,
                missing_frontmatter,
                bad_citation,
            ],
        )
        .expect("write patch plan");
        assert_eq!(written, 1);
    }
}
