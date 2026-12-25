//! BLAKE3 content hashing and freshness helpers backed strictly by `vox_crypto`.

use crate::l10n_engine::types::{GlossaryV1, LockEntry};

/// Lowercase 64-char BLAKE3 hex digest via `vox_crypto::secure_hash`.
pub fn hash_bytes_hex(bytes: &[u8]) -> String {
    vox_crypto::hex_encode(&vox_crypto::secure_hash(bytes))
}

/// Normalize CRLF line endings to LF before hashing so cross-OS checkouts agree.
pub fn normalize_source_for_hash(text: &str) -> String {
    text.replace("\r\n", "\n")
}

/// Compute the BLAKE3 digest of normalized source text.
pub fn compute_source_hash(text: &str) -> String {
    hash_bytes_hex(normalize_source_for_hash(text).as_bytes())
}

/// Compute the BLAKE3 digest of normalized target text so CRLF/LF checkouts agree.
pub fn compute_target_hash(text: &str) -> String {
    hash_bytes_hex(normalize_source_for_hash(text).as_bytes())
}

/// Compute the BLAKE3 digest of sorted DNT terms, preserve patterns, and locale term pins.
pub fn compute_glossary_hash(glossary: &GlossaryV1, locale: &str) -> String {
    let mut dnt = glossary.dnt_terms.clone();
    dnt.sort();
    let mut patterns = glossary.preserve_patterns.clone();
    patterns.sort();
    let mut canonical = String::new();
    canonical.push_str("dnt:");
    for term in &dnt {
        canonical.push_str(term);
        canonical.push('\0');
    }
    canonical.push_str("pat:");
    for pat in &patterns {
        canonical.push_str(pat);
        canonical.push('\0');
    }
    canonical.push_str("pins:");
    if let Some(pins) = glossary.locale_term_pins.get(locale) {
        for (k, v) in pins {
            canonical.push_str(k);
            canonical.push('=');
            canonical.push_str(v);
            canonical.push('\0');
        }
    }
    hash_bytes_hex(canonical.as_bytes())
}

/// Return `true` only when the entry exists, has a fresh status, and all three hashes match.
pub fn is_entry_fresh(
    entry: Option<&LockEntry>,
    source_hash: &str,
    glossary_hash: &str,
    current_target_hash: &str,
) -> bool {
    let Some(entry) = entry else {
        return false;
    };
    let status_ok = entry.status == "synced" || entry.status == "manual_override";
    status_ok
        && entry.source_hash == source_hash
        && entry.glossary_hash == glossary_hash
        && entry.target_hash == current_target_hash
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeMap;

    fn sample_glossary() -> GlossaryV1 {
        let mut pins = BTreeMap::new();
        let mut ja = BTreeMap::new();
        ja.insert("compiler".into(), "コンパイラ".into());
        pins.insert("ja".into(), ja);
        GlossaryV1 {
            schema_version: "1.0.0".into(),
            dnt_terms: vec!["Vox".into(), "VoxAxis".into()],
            preserve_patterns: vec!["E0[0-9]{3}".into()],
            locale_term_pins: pins,
        }
    }

    #[test]
    fn hash_is_64_hex_and_normalizes_crlf() {
        let h1 = compute_source_hash("hello\nworld");
        let h2 = compute_source_hash("hello\r\nworld");
        assert_eq!(h1.len(), 64);
        assert_eq!(h1, h2);
    }

    #[test]
    fn glossary_hash_changes_on_dnt_patterns_and_pins() {
        let g = sample_glossary();
        let base = compute_glossary_hash(&g, "ja");
        let mut g_dnt = g.clone();
        g_dnt.dnt_terms.push("Clavis".into());
        assert_ne!(base, compute_glossary_hash(&g_dnt, "ja"));
        let mut g_pat = g.clone();
        g_pat.preserve_patterns.push("--json".into());
        assert_ne!(base, compute_glossary_hash(&g_pat, "ja"));
        assert_ne!(base, compute_glossary_hash(&g, "de"));
    }

    #[test]
    fn is_entry_fresh_enforces_status_and_all_three_hashes() {
        let src = compute_source_hash("error:");
        let gl = compute_glossary_hash(&sample_glossary(), "ja");
        let tgt = hash_bytes_hex("エラー:".as_bytes());
        let entry = LockEntry {
            source_hash: src.clone(),
            glossary_hash: gl.clone(),
            target_hash: tgt.clone(),
            status: "synced".into(),
        };
        assert!(is_entry_fresh(Some(&entry), &src, &gl, &tgt));
        assert!(!is_entry_fresh(None, &src, &gl, &tgt));
        assert!(!is_entry_fresh(Some(&entry), &src, &gl, "deadbeef"));
        let mut stale_status = entry.clone();
        stale_status.status = "stale".into();
        assert!(!is_entry_fresh(Some(&stale_status), &src, &gl, &tgt));
        let mut override_entry = entry;
        override_entry.status = "manual_override".into();
        assert!(is_entry_fresh(Some(&override_entry), &src, &gl, &tgt));
    }
}
