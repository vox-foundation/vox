//! Milestone `v9.6` (`dogfood_v7`) corpus intelligence & deduplication pipeline (`DEDUP-01..04`, `GUARD-02..04`).
//!
//! Unifies multi-source normalization ([`ingest`]), dual-stream Vox lexical deduplication & FPS
//! cluster capping ([`structural_dedup`]), in-process 16 MiB compiler/interpreter verification
//! with anti-tautology & surface-construct scaffolding ([`harness_oracle`]), and 6-suite held-out
//! decontamination ([`decontaminate`]).

pub mod decontaminate;
pub mod harness_oracle;
pub mod ingest;
pub mod structural_dedup;

use std::path::Path;

use serde::{Deserialize, Serialize};

pub use decontaminate::{
    BorderlineAdjudicator, ConservativeQuarantineAdjudicator, ContaminationHit,
    DecontaminateThresholds, DeterministicHashedEmbedder, FourLayerDecontaminateConfig,
    FourLayerFilterReport, HeldoutFirewall, QuarantineCandidate, REL_HELDOUT_SUITES,
    REL_V118_POWERED_SUITES, SemanticEmbedder,
};
pub use harness_oracle::{
    AntiTautologyVerification, OracleVerification, ScaffoldedSnippet, extract_vox_code,
    scaffold_declaration_context, verify_with_harness, verify_with_scaffolding,
    verify_with_wrong_stub_rejection, with_oracle_stack,
};
pub use ingest::{
    CANONICAL_14_CONSTRUCTS, ConstructFloorPolicy, ConstructFloorReport, V7CorpusRow,
    check_construct_floors, check_tail_truncation, classify_construct_tags, has_balanced_braces,
    ingest_jsonl_file, normalize_jsonl_row,
};
pub use structural_dedup::{
    OriginTier, StructuralDedupConfig, StructuralDedupReport, VoxDualStream,
    canonicalize_vox_dual_stream, classify_origin_tier, deduplicate_v7_rows, exact_sorted_jaccard,
    extract_diagnostic_kind, extract_row_structural_key, logarithmic_cluster_cap, minhash_64,
};

/// End-to-end curation configuration for `dogfood_v7`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BuildV7Config {
    pub max_total_tokens: usize,
    pub dedup: StructuralDedupConfig,
    pub decontaminate: DecontaminateThresholds,
    pub floor_policy: ConstructFloorPolicy,
    pub verify_vox_compile: bool,
    pub enforce_floors: bool,
}

impl Default for BuildV7Config {
    fn default() -> Self {
        Self {
            max_total_tokens: 1850,
            dedup: StructuralDedupConfig::default(),
            decontaminate: DecontaminateThresholds::default(),
            floor_policy: ConstructFloorPolicy::default(),
            verify_vox_compile: true,
            enforce_floors: false,
        }
    }
}

/// Summary metrics produced by [`curate_dogfood_v7_rows`].
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BuildV7Report {
    pub input_rows: usize,
    pub tail_truncated_dropped: usize,
    pub dedup_report: StructuralDedupReport,
    pub oracle_dropped: usize,
    pub contaminated_dropped: usize,
    pub final_rows: usize,
    pub floor_report: ConstructFloorReport,
}

/// Deterministically interleave `<think>` (`reasoning_trace`) and `code_only` rows so every epoch
/// window sees stationary hybrid supervision (`STACK.md` §4.3 / `gen_dogfood_v5.rs`).
#[must_use]
pub fn interleave_hybrid_rows(rows: Vec<V7CorpusRow>) -> Vec<V7CorpusRow> {
    let (think_rows, code_rows): (Vec<_>, Vec<_>) = rows
        .into_iter()
        .partition(|r| r.response_mode == "reasoning_trace");
    if think_rows.is_empty() {
        return code_rows;
    }
    if code_rows.is_empty() {
        return think_rows;
    }
    let total = think_rows.len() + code_rows.len();
    let mut out = Vec::with_capacity(total);
    let (mut ti, mut ci) = (0usize, 0usize);
    for pos in 0..total {
        let want_think = ti < think_rows.len() && (pos * think_rows.len()) / total >= ti;
        if want_think {
            out.push(think_rows[ti].clone());
            ti += 1;
        } else if ci < code_rows.len() {
            out.push(code_rows[ci].clone());
            ci += 1;
        } else {
            out.push(think_rows[ti].clone());
            ti += 1;
        }
    }
    out
}

