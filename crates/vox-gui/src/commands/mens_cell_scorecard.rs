//! `mens_cell_scorecard`: the spoke x size grid for the Axis training view.
//!
//! The grid is computed in the library from the attempt ledgers and the gate receipts, through the
//! shared gate reader. This module only finds the workspace and moves the work off the UI thread;
//! it reads no receipt itself, so the UI has no verdict to invent.

use std::path::Path;

use vox_orchestrator::catalog::{CellScorecard, cell_scorecard};

use super::mens_run_reports::workspace_root_dir;

/// The scorecard of the workspace rooted at `root`.
pub fn scorecard_in(root: &Path) -> Result<CellScorecard, String> {
    cell_scorecard(root)
}

#[tauri::command]
pub async fn mens_cell_scorecard() -> Result<CellScorecard, String> {
    let root = workspace_root_dir().ok_or_else(|| "workspace root not found".to_string())?;
    // Recomputing a gate hashes item files, so keep it off the async threads.
    tauri::async_runtime::spawn_blocking(move || scorecard_in(&root))
        .await
        .map_err(|e| format!("scorecard worker failed: {e}"))?
}

#[cfg(test)]
mod tests {
    use super::*;

    fn real() -> std::path::PathBuf {
        workspace_root_dir().expect("workspace root")
    }

    #[test]
    fn scorecard_in_serialises_the_library_scorecard() {
        let sc = scorecard_in(&real()).unwrap();
        assert_eq!(
            sc.spokes,
            [
                "harness",
                "oratio",
                "rust",
                "ui-interop",
                "vox-arch",
                "vox-lang"
            ]
        );
        assert_eq!(sc.rows.len(), 30);
        let v = serde_json::to_value(&sc).unwrap();
        let verdicts = |spoke: &str| -> Vec<String> {
            v["rows"]
                .as_array()
                .unwrap()
                .iter()
                .filter(|r| r["spoke"] == spoke)
                .map(|r| r["verdict"].as_str().unwrap().to_string())
                .collect()
        };
        assert_eq!(
            verdicts("harness"),
            ["passed", "passed", "passed", "passed", "failed"]
        );
        // The gate state alone is not the story: the seeded 0.8B, 4B and 9B passes come from capped
        // runs and must reach the UI as provisional, with only the counted 2B run a plain pass.
        let provisional = |size: &str| -> serde_json::Value {
            v["rows"]
                .as_array()
                .unwrap()
                .iter()
                .find(|r| r["spoke"] == "harness" && r["size"] == size)
                .unwrap()["provisional"]
                .clone()
        };
        for size in ["0.8B", "4B", "9B"] {
            assert_eq!(provisional(size), "capped", "{size}");
        }
        for size in ["2B", "27B"] {
            assert!(provisional(size).is_null(), "{size}");
        }
        for spoke in ["oratio", "rust", "ui-interop", "vox-arch", "vox-lang"] {
            assert_eq!(verdicts(spoke), ["not_trained"; 5], "{spoke}");
        }
    }

    #[test]
    fn an_unreadable_workspace_is_an_error_string() {
        let empty = tempfile::tempdir().unwrap();
        let e = scorecard_in(empty.path()).unwrap_err();
        assert!(e.contains("domain-profiles.yaml"), "{e}");
    }
}
