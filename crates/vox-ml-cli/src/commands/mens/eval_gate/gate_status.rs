//! `vox mens gate-status`: per-run, per-spoke gate state read from receipts. File IO only (no GPU,
//! network or Hugging Face code is reachable from here).

use std::cmp::Ordering;
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result};
use serde::Serialize;
use serde_json::{Value, json};
use vox_eval::gate_state::{SpokeGateRow, spoke_gates_json};
use vox_populi::mens::tensor::domain_profiles::DomainProfilesFile;
use vox_populi::mens::{frozen_baselines, gate_policy};

pub const SCHEMA: &str = "vox_mens_gate_status_v1";

#[derive(Debug, clap::Args)]
pub struct GateStatusArgs {
    /// Directory whose immediate sub-directories are adapter runs.
    #[arg(long, default_value = "mens/runs")]
    pub runs_dir: PathBuf,
    /// Only show this spoke.
    #[arg(long)]
    pub spoke: Option<String>,
    /// Print an object with `schema`, `generated_unix`, `source_commit` and `rows`.
    #[arg(long, default_value_t = false)]
    pub json: bool,
    /// Print one markdown table row per cell, with absolute pass rates labelled report-only.
    #[arg(long, default_value_t = false)]
    pub markdown: bool,
    /// Rewrite `spoke_gates.json` in each run directory from the recomputed rows.
    #[arg(long, default_value_t = false)]
    pub write: bool,
}

/// One cell of the spoke x run matrix.
#[derive(Debug, Clone, Serialize)]
pub struct GateStatusRow {
    pub spoke: String,
    /// Base model size from the frozen index (`4B`), `None` when the pin is unknown.
    pub size: Option<String>,
    /// Workspace-relative when under the root; `None` for a spoke no run claims.
    pub run_dir: Option<String>,
    pub state: String,
    /// The receipt's own verdict (`pass`/`fail`/`inconclusive`), when it has one.
    pub verdict: Option<String>,
    /// `Some(false)` when the receipt could not check its training data for held-out leakage.
    pub leakage_verified: Option<bool>,
    pub reason: String,
    /// The receipt's `relative` block.
    pub relative: Option<Value>,
    /// The exact command that re-judges a cell that is not `passed`.
    pub regate_command: Option<String>,
}

/// The runs under `runs_dir` that carry an adapter card, sorted by path.
fn run_dirs(runs_dir: &Path) -> Vec<PathBuf> {
    let mut runs: Vec<PathBuf> = std::fs::read_dir(runs_dir)
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.join("adapter_card.json").is_file())
        .collect();
    runs.sort();
    runs
}

/// The gate rows that apply to `run`: the ladder row plus every row of a claimed spoke.
fn applying(
    run: &Path,
    root: &Path,
    profiles: &DomainProfilesFile,
) -> (Vec<String>, Vec<SpokeGateRow>) {
    let claimed = super::spokes_of_run(run, profiles).0;
    let rows = gate_policy::applying_rows(&gate_policy::spoke_gate_rows(run, Some(root)), &claimed);
    (claimed, rows)
}

fn read_json(path: &Path) -> Option<Value> {
    serde_json::from_str(&std::fs::read_to_string(path).ok()?).ok()
}

fn shown_path(run: &Path, root: &Path) -> String {
    let abs = std::path::absolute(run).unwrap_or_else(|_| run.to_path_buf());
    abs.strip_prefix(root)
        .unwrap_or(run)
        .to_string_lossy()
        .into_owned()
}

/// `4B` -> 4.0, `0.8B` -> 0.8; unparsable sizes sort last.
fn size_key(size: Option<&str>) -> f64 {
    size.and_then(|s| s.trim_end_matches(['B', 'b']).parse().ok())
        .unwrap_or(f64::MAX)
}

