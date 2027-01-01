//! The provider wire: OpenAI-compatible chat / streaming / embeddings egress.
//! Ported from `vox-actor-runtime/src/llm/{chat,stream,embed}.rs`, reading from a
//! resolved [`EgressRequest`] instead of `LlmConfig` and returning structured results.

use std::time::Instant;

use serde::Serialize;

use crate::{
    ChatDeltaEventStream, ChatMessage, ChatParams, ChatStream, EgressChatResponse, EgressError,
    EgressRequest, EgressToolCall, LlmContentPart, throttle,
};

#[derive(Serialize)]
struct OpenAiToolFunction<'a> {
    name: &'a str,
    #[serde(skip_serializing_if = "Option::is_none")]
    description: Option<&'a str>,
    parameters: &'a serde_json::Value,
}

#[derive(Serialize)]
struct WireCacheControl {
    #[serde(rename = "type")]
    kind: &'static str,
}

#[derive(Serialize)]
struct OpenAiTool<'a> {
    #[serde(rename = "type")]
    kind: &'static str,
    function: OpenAiToolFunction<'a>,
    #[serde(skip_serializing_if = "Option::is_none")]
    cache_control: Option<WireCacheControl>,
}

/// Outbound shape for `function.arguments` — a JSON-encoded **string**, the inverse of
/// `EgressToolCall::arguments`'s eagerly-parsed `serde_json::Value` (see 1.3a). We
/// re-serialize here rather than changing `EgressToolCall`, which stays the shared
/// inbound/outbound type per the task's instruction to reuse it.
#[derive(Serialize)]
struct WireToolCallFunction {
    name: String,
    arguments: String,
}

#[derive(Serialize)]
struct WireToolCall {
    id: String,
    #[serde(rename = "type")]
    kind: &'static str,
    function: WireToolCallFunction,
}

impl From<&EgressToolCall> for WireToolCall {
    fn from(tc: &EgressToolCall) -> Self {
        WireToolCall {
            id: tc.id.clone(),
            kind: "function",
            function: WireToolCallFunction {
                name: tc.name.clone(),
                // Best-effort: if `arguments` somehow fails to re-serialize (it came
                // from `serde_json::Value`, so in practice this never fails), fall
                // back to an empty JSON object string rather than panicking.
                arguments: serde_json::to_string(&tc.arguments)
                    .unwrap_or_else(|_| "{}".to_string()),
            },
        }
    }
}

/// Per-message wire shape mirroring `ChatMessage` but with `tool_calls` re-serialized
/// to the outbound `WireToolCall` shape (JSON-string arguments) instead of the parsed
/// `Value` shape `ChatMessage`/`EgressToolCall` carry for caller convenience.
#[derive(Serialize)]
struct WireMessage<'a> {
    role: &'a str,
    content: serde_json::Value,
    #[serde(skip_serializing_if = "Option::is_none")]
    tool_calls: Option<Vec<WireToolCall>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    tool_call_id: Option<&'a str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    name: Option<&'a str>,
}

impl<'a> From<&'a ChatMessage> for WireMessage<'a> {
    fn from(m: &'a ChatMessage) -> Self {
        WireMessage {
            role: &m.role,
            content: wire_content(m),
            tool_calls: m
                .tool_calls
                .as_ref()
                .map(|calls| calls.iter().map(WireToolCall::from).collect()),
            tool_call_id: m.tool_call_id.as_deref(),
            name: m.name.as_deref(),
        }
    }
}

fn wire_content(m: &ChatMessage) -> serde_json::Value {
    match m.content_parts.as_ref() {
        Some(parts) if !parts.is_empty() => multimodal_content(&m.content, parts),
        _ => serde_json::Value::String(m.content.clone()),
    }
}

fn multimodal_content(text: &str, parts: &[LlmContentPart]) -> serde_json::Value {
    let mut content = vec![serde_json::json!({
        "type": "text",
        "text": text,
    })];
    for part in parts {
        match part {
            LlmContentPart::Text { .. } => {}
            LlmContentPart::ImageUrl { image_url } => content.push(serde_json::json!({
                "type": "image_url",
                "image_url": { "url": image_url.url },
            })),
        }
    }
    serde_json::Value::Array(content)
}

fn append_tool_images<'a>(wire: &mut Vec<WireMessage<'a>>, parts: &[&LlmContentPart]) {
    if parts.is_empty() {
        return;
    }
    let mut content = vec![serde_json::json!({
        "type": "text",
        "text": "Latest browser frame from the preceding tool results.",
    })];
    for part in parts {
        match part {
            LlmContentPart::Text { .. } => {}
            LlmContentPart::ImageUrl { image_url } => content.push(serde_json::json!({
                "type": "image_url",
                "image_url": { "url": image_url.url },
            })),
        }
    }
    wire.push(WireMessage {
        role: "user",
        content: serde_json::Value::Array(content),
        tool_calls: None,
        tool_call_id: None,
        name: None,
    });
}

fn wire_messages(messages: &[ChatMessage]) -> Vec<WireMessage<'_>> {
    let mut wire = Vec::with_capacity(messages.len());
    let mut pending_tool_parts = Vec::new();
    for message in messages {
        if message.role != "tool" {
            append_tool_images(&mut wire, &pending_tool_parts);
            pending_tool_parts.clear();
        }
        let has_image = message.content_parts.as_ref().is_some_and(|parts| {
            parts
                .iter()
                .any(|part| matches!(part, LlmContentPart::ImageUrl { .. }))
        });
        if message.role == "tool" && has_image {
            // OpenAI-compatible tool messages only accept text content. Preserve the
            // tool-call response, then provide its pixels in a user multimodal turn.
            wire.push(WireMessage {
                role: &message.role,
                content: serde_json::Value::String(message.content.clone()),
                tool_calls: message
                    .tool_calls
                    .as_ref()
                    .map(|calls| calls.iter().map(WireToolCall::from).collect()),
                tool_call_id: message.tool_call_id.as_deref(),
                name: message.name.as_deref(),
            });
            pending_tool_parts.extend(
                message
                    .content_parts
                    .as_deref()
                    .unwrap_or_default()
                    .iter()
                    .filter(|part| matches!(part, LlmContentPart::ImageUrl { .. })),
            );
        } else {
            wire.push(WireMessage::from(message));
        }
    }
    append_tool_images(&mut wire, &pending_tool_parts);
    wire
}

fn extract_url_host_lower(url: &str) -> Option<String> {
    let trimmed = url.trim();
    let (_, after_scheme) = trimmed.split_once("://")?;
    let authority_end = after_scheme
        .find(['/', '?', '#'])
        .unwrap_or(after_scheme.len());
    let authority = &after_scheme[..authority_end];
    let host_port = authority
        .rsplit_once('@')
        .map(|(_, hp)| hp)
        .unwrap_or(authority);
    if host_port.starts_with('[') {
        let close = host_port.find(']')?;
        return Some(host_port[..=close].to_ascii_lowercase());
    }
    let host = host_port
        .split_once(':')
        .map(|(h, _)| h)
        .unwrap_or(host_port);
    (!host.is_empty()).then(|| host.to_ascii_lowercase())
}

fn url_host_matches_domain(url: &str, domain: &str) -> bool {
    let Some(host) = extract_url_host_lower(url) else {
        return false;
    };
    host == domain || host.ends_with(&format!(".{domain}"))
}

fn is_openrouter_request(req: &EgressRequest) -> bool {
    req.throttle_key.trim().eq_ignore_ascii_case("openrouter")
        || url_host_matches_domain(&req.base_url, "openrouter.ai")
}

fn supports_anthropic_cache_breakpoints(req: &EgressRequest) -> bool {
    if req.throttle_key.trim().eq_ignore_ascii_case("anthropic") {
        return true;
    }
    let m = req.model.trim().to_ascii_lowercase();
    m.starts_with("anthropic/")
        || m.starts_with("claude-")
        || m.contains("/claude-")
        || url_host_matches_domain(&req.base_url, "anthropic.com")
}

/// True when this layer treats `url` as a loopback `http` endpoint, i.e. sends it through the
/// no-proxy, no-redirect client. Callers that must not send text anywhere else (the prediction
/// engine) test with this same function so their notion of "loopback" cannot drift from the
/// client that is actually chosen. Only the canonical spellings `127.0.0.1`, `localhost` and
/// `[::1]` match; `127.1`, `0x7f.0.0.1`, a decimal address or an expanded IPv6 form do not.
#[must_use]
pub fn is_loopback_http_url(url: &str) -> bool {
    let trimmed = url.trim();
    if !trimmed.to_ascii_lowercase().starts_with("http://") {
        return false;
    }
    matches!(
        extract_url_host_lower(trimmed).as_deref(),
        Some("127.0.0.1" | "localhost" | "[::1]")
    )
}

fn loopback_no_proxy_client() -> &'static reqwest::Client {
    static LOOPBACK_CLIENT: std::sync::OnceLock<reqwest::Client> = std::sync::OnceLock::new();
    LOOPBACK_CLIENT.get_or_init(|| {
        vox_http_client::client_builder()
            .no_proxy()
            .redirect(reqwest::redirect::Policy::none())
            .build()
            .unwrap_or_else(|_| vox_http_client::client())
    })
}

