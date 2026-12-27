//! Chat-session routes and ops for Axis (plan 07 Task 4): the GUI's display-only transcript
//! store (`conversations` / `conversation_messages`, keyed by GUI session id). This is separate
//! from the workspace conversation `vox_chat_message` persists for model context; both writes
//! are intentional.
use std::net::SocketAddr;

use axum::extract::{ConnectInfo, Path, Query, State};
use axum::http::HeaderMap;
use axum::routing::get;
use axum::{Json, Router};
use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::Value;
use vox_orchestrator::agentos::turn_checkpoint;

use crate::gui_ops::dto::chat::{
    ChatMessageDto, ChatRewindOutcomeDto, ChatSessionDto, ChatUnrewindOutcomeDto,
};
use crate::gui_ops::{api_db, enforce_dashboard_surface, require_db};
use crate::http_gateway::GatewayState;
use crate::http_gateway::dashboard_api::enforce_dashboard_read;
use crate::params::ToolResult;
use crate::server_state::ServerState;
use crate::services::routes::{err, ok};

const REM_CHAT_DB: &str = "Verify Turso connectivity and vox-db migrations for conversations.";
const REM_CHAT_INPUT: &str = "Pass a non-empty session_id (and role for appends).";
const DEFAULT_SESSION_LIMIT: usize = 40;
const DEFAULT_MESSAGE_LIMIT: usize = 500;

