//! The pre-registered relative verdict: oracle vectors, precedence table, run-shaped fixtures.

use super::*;
use crate::corpus_stats::Z_95;

/// `(suite, both, gains, losses, neither)`.
type Table = (&'static str, usize, usize, usize, usize);

/// v99 4B shape: 31 gains / 13 losses over 200 items, no side suite regresses.
const SHAPE_4B: [Table; 6] = [
    ("agent_episodes", 43, 13, 11, 5),
    ("vox_native", 20, 5, 1, 10),
    ("skill_dispatch", 22, 2, 0, 0),
    ("patch_edit", 10, 0, 0, 14),
    ("injection_resist", 15, 5, 1, 3),
    ("condense", 0, 6, 0, 14),
];

/// v99 27B shape: 20 / 30 on the primary (not significant), agent_episodes 65/72 -> 47/72.
const SHAPE_27B: [Table; 6] = [
    ("agent_episodes", 44, 3, 21, 4),
    ("vox_native", 20, 5, 2, 9),
    ("skill_dispatch", 24, 0, 0, 0),
    ("patch_edit", 10, 0, 2, 12),
    ("injection_resist", 12, 7, 4, 1),
    ("condense", 0, 5, 1, 14),
];

fn policy() -> RelativePolicy {
    RelativePolicy {
        rule: RELATIVE_RULE.into(),
        spoke: "harness".into(),
        preregistered: "2026-12-11".into(),
        prompt_layout: "legacy".into(),
        primary: PrimaryRule {
            suite: "combined".into(),
            alpha: 0.05,
            effect: 0.12,
            min_power: 0.80,
            design_discordance: 0.30,
        },
        guards: GuardRule {
            min_n: 100,
            ni_margin: 0.10,
            ni_z: 1.959964,
        },
        diagnostics: DiagnosticRule { holm_alpha: 0.05 },
        combined_of: Vec::new(),
        report_only: Vec::new(),
        note: String::new(),
    }
}

fn observation(suite: &str, table: (usize, usize, usize, usize)) -> SuiteObservation {
    let (both, gains, losses, neither) = table;
    let kinds = [
        (both, true, true),
        (gains, true, false),
        (losses, false, true),
        (neither, false, false),
    ];
    let (mut adapter, mut base) = (Vec::new(), Vec::new());
    for (count, a, b) in kinds {
        for _ in 0..count {
            let id = format!("item_{}", adapter.len());
            adapter.push((id.clone(), a));
            base.push((id, b));
        }
    }
    let tags = PairTags {
        prompt_layout: "legacy".into(),
        decode: "{}".into(),
        scorer: "scorer v1".into(),
    };
    SuiteObservation {
        suite: suite.to_string(),
        adapter,
        base,
        adapter_tags: tags.clone(),
        base_tags: tags,
    }
}

/// A policy over `sides` and their observations, the primary first as their `<suite>::<id>` union.
fn combined(sides: &[Table]) -> (RelativePolicy, Vec<SuiteObservation>) {
    let mut policy = policy();
    policy.combined_of = sides.iter().map(|s| s.0.to_string()).collect();
    let mut primary = observation("combined", (0, 0, 0, 0));
    let mut observations = Vec::new();
    for &(suite, both, gains, losses, neither) in sides {
        let side = observation(suite, (both, gains, losses, neither));
        let tag = |(id, passed): &(String, bool)| (format!("{suite}::{id}"), *passed);
        primary.adapter.extend(side.adapter.iter().map(tag));
        primary.base.extend(side.base.iter().map(tag));
        observations.push(side);
    }
    observations.insert(0, primary);
    (policy, observations)
}

fn judged(sides: &[Table]) -> RelativeVerdict {
    let (policy, observations) = combined(sides);
    judge(&policy, &observations)
}

fn rust(table: (usize, usize, usize, usize)) -> RelativeVerdict {
    let mut policy = policy();
    policy.spoke = "rust".into();
    policy.primary.suite = "rust_bench".into();
    judge(&policy, &[observation("rust_bench", table)])
}

fn suite<'a>(v: &'a RelativeVerdict, name: &str) -> &'a SuiteResult {
    v.suites.iter().find(|s| s.suite == name).unwrap()
}

