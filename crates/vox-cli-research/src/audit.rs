//! `vox audit` — umbrella command that iterates quality gates defined in
//! `contracts/ci/check-targets.v1.yaml`.
//!
//! # Usage
//!
//! ```text
//! vox audit                         # run all checks
//! vox audit --category lint         # run only lint checks
//! vox audit --list                  # print check IDs without running
//! vox audit --dry-run               # print commands without executing
//! ```
//!
//! The manifest at `contracts/ci/check-targets.v1.yaml` is the SSOT for every
//! quality gate.  See that file for per-check metadata: `blocking`, `runs_on`,
//! `rust_only`, and `command`.

use anyhow::{Context, Result, anyhow, bail};
use clap::{Args, Subcommand};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::process::Command;

use crate::audit_effort::EffortArgs;
use crate::audit_route::EffortRouteArgs;

/// Nested subcommands under `vox audit <thing>`.
///
/// Today this is just `effort` (F1). The intent is for additional umbrella
/// gates to graduate here over time — see AGENTS.md §10.2 ("vox audit" umbrella
/// SSOT) for the contract.
#[derive(Subcommand, Debug, Clone)]
#[allow(clippy::large_enum_variant)]
pub enum AuditSubcommand {
    /// Architecture layer + LoC budget validation (`vox-arch-check`).
    Arch,
    /// Source-policy / TOESTUB detectors (`vox-code-audit`).
    Code,
    /// Retirement-guard parity vs AGENTS.md §Retired Surfaces (CR-L6).
    Retirement,
    /// Run arch → code → retirement and print summary JSON (`schema_version: 1`).
    Core,
    /// AI-judged audit of recent git commit history (token-spend estimates +
    /// remediation suggestions). See
    /// `docs/superpowers/specs/2026-05-28-effort-audit-core-design.md`.
    Effort(EffortArgs),
    /// Route effort-audit findings to verified, drafted enforcement-artifact
    /// proposals (AGENTS.md rule / lint detector / arch rule / CI gate / corpus
    /// example / Vox script). See
    /// `docs/superpowers/specs/2026-05-30-effort-route-design.md`.
    #[command(name = "effort-route")]
    EffortRoute(EffortRouteArgs),
    /// Audit architecture SSOTs for empirical test citations and verify existence.
    #[command(name = "research-parity")]
    ResearchParity(crate::audit_research_parity::ResearchParityArgs),
    /// Deterministic Documentation Reality Audit & Mention Extractor
    Docs(DocsAuditArgs),
}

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
}

// ---------------------------------------------------------------------------
// Manifest types
// ---------------------------------------------------------------------------

/// Check-manifest types now live in `vox_cli_ci::cli_contracts`;
/// re-exported here so existing `commands::audit::CheckManifest` paths keep working.
pub use vox_cli_ci::cli_contracts::{CheckEntry, CheckManifest};

// ---------------------------------------------------------------------------
// CLI args
// ---------------------------------------------------------------------------

/// Run quality-gate checks defined in `contracts/ci/check-targets.v1.yaml`,
/// OR run a CR-L gate from the `vox-audit` umbrella registry.
///
/// Two dispatch modes, mutually exclusive:
///   • Default — iterates `check-targets.v1.yaml` and runs each entry.
///   • `--gate <NAME>` / `--list-gates` — dispatches to
///     `vox_audit::registry()` for the v1.0 LLM-target CR-L gates (CR-L0..L8).
#[derive(Args, Debug, Clone)]
pub struct AuditArgs {
    /// Optional nested subcommand (`vox audit effort`, future
    /// `vox audit <thing>` slots). When present, the flag-based
    /// check-targets / CR-L dispatch path is bypassed entirely.
    #[command(subcommand)]
    pub command: Option<AuditSubcommand>,

    /// Filter to a specific category (lint, test, audit, doc, arch).
    /// Ignored when `--gate` is set.
    #[arg(long, value_name = "CATEGORY")]
    pub category: Option<String>,

    /// Print all matching check IDs and exit without running anything.
    /// Ignored when `--gate` is set.
    #[arg(long)]
    pub list: bool,

    /// Print each command without executing it.
    #[arg(long)]
    pub dry_run: bool,

    /// Skip checks marked `quick_skip: true` in the manifest.
    /// Ignored when `--gate` is set.
    #[arg(long)]
    pub quick: bool,

    /// CR-L gate to run from the `vox-audit` registry (e.g. `retirement`,
    /// `corpus-feedback`, `all`). When set, the check-targets dispatch path
    /// is skipped and we route through `vox_audit::registry()` instead. This
    /// aligns with `contracts/ci/vox-audit-contract.v1.yaml` §cli_surface
    /// ("`vox audit <thing>`" is the user-facing shape).
    #[arg(long, value_name = "GATE", conflicts_with_all = ["list", "category", "quick"])]
    pub gate: Option<String>,

    /// List every registered CR-L gate with its description, then exit.
    /// Mutually exclusive with the check-targets `--list`.
    #[arg(long, conflicts_with = "list")]
    pub list_gates: bool,

    /// Output format for CR-L gate reports (`json`/`markdown`/`html`).
    /// Only meaningful with `--gate`. Defaults to `json`.
    #[arg(long, value_name = "FORMAT", default_value = "json")]
    pub format: String,

    /// Override the corpus / contract path for the targeted gate.
    /// Only meaningful with `--gate`.
    #[arg(long, value_name = "PATH")]
    pub corpus: Option<PathBuf>,

    /// Override the bar from the corpus manifest (e.g. `--threshold 0.8`).
    /// Only meaningful with `--gate`.
    #[arg(long)]
    pub threshold: Option<f64>,

    /// Suppress writing the canonical `contracts/reports/<thing>/<date>.json`.
    /// Only meaningful with `--gate`.
    #[arg(long)]
    pub no_canonical_report: bool,

    /// With `--gate all`: evaluate the GA roll-up (foundation-first, with
    /// `blocked_by_foundation`), write `contracts/reports/_snapshot/<UTC>.json`,
    /// and exit non-zero when GA is not met. This is the v1.0 acceptance
    /// command (CR-F0). Only meaningful with `--gate all`.
    #[arg(long)]
    pub strict_block_ga: bool,

    /// With `--strict-block-ga`: exit non-zero only when a GA gate is unmet that is NOT
    /// listed as known-unmet in this baseline (a regression). The snapshot's `ga_met`
    /// stays the honest v1.0 verdict; this lets CI stay green while v1.0 is in progress
    /// and go red the moment a passing gate breaks.
    #[arg(long, value_name = "PATH")]
    pub ga_baseline: Option<std::path::PathBuf>,
}

// ---------------------------------------------------------------------------
// Public entry point
// ---------------------------------------------------------------------------

/// Entry point called from the CLI dispatch (flag-based path; no nested subcommand).
pub fn run(args: &AuditArgs) -> Result<()> {
    // CR-L gate routing takes precedence over check-targets dispatch.
    if args.list_gates {
        // Honor --format so dashboards / tooling can consume structured JSON.
        // Default (no --format) defaults to "json" via clap, which gives
        // structured output for the most-common programmatic consumer; the
        // text-style listing remains available via `--format markdown` etc.
        let format = vox_audit::report::ReportFormat::parse(&args.format)
            .map_err(|msg| anyhow::anyhow!(msg))?;
        return run_list_cr_l_gates_with_format(&format);
    }
    if let Some(gate_name) = args.gate.as_deref() {
        if gate_name == "core" {
            return run_core_gates_summary();
        }
        return run_cr_l_gate(gate_name, args);
    }

    let root = vox_repository::resolve_repo_root_for_ci();
    let manifest = load_manifest(&root)?;
    let checks = filter_checks(&manifest.checks, args);

    if args.list {
        for check in &checks {
            println!("{}: {} [{}]", check.id, check.description, check.category);
        }
        return Ok(());
    }

    for check in &checks {
        println!("==> {}: {}", check.id, check.description);
        if args.dry_run {
            println!("    DRY-RUN: {}", check.command.join(" "));
            continue;
        }
        run_check(check, &root)?;
        println!("    OK");
    }

    Ok(())
}

// ---------------------------------------------------------------------------
// Core umbrella gates (arch / code / retirement — AGENTS.md §`vox audit`).
// ---------------------------------------------------------------------------

/// Run a single core gate or the full trio (`vox audit core` / `--gate core`).
pub fn run_audit_subcommand(cmd: &AuditSubcommand) -> Result<()> {
    let root = vox_repository::resolve_repo_root_for_ci();
    let result = match cmd {
        AuditSubcommand::Arch => vox_audit::core_gates::run_arch_gate(&root),
        AuditSubcommand::Code => vox_audit::core_gates::run_code_gate(&root),
        AuditSubcommand::Retirement => vox_audit::core_gates::run_retirement_gate(),
        AuditSubcommand::Core => {
            let summary = vox_audit::core_gates::run_core_all(&root);
            let json = serde_json::to_string_pretty(&summary)
                .map_err(|e| anyhow::anyhow!("serialize core gates summary: {e}"))?;
            println!("{json}");
            if summary.ok {
                return Ok(());
            }
            anyhow::bail!("core audit gates failed");
        }
        AuditSubcommand::ResearchParity(args) => {
            crate::audit_research_parity::run_research_parity_audit_sync(args)?;
            return Ok(());
        }
        AuditSubcommand::Docs(args) => {
            run_docs_audit(&root, args)?;
            return Ok(());
        }
        AuditSubcommand::Effort(_) | AuditSubcommand::EffortRoute(_) => {
            anyhow::bail!("async audit subcommand must be dispatched from cli_dispatch");
        }
    };
    if result.ok {
        Ok(())
    } else {
        let detail = result.detail.unwrap_or_default();
        anyhow::bail!(
            "audit {} failed (exit {}){}",
            result.gate,
            result.exit_code,
            if detail.is_empty() {
                String::new()
            } else {
                format!(": {detail}")
            }
        )
    }
}

fn run_core_gates_summary() -> Result<()> {
    run_audit_subcommand(&AuditSubcommand::Core)
}

fn run_docs_audit(root: &Path, args: &DocsAuditArgs) -> Result<()> {
    run_docs_audit_with_writer(root, args, &mut std::io::stdout())
}

