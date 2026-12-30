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
}
