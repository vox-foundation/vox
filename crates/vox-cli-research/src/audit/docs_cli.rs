//! CLI arguments and orchestration for `vox audit docs`.

use anyhow::Result;
use std::path::{Path, PathBuf};

use super::{docs_handlers, docs_ledger, docs_openwiki, org_cli};

/// Arguments for `vox audit docs`.
#[derive(clap::Args, Debug, Clone)]
pub struct DocsAuditArgs {
    /// Format of findings output: text (human summary), json, or jsonl.
    #[arg(long, default_value = "text")]
    pub format: String,

    /// Generate prune report for the documentation corpus.
    #[arg(long)]
    pub prune_report: bool,

    /// Write machine-generated findings to contracts/reports/docs-freshness/findings.v1.json and update metrics.
    #[arg(long)]
    pub write_findings: bool,

    /// Hand-labelled evaluation sample path for false-positive rate calculation.
    #[arg(long)]
    pub eval_sample: Option<PathBuf>,

    /// Filter scan to specific relative doc paths.
    #[arg(long)]
    pub paths: Option<Vec<PathBuf>>,

    /// Output destination file for prune report (markdown or json).
    #[arg(long)]
    pub prune_out: Option<PathBuf>,

    /// Update or generate contracts/reports/docs-freshness/ledger.v1.json.
    #[arg(long)]
    pub update_ledger: bool,

    /// Check drift gate against baseline and suppressions.
    #[arg(long)]
    pub check_drift: bool,

    /// Tighten baseline by removing deficits that are no longer present.
    #[arg(long)]
    pub tighten_baseline: bool,

    /// Generate or initialize contracts/reports/docs-freshness/baseline.v1.json.
    #[arg(long)]
    pub generate_baseline: bool,

    /// Seed or refresh contracts/reports/docs-freshness/corpus-ratchet.v1.json across all active docs while keeping baseline.v1.json empty.
    #[arg(long)]
    pub seed_corpus_ratchet: bool,

    /// Re-attest a documentation page against HEAD commit in the Freshness Ledger.
    #[arg(long)]
    pub attest: Option<PathBuf>,

    /// Subcommand action for docs audit: pr-impact or dod.
    #[arg(value_name = "ACTION")]
    pub action: Option<String>,

    /// Generate PR impact comment for reader-facing documentation affected by code changes.
    #[arg(long)]
    pub pr_impact: bool,

    /// Evaluate Docs Definition-of-Done rules for modified contracts and registries.
    #[arg(long)]
    pub dod: bool,

    /// Git base reference for PR diff (e.g. origin/main or commit SHA).
    #[arg(long)]
    pub diff_base: Option<String>,

    /// Git head reference for PR diff (e.g. HEAD or commit SHA).
    #[arg(long)]
    pub diff_head: Option<String>,

    /// Destination file for PR impact markdown output.
    #[arg(long)]
    pub diff_out: Option<PathBuf>,

    /// Dry run mode using synthetic or representative sample.
    #[arg(long)]
    pub dry_run: bool,

    /// Run scheduled/advisory evidence-cited LLM claim verification (`OPENWIKI-VERIFY-01..03`).
    #[arg(long)]
    pub verify_llm: bool,

    /// Maximum claims evaluated by --verify-llm in a single run (VERIFY-03 budget control).
    #[arg(long, default_value_t = 250)]
    pub verify_max_claims: usize,

    /// Maximum estimated LLM tokens spent by --verify-llm in a single run (VERIFY-03 budget control).
    #[arg(long, default_value_t = 50_000)]
    pub verify_max_tokens: u64,

    /// Prioritize docs in the AST blast radius of `<REV>..HEAD` during `--verify-llm` (`BLAST-01`).
    #[arg(long, value_name = "REV")]
    pub verify_since_commit: Option<String>,

    /// Union-merge a bounded prior `llm-verify-cache.v1.json` before running `--verify-llm` (`BLAST-01`).
    #[arg(long, value_name = "FILE")]
    pub verify_merge_cache: Option<PathBuf>,

