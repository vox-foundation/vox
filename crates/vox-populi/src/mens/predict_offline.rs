//! Recorded offline quality results and the gate that reads them (664-07, PRED-06).
//!
//! A kind is enabled only when a recorded result for the pinned base model exists whose set hash,
//! prompt hash, caps digest, logic version and scorer id all match what this build embeds, and
//! the numbers in the entry are self-consistent. Anything else refuses the kind (fail closed).
//! There is no minimum quality threshold: the floor is record-only (D-664-3); the entry also
//! records a last-message-echo baseline for the same items so a reader can compare.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use super::frozen_baselines::blake3_hex;
use super::predict_base::PREDICT_BASE_PIN;
use super::predict_core::{Kind, LOGIC_VERSION, caps_blake3, prompts_blake3};
use super::predict_score::SCORER_ID;
use super::predict_set::{SetTier, parse_set};

pub const OFFLINE_SCHEMA: &str = "vox_predict_offline_v1";
/// Repository-relative path of the tracked result file.
pub const OFFLINE_REL: &str = "contracts/mens/predict-offline.v1.json";

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OfflineFile {
    pub schema: String,
    /// Base pin -> kind slug -> result.
    pub entries: BTreeMap<String, BTreeMap<String, OfflineEntry>>,
}

impl OfflineFile {
    #[must_use]
    pub fn empty() -> Self {
        Self {
            schema: OFFLINE_SCHEMA.into(),
            entries: BTreeMap::new(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Baseline {
    pub n: usize,
    pub passed: usize,
    pub pass_rate: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Baselines {
    pub last_message_echo: Baseline,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OfflineEntry {
    /// Report file, relative to the workspace root.
    pub report: String,
    pub report_blake3: String,
    /// Set file, relative to the workspace root.
    pub items: String,
    pub items_blake3: String,
    pub prompt_blake3: String,
    pub caps_blake3: String,
    pub logic_version: u32,
    pub scorer: String,
    pub n: usize,
    pub passed: usize,
    pub pass_rate: f64,
    pub baselines: Baselines,
    pub recorded_at: String,
    pub hardware: String,
    pub build: String,
}

/// Why a kind is not enabled. Every variant means: serve nothing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GateRefusal {
    NoOfflineResult,
    Unreadable,
    NoBasePin,
    NoKindEntry,
    StaleSet,
    StalePrompt,
    StaleCaps,
    StaleLogic,
    StaleScorer,
    Malformed,
}

/// Everything the running build embeds that a recorded result must match.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EmbeddedInputs {
    pub prompts_blake3: String,
    pub caps_blake3: String,
    pub logic_version: u32,
    /// Digest of each gate set file, indexed by [`Kind::index`].
    pub set_blake3: [String; 3],
    /// Item count of each gate set, indexed by [`Kind::index`].
    pub set_n: [usize; 3],
}

/// The recorded numbers of an enabled kind (informational; they never decide anything).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct KindStatus {
    pub n: usize,
    pub pass_rate: f64,
    pub echo_pass_rate: f64,
}

/// Parse a result file. Any failure (bad JSON, unknown key, wrong schema id) is `Unreadable`.
pub fn parse_offline(text: &str) -> Result<OfflineFile, GateRefusal> {
    let file: OfflineFile = serde_json::from_str(text).map_err(|_| GateRefusal::Unreadable)?;
    if file.schema != OFFLINE_SCHEMA {
        return Err(GateRefusal::Unreadable);
    }
    Ok(file)
}

fn rate_ok(rate: f64, passed: usize, n: usize) -> bool {
    rate.is_finite()
        && (0.0..=1.0).contains(&rate)
        && n > 0
        && passed <= n
        && (rate - passed as f64 / n as f64).abs() <= 1e-9
}

/// Is `kind` enabled for `base_pin`? Total: never panics, and every doubt is a refusal.
///
/// `file` is `None` when no result file exists. The recorded quality is not compared with
/// anything: a kind with a pass rate of 0.0 is enabled as long as the result is fresh and
/// self-consistent (record-only floor, D-664-3).
pub fn kind_enabled(
    file: Option<&OfflineFile>,
    kind: Kind,
    base_pin: &str,
    inputs: &EmbeddedInputs,
) -> Result<KindStatus, GateRefusal> {
    let file = file.ok_or(GateRefusal::NoOfflineResult)?;
    if file.schema != OFFLINE_SCHEMA {
        return Err(GateRefusal::Unreadable);
    }
    let kinds = file.entries.get(base_pin).ok_or(GateRefusal::NoBasePin)?;
    let e = kinds.get(kind.slug()).ok_or(GateRefusal::NoKindEntry)?;
    let i = kind.index();
    if e.items_blake3 != inputs.set_blake3[i] {
        return Err(GateRefusal::StaleSet);
    }
    if e.prompt_blake3 != inputs.prompts_blake3 {
        return Err(GateRefusal::StalePrompt);
    }
    if e.caps_blake3 != inputs.caps_blake3 {
        return Err(GateRefusal::StaleCaps);
    }
    if e.logic_version != inputs.logic_version {
        return Err(GateRefusal::StaleLogic);
    }
    if e.scorer != SCORER_ID {
        return Err(GateRefusal::StaleScorer);
    }
    let b = &e.baselines.last_message_echo;
    let consistent = e.n == inputs.set_n[i]
        && rate_ok(e.pass_rate, e.passed, e.n)
        && b.n == e.n
        && rate_ok(b.pass_rate, b.passed, b.n);
    if !consistent {
        return Err(GateRefusal::Malformed);
    }
    Ok(KindStatus {
        n: e.n,
        pass_rate: e.pass_rate,
        echo_pass_rate: b.pass_rate,
    })
}

/// `parse_offline` then `kind_enabled`, from the file text (`None` when the file is absent).
pub fn kind_enabled_from_text(
    text: Option<&str>,
    kind: Kind,
    base_pin: &str,
    inputs: &EmbeddedInputs,
) -> Result<KindStatus, GateRefusal> {
    match text {
        None => Err(GateRefusal::NoOfflineResult),
        Some(t) => kind_enabled(Some(&parse_offline(t)?), kind, base_pin, inputs),
    }
}

// ---- what this build embeds ------------------------------------------------------------------

const OFFLINE_JSON: &str = include_str!("../../../../contracts/mens/predict-offline.v1.json");

/// The embedded text of one frozen set file (the evaluation reads the file from disk and refuses
/// when it differs from this).
#[must_use]
pub fn set_text(kind: Kind, tier: SetTier) -> &'static str {
    match (kind, tier) {
        (Kind::NextPrompt, SetTier::Dev) => {
            include_str!("../../../../contracts/mens/predict-suites/next_prompt.dev.v1.json")
        }
        (Kind::NextPrompt, SetTier::Gate) => {
            include_str!("../../../../contracts/mens/predict-suites/next_prompt.gate.v1.json")
        }
        (Kind::LiveGhost, SetTier::Dev) => {
            include_str!("../../../../contracts/mens/predict-suites/live_ghost.dev.v1.json")
        }
        (Kind::LiveGhost, SetTier::Gate) => {
            include_str!("../../../../contracts/mens/predict-suites/live_ghost.gate.v1.json")
        }
        (Kind::ReplyChips, SetTier::Dev) => {
            include_str!("../../../../contracts/mens/predict-suites/reply_chips.dev.v1.json")
        }
        (Kind::ReplyChips, SetTier::Gate) => {
            include_str!("../../../../contracts/mens/predict-suites/reply_chips.gate.v1.json")
        }
    }
}

/// The tracked result file, the gate sets and the prompts, compiled in.
pub struct Embedded {
    pub offline_text: &'static str,
    pub inputs: EmbeddedInputs,
}

/// The production gate's inputs. A set that does not parse counts as zero items, so every kind
/// whose set is broken is refused as malformed.
#[must_use]
pub fn embedded() -> &'static Embedded {
    static E: std::sync::OnceLock<Embedded> = std::sync::OnceLock::new();
    E.get_or_init(|| {
        let text = |k: Kind| set_text(k, SetTier::Gate);
        let n = |k: Kind| parse_set(text(k)).map_or(0, |s| s.items.len());
        Embedded {
            offline_text: OFFLINE_JSON,
            inputs: EmbeddedInputs {
                prompts_blake3: prompts_blake3(),
                caps_blake3: caps_blake3(),
                logic_version: LOGIC_VERSION,
                set_blake3: Kind::ALL.map(|k| blake3_hex(text(k).as_bytes())),
                set_n: Kind::ALL.map(n),
            },
        }
    })
}

// ---- recording and the tracked-file conformance check ----------------------------------------

/// Insert or replace the entry of `kind` under `pin`; every other pin and kind is untouched.
pub fn upsert_entry(file: &mut OfflineFile, pin: &str, kind: Kind, entry: OfflineEntry) {
    file.entries
        .entry(pin.to_string())
        .or_default()
        .insert(kind.slug().to_string(), entry);
}

fn rel_is_safe(rel: &str) -> bool {
    !rel.is_empty()
        && std::path::Path::new(rel)
            .components()
            .all(|c| matches!(c, std::path::Component::Normal(_)))
}

fn read_digest(root: &std::path::Path, rel: &str) -> Result<(String, String), String> {
    if !rel_is_safe(rel) {
        return Err(format!("path {rel:?} is not a plain relative path"));
    }
    let text = vox_bounded_fs::read_utf8_path_capped(&root.join(rel))
        .map_err(|e| format!("cannot read {rel}: {e:#}"))?;
    let digest = blake3_hex(text.as_bytes());
    Ok((text, digest))
}

fn conform_entry(root: &std::path::Path, kind: Kind, e: &OfflineEntry, bad: &mut Vec<String>) {
    let tag = kind.slug();
    let mut flag = |why: String| bad.push(format!("{tag}: {why}"));
    let expected_set = format!("contracts/mens/predict-suites/{tag}.gate.v1.json");
    if e.items != expected_set {
        flag(format!("items is {:?}, expected {expected_set}", e.items));
    }
    match read_digest(root, &e.items) {
        Ok((text, digest)) => {
            if digest != e.items_blake3 {
                flag("items_blake3 differs from the set file".into());
            }
            match parse_set(&text) {
                Ok(set) if set.items.len() == e.n => {}
                Ok(set) => flag(format!(
                    "n is {}, the set has {} items",
                    e.n,
                    set.items.len()
                )),
                Err(err) => flag(format!("set does not parse: {err}")),
            }
        }
        Err(err) => flag(err),
    }
    match read_digest(root, "contracts/mens/predict-prompts.v1.json") {
        Ok((_, digest)) if digest == e.prompt_blake3 => {}
        Ok(_) => flag("prompt_blake3 differs from the prompts file".into()),
        Err(err) => flag(err),
    }
    if e.caps_blake3 != caps_blake3() {
        flag("caps_blake3 differs from the caps constants".into());
    }
    if e.logic_version != LOGIC_VERSION {
        flag(format!(
            "logic_version is {}, the build has {LOGIC_VERSION}",
            e.logic_version
        ));
    }
    if e.scorer != SCORER_ID {
        flag("scorer is not the pre-registered one".into());
    }
    if !rate_ok(e.pass_rate, e.passed, e.n) {
        flag("pass_rate is not passed / n".into());
    }
    let b = &e.baselines.last_message_echo;
    if b.n != e.n || !rate_ok(b.pass_rate, b.passed, b.n) {
        flag("the echo baseline is missing or inconsistent".into());
    }
    match read_digest(root, &e.report) {
        Ok((text, digest)) => {
            if digest != e.report_blake3 {
                flag("report_blake3 differs from the report file".into());
            }
            match serde_json::from_str::<vox_eval::suite_report::SuiteReport>(&text) {
                Ok(r) if r.n == e.n && r.passed == e.passed => {}
                Ok(r) => flag(format!(
                    "report has {}/{} but the entry says {}/{}",
                    r.passed, r.n, e.passed, e.n
                )),
                Err(err) => flag(format!("report does not parse: {err}")),
            }
        }
        Err(err) => flag(err),
    }
}

/// Re-compute every digest and count a recorded result names, over the files under `root`.
/// Passes vacuously over an empty result file. Used by CI over the tracked files and by tests
/// over temporary copies.
pub fn conformance(root: &std::path::Path) -> Result<(), Vec<String>> {
    let text = vox_bounded_fs::read_utf8_path_capped(&root.join(OFFLINE_REL))
        .map_err(|e| vec![format!("cannot read {OFFLINE_REL}: {e:#}")])?;
    let file =
        parse_offline(&text).map_err(|e| vec![format!("{OFFLINE_REL} is unreadable: {e:?}")])?;
    let mut bad = Vec::new();
    for (pin, kinds) in &file.entries {
        if pin != PREDICT_BASE_PIN {
            bad.push(format!("an entry exists for {pin}, not the pinned base"));
            continue;
        }
        for (slug, entry) in kinds {
            match Kind::parse(slug) {
                Some(kind) => conform_entry(root, kind, entry, &mut bad),
                None => bad.push(format!("unknown kind {slug:?}")),
            }
        }
    }
    if bad.is_empty() { Ok(()) } else { Err(bad) }
}

#[cfg(test)]
#[path = "predict_offline_tests.rs"]
mod tests;
