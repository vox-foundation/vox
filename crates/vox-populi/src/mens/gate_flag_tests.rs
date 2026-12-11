use super::*;
use crate::mens::gate_policy::policy_blake3;
use crate::mens::gate_policy::tests::{
    ADAPTER_4B, HARNESS_V2, RUST_V2, root, set_card, tracked_run, write_relative_receipt,
};
use serde_json::json;

fn flag(run: &Path) -> GateFlag {
    gate_flag(run, Some(&root()))
}

/// A run claiming `harness` (the tracked 4B card) with a receipt of the given verdict.
fn harness_run(verdict: &str) -> tempfile::TempDir {
    let run = tracked_run(&root());
    write_relative_receipt(run.path(), &root(), "harness", HARNESS_V2, verdict);
    run
}

/// A run claiming `harness` and `rust`; rust's report is the tracked base's own.
fn two_spoke_run(harness: Option<&str>, rust: Option<&str>) -> tempfile::TempDir {
    let run = tracked_run(&root());
    std::fs::copy(
        root().join("contracts/mens/frozen-baselines/qwen35_4b/suite_report.rust_bench.json"),
        run.path().join("suite_report.rust_bench.json"),
    )
    .unwrap();
    let mut card: Value = serde_json::from_str(
        &std::fs::read_to_string(run.path().join("adapter_card.json")).unwrap(),
    )
    .unwrap();
    card["spokes"] = json!(["harness", "rust"]);
    set_card(run.path(), card);
    if let Some(v) = harness {
        write_relative_receipt(run.path(), &root(), "harness", HARNESS_V2, v);
    }
    if let Some(v) = rust {
        write_relative_receipt(run.path(), &root(), "rust", RUST_V2, v);
    }
    run
}

#[test]
fn a_passed_spoke_is_passed_and_has_no_warning() {
    let run = harness_run("pass");
    let f = flag(run.path());
    assert_eq!(
        (f.state.as_str(), f.spoke.as_deref()),
        ("passed", Some("harness")),
        "{f:?}"
    );
    assert_eq!(warning_for(run.path(), Some(&root())), None);
}

#[test]
fn an_inconclusive_verdict_is_a_named_warning() {
    let run = harness_run("inconclusive");
    assert_eq!(flag(run.path()).state, "inconclusive");
    let w = warning_for(run.path(), Some(&root())).unwrap();
    assert!(w.starts_with("Gate: INCONCLUSIVE"), "{w}");
    assert!(w.contains("harness"), "{w}");
}

#[test]
fn a_failed_verdict_reads_fail() {
    let run = harness_run("fail");
    assert_eq!(flag(run.path()).state, "failed");
    let w = warning_for(run.path(), Some(&root())).unwrap();
    assert!(w.starts_with("Gate: FAIL"), "{w}");
}

#[test]
fn a_changed_bound_input_reads_needs_re_gate_and_names_it() {
    let run = harness_run("pass");
    let report = run.path().join("suite_report.condense.json");
    let mut text = std::fs::read_to_string(&report).unwrap();
    text.push('\n');
    std::fs::write(&report, text).unwrap();
    assert_eq!(flag(run.path()).state, "needs_re_gate");
    let w = warning_for(run.path(), Some(&root())).unwrap();
    assert!(w.starts_with("Gate: needs re-gate"), "{w}");
    assert!(w.contains("suites.condense.report_blake3"), "{w}");
}

#[test]
fn missing_or_unreadable_data_is_unknown_never_passed() {
    // claimed spoke, no receipt
    let run = tracked_run(&root());
    assert_eq!(flag(run.path()).state, "unknown");
    let w = warning_for(run.path(), Some(&root())).unwrap();
    assert!(w.starts_with("Gate: unknown"), "{w}");

    // unreadable card
    let bad = tempfile::tempdir().unwrap();
    std::fs::write(bad.path().join("adapter_card.json"), "{not json").unwrap();
    assert_eq!(flag(bad.path()).state, "unknown");

    // no workspace root, even with a passing receipt
    let run = harness_run("pass");
    let f = gate_flag(run.path(), None);
    assert_eq!(f.state, "unknown");
    assert!(
        warning_for(run.path(), None)
            .unwrap()
            .starts_with("Gate: unknown")
    );
}

