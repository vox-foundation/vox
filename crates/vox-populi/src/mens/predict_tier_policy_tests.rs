use super::*;
use crate::mens::predict_tier::tests::TIERS_REL;
use crate::mens::predict_tier::{check_tiers, summarize};

const NOW: u64 = 1_800_000_000_000;
const HOUR_MS: u64 = 3_600_000;

fn th() -> Thresholds {
    Thresholds {
        live_p95_ttft_ms: Some(280),
        turn_end_p95_ttft_ms: Some(1388),
    }
}

fn policy() -> Policy {
    Policy {
        min_samples: 20,
        benchmark_samples: 20,
        benchmark_warmup: 2,
        measurement_ttl_hours: 168,
        demote_after_consecutive_over_budget: 3,
        benchmark_retry_backoff_secs: 300,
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

fn host() -> HostKey {
    HostKey {
        os: "macos".into(),
        arch: "aarch64".into(),
        chip: "Apple M5 Max".into(),
        base_pin: "Qwen/Qwen3.5-0.8B@abc".into(),
        endpoint: "http://127.0.0.1:11436".into(),
    }
}

fn tier(m: &Measurement) -> Tier {
    tier_from_measurement(m, &th(), &policy())
}

#[test]
fn p95_inside_both_budgets_is_live() {
    assert_eq!(tier(&m(100, 900)), Tier::LocalLive);
}

#[test]
fn a_value_exactly_at_a_budget_is_in_budget_and_one_more_is_not() {
    assert_eq!(tier(&m(280, 1388)), Tier::LocalLive);
    assert_eq!(tier(&m(281, 1388)), Tier::LocalTurnEnd);
    assert_eq!(tier(&m(280, 1389)), Tier::Off);
}

#[test]
fn live_over_budget_with_turn_end_in_budget_is_turn_end() {
    assert_eq!(tier(&m(900, 1000)), Tier::LocalTurnEnd);
}

#[test]
fn turn_end_over_budget_is_off_even_when_live_is_in_budget() {
    assert_eq!(tier(&m(100, 5000)), Tier::Off);
}

#[test]
fn the_rule_reads_p95_never_p50() {
    let mut x = m(900, 1000);
    x.live_p50 = 10; // fast on average, slow in the tail
    assert_eq!(tier(&x), Tier::LocalTurnEnd);
    let mut y = m(100, 5000);
    y.turn_end_p50 = 10;
    assert_eq!(tier(&y), Tier::Off);
}

#[test]
fn too_few_samples_is_off() {
    let mut x = m(100, 900);
    x.n = 19;
    assert_eq!(tier(&x), Tier::Off);
}

#[test]
fn a_null_budget_is_never_satisfied() {
    let fast = m(1, 1);
    let no_live = Thresholds {
        live_p95_ttft_ms: None,
        ..th()
    };
    assert_eq!(
        tier_from_measurement(&fast, &no_live, &policy()),
        Tier::LocalTurnEnd,
        "a null live budget caps at turn-end whatever the measurement says"
    );
    let no_turn = Thresholds {
        turn_end_p95_ttft_ms: None,
        ..th()
    };
    assert_eq!(
        tier_from_measurement(&fast, &no_turn, &policy()),
        Tier::Off,
        "a null turn-end budget grants nothing"
    );
}

#[test]
fn slugs_are_the_contract_words() {
    assert_eq!(Tier::LocalLive.slug(), "local-live");
    assert_eq!(Tier::LocalTurnEnd.slug(), "local-turn-end");
    assert_eq!(Tier::Off.slug(), "off");
}

fn stored(dir: &Path, at: u64) {
    write(
        dir,
        &TierFile::new(&host(), &th(), &policy(), m(100, 900), at),
    )
    .unwrap();
}

fn read(dir: &Path, h: &HostKey, now: u64) -> Result<TierFile, Invalid> {
    read_valid(dir, h, &th(), now, &policy())
}

#[test]
fn a_file_written_for_this_host_reads_back() {
    let d = tempfile::tempdir().unwrap();
    stored(d.path(), NOW);
    let f = read(d.path(), &host(), NOW + 1000).unwrap();
    assert_eq!(f.measurement, m(100, 900));
    let json = serde_json::to_string(&f).unwrap();
    assert_eq!(serde_json::from_str::<TierFile>(&json).unwrap(), f);
    assert!(!d.path().join("predict-tier-state.json.tmp").exists());
}

#[test]
fn no_file_is_missing() {
    let d = tempfile::tempdir().unwrap();
    assert_eq!(read(d.path(), &host(), NOW).unwrap_err(), Invalid::Missing);
}

#[test]
fn empty_truncated_and_random_files_are_unreadable_never_a_panic() {
    let d = tempfile::tempdir().unwrap();
    stored(d.path(), NOW);
    let good = std::fs::read(d.path().join(TIER_STATE_FILE)).unwrap();
    for bytes in [
        Vec::new(),
        good[..good.len() / 2].to_vec(),
        vec![0xff, 0x00, 0x13, 0x37, 0xde, 0xad],
        b"{}".to_vec(),
        b"null".to_vec(),
    ] {
        std::fs::write(d.path().join(TIER_STATE_FILE), &bytes).unwrap();
        assert_eq!(
            read(d.path(), &host(), NOW).unwrap_err(),
            Invalid::Unreadable
        );
    }
}

#[test]
fn another_schema_id_is_invalid() {
    let d = tempfile::tempdir().unwrap();
    let mut f = TierFile::new(&host(), &th(), &policy(), m(100, 900), NOW);
    f.schema = "vox_predict_tier_state_v2".into();
    write(d.path(), &f).unwrap();
    assert_eq!(read(d.path(), &host(), NOW).unwrap_err(), Invalid::Schema);
}

#[test]
fn another_chip_base_pin_or_endpoint_invalidates_an_otherwise_valid_file() {
    let d = tempfile::tempdir().unwrap();
    stored(d.path(), NOW);
    let cases: Vec<Box<dyn Fn(&mut HostKey)>> = vec![
        Box::new(|h| h.chip = "Apple M1".into()),
        Box::new(|h| h.base_pin = "Qwen/Qwen3.5-0.8B@def".into()),
        Box::new(|h| h.endpoint = "http://127.0.0.1:8080".into()),
        Box::new(|h| h.os = "linux".into()),
        Box::new(|h| h.arch = "x86_64".into()),
    ];
    for edit in cases {
        let mut other = host();
        edit(&mut other);
        assert_eq!(
            read(d.path(), &other, NOW).unwrap_err(),
            Invalid::HostKey,
            "{other:?}"
        );
    }
}

#[test]
fn a_changed_budget_or_policy_number_invalidates_every_stored_file() {
    let d = tempfile::tempdir().unwrap();
    stored(d.path(), NOW);
    let looser = Thresholds {
        live_p95_ttft_ms: Some(9000),
        ..th()
    };
    assert_eq!(
        read_valid(d.path(), &host(), &looser, NOW, &policy()).unwrap_err(),
        Invalid::Thresholds
    );
    let other_policy = Policy {
        min_samples: 1,
        ..policy()
    };
    assert_eq!(
        read_valid(d.path(), &host(), &th(), NOW, &other_policy).unwrap_err(),
        Invalid::Thresholds
    );
}

#[test]
fn an_expired_or_future_file_is_invalid_and_the_boundary_is_the_ttl() {
    let d = tempfile::tempdir().unwrap();
    stored(d.path(), NOW);
    let ttl = 168 * HOUR_MS;
    assert!(read(d.path(), &host(), NOW + ttl).is_ok());
    assert_eq!(
        read(d.path(), &host(), NOW + ttl + 1).unwrap_err(),
        Invalid::Expired
    );
    assert_eq!(
        read(d.path(), &host(), NOW - 1).unwrap_err(),
        Invalid::FromTheFuture
    );
}

#[test]
fn from_cells_takes_the_smaller_sample_count_and_the_p95s() {
    let live = summarize(&(1..=20).collect::<Vec<u64>>()).unwrap();
    let turn = summarize(&(1..=30).collect::<Vec<u64>>()).unwrap();
    let got = Measurement::from_cells(&live, &turn);
    assert_eq!(
        got,
        Measurement {
            n: 20,
            live_p95: 19,
            turn_end_p95: 29,
            live_p50: 10,
            turn_end_p50: 15
        }
    );
}

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

#[test]
fn the_embedded_budgets_are_the_ones_the_conformance_check_accepted() {
    let tiers = embedded_tiers();
    let receipt_path = root().join(crate::mens::predict_tier::S1_RECEIPT_REL);
    let receipt = serde_json::from_str(&std::fs::read_to_string(&receipt_path).unwrap()).unwrap();
    let digest = crate::mens::frozen_baselines::file_blake3(&receipt_path).unwrap();
    check_tiers(tiers, &receipt, &digest).unwrap();
    let (t, p) = embedded();
    assert_eq!(t.live_p95_ttft_ms, Some(280));
    assert_eq!(t.turn_end_p95_ttft_ms, Some(1388));
    assert_eq!(p, policy());
}

#[test]
fn the_tiers_file_is_strict_an_unknown_key_fails_the_parser() {
    let text = std::fs::read_to_string(root().join(TIERS_REL)).unwrap();
    let d = tempfile::tempdir().unwrap();
    for extra in ["surprise: 1\n", "policy_extra: 1\n"] {
        let path = d.path().join("tiers.yaml");
        std::fs::write(&path, format!("{text}{extra}")).unwrap();
        let parsed = serde_yaml::from_str::<Tiers>(&std::fs::read_to_string(&path).unwrap());
        assert!(parsed.is_err(), "{extra} must be rejected");
    }
    // An unknown key inside the policy section is rejected too.
    let nested = text.replace(
        "  min_samples: 20\n",
        "  min_samples: 20\n  speed_claim: fast\n",
    );
    assert_ne!(nested, text);
    assert!(serde_yaml::from_str::<Tiers>(&nested).is_err());
    assert!(serde_yaml::from_str::<Tiers>(&text).is_ok());
}

#[test]
fn an_inconsistent_policy_fails_the_conformance_check() {
    let mut p = policy();
    p.benchmark_samples = 5; // cannot reach min_samples
    assert!(p.check().is_err());
    p = policy();
    p.measurement_ttl_hours = 0;
    assert!(p.check().is_err());
    assert!(policy().check().is_ok());
}

#[test]
fn detect_host_uses_the_machine_constants_and_the_given_pin_and_endpoint() {
    let h = detect_host("pin", "http://127.0.0.1:1");
    assert_eq!(h.os, std::env::consts::OS);
    assert_eq!(h.arch, std::env::consts::ARCH);
    assert!(!h.chip.is_empty());
    assert_eq!(
        (h.base_pin.as_str(), h.endpoint.as_str()),
        ("pin", "http://127.0.0.1:1")
    );
}