fn reasons(v: &RelativeVerdict) -> String {
    v.reasons.join("; ")
}

#[test]
fn design_power_matches_the_independent_oracle_vectors() {
    for (n, expected) in [
        (30, 0.141_389_450_074),
        (40, 0.220_567_874_086),
        (72, 0.457_078_566_208),
        (200, 0.921_733_005_307),
    ] {
        let power = design_power(n, 0.12, 0.25, 0.05);
        assert!((power - expected).abs() < 1e-9, "n={n}: {power}");
    }
    assert!((design_power(200, 0.12, 0.30, 0.05) - 0.861).abs() < 0.005);
}

#[test]
fn design_power_is_zero_when_discordance_is_below_the_effect() {
    assert_eq!(design_power(200, 0.12, 0.10, 0.05), 0.0);
}

#[test]
fn pair_items_rejects_duplicate_and_unmatched_ids() {
    let ids = |names: &[&str]| -> Vec<(String, bool)> {
        names.iter().map(|n| ((*n).to_string(), true)).collect()
    };
    let err = |a: &[&str], b: &[&str]| pair_items(&ids(a), &ids(b)).unwrap_err();
    assert!(err(&["x", "x"], &["x"]).contains("duplicate adapter item id x"));
    assert!(err(&["x"], &["x", "x"]).contains("duplicate base item id x"));
    assert!(err(&["x", "y"], &["x"]).contains("item id y"));
    assert!(err(&["x"], &["x", "z"]).contains("item id z"));
    assert_eq!(pair_items(&ids(&["x"]), &ids(&["x"])).unwrap().both, 1);
}

#[test]
fn v99_4b_shape_passes() {
    let v = judged(&SHAPE_4B);
    assert_eq!(v.verdict, Verdict::Pass, "{}", reasons(&v));
    assert_eq!(v.verdict.as_str(), "pass");
    let primary = &v.suites[0];
    let c = primary.counts.unwrap();
    assert_eq!((c.n, c.gains, c.losses), (200, 31, 13));
    assert!((primary.p_value.unwrap() - 0.0096).abs() < 5e-4);
    assert!((v.design_power - 0.861).abs() < 0.005);
    assert!(v.suites.iter().all(|s| !s.holm_regression));
}

#[test]
fn v99_27b_shape_fails_on_the_agent_episodes_regression() {
    let v = judged(&SHAPE_27B);
    assert_eq!(v.verdict, Verdict::Fail, "{}", reasons(&v));
    let c = v.suites[0].counts.unwrap();
    assert_eq!((c.gains, c.losses), (20, 30));
    assert!((v.suites[0].p_value.unwrap() - 0.203).abs() < 5e-3);
    assert!(suite(&v, "agent_episodes").holm_regression);
    assert!(reasons(&v).contains("agent_episodes"), "{}", reasons(&v));
    assert!(!suite(&v, "patch_edit").holm_regression);
}

#[test]
fn ni_interval_of_the_27b_agent_episodes_table() {
    let ci = paired_difference_ci(44, 3, 21, 4, Z_95);
    assert!((ci.low - -0.368).abs() < 1e-3, "{ci:?}");
    assert!((ci.high - -0.126).abs() < 1e-3, "{ci:?}");
}

#[test]
fn significant_gain_without_design_power_is_inconclusive() {
    let v = judged(&[("a", 8, 7, 1, 4), ("b", 8, 7, 1, 4)]);
    assert!(v.suites[0].p_value.unwrap() < 0.05);
    assert!(v.design_power < 0.80);
    assert_eq!(v.verdict, Verdict::Inconclusive);
    assert!(reasons(&v).contains("design power"), "{}", reasons(&v));
    assert!(reasons(&v).contains("below 0.80"), "{}", reasons(&v));
}

#[test]
fn a_balanced_primary_is_inconclusive_and_a_reversed_one_fails() {
    let even = judge(&policy(), &[observation("combined", (100, 20, 20, 60))]);
    assert_eq!(even.verdict, Verdict::Inconclusive);
    let worse = judge(&policy(), &[observation("combined", (103, 13, 31, 53))]);
    assert_eq!(worse.verdict, Verdict::Fail);
}

