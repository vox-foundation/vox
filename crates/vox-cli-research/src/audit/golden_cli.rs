//! CLI handlers for `--audit-golden-set` and `--attest-golden-set` (`BENCH-01..03`).

use anyhow::{Result, anyhow, bail};
use std::path::Path;

pub(super) fn handle_audit_golden_set(
    root: &Path,
    eval_path: &Path,
    format: &str,
    packet_out: Option<&Path>,
) -> Result<(
    vox_doc_pipeline::claims::golden_mine::GoldenSetAuditReport,
    String,
)> {
    let registry = vox_doc_pipeline::claims::GroundTruthRegistry::load(root)?;
    let report =
        vox_doc_pipeline::claims::golden_mine::audit_golden_set_v2(eval_path, root, &registry)?;

    if let Some(out_path) = packet_out {
        let full_out = if out_path.is_absolute() {
            out_path.to_path_buf()
        } else {
            root.join(out_path)
        };
        if let Some(parent) = full_out.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let packet_md =
            vox_doc_pipeline::claims::golden_mine::render_human_review_packet_markdown(&report);
        std::fs::write(&full_out, packet_md)?;
        eprintln!("Wrote human review packet to {}", full_out.display());
    }

    let rendered = match format {
        "json" => serde_json::to_string_pretty(&report)?,
        "jsonl" => {
            let mut lines = Vec::with_capacity(report.cases.len());
            for c in &report.cases {
                let rec = serde_json::json!({
                    "schema_version": report.schema_version,
                    "discriminator": "golden_set_case_audit",
                    "case": c,
                });
                lines.push(serde_json::to_string(&rec)?);
            }
            lines.join("\n")
        }
        _ => {
            let mut out = format!(
                "Golden Drift Audit v2: total={}, clean_verified={} (drift={}, benign={}), flagged_stale={}, flagged_mislabeled={}, flagged_ambiguous={}, projected_precision={:.1}%, projected_fpr={:.1}%",
                report.total_cases,
                report.clean_verified_count,
                report.verified_drift_count,
                report.verified_benign_count,
                report.flagged_stale_count,
                report.flagged_mislabeled_count,
                report.flagged_ambiguous_count,
                report.projected_human_precision * 100.0,
                report.projected_human_fpr * 100.0
            );
            let flagged: Vec<_> = report
                .cases
                .iter()
                .filter(|c| {
                    c.status
                        != vox_doc_pipeline::claims::golden_mine::GoldenCaseAuditStatus::CleanVerified
                })
                .collect();
            if !flagged.is_empty() {
                out.push_str("\nFlagged / Withheld Cases:");
                for c in flagged {
                    out.push_str(&format!(
                        "\n  - {} [{:?}] ({}, {}): {}",
                        c.id,
                        c.status,
                        c.label,
                        c.doc_path,
                        c.reasons.join("; ")
                    ));
                }
            }
            out
        }
    };

    Ok((report, rendered))
}

