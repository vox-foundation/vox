//! Embedding-backed tool/skill retrieval via `vox_actor_runtime::llm::llm_embed` (`HARN-04`).
//!
//! Keeps `vox-search` completely free of `candle-*` dependencies by delegating all embedding
//! computation through the model-agnostic `vox_actor_runtime::llm::llm_embed` facade (either
//! local deterministic projection or a remote/local `/v1/embeddings` server such as `vox mens serve`).

use std::collections::{HashMap, HashSet};

use vox_actor_runtime::llm::{LlmConfig, llm_embed};
use vox_actor_runtime::{ActivityOptions, ActivityResult};

use crate::embeddings::{VectorSpaceKey, cosine_similarity_checked};

/// Revision-pinned hub embedder model matching `mens/config/domain-profiles.yaml` (`hub.embedder`).
pub const HUB_EMBEDDER_MODEL: &str =
    "Qwen/Qwen3-Embedding-0.6B@97b0c614be4d77ee51c0cef4e5f07c00f9eb65b3";

/// Build an [`LlmConfig`] targeting the pinned `Qwen/Qwen3-Embedding-0.6B` hub embedder.
///
/// - `base_url: None` uses `vox_actor_runtime::llm::llm_embed`'s offline local embedder.
/// - `base_url: Some("http://127.0.0.1:11435/v1/embeddings".into())` posts OpenAI-compatible
///   requests to `vox mens serve`'s `POST /v1/embeddings` route.
#[must_use]
pub fn hub_embedder_config(base_url: Option<String>) -> LlmConfig {
    LlmConfig {
        provider: "local".to_string(),
        model: HUB_EMBEDDER_MODEL.to_string(),
        cost_per_1k: Some(0.0),
        base_url,
        api_key: None,
        temperature: None,
        top_p: None,
        max_tokens: None,
        reasoning_max_tokens: None,
        response_format: None,
        tools: None,
        tool_choice: None,
        timeout_ms: None,
        telemetry_session_id: None,
        telemetry_user_id: None,
        telemetry_task_category: None,
        telemetry_strength_tag: None,
        telemetry_trace_id: None,
        telemetry_attempt_number: None,
        telemetry_skip_interaction: true,
        seed: None,
    }
}

/// Minimal tool/skill descriptor indexed by [`ToolRetriever`].
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct ToolCatalogEntry {
    pub name: String,
    pub description: String,
    #[serde(default)]
    pub input_schema: Option<serde_json::Value>,
}

impl ToolCatalogEntry {
    /// Build a focused text representation combining tool name (raw + space-split tokens),
    /// description, top-level schema description, and required (or small-surface) parameter
    /// names/descriptions for bi-encoder embedding.
    ///
    /// Large optional-parameter bags (e.g. `vox_submit_task`) are omitted so kitchen-sink tools
    /// do not become false-positive retrieval magnets.
    #[must_use]
    pub fn embedding_text(&self) -> String {
        let name_words = self.name.replace(['_', '-'], " ");
        let mut parts = vec![self.name.clone(), name_words, self.description.clone()];
        if let Some(schema) = &self.input_schema {
            if let Some(desc) = schema.get("description").and_then(|v| v.as_str()) {
                parts.push(desc.to_string());
            }
            if let Some(props) = schema.get("properties").and_then(|v| v.as_object()) {
                let required: HashSet<&str> = schema
                    .get("required")
                    .and_then(|v| v.as_array())
                    .map(|arr| arr.iter().filter_map(|v| v.as_str()).collect())
                    .unwrap_or_default();
                let include_all = required.is_empty() && props.len() <= 4;
                for (prop_name, prop_val) in props {
                    if include_all || required.contains(prop_name.as_str()) {
                        parts.push(prop_name.replace(['_', '-'], " "));
                        if let Some(pdesc) = prop_val.get("description").and_then(|v| v.as_str()) {
                            parts.push(pdesc.to_string());
                        }
                    }
                }
            }
        }
        parts.join(" ")
    }
}

/// Ranked tool/skill retrieval hit returned by [`ToolRetriever::retrieve`].
#[derive(Debug, Clone, PartialEq)]
pub struct ToolRetrievalHit {
    pub name: String,
    pub score: f32,
}

