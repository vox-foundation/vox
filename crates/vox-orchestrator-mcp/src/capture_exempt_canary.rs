//! Canary sweep for [`crate::capture_exempt`] (664-04, test-only).
//!
//! The sweep reads every user table (every row, every column as text) and every file in
//! the dogfood trace directory and reports where a needle was found. It carries a positive
//! control: a registered read-only tool's canary must be found, otherwise the sweep is blind.

use crate::server_state::ServerState;

fn q(ident: &str) -> String {
    format!("\"{}\"", ident.replace('"', "\"\""))
}

/// The tables and files holding any of `needles` (empty when nothing leaked).
///
/// Panics on a table it cannot read: a sweep that skips what it cannot see proves nothing.
pub async fn sweep(state: &ServerState, needles: &[&str]) -> Vec<String> {
    let mut hits = Vec::new();
    if let Some(db) = state.db.as_ref() {
        let mut tables = Vec::new();
        let mut rows = db
            .connection()
            .query(
                "SELECT name FROM sqlite_master WHERE type='table' AND name NOT LIKE 'sqlite_%'",
                (),
            )
            .await
            .expect("list tables");
        while let Some(r) = rows.next().await.expect("table row") {
            tables.push(r.get::<String>(0).expect("table name"));
        }
        for table in tables {
            let mut cols = Vec::new();
            let mut info = db
                .connection()
                .query(format!("PRAGMA table_info({})", q(&table)), ())
                .await
                .unwrap_or_else(|e| panic!("table_info {table}: {e}"));
            while let Some(r) = info.next().await.expect("column row") {
                cols.push(r.get::<String>(1).expect("column name"));
            }
            if cols.is_empty() {
                continue;
            }
            let select = cols
                .iter()
                .map(|c| format!("CAST({} AS TEXT)", q(c)))
                .collect::<Vec<_>>()
                .join(", ");
            let mut data = db
                .connection()
                .query(format!("SELECT {select} FROM {}", q(&table)), ())
                .await
                .unwrap_or_else(|e| panic!("read {table}: {e}"));
            'table: while let Some(r) = data.next().await.expect("data row") {
                for (i, col) in cols.iter().enumerate() {
                    let cell = r
                        .get::<Option<String>>(i)
                        .unwrap_or_else(|e| panic!("cell {table}.{col}: {e}"))
                        .unwrap_or_default();
                    if needles.iter().any(|n| cell.contains(n)) {
                        hits.push(format!("table:{table}"));
                        break 'table;
                    }
                }
            }
        }
    }
    if let Some(dir) = state
        .dogfood_trace_path_for("x")
        .and_then(|p| p.parent().map(std::path::Path::to_path_buf))
    {
        let mut stack = vec![dir];
        while let Some(d) = stack.pop() {
            let Ok(rd) = std::fs::read_dir(&d) else {
                continue;
            };
            for e in rd.flatten() {
                let p = e.path();
                if p.is_dir() {
                    stack.push(p);
                } else if let Ok(bytes) = std::fs::read(&p) {
                    let text = String::from_utf8_lossy(&bytes);
                    if needles.iter().any(|n| text.contains(n)) {
                        hits.push(format!("file:{}", p.file_name().unwrap().to_string_lossy()));
                    }
                }
            }
        }
    }
    hits.sort();
    hits.dedup();
    hits
}

#[cfg(test)]
#[allow(unsafe_code, reason = "test-only set_var, serialized via #[serial]")]
pub(crate) mod tests {
    use super::*;
    use crate::capture_exempt::CAPTURE_EXEMPT_TOOLS;
    use serde_json::json;
    use serial_test::serial;
    use std::sync::Arc;

    const EXEMPT_CANARY: &str = "ZQXCANARYEXEMPT7731";
    pub(crate) const CONTROL_CANARY: &str = "ZQXCANARYCONTROL4410";

    /// Points `VOX_DOGFOOD_TRACE_PATH` at a temp dir; restores it on drop.
    pub(crate) struct TraceDirGuard {
        prev: Option<String>,
        _dir: tempfile::TempDir,
    }

    impl TraceDirGuard {
        pub(crate) fn set() -> Self {
            let dir = tempfile::tempdir().expect("tempdir");
            let prev = std::env::var("VOX_DOGFOOD_TRACE_PATH").ok();
            unsafe { std::env::set_var("VOX_DOGFOOD_TRACE_PATH", dir.path()) };
            vox_config::snapshot::bump(&["VOX_DOGFOOD_TRACE_PATH"]);
            Self { prev, _dir: dir }
        }
    }

    impl Drop for TraceDirGuard {
        fn drop(&mut self) {
            unsafe {
                match &self.prev {
                    Some(v) => std::env::set_var("VOX_DOGFOOD_TRACE_PATH", v),
                    None => std::env::remove_var("VOX_DOGFOOD_TRACE_PATH"),
                }
            }
            vox_config::snapshot::bump(&["VOX_DOGFOOD_TRACE_PATH"]);
        }
    }

