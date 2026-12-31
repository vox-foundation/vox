//! Reporting, PR-impact/DoD, prune-report, and drift-gate handlers for `vox audit docs`.

use anyhow::Result;
use std::path::Path;

use super::docs_cli::DocsAuditArgs;
use super::{git_cmd_isolated, write_json_if_changed};

pub(super) fn handle_eval_sample(
    root: &Path,
    sample_path: &Path,
    out: &mut dyn std::io::Write,
) -> Result<()> {
    let registry = vox_doc_pipeline::claims::GroundTruthRegistry::load(root)?;
    let full_sample = if sample_path.is_absolute() {
        sample_path.to_path_buf()
    } else {
        root.join(sample_path)
    };
    let report = vox_doc_pipeline::claims::evaluate_sample_dataset(&full_sample, &registry)?;
    writeln!(
        out,
        "Docs Claims Extractor Evaluation:\n  Samples: {}\n  Precision: {:.2}%\n  Recall: {:.2}%\n  False-Positive Rate: {:.2}%\n  Acceptable: {}",
        report.total_samples,
        report.precision * 100.0,
        report.recall * 100.0,
        report.false_positive_rate * 100.0,
        if report.is_acceptable() { "YES" } else { "NO" }
    )?;
    Ok(())
}

/// Files `head` changed since it left `base`. Comparing the two tips directly would also count
/// whatever `base` gained in the meantime.
fn changed_files(root: &Path, base: &str, head: &str) -> Result<Vec<String>> {
    let output = git_cmd_isolated(root)
        .args([
            "diff",
            "--merge-base",
            "--name-only",
            "-z",
            base,
            head,
            "--",
        ])
        .output()?;
    if !output.status.success() {
        anyhow::bail!(
            "git diff --merge-base --name-only -z {base} {head} failed: {}",
            String::from_utf8_lossy(&output.stderr).trim()
        );
    }
    Ok(output
        .stdout
        .split(|&b| b == 0)
        .filter(|s| !s.is_empty())
        .map(|s| String::from_utf8_lossy(s).trim().replace('\\', "/"))
        .filter(|s| !s.is_empty())
        .collect())
}

pub(super) fn handle_pr_impact_and_dod(
    root: &Path,
    args: &DocsAuditArgs,
    is_pr_impact: bool,
    is_dod: bool,
    out: &mut dyn std::io::Write,
) -> Result<()> {
    let changed: Vec<String> = if args.dry_run {
        vec![
            "crates/vox-cli/src/main.rs".to_string(),
            "contracts/cli/command-registry.yaml".to_string(),
        ]
    } else {
        let base = args.diff_base.as_deref().unwrap_or("HEAD~1");
        let head = args.diff_head.as_deref().unwrap_or("HEAD");
        if base.is_empty() || head.is_empty() || base.starts_with('-') || head.starts_with('-') {
            anyhow::bail!("invalid git diff ref(s): base={base:?}, head={head:?}");
        }
        changed_files(root, base, head)?
    };

    if is_pr_impact {
        let ledger_path = root.join("contracts/reports/docs-freshness/ledger.v1.json");
        let ledger = vox_doc_pipeline::claims::FreshnessLedger::load_from_file(&ledger_path)
            .unwrap_or_default();
        let index = vox_doc_pipeline::claims::ReverseIndex::build(&ledger);
        let mut report = index.query_impact(&changed, &ledger);
        let blast = vox_doc_pipeline::pipeline::openwiki_heal::resolve_blast_radius(root, &changed);
        report.merge_ast_blast_radius(&blast, &ledger);

        if let Some(ref out_path) = args.diff_out {
            let full_out = if out_path.is_absolute() {
                out_path.clone()
            } else {
                root.join(out_path)
            };
            if let Some(parent) = full_out.parent() {
                std::fs::create_dir_all(parent)?;
            }
            std::fs::write(&full_out, &report.markdown_comment)?;
            eprintln!("Wrote PR impact report to {}", full_out.display());
        } else {
            writeln!(out, "{}", report.markdown_comment)?;
        }
    }

    if is_dod {
        let warnings = vox_doc_pipeline::claims::check_definition_of_done(&changed);
        if warnings.is_empty() {
            writeln!(
                out,
                "\n✅ Docs Definition-of-Done PASSED: All modified contracts/registries have documentation updates."
            )?;
        } else {
            eprintln!(
                "\n⚠️ Docs Definition-of-Done Warnings ({}):",
                warnings.len()
            );
            for w in &warnings {
                eprintln!("  • [{}] {} — {}", w.rule_id, w.trigger_file, w.message);
            }
        }
    }

    Ok(())
}

