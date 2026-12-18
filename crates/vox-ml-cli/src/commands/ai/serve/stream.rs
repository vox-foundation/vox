//! OpenAI-style SSE streaming for `/v1/completions` (and its aliases) and
//! `/v1/chat/completions`. `"stream": true` selects it; otherwise the routes
//! answer with the plain JSON handlers.
//!
//! Requests whose output is validated or repaired (`output_mode`, `tools`)
//! cannot be streamed token by token: they run to completion and are sent as
//! one chunk, so streaming clients still get a well-formed stream.

use std::convert::Infallible;

use axum::{
    Json,
    extract::State,
    http::StatusCode,
    response::{
        IntoResponse, Response,
        sse::{Event, KeepAlive, Sse},
    },
};
use serde_json::{Value, json};

use super::handlers::{AppState, chat_generate_request, do_chat_completions, do_generate, submit};
use super::prompt::prompt_for_output_mode;
use super::schema::{ChatCompletionRequest, GenerateRequest};
use super::worker::InferenceRequest;
use crate::commands::ai::model_id::mismatched_model_error;
use vox_eval::qwen_reasoning::Lane;

#[derive(Clone, Copy, PartialEq)]
enum Shape {
    Completion,
    Chat,
}

struct Chunks {
    id: String,
    created: u64,
    model: String,
    shape: Shape,
}

impl Chunks {
    fn new(state: &AppState, shape: Shape) -> Self {
        let prefix = match shape {
            Shape::Completion => "cmpl",
            Shape::Chat => "chatcmpl",
        };
        Self {
            id: format!("{prefix}-{}", uuid::Uuid::new_v4()),
            created: std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_secs())
                .unwrap_or(0),
            model: state.model_name.to_string(),
            shape,
        }
    }

    /// `body` is the choice's `text` (completions) or `delta` (chat).
    fn event(&self, body: Value, finish: Option<&str>, usage: Option<Value>) -> Event {
        let (object, key) = match self.shape {
            Shape::Completion => ("text_completion", "text"),
            Shape::Chat => ("chat.completion.chunk", "delta"),
        };
        let mut chunk = json!({
            "id": self.id,
            "object": object,
            "created": self.created,
            "model": self.model,
            "choices": [{ "index": 0, key: body, "finish_reason": finish }],
        });
        if let Some(usage) = usage {
            chunk["usage"] = usage;
        }
        Event::default().data(chunk.to_string())
    }

    fn piece(&self, text: &str) -> Event {
        match self.shape {
            Shape::Completion => self.event(json!(text), None, None),
            Shape::Chat => self.event(json!({ "content": text }), None, None),
        }
    }

    fn finish(&self, reason: &str, usage: Option<Value>) -> Event {
        let empty = match self.shape {
            Shape::Completion => json!(""),
            Shape::Chat => json!({}),
        };
        self.event(empty, Some(reason), usage)
    }
}

fn done() -> Event {
    Event::default().data("[DONE]")
}

fn error_event(message: &str) -> Event {
    Event::default().data(json!({ "error": { "message": message } }).to_string())
}

fn sse(events: Vec<Event>) -> Response {
    let (tx, rx) = tokio::sync::mpsc::unbounded_channel();
    for e in events {
        let _ = tx.send(e);
    }
    sse_from(rx)
}

fn sse_from(rx: tokio::sync::mpsc::UnboundedReceiver<Event>) -> Response {
    let stream = futures_util::stream::unfold(rx, |mut rx| async move {
        rx.recv().await.map(|e| (Ok::<Event, Infallible>(e), rx))
    });
    Sse::new(stream)
        .keep_alive(KeepAlive::default())
        .into_response()
}

/// The lane to stream with, or `None` when the request must take the JSON
/// path so its error (bad lane, wrong model) is reported with a status code.
fn stream_lane(state: &AppState, model: Option<&str>, lane: Option<&str>) -> Option<Lane> {
    if mismatched_model_error(model, state.model_name.as_ref()).is_some() {
        return None;
    }
    match lane {
        None => Some(Lane::Codegen),
        Some(raw) => Lane::parse(raw).ok(),
    }
}

