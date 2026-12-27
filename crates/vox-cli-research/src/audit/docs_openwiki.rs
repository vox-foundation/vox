//! OpenWiki audit extensions dispatched from `vox audit docs`.

use anyhow::{Context, Result, anyhow};
use std::path::Path;

use super::docs_cli::{DocsAuditArgs, verify_budget_from_args};
use super::{golden_cli, self_heal_metrics, self_heal_plan};

pub(super) fn run_openwiki_audit_extensions(
    root: &Path,
    args: &DocsAuditArgs,
    out: &mut dyn std::io::Write,
) -> Result<()> {
    if args.verify_llm {
        let cache_path = root.join("contracts/reports/docs-freshness/llm-verify-cache.v1.json");
        let budget = verify_budget_from_args(args);
        let judge = crate::audit_claim_judge::LlmEntailmentJudge::from_default_model();
        let cache =
            vox_doc_pipeline::claims::self_heal_bot::run_advisory_claim_verification_with_judge(
                root,
                &cache_path,
                budget,
                args.paths.as_deref(),
                Some(&judge),
            )?;
        println!(
            "LLM Claim Verifier OK: {} cached entries (hits: {}, misses: {}, tokens: {})",
            cache.entries.len(),
            cache.cache_hits,
            cache.cache_misses,
            cache.tokens_spent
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
    Ok(())
}
