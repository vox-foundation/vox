//! `vox vcs` — Jujutsu colocated version control bridge.
//!
//! Routes VCS operations through `vox_orchestrator::vcs_bridge` (which wraps
//! the in-process `vox-vcs` `jj-lib` actor when the `jj` feature is enabled),
//! avoiding raw `jj` subprocess calls and adding zero direct `vox-vcs` Cargo
//! dependency in `vox-cli`.
//!
//! Note: this module remains unwired in `commands/mod.rs` (no `VcsAction` enum
//! exists yet in `cli_actions.rs`).

use anyhow::{Context, Result, bail};
use std::path::Path;

use crate::cli_actions::VcsAction;

/// Dispatch a [`VcsAction`] subcommand via `vox_orchestrator::vcs_bridge`.
pub async fn run(action: VcsAction) -> Result<()> {
    let cwd = std::env::current_dir()?;
    let json_mode = vox_secrets::resolve_secret(vox_secrets::SecretId::VoxJsonOutput)
        .expose()
        .is_some_and(|v| v == "1");

    match action {
        VcsAction::Init => {
            let reconciled = vox_orchestrator::vcs_bridge::reconcile_colocated_git(&cwd)
                .await
                .context("vox vcs init: colocated jj reconciliation failed")?;
            println!(
                "{}",
                serde_json::json!({
                    "root": path_str(&cwd),
                    "reconciled": reconciled,
                })
            );
        }

        VcsAction::Status => {
            let rev = vox_orchestrator::vcs_bridge::current_revision(&cwd)
                .await
                .context("vox vcs status failed")?;
            let conflicts = vox_orchestrator::vcs_bridge::readonly_conflicts(&cwd)
                .await
                .context("vox vcs status conflicts failed")?;
            println!(
                "{}",
                serde_json::json!({
                    "change_id": rev.change_id.0,
                    "commit_id": rev.commit_id.0,
                    "op_id": rev.op_id.0,
                    "conflict_count": conflicts.len(),
                })
            );
        }

        VcsAction::Diff { stat, file } => {
            let diff = vox_orchestrator::vcs_bridge::diff(&cwd)
                .await
                .context("vox vcs diff failed")?;
            let filtered: Vec<String> = diff
                .changed_paths
                .into_iter()
                .map(|p| path_str(&p))
                .filter(|p| file.as_ref().map(|f| p == &path_str(f)).unwrap_or(true))
                .collect();
            if stat || json_mode {
                println!(
                    "{}",
                    serde_json::json!({ "changed_count": filtered.len(), "paths": filtered })
                );
            } else {
                for p in filtered {
                    println!("{p}");
                }
            }
        }

        VcsAction::Log { n } => {
            let changes = vox_orchestrator::vcs_bridge::readonly_changes(&cwd)
                .await
                .context("vox vcs log failed")?;
            for ch in changes.into_iter().take(n) {
                println!("{} {}", ch.id, ch.label.unwrap_or_default());
            }
        }

        VcsAction::Annotate { file, json } => {
            let rows = vox_orchestrator::vcs_bridge::annotate_file(&cwd, &file)
                .await
                .context("vox vcs annotate failed")?;
            if json {
                println!("{}", serde_json::to_string_pretty(&rows)?);
            } else {
                for row in rows {
                    println!("{} {}: {}", row.change_id, row.author, row.content);
                }
            }
        }

        VcsAction::Heatmap { file, json } => {
            let rows = vox_orchestrator::vcs_bridge::annotate_file(&cwd, &file)
                .await
                .context("vox vcs heatmap failed")?;
            let hot_regions = compute_heatmap(&rows);
            if json {
                println!("{}", serde_json::to_string_pretty(&hot_regions)?);
            } else if hot_regions.is_empty() {
                println!("No hot regions detected.");
            } else {
                println!("Hot regions in {}:", file.display());
                for r in &hot_regions {
                    println!("  lines {}-{} ({} changes)", r.start, r.end, r.change_count);
                }
            }
        }

        VcsAction::Merge { rev, push } => {
            let current = vox_orchestrator::vcs_bridge::current_revision(&cwd)
                .await
                .context("vox vcs merge: failed to read current revision")?;
            let report =
                vox_orchestrator::vcs_bridge::rebase_onto(&cwd, &current.commit_id.0, &rev)
                    .await
                    .with_context(|| format!("vox vcs merge: failed to rebase onto `{rev}`"))?;
            println!(
                "{}",
                serde_json::json!({
                    "new_change_id": report.new_revision.change_id.0,
                    "new_commit_id": report.new_revision.commit_id.0,
                    "rebased_descendants": report.rebased_descendants,
                })
            );
            if push {
                bail!("vox vcs merge --push: push must pass BookmarkFirewall gates first");
            }
        }
    }

    Ok(())
}

/// Convert a Path to a forward-slash string (cross-platform jj compat).
fn path_str(p: &Path) -> String {
    p.to_string_lossy().replace('\\', "/")
}

/// Heatmap: find line spans touched by the same change ID.
/// Returns up to 5 regions (min/max line range) sorted by descending change count.
fn compute_heatmap(rows: &[vox_orchestrator::vcs_bridge::AnnotateLine]) -> Vec<HotRegion> {
    use std::collections::HashMap;

    let mut change_lines: HashMap<&str, Vec<usize>> = HashMap::new();
    for row in rows {
        if !row.change_id.is_empty() {
            change_lines
                .entry(row.change_id.as_str())
                .or_default()
                .push(row.line);
        }
    }

    let mut regions: Vec<HotRegion> = change_lines
        .values()
        .filter(|lines| lines.len() > 1)
        .map(|lines| {
            let start = lines.iter().copied().min().unwrap_or(0);
            let end = lines.iter().copied().max().unwrap_or(0);
            HotRegion {
                start,
                end,
                change_count: lines.len(),
            }
        })
        .collect();

    regions.sort_by_key(|r| std::cmp::Reverse(r.change_count));
    regions.truncate(5);
    regions
}

/// The line span (min to max) touched by a specific change ID.
#[derive(Debug, serde::Serialize)]
struct HotRegion {
    start: usize,
    end: usize,
    change_count: usize,
}
