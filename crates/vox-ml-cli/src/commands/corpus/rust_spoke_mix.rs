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
    /// Loss weight multiplier (`>= 1.0`) applied via `syntax_spans` (`kind="diff_focus"`) to
    /// inserted/modified post-`</think>` lines in `chosen` relative to `rejected`.
    #[arg(long, default_value_t = 1.0)]
    pub diff_focus_weight: f64,
    /// Optional post-filter cap `0.0 <= r < 1.0` on base-greedy anchor share (`anchors / total <= r`),
    /// stratified deterministically across task families using `--seed`.
    #[arg(long)]
    pub max_anchor_ratio: Option<f64>,
    /// Deterministic RNG/hash seed used when subsampling anchors under `--max-anchor-ratio`.
    #[arg(long, default_value_t = 42)]
    pub seed: u64,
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
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub diff_focus_weight: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub diff_focus_rows: Option<usize>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_anchor_ratio: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub omitted_anchors_ratio_cap: Option<usize>,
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

#[cfg_attr(not(feature = "gpu"), allow(unused_variables))]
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
        #[cfg(not(feature = "gpu"))]
        Some(never) => match *never {},
        None => Ok(estimate_row_tokens(user_prompt, assistant_response)),
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub(crate) struct DiffSyntaxSpan {
    pub start: usize,
    pub end: usize,
    pub weight: f32,
    pub kind: String,
}

fn post_think_byte_offset(text: &str) -> usize {
    let trimmed = text.trim_start();
    let lead = text.len() - trimmed.len();
    if trimmed.starts_with("<think>") {
        let after_open = lead + "<think>".len();
        let search_limit = text[after_open..]
            .find("```")
            .map(|rel_fence| after_open + rel_fence)
            .unwrap_or(text.len());
        if let Some(rel_close) = text[after_open..search_limit].rfind("</think>") {
            let mut idx = after_open + rel_close + "</think>".len();
            while idx < text.len() && matches!(text.as_bytes()[idx], b'\r' | b'\n') {
                idx += 1;
            }
            return idx;
        }
    }
    0
}

#[derive(Debug, Clone, Copy)]
struct CodeLineSpan<'a> {
    trimmed: &'a str,
    abs_start: usize,
    abs_end: usize,
}

fn collect_post_think_code_lines(text: &str) -> Vec<CodeLineSpan<'_>> {
    let mut cursor = post_think_byte_offset(text);
    let bytes = text.as_bytes();
    let mut out = Vec::new();
    while cursor < bytes.len() {
        let mut line_end = cursor;
        while line_end < bytes.len() && bytes[line_end] != b'\n' {
            line_end += 1;
        }
        let raw_line = &text[cursor..line_end];
        let trimmed = raw_line.trim();
        if !trimmed.is_empty() && !trimmed.starts_with("```") {
            let lead = raw_line.len() - raw_line.trim_start().len();
            let abs_start = cursor + lead;
            let abs_end = abs_start + trimmed.len();
            out.push(CodeLineSpan {
                trimmed,
                abs_start,
                abs_end,
            });
        }
        cursor = if line_end < bytes.len() {
            line_end + 1
        } else {
            line_end
        };
    }
    out
}

/// Compute disjoint response-relative UTF-8 byte `syntax_spans` (`kind="diff_focus"`) over
/// non-LCS inserted/modified post-`</think>` code lines in `chosen` relative to `rejected`.
///
/// Pure deletions in `chosen` emit no spans for that hunk so surviving unmodified neighbor lines
/// are never arbitrarily overweighted (`CX-10`).
pub(crate) fn compute_post_think_diff_spans(
    chosen: &str,
    rejected: &str,
    weight: f64,
) -> Vec<DiffSyntaxSpan> {
    if !weight.is_finite() || weight <= 1.0 {
        return Vec::new();
    }
    let w32 = weight as f32;
    if !w32.is_finite() || w32 <= 1.0 {
        return Vec::new();
    }
    let c_lines = collect_post_think_code_lines(chosen);
    let r_lines = collect_post_think_code_lines(rejected);
    let n = c_lines.len();
    let m = r_lines.len();
    if n == 0 || m == 0 || n > 2048 || m > 2048 {
        return Vec::new();
    }

    let stride = m + 1;
    let mut dp = vec![0u16; (n + 1) * stride];
    for i in (0..n).rev() {
        for j in (0..m).rev() {
            dp[i * stride + j] = if c_lines[i].trimmed == r_lines[j].trimmed {
                dp[(i + 1) * stride + (j + 1)] + 1
            } else {
                dp[(i + 1) * stride + j].max(dp[i * stride + (j + 1)])
            };
        }
    }

    let mut in_lcs = vec![false; n];
    let (mut i, mut j) = (0usize, 0usize);
    while i < n && j < m {
        if c_lines[i].trimmed == r_lines[j].trimmed {
            in_lcs[i] = true;
            i += 1;
            j += 1;
        } else if dp[(i + 1) * stride + j] >= dp[i * stride + (j + 1)] {
            i += 1;
        } else {
            j += 1;
        }
    }

    let mut spans: Vec<DiffSyntaxSpan> = Vec::new();
    for (idx, line_span) in c_lines.iter().enumerate() {
        if !in_lcs[idx] && line_span.abs_start < line_span.abs_end {
            spans.push(DiffSyntaxSpan {
                start: line_span.abs_start,
                end: line_span.abs_end,
                weight: w32,
                kind: "diff_focus".to_string(),
            });
        }
    }
    spans
}

