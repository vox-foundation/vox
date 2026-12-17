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

// ---- validation ---------------------------------------------------------------------------

use super::predict_core::Kind;

pub const GATE_ITEMS: usize = 30;
pub const GATE_PER_GROUP: usize = 6;
pub const DEV_ITEMS: usize = 10;
pub const DEV_PER_GROUP: usize = 2;
const CONTEXT_MIN: usize = 40;
const CONTEXT_MAX: usize = 1500;
const MAX_REFERENCES: usize = 3;
const DRAFT_MIN: usize = 3;
const DRAFT_MAX: usize = 200;

/// The five item groups of a kind, the same vocabulary in the dev and the gate set.
#[must_use]
pub fn groups(kind: Kind) -> [&'static str; 5] {
    match kind {
        Kind::NextPrompt | Kind::LiveGhost => [
            "coding",
            "explanation",
            "planning",
            "troubleshooting",
            "writing",
        ],
        Kind::ReplyChips => [
            "confirmation_request",
            "clarifying_question",
            "options_offered",
            "task_done",
            "error_report",
        ],
    }
}

/// Item-id prefix of a kind and tier: `<kind-abbrev>-<d|g>-`.
#[must_use]
pub fn id_prefix(kind: Kind, tier: SetTier) -> String {
    let abbrev = match kind {
        Kind::NextPrompt => "np",
        Kind::LiveGhost => "lg",
        Kind::ReplyChips => "rc",
    };
    let t = match tier {
        SetTier::Dev => "d",
        SetTier::Gate => "g",
    };
    format!("{abbrev}-{t}-")
}

/// The first reason `text` must not be committed in a set, if any: a URL, an e-mail address, a
/// home-directory path, a private-network address, a PEM header or a `sk-` token shape.
#[must_use]
pub fn hygiene_violation(text: &str) -> Option<&'static str> {
    let lower = text.to_lowercase();
    if ["http://", "https://", "ftp://", "www."]
        .iter()
        .any(|u| lower.contains(u))
    {
        return Some("a URL");
    }
    if text.contains('@') {
        return Some("an e-mail address");
    }
    if ["/users/", concat!("/", "home/"), "\\users\\", "~/"]
        .iter()
        .any(|p| lower.contains(p))
    {
        return Some("a home-directory path");
    }
    if lower.contains("localhost") || has_private_ipv4(&lower) {
        return Some("a private-network address");
    }
    if text.contains("-----BEGIN") {
        return Some("a PEM header");
    }
    if has_sk_token(text) {
        return Some("a token shape");
    }
    None
}

fn has_private_ipv4(text: &str) -> bool {
    text.split(|c: char| !c.is_ascii_digit() && c != '.')
        .any(|tok| {
            let parts: Vec<&str> = tok.trim_matches('.').split('.').collect();
            if parts.len() != 4 {
                return false;
            }
            let Some(n) = parts
                .iter()
                .map(|p| p.parse::<u16>().ok().filter(|v| *v <= 255))
                .collect::<Option<Vec<_>>>()
            else {
                return false;
            };
            matches!(
                (n[0], n[1]),
                (10, _) | (127, _) | (192, 168) | (169, 254) | (172, 16..=31)
            )
        })
}

fn has_sk_token(text: &str) -> bool {
    text.match_indices("sk-").any(|(i, _)| {
        text[i + 3..]
            .chars()
            .take_while(|c| c.is_ascii_alphanumeric() || *c == '-' || *c == '_')
            .count()
            >= 8
    })
}

fn words(s: &str) -> usize {
    s.split_whitespace().count()
}

/// Every rule a committed set file must satisfy. `Err` lists every violation found.
pub fn validate_set(set: &SetFile, kind: Kind, tier: SetTier) -> Result<(), Vec<String>> {
    let mut bad: Vec<String> = Vec::new();
    if set.schema != SET_SCHEMA {
        bad.push(format!("schema is {:?}", set.schema));
    }
    if set.kind != kind.slug() {
        bad.push(format!(
            "kind is {:?}, the file is for {}",
            set.kind,
            kind.slug()
        ));
    }
    if set.tier != tier {
        bad.push(format!(
            "tier is {:?}, the file is for {}",
            set.tier,
            tier.slug()
        ));
    }
    if set.set_id != format!("{}-{}-v1", kind.slug(), tier.slug()) {
        bad.push(format!("set_id is {:?}", set.set_id));
    }
    validate_provenance(&set.provenance, &mut bad);
    validate_spread(set, kind, tier, &mut bad);
    let prefix = id_prefix(kind, tier);
    let mut seen = std::collections::BTreeSet::new();
    for item in &set.items {
        if !item.id.starts_with(&prefix) || item.id.len() == prefix.len() {
            bad.push(format!("id {:?} lacks the prefix {prefix:?}", item.id));
        }
        if !seen.insert(item.id.as_str()) {
            bad.push(format!("id {:?} is not unique", item.id));
        }
        validate_item(item, kind, &mut bad);
    }
    if bad.is_empty() { Ok(()) } else { Err(bad) }
}