#[test]
fn a_spoke_with_no_eval_gate_is_ignored() {
    let run = harness_run("pass");
    let mut card: Value = serde_json::from_str(
        &std::fs::read_to_string(run.path().join("adapter_card.json")).unwrap(),
    )
    .unwrap();
    card["spokes"] = json!(["harness", "tool-selection"]);
    set_card(run.path(), card.clone());
    assert_eq!(flag(run.path()).state, "passed");

    // Claiming only ungated spokes falls back to the ladder row (here: no receipt).
    card["spokes"] = json!(["tool-selection"]);
    set_card(run.path(), card);
    let f = flag(run.path());
    assert_eq!(f.spoke.as_deref(), Some("ladder"), "{f:?}");
    assert_eq!(f.state, "unknown");
}

#[test]
fn a_run_claiming_no_spokes_is_judged_by_the_ladder_row() {
    let run = tempfile::tempdir().unwrap();
    set_card(run.path(), json!({}));
    let f = flag(run.path());
    assert_eq!(
        (f.state.as_str(), f.spoke.as_deref()),
        ("unknown", Some("ladder"))
    );

    let ladder = "mens/config/eval-gates-ladder.yaml";
    std::fs::write(
        run.path().join("gate_receipt.json"),
        json!({
            "schema": vox_eval::gate_state::RECEIPT_SCHEMA,
            "policy_blake3": policy_blake3(Some(&root()), ladder).unwrap(),
            "overall_passed": true,
            "gates": [
                {"name": "a", "passed": true, "block": true, "message": "ok"},
                {"name": "b", "passed": true, "block": true, "message": "ok"}
            ]
        })
        .to_string(),
    )
    .unwrap();
    let f = flag(run.path());
    assert_eq!(
        (f.state.as_str(), f.spoke.as_deref()),
        ("passed", Some("ladder")),
        "{f:?}"
    );
}

/// The tracked 4B adapter answers, a passing harness receipt and the original root receipt
/// (judged by a retired per-size policy): the root receipt must not matter.
#[test]
fn a_claimed_spoke_run_ignores_its_ladder_row() {
    let run = harness_run("pass");
    std::fs::copy(
        root().join(ADAPTER_4B).join("v99_root_gate_receipt.json"),
        run.path().join("gate_receipt.json"),
    )
    .unwrap();
    // Precondition: the ladder row alone would not read passed, so the test is not vacuous.
    let rows = applying_rows(
        &spoke_gate_rows(run.path(), Some(&root())),
        &["harness".to_string()],
    );
    let ladder = rows.iter().find(|r| r.spoke == "ladder").unwrap();
    assert_ne!(
        ladder.state,
        GateState::Passed,
        "ladder row: {}",
        ladder.reason
    );

    assert_eq!(flag(run.path()).state, "passed");
    assert_eq!(warning_for(run.path(), Some(&root())), None);
}

#[test]
fn the_worst_applying_spoke_wins() {
    let cases = [
        (Some("inconclusive"), Some("fail"), "failed"),
        (Some("inconclusive"), Some("pass"), "inconclusive"),
        (Some("inconclusive"), None, "inconclusive"),
        (Some("pass"), None, "unknown"),
        (Some("pass"), Some("pass"), "passed"),
    ];
    for (harness, rust, want) in cases {
        let run = two_spoke_run(harness, rust);
        assert_eq!(flag(run.path()).state, want, "{harness:?} {rust:?}");
    }
    // needs_re_gate outranks unknown
    let run = two_spoke_run(Some("pass"), None);
    let report = run.path().join("suite_report.condense.json");
    let mut text = std::fs::read_to_string(&report).unwrap();
    text.push('\n');
    std::fs::write(&report, text).unwrap();
    assert_eq!(flag(run.path()).state, "needs_re_gate");
}

// ---- the retired-root predicate --------------------------------------------------------------

fn tracked_receipt(label: &str) -> Value {
    let path = root().join(format!(
        "contracts/reports/mens/v99-regate/{label}/v99_root_gate_receipt.json"
    ));
    serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap()
}

