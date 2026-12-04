//! Deterministic session-episode reconstruction from raw `vox.trace_event.v1` logs (`LEARN-01`).

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};
use serde_json::Value;
use xxhash_rust::xxh3::xxh3_128;

use super::RawTraceEvent;

/// Provenance recorded on an assistant LLM response turn.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct TurnProvenance {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub model_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub provider: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mens_adapter_digest: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub system_prompt_digest: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tool_catalog_digest: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub harness_git_sha: Option<String>,
}

/// Captured tool invocation inside an [`EpisodeTurn`].
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct EpisodeToolCall {
    pub event_id: i64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tool_call_id: Option<String>,
    pub name: String,
    pub arguments: Value,
}

/// Captured tool execution result paired (when present) with [`EpisodeToolCall`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct EpisodeToolResult {
    pub event_id: i64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tool_call_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    pub succeeded: bool,
    pub content: String,
}

/// Feedback or verifier label joined onto an episode or specific turn/event.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct EpisodeLabel {
    pub event_id: i64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub target_event_id: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub turn_id: Option<String>,
    pub signal: String,
    pub value: Value,
    pub source: String,
    pub confidence: f64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub metadata: Option<Value>,
}

/// Reconstructed single turn within a [`SessionEpisode`].
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct EpisodeTurn {
    pub turn_id: String,
    pub turn_index: usize,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub origin: Option<String>,
    pub imported_external: bool,
    pub eval_gate_flagged: bool,
    pub user_prompt: String,
    pub system_context: String,
    #[serde(default)]
    pub assistant_texts: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub provenance: Option<TurnProvenance>,
    #[serde(default)]
    pub tool_calls: Vec<EpisodeToolCall>,
    #[serde(default)]
    pub tool_results: Vec<EpisodeToolResult>,
    #[serde(default)]
    pub interventions: Vec<Value>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub turn_end: Option<Value>,
    #[serde(default)]
    pub labels: Vec<EpisodeLabel>,
    #[serde(default)]
    pub source_event_ids: Vec<i64>,
}

/// Deterministic episode reconstructed for one `session_id`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SessionEpisode {
    pub session_id: String,
    pub episode_digest: String,
    pub eval_gate_flagged: bool,
    #[serde(default)]
    pub turns: Vec<EpisodeTurn>,
    #[serde(default)]
    pub session_labels: Vec<EpisodeLabel>,
    #[serde(default)]
    pub source_event_ids: Vec<i64>,
}

/// Output of [`build_episodes`].
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct EpisodeBuildResult {
    pub episodes: Vec<SessionEpisode>,
    pub episodes_digest: String,
    pub total_events: usize,
    pub total_turns: usize,
}

/// Extract plain string or CAS preview text from a trace payload field.
#[must_use]
pub fn extract_text_or_preview(val: &Value) -> String {
    match val {
        Value::String(s) => s.clone(),
        Value::Object(map) => map
            .get("content")
            .and_then(Value::as_str)
            .or_else(|| map.get("preview").and_then(Value::as_str))
            .map(str::to_string)
            .unwrap_or_else(|| val.to_string()),
        Value::Null => String::new(),
        other => other.to_string(),
    }
}

fn parse_label_event(evt: &RawTraceEvent) -> EpisodeLabel {
    let p = &evt.payload;
    let target_event_id = p
        .get("target_event_id")
        .and_then(Value::as_i64)
        .or(evt.parent_event_id);
    let signal = p
        .get("signal")
        .and_then(Value::as_str)
        .unwrap_or("unknown")
        .to_string();
    let value = p.get("value").cloned().unwrap_or(Value::Null);
    let source = p
        .get("source")
        .and_then(Value::as_str)
        .unwrap_or("unknown")
        .to_string();
    let confidence = p.get("confidence").and_then(Value::as_f64).unwrap_or(1.0);
    let metadata = p.get("metadata").cloned();
    EpisodeLabel {
        event_id: evt.id,
        target_event_id,
        turn_id: evt.turn_id.clone(),
        signal,
        value,
        source,
        confidence,
        metadata,
    }
}

