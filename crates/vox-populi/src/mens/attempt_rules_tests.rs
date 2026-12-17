use super::*;
use crate::mens::attempt_ledger::tests::{entry, workspace};
use crate::mens::attempt_ledger::{
    AppendError, Evidence, EvidenceStatus, LEDGER_SCHEMA, PreflightSnapshot, append,
};
use serde_json::json;

fn receipt(verdict: &str) -> Option<ReceiptRef> {
    Some(ReceiptRef {
        file: "contracts/reports/mens/receipt.json".into(),
        blake3: "ab".into(),
        verdict: verdict.into(),
    })
}

fn preflight(complete: bool, clean: bool) -> Option<PreflightSnapshot> {
    Some(PreflightSnapshot {
        capped: !complete,
        run_status: "trained".into(),
        complete,
        clean,
        flags: vec![],
        details: json!({}),
    })
}

fn manifest(alpha: Option<f64>) -> Option<ManifestSnapshot> {
    Some(ManifestSnapshot {
        lora_alpha: alpha,
        lr: Some(1e-4),
        seed: Some(1),
        ..Default::default()
    })
}

/// A complete, clean trained attempt with a receipt of the given verdict.
fn trained(verdict: &str) -> Entry {
    let mut e = entry(Kind::Trained);
    e.receipt = receipt(verdict);
    e.preflight = preflight(true, true);
    e.manifest = manifest(Some(16.0));
    e
}

fn diag(class: DiagnosisClass, fields: &[&str], summary: &str) -> Diagnosis {
    Diagnosis {
        class,
        cause_fields: fields.iter().map(|s| s.to_string()).collect(),
        summary: summary.into(),
        evidence: vec![],
    }
}

fn cell(entries: Vec<Entry>) -> CellLedger {
    let entries = entries
        .into_iter()
        .enumerate()
        .map(|(i, mut e)| {
            e.seq = i as u32 + 1;
            e
        })
        .collect();
    CellLedger {
        schema: LEDGER_SCHEMA.into(),
        spoke: "harness".into(),
        size: "2B".into(),
        entries,
    }
}

fn check(c: &CellLedger, mut e: Entry) -> Result<(), Refusal> {
    e.seq = c.entries.len() as u32 + 1;
    check_new_attempt(c, &e)
}

/// A trained attempt that failed and blames `lora_alpha`.
fn failed_blaming_alpha() -> Entry {
    let mut e = trained("fail");
    e.diagnosis = Some(diag(
        DiagnosisClass::Hyperparameters,
        &["lora_alpha"],
        "alpha",
    ));
    e
}

fn with_alpha(alpha: f64) -> Entry {
    let mut e = trained("pass");
    e.manifest = manifest(Some(alpha));
    e
}

#[test]
fn fourth_trained_attempt_is_refused() {
    let c = cell(vec![trained("pass"), trained("pass"), trained("pass")]);
    assert_eq!(
        check(&c, trained("pass")),
        Err(Refusal::CapReached { counted: 3 })
    );
    for kind in [Kind::Capped, Kind::Regate, Kind::Incomplete] {
        assert_eq!(check(&c, entry(kind)), Ok(()), "{kind:?} still logs");
    }
}

#[test]
fn capped_regate_incomplete_do_not_count() {
    let c = cell(vec![
        entry(Kind::Capped),
        entry(Kind::Regate),
        entry(Kind::Incomplete),
    ]);
    let s = cell_summary(&c);
    assert_eq!((s.counted, s.logged), (0, 3));
}

fn ended_cell() -> CellLedger {
    let mut e = trained("fail");
    e.diagnosis = Some(diag(DiagnosisClass::CapacityLimit, &[], "model too small"));
    cell(vec![e])
}

