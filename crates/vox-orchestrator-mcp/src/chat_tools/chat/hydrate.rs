use super::super::now_ts;
use super::super::params::ChatTranscriptEntry;
use crate::server_state::ServerState;

pub(crate) fn workspace_turn_to_chat_entry(
    row: vox_db::WorkspaceTranscriptTurnRow,
) -> ChatTranscriptEntry {
    let context_files: Vec<String> =
        serde_json::from_str(&row.context_files_json).unwrap_or_default();
    let timestamp = if row.created_unix > 0 {
        row.created_unix
    } else {
        now_ts()
    };
    let id = if !row.external_turn_id.is_empty() {
        row.external_turn_id
    } else {
        format!("row-{timestamp}")
    };
    ChatTranscriptEntry {
        id,
        role: row.role,
        content: row.content_text,
        timestamp,
        context_files,
        model_used: row.model_used,
        tokens: row.token_count.map(|t| t as u64),
        thought_signature: None,
        edited_at: None,
    }
}

/// Resolve the canonical transcript isolation scope ID:
/// trimmed non-empty `explicit_project_id` -> `active_effective_repo(state).project_id`
/// -> `active_effective_repo(state).repository_id`.
#[must_use]
pub(crate) fn transcript_scope_id(
    state: &ServerState,
    explicit_project_id: Option<&str>,
) -> String {
    if let Some(pid) = explicit_project_id.map(str::trim).filter(|s| !s.is_empty()) {
        return pid.to_owned();
    }
    let eff_repo = crate::effective_repo::active_effective_repo(state);
    if let Some(pid) = eff_repo
        .project_id
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        return pid.to_owned();
    }
    eff_repo.repository_id
}

/// Canonical RAM context key for a scoped chat transcript.
#[must_use]
pub(crate) fn scoped_chat_history_key(scope_id: &str, session_id: &str) -> String {
    format!("chat_history:{scope_id}:{session_id}")
}

/// Canonical RAM context key for a scoped raw (pre-compaction) chat transcript.
#[must_use]
pub(crate) fn scoped_chat_raw_history_key(scope_id: &str, session_id: &str) -> String {
    format!("chat_raw_history:{scope_id}:{session_id}")
}

/// Read session transcript from orchestrator RAM (preferring `history_key` and falling back
/// to legacy unscoped `chat_history:{session_id}` ONLY when `transcript_scope_id` matches
/// `state.repository.repository_id`), or hydrate from structured conversation rows scoped to
/// `transcript_scope_id` (falling back to `state.repository.repository_id` only when empty).
pub(crate) async fn context_history_or_hydrate_scoped(
    state: &ServerState,
    history_key: &str,
    session_id: &str,
    transcript_scope_id: &str,
) -> Vec<ChatTranscriptEntry> {
    let scope = if transcript_scope_id.trim().is_empty() {
        state.repository.repository_id.as_str()
    } else {
        transcript_scope_id.trim()
    };
    let allow_legacy_fallback = scope == state.repository.repository_id.as_str();
    let legacy_key = format!("chat_history:{session_id}");
    let ctx_handle = state.orchestrator.context_handle();
    let mut history: Vec<ChatTranscriptEntry> =
        match crate::sync_poison::poison_rw_read(ctx_handle.read(), "orchestrator context") {
            Ok(guard) => guard
                .get(history_key)
                .or_else(|| {
                    if allow_legacy_fallback && history_key != legacy_key {
                        guard.get(&legacy_key)
                    } else {
                        None
                    }
                })
                .and_then(|s: String| serde_json::from_str(&s).ok())
                .unwrap_or_default(),
            Err(e) => {
                tracing::warn!(error = %e, "chat transcript: context read poisoned");
                Vec::new()
            }
        };

    if history.is_empty()
        && let Some(db) = &state.db
    {
        let rows_opt = match db
            .chat_load_workspace_transcript_turns(scope, session_id, 100)
            .await
        {
            Ok(rows) if !rows.is_empty() => Some(rows),
            Ok(_) => None,
            Err(e) => {
                tracing::debug!(
                    target: "vox_mcp::transcript_hydrate",
                    error = %e,
                    "structured transcript hydrate skipped"
                );
                None
            }
        };
        if let Some(rows) = rows_opt {
            history = rows.into_iter().map(workspace_turn_to_chat_entry).collect();
            tracing::info!(
                target: "vox_mcp::transcript_hydrate",
                session = %session_id,
                scope = %scope,
                count = history.len(),
                "hydrated chat history from structured conversation store"
            );
        }
    }

    history
}

/// Read session transcript from orchestrator RAM, or hydrate from structured conversation rows when empty.
pub(crate) async fn context_history_or_hydrate(
    state: &ServerState,
    history_key: &str,
    session_id: &str,
) -> Vec<ChatTranscriptEntry> {
    let scope_id = transcript_scope_id(state, None);
    context_history_or_hydrate_scoped(state, history_key, session_id, scope_id.as_str()).await
}