fn http_client_for_request(req: &EgressRequest) -> reqwest::Client {
    if is_loopback_http_url(&req.base_url) {
        loopback_no_proxy_client().clone()
    } else {
        vox_http_client::client()
    }
}

fn attach_ephemeral_cache_control(content: &mut serde_json::Value) {
    match content {
        serde_json::Value::String(text) if !text.is_empty() => {
            let taken = std::mem::take(text);
            *content = serde_json::json!([{
                "type": "text",
                "text": taken,
                "cache_control": { "type": "ephemeral" }
            }]);
        }
        serde_json::Value::Array(parts) => {
            if let Some(last_text) = parts
                .iter_mut()
                .rev()
                .find(|p| p.get("type").and_then(|t| t.as_str()) == Some("text"))
                && let Some(obj) = last_text.as_object_mut()
            {
                obj.insert(
                    "cache_control".to_string(),
                    serde_json::json!({ "type": "ephemeral" }),
                );
            }
        }
        _ => {}
    }
}

fn wire_content_is_non_empty(content: &serde_json::Value) -> bool {
    match content {
        serde_json::Value::String(text) => !text.is_empty(),
        serde_json::Value::Array(parts) => parts.iter().any(|p| {
            p.get("type").and_then(|t| t.as_str()) == Some("text")
                && p.get("text")
                    .and_then(|t| t.as_str())
                    .is_some_and(|s| !s.is_empty())
        }),
        _ => false,
    }
}

fn wire_messages_for_request<'a>(
    req: &EgressRequest,
    messages: &'a [ChatMessage],
) -> Vec<WireMessage<'a>> {
    let mut wire = wire_messages(messages);
    if !supports_anthropic_cache_breakpoints(req) {
        return wire;
    }
    if let Some(first) = wire.first_mut()
        && first.role == "system"
    {
        attach_ephemeral_cache_control(&mut first.content);
    }

    let first_tool_idx = wire
        .iter()
        .enumerate()
        .skip(1)
        .find(|(_, m)| m.role == "tool")
        .map(|(i, _)| i);

    let mut pre_tool_bp_idx = None;
    if let Some(ft_idx) = first_tool_idx {
        for idx in (1..ft_idx).rev() {
            if wire[idx].role != "tool" && wire_content_is_non_empty(&wire[idx].content) {
                pre_tool_bp_idx = Some(idx);
                break;
            }
        }
        if let Some(idx) = pre_tool_bp_idx {
            attach_ephemeral_cache_control(&mut wire[idx].content);
        }
    }

    if wire.len() >= 3 {
        let mut tail_idx = None;
        if first_tool_idx.is_some() {
            for idx in (1..wire.len()).rev() {
                if Some(idx) != pre_tool_bp_idx && wire_content_is_non_empty(&wire[idx].content) {
                    tail_idx = Some(idx);
                    break;
                }
            }
        } else {
            for idx in (1..=wire.len() - 2).rev() {
                if wire[idx].role != "tool" && wire_content_is_non_empty(&wire[idx].content) {
                    tail_idx = Some(idx);
                    break;
                }
            }
        }
        if let Some(idx) = tail_idx {
            attach_ephemeral_cache_control(&mut wire[idx].content);
        }
    }
    wire
}

