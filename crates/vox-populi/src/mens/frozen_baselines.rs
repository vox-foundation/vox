//! Tracked frozen base reports, keyed by base pin, and the hashes a gate receipt binds to.

use std::collections::BTreeMap;
use std::path::Path;

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use vox_eval::suite_report::SuiteReport;

/// Index of frozen baselines, relative to the workspace root.
pub const INDEX_REL: &str = "contracts/mens/frozen-baselines.v1.json";
pub const INDEX_SCHEMA: &str = "vox_mens_frozen_baselines_v1";

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FrozenBaselineIndex {
    pub schema: String,
    /// Keyed by base pin (`<hf id>@<revision>`).
    pub entries: BTreeMap<String, FrozenBaselineEntry>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FrozenBaselineEntry {
    pub size: String,
    /// Directory of the base suite reports, relative to the workspace root.
    pub dir: String,
    pub prompt_layout: String,
    pub decode: Value,
    pub suites: BTreeMap<String, FrozenSuite>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FrozenSuite {
    /// Report file name inside the entry's `dir`.
    pub report: String,
    pub report_blake3: String,
    /// Item files, relative to the workspace root.
    pub items: Vec<String>,
    pub items_blake3: String,
    pub scorer: String,
    pub n: usize,
}

fn read(path: &Path) -> Result<String, String> {
    vox_bounded_fs::read_utf8_path_capped(path)
        .map_err(|e| format!("cannot read {}: {e:#}", path.display()))
}

fn blake3_hex(bytes: &[u8]) -> String {
    vox_crypto::facades::hex_encode(&vox_crypto::facades::secure_hash(bytes))
}

fn parse_report(path: &Path) -> Result<SuiteReport, String> {
    serde_json::from_str(&read(path)?)
        .map_err(|e| format!("invalid suite report {}: {e}", path.display()))
}

fn suite_of<'a>(entry: &'a FrozenBaselineEntry, suite: &str) -> Result<&'a FrozenSuite, String> {
    entry
        .suites
        .get(suite)
        .ok_or_else(|| format!("frozen baseline {} has no suite {suite}", entry.size))
}

pub fn load_index(root: &Path) -> Result<FrozenBaselineIndex, String> {
    let index: FrozenBaselineIndex = serde_json::from_str(&read(&root.join(INDEX_REL))?)
        .map_err(|e| format!("invalid {INDEX_REL}: {e}"))?;
    if index.schema != INDEX_SCHEMA {
        return Err(format!(
            "{INDEX_REL}: schema {} is not {INDEX_SCHEMA}",
            index.schema
        ));
    }
    Ok(index)
}

pub fn entry_for_pin<'a>(
    index: &'a FrozenBaselineIndex,
    pin: &str,
) -> Result<&'a FrozenBaselineEntry, String> {
    index
        .entries
        .get(pin)
        .ok_or_else(|| format!("no frozen baseline for base pin {pin}"))
}

/// Load a tracked base report, refusing one whose bytes differ from the index digest.
pub fn load_base_report(
    root: &Path,
    entry: &FrozenBaselineEntry,
    suite: &str,
) -> Result<SuiteReport, String> {
    let frozen = suite_of(entry, suite)?;
    let path = root.join(&entry.dir).join(&frozen.report);
    if file_blake3(&path)? != frozen.report_blake3 {
        return Err(format!(
            "{} differs from the digest in {INDEX_REL}",
            path.display()
        ));
    }
    parse_report(&path)
}

pub fn file_blake3(path: &Path) -> Result<String, String> {
    Ok(blake3_hex(read(path)?.as_bytes()))
}

/// Digest of the listed files' bytes, concatenated in the listed order.
pub fn items_blake3(root: &Path, items: &[String]) -> Result<String, String> {
    let mut all = String::new();
    for rel in items {
        all.push_str(&read(&root.join(rel))?);
    }
    Ok(blake3_hex(all.as_bytes()))
}

/// The base pin recorded in a run directory's `adapter_card.json`.
pub fn base_pin_of(run_dir: &Path) -> Result<String, String> {
    let card: Value = serde_json::from_str(&read(&run_dir.join("adapter_card.json"))?)
        .map_err(|e| format!("invalid adapter_card.json: {e}"))?;
    card.get("base_hf_id")
        .or_else(|| card.get("base_model"))
        .and_then(Value::as_str)
        .filter(|pin| !pin.trim().is_empty())
        .map(ToString::to_string)
        .ok_or_else(|| "adapter_card.json names no base pin (base_hf_id or base_model)".to_string())
}