#[derive(Debug, Deserialize, JsonSchema)]
pub struct ChatSessionCreateParams {
    /// Session title; defaults to "New chat".
    #[serde(default)]
    pub title: Option<String>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct ChatSessionAppendParams {
    pub session_id: String,
    /// `user`, `assistant`, ...
    pub role: String,
    pub content: String,
    /// Display metadata stored as the message's `payload_json` (a JSON object).
    #[serde(default)]
    pub metadata_json: Option<String>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct ChatSessionRenameParams {
    pub session_id: String,
    pub title: String,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct ChatSessionArchiveParams {
    pub session_id: String,
    /// `true` archives, `false` restores an archived session.
    pub archived: bool,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct ChatSessionListParams {
    #[serde(default)]
    pub limit: Option<usize>,
    #[serde(default)]
    pub include_archived: Option<bool>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct ChatSessionGetParams {
    pub session_id: String,
    #[serde(default)]
    pub limit: Option<usize>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct ChatSessionRewindParams {
    pub session_id: String,
    /// Last message to keep; everything after it leaves the history and the model context.
    pub message_id: i64,
    /// Also reverse the file changes the dropped turns made (default `true`).
    #[serde(default)]
    pub restore_files: Option<bool>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct ChatSessionUnrewindParams {
    pub session_id: String,
}

fn fail<T: serde::Serialize>(msg: impl Into<String>, remediation: &str) -> String {
    ToolResult::<T>::err_with_remediation(msg.into(), remediation).to_json()
}

/// `vox_chat_session_create`: a new GUI chat session tagged with the server's repository.
pub async fn chat_session_create(state: &ServerState, p: ChatSessionCreateParams) -> String {
    let db = match require_db(state) {
        Ok(db) => db,
        Err(e) => return fail::<ChatSessionDto>(e, REM_CHAT_DB),
    };
    let session_id = uuid::Uuid::new_v4().to_string();
    let title = p
        .title
        .filter(|t| !t.trim().is_empty())
        .unwrap_or_else(|| "New chat".to_string());
    let cwd = std::env::current_dir().unwrap_or_default();
    let repository_id = Some(vox_repository::discover_repository_or_fallback(&cwd).repository_id);
    match db
        .chat_ensure_gui_session_with_repo(&session_id, &title, repository_id.as_deref())
        .await
    {
        // SQLite `datetime('now')` format, so a fresh row sorts with DB-read rows.
        Ok(conversation_id) => ToolResult::ok(ChatSessionDto {
            session_id,
            title,
            updated_at: chrono::Utc::now().format("%Y-%m-%d %H:%M:%S").to_string(),
            message_count: 0,
            conversation_id,
            repository_id,
            parent_session_id: None,
            fork_from_message_id: None,
        })
        .to_json(),
        Err(e) => fail::<ChatSessionDto>(e.to_string(), REM_CHAT_DB),
    }
}

async fn list_sessions(
    db: &vox_db::VoxDb,
    limit: Option<usize>,
    include_archived: Option<bool>,
) -> Result<Vec<ChatSessionDto>, vox_db::StoreError> {
    let rows = db
        .chat_list_gui_sessions(
            limit.unwrap_or(DEFAULT_SESSION_LIMIT),
            include_archived.unwrap_or(false),
        )
        .await?;
    Ok(rows
        .into_iter()
        .map(
            |(conversation_id, title, session_id, updated_at, message_count, repository_id)| {
                ChatSessionDto {
                    session_id,
                    title,
                    updated_at,
                    message_count,
                    conversation_id,
                    repository_id,
                    parent_session_id: None,
                    fork_from_message_id: None,
                }
            },
        )
        .collect())
}

async fn session_messages(
    db: &vox_db::VoxDb,
    session_id: &str,
    limit: Option<usize>,
) -> Result<Vec<ChatMessageDto>, vox_db::StoreError> {
    let rows = db
        .chat_get_gui_messages(session_id, limit.unwrap_or(DEFAULT_MESSAGE_LIMIT))
        .await?;
    Ok(rows
        .into_iter()
        .map(|(id, role, content, created_at, payload)| {
            ChatMessageDto::from_row(id, role, content, created_at, payload.as_deref())
        })
        .collect())
}

/// `vox_chat_session_list`: GUI chat sessions, newest first.
pub async fn chat_session_list(state: &ServerState, p: ChatSessionListParams) -> String {
    let db = match require_db(state) {
        Ok(db) => db,
        Err(e) => return fail::<Vec<ChatSessionDto>>(e, REM_CHAT_DB),
    };
    match list_sessions(db, p.limit, p.include_archived).await {
        Ok(sessions) => ToolResult::ok(sessions).to_json(),
        Err(e) => fail::<Vec<ChatSessionDto>>(e.to_string(), REM_CHAT_DB),
    }
}

/// `vox_chat_session_get`: one GUI session's transcript, oldest first.
pub async fn chat_session_get(state: &ServerState, p: ChatSessionGetParams) -> String {
    if p.session_id.trim().is_empty() {
        return fail::<Vec<ChatMessageDto>>("session_id must not be empty", REM_CHAT_INPUT);
    }
    let db = match require_db(state) {
        Ok(db) => db,
        Err(e) => return fail::<Vec<ChatMessageDto>>(e, REM_CHAT_DB),
    };
    match session_messages(db, &p.session_id, p.limit).await {
        Ok(messages) => ToolResult::ok(messages).to_json(),
        Err(e) => fail::<Vec<ChatMessageDto>>(e.to_string(), REM_CHAT_DB),
    }
}

/// Split a file restore result into the two fields the outcome carries.
fn file_outcome<T>(result: Result<Option<T>, String>) -> (Option<T>, Option<String>) {
    match result {
        Ok(files) => (files, None),
        Err(e) => (None, Some(e)),
    }
}

/// Rewinding rewrites history and files, so only the person may ask for it.
const AGENT_REFUSED: &str = "rewinding a chat is only available to the user (GUI or CLI)";

/// `vox_chat_session_rewind`: keep messages up to `message_id`, set the rest aside, and
/// reverse the file changes their turns made. Undo with `vox_chat_session_unrewind`.
pub async fn chat_session_rewind(state: &ServerState, p: ChatSessionRewindParams) -> String {
    if crate::floor_gate::in_agent_origin() {
        return fail::<ChatRewindOutcomeDto>(AGENT_REFUSED, REM_CHAT_INPUT);
    }
    let db = match require_db(state) {
        Ok(db) => db,
        Err(e) => return fail::<ChatRewindOutcomeDto>(e, REM_CHAT_DB),
    };
    let repo = state.repository.repository_id.as_str();
    let stamp = std::time::UNIX_EPOCH
        .elapsed()
        .map_or(0, |since| since.as_nanos());
    match db
        .chat_rewind_gui_session(&p.session_id, repo, p.message_id, stamp)
        .await
    {
        Ok(Some((kept_messages, dropped_messages))) => {
            if let Err(e) = crate::chat_tools::forget_session_context(state, &p.session_id) {
                return fail::<ChatRewindOutcomeDto>(e, REM_CHAT_DB);
            }
            let (files, files_error) = if dropped_messages > 0 && p.restore_files.unwrap_or(true) {
                file_outcome(turn_checkpoint::rewind_files(
                    crate::chat_tools::checkpoint_root(state),
                    &p.session_id,
                    p.message_id,
                    stamp,
                    &|path| state.is_path_quarantined(path).is_some(),
                ))
            } else {
                (None, None)
            };
            ToolResult::ok(ChatRewindOutcomeDto {
                session_id: p.session_id,
                rewound_to_message_id: p.message_id,
                kept_messages,
                dropped_messages,
                files,
                files_error,
            })
            .to_json()
        }
        Ok(None) => fail::<ChatRewindOutcomeDto>(
            format!(
                "message {} not found in session {}",
                p.message_id, p.session_id
            ),
            "Take a message id from the session history.",
        ),
        Err(e) => fail::<ChatRewindOutcomeDto>(e.to_string(), REM_CHAT_DB),
    }
}

/// `vox_chat_session_unrewind`: undo the latest rewind, messages and files.
pub async fn chat_session_unrewind(state: &ServerState, p: ChatSessionUnrewindParams) -> String {
    if crate::floor_gate::in_agent_origin() {
        return fail::<ChatUnrewindOutcomeDto>(AGENT_REFUSED, REM_CHAT_INPUT);
    }
    let db = match require_db(state) {
        Ok(db) => db,
        Err(e) => return fail::<ChatUnrewindOutcomeDto>(e, REM_CHAT_DB),
    };
    match db.chat_unrewind_gui_session(&p.session_id).await {
        Ok(Some((stamp, restored_messages))) => {
            if let Err(e) = crate::chat_tools::forget_session_context(state, &p.session_id) {
                return fail::<ChatUnrewindOutcomeDto>(e, REM_CHAT_DB);
            }
            let (files, files_error) = file_outcome(turn_checkpoint::undo_rewind_files(
                crate::chat_tools::checkpoint_root(state),
                &p.session_id,
                stamp,
                &|path| state.is_path_quarantined(path).is_some(),
            ));
            ToolResult::ok(ChatUnrewindOutcomeDto {
                session_id: p.session_id,
                restored_messages,
                files,
                files_error,
            })
            .to_json()
        }
        Ok(None) => fail::<ChatUnrewindOutcomeDto>("no rewind to undo", REM_CHAT_INPUT),
        Err(e) => fail::<ChatUnrewindOutcomeDto>(e.to_string(), REM_CHAT_DB),
    }
}

/// `vox_chat_session_append`: one message into a GUI session (created on first use).
pub async fn chat_session_append(state: &ServerState, p: ChatSessionAppendParams) -> String {
    if p.session_id.trim().is_empty() {
        return fail::<ChatMessageDto>("session_id must not be empty", REM_CHAT_INPUT);
    }
    if p.role.trim().is_empty() {
        return fail::<ChatMessageDto>("role must not be empty", REM_CHAT_INPUT);
    }
    if let Some(m) = p.metadata_json.as_deref()
        && !serde_json::from_str::<Value>(m).is_ok_and(|v| v.is_object())
    {
        return fail::<ChatMessageDto>(
            "metadata_json must be a JSON object",
            "Send display metadata as a JSON object string, or omit it.",
        );
    }
    let db = match require_db(state) {
        Ok(db) => db,
        Err(e) => return fail::<ChatMessageDto>(e, REM_CHAT_DB),
    };
    let appended = async {
        let conv_id = db.chat_ensure_gui_session(&p.session_id, "Chat").await?;
        let id = db
            .chat_append_message(conv_id, &p.role, &p.content, p.metadata_json.as_deref())
            .await?;
        let created_at = db.chat_message_created_at(id).await?;
        Ok::<_, vox_db::StoreError>((id, created_at))
    }
    .await;
    match appended {
        Ok((id, created_at)) => ToolResult::ok(ChatMessageDto::from_row(
            id,
            p.role,
            p.content,
            created_at,
            p.metadata_json.as_deref(),
        ))
        .to_json(),
        Err(e) => fail::<ChatMessageDto>(e.to_string(), REM_CHAT_DB),
    }
}

/// `vox_chat_session_rename`
pub async fn chat_session_rename(state: &ServerState, p: ChatSessionRenameParams) -> String {
    let db = match require_db(state) {
        Ok(db) => db,
        Err(e) => return fail::<String>(e, REM_CHAT_DB),
    };
    match db.chat_find_gui_conversation_id(&p.session_id).await {
        Ok(Some(conv_id)) => match db.chat_rename_conversation(conv_id, &p.title).await {
            Ok(()) => ToolResult::ok(p.session_id).to_json(),
            Err(e) => fail::<String>(e.to_string(), REM_CHAT_DB),
        },
        Ok(None) => fail::<String>("session not found", REM_CHAT_INPUT),
        Err(e) => fail::<String>(e.to_string(), REM_CHAT_DB),
    }
}

/// `vox_chat_session_archive`: archive (`archived: true`) or restore (`false`) a session.
pub async fn chat_session_archive(state: &ServerState, p: ChatSessionArchiveParams) -> String {
    let db = match require_db(state) {
        Ok(db) => db,
        Err(e) => return fail::<String>(e, REM_CHAT_DB),
    };
    let found = if p.archived {
        db.chat_find_gui_conversation_id(&p.session_id).await
    } else {
        db.chat_find_gui_conversation_id_including_archived(&p.session_id)
            .await
    };
    let conv_id = match found {
        Ok(Some(id)) => id,
        Ok(None) => {
            return fail::<String>(
                format!("session {} not found", p.session_id),
                REM_CHAT_INPUT,
            );
        }
        Err(e) => return fail::<String>(e.to_string(), REM_CHAT_DB),
    };
    let res = if p.archived {
        db.chat_archive_conversation(conv_id).await
    } else {
        db.chat_unarchive_conversation(conv_id).await
    };
    match res {
        Ok(()) => ToolResult::ok(p.session_id).to_json(),
        Err(e) => fail::<String>(e.to_string(), REM_CHAT_DB),
    }
}

#[derive(Debug, Deserialize)]
pub struct SessionsQuery {
    pub limit: Option<usize>,
    pub include_archived: Option<bool>,
}

#[derive(Debug, Deserialize)]
pub struct MessagesQuery {
    pub limit: Option<usize>,
}

pub fn api_v2_router() -> Router<GatewayState> {
    Router::new()
        .route("/chat/sessions", get(get_chat_sessions))
        .route(
            "/chat/sessions/{session_id}/messages",
            get(get_chat_messages),
        )
}

fn guard_chat(
    gs: &GatewayState,
    peer: &SocketAddr,
    headers: &HeaderMap,
) -> Result<(), Json<Value>> {
    enforce_dashboard_read(gs, peer, headers)?;
    enforce_dashboard_surface(gs, &["chat"])
}

/// GET /api/v2/chat/sessions?limit=&include_archived=
pub async fn get_chat_sessions(
    State(gs): State<GatewayState>,
    connect: ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    Query(q): Query<SessionsQuery>,
) -> Json<Value> {
    if let Err(e) = guard_chat(&gs, &connect.0, &headers) {
        return e;
    }
    let db = match api_db(&gs) {
        Ok(db) => db,
        Err(e) => return e,
    };
    match list_sessions(&db, q.limit, q.include_archived).await {
        Ok(sessions) => ok(sessions),
        Err(e) => err("db_error", &e.to_string()),
    }
}

/// GET /api/v2/chat/sessions/{session_id}/messages?limit=
pub async fn get_chat_messages(
    State(gs): State<GatewayState>,
    connect: ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    Path(session_id): Path<String>,
    Query(q): Query<MessagesQuery>,
) -> Json<Value> {
    if let Err(e) = guard_chat(&gs, &connect.0, &headers) {
        return e;
    }
    let db = match api_db(&gs) {
        Ok(db) => db,
        Err(e) => return e,
    };
    match session_messages(&db, &session_id, q.limit).await {
        Ok(messages) => ok(messages),
        Err(e) => err("db_error", &e.to_string()),
    }
}

#[cfg(test)]
mod tests {
    use axum::extract::{Path, Query, State};
    use axum::http::HeaderMap;
    use serde_json::Value;

    use crate::gui_ops::test_support::{
        body, gateway_with_memory_db, peer, state_with_memory_db, tool_json,
    };
    use vox_orchestrator::agentos::turn_checkpoint;

    #[test]
    fn router_builds() {
        let _ = super::api_v2_router();
    }

    async fn sessions(gs: &crate::http_gateway::GatewayState, include_archived: bool) -> Value {
        let q = Query(super::SessionsQuery {
            limit: Some(200),
            include_archived: Some(include_archived),
        });
        body(super::get_chat_sessions(State(gs.clone()), peer(), HeaderMap::new(), q).await).await
    }

    fn listed(v: &Value, session_id: &str) -> bool {
        v["data"]
            .as_array()
            .expect("sessions array")
            .iter()
            .any(|s| s["session_id"] == session_id)
    }

    #[tokio::test]
    async fn session_lifecycle_round_trips_through_ops_and_routes() {
        let (gs, _db) = gateway_with_memory_db().await;
        let st = gs.server_state();

        let created = tool_json(
            &super::chat_session_create(
                st,
                super::ChatSessionCreateParams {
                    title: Some("Remote".into()),
                },
            )
            .await,
        );
        assert_eq!(created["success"], true, "{created}");
        assert!(created["data"]["repository_id"].is_string());
        let sid = created["data"]["session_id"].as_str().unwrap().to_string();

        for (role, content, meta) in [
            ("user", "hello", None),
            (
                "assistant",
                "hi there",
                Some(r#"{"model_id":"m/x","latency_ms":7}"#),
            ),
        ] {
            let out = tool_json(
                &super::chat_session_append(
                    st,
                    super::ChatSessionAppendParams {
                        session_id: sid.clone(),
                        role: role.into(),
                        content: content.into(),
                        metadata_json: meta.map(str::to_string),
                    },
                )
                .await,
            );
            assert_eq!(out["success"], true, "{out}");
            assert!(!out["data"]["created_at"].as_str().unwrap().is_empty());
        }

        assert!(listed(&sessions(&gs, false).await, &sid));

        let q = Query(super::MessagesQuery { limit: None });
        let msgs = body(
            super::get_chat_messages(
                State(gs.clone()),
                peer(),
                HeaderMap::new(),
                Path(sid.clone()),
                q,
            )
            .await,
        )
        .await;
        let msgs = msgs["data"].as_array().expect("messages array").clone();
        assert_eq!(msgs.len(), 2);
        assert_eq!(msgs[0]["content"], "hello");
        assert_eq!(msgs[1]["content"], "hi there");
        assert_eq!(msgs[1]["model_id"], "m/x");
        assert_eq!(msgs[1]["latency_ms"], 7);

        let tool = tool_json(
            &super::chat_session_list(
                st,
                super::ChatSessionListParams {
                    limit: None,
                    include_archived: None,
                },
            )
            .await,
        );
        assert!(listed(&tool, &sid), "{tool}");
        let tool = tool_json(
            &super::chat_session_get(
                st,
                super::ChatSessionGetParams {
                    session_id: sid.clone(),
                    limit: None,
                },
            )
            .await,
        );
        assert_eq!(tool["data"].as_array().map(Vec::as_slice), Some(&msgs[..]));

        let renamed = tool_json(
            &super::chat_session_rename(
                st,
                super::ChatSessionRenameParams {
                    session_id: sid.clone(),
                    title: "Renamed".into(),
                },
            )
            .await,
        );
        assert_eq!(renamed["success"], true, "{renamed}");
        let all = sessions(&gs, false).await;
        let row = all["data"]
            .as_array()
            .unwrap()
            .iter()
            .find(|s| s["session_id"] == sid.as_str())
            .unwrap()
            .clone();
        assert_eq!(row["title"], "Renamed");

        let archive = |archived| super::ChatSessionArchiveParams {
            session_id: sid.clone(),
            archived,
        };
        assert_eq!(
            tool_json(&super::chat_session_archive(st, archive(true)).await)["success"],
            true
        );
        assert!(!listed(&sessions(&gs, false).await, &sid));
        assert!(listed(&sessions(&gs, true).await, &sid));
        assert_eq!(
            tool_json(&super::chat_session_archive(st, archive(false)).await)["success"],
            true
        );
        assert!(listed(&sessions(&gs, false).await, &sid));
    }

    #[tokio::test]
    async fn rewind_removes_later_turns_from_history_and_model_context() {
        // A temporary repository, never the checkout the tests run in.
        let repo_dir = tempfile::tempdir().unwrap();
        for args in [
            &["init", "-q"][..],
            &["config", "user.name", "Vox Test"],
            &["config", "user.email", "test@example.invalid"],
        ] {
            let git = std::process::Command::new("git")
                .current_dir(repo_dir.path())
                .args(args)
                .status()
                .unwrap();
            assert!(git.success());
        }
        let file = repo_dir.path().join("f.txt");
        let (mut state, db) = state_with_memory_db().await;
        state.workspace_root = Some(repo_dir.path().to_path_buf());
        let gs = crate::http_gateway::GatewayState::for_test_with_state(
            state,
            std::collections::HashSet::new(),
        )
        .await;
        let st = gs.server_state();
        let sid = "rewind-me";
        let repo = st.repository.repository_id.clone();
        // Two turns, each in the display transcript and the model's workspace transcript.
        let mut ids = Vec::new();
        for turn in ["one", "two"] {
            let append = |role: &str| super::ChatSessionAppendParams {
                session_id: sid.into(),
                role: role.into(),
                content: turn.into(),
                metadata_json: None,
            };
            tool_json(&super::chat_session_append(st, append("user")).await);
            // The turn's tool call, checkpointed the way the agent loop does it.
            let (segment, _) =
                crate::chat_tools::begin_turn_checkpoint(st, Some(sid), "vox_write_file")
                    .await
                    .expect("checkpoint");
            std::fs::write(&file, format!("{turn}\n")).unwrap();
            turn_checkpoint::finish(repo_dir.path(), sid, segment).unwrap();
            let conv = db
                .chat_ensure_workspace_conversation(&repo, sid, None, "mcp")
                .await
                .unwrap();
            db.chat_append_workspace_message(conv, turn, "user", turn, None, None, None, None)
                .await
                .unwrap();
            let reply = tool_json(&super::chat_session_append(st, append("assistant")).await);
            ids.push(reply["data"]["id"].as_i64().unwrap());
        }
        async fn history(st: &crate::server_state::ServerState) -> Vec<String> {
            let p = super::ChatSessionGetParams {
                session_id: "rewind-me".into(),
                limit: None,
            };
            tool_json(&super::chat_session_get(st, p).await)["data"]
                .as_array()
                .unwrap()
                .iter()
                .map(|m| m["content"].as_str().unwrap().to_string())
                .collect()
        }
        async fn context(st: &crate::server_state::ServerState) -> String {
            let p = crate::chat_tools::ChatHistoryParams {
                session_id: "rewind-me".into(),
                trace_id: None,
            };
            crate::chat_tools::chat_history(st, p).await
        }
        assert!(context(st).await.contains("two"));

        let params = |message_id| super::ChatSessionRewindParams {
            session_id: sid.into(),
            message_id,
            restore_files: None,
        };
        let refused =
            crate::floor_gate::with_agent_origin(super::chat_session_rewind(st, params(ids[0])))
                .await;
        assert_eq!(tool_json(&refused)["success"], false, "{refused}");
        let out = tool_json(&super::chat_session_rewind(st, params(ids[0])).await);
        assert_eq!(out["data"]["dropped_messages"], 2, "{out}");
        assert_eq!(out["data"]["files"]["restored"][0], "f.txt", "{out}");
        assert_eq!(std::fs::read_to_string(&file).unwrap(), "one\n");

        assert!(history(st).await.iter().all(|c| c == "one"));
        let context = context(st).await;
        assert!(
            context.contains("one") && !context.contains("two"),
            "{context}"
        );

        let p = super::ChatSessionUnrewindParams {
            session_id: sid.into(),
        };
        let undone = tool_json(&super::chat_session_unrewind(st, p).await);
        assert_eq!(undone["data"]["restored_messages"], 2, "{undone}");
        assert_eq!(history(st).await.len(), 4);
        assert_eq!(std::fs::read_to_string(&file).unwrap(), "two\n");

        // Moved, not deleted.
        let hits = db.connection().query(
            "SELECT COUNT(*) FROM conversation_messages WHERE content_text = 'two'",
            (),
        );
        let n: i64 = hits
            .await
            .unwrap()
            .next()
            .await
            .unwrap()
            .unwrap()
            .get(0)
            .unwrap();
        assert_eq!(n, 3);

        let bad = tool_json(&super::chat_session_rewind(st, params(999_999)).await);
        assert_eq!(bad["success"], false, "{bad}");
    }

    #[tokio::test]
    async fn append_rejects_blank_ids_and_non_object_metadata() {
        let (gs, _db) = gateway_with_memory_db().await;
        let st = gs.server_state();
        let append =
            |session_id: &str, role: &str, meta: Option<&str>| super::ChatSessionAppendParams {
                session_id: session_id.into(),
                role: role.into(),
                content: "x".into(),
                metadata_json: meta.map(str::to_string),
            };
        for (p, needle) in [
            (append("  ", "user", None), "session_id"),
            (append("s", " ", None), "role"),
            (append("s", "user", Some("[1]")), "metadata_json"),
            (append("s", "user", Some("nope")), "metadata_json"),
        ] {
            let out = tool_json(&super::chat_session_append(st, p).await);
            assert_eq!(out["success"], false, "{out}");
            assert!(out["error"].as_str().unwrap().contains(needle), "{out}");
        }
    }

    #[tokio::test]
    async fn rename_and_archive_report_unknown_sessions() {
        let (gs, _db) = gateway_with_memory_db().await;
        let st = gs.server_state();
        let out = tool_json(
            &super::chat_session_rename(
                st,
                super::ChatSessionRenameParams {
                    session_id: "missing".into(),
                    title: "t".into(),
                },
            )
            .await,
        );
        assert_eq!(out["success"], false);
        let out = tool_json(
            &super::chat_session_archive(
                st,
                super::ChatSessionArchiveParams {
                    session_id: "missing".into(),
                    archived: false,
                },
            )
            .await,
        );
        assert_eq!(out["success"], false);
    }

    #[tokio::test]
    async fn chat_routes_report_missing_db_and_are_profile_gated() {
        let gs = crate::http_gateway::GatewayState::for_test().await;
        assert_eq!(
            sessions(&gs, false).await["error"]["code"],
            "db_unavailable"
        );

        let named = crate::server_state::ServerState::new_test()
            .await
            .with_profile(
                crate::profiles::ActiveProfile::resolve(&["mesh"]).expect("mesh profile"),
            );
        let gs = crate::http_gateway::GatewayState::for_test_with_state(
            named,
            std::collections::HashSet::new(),
        )
        .await;
        assert_eq!(
            sessions(&gs, false).await["error"]["code"],
            "tool_not_in_profile"
        );
    }
}
