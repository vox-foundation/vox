//! OpenAI-compatible chat, streaming, and embeddings around durable activities.

pub mod cascade;
mod chat;
mod embed;
mod run_trace;
mod stream;
mod types;

/// The per-provider AIMD throttle now lives in `vox-llm-egress` (the sanctioned egress
/// core). Re-exported here so existing `vox_actor_runtime::llm::throttle::*` paths keep working.
pub use vox_llm_egress::throttle;

pub use chat::{
    CONTEXT_EXCEEDED_PREFIX, RATE_LIMITED_ERROR_CLASS, RATE_LIMITED_PREFIX, infer_with_retry,
    llm_chat,
};
pub use embed::{
    LOCAL_EMBED_DEFAULT_DIM, llm_embed, llm_rerank, local_embed_text, local_rerank_documents,
};
pub use run_trace::run_trace_scope;
pub use stream::{
    llm_stream, llm_stream_activity, llm_stream_events, llm_stream_events_activity,
    llm_stream_measured,
};
pub use types::{
    LlmChatMessage, LlmConfig, LlmResponse, LlmToolDef, ModelMetric, ModelRegistryEntry,
};
pub use vox_llm_egress::MeasuredCompletion;
pub use vox_llm_egress::{
    EgressToolCall, LlmContentPart, LlmImageUrl, RepetitionGuard, RepetitionTripped, RerankScore,
    SseDeltaEvent, ToolCallDelta,
};
pub use vox_telemetry::{
    FixtureModelIntentResolvedEvent, OrchSubagentDispatchEvent, SubagentDispatchTelemetryPayload,
};