fn seeded_prompt_hash(seed: u64, prompt: &str) -> u64 {
    let mut buf = Vec::with_capacity(9 + prompt.len());
    buf.extend_from_slice(&seed.to_le_bytes());
    buf.push(0xFF);
    buf.extend_from_slice(prompt.as_bytes());
    vox_crypto::fast_hash(&buf)
}

struct ValidatedMixCandidate {
    task_id: String,
    is_anchor: bool,
    family: String,
    user_prompt: String,
    emitted_diff_focus: bool,
    row: Value,
}

pub(crate) fn build_rust_spoke_mix_with(
    args: &BuildRustSpokeMixArgs,
    firewall: &HeldoutFirewall,
    tokenizer: Option<&MixTokenCounter>,
) -> Result<RustSpokeMixProvenance> {
    if !args.diff_focus_weight.is_finite() || args.diff_focus_weight < 1.0 {
        anyhow::bail!(
            "--diff-focus-weight must be finite and >= 1.0 (got {})",
            args.diff_focus_weight
        );
    }
    if let Some(r) = args.max_anchor_ratio
        && (!r.is_finite() || !(0.0..1.0).contains(&r))
    {
        anyhow::bail!("--max-anchor-ratio must be finite and satisfy 0.0 <= r < 1.0 (got {r})");
    }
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
    let mut diff_focus_rows = 0usize;
    let mut omitted_anchors_zero_weight = 0usize;
    let mut dropped_firewall = 0usize;
    let mut dropped_tok_cap = 0usize;
    let truncated_at_seq_len = 0usize;
    let mut rejected_failure_class_counts: BTreeMap<String, usize> = BTreeMap::new();
    let mut family_counts: BTreeMap<String, usize> = BTreeMap::new();
    let mut kept_candidates: Vec<ValidatedMixCandidate> = Vec::new();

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

        let mut verified_rej_for_diff: Option<String> = None;
        if let Some(rej_val) = row
            .get("rejected")
            .and_then(Value::as_str)
            .map(str::to_string)
        {
            if rej_val.trim().is_empty() {
                if let Some(obj) = row.as_object_mut() {
                    obj.remove("rejected");
                    obj.remove("rejected_failure_class");
                    obj.remove("rejected_attempt_index");
                }
            } else {
                // Always check `rejected` against `HeldoutFirewall` before any diff-span or ORPO use (`SM-10`).
                let rej_hit_firewall =
                    check_row_firewall(firewall, &item.task_id, &family, &user_prompt, &rej_val)
                        .is_some();
                if !args.include_orpo_pairs {
                    if !rej_hit_firewall {
                        verified_rej_for_diff = Some(rej_val);
                    }
                    if let Some(obj) = row.as_object_mut() {
                        obj.remove("rejected");
                        obj.remove("rejected_failure_class");
                        obj.remove("rejected_attempt_index");
                    }
                } else if rej_hit_firewall {
                    dropped_firewall += 1;
                    continue;
                } else {
                    verified_rej_for_diff = Some(rej_val.clone());
                    let rej_tok =
                        chatml_token_count(tokenizer, system_prompt, &user_prompt, &rej_val)?;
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
        }

        let mut emitted_diff_focus = false;
        if args.diff_focus_weight > 1.0
            && row.get("syntax_spans").is_none_or(Value::is_null)
            && let Some(ref clean_rej) = verified_rej_for_diff
        {
            let spans =
                compute_post_think_diff_spans(&chosen_resp, clean_rej, args.diff_focus_weight);
            if !spans.is_empty() {
                row["syntax_spans"] = serde_json::to_value(&spans)?;
                emitted_diff_focus = true;
            }
        }

        if row.get("difficulty").is_none_or(Value::is_null) {
            row["difficulty"] = json!(2);
        }
        if item.is_anchor {
            row["data_slice"] = json!("anchor");
            row["mix_weight"] = json!(args.anchor_weight);
        } else {
            row["mix_weight"] = json!(args.sft_weight);
        }

        kept_candidates.push(ValidatedMixCandidate {
            task_id: item.task_id,
            is_anchor: item.is_anchor,
            family,
            user_prompt,
            emitted_diff_focus,
            row,
        });
    }

    let omitted_anchors_ratio_cap = if let Some(r) = args.max_anchor_ratio {
        let h_sft = kept_candidates.iter().filter(|c| !c.is_anchor).count();
        let total_valid_anchors = kept_candidates.iter().filter(|c| c.is_anchor).count();
        if h_sft == 0 && r > 0.0 && total_valid_anchors > 0 {
            anyhow::bail!(
                "--max-anchor-ratio {r} requires at least 1 post-filter SFT/ORPO row (got 0 SFT rows and {total_valid_anchors} anchors)"
            );
        }
        let max_anchors = ((h_sft as f64) * r / (1.0 - r)).floor() as usize;
        if total_valid_anchors > max_anchors {
            let mut buckets: BTreeMap<String, Vec<(u64, String, usize)>> = BTreeMap::new();
            for (idx, cand) in kept_candidates.iter().enumerate() {
                if cand.is_anchor {
                    let h = seeded_prompt_hash(args.seed, &cand.user_prompt);
                    buckets.entry(cand.family.clone()).or_default().push((
                        h,
                        cand.task_id.clone(),
                        idx,
                    ));
                }
            }
            for bucket in buckets.values_mut() {
                bucket.sort_by(|a, b| a.0.cmp(&b.0).then_with(|| a.1.cmp(&b.1)));
            }
            let mut cursors: Vec<usize> = vec![0; buckets.len()];
            let bucket_vecs: Vec<&Vec<(u64, String, usize)>> = buckets.values().collect();
            let mut selected_indices: HashSet<usize> = HashSet::with_capacity(max_anchors);
            while selected_indices.len() < max_anchors {
                let mut progressed = false;
                for (b_idx, b_vec) in bucket_vecs.iter().enumerate() {
                    if selected_indices.len() >= max_anchors {
                        break;
                    }
                    let cur = cursors[b_idx];
                    if cur < b_vec.len() {
                        selected_indices.insert(b_vec[cur].2);
                        cursors[b_idx] = cur + 1;
                        progressed = true;
                    }
                }
                if !progressed {
                    break;
                }
            }
            let omitted = total_valid_anchors - selected_indices.len();
            let mut filtered = Vec::with_capacity(h_sft + selected_indices.len());
            for (idx, cand) in kept_candidates.into_iter().enumerate() {
                if !cand.is_anchor || selected_indices.contains(&idx) {
                    filtered.push(cand);
                }
            }
            kept_candidates = filtered;
            Some(omitted)
        } else {
            Some(0)
        }
    } else {
        None
    };

    let mut out_buf = String::new();
    for cand in kept_candidates {
        if cand.is_anchor {
            anchor_rows += 1;
        } else {
            sft_only_rows += 1;
        }
        if cand.emitted_diff_focus {
            diff_focus_rows += 1;
        }
        if let Some(rej_str) = cand.row.get("rejected").and_then(Value::as_str)
            && !rej_str.trim().is_empty()
        {
            orpo_paired_rows += 1;
            let fc = cand
                .row
                .get("rejected_failure_class")
                .and_then(Value::as_str)
                .unwrap_or("unknown")
                .to_string();
            *rejected_failure_class_counts.entry(fc).or_default() += 1;
        }
        *family_counts.entry(cand.family).or_default() += 1;
        out_buf.push_str(&serde_json::to_string(&cand.row)?);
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
        diff_focus_weight: (args.diff_focus_weight > 1.0).then_some(args.diff_focus_weight),
        diff_focus_rows: (args.diff_focus_weight > 1.0).then_some(diff_focus_rows),
        max_anchor_ratio: args.max_anchor_ratio,
        omitted_anchors_ratio_cap,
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
            diff_focus_weight: 1.0,
            max_anchor_ratio: None,
            seed: 42,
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
            diff_focus_weight: 1.0,
            max_anchor_ratio: None,
            seed: 42,
            tokenizer_model: None,
            seq_len: 1024,
            output_dir: tmp.path().join("out"),
        };
        let prov = build_rust_spoke_mix_with(&args, &firewall, None).expect("mix");
        assert_eq!(prov.dropped_firewall, 1);
        assert_eq!(prov.total_rows, 0);
    }

    #[test]
    fn diff_focus_weight_emits_post_think_non_lcs_byte_spans_and_firewalls_rejected_when_orpo_off()
    {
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
        let bench_ref = bench_item["reference"]
            .as_str()
            .unwrap_or("pub fn clamp_val(x: i32, lo: i32, hi: i32) -> i32 { x.max(lo).min(hi) }");

        // 1. Direct unit check on `compute_post_think_diff_spans`:
        // - Ignores differences inside `<think>...</think>`
        // - Emits disjoint UTF-8 byte spans ONLY over inserted/modified lines in `chosen`
        // - Pure deletion in `chosen` emits NO spans (never overweights surviving unmodified lines, CX-10)
        let chosen = "<think>\nUpdated reasoning trace here.\n</think>\n\n```rust\npub fn sum_checked(a: i32, b: i32) -> Option<i32> {\n    a.checked_add(b)\n}\n```";
        let rejected = "<think>\nOld reasoning trace.\n</think>\n\n```rust\npub fn sum_checked(a: i32, b: i32) -> Option<i32> {\n    Some(a + b)\n}\n```";
        let spans = compute_post_think_diff_spans(chosen, rejected, 2.5);
        assert_eq!(
            spans.len(),
            1,
            "expected 1 modified line span, got {spans:?}"
        );
        assert_eq!(spans[0].kind, "diff_focus");
        assert!((spans[0].weight - 2.5).abs() < 1e-5);
        let sliced = &chosen[spans[0].start..spans[0].end];
        assert_eq!(sliced.trim(), "a.checked_add(b)");

        let pure_del_chosen =
            "<think>\n\n</think>\n\n```rust\npub fn id(x: i32) -> i32 {\n    x\n}\n```";
        let pure_del_rejected = "<think>\n\n</think>\n\n```rust\npub fn id(x: i32) -> i32 {\n    let _unused = 1;\n    x\n}\n```";
        assert!(
            compute_post_think_diff_spans(pure_del_chosen, pure_del_rejected, 2.5).is_empty(),
            "pure deletion must not weight unmodified surviving lines"
        );

        // 2. Validation rejects `< 1.0` or non-finite `--diff-focus-weight`.
        let tmp = tempfile::tempdir().unwrap();
        let ckpt_path = tmp.path().join("ckpt.jsonl");
        let row_good = json!({
            "task_id": "t_diff_0",
            "family": "numeric",
            "status": "kept",
            "response_mode": "thinking_code",
            "attempts_tried": 2,
            "winning_attempt": 1,
            "approx_tokens": 90,
            "reason": null,
            "row": {
                "id": "t_diff_0",
                "prompt": "Checked sum of two i32 values.",
                "response": chosen,
                "task_family": "rust_v99:numeric",
                "attempt_index": 1
            },
            "rejected_attempts": [{
                "attempt_index": 0,
                "failure_class": "test_fail",
                "error_summary": "overflow",
                "response_mode": "thinking_code",
                "normalized_response": rejected,
                "approx_tokens": 85
            }]
        });
        let row_contaminated_rej = json!({
            "task_id": "t_diff_contaminated_rej",
            "family": "numeric",
            "status": "kept",
            "response_mode": "direct_code",
            "attempts_tried": 2,
            "winning_attempt": 1,
            "approx_tokens": 80,
            "reason": null,
            "row": {
                "id": "t_diff_contaminated_rej",
                "prompt": "Return double x.",
                "response": "<think>\n\n</think>\n\n```rust\npub fn dbl_x(x: i32) -> i32 {\n    x * 2\n}\n```",
                "task_family": "rust_v99:numeric",
                "attempt_index": 1
            },
            "rejected_attempts": [{
                "attempt_index": 0,
                "failure_class": "compile_fail",
                "error_summary": "leak",
                "response_mode": "direct_code",
                "normalized_response": format!("<think>\n\n</think>\n\n```rust\n{bench_ref}\n```"),
                "approx_tokens": 80
            }]
        });
        std::fs::write(&ckpt_path, format!("{row_good}\n{row_contaminated_rej}\n")).unwrap();

        let bad_args = BuildRustSpokeMixArgs {
            rft_ckpt: vec![ckpt_path.clone()],
            anchor_ckpt: Vec::new(),
            anchor_weight: 1.0,
            sft_weight: 1.0,
            include_orpo_pairs: false,
            diff_focus_weight: 0.5,
            max_anchor_ratio: None,
            seed: 42,
            tokenizer_model: None,
            seq_len: 1024,
            output_dir: tmp.path().join("bad_out"),
        };
        assert!(build_rust_spoke_mix_with(&bad_args, &firewall, None).is_err());

        // 3. With `include_orpo_pairs: false` and `diff_focus_weight: 2.5`:
        // - `row_good` strips `"rejected"` from output JSONL while emitting `"syntax_spans"`
        // - `row_contaminated_rej` has its firewall-contaminated `rejected` caught BEFORE diffing,
        //   so it emits NO `"syntax_spans"` (zero held-out leakage into span weights, SM-10).
        let out_dir = tmp.path().join("good_out");
        let good_args = BuildRustSpokeMixArgs {
            diff_focus_weight: 2.5,
            output_dir: out_dir.clone(),
            ..bad_args
        };
        let prov = build_rust_spoke_mix_with(&good_args, &firewall, None).expect("mix diff focus");
        assert_eq!(prov.diff_focus_weight, Some(2.5));
        assert_eq!(prov.diff_focus_rows, Some(1));

        let rows: Vec<Value> = std::fs::read_to_string(out_dir.join("train.jsonl"))
            .unwrap()
            .lines()
            .map(|l| serde_json::from_str(l).unwrap())
            .collect();
        assert_eq!(rows.len(), 2);
        assert!(rows[0].get("rejected").is_none());
        let emitted_spans = rows[0]["syntax_spans"]
            .as_array()
            .expect("syntax_spans on row 0");
        assert_eq!(emitted_spans.len(), 1);
        assert_eq!(emitted_spans[0]["kind"], "diff_focus");
        assert!(
            rows[1].get("syntax_spans").is_none(),
            "contaminated rejected must never produce diff syntax_spans"
        );
    }

    #[test]
    fn max_anchor_ratio_stratifies_deterministically_post_filter_and_validates_bounds() {
        let firewall = load_firewall();
        let tmp = tempfile::tempdir().unwrap();
        let ckpt_path = tmp.path().join("strat_ckpt.jsonl");

        let mut lines = Vec::new();
        // 3 on-policy SFT rows (`winning_attempt = 1`) -> H = 3
        for idx in 0..3 {
            lines.push(
                json!({
                    "task_id": format!("sft_{idx}"),
                    "family": "slice",
                    "status": "kept",
                    "response_mode": "direct_code",
                    "attempts_tried": 2,
                    "winning_attempt": 1,
                    "approx_tokens": 80,
                    "reason": null,
                    "row": {
                        "id": format!("sft_{idx}"),
                        "prompt": format!("Compute slice transform variant {idx}."),
                        "response": format!("<think>\n\n</think>\n\n```rust\npub fn sft_{idx}(x: i32) -> i32 {{ x + {idx} }}\n```"),
                        "task_family": "rust_v99:slice",
                        "attempt_index": 1
                    },
                    "rejected_attempts": []
                })
                .to_string(),
            );
        }
        // 10 valid anchors across 3 families (6 numeric, 3 slice, 1 parsing) + 1 oversized anchor (dropped by seq_len before cap!)
        let anchor_specs = [
            ("a_num_0", "rust_v99:numeric"),
            ("a_num_1", "rust_v99:numeric"),
            ("a_num_2", "rust_v99:numeric"),
            ("a_num_3", "rust_v99:numeric"),
            ("a_num_4", "rust_v99:numeric"),
            ("a_num_5", "rust_v99:numeric"),
            ("a_slc_0", "rust_v99:slice"),
            ("a_slc_1", "rust_v99:slice"),
            ("a_slc_2", "rust_v99:slice"),
            ("a_prs_0", "rust_v99:parsing"),
        ];
        for (aid, fam) in anchor_specs {
            lines.push(
                json!({
                    "task_id": aid,
                    "family": fam,
                    "status": "kept",
                    "response_mode": "direct_code",
                    "attempts_tried": 1,
                    "winning_attempt": 0,
                    "approx_tokens": 80,
                    "reason": null,
                    "row": {
                        "id": aid,
                        "prompt": format!("Solve anchor problem {aid} cleanly."),
                        "response": format!("<think>\n\n</think>\n\n```rust\npub fn {aid}(x: i32) -> i32 {{ x }}\n```"),
                        "task_family": fam,
                        "attempt_index": 0
                    },
                    "rejected_attempts": []
                })
                .to_string(),
            );
        }
        // Oversized anchor that exceeds seq_len=300 (must be dropped by tok_cap BEFORE ratio cap, SM-09)
        let huge_code = "let _pad = 123456789;\n".repeat(120);
        lines.push(
            json!({
                "task_id": "a_oversized",
                "family": "rust_v99:parsing",
                "status": "kept",
                "response_mode": "direct_code",
                "attempts_tried": 1,
                "winning_attempt": 0,
                "approx_tokens": 900,
                "reason": null,
                "row": {
                    "id": "a_oversized",
                    "prompt": "Oversized anchor.",
                    "response": format!("<think>\n\n</think>\n\n```rust\npub fn big() {{\n{huge_code}}}\n```"),
                    "task_family": "rust_v99:parsing",
                    "attempt_index": 0
                },
                "rejected_attempts": []
            })
            .to_string(),
        );
        std::fs::write(&ckpt_path, lines.join("\n") + "\n").unwrap();

        let base_args = BuildRustSpokeMixArgs {
            rft_ckpt: vec![ckpt_path.clone()],
            anchor_ckpt: Vec::new(),
            anchor_weight: 1.0,
            sft_weight: 1.0,
            include_orpo_pairs: true,
            diff_focus_weight: 1.0,
            max_anchor_ratio: Some(0.40),
            seed: 42,
            tokenizer_model: None,
            seq_len: 300,
            output_dir: tmp.path().join("cap_42_a"),
        };

        // Bounds validation: reject < 0.0, >= 1.0, NaN, and H == 0 && r > 0.0
        for bad_r in [-0.1, 1.0, 1.5, f64::NAN] {
            let bad = BuildRustSpokeMixArgs {
                max_anchor_ratio: Some(bad_r),
                output_dir: tmp.path().join("bad_r"),
                ..base_args.clone()
            };
            assert!(build_rust_spoke_mix_with(&bad, &firewall, None).is_err());
        }

        // H = 3, r = 0.40 -> max_anchors = floor(3 * 0.40 / 0.60) = 2 -> total = 5 (anchors/total = 0.40)
        // Round-robin over BTreeMap families ("rust_v99:numeric", "rust_v99:parsing", "rust_v99:slice")
        // picks 1 from numeric and 1 from parsing (distinct families!).
        let prov_a = build_rust_spoke_mix_with(&base_args, &firewall, None).expect("cap_42_a");
        assert_eq!(prov_a.dropped_tok_cap, 1);
        assert_eq!(prov_a.sft_only_rows, 3);
        assert_eq!(prov_a.anchor_rows, 2);
        assert_eq!(prov_a.total_rows, 5);
        assert_eq!(prov_a.max_anchor_ratio, Some(0.40));
        assert_eq!(prov_a.omitted_anchors_ratio_cap, Some(8));

        let out_b = tmp.path().join("cap_42_b");
        let prov_b = build_rust_spoke_mix_with(
            &BuildRustSpokeMixArgs {
                output_dir: out_b.clone(),
                ..base_args.clone()
            },
            &firewall,
            None,
        )
        .expect("cap_42_b");
        assert_eq!(prov_a.anchor_rows, prov_b.anchor_rows);
        let bytes_a = std::fs::read_to_string(base_args.output_dir.join("train.jsonl")).unwrap();
        let bytes_b = std::fs::read_to_string(out_b.join("train.jsonl")).unwrap();
        assert_eq!(
            bytes_a, bytes_b,
            "same seed must produce byte-identical output"
        );

        let anchor_fams: Vec<String> = bytes_a
            .lines()
            .map(|l| serde_json::from_str::<Value>(l).unwrap())
            .filter(|v| v["data_slice"] == "anchor")
            .map(|v| v["task_family"].as_str().unwrap().to_string())
            .collect();
        assert_eq!(
            anchor_fams,
            vec![
                "rust_v99:numeric".to_string(),
                "rust_v99:parsing".to_string()
            ],
            "round-robin across BTreeMap family buckets must diversify families before repeating"
        );
    }
}