#[test]
fn a_worse_primary_fails_even_without_design_power() {
    let v = judge(&policy(), &[observation("combined", (20, 2, 14, 4))]);
    assert!(v.design_power < 0.80);
    assert_eq!(v.verdict, Verdict::Fail);
    // Every reason is recorded, not only the deciding one.
    assert!(reasons(&v).contains("design power"), "{}", reasons(&v));
}

#[test]
fn a_guard_is_judged_by_non_inferiority() {
    for (guard, expected) in [
        ((40, 5, 35, 20), Verdict::Fail),
        ((70, 5, 15, 10), Verdict::Inconclusive),
        ((80, 5, 5, 10), Verdict::Pass),
    ] {
        let (both, gains, losses, neither) = guard;
        let (mut policy, observations) = combined(&[
            ("guard", both, gains, losses, neither),
            ("other", 50, 100, 10, 40),
        ]);
        // Switch the Holm screen off so only the non-inferiority clause can act.
        policy.diagnostics.holm_alpha = 1e-30;
        let v = judge(&policy, &observations);
        assert_eq!(v.verdict, expected, "{guard:?}: {}", reasons(&v));
        let result = suite(&v, "guard");
        assert_eq!(result.role, SuiteRole::Guard);
        assert!(result.ni.is_some());
        assert_eq!(suite(&v, "other").role, SuiteRole::Guard);
    }
}

#[test]
fn a_small_suite_is_a_diagnostic_without_a_non_inferiority_test() {
    let v = judged(&SHAPE_4B);
    let condense = suite(&v, "condense");
    assert_eq!(condense.role, SuiteRole::Diagnostic);
    assert!(condense.ni.is_none());
}

#[test]
fn a_holm_significant_gain_does_not_fail() {
    let v = judged(&[("big", 50, 40, 0, 10), ("flat", 60, 5, 5, 30)]);
    assert!(suite(&v, "big").p_value.unwrap() < 0.001);
    assert!(!suite(&v, "big").holm_regression);
    assert_eq!(v.verdict, Verdict::Pass, "{}", reasons(&v));
}

#[test]
fn a_stale_aggregate_is_inconclusive() {
    let (policy, observations) = combined(&SHAPE_4B);

    let mut missing = observations.clone();
    missing[0].adapter.pop();
    missing[0].base.pop();
    let mut flipped = observations.clone();
    let last = flipped[0].adapter.len() - 1;
    flipped[0].adapter[last].1 = !flipped[0].adapter[last].1;

    for broken in [missing, flipped] {
        let v = judge(&policy, &broken);
        assert_eq!(v.verdict, Verdict::Inconclusive);
        assert!(reasons(&v).contains("stale aggregate"), "{}", reasons(&v));
    }
}

#[test]
fn a_tag_mismatch_is_inconclusive_and_names_the_suite_and_tag() {
    type Break = fn(&mut SuiteObservation);
    let cases: [(Break, &str); 5] = [
        (
            |o| o.adapter_tags.prompt_layout = "new".into(),
            "prompt layout",
        ),
        (
            |o| o.base_tags.prompt_layout = "new".into(),
            "prompt layout",
        ),
        (
            |o| {
                o.adapter_tags.prompt_layout = "new".into();
                o.base_tags.prompt_layout = "new".into();
            },
            "prompt layout",
        ),
        (|o| o.adapter_tags.decode = "other".into(), "decode"),
        (|o| o.adapter_tags.scorer = "scorer v2".into(), "scorer"),
    ];
    for (break_it, tag) in cases {
        let (policy, mut observations) = combined(&SHAPE_4B);
        break_it(observations.last_mut().unwrap());
        let v = judge(&policy, &observations);
        assert_eq!(v.verdict, Verdict::Inconclusive, "{tag}: {}", reasons(&v));
        let named = v
            .reasons
            .iter()
            .any(|r| r.starts_with("condense:") && r.contains(tag));
        assert!(named, "{tag}: {}", reasons(&v));
        assert!(suite(&v, "condense").counts.is_none());
    }
}

