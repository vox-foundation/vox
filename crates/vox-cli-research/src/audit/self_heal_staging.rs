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
        .filter(|c| {
            c.candidate.gate_report.passed
                && c.candidate.doc_path.starts_with("docs/src/")
                && c.candidate.section_edit.is_some()
                && !c.candidate.original_hash.trim().is_empty()
                && !c.evidence_citations.is_empty()
        })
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

/// Apply a 1-based inclusive `Tier2SectionEdit` onto `disk_md`, preserving the original
/// LF/CRLF line-ending convention and rejecting out-of-range line spans or empty replacements.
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

    let norm_repl = edit.replacement_prose.replace("\r\n", "\n");
    let repl_trimmed = norm_repl.trim_end_matches('\n');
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
            grounded_backtick_symbols_from_spans(&edit.replacement_prose, &fresh_spans);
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

/// Outcome of staging passing Tier-2 prose heal candidates into `kb_heal_proposals`.
#[derive(Debug, Clone, Default)]
pub struct SelfHealStagingOutcome {
    pub staged_ids: Vec<String>,
    pub errors: Vec<String>,
}

pub(super) fn load_llm_verify_cache_for_heal_plan(
    cache_path: &Path,
) -> Result<Option<vox_doc_pipeline::claims::llm_verifier::LlmVerifyCache>> {
    if !cache_path.exists() {
        return Ok(None);
    }
    let parsed = vox_doc_pipeline::claims::llm_verifier::LlmVerifyCache::load_bounded(cache_path)?;
    Ok(Some(parsed))
}

/// Verify that a cached `Drifted` verdict still matches an exact live `HEAD` claim candidate
/// (same line and composite cache key) and that every cached evidence citation is present in
/// live `HEAD` deterministic resolution (`BLAST-03`).
pub(super) fn match_live_head_drifted_claim(
    root: &Path,
    registry: &vox_doc_pipeline::claims::GroundTruthRegistry,
    cache_key: &str,
    verdict: &vox_doc_pipeline::claims::llm_verifier::DocClaimVerdict,
    live_claims: &[vox_doc_pipeline::claims::llm_verifier::DocClaimCandidate],
) -> std::result::Result<vox_doc_pipeline::claims::llm_verifier::DocClaimCandidate, String> {
    if verdict.verdict != vox_doc_pipeline::claims::llm_verifier::ClaimVerdictKind::Drifted {
        return Err(format!("verdict is {:?}, not Drifted", verdict.verdict));
    }
    if verdict.evidence_citations.is_empty() {
        return Err("verdict has empty evidence_citations".to_string());
    }
    let live_claim = live_claims
        .iter()
        .find(|c| {
            c.line == verdict.line
                && vox_doc_pipeline::claims::llm_verifier::LlmVerifyCache::key_for_claim(c)
                    == cache_key
        })
        .ok_or_else(|| {
            format!(
                "no live HEAD claim matches line {} and cache key `{cache_key}`",
                verdict.line
            )
        })?;

    let det =
        vox_doc_pipeline::claims::self_heal_bot::verify_claim_grounded(root, registry, live_claim);
    if det.evidence_citations.is_empty() {
        return Err(format!(
            "live HEAD deterministic resolution produced no evidence citations for `{}`:L{}",
            verdict.doc_path, verdict.line
        ));
    }
    for cit in &verdict.evidence_citations {
        if !det.evidence_citations.iter().any(|d| d == cit) {
            return Err(format!(
                "cached citation `{cit}` is not present in live HEAD deterministic citations {:?}",
                det.evidence_citations
            ));
        }
    }
    Ok(live_claim.clone())
}

pub(super) fn is_ephemeral_ci_stage(from_patch_plan: bool) -> bool {
    from_patch_plan
}

pub(super) fn staging_proposal_id(
    repository_id: &str,
    doc_path: &str,
    edit: &vox_doc_pipeline::pipeline::openwiki_heal::Tier2SectionEdit,
) -> String {
    let slug = doc_path.trim_matches('/').replace('/', "-");
    format!(
        "heal:{}:{}:L{}-L{}",
        repository_id, slug, edit.line_start, edit.line_end
    )
}

pub(super) fn finalize_self_heal_staging_result(
    staging_result: Result<SelfHealStagingOutcome>,
) -> Result<SelfHealStagingOutcome> {
    finalize_self_heal_staging_result_with_mode(staging_result, false)
}

