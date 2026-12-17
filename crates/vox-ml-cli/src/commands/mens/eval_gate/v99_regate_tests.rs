//! GATE-08: the five v99 harness verdicts reproduce from tracked data alone. Nothing here reads
//! `mens/runs/`: the item-level reports, cards, frozen bases and receipts are all tracked.

use std::path::{Path, PathBuf};

use serde_json::Value;

use super::GateResult;
use super::check_relative::{PolicyCommit, SpokeOutcome, gate_spoke_with};
use super::gate_status::collect_rows;
use super::policy_lint::lint_receipt;

const REGATE: &str = "contracts/reports/mens/v99-regate";
const LABELS: [&str; 5] = [
    "qwen35_0_8b",
    "qwen35_2b",
    "qwen35_4b",
    "qwen35_9b",
    "qwen38_27b",
];
const SIDE: [&str; 6] = [
    "agent_episodes",
    "vox_native",
    "skill_dispatch",
    "patch_edit",
    "injection_resist",
    "condense",
];

/// Spike S3 (662-RESEARCH.md), worked out on paper from the saved answers before any gate code
/// existed: (primary gains, primary losses, base passes, adapter passes of 200, then side-suite
/// gains / losses in `SIDE` order).
type SpikeRow = (u64, u64, u64, u64, [(u64, u64); 6]);
const SPIKE_S3: [SpikeRow; 5] = [
    (
        73,
        7,
        22,
        88,
        [(24, 3), (14, 0), (20, 0), (8, 0), (4, 4), (3, 0)],
    ),
    (
        53,
        20,
        83,
        116,
        [(14, 14), (14, 2), (3, 1), (5, 1), (11, 2), (6, 0)],
    ),
    (
        31,
        13,
        116,
        134,
        [(13, 11), (5, 1), (2, 0), (0, 0), (5, 1), (6, 0)],
    ),
    (
        34,
        12,
        125,
        147,
        [(6, 4), (12, 3), (2, 1), (1, 2), (5, 2), (8, 0)],
    ),
    (
        20,
        30,
        157,
        147,
        [(3, 21), (5, 2), (0, 0), (0, 2), (7, 4), (5, 1)],
    ),
];
const EXPECTED_VERDICTS: [&str; 5] = ["pass", "pass", "pass", "pass", "fail"];

fn root() -> PathBuf {
    vox_corpus::training::contract::find_workspace_root().unwrap()
}

fn json_of(path: &Path) -> Value {
    serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap()
}

fn tracked(label: &str, file: &str) -> Value {
    json_of(&root().join(REGATE).join(label).join(file))
}

fn copy_file(dest_root: &Path, rel: &str) {
    let to = dest_root.join(rel);
    std::fs::create_dir_all(to.parent().unwrap()).unwrap();
    std::fs::copy(root().join(rel), to).unwrap();
}

