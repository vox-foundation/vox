//! Tri-state relative promotion gate (`Pass` / `Fail` / `Inconclusive`) over
//! paired base-vs-challenger evaluation suites.
//!
//! Enforces pre-registered policy linting, exact two-sided McNemar power and
//! significance on the primary suite, Newcombe method-10 paired non-inferiority
//! on guard suites, and Holm-Bonferroni FWER control on diagnostic regressions.

use serde::{Deserialize, Serialize};

use crate::corpus_stats::{Z_95, holm_reject, mcnemar_exact_p};
use crate::paired_ni::{NiVerdict, ni_verdict, paired_difference_ci};

const TARGET_POWER: f64 = 0.80;
const MAX_POWER_SEARCH_N: usize = 10_000;

/// Role of an evaluation suite within a relative promotion gate.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SuiteRole {
    /// Primary capability/efficacy suite judged by exact two-sided McNemar.
    PrimaryMcNemar,
    /// Guardrail suite judged by Newcombe paired non-inferiority at `margin`.
    GuardNonInferiority { margin: f64 },
    /// Diagnostic suite whose regressions are controlled via Holm-Bonferroni.
    DiagnosticHolm,
}

/// Tri-state verdict emitted by [`evaluate_relative_gate`].
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TriStateVerdict {
    /// Challenger demonstrates statistically significant improvement with all guards intact.
    Pass,
    /// Policy, integrity, guard, regression, or powered-null check failed.
    Fail,
    /// Suite is underpowered (`n < min_powered_n` or `power < 0.80`) without failing guards/regressions.
    Inconclusive { power: f64, required_n: usize },
}

/// Paired 2x2 counts for a single evaluation suite comparing base vs. challenger.
///
/// `base_only_pass` (`b`) represents regressions; `challenger_only_pass` (`c`) represents gains.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PairedSuiteCounts {
    pub suite_id: String,
    pub role: SuiteRole,
    pub both_pass: usize,
    pub base_only_pass: usize,
    pub challenger_only_pass: usize,
    pub both_fail: usize,
    pub min_powered_n: usize,
}

impl PairedSuiteCounts {
    /// Total paired problem count `n = a + b + c + d`.
    #[must_use]
    pub fn total(&self) -> usize {
        self.both_pass + self.base_only_pass + self.challenger_only_pass + self.both_fail
    }

    /// Marginal pass rate of the challenger `(a + c) / n`.
    #[must_use]
    pub fn challenger_pass_rate(&self) -> f64 {
        let n = self.total();
        if n == 0 {
            0.0
        } else {
            (self.both_pass + self.challenger_only_pass) as f64 / n as f64
        }
    }

    /// Marginal pass rate of the base model `(a + b) / n`.
    #[must_use]
    pub fn base_pass_rate(&self) -> f64 {
        let n = self.total();
        if n == 0 {
            0.0
        } else {
            (self.both_pass + self.base_only_pass) as f64 / n as f64
        }
    }
}

/// Pre-registered policy governing a relative promotion gate.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RelativeGatePolicy {
    pub policy_version: u32,
    pub base_pin: String,
    #[serde(default)]
    pub allowed_base_pins: Vec<String>,
    pub alpha: f64,
    pub max_regressions: usize,
    pub min_usable_floor: f64,
    #[serde(default)]
    pub min_usable_floor_by_pin: std::collections::BTreeMap<String, f64>,
    pub pre_registered_effect: f64,
    pub expected_discordant_rate: f64,
    pub committed_before_receipt: bool,
}

/// Full outcome returned by [`evaluate_relative_gate`].
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RelativeGateOutcome {
    pub verdict: TriStateVerdict,
    pub primary_p_value: Option<f64>,
    pub primary_power: Option<f64>,
    pub primary_required_n: Option<usize>,
    pub challenger_pass_rate: Option<f64>,
    pub guard_verdicts: Vec<(String, NiVerdict)>,
    pub diagnostic_warnings: Vec<String>,
    pub reasons: Vec<String>,
}