/// `POST /v1/completions`, `/v1/generate`, `/generate`.
pub async fn generate_route(
    State(state): State<AppState>,
    Json(req): Json<GenerateRequest>,
) -> Response {
    let lane = match (
        req.stream,
        stream_lane(&state, req.model.as_deref(), req.lane.as_deref()),
    ) {
        (true, Some(lane)) => lane,
        _ => return do_generate(State(state), Json(req)).await.into_response(),
    };
    let chunks = Chunks::new(&state, Shape::Completion);
    if req.output_mode.is_some() {
        let (status, Json(resp)) = do_generate(State(state), Json(req)).await;
        if status != StatusCode::OK {
            return (status, Json(resp)).into_response();
        }
        return sse(vec![
            chunks.piece(&resp.text),
            chunks.finish("stop", None),
            done(),
        ]);
    }
    stream_tokens(state, req, lane, chunks).await
}

/// `POST /v1/chat/completions`.
pub async fn chat_route(
    State(state): State<AppState>,
    Json(req): Json<ChatCompletionRequest>,
) -> Response {
    let lane = match (
        req.stream,
        stream_lane(&state, req.model.as_deref(), req.lane.as_deref()),
    ) {
        (true, Some(lane)) => lane,
        _ => {
            return do_chat_completions(State(state), Json(req))
                .await
                .into_response();
        }
    };
    let chunks = Chunks::new(&state, Shape::Chat);
    if req.tools.as_ref().is_some_and(|t| !t.is_empty()) {
        let (status, Json(resp)) = do_chat_completions(State(state), Json(req)).await;
        if status != StatusCode::OK {
            return (status, Json(resp)).into_response();
        }
        let Some(choice) = resp.choices.first() else {
            return sse(vec![error_event("empty completion"), done()]);
        };
        let mut delta = serde_json::to_value(&choice.message).unwrap_or_else(|_| json!({}));
        if let Some(calls) = delta.get_mut("tool_calls").and_then(|c| c.as_array_mut()) {
            for (i, call) in calls.iter_mut().enumerate() {
                call["index"] = json!(i);
            }
        }
        return sse(vec![
            chunks.event(delta, None, None),
            chunks.finish(choice.finish_reason, None),
            done(),
        ]);
    }
    let generate_req = chat_generate_request(&req, lane);
    stream_tokens(state, generate_req, lane, chunks).await
}

