//! Axum HTTP handlers for the inference API.

#[cfg(feature = "execution-api")]
use super::metrics::ServeMetrics;
#[cfg(feature = "execution-api")]
use super::prompt::{prompt_for_output_mode, validate_structured_output_with_reason};
#[cfg(feature = "execution-api")]
use super::schema::{
    ChatCompletionChoice, ChatCompletionMessage, ChatCompletionRequest, ChatCompletionResponse,
    ChatCompletionResponseMessage, ChatCompletionToolCall, ChatCompletionToolCallFunction, Choice,
    EmbeddingDatum, EmbeddingsRequest, EmbeddingsResponse, EmbeddingsUsage, GenerateRequest,
    GenerateResponse,
};
#[cfg(feature = "execution-api")]
use super::worker::InferenceRequest;
#[cfg(feature = "execution-api")]
use crate::commands::ai::model_id::mismatched_model_error;
#[cfg(feature = "execution-api")]
use axum::{
    Json,
    extract::{ConnectInfo, State},
    http::{Extensions, HeaderMap, StatusCode},
    response::IntoResponse,
};
#[cfg(feature = "execution-api")]
use std::net::SocketAddr;
#[cfg(feature = "execution-api")]
use std::sync::Arc;
#[cfg(feature = "execution-api")]
use vox_corpus::corpus::structured_eval::StructuredFailReason;

#[cfg(feature = "execution-api")]
fn parse_output_mode_label(raw: &str) -> Option<&'static str> {
    match raw.trim().to_lowercase().as_str() {
        "strict_json" | "strict-json" => Some("strict_json"),
        "jsonl_records" | "jsonl-records" => Some("jsonl_records"),
        "tool_args_json" | "tool-args-json" => Some("tool_args_json"),
        _ => None,
    }
}

/// Default revision-pinned hub embedder matching `mens/config/domain-profiles.yaml` (`HARN-04`).
#[cfg(feature = "execution-api")]
pub const DEFAULT_HUB_EMBEDDER: &str =
    "Qwen/Qwen3-Embedding-0.6B@97b0c614be4d77ee51c0cef4e5f07c00f9eb65b3";

/// Resolve the configured `hub.embedder` from `mens/config/domain-profiles.yaml`, falling back to
/// [`DEFAULT_HUB_EMBEDDER`] when running outside a repo checkout or if unset.
#[cfg(feature = "execution-api")]
pub fn resolve_hub_embedder(workspace_root: Option<&std::path::Path>) -> String {
    vox_populi::mens::tensor::domain_profiles::DomainProfilesFile::load(workspace_root)
        .ok()
        .and_then(|profiles| profiles.hub)
        .map(|hub| hub.embedder.trim().to_string())
        .filter(|embedder| !embedder.is_empty())
        .unwrap_or_else(|| DEFAULT_HUB_EMBEDDER.to_string())
}

#[cfg(feature = "execution-api")]
#[derive(Clone)]
pub struct AppState {
    pub tx: std::sync::Arc<std::sync::Mutex<Option<std::sync::mpsc::SyncSender<InferenceRequest>>>>,
    pub model_name: Arc<str>,
    pub embedder_model: Arc<str>,
    pub ready: Arc<std::sync::atomic::AtomicBool>,
    pub shutdown_notify: Arc<tokio::sync::Notify>,
    pub metrics: Arc<ServeMetrics>,
}

/// Hand a request to the worker thread. `false` when the worker is gone.
#[cfg(feature = "execution-api")]
pub(super) async fn submit(state: &AppState, ir: InferenceRequest) -> bool {
    let tx = state.tx.clone();
    tokio::task::spawn_blocking(move || {
        let guard = tx.lock().ok()?;
        guard.as_ref()?.send(ir).ok()
    })
    .await
    .unwrap_or(None)
    .is_some()
}

/// `GET /metrics`: Prometheus text exposition of [`ServeMetrics`].
#[cfg(feature = "execution-api")]
pub async fn metrics(State(state): State<AppState>) -> impl IntoResponse {
    (
        [(
            axum::http::header::CONTENT_TYPE,
            "text/plain; version=0.0.4; charset=utf-8",
        )],
        state.metrics.render(&state.model_name),
    )
}

#[cfg(feature = "execution-api")]
pub async fn health() -> impl IntoResponse {
    (
        StatusCode::OK,
        Json(serde_json::json!({"status": "ok", "service": "vox-ml-cli"})),
    )
}

/// True once the worker thread has finished loading the model.
#[cfg(feature = "execution-api")]
fn readiness(ready: &Arc<std::sync::atomic::AtomicBool>) -> bool {
    ready.load(std::sync::atomic::Ordering::SeqCst)
}

/// Readiness probe — true only once the model has finished loading in the worker
/// thread. `/health` above answers "the process is up"; this answers "the model
/// is loaded and the server can actually serve requests".
#[cfg(feature = "execution-api")]
pub async fn ready(State(state): State<AppState>) -> impl IntoResponse {
    let is_ready = readiness(&state.ready);
    (
        if is_ready {
            StatusCode::OK
        } else {
            StatusCode::SERVICE_UNAVAILABLE
        },
        Json(serde_json::json!({"ready": is_ready, "service": "vox-ml-cli"})),
    )
}

#[cfg(feature = "execution-api")]
pub async fn list_models(State(state): State<AppState>) -> impl IntoResponse {
    Json(serde_json::json!({
        "object": "list",
        "data": [{
            "id": &*state.model_name,
            "object": "model",
            "owned_by": "vox-ml-cli"
        }]
    }))
}

/// Loopback check for incoming peer address or host header.
#[cfg(feature = "execution-api")]
pub fn is_loopback_addr(addr: &SocketAddr) -> bool {
    let ip = addr.ip();
    match ip {
        std::net::IpAddr::V4(v4) => v4.is_loopback(),
        std::net::IpAddr::V6(v6) => {
            if v6.is_loopback() {
                return true;
            }
            if let Some(v4_mapped) = v6.to_ipv4_mapped() {
                return v4_mapped.is_loopback();
            }
            false
        }
    }
}

/// Loopback check for host headers (fallback when ConnectInfo is not present in tests/proxies).
#[cfg(feature = "execution-api")]
pub fn is_loopback_host_header(headers: &HeaderMap) -> bool {
    if let Some(host) = headers.get("host").and_then(|h| h.to_str().ok()) {
        let host_part = host.split(':').next().unwrap_or(host).trim();
        return host_part == "127.0.0.1"
            || host_part == "localhost"
            || host_part == "::1"
            || host_part == "[::1]";
    }
    false
}

