//! Ephemeral worktree materialization and GitHub Draft PR push/create/update helpers (`HEAL-04`).

use anyhow::{Context, Result, anyhow, bail};
use std::path::Path;
use std::process::Command;

use super::git_cmd_isolated;

fn is_global_bot_draft_branch(head_ref_name: &str, is_draft: Option<bool>) -> bool {
    if head_ref_name.starts_with("bot/doc-self-heal-")
        || head_ref_name == "bot/docs-lychee-triage"
        || head_ref_name == "bot/docs-corpus-triage"
        || head_ref_name.starts_with("bot/docs-scaffold-")
    {
        return true;
    }
    if head_ref_name == "bot/docs-drift-refresh" {
        return is_draft == Some(true);
    }
    false
}

fn parse_live_open_bot_draft_branches(
    raw_json: &str,
) -> Result<std::collections::BTreeSet<String>> {
    #[derive(Debug, serde::Deserialize)]
    #[serde(rename_all = "camelCase")]
    struct OpenPrHead {
        #[serde(default)]
        head_ref_name: String,
        #[serde(default)]
        is_draft: Option<bool>,
    }
    let records: Vec<OpenPrHead> =
        serde_json::from_str(raw_json).context("parse live open draft PR list JSON")?;
    Ok(records
        .into_iter()
        .filter(|r| is_global_bot_draft_branch(&r.head_ref_name, r.is_draft))
        .map(|r| r.head_ref_name)
        .collect())
}

pub(super) fn should_skip_new_draft_pr(
    live_open_branches: &std::collections::BTreeSet<String>,
    branch_name: &str,
) -> bool {
    !live_open_branches.contains(branch_name)
        && live_open_branches.len()
            >= vox_doc_pipeline::claims::self_heal_bot::MAX_CONCURRENT_BOT_DRAFT_PRS
}

pub(super) fn fetch_live_open_bot_draft_branches(
    repo_root: &Path,
) -> Result<std::collections::BTreeSet<String>> {
    let out = Command::new("gh")
        .args([
            "pr",
            "list",
            "--base",
            "main",
            "--state",
            "open",
            "--limit",
            "200",
            "--json",
            "headRefName,isDraft",
        ])
        .current_dir(repo_root)
        .output()
        .context(
            "invoke `gh pr list --base main --state open --limit 200 --json headRefName,isDraft`",
        )?;
    if !out.status.success() {
        bail!(
            "`gh pr list --base main --state open --limit 200 --json headRefName,isDraft` failed with exit code {:?}: {}",
            out.status.code(),
            String::from_utf8_lossy(&out.stderr).trim()
        );
    }
    let raw_json = String::from_utf8_lossy(&out.stdout);
    parse_live_open_bot_draft_branches(&raw_json)
}

/// Fetch `origin/<branch_name>` into `refs/remotes/origin/<branch_name>` when it exists on `origin`
/// so `git push --force-with-lease` has an up-to-date tracking ref even on shallow/fresh clones.
/// Returns `Ok(false)` gracefully if the branch does not yet exist on `origin`.
#[cfg(test)]
fn fetch_origin_branch_if_exists(repo_root: &Path, branch_name: &str) -> Result<bool> {
    let ls_out = git_cmd_isolated(repo_root)
        .args(["ls-remote", "--exit-code", "--heads", "origin", branch_name])
        .output()
        .context("check remote draft PR branch via git ls-remote")?;
    if ls_out.status.code() == Some(2) {
        return Ok(false);
    }
    if !ls_out.status.success() {
        bail!(
            "git ls-remote origin {} failed: {}",
            branch_name,
            String::from_utf8_lossy(&ls_out.stderr).trim()
        );
    }
    let refspec = format!("refs/heads/{branch_name}:refs/remotes/origin/{branch_name}");
    let fetch_out = git_cmd_isolated(repo_root)
        .args(["fetch", "origin", &refspec])
        .output()
        .context("fetch existing origin draft PR branch before force-with-lease")?;
    if !fetch_out.status.success() {
        bail!(
            "git fetch origin {} failed: {}",
            branch_name,
            String::from_utf8_lossy(&fetch_out.stderr).trim()
        );
    }
    Ok(true)
}

/// Materialize a `BotDraftPrSpec` onto local branch `spec.branch_name` inside an ephemeral
/// detached git worktree so the primary checkout is never dirtied (`HEAL-04`).
pub fn materialize_draft_pr_branch_in_temp_worktree(
    repo_root: &Path,
    spec: &vox_doc_pipeline::claims::self_heal_bot::BotDraftPrSpec,
    patched_markdown: &str,
) -> Result<()> {
    materialize_draft_pr_files_in_temp_worktree(repo_root, spec, &[patched_markdown.to_string()])
}

