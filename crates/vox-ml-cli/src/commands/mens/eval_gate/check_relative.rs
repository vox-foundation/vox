//! Per-spoke gating for `vox mens eval-gate`: one resolver for every claimed spoke, a relative
//! verdict for `relative_v2` policies and the legacy floors for the rest. Writes
//! `gate_receipt.<spoke>.json` only; the root `gate_receipt.json` is never touched here.

use std::collections::BTreeMap;
use std::path::Path;

use anyhow::{Context, Result, anyhow};
use serde_json::{Value, json};
use vox_eval::gate_state::{RECEIPT_SCHEMA, canonical_json, spoke_gates_json};
use vox_eval::paired_ni::NiVerdict;
use vox_eval::relative_gate::{
    self, PairTags, RELATIVE_RULE, RelativePolicy, RelativeVerdict, SuiteObservation, SuiteResult,
    SuiteRole, Verdict,
};
use vox_eval::suite_report::SuiteReport;
use vox_populi::mens::frozen_baselines::{self, FrozenBaselineEntry};
use vox_populi::mens::gate_policy::{self, ResolvedSpokeGate};
use vox_populi::mens::tensor::adapter_card::{locate_adapter, sha256_file_hex};
use vox_populi::mens::tensor::domain_profiles::DomainProfilesFile;

use super::check_run::{
    GateResult, check_leakage_precondition_for_run, resolve_run_corpus_targets,
    run_declared_training_targets,
};
use super::policy_lint::{base_rates_from_index, lint_policy_value};
use super::relative_support::{
    checkpoint_scorer, gate_row, items_of, mtime_unix, observe, read_json, rel_to,
    source_commit_of, tags_of, verify_weights,
};

/// The commit that last touched a policy file, and when.
#[derive(Debug, Clone)]
pub(crate) struct PolicyCommit {
    pub commit: String,
    pub unix: u64,
}

/// What gating one claimed spoke came to.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum SpokeOutcome {
    /// A receipt was written; the code is 0 only for a passing verdict.
    Gated(i32),
    /// The spoke has no `eval_gate`: nothing to judge, nothing written, no effect on the exit code.
    NotGated,
    /// The gate could not be applied (no pin, bad policy, dirty policy, wrong weights): no receipt.
    Refused,
}

/// Leakage precondition over a run dir; injected so tests need not hold the held-out suites.
pub(crate) type LeakageCheck = fn(&Path, &mut Vec<GateResult>);

pub(crate) fn production_leakage(run_dir: &Path, rows: &mut Vec<GateResult>) {
    check_leakage_precondition_for_run(Some(run_dir), rows);
}

/// `policy_rel` must be committed and clean: a policy edited after the fact judges nothing.
pub(crate) fn policy_commit_from_git(root: &Path, rel: &str) -> Result<PolicyCommit, String> {
    let git = |args: &[&str]| -> Result<String, String> {
        let out = std::process::Command::new("git")
            .arg("-C")
            .arg(root)
            .args(args)
            .output()
            .map_err(|e| format!("cannot run git for {rel}: {e}"))?;
        if !out.status.success() {
            return Err(format!(
                "git {} failed for {rel}: {}",
                args[0],
                String::from_utf8_lossy(&out.stderr).trim()
            ));
        }
        Ok(String::from_utf8_lossy(&out.stdout).trim().to_string())
    };
    let status = git(&["status", "--porcelain", "--", rel])?;
    if status.starts_with("??") {
        return Err(format!(
            "{rel} is not committed (untracked); commit the policy before judging with it"
        ));
    }
    if !status.is_empty() {
        return Err(format!(
            "{rel} has uncommitted changes; commit the policy before judging with it"
        ));
    }
    let log = git(&["log", "-1", "--format=%H %ct", "--", rel])?;
    let (commit, unix) = log
        .split_once(' ')
        .and_then(|(c, t)| Some((c.to_string(), t.parse::<u64>().ok()?)))
        .ok_or_else(|| format!("{rel} is not committed"))?;
    Ok(PolicyCommit { commit, unix })
}

