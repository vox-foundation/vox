//! Third-party transcript importers (Claude Code & Antigravity) (`LEARN-04`).
//!
//! Strictly imports ONLY:
//! - user prompts (`user_msg`)
//! - tool calls (`tool_call`)
//! - tool results (`tool_result`)
//! - deterministic oracle outcome labels (`label`)
//!
//! Vendor-written natural-language assistant completions and thinking blocks are ALWAYS discarded.

use std::path::{Path, PathBuf};

use anyhow::Context;
use serde_json::{Value, json};

use super::RawTraceEvent;

fn synthetic_event_id(seed_str: &str) -> i64 {
    let h = xxhash_rust::xxh3::xxh3_64(seed_str.as_bytes());
    (h & 0x7FFF_FFFF_FFFF_FFFF) as i64
}

fn infer_tool_oracle(content: &str, is_error: bool) -> Option<(&'static str, &'static str, f64)> {
    if is_error {
        return Some(("tool_error", "negative", -0.7));
    }
    let low = content.to_ascii_lowercase();
    if low.contains("test result: ok.")
        || low.contains("command exited with code 0.")
        || low.contains("finished `dev`")
        || low.contains("finished `test`")
    {
        return Some(("oracle_outcome", "positive", 1.0));
    }
    if low.contains("test result: failed")
        || low.contains("command exited with code 1")
        || low.contains("error[e")
    {
        return Some(("verification_failed", "negative", -1.0));
    }
    None
}

fn push_imported_event(
    out: &mut Vec<RawTraceEvent>,
    session_id: &str,
    turn_id: &str,
    seq: i64,
    actor: &str,
    event_type: &str,
    created_at_ms: i64,
    payload: Value,
) {
    let redacted = vox_redact::redact_args(&payload);
    let id_seed = format!("{session_id}\0{turn_id}\0{seq}\0{event_type}");
    out.push(RawTraceEvent {
        id: synthetic_event_id(&id_seed),
        session_id: session_id.to_string(),
        event_type: event_type.to_string(),
        turn_id: Some(turn_id.to_string()),
        trace_id: Some(format!("import:{session_id}")),
        seq: Some(seq),
        schema_version: Some("vox.trace_event.v1".to_string()),
        redaction_version: Some(vox_redact::REDACTION_VERSION.to_string()),
        consent_tier: Some("S2_local_training_opt_in".to_string()),
        actor: Some(actor.to_string()),
        parent_event_id: None,
        created_at_ms,
        payload: redacted,
    });
}

fn parse_timestamp_ms(val: Option<&Value>, fallback_seq: i64) -> i64 {
    if let Some(Value::Number(n)) = val
        && let Some(ms) = n.as_i64()
    {
        return ms;
    }
    if let Some(Value::String(s)) = val
        && let Ok(dt) = chrono::DateTime::parse_from_rfc3339(s)
    {
        return dt.timestamp_millis();
    }
    fallback_seq.saturating_mul(1_000)
}