/// Graceful shutdown endpoint (`POST /v1/admin/shutdown`, LIFE-03).
/// Loops back only, drops the worker `mpsc` sender so inference handles tear down cleanly,
/// and notifies the Axum server's `with_graceful_shutdown`.
#[cfg(feature = "execution-api")]
pub async fn admin_shutdown(
    State(state): State<AppState>,
    extensions: Extensions,
    headers: HeaderMap,
) -> impl IntoResponse {
    let allowed = match extensions.get::<ConnectInfo<SocketAddr>>() {
        Some(ConnectInfo(peer)) => is_loopback_addr(peer),
        None => is_loopback_host_header(&headers),
    };
    if !allowed {
        return (
            StatusCode::FORBIDDEN,
            Json(serde_json::json!({
                "error": "forbidden",
                "message": "shutdown endpoint is restricted to loopback callers"
            })),
        );
    }

    // Drop the worker sender cleanly so the worker thread drops the model handle
    if let Ok(mut guard) = state.tx.lock() {
        let _ = guard.take();
    }
    // Trigger server graceful shutdown notify
    state.shutdown_notify.notify_waiters();

    (
        StatusCode::OK,
        Json(serde_json::json!({
            "status": "shutting_down",
            "message": "graceful shutdown initiated"
        })),
    )
}

#[cfg(feature = "execution-api")]
pub async fn do_generate(
    State(state): State<AppState>,
    Json(req): Json<GenerateRequest>,
) -> (StatusCode, Json<GenerateResponse>) {
    if let Some(msg) = mismatched_model_error(req.model.as_deref(), state.model_name.as_ref()) {
        return (
            StatusCode::CONFLICT,
            Json(GenerateResponse {
                text: msg.clone(),
                code: msg.clone(),
                tokens_generated: 0,
                model: state.model_name.to_string(),
                object: "text_completion",
                choices: vec![],
                repair_attempts: None,
                valid: false,
                errors: vec![msg],
            }),
        );
    }
    let lane = match req.lane.as_deref() {
        None => vox_eval::qwen_reasoning::Lane::Codegen,
        Some(raw) => match vox_eval::qwen_reasoning::Lane::parse(raw) {
            Ok(parsed) => parsed,
            Err(msg) => {
                return (
                    StatusCode::BAD_REQUEST,
                    Json(GenerateResponse {
                        text: msg.clone(),
                        code: msg.clone(),
                        tokens_generated: 0,
                        model: state.model_name.to_string(),
                        object: "text_completion",
                        choices: vec![],
                        repair_attempts: None,
                        valid: false,
                        errors: vec![msg],
                    }),
                );
            }
        },
    };
    let _request = state.metrics.begin_request(false);
    let output_mode = req.output_mode.as_deref().and_then(parse_output_mode_label);
    let max_retries = req.max_retries.max(1);
    let schema = req.schema.as_ref();

    let mut attempt = 0u32;
    #[allow(unused_assignments)]
    let mut last_text = String::new();
    #[allow(unused_assignments)]
    let mut last_error: Option<String> = None;
    let mut total_tokens = 0usize;

    loop {
        let prompt = if attempt == 0 {
            prompt_for_output_mode(&req.prompt, output_mode)
        } else {
            let err_hint = last_error.as_deref().unwrap_or("validation failed");
            let preview = last_text.chars().take(200).collect::<String>();
            format!(
                "Fix the JSON. Error: {}. Invalid output: {}\n\nOutput valid JSON only:\n\n{}",
                err_hint,
                if preview.len() < last_text.len() {
                    format!("{}...", preview)
                } else {
                    preview
                },
                prompt_for_output_mode(&req.prompt, output_mode)
            )
        };

        let (reply_tx, reply_rx) = tokio::sync::oneshot::channel();
        let ir = InferenceRequest {
            prompt,
            max_tokens: req.max_tokens,
            temperature: req.temperature,
            seed: req.seed,
            top_p: req.top_p,
            top_k: 40,
            output_mode: output_mode.map(String::from),
            system_prompt: req.system_prompt.clone(),
            lane,
            reply: reply_tx,
            tokens: None,
        };
        if !submit(&state, ir).await {
            state.metrics.record_failure();
            return (
                StatusCode::SERVICE_UNAVAILABLE,
                Json(GenerateResponse {
                    text: "Inference worker unavailable".into(),
                    code: "Inference worker unavailable".into(),
                    tokens_generated: 0,
                    model: state.model_name.to_string(),
                    object: "text_completion",
                    choices: vec![],
                    repair_attempts: None,
                    valid: false,
                    errors: vec!["Inference worker unavailable".into()],
                }),
            );
        }
        let (text, tokens) = match reply_rx
            .await
            .unwrap_or_else(|_| Err("Worker dropped".into()))
        {
            Ok(g) => {
                state.metrics.record_generation(&g);
                let tokens = g
                    .stat_u64("completion_tokens")
                    .map(|n| n as usize)
                    .unwrap_or_else(|| g.text.split_whitespace().count());
                (g.text, tokens)
            }
            Err(e) => {
                state.metrics.record_failure();
                (format!("[error: {e}]"), 0)
            }
        };
        total_tokens += tokens;
        last_text = text.clone();

        let validation: Option<StructuredFailReason> = if output_mode.is_some() {
            validate_structured_output_with_reason(&text, output_mode, schema).err()
        } else {
            None
        };
        let valid = validation.is_none();
        if let Some(ref e) = validation {
            last_error = Some(e.to_string());
        }
        if output_mode.is_none() || valid || attempt >= max_retries - 1 {
            let repair_attempts = if output_mode.is_some() && attempt > 0 {
                Some(attempt)
            } else {
                None
            };
            let err_list: Vec<String> = last_error.take().into_iter().collect();
            let resp = GenerateResponse {
                code: last_text.clone(),
                text: last_text.clone(),
                tokens_generated: total_tokens,
                model: state.model_name.to_string(),
                object: "text_completion",
                choices: vec![Choice {
                    text: last_text,
                    index: 0,
                    finish_reason: "stop",
                }],
                repair_attempts,
                valid,
                errors: err_list,
            };
            return (StatusCode::OK, Json(resp));
        }
        attempt += 1;
    }
}

