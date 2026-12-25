use super::*;
use crate::mens::frozen_baselines::{file_blake3, load_index};
use std::path::{Path, PathBuf};

/// The tier budgets plan 06 reads, relative to the workspace root.
pub(crate) const TIERS_REL: &str = "contracts/mens/predict-latency-tiers.v1.yaml";

#[test]
fn summarize_is_nearest_rank_on_one_to_twenty() {
    let samples: Vec<u64> = (1..=20).collect();
    let p = summarize(&samples).unwrap();
    assert_eq!((p.n, p.min, p.p50, p.p95, p.max), (20, 1, 10, 19, 20));
}

#[test]
fn summarize_rounds_the_rank_up_not_down() {
    // 0.95 * 21 = 19.95: rank 20, not 19. 0.5 * 21 = 10.5: rank 11, not 10.
    let samples: Vec<u64> = (1..=21).collect();
    let p = summarize(&samples).unwrap();
    assert_eq!((p.p50, p.p95), (11, 20));
}

#[test]
fn summarize_single_sample_fills_every_field() {
    let p = summarize(&[42]).unwrap();
    assert_eq!((p.n, p.min, p.p50, p.p95, p.max), (1, 42, 42, 42, 42));
}

#[test]
fn summarize_empty_is_none() {
    assert_eq!(summarize(&[]), None);
}

#[test]
fn summarize_ignores_input_order_and_reports_an_observed_value() {
    let p = summarize(&[90, 10, 50, 30, 70]).unwrap();
    assert_eq!((p.min, p.p50, p.p95, p.max), (10, 50, 90, 90));
}

#[test]
fn sharing_needs_the_shared_p95_within_a_quarter_of_dedicated() {
    assert_eq!(decide_sharing(125, 100), Sharing::Shared);
    assert_eq!(decide_sharing(126, 100), Sharing::Dedicated);
    assert_eq!(decide_sharing(5, 4), Sharing::Shared);
    assert_eq!(decide_sharing(100, 100), Sharing::Shared);
    assert_eq!(decide_sharing(900, 100), Sharing::Dedicated);
}

#[test]
fn eight_slots_need_a_quarter_more_hits() {
    assert_eq!(decide_slots(0.5, 0.75), 8);
    assert_eq!(decide_slots(0.5, 0.74), 2);
    assert_eq!(decide_slots(1.0, 1.0), 2);
    assert_eq!(decide_slots(0.0, 0.0), 2);
}

#[test]
fn budget_is_p95_plus_a_quarter_raised_to_design_and_capped_by_the_ceiling() {
    assert_eq!(feasible_budget(100, 150, 300), Some(150));
    assert_eq!(feasible_budget(120, 150, 300), Some(150));
    assert_eq!(feasible_budget(121, 150, 300), Some(152));
    assert_eq!(feasible_budget(240, 150, 300), Some(300));
    assert_eq!(feasible_budget(241, 150, 300), None);
    assert_eq!(feasible_budget(1600, 1000, 2000), Some(2000));
    assert_eq!(feasible_budget(1601, 1000, 2000), None);
}

fn pct(p50: u64, p95: u64) -> Percentiles {
    Percentiles {
        n: 40,
        min: 1,
        p50,
        p95,
        max: p95 + 10,
    }
}

fn cell(id: &str, cache: &str, p95: u64, fraction: f64, hit_tokens: u64) -> CellResult {
    CellResult {
        id: id.to_string(),
        cache: cache.to_string(),
        tail_tokens: 400,
        interleave: 1,
        n: 40,
        valid: true,
        invalid_reason: None,
        client_ttft_ms: Some(pct(p95 / 2, p95)),
        server_ttft_mean_ms: Some(1.0),
        hit_tokens_delta: hit_tokens,
        hit_request_fraction: fraction,
        mean_prompt_tokens: 400.0,
    }
}

