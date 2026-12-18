use std::path::{Path, PathBuf};

use serde_json::{Value, json};
use vox_populi::mens::{frozen_baselines, gate_policy};

use super::*;

const HARNESS: &str = "mens/config/eval-gates-harness.v2.yaml";
const SUITES: [&str; 7] = [
    "harness_combined",
    "agent_episodes",
    "vox_native",
    "skill_dispatch",
    "patch_edit",
    "injection_resist",
    "condense",
];

fn root() -> PathBuf {
    vox_corpus::training::contract::find_workspace_root().unwrap()
}

/// `<parent>/<name>` holding only the tracked adapter card and suite reports of `label`
/// (the files `bound_inputs` hashes from a run directory; never a tracked receipt).
fn stage_run(parent: &Path, name: &str, label: &str) -> PathBuf {
    let run = parent.join(name);
    std::fs::create_dir_all(&run).unwrap();
    let src = root().join("contracts/reports/mens/v99-regate").join(label);
    for f in std::fs::read_dir(src).unwrap() {
        let f = f.unwrap();
        let n = f.file_name().to_string_lossy().to_string();
        if n.starts_with("suite_report.") || n == "adapter_card.json" {
            std::fs::copy(f.path(), run.join(n)).unwrap();
        }
    }
    run
}

/// One suite of a receipt's `relative` block: `both` and `neither` fill `n` out.
fn suite(name: &str, role: &str, n: u64, gains: u64, losses: u64, both: u64, p: f64) -> Value {
    json!({
        "suite": name, "role": role, "p_value": p,
        "counts": {"n": n, "both": both, "gains": gains, "losses": losses,
                   "neither": n - both - gains - losses},
    })
}

fn write_receipt(run: &Path, verdict: &str, reason: &str, suites: Vec<Value>) {
    let root = root();
    let index = frozen_baselines::load_index(&root).unwrap();
    let pin = gate_policy::run_base_pin(run).unwrap();
    let entry = frozen_baselines::entry_for_pin(&index, &pin).unwrap();
    let names: Vec<String> = SUITES.iter().map(ToString::to_string).collect();
    let mut inputs = frozen_baselines::bound_inputs(run, &root, entry, &names).unwrap();
    let card: Value =
        serde_json::from_str(&std::fs::read_to_string(run.join("adapter_card.json")).unwrap())
            .unwrap();
    inputs["adapter_sha256"] = card["adapter_sha256"].clone();
    let receipt = json!({
        "schema": vox_eval::gate_state::RECEIPT_SCHEMA,
        "policy": HARNESS,
        "policy_blake3": gate_policy::policy_blake3(Some(&root), HARNESS).unwrap(),
        "spoke": "harness",
        "verdict": verdict,
        "verdict_reason": reason,
        "overall_passed": verdict == "pass",
        "relative": {"verdict": verdict, "design_power": 0.861, "suites": suites},
        "gates": [],
        "inputs": inputs,
    });
    std::fs::write(
        run.join("gate_receipt.harness.json"),
        serde_json::to_string_pretty(&receipt).unwrap(),
    )
    .unwrap();
}

/// 4B passed, 27B failed on agent_episodes, 2B has reports but no receipt.
fn three_runs() -> tempfile::TempDir {
    let runs = tempfile::tempdir().unwrap();
    let r4 = stage_run(runs.path(), "run4", "qwen35_4b");
    write_receipt(
        &r4,
        "pass",
        "primary significantly better",
        vec![
            suite("harness_combined", "primary", 200, 31, 13, 103, 0.0096),
            suite("agent_episodes", "diagnostic", 72, 2, 5, 60, 0.45),
        ],
    );
    let r27 = stage_run(runs.path(), "run27", "qwen38_27b");
    write_receipt(
        &r27,
        "fail",
        "agent_episodes dropped 65/72 to 47/72",
        vec![
            suite("harness_combined", "primary", 200, 20, 30, 80, 0.2),
            suite("agent_episodes", "diagnostic", 72, 3, 21, 44, 0.0003),
        ],
    );
    stage_run(runs.path(), "run2", "qwen35_2b");
    runs
}

fn harness_rows(rows: &[GateStatusRow]) -> Vec<&GateStatusRow> {
    rows.iter().filter(|r| r.spoke == "harness").collect()
}

#[test]
fn every_cell_reports_verdict_staleness_and_the_regate_command() {
    let runs = three_runs();
    let rows = collect_rows(runs.path(), &root());
    let h = harness_rows(&rows);
    let sizes: Vec<_> = h.iter().map(|r| r.size.as_deref().unwrap()).collect();
    assert_eq!(
        sizes,
        ["2B", "4B", "27B"],
        "sorted by base size, not by name"
    );

    let by = |size: &str| h.iter().find(|r| r.size.as_deref() == Some(size)).unwrap();
    let (r2, r4, r27) = (by("2B"), by("4B"), by("27B"));
    assert_eq!(r4.state, "passed", "{}", r4.reason);
    assert_eq!(r4.verdict.as_deref(), Some("pass"));
    assert_eq!(r4.regate_command, None);

    assert_eq!(r27.state, "failed");
    assert!(r27.reason.contains("agent_episodes"), "{}", r27.reason);
    assert_eq!(
        r27.regate_command.as_deref(),
        Some(
            format!(
                "vox mens eval-gate --run-dir {} --spoke harness --no-hf-sync",
                r27.run_dir.as_deref().unwrap()
            )
            .as_str()
        )
    );

    assert_eq!(r2.state, "not_run");
    assert_eq!(r2.verdict, None);
    assert!(
        r2.regate_command
            .as_deref()
            .unwrap()
            .ends_with("--spoke harness --no-hf-sync")
    );
}

