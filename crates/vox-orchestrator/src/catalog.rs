use crate::models::{ModelCapabilities, ModelSpec, ProviderType, StrengthTag};

#[async_trait::async_trait]
pub trait ModelCatalog: Send + Sync {
    /// Discovers and returns the list of models this catalog supports.
    async fn refresh(&self) -> Result<Vec<ModelSpec>, anyhow::Error>;
}

/// A dynamic catalog that pulls available models from OpenRouter's API.
pub struct OpenRouterCatalog {
    client: reqwest::Client,
}

impl OpenRouterCatalog {
    pub fn new() -> Self {
        Self {
            client: vox_http_client::client_builder()
                .timeout(vox_config::timeouts::D_10S)
                .build()
                .unwrap_or_else(|_| vox_http_client::client()),
        }
    }
}

impl Default for OpenRouterCatalog {
    fn default() -> Self {
        Self::new()
    }
}

#[derive(serde::Deserialize)]
struct OpenRouterModelsResponse {
    data: Vec<OpenRouterModelData>,
}

#[derive(serde::Deserialize, Default)]
struct OpenRouterBenchmarks {
    #[serde(default)]
    artificial_analysis: Option<OpenRouterArtificialAnalysis>,
}

#[derive(serde::Deserialize, Default)]
struct OpenRouterArtificialAnalysis {
    #[serde(default)]
    intelligence_index: Option<f32>,
}

#[derive(serde::Deserialize)]
struct OpenRouterAliasTarget {
    slug: String,
}

#[derive(serde::Deserialize)]
struct OpenRouterModelData {
    id: String,
    pricing: OpenRouterPricing,
    context_length: u64,
    #[serde(default)]
    supported_parameters: Vec<String>,
    #[serde(default)]
    architecture: Option<OpenRouterArchitecture>,
    #[serde(default)]
    description: Option<String>,
    #[serde(default)]
    top_provider: Option<OpenRouterTopProvider>,
    /// Per-request rate limits when the provider exposes them (rpm/rpd).
    #[serde(default)]
    per_request_limits: Option<OpenRouterPerRequestLimits>,
    /// Provider latency statistics surfaced by the OpenRouter catalog.
    #[serde(default)]
    latency: Option<OpenRouterLatency>,
    /// Provider-published unix time; the only recency signal OpenRouter exposes.
    #[serde(default)]
    created: Option<u64>,
    /// Stable dated slug when OpenRouter provides one; falls back to `id`.
    #[serde(default)]
    canonical_slug: Option<String>,
    /// `YYYY-MM-DD` after which OpenRouter stops serving the model.
    #[serde(default)]
    expiration_date: Option<String>,
    #[serde(default)]
    benchmarks: Option<OpenRouterBenchmarks>,
    #[serde(default)]
    alias_target: Option<OpenRouterAliasTarget>,
}

#[derive(serde::Deserialize)]
struct OpenRouterPricing {
    prompt: String,
    completion: String,
}

#[derive(serde::Deserialize, Default)]
struct OpenRouterArchitecture {
    #[serde(default)]
    input_modalities: Vec<String>,
    #[serde(default)]
    output_modalities: Vec<String>,
}

#[derive(serde::Deserialize, Default)]
struct OpenRouterTopProvider {
    #[serde(default)]
    max_completion_tokens: Option<u64>,
    /// Whether this provider applies content moderation filtering.
    #[serde(default)]
    is_moderated: bool,
}

/// Rate limits per request window as reported by OpenRouter.
#[derive(serde::Deserialize, Default)]
struct OpenRouterPerRequestLimits {
    /// Requests per minute allowed for this model/provider combination.
    #[serde(default)]
    requests_per_minute: Option<u32>,
    /// Requests per day allowed for this model/provider combination.
    #[serde(default)]
    requests_per_day: Option<u32>,
}

/// Provider latency statistics from the OpenRouter catalog endpoint.
#[derive(serde::Deserialize, Default)]
struct OpenRouterLatency {
    /// Median latency in milliseconds (p50).
    #[serde(default)]
    p50: Option<u32>,
}

/// Derives `strengths` tags for a model using a three-tier strategy:
///
/// 1. **Parameter graph** — `supported_parameters` fields yield precise capability tags.
/// 2. **Provider family** — known prefixes (e.g. `anthropic`, `deepseek`) fill gaps without
///    relying on prose matching against description strings.
/// 3. **Name / description heuristic** — substring matching as a final catch-all.
///
/// The final set is deduplicated; if still empty after all three tiers, `generalist` is inserted
/// only as a last resort.
fn infer_strengths(
    id: &str,
    description: Option<&str>,
    supported_parameters: &[String],
) -> Vec<StrengthTag> {
    crate::models::generated::infer_strengths(id, description, supported_parameters)
}

#[async_trait::async_trait]
impl ModelCatalog for OpenRouterCatalog {
    async fn refresh(&self) -> Result<Vec<ModelSpec>, anyhow::Error> {
        // Unauthenticated request is fine for getting the OpenRouter model list.
        let resp = self
            .client
            .get(vox_config::openrouter_models_list_url())
            .send()
            .await?;
        if !resp.status().is_success() {
            return Err(anyhow::anyhow!(
                "Failed to fetch models from OpenRouter: HTTP {}",
                resp.status()
            ));
        }

        let text = resp.text().await?;
        specs_from_openrouter_json(&text)
    }
}

/// Civil date (`YYYY-MM-DD`, UTC) for a unix time (Howard Hinnant's days-to-civil).
fn utc_date_iso(unix_secs: u64) -> String {
    let z = (unix_secs / 86_400) as i64 + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + i64::from(m <= 2);
    format!("{y:04}-{m:02}-{d:02}")
}

/// Map an OpenRouter `/api/v1/models` JSON body to specs (today's UTC date drives expiry).
pub(crate) fn specs_from_openrouter_json(json: &str) -> anyhow::Result<Vec<ModelSpec>> {
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or_default();
    specs_from_openrouter_json_at(json, &utc_date_iso(now))
}

