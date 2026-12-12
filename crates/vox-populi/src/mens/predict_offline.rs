//! Recorded offline quality results and the gate that reads them (664-07, PRED-06).
//!
//! A kind is enabled only when a recorded result for the pinned base model exists whose set hash,
//! prompt hash, caps digest, logic version and scorer id all match what this build embeds, and
//! the numbers in the entry are self-consistent. Anything else refuses the kind (fail closed).
//! There is no minimum quality threshold: the floor is record-only (D-664-3); the entry also
//! records a last-message-echo baseline for the same items so a reader can compare.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use super::predict_core::Kind;
use super::predict_score::SCORER_ID;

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

#[cfg(test)]
#[path = "predict_offline_tests.rs"]
mod tests;
