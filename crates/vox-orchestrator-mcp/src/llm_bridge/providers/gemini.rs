use super::metadata::HttpCallMetadata;
use super::types::{
    GeminiCandidate, GeminiGenCfg, GeminiGenerateBody, GeminiPartOut, GeminiResponse, GeminiSys,
    GeminiTurn,
};
use crate::llm_bridge::error::HttpInferError;
use crate::llm_bridge::providers::types::GeminiInlineData;

pub(crate) async fn http_gemini_with_metadata(
    client: &reqwest::Client,
    model_id: &str,
    api_key: &str,
    _spec: &vox_orchestrator::models::ModelSpec,
    system: &str,
    user: vox_openai::ChatMessageContent<'_>,
    max_tokens: u64,
    temperature: Option<f32>,
    top_p: Option<f32>,
    json_mode: bool,
    research_stage: bool,
) -> Result<(String, u32, u32, HttpCallMetadata), HttpInferError> {
    let clean_model = sanitize_gemini_model_id(model_id);
    let url = format!(
        "https://generativelanguage.googleapis.com/v1beta/models/{clean_model}:generateContent"
    );

    let system_instruction = if system.is_empty() {
        None
    } else {
        Some(GeminiSys {
            parts: vec![GeminiPartOut {
                text: Some(system),
                inline_data: None,
            }],
        })
    };

    let response_mime_type = if json_mode {
        Some("application/json")
    } else {
        None
    };

    let mut parts = Vec::new();
    match user {
        vox_openai::ChatMessageContent::Text(t) => {
            parts.push(GeminiPartOut {
                text: Some(t),
                inline_data: None,
            });
        }
        vox_openai::ChatMessageContent::Parts(p) => {
            for part in p {
                match part {
                    vox_openai::ChatMessagePart::Text { text } => {
                        parts.push(GeminiPartOut {
                            text: Some(text),
                            inline_data: None,
                        });
                    }
                    vox_openai::ChatMessagePart::ImageUrl { image_url } => {
                        // Gemini expects data format. We assume data:mime;base64,data
                        if image_url.url.starts_with("data:") {
                            if let Some(comma_pos) = image_url.url.find(',') {
                                let header = &image_url.url[5..comma_pos];
                                let data = &image_url.url[comma_pos + 1..];
                                if let Some(semi_pos) = header.find(';') {
                                    let mime = &header[..semi_pos];
                                    parts.push(GeminiPartOut {
                                        text: None,
                                        inline_data: Some(GeminiInlineData {
                                            mime_type: mime,
                                            data,
                                        }),
                                    });
                                }
                            }
                        }
                    }
                }
            }
        }
    }

    let is_thinking_capable = clean_model.contains("-4-")
        || clean_model.contains("3.8")
        || clean_model.contains("3.7")
        || clean_model.contains("-pro")
        || clean_model.contains("flash-latest")
        || clean_model.contains("thinking");
    let effective_max_tokens = if max_tokens < 1024 && is_thinking_capable {
        max_tokens.saturating_add(1024).min(4096)
    } else {
        max_tokens
    };

    let body = GeminiGenerateBody {
        system_instruction,
        contents: vec![GeminiTurn {
            role: "user",
            parts,
        }],
        generation_config: GeminiGenCfg {
            temperature,
            top_p,
            max_output_tokens: effective_max_tokens.min(u32::MAX as u64) as u32,
            response_mime_type,
        },
        tools: gemini_tools(research_stage, json_mode),
    };

    let res = client
        .post(&url)
        .header("x-goog-api-key", api_key)
        .json(&body)
        .send()
        .await
        .map_err(|e| HttpInferError {
            status: 0,
            message: format!("Gemini HTTP: {e}"),
            is_capability_gap: false,
        })?;
    let status = res.status();
    let code = status.as_u16();
    let provider_request_id = res
        .headers()
        .get("x-request-id")
        .and_then(|v| v.to_str().ok())
        .map(ToString::to_string);

    if !status.is_success() {
        let message = gemini_error_message(code, res.text().await);
        return Err(HttpInferError {
            status: code,
            message,
            is_capability_gap: false,
        });
    }

    let parsed: GeminiResponse = res.json().await.map_err(|e| HttpInferError {
        status: code,
        message: format!("Gemini JSON: {e}"),
        is_capability_gap: false,
    })?;

    let text = gemini_text(&parsed, code)?;

    let citations = parsed
        .candidates
        .as_ref()
        .and_then(|c| c.first())
        .map(GeminiCandidate::citations)
        .unwrap_or_default();

    let prompt_t = parsed
        .usage_metadata
        .as_ref()
        .and_then(|u| u.prompt_token_count)
        .unwrap_or(0);
    let out_t = parsed
        .usage_metadata
        .as_ref()
        .and_then(|u| u.candidates_token_count)
        .unwrap_or(0);

    Ok((
        text,
        prompt_t,
        out_t,
        HttpCallMetadata {
            provider_request_id,
            provider_reported_cost_usd: None,
            cache_read_input_tokens: None,
            cache_creation_input_tokens: None,
            citations,
        },
    ))
}