/// The commit that scored a report, when the report records one.
pub fn scorer_commit_of(report: &SuiteReport) -> String {
    report
        .inputs
        .get("scorer_commit")
        .cloned()
        .unwrap_or_else(|| "unrecorded".to_string())
}

/// Everything a relative verdict depends on, hashed for the receipt.
pub fn bound_inputs(
    run_dir: &Path,
    root: &Path,
    entry: &FrozenBaselineEntry,
    suites: &[String],
) -> Result<Value, String> {
    let mut scorer = serde_json::Map::new();
    let mut scorer_commit = serde_json::Map::new();
    let mut bound = serde_json::Map::new();
    for suite in suites {
        let frozen = suite_of(entry, suite)?;
        let path = run_dir.join(format!("suite_report.{suite}.json"));
        let report = parse_report(&path)?;
        scorer.insert(suite.clone(), json!(frozen.scorer));
        scorer_commit.insert(suite.clone(), json!(scorer_commit_of(&report)));
        bound.insert(
            suite.clone(),
            json!({
                "report_blake3": file_blake3(&path)?,
                "base_blake3": file_blake3(&root.join(&entry.dir).join(&frozen.report))?,
                "items_blake3": items_blake3(root, &frozen.items)?,
                "n": report.n,
            }),
        );
    }
    let decode = vox_eval::gate_state::canonical_json(&entry.decode);
    Ok(json!({
        "base_pin": base_pin_of(run_dir)?,
        "decode_blake3": blake3_hex(decode.as_bytes()),
        "scorer": scorer,
        "scorer_commit": scorer_commit,
        "suites": bound,
    }))
}

/// What a legacy (non-relative) receipt binds, per `(suite, report file)` the policy lists:
/// the report's digest, the digest of the item files named in its `inputs`, and the scorer
/// commit the report records (`unrecorded` when it records none). An empty list binds nothing
/// and returns `{}`, so receipts of suite-less policies are unaffected.
///
/// A report that is absent binds as `report_blake3: "absent"`. An `inputs` value is an item file
/// when it contains a path separator; one that does not exist contributes its path instead of
/// its bytes, so creating it later changes the digest.
pub fn legacy_bound_inputs(
    run_dir: &Path,
    root: &Path,
    suites: &[(String, String)],
) -> Result<Value, String> {
    if suites.is_empty() {
        return Ok(json!({}));
    }
    let mut bound = serde_json::Map::new();
    let mut scorer_commit = serde_json::Map::new();
    for (suite, file) in suites {
        let path = run_dir.join(file);
        if !path.is_file() {
            bound.insert(suite.clone(), json!({ "report_blake3": "absent" }));
            scorer_commit.insert(suite.clone(), json!("unrecorded"));
            continue;
        }
        let text = read(&path)?;
        let report: Value =
            serde_json::from_str(&text).map_err(|e| format!("invalid {}: {e}", path.display()))?;
        let inputs: BTreeMap<&str, &str> = report
            .get("inputs")
            .and_then(Value::as_object)
            .into_iter()
            .flatten()
            .filter_map(|(k, v)| Some((k.as_str(), v.as_str()?)))
            .collect();
        let mut material = String::new();
        for (key, value) in &inputs {
            if *key == "scorer_commit" || !(value.contains('/') || value.contains('\\')) {
                continue;
            }
            let rel = Path::new(value)
                .strip_prefix(root)
                .unwrap_or(Path::new(value));
            material.push_str(key);
            material.push('\0');
            material.push_str(&read(&root.join(rel)).unwrap_or_else(|_| rel.display().to_string()));
            material.push('\0');
        }
        bound.insert(
            suite.clone(),
            json!({
                "report_blake3": blake3_hex(text.as_bytes()),
                "items_blake3": blake3_hex(material.as_bytes()),
            }),
        );
        scorer_commit.insert(
            suite.clone(),
            json!(inputs.get("scorer_commit").copied().unwrap_or("unrecorded")),
        );
    }
    Ok(json!({ "suites": bound, "scorer_commit": scorer_commit }))
}

#[cfg(test)]
mod tests {
    use super::*;

    const PIN_4B: &str = "Qwen/Qwen3.5-4B@851bf6e806efd8d0a36b00ddf55e13ccb7b8cd0a";

    fn root() -> std::path::PathBuf {
        vox_corpus::training::contract::find_workspace_root().unwrap()
    }

    const SIDE_SUITES: [&str; 6] = [
        "agent_episodes",
        "vox_native",
        "skill_dispatch",
        "patch_edit",
        "injection_resist",
        "condense",
    ];