#[test]
fn capacity_limit_ends_the_cell_for_trained_attempts_only() {
    let c = ended_cell();
    assert!(cell_summary(&c).ended);
    assert_eq!(check(&c, trained("pass")), Err(Refusal::CellEnded));
    for kind in [Kind::Capped, Kind::Regate, Kind::Incomplete] {
        assert_eq!(check(&c, entry(kind)), Ok(()), "{kind:?} still logs");
    }
    let mut late = entry(Kind::Capped);
    late.diagnosis = Some(diag(DiagnosisClass::GateBookkeeping, &[], "x"));
    assert_eq!(check(&c, late), Err(Refusal::CellEnded));
    let mut update = entry(Kind::DiagnosisUpdate);
    update.target_seq = Some(1);
    update.diagnosis = Some(diag(DiagnosisClass::Data, &["corpus_hash"], "x"));
    assert_eq!(check(&c, update), Err(Refusal::CellEnded));
}

#[test]
fn capacity_limit_needs_a_clean_trained_attempt_and_written_evidence() {
    let cap = |summary: &str| Some(diag(DiagnosisClass::CapacityLimit, &[], summary));
    let mut empty = trained("fail");
    empty.diagnosis = cap(" ");
    assert!(matches!(
        check(&cell(vec![]), empty),
        Err(Refusal::CapacityLimitNotEvidenced(_))
    ));
    let mut no_preflight = trained("fail");
    no_preflight.preflight = None;
    no_preflight.diagnosis = cap("small");
    assert!(matches!(
        check(&cell(vec![]), no_preflight),
        Err(Refusal::CapacityLimitNotEvidenced(_))
    ));
    let mut dirty = trained("fail");
    dirty.preflight = preflight(true, false);
    dirty.diagnosis = cap("small");
    assert!(matches!(
        check(&cell(vec![]), dirty),
        Err(Refusal::CapacityLimitNotEvidenced(_))
    ));
    let mut on_capped = entry(Kind::Capped);
    on_capped.diagnosis = cap("small");
    assert!(matches!(
        check(&cell(vec![]), on_capped),
        Err(Refusal::CapacityLimitNotEvidenced(_))
    ));
    let mut ok = trained("fail");
    ok.diagnosis = cap("small");
    assert_eq!(check(&cell(vec![]), ok), Ok(()));
    let mut with_fields = trained("fail");
    with_fields.diagnosis = Some(diag(DiagnosisClass::CapacityLimit, &["steps"], "small"));
    assert!(matches!(
        check(&cell(vec![]), with_fields),
        Err(Refusal::DiagnosisInvalid(_))
    ));
}

#[test]
fn unchanged_blamed_field_is_refused() {
    let c = cell(vec![failed_blaming_alpha()]);
    assert_eq!(
        check(&c, with_alpha(16.0)),
        Err(Refusal::CauseUnchanged {
            blamed: vec!["lora_alpha".into()]
        })
    );
    assert_eq!(check(&c, with_alpha(32.0)), Ok(()));
    let mut only_lr = with_alpha(16.0);
    only_lr.manifest.as_mut().unwrap().lr = Some(5e-5);
    assert!(matches!(
        check(&c, only_lr),
        Err(Refusal::CauseUnchanged { .. })
    ));
}

fn snap(alpha: f64, lr: f64, steps: u64) -> Option<ManifestSnapshot> {
    Some(ManifestSnapshot {
        lora_alpha: Some(alpha),
        lr: Some(lr),
        steps: Some(steps),
        seed: Some(1),
        ..Default::default()
    })
}

fn blaming(mut e: Entry, class: DiagnosisClass, fields: &[&str]) -> Entry {
    e.diagnosis = Some(diag(class, fields, "x"));
    e
}

fn update_of(target: u32, fields: &[&str]) -> Entry {
    let mut u = entry(Kind::DiagnosisUpdate);
    u.target_seq = Some(target);
    u.diagnosis = Some(diag(DiagnosisClass::Hyperparameters, fields, "x"));
    u
}

fn attempt_with(alpha: f64, lr: f64, steps: u64) -> Entry {
    let mut e = trained("pass");
    e.manifest = snap(alpha, lr, steps);
    e
}

