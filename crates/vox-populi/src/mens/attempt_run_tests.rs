use super::*;
use crate::mens::attempt_ledger::tests::entry;
use serde_json::json;
use std::path::PathBuf;

const PIN_4B: &str = "Qwen/Qwen3.5-4B@851bf6e806efd8d0a36b00ddf55e13ccb7b8cd0a";
const PIN_27B: &str = "Qwen/Qwen3.8-27B@37561816e66b5b9153b1b64c10968c18c1e6f4a0";
const HASH: &str = "52059d3435c776c1132b1ccbbe64badbc9c1d748a9e6be4493fbf72d95b2b566";
const RECEIPT_27B: &str = "contracts/reports/mens/v99-regate/qwen38_27b/gate_receipt.harness.json";

fn real_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .ancestors()
        .nth(2)
        .unwrap()
        .to_path_buf()
}

struct Run(tempfile::TempDir);

impl Run {
    /// A run directory holding only an adapter card for `pin`.
    fn new(pin: &str) -> Self {
        let run = Self(tempfile::tempdir().unwrap());
        run.put(
            "adapter_card.json",
            &json!({"base_hf_id": pin, "adapter_sha256": HASH, "lora_rank": 16, "lora_alpha": 8.0,
                    "corpus_hash": "c1", "train_data_sha256": "t1", "base_revision": "rev1",
                    "seed": 42, "spokes": ["harness"]}),
        );
        run
    }
    fn put(&self, name: &str, v: &Value) {
        std::fs::write(self.0.path().join(name), serde_json::to_string(v).unwrap()).unwrap();
    }
    fn record(&self, status: &str) {
        self.put(
            "train-record.json",
            &json!({"status": status, "epochs": 2, "optimizer_steps": 44,
                                              "max_runtime_secs": 16200}),
        );
    }
    fn summary(&self, run_id: &str, capped: bool) {
        self.put(
            "run_summary.json",
            &json!({"run_id": run_id, "capped": capped, "optimizer_step_count": 44}),
        );
    }
    fn telemetry(&self, lines: &[Value]) {
        let text: Vec<String> = lines.iter().map(Value::to_string).collect();
        std::fs::write(self.0.path().join("telemetry.jsonl"), text.join("\n")).unwrap();
    }
    fn facts(&self) -> RunFacts {
        read_run_facts(self.0.path(), &real_root()).unwrap()
    }
}

fn start(run_id: &str, planned: u64) -> Value {
    json!({"event": "train_start", "payload": {"run_id": run_id, "planned_optimizer_steps_total": planned}})
}
fn epoch() -> Value {
    json!({"event": "epoch_complete", "payload": {"epoch": 1}})
}
fn complete(run_id: &str, capped: bool) -> Value {
    json!({"event": "train_complete", "payload": {"run_id": run_id, "capped": capped}})
}

fn ledger(entries: Vec<crate::mens::attempt_ledger::Entry>) -> CellLedger {
    CellLedger {
        schema: "vox_mens_attempt_ledger_v1".into(),
        spoke: "harness".into(),
        size: "27B".into(),
        entries,
    }
}

fn trained_run() -> Run {
    let run = Run::new(PIN_27B);
    run.record("trained");
    run.summary("r1", false);
    run.telemetry(&[start("r1", 100), epoch(), epoch(), complete("r1", false)]);
    run
}

fn capped_run() -> Run {
    let run = Run::new(PIN_27B);
    run.record("capped");
    run.summary("r1", true);
    run.telemetry(&[start("r1", 319), epoch(), complete("r1", true)]);
    run
}

#[test]
fn a_trained_run_derives_trained() {
    let (kind, _) = derive_kind(&trained_run().facts(), &ledger(vec![]));
    assert_eq!(kind, Kind::Trained);
}

#[test]
fn a_capped_run_derives_capped_not_trained() {
    let facts = capped_run().facts();
    assert!(facts.capped && facts.consistent);
    let (kind, why) = derive_kind(&facts, &ledger(vec![]));
    assert_eq!(kind, Kind::Capped);
    assert!(why.contains("capped"), "{why}");
}

#[test]
fn a_known_adapter_sha_derives_regate() {
    let mut known = entry(Kind::Trained);
    known.adapter_sha256 = Some(HASH.into());
    let (kind, _) = derive_kind(&capped_run().facts(), &ledger(vec![known]));
    assert_eq!(kind, Kind::Regate);
}

#[test]
fn a_not_trained_or_missing_record_derives_incomplete() {
    let not_trained = Run::new(PIN_27B);
    not_trained.record("not_trained");
    let bare = Run::new(PIN_27B);
    let no_hash = Run::new(PIN_27B);
    no_hash.put("adapter_card.json", &json!({"base_hf_id": PIN_27B}));
    no_hash.record("trained");
    no_hash.summary("r1", false);
    for run in [not_trained, bare, no_hash] {
        let (kind, why) = derive_kind(&run.facts(), &ledger(vec![]));
        assert_eq!(kind, Kind::Incomplete, "{why}");
    }
}