fn expand_dev_concept(tok: &str) -> &'static [&'static str] {
    match tok {
        "compile" | "compiles" | "compiling" | "linker" => &["build", "crate"],
        "job" | "jobs" | "work" | "item" | "queued" | "enqueue" => &["task"],
        "abort" | "stop" | "stops" | "terminate" => &["cancel"],
        "patch" | "replace" | "replacement" => &["edit", "structured"],
        "checkout" | "staging" | "untracked" | "modified" | "dirty" => &["git", "status"],
        "pending" | "edits" | "changes" => &["diff", "uncommitted"],
        "settings" | "runtime" => &["config"],
        "linter" | "lints" | "warnings" => &["clippy", "lint"],
        "suite" => &["test", "tests"],
        _ => &[],
    }
}

fn tokenize_content_words(text: &str) -> Vec<String> {
    const STOP: &[&str] = &[
        "a", "an", "and", "are", "as", "at", "be", "by", "for", "from", "if", "in", "into", "is",
        "it", "no", "not", "of", "on", "or", "so", "that", "the", "there", "this", "to", "with",
    ];
    let mut out = Vec::new();
    for raw in text
        .split(|c: char| !c.is_alphanumeric())
        .filter(|s| s.len() >= 2)
    {
        let tok = raw.to_ascii_lowercase();
        if STOP.contains(&tok.as_str()) {
            continue;
        }
        for &syn in expand_dev_concept(&tok) {
            out.push(syn.to_string());
        }
        out.push(tok);
    }
    out
}

/// In-memory hybrid embedding + IDF-lexical index over a tool/skill catalog backed by
/// `vox_actor_runtime::llm::llm_embed` and Reciprocal Rank Fusion.
pub struct ToolRetriever {
    config: LlmConfig,
    space: VectorSpaceKey,
    entries: Vec<(ToolCatalogEntry, Vec<f32>, HashSet<String>)>,
    idf: HashMap<String, f32>,
}

async fn embed_one(text: &str, config: &LlmConfig) -> Result<Vec<f32>, String> {
    let options = ActivityOptions::default();
    match llm_embed(&options, text, config.clone()).await {
        ActivityResult::Ok(Ok(v)) if !v.is_empty() => Ok(v),
        ActivityResult::Ok(Ok(_)) => Err("embedding returned empty vector".to_string()),
        ActivityResult::Ok(Err(e)) => Err(format!("embedding API error: {e}")),
        ActivityResult::Failed(e) => Err(format!("embedding activity failed: {e}")),
        ActivityResult::Cancelled => Err("embedding activity cancelled".to_string()),
    }
}

impl ToolRetriever {
    /// Embed and index all catalog entries using the provided [`LlmConfig`].
    pub async fn index(entries: Vec<ToolCatalogEntry>, config: LlmConfig) -> Result<Self, String> {
        let mut indexed = Vec::with_capacity(entries.len());
        let mut space: Option<VectorSpaceKey> = None;
        let mut df: HashMap<String, usize> = HashMap::new();

        for entry in entries {
            let text = entry.embedding_text();
            let vec = embed_one(&text, &config).await?;
            let entry_space = VectorSpaceKey::from_model_spec(&config.model, vec.len());
            if let Some(expected) = &space {
                crate::embeddings::validate_vector_space(expected, &entry_space)?;
            } else {
                space = Some(entry_space);
            }
            let terms: HashSet<String> = tokenize_content_words(&text).into_iter().collect();
            for term in &terms {
                *df.entry(term.clone()).or_insert(0) += 1;
            }
            indexed.push((entry, vec, terms));
        }

        let n = indexed.len().max(1) as f32;
        let idf = df
            .into_iter()
            .map(|(term, count)| (term, ((n + 1.0) / (count as f32 + 1.0)).ln() + 1.0))
            .collect();

        let space = space.unwrap_or_else(|| VectorSpaceKey::from_model_spec(&config.model, 0));
        Ok(Self {
            config,
            space,
            entries: indexed,
            idf,
        })
    }

    /// Vector space key `(model_id, revision, dim)` for this index.
    #[must_use]
    pub fn vector_space(&self) -> &VectorSpaceKey {
        &self.space
    }

