//! `vox ci check-changed`: what one diff needs, on this machine and in CI.
//!
//! CI's crate list comes from [`compute_narrow`], the function that a PR run uses. The merge
//! queue adds the indirect dependents. This machine tests less: only the crates that have a changed file. The runner is in `vox-cli`, next to
//! the pre-push tier that it calls first.

use std::collections::BTreeSet;
use std::path::Path;

use anyhow::{Context, Result, bail};
use vox_orchestrator_mcp::git_exec::{GitExec, GitExecError};

use crate::affected::{Affected, compute_narrow, file_to_crate};
use crate::affected_cmd::CrateGraph;

pub const CRATE_GRAPH: &str = crate::affected::CRATE_GRAPH_SENTINEL;
const UI_DIR: &str = "crates/vox-gui/ui/";

#[derive(Debug, PartialEq, Eq)]
pub struct ChangePlan {
    /// What the PR run selects for the same files.
    pub ci: Affected,
    /// Workspace crates with a changed file, without `vox-gui` (its Rust build needs a built UI).
    pub local: BTreeSet<String>,
    /// Changed folders below `crates/` that the crate graph does not know.
    pub not_in_graph: BTreeSet<String>,
    /// `vox-gui` files outside the UI changed.
    pub gui_rust: bool,
    /// Changed UI sources, relative to the UI folder.
    pub ui_files: Vec<String>,
}

pub fn load_graph(path: &Path) -> Result<CrateGraph> {
    let raw = std::fs::read_to_string(path).with_context(|| format!("read {}", path.display()))?;
    serde_json::from_str(&raw).with_context(|| format!("parse {}", path.display()))
}

pub fn plan(files: &[String], graph: &CrateGraph) -> ChangePlan {
    let mut out = ChangePlan {
        ci: compute_narrow(files, &graph.crates),
        local: BTreeSet::new(),
        not_in_graph: BTreeSet::new(),
        gui_rust: false,
        ui_files: Vec::new(),
    };
    for file in files {
        if let Some(ui) = file.strip_prefix(UI_DIR) {
            if ui.starts_with("src/") && (ui.ends_with(".ts") || ui.ends_with(".tsx")) {
                out.ui_files.push(ui.to_string());
            }
            continue;
        }
        match file_to_crate(file) {
            Some("vox-gui") => out.gui_rust = true,
            Some(krate) if graph.crates.contains_key(krate) => {
                out.local.insert(krate.to_string());
            }
            Some(other) => {
                out.not_in_graph.insert(other.to_string());
            }
            None => {}
        }
    }
    out
}

fn with_packages(before: &[&str], crates: &[String], after: &[&str]) -> Vec<String> {
    let packages = crates.iter().flat_map(|c| ["-p", c.as_str()]);
    let words = before.iter().copied().chain(packages);
    words
        .chain(after.iter().copied())
        .map(String::from)
        .collect()
}

/// Same flags as the clippy step in `ci.yml`.
pub fn clippy_args(crates: &[String]) -> Vec<String> {
    let after = ["--all-targets", "--locked", "--", "-D", "warnings"];
    with_packages(&["clippy"], crates, &after)
}

/// Same flags as the test shards in `ci.yml`.
pub fn nextest_args(crates: &[String]) -> Vec<String> {
    let after = ["--profile", "ci-gate", "--locked", "--no-tests=pass"];
    with_packages(&["nextest", "run"], crates, &after)
}

fn git_stdout(git: &GitExec, args: &[&str]) -> Result<String> {
    match git.run_blocking(args) {
        Ok(out) => Ok(out.stdout),
        Err(GitExecError::NonZero { stderr, .. }) => {
            bail!("{stderr}");
        }
        Err(err) => Err(err.into()),
    }
}

/// The merge-base diff plus uncommitted and untracked files.
pub fn git_changed_files(root: &Path, base_ref: &str) -> Result<Vec<String>> {
    let git = GitExec::new(root);
    let mb = git_stdout(
        &git,
        &["-c", "core.autocrlf=false", "merge-base", "HEAD", base_ref],
    )
    .map_err(|_| {
        anyhow::anyhow!(
            "check-changed: no merge base with {base_ref}. Fetch the remote or pass --base."
        )
    })?;
    let base = mb.trim().to_string();
    let diff = git_stdout(
        &git,
        &[
            "-c",
            "core.autocrlf=false",
            "-c",
            "core.quotepath=off",
            "diff",
            "--name-only",
            "--no-renames",
            &base,
            "--",
        ],
    )
    .context("git diff --name-only")?;
    let mut files: Vec<String> = diff
        .lines()
        .filter(|l| !l.is_empty())
        .map(|s| s.to_string())
        .collect();
    if let Ok(untracked) = git_stdout(
        &git,
        &[
            "-c",
            "core.autocrlf=false",
            "-c",
            "core.quotepath=off",
            "ls-files",
            "--others",
            "--exclude-standard",
        ],
    ) {
        for line in untracked.lines() {
            if !line.is_empty() {
                files.push(line.to_string());
            }
        }
    }
    files.sort();
    files.dedup();
    Ok(files)
}

