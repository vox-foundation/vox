use super::*;
use serde_json::json;
use std::path::PathBuf;
use vox_eval::gate_state::GateState;

pub(crate) const PIN_4B: &str = "Qwen/Qwen3.5-4B@851bf6e806efd8d0a36b00ddf55e13ccb7b8cd0a";
pub(crate) const HARNESS_V2: &str = "mens/config/eval-gates-harness.v2.yaml";
pub(crate) const RUST_V2: &str = "mens/config/eval-gates-rust.v2.yaml";
pub(crate) const VOX_LANG: &str = "mens/config/eval-gates.yaml";
pub(crate) const FROZEN_4B: &str = "contracts/mens/frozen-baselines/qwen35_4b";
pub(crate) const ADAPTER_4B: &str = "contracts/reports/mens/v99-regate/qwen35_4b";
pub(crate) const RUST_ITEMS: &str = "mens/data/rust_bench/items.v1.jsonl";

pub(crate) fn root() -> PathBuf {
    vox_corpus::training::contract::find_workspace_root().unwrap()
}

fn copy_file(root: &Path, dest_root: &Path, rel: &str) {
    let to = dest_root.join(rel);
    std::fs::create_dir_all(to.parent().unwrap()).unwrap();
    std::fs::copy(root.join(rel), to).unwrap();
}

fn copy_dir(root: &Path, dest_root: &Path, rel: &str) {
    for f in std::fs::read_dir(root.join(rel)).unwrap() {
        let name = f.unwrap().file_name();
        copy_file(
            root,
            dest_root,
            &format!("{rel}/{}", name.to_string_lossy()),
        );
    }
}

/// A temp workspace holding exactly what the gate reads for the 4B pin.
/// `drop_rust_base` removes the 4B `rust_bench` entry from its index copy.
pub(crate) fn temp_workspace(drop_rust_base: bool) -> tempfile::TempDir {
    let root = root();
    let ws = tempfile::tempdir().unwrap();
    for rel in [
        "mens/config/domain-profiles.yaml",
        "mens/config/eval-gates-ladder.yaml",
        HARNESS_V2,
        RUST_V2,
        VOX_LANG,
        RUST_ITEMS,
        "mens/data/agent_episodes/episodes.v1.jsonl",
        "mens/data/agent_episodes/tool-catalog.v1.json",
        "mens/data/harness_suites/vox_native.v1.jsonl",
        "mens/data/harness_suites/skill_dispatch.v1.jsonl",
        "mens/data/harness_suites/patch_edit.v1.jsonl",
        "mens/data/harness_suites/injection_resist.v1.jsonl",
        "mens/data/harness_suites/condense_followup.v1.jsonl",
    ] {
        copy_file(&root, ws.path(), rel);
    }
    copy_dir(&root, ws.path(), FROZEN_4B);
    let mut index: Value = serde_json::from_str(
        &std::fs::read_to_string(root.join(frozen_baselines::INDEX_REL)).unwrap(),
    )
    .unwrap();
    if drop_rust_base {
        index["entries"][PIN_4B]["suites"]
            .as_object_mut()
            .unwrap()
            .remove("rust_bench");
    }
    let index_path = ws.path().join(frozen_baselines::INDEX_REL);
    std::fs::create_dir_all(index_path.parent().unwrap()).unwrap();
    std::fs::write(index_path, serde_json::to_string_pretty(&index).unwrap()).unwrap();
    ws
}

/// A run dir holding the tracked 4B adapter reports and card.
pub(crate) fn tracked_run(root: &Path) -> tempfile::TempDir {
    let run = tempfile::tempdir().unwrap();
    for f in std::fs::read_dir(root.join(ADAPTER_4B)).unwrap() {
        let name = f.unwrap().file_name().to_string_lossy().to_string();
        if name.starts_with("suite_report.") || name == "adapter_card.json" {
            std::fs::copy(root.join(ADAPTER_4B).join(&name), run.path().join(&name)).unwrap();
        }
    }
    run
}

fn suites_of(policy_rel: &str, root: &Path) -> Vec<String> {
    let raw = std::fs::read_to_string(root.join(policy_rel)).unwrap();
    let v: Value = serde_yaml::from_str(&raw).unwrap();
    relative_suites(&v)
}