/// CR-02: a diagnosis_update on an older attempt must not move the baseline back to that
/// attempt, or repeating the latest attempt's value would count as a change.
#[test]
fn an_update_on_an_older_attempt_cannot_relax_the_cause_change_rule() {
    let mut first = blaming(trained("fail"), DiagnosisClass::Hyperparameters, &["lr"]);
    first.manifest = snap(16.0, 1e-4, 10);
    let mut second = blaming(trained("fail"), DiagnosisClass::Hyperparameters, &["lr"]);
    second.manifest = snap(16.0, 5e-5, 10);
    let c = cell(vec![first, second, update_of(1, &["lr"])]);
    // lr 5e-5 equals the latest counted attempt (seq 2); only attempt 1 had 1e-4.
    assert_eq!(
        check(&c, attempt_with(16.0, 5e-5, 10)),
        Err(Refusal::CauseUnchanged {
            blamed: vec!["lr".into()]
        })
    );
    // A new seed does not help either, and a real change does.
    let mut reseeded = attempt_with(16.0, 5e-5, 10);
    reseeded.manifest.as_mut().unwrap().seed = Some(99);
    assert!(matches!(
        check(&c, reseeded),
        Err(Refusal::CauseUnchanged { .. })
    ));
    assert_eq!(check(&c, attempt_with(16.0, 2e-5, 10)), Ok(()));
}

/// The attempt that failed last blamed something else, so only the baseline protects `lr`.
#[test]
fn a_retargeted_update_is_still_measured_against_the_latest_attempt() {
    let mut first = blaming(trained("fail"), DiagnosisClass::Hyperparameters, &["lr"]);
    first.manifest = snap(16.0, 1e-4, 10);
    let mut second = blaming(
        trained("fail"),
        DiagnosisClass::Hyperparameters,
        &["lora_alpha"],
    );
    second.manifest = snap(32.0, 5e-5, 10);
    let c = cell(vec![first, second, update_of(1, &["lr"])]);
    // lr repeats attempt 2; attempt 1 (the update's target) had a different lr.
    assert_eq!(
        check(&c, attempt_with(64.0, 5e-5, 10)),
        Err(Refusal::CauseUnchanged {
            blamed: vec!["lr".into()]
        })
    );
    assert_eq!(check(&c, attempt_with(64.0, 2e-5, 10)), Ok(()));
}

/// Every standing diagnosis needs its own change, measured against the latest counted attempt.
#[test]
fn every_standing_diagnosis_needs_a_change() {
    let mut first = blaming(
        trained("fail"),
        DiagnosisClass::Hyperparameters,
        &["lora_alpha"],
    );
    first.manifest = snap(16.0, 1e-4, 10);
    let mut capped = blaming(entry(Kind::Capped), DiagnosisClass::Data, &["steps"]);
    capped.manifest = snap(16.0, 1e-4, 10);
    let c = cell(vec![first, capped]);
    let refused = |alpha, steps| check(&c, attempt_with(alpha, 1e-4, steps));
    assert_eq!(
        refused(32.0, 10),
        Err(Refusal::CauseUnchanged {
            blamed: vec!["steps".into()]
        })
    );
    assert_eq!(
        refused(16.0, 20),
        Err(Refusal::CauseUnchanged {
            blamed: vec!["lora_alpha".into()]
        })
    );
    assert_eq!(refused(32.0, 20), Ok(()));
}

/// With no counted attempt yet, a diagnosis on a capped run is compared with that run.
#[test]
fn a_diagnosis_on_a_capped_run_is_compared_with_that_run() {
    let mut capped = blaming(
        entry(Kind::Capped),
        DiagnosisClass::Hyperparameters,
        &["steps"],
    );
    capped.manifest = snap(16.0, 1e-4, 44);
    let c = cell(vec![capped]);
    assert!(matches!(
        check(&c, attempt_with(16.0, 1e-4, 44)),
        Err(Refusal::CauseUnchanged { .. })
    ));
    assert_eq!(check(&c, attempt_with(16.0, 1e-4, 88)), Ok(()));
}

