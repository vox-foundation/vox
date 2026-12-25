//! End-to-end `dogfood_v7` corpus builder, 15-category & construct-stratified balancer,
//! staged `v7_*.jsonl` emitter, `mens/config/mix.yaml` runner, and provenance verifier (`GAP-01..04`).

#[path = "build_v7_output.rs"]
mod build_v7_output;

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result, bail};
use clap::Args;
use vox_corpus::corpus::v7::{
    BuildV7Config, HeldoutFirewall, V7CorpusRow, check_construct_floors, check_tail_truncation,
    classify_construct_tags, curate_dogfood_v7_rows, extract_vox_code, ingest_jsonl_file,
    interleave_hybrid_rows, scaffold_declaration_context, verify_with_scaffolding,
};

use super::gapfill_seeds::{
    generate_real_funnel_repairs, generate_verified_math_replay, generate_verified_vox_traces,
    load_distinct_gapfill_seeds,
};

/// Canonical 15 `dogfood_v7` categories and their `(code_only_target, think_target)` quotas (`FEATURES.md` §4.2).
pub const V7_CATEGORY_QUOTAS: [(&str, usize, usize); 15] = [
    ("function_idioms", 95, 20),
    ("algorithm", 130, 40),
    ("data_structures", 120, 30),
    ("string_parsing", 120, 30),
    ("matrix_grid", 100, 20),
    ("adt_match", 145, 25),
    ("state_machine", 145, 35),
    ("endpoint_handler", 140, 0),
    ("workflow_actor_mcp", 110, 0),
    ("ui_fullstack", 100, 0),
    ("multi_construct_file", 100, 0),
    ("error_correction", 200, 0),
    ("vox_docs_idiom_qa", 65, 0),
    ("vox_reasoning_trace", 0, 130),
    ("math_symbolic_replay", 0, 170),
];

#[derive(Args, Debug, Clone)]
pub struct BuildV7Args {
    #[arg(long, default_value = "target/dogfood_v7/train.jsonl")]
    pub output: PathBuf,
    #[arg(long, default_value = "target/dogfood_v7/v7_stats.json")]
    pub stats_output: PathBuf,
    #[arg(
        long,
        default_value = "contracts/reports/mens-corpus-v7-provenance.json"
    )]
    pub provenance_output: PathBuf,
    #[arg(long, default_value = "mens/config/mix.yaml")]
    pub mix_config: PathBuf,
    #[arg(long)]
    pub audit_only: bool,
    #[arg(long, default_value_t = true)]
    pub strict: bool,
}

#[must_use]
pub fn map_to_canonical_v7_category(row: &V7CorpusRow) -> &'static str {
    let cat = row.category.trim().to_ascii_lowercase();
    let fam = row.task_family.trim().to_ascii_lowercase();

    if matches!(
        cat.as_str(),
        "reasoning_replay" | "math_replay" | "math_symbolic_replay"
    ) {
        return "math_symbolic_replay";
    }
    if cat.starts_with("vox_reasoning") {
        return "vox_reasoning_trace";
    }
    if cat == "error_correction" || fam == "error_correction" || cat.ends_with("_error_fix") {
        return "error_correction";
    }
    if cat == "vox_docs_qa" || cat == "vox_docs_idiom_qa" {
        return "vox_docs_idiom_qa";
    }
    for exact in [
        ("function_idioms", "function_idioms"),
        ("algorithm", "algorithm"),
        ("list_window", "algorithm"),
        ("math_modular", "algorithm"),
        ("sorting_intervals", "algorithm"),
        ("data_structures", "data_structures"),
        ("string_parsing", "string_parsing"),
        ("matrix_grid", "matrix_grid"),
        ("adt_match", "adt_match"),
        ("state_machine", "state_machine"),
        ("endpoint_handler", "endpoint_handler"),
        ("workflow_actor_mcp", "workflow_actor_mcp"),
        ("ui_fullstack", "ui_fullstack"),
        ("multi_construct_file", "multi_construct_file"),
        ("multi_fn_module", "multi_construct_file"),
    ] {
        if cat == exact.0 {
            return exact.1;
        }
    }

    let has = |t: &str| row.construct_tags.iter().any(|x| x == t);
    let non_fn_tags = row
        .construct_tags
        .iter()
        .filter(|t| t.as_str() != "fn")
        .count();
    if cat == "vox_module_verified" && non_fn_tags >= 2 {
        return "multi_construct_file";
    }
    if has("workflow") || has("actor") || has("mcp_tool") {
        return "workflow_actor_mcp";
    }
    if has("page") || has("component") || (has("table") && !has("query") && !has("mutation")) {
        return "ui_fullstack";
    }
    if has("action") || has("query") || has("mutation") {
        return "endpoint_handler";
    }
    if has("state_machine") {
        return "state_machine";
    }
    if has("adt_match") || cat == "type" {
        return "adt_match";
    }
    if has("test") && non_fn_tags >= 1 {
        return "multi_construct_file";
    }
    "function_idioms"
}