/// Task B2: extract a requested tool's name from either OpenAI's
/// `{"type":"function","function":{"name":...}}` shape or the flatter
/// `{"name":...}` shape, so both are accepted from a `tools[]` entry.
#[cfg(feature = "execution-api")]
fn tool_def_name(tool: &serde_json::Value) -> Option<&str> {
    tool.get("function")
        .and_then(|f| f.get("name"))
        .or_else(|| tool.get("name"))
        .and_then(|v| v.as_str())
}

/// Task B2: extract a requested tool's description the same way `tool_def_name`
/// extracts its name — used only to enrich the flattened prompt.
#[cfg(feature = "execution-api")]
fn tool_def_description(tool: &serde_json::Value) -> Option<&str> {
    tool.get("function")
        .and_then(|f| f.get("description"))
        .or_else(|| tool.get("description"))
        .and_then(|v| v.as_str())
}

/// Task B2: render `messages[]` (+ an optional tool catalog) as the ChatML the
/// MENS adapters are trained on, ending with an open assistant turn. The tool
/// catalog is prepended to the first system turn (or the first user turn when
/// there is none), so the inference backend still adds the server's default
/// system prompt when the client sent no system message.
#[cfg(feature = "execution-api")]
fn flatten_chat_messages(
    messages: &[ChatCompletionMessage],
    tools: Option<&[serde_json::Value]>,
    lane: vox_eval::qwen_reasoning::Lane,
) -> String {
    let mut catalog = String::new();
    if let Some(tools) = tools.filter(|t| !t.is_empty()) {
        catalog.push_str(
            "Available tools (to call one, respond with ONLY a single JSON object \
             shaped like {\"name\": \"<tool>\", \"arguments\": {...}}):\n",
        );
        for tool in tools {
            let name = tool_def_name(tool).unwrap_or("unknown");
            let description = tool_def_description(tool).unwrap_or("");
            catalog.push_str(&format!("- {name}: {description}\n"));
        }
        catalog.push('\n');
    }
    let catalog_idx = messages
        .iter()
        .position(|m| m.role == "system")
        .or_else(|| messages.iter().position(|m| m.role == "user"));
    let last_user = messages.iter().rposition(|m| m.role == "user");
    let mut out = String::new();
    for (i, message) in messages.iter().enumerate() {
        let mut content = message.content.clone().unwrap_or_default();
        if Some(i) == last_user {
            content = vox_eval::qwen_reasoning::user_for_lane(&content, lane);
        }
        let prefix = if Some(i) == catalog_idx {
            catalog.as_str()
        } else {
            ""
        };
        out.push_str(&format!(
            "<|im_start|>{}\n{prefix}{content}<|im_end|>\n",
            message.role
        ));
    }
    // The opener depends on the lane: codegen is direct-answer generation,
    // matching QLoRA training (prefilled empty think); hub/agent leave the
    // assistant turn open so the model thinks.
    out.push_str("<|im_start|>assistant\n");
    out.push_str(vox_eval::qwen_reasoning::assistant_opener_for_lane(lane));
    out
}

/// `POST /v1/chat/completions` (Task B2, MENS end-to-end completion, Route A).
///
/// Thin adapter: flattens the request onto [`GenerateRequest`] and delegates
/// to [`do_generate`] — the SAME worker channel and sampling/validation/retry
/// pipeline every other route already uses (non-goal: a second one). When
/// `tools` is present, reuses the existing `tool_args_json` output_mode (see
/// `prompt.rs`) so `do_generate` itself retries toward a `{"name",
/// "arguments"}`-shaped reply; this route only re-wraps the result into
/// `choices[].message`, populating `tool_calls` when that reply is
/// schema-valid AND names a tool this request actually offered. Otherwise the
/// raw text comes back as `content` — the well-known small-model failure mode
/// the salvage policy in `vox-orchestrator-mcp`'s `agent_loop.rs` handles as a
/// client-side fallback (regex-scanning `content` for the same shape), not
/// something this route hard-fails on.
#[cfg(feature = "execution-api")]
pub async fn do_chat_completions(
    State(state): State<AppState>,
    Json(req): Json<ChatCompletionRequest>,
) -> (StatusCode, Json<ChatCompletionResponse>) {
    // Validate the lane before any other work: an unknown value is a JSON 400
    // (same body shape as a normal reply) and never reaches the worker.
    let lane = match req.lane.as_deref() {
        None => vox_eval::qwen_reasoning::Lane::Codegen,
        Some(raw) => match vox_eval::qwen_reasoning::Lane::parse(raw) {
            Ok(parsed) => parsed,
            Err(msg) => {
                return (
                    StatusCode::BAD_REQUEST,
                    Json(ChatCompletionResponse {
                        id: format!("chatcmpl-{}", uuid::Uuid::new_v4()),
                        object: "chat.completion",
                        model: state.model_name.to_string(),
                        choices: vec![ChatCompletionChoice {
                            index: 0,
                            message: ChatCompletionResponseMessage {
                                role: "assistant",
                                content: Some(msg),
                                tool_calls: None,
                            },
                            finish_reason: "stop",
                        }],
                    }),
                );
            }
        },
    };
    let has_tools = req.tools.as_ref().is_some_and(|t| !t.is_empty());
    let generate_req = chat_generate_request(&req, lane);

    let (status, Json(gen_resp)) = do_generate(State(state), Json(generate_req)).await;
    chat_response_from_generate(&req, status, gen_resp, has_tools)
}

/// The `GenerateRequest` a chat request runs as (prompt flattened from `messages[]`).
#[cfg(feature = "execution-api")]
pub(super) fn chat_generate_request(
    req: &ChatCompletionRequest,
    lane: vox_eval::qwen_reasoning::Lane,
) -> GenerateRequest {
    let has_tools = req.tools.as_ref().is_some_and(|t| !t.is_empty());
    let prompt = flatten_chat_messages(&req.messages, req.tools.as_deref(), lane);
    GenerateRequest {
        prompt,
        max_tokens: req.max_tokens.unwrap_or(256),
        temperature: req.temperature.unwrap_or(0.7),
        seed: req.seed,
        top_p: req.top_p,
        model: req.model.clone(),
        output_mode: has_tools.then(|| "tool_args_json".to_string()),
        max_retries: 1,
        schema: has_tools.then(|| serde_json::json!({"name": "string", "arguments": "object"})),
        stream: false,
        // `/v1/chat/completions` has no system-role-carrying wire field of its
        // own yet (messages[] already carries a "system" role entry, flattened
        // into the prompt above) — no per-request override to thread here.
        system_prompt: None,
        // do_generate re-parses this; callers validate it first.
        lane: req.lane.clone(),
    }
}

