//! Background catalog refresh loop.
//!
//! Runs as a long-lived `tokio::spawn` task launched from
//! [`Orchestrator::spawn_background_tasks`]. Every `REFRESH_INTERVAL_SECS` (default 6 h,
//! ±20 min jitter) it fetches the OpenRouter model catalog and the LiteLLM pricing oracle,
//! merges the results into the live `ModelRegistry`, and persists the result to
//! `~/.vox/cache/model-catalog.v1.json` so the next cold-start loads fresh data.
//!
//! The loop is entirely opt-out: if either upstream fetch fails the registry keeps whatever
//! pricing it already has and the loop simply logs a warning and sleeps until the next cycle.

use std::sync::Arc;
use std::time::Duration;

use crate::catalog::{
    AnthropicDirectCatalog, GoogleDirectCatalog, LiteLLMCatalog, ModelCatalog, OpenRouterCatalog,
};
use crate::models::spec::PricingSource;
use crate::orchestrator::Orchestrator;

/// Default interval between catalog refreshes (6 hours).
const REFRESH_INTERVAL_SECS: u64 = 6 * 3_600;

/// Maximum random jitter added to the sleep interval (±20 minutes).
/// Avoids thundering-herd on multi-process or multi-instance deployments.
const JITTER_MAX_SECS: u64 = 1_200;

/// Entry point for the background catalog refresh task.
///
/// Sleeps for the first interval before the first refresh — the startup path
/// (`ModelRegistry::new` → `maybe_refresh_catalogs`) handles the initial load.
pub async fn run_catalog_refresh_loop(orch: Arc<Orchestrator>) {
    loop {
        let interval = REFRESH_INTERVAL_SECS + jitter_secs(JITTER_MAX_SECS);
        tracing::debug!(
            target: "vox.orchestrator.catalog_refresh",
            interval_secs = interval,
            "catalog refresh loop sleeping"
        );
        tokio::time::sleep(Duration::from_secs(interval)).await;

        // Honour the stop flag so the loop exits cleanly on shutdown.
        if orch.stop_flag.load(std::sync::atomic::Ordering::Relaxed) {
            tracing::info!(target: "vox.orchestrator.catalog_refresh", "stop flag set; exiting refresh loop");
            break;
        }

        refresh_once(&orch).await;
    }
}

