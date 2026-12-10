//! Scoped 24h capability override ledger (`INTEL-02`) with strict HTTP 400
//! unsupported-parameter classification so transient application/schema errors
//! never poison model capabilities.

use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::{Path, PathBuf};

use super::spec::ModelSpec;
use super::tombstone::{
    atomic_write_bytes, canonical_tombstone_key, entry_matches_model_id, entry_matches_spec,
    normalize_provider_tag,
};

/// Default 24-hour TTL for observed unsupported-parameter capability overrides.
pub const DEFAULT_CAPABILITY_OVERRIDE_TTL_SECS: u64 = 86_400;
pub const MODEL_CAPABILITY_OVERRIDES_PREF_KEY: &str = "model_capability_overrides_v1";

/// Model capability flags eligible for runtime downgrade when a provider explicitly
/// reports the corresponding wire parameter is unsupported (`HTTP 400`).
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Hash)]
#[serde(rename_all = "snake_case")]
pub enum UnsupportedCapability {
    SupportsJson,
    SupportsToolUse,
    SupportsReasoning,
}

impl UnsupportedCapability {
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::SupportsJson => "supports_json",
            Self::SupportsToolUse => "supports_tool_use",
            Self::SupportsReasoning => "supports_reasoning",
        }
    }
}

/// One recorded capability downgrade entry in [`ModelCapabilityOverrideLedgerV1`].
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ModelCapabilityOverrideV1 {
    pub model_id: String,
    pub provider: String,
    pub capability: UnsupportedCapability,
    pub http_status: u16,
    pub message: String,
    pub observed_at_unix: u64,
    pub expires_at_unix: u64,
}

/// On-disk ledger persisted at `~/.vox/cache/model-capability-overrides.v1.json`.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ModelCapabilityOverrideLedgerV1 {
    pub version: u32,
    pub entries: HashMap<String, ModelCapabilityOverrideV1>,
}

impl Default for ModelCapabilityOverrideLedgerV1 {
    fn default() -> Self {
        Self {
            version: 1,
            entries: HashMap::new(),
        }
    }
}

fn ledger_entry_key(provider: &str, model_id: &str, capability: UnsupportedCapability) -> String {
    let slug = canonical_tombstone_key(model_id);
    match normalize_provider_tag(provider) {
        Some(p) => format!("{p}::{slug}:{}", capability.as_str()),
        None => format!("{slug}:{}", capability.as_str()),
    }
}

/// Word-boundary parameter token check that rejects slug interiors (such as `-thinking`
/// in `gemini-2.5-flash-thinking` or `/tools` in a URL path).
fn contains_param_token(lower_haystack: &str, token: &str) -> bool {
    let bytes = lower_haystack.as_bytes();
    let tok_len = token.len();
    let mut search_from = 0usize;
    while let Some(rel) = lower_haystack[search_from..].find(token) {
        let start = search_from + rel;
        let end = start + tok_len;
        let before_ok = if start == 0 {
            true
        } else {
            let b = bytes[start - 1];
            !b.is_ascii_alphanumeric() && b != b'-' && b != b'/' && b != b'_'
        };
        let after_ok = if end >= bytes.len() {
            true
        } else {
            let a = bytes[end];
            !a.is_ascii_alphanumeric() && a != b'-' && a != b'_'
        };
        if before_ok && after_ok {
            return true;
        }
        search_from = start + 1;
    }
    false
}

fn classify_param_name(param_lower: &str) -> Option<UnsupportedCapability> {
    let p = param_lower.trim();
    if matches!(
        p,
        "response_format" | "json_schema" | "json_object" | "structured_outputs"
    ) {
        return Some(UnsupportedCapability::SupportsJson);
    }
    if matches!(
        p,
        "tools" | "tool_choice" | "functions" | "function_call" | "function" | "tool_use"
    ) {
        return Some(UnsupportedCapability::SupportsToolUse);
    }
    if matches!(
        p,
        "thinking"
            | "thinking.budget_tokens"
            | "thinking_budget"
            | "budget_tokens"
            | "reasoning"
            | "reasoning_effort"
            | "include_reasoning"
    ) {
        return Some(UnsupportedCapability::SupportsReasoning);
    }
    None
}

