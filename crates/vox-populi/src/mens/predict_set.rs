//! Frozen prediction sets (664-07): the schema of the synthetic item files under
//! `contracts/mens/predict-suites/`. Spoke-agnostic on purpose (the prediction-spoke work reuses
//! it); only the serde types and the strict parser live here until the validators arrive.

use serde::{Deserialize, Serialize};

pub const SET_SCHEMA: &str = "vox_predict_set_v1";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SetTier {
    Dev,
    Gate,
}

impl SetTier {
    #[must_use]
    pub fn slug(self) -> &'static str {
        match self {
            Self::Dev => "dev",
            Self::Gate => "gate",
        }
    }

    #[must_use]
    pub fn parse(s: &str) -> Option<Self> {
        match s {
            "dev" => Some(Self::Dev),
            "gate" => Some(Self::Gate),
            _ => None,
        }
    }
}

/// Where a set came from and what checked it. `independent_human_review` and `human_attested_by`
/// exist so a set can never silently claim a review that did not happen.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Provenance {
    pub authorship: String,
    pub authorship_model: String,
    pub created: String,
    pub verification_steps: Vec<String>,
    pub independent_human_review: bool,
    pub human_attested_by: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SetItem {
    pub id: String,
    pub group: String,
    pub context: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub draft: Option<String>,
    pub references: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SetFile {
    pub schema: String,
    pub kind: String,
    pub tier: SetTier,
    pub set_id: String,
    pub provenance: Provenance,
    pub items: Vec<SetItem>,
}

/// Strict parse: unknown keys anywhere are rejected. Structure rules are `validate_set`.
pub fn parse_set(text: &str) -> Result<SetFile, String> {
    serde_json::from_str(text).map_err(|e| format!("invalid prediction set: {e}"))
}

#[cfg(test)]
#[path = "predict_set_tests.rs"]
mod tests;
