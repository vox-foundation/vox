use super::*;
use crate::mens::predict_base::PREDICT_BASE_PIN;
use crate::mens::predict_core::{LOGIC_VERSION, caps_blake3};

fn hex(c: char) -> String {
    c.to_string().repeat(64)
}

fn inputs() -> EmbeddedInputs {
    EmbeddedInputs {
        prompts_blake3: hex('p'),
        caps_blake3: caps_blake3(),
        logic_version: LOGIC_VERSION,
        set_blake3: [hex('a'), hex('b'), hex('c')],
        set_n: [30, 30, 30],
    }
}

fn entry(kind: Kind) -> OfflineEntry {
    let i = inputs();
    OfflineEntry {
        report: format!("r/{}.json", kind.slug()),
        report_blake3: hex('r'),
        items: format!("s/{}.json", kind.slug()),
        items_blake3: i.set_blake3[kind.index()].clone(),
        prompt_blake3: i.prompts_blake3,
        caps_blake3: i.caps_blake3,
        logic_version: i.logic_version,
        scorer: SCORER_ID.into(),
        n: 30,
        passed: 15,
        pass_rate: 0.5,
        baselines: Baselines {
            last_message_echo: Baseline {
                n: 30,
                passed: 3,
                pass_rate: 0.1,
            },
        },
        recorded_at: "2026-12-12T00:00:00Z".into(),
        hardware: "test".into(),
        build: "test".into(),
    }
}

fn file_with(kind: Kind, e: OfflineEntry) -> OfflineFile {
    let mut f = OfflineFile::empty();
    f.entries
        .entry(PREDICT_BASE_PIN.into())
        .or_default()
        .insert(kind.slug().into(), e);
    f
}

fn check(f: &OfflineFile, kind: Kind) -> Result<KindStatus, GateRefusal> {
    kind_enabled(Some(f), kind, PREDICT_BASE_PIN, &inputs())
}

fn refused_with(kind: Kind, edit: impl FnOnce(&mut OfflineEntry)) -> GateRefusal {
    let mut e = entry(kind);
    edit(&mut e);
    check(&file_with(kind, e), kind).expect_err("must be refused")
}

#[test]
fn a_fresh_self_consistent_entry_enables_its_kind_only() {
    for kind in Kind::ALL {
        let f = file_with(kind, entry(kind));
        let st = check(&f, kind).unwrap();
        assert_eq!((st.n, st.pass_rate, st.echo_pass_rate), (30, 0.5, 0.1));
        for other in Kind::ALL.into_iter().filter(|k| *k != kind) {
            assert_eq!(check(&f, other), Err(GateRefusal::NoKindEntry));
        }
    }
}

#[test]
fn a_missing_file_is_no_offline_result() {
    assert_eq!(
        kind_enabled(None, Kind::NextPrompt, PREDICT_BASE_PIN, &inputs()),
        Err(GateRefusal::NoOfflineResult)
    );
    assert_eq!(
        kind_enabled_from_text(None, Kind::NextPrompt, PREDICT_BASE_PIN, &inputs()),
        Err(GateRefusal::NoOfflineResult)
    );
}

#[test]
fn the_empty_file_refuses_every_kind() {
    for kind in Kind::ALL {
        assert_eq!(
            check(&OfflineFile::empty(), kind),
            Err(GateRefusal::NoBasePin)
        );
    }
}

#[test]
fn an_entry_for_another_model_never_enables_the_pinned_one() {
    let mut f = OfflineFile::empty();
    f.entries.insert(
        "Other/Model@rev".into(),
        [(Kind::NextPrompt.slug().to_string(), entry(Kind::NextPrompt))].into(),
    );
    assert_eq!(check(&f, Kind::NextPrompt), Err(GateRefusal::NoBasePin));
}

#[test]
fn each_stale_input_is_its_own_refusal() {
    let k = Kind::LiveGhost;
    assert_eq!(
        refused_with(k, |e| e.items_blake3 = hex('x')),
        GateRefusal::StaleSet
    );
    assert_eq!(
        refused_with(k, |e| e.prompt_blake3 = hex('x')),
        GateRefusal::StalePrompt
    );
    assert_eq!(
        refused_with(k, |e| e.caps_blake3 = hex('x')),
        GateRefusal::StaleCaps
    );
    assert_eq!(
        refused_with(k, |e| e.logic_version += 1),
        GateRefusal::StaleLogic
    );
    assert_eq!(
        refused_with(k, |e| e.scorer = "predict_score v2".into()),
        GateRefusal::StaleScorer
    );
}

