//! Harness panel helpers (diff review, MCP text extraction, repo file picker).

use std::sync::Arc;

use serde_json::Value;
use vox_foundation::protocol::orch_daemon_method;
use vox_orchestrator::orch_daemon::OrchDaemonClient;
use vox_repository::discover_repository_or_fallback;

/// Extract a string payload from a daemon `orch.tool_call` JSON envelope.
pub fn extract_mcp_tool_string(result: &Value) -> Result<String, String> {
    if let Some(s) = result.as_str() {
        return Ok(s.to_string());
    }
    if result.get("success") == Some(&Value::Bool(true))
        && let Some(data) = result.get("data")
        && let Some(s) = data.as_str()
    {
        return Ok(s.to_string());
    }
    if let Some(err) = result.get("error").and_then(|v| v.as_str()) {
        return Err(err.to_string());
    }
    Err("MCP tool returned no text payload".to_string())
}

fn build_git_diff_args(
    path: Option<String>,
    project_id: Option<String>,
    repository_id: Option<String>,
    repo_root: Option<String>,
    task_id: Option<String>,
) -> serde_json::Map<String, Value> {
    let mut args = serde_json::Map::new();
    if let Some(p) = path.map(|s| s.trim().to_string()).filter(|s| !s.is_empty()) {
        args.insert("path".to_string(), Value::String(p));
    }
    if let Some(pid) = project_id
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
    {
        args.insert("project_id".to_string(), Value::String(pid));
    }
    if let Some(rid) = repository_id
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
    {
        args.insert("repository_id".to_string(), Value::String(rid));
    }
    if let Some(rr) = repo_root
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
    {
        args.insert("repo_root".to_string(), Value::String(rr));
    }
    if let Some(tid) = task_id
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
    {
        args.insert("task_id".to_string(), Value::String(tid));
    }
    args
}

fn resolve_repo_files_root(
    repo_root: Option<&str>,
    project_id: Option<&str>,
) -> Result<std::path::PathBuf, String> {
    let resolved = match repo_root.map(str::trim).filter(|s| !s.is_empty()) {
        Some(raw) => vox_repository::validate_capsule_repo_root(std::path::Path::new(raw))?,
        None => {
            let cwd = std::env::current_dir()
                .map_err(|e| format!("cannot determine current directory: {e}"))?;
            let root = discover_repository_or_fallback(&cwd).root;
            std::fs::canonicalize(&root).unwrap_or(root)
        }
    };
    if let Some(pid) = project_id.map(str::trim).filter(|s| !s.is_empty()) {
        super::pty::validate_path_matches_capsule(pid, &resolved)?;
    }
    Ok(resolved)
}

/// Return staged/working-tree diff text via `vox_git_diff` (harness diff review).
#[tauri::command]
pub async fn get_task_diff(
    path: Option<String>,
    project_id: Option<String>,
    repository_id: Option<String>,
    repo_root: Option<String>,
    task_id: Option<String>,
    daemon: tauri::State<'_, Arc<crate::commands::daemon::PersistentDaemon>>,
) -> Result<String, String> {
    let addr = daemon.ensure().await?;
    let args = build_git_diff_args(path, project_id, repository_id, repo_root, task_id);
    let client = match daemon.token().await {
        Some(token) => OrchDaemonClient::with_token(addr, token),
        None => OrchDaemonClient::new(addr),
    };
    let value = client
        .call(
            orch_daemon_method::TOOL_CALL,
            serde_json::json!({ "name": "vox_git_diff", "args": Value::Object(args) }),
        )
        .await
        .map_err(|e| format!("vox_git_diff failed: {e}"))?;

    if value.get("success") == Some(&Value::Bool(false)) {
        return Err(value
            .get("error")
            .and_then(|v| v.as_str())
            .unwrap_or("git diff failed")
            .to_string());
    }

    extract_mcp_tool_string(&value)
}

/// Filter tracked repo paths by substring match (case-insensitive), preferring prefix hits.
pub fn filter_repo_paths(paths: &[String], query: &str, limit: usize) -> Vec<String> {
    let q = query.trim();
    if limit == 0 {
        return Vec::new();
    }
    if q.is_empty() {
        return paths.iter().take(limit).cloned().collect();
    }
    let q_lower = q.to_lowercase();
    let mut matches: Vec<String> = paths
        .iter()
        .filter(|p| p.to_lowercase().contains(&q_lower))
        .cloned()
        .collect();
    matches.sort_by(|a, b| {
        let a_prefix = a.to_lowercase().starts_with(&q_lower);
        let b_prefix = b.to_lowercase().starts_with(&q_lower);
        b_prefix.cmp(&a_prefix).then_with(|| a.cmp(b))
    });
    matches.truncate(limit);
    matches
}

