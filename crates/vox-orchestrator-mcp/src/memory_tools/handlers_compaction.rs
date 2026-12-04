use crate::params::ToolResult;
use crate::server_state::ServerState;

const REM_BUDGET_LOCK: &str = "Retry; persistent poisoned-lock errors usually need an MCP restart.";
const REM_CTX_LOCK: &str = "Retry; poisoned orchestrator locks usually clear after MCP restart.";

/// Parameters for `vox_context_fetch` to recover uncompacted content from CAS or turn archives.
#[derive(Debug, serde::Deserialize, schemars::JsonSchema)]
pub struct ContextFetchParams {
    /// Full 64-hex or 16-hex prefix BLAKE3 digest from a compaction/masking receipt.
    #[serde(default)]
    pub digest: Option<String>,
    /// Turn or transcript message ID to retrieve raw original bytes for.
    #[serde(default)]
    pub turn_id: Option<String>,
    /// Session ID for `turn_id` lookup (defaults to `"default"`).
    #[serde(default)]
    pub session_id: Option<String>,
}

fn read_context_store_value(state: &ServerState, key: &str) -> Result<Option<String>, String> {
    let ctx_handle = state.orchestrator.context_handle();
    let guard = crate::sync_poison::poison_rw_read(ctx_handle.read(), "orchestrator context")
        .map_err(|e| e.to_string())?;
    Ok(guard.get(key))
}

fn read_context_cas_by_digest(state: &ServerState, digest: &str) -> Result<Option<String>, String> {
    let ctx_handle = state.orchestrator.context_handle();
    let guard = crate::sync_poison::poison_rw_read(ctx_handle.read(), "orchestrator context")
        .map_err(|e| e.to_string())?;
    let exact_key = format!("context_cas:{digest}");
    if let Some(val) = guard.get(&exact_key) {
        return Ok(Some(val));
    }
    let mut keys = guard.list_keys(&exact_key);
    keys.sort();
    for key in keys {
        if let Some(val) = guard.get(&key) {
            return Ok(Some(val));
        }
    }
    Ok(None)
}

fn format_turn_payload(source: &str, turn_id: &str, raw: String) -> String {
    if let Ok(val) = serde_json::from_str::<serde_json::Value>(&raw)
        && let Some(obj) = val.as_object()
        && let Some(content) = obj.get("content").and_then(|v| v.as_str())
    {
        let role = obj.get("role").and_then(|v| v.as_str()).map(str::to_string);
        let digest = obj
            .get("digest")
            .and_then(|v| v.as_str())
            .filter(|s| !s.is_empty())
            .map(str::to_string)
            .unwrap_or_else(|| vox_orchestrator::compute_context_blake3(content).0);
        return ToolResult::ok(serde_json::json!({
            "found": true,
            "source": source,
            "digest": digest,
            "turn_id": turn_id,
            "role": role,
            "content": content,
            "byte_len": content.len(),
        }))
        .to_json();
    }
    let (full_hex, _) = vox_orchestrator::compute_context_blake3(&raw);
    ToolResult::ok(serde_json::json!({
        "found": true,
        "source": source,
        "digest": full_hex,
        "turn_id": turn_id,
        "role": serde_json::Value::Null,
        "content": raw,
        "byte_len": raw.len(),
    }))
    .to_json()
}