fn good_cells() -> Vec<CellResult> {
    vec![
        cell("idle_hit_200", "hit", 60, 1.0, 5000),
        cell("idle_miss_200", "miss", 120, 0.0, 0),
        cell("idle_hit_400", "hit", 100, 1.0, 9000),
        cell("idle_miss_400", "miss", 200, 0.0, 0),
        cell("idle_hit_800", "hit", 150, 1.0, 19000),
        cell("idle_miss_800", "miss", 400, 0.0, 0),
        cell(CELL_SHARED_LOAD, "hit", 300, 1.0, 9000),
        cell(CELL_DEDICATED_LOAD, "hit", 110, 1.0, 9000),
        cell(CELL_SLOTS_2, "hit", 90, 1.0, 9000),
        cell(CELL_SLOTS_8, "hit", 90, 1.0, 9000),
    ]
}

fn good_receipt() -> Receipt {
    let cells = good_cells();
    Receipt {
        schema: RECEIPT_SCHEMA.to_string(),
        recorded_at: "2026-12-11".to_string(),
        build_id: "abc1234".to_string(),
        hardware: Hardware {
            id: "test-host-metal".into(),
            os: "macos".into(),
            arch: "aarch64".into(),
            chip: "Test Chip".into(),
            backend: "metal".into(),
        },
        model: "qwen3.5-0.8b".to_string(),
        model_snapshot: "models--Qwen--Qwen3.5-0.8B/snapshots/abc123".to_string(),
        base_pin: "Qwen/Qwen3.5-0.8B@abc123".to_string(),
        samples_per_cell: 40,
        warmup: 3,
        cache_slots_default: 2,
        cache_slots_more: 8,
        decisions: Some(decide_all(&cells).unwrap()),
        cells,
        unmeasured: vec!["cuda".into(), "cpu".into()],
    }
}

fn good_tiers(r: &Receipt, digest: &str) -> Tiers {
    let d = decide_all(&r.cells).unwrap();
    Tiers {
        schema: TIERS_SCHEMA.to_string(),
        derived_from_receipt: S1_RECEIPT_REL.to_string(),
        receipt_blake3: digest.to_string(),
        reference_hardware_id: r.hardware.id.clone(),
        reference_live_p95_ms: 100,
        reference_turn_end_p95_ms: 400,
        live_p95_ttft_ms: d.live_budget_feasible_ms,
        turn_end_p95_ttft_ms: d.turn_end_budget_feasible_ms,
        sharing_verdict: d.sharing,
        dedicated_default_endpoint: "http://127.0.0.1:11436".to_string(),
        policy: crate::mens::predict_tier_policy::embedded().1,
    }
}

fn receipt_with(edit: impl FnOnce(&mut Receipt)) -> Result<(), String> {
    let mut r = good_receipt();
    edit(&mut r);
    check_s1_receipt(&r)
}

fn cell_mut<'a>(r: &'a mut Receipt, id: &str) -> &'a mut CellResult {
    r.cells.iter_mut().find(|c| c.id == id).unwrap()
}

#[test]
fn a_good_receipt_passes_and_its_decisions_follow_its_cells() {
    let r = good_receipt();
    check_s1_receipt(&r).unwrap();
    let d = r.decisions.unwrap();
    assert_eq!(d.sharing, Sharing::Dedicated);
    assert_eq!(d.slots, 2);
    assert_eq!(d.live_budget_feasible_ms, Some(150));
    assert_eq!(d.turn_end_budget_feasible_ms, Some(1000));
}

#[test]
fn the_receipt_checker_names_what_is_wrong() {
    let cases: Vec<(&str, Box<dyn FnOnce(&mut Receipt)>)> = vec![
        (
            "invalid",
            Box::new(|r| cell_mut(r, "idle_hit_200").valid = false),
        ),
        (
            "fewer than",
            Box::new(|r| cell_mut(r, "idle_hit_200").n = 39),
        ),
        (
            "no percentiles",
            Box::new(|r| cell_mut(r, "idle_hit_200").client_ttft_ms = None),
        ),
        (
            "inconsistent",
            Box::new(|r| {
                let p = cell_mut(r, "idle_hit_200").client_ttft_ms.as_mut().unwrap();
                p.p50 = p.p95 + 1;
            }),
        ),
        ("no hardware id", Box::new(|r| r.hardware.id = " ".into())),
        ("cuda", Box::new(|r| r.unmeasured = vec!["cpu".into()])),
        ("cpu", Box::new(|r| r.unmeasured = vec!["cuda".into()])),
        (
            "expected 10",
            Box::new(|r| r.cells.retain(|c| c.id != "idle_miss_800")),
        ),
        (
            "hit fraction",
            Box::new(|r| cell_mut(r, "idle_hit_400").hit_request_fraction = 0.79),
        ),
        (
            "hit tokens",
            Box::new(|r| cell_mut(r, "idle_miss_400").hit_tokens_delta = 1),
        ),
        (
            "differs from the pin",
            Box::new(|r| r.base_pin = "Qwen/Qwen3.5-0.8B@other".into()),
        ),
        (
            "recomputed",
            Box::new(|r| r.decisions.as_mut().unwrap().slots = 8),
        ),
        (
            "recomputed",
            Box::new(|r| r.decisions.as_mut().unwrap().sharing = Sharing::Shared),
        ),
        ("no decisions", Box::new(|r| r.decisions = None)),
        ("schema", Box::new(|r| r.schema = "x".into())),
    ];
    for (needle, edit) in cases {
        let e = receipt_with(edit).unwrap_err();
        assert!(e.contains(needle), "wanted {needle:?} in {e:?}");
    }
}