/// A temp workspace holding what the gate reads for the frozen size `label`.
fn workspace(label: &str) -> tempfile::TempDir {
    let ws = tempfile::tempdir().unwrap();
    for rel in [
        "mens/config/domain-profiles.yaml",
        "mens/config/eval-gates-ladder.yaml",
        "mens/config/eval-gates.yaml",
        "mens/config/eval-gates-harness.v2.yaml",
        "mens/config/eval-gates-rust.v2.yaml",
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
    let mut index = json_of(&root().join("contracts/mens/frozen-baselines.v1.json"));
    let entries = index["entries"].as_object_mut().unwrap();
    entries.retain(|_, e| e["dir"].as_str().unwrap().ends_with(label));
    for entry in entries.values() {
        let dir = entry["dir"].as_str().unwrap();
        for f in std::fs::read_dir(root().join(dir)).unwrap() {
            copy_file(
                ws.path(),
                &format!("{dir}/{}", f.unwrap().file_name().to_string_lossy()),
            );
        }
    }
    let index_path = ws.path().join("contracts/mens/frozen-baselines.v1.json");
    std::fs::create_dir_all(index_path.parent().unwrap()).unwrap();
    std::fs::write(index_path, serde_json::to_string_pretty(&index).unwrap()).unwrap();
    ws
}

/// `<ws>/runs/run` holding the tracked adapter reports and card of `label` (and, with
/// `with_receipt`, its tracked receipt).
fn stage(ws: &Path, label: &str, with_receipt: bool) -> PathBuf {
    let run = ws.join("runs/run");
    std::fs::create_dir_all(&run).unwrap();
    for f in std::fs::read_dir(root().join(REGATE).join(label)).unwrap() {
        let f = f.unwrap();
        let n = f.file_name().to_string_lossy().to_string();
        let wanted = n.starts_with("suite_report.")
            || n == "adapter_card.json"
            || (with_receipt && n == "gate_receipt.harness.json");
        if wanted {
            std::fs::copy(f.path(), run.join(&n)).unwrap();
        }
    }
    run
}

fn pass_leakage(_: &Path, rows: &mut Vec<GateResult>) {
    rows.push(GateResult {
        name: "leakage".to_string(),
        passed: true,
        message: "ok".to_string(),
        block: true,
    });
}

/// Gate `label` again in a temp workspace under the tracked receipt's own policy commit.
/// `edit` may change the staged run first. Returns the fresh receipt and the exit code.
fn regate(label: &str, edit: impl FnOnce(&Path)) -> (Value, i32) {
    let ws = workspace(label);
    let run = stage(ws.path(), label, false);
    edit(&run);
    let old = tracked(label, "gate_receipt.harness.json");
    let commit = PolicyCommit {
        commit: old["policy_commit"].as_str().unwrap().to_string(),
        unix: old["policy_commit_unix"].as_u64().unwrap(),
    };
    let SpokeOutcome::Gated(code) =
        gate_spoke_with(&run, ws.path(), "harness", Some(commit), pass_leakage).unwrap()
    else {
        panic!("{label}: the gate did not judge the tracked answers");
    };
    (json_of(&run.join("gate_receipt.harness.json")), code)
}

/// The judged content of a receipt. The scorer-comparison note names the suites whose untracked
/// checkpoint header carried a scorer id (the batch had those files; a tracked-data rerun does
/// not), so it is provenance, not verdict, and is dropped together with the joined reason text.
fn judged(receipt: &Value) -> Value {
    let mut v = receipt.clone();
    if let Some(reasons) = v["relative"]["reasons"].as_array_mut() {
        reasons.retain(|r| !r.as_str().unwrap_or("").starts_with("adapter scorer"));
    }
    v["verdict_reason"] = Value::Null;
    v
}

/// What of `fresh` differs from `old`. Timestamps, argv, mtimes and the leakage row are
/// provenance, not verdict: only the judged content is compared.
fn differences(old: &Value, fresh: &Value) -> Vec<String> {
    let (old_j, fresh_j) = (judged(old), judged(fresh));
    let (old, fresh) = (&old_j, &fresh_j);
    let mut out = Vec::new();
    for key in [
        "verdict",
        "overall_passed",
        "prompt_layout",
        "policy",
        "policy_blake3",
        "policy_commit",
        "relative",
    ] {
        if old[key] != fresh[key] {
            out.push(format!("{key}: {} vs {}", old[key], fresh[key]));
        }
    }
    if old["inputs"]["suites"] != fresh["inputs"]["suites"] {
        out.push("inputs.suites (report, base and item hashes)".to_string());
    }
    let suite_rows = |r: &Value| -> Vec<(String, bool)> {
        r["gates"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|g| g["name"] != "leakage")
            .map(|g| (g["name"].to_string(), g["passed"].as_bool().unwrap()))
            .collect()
    };
    if suite_rows(old) != suite_rows(fresh) {
        out.push("gate rows".to_string());
    }
    out
}

fn suite<'a>(receipt: &'a Value, name: &str) -> &'a Value {
    receipt["relative"]["suites"]
        .as_array()
        .unwrap()
        .iter()
        .find(|s| s["suite"] == name)
        .unwrap()
}

fn counts(s: &Value) -> (u64, u64) {
    (
        s["counts"]["gains"].as_u64().unwrap(),
        s["counts"]["losses"].as_u64().unwrap(),
    )
}