/// One row per spoke an adapter run claims, for every run under `runs_dir`, plus a `not_run` row
/// for every spoke with an `eval_gate` that no run claims. Sorted by spoke, then base size.
pub fn collect_rows(runs_dir: &Path, root: &Path) -> Vec<GateStatusRow> {
    let Ok(profiles) = DomainProfilesFile::load(Some(root)) else {
        return Vec::new();
    };
    let index = frozen_baselines::load_index(root).ok();
    let mut out = Vec::new();
    let mut claimed_by_any = BTreeSet::new();
    for run in run_dirs(runs_dir) {
        let (claimed, rows) = applying(&run, root, &profiles);
        let size = index.as_ref().and_then(|i| {
            let pin = gate_policy::run_base_pin(&run).ok()?;
            Some(frozen_baselines::entry_for_pin(i, &pin).ok()?.size.clone())
        });
        let dir = shown_path(&run, root);
        for r in rows
            .into_iter()
            .filter(|r| r.spoke != "ladder" && claimed.contains(&r.spoke))
        {
            claimed_by_any.insert(r.spoke.clone());
            let state = r.state.as_str().to_string();
            let receipt = read_json(&run.join(format!("gate_receipt.{}.json", r.spoke)));
            let regate_command = (state != "passed").then(|| {
                format!(
                    "vox mens eval-gate --run-dir {dir} --spoke {} --no-hf-sync",
                    r.spoke
                )
            });
            out.push(GateStatusRow {
                spoke: r.spoke,
                size: size.clone(),
                run_dir: Some(dir.clone()),
                state,
                verdict: receipt
                    .as_ref()
                    .and_then(|v| v.get("verdict")?.as_str().map(ToString::to_string)),
                leakage_verified: receipt
                    .as_ref()
                    .and_then(|v| v.get("leakage_verified")?.as_bool()),
                reason: r.reason,
                relative: receipt.and_then(|v| v.get("relative").cloned()),
                regate_command,
            });
        }
    }
    for (name, profile) in &profiles.profiles {
        if profile.eval_gate.is_some() && !claimed_by_any.contains(name) {
            out.push(GateStatusRow {
                spoke: name.clone(),
                size: None,
                run_dir: None,
                state: "not_run".to_string(),
                verdict: None,
                leakage_verified: None,
                reason: "no run claims this spoke".to_string(),
                relative: None,
                regate_command: None,
            });
        }
    }
    out.sort_by(|a, b| {
        a.spoke
            .cmp(&b.spoke)
            .then_with(|| {
                size_key(a.size.as_deref())
                    .partial_cmp(&size_key(b.size.as_deref()))
                    .unwrap_or(Ordering::Equal)
            })
            .then_with(|| a.run_dir.cmp(&b.run_dir))
    });
    out
}

fn num(v: &Value, key: &str) -> Option<u64> {
    v.get(key)?.as_u64()
}

fn name_of(s: &Value) -> &str {
    s["suite"].as_str().unwrap_or("?")
}

/// `gains / losses / p` of one suite result, or `n/a` when its sides could not be paired.
fn paired(s: &Value) -> String {
    match (s.get("counts"), s.get("p_value").and_then(Value::as_f64)) {
        (Some(c), Some(p)) if c.is_object() => format!(
            "{} {} / {} / p={p:.4}",
            name_of(s),
            num(c, "gains").unwrap_or(0),
            num(c, "losses").unwrap_or(0)
        ),
        _ => format!("{} n/a", name_of(s)),
    }
}

/// Absolute pass count of one side, from the paired counts: the base passes `both + losses`
/// items, the adapter `both + gains`.
fn pass_cell(s: &Value, adapter: bool) -> String {
    let Some(c) = s.get("counts").filter(|c| c.is_object()) else {
        return format!("{} n/a", name_of(s));
    };
    let (n, both) = (num(c, "n").unwrap_or(0), num(c, "both").unwrap_or(0));
    let only = num(c, if adapter { "gains" } else { "losses" }).unwrap_or(0);
    let passed = both + only;
    let pct = if n == 0 {
        0.0
    } else {
        passed as f64 * 100.0 / n as f64
    };
    format!("{} {passed}/{n} ({pct:.1}%)", name_of(s))
}

fn lines(suites: &[&Value], f: impl Fn(&Value) -> String) -> String {
    if suites.is_empty() {
        return "n/a".to_string();
    }
    suites.iter().map(|s| f(s)).collect::<Vec<_>>().join("<br>")
}

