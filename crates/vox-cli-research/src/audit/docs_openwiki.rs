//! OpenWiki audit extensions dispatched from `vox audit docs`.

use anyhow::{Context, Result, anyhow};
use std::path::Path;

use super::docs_cli::{DocsAuditArgs, verify_budget_from_args};
use super::{golden_cli, self_heal_metrics, self_heal_plan, snapshot_compare};

pub(super) fn run_openwiki_audit_extensions(
    root: &Path,
    args: &DocsAuditArgs,
    out: &mut dyn std::io::Write,
) -> Result<()> {
    if args.verify_llm {
        let cache_path = root.join("contracts/reports/docs-freshness/llm-verify-cache.v1.json");
        let budget = verify_budget_from_args(args);
        let judge = crate::audit_claim_judge::LlmEntailmentJudge::from_default_model();
        let today = chrono::Utc::now().format("%Y-%m-%d").to_string();
        let staleness_priorities: std::collections::BTreeMap<String, i64> =
            vox_search::kb_staleness::collect_repo_staleness_queue(
                root,
                &today,
                &std::collections::BTreeMap::new(),
                250,
                100_000,
            )
            .into_iter()
            .map(|item| (item.doc_path, item.priority_score as i64))
            .collect();
        let opts = vox_doc_pipeline::claims::self_heal_bot::VerifyRunOptions {
            since_commit: args.verify_since_commit.clone(),
            staleness_priorities,
            merge_cache_from: args.verify_merge_cache.clone(),
        };
        let report =
            vox_doc_pipeline::claims::self_heal_bot::run_advisory_claim_verification_with_options(
                root,
                &cache_path,
                budget,
                args.paths.as_deref(),
                Some(&judge),
                &opts,
            )?;
        let cache = &report.cache;
        let diag = &report.diagnostics;
        println!(
            "LLM Claim Verifier OK: {} cached entries (hits: {}, misses: {}, tokens: {}, evaluated: {}, tier0_blast: {}, gc_purged: {}, cursor: {})",
            cache.entries.len(),
            cache.cache_hits,
            cache.cache_misses,
            cache.tokens_spent,
            report.evaluated_claims,
            report.tier0_blast_docs,
            report.gc_purged_entries,
            cache.round_robin_cursor.as_deref().unwrap_or("<none>"),
        );
        println!(
            "judge_failures={} (http={}, timeout={}, unconfigured={}, malformed_json={}, truncated_reasoning={}, missing_anchor={}, unknown={})",
            diag.total_failures(),
            diag.http_error,
            diag.timeout,
            diag.unconfigured_provider,
            diag.malformed_json,
            diag.truncated_reasoning,
            diag.missing_anchor_span,
            diag.unknown,
        );
    }
    if let Some(patch_path) = &args.mine_golden_drift {
        let patch = std::fs::read_to_string(patch_path)
            .with_context(|| format!("read patch {}", patch_path.display()))?;
        let registry = vox_doc_pipeline::claims::GroundTruthRegistry::load(root)?;
        let cases = vox_doc_pipeline::claims::golden_mine::mine_candidates(&patch, &registry);
        let out = args.mine_out.clone().unwrap_or_else(|| {
            root.join("contracts/reports/docs-freshness/golden-drift-candidates.v2.json")
        });
        let set = vox_doc_pipeline::claims::golden_mine::GoldenSetV2 {
            version: 2,
            title: "DocsFreshnessGoldenDriftCandidatesV2 (unreviewed)".to_string(),
            cases,
        };
        if let Some(parent) = out.parent() {
            std::fs::create_dir_all(parent)?;
        }
        std::fs::write(&out, serde_json::to_string_pretty(&set)?)?;
        println!(
            "Mined {} unlabeled golden-drift candidates -> {} (set `label` + `reviewed_by` to score them)",
            set.cases.len(),
            out.display()
        );
    }
    if args.heal_retired {
        let registry = vox_doc_pipeline::claims::GroundTruthRegistry::load(root)?;
        let mut targets: Vec<String> = Vec::new();
        if let Some(paths) = args.paths.as_deref() {
            for p in paths {
                let rel = p.strip_prefix(root).unwrap_or(p);
                targets.push(rel.to_string_lossy().replace('\\', "/"));
            }
        } else {
            for entry in walkdir::WalkDir::new(root.join("docs/src"))
                .follow_links(false)
                .into_iter()
                .flatten()
            {
                let p = entry.path();
                let is_md = p.extension().is_some_and(|e| e == "md" || e == "mdx");
                let rel = p
                    .strip_prefix(root)
                    .unwrap_or(p)
                    .to_string_lossy()
                    .replace('\\', "/");
                if p.is_file()
                    && is_md
                    && !rel.contains("/archive/")
                    && !rel.ends_with(".generated.md")
                {
                    targets.push(rel);
                }
            }
        }
        targets.sort();
        let (mut planned, mut passing, mut applied_total) = (0usize, 0usize, 0usize);
        for rel in &targets {
            if args.apply {
                let applied = vox_doc_pipeline::pipeline::openwiki::apply_retired_symbol_fixes(
                    root, &registry, rel,
                )
                .map_err(|e| anyhow::anyhow!(e))?;
                for s in &applied {
                    println!("applied: {s}");
                }
                applied_total += applied.len();
            } else {
                let plans = vox_doc_pipeline::pipeline::openwiki::plan_retired_symbol_fixes(
                    root, &registry, rel,
                )
                .map_err(|e| anyhow::anyhow!(e))?;
                for c in &plans {
                    planned += 1;
                    if c.gate_report.passed {
                        passing += 1;
                    }
                    println!(
                        "{} [{}]",
                        c.summary,
                        if c.gate_report.passed {
                            "gates pass".to_string()
                        } else {
                            format!("GATES FAIL: {}", c.gate_report.diagnostics.join("; "))
                        }
                    );
                }
            }
        }
        if args.apply {
            println!("heal-retired: applied {applied_total} fix(es)");
        } else {
            println!(
                "heal-retired (dry run): {planned} planned, {passing} pass all gates; re-run with --apply to write"
            );
        }
    }
    if args.eval_golden_drift {
        let eval_path = root.join("contracts/reports/docs-freshness/golden-drift-eval-set.v2.json");
        let registry = vox_doc_pipeline::claims::GroundTruthRegistry::load(root)?;
        let m = vox_doc_pipeline::claims::golden_mine::evaluate_code_anchor_benchmark(
            &eval_path, root, &registry,
        )?;
        println!(
            "Golden Drift Eval v2: cases={} (human={}, agent={}, pending={}), scored={}, precision={:.1}%, recall={:.1}%, fp_rate={:.1}%, promotion_eligible={}{}, technical_thresholds_met={}",
            m.total_cases,
            m.human_reviewed,
            m.agent_reviewed,
            m.pending,
            m.scored,
            m.precision * 100.0,
            m.recall * 100.0,
            m.false_positive_rate * 100.0,
            m.eligible_for_bot_promotion,
            m.ineligible_reason
                .as_deref()
                .map(|r| format!(" ({r})"))
                .unwrap_or_default(),
            m.technical_thresholds_met
        );
    }
    if args.audit_golden_set {
        let eval_path = root.join("contracts/reports/docs-freshness/golden-drift-eval-set.v2.json");
        let (_, rendered) = golden_cli::handle_audit_golden_set(
            root,
            &eval_path,
            &args.format,
            args.audit_packet_out.as_deref(),
        )?;
        writeln!(out, "{rendered}")?;
    }
    if args.attest_golden_set {
        let eval_path = root.join("contracts/reports/docs-freshness/golden-drift-eval-set.v2.json");
        let (m, count) = golden_cli::handle_attest_golden_set(
            root,
            &eval_path,
            args.golden_reviewer.as_deref(),
            args.approve_verified,
            &args.approve_ids,
            &args.exclude_ids,
            args.dry_run,
        )?;
        println!(
            "Golden Drift Attestation{}: selected={}, human_reviewed={}, promotion_eligible={}{}",
            if args.dry_run { " (dry-run)" } else { "" },
            count,
            m.human_reviewed,
            m.eligible_for_bot_promotion,
            m.ineligible_reason
                .as_deref()
                .map(|r| format!(" ({r})"))
                .unwrap_or_default()
        );
    }
    if args.sync_bot_metrics {
        self_heal_metrics::run_sync_bot_metrics_cli(root, args.dry_run)?;
    }

    if args.self_heal_plan
        || args.open_draft_prs
        || args.write_patch_plan.is_some()
        || args.from_patch_plan.is_some()
    {
        let early_return = self_heal_plan::run_self_heal_plan_cli(root, args)?;
        if early_return {
            return Ok(());
        }
    }

    if args.staleness_queue {
        let today = chrono::Utc::now().format("%Y-%m-%d").to_string();
        let queue = vox_search::kb_staleness::collect_repo_staleness_queue(
            root,
            &today,
            &std::collections::BTreeMap::new(),
            50,
            100_000,
        );
        println!("Staleness Queue ({} overdue document(s)):", queue.len());
        for item in queue {
            println!(
                "  • [{}] {} days overdue, priority_score={}, usage={}",
                item.doc_path, item.days_overdue, item.priority_score, item.retrieval_usage_count
            );
        }
    }

    if let Some(target_doc) = &args.demote_legacy {
        let rel = target_doc.strip_prefix(root).unwrap_or(target_doc);
        let rel_str = rel.to_string_lossy().replace('\\', "/");
        let updated = vox_search::kb_staleness::demote_docs_batch(
            root,
            &[rel_str],
            args.superseded_by.as_deref(),
        )
        .map_err(|e| anyhow!("{e}"))?;
        println!("Demoted to legacy: {}", updated.join(", "));
    }

    if let Some(out_path) = &args.snapshot_out {
        let snapshot = snapshot_compare::capture_openwiki_audit_snapshot(root)?;
        let dest = if out_path.is_absolute() {
            out_path.clone()
        } else {
            root.join(out_path)
        };
        let (effective_snapshot, json) = if dest.is_file()
            && let Ok(existing) = snapshot_compare::load_openwiki_audit_snapshot(root, &dest)
            && existing.same_semantic_content(&snapshot)
        {
            let existing_json = serde_json::to_string_pretty(&existing)?;
            (existing, existing_json)
        } else {
            if let Some(parent) = dest.parent() {
                std::fs::create_dir_all(parent)?;
            }
            let fresh_json = serde_json::to_string_pretty(&snapshot)?;
            std::fs::write(&dest, &fresh_json)
                .with_context(|| format!("write audit snapshot {}", dest.display()))?;
            (snapshot, fresh_json)
        };
        if args.compare_before.is_none() && args.compare_after.is_none() {
            if args.format == "json" {
                writeln!(out, "{json}")?;
            } else {
                writeln!(
                    out,
                    "Wrote OpenWiki audit snapshot (schema v{}) to {}: authored_reader_pages={}, active_non_archive_pages={}, openwiki_auto_reader_pages={}, code_anchors_reader_pages={}, baseline_deficits={}, ratchet_deficits={}, open_p0={}, open_p1={}, redirects_rule_count={}",
                    effective_snapshot.schema_version,
                    dest.display(),
                    effective_snapshot.authored_reader_pages,
                    effective_snapshot.active_non_archive_pages,
                    effective_snapshot.openwiki_auto_reader_pages,
                    effective_snapshot.code_anchors_reader_pages,
                    effective_snapshot.baseline_deficits,
                    effective_snapshot.ratchet_deficits,
                    effective_snapshot.open_p0,
                    effective_snapshot.open_p1,
                    effective_snapshot.redirects_rule_count
                )?;
            }
        } else {
            eprintln!(
                "Wrote OpenWiki audit snapshot (schema v{}) to {}",
                effective_snapshot.schema_version,
                dest.display()
            );
        }
    }

    match (&args.compare_before, &args.compare_after) {
        (Some(before_path), Some(after_path)) => {
            let before = snapshot_compare::load_openwiki_audit_snapshot(root, before_path)?;
            let after = snapshot_compare::load_openwiki_audit_snapshot(root, after_path)?;
            let delta = snapshot_compare::compare_openwiki_audit_snapshots(&before, &after)?;
            if args.format == "json" {
                writeln!(out, "{}", serde_json::to_string_pretty(&delta)?)?;
            } else {
                writeln!(
                    out,
                    "{}",
                    snapshot_compare::render_openwiki_audit_delta_markdown(&delta)
                )?;
            }
        }
        (Some(_), None) | (None, Some(_)) => {
            anyhow::bail!(
                "both --compare-before and --compare-after are required for snapshot comparison"
            );
        }
        (None, None) => {}
    }
    Ok(())
}