    pub(crate) async fn capturing_state() -> ServerState {
        let db = Arc::new(
            vox_db::VoxDb::connect(vox_db::DbConfig::Memory)
                .await
                .expect("db"),
        );
        let mut state = ServerState::new_test().await.with_db_initialized(db).await;
        state.orchestrator_config.operations_capture_enabled = true;
        state.orchestrator_config.training_trace_capture_enabled = true;
        state
    }

    /// Wait until the fire-and-forget capture row for `tool` is visible (bounded), then settle.
    pub(crate) async fn wait_for_operation(state: &ServerState, tool: &str) {
        for _ in 0..40 {
            if operation_rows_for(state, tool).await > 0 {
                break;
            }
            tokio::time::sleep(std::time::Duration::from_millis(50)).await;
        }
        tokio::time::sleep(std::time::Duration::from_millis(200)).await;
    }

    pub(crate) async fn operation_rows_for(state: &ServerState, tool: &str) -> usize {
        let db = state.db.as_ref().expect("db");
        db.list_recent_operations(500)
            .await
            .unwrap_or_default()
            .iter()
            .filter(|o| o.tool_name == tool)
            .count()
    }

    fn draft_like_args(canary: &str) -> serde_json::Value {
        json!({
            "session_id": "canary-sess",
            "kind": "live_ghost",
            "draft": format!("my draft {canary}"),
            "context": format!("assistant said {canary}"),
            "text": canary,
        })
    }

    #[tokio::test]
    #[serial]
    async fn exempt_calls_leave_no_canary_in_any_table_or_trace_file_and_the_control_is_seen() {
        let _trace = TraceDirGuard::set();
        let state = capturing_state().await;

        for tool in CAPTURE_EXEMPT_TOOLS {
            let _ = crate::dispatch::handle_tool_call(&state, tool, draft_like_args(EXEMPT_CANARY))
                .await;
        }
        let control_args = json!({"session_id": "canary-sess", "note": CONTROL_CANARY});
        let _ =
            crate::dispatch::handle_tool_call(&state, "vox_chat_stream_cancel", control_args).await;
        wait_for_operation(&state, "vox_chat_stream_cancel").await;

        // Positive control: the same sweep must see the control tool's canary.
        let control_hits = sweep(&state, &[CONTROL_CANARY]).await;
        assert!(
            control_hits.iter().any(|h| h == "table:agent_operations"),
            "the sweep is blind: control canary not found in agent_operations, got {control_hits:?}"
        );

        let leaks = sweep(&state, &[EXEMPT_CANARY]).await;
        assert!(leaks.is_empty(), "exempt canary leaked into {leaks:?}");
        for tool in CAPTURE_EXEMPT_TOOLS {
            assert_eq!(
                operation_rows_for(&state, tool).await,
                0,
                "{tool} left an agent_operations row"
            );
        }
    }

    fn tool_call_response(
        call_id: &str,
        tool: &str,
        args: &serde_json::Value,
    ) -> serde_json::Value {
        json!({
            "id": "c1", "model": "vox-mens-harness-4b",
            "choices": [{"index": 0, "finish_reason": "tool_calls", "message": {
                "role": "assistant", "content": "",
                "tool_calls": [{"id": call_id, "type": "function",
                    "function": {"name": tool, "arguments": args.to_string()}}]}}],
            "usage": {"prompt_tokens": 5, "completion_tokens": 5, "total_tokens": 10}
        })
    }

    fn stop_response() -> serde_json::Value {
        json!({
            "id": "c2", "model": "vox-mens-harness-4b",
            "choices": [{"index": 0, "finish_reason": "stop",
                "message": {"role": "assistant", "content": "done"}}],
            "usage": {"prompt_tokens": 5, "completion_tokens": 5, "total_tokens": 10}
        })
    }