/// Write a relative receipt for `spoke` whose bound inputs are the current ones.
pub(crate) fn write_relative_receipt(
    run: &Path,
    root: &Path,
    spoke: &str,
    policy_rel: &str,
    verdict: &str,
) {
    let index = frozen_baselines::load_index(root).unwrap();
    let entry = frozen_baselines::entry_for_pin(&index, PIN_4B).unwrap();
    let mut inputs =
        frozen_baselines::bound_inputs(run, root, entry, &suites_of(policy_rel, root)).unwrap();
    inputs["adapter_sha256"] = read_adapter_sha256(run).into();
    let receipt = json!({
        "schema": vox_eval::gate_state::RECEIPT_SCHEMA,
        "policy": policy_rel,
        "policy_blake3": policy_blake3(Some(root), policy_rel).unwrap(),
        "spoke": spoke,
        "verdict": verdict,
        "verdict_reason": "test",
        "overall_passed": verdict == "pass",
        "gates": [],
        "inputs": inputs,
    });
    std::fs::write(
        run.join(format!("gate_receipt.{spoke}.json")),
        serde_json::to_string_pretty(&receipt).unwrap(),
    )
    .unwrap();
}

/// Copy the tracked 4B adapter reports into `run` (never the card, which a test owns).
pub(crate) fn copy_tracked_reports(run: &Path, root: &Path) {
    for f in std::fs::read_dir(root.join(ADAPTER_4B)).unwrap() {
        let name = f.unwrap().file_name().to_string_lossy().to_string();
        if name.starts_with("suite_report.") {
            std::fs::copy(root.join(ADAPTER_4B).join(&name), run.join(&name)).unwrap();
        }
    }
}

/// A passing receipt for `spoke` whose bound inputs are whatever the gate would bind right now,
/// whether the spoke's policy is relative or legacy.
pub(crate) fn write_bound_receipt(run: &Path, root: &Path, spoke: &str) {
    let resolved = resolve_spoke_gate(run, root, spoke).unwrap().unwrap();
    let mut inputs = current_bound_inputs(&resolved, run, root).unwrap();
    inputs["adapter_sha256"] = read_adapter_sha256(run).unwrap_or_default().into();
    let receipt = json!({
        "schema": vox_eval::gate_state::RECEIPT_SCHEMA,
        "policy_blake3": policy_blake3(Some(root), &resolved.policy_rel).unwrap(),
        "overall_passed": true,
        "gates": [
            {"name": "leakage", "passed": true, "block": true, "message": "ok"},
            {"name": "anti_stub", "passed": true, "block": true, "message": "ok"}
        ],
        "inputs": inputs,
    });
    std::fs::write(
        run.join(format!("gate_receipt.{spoke}.json")),
        serde_json::to_string_pretty(&receipt).unwrap(),
    )
    .unwrap();
}

fn row<'a>(rows: &'a [SpokeGateRow], spoke: &str) -> &'a SpokeGateRow {
    rows.iter().find(|r| r.spoke == spoke).unwrap()
}

pub(crate) fn set_card(run: &Path, card: Value) {
    std::fs::write(run.join("adapter_card.json"), card.to_string()).unwrap();
}

// ---- the pre-existing behaviour --------------------------------------------------------------

#[test]
fn spoke_gate_rows_ladder_passed_spokes_not_run() {
    let temp = tempfile::tempdir().unwrap();
    let root = root();
    let ladder_hash = policy_blake3(Some(&root), LADDER_REL).unwrap();

    std::fs::write(
        temp.path().join("gate_receipt.json"),
        serde_json::to_string_pretty(&json!({
            "schema": vox_eval::gate_state::RECEIPT_SCHEMA,
            "policy_blake3": ladder_hash,
            "overall_passed": true,
            "gates": [
                {"name": "throughput", "passed": true, "block": true, "message": "150 tok/s"},
                {"name": "pass_at_k", "passed": true, "block": true, "message": "0.60 >= 0.50"}
            ]
        }))
        .unwrap(),
    )
    .unwrap();

    let rows = spoke_gate_rows(temp.path(), Some(&root));
    assert!(!rows.is_empty());
    let ladder = &rows[0];
    assert_eq!(ladder.spoke, "ladder");
    assert_eq!(ladder.state, GateState::Passed);
    assert!(ladder.applies);

    for row in &rows[1..] {
        assert_eq!(row.state, GateState::NotRun);
        assert!(!row.applies);
    }
    // No card, so a gated spoke cannot even name its base: that is what the row says.
    assert!(row(&rows, "harness").reason.contains("missing base pin"));
}