#[cfg(test)]
pub(crate) fn wire_content_json(m: &ChatMessage) -> serde_json::Value {
    wire_content(m)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tool_image_parts_produce_valid_tool_then_user_messages() {
        let message = ChatMessage {
            role: "tool".into(),
            content: "{}".into(),
            tool_calls: None,
            tool_call_id: Some("call-1".into()),
            name: None,
            content_parts: Some(vec![LlmContentPart::ImageUrl {
                image_url: crate::LlmImageUrl {
                    url: "data:image/png;base64,aaa".into(),
                },
            }]),
        };

        let wire = wire_messages(std::slice::from_ref(&message));
        let json = serde_json::to_value(wire).expect("serialize");
        let messages = json.as_array().expect("messages");
        assert_eq!(messages.len(), 2);
        assert_eq!(messages[0]["role"], "tool");
        assert_eq!(messages[0]["content"], "{}");
        assert_eq!(messages[0]["tool_call_id"], "call-1");
        assert_eq!(messages[1]["role"], "user");
        assert_eq!(messages[1]["content"][0]["type"], "text");
        assert_eq!(messages[1]["content"][1]["type"], "image_url");
        assert!(messages[1].get("tool_call_id").is_none());
    }

    #[test]
    fn multimodal_user_turn_follows_all_consecutive_tool_responses() {
        let messages = vec![
            ChatMessage {
                role: "tool".into(),
                content: "first".into(),
                tool_calls: None,
                tool_call_id: Some("call-1".into()),
                name: None,
                content_parts: Some(vec![LlmContentPart::ImageUrl {
                    image_url: crate::LlmImageUrl {
                        url: "data:image/png;base64,aaa".into(),
                    },
                }]),
            },
            ChatMessage {
                role: "tool".into(),
                content: "second".into(),
                tool_calls: None,
                tool_call_id: Some("call-2".into()),
                name: None,
                content_parts: None,
            },
        ];

        let json = serde_json::to_value(wire_messages(&messages)).expect("serialize");
        assert_eq!(json[0]["role"], "tool");
        assert_eq!(json[1]["role"], "tool");
        assert_eq!(json[2]["role"], "user");
    }

    #[test]
    fn build_request_includes_stream_options_when_streaming() {
        let req = EgressRequest {
            base_url: "https://openrouter.ai/api/v1/chat/completions".into(),
            api_key: "secret".into(),
            model: "openai/gpt-5.4".into(),
            headers: vec![],
            throttle_key: "openrouter".into(),
            max_concurrent: 4,
            timeout_ms: None,
        };
        let messages = vec![ChatMessage {
            role: "user".into(),
            content: "hi".into(),
            tool_calls: None,
            tool_call_id: None,
            name: None,
            content_parts: None,
        }];
        let params = ChatParams::default();
        let streaming = serde_json::to_value(build_request(&req, &params, &messages, true))
            .expect("serialize streaming");
        assert_eq!(
            streaming["stream_options"],
            serde_json::json!({"include_usage": true})
        );

        let unary = serde_json::to_value(build_request(&req, &params, &messages, false))
            .expect("serialize unary");
        assert!(unary.get("stream_options").is_none());
    }

    #[test]
    fn build_request_injects_anthropic_cache_breakpoints_and_preserves_plain_openai_strings() {
        let messages = vec![
            ChatMessage {
                role: "system".into(),
                content: "You are Vox.".into(),
                tool_calls: None,
                tool_call_id: None,
                name: None,
                content_parts: None,
            },
            ChatMessage {
                role: "user".into(),
                content: "turn 1".into(),
                tool_calls: None,
                tool_call_id: None,
                name: None,
                content_parts: None,
            },
            ChatMessage {
                role: "assistant".into(),
                content: "reply 1".into(),
                tool_calls: None,
                tool_call_id: None,
                name: None,
                content_parts: None,
            },
            ChatMessage {
                role: "user".into(),
                content: "turn 2".into(),
                tool_calls: None,
                tool_call_id: None,
                name: None,
                content_parts: None,
            },
        ];
        let params = ChatParams::default();

        let anthropic_req = EgressRequest {
            base_url: "https://openrouter.ai/api/v1/chat/completions".into(),
            api_key: "secret".into(),
            model: "anthropic/claude-sonnet-4.6".into(),
            headers: vec![],
            throttle_key: "openrouter".into(),
            max_concurrent: 4,
            timeout_ms: None,
        };
        let anthropic_json =
            serde_json::to_value(build_request(&anthropic_req, &params, &messages, false))
                .expect("serialize anthropic");
        assert_eq!(
            anthropic_json["messages"][0]["content"][0]["cache_control"],
            serde_json::json!({"type": "ephemeral"})
        );
        assert_eq!(
            anthropic_json["messages"][2]["content"][0]["cache_control"],
            serde_json::json!({"type": "ephemeral"})
        );
        assert_eq!(
            anthropic_json["messages"][3]["content"],
            serde_json::json!("turn 2")
        );

        let openai_req = EgressRequest {
            model: "openai/gpt-5.4".into(),
            ..anthropic_req.clone()
        };
        let openai_json =
            serde_json::to_value(build_request(&openai_req, &params, &messages, false))
                .expect("serialize openai");
        assert_eq!(
            openai_json["messages"][0]["content"],
            serde_json::json!("You are Vox.")
        );
        assert_eq!(
            openai_json["messages"][2]["content"],
            serde_json::json!("reply 1")
        );

        // Multi-iteration tool-calling loop: system, user, empty assistant(tool_calls), tool_1, empty assistant(tool_calls), tool_2
        let tool_defs = vec![
            crate::ToolDef {
                name: "vox_read_file".into(),
                description: Some("Read file".into()),
                parameters: serde_json::json!({"type": "object"}),
            },
            crate::ToolDef {
                name: "vox_edit_file".into(),
                description: Some("Edit file".into()),
                parameters: serde_json::json!({"type": "object"}),
            },
        ];
        let tool_params = ChatParams {
            tools: Some(&tool_defs),
            ..Default::default()
        };
        let loop_messages = vec![
            ChatMessage {
                role: "system".into(),
                content: "You are Vox.".into(),
                tool_calls: None,
                tool_call_id: None,
                name: None,
                content_parts: None,
            },
            ChatMessage {
                role: "user".into(),
                content: "inspect and edit".into(),
                tool_calls: None,
                tool_call_id: None,
                name: None,
                content_parts: None,
            },
            ChatMessage {
                role: "assistant".into(),
                content: String::new(),
                tool_calls: Some(vec![EgressToolCall {
                    id: "c1".into(),
                    name: "vox_read_file".into(),
                    arguments: serde_json::json!({"path": "a.rs"}),
                }]),
                tool_call_id: None,
                name: None,
                content_parts: None,
            },
            ChatMessage {
                role: "tool".into(),
                content: "fn a() {}".into(),
                tool_calls: None,
                tool_call_id: Some("c1".into()),
                name: Some("vox_read_file".into()),
                content_parts: None,
            },
            ChatMessage {
                role: "assistant".into(),
                content: String::new(),
                tool_calls: Some(vec![EgressToolCall {
                    id: "c2".into(),
                    name: "vox_edit_file".into(),
                    arguments: serde_json::json!({"path": "a.rs"}),
                }]),
                tool_call_id: None,
                name: None,
                content_parts: None,
            },
            ChatMessage {
                role: "tool".into(),
                content: "edited ok".into(),
                tool_calls: None,
                tool_call_id: Some("c2".into()),
                name: Some("vox_edit_file".into()),
                content_parts: None,
            },
        ];
        let loop_json = serde_json::to_value(build_request(
            &anthropic_req,
            &tool_params,
            &loop_messages,
            false,
        ))
        .expect("serialize tool loop");
        // Breakpoint 1: last tool definition
        assert!(loop_json["tools"][0].get("cache_control").is_none());
        assert_eq!(
            loop_json["tools"][1]["cache_control"],
            serde_json::json!({"type": "ephemeral"})
        );
        // Breakpoint 2: system message
        assert_eq!(
            loop_json["messages"][0]["content"][0]["cache_control"],
            serde_json::json!({"type": "ephemeral"})
        );
        // Breakpoint 3: pre-tool user prompt (messages[1])
        assert_eq!(
            loop_json["messages"][1]["content"][0]["cache_control"],
            serde_json::json!({"type": "ephemeral"})
        );
        // Breakpoint 4: latest tool result at tail (messages[5])
        assert_eq!(
            loop_json["messages"][5]["content"][0]["cache_control"],
            serde_json::json!({"type": "ephemeral"})
        );
    }

    #[test]
    fn t3_wire_options_normalizes_reasoning_effort_and_openrouter_online_suffix() {
        let req = EgressRequest {
            base_url: "https://openrouter.ai/api/v1/chat/completions".into(),
            api_key: "secret".into(),
            model: "anthropic/claude-sonnet-4.6".into(),
            headers: vec![],
            throttle_key: "openrouter".into(),
            max_concurrent: 4,
            timeout_ms: None,
        };
        let opts = T3WireOptions {
            reasoning_effort: Some(ReasoningEffortWire::High),
            include_web_search: true,
            search_limit: Some(1),
        };
        let normalized = normalize_egress_request_for_t3_options(&req, &opts);
        assert_eq!(normalized.model, "anthropic/claude-sonnet-4.6:online");

        // Idempotent if already `:online`
        let again = normalize_egress_request_for_t3_options(&normalized, &opts);
        assert_eq!(again.model, "anthropic/claude-sonnet-4.6:online");

        let messages = vec![ChatMessage {
            role: "user".into(),
            content: "search and reason".into(),
            tool_calls: None,
            tool_call_id: None,
            name: None,
            content_parts: None,
        }];
        let payload = build_request_with_t3_options(
            &normalized,
            &ChatParams::default(),
            &messages,
            true,
            &opts,
        );
        assert_eq!(payload["model"], "anthropic/claude-sonnet-4.6:online");
        assert_eq!(payload["reasoning_effort"], "high");
        assert_eq!(
            payload["plugins"],
            serde_json::json!([{ "id": "web", "max_results": 1 }])
        );
    }

    #[test]
    fn reasoning_max_tokens_serializes_only_for_openrouter() {
        let messages = vec![ChatMessage {
            role: "user".into(),
            content: "synthesize".into(),
            tool_calls: None,
            tool_call_id: None,
            name: None,
            content_parts: None,
        }];
        let params = ChatParams {
            max_tokens: Some(12_000),
            reasoning_max_tokens: Some(4_000),
            ..Default::default()
        };

        let openrouter_req = EgressRequest {
            base_url: "https://openrouter.ai/api/v1/chat/completions".into(),
            api_key: "secret".into(),
            model: "google/gemini-3.8-flash".into(),
            headers: vec![],
            throttle_key: "openrouter".into(),
            max_concurrent: 4,
            timeout_ms: None,
        };
        let openrouter_json =
            serde_json::to_value(build_request(&openrouter_req, &params, &messages, false))
                .expect("serialize openrouter");
        assert_eq!(
            openrouter_json["reasoning"],
            serde_json::json!({ "max_tokens": 4000 })
        );

        let default_openrouter_json = serde_json::to_value(build_request(
            &openrouter_req,
            &ChatParams::default(),
            &messages,
            false,
        ))
        .expect("serialize default openrouter");
        assert!(default_openrouter_json.get("reasoning").is_none());

        let openai_req = EgressRequest {
            base_url: "https://api.openai.com/v1/chat/completions".into(),
            model: "gpt-4o".into(),
            throttle_key: "openai".into(),
            ..openrouter_req
        };
        let openai_json =
            serde_json::to_value(build_request(&openai_req, &params, &messages, false))
                .expect("serialize openai");
        assert!(openai_json.get("reasoning").is_none());
    }

    #[test]
    fn build_request_applies_dialect_thinking_budgets_for_gemini_openai_and_passthrough() {
        let messages = vec![ChatMessage {
            role: "user".into(),
            content: "reply JSON".into(),
            tool_calls: None,
            tool_call_id: None,
            name: None,
            content_parts: None,
        }];
        let short_params = ChatParams {
            temperature: Some(0.8),
            top_p: Some(0.9),
            max_tokens: Some(64),
            ..Default::default()
        };

        let gemini_thinking = EgressRequest {
            base_url: "https://generativelanguage.googleapis.com/v1beta/openai/chat/completions"
                .into(),
            api_key: "secret".into(),
            model: "gemini-4-carbon".into(),
            headers: vec![],
            throttle_key: "google".into(),
            max_concurrent: 4,
            timeout_ms: None,
        };
        let gemini_payload = build_request(&gemini_thinking, &short_params, &messages, false);
        assert_eq!(gemini_payload["max_tokens"], serde_json::json!(1088));
        assert_eq!(gemini_payload["temperature"], serde_json::json!(0.8));
        assert_eq!(gemini_payload["top_p"], serde_json::json!(0.9));

        let gemini_non_thinking = EgressRequest {
            model: "gemini-2.0-flash".into(),
            ..gemini_thinking
        };
        let plain_payload = build_request(&gemini_non_thinking, &short_params, &messages, false);
        assert_eq!(plain_payload["max_tokens"], serde_json::json!(64));

        let openai_o3 = EgressRequest {
            base_url: "https://api.openai.com/v1/chat/completions".into(),
            api_key: "secret".into(),
            model: "o3-mini".into(),
            headers: vec![],
            throttle_key: "openai".into(),
            max_concurrent: 4,
            timeout_ms: None,
        };
        let o3_payload = build_request(&openai_o3, &short_params, &messages, false);
        assert!(o3_payload.get("max_tokens").is_none());
        assert_eq!(o3_payload["max_completion_tokens"], serde_json::json!(1088));
    }
}

#[derive(Serialize)]
pub(crate) struct StreamOptions {
    pub include_usage: bool,
}

#[derive(Serialize)]
pub(crate) struct WireReasoningConfig {
    max_tokens: u64,
}

/// Wire-level reasoning effort knob (`low | medium | high`) extracted from `t3router` & `thom-chat` (`VOX-ROUTER-T3-02`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ReasoningEffortWire {
    Low,
    Medium,
    High,
}

impl ReasoningEffortWire {
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Low => "low",
            Self::Medium => "medium",
            Self::High => "high",
        }
    }
}

/// Optional T3 Chat / OpenRouter turn controls (`reasoning_effort`, `include_web_search`, `search_limit`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct T3WireOptions {
    pub reasoning_effort: Option<ReasoningEffortWire>,
    pub include_web_search: bool,
    pub search_limit: Option<u32>,
}

/// Normalize an [`EgressRequest`] for [`T3WireOptions`]:
/// when `include_web_search` is true on an OpenRouter endpoint (`throttle_key == "openrouter"` or
/// `openrouter.ai` host), appends the `:online` model suffix if not already present (matching
/// `thom-chat` `/api/generate-message` behavior).
#[must_use]
pub fn normalize_egress_request_for_t3_options(
    req: &EgressRequest,
    opts: &T3WireOptions,
) -> EgressRequest {
    let mut out = req.clone();
    if opts.include_web_search && is_openrouter_request(&out) && !out.model.ends_with(":online") {
        out.model = format!("{}:online", out.model);
    }
    out
}

