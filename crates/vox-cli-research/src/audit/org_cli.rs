//! CLI handlers for `--consolidate-duplicates`, `--triage-lifecycle`, and `--ratchet-report`
//! (`ORG-01..03`).

use anyhow::{Context, Result};
use std::path::Path;

pub(super) fn handle_consolidate_duplicates(
    root: &Path,
    format: &str,
    dry_run: bool,
) -> Result<(
    Vec<vox_doc_pipeline::claims::ClusterConsolidationPlan>,
    bool,
    String,
)> {
    let clusters = vox_doc_pipeline::claims::discover_duplicate_clusters(root)
        .map_err(|e| anyhow::anyhow!(e))?;
    let redirects_path = root.join("docs-astro/public/_redirects");
    let existing_redirects = if redirects_path.is_file() {
        std::fs::read_to_string(&redirects_path)
            .with_context(|| format!("read {}", redirects_path.display()))?
    } else {
        String::new()
    };
    let plans = vox_doc_pipeline::claims::plan_verified_duplicate_consolidation(
        root,
        &clusters,
        &existing_redirects,
    )
    .map_err(|e| anyhow::anyhow!(e))?;
    let updated = if dry_run {
        false
    } else {
        vox_doc_pipeline::claims::write_consolidated_redirects(root, &plans)
            .map_err(|e| anyhow::anyhow!(e))?
    };
    let redirects = vox_doc_pipeline::claims::render_redirects_block(&plans);

    let rendered = match format {
        "json" => serde_json::to_string_pretty(&serde_json::json!({
            "schema_version": 1,
            "dry_run": dry_run,
            "updated": updated,
            "cluster_count": plans.len(),
            "plans": plans,
            "redirects": redirects,
        }))?,
        "jsonl" => {
            let mut lines = Vec::with_capacity(plans.len());
            for plan in &plans {
                let rec = serde_json::json!({
                    "schema_version": 1,
                    "discriminator": "duplicate_consolidation_cluster",
                    "dry_run": dry_run,
                    "updated": updated,
                    "plan": plan,
                });
                lines.push(serde_json::to_string(&rec)?);
            }
            lines.join("\n")
        }
        _ => format!(
            "Consolidated {} duplicate cluster(s) (dry_run={}, updated={}):\n{}",
            plans.len(),
            dry_run,
            updated,
            redirects
        ),
    };
    Ok((plans, updated, rendered))
}

pub(super) fn handle_triage_lifecycle(
    root: &Path,
    format: &str,
    apply: bool,
    dry_run: bool,
    min_age_days: u64,
) -> Result<(
    vox_doc_pipeline::claims::LifecycleTriageReport,
    Vec<String>,
    String,
)> {
    let registry = vox_doc_pipeline::claims::GroundTruthRegistry::load(root)?;
    let report = vox_doc_pipeline::claims::lifecycle::triage_corpus_lifecycle_with_min_age(
        root,
        &registry,
        min_age_days,
    )
    .map_err(|e| anyhow::anyhow!(e))?;
    let will_apply = apply && !dry_run;
    let demoted_files = if will_apply {
        vox_doc_pipeline::claims::apply_lifecycle_demotions(root, &report)
            .map_err(|e| anyhow::anyhow!(e))?
    } else {
        Vec::new()
    };

    let rendered = match format {
        "json" => {
            let mut value = serde_json::to_value(&report)?;
            if let Some(obj) = value.as_object_mut() {
                obj.insert("applied".to_string(), serde_json::json!(will_apply));
                obj.insert(
                    "demoted_files".to_string(),
                    serde_json::json!(demoted_files),
                );
            }
            serde_json::to_string_pretty(&value)?
        }
        "jsonl" => {
            let mut lines = Vec::with_capacity(report.pages.len());
            for page in &report.pages {
                let rec = serde_json::json!({
                    "schema_version": report.schema_version,
                    "discriminator": "doc_lifecycle_triage",
                    "applied": will_apply,
                    "page": page,
                });
                lines.push(serde_json::to_string(&rec)?);
            }
            lines.join("\n")
        }
        _ => {
            let mut out = format!(
                "Lifecycle Triage{}: architecture={} (top_level={}), adr={}, demote_to_research={}, protected={}, protected_stale={}",
                if will_apply {
                    format!(" (applied {} file(s))", demoted_files.len())
                } else {
                    " (dry-run; re-run with --apply to write)".to_string()
                },
                report.architecture_files_scanned,
                report.architecture_top_level_scanned,
                report.adr_files_scanned,
                report.demote_to_research_count,
                report.protected_count,
                report.protected_stale_pages.len()
            );
            if !report.protected_stale_pages.is_empty() {
                out.push_str("\nProtected Stale Pages (manual replacement required):");
                for p in &report.protected_stale_pages {
                    out.push_str(&format!(
                        "\n  - {} (dead_mentions={}, protected_by={})",
                        p.doc_path,
                        p.dead_mentions_count,
                        p.protection_reasons.join(", ")
                    ));
                }
            }
            if !demoted_files.is_empty() {
                out.push_str("\nDemoted to status: \"research\":");
                for path in &demoted_files {
                    out.push_str(&format!("\n  - {path}"));
                }
            }
            out
        }
    };
    Ok((report, demoted_files, rendered))
}

