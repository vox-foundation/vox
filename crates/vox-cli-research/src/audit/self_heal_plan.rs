//! Self-heal Draft-PR planning and CLI orchestration (`OPENWIKI-BOT-01..04`, `HEAL-04`, `CR-15`).

use anyhow::{Context, Result, anyhow, bail};
use std::path::Path;

use vox_doc_pipeline::pipeline::openwiki_heal::Tier2SectionEdit;

use super::docs_cli::DocsAuditArgs;
use super::self_heal_patch_plan::{apply_section_edit_preserving_eol, spliced_prose};
use super::self_heal_pr::{
    fetch_live_open_bot_draft_branches, materialize_draft_pr_files_in_temp_worktree,
    push_and_open_or_update_draft_pr, should_skip_new_draft_pr,
};
use super::self_heal_staging::{
    SelfHealStagingCandidate, SelfHealStagingOutcome, collect_self_heal_candidates,
    ensure_not_silent, finalize_self_heal_staging_result,
    finalize_self_heal_staging_result_with_mode, is_ephemeral_ci_stage, load_self_heal_patch_plan,
    stage_candidates_into_voxdb, staging_proposal_id, write_self_heal_patch_plan,
};

/// Run `--self-heal-plan` / `--open-draft-prs` / `--write-patch-plan` / `--from-patch-plan`.
/// Returns `Ok(true)` when `--write-patch-plan` completed without `--open-draft-prs` and the
/// caller should return early.
pub(super) fn run_self_heal_plan_cli(root: &Path, args: &DocsAuditArgs) -> Result<bool> {
    if args.write_patch_plan.is_some() && args.from_patch_plan.is_some() {
        bail!("--write-patch-plan and --from-patch-plan are mutually exclusive");
    }
    let bot_path = root.join("contracts/reports/docs-freshness/bot-metrics.v1.json");
    let mut ledger =
        vox_doc_pipeline::claims::self_heal_bot::run_self_heal_bot_check(root, !args.dry_run)?;
    let mut persisted_ledger = ledger.clone();
    println!(
        "Self-Heal Bot Ready: open_drafts={}, precision={:.1}%, auto_paused={}",
        ledger.open_draft_branches.len(),
        ledger.acceptance_precision() * 100.0,
        ledger.is_auto_paused()
    );

    let (candidates_to_stage, open_findings): (Vec<SelfHealStagingCandidate>, usize) =
        if let Some(plan_in) = &args.from_patch_plan {
            // CR-15: Job 2 loads pre-synthesized, 4-gate-verified candidates with zero LLM calls.
            let loaded = load_self_heal_patch_plan(root, plan_in)?;
            println!(
                "Loaded {} pre-verified prose heal candidate(s) from patch plan `{}`.",
                loaded.len(),
                plan_in.display()
            );
            (loaded, 0)
        } else {
            collect_self_heal_candidates(root, args)?
        };

    if let Some(plan_out) = &args.write_patch_plan {
        let written = write_self_heal_patch_plan(plan_out, &candidates_to_stage)?;
        println!(
            "Wrote {} passing 4-gate prose heal candidate(s) to patch plan `{}`.",
            written,
            plan_out.display()
        );
        if !args.open_draft_prs {
            ensure_not_silent(open_findings, written)?;
            return Ok(true);
        }
    }

    println!(
        "Synthesized {} passing 4-gate prose heal candidate(s).",
        candidates_to_stage
            .iter()
            .filter(|c| c.candidate.gate_report.passed)
            .count()
    );
    ensure_not_silent(open_findings, candidates_to_stage.len())?;

    let ephemeral_ci = is_ephemeral_ci_stage(args.from_patch_plan.is_some());
    let mut candidates_for_prs = candidates_to_stage.clone();

    if !args.dry_run && !candidates_to_stage.is_empty() {
        let repo = vox_repository::discover_repository_or_fallback(root);
        let staging_result: Result<SelfHealStagingOutcome> = std::thread::scope(|s| {
            s.spawn(|| -> Result<SelfHealStagingOutcome> {
                let rt = tokio::runtime::Builder::new_current_thread()
                    .enable_all()
                    .build()
                    .context("build tokio runtime for VoxDb staging")?;
                rt.block_on(async {
                    let db = if ephemeral_ci {
                        // In ephemeral CI runners, stage in memory so a missing host DB or
                        // local sqlite file never dirties the repo working tree.
                        vox_db::VoxDb::open_memory()
                            .await
                            .context("open ephemeral in-memory VoxDb for self-heal staging")?
                    } else {
                        vox_db::VoxDb::connect_default()
                            .await
                            .context("connect VoxDb for staging self-heal proposals")?
                    };
                    Ok(stage_candidates_into_voxdb(
                        &db,
                        root,
                        &repo.repository_id,
                        &candidates_to_stage,
                    )
                    .await)
                })
            })
            .join()
            .map_err(|_| anyhow!("VoxDb staging worker thread panicked"))?
        });
        let outcome = if ephemeral_ci {
            finalize_self_heal_staging_result_with_mode(staging_result, true)?
        } else {
            finalize_self_heal_staging_result(staging_result)?
        };
        if ephemeral_ci && !outcome.errors.is_empty() && !outcome.staged_ids.is_empty() {
            let staged_set: std::collections::BTreeSet<&str> =
                outcome.staged_ids.iter().map(String::as_str).collect();
            candidates_for_prs.retain(|item| {
                item.candidate.section_edit.as_ref().is_some_and(|edit| {
                    let id =
                        staging_proposal_id(&repo.repository_id, &item.candidate.doc_path, edit);
                    staged_set.contains(id.as_str())
                })
            });
        }
    }

    if args.open_draft_prs {
        let planned_specs = plan_deduplicated_draft_prs(&mut ledger, &candidates_for_prs)?;

        if args.dry_run {
            println!(
                "Planned {} Draft PR(s) (dry-run; no git or network writes):",
                planned_specs.len()
            );
            for (spec, _) in &planned_specs {
                println!(
                    "  • branch={} base={} draft={} auto_merge={} in_place={} paths={:?} title={}",
                    spec.branch_name,
                    spec.target_base,
                    spec.is_draft,
                    spec.auto_merge,
                    spec.updated_in_place,
                    spec.modified_paths,
                    spec.title
                );
            }
        } else {
            let mut live_open_branches = fetch_live_open_bot_draft_branches(root)?;
            persisted_ledger.discarded_candidates = ledger.discarded_candidates;
            for (spec, patched) in &planned_specs {
                if should_skip_new_draft_pr(&live_open_branches, &spec.branch_name) {
                    eprintln!(
                        "Live GitHub open Draft PR cap ({}) reached (open={}); skipping new Draft PR for `{}`",
                        vox_doc_pipeline::claims::self_heal_bot::MAX_CONCURRENT_BOT_DRAFT_PRS,
                        live_open_branches.len(),
                        spec.branch_name
                    );
                    continue;
                }
                materialize_draft_pr_files_in_temp_worktree(root, spec, patched)?;
                let opened_or_updated =
                    push_and_open_or_update_draft_pr(root, spec, &mut live_open_branches)?;
                if opened_or_updated {
                    let doc_path = spec.modified_paths.first().cloned().unwrap_or_default();
                    persisted_ledger
                        .open_draft_branches
                        .insert(spec.branch_name.clone(), doc_path);
                    persisted_ledger.save_to_file(&bot_path)?;
                    println!(
                        "Opened/updated Draft PR for branch `{}` ({})",
                        spec.branch_name,
                        spec.modified_paths.join(", ")
                    );
                }
            }
            persisted_ledger.save_to_file(&bot_path)?;
            // Proposals still waiting for review are fine; proposals nobody can see are not.
            let visible = live_open_branches
                .iter()
                .filter(|b| b.starts_with("bot/doc-self-heal-"))
                .count();
            ensure_not_silent(candidates_to_stage.len(), visible)
                .context("no self-heal draft PR was opened and none is open for review")?;
        }
    }

    Ok(false)
}