    /// Plan surgical one-token fixes for prescriptive mentions of retired symbols that have a
    /// canonical replacement (`LLM-HEAL-03`). Dry-run unless `--apply` is also passed.
    #[arg(long)]
    pub heal_retired: bool,

    /// With `--heal-retired`: write the fixes that pass all four gates (default is plan only).
    #[arg(long)]
    pub apply: bool,

    /// Evaluate the golden drift benchmark (v2: reviewed real doc fixes scored by the resolver).
    #[arg(long)]
    pub eval_golden_drift: bool,

    /// Deterministically audit all cases in `golden-drift-eval-set.v2.json` against HEAD without
    /// modifying the eval set (`BENCH-01`, `BENCH-02`).
    #[arg(long)]
    pub audit_golden_set: bool,

    /// Optional Markdown human-review packet output path for `--audit-golden-set` (`BENCH-02`).
    #[arg(long, value_name = "FILE")]
    pub audit_packet_out: Option<PathBuf>,

    /// Apply human-confirmed `reviewed_by` + `case_sha256` attestation stamps to approved cases
    /// in `golden-drift-eval-set.v2.json` (`BENCH-02`, `BENCH-03`).
    #[arg(long)]
    pub attest_golden_set: bool,

    /// Human reviewer stamp (`human:<handle>-<YYYY-MM-DD>`) required by `--attest-golden-set`.
    #[arg(long, value_name = "STAMP")]
    pub golden_reviewer: Option<String>,

    /// With `--attest-golden-set`: select all `CleanVerified` cases from the deterministic audit.
    #[arg(long)]
    pub approve_verified: bool,

    /// With `--attest-golden-set`: explicit comma-separated `GD2-XXXX` case IDs to attest.
    #[arg(long, value_delimiter = ',')]
    pub approve_ids: Vec<String>,

    /// With `--attest-golden-set`: comma-separated `GD2-XXXX` case IDs to exclude from attestation.
    #[arg(long, value_delimiter = ',')]
    pub exclude_ids: Vec<String>,

    /// Mine unlabeled golden-drift candidates from a `git log -p -U0 --format=@@COMMIT%h -- docs/src`
    /// patch file and write them to `--mine-out` for human review (`LLM-HEAL-02`).
    #[arg(long, value_name = "PATCH")]
    pub mine_golden_drift: Option<PathBuf>,

    /// Where `--mine-golden-drift` writes candidates (default: `golden-drift-candidates.v2.json`
    /// next to the golden set).
    #[arg(long, value_name = "FILE")]
    pub mine_out: Option<PathBuf>,

    /// Discover duplicate clusters, plan Starlight 301 redirects, and update
    /// `docs-astro/public/_redirects` idempotently unless `--dry-run` is passed
    /// (`OPENWIKI-FRESH-02`, `ORG-01`).
    #[arg(long)]
    pub consolidate_duplicates: bool,

    /// Deterministically classify `docs/src/architecture/` and `docs/src/adr/` lifecycle status
    /// and demote unprotected historical/transient pages to `status: "research"` (`ORG-02`).
    /// Dry-run unless `--apply` is also passed.
    #[arg(long)]
    pub triage_lifecycle: bool,

    /// With `--triage-lifecycle`: only demote candidates whose git last-commit age is at least
    /// this many days (`TRIAGE-03`). Defaults to `0` (no age filter).
    #[arg(long, default_value_t = 0)]
    pub min_age_days: u64,

    /// Discover undocumented active CLI command groups and MCP tool prefixes and plan EOF-only
    /// grounded appendices on existing reader hub files (`TRIAGE-02`, `CR-15`). Dry-run unless
    /// `--apply` is also passed.
    #[arg(long)]
    pub scaffold_undocumented: bool,

    /// Write contract-grounded EOF-only scaffold candidates to a JSON plan file without mutating
    /// docs (`CR-15`).
    #[arg(long, value_name = "FILE")]
    pub write_scaffold_plan: Option<PathBuf>,

