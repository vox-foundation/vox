//! Opt-in, local-only append-only `vox.trace_event.v1` session trace log (`TRACE-01`..`TRACE-05`).
//!
//! Guarantees:
//! - Capture is **off** unless explicitly enabled locally (`training_trace_capture_enabled` or `VOX_TRAINING_CAPTURE=1`).
//! - All payloads are redacted on write through `vox_redact` (`REDACTION_VERSION`).
//! - Large text (`>= 2048` bytes) is stored once by content digest via `VoxDb` CAS (`trace_blob`), avoiding per-iteration prompt duplication.
//! - Trace content stays local and NEVER enters `telemetry_upload_spool` or `vox_telemetry::record_event!`.

use std::sync::OnceLock;

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::server_state::ServerState;

pub const TRACE_SCHEMA_VERSION: &str = "vox.trace_event.v1";
pub const TRACE_CONSENT_TIER: &str = "S2_local_training_opt_in";
const CAS_INLINE_THRESHOLD_BYTES: usize = 2_048;

static HARNESS_GIT_SHA: OnceLock<String> = OnceLock::new();

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TraceProvenance {
    pub model_id: String,
    pub provider: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mens_adapter_digest: Option<String>,
    pub system_prompt_digest: String,
    pub tool_catalog_digest: String,
    pub harness_git_sha: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TraceLabel {
    pub target_event_id: Option<i64>,
    pub signal: String,
    pub value: String,
    pub source: String,
    pub confidence: f64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub metadata: Option<Value>,
}

/// Separate local opt-in toggle (`training_trace_capture_enabled` or `VOX_TRAINING_CAPTURE=1`).
#[must_use]
pub fn is_training_capture_enabled(state: &ServerState) -> bool {
    state.orchestrator_config.training_trace_capture_enabled
        || matches!(
            std::env::var("VOX_TRAINING_CAPTURE").as_deref(),
            Ok("1" | "true" | "TRUE" | "yes")
        )
}

#[must_use]
pub fn harness_git_sha() -> &'static str {
    HARNESS_GIT_SHA
        .get_or_init(|| {
            if let Some(sha) = option_env!("VOX_GIT_SHA").filter(|s| !s.trim().is_empty()) {
                return sha.trim().to_string();
            }
            if let Ok(sha) = std::env::var("VOX_GIT_SHA")
                && !sha.trim().is_empty()
            {
                return sha.trim().to_string();
            }
            let cwd = std::env::current_dir().unwrap_or_else(|_| std::path::PathBuf::from("."));
            crate::git_exec::GitExec::new(cwd)
                .run_blocking(&["rev-parse", "--short", "HEAD"])
                .ok()
                .map(|o| o.stdout.trim().to_string())
                .filter(|s| !s.is_empty())
                .unwrap_or_else(|| "unknown".to_string())
        })
        .as_str()
}

/// Store large redacted text once in `VoxDb` CAS (`trace_blob`), returning a compact reference
/// (`cas_ref`, `blake3`, `bytes`, `preview`), or inline JSON string when under threshold.
pub async fn store_large_text_or_inline(db: &vox_db::VoxDb, raw: &str) -> Value {
    let redacted = vox_redact::redact_owned(raw);
    if redacted.len() < CAS_INLINE_THRESHOLD_BYTES {
        return Value::String(redacted);
    }
    let blake3_hex = vox_orchestrator::compute_context_blake3(&redacted).0;
    let preview: String = redacted.chars().take(160).collect();
    if let Ok(cas_hash) = db.store("trace_blob", redacted.as_bytes()).await {
        json!({
            "cas_ref": cas_hash,
            "blake3": blake3_hex,
            "bytes": redacted.len(),
            "preview": preview,
        })
    } else {
        json!({
            "blake3": blake3_hex,
            "bytes": redacted.len(),
            "preview": preview,
        })
    }
}

/// Append one redacted `vox.trace_event.v1` row to `agent_session_events` when local opt-in
/// capture is enabled and the session is non-ephemeral.
#[allow(clippy::too_many_arguments)]
pub async fn emit_trace_event(
    state: &ServerState,
    session_id: &str,
    turn_id: Option<&str>,
    trace_id: Option<&str>,
    seq: Option<i64>,
    parent_event_id: Option<i64>,
    actor: &str,
    event_type: &str,
    payload: Value,
) -> Option<i64> {
    if !is_training_capture_enabled(state)
        || session_id.trim().is_empty()
        || session_id.starts_with("ephemeral")
        || session_id.starts_with("temp-")
        || session_id.contains(":ephemeral")
    {
        return None;
    }
    let db = state.db.as_ref()?;
    let redacted_payload = vox_redact::redact_args(&payload);
    let payload_json = serde_json::to_string(&redacted_payload).ok()?;

    db.append_trace_event(&vox_db::TraceEventWrite {
        session_id,
        event_type,
        payload_json: &payload_json,
        turn_id,
        trace_id,
        seq,
        schema_version: Some(TRACE_SCHEMA_VERSION),
        redaction_version: Some(vox_redact::REDACTION_VERSION),
        consent_tier: Some(TRACE_CONSENT_TIER),
        actor: Some(actor),
        parent_event_id,
    })
    .await
    .ok()
}

