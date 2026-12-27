//! Offline `$0` PR CI gate (`vox ci l10n-check`).

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use anyhow::Context;

use crate::l10n_engine::hash::{
    compute_glossary_hash, compute_source_hash, compute_target_hash, is_entry_fresh,
};
use crate::l10n_engine::types::{
    DocsTierAV1, load_glossary, load_locale_registry, load_lockfile, lock_entry_key,
    validate_tier_a_page,
};
use crate::l10n_engine::validator::validate_translation;

/// Canonical message namespaces validated by `vox ci l10n-check`.
pub const NAMESPACES: &[&str] = &["axis", "vuv", "cli", "compiler", "lsp", "docs_ui"];

/// Aggregated result of running `vox ci l10n-check`.
#[derive(Debug, Clone, Default)]
pub struct CheckReport {
    pub errors: Vec<String>,
    pub warnings: Vec<String>,
    pub checked_files: usize,
    pub checked_entries: usize,
}

fn load_flat_json(path: &Path) -> anyhow::Result<BTreeMap<String, String>> {
    let raw = std::fs::read_to_string(path).with_context(|| format!("read {}", path.display()))?;
    let map: BTreeMap<String, String> =
        serde_json::from_str(&raw).with_context(|| format!("parse {}", path.display()))?;
    Ok(map
        .into_iter()
        .filter(|(k, _)| !k.starts_with('$'))
        .collect())
}

