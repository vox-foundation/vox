use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use super::spec::{ModelSpec, ProviderType};

pub const MIN_404_REFRESH_COOLDOWN_SECS: u64 = 900;
pub const DEFAULT_TOMBSTONE_TTL_SECS: u64 = 7 * 86_400;
pub const MODEL_TOMBSTONES_PREF_KEY: &str = "model_deprecation_tombstones_v1";

static ATOMIC_CACHE_TMP_SEQ: AtomicU64 = AtomicU64::new(1);

/// Atomically write `bytes` to `path` via a `create_new` sibling temp file + `rename` (`SEC-05`).
///
/// Prevents partial/corrupt JSON reads under concurrency and prevents symlink-target clobbering
/// (POSIX `rename` replaces the directory entry at `path` rather than following a symlink).
pub(crate) fn atomic_write_bytes(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    if let Some(parent) = path.parent()
        && !parent.as_os_str().is_empty()
    {
        std::fs::create_dir_all(parent)?;
    }
    let pid = std::process::id();
    let seq = ATOMIC_CACHE_TMP_SEQ.fetch_add(1, Ordering::Relaxed);
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos() as u64)
        .unwrap_or(0);
    let nonce = nanos ^ seq.wrapping_mul(0x9E37_79B9_7F4A_7C15);
    let file_name = path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("cache.json");
    let tmp_path = path.with_file_name(format!(".{file_name}.{pid}.{nonce}.tmp"));

    let write_res = (|| -> std::io::Result<()> {
        use std::io::Write;
        let mut file = std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&tmp_path)?;
        file.write_all(bytes)?;
        file.sync_all()?;
        Ok(())
    })();
    if let Err(e) = write_res {
        let _ = std::fs::remove_file(&tmp_path);
        return Err(e);
    }
    if let Err(e) = std::fs::rename(&tmp_path, path) {
        let _ = std::fs::remove_file(&tmp_path);
        return Err(e);
    }
    Ok(())
}

/// Normalize a free-form provider label into a canonical provider scope tag (`WR-01`).
pub(crate) fn normalize_provider_tag(provider: &str) -> Option<String> {
    let cleaned: String = provider
        .trim()
        .to_ascii_lowercase()
        .chars()
        .filter(|c| c.is_ascii_alphanumeric())
        .collect();
    if cleaned.is_empty() {
        return None;
    }
    let canonical = match cleaned.as_str() {
        "google" | "googledirect" | "gemini" | "geminidirect" => "google",
        "anthropic" | "anthropicdirect" => "anthropic",
        "openrouter" => "openrouter",
        "ollama" => "ollama",
        "voxlocal" => "voxlocal",
        "omlx" | "omlxlocal" => "omlx",
        "populimesh" | "mens" => "mens",
        "huggingface" | "huggingfacerouter" => "huggingface",
        "groq" => "groq",
        "cerebras" => "cerebras",
        "mistral" => "mistral",
        "deepseek" => "deepseek",
        "sambanova" => "sambanova",
        other => return Some(other.to_string()),
    };
    Some(canonical.to_string())
}

pub(crate) fn spec_provider_tag(provider_type: &ProviderType) -> Option<&'static str> {
    match provider_type {
        ProviderType::GoogleDirect => Some("google"),
        ProviderType::Anthropic => Some("anthropic"),
        ProviderType::OpenRouter => Some("openrouter"),
        ProviderType::Ollama => Some("ollama"),
        ProviderType::VoxLocal => Some("voxlocal"),
        ProviderType::OmlxLocal => Some("omlx"),
        ProviderType::PopuliMesh => Some("mens"),
        ProviderType::HuggingFaceRouter => Some("huggingface"),
        ProviderType::Groq => Some("groq"),
        ProviderType::Cerebras => Some("cerebras"),
        ProviderType::Mistral => Some("mistral"),
        ProviderType::DeepSeek => Some("deepseek"),
        ProviderType::SambaNova => Some("sambanova"),
        ProviderType::Custom(_) => None,
    }
}