/// Fold the side findings into a verdict. Leakage only ever softens a PASS; changed item files
/// make any verdict inconclusive, since the comparison no longer holds.
/// Marker text in a receipt's reason when the training data could not be scanned.
const LEAKAGE_UNVERIFIED: &str = "training leakage not verified";

/// Whether the leakage check covered what the run trained on: the run's manifests name at least
/// one training file or directory that exists, and the scan applied and found nothing. A check
/// that scanned nothing is "not verified", never "clean".
fn leakage_verified(training_targets: usize, leakage: &[GateResult]) -> bool {
    training_targets > 0
        && leakage
            .iter()
            .all(|r| r.passed && !r.message.contains("not applicable"))
}

fn apply_findings(
    verdict: &mut RelativeVerdict,
    missing: &[String],
    items_changed: &[String],
    leakage: &[GateResult],
    leakage_verified: bool,
) {
    missing.iter().for_each(|m| verdict.reasons.push(m.clone()));
    if !items_changed.is_empty() {
        verdict.reasons.push(format!(
            "item files changed since the baseline was frozen: {}",
            items_changed.join(", ")
        ));
        verdict.verdict = Verdict::Inconclusive;
    }
    for r in leakage.iter().filter(|r| !r.passed && r.block) {
        verdict
            .reasons
            .push(format!("leakage precondition failed: {}", r.message));
        if verdict.verdict == Verdict::Pass {
            verdict.verdict = Verdict::Inconclusive;
        }
    }
    // The verdict stands, but it must never read as if contamination had been ruled out.
    if !leakage_verified {
        verdict.reasons.push(format!(
            "{LEAKAGE_UNVERIFIED}: no training file of this run could be located, so the held-out overlap check did not cover its training data"
        ));
    }
}

