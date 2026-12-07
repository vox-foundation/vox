//! Rust spoke mix builder (`v10.3`): combines on-policy RFT SFT rows, base-greedy
//! anchors (`data_slice="anchor"`), and ORPO `(chosen, rejected)` triples with full
//! held-out firewall checks and exact HF tokenizer length verification (`0` truncation).

use std::collections::{BTreeMap, HashSet};
use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};

use anyhow::{Context, Result};
use clap::Args;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use vox_corpus::corpus::rust_bench::extract_candidate_code;
use vox_corpus::corpus::rust_v98_exec::RUST_V98_SYSTEM_PROMPT;
use vox_corpus::corpus::v7::decontaminate::DecontaminateThresholds;
use vox_corpus::corpus::v7::{HeldoutFirewall, V7CorpusRow};

use super::distill_rust_rft::{
    CkptStatus, DistillCkptRecord, estimate_row_tokens, select_best_rejected,
};

const MIX_PROVENANCE_SCHEMA: &str = "vox_mens_rust_spoke_mix_v103_v1";

#[derive(Args, Debug, Clone)]
pub struct BuildRustSpokeMixArgs {
    /// On-policy `distill_ckpt.jsonl` or `train.jsonl` files to mix (repeatable).
    #[arg(long = "rft-ckpt", required = true)]
    pub rft_ckpt: Vec<PathBuf>,
    /// Optional explicit anchor `distill_ckpt.jsonl` or `train.jsonl` file.
    #[arg(long = "anchor-ckpt")]
    pub anchor_ckpt: Vec<PathBuf>,
    /// Multiplier weight (`mix_weight`) applied to base-greedy anchor rows; `<= 0.0` omits anchor rows.
    #[arg(long, default_value_t = 1.0)]
    pub anchor_weight: f64,
    /// Multiplier weight (`mix_weight`) applied to stochastic SFT/ORPO rows.
    #[arg(long, default_value_t = 1.0)]
    pub sft_weight: f64,
    /// Include `"rejected"` fields on rows that have captured failures (`--orpo-lambda`).
    #[arg(long, default_value_t = true, action = clap::ArgAction::Set)]
    pub include_orpo_pairs: bool,
    /// Optional HF model ID or local snapshot dir with `tokenizer.json` for exact sequence token checks.
    #[arg(long)]
    pub tokenizer_model: Option<String>,
    /// Training `--seq-len` ceiling; rows exceeding this are dropped cleanly (`truncated_at_seq_len == 0`).
    #[arg(long, default_value_t = 1024)]
    pub seq_len: usize,
    /// Output directory receiving `train.jsonl` and `provenance.json`.
    #[arg(long, default_value = "target/dogfood_v103/rust_spoke_mix")]
    pub output_dir: PathBuf,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RustSpokeMixProvenance {
    pub schema_version: String,
    pub total_rows: usize,
    pub anchor_rows: usize,
    pub sft_only_rows: usize,
    pub orpo_paired_rows: usize,
    pub omitted_anchors_zero_weight: usize,
    pub dropped_firewall: usize,
    pub dropped_tok_cap: usize,
    pub truncated_at_seq_len: usize,
    pub anchor_weight: f64,
    pub sft_weight: f64,
    pub include_orpo_pairs: bool,
    pub seq_len: usize,
    pub tokenizer_used: bool,
    pub rejected_failure_class_counts: BTreeMap<String, usize>,
    pub family_counts: BTreeMap<String, usize>,
    pub sources: Vec<String>,
    pub output_train_jsonl: String,
}

#[derive(Debug, Clone)]
struct LoadedMixItem {
    task_id: String,
    is_anchor: bool,
    row: Value,
}

fn find_repo_root() -> Result<PathBuf> {
    let cwd = std::env::current_dir()?;
    let mut cur = cwd.as_path();
    loop {
        if cur.join("mens/data/rust_bench/items.v1.jsonl").is_file() {
            return Ok(cur.to_path_buf());
        }
        match cur.parent() {
            Some(parent) => cur = parent,
            None => return Ok(cwd),
        }
    }
}

pub(crate) enum MixTokenCounter {
    #[cfg(feature = "gpu")]
    Hf(vox_populi::mens::tensor::training_text::HfTokenCounter),
}

fn load_tokenizer_if_configured(tokenizer_model: Option<&str>) -> Result<Option<MixTokenCounter>> {
    let Some(model_ref) = tokenizer_model.map(str::trim).filter(|s| !s.is_empty()) else {
        return Ok(None);
    };
    #[cfg(feature = "gpu")]
    {
        let tok_path = {
            let direct = PathBuf::from(model_ref);
            if direct.is_file() {
                direct
            } else if direct.is_dir() {
                direct.join("tokenizer.json")
            } else {
                let files = vox_populi::mens::hub::download_model_blocking(model_ref)
                    .with_context(|| format!("resolving tokenizer for '{model_ref}'"))?;
                files
                    .tokenizer
                    .with_context(|| format!("snapshot for '{model_ref}' has no tokenizer.json"))?
            }
        };
        let counter =
            vox_populi::mens::tensor::training_text::HfTokenCounter::from_file(&tok_path)?;
        Ok(Some(MixTokenCounter::Hf(counter)))
    }
    #[cfg(not(feature = "gpu"))]
    {
        anyhow::bail!(
            "--tokenizer-model HF resolution requires `--features gpu,mens-hf-hub` (got '{model_ref}')"
        );
    }
}

fn load_mix_items_from_file(path: &Path, force_anchor: bool) -> Result<Vec<LoadedMixItem>> {
    let file = std::fs::File::open(path)
        .with_context(|| format!("opening mix input {}", path.display()))?;
    let reader = BufReader::new(file);
    let mut by_task: BTreeMap<String, LoadedMixItem> = BTreeMap::new();
    let mut order = Vec::new();

    for (line_idx, line_res) in reader.lines().enumerate() {
        let line = line_res?;
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        // Try DistillCkptRecord first (when the file has `task_id` + `status`), falling back to raw JSON row.
        let val: Value = serde_json::from_str(trimmed).with_context(|| {
            format!("parsing JSONL line {} of {}", line_idx + 1, path.display())
        })?;
        if val.get("task_id").is_some() && val.get("status").is_some() {
            let rec: DistillCkptRecord = serde_json::from_value(val)?;
            if !matches!(rec.status, CkptStatus::Kept) {
                continue;
            }
            let Some(mut row) = rec.row else {
                continue;
            };
            if row
                .get("rejected")
                .and_then(Value::as_str)
                .is_none_or(|s| s.trim().is_empty())
                && let Some(rej) = select_best_rejected(&rec.rejected_attempts)
            {
                let chosen_resp = row.get("response").and_then(Value::as_str).unwrap_or("");
                if rej.normalized_response != chosen_resp
                    && !rej.normalized_response.trim().is_empty()
                {
                    row["rejected"] = json!(rej.normalized_response);
                    row["rejected_failure_class"] = json!(rej.failure_class);
                    row["rejected_attempt_index"] = json!(rej.attempt_index);
                }
            }
            let data_slice = row.get("data_slice").and_then(Value::as_str).unwrap_or("");
            let is_anchor =
                force_anchor || data_slice == "anchor" || rec.winning_attempt == Some(0);
            if !by_task.contains_key(&rec.task_id) {
                order.push(rec.task_id.clone());
            }
            by_task.insert(
                rec.task_id.clone(),
                LoadedMixItem {
                    task_id: rec.task_id,
                    is_anchor,
                    row,
                },
            );
        } else {
            let id = val
                .get("id")
                .and_then(Value::as_str)
                .map(str::to_string)
                .unwrap_or_else(|| format!("row_{line_idx}"));
            let data_slice = val.get("data_slice").and_then(Value::as_str).unwrap_or("");
            let attempt_idx = val.get("attempt_index").and_then(Value::as_u64);
            let is_anchor = force_anchor || data_slice == "anchor" || attempt_idx == Some(0);
            if !by_task.contains_key(&id) {
                order.push(id.clone());
            }
            by_task.insert(
                id.clone(),
                LoadedMixItem {
                    task_id: id,
                    is_anchor,
                    row: val,
                },
            );
        }
    }

    Ok(order
        .into_iter()
        .filter_map(|id| by_task.remove(&id))
        .collect())
}

fn check_row_firewall(
    firewall: &HeldoutFirewall,
    task_id: &str,
    family: &str,
    user_prompt: &str,
    response: &str,
) -> Option<String> {
    let thresholds = DecontaminateThresholds::default();
    let extracted = extract_candidate_code(response);
    let base_row = V7CorpusRow {
        id: task_id.to_string(),
        category: "rust_authoring".to_string(),
        origin: "rust_spoke_mix_v103".to_string(),
        response_mode: "direct_code".to_string(),
        lane: "vox_rust_authoring".to_string(),
        task_family: family.to_string(),
        source: "build_rust_spoke_mix".to_string(),
        prompt: user_prompt.to_string(),
        response: response.to_string(),
        think_tokens_est: 0,
        construct_tags: vec!["rust_2024".to_string()],
        rating: 5,
        difficulty: None,
        mix_weight: 1.0,
        test_harness: None,
        training_eligible: true,
    };
    if let Some(hit) = firewall.check_row(&base_row, &thresholds) {
        return Some(format!("{hit:?}"));
    }
    if !extracted.trim().is_empty() && extracted != response {
        let mut raw_row = base_row;
        raw_row.response = extracted;
        if let Some(hit) = firewall.check_row(&raw_row, &thresholds) {
            return Some(format!("{hit:?}"));
        }
    }
    None
}

fn chatml_token_count(
    tokenizer: Option<&MixTokenCounter>,
    system_prompt: &str,
    user_prompt: &str,
    assistant_response: &str,
) -> Result<usize> {
    match tokenizer {
        #[cfg(feature = "gpu")]
        Some(MixTokenCounter::Hf(tok)) => {
            let full = format!(
                "<|im_start|>system\n{system_prompt}<|im_end|>\n\
                 <|im_start|>user\n{user_prompt}<|im_end|>\n\
                 <|im_start|>assistant\n{assistant_response}<|im_end|>"
            );
            tok.count(&full)
        }
        None => Ok(estimate_row_tokens(user_prompt, assistant_response)),
    }
}

pub(crate) fn build_rust_spoke_mix_with(
    args: &BuildRustSpokeMixArgs,
    firewall: &HeldoutFirewall,
    tokenizer: Option<&MixTokenCounter>,
) -> Result<RustSpokeMixProvenance> {
    std::fs::create_dir_all(&args.output_dir)?;
    let mut items: Vec<LoadedMixItem> = Vec::new();
    let mut seen_anchor_ids: HashSet<String> = HashSet::new();
    let mut sources: Vec<String> = Vec::new();

    for p in &args.anchor_ckpt {
        sources.push(p.display().to_string());
        for it in load_mix_items_from_file(p, true)? {
            if seen_anchor_ids.insert(it.task_id.clone()) {
                items.push(it);
            }
        }
    }

    let mut seen_rft_ids: HashSet<String> = HashSet::new();
    for p in &args.rft_ckpt {
        sources.push(p.display().to_string());
        for mut it in load_mix_items_from_file(p, false)? {
            if seen_anchor_ids.contains(&it.task_id) {
                continue;
            }
            if !seen_rft_ids.insert(it.task_id.clone()) {
                continue;
            }
            if it.is_anchor {
                seen_anchor_ids.insert(it.task_id.clone());
            } else {
                it.is_anchor = false;
            }
            items.push(it);
        }
    }

    let mut anchor_rows = 0usize;
    let mut sft_only_rows = 0usize;
    let mut orpo_paired_rows = 0usize;
    let mut omitted_anchors_zero_weight = 0usize;
    let mut dropped_firewall = 0usize;
    let mut dropped_tok_cap = 0usize;
    let truncated_at_seq_len = 0usize;
    let mut rejected_failure_class_counts: BTreeMap<String, usize> = BTreeMap::new();
    let mut family_counts: BTreeMap<String, usize> = BTreeMap::new();
    let mut out_buf = String::new();

    for item in items {
        if item.is_anchor && args.anchor_weight <= 0.0 {
            omitted_anchors_zero_weight += 1;
            continue;
        }
        let mut row = item.row;
        let user_prompt = row
            .get("prompt")
            .and_then(Value::as_str)
            .or_else(|| row.get("instruction").and_then(Value::as_str))
            .unwrap_or("")
            .to_string();
        let chosen_resp = row
            .get("response")
            .and_then(Value::as_str)
            .or_else(|| row.get("output").and_then(Value::as_str))
            .unwrap_or("")
            .to_string();
        if user_prompt.trim().is_empty() || chosen_resp.trim().is_empty() {
            continue;
        }
        let system_prompt = row
            .get("system_prompt")
            .and_then(Value::as_str)
            .unwrap_or(RUST_V98_SYSTEM_PROMPT);
        let family = row
            .get("task_family")
            .and_then(Value::as_str)
            .unwrap_or("rust_v99:unknown")
            .to_string();

        if check_row_firewall(firewall, &item.task_id, &family, &user_prompt, &chosen_resp)
            .is_some()
        {
            dropped_firewall += 1;
            continue;
        }

        let chosen_tok = chatml_token_count(tokenizer, system_prompt, &user_prompt, &chosen_resp)?;
        if chosen_tok > args.seq_len {
            dropped_tok_cap += 1;
            continue;
        }

        if let Some(rej_val) = row
            .get("rejected")
            .and_then(Value::as_str)
            .map(str::to_string)
        {
            if !args.include_orpo_pairs || rej_val.trim().is_empty() {
                if let Some(obj) = row.as_object_mut() {
                    obj.remove("rejected");
                    obj.remove("rejected_failure_class");
                    obj.remove("rejected_attempt_index");
                }
            } else if check_row_firewall(firewall, &item.task_id, &family, &user_prompt, &rej_val)
                .is_some()
            {
                dropped_firewall += 1;
                continue;
            } else {
                let rej_tok = chatml_token_count(tokenizer, system_prompt, &user_prompt, &rej_val)?;
                if rej_tok > args.seq_len {
                    // Drop oversized rejected completion rather than truncating it mid-sequence.
                    if let Some(obj) = row.as_object_mut() {
                        obj.remove("rejected");
                        obj.remove("rejected_failure_class");
                        obj.remove("rejected_attempt_index");
                    }
                }
            }
        }

        if row.get("difficulty").is_none_or(Value::is_null) {
            row["difficulty"] = json!(2);
        }
        if item.is_anchor {
            row["data_slice"] = json!("anchor");
            row["mix_weight"] = json!(args.anchor_weight);
            anchor_rows += 1;
        } else {
            row["mix_weight"] = json!(args.sft_weight);
            sft_only_rows += 1;
        }

        if let Some(rej_str) = row.get("rejected").and_then(Value::as_str)
            && !rej_str.trim().is_empty()
        {
            orpo_paired_rows += 1;
            let fc = row
                .get("rejected_failure_class")
                .and_then(Value::as_str)
                .unwrap_or("unknown")
                .to_string();
            *rejected_failure_class_counts.entry(fc).or_default() += 1;
        }

        *family_counts.entry(family).or_default() += 1;
        out_buf.push_str(&serde_json::to_string(&row)?);
        out_buf.push('\n');
    }

    let total_rows = anchor_rows + sft_only_rows;
    let train_path = args.output_dir.join("train.jsonl");
    let prov_path = args.output_dir.join("provenance.json");
    std::fs::write(&train_path, out_buf)?;

    let prov = RustSpokeMixProvenance {
        schema_version: MIX_PROVENANCE_SCHEMA.to_string(),
        total_rows,
        anchor_rows,
        sft_only_rows,
        orpo_paired_rows,
        omitted_anchors_zero_weight,
        dropped_firewall,
        dropped_tok_cap,
        truncated_at_seq_len,
        anchor_weight: args.anchor_weight,
        sft_weight: args.sft_weight,
        include_orpo_pairs: args.include_orpo_pairs,
        seq_len: args.seq_len,
        tokenizer_used: tokenizer.is_some(),
        rejected_failure_class_counts,
        family_counts,
        sources,
        output_train_jsonl: train_path.display().to_string(),
    };
    std::fs::write(&prov_path, serde_json::to_string_pretty(&prov)? + "\n")?;
    Ok(prov)
}

/// Run `vox mens corpus build-rust-spoke-mix`.
pub fn run_build_rust_spoke_mix_cli(args: BuildRustSpokeMixArgs) -> Result<()> {
    let repo_root = find_repo_root()?;
    let firewall = HeldoutFirewall::load_all_spoke_suites(&repo_root)
        .context("loading held-out spoke firewall")?;
    let tokenizer = load_tokenizer_if_configured(args.tokenizer_model.as_deref())?;
    let prov = build_rust_spoke_mix_with(&args, &firewall, tokenizer.as_ref())?;
    eprintln!(
        "[build-rust-spoke-mix] total={} (anchors={} sft={} orpo_paired={}) omitted_anchors={} dropped_firewall={} dropped_tok_cap={} truncated={} -> {}",
        prov.total_rows,
        prov.anchor_rows,
        prov.sft_only_rows,
        prov.orpo_paired_rows,
        prov.omitted_anchors_zero_weight,
        prov.dropped_firewall,
        prov.dropped_tok_cap,
        prov.truncated_at_seq_len,
        prov.output_train_jsonl
    );
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn load_firewall() -> HeldoutFirewall {
        let repo_root = Path::new(env!("CARGO_MANIFEST_DIR"))
            .parent()
            .and_then(Path::parent)
            .expect("repo root");
        HeldoutFirewall::load_all_spoke_suites(repo_root).expect("load spoke firewall")
    }

    #[test]
    fn mix_builder_combines_sft_anchors_and_orpo_with_zero_firewall_and_zero_truncation() {
        let firewall = load_firewall();
        let tmp = tempfile::tempdir().expect("tempdir");
        let ckpt_path = tmp.path().join("distill_ckpt.jsonl");

        let anchor_ckpt = json!({
            "task_id": "t_anchor_0",
            "family": "numeric",
            "status": "kept",
            "response_mode": "direct_code",
            "attempts_tried": 1,
            "winning_attempt": 0,
            "approx_tokens": 90,
            "reason": null,
            "row": {
                "id": "t_anchor_0",
                "prompt": "Compute squared x.",
                "response": "<think>\n\n</think>\n\n```rust\npub fn sq(x: i32) -> i32 { x * x }\n```",
                "task_family": "rust_v99:numeric",
                "attempt_index": 0,
            },
            "rejected_attempts": []
        });
        let orpo_ckpt = json!({
            "task_id": "t_orpo_1",
            "family": "slice",
            "status": "kept",
            "response_mode": "direct_code",
            "attempts_tried": 3,
            "winning_attempt": 2,
            "approx_tokens": 110,
            "reason": null,
            "row": {
                "id": "t_orpo_1",
                "prompt": "Sum slice elements.",
                "response": "<think>\n\n</think>\n\n```rust\npub fn sum_s(s: &[i32]) -> i32 { s.iter().sum() }\n```",
                "task_family": "rust_v99:slice",
                "attempt_index": 2,
            },
            "rejected_attempts": [{
                "attempt_index": 0,
                "failure_class": "compile_fail",
                "error_summary": "E0308 mismatched types",
                "response_mode": "direct_code",
                "normalized_response": "<think>\n\n</think>\n\n```rust\npub fn sum_s(s: &[i32]) -> i32 { s.len() }\n```",
                "approx_tokens": 95
            }]
        });
        let failed_ckpt = json!({
            "task_id": "t_failed_2",
            "family": "slice",
            "status": "failed_all_attempts",
            "attempts_tried": 5,
            "winning_attempt": null,
            "row": null,
            "rejected_attempts": []
        });

        std::fs::write(
            &ckpt_path,
            format!("{anchor_ckpt}\n{orpo_ckpt}\n{failed_ckpt}\n"),
        )
        .unwrap();

        let out_dir = tmp.path().join("mix_out");
        let args = BuildRustSpokeMixArgs {
            rft_ckpt: vec![ckpt_path.clone()],
            anchor_ckpt: Vec::new(),
            anchor_weight: 1.5,
            sft_weight: 1.0,
            include_orpo_pairs: true,
            tokenizer_model: None,
            seq_len: 1024,
            output_dir: out_dir.clone(),
        };
        let prov = build_rust_spoke_mix_with(&args, &firewall, None).expect("mix");
        assert_eq!(prov.total_rows, 2);
        assert_eq!(prov.anchor_rows, 1);
        assert_eq!(prov.sft_only_rows, 1);
        assert_eq!(prov.orpo_paired_rows, 1);
        assert_eq!(prov.dropped_firewall, 0);
        assert_eq!(prov.dropped_tok_cap, 0);
        assert_eq!(prov.truncated_at_seq_len, 0);
        assert_eq!(
            prov.rejected_failure_class_counts.get("compile_fail"),
            Some(&1)
        );

        let train_lines: Vec<Value> = std::fs::read_to_string(out_dir.join("train.jsonl"))
            .unwrap()
            .lines()
            .map(|l| serde_json::from_str(l).unwrap())
            .collect();
        assert_eq!(train_lines.len(), 2);
        assert_eq!(train_lines[0]["data_slice"], "anchor");
        assert_eq!(train_lines[0]["mix_weight"], 1.5);
        assert!(
            train_lines[1]["rejected"]
                .as_str()
                .unwrap()
                .contains("s.len()")
        );
        assert_eq!(train_lines[1]["mix_weight"], 1.0);

        // Zero anchor weight cleanly ablates anchor rows.
        let out_ablate = tmp.path().join("mix_no_anchor");
        let ablate_args = BuildRustSpokeMixArgs {
            output_dir: out_ablate,
            anchor_weight: 0.0,
            ..args
        };
        let ablate_prov = build_rust_spoke_mix_with(&ablate_args, &firewall, None).expect("ablate");
        assert_eq!(ablate_prov.total_rows, 1);
        assert_eq!(ablate_prov.anchor_rows, 0);
        assert_eq!(ablate_prov.omitted_anchors_zero_weight, 1);
    }

    #[test]
    fn mix_builder_drops_leaked_rust_bench_row_in_firewall() {
        let firewall = load_firewall();
        let repo_root = Path::new(env!("CARGO_MANIFEST_DIR"))
            .parent()
            .and_then(Path::parent)
            .expect("repo root");
        let bench_raw =
            std::fs::read_to_string(repo_root.join("mens/data/rust_bench/items.v1.jsonl"))
                .expect("read rust_bench");
        let bench_item: Value =
            serde_json::from_str(bench_raw.lines().next().expect("item 0")).unwrap();
        let prompt = bench_item["prompt"].as_str().unwrap_or("leak");

        let tmp = tempfile::tempdir().unwrap();
        let src = tmp.path().join("leaked.jsonl");
        let leaked_row = json!({
            "id": "leak_0",
            "prompt": prompt,
            "response": "<think>\n\n</think>\n\n```rust\npub fn f() {}\n```",
            "task_family": "rust_v99:leak",
            "attempt_index": 0
        });
        std::fs::write(&src, format!("{leaked_row}\n")).unwrap();

        let args = BuildRustSpokeMixArgs {
            rft_ckpt: vec![src],
            anchor_ckpt: Vec::new(),
            anchor_weight: 1.0,
            sft_weight: 1.0,
            include_orpo_pairs: true,
            tokenizer_model: None,
            seq_len: 1024,
            output_dir: tmp.path().join("out"),
        };
        let prov = build_rust_spoke_mix_with(&args, &firewall, None).expect("mix");
        assert_eq!(prov.dropped_firewall, 1);
        assert_eq!(prov.total_rows, 0);
    }
}
