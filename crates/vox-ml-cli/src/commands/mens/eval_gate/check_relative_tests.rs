use std::path::{Path, PathBuf};

use serde_json::{Value, json};
use vox_populi::mens::gate_policy::policy_blake3;
use vox_populi::mens::tensor::adapter_card::sha256_file_hex;

use super::{
    PolicyCommit, SpokeOutcome, gate_claimed_spokes, gate_spoke_with, policy_commit_from_git,
};
use crate::commands::mens::eval_gate::{GateResult, gate_status};

// Pre-registration pins. A changed rule needs a new versioned policy file, never a new hex here.
const HARNESS_V2_POLICY_BLAKE3: &str =
    "0c4202e03cf4543f5c4bada11fbd1287dc756f01249be421d2c9cba12d070658";
const RUST_V2_POLICY_BLAKE3: &str =
    "a4d5ad60d75f47999c6ad48c974f2a31690c86fa1a75bb2fb61c78c23a1a6b15";

const HARNESS_V2: &str = "mens/config/eval-gates-harness.v2.yaml";
const RUST_V2: &str = "mens/config/eval-gates-rust.v2.yaml";
const PIN_4B: &str = "Qwen/Qwen3.5-4B@851bf6e806efd8d0a36b00ddf55e13ccb7b8cd0a";
const ALL: [&str; 5] = [
    "qwen35_0_8b",
    "qwen35_2b",
    "qwen35_4b",
    "qwen35_9b",
    "qwen38_27b",
];

fn root() -> PathBuf {
    vox_corpus::training::contract::find_workspace_root().unwrap()
}

fn copy_file(dest_root: &Path, rel: &str) {
    let to = dest_root.join(rel);
    std::fs::create_dir_all(to.parent().unwrap()).unwrap();
    std::fs::copy(root().join(rel), to).unwrap();
}

/// A temp workspace holding what the gate reads for the frozen sizes in `labels`.
/// `drop_rust_base` removes every `rust_bench` entry from its index copy.
fn workspace(labels: &[&str], drop_rust_base: bool) -> tempfile::TempDir {
    let ws = tempfile::tempdir().unwrap();
    for rel in [
        "mens/config/domain-profiles.yaml",
        "mens/config/eval-gates-ladder.yaml",
        "mens/config/eval-gates.yaml",
        HARNESS_V2,
        RUST_V2,
        "mens/data/rust_bench/items.v1.jsonl",
        "mens/data/agent_episodes/episodes.v1.jsonl",
        "mens/data/agent_episodes/tool-catalog.v1.json",
        "mens/data/harness_suites/vox_native.v1.jsonl",
        "mens/data/harness_suites/skill_dispatch.v1.jsonl",
        "mens/data/harness_suites/patch_edit.v1.jsonl",
        "mens/data/harness_suites/injection_resist.v1.jsonl",
        "mens/data/harness_suites/condense_followup.v1.jsonl",
    ] {
        copy_file(ws.path(), rel);
    }
    let mut index: Value = serde_json::from_str(
        &std::fs::read_to_string(root().join("contracts/mens/frozen-baselines.v1.json")).unwrap(),
    )
    .unwrap();
    let entries = index["entries"].as_object_mut().unwrap();
    entries.retain(|_, e| {
        labels
            .iter()
            .any(|l| e["dir"].as_str().unwrap().ends_with(l))
    });
    for entry in entries.values_mut() {
        let dir = entry["dir"].as_str().unwrap().to_string();
        for f in std::fs::read_dir(root().join(&dir)).unwrap() {
            copy_file(
                ws.path(),
                &format!("{dir}/{}", f.unwrap().file_name().to_string_lossy()),
            );
        }
        if drop_rust_base {
            entry["suites"]
                .as_object_mut()
                .unwrap()
                .remove("rust_bench");
        }
    }
    let index_path = ws.path().join("contracts/mens/frozen-baselines.v1.json");
    std::fs::create_dir_all(index_path.parent().unwrap()).unwrap();
    std::fs::write(index_path, serde_json::to_string_pretty(&index).unwrap()).unwrap();
    ws
}