pub(super) fn handle_ratchet_report(
    root: &Path,
    before_ratchet: &vox_doc_pipeline::claims::CorpusRatchetFile,
    findings: &[vox_doc_pipeline::claims::RealityAuditFinding],
    reader_baseline_len: usize,
    format: &str,
    out_path: Option<&Path>,
) -> Result<(vox_doc_pipeline::claims::RatchetBurndownReport, String)> {
    let report = vox_doc_pipeline::claims::compute_ratchet_burndown_report(
        root,
        before_ratchet,
        findings,
        reader_baseline_len,
    );
    let pretty_json = serde_json::to_string_pretty(&report)?;

    if let Some(dest) = out_path {
        let full_out = if dest.is_absolute() {
            dest.to_path_buf()
        } else {
            root.join(dest)
        };
        if let Some(parent) = full_out.parent() {
            std::fs::create_dir_all(parent)?;
        }
        std::fs::write(&full_out, &pretty_json)
            .with_context(|| format!("write ratchet report {}", full_out.display()))?;
        eprintln!("Wrote ratchet burn-down report to {}", full_out.display());
    }

    let rendered = match format {
        "json" => pretty_json,
        "jsonl" => {
            let mut lines = Vec::with_capacity(report.categories.len());
            for (category, stats) in &report.categories {
                let rec = serde_json::json!({
                    "schema_version": report.schema_version,
                    "discriminator": "ratchet_burndown_category",
                    "category": category,
                    "stats": stats,
                });
                lines.push(serde_json::to_string(&rec)?);
            }
            lines.join("\n")
        }
        _ => {
            let mut out = format!(
                "Corpus Ratchet Burn-Down (schema v{}): before={}, fixed_in_active_prose={}, demoted_or_excluded={}, remaining={}, baseline_reader_facing_deficits={}",
                report.schema_version,
                report.total_before,
                report.total_fixed_in_active_prose,
                report.total_demoted_or_excluded,
                report.total_remaining,
                report.baseline_reader_facing_deficits
            );
            for (category, stats) in &report.categories {
                out.push_str(&format!(
                    "\n  - {:<10} before={} fixed={} demoted_or_excluded={} remaining={}",
                    category,
                    stats.before,
                    stats.fixed_in_active_prose,
                    stats.demoted_or_excluded,
                    stats.remaining
                ));
            }
            out
        }
    };
    Ok((report, rendered))
}

#[cfg(test)]
mod phase_720_org_audit_tests {
    use super::super::docs_cli::{DocsAuditArgs, run_docs_audit_with_writer};
    use super::*;
    use clap::Parser;
    use vox_doc_pipeline::claims::{
        CorpusRatchetFile, GrandfatheredDeficit, generate_findings, scan_corpus,
    };