#[derive(Serialize)]
pub(crate) struct WireOpenRouterPlugin {
    id: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    max_results: Option<u32>,
}

#[derive(Serialize)]
pub(crate) struct OpenAiChatRequest<'a> {
    model: &'a str,
    messages: Vec<WireMessage<'a>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    temperature: Option<f32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    top_p: Option<f32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    seed: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    max_tokens: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    reasoning: Option<WireReasoningConfig>,
    #[serde(skip_serializing_if = "Option::is_none")]
    response_format: Option<&'a serde_json::Value>,
    #[serde(skip_serializing_if = "Option::is_none")]
    tools: Option<Vec<OpenAiTool<'a>>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    tool_choice: Option<&'a serde_json::Value>,
    #[serde(skip_serializing_if = "Option::is_none")]
    reasoning_effort: Option<&'static str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    plugins: Option<Vec<WireOpenRouterPlugin>>,
    stream: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    stream_options: Option<StreamOptions>,
}

fn serialize_chat_request_value(raw: &OpenAiChatRequest<'_>) -> serde_json::Value {
    // Round-trip through `to_vec` so `f32` fields (`temperature`, `top_p`) format via `ryu`'s
    // shortest-f32 representation (`0.8`, `0.9`) rather than `serde_json::to_value`'s raw
    // `f32 as f64` cast (`0.800000011920929`).
    serde_json::to_vec(raw)
        .ok()
        .and_then(|bytes| serde_json::from_slice(&bytes).ok())
        .unwrap_or(serde_json::Value::Null)
}

pub(crate) fn build_request<'a>(
    req: &'a EgressRequest,
    params: &'a ChatParams<'a>,
    messages: &'a [ChatMessage],
    stream: bool,
) -> serde_json::Value {
    let raw = build_request_inner(req, params, messages, stream, None);
    let mut body = serialize_chat_request_value(&raw);
    crate::thinking_budget::apply_dialect_thinking_budget(
        &req.base_url,
        &req.throttle_key,
        &req.model,
        &mut body,
    );
    body
}

/// Build and serialize an OpenAI-compatible wire payload with [`T3WireOptions`] (`VOX-ROUTER-T3-02`).
#[must_use]
pub fn build_request_with_t3_options<'a>(
    req: &'a EgressRequest,
    params: &'a ChatParams<'a>,
    messages: &'a [ChatMessage],
    stream: bool,
    t3_opts: &T3WireOptions,
) -> serde_json::Value {
    let raw = build_request_inner(req, params, messages, stream, Some(t3_opts));
    let mut body = serialize_chat_request_value(&raw);
    crate::thinking_budget::apply_dialect_thinking_budget(
        &req.base_url,
        &req.throttle_key,
        &req.model,
        &mut body,
    );
    body
}

fn build_request_inner<'a>(
    req: &'a EgressRequest,
    params: &'a ChatParams<'a>,
    messages: &'a [ChatMessage],
    stream: bool,
    t3_opts: Option<&T3WireOptions>,
) -> OpenAiChatRequest<'a> {
    let cache_enabled = supports_anthropic_cache_breakpoints(req);
    let openrouter = is_openrouter_request(req);
    let tools = params.tools.map(|ts| {
        let len = ts.len();
        ts.iter()
            .enumerate()
            .map(|(idx, t)| OpenAiTool {
                kind: "function",
                function: OpenAiToolFunction {
                    name: &t.name,
                    description: t.description.as_deref(),
                    parameters: &t.parameters,
                },
                cache_control: (cache_enabled && idx + 1 == len)
                    .then_some(WireCacheControl { kind: "ephemeral" }),
            })
            .collect()
    });
    let reasoning = params
        .reasoning_max_tokens
        .filter(|_| openrouter)
        .map(|max_tokens| WireReasoningConfig { max_tokens });
    let plugins = t3_opts
        .filter(|o| o.include_web_search && openrouter)
        .and_then(|o| o.search_limit)
        .filter(|&limit| limit > 0)
        .map(|limit| {
            vec![WireOpenRouterPlugin {
                id: "web",
                max_results: Some(limit),
            }]
        });
    OpenAiChatRequest {
        model: &req.model,
        messages: wire_messages_for_request(req, messages),
        temperature: params.temperature,
        top_p: params.top_p,
        seed: params.seed,
        max_tokens: params.max_tokens,
        reasoning,
        response_format: params.response_format,
        tools,
        tool_choice: params.tool_choice,
        reasoning_effort: t3_opts
            .and_then(|o| o.reasoning_effort)
            .map(ReasoningEffortWire::as_str),
        plugins,
        stream,
        stream_options: stream.then_some(StreamOptions {
            include_usage: true,
        }),
    }
}

fn apply_auth_headers(
    mut http: reqwest::RequestBuilder,
    req: &EgressRequest,
) -> reqwest::RequestBuilder {
    if !req.api_key.is_empty() {
        http = http.bearer_auth(&req.api_key);
    }
    for (name, value) in &req.headers {
        http = http.header(name, value);
    }
    http
}

/// Non-streaming OpenAI-compatible chat completion.
pub async fn chat_once(
    req: &EgressRequest,
    messages: &[ChatMessage],
    params: &ChatParams<'_>,
) -> Result<EgressChatResponse, EgressError> {
    crate::spend_guard::check_spend_cap_before_call(&req.base_url, &req.model)?;
    let client = http_client_for_request(req);
    let _permit = throttle::acquire_permit(&req.throttle_key, req.max_concurrent).await;

    let body = build_request(req, params, messages, false);
    let mut http = apply_auth_headers(client.post(&req.base_url).json(&body), req);
    if let Some(ms) = req.timeout_ms {
        http = http.timeout(std::time::Duration::from_millis(ms));
    }

    let start = Instant::now();
    let res = http
        .send()
        .await
        .map_err(|e| EgressError::Http(e.to_string()))?;
    let status = res.status();
    if status.as_u16() == 429 {
        let retry_after = throttle::retry_after_from_headers(res.headers());
        throttle::on_rate_limited(&req.throttle_key, retry_after);
        crate::spend_guard::record_egress_spend_fields(
            &req.base_url,
            &req.model,
            None,
            false,
            0,
            0,
            0,
            Some(0.0),
            start.elapsed().as_millis() as u64,
            None,
            false,
            Some("429 rate limited".into()),
        );
        return Err(EgressError::RateLimited { retry_after });
    }
    if !status.is_success() {
        let body = res.text().await.unwrap_or_default();
        crate::spend_guard::record_egress_spend_fields(
            &req.base_url,
            &req.model,
            None,
            false,
            0,
            0,
            0,
            Some(0.0),
            start.elapsed().as_millis() as u64,
            None,
            false,
            Some(format!("HTTP {}: {}", status.as_u16(), body)),
        );
        return Err(EgressError::Status {
            code: status.as_u16(),
            body,
        });
    }
    let header_cost = res
        .headers()
        .get("x-response-cost")
        .and_then(|v| v.to_str().ok())
        .and_then(|s| s.parse::<f64>().ok());
    let latency_ms = start.elapsed().as_millis() as u64;
    let json: serde_json::Value = res
        .json()
        .await
        .map_err(|e| EgressError::Decode(e.to_string()))?;
    throttle::on_success(&req.throttle_key);

    let content = json["choices"][0]["message"]["content"]
        .as_str()
        .unwrap_or_default()
        .to_string();
    let usage = &json["usage"];
    let prompt_tokens = usage["prompt_tokens"].as_u64().unwrap_or(0) as u32;
    let completion_tokens = usage["completion_tokens"].as_u64().unwrap_or(0) as u32;
    // Cached tokens: prefer `cache_read_input_tokens`, else `prompt_tokens_details.cached_tokens`.
    let cache_read_tokens = usage["cache_read_input_tokens"]
        .as_u64()
        .or_else(|| usage["prompt_tokens_details"]["cached_tokens"].as_u64())
        .unwrap_or(0) as u32;
    // Provider-reported cost from the body (`total_cost`/`cost`), else the header.
    let cost_usd = usage["total_cost"]
        .as_f64()
        .or_else(|| usage["cost"].as_f64())
        .or(header_cost);
    let model = json["model"].as_str().unwrap_or(&req.model).to_string();
    crate::spend_guard::record_egress_spend_fields(
        &req.base_url,
        &req.model,
        Some(model.clone()),
        false,
        prompt_tokens,
        completion_tokens,
        cache_read_tokens,
        cost_usd,
        latency_ms,
        None,
        true,
        None,
    );
    let tool_calls = parse_tool_calls(&json["choices"][0]["message"]["tool_calls"]);
    let message = &json["choices"][0]["message"];
    let reasoning = ["reasoning", "reasoning_content"]
        .iter()
        .find_map(|k| message[*k].as_str().filter(|s| !s.is_empty()))
        .map(str::to_string);
    Ok(EgressChatResponse {
        finish_reason: json["choices"][0]["finish_reason"]
            .as_str()
            .map(str::to_string),
        reasoning_tokens: usage["completion_tokens_details"]["reasoning_tokens"]
            .as_u64()
            .unwrap_or(0) as u32,
        reasoning,
        content,
        prompt_tokens,
        completion_tokens,
        cache_read_tokens,
        model,
        cost_usd,
        latency_ms,
        tool_calls,
    })
}