/// Recover the original uncompacted content of a masked tool observation or compacted turn.
pub async fn context_fetch(state: &ServerState, params: ContextFetchParams) -> String {
    let digest = params
        .digest
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty());
    let turn_id = params
        .turn_id
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty());
    if digest.is_none() && turn_id.is_none() {
        return ToolResult::<serde_json::Value>::err("Specify either `digest` or `turn_id`")
            .to_json();
    }
    let (session_id, _) =
        crate::session_identity::normalize_chat_session_id(params.session_id.as_deref());

    if let Some(digest) = digest {
        match read_context_cas_by_digest(state, digest) {
            Ok(Some(content)) => {
                let (full_hex, _) = vox_orchestrator::compute_context_blake3(&content);
                return ToolResult::ok(serde_json::json!({
                    "found": true,
                    "source": "context_store",
                    "digest": full_hex,
                    "turn_id": serde_json::Value::Null,
                    "role": serde_json::Value::Null,
                    "content": content,
                    "byte_len": content.len(),
                }))
                .to_json();
            }
            Ok(None) => {}
            Err(e) => {
                return ToolResult::<serde_json::Value>::err_with_remediation(e, REM_CTX_LOCK)
                    .to_json();
            }
        }

        if let Some(db) = &state.db {
            match db.list_names_in_namespace("context_cas_blake3").await {
                Ok(entries) => {
                    if let Some((_, obj_hash)) = entries
                        .into_iter()
                        .find(|(name, _)| name == digest || name.starts_with(digest))
                    {
                        match db.get(&obj_hash).await {
                            Ok(bytes) => {
                                let content = String::from_utf8_lossy(&bytes).into_owned();
                                let (full_hex, _) =
                                    vox_orchestrator::compute_context_blake3(&content);
                                return ToolResult::ok(serde_json::json!({
                                    "found": true,
                                    "source": "vox_db_cas",
                                    "digest": full_hex,
                                    "turn_id": serde_json::Value::Null,
                                    "role": serde_json::Value::Null,
                                    "content": content,
                                    "byte_len": content.len(),
                                }))
                                .to_json();
                            }
                            Err(e) => tracing::debug!(
                                error = %e,
                                digest = %digest,
                                "context_fetch: vox_db_cas blob read failed"
                            ),
                        }
                    }
                }
                Err(e) => tracing::debug!(
                    error = %e,
                    digest = %digest,
                    "context_fetch: vox_db_cas namespace list failed"
                ),
            }
        }
    }

    if let Some(turn_id) = turn_id {
        let turn_key = format!("context_turn:{session_id}:{turn_id}");
        match read_context_store_value(state, &turn_key) {
            Ok(Some(raw)) => return format_turn_payload("context_store", turn_id, raw),
            Ok(None) => {}
            Err(e) => {
                return ToolResult::<serde_json::Value>::err_with_remediation(e, REM_CTX_LOCK)
                    .to_json();
            }
        }

        for history_key in [
            format!("chat_raw_history:{session_id}"),
            format!("chat_history:{session_id}"),
        ] {
            let raw_opt = match read_context_store_value(state, &history_key) {
                Ok(v) => v,
                Err(e) => {
                    return ToolResult::<serde_json::Value>::err_with_remediation(e, REM_CTX_LOCK)
                        .to_json();
                }
            };
            if let Some(raw) = raw_opt
                && let Ok(items) = serde_json::from_str::<Vec<serde_json::Value>>(&raw)
                && let Some(item) = items
                    .into_iter()
                    .find(|v| v.get("id").and_then(|id| id.as_str()) == Some(turn_id))
            {
                let content = item
                    .get("content")
                    .and_then(|v| v.as_str())
                    .unwrap_or_default()
                    .to_string();
                let role = item
                    .get("role")
                    .and_then(|v| v.as_str())
                    .map(str::to_string);
                let (full_hex, _) = vox_orchestrator::compute_context_blake3(&content);
                return ToolResult::ok(serde_json::json!({
                    "found": true,
                    "source": "context_store",
                    "digest": full_hex,
                    "turn_id": turn_id,
                    "role": role,
                    "content": content,
                    "byte_len": content.len(),
                }))
                .to_json();
            }
        }

        if let Some(db) = &state.db {
            let ns = format!("context_turn:{session_id}");
            match db.list_names_in_namespace(&ns).await {
                Ok(entries) => {
                    if let Some((_, obj_hash)) =
                        entries.into_iter().find(|(name, _)| name == turn_id)
                        && let Ok(bytes) = db.get(&obj_hash).await
                    {
                        let raw = String::from_utf8_lossy(&bytes).into_owned();
                        return format_turn_payload("vox_db_cas", turn_id, raw);
                    }
                }
                Err(e) => tracing::debug!(
                    error = %e,
                    session_id = %session_id,
                    turn_id = %turn_id,
                    "context_fetch: context_turn namespace list failed"
                ),
            }

            match db
                .chat_load_workspace_transcript_turns(
                    state.repository.repository_id.as_str(),
                    session_id.as_str(),
                    10_000,
                )
                .await
            {
                Ok(rows) => {
                    if let Some(row) = rows.into_iter().find(|r| r.external_turn_id == turn_id) {
                        let (full_hex, _) =
                            vox_orchestrator::compute_context_blake3(&row.content_text);
                        return ToolResult::ok(serde_json::json!({
                            "found": true,
                            "source": "vox_db_transcript",
                            "digest": full_hex,
                            "turn_id": turn_id,
                            "role": row.role,
                            "content": row.content_text,
                            "byte_len": row.content_text.len(),
                        }))
                        .to_json();
                    }
                }
                Err(e) => tracing::debug!(
                    error = %e,
                    session_id = %session_id,
                    turn_id = %turn_id,
                    "context_fetch: transcript turn lookup failed"
                ),
            }
        }
    }

    ToolResult::ok(serde_json::json!({
        "found": false,
        "digest": params.digest,
        "turn_id": params.turn_id,
        "session_id": session_id,
    }))
    .to_json()
}