#[test]
fn spokes_no_run_claims_appear_as_cells_without_a_run() {
    let runs = tempfile::tempdir().unwrap();
    let rows = collect_rows(runs.path(), &root());
    let spokes: Vec<_> = rows.iter().map(|r| r.spoke.as_str()).collect();
    assert_eq!(
        spokes,
        [
            "harness",
            "oratio",
            "rust",
            "ui-interop",
            "vox-arch",
            "vox-lang"
        ]
    );
    assert!(
        rows.iter()
            .all(|r| r.run_dir.is_none() && r.state == "not_run")
    );
}

#[test]
fn a_changed_bound_input_reads_needs_re_gate_naming_it() {
    let runs = three_runs();
    let state = |size: &str| {
        let rows = collect_rows(runs.path(), &root());
        rows.into_iter()
            .find(|r| r.spoke == "harness" && r.size.as_deref() == Some(size))
            .unwrap()
    };
    assert_eq!(state("4B").state, "passed");
    let report = runs.path().join("run4/suite_report.condense.json");
    let original = std::fs::read_to_string(&report).unwrap();
    std::fs::write(&report, format!("{original}\n")).unwrap();
    let stale = state("4B");
    assert_eq!(stale.state, "needs_re_gate");
    assert!(
        stale.reason.contains("suites.condense.report_blake3"),
        "{}",
        stale.reason
    );
    assert!(stale.regate_command.is_some());
}

#[test]
fn a_run_without_a_receipt_claiming_harness_reads_not_run() {
    let runs = tempfile::tempdir().unwrap();
    let run_dir = runs.path().join("run");
    std::fs::create_dir(&run_dir).unwrap();
    std::fs::write(
        run_dir.join("adapter_card.json"),
        r#"{"spokes":["harness"]}"#,
    )
    .unwrap();
    let rows = collect_rows(runs.path(), &root());
    let h = harness_rows(&rows);
    assert_eq!(h.len(), 1);
    assert_eq!(h[0].state, "not_run");
}

#[test]
fn json_markdown_and_spoke_filter() {
    let runs = three_runs();
    let args = |json, markdown, spoke: Option<&str>| GateStatusArgs {
        runs_dir: runs.path().to_path_buf(),
        spoke: spoke.map(ToString::to_string),
        json,
        markdown,
        write: false,
    };
    let doc: Value =
        serde_json::from_str(&output(&args(true, false, Some("harness")), &root()).unwrap())
            .unwrap();
    assert_eq!(doc["schema"], "vox_mens_gate_status_v1");
    assert!(doc["generated_unix"].is_u64());
    assert!(!doc["source_commit"].as_str().unwrap().is_empty());
    let rows = doc["rows"].as_array().unwrap();
    assert_eq!(rows.len(), 3);
    assert!(rows.iter().all(|r| r["spoke"] == "harness"));

    let md = output(&args(false, true, Some("harness")), &root()).unwrap();
    assert_eq!(
        md,
        output(&args(false, true, Some("harness")), &root()).unwrap()
    );
    assert!(md.contains("base pass (report only)") && md.contains("adapter pass (report only)"));
    assert!(md.contains("harness_combined 116/200 (58.0%)"), "{md}");
    assert!(md.contains("harness_combined 134/200 (67.0%)"), "{md}");
    assert!(md.contains("harness_combined 31 / 13 / p=0.0096"), "{md}");
    assert!(md.contains("agent_episodes 3 / 21 / p=0.0003"), "{md}");
    assert!(md.contains("0.861"));
    assert_eq!(
        md.lines().count(),
        2 + 3,
        "header, rule and one row per cell"
    );
}

#[test]
fn write_rewrites_spoke_gates_idempotently() {
    let runs = three_runs();
    let args = GateStatusArgs {
        runs_dir: runs.path().to_path_buf(),
        spoke: None,
        json: false,
        markdown: false,
        write: true,
    };
    output(&args, &root()).unwrap();
    let read = || -> Vec<String> {
        ["run2", "run4", "run27"]
            .iter()
            .map(|d| std::fs::read_to_string(runs.path().join(d).join("spoke_gates.json")).unwrap())
            .collect()
    };
    let first = read();
    output(&args, &root()).unwrap();
    assert_eq!(first, read());
    let doc: Value = serde_json::from_str(&first[1]).unwrap();
    assert_eq!(doc["schema"], vox_eval::gate_state::SPOKE_GATES_SCHEMA);
    let harness = doc["rows"]
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["spoke"] == "harness")
        .unwrap();
    assert_eq!(harness["state"], "passed");
}