/// Same as [`materialize_draft_pr_branch_in_temp_worktree`] for many pages in one commit:
/// `patched[i]` is the new content of `spec.modified_paths[i]`.
pub(super) fn materialize_draft_pr_files_in_temp_worktree(
    repo_root: &Path,
    spec: &vox_doc_pipeline::claims::self_heal_bot::BotDraftPrSpec,
    patched: &[String],
) -> Result<()> {
    if !spec.is_draft || spec.auto_merge {
        bail!(
            "refusing non-draft or auto-merge spec for `{}` (is_draft={}, auto_merge={})",
            spec.branch_name,
            spec.is_draft,
            spec.auto_merge
        );
    }
    if !spec.branch_name.starts_with("bot/doc-self-heal-") {
        bail!(
            "refusing draft PR materialization for non-self-heal branch `{}`",
            spec.branch_name
        );
    }
    if spec.modified_paths.is_empty() || spec.modified_paths.len() != patched.len() {
        bail!(
            "expected one patched page per target doc path in BotDraftPrSpec, got {} for {}",
            patched.len(),
            spec.modified_paths.len()
        );
    }
    for target_rel in &spec.modified_paths {
        vox_doc_pipeline::claims::self_heal_bot::validate_bot_target_path(target_rel)
            .map_err(|rej| anyhow!("invalid bot target path `{target_rel}`: {rej:?}"))?;
    }

    if spec.target_base.trim().is_empty() || spec.target_base.trim().starts_with('-') {
        bail!("invalid target_base ref `{}`", spec.target_base);
    }
    let base_ref = if git_cmd_isolated(repo_root)
        .args(["rev-parse", "--verify", spec.target_base.trim()])
        .output()
        .is_ok_and(|o| o.status.success())
    {
        spec.target_base.trim()
    } else {
        bail!(
            "target_base ref `{}` does not exist in {}",
            spec.target_base,
            repo_root.display()
        );
    };

    let tmp = tempfile::tempdir().context("create ephemeral worktree tempdir")?;
    let wt_dir = tmp.path().join("wt");

    struct WorktreeCleanup<'a> {
        repo_root: &'a Path,
        wt_dir: &'a Path,
        active: bool,
    }
    impl Drop for WorktreeCleanup<'_> {
        fn drop(&mut self) {
            if self.active {
                let _ = git_cmd_isolated(self.repo_root)
                    .args(["worktree", "remove", "--force"])
                    .arg(self.wt_dir)
                    .output();
            }
        }
    }

    let add_out = git_cmd_isolated(repo_root)
        .args(["worktree", "add", "--detach"])
        .arg(&wt_dir)
        .arg(base_ref)
        .output()
        .context("spawn git worktree add")?;
    if !add_out.status.success() {
        bail!(
            "git worktree add failed: {}",
            String::from_utf8_lossy(&add_out.stderr).trim()
        );
    }
    let mut guard = WorktreeCleanup {
        repo_root,
        wt_dir: &wt_dir,
        active: true,
    };

    for (target_rel, content) in spec.modified_paths.iter().zip(patched) {
        write_and_stage_page(&wt_dir, target_rel, content)?;
    }

    let diff_out = git_cmd_isolated(&wt_dir)
        .args(["diff", "--cached", "--name-only", "-z"])
        .output()
        .context("spawn git diff --cached --name-only -z")?;
    if !diff_out.status.success() {
        bail!(
            "git diff --cached --name-only -z failed: {}",
            String::from_utf8_lossy(&diff_out.stderr).trim()
        );
    }
    let staged: Vec<String> = diff_out
        .stdout
        .split(|&b| b == 0)
        .filter(|s| !s.is_empty())
        .map(|s| String::from_utf8_lossy(s).trim().replace('\\', "/"))
        .filter(|l| !l.is_empty())
        .collect();
    let as_set = |v: &[String]| v.iter().cloned().collect::<std::collections::BTreeSet<_>>();
    if as_set(&staged) != as_set(&spec.modified_paths) {
        bail!(
            "refusing commit: staged paths {:?} did not match strictly {:?}",
            staged,
            spec.modified_paths
        );
    }

    let commit_out = git_cmd_isolated(&wt_dir)
        .args([
            "-c",
            "user.name=vox-doc-bot",
            "-c",
            "user.email=vox-doc-bot@users.noreply.github.com",
            "-c",
            "commit.gpgsign=false",
            "-c",
            "core.hooksPath=/dev/null",
            "commit",
            "-m",
            &spec.title,
        ])
        .output()
        .context("spawn git commit in temp worktree")?;
    if !commit_out.status.success() {
        bail!(
            "git commit failed in temp worktree: {}",
            String::from_utf8_lossy(&commit_out.stderr).trim()
        );
    }

    let sha_out = git_cmd_isolated(&wt_dir)
        .args(["rev-parse", "HEAD"])
        .output()
        .context("resolve commit sha in temp worktree")?;
    if !sha_out.status.success() {
        bail!(
            "git rev-parse HEAD failed in temp worktree: {}",
            String::from_utf8_lossy(&sha_out.stderr).trim()
        );
    }
    let commit_sha = String::from_utf8_lossy(&sha_out.stdout).trim().to_string();

    let branch_out = git_cmd_isolated(repo_root)
        .args(["branch", "-f", &spec.branch_name, &commit_sha])
        .output()
        .context("update local draft PR branch")?;
    if !branch_out.status.success() {
        bail!(
            "git branch -f {} {} failed: {}",
            spec.branch_name,
            commit_sha,
            String::from_utf8_lossy(&branch_out.stderr).trim()
        );
    }

    let rm_out = git_cmd_isolated(repo_root)
        .args(["worktree", "remove", "--force"])
        .arg(&wt_dir)
        .output()
        .context("remove ephemeral temp worktree")?;
    guard.active = false;
    if !rm_out.status.success() {
        bail!(
            "git worktree remove failed: {}",
            String::from_utf8_lossy(&rm_out.stderr).trim()
        );
    }
    Ok(())
}