    /// The agent loop's `tool_call` and `tool_result` trace events (training trace capture on by
    /// default in this state) must not carry an exempt tool's arguments, while a control tool's
    /// arguments reach the same table, so the sweep is shown able to see the loop's trace.
    #[tokio::test]
    #[serial]
    #[allow(clippy::await_holding_lock)] // serializes env mutations under the crate-wide chat env lock
    async fn the_agent_loop_trace_keeps_exempt_arguments_out_and_the_control_in() {
        use wiremock::matchers::method;
        use wiremock::{Mock, MockServer, ResponseTemplate};
        let _env = crate::chat_tools::chat::agent_loop::CHAT_MESSAGE_ENV_LOCK
            .lock()
            .expect("env lock");
        let _trace = TraceDirGuard::set();
        let server = MockServer::start().await;
        let exempt_args = draft_like_args(EXEMPT_CANARY);
        let control_args = json!({"session_id": "canary-loop", "note": CONTROL_CANARY});
        for body in [
            tool_call_response("call-x", "vox_predict_complete", &exempt_args),
            stop_response(),
            tool_call_response("call-c", "vox_chat_stream_cancel", &control_args),
            stop_response(),
        ] {
            Mock::given(method("POST"))
                .respond_with(ResponseTemplate::new(200).set_body_json(body))
                .up_to_n_times(1)
                .mount(&server)
                .await;
        }
        let prev_ep = std::env::var("VOX_LOCAL_ENDPOINT").ok();
        unsafe { std::env::set_var("VOX_LOCAL_ENDPOINT", server.uri()) };

        let state = capturing_state().await;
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
        for sid in ["canary-loop-a", "canary-loop-b"] {
            crate::chat_tools::chat::agent_loop::run_agent_turn(
                &state,
                Some(sid),
                vec![],
                "system".to_string(),
                "hello".to_string(),
                None,
                None,
                cfg.clone(),
                crate::chat_tools::chat::agent_loop::DEFAULT_MAX_ITERATIONS,
                false,
            )
            .await
            .expect("agent turn completes");
        }
        unsafe {
            match prev_ep {
                Some(v) => std::env::set_var("VOX_LOCAL_ENDPOINT", v),
                None => std::env::remove_var("VOX_LOCAL_ENDPOINT"),
            }
        }
        tokio::time::sleep(std::time::Duration::from_millis(300)).await;

        let control = sweep(&state, &[CONTROL_CANARY]).await;
        assert!(
            control.iter().any(|h| h == "table:agent_session_events"),
            "the sweep cannot see the loop trace: control not in agent_session_events, got {control:?}"
        );
        let leaks = sweep(&state, &[EXEMPT_CANARY]).await;
        assert!(leaks.is_empty(), "exempt canary leaked into {leaks:?}");
        let rows = state
            .db
            .as_ref()
            .expect("db")
            .load_trace_events_for_session("canary-loop-a")
            .await
            .expect("trace rows");
        assert!(
            rows.iter()
                .any(|r| r.event_type == "tool_call"
                    && r.payload_json.contains("vox_predict_complete")),
            "the exempt tool call must still be traced by name: {:?}",
            rows.iter().map(|r| &r.event_type).collect::<Vec<_>>()
        );
    }

    /// Same sweep, now through the REGISTERED tool: a canary draft and a canary assistant turn in
    /// the session history go in; no table or trace file may gain either, and no operation row
    /// may exist for the tool, while the control tool's canary is still seen.
    #[tokio::test]
    #[serial]
    async fn the_registered_prediction_tool_leaves_no_canary_and_no_operation_row() {
        const HISTORY_CANARY: &str = "ZQXCANARYHISTORY9052";
        let _trace = TraceDirGuard::set();
        let state = capturing_state().await;
        let sid = "canary-pred-sess";
        {
            let entry = crate::chat_tools::params::ChatTranscriptEntry {
                id: "a-1".into(),
                role: "assistant".into(),
                content: format!("The plan is ready. {HISTORY_CANARY}"),
                timestamp: 1,
                context_files: vec![],
                model_used: None,
                tokens: None,
                thought_signature: None,
                edited_at: None,
            };
            let json = serde_json::to_string(&vec![entry]).expect("history json");
            let ctx = state.orchestrator.context_handle();
            let ctx = ctx.write().expect("context write lock");
            ctx.set(
                vox_orchestrator::AgentId(0),
                &format!("chat_history:{sid}"),
                &json,
                0,
            );
        }
        // Whatever the seeding itself wrote (if anything) is the baseline for the history canary.
        let baseline = sweep(&state, &[HISTORY_CANARY]).await;

        let args = json!({"session_id": sid, "kind": "live_ghost",
            "draft": format!("draft {EXEMPT_CANARY}")});
        let out = crate::dispatch::handle_tool_call(&state, "vox_predict_complete", args)
            .await
            .expect("the registered tool answers");
        assert!(
            out.contains("refused"),
            "production hooks are closed, so the result is a refusal: {out}"
        );
        let control_args = json!({"session_id": "canary-sess", "note": CONTROL_CANARY});
        let _ =
            crate::dispatch::handle_tool_call(&state, "vox_chat_stream_cancel", control_args).await;
        wait_for_operation(&state, "vox_chat_stream_cancel").await;

        let control = sweep(&state, &[CONTROL_CANARY]).await;
        assert!(
            control.iter().any(|h| h == "table:agent_operations"),
            "the sweep is blind: {control:?}"
        );
        let leaks = sweep(&state, &[EXEMPT_CANARY]).await;
        assert!(leaks.is_empty(), "draft canary leaked into {leaks:?}");
        assert_eq!(
            sweep(&state, &[HISTORY_CANARY]).await,
            baseline,
            "the tool wrote the history canary somewhere new"
        );
        assert_eq!(operation_rows_for(&state, "vox_predict_complete").await, 0);
    }
}