/// Most pages in one draft PR, so a person can still review it in one sitting.
const MAX_PAGES_PER_DRAFT_PR: usize = 25;

/// Merge all passing candidates for one page into a single patched page. Every candidate was
/// built from the same original, so non-overlapping edits are applied bottom-up, which keeps the
/// line numbers of the edits above valid. Overlapping edits wait for the next run, as do edits
/// that would together change more than half the page: each candidate passed the gates alone, so
/// that limit has to be applied again to their sum.
fn compose_page_patch(
    doc_path: &str,
    mut items: Vec<&SelfHealStagingCandidate>,
) -> Result<vox_doc_pipeline::claims::self_heal_bot::CandidateDocPatch> {
    let start = |c: &SelfHealStagingCandidate| {
        c.candidate
            .section_edit
            .as_ref()
            .map_or(0, |e| e.line_start)
    };
    items.sort_by_key(|c| std::cmp::Reverse(start(c)));
    let first = items[0];
    let mut markdown = first.candidate.patched_markdown.clone();
    let mut citations = first.evidence_citations.clone();
    let mut summaries = vec![first.candidate.summary.as_str()];
    let mut top = start(first);
    let edited = |e: &Tier2SectionEdit| e.line_end.saturating_sub(e.line_start) + 1;
    let mut edited_lines = first.candidate.section_edit.as_ref().map_or(0, edited);
    let page_lines = first.candidate.section_edit.as_ref().map_or(0, |e| {
        (markdown.lines().count() + edited(e)).saturating_sub(spliced_prose(e).split('\n').count())
    });
    for item in &items[1..] {
        let Some(edit) = item.candidate.section_edit.as_ref() else {
            continue;
        };
        if edit.line_end >= top {
            eprintln!(
                "warning: {doc_path}:L{}: overlaps another fix; left for the next run",
                edit.line_start
            );
            continue;
        }
        // Same bound as the rewrite guard in `verify_tier2_candidate_four_gates`.
        if page_lines >= 8 && (edited_lines + edited(edit)) * 2 > page_lines {
            eprintln!(
                "warning: {doc_path}:L{}: page already changes as much as one run may; left for the next run",
                edit.line_start
            );
            continue;
        }
        edited_lines += edited(edit);
        markdown = apply_section_edit_preserving_eol(doc_path, &markdown, edit)?;
        top = edit.line_start;
        summaries.push(&item.candidate.summary);
        for c in &item.evidence_citations {
            if !citations.contains(c) {
                citations.push(c.clone());
            }
        }
    }
    Ok(vox_doc_pipeline::claims::self_heal_bot::CandidateDocPatch {
        subsystem: vox_doc_pipeline::pipeline::openwiki_heal::derive_doc_area(doc_path),
        target_doc_path: doc_path.to_string(),
        updated_markdown: markdown,
        evidence_citations: citations,
        summary: summaries.join("\n"),
    })
}