const PLAIN_TEXT_NON_CAPABILITY_SAMPLING_PARAMS: &[&str] = &[
    "temperature",
    "top_p",
    "top_k",
    "seed",
    "presence_penalty",
    "frequency_penalty",
    "repetition_penalty",
    "min_p",
    "stop",
    "max_tokens",
    "max_completion_tokens",
    "n",
    "logprobs",
    "top_logprobs",
];

fn is_non_capability_sampling_param(param_lower: &str) -> bool {
    let p = param_lower.trim();
    PLAIN_TEXT_NON_CAPABILITY_SAMPLING_PARAMS.contains(&p) || matches!(p, "logit_bias" | "user")
}

/// Pure classifier detecting explicit HTTP 400 unsupported-parameter errors (`INTEL-02`).
///
/// Returns `Some(UnsupportedCapability)` **only** when `http_status == 400` and `error_body`
/// explicitly reports that a JSON/schema, tool-calling, or thinking/reasoning parameter is
/// unsupported by the model. Generic `400` failures (malformed JSON, invalid user schema,
/// temperature out of range, context overflow, token budget mismatch) return `None` so
/// transient request errors never poison model capabilities.
#[must_use]
pub fn detect_explicit_unsupported_parameter(
    http_status: u16,
    error_body: &str,
) -> Option<UnsupportedCapability> {
    if http_status != 400 {
        return None;
    }
    let trimmed = error_body.trim();
    if trimmed.is_empty() {
        return None;
    }

    let lower = trimmed.to_ascii_lowercase();

    // Anti-poisoning guard: reject transient payload, schema, range, and context/budget 400s.
    const TRANSIENT_400_EXCLUSIONS: &[&str] = &[
        "could not parse the json",
        "malformed json",
        "invalid json",
        "syntax error",
        "unexpected token",
        "unexpected end of json",
        "invalid schema",
        "invalid_json_schema",
        "schema is invalid",
        "additionalproperties",
        "missing required",
        "maximum context length",
        "context_length_exceeded",
        "context length exceeded",
        "too many tokens",
        "exceeds the maximum number of tokens",
        "max_tokens must be greater",
        "out of range",
        "must be between",
    ];
    if TRANSIENT_400_EXCLUSIONS
        .iter()
        .any(|phrase| lower.contains(phrase))
    {
        return None;
    }

    const EXPLICIT_UNSUPPORTED_PHRASES: &[&str] = &[
        "unsupported parameter",
        "unsupported value",
        "is not supported",
        "are not supported",
        "does not support",
        "do not support",
        "not supported for",
        "not supported by",
        "not supported on",
        "not supported with",
        "is not enabled for",
        "are not enabled for",
    ];
    if !EXPLICIT_UNSUPPORTED_PHRASES
        .iter()
        .any(|phrase| lower.contains(phrase))
    {
        return None;
    }

    // If structured JSON carries an explicit `error.param` / `param` field, trust it first
    // so e.g. `"param": "temperature"` on a `-thinking` model never misclassifies as reasoning.
    if let Ok(parsed) = serde_json::from_str::<serde_json::Value>(trimmed)
        && let Some(param) = parsed
            .get("error")
            .and_then(|e| e.get("param"))
            .or_else(|| parsed.get("param"))
            .and_then(serde_json::Value::as_str)
            .filter(|s| !s.trim().is_empty())
    {
        let param_lower = param.to_ascii_lowercase();
        if is_non_capability_sampling_param(&param_lower) {
            return None;
        }
        if let Some(cap) = classify_param_name(&param_lower) {
            return Some(cap);
        }
    }

    // Guard plain-text sampling-knob rejections (e.g. "'stop' is not supported with reasoning models").
    for knob in PLAIN_TEXT_NON_CAPABILITY_SAMPLING_PARAMS {
        if contains_param_token(&lower, knob)
            && !lower.contains("response_format")
            && !lower.contains("json_schema")
            && !lower.contains("json_object")
            && !lower.contains("structured_outputs")
            && !contains_param_token(&lower, "tools")
            && !lower.contains("tool_choice")
            && !lower.contains("reasoning_effort")
            && !lower.contains("thinking_budget")
            && !lower.contains("budget_tokens")
            && !lower.contains("include_reasoning")
        {
            return None;
        }
    }

    if lower.contains("response_format")
        || lower.contains("json_schema")
        || lower.contains("json_object")
        || lower.contains("structured_outputs")
        || lower.contains("structured outputs")
    {
        return Some(UnsupportedCapability::SupportsJson);
    }

    if lower.contains("tool_choice")
        || lower.contains("tool_use")
        || lower.contains("tool use")
        || lower.contains("function_call")
        || lower.contains("function calling")
        || contains_param_token(&lower, "functions")
        || contains_param_token(&lower, "tools")
        || lower.contains("'function'")
        || lower.contains("\"function\"")
    {
        return Some(UnsupportedCapability::SupportsToolUse);
    }

    if lower.contains("reasoning_effort")
        || lower.contains("thinking_budget")
        || lower.contains("budget_tokens")
        || lower.contains("extended thinking")
        || lower.contains("include_reasoning")
        || contains_param_token(&lower, "thinking")
        || contains_param_token(&lower, "reasoning")
    {
        return Some(UnsupportedCapability::SupportsReasoning);
    }

    None
}