async fn refresh_once(orch: &Arc<Orchestrator>) {
    // ── 1. OpenRouter ─────────────────────────────────────────────────────────
    let mut openrouter_models = match OpenRouterCatalog::new().refresh().await {
        Ok(m) => {
            tracing::debug!(
                target: "vox.orchestrator.catalog_refresh",
                count = m.len(),
                "openrouter catalog fetched"
            );
            m
        }
        Err(e) => {
            tracing::warn!(
                target: "vox.orchestrator.catalog_refresh",
                error = %e,
                "openrouter catalog refresh failed; keeping existing pricing"
            );
            vec![]
        }
    };

    // Mark all freshly-fetched OpenRouter models with the correct source.
    for m in &mut openrouter_models {
        if m.pricing_source == PricingSource::Bootstrap {
            m.pricing_source = PricingSource::OpenRouter;
        }
    }

    // ── 2. LiteLLM pricing oracle ─────────────────────────────────────────────
    let litellm_entries = match LiteLLMCatalog::new().fetch().await {
        Ok(entries) => {
            tracing::debug!(
                target: "vox.orchestrator.catalog_refresh",
                count = entries.len(),
                "litellm pricing oracle fetched"
            );
            entries
        }
        Err(e) => {
            tracing::warn!(
                target: "vox.orchestrator.catalog_refresh",
                error = %e,
                "litellm pricing fetch failed; cache costs will not be updated this cycle"
            );
            std::collections::HashMap::new()
        }
    };

    // ── 3. Anthropic direct catalog (key-gated; discovers new models before OpenRouter lists them) ──
    let anthropic_models: Vec<crate::models::ModelSpec> =
        match AnthropicDirectCatalog::new().refresh().await {
            Ok(mut models) => {
                for m in &mut models {
                    if m.pricing_source == PricingSource::Bootstrap {
                        m.pricing_source = PricingSource::AnthropicDirect;
                    }
                }
                tracing::debug!(
                    target: "vox.orchestrator.catalog_refresh",
                    count = models.len(),
                    "anthropic direct catalog fetched"
                );
                models
            }
            Err(_) => {
                // No key set or request failed — silent skip (expected in most deployments).
                vec![]
            }
        };

    let google_direct_models: Vec<crate::models::ModelSpec> =
        match GoogleDirectCatalog::new().refresh().await {
            Ok(mut models) => {
                for m in &mut models {
                    if m.pricing_source == PricingSource::Bootstrap {
                        m.pricing_source = PricingSource::GoogleDirect;
                    }
                }
                tracing::debug!(
                    target: "vox.orchestrator.catalog_refresh",
                    count = models.len(),
                    "google direct catalog fetched"
                );
                models
            }
            Err(_) => vec![],
        };

    if openrouter_models.is_empty()
        && litellm_entries.is_empty()
        && anthropic_models.is_empty()
        && google_direct_models.is_empty()
    {
        tracing::debug!(
            target: "vox.orchestrator.catalog_refresh",
            "all sources empty; skipping registry update"
        );
        return;
    }

    crate::catalog_classifier::classify_models(&mut openrouter_models).await;

    // ── 4. Apply to registry under write lock ─────────────────────────────────
    let total_registered = {
        let mut registry = orch.models.write().unwrap();
        let count = openrouter_models.len() + anthropic_models.len() + google_direct_models.len();
        for m in openrouter_models {
            registry.register(m);
        }
        for m in anthropic_models {
            if !registry.contains_exact_id(&m.id) {
                registry.register(m);
            }
        }
        for m in google_direct_models {
            if !registry.contains_exact_id(&m.id) {
                registry.register(m);
            }
        }
        if !litellm_entries.is_empty() {
            registry.apply_litellm_pricing(&litellm_entries);
        }
        let ledger = crate::models::tombstone::ModelTombstoneLedgerV1::load_from_cache_path(
            &crate::models::tombstone::ModelTombstoneLedgerV1::default_cache_path(),
        );
        registry.apply_tombstone_ledger(&ledger, unix_now());
        registry.apply_routing_reference();
        count
    };

    tracing::info!(
        target: "vox.orchestrator.catalog_refresh",
        total_models = total_registered,
        litellm_entries = litellm_entries.len(),
        "background catalog refresh applied"
    );

    let health = {
        let registry = orch.models.read().unwrap();
        crate::models::health::check_routing_health(&registry, unix_now())
    };
    persist_routing_health(&health).await;
    persist_catalog_refresh_timestamp().await;

    // ── 5. Run Admission Filter & Persist updated catalog ─────────────────────
    let mut snapshot: Vec<crate::models::ModelSpec> = {
        let registry = orch.models.read().unwrap();
        registry.list_models()
    };

    if let Some(db) = orch.db() {
        match crate::models::admission::ModelAdmissionFilter::promote_calibrated_models(
            &db,
            &mut snapshot,
        )
        .await
        {
            Ok(count) if count > 0 => {
                tracing::info!(target: "vox.orchestrator.catalog_refresh", promoted = count, "models promoted to telemetry status");
                // Re-register promoted models back into the active registry
                let mut registry = orch.models.write().unwrap();
                for m in &snapshot {
                    if m.pricing_source == crate::models::spec::PricingSource::Telemetry {
                        registry.register(m.clone());
                    }
                }
                registry.apply_routing_reference();
            }
            Err(e) => {
                tracing::warn!(target: "vox.orchestrator.catalog_refresh", error = %e, "model admission filter failed");
            }
            _ => {}
        }
    }

    if let Ok(json) = serde_json::to_string(&snapshot) {
        let cache_file = vox_config::paths::dot_vox_user_dir()
            .join("cache")
            .join("model-catalog.v1.json");
        if let Some(parent) = cache_file.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        if let Err(e) = std::fs::write(&cache_file, &json) {
            tracing::warn!(
                target: "vox.orchestrator.catalog_refresh",
                error = %e,
                "failed to persist catalog cache"
            );
        } else {
            tracing::debug!(
                target: "vox.orchestrator.catalog_refresh",
                models = snapshot.len(),
                "catalog cache written"
            );
        }
    }
}