/// True when a stored entry `(entry_provider, entry_model_id)` applies to `query_model_id`
/// without cross-poisoning a conflicting explicit provider prefix (`WR-01`).
pub(crate) fn entry_matches_model_id(
    entry_provider: &str,
    entry_model_id: &str,
    query_model_id: &str,
) -> bool {
    if canonical_tombstone_key(entry_model_id) != canonical_tombstone_key(query_model_id) {
        return false;
    }
    let q_trimmed = query_model_id.trim().to_ascii_lowercase();
    let Some((raw_prefix, _rest)) = q_trimmed.split_once('/') else {
        // Bare slug query has no conflicting provider prefix.
        return true;
    };
    let Some(ep) = normalize_provider_tag(entry_provider) else {
        return true;
    };
    let query_is_explicit_direct = matches!(
        raw_prefix,
        "models" | "google-direct" | "anthropic-direct" | "vox-local" | "voxlocal"
    );
    let query_tag = if raw_prefix == "models" {
        Some("google".to_string())
    } else {
        normalize_provider_tag(raw_prefix)
    };
    let Some(qp) = query_tag else {
        return true;
    };

    if ep == "openrouter" {
        if query_is_explicit_direct {
            return false;
        }
        if qp == "openrouter" {
            return true;
        }
        let e_trimmed = entry_model_id.trim().to_ascii_lowercase();
        if let Some((e_pref, _)) = e_trimmed.split_once('/')
            && e_pref != "openrouter"
            && let Some(e_vendor) = normalize_provider_tag(e_pref)
        {
            return e_vendor == qp;
        }
        return true;
    }

    qp == ep
}

/// True when a stored entry `(entry_provider, entry_model_id)` applies to `spec`, enforcing
/// `spec.provider_type` isolation so direct-provider entries never poison OpenRouter specs
/// sharing a `vendor/<slug>` canonical slug (and vice versa) (`WR-01`).
pub(crate) fn entry_matches_spec(
    entry_provider: &str,
    entry_model_id: &str,
    spec: &ModelSpec,
) -> bool {
    let entry_slug = canonical_tombstone_key(entry_model_id);
    let id_matches = canonical_tombstone_key(&spec.id) == entry_slug;
    let slug_matches = !spec.canonical_slug.trim().is_empty()
        && canonical_tombstone_key(&spec.canonical_slug) == entry_slug;
    if !id_matches && !slug_matches {
        return false;
    }
    if let (Some(ep), Some(sp)) = (
        normalize_provider_tag(entry_provider),
        spec_provider_tag(&spec.provider_type),
    ) {
        if ep != sp {
            return false;
        }
        if ep == "openrouter" {
            return entry_matches_model_id(entry_provider, entry_model_id, &spec.id)
                || (!spec.canonical_slug.trim().is_empty()
                    && entry_matches_model_id(
                        entry_provider,
                        entry_model_id,
                        &spec.canonical_slug,
                    ));
        }
        return true;
    }
    entry_matches_model_id(entry_provider, entry_model_id, &spec.id)
        || (!spec.canonical_slug.trim().is_empty()
            && entry_matches_model_id(entry_provider, entry_model_id, &spec.canonical_slug))
}

/// A recorded deprecation tombstone for a model ID that returned HTTP 404 or a deprecation error.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ModelDeprecationTombstoneV1 {
    pub model_id: String,
    pub provider: String,
    pub http_status: u16,
    pub message: String,
    pub replacement_hint: Option<String>,
    pub observed_at_unix: u64,
    pub expires_at_unix: u64,
}

/// Ledger tracking deprecated / 404'd models and cooldown timestamps for catalog refreshes.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ModelTombstoneLedgerV1 {
    pub version: u32,
    pub last_404_refresh_unix: u64,
    pub entries: HashMap<String, ModelDeprecationTombstoneV1>,
}

impl Default for ModelTombstoneLedgerV1 {
    fn default() -> Self {
        Self {
            version: 1,
            last_404_refresh_unix: 0,
            entries: HashMap::new(),
        }
    }
}

/// Normalizes model ID strings into bare slugs lowercase without `models/` or `<provider>/` prefixes.
pub fn canonical_tombstone_key(id: &str) -> String {
    let lower = id.trim().to_ascii_lowercase();
    let without_models = lower.strip_prefix("models/").unwrap_or(&lower);
    let stripped = without_models
        .rsplit_once('/')
        .map_or(without_models, |(_, slug)| slug);
    stripped.to_string()
}

