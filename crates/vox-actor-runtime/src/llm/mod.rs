//! OpenAI-compatible chat, streaming, and embeddings around durable activities.

pub mod cascade;
mod chat;
mod embed;
pub mod mesh_quic;
mod run_trace;
mod stream;
mod types;

/// The per-provider AIMD throttle now lives in `vox-llm-egress` (the sanctioned egress
/// core). Re-exported here so existing `vox_actor_runtime::llm::throttle::*` paths keep working.
pub use vox_llm_egress::throttle;

pub use cascade::{CascadeExecutionOutcome, FallbackHop, execute_pre_first_token_cascade};
pub use chat::{
    CONTEXT_EXCEEDED_PREFIX, RATE_LIMITED_ERROR_CLASS, RATE_LIMITED_PREFIX, infer_with_retry,
    llm_chat,
};
pub use embed::{LOCAL_EMBED_DEFAULT_DIM, llm_embed, local_embed_text};

/// Deterministic offline reranker scoring documents by cosine similarity over [`local_embed_text`].
#[must_use]
pub fn local_rerank_documents(
    query: &str,
    documents: &[String],
    top_n: Option<usize>,
    model: &str,
) -> Vec<RerankScore> {
    if documents.is_empty() {
        return Vec::new();
    }
    let q_vec = local_embed_text(query, model);
    let mut scored: Vec<RerankScore> = documents
        .iter()
        .enumerate()
        .map(|(index, doc)| {
            let d_vec = local_embed_text(doc, model);
            let sim: f32 = q_vec.iter().zip(d_vec.iter()).map(|(a, b)| a * b).sum();
            RerankScore {
                index,
                relevance_score: f64::from(sim),
            }
        })
        .collect();
    scored.sort_by(|a, b| {
        b.relevance_score
            .total_cmp(&a.relevance_score)
            .then_with(|| a.index.cmp(&b.index))
    });
    if let Some(limit) = top_n {
        scored.truncate(limit);
    }
    scored
}

/// Durable cross-encoder `/v1/rerank` activity with deterministic local fallback for offline `omlx`/`local`.
pub async fn llm_rerank(
    options: &crate::ActivityOptions,
    query: &str,
    documents: Vec<String>,
    top_n: Option<usize>,
    config: LlmConfig,
) -> crate::ActivityResult<Result<Vec<RerankScore>, String>> {
    let activity_name = format!("llm_rerank_{}_{}", config.provider, config.model);
    let query_owned = query.to_string();
    crate::execute_activity(&activity_name, options, || {
        let q = query_owned.clone();
        let docs = documents.clone();
        let cfg = config.clone();
        let fut = async move {
            if docs.is_empty() {
                return Ok(Ok(Vec::new()));
            }
            if cfg.provider == "local" && cfg.base_url.is_none() {
                return Ok(Ok(local_rerank_documents(&q, &docs, top_n, &cfg.model)));
            }
            let is_local_provider =
                matches!(cfg.provider.as_str(), "omlx" | "omlx_local" | "local");
            let rerank_url = match cfg.base_url.as_deref() {
                Some(raw) if !raw.trim().is_empty() => {
                    let trimmed = raw.trim().trim_end_matches('/');
                    if trimmed.ends_with("/rerank") {
                        trimmed.to_string()
                    } else if trimmed.ends_with("/v1") {
                        format!("{trimmed}/rerank")
                    } else {
                        format!("{trimmed}/v1/rerank")
                    }
                }
                _ if matches!(cfg.provider.as_str(), "omlx" | "omlx_local") => {
                    "http://127.0.0.1:8000/v1/rerank".to_string()
                }
                _ => "https://api.jina.ai/v1/rerank".to_string(),
            };
            let input = vox_config::resolve_egress::EgressResolveInput {
                provider: if matches!(cfg.provider.as_str(), "omlx" | "omlx_local") {
                    "ollama".to_string()
                } else {
                    cfg.provider.clone()
                },
                model: cfg.model.clone(),
                base_url_override: Some(rerank_url),
                timeout_ms: cfg.timeout_ms,
                api_key_override: cfg.api_key.clone(),
            };
            let ereq = match vox_config::resolve_egress::resolve_egress(&input) {
                Ok(r) => r,
                Err(e) => {
                    if is_local_provider {
                        return Ok(Ok(local_rerank_documents(&q, &docs, top_n, &cfg.model)));
                    }
                    return Ok(Err(e));
                }
            };
            match vox_llm_egress::rerank_once(&ereq, &q, &docs, top_n).await {
                Ok(scores) => Ok(Ok(scores)),
                Err(e) => {
                    if is_local_provider {
                        Ok(Ok(local_rerank_documents(&q, &docs, top_n, &cfg.model)))
                    } else {
                        Ok(Err(e.to_string()))
                    }
                }
            }
        };
        let boxed: std::pin::Pin<
            Box<
                dyn std::future::Future<Output = Result<Result<Vec<RerankScore>, String>, String>>
                    + Send,
            >,
        > = Box::pin(fut);
        boxed
    })
    .await
}
pub use mesh_quic::{
    MeshWireFrame, clear_mesh_quic_handler, mesh_quic_chat, mesh_quic_stream,
    mesh_quic_stream_events, register_mesh_quic_handler,
};
pub use run_trace::run_trace_scope;
pub use stream::{
    llm_stream, llm_stream_activity, llm_stream_events, llm_stream_events_activity,
    llm_stream_measured,
};
pub use types::{
    LlmChatMessage, LlmConfig, LlmResponse, LlmToolDef, ModelMetric, ModelRegistryEntry,
};
pub use vox_llm_egress::{
    EgressToolCall, LlmContentPart, LlmImageUrl, RepetitionGuard, RepetitionTripped, RerankScore,
    SseDeltaEvent, ToolCallDelta,
};
pub use vox_llm_egress::{MeasuredCompletion, is_loopback_http_url};
pub use vox_telemetry::{
    FixtureModelIntentResolvedEvent, OrchSubagentDispatchEvent, SubagentDispatchTelemetryPayload,
};
