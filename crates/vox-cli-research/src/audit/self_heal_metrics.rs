//! GitHub PR outcome reconciliation for `contracts/reports/docs-freshness/bot-metrics.v1.json`
//! (`HEAL-04`).

use anyhow::{Context, Result, bail};
use std::path::Path;
use std::process::Command;

pub(super) const GH_PR_LIST_SYNC_LIMIT: usize = 200;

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

pub(super) fn run_sync_bot_metrics_cli(root: &Path, dry_run: bool) -> Result<()> {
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
    if !dry_run {
        reconciled.save_to_file(&bot_path)?;
    }
    println!(
        "Synced Bot Metrics{}: open_drafts={}, accepted={}, rejected={}, discarded={}, auto_paused={}",
        if dry_run { " (dry-run)" } else { "" },
        reconciled.open_draft_branches.len(),
        reconciled.accepted_prs,
        reconciled.rejected_prs,
        reconciled.discarded_candidates,
        reconciled.is_auto_paused()
    );
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use vox_doc_pipeline::claims::self_heal_bot::BotMetricsLedger;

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
}