/// Pure mapping used by [`OpenRouterCatalog::refresh`] and by tests. Skips `:batch`
/// variants (asynchronous), `~vendor/…-latest` alias entries (they duplicate a real
/// model) and models whose `expiration_date` is on or before `today`.
pub(crate) fn specs_from_openrouter_json_at(
    json: &str,
    today: &str,
) -> anyhow::Result<Vec<ModelSpec>> {
    let body: OpenRouterModelsResponse = serde_json::from_str(json)?;
    // `~vendor/…-latest` entries are skipped as models, but they name each line's current model.
    let alias_targets: std::collections::HashSet<String> = body
        .data
        .iter()
        .filter(|m| m.id.starts_with('~'))
        .filter_map(|m| m.alias_target.as_ref().map(|t| t.slug.clone()))
        .collect();
    let mut models = Vec::new();

    for m in body.data {
        if m.id.ends_with(":batch") || m.id.starts_with('~') {
            continue;
        }
        if m.expiration_date.as_deref().is_some_and(|d| d <= today) {
            continue;
        }

        let cost_input = (m.pricing.prompt.parse::<f64>().unwrap_or(0.0) * 1000.0).max(0.0);
        let cost_output = (m.pricing.completion.parse::<f64>().unwrap_or(0.0) * 1000.0).max(0.0);
        let p_zero = m.pricing.prompt == "0"
            || m.pricing.prompt == "0.0"
            || m.pricing.prompt.starts_with("-")
            || m.pricing.prompt.is_empty();
        let c_zero = m.pricing.completion == "0"
            || m.pricing.completion == "0.0"
            || m.pricing.completion.starts_with("-")
            || m.pricing.completion.is_empty();
        let is_free = p_zero && c_zero;

        // True tokenomics tracked separately via cost_per_1k_input and cost_per_1k_output.
        // The cost_per_1k legacy field defaults to output cost for registry sorting.
        let cost_per_1k = cost_output;

        let provider_prefix = m.id.split('/').next().unwrap_or("unknown");

        let architecture = m.architecture.unwrap_or_default();
        let supports_vision = architecture
            .input_modalities
            .iter()
            .any(|v| v.eq_ignore_ascii_case("image"));
        let supports_json = m
            .supported_parameters
            .iter()
            .any(|p| p == "response_format" || p == "structured_outputs");

        // ── Capabilities: rate limits, latency, moderation, uptime ─────────────────────────
        let (rate_limit_rpm, rate_limit_rpd) = m
            .per_request_limits
            .as_ref()
            .map(|r| (r.requests_per_minute, r.requests_per_day))
            .unwrap_or((None, None));

        let latency_p50_ms = m.latency.as_ref().and_then(|l| l.p50);
        let is_moderated = m
            .top_provider
            .as_ref()
            .map(|tp| tp.is_moderated)
            .unwrap_or(false);

        let mut capabilities = ModelCapabilities {
            supports_json,
            supports_vision,
            max_context: m.context_length,
            rate_limit_rpm,
            rate_limit_rpd,
            latency_p50_ms,
            is_moderated,
            uptime_score: None, // populated later by catalog_classifier
            released_at: m.created,
            intelligence_index: m
                .benchmarks
                .as_ref()
                .and_then(|b| b.artificial_analysis.as_ref())
                .and_then(|a| a.intelligence_index),
            is_alias_target: alias_targets.contains(&m.id),
            ..Default::default()
        };
        let inferred = crate::models::infer_capabilities(
            &m.supported_parameters,
            &architecture.input_modalities,
            &architecture.output_modalities,
        );
        capabilities.merge_capability_flags(&inferred);
        let strengths = infer_strengths(&m.id, m.description.as_deref(), &m.supported_parameters);
        let max_tokens = m
            .top_provider
            .and_then(|tp| tp.max_completion_tokens)
            .filter(|n| *n > 0)
            .unwrap_or(m.context_length);

        models.push(ModelSpec {
            id: m.id.clone(),
            canonical_slug: m.canonical_slug.clone().unwrap_or_else(|| m.id.clone()),
            provider: provider_prefix.to_string(),
            provider_type: ProviderType::OpenRouter,
            max_tokens,
            cost_per_1k,
            cost_per_1k_input: cost_input,
            cost_per_1k_output: cost_output,
            is_free,
            strengths,
            capabilities,
            supported_parameters: m.supported_parameters,
            observed_cost_per_1k: None,
            cache_creation_cost_per_1k: 0.0,
            cache_read_cost_per_1k: 0.0,
            supports_prompt_caching: false, // LiteLLM oracle fills this in
            pricing_source: crate::models::spec::PricingSource::OpenRouter,
        });
    }

    Ok(models)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn infer_strengths_tools_parameter_wins_over_generalist() {
        let strengths = infer_strengths(
            "unknown/mystery-model",
            None,
            &["tools".to_string(), "temperature".to_string()],
        );
        assert!(
            strengths.contains(&StrengthTag::Codegen),
            "tools param should yield codegen"
        );
        assert!(
            strengths.contains(&StrengthTag::Logic),
            "tools param should yield logic"
        );
        assert!(
            !strengths.contains(&StrengthTag::Generalist),
            "must not fall through to generalist when tools present"
        );
    }

    #[test]
    fn infer_strengths_provider_family_fills_gap() {
        // deepseek with no special parameters and no name signals — family table alone fills it.
        let strengths = infer_strengths("deepseek/deepseek-r1", None, &[]);
        assert!(
            strengths.contains(&StrengthTag::Codegen),
            "deepseek family → codegen"
        );
        assert!(
            !strengths.contains(&StrengthTag::Generalist),
            "family fill must suppress generalist"
        );
    }

    #[test]
    fn infer_strengths_unknown_provider_uses_name_heuristic() {
        let strengths = infer_strengths("acme/code-assist-7b", None, &["temperature".to_string()]);
        assert!(
            strengths.contains(&StrengthTag::Codegen),
            "name heuristic: 'code' → codegen"
        );
    }

    #[test]
    fn infer_strengths_last_resort_generalist() {
        let strengths = infer_strengths("acme/blob-7b", None, &[]);
        assert_eq!(
            strengths,
            vec![StrengthTag::Generalist],
            "totally unknown model with no signals → generalist only"
        );
    }

    #[test]
    fn infer_strengths_reasoning_param_yields_logic_debugging() {
        let strengths = infer_strengths("x/m", None, &["reasoning".to_string()]);
        assert!(strengths.contains(&StrengthTag::Logic));
        assert!(strengths.contains(&StrengthTag::Debugging));
    }

    #[tokio::test]
    async fn an_unreachable_ollama_leaves_no_ollama_model_to_route_to() {
        let entry = |id: &str, provider_type| ModelSpec {
            id: id.into(),
            canonical_slug: id.into(),
            provider: "test".into(),
            provider_type,
            max_tokens: 4096,
            cost_per_1k: 0.0,
            cost_per_1k_input: 0.0,
            cost_per_1k_output: 0.0,
            is_free: true,
            observed_cost_per_1k: None,
            strengths: vec![StrengthTag::Generalist],
            capabilities: ModelCapabilities::default(),
            cache_creation_cost_per_1k: 0.0,
            cache_read_cost_per_1k: 0.0,
            supports_prompt_caching: false,
            pricing_source: crate::models::spec::PricingSource::Bootstrap,
            supported_parameters: vec![],
        };
        let mut reg = crate::models::ModelRegistry::default();
        reg.register(entry("qwen/qwen-3.8-27b", ProviderType::Ollama));
        reg.register(entry("acme/hosted-1", ProviderType::OpenRouter));
        let installed = sync_installed_ollama(&mut reg, "http://127.0.0.1:9".into()).await;
        assert_eq!(installed, 0);
        assert!(reg.get("qwen/qwen-3.8-27b").is_none());
        assert!(reg.get("acme/hosted-1").is_some());
    }

    #[tokio::test]
    async fn test_huggingface_catalog_known_models_modern() {
        let cat = HuggingFaceCatalog::new();
        let specs = cat.refresh().await.expect("refresh should succeed");
        assert!(
            !specs.iter().any(|s| s.id.contains("Qwen2.5")),
            "Qwen 2.5 must not be in default HF catalog"
        );
        assert!(
            specs.iter().any(|s| s.id.contains("Qwen3")),
            "Qwen 3 should be in default HF catalog"
        );
    }

    #[tokio::test]
    async fn test_mens_catalog_extracts_context_length_from_config() {
        let tmp = tempfile::tempdir().expect("create tempdir");
        let root = tmp.path();

        // 1. Direct config.json with max_position_embeddings
        let run_1 = root.join("run_direct");
        std::fs::create_dir_all(&run_1).unwrap();
        std::fs::write(
            run_1.join("config.json"),
            r#"{"max_position_embeddings": 40960}"#,
        )
        .unwrap();
        assert_eq!(
            MensCatalog::read_context_length_from_dir(&run_1),
            40960,
            "should extract max_position_embeddings from root config.json"
        );

        // 2. final/config.json with context_length
        let run_2 = root.join("run_final");
        let final_dir = run_2.join("final");
        std::fs::create_dir_all(&final_dir).unwrap();
        std::fs::write(
            final_dir.join("config.json"),
            r#"{"context_length": 128000}"#,
        )
        .unwrap();
        assert_eq!(
            MensCatalog::read_context_length_from_dir(&run_2),
            128000,
            "should extract context_length from final/config.json"
        );

        // 3. adapter_manifest.json referencing base_model dir
        let base_model_dir = root.join("base_model");
        std::fs::create_dir_all(&base_model_dir).unwrap();
        std::fs::write(
            base_model_dir.join("config.json"),
            r#"{"max_position_embeddings": 65536}"#,
        )
        .unwrap();

        let run_3 = root.join("run_adapter");
        std::fs::create_dir_all(&run_3).unwrap();
        std::fs::write(
            run_3.join("adapter_manifest.json"),
            format!(
                r#"{{"format":"vox_mens_adapter","version":3,"base_model":{}}}"#,
                serde_json::to_string(&base_model_dir.to_string_lossy()).unwrap()
            ),
        )
        .unwrap();
        assert_eq!(
            MensCatalog::read_context_length_from_dir(&run_3),
            65536,
            "should extract context length from base_model config via adapter_manifest.json"
        );

        // 4. Fallback default when no config exists
        let run_4 = root.join("run_empty");
        std::fs::create_dir_all(&run_4).unwrap();
        assert_eq!(
            MensCatalog::read_context_length_from_dir(&run_4),
            32768,
            "should fallback to 32768 when no config exists"
        );

        // 5. MensCatalog::refresh discovers run and sets max_tokens dynamically
        let mens_root = root.join("workspace_mens");
        let runs_dir = mens_root.join("mens").join("runs");
        let run_refresh = runs_dir.join("test-model");
        let final_dir = run_refresh.join("final");
        std::fs::create_dir_all(&final_dir).unwrap();
        std::fs::write(
            final_dir.join("config.json"),
            r#"{"max_position_embeddings": 40960}"#,
        )
        .unwrap();
        std::fs::write(final_dir.join("tokenizer.json"), b"{}").unwrap();
        std::fs::write(final_dir.join("candle_qlora_adapter.safetensors"), b"stub").unwrap();
        std::fs::write(final_dir.join("adapter_manifest.json"), b"{}").unwrap();

        let catalog = MensCatalog::new(&mens_root);
        let models = catalog.refresh().await.expect("refresh succeeds");
        assert_eq!(models.len(), 1);
        assert_eq!(models[0].id, "mens/test-model");
        assert_eq!(models[0].max_tokens, 40960);
    }

    #[test]
    fn test_mens_catalog_resolves_hf_hub_cache_pinned_revision() {
        let tmp = tempfile::tempdir().expect("create tempdir");
        let hf_root = tmp.path().join("hf_hub");
        let snap_dir = hf_root
            .join("models--Qwen--Qwen3-8B")
            .join("snapshots")
            .join("b968826d9c46dd6066d109eabc6255188de91218");
        std::fs::create_dir_all(&snap_dir).unwrap();
        std::fs::write(
            snap_dir.join("config.json"),
            r#"{"max_position_embeddings": 32768}"#,
        )
        .unwrap();

        let run_dir = tmp.path().join("run_pinned");
        std::fs::create_dir_all(&run_dir).unwrap();
        let base_model_val =
            serde_json::json!("Qwen/Qwen3-8B@b968826d9c46dd6066d109eabc6255188de91218");

        let ctx_len =
            resolve_base_model_context_length_internal(&run_dir, &base_model_val, Some(&hf_root));

        assert_eq!(
            ctx_len,
            Some(32768),
            "must resolve context length from HF hub cache pinned revision"
        );
    }

    #[test]
    fn mens_run_dir_is_listable_requires_tokenizer_with_adapter() {
        let tmp = tempfile::tempdir().expect("tempdir");
        let run = tmp.path().join("e2e-smoke");
        std::fs::create_dir_all(&run).expect("run dir");
        assert!(
            !mens_run_dir_is_listable(&run).expect("listable"),
            "empty run dir must not register"
        );
        std::fs::write(run.join("candle_qlora_adapter.safetensors"), b"stub").expect("adapter");
        assert!(
            !mens_run_dir_is_listable(&run).expect("listable"),
            "adapter alone is not serveable without tokenizer.json"
        );
        std::fs::write(run.join("tokenizer.json"), b"{}").expect("tokenizer");
        assert!(
            !mens_run_dir_is_listable(&run).expect("listable"),
            "adapter + tokenizer without manifest is not serveable"
        );
        std::fs::write(run.join("adapter_manifest.json"), b"{}").expect("manifest");
        assert!(
            mens_run_dir_is_listable(&run).expect("listable"),
            "adapter + tokenizer + manifest at run root is listable"
        );
    }

    #[test]
    fn mens_run_dir_is_listable_rejects_empty_final_subdir() {
        let tmp = tempfile::tempdir().expect("tempdir");
        let run = tmp.path().join("legacy");
        std::fs::create_dir_all(run.join("final")).expect("final");
        assert!(
            !mens_run_dir_is_listable(&run).expect("listable"),
            "empty final/ subdir must not register"
        );
    }

    const SAMPLE_MODELS_JSON: &str = r#"{"data":[
      {"id":"anthropic/claude-sonnet-4.6","canonical_slug":"anthropic/claude-4.6-sonnet-20260101","created":1767225600,
       "pricing":{"prompt":"0.000003","completion":"0.000015"},"context_length":200000,
       "benchmarks":{"artificial_analysis":{"intelligence_index":47.5,"coding_index":null,"agentic_index":null},"design_arena":[]}},
      {"id":"anthropic/claude-sonnet-4.6:batch","created":1767225600,
       "pricing":{"prompt":"0.0000015","completion":"0.0000075"},"context_length":200000},
      {"id":"~deepseek/deepseek-flash-latest","created":1780000000,
       "pricing":{"prompt":"0.0000003","completion":"0.0000012"},"context_length":1048576,
       "alias_target":{"name":"DeepSeek: DeepSeek V4.1 Flash","slug":"deepseek/deepseek-v4.1-flash"}},
      {"id":"qwen/qwen3-coder:free","created":1760000000,
       "pricing":{"prompt":"0","completion":"0"},"context_length":131072},
      {"id":"acme/undated-model",
       "pricing":{"prompt":"0.000001","completion":"0.000002"},"context_length":32000},
      {"id":"acme/expired-model","created":1700000000,"expiration_date":"2026-09-01",
       "pricing":{"prompt":"0.000001","completion":"0.000002"},"context_length":32000},
      {"id":"acme/retiring-later","created":1700000000,"expiration_date":"2026-12-31",
       "pricing":{"prompt":"0.000001","completion":"0.000002"},"context_length":32000}
    ]}"#;

    #[test]
    fn specs_read_created_canonical_slug_and_intelligence_index() {
        let specs = specs_from_openrouter_json_at(SAMPLE_MODELS_JSON, "2026-09-28").expect("parse");
        let sonnet = specs
            .iter()
            .find(|s| s.id == "anthropic/claude-sonnet-4.6")
            .unwrap();
        assert_eq!(sonnet.capabilities.released_at, Some(1_767_225_600));
        assert_eq!(
            sonnet.canonical_slug,
            "anthropic/claude-4.6-sonnet-20260101"
        );
        assert_eq!(sonnet.capabilities.intelligence_index, Some(47.5));
        let free = specs
            .iter()
            .find(|s| s.id == "qwen/qwen3-coder:free")
            .unwrap();
        assert!(free.is_free);
        assert_eq!(
            free.canonical_slug, "qwen/qwen3-coder:free",
            "missing canonical_slug falls back to id"
        );
        assert_eq!(
            free.capabilities.intelligence_index, None,
            "no benchmarks block means None, not 0"
        );
    }

    #[test]
    fn missing_created_stays_none() {
        let specs = specs_from_openrouter_json_at(SAMPLE_MODELS_JSON, "2026-09-28").expect("parse");
        let undated = specs.iter().find(|s| s.id == "acme/undated-model").unwrap();
        assert_eq!(
            undated.capabilities.released_at, None,
            "absent created must not become 0 or now"
        );
    }

    #[test]
    fn batch_alias_and_expired_entries_are_skipped() {
        let specs = specs_from_openrouter_json_at(SAMPLE_MODELS_JSON, "2026-09-28").expect("parse");
        let ids: Vec<&str> = specs.iter().map(|s| s.id.as_str()).collect();
        assert!(
            !ids.iter().any(|i| i.ends_with(":batch")),
            "batch variants are asynchronous: {ids:?}"
        );
        assert!(
            !ids.iter().any(|i| i.starts_with('~')),
            "alias entries duplicate real models: {ids:?}"
        );
        assert!(
            !ids.contains(&"acme/expired-model"),
            "expired model kept: {ids:?}"
        );
        assert!(
            ids.contains(&"acme/retiring-later"),
            "a future expiry is still selectable: {ids:?}"
        );
        assert_eq!(specs.len(), 4);
    }

    #[test]
    fn utc_date_iso_formats_known_instants() {
        assert_eq!(utc_date_iso(0), "1970-01-01");
        assert_eq!(utc_date_iso(1_767_225_600), "2026-01-01");
        assert_eq!(utc_date_iso(1_790_618_686), "2026-09-28");
    }
}
/// Parses Ollama's `details.parameter_size` field (e.g. `"8.2B"`, `"70M"`,
/// `"1.5B"`) into billions of parameters. Returns `None` for anything that
/// doesn't parse — an unknown/future unit suffix, empty string, etc. — so
/// callers never get a silently-wrong number; absence flows through as "no
/// VRAM signal" (`param_count_b: None`), not a guessed default.
fn parse_ollama_parameter_size(raw: &str) -> Option<f32> {
    let s = raw.trim();
    if let Some(digits) = s.strip_suffix('B').or_else(|| s.strip_suffix('b')) {
        return digits.trim().parse::<f32>().ok();
    }
    if let Some(digits) = s.strip_suffix('M').or_else(|| s.strip_suffix('m')) {
        return digits.trim().parse::<f32>().ok().map(|m| m / 1000.0);
    }
    None
}

