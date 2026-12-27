//! Serde contract types and atomic loaders for `contracts/l10n/`.

use std::collections::BTreeMap;
use std::io::Write;
use std::path::Path;

use anyhow::{Context, bail};
use serde::{Deserialize, Serialize};
use tempfile::NamedTempFile;

/// Canonical locale registry (`contracts/l10n/locales.v1.json`).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct LocaleRegistryV1 {
    pub schema_version: String,
    pub source_locale: String,
    pub locales: Vec<LocaleEntry>,
}

/// One locale definition entry inside `locales.v1.json`.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct LocaleEntry {
    pub code: String,
    pub bcp47: String,
    pub starlight_slug: String,
    pub native_label: String,
    pub english_label: String,
    pub script: String,
    pub dir: String,
    pub expansion_ratio: f64,
    #[serde(default)]
    pub aliases: Vec<String>,
}

/// Do-Not-Translate glossary and locale term pins (`contracts/l10n/glossary.v1.yaml`).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct GlossaryV1 {
    pub schema_version: String,
    #[serde(default)]
    pub dnt_terms: Vec<String>,
    #[serde(default)]
    pub preserve_patterns: Vec<String>,
    #[serde(default)]
    pub locale_term_pins: BTreeMap<String, BTreeMap<String, String>>,
}

/// Content-hash lockfile (`contracts/l10n/l10n-lock.v1.json`).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct LockfileV1 {
    pub schema_version: String,
    pub hash_algorithm: String,
    #[serde(default)]
    pub entries: BTreeMap<String, LockEntry>,
}

/// Single lockfile entry keyed by `namespace::key_or_block_id::locale`.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct LockEntry {
    pub source_hash: String,
    pub glossary_hash: String,
    pub target_hash: String,
    pub status: String,
}

/// Tier-A public documentation allowlist (`contracts/l10n/docs-tier-a.v1.yaml`).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct DocsTierAV1 {
    pub schema_version: String,
    #[serde(default)]
    pub forbidden_prefixes: Vec<String>,
    #[serde(default)]
    pub pages: Vec<String>,
}

/// Build the canonical lockfile map key for a `(namespace, key_or_block_id, locale)` triple.
pub fn lock_entry_key(namespace: &str, key_or_block_id: &str, locale: &str) -> String {
    format!("{namespace}::{key_or_block_id}::{locale}")
}

/// Load `contracts/l10n/locales.v1.json`.
pub fn load_locale_registry(repo_root: &Path) -> anyhow::Result<LocaleRegistryV1> {
    let path = repo_root.join("contracts/l10n/locales.v1.json");
    let raw = std::fs::read_to_string(&path).with_context(|| format!("read {}", path.display()))?;
    let reg: LocaleRegistryV1 =
        serde_json::from_str(&raw).with_context(|| format!("parse {}", path.display()))?;
    Ok(reg)
}

/// Load `contracts/l10n/glossary.v1.yaml`.
pub fn load_glossary(repo_root: &Path) -> anyhow::Result<GlossaryV1> {
    let path = repo_root.join("contracts/l10n/glossary.v1.yaml");
    let raw = std::fs::read_to_string(&path).with_context(|| format!("read {}", path.display()))?;
    let glossary: GlossaryV1 =
        serde_yaml::from_str(&raw).with_context(|| format!("parse {}", path.display()))?;
    Ok(glossary)
}

/// Load `contracts/l10n/l10n-lock.v1.json`.
pub fn load_lockfile(repo_root: &Path) -> anyhow::Result<LockfileV1> {
    let path = repo_root.join("contracts/l10n/l10n-lock.v1.json");
    let raw = std::fs::read_to_string(&path).with_context(|| format!("read {}", path.display()))?;
    let lock: LockfileV1 =
        serde_json::from_str(&raw).with_context(|| format!("parse {}", path.display()))?;
    if lock.hash_algorithm != "blake3" {
        bail!(
            "unsupported hash_algorithm `{}` in {}; expected `blake3`",
            lock.hash_algorithm,
            path.display()
        );
    }
    Ok(lock)
}

/// Atomically persist `contracts/l10n/l10n-lock.v1.json` with sorted keys and trailing newline.
pub fn save_lockfile(repo_root: &Path, lockfile: &LockfileV1) -> anyhow::Result<()> {
    let path = repo_root.join("contracts/l10n/l10n-lock.v1.json");
    let parent = path
        .parent()
        .ok_or_else(|| anyhow::anyhow!("lockfile path has no parent: {}", path.display()))?;
    std::fs::create_dir_all(parent).with_context(|| format!("create {}", parent.display()))?;
    let mut json = serde_json::to_string_pretty(lockfile).context("serialize lockfile")?;
    json.push('\n');
    let mut tmp = NamedTempFile::new_in(parent).context("create temp lockfile")?;
    tmp.write_all(json.as_bytes())
        .context("write temp lockfile")?;
    tmp.as_file().sync_all().context("sync temp lockfile")?;
    tmp.persist(&path)
        .map_err(|e| e.error)
        .with_context(|| format!("persist {}", path.display()))?;
    Ok(())
}