#[test]
fn a_changed_cell_number_flips_the_recomputed_verdict() {
    // The recorded verdict says dedicated; make the shared cell as fast as the dedicated one.
    let e = receipt_with(|r| {
        let p = cell_mut(r, CELL_SHARED_LOAD)
            .client_ttft_ms
            .as_mut()
            .unwrap();
        p.p50 = 60;
        p.p95 = 110;
        p.max = 120;
    })
    .unwrap_err();
    assert!(e.contains("recomputed"), "{e}");
}

#[test]
fn base_pin_comes_from_the_snapshot_path() {
    assert_eq!(
        base_pin_from_snapshot("models--Qwen--Qwen3.5-0.8B/snapshots/abc123").unwrap(),
        "Qwen/Qwen3.5-0.8B@abc123"
    );
    assert_eq!(
        base_pin_from_snapshot("a/b/models--Qwen--Qwen3.5-0.8B/snapshots/abc123/").unwrap(),
        "Qwen/Qwen3.5-0.8B@abc123"
    );
    for bad in [
        "snapshots/abc",
        "models--Qwen/snapshots/abc",
        "x/y/z",
        "models--A--B/snapshots/",
    ] {
        assert!(base_pin_from_snapshot(bad).is_err(), "{bad}");
    }
}

fn tiers_with(edit: impl FnOnce(&mut Tiers)) -> Result<(), String> {
    let r = good_receipt();
    let mut t = good_tiers(&r, "digest");
    edit(&mut t);
    check_tiers(&t, &r, "digest")
}

#[test]
fn good_tiers_pass_and_a_bad_one_is_named() {
    let r = good_receipt();
    check_tiers(&good_tiers(&r, "digest"), &r, "digest").unwrap();
    let cases: Vec<(&str, Box<dyn FnOnce(&mut Tiers)>)> = vec![
        ("digest", Box::new(|t| t.receipt_blake3 = "other".into())),
        ("headroom", Box::new(|t| t.live_p95_ttft_ms = Some(124))),
        ("ceiling", Box::new(|t| t.live_p95_ttft_ms = Some(301))),
        ("ceiling", Box::new(|t| t.turn_end_p95_ttft_ms = Some(2001))),
        ("is null but", Box::new(|t| t.live_p95_ttft_ms = None)),
        (
            "sharing_verdict",
            Box::new(|t| t.sharing_verdict = Sharing::Shared),
        ),
        (
            "loopback",
            Box::new(|t| t.dedicated_default_endpoint = "http://192.168.1.5:11436".into()),
        ),
        (
            "hardware",
            Box::new(|t| t.reference_hardware_id = "elsewhere".into()),
        ),
        ("reference p95", Box::new(|t| t.reference_live_p95_ms = 99)),
        ("schema", Box::new(|t| t.schema = "x".into())),
    ];
    for (needle, edit) in cases {
        let e = tiers_with(edit).unwrap_err();
        assert!(e.contains(needle), "wanted {needle:?} in {e:?}");
    }
}