fn relative_receipt(
    run_dir: &Path,
    root: &Path,
    resolved: &ResolvedSpokeGate,
    policy_val: Value,
    commit: &PolicyCommit,
    leakage: LeakageCheck,
    adapter_check: (bool, String),
) -> Result<(Value, i32)> {
    let policy: RelativePolicy = serde_json::from_value(policy_val)
        .with_context(|| format!("invalid relative policy {}", resolved.policy_rel))?;
    let index = frozen_baselines::load_index(root).map_err(|e| anyhow!(e))?;
    let entry =
        frozen_baselines::entry_for_pin(&index, &resolved.base_pin).map_err(|e| anyhow!(e))?;

    let mut wanted = vec![policy.primary.suite.clone()];
    wanted.extend(policy.combined_of.iter().cloned());
    let (mut usable, mut missing, mut observations) = (Vec::new(), Vec::new(), Vec::new());
    for suite in &wanted {
        if !entry.suites.contains_key(suite) {
            missing.push(format!(
                "no frozen base for {suite} under {}, so it cannot be judged",
                resolved.base_pin
            ));
        } else if !run_dir.join(format!("suite_report.{suite}.json")).is_file() {
            missing.push(format!("no adapter report for {suite}"));
        } else {
            observations.push(observe(run_dir, root, entry, suite)?);
            usable.push(suite.clone());
        }
    }
    let items_changed: Vec<String> = usable
        .iter()
        .filter(|s| {
            let frozen = &entry.suites[*s];
            frozen_baselines::items_blake3(root, &frozen.items)
                .ok()
                .as_deref()
                != Some(frozen.items_blake3.as_str())
        })
        .cloned()
        .collect();

    let mut verdict = relative_gate::judge(&policy, &observations);
    let mut leakage_rows = Vec::new();
    leakage(run_dir, &mut leakage_rows);
    let targets = run_declared_training_targets(run_dir, root);
    let leakage_ok = leakage_verified(targets, &leakage_rows);
    apply_findings(
        &mut verdict,
        &missing,
        &items_changed,
        &leakage_rows,
        leakage_ok,
    );

    let card = read_json(&run_dir.join("adapter_card.json")).unwrap_or(Value::Null);
    let mut inputs =
        frozen_baselines::bound_inputs(run_dir, root, entry, &usable).map_err(|e| anyhow!(e))?;
    let mut datasets: Vec<&String> = usable.iter().flat_map(|s| &entry.suites[s].items).collect();
    datasets.sort();
    datasets.dedup();
    inputs["adapter_sha256"] = card.get("adapter_sha256").cloned().unwrap_or(Value::Null);
    inputs["slice_blake3"] = json!({});
    inputs["grader"] = json!(RELATIVE_RULE);
    inputs["datasets"] = json!(datasets);

    let receipt_path = run_dir.join(format!("gate_receipt.{}.json", resolved.spoke));
    let prior_commit = source_commit_of(&receipt_path)
        .or_else(|| source_commit_of(&run_dir.join("gate_receipt.json")))
        .unwrap_or_else(|| "unrecorded".to_string());
    let mtimes: BTreeMap<&String, Option<u64>> = usable
        .iter()
        .map(|s| {
            (
                s,
                mtime_unix(&run_dir.join(format!("suite_report.{s}.json"))),
            )
        })
        .collect();
    let verdict_label = if entry.prompt_layout == "legacy" {
        format!("{}, old prompt layout", verdict.verdict.as_str())
    } else {
        verdict.verdict.as_str().to_string()
    };
    let argv: Vec<String> = std::env::args()
        .enumerate()
        .map(|(i, a)| {
            if i == 0 {
                Path::new(&a)
                    .file_name()
                    .map_or(a.clone(), |n| n.to_string_lossy().into())
            } else {
                rel_to(root, Path::new(&a))
            }
        })
        .collect();
    let mut gates: Vec<Value> = verdict
        .suites
        .iter()
        .map(|s| gate_row(s, &verdict))
        .collect();
    gates.extend(leakage_rows.iter().map(|r| {
        if leakage_ok || !r.passed {
            json!({ "name": r.name, "passed": r.passed, "block": r.block, "message": r.message })
        } else {
            // A clean scan that covered no training data is not a pass.
            let message = format!(
                "not verified: {} (training files located: {targets})",
                r.message
            );
            json!({ "name": r.name, "passed": false, "block": false, "message": message })
        }
    }));
    let timestamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs());
    let receipt = json!({
        "schema": RECEIPT_SCHEMA,
        "timestamp_unix": timestamp,
        // Information only: staleness is decided by the hashes below, not by the binary.
        "source_commit": env!("VOX_GIT_HASH"),
        "run_dir": rel_to(root, run_dir),
        "policy": resolved.policy_rel,
        "policy_blake3": gate_policy::policy_blake3(Some(root), &resolved.policy_rel)
            .map_err(|e| anyhow!(e))?,
        "policy_commit": commit.commit,
        "policy_commit_unix": commit.unix,
        "spoke": resolved.spoke,
        "verdict": verdict.verdict,
        "verdict_reason": verdict.reasons.join("; "),
        "overall_passed": verdict.verdict == Verdict::Pass,
        "prompt_layout": entry.prompt_layout,
        "training_data_scanned": resolve_run_corpus_targets(Some(run_dir), Some(root)).1.len(),
        "leakage_verified": leakage_ok,
        "provenance": {
            "outputs_commit": "unrecorded",
            "prior_receipt_source_commit": prior_commit,
            "report_mtimes_unix": mtimes,
            "verdict_label": verdict_label,
            "argv": argv,
            "scorer_commit": inputs["scorer_commit"],
            "adapter_sha256_verified": adapter_check.0,
            "adapter_sha256_note": adapter_check.1,
        },
        "relative": verdict,
        "gates": gates,
        "inputs": inputs,
    });
    let code = i32::from(verdict.verdict != Verdict::Pass);
    print_verdict(&resolved.spoke, &policy, &verdict, &receipt_path);
    Ok((receipt, code))
}