#[cfg(feature = "execution-api")]
fn chat_response_from_generate(
    req: &ChatCompletionRequest,
    status: StatusCode,
    gen_resp: GenerateResponse,
    has_tools: bool,
) -> (StatusCode, Json<ChatCompletionResponse>) {
    // Only trust a tool-call candidate when do_generate's own schema check
    // passed (guaranteeing `{"name": <string>, "arguments": <object>}`) AND
    // the name matches a tool this request actually offered — an arbitrary
    // string the model happened to emit is never surfaced as a call.
    let tool_call = (has_tools && gen_resp.valid)
        .then(|| serde_json::from_str::<serde_json::Value>(gen_resp.text.trim()).ok())
        .flatten()
        .filter(|v| {
            v.get("name").and_then(|n| n.as_str()).is_some_and(|name| {
                req.tools
                    .as_deref()
                    .unwrap_or(&[])
                    .iter()
                    .any(|t| tool_def_name(t) == Some(name))
            })
        });

    let message = match tool_call {
        Some(v) => {
            let name = v["name"].as_str().unwrap_or_default().to_string();
            let arguments =
                serde_json::to_string(v.get("arguments").unwrap_or(&serde_json::Value::Null))
                    .unwrap_or_else(|_| "{}".to_string());
            ChatCompletionResponseMessage {
                role: "assistant",
                content: None,
                tool_calls: Some(vec![ChatCompletionToolCall {
                    id: format!("call_{}", uuid::Uuid::new_v4()),
                    kind: "function",
                    function: ChatCompletionToolCallFunction { name, arguments },
                }]),
            }
        }
        None => ChatCompletionResponseMessage {
            role: "assistant",
            content: Some(gen_resp.text.clone()),
            tool_calls: None,
        },
    };

    let finish_reason = if message.tool_calls.is_some() {
        "tool_calls"
    } else {
        "stop"
    };
    let resp = ChatCompletionResponse {
        id: format!("chatcmpl-{}", uuid::Uuid::new_v4()),
        object: "chat.completion",
        model: gen_resp.model,
        choices: vec![ChatCompletionChoice {
            index: 0,
            message,
            finish_reason,
        }],
    };
    (status, Json(resp))
}

/// Resolve the effective embedder model ID for a `/v1/embeddings` request.
///
/// - When `requested` is `None` or blank, returns the server's configured `hub.embedder`.
/// - When `requested` matches the unpinned prefix of `configured` (e.g. `"Qwen/Qwen3-Embedding-0.6B"`
///   for `"Qwen/Qwen3-Embedding-0.6B@<sha>"`), returns the full revision-pinned `configured` ID.
/// - Otherwise echoes `requested` verbatim.
#[cfg(feature = "execution-api")]
fn resolve_request_embedder_model(requested: Option<&str>, configured: &str) -> String {
    let Some(raw) = requested.map(str::trim).filter(|s| !s.is_empty()) else {
        return configured.to_string();
    };
    if configured
        .split_once('@')
        .is_some_and(|(base, _)| base == raw)
    {
        return configured.to_string();
    }
    raw.to_string()
}

/// `POST /v1/embeddings` (`HARN-04`): OpenAI-compatible embeddings route.
///
/// Accepts either `"input": "..."` or `"input": ["...", ...]`, defaults the model to
/// `hub.embedder` from `mens/config/domain-profiles.yaml`, and computes deterministic
/// L2-normalized token/n-gram dense projections via `vox_actor_runtime::llm::local_embed_text`.
#[cfg(feature = "execution-api")]
pub async fn do_embeddings(
    State(state): State<AppState>,
    Json(req): Json<EmbeddingsRequest>,
) -> (StatusCode, Json<EmbeddingsResponse>) {
    let model = resolve_request_embedder_model(req.model.as_deref(), state.embedder_model.as_ref());
    let inputs = req.input.into_vec();
    if inputs.is_empty() {
        return (
            StatusCode::BAD_REQUEST,
            Json(EmbeddingsResponse {
                object: "list",
                data: Vec::new(),
                model,
                usage: EmbeddingsUsage {
                    prompt_tokens: 0,
                    total_tokens: 0,
                },
            }),
        );
    }

    let mut prompt_tokens = 0usize;
    let mut data = Vec::with_capacity(inputs.len());
    for (index, text) in inputs.iter().enumerate() {
        let count = text.split_whitespace().count();
        prompt_tokens += if text.trim().is_empty() {
            0
        } else {
            count.max(1)
        };
        let embedding = vox_actor_runtime::llm::local_embed_text(text, &model);
        data.push(EmbeddingDatum {
            object: "embedding",
            index,
            embedding,
        });
    }

    (
        StatusCode::OK,
        Json(EmbeddingsResponse {
            object: "list",
            data,
            model,
            usage: EmbeddingsUsage {
                prompt_tokens,
                total_tokens: prompt_tokens,
            },
        }),
    )
}

#[cfg(feature = "execution-api")]
#[cfg(test)]
mod semcov_wave2_tests {
    #![allow(unused_imports)]
    use super::*;

    #[test]
    fn parse_output_mode_label_strict_json_underscore() {
        assert_eq!(parse_output_mode_label("strict_json"), Some("strict_json"));
    }

    #[test]
    fn parse_output_mode_label_strict_json_hyphen() {
        assert_eq!(parse_output_mode_label("strict-json"), Some("strict_json"));
    }

    #[test]
    fn parse_output_mode_label_jsonl_records_underscore() {
        assert_eq!(
            parse_output_mode_label("jsonl_records"),
            Some("jsonl_records")
        );
    }

    #[test]
    fn parse_output_mode_label_jsonl_records_hyphen() {
        assert_eq!(
            parse_output_mode_label("jsonl-records"),
            Some("jsonl_records")
        );
    }

    #[test]
    fn parse_output_mode_label_tool_args_json_underscore() {
        assert_eq!(
            parse_output_mode_label("tool_args_json"),
            Some("tool_args_json")
        );
    }

    #[test]
    fn parse_output_mode_label_tool_args_json_hyphen() {
        assert_eq!(
            parse_output_mode_label("tool-args-json"),
            Some("tool_args_json")
        );
    }

    #[test]
    fn parse_output_mode_label_uppercase_normalizes() {
        assert_eq!(parse_output_mode_label("STRICT_JSON"), Some("strict_json"));
        assert_eq!(parse_output_mode_label("Strict-Json"), Some("strict_json"));
    }

    #[test]
    fn parse_output_mode_label_trims_whitespace() {
        assert_eq!(
            parse_output_mode_label("  strict_json  "),
            Some("strict_json")
        );
    }

