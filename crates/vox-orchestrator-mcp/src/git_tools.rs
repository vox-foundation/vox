//! Git integration tool handlers for the Vox MCP server.
//!
//! Covers: log, diff, status, blame.
//!
//! Uses [`tokio::process::Command`] so the async MCP dispatcher does not block the runtime
//! while waiting on `git` subprocess I/O.

use std::path::{Path, PathBuf};

use crate::git_exec::{GitExec, GitExecError};
use crate::params::ToolResult;
use crate::server_state::ServerState;

const REM_GIT_EXEC: &str = "Ensure `git` is on PATH and the MCP workspace points at a repository with a usable `git_root`.";

fn git_cwd(state: &ServerState) -> PathBuf {
    let effective = crate::effective_repo::active_effective_repo(state);
    if effective.project_id.is_none() && effective.repository_id == state.repository.repository_id {
        return state
            .repository
            .git_root
            .clone()
            .unwrap_or(effective.repo_root);
    }
    effective.repo_root
}

/// Run `git log` to show recent commits.
pub async fn git_log(state: &ServerState, max_commits: Option<usize>) -> String {
    let n = max_commits.unwrap_or(10).to_string();
    let exec = GitExec::new(git_cwd(state));
    match exec.run(&["log", "--oneline", "-n", &n]).await {
        Ok(o) => ToolResult::ok(o.stdout).to_json(),
        Err(GitExecError::NonZero { stdout, .. }) => ToolResult::ok(stdout).to_json(),
        Err(e) => {
            ToolResult::<String>::err_with_remediation(format!("git log failed: {e}"), REM_GIT_EXEC)
                .to_json()
        }
    }
}

/// Validate a path argument passed to `git diff` / `git blame`.
///
/// Rejects empty strings, leading `-` flags, git pathspec magic (`:(...)`),
/// and paths that resolve outside `root`.
pub(crate) fn validate_git_path_arg(root: &Path, raw: &str) -> Result<String, String> {
    if raw.trim().is_empty() {
        return Err("git path argument must not be empty".to_string());
    }
    if raw.starts_with('-') {
        return Err("git path argument must not start with '-'".to_string());
    }
    if raw.starts_with(':') {
        return Err("git pathspec magic (leading ':') is forbidden".to_string());
    }
    let root_canon =
        std::fs::canonicalize(root).map_err(|e| format!("failed to canonicalize git root: {e}"))?;
    let resolved =
        crate::workspace_path::resolve_confined_path_in_root(&root_canon, raw, false, false)
            .map_err(|e| e.message())?;
    let rel = resolved
        .strip_prefix(&root_canon)
        .map_err(|_| "git path resolves outside repository root".to_string())?;
    let rel_str = rel.to_string_lossy();
    if rel_str.is_empty() {
        return Err("git path argument must name a file or subdirectory".to_string());
    }
    Ok(rel_str.into_owned())
}

/// Run `git diff` for a file or the whole working tree.
pub async fn git_diff(state: &ServerState, path: Option<&str>) -> String {
    git_diff_for_task(state, path, None).await
}