/// `--changed`: one path per line.
pub fn read_changed_list(path: &Path) -> Result<Vec<String>> {
    let raw = std::fs::read_to_string(path)
        .with_context(|| format!("read --changed {}", path.display()))?;
    Ok(raw
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .map(|s| s.to_string())
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::affected_cmd::run_affected_cmd;

    fn repo_file(rel: &str) -> std::path::PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../..")
            .join(rel)
    }

    fn plan_of(files: &[&str]) -> ChangePlan {
        let files: Vec<String> = files.iter().map(|f| f.to_string()).collect();
        plan(&files, &load_graph(&repo_file(CRATE_GRAPH)).unwrap())
    }

    fn set(crates: &[&str]) -> BTreeSet<String> {
        crates.iter().map(|c| c.to_string()).collect()
    }

    /// The `full` and `affected_crates` lines that the command in `ci.yml` writes.
    fn ci_lines(files: &[&str]) -> (String, String) {
        let dir = tempfile::tempdir().unwrap();
        let changed = dir.path().join("changed.txt");
        let out = dir.path().join("out.txt");
        std::fs::write(&changed, files.join("\n")).unwrap();
        let args = [
            "--changed",
            changed.to_str().unwrap(),
            "--graph",
            repo_file(CRATE_GRAPH).to_str().unwrap(),
            "--github-output",
            out.to_str().unwrap(),
            "--narrow", // ci.yml passes it for pull_request
        ]
        .map(String::from);
        assert_eq!(run_affected_cmd(&args), 0);
        let text = std::fs::read_to_string(out).unwrap();
        let line = |key: &str| {
            let found = text.lines().find_map(|l| l.strip_prefix(key));
            found.unwrap_or_else(|| panic!("no {key} line")).to_string()
        };
        (line("full="), line("affected_crates="))
    }

    #[test]
    fn selects_the_same_crates_as_the_pr_run() {
        for files in [
            &["crates/vox-db/src/lib.rs"][..],
            &["crates/vox-db/src/lib.rs", "crates/vox-cli/src/lib.rs"],
            &["contracts/cli/command-registry.yaml"],
            &[".planning/STATE.md"],
            &["Cargo.lock"],
            &["no-such-place/file.txt"],
            &[],
        ] {
            let ours = match plan_of(files).ci {
                Affected::Full => ("true".to_string(), String::new()),
                Affected::None => ("false".to_string(), String::new()),
                Affected::Crates(c) => {
                    let names: Vec<String> = c.into_iter().collect();
                    ("false".to_string(), names.join(" "))
                }
            };
            assert_eq!(ours, ci_lines(files), "{files:?}");
        }
    }

    #[test]
    fn tests_only_crates_with_a_changed_file_here() {
        let p = plan_of(&[
            "Cargo.lock",
            "docs/src/index.mdx",
            "crates/vox-db/src/lib.rs",
            "crates/deleted-crate/src/lib.rs",
        ]);
        assert_eq!(p.ci, Affected::Full);
        assert_eq!(p.local, set(&["vox-db"]));
        assert_eq!(p.not_in_graph, set(&["deleted-crate"]));
        assert!(!p.gui_rust && p.ui_files.is_empty());
    }

    #[test]
    fn gui_changes_never_build_the_gui_crate_here() {
        let p = plan_of(&[
            "crates/vox-gui/src/main.rs",
            "crates/vox-gui/ui/src/App.tsx",
            "crates/vox-gui/ui/src/lib/a.ts",
            "crates/vox-gui/ui/src/index.css",
            "crates/vox-gui/ui/e2e/smoke.spec.ts",
        ]);
        assert!(p.local.is_empty() && p.gui_rust);
        assert_eq!(p.ui_files, ["src/App.tsx", "src/lib/a.ts"]);
        assert!(!plan_of(&["crates/vox-gui/ui/src/App.tsx"]).gui_rust);
    }

    #[test]
    fn cargo_commands_match_ci() {
        let crates = ["vox-cli".to_string(), "vox-db".to_string()];
        let ci = std::fs::read_to_string(repo_file(".github/workflows/ci.yml")).unwrap();
        for (args, needle) in [
            (
                clippy_args(&crates),
                "run: cargo clippy ${{ needs.build.outputs.p_args }} ",
            ),
            (
                nextest_args(&crates),
                "run: cargo nextest run $SHARD_P_ARGS ",
            ),
        ] {
            let line = args.join(" ");
            let (_, flags) = line.split_once("-p vox-cli -p vox-db ").unwrap();
            assert!(ci.contains(&format!("{needle}{flags}")), "{line}");
        }
    }
}