/// Append a `label` event referencing an earlier trace event (`TRACE-04`).
pub async fn emit_trace_label(
    state: &ServerState,
    session_id: &str,
    turn_id: Option<&str>,
    trace_id: Option<&str>,
    actor: &str,
    label: TraceLabel,
) -> Option<i64> {
    emit_trace_label_seq(state, session_id, turn_id, trace_id, None, actor, label).await
}

/// Append a `label` event with an explicit monotonic `seq` inside an active turn.
pub async fn emit_trace_label_seq(
    state: &ServerState,
    session_id: &str,
    turn_id: Option<&str>,
    trace_id: Option<&str>,
    seq: Option<i64>,
    actor: &str,
    label: TraceLabel,
) -> Option<i64> {
    let payload = json!({
        "target_event_id": label.target_event_id,
        "signal": label.signal,
        "value": label.value,
        "source": label.source,
        "confidence": label.confidence,
        "metadata": label.metadata,
    });
    emit_trace_event(
        state,
        session_id,
        turn_id,
        trace_id,
        seq,
        label.target_event_id,
        actor,
        "label",
        payload,
    )
    .await
}

/// Append a user thumbs up/down feedback label for a session event (`TRACE-04`).
pub async fn emit_thumbs_label(
    state: &ServerState,
    session_id: &str,
    target_event_id: Option<i64>,
    thumbs_up: bool,
    comment: Option<&str>,
) -> Option<i64> {
    emit_trace_label(
        state,
        session_id,
        None,
        None,
        "user",
        TraceLabel {
            target_event_id,
            signal: "thumbs".to_string(),
            value: if thumbs_up { "up" } else { "down" }.to_string(),
            source: "user_thumbs".to_string(),
            confidence: 1.0,
            metadata: comment.map(|c| json!({ "comment": c })),
        },
    )
    .await
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;
    use wiremock::matchers::method;
    use wiremock::{Mock, MockServer, ResponseTemplate};

    #[tokio::test]
    async fn capture_off_by_default_writes_zero_trace_events() {
        let db = Arc::new(
            vox_db::VoxDb::connect(vox_db::DbConfig::Memory)
                .await
                .expect("db"),
        );
        let state = ServerState::new_test()
            .await
            .with_db_initialized(db.clone())
            .await;
        assert!(!state.orchestrator_config.training_trace_capture_enabled);

        let emitted = emit_trace_event(
            &state,
            "sess-off",
            Some("t1"),
            Some("tr1"),
            Some(0),
            None,
            "user",
            "user_msg",
            json!({"content": "hi"}),
        )
        .await;
        assert!(emitted.is_none());
        assert!(
            db.load_trace_events_for_session("sess-off")
                .await
                .expect("load")
                .is_empty()
        );
    }

    #[tokio::test]
    #[allow(clippy::await_holding_lock)] // serializes env mutations under crate-wide CHAT_MESSAGE_ENV_LOCK
    async fn voxlocal_turn_emits_linked_events_provenance_cas_redaction_and_zero_upload_spool() {
        let _env_guard = crate::chat_tools::chat::agent_loop::CHAT_MESSAGE_ENV_LOCK
            .lock()
            .expect("env lock");
        let server = MockServer::start().await;
        Mock::given(method("POST"))
            .respond_with(ResponseTemplate::new(200).set_body_json(json!({
                "id": "c1",
                "model": "vox-mens-harness-4b",
                "choices": [{
                    "index": 0,
                    "finish_reason": "tool_calls",
                    "message": {
                        "role": "assistant",
                        "content": "",
                        "tool_calls": [{
                            "id": "call-trace-1",
                            "type": "function",
                            "function": {
                                "name": "vox_list_files",
                                "arguments": "{}"
                            }
                        }]
                    }
                }],
                "usage": { "prompt_tokens": 50, "completion_tokens": 12, "total_tokens": 62 }
            })))
            .up_to_n_times(1)
            .mount(&server)
            .await;
        Mock::given(method("POST"))
            .respond_with(ResponseTemplate::new(200).set_body_json(json!({
                "id": "c2",
                "model": "vox-mens-harness-4b",
                "choices": [{
                    "index": 0,
                    "finish_reason": "stop",
                    "message": {
                        "role": "assistant",
                        "content": "Completed tool check cleanly."
                    }
                }],
                "usage": { "prompt_tokens": 60, "completion_tokens": 8, "total_tokens": 68 }
            })))
            .mount(&server)
            .await;

        let prev_ep = std::env::var("VOX_LOCAL_ENDPOINT").ok();
        let prev_adapter = std::env::var("VOX_MENS_ADAPTER_DIGEST").ok();
        #[allow(unsafe_code)]
        unsafe {
            std::env::set_var("VOX_LOCAL_ENDPOINT", server.uri());
            std::env::set_var("VOX_MENS_ADAPTER_DIGEST", "sha256:mens-adapter-test-1");
        }

        let db = Arc::new(
            vox_db::VoxDb::connect(vox_db::DbConfig::Memory)
                .await
                .expect("db"),
        );
        let mut state = ServerState::new_test()
            .await
            .with_db_initialized(db.clone())
            .await;
        state.orchestrator_config.training_trace_capture_enabled = true;
        state.orchestrator_config.operations_capture_enabled = true;

        let spec = vox_orchestrator::models::ModelSpec {
            id: "vox-mens-harness-4b".into(),
            canonical_slug: "vox-mens-harness-4b".into(),
            provider: "voxlocal".into(),
            provider_type: vox_orchestrator::models::ProviderType::VoxLocal,
            max_tokens: 32_768,
            cost_per_1k: 0.0,
            cost_per_1k_input: 0.0,
            cost_per_1k_output: 0.0,
            is_free: true,
            observed_cost_per_1k: None,
            strengths: vec![],
            capabilities: Default::default(),
            cache_creation_cost_per_1k: 0.0,
            cache_read_cost_per_1k: 0.0,
            supports_prompt_caching: true,
            pricing_source: vox_orchestrator::models::spec::PricingSource::UserConfig,
            supported_parameters: vec![],
        };
        let cfg = crate::chat_tools::chat::agent_loop::model_spec_to_llm_config(&spec)
            .expect("voxlocal config");

        let large_sys = format!(
            "STATIC SYSTEM PROMPT:\n{}",
            "policy rule line. ".repeat(180)
        );
        let seeded_secret = ["sk-proj-", "TraceSecretToken1234567890abcdef"].concat();
        let user_prompt = format!("Inspect repo using token {seeded_secret}");

        let _outcome = crate::chat_tools::chat::agent_loop::run_agent_turn(
            &state,
            Some("trace-voxlocal-sess"),
            vec![],
            large_sys,
            user_prompt,
            None,
            None,
            cfg,
            crate::chat_tools::chat::agent_loop::DEFAULT_MAX_ITERATIONS,
            false,
        )
        .await
        .expect("agent turn completes");

        #[allow(unsafe_code)]
        unsafe {
            match prev_ep {
                Some(v) => std::env::set_var("VOX_LOCAL_ENDPOINT", v),
                None => std::env::remove_var("VOX_LOCAL_ENDPOINT"),
            }
            match prev_adapter {
                Some(v) => std::env::set_var("VOX_MENS_ADAPTER_DIGEST", v),
                None => std::env::remove_var("VOX_MENS_ADAPTER_DIGEST"),
            }
        }

        // Allow fire-and-forget spawn_capture_linked task to settle.
        tokio::time::sleep(std::time::Duration::from_millis(80)).await;

        let rows = db
            .load_trace_events_for_session("trace-voxlocal-sess")
            .await
            .expect("load trace events");
        let kinds: Vec<&str> = rows.iter().map(|r| r.event_type.as_str()).collect();
        for required in [
            "user_msg",
            "llm_request",
            "llm_response",
            "tool_call",
            "tool_result",
            "turn_end",
        ] {
            assert!(
                kinds.contains(&required),
                "missing trace event '{required}' in {kinds:?}"
            );
        }

        // Linked IDs + monotonic seq + envelope stamps
        let turn_id = rows[0].turn_id.clone().expect("turn_id");
        let trace_id = rows[0].trace_id.clone().expect("trace_id");
        let mut prev_seq = -1i64;
        for row in &rows {
            assert_eq!(row.schema_version.as_deref(), Some(TRACE_SCHEMA_VERSION));
            assert_eq!(
                row.redaction_version.as_deref(),
                Some(vox_redact::REDACTION_VERSION)
            );
            assert_eq!(row.consent_tier.as_deref(), Some(TRACE_CONSENT_TIER));
            assert_eq!(row.turn_id.as_deref(), Some(turn_id.as_str()));
            assert_eq!(row.trace_id.as_deref(), Some(trace_id.as_str()));
            let seq = row.seq.expect("seq present");
            assert!(seq > prev_seq, "seq must increase monotonically");
            prev_seq = seq;
            assert!(
                !row.payload_json.contains(&seeded_secret),
                "secret must be redacted on write: {}",
                row.payload_json
            );
        }

        // Large prompt stored once by CAS digest on iteration 0 and not duplicated on iteration 1
        let reqs: Vec<&vox_db::TraceEventRow> = rows
            .iter()
            .filter(|r| r.event_type == "llm_request")
            .collect();
        assert_eq!(reqs.len(), 2);
        let req0: Value = serde_json::from_str(&reqs[0].payload_json).expect("req0");
        let req1: Value = serde_json::from_str(&reqs[1].payload_json).expect("req1");
        assert!(
            req0["system_prompt_ref"]["cas_ref"].is_string(),
            "large prompt must use CAS ref on iter 0: {req0}"
        );
        assert!(
            req1.get("system_prompt_ref").is_none() || req1["system_prompt_ref"].is_null(),
            "iteration 1 must not duplicate large system prompt"
        );

        // Provenance fields on llm_response
        let resp0 = rows
            .iter()
            .find(|r| r.event_type == "llm_response")
            .expect("llm_response");
        let resp0_json: Value = serde_json::from_str(&resp0.payload_json).expect("resp0 json");
        let prov = &resp0_json["provenance"];
        assert_eq!(prov["model_id"], json!("vox-mens-harness-4b"));
        assert_eq!(prov["provider"], json!("voxlocal"));
        assert_eq!(
            prov["mens_adapter_digest"],
            json!("sha256:mens-adapter-test-1")
        );
        assert!(prov["system_prompt_digest"].is_string());
        assert!(prov["tool_catalog_digest"].is_string());
        assert!(prov["harness_git_sha"].is_string());

        // agent_operations carries turn_id + tool_call_id
        let op_links = db
            .load_agent_operation_trace_links_for_session("trace-voxlocal-sess")
            .await
            .expect("query agent_operations links");
        let (linked_turn_id, linked_call_id) = op_links
            .first()
            .expect("agent_operations row linked to turn");
        assert_eq!(linked_turn_id.as_deref(), Some(turn_id.as_str()));
        assert_eq!(linked_call_id.as_deref(), Some("call-trace-1"));

        // Telemetry upload spool must NEVER receive trace content
        let spool = db.list_telemetry_upload_spool().await.expect("list spool");
        assert!(
            spool.is_empty(),
            "trace content must never enter telemetry_upload_spool: {spool:?}"
        );
    }

    #[tokio::test]
    async fn all_late_feedback_label_sources_append_label_events() {
        let db = Arc::new(
            vox_db::VoxDb::connect(vox_db::DbConfig::Memory)
                .await
                .expect("db"),
        );
        let mut state = ServerState::new_test()
            .await
            .with_db_initialized(db.clone())
            .await;
        state.orchestrator_config.training_trace_capture_enabled = true;

        let sid = "sess-labels-all";
        let target_id = emit_trace_event(
            &state,
            sid,
            Some("t1"),
            Some("tr1"),
            Some(0),
            None,
            "assistant",
            "llm_response",
            json!({"content": "draft"}),
        )
        .await;
        assert!(target_id.is_some());

        let _ = emit_thumbs_label(&state, sid, target_id, false, Some("missed edge case")).await;
        for (signal, value, source) in [
            ("reask_resolution", "negative", "reask_detector"),
            ("tool_error", "negative", "tool_dispatch"),
            ("verification_failed", "negative", "post_verification"),
            ("oplog_undone", "negative", "oplog_undo"),
            ("feedback_overrule", "overrule", "feedback_store"),
            ("turn_cancelled", "negative", "user_cancel"),
            ("auto_dpo_repair", "positive", "live_harness_auto_repair"),
        ] {
            let id = emit_trace_label(
                &state,
                sid,
                Some("t1"),
                Some("tr1"),
                "harness",
                TraceLabel {
                    target_event_id: target_id,
                    signal: signal.to_string(),
                    value: value.to_string(),
                    source: source.to_string(),
                    confidence: 0.95,
                    metadata: None,
                },
            )
            .await;
            assert!(id.is_some(), "expected label row for {signal}");
        }

        let rows = db.load_trace_events_for_session(sid).await.expect("load");
        let signals: Vec<String> = rows
            .iter()
            .filter(|r| r.event_type == "label")
            .filter_map(|r| serde_json::from_str::<Value>(&r.payload_json).ok())
            .filter_map(|v| v["signal"].as_str().map(str::to_string))
            .collect();
        for expected in [
            "thumbs",
            "reask_resolution",
            "tool_error",
            "verification_failed",
            "oplog_undone",
            "feedback_overrule",
            "turn_cancelled",
            "auto_dpo_repair",
        ] {
            assert!(
                signals.iter().any(|s| s == expected),
                "missing label signal '{expected}' in {signals:?}"
            );
        }
    }
}