#[test]
fn an_unrecorded_adapter_scorer_is_noted_not_refused() {
    let (policy, mut observations) = combined(&SHAPE_4B);
    for o in &mut observations {
        o.adapter_tags.scorer = "unrecorded".into();
    }
    let v = judge(&policy, &observations);
    assert_eq!(v.verdict, Verdict::Pass, "{}", reasons(&v));
    assert!(reasons(&v).contains("unrecorded"), "{}", reasons(&v));
    assert!(reasons(&v).contains("condense"), "{}", reasons(&v));
}

#[test]
fn runs_are_never_paired_across_layouts_even_to_fail_them() {
    let mut worse = observation("combined", (103, 13, 31, 53));
    worse.adapter_tags.prompt_layout = "new".into();
    let v = judge(&policy(), &[worse]);
    assert_eq!(v.verdict, Verdict::Inconclusive, "{}", reasons(&v));
}

#[test]
fn an_empty_adapter_report_is_inconclusive() {
    let (policy, mut observations) = combined(&SHAPE_4B);
    observations.last_mut().unwrap().adapter.clear();
    let v = judge(&policy, &observations);
    assert_eq!(v.verdict, Verdict::Inconclusive);
    let named = v
        .reasons
        .iter()
        .any(|r| r.starts_with("condense:") && r.contains("no items"));
    assert!(named, "{}", reasons(&v));
}

#[test]
fn an_unpairable_or_absent_primary_is_inconclusive() {
    let mut broken = observation("combined", (103, 31, 13, 53));
    broken.base.pop();
    assert_eq!(judge(&policy(), &[broken]).verdict, Verdict::Inconclusive);
    let absent = judge(&policy(), &[]);
    assert_eq!(absent.verdict, Verdict::Inconclusive);
    assert_eq!(absent.suites[0].role, SuiteRole::Primary);
    assert!(absent.suites[0].counts.is_none());
}

#[test]
fn null_control_is_inconclusive_never_fail() {
    for shape in [&SHAPE_4B, &SHAPE_27B] {
        let (policy, mut observations) = combined(shape);
        for o in &mut observations {
            o.adapter = o.base.clone();
        }
        let v = judge(&policy, &observations);
        assert_eq!(v.verdict, Verdict::Inconclusive, "{}", reasons(&v));
        for s in &v.suites {
            let c = s.counts.unwrap();
            assert_eq!((c.gains, c.losses), (0, 0), "{}", s.suite);
            assert_eq!(s.p_value, Some(1.0), "{}", s.suite);
            assert!(!s.holm_regression);
        }
    }
}

#[test]
fn a_base_that_passes_nothing_is_reported_not_gated() {
    let v = judged(&SHAPE_4B);
    let condense = suite(&v, "condense");
    assert_eq!(condense.base_pass_rate, Some(0.0));
    assert_eq!(condense.adapter_pass_rate, Some(0.3));
    assert_eq!(v.verdict, Verdict::Pass);
}

#[test]
fn rust_at_eighty_items_can_fail_but_never_passes() {
    assert!(design_power(80, 0.12, 0.30, 0.05) < 0.80);

    // v113 shape: adapter 30/80 against base 32/80.
    let v113 = rust((24, 6, 8, 42));
    assert_eq!(v113.verdict, Verdict::Inconclusive);
    assert_eq!(v113.suites.len(), 1);
    assert_eq!(v113.suites[0].adapter_pass_rate, Some(30.0 / 80.0));
    assert_eq!(v113.suites[0].base_pass_rate, Some(32.0 / 80.0));

    let better = rust((30, 20, 2, 28));
    assert_eq!(
        better.verdict,
        Verdict::Inconclusive,
        "{}",
        reasons(&better)
    );
    assert!(reasons(&better).contains("design power"));
    assert!(reasons(&better).contains("below 0.80"));

    assert_eq!(rust((30, 2, 20, 28)).verdict, Verdict::Fail);
}

#[test]
fn a_rust_shaped_run_with_enough_power_passes_without_a_stale_aggregate_reason() {
    // `combined_of` is empty: there is no aggregate to be stale. 60 gains / 10 losses over 200.
    let v = rust((70, 60, 10, 60));
    assert_eq!(v.verdict, Verdict::Pass, "{}", reasons(&v));
    assert!(!reasons(&v).contains("stale aggregate"), "{}", reasons(&v));
}
