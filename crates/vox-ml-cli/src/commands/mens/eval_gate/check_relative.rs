//! `vox mens eval-gate --spoke <name>`: judge one spoke against its frozen base and
//! write `gate_receipt.<spoke>.json`. The root `gate_receipt.json` is never touched.

use std::path::Path;

use anyhow::{Context, Result, anyhow, bail};
use serde_json::{Value, json};
use vox_eval::gate_state::{RECEIPT_SCHEMA, canonical_json, spoke_gates_json};
use vox_eval::paired_ni::NiVerdict;
use vox_eval::relative_gate::{
    self, PairTags, RELATIVE_RULE, RelativePolicy, RelativeVerdict, SuiteObservation, SuiteResult,
    SuiteRole, Verdict,
};
use vox_eval::suite_report::SuiteReport;
use vox_populi::mens::frozen_baselines::{self, FrozenBaselineEntry};
use vox_populi::mens::gate_policy;
use vox_populi::mens::tensor::domain_profiles::DomainProfilesFile;

fn read_json(path: &Path) -> Result<Value> {
    let raw = vox_bounded_fs::read_utf8_path_capped(path)?;
    serde_json::from_str(&raw).with_context(|| format!("invalid JSON in {}", path.display()))
}

fn items_of(report: &SuiteReport) -> Vec<(String, bool)> {
    report
        .items
        .iter()
        .map(|i| (i.id.clone(), i.passed))
        .collect()
}

fn tags_of(report: &SuiteReport, default_layout: &str, scorer: String) -> PairTags {
    PairTags {
        prompt_layout: report
            .inputs
            .get("prompt")
            .cloned()
            .unwrap_or_else(|| default_layout.to_string()),
        decode: canonical_json(&report.decode),
        scorer,
    }
}

/// Scorer id from the first line of the run's per-item checkpoint, if it has one.
fn checkpoint_scorer(run_dir: &Path, suite: &str) -> String {
    let path = run_dir.join(format!("suite_report.{suite}.ckpt.jsonl"));
    vox_bounded_fs::read_utf8_path_capped_opt(&path)
        .and_then(|raw| serde_json::from_str::<Value>(raw.lines().next()?).ok())
        .and_then(|v| {
            v.pointer("/inputs/scorer")
                .and_then(Value::as_str)
                .map(ToString::to_string)
        })
        .unwrap_or_else(|| "unrecorded".to_string())
}

fn observe(
    run_dir: &Path,
    root: &Path,
    entry: &FrozenBaselineEntry,
    suite: &str,
) -> Result<SuiteObservation> {
    // The control is always the tracked report, never a copy found in the run dir.
    let base = frozen_baselines::load_base_report(root, entry, suite).map_err(|e| anyhow!(e))?;
    let path = run_dir.join(format!("suite_report.{suite}.json"));
    let adapter: SuiteReport = serde_json::from_value(read_json(&path)?)
        .with_context(|| format!("invalid suite report {}", path.display()))?;
    Ok(SuiteObservation {
        suite: suite.to_string(),
        adapter: items_of(&adapter),
        base: items_of(&base),
        adapter_tags: tags_of(&adapter, "legacy", checkpoint_scorer(run_dir, suite)),
        base_tags: tags_of(
            &base,
            &entry.prompt_layout,
            entry.suites[suite].scorer.clone(),
        ),
    })
}

fn gate_row(result: &SuiteResult, verdict: &RelativeVerdict) -> Value {
    let role = match result.role {
        SuiteRole::Primary => "primary",
        SuiteRole::Guard => "guard",
        SuiteRole::Diagnostic => "diagnostic",
    };
    let block = result.role == SuiteRole::Primary;
    let numbers = match (result.counts, result.p_value) {
        (Some(c), Some(p)) => format!(
            "{} gains / {} losses over {} items, two-sided p = {p:.4}",
            c.gains, c.losses, c.n
        ),
        _ => "items could not be paired".to_string(),
    };
    // A side suite's row follows what `judge` decided about it, not a second rule.
    let passed = if block {
        verdict.verdict == Verdict::Pass
    } else {
        result.counts.is_some()
            && !result.holm_regression
            && matches!(result.ni, None | Some(NiVerdict::NonInferior))
    };
    let message = if block {
        format!("{role}: {numbers}; verdict {}", verdict.verdict.as_str())
    } else {
        let note = match (result.holm_regression, result.ni) {
            (true, _) => "; Holm-significant regression",
            (_, Some(NiVerdict::Inferior)) => "; inferior beyond the margin",
            (_, Some(NiVerdict::Inconclusive)) => "; non-inferiority not shown",
            _ => "",
        };
        format!("{role}: {numbers}{note}")
    };
    json!({ "name": result.suite, "passed": passed, "block": block, "message": message })
}