/// A deterministic markdown table, one row per cell. Absolute pass rates are shown in columns
/// marked report-only: they never decide a verdict.
pub fn render_markdown(rows: &[GateStatusRow]) -> String {
    let mut out = String::from(
        "| spoke | size | verdict | primary (gains / losses / p) | design power | side suites (gains / losses / p) | base pass (report only) | adapter pass (report only) |\n\
         |---|---|---|---|---|---|---|---|\n",
    );
    for r in rows {
        let suites: Vec<&Value> = r
            .relative
            .as_ref()
            .and_then(|v| v.get("suites")?.as_array())
            .into_iter()
            .flatten()
            .collect();
        let power = r
            .relative
            .as_ref()
            .and_then(|v| v.get("design_power")?.as_f64())
            .map_or("n/a".to_string(), |p| format!("{p:.3}"));
        out.push_str(&format!(
            "| {} | {} | {} | {} | {power} | {} | {} | {} |\n",
            r.spoke,
            r.size.as_deref().unwrap_or("n/a"),
            if r.leakage_verified == Some(false) {
                format!("{} (training leakage not verified)", r.state)
            } else {
                r.state.clone()
            },
            lines(&suites[..suites.len().min(1)], paired),
            lines(suites.get(1..).unwrap_or(&[]), paired),
            lines(&suites, |s| pass_cell(s, false)),
            lines(&suites, |s| pass_cell(s, true)),
        ));
    }
    out
}

/// Rewrite `spoke_gates.json` in every run under `runs_dir` from the rows as they read now.
fn write_spoke_gates(runs_dir: &Path, root: &Path) -> Result<()> {
    let profiles = DomainProfilesFile::load(Some(root))?;
    for run in run_dirs(runs_dir) {
        let card = read_json(&run.join("adapter_card.json"));
        let sha = card
            .as_ref()
            .and_then(|c| c.get("adapter_sha256")?.as_str());
        let pin = gate_policy::run_base_pin(&run).ok();
        let doc = spoke_gates_json(sha, pin.as_deref(), &applying(&run, root, &profiles).1);
        std::fs::write(
            run.join("spoke_gates.json"),
            serde_json::to_string_pretty(&doc)?,
        )
        .with_context(|| format!("write spoke_gates.json in {}", run.display()))?;
    }
    Ok(())
}

/// What `gate-status` prints for `args`, writing `spoke_gates.json` first when asked.
fn output(args: &GateStatusArgs, root: &Path) -> Result<String> {
    if args.write {
        write_spoke_gates(&args.runs_dir, root)?;
    }
    let mut rows = collect_rows(&args.runs_dir, root);
    if let Some(spoke) = &args.spoke {
        rows.retain(|r| &r.spoke == spoke);
    }
    if args.json {
        let unix = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_secs());
        let doc = json!({
            "schema": SCHEMA,
            "generated_unix": unix,
            "source_commit": env!("VOX_GIT_HASH"),
            "rows": rows,
        });
        return Ok(serde_json::to_string_pretty(&doc)? + "\n");
    }
    if args.markdown {
        return Ok(render_markdown(&rows));
    }
    if rows.is_empty() {
        return Ok(format!(
            "no adapter runs under {}\n",
            args.runs_dir.display()
        ));
    }
    let mut out = format!(
        "{:<14} {:<6} {:<14} run / reason\n",
        "spoke", "size", "state"
    );
    for r in rows {
        out.push_str(&format!(
            "{:<14} {:<6} {:<14} {}\n{:<36} {}\n",
            r.spoke,
            r.size.as_deref().unwrap_or("-"),
            if r.leakage_verified == Some(false) {
                format!("{} (training leakage not verified)", r.state)
            } else {
                r.state.clone()
            },
            r.run_dir.as_deref().unwrap_or("(no run)"),
            "",
            r.reason
        ));
        if let Some(cmd) = &r.regate_command {
            out.push_str(&format!("{:<36} re-gate: {cmd}\n", ""));
        }
    }
    Ok(out)
}

pub fn run(args: GateStatusArgs) -> Result<i32> {
    let root = vox_corpus::training::contract::find_workspace_root()
        .context("gate-status needs the vox workspace root")?;
    print!("{}", output(&args, &root)?);
    Ok(0)
}

#[cfg(test)]
#[path = "gate_status_tests.rs"]
mod tests;