/// Run offline `$0` localization integrity, parity, lockfile, and Tier-A allowlist checks.
pub fn run_l10n_check(repo_root: &Path) -> anyhow::Result<CheckReport> {
    let mut report = CheckReport::default();
    let registry = load_locale_registry(repo_root)?;
    let glossary = load_glossary(repo_root)?;
    let lockfile = load_lockfile(repo_root)?;

    if registry.source_locale != "en" {
        report.errors.push(format!(
            "locales.v1.json source_locale must be `en`, found `{}`",
            registry.source_locale
        ));
    }

    let mut seen_codes = BTreeSet::new();
    let mut seen_slugs = BTreeSet::new();
    let mut seen_aliases = BTreeSet::new();
    for entry in &registry.locales {
        if !seen_codes.insert(entry.code.clone()) {
            report.errors.push(format!(
                "duplicate locale code `{}` in locales.v1.json",
                entry.code
            ));
        }
        if !seen_slugs.insert(entry.starlight_slug.clone()) {
            report.errors.push(format!(
                "duplicate starlight_slug `{}` in locales.v1.json",
                entry.starlight_slug
            ));
        }
        for alias in &entry.aliases {
            if !seen_aliases.insert(alias.to_ascii_lowercase()) {
                report
                    .errors
                    .push(format!("duplicate alias `{alias}` in locales.v1.json"));
            }
        }
    }

    for ns in NAMESPACES {
        let ns_dir = repo_root.join("contracts/l10n/messages").join(ns);
        let en_path = ns_dir.join("en.json");
        if !en_path.is_file() {
            report
                .errors
                .push(format!("missing source catalog {}", en_path.display()));
            continue;
        }
        let en_map = load_flat_json(&en_path)?;
        report.checked_files += 1;

        for entry in
            std::fs::read_dir(&ns_dir).with_context(|| format!("read {}", ns_dir.display()))?
        {
            let entry = entry?;
            let path = entry.path();
            if path.extension().and_then(|e| e.to_str()) != Some("json") {
                continue;
            }
            let Some(stem) = path.file_stem().and_then(|s| s.to_str()) else {
                continue;
            };
            if stem == "en" {
                continue;
            }
            if !seen_codes.contains(stem) {
                report.errors.push(format!(
                    "{}: unknown locale filename `{stem}.json` not in locales.v1.json",
                    path.display()
                ));
                continue;
            }
            report.checked_files += 1;
            let tgt_map = load_flat_json(&path)?;
            let glossary_hash = compute_glossary_hash(&glossary, stem);

            for (key, src_val) in &en_map {
                let Some(tgt_val) = tgt_map.get(key) else {
                    report
                        .errors
                        .push(format!("{}: missing key `{key}`", path.display()));
                    continue;
                };
                report.checked_entries += 1;
                for issue in validate_translation(src_val, tgt_val, &glossary) {
                    report.errors.push(format!(
                        "{} [{key}] {}: {}",
                        path.display(),
                        issue.code,
                        issue.message
                    ));
                }
                let lkey = lock_entry_key(ns, key, stem);
                let src_hash = compute_source_hash(src_val);
                let tgt_hash = compute_target_hash(tgt_val);
                if !is_entry_fresh(
                    lockfile.entries.get(&lkey),
                    &src_hash,
                    &glossary_hash,
                    &tgt_hash,
                ) {
                    report.errors.push(format!(
                        "{} [{key}]: missing or stale lockfile entry `{lkey}`",
                        path.display()
                    ));
                }
            }
            for orphan in tgt_map.keys() {
                if !en_map.contains_key(orphan) {
                    report.errors.push(format!(
                        "{}: orphan key `{orphan}` not present in en.json",
                        path.display()
                    ));
                }
            }
        }
    }

    let tier_a_path = repo_root.join("contracts/l10n/docs-tier-a.v1.yaml");
    if tier_a_path.is_file() {
        let raw = std::fs::read_to_string(&tier_a_path)
            .with_context(|| format!("read {}", tier_a_path.display()))?;
        let tier_a: DocsTierAV1 = serde_yaml::from_str(&raw)
            .with_context(|| format!("parse {}", tier_a_path.display()))?;
        for page in &tier_a.pages {
            if let Err(reason) = validate_tier_a_page(repo_root, page, &tier_a.forbidden_prefixes) {
                report.errors.push(format!("docs-tier-a.v1.yaml: {reason}"));
                continue;
            }
            let disk = repo_root.join("docs/src").join(page);
            if !disk.is_file() {
                report.errors.push(format!(
                    "docs-tier-a.v1.yaml: missing page `{page}` under docs/src/"
                ));
            }
        }
    }

    Ok(report)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::l10n_engine::types::{
        GlossaryV1, LocaleEntry, LocaleRegistryV1, LockEntry, LockfileV1, save_lockfile,
    };
    use tempfile::TempDir;

    fn seed_clean_repo(dir: &Path) {
        std::fs::create_dir_all(dir.join("contracts/l10n")).expect("mkdir");
        let reg = LocaleRegistryV1 {
            schema_version: "1.0.0".into(),
            source_locale: "en".into(),
            locales: vec![
                LocaleEntry {
                    code: "en".into(),
                    bcp47: "en".into(),
                    starlight_slug: "root".into(),
                    native_label: "English".into(),
                    english_label: "English".into(),
                    script: "latin".into(),
                    dir: "ltr".into(),
                    expansion_ratio: 1.0,
                    aliases: vec![],
                },
                LocaleEntry {
                    code: "ja".into(),
                    bcp47: "ja".into(),
                    starlight_slug: "ja".into(),
                    native_label: "日本語".into(),
                    english_label: "Japanese".into(),
                    script: "cjk-ja".into(),
                    dir: "ltr".into(),
                    expansion_ratio: 0.65,
                    aliases: vec!["ja-JP".into()],
                },
            ],
        };
        std::fs::write(
            dir.join("contracts/l10n/locales.v1.json"),
            serde_json::to_string_pretty(&reg).expect("ser"),
        )
        .expect("write");
        let glossary = GlossaryV1 {
            schema_version: "1.0.0".into(),
            dnt_terms: vec!["Vox".into()],
            preserve_patterns: vec![],
            locale_term_pins: BTreeMap::new(),
        };
        std::fs::write(
            dir.join("contracts/l10n/glossary.v1.yaml"),
            serde_yaml::to_string(&glossary).expect("yaml"),
        )
        .expect("write");
        let mut entries = BTreeMap::new();
        for ns in NAMESPACES {
            let ns_dir = dir.join("contracts/l10n/messages").join(ns);
            std::fs::create_dir_all(&ns_dir).expect("mkdir ns");
            std::fs::write(ns_dir.join("en.json"), r#"{"k1": "Vox {name}"}"#).expect("en");
            if *ns == "cli" {
                std::fs::write(ns_dir.join("ja.json"), r#"{"k1": "Vox {name} です"}"#).expect("ja");
                entries.insert(
                    lock_entry_key("cli", "k1", "ja"),
                    LockEntry {
                        source_hash: compute_source_hash("Vox {name}"),
                        glossary_hash: compute_glossary_hash(&glossary, "ja"),
                        target_hash: compute_target_hash("Vox {name} です"),
                        status: "synced".into(),
                    },
                );
            }
        }
        save_lockfile(
            dir,
            &LockfileV1 {
                schema_version: "1.0.0".into(),
                hash_algorithm: "blake3".into(),
                entries,
            },
        )
        .expect("save lock");
    }

    #[test]
    fn clean_fixture_passes_with_zero_errors() {
        let dir = TempDir::new().expect("tmp");
        seed_clean_repo(dir.path());
        let report = run_l10n_check(dir.path()).expect("check");
        assert!(report.errors.is_empty(), "errors: {:?}", report.errors);
    }

    #[test]
    fn catches_missing_key_stale_lock_and_forbidden_tier_a() {
        let dir = TempDir::new().expect("tmp");
        seed_clean_repo(dir.path());
        std::fs::write(
            dir.path().join("contracts/l10n/messages/cli/ja.json"),
            r#"{"k1": "壊れた"}"#,
        )
        .expect("overwrite");
        std::fs::write(
            dir.path().join("contracts/l10n/docs-tier-a.v1.yaml"),
            "schema_version: \"1.0.0\"\nforbidden_prefixes: [\"archive/\"]\npages: [\"archive/old.md\", \"../escape.md\"]\n",
        )
        .expect("tier-a");
        let report = run_l10n_check(dir.path()).expect("check");
        assert!(
            report
                .errors
                .iter()
                .any(|e| e.contains("placeholder_mismatch"))
        );
        assert!(
            report
                .errors
                .iter()
                .any(|e| e.contains("stale lockfile entry"))
        );
        assert!(report.errors.iter().any(|e| e.contains("forbidden prefix")));
        assert!(report.errors.iter().any(|e| e.contains("invalid path")));
    }

    #[test]
    fn catches_unknown_locale_filename() {
        let dir = TempDir::new().expect("tmp");
        seed_clean_repo(dir.path());
        std::fs::write(
            dir.path().join("contracts/l10n/messages/cli/zz.json"),
            r#"{"k1": "Vox {name}"}"#,
        )
        .expect("zz");
        let report = run_l10n_check(dir.path()).expect("check");
        assert!(
            report
                .errors
                .iter()
                .any(|e| e.contains("unknown locale filename"))
        );
    }
}