fn sanitize_legacy_row(mut row: V7CorpusRow) -> Option<V7CorpusRow> {
    if row.lane == "vox_rust_expert_cross" || row.lane == "vox_speech" {
        return None;
    }
    if row.category == "vox_docs_qa" || row.category == "vox_docs_idiom_qa" {
        let blocks = vox_corpus::corpus::v7::ingest::extract_fenced_vox_blocks(&row.response);
        let code = blocks.last()?;
        if !verify_with_scaffolding(&row.prompt, code, Some("function"), None).pass {
            return None;
        }
        row.lane = "vox_docs_qa".to_string();
        row.category = "vox_docs_idiom_qa".to_string();
        row.construct_tags =
            classify_construct_tags(&row.category, &row.task_family, &row.prompt, code);
        return Some(row);
    }
    if row.response_mode == "code_only" && row.lane == "vox_codegen" {
        let extracted = extract_vox_code(&row.response);
        if row.response.trim_start().starts_with('{') && !extracted.is_empty() {
            row.response = extracted;
        }
        let scaff = scaffold_declaration_context(&row.prompt, &row.response, Some(&row.category));
        if scaff.used_scaffolding
            && scaff.synthesized_stub_fns == 0
            && !row.prompt.contains("The file already defines:")
        {
            row.response = scaff.combined_source;
        }
    }
    let mapped = map_to_canonical_v7_category(&row);
    row.category = mapped.to_string();
    row.construct_tags =
        classify_construct_tags(&row.category, &row.task_family, &row.prompt, &row.response);
    Some(row)
}

pub(crate) fn collect_existing_candidates(root: &Path) -> Result<Vec<V7CorpusRow>> {
    let mut all = Vec::new();
    let sources = [
        ("mens/data/verified_vox_codegen_v2.jsonl", "verified_v2"),
        (
            "mens/data/mix_sources/mit_teacher_gapfill_v96.jsonl",
            "mit_teacher_gapfill_v96",
        ),
        (
            "mens/data/mix_sources/v7_teacher_repairs.jsonl",
            "vox.repair_trace",
        ),
        (
            "mens/data/mix_sources/mit_teacher_rft_v94.jsonl",
            "mit_teacher_rft_v94",
        ),
        ("target/dogfood_v5/train.jsonl", "dogfood_v5"),
        ("target/dogfood_v4/train.jsonl", "dogfood_v4"),
        ("mens/data/train_full_backup.jsonl", "train_full_backup"),
        ("mens/data/validated.clean.jsonl", "validated_clean"),
    ];
    for (rel, orig) in sources {
        let p = root.join(rel);
        if !p.is_file() {
            continue;
        }
        for row in ingest_jsonl_file(&p, orig)? {
            if matches!(
                row.category.as_str(),
                "reasoning_replay" | "math_replay" | "math_symbolic_replay"
            ) {
                continue;
            }
            if orig == "dogfood_v4" && row.response_mode == "reasoning_trace" {
                continue;
            }
            if let Some(clean) = sanitize_legacy_row(row) {
                all.push(clean);
            }
        }
    }

    let docs_path = root.join("mens/data/mix_sources/docs.jsonl");
    if docs_path.is_file() {
        let mut docs_kept = 0usize;
        for mut row in ingest_jsonl_file(&docs_path, "human")? {
            if docs_kept >= 120 {
                break;
            }
            row.category = "vox_docs_idiom_qa".to_string();
            if let Some(clean) = sanitize_legacy_row(row) {
                all.push(clean);
                docs_kept += 1;
            }
        }
    }

    let legacy_train = root.join("mens/data/train.jsonl");
    if legacy_train.is_file() {
        for row in ingest_jsonl_file(&legacy_train, "legacy_train")? {
            let cat = row.category.as_str();
            let interesting = matches!(
                cat,
                "error_correction"
                    | "action"
                    | "workflow"
                    | "actor"
                    | "page"
                    | "component"
                    | "query"
                    | "mutation"
                    | "table"
                    | "mcp_tool"
                    | "test"
            );
            if !interesting
                || (cat == "error_correction" && row.prompt.contains("Invalid keyword 'fun'"))
            {
                continue;
            }
            if let Some(clean) = sanitize_legacy_row(row) {
                all.push(clean);
            }
        }
    }
    Ok(all)
}

