use super::super::now_ts;
use super::super::params::{ChatHistoryParams, ChatMessageParams, ChatTranscriptEntry};
use super::hydrate::context_history_or_hydrate;
use crate::params::ToolResult;
use crate::server_state::ServerState;
use crate::session_identity::normalize_chat_session_id;
use vox_orchestrator::compaction::{
    CompactionDirection, CompactionEngine, ContextCompactor, SignaturePreservingTurn,
};

fn persist_history_to_context(
    state: &ServerState,
    history_key: &str,
    history: &[ChatTranscriptEntry],
) -> Result<(), String> {
    let history_json = serde_json::to_string(history).map_err(|e| e.to_string())?;
    let ctx_handle = state.orchestrator.context_handle();
    let ctx = crate::sync_poison::poison_rw_write(ctx_handle.write(), "orchestrator context")
        .map_err(|e| e.to_string())?;
    ctx.set(vox_orchestrator::AgentId(0), history_key, &history_json, 0);
    Ok(())
}

/// Drop the cached model context for a session, so the next turn rehydrates from the DB.
pub(crate) fn forget_session_context(state: &ServerState, session_id: &str) -> Result<(), String> {
    let (session_id, _) = normalize_chat_session_id(Some(session_id));
    persist_history_to_context(state, &format!("chat_history:{session_id}"), &[])
}

/// Resolve a transcript message index by exact `id`, stripped `:user`/`:asst` suffix, or 1-based GUI numeric row ID (`T3-GUI-PIPELINE-01`).
fn find_transcript_message_index(
    history: &[ChatTranscriptEntry],
    target_id: &str,
) -> Option<usize> {
    let trimmed = target_id.trim();
    if let Some(idx) = history.iter().position(|e| e.id == trimmed) {
        return Some(idx);
    }
    let base_id = trimmed.split(':').next().unwrap_or(trimmed).trim();
    if !base_id.is_empty() {
        if let Some(idx) = history.iter().position(|e| e.id == base_id) {
            return Some(idx);
        }
        if let Ok(one_based) = base_id.parse::<usize>()
            && let Some(zero_based) = one_based.checked_sub(1)
            && zero_based < history.len()
        {
            return Some(zero_based);
        }
    }
    None
}

/// Return the full chat history for a session.
///
/// Pass `params.session_id` to retrieve the isolated transcript for a specific session.
/// Empty / omitted id normalizes to `"default"`, matching `chat_message`.
pub async fn chat_history(state: &ServerState, params: ChatHistoryParams) -> String {
    let (session_id, _) = normalize_chat_session_id(Some(params.session_id.as_str()));
    if let Some(tid) = params.trace_id.as_deref().filter(|s| !s.trim().is_empty()) {
        tracing::debug!(target: "vox_mcp::chat_history", trace_id = %tid, session = %session_id, "chat_history request");
    }
    let history_key = format!("chat_history:{session_id}");
    let history: Vec<ChatTranscriptEntry> =
        context_history_or_hydrate(state, history_key.as_str(), session_id.as_str()).await;
    ToolResult::ok(history).to_json()
}

