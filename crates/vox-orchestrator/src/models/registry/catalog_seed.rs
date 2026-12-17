use super::*;

impl ModelRegistry {
    #[cfg_attr(test, allow(dead_code))]
    pub(super) fn maybe_refresh_catalogs(&mut self) {
        let now_secs = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_secs();

        let min_refresh = Self::min_refresh_interval().as_secs();
        let jitter = Self::jitter_ms();

        let cache_file_check = vox_config::paths::dot_vox_user_dir()
            .join("cache")
            .join("model-catalog.v1.json");
        if let Ok(meta) = std::fs::metadata(&cache_file_check)
            && let Ok(modified) = meta.modified()
            && let Ok(modified_epoch) = modified.duration_since(UNIX_EPOCH)
            && now_secs.saturating_sub(modified_epoch.as_secs()) < min_refresh
        {
            tracing::debug!(
                target: "vox.orchestrator.models",
                "catalog refresh skipped (cache file within min refresh interval)"
            );
            return;
        }

        enum RefreshFail {
            Runtime(String),
            Fetch(String),
        }

        let joined = std::thread::spawn(move || -> Result<Option<Vec<ModelSpec>>, RefreshFail> {
            let rt = tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
                .map_err(|e| RefreshFail::Runtime(e.to_string()))?;
            rt.block_on(async {
                // drift-allow(timeout-literal): non-blocking 250ms DB lock probe when daemon/trainer holds vox.db
                if let Ok(Ok(db)) = tokio::time::timeout(
                    Duration::from_millis(250),
                    vox_db::VoxDb::open_default(),
                )
                .await
                {
                    if let Ok(Some(last_str)) = db
                        .get_user_preference("global", MODEL_CATALOG_LAST_REFRESH_KEY)
                        .await
                        && let Ok(last_secs) = last_str.parse::<u64>()
                        && now_secs.saturating_sub(last_secs) < min_refresh
                    {
                        return Ok::<_, anyhow::Error>(None);
                    }
                    drop(db);
                }

                if jitter > 0 {
                    let offset = now_secs % (jitter + 1);
                    tokio::time::sleep(Duration::from_millis(offset)).await;
                }

                let mut models = OpenRouterCatalog::new().refresh().await.unwrap_or_default();
                // Mark all OpenRouter-sourced models with the correct pricing source.
                for m in &mut models {
                    if m.pricing_source == crate::models::spec::PricingSource::Bootstrap {
                        m.pricing_source = crate::models::spec::PricingSource::OpenRouter;
                    }
                }
                let repo_root = vox_repository::find_project_manifest_root(&std::env::current_dir().unwrap_or_default()).unwrap_or_else(|| std::env::current_dir().unwrap_or_default());
                if let Ok(mens_models) = crate::catalog::MensCatalog::new(&repo_root).refresh().await {
                    models.extend(mens_models);
                }
                crate::catalog_classifier::classify_models(&mut models).await;

                // Fetch LiteLLM pricing oracle to supplement cache costs and Anthropic pricing.
                let litellm_entries = crate::catalog::LiteLLMCatalog::new().fetch().await
                    .unwrap_or_default();

                // Fetch AnthropicDirect catalog (key-gated; silently skipped when no key is
                // present) so background refresh stays in parity with run_foreground_refresh().
                // no Anthropic key is expected in many environments
                if let Ok(mut anthropic_models) =
                    crate::catalog::AnthropicDirectCatalog::new().refresh().await
                {
                    for m in &mut anthropic_models {
                        if m.pricing_source == crate::models::spec::PricingSource::Bootstrap {
                            m.pricing_source =
                                crate::models::spec::PricingSource::AnthropicDirect;
                        }
                    }
                    for m in anthropic_models {
                        if !models.iter().any(|existing| existing.id == m.id) {
                            models.push(m);
                        }
                    }
                }

                if let Ok(mut google_models) =
                    crate::catalog::GoogleDirectCatalog::new().refresh().await
                {
                    for m in &mut google_models {
                        if m.pricing_source == crate::models::spec::PricingSource::Bootstrap {
                            m.pricing_source =
                                crate::models::spec::PricingSource::GoogleDirect;
                        }
                    }
                    for m in google_models {
                        if !models.iter().any(|existing| existing.id == m.id) {
                            models.push(m);
                        }
                    }
                }

                // drift-allow(timeout-literal): non-blocking 250ms DB lock probe when daemon/trainer holds vox.db
                let db_opt = tokio::time::timeout(
                    Duration::from_millis(250),
                    vox_db::VoxDb::open_default(),
                )
                .await
                .ok()
                .and_then(Result::ok);

                #[cfg(feature = "populi-transport")]
                {
                    // Task 3.2: trusted, probed peers replace the asserted HTTP
                    // directory. A peer that is off is absent, so it cannot be
                    // routed work.
                    for peer in crate::models::mesh_directory::trusted_peers().await {

                                // Sybil/Reliability check: query peer reputation from db
                                let peer_key = peer.endpoint_id.to_string();
                                if let Some(ref db) = db_opt
                                    && let Ok(Some((success, fail, timeout, invalid))) = db.get_peer_reputation(&peer_key).await
                                {
                                    let total_bad = fail + timeout + invalid;
                                    // Blacklist condition: more than 3 failures, and bad events exceed successful tasks.
                                    if total_bad > 3 && total_bad > success {
                                        tracing::warn!(target: "vox.orchestrator.models", peer=%peer_key, success, total_bad, "mesh peer blacklisted due to poor reputation");
                                        continue;
                                    }
                                }

                                for kind in peer.task_kinds {
                                let kind_str = serde_json::to_value(&kind).unwrap().as_str().unwrap().to_string();
                                    models.push(ModelSpec {
                                        id: format!("mesh/{}/{}", peer_key, kind_str),
                                        canonical_slug: format!("mesh/{}/{}", peer_key, kind_str),
                                        provider: "mens".to_string(),
                                        provider_type: ProviderType::PopuliMesh,
                                        max_tokens: 128_000,
                                        cost_per_1k: 0.0,
                                        cost_per_1k_input: 0.0,
                                        cost_per_1k_output: 0.0,
                                        is_free: true,
                                        strengths: vec![
                                            kind_str.parse::<crate::models::StrengthTag>().unwrap_or(crate::models::StrengthTag::Unknown),
                                            crate::models::StrengthTag::Generalist,
                                        ],
                                        capabilities: crate::models::spec::ModelCapabilities {
                                            tier: crate::models::ModelTier::Local,
                                            writes_vox: true,
                                            ..Default::default()
                                        },
                                        supported_parameters: vec![],
                                        observed_cost_per_1k: None,
                                        cache_creation_cost_per_1k: 0.0,
                                        cache_read_cost_per_1k: 0.0,
                                        supports_prompt_caching: false,
                                        pricing_source: super::spec::PricingSource::Bootstrap,
                                    });
                                }
                    }
                }

                if let Some(db) = db_opt {
                    let _ = db
                        .set_user_preference(
                            "global",
                            MODEL_CATALOG_LAST_REFRESH_KEY,
                            &now_secs.to_string(),
                        )
                        .await;
                }

                // Apply LiteLLM pricing patches (when available) and unconditionally run
                // offline cross-catalog peer enrichment before saving `model-catalog.v1.json`.
                let mut tmp = ModelRegistry {
                    models: models.into_iter().map(|m| (m.id.clone(), m)).collect(),
                    reference: super::reference::RoutingReference::FALLBACK,
                    ..Default::default()
                };
                if !litellm_entries.is_empty() {
                    tmp.apply_litellm_pricing(&litellm_entries);
                    tracing::debug!(
                        target: "vox.orchestrator.models",
                        litellm_entries = litellm_entries.len(),
                        "applied litellm pricing patches"
                    );
                }
                tmp.enrich_direct_specs_from_cached_peers();
                models = tmp.list_models();
                models.sort_by(|a, b| a.id.cmp(&b.id));

                if let Ok(json) = serde_json::to_string(&models) {
                    let cache_file = vox_config::paths::dot_vox_user_dir()
                        .join("cache")
                        .join("model-catalog.v1.json");
                    let _ = super::super::tombstone::atomic_write_bytes(
                        &cache_file,
                        json.as_bytes(),
                    );
                }

                Ok(Some(models))
            })
            .map_err(|e| RefreshFail::Fetch(e.to_string()))
        })
        .join();

        let models_opt = match joined {
            Ok(Ok(m)) => m,
            Ok(Err(RefreshFail::Runtime(msg))) => {
                tracing::warn!(target: "vox.orchestrator.models", error = %msg, "openrouter catalog runtime init failed");
                return;
            }
            Ok(Err(RefreshFail::Fetch(msg))) => {
                tracing::warn!(target: "vox.orchestrator.models", error = %msg, "openrouter model catalog refresh failed");
                return;
            }
            Err(_) => {
                tracing::warn!(target: "vox.orchestrator.models", "openrouter catalog refresh panicked");
                return;
            }
        };

        if let Some(models) = models_opt {
            let count = models.len();
            for m in models {
                self.register(m);
            }
            self.enrich_direct_specs_from_cached_peers();
            tracing::info!(target: "vox.orchestrator.models", count, "catalog refresh merged into model registry");
        } else {
            tracing::debug!(target: "vox.orchestrator.models", "catalog refresh skipped (within min refresh interval)");
        }
    }