fn origin_priority(row: &V7CorpusRow) -> u8 {
    match row.origin.as_str() {
        "human"
        | "repo_source_pool"
        | "humaneval_vox_training_eligible"
        | "reasoning_replay"
        | "math_symbolic_replay" => 6,
        "mit_teacher_gapfill_v96" | "vox.repair_trace" | "dogfood_v5" => 5,
        "v96_think_vox_bridge" | "v96_verified_gapfill" | "v96_verified_trace" => 4,
        "mit_teacher_rft_v94" | "dogfood_v4" => 3,
        "v94_synth_exec_verified" => 1,
        _ => 2,
    }
}

fn rebalance_to_quotas(rows: Vec<V7CorpusRow>) -> Vec<V7CorpusRow> {
    let mut buckets: BTreeMap<(String, bool), Vec<V7CorpusRow>> = BTreeMap::new();
    for r in rows {
        let is_think = r.response_mode == "reasoning_trace";
        if is_think {
            if matches!(
                r.category.as_str(),
                "vox_reasoning_trace" | "math_symbolic_replay"
            ) && r.total_tokens_est() > 920
            {
                continue;
            }
            if r.category != "vox_reasoning_trace"
                && r.category != "math_symbolic_replay"
                && r.think_tokens_est > 384
            {
                continue;
            }
        }
        buckets
            .entry((r.category.clone(), is_think))
            .or_default()
            .push(r);
    }

    let mut selected = Vec::with_capacity(2250);
    for (cat, code_quota, think_quota) in V7_CATEGORY_QUOTAS {
        for (is_think, quota) in [(false, code_quota), (true, think_quota)] {
            if quota == 0 {
                continue;
            }
            let Some(mut pool) = buckets.remove(&(cat.to_string(), is_think)) else {
                continue;
            };
            pool.sort_by_key(|r| {
                (
                    std::cmp::Reverse(origin_priority(r)),
                    std::cmp::Reverse(r.construct_tags.len()),
                    r.id.clone(),
                )
            });

            if cat == "workflow_actor_mcp" && !is_think {
                let mut picked = Vec::with_capacity(quota);
                let mut used = vec![false; pool.len()];
                for (sub_tag, sub_cap) in [("workflow", 56usize), ("actor", 32), ("mcp_tool", 22)] {
                    let mut cnt = 0usize;
                    for (i, r) in pool.iter().enumerate() {
                        if picked.len() >= quota || cnt >= sub_cap {
                            break;
                        }
                        if !used[i] && r.construct_tags.iter().any(|t| t == sub_tag) {
                            used[i] = true;
                            picked.push(r.clone());
                            cnt += 1;
                        }
                    }
                }
                for (i, r) in pool.into_iter().enumerate() {
                    if picked.len() >= quota {
                        break;
                    }
                    if !used[i] {
                        picked.push(r);
                    }
                }
                selected.extend(picked);
                continue;
            }

            selected.extend(pool.into_iter().take(quota));
        }
    }
    interleave_hybrid_rows(selected)
}

