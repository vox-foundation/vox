use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use clap::Parser;
use serde_json::Value;

use super::*;

const PIN_2B: &str = "Qwen/Qwen3.5-2B@15852e8c16360a2fea060d615a32b45270f8a8fc";
const HASH: &str = "52059d3435c776c1132b1ccbbe64badbc9c1d748a9e6be4493fbf72d95b2b566";
const LEDGER_2B: &str = "contracts/mens/attempt-ledger/harness/2B.v1.json";

#[derive(Parser)]
struct Cli {
    #[command(flatten)]
    attempt: AttemptArgs,
}

fn real_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .ancestors()
        .nth(2)
        .unwrap()
        .to_path_buf()
}

/// A tempdir workspace holding the two tracked files the ledger path allow-list reads.
struct Ws(tempfile::TempDir);

impl Ws {
    fn new() -> Self {
        let ws = Self(tempfile::tempdir().unwrap());
        for rel in [
            "mens/config/domain-profiles.yaml",
            "contracts/mens/frozen-baselines.v1.json",
        ] {
            let to = ws.root().join(rel);
            std::fs::create_dir_all(to.parent().unwrap()).unwrap();
            std::fs::copy(real_root().join(rel), to).unwrap();
        }
        ws
    }
    fn root(&self) -> &Path {
        self.0.path()
    }
    fn put(&self, rel: &str, v: &Value) {
        let to = self.root().join(rel);
        std::fs::create_dir_all(to.parent().unwrap()).unwrap();
        std::fs::write(to, serde_json::to_string(v).unwrap()).unwrap();
    }
    /// A finished run under `runs/<name>`; `status` is the train record's status.
    fn run(&self, name: &str, pin: &str, hash: &str, status: &str) -> PathBuf {
        let capped = status == "capped";
        let p = |f: &str| format!("runs/{name}/{f}");
        self.put(
            &p("adapter_card.json"),
            &json!({"base_hf_id": pin, "adapter_sha256": hash, "lora_rank": 16, "lora_alpha": 8.0,
                    "corpus_hash": "c1c1c1c1c1c1c1c1", "train_data_sha256": "d2d2d2d2d2d2d2d2", "base_revision": "rev1",
                    "spokes": ["harness"]}),
        );
        self.put(
            &p("train-record.json"),
            &json!({"status": status, "epochs": 2, "optimizer_steps": 44, "max_runtime_secs": 16200}),
        );
        self.put(
            &p("run_summary.json"),
            &json!({"run_id": "r1", "capped": capped, "optimizer_step_count": 44}),
        );
        self.put(
            &p("training_manifest.json"),
            &json!({"run_id": "r1", "rank": 16, "alpha": 8.0, "seq_len": 1024, "epochs": 2,
                    "grad_accum": 4, "seed": 42,
                    "launch_argv": ["vox", "mens", "train", "--lr", "2e-5"]}),
        );
        let lines = [
            json!({"event": "train_start", "payload": {"run_id": "r1", "planned_optimizer_steps_total": 100}}),
            json!({"event": "epoch_complete", "payload": {"epoch": 1}}),
            json!({"event": "train_complete", "payload": {"run_id": "r1", "capped": capped}}),
        ];
        let text: Vec<String> = lines.iter().map(Value::to_string).collect();
        std::fs::write(self.root().join(p("telemetry.jsonl")), text.join("\n")).unwrap();
        self.root().join("runs").join(name)
    }
    fn receipt(&self, run: &Path, verdict: &str, hash: &str) -> PathBuf {
        let path = run.join("gate_receipt.harness.json");
        std::fs::write(
            &path,
            json!({"spoke": "harness", "verdict": verdict, "inputs": {"adapter_sha256": hash}})
                .to_string(),
        )
        .unwrap();
        path
    }
    fn ledger_bytes(&self) -> Option<Vec<u8>> {
        std::fs::read(self.root().join(LEDGER_2B)).ok()
    }
    fn ledger(&self) -> Value {
        serde_json::from_slice(&self.ledger_bytes().expect("ledger file")).unwrap()
    }
    /// Three counted passing attempts, written the way the CLI would (through `append`).
    fn fill_cap(&self) {
        for i in 0..MAX_COUNTED {
            let mut e = new_entry(Kind::Trained);
            e.adapter_sha256 = Some(format!("{i:064x}"));
            e.receipt = Some(ReceiptRef {
                file: format!("r/{i}.json"),
                blake3: "b".into(),
                verdict: "pass".into(),
            });
            e.manifest = Some(Default::default());
            e.preflight = Some(ledger::PreflightSnapshot {
                capped: false,
                run_status: "trained".into(),
                complete: true,
                clean: true,
                flags: vec![],
                details: json!({}),
            });
            ledger::append(self.root(), "harness", "2B", e).unwrap();
        }
    }
}