/// Partial directional session compaction (`T3-HIST-BATTERY-02` — `up_to` / `from` with `thoughtSignature` preservation).
pub async fn chat_compact_up_to(state: &ServerState, args: serde_json::Value) -> String {
    let raw_session_id = args
        .get("session_id")
        .and_then(|v| v.as_str())
        .unwrap_or("default");
    let (session_id, _) = normalize_chat_session_id(Some(raw_session_id));
    let history_key = format!("chat_history:{session_id}");
    let history: Vec<ChatTranscriptEntry> =
        context_history_or_hydrate(state, history_key.as_str(), session_id.as_str()).await;
    if history.is_empty() {
        return ToolResult::ok(serde_json::json!({
            "session_id": session_id,
            "history": history,
            "compact_message_index": 0,
            "preserved_thought_signatures": Vec::<String>::new(),
        }))
        .to_json();
    }

    let target_idx = if let Some(msg_id) = args
        .get("message_id")
        .and_then(|v| v.as_str())
        .filter(|s| !s.trim().is_empty())
    {
        match find_transcript_message_index(&history, msg_id) {
            Some(idx) => idx,
            None => {
                return ToolResult::<serde_json::Value>::err(format!(
                    "message_id '{msg_id}' not found in session '{session_id}'"
                ))
                .to_json();
            }
        }
    } else if let Some(idx) = args.get("index").and_then(|v| v.as_u64()) {
        (idx as usize).min(history.len().saturating_sub(1))
    } else {
        history.len().saturating_sub(1)
    };

    let dir_str = args
        .get("direction")
        .and_then(|v| v.as_str())
        .unwrap_or("up_to");
    let direction = if dir_str.eq_ignore_ascii_case("from") {
        CompactionDirection::FromIndex(target_idx)
    } else {
        CompactionDirection::UpToIndex(target_idx)
    };

    let compacted_slice: &[ChatTranscriptEntry] = match direction {
        CompactionDirection::UpToIndex(bound) => &history[..=bound.min(history.len() - 1)],
        CompactionDirection::FromIndex(bound) => &history[bound.min(history.len() - 1)..],
    };

    let summary_replacement = args
        .get("summary")
        .and_then(|v| v.as_str())
        .filter(|s| !s.trim().is_empty())
        .map(str::to_string)
        .unwrap_or_else(|| {
            let snippet: Vec<String> = compacted_slice
                .iter()
                .take(6)
                .map(|m| {
                    let preview: String = m.content.chars().take(120).collect();
                    format!("{}: {}", m.role, preview)
                })
                .collect();
            format!(
                "[Compacted {} turns ({dir_str} index {target_idx})]: {}",
                compacted_slice.len(),
                snippet.join(" | ")
            )
        });

    let raw_history_key = format!("chat_raw_history:{session_id}");
    {
        let ctx_handle = state.orchestrator.context_handle();
        let mut raw_history: Vec<ChatTranscriptEntry> =
            match crate::sync_poison::poison_rw_read(ctx_handle.read(), "orchestrator context") {
                Ok(guard) => guard
                    .get(&raw_history_key)
                    .and_then(|s| serde_json::from_str(&s).ok())
                    .unwrap_or_default(),
                Err(_) => Vec::new(),
            };
        for entry in &history {
            if !raw_history.iter().any(|r| r.id == entry.id) {
                raw_history.push(entry.clone());
            }
        }
        if let Err(e) = persist_history_to_context(state, &raw_history_key, &raw_history) {
            return ToolResult::<serde_json::Value>::err(format!(
                "Failed to preserve raw history before compaction: {e}"
            ))
            .to_json();
        }
    }

    let (cfg, _) =
        super::conversation::resolve_session_compaction_config(state, Some(&session_id), None)
            .await;
    let compactor = ContextCompactor::new(cfg);

    let blobs: Vec<vox_orchestrator::ArchivedContextBlob> = compacted_slice
        .iter()
        .map(|entry| {
            let (blake3_full, blake3_short) =
                vox_orchestrator::compute_context_blake3(&entry.content);
            vox_orchestrator::ArchivedContextBlob {
                blake3_full,
                blake3_short,
                turn_id: Some(entry.id.clone()),
                role: entry.role.clone(),
                content: entry.content.clone(),
            }
        })
        .collect();
    super::conversation::archive_context_blobs(state, &session_id, &blobs).await;

    let before_ctx = serde_json::json!({
        "session_id": session_id,
        "direction": dir_str,
        "target_index": target_idx,
        "dropped_count": compacted_slice.len(),
    })
    .to_string();
    let before_hooks = state
        .hook_registry
        .count(&vox_skills::HookEvent::BeforeCompaction);
    let _ = state
        .hook_registry
        .fire(&vox_skills::HookEvent::BeforeCompaction, &before_ctx);
    let dropped_turns: Vec<vox_orchestrator::Turn> = compacted_slice
        .iter()
        .map(|e| vox_orchestrator::Turn::new(e.role.clone(), e.content.clone()))
        .collect();
    let flush_summary =
        vox_orchestrator::AnchoredSummary::extract_deterministic(&dropped_turns, None);
    let flushed_facts = super::conversation::flush_compaction_memory_facts(
        state,
        &session_id,
        flush_summary.to_memory_facts(&session_id),
    );

    let sig_turns: Vec<SignaturePreservingTurn> = history
        .iter()
        .map(|e| SignaturePreservingTurn {
            message_id: e.id.clone(),
            role: e.role.clone(),
            content: e.content.clone(),
            token_estimate: CompactionEngine::estimate_tokens(&e.content),
            thought_signature: e.thought_signature.clone(),
        })
        .collect();

    let outcome =
        compactor.compact_partial_with_signatures(&sig_turns, direction, summary_replacement);
    let now = now_ts();
    let compacted_history: Vec<ChatTranscriptEntry> = outcome
        .retained_turns
        .iter()
        .map(|t| {
            if let Some(orig) = history.iter().find(|h| h.id == t.message_id) {
                let mut cloned = orig.clone();
                cloned.thought_signature = t.thought_signature.clone();
                cloned
            } else {
                ChatTranscriptEntry {
                    id: t.message_id.clone(),
                    role: t.role.clone(),
                    content: t.content.clone(),
                    timestamp: now,
                    context_files: vec![],
                    model_used: None,
                    tokens: Some(t.token_estimate as u64),
                    thought_signature: t.thought_signature.clone(),
                    edited_at: None,
                }
            }
        })
        .collect();

    if let Err(e) = persist_history_to_context(state, &history_key, &compacted_history) {
        return ToolResult::<serde_json::Value>::err(format!(
            "Failed to persist compacted history: {e}"
        ))
        .to_json();
    }

    let after_hooks = state
        .hook_registry
        .count(&vox_skills::HookEvent::AfterCompaction);
    let audit_payload = serde_json::json!({
        "session_id": session_id,
        "direction": dir_str,
        "compact_message_index": outcome.compact_message_index,
        "dropped_count": compacted_slice.len(),
        "flushed_memory_facts": flushed_facts,
        "hooks_fired": before_hooks + after_hooks,
        "compacted": true,
    })
    .to_string();
    let _ = state
        .hook_registry
        .fire(&vox_skills::HookEvent::AfterCompaction, &audit_payload);
    if let Some(ref db) = state.db {
        let _ = db
            .append_session_event(&session_id, "compacted", &audit_payload)
            .await;
    }

    ToolResult::ok(serde_json::json!({
        "session_id": session_id,
        "history": compacted_history,
        "compact_message_index": outcome.compact_message_index,
        "preserved_thought_signatures": outcome.preserved_thought_signatures,
    }))
    .to_json()
}

