//! Durable embedding HTTP client.

use std::future::Future;
use std::pin::Pin;

use crate::{ActivityOptions, ActivityResult, execute_activity};

use super::types::LlmConfig;

type LlmEmbedActivityFuture =
    Pin<Box<dyn Future<Output = Result<Result<Vec<f32>, String>, String>> + Send>>;

/// Default embedding dimension for the built-in `provider = "local"` feature embedder.
pub const LOCAL_EMBED_DEFAULT_DIM: usize = 256;

fn fnv1a64(seed: u64, bytes: &[u8]) -> u64 {
    let mut h = seed ^ 0xcbf2_9ce4_8422_2325;
    for &b in bytes {
        h ^= u64::from(b);
        h = h.wrapping_mul(0x0100_0000_01b3);
    }
    h
}

/// Deterministic, offline, L2-normalized local embedding over word unigrams, word bigrams,
/// and character trigrams (keyed by `model` so distinct model IDs do not share projection slots).
#[must_use]
pub fn local_embed_text(text: &str, model: &str) -> Vec<f32> {
    let dim = LOCAL_EMBED_DEFAULT_DIM;
    let mut vec = vec![0.0_f32; dim];
    let model_seed = fnv1a64(0, model.as_bytes());
    let tokens: Vec<String> = text
        .split(|c: char| !c.is_alphanumeric() && c != '_' && c != '-')
        .filter(|s| !s.is_empty())
        .map(|s| s.to_ascii_lowercase())
        .collect();

    for (idx, tok) in tokens.iter().enumerate() {
        let h = fnv1a64(model_seed, tok.as_bytes());
        let bucket = (h as usize) % dim;
        let sign = if (h >> 63) == 0 { 1.0_f32 } else { -1.0_f32 };
        vec[bucket] += sign * 1.5;

        if let Some(next) = tokens.get(idx + 1) {
            let bigram = format!("{tok} {next}");
            let hb = fnv1a64(model_seed ^ 0x9e37_79b9_7f4a_7c15, bigram.as_bytes());
            let b_bucket = (hb as usize) % dim;
            let b_sign = if (hb >> 63) == 0 { 1.0_f32 } else { -1.0_f32 };
            vec[b_bucket] += b_sign * 1.0;
        }

        let chars: Vec<char> = tok.chars().collect();
        for win in chars.windows(3) {
            let mut buf = [0u8; 12];
            let mut len = 0;
            for &ch in win {
                len += ch.encode_utf8(&mut buf[len..]).len();
            }
            let hc = fnv1a64(model_seed ^ 0x517c_c1b7_2722_0a95, &buf[..len]);
            let c_bucket = (hc as usize) % dim;
            let c_sign = if (hc >> 63) == 0 { 1.0_f32 } else { -1.0_f32 };
            vec[c_bucket] += c_sign * 0.35;
        }
    }

    let norm = vec.iter().map(|v| v * v).sum::<f32>().sqrt();
    if norm > 1e-8 {
        for v in &mut vec {
            *v /= norm;
        }
    } else if !vec.is_empty() {
        vec[0] = 1.0;
    }
    vec
}

fn is_omlx_provider(provider: &str) -> bool {
    matches!(provider, "omlx" | "omlx_local")
}

fn resolve_omlx_subpath_url(base_url: Option<&str>, subpath: &str) -> Option<String> {
    let raw = base_url?;
    let trimmed = raw.trim().trim_end_matches('/');
    if trimmed.is_empty() {
        return None;
    }
    let lower = trimmed.to_ascii_lowercase();
    let has_http_scheme = lower.starts_with("http://") || lower.starts_with("https://");
    if has_http_scheme && trimmed.ends_with(subpath) {
        Some(trimmed.to_string())
    } else {
        Some(format!(
            "{}{subpath}",
            vox_config::normalize_omlx_v1_base(trimmed)
        ))
    }
}