    /// Reload and fail-closed re-validate EOF-only scaffold candidates from a JSON plan file
    /// (`CR-15`). Writes to disk only when `--apply` is also passed.
    #[arg(long, value_name = "FILE")]
    pub from_scaffold_plan: Option<PathBuf>,

    /// Emit a schema-versioned 5-category ratchet burn-down report comparing live findings against
    /// `corpus-ratchet.v1.json` (or `--ratchet-before`) (`ORG-03`).
    #[arg(long)]
    pub ratchet_report: bool,

    /// Pre-remediation `CorpusRatchetFile` JSON snapshot for `--ratchet-report` (`ORG-03`).
    #[arg(long, value_name = "FILE")]
    pub ratchet_before: Option<PathBuf>,

    /// Output path for pretty JSON ratchet burn-down report (`ORG-03`).
    #[arg(long, value_name = "FILE")]
    pub ratchet_report_out: Option<PathBuf>,

    /// Evaluate self-healing draft-PR bot readiness and update bot metrics ledger (`OPENWIKI-BOT-01..04`).
    #[arg(long)]
    pub self_heal_plan: bool,

    /// Materialize and open/update `<= 3` human-reviewed Draft PRs (`bot/doc-self-heal-<subsystem>`)
    /// for passing Tier-2 prose heal candidates (`HEAL-04`).
    #[arg(long)]
    pub open_draft_prs: bool,

    /// Synthesize and 4-gate-verify Tier-2 self-heal candidate patches into a JSON plan file
    /// without opening Draft PRs or calling GitHub write APIs (`CR-15`).
    #[arg(long, value_name = "FILE")]
    pub write_patch_plan: Option<PathBuf>,

    /// Load pre-synthesized, 4-gate-verified Tier-2 self-heal candidate patches from a JSON plan
    /// file without invoking any LLM provider (`CR-15`).
    #[arg(long, value_name = "FILE")]
    pub from_patch_plan: Option<PathBuf>,

    /// Reconcile `contracts/reports/docs-freshness/bot-metrics.v1.json` from GitHub
    /// `bot/doc-self-heal-*` PR outcomes (`HEAL-04`).
    #[arg(long)]
    pub sync_bot_metrics: bool,

    /// Show prioritized staleness re-verification queue ordered by usage * days_overdue (`CI-LOOP-04`).
    #[arg(long)]
    pub staleness_queue: bool,

    /// Demote a document to status: "legacy" (`CI-LOOP-04`).
    #[arg(long)]
    pub demote_legacy: Option<PathBuf>,

    /// Optional replacement doc path when demoting to status: "legacy".
    #[arg(long)]
    pub superseded_by: Option<String>,

    /// Capture a schema-versioned OpenWiki corpus audit snapshot JSON file (`AUDIT-01`).
    #[arg(long, value_name = "FILE")]
    pub snapshot_out: Option<PathBuf>,

    /// Pre-change OpenWiki audit snapshot JSON file for `--compare-after` (`AUDIT-01`).
    #[arg(long, value_name = "FILE")]
    pub compare_before: Option<PathBuf>,

    /// Post-change OpenWiki audit snapshot JSON file for `--compare-before` (`AUDIT-01`).
    #[arg(long, value_name = "FILE")]
    pub compare_after: Option<PathBuf>,
}

pub(super) fn run_docs_audit(root: &Path, args: &DocsAuditArgs) -> Result<()> {
    run_docs_audit_with_writer(root, args, &mut std::io::stdout())
}

