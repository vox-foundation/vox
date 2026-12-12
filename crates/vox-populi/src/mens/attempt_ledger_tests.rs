use super::*;
use serde_json::json;
use std::path::{Path, PathBuf};

fn real_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .ancestors()
        .nth(2)
        .unwrap()
        .to_path_buf()
}

/// A tempdir workspace with the real spoke profiles and frozen-baseline index, so
/// `ledger_path` validates against real names while ledgers are written in the tempdir.
pub(crate) fn workspace() -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    for rel in [
        "mens/config/domain-profiles.yaml",
        frozen_baselines::INDEX_REL,
    ] {
        let to = dir.path().join(rel);
        std::fs::create_dir_all(to.parent().unwrap()).unwrap();
        std::fs::copy(real_root().join(rel), to).unwrap();
    }
    dir
}

pub(crate) fn entry(kind: Kind) -> Entry {
    Entry {
        seq: 0,
        prev_blake3: String::new(),
        kind,
        run_id: Some("run-1".into()),
        adapter_sha256: None,
        receipt: None,
        manifest: None,
        preflight: None,
        diagnosis: None,
        observations: vec![],
        target_seq: None,
    }
}

fn trained_pass() -> Entry {
    let mut e = entry(Kind::Trained);
    e.receipt = Some(ReceiptRef {
        file: "contracts/reports/mens/receipt.json".into(),
        blake3: "ab".into(),
        verdict: "pass".into(),
    });
    e
}

fn path_of(ws: &tempfile::TempDir) -> PathBuf {
    ws.path()
        .join("contracts/mens/attempt-ledger/harness/2B.v1.json")
}

#[test]
fn one_attempt_round_trips_and_chains() {
    let ws = workspace();
    let first = append(ws.path(), "harness", "2B", trained_pass()).unwrap();
    assert_eq!((first.seq, first.prev_blake3.as_str()), (1, GENESIS));
    assert!(path_of(&ws).is_file());
    let cell = load_cell(ws.path(), "harness", "2B").unwrap();
    assert_eq!(cell.entries, vec![first.clone()]);

    let second = append(ws.path(), "harness", "2B", entry(Kind::Capped)).unwrap();
    assert_eq!(second.seq, 2);
    assert_eq!(second.prev_blake3, entry_blake3(&first));
    assert_eq!(
        load_cell(ws.path(), "harness", "2B").unwrap().entries.len(),
        2
    );
}

/// WR-01: concurrent records must all land, in a valid chain, with no temp file left over.
#[test]
fn concurrent_appends_are_all_kept_and_leave_a_valid_chain() {
    let ws = workspace();
    let n = 16;
    let barrier = std::sync::Barrier::new(n);
    std::thread::scope(|s| {
        for _ in 0..n {
            s.spawn(|| {
                barrier.wait();
                append(ws.path(), "harness", "2B", entry(Kind::Capped)).expect("append succeeds");
            });
        }
    });
    let cell = load_cell(ws.path(), "harness", "2B").unwrap();
    assert_eq!(cell.entries.len(), n, "no recorded attempt may be lost");
    let seqs: Vec<u32> = cell.entries.iter().map(|e| e.seq).collect();
    assert_eq!(seqs, (1..=n as u32).collect::<Vec<_>>());
    let dir = path_of(&ws).parent().unwrap().to_path_buf();
    let leftovers: Vec<String> = std::fs::read_dir(dir)
        .unwrap()
        .map(|f| f.unwrap().file_name().to_string_lossy().into_owned())
        .filter(|n| n.ends_with(".tmp"))
        .collect();
    assert!(leftovers.is_empty(), "{leftovers:?}");
}

fn full_cell() -> CellLedger {
    let mut diag = entry(Kind::Trained);
    diag.diagnosis = Some(Diagnosis {
        class: DiagnosisClass::Hyperparameters,
        cause_fields: vec!["lora_alpha".into()],
        summary: "alpha too low".into(),
        evidence: vec![Evidence {
            field: "steps".into(),
            status: EvidenceStatus::Unverified,
            text: "run dir not recovered".into(),
        }],
    });
    diag.manifest = Some(ManifestSnapshot {
        lora_alpha: Some(8.0),
        seed: Some(7),
        ..Default::default()
    });
    diag.preflight = Some(PreflightSnapshot {
        capped: false,
        run_status: "trained".into(),
        complete: true,
        clean: true,
        flags: vec!["x".into()],
        details: json!({"anything": [1]}),
    });
    diag.observations = vec![Evidence {
        field: "seq_len".into(),
        status: EvidenceStatus::Confounded,
        text: "t".into(),
    }];
    diag.receipt = trained_pass().receipt;
    let mut entries: Vec<Entry> = [
        Kind::Trained,
        Kind::Regate,
        Kind::Capped,
        Kind::Incomplete,
        Kind::DiagnosisUpdate,
    ]
    .into_iter()
    .map(entry)
    .collect();
    entries.push(diag);
    for (i, e) in entries.iter_mut().enumerate() {
        e.seq = i as u32 + 1;
        e.prev_blake3 = GENESIS.into();
    }
    CellLedger {
        schema: LEDGER_SCHEMA.into(),
        spoke: "harness".into(),
        size: "2B".into(),
        entries,
    }
}

