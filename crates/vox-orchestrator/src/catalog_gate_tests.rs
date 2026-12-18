//! Gate-warning tests for `MensCatalog`; fixtures live in `catalog_gate_support`.

use std::path::Path;

use serde_json::{Value, json};

use super::gate_test_support::{
    populate_workspace, real_root, stage_run, write_receipt, write_v98_receipt,
};
use super::*;

fn workspace() -> tempfile::TempDir {
    let ws = tempfile::tempdir().unwrap();
    populate_workspace(ws.path());
    ws
}

fn entries(ws: &Path) -> Vec<MensRunStatusEntry> {
    MensCatalog::new(ws).inspect_readiness().unwrap()
}

#[test]
fn a_flagged_local_adapter_keeps_its_readiness_and_carries_a_warning() {
    let ws = workspace();
    for (name, verdict) in [("failed-run", "fail"), ("passed-run", "pass")] {
        let run = stage_run(ws.path(), name);
        write_receipt(&run, ws.path(), verdict);
    }
    let all = entries(ws.path());
    let by = |n: &str| all.iter().find(|e| e.run_name == n).unwrap();
    let warning = by("failed-run").gate_warning.as_deref().unwrap();
    assert!(warning.starts_with("Gate: FAIL"), "{warning}");
    assert_eq!(by("passed-run").gate_warning, None);
    for n in ["failed-run", "passed-run"] {
        assert_eq!(
            by(n).readiness,
            MensCheckpointReadiness::TrainedUngated,
            "{n}"
        );
    }
}

#[test]
fn hub_only_entries_carry_no_warning_and_old_json_still_loads() {
    let ws = tempfile::tempdir().unwrap();
    std::fs::write(
        ws.path().join("ladder_index.json"),
        json!({"sizes": [{"size": "9B", "passed": true}]}).to_string(),
    )
    .unwrap();
    let hub = entries(ws.path());
    assert_eq!(hub.len(), 1);
    assert_eq!(hub[0].readiness, MensCheckpointReadiness::HubPullablePassed);
    assert_eq!(hub[0].gate_warning, None);

    let mut old = serde_json::to_value(&hub[0]).unwrap();
    old.as_object_mut().unwrap().remove("gate_warning");
    let loaded: MensRunStatusEntry = serde_json::from_value(old).unwrap();
    assert_eq!(loaded.gate_warning, None);
}

#[test]
fn only_a_retired_harness_root_receipt_stops_counting_as_failed() {
    let tracked = real_root().join("contracts/reports/mens/v99-regate/qwen38_27b");
    let mut receipt: Value = serde_json::from_str(
        &std::fs::read_to_string(tracked.join("v99_root_gate_receipt.json")).unwrap(),
    )
    .unwrap();
    // The waiver also needs the run's own spoke verdict to be a pass.
    let ws = workspace();
    let dir = stage_run(ws.path(), "retired-root");
    write_receipt(&dir, ws.path(), "pass");
    let explicitly_failed = |r: &Value| {
        std::fs::write(dir.join("gate_receipt.json"), r.to_string()).unwrap();
        mens_run_gate_status(&dir).1
    };
    assert!(!explicitly_failed(&receipt));
    for policy in [
        "mens/config/eval-gates-rust.v2.yaml",
        "mens/config/unknown.yaml",
    ] {
        receipt["policy"] = policy.into();
        assert!(explicitly_failed(&receipt), "{policy}");
    }
}

#[test]
fn a_v98_shaped_harness_run_is_listed_with_a_re_gate_warning() {
    let ws = workspace();
    let run = stage_run(ws.path(), "v98-harness-4b");
    write_v98_receipt(&run);
    let warning = local_gate_warning(&run, Some(ws.path())).unwrap();
    assert!(warning.starts_with("Gate: needs re-gate"), "{warning}");
    assert!(
        classify_mens_run_dir(&run).unwrap().is_some(),
        "still listed"
    );
    assert!(
        entries(ws.path())
            .iter()
            .any(|e| e.run_name == "v98-harness-4b")
    );
}

#[test]
fn a_failed_spoke_verdict_is_not_waived_by_a_retired_root_receipt() {
    let tracked = real_root().join("contracts/reports/mens/v99-regate/qwen38_27b");
    let retired: Value = serde_json::from_str(
        &std::fs::read_to_string(tracked.join("v99_root_gate_receipt.json")).unwrap(),
    )
    .unwrap();
    let ws = workspace();
    let run = stage_run(ws.path(), "failed-27b");
    write_receipt(&run, ws.path(), "fail");
    std::fs::write(run.join("gate_receipt.json"), retired.to_string()).unwrap();

    let (gate_ok, explicitly_failed) = mens_run_gate_status(&run);
    assert!(!gate_ok);
    assert!(
        explicitly_failed,
        "the spoke FAIL must keep the root failure"
    );
    assert_eq!(
        classify_mens_run_dir(&run).unwrap(),
        Some(MensCheckpointReadiness::TrainedUngated)
    );
}

#[test]
fn a_passing_root_receipt_does_not_make_a_run_with_a_failed_spoke_serveable() {
    let ws = workspace();
    let run = stage_run(ws.path(), "claims-harness");
    write_receipt(&run, ws.path(), "fail");
    std::fs::write(run.join("gate_receipt.json"), r#"{"overall_passed": true}"#).unwrap();
    assert!(
        mens_run_gate_status(&run).0,
        "the legacy root receipt alone reads ok"
    );
    assert_eq!(
        classify_mens_run_dir(&run).unwrap(),
        Some(MensCheckpointReadiness::TrainedUngated),
        "the claimed harness spoke failed, so the run is not serveable"
    );

    write_receipt(&run, ws.path(), "pass");
    assert_eq!(
        classify_mens_run_dir(&run).unwrap(),
        Some(MensCheckpointReadiness::ServeablePassed)
    );
}