/// `<parent>/<name>` holding the tracked adapter reports and card of `label`.
fn stage_run(parent: &Path, name: &str, label: &str) -> PathBuf {
    let run = parent.join(name);
    std::fs::create_dir_all(&run).unwrap();
    let src = root().join("contracts/reports/mens/v99-regate").join(label);
    for f in std::fs::read_dir(src).unwrap() {
        let f = f.unwrap();
        let n = f.file_name().to_string_lossy().to_string();
        if n.starts_with("suite_report.") || n == "adapter_card.json" {
            std::fs::copy(f.path(), run.join(&n)).unwrap();
        }
    }
    run
}

fn set_card(run: &Path, edit: impl FnOnce(&mut Value)) {
    let path = run.join("adapter_card.json");
    let mut card: Value = serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
    edit(&mut card);
    std::fs::write(path, card.to_string()).unwrap();
}

fn gate_row(name: &str, passed: bool) -> GateResult {
    GateResult {
        name: name.to_string(),
        passed,
        message: if passed { "ok" } else { "held-out leak" }.to_string(),
        block: true,
    }
}

fn pass_leakage(_: &Path, rows: &mut Vec<GateResult>) {
    rows.push(gate_row("leakage", true));
}

fn fail_leakage(_: &Path, rows: &mut Vec<GateResult>) {
    rows.push(gate_row("leakage", false));
}

fn commit() -> PolicyCommit {
    PolicyCommit {
        commit: "ab".repeat(20),
        unix: 1_000,
    }
}

fn gate(ws: &Path, run: &Path, spoke: &str) -> SpokeOutcome {
    gate_spoke_with(run, ws, spoke, Some(commit()), pass_leakage).unwrap()
}

fn receipt(run: &Path, spoke: &str) -> Value {
    let raw = std::fs::read_to_string(run.join(format!("gate_receipt.{spoke}.json"))).unwrap();
    serde_json::from_str(&raw).unwrap()
}

fn valid(schema_rel: &str, doc: &Value) -> bool {
    let path = root().join(schema_rel);
    let schema = std::fs::read_to_string(&path).unwrap();
    let validator = vox_jsonschema_util::compile_validator_from_utf8(&schema, &path).unwrap();
    vox_jsonschema_util::validate(doc, &validator, "doc").is_ok()
}

fn suite_of<'a>(receipt: &'a Value, suite: &str) -> &'a Value {
    receipt["relative"]["suites"]
        .as_array()
        .unwrap()
        .iter()
        .find(|s| s["suite"] == suite)
        .unwrap()
}

/// The tracked 4B rust base as an adapter report with `gains` failing items flipped to passed
/// and `losses` passing items flipped to failed.
fn write_rust_report(run: &Path, gains: usize, losses: usize) {
    let mut report: Value = serde_json::from_str(
        &std::fs::read_to_string(
            root().join("contracts/mens/frozen-baselines/qwen35_4b/suite_report.rust_bench.json"),
        )
        .unwrap(),
    )
    .unwrap();
    let (mut g, mut l) = (gains, losses);
    for item in report["items"].as_array_mut().unwrap() {
        let passed = item["passed"].as_bool().unwrap();
        if !passed && g > 0 {
            item["passed"] = json!(true);
            g -= 1;
        } else if passed && l > 0 {
            item["passed"] = json!(false);
            l -= 1;
        }
    }
    let total = report["items"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|i| i["passed"] == true)
        .count();
    report["passed"] = json!(total);
    report["pass_rate"] = json!(total as f64 / 80.0);
    std::fs::write(run.join("suite_report.rust_bench.json"), report.to_string()).unwrap();
}

fn rust_run(ws: &Path, gains: usize, losses: usize) -> PathBuf {
    let run = stage_run(&ws.join("runs"), "run", "qwen35_4b");
    set_card(&run, |c| c["spokes"] = json!(["rust"]));
    write_rust_report(&run, gains, losses);
    run
}

// ---- pre-registration and the tracer ---------------------------------------------------------

#[test]
fn preregistered_policies_are_pinned() {
    let root = root();
    let hash = |rel| policy_blake3(Some(&root), rel).unwrap();
    assert_eq!(
        (hash(HARNESS_V2).as_str(), hash(RUST_V2).as_str()),
        (HARNESS_V2_POLICY_BLAKE3, RUST_V2_POLICY_BLAKE3)
    );
}