    #[test]
    fn parse_output_mode_label_unknown_returns_none() {
        assert_eq!(parse_output_mode_label("unknown"), None);
        assert_eq!(parse_output_mode_label(""), None);
        assert_eq!(parse_output_mode_label("json"), None);
    }

    #[test]
    fn ready_is_false_until_the_model_loads_and_false_again_if_it_fails() {
        let ready = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
        assert!(
            !readiness(&ready),
            "a server whose model has not loaded is not ready"
        );
        ready.store(true, std::sync::atomic::Ordering::SeqCst);
        assert!(
            readiness(&ready),
            "once the model is loaded the server is ready"
        );
    }
}

/// Task B2 (MENS end-to-end completion): `/v1/chat/completions` adapter tests.
#[cfg(feature = "execution-api")]
#[cfg(test)]
mod chat_completions_tests {
    use super::*;
    use crate::commands::ai::serve::worker::{Generation, InferenceRequest};

    #[test]
    fn tool_def_name_accepts_openai_and_flat_shapes() {
        let openai = serde_json::json!({"type": "function", "function": {"name": "read_file"}});
        let flat = serde_json::json!({"name": "read_file"});
        assert_eq!(tool_def_name(&openai), Some("read_file"));
        assert_eq!(tool_def_name(&flat), Some("read_file"));
        assert_eq!(tool_def_name(&serde_json::json!({})), None);
    }

    #[test]
    fn tool_def_description_accepts_openai_and_flat_shapes() {
        let openai = serde_json::json!({"type": "function", "function": {"name": "x", "description": "reads a file"}});
        let flat = serde_json::json!({"name": "x", "description": "reads a file"});
        assert_eq!(tool_def_description(&openai), Some("reads a file"));
        assert_eq!(tool_def_description(&flat), Some("reads a file"));
    }

    #[test]
    fn flatten_chat_messages_includes_tool_catalog_and_role_prefixed_turns() {
        let messages = vec![
            ChatCompletionMessage {
                role: "system".to_string(),
                content: Some("be helpful".to_string()),
            },
            ChatCompletionMessage {
                role: "user".to_string(),
                content: Some("what's the weather?".to_string()),
            },
        ];
        let tools = vec![serde_json::json!({
            "type": "function",
            "function": {"name": "get_weather", "description": "looks up the weather"}
        })];
        let flattened = flatten_chat_messages(
            &messages,
            Some(&tools),
            vox_eval::qwen_reasoning::Lane::Codegen,
        );
        assert!(flattened.contains("get_weather"));
        assert!(flattened.contains("looks up the weather"));
        assert!(flattened.starts_with("<|im_start|>system\nAvailable tools"));
        assert!(flattened.contains("be helpful<|im_end|>"));
        assert!(flattened.contains("<|im_start|>user\nwhat's the weather? /no_think<|im_end|>"));
        assert!(flattened.ends_with("<|im_start|>assistant\n<think>\n\n</think>\n\n"));
    }

    #[test]
    fn flatten_chat_messages_omits_tool_catalog_when_no_tools_offered() {
        let messages = vec![ChatCompletionMessage {
            role: "user".to_string(),
            content: Some("hi".to_string()),
        }];
        let flattened =
            flatten_chat_messages(&messages, None, vox_eval::qwen_reasoning::Lane::Codegen);
        assert!(!flattened.contains("Available tools"));
        assert_eq!(
            flattened,
            "<|im_start|>user\nhi /no_think<|im_end|>\n<|im_start|>assistant\n<think>\n\n</think>\n\n"
        );
    }

    fn chat_msg(role: &str, content: &str) -> ChatCompletionMessage {
        ChatCompletionMessage {
            role: role.to_string(),
            content: Some(content.to_string()),
        }
    }

    #[test]
    fn flatten_chat_messages_hub_and_agent_open_a_bare_thinking_turn() {
        use vox_eval::qwen_reasoning::Lane;
        let messages = vec![chat_msg("user", "hi")];
        for lane in [Lane::Hub, Lane::Agent] {
            assert_eq!(
                flatten_chat_messages(&messages, None, lane),
                "<|im_start|>user\nhi<|im_end|>\n<|im_start|>assistant\n",
                "lane {lane:?}"
            );
        }
        // Codegen stays today's literal.
        assert_eq!(
            flatten_chat_messages(&messages, None, Lane::Codegen),
            "<|im_start|>user\nhi /no_think<|im_end|>\n<|im_start|>assistant\n<think>\n\n</think>\n\n"
        );
    }

    #[test]
    fn flatten_chat_messages_hub_strips_no_think_from_the_last_user_turn_only() {
        use vox_eval::qwen_reasoning::Lane;
        // Lane wins over user text: a trailing /no_think cannot flip hub to the direct-answer prefix.
        let with = flatten_chat_messages(&[chat_msg("user", "hi /no_think")], None, Lane::Hub);
        let without = flatten_chat_messages(&[chat_msg("user", "hi")], None, Lane::Hub);
        assert_eq!(with, without);
        // /think is kept.
        let think = flatten_chat_messages(&[chat_msg("user", "hi /think")], None, Lane::Hub);
        assert!(
            think.contains("<|im_start|>user\nhi /think<|im_end|>"),
            "{think}"
        );

        // Multi-turn: only the last user turn and the opener depend on the lane.
        let convo = vec![
            chat_msg("system", "S"),
            chat_msg("user", "a /no_think"),
            chat_msg("assistant", "b"),
            chat_msg("user", "c"),
        ];
        let marker = "<|im_start|>user\nc";
        let outs: Vec<String> = [Lane::Codegen, Lane::Hub, Lane::Agent]
            .into_iter()
            .map(|l| flatten_chat_messages(&convo, None, l))
            .collect();
        let heads: Vec<&str> = outs
            .iter()
            .map(|o| &o[..o.rfind(marker).expect("last user turn present")])
            .collect();
        assert_eq!(heads[0], heads[1]);
        assert_eq!(heads[1], heads[2]);
        assert!(outs[1].contains("<|im_start|>user\na /no_think<|im_end|>"));
        assert!(outs[1].ends_with("<|im_start|>assistant\n"));
        assert!(outs[0].ends_with("<think>\n\n</think>\n\n"));
    }