/// Summary returned by a foreground catalog refresh (used by the CLI `pricing refresh` command).
pub struct RefreshReport {
    /// Number of models fetched from OpenRouter.
    pub openrouter_count: usize,
    /// Number of pricing entries fetched from LiteLLM.
    pub litellm_count: usize,
    /// Number of models fetched from the Anthropic direct API (0 if no key is set).
    pub anthropic_count: usize,
    /// Total models written to the cache file.
    pub total_written: usize,
    /// Path written to.
    pub cache_path: std::path::PathBuf,
}

/// Unified discover/refresh report (CLI `vox model discover` + background parity).
pub struct UnifiedCatalogReport {
    pub openrouter_count: usize,
    pub ollama_count: usize,
    pub huggingface_count: usize,
    pub mesh_count: usize,
    pub mens_count: usize,
    pub litellm_count: usize,
    pub anthropic_count: usize,
    pub google_direct_count: usize,
    pub total_written: usize,
    pub cache_path: std::path::PathBuf,
    pub new_discovery_ids: Vec<String>,
    /// Discovered-but-unconfirmed model ids that have no scoreboard row yet —
    /// the eval backlog (`vox model discover --eval-shadowed`).
    pub pending_eval_ids: Vec<String>,
}

pub use crate::models::health::MODEL_CATALOG_LAST_REFRESH_KEY;

async fn open_default_db_nonblocking() -> Option<vox_db::VoxDb> {
    // drift-allow(timeout-literal): 250ms non-blocking open when trainer/daemon holds vox.db lock
    tokio::time::timeout(Duration::from_millis(250), vox_db::VoxDb::open_default())
        .await
        .ok()
        .and_then(Result::ok)
}

async fn persist_catalog_refresh_timestamp() {
    use std::time::{SystemTime, UNIX_EPOCH};
    if let Some(db) = open_default_db_nonblocking().await {
        let now_secs = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0);
        let _ = db
            .set_user_preference(
                "global",
                MODEL_CATALOG_LAST_REFRESH_KEY,
                &now_secs.to_string(),
            )
            .await;
    }
}

/// Log each routing-health violation and persist the report for `vox doctor` and the GUI.
async fn persist_routing_health(health: &crate::models::health::RoutingHealth) {
    for v in &health.violations {
        tracing::warn!(
            target: "vox.orchestrator.catalog_refresh",
            invariant = %v.invariant,
            detail = %v.detail,
            "model routing health violation"
        );
    }
    if let Ok(json) = serde_json::to_string(health)
        && let Some(db) = open_default_db_nonblocking().await
    {
        let _ = db
            .set_user_preference("global", crate::models::health::ROUTING_HEALTH_KEY, &json)
            .await;
    }
}

fn unix_now() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

async fn register_supplemental_catalogs(
    registry: &mut crate::models::ModelRegistry,
) -> (usize, usize, usize, usize) {
    use crate::catalog::{HuggingFaceCatalog, MensCatalog, ModelCatalog, PopuliMeshCatalog};

    // Probe NVML once per refresh cycle (Task 2.6) and cache the result for
    // this pass's scoring — never per scoring call. NVML is blocking FFI, so
    // run it on the blocking pool rather than the async worker thread; any
    // failure (including no NVIDIA GPU present) degrades to "no signal"
    // inside `refresh_free_vram_hint_from_nvml` itself.
    if let Err(e) =
        tokio::task::spawn_blocking(crate::models::refresh_free_vram_hint_from_nvml).await
    {
        tracing::debug!(
            target: "vox.orchestrator.catalog_refresh",
            error = %e,
            "NVML probe task panicked/was cancelled; VRAM-fit signal left as-is"
        );
    }

    let ollama_count =
        crate::catalog::sync_installed_ollama(registry, vox_config::local_ollama_populi_base_url())
            .await;

    let mut hf_count = 0usize;
    if let Ok(models) = HuggingFaceCatalog::new().refresh().await {
        hf_count = models.len();
        for m in models {
            registry.register(m);
        }
    }

    let mut mesh_count = 0usize;
    if let Ok(models) = PopuliMeshCatalog::new().refresh().await {
        mesh_count = models.len();
        for m in models {
            registry.register(m);
        }
    }

    let mut mens_count = 0usize;
    let repo_root =
        vox_repository::find_project_manifest_root(&std::env::current_dir().unwrap_or_default())
            .unwrap_or_else(|| std::env::current_dir().unwrap_or_default());
    if let Ok(models) = MensCatalog::new(&repo_root).refresh().await {
        mens_count = models.len();
        for m in models {
            registry.register(m);
        }
    }

    (ollama_count, hf_count, mesh_count, mens_count)
}

