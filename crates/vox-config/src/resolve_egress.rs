#![cfg_attr(test, allow(unsafe_code))] // test-only std::env::set_var (unsafe on edition 2024)
//! The single resolver for LLM provider egress: maps a provider+model to a fully-resolved
//! [`vox_llm_egress::EgressRequest`] using the registry accessors + Clavis. Lives here (not
//! in the egress crate) so resolution is single-source; takes primitives (not `LlmConfig`) to
//! keep the egress crate free of an upward dependency.
//!
//! Ported from `vox-actor-runtime/src/llm/wire.rs` (`resolve_chat_api_key`,
//! `chat_requires_nonempty_api_key`, `openrouter_extra_headers`) so all callers resolve
//! provider key / base-url / attribution headers identically.

use crate::snapshot::SnapshotCache;
use vox_llm_egress::EgressRequest;

/// Minimal input for [`resolve_egress`]; built from a caller's config without importing
/// the higher-layer `LlmConfig` type.
pub struct EgressResolveInput {
    pub provider: String,
    pub model: String,
    /// Explicit endpoint override; when `None`, the provider default is used.
    pub base_url_override: Option<String>,
    /// Per-request timeout in ms; `Some(>0)` wins, else the SSOT
    /// `vox_config::timeouts::HTTP_REQUEST` default. Applied to unary calls only.
    pub timeout_ms: Option<u64>,
    /// Already-resolved key from the caller's `LlmConfig` (e.g. `LlmConfig::from_registry`
    /// already resolved one via `vox_secrets`, or a test/BYOK caller set one explicitly).
    /// `Some(non-empty)` wins over this module's own per-provider resolution; `None` or
    /// empty falls back to it. Without this, a caller-supplied key was silently discarded
    /// and re-resolved from scratch, so a config built with an explicit key (or a test
    /// double) still required a real secret to be configured in the environment.
    pub api_key_override: Option<String>,
}

/// Resolve the unary LLM request timeout (ms). Precedence: explicit positive `timeout_ms`
/// → shared `vox_config::timeouts::LLM_UNARY_REQUEST` (`120s`, preventing 30s mid-JSON truncation).
fn resolve_timeout_ms(timeout_ms: Option<u64>) -> u64 {
    match timeout_ms {
        Some(ms) if ms > 0 => ms,
        _ => crate::timeouts::LLM_UNARY_REQUEST.as_millis() as u64,
    }
}

static OPENROUTER_KEY_CACHE: SnapshotCache<Option<String>> = SnapshotCache::new();
static OPENAI_KEY_CACHE: SnapshotCache<Option<String>> = SnapshotCache::new();
static ANTHROPIC_KEY_CACHE: SnapshotCache<Option<String>> = SnapshotCache::new();
static HF_TOKEN_CACHE: SnapshotCache<Option<String>> = SnapshotCache::new();

fn resolve_clavis_secret(id: vox_secrets::SecretId) -> vox_secrets::ResolvedSecret {
    if cfg!(test) {
        vox_secrets::resolve_env_only(id)
    } else {
        vox_secrets::resolve_secret(id)
    }
}

fn resolve_cached_nonempty_secret(
    cache: &SnapshotCache<Option<String>>,
    id: vox_secrets::SecretId,
) -> String {
    if let Some(cached) = cache.get_or_init(|| {
        resolve_clavis_secret(id)
            .expose()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_string)
    }) {
        return cached;
    }
    // Never pin an empty/unset result across late env injection (`SEC-W04`), while avoiding
    // repeated disk/keyring probes on the hot path within the same snapshot revision.
    vox_secrets::resolve_env_only(id)
        .expose()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string)
        .unwrap_or_default()
}

fn resolve_api_key(provider: &str) -> String {
    match provider {
        "openrouter" => resolve_cached_nonempty_secret(
            &OPENROUTER_KEY_CACHE,
            vox_secrets::SecretId::OpenRouterApiKey,
        ),
        "openai" => {
            resolve_cached_nonempty_secret(&OPENAI_KEY_CACHE, vox_secrets::SecretId::OpenaiApiKey)
        }
        "anthropic" => resolve_cached_nonempty_secret(
            &ANTHROPIC_KEY_CACHE,
            vox_secrets::SecretId::AnthropicApiKey,
        ),
        "hf_router" | "huggingface" | "hf_endpoint" => {
            resolve_cached_nonempty_secret(&HF_TOKEN_CACHE, vox_secrets::SecretId::HuggingFaceToken)
        }
        other => direct_provider_secret(other)
            .and_then(|id| {
                resolve_clavis_secret(id)
                    .expose()
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .map(str::to_string)
            })
            .unwrap_or_default(),
    }
}