/// Judge `spoke` for `run_dir`. Returns `0` only for a passing verdict.
pub fn run_spoke_gate(run_dir: &Path, spoke: &str) -> Result<i32> {
    let root = vox_corpus::training::contract::find_workspace_root()
        .context("eval-gate --spoke needs the vox workspace root")?;
    let profiles = DomainProfilesFile::load(Some(&root))?;
    let policy_rel = profiles
        .profiles
        .get(spoke)
        .and_then(|p| p.eval_gate.clone())
        .with_context(|| format!("spoke {spoke} has no eval_gate in domain-profiles.yaml"))?;
    let policy_val = super::policy::load_policy_value(&root.join(&policy_rel))?;
    if policy_val.get("rule").and_then(Value::as_str) != Some(RELATIVE_RULE) {
        bail!(
            "{policy_rel} is not a {RELATIVE_RULE} policy; legacy spokes use `eval-gate` without --spoke"
        );
    }
    let policy: RelativePolicy = serde_json::from_value(policy_val)
        .with_context(|| format!("invalid relative policy {policy_rel}"))?;
    if policy.spoke != spoke {
        bail!("{policy_rel} is for spoke {}, not {spoke}", policy.spoke);
    }

    let index = frozen_baselines::load_index(&root).map_err(|e| anyhow!(e))?;
    let pinned = frozen_baselines::base_pin_of(run_dir).and_then(|pin| {
        frozen_baselines::entry_for_pin(&index, &pin).map(|entry| (pin.clone(), entry))
    });
    let (base_pin, entry) = match pinned {
        Ok(found) => found,
        Err(e) => {
            eprintln!("eval-gate --spoke {spoke}: {e}");
            return Ok(1);
        }
    };

    let mut suites = vec![policy.primary.suite.clone()];
    suites.extend(policy.combined_of.iter().cloned());
    let observations = suites
        .iter()
        .map(|s| observe(run_dir, &root, entry, s))
        .collect::<Result<Vec<_>>>()?;
    let verdict = relative_gate::judge(&policy, &observations);

    let card = read_json(&run_dir.join("adapter_card.json"))?;
    let adapter_sha256 = card.get("adapter_sha256").and_then(Value::as_str);
    let mut inputs =
        frozen_baselines::bound_inputs(run_dir, &root, entry, &suites).map_err(|e| anyhow!(e))?;
    let mut datasets: Vec<&String> = suites.iter().flat_map(|s| &entry.suites[s].items).collect();
    datasets.sort();
    datasets.dedup();
    inputs["adapter_sha256"] = json!(adapter_sha256);
    inputs["slice_blake3"] = json!({});
    inputs["grader"] = json!(RELATIVE_RULE);
    inputs["datasets"] = json!(datasets);

    let policy_blake3 =
        gate_policy::policy_blake3(Some(&root), &policy_rel).map_err(|e| anyhow!(e))?;
    let timestamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs());
    let receipt = json!({
        "schema": RECEIPT_SCHEMA,
        "timestamp_unix": timestamp,
        // Information only: staleness is decided by the hashes below, not by the binary.
        "source_commit": env!("VOX_GIT_HASH"),
        "run_dir": run_dir.display().to_string(),
        "policy": policy_rel,
        "policy_blake3": policy_blake3,
        "spoke": spoke,
        "verdict": verdict.verdict,
        "verdict_reason": verdict.reasons.join("; "),
        "overall_passed": verdict.verdict == Verdict::Pass,
        "prompt_layout": entry.prompt_layout,
        "relative": verdict,
        "gates": verdict
            .suites
            .iter()
            .map(|s| gate_row(s, &verdict))
            .collect::<Vec<_>>(),
        "inputs": inputs,
    });
    let receipt_path = run_dir.join(format!("gate_receipt.{spoke}.json"));
    std::fs::write(&receipt_path, serde_json::to_string_pretty(&receipt)?)
        .with_context(|| format!("write {}", receipt_path.display()))?;

    let claimed = super::spokes_of_run(run_dir, &profiles).0;
    let rows = gate_policy::applying_rows(
        &gate_policy::spoke_gate_rows(run_dir, Some(&root)),
        &claimed,
    );
    let spoke_gates = spoke_gates_json(adapter_sha256, Some(&base_pin), &rows);
    std::fs::write(
        run_dir.join("spoke_gates.json"),
        serde_json::to_string_pretty(&spoke_gates)?,
    )?;

    println!("{spoke}: {}", verdict.verdict.as_str().to_uppercase());
    if let Some((c, p)) = verdict.suites[0].counts.zip(verdict.suites[0].p_value) {
        println!(
            "  primary {}: {} gains / {} losses over {} items, p = {p:.4}",
            verdict.suites[0].suite, c.gains, c.losses, c.n
        );
    }
    println!(
        "  design power {:.3} for +{:.2} at discordance {:.2} (observed-discordance power {:.3}, information only)",
        verdict.design_power,
        policy.primary.effect,
        policy.primary.design_discordance,
        verdict.observed_power
    );
    for reason in &verdict.reasons {
        println!("  {reason}");
    }
    println!("  receipt: {}", receipt_path.display());

    Ok(i32::from(verdict.verdict != Verdict::Pass))
}

#[cfg(test)]
#[path = "check_relative_tests.rs"]
mod tests;