const MAX_COUNTED: usize = ledger::MAX_COUNTED_ATTEMPTS;

fn rec(run: Option<&Path>) -> RecordArgs {
    RecordArgs {
        run_dir: run.map(Path::to_path_buf),
        spoke: "harness".into(),
        size: None,
        receipt: None,
        diagnosis: None,
        cause_field: vec![],
        evidence: None,
        observe: vec![],
        amend: None,
        dry_run: false,
        write_preflight: false,
    }
}

fn status(ws: &Ws) -> Outcome {
    let args = StatusArgs {
        spoke: Some("harness".into()),
        json: false,
    };
    status_output(&args, ws.root()).unwrap()
}

fn snapshot(root: &Path) -> BTreeMap<PathBuf, Vec<u8>> {
    fn walk(dir: &Path, out: &mut BTreeMap<PathBuf, Vec<u8>>) {
        for e in std::fs::read_dir(dir).unwrap().flatten() {
            let p = e.path();
            if p.is_dir() {
                walk(&p, out);
            } else {
                out.insert(p.clone(), std::fs::read(&p).unwrap());
            }
        }
    }
    let mut out = BTreeMap::new();
    walk(root, &mut out);
    out
}

fn trained_run(ws: &Ws, name: &str, hash: &str) -> PathBuf {
    let run = ws.run(name, PIN_2B, hash, "trained");
    ws.receipt(&run, "pass", hash);
    run
}

#[test]
fn record_a_finished_run_writes_one_trained_entry() {
    let ws = Ws::new();
    let run = trained_run(&ws, "a", HASH);
    let out = record_output(&rec(Some(&run)), ws.root()).unwrap();
    assert!(out.accepted, "{}", out.text);
    let l = ws.ledger();
    let e = &l["entries"][0];
    assert_eq!(l["entries"].as_array().unwrap().len(), 1);
    assert_eq!(e["kind"], "trained");
    assert_eq!(e["adapter_sha256"], HASH);
    assert_eq!(e["receipt"]["file"], "runs/a/gate_receipt.harness.json");
    assert_eq!(
        e["receipt"]["blake3"],
        frozen_baselines::file_blake3(&run.join("gate_receipt.harness.json")).unwrap()
    );
    assert_eq!(e["manifest"]["lora_rank"], 16);
    assert!(e["preflight"].is_object());
    assert!(
        status(&ws).text.contains("harness 2B  1/3 counted"),
        "{}",
        status(&ws).text
    );
}

#[test]
fn the_kind_comes_from_the_run_not_the_operator() {
    // capped: logged, never counted
    let ws = Ws::new();
    let capped = ws.run("c", PIN_2B, HASH, "capped");
    let out = record_output(&rec(Some(&capped)), ws.root()).unwrap();
    assert!(
        out.accepted && out.text.contains("kind: capped"),
        "{}",
        out.text
    );
    assert_eq!(ws.ledger()["entries"][0]["kind"], "capped");
    let s = status(&ws).text;
    assert!(s.contains("harness 2B  0/3 counted, 1 logged"), "{s}");

    // the same adapter again is a regate
    let again = ws.run("c2", PIN_2B, HASH, "capped");
    record_output(&rec(Some(&again)), ws.root()).unwrap();
    assert_eq!(ws.ledger()["entries"][1]["kind"], "regate");

    // a run that says it was not trained is incomplete
    let ws = Ws::new();
    let nt = ws.run("n", PIN_2B, HASH, "not_trained");
    record_output(&rec(Some(&nt)), ws.root()).unwrap();
    assert_eq!(ws.ledger()["entries"][0]["kind"], "incomplete");

    // there is no way to say the kind on the command line
    let bad = Cli::try_parse_from(["t", "record", "--spoke", "harness", "--kind", "trained"]);
    assert!(bad.is_err(), "--kind must not exist");
    let ok = Cli::try_parse_from(["t", "record", "--spoke", "harness", "--run-dir", "x"]);
    assert!(ok.is_ok());
}