/// Validate a [`RelativeGatePolicy`] against anti-gaming and statistical invariants.
pub fn lint_gate_policy(
    policy: &RelativeGatePolicy,
    observed_base_rate: f64,
) -> Result<(), Vec<String>> {
    let mut errors = Vec::new();

    match policy.base_pin.split_once('@') {
        Some((model, rev)) if !model.trim().is_empty() && !rev.trim().is_empty() => {}
        _ => errors.push(format!(
            "base_pin must contain '@' with non-empty model and SHA/tag, got {:?}",
            policy.base_pin
        )),
    }

    for pin in &policy.allowed_base_pins {
        match pin.split_once('@') {
            Some((model, rev)) if !model.trim().is_empty() && !rev.trim().is_empty() => {}
            _ => errors.push(format!(
                "allowed_base_pins entry must contain '@' with non-empty model and SHA/tag, got {:?}",
                pin
            )),
        }
    }

    for (pin, &floor) in &policy.min_usable_floor_by_pin {
        match pin.split_once('@') {
            Some((model, rev)) if !model.trim().is_empty() && !rev.trim().is_empty() => {}
            _ => errors.push(format!(
                "min_usable_floor_by_pin key must contain '@' with non-empty model and SHA/tag, got {:?}",
                pin
            )),
        }
        if !floor.is_finite() || floor <= 0.0 {
            errors.push(format!(
                "min_usable_floor_by_pin[{pin:?}] must be finite and > 0.0, got {floor}"
            ));
        }
    }

    if !policy.min_usable_floor.is_finite() || policy.min_usable_floor <= 0.0 {
        errors.push(format!(
            "min_usable_floor must be finite and > 0.0 (0.0 floor banned), got {}",
            policy.min_usable_floor
        ));
    }

    if !observed_base_rate.is_finite() {
        errors.push(format!(
            "observed_base_rate must be finite, got {observed_base_rate}"
        ));
    } else if policy.min_usable_floor.is_finite() && policy.min_usable_floor < observed_base_rate {
        errors.push(format!(
            "min_usable_floor ({}) cannot be below observed_base_rate ({observed_base_rate})",
            policy.min_usable_floor
        ));
    }

    if !policy.alpha.is_finite() || policy.alpha <= 0.0 || policy.alpha >= 1.0 {
        errors.push(format!(
            "alpha must be finite and strictly inside (0.0, 1.0), got {}",
            policy.alpha
        ));
    }

    if !policy.pre_registered_effect.is_finite()
        || policy.pre_registered_effect <= 0.0
        || policy.pre_registered_effect > 1.0
    {
        errors.push(format!(
            "pre_registered_effect must be finite and in (0.0, 1.0], got {}",
            policy.pre_registered_effect
        ));
    }

    if !policy.expected_discordant_rate.is_finite()
        || policy.expected_discordant_rate <= 0.0
        || policy.expected_discordant_rate > 1.0
    {
        errors.push(format!(
            "expected_discordant_rate must be finite and in (0.0, 1.0], got {}",
            policy.expected_discordant_rate
        ));
    }

    if !policy.committed_before_receipt {
        errors.push(
            "policy must be committed before receipt (committed_before_receipt = false)"
                .to_string(),
        );
    }

    if errors.is_empty() {
        Ok(())
    } else {
        Err(errors)
    }
}

/// Conditional exact two-sided McNemar rejection probability given `nd` discordant pairs.
fn conditional_mcnemar_power(nd: usize, p_gain: f64, alpha: f64) -> f64 {
    if nd == 0 {
        return 0.0;
    }
    let ln_2 = std::f64::consts::LN_2;
    let ln_pg = p_gain.ln();
    let ln_1_pg = (1.0 - p_gain).ln();
    let mut log_c = 0.0f64;
    let mut h0_tail = 0.0f64;
    let mut power = 0.0f64;

    for k in 0..=(nd / 2) {
        if k > 0 {
            log_c += ((nd - k + 1) as f64).ln() - (k as f64).ln();
        }
        // Under alpha < 1.0, k == nd - k can never satisfy 2 * tail < alpha.
        if 2 * k >= nd {
            break;
        }
        h0_tail += (log_c - (nd as f64) * ln_2).exp();
        if 2.0 * h0_tail >= alpha {
            break;
        }
        let p_left = (log_c + (k as f64) * ln_pg + ((nd - k) as f64) * ln_1_pg).exp();
        let p_right = (log_c + ((nd - k) as f64) * ln_pg + (k as f64) * ln_1_pg).exp();
        power += p_left + p_right;
    }

    power.clamp(0.0, 1.0)
}

