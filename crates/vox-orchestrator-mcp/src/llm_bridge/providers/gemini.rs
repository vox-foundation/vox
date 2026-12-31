use super::metadata::HttpCallMetadata;
use super::types::{
    GeminiGenCfg, GeminiGenerateBody, GeminiPartOut, GeminiResponse, GeminiSys, GeminiTurn,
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
        let message = match res.text().await {
            Ok(t) => t,
            Err(e) => format!("Gemini HTTP {code}: <failed to read error body: {e}>"),
        };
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

    let text = extract_gemini_text(&parsed).map_err(|message| HttpInferError {
        status: code,
        message,
        is_capability_gap: false,
    })?;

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
        },
    ))
}

/// Answer text from a parsed response, or why there is none
/// (blocked prompt, SAFETY / MAX_TOKENS finish with no parts, ...).
fn extract_gemini_text(parsed: &GeminiResponse) -> Result<String, String> {
    let cand = parsed.candidates.as_ref().and_then(|c| c.first());
    let parts = cand
        .and_then(|c| c.content.as_ref())
        .and_then(|c| c.parts.as_deref())
        .unwrap_or(&[]);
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
    Err(match (block, finish) {
        (Some(b), _) => format!("Gemini returned no text: prompt blocked (blockReason={b})"),
        (None, Some(f)) => format!("Gemini returned no text (finishReason={f})"),
        (None, None) => "Gemini returned no text (no candidates or parts)".to_string(),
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

    fn parse(j: &str) -> GeminiResponse {
        serde_json::from_str(j).unwrap()
    }

    #[test]
    fn gemini_blocked_prompt_is_error() {
        let e = extract_gemini_text(&parse(r#"{"promptFeedback":{"blockReason":"SAFETY"}}"#))
            .unwrap_err();
        assert!(e.contains("blockReason=SAFETY"), "{e}");
    }

    #[test]
    fn gemini_max_tokens_without_parts_is_error() {
        let e = extract_gemini_text(&parse(
            r#"{"candidates":[{"content":{"role":"model"},"finishReason":"MAX_TOKENS"}]}"#,
        ))
        .unwrap_err();
        assert!(e.contains("finishReason=MAX_TOKENS"), "{e}");
    }

    #[test]
    fn gemini_normal_response_still_works() {
        let r = parse(
            r#"{"candidates":[{"content":{"parts":[{"text":"hmm","thought":true},{"text":"hi"}]},"finishReason":"STOP"}]}"#,
        );
        assert_eq!(extract_gemini_text(&r).unwrap(), "hi");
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