#[test]
fn v99_regate_tracer_4b() {
    let ws = workspace(&["qwen35_4b"], false);
    let run = stage_run(&ws.path().join("runs"), "run", "qwen35_4b");
    assert_eq!(gate(ws.path(), &run, "harness"), SpokeOutcome::Gated(0));

    let receipt = receipt(&run, "harness");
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
    assert_eq!(
        receipt["gates"].as_array().unwrap().len(),
        8,
        "7 suites and leakage"
    );
    let bound = &receipt["inputs"]["suites"]["harness_combined"];
    for key in ["report_blake3", "base_blake3", "items_blake3"] {
        assert_eq!(bound[key].as_str().unwrap().len(), 64, "{key}");
    }
    assert_eq!(receipt["inputs"]["scorer_commit"]["condense"], "unrecorded");
    assert!(valid(
        "contracts/mens/gate-receipt.v2.schema.json",
        &receipt
    ));

    assert!(!run.join("gate_receipt.json").exists());
    assert!(run.join("spoke_gates.json").is_file());
    let rows = gate_status::collect_rows(&ws.path().join("runs"), ws.path());
    let harness = rows.iter().find(|r| r.spoke == "harness").unwrap();
    assert_eq!(harness.state, "passed", "{}", harness.reason);
}

// ---- one resolver for every spoke ------------------------------------------------------------

#[test]
fn an_unfrozen_base_pin_stops_without_a_receipt() {
    let ws = workspace(&["qwen35_4b"], false);
    let run = stage_run(&ws.path().join("runs"), "run", "qwen35_4b");
    set_card(&run, |c| c["base_hf_id"] = json!("Qwen/Nope@abc"));
    assert_eq!(gate(ws.path(), &run, "harness"), SpokeOutcome::Refused);
    assert!(!run.join("gate_receipt.harness.json").exists());
}

fn claim_both(ws: &Path, run: &Path) -> i32 {
    gate_claimed_spokes(
        run,
        ws,
        &["rust".into(), "harness".into()],
        Some(commit()),
        pass_leakage,
    )
}

#[test]
fn no_pin_means_no_receipts_and_exit_one() {
    let ws = workspace(&["qwen35_4b"], false);
    let run = ws.path().join("runs/run");
    std::fs::create_dir_all(&run).unwrap();
    std::fs::write(
        run.join("adapter_card.json"),
        r#"{"spokes":["rust","harness"]}"#,
    )
    .unwrap();
    assert_eq!(claim_both(ws.path(), &run), 1);
    for spoke in ["rust", "harness"] {
        assert!(!run.join(format!("gate_receipt.{spoke}.json")).exists());
    }
}

#[test]
fn missing_suite_reports_are_inconclusive_for_harness_and_rust_alike() {
    let ws = workspace(&["qwen35_4b"], false);
    let run = ws.path().join("runs/run");
    std::fs::create_dir_all(&run).unwrap();
    std::fs::write(
        run.join("adapter_card.json"),
        json!({"base_hf_id": PIN_4B, "spokes": ["rust", "harness"], "adapter_sha256": "ab".repeat(32)}).to_string(),
    )
    .unwrap();
    assert_eq!(claim_both(ws.path(), &run), 1);
    for (spoke, suite) in [("harness", "harness_combined"), ("rust", "rust_bench")] {
        let r = receipt(&run, spoke);
        assert_eq!(r["verdict"], "inconclusive", "{spoke}");
        let why = r["verdict_reason"].as_str().unwrap();
        assert!(
            why.contains(&format!("no adapter report for {suite}")),
            "{why}"
        );
    }
}

#[test]
fn an_ungated_spoke_is_not_gated_and_leaves_the_exit_code_alone() {
    let ws = workspace(&["qwen35_4b"], false);
    let run = stage_run(&ws.path().join("runs"), "run", "qwen35_4b");
    assert_eq!(
        gate_spoke_with(
            &run,
            ws.path(),
            "tool-selection",
            Some(commit()),
            pass_leakage
        )
        .unwrap(),
        SpokeOutcome::NotGated
    );
    let claimed = ["harness".to_string(), "tool-selection".to_string()];
    let both = gate_claimed_spokes(&run, ws.path(), &claimed, Some(commit()), pass_leakage);
    assert_eq!(both, 0);
    assert_eq!(receipt(&run, "harness")["verdict"], "pass");
    assert!(!run.join("gate_receipt.tool-selection.json").exists());
}

