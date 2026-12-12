use super::*;
use crate::mens::attempt_ledger::{
    self, ManifestSnapshot,
    tests::{entry, workspace},
};
use crate::mens::attempt_run::StatsFacts;

fn v2_stats(truncated: u64, encoded: u64) -> StatsFacts {
    StatsFacts {
        schema: Some("vox_mens_training_skip_stats_v2".into()),
        truncated_rows: Some(truncated),
        prompt_trimmed_rows: Some(0),
        rows_encoded: Some(encoded),
        skip_curriculum: Some(3),
        ..Default::default()
    }
}

fn v1_stats() -> StatsFacts {
    StatsFacts {
        schema: Some("vox_mens_training_skip_stats_v1".into()),
        skip_curriculum: Some(239),
        ..Default::default()
    }
}

fn finished(alpha: f64, rslora: Option<bool>, stats: StatsFacts) -> RunFacts {
    RunFacts {
        status: "trained".into(),
        consistent: true,
        manifest: ManifestSnapshot {
            lora_rank: Some(16),
            lora_alpha: Some(alpha),
            use_rslora: rslora,
            ..Default::default()
        },
        stats,
        ..Default::default()
    }
}

fn sibling(size: &str, alpha: f64, rslora: bool) -> SiblingScale {
    SiblingScale {
        size: size.into(),
        lora_alpha: Some(alpha),
        use_rslora: Some(rslora),
        effective_scale: Some(effective_scale(16, alpha, rslora)),
    }
}

fn four_plain_siblings() -> Vec<SiblingScale> {
    ["0.8B", "2B", "4B", "9B"]
        .iter()
        .map(|s| sibling(s, 16.0, false))
        .collect()
}

fn has(p: &PreflightSnapshot, flag: &str) -> bool {
    p.flags.iter().any(|f| f == flag)
}

#[test]
fn a_capped_run_is_incomplete_and_not_clean() {
    let facts = RunFacts {
        status: "capped".into(),
        capped: true,
        consistent: true,
        optimizer_steps: Some(44),
        planned_optimizer_steps: Some(319),
        stats: v2_stats(0, 1000),
        ..finished(16.0, Some(false), v2_stats(0, 1000))
    };
    let p = post_run_preflight(&facts, &four_plain_siblings());
    assert!(!p.complete && !p.clean && p.capped);
    assert!(has(&p, "incomplete_capped"));
    let line = summary_line(&p);
    assert!(line.starts_with("INCOMPLETE"), "{line}");
    assert!(line.contains("44 of 319"), "{line}");
    // Capped on its own, whatever the record status says, is never complete.
    let only_capped = RunFacts {
        capped: true,
        ..finished(16.0, Some(false), v2_stats(0, 1000))
    };
    let p = post_run_preflight(&only_capped, &four_plain_siblings());
    assert!(!p.complete && !p.clean, "{p:?}");
}

#[test]
fn truncation_is_unknown_for_v1_stats_never_zero() {
    let p = post_run_preflight(
        &finished(16.0, Some(false), v1_stats()),
        &four_plain_siblings(),
    );
    let t = &p.details["truncation"];
    assert_eq!(t["state"], "unknown");
    assert!(t["reason"].as_str().is_some_and(|r| r.contains("v1")));
    assert!(
        t.get("truncated_rows").is_none(),
        "no counter is invented: {t}"
    );
    assert!(has(&p, "truncation_unknown") && p.complete && !p.clean);
    // No stats file at all is the same.
    let none = post_run_preflight(&finished(16.0, Some(false), StatsFacts::default()), &[]);
    assert_eq!(none.details["truncation"]["state"], "unknown");
}

#[test]
fn truncation_is_known_and_rate_checked_for_v2_stats() {
    let ok = post_run_preflight(
        &finished(16.0, Some(false), v2_stats(2, 1000)),
        &four_plain_siblings(),
    );
    assert_eq!(ok.details["truncation"]["state"], "known");
    assert_eq!(ok.details["truncation"]["truncated_rate"], 0.002);
    assert!(ok.clean && !has(&ok, "truncation_unknown") && !has(&ok, "truncation_high"));
    let bad = post_run_preflight(
        &finished(16.0, Some(false), v2_stats(60, 1000)),
        &four_plain_siblings(),
    );
    assert!(has(&bad, "truncation_high") && !bad.clean);
    // A known zero is a real zero, distinct from unknown.
    let zero = post_run_preflight(
        &finished(16.0, Some(false), v2_stats(0, 1000)),
        &four_plain_siblings(),
    );
    assert_eq!(zero.details["truncation"]["truncated_rows"], 0);
}

#[test]
fn effective_scale_formula_values() {
    assert_eq!(effective_scale(16, 16.0, false), 1.0);
    assert_eq!(effective_scale(16, 8.0, true), 2.0);
    assert_eq!(effective_scale(16, 8.0, false), 0.5);
}

#[test]
fn the_27b_alpha_8_with_rslora_reads_as_raw_lower_effective_higher() {
    let p = post_run_preflight(
        &finished(8.0, Some(true), v2_stats(0, 1000)),
        &four_plain_siblings(),
    );
    for flag in [
        "scale_raw_alpha_lower",
        "scale_effective_higher",
        "scale_direction_disagrees",
    ] {
        assert!(has(&p, flag), "{flag} missing from {:?}", p.flags);
    }
    let s = &p.details["scale"];
    assert_eq!(
        (
            s["effective_scale"].as_f64(),
            s["sibling_median_effective"].as_f64()
        ),
        (Some(2.0), Some(1.0))
    );
    assert_eq!(s["formula_status"], "unverified_in_trainer");
    assert!(!p.clean);
}