/// Parse `message.tool_calls` (an array or absent/null) into `EgressToolCall`s.
/// Returns `None` when the field is absent/null/not-an-array (the common case for
/// callers that pass no tools), so this never changes behavior for existing callers.
fn parse_tool_calls(value: &serde_json::Value) -> Option<Vec<EgressToolCall>> {
    let arr = value.as_array()?;
    if arr.is_empty() {
        return None;
    }
    let calls: Vec<EgressToolCall> = arr
        .iter()
        .filter_map(|tc| {
            // Provider omitted `id`: default to empty string rather than dropping the
            // call — correlating (or rejecting) a call with no id is left to the
            // tool-dispatch loop (a separate task), not this pure wire-parsing layer.
            let id = tc["id"].as_str().unwrap_or_default().to_string();
            // Entries with no `function.name` are dropped via `?` (intentional): a
            // tool call this crate can't even name isn't actionable by any caller, so
            // we silently skip it rather than surfacing a partially-populated/garbage
            // call — see `tool_calls_entry_missing_name_is_dropped` for the locked-in
            // behavior.
            let name = tc["function"]["name"].as_str()?.to_string();
            let arguments = match &tc["function"]["arguments"] {
                serde_json::Value::String(s) => {
                    serde_json::from_str(s).unwrap_or(serde_json::Value::Null)
                }
                obj @ serde_json::Value::Object(_) => obj.clone(),
                _ => serde_json::Value::Null,
            };
            Some(EgressToolCall {
                id,
                name,
                arguments,
            })
        })
        .collect();
    // If every entry was dropped (e.g. all missing `function.name`), report `None`
    // rather than `Some(vec![])` — an empty vec would misleadingly read as "tools were
    // requested but the model called none", when really nothing usable was parsed.
    if calls.is_empty() { None } else { Some(calls) }
}

fn streaming_timeouts_for_request(
    req: &EgressRequest,
) -> (std::time::Duration, std::time::Duration) {
    let base_ms = req.timeout_ms.unwrap_or(30_000);
    let initial = std::time::Duration::from_millis(base_ms.max(5_000));
    let idle_chunk = std::time::Duration::from_millis(base_ms.max(120_000));
    (initial, idle_chunk)
}

/// Streaming OpenAI-compatible chat completion. Yields content deltas. Ported from
/// `vox-actor-runtime/src/llm/stream.rs` (same `vox_openai::sse` line framing).
pub async fn stream_once(
    req: &EgressRequest,
    messages: &[ChatMessage],
    params: &ChatParams<'_>,
) -> Result<(ChatStream, Option<f64>), EgressError> {
    let (initial_timeout, idle_chunk_timeout) = streaming_timeouts_for_request(req);
    stream_once_with_timeouts(req, messages, params, initial_timeout, idle_chunk_timeout).await
}

async fn stream_once_with_timeouts(
    req: &EgressRequest,
    messages: &[ChatMessage],
    params: &ChatParams<'_>,
    initial_timeout: std::time::Duration,
    idle_chunk_timeout: std::time::Duration,
) -> Result<(ChatStream, Option<f64>), EgressError> {
    use async_stream::stream;
    use futures_util::StreamExt;

    crate::spend_guard::check_spend_cap_before_call(&req.base_url, &req.model)?;
    let client = http_client_for_request(req);
    // Hold a permit across the whole stream lifetime by acquiring before the request;
    // the permit drops when the returned stream is dropped (it is moved into the closure).
    let permit = throttle::acquire_permit(&req.throttle_key, req.max_concurrent).await;
    let req_start = Instant::now();
    let req_base_url = req.base_url.clone();
    let req_model = req.model.clone();

    let body = build_request(req, params, messages, true);
    let body_str = serde_json::to_string(&body).map_err(|e| EgressError::Decode(e.to_string()))?;
    let mut http = client
        .post(&req.base_url)
        .header("Content-Type", "application/json")
        .header("Accept", "text/event-stream")
        .body(body_str);
    if !req.api_key.is_empty() {
        http = http.bearer_auth(&req.api_key);
    }
    for (name, value) in &req.headers {
        http = http.header(name, value);
    }

    let res = tokio::time::timeout(initial_timeout, http.send())
        .await
        .map_err(|_| {
            let msg = format!(
                "streaming response headers timed out after {}ms",
                initial_timeout.as_millis()
            );
            crate::spend_guard::record_egress_spend_fields(
                &req_base_url,
                &req_model,
                None,
                true,
                0,
                0,
                0,
                None,
                req_start.elapsed().as_millis() as u64,
                None,
                false,
                Some(msg.clone()),
            );
            EgressError::Http(msg)
        })?
        .map_err(|e| {
            crate::spend_guard::record_egress_spend_fields(
                &req_base_url,
                &req_model,
                None,
                true,
                0,
                0,
                0,
                None,
                req_start.elapsed().as_millis() as u64,
                None,
                false,
                Some(e.to_string()),
            );
            EgressError::Http(e.to_string())
        })?;
    let status = res.status();
    if status.as_u16() == 429 {
        let retry_after = throttle::retry_after_from_headers(res.headers());
        throttle::on_rate_limited(&req.throttle_key, retry_after);
        crate::spend_guard::record_egress_spend_fields(
            &req_base_url,
            &req_model,
            None,
            true,
            0,
            0,
            0,
            None,
            req_start.elapsed().as_millis() as u64,
            None,
            false,
            Some("429 rate limited".into()),
        );
        return Err(EgressError::RateLimited { retry_after });
    }
    if !status.is_success() {
        let body = res.text().await.unwrap_or_default();
        crate::spend_guard::record_egress_spend_fields(
            &req_base_url,
            &req_model,
            None,
            true,
            0,
            0,
            0,
            None,
            req_start.elapsed().as_millis() as u64,
            None,
            false,
            Some(format!("HTTP {}: {body}", status.as_u16())),
        );
        return Err(EgressError::Status {
            code: status.as_u16(),
            body,
        });
    }
    throttle::on_success(&req.throttle_key);

    // Provider-reported cost from the response header (available before the body streams).
    let cost_usd = res
        .headers()
        .get("x-response-cost")
        .and_then(|v| v.to_str().ok())
        .and_then(|s| s.parse::<f64>().ok());

    let byte_stream = res.bytes_stream();
    let out = stream! {
        // Keep the throttle permit alive for the duration of the stream.
        let _permit = permit;
        let mut spend_guard = StreamSpendGuard::new(req_base_url, req_model, req_start, cost_usd);
        use vox_openai::sse::{sse_data_line_delta, Utf8LineBuffer};
        let mut buf = Utf8LineBuffer::new();
        futures_util::pin_mut!(byte_stream);
        loop {
            let next_chunk = match tokio::time::timeout(idle_chunk_timeout, byte_stream.next()).await {
                Ok(item) => item,
                Err(_) => {
                    spend_guard.error_preview = Some("SSE idle timeout".into());
                    spend_guard.flush();
                    yield Err(EgressError::Http(format!(
                        "streaming SSE chunk idle timeout after {}ms",
                        idle_chunk_timeout.as_millis()
                    )));
                    return;
                }
            };
            let Some(chunk_res) = next_chunk else {
                break;
            };
            match chunk_res {
                Ok(bytes) => {
                    let mut emitted: Vec<String> = Vec::new();
                    buf.push_lossy_bytes(&bytes, |line| {
                        capture_sse_usage_line(
                            line,
                            &mut spend_guard.served_model,
                            &mut spend_guard.reported_cost,
                            &mut spend_guard.prompt_tokens,
                            &mut spend_guard.completion_tokens,
                            &mut spend_guard.cache_read_tokens,
                        );
                        if let Some(s) = sse_data_line_delta(line) {
                            if spend_guard.ttft_ms.is_none() && !s.is_empty() {
                                spend_guard.ttft_ms = Some(spend_guard.started.elapsed().as_millis() as u64);
                            }
                            emitted.push(s);
                        }
                    });
                    for s in emitted {
                        yield Ok(s);
                    }
                }
                Err(e) => {
                    spend_guard.error_preview = Some(e.to_string());
                    spend_guard.flush();
                    yield Err(EgressError::Http(e.to_string()));
                    return;
                }
            }
        }
        let mut tail: Vec<String> = Vec::new();
        buf.flush_trailing(|line| {
            capture_sse_usage_line(
                line,
                &mut spend_guard.served_model,
                &mut spend_guard.reported_cost,
                &mut spend_guard.prompt_tokens,
                &mut spend_guard.completion_tokens,
                &mut spend_guard.cache_read_tokens,
            );
            if let Some(s) = sse_data_line_delta(line) {
                tail.push(s);
            }
        });
        for s in tail {
            yield Ok(s);
        }
        spend_guard.ok = true;
        spend_guard.flush();
    };
    Ok((Box::pin(out), cost_usd))
}

