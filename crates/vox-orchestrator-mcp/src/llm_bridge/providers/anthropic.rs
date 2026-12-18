use super::metadata::HttpCallMetadata;
use super::types::ProviderCitation;
use crate::llm_bridge::error::HttpInferError;
use serde::{Deserialize, Serialize};

#[derive(Serialize)]
struct AnthropicMessage<'a> {
    role: &'a str,
    content: &'a str,
}

#[derive(Serialize)]
struct AnthropicRequest<'a> {
    model: &'a str,
    max_tokens: u64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub temperature: Option<f32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub top_p: Option<f32>,
    #[serde(skip_serializing_if = "str::is_empty")]
    system: &'a str,
    messages: Vec<AnthropicMessage<'a>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    tools: Option<Vec<serde_json::Value>>,
}

/// Anthropic server-side web search tool. This is a tool-type identifier, not a model id.
const WEB_SEARCH_TOOL_TYPE: &str = "web_search_20250305";
const WEB_SEARCH_MAX_USES: u32 = 5;

fn anthropic_tools(research_stage: bool) -> Option<Vec<serde_json::Value>> {
    research_stage.then(|| {
        vec![serde_json::json!({
            "type": WEB_SEARCH_TOOL_TYPE,
            "name": "web_search",
            "max_uses": WEB_SEARCH_MAX_USES,
        })]
    })
}

#[derive(Deserialize)]
struct AnthropicContentBlock {
    #[serde(rename = "type")]
    block_type: String,
    text: Option<String>,
    /// `web_search_result_location` entries on `text` blocks.
    #[serde(default)]
    citations: Option<Vec<AnthropicCitation>>,
    /// On `web_search_tool_result`: a list of results, or an error object.
    #[serde(default)]
    content: Option<serde_json::Value>,
}

#[derive(Deserialize)]
struct AnthropicCitation {
    url: Option<String>,
    title: Option<String>,
    cited_text: Option<String>,
}

/// Concatenated answer text plus the web sources behind it: cited ones first (with their
/// quoted text), then search results nothing cited. Deduped by (url, cited_text).
fn text_and_citations(blocks: Vec<AnthropicContentBlock>) -> (String, Vec<ProviderCitation>) {
    let mut text = String::new();
    let mut out: Vec<ProviderCitation> = Vec::new();
    let mut uncited: Vec<ProviderCitation> = Vec::new();
    for block in blocks {
        match block.block_type.as_str() {
            "text" => {
                if let Some(t) = block.text {
                    text.push_str(&t);
                }
                for c in block.citations.unwrap_or_default() {
                    if let Some(url) = c.url {
                        out.push(ProviderCitation {
                            url,
                            title: c.title.unwrap_or_default(),
                            cited_text: c.cited_text.unwrap_or_default(),
                            start_index: None,
                            end_index: None,
                        });
                    }
                }
            }
            "web_search_tool_result" => {
                // An error object (`web_search_tool_result_error`) is not an array: no sources.
                if let Some(serde_json::Value::Array(results)) = block.content {
                    for r in results {
                        if let Some(url) = r.get("url").and_then(|v| v.as_str()) {
                            uncited.push(ProviderCitation {
                                url: url.to_string(),
                                title: r
                                    .get("title")
                                    .and_then(|v| v.as_str())
                                    .unwrap_or_default()
                                    .to_string(),
                                cited_text: String::new(),
                                start_index: None,
                                end_index: None,
                            });
                        }
                    }
                }
            }
            _ => {}
        }
    }
    let mut seen = std::collections::HashSet::new();
    out.retain(|c| seen.insert((c.url.clone(), c.cited_text.clone())));
    for c in uncited {
        if !out.iter().any(|o| o.url == c.url) {
            out.push(c);
        }
    }
    (text, out)
}

#[derive(Deserialize)]
struct AnthropicUsage {
    input_tokens: u32,
    output_tokens: u32,
    #[serde(default)]
    cache_read_input_tokens: Option<u32>,
    #[serde(default)]
    cache_creation_input_tokens: Option<u32>,
}