    /// Create a registry loaded only from the on-disk cache and local config — **no network call**.
    ///
    /// Suitable for fast CLI commands (e.g. `vox model pricing show`) that need current pricing
    /// without triggering an OpenRouter/LiteLLM refresh.
    pub fn from_cache() -> Self {
        let mut registry = Self {
            reference: super::reference::RoutingReference::FALLBACK,
            ..Default::default()
        };

        if let Some(mut config_path) = vox_db::paths::config_dir() {
            config_path.push("models.toml");
            if config_path.exists() {
                if let Ok(contents) = vox_bounded_fs::read_utf8_path_capped(&config_path) {
                    let cfg: super::spec::ModelConfig = toml::from_str(&contents)
                        .unwrap_or_else(|_| super::spec::ModelConfig::default());
                    registry.premium_alias = if cfg.premium_alias.is_empty() {
                        vox_config::load_model_routing_config().premium_alias
                    } else {
                        cfg.premium_alias.clone()
                    };
                    for model in cfg.models {
                        registry.register(model);
                    }
                }
            }
        }

        if registry.models.is_empty() {
            // Seed from bootstrap so the registry is never empty.
            for model in super::spec::ModelConfig::default().models {
                registry.register(model);
            }
            registry.premium_alias = vox_config::load_model_routing_config().premium_alias;
        }

        let cache_dir = vox_config::paths::dot_vox_user_dir().join("cache");
        let cache_file = cache_dir.join("model-catalog.v1.json");
        if let Ok(contents) = std::fs::read_to_string(&cache_file) {
            if let Ok(cached_models) =
                serde_json::from_str::<Vec<super::spec::ModelSpec>>(&contents)
            {
                for m in cached_models {
                    registry.register(m);
                }
            }
        }

        registry.enrich_direct_specs_from_cached_peers();
        registry.apply_routing_reference();
        let now_unix = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_secs();
        let ledger = super::super::tombstone::ModelTombstoneLedgerV1::load_from_cache_path(
            &super::super::tombstone::ModelTombstoneLedgerV1::default_cache_path(),
        );
        registry.apply_tombstone_ledger(&ledger, now_unix);
        let cap_overrides =
            super::super::capability_override::ModelCapabilityOverrideLedgerV1::load_from_cache_path(
                &super::super::capability_override::ModelCapabilityOverrideLedgerV1::default_cache_path(),
            );
        registry.apply_capability_override_ledger(&cap_overrides, now_unix);
        registry.hydrate_cached_scoring_overlays_from_dir(&cache_dir);
        if let Some(bundle) = super::intelligence_bundle::load_cached_bundle_if_valid(None) {
            registry.apply_community_intelligence_bundle(&bundle);
        }
        registry
    }

