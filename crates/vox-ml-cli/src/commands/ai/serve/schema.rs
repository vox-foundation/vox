//! HTTP request/response types for the inference API.

#[cfg(feature = "execution-api")]
use serde::{Deserialize, Serialize};

#[cfg(feature = "execution-api")]
#[derive(Debug, Deserialize, Clone)]
pub struct GenerateRequest {
    pub prompt: String,
    #[serde(default = "default_max_tokens")]
    pub max_tokens: usize,
    #[serde(default = "default_temperature")]
    pub temperature: f32,
    /// Sampling seed. Present: the plugin's sampler is `StdRng::seed_from_u64(seed)`,
    /// so the same seed over the same logits reproduces the same tokens (BENCH-02,
    /// D-12). Absent: entropy-seeded, as before.
    #[serde(default)]
    pub seed: Option<u64>,
    /// Nucleus mass. Absent or `1.0` leaves sampling unfiltered.
    #[serde(default)]
    pub top_p: Option<f32>,
    #[serde(default)]
    pub model: Option<String>,
    /// P015: Optional output mode for constrained decoding (strict_json, jsonl_records, tool_args_json).
    #[serde(default)]
    pub output_mode: Option<String>,
    /// P017: Max retries when output_mode is set and validation fails (default 3).
    #[serde(default = "default_max_retries")]
    pub max_retries: u32,
    /// P016: Optional JSON schema for post-generation validation (when output_mode is set).
    #[serde(default)]
    pub schema: Option<serde_json::Value>,
    /// Answer as an SSE stream of `text_completion` chunks ending in `data: [DONE]`.
    #[serde(default)]
    pub stream: bool,
    /// Per-request system prompt override. When present and non-empty, this
    /// REPLACES the server's startup-default system prompt for this request
    /// only — it is never appended alongside the default. Absent or empty
    /// falls back to the server's startup default, matching pre-existing
    /// behavior exactly. `#[serde(default)]` keeps old callers (no key in
    /// the JSON body at all) unaffected.
    #[serde(default)]
    pub system_prompt: Option<String>,
    /// Serving lane: `codegen`, `hub` or `agent`. Absent (or `null`) means
    /// `codegen`. An unknown value is rejected with a JSON 400 before any
    /// worker call. Kept as a `String` (not a serde enum) so a bad value
    /// reaches `do_generate` and gets the JSON error shape instead of axum's
    /// plain-text 422.
    #[serde(default)]
    pub lane: Option<String>,
}

#[cfg(feature = "execution-api")]
fn default_max_tokens() -> usize {
    256
}
#[cfg(feature = "execution-api")]
fn default_temperature() -> f32 {
    0.7
}
#[cfg(feature = "execution-api")]
fn default_max_retries() -> u32 {
    3
}

#[cfg(feature = "execution-api")]
#[derive(Debug, Serialize)]
pub struct GenerateResponse {
    pub text: String,
    /// Alias for `text` — the orchestrator's VoxLocalAdapter (provider_endpoints.rs +
    /// provider_adapter.rs) deserializes `{ code, valid, errors }` from this endpoint.
    /// Emitting both lets the same server satisfy both callers without a protocol break.
    pub code: String,
    pub tokens_generated: usize,
    pub model: String,
    pub object: &'static str,
    pub choices: Vec<Choice>,
    /// P017: Number of repair retries when output_mode validation failed (0 if none).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub repair_attempts: Option<u32>,
    /// Validation status expected by VoxLocalAdapter: true when output parsed cleanly.
    pub valid: bool,
    /// Validation errors expected by VoxLocalAdapter.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub errors: Vec<String>,
}

#[cfg(feature = "execution-api")]
#[derive(Debug, Serialize)]
pub struct Choice {
    pub text: String,
    pub index: usize,
    pub finish_reason: &'static str,
}

// --- Task B2 (MENS end-to-end completion): `/v1/chat/completions` ---
//
// A thin OpenAI-chat-shaped adapter over the same `do_generate` worker
// pipeline the three text-prompt routes already share (see `mod.rs`'s
// doc comment) — flattens `messages[]`/`tools[]` into the existing
// `GenerateRequest::prompt` (reusing the `tool_args_json` output_mode +
// `validate_structured_output_with_reason` machinery `prompt.rs` already
// has for post-hoc JSON-shape checking, rather than adding a second
// sampling/validation/retry path), and re-wraps `GenerateResponse` into
// `choices[].message`, populating `tool_calls` only when the generated
// text is schema-valid AND names a tool the request actually offered.
// When it isn't (the expected small-model failure mode), the raw text is
// still returned as `content` — the caller's own salvage policy
// (`vox-orchestrator-mcp`'s `agent_loop.rs`) regex-scans it as a fallback.