/// Deterministic offline cosine reranker backed by [`local_embed_text`] (`OMLX-04`).
#[must_use]
pub fn local_rerank_documents(
    query: &str,
    documents: &[String],
    model: &str,
    top_n: Option<usize>,
) -> Vec<vox_llm_egress::RerankScore> {
    if documents.is_empty() {
        return Vec::new();
    }
    let q_vec = local_embed_text(query, model);
    let mut scores: Vec<vox_llm_egress::RerankScore> = documents
        .iter()
        .enumerate()
        .map(|(index, doc)| {
            let d_vec = local_embed_text(doc, model);
            let dot: f64 = q_vec
                .iter()
                .zip(d_vec.iter())
                .map(|(&q, &d)| f64::from(q) * f64::from(d))
                .sum();
            vox_llm_egress::RerankScore {
                index,
                relevance_score: dot,
            }
        })
        .collect();
    scores.sort_by(|a, b| {
        b.relevance_score
            .total_cmp(&a.relevance_score)
            .then_with(|| a.index.cmp(&b.index))
    });
    if let Some(n) = top_n {
        scores.truncate(n);
    }
    scores
}

/// Core durable wrapper for LLM embedding generation.
pub async fn llm_embed(
    options: &ActivityOptions,
    text: &str,
    config: LlmConfig,
) -> ActivityResult<Result<Vec<f32>, String>> {
    let activity_name = format!("llm_embed_{}_{}", config.provider, config.model);

    execute_activity(&activity_name, options, || {
        let text = text.to_string();
        let config = config.clone();

        let fut = async move {
            if config.provider == "local" && config.base_url.is_none() {
                return Ok(Ok(local_embed_text(&text, &config.model)));
            }

            let is_omlx = is_omlx_provider(&config.provider);
            // Resolve the embeddings endpoint and pass it as the base-url override so the
            // egress core posts to /embeddings (resolve_egress's default is chat/completions).
            let embed_base = if is_omlx {
                resolve_omlx_subpath_url(config.base_url.as_deref(), "/embeddings")
                    .unwrap_or_else(vox_config::omlx_embeddings_url)
            } else if let Some(explicit) = config
                .base_url
                .as_deref()
                .map(str::trim)
                .filter(|u| !u.is_empty())
            {
                explicit.to_string()
            } else {
                match config.provider.as_str() {
                    "openrouter" => vox_config::openrouter_embeddings_url(),
                    "openai" => vox_config::openai_embeddings_url(),
                    "hf_router" | "huggingface" => {
                        vox_config::inference::hf_router_embeddings_url()
                    }
                    "ollama" => format!(
                        "{}/v1/embeddings",
                        vox_config::local_ollama_populi_base_url().trim_end_matches('/')
                    ),
                    "voxlocal" | "populi_local" => {
                        let base = vox_config::inference::resolve_vox_local_base_url();
                        format!("{}/v1/embeddings", base.trim_end_matches('/'))
                    }
                    "hf_endpoint" => {
                        return Ok(Err(
                            "hf_endpoint embeddings require base_url pointing to …/v1/embeddings"
                                .to_string(),
                        ));
                    }
                    other => {
                        return Ok(Err(format!(
                            "provider '{other}' has no native embeddings endpoint configured; supply an explicit embeddings base_url or use openrouter/openai/omlx/local"
                        )));
                    }
                }
            };
            if matches!(config.provider.as_str(), "hf_endpoint")
                && (embed_base.trim().is_empty() || !embed_base.contains("embeddings"))
            {
                return Ok(Err(
                    "hf_endpoint embeddings require base_url pointing to …/v1/embeddings"
                        .to_string(),
                ));
            }

            let input = vox_config::resolve_egress::EgressResolveInput {
                provider: config.provider.clone(),
                model: config.model.clone(),
                base_url_override: Some(embed_base),
                timeout_ms: config.timeout_ms,
                api_key_override: config.api_key.clone(),
            };
            let ereq = match vox_config::resolve_egress::resolve_egress(&input) {
                Ok(r) => r,
                Err(e) => {
                    if is_omlx {
                        tracing::warn!(
                            provider = %config.provider,
                            error = %e,
                            "oMLX embeddings egress unavailable; falling back to local_embed_text"
                        );
                        return Ok(Ok(local_embed_text(&text, &config.model)));
                    }
                    return Ok(Err(e));
                }
            };
            let vector = match vox_llm_egress::embed_once(&ereq, &text).await {
                Ok(v) => v,
                Err(vox_llm_egress::EgressError::Http(e)) if is_omlx => {
                    tracing::warn!(
                        provider = %config.provider,
                        error = %e,
                        "oMLX embeddings unreachable; falling back to local_embed_text"
                    );
                    return Ok(Ok(local_embed_text(&text, &config.model)));
                }
                Err(vox_llm_egress::EgressError::Status {
                    code: code @ (400 | 404 | 501 | 502 | 503),
                    ..
                }) if is_omlx => {
                    tracing::warn!(
                        provider = %config.provider,
                        status = code,
                        "oMLX embeddings endpoint returned unavailable/unsupported status; falling back to local_embed_text"
                    );
                    return Ok(Ok(local_embed_text(&text, &config.model)));
                }
                Err(e) => return Ok(Err(e.to_string())),
            };

            if vector.is_empty() {
                return Ok(Err("LLM API returned empty embedding vector".to_string()));
            }

            Ok(Ok(vector))
        };
        let fut_typed: LlmEmbedActivityFuture = Box::pin(fut);
        fut_typed
    })
    .await
}