/// List tracked files under the discovered or capsule-validated repo root (`git ls-files`), filtered by `query`.
#[tauri::command]
pub fn list_repo_files(
    query: Option<String>,
    limit: Option<usize>,
    project_id: Option<String>,
    repository_id: Option<String>,
    repo_root: Option<String>,
) -> Result<Vec<String>, String> {
    let _ = repository_id;
    let resolved_root = resolve_repo_files_root(repo_root.as_deref(), project_id.as_deref())?;

    let stdout = vox_git::read_only(&resolved_root, &["ls-files"]).map_err(|e| e.to_string())?;

    let all: Vec<String> = stdout
        .lines()
        .map(|line| line.replace('\\', "/"))
        .filter(|line| !line.is_empty())
        .collect();

    let q = query.unwrap_or_default();
    let lim = limit.unwrap_or(50);
    Ok(filter_repo_paths(&all, &q, lim))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn filter_repo_paths_empty_query_returns_first_n() {
        let paths = vec!["a.rs".to_string(), "b.rs".to_string(), "c.rs".to_string()];
        assert_eq!(
            filter_repo_paths(&paths, "", 2),
            vec!["a.rs".to_string(), "b.rs".to_string()]
        );
    }

    #[test]
    fn filter_repo_paths_substring_match_prefers_prefix() {
        let paths = vec![
            "crates/vox-gui/src/main.rs".to_string(),
            "docs/src/main.md".to_string(),
            "crates/vox-cli/src/main.rs".to_string(),
        ];
        let got = filter_repo_paths(&paths, "vox-gui", 10);
        assert_eq!(got.len(), 1);
        assert_eq!(got[0], "crates/vox-gui/src/main.rs");
    }

    #[test]
    fn filter_repo_paths_respects_limit() {
        let paths = vec!["a.rs".to_string(), "b.rs".to_string(), "c.rs".to_string()];
        assert_eq!(filter_repo_paths(&paths, ".rs", 1).len(), 1);
    }

    #[test]
    fn extract_mcp_tool_string_reads_tool_result_data() {
        let v = serde_json::json!({ "success": true, "data": "diff --git a/x" });
        assert_eq!(extract_mcp_tool_string(&v).unwrap(), "diff --git a/x");
    }

    #[test]
    fn extract_mcp_tool_string_surfaces_errors() {
        let v = serde_json::json!({ "success": false, "error": "git missing" });
        assert_eq!(extract_mcp_tool_string(&v).unwrap_err(), "git missing");
    }

    #[test]
    fn build_git_diff_args_forwards_non_blank_scope_fields() {
        let args = build_git_diff_args(
            Some("  src/lib.rs  ".into()),
            Some("  proj-1  ".into()),
            Some("  repo-2  ".into()),
            Some("  /tmp/repo-2  ".into()),
            None,
        );
        assert_eq!(args["path"], "src/lib.rs");
        assert_eq!(args["project_id"], "proj-1");
        assert_eq!(args["repository_id"], "repo-2");
        assert_eq!(args["repo_root"], "/tmp/repo-2");

        let empty = build_git_diff_args(Some(" ".into()), Some("".into()), None, None, None);
        assert!(empty.is_empty());
    }

    #[test]
    fn resolve_repo_files_root_validates_capsule_root() {
        let missing = resolve_repo_files_root(Some("/definitely/does/not/exist/vox-repo"), None);
        assert!(missing.is_err());

        let tmp = tempfile::tempdir().expect("tempdir");
        assert!(
            resolve_repo_files_root(Some(&tmp.path().to_string_lossy()), None).is_err(),
            "directory without .git/.jj must be rejected"
        );

        std::fs::create_dir_all(tmp.path().join(".git")).expect("create .git");
        let resolved = resolve_repo_files_root(Some(&tmp.path().to_string_lossy()), None)
            .expect("valid git repo root");
        assert_eq!(
            resolved,
            std::fs::canonicalize(tmp.path()).expect("canonicalize")
        );
    }

    #[test]
    fn harness_capsule_binding_check_rejects_mismatched_repo_root() {
        use vox_repository::{CapsuleManifestRecord, ProjectCapsuleStore, RepoBindingRecord};

        let tmp = tempfile::tempdir().expect("tempdir");
        let bound = tmp.path().join("bound");
        let foreign = tmp.path().join("foreign");
        std::fs::create_dir_all(bound.join(".git")).expect("bound .git");
        std::fs::create_dir_all(foreign.join(".git")).expect("foreign .git");
        let bound_canon = std::fs::canonicalize(&bound).expect("canon bound");
        let foreign_canon = std::fs::canonicalize(&foreign).expect("canon foreign");

        let store = ProjectCapsuleStore::for_user_projects_dir(tmp.path().join("projects"));
        store
            .save(&CapsuleManifestRecord {
                project_id: "proj-harness".into(),
                slug: "proj-harness".into(),
                display_name: "Harness".into(),
                priority_tier: "foreground_interactive".into(),
                repo_bindings: vec![RepoBindingRecord {
                    repository_id: "repo-harness".into(),
                    root_path: bound_canon.clone(),
                    access_mode: "workspace_isolated".into(),
                    integration_bookmark: "main".into(),
                    verification_cmd: None,
                }],
                scoped_instructions: String::new(),
                pinned_kb_shards: Vec::new(),
                protected_bookmarks: vec!["main".into()],
                created_at_ms: 1,
                archived: false,
            })
            .expect("save capsule");

        assert!(
            super::super::pty::validate_path_matches_capsule_in_store(
                &store,
                "proj-harness",
                &bound_canon
            )
            .is_ok()
        );
        assert!(
            super::super::pty::validate_path_matches_capsule_in_store(
                &store,
                "proj-harness",
                &foreign_canon
            )
            .is_err()
        );
    }

    #[test]
    fn build_git_diff_args_includes_trimmed_task_id() {
        let args = build_git_diff_args(
            None,
            Some("proj-a".into()),
            Some("repo-a".into()),
            None,
            Some(" 42 ".into()),
        );
        assert_eq!(args.get("task_id"), Some(&Value::String("42".into())));
        assert_eq!(
            args.get("project_id"),
            Some(&Value::String("proj-a".into()))
        );
        let blank = build_git_diff_args(None, None, None, None, Some("   ".into()));
        assert!(!blank.contains_key("task_id"));
    }
}
