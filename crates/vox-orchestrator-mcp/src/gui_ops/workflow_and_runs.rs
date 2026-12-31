//! Run lifecycle, workflow control, and subagent control handlers (`ORCH-SURF-03/04`, `SUBAGENT-05`).

use std::path::{Component, Path, PathBuf};

use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::{Value, json};
use vox_orchestrator_types::concilium::{ConciliumPilotActionInput, ConciliumPilotActionKind};

use crate::gui_ops::{GUI_USER_ID, require_db};
use crate::params::ToolResult;
use crate::server_state::ServerState;

fn norm_opt(raw: Option<String>) -> Option<String> {
    raw.map(|s| s.trim().to_string()).filter(|s| !s.is_empty())
}

fn non_empty<'a>(raw: &'a str, field: &str) -> Result<&'a str, String> {
    let t = raw.trim();
    if t.is_empty() {
        Err(format!("{field} must not be empty"))
    } else {
        Ok(t)
    }
}

fn now_ms() -> i64 {
    chrono::Utc::now().timestamp_millis()
}

fn wrap(res: Result<Value, String>) -> String {
    match res {
        Ok(v) => ToolResult::ok(v).to_json(),
        Err(e) => ToolResult::<Value>::err(e).to_json(),
    }
}

fn scope(state: &ServerState, s: ScopeArgs) -> (Option<String>, String) {
    let eff = crate::effective_repo::active_effective_repo(state);
    (
        norm_opt(s.project_id).or(eff.project_id),
        norm_opt(s.repository_id).unwrap_or(eff.repository_id),
    )
}

fn validate_diff_path(repo_root: &Path, worktree_path: Option<&str>) -> Result<PathBuf, String> {
    let root = repo_root
        .canonicalize()
        .map_err(|e| format!("failed to canonicalize repo_root: {e}"))?;
    let Some(raw) = worktree_path.map(str::trim).filter(|s| !s.is_empty()) else {
        return Ok(root);
    };
    if raw.contains('\0') {
        return Err("worktree_path must not contain null bytes".into());
    }
    let rel = Path::new(raw);
    if rel.components().any(|c| matches!(c, Component::ParentDir)) {
        return Err(format!("worktree_path '{raw}' escapes repository root"));
    }
    let check_rel = if rel.is_absolute() {
        rel.strip_prefix(&root)
            .or_else(|_| rel.strip_prefix(repo_root))
            .map_err(|_| format!("worktree_path '{raw}' escapes repository root"))?
    } else {
        rel
    };
    let mut cur = root.clone();
    for comp in check_rel.components() {
        if let Component::Normal(seg) = comp {
            cur.push(seg);
            let meta = std::fs::symlink_metadata(&cur)
                .map_err(|e| format!("invalid worktree_path '{raw}': {e}"))?;
            if meta.file_type().is_symlink() {
                return Err(format!("worktree_path symlink rejected: {}", cur.display()));
            }
        }
    }
    let target = cur
        .canonicalize()
        .map_err(|e| format!("invalid worktree_path '{raw}': {e}"))?;
    if !target.starts_with(&root) {
        return Err(format!("worktree_path '{raw}' escapes repository root"));
    }
    Ok(target)
}