/// Google Search grounding for research-stage requests. The API rejects grounding combined
/// with a JSON response mime type, so JSON-mode requests stay ungrounded.
pub(crate) fn gemini_tools(
    research_stage: bool,
    json_mode: bool,
) -> Option<Vec<serde_json::Value>> {
    (research_stage && !json_mode).then(|| vec![serde_json::json!({ "google_search": {} })])
}

/// Error text for a non-2xx response: keeps the status and body; notes a body-read failure.
fn gemini_error_message<E: std::fmt::Display>(code: u16, body: Result<String, E>) -> String {
    let t = match body {
        Ok(t) => t,
        Err(e) => format!("<failed to read error body: {e}>"),
    };
    format!("Gemini HTTP {code}: {t}")
}

/// Extract the answer text; a response with no text is an error naming the block/finish reason.
fn gemini_text(parsed: &GeminiResponse, code: u16) -> Result<String, HttpInferError> {
    let cand = parsed.candidates.as_ref().and_then(|c| c.first());
    let parts = cand
        .and_then(|c| c.content.as_ref())
        .and_then(|c| c.parts.as_deref())
        .unwrap_or_default();
    let non_thought: Vec<&str> = parts
        .iter()
        .filter(|p| p.thought != Some(true))
        .filter_map(|p| p.text.as_deref())
        .collect();
    let text = if non_thought.is_empty() {
        parts
            .first()
            .and_then(|p| p.text.clone())
            .unwrap_or_default()
    } else {
        non_thought.join("")
    };
    if !text.is_empty() {
        return Ok(text);
    }
    let block = parsed
        .prompt_feedback
        .as_ref()
        .and_then(|f| f.block_reason.as_deref());
    let finish = cand.and_then(|c| c.finish_reason.as_deref());
    let why = match (block, finish) {
        (Some(b), _) => format!("prompt blocked (blockReason={b})"),
        (None, Some(f)) => format!("no text returned (finishReason={f})"),
        (None, None) => "no candidates or text returned".to_string(),
    };
    Err(HttpInferError {
        status: code,
        message: format!("Gemini empty response: {why}"),
        is_capability_gap: false,
    })
}

