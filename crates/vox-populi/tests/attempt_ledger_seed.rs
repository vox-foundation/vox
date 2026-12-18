//! The five tracked harness ledger files hold the real v99 history (plan 663-05, LEDG-05).
//!
//! Read-only over tracked data: the ledger files, the tracked adapter cards and the tracked
//! gate receipts. Nothing here writes to the workspace.

#![cfg(feature = "mens")]

use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};

use serde_json::Value;
use vox_populi::mens::attempt_ledger::{
    CellLedger, DiagnosisClass, EvidenceStatus, Kind, SCHEMA_REL, load_cell,
};
use vox_populi::mens::attempt_rules::cell_summary;
use vox_populi::mens::frozen_baselines::file_blake3;

/// (size, tracked regate label, expected receipt verdict)
const CELLS: [(&str, &str, &str); 5] = [
    ("0.8B", "qwen35_0_8b", "pass"),
    ("2B", "qwen35_2b", "pass"),
    ("4B", "qwen35_4b", "pass"),
    ("9B", "qwen35_9b", "pass"),
    ("27B", "qwen38_27b", "fail"),
];

/// The workspace root. `VOX_SEED_TEST_ROOT` points the test at a scratch copy so a mutation
/// proof never touches the tracked files.
fn root() -> PathBuf {
    std::env::var_os("VOX_SEED_TEST_ROOT")
        .map(PathBuf::from)
        .unwrap_or_else(|| Path::new(env!("CARGO_MANIFEST_DIR")).join("../.."))
}

fn cell(size: &str) -> CellLedger {
    load_cell(&root(), "harness", size).unwrap_or_else(|e| panic!("harness {size}: {e}"))
}

fn json_file(path: &Path) -> Value {
    serde_json::from_str(&fs::read_to_string(path).unwrap_or_else(|e| panic!("{path:?}: {e}")))
        .unwrap_or_else(|e| panic!("{path:?}: {e}"))
}

fn card(label: &str) -> Value {
    json_file(&root().join(format!(
        "contracts/reports/mens/v99-regate/{label}/adapter_card.json"
    )))
}

#[test]
fn seeded_cells_have_the_expected_counts() {
    for (size, _, _) in CELLS {
        let c = cell(size);
        assert_eq!(c.entries.len(), 1, "harness {size}: one entry");
        let s = cell_summary(&c);
        assert_eq!(s.cap, 3);
        assert!(!s.ended && !s.exhausted, "harness {size}");
        if size == "2B" {
            assert_eq!((s.counted, s.logged), (1, 0), "harness 2B");
            assert_eq!(s.latest_kind, Some(Kind::Trained));
        } else {
            assert_eq!((s.counted, s.logged), (0, 1), "harness {size}");
            assert_eq!(s.latest_kind, Some(Kind::Capped));
        }
    }
}

#[test]
fn verdicts_are_the_tracked_receipt_verdicts() {
    for (size, label, verdict) in CELLS {
        let e = &cell(size).entries[0];
        let r = e
            .receipt
            .as_ref()
            .unwrap_or_else(|| panic!("{size}: receipt"));
        assert_eq!(r.verdict, verdict, "{size}");
        assert_eq!(
            r.file,
            format!("contracts/reports/mens/v99-regate/{label}/gate_receipt.harness.json")
        );
        assert!(!r.file.starts_with('/'), "{size}: path is relative");
        let path = root().join(&r.file);
        assert_eq!(file_blake3(&path).unwrap(), r.blake3, "{size}: bytes");
        let receipt = json_file(&path);
        assert_eq!(receipt["verdict"], verdict, "{size}: receipt verdict");
        assert_eq!(receipt["spoke"], "harness");
        assert_eq!(
            receipt["inputs"]["adapter_sha256"].as_str(),
            e.adapter_sha256.as_deref(),
            "{size}: receipt is bound to the entry's adapter"
        );
    }
}

#[test]
fn hashes_match_the_tracked_cards() {
    for (size, label, _) in CELLS {
        let e = &cell(size).entries[0];
        let c = card(label);
        let m = e.manifest.as_ref().expect("manifest");
        assert_eq!(
            e.adapter_sha256.as_deref(),
            c["adapter_sha256"].as_str(),
            "{size}"
        );
        assert_eq!(
            m.train_data_sha256.as_deref(),
            c["train_data_sha256"].as_str(),
            "{size}"
        );
        assert_eq!(
            m.corpus_hash.as_deref(),
            c["corpus_hash"].as_str(),
            "{size}"
        );
        assert_eq!(
            m.base_revision.as_deref(),
            c["base_revision"].as_str(),
            "{size}"
        );
        assert_eq!(
            m.lora_rank.map(u64::from),
            c["lora_rank"].as_u64(),
            "{size}"
        );
        assert_eq!(m.lora_alpha, c["lora_alpha"].as_f64(), "{size}");
        assert_eq!(m.seed, c["seed"].as_u64(), "{size}");
    }
}