/// Normalize a raw locale tag (POSIX/BCP-47) into a canonical code from `registry`.
/// Uses ASCII-only folding to avoid Turkish dotted-`İ` bugs.
pub fn normalize_locale(registry: &LocaleRegistryV1, raw: &str) -> Option<String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return None;
    }
    let without_encoding = trimmed.split(['.', '@']).next().unwrap_or(trimmed);
    let normalized = without_encoding.replace('_', "-").to_ascii_lowercase();
    for entry in &registry.locales {
        if entry.code.to_ascii_lowercase() == normalized {
            return Some(entry.code.clone());
        }
        if entry
            .aliases
            .iter()
            .any(|a| a.to_ascii_lowercase() == normalized)
        {
            return Some(entry.code.clone());
        }
    }
    // Do not downgrade Traditional Chinese tags to Simplified Chinese.
    if matches!(normalized.as_str(), "zh-hant" | "zh-tw" | "zh-hk" | "zh-mo") {
        return None;
    }
    let base = normalized.split('-').next().unwrap_or(&normalized);
    for entry in &registry.locales {
        if entry.code.to_ascii_lowercase() == base {
            return Some(entry.code.clone());
        }
        if entry.aliases.iter().any(|a| a.to_ascii_lowercase() == base) {
            return Some(entry.code.clone());
        }
    }
    None
}

/// Validate a Tier-A doc path against traversal, backslashes, forbidden prefixes, and symlink escapes.
pub fn validate_tier_a_page(
    repo_root: &Path,
    page: &str,
    forbidden_prefixes: &[String],
) -> Result<(), String> {
    use std::path::Component;
    if page.is_empty() || page.contains('\\') || page.starts_with('/') {
        return Err(format!(
            "invalid path `{page}` (must be relative under docs/src/)"
        ));
    }
    let mut normalized_parts = Vec::new();
    for comp in Path::new(page).components() {
        match comp {
            Component::Normal(seg) => {
                normalized_parts.push(seg.to_string_lossy().into_owned());
            }
            _ => {
                return Err(format!(
                    "invalid path `{page}` (must contain only normal relative segments)"
                ));
            }
        }
    }
    let normalized = normalized_parts.join("/");
    if normalized.starts_with("docs/src/") {
        return Err(format!(
            "invalid path `{page}` (must be relative under docs/src/)"
        ));
    }
    if forbidden_prefixes
        .iter()
        .any(|prefix| normalized.starts_with(prefix))
    {
        return Err(format!("forbidden prefix in `{page}`"));
    }
    let docs_src = repo_root.join("docs/src");
    let candidate = docs_src.join(&normalized);
    if candidate.exists() {
        let docs_canon = docs_src
            .canonicalize()
            .map_err(|e| format!("canonicalize docs/src failed: {e}"))?;
        let target_canon = candidate
            .canonicalize()
            .map_err(|e| format!("canonicalize `{page}` failed: {e}"))?;
        if !target_canon.starts_with(&docs_canon) {
            return Err(format!("symlink escape outside docs/src/ in `{page}`"));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::TempDir;

    fn sample_registry() -> LocaleRegistryV1 {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        load_locale_registry(&root).expect("load real locales.v1.json")
    }

    #[test]
    fn loads_repo_contracts_and_glossary_yaml() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let reg = load_locale_registry(&root).expect("registry");
        assert_eq!(reg.locales.len(), 8);
        assert_eq!(reg.source_locale, "en");
        let glossary = load_glossary(&root).expect("glossary");
        assert!(glossary.dnt_terms.contains(&"VoxAxis".to_string()));
        assert_eq!(glossary.locale_term_pins.len(), 7);
        let lock = load_lockfile(&root).expect("lockfile");
        assert_eq!(lock.hash_algorithm, "blake3");
    }

    #[test]
    fn lock_entry_key_formats_canonical_triple() {
        assert_eq!(
            lock_entry_key("cli", "cli.diag.error_prefix", "ja"),
            "cli::cli.diag.error_prefix::ja"
        );
    }

    #[test]
    fn normalize_locale_handles_aliases_and_posix_suffixes() {
        let reg = sample_registry();
        assert_eq!(normalize_locale(&reg, "zh-CN").as_deref(), Some("zh-Hans"));
        assert_eq!(normalize_locale(&reg, "es-419").as_deref(), Some("es"));
        assert_eq!(normalize_locale(&reg, "ja_JP.UTF-8").as_deref(), Some("ja"));
        assert_eq!(normalize_locale(&reg, "de_DE@euro").as_deref(), Some("de"));
        assert_eq!(normalize_locale(&reg, "xx-ZZ"), None);
    }

    #[test]
    fn save_and_load_lockfile_roundtrip_atomic() {
        let dir = TempDir::new().expect("tempdir");
        let mut entries = BTreeMap::new();
        entries.insert(
            lock_entry_key("cli", "k1", "ja"),
            LockEntry {
                source_hash: "a".repeat(64),
                glossary_hash: "b".repeat(64),
                target_hash: "c".repeat(64),
                status: "synced".into(),
            },
        );
        let lock = LockfileV1 {
            schema_version: "1.0.0".into(),
            hash_algorithm: "blake3".into(),
            entries,
        };
        save_lockfile(dir.path(), &lock).expect("save");
        let loaded = load_lockfile(dir.path()).expect("load");
        assert_eq!(loaded, lock);
    }

    #[test]
    fn validate_tier_a_page_blocks_traversal_dot_slash_and_backslashes() {
        let dir = TempDir::new().expect("tmp");
        let forbidden = vec!["archive/".to_string()];
        assert!(validate_tier_a_page(dir.path(), "./archive/old.md", &forbidden).is_err());
        assert!(validate_tier_a_page(dir.path(), r"archive\old.md", &forbidden).is_err());
        assert!(validate_tier_a_page(dir.path(), "../secret.md", &forbidden).is_err());
        assert!(validate_tier_a_page(dir.path(), "/etc/passwd", &forbidden).is_err());
        assert!(validate_tier_a_page(dir.path(), "docs/src/index.mdx", &forbidden).is_err());
        assert!(validate_tier_a_page(dir.path(), "tutorials/a..b.md", &forbidden).is_ok());
    }
}