#[test]
fn mismatched_run_files_derive_incomplete() {
    let record_trained_summary_capped = Run::new(PIN_27B);
    record_trained_summary_capped.record("trained");
    record_trained_summary_capped.summary("r1", true);
    let record_capped_summary_not = Run::new(PIN_27B);
    record_capped_summary_not.record("capped");
    record_capped_summary_not.summary("r1", false);
    let telemetry_disagrees = Run::new(PIN_27B);
    telemetry_disagrees.record("trained");
    telemetry_disagrees.summary("r1", false);
    telemetry_disagrees.telemetry(&[start("r1", 9), complete("r1", true)]);
    for run in [
        record_trained_summary_capped,
        record_capped_summary_not,
        telemetry_disagrees,
    ] {
        let facts = run.facts();
        assert!(!facts.consistent && !facts.inconsistencies.is_empty());
        let (kind, _) = derive_kind(&facts, &ledger(vec![]));
        assert_eq!(kind, Kind::Incomplete);
    }
}

#[test]
fn the_last_train_complete_matching_the_summary_run_id_decides() {
    let two_runs = [
        start("a", 10),
        complete("a", false),
        start("b", 10),
        complete("b", true),
        complete("zzz", false),
    ];
    let second = Run::new(PIN_27B);
    second.record("capped");
    second.summary("b", true);
    second.telemetry(&two_runs);
    assert!(second.facts().capped && second.facts().consistent);

    let first = Run::new(PIN_27B);
    first.record("trained");
    first.summary("a", false);
    first.telemetry(&two_runs);
    assert!(!first.facts().capped && first.facts().consistent);

    // A train_complete naming no known run is ignored, not a disagreement.
    let stray = Run::new(PIN_27B);
    stray.record("trained");
    stray.summary("a", false);
    stray.telemetry(&[start("a", 10), complete("other", true)]);
    assert!(!stray.facts().capped && stray.facts().consistent);
}

#[test]
fn epoch_events_counts_epoch_complete_events_after_the_matching_train_start() {
    let run = Run::new(PIN_27B);
    run.record("capped");
    run.summary("b", true);
    run.telemetry(&[
        start("a", 10),
        epoch(),
        epoch(),
        epoch(),
        complete("a", false),
        start("b", 319),
        epoch(),
        epoch(),
        complete("b", true),
    ]);
    let f = run.facts();
    assert_eq!(
        (f.epoch_events, f.planned_optimizer_steps),
        (Some(2), Some(319))
    );

    let none = Run::new(PIN_27B);
    none.record("trained");
    assert_eq!(none.facts().epoch_events, None);

    // The 27B shape: one partial-epoch event, 44 of 319 steps: still capped, never complete.
    let f = capped_run().facts();
    assert_eq!(
        (f.epoch_events, f.optimizer_steps, f.planned_optimizer_steps),
        (Some(1), Some(44), Some(319))
    );
    assert!(f.capped);
    assert_eq!(derive_kind(&f, &ledger(vec![])).0, Kind::Capped);
}

#[test]
fn unreadable_or_oversized_telemetry_is_unavailable_not_agreement() {
    let run = capped_run();
    std::fs::write(run.0.path().join("telemetry.jsonl"), [0xff, 0xfe, 0x00]).unwrap();
    let f = run.facts();
    assert_eq!(f.epoch_events, None);
    assert_eq!(f.planned_optimizer_steps, None);
    assert!(f.consistent && f.capped, "record and summary still decide");
}

#[test]
fn launch_argv_gives_lr_rslora_cap_and_curriculum_only_when_present() {
    let a = |s: &str| s.split_whitespace().map(String::from).collect::<Vec<_>>();
    let got = parse_launch_argv(&a(
        "train --lr 1.2e-5 --use-rslora --max-runtime-secs 16200 --curriculum",
    ));
    assert_eq!(
        got,
        ArgvFacts {
            lr: Some(1.2e-5),
            use_rslora: Some(true),
            max_runtime_secs: Some(16200),
            curriculum: Some(true)
        }
    );
    let off = parse_launch_argv(&a("train --alpha 16 --no-curriculum --lr=3e-5"));
    assert_eq!(
        (off.use_rslora, off.curriculum, off.lr),
        (Some(false), Some(false), Some(3e-5))
    );
    assert_eq!(parse_launch_argv(&a("train --alpha 16")).curriculum, None);
    assert_eq!(parse_launch_argv(&[]), ArgvFacts::default());
}

fn walk_strings(v: &Value, out: &mut Vec<String>) {
    match v {
        Value::String(s) => out.push(s.clone()),
        Value::Array(a) => a.iter().for_each(|x| walk_strings(x, out)),
        Value::Object(o) => o.values().for_each(|x| walk_strings(x, out)),
        _ => {}
    }
}