/// An incoming OpenAI-chat-shaped message. Only `role`/`content` are used by
/// the prompt-flattening adapter; other OpenAI fields (`tool_calls`,
/// `tool_call_id`, `name`) are accepted but not required, since this server
/// only ever answers as the assistant and never round-trips a prior
/// assistant tool call itself.
#[cfg(feature = "execution-api")]
#[derive(Debug, Deserialize, Clone)]
pub struct ChatCompletionMessage {
    pub role: String,
    #[serde(default)]
    pub content: Option<String>,
}

/// OpenAI-chat-shaped request body for `/v1/chat/completions`.
#[cfg(feature = "execution-api")]
#[derive(Debug, Deserialize, Clone)]
pub struct ChatCompletionRequest {
    pub messages: Vec<ChatCompletionMessage>,
    #[serde(default)]
    pub model: Option<String>,
    #[serde(default)]
    pub max_tokens: Option<usize>,
    #[serde(default)]
    pub temperature: Option<f32>,
    /// See `GenerateRequest::seed`.
    #[serde(default)]
    pub seed: Option<u64>,
    /// See `GenerateRequest::top_p`.
    #[serde(default)]
    pub top_p: Option<f32>,
    /// OpenAI tool-definition objects (`{"type":"function","function":{"name",
    /// "description","parameters"}}`), or the flatter `{"name","description"}`
    /// shape — both are accepted by the name/description lookups this route
    /// does when flattening tools into the prompt and validating a candidate
    /// tool call's name against what was actually offered.
    #[serde(default)]
    pub tools: Option<Vec<serde_json::Value>>,
    /// See `GenerateRequest::lane`.
    #[serde(default)]
    pub lane: Option<String>,
    /// Answer as an SSE stream of `chat.completion.chunk` objects.
    #[serde(default)]
    pub stream: bool,
}

#[cfg(feature = "execution-api")]
#[derive(Debug, Serialize)]
pub struct ChatCompletionResponse {
    pub id: String,
    pub object: &'static str,
    pub model: String,
    pub choices: Vec<ChatCompletionChoice>,
}

#[cfg(feature = "execution-api")]
#[derive(Debug, Serialize)]
pub struct ChatCompletionChoice {
    pub index: usize,
    pub message: ChatCompletionResponseMessage,
    pub finish_reason: &'static str,
}

#[cfg(feature = "execution-api")]
#[derive(Debug, Serialize)]
pub struct ChatCompletionResponseMessage {
    pub role: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub content: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tool_calls: Option<Vec<ChatCompletionToolCall>>,
}

#[cfg(feature = "execution-api")]
#[derive(Debug, Serialize, Clone)]
pub struct ChatCompletionToolCall {
    pub id: String,
    #[serde(rename = "type")]
    pub kind: &'static str,
    pub function: ChatCompletionToolCallFunction,
}

/// `arguments` is a JSON-encoded **string**, matching the OpenAI wire format
/// (and what `vox_llm_egress::EgressToolCall`'s client-side parser expects) —
/// not a nested JSON object.
#[cfg(feature = "execution-api")]
#[derive(Debug, Serialize, Clone)]
pub struct ChatCompletionToolCallFunction {
    pub name: String,
    pub arguments: String,
}

// --- HARN-04: OpenAI-compatible `/v1/embeddings` ---

/// Input payload for `POST /v1/embeddings`: accepts either a single string or a batch of strings.
#[cfg(feature = "execution-api")]
#[derive(Debug, Deserialize, Clone)]
#[serde(untagged)]
pub enum EmbeddingsInput {
    Single(String),
    Batch(Vec<String>),
}

#[cfg(feature = "execution-api")]
impl EmbeddingsInput {
    pub fn into_vec(self) -> Vec<String> {
        match self {
            Self::Single(s) => vec![s],
            Self::Batch(v) => v,
        }
    }
}

/// OpenAI-compatible request body for `POST /v1/embeddings`.
#[cfg(feature = "execution-api")]
#[derive(Debug, Deserialize, Clone)]
pub struct EmbeddingsRequest {
    #[serde(default)]
    pub model: Option<String>,
    pub input: EmbeddingsInput,
}