#[test]
fn a_set_digest_of_another_kind_is_stale() {
    let k = Kind::ReplyChips;
    let other = inputs().set_blake3[Kind::NextPrompt.index()].clone();
    assert_eq!(
        refused_with(k, |e| e.items_blake3 = other),
        GateRefusal::StaleSet
    );
}

#[test]
fn inconsistent_numbers_are_malformed() {
    let k = Kind::NextPrompt;
    let m = GateRefusal::Malformed;
    assert_eq!(
        refused_with(k, |e| e.n = 29),
        m,
        "n differs from the embedded set"
    );
    assert_eq!(
        refused_with(k, |e| {
            e.n = 0;
            e.passed = 0;
            e.pass_rate = 0.0
        }),
        m
    );
    assert_eq!(refused_with(k, |e| e.passed = 31), m, "passed above n");
    assert_eq!(
        refused_with(k, |e| e.pass_rate = 0.6),
        m,
        "rate is not passed / n"
    );
    assert_eq!(refused_with(k, |e| e.pass_rate = f64::NAN), m);
    assert_eq!(refused_with(k, |e| e.pass_rate = f64::INFINITY), m);
    assert_eq!(
        refused_with(k, |e| {
            e.passed = 30;
            e.pass_rate = 1.5
        }),
        m
    );
    assert_eq!(refused_with(k, |e| e.baselines.last_message_echo.n = 29), m);
    assert_eq!(
        refused_with(k, |e| e.baselines.last_message_echo.passed = 31),
        m
    );
    assert_eq!(
        refused_with(k, |e| e.baselines.last_message_echo.pass_rate = 0.9),
        m
    );
}

#[test]
fn the_floor_is_record_only_a_zero_pass_rate_against_a_perfect_echo_is_still_enabled() {
    let st = {
        let mut e = entry(Kind::NextPrompt);
        e.passed = 0;
        e.pass_rate = 0.0;
        e.baselines.last_message_echo = Baseline {
            n: 30,
            passed: 30,
            pass_rate: 1.0,
        };
        check(&file_with(Kind::NextPrompt, e), Kind::NextPrompt)
    };
    assert_eq!(st.map(|s| s.pass_rate), Ok(0.0));
}

#[test]
fn text_that_does_not_parse_or_has_the_wrong_schema_is_unreadable() {
    let good =
        serde_json::to_string(&file_with(Kind::NextPrompt, entry(Kind::NextPrompt))).unwrap();
    assert!(
        kind_enabled_from_text(Some(&good), Kind::NextPrompt, PREDICT_BASE_PIN, &inputs()).is_ok()
    );
    let wrong_schema = good.replace(OFFLINE_SCHEMA, "vox_predict_offline_v0");
    let unknown_key = good.replacen('{', "{\"extra\":1,", 1);
    for bad in [
        "",
        "{",
        "null",
        "[]",
        &wrong_schema,
        &unknown_key,
        &good[..good.len() / 2],
    ] {
        assert_eq!(
            kind_enabled_from_text(Some(bad), Kind::NextPrompt, PREDICT_BASE_PIN, &inputs()),
            Err(GateRefusal::Unreadable),
            "{bad:.40}"
        );
    }
}

#[test]
fn a_wrong_schema_in_a_parsed_value_is_unreadable_too() {
    let mut f = file_with(Kind::NextPrompt, entry(Kind::NextPrompt));
    f.schema = "x".into();
    assert_eq!(check(&f, Kind::NextPrompt), Err(GateRefusal::Unreadable));
}