type LlmRerankActivityFuture = Pin<
    Box<
        dyn Future<Output = Result<Result<Vec<vox_llm_egress::RerankScore>, String>, String>>
            + Send,
    >,
>;

/// Core durable wrapper for cross-encoder reranking (`/v1/rerank`), falling back gracefully
/// to deterministic [`local_rerank_documents`] when `provider` is `omlx`/`omlx_local` and the
/// local server is offline (`OMLX-04`).
pub async fn llm_rerank(
    options: &ActivityOptions,
    query: &str,
    documents: Vec<String>,
    top_n: Option<usize>,
    config: LlmConfig,
) -> ActivityResult<Result<Vec<vox_llm_egress::RerankScore>, String>> {
    let activity_name = format!("llm_rerank_{}_{}", config.provider, config.model);

    execute_activity(&activity_name, options, || {
        let query = query.to_string();
        let documents = documents.clone();
        let config = config.clone();

        let fut = async move {
            if documents.is_empty() {
                return Ok(Ok(Vec::new()));
            }
            if config.provider == "local" && config.base_url.is_none() {
                return Ok(Ok(local_rerank_documents(
                    &query,
                    &documents,
                    &config.model,
                    top_n,
                )));
            }

            let is_omlx = is_omlx_provider(&config.provider);
            let rerank_base = if is_omlx {
                resolve_omlx_subpath_url(config.base_url.as_deref(), "/rerank")
                    .unwrap_or_else(vox_config::omlx_rerank_url)
            } else if let Some(u) = config
                .base_url
                .as_deref()
                .map(str::trim)
                .filter(|u| !u.is_empty())
            {
                u.to_string()
            } else {
                return Ok(Err(format!(
                    "provider '{}' has no native /v1/rerank endpoint configured; set an explicit rerank base_url or use provider 'omlx' / 'local'",
                    config.provider
                )));
            };

            let input = vox_config::resolve_egress::EgressResolveInput {
                provider: config.provider.clone(),
                model: config.model.clone(),
                base_url_override: Some(rerank_base),
                timeout_ms: config.timeout_ms,
                api_key_override: config.api_key.clone(),
            };
            let ereq = match vox_config::resolve_egress::resolve_egress(&input) {
                Ok(r) => r,
                Err(e) => {
                    if is_omlx {
                        tracing::warn!(
                            provider = %config.provider,
                            error = %e,
                            "oMLX rerank egress unavailable; falling back to local_rerank_documents"
                        );
                        return Ok(Ok(local_rerank_documents(
                            &query,
                            &documents,
                            &config.model,
                            top_n,
                        )));
                    }
                    return Ok(Err(e));
                }
            };
            match vox_llm_egress::rerank_once(&ereq, &query, &documents, top_n).await {
                Ok(scores) => Ok(Ok(scores)),
                Err(vox_llm_egress::EgressError::Http(e)) if is_omlx => {
                    tracing::warn!(
                        provider = %config.provider,
                        error = %e,
                        "oMLX rerank unreachable; falling back to local_rerank_documents"
                    );
                    Ok(Ok(local_rerank_documents(
                        &query,
                        &documents,
                        &config.model,
                        top_n,
                    )))
                }
                Err(vox_llm_egress::EgressError::Status {
                    code: code @ (400 | 404 | 501 | 502 | 503),
                    ..
                }) if is_omlx => {
                    tracing::warn!(
                        provider = %config.provider,
                        status = code,
                        "oMLX rerank endpoint returned unavailable/unsupported status; falling back to local_rerank_documents"
                    );
                    Ok(Ok(local_rerank_documents(
                        &query,
                        &documents,
                        &config.model,
                        top_n,
                    )))
                }
                Err(e) => Ok(Err(e.to_string())),
            }
        };
        let fut_typed: LlmRerankActivityFuture = Box::pin(fut);
        fut_typed
    })
    .await
}