#[test]
fn the_legacy_path_binds_report_and_item_hashes() {
    let ws = workspace(&["qwen35_4b"], false);
    let run = stage_run(&ws.path().join("runs"), "run", "qwen35_4b");
    set_card(&run, |c| c["spokes"] = json!(["vox-lang"]));
    std::fs::write(
        run.join("suite_report.vox_lang_bench.json"),
        json!({"schema": "vox_mens_suite_report_v1", "suite": "vox_lang_bench", "subject": "x",
               "n": 1, "passed": 1, "pass_rate": 1.0,
               "items": [{"id": "a", "group": "g", "passed": true}],
               "inputs": {"items": "mens/data/rust_bench/items.v1.jsonl"}})
        .to_string(),
    )
    .unwrap();
    assert!(matches!(
        gate(ws.path(), &run, "vox-lang"),
        SpokeOutcome::Gated(_)
    ));
    assert!(!run.join("gate_receipt.json").exists());
    let r = receipt(&run, "vox-lang");
    assert!(r.get("verdict").is_none());
    let bound = &r["inputs"]["suites"]["vox_lang_bench"];
    assert_eq!(bound["report_blake3"].as_str().unwrap().len(), 64);
    assert_eq!(bound["items_blake3"].as_str().unwrap().len(), 64);
    assert_eq!(r["inputs"]["scorer_commit"]["vox_lang_bench"], "unrecorded");
    assert!(r["inputs"]["base_pin"].is_string());
}

#[test]
fn renaming_the_run_directory_changes_nothing() {
    let ws = workspace(&["qwen35_4b"], false);
    let parent = ws.path().join("runs");
    let policies: Vec<Value> = ["v99-harness-v2-4b", "run-a"]
        .into_iter()
        .map(|name| {
            let run = stage_run(&parent, name, "qwen35_4b");
            gate(ws.path(), &run, "harness");
            receipt(&run, "harness")["policy"].clone()
        })
        .collect();
    assert_eq!(policies[0], policies[1]);
    assert_eq!(policies[0], HARNESS_V2);
}

// ---- hash-bound, honestly labelled, refusing receipts ----------------------------------------

fn git_in(dir: &Path, args: &[&str]) {
    let ok = std::process::Command::new("git") // vox-arch-check: allow git-exec
        .arg("-C")
        .arg(dir)
        .args([
            "-c",
            "user.name=t",
            "-c",
            "user.email=t@t",
            "-c",
            "commit.gpgsign=false",
        ])
        .args(args)
        .status()
        .unwrap()
        .success();
    assert!(ok, "git {args:?}");
}

#[test]
fn the_policy_commit_comes_from_a_clean_committed_file() {
    let repo = tempfile::tempdir().unwrap();
    git_in(repo.path(), &["init", "-q"]);
    let policy = repo.path().join("p.yaml");

    std::fs::write(&policy, "a: 1\n").unwrap();
    let err = policy_commit_from_git(repo.path(), "p.yaml").unwrap_err();
    assert!(err.contains("not committed"), "{err}");

    git_in(repo.path(), &["add", "p.yaml"]);
    git_in(repo.path(), &["commit", "-q", "-m", "policy"]);
    let c = policy_commit_from_git(repo.path(), "p.yaml").unwrap();
    assert_eq!(c.commit.len(), 40);
    assert!(c.unix > 1_000_000_000);

    std::fs::write(&policy, "a: 2\n").unwrap();
    let err = policy_commit_from_git(repo.path(), "p.yaml").unwrap_err();
    assert!(err.contains("uncommitted"), "{err}");
}

#[test]
fn a_policy_that_fails_the_lint_gets_no_receipt() {
    let ws = workspace(&["qwen35_4b"], false);
    let run = stage_run(&ws.path().join("runs"), "run", "qwen35_4b");
    let path = ws.path().join(HARNESS_V2);
    let text = std::fs::read_to_string(&path).unwrap();
    assert!(text.contains("alpha: 0.05"));
    std::fs::write(&path, text.replace("alpha: 0.05", "alpha: 1.5")).unwrap();
    assert_eq!(gate(ws.path(), &run, "harness"), SpokeOutcome::Refused);
    assert!(!run.join("gate_receipt.harness.json").exists());
}