    /// Create a new model registry, loading from the configuration file or falling back to defaults.
    pub fn new() -> Self {
        let mut registry = Self {
            reference: super::reference::RoutingReference::FALLBACK,
            ..Default::default()
        };

        // In test mode, keep tests hermetic on ModelConfig::default().
        // In production, try to load from models.toml in the config directory.
        #[cfg(not(test))]
        let model_config = if let Some(mut config_path) = vox_db::paths::config_dir() {
            config_path.push("models.toml");
            if config_path.exists() {
                if let Ok(contents) = vox_bounded_fs::read_utf8_path_capped(&config_path) {
                    toml::from_str(&contents).unwrap_or_else(|_| ModelConfig::default())
                } else {
                    ModelConfig::default()
                }
            } else {
                let default_config = ModelConfig::default();
                // Create config dir if needed and write default file
                if let Some(parent) = config_path.parent() {
                    let _ = std::fs::create_dir_all(parent);
                    if let Ok(toml_str) = toml::to_string_pretty(&default_config) {
                        let _ = std::fs::write(&config_path, toml_str);
                    }
                }
                default_config
            }
        } else {
            ModelConfig::default()
        };

        #[cfg(test)]
        let model_config = ModelConfig::default();

        registry.premium_alias = if model_config.premium_alias.is_empty() {
            vox_config::load_model_routing_config().premium_alias
        } else {
            model_config.premium_alias.clone()
        };

        for model in model_config.models {
            registry.register(model);
        }

        #[cfg(not(test))]
        {
            let cache_file = vox_config::paths::dot_vox_user_dir()
                .join("cache")
                .join("model-catalog.v1.json");
            if let Ok(contents) = std::fs::read_to_string(&cache_file) {
                if let Ok(cached_models) = serde_json::from_str::<Vec<ModelSpec>>(&contents) {
                    for m in cached_models {
                        registry.register(m);
                    }
                }
            }
        }

        // Live catalog merge hits the network and shifts `best_for` rankings; keep unit tests on the
        // static TOML/default model list unless integration coverage opts in elsewhere.
        #[cfg(not(test))]
        registry.maybe_refresh_catalogs();

        // Test builds stay on the fixed constants (hermetic, like `maybe_refresh_catalogs`).
        #[cfg(not(test))]
        {
            registry.enrich_direct_specs_from_cached_peers();
            registry.apply_routing_reference();
            let now_unix = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap_or_default()
                .as_secs();
            let ledger = super::super::tombstone::ModelTombstoneLedgerV1::load_from_cache_path(
                &super::super::tombstone::ModelTombstoneLedgerV1::default_cache_path(),
            );
            registry.apply_tombstone_ledger(&ledger, now_unix);
            let cap_overrides =
                super::super::capability_override::ModelCapabilityOverrideLedgerV1::load_from_cache_path(
                    &super::super::capability_override::ModelCapabilityOverrideLedgerV1::default_cache_path(),
                );
            registry.apply_capability_override_ledger(&cap_overrides, now_unix);
            let cache_dir = vox_config::paths::dot_vox_user_dir().join("cache");
            registry.hydrate_cached_scoring_overlays_from_dir(&cache_dir);
            if let Some(bundle) = super::intelligence_bundle::load_cached_bundle_if_valid(None) {
                registry.apply_community_intelligence_bundle(&bundle);
            }
        }
        registry
    }

