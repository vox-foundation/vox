//! Lint over gate policies and the receipts that judge them. Pure over values; the one
//! file-reading helper is [`base_rates_from_index`].
//!
//! A gate that cannot fail, that sits below the base it is meant to beat, or whose policy was
//! written after the result it judges is not a gate.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use serde_json::Value;
use vox_eval::relative_gate_v2::{RELATIVE_RULE, RelativePolicy};
use vox_populi::mens::frozen_baselines;

/// Every problem with `policy`; empty when it is sound. `base_rates` maps a suite name to the
/// pass rates of its tracked frozen base reports.
pub fn lint_policy_value(policy: &Value, base_rates: &BTreeMap<String, Vec<f64>>) -> Vec<String> {
    if policy.get("rule").and_then(Value::as_str) == Some(RELATIVE_RULE) {
        lint_relative(policy)
    } else {
        lint_legacy(policy, base_rates)
    }
}

fn lint_legacy(policy: &Value, base_rates: &BTreeMap<String, Vec<f64>>) -> Vec<String> {
    let mut errors = Vec::new();
    let Some(suites) = policy.get("suites").and_then(Value::as_object) else {
        return errors;
    };
    for (name, gate) in suites {
        let number = |key: &str| gate.get(key).and_then(Value::as_f64);
        for key in ["min_pass_rate", "min_group_pass_rate"] {
            if number(key) == Some(0.0) {
                errors.push(format!("{name}: {key} is 0.0, a floor nothing can fail"));
            }
        }
        if let Some(floor) = number("min_pass_rate") {
            let base = base_rates
                .get(name)
                .into_iter()
                .flatten()
                .copied()
                .fold(f64::NEG_INFINITY, f64::max);
            if floor < base {
                errors.push(format!(
                    "{name}: min_pass_rate {floor} is below the frozen base pass rate {base}"
                ));
            }
        }
        if let Some(p) = number("max_mcnemar_p").filter(|p| *p >= 1.0) {
            errors.push(format!(
                "{name}: max_mcnemar_p {p} >= 1 disables the McNemar test"
            ));
        }
    }
    errors
}

fn lint_relative(policy: &Value) -> Vec<String> {
    // Unknown keys (an absolute floor, say) are rejected by the policy type itself.
    let p: RelativePolicy = match serde_json::from_value(policy.clone()) {
        Ok(p) => p,
        Err(e) => return vec![format!("not a valid {RELATIVE_RULE} policy: {e}")],
    };
    let mut errors = Vec::new();
    for (name, x) in [
        ("primary.alpha", p.primary.alpha),
        ("primary.min_power", p.primary.min_power),
        ("diagnostics.holm_alpha", p.diagnostics.holm_alpha),
        ("guards.ni_margin", p.guards.ni_margin),
    ] {
        if !(x > 0.0 && x < 1.0) {
            errors.push(format!("{name} {x} must lie strictly between 0 and 1"));
        }
    }
    if !p.guards.ni_z.is_finite() || p.guards.ni_z <= 0.0 {
        errors.push(format!("guards.ni_z {} must be positive", p.guards.ni_z));
    }
    let (effect, psi) = (p.primary.effect, p.primary.design_discordance);
    if !(0.0 < effect && effect < psi && psi <= 1.0) {
        errors.push(format!(
            "primary.effect {effect} must satisfy 0 < effect < design_discordance <= 1 (design_discordance {psi})"
        ));
    }
    if p.primary.suite.is_empty() {
        errors.push("primary.suite is empty".to_string());
    }
    if p.combined_of.contains(&p.primary.suite) {
        errors.push(format!(
            "primary suite {} is listed in combined_of",
            p.primary.suite
        ));
    }
    if p.combined_of.iter().collect::<BTreeSet<_>>().len() != p.combined_of.len() {
        errors.push("combined_of lists a suite twice".to_string());
    }
    errors
}