#[derive(Deserialize)]
struct AnthropicResponse {
    id: String,
    content: Vec<AnthropicContentBlock>,
    usage: AnthropicUsage,
    #[serde(default)]
    stop_reason: Option<String>,
}

/// `pause_turn` means a server-side tool loop stopped mid-answer and needs a continuation
/// request this bridge does not make; the partial text must not pass as a finished answer.
fn reject_paused_turn(stop_reason: Option<&str>) -> Result<(), HttpInferError> {
    if stop_reason == Some("pause_turn") {
        return Err(HttpInferError {
            status: 0,
            message: "Anthropic returned stop_reason=pause_turn (unfinished web-search turn)"
                .into(),
            is_capability_gap: false,
        });
    }
    Ok(())
}

pub(crate) async fn http_anthropic_direct(
    client: &reqwest::Client,
    url: &str,
    api_key: &str,
    spec: &vox_orchestrator::models::ModelSpec,
    model: &str,
    system: &str,
    user: vox_openai::ChatMessageContent<'_>,
    max_tokens: u64,
    temperature: Option<f32>,
    top_p: Option<f32>,
    research_stage: bool,
) -> Result<(String, u32, u32, HttpCallMetadata), HttpInferError> {
    let user_text = match user {
        vox_openai::ChatMessageContent::Text(t) => t,
        vox_openai::ChatMessageContent::Parts(ref p) => p
            .iter()
            .find_map(|part| match part {
                vox_openai::ChatMessagePart::Text { text } => Some(*text),
                _ => None,
            })
            .unwrap_or(""),
    };

    let body = AnthropicRequest {
        model,
        max_tokens: max_tokens.max(1024), // Anthropic requires max_tokens > 0
        temperature,
        top_p,
        system,
        messages: vec![AnthropicMessage {
            role: "user",
            content: user_text,
        }],
        tools: anthropic_tools(research_stage),
    };

    let res = client
        .post(url)
        .header("x-api-key", api_key)
        .header("anthropic-version", "2023-06-01")
        .header("content-type", "application/json")
        .json(&body)
        .send()
        .await
        .map_err(|e| HttpInferError {
            status: 0,
            message: format!("LLM HTTP: {e}"),
            is_capability_gap: false,
        })?;

    let status = res.status();
    let code = status.as_u16();

    let provider_request_id = res
        .headers()
        .get("request-id")
        .and_then(|v| v.to_str().ok())
        .map(ToString::to_string);

    if !status.is_success() {
        let t = res.text().await.unwrap_or_default();
        return Err(HttpInferError {
            status: code,
            message: t,
            is_capability_gap: false,
        });
    }

    let parsed: AnthropicResponse = res.json().await.map_err(|e| HttpInferError {
        status: code,
        message: format!("LLM JSON: {e}"),
        is_capability_gap: false,
    })?;

    reject_paused_turn(parsed.stop_reason.as_deref())?;
    let (text, citations) = text_and_citations(parsed.content);

    let input_tokens = parsed.usage.input_tokens;
    let output_tokens = parsed.usage.output_tokens;
    let cache_read_input_tokens = parsed.usage.cache_read_input_tokens.filter(|&t| t > 0);
    let cache_creation_input_tokens = parsed.usage.cache_creation_input_tokens.filter(|&t| t > 0);

    // Anthropic bills cache reads at cache_read_cost_per_1k and newly-created cache entries at
    // cache_creation_cost_per_1k. Account for these in the estimated cost when reported.
    let non_cached = input_tokens - cache_read_input_tokens.unwrap_or(0).min(input_tokens);
    let cache_read_cost =
        cache_read_input_tokens.unwrap_or(0) as f64 / 1000.0 * spec.cache_read_cost_per_1k;
    let cache_create_cost =
        cache_creation_input_tokens.unwrap_or(0) as f64 / 1000.0 * spec.cache_creation_cost_per_1k;
    let estimated_usd = (non_cached as f64 / 1000.0) * spec.cost_per_1k_input
        + (output_tokens as f64 / 1000.0) * spec.cost_per_1k_output
        + cache_read_cost
        + cache_create_cost;

    Ok((
        text,
        input_tokens,
        output_tokens,
        HttpCallMetadata {
            provider_request_id: provider_request_id.or(Some(parsed.id)),
            provider_reported_cost_usd: Some(estimated_usd),
            cache_read_input_tokens,
            cache_creation_input_tokens,
            citations,
        },
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Shape recorded from a web-search turn: server_tool_use, results, cited text blocks.
    const FIXTURE: &str = r#"{
      "id": "msg_01",
      "usage": {"input_tokens": 12, "output_tokens": 30},
      "content": [
        {"type": "text", "text": "Let me search."},
        {"type": "server_tool_use", "id": "srvtoolu_1", "name": "web_search", "input": {"query": "lazylock"}},
        {"type": "web_search_tool_result", "tool_use_id": "srvtoolu_1", "content": [
          {"type": "web_search_result", "url": "https://blog.rust-lang.org/1.80", "title": "Rust 1.80", "encrypted_content": "x", "page_age": null},
          {"type": "web_search_result", "url": "https://example.org/uncited", "title": "Uncited", "encrypted_content": "y"}
        ]},
        {"type": "text", "text": "LazyLock is stable.", "citations": [
          {"type": "web_search_result_location", "url": "https://blog.rust-lang.org/1.80", "title": "Rust 1.80", "encrypted_index": "z", "cited_text": "LazyLock is now stable"},
          {"type": "web_search_result_location", "url": "https://blog.rust-lang.org/1.80", "title": "Rust 1.80", "encrypted_index": "z", "cited_text": "LazyLock is now stable"}
        ]}
      ]
    }"#;

    #[test]
    fn web_search_citations_parse_into_the_shared_shape() {
        let parsed: AnthropicResponse = serde_json::from_str(FIXTURE).unwrap();
        let (text, cits) = text_and_citations(parsed.content);
        assert_eq!(text, "Let me search.LazyLock is stable.");
        assert_eq!(
            cits.len(),
            2,
            "duplicate citation deduped, uncited result kept"
        );
        assert_eq!(cits[0].url, "https://blog.rust-lang.org/1.80");
        assert_eq!(cits[0].cited_text, "LazyLock is now stable");
        assert_eq!(cits[1].url, "https://example.org/uncited");
        assert_eq!(cits[1].cited_text, "");
    }

    #[test]
    fn search_error_result_yields_no_sources_and_no_panic() {
        let blocks: Vec<AnthropicContentBlock> = serde_json::from_str(
            r#"[{"type":"web_search_tool_result","tool_use_id":"s","content":
                 {"type":"web_search_tool_result_error","error_code":"max_uses_exceeded"}},
                {"type":"text","text":"ok"}]"#,
        )
        .unwrap();
        let (text, cits) = text_and_citations(blocks);
        assert_eq!(text, "ok");
        assert!(cits.is_empty());
    }

    #[test]
    fn paused_turn_is_an_error_not_a_partial_answer() {
        let parsed: AnthropicResponse = serde_json::from_str(
            r#"{"id":"m","content":[],"usage":{"input_tokens":1,"output_tokens":1},"stop_reason":"pause_turn"}"#,
        )
        .unwrap();
        assert!(reject_paused_turn(parsed.stop_reason.as_deref()).is_err());
        assert!(reject_paused_turn(Some("end_turn")).is_ok());
        assert!(reject_paused_turn(None).is_ok());
    }

    #[test]
    fn web_search_tool_only_for_research_stage() {
        let t = anthropic_tools(true).unwrap();
        assert_eq!(t[0]["type"], WEB_SEARCH_TOOL_TYPE);
        assert_eq!(t[0]["name"], "web_search");
        assert!(anthropic_tools(false).is_none());
    }
}