impl ModelCapabilityOverrideLedgerV1 {
    #[must_use]
    pub fn default_cache_path() -> PathBuf {
        vox_config::paths::dot_vox_user_dir()
            .join("cache")
            .join("model-capability-overrides.v1.json")
    }

    #[must_use]
    pub fn load_from_cache_path(path: &Path) -> Self {
        if !path.exists() {
            return Self::default();
        }
        std::fs::read_to_string(path)
            .ok()
            .and_then(|text| serde_json::from_str(&text).ok())
            .unwrap_or_default()
    }

    pub fn save_to_cache_path(&self, path: &Path) -> std::io::Result<()> {
        let json = serde_json::to_string_pretty(self)
            .map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, e))?;
        atomic_write_bytes(path, json.as_bytes())
    }

    /// Record an explicit capability override for `model_id` with a 24h TTL.
    pub fn record_override(
        &mut self,
        model_id: &str,
        provider: &str,
        capability: UnsupportedCapability,
        http_status: u16,
        error_body: &str,
        now_unix: u64,
    ) {
        let key = ledger_entry_key(provider, model_id, capability);
        let entry = ModelCapabilityOverrideV1 {
            model_id: model_id.to_string(),
            provider: provider.to_string(),
            capability,
            http_status,
            message: error_body.chars().take(500).collect(),
            observed_at_unix: now_unix,
            expires_at_unix: now_unix.saturating_add(DEFAULT_CAPABILITY_OVERRIDE_TTL_SECS),
        };
        self.entries.insert(key, entry);
    }

    /// Classify an HTTP error response and record a 24h capability override iff it is an
    /// explicit HTTP 400 unsupported-parameter error.
    pub fn record_from_http_error(
        &mut self,
        model_id: &str,
        provider: &str,
        http_status: u16,
        error_body: &str,
        now_unix: u64,
    ) -> Option<UnsupportedCapability> {
        let capability = detect_explicit_unsupported_parameter(http_status, error_body)?;
        self.record_override(
            model_id,
            provider,
            capability,
            http_status,
            error_body,
            now_unix,
        );
        Some(capability)
    }

    /// True if `capability` is actively overridden (unexpired) for `model_id` in a compatible provider scope.
    #[must_use]
    pub fn is_overridden(
        &self,
        model_id: &str,
        capability: UnsupportedCapability,
        now_unix: u64,
    ) -> bool {
        self.entries.values().any(|entry| {
            entry.capability == capability
                && entry.expires_at_unix > now_unix
                && entry_matches_model_id(&entry.provider, &entry.model_id, model_id)
        })
    }

    /// Count all unexpired capability override entries in this ledger.
    #[must_use]
    pub fn active_overrides_count(&self, now_unix: u64) -> usize {
        self.entries
            .values()
            .filter(|entry| entry.expires_at_unix > now_unix)
            .count()
    }

    /// Prune expired capability overrides from the ledger.
    pub fn prune_expired(&mut self, now_unix: u64) {
        self.entries
            .retain(|_, entry| entry.expires_at_unix > now_unix);
    }

    /// Downgrade active (unexpired) overridden capability flags on `spec` when `spec.id`
    /// or `spec.canonical_slug` matches within a compatible provider scope (`WR-01`).
    /// Returns `true` if any capability flag was modified.
    pub fn apply_to_spec(&self, spec: &mut ModelSpec, now_unix: u64) -> bool {
        let mut changed = false;

        let (json_overridden, tool_use_overridden, reasoning_overridden) = {
            let has_override = |cap: UnsupportedCapability| {
                self.entries.values().any(|entry| {
                    entry.capability == cap
                        && entry.expires_at_unix > now_unix
                        && entry_matches_spec(&entry.provider, &entry.model_id, spec)
                })
            };
            (
                has_override(UnsupportedCapability::SupportsJson),
                has_override(UnsupportedCapability::SupportsToolUse),
                has_override(UnsupportedCapability::SupportsReasoning),
            )
        };

        if json_overridden {
            if spec.capabilities.supports_json {
                spec.capabilities.supports_json = false;
                changed = true;
            }
            spec.supported_parameters
                .retain(|p| p != "response_format" && p != "structured_outputs");
        }

        if tool_use_overridden {
            if spec.capabilities.supports_tool_use || spec.capabilities.supports_native_tools {
                spec.capabilities.supports_tool_use = false;
                spec.capabilities.supports_native_tools = false;
                changed = true;
            }
            spec.supported_parameters
                .retain(|p| p != "tools" && p != "tool_choice");
        }

        if reasoning_overridden {
            if spec.capabilities.supports_reasoning {
                spec.capabilities.supports_reasoning = false;
                changed = true;
            }
            spec.supported_parameters
                .retain(|p| p != "thinking" && p != "reasoning" && p != "include_reasoning");
        }

        changed
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::{
        ModelCapabilities, ModelRegistry, ModelTier, PricingSource, ProviderType, StrengthTag,
    };

    fn sample_spec(
        id: &str,
        canonical_slug: &str,
        provider_type: ProviderType,
        pricing_source: PricingSource,
    ) -> ModelSpec {
        ModelSpec {
            id: id.to_string(),
            canonical_slug: canonical_slug.to_string(),
            provider: "google".to_string(),
            provider_type,
            max_tokens: 8_192,
            cost_per_1k: 0.00175,
            cost_per_1k_input: 0.00050,
            cost_per_1k_output: 0.00300,
            is_free: false,
            observed_cost_per_1k: None,
            strengths: vec![StrengthTag::Generalist, StrengthTag::Codegen],
            capabilities: ModelCapabilities {
                supports_json: true,
                supports_tool_use: true,
                supports_native_tools: true,
                supports_reasoning: true,
                max_context: 131_072,
                tier: ModelTier::Pro,
                intelligence_index: None,
                ..Default::default()
            },
            supported_parameters: vec![
                "response_format".to_string(),
                "tools".to_string(),
                "tool_choice".to_string(),
                "thinking".to_string(),
            ],
            cache_creation_cost_per_1k: 0.0,
            cache_read_cost_per_1k: 0.0,
            supports_prompt_caching: false,
            pricing_source,
        }
    }

    #[test]
    fn explicit_400_unsupported_parameter_detection_matches_json_tools_and_reasoning() {
        assert_eq!(
            detect_explicit_unsupported_parameter(
                400,
                r#"{"error":{"message":"Unsupported parameter: 'response_format' of type 'json_schema' is not supported with this model.","param":"response_format"}}"#
            ),
            Some(UnsupportedCapability::SupportsJson)
        );
        assert_eq!(
            detect_explicit_unsupported_parameter(
                400,
                r#"{"error":{"message":"Function calling is not enabled for models/gemma-3-27b-it"}}"#
            ),
            Some(UnsupportedCapability::SupportsToolUse)
        );
        assert_eq!(
            detect_explicit_unsupported_parameter(
                400,
                r#"{"error":{"message":"This endpoint does not support tools or tool_choice."}}"#
            ),
            Some(UnsupportedCapability::SupportsToolUse)
        );
        assert_eq!(
            detect_explicit_unsupported_parameter(
                400,
                r#"{"error":{"message":"Unsupported parameter: 'reasoning_effort' is not supported with this model.","param":"reasoning_effort"}}"#
            ),
            Some(UnsupportedCapability::SupportsReasoning)
        );
        assert_eq!(
            detect_explicit_unsupported_parameter(
                400,
                r#"{"error":{"message":"Extended thinking is not supported for this model."}}"#
            ),
            Some(UnsupportedCapability::SupportsReasoning)
        );
    }

    #[test]
    fn generic_400_and_non_400_errors_never_poison_capabilities() {
        // Non-400 status codes must never trigger capability overrides
        assert_eq!(
            detect_explicit_unsupported_parameter(
                429,
                "Unsupported parameter: 'tools' is not supported"
            ),
            None
        );
        assert_eq!(
            detect_explicit_unsupported_parameter(500, "Model does not support response_format"),
            None
        );

        // Transient / caller-side 400 errors
        let transient_400_bodies = [
            r#"{"error":{"message":"We could not parse the JSON body of your request."}}"#,
            r#"{"error":{"message":"Invalid value for 'temperature': must be between 0 and 2."}}"#,
            r#"{"error":{"message":"Unsupported value: 'temperature' does not support 0.7 with model gemini-2.5-flash-thinking.","param":"temperature"}}"#,
            r#"{"error":{"message":"Invalid schema for response_format 'extract': 'additionalProperties' is required to be supplied and to be false."}}"#,
            r#"{"error":{"message":"This model's maximum context length is 32768 tokens."}}"#,
            r#"{"error":{"message":"max_tokens must be greater than thinking.budget_tokens"}}"#,
        ];
        for body in transient_400_bodies {
            assert_eq!(
                detect_explicit_unsupported_parameter(400, body),
                None,
                "generic 400 must not poison capabilities: {body}"
            );
        }
    }

    #[test]
    fn capability_override_ledger_enforces_24h_ttl_and_downgrades_matching_specs() {
        let mut ledger = ModelCapabilityOverrideLedgerV1::default();
        let now = 1_750_000_000_u64;

        let recorded = ledger.record_from_http_error(
            "google-direct/gemma-3-27b-it",
            "google",
            400,
            "Function calling is not supported for models/gemma-3-27b-it",
            now,
        );
        assert_eq!(recorded, Some(UnsupportedCapability::SupportsToolUse));
        assert_eq!(ledger.active_overrides_count(now + 60), 1);

        let mut spec = sample_spec(
            "google-direct/gemma-3-27b-it",
            "google/gemma-3-27b-it",
            ProviderType::GoogleDirect,
            PricingSource::GoogleDirect,
        );
        assert!(ledger.apply_to_spec(&mut spec, now + 3_600));
        assert!(!spec.capabilities.supports_tool_use);
        assert!(!spec.capabilities.supports_native_tools);
        assert!(spec.capabilities.supports_json);
        assert!(!spec.supported_parameters.iter().any(|p| p == "tools"));

        // After 24h TTL expiry, override no longer downgrades fresh specs and prunes cleanly.
        let expired_ts = now + DEFAULT_CAPABILITY_OVERRIDE_TTL_SECS + 1;
        assert_eq!(ledger.active_overrides_count(expired_ts), 0);

        let mut fresh_spec = sample_spec(
            "google-direct/gemma-3-27b-it",
            "google/gemma-3-27b-it",
            ProviderType::GoogleDirect,
            PricingSource::GoogleDirect,
        );
        assert!(!ledger.apply_to_spec(&mut fresh_spec, expired_ts));
        assert!(fresh_spec.capabilities.supports_tool_use);
        assert!(fresh_spec.capabilities.supports_native_tools);

        ledger.prune_expired(expired_ts);
        assert!(ledger.entries.is_empty());
    }

    #[test]
    fn offline_cross_catalog_enrichment_upgrades_direct_specs_from_cached_openrouter_peers() {
        let mut reg = ModelRegistry::default();
        reg.clear();

        // Direct Google model with fallback 131_072 context, missing intelligence_index, and tier-estimated pricing
        let google_direct = sample_spec(
            "google-direct/gemini-2.5-flash",
            "google/gemini-2.5-flash",
            ProviderType::GoogleDirect,
            PricingSource::GoogleDirect,
        );

        // Cached OpenRouter peer sharing canonical_slug `google/gemini-2.5-flash` with live pricing & AA benchmark
        let mut or_google = sample_spec(
            "google/gemini-2.5-flash",
            "google/gemini-2.5-flash",
            ProviderType::OpenRouter,
            PricingSource::OpenRouter,
        );
        or_google.capabilities.max_context = 1_048_576;
        or_google.capabilities.intelligence_index = Some(53.4);
        or_google.cost_per_1k_input = 0.00015;
        or_google.cost_per_1k_output = 0.00060;
        or_google.cost_per_1k = 0.00060;

        // Direct Anthropic model with 0 max_context, None intelligence_index, and Unknown pricing_source
        let mut anthropic_direct = sample_spec(
            "claude-sonnet-4.6",
            "anthropic/claude-sonnet-4.6",
            ProviderType::Anthropic,
            PricingSource::Unknown,
        );
        anthropic_direct.provider = "anthropic".to_string();
        anthropic_direct.capabilities.max_context = 0;
        anthropic_direct.capabilities.intelligence_index = None;
        anthropic_direct.cost_per_1k_input = 0.0;
        anthropic_direct.cost_per_1k_output = 0.0;
        anthropic_direct.cost_per_1k = 0.0;

        let mut or_anthropic = sample_spec(
            "anthropic/claude-sonnet-4.6",
            "anthropic/claude-4.6-sonnet-20260101",
            ProviderType::OpenRouter,
            PricingSource::LiteLLM,
        );
        or_anthropic.provider = "anthropic".to_string();
        or_anthropic.capabilities.max_context = 200_000;
        or_anthropic.capabilities.intelligence_index = Some(58.2);
        or_anthropic.cost_per_1k_input = 0.00300;
        or_anthropic.cost_per_1k_output = 0.01500;
        or_anthropic.cost_per_1k = 0.01500;

        reg.register(google_direct);
        reg.register(or_google);
        reg.register(anthropic_direct);
        reg.register(or_anthropic);

        let enriched = reg.enrich_direct_specs_from_cached_peers();
        assert_eq!(enriched, 2);

        let g = reg
            .get("google-direct/gemini-2.5-flash")
            .expect("google direct spec");
        assert_eq!(g.capabilities.max_context, 1_048_576);
        assert_eq!(g.capabilities.intelligence_index, Some(53.4));
        assert!((g.cost_per_1k_input - 0.00015).abs() < 1e-9);
        assert!((g.cost_per_1k_output - 0.00060).abs() < 1e-9);
        assert_eq!(g.pricing_source, PricingSource::GoogleDirect);

        let a = reg.get("claude-sonnet-4.6").expect("anthropic direct spec");
        assert_eq!(a.capabilities.max_context, 200_000);
        assert_eq!(a.capabilities.intelligence_index, Some(58.2));
        assert!((a.cost_per_1k_input - 0.00300).abs() < 1e-9);
        assert!((a.cost_per_1k_output - 0.01500).abs() < 1e-9);
        assert_eq!(a.pricing_source, PricingSource::AnthropicDirect);
    }

    #[test]
    fn sampling_knobs_and_prose_function_never_false_positive_on_reasoning_or_tools() {
        for body in [
            "'stop' is not supported with reasoning models",
            "Unsupported parameter: 'max_tokens' is not supported with reasoning models; use 'max_completion_tokens'.",
            "Parameter 'logprobs' and 'top_logprobs' are not supported for thinking models.",
            "Parameter 'repetition_penalty' is not supported on this reasoning model.",
            "Parameter 'min_p' is not supported on this reasoning model.",
            "Parameter 'n' > 1 is not supported with reasoning models.",
            "This API function is not supported on the v1beta endpoint.",
        ] {
            assert_eq!(
                detect_explicit_unsupported_parameter(400, body),
                None,
                "must not poison capability for: {body}"
            );
        }

        assert_eq!(
            detect_explicit_unsupported_parameter(
                400,
                "Unsupported parameter: 'function' is not supported by this model."
            ),
            Some(UnsupportedCapability::SupportsToolUse)
        );
    }

    #[test]
    fn direct_provider_override_does_not_cross_poison_openrouter_peer_spec() {
        let mut ledger = ModelCapabilityOverrideLedgerV1::default();
        let now = 1_760_000_000_u64;
        ledger.record_override(
            "google-direct/gemini-2.5-flash",
            "googledirect",
            UnsupportedCapability::SupportsToolUse,
            400,
            "tools are not supported",
            now,
        );

        assert!(ledger.is_overridden(
            "gemini-2.5-flash",
            UnsupportedCapability::SupportsToolUse,
            now + 5
        ));
        assert!(!ledger.is_overridden(
            "openrouter/gemini-2.5-flash",
            UnsupportedCapability::SupportsToolUse,
            now + 5
        ));

        let mut or_spec = sample_spec(
            "google/gemini-2.5-flash",
            "google/gemini-2.5-flash",
            ProviderType::OpenRouter,
            PricingSource::OpenRouter,
        );
        assert!(
            !ledger.apply_to_spec(&mut or_spec, now + 5),
            "direct Google 400 override must not downgrade OpenRouter peer spec"
        );
        assert!(or_spec.capabilities.supports_tool_use);
    }
}