/// Group candidates into one draft PR per docs area. Each spec comes with the patched pages in
/// the order of `spec.modified_paths`.
pub(super) fn plan_deduplicated_draft_prs(
    ledger: &mut vox_doc_pipeline::claims::self_heal_bot::BotMetricsLedger,
    candidates_to_stage: &[SelfHealStagingCandidate],
) -> Result<
    Vec<(
        vox_doc_pipeline::claims::self_heal_bot::BotDraftPrSpec,
        Vec<String>,
    )>,
> {
    use std::collections::BTreeMap;
    let mut pages: BTreeMap<&str, Vec<&SelfHealStagingCandidate>> = BTreeMap::new();
    for item in candidates_to_stage {
        let doc_path = item.candidate.doc_path.as_str();
        if !item.candidate.gate_report.passed {
            eprintln!(
                "warning: skipping `{doc_path}`: 4-gate verification did not pass ({})",
                item.candidate.gate_report.diagnostics.join("; ")
            );
        } else if !doc_path.starts_with("docs/src/") {
            eprintln!("warning: skipping `{doc_path}`: doc_path outside `docs/src/`");
        } else {
            pages.entry(doc_path).or_default().push(item);
        }
    }

    let mut areas: BTreeMap<String, Vec<_>> = BTreeMap::new();
    for (doc_path, items) in pages {
        let patch = compose_page_patch(doc_path, items)?;
        areas
            .entry(patch.subsystem.clone())
            .or_default()
            .push(patch);
    }

    let mut planned_specs = Vec::new();
    for (area, mut patches) in areas {
        if patches.len() > MAX_PAGES_PER_DRAFT_PR {
            eprintln!(
                "{area}: {} pages to fix; this PR takes the first {MAX_PAGES_PER_DRAFT_PR}",
                patches.len()
            );
            patches.truncate(MAX_PAGES_PER_DRAFT_PR);
        }
        match ledger.plan_or_update_batch_draft_pr(&area, &patches) {
            Ok(Some(spec)) => {
                if !spec.is_draft || spec.auto_merge {
                    bail!(
                        "refusing draft PR spec with is_draft={}, auto_merge={} for {}",
                        spec.is_draft,
                        spec.auto_merge,
                        spec.branch_name
                    );
                }
                let patched = patches
                    .into_iter()
                    .filter(|p| spec.modified_paths.contains(&p.target_doc_path))
                    .map(|p| p.updated_markdown)
                    .collect();
                planned_specs.push((spec, patched));
            }
            Ok(None) => eprintln!(
                "Draft PR cap ({}) reached or bot auto-paused; skipping {area} ({} pages)",
                vox_doc_pipeline::claims::self_heal_bot::MAX_CONCURRENT_BOT_DRAFT_PRS,
                patches.len()
            ),
            Err(rej) => eprintln!("warning: draft PR rejected for {area}: {rej:?}"),
        }
    }
    Ok(planned_specs)
}