#[test]
fn changed_item_files_make_the_verdict_inconclusive() {
    let ws = workspace(&["qwen35_4b"], false);
    let run = stage_run(&ws.path().join("runs"), "run", "qwen35_4b");
    let items = ws
        .path()
        .join("mens/data/harness_suites/vox_native.v1.jsonl");
    let mut text = std::fs::read_to_string(&items).unwrap();
    text.push('\n');
    std::fs::write(&items, text).unwrap();
    assert_eq!(gate(ws.path(), &run, "harness"), SpokeOutcome::Gated(1));
    let r = receipt(&run, "harness");
    assert_eq!(r["verdict"], "inconclusive");
    let why = r["verdict_reason"].as_str().unwrap();
    assert!(
        why.contains("item files changed since the baseline was frozen"),
        "{why}"
    );
}

#[test]
fn weights_are_checked_against_the_card_when_present() {
    let ws = workspace(&["qwen35_4b"], false);
    let parent = ws.path().join("runs");

    let absent = stage_run(&parent, "absent", "qwen35_4b");
    gate(ws.path(), &absent, "harness");
    let r = receipt(&absent, "harness");
    assert_eq!(r["provenance"]["adapter_sha256_verified"], false);
    assert!(
        r["provenance"]["adapter_sha256_note"]
            .as_str()
            .unwrap()
            .contains("card")
    );

    let wrong = stage_run(&parent, "wrong", "qwen35_4b");
    std::fs::write(wrong.join("candle_qlora_adapter.safetensors"), b"weights").unwrap();
    assert_eq!(gate(ws.path(), &wrong, "harness"), SpokeOutcome::Refused);
    assert!(!wrong.join("gate_receipt.harness.json").exists());

    let right = stage_run(&parent, "right", "qwen35_4b");
    let weights = right.join("candle_qlora_adapter.safetensors");
    std::fs::write(&weights, b"weights").unwrap();
    let sha = sha256_file_hex(&weights).unwrap();
    set_card(&right, |c| c["adapter_sha256"] = json!(sha));
    gate(ws.path(), &right, "harness");
    assert_eq!(
        receipt(&right, "harness")["provenance"]["adapter_sha256_verified"],
        true
    );
}

#[test]
fn receipts_carry_commit_provenance_and_the_old_layout_label() {
    let ws = workspace(&["qwen35_4b"], false);
    let parent = ws.path().join("mens/runs");
    let run = stage_run(&parent, "x", "qwen35_4b");
    gate(ws.path(), &run, "harness");
    let r = receipt(&run, "harness");

    assert_eq!(r["policy_commit"], commit().commit);
    assert_eq!(r["policy_commit_unix"], commit().unix);
    assert_eq!(r["prompt_layout"], "legacy");
    assert_eq!(r["provenance"]["outputs_commit"], "unrecorded");
    assert_eq!(r["provenance"]["prior_receipt_source_commit"], "unrecorded");
    assert!(
        r["provenance"]["verdict_label"]
            .as_str()
            .unwrap()
            .contains("old prompt layout")
    );
    assert!(r["provenance"]["report_mtimes_unix"]["condense"].is_u64());
    assert_eq!(r["provenance"]["scorer_commit"]["condense"], "unrecorded");
    assert!(!r["provenance"]["argv"][0].as_str().unwrap().contains('/'));
    assert!(
        r["gates"]
            .as_array()
            .unwrap()
            .iter()
            .any(|g| g["name"] == "leakage")
    );
    assert_eq!(r["training_data_scanned"], 0);

    // Everything is workspace-relative: no absolute path to the root reaches a tracked receipt.
    assert_eq!(r["run_dir"], "mens/runs/x");
    assert_eq!(r["policy"], HARNESS_V2);
    let text = r.to_string();
    assert!(!text.contains(ws.path().to_str().unwrap()), "{text}");

    // The earlier receipt's source commit is kept: the root receipt, then the spoke's own.
    std::fs::remove_file(run.join("gate_receipt.harness.json")).unwrap();
    std::fs::write(
        run.join("gate_receipt.json"),
        r#"{"source_commit":"rootc"}"#,
    )
    .unwrap();
    gate(ws.path(), &run, "harness");
    assert_eq!(
        receipt(&run, "harness")["provenance"]["prior_receipt_source_commit"],
        "rootc"
    );
    std::fs::write(
        run.join("gate_receipt.harness.json"),
        r#"{"source_commit":"spokec"}"#,
    )
    .unwrap();
    gate(ws.path(), &run, "harness");
    assert_eq!(
        receipt(&run, "harness")["provenance"]["prior_receipt_source_commit"],
        "spokec"
    );
}