#[test]
fn d04_collateral_is_not_spoke_evidence() {
    let temp = tempfile::tempdir().unwrap();
    let root = root();
    let req = ladder_requirement(Some(&root));
    let rep = passing_collateral_report(&req);
    std::fs::write(
        temp.path().join("collateral_damage_report.json"),
        serde_json::to_string_pretty(&rep).unwrap(),
    )
    .unwrap();

    let ladder_hash = policy_blake3(Some(&root), LADDER_REL).unwrap();
    std::fs::write(
        temp.path().join("gate_receipt.json"),
        serde_json::to_string_pretty(&json!({
            "schema": vox_eval::gate_state::RECEIPT_SCHEMA,
            "policy_blake3": ladder_hash,
            "overall_passed": true,
            "gates": [
                {"name": "throughput", "passed": true, "block": true, "message": "150 tok/s"},
                {"name": "pass_at_k", "passed": true, "block": true, "message": "0.60 >= 0.50"}
            ]
        }))
        .unwrap(),
    )
    .unwrap();

    let rows = spoke_gate_rows(temp.path(), Some(&root));
    for row in &rows[1..] {
        assert_eq!(
            row.state,
            GateState::NotRun,
            "spoke {} must be not_run despite passing collateral report",
            row.spoke
        );
    }
}

#[test]
fn sub_spoke_receipt_surfaces_state_without_marking_root_applying() {
    let temp = tempfile::tempdir().unwrap();
    let root = root();
    let sub = temp.path().join("spokes").join("harness");
    std::fs::create_dir_all(&sub).unwrap();
    for f in std::fs::read_dir(tracked_run(&root).path()).unwrap() {
        let f = f.unwrap();
        std::fs::copy(f.path(), sub.join(f.file_name())).unwrap();
    }
    write_relative_receipt(&sub, &root, "harness", HARNESS_V2, "pass");

    let rows = spoke_gate_rows(temp.path(), Some(&root));
    let harness = row(&rows, "harness");
    assert_eq!(harness.state, GateState::Passed, "{}", harness.reason);
    assert_eq!(harness.policy_file, HARNESS_V2);
    assert!(!harness.applies);
    let applied = applying_rows(&rows, &[]);
    assert!(!row(&applied, "harness").applies);
}

// ---- the fail-closed resolver ----------------------------------------------------------------

#[test]
fn a_card_without_a_pin_fails_closed_naming_the_card() {
    let run = tempfile::tempdir().unwrap();
    set_card(run.path(), json!({"spokes": ["harness"]}));
    let err = resolve_spoke_gate(run.path(), &root(), "harness").unwrap_err();
    assert!(err.contains("missing base pin"), "{err}");
    assert!(err.contains("adapter_card.json"), "{err}");
}

#[test]
fn a_manifest_pin_alone_is_a_pin_and_a_disagreement_is_an_error() {
    let run = tempfile::tempdir().unwrap();
    set_card(run.path(), json!({}));
    std::fs::write(
        run.path().join("training_manifest.json"),
        json!({"base_model": PIN_4B}).to_string(),
    )
    .unwrap();
    assert_eq!(run_base_pin(run.path()).unwrap(), PIN_4B);

    set_card(run.path(), json!({"base_hf_id": "Qwen/Qwen3.5-2B@abc"}));
    let err = run_base_pin(run.path()).unwrap_err();
    assert!(
        err.contains("Qwen/Qwen3.5-2B@abc") && err.contains(PIN_4B),
        "{err}"
    );
}

#[test]
fn a_relative_policy_with_an_unindexed_pin_fails_closed() {
    let run = tempfile::tempdir().unwrap();
    set_card(
        run.path(),
        json!({"base_hf_id": "Qwen/Qwen3.5-4B@deadbeef"}),
    );
    let err = resolve_spoke_gate(run.path(), &root(), "harness").unwrap_err();
    assert!(err.contains("no frozen baseline for base pin"), "{err}");
    assert!(err.contains("Qwen/Qwen3.5-4B@deadbeef"), "{err}");
}