    #[derive(Parser)]
    struct TestCli {
        #[command(flatten)]
        docs: DocsAuditArgs,
    }

    #[test]
    fn consolidate_duplicates_cli_discovers_real_clusters_validates_disk_and_updates_redirects_idempotently()
     {
        let tmp = tempfile::tempdir().expect("tempdir");
        let root = tmp.path();

        let redirects_path = root.join("docs-astro/public/_redirects");
        std::fs::create_dir_all(redirects_path.parent().unwrap()).unwrap();
        let initial_redirects = "/archive/* /retired/ 301\n";
        std::fs::write(&redirects_path, initial_redirects).unwrap();

        std::fs::create_dir_all(root.join("docs/src/reference")).unwrap();
        std::fs::create_dir_all(root.join("docs/src/ref")).unwrap();
        std::fs::create_dir_all(root.join("docs/src/archive")).unwrap();
        std::fs::create_dir_all(root.join("docs/src/explanation")).unwrap();

        std::fs::write(
            root.join("docs/src/reference/env-vars.md"),
            "---\ntitle: \"Environment Variables\"\nstatus: \"current\"\n---\n\n# Environment Variables\n\nCanonical environment variable documentation for runtime configuration.\n",
        )
        .unwrap();
        std::fs::write(
            root.join("docs/src/ref/env-vars.md"),
            "---\ntitle: \"Environment Variables (redirect)\"\ndescription: \"Legacy filename\"\nstatus: \"legacy\"\n---\n\nMoved to [Environment Variables](../reference/env-vars.md).\n",
        )
        .unwrap();
        std::fs::write(
            root.join("docs/src/archive/env-vars.md"),
            "---\ntitle: \"Environment Variables\"\nstatus: \"deprecated\"\n---\n\nArchived environment variable notes.\n",
        )
        .unwrap();
        std::fs::write(
            root.join("docs/src/explanation/expl-security.md"),
            "---\ntitle: \"Vox Security Explanation\"\nstatus: \"current\"\n---\n\n# Security\n\nCapability sandboxing and secret handling architecture details.\n",
        )
        .unwrap();
        std::fs::write(
            root.join("docs/src/explanation/expl-memory-model.md"),
            "---\ntitle: \"Vox Memory Model Explanation\"\nstatus: \"current\"\n---\n\n# Memory Model\n\nOwnership regions, arenas, and deterministic drop semantics.\n",
        )
        .unwrap();

        let (plans1, updated1, json_out) =
            handle_consolidate_duplicates(root, "json", false).expect("first consolidation run");
        assert!(updated1, "first run must write _redirects");
        assert_eq!(
            plans1.len(),
            1,
            "expected exactly 1 real cluster: {plans1:?}"
        );
        let parsed_json: serde_json::Value =
            serde_json::from_str(&json_out).expect("valid consolidation json");
        assert_eq!(parsed_json["schema_version"], serde_json::json!(1));

        let redirects_after_1 = std::fs::read_to_string(&redirects_path).unwrap();
        assert!(
            redirects_after_1.contains("/archive/* /retired/ 301"),
            "existing rule must be preserved verbatim"
        );
        assert!(redirects_after_1.contains(vox_doc_pipeline::claims::MANAGED_REDIRECTS_START));
        assert!(redirects_after_1.contains(vox_doc_pipeline::claims::MANAGED_REDIRECTS_END));
        assert!(
            redirects_after_1.contains("/ref/env-vars/ /reference/env-vars/ 301"),
            "missing expected redirect in:\n{redirects_after_1}"
        );
        assert!(
            !redirects_after_1.contains("expl-security"),
            "unrelated expl-* doc must not appear:\n{redirects_after_1}"
        );
        assert!(
            !redirects_after_1.contains("/archive/env-vars"),
            "archive doc must not appear:\n{redirects_after_1}"
        );

        let (_plans2, updated2, jsonl_out) =
            handle_consolidate_duplicates(root, "jsonl", false).expect("second consolidation run");
        assert!(!updated2, "second run must be idempotent");
        let redirects_after_2 = std::fs::read_to_string(&redirects_path).unwrap();
        assert_eq!(redirects_after_1, redirects_after_2);
        let lines: Vec<&str> = jsonl_out.lines().filter(|l| !l.trim().is_empty()).collect();
        assert_eq!(lines.len(), 1);
        let row: serde_json::Value = serde_json::from_str(lines[0]).expect("valid jsonl row");
        assert_eq!(row["schema_version"], serde_json::json!(1));
        assert_eq!(
            row["discriminator"],
            serde_json::json!("duplicate_consolidation_cluster")
        );
    }