#[test]
fn the_gate_is_total_over_truncated_and_pseudo_random_input() {
    let good =
        serde_json::to_string(&file_with(Kind::NextPrompt, entry(Kind::NextPrompt))).unwrap();
    for cut in 0..good.len() {
        if good.is_char_boundary(cut) {
            let _ = kind_enabled_from_text(
                Some(&good[..cut]),
                Kind::NextPrompt,
                PREDICT_BASE_PIN,
                &inputs(),
            );
        }
    }
    // A fixed linear-congruential stream stands in for random bytes (no rand needed, repeatable).
    let mut x: u64 = 0x2545_F491_4F6C_DD1D;
    for _ in 0..500 {
        let len = (x % 120) as usize;
        let s: String = (0..len)
            .map(|_| {
                x = x
                    .wrapping_mul(6364136223846793005)
                    .wrapping_add(1442695040888963407);
                char::from(32 + ((x >> 33) % 95) as u8)
            })
            .collect();
        let r = kind_enabled_from_text(Some(&s), Kind::ReplyChips, PREDICT_BASE_PIN, &inputs());
        assert!(r.is_err(), "garbage must never enable a kind: {s:?}");
    }
}

// ---- what this build embeds and the tracked file ----------------------------------------------

#[test]
fn the_embedded_inputs_describe_three_gate_sets_of_thirty_items() {
    let e = embedded();
    assert_eq!(e.inputs.set_n, [30, 30, 30]);
    assert_eq!(e.inputs.logic_version, LOGIC_VERSION);
    for (i, k) in Kind::ALL.iter().enumerate() {
        assert_eq!(
            e.inputs.set_blake3[i],
            blake3_hex(set_text(*k, SetTier::Gate).as_bytes())
        );
    }
}

#[test]
fn the_tracked_result_file_enables_exactly_the_kinds_it_records_and_refuses_the_rest() {
    let e = embedded();
    let file = parse_offline(e.offline_text).expect("the tracked file parses");
    for k in Kind::ALL {
        let recorded = file
            .entries
            .get(PREDICT_BASE_PIN)
            .is_some_and(|kinds| kinds.contains_key(k.slug()));
        let got = kind_enabled_from_text(Some(e.offline_text), k, PREDICT_BASE_PIN, &e.inputs);
        if recorded {
            assert!(got.is_ok(), "{k:?} is recorded and must be fresh: {got:?}");
        } else {
            assert!(
                matches!(got, Err(GateRefusal::NoBasePin | GateRefusal::NoKindEntry)),
                "{k:?}: {got:?}"
            );
        }
    }
}

#[test]
fn an_entry_bound_to_the_embedded_inputs_enables_its_kind_and_a_one_byte_set_change_refuses_it() {
    let e = embedded();
    let mut file = OfflineFile::empty();
    let entry = |k: Kind, i: usize| OfflineEntry {
        report: "r.json".into(),
        report_blake3: hex('r'),
        items: format!("contracts/mens/predict-suites/{}.gate.v1.json", k.slug()),
        items_blake3: e.inputs.set_blake3[i].clone(),
        prompt_blake3: e.inputs.prompts_blake3.clone(),
        caps_blake3: e.inputs.caps_blake3.clone(),
        logic_version: e.inputs.logic_version,
        scorer: SCORER_ID.into(),
        n: 30,
        passed: 15,
        pass_rate: 0.5,
        baselines: Baselines {
            last_message_echo: Baseline {
                n: 30,
                passed: 3,
                pass_rate: 0.1,
            },
        },
        recorded_at: "2026-12-12T00:00:00Z".into(),
        hardware: "test".into(),
        build: "test".into(),
    };
    upsert_entry(
        &mut file,
        PREDICT_BASE_PIN,
        Kind::NextPrompt,
        entry(Kind::NextPrompt, 0),
    );
    assert!(kind_enabled(Some(&file), Kind::NextPrompt, PREDICT_BASE_PIN, &e.inputs).is_ok());
    assert_eq!(
        kind_enabled(Some(&file), Kind::LiveGhost, PREDICT_BASE_PIN, &e.inputs),
        Err(GateRefusal::NoKindEntry)
    );
    let mut changed = e.inputs.clone();
    changed.set_blake3[0] = blake3_hex(b"another set");
    assert_eq!(
        kind_enabled(Some(&file), Kind::NextPrompt, PREDICT_BASE_PIN, &changed),
        Err(GateRefusal::StaleSet)
    );
}