/// A catalog that pulls available models from local Ollama/Populi.
pub struct OllamaCatalog {
    client: reqwest::Client,
    base_url: String,
}

impl OllamaCatalog {
    pub fn new(base_url: String) -> Self {
        Self {
            client: vox_http_client::client_builder()
                .timeout(vox_config::timeouts::D_5S)
                .build()
                .unwrap_or_else(|_| vox_http_client::client()),
            base_url,
        }
    }

    /// Queries Ollama's `/api/show` endpoint for a specific model's real
    /// context length. `/api/tags` (used by `refresh`) does not return this,
    /// so we need a follow-up call per model. Returns `None` (rather than an
    /// error) on any failure — timeout, non-2xx, missing/unparseable field —
    /// so a single bad model never fails the whole discovery pass; the
    /// caller falls back to the 4096 default in that case.
    async fn fetch_context_length(&self, model_name: &str) -> Option<u64> {
        let url = format!("{}/api/show", self.base_url.trim_end_matches('/'));
        let res = self
            .client
            .post(&url)
            .timeout(vox_config::timeouts::D_5S)
            .json(&serde_json::json!({ "name": model_name }))
            .send()
            .await
            .ok()?;
        if !res.status().is_success() {
            return None;
        }
        let body: serde_json::Value = res.json().await.ok()?;
        // Real shape observed from a running Ollama instance:
        // { ..., "model_info": { "<family>.context_length": 40960, ... }, ... }
        // The key name is family-prefixed (e.g. "qwen3.context_length"), so
        // scan model_info's entries for the first key ending in
        // ".context_length" rather than hardcoding a family name.
        let model_info = body.get("model_info")?.as_object()?;
        model_info
            .iter()
            .find(|(k, _)| k.ends_with(".context_length"))
            .and_then(|(_, v)| v.as_u64())
    }
}

#[async_trait::async_trait]
impl ModelCatalog for OllamaCatalog {
    async fn refresh(&self) -> Result<Vec<ModelSpec>, anyhow::Error> {
        let url = format!("{}/api/tags", self.base_url.trim_end_matches('/'));
        let res = self.client.get(&url).send().await?;
        if !res.status().is_success() {
            return Err(anyhow::anyhow!(
                "Ollama catalog refresh failed: {}",
                res.status()
            ));
        }

        #[derive(serde::Deserialize)]
        struct OllamaTagsResponse {
            models: Vec<OllamaModelData>,
        }
        #[derive(serde::Deserialize)]
        struct OllamaModelData {
            name: String,
            details: Option<OllamaModelDetails>,
        }
        #[derive(serde::Deserialize)]
        struct OllamaModelDetails {
            parameter_size: Option<String>,
        }

        let resp: OllamaTagsResponse = res.json().await?;
        let mut specs = Vec::new();
        for m in resp.models {
            let max_tokens = self.fetch_context_length(&m.name).await.unwrap_or(4096);
            let param_count_b = m
                .details
                .as_ref()
                .and_then(|d| d.parameter_size.as_deref())
                .and_then(parse_ollama_parameter_size);
            specs.push(ModelSpec {
                id: m.name.clone(),
                canonical_slug: format!("ollama/{}", m.name),
                provider: "ollama".to_string(),
                provider_type: ProviderType::Ollama,
                max_tokens,
                cost_per_1k: 0.0,
                cost_per_1k_input: 0.0,
                cost_per_1k_output: 0.0,
                is_free: true,
                strengths: vec![StrengthTag::Generalist],
                capabilities: ModelCapabilities {
                    tier: crate::models::ModelTier::Local,
                    param_count_b,
                    ..Default::default()
                },
                supported_parameters: vec![],
                observed_cost_per_1k: None,
                cache_creation_cost_per_1k: 0.0,
                cache_read_cost_per_1k: 0.0,
                supports_prompt_caching: false,
                pricing_source: crate::models::spec::PricingSource::Bootstrap,
            });
        }
        Ok(specs)
    }
}

/// Merge the live Ollama listing at `base_url` into `registry`: installed models are
/// registered, and Ollama entries that are not installed are dropped (all of them when
/// Ollama is unreachable; see [`crate::models::ModelRegistry::reconcile_ollama`]).
/// Re-derives the routing reference. Returns the number of installed models.
pub async fn sync_installed_ollama(
    registry: &mut crate::models::ModelRegistry,
    base_url: String,
) -> usize {
    let ollama = OllamaCatalog::new(base_url).refresh().await.ok();
    let installed: Option<Vec<String>> = ollama
        .as_ref()
        .map(|models| models.iter().map(|m| m.id.clone()).collect());
    registry.reconcile_ollama(installed.as_deref());
    let models = ollama.unwrap_or_default();
    let count = models.len();
    for m in models {
        registry.register(m);
    }
    registry.apply_routing_reference();
    count
}

/// A catalog for Hugging Face Inference Providers.
pub struct HuggingFaceCatalog {
    #[allow(dead_code)]
    client: reqwest::Client,
}

impl Default for HuggingFaceCatalog {
    fn default() -> Self {
        Self::new()
    }
}

impl HuggingFaceCatalog {
    pub fn new() -> Self {
        Self {
            client: vox_http_client::client_builder()
                .timeout(vox_config::timeouts::D_10S)
                .build()
                .unwrap_or_else(|_| vox_http_client::client()),
        }
    }
}