#[test]
fn a_refusal_exits_1_and_writes_nothing() {
    // fourth counted attempt
    let ws = Ws::new();
    ws.fill_cap();
    let before = ws.ledger_bytes().unwrap();
    let run = trained_run(&ws, "d", HASH);
    let out = record_output(&rec(Some(&run)), ws.root()).unwrap();
    assert!(!out.accepted);
    assert!(out.text.contains("already has 3 of 3"), "{}", out.text);
    assert_eq!(ws.ledger_bytes().unwrap(), before);

    // a counted attempt with no receipt
    let ws = Ws::new();
    let run = ws.run("e", PIN_2B, HASH, "trained");
    let out = record_output(&rec(Some(&run)), ws.root()).unwrap();
    assert!(
        !out.accepted && out.text.contains("needs a gate receipt"),
        "{}",
        out.text
    );
    assert!(ws.ledger_bytes().is_none());

    // a failed verdict with no diagnosis, then the same run with one
    let ws = Ws::new();
    let run = ws.run("f", PIN_2B, HASH, "trained");
    ws.receipt(&run, "fail", HASH);
    let out = record_output(&rec(Some(&run)), ws.root()).unwrap();
    assert!(
        !out.accepted && out.text.contains("needs a diagnosis"),
        "{}",
        out.text
    );
    assert!(ws.ledger_bytes().is_none());
    let mut with = rec(Some(&run));
    with.diagnosis = Some(DiagnosisArg::Hyperparameters);
    with.cause_field = vec!["lora_alpha".into()];
    with.evidence = Some("alpha 8 against 16 at the other sizes".into());
    with.observe = vec!["lora_alpha:verified:8 here, 16 at 4B".into()];
    let out = record_output(&with, ws.root()).unwrap();
    assert!(out.accepted, "{}", out.text);
    let d = &ws.ledger()["entries"][0]["diagnosis"];
    assert_eq!(d["class"], "hyperparameters");
    assert_eq!(d["evidence"][0]["status"], "verified");
    assert!(
        out.text.contains("diagnosis: hyperparameters (lora_alpha)"),
        "{}",
        out.text
    );
}

