//! Self-heal candidate synthesis and VoxDb staging (`HEAL-02..03`).

use anyhow::{Context, Result, bail};
use std::collections::{BTreeSet, HashMap};
use std::path::{Path, PathBuf};
use vox_doc_pipeline::claims::llm_verifier::{
    ClaimVerdictKind, DocClaimCandidate, DocClaimVerdict, EvidenceSpan, LlmVerifyCache,
    load_evidence_spans_jailed, validate_jailed_doc_path,
};
use vox_doc_pipeline::claims::{GroundTruthRegistry, MentionKind, ResolutionStatus, self_heal_bot};
use vox_doc_pipeline::pipeline::openwiki_heal::{
    Tier2ProseHealCandidate, Tier2SectionEdit, index_repo_files, is_autofix_eligible_path,
    plan_moved_file_fixes, plan_retired_symbol_fixes, synthesize_section_scoped_prose_heal,
};

/// Most renamed-symbol findings sent to the paid section rewriter in one run.
const MAX_LLM_FINDING_REWRITES: usize = 10;

use super::docs_cli::DocsAuditArgs;

#[cfg(test)]
pub(super) use super::self_heal_patch_plan::SELF_HEAL_PATCH_PLAN_SCHEMA_VERSION;
pub use super::self_heal_patch_plan::{SelfHealPatchPlanFile, SelfHealStagingCandidate};
pub(super) use super::self_heal_patch_plan::{
    load_self_heal_patch_plan, write_self_heal_patch_plan,
};

/// Outcome of staging passing Tier-2 prose heal candidates into `kb_heal_proposals`.
#[derive(Debug, Clone, Default)]
pub struct SelfHealStagingOutcome {
    pub staged_ids: Vec<String>,
    pub errors: Vec<String>,
}

pub(super) fn load_llm_verify_cache_for_heal_plan(
    cache_path: &Path,
) -> Result<Option<LlmVerifyCache>> {
    if !cache_path.exists() {
        return Ok(None);
    }
    Ok(Some(LlmVerifyCache::load_bounded(cache_path)?))
}