/// Single refresh pipeline for CLI discover + foreground pricing refresh parity.
pub async fn run_unified_catalog_refresh(_force: bool) -> anyhow::Result<UnifiedCatalogReport> {
    use crate::models::ModelRegistry;
    use crate::models::autonomic::{DiscoveredModel, DiscoverySource, diff_and_emit_discovery};
    use std::collections::HashSet;

    let cache_file = vox_config::paths::dot_vox_user_dir()
        .join("cache")
        .join("model-catalog.v1.json");
    let prior_ids: HashSet<String> = std::fs::read_to_string(&cache_file)
        .ok()
        .and_then(|s| serde_json::from_str::<Vec<crate::models::ModelSpec>>(&s).ok())
        .map(|v| v.into_iter().map(|m| m.id).collect())
        .unwrap_or_default();

    let mut registry = ModelRegistry::from_cache();
    let mut new_discovery_ids = Vec::new();

    let mut openrouter_count = 0usize;
    match OpenRouterCatalog::new().refresh().await {
        Ok(mut models) => {
            for m in &mut models {
                if m.pricing_source == PricingSource::Bootstrap {
                    m.pricing_source = PricingSource::OpenRouter;
                }
            }
            openrouter_count = models.len();
            let discovered: Vec<DiscoveredModel> = models
                .iter()
                .map(|m| DiscoveredModel {
                    id: m.id.clone(),
                    description: None,
                    max_context_tokens: Some(
                        u32::try_from(m.capabilities.max_context).unwrap_or(u32::MAX),
                    ),
                })
                .collect();
            new_discovery_ids.extend(diff_and_emit_discovery(
                DiscoverySource::OpenRouter,
                &prior_ids,
                discovered,
            ));
            for m in models {
                registry.register(m);
            }
        }
        Err(e) => {
            eprintln!("warn: OpenRouter fetch failed ({e}); keeping existing models");
        }
    }

    let litellm_entries = match LiteLLMCatalog::new().fetch().await {
        Ok(entries) => entries,
        Err(e) => {
            eprintln!("warn: LiteLLM fetch failed ({e}); cache costs not updated");
            std::collections::HashMap::new()
        }
    };
    let litellm_count = litellm_entries.len();

    let mut anthropic_count = 0usize;
    if let Ok(mut models) = AnthropicDirectCatalog::new().refresh().await {
        for m in &mut models {
            if m.pricing_source == PricingSource::Bootstrap {
                m.pricing_source = PricingSource::AnthropicDirect;
            }
        }
        anthropic_count = models.len();
        let discovered: Vec<DiscoveredModel> = models
            .iter()
            .map(|m| DiscoveredModel {
                id: m.id.clone(),
                description: None,
                max_context_tokens: Some(
                    u32::try_from(m.capabilities.max_context).unwrap_or(u32::MAX),
                ),
            })
            .collect();
        new_discovery_ids.extend(diff_and_emit_discovery(
            DiscoverySource::AnthropicDirect,
            &prior_ids,
            discovered,
        ));
        for m in models {
            if !registry.contains_exact_id(&m.id) {
                registry.register(m);
            }
        }
    }

    let mut google_direct_count = 0usize;
    if let Ok(mut models) = GoogleDirectCatalog::new().refresh().await {
        for m in &mut models {
            if m.pricing_source == PricingSource::Bootstrap {
                m.pricing_source = PricingSource::GoogleDirect;
            }
        }
        google_direct_count = models.len();
        let discovered: Vec<DiscoveredModel> = models
            .iter()
            .map(|m| DiscoveredModel {
                id: m.id.clone(),
                description: None,
                max_context_tokens: Some(
                    u32::try_from(m.capabilities.max_context).unwrap_or(u32::MAX),
                ),
            })
            .collect();
        new_discovery_ids.extend(diff_and_emit_discovery(
            DiscoverySource::GoogleDirect,
            &prior_ids,
            discovered,
        ));
        for m in models {
            registry.register(m);
        }
    }

    if !litellm_entries.is_empty() {
        registry.apply_litellm_pricing(&litellm_entries);
    }

    let (ollama_count, huggingface_count, mesh_count, mens_count) =
        register_supplemental_catalogs(&mut registry).await;

    if mesh_count > 0 {
        let mesh_models = registry
            .list_models()
            .into_iter()
            .filter(|m| m.provider_type == crate::models::ProviderType::PopuliMesh)
            .collect::<Vec<_>>();
        let discovered: Vec<DiscoveredModel> = mesh_models
            .iter()
            .map(|m| DiscoveredModel {
                id: m.id.clone(),
                description: None,
                max_context_tokens: Some(
                    u32::try_from(m.capabilities.max_context).unwrap_or(u32::MAX),
                ),
            })
            .collect();
        new_discovery_ids.extend(diff_and_emit_discovery(
            DiscoverySource::PopuliMesh,
            &prior_ids,
            discovered,
        ));
    }

    let ledger = crate::models::tombstone::ModelTombstoneLedgerV1::load_from_cache_path(
        &crate::models::tombstone::ModelTombstoneLedgerV1::default_cache_path(),
    );
    registry.apply_tombstone_ledger(&ledger, unix_now());
    registry.apply_routing_reference();
    let mut snapshot = registry.list_models();
    crate::catalog_classifier::classify_models(&mut snapshot).await;

    if let Some(db) = open_default_db_nonblocking().await {
        if let Ok(count) =
            crate::models::admission::ModelAdmissionFilter::promote_calibrated_models(
                &db,
                &mut snapshot,
            )
            .await
        {
            if count > 0 {
                for m in &snapshot {
                    if m.pricing_source == PricingSource::Telemetry {
                        registry.register(m.clone());
                    }
                }
                registry.apply_routing_reference();
            }
        }
    }

    let total_written = snapshot.len();
    if let Some(parent) = cache_file.parent() {
        std::fs::create_dir_all(parent)?;
    }
    std::fs::write(&cache_file, serde_json::to_string_pretty(&snapshot)?)?;
    persist_catalog_refresh_timestamp().await;
    persist_routing_health(&crate::models::health::check_routing_health(
        &registry,
        unix_now(),
    ))
    .await;

    // Discovery backlog: discovered-but-unconfirmed models that still owe an eval
    // (no scoreboard row), excluding council-retired ids. Pure derivation over the
    // freshly-written snapshot + the scoreboard ids; best-effort (empty if no DB).
    let pending_eval_ids = {
        let scoreboard_ids: std::collections::HashSet<String> =
            match open_default_db_nonblocking().await {
                Some(db) => db
                    .get_model_scoreboard(7)
                    .await
                    .map(|rows| rows.into_iter().map(|r| r.model_id).collect())
                    .unwrap_or_default(),
                None => std::collections::HashSet::new(),
            };
        let retired: std::collections::HashSet<String> = vox_config::load_model_pins_config()
            .map(|p| p.retired_ids.into_iter().collect())
            .unwrap_or_default();
        crate::models::discovery_pipeline::pending_eval_candidates(
            &snapshot,
            &scoreboard_ids,
            &retired,
        )
    };

    Ok(UnifiedCatalogReport {
        openrouter_count,
        ollama_count,
        huggingface_count,
        mesh_count,
        mens_count,
        litellm_count,
        anthropic_count,
        google_direct_count,
        total_written,
        cache_path: cache_file,
        new_discovery_ids,
        pending_eval_ids,
    })
}

/// Foreground catalog refresh for the CLI — no running daemon required.
pub async fn run_foreground_refresh() -> anyhow::Result<RefreshReport> {
    let unified = run_unified_catalog_refresh(true).await?;
    Ok(RefreshReport {
        openrouter_count: unified.openrouter_count,
        litellm_count: unified.litellm_count,
        anthropic_count: unified.anthropic_count,
        total_written: unified.total_written,
        cache_path: unified.cache_path,
    })
}

/// Cheap deterministic jitter derived from the current time's sub-second nanos.
fn jitter_secs(max_secs: u64) -> u64 {
    use std::time::{SystemTime, UNIX_EPOCH};
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .subsec_nanos() as u64;
    nanos % (max_secs + 1)
}

#[cfg(test)]
mod tests {
    /// `vox doctor` and the startup refresh read this key; the doctor once read a different one.
    #[test]
    fn the_refresh_timestamp_key_is_stable() {
        assert_eq!(
            super::MODEL_CATALOG_LAST_REFRESH_KEY,
            "model_catalog_last_refresh"
        );
    }
}