async fn stream_tokens(
    state: AppState,
    req: GenerateRequest,
    lane: Lane,
    chunks: Chunks,
) -> Response {
    let start = std::time::Instant::now();
    let request = state.metrics.begin_request(true);
    let (tok_tx, mut tok_rx) = tokio::sync::mpsc::unbounded_channel::<String>();
    let (reply_tx, reply_rx) = tokio::sync::oneshot::channel();
    let ir = InferenceRequest {
        prompt: prompt_for_output_mode(&req.prompt, None),
        max_tokens: req.max_tokens,
        temperature: req.temperature,
        seed: req.seed,
        top_p: req.top_p,
        top_k: 40,
        output_mode: None,
        system_prompt: req.system_prompt.clone(),
        lane,
        reply: reply_tx,
        tokens: Some(tok_tx),
    };
    if !submit(&state, ir).await {
        state.metrics.record_failure();
        return (
            StatusCode::SERVICE_UNAVAILABLE,
            Json(json!({ "error": { "message": "Inference worker unavailable" } })),
        )
            .into_response();
    }

    let (ev_tx, ev_rx) = tokio::sync::mpsc::unbounded_channel::<Event>();
    let metrics = state.metrics.clone();
    tokio::spawn(async move {
        let _request = request;
        let ttft = || start.elapsed().as_millis() as u64;
        if chunks.shape == Shape::Chat {
            let _ = ev_tx.send(chunks.event(json!({ "role": "assistant" }), None, None));
        }
        let mut sent_any = false;
        let mut client_gone = false;
        // The worker drops the token sender once the generation ends. Waiting on
        // `ev_tx.closed()` too notices a client that left during prefill.
        loop {
            let piece = tokio::select! {
                piece = tok_rx.recv() => piece,
                _ = ev_tx.closed() => {
                    client_gone = true;
                    break;
                }
            };
            let Some(piece) = piece else { break };
            if !sent_any {
                metrics.record_ttft(ttft());
                sent_any = true;
            }
            if ev_tx.send(chunks.piece(&piece)).is_err() {
                client_gone = true;
                break;
            }
        }
        // Closing the token channel makes the backend stop decoding.
        drop(tok_rx);
        match reply_rx
            .await
            .unwrap_or_else(|_| Err("Worker dropped".into()))
        {
            Ok(g) => {
                metrics.record_generation(&g);
                if client_gone {
                    return;
                }
                // A backend without streaming support sends no pieces.
                if !sent_any && !g.text.is_empty() {
                    metrics.record_ttft(ttft());
                    let _ = ev_tx.send(chunks.piece(&g.text));
                }
                let (p, c) = (g.stat_u64("prompt_tokens"), g.stat_u64("completion_tokens"));
                let usage = p.zip(c).map(|(p, c)| {
                    json!({ "prompt_tokens": p, "completion_tokens": c, "total_tokens": p + c })
                });
                let _ = ev_tx.send(chunks.finish(g.finish_reason(), usage));
            }
            Err(e) => {
                metrics.record_failure();
                let _ = ev_tx.send(error_event(&e));
            }
        }
        let _ = ev_tx.send(done());
    });
    sse_from(ev_rx)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::commands::ai::serve::handlers::{DEFAULT_HUB_EMBEDDER, metrics};
    use crate::commands::ai::serve::worker::Generation;

    /// A worker that streams `pieces` (when asked to) and then replies with stats.
    fn streaming_state(pieces: &'static [&'static str], stream_supported: bool) -> AppState {
        let (tx, rx) = std::sync::mpsc::sync_channel::<InferenceRequest>(8);
        std::thread::spawn(move || {
            while let Ok(req) = rx.recv() {
                if stream_supported && let Some(tokens) = req.tokens.as_ref() {
                    for p in pieces {
                        let _ = tokens.send(p.to_string());
                    }
                }
                let text: String = pieces.concat();
                let stats = json!({
                    "generated_text": text, "prompt_tokens": 7,
                    "completion_tokens": pieces.len(), "stop_reason": "eos",
                });
                let _ = req.reply.send(Generation::parse(&stats.to_string()));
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

    async fn body(resp: Response) -> (StatusCode, String, String) {
        let status = resp.status();
        let ctype = resp
            .headers()
            .get(axum::http::header::CONTENT_TYPE)
            .map(|v| v.to_str().unwrap().to_string())
            .unwrap_or_default();
        let bytes = axum::body::to_bytes(resp.into_body(), usize::MAX)
            .await
            .unwrap();
        (status, ctype, String::from_utf8(bytes.to_vec()).unwrap())
    }

    /// The JSON payloads of every `data:` line, `[DONE]` kept as a string.
    fn data_lines(text: &str) -> Vec<Value> {
        text.lines()
            .filter_map(|l| l.strip_prefix("data: "))
            .map(|d| serde_json::from_str(d).unwrap_or_else(|_| json!(d)))
            .collect()
    }

    fn req<T: serde::de::DeserializeOwned>(v: Value) -> Json<T> {
        Json(serde_json::from_value(v).unwrap())
    }

    #[tokio::test]
    async fn streamed_completion_sends_each_piece_then_finish_usage_and_done() {
        let state = streaming_state(&["Hel", "lo"], true);
        let resp = generate_route(
            State(state.clone()),
            req(json!({"prompt": "hi", "stream": true})),
        )
        .await;
        let (status, ctype, text) = body(resp).await;
        assert_eq!(status, StatusCode::OK);
        assert!(ctype.starts_with("text/event-stream"), "{ctype}");
        let data = data_lines(&text);
        assert_eq!(data.len(), 4, "{text}");
        assert_eq!(data[0]["choices"][0]["text"], "Hel");
        assert_eq!(data[1]["choices"][0]["text"], "lo");
        assert_eq!(data[0]["object"], "text_completion");
        assert_eq!(data[2]["choices"][0]["finish_reason"], "stop");
        assert_eq!(data[2]["usage"]["total_tokens"], 9);
        assert_eq!(data[3], "[DONE]");

        let m = state.metrics.render("test-model");
        assert!(
            m.contains("vox_serve_requests_streamed_total{model=\"test-model\"} 1"),
            "{m}"
        );
        assert!(
            m.contains("vox_serve_time_to_first_token_ms_count{model=\"test-model\"} 1"),
            "{m}"
        );
        assert!(
            m.contains("vox_serve_completion_tokens_total{model=\"test-model\"} 2"),
            "{m}"
        );
    }

    #[tokio::test]
    async fn streamed_chat_opens_with_role_and_sends_content_deltas() {
        let state = streaming_state(&["a", "b"], true);
        let resp = chat_route(
            State(state),
            req(json!({"messages": [{"role": "user", "content": "hi"}], "stream": true})),
        )
        .await;
        let (_, _, text) = body(resp).await;
        let data = data_lines(&text);
        assert_eq!(data[0]["object"], "chat.completion.chunk");
        assert_eq!(data[0]["choices"][0]["delta"]["role"], "assistant");
        assert_eq!(data[1]["choices"][0]["delta"]["content"], "a");
        assert_eq!(data[2]["choices"][0]["delta"]["content"], "b");
        assert_eq!(data[3]["choices"][0]["finish_reason"], "stop");
        assert_eq!(data.last().unwrap(), "[DONE]");
    }

    #[tokio::test]
    async fn backend_without_streaming_still_sends_the_whole_text_once() {
        let state = streaming_state(&["whole ", "reply"], false);
        let resp = generate_route(State(state), req(json!({"prompt": "hi", "stream": true}))).await;
        let (_, _, text) = body(resp).await;
        let data = data_lines(&text);
        assert_eq!(data[0]["choices"][0]["text"], "whole reply");
        assert_eq!(data.len(), 3, "{text}");
    }

    #[tokio::test]
    async fn stream_false_keeps_the_json_response() {
        let state = streaming_state(&["x"], true);
        let resp = generate_route(State(state), req(json!({"prompt": "hi"}))).await;
        let (status, ctype, text) = body(resp).await;
        assert_eq!(status, StatusCode::OK);
        assert!(ctype.starts_with("application/json"), "{ctype}");
        let v: Value = serde_json::from_str(&text).unwrap();
        assert_eq!(v["text"], "x");
        assert_eq!(v["tokens_generated"], 1);
    }

    #[tokio::test]
    async fn streaming_request_with_bad_lane_is_a_json_400() {
        let state = streaming_state(&["x"], true);
        let resp = generate_route(
            State(state),
            req(json!({"prompt": "hi", "stream": true, "lane": "bogus"})),
        )
        .await;
        let (status, ctype, _) = body(resp).await;
        assert_eq!(status, StatusCode::BAD_REQUEST);
        assert!(ctype.starts_with("application/json"), "{ctype}");
    }

    #[tokio::test]
    async fn streamed_chat_with_tools_sends_tool_call_in_one_chunk() {
        let state = streaming_state(
            &[r#"{"name": "get_weather", "arguments": {"city": "Oslo"}}"#],
            true,
        );
        let resp = chat_route(
            State(state),
            req(json!({
                "messages": [{"role": "user", "content": "weather?"}],
                "tools": [{"type": "function", "function": {"name": "get_weather"}}],
                "stream": true,
            })),
        )
        .await;
        let (_, _, text) = body(resp).await;
        let data = data_lines(&text);
        let call = &data[0]["choices"][0]["delta"]["tool_calls"][0];
        assert_eq!(call["index"], 0);
        assert_eq!(call["function"]["name"], "get_weather");
        assert_eq!(data[1]["choices"][0]["finish_reason"], "tool_calls");
        assert_eq!(data[2], "[DONE]");
    }

    #[tokio::test]
    async fn client_disconnect_stops_generation_and_is_counted_as_cancelled() {
        // A worker that keeps sending until the receiver is closed.
        let (tx, rx) = std::sync::mpsc::sync_channel::<InferenceRequest>(8);
        let (sent_tx, sent_rx) = std::sync::mpsc::channel::<usize>();
        std::thread::spawn(move || {
            while let Ok(req) = rx.recv() {
                let tokens = req.tokens.clone().unwrap();
                let mut n = 0;
                while n < 100_000 && tokens.send("t".into()).is_ok() {
                    n += 1;
                    std::thread::sleep(std::time::Duration::from_millis(1));
                }
                let _ = sent_tx.send(n);
                let stats = json!({"generated_text": "", "completion_tokens": n, "stop_reason": "cancelled"});
                let _ = req.reply.send(Generation::parse(&stats.to_string()));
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
        let resp = generate_route(
            State(state.clone()),
            req(json!({"prompt": "hi", "stream": true})),
        )
        .await;
        tokio::time::sleep(std::time::Duration::from_millis(30)).await;
        drop(resp);
        let n = tokio::task::spawn_blocking(move || {
            sent_rx.recv_timeout(std::time::Duration::from_secs(10))
        })
        .await
        .unwrap()
        .expect("worker never stopped after the client went away");
        assert!(n < 100_000, "generation ran to the end: {n}");
        // The spawned task records the cancelled generation after the reply.
        for _ in 0..100 {
            if state
                .metrics
                .render("m")
                .contains("reason=\"cancelled\"} 1")
            {
                break;
            }
            tokio::time::sleep(std::time::Duration::from_millis(10)).await;
        }
        let rendered = metrics(State(state)).await.into_response();
        let (_, _, text) = body(rendered).await;
        assert!(text.contains("reason=\"cancelled\"} 1"), "{text}");
        assert!(
            text.contains("vox_serve_requests_in_flight{model=\"test-model\"} 0"),
            "{text}"
        );
    }

    fn state_with_worker(tx: std::sync::mpsc::SyncSender<InferenceRequest>) -> AppState {
        AppState {
            tx: std::sync::Arc::new(std::sync::Mutex::new(Some(tx))),
            model_name: std::sync::Arc::from("test-model"),
            embedder_model: std::sync::Arc::from(DEFAULT_HUB_EMBEDDER),
            ready: std::sync::Arc::new(std::sync::atomic::AtomicBool::new(true)),
            shutdown_notify: std::sync::Arc::new(tokio::sync::Notify::new()),
            metrics: Default::default(),
        }
    }

    #[tokio::test]
    async fn a_disconnect_during_prefill_closes_the_token_channel_before_any_token() {
        // "Prefill" lasts 200 ms with no piece. The worker records when it
        // first sees the token channel closed; it sends a piece only if it
        // never does.
        let (tx, rx) = std::sync::mpsc::sync_channel::<InferenceRequest>(8);
        let (seen_tx, seen_rx) = std::sync::mpsc::channel::<Option<std::time::Instant>>();
        std::thread::spawn(move || {
            while let Ok(req) = rx.recv() {
                let tokens = req.tokens.clone().unwrap();
                let deadline = std::time::Instant::now() + std::time::Duration::from_millis(200);
                let mut seen = None;
                while std::time::Instant::now() < deadline {
                    if tokens.is_closed() {
                        seen = Some(std::time::Instant::now());
                        break;
                    }
                    std::thread::sleep(std::time::Duration::from_millis(2));
                }
                if seen.is_none() {
                    let _ = tokens.send("late".into());
                }
                let _ = seen_tx.send(seen);
                let stats = json!({"generated_text": "", "stop_reason": "cancelled"});
                let _ = req.reply.send(Generation::parse(&stats.to_string()));
            }
        });
        let state = state_with_worker(tx);
        let resp = generate_route(State(state), req(json!({"prompt": "hi", "stream": true}))).await;
        tokio::time::sleep(std::time::Duration::from_millis(30)).await;
        let dropped_at = std::time::Instant::now();
        drop(resp);
        let seen = tokio::task::spawn_blocking(move || {
            seen_rx.recv_timeout(std::time::Duration::from_secs(5))
        })
        .await
        .unwrap()
        .expect("worker never finished");
        let seen = seen.expect("the token channel stayed open until the first token");
        assert!(
            seen.duration_since(dropped_at) < std::time::Duration::from_millis(100),
            "closure noticed {:?} after the disconnect",
            seen.duration_since(dropped_at)
        );
    }

    #[tokio::test]
    async fn a_queued_request_whose_client_left_is_skipped_and_counted_as_cancelled() {
        // The worker is "busy" until the gate opens; by then the client is gone.
        let (tx, rx) = std::sync::mpsc::sync_channel::<InferenceRequest>(8);
        let (gate_tx, gate_rx) = std::sync::mpsc::channel::<()>();
        let (ran_tx, ran_rx) = std::sync::mpsc::channel::<bool>();
        std::thread::spawn(move || {
            while let Ok(req) = rx.recv() {
                let _ = gate_rx.recv();
                let Some(req) = crate::commands::ai::serve::worker::skip_if_closed(req) else {
                    let _ = ran_tx.send(false);
                    continue;
                };
                let _ = ran_tx.send(true);
                let stats = json!({"generated_text": "x", "stop_reason": "eos"});
                let _ = req.reply.send(Generation::parse(&stats.to_string()));
            }
        });
        let state = state_with_worker(tx);
        let resp = generate_route(
            State(state.clone()),
            req(json!({"prompt": "hi", "stream": true})),
        )
        .await;
        drop(resp);
        tokio::time::sleep(std::time::Duration::from_millis(100)).await;
        gate_tx.send(()).unwrap();
        let ran = tokio::task::spawn_blocking(move || {
            ran_rx.recv_timeout(std::time::Duration::from_secs(5))
        })
        .await
        .unwrap()
        .expect("worker never dequeued");
        assert!(!ran, "a request nobody waits for must not run");
        for _ in 0..100 {
            if state
                .metrics
                .render("m")
                .contains("reason=\"cancelled\"} 1")
            {
                break;
            }
            tokio::time::sleep(std::time::Duration::from_millis(10)).await;
        }
        let text = state.metrics.render("test-model");
        assert!(text.contains("reason=\"cancelled\"} 1"), "{text}");
        assert!(
            text.contains("vox_serve_requests_failed_total{model=\"test-model\"} 0"),
            "a skipped request is cancelled, not failed: {text}"
        );
    }
}