fn print_verdict(spoke: &str, policy: &RelativePolicy, v: &RelativeVerdict, receipt: &Path) {
    println!("{spoke}: {}", v.verdict.as_str().to_uppercase());
    if let Some((c, p)) = v.suites[0].counts.zip(v.suites[0].p_value) {
        println!(
            "  primary {}: {} gains / {} losses over {} items, p = {p:.4}",
            v.suites[0].suite, c.gains, c.losses, c.n
        );
    }
    println!(
        "  design power {:.3} for +{:.2} at discordance {:.2} (observed-discordance power {:.3}, information only)",
        v.design_power, policy.primary.effect, policy.primary.design_discordance, v.observed_power
    );
    v.reasons.iter().for_each(|r| println!("  {r}"));
    println!("  receipt: {}", receipt.display());
}

/// Legacy floors via `check_run`, written in the receipt shape `run_gate` always used, now with
/// the report and item hashes and scorer commit bound.
fn legacy_receipt(
    run_dir: &Path,
    root: &Path,
    resolved: &ResolvedSpokeGate,
    policy_val: &Value,
) -> Result<(Value, i32)> {
    let results = super::check_run(run_dir, &root.join(&resolved.policy_rel))?;
    let passed = !results.iter().any(|r| !r.passed && r.block);
    let card = read_json(&run_dir.join("adapter_card.json")).unwrap_or(Value::Null);
    let bound = frozen_baselines::legacy_bound_inputs(
        run_dir,
        root,
        &gate_policy::policy_suite_files(policy_val),
    )
    .map_err(|e| anyhow!(e))?;
    let mut inputs = json!({
        "adapter_sha256": card.get("adapter_sha256").cloned().unwrap_or(Value::Null),
        "base_pin": resolved.base_pin,
        "slice_blake3": {},
        "grader": vox_eval::qwen_reasoning::GRADER_ID,
        "decode_blake3": null,
        "suites": {},
        "datasets": [],
    });
    for (k, v) in bound.as_object().into_iter().flatten() {
        inputs[k] = v.clone();
    }
    let timestamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs());
    let receipt = json!({
        "schema": RECEIPT_SCHEMA,
        "timestamp_unix": timestamp,
        "source_commit": env!("VOX_GIT_HASH"),
        "run_dir": rel_to(root, run_dir),
        "policy": resolved.policy_rel,
        "policy_blake3": gate_policy::policy_blake3(Some(root), &resolved.policy_rel)
            .map_err(|e| anyhow!(e))?,
        "spoke": resolved.spoke,
        "overall_passed": passed,
        "gates": results.iter().map(|r| json!({
            "name": r.name, "passed": r.passed, "block": r.block, "message": r.message,
        })).collect::<Vec<_>>(),
        "inputs": inputs,
    });
    println!(
        "{}: {}",
        resolved.spoke,
        if passed { "PASS" } else { "FAIL" }
    );
    Ok((receipt, i32::from(!passed)))
}

