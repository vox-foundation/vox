use super::*;
use crate::mens::attempt_ledger::tests::{entry, workspace};
use crate::mens::attempt_ledger::{
    Diagnosis, DiagnosisClass, Entry, Kind, MAX_COUNTED_ATTEMPTS, PreflightSnapshot, ReceiptRef,
    append, ledger_path,
};
use crate::mens::gate_policy::tests::{ADAPTER_4B, HARNESS_V2, write_relative_receipt};
use std::path::PathBuf;

fn real() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .ancestors()
        .nth(2)
        .unwrap()
        .to_path_buf()
}

fn row<'a>(sc: &'a CellScorecard, spoke: &str, size: &str) -> &'a CellRow {
    sc.rows
        .iter()
        .find(|r| r.spoke == spoke && r.size == size)
        .unwrap_or_else(|| panic!("no row {spoke}/{size}"))
}

/// Stage a harness run directory inside the ledger workspace and return the receipt reference
/// the ledger would store for it (path, real digest, the given stored verdict).
fn stage(ws: &tempfile::TempDir, name: &str, receipt_verdict: &str, stored: &str) -> ReceiptRef {
    let rel_dir = format!("receipts/{name}");
    let dir = ws.path().join(&rel_dir);
    std::fs::create_dir_all(&dir).unwrap();
    for f in std::fs::read_dir(real().join(ADAPTER_4B)).unwrap() {
        let n = f.unwrap().file_name().to_string_lossy().to_string();
        if n.starts_with("suite_report.") || n == "adapter_card.json" {
            std::fs::copy(real().join(ADAPTER_4B).join(&n), dir.join(&n)).unwrap();
        }
    }
    write_relative_receipt(&dir, &real(), "harness", HARNESS_V2, receipt_verdict);
    let file = format!("{rel_dir}/gate_receipt.harness.json");
    ReceiptRef {
        blake3: file_blake3(&ws.path().join(&file)).unwrap(),
        file,
        verdict: stored.into(),
    }
}

fn with_receipt(kind: Kind, receipt: Option<ReceiptRef>) -> Entry {
    let mut e = entry(kind);
    e.receipt = receipt;
    e
}

fn card(ws: &tempfile::TempDir) -> CellScorecard {
    cell_scorecard_with(ws.path(), &real()).unwrap()
}

#[test]
fn the_real_workspace_has_fifteen_rows_in_a_fixed_order() {
    let sc = cell_scorecard(&real()).unwrap();
    assert_eq!(sc.schema, "vox_mens_cell_scorecard_v1");
    assert_eq!(sc.spokes, ["harness", "rust", "vox-lang"]);
    assert_eq!(sc.sizes, ["0.8B", "2B", "4B", "9B", "27B"]);
    assert_eq!(sc.rows.len(), 15);
    let order: Vec<(&str, &str)> = sc
        .rows
        .iter()
        .map(|r| (r.spoke.as_str(), r.size.as_str()))
        .collect();
    let expected: Vec<(&str, &str)> = sc
        .spokes
        .iter()
        .flat_map(|p| sc.sizes.iter().map(move |z| (p.as_str(), z.as_str())))
        .collect();
    assert_eq!(order, expected);
}

#[test]
fn the_real_harness_cells_follow_the_receipts() {
    let sc = cell_scorecard(&real()).unwrap();
    for size in ["0.8B", "2B", "4B", "9B"] {
        assert_eq!(row(&sc, "harness", size).verdict, "passed", "{size}");
    }
    let r27 = row(&sc, "harness", "27B");
    assert_eq!(r27.verdict, "failed");
    assert_eq!(r27.gate_flag.as_ref().unwrap().state, "failed");
    let d = r27.diagnosis.as_ref().unwrap();
    assert_eq!(d.class, "hyperparameters");
    assert!(d.cause_fields.iter().any(|f| f == "steps"), "{d:?}");

    let a = |size: &str| row(&sc, "harness", size).attempts.clone().unwrap();
    assert_eq!(
        a("2B"),
        Attempts {
            counted: 1,
            cap: MAX_COUNTED_ATTEMPTS,
            logged: 0
        }
    );
    for size in ["0.8B", "4B", "9B", "27B"] {
        let r = row(&sc, "harness", size);
        let at = r.attempts.clone().unwrap();
        assert_eq!((at.counted, at.logged), (0, 1), "{size}");
        assert_eq!(r.latest_kind.as_deref(), Some("capped"), "{size}");
    }
    for r in sc.rows.iter().filter(|r| r.spoke == "harness") {
        assert!(!r.ended && !r.exhausted, "{}", r.size);
    }
}

