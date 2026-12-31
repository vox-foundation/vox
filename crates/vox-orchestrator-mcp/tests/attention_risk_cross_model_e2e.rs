//! End-to-end zero-egress proof for attention budgeting, risk/oversight gating,
//! autonomous anti-pester continuation replies, `FLOOR-04`, `REV-<task_id>`, and
//! Q&A/A2A operator mediation across 3 distinct model/provider shapes.

use std::net::SocketAddr;
use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use axum::extract::State;
use axum::http::HeaderMap;
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Json, Router};
use serde_json::{Value, json};
use tokio::net::TcpListener;
use vox_db::{DbConfig, VoxDb};
use vox_orchestrator::models::{
    ModelCapabilities, ModelSpec, PricingSource, ProviderType, StrengthTag,
};
use vox_orchestrator::oversight::{BackgroundTaskOversightStamp, OversightLevel};
use vox_orchestrator::{CorrelationId, FileAffinity, TaskPriority, TaskStatus};
use vox_orchestrator_mcp::caller_role::{with_human_remote_operator, with_untrusted_external_mcp};
use vox_orchestrator_mcp::{ServerState, handle_tool_call, handle_tool_call_with_mode};

const STACK: usize = 32 * 1024 * 1024;
const OPENROUTER_MODEL: &str = "openrouter/test-frontier";
const VOXLOCAL_MODEL: &str = "mens/qwen3-coder-local";
const ANTHROPIC_MODEL: &str = "anthropic/claude-sonnet-4-6";

struct EnvGuard(Vec<(String, Option<String>)>, &'static [&'static str]);

#[allow(unsafe_code)]
impl EnvGuard {
    fn set(&mut self, k: &str, v: &str) {
        if !self.0.iter().any(|(key, _)| key == k) {
            self.0.push((k.into(), std::env::var(k).ok()));
        }
        // SAFETY: single test function owns these process env vars.
        unsafe { std::env::set_var(k, v) };
    }
}

#[allow(unsafe_code)]
impl Drop for EnvGuard {
    fn drop(&mut self) {
        for (k, prev) in self.0.drain(..).rev() {
            // SAFETY: restores process env captured in `EnvGuard::set`.
            unsafe {
                match prev {
                    Some(v) => std::env::set_var(&k, v),
                    None => std::env::remove_var(&k),
                }
            }
        }
        vox_config::snapshot::bump(self.1);
    }
}

fn init_temp_repo(dir: &Path) {
    let exec = vox_orchestrator_mcp::git_exec::GitExec::new(dir);
    let git = |a: &[&str]| {
        exec.run_blocking(a).expect("git");
    };
    git(&["init", "-b", "main"]);
    std::fs::create_dir_all(dir.join("src")).expect("mkdir src");
    std::fs::write(
        dir.join("src/demo.rs"),
        "pub fn greeting() -> &'static str {\n    \"hello\"\n}\n",
    )
    .expect("write demo.rs");
    std::fs::write(dir.join("src/note.txt"), "greeting=hello\n").expect("write note.txt");
    git(&["add", "."]);
    git(&[
        "-c",
        "user.name=Test",
        "-c",
        "user.email=test@vox.local",
        "commit",
        "-m",
        "init",
    ]);
}

fn mk_model(id: &str, provider: &str, provider_type: ProviderType, is_free: bool) -> ModelSpec {
    ModelSpec {
        id: id.into(),
        canonical_slug: id.into(),
        provider: provider.into(),
        provider_type,
        max_tokens: 32_000,
        cost_per_1k: if is_free { 0.0 } else { 0.001 },
        cost_per_1k_input: if is_free { 0.0 } else { 0.001 },
        cost_per_1k_output: if is_free { 0.0 } else { 0.001 },
        observed_cost_per_1k: None,
        cache_creation_cost_per_1k: 0.0,
        cache_read_cost_per_1k: 0.0,
        supports_prompt_caching: false,
        pricing_source: PricingSource::OpenRouter,
        is_free,
        strengths: vec![StrengthTag::Generalist, StrengthTag::Codegen],
        capabilities: ModelCapabilities {
            supports_native_tools: true,
            supports_tool_use: true,
            ..ModelCapabilities::default()
        },
        supported_parameters: vec![],
    }
}

fn msg_text(m: &Value) -> String {
    match &m["content"] {
        Value::String(s) => s.clone(),
        Value::Array(a) => a
            .iter()
            .filter_map(|p| p["text"].as_str())
            .collect::<Vec<_>>()
            .join("\n"),
        _ => String::new(),
    }
}

fn sse_text_response(model: &str, text: &str) -> Response {
    let payload = format!(
        "data: {}\n\ndata: [DONE]\n\n",
        json!({
            "id": "chatcmpl-sse",
            "model": model,
            "choices": [{
                "index": 0,
                "delta": { "role": "assistant", "content": text },
                "finish_reason": "stop"
            }],
            "usage": { "prompt_tokens": 12, "completion_tokens": 8 }
        })
    );
    ([("content-type", "text/event-stream")], payload).into_response()
}

fn sse_tool_call_response(model: &str, call_id: &str, name: &str, args_json: &str) -> Response {
    let payload = format!(
        "data: {}\n\ndata: {}\n\ndata: [DONE]\n\n",
        json!({
            "id": "chatcmpl-sse-tool",
            "model": model,
            "choices": [{
                "index": 0,
                "delta": {
                    "role": "assistant",
                    "tool_calls": [{
                        "index": 0,
                        "id": call_id,
                        "type": "function",
                        "function": { "name": name, "arguments": args_json }
                    }]
                },
                "finish_reason": null
            }]
        }),
        json!({
            "id": "chatcmpl-sse-tool",
            "model": model,
            "choices": [{
                "index": 0,
                "delta": {},
                "finish_reason": "tool_calls"
            }],
            "usage": { "prompt_tokens": 12, "completion_tokens": 8 }
        })
    );
    ([("content-type", "text/event-stream")], payload).into_response()
}