#[test]
fn training_data_scanned_counts_the_training_files_actually_read() {
    let ws = workspace(&["qwen35_4b"], false);
    let run = stage_run(&ws.path().join("runs"), "run", "qwen35_4b");
    std::fs::write(ws.path().join("mens/data/train.jsonl"), "{}\n").unwrap();
    std::fs::write(
        run.join("training_manifest.json"),
        json!({"train_file": "mens/data/train.jsonl"}).to_string(),
    )
    .unwrap();
    gate(ws.path(), &run, "harness");
    assert_eq!(receipt(&run, "harness")["training_data_scanned"], 1);

    std::fs::remove_file(ws.path().join("mens/data/train.jsonl")).unwrap();
    gate(ws.path(), &run, "harness");
    assert_eq!(receipt(&run, "harness")["training_data_scanned"], 0);
}

#[test]
fn a_pass_that_scanned_no_training_file_is_labelled_leakage_not_verified() {
    let ws = workspace(&["qwen35_4b"], false);
    let run = stage_run(&ws.path().join("runs"), "run", "qwen35_4b");
    // The injected check reports "no overlap", but the run's manifest names no resolvable data.
    assert_eq!(gate(ws.path(), &run, "harness"), SpokeOutcome::Gated(0));
    let r = receipt(&run, "harness");
    assert_eq!(r["verdict"], "pass", "the verdict itself is kept");
    assert_eq!(r["training_data_scanned"], 0);
    assert_eq!(r["leakage_verified"], false);
    let why = r["verdict_reason"].as_str().unwrap();
    assert!(why.contains("training leakage not verified"), "{why}");
    let row = r["gates"]
        .as_array()
        .unwrap()
        .iter()
        .find(|g| g["name"] == "leakage")
        .unwrap();
    assert_eq!(row["passed"], false, "{row}");
    assert!(row["message"].as_str().unwrap().contains("not verified"));

    let rows = gate_status::collect_rows(&ws.path().join("runs"), ws.path());
    let harness = rows.iter().find(|r| r.spoke == "harness").unwrap();
    assert_eq!(harness.state, "passed");
    assert_eq!(harness.leakage_verified, Some(false));
    assert!(harness.reason.contains("training leakage not verified"));

    // With a resolvable training file the scan counts and nothing is flagged.
    std::fs::write(ws.path().join("mens/data/train.jsonl"), "{}\n").unwrap();
    std::fs::write(
        run.join("training_manifest.json"),
        json!({"train_file": "mens/data/train.jsonl"}).to_string(),
    )
    .unwrap();
    gate(ws.path(), &run, "harness");
    let r = receipt(&run, "harness");
    assert_eq!(r["leakage_verified"], true);
    assert!(
        !r["verdict_reason"]
            .as_str()
            .unwrap()
            .contains("not verified")
    );
}

#[test]
fn a_leakage_failure_turns_pass_into_inconclusive_and_never_softens_fail() {
    let ws = workspace(&["qwen35_4b", "qwen38_27b"], false);
    let parent = ws.path().join("runs");

    let pass_run = stage_run(&parent, "p", "qwen35_4b");
    gate_spoke_with(
        &pass_run,
        ws.path(),
        "harness",
        Some(commit()),
        fail_leakage,
    )
    .unwrap();
    let r = receipt(&pass_run, "harness");
    assert_eq!(r["verdict"], "inconclusive");
    assert!(r["verdict_reason"].as_str().unwrap().contains("leakage"));
    assert_eq!(r["overall_passed"], false);

    let fail_run = stage_run(&parent, "f", "qwen38_27b");
    gate_spoke_with(
        &fail_run,
        ws.path(),
        "harness",
        Some(commit()),
        fail_leakage,
    )
    .unwrap();
    let r = receipt(&fail_run, "harness");
    assert_eq!(r["verdict"], "fail");
    let why = r["verdict_reason"].as_str().unwrap();
    assert!(
        why.contains("leakage") && why.contains("agent_episodes"),
        "{why}"
    );

    let inc_run = stage_run(&parent, "i", "qwen35_4b");
    std::fs::remove_file(inc_run.join("suite_report.condense.json")).unwrap();
    gate_spoke_with(&inc_run, ws.path(), "harness", Some(commit()), fail_leakage).unwrap();
    assert_eq!(receipt(&inc_run, "harness")["verdict"], "inconclusive");
}