#[test]
fn raw_alpha_is_never_compared_alone() {
    let lower = post_run_preflight(
        &finished(8.0, Some(false), v2_stats(0, 100)),
        &four_plain_siblings(),
    );
    assert!(has(&lower, "scale_raw_alpha_lower") && has(&lower, "scale_effective_lower"));
    assert!(!has(&lower, "scale_direction_disagrees"));
    let same_alpha = post_run_preflight(
        &finished(16.0, Some(true), v2_stats(0, 100)),
        &four_plain_siblings(),
    );
    assert!(
        !has(&same_alpha, "scale_raw_alpha_lower") && !has(&same_alpha, "scale_raw_alpha_higher")
    );
    assert!(has(&same_alpha, "scale_effective_higher"));
}

#[test]
fn unknown_use_rslora_is_scale_unverified() {
    let p = post_run_preflight(
        &finished(8.0, None, v2_stats(0, 100)),
        &four_plain_siblings(),
    );
    assert!(has(&p, "scale_unverified") && p.details["scale"]["effective_scale"].is_null());
    assert!(!p.flags.iter().any(|f| f.starts_with("scale_raw")
        || f.starts_with("scale_effective")
        || f == "scale_direction_disagrees"));
    // A lone cell has no siblings: unverified, but it does not block clean.
    let lone = post_run_preflight(&finished(16.0, Some(false), v2_stats(0, 100)), &[]);
    assert!(has(&lone, "scale_unverified") && lone.clean);
}

#[test]
fn sibling_scales_read_other_cells_of_the_same_spoke() {
    let ws = workspace();
    let put = |size: &str, rank, alpha, rslora| {
        let mut e = entry(Kind::Capped);
        e.manifest = Some(ManifestSnapshot {
            lora_rank: Some(rank),
            lora_alpha: Some(alpha),
            use_rslora: Some(rslora),
            ..Default::default()
        });
        attempt_ledger::append(ws.path(), "harness", size, e).unwrap();
    };
    put("2B", 16, 16.0, false);
    put("4B", 16, 8.0, true);
    put("27B", 16, 8.0, true);
    // An unreadable cell is skipped.
    let bad = attempt_ledger::ledger_path(ws.path(), "harness", "9B").unwrap();
    std::fs::create_dir_all(bad.parent().unwrap()).unwrap();
    std::fs::write(bad, "not json").unwrap();
    let got = sibling_scales(ws.path(), "harness", "27B");
    let sizes: Vec<&str> = got.iter().map(|s| s.size.as_str()).collect();
    assert_eq!(sizes, ["2B", "4B"]);
    assert_eq!(got[0].effective_scale, Some(1.0));
    assert_eq!(got[1].effective_scale, Some(2.0));
}

fn preflight_file(dir: &Path, body: &Value) -> PathBuf {
    let p = dir.join("training-preflight.json");
    std::fs::write(&p, body.to_string()).unwrap();
    p
}

use std::path::PathBuf;

#[test]
fn merge_post_run_keeps_the_three_required_keys() {
    let dir = tempfile::tempdir().unwrap();
    let required = json!({"schema_version": "vox.mens.preflight.v0", "contract_digest": "d", "execution_kernel": "qlora"});
    let path = preflight_file(dir.path(), &required);
    let snap = post_run_preflight(&finished(16.0, Some(false), v2_stats(0, 10)), &[]);
    merge_post_run(dir.path(), &snap).unwrap();
    let first: Value = serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
    for k in ["schema_version", "contract_digest", "execution_kernel"] {
        assert_eq!(first[k], required[k]);
    }
    assert_eq!(first["post_run"]["run_status"], "trained");
    // Merging again replaces post_run.
    let capped = RunFacts {
        capped: true,
        ..finished(16.0, Some(false), v2_stats(0, 10))
    };
    merge_post_run(dir.path(), &post_run_preflight(&capped, &[])).unwrap();
    let second: Value = serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
    assert_eq!(second["post_run"]["capped"], true);
    assert_eq!(second.as_object().unwrap().len(), 4);
}

#[test]
fn merge_post_run_refuses_a_bad_file_and_leaves_it_alone() {
    let snap = post_run_preflight(&finished(16.0, Some(false), v2_stats(0, 10)), &[]);
    let missing_key = tempfile::tempdir().unwrap();
    let body = json!({"schema_version": "vox.mens.preflight.v0", "execution_kernel": "qlora"});
    let p = preflight_file(missing_key.path(), &body);
    let before = std::fs::read(&p).unwrap();
    assert!(merge_post_run(missing_key.path(), &snap).is_err());
    assert_eq!(std::fs::read(&p).unwrap(), before);

    let array = tempfile::tempdir().unwrap();
    let p = preflight_file(array.path(), &json!([1, 2]));
    let before = std::fs::read(&p).unwrap();
    assert!(merge_post_run(array.path(), &snap).is_err());
    assert_eq!(std::fs::read(&p).unwrap(), before);

    // Never creates the file.
    let empty = tempfile::tempdir().unwrap();
    assert!(merge_post_run(empty.path(), &snap).is_err());
    assert!(!empty.path().join("training-preflight.json").exists());
}