/// Curate candidate `V7CorpusRow`s through tail guard -> structural dedup -> oracle -> 6-suite firewall.
pub fn curate_dogfood_v7_rows(
    candidates: &[V7CorpusRow],
    firewall: &HeldoutFirewall,
    cfg: &BuildV7Config,
) -> anyhow::Result<(Vec<V7CorpusRow>, BuildV7Report)> {
    let mut tail_ok = Vec::with_capacity(candidates.len());
    let mut tail_truncated_dropped = 0usize;
    for row in candidates {
        if check_tail_truncation(row, cfg.max_total_tokens).is_ok() {
            tail_ok.push(row.clone());
        } else {
            tail_truncated_dropped += 1;
        }
    }

    let (deduped, dedup_report) = deduplicate_v7_rows(&tail_ok, &cfg.dedup);

    let mut verified = Vec::with_capacity(deduped.len());
    let mut oracle_dropped = 0usize;
    for row in deduped {
        let is_think_codegen = row.response_mode == "reasoning_trace"
            && !row.category.starts_with("vox_reasoning")
            && !matches!(
                row.category.as_str(),
                "reasoning_replay" | "math_replay" | "math_symbolic_replay"
            );
        let needs_vox_oracle = cfg.verify_vox_compile
            && row.lane == "vox_codegen"
            && (row.response_mode == "code_only" || is_think_codegen)
            && !matches!(
                row.category.as_str(),
                "vox_docs_qa" | "vox_docs_idiom_qa" | "reasoning_replay" | "math_symbolic_replay"
            );
        if needs_vox_oracle {
            let v = verify_with_scaffolding(
                &row.prompt,
                &row.response,
                Some(&row.category),
                row.test_harness.as_deref(),
            );
            if v.pass {
                verified.push(row);
            } else {
                oracle_dropped += 1;
            }
        } else {
            verified.push(row);
        }
    }

    let (clean, rejected) = firewall.filter_rows(&verified, &cfg.decontaminate);
    let interleaved = interleave_hybrid_rows(clean);
    let floor_report = check_construct_floors(&interleaved, &cfg.floor_policy);

    if cfg.enforce_floors && !floor_report.passed {
        anyhow::bail!(
            "dogfood_v7 construct floor check failed: {}",
            floor_report.violations.join("; ")
        );
    }

    let report = BuildV7Report {
        input_rows: candidates.len(),
        tail_truncated_dropped,
        dedup_report,
        oracle_dropped,
        contaminated_dropped: rejected.len(),
        final_rows: interleaved.len(),
        floor_report,
    };
    Ok((interleaved, report))
}