#[async_trait::async_trait]
impl ModelCatalog for HuggingFaceCatalog {
    async fn refresh(&self) -> Result<Vec<ModelSpec>, anyhow::Error> {
        // This is a placeholder for the actual HF Inference Providers discovery.
        // For now, we return a few high-quality known defaults if no dedicated discovery endpoint is used.
        let known_models = vec![
            "Qwen/Qwen3-32B-Instruct",
            "deepseek-ai/DeepSeek-R1",
            "meta-llama/Llama-3.3-70B-Instruct",
        ];

        let mut specs = Vec::new();
        for m in known_models {
            specs.push(ModelSpec {
                id: m.to_string(),
                canonical_slug: format!("hf/{}", m),
                provider: "hf_router".to_string(),
                provider_type: ProviderType::HuggingFaceRouter,
                max_tokens: 32768,
                cost_per_1k: 0.0, // Often free/included in token
                cost_per_1k_input: 0.0,
                cost_per_1k_output: 0.0,
                is_free: true,
                strengths: vec![StrengthTag::Generalist, StrengthTag::Codegen],
                capabilities: ModelCapabilities {
                    tier: crate::models::ModelTier::Pro,
                    ..Default::default()
                },
                supported_parameters: vec![],
                observed_cost_per_1k: None,
                cache_creation_cost_per_1k: 0.0,
                cache_read_cost_per_1k: 0.0,
                supports_prompt_caching: false,
                pricing_source: crate::models::spec::PricingSource::Bootstrap,
            });
        }
        Ok(specs)
    }
}

/// A catalog for remote Populi mesh nodes.
pub struct PopuliMeshCatalog {
    #[allow(dead_code)]
    client: reqwest::Client,
}

impl Default for PopuliMeshCatalog {
    fn default() -> Self {
        Self::new()
    }
}

impl PopuliMeshCatalog {
    pub fn new() -> Self {
        Self {
            client: vox_http_client::client_builder()
                .timeout(vox_config::timeouts::D_5S)
                .build()
                .unwrap_or_else(|_| vox_http_client::client()),
        }
    }
}

#[async_trait::async_trait]
impl ModelCatalog for PopuliMeshCatalog {
    async fn refresh(&self) -> Result<Vec<ModelSpec>, anyhow::Error> {
        discover_populi_mesh_models().await
    }
}

/// Live Populi mesh model discovery via federation directory (mirrors registry refresh).
pub async fn discover_populi_mesh_models() -> Result<Vec<ModelSpec>, anyhow::Error> {
    #[cfg(feature = "populi-transport")]
    {
        // Task 3.2: trusted, probed peers replace the asserted HTTP directory.
        // No control-URL secret is needed any more -- reachability is the
        // membership test, so an unconfigured or offline node simply yields no
        // candidates instead of an error.
        let mut specs = Vec::new();
        for peer in crate::models::mesh_directory::trusted_peers().await {
            for kind in peer.task_kinds {
                let kind_str = serde_json::to_value(&kind)
                    .ok()
                    .and_then(|v| v.as_str().map(str::to_string))
                    .unwrap_or_else(|| "general".to_string());
                specs.push(ModelSpec {
                    id: format!("mesh/{}/{}", peer.endpoint_id, kind_str),
                    canonical_slug: format!("mesh/{}/{}", peer.endpoint_id, kind_str),
                    provider: "mens".to_string(),
                    provider_type: ProviderType::PopuliMesh,
                    max_tokens: 128_000,
                    cost_per_1k: 0.0,
                    cost_per_1k_input: 0.0,
                    cost_per_1k_output: 0.0,
                    is_free: true,
                    strengths: vec![
                        kind_str
                            .parse::<StrengthTag>()
                            .unwrap_or(StrengthTag::Unknown),
                        StrengthTag::Generalist,
                    ],
                    capabilities: ModelCapabilities {
                        tier: crate::models::ModelTier::Local,
                        writes_vox: true,
                        ..Default::default()
                    },
                    supported_parameters: vec![],
                    observed_cost_per_1k: None,
                    cache_creation_cost_per_1k: 0.0,
                    cache_read_cost_per_1k: 0.0,
                    supports_prompt_caching: false,
                    pricing_source: crate::models::spec::PricingSource::Bootstrap,
                });
            }
        }
        Ok(specs)
    }
    #[cfg(not(feature = "populi-transport"))]
    {
        let _ = ();
        Ok(vec![])
    }
}

/// True when `dir` has artifacts `vox mens serve` / Candle inference can load.
///
/// Candle requires `tokenizer.json` plus **both** the LoRA adapter weights and
/// `adapter_manifest.json` (merged.safetensors alone is not a load path).
fn mens_run_has_serveable_artifacts(dir: &std::path::Path) -> bool {
    dir.join("tokenizer.json").is_file()
        && dir.join("candle_qlora_adapter.safetensors").is_file()
        && dir.join("adapter_manifest.json").is_file()
}

/// Returns true when `path` looks like a listable MENS training run under `mens/runs/`.
///
/// Accepts legacy layouts with a `final` or `checkpoint-*` child that contains serveable
/// artifacts, and flat QLoRA/LoRA packs at the run root (`tokenizer.json` plus adapter
/// artifacts).
fn mens_run_dir_is_listable(path: &std::path::Path) -> std::io::Result<bool> {
    if mens_run_has_serveable_artifacts(path) {
        return Ok(true);
    }

    for entry in std::fs::read_dir(path)?.flatten() {
        if !entry.path().is_dir() {
            continue;
        }
        let file_name = entry.file_name();
        let Some(name) = file_name.to_str() else {
            continue;
        };
        if (name == "final" || name.starts_with("checkpoint-"))
            && mens_run_has_serveable_artifacts(&entry.path())
        {
            return Ok(true);
        }
    }

    Ok(false)
}

/// A catalog for local MENS checkpoints.
pub struct MensCatalog {
    root: std::path::PathBuf,
}

fn parse_context_length_from_config(path: &std::path::Path) -> Option<u32> {
    if !path.is_file() {
        return None;
    }
    let content = std::fs::read_to_string(path).ok()?;
    let val: serde_json::Value = serde_json::from_str(&content).ok()?;
    if let Some(n) = val
        .get("max_position_embeddings")
        .or_else(|| val.get("context_length"))
        .or_else(|| val.get("seq_length"))
        .or_else(|| val.get("model_max_length"))
        .or_else(|| val.get("n_positions"))
        .or_else(|| {
            val.get("model_config").and_then(|m| {
                m.get("max_position_embeddings")
                    .or_else(|| m.get("context_length"))
                    .or_else(|| m.get("seq_length"))
                    .or_else(|| m.get("model_max_length"))
                    .or_else(|| m.get("n_positions"))
            })
        })
    {
        if let Some(v) = n.as_u64() {
            if v > 0 {
                if let Ok(val) = u32::try_from(v) {
                    return Some(val);
                }
            }
        }
        if let Some(s) = n.as_str() {
            if let Ok(v) = s.parse::<u32>() {
                if v > 0 {
                    return Some(v);
                }
            }
        }
    }
    None
}

fn resolve_base_model_context_length(
    dir: &std::path::Path,
    base_model_val: &serde_json::Value,
) -> Option<u32> {
    resolve_base_model_context_length_internal(dir, base_model_val, None)
}

fn resolve_base_model_context_length_internal(
    dir: &std::path::Path,
    base_model_val: &serde_json::Value,
    custom_hub_base: Option<&std::path::Path>,
) -> Option<u32> {
    if let Some(base_str) = base_model_val.as_str() {
        // First check if base_str resolves relative to the run directory
        let rel = dir.join(base_str);
        if rel.is_file() {
            if let Some(len) = parse_context_length_from_config(&rel) {
                return Some(len);
            }
        } else if rel.is_dir() {
            if let Some(len) = parse_context_length_from_config(&rel.join("config.json")) {
                return Some(len);
            }
        }

        // Then check if base_str is an absolute path
        let p = std::path::Path::new(base_str);
        if p.is_absolute() {
            if p.is_file() {
                if let Some(len) = parse_context_length_from_config(p) {
                    return Some(len);
                }
            } else if p.is_dir() {
                if let Some(len) = parse_context_length_from_config(&p.join("config.json")) {
                    return Some(len);
                }
            }
        }

        // Check local Hugging Face hub cache if base is a repo id like "Qwen/Qwen3-0.6B" or pinned "Qwen/Qwen3-8B@<sha>"
        let repo_id = base_str.split('@').next().unwrap_or(base_str);
        let revision_sha = base_str.split('@').nth(1);

        let hub_base = custom_hub_base
            .map(|p| p.to_path_buf())
            .or_else(|| {
                std::env::var("HF_HUB_CACHE")
                    .ok()
                    .map(std::path::PathBuf::from)
            })
            .or_else(|| {
                std::env::var("HF_HOME")
                    .ok()
                    .map(|h| std::path::PathBuf::from(h).join("hub"))
            })
            .or_else(|| {
                dirs::home_dir().map(|home| home.join(".cache").join("huggingface").join("hub"))
            });

        if let Some(hub_root) = hub_base {
            let snapshots_dir = hub_root
                .join(format!("models--{}", repo_id.replace('/', "--")))
                .join("snapshots");
            if snapshots_dir.is_dir() {
                // If a specific revision SHA was provided, check snapshots/<revision_sha>/config.json first
                if let Some(sha) = revision_sha {
                    let rev_dir = snapshots_dir.join(sha);
                    if rev_dir.is_dir() {
                        if let Some(len) =
                            parse_context_length_from_config(&rev_dir.join("config.json"))
                        {
                            return Some(len);
                        }
                    }
                }
                if let Ok(entries) = std::fs::read_dir(&snapshots_dir) {
                    for entry in entries.flatten() {
                        let ep = entry.path();
                        if ep.is_dir() {
                            if let Some(len) =
                                parse_context_length_from_config(&ep.join("config.json"))
                            {
                                return Some(len);
                            }
                        }
                    }
                }
            }
        }
    } else if let Some(base_obj) = base_model_val.as_object() {
        if let Some(n) = base_obj
            .get("max_position_embeddings")
            .or_else(|| base_obj.get("context_length"))
            .or_else(|| base_obj.get("seq_length"))
            .or_else(|| base_obj.get("model_max_length"))
            .or_else(|| base_obj.get("n_positions"))
        {
            if let Some(v) = n.as_u64() {
                if v > 0 {
                    if let Ok(val) = u32::try_from(v) {
                        return Some(val);
                    }
                }
            }
            if let Some(s) = n.as_str() {
                if let Ok(v) = s.parse::<u32>() {
                    if v > 0 {
                        return Some(v);
                    }
                }
            }
        }
    }
    None
}

impl MensCatalog {
    pub fn new(root: impl Into<std::path::PathBuf>) -> Self {
        Self { root: root.into() }
    }