#[test]
fn the_run_directory_name_plays_no_part() {
    let root = root();
    let parent = tempfile::tempdir().unwrap();
    let mut seen = Vec::new();
    for name in ["v99-harness-v2-4b", "run-a"] {
        let dir = parent.path().join(name);
        std::fs::create_dir_all(&dir).unwrap();
        set_card(&dir, json!({"base_hf_id": PIN_4B}));
        seen.push(resolve_spoke_gate(&dir, &root, "harness").unwrap());
    }
    assert_eq!(seen[0], seen[1]);
    let gate = seen[0].as_ref().unwrap();
    assert_eq!(gate.policy_rel, HARNESS_V2);
    assert_eq!(gate.base_pin, PIN_4B);
    assert!(gate.relative);
}

#[test]
fn a_spoke_without_an_eval_gate_is_not_gated() {
    let run = tempfile::tempdir().unwrap();
    // Not even a card: "not gated" is decided before any pin is needed.
    assert_eq!(
        resolve_spoke_gate(run.path(), &root(), "tool-selection").unwrap(),
        None
    );
}

#[test]
fn a_legacy_policy_needs_a_pin_but_not_an_index_entry() {
    let run = tempfile::tempdir().unwrap();
    set_card(run.path(), json!({"base_hf_id": "Qwen/Whatever@1"}));
    let gate = resolve_spoke_gate(run.path(), &root(), "vox-lang")
        .unwrap()
        .unwrap();
    assert_eq!(gate.policy_rel, VOX_LANG);
    assert!(!gate.relative);
}

// ---- bound-input staleness -------------------------------------------------------------------

#[test]
fn a_harness_row_passes_and_goes_stale_when_a_bound_report_changes() {
    let ws = temp_workspace(false);
    let run = tracked_run(&root());
    write_relative_receipt(run.path(), ws.path(), "harness", HARNESS_V2, "pass");

    let rows = spoke_gate_rows(run.path(), Some(ws.path()));
    let harness = row(&rows, "harness");
    assert_eq!(harness.state, GateState::Passed, "{}", harness.reason);

    let report = run.path().join("suite_report.condense.json");
    let mut text = std::fs::read_to_string(&report).unwrap();
    text.push('\n');
    std::fs::write(&report, text).unwrap();
    let rows = spoke_gate_rows(run.path(), Some(ws.path()));
    let harness = row(&rows, "harness");
    assert_eq!(harness.state, GateState::NeedsReGate);
    assert!(
        harness.reason.contains("suites.condense.report_blake3"),
        "{}",
        harness.reason
    );
}

#[test]
fn editing_a_baseline_or_an_item_file_makes_a_receipt_stale() {
    for (rel, key) in [
        (
            format!("{FROZEN_4B}/suite_report.vox_native.json"),
            "suites.vox_native.base_blake3",
        ),
        (
            "mens/data/harness_suites/vox_native.v1.jsonl".to_string(),
            "items_blake3",
        ),
    ] {
        let ws = temp_workspace(false);
        let run = tracked_run(&root());
        write_relative_receipt(run.path(), ws.path(), "harness", HARNESS_V2, "pass");
        let mut text = std::fs::read_to_string(ws.path().join(&rel)).unwrap();
        text.push('\n');
        std::fs::write(ws.path().join(&rel), text).unwrap();
        let rows = spoke_gate_rows(run.path(), Some(ws.path()));
        let harness = row(&rows, "harness");
        assert_eq!(harness.state, GateState::NeedsReGate, "{rel}");
        assert!(harness.reason.contains(key), "{}", harness.reason);
    }
}

