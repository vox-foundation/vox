//! Relative spoke gate: an adapter against its own frozen base on identical items.
//!
//! The rule and its numbers come from a pre-registered `relative_v2` policy file.
//! Absolute pass rates are reported and never decide the verdict.
//!
//! Precedence: FAIL (primary significantly worse, a Holm-significant side-suite regression,
//! or a guard inferior beyond the margin) outranks everything, then INCONCLUSIVE (anything
//! unpaired or unproven, including too little design power), then PASS. INCONCLUSIVE is
//! never a pass.

use crate::corpus_stats::{holm_reject, mcnemar_exact_p};
use crate::paired_ni::{NiVerdict, ni_verdict, paired_difference_ci};
use crate::reasoning_slice::mcnemar_power;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

/// Value of a policy's `rule` key that selects this gate.
pub const RELATIVE_RULE: &str = "relative_v2";

/// Version of the verdict algorithm (`judge` and its helpers). A receipt binds it, so a fix to
/// the rule makes every receipt the old rule wrote read `needs_re_gate`. Bump it with any change
/// that can alter a verdict.
pub const RELATIVE_GATE_VERSION: &str = "relative_v2.1";

/// Scorer tag of a report that does not record which scorer produced it.
const UNRECORDED: &str = "unrecorded";

/// A pre-registered `relative_v2` policy file.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RelativePolicy {
    pub rule: String,
    pub spoke: String,
    pub preregistered: String,
    pub prompt_layout: String,
    pub primary: PrimaryRule,
    pub guards: GuardRule,
    pub diagnostics: DiagnosticRule,
    /// Side suites whose union must equal the primary; empty means no side suites.
    #[serde(default)]
    pub combined_of: Vec<String>,
    pub report_only: Vec<String>,
    pub note: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PrimaryRule {
    pub suite: String,
    /// Two-sided exact McNemar level.
    pub alpha: f64,
    /// Smallest gain the suite must be able to detect.
    pub effect: f64,
    pub min_power: f64,
    /// Share of discordant items assumed by the power calculation. A design value,
    /// never the observed rate of the run being judged.
    pub design_discordance: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GuardRule {
    pub min_n: usize,
    pub ni_margin: f64,
    pub ni_z: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DiagnosticRule {
    pub holm_alpha: f64,
}

/// What must match for an adapter report and a base report to be comparable.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PairTags {
    pub prompt_layout: String,
    pub decode: String,
    pub scorer: String,
}

/// Per-item results of one suite for the adapter and its base.
#[derive(Debug, Clone, PartialEq)]
pub struct SuiteObservation {
    pub suite: String,
    pub adapter: Vec<(String, bool)>,
    pub base: Vec<(String, bool)>,
    pub adapter_tags: PairTags,
    pub base_tags: PairTags,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct PairedCounts {
    pub n: usize,
    pub both: usize,
    /// Items only the adapter passes.
    pub gains: usize,
    /// Items only the base passes.
    pub losses: usize,
    pub neither: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Verdict {
    Pass,
    Fail,
    Inconclusive,
}

impl Verdict {
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Verdict::Pass => "pass",
            Verdict::Fail => "fail",
            Verdict::Inconclusive => "inconclusive",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SuiteRole {
    Primary,
    Guard,
    Diagnostic,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct SuiteResult {
    pub suite: String,
    pub role: SuiteRole,
    /// `None` when the two sides could not be paired.
    pub counts: Option<PairedCounts>,
    /// Two-sided exact McNemar p-value.
    pub p_value: Option<f64>,
    pub adapter_pass_rate: Option<f64>,
    pub base_pass_rate: Option<f64>,
    /// A side suite whose drop against the base survives the Holm correction.
    #[serde(default)]
    pub holm_regression: bool,
    /// Non-inferiority against the base; only guards carry one.
    #[serde(default)]
    pub ni: Option<NiVerdict>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct RelativeVerdict {
    pub verdict: Verdict,
    pub reasons: Vec<String>,
    /// Exact power at the policy's design discordance.
    pub design_power: f64,
    /// Power at this run's observed discordance. Information only.
    pub observed_power: f64,
    /// The primary suite first, then the side suites in policy order.
    pub suites: Vec<SuiteResult>,
}

/// Pair two result lists by item id. Both sides must hold the same unique ids.
pub fn pair_items(
    adapter: &[(String, bool)],
    base: &[(String, bool)],
) -> Result<PairedCounts, String> {
    let mut base_by_id = BTreeMap::new();
    for (id, passed) in base {
        if base_by_id.insert(id.as_str(), *passed).is_some() {
            return Err(format!("duplicate base item id {id}"));
        }
    }
    let mut seen = BTreeSet::new();
    let mut counts = PairedCounts::default();
    for (id, passed) in adapter {
        if !seen.insert(id.as_str()) {
            return Err(format!("duplicate adapter item id {id}"));
        }
        let Some(base_passed) = base_by_id.get(id.as_str()) else {
            return Err(format!("adapter item id {id} has no base result"));
        };
        counts.n += 1;
        match (*passed, *base_passed) {
            (true, true) => counts.both += 1,
            (true, false) => counts.gains += 1,
            (false, true) => counts.losses += 1,
            (false, false) => counts.neither += 1,
        }
    }
    if let Some(id) = base_by_id.keys().find(|id| !seen.contains(*id)) {
        return Err(format!("base item id {id} has no adapter result"));
    }
    Ok(counts)
}

/// Exact power to detect a `+effect` gain on `n` paired items at two-sided
/// `alpha` when a share `psi` of items is discordant. `0.0` when `psi < effect`,
/// which no real pair of systems can produce.
#[must_use]
pub fn design_power(n: usize, effect: f64, psi: f64, alpha: f64) -> f64 {
    if psi.is_nan() || psi < effect {
        return 0.0;
    }
    // `mcnemar_power` rejects one-sided on its "loss" argument, so the gain
    // probability goes there and the level is halved.
    mcnemar_power(n, (psi + effect) / 2.0, (psi - effect) / 2.0, alpha / 2.0)
}

/// Why the two sides of a suite cannot be compared, if they cannot.
fn tag_mismatch(layout: &str, o: &SuiteObservation) -> Option<String> {
    let (a, b) = (&o.adapter_tags, &o.base_tags);
    if a.prompt_layout != layout || b.prompt_layout != layout {
        return Some(format!(
            "prompt layout differs (adapter {:?}, base {:?}, policy {layout:?})",
            a.prompt_layout, b.prompt_layout
        ));
    }
    if a.decode != b.decode {
        return Some(format!(
            "decode settings differ (adapter {}, base {})",
            a.decode, b.decode
        ));
    }
    let comparable = a.scorer != UNRECORDED && b.scorer != UNRECORDED;
    (comparable && a.scorer != b.scorer).then(|| {
        format!(
            "scorer differs (adapter {:?}, base {:?})",
            a.scorer, b.scorer
        )
    })
}

fn evaluate(
    policy: &RelativePolicy,
    observation: Option<&SuiteObservation>,
    suite: &str,
    role: SuiteRole,
    reasons: &mut Vec<String>,
) -> SuiteResult {
    let mut result = SuiteResult {
        suite: suite.to_string(),
        role,
        counts: None,
        p_value: None,
        adapter_pass_rate: None,
        base_pass_rate: None,
        holm_regression: false,
        ni: None,
    };
    // Runs are never paired across a prompt layout, decode or scorer difference.
    let paired = match observation {
        None => Err("no observation was supplied".to_string()),
        Some(o) if o.adapter.is_empty() => Err("the adapter report has no items".to_string()),
        Some(o) => match tag_mismatch(&policy.prompt_layout, o) {
            Some(why) => Err(why),
            None => pair_items(&o.adapter, &o.base),
        },
    };
    match paired {
        Ok(c) => {
            let rate = |passed: usize| (c.n > 0).then(|| passed as f64 / c.n as f64);
            result.adapter_pass_rate = rate(c.both + c.gains);
            result.base_pass_rate = rate(c.both + c.losses);
            result.p_value = Some(mcnemar_exact_p(c.gains, c.losses));
            result.counts = Some(c);
        }
        Err(e) => reasons.push(format!("{suite}: cannot pair adapter and base items: {e}")),
    }
    result
}

/// Why the primary is not exactly the `<suite>::<id>` union of the side suites, if it is not.
fn stale_aggregate(policy: &RelativePolicy, observations: &[SuiteObservation]) -> Option<String> {
    if policy.combined_of.is_empty() {
        return None; // no side suites, so there is no aggregate to be stale
    }
    let find = |name: &str| observations.iter().find(|o| o.suite == name);
    let primary = find(&policy.primary.suite)?;
    let (mut adapter, mut base) = (Vec::new(), Vec::new());
    for name in &policy.combined_of {
        let side = find(name)?;
        let tag = |(id, passed): &(String, bool)| (format!("{name}::{id}"), *passed);
        adapter.extend(side.adapter.iter().map(tag));
        base.extend(side.base.iter().map(tag));
    }
    let differs = |mut have: Vec<(String, bool)>, mut want: Vec<(String, bool)>| {
        have.sort();
        want.sort();
        have != want
    };
    let side = [
        ("adapter", differs(primary.adapter.clone(), adapter)),
        ("base", differs(primary.base.clone(), base)),
    ]
    .into_iter()
    .find_map(|(side, stale)| stale.then_some(side))?;
    Some(format!(
        "{}: stale aggregate, its {side} items are not the union of the side suites",
        policy.primary.suite
    ))
}

/// Judge an adapter against its base. FAIL outranks INCONCLUSIVE, which outranks PASS;
/// every reason is recorded, not only the deciding one.
#[must_use]
pub fn judge(policy: &RelativePolicy, observations: &[SuiteObservation]) -> RelativeVerdict {
    let rule = &policy.primary;
    let find = |suite: &str| observations.iter().find(|o| o.suite == suite);
    let mut reasons = Vec::new();
    // `failed` outranks everything; `unproven` stops a pass.
    let (mut failed, mut unproven) = (false, false);

    let mut suites = vec![evaluate(
        policy,
        find(&rule.suite),
        &rule.suite,
        SuiteRole::Primary,
        &mut reasons,
    )];
    for name in &policy.combined_of {
        let role = SuiteRole::Diagnostic;
        suites.push(evaluate(policy, find(name), name, role, &mut reasons));
    }
    unproven |= suites.iter().any(|s| s.counts.is_none());

    let (mut power, mut observed_power) = (0.0, 0.0);
    if let Some((c, p)) = suites[0].counts.zip(suites[0].p_value) {
        power = design_power(c.n, rule.effect, rule.design_discordance, rule.alpha);
        let observed = (c.gains + c.losses) as f64 / c.n.max(1) as f64;
        observed_power = design_power(c.n, rule.effect, observed.max(rule.effect), rule.alpha);
        let head = format!(
            "{}: {} gains and {} losses over {} items, two-sided p = {p:.4}",
            rule.suite, c.gains, c.losses, c.n
        );
        let significant = p < rule.alpha;
        if significant && c.losses > c.gains {
            failed = true;
            reasons.push(format!("{head}; significantly worse than the base"));
        } else if significant && c.gains > c.losses {
            reasons.push(format!("{head}; significantly better than the base"));
        } else {
            unproven = true;
            reasons.push(format!("{head}; not significantly better than the base"));
        }
        if power < rule.min_power {
            unproven = true;
            reasons.push(format!(
                "{}: design power {power:.3} is below {:.2}",
                rule.suite, rule.min_power
            ));
        }
    }

    // Side suites: Holm over all of them (an unpaired one counts as p = 1), and a
    // non-inferiority test for those large enough to be guards.
    let side_p: Vec<f64> = suites[1..]
        .iter()
        .map(|s| s.p_value.unwrap_or(1.0))
        .collect();
    let holm = holm_reject(&side_p, policy.diagnostics.holm_alpha);
    for (side, rejected) in suites[1..].iter_mut().zip(holm) {
        let Some((c, p)) = side.counts.zip(side.p_value) else {
            continue;
        };
        if c.n >= policy.guards.min_n {
            side.role = SuiteRole::Guard;
            let ci = paired_difference_ci(c.both, c.gains, c.losses, c.neither, policy.guards.ni_z);
            let ni = ni_verdict(&ci, policy.guards.ni_margin);
            side.ni = Some(ni);
            let outcome = match ni {
                NiVerdict::NonInferior => None,
                NiVerdict::Inferior => {
                    failed = true;
                    Some("inferior")
                }
                NiVerdict::Inconclusive => {
                    unproven = true;
                    Some("inconclusive")
                }
            };
            if let Some(outcome) = outcome {
                reasons.push(format!(
                    "{}: non-inferiority margin {:.2}: difference {:.3}, interval {:.3} to {:.3} is {outcome}",
                    side.suite, policy.guards.ni_margin, ci.point, ci.low, ci.high
                ));
            }
        }
        if rejected && c.losses > c.gains {
            side.holm_regression = true;
            failed = true;
            reasons.push(format!(
                "{}: {} gains and {} losses, two-sided p = {p:.4}; a Holm-significant regression",
                side.suite, c.gains, c.losses
            ));
        }
    }

    if let Some(why) = stale_aggregate(policy, observations) {
        unproven = true;
        reasons.push(why);
    }
    let unrecorded: Vec<&str> = suites
        .iter()
        .filter(|s| s.counts.is_some())
        .filter(|s| find(&s.suite).is_some_and(|o| o.adapter_tags.scorer == UNRECORDED))
        .map(|s| s.suite.as_str())
        .collect();
    if !unrecorded.is_empty() {
        reasons.push(format!(
            "adapter scorer unrecorded, not compared: {}",
            unrecorded.join(", ")
        ));
    }

    let verdict = match (failed, unproven) {
        (true, _) => Verdict::Fail,
        (false, true) => Verdict::Inconclusive,
        (false, false) => Verdict::Pass,
    };
    RelativeVerdict {
        verdict,
        reasons,
        design_power: power,
        observed_power,
        suites,
    }
}

#[cfg(test)]
#[path = "relative_gate_v2_tests.rs"]
mod tests;
