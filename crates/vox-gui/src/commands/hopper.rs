//! Tauri commands for the unified task hopper. Served by the daemon (`GET /api/v2/hopper/list`
//! and the `vox_hopper_*` ops), so Axis and the dashboard read and write one persistent queue.

use std::sync::Arc;

use serde_json::json;
use tauri::State;
pub use vox_orchestrator_mcp::gui_ops::dto::orchestrator::HopperTaskDto;

use crate::commands::orchestrator::emit_tasks_changed;
use crate::remote::backend::BackendState;
use crate::remote::calls::{BackendCalls, api_data, tool_data};

const SUBMIT_TOOL: &str = "vox_hopper_submit";
const REPRIORITIZE_TOOL: &str = "vox_hopper_reprioritize";
const RENAME_TOOL: &str = "vox_hopper_rename";
const REOPEN_TOOL: &str = "vox_hopper_reopen";
const CANCEL_TOOL: &str = "vox_hopper_cancel";
const MARK_DONE_TOOL: &str = "vox_hopper_mark_done";

pub(crate) async fn list_impl<B: BackendCalls>(b: &B) -> Result<Vec<HopperTaskDto>, String> {
    api_data(b.api_v2_get("/hopper/list").await?)
}

pub(crate) async fn submit_impl<B: BackendCalls>(
    b: &B,
    intent: String,
    affinity: Vec<String>,
) -> Result<HopperTaskDto, String> {
    submit_with_options_impl(b, intent, affinity, None, None, None, None).await
}

pub(crate) async fn submit_with_options_impl<B: BackendCalls>(
    b: &B,
    intent: String,
    affinity: Vec<String>,
    session_id: Option<String>,
    priority: Option<u8>,
    project_id: Option<String>,
    repository_id: Option<String>,
) -> Result<HopperTaskDto, String> {
    let mut args = json!({ "intent": intent, "affinity": affinity });
    let obj = args.as_object_mut().expect("json! object");
    if let Some(sid) = session_id
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
    {
        obj.insert("session_id".into(), json!(sid));
    }
    if let Some(prio) = priority {
        obj.insert("priority".into(), json!(prio));
    }
    if let Some(pid) = project_id
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
    {
        obj.insert("project_id".into(), json!(pid));
    }
    if let Some(rid) = repository_id
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
    {
        obj.insert("repository_id".into(), json!(rid));
    }
    tool_data(SUBMIT_TOOL, b.call_tool(SUBMIT_TOOL, args).await?)
}

pub(crate) async fn reprioritize_impl<B: BackendCalls>(
    b: &B,
    item_id: String,
    priority: u8,
) -> Result<HopperTaskDto, String> {
    let args = json!({ "item_id": item_id, "priority": priority });
    tool_data(
        REPRIORITIZE_TOOL,
        b.call_tool(REPRIORITIZE_TOOL, args).await?,
    )
}

pub(crate) async fn rename_impl<B: BackendCalls>(
    b: &B,
    item_id: String,
    intent: String,
) -> Result<HopperTaskDto, String> {
    let trimmed = intent.trim().to_string();
    if trimmed.is_empty() {
        return Err("hopper_rename: intent must not be empty".to_string());
    }
    let args = json!({ "item_id": item_id, "intent": trimmed });
    tool_data(RENAME_TOOL, b.call_tool(RENAME_TOOL, args).await?)
}

pub(crate) async fn set_repository_impl<B: BackendCalls>(
    b: &B,
    item_id: String,
    repository_id: Option<String>,
    clear_repository_id: bool,
) -> Result<HopperTaskDto, String> {
    let mut args = json!({ "item_id": item_id });
    let obj = args.as_object_mut().expect("json! object");
    if clear_repository_id {
        obj.insert("clear_repository_id".into(), json!(true));
    } else if let Some(rid) = repository_id
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
    {
        obj.insert("repository_id".into(), json!(rid));
    } else {
        obj.insert("clear_repository_id".into(), json!(true));
    }
    tool_data(RENAME_TOOL, b.call_tool(RENAME_TOOL, args).await?)
}

