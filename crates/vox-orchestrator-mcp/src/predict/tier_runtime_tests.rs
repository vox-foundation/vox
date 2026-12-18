use super::*;
use vox_populi::mens::predict_tier_policy::{Measurement, TierFile, write};

const NOW: u64 = 1_800_000_000_000;

fn host() -> HostKey {
    HostKey {
        os: "macos".into(),
        arch: "aarch64".into(),
        chip: "Apple M5 Max".into(),
        base_pin: PREDICT_BASE_PIN.into(),
        endpoint: "http://127.0.0.1:11436".into(),
    }
}

fn m(live_p95: u32, turn_end_p95: u32) -> Measurement {
    Measurement {
        n: 20,
        live_p95,
        turn_end_p95,
        live_p50: live_p95 / 2,
        turn_end_p50: turn_end_p95 / 2,
    }
}

/// A runtime over a fresh temporary directory holding a measurement of `m`, when given.
fn runtime(measurement: Option<Measurement>) -> (TierRuntime, tempfile::TempDir) {
    let dir = tempfile::tempdir().unwrap();
    if let Some(m) = measurement {
        let (th, policy) = embedded();
        write(dir.path(), &TierFile::new(&host(), &th, &policy, m, NOW)).unwrap();
    }
    (TierRuntime::new(dir.path(), host(), None), dir)
}

const ALL: [PredictKind; 3] = PredictKind::ALL;

#[test]
fn a_fast_measurement_serves_every_kind_as_local_live() {
    let (rt, _d) = runtime(Some(m(100, 900)));
    for k in ALL {
        assert_eq!(rt.check(k, NOW + 1), Ok("local-live"), "{k:?}");
    }
}

#[test]
fn a_turn_end_level_measurement_refuses_the_ghost_and_serves_the_other_two() {
    let (rt, _d) = runtime(Some(m(900, 1000)));
    assert_eq!(
        rt.check(PredictKind::LiveGhost, NOW + 1),
        Err(TierRefusal::Off)
    );
    for k in [PredictKind::NextPrompt, PredictKind::ReplyChips] {
        assert_eq!(rt.check(k, NOW + 1), Ok("local-turn-end"), "{k:?}");
    }
}

#[test]
fn an_over_budget_measurement_refuses_all_three_as_off() {
    let (rt, _d) = runtime(Some(m(100, 5000)));
    for k in ALL {
        assert_eq!(rt.check(k, NOW + 1), Err(TierRefusal::Off), "{k:?}");
    }
}

#[test]
fn an_unmeasured_host_is_refused_for_every_kind_and_never_live() {
    let (rt, _d) = runtime(None);
    for k in ALL {
        assert_eq!(rt.check(k, NOW), Err(TierRefusal::Unmeasured), "{k:?}");
    }
    let s = rt.status(NOW);
    assert_eq!(
        (s.tier, s.measured, s.invalid),
        ("off", false, Some("missing"))
    );
}

#[test]
fn a_file_for_another_endpoint_chip_or_expired_is_unmeasured() {
    let (rt, d) = runtime(Some(m(100, 900)));
    let mut other = host();
    other.endpoint = "http://127.0.0.1:9".into();
    let moved = TierRuntime::new(d.path(), other, None);
    assert_eq!(
        moved.check(PredictKind::LiveGhost, NOW + 1),
        Err(TierRefusal::Unmeasured)
    );
    let week_and_a_bit = NOW + 168 * 3_600_000 + 1;
    assert_eq!(
        rt.check(PredictKind::LiveGhost, week_and_a_bit),
        Err(TierRefusal::Unmeasured)
    );
}

#[test]
fn a_file_deleted_while_running_takes_effect_at_the_next_check() {
    let (rt, d) = runtime(Some(m(100, 900)));
    assert!(rt.check(PredictKind::LiveGhost, NOW + 1).is_ok());
    std::fs::remove_file(d.path().join("predict-tier-state.json")).unwrap();
    assert_eq!(
        rt.check(PredictKind::LiveGhost, NOW + 1),
        Err(TierRefusal::Unmeasured)
    );
}

#[test]
fn a_garbage_file_is_unmeasured_never_live() {
    let (rt, d) = runtime(None);
    std::fs::write(d.path().join("predict-tier-state.json"), [0xff, 0x00, 0x7b]).unwrap();
    for k in ALL {
        assert_eq!(rt.check(k, NOW), Err(TierRefusal::Unmeasured));
    }
}

#[test]
fn status_reports_the_recorded_verdict_and_the_endpoint_source() {
    let (rt, _d) = runtime(Some(m(100, 900)));
    let rt = rt.with_endpoint_source(EndpointSource::DedicatedDefault);
    let s = rt.status(NOW + 5);
    assert_eq!(s.tier, "local-live");
    assert_eq!(s.measured_at_unix_ms, Some(NOW));
    assert_eq!(s.sharing_verdict, "dedicated");
    assert_eq!(s.endpoint_source, "dedicated_default");
}

#[test]
fn the_user_data_directory_is_resolved_in_one_place_only() {
    // Kill-safety rule 2: only `global` may touch the user data directory.
    let here = include_str!("tier_runtime.rs");
    assert_eq!(here.matches("data_dir()").count(), 1);
}