pub(super) fn handle_attest_golden_set(
    root: &Path,
    eval_path: &Path,
    reviewer: Option<&str>,
    approve_verified: bool,
    approve_ids: &[String],
    exclude_ids: &[String],
    dry_run: bool,
) -> Result<(
    vox_doc_pipeline::claims::golden_mine::GoldenMetricsV2,
    usize,
)> {
    let reviewer_stamp = reviewer.ok_or_else(|| {
        anyhow!("--golden-reviewer <human:handle-YYYY-MM-DD> is required with --attest-golden-set")
    })?;
    if !vox_doc_pipeline::claims::golden_mine::is_valid_human_reviewer_stamp(reviewer_stamp) {
        bail!(
            "invalid --golden-reviewer `{reviewer_stamp}`: expected `human:<handle>-<YYYY-MM-DD>` with non-agent/non-bot handle"
        );
    }

    let registry = vox_doc_pipeline::claims::GroundTruthRegistry::load(root)?;
    let report =
        vox_doc_pipeline::claims::golden_mine::audit_golden_set_v2(eval_path, root, &registry)?;

    let mut approved: std::collections::BTreeSet<String> = std::collections::BTreeSet::new();
    if approve_verified {
        for c in &report.cases {
            if c.status
                == vox_doc_pipeline::claims::golden_mine::GoldenCaseAuditStatus::CleanVerified
            {
                approved.insert(c.id.clone());
            }
        }
    }
    for id in approve_ids {
        let trimmed = id.trim();
        if !trimmed.is_empty() {
            approved.insert(trimmed.to_string());
        }
    }
    for id in exclude_ids {
        let trimmed = id.trim();
        if !trimmed.is_empty() {
            approved.remove(trimmed);
        }
    }
    if approved.is_empty() {
        bail!("no case IDs selected for attestation; pass --approve-verified or --approve-ids");
    }

    if dry_run {
        let status_by_id: std::collections::HashMap<&str, _> = report
            .cases
            .iter()
            .map(|c| (c.id.as_str(), c.status))
            .collect();
        for id in &approved {
            let Some(&status) = status_by_id.get(id.as_str()) else {
                bail!(
                    "approved case ID `{id}` not found in {}",
                    eval_path.display()
                );
            };
            if matches!(
                status,
                vox_doc_pipeline::claims::golden_mine::GoldenCaseAuditStatus::FlaggedStale
                    | vox_doc_pipeline::claims::golden_mine::GoldenCaseAuditStatus::FlaggedMislabeled
            ) {
                bail!(
                    "refusing to apply human attestation to flagged case `{id}` (audit status: {status:?})"
                );
            }
        }
        let metrics =
            vox_doc_pipeline::claims::golden_mine::evaluate_golden_set_v2(eval_path, &registry)?;
        return Ok((metrics, approved.len()));
    }

    let metrics = vox_doc_pipeline::claims::golden_mine::apply_human_attestation(
        eval_path,
        root,
        &registry,
        reviewer_stamp,
        &approved,
    )?;
    Ok((metrics, approved.len()))
}

#[cfg(test)]
mod phase_718_golden_audit_tests {
    use super::super::DocsAuditArgs;
    use super::*;
    use clap::Parser;
    use vox_doc_pipeline::claims::golden_mine::{
        GoldenCaseAuditStatus, MIN_HUMAN_REVIEWED_CASES, evaluate_golden_set_v2,
    };

    #[derive(Parser)]
    struct TestCli {
        #[command(flatten)]
        docs: DocsAuditArgs,
    }

