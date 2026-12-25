//! Compile-time embedded catalogs for `cli`, `compiler`, and `lsp` with English fallback.

use std::collections::BTreeMap;
use std::sync::OnceLock;

use crate::l10n::resolve::Locale;

/// Rust toolchain message catalog namespaces.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Namespace {
    Cli,
    Compiler,
    Lsp,
}

fn parse_flat_catalog(raw: &str) -> BTreeMap<String, String> {
    let parsed: BTreeMap<String, String> = serde_json::from_str(raw).unwrap_or_default();
    parsed
        .into_iter()
        .filter(|(k, _)| !k.starts_with('$'))
        .collect()
}

fn english_map(ns: Namespace) -> &'static BTreeMap<String, String> {
    static CLI_EN: OnceLock<BTreeMap<String, String>> = OnceLock::new();
    static COMPILER_EN: OnceLock<BTreeMap<String, String>> = OnceLock::new();
    static LSP_EN: OnceLock<BTreeMap<String, String>> = OnceLock::new();
    match ns {
        Namespace::Cli => CLI_EN.get_or_init(|| {
            parse_flat_catalog(include_str!(
                "../../../../contracts/l10n/messages/cli/en.json"
            ))
        }),
        Namespace::Compiler => COMPILER_EN.get_or_init(|| {
            parse_flat_catalog(include_str!(
                "../../../../contracts/l10n/messages/compiler/en.json"
            ))
        }),
        Namespace::Lsp => LSP_EN.get_or_init(|| {
            parse_flat_catalog(include_str!(
                "../../../../contracts/l10n/messages/lsp/en.json"
            ))
        }),
    }
}

/// Pure lookup helper with target-first, English-fallback semantics.
#[must_use]
pub fn lookup_from_map<'a>(
    target: Option<&'a BTreeMap<String, String>>,
    english: &'a BTreeMap<String, String>,
    key: &str,
) -> Option<&'a str> {
    if let Some(map) = target {
        if let Some(value) = map.get(key) {
            return Some(value.as_str());
        }
    }
    english.get(key).map(String::as_str)
}

/// Look up a message template by namespace, locale, and key (falling back to English).
///
/// Phase `695-01` wires the 7 generated target JSON files via `include_str!` once synced.
#[must_use]
pub fn lookup(ns: Namespace, _locale: Locale, key: &str) -> Option<&'static str> {
    let en = english_map(ns);
    lookup_from_map(None, en, key)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn embeds_english_seed_catalogs() {
        assert_eq!(
            lookup(Namespace::Cli, Locale::En, "cli.diag.error_prefix"),
            Some("error:")
        );
        assert!(lookup(Namespace::Compiler, Locale::Ja, "compiler.diag.summary").is_some());
        assert!(lookup(Namespace::Lsp, Locale::De, "lsp.hover.vox_symbol").is_some());
    }

    #[test]
    fn lookup_from_map_prefers_target_then_falls_back_to_english() {
        let mut en = BTreeMap::new();
        en.insert("a".into(), "english-a".into());
        en.insert("b".into(), "english-b".into());
        let mut ja = BTreeMap::new();
        ja.insert("a".into(), "japanese-a".into());
        assert_eq!(lookup_from_map(Some(&ja), &en, "a"), Some("japanese-a"));
        assert_eq!(lookup_from_map(Some(&ja), &en, "b"), Some("english-b"));
        assert_eq!(lookup_from_map(Some(&ja), &en, "missing"), None);
    }
}