    #[test]
    fn triage_lifecycle_cli_respects_dry_run_vs_apply_and_emits_schema_v1_json_and_jsonl() {
        let tmp = tempfile::tempdir().expect("tempdir");
        let root = tmp.path();

        std::fs::create_dir_all(root.join("docs/src/architecture")).unwrap();
        std::fs::create_dir_all(root.join("docs/src/adr")).unwrap();
        std::fs::create_dir_all(root.join("docs/src/.well-known")).unwrap();

        std::fs::write(
            root.join("docs/src/architecture/layers.toml"),
            "# layers fixture\n",
        )
        .unwrap();
        std::fs::write(
            root.join("docs/src/.well-known/llms.txt"),
            "# Vox Docs\n\n- [Wire Format](https://voxlang.org/architecture/wire-format-v1-ssot/)\n",
        )
        .unwrap();
        let old_plan = "---\ntitle: \"Old Plan\"\nstatus: \"current\"\n---\n\n# Old Plan\n\nHistorical sprint plan.\n";
        let ssot = "---\ntitle: \"Wire Format SSOT\"\nstatus: \"current\"\n---\n\n# Wire Format\n\nActive SSOT.\n";
        let spike = "---\ntitle: \"ADR 014 Spike\"\nstatus: \"current\"\n---\n\n# Spike\n\nExploratory spike.\n";
        std::fs::write(
            root.join("docs/src/architecture/2026-05-08-old-plan.md"),
            old_plan,
        )
        .unwrap();
        std::fs::write(
            root.join("docs/src/architecture/wire-format-v1-ssot.md"),
            ssot,
        )
        .unwrap();
        std::fs::write(root.join("docs/src/adr/014-spike.md"), spike).unwrap();

        let (dry_report, dry_applied, dry_json) =
            handle_triage_lifecycle(root, "json", false, false, 0).expect("dry run triage");
        assert!(dry_applied.is_empty());
        assert_eq!(dry_report.demote_to_research_count, 2);
        let parsed_json: serde_json::Value =
            serde_json::from_str(&dry_json).expect("valid triage json");
        assert_eq!(parsed_json["schema_version"], serde_json::json!(1));
        assert_eq!(
            std::fs::read_to_string(root.join("docs/src/architecture/2026-05-08-old-plan.md"))
                .unwrap(),
            old_plan,
            "dry-run must not mutate files"
        );
        assert_eq!(
            std::fs::read_to_string(root.join("docs/src/adr/014-spike.md")).unwrap(),
            spike,
            "dry-run must not mutate files"
        );

        let (_apply_report, applied_files, jsonl_out) =
            handle_triage_lifecycle(root, "jsonl", true, false, 0).expect("apply triage");
        assert_eq!(applied_files.len(), 2);
        for line in jsonl_out.lines().filter(|l| !l.trim().is_empty()) {
            let v: serde_json::Value = serde_json::from_str(line).expect("valid triage jsonl");
            assert_eq!(v["schema_version"], serde_json::json!(1));
            assert_eq!(
                v["discriminator"],
                serde_json::json!("doc_lifecycle_triage")
            );
        }

        assert!(
            std::fs::read_to_string(root.join("docs/src/architecture/2026-05-08-old-plan.md"))
                .unwrap()
                .contains("status: \"research\"")
        );
        assert!(
            std::fs::read_to_string(root.join("docs/src/adr/014-spike.md"))
                .unwrap()
                .contains("status: \"research\"")
        );
        assert_eq!(
            std::fs::read_to_string(root.join("docs/src/architecture/wire-format-v1-ssot.md"))
                .unwrap(),
            ssot,
            "protected SSOT must remain untouched"
        );

        // Verify additive CLI flags coexist with Phases 717 and 718 flags
        let parsed = TestCli::try_parse_from([
            "docs",
            "--triage-lifecycle",
            "--min-age-days",
            "45",
            "--apply",
            "--ratchet-report",
            "--ratchet-before",
            "before.json",
            "--ratchet-report-out",
            "out.json",
            "--consolidate-duplicates",
            "--audit-golden-set",
            "--open-draft-prs",
        ])
        .expect("parse additive phase 720 flags");
        assert!(parsed.docs.triage_lifecycle);
        assert_eq!(parsed.docs.min_age_days, 45);
        assert!(parsed.docs.apply);
        assert!(parsed.docs.ratchet_report);
        assert!(parsed.docs.consolidate_duplicates);
        assert!(parsed.docs.audit_golden_set);
        assert!(parsed.docs.open_draft_prs);
    }