    fn repo_root_for_tests() -> &'static Path {
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .parent()
            .unwrap()
            .parent()
            .unwrap()
    }

    #[test]
    fn audit_golden_set_renders_json_jsonl_and_markdown_packet_without_mutating_dataset() {
        let root = repo_root_for_tests();
        let eval_path = root.join("contracts/reports/docs-freshness/golden-drift-eval-set.v2.json");
        let before_bytes = std::fs::read(&eval_path).expect("read eval set before");
        let registry = vox_doc_pipeline::claims::GroundTruthRegistry::load(root).expect("registry");
        let before_metrics = evaluate_golden_set_v2(&eval_path, &registry).expect("eval before");
        let tmp = tempfile::tempdir().expect("tempdir");
        let packet_path = tmp.path().join("718-HUMAN-REVIEW-PACKET.md");

        let (report_text, text_out) =
            handle_audit_golden_set(root, &eval_path, "text", Some(&packet_path))
                .expect("text audit");
        assert_eq!(report_text.schema_version, 1);
        assert!(text_out.contains("Golden Drift Audit v2"));

        let (_, json_out) =
            handle_audit_golden_set(root, &eval_path, "json", None).expect("json audit");
        let parsed_json: serde_json::Value =
            serde_json::from_str(&json_out).expect("valid json report");
        assert_eq!(parsed_json["schema_version"], serde_json::json!(1));

        let (_, jsonl_out) =
            handle_audit_golden_set(root, &eval_path, "jsonl", None).expect("jsonl audit");
        let lines: Vec<&str> = jsonl_out.lines().filter(|l| !l.trim().is_empty()).collect();
        assert_eq!(lines.len(), report_text.total_cases);
        for line in lines {
            let v: serde_json::Value = serde_json::from_str(line).expect("valid jsonl line");
            assert_eq!(v["schema_version"], serde_json::json!(1));
            assert_eq!(
                v["discriminator"],
                serde_json::json!("golden_set_case_audit")
            );
        }

        let packet_md = std::fs::read_to_string(&packet_path).expect("packet written");
        assert!(
            packet_md.contains("GD2-2079"),
            "packet must list flagged GD2-2079"
        );
        let verified_count = report_text
            .cases
            .iter()
            .filter(|c| c.status == GoldenCaseAuditStatus::CleanVerified)
            .count();
        assert!(verified_count >= MIN_HUMAN_REVIEWED_CASES);
        for c in report_text
            .cases
            .iter()
            .filter(|c| c.status == GoldenCaseAuditStatus::CleanVerified)
        {
            assert!(
                packet_md.contains(&c.computed_case_sha256),
                "packet missing sha256 for {}",
                c.id
            );
        }

        let after_bytes = std::fs::read(&eval_path).expect("read eval set after");
        assert_eq!(
            before_bytes, after_bytes,
            "audit_golden_set must not mutate golden-drift-eval-set.v2.json"
        );
        let metrics = evaluate_golden_set_v2(&eval_path, &registry).expect("eval");
        assert_eq!(
            metrics.human_reviewed, before_metrics.human_reviewed,
            "audit_golden_set must not mutate human_reviewed count"
        );
        for c in report_text.cases.iter() {
            if c.reviewed_by.starts_with("human:") {
                assert!(
                    vox_doc_pipeline::claims::golden_mine::is_valid_human_reviewer_stamp(
                        &c.reviewed_by
                    )
                );
            }
        }

        // Verify additive CLI flags coexist with Phase 717 flags
        let parsed = TestCli::try_parse_from([
            "docs",
            "--audit-golden-set",
            "--audit-packet-out",
            "out.md",
            "--attest-golden-set",
            "--golden-reviewer",
            "human:alice-2026-12-25",
            "--approve-verified",
            "--exclude-ids",
            "GD2-0099",
            "--open-draft-prs",
            "--sync-bot-metrics",
        ])
        .expect("parse additive flags");
        assert!(parsed.docs.audit_golden_set);
        assert!(parsed.docs.attest_golden_set);
        assert!(parsed.docs.open_draft_prs);
        assert!(parsed.docs.sync_bot_metrics);
    }

    #[test]
    fn attest_golden_set_handler_enforces_human_reviewer_guard_and_exclude_ids_on_temp_copy() {
        let root = repo_root_for_tests();
        let src_eval = root.join("contracts/reports/docs-freshness/golden-drift-eval-set.v2.json");
        let tmp = tempfile::tempdir().expect("tempdir");
        let temp_eval = tmp.path().join("golden-drift-eval-set.v2.json");
        let raw_src = std::fs::read_to_string(&src_eval).expect("read src eval set");
        let mut src_set: vox_doc_pipeline::claims::golden_mine::GoldenSetV2 =
            serde_json::from_str(&raw_src).expect("parse src eval set");
        for c in &mut src_set.cases {
            if c.reviewed_by.starts_with("human:") {
                c.reviewed_by = "agent:reset-for-test".to_string();
                c.case_sha256 = None;
            }
        }
        std::fs::write(
            &temp_eval,
            serde_json::to_string_pretty(&src_set).expect("serialize temp eval"),
        )
        .expect("write reset temp eval");

        assert!(
            handle_attest_golden_set(
                root,
                &temp_eval,
                Some("agent:claude-2026-12-25"),
                true,
                &[],
                &[],
                false,
            )
            .is_err()
        );
        assert!(
            handle_attest_golden_set(
                root,
                &temp_eval,
                Some("human:handle"),
                true,
                &[],
                &[],
                false,
            )
            .is_err()
        );

        let exclude = vec!["GD2-0099".to_string()];
        let (metrics, selected) = handle_attest_golden_set(
            root,
            &temp_eval,
            Some("human:alice-2026-12-25"),
            true,
            &[],
            &exclude,
            false,
        )
        .expect("attest verified excluding GD2-0099");

        assert!(selected >= MIN_HUMAN_REVIEWED_CASES);
        assert_eq!(metrics.human_reviewed, selected);
        assert!(
            metrics.eligible_for_bot_promotion,
            "attested verified subset must unlock bot promotion: {metrics:?}"
        );

        let raw = std::fs::read_to_string(&temp_eval).expect("read attested copy");
        let set: vox_doc_pipeline::claims::golden_mine::GoldenSetV2 =
            serde_json::from_str(&raw).expect("parse attested copy");
        let gd99 = set
            .cases
            .iter()
            .find(|c| c.id == "GD2-0099")
            .expect("GD2-0099");
        assert!(
            !gd99.reviewed_by.starts_with("human:"),
            "excluded GD2-0099 must not be stamped"
        );
    }
}