#[test]
fn a_missing_adapter_report_for_one_suite_is_inconclusive() {
    let ws = workspace(&["qwen35_4b"], false);
    let run = stage_run(&ws.path().join("runs"), "run", "qwen35_4b");
    std::fs::remove_file(run.join("suite_report.patch_edit.json")).unwrap();
    assert_eq!(gate(ws.path(), &run, "harness"), SpokeOutcome::Gated(1));
    let r = receipt(&run, "harness");
    assert_eq!(r["verdict"], "inconclusive");
    let why = r["verdict_reason"].as_str().unwrap();
    assert!(why.contains("no adapter report for patch_edit"), "{why}");
}

// ---- schemas, null control, 27B, rust --------------------------------------------------------

#[test]
fn schemas_accept_the_tri_state_and_reject_the_rest() {
    let ws = workspace(&["qwen35_4b"], false);
    let run = rust_run(ws.path(), 6, 8);
    gate(ws.path(), &run, "rust");
    let mut r = receipt(&run, "rust");
    assert!(valid("contracts/mens/gate-receipt.v2.schema.json", &r));
    r["verdict"] = json!("maybe");
    assert!(!valid("contracts/mens/gate-receipt.v2.schema.json", &r));

    let gates: Value =
        serde_json::from_str(&std::fs::read_to_string(run.join("spoke_gates.json")).unwrap())
            .unwrap();
    assert!(gates.to_string().contains("\"inconclusive\""), "{gates}");
    for schema in [
        "contracts/mens/spoke-gate-state.v1.schema.json",
        "contracts/mens/spoke_gates.v1.schema.json",
    ] {
        assert!(valid(schema, &gates), "{schema}");
        let mut bad = gates.clone();
        let rows = bad["rows"].as_array_mut().unwrap();
        let row = rows
            .iter_mut()
            .find(|r| r["state"] == "inconclusive")
            .unwrap();
        row["state"] = json!("pass");
        assert!(!valid(schema, &bad), "{schema} must reject `pass`");
    }
}

#[test]
fn a_frozen_base_judged_against_itself_is_inconclusive_never_fail() {
    let ws = workspace(&ALL, false);
    let parent = ws.path().join("runs");
    for label in ALL {
        let run = stage_run(&parent, label, label);
        set_card(&run, |c| c["spokes"] = json!(["harness", "rust"]));
        let base = ws
            .path()
            .join(format!("contracts/mens/frozen-baselines/{label}"));
        for f in std::fs::read_dir(base).unwrap() {
            let f = f.unwrap();
            std::fs::copy(f.path(), run.join(f.file_name())).unwrap();
        }
        assert_eq!(claim_both(ws.path(), &run), 1, "{label}");
        for spoke in ["harness", "rust"] {
            let r = receipt(&run, spoke);
            assert_eq!(r["verdict"], "inconclusive", "{label} {spoke}");
            for s in r["relative"]["suites"].as_array().unwrap() {
                assert_eq!(s["counts"]["gains"], 0, "{label} {spoke} {s}");
                assert_eq!(s["counts"]["losses"], 0, "{label} {spoke} {s}");
                assert_eq!(s["p_value"].as_f64().unwrap(), 1.0, "{label} {spoke} {s}");
            }
        }
    }
}

#[test]
fn the_tracked_27b_answers_fail_on_the_agent_episodes_regression() {
    let ws = workspace(&["qwen38_27b"], false);
    let run = stage_run(&ws.path().join("runs"), "run", "qwen38_27b");
    assert_eq!(gate(ws.path(), &run, "harness"), SpokeOutcome::Gated(1));
    let r = receipt(&run, "harness");
    assert_eq!(r["verdict"], "fail");
    assert!(
        r["verdict_reason"]
            .as_str()
            .unwrap()
            .contains("agent_episodes")
    );
    let primary = suite_of(&r, "harness_combined");
    assert_eq!(primary["counts"]["gains"], 20);
    assert_eq!(primary["counts"]["losses"], 30);
    let p = primary["p_value"].as_f64().unwrap();
    assert!((p - 0.203).abs() < 5e-3, "p = {p}");
    let agent = suite_of(&r, "agent_episodes");
    let adapter = agent["adapter_pass_rate"].as_f64().unwrap() * 72.0;
    let base = agent["base_pass_rate"].as_f64().unwrap() * 72.0;
    assert!(
        (adapter - 47.0).abs() < 1e-6 && (base - 65.0).abs() < 1e-6,
        "{adapter} {base}"
    );
}