/// Gate `spoke` for `run_dir`, with the policy commit and leakage check injectable.
pub(crate) fn gate_spoke_with(
    run_dir: &Path,
    root: &Path,
    spoke: &str,
    commit: Option<PolicyCommit>,
    leakage: LeakageCheck,
) -> Result<SpokeOutcome> {
    let refuse = |why: String| {
        eprintln!("eval-gate {spoke}: {why}");
        Ok(SpokeOutcome::Refused)
    };
    let resolved = match gate_policy::resolve_spoke_gate(run_dir, root, spoke) {
        Ok(Some(r)) => r,
        Ok(None) => {
            println!("{spoke}: not gated (no eval_gate in domain-profiles)");
            return Ok(SpokeOutcome::NotGated);
        }
        Err(e) => return refuse(e),
    };
    let policy_val = super::policy::load_policy_value(&root.join(&resolved.policy_rel))?;
    let rates = match base_rates_from_index(root) {
        Ok(r) => r,
        Err(e) => return refuse(e),
    };
    let lint = lint_policy_value(&policy_val, &rates);
    if !lint.is_empty() {
        return refuse(format!(
            "{} fails the policy lint: {}",
            resolved.policy_rel,
            lint.join("; ")
        ));
    }
    let commit = match commit.map_or_else(|| policy_commit_from_git(root, &resolved.policy_rel), Ok)
    {
        Ok(c) => c,
        Err(e) => return refuse(e),
    };
    let card = read_json(&run_dir.join("adapter_card.json")).unwrap_or(Value::Null);
    let adapter_check = match verify_weights(run_dir, &card) {
        Ok(c) => c,
        Err(e) => return refuse(e),
    };
    if resolved.relative && card.get("adapter_sha256").and_then(Value::as_str).is_none() {
        return refuse(
            "adapter_card.json has no adapter_sha256, so a receipt could not be bound to these weights"
                .to_string(),
        );
    }

    let made = if resolved.relative {
        relative_receipt(
            run_dir,
            root,
            &resolved,
            policy_val,
            &commit,
            leakage,
            adapter_check,
        )
    } else {
        legacy_receipt(run_dir, root, &resolved, &policy_val)
    };
    let (receipt, code) = match made {
        Ok(made) => made,
        Err(e) => return refuse(format!("{e:#}")),
    };
    let receipt_path = run_dir.join(format!("gate_receipt.{spoke}.json"));
    std::fs::write(&receipt_path, serde_json::to_string_pretty(&receipt)?)
        .with_context(|| format!("write {}", receipt_path.display()))?;

    let profiles = DomainProfilesFile::load(Some(root))?;
    let claimed = super::spokes_of_run(run_dir, &profiles).0;
    let rows =
        gate_policy::applying_rows(&gate_policy::spoke_gate_rows(run_dir, Some(root)), &claimed);
    let spoke_gates = spoke_gates_json(
        card.get("adapter_sha256").and_then(Value::as_str),
        Some(&resolved.base_pin),
        &rows,
    );
    std::fs::write(
        run_dir.join("spoke_gates.json"),
        serde_json::to_string_pretty(&spoke_gates)?,
    )?;
    Ok(SpokeOutcome::Gated(code))
}

/// [`gate_spoke_with`] with the policy commit read from git and the real leakage check.
pub(crate) fn gate_spoke(run_dir: &Path, root: &Path, spoke: &str) -> Result<SpokeOutcome> {
    gate_spoke_with(run_dir, root, spoke, None, production_leakage)
}

/// Gate every claimed spoke; 1 when any is refused or does not pass, 0 otherwise.
pub(crate) fn gate_claimed_spokes(
    run_dir: &Path,
    root: &Path,
    claimed: &[String],
    commit: Option<PolicyCommit>,
    leakage: LeakageCheck,
) -> i32 {
    let mut exit = 0;
    for spoke in claimed {
        let outcome = gate_spoke_with(run_dir, root, spoke, commit.clone(), leakage);
        exit |= match outcome {
            Ok(SpokeOutcome::Gated(code)) => code,
            Ok(SpokeOutcome::NotGated) => 0,
            Ok(SpokeOutcome::Refused) => 1,
            Err(e) => {
                eprintln!("eval-gate {spoke}: {e:#}");
                1
            }
        };
    }
    exit
}

/// Judge `spoke` for `run_dir`. Returns `0` only for a passing verdict; a spoke with no
/// `eval_gate` prints "not gated" and returns `0`.
pub fn run_spoke_gate(run_dir: &Path, spoke: &str) -> Result<i32> {
    let root = vox_corpus::training::contract::find_workspace_root()
        .context("eval-gate --spoke needs the vox workspace root")?;
    Ok(match gate_spoke(run_dir, &root, spoke)? {
        SpokeOutcome::Gated(code) => code,
        SpokeOutcome::NotGated => 0,
        SpokeOutcome::Refused => 1,
    })
}

#[cfg(test)]
#[path = "check_relative_tests.rs"]
mod tests;
