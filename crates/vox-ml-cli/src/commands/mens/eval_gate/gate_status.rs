//! `vox mens gate-status`: per-run, per-spoke gate state read from receipts. File IO only.

use std::path::{Path, PathBuf};

use anyhow::{Context, Result};
use serde::Serialize;
use vox_populi::mens::gate_policy;
use vox_populi::mens::tensor::domain_profiles::DomainProfilesFile;

#[derive(Debug, clap::Args)]
pub struct GateStatusArgs {
    /// Directory whose immediate sub-directories are adapter runs.
    #[arg(long, default_value = "mens/runs")]
    pub runs_dir: PathBuf,
    /// Print the rows as a JSON array.
    #[arg(long, default_value_t = false)]
    pub json: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct GateStatusRow {
    pub spoke: String,
    pub run_dir: String,
    pub state: String,
    pub reason: String,
}

/// One row per spoke an adapter run claims, for every run under `runs_dir`.
pub fn collect_rows(runs_dir: &Path, root: &Path) -> Vec<GateStatusRow> {
    let Ok(profiles) = DomainProfilesFile::load(Some(root)) else {
        return Vec::new();
    };
    let mut runs: Vec<PathBuf> = std::fs::read_dir(runs_dir)
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.join("adapter_card.json").is_file())
        .collect();
    runs.sort();
    let mut out = Vec::new();
    for run in runs {
        let claimed = super::spokes_of_run(&run, &profiles).0;
        let rows =
            gate_policy::applying_rows(&gate_policy::spoke_gate_rows(&run, Some(root)), &claimed);
        out.extend(
            rows.into_iter()
                .filter(|r| r.spoke != "ladder" && claimed.contains(&r.spoke))
                .map(|r| GateStatusRow {
                    spoke: r.spoke,
                    run_dir: run.display().to_string(),
                    state: r.state.as_str().to_string(),
                    reason: r.reason,
                }),
        );
    }
    out
}

pub fn run(args: GateStatusArgs) -> Result<i32> {
    let root = vox_corpus::training::contract::find_workspace_root()
        .context("gate-status needs the vox workspace root")?;
    let rows = collect_rows(&args.runs_dir, &root);
    if args.json {
        println!("{}", serde_json::to_string_pretty(&rows)?);
    } else if rows.is_empty() {
        println!("no adapter runs under {}", args.runs_dir.display());
    } else {
        println!("{:<20} {:<14} run / reason", "spoke", "state");
        for r in rows {
            println!("{:<20} {:<14} {}", r.spoke, r.state, r.run_dir);
            println!("{:<35} {}", "", r.reason);
        }
    }
    Ok(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_claimed_spoke_without_a_receipt_reads_not_run() {
        let root = vox_corpus::training::contract::find_workspace_root().unwrap();
        let runs = tempfile::tempdir().unwrap();
        let run_dir = runs.path().join("run");
        std::fs::create_dir(&run_dir).unwrap();
        std::fs::write(
            run_dir.join("adapter_card.json"),
            r#"{"spokes":["harness"]}"#,
        )
        .unwrap();

        let rows = collect_rows(runs.path(), &root);
        assert_eq!(rows.len(), 1);
        assert_eq!(
            (rows[0].spoke.as_str(), rows[0].state.as_str()),
            ("harness", "not_run")
        );
        let code = run(GateStatusArgs {
            runs_dir: runs.path().to_path_buf(),
            json: true,
        })
        .unwrap();
        assert_eq!(code, 0);
    }
}
