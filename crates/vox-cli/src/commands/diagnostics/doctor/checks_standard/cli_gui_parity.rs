//! `vox doctor` — fast (< 150 ms) CLI ↔ GUI two-way parity and graph-coverage freshness probe.

use crate::commands::diagnostics::doctor::common::Check;

pub fn run(checks: &mut Vec<Check>) {
    run_from(&std::env::current_dir().unwrap_or_default(), checks);
}

/// These rows lint contracts in the Vox source tree; users have none of them.
fn run_from(start: &std::path::Path, checks: &mut Vec<Check>) {
    if crate::contributor_mode::locate_workspace_root_from(start).is_none() {
        return;
    }
    let root = vox_repository::resolve_repo_root_for_ci();

    let ml_surface = root.join("contracts/cli/ml-cli-surface.v1.json");
    let ml_ok = ml_surface.is_file();
    checks.push(Check::new(
        "cli-gui-parity: ml-cli-surface",
        ml_ok,
        if ml_ok {
            "contracts/cli/ml-cli-surface.v1.json present".to_string()
        } else {
            "missing contracts/cli/ml-cli-surface.v1.json — run: `vox-ml-cli export-surface --out contracts/cli/ml-cli-surface.v1.json`".to_string()
        },
    ));

    let ratchet = root.join("contracts/capabilities/two-way-parity-ratchet.v1.json");
    let ratchet_ok = ratchet.is_file();
    checks.push(Check::new(
        "cli-gui-parity: two-way-ratchet",
        ratchet_ok,
        if ratchet_ok {
            "contracts/capabilities/two-way-parity-ratchet.v1.json present".to_string()
        } else {
            "missing contracts/capabilities/two-way-parity-ratchet.v1.json — run: `vox ci capability-index --tighten`".to_string()
        },
    ));

    // Rationale: Read local git HEAD SHA to compare against graph-coverage built_at commit.
    // vox-arch-check: allow git-exec
    let head_sha = std::process::Command::new("git")
        .args(["rev-parse", "HEAD"])
        .current_dir(&root)
        .output()
        .ok()
        .filter(|o| o.status.success())
        .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
        .filter(|s| !s.is_empty());

    let graph_cov = root.join("contracts/reports/graph-coverage.v1.json");
    let graph_detail = match std::fs::read_to_string(&graph_cov)
        .ok()
        .and_then(|s| serde_json::from_str::<serde_json::Value>(&s).ok())
    {
        Some(v) => {
            let built_at = v
                .get("source")
                .and_then(|s| s.get("built_at"))
                .and_then(|x| x.as_str())
                .unwrap_or("unknown");
            let git_sha = v
                .get("source")
                .and_then(|s| s.get("git_sha"))
                .and_then(|x| x.as_str())
                .unwrap_or("unknown");
            let short = &git_sha[..git_sha.len().min(9)];
            let stale = match head_sha.as_deref() {
                Some(head) if git_sha != "unknown" => {
                    !(head.starts_with(git_sha) || git_sha.starts_with(head))
                }
                _ => false,
            };
            if stale {
                let head_short = head_sha
                    .as_deref()
                    .map(|h| &h[..h.len().min(9)])
                    .unwrap_or("unknown");
                (
                    false,
                    format!(
                        "graph-coverage snapshot is STALE (built_at={built_at} sha={short}, HEAD={head_short}) — run: `vox graph refresh --auto` then `vox ci capability-index --refresh-coverage`"
                    ),
                )
            } else {
                (
                    true,
                    format!(
                        "graph-coverage snapshot built_at={built_at} sha={short} (refresh: `vox graph refresh --auto` then `vox ci capability-index --refresh-coverage`)"
                    ),
                )
            }
        }
        None => (
            false,
            "missing contracts/reports/graph-coverage.v1.json — run: `vox ci capability-index --refresh-coverage`"
                .to_string(),
        ),
    };
    checks.push(Check::new(
        "cli-gui-parity: graph-coverage",
        graph_detail.0,
        graph_detail.1,
    ));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn contract_lints_are_absent_outside_a_checkout() {
        let tmp = tempfile::tempdir().expect("tempdir");
        let mut checks = Vec::new();
        run_from(tmp.path(), &mut checks);
        assert!(checks.is_empty());
    }
}