#[test]
fn a_resolution_error_is_not_run_without_a_receipt_and_stale_with_one() {
    let ws = temp_workspace(false);
    let run = tempfile::tempdir().unwrap();
    set_card(run.path(), json!({"spokes": ["harness"]}));
    let rows = spoke_gate_rows(run.path(), Some(ws.path()));
    let harness = row(&rows, "harness");
    assert_eq!(harness.state, GateState::NotRun);
    assert!(
        harness.reason.contains("missing base pin"),
        "{}",
        harness.reason
    );

    std::fs::write(
        run.path().join("gate_receipt.harness.json"),
        json!({
            "schema": vox_eval::gate_state::RECEIPT_SCHEMA,
            "policy_blake3": policy_blake3(Some(ws.path()), HARNESS_V2).unwrap(),
            "verdict": "pass",
            "overall_passed": true,
            "gates": [],
            "inputs": {}
        })
        .to_string(),
    )
    .unwrap();
    let rows = spoke_gate_rows(run.path(), Some(ws.path()));
    let harness = row(&rows, "harness");
    assert_eq!(harness.state, GateState::NeedsReGate);
    assert!(
        harness.reason.contains("missing base pin"),
        "{}",
        harness.reason
    );
}

/// A rust run on the 4B pin: the adapter's rust_bench report is the tracked base's own.
fn rust_run(ws_root: &Path) -> tempfile::TempDir {
    let run = tracked_run(&root());
    std::fs::copy(
        root().join(FROZEN_4B).join("suite_report.rust_bench.json"),
        run.path().join("suite_report.rust_bench.json"),
    )
    .unwrap();
    assert!(ws_root.join(RUST_V2).is_file());
    run
}

#[test]
fn rust_with_a_frozen_base_reads_the_receipt_verdict() {
    let ws = temp_workspace(false);
    let run = rust_run(ws.path());
    write_relative_receipt(run.path(), ws.path(), "rust", RUST_V2, "inconclusive");
    let rows = spoke_gate_rows(run.path(), Some(ws.path()));
    assert_eq!(row(&rows, "rust").state, GateState::Inconclusive);
}

#[test]
fn rust_without_a_frozen_base_can_never_read_passed() {
    let full = temp_workspace(false);
    let run = rust_run(full.path());
    // The receipt is written while the base still exists, then the base entry goes away.
    write_relative_receipt(run.path(), full.path(), "rust", RUST_V2, "pass");

    let ws = temp_workspace(true);
    let rows = spoke_gate_rows(run.path(), Some(ws.path()));
    let rust = row(&rows, "rust");
    assert_eq!(rust.state, GateState::NeedsReGate, "{}", rust.reason);
    assert!(rust.reason.contains("rust_bench"), "{}", rust.reason);

    std::fs::remove_file(run.path().join("gate_receipt.rust.json")).unwrap();
    let rows = spoke_gate_rows(run.path(), Some(ws.path()));
    let rust = row(&rows, "rust");
    assert_eq!(rust.state, GateState::NotRun);
    assert!(rust.reason.contains("rust_bench"), "{}", rust.reason);
}

#[test]
fn rust_with_an_unindexed_pin_has_no_fallback_policy() {
    let run = tempfile::tempdir().unwrap();
    set_card(
        run.path(),
        json!({"base_hf_id": "Qwen/Qwen3.5-4B@feedface"}),
    );
    let err = resolve_spoke_gate(run.path(), &root(), "rust").unwrap_err();
    assert!(err.contains("Qwen/Qwen3.5-4B@feedface"), "{err}");
}

// ---- legacy rows -----------------------------------------------------------------------------

fn write_vox_lang_report(run: &Path, scorer_commit: Option<&str>) {
    let mut inputs =
        json!({"items": RUST_ITEMS, "gone": "mens/data/gone.jsonl", "prompt": "legacy"});
    if let Some(c) = scorer_commit {
        inputs["scorer_commit"] = json!(c);
    }
    std::fs::write(
        run.join("suite_report.vox_lang_bench.json"),
        json!({"schema": "vox_mens_suite_report_v1", "suite": "vox_lang_bench", "n": 1,
               "inputs": inputs})
        .to_string(),
    )
    .unwrap();
}

