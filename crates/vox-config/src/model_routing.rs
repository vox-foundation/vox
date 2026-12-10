use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::sync::OnceLock;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct QualityWeightsConfig {
    #[serde(default = "qw_socrates")]
    pub socrates_factuality: f64,
    #[serde(default = "qw_contra")]
    pub contradiction_inverse: f64,
    #[serde(default = "qw_success")]
    pub success_rate: f64,
    #[serde(default = "qw_lat")]
    pub p50_latency_inverse: f64,
    #[serde(default = "qw_cost")]
    pub cost_inverse: f64,
}

fn qw_socrates() -> f64 {
    0.25
}
fn qw_contra() -> f64 {
    0.15
}
fn qw_success() -> f64 {
    0.25
}
fn qw_lat() -> f64 {
    0.15
}
fn qw_cost() -> f64 {
    0.2
}

impl Default for QualityWeightsConfig {
    fn default() -> Self {
        Self {
            socrates_factuality: qw_socrates(),
            contradiction_inverse: qw_contra(),
            success_rate: qw_success(),
            p50_latency_inverse: qw_lat(),
            cost_inverse: qw_cost(),
        }
    }
}

/// Declarative codename-to-canonical-family continuity rule from
/// `contracts/orchestration/model-routing.v1.yaml`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct FamilyContinuityRule {
    pub vendor: String,
    #[serde(default)]
    pub match_tokens: Vec<String>,
    pub target_family_name: String,
    #[serde(default)]
    pub codename_generation: Vec<u32>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ModelRoutingConfig {
    #[serde(default)]
    pub quality_weights: QualityWeightsConfig,
    #[serde(default)]
    pub latency_bands: LatencyBands,
    #[serde(default)]
    pub exploration: ExplorationConfig,
    #[serde(default)]
    pub safety: SafetyConfig,
    #[serde(default)]
    pub premium_alias: HashMap<String, String>,
    #[serde(default)]
    pub family_continuities: Vec<FamilyContinuityRule>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LatencyBands {
    pub excellent_ms: f64,
    pub poor_ms: f64,
}

impl Default for LatencyBands {
    fn default() -> Self {
        Self {
            excellent_ms: 500.0,
            poor_ms: 8000.0,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExplorationConfig {
    pub budget_usd_per_day: f64,
}

impl Default for ExplorationConfig {
    fn default() -> Self {
        Self {
            budget_usd_per_day: 50.0,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SafetyConfig {
    pub max_cost_usd_per_request: f64,
}

impl Default for SafetyConfig {
    fn default() -> Self {
        Self {
            max_cost_usd_per_request: 5.0,
        }
    }
}

// Load the embedded YAML
pub fn load_model_routing_config() -> ModelRoutingConfig {
    let yaml = include_str!("../../../contracts/orchestration/model-routing.v1.yaml");
    let mut cfg: ModelRoutingConfig = serde_yaml::from_str(yaml).unwrap_or_else(|e| {
        tracing::error!("Failed to parse model-routing.v1.yaml: {}", e);
        // Return default values as fallback
        ModelRoutingConfig {
            quality_weights: QualityWeightsConfig::default(),
            latency_bands: LatencyBands::default(),
            exploration: ExplorationConfig::default(),
            safety: SafetyConfig::default(),
            premium_alias: HashMap::new(),
            family_continuities: Vec::new(),
        }
    });

    // Task 14: premium_alias targets live in model-defaults.v1.yaml (`premium_*`
    // roles), not in either YAML here.
    cfg.premium_alias = contract_premium_aliases();
    cfg
}

fn contract_premium_aliases() -> HashMap<String, String> {
    crate::model_defaults::premium_aliases()
        .map(|(alias, model)| (alias.to_string(), model.to_string()))
        .collect()
}

/// Minimal projection of `contracts/orchestration/model-pins.v1.yaml` —
/// only the fields the runtime needs today (premium_alias).
/// Other fields (classifier, version_pins, retired_ids, council_signoff) are
/// consumed by tools at audit time, not the runtime selector.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ModelPinsConfig {
    #[serde(default)]
    pub premium_alias: HashMap<String, String>,
    #[serde(default)]
    pub retired_ids: Vec<String>,
    #[serde(default)]
    pub retired_migrations: BTreeMap<String, String>,
    #[serde(default)]
    pub classifier: ClassifierPinConfig,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ClassifierPinConfig {
    #[serde(default)]
    pub primary: Option<String>,
    #[serde(default)]
    pub fallback: Option<String>,
    #[serde(default)]
    pub promotion_thresholds: PromotionThresholds,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PromotionThresholds {
    #[serde(default = "default_min_successful_calls")]
    pub min_successful_calls: u32,
    #[serde(default = "default_max_p50_latency_multiple")]
    pub max_p50_latency_multiple: f64,
    #[serde(default = "default_min_classifier_confidence")]
    pub min_classifier_confidence: f32,
}

impl Default for PromotionThresholds {
    fn default() -> Self {
        Self {
            min_successful_calls: default_min_successful_calls(),
            max_p50_latency_multiple: default_max_p50_latency_multiple(),
            min_classifier_confidence: default_min_classifier_confidence(),
        }
    }
}

fn default_min_successful_calls() -> u32 {
    30
}
fn default_max_p50_latency_multiple() -> f64 {
    2.0
}
fn default_min_classifier_confidence() -> f32 {
    0.70
}

/// Load `contracts/orchestration/model-pins.v1.yaml` — the council-reviewed
/// SSOT for premium aliases, version pins, retired slugs, and classifier configuration.
/// Returns `None` if the file is missing or unparseable (callers fall back
/// to `model-routing.v1.yaml`).
pub fn load_model_pins_config() -> Option<ModelPinsConfig> {
    let yaml = include_str!("../../../contracts/orchestration/model-pins.v1.yaml");
    match serde_yaml::from_str::<ModelPinsConfig>(yaml) {
        Ok(mut cfg) => {
            // Task 14: model ids come from model-defaults.v1.yaml.
            cfg.premium_alias = contract_premium_aliases();
            cfg.classifier.primary = Some(crate::model_defaults::CLASSIFIER_PRIMARY.to_string());
            cfg.classifier.fallback = Some(crate::model_defaults::CLASSIFIER_FALLBACK.to_string());
            Some(cfg)
        }
        Err(e) => {
            tracing::warn!("Failed to parse model-pins.v1.yaml: {e}");
            None
        }
    }
}

struct RetiredModelIndex {
    retired_exact: HashSet<String>,
    retired_bare: HashMap<String, String>,
    exact_migrations: HashMap<String, String>,
}

/// Canonical one-way version-punctuation normalizer (`digit.digit` -> `digit-digit`) so
/// slugs with mixed `2.5` and `05-20` separators match identically regardless of whether
/// callers write `2.5` or `2-5`.
fn normalize_digit_separators(slug: &str) -> String {
    let chars: Vec<char> = slug.chars().collect();
    let mut out = String::with_capacity(slug.len());
    for (i, ch) in chars.iter().copied().enumerate() {
        if i > 0
            && i + 1 < chars.len()
            && chars[i - 1].is_ascii_digit()
            && chars[i + 1].is_ascii_digit()
            && ch == '.'
        {
            out.push('-');
        } else {
            out.push(ch);
        }
    }
    out
}

fn is_local_provider_name(provider: &str) -> bool {
    matches!(
        provider,
        "ollama"
            | "voxlocal"
            | "vox_local"
            | "vox-local"
            | "populi_local"
            | "populimesh"
            | "omlx"
            | "omlx_local"
    )
}

fn has_local_model_prefix(clean_lower: &str) -> bool {
    [
        "ollama/",
        "ollama:",
        "vox-local/",
        "voxlocal/",
        "omlx/",
        "omlx:",
        "mens/",
    ]
    .iter()
    .any(|p| clean_lower.starts_with(p))
}

fn retired_model_index() -> &'static RetiredModelIndex {
    static INDEX: OnceLock<RetiredModelIndex> = OnceLock::new();
    INDEX.get_or_init(|| {
        let pins = load_model_pins_config().unwrap_or_default();
        let mut retired_exact: HashSet<String> = HashSet::new();
        let mut retired_bare: HashMap<String, String> = HashMap::new();
        let mut exact_migrations: HashMap<String, String> = HashMap::new();

        for id in &pins.retired_ids {
            let low = id.trim().to_ascii_lowercase();
            if low.is_empty() {
                continue;
            }
            let clean = low.strip_prefix('~').unwrap_or(&low);
            retired_exact.insert(low.clone());
            retired_exact.insert(clean.to_string());
            retired_exact.insert(normalize_digit_separators(clean));
            let bare = clean.split_once('/').map_or(clean, |(_, b)| b);
            retired_bare.entry(bare.to_string()).or_default();
            retired_bare
                .entry(normalize_digit_separators(bare))
                .or_default();
        }

        for (raw_k, raw_v) in &pins.retired_migrations {
            let k_low = raw_k.trim().to_ascii_lowercase();
            let v = raw_v.trim().to_string();
            if k_low.is_empty() || v.is_empty() {
                continue;
            }
            let clean = k_low.strip_prefix('~').unwrap_or(&k_low);
            retired_exact.insert(k_low.clone());
            retired_exact.insert(clean.to_string());
            retired_exact.insert(normalize_digit_separators(clean));
            exact_migrations.insert(k_low.clone(), v.clone());
            exact_migrations.insert(clean.to_string(), v.clone());
            exact_migrations
                .entry(normalize_digit_separators(clean))
                .or_insert_with(|| v.clone());

            if !clean.starts_with("models/") && !clean.starts_with("google-direct/") {
                let bare = clean.split_once('/').map_or(clean, |(_, b)| b);
                if clean.contains('/') || !retired_bare.get(bare).is_some_and(|s| !s.is_empty()) {
                    retired_bare.insert(bare.to_string(), v.clone());
                    retired_bare
                        .entry(normalize_digit_separators(bare))
                        .or_insert_with(|| v.clone());
                }
            }
        }

        RetiredModelIndex {
            retired_exact,
            retired_bare,
            exact_migrations,
        }
    })
}

/// True when `raw` matches a retired/404 model identifier in `model-pins.v1.yaml`,
/// normalized across `~`, `models/`, `google-direct/`, `anthropic-direct/`, `openai-direct/`,
/// `vendor/`, and bare direct-provider model slugs while preserving `:free` tier specificity
/// and leaving local-provider (`ollama/`, `vox-local/`, `omlx/`, `mens/`) tags untouched.
#[must_use]
pub fn is_retired_model_id(raw: &str) -> bool {
    let trimmed = raw.trim().to_ascii_lowercase();
    if trimmed.is_empty() {
        return false;
    }
    let clean = trimmed.strip_prefix('~').unwrap_or(&trimmed);
    if has_local_model_prefix(clean) {
        return false;
    }
    let norm_clean = normalize_digit_separators(clean);
    let idx = retired_model_index();
    if idx.retired_exact.contains(&trimmed)
        || idx.retired_exact.contains(clean)
        || idx.retired_exact.contains(&norm_clean)
    {
        return true;
    }
    let bare = clean.split_once('/').map_or(clean, |(_, b)| b);
    let norm_bare = normalize_digit_separators(bare);
    idx.retired_bare.contains_key(bare) || idx.retired_bare.contains_key(&norm_bare)
}

pub(crate) fn to_google_direct_bare(target: &str) -> String {
    if target == crate::model_defaults::VISUAL_REVIEW[1] {
        return crate::model_defaults::GEMINI_DIRECT_PRO.to_string();
    }
    if target == crate::model_defaults::GEMINI_OPENROUTER {
        return crate::model_defaults::GEMINI_DIRECT_FLASH.to_string();
    }
    ["models/", "google-direct/", "~google/", "google/"]
        .iter()
        .find_map(|p| target.strip_prefix(p))
        .unwrap_or(target)
        .to_string()
}

pub(crate) fn to_anthropic_direct_bare(target: &str) -> String {
    if target == crate::model_defaults::CODE_REVIEW {
        return crate::model_defaults::ANTHROPIC_DIRECT.to_string();
    }
    if target == crate::model_defaults::VISUAL_REVIEW_ESCALATION {
        return crate::model_defaults::ANTHROPIC_DIRECT_OPUS.to_string();
    }
    if target == crate::model_defaults::CLASSIFIER_PRIMARY {
        return crate::model_defaults::ANTHROPIC_DIRECT_HAIKU.to_string();
    }
    ["anthropic-direct/", "~anthropic/", "anthropic/"]
        .iter()
        .find_map(|p| target.strip_prefix(p))
        .unwrap_or(target)
        .replace('.', "-")
}

pub(crate) fn to_openai_direct_bare(target: &str) -> String {
    if target == crate::model_defaults::PREMIUM_PLANNING {
        return crate::model_defaults::OPENAI_DIRECT_PRO.to_string();
    }
    ["openai-direct/", "~openai/", "openai/"]
        .iter()
        .find_map(|p| target.strip_prefix(p))
        .unwrap_or(target)
        .to_string()
}

pub(crate) fn to_mistral_direct_bare(target: &str, original_clean: &str) -> Option<String> {
    if let Some(rest) = target
        .strip_prefix("mistralai/")
        .or_else(|| target.strip_prefix("mistral/"))
        .or_else(|| target.strip_prefix("mistral-direct/"))
    {
        return Some(rest.to_string());
    }
    if original_clean.contains("mistral") || original_clean.contains("mixtral") {
        return Some(crate::model_defaults::MISTRAL_DIRECT.to_string());
    }
    None
}

/// Migrate a retired model slug to its active successor, preserving direct-provider
/// dialect prefixes (`models/`, `google-direct/`, `anthropic-direct/`, `openai-direct/`,
/// bare `gemini-*`) or explicit `provider` target (`Some("gemini")`, `Some("anthropic")`,
/// `Some("openai")`, `Some("mistral")`). Local providers (`ollama`, `voxlocal`, `omlx`)
/// are never rewritten. Returns `None` when `raw` is not retired or has no valid migration
/// on `provider`.
#[must_use]
pub fn migrate_retired_model_id_for_provider(provider: Option<&str>, raw: &str) -> Option<String> {
    let prov_low = provider.map(|p| p.trim().to_ascii_lowercase());
    if prov_low.as_deref().is_some_and(is_local_provider_name) {
        return None;
    }
    let trimmed = raw.trim();
    if trimmed.is_empty() || !is_retired_model_id(trimmed) {
        return None;
    }
    let low = trimmed.to_ascii_lowercase();
    let clean = low.strip_prefix('~').unwrap_or(&low);
    if has_local_model_prefix(clean) {
        return None;
    }
    let norm_clean = normalize_digit_separators(clean);
    let bare = clean.split_once('/').map_or(clean, |(_, b)| b);
    let norm_bare = normalize_digit_separators(bare);
    let idx = retired_model_index();

    let exact_target = idx
        .exact_migrations
        .get(&low)
        .or_else(|| idx.exact_migrations.get(clean))
        .or_else(|| idx.exact_migrations.get(&norm_clean))
        .filter(|s| !s.is_empty());
    let bare_target = idx
        .retired_bare
        .get(bare)
        .filter(|s| !s.is_empty())
        .or_else(|| idx.retired_bare.get(&norm_bare).filter(|s| !s.is_empty()));

    // Prefer exact vendor-qualified migration first; for `models/*` / `google-direct/*` entries
    // whose exact target is already in `models/*` dialect, `bare_target` holds the OpenRouter
    // `vendor/slug` canonical target when needed for cross-provider translation.
    let openrouter_target = match exact_target {
        Some(ex) if !ex.starts_with("models/") && !ex.starts_with("google-direct/") => ex,
        Some(ex) => bare_target.unwrap_or(ex),
        None => bare_target?,
    };

    if clean.starts_with("models/") {
        return Some(format!(
            "models/{}",
            to_google_direct_bare(openrouter_target)
        ));
    }
    if clean.starts_with("google-direct/") {
        return Some(format!(
            "google-direct/{}",
            to_google_direct_bare(openrouter_target)
        ));
    }
    if prov_low.as_deref() == Some("gemini")
        || (!clean.contains('/') && clean.starts_with("gemini-"))
    {
        return Some(to_google_direct_bare(openrouter_target));
    }
    if clean.starts_with("anthropic-direct/") {
        return Some(format!(
            "anthropic-direct/{}",
            to_anthropic_direct_bare(openrouter_target)
        ));
    }
    if prov_low.as_deref() == Some("anthropic") {
        return Some(to_anthropic_direct_bare(openrouter_target));
    }
    if clean.starts_with("openai-direct/") {
        return Some(format!(
            "openai-direct/{}",
            to_openai_direct_bare(openrouter_target)
        ));
    }
    if prov_low.as_deref() == Some("openai") {
        return Some(to_openai_direct_bare(openrouter_target));
    }
    if clean.starts_with("mistral-direct/") {
        return to_mistral_direct_bare(openrouter_target, clean)
            .map(|b| format!("mistral-direct/{b}"));
    }
    if prov_low.as_deref() == Some("mistral") {
        return to_mistral_direct_bare(openrouter_target, clean);
    }

    let resolved = idx
        .exact_migrations
        .get(&low)
        .or_else(|| idx.exact_migrations.get(clean))
        .or_else(|| idx.exact_migrations.get(&norm_clean))
        .unwrap_or(openrouter_target);

    // Never emit an OpenRouter-only `~vendor/*` alias to a non-OpenRouter direct provider.
    if prov_low
        .as_deref()
        .is_some_and(|p| !p.is_empty() && p != "openrouter")
        && resolved.starts_with('~')
    {
        return None;
    }

    Some(resolved.clone())
}

/// Fast normalized lookup helper that upgrades a retired/404 model ID to its active
/// replacement while preserving direct-provider dialect prefixes (`models/`,
/// `google-direct/`, bare `gemini-*`, or OpenRouter `vendor/*`).
#[must_use]
pub fn migrate_retired_model_id(raw: &str) -> Option<String> {
    migrate_retired_model_id_for_provider(None, raw)
}

/// Migrate `raw` if retired, emitting a structured `tracing::warn!` diagnostic naming `source`.
#[must_use]
pub fn warn_and_migrate_retired_model(raw: &str, source: &str) -> String {
    warn_and_migrate_retired_model_for_provider(None, raw, source)
}

/// Provider-aware variant of [`warn_and_migrate_retired_model`].
#[must_use]
pub fn warn_and_migrate_retired_model_for_provider(
    provider: Option<&str>,
    raw: &str,
    source: &str,
) -> String {
    if let Some(replacement) = migrate_retired_model_id_for_provider(provider, raw) {
        tracing::warn!(
            target: "vox_config::model_routing",
            retired_model = %raw.trim(),
            replacement_model = %replacement,
            provider = provider.unwrap_or("auto"),
            source = %source,
            "transparently migrated retired model ID to active endpoint"
        );
        replacement
    } else {
        raw.trim().to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn routing_premium_alias_comes_from_the_defaults_contract() {
        let cfg = load_model_routing_config();
        let want: HashMap<String, String> = crate::model_defaults::premium_aliases()
            .map(|(a, m)| (a.to_string(), m.to_string()))
            .collect();
        assert!(!want.is_empty());
        assert_eq!(cfg.premium_alias, want);
    }

    #[test]
    fn pins_take_premium_alias_and_classifier_from_the_contract() {
        let pins = load_model_pins_config().expect("pins parse");
        assert_eq!(
            pins.premium_alias,
            load_model_routing_config().premium_alias
        );
        assert_eq!(
            pins.classifier.primary.as_deref(),
            Some(crate::model_defaults::CLASSIFIER_PRIMARY)
        );
        assert_eq!(
            pins.classifier.fallback.as_deref(),
            Some(crate::model_defaults::CLASSIFIER_FALLBACK)
        );
    }

    #[test]
    fn retired_model_detection_normalizes_prefixes_and_preserves_free_tier_specificity() {
        for retired in [
            "google/gemini-4-argon",
            "models/gemini-4-argon",
            "google-direct/gemini-4-argon",
            "gemini-4-argon",
            "google/gemini-2.5-pro",
            "models/gemini-2.5-pro",
            "gemini-2.5-pro",
            "google/gemini-2.5-flash",
            "models/gemini-2.5-flash",
            "gemini-2.5-flash",
            "google/gemini-2.0-flash-lite",
            "gemini-2.0-flash-lite",
            "anthropic/claude-3-5-sonnet",
            "anthropic/claude-3.5-sonnet",
            "anthropic/claude-3-7-sonnet",
            "anthropic/claude-3.7-sonnet",
            "anthropic-direct/claude-3-7-sonnet-20250219",
            "claude-mythos-preview-20260407",
            "openai/gpt-4-turbo",
            "openai/gpt-5-image-mini",
            "recraft/recraft-v4.1-flash-v2:free",
            "minimax/minimax-m2.5:free",
        ] {
            assert!(
                is_retired_model_id(retired),
                "expected {retired} to be detected as retired"
            );
        }

        for active in [
            "google/gemini-4-carbon",
            "models/gemini-4-carbon",
            "gemini-4-carbon",
            "google/gemini-4-neon",
            "google/gemini-3.8-flash",
            "google/gemini-3.5-flash-lite",
            "~google/gemini-pro-latest",
            "~anthropic/claude-sonnet-latest",
            "recraft/recraft-v4.1-flash-v2",
            "openrouter/free",
        ] {
            assert!(
                !is_retired_model_id(active),
                "expected {active} to remain active (not retired)"
            );
        }
    }

    #[test]
    fn migrate_retired_model_id_preserves_provider_dialects() {
        assert_eq!(
            migrate_retired_model_id("models/gemini-4-argon").as_deref(),
            Some("models/gemini-4-carbon")
        );
        assert_eq!(
            migrate_retired_model_id("google-direct/gemini-4-argon").as_deref(),
            Some("google-direct/gemini-4-carbon")
        );
        assert_eq!(
            migrate_retired_model_id("gemini-4-argon").as_deref(),
            Some("gemini-4-carbon")
        );
        assert_eq!(
            migrate_retired_model_id("gemini-2.5-pro").as_deref(),
            Some("gemini-4-carbon")
        );
        assert_eq!(
            migrate_retired_model_id("models/gemini-2.5-flash").as_deref(),
            Some("models/gemini-3.8-flash")
        );
        assert_eq!(
            migrate_retired_model_id("gemini-2.5-flash").as_deref(),
            Some("gemini-3.8-flash")
        );
        assert_eq!(
            migrate_retired_model_id("gemini-2.0-flash-lite").as_deref(),
            Some("gemini-3.5-flash-lite")
        );
        assert_eq!(
            migrate_retired_model_id("google/gemini-4-argon").as_deref(),
            Some("~google/gemini-pro-latest")
        );
        assert_eq!(
            migrate_retired_model_id("google/gemini-2.5-pro").as_deref(),
            Some("~google/gemini-pro-latest")
        );
        assert_eq!(
            migrate_retired_model_id("google/gemini-2.5-flash").as_deref(),
            Some("~google/gemini-flash-latest")
        );
        assert_eq!(
            migrate_retired_model_id("google/gemini-2.0-flash-lite").as_deref(),
            Some("google/gemini-3.5-flash-lite")
        );
        assert_eq!(
            migrate_retired_model_id("anthropic/claude-3-5-sonnet").as_deref(),
            Some("~anthropic/claude-sonnet-latest")
        );
        assert_eq!(
            migrate_retired_model_id("anthropic/claude-3.7-sonnet").as_deref(),
            Some("~anthropic/claude-sonnet-latest")
        );
        assert_eq!(
            migrate_retired_model_id_for_provider(Some("anthropic"), "claude-3-7-sonnet-20250219")
                .as_deref(),
            Some("claude-sonnet-5-5")
        );
        assert_eq!(
            migrate_retired_model_id("openai/gpt-4-turbo").as_deref(),
            Some("~openai/gpt-astra-latest")
        );
        assert_eq!(
            migrate_retired_model_id("recraft/recraft-v4.1-flash-v2:free").as_deref(),
            Some("recraft/recraft-v4.1-flash-v2")
        );
        assert_eq!(
            migrate_retired_model_id("openai-direct/gpt-4-turbo").as_deref(),
            Some("openai-direct/gpt-6-astra")
        );
        assert_eq!(
            crate::inference::native_model_id("openai", "openai-direct/gpt-4-turbo"),
            "gpt-6-astra"
        );
        // Mixed `2.5` / `2-5` and `05-20` date separators both resolve identically via one-way normalization.
        assert_eq!(
            migrate_retired_model_id("google/gemini-2.5-flash-preview-05-20").as_deref(),
            Some("~google/gemini-flash-latest")
        );
        assert_eq!(
            migrate_retired_model_id("google/gemini-2-5-flash-preview-05-20").as_deref(),
            Some("~google/gemini-flash-latest")
        );
        // Direct Gemini translation aligns between `migrate_retired_model_id` and `native_model_id`.
        assert_eq!(
            crate::inference::native_model_id("gemini", "~google/gemini-flash-latest"),
            crate::model_defaults::GEMINI_DIRECT_FLASH
        );
        assert_eq!(
            crate::inference::native_model_id("gemini", "gemini-2.5-flash"),
            crate::model_defaults::GEMINI_DIRECT_FLASH
        );
        // Local providers (`ollama`, `voxlocal`, `omlx`) must never rewrite local model tags.
        for local_prov in ["ollama", "voxlocal", "omlx"] {
            assert_eq!(
                migrate_retired_model_id_for_provider(
                    Some(local_prov),
                    "qwen-2.5-coder-32b-instruct"
                ),
                None,
                "{local_prov} must leave local tags untouched"
            );
        }
        assert!(!is_retired_model_id("ollama/qwen-2.5-coder-32b-instruct"));
        assert_eq!(
            migrate_retired_model_id("ollama/qwen-2.5-coder-32b-instruct"),
            None
        );
        // Direct `mistral` migrates retired Mixtral slugs to a valid bare Mistral direct slug, never `~deepseek/...`.
        assert_eq!(
            migrate_retired_model_id_for_provider(
                Some("mistral"),
                "mistralai/mixtral-8x7b-instruct-v0.1"
            )
            .as_deref(),
            Some(crate::model_defaults::MISTRAL_DIRECT)
        );
        assert_eq!(
            crate::inference::native_model_id("mistral", "mistralai/mixtral-8x7b-instruct-v0.1"),
            crate::model_defaults::MISTRAL_DIRECT
        );
        assert_eq!(migrate_retired_model_id("google/gemini-4-carbon"), None);
    }
}