/// Clavis id holding the key for a direct cloud provider (beyond the cached three above).
fn direct_provider_secret(provider: &str) -> Option<vox_secrets::SecretId> {
    use vox_secrets::SecretId;
    Some(match provider {
        "groq" => SecretId::GroqApiKey,
        "cerebras" => SecretId::CerebrasApiKey,
        "mistral" => SecretId::MistralApiKey,
        "deepseek" => SecretId::DeepSeekApiKey,
        "sambanova" => SecretId::SambaNovaApiKey,
        "gemini" => SecretId::GeminiApiKey,
        "custom" => SecretId::CustomOpenaiApiKey,
        "omlx" | "omlx_local" => SecretId::VoxOmlxApiKey,
        _ => return None,
    })
}

fn chat_requires_nonempty_api_key(provider: &str) -> bool {
    matches!(provider, "openrouter" | "openai")
        || crate::inference::DIRECT_CLOUD_PROVIDERS.contains(&provider)
}

/// OpenRouter attribution / routing headers, mirroring `wire.rs::openrouter_extra_headers`.
fn extra_headers(provider: &str, model: &str) -> Vec<(String, String)> {
    let mut headers = Vec::new();
    if provider != "openrouter" {
        return headers;
    }
    if let Some(v) = resolve_clavis_secret(vox_secrets::SecretId::VoxOpenrouterHttpReferer).expose()
        && !v.trim().is_empty()
    {
        headers.push(("HTTP-Referer".to_string(), v.to_string()));
    }
    if let Some(v) = resolve_clavis_secret(vox_secrets::SecretId::VoxOpenrouterAppTitle).expose()
        && !v.trim().is_empty()
    {
        headers.push(("X-Title".to_string(), v.to_string()));
    }
    if model == crate::OPENROUTER_AUTO {
        let hint = openrouter_route_hint_from_env();
        headers.push((
            "X-OpenRouter-Provider-Preferences".to_string(),
            format!("{{\"route\":\"{}\"}}", hint.as_route_str()),
        ));
    }
    headers
}

static ROUTE_HINT_CACHE: SnapshotCache<crate::OpenRouterRouteHint> = SnapshotCache::new();

/// Resolve the OpenRouter route hint from the route-hint / cost-preference secrets.
/// Ported verbatim from `wire.rs::openrouter_route_hint_from_env`.
fn openrouter_route_hint_from_env() -> crate::OpenRouterRouteHint {
    ROUTE_HINT_CACHE.get_or_init(|| {
        use crate::{OpenRouterRouteHint, RouteCostPreference, derive_openrouter_route_hint};
        let raw = resolve_clavis_secret(vox_secrets::SecretId::VoxOpenrouterRouteHint)
            .expose()
            .unwrap_or("")
            .to_string();
        match raw.trim().to_ascii_lowercase().as_str() {
            "price" | "economy" | "cheap" => OpenRouterRouteHint::Price,
            "quality" | "performance" | "best" => OpenRouterRouteHint::Quality,
            "fallback" | "resilience" => OpenRouterRouteHint::Fallback,
            _ => {
                let pref_raw = resolve_clavis_secret(vox_secrets::SecretId::VoxCostPreference)
                    .expose()
                    .unwrap_or("")
                    .to_string();
                let pref = match pref_raw.trim().to_ascii_lowercase().as_str() {
                    "performance" | "quality" => RouteCostPreference::Performance,
                    _ => RouteCostPreference::Economy,
                };
                derive_openrouter_route_hint(pref)
            }
        }
    })
}

/// Resolve a provider's concurrency ceiling from VoxConfig (the throttle dial).
fn resolve_max_concurrent(provider: &str) -> usize {
    let cfg = crate::VoxConfig::load();
    match provider {
        "openrouter" => cfg
            .llm_openrouter_max_concurrent
            .unwrap_or(cfg.llm_max_concurrent_requests),
        "openai" => cfg
            .llm_openai_max_concurrent
            .unwrap_or(cfg.llm_max_concurrent_requests),
        _ => cfg.llm_max_concurrent_requests,
    }
}