#[test]
fn a_budget_is_null_exactly_when_no_budget_can_have_the_headroom() {
    // Live p95 of 250 ms cannot leave 25 percent headroom under the 300 ms ceiling.
    let mut r = good_receipt();
    let p = cell_mut(&mut r, CELL_LIVE_GOVERNING)
        .client_ttft_ms
        .as_mut()
        .unwrap();
    p.p95 = 250;
    p.max = 260;
    r.decisions = Some(decide_all(&r.cells).unwrap());
    check_s1_receipt(&r).unwrap();
    let mut t = good_tiers(&r, "digest");
    t.reference_live_p95_ms = 250;
    assert_eq!(t.live_p95_ttft_ms, None);
    check_tiers(&t, &r, "digest").unwrap();
    t.live_p95_ttft_ms = Some(300);
    assert!(
        check_tiers(&t, &r, "digest")
            .unwrap_err()
            .contains("no budget")
    );
}

#[test]
fn the_default_endpoint_is_dedicated_unless_s1_said_shared() {
    let r = good_receipt();
    let mut t = good_tiers(&r, "d");
    t.sharing_verdict = Sharing::Dedicated;
    assert_eq!(
        default_endpoint(&t),
        DefaultEndpoint::Dedicated("http://127.0.0.1:11436".into())
    );
    t.sharing_verdict = Sharing::Shared;
    assert_eq!(default_endpoint(&t), DefaultEndpoint::Chat);
}

#[test]
fn loopback_urls_are_parsed_not_substring_matched() {
    for ok in [
        "http://127.0.0.1:11436",
        "http://localhost:1/x",
        "http://[::1]:1",
    ] {
        assert!(is_loopback_http(ok), "{ok}");
    }
    for bad in [
        "http://127.0.0.1.evil.com",
        "http://127.0.0.1@evil.com",
        "https://127.0.0.1",
        "127.0.0.1",
        "",
    ] {
        assert!(!is_loopback_http(bad), "{bad}");
    }
}

#[test]
fn the_turn_end_budget_must_exceed_the_live_budget() {
    let mut r = good_receipt();
    let p = cell_mut(&mut r, CELL_TURN_END_GOVERNING)
        .client_ttft_ms
        .as_mut()
        .unwrap();
    p.p95 = 100;
    p.max = 110;
    r.decisions = Some(decide_all(&r.cells).unwrap());
    let mut t = good_tiers(&r, "digest");
    t.reference_turn_end_p95_ms = 100;
    check_tiers(&t, &r, "digest").unwrap();
    t.live_p95_ttft_ms = Some(150);
    t.turn_end_p95_ttft_ms = Some(150);
    let e = check_tiers(&t, &r, "digest").unwrap_err();
    assert!(e.contains("not above"), "{e}");
}

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn committed_receipt() -> Receipt {
    let text = std::fs::read_to_string(root().join(S1_RECEIPT_REL)).expect("committed S1 receipt");
    serde_json::from_str(&text).expect("receipt parses")
}

fn committed_tiers_text() -> String {
    std::fs::read_to_string(root().join(TIERS_REL)).expect("committed tiers file")
}

fn committed_tiers() -> Tiers {
    serde_yaml::from_str(&committed_tiers_text()).expect("tiers parse")
}

fn committed_digest() -> String {
    file_blake3(&root().join(S1_RECEIPT_REL)).unwrap()
}

/// The committed file written to a temp dir and read back, so a check runs on a real copy.
fn receipt_copy(dir: &Path, edit: impl FnOnce(&mut Receipt)) -> (Receipt, String) {
    let mut r = committed_receipt();
    edit(&mut r);
    let path = dir.join("receipt.json");
    std::fs::write(&path, serde_json::to_string_pretty(&r).unwrap()).unwrap();
    let back = serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
    (back, file_blake3(&path).unwrap())
}

fn tiers_copy(dir: &Path, edit: impl FnOnce(&mut Tiers)) -> Tiers {
    let mut t = committed_tiers();
    edit(&mut t);
    let path = dir.join("tiers.yaml");
    std::fs::write(&path, serde_yaml::to_string(&t).unwrap()).unwrap();
    serde_yaml::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap()
}

#[test]
fn the_committed_receipt_conforms() {
    check_s1_receipt(&committed_receipt()).unwrap();
}

#[test]
fn the_committed_receipt_is_on_a_frozen_base_pin() {
    let r = committed_receipt();
    let index = load_index(&root()).unwrap();
    assert!(
        index.entries.contains_key(&r.base_pin),
        "{} has no frozen baseline",
        r.base_pin
    );
}