/// Edit an assistant or user message in-place without rewinding subsequent turns (`T3-REGEN-WORKTREE-01`).
pub async fn chat_edit_message_in_place(state: &ServerState, args: serde_json::Value) -> String {
    let raw_session_id = args
        .get("session_id")
        .and_then(|v| v.as_str())
        .unwrap_or("default");
    let (session_id, _) = normalize_chat_session_id(Some(raw_session_id));
    let Some(message_id) = args
        .get("message_id")
        .and_then(|v| v.as_str())
        .filter(|s| !s.trim().is_empty())
    else {
        return ToolResult::<serde_json::Value>::err("Missing required 'message_id'").to_json();
    };
    let Some(new_content) = args.get("new_content").and_then(|v| v.as_str()) else {
        return ToolResult::<serde_json::Value>::err("Missing required 'new_content'").to_json();
    };

    let history_key = format!("chat_history:{session_id}");
    let mut history: Vec<ChatTranscriptEntry> =
        context_history_or_hydrate(state, history_key.as_str(), session_id.as_str()).await;
    let Some(target_idx) = find_transcript_message_index(&history, message_id) else {
        return ToolResult::<serde_json::Value>::err(format!(
            "message_id '{message_id}' not found in session '{session_id}'"
        ))
        .to_json();
    };
    let entry = &mut history[target_idx];

    let edit_ts = now_ts();
    entry.content = new_content.to_string();
    entry.edited_at = Some(edit_ts);
    let updated_entry = entry.clone();

    if let Err(e) = persist_history_to_context(state, &history_key, &history) {
        return ToolResult::<serde_json::Value>::err(format!(
            "Failed to persist edited transcript: {e}"
        ))
        .to_json();
    }

    ToolResult::ok(serde_json::json!({
        "session_id": session_id,
        "edited_message": updated_entry,
        "history": history,
    }))
    .to_json()
}

/// Reverse the file changes of the turns from `first_removed_id` on. `None` when that
/// turn was never persisted or left no checkpoint, so nothing is touched.
async fn restore_replaced_turn_files(
    state: &ServerState,
    session_id: &str,
    first_removed_id: &str,
) -> Result<Option<vox_orchestrator::agentos::turn_checkpoint::FileRestore>, String> {
    let Some(db) = &state.db else {
        return Ok(None);
    };
    // Workspace rows are written after a turn's tool calls, so its checkpoints are
    // anchored at or after the row before it.
    let Some(anchor) = db
        .chat_workspace_id_before_turn(
            &state.repository.repository_id,
            session_id,
            first_removed_id,
        )
        .await
        .map_err(|e| e.to_string())?
    else {
        return Ok(None);
    };
    let stamp = std::time::UNIX_EPOCH
        .elapsed()
        .map_or(0, |since| since.as_nanos());
    vox_orchestrator::agentos::turn_checkpoint::rewind_files(
        crate::chat_tools::checkpoint_root(state),
        session_id,
        anchor,
        stamp,
        &|path| state.is_path_quarantined(path).is_some(),
    )
}