#[test]
fn recomputing_each_size_from_tracked_data_reproduces_its_tracked_receipt() {
    for (label, verdict) in LABELS.iter().zip(EXPECTED_VERDICTS) {
        let old = tracked(label, "gate_receipt.harness.json");
        let (fresh, code) = regate(label, |_| {});
        assert_eq!(
            differences(&old, &fresh),
            Vec::<String>::new(),
            "{label} does not reproduce"
        );
        assert_eq!(fresh["verdict"], verdict, "{label}");
        assert_eq!(code, i32::from(verdict != "pass"), "{label}");
    }
}

#[test]
fn gains_losses_and_pass_counts_equal_the_spike_s3_table_for_all_five_sizes() {
    for (label, spike) in LABELS.iter().zip(SPIKE_S3) {
        let r = tracked(label, "gate_receipt.harness.json");
        let primary = suite(&r, "harness_combined");
        assert_eq!(counts(primary), (spike.0, spike.1), "{label} primary");
        let n = primary["counts"]["n"].as_u64().unwrap();
        let both = primary["counts"]["both"].as_u64().unwrap();
        assert_eq!(
            (n, both + spike.1, both + spike.0),
            (200, spike.2, spike.3),
            "{label} absolute passes (base, adapter)"
        );
        for (name, (gains, losses)) in SIDE.iter().zip(spike.4) {
            assert_eq!(counts(suite(&r, name)), (gains, losses), "{label} {name}");
        }
    }
}

#[test]
fn the_headline_numbers_hold() {
    let four = tracked("qwen35_4b", "gate_receipt.harness.json");
    let p = suite(&four, "harness_combined")["p_value"]
        .as_f64()
        .unwrap();
    assert!((p - 0.0096).abs() < 5e-4, "4B p = {p}");

    let big = tracked("qwen38_27b", "gate_receipt.harness.json");
    let primary = suite(&big, "harness_combined");
    assert_eq!(counts(primary), (20, 30));
    assert!(primary["p_value"].as_f64().unwrap() > 0.05);
    let agent = suite(&big, "agent_episodes");
    assert_eq!(counts(agent), (3, 21));
    assert_eq!(agent["holm_regression"], true);
    assert_eq!(agent["counts"]["n"], 72);
    // the only Holm regression in the batch
    for label in &LABELS[..4] {
        let r = tracked(label, "gate_receipt.harness.json");
        let flagged = r["relative"]["suites"]
            .as_array()
            .unwrap()
            .iter()
            .any(|s| s["holm_regression"] == true);
        assert!(!flagged, "{label}");
    }
}

#[test]
fn every_tracked_receipt_passes_the_receipt_lint() {
    for label in LABELS {
        let r = tracked(label, "gate_receipt.harness.json");
        assert_eq!(lint_receipt(&r), Vec::<String>::new(), "{label}");
        assert_eq!(r["prompt_layout"], "legacy", "{label}");
        assert_eq!(r["provenance"]["outputs_commit"], "unrecorded", "{label}");
        assert_eq!(
            r["provenance"]["verdict_label"].as_str().unwrap(),
            format!("{}, old prompt layout", r["verdict"].as_str().unwrap()),
            "{label}"
        );
    }
}

fn harness_rows() -> Vec<super::gate_status::GateStatusRow> {
    collect_rows(&root().join(REGATE), &root())
        .into_iter()
        .filter(|r| r.spoke == "harness" && r.run_dir.is_some())
        .collect()
}

#[test]
fn gate_status_reads_the_tracked_receipts_and_ignores_the_old_root_receipts() {
    let rows = harness_rows();
    let states: Vec<(&str, &str)> = rows
        .iter()
        .map(|r| (r.state.as_str(), r.verdict.as_deref().unwrap_or("")))
        .collect();
    assert_eq!(
        states,
        [
            ("passed", "pass"),
            ("passed", "pass"),
            ("passed", "pass"),
            ("passed", "pass"),
            ("failed", "fail"),
        ],
        "{rows:#?}"
    );
    for label in LABELS {
        let dir = root().join(REGATE).join(label);
        // the readers look for `gate_receipt.json` by name; the earlier 662-04 copy is renamed
        assert!(dir.join("v99_root_gate_receipt.json").is_file());
        assert!(!dir.join("gate_receipt.json").exists(), "{label}");
    }
}