    /// Discovers and returns the context length (in tokens) for a MENS checkpoint run directory.
    /// Checks `config.json` and `final/config.json`, then `adapter_manifest.json` for base model
    /// config, falling back to 32768.
    pub fn read_context_length_from_dir(dir: &std::path::Path) -> u32 {
        let discovered = (|| {
            if let Some(len) = parse_context_length_from_config(&dir.join("config.json")) {
                return len;
            }
            if let Some(len) =
                parse_context_length_from_config(&dir.join("final").join("config.json"))
            {
                return len;
            }

            let manifest_candidates = [
                dir.join("adapter_manifest.json"),
                dir.join("final").join("adapter_manifest.json"),
            ];
            for manifest_path in &manifest_candidates {
                if manifest_path.is_file() {
                    if let Ok(content) = std::fs::read_to_string(manifest_path) {
                        if let Ok(val) = serde_json::from_str::<serde_json::Value>(&content) {
                            if let Some(base_val) = val.get("base_model") {
                                if let Some(len) = resolve_base_model_context_length(dir, base_val)
                                {
                                    return len;
                                }
                            }
                            if let Some(upstream_val) = val
                                .get("provenance")
                                .and_then(|p| p.get("upstream_model_id"))
                            {
                                if let Some(len) =
                                    resolve_base_model_context_length(dir, upstream_val)
                                {
                                    return len;
                                }
                            }
                        }
                    }
                }
            }

            32768
        })();

        if discovered == 0 { 32768 } else { discovered }
    }
    /// Infers parameter count in billions (e.g. `27.0`, `4.0`, `0.8`) from `adapter_card.json`,
    /// `adapter_manifest.json`, or the MENS run directory name.
    pub fn read_param_count_b_from_dir(run_name: &str, dir: &std::path::Path) -> Option<f32> {
        let card_candidates = [
            dir.join("adapter_card.json"),
            dir.join("final").join("adapter_card.json"),
        ];
        for card_path in &card_candidates {
            if let Ok(raw) = std::fs::read_to_string(card_path)
                && let Ok(val) = serde_json::from_str::<serde_json::Value>(&raw)
            {
                if let Some(n) = val.get("param_count_b").and_then(|v| v.as_f64())
                    && (0.1..=1000.0).contains(&n)
                {
                    return Some(n as f32);
                }
                for key in ["base_hf_id", "base_model", "base_rung"] {
                    if let Some(s) = val.get(key).and_then(|v| v.as_str())
                        && let Some(b) = parse_mens_param_count_b_str(s)
                    {
                        return Some(b);
                    }
                }
            }
        }

        if let Some(b) = parse_mens_param_count_b_str(run_name) {
            return Some(b);
        }

        let manifest_candidates = [
            dir.join("adapter_manifest.json"),
            dir.join("final").join("adapter_manifest.json"),
        ];
        for manifest_path in &manifest_candidates {
            if let Ok(raw) = std::fs::read_to_string(manifest_path)
                && let Ok(val) = serde_json::from_str::<serde_json::Value>(&raw)
            {
                if let Some(s) = val.get("base_model").and_then(|v| v.as_str())
                    && let Some(b) = parse_mens_param_count_b_str(s)
                {
                    return Some(b);
                }
                if let Some(s) = val
                    .get("provenance")
                    .and_then(|p| p.get("upstream_model_id"))
                    .and_then(|v| v.as_str())
                    && let Some(b) = parse_mens_param_count_b_str(s)
                {
                    return Some(b);
                }
            }
        }

        None
    }

    fn read_intelligence_index_from_dir(dir: &std::path::Path) -> Option<f32> {
        let scorecard_pass1 = std::fs::read_to_string(dir.join("mens_spoke_scorecard.json"))
            .ok()
            .and_then(|raw| serde_json::from_str::<serde_json::Value>(&raw).ok())
            .and_then(|v| v.get("overall_pass_at_1").and_then(|p| p.as_f64()));
        if let Some(p) = scorecard_pass1 {
            return Some((p.clamp(0.0, 1.0) * 100.0) as f32);
        }

        let gates_passed = std::fs::read_to_string(dir.join("spoke_gates.json"))
            .ok()
            .and_then(|raw| serde_json::from_str::<serde_json::Value>(&raw).ok())
            .is_some_and(|v| spoke_gates_overall_pass(&v));
        if !gates_passed {
            return None;
        }

        let passk_candidates = [
            dir.join("benchmark_passatk.json"),
            dir.join("evidence").join("benchmark_passatk.json"),
        ];
        for passk_path in &passk_candidates {
            if let Ok(raw) = std::fs::read_to_string(passk_path)
                && let Ok(v) = serde_json::from_str::<serde_json::Value>(&raw)
                && let Some(p) = v
                    .get("pass_at_1")
                    .or_else(|| v.get("pass_rate_at_1"))
                    .or_else(|| v.get("overall_pass_at_1"))
                    .and_then(|x| x.as_f64())
            {
                return Some((p.clamp(0.0, 1.0) * 100.0) as f32);
            }
        }

        None
    }
}

fn parse_mens_param_count_b_str(raw: &str) -> Option<f32> {
    // Strip trailing `@<sha>` revision pins so hex commits cannot match `<digit>b`.
    let head = raw.split('@').next().unwrap_or(raw);
    for seg in head.split(|c: char| !c.is_ascii_alphanumeric() && c != '.') {
        if seg.len() < 2 {
            continue;
        }
        let lower = seg.to_ascii_lowercase();
        let Some(num_part) = lower.strip_suffix('b') else {
            continue;
        };
        if num_part.is_empty() || !num_part.bytes().all(|b| b.is_ascii_digit() || b == b'.') {
            continue;
        }
        let parsed = match num_part {
            "27" => Some(27.0_f32),
            "14" => Some(14.0_f32),
            "9" => Some(9.0_f32),
            "8" => Some(8.0_f32),
            "7" => Some(7.0_f32),
            "4" => Some(4.0_f32),
            "3" => Some(3.0_f32),
            "2" => Some(2.0_f32),
            "1.5" => Some(1.5_f32),
            "0.8" | "08" => Some(0.8_f32),
            "0.5" | "05" => Some(0.5_f32),
            other => other
                .parse::<f32>()
                .ok()
                .filter(|v| (0.1..=1000.0).contains(v)),
        };
        if parsed.is_some() {
            return parsed;
        }
    }
    None
}

fn spoke_gates_overall_pass(v: &serde_json::Value) -> bool {
    if let Some(pass) = v
        .get("overall_pass")
        .or_else(|| v.get("overall_passed"))
        .and_then(|b| b.as_bool())
    {
        return pass;
    }
    if let Some(rows) = v.get("rows").and_then(|r| r.as_array()) {
        let mut any_applying = false;
        for row in rows {
            let applies = row.get("applies").and_then(|a| a.as_bool()).unwrap_or(true);
            if !applies {
                continue;
            }
            any_applying = true;
            let passed = row
                .get("state")
                .and_then(|s| s.as_str())
                .is_some_and(|s| s.eq_ignore_ascii_case("passed"));
            if !passed {
                return false;
            }
        }
        return any_applying;
    }
    false
}

#[async_trait::async_trait]
impl ModelCatalog for MensCatalog {
    async fn refresh(&self) -> Result<Vec<ModelSpec>, anyhow::Error> {
        let mut specs = Vec::new();
        let runs_dir = self.root.join("mens").join("runs");
        if !runs_dir.is_dir() {
            return Ok(specs);
        }

        let entries = std::fs::read_dir(&runs_dir)?;
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() {
                let name = path
                    .file_name()
                    .and_then(|n| n.to_str())
                    .unwrap_or("unknown")
                    .to_string();

                if name.starts_with('.') {
                    continue;
                }

                if mens_run_dir_is_listable(&path)? {
                    let ctx_len = Self::read_context_length_from_dir(&path) as u64;
                    let param_count_b = Self::read_param_count_b_from_dir(&name, &path);
                    let intelligence_index = Self::read_intelligence_index_from_dir(&path);
                    specs.push(ModelSpec {
                        id: format!("mens/{}", name),
                        canonical_slug: format!("mens/{}", name),
                        provider: "voxlocal".to_string(),
                        provider_type: ProviderType::VoxLocal,
                        max_tokens: ctx_len,
                        cost_per_1k: 0.0,
                        cost_per_1k_input: 0.0,
                        cost_per_1k_output: 0.0,
                        is_free: true,
                        strengths: vec![
                            StrengthTag::Generalist,
                            StrengthTag::Codegen,
                            StrengthTag::UiCodegen,
                            StrengthTag::Parsing,
                            StrengthTag::Debugging,
                            StrengthTag::Review,
                            StrengthTag::Security,
                            StrengthTag::Logic,
                            StrengthTag::InterAgent,
                            StrengthTag::Planning,
                        ],
                        capabilities: ModelCapabilities {
                            tier: crate::models::ModelTier::Local,
                            supports_json: true,
                            supports_jsonl: true,
                            supports_tool_use: true,
                            supports_native_tools: true,
                            supports_reasoning: true,
                            writes_vox: true,
                            max_context: ctx_len,
                            latency_p50_ms: Some(140),
                            intelligence_index,
                            param_count_b,
                            ..Default::default()
                        },
                        supported_parameters: vec![],
                        observed_cost_per_1k: None,
                        cache_creation_cost_per_1k: 0.0,
                        cache_read_cost_per_1k: 0.0,
                        supports_prompt_caching: false,
                        pricing_source: crate::models::spec::PricingSource::Bootstrap,
                    });
                }
            }
        }
        Ok(specs)
    }
}

/// A catalog that pulls available models directly from Anthropic's API.
pub struct AnthropicDirectCatalog {
    client: reqwest::Client,
}

impl Default for AnthropicDirectCatalog {
    fn default() -> Self {
        Self::new()
    }
}

impl AnthropicDirectCatalog {
    pub fn new() -> Self {
        Self {
            client: vox_http_client::client_builder()
                .timeout(vox_config::timeouts::D_10S)
                .build()
                .unwrap_or_else(|_| vox_http_client::client()),
        }
    }
}