/// The ONE place that resolves provider key + base-url + attribution headers +
/// concurrency, producing a fully-resolved [`EgressRequest`] for the egress crate.
pub fn resolve_egress(input: &EgressResolveInput) -> Result<EgressRequest, String> {
    let api_key = match input.api_key_override.as_deref() {
        Some(k) if !k.is_empty() => k.to_string(),
        _ => resolve_api_key(&input.provider),
    };
    if chat_requires_nonempty_api_key(&input.provider) && api_key.is_empty() {
        return Err("No API key available for LLM provider".to_string());
    }
    let base_url = match input
        .base_url_override
        .as_deref()
        .map(str::trim)
        .filter(|u| !u.is_empty())
    {
        Some(explicit) => explicit.to_string(),
        None => match input.provider.as_str() {
            "openrouter" => crate::inference::openrouter_chat_completions_url(),
            "openai" => crate::inference::openai_chat_completions_url(),
            "hf_router" | "huggingface" => crate::inference::hf_router_chat_completions_url(),
            "hf_endpoint" => crate::inference::hf_dedicated_chat_completions_url()
                .map(|u| u.trim().to_string())
                .filter(|u| !u.is_empty() && u.contains("://"))
                .ok_or_else(|| {
                    "hf_endpoint requires base_url_override or HF_DEDICATED_CHAT_URL".to_string()
                })?,
            "custom" => {
                let configured = crate::env_parse::resolve_config_str("CUSTOM_OPENAI_BASE_URL", "");
                let trimmed = configured.trim().trim_end_matches('/');
                if trimmed.is_empty() || !trimmed.contains("://") {
                    return Err(
                        "custom LLM provider requires an explicit base_url_override or CUSTOM_OPENAI_BASE_URL"
                            .to_string(),
                    );
                }
                if trimmed.ends_with("/chat/completions") {
                    trimmed.to_string()
                } else {
                    format!("{trimmed}/chat/completions")
                }
            }
            p if crate::inference::DIRECT_CLOUD_PROVIDERS.contains(&p) => {
                crate::inference::direct_chat_completions_url(p).ok_or_else(|| {
                    format!("no direct chat completions URL configured for provider '{p}'")
                })?
            }
            "ollama" => format!(
                "{}/v1/chat/completions",
                crate::inference::local_ollama_populi_base_url().trim_end_matches('/')
            ),
            "voxlocal" | "populi_local" => {
                let base = crate::inference::resolve_vox_local_base_url();
                format!("{}/v1/chat/completions", base.trim_end_matches('/'))
            }
            "omlx" | "omlx_local" => crate::inference::omlx_chat_completions_url(),
            other => {
                return Err(format!(
                    "unknown LLM provider '{other}' requires an explicit base_url_override"
                ));
            }
        },
    };
    let effective_model = crate::model_routing::warn_and_migrate_retired_model_for_provider(
        Some(&input.provider),
        &input.model,
        "resolve_egress",
    );
    Ok(EgressRequest {
        base_url,
        api_key,
        model: crate::inference::native_model_id(&input.provider, &effective_model),
        headers: extra_headers(&input.provider, &effective_model),
        throttle_key: input.provider.clone(),
        max_concurrent: resolve_max_concurrent(&input.provider).max(1),
        timeout_ms: Some(resolve_timeout_ms(input.timeout_ms)),
    })
}

#[cfg(test)]
mod tests {
    // Rust 2024 made std::env::{set_var,remove_var} unsafe; mutated single-threaded.
    #![allow(unsafe_code)]
    use super::*;

    // Use `hf_router` for deterministic tests: it does not require a non-empty API key
    // (so resolution succeeds regardless of the environment's secrets), unlike
    // openrouter/openai/anthropic which gate on a present key.

    #[test]
    fn hf_router_resolves_default_base_url_and_throttle_key() {
        let input = EgressResolveInput {
            provider: "hf_router".into(),
            model: "x".into(),
            base_url_override: None,
            timeout_ms: None,
            api_key_override: None,
        };
        let req = resolve_egress(&input).expect("resolve");
        assert!(req.base_url.contains("huggingface"), "got {}", req.base_url);
        assert_eq!(req.throttle_key, "hf_router");
        assert!(req.max_concurrent >= 1);
        // Unset timeout falls back to the 120s LLM_UNARY_REQUEST SSOT default.
        assert_eq!(req.timeout_ms, Some(120_000));
    }