fn corroborate_drifted_verdict_citations(
    root: &Path,
    registry: &GroundTruthRegistry,
    claim: &DocClaimCandidate,
    verdict: &DocClaimVerdict,
) -> std::result::Result<(), String> {
    if verdict.verdict != ClaimVerdictKind::Drifted {
        return Err(format!("verdict is {:?}, not Drifted", verdict.verdict));
    }
    if verdict.evidence_citations.is_empty() {
        return Err("verdict has empty evidence_citations".to_string());
    }
    let det = self_heal_bot::verify_claim_grounded(root, registry, claim);
    if det.evidence_citations.is_empty() {
        return Err(format!(
            "live HEAD deterministic resolution produced no evidence citations for `{}`:L{}",
            claim.doc_path, claim.line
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
    Ok(())
}

fn is_eligible_self_heal_doc_rel(rel: &str) -> bool {
    rel.starts_with("docs/src/")
        && !rel.split('/').any(|seg| seg == "..")
        && !rel.contains("/archive/")
        && !rel.contains("/.well-known/")
        && is_autofix_eligible_path(rel)
        && !rel.ends_with(".generated.md")
        && !rel.ends_with(".generated.mdx")
        && (rel.ends_with(".md") || rel.ends_with(".mdx"))
}

fn normalize_doc_rel(root: &Path, path: &Path) -> Option<String> {
    let rel_path = if path.is_absolute() {
        path.strip_prefix(root).ok()?
    } else {
        path
    };
    let norm = rel_path.to_string_lossy().replace('\\', "/");
    Some(norm.trim_start_matches("./").to_string())
}

fn walk_eligible_self_heal_docs(root: &Path, filter_paths: Option<&[PathBuf]>) -> Vec<String> {
    let mut docs = Vec::new();
    if let Some(paths) = filter_paths {
        for p in paths {
            if let Some(rel) = normalize_doc_rel(root, p)
                && is_eligible_self_heal_doc_rel(&rel)
            {
                docs.push(rel);
            }
        }
    } else if root.join("docs/src").is_dir() {
        for entry in walkdir::WalkDir::new(root.join("docs/src"))
            .follow_links(false)
            .into_iter()
            .flatten()
        {
            if !entry.path_is_symlink()
                && entry.file_type().is_file()
                && let Some(rel) = normalize_doc_rel(root, entry.path())
                && is_eligible_self_heal_doc_rel(&rel)
            {
                docs.push(rel);
            }
        }
    }
    docs.sort();
    docs.dedup();
    docs
}

/// Walk live-`HEAD` eligible docs and look up every extracted claim in `cache` via `cache.get`
/// so shared content-addressed cache entries across multiple docs are never dropped (`CR-#8`).
pub(super) fn collect_live_head_drifted_claims(
    root: &Path,
    registry: &GroundTruthRegistry,
    cache: &mut LlmVerifyCache,
    filter_paths: Option<&[PathBuf]>,
) -> Vec<(DocClaimCandidate, Vec<String>)> {
    let has_drifted = cache
        .entries
        .values()
        .any(|v| v.verdict == ClaimVerdictKind::Drifted && !v.evidence_citations.is_empty());
    if !has_drifted {
        return Vec::new();
    }

    let mut memo: HashMap<String, Option<String>> = HashMap::new();
    let mut matched = Vec::new();

    for doc_rel in walk_eligible_self_heal_docs(root, filter_paths) {
        let canon_doc = match validate_jailed_doc_path(root, &doc_rel) {
            Ok(p) => p,
            Err(e) => {
                eprintln!("warning: {doc_rel}: doc path rejected: {e}");
                continue;
            }
        };
        let disk_md = match vox_bounded_fs::read_utf8_path_capped(&canon_doc) {
            Ok(md) => md,
            Err(e) => {
                eprintln!("warning: {doc_rel}: failed to read on-disk doc: {e}");
                continue;
            }
        };
        let live_claims = self_heal_bot::extract_doc_claims_at_head(
            root, registry, &doc_rel, &disk_md, &mut memo,
        );
        for claim in live_claims {
            let Some(verdict) = cache.get(&claim) else {
                continue;
            };
            if verdict.verdict != ClaimVerdictKind::Drifted || verdict.evidence_citations.is_empty()
            {
                continue;
            }
            if let Err(reason) =
                corroborate_drifted_verdict_citations(root, registry, &claim, &verdict)
            {
                eprintln!(
                    "warning: {}:L{}: refusing stale/poisoned Drifted cache entry: {reason}",
                    claim.doc_path, claim.line
                );
                continue;
            }
            matched.push((claim, verdict.evidence_citations));
        }
    }

    matched
}

pub(super) fn is_ephemeral_ci_stage(from_patch_plan: bool) -> bool {
    from_patch_plan
}

pub(super) fn staging_proposal_id(
    repository_id: &str,
    doc_path: &str,
    edit: &Tier2SectionEdit,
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
    spans: &[EvidenceSpan],
) -> BTreeSet<String> {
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
        let loaded_spans = match load_evidence_spans_jailed(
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
        let prop_id = staging_proposal_id(repository_id, &item.candidate.doc_path, edit);
        let resolved_graph_symbols =
            grounded_backtick_symbols_from_spans(&edit.replacement_prose, &loaded_spans);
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

/// Fails a run that would otherwise look healthy: broken references are open, yet there is
/// nothing to propose for any of them.
pub(super) fn ensure_not_silent(open_findings: usize, proposed: usize) -> Result<()> {
    if open_findings > 0 && proposed == 0 {
        bail!(
            "{open_findings} open documentation finding(s) but nothing to propose; they need a person (listed above)"
        );
    }
    Ok(())
}

/// Collects every heal candidate plus the number of broken-reference findings still open.
pub(super) fn collect_self_heal_candidates(
    root: &Path,
    args: &DocsAuditArgs,
) -> Result<(Vec<SelfHealStagingCandidate>, usize)> {
    let mut candidates_to_stage = Vec::new();
    let registry = GroundTruthRegistry::load(root)?;
    let cache_path = root.join("contracts/reports/docs-freshness/llm-verify-cache.v1.json");
    let rewriter = crate::audit_claim_judge::LlmSectionProseRewriter::from_default_model();
    let judge = crate::audit_claim_judge::LlmEntailmentJudge::from_default_model();

    if let Some(mut cache) = load_llm_verify_cache_for_heal_plan(&cache_path)? {
        for (claim, citations) in
            collect_live_head_drifted_claims(root, &registry, &mut cache, args.paths.as_deref())
        {
            let spans = match load_evidence_spans_jailed(root, &claim.doc_path, &citations) {
                Ok(s) => s,
                Err(e) => {
                    eprintln!(
                        "warning: {}:L{}: evidence load failed: {e}",
                        claim.doc_path, claim.line
                    );
                    continue;
                }
            };
            match synthesize_section_scoped_prose_heal(
                root,
                &claim.doc_path,
                claim.line,
                &citations,
                &spans,
                &rewriter,
                Some(&judge),
            ) {
                Ok(cand) => candidates_to_stage.push(SelfHealStagingCandidate {
                    candidate: cand,
                    evidence_citations: citations,
                    evidence_spans: spans,
                }),
                Err(e) => eprintln!(
                    "warning: {}:L{}: section prose heal skipped: {e}",
                    claim.doc_path, claim.line
                ),
            }
        }
    }

    // The same broken references `vox audit docs` reports as findings.
    let mentions = vox_doc_pipeline::claims::scan_corpus(root, args.paths.as_deref())?;
    let mut fixes: Vec<Tier2ProseHealCandidate> = Vec::new();
    let mut checked_docs = BTreeSet::new();
    for m in &mentions {
        let doc = &m.extracted.source_file;
        if !checked_docs.insert(doc) {
            continue;
        }
        if let Err(e) = validate_jailed_doc_path(root, doc) {
            eprintln!("warning: {doc}: doc path rejected: {e}");
            continue;
        }
        match plan_retired_symbol_fixes(root, &registry, doc) {
            Ok(found) => fixes.extend(found),
            Err(e) => eprintln!("warning: {doc}: plan_retired_symbol_fixes failed: {e}"),
        }
    }
    fixes.extend(plan_moved_file_fixes(
        root,
        &mentions,
        &index_repo_files(root),
    ));
    for fix in fixes {
        let citations = fix.evidence_citations.clone();
        match load_evidence_spans_jailed(root, &fix.doc_path, &citations) {
            Ok(spans) => candidates_to_stage.push(SelfHealStagingCandidate {
                candidate: fix,
                evidence_citations: citations,
                evidence_spans: spans,
            }),
            Err(e) => eprintln!("warning: {}: evidence load failed: {e}", fix.doc_path),
        }
    }

    // A missing `crate::path::Name` whose `Name` still exists elsewhere has real evidence for the
    // section rewriter. Everything else is listed for a person.
    let mut rewrites_left = MAX_LLM_FINDING_REWRITES;
    let mut open_findings = 0usize;
    for m in mentions.iter().filter(|m| m.is_open_finding()) {
        open_findings += 1;
        let e = &m.extracted;
        let at = format!("{}:L{}", e.source_file, e.line_number);
        if candidates_to_stage.iter().any(|c| {
            c.candidate.doc_path == e.source_file
                && c.candidate
                    .section_edit
                    .as_ref()
                    .is_some_and(|s| (s.line_start..=s.line_end).contains(&e.line_number))
        }) {
            continue;
        }
        let spans = if e.kind == MentionKind::RustSymbol
            && m.status == ResolutionStatus::Missing
            && rewrites_left > 0
            && is_autofix_eligible_path(&e.source_file)
            && self_heal_bot::validate_bot_target_path(&e.source_file).is_ok()
        {
            let name = e.normalized_target.rsplit("::").next().unwrap_or("");
            registry.resolve_symbol_evidence_spans(name)
        } else {
            Vec::new()
        };
        if spans.is_empty() {
            eprintln!("needs a person: {at}: `{}`", e.raw_text);
            continue;
        }
        rewrites_left -= 1;
        let citations: Vec<String> = spans.iter().map(|s| s.citation.clone()).collect();
        match synthesize_section_scoped_prose_heal(
            root,
            &e.source_file,
            e.line_number,
            &citations,
            &spans,
            &rewriter,
            Some(&judge),
        ) {
            Ok(candidate) => candidates_to_stage.push(SelfHealStagingCandidate {
                candidate,
                evidence_citations: citations,
                evidence_spans: spans,
            }),
            Err(err) => eprintln!("needs a person: {at}: `{}` ({err})", e.raw_text),
        }
    }

    Ok((candidates_to_stage, open_findings))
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

    fn match_live_head_drifted_claim(
        root: &Path,
        registry: &GroundTruthRegistry,
        cache_key: &str,
        verdict: &DocClaimVerdict,
        live_claims: &[DocClaimCandidate],
    ) -> std::result::Result<DocClaimCandidate, String> {
        if verdict.verdict != ClaimVerdictKind::Drifted {
            return Err(format!("verdict is {:?}, not Drifted", verdict.verdict));
        }
        if verdict.evidence_citations.is_empty() {
            return Err("verdict has empty evidence_citations".to_string());
        }
        let live_claim = live_claims
            .iter()
            .find(|c| c.line == verdict.line && LlmVerifyCache::key_for_claim(c) == cache_key)
            .ok_or_else(|| {
                format!(
                    "no live HEAD claim matches line {} and cache key `{cache_key}`",
                    verdict.line
                )
            })?;
        corroborate_drifted_verdict_citations(root, registry, live_claim, verdict)?;
        Ok(live_claim.clone())
    }

    #[test]
    fn ensure_not_silent_fails_only_when_findings_are_open_and_nothing_is_proposed() {
        assert!(ensure_not_silent(3, 0).is_err());
        assert!(ensure_not_silent(3, 1).is_ok());
        assert!(ensure_not_silent(0, 0).is_ok());
    }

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
    fn collect_live_head_drifted_claims_preserves_shared_cache_entry_across_multiple_docs() {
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
        let doc_a = "docs/src/guide/a.md";
        let doc_b = "docs/src/guide/b.md";
        let md_a = "---\ntitle: \"A\"\nstatus: \"current\"\n---\n\nThe timeout in `crates/vox-demo/src/lib.rs` is 30 seconds.\n";
        let md_b = "---\ntitle: \"B\"\nstatus: \"current\"\n---\n\n# Guide B\n\nIntro line.\n\nThe timeout in `crates/vox-demo/src/lib.rs` is 30 seconds.\n";
        std::fs::write(root.join(doc_a), md_a).unwrap();
        std::fs::write(root.join(doc_b), md_b).unwrap();

        let registry = vox_doc_pipeline::claims::GroundTruthRegistry::load(root).expect("registry");
        let mut memo = std::collections::HashMap::new();
        let claims_a = extract_doc_claims_at_head(root, &registry, doc_a, md_a, &mut memo);
        assert_eq!(claims_a.len(), 1);

        // Single content-addressed cache entry recorded under doc_a only.
        let mut cache = LlmVerifyCache::default();
        cache.insert(
            &claims_a[0],
            DocClaimVerdict {
                doc_path: doc_a.to_string(),
                line: claims_a[0].line,
                verdict: ClaimVerdictKind::Drifted,
                evidence_citations: vec!["[crates/vox-demo/src/lib.rs:L1-L1]".to_string()],
                rationale: "45 != 30".to_string(),
                estimated_tokens: 15,
            },
        );
        assert_eq!(cache.entries.len(), 1);

        let matched = collect_live_head_drifted_claims(root, &registry, &mut cache, None);
        assert_eq!(
            matched.len(),
            2,
            "both docs sharing the content-addressed Drifted claim must be matched: {matched:?}"
        );
        assert_eq!(matched[0].0.doc_path, doc_a);
        assert_eq!(matched[0].0.line, 6);
        assert_eq!(matched[1].0.doc_path, doc_b);
        assert_eq!(matched[1].0.line, 10);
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