pub(crate) async fn item_op_impl<B: BackendCalls>(
    b: &B,
    tool: &str,
    item_id: String,
) -> Result<HopperTaskDto, String> {
    tool_data(
        tool,
        b.call_tool(tool, json!({ "item_id": item_id })).await?,
    )
}

/// Open (inbox + assigned) hopper items plus the most recent completed ones.
#[tauri::command]
pub async fn hopper_list(
    backend: State<'_, Arc<BackendState>>,
) -> Result<Vec<HopperTaskDto>, String> {
    list_impl(&backend.current().await).await
}

#[tauri::command]
pub async fn hopper_submit(
    app_handle: tauri::AppHandle,
    backend: State<'_, Arc<BackendState>>,
    intent: String,
    affinity: Vec<String>,
    session_id: Option<String>,
    priority: Option<u8>,
    project_id: Option<String>,
    repository_id: Option<String>,
) -> Result<HopperTaskDto, String> {
    let item = submit_with_options_impl(
        &backend.current().await,
        intent,
        affinity,
        session_id,
        priority,
        project_id,
        repository_id,
    )
    .await?;
    emit_tasks_changed(&app_handle);
    Ok(item)
}

#[tauri::command]
pub async fn hopper_reopen(
    app_handle: tauri::AppHandle,
    backend: State<'_, Arc<BackendState>>,
    item_id: String,
) -> Result<HopperTaskDto, String> {
    let item = item_op_impl(&backend.current().await, REOPEN_TOOL, item_id).await?;
    emit_tasks_changed(&app_handle);
    Ok(item)
}

#[tauri::command]
pub async fn hopper_reprioritize(
    app_handle: tauri::AppHandle,
    backend: State<'_, Arc<BackendState>>,
    item_id: String,
    priority: u8,
) -> Result<HopperTaskDto, String> {
    let item = reprioritize_impl(&backend.current().await, item_id, priority).await?;
    emit_tasks_changed(&app_handle);
    Ok(item)
}

#[tauri::command]
pub async fn hopper_rename(
    app_handle: tauri::AppHandle,
    backend: State<'_, Arc<BackendState>>,
    item_id: String,
    intent: Option<String>,
    repository_id: Option<String>,
    clear_repository_id: Option<bool>,
) -> Result<HopperTaskDto, String> {
    let b = backend.current().await;
    let wants_repo = clear_repository_id == Some(true) || repository_id.is_some();
    if intent.is_none() && !wants_repo {
        return Err("hopper_rename: intent or repository_id required".to_string());
    }
    let mut args = json!({ "item_id": item_id });
    if let Some(obj) = args.as_object_mut() {
        if let Some(raw_intent) = intent {
            let trimmed = raw_intent.trim().to_string();
            if trimmed.is_empty() {
                return Err("hopper_rename: intent must not be empty".to_string());
            }
            obj.insert("intent".into(), json!(trimmed));
        }
        if clear_repository_id == Some(true) {
            obj.insert("clear_repository_id".into(), json!(true));
        } else if let Some(rid) = repository_id
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
        {
            obj.insert("repository_id".into(), json!(rid));
        } else if wants_repo {
            obj.insert("clear_repository_id".into(), json!(true));
        }
    }
    let item = tool_data(RENAME_TOOL, b.call_tool(RENAME_TOOL, args).await?)?;
    emit_tasks_changed(&app_handle);
    Ok(item)
}

#[tauri::command]
pub async fn hopper_cancel(
    app_handle: tauri::AppHandle,
    backend: State<'_, Arc<BackendState>>,
    item_id: String,
) -> Result<HopperTaskDto, String> {
    let item = item_op_impl(&backend.current().await, CANCEL_TOOL, item_id).await?;
    emit_tasks_changed(&app_handle);
    Ok(item)
}

