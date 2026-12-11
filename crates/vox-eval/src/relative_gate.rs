//! Relative spoke gate: an adapter against its own frozen base on identical items.
//!
//! The rule and its numbers come from a pre-registered `relative_v2` policy file.
//! Absolute pass rates are reported and never decide the verdict.

use crate::corpus_stats::mcnemar_exact_p;
use crate::reasoning_slice::mcnemar_power;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

/// Value of a policy's `rule` key that selects this gate.
pub const RELATIVE_RULE: &str = "relative_v2";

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

fn evaluate(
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
    };
    let paired = match observation {
        Some(o) => pair_items(&o.adapter, &o.base),
        None => Err("no observation was supplied".to_string()),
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

/// Judge an adapter against its base. Only the primary suite decides the verdict;
/// side suites are paired and reported.
#[must_use]
pub fn judge(policy: &RelativePolicy, observations: &[SuiteObservation]) -> RelativeVerdict {
    let rule = &policy.primary;
    let find = |suite: &str| observations.iter().find(|o| o.suite == suite);
    let mut reasons = Vec::new();

    let primary = evaluate(
        find(&rule.suite),
        &rule.suite,
        SuiteRole::Primary,
        &mut reasons,
    );
    let mut verdict = Verdict::Inconclusive;
    let (mut power, mut observed_power) = (0.0, 0.0);
    if let (Some(c), Some(p)) = (primary.counts, primary.p_value) {
        power = design_power(c.n, rule.effect, rule.design_discordance, rule.alpha);
        if c.n > 0 {
            let observed = (c.gains + c.losses) as f64 / c.n as f64;
            observed_power = design_power(c.n, rule.effect, observed.max(rule.effect), rule.alpha);
        }
        let significant = p < rule.alpha;
        let head = format!(
            "{}: {} gains and {} losses over {} items, two-sided p = {p:.4}",
            rule.suite, c.gains, c.losses, c.n
        );
        if significant && c.losses > c.gains {
            verdict = Verdict::Fail;
            reasons.push(format!("{head}; significantly worse than the base"));
        } else if !(significant && c.gains > c.losses) {
            reasons.push(format!("{head}; not significantly better than the base"));
        } else if power < rule.min_power {
            reasons.push(format!(
                "{head}; better, but design power {power:.3} is below {:.2}",
                rule.min_power
            ));
        } else {
            verdict = Verdict::Pass;
            reasons.push(format!("{head}; significantly better than the base"));
        }
    }

    let mut suites = vec![primary];
    for name in &policy.combined_of {
        let mut side = evaluate(find(name), name, SuiteRole::Diagnostic, &mut reasons);
        if side.counts.is_some_and(|c| c.n >= policy.guards.min_n) {
            side.role = SuiteRole::Guard;
        }
        suites.push(side);
    }

    RelativeVerdict {
        verdict,
        reasons,
        design_power: power,
        observed_power,
        suites,
    }
}

#[cfg(test)]
#[path = "relative_gate_tests.rs"]
mod tests;
