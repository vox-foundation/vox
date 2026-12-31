use std::collections::BTreeSet;
use std::fs;
use std::path::Path;

use crate::pipeline::openwiki_polyglot::{
    PolyglotWikiSnapshot, extract_polyglot_wiki_snapshot_for_paths,
};

use super::anchor_repair::{AnchorIndex, repair_shifted_line_anchors_with_index};
use super::blast_radius::resolve_blast_radius_with_snapshot;

pub(crate) fn sanitized_git_command(repo_root: &Path) -> std::process::Command {
    // Read-only git lookup isolated from inherited GIT_* hook variables; `vox-doc-pipeline`
    // stays decoupled from `vox-git` / `GitExec` concurrency harness.
    // vox-arch-check: allow git-exec
    let mut cmd = std::process::Command::new("git");
    for (k, _) in std::env::vars_os() {
        if k.to_string_lossy().starts_with("GIT_") {
            cmd.env_remove(&k);
        }
    }
    cmd.arg("-C")
        .arg(repo_root)
        .args(["-c", "core.quotePath=false"]);
    cmd
}

/// Result of resolving changed repository-relative files across `<since_commit>..HEAD` (`WIKI-03`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GitRangeResolution {
    Files(Vec<String>),
    Skipped { warning: String },
}

/// Resolve changed repository-relative file paths across `<since_commit>..HEAD` (`WIKI-03`).
///
/// Validates `<since_commit>` via `git cat-file -e <sha>^{commit}` and
/// `git merge-base --is-ancestor <sha> HEAD`. Equal commits (`HEAD..HEAD`) resolve cleanly to
/// `Ok(GitRangeResolution::Files(Vec::new()))`. Absent, invalid, or non-ancestor SHAs return
/// `Err` when `strict` is true, or `Ok(GitRangeResolution::Skipped { warning })` otherwise.
pub fn resolve_git_changed_files_since(
    repo_root: &Path,
    since_commit: &str,
    strict: bool,
) -> Result<GitRangeResolution, String> {
    let sha = since_commit.trim();
    let fail_or_skip = |msg: String| -> Result<GitRangeResolution, String> {
        if strict {
            Err(msg)
        } else {
            Ok(GitRangeResolution::Skipped { warning: msg })
        }
    };

    if sha.is_empty() || sha.starts_with('-') {
        return fail_or_skip(format!(
            "invalid --since-commit value `{since_commit}`: must be a non-empty revision not starting with '-'"
        ));
    }

    let commit_spec = format!("{sha}^{{commit}}");
    match sanitized_git_command(repo_root)
        .args(["cat-file", "-e", &commit_spec])
        .output()
    {
        Ok(out) if out.status.success() => {}
        Ok(out) => {
            let stderr = String::from_utf8_lossy(&out.stderr).trim().to_string();
            return fail_or_skip(format!(
                "--since-commit `{sha}` is absent or not a valid commit object ({stderr})"
            ));
        }
        Err(e) => {
            return fail_or_skip(format!("failed to invoke git cat-file for `{sha}`: {e}"));
        }
    }

    let head_sha = match sanitized_git_command(repo_root)
        .args(["rev-parse", "--verify", "HEAD^{commit}"])
        .output()
    {
        Ok(out) if out.status.success() => String::from_utf8_lossy(&out.stdout).trim().to_string(),
        Ok(out) => {
            let stderr = String::from_utf8_lossy(&out.stderr).trim().to_string();
            return fail_or_skip(format!("cannot resolve HEAD commit ({stderr})"));
        }
        Err(e) => {
            return fail_or_skip(format!("failed to invoke git rev-parse for HEAD: {e}"));
        }
    };

    let since_sha = match sanitized_git_command(repo_root)
        .args(["rev-parse", "--verify", &commit_spec])
        .output()
    {
        Ok(out) if out.status.success() => String::from_utf8_lossy(&out.stdout).trim().to_string(),
        Ok(out) => {
            let stderr = String::from_utf8_lossy(&out.stderr).trim().to_string();
            return fail_or_skip(format!("cannot resolve --since-commit `{sha}` ({stderr})"));
        }
        Err(e) => {
            return fail_or_skip(format!("failed to invoke git rev-parse for `{sha}`: {e}"));
        }
    };

    if since_sha == head_sha {
        return Ok(GitRangeResolution::Files(Vec::new()));
    }

    match sanitized_git_command(repo_root)
        .args(["merge-base", "--is-ancestor", &since_sha, "HEAD"])
        .output()
    {
        Ok(out) if out.status.success() => {}
        Ok(_) => {
            return fail_or_skip(format!(
                "--since-commit `{sha}` is not an ancestor of HEAD (diverged or force-pushed history)"
            ));
        }
        Err(e) => {
            return fail_or_skip(format!(
                "failed to invoke git merge-base --is-ancestor for `{sha}`: {e}"
            ));
        }
    }

    let range = format!("{since_sha}..HEAD");
    let out = match sanitized_git_command(repo_root)
        .args(["diff", "--name-only", "-z", &range])
        .output()
    {
        Ok(out) if out.status.success() => out,
        Ok(out) => {
            let stderr = String::from_utf8_lossy(&out.stderr).trim().to_string();
            return fail_or_skip(format!("git diff --name-only -z {range} failed ({stderr})"));
        }
        Err(e) => {
            return fail_or_skip(format!("failed to invoke git diff for {range}: {e}"));
        }
    };

    let mut files: Vec<String> = out
        .stdout
        .split(|&b| b == 0)
        .filter(|s| !s.is_empty())
        .map(|s| String::from_utf8_lossy(s).trim().replace('\\', "/"))
        .filter(|l| !l.is_empty())
        .collect();
    files.sort();
    files.dedup();
    Ok(GitRangeResolution::Files(files))
}

