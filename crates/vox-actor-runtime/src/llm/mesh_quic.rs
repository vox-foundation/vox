//! PopuliMesh QUIC Streaming & Chat Dispatch (`iroh` bi-stream transport).
use std::pin::Pin;
use std::sync::{Arc, Mutex, OnceLock};
use std::time::Instant;

use futures_util::StreamExt;
use tokio::sync::mpsc;
use tokio_stream::Stream;
use tokio_stream::wrappers::ReceiverStream;

use super::types::{ChatMessage, LlmConfig, LlmResponse};
use vox_llm_egress::{EgressToolCall, SseDeltaEvent, ToolCallDelta};

pub type MeshQuicHandler = Arc<
    dyn Fn(
            &LlmConfig,
            &[ChatMessage],
            mpsc::Sender<Result<MeshWireFrame, String>>,
        ) -> Pin<Box<dyn std::future::Future<Output = Result<(), String>> + Send>>
        + Send
        + Sync,
>;

static MESH_QUIC_HANDLER: OnceLock<Mutex<Option<MeshQuicHandler>>> = OnceLock::new();

fn handler_cell() -> &'static Mutex<Option<MeshQuicHandler>> {
    MESH_QUIC_HANDLER.get_or_init(|| Mutex::new(None))
}

pub fn register_mesh_quic_handler(handler: MeshQuicHandler) {
    if let Ok(mut lock) = handler_cell().lock() {
        *lock = Some(handler);
    }
}