#[async_trait::async_trait]
impl ModelCatalog for AnthropicDirectCatalog {
    async fn refresh(&self) -> Result<Vec<ModelSpec>, anyhow::Error> {
        let api_key = vox_secrets::resolve_secret(vox_secrets::SecretId::AnthropicApiKey)
            .expose()
            .map(|s| s.to_string());
        let Some(key) = api_key else {
            return Ok(vec![]); // Skip if no key
        };

        let res = self
            .client
            .get("https://api.anthropic.com/v1/models")
            .header("x-api-key", key)
            .header("anthropic-version", "2023-06-01")
            .send()
            .await?;

        if !res.status().is_success() {
            return Err(anyhow::anyhow!(
                "Anthropic catalog refresh failed: {}",
                res.status()
            ));
        }

        #[derive(serde::Deserialize)]
        struct AnthropicModelsResponse {
            data: Vec<AnthropicModelData>,
        }
        #[derive(serde::Deserialize)]
        struct AnthropicModelData {
            id: String,
            display_name: String,
        }

        let resp: AnthropicModelsResponse = res.json().await?;
        let mut specs = Vec::new();
        for m in resp.data {
            // Pricing is intentionally left at 0.0 here; the LiteLLMCatalog oracle (fetched
            // immediately after in the refresh pipeline) supplies accurate prices. Hardcoding
            // values caused silent drift as Anthropic updated pricing.
            //
            // IMPORTANT: Until LiteLLM fills in real prices, we must not emit a non-free model
            // with 0.0 costs — that would make it rank as the "cheapest" candidate and distort
            // routing. Mark pricing_unknown=true so the spec is treated as a placeholder and
            // excluded from cost-ranked routing until the next LiteLLM patch arrives.
            let (c_in, c_out) = (0.0_f64, 0.0_f64);

            // Classify tier by model name since we no longer hardcode prices here.
            let is_opus = m.id.contains("opus");
            let tier = if is_opus {
                crate::models::ModelTier::Elite
            } else {
                crate::models::ModelTier::Pro
            };
            specs.push(ModelSpec {
                id: m.id.clone(),
                canonical_slug: format!("anthropic/{}", m.id),
                provider: "anthropic".to_string(),
                provider_type: ProviderType::Anthropic,
                max_tokens: 200_000,
                cost_per_1k: c_out,
                cost_per_1k_input: c_in,
                cost_per_1k_output: c_out,
                // Treat as unknown until LiteLLM supplies real pricing; this prevents
                // zero-priced non-free models from topping economy routing before prices arrive.
                is_free: false,
                strengths: infer_strengths(&m.id, Some(&m.display_name), &[]),
                capabilities: ModelCapabilities {
                    supports_native_tools: true,
                    supports_tool_use: true,
                    supports_reasoning: true,
                    tier,
                    ..Default::default()
                },
                supported_parameters: vec![
                    "tools".to_string(),
                    "tool_choice".to_string(),
                    "thinking".to_string(),
                ],
                observed_cost_per_1k: None,
                cache_creation_cost_per_1k: 0.0,
                cache_read_cost_per_1k: 0.0,
                supports_prompt_caching: false, // LiteLLM will fill this in
                pricing_source: crate::models::spec::PricingSource::Unknown,
            });
        }
        Ok(specs)
    }
}

/// A catalog that pulls available models directly from Google's Generative Language API.
pub struct GoogleDirectCatalog {
    client: reqwest::Client,
}

impl Default for GoogleDirectCatalog {
    fn default() -> Self {
        Self::new()
    }
}

impl GoogleDirectCatalog {
    pub fn new() -> Self {
        Self {
            client: vox_http_client::client_builder()
                .timeout(vox_config::timeouts::D_10S)
                .build()
                .unwrap_or_else(|_| vox_http_client::client()),
        }
    }
}

const GOOGLE_MODELS_BASE_URL: &str =
    "https://generativelanguage.googleapis.com/v1beta/models?pageSize=200";
const GOOGLE_MODELS_MAX_PAGES: usize = 10;

fn deserialize_vec_or_null<'de, D, T>(deserializer: D) -> Result<Vec<T>, D::Error>
where
    T: serde::Deserialize<'de>,
    D: serde::Deserializer<'de>,
{
    use serde::Deserialize;
    Ok(Option::<Vec<T>>::deserialize(deserializer)?.unwrap_or_default())
}

#[derive(serde::Deserialize, Default)]
struct GoogleModelsResponse {
    #[serde(default, deserialize_with = "deserialize_vec_or_null")]
    models: Vec<GoogleModelData>,
    #[serde(default, rename = "nextPageToken")]
    next_page_token: Option<String>,
}

#[derive(serde::Deserialize, Default)]
struct GoogleModelData {
    #[serde(default)]
    name: String,
    #[serde(default, rename = "displayName")]
    display_name: Option<String>,
    #[serde(default)]
    description: Option<String>,
    #[serde(default, rename = "inputTokenLimit")]
    input_token_limit: Option<u64>,
    #[serde(default, rename = "outputTokenLimit")]
    output_token_limit: Option<u64>,
    #[serde(
        default,
        rename = "supportedGenerationMethods",
        deserialize_with = "deserialize_vec_or_null"
    )]
    supported_methods: Vec<String>,
    #[serde(default)]
    thinking: Option<bool>,
}

/// Parses one JSON page from Google's `/v1beta/models` list endpoint into [`ModelSpec`] entries
/// plus an optional non-empty `nextPageToken`.
pub(crate) fn parse_google_models_page(
    json: &str,
) -> anyhow::Result<(Vec<ModelSpec>, Option<String>)> {
    let resp: GoogleModelsResponse = serde_json::from_str(json)?;
    let next_page_token = resp.next_page_token.filter(|tok| !tok.is_empty());
    let mut specs = Vec::new();

    for m in resp.models {
        let bare_id = m.name.trim_start_matches("models/").trim();
        if bare_id.is_empty() {
            continue;
        }

        let has_generate = m.supported_methods.iter().any(|s| s == "generateContent");
        let has_embed = m.supported_methods.iter().any(|s| s == "embedContent");
        if !has_generate && !has_embed {
            continue;
        }

        let id = format!("google-direct/{bare_id}");
        let canonical_slug = format!("google/{bare_id}");

        if has_embed && !has_generate {
            specs.push(ModelSpec {
                id,
                canonical_slug,
                provider: "google".to_string(),
                provider_type: ProviderType::GoogleDirect,
                max_tokens: m.output_token_limit.unwrap_or(0),
                cost_per_1k: 0.00002,
                cost_per_1k_input: 0.00002,
                cost_per_1k_output: 0.0,
                is_free: false,
                strengths: vec![],
                capabilities: ModelCapabilities {
                    supports_json: false,
                    supports_tool_use: false,
                    supports_native_tools: false,
                    max_context: m.input_token_limit.unwrap_or(2_048),
                    ..Default::default()
                },
                supported_parameters: vec!["embedding".to_string()],
                observed_cost_per_1k: None,
                cache_creation_cost_per_1k: 0.0,
                cache_read_cost_per_1k: 0.0,
                supports_prompt_caching: false,
                pricing_source: crate::models::spec::PricingSource::GoogleDirect,
            });
            continue;
        }

        let lower_id = bare_id.to_ascii_lowercase();
        let is_specialty_media = [
            "tts",
            "image",
            "imagen",
            "veo",
            "lyria",
            "audio",
            "robotics",
            "aqa",
            "banana",
            "transcribe",
            "computer-use",
        ]
        .iter()
        .any(|kw| lower_id.contains(kw));

        let (tier, cost_per_1k_input, cost_per_1k_output, cost_per_1k, intelligence_index) =
            if is_specialty_media {
                (
                    crate::models::ModelTier::Light,
                    0.00050,
                    0.00300,
                    0.00175,
                    None,
                )
            } else if lower_id.contains("flash-lite") || lower_id.contains("gemma") {
                (
                    crate::models::ModelTier::Fast,
                    0.00010,
                    0.00040,
                    0.00025,
                    Some(48.0_f32),
                )
            } else if lower_id.contains("pro")
                || lower_id.contains("ultra")
                || lower_id.contains("-4-")
                || lower_id.contains("deep-research")
            {
                (
                    crate::models::ModelTier::Elite,
                    0.00200,
                    0.01200,
                    0.00700,
                    Some(74.0_f32),
                )
            } else {
                (
                    crate::models::ModelTier::Pro,
                    0.00050,
                    0.00300,
                    0.00175,
                    Some(62.0_f32),
                )
            };

        let is_alias_target = lower_id.ends_with("-latest");
        let supports_json = !is_specialty_media;
        let supports_tool_use =
            supports_json && !lower_id.contains("gemma") && !lower_id.contains("deep-research");
        let supports_native_tools = supports_tool_use;
        let supports_vision = supports_json && !lower_id.contains("text-only");
        let supports_reasoning = supports_json
            && (m.thinking.unwrap_or(false)
                || lower_id.contains("pro")
                || lower_id.contains("-4-")
                || lower_id.contains("thinking"));
        let max_context = m.input_token_limit.unwrap_or(131_072);
        let released_at = if is_alias_target || is_specialty_media {
            None
        } else {
            let vt = crate::models::family::version_tuple(bare_id);
            if vt.len() >= 2 && (1..=12).contains(&vt[0]) && (2020..=2100).contains(&vt[1]) {
                Some(1_700_000_000_u64 + u64::from(vt[1]) * 100 + u64::from(vt[0]))
            } else {
                vt.first().copied().filter(|&maj| maj <= 20).map(|maj| {
                    let min = vt.get(1).copied().filter(|&m| m < 100).unwrap_or(0);
                    1_700_000_000_u64 + u64::from(maj) * 10_000_000 + u64::from(min) * 100_000
                })
            }
        };

        let mut supported_parameters = Vec::new();
        if supports_tool_use {
            supported_parameters.push("tools".to_string());
            supported_parameters.push("tool_choice".to_string());
        }
        if supports_json {
            supported_parameters.push("response_format".to_string());
        }
        if supports_reasoning {
            supported_parameters.push("thinking".to_string());
        }

        let desc = m.description.as_deref().or(m.display_name.as_deref());
        let strengths = if is_specialty_media {
            Vec::new()
        } else {
            infer_strengths(bare_id, desc, &supported_parameters)
        };

        specs.push(ModelSpec {
            id,
            canonical_slug,
            provider: "google".to_string(),
            provider_type: ProviderType::GoogleDirect,
            max_tokens: m.output_token_limit.unwrap_or(8_192),
            cost_per_1k,
            cost_per_1k_input,
            cost_per_1k_output,
            is_free: false,
            strengths,
            capabilities: ModelCapabilities {
                tier,
                is_alias_target,
                released_at,
                supports_json,
                supports_tool_use,
                supports_native_tools,
                supports_vision,
                supports_reasoning,
                max_context,
                intelligence_index,
                ..Default::default()
            },
            supported_parameters,
            observed_cost_per_1k: None,
            cache_creation_cost_per_1k: 0.0,
            cache_read_cost_per_1k: 0.0,
            supports_prompt_caching: false,
            pricing_source: crate::models::spec::PricingSource::GoogleDirect,
        });
    }

    Ok((specs, next_page_token))
}