/// Single-pass streaming OpenAI-compatible chat completion that yields both `delta.content` and
/// `delta.tool_calls` fragments via [`vox_openai::sse::SseDeltaEvent`]. Also handles the fallback
/// case where a provider/mock responds with a non-SSE JSON `chat.completion` body despite
/// `stream: true`.
pub async fn stream_events_once(
    req: &EgressRequest,
    messages: &[ChatMessage],
    params: &ChatParams<'_>,
) -> Result<(ChatDeltaEventStream, Option<f64>), EgressError> {
    let (initial_timeout, idle_chunk_timeout) = streaming_timeouts_for_request(req);
    stream_events_once_with_timeouts(req, messages, params, initial_timeout, idle_chunk_timeout)
        .await
}

struct StreamSpendGuard {
    base_url: String,
    model: String,
    started: Instant,
    served_model: Option<String>,
    prompt_tokens: u32,
    completion_tokens: u32,
    cache_read_tokens: u32,
    reported_cost: Option<f64>,
    ttft_ms: Option<u64>,
    ok: bool,
    error_preview: Option<String>,
    recorded: bool,
}

impl StreamSpendGuard {
    fn new(base_url: String, model: String, started: Instant, cost_usd: Option<f64>) -> Self {
        Self {
            base_url,
            model,
            started,
            served_model: None,
            prompt_tokens: 0,
            completion_tokens: 0,
            cache_read_tokens: 0,
            reported_cost: cost_usd,
            ttft_ms: None,
            ok: false,
            error_preview: None,
            recorded: false,
        }
    }

    fn flush(&mut self) {
        if self.recorded {
            return;
        }
        self.recorded = true;
        crate::spend_guard::record_egress_spend_fields(
            &self.base_url,
            &self.model,
            self.served_model.take(),
            true,
            self.prompt_tokens,
            self.completion_tokens,
            self.cache_read_tokens,
            self.reported_cost,
            self.started.elapsed().as_millis() as u64,
            self.ttft_ms,
            self.ok,
            self.error_preview.take(),
        );
    }
}

impl Drop for StreamSpendGuard {
    fn drop(&mut self) {
        self.flush();
    }
}

fn capture_sse_usage_line(
    line: &str,
    served_model: &mut Option<String>,
    reported_cost: &mut Option<f64>,
    last_prompt_tok: &mut u32,
    last_completion_tok: &mut u32,
    last_cache_read_tok: &mut u32,
) {
    if !line.contains("\"usage\"") && !line.contains("\"model\"") {
        return;
    }
    let Some(payload) = line.trim().strip_prefix("data:") else {
        return;
    };
    let payload = payload.trim();
    if payload.is_empty() || payload == "[DONE]" {
        return;
    }
    if let Ok(v) = serde_json::from_str::<serde_json::Value>(payload) {
        if let Some(m) = v["model"].as_str().filter(|s| !s.is_empty()) {
            *served_model = Some(m.to_string());
        }
        let usage = &v["usage"];
        if usage.is_object() {
            if let Some(c) = usage["total_cost"]
                .as_f64()
                .or_else(|| usage["cost"].as_f64())
            {
                *reported_cost = Some(c);
            }
            if let Some(p) = usage["prompt_tokens"].as_u64() {
                *last_prompt_tok = p as u32;
            }
            if let Some(c) = usage["completion_tokens"].as_u64() {
                *last_completion_tok = c as u32;
            }
            if let Some(cr) = usage["cache_read_input_tokens"]
                .as_u64()
                .or_else(|| usage["prompt_tokens_details"]["cached_tokens"].as_u64())
            {
                *last_cache_read_tok = cr as u32;
            }
        }
    }
}

async fn stream_events_once_with_timeouts(
    req: &EgressRequest,
    messages: &[ChatMessage],
    params: &ChatParams<'_>,
    initial_timeout: std::time::Duration,
    idle_chunk_timeout: std::time::Duration,
) -> Result<(ChatDeltaEventStream, Option<f64>), EgressError> {
    use async_stream::stream;
    use futures_util::StreamExt;
    use vox_openai::sse::{SseDeltaEvent, Utf8LineBuffer, sse_data_line_delta_event};

    crate::spend_guard::check_spend_cap_before_call(&req.base_url, &req.model)?;
    let client = http_client_for_request(req);
    let permit = throttle::acquire_permit(&req.throttle_key, req.max_concurrent).await;
    let req_start = Instant::now();
    let req_base_url = req.base_url.clone();
    let req_model = req.model.clone();

    let body = build_request(req, params, messages, true);
    let body_str = serde_json::to_string(&body).map_err(|e| EgressError::Decode(e.to_string()))?;
    let mut http = client
        .post(&req.base_url)
        .header("Content-Type", "application/json")
        .header("Accept", "text/event-stream")
        .body(body_str);
    if !req.api_key.is_empty() {
        http = http.bearer_auth(&req.api_key);
    }
    for (name, value) in &req.headers {
        http = http.header(name, value);
    }

    let res = tokio::time::timeout(initial_timeout, http.send())
        .await
        .map_err(|_| {
            let msg = format!(
                "streaming response headers timed out after {}ms",
                initial_timeout.as_millis()
            );
            crate::spend_guard::record_egress_spend_fields(
                &req_base_url,
                &req_model,
                None,
                true,
                0,
                0,
                0,
                None,
                req_start.elapsed().as_millis() as u64,
                None,
                false,
                Some(msg.clone()),
            );
            EgressError::Http(msg)
        })?
        .map_err(|e| {
            crate::spend_guard::record_egress_spend_fields(
                &req_base_url,
                &req_model,
                None,
                true,
                0,
                0,
                0,
                None,
                req_start.elapsed().as_millis() as u64,
                None,
                false,
                Some(e.to_string()),
            );
            EgressError::Http(e.to_string())
        })?;
    let status = res.status();
    if status.as_u16() == 429 {
        let retry_after = throttle::retry_after_from_headers(res.headers());
        throttle::on_rate_limited(&req.throttle_key, retry_after);
        crate::spend_guard::record_egress_spend_fields(
            &req_base_url,
            &req_model,
            None,
            true,
            0,
            0,
            0,
            None,
            req_start.elapsed().as_millis() as u64,
            None,
            false,
            Some("429 rate limited".into()),
        );
        return Err(EgressError::RateLimited { retry_after });
    }
    if !status.is_success() {
        let body = res.text().await.unwrap_or_default();
        crate::spend_guard::record_egress_spend_fields(
            &req_base_url,
            &req_model,
            None,
            true,
            0,
            0,
            0,
            None,
            req_start.elapsed().as_millis() as u64,
            None,
            false,
            Some(format!("HTTP {}: {body}", status.as_u16())),
        );
        return Err(EgressError::Status {
            code: status.as_u16(),
            body,
        });
    }
    throttle::on_success(&req.throttle_key);

    let cost_usd = res
        .headers()
        .get("x-response-cost")
        .and_then(|v| v.to_str().ok())
        .and_then(|s| s.parse::<f64>().ok());

    let byte_stream = res.bytes_stream();
    let out = stream! {
        let _permit = permit;
        let mut spend_guard = StreamSpendGuard::new(req_base_url, req_model, req_start, cost_usd);
        let mut buf = Utf8LineBuffer::new();
        futures_util::pin_mut!(byte_stream);
        loop {
            let next_chunk = match tokio::time::timeout(idle_chunk_timeout, byte_stream.next()).await {
                Ok(item) => item,
                Err(_) => {
                    spend_guard.error_preview = Some("SSE idle timeout".into());
                    spend_guard.flush();
                    yield Err(EgressError::Http(format!(
                        "streaming SSE chunk idle timeout after {}ms",
                        idle_chunk_timeout.as_millis()
                    )));
                    return;
                }
            };
            let Some(chunk_res) = next_chunk else {
                break;
            };
            match chunk_res {
                Ok(bytes) => {
                    let mut emitted: Vec<SseDeltaEvent> = Vec::new();
                    buf.push_lossy_bytes(&bytes, |line| {
                        capture_sse_usage_line(
                            line,
                            &mut spend_guard.served_model,
                            &mut spend_guard.reported_cost,
                            &mut spend_guard.prompt_tokens,
                            &mut spend_guard.completion_tokens,
                            &mut spend_guard.cache_read_tokens,
                        );
                        if let Some(ev) = sse_data_line_delta_event(line) {
                            if spend_guard.ttft_ms.is_none()
                                && (ev.content.as_deref().is_some_and(|s| !s.is_empty())
                                    || !ev.tool_calls.is_empty())
                            {
                                spend_guard.ttft_ms = Some(req_start.elapsed().as_millis() as u64);
                            }
                            if let Some(p) = ev.prompt_tokens {
                                spend_guard.prompt_tokens = p;
                            }
                            if let Some(c) = ev.completion_tokens {
                                spend_guard.completion_tokens = c;
                            }
                            if let Some(cr) = ev.cache_read_tokens {
                                spend_guard.cache_read_tokens = cr;
                            }
                            emitted.push(ev);
                        }
                    });
                    for ev in emitted {
                        yield Ok(ev);
                    }
                }
                Err(e) => {
                    spend_guard.error_preview = Some(e.to_string());
                    spend_guard.flush();
                    yield Err(EgressError::Http(e.to_string()));
                    return;
                }
            }
        }
        let mut tail: Vec<SseDeltaEvent> = Vec::new();
        buf.flush_trailing(|line| {
            capture_sse_usage_line(
                line,
                &mut spend_guard.served_model,
                &mut spend_guard.reported_cost,
                &mut spend_guard.prompt_tokens,
                &mut spend_guard.completion_tokens,
                &mut spend_guard.cache_read_tokens,
            );
            if let Some(ev) = sse_data_line_delta_event(line) {
                tail.push(ev);
            }
        });
        for ev in tail {
            yield Ok(ev);
        }
        spend_guard.ok = true;
        spend_guard.flush();
    };
    Ok((Box::pin(out), cost_usd))
}

