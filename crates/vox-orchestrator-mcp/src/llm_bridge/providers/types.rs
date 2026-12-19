use serde::{Deserialize, Serialize};

#[derive(Debug, Deserialize)]
pub(crate) struct GeminiResponse {
    pub candidates: Option<Vec<GeminiCandidate>>,
    #[serde(rename = "usageMetadata")]
    pub usage_metadata: Option<GeminiUsageMeta>,
    #[serde(default, rename = "promptFeedback")]
    pub prompt_feedback: Option<GeminiPromptFeedback>,
}

#[derive(Debug, Deserialize)]
pub(crate) struct GeminiPromptFeedback {
    #[serde(default, rename = "blockReason")]
    pub block_reason: Option<String>,
}

/// One web source behind a research answer, in a provider-neutral shape.
///
/// Gemini grounding, Gemini `citationMetadata`, Anthropic web-search citations and the
/// Gemini Deep Research report all parse into this.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct ProviderCitation {
    pub url: String,
    pub title: String,
    /// Text the source backs (answer segment or quoted source text); empty if unknown.
    pub cited_text: String,
    /// Character span in the answer, when the provider reports one.
    pub start_index: Option<u32>,
    pub end_index: Option<u32>,
}

#[derive(Debug, Deserialize)]
pub(crate) struct GeminiCandidate {
    pub content: Option<GeminiContent>,
    #[serde(rename = "groundingMetadata")]
    pub grounding_metadata: Option<GeminiGroundingMetadata>,
    #[serde(rename = "citationMetadata")]
    pub citation_metadata: Option<GeminiCitationMetadata>,
    #[serde(default, rename = "finishReason")]
    pub finish_reason: Option<String>,
}

#[derive(Debug, Deserialize)]
pub(crate) struct GeminiGroundingMetadata {
    #[serde(rename = "groundingChunks", default)]
    pub grounding_chunks: Vec<GeminiGroundingChunk>,
    #[serde(rename = "groundingSupports", default)]
    pub grounding_supports: Vec<GeminiGroundingSupport>,
}

#[derive(Debug, Deserialize)]
pub(crate) struct GeminiGroundingChunk {
    pub web: Option<GeminiWebChunk>,
}

#[derive(Debug, Deserialize)]
pub(crate) struct GeminiWebChunk {
    pub uri: Option<String>,
    pub title: Option<String>,
}

#[derive(Debug, Deserialize)]
pub(crate) struct GeminiGroundingSupport {
    pub segment: Option<GeminiSegment>,
    #[serde(rename = "groundingChunkIndices", default)]
    pub grounding_chunk_indices: Vec<usize>,
}

#[derive(Debug, Deserialize)]
pub(crate) struct GeminiSegment {
    #[serde(rename = "startIndex", default)]
    pub start_index: Option<u32>,
    #[serde(rename = "endIndex", default)]
    pub end_index: Option<u32>,
    #[serde(default)]
    pub text: Option<String>,
}

#[derive(Debug, Deserialize)]
pub(crate) struct GeminiCitationMetadata {
    #[serde(rename = "citationSources", default)]
    pub citation_sources: Vec<GeminiCitationSource>,
}

#[derive(Debug, Deserialize)]
pub(crate) struct GeminiCitationSource {
    #[serde(rename = "startIndex", default)]
    pub start_index: Option<u32>,
    #[serde(rename = "endIndex", default)]
    pub end_index: Option<u32>,
    pub uri: Option<String>,
}