#[test]
fn cells_without_a_ledger_are_not_trained() {
    let sc = cell_scorecard(&real()).unwrap();
    let others: Vec<&CellRow> = sc.rows.iter().filter(|r| r.spoke != "harness").collect();
    assert_eq!(others.len(), 10);
    for r in others {
        assert_eq!(r.verdict, "not_trained", "{}/{}", r.spoke, r.size);
        assert_eq!(r.attempts.as_ref().unwrap().counted, 0);
        assert!(r.gate_flag.is_none() && r.diagnosis.is_none());
    }
}

#[test]
fn entries_without_a_receipt_are_no_receipt_never_green() {
    let ws = workspace();
    append(ws.path(), "harness", "2B", with_receipt(Kind::Capped, None)).unwrap();
    let sc = card(&ws);
    let r = row(&sc, "harness", "2B");
    assert_eq!(r.verdict, "no_receipt");
    assert!(r.reason.is_some());
    assert_eq!(r.latest_kind.as_deref(), Some("capped"));
    assert!(r.gate_flag.is_none());
}

#[test]
fn the_stored_verdict_never_decides() {
    let ws = workspace();
    // Stored "pass", receipt says fail.
    let fail = stage(&ws, "a", "fail", "pass");
    append(
        ws.path(),
        "harness",
        "0.8B",
        with_receipt(Kind::Capped, Some(fail)),
    )
    .unwrap();
    // Stored "pass", a bound input changed since the receipt was written.
    let stale = stage(&ws, "b", "pass", "pass");
    let report = ws.path().join("receipts/b/suite_report.condense.json");
    let mut text = std::fs::read_to_string(&report).unwrap();
    text.push('\n');
    std::fs::write(&report, text).unwrap();
    append(
        ws.path(),
        "harness",
        "2B",
        with_receipt(Kind::Capped, Some(stale)),
    )
    .unwrap();
    // Stored "pass", the receipt is gone.
    let gone = stage(&ws, "c", "pass", "pass");
    std::fs::remove_dir_all(ws.path().join("receipts/c")).unwrap();
    append(
        ws.path(),
        "harness",
        "4B",
        with_receipt(Kind::Capped, Some(gone)),
    )
    .unwrap();

    let sc = card(&ws);
    assert_eq!(row(&sc, "harness", "0.8B").verdict, "failed");
    assert_eq!(row(&sc, "harness", "2B").verdict, "needs_re_gate");
    let g = row(&sc, "harness", "4B");
    assert_eq!(g.verdict, "unknown");
    assert!(g.reason.is_some() && g.gate_flag.is_none());
    for r in &sc.rows {
        assert_ne!(r.verdict, "passed", "{}/{}", r.spoke, r.size);
    }
}

#[test]
fn a_changed_receipt_file_is_unknown() {
    let ws = workspace();
    let rec = stage(&ws, "a", "pass", "pass");
    let file = ws.path().join(&rec.file);
    append(
        ws.path(),
        "harness",
        "2B",
        with_receipt(Kind::Capped, Some(rec)),
    )
    .unwrap();
    assert_eq!(
        card(&ws).rows[1].verdict,
        "passed",
        "untouched receipt passes"
    );
    let mut text = std::fs::read_to_string(&file).unwrap();
    text.push('\n');
    std::fs::write(&file, text).unwrap();
    // The gate alone would still read the edited file as a pass.
    let dir = file.parent().unwrap();
    assert_eq!(gate_flag(dir, Some(&real())).state, "passed");
    let sc = card(&ws);
    let r = row(&sc, "harness", "2B");
    assert_eq!(r.verdict, "unknown");
    assert_eq!(
        r.reason.as_deref(),
        Some("receipt changed since it was recorded")
    );
}

#[test]
fn receipt_paths_that_escape_the_workspace_are_unknown() {
    let ws = workspace();
    for (size, file) in [
        ("0.8B", "/etc/hosts"),
        ("2B", "../outside/gate_receipt.harness.json"),
    ] {
        let rec = ReceiptRef {
            file: file.into(),
            blake3: "00".into(),
            verdict: "pass".into(),
        };
        // `append` refuses these paths, so write the cell file directly with a valid chain.
        let mut c = crate::mens::attempt_ledger::CellLedger {
            schema: crate::mens::attempt_ledger::LEDGER_SCHEMA.into(),
            spoke: "harness".into(),
            size: size.into(),
            entries: vec![],
        };
        let mut e = with_receipt(Kind::Capped, Some(rec));
        e.seq = 1;
        e.prev_blake3 = crate::mens::attempt_ledger::GENESIS.into();
        c.entries.push(e);
        let path = ledger_path(ws.path(), "harness", size).unwrap();
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, serde_json::to_string(&c).unwrap()).unwrap();
    }
    let sc = card(&ws);
    for size in ["0.8B", "2B"] {
        let r = row(&sc, "harness", size);
        assert_eq!(r.verdict, "unknown", "{size}");
        assert!(r.gate_flag.is_none());
    }
}