pub(super) fn is_non_doc_source_path(rel_path: &str) -> bool {
    let trimmed = rel_path.trim().replace('\\', "/");
    !trimmed.is_empty()
        && !trimmed.starts_with("docs/")
        && !trimmed.starts_with(".planning/")
        && !trimmed.ends_with(".md")
        && !trimmed.ends_with(".mdx")
}

/// Check or heal shifted `#Lstart-Lend` and `[path:Lstart-Lend]` code anchors in documentation
/// pages affected by git-diff edits or an explicit `<since_commit>..HEAD` range (`D-02`, `WIKI-03`).
///
/// When `auto_heal` is false (e.g. CI check), returns an `Err` describing shifted anchors if any
/// doc pages have out-of-sync line anchors pointing to modified source files.
/// When `auto_heal` is true (e.g. local pre-push / `wiki-sync --write`), writes the repaired line
/// anchors in-place to disk with zero LLM calls, returning the list of repaired page paths.
pub fn check_or_heal_git_diff_anchors(
    repo_root: &Path,
    changed_files: &[String],
    since_commit: Option<&str>,
    strict: bool,
    auto_heal: bool,
) -> Result<Vec<String>, String> {
    check_or_heal_git_diff_anchors_with_snapshot(
        repo_root,
        changed_files,
        since_commit,
        strict,
        auto_heal,
        None,
    )
}

/// Same as [`check_or_heal_git_diff_anchors`] but reuses `snapshot_opt` when already extracted.
pub fn check_or_heal_git_diff_anchors_with_snapshot(
    repo_root: &Path,
    changed_files: &[String],
    since_commit: Option<&str>,
    strict: bool,
    auto_heal: bool,
    snapshot_opt: Option<&PolyglotWikiSnapshot>,
) -> Result<Vec<String>, String> {
    let mut effective_changed: Vec<String> = changed_files
        .iter()
        .map(|s| s.trim().replace('\\', "/"))
        .filter(|s| is_non_doc_source_path(s))
        .collect();

    if effective_changed.is_empty()
        && changed_files.is_empty()
        && let Some(sha) = since_commit
    {
        match resolve_git_changed_files_since(repo_root, sha, strict)? {
            GitRangeResolution::Skipped { warning } => {
                eprintln!("warning: {warning}");
                return Ok(Vec::new());
            }
            GitRangeResolution::Files(files) => {
                effective_changed = files
                    .into_iter()
                    .filter(|f| is_non_doc_source_path(f))
                    .collect();
            }
        }
    }

    effective_changed.sort();
    effective_changed.dedup();
    if effective_changed.is_empty() {
        return Ok(Vec::new());
    }

    let allowed_files: BTreeSet<String> = effective_changed.iter().cloned().collect();
    let owned_snapshot;
    let snapshot = match snapshot_opt {
        Some(s) => s,
        None => {
            owned_snapshot =
                extract_polyglot_wiki_snapshot_for_paths(repo_root, Some(&allowed_files));
            &owned_snapshot
        }
    };

    let blast_radius =
        resolve_blast_radius_with_snapshot(repo_root, &effective_changed, None, strict, snapshot)?;
    let mut candidate_docs: Vec<(String, std::path::PathBuf)> = Vec::new();

    for imp in &blast_radius.impacted_docs {
        candidate_docs.push((imp.doc_path.clone(), repo_root.join(&imp.doc_path)));
    }

    let mut anchor_index: Option<Option<AnchorIndex>> = None;
    let mut repaired_pages = Vec::new();
    let mut drift_errors = Vec::new();

    for (rel, path) in candidate_docs {
        if !fs::symlink_metadata(&path)
            .ok()
            .is_some_and(|m| m.file_type().is_file())
        {
            continue;
        }
        let Ok(raw) = vox_bounded_fs::read_utf8_path_capped(&path) else {
            continue;
        };
        let Some(index) = anchor_index
            .get_or_insert_with(|| {
                AnchorIndex::from_snapshot_filtered(snapshot, Some(&allowed_files))
            })
            .as_ref()
        else {
            continue;
        };
        let (repaired, count) = repair_shifted_line_anchors_with_index(index, &rel, &raw);
        if count > 0 && repaired != raw {
            if auto_heal {
                let jailed_path =
                    crate::claims::llm_verifier::validate_jailed_doc_path(repo_root, &rel)?;
                fs::write(&jailed_path, &repaired)
                    .map_err(|e| format!("failed to write {}: {e}", jailed_path.display()))?;
                repaired_pages.push(rel);
            } else {
                drift_errors.push(format!(
                    "{rel}: {count} shifted code anchor(s) detected pointing to modified source files"
                ));
            }
        }
    }

    if !auto_heal && !drift_errors.is_empty() {
        return Err(format!(
            "Shifted code line anchor drift detected in {} page(s):\n{}\nRun `vox ci wiki-sync --write` to auto-heal line anchors.",
            drift_errors.len(),
            drift_errors.join("\n")
        ));
    }

    repaired_pages.sort();
    repaired_pages.dedup();
    Ok(repaired_pages)
}