/// Single embedding item in `POST /v1/embeddings` response `data[]`.
#[cfg(feature = "execution-api")]
#[derive(Debug, Serialize, Clone)]
pub struct EmbeddingDatum {
    pub object: &'static str,
    pub index: usize,
    pub embedding: Vec<f32>,
}

/// Token usage summary for `POST /v1/embeddings`.
#[cfg(feature = "execution-api")]
#[derive(Debug, Serialize, Clone)]
pub struct EmbeddingsUsage {
    pub prompt_tokens: usize,
    pub total_tokens: usize,
}

/// OpenAI-compatible response body for `POST /v1/embeddings`.
#[cfg(feature = "execution-api")]
#[derive(Debug, Serialize, Clone)]
pub struct EmbeddingsResponse {
    pub object: &'static str,
    pub data: Vec<EmbeddingDatum>,
    pub model: String,
    pub usage: EmbeddingsUsage,
}

#[cfg(all(test, feature = "execution-api"))]
mod tests {
    use super::{ChatCompletionRequest, GenerateRequest};

    #[test]
    fn chat_completion_request_accepts_seed_and_top_p() {
        let req: ChatCompletionRequest =
            serde_json::from_str(r#"{"messages": [], "seed": 9, "top_p": 0.5}"#).unwrap();
        assert_eq!(req.seed, Some(9));
        assert_eq!(req.top_p, Some(0.5));
        let bare: ChatCompletionRequest = serde_json::from_str(r#"{"messages": []}"#).unwrap();
        assert_eq!((bare.seed, bare.top_p), (None, None));
    }

    /// (c) Backward compat: a `GenerateRequest` JSON body with no
    /// `system_prompt` key at all — the shape every caller sent before this
    /// field existed — must deserialize with `system_prompt: None`, so
    /// `do_generate`/`inference_payload` fall back to the server's startup
    /// default exactly as before this fix.
    #[test]
    fn generate_request_without_system_prompt_key_defaults_to_none() {
        let req: GenerateRequest =
            serde_json::from_str(r#"{"prompt": "hello", "max_tokens": 64}"#).unwrap();
        assert_eq!(req.system_prompt, None);
        assert_eq!(req.prompt, "hello");
        assert_eq!(req.max_tokens, 64);
    }

    #[test]
    fn generate_request_lane_defaults_to_none_and_keeps_the_raw_string() {
        let none: GenerateRequest = serde_json::from_str(r#"{"prompt": "hi"}"#).unwrap();
        assert_eq!(none.lane, None);
        let null: GenerateRequest =
            serde_json::from_str(r#"{"prompt": "hi", "lane": null}"#).unwrap();
        assert_eq!(null.lane, None);
        let hub: GenerateRequest =
            serde_json::from_str(r#"{"prompt": "hi", "lane": "hub"}"#).unwrap();
        assert_eq!(hub.lane.as_deref(), Some("hub"));
        // An unknown lane still deserializes; do_generate turns it into a JSON 400.
        let bogus: GenerateRequest =
            serde_json::from_str(r#"{"prompt": "hi", "lane": "bogus"}"#).unwrap();
        assert_eq!(bogus.lane.as_deref(), Some("bogus"));
    }

    #[test]
    fn chat_completion_request_lane_defaults_to_none() {
        let none: ChatCompletionRequest = serde_json::from_str(r#"{"messages": []}"#).unwrap();
        assert_eq!(none.lane, None);
        let null: ChatCompletionRequest =
            serde_json::from_str(r#"{"messages": [], "lane": null}"#).unwrap();
        assert_eq!(null.lane, None);
    }

    #[test]
    fn chat_completion_request_accepts_lane() {
        let agent: ChatCompletionRequest =
            serde_json::from_str(r#"{"messages": [], "lane": "agent"}"#).unwrap();
        assert_eq!(agent.lane.as_deref(), Some("agent"));
        // An unknown lane still deserializes; do_chat_completions turns it into a JSON 400.
        let bogus: ChatCompletionRequest =
            serde_json::from_str(r#"{"messages": [], "lane": "bogus"}"#).unwrap();
        assert_eq!(bogus.lane.as_deref(), Some("bogus"));
    }

    #[test]
    fn generate_request_with_system_prompt_key_deserializes_it() {
        let req: GenerateRequest =
            serde_json::from_str(r#"{"prompt": "hi", "system_prompt": "be terse"}"#).unwrap();
        assert_eq!(req.system_prompt.as_deref(), Some("be terse"));
    }
}