    /// Apply unexpired 24h capability overrides from [`ModelCapabilityOverrideLedgerV1`] (`INTEL-02`).
    pub fn apply_capability_override_ledger(
        &mut self,
        ledger: &super::super::capability_override::ModelCapabilityOverrideLedgerV1,
        now_unix: u64,
    ) -> usize {
        let mut modified = 0usize;
        for spec in self.models.values_mut() {
            if ledger.apply_to_spec(spec, now_unix) {
                modified += 1;
            }
        }
        modified
    }

    /// 100% offline cross-catalog enrichment (`INTEL-01a`): for `GoogleDirect` / `Anthropic`
    /// direct catalog entries, adopt higher `max_context` (when direct fell back to default),
    /// missing `intelligence_index`, and live non-zero `cost_per_1k_input`/`cost_per_1k_output`
    /// (when `pricing_source` was tier-estimated/unpriced) from already-loaded cached peers
    /// sharing the normalized `google/<bare>` or `anthropic/<bare>` slug.
    pub fn enrich_direct_specs_from_cached_peers(&mut self) -> usize {
        fn normalize_vendor_slug(raw: &str, default_vendor: Option<&str>) -> Option<String> {
            let lower = raw.trim().to_ascii_lowercase();
            if lower.is_empty() || lower.ends_with(":free") {
                return None;
            }
            let without_models = lower.strip_prefix("models/").unwrap_or(&lower);
            if let Some(bare) = without_models
                .strip_prefix("google-direct/")
                .or_else(|| without_models.strip_prefix("google/"))
            {
                return (!bare.is_empty()).then(|| format!("google/{bare}"));
            }
            if let Some(bare) = without_models
                .strip_prefix("anthropic-direct/")
                .or_else(|| without_models.strip_prefix("anthropic/"))
            {
                return (!bare.is_empty()).then(|| format!("anthropic/{bare}"));
            }
            default_vendor.map(|vendor| format!("{vendor}/{without_models}"))
        }

        #[derive(Clone)]
        struct PeerSnapshot {
            id: String,
            max_context: u64,
            intelligence_index: Option<f32>,
            cost_per_1k: f64,
            cost_per_1k_input: f64,
            cost_per_1k_output: f64,
            cache_creation_cost_per_1k: f64,
            cache_read_cost_per_1k: f64,
            supports_prompt_caching: bool,
            pricing_source: PricingSource,
            is_free: bool,
        }

        fn peer_pricing_rank(src: &PricingSource) -> u8 {
            match src {
                PricingSource::Telemetry => 6,
                PricingSource::UserConfig => 5,
                PricingSource::OpenRouter => 4,
                PricingSource::LiteLLM => 3,
                PricingSource::GoogleDirect | PricingSource::AnthropicDirect => 2,
                PricingSource::Bootstrap => 1,
                PricingSource::Unknown => 0,
            }
        }

        fn peer_is_better(candidate: &PeerSnapshot, incumbent: &PeerSnapshot) -> bool {
            let cand_priced = candidate.cost_per_1k > 0.0
                || candidate.cost_per_1k_input > 0.0
                || candidate.cost_per_1k_output > 0.0;
            let inc_priced = incumbent.cost_per_1k > 0.0
                || incumbent.cost_per_1k_input > 0.0
                || incumbent.cost_per_1k_output > 0.0;
            peer_pricing_rank(&candidate.pricing_source)
                .cmp(&peer_pricing_rank(&incumbent.pricing_source))
                .then_with(|| (candidate.cost_per_1k > 0.0).cmp(&(incumbent.cost_per_1k > 0.0)))
                .then_with(|| cand_priced.cmp(&inc_priced))
                .then_with(|| incumbent.id.cmp(&candidate.id))
                .is_gt()
        }

        let mut peer_by_slug: HashMap<String, PeerSnapshot> = HashMap::new();
        for spec in self.models.values() {
            if matches!(
                spec.provider_type,
                ProviderType::GoogleDirect | ProviderType::Anthropic
            ) || spec.is_free
            {
                continue;
            }
            let snap = PeerSnapshot {
                id: spec.id.clone(),
                max_context: spec.capabilities.max_context,
                intelligence_index: spec.capabilities.intelligence_index,
                cost_per_1k: spec.cost_per_1k,
                cost_per_1k_input: spec.cost_per_1k_input,
                cost_per_1k_output: spec.cost_per_1k_output,
                cache_creation_cost_per_1k: spec.cache_creation_cost_per_1k,
                cache_read_cost_per_1k: spec.cache_read_cost_per_1k,
                supports_prompt_caching: spec.supports_prompt_caching,
                pricing_source: spec.pricing_source.clone(),
                is_free: spec.is_free,
            };
            for candidate in [&spec.canonical_slug, &spec.id] {
                if let Some(key) = normalize_vendor_slug(candidate, None) {
                    match peer_by_slug.get_mut(&key) {
                        Some(existing) => {
                            if peer_is_better(&snap, existing) {
                                *existing = snap.clone();
                            }
                        }
                        None => {
                            peer_by_slug.insert(key, snap.clone());
                        }
                    }
                }
            }
        }

        if peer_by_slug.is_empty() {
            return 0;
        }

        let mut enriched = 0usize;
        for spec in self.models.values_mut() {
            let default_vendor = match spec.provider_type {
                ProviderType::GoogleDirect => Some("google"),
                ProviderType::Anthropic => Some("anthropic"),
                _ => None,
            };
            let Some(vendor) = default_vendor else {
                continue;
            };
            if spec.supported_parameters.iter().any(|p| p == "embedding") {
                continue;
            }

            let peer = normalize_vendor_slug(&spec.canonical_slug, Some(vendor))
                .and_then(|k| peer_by_slug.get(&k))
                .or_else(|| {
                    normalize_vendor_slug(&spec.id, Some(vendor)).and_then(|k| peer_by_slug.get(&k))
                });
            let Some(peer) = peer else {
                continue;
            };

            let mut changed = false;

            let fell_back_to_default_ctx = match spec.provider_type {
                ProviderType::GoogleDirect => {
                    matches!(spec.capabilities.max_context, 0 | 8_192 | 131_072)
                }
                ProviderType::Anthropic => {
                    matches!(spec.capabilities.max_context, 0 | 200_000)
                }
                _ => false,
            };
            if fell_back_to_default_ctx && peer.max_context > spec.capabilities.max_context {
                spec.capabilities.max_context = peer.max_context;
                changed = true;
            }

            if spec.capabilities.intelligence_index.is_none() && peer.intelligence_index.is_some() {
                spec.capabilities.intelligence_index = peer.intelligence_index;
                changed = true;
            }

            let tier_estimated_pricing = matches!(
                spec.pricing_source,
                PricingSource::GoogleDirect
                    | PricingSource::AnthropicDirect
                    | PricingSource::Bootstrap
                    | PricingSource::Unknown
            );
            let peer_has_live_pricing = !peer.is_free
                && matches!(
                    peer.pricing_source,
                    PricingSource::OpenRouter | PricingSource::LiteLLM | PricingSource::Telemetry
                )
                && (peer.cost_per_1k_input > 0.0 || peer.cost_per_1k_output > 0.0);

            if tier_estimated_pricing && peer_has_live_pricing {
                if peer.cost_per_1k_input > 0.0 {
                    spec.cost_per_1k_input = peer.cost_per_1k_input;
                }
                if peer.cost_per_1k_output > 0.0 {
                    spec.cost_per_1k_output = peer.cost_per_1k_output;
                    spec.cost_per_1k = if peer.cost_per_1k > 0.0 {
                        peer.cost_per_1k
                    } else {
                        peer.cost_per_1k_output
                    };
                } else if peer.cost_per_1k > 0.0 && spec.cost_per_1k == 0.0 {
                    spec.cost_per_1k = peer.cost_per_1k;
                }
                spec.is_free = spec.cost_per_1k == 0.0
                    && spec.cost_per_1k_input == 0.0
                    && spec.cost_per_1k_output == 0.0;
                if peer.supports_prompt_caching && !spec.supports_prompt_caching {
                    spec.supports_prompt_caching = true;
                }
                if spec.cache_creation_cost_per_1k == 0.0 && peer.cache_creation_cost_per_1k > 0.0 {
                    spec.cache_creation_cost_per_1k = peer.cache_creation_cost_per_1k;
                }
                if spec.cache_read_cost_per_1k == 0.0 && peer.cache_read_cost_per_1k > 0.0 {
                    spec.cache_read_cost_per_1k = peer.cache_read_cost_per_1k;
                }
                spec.pricing_source = match spec.provider_type {
                    ProviderType::GoogleDirect => PricingSource::GoogleDirect,
                    ProviderType::Anthropic => PricingSource::AnthropicDirect,
                    _ => peer.pricing_source.clone(),
                };
                changed = true;
            }

            if changed {
                enriched += 1;
            }
        }

        enriched
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn new_seeds_a_well_formed_non_empty_registry() {
        let reg = ModelRegistry::new();
        let models = reg.list_models();
        assert!(!models.is_empty());
        let mut ids = std::collections::HashSet::new();
        for m in &models {
            assert!(!m.id.is_empty(), "model id must not be empty");
            assert!(ids.insert(m.id.clone()), "duplicate model id {}", m.id);
            assert!(m.max_tokens > 0, "{} has zero max_tokens", m.id);
            assert!(m.cost_per_1k >= 0.0, "{} has negative cost", m.id);
        }
    }

    #[test]
    fn new_seeds_zero_phantom_mens_local_candidates() {
        let reg = ModelRegistry::new();
        assert!(reg.get("vox-mens-8b-v0.6").is_none());
        assert!(
            !reg.list_models()
                .iter()
                .any(|m| m.id.contains("qwen3_27b_metal_check")),
            "no phantom qwen3_27b_metal_check entries may be seeded"
        );
    }

    #[test]
    fn hydrate_cached_scoring_overlays_loads_task_scores_and_external_benchmark_priors() {
        let tmp = tempfile::tempdir().expect("tempdir");
        let overlay_json = r#"{
          "schema_version": 1,
          "scoreboard_rows": [
            {
              "model_id": "acme/cached-coder",
              "task_category": "codegen",
              "strength_tag": "codegen",
              "window_days": 7,
              "n_calls": 20,
              "success_rate": 0.95,
              "p50_latency_ms": 180,
              "p99_latency_ms": null,
              "cost_per_success_usd": 0.002,
              "quality_score": 0.9,
              "updated_at_ms": 1760000000000,
              "success_count": 19,
              "cumulative_cost_usd": 0.04,
              "p95_ttft_ms": 120,
              "p95_tpot_ms": 10.0,
              "goodput_tokens_per_sec": 75.0
            }
          ],
          "response_quality_ema": { "acme/cached-coder": 0.88 },
          "arm_stats": { "acme/cached-coder": [19, 1] }
        }"#;
        std::fs::write(
            tmp.path().join("autonomic-scoring-overlay.v1.json"),
            overlay_json,
        )
        .expect("write overlay");
        std::fs::write(
            tmp.path().join("external-benchmark-priors.v1.json"),
            r#"{"acme/cached-coder":{"swe_bench_verified":0.76,"live_bench_coding":0.71}}"#,
        )
        .expect("write priors");

        let mut reg = ModelRegistry::default();
        reg.clear();
        reg.hydrate_cached_scoring_overlays_from_dir(tmp.path());

        let s = reg
            .score_for_task("acme/cached-coder", TaskCategory::CodeGen)
            .expect("task score hydrated");
        assert_eq!(s.n_calls, 20);
        assert_eq!(s.response_quality_ema, Some(0.88));
        assert_eq!(
            s.benchmark_prior
                .as_ref()
                .and_then(|p| p.swe_bench_verified),
            Some(0.76)
        );
        assert_eq!(
            reg.arm_stats_snapshot().get("acme/cached-coder"),
            Some(&(19, 1))
        );
    }