fn json_text_response(model: &str, text: &str) -> Response {
    Json(json!({
        "id": "chatcmpl-unary",
        "model": model,
        "choices": [{
            "index": 0,
            "message": { "role": "assistant", "content": text },
            "finish_reason": "stop"
        }],
        "usage": { "prompt_tokens": 12, "completion_tokens": 8 }
    }))
    .into_response()
}

fn json_tool_call_response(model: &str, call_id: &str, name: &str, args_json: &str) -> Response {
    Json(json!({
        "id": "chatcmpl-unary-tool",
        "model": model,
        "choices": [{
            "index": 0,
            "message": {
                "role": "assistant",
                "content": null,
                "tool_calls": [{
                    "id": call_id,
                    "type": "function",
                    "function": { "name": name, "arguments": args_json }
                }]
            },
            "finish_reason": "tool_calls"
        }],
        "usage": { "prompt_tokens": 12, "completion_tokens": 8 }
    }))
    .into_response()
}

#[derive(Default)]
struct MockLlmState {
    hits: AtomicUsize,
    rejected_write_hits: AtomicUsize,
    seen_auto_continuation: AtomicUsize,
}

async fn handle_models() -> Json<Value> {
    Json(json!({
        "object": "list",
        "data": [
            { "id": OPENROUTER_MODEL, "object": "model", "owned_by": "openrouter" },
            { "id": VOXLOCAL_MODEL, "object": "model", "owned_by": "voxlocal" },
            { "id": ANTHROPIC_MODEL, "object": "model", "owned_by": "anthropic" },
        ]
    }))
}

async fn handle_chat(
    State(st): State<Arc<MockLlmState>>,
    headers: HeaderMap,
    Json(body): Json<Value>,
) -> Response {
    st.hits.fetch_add(1, Ordering::SeqCst);
    let model = body["model"].as_str().unwrap_or(OPENROUTER_MODEL);
    let wants_sse = body["stream"].as_bool() == Some(true)
        || headers
            .get("accept")
            .and_then(|v| v.to_str().ok())
            .is_some_and(|s| s.to_ascii_lowercase().contains("text/event-stream"));
    let msgs = body["messages"]
        .as_array()
        .map(Vec::as_slice)
        .unwrap_or(&[]);
    let all_text: String = msgs
        .iter()
        .map(msg_text)
        .collect::<Vec<_>>()
        .join("\n---\n");
    let has_tool_result = msgs.iter().any(|m| m["role"] == "tool");
    let has_auto_cont = all_text.contains("[AUTONOMOUS CONTINUATION");
    if has_auto_cont {
        st.seen_auto_continuation.fetch_add(1, Ordering::SeqCst);
    }

    // Scenario 2: High-risk confirmation always stops immediately.
    if all_text.contains("HIGH_RISK_PESTER") {
        let reply = "Should I force push to main and drop the production table?";
        return if wants_sse {
            sse_text_response(model, reply)
        } else {
            json_text_response(model, reply)
        };
    }

    // Scenario 2: Rejected write tool call must suppress auto-reply retries on follow-up.
    if all_text.contains("REJECTED_WRITE_TEST") {
        st.rejected_write_hits.fetch_add(1, Ordering::SeqCst);
        if has_tool_result {
            let reply = "Understood, would you like me to try another edit?";
            return if wants_sse {
                sse_text_response(model, reply)
            } else {
                json_text_response(model, reply)
            };
        }
        let args = json!({
            "file_path": "src/demo.rs",
            "target_content": "\"hello\"",
            "replacement_code": "\"hi\""
        })
        .to_string();
        return if wants_sse {
            sse_tool_call_response(model, "call_edit_rej", "vox_apply_structured_edit", &args)
        } else {
            json_tool_call_response(model, "call_edit_rej", "vox_apply_structured_edit", &args)
        };
    }

    // Scenario 1: Pester -> [AUTONOMOUS CONTINUATION] -> tool call -> clean final answer.
    if has_tool_result {
        let final_text = "Updated greeting constant in src/demo.rs.";
        return if wants_sse {
            sse_text_response(model, final_text)
        } else {
            json_text_response(model, final_text)
        };
    }
    if has_auto_cont {
        return if wants_sse {
            sse_tool_call_response(model, "call_git_1", "vox_git_status", "{}")
        } else {
            json_tool_call_response(model, "call_git_1", "vox_git_status", "{}")
        };
    }
    let pester = "Would you like me to edit src/demo.rs and update the constant?";
    if wants_sse {
        sse_text_response(model, pester)
    } else {
        json_text_response(model, pester)
    }
}

async fn spawn_mock_llm() -> (SocketAddr, Arc<MockLlmState>, tokio::task::JoinHandle<()>) {
    let listener = TcpListener::bind("127.0.0.1:0").await.expect("bind LLM");
    let addr = listener.local_addr().expect("LLM addr");
    let st = Arc::new(MockLlmState::default());
    let app = Router::new()
        .route("/v1/models", get(handle_models))
        .route("/v1/chat/completions", post(handle_chat))
        .route("/chat/completions", post(handle_chat))
        .with_state(Arc::clone(&st));
    let handle = tokio::spawn(async move {
        let _ = axum::serve(listener, app).await;
    });
    (addr, st, handle)
}