/// Get current context window usage and compaction recommendation (async).
pub async fn compaction_status(
    state: &ServerState,
    params: crate::mcp_context::ContextBudgetParams,
) -> String {
    let orch = &state.orchestrator;
    let id = vox_orchestrator::AgentId(params.agent_id);
    let handle = orch.budget_handle();
    let budget_lock = match crate::sync_poison::poison_rw_read(handle.read(), "agent budget") {
        Ok(g) => g,
        Err(e) => {
            return ToolResult::<String>::err_with_remediation(e.to_string(), REM_BUDGET_LOCK)
                .to_json();
        }
    };
    if let Some(budget) = budget_lock.check_budget(id) {
        let engine = vox_orchestrator::ContextCompactor::default();
        let should = engine.should_compact(budget.tokens_used);
        ToolResult::ok(format!(
            "Agent {}: {}/{} tokens used. Compaction recommended: {}. Strategy: {}",
            params.agent_id,
            budget.tokens_used,
            budget.model_max_tokens,
            should,
            vox_orchestrator::CompactionStrategy::default()
        ))
        .to_json()
    } else {
        ToolResult::ok(format!(
            "Agent {}: no budget tracked. Compaction engine ready with {}k token limit.",
            params.agent_id,
            vox_orchestrator::CompactionConfig::default().max_context_tokens / 1000
        ))
        .to_json()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use vox_orchestrator::AgentId;

    #[tokio::test]
    async fn context_fetch_requires_digest_or_turn_id() {
        let state = ServerState::new_test().await;
        let out = context_fetch(
            &state,
            ContextFetchParams {
                digest: Some("   ".to_string()),
                turn_id: None,
                session_id: None,
            },
        )
        .await;
        let parsed: serde_json::Value = serde_json::from_str(&out).expect("valid json");
        assert_eq!(parsed["success"], false);
        assert_eq!(parsed["error"], "Specify either `digest` or `turn_id`");
    }

    #[tokio::test]
    async fn context_fetch_resolves_digest_from_context_cas() {
        let state = ServerState::new_test().await;
        let payload = "full tool output payload for cas recovery";
        let (full_hex, short_hex) = vox_orchestrator::compute_context_blake3(payload);
        state
            .orchestrator
            .context_handle()
            .read()
            .expect("context lock")
            .set(AgentId(0), format!("context_cas:{full_hex}"), payload, 0);

        let out_full = context_fetch(
            &state,
            ContextFetchParams {
                digest: Some(full_hex.clone()),
                turn_id: None,
                session_id: None,
            },
        )
        .await;
        let parsed_full: serde_json::Value = serde_json::from_str(&out_full).expect("valid json");
        assert_eq!(parsed_full["success"], true);
        assert_eq!(parsed_full["data"]["found"], true);
        assert_eq!(parsed_full["data"]["source"], "context_store");
        assert_eq!(parsed_full["data"]["digest"], full_hex);
        assert_eq!(parsed_full["data"]["content"], payload);
        assert_eq!(parsed_full["data"]["byte_len"], payload.len());

        let out_short = context_fetch(
            &state,
            ContextFetchParams {
                digest: Some(short_hex),
                turn_id: None,
                session_id: None,
            },
        )
        .await;
        let parsed_short: serde_json::Value = serde_json::from_str(&out_short).expect("valid json");
        assert_eq!(parsed_short["success"], true);
        assert_eq!(parsed_short["data"]["found"], true);
        assert_eq!(parsed_short["data"]["digest"], full_hex);
        assert_eq!(parsed_short["data"]["content"], payload);
    }

    #[tokio::test]
    async fn context_fetch_resolves_turn_id_from_context_turn_and_raw_history() {
        let state = ServerState::new_test().await;
        let turn_content = "original uncompacted turn payload";
        let (expected_digest, _) = vox_orchestrator::compute_context_blake3(turn_content);
        {
            let handle = state.orchestrator.context_handle();
            let ctx = handle.read().expect("context lock");
            ctx.set(
                AgentId(0),
                "context_turn:sess-alpha:turn-1",
                serde_json::json!({
                    "digest": expected_digest,
                    "role": "tool",
                    "content": turn_content,
                })
                .to_string(),
                0,
            );
            ctx.set(
                AgentId(0),
                "chat_raw_history:sess-beta",
                serde_json::json!([
                    {
                        "id": "turn-2",
                        "role": "assistant",
                        "content": "raw history turn body"
                    }
                ])
                .to_string(),
                0,
            );
        }

        let out_turn = context_fetch(
            &state,
            ContextFetchParams {
                digest: None,
                turn_id: Some("turn-1".to_string()),
                session_id: Some("sess-alpha".to_string()),
            },
        )
        .await;
        let parsed_turn: serde_json::Value = serde_json::from_str(&out_turn).expect("valid json");
        assert_eq!(parsed_turn["success"], true);
        assert_eq!(parsed_turn["data"]["found"], true);
        assert_eq!(parsed_turn["data"]["source"], "context_store");
        assert_eq!(parsed_turn["data"]["turn_id"], "turn-1");
        assert_eq!(parsed_turn["data"]["role"], "tool");
        assert_eq!(parsed_turn["data"]["digest"], expected_digest);
        assert_eq!(parsed_turn["data"]["content"], turn_content);

        let out_hist = context_fetch(
            &state,
            ContextFetchParams {
                digest: None,
                turn_id: Some("turn-2".to_string()),
                session_id: Some("sess-beta".to_string()),
            },
        )
        .await;
        let parsed_hist: serde_json::Value = serde_json::from_str(&out_hist).expect("valid json");
        assert_eq!(parsed_hist["success"], true);
        assert_eq!(parsed_hist["data"]["found"], true);
        assert_eq!(parsed_hist["data"]["source"], "context_store");
        assert_eq!(parsed_hist["data"]["turn_id"], "turn-2");
        assert_eq!(parsed_hist["data"]["role"], "assistant");
        assert_eq!(parsed_hist["data"]["content"], "raw history turn body");

        let out_missing = context_fetch(
            &state,
            ContextFetchParams {
                digest: None,
                turn_id: Some("turn-missing".to_string()),
                session_id: None,
            },
        )
        .await;
        let parsed_missing: serde_json::Value =
            serde_json::from_str(&out_missing).expect("valid json");
        assert_eq!(parsed_missing["success"], true);
        assert_eq!(parsed_missing["data"]["found"], false);
        assert_eq!(parsed_missing["data"]["session_id"], "default");
    }
}