#[async_trait::async_trait]
impl ModelCatalog for GoogleDirectCatalog {
    async fn refresh(&self) -> Result<Vec<ModelSpec>, anyhow::Error> {
        let api_key = vox_secrets::resolve_secret(vox_secrets::SecretId::GeminiApiKey)
            .expose()
            .map(|s| s.to_string())
            .filter(|s| !s.trim().is_empty());
        let Some(key) = api_key else {
            return Ok(vec![]); // Skip if no key
        };

        let mut specs = Vec::new();
        let mut page_token: Option<String> = None;

        for _ in 0..GOOGLE_MODELS_MAX_PAGES {
            let url = match page_token.as_deref() {
                Some(tok) if !tok.is_empty() => format!("{GOOGLE_MODELS_BASE_URL}&pageToken={tok}"),
                _ => GOOGLE_MODELS_BASE_URL.to_string(),
            };
            let res = self
                .client
                .get(&url)
                .header("x-goog-api-key", &key)
                .send()
                .await?;

            if !res.status().is_success() {
                return Err(anyhow::anyhow!(
                    "Google catalog refresh failed: {}",
                    res.status()
                ));
            }

            let body = res.text().await?;
            let (page_specs, next_token) = parse_google_models_page(&body)?;
            specs.extend(page_specs);

            match next_token {
                Some(tok) if !tok.is_empty() => page_token = Some(tok),
                _ => break,
            }
        }

        Ok(specs)
    }
}

// ── LiteLLM pricing oracle ────────────────────────────────────────────────────────────────────

/// Resolved pricing entry from the LiteLLM `model_prices_and_context_window.json` oracle.
///
/// All costs are **per 1 000 tokens** (converted from LiteLLM's per-token representation).
/// Fields are `None` when the upstream JSON does not include them for that model.
#[derive(Debug, Clone, Default)]
pub struct LiteLLMPricingEntry {
    pub cost_per_1k_input: Option<f64>,
    pub cost_per_1k_output: Option<f64>,
    /// Cost to *write* a new prompt-cache prefix (e.g. 1.25× on Anthropic). Per 1k tokens.
    pub cache_creation_cost_per_1k: Option<f64>,
    /// Cost for a prompt-cache *hit* read (e.g. ~0.10× on Anthropic). Per 1k tokens.
    pub cache_read_cost_per_1k: Option<f64>,
    pub supports_prompt_caching: Option<bool>,
    /// Provider string as given by LiteLLM (e.g. `"deepseek"`, `"anthropic"`).
    pub litellm_provider: Option<String>,
}

/// Raw entry from the LiteLLM JSON file (per-token costs; deserialized before conversion).
#[derive(serde::Deserialize)]
struct LiteLLMRawEntry {
    #[serde(default)]
    input_cost_per_token: Option<f64>,
    #[serde(default)]
    output_cost_per_token: Option<f64>,
    #[serde(default)]
    cache_creation_input_token_cost: Option<f64>,
    #[serde(default)]
    cache_read_input_token_cost: Option<f64>,
    #[serde(default)]
    supports_prompt_caching: Option<bool>,
    #[serde(default)]
    litellm_provider: Option<String>,
    /// Absorb all other fields without failing deserialization.
    #[serde(flatten)]
    _rest: serde_json::Map<String, serde_json::Value>,
}

impl LiteLLMRawEntry {
    fn into_pricing_entry(self) -> LiteLLMPricingEntry {
        const K: f64 = 1_000.0;
        LiteLLMPricingEntry {
            cost_per_1k_input: self.input_cost_per_token.map(|v| v * K),
            cost_per_1k_output: self.output_cost_per_token.map(|v| v * K),
            cache_creation_cost_per_1k: self.cache_creation_input_token_cost.map(|v| v * K),
            cache_read_cost_per_1k: self.cache_read_input_token_cost.map(|v| v * K),
            supports_prompt_caching: self.supports_prompt_caching,
            litellm_provider: self.litellm_provider,
        }
    }
}

/// Fetches the LiteLLM `model_prices_and_context_window.json` pricing oracle.
///
/// Returns a map of model-ID → [`LiteLLMPricingEntry`] that callers (registry refresh loop)
/// use to patch `cost_per_1k_input`, `cost_per_1k_output`, cache costs, and
/// `supports_prompt_caching` on existing [`ModelSpec`] entries.
///
/// This catalog does **not** create new model entries; discovery is OpenRouter's responsibility.
pub struct LiteLLMCatalog {
    client: reqwest::Client,
}

const LITELLM_PRICES_URL: &str =
    "https://raw.githubusercontent.com/BerriAI/litellm/main/model_prices_and_context_window.json";

impl LiteLLMCatalog {
    pub fn new() -> Self {
        Self {
            client: vox_http_client::client_builder()
                .timeout(vox_config::timeouts::D_20S)
                .build()
                .unwrap_or_else(|_| vox_http_client::client()),
        }
    }

    /// Fetch the oracle and return a map of model-ID → pricing entry.
    ///
    /// Failures are returned as `Err` so callers can log and fall back gracefully —
    /// the registry keeps whatever pricing it already has.
    pub async fn fetch(
        &self,
    ) -> Result<std::collections::HashMap<String, LiteLLMPricingEntry>, anyhow::Error> {
        let resp = self.client.get(LITELLM_PRICES_URL).send().await?;
        if !resp.status().is_success() {
            return Err(anyhow::anyhow!(
                "LiteLLM pricing fetch failed: HTTP {}",
                resp.status()
            ));
        }

        // The JSON is a flat object: { "model-id": { ...fields... }, ... }
        let raw: std::collections::HashMap<String, LiteLLMRawEntry> = resp.json().await?;
        let entries = raw
            .into_iter()
            .map(|(id, entry)| (id, entry.into_pricing_entry()))
            .collect();

        Ok(entries)
    }
}

impl Default for LiteLLMCatalog {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod mens_catalog_tests {
    use super::*;
    use std::fs;
    use std::path::Path;

    fn touch(path: &Path) {
        fs::write(path, b"").expect("touch file");
    }

    fn run_dir(root: &Path, name: &str) -> std::path::PathBuf {
        let dir = root.join("mens").join("runs").join(name);
        fs::create_dir_all(&dir).expect("create run dir");
        dir
    }

    async fn listed_ids(root: &Path) -> Vec<String> {
        MensCatalog::new(root)
            .refresh()
            .await
            .expect("refresh")
            .into_iter()
            .map(|spec| spec.id)
            .collect()
    }

    #[tokio::test]
    async fn mens_catalog_skips_empty_checkpoint_subdir_run() {
        let temp = tempfile::tempdir().expect("tempdir");
        let run = run_dir(temp.path(), "legacy-checkpoint-run");
        fs::create_dir_all(run.join("checkpoint-1000")).expect("checkpoint subdir");

        let ids = listed_ids(temp.path()).await;
        assert!(ids.is_empty(), "empty checkpoint-* subdir must not list");
    }

    #[tokio::test]
    async fn mens_catalog_lists_checkpoint_subdir_with_artifacts() {
        let temp = tempfile::tempdir().expect("tempdir");
        let run = run_dir(temp.path(), "legacy-checkpoint-run");
        let ckpt = run.join("checkpoint-1000");
        fs::create_dir_all(&ckpt).expect("checkpoint subdir");
        touch(&ckpt.join("tokenizer.json"));
        touch(&ckpt.join("candle_qlora_adapter.safetensors"));
        touch(&ckpt.join("adapter_manifest.json"));

        let ids = listed_ids(temp.path()).await;
        assert_eq!(ids, vec!["mens/legacy-checkpoint-run".to_string()]);
    }

    #[tokio::test]
    async fn mens_catalog_lists_flat_qlora_pack() {
        let temp = tempfile::tempdir().expect("tempdir");
        let run = run_dir(temp.path(), "qwen35-08b-metal-e2e");
        touch(&run.join("tokenizer.json"));
        touch(&run.join("candle_qlora_adapter.safetensors"));
        touch(&run.join("adapter_manifest.json"));
        touch(&run.join("checkpoint_epoch_1.safetensors"));

        let ids = listed_ids(temp.path()).await;
        assert_eq!(ids, vec!["mens/qwen35-08b-metal-e2e".to_string()]);
    }

    #[tokio::test]
    async fn mens_catalog_skips_empty_run_dir() {
        let temp = tempfile::tempdir().expect("tempdir");
        run_dir(temp.path(), "junk-empty");

        let ids = listed_ids(temp.path()).await;
        assert!(ids.is_empty());
    }

    #[test]
    fn mens_run_dir_is_listable_rejects_adapter_manifest_only_with_tokenizer() {
        let temp = tempfile::tempdir().expect("tempdir");
        let run = temp.path().join("run");
        fs::create_dir_all(&run).expect("run dir");
        touch(&run.join("tokenizer.json"));
        touch(&run.join("adapter_manifest.json"));

        assert!(
            !mens_run_dir_is_listable(&run).expect("listable"),
            "manifest without candle_qlora_adapter.safetensors is not serveable"
        );
    }

    #[test]
    fn mens_run_dir_is_listable_rejects_empty_checkpoint_subdir() {
        let temp = tempfile::tempdir().expect("tempdir");
        let run = temp.path().join("run");
        fs::create_dir_all(run.join("checkpoint-1000")).expect("checkpoint subdir");

        assert!(
            !mens_run_dir_is_listable(&run).expect("listable"),
            "checkpoint-* without serveable artifacts must not list"
        );
    }