/// Truncate session transcript from a target message (`from_message_id` or last turn) and optionally re-run (`T3-REGEN-WORKTREE-01`).
pub async fn chat_regenerate(state: &ServerState, args: serde_json::Value) -> String {
    let raw_session_id = args
        .get("session_id")
        .and_then(|v| v.as_str())
        .unwrap_or("default");
    let (session_id, _) = normalize_chat_session_id(Some(raw_session_id));
    let history_key = format!("chat_history:{session_id}");
    let mut history: Vec<ChatTranscriptEntry> =
        context_history_or_hydrate(state, history_key.as_str(), session_id.as_str()).await;
    if history.is_empty() {
        return ToolResult::<serde_json::Value>::err(format!(
            "Cannot regenerate empty session '{session_id}'"
        ))
        .to_json();
    }

    let target_idx = if let Some(msg_id) = args
        .get("from_message_id")
        .or_else(|| args.get("message_id"))
        .and_then(|v| v.as_str())
        .filter(|s| !s.trim().is_empty())
    {
        match find_transcript_message_index(&history, msg_id) {
            Some(idx) => idx,
            None => {
                return ToolResult::<serde_json::Value>::err(format!(
                    "from_message_id '{msg_id}' not found in session '{session_id}'"
                ))
                .to_json();
            }
        }
    } else {
        // Default: rewind to the last user message so its assistant reply is regenerated.
        history
            .iter()
            .rposition(|e| e.role == "user")
            .unwrap_or(history.len().saturating_sub(1))
    };

    // Determine the user prompt to re-run and truncate from the user turn onwards if re-running,
    // or truncate after the user turn if `execute == false`.
    let execute = args
        .get("execute")
        .and_then(|v| v.as_bool())
        .unwrap_or(false);
    let user_turn_idx = if history[target_idx].role == "assistant" && target_idx > 0 {
        history[..target_idx]
            .iter()
            .rposition(|e| e.role == "user")
            .unwrap_or(target_idx)
    } else {
        target_idx
    };
    let replay_prompt = args
        .get("prompt_override")
        .and_then(|v| v.as_str())
        .map(str::to_string)
        .unwrap_or_else(|| history[user_turn_idx].content.clone());
    let removed_count = history.len().saturating_sub(user_turn_idx);
    let first_removed_id = history.get(user_turn_idx).map(|e| e.id.clone());
    history.truncate(user_turn_idx);

    // Reverse only what the replaced turns changed. As with rewind, only the person
    // may ask for that; an agent's regenerate leaves files alone.
    let restored = match first_removed_id {
        Some(id) if !crate::floor_gate::in_agent_origin() => {
            restore_replaced_turn_files(state, &session_id, &id).await
        }
        _ => Ok(None),
    };
    let (files, files_error) = match restored {
        Ok(files) => (files, None),
        Err(e) => {
            tracing::warn!(error = %e, session_id, "regenerate: file restore failed");
            (None, Some(e))
        }
    };

    if let Err(e) = persist_history_to_context(state, &history_key, &history) {
        return ToolResult::<serde_json::Value>::err(format!(
            "Failed to persist rewound transcript: {e}"
        ))
        .to_json();
    }

    if execute {
        let params = ChatMessageParams {
            prompt: replay_prompt,
            context_files: vec![],
            open_files: vec![],
            active_file: None,
            active_line: None,
            selected_text: None,
            diagnostics: vec![],
            session_id: Some(session_id),
            thread_id: None,
            journey_id: None,
            cognitive_profile: None,
            json_mode: false,
            trace_id: None,
            turn_id: None,
            correlation_id: None,
            attachment_manifest: None,
            temperature: None,
            top_p: None,
            skill: None,
            model_override: args
                .get("model_override")
                .and_then(|v| v.as_str())
                .map(str::to_string),
            tier: None,
            clutch: None,
            risk: None,
            skill_exclusions: vec![],
            mode: None,
            priority: None,
            dry_run: None,
            force_research: None,
            research_scope: None,
            domain_mode: None,
            site_scope: None,
            oversight_level: None,
            kb_scope: None,
            grounding_check_enabled: None,
            research_mode: None,
            waves: None,
            cv_mode: None,
            cv_max_passes: None,
            target_profile: None,
            spoke_policy: None,
        };
        return super::message::chat_message(state, params).await;
    }

    ToolResult::ok(serde_json::json!({
        "session_id": session_id,
        "replay_prompt": replay_prompt,
        "removed_turns": removed_count,
        "files": files,
        "files_error": files_error,
        "history": history,
    }))
    .to_json()
}