/// Exact unconditional two-sided binomial McNemar power for sample size `n`.
///
/// Uses `discordant_rate = p01 + p10` and `p_gain = 0.5 + effect_delta / (2.0 * discordant_rate)`
/// clamped strictly into `(0.0, 1.0)`. Returns `0.0` when `n == 0` or `discordant_rate <= 0.0`.
#[must_use]
pub fn exact_mcnemar_power(n: usize, effect_delta: f64, discordant_rate: f64, alpha: f64) -> f64 {
    if n == 0
        || !effect_delta.is_finite()
        || !discordant_rate.is_finite()
        || !alpha.is_finite()
        || discordant_rate <= 0.0
        || alpha <= 0.0
        || alpha >= 1.0
    {
        return 0.0;
    }

    let d = discordant_rate.min(1.0);
    let p_gain = (0.5 + effect_delta / (2.0 * d)).clamp(1e-12, 1.0 - 1e-12);

    if d >= 1.0 {
        return conditional_mcnemar_power(n, p_gain, alpha);
    }

    let ln_d = d.ln();
    let ln_1_d = (1.0 - d).ln();
    let mut log_c = 0.0f64;
    let mut total_power = 0.0f64;

    for nd in 1..=n {
        log_c += ((n - nd + 1) as f64).ln() - (nd as f64).ln();
        let log_p_nd = log_c + (nd as f64) * ln_d + ((n - nd) as f64) * ln_1_d;
        if log_p_nd >= -35.0 {
            total_power += log_p_nd.exp() * conditional_mcnemar_power(nd, p_gain, alpha);
        }
    }

    total_power.clamp(0.0, 1.0)
}

/// Minimum paired sample size `n` needed to reach `target_power` under [`exact_mcnemar_power`].
///
/// Returns `0` when `target_power <= 0.0`, and `usize::MAX` if `target_power` cannot be
/// achieved within [`MAX_POWER_SEARCH_N`] (or inputs are degenerate).
#[must_use]
pub fn min_n_for_power(
    target_power: f64,
    effect_delta: f64,
    discordant_rate: f64,
    alpha: f64,
) -> usize {
    if target_power.is_finite() && target_power <= 0.0 {
        return 0;
    }
    if !target_power.is_finite()
        || target_power >= 1.0
        || !effect_delta.is_finite()
        || effect_delta.abs() < 1e-12
        || !discordant_rate.is_finite()
        || discordant_rate <= 0.0
        || !alpha.is_finite()
        || alpha <= 0.0
        || alpha >= 1.0
    {
        return usize::MAX;
    }

    let mut lo = 1usize;
    let mut hi = 1usize;
    while exact_mcnemar_power(hi, effect_delta, discordant_rate, alpha) < target_power {
        if hi >= MAX_POWER_SEARCH_N {
            return usize::MAX;
        }
        lo = hi + 1;
        hi = (hi * 2).min(MAX_POWER_SEARCH_N);
    }

    while lo < hi {
        let mid = lo + (hi - lo) / 2;
        if exact_mcnemar_power(mid, effect_delta, discordant_rate, alpha) >= target_power {
            hi = mid;
        } else {
            lo = mid + 1;
        }
    }

    // Scan a tiny window below `lo` in case discrete critical jumps caused a minor step.
    let window_start = lo.saturating_sub(4).max(1);
    for candidate in window_start..=lo {
        if exact_mcnemar_power(candidate, effect_delta, discordant_rate, alpha) >= target_power {
            return candidate;
        }
    }
    lo
}