    #[test]
    fn all_five_entries_load_and_their_digests_match() {
        let root = root();
        let index = load_index(&root).unwrap();
        assert_eq!(index.entries.len(), 5);
        let mut mismatches = Vec::new();
        for (pin, entry) in &index.entries {
            assert_eq!(entry.suites.len(), 8, "{pin}");
            assert_eq!(entry.suites["rust_bench"].n, 80, "{pin}");
            for (name, suite) in &entry.suites {
                let report = file_blake3(&root.join(&entry.dir).join(&suite.report)).unwrap();
                let items = items_blake3(&root, &suite.items).unwrap();
                if report != suite.report_blake3 {
                    mismatches.push(format!("{} {name} report_blake3 = {report}", entry.size));
                }
                if items != suite.items_blake3 {
                    mismatches.push(format!("{} {name} items_blake3 = {items}", entry.size));
                }
            }
        }
        assert!(mismatches.is_empty(), "{}", mismatches.join("\n"));
        for entry in index.entries.values() {
            for (name, suite) in &entry.suites {
                let report = load_base_report(&root, entry, name).unwrap();
                assert_eq!(report.n, suite.n, "{} {name}", entry.size);
                assert_eq!(scorer_commit_of(&report), "unrecorded");
            }
        }
    }

    #[test]
    fn every_entry_shares_the_decode_and_the_legacy_prompt_layout() {
        let index = load_index(&root()).unwrap();
        let first = index.entries.values().next().unwrap();
        for entry in index.entries.values() {
            assert_eq!(entry.decode, first.decode, "{}", entry.size);
            assert_eq!(entry.prompt_layout, "legacy", "{}", entry.size);
        }
    }

    /// `harness_combined` must be exactly the union of the six side suites, item for item.
    #[test]
    fn harness_combined_is_the_union_of_the_side_suites_for_every_base_and_adapter() {
        let root = root();
        let index = load_index(&root).unwrap();
        let regate = root.join("contracts/reports/mens/v99-regate");
        for entry in index.entries.values() {
            let label = Path::new(&entry.dir).file_name().unwrap();
            for dir in [root.join(&entry.dir), regate.join(label)] {
                let load = |suite: &str| {
                    parse_report(&dir.join(format!("suite_report.{suite}.json"))).unwrap()
                };
                let mut union = BTreeMap::new();
                for suite in SIDE_SUITES {
                    for item in load(suite).items {
                        let id = format!("{suite}::{}", item.id);
                        assert!(union.insert(id, item.passed).is_none());
                    }
                }
                let combined: BTreeMap<String, bool> = load("harness_combined")
                    .items
                    .into_iter()
                    .map(|i| (i.id, i.passed))
                    .collect();
                assert_eq!(combined, union, "{dir:?}");
            }
        }
    }

    #[test]
    fn a_changed_base_report_is_refused() {
        let root = root();
        let index = load_index(&root).unwrap();
        let mut entry = entry_for_pin(&index, PIN_4B).unwrap().clone();
        entry.suites.get_mut("condense").unwrap().report_blake3 = "0".repeat(64);
        let err = load_base_report(&root, &entry, "condense").unwrap_err();
        assert!(err.contains("differs from the digest"), "{err}");
    }

    #[test]
    fn no_tracked_baseline_or_regate_file_holds_a_home_path() {
        let root = root();
        let mut seen = 0;
        for top in [
            "contracts/mens/frozen-baselines",
            "contracts/reports/mens/v99-regate",
        ] {
            for size in std::fs::read_dir(root.join(top)).unwrap() {
                let size = size.unwrap().path();
                if !size.is_dir() {
                    continue;
                }
                for file in std::fs::read_dir(size).unwrap() {
                    let path = file.unwrap().path();
                    assert!(!read(&path).unwrap().contains("/Users/"), "{path:?}");
                    seen += 1;
                }
            }
        }
        // 5 x (8 frozen files) + 5 x (7 suite reports + card + root receipt)
        assert_eq!(seen, 85);
    }

    #[test]
    fn an_unknown_pin_error_names_the_pin() {
        let index = load_index(&root()).unwrap();
        let err = entry_for_pin(&index, "Qwen/Nope@abc").unwrap_err();
        assert_eq!(err, "no frozen baseline for base pin Qwen/Nope@abc");
    }

    #[test]
    fn a_card_without_a_base_pin_is_an_error() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("adapter_card.json"), "{}").unwrap();
        let err = base_pin_of(dir.path()).unwrap_err();
        assert!(err.contains("names no base pin"), "{err}");
    }
}