pub(super) fn run_docs_audit_with_writer(
    root: &Path,
    args: &DocsAuditArgs,
    out: &mut dyn std::io::Write,
) -> Result<()> {
    // 1. Hand-labelled evaluation sample path
    if let Some(ref sample_path) = args.eval_sample {
        docs_handlers::handle_eval_sample(root, sample_path, out)?;
        return Ok(());
    }

    // 2. PR impact and Definition-of-Done
    let is_pr_impact = args.pr_impact || args.action.as_deref() == Some("pr-impact");
    let is_dod = args.dod || args.action.as_deref() == Some("dod");

    if is_pr_impact || is_dod {
        docs_handlers::handle_pr_impact_and_dod(root, args, is_pr_impact, is_dod, out)?;

        let only_pr_or_dod = !args.check_drift
            && !args.write_findings
            && !args.update_ledger
            && !args.prune_report
            && !args.generate_baseline
            && !args.seed_corpus_ratchet
            && !args.tighten_baseline
            && !args.ratchet_report
            && !args.triage_lifecycle
            && !args.consolidate_duplicates
            && !args.scaffold_undocumented
            && args.write_scaffold_plan.is_none()
            && args.from_scaffold_plan.is_none()
            && args.attest.is_none();
        if only_pr_or_dod {
            return Ok(());
        }
    }

    // 3. Run corpus-mutating/planning ORG-01/ORG-02 actions BEFORE scan_corpus so combined
    // invocations (e.g. `--triage-lifecycle --apply --tighten-baseline --ratchet-report --check-drift`)
    // evaluate the freshly updated corpus.
    let structured_fmt = args.format == "json" || args.format == "jsonl";
    if args.consolidate_duplicates {
        let (_, _, rendered) =
            org_cli::handle_consolidate_duplicates(root, &args.format, args.dry_run)?;
        if structured_fmt && args.ratchet_report {
            eprintln!("{rendered}");
        } else {
            writeln!(out, "{rendered}")?;
        }
    }
    if args.triage_lifecycle {
        let (report, _, rendered) = org_cli::handle_triage_lifecycle(
            root,
            &args.format,
            args.apply,
            args.dry_run,
            args.min_age_days,
        )?;
        for stale in &report.protected_stale_pages {
            eprintln!(
                "warning: protected stale page `{}` needs manual replacement (reasons: {}, dead_mentions: {})",
                stale.doc_path,
                stale.protection_reasons.join(", "),
                stale.dead_mentions_count
            );
        }
        if structured_fmt && (args.ratchet_report || args.consolidate_duplicates) {
            eprintln!("{rendered}");
        } else {
            writeln!(out, "{rendered}")?;
        }
    }

    let run_scaffold = args.scaffold_undocumented
        || args.write_scaffold_plan.is_some()
        || args.from_scaffold_plan.is_some();

    // 4. Lightweight OpenWiki extensions that do not require a full claims corpus scan
    let only_light_openwiki = !args.check_drift
        && !args.write_findings
        && !args.update_ledger
        && !args.prune_report
        && !args.generate_baseline
        && !args.seed_corpus_ratchet
        && !args.tighten_baseline
        && !args.ratchet_report
        && args.attest.is_none()
        && (args.verify_llm
            || args.eval_golden_drift
            || args.audit_golden_set
            || args.attest_golden_set
            || args.heal_retired
            || args.mine_golden_drift.is_some()
            || args.consolidate_duplicates
            || args.triage_lifecycle
            || run_scaffold
            || args.self_heal_plan
            || args.open_draft_prs
            || args.write_patch_plan.is_some()
            || args.from_patch_plan.is_some()
            || args.sync_bot_metrics
            || args.staleness_queue
            || args.demote_legacy.is_some()
            || args.snapshot_out.is_some()
            || args.compare_before.is_some()
            || args.compare_after.is_some());
    if only_light_openwiki {
        if run_scaffold {
            super::scaffold_cli::run_scaffold_cli(root, args, out)?;
        }
        docs_openwiki::run_openwiki_audit_extensions(root, args, out)?;
        return Ok(());
    }

    let resolved = vox_doc_pipeline::claims::scan_corpus(root, args.paths.as_deref())?;
    let findings = vox_doc_pipeline::claims::generate_findings(&resolved);

    let total_mentions = resolved.len();
    let resolved_count = resolved
        .iter()
        .filter(|m| m.status == vox_doc_pipeline::claims::ResolutionStatus::Resolved)
        .count();
    let retired_count = resolved
        .iter()
        .filter(|m| m.status == vox_doc_pipeline::claims::ResolutionStatus::Retired)
        .count();
    let missing_count = resolved
        .iter()
        .filter(|m| m.status == vox_doc_pipeline::claims::ResolutionStatus::Missing)
        .count();
    let ambiguous_count = resolved
        .iter()
        .filter(|m| m.status == vox_doc_pipeline::claims::ResolutionStatus::Ambiguous)
        .count();

    let mut pages_set = std::collections::HashSet::new();
    for m in &resolved {
        pages_set.insert(&m.extracted.source_file);
    }
    let pages_scanned = pages_set.len();

    let structured_owner_present = args.ratchet_report
        || args.triage_lifecycle
        || args.consolidate_duplicates
        || run_scaffold
        || args.audit_golden_set
        || args.snapshot_out.is_some()
        || args.compare_before.is_some()
        || args.compare_after.is_some();

    if args.format == "jsonl" {
        if !structured_owner_present {
            for f in &findings {
                let record = serde_json::json!({
                    "schema_version": 1,
                    "discriminator": "doc_deficit",
                    "finding": f,
                });
                writeln!(out, "{}", serde_json::to_string(&record)?)?;
            }
        }
    } else if args.format == "json" {
        if !structured_owner_present {
            let file_record = vox_doc_pipeline::claims::FindingsFile {
                schema_version: 1,
                findings: findings.clone(),
            };
            writeln!(out, "{}", serde_json::to_string_pretty(&file_record)?)?;
        }
    } else {
        writeln!(out, "=== Vox Documentation Reality Audit ===")?;
        writeln!(out, "Pages scanned:             {}", pages_scanned)?;
        writeln!(out, "Total mentions extracted:  {}", total_mentions)?;
        writeln!(out, "  Resolved:                {}", resolved_count)?;
        writeln!(out, "  Retired:                 {}", retired_count)?;
        writeln!(out, "  Missing:                 {}", missing_count)?;
        writeln!(out, "  Ambiguous:               {}", ambiguous_count)?;
        writeln!(out, "Actionable deficits found: {}", findings.len())?;

        if !findings.is_empty() {
            writeln!(out, "\nTop Actionable Deficits:")?;
            for f in findings.iter().take(10) {
                writeln!(
                    out,
                    "  [{}] {} ({}) - {}",
                    f.priority_band,
                    f.id,
                    f.doc_paths.first().map(|s| s.as_str()).unwrap_or("?"),
                    f.recommended_action
                )?;
            }
            if findings.len() > 10 {
                writeln!(out, "  ... and {} more deficits.", findings.len() - 10)?;
            }
        }
    }

    if args.write_findings {
        docs_handlers::write_audit_findings_and_metrics(
            root,
            &findings,
            pages_scanned,
            total_mentions,
            resolved_count,
        )?;
    }

    if args.prune_report {
        docs_handlers::handle_prune_report(root, &resolved, args.prune_out.as_deref())?;
    }

    if args.update_ledger {
        docs_ledger::handle_update_ledger(root)?;
    }

    if args.generate_baseline {
        docs_ledger::handle_generate_baseline(root, &findings)?;
    }

    if args.seed_corpus_ratchet {
        docs_ledger::handle_seed_corpus_ratchet(root, &findings)?;
    }

    let before_ratchet = docs_ledger::load_before_ratchet(root, args)?;

    if args.tighten_baseline {
        docs_ledger::handle_tighten_baseline(root, &findings)?;
    }

    if args.ratchet_report {
        let baseline_path = root.join("contracts/reports/docs-freshness/baseline.v1.json");
        let reader_baseline_len = if baseline_path.is_file() {
            vox_doc_pipeline::claims::BaselineFile::load_from_file(&baseline_path)
                .map_err(|e| anyhow::anyhow!(e))?
                .deficits
                .len()
        } else {
            0
        };
        let before = before_ratchet.ok_or_else(|| {
            anyhow::anyhow!(
                "corpus-ratchet.v1.json not found; pass --ratchet-before <FILE> or seed the ratchet first"
            )
        })?;
        let (_, rendered) = org_cli::handle_ratchet_report(
            root,
            &before,
            &findings,
            reader_baseline_len,
            &args.format,
            args.ratchet_report_out.as_deref(),
        )?;
        writeln!(out, "{rendered}")?;
    }

    if let Some(ref attest_path) = args.attest {
        docs_ledger::handle_attest_page(root, attest_path)?;
    }

    if args.check_drift {
        docs_handlers::handle_check_drift(root, &findings, structured_fmt, out)?;
    }

    if run_scaffold {
        super::scaffold_cli::run_scaffold_cli(root, args, out)?;
    }

    docs_openwiki::run_openwiki_audit_extensions(root, args, out)?;
    Ok(())
}