#[test]
fn the_27b_cell_records_the_hyperparameter_diagnosis() {
    let e = &cell("27B").entries[0];
    let d = e.diagnosis.as_ref().expect("27B diagnosis");
    assert_eq!(d.class, DiagnosisClass::Hyperparameters);
    for f in [
        "steps",
        "max_runtime_secs",
        "lora_alpha",
        "use_rslora",
        "seq_len",
    ] {
        assert!(d.cause_fields.iter().any(|c| c == f), "cause field {f}");
    }
    assert!(!d.summary.trim().is_empty());
    let status = |f: &str| d.evidence.iter().find(|x| x.field == f).map(|x| x.status);
    assert_eq!(status("steps"), Some(EvidenceStatus::Verified));
    assert_eq!(status("lora_alpha"), Some(EvidenceStatus::Verified));
    assert_eq!(status("seq_len"), Some(EvidenceStatus::Unverified));
    // a candidate list, not a finding
    assert!(d.summary.contains("candidate"), "{}", d.summary);

    let m = e.manifest.as_ref().unwrap();
    assert_eq!(m.lora_alpha, Some(8.0));
    assert_eq!(m.use_rslora, Some(true));
    assert_eq!(m.steps, Some(44));
    assert_eq!(m.seq_len, Some(1024));

    let p = e.preflight.as_ref().unwrap();
    assert!(!p.complete);
    assert!(
        p.flags.iter().any(|f| f == "incomplete_capped"),
        "{:?}",
        p.flags
    );
    // effective scale 2.0 against siblings at 1.0, while the raw alpha is lower
    assert!(
        p.flags.iter().any(|f| f == "scale_effective_higher"),
        "{:?}",
        p.flags
    );
    assert!(
        p.flags.iter().any(|f| f == "scale_direction_disagrees"),
        "{:?}",
        p.flags
    );
    let scale = &p.details["scale"];
    assert_eq!(scale["effective_scale"].as_f64(), Some(2.0));
    assert_eq!(scale["sibling_median_effective"].as_f64(), Some(1.0));

    for size in ["0.8B", "2B", "4B", "9B"] {
        assert!(
            cell(size).entries[0].diagnosis.is_none(),
            "{size}: no diagnosis"
        );
    }
}

#[test]
fn the_4b_cell_records_the_confound_and_the_unrecoverable_earlier_run() {
    let e = &cell("4B").entries[0];
    assert!(e.diagnosis.is_none());
    let obs = |f: &str| e.observations.iter().find(|o| o.field == f);
    let seq = obs("seq_len").expect("seq_len observation");
    assert_eq!(seq.status, EvidenceStatus::Confounded);
    let skip = obs("skip_curriculum").expect("skip_curriculum observation");
    assert_eq!(skip.status, EvidenceStatus::Verified);
    let earlier = obs("attempt_count").expect("earlier-run observation");
    assert_eq!(earlier.status, EvidenceStatus::Unverified);
    assert!(
        earlier.text.contains("earlier completed run"),
        "{}",
        earlier.text
    );
    assert!(earlier.text.contains("NOT counted"), "{}", earlier.text);
    assert!(earlier.text.contains("under-reported"), "{}", earlier.text);
    assert_eq!(
        cell_summary(&cell("4B")).counted,
        0,
        "no counted entry is added"
    );
}

#[test]
fn the_2b_cell_is_the_only_counted_attempt() {
    let mut trained = 0;
    for (size, _, _) in CELLS {
        trained += cell(size)
            .entries
            .iter()
            .filter(|e| e.kind == Kind::Trained)
            .count();
    }
    assert_eq!(trained, 1);
    let p = cell("2B").entries[0].preflight.clone().unwrap();
    assert!(p.complete);
    assert_eq!(
        p.details["truncation"]["state"], "unknown",
        "old run has no counters"
    );
}

#[test]
fn every_file_is_schema_valid_chained_and_clean() {
    let schema = json_file(&root().join(SCHEMA_REL));
    let validator = jsonschema::Validator::new(&schema).expect("schema compiles");
    let home = format!("/{}/", "Users");
    let linux = format!("/{}/", "home");
    for (size, _, _) in CELLS {
        let path = root().join(format!(
            "contracts/mens/attempt-ledger/harness/{size}.v1.json"
        ));
        let text = fs::read_to_string(&path).unwrap_or_else(|e| panic!("{path:?}: {e}"));
        let v: Value = serde_json::from_str(&text).unwrap();
        validator
            .validate(&v)
            .unwrap_or_else(|e| panic!("harness {size} violates the schema: {e}"));
        cell(size); // chain verified by load_cell
        assert!(
            !text.contains(&home) && !text.contains(&linux),
            "{size}: machine path"
        );
        assert!(
            !text.contains(":\\") && !text.contains(":/"),
            "{size}: drive path"
        );
    }
}

#[test]
fn only_the_harness_spoke_has_ledger_files() {
    let dir = root().join("contracts/mens/attempt-ledger");
    let spokes: BTreeSet<String> = fs::read_dir(&dir)
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    assert_eq!(spokes, BTreeSet::from(["harness".to_string()]));
    // Untracked `.lock` sidecars appear once anything has appended to a cell.
    let files: BTreeSet<String> = fs::read_dir(dir.join("harness"))
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .filter(|n| !n.ends_with(".lock"))
        .collect();
    let want: BTreeSet<String> = CELLS
        .iter()
        .map(|(s, _, _)| format!("{s}.v1.json"))
        .collect();
    assert_eq!(files, want);
    for spoke in ["rust", "vox-lang"] {
        for (size, _, _) in CELLS {
            let c = load_cell(&root(), spoke, size).expect("empty cell");
            assert!(c.entries.is_empty(), "{spoke} {size}");
            assert_eq!(cell_summary(&c).counted, 0);
        }
    }
}