    #[test]
    fn ratchet_report_cli_writes_schema_v1_per_category_burndown_json() {
        let tmp = tempfile::tempdir().expect("tempdir");
        let root = tmp.path();

        std::fs::create_dir_all(root.join("docs/src/architecture")).unwrap();
        std::fs::write(
            root.join("README.md"),
            "# Vox\n\nUse `vox-package` for packages.\n",
        )
        .unwrap();
        std::fs::write(
            root.join("docs/src/architecture/2026-05-08-old-plan.md"),
            "---\ntitle: \"Old Plan\"\nstatus: \"research\"\n---\n\n# Old Plan\n\nHistorical `vox-pm`.\n",
        )
        .unwrap();

        let resolved = scan_corpus(root, None).expect("scan temp corpus");
        let findings = generate_findings(&resolved);

        let before = CorpusRatchetFile {
            schema_version: 1,
            generated_at: "2026-12-26T00:00:00Z".to_string(),
            deficits: vec![
                GrandfatheredDeficit {
                    fingerprint: "fp-readme-vox-pm".to_string(),
                    page_path: "README.md".to_string(),
                    raw_text: "vox-pm".to_string(),
                },
                GrandfatheredDeficit {
                    fingerprint: "fp-old-plan-vox-pm".to_string(),
                    page_path: "docs/src/architecture/2026-05-08-old-plan.md".to_string(),
                    raw_text: "vox-pm".to_string(),
                },
            ],
        };

        let out_path = root.join("contracts/reports/docs-freshness/burndown.v1.json");
        let (report, rendered) =
            handle_ratchet_report(root, &before, &findings, 0, "json", Some(&out_path))
                .expect("ratchet report");
        assert_eq!(report.schema_version, 1);
        assert_eq!(report.baseline_reader_facing_deficits, 0);

        let file_json: serde_json::Value =
            serde_json::from_str(&std::fs::read_to_string(&out_path).expect("read out_path"))
                .expect("valid json file");
        let stdout_json: serde_json::Value =
            serde_json::from_str(&rendered).expect("valid stdout json");
        assert_eq!(file_json, stdout_json);
        assert_eq!(file_json["schema_version"], serde_json::json!(1));
        assert_eq!(
            file_json["baseline_reader_facing_deficits"],
            serde_json::json!(0)
        );
        for key in ["README", "adr", "dated", "arch-other", "other"] {
            assert!(
                file_json["categories"].get(key).is_some(),
                "missing category key `{key}` in {file_json}"
            );
        }
    }