#[test]
fn seed_only_change_is_refused() {
    let c = cell(vec![failed_blaming_alpha()]);
    let mut e = with_alpha(16.0);
    e.manifest.as_mut().unwrap().seed = Some(999);
    assert!(matches!(check(&c, e), Err(Refusal::CauseUnchanged { .. })));
    let mut blames_seed = trained("fail");
    blames_seed.diagnosis = Some(diag(DiagnosisClass::Hyperparameters, &["seed"], "x"));
    assert!(matches!(
        check(&cell(vec![]), blames_seed),
        Err(Refusal::DiagnosisInvalid(_))
    ));
}

#[test]
fn unverified_side_counts_as_unchanged() {
    let mut anchor = failed_blaming_alpha();
    anchor.manifest = manifest(None);
    let c = cell(vec![anchor]);
    assert!(matches!(
        check(&c, with_alpha(32.0)),
        Err(Refusal::CauseUnchanged { .. })
    ));
    let c = cell(vec![failed_blaming_alpha()]);
    let mut unverified_new = trained("pass");
    unverified_new.manifest = manifest(None);
    assert!(matches!(
        check(&c, unverified_new),
        Err(Refusal::CauseUnchanged { .. })
    ));
    // One verified change among several blamed fields is enough.
    let mut two = trained("fail");
    two.diagnosis = Some(diag(
        DiagnosisClass::Hyperparameters,
        &["steps", "lora_alpha"],
        "x",
    ));
    assert_eq!(check(&cell(vec![two]), with_alpha(32.0)), Ok(()));
}

#[test]
fn gate_bookkeeping_diagnosis_blocks_a_new_trained_attempt() {
    let mut first = trained("fail");
    first.diagnosis = Some(diag(DiagnosisClass::GateBookkeeping, &[], "gate bug"));
    let mut c = cell(vec![first]);
    assert_eq!(
        check(&c, with_alpha(32.0)),
        Err(Refusal::GateBookkeepingPending)
    );
    let mut update = entry(Kind::DiagnosisUpdate);
    update.target_seq = Some(1);
    update.diagnosis = Some(diag(
        DiagnosisClass::Hyperparameters,
        &["lora_alpha"],
        "alpha",
    ));
    assert_eq!(check(&c, update.clone()), Ok(()));
    c.entries.push(update);
    c.entries[1].seq = 2;
    assert_eq!(check(&c, with_alpha(32.0)), Ok(()));
}

#[test]
fn diagnosis_shape_is_validated() {
    let bad = |class, fields: &[&str]| {
        let mut e = trained("fail");
        e.diagnosis = Some(diag(class, fields, "x"));
        check(&cell(vec![]), e)
    };
    for class in [DiagnosisClass::Data, DiagnosisClass::Hyperparameters] {
        assert!(matches!(bad(class, &[]), Err(Refusal::DiagnosisInvalid(_))));
        assert!(matches!(
            bad(class, &["not_a_field"]),
            Err(Refusal::DiagnosisInvalid(_))
        ));
        assert_eq!(bad(class, &["steps"]), Ok(()));
    }
    assert!(matches!(
        bad(DiagnosisClass::GateBookkeeping, &["steps"]),
        Err(Refusal::DiagnosisInvalid(_))
    ));
    assert_eq!(bad(DiagnosisClass::GateBookkeeping, &[]), Ok(()));
    let mut no_manifest = trained("fail");
    no_manifest.manifest = None;
    no_manifest.diagnosis = Some(diag(DiagnosisClass::Data, &["corpus_hash"], "x"));
    assert!(matches!(
        check(&cell(vec![]), no_manifest),
        Err(Refusal::DiagnosisInvalid(_))
    ));
}

