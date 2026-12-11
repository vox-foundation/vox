use std::path::PathBuf;

use serde_json::Value;
use vox_populi::mens::gate_policy::policy_blake3;

use super::run_spoke_gate;
use crate::commands::mens::eval_gate::gate_status;

// Pre-registration pins. A changed rule needs a new versioned policy file, never a new hex here.
const HARNESS_V2_POLICY_BLAKE3: &str =
    "0c4202e03cf4543f5c4bada11fbd1287dc756f01249be421d2c9cba12d070658";
const RUST_V2_POLICY_BLAKE3: &str =
    "a4d5ad60d75f47999c6ad48c974f2a31690c86fa1a75bb2fb61c78c23a1a6b15";

fn root() -> PathBuf {
    vox_corpus::training::contract::find_workspace_root().unwrap()
}

/// Copy the tracked v99 4B adapter reports into `<tmp>/run`.
fn staged_run() -> (tempfile::TempDir, PathBuf) {
    let runs = tempfile::tempdir().unwrap();
    let run = runs.path().join("run");
    std::fs::create_dir(&run).unwrap();
    let source = root().join("contracts/reports/mens/v99-regate/qwen35_4b");
    for file in std::fs::read_dir(source).unwrap() {
        let file = file.unwrap();
        std::fs::copy(file.path(), run.join(file.file_name())).unwrap();
    }
    (runs, run)
}

fn receipt_of(run: &std::path::Path) -> Value {
    serde_json::from_str(&std::fs::read_to_string(run.join("gate_receipt.harness.json")).unwrap())
        .unwrap()
}

#[test]
fn preregistered_policies_are_pinned() {
    let root = root();
    let hash = |rel| policy_blake3(Some(&root), rel).unwrap();
    assert_eq!(
        (
            hash("mens/config/eval-gates-harness.v2.yaml").as_str(),
            hash("mens/config/eval-gates-rust.v2.yaml").as_str()
        ),
        (HARNESS_V2_POLICY_BLAKE3, RUST_V2_POLICY_BLAKE3)
    );
}

#[test]
fn v99_regate_tracer_4b() {
    let (runs, run) = staged_run();
    assert_eq!(run_spoke_gate(&run, "harness").unwrap(), 0);

    let receipt = receipt_of(&run);
    assert_eq!(receipt["verdict"], "pass");
    assert_eq!(receipt["overall_passed"], true);
    assert_eq!(receipt["prompt_layout"], "legacy");
    let primary = &receipt["relative"]["suites"][0];
    assert_eq!(primary["suite"], "harness_combined");
    assert_eq!(primary["counts"]["gains"], 31);
    assert_eq!(primary["counts"]["losses"], 13);
    let p = primary["p_value"].as_f64().unwrap();
    assert!((p - 0.0096).abs() < 5e-4, "p = {p}");
    let power = receipt["relative"]["design_power"].as_f64().unwrap();
    assert!((power - 0.861).abs() < 0.005, "design power = {power}");
    assert_eq!(receipt["gates"].as_array().unwrap().len(), 7);
    let bound = &receipt["inputs"]["suites"]["harness_combined"];
    for key in ["report_blake3", "base_blake3", "items_blake3"] {
        assert_eq!(bound[key].as_str().unwrap().len(), 64, "{key}");
    }
    assert_eq!(receipt["inputs"]["scorer_commit"]["condense"], "unrecorded");

    let schema_path = root().join("contracts/mens/gate-receipt.v2.schema.json");
    let schema = std::fs::read_to_string(&schema_path).unwrap();
    let validator =
        vox_jsonschema_util::compile_validator_from_utf8(&schema, &schema_path).unwrap();
    vox_jsonschema_util::validate(&receipt, &validator, "gate_receipt.harness.json").unwrap();

    assert!(!run.join("gate_receipt.json").exists());
    assert!(run.join("spoke_gates.json").is_file());
    let rows = gate_status::collect_rows(runs.path(), &root());
    let harness = rows.iter().find(|r| r.spoke == "harness").unwrap();
    assert_eq!(harness.state, "passed", "{}", harness.reason);
}

#[test]
fn an_unfrozen_base_pin_stops_without_a_receipt() {
    let (_runs, run) = staged_run();
    std::fs::write(
        run.join("adapter_card.json"),
        r#"{"base_hf_id":"Qwen/Nope@abc","spokes":["harness"]}"#,
    )
    .unwrap();
    assert_eq!(run_spoke_gate(&run, "harness").unwrap(), 1);
    assert!(!run.join("gate_receipt.harness.json").exists());
}

#[test]
fn a_legacy_spoke_is_refused() {
    let (_runs, run) = staged_run();
    let err = run_spoke_gate(&run, "vox-lang").unwrap_err().to_string();
    assert!(err.contains("without --spoke"), "{err}");
}

#[test]
fn cli_parses_spoke_gate_and_gate_status() {
    use clap::Subcommand;
    let command =
        || crate::commands::mens::PopuliAction::augment_subcommands(clap::Command::new("mens"));

    let matches = command()
        .try_get_matches_from(["mens", "eval-gate", "--spoke", "harness", "--no-hf-sync"])
        .unwrap();
    let (name, sub) = matches.subcommand().unwrap();
    assert_eq!(name, "eval-gate");
    assert_eq!(sub.get_one::<String>("spoke").unwrap(), "harness");
    assert!(sub.get_flag("no_hf_sync"));

    let matches = command()
        .try_get_matches_from(["mens", "gate-status", "--runs-dir", "x", "--json"])
        .unwrap();
    let (name, sub) = matches.subcommand().unwrap();
    assert_eq!(name, "gate-status");
    assert_eq!(
        sub.get_one::<PathBuf>("runs_dir").unwrap(),
        &PathBuf::from("x")
    );
    assert!(sub.get_flag("json"));
}