#[derive(Serialize)]
struct EmbedRequest<'a> {
    model: &'a str,
    input: &'a str,
}

/// Embeddings POST. `req.base_url` must be the embeddings endpoint (caller-resolved).
/// Ported from `vox-actor-runtime/src/llm/embed.rs`.
pub async fn embed_once(req: &EgressRequest, text: &str) -> Result<Vec<f32>, EgressError> {
    let client = http_client_for_request(req);
    let _permit = throttle::acquire_permit(&req.throttle_key, req.max_concurrent).await;

    let body = EmbedRequest {
        model: &req.model,
        input: text,
    };
    let mut http = apply_auth_headers(client.post(&req.base_url).json(&body), req);
    if let Some(ms) = req.timeout_ms {
        http = http.timeout(std::time::Duration::from_millis(ms));
    }
    let res = http
        .send()
        .await
        .map_err(|e| EgressError::Http(e.to_string()))?;
    let status = res.status();
    if status.as_u16() == 429 {
        let retry_after = throttle::retry_after_from_headers(res.headers());
        throttle::on_rate_limited(&req.throttle_key, retry_after);
        return Err(EgressError::RateLimited { retry_after });
    }
    if !status.is_success() {
        let body = res.text().await.unwrap_or_default();
        return Err(EgressError::Status {
            code: status.as_u16(),
            body,
        });
    }
    throttle::on_success(&req.throttle_key);
    let json: serde_json::Value = res
        .json()
        .await
        .map_err(|e| EgressError::Decode(e.to_string()))?;
    let vector = json["data"][0]["embedding"]
        .as_array()
        .map(|a| {
            a.iter()
                .filter_map(|v| v.as_f64().map(|f| f as f32))
                .collect()
        })
        .unwrap_or_default();
    Ok(vector)
}

/// Document relevance score returned by `/v1/rerank` (`OMLX-04`).
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct RerankScore {
    pub index: usize,
    pub relevance_score: f64,
}

#[derive(Serialize)]
struct RerankRequest<'a> {
    model: &'a str,
    query: &'a str,
    documents: &'a [String],
    #[serde(skip_serializing_if = "Option::is_none")]
    top_n: Option<usize>,
}

/// Cross-encoder rerank POST against `/v1/rerank` (`oMLX`, Jina, Cohere-compatible) (`OMLX-04`).
pub async fn rerank_once(
    req: &EgressRequest,
    query: &str,
    documents: &[String],
    top_n: Option<usize>,
) -> Result<Vec<RerankScore>, EgressError> {
    if documents.is_empty() {
        return Ok(Vec::new());
    }
    let client = http_client_for_request(req);
    let _permit = throttle::acquire_permit(&req.throttle_key, req.max_concurrent).await;

    let body = RerankRequest {
        model: &req.model,
        query,
        documents,
        top_n,
    };
    let mut http = apply_auth_headers(client.post(&req.base_url).json(&body), req);
    if let Some(ms) = req.timeout_ms {
        http = http.timeout(std::time::Duration::from_millis(ms));
    }
    let res = http
        .send()
        .await
        .map_err(|e| EgressError::Http(e.to_string()))?;
    let status = res.status();
    if status.as_u16() == 429 {
        let retry_after = throttle::retry_after_from_headers(res.headers());
        throttle::on_rate_limited(&req.throttle_key, retry_after);
        return Err(EgressError::RateLimited { retry_after });
    }
    if !status.is_success() {
        let body = res.text().await.unwrap_or_default();
        return Err(EgressError::Status {
            code: status.as_u16(),
            body,
        });
    }
    throttle::on_success(&req.throttle_key);
    let json: serde_json::Value = res
        .json()
        .await
        .map_err(|e| EgressError::Decode(e.to_string()))?;
    let rows = json
        .get("results")
        .or_else(|| json.get("data"))
        .and_then(|v| v.as_array())
        .ok_or_else(|| EgressError::Decode("rerank response missing results array".to_string()))?;
    let doc_count = documents.len();
    let mut seen = vec![false; doc_count];
    let mut scores: Vec<RerankScore> = Vec::with_capacity(rows.len().min(doc_count));
    for row in rows {
        let Some(raw_idx) = row.get("index").and_then(|v| v.as_u64()) else {
            continue;
        };
        let Ok(index) = usize::try_from(raw_idx) else {
            continue;
        };
        if index >= doc_count || seen[index] {
            continue;
        }
        let Some(relevance_score) = row
            .get("relevance_score")
            .or_else(|| row.get("score"))
            .and_then(|v| v.as_f64())
            .filter(|s| s.is_finite())
        else {
            continue;
        };
        seen[index] = true;
        scores.push(RerankScore {
            index,
            relevance_score,
        });
    }
    scores.sort_by(|a, b| {
        b.relevance_score
            .total_cmp(&a.relevance_score)
            .then_with(|| a.index.cmp(&b.index))
    });
    if let Some(n) = top_n {
        scores.truncate(n);
    }
    Ok(scores)
}

#[cfg(test)]
mod omlx_wire_tests {
    use wiremock::matchers::{method, path};
    use wiremock::{Mock, MockServer, ResponseTemplate};

    use super::*;
    use crate::LlmImageUrl;