/// Every problem with `receipt`. Only a receipt that carries a `verdict` is a relative receipt;
/// it must name the policy commit and that commit must not be later than the receipt.
#[cfg_attr(not(test), allow(dead_code))]
pub fn lint_receipt(receipt: &Value) -> Vec<String> {
    if receipt.get("verdict").is_none() {
        return Vec::new();
    }
    let committed = receipt.get("policy_commit_unix").and_then(Value::as_u64);
    let named = receipt
        .get("policy_commit")
        .and_then(Value::as_str)
        .is_some_and(|c| !c.is_empty());
    let (Some(committed), true) = (committed, named) else {
        return vec!["missing policy commit (policy_commit and policy_commit_unix)".to_string()];
    };
    let Some(made) = receipt.get("timestamp_unix").and_then(Value::as_u64) else {
        return vec!["receipt has no timestamp_unix".to_string()];
    };
    if committed > made {
        return vec![format!(
            "policy committed after the receipt it judges (policy {committed}, receipt {made})"
        )];
    }
    Vec::new()
}

/// Suite name -> pass rates of every tracked frozen base report.
pub fn base_rates_from_index(root: &Path) -> Result<BTreeMap<String, Vec<f64>>, String> {
    let index = frozen_baselines::load_index(root)?;
    let mut rates: BTreeMap<String, Vec<f64>> = BTreeMap::new();
    for entry in index.entries.values() {
        for suite in entry.suites.keys() {
            let report = frozen_baselines::load_base_report(root, entry, suite)?;
            rates
                .entry(suite.clone())
                .or_default()
                .push(report.pass_rate);
        }
    }
    Ok(rates)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    const HARNESS: &str = "mens/config/eval-gates-harness.v2.yaml";
    const RUST: &str = "mens/config/eval-gates-rust.v2.yaml";

    fn root() -> std::path::PathBuf {
        vox_corpus::training::contract::find_workspace_root().unwrap()
    }

    fn committed(rel: &str) -> Value {
        super::super::policy::load_policy_value(&root().join(rel)).unwrap()
    }

    fn rates(suite: &str, rate: f64) -> BTreeMap<String, Vec<f64>> {
        BTreeMap::from([(suite.to_string(), vec![rate])])
    }

    fn mentions(errors: &[String], words: &[&str]) -> bool {
        errors.iter().any(|e| words.iter().all(|w| e.contains(w)))
    }

    #[test]
    fn a_zero_floor_and_a_disabled_mcnemar_test_are_rejected() {
        // The shape of the retired per-size harness policy's condense suite.
        let policy = json!({ "suites": { "condense": {
            "min_pass_rate": 0.0, "max_mcnemar_p": 1.01, "block": true } } });
        let errors = lint_policy_value(&policy, &BTreeMap::new());
        assert!(mentions(&errors, &["condense", "0.0"]), "{errors:?}");
        assert!(
            mentions(&errors, &["condense", "max_mcnemar_p"]),
            "{errors:?}"
        );

        let one = json!({ "suites": { "s": { "min_pass_rate": 0.5, "max_mcnemar_p": 1.0 } } });
        assert!(mentions(
            &lint_policy_value(&one, &BTreeMap::new()),
            &["max_mcnemar_p"]
        ));
    }

    #[test]
    fn a_floor_below_the_frozen_base_is_rejected() {
        let policy = |floor: f64| json!({ "suites": { "vox_native": { "min_pass_rate": floor } } });
        let base = rates("vox_native", 0.3889);
        let errors = lint_policy_value(&policy(0.30), &base);
        assert!(
            mentions(&errors, &["vox_native", "0.3", "0.3889"]),
            "{errors:?}"
        );
        assert!(lint_policy_value(&policy(0.4444), &base).is_empty());
        // No base on record for the suite: nothing to compare against.
        assert!(lint_policy_value(&policy(0.30), &BTreeMap::new()).is_empty());
    }

    #[test]
    fn a_relative_policy_cannot_carry_an_absolute_floor() {
        let mut policy = committed(HARNESS);
        policy["primary"]["min_pass_rate"] = json!(0.6);
        let errors = lint_policy_value(&policy, &BTreeMap::new());
        assert!(mentions(&errors, &["min_pass_rate"]), "{errors:?}");
    }

    #[test]
    fn relative_numbers_are_range_checked() {
        let cases = [
            ("/primary/alpha", json!(0.0)),
            ("/primary/alpha", json!(1.0)),
            ("/primary/min_power", json!(1.5)),
            ("/diagnostics/holm_alpha", json!(0.0)),
            ("/guards/ni_margin", json!(1.0)),
            ("/guards/ni_z", json!(0.0)),
            ("/primary/effect", json!(0.0)),
            ("/primary/effect", json!(0.30)),
            ("/primary/design_discordance", json!(1.5)),
            ("/primary/suite", json!("")),
            ("/primary/suite", json!("condense")),
            ("/combined_of", json!(["condense", "condense"])),
        ];
        for (pointer, value) in cases {
            let mut policy = committed(HARNESS);
            *policy.pointer_mut(pointer).unwrap() = value.clone();
            let errors = lint_policy_value(&policy, &BTreeMap::new());
            assert!(!errors.is_empty(), "{pointer} = {value} was accepted");
        }
    }

    #[test]
    fn a_receipt_must_name_a_policy_commit_not_later_than_itself() {
        let receipt = |commit: Value, unix: Value| {
            json!({ "verdict": "pass", "timestamp_unix": 1_000,
                    "policy_commit": commit, "policy_commit_unix": unix })
        };
        let ok = receipt(json!("abc1234"), json!(999));
        assert!(lint_receipt(&ok).is_empty());
        assert!(lint_receipt(&receipt(json!("abc1234"), json!(1_000))).is_empty());

        let late = lint_receipt(&receipt(json!("abc1234"), json!(1_001)));
        assert!(
            mentions(&late, &["policy committed after the receipt it judges"]),
            "{late:?}"
        );
        for missing in [
            receipt(Value::Null, json!(1)),
            receipt(json!("abc"), Value::Null),
        ] {
            assert!(mentions(
                &lint_receipt(&missing),
                &["missing policy commit"]
            ));
        }
        assert!(
            !lint_receipt(&json!({ "verdict": "pass", "policy_commit": "a",
                                       "policy_commit_unix": 1 }))
            .is_empty()
        );
        // A legacy receipt has no verdict and is not judged here.
        assert!(lint_receipt(&json!({ "overall_passed": true })).is_empty());
    }

    #[test]
    fn the_committed_policies_are_sound_and_say_the_results_were_seen() {
        let base_rates = base_rates_from_index(&root()).unwrap();
        assert!(!base_rates["vox_native"].is_empty());
        for rel in [HARNESS, RUST] {
            let policy = committed(rel);
            assert!(lint_policy_value(&policy, &base_rates).is_empty(), "{rel}");
            let note = policy["note"].as_str().unwrap();
            assert!(note.contains("already been seen"), "{rel}: {note}");
        }
    }

    #[test]
    fn every_profile_eval_gate_policy_lints_clean() {
        let root = root();
        let base_rates = base_rates_from_index(&root).unwrap();
        let profiles =
            vox_populi::mens::tensor::domain_profiles::DomainProfilesFile::load(Some(&root))
                .unwrap();
        let mut seen = BTreeSet::new();
        for profile in profiles.profiles.values() {
            if let Some(rel) = &profile.eval_gate {
                seen.insert(rel.clone());
            }
        }
        assert!(seen.contains(HARNESS) && seen.contains(RUST), "{seen:?}");
        for rel in seen {
            let errors = lint_policy_value(&committed(&rel), &base_rates);
            assert!(errors.is_empty(), "{rel}: {errors:?}");
        }
    }
}