#[tauri::command]
pub async fn hopper_mark_done(
    app_handle: tauri::AppHandle,
    backend: State<'_, Arc<BackendState>>,
    item_id: String,
) -> Result<HopperTaskDto, String> {
    let item = item_op_impl(&backend.current().await, MARK_DONE_TOOL, item_id).await?;
    emit_tasks_changed(&app_handle);
    Ok(item)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::remote::calls::fake::FakeBackend;

    fn item(state: &str) -> serde_json::Value {
        json!({
            "item_id": "h1", "intent": "remote intent", "priority": 2, "state": state,
            "task_id": 1, "session_id": null, "agent_id": null, "remote_node": null
        })
    }

    #[tokio::test]
    async fn list_reads_the_hopper_route() {
        let b = FakeBackend::new().on_get(
            "/hopper/list",
            Ok(json!({ "v": 1, "data": [item("inbox")] })),
        );
        let rows = list_impl(&b).await.unwrap();
        assert_eq!(rows[0].intent, "remote intent");
        assert_eq!(b.calls()[0].0, "get:/hopper/list");
    }

    #[tokio::test]
    async fn mutations_go_to_the_hopper_ops_with_the_tauri_arguments() {
        let ok = |state: &str| Ok(json!({ "success": true, "data": item(state) }));
        let b = FakeBackend::new()
            .on_tool(SUBMIT_TOOL, ok("inbox"))
            .on_tool(REPRIORITIZE_TOOL, ok("inbox"))
            .on_tool(RENAME_TOOL, ok("inbox"))
            .on_tool(REOPEN_TOOL, ok("inbox"))
            .on_tool(CANCEL_TOOL, ok("cancelled"))
            .on_tool(MARK_DONE_TOOL, ok("done"));
        submit_impl(&b, "remote intent".into(), vec!["rust".into()])
            .await
            .unwrap();
        submit_with_options_impl(
            &b,
            "scoped intent".into(),
            vec![],
            Some("  chat-7  ".into()),
            Some(2),
            Some(" proj-1 ".into()),
            Some(" repo-2 ".into()),
        )
        .await
        .unwrap();
        reprioritize_impl(&b, "h1".into(), 2).await.unwrap();
        rename_impl(&b, "h1".into(), "  renamed intent  ".into())
            .await
            .unwrap();
        assert!(rename_impl(&b, "h1".into(), "   ".into()).await.is_err());
        item_op_impl(&b, REOPEN_TOOL, "h1".into()).await.unwrap();
        item_op_impl(&b, CANCEL_TOOL, "h1".into()).await.unwrap();
        let done = item_op_impl(&b, MARK_DONE_TOOL, "h1".into()).await.unwrap();
        assert_eq!(done.state, "done");
        let calls = b.calls();
        assert_eq!(
            calls[0],
            (
                format!("tool:{SUBMIT_TOOL}"),
                json!({ "intent": "remote intent", "affinity": ["rust"] })
            )
        );
        assert_eq!(
            calls[1],
            (
                format!("tool:{SUBMIT_TOOL}"),
                json!({ "intent": "scoped intent", "affinity": [], "session_id": "chat-7", "priority": 2, "project_id": "proj-1", "repository_id": "repo-2" })
            )
        );
        assert_eq!(calls[2].1, json!({ "item_id": "h1", "priority": 2 }));
        assert_eq!(
            calls[3],
            (
                format!("tool:{RENAME_TOOL}"),
                json!({ "item_id": "h1", "intent": "renamed intent" })
            )
        );
        assert_eq!(calls[4].0, format!("tool:{REOPEN_TOOL}"));
        assert_eq!(calls[5].0, format!("tool:{CANCEL_TOOL}"));
        assert_eq!(calls[6].1, json!({ "item_id": "h1" }));
        set_repository_impl(&b, "h1".into(), Some(" repo-b ".into()), false)
            .await
            .unwrap();
        set_repository_impl(&b, "h1".into(), None, true)
            .await
            .unwrap();
        let calls = b.calls();
        assert_eq!(
            calls[7],
            (
                format!("tool:{RENAME_TOOL}"),
                json!({ "item_id": "h1", "repository_id": "repo-b" })
            )
        );
        assert_eq!(
            calls[8],
            (
                format!("tool:{RENAME_TOOL}"),
                json!({ "item_id": "h1", "clear_repository_id": true })
            )
        );
    }

    #[test]
    fn module_has_no_direct_db_access() {
        let src = include_str!("hopper.rs");
        assert!(!src.contains(concat!("vox", "_db")));
        assert!(!src.contains(concat!("Sqlite", "Hopper")));
    }
}