#[test]
fn the_retired_27b_root_receipt_qualifies_and_nothing_else_does() {
    let r = tracked_receipt("qwen38_27b");
    assert!(retired_root_receipt(&r));

    let mut other = r.clone();
    other["policy"] = json!("mens/config/eval-gates-unknown.yaml");
    assert!(!retired_root_receipt(&other), "unknown policy");

    let mut rust = r.clone();
    rust["policy"] = json!("mens/config/eval-gates-rust-v99-4b.yaml");
    assert!(
        !retired_root_receipt(&rust),
        "retired rust policy is not on the list"
    );

    let mut leak = r.clone();
    leak["gates"]
        .as_array_mut()
        .unwrap()
        .push(json!({"name": "leakage", "passed": false, "block": true, "message": "leak"}));
    assert!(
        !retired_root_receipt(&leak),
        "leakage failure stays blocking"
    );

    assert!(
        !retired_root_receipt(&tracked_receipt("qwen35_4b")),
        "a passing receipt"
    );

    let mut no_rows = r;
    no_rows["gates"] = json!([]);
    assert!(
        !retired_root_receipt(&no_rows),
        "failed with no failing row"
    );
}

#[test]
fn the_retired_list_holds_exactly_the_six_harness_policies() {
    assert_eq!(RETIRED_HARNESS_ROOT_POLICIES.len(), 6);
    assert!(
        RETIRED_HARNESS_ROOT_POLICIES
            .iter()
            .all(|p| p.contains("harness"))
    );
}

// ---- workspace root --------------------------------------------------------------------------

#[test]
fn the_workspace_root_is_the_real_workspace_never_a_run_dir_or_its_ancestor() {
    assert_eq!(workspace_root(), Some(root()));
}

#[test]
fn a_run_dir_carrying_its_own_policy_baselines_and_receipt_does_not_read_passed() {
    // The run dir is a whole self-consistent workspace: its own domain-profiles, a doctored
    // policy, baselines, adapter reports and a passing receipt bound to all of them.
    let planted = crate::mens::gate_policy::tests::temp_workspace(false);
    let run = planted.path();
    let real = root();
    crate::mens::gate_policy::tests::copy_tracked_reports(run, &real);
    std::fs::copy(
        real.join(ADAPTER_4B).join("adapter_card.json"),
        run.join("adapter_card.json"),
    )
    .unwrap();
    let policy = run.join(HARNESS_V2);
    let text = std::fs::read_to_string(&policy)
        .unwrap()
        .replace("min_power: 0.80", "min_power: 0.01");
    std::fs::write(&policy, text).unwrap();
    write_relative_receipt(run, run, "harness", HARNESS_V2, "pass");

    // Judged against the planted tree the receipt is internally consistent.
    assert_eq!(gate_flag(run, Some(run)).state, "passed");
    // The anchor never comes from the run dir, so the real policy refuses it.
    let anchored = workspace_root();
    assert_eq!(anchored, Some(real));
    assert_ne!(gate_flag(run, anchored.as_deref()).state, "passed");
}

// ---- publication -----------------------------------------------------------------------------

#[cfg(feature = "mens-hf-hub")]
#[test]
fn publication_refuses_a_run_whose_harness_receipt_is_inconclusive() {
    let run = harness_run("inconclusive");
    let req = crate::mens::gate_policy::ladder_requirement(Some(&root()));
    let err = crate::mens::hub_sync::verify_publish_gates_with(run.path(), false, &req)
        .unwrap_err()
        .to_string();
    assert!(
        err.contains("gate_receipt.harness.json (inconclusive"),
        "{err}"
    );
}

#[test]
fn a_retired_root_failure_is_waived_only_for_a_run_whose_spoke_passed() {
    let receipt = tracked_receipt("qwen38_27b");
    assert!(retired_root_receipt(&receipt));

    let passed = harness_run("pass");
    assert!(root_failure_waived(passed.path(), Some(&root()), &receipt));

    // The same retired receipt next to a failed, inconclusive or missing spoke verdict is a
    // refusal: the waiver exists for the old absolute floors, not for the relative gate's FAIL.
    for verdict in ["fail", "inconclusive"] {
        let run = harness_run(verdict);
        assert!(
            !root_failure_waived(run.path(), Some(&root()), &receipt),
            "{verdict}"
        );
    }
    let ungated = tracked_run(&root());
    assert!(!root_failure_waived(
        ungated.path(),
        Some(&root()),
        &receipt
    ));
    // No workspace root, no waiver.
    assert!(!root_failure_waived(passed.path(), None, &receipt));
}