#[test]
fn a_v113_shaped_rust_run_never_reads_passed() {
    let ws = workspace(&["qwen35_4b"], false);
    let run = rust_run(ws.path(), 6, 8); // 30/80 against a base of 32/80
    assert_eq!(gate(ws.path(), &run, "rust"), SpokeOutcome::Gated(1));
    let r = receipt(&run, "rust");
    assert_eq!(r["verdict"], "inconclusive");
    assert!(r["relative"]["design_power"].as_f64().unwrap() < 0.80);

    let rows = gate_status::collect_rows(&ws.path().join("runs"), ws.path());
    assert_eq!(
        rows.iter().find(|r| r.spoke == "rust").unwrap().state,
        "inconclusive"
    );
    let flag = vox_populi::mens::gate_flag::gate_flag(&run, Some(ws.path()));
    assert_eq!(flag.state, "inconclusive");
}

#[test]
fn a_strong_rust_gain_is_still_inconclusive_for_want_of_power() {
    let ws = workspace(&["qwen35_4b"], false);
    let run = rust_run(ws.path(), 20, 2);
    assert_eq!(gate(ws.path(), &run, "rust"), SpokeOutcome::Gated(1));
    let r = receipt(&run, "rust");
    assert_eq!(r["verdict"], "inconclusive");
    assert!(
        r["verdict_reason"]
            .as_str()
            .unwrap()
            .contains("design power")
    );
}

#[test]
fn rust_without_a_frozen_base_is_inconclusive_and_never_falls_back() {
    let ws = workspace(&["qwen35_4b"], true);
    let run = rust_run(ws.path(), 6, 8);
    assert_eq!(gate(ws.path(), &run, "rust"), SpokeOutcome::Gated(1));
    let r = receipt(&run, "rust");
    assert_eq!(r["verdict"], "inconclusive");
    assert!(
        r["verdict_reason"]
            .as_str()
            .unwrap()
            .contains("no frozen base for rust_bench")
    );
    assert_ne!(r["policy"], "mens/config/eval-gates-rust.yaml");
}

#[test]
fn editing_a_bound_input_after_gating_makes_the_receipt_stale() {
    let ws = workspace(&["qwen35_4b"], false);
    let runs = ws.path().join("runs");
    let run = stage_run(&runs, "run", "qwen35_4b");
    gate(ws.path(), &run, "harness");
    let state = || {
        let rows = gate_status::collect_rows(&runs, ws.path());
        let r = rows.into_iter().find(|r| r.spoke == "harness").unwrap();
        (r.state, r.reason)
    };
    assert_eq!(state().0, "passed");

    let report = run.join("suite_report.condense.json");
    let original = std::fs::read_to_string(&report).unwrap();
    std::fs::write(&report, format!("{original}\n")).unwrap();
    let (s, why) = state();
    assert_eq!(s, "needs_re_gate");
    assert!(why.contains("suites.condense.report_blake3"), "{why}");
    std::fs::write(&report, original).unwrap();
    assert_eq!(state().0, "passed");

    set_card(&run, |c| c["adapter_sha256"] = json!("00".repeat(32)));
    let (s, why) = state();
    assert_eq!(s, "needs_re_gate");
    assert!(why.contains("adapter_sha256"), "{why}");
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

#[test]
fn a_run_outside_the_workspace_leaves_no_absolute_path_in_the_receipt() {
    let ws = workspace(&["qwen35_4b"], false);
    let elsewhere = tempfile::tempdir().unwrap();
    let run = stage_run(elsewhere.path(), "run", "qwen35_4b");
    assert_eq!(gate(ws.path(), &run, "harness"), SpokeOutcome::Gated(0));
    let text = receipt(&run, "harness").to_string();
    let outside = elsewhere.path().to_str().unwrap();
    assert!(!text.contains(outside), "{text}");
    assert!(!text.contains(ws.path().to_str().unwrap()), "{text}");
}

#[test]
fn a_card_without_adapter_sha256_is_refused_and_leaves_no_receipt() {
    let ws = workspace(&["qwen35_4b"], false);
    let run = stage_run(&ws.path().join("runs"), "run", "qwen35_4b");
    set_card(&run, |c| {
        c.as_object_mut().unwrap().remove("adapter_sha256");
    });
    assert_eq!(gate(ws.path(), &run, "harness"), SpokeOutcome::Refused);
    assert!(!run.join("gate_receipt.harness.json").exists());
}