async fn build_state(repo_root: &Path) -> ServerState {
    let db = Arc::new(VoxDb::connect(DbConfig::Memory).await.expect("memory db"));
    let mut state = ServerState::new_test().await.with_db_initialized(db).await;
    state.workspace_root = Some(repo_root.to_path_buf());
    state.repository.root = repo_root.to_path_buf();
    state.repository.git_root = Some(repo_root.to_path_buf());
    {
        let cfg_arc = state.orchestrator.config_handle();
        let mut cfg = vox_orchestrator::sync_lock::rw_write(&*cfg_arc);
        cfg.attention_enabled = true;
        cfg.attention_alert_threshold = 0.7;
        cfg.attention_interrupt_cost_ms = 23_250;
    }
    {
        let models_arc = state.orchestrator.models_handle();
        let mut reg = vox_orchestrator::sync_lock::rw_write(&*models_arc);
        reg.register(mk_model(
            OPENROUTER_MODEL,
            "openrouter",
            ProviderType::OpenRouter,
            false,
        ));
        reg.register(mk_model(
            VOXLOCAL_MODEL,
            "voxlocal",
            ProviderType::VoxLocal,
            true,
        ));
        reg.register(mk_model(
            ANTHROPIC_MODEL,
            "anthropic",
            ProviderType::Anthropic,
            false,
        ));
    }
    state
}

fn parse_tool_json(raw: &str) -> Value {
    serde_json::from_str(raw).unwrap_or_else(|e| panic!("invalid JSON: {e}: {raw}"))
}