impl GeminiCandidate {
    /// Sources behind this candidate: one per (supported segment, chunk) pair, then chunks no
    /// segment cites, then `citationMetadata` sources not already listed. Deduped by
    /// (url, span).
    pub(crate) fn citations(&self) -> Vec<ProviderCitation> {
        let mut out: Vec<ProviderCitation> = Vec::new();
        let mut push = |c: ProviderCitation| {
            if !out.iter().any(|o| {
                o.url == c.url && o.start_index == c.start_index && o.end_index == c.end_index
            }) {
                out.push(c);
            }
        };
        if let Some(g) = &self.grounding_metadata {
            let chunk = |i: usize| {
                g.grounding_chunks
                    .get(i)
                    .and_then(|c| c.web.as_ref())
                    .and_then(|w| Some((w.uri.clone()?, w.title.clone().unwrap_or_default())))
            };
            let mut cited = std::collections::HashSet::new();
            for s in &g.grounding_supports {
                for &i in &s.grounding_chunk_indices {
                    if let Some((url, title)) = chunk(i) {
                        cited.insert(i);
                        let seg = s.segment.as_ref();
                        push(ProviderCitation {
                            url,
                            title,
                            cited_text: seg.and_then(|x| x.text.clone()).unwrap_or_default(),
                            start_index: seg.and_then(|x| x.start_index),
                            end_index: seg.and_then(|x| x.end_index),
                        });
                    }
                }
            }
            for i in 0..g.grounding_chunks.len() {
                if let (false, Some((url, title))) = (cited.contains(&i), chunk(i)) {
                    push(ProviderCitation {
                        url,
                        title,
                        cited_text: String::new(),
                        start_index: None,
                        end_index: None,
                    });
                }
            }
        }
        if let Some(m) = &self.citation_metadata {
            for s in &m.citation_sources {
                if let Some(url) = s.uri.clone() {
                    push(ProviderCitation {
                        url,
                        title: String::new(),
                        cited_text: String::new(),
                        start_index: s.start_index,
                        end_index: s.end_index,
                    });
                }
            }
        }
        out
    }
}

#[derive(Debug, Deserialize)]
pub(crate) struct GeminiContent {
    pub parts: Option<Vec<GeminiPart>>,
}

#[derive(Debug, Deserialize)]
pub(crate) struct GeminiPart {
    pub text: Option<String>,
    #[serde(default)]
    pub thought: Option<bool>,
}

#[derive(Debug, Deserialize)]
pub(crate) struct GeminiUsageMeta {
    #[serde(rename = "promptTokenCount")]
    pub prompt_token_count: Option<u32>,
    #[serde(rename = "candidatesTokenCount")]
    pub candidates_token_count: Option<u32>,
}

#[derive(Debug, Deserialize)]
pub(crate) struct OllamaChatResponse {
    pub message: Option<OllamaMsg>,
    #[serde(default)]
    pub eval_count: u32,
    #[serde(default)]
    pub prompt_eval_count: u32,
}

#[derive(Debug, Deserialize)]
pub(crate) struct OllamaMsg {
    pub content: Option<String>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct GeminiGenerateBody<'a> {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub system_instruction: Option<GeminiSys<'a>>,
    pub contents: Vec<GeminiTurn<'a>>,
    pub generation_config: GeminiGenCfg<'a>,
    /// `[{"google_search": {}}]` for research-stage requests.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tools: Option<Vec<serde_json::Value>>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct GeminiSys<'a> {
    pub parts: Vec<GeminiPartOut<'a>>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct GeminiPartOut<'a> {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub text: Option<&'a str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub inline_data: Option<GeminiInlineData<'a>>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct GeminiInlineData<'a> {
    pub mime_type: &'a str,
    pub data: &'a str,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct GeminiTurn<'a> {
    pub role: &'a str,
    pub parts: Vec<GeminiPartOut<'a>>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct GeminiGenCfg<'a> {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub temperature: Option<f32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub top_p: Option<f32>,
    pub max_output_tokens: u32,
    #[serde(rename = "responseMimeType", skip_serializing_if = "Option::is_none")]
    pub response_mime_type: Option<&'a str>,
}

#[derive(Serialize)]
pub(crate) struct OllamaChatRequest<'a> {
    pub model: &'a str,
    pub messages: Vec<OllamaChatMsg<'a>>,
    pub stream: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub format: Option<serde_json::Value>,
    pub options: OllamaOptions,
}

#[derive(Serialize)]
pub(crate) struct OllamaChatMsg<'a> {
    pub role: &'a str,
    pub content: &'a str,
}

#[derive(Serialize)]
pub(crate) struct OllamaOptions {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub temperature: Option<f32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub top_p: Option<f32>,
    pub num_predict: i32,
}
