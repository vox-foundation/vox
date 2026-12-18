//! HTTP clients for OpenRouter-compatible, Gemini, and Ollama chat APIs.

mod anthropic;
mod gemini;
mod gemini_deep_research;
mod metadata;
mod ollama_chat;
mod openai;
mod probe;
mod types;

pub(crate) use anthropic::http_anthropic_direct;
pub(crate) use gemini::http_gemini_with_metadata;
#[allow(unused_imports)] // library lane; no product caller yet
pub(crate) use gemini_deep_research::{
    DeepResearchOptions, DeepResearchReport, run_gemini_deep_research,
};
pub(crate) use metadata::HttpCallMetadata;
pub(crate) use ollama_chat::http_ollama_with_metadata;
pub(crate) use openai::http_openai_compatible_with_headers;
pub(crate) use probe::evict_ollama_model;
pub(crate) use probe::probe_ollama_tags;
pub(crate) use probe::probe_vox_local_health;
pub(crate) use probe::probe_vox_local_models;
pub(crate) use probe::vox_local_generate_base_url;
pub(crate) use types::ProviderCitation;