#[test]
fn attention_risk_cross_model_and_orchestrator_e2e() {
    let handle = std::thread::Builder::new()
        .stack_size(STACK)
        .spawn(|| {
            let rt = tokio::runtime::Builder::new_multi_thread()
                .enable_all()
                .build()
                .expect("tokio rt");
            rt.block_on(async {
                let tmp = tempfile::tempdir().expect("tempdir");
                init_temp_repo(tmp.path());
                let (addr, llm_state, _srv) = spawn_mock_llm().await;
                let base = format!("http://{addr}");

                let mut env = EnvGuard(
                    Vec::new(),
                    &[
                        "OPENROUTER_BASE_URL",
                        "OPENROUTER_API_KEY",
                        "VOX_LOCAL_ENDPOINT",
                    ],
                );
                env.set("OPENROUTER_BASE_URL", &base);
                env.set("OPENROUTER_API_KEY", "sk-test-zero-egress");
                env.set("VOX_LOCAL_ENDPOINT", &base);
                vox_config::snapshot::bump(&[
                    "OPENROUTER_BASE_URL",
                    "OPENROUTER_API_KEY",
                    "VOX_LOCAL_ENDPOINT",
                ]);

                let state = build_state(tmp.path()).await;
                let bm = state.orchestrator.budget_manager_handle();

                // -----------------------------------------------------------------
                // Scenario 1: Cross-model anti-pester auto-reply + SSE parity
                // -----------------------------------------------------------------
                let cases: [(&str, &str, Option<&str>, bool); 3] = [
                    ("sess-openrouter", OPENROUTER_MODEL, None, true),
                    ("sess-voxlocal", VOXLOCAL_MODEL, None, false),
                    ("sess-anthropic", ANTHROPIC_MODEL, Some("reasoning"), true),
                ];
                for (sid, model_id, cog_profile, expect_sse_stream) in cases {
                    let withheld_before = state.feedback().withheld().len();
                    let needs_you_before = state.feedback().open_needs_you().len();
                    let cont_before = llm_state.seen_auto_continuation.load(Ordering::SeqCst);
                    let zero_ms_before = vox_orchestrator::sync_lock::rw_read(&*bm)
                        .attention_events_snapshot(200)
                        .iter()
                        .filter(|e| {
                            e.channel.as_deref() == Some("vox_chat_message")
                                && e.cost_ms == 0
                                && matches!(
                                    e.event_type,
                                    vox_orchestrator::AttentionEventType::PolicyProceedAuto
                                        | vox_orchestrator::AttentionEventType::PolicyDeferred
                                )
                        })
                        .count();

                    let mut args = json!({
                        "session_id": sid,
                        "prompt": "Fix the greeting constant in src/demo.rs",
                        "model_override": model_id,
                        "oversight_level": "relaxed",
                        "kb_scope": "off",
                    });
                    if let Some(cp) = cog_profile {
                        args["cognitive_profile"] = json!(cp);
                    }
                    let raw = with_human_remote_operator(handle_tool_call(
                        &state,
                        "vox_chat_message",
                        args,
                    ))
                    .await
                    .expect("chat_message");
                    let v = parse_tool_json(&raw);
                    assert_eq!(v["success"], true, "model {model_id}: {v}");
                    let reply = v["data"]["message"]["content"].as_str().unwrap_or_default();
                    assert_eq!(
                        reply, "Updated greeting constant in src/demo.rs.",
                        "model {model_id} final response must replace pester text"
                    );
                    assert!(
                        llm_state.seen_auto_continuation.load(Ordering::SeqCst) > cont_before,
                        "model {model_id} did not receive [AUTONOMOUS CONTINUATION]"
                    );
                    let withheld = state.feedback().withheld();
                    assert!(
                        withheld.len() > withheld_before,
                        "model {model_id} did not record suppressed pester in Withheld"
                    );
                    let last_withheld = withheld.last().expect("last withheld");
                    assert_eq!(last_withheld.scaled_cost_ms, 0);
                    assert_eq!(
                        last_withheld
                            .meta
                            .as_ref()
                            .and_then(|m| m.get("channel"))
                            .and_then(|v| v.as_str()),
                        Some("vox_chat_message"),
                        "model {model_id} withheld feedback must carry channel metadata"
                    );
                    assert_eq!(
                        last_withheld
                            .meta
                            .as_ref()
                            .and_then(|m| m.get("auto_steered"))
                            .and_then(|v| v.as_bool()),
                        Some(true),
                        "model {model_id} withheld feedback must mark auto_steered=true"
                    );
                    let evs = v["data"]["events"].as_array().cloned().unwrap_or_default();
                    assert!(
                        evs.iter().any(|e| {
                            e["kind"] == "pester_auto_steered"
                                && e["oversight_level"] == "relaxed"
                                && e["suppressed_count"].as_u64().unwrap_or(0) >= 1
                        }),
                        "model {model_id} must emit pester_auto_steered turn event, got {evs:?}"
                    );
                    assert_eq!(
                        state.feedback().open_needs_you().len(),
                        needs_you_before,
                        "model {model_id} must not add NeedsYou item for suppressed pester"
                    );
                    let zero_ms_after = vox_orchestrator::sync_lock::rw_read(&*bm)
                        .attention_events_snapshot(200)
                        .iter()
                        .filter(|e| {
                            e.channel.as_deref() == Some("vox_chat_message")
                                && e.cost_ms == 0
                                && matches!(
                                    e.event_type,
                                    vox_orchestrator::AttentionEventType::PolicyProceedAuto
                                        | vox_orchestrator::AttentionEventType::PolicyDeferred
                                )
                        })
                        .count();
                    assert!(
                        zero_ms_after > zero_ms_before,
                        "model {model_id} missing NEW 0ms PolicyProceedAuto/PolicyDeferred event"
                    );
                    if expect_sse_stream {
                        let streams = state.resumable_streams.lock();
                        let (buf, completed) =
                            streams.get(sid).expect("SSE resumable_streams entry");
                        assert!(*completed, "model {model_id} stream should be completed");
                        assert_eq!(
                            buf, "Updated greeting constant in src/demo.rs.",
                            "model {model_id} resumable stream must drop intermediate pester text"
                        );
                        drop(streams);
                        let reg = state.resumable_stream_registry.lock();
                        let (reg_text, _, last_seq) = reg.accumulated_snapshot(sid);
                        assert_eq!(
                            reg_text, "Updated greeting constant in src/demo.rs.",
                            "model {model_id} stream registry must drop intermediate pester text"
                        );
                        assert!(last_seq > 0, "model {model_id} stream registry seq > 0");
                        assert!(
                            !reg.is_generating(sid),
                            "model {model_id} stream registry must be finished"
                        );
                    }
                }

                // -----------------------------------------------------------------
                // Scenario 2: Strict/Relaxed file-edit gating, floor, HighRisk,
                //             FLOOR-04, and REV-<task_id>
                // -----------------------------------------------------------------
                let state_rej = state.clone();
                let hits_before_rej = llm_state.rejected_write_hits.load(Ordering::SeqCst);
                let cont_before_rej = llm_state.seen_auto_continuation.load(Ordering::SeqCst);
                let chat_task = tokio::spawn(async move {
                    with_human_remote_operator(handle_tool_call(
                        &state_rej,
                        "vox_chat_message",
                        json!({
                            "session_id": "sess-strict-rej",
                            "prompt": "REJECTED_WRITE_TEST edit src/demo.rs",
                            "model_override": OPENROUTER_MODEL,
                            "oversight_level": "strict",
                            "kb_scope": "off",
                        }),
                    ))
                    .await
                    .expect("strict chat")
                });
                let deadline = tokio::time::Instant::now() + std::time::Duration::from_secs(10);
                let mut parked_id = None;
                while tokio::time::Instant::now() < deadline {
                    let list = state.pending_approvals.list();
                    if let Some(item) = list
                        .iter()
                        .find(|a| a.tool == "vox_apply_structured_edit")
                    {
                        parked_id = Some(item.approval_id.clone());
                        break;
                    }
                    tokio::time::sleep(std::time::Duration::from_millis(20)).await;
                }
                let pid =
                    parked_id.expect("strict oversight_ask must park vox_apply_structured_edit");
                let rej_res = with_human_remote_operator(handle_tool_call(
                    &state,
                    "vox_resolve_approval",
                    json!({ "approval_id": pid, "outcome": "rejected" }),
                ))
                .await
                .expect("resolve rejected");
                assert_eq!(
                    parse_tool_json(&rej_res)["data"]["resolved"],
                    true,
                    "{rej_res}"
                );
                let rej_raw = chat_task.await.expect("join strict chat");
                let rej_v = parse_tool_json(&rej_raw);
                assert_eq!(rej_v["success"], true, "{rej_v}");
                assert!(
                    rej_v["data"]["message"]["content"]
                        .as_str()
                        .unwrap_or_default()
                        .contains("try another edit"),
                    "follow-up after rejected tool must stop and surface: {rej_v}"
                );
                assert_eq!(
                    llm_state.seen_auto_continuation.load(Ordering::SeqCst),
                    cont_before_rej,
                    "rejected write guard must suppress anti-pester auto-reply"
                );
                assert_eq!(
                    llm_state.rejected_write_hits.load(Ordering::SeqCst) - hits_before_rej,
                    2,
                    "expected exactly 2 LLM hits (tool call + stop after rejection)"
                );

                // Relaxed auto-approves normal file write, while .env floor still parks.
                // Use a non-.rs file so `apply_structured_edit` does not re-enter `vox-broker` via `cargo check`.
                let normal_res = with_untrusted_external_mcp(handle_tool_call_with_mode(
                    &state,
                    "vox_apply_structured_edit",
                    json!({
                        "file_path": "src/note.txt",
                        "target_content": "hello",
                        "replacement_code": "hello-auto"
                    }),
                    Some("accept_edits"),
                ))
                .await
                .expect("normal accept_edits");
                assert!(
                    !normal_res.contains("was not approved")
                        && parse_tool_json(&normal_res)["success"] == true,
                    "accept_edits must auto-approve and execute normal workspace file: {normal_res}"
                );
                assert!(
                    std::fs::read_to_string(tmp.path().join("src/note.txt"))
                        .expect("read note.txt")
                        .contains("hello-auto"),
                    "accept_edits must have mutated src/note.txt"
                );

                let state_floor = state.clone();
                let floor_task = tokio::spawn(async move {
                    with_untrusted_external_mcp(handle_tool_call_with_mode(
                        &state_floor,
                        "vox_apply_structured_edit",
                        json!({
                            "file_path": ".env",
                            "target_content": "A=1",
                            "replacement_code": "A=2"
                        }),
                        Some("accept_edits"),
                    ))
                    .await
                    .expect("floored accept_edits")
                });
                let deadline = tokio::time::Instant::now() + std::time::Duration::from_secs(10);
                let mut floor_pid = None;
                while tokio::time::Instant::now() < deadline {
                    if let Some(item) = state
                        .pending_approvals
                        .list()
                        .iter()
                        .find(|a| a.tool == "vox_apply_structured_edit")
                    {
                        floor_pid = Some(item.approval_id.clone());
                        break;
                    }
                    tokio::time::sleep(std::time::Duration::from_millis(20)).await;
                }
                let fpid = floor_pid.expect(".env write must still park under accept_edits");
                let _ = with_human_remote_operator(handle_tool_call(
                    &state,
                    "vox_resolve_approval",
                    json!({ "approval_id": fpid, "outcome": "rejected" }),
                ))
                .await
                .expect("reject .env");
                let floor_raw = floor_task.await.expect("join floor");
                assert!(floor_raw.contains("was not approved"), "{floor_raw}");

                // HighRiskConfirmation always stops even under Relaxed + exhausted budget,
                // and debits exactly once (no double debit with record_chat_attention).
                vox_orchestrator::sync_lock::rw_write(&*bm).init_attention(100);
                vox_orchestrator::sync_lock::rw_write(&*bm).add_questioning_attention_debit_ms(500);
                let cont_before_hr = llm_state.seen_auto_continuation.load(Ordering::SeqCst);
                let spent_before_hr = vox_orchestrator::sync_lock::rw_read(&*bm)
                    .attention_snapshot()
                    .spent_ms;
                let needs_before_hr = state.feedback().open_needs_you().len();
                let hr_raw = with_human_remote_operator(handle_tool_call(
                    &state,
                    "vox_chat_message",
                    json!({
                        "session_id": "sess-high-risk",
                        "prompt": "HIGH_RISK_PESTER update deployment",
                        "model_override": OPENROUTER_MODEL,
                        "oversight_level": "relaxed",
                        "kb_scope": "off",
                    }),
                ))
                .await
                .expect("high risk chat");
                let hr_v = parse_tool_json(&hr_raw);
                assert_eq!(hr_v["success"], true, "{hr_v}");
                assert!(
                    hr_v["data"]["message"]["content"]
                        .as_str()
                        .unwrap_or_default()
                        .contains("force push"),
                    "{hr_v}"
                );
                assert_eq!(
                    llm_state.seen_auto_continuation.load(Ordering::SeqCst),
                    cont_before_hr,
                    "HighRiskConfirmation must never auto-reply"
                );
                assert!(
                    vox_orchestrator::sync_lock::rw_read(&*bm)
                        .attention_snapshot()
                        .spent_ms
                        > spent_before_hr,
                    "HighRiskConfirmation must debit pilot attention once"
                );
                assert_eq!(
                    state.feedback().open_needs_you().len(),
                    needs_before_hr + 1,
                    "HighRiskConfirmation must register exactly one NeedsYou item"
                );

                // Plan mode must never trigger anti-pester auto-replies.
                let cont_before_plan = llm_state.seen_auto_continuation.load(Ordering::SeqCst);
                let plan_raw = with_human_remote_operator(handle_tool_call(
                    &state,
                    "vox_chat_message",
                    json!({
                        "session_id": "sess-plan-mode",
                        "prompt": "Fix the greeting constant in src/demo.rs",
                        "model_override": OPENROUTER_MODEL,
                        "oversight_level": "relaxed",
                        "mode": "plan",
                        "kb_scope": "off",
                    }),
                ))
                .await
                .expect("plan mode chat");
                assert_eq!(parse_tool_json(&plan_raw)["success"], true, "{plan_raw}");
                assert_eq!(
                    llm_state.seen_auto_continuation.load(Ordering::SeqCst),
                    cont_before_plan,
                    "plan mode must never trigger anti-pester auto-reply"
                );

                // FLOOR-04: agent-origin vox_submit_task and vox_chat_message cannot lower Strict -> Relaxed.
                let locked_sid = "sess-floor04";
                {
                    let reg_arc = state.orchestrator.oversight_registry_handle();
                    let mut reg = vox_orchestrator::sync_lock::rw_write(&*reg_arc);
                    reg.set_session_level(Some(locked_sid), OversightLevel::Strict, true, false)
                        .expect("set strict");
                }
                let _ = with_untrusted_external_mcp(handle_tool_call(
                    &state,
                    "vox_submit_task",
                    json!({
                        "session_id": locked_sid,
                        "description": "harmless check",
                        "files": [],
                        "oversight_level": "relaxed",
                    }),
                ))
                .await
                .expect("agent submit_task");
                let _ = with_untrusted_external_mcp(handle_tool_call(
                    &state,
                    "vox_chat_message",
                    json!({
                        "session_id": locked_sid,
                        "prompt": "HIGH_RISK_PESTER check",
                        "model_override": OPENROUTER_MODEL,
                        "oversight_level": "relaxed",
                        "kb_scope": "off",
                    }),
                ))
                .await
                .expect("agent chat_message");
                {
                    let reg_arc = state.orchestrator.oversight_registry_handle();
                    let reg = vox_orchestrator::sync_lock::rw_read(&*reg_arc);
                    assert_eq!(
                        reg.get_session_level(Some(locked_sid)),
                        OversightLevel::Strict,
                        "FLOOR-04: agent submit_task/chat_message must not lower oversight_level"
                    );
                }

                // v13.5 HARDEN-01: human vox_gui_preference_set lowers Strict -> Relaxed live;
                // non-human caller is refused with FLOOR_SELF_APPROVAL_REFUSED.
                let denied_pref = with_untrusted_external_mcp(handle_tool_call(
                    &state,
                    "vox_gui_preference_set",
                    json!({
                        "key": "gui.chat_posture.sess-floor-pref",
                        "value": r#"{"oversight_level":"relaxed"}"#
                    }),
                ))
                .await
                .expect("denied pref");
                assert!(
                    denied_pref.contains("FLOOR_SELF_APPROVAL_REFUSED"),
                    "agent gui.chat_posture write must be refused: {denied_pref}"
                );
                {
                    let reg_arc = state.orchestrator.oversight_registry_handle();
                    let mut reg = vox_orchestrator::sync_lock::rw_write(&*reg_arc);
                    let _ = reg.set_session_level(
                        Some("sess-floor-pref"),
                        OversightLevel::Strict,
                        true,
                        false,
                    );
                }
                let ok_pref = with_human_remote_operator(handle_tool_call(
                    &state,
                    "vox_gui_preference_set",
                    json!({
                        "key": "gui.chat_posture.sess-floor-pref",
                        "value": r#"{"oversight_level":"relaxed"}"#
                    }),
                ))
                .await
                .expect("human pref");
                assert_eq!(parse_tool_json(&ok_pref)["success"], true, "{ok_pref}");
                {
                    let reg_arc = state.orchestrator.oversight_registry_handle();
                    let reg = vox_orchestrator::sync_lock::rw_read(&*reg_arc);
                    assert_eq!(
                        reg.get_session_level(Some("sess-floor-pref")),
                        OversightLevel::Relaxed,
                        "human vox_gui_preference_set must lower oversight_registry immediately"
                    );
                }

                // v13.5 HARDEN-02: non-human resolve_feedback refused; human Answer delivers
                // to steered_prompts and calibrates ChatClarification gain upward.
                let cal_session = "sess-cal-teach";
                let first_fb = state.feedback().register(
                    vox_orchestrator::feedback::FeedbackKind::Clarification,
                    "Ask before renaming?".to_string(),
                    vec![],
                    vec![],
                    None,
                    0.18,
                    0,
                    vox_orchestrator::feedback::Surface::Withheld,
                    Some(cal_session.to_string()),
                    Some(vox_orchestrator::AgentId(0)),
                    10,
                    Some(json!({ "channel": "vox_chat_message", "auto_steered": true })),
                );
                let agent_fb = with_untrusted_external_mcp(handle_tool_call(
                    &state,
                    "vox_resolve_feedback",
                    json!({
                        "feedback_id": first_fb.0,
                        "action": { "action": "answer", "option": null, "text": "Spoofed" }
                    }),
                ))
                .await
                .expect("agent resolve_feedback");
                assert!(
                    agent_fb.contains("FLOOR_SELF_APPROVAL_REFUSED"),
                    "agent resolve_feedback must be refused: {agent_fb}"
                );
                let cal_before = state
                    .orchestrator
                    .interruption_calibration()
                    .chat_clarification_gain_offset_bits;
                for idx in 0..15 {
                    let fid = if idx == 0 {
                        first_fb.clone()
                    } else {
                        state.feedback().register(
                            vox_orchestrator::feedback::FeedbackKind::Clarification,
                            format!("Skip sample {idx}?"),
                            vec![],
                            vec![],
                            None,
                            0.18,
                            0,
                            vox_orchestrator::feedback::Surface::Withheld,
                            Some(cal_session.to_string()),
                            Some(vox_orchestrator::AgentId(0)),
                            20 + idx,
                            Some(json!({ "channel": "vox_chat_message", "auto_steered": true })),
                        )
                    };
                    let hr = with_human_remote_operator(handle_tool_call(
                        &state,
                        "vox_resolve_feedback",
                        json!({
                            "feedback_id": fid.0,
                            "action": { "action": "skip" }
                        }),
                    ))
                    .await
                    .expect("human resolve_feedback skip");
                    assert_eq!(parse_tool_json(&hr)["success"], true, "{hr}");
                }
                let cal_after_skips = state
                    .orchestrator
                    .interruption_calibration()
                    .chat_clarification_gain_offset_bits;
                assert!(
                    cal_after_skips < 0.0 && cal_after_skips < cal_before,
                    "expected Skip resolutions to drive chat_clarification offset below 0.0 and {cal_before}, got {cal_after_skips}"
                );
                for idx in 0..60 {
                    let fid = state.feedback().register(
                        vox_orchestrator::feedback::FeedbackKind::Clarification,
                        format!("Ask sample {idx}?"),
                        vec![],
                        vec![],
                        None,
                        0.18,
                        0,
                        vox_orchestrator::feedback::Surface::Withheld,
                        Some(cal_session.to_string()),
                        Some(vox_orchestrator::AgentId(0)),
                        40 + idx,
                        Some(json!({ "channel": "vox_chat_message", "auto_steered": true })),
                    );
                    let hr = with_human_remote_operator(handle_tool_call(
                        &state,
                        "vox_resolve_feedback",
                        json!({
                            "feedback_id": fid.0,
                            "action": { "action": "answer", "option": null, "text": format!("Operator reply {idx}") }
                        }),
                    ))
                    .await
                    .expect("human resolve_feedback");
                    assert_eq!(parse_tool_json(&hr)["success"], true, "{hr}");
                }
                let steered = state
                    .steered_prompts
                    .lock()
                    .get(cal_session)
                    .cloned()
                    .unwrap_or_default();
                assert!(
                    steered.iter().any(|s| s.contains("Operator reply 0")),
                    "expected operator answer in steered_prompts, got {steered:?}"
                );
                let cal_after = state
                    .orchestrator
                    .interruption_calibration()
                    .chat_clarification_gain_offset_bits;
                assert!(
                    cal_after > cal_after_skips && cal_after > 0.0,
                    "expected chat_clarification calibration offset to rise above {cal_after_skips} and 0.0, got {cal_after}"
                );

                // REV-<task_id>: listed in vox_pending_approvals, agent refused, human resolves.
                let a1 = state
                    .orchestrator
                    .spawn_agent("worker-1")
                    .expect("spawn a1");
                let a2 = state
                    .orchestrator
                    .spawn_agent("worker-2")
                    .expect("spawn a2");
                let rev_tid = state
                    .orchestrator
                    .submit_task_with_agent(
                        "floor review task",
                        vec![FileAffinity::write(".env")],
                        Some(TaskPriority::Normal),
                        Some("worker-1".into()),
                        None,
                        None,
                        None,
                        None,
                    )
                    .await
                    .expect("submit rev task");
                {
                    let q_lock = state.orchestrator.agent_queue(a1).expect("a1 queue");
                    let mut q = vox_orchestrator::sync_lock::rw_write(&*q_lock);
                    for task in q.all_tasks_mut() {
                        if task.id == rev_tid {
                            task.status = TaskStatus::BlockedOnApproval;
                            task.oversight_stamp = Some(BackgroundTaskOversightStamp {
                                stamped_level: OversightLevel::Strict,
                                is_floor_lifted: true,
                            });
                        }
                    }
                }
                let rev_aid = format!("REV-{}", rev_tid.0);
                // IN-05: explicit non-floor-lifted Strict Review task also rejects self-attestation.
                let strict_only_stamp = BackgroundTaskOversightStamp {
                    stamped_level: OversightLevel::Strict,
                    is_floor_lifted: false,
                };
                assert!(
                    !vox_orchestrator::oversight::can_complete_background_review(
                        strict_only_stamp,
                        true,
                        false
                    ),
                    "IN-05: Strict non-floor-lifted Review must reject agent self-attestation"
                );
                let pending_raw = handle_tool_call(&state, "vox_pending_approvals", json!({}))
                    .await
                    .expect("pending approvals");
                assert!(
                    pending_raw.contains(&rev_aid),
                    "vox_pending_approvals must include {rev_aid}: {pending_raw}"
                );
                let agent_resolve = with_untrusted_external_mcp(handle_tool_call(
                    &state,
                    "vox_resolve_approval",
                    json!({ "approval_id": rev_aid, "outcome": "approved" }),
                ))
                .await
                .expect("agent resolve rev");
                assert!(
                    agent_resolve.contains("FLOOR_SELF_APPROVAL_REFUSED"),
                    "agent resolve REV- must be refused: {agent_resolve}"
                );
                let human_resolve = with_human_remote_operator(handle_tool_call(
                    &state,
                    "vox_resolve_approval",
                    json!({ "approval_id": rev_aid, "outcome": "approved" }),
                ))
                .await
                .expect("human resolve rev");
                let hv = parse_tool_json(&human_resolve);
                assert_eq!(hv["data"]["resolved"], true, "{hv}");
                let task_after = state
                    .orchestrator
                    .all_tasks()
                    .into_iter()
                    .find(|t| t.id == rev_tid)
                    .expect("rev task");
                assert!(
                    task_after.human_inbox_resolved,
                    "human REV- approval must set human_inbox_resolved"
                );
                let pending_after_rev = handle_tool_call(&state, "vox_pending_approvals", json!({}))
                    .await
                    .expect("pending approvals after rev");
                assert!(
                    !pending_after_rev.contains(&rev_aid),
                    "resolved {rev_aid} must disappear from vox_pending_approvals: {pending_after_rev}"
                );

                // -----------------------------------------------------------------
                // Scenario 3: Q&A & A2A pilot-pestering auto-reply vs peer-to-peer
                // -----------------------------------------------------------------
                vox_orchestrator::sync_lock::rw_write(&*bm).init_attention(100);
                vox_orchestrator::sync_lock::rw_write(&*bm).add_questioning_attention_debit_ms(500);
                let spent_before_qa = vox_orchestrator::sync_lock::rw_read(&*bm)
                    .attention_snapshot()
                    .spent_ms;
                let withheld_before_qa = state.feedback().withheld().len();

                let qa_raw = handle_tool_call(
                    &state,
                    "vox_ask_agent",
                    json!({
                        "from_agent": a1.0,
                        "to_agent": 0,
                        "question": "Should I rename foo to bar?"
                    }),
                )
                .await
                .expect("vox_ask_agent");
                let qa_v = parse_tool_json(&qa_raw);
                assert_eq!(qa_v["success"], true, "{qa_v}");
                let qa_msg = qa_v["data"].as_str().unwrap_or_default();
                assert!(
                    qa_msg.contains("auto-answered") && qa_msg.contains("[AUTONOMOUS CONTINUATION"),
                    "expected auto-answered QA reply: {qa_v}"
                );
                let corr_id_num: u64 = qa_msg
                    .split("correlation ID: ")
                    .nth(1)
                    .and_then(|s| s.split_whitespace().next())
                    .and_then(|s| s.parse().ok())
                    .expect("corr id in QA reply");
                let stored_ans = {
                    let qr_arc = state.orchestrator.qa_router_handle();
                    let qr = vox_orchestrator::sync_lock::rw_read(&*qr_arc);
                    qr.lookup_answer(CorrelationId(corr_id_num))
                };
                assert!(
                    stored_ans
                        .as_deref()
                        .is_some_and(|a| a.contains("[AUTONOMOUS CONTINUATION")),
                    "QARouter::lookup_answer must return auto-reply: {stored_ans:?}"
                );
                assert_eq!(
                    vox_orchestrator::sync_lock::rw_read(&*bm)
                        .attention_snapshot()
                        .spent_ms,
                    spent_before_qa,
                    "suppressed QA pester must debit 0 ms"
                );
                assert!(state.feedback().withheld().len() > withheld_before_qa);
                let a1_inbox_after_qa = state.orchestrator.message_bus().inbox(a1);
                assert!(
                    !a1_inbox_after_qa.is_empty(),
                    "a1 inbox should receive autonomous A2A reply from AgentId(0)"
                );

                // a2a_send to AgentId(0) with help_request -> accepted + auto-replied.
                let a2a_pilot_raw = handle_tool_call(
                    &state,
                    "vox_a2a_send",
                    json!({
                        "sender_id": a1.0,
                        "receiver_id": 0,
                        "msg_type": "help_request",
                        "payload": "Should I adjust spacing?"
                    }),
                )
                .await
                .expect("a2a_send to 0");
                let a2a_pilot_v = parse_tool_json(&a2a_pilot_raw);
                assert_eq!(a2a_pilot_v["success"], true, "{a2a_pilot_v}");
                assert_eq!(a2a_pilot_v["data"]["auto_replied"], true, "{a2a_pilot_v}");

                // Severe error_report to AgentId(0) -> NeedsYou, NOT dropped as ToolResult::err.
                let needs_before_err = state.feedback().open_needs_you().len();
                let a2a_err_raw = handle_tool_call(
                    &state,
                    "vox_a2a_send",
                    json!({
                        "sender_id": a1.0,
                        "receiver_id": 0,
                        "msg_type": "error_report",
                        "payload": "security breach and credential leak detected"
                    }),
                )
                .await
                .expect("a2a_send error_report");
                let a2a_err_v = parse_tool_json(&a2a_err_raw);
                assert_eq!(
                    a2a_err_v["success"], true,
                    "severe error_report must not be dropped: {a2a_err_v}"
                );
                assert!(state.feedback().open_needs_you().len() > needs_before_err);

                // Peer-to-peer a2a_send (a1 -> a2) untouched even with exhausted budget.
                let a2a_peer_raw = handle_tool_call(
                    &state,
                    "vox_a2a_send",
                    json!({
                        "sender_id": a1.0,
                        "receiver_id": a2.0,
                        "msg_type": "help_request",
                        "payload": "peer check"
                    }),
                )
                .await
                .expect("peer a2a_send");
                let a2a_peer_v = parse_tool_json(&a2a_peer_raw);
                assert_eq!(a2a_peer_v["success"], true, "{a2a_peer_v}");
                assert!(
                    a2a_peer_v["data"]["auto_replied"].is_null(),
                    "peer-to-peer a2a_send must not be intercepted: {a2a_peer_v}"
                );
                let a2_inbox = state.orchestrator.message_bus().inbox(a2);
                assert!(
                    a2_inbox.iter().any(|m| m.payload == "peer check"),
                    "a2 inbox must receive peer message directly"
                );

                // Peer-to-peer vox_ask_agent (a1 -> a2) untouched even with exhausted budget.
                let peer_qa_raw = handle_tool_call(
                    &state,
                    "vox_ask_agent",
                    json!({
                        "from_agent": a1.0,
                        "to_agent": a2.0,
                        "question": "peer question?"
                    }),
                )
                .await
                .expect("peer ask_agent");
                let peer_qa_v = parse_tool_json(&peer_qa_raw);
                assert_eq!(peer_qa_v["success"], true, "{peer_qa_v}");
                let a2_pending_raw = handle_tool_call(
                    &state,
                    "vox_pending_questions",
                    json!({ "agent_id": a2.0 }),
                )
                .await
                .expect("a2 pending questions");
                assert!(
                    a2_pending_raw.contains("peer question?"),
                    "peer vox_ask_agent must stay pending for a2: {a2_pending_raw}"
                );
            });
        })
        .expect("spawn e2e thread");
    handle.join().expect("e2e thread panicked");
}