#[test]
fn trained_attempt_needs_a_receipt_and_a_diagnosis_unless_it_passed() {
    let mut none = trained("pass");
    none.receipt = None;
    assert_eq!(check(&cell(vec![]), none), Err(Refusal::ReceiptRequired));
    for verdict in ["fail", "inconclusive"] {
        assert_eq!(
            check(&cell(vec![]), trained(verdict)),
            Err(Refusal::DiagnosisRequired {
                verdict: verdict.into()
            })
        );
    }
    assert_eq!(check(&cell(vec![]), trained("pass")), Ok(()));
}

#[test]
fn incomplete_run_cannot_count() {
    let mut e = trained("pass");
    e.preflight = preflight(false, true);
    assert_eq!(
        check(&cell(vec![]), e),
        Err(Refusal::IncompleteRunCannotCount)
    );
}

/// WR-09: `append` is public API; a trained entry with no preflight at all is not a finished run.
#[test]
fn trained_attempt_without_a_preflight_cannot_count() {
    let mut e = trained("pass");
    e.preflight = None;
    assert_eq!(
        check(&cell(vec![]), e.clone()),
        Err(Refusal::IncompleteRunCannotCount)
    );
    // Log-only kinds never needed one.
    e.kind = Kind::Capped;
    assert_eq!(check(&cell(vec![]), e), Ok(()));
    let ws = workspace();
    let mut bare = trained("pass");
    bare.preflight = None;
    assert!(matches!(
        append(ws.path(), "harness", "2B", bare),
        Err(AppendError::Refused(Refusal::IncompleteRunCannotCount))
    ));
}

#[test]
fn diagnosis_update_target_must_exist() {
    let update = |target: Option<u32>| {
        let mut e = entry(Kind::DiagnosisUpdate);
        e.target_seq = target;
        e.diagnosis = Some(diag(DiagnosisClass::Data, &["corpus_hash"], "x"));
        e
    };
    let mut c = cell(vec![trained("pass")]);
    c.entries[0].manifest = manifest(Some(16.0));
    assert_eq!(check(&c, update(Some(1))), Ok(()));
    assert_eq!(check(&c, update(Some(7))), Err(Refusal::UnknownTarget(7)));
    assert_eq!(check(&c, update(Some(2))), Err(Refusal::UnknownTarget(2)));
    assert_eq!(check(&c, update(None)), Err(Refusal::UnknownTarget(0)));
    let mut with_update = c.clone();
    let mut u = update(Some(1));
    u.seq = 2;
    with_update.entries.push(u);
    assert_eq!(
        check(&with_update, update(Some(2))),
        Err(Refusal::UnknownTarget(2))
    );
    let active = active_diagnosis(&with_update).unwrap();
    assert_eq!((active.class, active.anchor_seq), (DiagnosisClass::Data, 1));
    let mut no_diag = update(Some(1));
    no_diag.diagnosis = None;
    assert!(matches!(
        check(&c, no_diag),
        Err(Refusal::DiagnosisInvalid(_))
    ));
}