#[test]
fn the_committed_tiers_conform_to_the_committed_receipt() {
    check_tiers(
        &committed_tiers(),
        &committed_receipt(),
        &committed_digest(),
    )
    .unwrap();
}

#[test]
fn the_embedded_tiers_are_the_committed_file() {
    assert_eq!(embedded_tiers(), &committed_tiers());
}

#[test]
fn the_tracked_files_hold_no_home_directory_path() {
    let receipt = std::fs::read_to_string(root().join(S1_RECEIPT_REL)).unwrap();
    for text in [receipt, committed_tiers_text()] {
        assert!(!text.contains(concat!("/", "Users/")) && !text.contains(concat!("C:", "\\Users")));
    }
}

#[test]
fn an_edited_recorded_decision_in_a_receipt_copy_fails_the_receipt_check() {
    let dir = tempfile::tempdir().unwrap();
    let flipped = match committed_receipt().decisions.unwrap().sharing {
        Sharing::Dedicated => Sharing::Shared,
        Sharing::Shared => Sharing::Dedicated,
    };
    let (copy, _) = receipt_copy(dir.path(), |r| {
        r.decisions.as_mut().unwrap().sharing = flipped
    });
    let e = check_s1_receipt(&copy).unwrap_err();
    assert!(e.contains("recomputed"), "{e}");
}

#[test]
fn an_edited_cell_number_in_a_receipt_copy_fails_both_checkers() {
    let tiers = committed_tiers();
    let dedicated = committed_receipt()
        .cell(CELL_DEDICATED_LOAD)
        .unwrap()
        .client_ttft_ms
        .unwrap()
        .p95;
    // Push the shared-under-load p95 to the other side of the sharing rule.
    let to = match tiers.sharing_verdict {
        Sharing::Dedicated => 0,
        Sharing::Shared => dedicated * 10 + 10,
    };
    let dir = tempfile::tempdir().unwrap();
    let (copy, digest) = receipt_copy(dir.path(), |r| {
        let p = cell_mut(r, CELL_SHARED_LOAD)
            .client_ttft_ms
            .as_mut()
            .unwrap();
        p.min = p.min.min(to);
        p.p95 = to;
        p.p50 = p.p50.min(to);
        p.max = p.max.max(to);
    });
    assert!(
        check_s1_receipt(&copy).is_err(),
        "edited receipt still conforms"
    );
    assert!(
        check_tiers(&tiers, &copy, &digest).is_err(),
        "tiers accept an edited receipt"
    );
}

#[test]
fn a_lowered_budget_in_a_tiers_copy_fails_the_headroom_rule() {
    let r = committed_receipt();
    let dir = tempfile::tempdir().unwrap();
    let t = tiers_copy(dir.path(), |t| {
        // One millisecond under the bound the reference p95 sets.
        t.turn_end_p95_ttft_ms = Some((t.reference_turn_end_p95_ms * 5).div_ceil(4) - 1);
    });
    let e = check_tiers(&t, &r, &committed_digest()).unwrap_err();
    assert!(
        e.contains("headroom") || e.contains("no budget") || e.contains("not above"),
        "{e}"
    );
}

#[test]
fn a_changed_sharing_verdict_in_a_tiers_copy_fails() {
    let r = committed_receipt();
    let flipped = match committed_tiers().sharing_verdict {
        Sharing::Dedicated => Sharing::Shared,
        Sharing::Shared => Sharing::Dedicated,
    };
    let dir = tempfile::tempdir().unwrap();
    let t = tiers_copy(dir.path(), |t| t.sharing_verdict = flipped);
    let e = check_tiers(&t, &r, &committed_digest()).unwrap_err();
    assert!(e.contains("sharing_verdict"), "{e}");
}

#[test]
fn a_remote_default_endpoint_in_a_tiers_copy_fails() {
    let r = committed_receipt();
    let dir = tempfile::tempdir().unwrap();
    let t = tiers_copy(dir.path(), |t| {
        t.dedicated_default_endpoint = "http://203.0.113.9:11436".to_string();
    });
    assert!(
        check_tiers(&t, &r, &committed_digest())
            .unwrap_err()
            .contains("loopback")
    );
}