pub(crate) fn sanitize_gemini_model_id(model_id: &str) -> &str {
    let mut clean = model_id;
    loop {
        if let Some(stripped) = clean.strip_prefix("google-direct/") {
            clean = stripped;
        } else if let Some(stripped) = clean.strip_prefix("google/") {
            clean = stripped;
        } else if let Some(stripped) = clean.strip_prefix("models/") {
            clean = stripped;
        } else {
            break;
        }
    }
    if !clean.is_empty()
        && clean
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_' || c == '.')
    {
        clean
    } else {
        "gemini-flash-latest"
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Shape recorded from a grounded `generateContent` response (text trimmed).
    const GROUNDED_FIXTURE: &str = r#"{
      "candidates": [{
        "content": {"parts": [{"text": "Rust 1.80 stabilised LazyLock."}], "role": "model"},
        "groundingMetadata": {
          "webSearchQueries": ["rust 1.80 lazylock"],
          "groundingChunks": [
            {"web": {"uri": "https://blog.rust-lang.org/1.80", "title": "Rust 1.80"}},
            {"web": {"uri": "https://doc.rust-lang.org/std/sync/struct.LazyLock.html", "title": "LazyLock"}},
            {"web": {"uri": "https://example.org/unused", "title": "Unused"}}
          ],
          "groundingSupports": [
            {"segment": {"startIndex": 0, "endIndex": 30, "text": "Rust 1.80 stabilised LazyLock."},
             "groundingChunkIndices": [0, 1]}
          ]
        },
        "citationMetadata": {"citationSources": [
          {"startIndex": 0, "endIndex": 30, "uri": "https://blog.rust-lang.org/1.80"},
          {"startIndex": 5, "endIndex": 9, "uri": "https://other.example/cite"}
        ]}
      }],
      "usageMetadata": {"promptTokenCount": 10, "candidatesTokenCount": 7}
    }"#;

    #[test]
    fn grounding_and_citation_metadata_become_typed_citations() {
        let parsed: GeminiResponse = serde_json::from_str(GROUNDED_FIXTURE).unwrap();
        let cits = parsed.candidates.unwrap()[0].citations();
        let urls: Vec<&str> = cits.iter().map(|c| c.url.as_str()).collect();
        assert_eq!(
            urls,
            [
                "https://blog.rust-lang.org/1.80",
                "https://doc.rust-lang.org/std/sync/struct.LazyLock.html",
                "https://example.org/unused", // chunk no segment cites is still a source
                "https://other.example/cite",
            ],
            "the citationMetadata duplicate of chunk 0 (same url+span) must be deduped"
        );
        assert_eq!(cits[0].title, "Rust 1.80");
        assert_eq!(cits[0].cited_text, "Rust 1.80 stabilised LazyLock.");
        assert_eq!(
            (cits[0].start_index, cits[0].end_index),
            (Some(0), Some(30))
        );
        assert_eq!(cits[2].cited_text, "");
    }

    #[test]
    fn ungrounded_response_has_no_citations() {
        let parsed: GeminiResponse =
            serde_json::from_str(r#"{"candidates":[{"content":{"parts":[{"text":"hi"}]}}]}"#)
                .unwrap();
        assert!(parsed.candidates.unwrap()[0].citations().is_empty());
    }

    #[test]
    fn google_search_tool_only_for_research_stage_without_json_mode() {
        assert_eq!(
            gemini_tools(true, false),
            Some(vec![serde_json::json!({"google_search": {}})])
        );
        assert!(gemini_tools(false, false).is_none());
        assert!(gemini_tools(true, true).is_none());
    }

    fn resp(json: &str) -> GeminiResponse {
        serde_json::from_str(json).unwrap()
    }

    #[test]
    fn gemini_blocked_prompt_without_candidates_is_error() {
        let e =
            gemini_text(&resp(r#"{"promptFeedback":{"blockReason":"SAFETY"}}"#), 200).unwrap_err();
        assert!(e.message.contains("blockReason=SAFETY"), "{}", e.message);
    }

    #[test]
    fn gemini_max_tokens_without_parts_is_error() {
        let e = gemini_text(
            &resp(r#"{"candidates":[{"content":{"role":"model"},"finishReason":"MAX_TOKENS"}]}"#),
            200,
        )
        .unwrap_err();
        assert!(
            e.message.contains("finishReason=MAX_TOKENS"),
            "{}",
            e.message
        );
    }

    #[test]
    fn gemini_error_message_keeps_status_and_body() {
        let m = gemini_error_message::<String>(429, Ok("quota exceeded".into()));
        assert_eq!(m, "Gemini HTTP 429: quota exceeded");
    }

    #[test]
    fn gemini_error_message_notes_body_read_failure() {
        let m = gemini_error_message(503, Err("connection reset"));
        assert!(m.contains("503"), "{m}");
        assert!(
            m.contains("failed to read error body: connection reset"),
            "{m}"
        );
    }

    #[test]
    fn gemini_normal_response_ok() {
        let t = gemini_text(
            &resp(
                r#"{"candidates":[{"content":{"parts":[{"text":"hi"}]},"finishReason":"STOP"}]}"#,
            ),
            200,
        )
        .unwrap();
        assert_eq!(t, "hi");
    }

    #[test]
    fn test_gemini_url_strips_google_prefix() {
        assert_eq!(
            sanitize_gemini_model_id("google/gemini-2.5-flash"),
            "gemini-2.5-flash"
        );
        assert_eq!(
            sanitize_gemini_model_id("gemini-2.5-flash"),
            "gemini-2.5-flash"
        );
        assert_eq!(
            sanitize_gemini_model_id("google/gemini-2.0-flash?attack=true"),
            "gemini-flash-latest"
        );
        assert_eq!(
            sanitize_gemini_model_id("google-direct/gemini-3.5-flash-lite"),
            "gemini-3.5-flash-lite"
        );
        assert_eq!(
            sanitize_gemini_model_id("google/gemini-3.8-flash"),
            "gemini-3.8-flash"
        );
        assert_eq!(
            sanitize_gemini_model_id("models/gemini-flash-latest"),
            "gemini-flash-latest"
        );
    }
}