/// Import one Claude Code JSONL transcript (`~/.claude/projects/*/*.jsonl`).
///
/// Discards all `assistant` `text` and `thinking` blocks so vendor completions never enter training traces.
pub fn import_claude_code_jsonl(path: &Path) -> anyhow::Result<Vec<RawTraceEvent>> {
    let raw = vox_bounded_fs::read_utf8_path_capped(path)
        .with_context(|| format!("reading Claude Code transcript {}", path.display()))?;
    let default_sid = path
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("claude_session")
        .to_string();

    let mut out = Vec::new();
    let mut seq = 0i64;
    let mut turn_num = 0usize;

    for line in raw.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        let Ok(v) = serde_json::from_str::<Value>(trimmed) else {
            continue;
        };
        let row_type = v.get("type").and_then(Value::as_str).unwrap_or("");
        let session_id = v
            .get("sessionId")
            .and_then(Value::as_str)
            .filter(|s| !s.trim().is_empty())
            .unwrap_or(&default_sid);
        let ts_ms = parse_timestamp_ms(v.get("timestamp"), seq);

        match row_type {
            "user" => {
                let Some(content) = v.get("message").and_then(|m| m.get("content")) else {
                    continue;
                };
                match content {
                    Value::String(text) if !text.trim().is_empty() => {
                        turn_num += 1;
                        let turn_id = format!("cc_turn_{turn_num}");
                        push_imported_event(
                            &mut out,
                            session_id,
                            &turn_id,
                            seq,
                            "user",
                            "user_msg",
                            ts_ms,
                            json!({
                                "content": text,
                                "origin": "claude_code_transcript",
                            }),
                        );
                        seq += 1;
                    }
                    Value::Array(blocks) => {
                        let mut text_parts = Vec::new();
                        let mut tool_results = Vec::new();
                        for block in blocks {
                            let bt = block.get("type").and_then(Value::as_str).unwrap_or("");
                            if bt == "text"
                                && let Some(t) = block.get("text").and_then(Value::as_str)
                                && !t.trim().is_empty()
                            {
                                text_parts.push(t.to_string());
                            } else if bt == "tool_result" {
                                tool_results.push(block);
                            }
                        }
                        if !text_parts.is_empty() {
                            turn_num += 1;
                            let turn_id = format!("cc_turn_{turn_num}");
                            push_imported_event(
                                &mut out,
                                session_id,
                                &turn_id,
                                seq,
                                "user",
                                "user_msg",
                                ts_ms,
                                json!({
                                    "content": text_parts.join("\n"),
                                    "origin": "claude_code_transcript",
                                }),
                            );
                            seq += 1;
                        }
                        if !tool_results.is_empty() {
                            if turn_num == 0 {
                                turn_num = 1;
                            }
                            let turn_id = format!("cc_turn_{turn_num}");
                            for tr in tool_results {
                                let tool_use_id = tr
                                    .get("tool_use_id")
                                    .and_then(Value::as_str)
                                    .map(str::to_string);
                                let is_error =
                                    tr.get("is_error").and_then(Value::as_bool).unwrap_or(false);
                                let body = match tr.get("content") {
                                    Some(Value::String(s)) => s.clone(),
                                    Some(Value::Array(arr)) => arr
                                        .iter()
                                        .filter_map(|x| x.get("text").and_then(Value::as_str))
                                        .collect::<Vec<_>>()
                                        .join("\n"),
                                    Some(other) => other.to_string(),
                                    None => String::new(),
                                };
                                push_imported_event(
                                    &mut out,
                                    session_id,
                                    &turn_id,
                                    seq,
                                    "tool",
                                    "tool_result",
                                    ts_ms,
                                    json!({
                                        "tool_call_id": tool_use_id,
                                        "succeeded": !is_error,
                                        "is_error": is_error,
                                        "content": body,
                                        "origin": "claude_code_transcript",
                                    }),
                                );
                                seq += 1;
                                if let Some((signal, val_str, _)) =
                                    infer_tool_oracle(&body, is_error)
                                {
                                    push_imported_event(
                                        &mut out,
                                        session_id,
                                        &turn_id,
                                        seq,
                                        "importer",
                                        "label",
                                        ts_ms,
                                        json!({
                                            "signal": signal,
                                            "value": val_str,
                                            "source": "transcript_oracle",
                                            "confidence": 1.0,
                                            "origin": "claude_code_transcript",
                                        }),
                                    );
                                    seq += 1;
                                }
                            }
                        }
                    }
                    _ => {}
                }
            }
            "assistant" => {
                // Deliberately keep ONLY `tool_use` blocks; drop ALL `text` and `thinking` blocks.
                let Some(Value::Array(blocks)) = v.get("message").and_then(|m| m.get("content"))
                else {
                    continue;
                };
                if turn_num == 0 {
                    turn_num = 1;
                }
                let turn_id = format!("cc_turn_{turn_num}");
                for block in blocks {
                    if block.get("type").and_then(Value::as_str) != Some("tool_use") {
                        continue;
                    }
                    let Some(name) = block.get("name").and_then(Value::as_str) else {
                        continue;
                    };
                    let arguments = block.get("input").cloned().unwrap_or_else(|| json!({}));
                    let tc_id = block.get("id").and_then(Value::as_str);
                    push_imported_event(
                        &mut out,
                        session_id,
                        &turn_id,
                        seq,
                        "importer",
                        "tool_call",
                        ts_ms,
                        json!({
                            "tool_call_id": tc_id,
                            "name": name,
                            "arguments": arguments,
                            "origin": "claude_code_transcript",
                        }),
                    );
                    seq += 1;
                }
            }
            _ => {}
        }
    }

    Ok(out)
}