#[test]
fn size_cross_check_and_spoke_claim() {
    let ws = Ws::new();
    let run = trained_run(&ws, "a", HASH);
    let mut wrong_size = rec(Some(&run));
    wrong_size.size = Some("4B".into());
    let e = record_output(&wrong_size, ws.root())
        .err()
        .unwrap()
        .to_string();
    assert!(
        e.contains("4B") && e.contains("2B") && e.contains(PIN_2B),
        "{e}"
    );
    let mut other = rec(Some(&run));
    other.spoke = "rust".into();
    let e = record_output(&other, ws.root()).err().unwrap().to_string();
    assert!(e.contains("claims spoke(s) harness"), "{e}");
    let mut outside = rec(Some(&run));
    outside.spoke = "rocks".into();
    let e = record_output(&outside, ws.root())
        .err()
        .unwrap()
        .to_string();
    assert!(e.contains("eval_gate"), "{e}");
    // a card with no pin names the missing pin
    std::fs::write(run.join("adapter_card.json"), r#"{"adapter_sha256": "x"}"#).unwrap();
    let e = record_output(&rec(Some(&run)), ws.root())
        .err()
        .unwrap()
        .to_string();
    assert!(e.contains("missing base pin"), "{e}");
    assert!(ws.ledger_bytes().is_none());
}

#[test]
fn dry_run_writes_nothing_and_reports_the_would_be_entry() {
    let ws = Ws::new();
    let run = trained_run(&ws, "a", HASH);
    let before = snapshot(ws.root());
    let mut args = rec(Some(&run));
    args.dry_run = true;
    let out = record_output(&args, ws.root()).unwrap();
    assert!(out.accepted, "{}", out.text);
    for want in [
        "kind: trained",
        "preflight: ",
        "would record",
        "harness 2B  0/3  no ledger",
    ] {
        assert!(out.text.contains(want), "{want}: {}", out.text);
    }
    assert_eq!(snapshot(ws.root()), before);

    ws.fill_cap();
    let before = snapshot(ws.root());
    let out = record_output(&args, ws.root()).unwrap();
    assert!(
        !out.accepted && out.text.contains("would refuse"),
        "{}",
        out.text
    );
    assert_eq!(snapshot(ws.root()), before);
}

#[test]
fn an_explicit_receipt_that_fails_is_an_error_a_missing_default_receipt_is_not() {
    let ws = Ws::new();
    let run = ws.run("a", PIN_2B, HASH, "trained");
    let other = ws.receipt(&run, "pass", &"0".repeat(64));
    let mut args = rec(Some(&run));
    args.receipt = Some(other);
    let e = record_output(&args, ws.root()).err().unwrap().to_string();
    assert!(e.contains("bound to adapter"), "{e}");
    // no default receipt: a counted run is refused by the rule ...
    std::fs::remove_file(run.join("gate_receipt.harness.json")).unwrap();
    let out = record_output(&rec(Some(&run)), ws.root()).unwrap();
    assert!(!out.accepted && out.text.contains("needs a gate receipt"));
    // ... but a capped run is a log entry and needs none
    let capped = ws.run("c", PIN_2B, HASH, "capped");
    let out = record_output(&rec(Some(&capped)), ws.root()).unwrap();
    assert!(
        out.accepted && out.text.contains("receipt: none"),
        "{}",
        out.text
    );
    assert!(ws.ledger()["entries"][0]["receipt"].is_null());
}

#[test]
fn status_marks_unreadable_cells() {
    let ws = Ws::new();
    let run = trained_run(&ws, "a", HASH);
    record_output(&rec(Some(&run)), ws.root()).unwrap();
    let path = ws.root().join(LEDGER_2B);
    let text = std::fs::read_to_string(&path).unwrap();
    let corrupt = text.replace("\"trained\"", "\"trainee\"");
    std::fs::write(&path, &corrupt).unwrap();
    let out = status(&ws);
    assert!(!out.accepted);
    assert!(out.text.contains("harness 2B  UNREADABLE:"), "{}", out.text);
    assert!(!out.text.contains("harness 2B  0/3"), "never shown as 0/3");
    assert!(
        out.text.contains("harness 4B  0/3  no ledger"),
        "{}",
        out.text
    );
    // and recording into the unreadable cell is an error, never an overwrite
    let run = trained_run(&ws, "b", &"1".repeat(64));
    assert!(record_output(&rec(Some(&run)), ws.root()).is_err());
    assert_eq!(std::fs::read_to_string(&path).unwrap(), corrupt);
}

#[test]
fn free_text_with_a_home_path_is_refused() {
    let ws = Ws::new();
    let run = trained_run(&ws, "a", HASH);
    let unix = ["", "Users", "alice", "run"].join("/");
    let drive = concat!("C:", "\\work\\run");
    let mut args = rec(Some(&run));
    args.dry_run = true;
    args.diagnosis = Some(DiagnosisArg::Data);
    args.cause_field = vec!["corpus_hash".into()];
    for bad in [unix.as_str(), drive] {
        let mut a = RecordArgs {
            evidence: Some(format!("see {bad}")),
            ..args.clone()
        };
        let e = record_output(&a, ws.root()).err().unwrap().to_string();
        assert!(e.contains("--evidence"), "{e}");
        a.evidence = Some("fine".into());
        a.observe = vec![format!("corpus_hash:unverified:in {bad}")];
        let e = record_output(&a, ws.root()).err().unwrap().to_string();
        assert!(e.contains("--observe"), "{e}");
    }
    args.evidence = Some("the corpus changed between sizes".into());
    args.observe = vec!["corpus_hash:unverified:run dir not recovered".into()];
    assert!(record_output(&args, ws.root()).unwrap().accepted);
    assert!(!has_machine_path("https://example.org/a runs/x/y 1:2:3"));
}

#[test]
fn bad_observe_and_stray_diagnosis_flags_are_errors() {
    let ws = Ws::new();
    let run = trained_run(&ws, "a", HASH);
    for bad in ["nocolons", "f:maybe:text", "f:verified:", ":verified:t"] {
        let mut a = rec(Some(&run));
        a.observe = vec![bad.into()];
        let e = record_output(&a, ws.root()).err().unwrap().to_string();
        assert!(e.contains("field:status:text"), "{bad}: {e}");
    }
    let mut a = rec(Some(&run));
    a.cause_field = vec!["lr".into()];
    assert!(record_output(&a, ws.root()).is_err());
    assert!(ws.ledger_bytes().is_none());
}

#[test]
fn amend_appends_a_diagnosis_update_to_an_earlier_attempt() {
    let ws = Ws::new();
    let run = trained_run(&ws, "a", HASH);
    record_output(&rec(Some(&run)), ws.root()).unwrap();
    let mut amend = rec(None);
    amend.amend = Some(1);
    amend.size = Some("2B".into());
    amend.diagnosis = Some(DiagnosisArg::Hyperparameters);
    amend.cause_field = vec!["lora_alpha".into()];
    amend.evidence = Some("alpha is 8 here and 16 at 4B".into());
    let out = record_output(&amend, ws.root()).unwrap();
    assert!(out.accepted, "{}", out.text);
    let e = &ws.ledger()["entries"][1];
    assert_eq!(
        (e["kind"].as_str(), e["target_seq"].as_u64()),
        (Some("diagnosis_update"), Some(1))
    );
    assert!(
        status(&ws)
            .text
            .contains("diagnosis: hyperparameters (lora_alpha)")
    );
    // an unknown target is a refusal; mixing in a run is an error
    amend.amend = Some(9);
    let out = record_output(&amend, ws.root()).unwrap();
    assert!(
        !out.accepted && out.text.contains("target_seq 9"),
        "{}",
        out.text
    );
    let mut mixed = rec(Some(&run));
    mixed.amend = Some(1);
    assert!(record_output(&mixed, ws.root()).is_err());
    let mut no_size = amend;
    no_size.size = None;
    assert!(record_output(&no_size, ws.root()).is_err());
}

#[test]
fn write_preflight_merges_only_after_a_recorded_entry() {
    let ws = Ws::new();
    let run = trained_run(&ws, "a", HASH);
    let mut args = rec(Some(&run));
    args.write_preflight = true;
    // no training-preflight.json yet: the entry is recorded and the text says why nothing merged
    let out = record_output(&args, ws.root()).unwrap();
    assert!(
        out.accepted && out.text.contains("training-preflight.json was not updated"),
        "{}",
        out.text
    );
    let pf = run.join("training-preflight.json");
    std::fs::write(
        &pf,
        json!({"schema_version": 1, "contract_digest": "d", "execution_kernel": "k"}).to_string(),
    )
    .unwrap();
    let run2 = ws.run("b", PIN_2B, &"2".repeat(64), "capped");
    std::fs::copy(&pf, run2.join("training-preflight.json")).unwrap();
    let out = record_output(&args_for(&run2), ws.root()).unwrap();
    assert!(out.accepted, "{}", out.text);
    let merged: Value = serde_json::from_str(
        &std::fs::read_to_string(run2.join("training-preflight.json")).unwrap(),
    )
    .unwrap();
    assert!(merged["post_run"]["capped"].as_bool().unwrap());
    // a refusal never touches the run directory
    let full = Ws::new();
    full.fill_cap();
    let run3 = trained_run(&full, "c", &"3".repeat(64));
    std::fs::copy(&pf, run3.join("training-preflight.json")).unwrap();
    let before = std::fs::read(run3.join("training-preflight.json")).unwrap();
    assert!(
        !record_output(&args_for(&run3), full.root())
            .unwrap()
            .accepted
    );
    assert_eq!(
        std::fs::read(run3.join("training-preflight.json")).unwrap(),
        before
    );
}

fn args_for(run: &Path) -> RecordArgs {
    let mut a = rec(Some(run));
    a.write_preflight = true;
    a
}

#[test]
fn status_json_has_the_schema_and_one_row_per_size() {
    let ws = Ws::new();
    let run = trained_run(&ws, "a", HASH);
    record_output(&rec(Some(&run)), ws.root()).unwrap();
    let args = StatusArgs {
        spoke: Some("harness".into()),
        json: true,
    };
    let out = status_output(&args, ws.root()).unwrap();
    let doc: Value = serde_json::from_str(&out.text).unwrap();
    assert_eq!(doc["schema"], STATUS_SCHEMA);
    let cells = doc["cells"].as_array().unwrap();
    let sizes: Vec<&str> = cells.iter().map(|c| c["size"].as_str().unwrap()).collect();
    assert_eq!(sizes, ["0.8B", "2B", "4B", "9B", "27B"]);
    for key in [
        "spoke",
        "size",
        "counted",
        "cap",
        "logged",
        "ended",
        "exhausted",
        "diagnosis",
        "latest_kind",
        "latest_receipt",
    ] {
        assert!(cells.iter().all(|c| c.get(key).is_some()), "{key}");
    }
    let two = &cells[1];
    assert_eq!(
        (two["counted"].as_u64(), two["cap"].as_u64()),
        (Some(1), Some(3))
    );
    assert_eq!(two["latest_kind"], "trained");
    assert_eq!(two["latest_receipt"]["verdict"], "pass");
    assert!(cells[0]["latest_receipt"].is_null());
    // no spoke given: every spoke that has an eval_gate
    let all = status_output(
        &StatusArgs {
            spoke: None,
            json: false,
        },
        ws.root(),
    )
    .unwrap();
    assert_eq!(all.text.lines().count(), 3 * 5, "{}", all.text);
    assert!(
        status_output(
            &StatusArgs {
                spoke: Some("rocks".into()),
                json: false
            },
            ws.root()
        )
        .is_err()
    );
}