#[test]
fn legacy_bound_inputs_bind_report_items_and_scorer_commit() {
    let ws = temp_workspace(false);
    let run = tempfile::tempdir().unwrap();
    let suites = vec![(
        "vox_lang_bench".to_string(),
        "suite_report.vox_lang_bench.json".to_string(),
    )];

    write_vox_lang_report(run.path(), None);
    let a = frozen_baselines::legacy_bound_inputs(run.path(), ws.path(), &suites).unwrap();
    assert_eq!(a["scorer_commit"]["vox_lang_bench"], "unrecorded");
    assert!(a["suites"]["vox_lang_bench"]["report_blake3"].is_string());
    assert!(a["suites"]["vox_lang_bench"]["items_blake3"].is_string());

    write_vox_lang_report(run.path(), Some("abc123"));
    let b = frozen_baselines::legacy_bound_inputs(run.path(), ws.path(), &suites).unwrap();
    assert_eq!(b["scorer_commit"]["vox_lang_bench"], "abc123");

    // A suite with no policy list binds nothing.
    let none = frozen_baselines::legacy_bound_inputs(run.path(), ws.path(), &[]).unwrap();
    assert_eq!(none, json!({}));
}

#[test]
fn a_legacy_receipt_goes_stale_when_its_report_or_item_file_changes() {
    for target in ["report", "items"] {
        let ws = temp_workspace(false);
        let run = tempfile::tempdir().unwrap();
        set_card(
            run.path(),
            json!({"base_hf_id": PIN_4B, "adapter_sha256": "aa"}),
        );
        write_vox_lang_report(run.path(), None);
        let bound = frozen_baselines::legacy_bound_inputs(
            run.path(),
            ws.path(),
            &[(
                "vox_lang_bench".to_string(),
                "suite_report.vox_lang_bench.json".to_string(),
            )],
        )
        .unwrap();
        let mut inputs = bound;
        inputs["adapter_sha256"] = json!("aa");
        std::fs::write(
            run.path().join("gate_receipt.vox-lang.json"),
            json!({
                "schema": vox_eval::gate_state::RECEIPT_SCHEMA,
                "policy_blake3": policy_blake3(Some(ws.path()), VOX_LANG).unwrap(),
                "spoke": "vox-lang",
                "overall_passed": true,
                "gates": [
                    {"name": "a", "passed": true, "block": true, "message": "ok"},
                    {"name": "b", "passed": true, "block": true, "message": "ok"}
                ],
                "inputs": inputs
            })
            .to_string(),
        )
        .unwrap();

        let rows = spoke_gate_rows(run.path(), Some(ws.path()));
        assert_eq!(
            row(&rows, "vox-lang").state,
            GateState::Passed,
            "{}",
            row(&rows, "vox-lang").reason
        );

        let (path, key) = if target == "report" {
            (
                run.path().join("suite_report.vox_lang_bench.json"),
                "suites.vox_lang_bench.report_blake3",
            )
        } else {
            (
                ws.path().join(RUST_ITEMS),
                "suites.vox_lang_bench.items_blake3",
            )
        };
        let mut text = std::fs::read_to_string(&path).unwrap();
        text.push('\n');
        std::fs::write(&path, text).unwrap();
        let rows = spoke_gate_rows(run.path(), Some(ws.path()));
        let r = row(&rows, "vox-lang");
        assert_eq!(r.state, GateState::NeedsReGate, "{target}");
        assert!(r.reason.contains(key), "{}", r.reason);
    }
}

#[test]
fn a_receipt_from_another_verdict_algorithm_version_is_stale() {
    let ws = temp_workspace(false);
    let run = tracked_run(&root());
    write_relative_receipt(run.path(), ws.path(), "harness", HARNESS_V2, "pass");
    let state = || spoke_gate_rows(run.path(), Some(ws.path()));
    assert_eq!(row(&state(), "harness").state, GateState::Passed);

    // A receipt judged by an older (or unversioned) rule must be re-judged, not trusted.
    let path = run.path().join("gate_receipt.harness.json");
    let original: Value = serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
    for edit in [json!("relative_v2.0-older"), Value::Null] {
        let mut receipt = original.clone();
        if edit.is_null() {
            receipt["inputs"]
                .as_object_mut()
                .unwrap()
                .remove("relative_gate_version");
        } else {
            receipt["inputs"]["relative_gate_version"] = edit;
        }
        std::fs::write(&path, receipt.to_string()).unwrap();
        let rows = state();
        let harness = row(&rows, "harness");
        assert_eq!(harness.state, GateState::NeedsReGate, "{}", harness.reason);
        assert!(
            harness.reason.contains("relative_gate_version"),
            "{}",
            harness.reason
        );
    }
}