#[test]
fn ledger_validates_against_schema_file() {
    let schema: Value =
        serde_json::from_str(&std::fs::read_to_string(real_root().join(SCHEMA_REL)).unwrap())
            .unwrap();
    let v = jsonschema::Validator::new(&schema).unwrap();
    let good = serde_json::to_value(full_cell()).unwrap();
    v.validate(&good).expect("full ledger validates");

    let mut extra = good.clone();
    extra["entries"][0]["surprise"] = json!(1);
    assert!(v.validate(&extra).is_err(), "unknown entry key is rejected");
    let mut kind = good.clone();
    kind["entries"][0]["kind"] = json!("mystery");
    assert!(v.validate(&kind).is_err(), "unknown kind is rejected");
    let mut abs = good;
    abs["entries"][5]["receipt"]["file"] = json!("/abs/receipt.json");
    assert!(
        v.validate(&abs).is_err(),
        "absolute receipt path is rejected"
    );
}

#[test]
fn editing_an_earlier_entry_breaks_load_and_append() {
    let ws = workspace();
    for _ in 0..2 {
        append(ws.path(), "harness", "2B", entry(Kind::Capped)).unwrap();
    }
    let p = path_of(&ws);
    let tampered = std::fs::read_to_string(&p)
        .unwrap()
        .replacen("run-1", "run-X", 1);
    std::fs::write(&p, &tampered).unwrap();
    let err = load_cell(ws.path(), "harness", "2B").unwrap_err();
    assert!(err.contains("seq 2"), "{err}");
    assert!(append(ws.path(), "harness", "2B", entry(Kind::Capped)).is_err());
    assert_eq!(std::fs::read_to_string(&p).unwrap(), tampered);
}

#[test]
fn unreadable_ledger_is_never_overwritten_and_missing_is_empty() {
    let ws = workspace();
    assert!(
        load_cell(ws.path(), "harness", "2B")
            .unwrap()
            .entries
            .is_empty()
    );
    let p = path_of(&ws);
    std::fs::create_dir_all(p.parent().unwrap()).unwrap();
    std::fs::write(&p, "{\"schema\": \"vox_mens_att").unwrap();
    let before = std::fs::read(&p).unwrap();
    assert!(matches!(
        append(ws.path(), "harness", "2B", entry(Kind::Capped)),
        Err(AppendError::Failed(_))
    ));
    assert_eq!(std::fs::read(&p).unwrap(), before);
}

#[test]
fn ledger_path_is_an_allow_list() {
    let ws = workspace();
    let r = ws.path();
    assert!(
        ledger_path(r, "harness", "0.8B")
            .unwrap()
            .ends_with("harness/0.8B.v1.json")
    );
    assert!(ledger_path(r, "rust", "27B").is_ok());
    for (spoke, size) in [
        ("vox_lang", "2B"),
        ("tool-selection", "2B"),
        ("harness", "3B"),
        ("../harness", "2B"),
        ("harness", "../2B"),
        ("harness/x", "2B"),
        ("harness", "2B\\x"),
        ("", "2B"),
        ("harness", ""),
        ("harness", ".."),
    ] {
        let err = ledger_path(r, spoke, size).unwrap_err();
        let named = err.contains(&format!("{spoke:?}")) || err.contains(&format!("{size:?}"));
        assert!(named, "{err}");
    }
}

#[test]
fn manifest_field_exposes_comparable_values_only() {
    let m = ManifestSnapshot {
        lora_alpha: Some(16.0),
        seed: Some(3),
        ..Default::default()
    };
    assert_eq!(m.field("lora_alpha"), Some(json!(16.0)));
    assert_eq!(m.field("seed"), None);
    assert_eq!(m.field("steps"), None);
}