#[test]
fn manifest_snapshot_whitelists_fields_and_has_no_paths() {
    let run = Run::new(PIN_4B);
    run.record("trained");
    run.put(
        "training_manifest.json",
        &json!({"rank": 16, "alpha": 8.0, "seq_len": 1024, "epochs": 2, "grad_accum": 4, "seed": 42,
                "run_id": "r1", "candle_qlora_training_steps_executed": 114,
                "train_file": "/home/alice/data/train.jsonl", "tokenizer_path": "/home/alice/.cache/tokenizer.json",
                "launch_argv": ["vox", "mens", "train", "--data-dir", "/home/alice/data", "--lr", "2.0e-5", "--use-rslora"]}),
    );
    let snap = run.facts().manifest;
    let want = ManifestSnapshot {
        lora_rank: Some(16),
        lora_alpha: Some(8.0),
        use_rslora: Some(true),
        lr: Some(2.0e-5),
        epochs: Some(2),
        seq_len: Some(1024),
        grad_accum: Some(4),
        steps: Some(44),
        max_runtime_secs: Some(16200),
        curriculum: None,
        corpus_hash: Some("c1".into()),
        train_data_sha256: Some("t1".into()),
        base_revision: Some("rev1".into()),
        seed: Some(42),
    };
    assert_eq!(snap, want);
    let mut strings = vec![];
    walk_strings(&serde_json::to_value(&snap).unwrap(), &mut strings);
    assert!(
        strings
            .iter()
            .all(|s| !s.starts_with('/') && !s.contains("home")),
        "{strings:?}"
    );
}

#[test]
fn card_and_manifest_that_disagree_on_rank_are_inconsistent() {
    let run = Run::new(PIN_4B);
    run.record("trained");
    run.put("training_manifest.json", &json!({"rank": 8, "alpha": 8.0}));
    let f = run.facts();
    assert!(!f.consistent);
    assert_eq!(f.manifest.lora_rank, Some(16), "the card wins");
}

#[test]
fn size_comes_from_the_base_pin_never_the_directory_name() {
    // The directory is a random tempdir name; the card's pin decides.
    let f = Run::new(PIN_27B).facts();
    assert_eq!(
        (f.size.as_deref(), f.base_pin.as_deref()),
        (Some("27B"), Some(PIN_27B))
    );
    assert_eq!(f.spokes_claimed, vec!["harness".to_string()]);

    let no_pin = Run::new(PIN_27B);
    no_pin.put("adapter_card.json", &json!({"adapter_sha256": HASH}));
    let err = resolve_pin_size(no_pin.0.path(), &real_root()).unwrap_err();
    assert!(err.contains("missing base pin"), "{err}");
    let f = no_pin.facts();
    assert_eq!((f.base_pin, f.size), (None, None));
    // The card itself is required.
    assert!(read_run_facts(tempfile::tempdir().unwrap().path(), &real_root()).is_err());
}

#[test]
fn receipt_ref_is_workspace_relative_and_hash_bound() {
    let root = real_root();
    let got = read_receipt_ref(&root.join(RECEIPT_27B), &root, HASH, "harness").unwrap();
    assert_eq!(got.file, RECEIPT_27B);
    assert_eq!(got.verdict, "fail");
    assert_eq!(
        got.blake3,
        frozen_baselines::file_blake3(&root.join(RECEIPT_27B)).unwrap()
    );
}

#[test]
fn receipt_for_another_adapter_is_refused() {
    let root = real_root();
    let path = root.join(RECEIPT_27B);
    let err = read_receipt_ref(&path, &root, "deadbeef", "harness").unwrap_err();
    assert!(err.contains("deadbeef") && err.contains(HASH), "{err}");
    assert!(
        read_receipt_ref(&path, &root, HASH, "rust")
            .unwrap_err()
            .contains("spoke")
    );

    let tmp = tempfile::tempdir().unwrap();
    let write = |verdict: &str| {
        let p = tmp.path().join("r.json");
        std::fs::write(
            &p,
            json!({"spoke": "harness", "verdict": verdict, "inputs": {"adapter_sha256": HASH}})
                .to_string(),
        )
        .unwrap();
        p
    };
    assert!(
        read_receipt_ref(&write("maybe"), tmp.path(), HASH, "harness")
            .unwrap_err()
            .contains("verdict")
    );
    // A valid receipt outside the workspace root is refused.
    assert!(
        read_receipt_ref(&write("pass"), &root, HASH, "harness")
            .unwrap_err()
            .contains("outside")
    );
    // `..` never survives into the stored path.
    let dotted = root.join("contracts/../").join(RECEIPT_27B);
    assert!(read_receipt_ref(&dotted, &root, HASH, "harness").is_err());
}
