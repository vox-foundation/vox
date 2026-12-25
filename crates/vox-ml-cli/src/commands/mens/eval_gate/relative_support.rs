//! Observation and provenance helpers for `check_relative`: turn frozen baselines and adapter
//! reports into paired observations, verify weights, and read what an earlier receipt recorded.

use std::path::Path;

use anyhow::{Context, Result, anyhow};
use serde_json::{Value, json};
use vox_eval::gate_state::canonical_json;
use vox_eval::paired_ni::NiVerdict;
use vox_eval::relative_gate_v2::{
    PairTags, RelativeVerdict, SuiteObservation, SuiteResult, SuiteRole, Verdict,
};
use vox_eval::suite_report::SuiteReport;
use vox_populi::mens::frozen_baselines::{self, FrozenBaselineEntry};
use vox_populi::mens::tensor::adapter_card::{locate_adapter, sha256_file_hex};

pub(super) fn read_json(path: &Path) -> Result<Value> {
    let raw = vox_bounded_fs::read_utf8_path_capped(path)?;
    serde_json::from_str(&raw).with_context(|| format!("invalid JSON in {}", path.display()))
}

pub(super) fn items_of(report: &SuiteReport) -> Vec<(String, bool)> {
    report
        .items
        .iter()
        .map(|i| (i.id.clone(), i.passed))
        .collect()
}

pub(super) fn tags_of(report: &SuiteReport, default_layout: &str, scorer: String) -> PairTags {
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
pub(super) fn checkpoint_scorer(run_dir: &Path, suite: &str) -> String {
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

pub(super) fn observe(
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

pub(super) fn gate_row(result: &SuiteResult, verdict: &RelativeVerdict) -> Value {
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

/// A path under `root` as `root`-relative text, so a tracked receipt holds no home directory.
/// An absolute path outside `root` is reduced to its file name; a relative one is kept.
pub(super) fn rel_to(root: &Path, p: &Path) -> String {
    match p.strip_prefix(root) {
        Ok(rel) => rel.display().to_string(),
        Err(_) if p.is_absolute() => p
            .file_name()
            .map_or_else(String::new, |n| n.to_string_lossy().into_owned()),
        Err(_) => p.display().to_string(),
    }
}

/// `adapter_sha256` of the weights file against the card. Err when both exist and disagree.
pub(super) fn verify_weights(run_dir: &Path, card: &Value) -> Result<(bool, String), String> {
    let card_sha = card.get("adapter_sha256").and_then(Value::as_str);
    let Some(weights) = locate_adapter(run_dir) else {
        return Ok((
            false,
            "weights not present; the card's adapter_sha256 was used".into(),
        ));
    };
    let actual = sha256_file_hex(&weights).map_err(|e| e.to_string())?;
    match card_sha {
        Some(want) if want == actual => Ok((true, "weights hash matches the card".into())),
        _ => Err(format!(
            "adapter weights hash {actual} differs from the card's adapter_sha256 {card_sha:?}"
        )),
    }
}

pub(super) fn mtime_unix(path: &Path) -> Option<u64> {
    let modified = std::fs::metadata(path).ok()?.modified().ok()?;
    modified
        .duration_since(std::time::UNIX_EPOCH)
        .ok()
        .map(|d| d.as_secs())
}

pub(super) fn source_commit_of(path: &Path) -> Option<String> {
    read_json(path)
        .ok()?
        .get("source_commit")
        .and_then(Value::as_str)
        .map(ToString::to_string)
}