#[derive(Debug, Default, Deserialize, JsonSchema)]
pub struct ScopeArgs {
    #[serde(default)]
    pub project_id: Option<String>,
    #[serde(default)]
    pub repository_id: Option<String>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct GuiRunCancelParams {
    pub run_id: String,
    #[serde(default)]
    pub reason: Option<String>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct GuiRunRetryParams {
    pub run_id: String,
    #[serde(flatten)]
    pub scope: ScopeArgs,
    #[serde(default)]
    pub session_id: Option<String>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct WorkflowListParams {
    #[serde(default)]
    pub limit: Option<u32>,
    #[serde(default)]
    pub status: Option<String>,
    #[serde(flatten)]
    pub scope: ScopeArgs,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct WorkflowInspectParams {
    pub run_id: String,
    #[serde(flatten)]
    pub scope: ScopeArgs,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct WorkflowSignalParams {
    pub run_id: String,
    pub signal_key: String,
    #[serde(default)]
    pub payload_json: Option<String>,
    #[serde(flatten)]
    pub scope: ScopeArgs,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct WorkflowDrainParams {
    pub target: String,
    #[serde(default)]
    pub cancel_run: Option<bool>,
    #[serde(default)]
    pub reason: Option<String>,
    #[serde(flatten)]
    pub scope: ScopeArgs,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct SubagentControlParams {
    pub agent_id: String,
    pub action: String,
    #[serde(default)]
    pub directive: Option<String>,
    #[serde(flatten)]
    pub scope: ScopeArgs,
    #[serde(default)]
    pub worktree_path: Option<String>,
}

/// Cancel a running `agent_runs` row (`ORCH-SURF-03`).
pub async fn gui_run_cancel(state: &ServerState, p: GuiRunCancelParams) -> String {
    wrap(async {
        let db = require_db(state)?;
        let run_id = non_empty(&p.run_id, "run_id")?;
        let mut row = db
            .agent_runs_get(run_id)
            .await
            .map_err(|e| e.to_string())?
            .ok_or_else(|| format!("run not found: {run_id}"))?;
        if row.status != "running" {
            return Err(format!("cannot cancel run in status '{}'", row.status));
        }
        let ts = now_ms();
        let note = norm_opt(p.reason).unwrap_or_else(|| "cancelled by operator".into());
        row.status = "cancelled".into();
        row.updated_at_ms = ts;
        row.completed_at_ms = Some(ts);
        row.last_error = Some(note.clone());
        db.agent_runs_upsert(&row).await.map_err(|e| e.to_string())?;
        Ok(json!({"run_id": row.run_id, "status": "cancelled", "completed_at_ms": ts, "last_error": note}))
    }.await)
}

/// Retry a failed or cancelled `agent_runs` row and submit a linked task (`ORCH-SURF-03`).
pub async fn gui_run_retry(state: &ServerState, p: GuiRunRetryParams) -> String {
    wrap(async {
        let db = require_db(state)?;
        let run_id = non_empty(&p.run_id, "run_id")?;
        let prev = db
            .agent_runs_get(run_id)
            .await
            .map_err(|e| e.to_string())?
            .ok_or_else(|| format!("run not found: {run_id}"))?;
        if prev.status != "failed" && prev.status != "cancelled" {
            return Err(format!("cannot retry run in status '{}'", prev.status));
        }
        let ts = now_ms();
        let new_id = format!("{}-retry-{ts}", prev.run_id);
        let row = vox_db::AgentRunRow {
            run_id: new_id.clone(), status: "running".into(), completed_steps: 0,
            cost_usd: 0.0, tokens_in: 0, tokens_out: 0, logs_ref: None,
            artifacts_json: "[]".into(), approval_ref: None,
            started_at_ms: ts, updated_at_ms: ts, completed_at_ms: None, last_error: None,
            ..prev.clone()
        };
        db.agent_runs_upsert(&row).await.map_err(|e| e.to_string())?;
        let (project_id, repository_id) = scope(state, p.scope);
        let session_id = norm_opt(p.session_id);
        let desc = norm_opt(prev.command).or_else(|| norm_opt(Some(prev.workflow_name)));
        let task_id = if let Some(description) = desc {
            let hints = vox_orchestrator::types::TaskEnqueueHints {
                chat_session_id: session_id.clone(),
                project_id: project_id.clone(),
                repository_id: Some(repository_id.clone()),
                ..Default::default()
            };
            Some(state.orchestrator
                .submit_task_with_agent(description, vec![], None, None, None, Some(hints), session_id, None)
                .await
                .map_err(|e| format!("retry run '{new_id}' created but task submit failed: {e}"))?.0)
        } else {
            None
        };
        Ok(json!({"old_run_id": prev.run_id, "run_id": new_id, "workflow_name": row.workflow_name, "status": "running", "task_id": task_id, "project_id": project_id, "repository_id": repository_id}))
    }.await)
}

/// List recent durable workflow runs (`ORCH-SURF-04`).
///
/// `workflow_run_log` is workspace-wide (it has no project/repository columns), so
/// `scope` is reported as `"workspace"` instead of echoing requested filters.
pub async fn workflow_list(state: &ServerState, p: WorkflowListParams) -> String {
    wrap(
        async {
            let db = require_db(state)?;
            let limit = i64::from(p.limit.unwrap_or(50).clamp(1, 500));
            let status = norm_opt(p.status);
            let rows = db
                .list_workflow_runs_recent(limit)
                .await
                .map_err(|e| e.to_string())?;
            let runs: Vec<Value> = rows
                .into_iter()
                .filter(|r| {
                    status
                        .as_deref()
                        .is_none_or(|s| r.get("status").and_then(Value::as_str) == Some(s))
                })
                .collect();
            Ok(json!({"scope": "workspace", "runs": runs}))
        }
        .await,
    )
}

/// Inspect a single workflow run with steps and signals (`ORCH-SURF-04`).
pub async fn workflow_inspect(state: &ServerState, p: WorkflowInspectParams) -> String {
    wrap(
        async {
            let db = require_db(state)?;
            let run_id = non_empty(&p.run_id, "run_id")?;
            let mut detail = db
                .inspect_workflow_run(run_id)
                .await
                .map_err(|e| e.to_string())?
                .ok_or_else(|| format!("workflow run not found: {run_id}"))?;
            if let Some(obj) = detail.as_object_mut() {
                obj.insert("scope".into(), json!("workspace"));
            }
            Ok(detail)
        }
        .await,
    )
}

/// Record a durable signal for an existing workflow run (`ORCH-SURF-04`).
pub async fn workflow_signal(state: &ServerState, p: WorkflowSignalParams) -> String {
    wrap(async {
        let db = require_db(state)?;
        let run_id = non_empty(&p.run_id, "run_id")?;
        let signal_key = non_empty(&p.signal_key, "signal_key")?;
        let exists = db
            .workflow_run_status_optional(run_id)
            .await
            .map_err(|e| e.to_string())?;
        if exists.is_none() {
            return Err(format!("workflow run not found: {run_id}"));
        }
        let payload = norm_opt(p.payload_json).unwrap_or_else(|| "{}".into());
        db.record_workflow_signal(run_id, signal_key, &payload).await.map_err(|e| e.to_string())?;
        Ok(json!({"recorded": true, "scope": "workspace", "run_id": run_id, "signal_key": signal_key}))
    }.await)
}

/// Mark an existing workflow run as draining and optionally cancel it (`ORCH-SURF-04`).
pub async fn workflow_drain(state: &ServerState, p: WorkflowDrainParams) -> String {
    wrap(async {
        let db = require_db(state)?;
        let target = non_empty(&p.target, "target")?;
        let exists = db
            .workflow_run_status_optional(target)
            .await
            .map_err(|e| e.to_string())?;
        if exists.is_none() {
            return Err(format!("workflow run not found: {target}"));
        }
        let (project_id, repository_id) = scope(state, p.scope);
        let pref_key = format!("gui.workflow_draining.{repository_id}.{target}");
        db.set_user_preference(GUI_USER_ID, &pref_key, "true").await.map_err(|e| e.to_string())?;
        let cancelled = if p.cancel_run == Some(true) {
            let reason = norm_opt(p.reason).unwrap_or_else(|| "drained by operator".into());
            db.record_workflow_run_cancelled(target, &reason).await.map_err(|e| e.to_string())?;
            db.workflow_run_status_optional(target)
                .await
                .map_err(|e| e.to_string())?
                .as_deref()
                == Some("cancelled")
        } else {
            false
        };
        Ok(json!({"draining": true, "cancelled": cancelled, "scope": "workspace", "target": target, "preference_key": pref_key, "project_id": project_id, "repository_id": repository_id}))
    }.await)
}

/// Pause, resume, steer, cancel, or inspect git diff for a live subagent (`SUBAGENT-05`).
pub async fn subagent_control(state: &ServerState, p: SubagentControlParams) -> String {
    wrap(async {
        let raw_id = p.agent_id.trim();
        let id: u64 = raw_id.parse().map_err(|_| format!("invalid agent_id '{raw_id}'"))?;
        let aid = vox_orchestrator::types::AgentId(id);
        let req_project_id = norm_opt(p.scope.project_id);
        let req_repository_id = norm_opt(p.scope.repository_id);
        let resolved_eff = if req_project_id.is_some() || req_repository_id.is_some() {
            crate::effective_repo::resolve_effective_repo(
                state,
                req_project_id.as_deref(),
                req_repository_id.as_deref(),
                None,
            )?
        } else {
            crate::effective_repo::active_effective_repo(state)
        };
        let project_id = resolved_eff.project_id.clone();
        let repository_id = resolved_eff.repository_id.clone();
        let action = p.action.trim();
        let val = match action {
            "pause" => {
                state.orchestrator.pause_agent(aid).map_err(|e| e.to_string())?;
                json!({"action": "pause", "agent_id": id, "ok": true})
            }
            "resume" => {
                state.orchestrator.resume_agent(aid).map_err(|e| e.to_string())?;
                json!({"action": "resume", "agent_id": id, "ok": true})
            }
            "steer" => {
                let dir = norm_opt(p.directive).ok_or("directive required for steer")?;
                let res = state.orchestrator.bulletin().apply_pilot_action(&ConciliumPilotActionInput {
                    action: ConciliumPilotActionKind::SteerAgent,
                    agent_id: id.to_string(), channel: None, directive: Some(dir.clone()),
                    fork_name: None, workspace_mode: None, target_tier: None,
                    target_node_id: None, target_model_id: None,
                });
                state.steered_prompts.lock().entry(id.to_string()).or_default().push(format!("[SUBAGENT STEER]: {dir}"));
                json!({"action": "steer", "agent_id": id, "ok": res.ok, "seq": res.seq, "message": res.message})
            }
            "cancel" => {
                let tasks = state.orchestrator.retire_agent(aid).await.map_err(|e| e.to_string())?;
                json!({"action": "cancel", "agent_id": id, "ok": true, "drained_tasks": tasks.len()})
            }
            "diff" => {
                let target = validate_diff_path(&resolved_eff.repo_root, p.worktree_path.as_deref())?;
                let out = tokio::process::Command::new("git").arg("-C").arg(&target).arg("diff").output().await.map_err(|e| e.to_string())?;
                if !out.status.success() {
                    return Err(format!("git diff failed: {}", String::from_utf8_lossy(&out.stderr).trim()));
                }
                json!({"action": "diff", "agent_id": id, "ok": true, "path": target.display().to_string(), "diff": String::from_utf8_lossy(&out.stdout)})
            }
            other => return Err(format!("invalid action '{other}'")),
        };
        if let Some(db) = state.db.as_ref() {
            let detail = json!({"action": action, "project_id": project_id, "repository_id": repository_id, "agent_id": id}).to_string();
            let _ = db.insert_activity_log_row(now_ms(), Some(&id.to_string()), None, "SubagentControl", &format!("subagent {action} on agent {id}"), &detail).await;
        }
        Ok(val)
    }.await)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::gui_ops::orchestrator::gui_run_start;
    use crate::gui_ops::test_support::{state_with_memory_db, tool_json};

    fn arg<T: serde::de::DeserializeOwned>(v: Value) -> T {
        serde_json::from_value(v).unwrap()
    }

    #[tokio::test]
    async fn gui_run_cancel_and_retry_round_trip() {
        let (state, _db) = state_with_memory_db().await;
        let s = arg(json!({"run_id": "r1", "workflow_name": "build", "command": "cargo check"}));
        assert_eq!(tool_json(&gui_run_start(&state, s).await)["success"], true);
        let c = tool_json(
            &gui_run_cancel(&state, arg(json!({"run_id": "r1", "reason": "stop"}))).await,
        );
        assert_eq!(c["data"]["status"], "cancelled");
        let r = tool_json(&gui_run_retry(&state, arg(json!({"run_id": "r1"}))).await);
        assert!(
            r["data"]["run_id"]
                .as_str()
                .unwrap()
                .starts_with("r1-retry-")
        );
    }

    #[tokio::test]
    async fn workflow_ops_and_subagent_control() {
        let (state, db) = state_with_memory_db().await;
        db.record_workflow_run_started("wf-1", "ship", 2)
            .await
            .unwrap();
        let list = tool_json(&workflow_list(&state, arg(json!({"limit": 10}))).await);
        assert_eq!(list["data"]["scope"], "workspace");
        assert!(list["data"].get("project_id").is_none());
        assert!(list["data"].get("repository_id").is_none());
        assert_eq!(list["data"]["runs"].as_array().unwrap().len(), 1);
        let missing_sig = tool_json(
            &workflow_signal(
                &state,
                arg(json!({"run_id": "missing", "signal_key": "go"})),
            )
            .await,
        );
        assert_eq!(missing_sig["success"], false);
        let missing_drain = tool_json(
            &workflow_drain(
                &state,
                arg(json!({"target": "missing", "cancel_run": true})),
            )
            .await,
        );
        assert_eq!(missing_drain["success"], false);
        let sig = tool_json(
            &workflow_signal(&state, arg(json!({"run_id": "wf-1", "signal_key": "go"}))).await,
        );
        assert_eq!(sig["data"]["recorded"], true);
        let insp = tool_json(&workflow_inspect(&state, arg(json!({"run_id": "wf-1"}))).await);
        assert_eq!(insp["data"]["signals"].as_array().unwrap().len(), 1);
        let dr = tool_json(
            &workflow_drain(&state, arg(json!({"target": "wf-1", "cancel_run": true}))).await,
        );
        assert_eq!(dr["data"]["cancelled"], true);
        assert_eq!(db.workflow_run_status("wf-1").await.unwrap(), "cancelled");
        let bad = tool_json(
            &subagent_control(&state, arg(json!({"agent_id": "bad", "action": "pause"}))).await,
        );
        assert_eq!(bad["success"], false);
        assert!(validate_diff_path(&state.repository.root, Some("../outside")).is_err());
        let aid = state.orchestrator.spawn_agent("sub-ctl").expect("spawn");
        let st =
            arg(json!({"agent_id": aid.0.to_string(), "action": "steer", "directive": "check"}));
        assert_eq!(
            tool_json(&subagent_control(&state, st).await)["data"]["ok"],
            true
        );
        assert_eq!(
            state
                .steered_prompts
                .lock()
                .get(&aid.0.to_string())
                .map(Vec::len),
            Some(1)
        );
    }
}