    #[test]
    fn enrich_direct_specs_picks_highest_provenance_peer_deterministically_and_clears_is_free() {
        let mut reg = ModelRegistry::default();
        reg.clear();

        let direct = ModelSpec {
            id: "claude-sonnet-4.6".into(),
            canonical_slug: "anthropic/claude-sonnet-4.6".into(),
            provider: "anthropic".into(),
            provider_type: ProviderType::Anthropic,
            max_tokens: 8_192,
            cost_per_1k: 0.0,
            cost_per_1k_input: 0.0,
            cost_per_1k_output: 0.0,
            is_free: true,
            observed_cost_per_1k: None,
            strengths: vec![],
            capabilities: ModelCapabilities::default(),
            supported_parameters: vec![],
            cache_creation_cost_per_1k: 0.0,
            cache_read_cost_per_1k: 0.0,
            supports_prompt_caching: false,
            pricing_source: PricingSource::Unknown,
        };

        let mut litellm_peer = direct.clone();
        litellm_peer.id = "anthropic/claude-sonnet-4.6-litellm".into();
        litellm_peer.provider_type = ProviderType::OpenRouter;
        litellm_peer.pricing_source = PricingSource::LiteLLM;
        litellm_peer.is_free = false;
        litellm_peer.cost_per_1k = 0.012;
        litellm_peer.cost_per_1k_input = 0.0025;
        litellm_peer.cost_per_1k_output = 0.012;

        let mut or_peer = litellm_peer.clone();
        or_peer.id = "anthropic/claude-sonnet-4.6-openrouter".into();
        or_peer.pricing_source = PricingSource::OpenRouter;
        or_peer.cost_per_1k = 0.015;
        or_peer.cost_per_1k_input = 0.003;
        or_peer.cost_per_1k_output = 0.015;

        let mut telemetry_peer = or_peer.clone();
        telemetry_peer.id = "anthropic/claude-sonnet-4.6-telemetry".into();
        telemetry_peer.pricing_source = PricingSource::Telemetry;
        telemetry_peer.cost_per_1k = 0.014;
        telemetry_peer.cost_per_1k_input = 0.0028;
        telemetry_peer.cost_per_1k_output = 0.014;

        reg.register(direct);
        reg.register(litellm_peer);
        reg.register(or_peer);
        reg.register(telemetry_peer);

        assert_eq!(reg.enrich_direct_specs_from_cached_peers(), 1);
        let enriched = reg.get("claude-sonnet-4.6").expect("enriched direct");
        assert!(
            !enriched.is_free,
            "enriched paid direct spec must clear is_free"
        );
        assert!(
            (enriched.cost_per_1k_output - 0.014).abs() < 1e-9,
            "Telemetry peer must win deterministically over OpenRouter and LiteLLM"
        );
    }
}