pub(super) fn write_audit_findings_and_metrics(
    root: &Path,
    findings: &[vox_doc_pipeline::claims::RealityAuditFinding],
    pages_scanned: usize,
    total_mentions: usize,
    resolved_count: usize,
) -> Result<()> {
    let findings_path = root.join("contracts/reports/docs-freshness/findings.v1.json");
    let metrics_path = root.join("contracts/reports/docs-freshness/metrics.v1.json");

    let mut sorted_findings = findings.to_vec();
    sorted_findings.sort_by(|a, b| {
        let pa = a.doc_paths.first().map(|s| s.as_str()).unwrap_or("");
        let pb = b.doc_paths.first().map(|s| s.as_str()).unwrap_or("");
        let fa = a.fingerprint.as_deref().unwrap_or(&a.id);
        let fb = b.fingerprint.as_deref().unwrap_or(&b.id);
        (pa, fa).cmp(&(pb, fb))
    });
    let file_record = vox_doc_pipeline::claims::FindingsFile {
        schema_version: 1,
        findings: sorted_findings.clone(),
    };
    let wrote_findings = write_json_if_changed(&findings_path, &file_record)?;

    let metrics = vox_doc_pipeline::claims::compute_metrics(
        &sorted_findings,
        pages_scanned,
        total_mentions,
        resolved_count,
    );
    let wrote_metrics = write_json_if_changed(&metrics_path, &metrics)?;
    if wrote_findings || wrote_metrics {
        eprintln!(
            "Updated findings at {} and metrics at {}",
            findings_path.display(),
            metrics_path.display()
        );
    } else {
        eprintln!("Reality audit findings and metrics unchanged");
    }
    Ok(())
}

pub(super) fn handle_prune_report(
    root: &Path,
    resolved: &[vox_doc_pipeline::claims::ResolvedMention],
    prune_out: Option<&Path>,
) -> Result<()> {
    let prune_report = vox_doc_pipeline::claims::generate_prune_report(root, resolved)?;
    println!("\n=== Documentation Prune Report ===");
    println!(
        "Total pages evaluated:    {}",
        prune_report.total_pages_scanned
    );
    for (disp, count) in &prune_report.count_by_disposition {
        println!("  {:<20} {}", disp, count);
    }
    println!("Topic clusters detected:  {}", prune_report.clusters.len());

    if let Some(out_path) = prune_out {
        let full_out = if out_path.is_absolute() {
            out_path.to_path_buf()
        } else {
            root.join(out_path)
        };
        if let Some(parent) = full_out.parent() {
            std::fs::create_dir_all(parent)?;
        }

        if full_out.extension().and_then(|s| s.to_str()) == Some("json") {
            let json_data = serde_json::to_string_pretty(&prune_report)?;
            std::fs::write(&full_out, json_data)?;
            eprintln!("Prune report JSON written to {}", full_out.display());
        } else {
            let mut md = String::new();
            md.push_str("---\n");
            md.push_str("title: \"Documentation Corpus Prune Report\"\n");
            md.push_str("description: \"Evidence-based prune dispositions for all pages in the Vox documentation corpus.\"\n");
            md.push_str("category: \"Architecture SSOTs\"\n");
            md.push_str("status: \"current\"\n");
            md.push_str("---\n\n");
            md.push_str("# Documentation Corpus Prune Report\n\n");
            md.push_str(&format!(
                "- **Total Pages Scanned**: {}\n",
                prune_report.total_pages_scanned
            ));
            for (disp, count) in &prune_report.count_by_disposition {
                md.push_str(&format!("- **{}**: {}\n", disp, count));
            }
            md.push_str(&format!(
                "- **Topic Clusters**: {}\n\n",
                prune_report.clusters.len()
            ));
            md.push_str("## Page Dispositions\n\n");
            md.push_str("| Page | Category | Status | Disposition | Dead Mentions | Inbound Links | Age (days) | Rationale |\n");
            md.push_str("|---|---|---|---|---|---|---|---|\n");
            for p in &prune_report.pages {
                md.push_str(&format!(
                    "| `{}` | {} | {} | **{:?}** | {} | {} | {} | {} |\n",
                    p.relative_path,
                    p.category,
                    p.status,
                    p.recommended_disposition,
                    p.dead_mentions_count,
                    p.inbound_links_count,
                    p.days_since_substantive_edit,
                    p.disposition_rationale
                ));
            }
            std::fs::write(&full_out, md)?;
            eprintln!("Prune report Markdown written to {}", full_out.display());
        }
    }
    Ok(())
}