/// Resumable turn stream catch-up (`T3-LOOP-CHECKPOINT-03` & `T3-STREAM-QUEUE-01`): returns accumulated stream text
/// starting from `char_offset` (or `0`), sequenced chunks strictly after `after_seq`, `last_seq`, and `completed: bool`.
pub async fn chat_stream_resume(state: &ServerState, args: serde_json::Value) -> String {
    let raw_session_id = args
        .get("session_id")
        .and_then(|v| v.as_str())
        .unwrap_or("default");
    let (session_id, _) = normalize_chat_session_id(Some(raw_session_id));
    let char_offset = args
        .get("char_offset")
        .and_then(|v| v.as_u64())
        .unwrap_or(0) as usize;
    let after_seq = args.get("after_seq").and_then(|v| v.as_u64());

    let reg = state.resumable_stream_registry.lock();
    let (reg_text, reg_reasoning, last_seq) = reg.accumulated_snapshot(&session_id);
    let reg_generating = reg.is_generating(&session_id);
    let reg_cancelled = reg.is_cancelled(&session_id);
    let replayed_chunks = reg.replay_after(&session_id, after_seq.unwrap_or(0));
    drop(reg);

    let (legacy_text, legacy_completed) = state
        .resumable_streams
        .lock()
        .get(&session_id)
        .cloned()
        .unwrap_or_else(|| (String::new(), true));

    let full_text = if !reg_text.is_empty() || last_seq > 0 {
        if !reg_text.is_empty() {
            reg_text
        } else {
            legacy_text
        }
    } else {
        legacy_text
    };
    let completed = if last_seq > 0 {
        !reg_generating && legacy_completed
    } else {
        legacy_completed
    };

    let chars: Vec<char> = full_text.chars().collect();
    let total_chars = chars.len();
    let clamped = char_offset.min(total_chars);
    let catch_up_delta: String = chars[clamped..].iter().collect();

    ToolResult::ok(serde_json::json!({
        "session_id": session_id,
        "catch_up_delta": catch_up_delta,
        "delta_text": catch_up_delta,
        "reasoning": reg_reasoning,
        "char_offset": clamped,
        "next_char_offset": total_chars,
        "next_offset": total_chars,
        "last_seq": last_seq,
        "chunks": replayed_chunks,
        "cancelled": reg_cancelled,
        "completed": completed,
    }))
    .to_json()
}

/// Cancel an in-flight resumable turn stream for `session_id` (`T3-STREAM-QUEUE-01`).
pub async fn chat_stream_cancel(state: &ServerState, args: serde_json::Value) -> String {
    let raw_session_id = args
        .get("session_id")
        .and_then(|v| v.as_str())
        .unwrap_or("default");
    let (session_id, _) = normalize_chat_session_id(Some(raw_session_id));
    let cancelled = state
        .resumable_stream_registry
        .lock()
        .cancel_turn(&session_id);
    if let Some((_, completed)) = state.resumable_streams.lock().get_mut(&session_id) {
        *completed = true;
    }
    let _ = crate::trace_log::emit_trace_label(
        state,
        &session_id,
        None,
        None,
        "user",
        crate::trace_log::TraceLabel {
            target_event_id: None,
            signal: "turn_cancelled".to_string(),
            value: "negative".to_string(),
            source: "user_cancel".to_string(),
            confidence: 1.0,
            metadata: Some(serde_json::json!({
                "cancelled_active_stream": cancelled,
            })),
        },
    )
    .await;
    ToolResult::ok(serde_json::json!({
        "session_id": session_id,
        "cancelled": cancelled,
    }))
    .to_json()
}