    #[test]
    fn flatten_chat_messages_codegen_keeps_user_think_and_the_empty_think_opener() {
        use vox_eval::qwen_reasoning::Lane;
        let out = flatten_chat_messages(&[chat_msg("user", "hi /think")], None, Lane::Codegen);
        assert!(
            out.contains("<|im_start|>user\nhi /think<|im_end|>"),
            "{out}"
        );
        assert!(out.ends_with("<think>\n\n</think>\n\n"));
    }

    /// Spawn a fake worker thread that replies with a fixed string to every
    /// request, mirroring the real worker's channel shape closely enough for
    /// `do_chat_completions` (a thin wrapper over `do_generate`) to be
    /// exercised end-to-end without a real model checkpoint.
    fn fake_app_state(reply: &'static str) -> AppState {
        let (tx, rx) = std::sync::mpsc::sync_channel::<InferenceRequest>(8);
        std::thread::spawn(move || {
            while let Ok(req) = rx.recv() {
                let _ = req.reply.send(Ok(Generation::from_text(reply)));
            }
        });
        AppState {
            tx: std::sync::Arc::new(std::sync::Mutex::new(Some(tx))),
            model_name: std::sync::Arc::from("test-model"),
            embedder_model: std::sync::Arc::from(DEFAULT_HUB_EMBEDDER),
            ready: std::sync::Arc::new(std::sync::atomic::AtomicBool::new(true)),
            shutdown_notify: std::sync::Arc::new(tokio::sync::Notify::new()),
            metrics: Default::default(),
        }
    }

    /// Like `fake_app_state`, but records every `InferenceRequest` it receives
    /// (before replying) so a test can assert on the lane and the payload.
    fn capturing_app_state(
        reply: &'static str,
    ) -> (
        AppState,
        std::sync::Arc<std::sync::Mutex<Vec<InferenceRequest>>>,
    ) {
        let captured = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
        let sink = std::sync::Arc::clone(&captured);
        let (tx, rx) = std::sync::mpsc::sync_channel::<InferenceRequest>(8);
        std::thread::spawn(move || {
            while let Ok(mut req) = rx.recv() {
                let (dummy, _) = tokio::sync::oneshot::channel();
                let reply_tx = std::mem::replace(&mut req.reply, dummy);
                sink.lock().unwrap().push(req);
                let _ = reply_tx.send(Ok(Generation::from_text(reply)));
            }
        });
        let state = AppState {
            tx: std::sync::Arc::new(std::sync::Mutex::new(Some(tx))),
            model_name: std::sync::Arc::from("test-model"),
            embedder_model: std::sync::Arc::from(DEFAULT_HUB_EMBEDDER),
            ready: std::sync::Arc::new(std::sync::atomic::AtomicBool::new(true)),
            shutdown_notify: std::sync::Arc::new(tokio::sync::Notify::new()),
            metrics: Default::default(),
        };
        (state, captured)
    }

    #[tokio::test]
    async fn do_generate_hub_lane_reaches_the_worker_payload() {
        let (state, captured) = capturing_app_state("a plain answer");
        let req: GenerateRequest =
            serde_json::from_value(serde_json::json!({"prompt": "hi", "lane": "hub"})).unwrap();
        let (status, Json(resp)) = do_generate(State(state), Json(req)).await;
        assert_eq!(status, StatusCode::OK);
        assert!(resp.valid);
        let seen = captured.lock().unwrap();
        assert_eq!(seen.len(), 1);
        assert_eq!(seen[0].lane, vox_eval::qwen_reasoning::Lane::Hub);
        assert_eq!(
            seen[0].prompt, "hi",
            "the raw prompt is not wrapped host-side"
        );
        let v: serde_json::Value = serde_json::from_str(
            &crate::commands::ai::serve::worker::inference_payload("S", &seen[0]),
        )
        .unwrap();
        assert_eq!(v["lane"], "hub");
    }

    #[tokio::test]
    async fn do_generate_without_a_lane_serializes_codegen() {
        let (state, captured) = capturing_app_state("ok");
        let req: GenerateRequest =
            serde_json::from_value(serde_json::json!({"prompt": "hi"})).unwrap();
        let (status, _) = do_generate(State(state), Json(req)).await;
        assert_eq!(status, StatusCode::OK);
        let seen = captured.lock().unwrap();
        assert_eq!(seen[0].lane, vox_eval::qwen_reasoning::Lane::Codegen);
        let v: serde_json::Value = serde_json::from_str(
            &crate::commands::ai::serve::worker::inference_payload("S", &seen[0]),
        )
        .unwrap();
        assert_eq!(v["lane"], "codegen");
    }

    #[tokio::test]
    async fn unknown_lane_on_generate_is_400_before_the_worker() {
        for bad in ["bogus", "Hub", ""] {
            let (state, captured) = capturing_app_state("never used");
            let req: GenerateRequest =
                serde_json::from_value(serde_json::json!({"prompt": "hi", "lane": bad})).unwrap();
            let (status, Json(resp)) = do_generate(State(state), Json(req)).await;
            assert_eq!(status, StatusCode::BAD_REQUEST, "lane {bad:?}");
            assert!(!resp.valid, "lane {bad:?}");
            assert!(!resp.errors.is_empty(), "lane {bad:?}");
            for name in ["codegen", "hub", "agent"] {
                assert!(resp.text.contains(name), "{:?} must name {name}", resp.text);
            }
            assert_eq!(resp.tokens_generated, 0);
            assert_eq!(
                captured.lock().unwrap().len(),
                0,
                "lane {bad:?} must not reach the worker"
            );
        }
    }

    #[tokio::test]
    async fn do_generate_repair_retries_keep_the_lane() {
        // strict_json is validated by do_generate; a non-JSON reply forces the repair loop.
        let (state, captured) = capturing_app_state("this is not json");
        let req: GenerateRequest = serde_json::from_value(serde_json::json!({
            "prompt": "hi",
            "lane": "hub",
            "output_mode": "strict_json",
            "max_retries": 3
        }))
        .unwrap();
        let (status, Json(resp)) = do_generate(State(state), Json(req)).await;
        assert_eq!(status, StatusCode::OK);
        assert!(!resp.valid);
        let seen = captured.lock().unwrap();
        assert!(
            seen.len() >= 2,
            "expected repair retries, got {}",
            seen.len()
        );
        assert!(
            seen.iter()
                .all(|r| r.lane == vox_eval::qwen_reasoning::Lane::Hub),
            "every retry must carry the request's lane"
        );
    }