fn run_docs_audit_with_writer(
    root: &Path,
    args: &DocsAuditArgs,
    out: &mut dyn std::io::Write,
) -> Result<()> {
    // 1. Hand-labelled evaluation sample path
    if let Some(ref sample_path) = args.eval_sample {
        let registry = vox_doc_pipeline::claims::GroundTruthRegistry::load(root)?;
        let full_sample = if sample_path.is_absolute() {
            sample_path.clone()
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
        return Ok(());
    }

    // 2. PR impact and Definition-of-Done
    let is_pr_impact = args.pr_impact || args.action.as_deref() == Some("pr-impact");
    let is_dod = args.dod || args.action.as_deref() == Some("dod");

    if is_pr_impact || is_dod {
        let changed: Vec<String> = if args.dry_run {
            vec![
                "crates/vox-cli/src/main.rs".to_string(),
                "contracts/cli/command-registry.yaml".to_string(),
            ]
        } else {
            let base = args.diff_base.as_deref().unwrap_or("HEAD~1");
            let head = args.diff_head.as_deref().unwrap_or("HEAD");
            if base.is_empty() || head.is_empty() || base.starts_with('-') || head.starts_with('-')
            {
                anyhow::bail!("invalid git diff ref(s): base={base:?}, head={head:?}");
            }
            let output = git_cmd_isolated(root)
                .args(["diff", "--name-only", "-z", base, head, "--"])
                .output()?;
            if !output.status.success() {
                anyhow::bail!(
                    "git diff --name-only -z {base} {head} failed: {}",
                    String::from_utf8_lossy(&output.stderr).trim()
                );
            }
            output
                .stdout
                .split(|&b| b == 0)
                .filter(|s| !s.is_empty())
                .map(|s| String::from_utf8_lossy(s).trim().replace('\\', "/"))
                .filter(|s| !s.is_empty())
                .collect()
        };

        if is_pr_impact {
            let ledger_path = root.join("contracts/reports/docs-freshness/ledger.v1.json");
            let ledger = vox_doc_pipeline::claims::FreshnessLedger::load_from_file(&ledger_path)
                .unwrap_or_default();
            let index = vox_doc_pipeline::claims::ReverseIndex::build(&ledger);
            let mut report = index.query_impact(&changed, &ledger);
            let blast =
                vox_doc_pipeline::pipeline::openwiki_heal::resolve_blast_radius(root, &changed);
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
        let (_, _, rendered) = handle_consolidate_duplicates(root, &args.format, args.dry_run)?;
        if structured_fmt && args.ratchet_report {
            eprintln!("{rendered}");
        } else {
            writeln!(out, "{rendered}")?;
        }
    }
    if args.triage_lifecycle {
        let (report, _, rendered) =
            handle_triage_lifecycle(root, &args.format, args.apply, args.dry_run)?;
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
            || args.self_heal_plan
            || args.open_draft_prs
            || args.write_patch_plan.is_some()
            || args.from_patch_plan.is_some()
            || args.sync_bot_metrics
            || args.staleness_queue
            || args.demote_legacy.is_some());
    if only_light_openwiki {
        run_openwiki_audit_extensions(root, args, out)?;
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
        || args.audit_golden_set;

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
        let findings_path = root.join("contracts/reports/docs-freshness/findings.v1.json");
        let metrics_path = root.join("contracts/reports/docs-freshness/metrics.v1.json");

        let mut sorted_findings = findings.clone();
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
    }

    if args.prune_report {
        let prune_report = vox_doc_pipeline::claims::generate_prune_report(root, &resolved)?;
        println!("\n=== Documentation Prune Report ===");
        println!(
            "Total pages evaluated:    {}",
            prune_report.total_pages_scanned
        );
        for (disp, count) in &prune_report.count_by_disposition {
            println!("  {:<20} {}", disp, count);
        }
        println!("Topic clusters detected:  {}", prune_report.clusters.len());

        if let Some(ref out_path) = args.prune_out {
            let full_out = if out_path.is_absolute() {
                out_path.clone()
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
    }

    if args.update_ledger {
        let ledger_path = root.join("contracts/reports/docs-freshness/ledger.v1.json");
        let existing = vox_doc_pipeline::claims::FreshnessLedger::load_from_file(&ledger_path);
        let head_out = git_cmd_isolated(root)
            .args(["rev-parse", "--verify", "HEAD^{commit}"])
            .output()
            .context("spawn git rev-parse HEAD")?;
        if !head_out.status.success() {
            anyhow::bail!(
                "git rev-parse --verify HEAD^{{commit}} failed: {}",
                String::from_utf8_lossy(&head_out.stderr).trim()
            );
        }
        let head_commit = String::from_utf8_lossy(&head_out.stdout).trim().to_string();
        if head_commit.is_empty() {
            anyhow::bail!("git rev-parse --verify HEAD^{{commit}} returned empty output");
        }

        let ledger = vox_doc_pipeline::claims::generate_freshness_ledger(
            root,
            &head_commit,
            existing.as_ref(),
        );
        if vox_doc_pipeline::claims::write_ledger_if_changed(&ledger_path, &ledger)? {
            eprintln!(
                "Freshness ledger written to {} ({} pages, {} verified, {} drifting, {} broken, {} historical, {} unanchored)",
                ledger_path.display(),
                ledger.metrics.total_pages,
                ledger.metrics.verified_count,
                ledger.metrics.drifting_count,
                ledger.metrics.broken_count,
                ledger.metrics.historical_count,
                ledger.metrics.unanchored_count,
            );
        } else {
            eprintln!("Freshness ledger unchanged");
        }
    }

    if args.generate_baseline {
        let baseline_path = root.join("contracts/reports/docs-freshness/baseline.v1.json");
        let mut deficits = Vec::new();
        for f in &findings {
            if f.doc_paths
                .iter()
                .any(|p| vox_doc_pipeline::claims::is_reader_facing_page(p))
            {
                deficits.push(vox_doc_pipeline::claims::GrandfatheredDeficit {
                    fingerprint: f.fingerprint.clone().unwrap_or_else(|| f.id.clone()),
                    page_path: f.doc_paths.first().cloned().unwrap_or_default(),
                    raw_text: f.claim_ids.first().cloned().unwrap_or_default(),
                });
            }
        }
        let baseline = vox_doc_pipeline::claims::BaselineFile {
            schema_version: 1,
            generated_at: chrono::Utc::now().to_rfc3339(),
            deficits,
        };
        baseline.save_to_file(&baseline_path)?;
        eprintln!(
            "Generated grandfathered baseline at {} with {} deficits",
            baseline_path.display(),
            baseline.deficits.len()
        );
    }

    if args.seed_corpus_ratchet {
        let ratchet_path = root.join("contracts/reports/docs-freshness/corpus-ratchet.v1.json");
        let mut deficits = Vec::new();
        for f in &findings {
            if f.doc_paths
                .iter()
                .any(|p| vox_doc_pipeline::claims::is_active_corpus_page(p))
            {
                deficits.push(vox_doc_pipeline::claims::GrandfatheredDeficit {
                    fingerprint: f.fingerprint.clone().unwrap_or_else(|| f.id.clone()),
                    page_path: f.doc_paths.first().cloned().unwrap_or_default(),
                    raw_text: f.claim_ids.first().cloned().unwrap_or_default(),
                });
            }
        }
        deficits.sort_by(|a, b| {
            (&a.page_path, &a.raw_text, &a.fingerprint).cmp(&(
                &b.page_path,
                &b.raw_text,
                &b.fingerprint,
            ))
        });
        let ratchet = vox_doc_pipeline::claims::CorpusRatchetFile {
            schema_version: 1,
            generated_at: chrono::Utc::now().to_rfc3339(),
            deficits,
        };
        ratchet.save_to_file(&ratchet_path)?;
        eprintln!(
            "Seeded corpus ratchet at {} with {} deficits (baseline.v1.json kept at 0)",
            ratchet_path.display(),
            ratchet.deficits.len()
        );
    }

    let before_ratchet: Option<vox_doc_pipeline::claims::CorpusRatchetFile> = if args.ratchet_report
    {
        let before_path = match &args.ratchet_before {
            Some(p) if p.is_absolute() => p.clone(),
            Some(p) => root.join(p),
            None => root.join("contracts/reports/docs-freshness/corpus-ratchet.v1.json"),
        };
        if before_path.is_file() {
            Some(
                vox_doc_pipeline::claims::CorpusRatchetFile::load_from_file(&before_path)
                    .map_err(|e| anyhow::anyhow!(e))?,
            )
        } else if args.ratchet_before.is_some() {
            bail!(
                "ratchet-before snapshot not found at {}",
                before_path.display()
            );
        } else {
            None
        }
    } else {
        None
    };

    if args.tighten_baseline {
        let baseline_path = root.join("contracts/reports/docs-freshness/baseline.v1.json");
        let mut baseline = vox_doc_pipeline::claims::BaselineFile::load_from_file(&baseline_path)
            .map_err(|e| anyhow::anyhow!(e))?;
        let tightened = baseline.tighten_with_findings(&findings);
        baseline.save_to_file(&baseline_path)?;
        eprintln!(
            "Tightened baseline at {}: removed {} resolved deficits (remaining: {})",
            baseline_path.display(),
            tightened,
            baseline.deficits.len()
        );

        let ratchet_path = root.join("contracts/reports/docs-freshness/corpus-ratchet.v1.json");
        if ratchet_path.is_file() {
            let mut ratchet =
                vox_doc_pipeline::claims::CorpusRatchetFile::load_from_file(&ratchet_path)
                    .map_err(|e| anyhow::anyhow!(e))?;
            let ratchet_tightened = ratchet.tighten_with_findings(&findings);
            ratchet.save_to_file(&ratchet_path)?;
            eprintln!(
                "Tightened corpus ratchet at {}: removed {} resolved deficits (remaining: {})",
                ratchet_path.display(),
                ratchet_tightened,
                ratchet.deficits.len()
            );
        }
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
        let (_, rendered) = handle_ratchet_report(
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
        let ledger_path = root.join("contracts/reports/docs-freshness/ledger.v1.json");
        let mut ledger = vox_doc_pipeline::claims::FreshnessLedger::load_from_file(&ledger_path)
            .ok_or_else(|| {
                anyhow::anyhow!("Freshness ledger not found at {}", ledger_path.display())
            })?;

        let head_out = git_cmd_isolated(root)
            .args(["rev-parse", "--verify", "HEAD^{commit}"])
            .output()
            .context("spawn git rev-parse HEAD")?;
        if !head_out.status.success() {
            anyhow::bail!(
                "git rev-parse --verify HEAD^{{commit}} failed: {}",
                String::from_utf8_lossy(&head_out.stderr).trim()
            );
        }
        let head_commit = String::from_utf8_lossy(&head_out.stdout).trim().to_string();
        if head_commit.is_empty() {
            anyhow::bail!("git rev-parse --verify HEAD^{{commit}} returned empty output");
        }

        let norm_path = attest_path
            .strip_prefix(root)
            .unwrap_or(attest_path)
            .to_string_lossy()
            .replace('\\', "/");

        let page_rec = ledger
            .pages
            .get_mut(&norm_path)
            .ok_or_else(|| anyhow::anyhow!("Page '{}' not found in freshness ledger", norm_path))?;

        for anchor in &mut page_rec.anchors {
            anchor.verified_hash = anchor.content_hash.clone();
        }
        page_rec.last_verified_commit = Some(head_commit);
        if page_rec.broken_mentions.is_empty() {
            page_rec.state = vox_doc_pipeline::claims::DocState::Verified;
        }
        let new_state = page_rec.state.clone();
        ledger.recompute_metrics();
        ledger.save_to_file(&ledger_path)?;
        eprintln!(
            "Attested '{}': state set to {:?}, updated anchors to match disk hashes",
            norm_path, new_state
        );
    }

    if args.check_drift {
        let baseline_path = root.join("contracts/reports/docs-freshness/baseline.v1.json");
        let ratchet_path = root.join("contracts/reports/docs-freshness/corpus-ratchet.v1.json");
        let suppressions_path = root.join("contracts/reports/docs-freshness/suppressions.v1.json");

        let baseline = vox_doc_pipeline::claims::BaselineFile::load_from_file(&baseline_path)
            .map_err(|e| anyhow::anyhow!(e))?;
        let corpus_ratchet =
            vox_doc_pipeline::claims::CorpusRatchetFile::load_from_file(&ratchet_path)
                .map_err(|e| anyhow::anyhow!(e))?;
        let suppressions =
            vox_doc_pipeline::claims::SuppressionsFile::load_from_file(&suppressions_path)
                .map_err(|e| anyhow::anyhow!(e))?;

        let today = chrono::Utc::now().date_naive();
        let result = if ratchet_path.is_file() {
            vox_doc_pipeline::claims::evaluate_corpus_ratchet(
                &findings,
                &baseline,
                &corpus_ratchet,
                &suppressions,
                today,
            )
        } else {
            vox_doc_pipeline::claims::evaluate_drift_gate(
                &findings,
                &baseline,
                &suppressions,
                today,
            )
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
    }

    run_openwiki_audit_extensions(root, args, out)?;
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

fn run_openwiki_audit_extensions(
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
        let (_, rendered) = handle_audit_golden_set(
            root,
            &eval_path,
            &args.format,
            args.audit_packet_out.as_deref(),
        )?;
        writeln!(out, "{rendered}")?;
    }
    if args.attest_golden_set {
        let eval_path = root.join("contracts/reports/docs-freshness/golden-drift-eval-set.v2.json");
        let (m, count) = handle_attest_golden_set(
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
        let bot_path = root.join("contracts/reports/docs-freshness/bot-metrics.v1.json");
        let existing =
            vox_doc_pipeline::claims::self_heal_bot::BotMetricsLedger::load_or_default(&bot_path);
        let output = Command::new("gh")
            .args([
                "pr",
                "list",
                "--state",
                "all",
                "--limit",
                "200",
                "--search",
                "head:bot/doc-self-heal-",
                "--json",
                "number,headRefName,state,mergedAt,files",
            ])
            .current_dir(root)
            .output()
            .context("invoke `gh pr list` for --sync-bot-metrics")?;
        if !output.status.success() {
            bail!(
                "`gh pr list` failed with exit code {:?}: {}",
                output.status.code(),
                String::from_utf8_lossy(&output.stderr).trim()
            );
        }
        let raw_json = String::from_utf8_lossy(&output.stdout);
        let sync_res = reconcile_bot_metrics_from_gh_json_with_meta(&existing, &raw_json)?;
        if sync_res.hit_limit_ceiling {
            eprintln!(
                "warning: --sync-bot-metrics hit gh pr list limit ({}); older bot/doc-self-heal-* PRs may be truncated and precision metrics may be incomplete",
                GH_PR_LIST_SYNC_LIMIT
            );
        }
        let reconciled = sync_res.ledger;
        if !args.dry_run {
            reconciled.save_to_file(&bot_path)?;
        }
        println!(
            "Synced Bot Metrics{}: open_drafts={}, accepted={}, rejected={}, discarded={}, auto_paused={}",
            if args.dry_run { " (dry-run)" } else { "" },
            reconciled.open_draft_branches.len(),
            reconciled.accepted_prs,
            reconciled.rejected_prs,
            reconciled.discarded_candidates,
            reconciled.is_auto_paused()
        );
    }

    if args.self_heal_plan
        || args.open_draft_prs
        || args.write_patch_plan.is_some()
        || args.from_patch_plan.is_some()
    {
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

        let mut candidates_to_stage: Vec<SelfHealStagingCandidate> = Vec::new();
        if let Some(plan_in) = &args.from_patch_plan {
            // CR-15: Job 2 loads pre-synthesized, 4-gate-verified candidates with zero LLM calls.
            candidates_to_stage = load_self_heal_patch_plan(root, plan_in)?;
            println!(
                "Loaded {} pre-verified prose heal candidate(s) from patch plan `{}`.",
                candidates_to_stage.len(),
                plan_in.display()
            );
        } else {
            // Synthesize and 4-gate-verify section/paragraph diffs from Drifted NLI cache entries
            let cache_path = root.join("contracts/reports/docs-freshness/llm-verify-cache.v1.json");
            let rewriter = crate::audit_claim_judge::LlmSectionProseRewriter::from_default_model();
            let judge = crate::audit_claim_judge::LlmEntailmentJudge::from_default_model();

            if let Some(cache) = load_llm_verify_cache_for_heal_plan(&cache_path)? {
                for verdict in cache.entries.values() {
                    if verdict.verdict
                        != vox_doc_pipeline::claims::llm_verifier::ClaimVerdictKind::Drifted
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
                    let spans =
                        match vox_doc_pipeline::claims::llm_verifier::load_evidence_spans_jailed(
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
                        if let Err(e) =
                            vox_doc_pipeline::claims::llm_verifier::validate_jailed_doc_path(
                                root,
                                &m.extracted.source_file,
                            )
                        {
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
        }

        if let Some(plan_out) = &args.write_patch_plan {
            let written = write_self_heal_patch_plan(plan_out, &candidates_to_stage)?;
            println!(
                "Wrote {} passing 4-gate prose heal candidate(s) to patch plan `{}`.",
                written,
                plan_out.display()
            );
            if !args.open_draft_prs {
                return Ok(());
            }
        }

        println!(
            "Synthesized {} passing 4-gate prose heal candidate(s).",
            candidates_to_stage
                .iter()
                .filter(|c| c.candidate.gate_report.passed)
                .count()
        );

        if !args.dry_run && !candidates_to_stage.is_empty() {
            let repo = vox_repository::discover_repository_or_fallback(root);
            let staging_result: Result<SelfHealStagingOutcome> = std::thread::scope(|s| {
                s.spawn(|| -> Result<SelfHealStagingOutcome> {
                    let rt = tokio::runtime::Builder::new_current_thread()
                        .enable_all()
                        .build()
                        .context("build tokio runtime for VoxDb staging")?;
                    rt.block_on(async {
                        let db = vox_db::VoxDb::connect_default()
                            .await
                            .context("connect VoxDb for staging self-heal proposals")?;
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
            let _ = finalize_self_heal_staging_result(staging_result)?;
        }

        if args.open_draft_prs {
            let planned_specs = plan_deduplicated_draft_prs(&mut ledger, &candidates_to_stage)?;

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
                for (spec, patched_md) in &planned_specs {
                    if should_skip_new_draft_pr(&live_open_branches, &spec.branch_name) {
                        eprintln!(
                            "Live GitHub open Draft PR cap ({}) reached (open={}); skipping new Draft PR for `{}`",
                            vox_doc_pipeline::claims::self_heal_bot::MAX_CONCURRENT_BOT_DRAFT_PRS,
                            live_open_branches.len(),
                            spec.branch_name
                        );
                        continue;
                    }
                    materialize_draft_pr_branch_in_temp_worktree(root, spec, patched_md)?;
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
            }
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

// ---------------------------------------------------------------------------
// CR-L gate dispatch (B1, ratified 2026-05-15).
// ---------------------------------------------------------------------------

/// Render every registered CR-L gate.
///
/// Honors `--format`:
/// - `json` (default for programmatic consumers like the dashboard): emits a
///   stable JSON array of `GateDescriptor` records;
/// - `markdown`/`md`: emits a Markdown bullet list;
/// - default text: the original human-readable two-line-per-gate format.
fn run_list_cr_l_gates_with_format(format: &vox_audit::report::ReportFormat) -> Result<()> {
    use vox_audit::report::ReportFormat;
    let registry = vox_audit::registry();
    let descriptors: Vec<GateDescriptor> = registry
        .iter()
        .map(|sub| {
            let gate = sub.gate();
            GateDescriptor {
                name: gate.thing_name().to_string(),
                gate: format!("{gate:?}"),
                block_ga: gate.block_ga(),
                cost_metered: gate.cost_metered(),
                description: sub.description().to_string(),
            }
        })
        .collect();

    match format {
        ReportFormat::Json => {
            // A12: wrap in {schema_version, gates: [...]} envelope. Matches
            // the contract-wide JSON envelope convention so dashboards can
            // branch on schema versions.
            let envelope = GateListingEnvelope {
                schema_version: 1,
                gates: &descriptors,
            };
            let json = serde_json::to_string_pretty(&envelope)
                .map_err(|err| anyhow::anyhow!("serialize gate list: {err}"))?;
            println!("{json}");
        }
        ReportFormat::Markdown => {
            println!("# Registered CR-L gates ({})\n", descriptors.len());
            for d in &descriptors {
                println!(
                    "- **{name}** — `block_ga={block}`, `cost_metered={cost}`\n  > {desc}",
                    name = d.name,
                    block = d.block_ga,
                    cost = d.cost_metered,
                    desc = d.description,
                );
            }
        }
        ReportFormat::Html => {
            println!(
                "<table class=\"vox-audit-gates\"><thead><tr>\
                 <th>name</th><th>block_ga</th><th>cost_metered</th><th>description</th>\
                 </tr></thead><tbody>"
            );
            for d in &descriptors {
                println!(
                    "<tr><td>{name}</td><td>{block}</td><td>{cost}</td><td>{desc}</td></tr>",
                    name = html_escape(&d.name),
                    block = d.block_ga,
                    cost = d.cost_metered,
                    desc = html_escape(&d.description),
                );
            }
            println!("</tbody></table>");
        }
    }
    Ok(())
}

/// Stable JSON shape for `--list-gates --format json` consumers (dashboards,
/// other tooling). Field names are intentionally `snake_case` to match the
/// repo-wide telemetry/contract conventions.
#[derive(Debug, serde::Serialize)]
struct GateDescriptor {
    name: String,
    gate: String,
    block_ga: bool,
    cost_metered: bool,
    description: String,
}

/// Envelope shape (A12, ratified 2026-05-15) that wraps the array of
/// [`GateDescriptor`]s. Matches the contract-wide `{schema_version, ...}`
/// convention used by `AuditReport` and other CR-L surfaces, so dashboard
/// consumers can branch on schema versions across future revisions.
#[derive(Debug, serde::Serialize)]
struct GateListingEnvelope<'a> {
    schema_version: u32,
    gates: &'a [GateDescriptor],
}

fn html_escape(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

/// Resolve `gate_name` to a `CrlGate` and dispatch via the umbrella registry.
/// `gate_name == "all"` runs every gate and aggregates the exit code per
/// `contracts/ci/vox-audit-contract.v1.yaml` §umbrella.
fn run_cr_l_gate(gate_name: &str, args: &AuditArgs) -> Result<()> {
    let common = build_common_args(args)?;

    if gate_name == "all" {
        if args.strict_block_ga {
            // v1.0 GA acceptance: foundation-first roll-up with
            // blocked_by_foundation + _snapshot artifact (CR-F0).
            let snap = vox_audit::run_ga_snapshot(&common, true);
            println!(
                "{}",
                serde_json::to_string_pretty(&snap)
                    .map_err(|err| anyhow::anyhow!("render GA snapshot: {err}"))?
            );
            if let Some(path) = &args.ga_baseline {
                let text = std::fs::read_to_string(path)
                    .map_err(|e| anyhow::anyhow!("read GA baseline {}: {e}", path.display()))?;
                let known = vox_audit::ga::parse_ga_baseline(&text)
                    .map_err(|e| anyhow::anyhow!("parse GA baseline {}: {e}", path.display()))?;
                let r = vox_audit::ga::ratchet(&snap, &known);
                let met = snap
                    .gates
                    .iter()
                    .filter(|g| g.tier != "tooling" && g.met)
                    .count();
                let total = snap.gates.iter().filter(|g| g.tier != "tooling").count();
                eprintln!(
                    "GA progress: {met}/{total} gates met (ga_met={}); {} known-unmet in {}",
                    snap.ga_met,
                    known.len(),
                    path.display()
                );
                for g in &r.newly_met {
                    eprintln!("GA ratchet: `{g}` is now met; remove it from the baseline");
                }
                if !r.regressions.is_empty() {
                    eprintln!(
                        "GA ratchet: REGRESSION, unmet and not known-unmet: {}",
                        r.regressions.join(", ")
                    );
                    std::process::exit(1);
                }
                std::process::exit(0);
            }
            std::process::exit(snap.exit_code);
        }
        let outcomes = vox_audit::run_all(&common);
        for outcome in &outcomes {
            render_outcome(&outcome.report, &common.format)?;
        }
        let exit_code = vox_audit::aggregate_exit_code(&outcomes);
        std::process::exit(exit_code.as_i32());
    }

    let Some(gate) = vox_audit::gate_from_name(gate_name) else {
        bail!(
            "unknown CR-L gate `{gate_name}`. Use `vox audit --list-gates` to see registered gates."
        );
    };
    let outcome = vox_audit::run_gate(gate, &common);
    render_outcome(&outcome.report, &common.format)?;
    std::process::exit(outcome.exit_code.as_i32());
}

fn render_outcome(
    report: &vox_audit::report::AuditReport,
    format: &vox_audit::report::ReportFormat,
) -> Result<()> {
    let text = report
        .render(*format)
        .map_err(|err| anyhow::anyhow!("render audit report: {err}"))?;
    println!("{text}");
    Ok(())
}

fn build_common_args(args: &AuditArgs) -> Result<vox_audit::CommonArgs> {
    let format =
        vox_audit::report::ReportFormat::parse(&args.format).map_err(|msg| anyhow::anyhow!(msg))?;
    Ok(vox_audit::CommonArgs {
        format,
        baseline: None,
        threshold: args.threshold,
        corpus: args.corpus.clone(),
        llm_panel: None,
        dry_run: args.dry_run,
        write_canonical_report: !args.no_canonical_report,
    })
}

// ---------------------------------------------------------------------------
// Helpers
// ---------------------------------------------------------------------------

/// Load and parse the manifest from `<root>/contracts/ci/check-targets.v1.yaml`.
fn load_manifest(root: &Path) -> Result<CheckManifest> {
    let path = root
        .join("contracts")
        .join("ci")
        .join("check-targets.v1.yaml");
    let content = std::fs::read_to_string(&path)
        .with_context(|| format!("read manifest at {}", path.display()))?;
    let manifest: CheckManifest =
        serde_yaml::from_str(&content).with_context(|| "parse check-targets.v1.yaml")?;
    if manifest.schema_version != 1 {
        bail!(
            "unsupported manifest schema_version {}; expected 1",
            manifest.schema_version
        );
    }
    Ok(manifest)
}

/// Return the subset of checks that match the supplied CLI filters.
fn filter_checks<'a>(checks: &'a [CheckEntry], args: &AuditArgs) -> Vec<&'a CheckEntry> {
    checks
        .iter()
        .filter(|c| {
            if let Some(ref cat) = args.category {
                if c.category != *cat {
                    return false;
                }
            }
            if args.quick && c.quick_skip {
                return false;
            }
            true
        })
        .collect()
}

/// Execute a single check; bail on non-zero exit.
fn run_check(check: &CheckEntry, root: &Path) -> Result<()> {
    let (program, rest) = check
        .command
        .split_first()
        .context("check command is empty")?;

    let status = Command::new(program)
        .args(rest)
        .current_dir(root)
        .status()
        .with_context(|| format!("spawn command for check `{}`", check.id))?;

    if !status.success() {
        bail!(
            "check `{}` failed with exit code {:?}",
            check.id,
            status.code()
        );
    }
    Ok(())
}

/// Walk parent directories from `start` until a `Cargo.toml` is found.
/// Returns `None` if the filesystem root is reached without finding one.
///
/// This is a lightweight fallback for environments where
/// `vox_repository::resolve_repo_root_for_ci` is unavailable.
#[allow(dead_code)]
fn find_cargo_root(start: &Path) -> Option<PathBuf> {
    let mut dir = start.to_path_buf();
    loop {
        if dir.join("Cargo.toml").exists() {
            return Some(dir);
        }
        if !dir.pop() {
            return None;
        }
    }
}

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

/// Write pretty-printed JSON to `path` only if its bytes differ from any existing file.
pub fn write_json_if_changed<T: serde::Serialize>(
    path: &std::path::Path,
    value: &T,
) -> anyhow::Result<bool> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let json = serde_json::to_string_pretty(value)?;
    if let Ok(existing) = std::fs::read(path)
        && existing == json.as_bytes()
    {
        return Ok(false);
    }
    std::fs::write(path, json)?;
    Ok(true)
}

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

const SELF_HEAL_PATCH_PLAN_SCHEMA_VERSION: u32 = 1;

fn write_self_heal_patch_plan(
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

fn load_self_heal_patch_plan(root: &Path, path: &Path) -> Result<Vec<SelfHealStagingCandidate>> {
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

const GH_PR_LIST_SYNC_LIMIT: usize = 200;

fn load_llm_verify_cache_for_heal_plan(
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

fn finalize_self_heal_staging_result(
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

fn plan_deduplicated_draft_prs(
    ledger: &mut vox_doc_pipeline::claims::self_heal_bot::BotMetricsLedger,
    candidates_to_stage: &[SelfHealStagingCandidate],
) -> Result<
    Vec<(
        vox_doc_pipeline::claims::self_heal_bot::BotDraftPrSpec,
        String,
    )>,
> {
    let mut planned_specs = Vec::new();
    let mut seen_docs = std::collections::BTreeSet::new();
    let mut seen_branches: std::collections::BTreeMap<String, String> =
        std::collections::BTreeMap::new();

    for item in candidates_to_stage {
        if !item.candidate.gate_report.passed || !item.candidate.doc_path.starts_with("docs/src/") {
            continue;
        }
        if !seen_docs.insert(item.candidate.doc_path.clone()) {
            continue;
        }
        let subsystem = vox_doc_pipeline::pipeline::openwiki_heal::derive_doc_subsystem(
            &item.candidate.doc_path,
        );
        let branch_name = format!("bot/doc-self-heal-{subsystem}");
        if let Some(first_doc) = seen_branches.get(&branch_name) {
            eprintln!(
                "warning: skipping {} because branch `{branch_name}` was already planned for {first_doc}",
                item.candidate.doc_path
            );
            continue;
        }
        let patch = vox_doc_pipeline::claims::self_heal_bot::CandidateDocPatch {
            subsystem,
            target_doc_path: item.candidate.doc_path.clone(),
            updated_markdown: item.candidate.patched_markdown.clone(),
            evidence_citations: item.evidence_citations.clone(),
            summary: item.candidate.summary.clone(),
        };
        match ledger.plan_or_update_draft_pr(&patch) {
            Ok(Some(spec)) => {
                if !spec.is_draft || spec.auto_merge {
                    bail!(
                        "refusing draft PR spec with is_draft={}, auto_merge={} for {}",
                        spec.is_draft,
                        spec.auto_merge,
                        spec.branch_name
                    );
                }
                seen_branches.insert(spec.branch_name.clone(), item.candidate.doc_path.clone());
                planned_specs.push((spec, item.candidate.patched_markdown.clone()));
            }
            Ok(None) => {
                eprintln!(
                    "Draft PR cap ({}) reached or bot auto-paused; skipping {}",
                    vox_doc_pipeline::claims::self_heal_bot::MAX_CONCURRENT_BOT_DRAFT_PRS,
                    item.candidate.doc_path
                );
            }
            Err(rej) => {
                eprintln!(
                    "warning: draft PR rejected for {}: {:?}",
                    item.candidate.doc_path, rej
                );
            }
        }
    }
    Ok(planned_specs)
}

fn grounded_backtick_symbols_from_spans(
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

/// Result of reconciling `BotMetricsLedger` from `gh pr list` JSON, including whether the
/// pagination ceiling (`GH_PR_LIST_SYNC_LIMIT`) was reached.
#[derive(Debug, Clone)]
pub struct BotMetricsSyncResult {
    pub ledger: vox_doc_pipeline::claims::self_heal_bot::BotMetricsLedger,
    pub total_records: usize,
    pub hit_limit_ceiling: bool,
}

/// Reconcile `BotMetricsLedger` from `gh pr list --json number,headRefName,state,mergedAt,files`
/// JSON output, counting only `bot/doc-self-heal-*` PRs (`HEAL-04`).
pub fn reconcile_bot_metrics_from_gh_json(
    existing: &vox_doc_pipeline::claims::self_heal_bot::BotMetricsLedger,
    raw_json: &str,
) -> Result<vox_doc_pipeline::claims::self_heal_bot::BotMetricsLedger> {
    Ok(reconcile_bot_metrics_from_gh_json_with_meta(existing, raw_json)?.ledger)
}

/// Reconcile `BotMetricsLedger` from `gh pr list` JSON while surfacing limit-ceiling truncation metadata.
pub fn reconcile_bot_metrics_from_gh_json_with_meta(
    existing: &vox_doc_pipeline::claims::self_heal_bot::BotMetricsLedger,
    raw_json: &str,
) -> Result<BotMetricsSyncResult> {
    #[derive(Debug, serde::Deserialize)]
    struct GhPrFileObj {
        path: String,
    }
    #[derive(Debug, serde::Deserialize)]
    #[serde(untagged)]
    enum GhPrFileEntry {
        Obj(GhPrFileObj),
        Str(String),
    }
    impl GhPrFileEntry {
        fn as_path(&self) -> &str {
            match self {
                Self::Obj(o) => &o.path,
                Self::Str(s) => s,
            }
        }
    }
    #[derive(Debug, serde::Deserialize)]
    #[serde(rename_all = "camelCase")]
    struct GhPrRecord {
        #[serde(default)]
        head_ref_name: String,
        #[serde(default)]
        state: String,
        #[serde(default)]
        merged_at: Option<String>,
        #[serde(default)]
        files: Vec<GhPrFileEntry>,
    }

    let records: Vec<GhPrRecord> =
        serde_json::from_str(raw_json).context("parse gh pr list JSON")?;
    let total_records = records.len();
    let hit_limit_ceiling = total_records >= GH_PR_LIST_SYNC_LIMIT;
    let mut open_draft_branches = std::collections::BTreeMap::new();
    let mut accepted_prs = 0usize;
    let mut rejected_prs = 0usize;

    for pr in records {
        if !pr.head_ref_name.starts_with("bot/doc-self-heal-") {
            continue;
        }
        let state_upper = pr.state.trim().to_ascii_uppercase();
        let is_merged = state_upper == "MERGED"
            || pr
                .merged_at
                .as_deref()
                .is_some_and(|s| !s.trim().is_empty());
        if state_upper == "OPEN" {
            let doc_path = pr
                .files
                .iter()
                .map(GhPrFileEntry::as_path)
                .find(|p| p.starts_with("docs/src/"))
                .or_else(|| {
                    pr.files
                        .iter()
                        .map(GhPrFileEntry::as_path)
                        .find(|p| !p.trim().is_empty())
                })
                .map(str::to_string)
                .or_else(|| existing.open_draft_branches.get(&pr.head_ref_name).cloned())
                .unwrap_or_default();
            open_draft_branches.insert(pr.head_ref_name, doc_path);
        } else if is_merged {
            accepted_prs += 1;
        } else if state_upper == "CLOSED" {
            rejected_prs += 1;
        }
    }

    Ok(BotMetricsSyncResult {
        ledger: vox_doc_pipeline::claims::self_heal_bot::BotMetricsLedger {
            schema_version: existing.schema_version.max(1),
            open_draft_branches,
            accepted_prs,
            rejected_prs,
            discarded_candidates: existing.discarded_candidates,
        },
        total_records,
        hit_limit_ceiling,
    })
}

fn parse_live_open_bot_draft_branches(
    raw_json: &str,
) -> Result<std::collections::BTreeSet<String>> {
    #[derive(Debug, serde::Deserialize)]
    #[serde(rename_all = "camelCase")]
    struct OpenPrHead {
        #[serde(default)]
        head_ref_name: String,
    }
    let records: Vec<OpenPrHead> =
        serde_json::from_str(raw_json).context("parse live open draft PR list JSON")?;
    Ok(records
        .into_iter()
        .map(|r| r.head_ref_name)
        .filter(|b| b.starts_with("bot/doc-self-heal-"))
        .collect())
}

fn should_skip_new_draft_pr(
    live_open_branches: &std::collections::BTreeSet<String>,
    branch_name: &str,
) -> bool {
    !live_open_branches.contains(branch_name)
        && live_open_branches.len()
            >= vox_doc_pipeline::claims::self_heal_bot::MAX_CONCURRENT_BOT_DRAFT_PRS
}

fn fetch_live_open_bot_draft_branches(
    repo_root: &Path,
) -> Result<std::collections::BTreeSet<String>> {
    let out = Command::new("gh")
        .args([
            "pr",
            "list",
            "--state",
            "open",
            "--search",
            "head:bot/doc-self-heal-",
            "--json",
            "headRefName",
        ])
        .current_dir(repo_root)
        .output()
        .context("invoke `gh pr list --state open --search head:bot/doc-self-heal-`")?;
    if !out.status.success() {
        bail!(
            "`gh pr list --state open --search head:bot/doc-self-heal-` failed with exit code {:?}: {}",
            out.status.code(),
            String::from_utf8_lossy(&out.stderr).trim()
        );
    }
    let raw_json = String::from_utf8_lossy(&out.stdout);
    parse_live_open_bot_draft_branches(&raw_json)
}

/// Fetch `origin/<branch_name>` into `refs/remotes/origin/<branch_name>` when it exists on `origin`
/// so `git push --force-with-lease` has an up-to-date tracking ref even on shallow/fresh clones.
/// Returns `Ok(false)` gracefully if the branch does not yet exist on `origin`.
#[cfg(test)]
fn fetch_origin_branch_if_exists(repo_root: &Path, branch_name: &str) -> Result<bool> {
    let ls_out = git_cmd_isolated(repo_root)
        .args(["ls-remote", "--exit-code", "--heads", "origin", branch_name])
        .output()
        .context("check remote draft PR branch via git ls-remote")?;
    if ls_out.status.code() == Some(2) {
        return Ok(false);
    }
    if !ls_out.status.success() {
        bail!(
            "git ls-remote origin {} failed: {}",
            branch_name,
            String::from_utf8_lossy(&ls_out.stderr).trim()
        );
    }
    let refspec = format!("refs/heads/{branch_name}:refs/remotes/origin/{branch_name}");
    let fetch_out = git_cmd_isolated(repo_root)
        .args(["fetch", "origin", &refspec])
        .output()
        .context("fetch existing origin draft PR branch before force-with-lease")?;
    if !fetch_out.status.success() {
        bail!(
            "git fetch origin {} failed: {}",
            branch_name,
            String::from_utf8_lossy(&fetch_out.stderr).trim()
        );
    }
    Ok(true)
}

fn git_cmd_isolated(cwd: &Path) -> Command {
    // vox-arch-check: allow git-exec
    let mut cmd = Command::new("git");
    for (k, _) in std::env::vars_os() {
        if k.to_string_lossy().starts_with("GIT_") {
            cmd.env_remove(&k);
        }
    }
    cmd.args(["-c", "core.quotePath=false"]);
    cmd.current_dir(cwd);
    cmd
}

/// Materialize a `BotDraftPrSpec` onto local branch `spec.branch_name` inside an ephemeral
/// detached git worktree so the primary checkout is never dirtied (`HEAL-04`).
pub fn materialize_draft_pr_branch_in_temp_worktree(
    repo_root: &Path,
    spec: &vox_doc_pipeline::claims::self_heal_bot::BotDraftPrSpec,
    patched_markdown: &str,
) -> Result<()> {
    if !spec.is_draft || spec.auto_merge {
        bail!(
            "refusing non-draft or auto-merge spec for `{}` (is_draft={}, auto_merge={})",
            spec.branch_name,
            spec.is_draft,
            spec.auto_merge
        );
    }
    if !spec.branch_name.starts_with("bot/doc-self-heal-") {
        bail!(
            "refusing draft PR materialization for non-self-heal branch `{}`",
            spec.branch_name
        );
    }
    if spec.modified_paths.len() != 1 {
        bail!(
            "expected exactly 1 target doc path in BotDraftPrSpec, got {}",
            spec.modified_paths.len()
        );
    }
    let target_rel = &spec.modified_paths[0];
    vox_doc_pipeline::claims::self_heal_bot::validate_bot_target_path(target_rel)
        .map_err(|rej| anyhow!("invalid bot target path `{target_rel}`: {rej:?}"))?;

    if spec.target_base.trim().is_empty() || spec.target_base.trim().starts_with('-') {
        bail!("invalid target_base ref `{}`", spec.target_base);
    }
    let base_ref = if git_cmd_isolated(repo_root)
        .args(["rev-parse", "--verify", spec.target_base.trim()])
        .output()
        .is_ok_and(|o| o.status.success())
    {
        spec.target_base.trim()
    } else {
        bail!(
            "target_base ref `{}` does not exist in {}",
            spec.target_base,
            repo_root.display()
        );
    };

    let tmp = tempfile::tempdir().context("create ephemeral worktree tempdir")?;
    let wt_dir = tmp.path().join("wt");

    struct WorktreeCleanup<'a> {
        repo_root: &'a Path,
        wt_dir: &'a Path,
        active: bool,
    }
    impl Drop for WorktreeCleanup<'_> {
        fn drop(&mut self) {
            if self.active {
                let _ = git_cmd_isolated(self.repo_root)
                    .args(["worktree", "remove", "--force"])
                    .arg(self.wt_dir)
                    .output();
            }
        }
    }

    let add_out = git_cmd_isolated(repo_root)
        .args(["worktree", "add", "--detach"])
        .arg(&wt_dir)
        .arg(base_ref)
        .output()
        .context("spawn git worktree add")?;
    if !add_out.status.success() {
        bail!(
            "git worktree add failed: {}",
            String::from_utf8_lossy(&add_out.stderr).trim()
        );
    }
    let mut guard = WorktreeCleanup {
        repo_root,
        wt_dir: &wt_dir,
        active: true,
    };

    let target_full = wt_dir.join(target_rel);
    if target_full.exists()
        && std::fs::symlink_metadata(&target_full).is_ok_and(|m| m.file_type().is_symlink())
    {
        bail!(
            "refusing to write through symlink inside temp worktree: {}",
            target_full.display()
        );
    }
    if let Some(parent) = target_full.parent() {
        std::fs::create_dir_all(parent)
            .with_context(|| format!("create parent dirs for {}", target_full.display()))?;
    }
    std::fs::write(&target_full, patched_markdown)
        .with_context(|| format!("write patched doc {}", target_full.display()))?;

    let stage_out = git_cmd_isolated(&wt_dir)
        .args(["add", "--", target_rel])
        .output()
        .context("spawn git add in temp worktree")?;
    if !stage_out.status.success() {
        bail!(
            "git add failed in temp worktree: {}",
            String::from_utf8_lossy(&stage_out.stderr).trim()
        );
    }

    let diff_out = git_cmd_isolated(&wt_dir)
        .args(["diff", "--cached", "--name-only", "-z"])
        .output()
        .context("spawn git diff --cached --name-only -z")?;
    if !diff_out.status.success() {
        bail!(
            "git diff --cached --name-only -z failed: {}",
            String::from_utf8_lossy(&diff_out.stderr).trim()
        );
    }
    let staged: Vec<String> = diff_out
        .stdout
        .split(|&b| b == 0)
        .filter(|s| !s.is_empty())
        .map(|s| String::from_utf8_lossy(s).trim().replace('\\', "/"))
        .filter(|l| !l.is_empty())
        .collect();
    if staged != vec![target_rel.clone()] {
        bail!(
            "refusing commit: staged paths {:?} did not match strictly [{}]",
            staged,
            target_rel
        );
    }

    let commit_out = git_cmd_isolated(&wt_dir)
        .args([
            "-c",
            "user.name=vox-doc-bot",
            "-c",
            "user.email=vox-doc-bot@users.noreply.github.com",
            "-c",
            "commit.gpgsign=false",
            "-c",
            "core.hooksPath=/dev/null",
            "commit",
            "-m",
            &spec.title,
        ])
        .output()
        .context("spawn git commit in temp worktree")?;
    if !commit_out.status.success() {
        bail!(
            "git commit failed in temp worktree: {}",
            String::from_utf8_lossy(&commit_out.stderr).trim()
        );
    }

    let sha_out = git_cmd_isolated(&wt_dir)
        .args(["rev-parse", "HEAD"])
        .output()
        .context("resolve commit sha in temp worktree")?;
    if !sha_out.status.success() {
        bail!(
            "git rev-parse HEAD failed in temp worktree: {}",
            String::from_utf8_lossy(&sha_out.stderr).trim()
        );
    }
    let commit_sha = String::from_utf8_lossy(&sha_out.stdout).trim().to_string();

    let branch_out = git_cmd_isolated(repo_root)
        .args(["branch", "-f", &spec.branch_name, &commit_sha])
        .output()
        .context("update local draft PR branch")?;
    if !branch_out.status.success() {
        bail!(
            "git branch -f {} {} failed: {}",
            spec.branch_name,
            commit_sha,
            String::from_utf8_lossy(&branch_out.stderr).trim()
        );
    }

    let rm_out = git_cmd_isolated(repo_root)
        .args(["worktree", "remove", "--force"])
        .arg(&wt_dir)
        .output()
        .context("remove ephemeral temp worktree")?;
    guard.active = false;
    if !rm_out.status.success() {
        bail!(
            "git worktree remove failed: {}",
            String::from_utf8_lossy(&rm_out.stderr).trim()
        );
    }
    Ok(())
}

fn push_and_open_or_update_draft_pr(
    repo_root: &Path,
    spec: &vox_doc_pipeline::claims::self_heal_bot::BotDraftPrSpec,
    live_open_branches: &mut std::collections::BTreeSet<String>,
) -> Result<bool> {
    let existing_out = Command::new("gh")
        .args([
            "pr",
            "list",
            "--state",
            "open",
            "--head",
            &spec.branch_name,
            "--json",
            "number",
        ])
        .current_dir(repo_root)
        .output()
        .context("check existing open draft PR via gh")?;
    if !existing_out.status.success() {
        bail!(
            "gh pr list for `{}` failed: {}",
            spec.branch_name,
            String::from_utf8_lossy(&existing_out.stderr).trim()
        );
    }
    let existing: Vec<serde_json::Value> =
        serde_json::from_slice(&existing_out.stdout).unwrap_or_default();
    let existing_pr_num = existing
        .first()
        .and_then(|v| v.get("number"))
        .and_then(|v| v.as_u64());

    if existing_pr_num.is_none() {
        let refreshed_live = fetch_live_open_bot_draft_branches(repo_root)?;
        *live_open_branches = refreshed_live;
        if should_skip_new_draft_pr(live_open_branches, &spec.branch_name) {
            eprintln!(
                "Live GitHub open Draft PR cap ({}) reached (open={}); refusing to create new Draft PR for `{}`",
                vox_doc_pipeline::claims::self_heal_bot::MAX_CONCURRENT_BOT_DRAFT_PRS,
                live_open_branches.len(),
                spec.branch_name
            );
            return Ok(false);
        }
    }

    let ls_out = git_cmd_isolated(repo_root)
        .args([
            "ls-remote",
            "--heads",
            "origin",
            &format!("refs/heads/{}", spec.branch_name),
        ])
        .output()
        .context("read expected remote tip via git ls-remote")?;
    if !ls_out.status.success() {
        bail!(
            "git ls-remote for `{}` failed: {}",
            spec.branch_name,
            String::from_utf8_lossy(&ls_out.stderr).trim()
        );
    }
    let expected_sha = String::from_utf8_lossy(&ls_out.stdout)
        .split_whitespace()
        .next()
        .unwrap_or("")
        .to_string();
    let lease_arg = format!(
        "--force-with-lease=refs/heads/{}:{expected_sha}",
        spec.branch_name
    );
    let push_out = git_cmd_isolated(repo_root)
        .args(["push", &lease_arg, "origin", &spec.branch_name])
        .output()
        .context("push draft PR branch to origin")?;
    if !push_out.status.success() {
        bail!(
            "git push {} failed: {}",
            spec.branch_name,
            String::from_utf8_lossy(&push_out.stderr).trim()
        );
    }

    if let Some(num) = existing_pr_num {
        let edit_out = Command::new("gh")
            .args([
                "pr",
                "edit",
                &num.to_string(),
                "--title",
                &spec.title,
                "--body",
                &spec.body,
            ])
            .current_dir(repo_root)
            .output()
            .context("update existing draft PR via gh")?;
        if !edit_out.status.success() {
            bail!(
                "gh pr edit #{num} failed: {}",
                String::from_utf8_lossy(&edit_out.stderr).trim()
            );
        }
        live_open_branches.insert(spec.branch_name.clone());
    } else {
        // Strictly `--draft`; NEVER auto-merge or call `gh pr merge`.
        let create_out = Command::new("gh")
            .args([
                "pr",
                "create",
                "--draft",
                "--base",
                &spec.target_base,
                "--head",
                &spec.branch_name,
                "--title",
                &spec.title,
                "--body",
                &spec.body,
            ])
            .current_dir(repo_root)
            .output()
            .context("create draft PR via gh")?;
        if !create_out.status.success() {
            bail!(
                "gh pr create --draft for `{}` failed: {}",
                spec.branch_name,
                String::from_utf8_lossy(&create_out.stderr).trim()
            );
        }
        live_open_branches.insert(spec.branch_name.clone());
    }
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The manifest file must be present and parse without error.
    #[test]
    fn manifest_parses_from_repo_root() {
        // Walk from the manifest file's known location relative to this source
        // file: crates/vox-cli/src/commands/audit.rs → repo root is 5 levels up.
        let src = std::path::Path::new(file!());
        // file!() gives a relative path from repo root; convert to absolute.
        let abs = std::env::current_dir()
            .expect("cwd")
            .join(src)
            .canonicalize()
            .unwrap_or_else(|_| std::path::PathBuf::from(file!()));

        // Walk upward to find Cargo.toml (workspace root).
        let mut root = abs.as_path();
        let manifest_path = loop {
            let candidate = root.join("contracts/ci/check-targets.v1.yaml");
            if candidate.exists() {
                break candidate;
            }
            match root.parent() {
                Some(p) => root = p,
                None => {
                    // If we can't find it (e.g. in a detached worktree without the
                    // contracts dir), skip the test rather than fail.
                    eprintln!("skip: contracts/ci/check-targets.v1.yaml not found from {abs:?}");
                    return;
                }
            }
        };

        let content = std::fs::read_to_string(&manifest_path).expect("read check-targets.v1.yaml");
        let manifest: CheckManifest =
            serde_yaml::from_str(&content).expect("parse check-targets.v1.yaml");
        assert_eq!(manifest.schema_version, 1, "schema_version must be 1");
        assert!(
            !manifest.checks.is_empty(),
            "manifest must list at least one check"
        );
        // All checks must have non-empty ids and commands.
        for check in &manifest.checks {
            assert!(!check.id.is_empty(), "check id must not be empty");
            assert!(
                !check.command.is_empty(),
                "check `{}` command must not be empty",
                check.id
            );
        }
    }

    /// `filter_checks` by category must return only matching entries.
    #[test]
    fn filter_by_category() {
        let checks = vec![
            CheckEntry {
                id: "fmt".into(),
                description: "fmt".into(),
                category: "lint".into(),
                blocking: true,
                runs_on: vec!["ci".into()],
                rust_only: true,
                command: vec!["cargo".into(), "fmt".into()],
                quick_skip: false,
            },
            CheckEntry {
                id: "arch-check".into(),
                description: "arch".into(),
                category: "arch".into(),
                blocking: true,
                runs_on: vec!["ci".into()],
                rust_only: true,
                command: vec!["cargo".into(), "run".into()],
                quick_skip: false,
            },
        ];

        let args = AuditArgs {
            command: None,
            category: Some("lint".into()),
            list: false,
            dry_run: false,
            quick: false,
            gate: None,
            list_gates: false,
            format: "json".into(),
            corpus: None,
            threshold: None,
            no_canonical_report: false,
            strict_block_ga: false,
            ga_baseline: None,
        };
        let filtered = filter_checks(&checks, &args);
        assert_eq!(filtered.len(), 1);
        assert_eq!(filtered[0].id, "fmt");
    }

    // -----------------------------------------------------------------------
    // CR-L gate bridge (B1) — verify routing into `vox_audit::registry()`.
    // -----------------------------------------------------------------------

    fn args_for_gate(gate: &str) -> AuditArgs {
        AuditArgs {
            command: None,
            category: None,
            list: false,
            dry_run: false,
            quick: false,
            gate: Some(gate.into()),
            list_gates: false,
            format: "json".into(),
            corpus: None,
            threshold: None,
            no_canonical_report: true,
            strict_block_ga: false,
            ga_baseline: None,
        }
    }

    #[test]
    fn build_common_args_round_trips_format_and_corpus() {
        let args = AuditArgs {
            // vox-arch-check: allow abs-path
            corpus: Some(std::path::PathBuf::from("/tmp/contracts")),
            threshold: Some(0.5),
            ..args_for_gate("retirement")
        };
        let common = build_common_args(&args).expect("build common args");
        assert_eq!(common.threshold, Some(0.5));
        assert_eq!(
            common.corpus.as_deref(),
            // vox-arch-check: allow abs-path
            Some(std::path::Path::new("/tmp/contracts"))
        );
        assert!(
            !common.write_canonical_report,
            "no_canonical_report: true should disable writing"
        );
    }

    #[test]
    fn build_common_args_rejects_bad_format_string() {
        let args = AuditArgs {
            format: "xml".into(),
            ..args_for_gate("retirement")
        };
        assert!(build_common_args(&args).is_err());
    }

    #[test]
    fn gate_descriptor_serializes_to_stable_json_shape() {
        // The dashboard and other tooling consume this JSON; lock the
        // field names so a rename here is a contract change.
        let d = GateDescriptor {
            name: "retirement".into(),
            gate: "L6Retirement".into(),
            block_ga: true,
            cost_metered: false,
            description: "CR-L6 description".into(),
        };
        let json = serde_json::to_string(&d).expect("ser");
        assert!(json.contains("\"name\":\"retirement\""));
        assert!(json.contains("\"gate\":\"L6Retirement\""));
        assert!(json.contains("\"block_ga\":true"));
        assert!(json.contains("\"cost_metered\":false"));
        assert!(json.contains("\"description\":\"CR-L6 description\""));
    }

    #[test]
    fn gate_listing_envelope_serializes_with_schema_version() {
        // A12: dashboards consume the envelope, not a bare array. The
        // top-level shape must match `{schema_version: 1, gates: [...]}`.
        let descriptors = vec![GateDescriptor {
            name: "retirement".into(),
            gate: "L6Retirement".into(),
            block_ga: true,
            cost_metered: false,
            description: "x".into(),
        }];
        let envelope = GateListingEnvelope {
            schema_version: 1,
            gates: &descriptors,
        };
        let json = serde_json::to_string(&envelope).expect("ser");
        assert!(
            json.starts_with("{\"schema_version\":1"),
            "envelope must start with schema_version field; got {json}"
        );
        assert!(json.contains("\"gates\":["));
        assert!(json.contains("\"name\":\"retirement\""));
    }

    #[test]
    fn html_escape_handles_special_chars() {
        assert_eq!(
            html_escape("<a href=\"x\">&amp;</a>"),
            "&lt;a href=&quot;x&quot;&gt;&amp;amp;&lt;/a&gt;"
        );
    }

    #[test]
    fn gate_from_name_resolves_known_gates_via_vox_audit() {
        // Smoke-check that the bridge depends on the same registry as the
        // umbrella binary — every thing_name must round-trip.
        for gate in vox_audit::CrlGate::all() {
            let name = gate.thing_name();
            assert_eq!(vox_audit::gate_from_name(name), Some(gate));
        }
        assert_eq!(vox_audit::gate_from_name("does-not-exist"), None);
    }

    /// `filter_checks` with `--quick` skips `quick_skip: true` entries.
    #[test]
    fn filter_quick_skip() {
        let checks = vec![
            CheckEntry {
                id: "slow".into(),
                description: "slow check".into(),
                category: "test".into(),
                blocking: false,
                runs_on: vec!["ci".into()],
                rust_only: true,
                command: vec!["cargo".into(), "test".into()],
                quick_skip: true,
            },
            CheckEntry {
                id: "fast".into(),
                description: "fast check".into(),
                category: "lint".into(),
                blocking: true,
                runs_on: vec!["ci".into()],
                rust_only: false,
                command: vec!["cargo".into(), "fmt".into()],
                quick_skip: false,
            },
        ];

        let args = AuditArgs {
            command: None,
            category: None,
            list: false,
            dry_run: false,
            quick: true,
            gate: None,
            list_gates: false,
            format: "json".into(),
            corpus: None,
            threshold: None,
            no_canonical_report: false,
            strict_block_ga: false,
            ga_baseline: None,
        };
        let filtered = filter_checks(&checks, &args);
        assert_eq!(filtered.len(), 1);
        assert_eq!(filtered[0].id, "fast");
    }

    #[test]
    fn write_json_if_changed_skips_identical_bytes_and_writes_diff() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("nested/report.json");
        let payload = serde_json::json!({ "schema_version": 1, "items": ["a", "b"] });
        assert!(write_json_if_changed(&path, &payload).unwrap());
        let first_bytes = std::fs::read(&path).unwrap();
        assert!(!write_json_if_changed(&path, &payload).unwrap());
        assert_eq!(std::fs::read(&path).unwrap(), first_bytes);
        let updated = serde_json::json!({ "schema_version": 1, "items": ["a", "b", "c"] });
        assert!(write_json_if_changed(&path, &updated).unwrap());
        assert_ne!(std::fs::read(&path).unwrap(), first_bytes);
    }
}

#[cfg(test)]
mod phase_717_heal_tests {
    use super::*;
    use vox_doc_pipeline::claims::llm_verifier::{
        ClaimEntailmentJudge, ClaimVerdictKind, DocClaimCandidate, EvidenceSpan, JudgeOutput,
        load_evidence_spans_jailed,
    };
    use vox_doc_pipeline::claims::self_heal_bot::{BotDraftPrSpec, BotMetricsLedger};
    use vox_doc_pipeline::pipeline::openwiki_heal::{
        ProseSectionSlice, SectionProseRewriter, plan_retired_symbol_fixes,
        synthesize_section_scoped_prose_heal,
    };

    #[test]
    fn reconcile_bot_metrics_from_gh_json_counts_open_merged_and_closed_unmerged_self_heal_prs() {
        let existing = BotMetricsLedger {
            schema_version: 1,
            open_draft_branches: std::collections::BTreeMap::from([(
                "bot/doc-self-heal-stale".to_string(),
                "docs/src/stale.md".to_string(),
            )]),
            accepted_prs: 99,
            rejected_prs: 99,
            discarded_candidates: 7,
        };
        let payload = serde_json::json!([
            {
                "number": 101,
                "headRefName": "bot/doc-self-heal-arch",
                "state": "OPEN",
                "mergedAt": null,
                "files": [{"path": "docs/src/architecture/overview.md"}]
            },
            {
                "number": 102,
                "headRefName": "bot/doc-self-heal-cli",
                "state": "MERGED",
                "mergedAt": "2026-12-20T00:00:00Z",
                "files": [{"path": "docs/src/reference/cli.md"}]
            },
            {
                "number": 103,
                "headRefName": "bot/doc-self-heal-db",
                "state": "MERGED",
                "mergedAt": "2026-12-21T00:00:00Z",
                "files": [{"path": "docs/src/reference/db.md"}]
            },
            {
                "number": 104,
                "headRefName": "bot/doc-self-heal-bad",
                "state": "CLOSED",
                "mergedAt": null,
                "files": [{"path": "docs/src/reference/bad.md"}]
            },
            {
                "number": 105,
                "headRefName": "bot/docs-drift-refresh",
                "state": "OPEN",
                "mergedAt": null,
                "files": [{"path": "contracts/reports/docs-freshness/ledger.v1.json"}]
            }
        ])
        .to_string();

        let reconciled =
            reconcile_bot_metrics_from_gh_json(&existing, &payload).expect("reconcile");
        assert_eq!(reconciled.open_draft_branches.len(), 1);
        assert_eq!(
            reconciled
                .open_draft_branches
                .get("bot/doc-self-heal-arch")
                .map(String::as_str),
            Some("docs/src/architecture/overview.md")
        );
        assert_eq!(reconciled.accepted_prs, 2);
        assert_eq!(reconciled.rejected_prs, 1);
        assert_eq!(reconciled.discarded_candidates, 7);
        assert!(!reconciled.is_auto_paused());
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
    fn materialize_draft_pr_branch_in_temp_worktree_commits_only_target_doc_without_dirtying_main_checkout()
     {
        let tmp = tempfile::tempdir().expect("tempdir");
        let root = tmp.path();
        std::fs::create_dir_all(root.join("docs/src")).unwrap();
        let orig_md = "---\ntitle: \"Guide\"\nstatus: \"current\"\n---\n\n# Guide\n\nOld text.\n";
        let patched_md =
            "---\ntitle: \"Guide\"\nstatus: \"current\"\n---\n\n# Guide\n\nNew text.\n";
        std::fs::write(root.join("docs/src/guide.md"), orig_md).unwrap();
        std::fs::write(root.join("README.md"), "# Untouched\n").unwrap();

        let run_git = |args: &[&str]| {
            // vox-arch-check: allow git-exec
            let mut cmd = Command::new("git");
            for (k, _) in std::env::vars_os() {
                if k.to_string_lossy().starts_with("GIT_") {
                    cmd.env_remove(&k);
                }
            }
            let out = cmd.args(args).current_dir(root).output().expect("git");
            assert!(
                out.status.success(),
                "git {:?} failed: {}",
                args,
                String::from_utf8_lossy(&out.stderr)
            );
            String::from_utf8_lossy(&out.stdout).trim().to_string()
        };

        run_git(&["init", "-b", "main"]);
        run_git(&["config", "user.name", "Test"]);
        run_git(&["config", "user.email", "test@example.com"]);
        run_git(&["config", "commit.gpgsign", "false"]);
        run_git(&["add", "."]);
        run_git(&["commit", "-m", "initial"]);

        let spec = BotDraftPrSpec {
            branch_name: "bot/doc-self-heal-guide".to_string(),
            target_base: "main".to_string(),
            is_draft: true,
            auto_merge: false,
            updated_in_place: false,
            title: "docs(guide): self-heal drift in docs/src/guide.md".to_string(),
            body: "body".to_string(),
            modified_paths: vec!["docs/src/guide.md".to_string()],
        };

        materialize_draft_pr_branch_in_temp_worktree(root, &spec, patched_md)
            .expect("materialize branch");

        assert_eq!(run_git(&["rev-parse", "--abbrev-ref", "HEAD"]), "main");
        assert!(
            run_git(&["status", "--porcelain"]).is_empty(),
            "main checkout must remain clean"
        );
        assert_eq!(
            std::fs::read_to_string(root.join("docs/src/guide.md")).unwrap(),
            orig_md
        );
        let changed = run_git(&["diff", "--name-only", "main..bot/doc-self-heal-guide"]);
        assert_eq!(changed, "docs/src/guide.md");
        let branch_content = run_git(&["show", "bot/doc-self-heal-guide:docs/src/guide.md"]);
        assert_eq!(branch_content, patched_md.trim_end_matches('\n'));
    }

    #[test]
    fn fetch_origin_branch_if_exists_handles_new_and_existing_remote_branches_for_force_with_lease()
    {
        let tmp = tempfile::tempdir().expect("tempdir");
        let bare = tmp.path().join("origin.git");
        let repo = tmp.path().join("work");
        std::fs::create_dir_all(&bare).unwrap();
        std::fs::create_dir_all(&repo).unwrap();

        let run_git = |cwd: &Path, args: &[&str]| {
            let out = git_cmd_isolated(cwd).args(args).output().expect("git");
            assert!(
                out.status.success(),
                "git {:?} in {} failed: {}",
                args,
                cwd.display(),
                String::from_utf8_lossy(&out.stderr)
            );
        };

        run_git(&bare, &["init", "--bare", "-b", "main"]);
        run_git(&repo, &["init", "-b", "main"]);
        run_git(&repo, &["config", "user.name", "Test"]);
        run_git(&repo, &["config", "user.email", "test@example.com"]);
        run_git(&repo, &["config", "commit.gpgsign", "false"]);
        std::fs::write(repo.join("README.md"), "# Init\n").unwrap();
        run_git(&repo, &["add", "."]);
        run_git(&repo, &["commit", "-m", "init"]);
        run_git(
            &repo,
            &["remote", "add", "origin", &bare.display().to_string()],
        );
        run_git(&repo, &["push", "-u", "origin", "main"]);

        // 1. New branch does not exist on origin -> graceful Ok(false)
        let branch = "bot/doc-self-heal-guide";
        run_git(&repo, &["branch", branch, "HEAD"]);
        assert!(!fetch_origin_branch_if_exists(&repo, branch).expect("ls-remote new"));
        run_git(&repo, &["push", "--force-with-lease", "origin", branch]);

        // 2. Delete local tracking ref to simulate fresh shallow runner where remote branch exists
        run_git(
            &repo,
            &["update-ref", "-d", &format!("refs/remotes/origin/{branch}")],
        );
        // Make a new commit on the branch
        std::fs::write(repo.join("README.md"), "# Updated\n").unwrap();
        run_git(&repo, &["checkout", branch]);
        run_git(&repo, &["add", "README.md"]);
        run_git(&repo, &["commit", "-m", "update"]);
        run_git(&repo, &["checkout", "main"]);

        // Fetching existing remote branch restores refs/remotes/origin/<branch> so --force-with-lease succeeds
        assert!(fetch_origin_branch_if_exists(&repo, branch).expect("fetch existing"));
        run_git(&repo, &["push", "--force-with-lease", "origin", branch]);
    }

    #[test]
    fn phase_717_remediation_guards_live_pr_cap_limit_warning_branch_dedup_cache_errors_and_staging_errors()
     {
        // 1. Live open PR cap fail-closed logic
        let live_json = serde_json::json!([
            {"headRefName": "bot/doc-self-heal-a"},
            {"headRefName": "bot/doc-self-heal-b"},
            {"headRefName": "bot/doc-self-heal-c"},
            {"headRefName": "unrelated-branch"}
        ])
        .to_string();
        let live = parse_live_open_bot_draft_branches(&live_json).expect("parse live");
        assert_eq!(live.len(), 3);
        assert!(
            should_skip_new_draft_pr(&live, "bot/doc-self-heal-d"),
            "4th new branch must be skipped when live_open >= 3"
        );
        assert!(
            !should_skip_new_draft_pr(&live, "bot/doc-self-heal-a"),
            "existing open branch may update in place"
        );

        // 2. --sync-bot-metrics limit 200 ceiling detection
        let existing = BotMetricsLedger::default();
        let mut arr = Vec::new();
        for i in 0..GH_PR_LIST_SYNC_LIMIT {
            arr.push(serde_json::json!({
                "number": i + 1,
                "headRefName": "other-branch",
                "state": "CLOSED",
                "mergedAt": null,
                "files": []
            }));
        }
        let at_limit = reconcile_bot_metrics_from_gh_json_with_meta(
            &existing,
            &serde_json::Value::Array(arr.clone()).to_string(),
        )
        .expect("reconcile at limit");
        assert!(at_limit.hit_limit_ceiling);
        arr.pop();
        let below_limit = reconcile_bot_metrics_from_gh_json_with_meta(
            &existing,
            &serde_json::Value::Array(arr).to_string(),
        )
        .expect("reconcile below limit");
        assert!(!below_limit.hit_limit_ceiling);

        // 3. Branch deduplication skips second colliding doc (e.g. docs/src/foo.md vs docs/src/foo.mdx)
        let make_cand = |doc_path: &str| SelfHealStagingCandidate {
            candidate: vox_doc_pipeline::pipeline::openwiki_heal::Tier2ProseHealCandidate {
                doc_path: doc_path.to_string(),
                summary: "fix".to_string(),
                unified_diff: String::new(),
                original_hash: "h".to_string(),
                patched_markdown: "---\ntitle: T\n---\n\n# T\n\nBody.\n".to_string(),
                evidence_citations: vec!["[src/lib.rs:L1-L1]".to_string()],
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
            evidence_citations: vec!["[src/lib.rs:L1-L1]".to_string()],
            evidence_spans: vec![],
        };
        let mut ledger = BotMetricsLedger::default();
        let planned = plan_deduplicated_draft_prs(
            &mut ledger,
            &[
                make_cand("docs/src/reference/foo.md"),
                make_cand("docs/src/reference/foo.mdx"),
            ],
        )
        .expect("plan dedup");
        assert_eq!(planned.len(), 1, "colliding branch_name must be skipped");
        assert_eq!(
            planned[0].0.modified_paths,
            vec!["docs/src/reference/foo.md"]
        );

        // 4. Corrupt llm-verify-cache.v1.json surfaces parse Err (missing returns Ok(None))
        let tmp = tempfile::tempdir().unwrap();
        let missing = tmp.path().join("missing.json");
        assert!(
            load_llm_verify_cache_for_heal_plan(&missing)
                .unwrap()
                .is_none()
        );
        let corrupt = tmp.path().join("corrupt.json");
        std::fs::write(&corrupt, "{not valid json").unwrap();
        assert!(load_llm_verify_cache_for_heal_plan(&corrupt).is_err());

        // 5. finalize_self_heal_staging_result returns Err on DB error or non-empty outcome.errors
        assert!(finalize_self_heal_staging_result(Err(anyhow!("connect failed"))).is_err());
        assert!(
            finalize_self_heal_staging_result(Ok(SelfHealStagingOutcome {
                staged_ids: vec!["p1".into()],
                errors: vec!["p2 failed".into()],
            }))
            .is_err()
        );
        assert!(
            finalize_self_heal_staging_result(Ok(SelfHealStagingOutcome {
                staged_ids: vec!["p1".into()],
                errors: vec![],
            }))
            .is_ok()
        );

        // 6. Whole-token grounding rejects `rs`/`src`/`fn` substrings and citation paths
        let spans = vec![EvidenceSpan {
            citation: "[crates/demo/src/lib.rs:L1-L1]".into(),
            text: "pub const TIMEOUT_SECS: u64 = 45; // fn_src_rs".into(),
        }];
        let syms = grounded_backtick_symbols_from_spans(
            "Use `TIMEOUT_SECS`, never `TIMEOUT`, `rs`, `src`, or `fn`.",
            &spans,
        );
        assert!(syms.contains("TIMEOUT_SECS"));
        assert!(!syms.contains("TIMEOUT"));
        assert!(!syms.contains("rs"));
        assert!(!syms.contains("src"));
        assert!(!syms.contains("fn"));
    }
}

fn handle_audit_golden_set(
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

fn handle_attest_golden_set(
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

fn handle_consolidate_duplicates(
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

fn handle_triage_lifecycle(
    root: &Path,
    format: &str,
    apply: bool,
    dry_run: bool,
) -> Result<(
    vox_doc_pipeline::claims::LifecycleTriageReport,
    Vec<String>,
    String,
)> {
    let registry = vox_doc_pipeline::claims::GroundTruthRegistry::load(root)?;
    let report = vox_doc_pipeline::claims::triage_corpus_lifecycle(root, &registry)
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

fn handle_ratchet_report(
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
            handle_triage_lifecycle(root, "json", false, false).expect("dry run triage");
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
            handle_triage_lifecycle(root, "jsonl", true, false).expect("apply triage");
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
        ])
        .expect("parse custom verify budget flags");
        assert!(custom.a.verify_llm);
        assert_eq!(custom.a.verify_max_claims, 40);
        assert_eq!(custom.a.verify_max_tokens, 25_000);
        assert_eq!(
            verify_budget_from_args(&custom.a),
            DocVerifyBudget {
                max_tokens_per_run: 25_000,
                max_claims_per_run: 40,
            }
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