/// Write one page inside the temp worktree and stage it, refusing symlinks and any path that
/// would leave the worktree.
fn write_and_stage_page(wt_dir: &Path, target_rel: &str, content: &str) -> Result<()> {
    let mut cur = wt_dir.to_path_buf();
    for comp in Path::new(target_rel).components() {
        match comp {
            std::path::Component::Normal(seg) => {
                cur.push(seg);
                match std::fs::symlink_metadata(&cur) {
                    Ok(meta) => {
                        if meta.file_type().is_symlink() {
                            bail!(
                                "refusing to traverse or write through symlink inside temp worktree: {}",
                                cur.display()
                            );
                        }
                    }
                    Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
                    Err(e) => {
                        return Err(e).with_context(|| {
                            format!("inspect symlink_metadata for {}", cur.display())
                        });
                    }
                }
            }
            std::path::Component::CurDir => {}
            other => {
                bail!(
                    "refusing non-relative path component `{other:?}` in target_rel `{target_rel}`"
                );
            }
        }
    }
    let target_full = cur;
    let canon_wt = wt_dir
        .canonicalize()
        .with_context(|| format!("canonicalize temp worktree {}", wt_dir.display()))?;
    if let Some(parent) = target_full.parent() {
        std::fs::create_dir_all(parent)
            .with_context(|| format!("create parent dirs for {}", target_full.display()))?;
        let canon_parent = parent
            .canonicalize()
            .with_context(|| format!("canonicalize parent dir {}", parent.display()))?;
        if !canon_parent.starts_with(&canon_wt) {
            bail!(
                "refusing to write outside temp worktree: parent {} escapes {}",
                canon_parent.display(),
                canon_wt.display()
            );
        }
    }
    match std::fs::symlink_metadata(&target_full) {
        Ok(meta) => {
            if meta.file_type().is_symlink() || !meta.file_type().is_file() {
                bail!(
                    "refusing to overwrite non-regular or symlink target inside temp worktree: {}",
                    target_full.display()
                );
            }
        }
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
        Err(e) => {
            return Err(e).with_context(|| {
                format!(
                    "inspect symlink_metadata for target {}",
                    target_full.display()
                )
            });
        }
    }
    std::fs::write(&target_full, content)
        .with_context(|| format!("write patched doc {}", target_full.display()))?;

    let stage_out = git_cmd_isolated(wt_dir)
        .args(["add", "--", target_rel])
        .output()
        .context("spawn git add in temp worktree")?;
    if !stage_out.status.success() {
        bail!(
            "git add failed in temp worktree: {}",
            String::from_utf8_lossy(&stage_out.stderr).trim()
        );
    }
    Ok(())
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum ExistingPrStatus {
    None,
    Draft(u64),
}

/// Parse `gh pr list --base <base> --head <branch> --state open --json number,isDraft` output.
/// Fails closed if any open PR on `branch_name` has `isDraft == false` (a human has marked it
/// ready for review), if `isDraft` is omitted, or if the JSON is malformed.
pub(super) fn parse_existing_open_pr_draft_guard(
    raw_json: &str,
    branch_name: &str,
) -> Result<ExistingPrStatus> {
    #[derive(Debug, serde::Deserialize)]
    #[serde(rename_all = "camelCase")]
    struct OpenPrDraftRecord {
        number: u64,
        is_draft: Option<bool>,
    }
    let records: Vec<OpenPrDraftRecord> = serde_json::from_str(raw_json)
        .with_context(|| format!("parse existing open PR list JSON for `{branch_name}`"))?;
    for rec in &records {
        match rec.is_draft {
            Some(false) => {
                bail!(
                    "refusing to force-push onto non-draft PR #{} for branch `{branch_name}` (isDraft=false; human has marked it ready for review)",
                    rec.number
                );
            }
            None => {
                bail!(
                    "refusing to force-push onto PR #{} for branch `{branch_name}`: missing `isDraft` field in GitHub CLI response",
                    rec.number
                );
            }
            Some(true) => {}
        }
    }
    Ok(match records.first() {
        Some(rec) => ExistingPrStatus::Draft(rec.number),
        None => ExistingPrStatus::None,
    })
}

pub(super) fn push_and_open_or_update_draft_pr(
    repo_root: &Path,
    spec: &vox_doc_pipeline::claims::self_heal_bot::BotDraftPrSpec,
    live_open_branches: &mut std::collections::BTreeSet<String>,
) -> Result<bool> {
    let base_ref = if spec.target_base.trim().is_empty() {
        "main"
    } else {
        spec.target_base.trim()
    };
    let existing_out = Command::new("gh")
        .args([
            "pr",
            "list",
            "--base",
            base_ref,
            "--head",
            &spec.branch_name,
            "--state",
            "open",
            "--json",
            "number,isDraft",
        ])
        .current_dir(repo_root)
        .output()
        .context("check existing open draft PR via gh")?;
    if !existing_out.status.success() {
        bail!(
            "gh pr list for `{}` failed: {}",
            spec.branch_name,
            String::from_utf8_lossy(&existing_out.stderr).trim()
        );
    }
    let existing_raw = String::from_utf8_lossy(&existing_out.stdout);
    let existing_pr_num =
        match parse_existing_open_pr_draft_guard(&existing_raw, &spec.branch_name)? {
            ExistingPrStatus::Draft(num) => Some(num),
            ExistingPrStatus::None => None,
        };

    if existing_pr_num.is_none() {
        let refreshed_live = fetch_live_open_bot_draft_branches(repo_root)?;
        *live_open_branches = refreshed_live;
        if should_skip_new_draft_pr(live_open_branches, &spec.branch_name) {
            eprintln!(
                "Live GitHub open Draft PR cap ({}) reached (open={}); refusing to create new Draft PR for `{}`",
                vox_doc_pipeline::claims::self_heal_bot::MAX_CONCURRENT_BOT_DRAFT_PRS,
                live_open_branches.len(),
                spec.branch_name
            );
            return Ok(false);
        }
    }

    let ls_out = git_cmd_isolated(repo_root)
        .args([
            "ls-remote",
            "--heads",
            "origin",
            &format!("refs/heads/{}", spec.branch_name),
        ])
        .output()
        .context("read expected remote tip via git ls-remote")?;
    if !ls_out.status.success() {
        bail!(
            "git ls-remote for `{}` failed: {}",
            spec.branch_name,
            String::from_utf8_lossy(&ls_out.stderr).trim()
        );
    }
    let expected_sha = String::from_utf8_lossy(&ls_out.stdout)
        .split_whitespace()
        .next()
        .unwrap_or("")
        .to_string();
    let lease_arg = format!(
        "--force-with-lease=refs/heads/{}:{expected_sha}",
        spec.branch_name
    );
    let push_out = git_cmd_isolated(repo_root)
        .args(["push", &lease_arg, "origin", &spec.branch_name])
        .output()
        .context("push draft PR branch to origin")?;
    if !push_out.status.success() {
        bail!(
            "git push {} failed: {}",
            spec.branch_name,
            String::from_utf8_lossy(&push_out.stderr).trim()
        );
    }

    if let Some(num) = existing_pr_num {
        let edit_out = Command::new("gh")
            .args([
                "pr",
                "edit",
                &num.to_string(),
                "--title",
                &spec.title,
                "--body",
                &spec.body,
            ])
            .current_dir(repo_root)
            .output()
            .context("update existing draft PR via gh")?;
        if !edit_out.status.success() {
            bail!(
                "gh pr edit #{num} failed: {}",
                String::from_utf8_lossy(&edit_out.stderr).trim()
            );
        }
        live_open_branches.insert(spec.branch_name.clone());
    } else {
        // Strictly `--draft`; NEVER auto-merge or call `gh pr merge`.
        let create_out = Command::new("gh")
            .args([
                "pr",
                "create",
                "--draft",
                "--base",
                &spec.target_base,
                "--head",
                &spec.branch_name,
                "--title",
                &spec.title,
                "--body",
                &spec.body,
            ])
            .current_dir(repo_root)
            .output()
            .context("create draft PR via gh")?;
        if !create_out.status.success() {
            bail!(
                "gh pr create --draft for `{}` failed: {}",
                spec.branch_name,
                String::from_utf8_lossy(&create_out.stderr).trim()
            );
        }
        live_open_branches.insert(spec.branch_name.clone());
    }
    Ok(true)
}

#[cfg(test)]
mod phase_717_heal_tests {
    use super::super::self_heal_metrics::{
        GH_PR_LIST_SYNC_LIMIT, reconcile_bot_metrics_from_gh_json_with_meta,
    };
    use super::super::self_heal_plan::plan_deduplicated_draft_prs;
    use super::super::self_heal_staging::{
        SelfHealStagingCandidate, SelfHealStagingOutcome, finalize_self_heal_staging_result,
        grounded_backtick_symbols_from_spans, load_llm_verify_cache_for_heal_plan,
    };
    use super::*;
    use vox_doc_pipeline::claims::llm_verifier::EvidenceSpan;
    use vox_doc_pipeline::claims::self_heal_bot::{BotDraftPrSpec, BotMetricsLedger};

    #[test]
    fn materialize_draft_pr_branch_in_temp_worktree_commits_only_target_doc_without_dirtying_main_checkout()
     {
        let tmp = tempfile::tempdir().expect("tempdir");
        let root = tmp.path();
        std::fs::create_dir_all(root.join("docs/src")).unwrap();
        let orig_md = "---\ntitle: \"Guide\"\nstatus: \"current\"\n---\n\n# Guide\n\nOld text.\n";
        let patched_md =
            "---\ntitle: \"Guide\"\nstatus: \"current\"\n---\n\n# Guide\n\nNew text.\n";
        std::fs::write(root.join("docs/src/guide.md"), orig_md).unwrap();
        std::fs::write(root.join("README.md"), "# Untouched\n").unwrap();

        let run_git = |args: &[&str]| {
            // vox-arch-check: allow git-exec
            let mut cmd = Command::new("git");
            for (k, _) in std::env::vars_os() {
                if k.to_string_lossy().starts_with("GIT_") {
                    cmd.env_remove(&k);
                }
            }
            let out = cmd.args(args).current_dir(root).output().expect("git");
            assert!(
                out.status.success(),
                "git {:?} failed: {}",
                args,
                String::from_utf8_lossy(&out.stderr)
            );
            String::from_utf8_lossy(&out.stdout).trim().to_string()
        };

        run_git(&["init", "-b", "main"]);
        run_git(&["config", "user.name", "Test"]);
        run_git(&["config", "user.email", "test@example.com"]);
        run_git(&["config", "commit.gpgsign", "false"]);
        run_git(&["add", "."]);
        run_git(&["commit", "-m", "initial"]);

        let spec = BotDraftPrSpec {
            branch_name: "bot/doc-self-heal-guide".to_string(),
            target_base: "main".to_string(),
            is_draft: true,
            auto_merge: false,
            updated_in_place: false,
            title: "docs(guide): self-heal drift in docs/src/guide.md".to_string(),
            body: "body".to_string(),
            modified_paths: vec!["docs/src/guide.md".to_string()],
        };

        materialize_draft_pr_branch_in_temp_worktree(root, &spec, patched_md)
            .expect("materialize branch");

        assert_eq!(run_git(&["rev-parse", "--abbrev-ref", "HEAD"]), "main");
        assert!(
            run_git(&["status", "--porcelain"]).is_empty(),
            "main checkout must remain clean"
        );
        assert_eq!(
            std::fs::read_to_string(root.join("docs/src/guide.md")).unwrap(),
            orig_md
        );
        let changed = run_git(&["diff", "--name-only", "main..bot/doc-self-heal-guide"]);
        assert_eq!(changed, "docs/src/guide.md");
        let branch_content = run_git(&["show", "bot/doc-self-heal-guide:docs/src/guide.md"]);
        assert_eq!(branch_content, patched_md.trim_end_matches('\n'));

        // Many pages land in one commit; a page count mismatch is refused.
        let mut many = spec.clone();
        many.branch_name = "bot/doc-self-heal-general".to_string();
        many.modified_paths = vec!["docs/src/guide.md".into(), "docs/src/other.md".into()];
        let pages = [patched_md.to_string(), patched_md.to_string()];
        materialize_draft_pr_files_in_temp_worktree(root, &many, &pages).expect("two pages");
        assert_eq!(
            run_git(&["diff", "--name-only", "main..bot/doc-self-heal-general"]),
            "docs/src/guide.md\ndocs/src/other.md"
        );
        assert!(materialize_draft_pr_files_in_temp_worktree(root, &many, &pages[..1]).is_err());
    }

    #[test]
    fn fetch_origin_branch_if_exists_handles_new_and_existing_remote_branches_for_force_with_lease()
    {
        let tmp = tempfile::tempdir().expect("tempdir");
        let bare = tmp.path().join("origin.git");
        let repo = tmp.path().join("work");
        std::fs::create_dir_all(&bare).unwrap();
        std::fs::create_dir_all(&repo).unwrap();

        let run_git = |cwd: &Path, args: &[&str]| {
            let out = git_cmd_isolated(cwd).args(args).output().expect("git");
            assert!(
                out.status.success(),
                "git {:?} in {} failed: {}",
                args,
                cwd.display(),
                String::from_utf8_lossy(&out.stderr)
            );
        };

        run_git(&bare, &["init", "--bare", "-b", "main"]);
        run_git(&repo, &["init", "-b", "main"]);
        run_git(&repo, &["config", "user.name", "Test"]);
        run_git(&repo, &["config", "user.email", "test@example.com"]);
        run_git(&repo, &["config", "commit.gpgsign", "false"]);
        std::fs::write(repo.join("README.md"), "# Init\n").unwrap();
        run_git(&repo, &["add", "."]);
        run_git(&repo, &["commit", "-m", "init"]);
        run_git(
            &repo,
            &["remote", "add", "origin", &bare.display().to_string()],
        );
        run_git(&repo, &["push", "-u", "origin", "main"]);

        // 1. New branch does not exist on origin -> graceful Ok(false)
        let branch = "bot/doc-self-heal-guide";
        run_git(&repo, &["branch", branch, "HEAD"]);
        assert!(!fetch_origin_branch_if_exists(&repo, branch).expect("ls-remote new"));
        run_git(&repo, &["push", "--force-with-lease", "origin", branch]);

        // 2. Delete local tracking ref to simulate fresh shallow runner where remote branch exists
        run_git(
            &repo,
            &["update-ref", "-d", &format!("refs/remotes/origin/{branch}")],
        );
        // Make a new commit on the branch
        std::fs::write(repo.join("README.md"), "# Updated\n").unwrap();
        run_git(&repo, &["checkout", branch]);
        run_git(&repo, &["add", "README.md"]);
        run_git(&repo, &["commit", "-m", "update"]);
        run_git(&repo, &["checkout", "main"]);

        // Fetching existing remote branch restores refs/remotes/origin/<branch> so --force-with-lease succeeds
        assert!(fetch_origin_branch_if_exists(&repo, branch).expect("fetch existing"));
        run_git(&repo, &["push", "--force-with-lease", "origin", branch]);
    }

    #[test]
    fn phase_717_remediation_guards_live_pr_cap_limit_warning_branch_dedup_cache_errors_and_staging_errors()
     {
        // 1. Live open PR cap fail-closed logic
        let live_json = serde_json::json!([
            {"headRefName": "bot/doc-self-heal-a"},
            {"headRefName": "bot/doc-self-heal-b"},
            {"headRefName": "bot/doc-self-heal-c"},
            {"headRefName": "unrelated-branch"}
        ])
        .to_string();
        let live = parse_live_open_bot_draft_branches(&live_json).expect("parse live");
        assert_eq!(live.len(), 3);
        assert!(
            should_skip_new_draft_pr(&live, "bot/doc-self-heal-d"),
            "4th new branch must be skipped when live_open >= 3"
        );
        assert!(
            !should_skip_new_draft_pr(&live, "bot/doc-self-heal-a"),
            "existing open branch may update in place"
        );

        // 2. --sync-bot-metrics limit 200 ceiling detection
        let existing = BotMetricsLedger::default();
        let mut arr = Vec::new();
        for i in 0..GH_PR_LIST_SYNC_LIMIT {
            arr.push(serde_json::json!({
                "number": i + 1,
                "headRefName": "other-branch",
                "state": "CLOSED",
                "mergedAt": null,
                "files": []
            }));
        }
        let at_limit = reconcile_bot_metrics_from_gh_json_with_meta(
            &existing,
            &serde_json::Value::Array(arr.clone()).to_string(),
        )
        .expect("reconcile at limit");
        assert!(at_limit.hit_limit_ceiling);
        arr.pop();
        let below_limit = reconcile_bot_metrics_from_gh_json_with_meta(
            &existing,
            &serde_json::Value::Array(arr).to_string(),
        )
        .expect("reconcile below limit");
        assert!(!below_limit.hit_limit_ceiling);

        // 3. Branch deduplication skips second colliding doc (e.g. docs/src/foo.md vs docs/src/foo.mdx)
        let make_cand = |doc_path: &str| SelfHealStagingCandidate {
            candidate: vox_doc_pipeline::pipeline::openwiki_heal::Tier2ProseHealCandidate {
                doc_path: doc_path.to_string(),
                summary: "fix".to_string(),
                unified_diff: String::new(),
                original_hash: "h".to_string(),
                patched_markdown: "---\ntitle: T\n---\n\n# T\n\nBody.\n".to_string(),
                evidence_citations: vec!["[src/lib.rs:L1-L1]".to_string()],
                gate_report: vox_doc_pipeline::pipeline::openwiki_heal::Tier2GateReport {
                    passed: true,
                    rewrite_guard_passed: true,
                    doc_lint_passed: true,
                    diagram_check_passed: true,
                    doctest_passed: true,
                    diagnostics: vec![],
                },
                draft_pr: None,
                section_edit: None,
            },
            evidence_citations: vec!["[src/lib.rs:L1-L1]".to_string()],
            evidence_spans: vec![],
        };
        let mut ledger = BotMetricsLedger::default();
        let planned = plan_deduplicated_draft_prs(
            &mut ledger,
            &[
                make_cand("docs/src/reference/foo.md"),
                make_cand("docs/src/reference/foo.mdx"),
            ],
        )
        .expect("plan dedup");
        assert_eq!(planned.len(), 1, "one draft PR per docs area");
        assert_eq!(
            planned[0].0.modified_paths,
            vec!["docs/src/reference/foo.md", "docs/src/reference/foo.mdx"]
        );
        assert_eq!(planned[0].0.branch_name, "bot/doc-self-heal-reference");
        assert_eq!(planned[0].1.len(), 2);

        // 3b. Several fixes on one page are merged; an overlapping one waits.
        let original = "---\ntitle: T\n---\n\n# T\n\nOne.\nTwo.\n";
        let line_fix = |line: usize, old: &str, new: &str| {
            let mut c = make_cand("docs/src/reference/foo.md");
            c.candidate.patched_markdown = original.replace(old, new);
            c.candidate.section_edit = Some(
                vox_doc_pipeline::pipeline::openwiki_heal::Tier2SectionEdit {
                    line_start: line,
                    line_end: line,
                    replacement_prose: new.to_string(),
                },
            );
            c
        };
        let merged = plan_deduplicated_draft_prs(
            &mut BotMetricsLedger::default(),
            &[
                line_fix(7, "One.", "Uno."),
                line_fix(8, "Two.", "Dos."),
                line_fix(8, "Two.", "Deux."),
            ],
        )
        .expect("plan merged page");
        assert_eq!(merged[0].0.modified_paths.len(), 1);
        assert_eq!(merged[0].1, ["---\ntitle: T\n---\n\n# T\n\nUno.\nDos.\n"]);

        // 3c. Merged fixes together may not change more than half the page, and trailing
        // newlines, which are never spliced in, do not make the page look shorter.
        let lines: String = (4..=13).map(|n| format!("Line {n}.\n")).collect();
        let body = format!("---\ntitle: T\n---\n{lines}");
        let fixes: Vec<_> = (4..=13)
            .map(|n| {
                let mut c = line_fix(n, "", "");
                let (old, new) = (format!("Line {n}.\n"), format!("Fixed {n}."));
                c.candidate.patched_markdown = body.replace(&old, &format!("{new}\n"));
                c.candidate.section_edit.as_mut().unwrap().replacement_prose =
                    format!("{new}{}", "\n".repeat(20));
                c
            })
            .collect();
        let capped = plan_deduplicated_draft_prs(&mut BotMetricsLedger::default(), &fixes)
            .expect("plan capped page");
        assert_eq!(capped[0].1[0].matches("Fixed").count(), 6);
        assert_eq!(capped[0].1[0].lines().count(), 13);

        // 4. Corrupt llm-verify-cache.v1.json surfaces parse Err (missing returns Ok(None))
        let tmp = tempfile::tempdir().unwrap();
        let missing = tmp.path().join("missing.json");
        assert!(
            load_llm_verify_cache_for_heal_plan(&missing)
                .unwrap()
                .is_none()
        );
        let corrupt = tmp.path().join("corrupt.json");
        std::fs::write(&corrupt, "{not valid json").unwrap();
        assert!(load_llm_verify_cache_for_heal_plan(&corrupt).is_err());

        // 5. finalize_self_heal_staging_result returns Err on DB error or non-empty outcome.errors
        assert!(finalize_self_heal_staging_result(Err(anyhow!("connect failed"))).is_err());
        assert!(
            finalize_self_heal_staging_result(Ok(SelfHealStagingOutcome {
                staged_ids: vec!["p1".into()],
                errors: vec!["p2 failed".into()],
            }))
            .is_err()
        );
        assert!(
            finalize_self_heal_staging_result(Ok(SelfHealStagingOutcome {
                staged_ids: vec!["p1".into()],
                errors: vec![],
            }))
            .is_ok()
        );

        // 6. Whole-token grounding rejects `rs`/`src`/`fn` substrings and citation paths
        let spans = vec![EvidenceSpan {
            citation: "[crates/demo/src/lib.rs:L1-L1]".into(),
            text: "pub const TIMEOUT_SECS: u64 = 45; // fn_src_rs".into(),
        }];
        let syms = grounded_backtick_symbols_from_spans(
            "Use `TIMEOUT_SECS`, never `TIMEOUT`, `rs`, `src`, or `fn`.",
            &spans,
        );
        assert!(syms.contains("TIMEOUT_SECS"));
        assert!(!syms.contains("TIMEOUT"));
        assert!(!syms.contains("rs"));
        assert!(!syms.contains("src"));
        assert!(!syms.contains("fn"));
    }

    #[test]
    fn existing_open_pr_draft_guard_refuses_non_draft_or_missing_flag() {
        let branch = "bot/doc-self-heal-guide";

        assert_eq!(
            parse_existing_open_pr_draft_guard("[]", branch).expect("empty list"),
            ExistingPrStatus::None
        );
        assert_eq!(
            parse_existing_open_pr_draft_guard(r#"[{"number": 77, "isDraft": true}]"#, branch)
                .expect("draft PR allowed"),
            ExistingPrStatus::Draft(77)
        );

        let ready_err =
            parse_existing_open_pr_draft_guard(r#"[{"number": 77, "isDraft": false}]"#, branch)
                .unwrap_err();
        assert!(
            ready_err.to_string().contains("isDraft=false")
                && ready_err.to_string().contains("#77"),
            "unexpected error for isDraft=false: {ready_err:#}"
        );

        // Mixed list with one ready-for-review PR must still refuse
        assert!(
            parse_existing_open_pr_draft_guard(
                r#"[{"number": 77, "isDraft": true}, {"number": 78, "isDraft": false}]"#,
                branch,
            )
            .is_err()
        );

        // Missing isDraft or corrupt JSON must fail closed
        assert!(parse_existing_open_pr_draft_guard(r#"[{"number": 77}]"#, branch).is_err());
        assert!(parse_existing_open_pr_draft_guard("not-json", branch).is_err());
    }

    #[test]
    fn global_bot_draft_cap_counts_mixed_bot_drafts_and_excludes_ready_drift_refresh() {
        // Ready-for-review bot/docs-drift-refresh (isDraft=false) must NOT consume a slot;
        // mixed self-heal + lychee-triage + corpus-triage fill all 3 slots.
        let mixed_ready_refresh = serde_json::json!([
            {"headRefName": "bot/doc-self-heal-cli", "isDraft": true},
            {"headRefName": "bot/docs-lychee-triage", "isDraft": true},
            {"headRefName": "bot/docs-corpus-triage", "isDraft": true},
            {"headRefName": "bot/docs-drift-refresh", "isDraft": false},
            {"headRefName": "feature/human-pr", "isDraft": true}
        ])
        .to_string();
        let open = parse_live_open_bot_draft_branches(&mixed_ready_refresh)
            .expect("parse mixed global bot draft PRs");
        assert_eq!(open.len(), 3);
        assert!(!open.contains("bot/docs-drift-refresh"));
        assert!(
            should_skip_new_draft_pr(&open, "bot/docs-scaffold-cli"),
            "4th new bot draft PR must be skipped once global cap of 3 is reached"
        );
        assert!(
            !should_skip_new_draft_pr(&open, "bot/docs-corpus-triage"),
            "existing open bot draft PR may still update in place"
        );

        // When bot/docs-drift-refresh falls back to Draft (isDraft=true), it DOES consume a slot,
        // alongside bot/docs-scaffold-*.
        let with_draft_refresh = serde_json::json!([
            {"headRefName": "bot/docs-drift-refresh", "isDraft": true},
            {"headRefName": "bot/docs-scaffold-cli", "isDraft": true},
            {"headRefName": "bot/doc-self-heal-arch", "isDraft": true}
        ])
        .to_string();
        let open_with_refresh = parse_live_open_bot_draft_branches(&with_draft_refresh)
            .expect("parse draft drift-refresh + scaffold");
        assert_eq!(open_with_refresh.len(), 3);
        assert!(open_with_refresh.contains("bot/docs-drift-refresh"));
        assert!(open_with_refresh.contains("bot/docs-scaffold-cli"));
        assert!(should_skip_new_draft_pr(
            &open_with_refresh,
            "bot/docs-lychee-triage"
        ));

        // 2 drafts + 1 non-draft drift-refresh leaves 1 slot open.
        let two_drafts = serde_json::json!([
            {"headRefName": "bot/docs-lychee-triage", "isDraft": true},
            {"headRefName": "bot/docs-scaffold-mcp", "isDraft": true},
            {"headRefName": "bot/docs-drift-refresh", "isDraft": false}
        ])
        .to_string();
        let open_two = parse_live_open_bot_draft_branches(&two_drafts).expect("parse two drafts");
        assert_eq!(open_two.len(), 2);
        assert!(
            !should_skip_new_draft_pr(&open_two, "bot/docs-corpus-triage"),
            "non-draft bot/docs-drift-refresh must not block the 3rd global draft slot"
        );
    }

    #[cfg(unix)]
    #[test]
    fn materialize_draft_pr_branch_rejects_dangling_leaf_and_intermediate_dir_symlinks() {
        use std::os::unix::fs::symlink;

        let tmp = tempfile::tempdir().expect("tempdir");
        let repo = tmp.path().join("repo");
        let outside = tmp.path().join("outside");
        std::fs::create_dir_all(repo.join("docs/src")).unwrap();
        std::fs::create_dir_all(&outside).unwrap();

        let escaped_leaf = outside.join("escaped-leaf.md");
        symlink(&escaped_leaf, repo.join("docs/src/dangling.md")).unwrap();
        symlink(&outside, repo.join("docs/src/linkdir")).unwrap();

        let run_git = |args: &[&str]| {
            let out = git_cmd_isolated(&repo).args(args).output().expect("git");
            assert!(
                out.status.success(),
                "git {:?} failed: {}",
                args,
                String::from_utf8_lossy(&out.stderr)
            );
        };
        run_git(&["init", "-b", "main"]);
        run_git(&["config", "user.name", "Test"]);
        run_git(&["config", "user.email", "test@example.com"]);
        run_git(&["config", "commit.gpgsign", "false"]);
        run_git(&["add", "."]);
        run_git(&["commit", "-m", "initial with symlinks"]);

        let leaf_spec = BotDraftPrSpec {
            branch_name: "bot/doc-self-heal-dangling".to_string(),
            target_base: "main".to_string(),
            is_draft: true,
            auto_merge: false,
            updated_in_place: false,
            title: "docs: dangling leaf".to_string(),
            body: "body".to_string(),
            modified_paths: vec!["docs/src/dangling.md".to_string()],
        };
        let leaf_err =
            materialize_draft_pr_branch_in_temp_worktree(&repo, &leaf_spec, "# Escaped\n")
                .expect_err("dangling leaf symlink must be rejected");
        assert!(
            leaf_err.to_string().contains("symlink"),
            "unexpected dangling leaf error: {leaf_err:#}"
        );
        assert!(
            !escaped_leaf.exists(),
            "dangling leaf symlink target must never be created outside worktree"
        );

        let dir_spec = BotDraftPrSpec {
            branch_name: "bot/doc-self-heal-linkdir".to_string(),
            target_base: "main".to_string(),
            is_draft: true,
            auto_merge: false,
            updated_in_place: false,
            title: "docs: symlinked intermediate dir".to_string(),
            body: "body".to_string(),
            modified_paths: vec!["docs/src/linkdir/guide.md".to_string()],
        };
        let dir_err = materialize_draft_pr_branch_in_temp_worktree(&repo, &dir_spec, "# Escaped\n")
            .expect_err("symlinked intermediate directory must be rejected");
        assert!(
            dir_err.to_string().contains("symlink"),
            "unexpected intermediate dir error: {dir_err:#}"
        );
        assert!(
            !outside.join("guide.md").exists(),
            "symlinked intermediate dir must never be written into outside worktree"
        );
    }
}
