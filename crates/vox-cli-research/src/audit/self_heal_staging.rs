//! Self-heal candidate synthesis, patch-plan handoff (`CR-15`), and VoxDb staging (`HEAL-02..03`).

use anyhow::{Context, Result, anyhow, bail};
use serde::{Deserialize, Serialize};
use std::path::Path;

use super::docs_cli::DocsAuditArgs;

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

pub(super) fn write_self_heal_patch_plan(
    path: &Path,
    candidates: &[SelfHealStagingCandidate],
) -> Result<usize> {
    let passing: Vec<SelfHealStagingCandidate> = candidates
        .iter()
        .filter(|c| c.candidate.gate_report.passed && c.candidate.doc_path.starts_with("docs/src/"))
        .cloned()
        .collect();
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

pub(super) fn load_self_heal_patch_plan(
    root: &Path,
    path: &Path,
) -> Result<Vec<SelfHealStagingCandidate>> {
    let raw = std::fs::read_to_string(path)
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
    for item in plan.candidates {
        if !item.candidate.gate_report.passed {
            eprintln!(
                "warning: patch plan candidate for `{}` rejected (gate_report.passed=false)",
                item.candidate.doc_path
            );
            continue;
        }
        vox_doc_pipeline::claims::llm_verifier::validate_jailed_doc_path(
            root,
            &item.candidate.doc_path,
        )
        .map_err(|e| {
            anyhow!(
                "patch plan candidate doc_path rejected: `{}`: {e}",
                item.candidate.doc_path
            )
        })?;
        validated.push(item);
    }
    Ok(validated)
}

/// Outcome of staging passing Tier-2 prose heal candidates into `kb_heal_proposals`.
#[derive(Debug, Clone, Default)]
pub struct SelfHealStagingOutcome {
    pub staged_ids: Vec<String>,
    pub errors: Vec<String>,
}

pub(super) fn load_llm_verify_cache_for_heal_plan(
    cache_path: &Path,
) -> Result<Option<vox_doc_pipeline::claims::llm_verifier::LlmVerifyCache>> {
    match std::fs::read_to_string(cache_path) {
        Ok(raw) => {
            let parsed = serde_json::from_str::<
                vox_doc_pipeline::claims::llm_verifier::LlmVerifyCache,
            >(&raw)
            .with_context(|| format!("failed to parse {}", cache_path.display()))?;
            Ok(Some(parsed))
        }
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(e).with_context(|| format!("failed to read {}", cache_path.display())),
    }
}

pub(super) fn finalize_self_heal_staging_result(
    staging_result: Result<SelfHealStagingOutcome>,
) -> Result<SelfHealStagingOutcome> {
    let outcome = staging_result.context("VoxDb self-heal staging failed")?;
    println!(
        "Staged {} verified prose heal proposal(s) into VoxDb ({} error(s)).",
        outcome.staged_ids.len(),
        outcome.errors.len()
    );
    for err in &outcome.errors {
        eprintln!("  stage error: {err}");
    }
    if !outcome.errors.is_empty() {
        bail!(
            "self-heal staging failed with {} error(s): {}",
            outcome.errors.len(),
            outcome.errors.join("; ")
        );
    }
    Ok(outcome)
}

pub(super) fn grounded_backtick_symbols_from_spans(
    prose: &str,
    spans: &[vox_doc_pipeline::claims::llm_verifier::EvidenceSpan],
) -> std::collections::BTreeSet<String> {
    vox_doc_pipeline::claims::llm_verifier::grounded_backtick_symbols_from_spans(prose, spans)
}

/// Stage verified Tier-2 prose heal candidates into `kb_heal_proposals` using real
/// `SectionRewriteTarget` edits, unique `heal:<repo>:<slug>:L<start>-L<end>` IDs, and
/// explicit error reporting (`HEAL-02`, `HEAL-03`).
pub async fn stage_candidates_into_voxdb(
    db: &vox_db::VoxDb,
    root: &Path,
    repository_id: &str,
    candidates: &[SelfHealStagingCandidate],
) -> SelfHealStagingOutcome {
    let mut outcome = SelfHealStagingOutcome::default();
    for item in candidates {
        if !item.candidate.gate_report.passed {
            outcome.errors.push(format!(
                "{}: candidate failed 4-gate check: {}",
                item.candidate.doc_path,
                item.candidate.gate_report.diagnostics.join("; ")
            ));
            continue;
        }
        let Some(edit) = item.candidate.section_edit.as_ref() else {
            outcome.errors.push(format!(
                "{}: candidate missing section_edit",
                item.candidate.doc_path
            ));
            continue;
        };
        let loaded_spans;
        let spans = if !item.evidence_spans.is_empty() {
            &item.evidence_spans[..]
        } else {
            match vox_doc_pipeline::claims::llm_verifier::load_evidence_spans_jailed(
                root,
                &item.candidate.doc_path,
                &item.evidence_citations,
            ) {
                Ok(s) => {
                    loaded_spans = s;
                    &loaded_spans[..]
                }
                Err(e) => {
                    outcome.errors.push(format!(
                        "{}:L{}-L{}: evidence load failed: {e}",
                        item.candidate.doc_path, edit.line_start, edit.line_end
                    ));
                    continue;
                }
            }
        };

        let slug = item.candidate.doc_path.trim_matches('/').replace('/', "-");
        let prop_id = format!(
            "heal:{}:{}:L{}-L{}",
            repository_id, slug, edit.line_start, edit.line_end
        );
        let resolved_graph_symbols =
            grounded_backtick_symbols_from_spans(&edit.replacement_prose, spans);
        let four_gate_verdict = vox_search::promotion::ExternalFourGateVerdict {
            passed: item.candidate.gate_report.passed,
            rewrite_guard_passed: item.candidate.gate_report.rewrite_guard_passed,
            doc_lint_passed: item.candidate.gate_report.doc_lint_passed,
            diagram_check_passed: item.candidate.gate_report.diagram_check_passed,
            doctest_passed: item.candidate.gate_report.doctest_passed,
            diagnostics: item.candidate.gate_report.diagnostics.clone(),
        };
        let input = vox_search::promotion::StageHealProposalInput {
            proposal_id: prop_id.clone(),
            repository_id: repository_id.to_string(),
            doc_path: item.candidate.doc_path.clone(),
            summary_claim_rewrite: None,
            prose_note: Some(item.candidate.summary.clone()),
            evidence_citations: item.evidence_citations.clone(),
            mechanical_input: vox_search::kb_staleness::MechanicalEvidenceInput {
                doc_path: item.candidate.doc_path.clone(),
                resolved_graph_symbols,
                ..Default::default()
            },
            has_mechanical_anchors: true,
            llm_config: None,
            section_target: Some(vox_search::promotion::SectionRewriteTarget {
                line_start: edit.line_start,
                line_end: edit.line_end,
                replacement_prose: edit.replacement_prose.clone(),
            }),
            four_gate_verdict: Some(four_gate_verdict),
            require_four_gates: true,
        };
        match vox_search::promotion::stage_verified_prose_heal_proposal(db, root, input).await {
            Ok(_) => outcome.staged_ids.push(prop_id),
            Err(e) => outcome
                .errors
                .push(format!("{prop_id}: staging failed: {e:#}")),
        }
    }
    outcome
}

pub(super) fn collect_self_heal_candidates(
    root: &Path,
    args: &DocsAuditArgs,
) -> Result<Vec<SelfHealStagingCandidate>> {
    let mut candidates_to_stage = Vec::new();
    // Synthesize and 4-gate-verify section/paragraph diffs from Drifted NLI cache entries
    let cache_path = root.join("contracts/reports/docs-freshness/llm-verify-cache.v1.json");
    let rewriter = crate::audit_claim_judge::LlmSectionProseRewriter::from_default_model();
    let judge = crate::audit_claim_judge::LlmEntailmentJudge::from_default_model();

    if let Some(cache) = load_llm_verify_cache_for_heal_plan(&cache_path)? {
        for verdict in cache.entries.values() {
            if verdict.verdict != vox_doc_pipeline::claims::llm_verifier::ClaimVerdictKind::Drifted
                || verdict.evidence_citations.is_empty()
            {
                continue;
            }
            if let Err(e) = vox_doc_pipeline::claims::llm_verifier::validate_jailed_doc_path(
                root,
                &verdict.doc_path,
            ) {
                eprintln!(
                    "warning: {}:L{}: doc path rejected: {e}",
                    verdict.doc_path, verdict.line
                );
                continue;
            }
            let spans = match vox_doc_pipeline::claims::llm_verifier::load_evidence_spans_jailed(
                root,
                &verdict.doc_path,
                &verdict.evidence_citations,
            ) {
                Ok(s) => s,
                Err(e) => {
                    eprintln!(
                        "warning: {}:L{}: evidence load failed: {e}",
                        verdict.doc_path, verdict.line
                    );
                    continue;
                }
            };
            match vox_doc_pipeline::pipeline::openwiki_heal::synthesize_section_scoped_prose_heal(
                root,
                &verdict.doc_path,
                verdict.line,
                &verdict.evidence_citations,
                &spans,
                &rewriter,
                Some(&judge),
            ) {
                Ok(cand) => candidates_to_stage.push(SelfHealStagingCandidate {
                    candidate: cand,
                    evidence_citations: verdict.evidence_citations.clone(),
                    evidence_spans: spans,
                }),
                Err(e) => {
                    eprintln!(
                        "warning: {}:L{}: section prose heal skipped: {e}",
                        verdict.doc_path, verdict.line
                    );
                }
            }
        }
    }

    // Also plan retired symbol fixes that are autofix eligible, preserving exact :Lstart-Lend citations
    let registry = vox_doc_pipeline::claims::GroundTruthRegistry::load(root)?;
    if let Ok(pages) = vox_doc_pipeline::claims::scan_corpus(root, args.paths.as_deref()) {
        let mut checked_docs = std::collections::BTreeSet::new();
        for m in pages {
            if checked_docs.insert(m.extracted.source_file.clone()) {
                if let Err(e) = vox_doc_pipeline::claims::llm_verifier::validate_jailed_doc_path(
                    root,
                    &m.extracted.source_file,
                ) {
                    eprintln!(
                        "warning: {}: doc path rejected: {e}",
                        m.extracted.source_file
                    );
                    continue;
                }
                match vox_doc_pipeline::pipeline::openwiki_heal::plan_retired_symbol_fixes(
                    root,
                    &registry,
                    &m.extracted.source_file,
                ) {
                    Ok(fixes) => {
                        for fix in fixes {
                            let citations = fix.evidence_citations.clone();
                            match vox_doc_pipeline::claims::llm_verifier::load_evidence_spans_jailed(
                                root,
                                &fix.doc_path,
                                &citations,
                            ) {
                                Ok(spans) => candidates_to_stage.push(SelfHealStagingCandidate {
                                    candidate: fix,
                                    evidence_citations: citations,
                                    evidence_spans: spans,
                                }),
                                Err(e) => {
                                    eprintln!(
                                        "warning: {}: retired-symbol evidence load failed: {e}",
                                        fix.doc_path
                                    );
                                }
                            }
                        }
                    }
                    Err(e) => {
                        eprintln!(
                            "warning: {}: plan_retired_symbol_fixes failed: {e}",
                            m.extracted.source_file
                        );
                    }
                }
            }
        }
    }

    Ok(candidates_to_stage)
}

#[cfg(test)]
mod tests {
    use super::*;
    use vox_doc_pipeline::claims::llm_verifier::{
        ClaimEntailmentJudge, ClaimVerdictKind, DocClaimCandidate, EvidenceSpan, JudgeOutput,
        load_evidence_spans_jailed,
    };
    use vox_doc_pipeline::pipeline::openwiki_heal::{
        ProseSectionSlice, SectionProseRewriter, plan_retired_symbol_fixes,
        synthesize_section_scoped_prose_heal,
    };

    #[tokio::test]
    async fn stage_candidates_into_voxdb_uses_section_targets_preserves_retired_line_citations_and_surfaces_errors()
     {
        struct FixedRewriter;
        impl SectionProseRewriter for FixedRewriter {
            fn rewrite_section(
                &self,
                _: &str,
                _: &ProseSectionSlice,
                _: &[String],
                _: &[EvidenceSpan],
            ) -> Option<String> {
                Some("Pipeline timeout is 45 seconds.".to_string())
            }
        }
        struct FixedJudge;
        impl ClaimEntailmentJudge for FixedJudge {
            fn judge(&self, _: &DocClaimCandidate, _: &[EvidenceSpan]) -> Option<JudgeOutput> {
                Some(JudgeOutput {
                    verdict: ClaimVerdictKind::Verified,
                    rationale: "matches 45".to_string(),
                    estimated_tokens: 10,
                })
            }
        }

        let tmp = tempfile::tempdir().expect("tempdir");
        let root = tmp.path();
        std::fs::create_dir_all(root.join("crates/vox-package")).unwrap();
        std::fs::write(
            root.join("crates/vox-package/Cargo.toml"),
            "[package]\nname = \"vox-package\"\nversion = \"0.1.0\"\n",
        )
        .unwrap();
        std::fs::create_dir_all(root.join("src")).unwrap();
        std::fs::write(
            root.join("src/lib.rs"),
            "pub const TIMEOUT_SECS: u64 = 45;\n",
        )
        .unwrap();
        std::fs::create_dir_all(root.join("docs/src")).unwrap();
        let guide_md = "---\ntitle: \"Guide\"\nstatus: \"current\"\n---\n\n# Guide\n\nBuild with `vox-pm` for packaging.\n\nPipeline timeout is 30 seconds.\n";
        std::fs::write(root.join("docs/src/guide.md"), guide_md).unwrap();

        let registry = vox_doc_pipeline::claims::GroundTruthRegistry::load(root).expect("registry");
        let fixes =
            plan_retired_symbol_fixes(root, &registry, "docs/src/guide.md").expect("plan fixes");
        assert_eq!(fixes.len(), 1, "expected 1 retired fix: {fixes:?}");
        let retired_fix = fixes.into_iter().next().unwrap();
        assert!(
            retired_fix
                .evidence_citations
                .iter()
                .all(|c| c.contains(":L")),
            "retired fix must carry :Lstart-Lend citation: {:?}",
            retired_fix.evidence_citations
        );
        assert!(
            retired_fix.gate_report.passed,
            "retired fix must pass 4 gates: {:?}",
            retired_fix.gate_report
        );
        let retired_spans = load_evidence_spans_jailed(
            root,
            &retired_fix.doc_path,
            &retired_fix.evidence_citations,
        )
        .expect("retired spans");

        let drifted_citations = vec!["[src/lib.rs:L1-L1]".to_string()];
        let drifted_spans =
            load_evidence_spans_jailed(root, "docs/src/guide.md", &drifted_citations)
                .expect("drifted spans");
        let drifted_cand = synthesize_section_scoped_prose_heal(
            root,
            "docs/src/guide.md",
            10,
            &drifted_citations,
            &drifted_spans,
            &FixedRewriter,
            Some(&FixedJudge),
        )
        .expect("drifted cand");
        assert!(drifted_cand.gate_report.passed);

        let mut broken_cand = drifted_cand.clone();
        broken_cand.section_edit = None;

        let bundles = vec![
            SelfHealStagingCandidate {
                evidence_citations: retired_fix.evidence_citations.clone(),
                candidate: retired_fix,
                evidence_spans: retired_spans,
            },
            SelfHealStagingCandidate {
                evidence_citations: drifted_citations,
                candidate: drifted_cand,
                evidence_spans: drifted_spans,
            },
            SelfHealStagingCandidate {
                evidence_citations: vec!["[src/lib.rs:L1-L1]".to_string()],
                candidate: broken_cand,
                evidence_spans: vec![],
            },
        ];

        let db = vox_db::VoxDb::open_memory().await.expect("mem db");
        let outcome = stage_candidates_into_voxdb(&db, root, "repo-test", &bundles).await;
        assert_eq!(
            outcome.staged_ids.len(),
            2,
            "staged={:?} errors={:?}",
            outcome.staged_ids,
            outcome.errors
        );
        assert_eq!(outcome.errors.len(), 1, "expected 1 surfaced error");
        assert!(
            outcome
                .staged_ids
                .contains(&"heal:repo-test:docs-src-guide.md:L8-L8".to_string()),
            "ids={:?}",
            outcome.staged_ids
        );
        assert!(
            outcome
                .staged_ids
                .contains(&"heal:repo-test:docs-src-guide.md:L10-L10".to_string()),
            "ids={:?}",
            outcome.staged_ids
        );

        let rows = db
            .kb_heal_proposals_list(Some("repo-test"), Some("pending"), 20)
            .await
            .expect("list");
        assert_eq!(rows.len(), 2);
        for row in &rows {
            assert!(
                !row.patched_markdown.contains("- Grounded heal note:"),
                "staged row must not append footer note: {}",
                row.patched_markdown
            );
        }
        let retired_row = rows
            .iter()
            .find(|r| r.id == "heal:repo-test:docs-src-guide.md:L8-L8")
            .expect("retired row");
        assert!(
            retired_row
                .patched_markdown
                .contains("Build with `vox-package` for packaging.")
        );
        assert!(
            retired_row
                .evidence_citations
                .iter()
                .all(|c| c.contains(":L"))
                && !retired_row.evidence_citations.is_empty()
        );
        let drifted_row = rows
            .iter()
            .find(|r| r.id == "heal:repo-test:docs-src-guide.md:L10-L10")
            .expect("drifted row");
        assert!(
            drifted_row
                .patched_markdown
                .contains("Pipeline timeout is 45 seconds.")
        );
    }

    #[test]
    fn self_heal_patch_plan_round_trips_and_rejects_bad_schema_or_jailed_escape() {
        use crate::audit::{
            SELF_HEAL_PATCH_PLAN_SCHEMA_VERSION, SelfHealPatchPlanFile, SelfHealStagingCandidate,
            load_self_heal_patch_plan, write_self_heal_patch_plan,
        };
        let dir = tempfile::tempdir().expect("tempdir");
        let root = dir.path();
        std::fs::create_dir_all(root.join("docs/src/guide")).expect("mkdir docs/src/guide");
        std::fs::write(root.join("docs/src/guide/a.md"), "hello\n").expect("write a.md");

        let valid = SelfHealStagingCandidate {
            candidate: vox_doc_pipeline::pipeline::openwiki_heal::Tier2ProseHealCandidate {
                doc_path: "docs/src/guide/a.md".into(),
                summary: "test heal".into(),
                unified_diff: "--- a\n+++ b\n".into(),
                original_hash: "abc123".into(),
                patched_markdown: "world\n".into(),
                evidence_citations: vec!["crates/foo/src/lib.rs:L1-L1".into()],
                gate_report: vox_doc_pipeline::pipeline::openwiki_heal::Tier2GateReport {
                    passed: true,
                    rewrite_guard_passed: true,
                    doc_lint_passed: true,
                    diagram_check_passed: true,
                    doctest_passed: true,
                    diagnostics: vec![],
                },
                draft_pr: None,
                section_edit: None,
            },
            evidence_citations: vec!["crates/foo/src/lib.rs:L1-L1".into()],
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
}