/// Write curated `V7CorpusRow`s as canonical `vox_dogfood_v1` JSONL.
pub fn write_dogfood_v7_jsonl(path: &Path, rows: &[V7CorpusRow]) -> anyhow::Result<()> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let mut buf = String::new();
    for row in rows {
        buf.push_str(&serde_json::to_string(&row.to_dogfood_v1_json())?);
        buf.push('\n');
    }
    std::fs::write(path, buf)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::corpus::mix::MixConfigSchema;
    use std::collections::BTreeMap;

    #[derive(Debug, Deserialize)]
    #[serde(deny_unknown_fields)]
    #[allow(dead_code)]
    struct PolicySchemaMirror {
        #[serde(default)]
        supervised_ratio: serde_yaml::Value,
        #[serde(default)]
        pass_at_k: PassAtKMirror,
        #[serde(default)]
        anti_stub: AntiStubMirror,
        #[serde(default)]
        collateral_damage: serde_yaml::Value,
        #[serde(default)]
        suites: BTreeMap<String, SuiteMirror>,
    }

    #[derive(Debug, Deserialize, Default)]
    #[serde(deny_unknown_fields)]
    #[allow(dead_code)]
    struct PassAtKMirror {
        min_pass_rate_at_1: f64,
        min_pass_rate_at_k: f64,
        max_regression_drop: f64,
        metrics_file: String,
        baseline_file: Option<String>,
        block: bool,
    }

    #[derive(Debug, Deserialize, Default)]
    #[serde(deny_unknown_fields)]
    #[allow(dead_code)]
    struct AntiStubMirror {
        min_pass_rate: f64,
        max_placeholder_event_rate: f64,
        max_trivial_placeholder_event_rate: f64,
        min_construct_richness_mean: f64,
        block: bool,
    }

    #[derive(Debug, Deserialize, Default)]
    #[serde(deny_unknown_fields)]
    #[allow(dead_code)]
    struct SuiteMirror {
        report_file: Option<String>,
        min_problem_count: Option<usize>,
        min_pass_rate: Option<f64>,
        min_group_pass_rate: Option<f64>,
        max_mcnemar_p: Option<f64>,
        block: bool,
        require_report: Option<bool>,
    }

    #[test]
    fn v96_eval_gates_and_mix_vox_lang_configs_are_valid_and_safe() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR"))
            .ancestors()
            .nth(2)
            .expect("workspace root");

        // 1. Verify `mens/config/eval-gates-v96-v2.yaml` parses strictly and targets 166-task v2!
        let v96_gate_raw =
            std::fs::read_to_string(root.join("mens/config/eval-gates-v96-v2.yaml")).unwrap();
        let v96_policy: PolicySchemaMirror = serde_yaml::from_str(&v96_gate_raw).unwrap();
        assert_eq!(
            v96_policy.pass_at_k.metrics_file,
            "benchmark_v2_passatk.json"
        );
        assert_eq!(
            v96_policy.pass_at_k.baseline_file.as_deref(),
            Some("baseline_v2_passatk.json")
        );
        assert!(v96_policy.pass_at_k.block);
        assert!(v96_policy.anti_stub.min_construct_richness_mean >= 0.135);
        let v2_suite = v96_policy.suites.get("heldout_bench_v2").expect("v2 suite");
        assert_eq!(v2_suite.min_problem_count, Some(166));

        // 2. Verify `mens/config/mix-vox-lang.yaml` cannot silently collapse to 98% docs prose!
        let mix_cfg = MixConfigSchema::load(&root.join("mens/config/mix-vox-lang.yaml")).unwrap();
        assert!(!mix_cfg.include_lanes.is_empty());
        assert!(
            mix_cfg
                .sources
                .iter()
                .any(|s| !s.optional && !s.path.ends_with("docs.jsonl")),
            "mix-vox-lang.yaml must require at least one primary code source (optional: false)"
        );
        let docs_src = mix_cfg
            .sources
            .iter()
            .find(|s| s.path.ends_with("docs.jsonl"))
            .expect("docs.jsonl entry");
        assert!(
            docs_src.optional,
            "docs.jsonl must remain optional so missing primary code fails closed instead"
        );
        assert!(
            docs_src.max_lines.unwrap_or(usize::MAX) <= 80,
            "docs.jsonl must be capped at <= 80 lines to prevent 98% docs-prose fallback"
        );
    }

    #[test]
    fn curate_dogfood_v7_rows_pipeline_end_to_end() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR"))
            .ancestors()
            .nth(2)
            .expect("workspace root");
        let fw = HeldoutFirewall::load_all_six(root).unwrap();

        let mut cands = Vec::new();
        for idx in 0..16 {
            let line = serde_json::json!({
                "id": format!("clone_{idx}"),
                "prompt": format!("Implement scale_{idx}(x: int) multiplying by {}", idx + 2),
                "response": format!("fn scale_{idx}(x: int) to int {{\n    return x * {}\n}}", idx + 2),
                "category": "function",
                "origin": "v94_synth_exec_verified",
            })
            .to_string();
            cands.push(
                normalize_jsonl_row(&line, "v94_synth_exec_verified")
                    .unwrap()
                    .unwrap(),
            );
        }
        // Broken syntax row (dropped by oracle) + truncated <think> row (dropped by tail guard)
        cands.push(
            normalize_jsonl_row(
                r#"{"id":"bad_compile","prompt":"Write f","response":"fn f( to int { return 1 }","origin":"synthetic"}"#,
                "synthetic",
            )
            .unwrap()
            .unwrap(),
        );
        cands.push(
            normalize_jsonl_row(
                r#"{"id":"bad_think","prompt":"Trace","response":"<think>\nunclosed","response_mode":"reasoning_trace","origin":"synthetic"}"#,
                "synthetic",
            )
            .unwrap()
            .unwrap(),
        );
        // Valid <think> row
        cands.push(
            normalize_jsonl_row(
                r#"{"id":"ok_think","prompt":"Trace main:\n```vox\nfn main() to int { return 9 }\n```","response":"<think>\nEvaluate main() -> 9.\n</think>\n\n9","category":"vox_reasoning_state_trace","origin":"synthetic"}"#,
                "synthetic",
            )
            .unwrap()
            .unwrap(),
        );

        let (curated, report) =
            curate_dogfood_v7_rows(&cands, &fw, &BuildV7Config::default()).unwrap();
        assert_eq!(report.tail_truncated_dropped, 1);
        assert_eq!(report.oracle_dropped, 1);
        // 16 clones -> capped to min(4, 1 + log2(16)) = 4 + 1 <think> row = 5 final rows!
        assert_eq!(curated.len(), 5);
    }
}