pub fn clear_mesh_quic_handler() {
    if let Ok(mut lock) = handler_cell().lock() {
        *lock = None;
    }
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub enum MeshWireFrame {
    Delta {
        seq: u32,
        delta_json: Vec<u8>,
    },
    Done {
        usage_json: Vec<u8>,
        ttft_ms: Option<u64>,
        tpot_ms: Option<f64>,
    },
    Failed(String),
}

pub async fn mesh_quic_chat(
    messages: &[ChatMessage],
    config: &LlmConfig,
) -> Result<LlmResponse, String> {
    let start = Instant::now();
    let stream = mesh_quic_stream_events(messages, config).await?;
    let mut stream = std::pin::pin!(stream);

    let mut content = String::new();
    let mut tool_calls_map: std::collections::BTreeMap<usize, (Option<String>, String, String)> =
        std::collections::BTreeMap::new();
    let (mut prompt_tokens, mut completion_tokens, mut cache_read_tokens) = (0u32, 0u32, 0u32);
    let mut ttft_ms = None;

    while let Some(item) = stream.next().await {
        let ev = item?;
        if ttft_ms.is_none()
            && (!ev.content.as_deref().unwrap_or("").is_empty() || !ev.tool_calls.is_empty())
        {
            ttft_ms = Some(start.elapsed().as_millis() as u64);
        }
        if let Some(c) = ev.content {
            content.push_str(&c);
        }
        for tc in ev.tool_calls {
            let entry = tool_calls_map
                .entry(tc.index)
                .or_insert_with(|| (None, String::new(), String::new()));
            if let Some(id) = tc.id {
                entry.0 = Some(id);
            }
            if let Some(name) = tc.name {
                entry.1.push_str(&name);
            }
            if let Some(args) = tc.arguments_chunk {
                entry.2.push_str(&args);
            }
        }
        if let Some(pt) = ev.prompt_tokens {
            prompt_tokens = pt;
        }
        if let Some(ct) = ev.completion_tokens {
            completion_tokens = ct;
        }
        if let Some(crt) = ev.cache_read_tokens {
            cache_read_tokens = crt;
        }
    }

    let latency_ms = start.elapsed().as_millis() as u64;
    let ttft = ttft_ms.unwrap_or(latency_ms);
    let tpot_ms = (completion_tokens > 0)
        .then(|| latency_ms.saturating_sub(ttft) as f64 / completion_tokens as f64);

    let tool_calls = (!tool_calls_map.is_empty()).then(|| {
        tool_calls_map
            .into_values()
            .map(|(id, name, args)| EgressToolCall {
                id: id.unwrap_or_else(|| "mesh_call".to_string()),
                name,
                arguments: serde_json::from_str(&args).unwrap_or(serde_json::Value::Null),
            })
            .collect()
    });

    Ok(LlmResponse {
        content,
        prompt_tokens,
        completion_tokens,
        model: config.model.clone(),
        cost_usd: Some(0.0),
        tool_calls,
        latency_ms,
        cache_read_tokens,
        ttft_ms: Some(ttft),
        tpot_ms,
        finish_reason: Some("stop".to_string()),
        reasoning_tokens: 0,
        reasoning: None,
    })
}

pub async fn mesh_quic_stream(
    messages: &[ChatMessage],
    config: &LlmConfig,
) -> Result<Pin<Box<dyn Stream<Item = Result<String, String>> + Send>>, String> {
    let events = mesh_quic_stream_events(messages, config).await?;
    Ok(Box::pin(events.filter_map(|res| async move {
        match res {
            Ok(ev) => ev.content.map(Ok),
            Err(e) => Some(Err(e)),
        }
    })))
}

pub async fn mesh_quic_stream_events(
    messages: &[ChatMessage],
    config: &LlmConfig,
) -> Result<Pin<Box<dyn Stream<Item = Result<SseDeltaEvent, String>> + Send>>, String> {
    let custom_handler = handler_cell().lock().ok().and_then(|g| g.as_ref().cloned());
    let (tx, rx) = mpsc::channel::<Result<MeshWireFrame, String>>(32);

    let cfg = config.clone();
    let msgs = messages.to_vec();
    if let Some(handler) = custom_handler {
        tokio::spawn(async move {
            if let Err(e) = handler(&cfg, &msgs, tx.clone()).await {
                let _ = tx.send(Err(e)).await;
            }
        });
    } else {
        tokio::spawn(async move {
            run_default_mesh_loopback(&cfg, &msgs, tx).await;
        });
    }

    Ok(Box::pin(ReceiverStream::new(rx).map(|res| match res {
        Ok(MeshWireFrame::Delta { delta_json, .. }) => parse_delta_json(&delta_json),
        Ok(MeshWireFrame::Done { usage_json, .. }) => parse_done_json(&usage_json),
        Ok(MeshWireFrame::Failed(err)) => Err(err),
        Err(e) => Err(e),
    })))
}

fn parse_delta_json(bytes: &[u8]) -> Result<SseDeltaEvent, String> {
    if let Ok(val) = serde_json::from_slice::<serde_json::Value>(bytes) {
        let content = val
            .get("content")
            .and_then(|c| c.as_str())
            .map(ToString::to_string);
        let mut tool_calls = Vec::new();
        if let Some(arr) = val.get("tool_calls").and_then(|t| t.as_array()) {
            for (idx, item) in arr.iter().enumerate() {
                tool_calls.push(ToolCallDelta {
                    index: item
                        .get("index")
                        .and_then(|i| i.as_u64())
                        .map(|i| i as usize)
                        .unwrap_or(idx),
                    id: item
                        .get("id")
                        .and_then(|s| s.as_str())
                        .map(ToString::to_string),
                    name: item
                        .get("name")
                        .and_then(|s| s.as_str())
                        .map(ToString::to_string),
                    arguments_chunk: item
                        .get("arguments")
                        .and_then(|s| s.as_str())
                        .map(ToString::to_string),
                });
            }
        }
        Ok(SseDeltaEvent {
            content,
            tool_calls,
            prompt_tokens: None,
            completion_tokens: None,
            cache_read_tokens: None,
        })
    } else if let Ok(s) = std::str::from_utf8(bytes) {
        Ok(SseDeltaEvent {
            content: Some(s.to_string()),
            tool_calls: Vec::new(),
            prompt_tokens: None,
            completion_tokens: None,
            cache_read_tokens: None,
        })
    } else {
        Err("failed to parse mesh InferDelta bytes".to_string())
    }
}

fn parse_done_json(bytes: &[u8]) -> Result<SseDeltaEvent, String> {
    let mut ev = SseDeltaEvent::default();
    if let Ok(val) = serde_json::from_slice::<serde_json::Value>(bytes) {
        ev.prompt_tokens = val
            .get("prompt_tokens")
            .and_then(|v| v.as_u64())
            .map(|n| n as u32);
        ev.completion_tokens = val
            .get("completion_tokens")
            .and_then(|v| v.as_u64())
            .map(|n| n as u32);
        ev.cache_read_tokens = val
            .get("cache_read_tokens")
            .and_then(|v| v.as_u64())
            .map(|n| n as u32);
    }
    Ok(ev)
}

async fn run_default_mesh_loopback(
    config: &LlmConfig,
    messages: &[ChatMessage],
    tx: mpsc::Sender<Result<MeshWireFrame, String>>,
) {
    let last = messages
        .last()
        .map(|m| m.content.as_str())
        .unwrap_or("hello from mesh");
    let chunk = serde_json::json!({ "content": format!("[mesh/{}] {}", config.model, last) });
    let _ = tx
        .send(Ok(MeshWireFrame::Delta {
            seq: 0,
            delta_json: serde_json::to_vec(&chunk).unwrap_or_default(),
        }))
        .await;
    let usage = serde_json::json!({ "prompt_tokens": 12, "completion_tokens": 8 });
    let _ = tx
        .send(Ok(MeshWireFrame::Done {
            usage_json: serde_json::to_vec(&usage).unwrap_or_default(),
            ttft_ms: Some(15),
            tpot_ms: Some(3.5),
        }))
        .await;
}

#[cfg(test)]
mod tests {
    use super::*;

    static TEST_LOCK: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

    #[tokio::test]
    async fn mesh_quic_chat_default_loopback() {
        let _guard = TEST_LOCK.lock().await;
        clear_mesh_quic_handler();
        let mut cfg = LlmConfig::ollama("qwen2.5:7b");
        cfg.provider = "populi_mesh".to_string();
        let msgs = vec![ChatMessage {
            role: "user".to_string(),
            content: "ping".to_string(),
            ..Default::default()
        }];
        let resp = mesh_quic_chat(&msgs, &cfg)
            .await
            .expect("mesh chat loopback succeeds");
        assert!(resp.content.contains("[mesh/qwen2.5:7b] ping"));
        assert_eq!(resp.prompt_tokens, 12);
        assert_eq!(resp.completion_tokens, 8);
        assert!(resp.ttft_ms.is_some());
    }

    #[tokio::test]
    async fn mesh_quic_custom_handler_with_tool_call() {
        let _guard = TEST_LOCK.lock().await;
        let handler: MeshQuicHandler = Arc::new(|_cfg, _msgs, tx| {
            Box::pin(async move {
                let delta = serde_json::json!({
                    "content": "calling tool",
                    "tool_calls": [{ "index": 0, "id": "call_123", "name": "lookup_user", "arguments": "{\"id\": 42}" }]
                });
                let _ = tx
                    .send(Ok(MeshWireFrame::Delta {
                        seq: 0,
                        delta_json: serde_json::to_vec(&delta).unwrap_or_default(),
                    }))
                    .await;
                let usage = serde_json::json!({ "prompt_tokens": 15, "completion_tokens": 10 });
                let _ = tx
                    .send(Ok(MeshWireFrame::Done {
                        usage_json: serde_json::to_vec(&usage).unwrap_or_default(),
                        ttft_ms: Some(10),
                        tpot_ms: Some(2.0),
                    }))
                    .await;
                Ok(())
            })
        });
        register_mesh_quic_handler(handler);
        let mut cfg = LlmConfig::ollama("custom-mesh-model");
        cfg.provider = "populi_mesh".to_string();
        let msgs = vec![ChatMessage {
            role: "user".to_string(),
            content: "run".to_string(),
            ..Default::default()
        }];
        let resp = mesh_quic_chat(&msgs, &cfg)
            .await
            .expect("custom handler succeeds");
        assert_eq!(resp.content, "calling tool");
        let calls = resp.tool_calls.expect("expected tool calls");
        assert_eq!(calls[0].id, "call_123");
        assert_eq!(calls[0].name, "lookup_user");
        assert_eq!(calls[0].arguments["id"], 42);
        clear_mesh_quic_handler();
    }
}