    #[tokio::test]
    async fn do_chat_completions_emits_tool_calls_for_a_schema_valid_offered_tool() {
        let state = fake_app_state(r#"{"name":"get_weather","arguments":{"city":"nyc"}}"#);
        let req = ChatCompletionRequest {
            messages: vec![ChatCompletionMessage {
                role: "user".to_string(),
                content: Some("what's the weather in nyc?".to_string()),
            }],
            model: None,
            max_tokens: None,
            temperature: None,
            seed: None,
            top_p: None,
            tools: Some(vec![serde_json::json!({
                "type": "function",
                "function": {"name": "get_weather", "description": "looks up the weather"}
            })]),
            lane: None,
            stream: false,
        };
        let (status, Json(resp)) = do_chat_completions(State(state), Json(req)).await;
        assert_eq!(status, StatusCode::OK);
        let message = &resp.choices[0].message;
        let tool_calls = message
            .tool_calls
            .as_ref()
            .expect("a schema-valid, offered tool name must produce tool_calls");
        assert_eq!(tool_calls[0].function.name, "get_weather");
        assert_eq!(tool_calls[0].function.arguments, r#"{"city":"nyc"}"#);
        assert!(
            message.content.is_none(),
            "a tool-call reply carries no plain-text content"
        );
        assert_eq!(resp.choices[0].finish_reason, "tool_calls");
    }

    #[tokio::test]
    async fn do_chat_completions_falls_back_to_plain_text_for_an_unoffered_tool_name() {
        // Schema-valid JSON, but `send_email` was never offered — must not be
        // surfaced as a dispatchable tool call.
        let state = fake_app_state(r#"{"name":"send_email","arguments":{}}"#);
        let req = ChatCompletionRequest {
            messages: vec![ChatCompletionMessage {
                role: "user".to_string(),
                content: Some("what's the weather?".to_string()),
            }],
            model: None,
            max_tokens: None,
            temperature: None,
            seed: None,
            top_p: None,
            tools: Some(vec![serde_json::json!({
                "type": "function",
                "function": {"name": "get_weather"}
            })]),
            lane: None,
            stream: false,
        };
        let (_status, Json(resp)) = do_chat_completions(State(state), Json(req)).await;
        let message = &resp.choices[0].message;
        assert!(
            message.tool_calls.is_none(),
            "a tool name that was never offered must never be dispatched"
        );
        assert!(message.content.is_some());
        assert_eq!(resp.choices[0].finish_reason, "stop");
    }

    fn chat_request_with_lane(lane: Option<&str>) -> ChatCompletionRequest {
        ChatCompletionRequest {
            messages: vec![ChatCompletionMessage {
                role: "user".to_string(),
                content: Some("hi".to_string()),
            }],
            model: None,
            max_tokens: None,
            temperature: None,
            seed: None,
            top_p: None,
            tools: None,
            lane: lane.map(str::to_string),
            stream: false,
        }
    }

    #[tokio::test]
    async fn unknown_lane_on_chat_is_400_before_the_worker() {
        for bad in ["bogus", "Agent", ""] {
            let (state, captured) = capturing_app_state("never used");
            let req = chat_request_with_lane(Some(bad));
            let (status, Json(resp)) = do_chat_completions(State(state), Json(req)).await;
            assert_eq!(status, StatusCode::BAD_REQUEST, "lane {bad:?}");
            let content = resp.choices[0]
                .message
                .content
                .as_deref()
                .expect("the 400 carries the parse error as content");
            for name in ["codegen", "hub", "agent"] {
                assert!(content.contains(name), "{content:?} must name {name}");
            }
            assert_eq!(resp.choices[0].finish_reason, "stop");
            assert_eq!(resp.model, "test-model");
            assert_eq!(
                captured.lock().unwrap().len(),
                0,
                "lane {bad:?} must not reach the worker"
            );
        }
    }

    #[tokio::test]
    async fn do_chat_completions_hub_lane_reaches_the_worker_as_bare_thinking() {
        let (state, captured) = capturing_app_state("a plain answer");
        let req = chat_request_with_lane(Some("hub"));
        let (status, _) = do_chat_completions(State(state), Json(req)).await;
        assert_eq!(status, StatusCode::OK);
        let seen = captured.lock().unwrap();
        assert_eq!(seen.len(), 1);
        assert_eq!(seen[0].lane, vox_eval::qwen_reasoning::Lane::Hub);
        assert!(
            seen[0].prompt.ends_with("<|im_start|>assistant\n"),
            "{:?}",
            seen[0].prompt
        );
        assert!(
            !seen[0].prompt.contains("/no_think"),
            "{:?}",
            seen[0].prompt
        );
    }

    #[tokio::test]
    async fn do_chat_completions_without_a_lane_stays_codegen() {
        let (state, captured) = capturing_app_state("ok");
        let req = chat_request_with_lane(None);
        let (status, _) = do_chat_completions(State(state), Json(req)).await;
        assert_eq!(status, StatusCode::OK);
        let seen = captured.lock().unwrap();
        assert_eq!(seen[0].lane, vox_eval::qwen_reasoning::Lane::Codegen);
        assert!(
            seen[0].prompt.ends_with("<think>\n\n</think>\n\n"),
            "{:?}",
            seen[0].prompt
        );
    }

    #[tokio::test]
    async fn do_chat_completions_with_no_tools_returns_plain_content() {
        let state = fake_app_state("just a plain answer");
        let req = ChatCompletionRequest {
            messages: vec![ChatCompletionMessage {
                role: "user".to_string(),
                content: Some("hi".to_string()),
            }],
            model: None,
            max_tokens: None,
            temperature: None,
            seed: None,
            top_p: None,
            tools: None,
            lane: None,
            stream: false,
        };
        let (status, Json(resp)) = do_chat_completions(State(state), Json(req)).await;
        assert_eq!(status, StatusCode::OK);
        let message = &resp.choices[0].message;
        assert_eq!(message.content.as_deref(), Some("just a plain answer"));
        assert!(message.tool_calls.is_none());
        assert_eq!(resp.choices[0].finish_reason, "stop");
    }

    #[tokio::test]
    async fn do_embeddings_single_input_matches_openai_schema_and_hub_embedder() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .parent()
            .and_then(|p| p.parent());
        let resolved = resolve_hub_embedder(root);
        assert_eq!(resolved, DEFAULT_HUB_EMBEDDER);

        let state = fake_app_state("unused");
        let req: EmbeddingsRequest = serde_json::from_value(serde_json::json!({
            "model": "Qwen/Qwen3-Embedding-0.6B",
            "input": "validate a vox source file"
        }))
        .expect("single input deserializes");

        let (status, Json(resp)) = do_embeddings(State(state), Json(req)).await;
        assert_eq!(status, StatusCode::OK);

        let wire = serde_json::to_value(&resp).expect("serialize response");
        assert_eq!(wire["object"], "list");
        assert_eq!(wire["model"], DEFAULT_HUB_EMBEDDER);
        assert_eq!(wire["usage"]["prompt_tokens"], 5);
        assert_eq!(wire["usage"]["total_tokens"], 5);
        let data = wire["data"].as_array().expect("data array");
        assert_eq!(data.len(), 1);
        assert_eq!(data[0]["object"], "embedding");
        assert_eq!(data[0]["index"], 0);
        let vec = data[0]["embedding"].as_array().expect("embedding array");
        assert_eq!(vec.len(), vox_actor_runtime::llm::LOCAL_EMBED_DEFAULT_DIM);
        let norm: f32 = resp.data[0]
            .embedding
            .iter()
            .map(|v| v * v)
            .sum::<f32>()
            .sqrt();
        assert!((norm - 1.0).abs() < 1e-4, "expected unit norm, got {norm}");
    }

    #[tokio::test]
    async fn do_embeddings_batch_input_preserves_indices_and_usage() {
        let state = fake_app_state("unused");
        let req: EmbeddingsRequest = serde_json::from_value(serde_json::json!({
            "input": ["run cargo tests", "check git status"]
        }))
        .expect("batch input deserializes");

        let (status, Json(resp)) = do_embeddings(State(state), Json(req)).await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(resp.object, "list");
        assert_eq!(resp.model, DEFAULT_HUB_EMBEDDER);
        assert_eq!(resp.data.len(), 2);
        assert_eq!(resp.data[0].index, 0);
        assert_eq!(resp.data[1].index, 1);
        assert_eq!(resp.usage.prompt_tokens, 6);
        assert_eq!(resp.usage.total_tokens, 6);
        assert_ne!(resp.data[0].embedding, resp.data[1].embedding);
    }

    #[tokio::test]
    async fn do_embeddings_rejects_empty_batch() {
        let state = fake_app_state("unused");
        let req: EmbeddingsRequest =
            serde_json::from_value(serde_json::json!({"input": []})).expect("empty batch parses");
        let (status, Json(resp)) = do_embeddings(State(state), Json(req)).await;
        assert_eq!(status, StatusCode::BAD_REQUEST);
        assert!(resp.data.is_empty());
    }

    #[tokio::test]
    async fn admin_shutdown_loopback_initiates_shutdown_and_drops_worker() {
        let (tx, rx) = std::sync::mpsc::sync_channel::<InferenceRequest>(8);
        let shutdown_notify = std::sync::Arc::new(tokio::sync::Notify::new());
        let state = AppState {
            tx: std::sync::Arc::new(std::sync::Mutex::new(Some(tx))),
            model_name: std::sync::Arc::from("test-model"),
            embedder_model: std::sync::Arc::from(DEFAULT_HUB_EMBEDDER),
            ready: std::sync::Arc::new(std::sync::atomic::AtomicBool::new(true)),
            shutdown_notify: shutdown_notify.clone(),
            metrics: Default::default(),
        };

        let worker_join = std::thread::spawn(move || {
            // Worker thread exits when sender is dropped and channel hangs up
            while let Ok(req) = rx.recv() {
                let _ = req.reply.send(Ok(Generation::from_text("ok")));
            }
            "worker_clean_exit"
        });

        let peer: SocketAddr = "127.0.0.1:54321".parse().unwrap();
        let notified = shutdown_notify.notified();
        tokio::pin!(notified);

        let mut ext = Extensions::new();
        ext.insert(ConnectInfo(peer));

        let resp = admin_shutdown(State(state.clone()), ext, HeaderMap::new())
            .await
            .into_response();

        assert_eq!(resp.status(), StatusCode::OK);
        // Shutdown notification must have been received
        tokio::time::timeout(std::time::Duration::from_millis(500), notified)
            .await
            .expect("shutdown notification received");

        // Worker thread should finish cleanly because sender was dropped
        let worker_res = worker_join.join().expect("thread join");
        assert_eq!(worker_res, "worker_clean_exit");
    }

    #[tokio::test]
    async fn admin_shutdown_rejects_non_loopback() {
        let state = fake_app_state("unused");
        let peer: SocketAddr = "192.168.1.100:54321".parse().unwrap();
        let mut ext = Extensions::new();
        ext.insert(ConnectInfo(peer));
        let resp = admin_shutdown(State(state), ext, HeaderMap::new())
            .await
            .into_response();
        assert_eq!(resp.status(), StatusCode::FORBIDDEN);
    }

    #[tokio::test]
    async fn admin_shutdown_over_live_axum_serve_exits_gracefully() {
        use axum::{Router, routing::post};

        let (tx, rx) = std::sync::mpsc::sync_channel::<InferenceRequest>(8);
        let shutdown_notify = std::sync::Arc::new(tokio::sync::Notify::new());
        let state = AppState {
            tx: std::sync::Arc::new(std::sync::Mutex::new(Some(tx))),
            model_name: std::sync::Arc::from("test-model"),
            embedder_model: std::sync::Arc::from(DEFAULT_HUB_EMBEDDER),
            ready: std::sync::Arc::new(std::sync::atomic::AtomicBool::new(true)),
            shutdown_notify: shutdown_notify.clone(),
            metrics: Default::default(),
        };

        let app = Router::new()
            .route("/v1/admin/shutdown", post(admin_shutdown))
            .with_state(state);

        let listener = tokio::net::TcpListener::bind("127.0.0.1:0")
            .await
            .expect("bind loopback");
        let addr = listener.local_addr().expect("local addr");

        let server_task = tokio::spawn(async move {
            axum::serve(
                listener,
                app.into_make_service_with_connect_info::<SocketAddr>(),
            )
            .with_graceful_shutdown(async move {
                shutdown_notify.notified().await;
            })
            .await
        });

        let client = reqwest::Client::builder()
            .no_proxy()
            .build()
            .expect("client");
        let resp = client
            .post(format!("http://{addr}/v1/admin/shutdown"))
            .send()
            .await
            .expect("POST /v1/admin/shutdown");
        assert_eq!(resp.status(), reqwest::StatusCode::OK);

        let serve_res = tokio::time::timeout(std::time::Duration::from_secs(2), server_task)
            .await
            .expect("server exits promptly")
            .expect("join server");
        assert!(serve_res.is_ok());
        assert!(rx.recv().is_err(), "worker channel sender dropped cleanly");
    }
}