/// Run `git diff`, optionally narrowed to `path` or to the `write_files` / hopper affinities of `task_id`.
pub async fn git_diff_for_task(
    state: &ServerState,
    path: Option<&str>,
    task_id: Option<u64>,
) -> String {
    let cwd = git_cwd(state);
    let mut cmd = tokio::process::// vox-arch-check: allow git-exec
        Command::new("git");
    cmd.current_dir(&cwd);
    cmd.arg("diff");
    if let Some(p) = path {
        let validated = match validate_git_path_arg(&cwd, p) {
            Ok(v) => v,
            Err(e) => {
                return ToolResult::<String>::err_with_remediation(e, REM_GIT_EXEC).to_json();
            }
        };
        cmd.arg("--").arg(validated);
    } else if let Some(tid) = task_id {
        let eff = crate::effective_repo::active_effective_repo(state);
        let eff_pid = eff
            .project_id
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty());
        let eff_rid = eff.repository_id.trim();
        let scope_matches = |pid: Option<&str>, rid: Option<&str>| -> bool {
            let p_ok = match (eff_pid, pid.map(str::trim).filter(|s| !s.is_empty())) {
                (Some(ep), Some(tp)) => ep == tp,
                (Some(_), None) => false,
                (None, Some(_)) => false,
                (None, None) => true,
            };
            let r_ok = match rid.map(str::trim).filter(|s| !s.is_empty()) {
                Some(tr) => eff_rid.is_empty() || tr == eff_rid,
                None => true,
            };
            p_ok && r_ok
        };
        let task_opt = state
            .orchestrator
            .all_tasks()
            .into_iter()
            .find(|t| t.id.0 == tid);
        let mut candidates: Vec<String> = Vec::new();
        if let Some(t) = task_opt {
            if !scope_matches(t.project_id.as_deref(), t.repository_id.as_deref()) {
                return ToolResult::<String>::err(format!(
                    "SCOPE_VIOLATION: task {tid} does not belong to active project/repository"
                ))
                .to_json();
            }
            candidates = t
                .write_files()
                .into_iter()
                .map(|p| p.to_string_lossy().replace('\\', "/"))
                .collect();
        }
        if candidates.is_empty() {
            let hopper = state.orchestrator.hopper();
            let linked = hopper
                .inbox()
                .await
                .into_iter()
                .chain(hopper.assigned().await)
                .chain(hopper.history().await)
                .find(|item| item.orch_task_id == Some(tid));
            if let Some(item) = linked {
                if !scope_matches(item.project_id.as_deref(), item.repository_id.as_deref()) {
                    return ToolResult::<String>::err(format!(
                        "SCOPE_VIOLATION: hopper task {tid} does not belong to active project/repository"
                    ))
                    .to_json();
                }
                candidates = item
                    .affinity_hints
                    .into_iter()
                    .map(|p| p.replace('\\', "/"))
                    .collect();
            }
        }
        if candidates.is_empty() {
            return ToolResult::ok(String::new()).to_json();
        }
        let mut valid_paths = Vec::new();
        for c in candidates {
            if let Ok(vp) = validate_git_path_arg(&cwd, &c) {
                if !valid_paths.contains(&vp) {
                    valid_paths.push(vp);
                }
            }
        }
        if valid_paths.is_empty() {
            return ToolResult::ok(String::new()).to_json();
        }
        cmd.arg("--");
        for vp in valid_paths {
            cmd.arg(vp);
        }
    }

    match cmd.output().await {
        Ok(o) => {
            if !o.status.success() {
                let stderr = String::from_utf8_lossy(&o.stderr).trim().to_string();
                return ToolResult::<String>::err_with_remediation(
                    format!("git diff failed (exit {}): {stderr}", o.status),
                    REM_GIT_EXEC,
                )
                .to_json();
            }
            let text = String::from_utf8_lossy(&o.stdout).to_string();
            ToolResult::ok(text).to_json()
        }
        Err(e) => ToolResult::<String>::err_with_remediation(
            format!("git diff failed: {e}"),
            REM_GIT_EXEC,
        )
        .to_json(),
    }
}

/// Run `git status` to see working tree status.
pub async fn git_status(state: &ServerState) -> String {
    let output = tokio::process::// vox-arch-check: allow git-exec
        Command::new("git")
    .current_dir(git_cwd(state))
    .args(["status", "--short"])
    .output()
    .await;

    match output {
        Ok(o) => {
            let text = String::from_utf8_lossy(&o.stdout).to_string();
            ToolResult::ok(text).to_json()
        }
        Err(e) => ToolResult::<String>::err_with_remediation(
            format!("git status failed: {e}"),
            REM_GIT_EXEC,
        )
        .to_json(),
    }
}