/// Deterministically group raw `vox.trace_event.v1` events into [`SessionEpisode`]s.
///
/// Rebuilding twice from identical raw events (even if supplied out-of-order) produces identical
/// episode lists and `xxh3_128` digests (`LEARN-01`).
#[must_use]
pub fn build_episodes(events: &[RawTraceEvent]) -> EpisodeBuildResult {
    let mut by_session: BTreeMap<String, Vec<&RawTraceEvent>> = BTreeMap::new();
    for evt in events {
        if evt.session_id.trim().is_empty() {
            continue;
        }
        by_session
            .entry(evt.session_id.clone())
            .or_default()
            .push(evt);
    }

    let mut episodes = Vec::with_capacity(by_session.len());
    let mut total_turns = 0usize;

    for (session_id, mut session_events) in by_session {
        session_events.sort_by_key(|e| (e.seq.unwrap_or(i64::MAX), e.created_at_ms, e.id));

        let mut turns: Vec<EpisodeTurn> = Vec::new();
        let mut turn_lookup: BTreeMap<String, usize> = BTreeMap::new();
        let mut event_to_turn: BTreeMap<i64, usize> = BTreeMap::new();
        let mut fallback_turn_counter = 0usize;
        let mut pending_labels: Vec<EpisodeLabel> = Vec::new();
        let mut source_event_ids: BTreeSet<i64> = BTreeSet::new();
        let mut session_eval_gate = false;

        let ensure_turn = |turn_key: String,
                           turns: &mut Vec<EpisodeTurn>,
                           turn_lookup: &mut BTreeMap<String, usize>|
         -> usize {
            if let Some(&idx) = turn_lookup.get(&turn_key) {
                idx
            } else {
                let idx = turns.len();
                turns.push(EpisodeTurn {
                    turn_id: turn_key.clone(),
                    turn_index: idx,
                    ..Default::default()
                });
                turn_lookup.insert(turn_key, idx);
                idx
            }
        };

        for evt in &session_events {
            source_event_ids.insert(evt.id);

            let is_eval_flag = evt
                .payload
                .get("eval_gate")
                .and_then(Value::as_bool)
                .unwrap_or(false)
                || evt.event_type == "harness_intervention"
                    && evt
                        .payload
                        .get("kind")
                        .and_then(Value::as_str)
                        .is_some_and(|k| k.contains("eval_gate"));
            if is_eval_flag {
                session_eval_gate = true;
            }

            if evt.event_type == "label" {
                pending_labels.push(parse_label_event(evt));
                continue;
            }

            let turn_key = if let Some(ref tid) = evt.turn_id {
                let t = tid.trim();
                if !t.is_empty() {
                    t.to_string()
                } else {
                    if evt.event_type == "user_msg" || turns.is_empty() {
                        fallback_turn_counter += 1;
                    }
                    format!("implicit_turn_{fallback_turn_counter}")
                }
            } else {
                if evt.event_type == "user_msg" || turns.is_empty() {
                    fallback_turn_counter += 1;
                }
                format!("implicit_turn_{fallback_turn_counter}")
            };

            let t_idx = ensure_turn(turn_key, &mut turns, &mut turn_lookup);
            event_to_turn.insert(evt.id, t_idx);
            let turn = &mut turns[t_idx];
            if !turn.source_event_ids.contains(&evt.id) {
                turn.source_event_ids.push(evt.id);
            }
            if is_eval_flag {
                turn.eval_gate_flagged = true;
            }
            if let Some(origin) = evt.payload.get("origin").and_then(Value::as_str) {
                turn.origin = Some(origin.to_string());
                if origin.contains("claude_code") || origin.contains("antigravity") {
                    turn.imported_external = true;
                }
            }
            if evt.actor.as_deref() == Some("importer") {
                turn.imported_external = true;
            }

            match evt.event_type.as_str() {
                "user_msg" => {
                    let msg = evt
                        .payload
                        .get("content")
                        .map(extract_text_or_preview)
                        .unwrap_or_default();
                    if !msg.trim().is_empty() {
                        if !turn.user_prompt.is_empty() {
                            turn.user_prompt.push('\n');
                        }
                        turn.user_prompt.push_str(msg.trim());
                    }
                }
                "llm_request" => {
                    if turn.system_context.is_empty()
                        && let Some(sp) = evt.payload.get("system_prompt")
                    {
                        let txt = extract_text_or_preview(sp);
                        if !txt.trim().is_empty() {
                            turn.system_context = txt;
                        }
                    }
                }
                "llm_response" => {
                    if let Some(prov_val) = evt.payload.get("provenance")
                        && let Ok(prov) = serde_json::from_value::<TurnProvenance>(prov_val.clone())
                    {
                        turn.provenance = Some(prov);
                    }
                    // Never surface vendor-written text even if an untrusted payload carried it.
                    if !turn.imported_external
                        && let Some(content) = evt.payload.get("content")
                    {
                        let txt = extract_text_or_preview(content);
                        if !txt.trim().is_empty() {
                            turn.assistant_texts.push(txt);
                        }
                    }
                }
                "tool_call" => {
                    let name = evt
                        .payload
                        .get("name")
                        .or_else(|| evt.payload.get("tool_name"))
                        .and_then(Value::as_str)
                        .unwrap_or("")
                        .trim()
                        .to_string();
                    if !name.is_empty() {
                        let arguments = evt
                            .payload
                            .get("arguments")
                            .or_else(|| evt.payload.get("args"))
                            .cloned()
                            .unwrap_or_else(|| serde_json::json!({}));
                        let tool_call_id = evt
                            .payload
                            .get("tool_call_id")
                            .and_then(Value::as_str)
                            .map(str::to_string);
                        turn.tool_calls.push(EpisodeToolCall {
                            event_id: evt.id,
                            tool_call_id,
                            name,
                            arguments,
                        });
                    }
                }
                "tool_result" => {
                    let tool_call_id = evt
                        .payload
                        .get("tool_call_id")
                        .and_then(Value::as_str)
                        .map(str::to_string);
                    let name = evt
                        .payload
                        .get("name")
                        .or_else(|| evt.payload.get("tool_name"))
                        .and_then(Value::as_str)
                        .map(str::to_string);
                    let succeeded = evt
                        .payload
                        .get("succeeded")
                        .and_then(Value::as_bool)
                        .unwrap_or_else(|| {
                            !evt.payload
                                .get("is_error")
                                .and_then(Value::as_bool)
                                .unwrap_or(false)
                        });
                    let content = evt
                        .payload
                        .get("content")
                        .or_else(|| evt.payload.get("output"))
                        .or_else(|| evt.payload.get("result"))
                        .map(extract_text_or_preview)
                        .unwrap_or_default();
                    turn.tool_results.push(EpisodeToolResult {
                        event_id: evt.id,
                        tool_call_id,
                        name,
                        succeeded,
                        content,
                    });
                }
                "harness_intervention" => {
                    turn.interventions.push(evt.payload.clone());
                }
                "turn_end" => {
                    turn.turn_end = Some(evt.payload.clone());
                }
                _ => {}
            }
        }

        let mut session_labels = Vec::new();
        for label in pending_labels {
            let resolved_idx = label
                .target_event_id
                .and_then(|eid| event_to_turn.get(&eid).copied())
                .or_else(|| {
                    label
                        .turn_id
                        .as_deref()
                        .and_then(|tid| turn_lookup.get(tid.trim()).copied())
                });
            if let Some(idx) = resolved_idx {
                if !turns[idx].source_event_ids.contains(&label.event_id) {
                    turns[idx].source_event_ids.push(label.event_id);
                }
                turns[idx].labels.push(label);
            } else {
                session_labels.push(label);
            }
        }

        for turn in &mut turns {
            turn.source_event_ids.sort_unstable();
            turn.source_event_ids.dedup();
        }
        total_turns += turns.len();

        let source_ids_vec: Vec<i64> = source_event_ids.into_iter().collect();
        let canonical = serde_json::json!({
            "session_id": &session_id,
            "turns": &turns,
            "session_labels": &session_labels,
        })
        .to_string();
        let episode_digest = format!("{:032x}", xxh3_128(canonical.as_bytes()));

        episodes.push(SessionEpisode {
            session_id,
            episode_digest,
            eval_gate_flagged: session_eval_gate,
            turns,
            session_labels,
            source_event_ids: source_ids_vec,
        });
    }

    let joined_digests: String = episodes
        .iter()
        .map(|ep| format!("{}:{}", ep.session_id, ep.episode_digest))
        .collect::<Vec<_>>()
        .join("\n");
    let episodes_digest = format!("{:032x}", xxh3_128(joined_digests.as_bytes()));

    EpisodeBuildResult {
        episodes,
        episodes_digest,
        total_events: events.len(),
        total_turns,
    }
}