pub(super) fn handle_check_drift(
    root: &Path,
    findings: &[vox_doc_pipeline::claims::RealityAuditFinding],
    structured_fmt: bool,
    out: &mut dyn std::io::Write,
) -> Result<()> {
    let baseline_path = root.join("contracts/reports/docs-freshness/baseline.v1.json");
    let ratchet_path = root.join("contracts/reports/docs-freshness/corpus-ratchet.v1.json");
    let suppressions_path = root.join("contracts/reports/docs-freshness/suppressions.v1.json");

    let baseline = vox_doc_pipeline::claims::BaselineFile::load_from_file(&baseline_path)
        .map_err(|e| anyhow::anyhow!(e))?;
    let corpus_ratchet = vox_doc_pipeline::claims::CorpusRatchetFile::load_from_file(&ratchet_path)
        .map_err(|e| anyhow::anyhow!(e))?;
    let suppressions =
        vox_doc_pipeline::claims::SuppressionsFile::load_from_file(&suppressions_path)
            .map_err(|e| anyhow::anyhow!(e))?;

    let today = chrono::Utc::now().date_naive();
    let result = if ratchet_path.is_file() {
        vox_doc_pipeline::claims::evaluate_corpus_ratchet_in_repo(
            root,
            findings,
            &baseline,
            &corpus_ratchet,
            &suppressions,
            today,
        )
    } else {
        vox_doc_pipeline::claims::evaluate_drift_gate(findings, &baseline, &suppressions, today)
    };

    if !result.passed {
        eprintln!("\n❌ Documentation Drift Gate FAILED");
        if !result.expired_suppression_errors.is_empty() {
            eprintln!("\nExpired or Invalid Suppressions:");
            for err in &result.expired_suppression_errors {
                eprintln!("  • {}", err);
            }
        }
        if !result.new_deficits.is_empty() {
            eprintln!("\nNew Unsuppressed Corpus Deficits:");
            for f in &result.new_deficits {
                eprintln!(
                    "  • [{}] {} in {} — {}",
                    f.priority_band,
                    f.id,
                    f.doc_paths.first().map(|s| s.as_str()).unwrap_or("?"),
                    f.recommended_action
                );
            }
        }
        eprintln!(
            "\nActive ratcheted/baselined deficits: {}, Resolved deficits: {}",
            result.active_baselined_count, result.resolved_baselined_count
        );
        anyhow::bail!(
            "Drift gate failed with {} new deficits",
            result.new_deficits.len()
        );
    }

    if structured_fmt {
        eprintln!("\n✅ Documentation Drift Gate PASSED");
        eprintln!(
            "Active ratcheted/baselined deficits: {}, Resolved: {}, Expired suppressions: 0",
            result.active_baselined_count, result.resolved_baselined_count
        );
    } else {
        writeln!(out, "\n✅ Documentation Drift Gate PASSED")?;
        writeln!(
            out,
            "Active ratcheted/baselined deficits: {}, Resolved: {}, Expired suppressions: 0",
            result.active_baselined_count, result.resolved_baselined_count
        )?;
    }
    Ok(())
}

#[cfg(test)]
mod changed_files_tests {
    use super::*;

    #[test]
    fn what_base_gained_later_is_not_counted() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path();
        let git = |args: &[&str]| {
            let out = git_cmd_isolated(root).args(args).output().unwrap();
            assert!(out.status.success(), "git {args:?}");
        };
        let commit = |file: &str| {
            std::fs::write(root.join(file), file).unwrap();
            git(&["add", "."]);
            git(&["commit", "-qm", file]);
        };
        git(&["init", "-qb", "main"]);
        git(&["config", "user.name", "Test"]);
        git(&["config", "user.email", "test@example.com"]);
        git(&["config", "commit.gpgsign", "false"]);
        commit("start");
        git(&["switch", "-qc", "pr"]);
        commit("mine");
        git(&["switch", "-q", "main"]);
        commit("theirs");
        assert_eq!(changed_files(root, "main", "pr").unwrap(), ["mine"]);
    }
}