#[test]
fn a_broken_ledger_only_breaks_its_own_cell() {
    let ws = workspace();
    append(ws.path(), "harness", "0.8B", entry(Kind::Capped)).unwrap();
    let chain = ledger_path(ws.path(), "harness", "0.8B").unwrap();
    let text = std::fs::read_to_string(&chain).unwrap();
    assert_eq!(text.matches("genesis").count(), 1);
    std::fs::write(&chain, text.replace("genesis", "genesiz")).unwrap();
    let json = ledger_path(ws.path(), "harness", "2B").unwrap();
    std::fs::create_dir_all(json.parent().unwrap()).unwrap();
    std::fs::write(&json, "{not json").unwrap();

    let sc = card(&ws);
    assert_eq!(sc.rows.len(), 15);
    for size in ["0.8B", "2B"] {
        let r = row(&sc, "harness", size);
        assert_eq!(r.verdict, "unknown", "{size}");
        assert!(r.attempts.is_none() && r.reason.is_some(), "{size}");
        assert!(
            !r.reason
                .as_deref()
                .unwrap()
                .contains(&ws.path().display().to_string())
        );
    }
    let broken = |r: &&CellRow| r.spoke == "harness" && ["0.8B", "2B"].contains(&r.size.as_str());
    for r in sc.rows.iter().filter(|r| !broken(r)) {
        assert_eq!(r.verdict, "not_trained", "{}/{}", r.spoke, r.size);
    }
}

#[test]
fn ended_and_exhausted_are_reported() {
    let ws = workspace();
    for i in 0..3 {
        let rec = stage(&ws, &format!("x{i}"), "pass", "pass");
        append(
            ws.path(),
            "harness",
            "2B",
            with_receipt(Kind::Trained, Some(rec)),
        )
        .unwrap();
    }
    let rec = stage(&ws, "y", "pass", "pass");
    let mut e = with_receipt(Kind::Trained, Some(rec));
    e.preflight = Some(PreflightSnapshot {
        capped: false,
        run_status: "trained".into(),
        complete: true,
        clean: true,
        flags: vec![],
        details: serde_json::json!({}),
    });
    e.diagnosis = Some(Diagnosis {
        class: DiagnosisClass::CapacityLimit,
        cause_fields: vec![],
        summary: "the model cannot hold the task".into(),
        evidence: vec![],
    });
    append(ws.path(), "harness", "4B", e).unwrap();

    let sc = card(&ws);
    let ex = row(&sc, "harness", "2B");
    assert!(ex.exhausted && !ex.ended);
    assert_eq!(ex.verdict, "passed");
    let en = row(&sc, "harness", "4B");
    assert!(en.ended && !en.exhausted);
    assert_eq!(en.verdict, "passed");
    assert_eq!(en.diagnosis.as_ref().unwrap().class, "capacity_limit");
}

#[test]
fn attempts_cap_comes_from_the_ledger_constant() {
    let sc = cell_scorecard(&real()).unwrap();
    for r in &sc.rows {
        assert_eq!(r.attempts.as_ref().unwrap().cap, MAX_COUNTED_ATTEMPTS);
    }
}

#[test]
fn unreadable_grid_inputs_are_an_error_not_an_empty_grid() {
    let empty = tempfile::tempdir().unwrap();
    let e = cell_scorecard_with(empty.path(), empty.path()).unwrap_err();
    assert!(e.contains("domain-profiles.yaml"), "{e}");
    let ws = workspace();
    std::fs::remove_file(ws.path().join("contracts/mens/frozen-baselines.v1.json")).unwrap();
    let e = cell_scorecard_with(ws.path(), ws.path()).unwrap_err();
    assert!(e.contains("frozen-baselines.v1.json"), "{e}");
}

#[test]
fn the_json_shape_is_the_contract() {
    let v = serde_json::to_value(cell_scorecard(&real()).unwrap()).unwrap();
    let keys = |v: &serde_json::Value| {
        let mut k: Vec<String> = v.as_object().unwrap().keys().cloned().collect();
        k.sort();
        k
    };
    assert_eq!(keys(&v), ["rows", "schema", "sizes", "spokes"]);
    let row = &v["rows"][14]; // vox-lang 27B: not trained, every optional an explicit null
    assert_eq!(
        keys(row),
        [
            "attempts",
            "diagnosis",
            "ended",
            "exhausted",
            "gate_flag",
            "latest_kind",
            "reason",
            "size",
            "spoke",
            "verdict"
        ]
    );
    for k in ["reason", "diagnosis", "latest_kind", "gate_flag"] {
        assert!(row[k].is_null(), "{k}");
    }
    assert_eq!(row["attempts"]["cap"], MAX_COUNTED_ATTEMPTS);
}
