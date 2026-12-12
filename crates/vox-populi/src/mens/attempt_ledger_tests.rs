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

fn complete_preflight() -> PreflightSnapshot {
    PreflightSnapshot {
        capped: false,
        run_status: "trained".into(),
        complete: true,
        clean: true,
        flags: vec![],
        details: json!({}),
    }
}

pub(crate) fn trained_pass() -> Entry {
    let mut e = entry(Kind::Trained);
    e.receipt = Some(ReceiptRef {
        file: "contracts/reports/mens/receipt.json".into(),
        blake3: "ab".into(),
        verdict: "pass".into(),
    });
    e.preflight = Some(complete_preflight());
    e
}

/// Write a ledger file directly with a valid chain, bypassing the append rules.
pub(crate) fn write_chained(ws: &tempfile::TempDir, entries: Vec<Entry>) {
    let mut prev = GENESIS.to_string();
    let mut out = Vec::new();
    for (i, mut e) in entries.into_iter().enumerate() {
        e.seq = i as u32 + 1;
        e.prev_blake3 = prev;
        prev = entry_blake3(&e);
        out.push(e);
    }
    let cell = CellLedger {
        schema: LEDGER_SCHEMA.into(),
        spoke: "harness".into(),
        size: "2B".into(),
        entries: out,
    };
    let p = path_of(ws);
    std::fs::create_dir_all(p.parent().unwrap()).unwrap();
    std::fs::write(p, serde_json::to_string_pretty(&cell).unwrap()).unwrap();
}

/// WR-08: a hand-edited ledger with a valid chain but broken counted-attempt rules is unreadable.
#[test]
fn a_chained_ledger_that_breaks_the_counted_attempt_rules_does_not_load() {
    let ws = workspace();
    let load = |ws: &tempfile::TempDir| load_cell(ws.path(), "harness", "2B");
    write_chained(&ws, vec![trained_pass(), trained_pass(), trained_pass()]);
    assert_eq!(load(&ws).unwrap().entries.len(), 3, "three counted is fine");

    write_chained(&ws, (0..4).map(|_| trained_pass()).collect());
    let err = load(&ws).unwrap_err();
    assert!(err.contains("entry 4") && err.contains("cap of 3"), "{err}");

    let mut ends = trained_pass();
    ends.diagnosis = Some(Diagnosis {
        class: DiagnosisClass::CapacityLimit,
        cause_fields: vec![],
        summary: "too small".into(),
        evidence: vec![],
    });
    write_chained(&ws, vec![ends.clone(), entry(Kind::Capped), trained_pass()]);
    let err = load(&ws).unwrap_err();
    assert!(
        err.contains("entry 3") && err.contains("capacity-limit"),
        "{err}"
    );
    write_chained(&ws, vec![ends, entry(Kind::Capped), entry(Kind::Regate)]);
    assert!(
        load(&ws).is_ok(),
        "log entries after a capacity limit are fine"
    );

    let mut no_pre = trained_pass();
    no_pre.preflight = None;
    write_chained(&ws, vec![no_pre]);
    assert!(load(&ws).unwrap_err().contains("complete preflight"));
    let mut open = trained_pass();
    open.preflight.as_mut().unwrap().complete = false;
    write_chained(&ws, vec![open]);
    assert!(load(&ws).unwrap_err().contains("complete preflight"));
    let mut no_receipt = trained_pass();
    no_receipt.receipt = None;
    write_chained(&ws, vec![entry(Kind::Capped), no_receipt]);
    let err = load(&ws).unwrap_err();
    assert!(
        err.contains("entry 2") && err.contains("without a receipt"),
        "{err}"
    );
    // append refuses to extend an unreadable ledger and leaves it as it is.
    let before = std::fs::read(path_of(&ws)).unwrap();
    assert!(append(ws.path(), "harness", "2B", entry(Kind::Capped)).is_err());
    assert_eq!(std::fs::read(path_of(&ws)).unwrap(), before);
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

/// WR-03: the entry hash must not depend on the key order of `preflight.details`, which follows
/// the file (and `serde_json`'s `preserve_order` feature) rather than the entry's content.
#[test]
fn entry_hash_ignores_the_key_order_of_details() {
    let with = |details: &str| {
        let mut e = entry(Kind::Capped);
        e.preflight = Some(PreflightSnapshot {
            capped: true,
            run_status: "capped".into(),
            complete: false,
            clean: false,
            flags: vec![],
            details: serde_json::from_str(details).unwrap(),
        });
        e
    };
    let a = with(
        r#"{"truncation":{"state":"unknown","reason":"r"},"skips":null,"scale":{"b":2,"a":[{"y":1,"x":0}]}}"#,
    );
    let b = with(
        r#"{"scale":{"a":[{"x":0,"y":1}],"b":2},"skips":null,"truncation":{"reason":"r","state":"unknown"}}"#,
    );
    assert_eq!(entry_blake3(&a), entry_blake3(&b));
    let mut changed = b.clone();
    changed.run_id = Some("run-2".into());
    assert_ne!(
        entry_blake3(&a),
        entry_blake3(&changed),
        "content still counts"
    );
}

/// WR-03: the five tracked harness ledgers load and verify, and their first (seeded) entries keep
/// these canonical digests. The files store `details` in insertion order, so the digest is the
/// key-sorted one a build without `preserve_order` computes; no tracked file records any of them
/// yet (every `prev_blake3` is `genesis`), and a future append chains onto exactly these values.
#[test]
fn the_seeded_ledgers_verify_and_keep_their_canonical_digests() {
    let pinned = [
        (
            "0.8B",
            "e2cae3e9af8b0cb94e7dbc9d22ac788b969ba75bb0a588ae0ffbf020632f4645",
        ),
        (
            "2B",
            "e6ce7c23dc70d7976f4607f581e7008372c576eda7baad7cbc6bfa874984f0f3",
        ),
        (
            "4B",
            "4d9824b854c4efd7861cb1c5c82f197fe70b8d5a39c53754333a9261f89a5e1e",
        ),
        (
            "9B",
            "f3c04c8bbc81d0e7584f73dbc920713eb5362477863bf63f092f9bfe4fbc7275",
        ),
        (
            "27B",
            "e4e388f0622804a41618fb95639d01cd5115217a00a2902acecbebd15a2de55d",
        ),
    ];
    let got: Vec<(&str, String)> = pinned
        .iter()
        .map(|(size, _)| {
            let cell = load_cell(&real_root(), "harness", size).unwrap();
            verify_chain(&cell).unwrap();
            (*size, entry_blake3(&cell.entries[0]))
        })
        .collect();
    let want: Vec<(&str, String)> = pinned.iter().map(|(s, d)| (*s, d.to_string())).collect();
    assert_eq!(got, want);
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