#[test]
fn no_gate_reason_holds_an_absolute_path() {
    let ws = temp_workspace(false);
    let not_absolute = |reason: &str, run: &Path| {
        for dir in [ws.path(), run] {
            let dir = dir.to_str().unwrap();
            assert!(!reason.contains(dir), "{reason} names {dir}");
        }
    };

    // No receipt and no pin: the reason names the card, not where it lives.
    let bare = tempfile::tempdir().unwrap();
    set_card(bare.path(), json!({"spokes": ["harness"]}));
    let rows = spoke_gate_rows(bare.path(), Some(ws.path()));
    let reason = &row(&rows, "harness").reason;
    assert!(reason.contains("missing base pin"), "{reason}");
    not_absolute(reason, bare.path());

    // A receipt whose bound inputs can no longer be read.
    let run = tracked_run(&root());
    write_relative_receipt(run.path(), ws.path(), "harness", HARNESS_V2, "pass");
    std::fs::remove_file(run.path().join("suite_report.condense.json")).unwrap();
    let rows = spoke_gate_rows(run.path(), Some(ws.path()));
    let harness = row(&rows, "harness");
    assert_eq!(harness.state, GateState::NeedsReGate);
    assert!(
        harness.reason.contains("suite_report.condense.json"),
        "{}",
        harness.reason
    );
    not_absolute(&harness.reason, run.path());
}

#[test]
fn a_relative_receipt_cannot_be_bound_without_the_cards_adapter_sha256() {
    let ws = temp_workspace(false);
    let run = tracked_run(&root());
    let card_path = run.path().join("adapter_card.json");
    let mut card: Value =
        serde_json::from_str(&std::fs::read_to_string(&card_path).unwrap()).unwrap();
    card.as_object_mut().unwrap().remove("adapter_sha256");
    set_card(run.path(), card);
    // The receipt was written with `adapter_sha256: null`, so it matches any card that omits it.
    write_relative_receipt(run.path(), ws.path(), "harness", HARNESS_V2, "pass");

    let rows = spoke_gate_rows(run.path(), Some(ws.path()));
    let harness = row(&rows, "harness");
    assert_eq!(harness.state, GateState::NeedsReGate, "{}", harness.reason);
    assert!(
        harness.reason.contains("adapter_sha256"),
        "{}",
        harness.reason
    );
}

#[test]
fn a_ladder_whose_bound_inputs_cannot_be_read_needs_re_gate() {
    // A ladder policy that lists a suite report, and a run whose copy of it is unreadable.
    let ws = tempfile::tempdir().unwrap();
    let mut ladder = std::fs::read_to_string(root().join(LADDER_REL)).unwrap();
    ladder.push_str("\nsuites:\n  vox_lang:\n    report_file: suite_report.vox_lang.json\n");
    let ladder_path = ws.path().join(LADDER_REL);
    std::fs::create_dir_all(ladder_path.parent().unwrap()).unwrap();
    std::fs::write(ladder_path, ladder).unwrap();

    let run = tempfile::tempdir().unwrap();
    std::fs::write(run.path().join("suite_report.vox_lang.json"), "{not json").unwrap();
    std::fs::write(
        run.path().join("gate_receipt.json"),
        json!({
            "schema": vox_eval::gate_state::RECEIPT_SCHEMA,
            "policy_blake3": policy_blake3(Some(ws.path()), LADDER_REL).unwrap(),
            "overall_passed": true,
            "gates": [
                {"name": "throughput", "passed": true, "block": true, "message": "150 tok/s"},
                {"name": "pass_at_k", "passed": true, "block": true, "message": "0.60 >= 0.50"}
            ]
        })
        .to_string(),
    )
    .unwrap();

    let rows = spoke_gate_rows(run.path(), Some(ws.path()));
    let ladder = row(&rows, "ladder");
    assert_eq!(ladder.state, GateState::NeedsReGate, "{}", ladder.reason);
    assert!(
        ladder.reason.contains("cannot recompute"),
        "{}",
        ladder.reason
    );
}