fn validate_provenance(p: &Provenance, bad: &mut Vec<String>) {
    if p.authorship != "llm-generated" {
        bad.push(format!(
            "authorship is {:?}, not llm-generated",
            p.authorship
        ));
    }
    if p.authorship_model.trim().is_empty() {
        bad.push("authorship_model is empty".into());
    }
    let d = p.created.as_bytes();
    if !(d.len() == 10 && d[4] == b'-' && d[7] == b'-') {
        bad.push(format!("created {:?} is not YYYY-MM-DD", p.created));
    }
    if p.verification_steps.len() < 2 || p.verification_steps.iter().any(|s| s.trim().is_empty()) {
        bad.push("verification_steps needs at least two non-empty steps".into());
    }
    // An agent never sets a human attestation, so a committed llm-generated set can claim neither.
    if p.independent_human_review {
        bad.push("independent_human_review is true without a human attestation".into());
    }
    if p.human_attested_by.is_some() {
        bad.push("human_attested_by is set (an agent never sets it)".into());
    }
}

fn validate_spread(set: &SetFile, kind: Kind, tier: SetTier, bad: &mut Vec<String>) {
    let (total, per) = match tier {
        SetTier::Gate => (GATE_ITEMS, GATE_PER_GROUP),
        SetTier::Dev => (DEV_ITEMS, DEV_PER_GROUP),
    };
    if set.items.len() != total {
        bad.push(format!("{} items, expected {total}", set.items.len()));
    }
    for g in groups(kind) {
        let n = set.items.iter().filter(|i| i.group == g).count();
        if n != per {
            bad.push(format!("group {g} has {n} items, expected {per}"));
        }
    }
    for i in &set.items {
        if !groups(kind).contains(&i.group.as_str()) {
            bad.push(format!("item {} has unknown group {:?}", i.id, i.group));
        }
    }
}

fn validate_item(item: &SetItem, kind: Kind, bad: &mut Vec<String>) {
    let id = &item.id;
    let n = item.context.chars().count();
    if !(CONTEXT_MIN..=CONTEXT_MAX).contains(&n) {
        bad.push(format!("{id}: context has {n} characters"));
    }
    match (&item.draft, kind) {
        (Some(d), Kind::LiveGhost) => {
            let n = d.chars().count();
            if !(DRAFT_MIN..=DRAFT_MAX).contains(&n) {
                bad.push(format!("{id}: draft has {n} characters"));
            }
        }
        (None, Kind::LiveGhost) => bad.push(format!("{id}: live_ghost needs a draft")),
        (Some(_), _) => bad.push(format!("{id}: only live_ghost items have a draft")),
        (None, _) => {}
    }
    if item.references.is_empty() || item.references.len() > MAX_REFERENCES {
        bad.push(format!("{id}: {} references", item.references.len()));
    }
    let ctx = item.context.to_lowercase();
    for r in &item.references {
        if r.trim().is_empty() {
            bad.push(format!("{id}: an empty reference"));
        } else if r.chars().count() > kind.char_cap() {
            bad.push(format!(
                "{id}: a reference is longer than {}",
                kind.char_cap()
            ));
        } else if ctx.contains(&r.to_lowercase()) {
            bad.push(format!("{id}: reference {r:?} is contained in its context"));
        }
        if kind == Kind::ReplyChips && words(r) > 8 {
            bad.push(format!("{id}: chip {r:?} has more than 8 words"));
        }
    }
    let texts = std::iter::once(&item.context)
        .chain(item.draft.iter())
        .chain(item.references.iter());
    for t in texts {
        if let Some(why) = hygiene_violation(t) {
            bad.push(format!("{id}: contains {why}"));
        }
    }
}

/// Rules across the dev and the gate file of one kind: nothing shared, same group vocabulary.
pub fn validate_pair(dev: &SetFile, gate: &SetFile) -> Result<(), Vec<String>> {
    let mut bad = Vec::new();
    for d in &dev.items {
        for g in &gate.items {
            if d.id == g.id {
                bad.push(format!("id {} is in both the dev and the gate set", d.id));
            }
            if d.context.trim() == g.context.trim() {
                bad.push(format!("{} and {} share a context", d.id, g.id));
            }
        }
    }
    let vocab = |s: &SetFile| -> std::collections::BTreeSet<String> {
        s.items.iter().map(|i| i.group.clone()).collect()
    };
    if vocab(dev) != vocab(gate) {
        bad.push("the dev and gate sets use different groups".into());
    }
    if bad.is_empty() { Ok(()) } else { Err(bad) }
}

#[cfg(test)]
#[path = "predict_set_tests.rs"]
mod tests;