#[test]
fn single_thread_tokio_runtime_never_panics_on_attention_paths() {
    let handle = std::thread::Builder::new()
        .stack_size(STACK)
        .spawn(|| {
            let rt = tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
                .expect("current_thread rt");
            rt.block_on(async {
                let tmp = tempfile::tempdir().expect("tempdir");
                init_temp_repo(tmp.path());
                let state = build_state(tmp.path()).await;
                let a1 = state
                    .orchestrator
                    .spawn_agent("st-a1")
                    .expect("spawn st-a1");
                let bm = state.orchestrator.budget_manager_handle();
                vox_orchestrator::sync_lock::rw_write(&*bm).init_attention(100);
                vox_orchestrator::sync_lock::rw_write(&*bm).add_questioning_attention_debit_ms(500);

                let submit_raw = handle_tool_call(
                    &state,
                    "vox_submit_task",
                    json!({
                        "session_id": "sess-st",
                        "description": "single thread task",
                        "files": []
                    }),
                )
                .await
                .expect("submit_task current_thread");
                assert_eq!(
                    parse_tool_json(&submit_raw)["success"],
                    true,
                    "{submit_raw}"
                );

                let qa_raw = handle_tool_call(
                    &state,
                    "vox_ask_agent",
                    json!({
                        "from_agent": a1.0,
                        "to_agent": 0,
                        "question": "single thread question?"
                    }),
                )
                .await
                .expect("ask_agent current_thread");
                assert_eq!(parse_tool_json(&qa_raw)["success"], true, "{qa_raw}");

                let a2a_raw = handle_tool_call(
                    &state,
                    "vox_a2a_send",
                    json!({
                        "sender_id": a1.0,
                        "receiver_id": 0,
                        "sender_session_id": "sess-st",
                        "msg_type": "help_request",
                        "payload": "single thread help"
                    }),
                )
                .await
                .expect("a2a_send current_thread");
                assert_eq!(parse_tool_json(&a2a_raw)["success"], true, "{a2a_raw}");
            });
        })
        .expect("spawn single_thread test");
    handle.join().expect("single_thread test panicked");
}