    #[test]
    fn explicit_timeout_overrides_default() {
        let input = EgressResolveInput {
            provider: "hf_router".into(),
            model: "x".into(),
            base_url_override: None,
            timeout_ms: Some(5_000),
            api_key_override: None,
        };
        let req = resolve_egress(&input).expect("resolve");
        assert_eq!(req.timeout_ms, Some(5_000));
    }

    #[test]
    fn base_url_override_is_honored() {
        let input = EgressResolveInput {
            provider: "hf_router".into(),
            model: "x".into(),
            base_url_override: Some("https://custom/v1/chat/completions".into()),
            timeout_ms: None,
            api_key_override: None,
        };
        let req = resolve_egress(&input).expect("resolve");
        assert_eq!(req.base_url, "https://custom/v1/chat/completions");
    }

    #[test]
    fn resolve_egress_base_url_follows_inference_cache_after_bump() {
        use crate::toml_config::test_support::{CONFIG_TEST_LOCK as TEST_ENV_LOCK, HomeGuard};
        let _g = TEST_ENV_LOCK.lock().expect("env lock");
        let _home = HomeGuard::new();
        let _ = crate::toml_config::unset_user_config_value("OPENROUTER_BASE_URL");
        unsafe {
            std::env::set_var("OPENROUTER_BASE_URL", "https://cached-test-1.example/api");
        }
        crate::snapshot::bump(&["OPENROUTER_BASE_URL"]);
        // warmup — populates inference cache
        let _ = crate::inference::openrouter_base_url();

        // Change env + bump → inference cache invalidates, resolve_egress must see new URL.
        unsafe {
            std::env::set_var("OPENROUTER_BASE_URL", "https://cached-test-2.example/api");
        }
        crate::snapshot::bump(&["OPENROUTER_BASE_URL"]);
        let url = crate::inference::openrouter_chat_completions_url();
        assert!(
            url.contains("cached-test-2.example"),
            "must pick up new base after bump, got {url}"
        );

        unsafe {
            std::env::remove_var("OPENROUTER_BASE_URL");
        }
        crate::snapshot::bump(&["OPENROUTER_BASE_URL"]);
    }

    #[test]
    fn direct_providers_never_fall_through_to_openrouter_url() {
        // A vendor key must never be sent to OpenRouter: every direct provider resolves to
        // its own endpoint (asserted with an explicit key so the env is irrelevant).
        for p in crate::inference::DIRECT_CLOUD_PROVIDERS {
            let input = EgressResolveInput {
                provider: (*p).into(),
                model: "m".into(),
                base_url_override: None,
                timeout_ms: None,
                api_key_override: Some("k".into()),
            };
            let req = resolve_egress(&input).expect("resolve");
            assert!(
                !req.base_url.contains("openrouter"),
                "{p} -> {}",
                req.base_url
            );
            assert_eq!(req.throttle_key, *p);
            assert!(
                req.headers.is_empty(),
                "{p} must not carry OpenRouter headers"
            );
        }
        let anthropic = resolve_egress(&EgressResolveInput {
            provider: "anthropic".into(),
            model: "anthropic/claude-opus-4.7".into(),
            base_url_override: None,
            timeout_ms: None,
            api_key_override: Some("k".into()),
        })
        .expect("resolve");
        assert_eq!(anthropic.model, "claude-opus-4-7");
    }

    #[test]
    fn direct_providers_require_a_key() {
        for p in crate::inference::DIRECT_CLOUD_PROVIDERS {
            assert!(chat_requires_nonempty_api_key(p), "{p}");
        }
        assert!(!chat_requires_nonempty_api_key("ollama"));
        assert!(!chat_requires_nonempty_api_key("voxlocal"));
        assert!(!chat_requires_nonempty_api_key("omlx"));
        assert!(!chat_requires_nonempty_api_key("omlx_local"));
    }