/// Import one Antigravity JSONL transcript (`~/.gemini/antigravity/brain/*/.system_generated/logs/transcript.jsonl`).
///
/// Discards all `PLANNER_RESPONSE.content` and `thinking` prose so vendor completions never enter training traces.
pub fn import_antigravity_jsonl(path: &Path) -> anyhow::Result<Vec<RawTraceEvent>> {
    let raw = vox_bounded_fs::read_utf8_path_capped(path)
        .with_context(|| format!("reading Antigravity transcript {}", path.display()))?;
    let session_id = path
        .ancestors()
        .find_map(|p| {
            let name = p.file_name()?.to_str()?;
            (name != ".system_generated" && name != "logs" && !name.ends_with(".jsonl"))
                .then_some(name.to_string())
        })
        .unwrap_or_else(|| "antigravity_session".to_string());

    let mut out = Vec::new();
    let mut seq = 0i64;
    let mut turn_num = 0usize;

    for line in raw.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        let Ok(v) = serde_json::from_str::<Value>(trimmed) else {
            continue;
        };
        let step_type = v.get("type").and_then(Value::as_str).unwrap_or("");
        let ts_ms = parse_timestamp_ms(v.get("created_at"), seq);

        match step_type {
            "USER_INPUT" => {
                let text = v
                    .get("content")
                    .and_then(Value::as_str)
                    .unwrap_or("")
                    .trim();
                if text.is_empty() {
                    continue;
                }
                turn_num += 1;
                let turn_id = format!("ag_turn_{turn_num}");
                push_imported_event(
                    &mut out,
                    &session_id,
                    &turn_id,
                    seq,
                    "user",
                    "user_msg",
                    ts_ms,
                    json!({
                        "content": text,
                        "origin": "antigravity_transcript",
                    }),
                );
                seq += 1;
            }
            "PLANNER_RESPONSE" => {
                // Deliberately keep ONLY `tool_calls`; drop ALL `content` and `thinking` fields.
                let Some(Value::Array(tcs)) = v.get("tool_calls") else {
                    continue;
                };
                if turn_num == 0 {
                    turn_num = 1;
                }
                let turn_id = format!("ag_turn_{turn_num}");
                for tc in tcs {
                    let Some(name) = tc.get("name").and_then(Value::as_str) else {
                        continue;
                    };
                    let arguments = tc
                        .get("args")
                        .or_else(|| tc.get("arguments"))
                        .cloned()
                        .unwrap_or_else(|| json!({}));
                    push_imported_event(
                        &mut out,
                        &session_id,
                        &turn_id,
                        seq,
                        "importer",
                        "tool_call",
                        ts_ms,
                        json!({
                            "name": name,
                            "arguments": arguments,
                            "origin": "antigravity_transcript",
                        }),
                    );
                    seq += 1;
                }
            }
            "GENERIC" | "ERROR_MESSAGE" => {
                if turn_num == 0 {
                    turn_num = 1;
                }
                let turn_id = format!("ag_turn_{turn_num}");
                let has_err = step_type == "ERROR_MESSAGE"
                    || v.get("status").and_then(Value::as_str) == Some("ERROR")
                    || v.get("error").is_some_and(|e| !e.is_null());
                let body = v
                    .get("error")
                    .or_else(|| v.get("content"))
                    .map(|val| match val {
                        Value::String(s) => s.clone(),
                        other => other.to_string(),
                    })
                    .unwrap_or_default();
                if step_type == "GENERIC" {
                    push_imported_event(
                        &mut out,
                        &session_id,
                        &turn_id,
                        seq,
                        "tool",
                        "tool_result",
                        ts_ms,
                        json!({
                            "succeeded": !has_err,
                            "is_error": has_err,
                            "content": body,
                            "origin": "antigravity_transcript",
                        }),
                    );
                    seq += 1;
                }
                if let Some((signal, val_str, _)) = infer_tool_oracle(&body, has_err) {
                    push_imported_event(
                        &mut out,
                        &session_id,
                        &turn_id,
                        seq,
                        "importer",
                        "label",
                        ts_ms,
                        json!({
                            "signal": signal,
                            "value": val_str,
                            "source": "transcript_oracle",
                            "confidence": 1.0,
                            "origin": "antigravity_transcript",
                        }),
                    );
                    seq += 1;
                }
            }
            _ => {}
        }
    }

    Ok(out)
}

fn collect_transcript_files(root: &Path, suffix: &str) -> Vec<PathBuf> {
    let mut files = Vec::new();
    let mut stack = vec![root.to_path_buf()];
    while let Some(dir) = stack.pop() {
        let Ok(rd) = std::fs::read_dir(&dir) else {
            continue;
        };
        for entry in rd.flatten() {
            let path = entry.path();
            if path.is_dir() {
                stack.push(path);
            } else if path.is_file() && path.to_string_lossy().replace('\\', "/").ends_with(suffix)
            {
                files.push(path);
            }
        }
    }
    files.sort();
    files
}

/// Import Claude Code transcripts recursively under `root` (either one JSONL file or a directory).
pub fn import_claude_code_path(
    path: &Path,
    max_files: Option<usize>,
) -> anyhow::Result<Vec<RawTraceEvent>> {
    if path.is_file() {
        return import_claude_code_jsonl(path);
    }
    let mut files = collect_transcript_files(path, ".jsonl");
    if let Some(limit) = max_files {
        files.truncate(limit);
    }
    let mut out = Vec::new();
    for f in files {
        out.extend(import_claude_code_jsonl(&f)?);
    }
    Ok(out)
}

/// Import Antigravity `transcript.jsonl` files recursively under `root` (either one file or brain dir).
pub fn import_antigravity_path(
    path: &Path,
    max_files: Option<usize>,
) -> anyhow::Result<Vec<RawTraceEvent>> {
    if path.is_file() {
        return import_antigravity_jsonl(path);
    }
    let mut files = collect_transcript_files(path, "transcript.jsonl");
    if let Some(limit) = max_files {
        files.truncate(limit);
    }
    let mut out = Vec::new();
    for f in files {
        out.extend(import_antigravity_jsonl(&f)?);
    }
    Ok(out)
}