/// WR-06: strings read from run files land in a tracked file, so charset, length and machine
/// paths are checked at the sink.
#[test]
fn stored_strings_are_validated_and_machine_paths_are_refused() {
    let try_with = |f: &dyn Fn(&mut Entry)| {
        let mut e = trained("pass");
        f(&mut e);
        check(&cell(vec![]), e)
    };
    let invalid = |r: Result<(), Refusal>| matches!(r, Err(Refusal::EntryInvalid(_)));
    let hex = "ab12".repeat(8);
    assert_eq!(try_with(&|e| e.adapter_sha256 = Some(hex.clone())), Ok(()));
    for id in ["", "a b", "../x", "x/y", &"x".repeat(65), "run\n1"] {
        assert!(invalid(try_with(&|e| e.run_id = Some(id.into()))), "{id:?}");
    }
    for h in ["", "zz", "abc", &"a".repeat(65), "../../etc/passwd"] {
        assert!(
            invalid(try_with(&|e| e.adapter_sha256 = Some(h.into()))),
            "adapter {h:?}"
        );
        let set = |e: &mut Entry, which: u8| {
            let m = e.manifest.as_mut().unwrap();
            let v = Some(h.to_string());
            if which == 0 {
                m.corpus_hash = v;
            } else {
                m.train_data_sha256 = v;
            }
        };
        assert!(invalid(try_with(&|e| set(e, 0))), "corpus {h:?}");
        assert!(invalid(try_with(&|e| set(e, 1))), "train data {h:?}");
    }
    assert!(invalid(try_with(&|e| {
        e.manifest.as_mut().unwrap().base_revision = Some("a b".into())
    })));
    assert_eq!(
        try_with(&|e| e.manifest.as_mut().unwrap().base_revision = Some("main-2".into())),
        Ok(())
    );
    for path in [
        concat!("/", "Users/a/b"),
        concat!("/", "home/a"),
        "/private/var/x",
        concat!("/", "var/folders/ab/c"),
        "/Volumes/disk/x",
        concat!("/", "root/x"),
        "~/runs",
        concat!("C:", "\\runs\\x"),
    ] {
        let leaf = json!({"truncation": {"reason": format!("schema at {path}")}});
        assert!(
            invalid(try_with(
                &|e| e.preflight.as_mut().unwrap().details = leaf.clone()
            )),
            "{path}"
        );
    }
    assert_eq!(
        try_with(&|e| e.preflight.as_mut().unwrap().details =
            json!({"note": "https://example.org/a runs/x"})),
        Ok(())
    );
}

#[test]
fn receipt_path_and_observations_are_checked() {
    for file in [
        "/abs/r.json",
        "../r.json",
        "a/../r.json",
        "~/r.json",
        "C:/r.json",
    ] {
        let mut e = trained("pass");
        e.receipt.as_mut().unwrap().file = file.into();
        assert!(
            matches!(check(&cell(vec![]), e), Err(Refusal::EntryInvalid(_))),
            "{file}"
        );
    }
    let mut e = trained("pass");
    e.observations = vec![Evidence {
        field: "steps".into(),
        status: EvidenceStatus::Unverified,
        text: " ".into(),
    }];
    assert!(matches!(
        check(&cell(vec![]), e),
        Err(Refusal::EntryInvalid(_))
    ));
}

#[test]
fn cell_summary_reports_n_of_3() {
    let mut c = cell(vec![trained("pass")]);
    let s = cell_summary(&c);
    assert_eq!((s.counted, s.cap, s.logged), (1, 3, 0));
    assert_eq!((s.ended, s.exhausted), (false, false));
    assert_eq!(s.latest_kind, Some(Kind::Trained));
    let mut capped = entry(Kind::Capped);
    capped.seq = 2;
    c.entries.push(capped);
    assert_eq!(cell_summary(&c).latest_receipt, receipt("pass"));
    let c = cell(vec![trained("pass"), trained("pass"), trained("pass")]);
    assert!(cell_summary(&c).exhausted);
}

#[test]
fn append_runs_the_rules_and_a_refusal_writes_nothing() {
    let ws = workspace();
    for _ in 0..3 {
        append(ws.path(), "harness", "2B", trained("pass")).unwrap();
    }
    let p = ws
        .path()
        .join("contracts/mens/attempt-ledger/harness/2B.v1.json");
    let before = std::fs::read(&p).unwrap();
    let err = append(ws.path(), "harness", "2B", trained("pass")).unwrap_err();
    assert!(matches!(
        err,
        AppendError::Refused(Refusal::CapReached { counted: 3 })
    ));
    assert!(err.to_string().contains("3 of 3"));
    assert_eq!(std::fs::read(&p).unwrap(), before);
    assert!(append(ws.path(), "harness", "2B", entry(Kind::Capped)).is_ok());
}