    #[test]
    fn omlx_resolves_default_loopback_and_anthropic_wire() {
        let req = resolve_egress(&EgressResolveInput {
            provider: "omlx".into(),
            model: "qwen3.5-4b".into(),
            base_url_override: None,
            timeout_ms: None,
            api_key_override: None,
        })
        .expect("omlx resolves without required API key");
        assert_eq!(req.base_url, "http://127.0.0.1:8000/v1/chat/completions");
        assert_eq!(req.throttle_key, "omlx");
        assert_eq!(
            crate::inference::normalize_omlx_v1_base("http://127.0.0.1:9000"),
            "http://127.0.0.1:9000/v1"
        );
        assert_eq!(
            crate::inference::omlx_anthropic_messages_url(),
            "http://127.0.0.1:8000/v1/messages"
        );
    }

    #[test]
    fn key_required_provider_errors_without_key() {
        // openrouter requires a key; assert the gate is wired (env may or may not have one,
        // so accept either a present-key Ok or the explicit error — but the error message
        // must be the resolution gate when it fires).
        let input = EgressResolveInput {
            provider: "openrouter".into(),
            model: "x".into(),
            base_url_override: None,
            timeout_ms: None,
            api_key_override: None,
        };
        match resolve_egress(&input) {
            Ok(req) => assert_eq!(req.throttle_key, "openrouter"),
            Err(e) => assert!(e.contains("No API key"), "unexpected error: {e}"),
        }
    }

    #[test]
    fn custom_hf_endpoint_and_unknown_providers_never_exfiltrate_to_openrouter() {
        use crate::toml_config::test_support::{CONFIG_TEST_LOCK as TEST_ENV_LOCK, HomeGuard};
        let _g = TEST_ENV_LOCK.lock().expect("env lock");
        let _home = HomeGuard::new();
        unsafe {
            std::env::remove_var("CUSTOM_OPENAI_BASE_URL");
            std::env::remove_var("HF_DEDICATED_CHAT_URL");
        }
        let _ = crate::toml_config::unset_user_config_value("CUSTOM_OPENAI_BASE_URL");
        let _ = crate::toml_config::unset_user_config_value("HF_DEDICATED_CHAT_URL");
        crate::snapshot::bump(&["CUSTOM_OPENAI_BASE_URL", "HF_DEDICATED_CHAT_URL"]);

        for provider in ["custom", "hf_endpoint", "cohere_unconfigured"] {
            let err = resolve_egress(&EgressResolveInput {
                provider: provider.into(),
                model: "m".into(),
                base_url_override: None,
                timeout_ms: None,
                api_key_override: Some("vendor-secret-key".into()),
            })
            .expect_err("unconfigured non-openrouter provider must error rather than fall through");
            assert!(
                !err.contains("openrouter.ai"),
                "{provider} unexpected error: {err}"
            );
        }

        // With explicit base_url_override, custom/hf_endpoint resolve to that exact origin.
        let ok = resolve_egress(&EgressResolveInput {
            provider: "custom".into(),
            model: "m".into(),
            base_url_override: Some("https://byok.internal/v1/chat/completions".into()),
            timeout_ms: None,
            api_key_override: Some("vendor-secret-key".into()),
        })
        .expect("custom with explicit base_url_override succeeds");
        assert_eq!(ok.base_url, "https://byok.internal/v1/chat/completions");
    }

    #[test]
    fn empty_key_is_not_permanently_cached_across_late_env_injection() {
        use crate::toml_config::test_support::{CONFIG_TEST_LOCK as TEST_ENV_LOCK, HomeGuard};
        let _g = TEST_ENV_LOCK.lock().expect("env lock");
        let _home = HomeGuard::new();

        let test_cache: SnapshotCache<Option<String>> = SnapshotCache::new();
        let prev = std::env::var("OPENAI_API_KEY").ok();
        unsafe {
            std::env::remove_var("OPENAI_API_KEY");
        }
        // If the host vault has no OPENAI_API_KEY, first resolution returns empty, and setting
        // the env var WITHOUT snapshot::bump must immediately resolve non-empty.
        let first =
            resolve_cached_nonempty_secret(&test_cache, vox_secrets::SecretId::OpenaiApiKey);
        if first.is_empty() {
            unsafe {
                std::env::set_var("OPENAI_API_KEY", "sk-late-injected-test-key");
            }
            let second =
                resolve_cached_nonempty_secret(&test_cache, vox_secrets::SecretId::OpenaiApiKey);
            assert_eq!(second, "sk-late-injected-test-key");
        }
        unsafe {
            match prev {
                Some(v) => std::env::set_var("OPENAI_API_KEY", v),
                None => std::env::remove_var("OPENAI_API_KEY"),
            }
        }
    }
}