pub(super) fn finalize_self_heal_staging_result_with_mode(
    staging_result: Result<SelfHealStagingOutcome>,
    ephemeral_ci: bool,
) -> Result<SelfHealStagingOutcome> {
    match staging_result {
        Err(err) if ephemeral_ci => {
            eprintln!(
                "warning: ephemeral CI VoxDb self-heal staging failed (non-fatal; continuing to Draft PRs): {err:#}"
            );
            Ok(SelfHealStagingOutcome::default())
        }
        Err(err) => Err(err).context("VoxDb self-heal staging failed"),
        Ok(outcome) => {
            println!(
                "Staged {} verified prose heal proposal(s) into VoxDb ({} error(s)).",
                outcome.staged_ids.len(),
                outcome.errors.len()
            );
            for err in &outcome.errors {
                if ephemeral_ci {
                    eprintln!("  stage error (non-fatal in ephemeral CI): {err}");
                } else {
                    eprintln!("  stage error: {err}");
                }
            }
            if !outcome.errors.is_empty() && !ephemeral_ci {
                bail!(
                    "self-heal staging failed with {} error(s): {}",
                    outcome.errors.len(),
                    outcome.errors.join("; ")
                );
            }
            Ok(outcome)
        }
    }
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
        let loaded_spans = match vox_doc_pipeline::claims::llm_verifier::load_evidence_spans_jailed(
            root,
            &item.candidate.doc_path,
            &item.evidence_citations,
        ) {
            Ok(s) => s,
            Err(e) => {
                outcome.errors.push(format!(
                    "{}:L{}-L{}: evidence load failed: {e}",
                    item.candidate.doc_path, edit.line_start, edit.line_end
                ));
                continue;
            }
        };
        let spans = &loaded_spans[..];

        let prop_id = staging_proposal_id(repository_id, &item.candidate.doc_path, edit);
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
    let registry = vox_doc_pipeline::claims::GroundTruthRegistry::load(root)?;
    // Synthesize and 4-gate-verify section/paragraph diffs from Drifted NLI cache entries
    let cache_path = root.join("contracts/reports/docs-freshness/llm-verify-cache.v1.json");
    let rewriter = crate::audit_claim_judge::LlmSectionProseRewriter::from_default_model();
    let judge = crate::audit_claim_judge::LlmEntailmentJudge::from_default_model();

    if let Some(cache) = load_llm_verify_cache_for_heal_plan(&cache_path)? {
        let mut memo: std::collections::HashMap<String, Option<String>> =
            std::collections::HashMap::new();
        let mut claims_by_doc: std::collections::HashMap<
            String,
            Vec<vox_doc_pipeline::claims::llm_verifier::DocClaimCandidate>,
        > = std::collections::HashMap::new();

        for (cache_key, verdict) in &cache.entries {
            if verdict.verdict != vox_doc_pipeline::claims::llm_verifier::ClaimVerdictKind::Drifted
                || verdict.evidence_citations.is_empty()
            {
                continue;
            }
            let canon_doc = match vox_doc_pipeline::claims::llm_verifier::validate_jailed_doc_path(
                root,
                &verdict.doc_path,
            ) {
                Ok(p) => p,
                Err(e) => {
                    eprintln!(
                        "warning: {}:L{}: doc path rejected: {e}",
                        verdict.doc_path, verdict.line
                    );
                    continue;
                }
            };
            let live_claims = match claims_by_doc.entry(verdict.doc_path.clone()) {
                std::collections::hash_map::Entry::Occupied(entry) => entry.into_mut(),
                std::collections::hash_map::Entry::Vacant(entry) => {
                    let disk_md = match vox_bounded_fs::read_utf8_path_capped(&canon_doc) {
                        Ok(md) => md,
                        Err(e) => {
                            eprintln!(
                                "warning: {}:L{}: failed to read on-disk doc: {e}",
                                verdict.doc_path, verdict.line
                            );
                            continue;
                        }
                    };
                    let extracted =
                        vox_doc_pipeline::claims::self_heal_bot::extract_doc_claims_at_head(
                            root,
                            &registry,
                            &verdict.doc_path,
                            &disk_md,
                            &mut memo,
                        );
                    entry.insert(extracted)
                }
            };
            if let Err(reason) =
                match_live_head_drifted_claim(root, &registry, cache_key, verdict, live_claims)
            {
                eprintln!(
                    "warning: {}:L{}: refusing stale/poisoned Drifted cache entry: {reason}",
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
    fn match_live_head_drifted_claim_accepts_exact_match_and_rejects_stale_or_poisoned_entries() {
        use vox_doc_pipeline::claims::llm_verifier::{
            ClaimVerdictKind, DocClaimVerdict, LlmVerifyCache,
        };
        use vox_doc_pipeline::claims::self_heal_bot::extract_doc_claims_at_head;

        let dir = tempfile::tempdir().expect("tempdir");
        let root = dir.path();
        std::fs::create_dir_all(root.join("crates/vox-demo/src")).unwrap();
        std::fs::create_dir_all(root.join("docs/src/guide")).unwrap();
        std::fs::write(
            root.join("crates/vox-demo/Cargo.toml"),
            "[package]\nname = \"vox-demo\"\nversion = \"0.1.0\"\n",
        )
        .unwrap();
        std::fs::write(
            root.join("crates/vox-demo/src/lib.rs"),
            "pub const TIMEOUT_SECS: u64 = 45;\n",
        )
        .unwrap();
        let doc_rel = "docs/src/guide/timeouts.md";
        let doc_md = "---\ntitle: \"Timeouts\"\nstatus: \"current\"\n---\n\nThe timeout in `crates/vox-demo/src/lib.rs` is 30 seconds.\n";
        std::fs::write(root.join(doc_rel), doc_md).unwrap();

        let registry = vox_doc_pipeline::claims::GroundTruthRegistry::load(root).expect("registry");
        let mut memo = std::collections::HashMap::new();
        let live_claims = extract_doc_claims_at_head(root, &registry, doc_rel, doc_md, &mut memo);
        assert_eq!(live_claims.len(), 1, "{live_claims:?}");
        let live_claim = &live_claims[0];
        let live_key = LlmVerifyCache::key_for_claim(live_claim);

        let valid_verdict = DocClaimVerdict {
            doc_path: doc_rel.to_string(),
            line: live_claim.line,
            verdict: ClaimVerdictKind::Drifted,
            evidence_citations: vec!["[crates/vox-demo/src/lib.rs:L1-L1]".to_string()],
            rationale: "45 != 30".to_string(),
            estimated_tokens: 20,
        };

        // 1. Exact matching live HEAD claim with compatible deterministic citation is accepted.
        let matched =
            match_live_head_drifted_claim(root, &registry, &live_key, &valid_verdict, &live_claims)
                .expect("exact live HEAD claim match must succeed");
        assert_eq!(matched.line, live_claim.line);

        // 2. Poisoned/forged cache key is rejected.
        let bad_key_err = match_live_head_drifted_claim(
            root,
            &registry,
            "poisoned_claim_hash::deadbeef",
            &valid_verdict,
            &live_claims,
        )
        .expect_err("forged cache key must be rejected");
        assert!(bad_key_err.contains("no live HEAD claim"), "{bad_key_err}");

        // 3. Mismatched/injected citation not produced by live HEAD deterministic resolution is rejected.
        let mut bad_cit_verdict = valid_verdict.clone();
        bad_cit_verdict.evidence_citations = vec!["[crates/vox-demo/Cargo.toml:L1-L1]".to_string()];
        let bad_cit_err = match_live_head_drifted_claim(
            root,
            &registry,
            &live_key,
            &bad_cit_verdict,
            &live_claims,
        )
        .expect_err("incompatible cached citation must be rejected");
        assert!(
            bad_cit_err.contains("not present in live HEAD"),
            "{bad_cit_err}"
        );

        // 4. After code changes on disk, the previously valid cache key becomes stale and is rejected.
        std::fs::write(
            root.join("crates/vox-demo/src/lib.rs"),
            "pub const TIMEOUT_SECS: u64 = 60;\n",
        )
        .unwrap();
        let mut fresh_memo = std::collections::HashMap::new();
        let updated_claims =
            extract_doc_claims_at_head(root, &registry, doc_rel, doc_md, &mut fresh_memo);
        let stale_err = match_live_head_drifted_claim(
            root,
            &registry,
            &live_key,
            &valid_verdict,
            &updated_claims,
        )
        .expect_err("stale cache key after code edit must be rejected");
        assert!(stale_err.contains("no live HEAD claim"), "{stale_err}");
    }
}