/// Extracts a replacement model slug from an error body message (e.g. Google's 404 deprecation text).
/// Looks for `"models/<slug>"` after `"use models/"` or `"update your code to use models/"`.
pub fn extract_replacement_model_hint(body: &str) -> Option<String> {
    const PATTERNS: &[&str] = &["update your code to use models/", "use models/"];

    for pattern in PATTERNS {
        if let Some(pos) = body.find(pattern) {
            let rest = &body[pos + pattern.len()..];
            // Extract until end of token / whitespace / quote / paren, then strip trailing period
            let slug = rest
                .split(|c: char| {
                    c.is_whitespace()
                        || c == '"'
                        || c == '\''
                        || c == ')'
                        || c == ']'
                        || c == ','
                        || c == '`'
                })
                .next()
                .unwrap_or("")
                .trim()
                .trim_end_matches('.');
            if !slug.is_empty() {
                return Some(canonical_tombstone_key(slug));
            }
        }
    }
    None
}

impl ModelTombstoneLedgerV1 {
    pub fn default_cache_path() -> PathBuf {
        vox_config::paths::dot_vox_user_dir()
            .join("cache")
            .join("model-tombstones.v1.json")
    }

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

    /// Records a tombstone entry for `model_id`. Returns the extracted replacement hint if any.
    pub fn record_tombstone(
        &mut self,
        model_id: &str,
        provider: &str,
        status: u16,
        body: &str,
        now_unix: u64,
    ) -> Option<String> {
        let slug = canonical_tombstone_key(model_id);
        let key = match normalize_provider_tag(provider) {
            Some(p) => format!("{p}::{slug}"),
            None => slug,
        };
        let replacement_hint = extract_replacement_model_hint(body);
        let tombstone = ModelDeprecationTombstoneV1 {
            model_id: model_id.to_string(),
            provider: provider.to_string(),
            http_status: status,
            message: body.chars().take(500).collect(),
            replacement_hint: replacement_hint.clone(),
            observed_at_unix: now_unix,
            expires_at_unix: now_unix.saturating_add(DEFAULT_TOMBSTONE_TTL_SECS),
        };
        self.entries.insert(key, tombstone);
        replacement_hint
    }

    /// Checks if `model_id` is currently tombstoned and unexpired for a compatible provider scope.
    pub fn is_tombstoned(&self, model_id: &str, now_unix: u64) -> bool {
        self.entries.values().any(|entry| {
            entry.expires_at_unix > now_unix
                && entry_matches_model_id(&entry.provider, &entry.model_id, model_id)
        })
    }

    /// Checks if `spec` is currently tombstoned and unexpired, respecting `spec.provider_type`.
    #[must_use]
    pub fn is_tombstoned_for_spec(&self, spec: &ModelSpec, now_unix: u64) -> bool {
        self.entries.values().any(|entry| {
            entry.expires_at_unix > now_unix
                && entry_matches_spec(&entry.provider, &entry.model_id, spec)
        })
    }

    /// True if `spec` matches at least one expired tombstone entry and no active tombstone entries.
    #[must_use]
    pub fn has_only_expired_tombstone_for_spec(&self, spec: &ModelSpec, now_unix: u64) -> bool {
        !self.is_tombstoned_for_spec(spec, now_unix)
            && self.entries.values().any(|entry| {
                entry.expires_at_unix <= now_unix
                    && entry_matches_spec(&entry.provider, &entry.model_id, spec)
            })
    }

    /// Prunes expired tombstone entries.
    pub fn prune_expired(&mut self, now_unix: u64) {
        self.entries
            .retain(|_, entry| entry.expires_at_unix > now_unix);
    }

    /// Returns true if enough time has passed since `last_404_refresh_unix` (>= 900s).
    pub fn can_trigger_404_refresh(&self, now_unix: u64) -> bool {
        now_unix.saturating_sub(self.last_404_refresh_unix) >= MIN_404_REFRESH_COOLDOWN_SECS
    }