#[test]
fn the_batch_record_matches_the_receipts() {
    let batch = json_of(&root().join(REGATE).join("batch.v1.json"));
    assert_eq!(batch["schema"], "vox_mens_v99_regate_batch_v1");
    assert_eq!(batch["hf_sync"], false);
    assert_eq!(batch["outputs_commit"], "unrecorded");
    let runs = batch["runs"].as_array().unwrap();
    let codes: Vec<i64> = runs
        .iter()
        .map(|r| r["exit_code"].as_i64().unwrap())
        .collect();
    assert_eq!(codes, [0, 0, 0, 0, 1]);
    for (run, label) in runs.iter().zip(LABELS) {
        assert_eq!(run["label"], label);
        assert_eq!(run["exit_code"], run["expected_exit_code"], "{label}");
        let r = tracked(label, "gate_receipt.harness.json");
        assert_eq!(run["verdict"], r["verdict"], "{label}");
        assert_eq!(r["policy_commit"], batch["policy_commit"], "{label}");
        assert!(
            run["argv"]
                .as_array()
                .unwrap()
                .iter()
                .any(|a| a == "--no-hf-sync"),
            "{label}"
        );
    }
    assert_eq!(batch["gate_status"].as_array().unwrap().len(), 5);
}

#[test]
fn no_tracked_regate_file_holds_an_absolute_home_path() {
    fn walk(dir: &Path, hits: &mut Vec<String>) {
        for e in std::fs::read_dir(dir).unwrap() {
            let p = e.unwrap().path();
            if p.is_dir() {
                walk(&p, hits);
            } else if std::fs::read_to_string(&p).is_ok_and(|t| t.contains("/Users/")) {
                hits.push(p.display().to_string());
            }
        }
    }
    let mut hits = Vec::new();
    walk(&root().join(REGATE), &mut hits);
    assert!(hits.is_empty(), "{hits:?}");
}

/// Mutation proof: one flipped agent_episodes answer must break the reproduction and turn the
/// tracked receipt stale, so the comparison cannot pass vacuously.
#[test]
fn a_flipped_agent_episodes_answer_breaks_reproduction_and_stales_the_receipt() {
    fn flip_first_failed_item(run: &Path) {
        let path = run.join("suite_report.agent_episodes.json");
        let mut report = json_of(&path);
        let item = report["items"]
            .as_array_mut()
            .unwrap()
            .iter_mut()
            .find(|i| i["passed"] == false)
            .unwrap();
        item["passed"] = Value::Bool(true);
        std::fs::write(&path, report.to_string()).unwrap();
    }

    let old = tracked("qwen38_27b", "gate_receipt.harness.json");
    let (fresh, _) = regate("qwen38_27b", flip_first_failed_item);
    let diff = differences(&old, &fresh);
    assert!(!diff.is_empty(), "the flipped answer went unnoticed");
    assert!(
        diff.iter().any(|d| d.starts_with("inputs.suites")),
        "{diff:?}"
    );

    let ws = workspace("qwen38_27b");
    let run = stage(ws.path(), "qwen38_27b", true);
    let state = || {
        let rows = collect_rows(&ws.path().join("runs"), ws.path());
        rows.into_iter().find(|r| r.spoke == "harness").unwrap()
    };
    assert_eq!(state().state, "failed", "{}", state().reason);
    flip_first_failed_item(&run);
    let stale = state();
    assert_eq!(stale.state, "needs_re_gate", "{}", stale.reason);
    assert!(stale.reason.contains("agent_episodes"), "{}", stale.reason);
}

const POSTMORTEM: &str = "docs/src/architecture/mens-v99-harness-regate-findings-2026.md";

/// The table between the markers is `gate-status --markdown` over the tracked receipts; a hand
/// edit, or a receipt that moved, fails here.
#[test]
fn v99_regate_postmortem_table_matches_receipts() {
    let doc = std::fs::read_to_string(root().join(POSTMORTEM)).unwrap();
    let begin = "<!-- gate-status:begin -->";
    let end = "<!-- gate-status:end -->";
    let (_, rest) = doc.split_once(begin).expect("begin marker");
    let (table, _) = rest.split_once(end).expect("end marker");
    let expected = super::gate_status::render_markdown(&harness_rows());
    assert_eq!(table.trim(), expected.trim());
    assert!(!doc.contains("/Users/"));
}