    #[test]
    fn alias_targets_are_flagged() {
        let json = r#"{"data":[
          {"id":"~acme/widget-latest","created":1780000000,"pricing":{"prompt":"0.000001","completion":"0.000002"},
           "context_length":1000,"alias_target":{"name":"Widget","slug":"acme/widget-4.8"}},
          {"id":"acme/widget-4.8","created":1700000000,"pricing":{"prompt":"0.000001","completion":"0.000002"},"context_length":1000},
          {"id":"acme/widget-5.5","created":1760000000,"pricing":{"prompt":"0.000001","completion":"0.000002"},"context_length":1000}
        ]}"#;
        let specs = specs_from_openrouter_json_at(json, "2026-09-29").expect("parse");
        let flag = |id: &str| {
            specs
                .iter()
                .find(|s| s.id == id)
                .unwrap()
                .capabilities
                .is_alias_target
        };
        assert!(flag("acme/widget-4.8"));
        assert!(!flag("acme/widget-5.5"));
        assert_eq!(specs.len(), 2, "the alias entry itself is still skipped");
    }

    #[test]
    fn parse_google_models_page_handles_sparse_entries_tiers_and_embeddings() {
        let payload = r#"{
          "models": [
            {
              "name": "models/genie-4"
            },
            {
              "name": "models/lyria-realtime-exp",
              "displayName": "Lyria Realtime",
              "supportedGenerationMethods": ["bidiGenerateMusic"]
            },
            {
              "name": "models/gemini-2.5-flash-lite",
              "displayName": "Flash Lite",
              "inputTokenLimit": 1048576,
              "outputTokenLimit": 65536,
              "supportedGenerationMethods": ["generateContent", "countTokens"]
            },
            {
              "name": "models/gemini-2.5-flash-latest",
              "description": "Fast multimodal model",
              "supportedGenerationMethods": ["generateContent"]
            },
            {
              "name": "models/gemini-2.5-pro",
              "inputTokenLimit": 2097152,
              "outputTokenLimit": 65536,
              "supportedGenerationMethods": ["generateContent"],
              "thinking": true
            },
            {
              "name": "models/gemini-4-preview",
              "supportedGenerationMethods": ["generateContent"]
            },
            {
              "name": "models/gemma-3-27b-it",
              "supportedGenerationMethods": ["generateContent"]
            },
            {
              "name": "models/gemini-2.5-flash-preview-tts",
              "supportedGenerationMethods": ["generateContent"]
            },
            {
              "name": "models/gemini-embedding-001",
              "inputTokenLimit": 2048,
              "supportedGenerationMethods": ["embedContent"]
            }
          ],
          "nextPageToken": "tok-page-2"
        }"#;

        let (specs, next_tok) = parse_google_models_page(payload).expect("parse google page");
        assert_eq!(next_tok.as_deref(), Some("tok-page-2"));
        // genie-4 (missing methods) and lyria-realtime-exp (bidiGenerateMusic only) are filtered out.
        assert_eq!(specs.len(), 7);

        let by_id = |id: &str| specs.iter().find(|s| s.id == id).expect(id);

        let lite = by_id("google-direct/gemini-2.5-flash-lite");
        assert_eq!(lite.canonical_slug, "google/gemini-2.5-flash-lite");
        assert_eq!(lite.provider, "google");
        assert_eq!(lite.provider_type, ProviderType::GoogleDirect);
        assert_eq!(
            lite.pricing_source,
            crate::models::spec::PricingSource::GoogleDirect
        );
        assert!(!lite.is_free);
        assert_eq!(lite.capabilities.tier, crate::models::ModelTier::Fast);
        assert!((lite.cost_per_1k_input - 0.00010).abs() < 1e-9);
        assert!((lite.cost_per_1k_output - 0.00040).abs() < 1e-9);
        assert!((lite.cost_per_1k - 0.00025).abs() < 1e-9);
        assert_eq!(lite.capabilities.intelligence_index, Some(48.0));
        assert_eq!(lite.capabilities.max_context, 1_048_576);
        assert!(lite.capabilities.supports_tool_use);
        assert!(lite.capabilities.supports_json);
        assert!(!lite.capabilities.is_alias_target);

        let flash = by_id("google-direct/gemini-2.5-flash-latest");
        assert_eq!(flash.capabilities.tier, crate::models::ModelTier::Pro);
        assert!((flash.cost_per_1k_input - 0.00050).abs() < 1e-9);
        assert!((flash.cost_per_1k_output - 0.00300).abs() < 1e-9);
        assert!((flash.cost_per_1k - 0.00175).abs() < 1e-9);
        assert_eq!(flash.capabilities.intelligence_index, Some(62.0));
        assert_eq!(flash.capabilities.max_context, 131_072);
        assert!(flash.capabilities.is_alias_target);
        assert!(flash.capabilities.supports_vision);
        assert!(!flash.capabilities.supports_reasoning);

        let pro = by_id("google-direct/gemini-2.5-pro");
        assert_eq!(pro.capabilities.tier, crate::models::ModelTier::Elite);
        assert!((pro.cost_per_1k_input - 0.00200).abs() < 1e-9);
        assert!((pro.cost_per_1k_output - 0.01200).abs() < 1e-9);
        assert!((pro.cost_per_1k - 0.00700).abs() < 1e-9);
        assert_eq!(pro.capabilities.intelligence_index, Some(74.0));
        assert!(pro.capabilities.supports_reasoning);

        let gen4 = by_id("google-direct/gemini-4-preview");
        assert_eq!(gen4.capabilities.tier, crate::models::ModelTier::Elite);
        assert_eq!(gen4.capabilities.intelligence_index, Some(74.0));
        assert!(gen4.capabilities.supports_reasoning);

        let gemma = by_id("google-direct/gemma-3-27b-it");
        assert_eq!(gemma.capabilities.tier, crate::models::ModelTier::Fast);
        assert!(gemma.capabilities.supports_json);
        assert!(!gemma.capabilities.supports_tool_use);
        assert!(!gemma.capabilities.supports_native_tools);

        let tts = by_id("google-direct/gemini-2.5-flash-preview-tts");
        assert!(!tts.capabilities.supports_json);
        assert!(!tts.capabilities.supports_tool_use);
        assert!(!tts.capabilities.supports_vision);
        assert!(tts.strengths.is_empty());
        assert_eq!(tts.capabilities.intelligence_index, None);
        assert_eq!(tts.capabilities.released_at, None);
        assert!(
            gen4.capabilities.released_at.unwrap() > pro.capabilities.released_at.unwrap(),
            "newer major generation must receive higher structural released_at"
        );
        assert_eq!(flash.capabilities.released_at, None);

        let embed = by_id("google-direct/gemini-embedding-001");
        assert!(!embed.is_free);
        assert!((embed.cost_per_1k_input - 0.00002).abs() < 1e-9);
        assert!((embed.cost_per_1k_output - 0.0).abs() < 1e-9);
        assert!((embed.cost_per_1k - 0.00002).abs() < 1e-9);
        assert_eq!(embed.supported_parameters, vec!["embedding".to_string()]);
        assert!(embed.strengths.is_empty());
        assert!(!embed.capabilities.supports_tool_use);
        assert!(!embed.capabilities.supports_native_tools);
        assert!(!embed.capabilities.supports_json);
    }

    #[tokio::test]
    async fn mens_catalog_calibrates_param_count_b_and_gate_intelligence_index() {
        let temp = tempfile::tempdir().expect("tempdir");

        // 0.8b from run directory name without scorecard or passing gates -> intelligence_index: None
        let run_08 = run_dir(temp.path(), "qwen35-0.8b-qlora");
        touch(&run_08.join("tokenizer.json"));
        touch(&run_08.join("candle_qlora_adapter.safetensors"));
        touch(&run_08.join("adapter_manifest.json"));
        touch(&run_08.join("checkpoint_epoch_1.safetensors"));
        fs::write(
            run_08.join("spoke_gates.json"),
            r#"{"overall_pass": false}"#,
        )
        .unwrap();
        fs::write(
            run_08.join("benchmark_passatk.json"),
            r#"{"pass_at_1": 0.42}"#,
        )
        .unwrap();

        // 4b from adapter_card.json with passing spoke_gates.json + benchmark_passatk.json
        let run_4 = run_dir(temp.path(), "spoke-rust-run");
        touch(&run_4.join("tokenizer.json"));
        touch(&run_4.join("candle_qlora_adapter.safetensors"));
        touch(&run_4.join("adapter_manifest.json"));
        touch(&run_4.join("checkpoint_epoch_1.safetensors"));
        fs::write(
            run_4.join("adapter_card.json"),
            r#"{"base_hf_id":"Qwen/Qwen3.5-4B@40c069824f4251a91eefaf281ebe4c544efd3e18"}"#,
        )
        .unwrap();
        fs::write(run_4.join("spoke_gates.json"), r#"{"overall_pass": true}"#).unwrap();
        fs::write(
            run_4.join("benchmark_passatk.json"),
            r#"{"pass_at_1": 0.64}"#,
        )
        .unwrap();

        // 27b from run directory name, unbenchmarked -> intelligence_index: None, param_count_b: 27.0
        let run_27 = run_dir(temp.path(), "mens-qwen35-27b-e2e");
        touch(&run_27.join("tokenizer.json"));
        touch(&run_27.join("candle_qlora_adapter.safetensors"));
        touch(&run_27.join("adapter_manifest.json"));
        touch(&run_27.join("checkpoint_epoch_1.safetensors"));

        let specs = MensCatalog::new(temp.path())
            .refresh()
            .await
            .expect("refresh");
        let by_id = |id: &str| specs.iter().find(|s| s.id == id).expect(id);

        let s08 = by_id("mens/qwen35-0.8b-qlora");
        assert_eq!(s08.capabilities.param_count_b, Some(0.8));
        assert_eq!(s08.capabilities.intelligence_index, None);

        let s4 = by_id("mens/spoke-rust-run");
        assert_eq!(s4.capabilities.param_count_b, Some(4.0));
        assert_eq!(s4.capabilities.intelligence_index, Some(64.0));

        let s27 = by_id("mens/mens-qwen35-27b-e2e");
        assert_eq!(s27.capabilities.param_count_b, Some(27.0));
        assert_eq!(s27.capabilities.intelligence_index, None);
        assert!(
            s27.capabilities.param_count_b.unwrap() > s4.capabilities.param_count_b.unwrap()
                && s4.capabilities.param_count_b.unwrap() > s08.capabilities.param_count_b.unwrap()
        );
    }
}