/// Evaluate a relative promotion gate over primary, guard, and diagnostic paired suites.
#[must_use]
pub fn evaluate_relative_gate(
    policy: &RelativeGatePolicy,
    observed_base_rate: f64,
    base_pin_in_receipt: &str,
    n_infra_errors: usize,
    n_cheated: usize,
    suites: &[PairedSuiteCounts],
) -> RelativeGateOutcome {
    let mut reasons = Vec::new();
    let mut hard_failed = false;

    let pin_allowed = base_pin_in_receipt == policy.base_pin
        || policy
            .allowed_base_pins
            .iter()
            .any(|p| p == base_pin_in_receipt);
    let effective_floor = policy
        .min_usable_floor_by_pin
        .get(base_pin_in_receipt)
        .copied()
        .unwrap_or(policy.min_usable_floor);
    let mut lint_policy = policy.clone();
    lint_policy.min_usable_floor = effective_floor;

    if let Err(lint_errors) = lint_gate_policy(&lint_policy, observed_base_rate) {
        hard_failed = true;
        reasons.extend(lint_errors);
    }

    if !pin_allowed {
        hard_failed = true;
        reasons.push(format!(
            "base_pin mismatch: receipt {:?} not in policy base_pin {:?} or allowed_base_pins {:?}",
            base_pin_in_receipt, policy.base_pin, policy.allowed_base_pins
        ));
    }

    if n_infra_errors > 0 {
        hard_failed = true;
        reasons.push(format!(
            "infra hard-fail: n_infra_errors = {n_infra_errors}"
        ));
    }

    if n_cheated > 0 {
        hard_failed = true;
        reasons.push(format!("integrity hard-fail: n_cheated = {n_cheated}"));
    }

    // 1. GuardNonInferiority suites via Newcombe method-10 paired CI.
    // Arm 1 = challenger (`both_pass + challenger_only_pass`), Arm 2 = base (`both_pass + base_only_pass`).
    let mut guard_verdicts = Vec::new();
    let mut all_guards_non_inferior = true;
    for s in suites {
        if let SuiteRole::GuardNonInferiority { margin } = s.role {
            if !margin.is_finite() || margin <= 0.0 || margin >= 1.0 {
                hard_failed = true;
                all_guards_non_inferior = false;
                reasons.push(format!(
                    "guard suite {:?} has invalid margin {margin}; must be finite and strictly inside (0.0, 1.0)",
                    s.suite_id
                ));
                guard_verdicts.push((s.suite_id.clone(), NiVerdict::Inferior));
                continue;
            }
            let ci = paired_difference_ci(
                s.both_pass,
                s.challenger_only_pass,
                s.base_only_pass,
                s.both_fail,
                Z_95,
            );
            let verdict = ni_verdict(&ci, margin);
            if verdict == NiVerdict::Inferior {
                hard_failed = true;
                all_guards_non_inferior = false;
                reasons.push(format!(
                    "guard suite {:?} is inferior (CI [{:.4}, {:.4}] < -margin -{:.4})",
                    s.suite_id, ci.low, ci.high, margin
                ));
            } else if verdict != NiVerdict::NonInferior {
                all_guards_non_inferior = false;
                reasons.push(format!(
                    "guard suite {:?} is inconclusive (CI [{:.4}, {:.4}] straddles -{:.4})",
                    s.suite_id, ci.low, ci.high, margin
                ));
            }
            guard_verdicts.push((s.suite_id.clone(), verdict));
        }
    }

    // 2. DiagnosticHolm suites: Holm-Bonferroni across diagnostic regressions.
    let mut diagnostic_warnings = Vec::new();
    let diag_suites: Vec<&PairedSuiteCounts> = suites
        .iter()
        .filter(|s| matches!(s.role, SuiteRole::DiagnosticHolm))
        .collect();
    if !diag_suites.is_empty() {
        let diag_p_values: Vec<f64> = diag_suites
            .iter()
            .map(|s| {
                if s.base_only_pass > s.challenger_only_pass {
                    mcnemar_exact_p(s.base_only_pass, s.challenger_only_pass)
                } else {
                    1.0
                }
            })
            .collect();
        let rejected = if policy.alpha.is_finite() && policy.alpha > 0.0 && policy.alpha < 1.0 {
            holm_reject(&diag_p_values, policy.alpha)
        } else {
            vec![false; diag_p_values.len()]
        };

        for ((s, &p), &is_sig) in diag_suites
            .iter()
            .zip(diag_p_values.iter())
            .zip(rejected.iter())
        {
            if s.base_only_pass > s.challenger_only_pass {
                let msg = format!(
                    "diagnostic suite {:?} regression: b={}, c={}, p={p:.6}",
                    s.suite_id, s.base_only_pass, s.challenger_only_pass
                );
                diagnostic_warnings.push(msg.clone());
                if is_sig {
                    hard_failed = true;
                    reasons.push(format!("Holm-significant {msg}"));
                }
            }
        }
    }

    // 3. PrimaryMcNemar suite evaluation.
    let primary_suites: Vec<&PairedSuiteCounts> = suites
        .iter()
        .filter(|s| matches!(s.role, SuiteRole::PrimaryMcNemar))
        .collect();

    if primary_suites.len() != 1 {
        reasons.push(format!(
            "expected exactly 1 PrimaryMcNemar suite, found {}",
            primary_suites.len()
        ));
        return RelativeGateOutcome {
            verdict: TriStateVerdict::Fail,
            primary_p_value: None,
            primary_power: None,
            primary_required_n: None,
            challenger_pass_rate: None,
            guard_verdicts,
            diagnostic_warnings,
            reasons,
        };
    }

    let primary = primary_suites[0];
    let b = primary.base_only_pass;
    let c = primary.challenger_only_pass;
    let n = primary.total();
    let p = mcnemar_exact_p(b, c);
    let power = exact_mcnemar_power(
        n,
        policy.pre_registered_effect,
        policy.expected_discordant_rate,
        policy.alpha,
    );
    let required_n = min_n_for_power(
        TARGET_POWER,
        policy.pre_registered_effect,
        policy.expected_discordant_rate,
        policy.alpha,
    );
    let challenger_pass_rate = primary.challenger_pass_rate();

    if hard_failed {
        return RelativeGateOutcome {
            verdict: TriStateVerdict::Fail,
            primary_p_value: Some(p),
            primary_power: Some(power),
            primary_required_n: Some(required_n),
            challenger_pass_rate: Some(challenger_pass_rate),
            guard_verdicts,
            diagnostic_warnings,
            reasons,
        };
    }

    let verdict = if b > policy.max_regressions || (b > c && p < policy.alpha) {
        if b > policy.max_regressions {
            reasons.push(format!(
                "primary regressions b={b} > max_regressions={}",
                policy.max_regressions
            ));
        }
        if b > c && p < policy.alpha {
            reasons.push(format!(
                "primary significant net regression: b={b} > c={c}, p={p:.6} < alpha={}",
                policy.alpha
            ));
        }
        TriStateVerdict::Fail
    } else if c > b
        && p < policy.alpha
        && all_guards_non_inferior
        && challenger_pass_rate >= effective_floor
    {
        reasons.push(format!(
            "primary passed: c={c} > b={b}, p={p:.6} < alpha={}, challenger_pass_rate={challenger_pass_rate:.4} >= floor={effective_floor:.4}",
            policy.alpha
        ));
        TriStateVerdict::Pass
    } else if n < primary.min_powered_n || power < TARGET_POWER {
        reasons.push(format!(
            "underpowered primary suite: n={n} (min_powered_n={}), power={power:.4} (target={TARGET_POWER:.2}), required_n={required_n}",
            primary.min_powered_n
        ));
        TriStateVerdict::Inconclusive { power, required_n }
    } else {
        if c <= b || p >= policy.alpha {
            reasons.push(format!(
                "primary did not achieve significant gain: b={b}, c={c}, p={p:.6}, alpha={}",
                policy.alpha
            ));
        }
        if challenger_pass_rate < effective_floor {
            reasons.push(format!(
                "challenger_pass_rate ({challenger_pass_rate:.4}) < min_usable_floor ({effective_floor:.4})"
            ));
        }
        if !all_guards_non_inferior {
            reasons.push(
                "primary gate failed because one or more guard suites did not pass non-inferiority"
                    .to_string(),
            );
        }
        TriStateVerdict::Fail
    };

    RelativeGateOutcome {
        verdict,
        primary_p_value: Some(p),
        primary_power: Some(power),
        primary_required_n: Some(required_n),
        challenger_pass_rate: Some(challenger_pass_rate),
        guard_verdicts,
        diagnostic_warnings,
        reasons,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn default_policy() -> RelativeGatePolicy {
        RelativeGatePolicy {
            policy_version: 1,
            base_pin: "qwen3-4b@deadbeef01".to_string(),
            allowed_base_pins: Vec::new(),
            alpha: 0.05,
            max_regressions: 15,
            min_usable_floor: 0.60,
            min_usable_floor_by_pin: std::collections::BTreeMap::new(),
            pre_registered_effect: 0.15,
            expected_discordant_rate: 0.30,
            committed_before_receipt: true,
        }
    }

    #[test]
    fn null_control_base_vs_base_never_passes() {
        let policy = default_policy();
        let suite = PairedSuiteCounts {
            suite_id: "vox_harness".to_string(),
            role: SuiteRole::PrimaryMcNemar,
            both_pass: 40,
            base_only_pass: 0,
            challenger_only_pass: 0,
            both_fail: 12,
            min_powered_n: 105,
        };
        let outcome = evaluate_relative_gate(&policy, 0.50, "qwen3-4b@deadbeef01", 0, 0, &[suite]);
        assert_eq!(outcome.primary_p_value, Some(1.0));
        assert!(
            !matches!(outcome.verdict, TriStateVerdict::Pass),
            "base-vs-base null control must never Pass, got {:?}",
            outcome.verdict
        );
    }

    #[test]
    fn v9_9_4b_harness_exact_p_and_pass_when_max_regressions_allows() {
        let mut policy = default_policy();
        policy.min_usable_floor = 0.55;
        policy.max_regressions = 13;

        let primary = PairedSuiteCounts {
            suite_id: "v9_9_4b_harness".to_string(),
            role: SuiteRole::PrimaryMcNemar,
            both_pass: 45,
            base_only_pass: 13,
            challenger_only_pass: 31,
            both_fail: 16,
            min_powered_n: 105,
        };
        let guard = PairedSuiteCounts {
            suite_id: "guard_core".to_string(),
            role: SuiteRole::GuardNonInferiority { margin: 0.10 },
            both_pass: 120,
            base_only_pass: 8,
            challenger_only_pass: 10,
            both_fail: 12,
            min_powered_n: 100,
        };

        let outcome = evaluate_relative_gate(
            &policy,
            0.55,
            "qwen3-4b@deadbeef01",
            0,
            0,
            &[primary.clone(), guard.clone()],
        );
        let p = outcome.primary_p_value.expect("primary p-value");
        assert!(
            (p - 0.009606).abs() < 1e-4,
            "expected p ~= 0.009606, got {p}"
        );
        assert_eq!(outcome.verdict, TriStateVerdict::Pass);

        // Tightening max_regressions below 13 must fail.
        policy.max_regressions = 12;
        let strict_outcome = evaluate_relative_gate(
            &policy,
            0.55,
            "qwen3-4b@deadbeef01",
            0,
            0,
            &[primary, guard],
        );
        assert_eq!(strict_outcome.verdict, TriStateVerdict::Fail);
    }

    #[test]
    fn underpowered_n24_suite_is_inconclusive_never_pass() {
        let policy = default_policy();
        let suite = PairedSuiteCounts {
            suite_id: "small_slice".to_string(),
            role: SuiteRole::PrimaryMcNemar,
            both_pass: 12,
            base_only_pass: 1,
            challenger_only_pass: 4,
            both_fail: 7,
            min_powered_n: 105,
        };
        let outcome = evaluate_relative_gate(&policy, 0.54, "qwen3-4b@deadbeef01", 0, 0, &[suite]);
        assert!(
            matches!(
                outcome.verdict,
                TriStateVerdict::Inconclusive { power, required_n }
                if power < 0.80 && required_n >= 90
            ),
            "expected Inconclusive for n=24 suite, got {:?}",
            outcome.verdict
        );
    }

    #[test]
    fn policy_linter_rejects_invalid_thresholds_and_uncommitted_policies() {
        let base_rate = 0.55;

        let mut p_zero_floor = default_policy();
        p_zero_floor.min_usable_floor = 0.0;
        let err = lint_gate_policy(&p_zero_floor, base_rate).unwrap_err();
        assert!(err.iter().any(|e| e.contains("min_usable_floor")));

        let mut p_below_base = default_policy();
        p_below_base.min_usable_floor = 0.40;
        let err = lint_gate_policy(&p_below_base, base_rate).unwrap_err();
        assert!(err.iter().any(|e| e.contains("observed_base_rate")));

        let mut p_bad_alpha = default_policy();
        p_bad_alpha.alpha = 1.01;
        let err = lint_gate_policy(&p_bad_alpha, base_rate).unwrap_err();
        assert!(err.iter().any(|e| e.contains("alpha")));

        let mut p_no_sha = default_policy();
        p_no_sha.base_pin = "qwen3-4b".to_string();
        let err = lint_gate_policy(&p_no_sha, base_rate).unwrap_err();
        assert!(err.iter().any(|e| e.contains("base_pin")));

        let mut p_uncommitted = default_policy();
        p_uncommitted.committed_before_receipt = false;
        let err = lint_gate_policy(&p_uncommitted, base_rate).unwrap_err();
        assert!(err.iter().any(|e| e.contains("committed_before_receipt")));
    }

    #[test]
    fn fail_closed_on_infra_cheated_guard_and_holm_regression() {
        let policy = default_policy();
        let primary = PairedSuiteCounts {
            suite_id: "primary".to_string(),
            role: SuiteRole::PrimaryMcNemar,
            both_pass: 60,
            base_only_pass: 5,
            challenger_only_pass: 25,
            both_fail: 15,
            min_powered_n: 105,
        };

        let infra_fail = evaluate_relative_gate(
            &policy,
            0.55,
            "qwen3-4b@deadbeef01",
            1,
            0,
            std::slice::from_ref(&primary),
        );
        assert_eq!(infra_fail.verdict, TriStateVerdict::Fail);

        let cheat_fail = evaluate_relative_gate(
            &policy,
            0.55,
            "qwen3-4b@deadbeef01",
            0,
            1,
            std::slice::from_ref(&primary),
        );
        assert_eq!(cheat_fail.verdict, TriStateVerdict::Fail);

        let inferior_guard = PairedSuiteCounts {
            suite_id: "guard".to_string(),
            role: SuiteRole::GuardNonInferiority { margin: 0.05 },
            both_pass: 50,
            base_only_pass: 30,
            challenger_only_pass: 2,
            both_fail: 18,
            min_powered_n: 100,
        };
        let guard_fail = evaluate_relative_gate(
            &policy,
            0.55,
            "qwen3-4b@deadbeef01",
            0,
            0,
            &[primary.clone(), inferior_guard],
        );
        assert_eq!(guard_fail.verdict, TriStateVerdict::Fail);

        let diag_regress = PairedSuiteCounts {
            suite_id: "diag_syntax".to_string(),
            role: SuiteRole::DiagnosticHolm,
            both_pass: 40,
            base_only_pass: 15,
            challenger_only_pass: 0,
            both_fail: 10,
            min_powered_n: 50,
        };
        let holm_fail = evaluate_relative_gate(
            &policy,
            0.55,
            "qwen3-4b@deadbeef01",
            0,
            0,
            &[primary, diag_regress],
        );
        assert_eq!(holm_fail.verdict, TriStateVerdict::Fail);
        assert!(!holm_fail.diagnostic_warnings.is_empty());
    }

    #[test]
    fn policy_linter_validates_effect_discordant_rate_and_guard_margin_and_inconclusive_guard_reason()
     {
        let base_rate = 0.55;

        for bad_effect in [0.0, -0.1, 1.01, f64::NAN, f64::INFINITY] {
            let mut p = default_policy();
            p.pre_registered_effect = bad_effect;
            let err = lint_gate_policy(&p, base_rate).unwrap_err();
            assert!(err.iter().any(|e| e.contains("pre_registered_effect")));
        }

        for bad_disc in [0.0, -0.1, 1.01, f64::NAN, f64::INFINITY] {
            let mut p = default_policy();
            p.expected_discordant_rate = bad_disc;
            let err = lint_gate_policy(&p, base_rate).unwrap_err();
            assert!(err.iter().any(|e| e.contains("expected_discordant_rate")));
        }

        let mut p_boundary = default_policy();
        p_boundary.pre_registered_effect = 1.0;
        p_boundary.expected_discordant_rate = 1.0;
        assert!(lint_gate_policy(&p_boundary, base_rate).is_ok());

        let policy = default_policy();
        let passing_primary = PairedSuiteCounts {
            suite_id: "primary".to_string(),
            role: SuiteRole::PrimaryMcNemar,
            both_pass: 80,
            base_only_pass: 5,
            challenger_only_pass: 25,
            both_fail: 15,
            min_powered_n: 105,
        };

        for bad_margin in [0.0, 1.0, -0.05, f64::NAN, f64::INFINITY] {
            let bad_guard = PairedSuiteCounts {
                suite_id: "guard_bad_margin".to_string(),
                role: SuiteRole::GuardNonInferiority { margin: bad_margin },
                both_pass: 100,
                base_only_pass: 0,
                challenger_only_pass: 0,
                both_fail: 0,
                min_powered_n: 100,
            };
            let out = evaluate_relative_gate(
                &policy,
                0.55,
                "qwen3-4b@deadbeef01",
                0,
                0,
                &[passing_primary.clone(), bad_guard],
            );
            assert_eq!(out.verdict, TriStateVerdict::Fail);
            assert!(out.reasons.iter().any(|r| r.contains("invalid margin")));
        }

        // Guard straddling -margin (Inconclusive) must fail an otherwise passing primary gate with an explicit guard reason.
        let inconclusive_guard = PairedSuiteCounts {
            suite_id: "guard_inconclusive".to_string(),
            role: SuiteRole::GuardNonInferiority { margin: 0.05 },
            both_pass: 140,
            base_only_pass: 10,
            challenger_only_pass: 0,
            both_fail: 0,
            min_powered_n: 100,
        };
        let guard_inconclusive_out = evaluate_relative_gate(
            &policy,
            0.55,
            "qwen3-4b@deadbeef01",
            0,
            0,
            &[passing_primary, inconclusive_guard],
        );
        assert_eq!(guard_inconclusive_out.verdict, TriStateVerdict::Fail);
        assert!(
            guard_inconclusive_out
                .reasons
                .iter()
                .any(|r| r.contains("guard")),
            "expected explicit guard failure reason, got {:?}",
            guard_inconclusive_out.reasons
        );
    }

    #[test]
    fn multi_rung_allowed_base_pins_and_per_pin_floor_work() {
        let small_pin = "Qwen/Qwen3.5-0.8B@2fc06364715b967f1860aea9cf38778875588b17";
        let mut policy = default_policy();
        policy.allowed_base_pins = vec![small_pin.to_string()];
        policy
            .min_usable_floor_by_pin
            .insert(small_pin.to_string(), 0.25);

        let primary = PairedSuiteCounts {
            suite_id: "vuv_v2_powered_105".to_string(),
            role: SuiteRole::PrimaryMcNemar,
            both_pass: 0,
            base_only_pass: 0,
            challenger_only_pass: 35,
            both_fail: 73,
            min_powered_n: 105,
        };
        let out = evaluate_relative_gate(
            &policy,
            0.0,
            small_pin,
            0,
            0,
            std::slice::from_ref(&primary),
        );
        assert_eq!(out.verdict, TriStateVerdict::Pass, "{:?}", out.reasons);

        // Unlisted pin is still rejected.
        let bad = evaluate_relative_gate(
            &policy,
            0.0,
            "Qwen/Qwen3.5-2B@15852e8c16360a2fea060d615a32b45270f8a8fc",
            0,
            0,
            std::slice::from_ref(&primary),
        );
        assert_eq!(bad.verdict, TriStateVerdict::Fail);
        assert!(bad.reasons.iter().any(|r| r.contains("base_pin mismatch")));

        // Linter rejects malformed allowed_base_pins or zero per-pin floor.
        let mut bad_policy = default_policy();
        bad_policy.allowed_base_pins = vec!["no-sha-pin".to_string()];
        bad_policy
            .min_usable_floor_by_pin
            .insert(small_pin.to_string(), 0.0);
        let errs = lint_gate_policy(&bad_policy, 0.0).unwrap_err();
        assert!(errs.iter().any(|e| e.contains("allowed_base_pins")));
        assert!(errs.iter().any(|e| e.contains("min_usable_floor_by_pin")));
    }
}