    /// Marks that a 404 refresh was triggered now.
    pub fn mark_404_refresh(&mut self, now_unix: u64) {
        self.last_404_refresh_unix = now_unix;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_canonical_tombstone_key() {
        assert_eq!(
            canonical_tombstone_key("models/gemini-2.0-flash"),
            "gemini-2.0-flash"
        );
        assert_eq!(
            canonical_tombstone_key("google-direct/gemini-2.0-flash"),
            "gemini-2.0-flash"
        );
        assert_eq!(
            canonical_tombstone_key("google/gemini-2.0-flash"),
            "gemini-2.0-flash"
        );
        assert_eq!(
            canonical_tombstone_key("gemini-2.0-flash"),
            "gemini-2.0-flash"
        );
        assert_eq!(
            canonical_tombstone_key("Google/Gemini-2.0-Flash"),
            "gemini-2.0-flash"
        );
    }

    #[test]
    fn test_extract_replacement_model_hint() {
        let sample_404_body = r#"{
  "error": {
    "code": 404,
    "message": "models/gemini-1.5-pro has been deprecated. Please update your code to use models/gemini-2.5-pro instead.",
    "status": "NOT_FOUND"
  }
}"#;
        let hint = extract_replacement_model_hint(sample_404_body);
        assert_eq!(hint.as_deref(), Some("gemini-2.5-pro"));

        let short_hint = extract_replacement_model_hint(
            "Deprecated! Please use models/gemini-2.5-flash for inference.",
        );
        assert_eq!(short_hint.as_deref(), Some("gemini-2.5-flash"));

        let none_hint = extract_replacement_model_hint("Model not found");
        assert_eq!(none_hint, None);
    }

    #[test]
    fn test_tombstone_expiry_and_pruning() {
        let mut ledger = ModelTombstoneLedgerV1::default();
        let now = 1_000_000;

        let hint = ledger.record_tombstone(
            "models/deprecated-model",
            "google",
            404,
            "Please use models/new-hotness instead",
            now,
        );
        assert_eq!(hint.as_deref(), Some("new-hotness"));

        // Match with prefix or bare slug
        assert!(ledger.is_tombstoned("deprecated-model", now + 100));
        assert!(ledger.is_tombstoned("models/deprecated-model", now + 100));
        assert!(ledger.is_tombstoned("google/deprecated-model", now + 100));

        // After TTL expires
        let past_ttl = now + DEFAULT_TOMBSTONE_TTL_SECS + 1;
        assert!(!ledger.is_tombstoned("deprecated-model", past_ttl));

        // Pruning removes it
        assert_eq!(ledger.entries.len(), 1);
        ledger.prune_expired(past_ttl);
        assert_eq!(ledger.entries.len(), 0);
    }

    #[test]
    fn test_refresh_cooldown() {
        let mut ledger = ModelTombstoneLedgerV1::default();
        let now = 2_000_000;

        assert!(ledger.can_trigger_404_refresh(now));
        ledger.mark_404_refresh(now);

        // Within 900 seconds
        assert!(!ledger.can_trigger_404_refresh(now + 300));
        assert!(!ledger.can_trigger_404_refresh(now + 899));

        // Exactly at or after 900 seconds
        assert!(ledger.can_trigger_404_refresh(now + MIN_404_REFRESH_COOLDOWN_SECS));
        assert!(ledger.can_trigger_404_refresh(now + MIN_404_REFRESH_COOLDOWN_SECS + 10));
    }

    #[test]
    fn provider_scoped_tombstones_do_not_cross_poison_conflicting_providers() {
        let mut ledger = ModelTombstoneLedgerV1::default();
        let now = 1_760_000_000;
        ledger.record_tombstone(
            "google-direct/gemini-2.5-flash",
            "googledirect",
            404,
            "Model not found on direct endpoint",
            now,
        );

        assert!(ledger.is_tombstoned("gemini-2.5-flash", now + 10));
        assert!(ledger.is_tombstoned("google-direct/gemini-2.5-flash", now + 10));
        assert!(!ledger.is_tombstoned("openrouter/gemini-2.5-flash", now + 10));
        assert!(!ledger.is_tombstoned("anthropic/gemini-2.5-flash", now + 10));

        // Atomic save roundtrip (SEC-05): replaces symlinks instead of clobbering target
        let tmp = tempfile::tempdir().expect("tempdir");
        let target_file = tmp.path().join("victim.json");
        std::fs::write(&target_file, "DO_NOT_OVERWRITE").expect("seed victim");
        let cache_path = tmp.path().join("tombstones.json");
        #[cfg(unix)]
        std::os::unix::fs::symlink(&target_file, &cache_path).expect("symlink");

        ledger.save_to_cache_path(&cache_path).expect("atomic save");
        assert_eq!(
            std::fs::read_to_string(&target_file).expect("victim intact"),
            "DO_NOT_OVERWRITE"
        );
        let reloaded = ModelTombstoneLedgerV1::load_from_cache_path(&cache_path);
        assert_eq!(reloaded, ledger);
    }
}
