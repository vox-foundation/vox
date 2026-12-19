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

/// The adapter every staged receipt directory names (they all copy the real 4B card).
fn card_hash() -> String {
    let text = std::fs::read_to_string(real().join(ADAPTER_4B).join("adapter_card.json")).unwrap();
    let card: serde_json::Value = serde_json::from_str(&text).unwrap();
    card["adapter_sha256"].as_str().unwrap().to_string()
}

fn with_receipt(kind: Kind, receipt: Option<ReceiptRef>) -> Entry {
    let mut e = entry(kind);
    if receipt.is_some() {
        e.adapter_sha256 = Some(card_hash());
    }
    e.receipt = receipt;
    // A counted attempt only exists with a finished run's preflight.
    if kind == Kind::Trained {
        e.preflight = Some(PreflightSnapshot {
            capped: false,
            run_status: "trained".into(),
            complete: true,
            clean: true,
            flags: vec![],
            details: serde_json::json!({}),
        });
    }
    e
}

fn card(ws: &tempfile::TempDir) -> CellScorecard {
    cell_scorecard_with(ws.path(), &real()).unwrap()
}

#[test]
fn the_real_workspace_has_fifteen_rows_in_a_fixed_order() {
    let sc = cell_scorecard(&real()).unwrap();
    assert_eq!(sc.schema, "vox_mens_cell_scorecard_v1");
    assert_eq!(
        sc.spokes,
        [
            "harness",
            "oratio",
            "rust",
            "ui-interop",
            "vox-arch",
            "vox-lang"
        ]
    );
    assert_eq!(sc.sizes, ["0.8B", "2B", "4B", "9B", "27B"]);
    // One row per (spoke, size); the count follows the gated-spoke contract, not a literal.
    assert_eq!(sc.rows.len(), sc.spokes.len() * sc.sizes.len());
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
    // The gate state is the recomputed one, but a pass from a capped run is provisional: only the
    // counted 2B run is a plain pass.
    for size in ["0.8B", "4B", "9B"] {
        let r = row(&sc, "harness", size);
        assert_eq!(r.provisional.as_deref(), Some("capped"), "{size}");
        assert_eq!(r.latest_kind.as_deref(), Some("capped"), "{size}");
    }
    assert_eq!(row(&sc, "harness", "2B").provisional, None);
    let r27 = row(&sc, "harness", "27B");
    assert_eq!(r27.provisional, None, "a fail is never qualified");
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
    assert_eq!(others.len(), (sc.spokes.len() - 1) * sc.sizes.len());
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
        ("0.8B", concat!("/", "etc/hosts")),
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
    assert_eq!(sc.rows.len(), sc.spokes.len() * sc.sizes.len());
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

/// WR-08: a chained ledger that breaks the counted-attempt rules reads unknown, not exhausted-green.
#[test]
fn a_ledger_with_a_fourth_counted_attempt_is_unknown() {
    let ws = workspace();
    crate::mens::attempt_ledger::tests::write_chained(
        &ws,
        (0..4)
            .map(|i| {
                let mut e = crate::mens::attempt_ledger::tests::trained_pass();
                e.adapter_sha256 = Some(format!("{i:064x}"));
                e
            })
            .collect(),
    );
    let sc = card(&ws);
    let r = row(&sc, "harness", "2B");
    assert_eq!(r.verdict, "unknown");
    assert!(r.reason.as_deref().unwrap().contains("cap of 3"));
    assert!(r.attempts.is_none() && r.gate_flag.is_none());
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
    assert_eq!(ex.provisional, None, "a pass on the last attempt is a pass");
    let en = row(&sc, "harness", "4B");
    assert!(en.ended && !en.exhausted);
    assert_eq!(en.verdict, "passed");
    assert_eq!(en.provisional.as_deref(), Some("ended"));
    assert_eq!(en.diagnosis.as_ref().unwrap().class, "capacity_limit");
}

#[test]
fn a_pass_is_plain_only_when_a_counted_run_produced_the_adapter() {
    let ws = workspace();
    let entries = |size: &str, es: Vec<Entry>| {
        for e in es {
            append(ws.path(), "harness", size, e).unwrap();
        }
    };
    let rec = |name: &str| stage(&ws, name, "pass", "pass");
    let mk = |kind, name: &str| with_receipt(kind, Some(rec(name)));
    entries("0.8B", vec![mk(Kind::Capped, "c1")]);
    entries("2B", vec![mk(Kind::Incomplete, "i1")]);
    // A re-gate inherits the run that first recorded the adapter.
    entries("4B", vec![mk(Kind::Capped, "c2"), mk(Kind::Regate, "c2b")]);
    entries("9B", vec![mk(Kind::Trained, "t1"), mk(Kind::Regate, "t1b")]);
    entries("27B", vec![mk(Kind::Regate, "r1")]);
    let sc = card(&ws);
    let p = |size: &str| row(&sc, "harness", size).provisional.clone();
    assert_eq!(p("0.8B").as_deref(), Some("capped"));
    assert_eq!(p("2B").as_deref(), Some("incomplete"));
    assert_eq!(p("4B").as_deref(), Some("capped"));
    assert_eq!(p("9B"), None);
    assert_eq!(p("27B").as_deref(), Some("regate"));
    for size in ["0.8B", "2B", "4B", "9B", "27B"] {
        assert_eq!(row(&sc, "harness", size).verdict, "passed", "{size}");
    }
}

/// WR-07: a receipt only speaks for the cell whose spoke judged it and whose adapter it names.
#[test]
fn a_receipt_of_another_spoke_or_adapter_is_unknown() {
    let ws = workspace();
    // A harness-judged receipt filed under the rust cell.
    let rec = stage(&ws, "a", "pass", "pass");
    append(
        ws.path(),
        "rust",
        "2B",
        with_receipt(Kind::Capped, Some(rec)),
    )
    .unwrap();
    // The right spoke, but the entry recorded a different adapter.
    let rec = stage(&ws, "b", "pass", "pass");
    let mut other = with_receipt(Kind::Capped, Some(rec));
    other.adapter_sha256 = Some("0".repeat(64));
    append(ws.path(), "harness", "4B", other).unwrap();
    // The right spoke, but the entry recorded no adapter at all.
    let rec = stage(&ws, "c", "pass", "pass");
    let mut none = with_receipt(Kind::Capped, Some(rec));
    none.adapter_sha256 = None;
    append(ws.path(), "harness", "9B", none).unwrap();
    // Control: a matching receipt still reads its gate state.
    let rec = stage(&ws, "d", "pass", "pass");
    append(
        ws.path(),
        "harness",
        "27B",
        with_receipt(Kind::Capped, Some(rec)),
    )
    .unwrap();

    let sc = card(&ws);
    let wrong_spoke = row(&sc, "rust", "2B");
    assert_eq!(wrong_spoke.verdict, "unknown");
    assert!(
        wrong_spoke
            .reason
            .as_deref()
            .unwrap()
            .contains("not for rust")
    );
    for size in ["4B", "9B"] {
        let r = row(&sc, "harness", size);
        assert_eq!(r.verdict, "unknown", "{size}");
        assert!(r.reason.as_deref().unwrap().contains("adapter"), "{size}");
        assert!(r.gate_flag.is_none() && r.provisional.is_none(), "{size}");
    }
    assert_eq!(row(&sc, "harness", "27B").verdict, "passed");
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
            "provisional",
            "reason",
            "size",
            "spoke",
            "verdict"
        ]
    );
    for k in [
        "reason",
        "diagnosis",
        "latest_kind",
        "gate_flag",
        "provisional",
    ] {
        assert!(row[k].is_null(), "{k}");
    }
    assert_eq!(row["attempts"]["cap"], MAX_COUNTED_ATTEMPTS);
}