/// Run `git blame` for a specific file.
pub async fn git_blame(state: &ServerState, path: &str) -> String {
    let cwd = git_cwd(state);
    let validated = match validate_git_path_arg(&cwd, path) {
        Ok(v) => v,
        Err(e) => {
            return ToolResult::<String>::err_with_remediation(e, REM_GIT_EXEC).to_json();
        }
    };
    let output = tokio::process::// vox-arch-check: allow git-exec
        Command::new("git")
    .current_dir(&cwd)
    .args(["blame", "--", &validated])
    .output()
    .await;

    match output {
        Ok(o) => {
            let text = String::from_utf8_lossy(&o.stdout).to_string();
            ToolResult::ok(text).to_json()
        }
        Err(e) => ToolResult::<String>::err_with_remediation(
            format!("git blame failed: {e}"),
            REM_GIT_EXEC,
        )
        .to_json(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;
    use tokio::sync::Mutex;
    use vox_orchestrator::{
        AffinityGroupRegistry, Orchestrator, OrchestratorConfig, SessionConfig, SessionManager,
    };
    use vox_repository::{RepoCapabilities, RepositoryContext};
    use vox_skills::new_registry_arc;

    fn test_state_with_root(root: PathBuf) -> ServerState {
        let cfg = OrchestratorConfig::for_testing();
        let orch_cfg = cfg.clone();
        let groups = AffinityGroupRegistry::new(vec![]);
        let session_cfg = SessionConfig {
            persist: false,
            sessions_dir: std::env::temp_dir().join("vox-mcp-git-tools-test-sessions"),
            ..SessionConfig::default()
        };
        let session_manager = SessionManager::new(session_cfg).expect("session manager");
        let repository = RepositoryContext {
            root: root.clone(),
            git_root: Some(root),
            repository_id: "git-tools-test".into(),
            origin_url: None,
            capabilities: RepoCapabilities {
                vox_project: false,
                cargo_workspace: false,
                cargo_package: false,
                node_workspace: false,
                python_project: false,
                go_module: false,
                git: true,
            },
            has_vox_agents_dir: false,
            vox_toml: None,
        };
        ServerState::hermetic_stub(
            cfg,
            repository,
            Arc::new(Orchestrator::with_groups(orch_cfg, groups)),
            Arc::new(Mutex::new(session_manager)),
            new_registry_arc(),
        )
    }

    #[test]
    fn validate_git_path_arg_rejects_empty_flags_and_escapes() {
        let parent = tempfile::tempdir().expect("parent");
        let repo = parent.path().join("repo");
        std::fs::create_dir_all(repo.join("src")).expect("mkdir");
        std::fs::write(repo.join("src/main.rs"), "fn main() {}\n").expect("write");

        assert!(validate_git_path_arg(&repo, "").is_err());
        assert!(validate_git_path_arg(&repo, "   ").is_err());
        assert!(validate_git_path_arg(&repo, "--output=/tmp/evil").is_err());
        assert!(validate_git_path_arg(&repo, "-S").is_err());
        assert!(validate_git_path_arg(&repo, "/etc/hosts").is_err());
        assert!(validate_git_path_arg(&repo, "../../outside.txt").is_err());
        assert_eq!(
            validate_git_path_arg(&repo, "src/main.rs").expect("valid path"),
            "src/main.rs"
        );
        assert_eq!(
            validate_git_path_arg(&repo, "src/new_file.rs").expect("missing inside repo"),
            "src/new_file.rs"
        );
    }

    #[tokio::test]
    async fn git_diff_and_blame_fail_closed_on_option_injection_and_escape() {
        let dir = tempfile::tempdir().expect("tempdir");
        let state = test_state_with_root(dir.path().to_path_buf());
        for bad in ["--output=/tmp/pwned", "../../outside.txt", "/etc/hosts", ""] {
            let diff_out = git_diff(&state, Some(bad)).await;
            let diff_json: serde_json::Value = serde_json::from_str(&diff_out).expect("json");
            assert_eq!(diff_json["success"], false, "git_diff({bad}): {diff_out}");

            let blame_out = git_blame(&state, bad).await;
            let blame_json: serde_json::Value = serde_json::from_str(&blame_out).expect("json");
            assert_eq!(
                blame_json["success"], false,
                "git_blame({bad}): {blame_out}"
            );
        }
    }

    #[tokio::test]
    async fn git_diff_for_task_scopes_output_to_task_write_files() {
        let dir = tempfile::tempdir().expect("tempdir");
        let git = |args: &[&str]| {
            let out = std::process::Command::new("git")
                .args(args)
                .current_dir(dir.path())
                .output()
                .expect("git");
            assert!(
                out.status.success(),
                "{}",
                String::from_utf8_lossy(&out.stderr)
            );
        };
        git(&["init", "-b", "main"]);
        std::fs::write(dir.path().join("a.txt"), "old-a\n").expect("write a");
        std::fs::write(dir.path().join("b.txt"), "old-b\n").expect("write b");
        git(&["add", "a.txt", "b.txt"]);
        git(&[
            "-c",
            "user.name=Test",
            "-c",
            "user.email=test@vox.local",
            "commit",
            "-m",
            "init",
        ]);
        std::fs::write(dir.path().join("a.txt"), "new-a\n").expect("mod a");
        std::fs::write(dir.path().join("b.txt"), "new-b\n").expect("mod b");

        let state = test_state_with_root(dir.path().to_path_buf());
        let tid = state
            .orchestrator
            .submit_task(
                "edit a only",
                vec![vox_orchestrator::types::FileAffinity::write("a.txt")],
                None,
                None,
                None,
            )
            .await
            .expect("submit task");
        let raw = git_diff_for_task(&state, None, Some(tid.0)).await;
        let json: serde_json::Value = serde_json::from_str(&raw).expect("json");
        assert_eq!(json["success"], true, "{raw}");
        let diff = json["data"].as_str().expect("diff string");
        assert!(diff.contains("new-a"), "{diff}");
        assert!(!diff.contains("new-b"), "{diff}");

        // Unknown task_id must return empty string rather than dumping the full repo diff.
        let missing_raw = git_diff_for_task(&state, None, Some(999_999)).await;
        let missing_json: serde_json::Value = serde_json::from_str(&missing_raw).expect("json");
        assert_eq!(missing_json["success"], true, "{missing_raw}");
        assert_eq!(missing_json["data"], "");

        // Cross-project task_id must fail closed with SCOPE_VIOLATION.
        let foreign_tid = state
            .orchestrator
            .submit_task_with_agent(
                "foreign repo edit",
                vec![vox_orchestrator::types::FileAffinity::write("b.txt")],
                None,
                None,
                None,
                Some(vox_orchestrator::types::TaskEnqueueHints {
                    project_id: Some("other-proj".into()),
                    repository_id: Some("other-repo".into()),
                    ..Default::default()
                }),
                None,
                None,
            )
            .await
            .expect("submit foreign task");
        let foreign_raw = git_diff_for_task(&state, None, Some(foreign_tid.0)).await;
        let foreign_json: serde_json::Value = serde_json::from_str(&foreign_raw).expect("json");
        assert_eq!(foreign_json["success"], false, "{foreign_raw}");
        assert!(
            foreign_json["error"]
                .as_str()
                .unwrap_or("")
                .contains("SCOPE_VIOLATION"),
            "{foreign_raw}"
        );
    }
}