pub async fn run_build_v7(args: BuildV7Args) -> Result<()> {
    let root =
        vox_corpus::training::contract::find_workspace_root().unwrap_or_else(|| PathBuf::from("."));
    let firewall = HeldoutFirewall::load_all_six(&root).context("load 6-suite heldout firewall")?;

    let mut candidates = collect_existing_candidates(&root)?;
    let existing_raw_count = candidates.len();

    candidates.extend(generate_real_funnel_repairs(&candidates, 90));
    candidates.extend(generate_verified_vox_traces(108));
    candidates.extend(generate_verified_math_replay(198));
    for seed in load_distinct_gapfill_seeds() {
        candidates.push(seed.to_v7_row(seed.emit_think_bridge)?);
    }

    let cfg = BuildV7Config {
        enforce_floors: false,
        ..Default::default()
    };
    let (deduped_clean, curate_report) = curate_dogfood_v7_rows(&candidates, &firewall, &cfg)?;
    let balanced = rebalance_to_quotas(deduped_clean.clone());
    let final_floors = check_construct_floors(&balanced, &cfg.floor_policy);

    let mut by_cat_code: BTreeMap<String, usize> = BTreeMap::new();
    let mut by_cat_think: BTreeMap<String, usize> = BTreeMap::new();
    for r in &balanced {
        if r.response_mode == "reasoning_trace" {
            *by_cat_think.entry(r.category.clone()).or_default() += 1;
        } else {
            *by_cat_code.entry(r.category.clone()).or_default() += 1;
        }
    }

    println!(
        "=== dogfood_v7 Curation Summary ===\n  existing_raw={} total_candidates={} post_dedup_clean={} balanced_final={}",
        existing_raw_count,
        curate_report.input_rows,
        deduped_clean.len(),
        balanced.len()
    );
    for (cat, cq, tq) in V7_CATEGORY_QUOTAS {
        let ca = by_cat_code.get(cat).copied().unwrap_or(0);
        let ta = by_cat_think.get(cat).copied().unwrap_or(0);
        println!(
            "  [{cat:<22}] code={ca:>3}/{cq:<3}  think={ta:>3}/{tq:<3}  total={:>3}/{}",
            ca + ta,
            cq + tq
        );
    }
    println!(
        "  construct_richness_mean={:.4} floors_passed={} violations={:?}",
        final_floors.construct_richness_mean, final_floors.passed, final_floors.violations
    );
    for (k, v) in &final_floors.construct_counts {
        let req = cfg.floor_policy.floors.get(k).copied().unwrap_or(0);
        println!("    construct {k:<18}: {v:>4} (floor {req})");
    }

    if args.audit_only {
        return Ok(());
    }

    if args.strict {
        if !(2000..=2400).contains(&balanced.len()) {
            bail!(
                "dogfood_v7 final row count {} outside required 2000..=2400 band",
                balanced.len()
            );
        }
        if !final_floors.passed {
            bail!(
                "dogfood_v7 construct floor check failed: {}",
                final_floors.violations.join("; ")
            );
        }
        for r in &balanced {
            if let Err(e) = check_tail_truncation(r, cfg.max_total_tokens) {
                bail!("tail truncation violation in final corpus: {e}");
            }
        }
    }

    build_v7_output::write_staged_lanes_and_outputs(
        &root,
        &args,
        &balanced,
        &curate_report,
        &final_floors,
    )
}

#[cfg(test)]
mod tests {
    use serde_json::Value;
    use vox_corpus::corpus::mix::MixConfigSchema;
    use vox_corpus::corpus::v7::{
        ConstructFloorPolicy, DecontaminateThresholds, REL_HELDOUT_SUITES,
    };

    use super::*;
    use crate::commands::mens::eval_gate::leakage::assert_no_multi_suite_leakage;

    #[test]
    fn rebalance_keeps_think_plus_math_replay_share_at_22_to_26_percent() {
        let mk = |cat: &str, think: bool, n: usize| V7CorpusRow {
            id: format!("{cat}-{think}-{n}"),
            category: cat.to_string(),
            origin: "human".to_string(),
            response_mode: if think {
                "reasoning_trace"
            } else {
                "code_only"
            }
            .to_string(),
            lane: "l".to_string(),
            task_family: cat.to_string(),
            source: "s".to_string(),
            prompt: "p".to_string(),
            response: "r".to_string(),
            think_tokens_est: 10,
            construct_tags: vec![],
            rating: 5,
            difficulty: None,
            mix_weight: 1.0,
            test_harness: None,
            training_eligible: true,
        };
        // Oversupply every bucket so the quotas, not supply, decide the mix.
        let rows: Vec<V7CorpusRow> = V7_CATEGORY_QUOTAS
            .iter()
            .flat_map(|(cat, _, _)| {
                (0..400).flat_map(move |n| [false, true].map(move |t| (*cat, t, n)))
            })
            .map(|(cat, t, n)| mk(cat, t, n))
            .collect();
        let out = rebalance_to_quotas(rows);
        let think = out
            .iter()
            .filter(|r| r.response_mode == "reasoning_trace")
            .count();
        let share = think as f64 / out.len() as f64;
        assert!(
            (0.22..=0.26).contains(&share),
            "think+replay share {share:.3} of {}",
            out.len()
        );
        let replay = out
            .iter()
            .filter(|r| {
                matches!(
                    r.category.as_str(),
                    "vox_reasoning_trace" | "math_symbolic_replay"
                )
            })
            .count();
        assert_eq!(replay, 300);
    }

