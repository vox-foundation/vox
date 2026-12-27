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

use anyhow::{Context, Result, bail};
use clap::{Args, Subcommand};
use std::path::{Path, PathBuf};
use std::process::Command;

use crate::audit_effort::EffortArgs;
use crate::audit_route::EffortRouteArgs;

mod docs_cli;
mod docs_handlers;
mod docs_ledger;
mod docs_openwiki;
mod golden_cli;
mod org_cli;
mod scaffold_cli;
mod self_heal_metrics;
mod self_heal_patch_plan;
mod self_heal_plan;
mod self_heal_pr;
mod self_heal_staging;
mod snapshot_compare;

pub use docs_cli::DocsAuditArgs;
pub use scaffold_cli::{ScaffoldCandidate, ScaffoldPlanFile};
pub use self_heal_metrics::{
    BotMetricsSyncResult, reconcile_bot_metrics_from_gh_json,
    reconcile_bot_metrics_from_gh_json_with_meta,
};
pub use self_heal_pr::materialize_draft_pr_branch_in_temp_worktree;
pub use self_heal_staging::{
    SelfHealPatchPlanFile, SelfHealStagingCandidate, SelfHealStagingOutcome,
    stage_candidates_into_voxdb,
};

#[cfg(test)]
pub(in crate::audit) use self_heal_staging::{
    SELF_HEAL_PATCH_PLAN_SCHEMA_VERSION, load_self_heal_patch_plan, write_self_heal_patch_plan,
};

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
        return snapshot_compare::run_list_cr_l_gates_with_format(&format);
    }
    if let Some(gate_name) = args.gate.as_deref() {
        if gate_name == "core" {
            return run_core_gates_summary();
        }
        return snapshot_compare::run_cr_l_gate(gate_name, args);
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
            docs_cli::run_docs_audit(&root, args)?;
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

pub(super) fn git_cmd_isolated(cwd: &Path) -> Command {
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