/// Load persisted per-turn metadata (`context_envelope_receipt`, events, cost/tokens/latency)
/// from `ContextStore`, falling back to `VoxDb` `user_preferences` across restarts.
pub(crate) async fn load_turn_meta_for_message(
    state: &ServerState,
    scope_id: &str,
    session_id: &str,
    message_id: &str,
) -> Option<serde_json::Value> {
    let scope = scope_id.trim();
    let sid = session_id.trim();
    let mid = message_id.trim();
    if scope.is_empty() || sid.is_empty() || mid.is_empty() {
        return None;
    }
    let ctx_key = format!("context_envelope_receipt:{scope}:{sid}:{mid}");
    let ctx_handle = state.orchestrator.context_handle();
    if let Ok(guard) = crate::sync_poison::poison_rw_read(ctx_handle.read(), "orchestrator context")
        && let Some(raw) = guard.get(&ctx_key)
        && !raw.trim().is_empty()
        && let Ok(val) = serde_json::from_str::<serde_json::Value>(&raw)
    {
        return Some(val);
    }
    if let Some(db) = &state.db {
        let pref_key = format!("chat.turn_meta.{scope}.{sid}.{mid}");
        match db.get_user_preference("local_user", &pref_key).await {
            Ok(Some(raw)) if !raw.trim().is_empty() => {
                if let Ok(val) = serde_json::from_str::<serde_json::Value>(&raw) {
                    return Some(val);
                }
            }
            Ok(_) => {}
            Err(e) => {
                tracing::warn!(
                    error = %e,
                    key = %pref_key,
                    "load_turn_meta_for_message: failed to read turn_meta from db"
                );
            }
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mk_entry(id: &str, content: &str, ts: u64) -> ChatTranscriptEntry {
        ChatTranscriptEntry {
            id: id.to_string(),
            role: "user".to_string(),
            content: content.to_string(),
            timestamp: ts,
            context_files: vec![],
            model_used: None,
            tokens: None,
            thought_signature: None,
            edited_at: None,
        }
    }

    #[tokio::test]
    async fn scoped_hydrate_allows_legacy_only_for_server_repo() {
        let state = ServerState::new_test().await;
        let server_repo_id = state.repository.repository_id.clone();
        let legacy_entry = vec![mk_entry("legacy-1", "legacy turn", 1)];
        let scoped_entry = vec![mk_entry("scoped-1", "scoped turn", 2)];
        let server_key = scoped_chat_history_key(&server_repo_id, "s1");
        {
            let ctx_handle = state.orchestrator.context_handle();
            let ctx = ctx_handle.write().expect("context write");
            ctx.set(
                vox_orchestrator::AgentId(0),
                "chat_history:s1",
                &serde_json::to_string(&legacy_entry).unwrap(),
                0,
            );
        }
        let fallback =
            context_history_or_hydrate_scoped(&state, &server_key, "s1", &server_repo_id).await;
        assert_eq!(fallback.len(), 1);
        assert_eq!(fallback[0].id, "legacy-1");

        {
            let ctx_handle = state.orchestrator.context_handle();
            let ctx = ctx_handle.write().expect("context write");
            ctx.set(
                vox_orchestrator::AgentId(0),
                &server_key,
                &serde_json::to_string(&scoped_entry).unwrap(),
                0,
            );
        }
        let scoped =
            context_history_or_hydrate_scoped(&state, &server_key, "s1", &server_repo_id).await;
        assert_eq!(scoped.len(), 1);
        assert_eq!(scoped[0].id, "scoped-1");
    }

    #[tokio::test]
    async fn different_project_scope_does_not_bleed_legacy_unscoped_default() {
        let state = ServerState::new_test().await;
        let legacy_entry = vec![mk_entry("legacy-default", "server default secret", 1)];
        {
            let ctx_handle = state.orchestrator.context_handle();
            let ctx = ctx_handle.write().expect("context write");
            ctx.set(
                vox_orchestrator::AgentId(0),
                "chat_history:default",
                &serde_json::to_string(&legacy_entry).unwrap(),
                0,
            );
        }
        let proj_b_key = scoped_chat_history_key("proj-b", "default");
        let isolated =
            context_history_or_hydrate_scoped(&state, &proj_b_key, "default", "proj-b").await;
        assert!(
            isolated.is_empty(),
            "F07: proj-b must not read legacy unscoped chat_history:default, got: {isolated:?}"
        );
    }

    #[tokio::test]
    async fn transcript_scope_id_precedence() {
        let state = ServerState::new_test().await;
        assert_eq!(
            transcript_scope_id(&state, Some("  explicit-proj  ")),
            "explicit-proj"
        );
        assert_eq!(
            transcript_scope_id(&state, Some("   ")),
            state.repository.repository_id
        );
        assert_eq!(
            transcript_scope_id(&state, None),
            state.repository.repository_id
        );
    }
}