    #[test]
    fn dogfood_v7_and_provenance_satisfy_all_v96_phase_566_contracts() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR"))
            .ancestors()
            .nth(2)
            .expect("workspace root");
        let v7_path = root.join("target/dogfood_v7/train.jsonl");
        let mixed_path = root.join("target/dogfood/train_mixed.jsonl");
        let stats_path = root.join("target/dogfood_v7/v7_stats.json");
        let prov_path = root.join("contracts/reports/mens-corpus-v7-provenance.json");

        assert!(prov_path.is_file(), "missing {}", prov_path.display());

        // 1. Verify mix.yaml hygiene (`dedup: true`, `seed: 96`, excludes `vox_rust_expert_cross`).
        let mix_cfg = MixConfigSchema::load(&root.join("mens/config/mix.yaml")).unwrap();
        assert!(mix_cfg.dedup);
        assert_eq!(mix_cfg.seed, 96);
        assert!(
            mix_cfg
                .exclude_lanes
                .iter()
                .any(|l| l == "vox_rust_expert_cross")
        );

        // 2. Verify committed provenance report contracts (runs on clean CI checkouts too).
        let prov: Value =
            serde_json::from_str(&std::fs::read_to_string(&prov_path).unwrap()).unwrap();
        let total_rows = prov["final_stats"]["total_rows"].as_u64().unwrap() as usize;
        assert!(
            (2000..=2400).contains(&total_rows),
            "rows {total_rows} outside 2000..=2400"
        );
        assert_eq!(prov["final_stats"]["tail_truncated_rows"].as_u64(), Some(0));
        assert_eq!(
            prov["final_stats"]["construct_floors_passed"].as_bool(),
            Some(true)
        );
        assert!(
            prov["final_stats"]["construct_richness_mean"]
                .as_f64()
                .unwrap()
                >= 0.150
        );
        let char_red = prov["final_stats"]["vs_dogfood_v6"]["prompt_response_char_reduction_pct"]
            .as_f64()
            .unwrap();
        let byte_red = prov["final_stats"]["vs_dogfood_v6"]["jsonl_byte_reduction_pct"]
            .as_f64()
            .unwrap();
        assert!(char_red >= 35.0, "char reduction {char_red:.2}% < 35%");
        assert!(byte_red >= 35.0, "byte reduction {byte_red:.2}% < 35%");
        assert_eq!(prov["decontamination"]["leaked_rows"].as_u64(), Some(0));
        assert_eq!(
            prov["decontamination"]["heldout_firewall_6_suites_passed"].as_bool(),
            Some(true)
        );
        assert_eq!(
            prov["decontamination"]["eval_gate_multi_suite_leakage_passed"].as_bool(),
            Some(true)
        );

        let fw = HeldoutFirewall::load_all_six(root).unwrap();

        // 3. When gitignored `target/dogfood_v7` & `target/dogfood` files are materialized locally,
        //    additionally verify live BLAKE3 hashes, row-level floors, and 6-suite zero leakage!
        if v7_path.is_file() && mixed_path.is_file() {
            assert!(stats_path.is_file(), "missing {}", stats_path.display());
            let rows = ingest_jsonl_file(&v7_path, "dogfood_v7").unwrap();
            assert_eq!(rows.len(), total_rows);
            for r in &rows {
                assert_ne!(r.lane, "vox_rust_expert_cross");
                assert_ne!(r.lane, "vox_speech");
                check_tail_truncation(r, 1850).expect("zero tail-truncated rows");
            }
            let floors = check_construct_floors(&rows, &ConstructFloorPolicy::default());
            assert!(
                floors.passed,
                "construct floor violations: {:?}",
                floors.violations
            );
            assert!(floors.construct_richness_mean >= 0.150);

            let actual_blake3 = vox_crypto::hash_fast_hex(&std::fs::read(&v7_path).unwrap());
            assert_eq!(
                prov["train_jsonl_blake3"].as_str(),
                Some(actual_blake3.as_str())
            );

            let (_, leaked) = fw.filter_rows(&rows, &DecontaminateThresholds::default());
            assert!(
                leaked.is_empty(),
                "HeldoutFirewall caught {} leaks",
                leaked.len()
            );

            let suite_paths: Vec<(&str, PathBuf)> = REL_HELDOUT_SUITES
                .iter()
                .map(|&(n, rel)| (n, root.join(rel)))
                .collect();
            let suite_refs: Vec<(&str, &Path)> =
                suite_paths.iter().map(|(n, p)| (*n, p.as_path())).collect();
            assert_no_multi_suite_leakage(
                &suite_refs,
                &[],
                &[v7_path.as_path(), mixed_path.as_path()],
            )
            .unwrap();
        }
    }
}