#[cfg(test)]
mod tests {
    use wiremock::matchers::{method, path};
    use wiremock::{Mock, MockServer, ResponseTemplate};

    use super::*;

    #[tokio::test]
    async fn omlx_embed_and_rerank_call_live_mock_endpoints() {
        let server = MockServer::start().await;
        Mock::given(method("POST"))
            .and(path("/v1/embeddings"))
            .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
                "data": [{ "index": 0, "embedding": [0.25, 0.5, 0.75] }]
            })))
            .mount(&server)
            .await;
        Mock::given(method("POST"))
            .and(path("/v1/rerank"))
            .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
                "results": [
                    { "index": 0, "relevance_score": 0.15 },
                    { "index": 1, "relevance_score": 0.91 }
                ]
            })))
            .mount(&server)
            .await;

        let mut cfg = LlmConfig::direct("omlx", "qwen3-embed-mlx");
        cfg.base_url = Some(format!("{}/v1", server.uri()));
        cfg.timeout_ms = Some(2_000);

        let vec = match llm_embed(&ActivityOptions::default(), "hello vox", cfg.clone()).await {
            ActivityResult::Ok(Ok(v)) => v,
            other => panic!("expected live embed result, got {other:?}"),
        };
        assert_eq!(vec, vec![0.25, 0.5, 0.75]);

        let ranked = match llm_rerank(
            &ActivityOptions::default(),
            "hello vox",
            vec!["alpha".into(), "hello vox guide".into()],
            Some(1),
            cfg,
        )
        .await
        {
            ActivityResult::Ok(Ok(r)) => r,
            other => panic!("expected live rerank result, got {other:?}"),
        };
        assert_eq!(ranked.len(), 1);
        assert_eq!(ranked[0].index, 1);
    }

    #[tokio::test]
    async fn omlx_embed_and_rerank_fall_back_gracefully_when_offline() {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        drop(listener);

        let mut cfg = LlmConfig::direct("omlx", "qwen3-embed-mlx");
        cfg.base_url = Some(format!("http://{addr}/v1"));
        cfg.timeout_ms = Some(500);

        let vec =
            match llm_embed(&ActivityOptions::default(), "vox tauri svelte", cfg.clone()).await {
                ActivityResult::Ok(Ok(v)) => v,
                other => panic!("expected offline embed fallback, got {other:?}"),
            };
        assert_eq!(vec.len(), LOCAL_EMBED_DEFAULT_DIM);
        assert_eq!(vec, local_embed_text("vox tauri svelte", "qwen3-embed-mlx"));

        let ranked = match llm_rerank(
            &ActivityOptions::default(),
            "vox tauri svelte",
            vec![
                "unrelated recipe pasta".into(),
                "vox tauri svelte workbench ipc".into(),
            ],
            None,
            cfg,
        )
        .await
        {
            ActivityResult::Ok(Ok(r)) => r,
            other => panic!("expected offline rerank fallback, got {other:?}"),
        };
        assert_eq!(ranked[0].index, 1);
    }

    #[tokio::test]
    async fn cloud_providers_never_leak_api_keys_to_openrouter_or_omlx_without_base_url() {
        for provider in [
            "anthropic",
            "groq",
            "mistral",
            "deepseek",
            "sambanova",
            "cerebras",
            "custom",
        ] {
            let mut cfg = LlmConfig::direct(provider, "vendor-model");
            cfg.base_url = None;
            cfg.api_key = Some("sk-vendor-secret".into());

            match llm_embed(&ActivityOptions::default(), "hello", cfg.clone()).await {
                ActivityResult::Ok(Err(e)) => {
                    assert!(
                        e.contains("no native embeddings endpoint"),
                        "{provider}: {e}"
                    );
                }
                other => panic!("{provider} embed without base_url must error, got {other:?}"),
            }

            match llm_rerank(
                &ActivityOptions::default(),
                "hello",
                vec!["doc a".into(), "doc b".into()],
                Some(1),
                cfg,
            )
            .await
            {
                ActivityResult::Ok(Err(e)) => {
                    assert!(
                        e.contains("no native /v1/rerank endpoint"),
                        "{provider}: {e}"
                    );
                }
                other => panic!("{provider} rerank without base_url must error, got {other:?}"),
            }
        }
    }

    #[tokio::test]
    async fn omlx_strips_chat_completions_subpath_and_falls_back_on_unsupported_status() {
        assert_eq!(
            resolve_omlx_subpath_url(
                Some("http://127.0.0.1:8000/v1/chat/completions"),
                "/embeddings"
            ),
            Some("http://127.0.0.1:8000/v1/embeddings".to_string())
        );
        assert_eq!(
            resolve_omlx_subpath_url(Some("http://127.0.0.1:8000/v1/messages"), "/rerank"),
            Some("http://127.0.0.1:8000/v1/rerank".to_string())
        );

        let server = MockServer::start().await;
        Mock::given(method("POST"))
            .and(path("/v1/embeddings"))
            .respond_with(ResponseTemplate::new(404).set_body_string("not mounted"))
            .mount(&server)
            .await;
        Mock::given(method("POST"))
            .and(path("/v1/rerank"))
            .respond_with(ResponseTemplate::new(501).set_body_string("not implemented"))
            .mount(&server)
            .await;

        let mut cfg = LlmConfig::direct("omlx", "qwen3-embed-mlx");
        cfg.base_url = Some(format!("{}/v1/chat/completions", server.uri()));
        cfg.timeout_ms = Some(2_000);

        let vec = match llm_embed(&ActivityOptions::default(), "vox fallback", cfg.clone()).await {
            ActivityResult::Ok(Ok(v)) => v,
            other => panic!("expected 404 status embed fallback, got {other:?}"),
        };
        assert_eq!(vec, local_embed_text("vox fallback", "qwen3-embed-mlx"));

        let ranked = match llm_rerank(
            &ActivityOptions::default(),
            "vox fallback",
            vec!["other text".into(), "vox fallback match".into()],
            Some(1),
            cfg,
        )
        .await
        {
            ActivityResult::Ok(Ok(r)) => r,
            other => panic!("expected 501 status rerank fallback, got {other:?}"),
        };
        assert_eq!(ranked[0].index, 1);
    }
}