    #[test]
    fn run_docs_audit_ratchet_report_json_emits_single_valid_json_and_runs_triage_before_scan() {
        let tmp = tempfile::tempdir().expect("tempdir");
        let root = tmp.path();

        std::fs::create_dir_all(root.join("docs/src/architecture")).unwrap();
        std::fs::create_dir_all(root.join("contracts/reports/docs-freshness")).unwrap();

        std::fs::write(
            root.join("docs/src/architecture/2026-05-08-old-plan.md"),
            "---\ntitle: \"Old Plan\"\nstatus: \"current\"\n---\n\n# Old Plan\n\nUse `vox-pm`.\n",
        )
        .unwrap();

        let initial_resolved = scan_corpus(root, None).expect("initial scan");
        let initial_findings = generate_findings(&initial_resolved);
        assert!(
            !initial_findings.is_empty(),
            "expected live finding before lifecycle triage"
        );
        let before = CorpusRatchetFile {
            schema_version: 1,
            generated_at: "2026-12-26T00:00:00Z".to_string(),
            deficits: initial_findings
                .iter()
                .map(|f| GrandfatheredDeficit {
                    fingerprint: f.fingerprint.clone().unwrap_or_else(|| f.id.clone()),
                    page_path: f.doc_paths.first().cloned().unwrap_or_default(),
                    raw_text: f.claim_ids.first().cloned().unwrap_or_default(),
                })
                .collect(),
        };
        let ratchet_path = root.join("contracts/reports/docs-freshness/corpus-ratchet.v1.json");
        before.save_to_file(&ratchet_path).unwrap();

        // 1. Standalone `--ratchet-report --format json` prints a single valid JSON document (no duplicate FindingsFile)
        let parsed_single =
            TestCli::try_parse_from(["docs", "--ratchet-report", "--format", "json"])
                .expect("parse single ratchet-report");
        let mut buf_single = Vec::new();
        run_docs_audit_with_writer(root, &parsed_single.docs, &mut buf_single)
            .expect("run_docs_audit --ratchet-report --format json");
        let stdout_single = String::from_utf8(buf_single).expect("utf8 stdout");
        let parsed_json: serde_json::Value =
            serde_json::from_str(&stdout_single).unwrap_or_else(|e| {
                panic!("expected single valid JSON document, got error {e}:\n{stdout_single}")
            });
        assert_eq!(parsed_json["schema_version"], serde_json::json!(1));
        assert!(parsed_json.get("categories").is_some());
        assert!(
            parsed_json.get("findings").is_none(),
            "FindingsFile must not leak into --ratchet-report --format json"
        );

        // 2. Combined `--triage-lifecycle --apply --tighten-baseline --ratchet-report --format json`
        // runs triage BEFORE scan_corpus so the demoted file is reflected in the same run
        let parsed_combo = TestCli::try_parse_from([
            "docs",
            "--triage-lifecycle",
            "--apply",
            "--tighten-baseline",
            "--ratchet-report",
            "--format",
            "json",
        ])
        .expect("parse combined flags");
        let mut buf_combo = Vec::new();
        run_docs_audit_with_writer(root, &parsed_combo.docs, &mut buf_combo)
            .expect("run combined triage + tighten + ratchet-report");
        let stdout_combo = String::from_utf8(buf_combo).expect("utf8 combo stdout");
        let combo_json: serde_json::Value =
            serde_json::from_str(&stdout_combo).unwrap_or_else(|e| {
                panic!("expected single valid JSON on combined run, got {e}:\n{stdout_combo}")
            });
        assert_eq!(
            combo_json["total_remaining"],
            serde_json::json!(0),
            "triage must run before scan_corpus so demoted file has 0 remaining deficits: {combo_json}"
        );
        assert!(
            combo_json["total_demoted_or_excluded"]
                .as_u64()
                .unwrap_or(0)
                >= 1,
            "expected demoted_or_excluded >= 1: {combo_json}"
        );
    }
}