/// Thread run queue & mid-turn steering (`T3-LOOP-CHECKPOINT-04`):
/// Enqueues a prompt in `state.thread_run_queue` and, when `promote_to_steer` is `true` (default),
/// immediately promotes it into `state.steered_prompts` so the active `agent_loop` turn injects
/// `[MID-TURN STEER INTERVENTION]: ...` on its next iteration.
pub async fn chat_queue_steer(state: &ServerState, args: serde_json::Value) -> String {
    let raw_session_id = args
        .get("session_id")
        .or_else(|| args.get("thread_id"))
        .and_then(|v| v.as_str())
        .unwrap_or("default");
    let (session_id, _) = normalize_chat_session_id(Some(raw_session_id));
    let prompt = args
        .get("prompt")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .trim()
        .to_string();
    let promote = args
        .get("promote_to_steer")
        .and_then(|v| v.as_bool())
        .unwrap_or(true);
    let entry_id = args
        .get("entry_id")
        .and_then(|v| v.as_str())
        .filter(|s| !s.trim().is_empty())
        .map(str::to_string)
        .unwrap_or_else(|| {
            use vox_orchestrator::id_allocator::VoxIdAllocatorV2;
            state
                .id_allocator
                .derive("q", &[session_id.as_str(), &now_ts().to_string()])
        });

    let mut queue = state.thread_run_queue.lock();
    if !prompt.is_empty() {
        queue.enqueue_prompt(session_id.clone(), entry_id.clone(), prompt.clone());
    }
    let steered_intervention = if promote {
        queue.promote_to_steer(&session_id, &entry_id)
    } else {
        None
    };
    drop(queue);

    if let Some(ref intervention) = steered_intervention {
        state
            .steered_prompts
            .lock()
            .entry(session_id.clone())
            .or_default()
            .push(intervention.clone());
    }

    ToolResult::ok(serde_json::json!({
        "session_id": session_id,
        "entry_id": entry_id,
        "promoted_to_steer": steered_intervention.is_some(),
        "steered_intervention": steered_intervention,
    }))
    .to_json()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn chat_compact_up_to_and_edit_and_regenerate_work_end_to_end() {
        let mut state = ServerState::new_test().await;
        let temp_mem = tempfile::tempdir().expect("tempdir");
        state.orchestrator_config.memory.log_dir = temp_mem.path().to_path_buf();
        state.orchestrator_config.memory.memory_md_path = temp_mem.path().join("MEMORY.md");
        let session_id = "hist-ops-session";
        let history_key = format!("chat_history:{session_id}");
        let initial = vec![
            ChatTranscriptEntry {
                id: "usr-1".into(),
                role: "user".into(),
                content: "First question".into(),
                timestamp: 10,
                context_files: vec![],
                model_used: None,
                tokens: None,
                thought_signature: None,
                edited_at: None,
            },
            ChatTranscriptEntry {
                id: "asst-1".into(),
                role: "assistant".into(),
                content: "First answer".into(),
                timestamp: 11,
                context_files: vec![],
                model_used: Some("gemini-3-flash".into()),
                tokens: Some(12),
                thought_signature: Some("sig-gemini-001".into()),
                edited_at: None,
            },
            ChatTranscriptEntry {
                id: "usr-2".into(),
                role: "user".into(),
                content: "Second question".into(),
                timestamp: 12,
                context_files: vec![],
                model_used: None,
                tokens: None,
                thought_signature: None,
                edited_at: None,
            },
            ChatTranscriptEntry {
                id: "asst-2".into(),
                role: "assistant".into(),
                content: "Second answer".into(),
                timestamp: 13,
                context_files: vec![],
                model_used: Some("gemini-3-flash".into()),
                tokens: Some(15),
                thought_signature: None,
                edited_at: None,
            },
        ];
        persist_history_to_context(&state, &history_key, &initial).expect("persist initial");

        // 1. Test in-place edit (`T3-REGEN-WORKTREE-01`)
        let edit_raw = chat_edit_message_in_place(
            &state,
            serde_json::json!({
                "session_id": session_id,
                "message_id": "asst-2",
                "new_content": "Second answer (refined in-place)"
            }),
        )
        .await;
        let edit_v: serde_json::Value = serde_json::from_str(&edit_raw).expect("json");
        assert_eq!(edit_v["success"], true);
        assert_eq!(
            edit_v["data"]["edited_message"]["content"],
            "Second answer (refined in-place)"
        );
        assert!(edit_v["data"]["edited_message"]["edited_at"].is_u64());

        // 2. Test partial compaction `up_to` message `asst-1` (`T3-HIST-BATTERY-02`)
        let compact_raw = chat_compact_up_to(
            &state,
            serde_json::json!({
                "session_id": session_id,
                "message_id": "asst-1",
                "direction": "up_to",
                "summary": "Summary of turn 1"
            }),
        )
        .await;
        let compact_v: serde_json::Value = serde_json::from_str(&compact_raw).expect("json");
        assert_eq!(compact_v["success"], true);
        assert_eq!(
            compact_v["data"]["preserved_thought_signatures"],
            serde_json::json!(["sig-gemini-001"])
        );
        let retained = compact_v["data"]["history"]
            .as_array()
            .expect("history array");
        assert_eq!(retained.len(), 3); // summary + usr-2 + asst-2
        assert_eq!(retained[0]["content"], "Summary of turn 1");

        // 3. Test regenerate truncation from `asst-2` (`T3-REGEN-WORKTREE-01`)
        let regen_raw = chat_regenerate(
            &state,
            serde_json::json!({
                "session_id": session_id,
                "from_message_id": "asst-2",
                "execute": false
            }),
        )
        .await;
        let regen_v: serde_json::Value = serde_json::from_str(&regen_raw).expect("json");
        assert_eq!(regen_v["success"], true);
        assert_eq!(regen_v["data"]["replay_prompt"], "Second question");
        assert_eq!(regen_v["data"]["removed_turns"], 2);
        assert_eq!(regen_v["data"]["history"].as_array().expect("arr").len(), 1);

        // 4. Test 1-based GUI numeric row IDs ("1" and "1:user") (`T3-GUI-PIPELINE-01`)
        let edit_num_raw = chat_edit_message_in_place(
            &state,
            serde_json::json!({
                "session_id": session_id,
                "message_id": "1",
                "new_content": "Summary of turn 1 (numeric id edit)"
            }),
        )
        .await;
        let edit_num_v: serde_json::Value = serde_json::from_str(&edit_num_raw).expect("json");
        assert_eq!(edit_num_v["success"], true);
        assert_eq!(
            edit_num_v["data"]["edited_message"]["content"],
            "Summary of turn 1 (numeric id edit)"
        );
    }

    #[tokio::test]
    async fn chat_compact_up_to_archives_cas_and_preserves_raw_history() {
        let mut state = ServerState::new_test().await;
        let temp_mem = tempfile::tempdir().expect("tempdir");
        state.orchestrator_config.memory.log_dir = temp_mem.path().to_path_buf();
        state.orchestrator_config.memory.memory_md_path = temp_mem.path().join("MEMORY.md");
        let session_id = "hist-cas-session";
        let history_key = format!("chat_history:{session_id}");
        let raw_key = format!("chat_raw_history:{session_id}");
        let initial = vec![
            ChatTranscriptEntry {
                id: "turn-a".into(),
                role: "user".into(),
                content: "Original raw user prompt alpha".into(),
                timestamp: 1,
                context_files: vec![],
                model_used: None,
                tokens: None,
                thought_signature: None,
                edited_at: None,
            },
            ChatTranscriptEntry {
                id: "turn-b".into(),
                role: "assistant".into(),
                content: "Original raw assistant response beta".into(),
                timestamp: 2,
                context_files: vec![],
                model_used: Some("test-model".into()),
                tokens: Some(10),
                thought_signature: None,
                edited_at: None,
            },
            ChatTranscriptEntry {
                id: "turn-c".into(),
                role: "user".into(),
                content: "Latest question gamma".into(),
                timestamp: 3,
                context_files: vec![],
                model_used: None,
                tokens: None,
                thought_signature: None,
                edited_at: None,
            },
            ChatTranscriptEntry {
                id: "turn-d".into(),
                role: "assistant".into(),
                content: "Latest answer delta".into(),
                timestamp: 4,
                context_files: vec![],
                model_used: Some("test-model".into()),
                tokens: Some(10),
                thought_signature: None,
                edited_at: None,
            },
        ];
        persist_history_to_context(&state, &history_key, &initial).expect("persist initial");

        let compact_raw = chat_compact_up_to(
            &state,
            serde_json::json!({
                "session_id": session_id,
                "message_id": "turn-b",
                "direction": "up_to",
                "summary": "Compact summary"
            }),
        )
        .await;
        let compact_v: serde_json::Value = serde_json::from_str(&compact_raw).expect("json");
        assert_eq!(compact_v["success"], true);

        let ctx_handle = state.orchestrator.context_handle();
        let guard = ctx_handle.read().expect("context read lock");

        // 1. chat_history:{sid} shrank to 3 entries
        let shrunk: Vec<ChatTranscriptEntry> =
            serde_json::from_str(&guard.get(&history_key).expect("chat_history present"))
                .expect("parse shrunk");
        assert_eq!(shrunk.len(), 3);

        // 2. chat_raw_history:{sid} retains all 4 original entries verbatim
        let raw: Vec<ChatTranscriptEntry> =
            serde_json::from_str(&guard.get(&raw_key).expect("chat_raw_history present"))
                .expect("parse raw");
        assert_eq!(raw.len(), 4);
        assert_eq!(raw[0].content, "Original raw user prompt alpha");
        assert_eq!(raw[1].content, "Original raw assistant response beta");

        // 3. context_cas:<blake3> and context_turn:<sid>:<id> retain original bytes
        for entry in &initial[..2] {
            let (full, short) = vox_orchestrator::compute_context_blake3(&entry.content);
            assert_eq!(
                guard.get(&format!("context_cas:{full}")).as_deref(),
                Some(entry.content.as_str())
            );
            assert_eq!(
                guard.get(&format!("context_cas:{short}")).as_deref(),
                Some(entry.content.as_str())
            );
            let turn_raw = guard
                .get(&format!("context_turn:{session_id}:{}", entry.id))
                .expect("context_turn entry present");
            let turn_json: serde_json::Value = serde_json::from_str(&turn_raw).expect("turn json");
            assert_eq!(turn_json["digest"], full);
            assert_eq!(turn_json["content"], entry.content);
        }
    }

    #[tokio::test]
    async fn regenerate_reverses_only_replaced_turns_and_keeps_hand_work() {
        use vox_orchestrator::agentos::checkpoint_engine::GitPlumbingCheckpointStore;
        use vox_orchestrator::agentos::turn_checkpoint;

        // A temporary repository, never the checkout the tests run in.
        let repo_dir = tempfile::tempdir().unwrap();
        let dir = repo_dir.path();
        let git = |args: &[&str]| {
            let out = std::process::Command::new("git")
                .current_dir(dir)
                .args(args)
                .output()
                .unwrap();
            assert!(out.status.success(), "git {args:?}");
            String::from_utf8_lossy(&out.stdout).into_owned()
        };
        let write = |name: &str, text: &str| std::fs::write(dir.join(name), text).unwrap();
        let read = |name: &str| std::fs::read_to_string(dir.join(name)).ok();
        git(&["init", "-q"]);
        git(&["config", "user.name", "Vox Test"]);
        git(&["config", "user.email", "test@example.invalid"]);
        git(&["config", "core.autocrlf", "false"]);
        write("mine.txt", "mine0\n");
        write("agent.txt", "a0\n");
        git(&["add", "-A"]);
        git(&["commit", "-qm", "base"]);

        let (mut state, db) = crate::gui_ops::test_support::state_with_memory_db().await;
        state.workspace_root = Some(dir.to_path_buf());
        let sid = "regen-keeps-work";
        let conv = db
            .chat_ensure_workspace_conversation(&state.repository.repository_id, sid, None, "mcp")
            .await
            .unwrap();
        let mut history = Vec::new();
        for turn in 1..=2u32 {
            // Both snapshot kinds the agent loop takes; rows are appended after the turn.
            GitPlumbingCheckpointStore::capture_checkpoint(dir, sid, turn).unwrap();
            let (segment, _) =
                crate::chat_tools::begin_turn_checkpoint(&state, Some(sid), "vox_write_file")
                    .await
                    .expect("checkpoint");
            write("agent.txt", &format!("a{turn}\n"));
            turn_checkpoint::finish(dir, sid, segment).unwrap();
            for role in ["user", "assistant"] {
                let id = format!("{role}-{turn}");
                db.chat_append_workspace_message(conv, &id, role, &id, None, None, None, None)
                    .await
                    .unwrap();
                history.push(ChatTranscriptEntry {
                    id: id.clone(),
                    role: role.into(),
                    content: id,
                    timestamp: turn.into(),
                    context_files: vec![],
                    model_used: None,
                    tokens: None,
                    thought_signature: None,
                    edited_at: None,
                });
            }
        }
        persist_history_to_context(&state, &format!("chat_history:{sid}"), &history).unwrap();

        // Work no turn made: a staged change, a hand edit and an untracked file.
        write("mine.txt", "staged\n");
        git(&["add", "mine.txt"]);
        write("mine.txt", "by hand\n");
        write("notes.txt", "untracked\n");
        let index = git(&["ls-files", "--stage"]);

        // An agent may rewind the transcript, never the files.
        crate::floor_gate::with_agent_origin(chat_regenerate(
            &state,
            serde_json::json!({ "session_id": sid }),
        ))
        .await;
        assert_eq!(read("agent.txt").as_deref(), Some("a2\n"));
        persist_history_to_context(&state, &format!("chat_history:{sid}"), &history).unwrap();

        let raw = chat_regenerate(&state, serde_json::json!({ "session_id": sid })).await;
        let v: serde_json::Value = serde_json::from_str(&raw).unwrap();
        assert_eq!(v["success"], true, "{raw}");
        assert_eq!(read("notes.txt").as_deref(), Some("untracked\n"));
        assert_eq!(read("mine.txt").as_deref(), Some("by hand\n"));
        assert_eq!(git(&["ls-files", "--stage"]), index);
        assert_eq!(read("agent.txt").as_deref(), Some("a1\n"), "{raw}");
        assert_eq!(
            v["data"]["files"]["restored"],
            serde_json::json!(["agent.txt"])
        );
    }
}