    /// Retrieve the top-`top_k` tools most similar to `query` by fusing checked bi-encoder cosine
    /// similarity (`vox_actor_runtime::llm::llm_embed`) with IDF lexical overlap via RRF.
    pub async fn retrieve(
        &self,
        query: &str,
        top_k: usize,
    ) -> Result<Vec<ToolRetrievalHit>, String> {
        if self.entries.is_empty() || top_k == 0 {
            return Ok(Vec::new());
        }
        let query_vec = embed_one(query, &self.config).await?;
        let query_space = VectorSpaceKey::from_model_spec(&self.config.model, query_vec.len());
        let query_terms = tokenize_content_words(query);

        let mut dense_order: Vec<(usize, f32)> = Vec::with_capacity(self.entries.len());
        let mut lexical_order: Vec<(usize, f32)> = Vec::with_capacity(self.entries.len());

        for (idx, (_entry, doc_vec, doc_terms)) in self.entries.iter().enumerate() {
            let dense_score =
                cosine_similarity_checked(&query_space, &query_vec, &self.space, doc_vec)?;
            dense_order.push((idx, dense_score));

            let mut lex_score = 0.0_f32;
            for qterm in &query_terms {
                if doc_terms.contains(qterm) {
                    lex_score += self.idf.get(qterm).copied().unwrap_or(1.0);
                } else if qterm.len() >= 4 {
                    let prefix = &qterm[..4];
                    if doc_terms.iter().any(|dt| dt.starts_with(prefix)) {
                        lex_score += 0.5;
                    }
                }
            }
            lexical_order.push((idx, lex_score));
        }

        dense_order.sort_by(|a, b| {
            b.1.total_cmp(&a.1)
                .then_with(|| self.entries[a.0].0.name.cmp(&self.entries[b.0].0.name))
        });
        lexical_order.sort_by(|a, b| {
            b.1.total_cmp(&a.1)
                .then_with(|| self.entries[a.0].0.name.cmp(&self.entries[b.0].0.name))
        });

        const RRF_K: f32 = 10.0;
        let mut fused = vec![0.0_f32; self.entries.len()];
        for (rank, (idx, _)) in dense_order.iter().enumerate() {
            fused[*idx] += 1.0 / (RRF_K + (rank + 1) as f32);
        }
        for (rank, (idx, lex_score)) in lexical_order.iter().enumerate() {
            if *lex_score > 0.0 {
                fused[*idx] += 1.0 / (RRF_K + (rank + 1) as f32);
            }
        }

        let mut scored: Vec<ToolRetrievalHit> = self
            .entries
            .iter()
            .enumerate()
            .map(|(idx, (entry, _, _))| ToolRetrievalHit {
                name: entry.name.clone(),
                score: fused[idx],
            })
            .collect();

        scored.sort_by(|a, b| {
            b.score
                .total_cmp(&a.score)
                .then_with(|| a.name.cmp(&b.name))
        });
        scored.truncate(top_k);
        Ok(scored)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;
    use wiremock::matchers::{method, path};
    use wiremock::{Mock, MockServer, ResponseTemplate};

    #[derive(serde::Deserialize)]
    struct CatalogFile {
        tools: Vec<ToolCatalogEntry>,
    }

    #[derive(serde::Deserialize)]
    struct EpisodeRow {
        id: String,
        user_request: String,
        #[serde(default)]
        expect: EpisodeExpect,
    }

    #[derive(Default, serde::Deserialize)]
    struct EpisodeExpect {
        tool: Option<String>,
    }

    #[tokio::test]
    async fn tool_retrieval_recall_over_agent_episodes_catalog() {
        let workspace_root = Path::new(env!("CARGO_MANIFEST_DIR"))
            .parent()
            .and_then(|p| p.parent())
            .expect("workspace root");
        let catalog_path = workspace_root.join("mens/data/agent_episodes/tool-catalog.v1.json");
        let episodes_path = workspace_root.join("mens/data/agent_episodes/episodes.v1.jsonl");

        let catalog: CatalogFile = serde_json::from_str(
            &std::fs::read_to_string(&catalog_path).expect("read tool-catalog.v1.json"),
        )
        .expect("parse tool-catalog.v1.json");
        assert!(
            catalog.tools.len() >= 10,
            "expected real tool catalog with >= 10 tools, got {}",
            catalog.tools.len()
        );

        let episodes_raw = std::fs::read_to_string(&episodes_path).expect("read episodes.v1.jsonl");
        let episodes: Vec<(String, String, String)> = episodes_raw
            .lines()
            .filter(|l| !l.trim().is_empty())
            .filter_map(|line| {
                let row: EpisodeRow = serde_json::from_str(line).expect("parse episode row");
                row.expect.tool.map(|tool| (row.id, row.user_request, tool))
            })
            .collect();
        assert!(
            !episodes.is_empty(),
            "expected episodes with expect.tool in episodes.v1.jsonl"
        );

        let retriever = ToolRetriever::index(catalog.tools, hub_embedder_config(None))
            .await
            .expect("index tool catalog");
        assert_eq!(
            retriever.vector_space().model_id,
            "Qwen/Qwen3-Embedding-0.6B"
        );
        assert_eq!(
            retriever.vector_space().revision,
            "97b0c614be4d77ee51c0cef4e5f07c00f9eb65b3"
        );

        let mut hits_at_3 = 0usize;
        let mut hits_at_5 = 0usize;
        let mut missed = Vec::new();

        for (id, query, expected_tool) in &episodes {
            let top5 = retriever.retrieve(query, 5).await.expect("retrieve top-5");
            assert_eq!(top5.len(), 5);
            if top5.iter().take(3).any(|h| h.name == *expected_tool) {
                hits_at_3 += 1;
            }
            if top5.iter().any(|h| h.name == *expected_tool) {
                hits_at_5 += 1;
            } else {
                let got: Vec<&str> = top5.iter().map(|h| h.name.as_str()).collect();
                missed.push(format!("{id} expected={expected_tool} got={got:?}"));
            }
        }

        let recall_at_3 = hits_at_3 as f64 / episodes.len() as f64;
        let recall_at_5 = hits_at_5 as f64 / episodes.len() as f64;
        assert!(
            recall_at_5 >= 0.85,
            "top-5 tool retrieval recall {recall_at_5:.3} ({hits_at_5}/{}) < 0.85 (top-3={recall_at_3:.3}); misses: {missed:?}",
            episodes.len()
        );
    }

    #[tokio::test]
    async fn tool_retriever_calls_openai_v1_embeddings_endpoint() {
        let server = MockServer::start().await;
        Mock::given(method("POST"))
            .and(path("/v1/embeddings"))
            .respond_with(|req: &wiremock::Request| {
                let body: serde_json::Value =
                    serde_json::from_slice(&req.body).expect("valid json");
                let model = body["model"]
                    .as_str()
                    .unwrap_or(HUB_EMBEDDER_MODEL)
                    .to_string();
                let input = body["input"].as_str().unwrap_or_default();
                let vec = vox_actor_runtime::llm::local_embed_text(input, &model);
                let tokens = input.split_whitespace().count().max(1);
                ResponseTemplate::new(200).set_body_json(serde_json::json!({
                    "object": "list",
                    "data": [{
                        "object": "embedding",
                        "index": 0,
                        "embedding": vec,
                    }],
                    "model": model,
                    "usage": {
                        "prompt_tokens": tokens,
                        "total_tokens": tokens,
                    }
                }))
            })
            .mount(&server)
            .await;

        let tools = vec![
            ToolCatalogEntry {
                name: "vox_git_status".to_string(),
                description: "Get current git working tree status.".to_string(),
                input_schema: None,
            },
            ToolCatalogEntry {
                name: "vox_run_tests".to_string(),
                description: "Run cargo test for a specific crate.".to_string(),
                input_schema: None,
            },
        ];
        let endpoint = format!("{}/v1/embeddings", server.uri());
        let retriever = ToolRetriever::index(tools, hub_embedder_config(Some(endpoint)))
            .await
            .expect("index via HTTP /v1/embeddings");
        let hits = retriever
            .retrieve("run cargo unit tests for crate", 1)
            .await
            .expect("retrieve via HTTP /v1/embeddings");
        assert_eq!(hits.len(), 1);
        assert_eq!(hits[0].name, "vox_run_tests");
    }
}