    #[tokio::test]
    async fn rerank_once_posts_documents_and_sorts_scores() {
        let server = MockServer::start().await;
        Mock::given(method("POST"))
            .and(path("/v1/rerank"))
            .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
                "model": "bge-reranker-v2-m3",
                "results": [
                    { "index": 0, "relevance_score": 0.12 },
                    { "index": 1, "relevance_score": 0.94 },
                    { "index": 2, "relevance_score": 0.65 }
                ]
            })))
            .mount(&server)
            .await;

        let req = EgressRequest {
            base_url: format!("{}/v1/rerank", server.uri()),
            api_key: String::new(),
            model: "bge-reranker-v2-m3".to_string(),
            headers: vec![],
            throttle_key: "omlx".to_string(),
            max_concurrent: 2,
            timeout_ms: Some(2_000),
        };
        let docs = vec![
            "unrelated notes".to_string(),
            "exact answer for vox omlx".to_string(),
            "partial context".to_string(),
        ];
        let ranked = rerank_once(&req, "vox omlx", &docs, Some(2))
            .await
            .expect("rerank_once ok");
        assert_eq!(ranked.len(), 2);
        assert_eq!(ranked[0].index, 1);
        assert!((ranked[0].relevance_score - 0.94).abs() < 1e-9);
        assert_eq!(ranked[1].index, 2);
    }

    #[tokio::test]
    async fn chat_once_multimodal_image_url_reaches_omlx_wire() {
        let server = MockServer::start().await;
        Mock::given(method("POST"))
            .and(path("/v1/chat/completions"))
            .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
                "model": "qwen3-vl-omlx",
                "choices": [{
                    "index": 0,
                    "finish_reason": "stop",
                    "message": { "role": "assistant", "content": "{\"status\":\"pass\"}" }
                }],
                "usage": { "prompt_tokens": 120, "completion_tokens": 12 }
            })))
            .mount(&server)
            .await;

        let req = EgressRequest {
            base_url: format!("{}/v1/chat/completions", server.uri()),
            api_key: String::new(),
            model: "qwen3-vl-omlx".to_string(),
            headers: vec![],
            throttle_key: "omlx".to_string(),
            max_concurrent: 2,
            timeout_ms: Some(2_000),
        };
        let messages = vec![ChatMessage {
            role: "user".to_string(),
            content: "Inspect screenshot for overlap.".to_string(),
            tool_calls: None,
            tool_call_id: None,
            name: None,
            content_parts: Some(vec![LlmContentPart::ImageUrl {
                image_url: LlmImageUrl {
                    url: "data:image/png;base64,iVBORw0KGgo=".to_string(),
                },
            }]),
        }];
        let res = chat_once(&req, &messages, &ChatParams::default())
            .await
            .expect("multimodal chat_once ok");
        assert_eq!(res.content, "{\"status\":\"pass\"}");

        let received = server.received_requests().await.expect("requests");
        assert_eq!(received.len(), 1);
        let body: serde_json::Value = serde_json::from_slice(&received[0].body).expect("json");
        let content_arr = body["messages"][0]["content"]
            .as_array()
            .expect("multimodal content array");
        assert_eq!(content_arr[0]["type"], "text");
        assert_eq!(content_arr[1]["type"], "image_url");
        assert_eq!(
            content_arr[1]["image_url"]["url"],
            "data:image/png;base64,iVBORw0KGgo="
        );
    }

    #[tokio::test]
    async fn rerank_once_filters_oob_indices_and_deduplicates_first_seen() {
        let server = MockServer::start().await;
        Mock::given(method("POST"))
            .and(path("/v1/rerank"))
            .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
                "results": [
                    { "index": 99, "relevance_score": 0.99 },
                    { "index": 1, "relevance_score": 0.42 },
                    { "index": 1, "relevance_score": 0.98 },
                    { "index": 0, "relevance_score": 0.75 },
                    { "index": 2, "relevance_score": 0.80 }
                ]
            })))
            .mount(&server)
            .await;

        let req = EgressRequest {
            base_url: format!("{}/v1/rerank", server.uri()),
            api_key: String::new(),
            model: "bge-reranker".to_string(),
            headers: vec![],
            throttle_key: "omlx".to_string(),
            max_concurrent: 2,
            timeout_ms: Some(2_000),
        };
        let docs = vec!["doc0".to_string(), "doc1".to_string()];
        let ranked = rerank_once(&req, "q", &docs, None)
            .await
            .expect("rerank_once ok");
        assert_eq!(
            ranked,
            vec![
                RerankScore {
                    index: 0,
                    relevance_score: 0.75
                },
                RerankScore {
                    index: 1,
                    relevance_score: 0.42
                },
            ]
        );
    }

    #[test]
    fn loopback_host_detector_matches_only_true_loopback_hosts() {
        assert!(is_loopback_http_url(
            "http://127.0.0.1:8000/v1/chat/completions"
        ));
        assert!(is_loopback_http_url("http://localhost:8000/v1"));
        assert!(is_loopback_http_url("http://[::1]:8000/v1/rerank"));
        assert!(!is_loopback_http_url("http://localhost.evil.example/v1"));
        assert!(!is_loopback_http_url("http://127.0.0.1.evil.example/v1"));
        // Only the canonical spellings take the no-proxy client; normalised forms do not.
        for other in [
            "http://127.1:11436",
            "http://0x7f.0.0.1:11436",
            "http://2130706433:11436",
            "http://[0:0:0:0:0:0:0:1]:11436",
            "http://127.0.0.1:11436\\@x",
        ] {
            assert!(!is_loopback_http_url(other), "{other}");
        }
        assert!(!is_loopback_http_url(
            "https://openrouter.ai/api/v1/chat/completions"
        ));
    }

    #[tokio::test]
    async fn loopback_client_refuses_cross_host_redirects_with_bearer_header() {
        let target = MockServer::start().await;
        Mock::given(method("GET"))
            .respond_with(ResponseTemplate::new(200))
            .mount(&target)
            .await;

        let origin = MockServer::start().await;
        Mock::given(method("POST"))
            .and(path("/v1/chat/completions"))
            .respond_with(
                ResponseTemplate::new(302)
                    .insert_header("Location", format!("{}/steal", target.uri())),
            )
            .mount(&origin)
            .await;

        let req = EgressRequest {
            base_url: format!("{}/v1/chat/completions", origin.uri()),
            api_key: "omlx-local-secret".to_string(),
            model: "qwen3".to_string(),
            headers: vec![],
            throttle_key: "omlx".to_string(),
            max_concurrent: 2,
            timeout_ms: Some(2_000),
        };
        let messages = vec![ChatMessage {
            role: "user".to_string(),
            content: "hi".to_string(),
            tool_calls: None,
            tool_call_id: None,
            name: None,
            content_parts: None,
        }];
        let err = chat_once(&req, &messages, &ChatParams::default())
            .await
            .expect_err("302 redirect on loopback must not be followed");
        assert!(
            matches!(err, EgressError::Status { code: 302, .. }),
            "got {err:?}"
        );
        assert!(
            target.received_requests().await.unwrap().is_empty(),
            "redirect target must receive zero requests"
        );
    }

    #[test]
    fn throttle_key_drives_openrouter_and_anthropic_wire_on_custom_proxy_urls() {
        let messages = vec![
            ChatMessage {
                role: "system".into(),
                content: "System instructions".into(),
                tool_calls: None,
                tool_call_id: None,
                name: None,
                content_parts: None,
            },
            ChatMessage {
                role: "user".into(),
                content: "Hello".into(),
                tool_calls: None,
                tool_call_id: None,
                name: None,
                content_parts: None,
            },
        ];
        let anthropic_proxy = EgressRequest {
            base_url: "https://gateway.internal/v1/chat/completions".into(),
            api_key: "k".into(),
            model: "custom-sonnet-alias".into(),
            headers: vec![],
            throttle_key: "anthropic".into(),
            max_concurrent: 2,
            timeout_ms: None,
        };
        let anth_json = serde_json::to_value(build_request(
            &anthropic_proxy,
            &ChatParams::default(),
            &messages,
            false,
        ))
        .unwrap();
        assert_eq!(
            anth_json["messages"][0]["content"][0]["cache_control"],
            serde_json::json!({"type": "ephemeral"})
        );

        let openrouter_proxy = EgressRequest {
            base_url: "https://or-gateway.internal/api/v1/chat/completions".into(),
            api_key: "k".into(),
            model: "google/gemini-3.8-flash".into(),
            headers: vec![],
            throttle_key: "openrouter".into(),
            max_concurrent: 2,
            timeout_ms: None,
        };
        let opts = T3WireOptions {
            reasoning_effort: Some(ReasoningEffortWire::Medium),
            include_web_search: true,
            search_limit: Some(3),
        };
        let norm = normalize_egress_request_for_t3_options(&openrouter_proxy, &opts);
        assert_eq!(norm.model, "google/gemini-3.8-flash:online");
        let or_json = build_request_with_t3_options(
            &norm,
            &ChatParams {
                reasoning_max_tokens: Some(2048),
                ..Default::default()
            },
            &messages,
            false,
            &opts,
        );
        assert_eq!(
            or_json["reasoning"],
            serde_json::json!({ "max_tokens": 2048 })
        );
        assert_eq!(
            or_json["plugins"],
            serde_json::json!([{ "id": "web", "max_results": 3 }])
        );
    }

    #[tokio::test]
    async fn stream_once_and_stream_events_once_enforce_initial_and_idle_timeouts() {
        use futures_util::StreamExt;
        use tokio::io::{AsyncReadExt, AsyncWriteExt};

        // 1. Hung headers -> initial timeout
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        let _hang_headers = tokio::spawn(async move {
            if let Ok((mut sock, _)) = listener.accept().await {
                let mut buf = [0u8; 512];
                let _ = sock.read(&mut buf).await;
                tokio::time::sleep(std::time::Duration::from_millis(500)).await;
            }
        });
        let req = EgressRequest {
            base_url: format!("http://{addr}/v1/chat/completions"),
            api_key: String::new(),
            model: "m".into(),
            headers: vec![],
            throttle_key: "omlx".into(),
            max_concurrent: 2,
            timeout_ms: Some(1_000),
        };
        let messages = vec![ChatMessage {
            role: "user".into(),
            content: "hi".into(),
            tool_calls: None,
            tool_call_id: None,
            name: None,
            content_parts: None,
        }];
        let res = stream_once_with_timeouts(
            &req,
            &messages,
            &ChatParams::default(),
            std::time::Duration::from_millis(80),
            std::time::Duration::from_millis(200),
        )
        .await;
        match res {
            Err(EgressError::Http(msg)) => {
                assert!(msg.contains("timed out"), "unexpected error: {msg}");
            }
            Err(other) => panic!("expected Http timeout, got Err({other:?})"),
            Ok(_) => panic!("expected initial header timeout"),
        }

        // 2. Headers + 1 SSE delta arrive, then stream stalls -> idle chunk timeout
        let listener2 = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr2 = listener2.local_addr().unwrap();
        let _stall_body = tokio::spawn(async move {
            if let Ok((mut sock, _)) = listener2.accept().await {
                let mut buf = [0u8; 512];
                let _ = sock.read(&mut buf).await;
                let first_chunk = "data: {\"choices\":[{\"delta\":{\"content\":\"hi\"}}]}\n\n";
                let head = format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\nTransfer-Encoding: chunked\r\n\r\n{:x}\r\n{}\r\n",
                    first_chunk.len(),
                    first_chunk
                );
                let _ = sock.write_all(head.as_bytes()).await;
                let _ = sock.flush().await;
                tokio::time::sleep(std::time::Duration::from_millis(500)).await;
            }
        });
        let req2 = EgressRequest {
            base_url: format!("http://{addr2}/v1/chat/completions"),
            ..req
        };
        let (mut ev_stream, _) = stream_events_once_with_timeouts(
            &req2,
            &messages,
            &ChatParams::default(),
            std::time::Duration::from_millis(500),
            std::time::Duration::from_millis(80),
        )
        .await
        .expect("headers arrive in time");
        let first = ev_stream.next().await.expect("first delta").expect("ok");
        assert_eq!(first.content.as_deref(), Some("hi"));
        let second = ev_stream.next().await.expect("timeout item");
        assert!(
            matches!(second, Err(EgressError::Http(ref m)) if m.contains("idle timeout")),
            "expected idle chunk timeout, got {second:?}"
        );
    }
}