pub(crate) fn verify_budget_from_args(
    args: &DocsAuditArgs,
) -> vox_doc_pipeline::claims::llm_verifier::DocVerifyBudget {
    vox_doc_pipeline::claims::llm_verifier::DocVerifyBudget {
        max_tokens_per_run: args.verify_max_tokens,
        max_claims_per_run: args.verify_max_claims,
    }
}

#[cfg(test)]
mod phase_721_budget_tests {
    use super::{DocsAuditArgs, verify_budget_from_args};
    use clap::Parser;
    use vox_doc_pipeline::claims::llm_verifier::DocVerifyBudget;

    #[derive(Parser)]
    struct T {
        #[command(flatten)]
        a: DocsAuditArgs,
    }

    #[test]
    fn docs_audit_args_parse_verify_max_claims_and_tokens_with_safe_defaults() {
        let defaults = T::try_parse_from(["docs"]).expect("parse default DocsAuditArgs");
        assert_eq!(defaults.a.verify_max_claims, 250);
        assert_eq!(defaults.a.verify_max_tokens, 50_000);
        assert_eq!(
            verify_budget_from_args(&defaults.a),
            DocVerifyBudget {
                max_tokens_per_run: 50_000,
                max_claims_per_run: 250,
            }
        );

        let custom = T::try_parse_from([
            "docs",
            "--verify-llm",
            "--verify-max-claims",
            "40",
            "--verify-max-tokens",
            "25000",
            "--verify-since-commit",
            "HEAD~1",
            "--verify-merge-cache",
            "/tmp/prior-cache.json",
        ])
        .expect("parse custom verify budget flags");
        assert!(custom.a.verify_llm);
        assert_eq!(custom.a.verify_max_claims, 40);
        assert_eq!(custom.a.verify_max_tokens, 25_000);
        assert_eq!(custom.a.verify_since_commit.as_deref(), Some("HEAD~1"));
        assert_eq!(
            custom.a.verify_merge_cache.as_deref(),
            Some(std::path::Path::new("/tmp/prior-cache.json"))
        );
        assert_eq!(
            verify_budget_from_args(&custom.a),
            DocVerifyBudget {
                max_tokens_per_run: 25_000,
                max_claims_per_run: 40,
            }
        );

        let snap = T::try_parse_from([
            "docs",
            "--snapshot-out",
            "before.json",
            "--compare-before",
            "before.json",
            "--compare-after",
            "after.json",
            "--format",
            "json",
        ])
        .expect("parse snapshot/compare flags");
        assert_eq!(
            snap.a.snapshot_out.as_deref(),
            Some(std::path::Path::new("before.json"))
        );
        assert_eq!(
            snap.a.compare_before.as_deref(),
            Some(std::path::Path::new("before.json"))
        );
        assert_eq!(
            snap.a.compare_after.as_deref(),
            Some(std::path::Path::new("after.json"))
        );
    }
}
