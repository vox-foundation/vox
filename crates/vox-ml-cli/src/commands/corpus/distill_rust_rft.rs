//! Rejection-Sampling Fine-Tuning (`RFT`) CoT + native direct-mode distiller for standalone Rust 2024 (`v9.9`).
//!
//! Runs a local Qwen3.5 / Qwen3.8 teacher checkpoint via Metal (`--features gpu`) over the
//! disjoint curated task bank [`vox_corpus::corpus::rust_v98_exec::all_rust_v99_tasks`],
//! uses greedy decoding (`temperature = 0.0`) on Attempt 0 followed by stochastic attempts
//! (`temperature > 0`, `top_p`), accepts both genuine closed `<think>...</think>` (`thinking_code`)
//! and native Qwen3.5 empty-think (`direct_code`) trajectories (rejecting truncated unclosed
//! `<think>` blocks and never emitting synthetic `<think>`), verifies extracted Rust code under
//! `rustc --edition 2024 --test`, enforces token budget and [`HeldoutFirewall::load_all_spoke_suites`],
//! optionally falls back to verified curated `direct_code` when enabled, and fsyncs checkpoints per task.
// The distiller body is compiled only with `--features gpu`; without it these helpers have no caller.
#![cfg_attr(not(feature = "gpu"), allow(dead_code))]

use std::collections::{BTreeMap, HashMap, HashSet};
use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
#[cfg(feature = "gpu")]
use std::sync::Mutex;
#[cfg(feature = "gpu")]
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

use anyhow::{Context, Result, bail};
use clap::Args;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use vox_corpus::corpus::rust_bench::extract_candidate_code;
use vox_corpus::corpus::rust_v98_exec::{
    ExecRustCandidate, ExecVerifyOutcome, RUST_V98_SYSTEM_PROMPT, all_rust_v99_tasks,
    all_rust_v113_candidates, verify_standalone_rust_2024,
    verify_standalone_rust_2024_compile_only,
};
use vox_corpus::corpus::v7::decontaminate::DecontaminateThresholds;
use vox_corpus::corpus::v7::{HeldoutFirewall, V7CorpusRow};
use vox_eval::qwen_reasoning::has_reasoning_trace;

const PROVENANCE_SCHEMA: &str = "vox_mens_rust_rft_v99_v1";

#[derive(Args, Debug, Clone)]
pub struct DistillRustRftArgs {
    /// Local checkpoint directory or HuggingFace model repo ID for the RFT teacher.
    #[arg(long, default_value = "Qwen/Qwen3.5-9B")]
    pub teacher: String,
    /// Optional OpenAI-compatible HTTP endpoint URL (e.g. `http://127.0.0.1:18080/v1`).
    #[arg(long)]
    pub endpoint: Option<String>,
    /// Model identifier exposed by `--endpoint` (defaults to `--teacher`).
    #[arg(long)]
    pub endpoint_model: Option<String>,
    /// Directory receiving `train.jsonl`, `provenance.json`, and `distill_ckpt.jsonl`.
    #[arg(long, default_value = "target/dogfood_v99/rust_rft")]
    pub output_dir: PathBuf,
    /// Maximum attempts `K` per task (Attempt 0 greedy; Attempts 1..K stochastic).
    #[arg(long, default_value_t = 3)]
    pub attempts: usize,
    /// Sampling temperature for stochastic Attempts `1..K` (`Attempt 0` is always greedy `0.0`).
    #[arg(long, default_value_t = 0.6)]
    pub temperature: f64,
    /// Nucleus sampling mass (`top_p`) for stochastic Attempts `1..K`.
    #[arg(long, default_value_t = 0.95)]
    pub top_p: f64,
    /// Maximum generated tokens per attempt.
    #[arg(long, default_value_t = 1024)]
    pub max_tokens: usize,
    /// Maximum approximate total row tokens `(prompt + response + system) / 4` to keep.
    #[arg(long, default_value_t = 900)]
    pub max_keep_tokens: usize,
    /// Require genuine non-empty `<think>...</think>` traces (`thinking_code`); reject `direct_code`.
    #[arg(long, default_value_t = false)]
    pub require_thinking: bool,
    /// Optional max character length of trimmed prose inside `<think>...</think>` after stripping duplicate fenced code blocks.
    #[arg(long)]
    pub max_think_chars: Option<usize>,
    /// Fall back to verified curated native `<think>\n\n</think>\n\n` `direct_code` if all `K` teacher attempts fail.
    #[arg(long, default_value_t = false)]
    pub fallback_curated_direct: bool,
    /// Optional cap on how many curated tasks to evaluate.
    #[arg(long)]
    pub limit: Option<usize>,
    /// Deterministic base RNG seed (`attempt_seed = seed ^ hash(task.id) + attempt_idx`).
    #[arg(long, default_value_t = 42)]
    pub seed: u64,
    /// Ignore any existing `distill_ckpt.jsonl` and start fresh.
    #[arg(long, default_value_t = false)]
    pub no_resume: bool,
    /// Re-run tasks that previously ended in `failed_all_attempts`, `dropped_tok_cap`, or `dropped_firewall` while keeping already `kept` rows from checkpoint.
    #[arg(long, default_value_t = false)]
    pub retry_failed: bool,
    /// Number of concurrent inference workers when `--endpoint` is set (`1..=8`).
    #[arg(long, default_value_t = 1)]
    pub concurrency: usize,
    /// Disable prompt KV prefix caching (`VOX_MENS_PREFIX_CACHE=0`).
    #[arg(long, default_value_t = false)]
    pub no_prefix_cache: bool,
    /// Merge and re-verify existing distilled JSONL files into a clean empty-`<think>` `direct_code` corpus.
    #[arg(long)]
    pub merge_clean_direct: Vec<PathBuf>,
    /// Keep at most one verified solution per task id when merging (`Qwen4` > `Qwen3.5` > curated).
    #[arg(long, default_value_t = false)]
    pub dedup_best_per_task: bool,
    /// Capture one greedy (`attempt_index=0, temperature=0`) failing attempt as `rejected` for kept stochastic wins missing rejected pairs.
    #[arg(long, default_value_t = false)]
    pub backfill_rejected_greedy: bool,
    /// Anchor-only harvest mode: forces `attempts=1`, `temperature=0.0`, disables curated fallback,
    /// and stamps `data_slice="anchor"` + `origin="rust_base_greedy_anchor_v103"`.
    #[arg(long, default_value_t = false)]
    pub anchors_only: bool,
    /// Enable 1 leak-free compiler-diagnostic self-repair turn when Attempt 0 fails with
    /// `ParseFail` or `CompileFail` (automatically disabled when `--anchors-only` is active).
    #[arg(long, default_value_t = false)]
    pub compiler_repair: bool,
    /// Curated standalone Rust 2024 task bank (`v99` = 568 tasks, `v113` = 1,368 tasks).
    #[arg(long, default_value = "v99")]
    pub bank: String,
}

pub(crate) fn load_task_bank(bank: &str) -> Result<Vec<ExecRustCandidate>> {
    match bank.trim() {
        "v99" => Ok(all_rust_v99_tasks()
            .iter()
            .map(ExecRustCandidate::from)
            .collect()),
        "v113" => Ok(all_rust_v113_candidates()),
        other => bail!("unknown --bank {other:?}; expected 'v99' or 'v113'"),
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub(crate) struct RejectedCandidate {
    pub attempt_index: usize,
    pub failure_class: String,
    pub error_summary: String,
    pub response_mode: String,
    pub normalized_response: String,
    pub approx_tokens: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub(crate) enum CkptStatus {
    Kept,
    KeptFallback,
    FailedAllAttempts,
    DroppedTokCap,
    DroppedFirewall,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub(crate) struct DistillCkptRecord {
    pub task_id: String,
    pub family: String,
    pub status: CkptStatus,
    #[serde(default)]
    pub response_mode: Option<String>,
    pub attempts_tried: usize,
    pub winning_attempt: Option<usize>,
    pub approx_tokens: Option<usize>,
    pub reason: Option<String>,
    pub row: Option<Value>,
    #[serde(default)]
    pub rejected_attempts: Vec<RejectedCandidate>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DistillRustRftProvenance {
    pub schema_version: String,
    pub teacher: String,
    pub tasks_total: usize,
    pub tasks_processed: usize,
    pub kept_rows: usize,
    pub kept_thinking_rows: usize,
    pub kept_direct_rft_rows: usize,
    pub kept_fallback_direct_rows: usize,
    pub failed_all_attempts: usize,
    pub dropped_tok_cap: usize,
    pub dropped_firewall: usize,
    pub resumed_from_ckpt: usize,
    #[serde(default)]
    pub orpo_paired_rows: usize,
    pub attempts_per_task: usize,
    pub temperature: f64,
    pub top_p: f64,
    pub max_tokens: usize,
    pub max_keep_tokens: usize,
    pub fallback_curated_direct: bool,
    pub seed: u64,
    pub family_kept_counts: BTreeMap<String, usize>,
    pub output_train_jsonl: String,
    pub output_ckpt_jsonl: String,
}

#[derive(Debug, Clone)]
pub(crate) struct ParsedCandidate {
    pub response_mode: &'static str,
    pub code: String,
    pub normalized_response: String,
    pub approx_tokens: usize,
}

/// Format the user prompt identically to `eval_spoke::format_rust_bench_user` and `rust_v98_exec`.
#[must_use]
pub(crate) fn format_task_user_prompt(prompt: &str, signature: &str) -> String {
    format!(
        "{}\n\nRequired signature:\n```rust\n{}\n```",
        prompt.trim(),
        signature.trim()
    )
}

/// Format full ChatML prompt with `RUST_V98_SYSTEM_PROMPT`.
#[must_use]
pub(crate) fn format_task_chatml(user_prompt: &str) -> String {
    format!(
        "<|im_start|>system\n{RUST_V98_SYSTEM_PROMPT}<|im_end|>\n\
         <|im_start|>user\n{user_prompt}<|im_end|>\n\
         <|im_start|>assistant\n"
    )
}

/// Estimate ChatML row token length (`(prompt + response + system) / 4`).
#[must_use]
pub(crate) fn estimate_row_tokens(user_prompt: &str, response: &str) -> usize {
    (user_prompt.len() + response.len() + RUST_V98_SYSTEM_PROMPT.len()) / 4
}

fn is_test_only_attr(trimmed_attr: &str) -> bool {
    trimmed_attr.starts_with("#[cfg(test)]")
        || trimmed_attr == "#[test]"
        || trimmed_attr.starts_with("#[test]")
}

fn update_code_brace_depth(
    line: &str,
    saw_brace: &mut bool,
    saw_semi_at_zero: &mut bool,
    depth: &mut usize,
) {
    let stripped = vox_corpus::corpus::rust_bench::strip_comments_and_strings(line);
    for b in stripped.bytes() {
        match b {
            b'{' => {
                *saw_brace = true;
                *depth += 1;
            }
            b'}' => {
                *depth = depth.saturating_sub(1);
            }
            b';' if !*saw_brace && *depth == 0 => {
                *saw_semi_at_zero = true;
            }
            _ => {}
        }
    }
}

/// Strip `///` outer doc comments, top-level `#[cfg(test)]` items/modules (including semicolon
/// items like `#[cfg(test)]\nuse super::*;`), and bare `#[test]` functions (including multi-attribute
/// headers and functions containing `'{'` / `'}'` / `'"'` literals) from teacher Rust code so
/// `verify_standalone_rust_2024` can append `task.test_code` without collisions.
#[must_use]
pub(crate) fn strip_cfg_test_and_doctests(code: &str) -> String {
    let mut kept_lines: Vec<&str> = Vec::new();
    let mut pending_attrs: Vec<&str> = Vec::new();
    let mut pending_has_test_attr = false;
    let mut skipping_test_item = false;
    let mut test_item_saw_brace = false;
    let mut test_item_depth: usize = 0;

    for line in code.lines() {
        let trimmed = line.trim_start();
        if skipping_test_item {
            let mut saw_semi = false;
            update_code_brace_depth(
                line,
                &mut test_item_saw_brace,
                &mut saw_semi,
                &mut test_item_depth,
            );
            if (test_item_saw_brace && test_item_depth == 0) || (!test_item_saw_brace && saw_semi) {
                skipping_test_item = false;
            }
            continue;
        }
        if trimmed.starts_with("///") {
            continue;
        }
        if trimmed.starts_with("#[") && !trimmed.starts_with("#![") {
            if is_test_only_attr(trimmed) {
                pending_has_test_attr = true;
            }
            pending_attrs.push(line.trim_end());
            continue;
        }
        if !pending_attrs.is_empty() {
            if trimmed.is_empty() {
                pending_attrs.push("");
                continue;
            }
            if pending_has_test_attr {
                pending_attrs.clear();
                pending_has_test_attr = false;
                skipping_test_item = true;
                test_item_saw_brace = false;
                test_item_depth = 0;
                let mut saw_semi = false;
                update_code_brace_depth(
                    line,
                    &mut test_item_saw_brace,
                    &mut saw_semi,
                    &mut test_item_depth,
                );
                if (test_item_saw_brace && test_item_depth == 0)
                    || (!test_item_saw_brace && saw_semi)
                {
                    skipping_test_item = false;
                }
                continue;
            }
            kept_lines.append(&mut pending_attrs);
        }
        kept_lines.push(line.trim_end());
    }
    if !pending_attrs.is_empty() && !pending_has_test_attr {
        kept_lines.append(&mut pending_attrs);
    }
    kept_lines.join("\n").trim().to_string()
}

/// Strip any embedded fenced code blocks (` ```...``` `) inside `<think>...</think>` while
/// preserving genuine prose lines verbatim.
#[must_use]
pub(crate) fn strip_fenced_blocks_from_think(raw_think: &str) -> String {
    let mut kept_lines = Vec::new();
    let mut in_fence = false;
    let mut prev_blank = false;
    for line in raw_think.lines() {
        let trimmed = line.trim_start();
        if trimmed.starts_with("```") {
            in_fence = !in_fence;
            continue;
        }
        if in_fence {
            continue;
        }
        let is_blank = line.trim().is_empty();
        if is_blank {
            if !prev_blank && !kept_lines.is_empty() {
                kept_lines.push("");
            }
            prev_blank = true;
        } else {
            kept_lines.push(line.trim_end());
            prev_blank = false;
        }
    }
    kept_lines.join("\n").trim().to_string()
}

/// Extract genuine `<think>...</think>` (`thinking_code`) OR native Qwen3.5 `<think>\n\n</think>\n\n`
/// (`direct_code`) paired with fenced Rust code. Rejects unclosed/truncated `<think>` blocks and
/// empty code.
#[cfg(test)]
pub(crate) fn parse_rft_completion(
    raw: &str,
    user_prompt: &str,
    max_keep_tokens: usize,
) -> std::result::Result<ParsedCandidate, String> {
    parse_rft_completion_with_opts(raw, user_prompt, max_keep_tokens, false, None)
}

/// Parameterized RFT completion parser supporting `--require-thinking` and `--max-think-chars`.
pub(crate) fn parse_rft_completion_with_opts(
    raw: &str,
    user_prompt: &str,
    max_keep_tokens: usize,
    require_thinking: bool,
    max_think_chars: Option<usize>,
) -> std::result::Result<ParsedCandidate, String> {
    if raw.contains("<think>") && !raw.contains("</think>") {
        return Err("unclosed/truncated <think> block".to_string());
    }
    let code = strip_cfg_test_and_doctests(&extract_candidate_code(raw));
    if code.trim().is_empty() {
        return Err("empty extracted Rust code".to_string());
    }

    let (response_mode, normalized_response) = if has_reasoning_trace(raw) {
        let start = raw.find("<think>").ok_or("missing <think>")?;
        let rest = &raw[start + "<think>".len()..];
        let end = rest.find("</think>").ok_or("missing </think>")?;
        let think_body = strip_fenced_blocks_from_think(&rest[..end]);
        if let Some(cap) = max_think_chars
            && think_body.len() > cap
        {
            return Err(format!(
                "think_body exceeded max_think_chars ({} > {cap})",
                think_body.len()
            ));
        }
        if think_body.len() >= 16 {
            (
                "thinking_code",
                format!(
                    "<think>\n{think_body}\n</think>\n\n```rust\n{}\n```",
                    code.trim()
                ),
            )
        } else if require_thinking {
            return Err("thinking trace missing or too short (< 16 chars)".to_string());
        } else {
            (
                "direct_code",
                format!("<think>\n\n</think>\n\n```rust\n{}\n```", code.trim()),
            )
        }
    } else if require_thinking {
        return Err("missing required <think>...</think> reasoning trace".to_string());
    } else {
        (
            "direct_code",
            format!("<think>\n\n</think>\n\n```rust\n{}\n```", code.trim()),
        )
    };

    let approx_tokens = estimate_row_tokens(user_prompt, &normalized_response);
    if approx_tokens > max_keep_tokens {
        return Err(format!(
            "tok_cap exceeded: ~{approx_tokens} > {max_keep_tokens}"
        ));
    }
    Ok(ParsedCandidate {
        response_mode,
        code,
        normalized_response,
        approx_tokens,
    })
}

/// Build the `vox_dogfood_v1` JSON row ready for `train.jsonl`.
pub(crate) fn build_rft_train_row(
    task: &ExecRustCandidate,
    teacher: &str,
    origin: &str,
    source: &str,
    user_prompt: &str,
    cand: &ParsedCandidate,
    attempt_idx: Option<usize>,
) -> Value {
    json!({
        "id": task.id,
        "prompt": user_prompt,
        "response": cand.normalized_response,
        "instruction": user_prompt,
        "output": cand.normalized_response,
        "system_prompt": RUST_V98_SYSTEM_PROMPT,
        "messages": [
            {"role": "system", "content": RUST_V98_SYSTEM_PROMPT},
            {"role": "user", "content": user_prompt},
            {"role": "assistant", "content": cand.normalized_response}
        ],
        "category": "rust_authoring",
        "origin": origin,
        "source": source,
        "lane": "vox_rust_authoring",
        "response_mode": cand.response_mode,
        "task_family": format!("rust_v99:{}", task.family),
        "rating": 5,
        "difficulty": 2,
        "mix_weight": 1.0,
        "schema_version": "vox_dogfood_v1",
        "data_slice": "rust_rft_exec_verified_v99",
        "verification_tier": "rustc_2024_test_passed",
        "teacher": teacher,
        "attempt_index": attempt_idx,
        "approx_tokens": cand.approx_tokens,
    })
}

/// Fail-closed firewall check over full normalized response AND extracted Rust code.
pub(crate) fn row_hits_heldout_firewall(
    firewall: &HeldoutFirewall,
    task: &ExecRustCandidate,
    response_mode: &str,
    origin: &str,
    user_prompt: &str,
    response: &str,
    extracted_code: &str,
) -> Option<String> {
    let thresholds = DecontaminateThresholds::default();
    let base_row = V7CorpusRow {
        id: task.id.to_string(),
        category: "rust_authoring".to_string(),
        origin: origin.to_string(),
        response_mode: response_mode.to_string(),
        lane: "vox_rust_authoring".to_string(),
        task_family: format!("rust_v99:{}", task.family),
        source: "distill_rust_rft".to_string(),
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
    if extracted_code != response {
        let mut raw_row = base_row;
        raw_row.response = extracted_code.to_string();
        if let Some(hit) = firewall.check_row(&raw_row, &thresholds) {
            return Some(format!("{hit:?}"));
        }
    }
    None
}

/// Load existing checkpoint records, cleanly dropping a truncated last line if present.
pub(crate) fn load_checkpoint(ckpt_path: &Path) -> Result<HashMap<String, DistillCkptRecord>> {
    let mut map = HashMap::new();
    if !ckpt_path.is_file() {
        return Ok(map);
    }
    let file = std::fs::File::open(ckpt_path)
        .with_context(|| format!("opening checkpoint {}", ckpt_path.display()))?;
    let reader = BufReader::new(file);
    let lines: Vec<String> = reader.lines().collect::<std::io::Result<_>>()?;
    let last_idx = lines.len().saturating_sub(1);
    for (idx, line) in lines.into_iter().enumerate() {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        match serde_json::from_str::<DistillCkptRecord>(trimmed) {
            Ok(rec) => {
                map.insert(rec.task_id.clone(), rec);
            }
            Err(err) if idx == last_idx => {
                eprintln!(
                    "[distill-rust-rft] ignoring torn trailing ckpt line at {}: {err}",
                    ckpt_path.display()
                );
            }
            Err(err) => {
                bail!(
                    "corrupt checkpoint record at line {} of {}: {err}",
                    idx + 1,
                    ckpt_path.display()
                );
            }
        }
    }
    Ok(map)
}

fn append_checkpoint_record(ckpt_file: &mut std::fs::File, rec: &DistillCkptRecord) -> Result<()> {
    let line = serde_json::to_string(rec)?;
    writeln!(ckpt_file, "{line}")?;
    ckpt_file.flush()?;
    ckpt_file.sync_data()?;
    Ok(())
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

fn deterministic_task_seed(base_seed: u64, task_id: &str, attempt: usize) -> u64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for b in task_id.as_bytes() {
        h ^= u64::from(*b);
        h = h.wrapping_mul(0x0100_0000_01b3);
    }
    base_seed ^ h.wrapping_add(attempt as u64)
}

/// Evaluate up to `K` candidate completions produced by `sample_attempt(attempt_idx, attempt_seed)`
/// for one task, returning a verified trajectory within token budget (or curated direct fallback
/// when `fallback_curated_direct == true`).
#[cfg(test)]
#[allow(clippy::too_many_arguments)]
pub(crate) fn distill_single_task(
    task: &ExecRustCandidate,
    teacher: &str,
    attempts: usize,
    max_keep_tokens: usize,
    fallback_curated_direct: bool,
    base_seed: u64,
    firewall: &HeldoutFirewall,
    sample_attempt: impl FnMut(usize, u64) -> Result<String>,
) -> Result<DistillCkptRecord> {
    distill_single_task_with_opts(
        task,
        teacher,
        attempts,
        max_keep_tokens,
        fallback_curated_direct,
        false,
        None,
        base_seed,
        firewall,
        sample_attempt,
    )
}

/// Evaluate up to `K` candidate completions for one task with optional thinking/think-length gates.
fn classify_exec_failure(outcome: &ExecVerifyOutcome) -> Option<(&'static str, &str)> {
    match outcome {
        ExecVerifyOutcome::Passed { .. } => None,
        ExecVerifyOutcome::ParseFail(e) => Some(("parse_fail", e.as_str())),
        ExecVerifyOutcome::ForbiddenApi(e) => Some(("forbidden_api", e.as_str())),
        ExecVerifyOutcome::CompileFail(e) => Some(("compile_fail", e.as_str())),
        ExecVerifyOutcome::TestFail(e) => Some(("test_fail", e.as_str())),
    }
}

pub(crate) fn select_best_rejected(cands: &[RejectedCandidate]) -> Option<&RejectedCandidate> {
    cands.iter().min_by_key(|c| {
        let non_greedy = u8::from(c.attempt_index != 0);
        let class_rank = match c.failure_class.as_str() {
            "compile_fail" => 0u8,
            "test_fail" => 1,
            "forbidden_api" => 2,
            _ => 3,
        };
        (non_greedy, class_rank, c.attempt_index)
    })
}

fn attach_rejected_to_row(row: &mut Value, rej: &RejectedCandidate) {
    let chosen_resp = row.get("response").and_then(Value::as_str).unwrap_or("");
    if rej.normalized_response == chosen_resp || rej.normalized_response.trim().is_empty() {
        return;
    }
    row["rejected"] = json!(rej.normalized_response);
    row["rejected_failure_class"] = json!(rej.failure_class);
    row["rejected_attempt_index"] = json!(rej.attempt_index);
}

#[cfg(test)]
#[allow(clippy::too_many_arguments)]
pub(crate) fn distill_single_task_with_opts(
    task: &ExecRustCandidate,
    teacher: &str,
    attempts: usize,
    max_keep_tokens: usize,
    fallback_curated_direct: bool,
    require_thinking: bool,
    max_think_chars: Option<usize>,
    base_seed: u64,
    firewall: &HeldoutFirewall,
    sample_attempt: impl FnMut(usize, u64) -> Result<String>,
) -> Result<DistillCkptRecord> {
    distill_single_task_core(
        task,
        teacher,
        attempts,
        0,
        Vec::new(),
        false,
        max_keep_tokens,
        fallback_curated_direct,
        require_thinking,
        max_think_chars,
        base_seed,
        firewall,
        sample_attempt,
    )
}

fn truncate_chars_clean(text: &str, max_chars: usize) -> String {
    if text.chars().count() <= max_chars {
        return text.to_string();
    }
    let mut out: String = text.chars().take(max_chars).collect();
    out.push_str("\n... [truncated]");
    out
}

fn format_compiler_repair_chatml(
    user_prompt: &str,
    prior_assistant_turn: &str,
    repair_feedback: &str,
) -> String {
    let capped_prior = truncate_chars_clean(prior_assistant_turn, 2000);
    format!(
        "<|im_start|>system\n{RUST_V98_SYSTEM_PROMPT}<|im_end|>\n\
         <|im_start|>user\n{user_prompt}<|im_end|>\n\
         <|im_start|>assistant\n{capped_prior}<|im_end|>\n\
         <|im_start|>user\n{repair_feedback}<|im_end|>\n\
         <|im_start|>assistant\n"
    )
}

#[cfg(test)]
#[allow(clippy::too_many_arguments)]
pub(crate) fn distill_single_task_core(
    task: &ExecRustCandidate,
    teacher: &str,
    attempts: usize,
    attempt_offset: usize,
    seed_rejected: Vec<RejectedCandidate>,
    anchors_only: bool,
    max_keep_tokens: usize,
    fallback_curated_direct: bool,
    require_thinking: bool,
    max_think_chars: Option<usize>,
    base_seed: u64,
    firewall: &HeldoutFirewall,
    mut sample_attempt: impl FnMut(usize, u64) -> Result<String>,
) -> Result<DistillCkptRecord> {
    distill_single_task_core_with_repair(
        task,
        teacher,
        attempts,
        attempt_offset,
        seed_rejected,
        anchors_only,
        false,
        max_keep_tokens,
        fallback_curated_direct,
        require_thinking,
        max_think_chars,
        base_seed,
        firewall,
        |attempt_idx, attempt_seed, _prompt_override| sample_attempt(attempt_idx, attempt_seed),
    )
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn distill_single_task_core_with_repair(
    task: &ExecRustCandidate,
    teacher: &str,
    attempts: usize,
    attempt_offset: usize,
    seed_rejected: Vec<RejectedCandidate>,
    anchors_only: bool,
    compiler_repair: bool,
    max_keep_tokens: usize,
    fallback_curated_direct: bool,
    require_thinking: bool,
    max_think_chars: Option<usize>,
    base_seed: u64,
    firewall: &HeldoutFirewall,
    mut sample_attempt: impl FnMut(usize, u64, Option<&str>) -> Result<String>,
) -> Result<DistillCkptRecord> {
    let effective_attempts = if anchors_only { 1 } else { attempts.max(1) };
    let effective_fallback = if anchors_only {
        false
    } else {
        fallback_curated_direct
    };
    let effective_offset = if anchors_only { 0 } else { attempt_offset };
    let effective_repair = compiler_repair && !anchors_only && effective_offset == 0;

    let user_prompt = format_task_user_prompt(&task.prompt, &task.signature);
    if effective_repair
        && let Some(hit) = row_hits_heldout_firewall(
            firewall,
            task,
            "direct_code",
            "rust_rft_repair_prompt_v115",
            &user_prompt,
            &task.signature,
            &task.signature,
        )
    {
        return Ok(DistillCkptRecord {
            task_id: task.id.to_string(),
            family: task.family.to_string(),
            status: CkptStatus::DroppedFirewall,
            response_mode: None,
            attempts_tried: 0,
            winning_attempt: None,
            approx_tokens: None,
            reason: Some(hit),
            row: None,
            rejected_attempts: seed_rejected,
        });
    }

    let mut best: Option<(usize, ParsedCandidate)> = None;
    let mut rejected_attempts = seed_rejected;
    let mut saw_tok_cap_pass = false;
    let mut last_reason: Option<String> = None;
    let mut attempts_tried = effective_offset;
    let mut pending_repair_chatml: Option<String> = None;

    for local_idx in 0..effective_attempts {
        let attempt_idx = effective_offset + local_idx;
        attempts_tried += 1;
        let attempt_seed = deterministic_task_seed(base_seed, &task.id, attempt_idx);
        let raw = sample_attempt(attempt_idx, attempt_seed, None)?;

        let parsed = match parse_rft_completion_with_opts(
            &raw,
            &user_prompt,
            usize::MAX,
            require_thinking,
            max_think_chars,
        ) {
            Ok(c) => c,
            Err(reason) => {
                if effective_repair && pending_repair_chatml.is_none() {
                    let prior_clean = row_hits_heldout_firewall(
                        firewall,
                        task,
                        "direct_code",
                        "rust_rft_repair_raw0_v115",
                        &user_prompt,
                        &raw,
                        &extract_candidate_code(&raw),
                    )
                    .is_none();
                    let prior_body = if prior_clean {
                        raw.as_str()
                    } else {
                        "// [previous output omitted]"
                    };
                    let feedback = format!(
                        "Your previous output could not be parsed as a valid self-contained ```rust fenced solution ({reason}). \
                         Output a complete, self-contained Rust 2024 implementation matching:\n```rust\n{}\n```",
                        task.signature.trim()
                    );
                    pending_repair_chatml = Some(format_compiler_repair_chatml(
                        &user_prompt,
                        prior_body,
                        &feedback,
                    ));
                }
                last_reason = Some(reason);
                continue;
            }
        };

        let verify_outcome = verify_standalone_rust_2024(
            &parsed.code,
            &task.test_code,
            Duration::from_secs(20),
            Duration::from_secs(10),
        );
        if let Some((failure_class, err_msg)) = classify_exec_failure(&verify_outcome) {
            let parsed_passes_firewall = row_hits_heldout_firewall(
                firewall,
                task,
                parsed.response_mode,
                "rust_rft_rejected_v103",
                &user_prompt,
                &parsed.normalized_response,
                &parsed.code,
            )
            .is_none();

            if effective_repair
                && pending_repair_chatml.is_none()
                && matches!(
                    verify_outcome,
                    ExecVerifyOutcome::ParseFail(_) | ExecVerifyOutcome::CompileFail(_)
                )
            {
                let standalone =
                    verify_standalone_rust_2024_compile_only(&parsed.code, Duration::from_secs(20));
                let repair_feedback = match standalone {
                    ExecVerifyOutcome::CompileFail(diag) | ExecVerifyOutcome::ParseFail(diag) => {
                        Some(format!(
                            "Your previous Rust implementation failed to compile under `rustc --edition 2024`:\n```\n{diag}\n```\n\
                             Fix the compiler error(s) and output a complete, self-contained Rust 2024 implementation matching:\n```rust\n{}\n```",
                            task.signature.trim()
                        ))
                    }
                    ExecVerifyOutcome::Passed { .. } => Some(format!(
                        "Your previous Rust implementation compiled standalone, but did not match the exact required public item name, visibility, or type signature. \
                         Output a complete, self-contained Rust 2024 implementation matching this exact signature:\n```rust\n{}\n```",
                        task.signature.trim()
                    )),
                    ExecVerifyOutcome::ForbiddenApi(_) | ExecVerifyOutcome::TestFail(_) => None,
                };
                if let Some(feedback) = repair_feedback {
                    let prior_body = if parsed_passes_firewall {
                        format!("```rust\n{}\n```", parsed.code.trim())
                    } else {
                        "```rust\n// [previous attempt omitted]\n```".to_string()
                    };
                    pending_repair_chatml = Some(format_compiler_repair_chatml(
                        &user_prompt,
                        &prior_body,
                        &feedback,
                    ));
                }
            }

            if parsed.approx_tokens <= max_keep_tokens
                && parsed_passes_firewall
                && !rejected_attempts
                    .iter()
                    .any(|r| r.normalized_response == parsed.normalized_response)
            {
                rejected_attempts.push(RejectedCandidate {
                    attempt_index: attempt_idx,
                    failure_class: failure_class.to_string(),
                    error_summary: err_msg.chars().take(240).collect(),
                    response_mode: parsed.response_mode.to_string(),
                    normalized_response: parsed.normalized_response,
                    approx_tokens: parsed.approx_tokens,
                });
            }
            last_reason = Some(err_msg.to_string());
            continue;
        }

        if parsed.approx_tokens > max_keep_tokens {
            saw_tok_cap_pass = true;
            last_reason = Some(format!(
                "passing candidate exceeded max_keep_tokens (~{} > {})",
                parsed.approx_tokens, max_keep_tokens
            ));
            continue;
        }

        best = Some((attempt_idx, parsed));
        break;
    }

    // Post-loop 1-turn compiler-diagnostic self-repair (`WARNING-04`):
    // Runs only AFTER all `effective_attempts` single-turn attempts fail (never stealing a
    // stochastic 1-turn slot), and normalizes repaired code into `direct_code` (`<think>\n\n</think>`)
    // so single-turn training never supervises CoT prose referencing omitted turn-1 compiler diagnostics.
    if best.is_none()
        && effective_repair
        && let Some(repair_prompt) = pending_repair_chatml.take()
    {
        let repair_attempt_idx = effective_offset + effective_attempts;
        attempts_tried += 1;
        let repair_seed = deterministic_task_seed(base_seed, &task.id, repair_attempt_idx);
        let raw_repair = sample_attempt(repair_attempt_idx, repair_seed, Some(&repair_prompt))?;
        match parse_rft_completion_with_opts(
            &raw_repair,
            &user_prompt,
            usize::MAX,
            false,
            max_think_chars,
        ) {
            Ok(repaired) => {
                let verify_outcome = verify_standalone_rust_2024(
                    &repaired.code,
                    &task.test_code,
                    Duration::from_secs(20),
                    Duration::from_secs(10),
                );
                if let Some((_fc, err_msg)) = classify_exec_failure(&verify_outcome) {
                    last_reason = Some(err_msg.to_string());
                } else {
                    let clean_code = repaired.code.trim().to_string();
                    let direct_resp = format!("<think>\n\n</think>\n\n```rust\n{clean_code}\n```");
                    let direct_tokens = estimate_row_tokens(&user_prompt, &direct_resp);
                    if direct_tokens > max_keep_tokens {
                        saw_tok_cap_pass = true;
                        last_reason = Some(format!(
                            "repaired candidate exceeded max_keep_tokens (~{direct_tokens} > {max_keep_tokens})"
                        ));
                    } else {
                        best = Some((
                            repair_attempt_idx.max(1),
                            ParsedCandidate {
                                response_mode: "direct_code",
                                normalized_response: direct_resp,
                                code: clean_code,
                                approx_tokens: direct_tokens,
                            },
                        ));
                    }
                }
            }
            Err(reason) => {
                last_reason = Some(reason);
            }
        }
    }

    if let Some((winning_attempt, cand)) = best {
        let origin = if anchors_only {
            "rust_base_greedy_anchor_v103"
        } else {
            "rust_rft_distilled_v99"
        };
        if let Some(hit) = row_hits_heldout_firewall(
            firewall,
            task,
            cand.response_mode,
            origin,
            &user_prompt,
            &cand.normalized_response,
            &cand.code,
        ) {
            return Ok(DistillCkptRecord {
                task_id: task.id.to_string(),
                family: task.family.to_string(),
                status: CkptStatus::DroppedFirewall,
                response_mode: Some(cand.response_mode.to_string()),
                attempts_tried,
                winning_attempt: None,
                approx_tokens: Some(cand.approx_tokens),
                reason: Some(hit),
                row: None,
                rejected_attempts,
            });
        }
        let source = format!("distill_rust_rft/{teacher}/{}", task.id);
        let mut row = build_rft_train_row(
            task,
            teacher,
            origin,
            &source,
            &user_prompt,
            &cand,
            Some(winning_attempt),
        );
        if anchors_only {
            row["data_slice"] = json!("anchor");
        } else if let Some(rej) = select_best_rejected(&rejected_attempts) {
            attach_rejected_to_row(&mut row, rej);
        }
        return Ok(DistillCkptRecord {
            task_id: task.id.to_string(),
            family: task.family.to_string(),
            status: CkptStatus::Kept,
            response_mode: Some(cand.response_mode.to_string()),
            attempts_tried,
            winning_attempt: Some(winning_attempt),
            approx_tokens: Some(cand.approx_tokens),
            reason: None,
            row: Some(row),
            rejected_attempts,
        });
    }

    if effective_fallback && !task.impl_code.trim().is_empty() {
        let impl_trimmed = task.impl_code.trim();
        let fallback_verify = verify_standalone_rust_2024(
            impl_trimmed,
            &task.test_code,
            Duration::from_secs(20),
            Duration::from_secs(10),
        );
        if matches!(fallback_verify, ExecVerifyOutcome::Passed { .. }) {
            let normalized_response =
                format!("<think>\n\n</think>\n\n```rust\n{impl_trimmed}\n```");
            let approx_tokens = estimate_row_tokens(&user_prompt, &normalized_response);
            if approx_tokens <= max_keep_tokens {
                let cand = ParsedCandidate {
                    response_mode: "direct_code",
                    code: impl_trimmed.to_string(),
                    normalized_response,
                    approx_tokens,
                };
                let origin = "rust_curated_direct_fallback_v99";
                if let Some(hit) = row_hits_heldout_firewall(
                    firewall,
                    task,
                    cand.response_mode,
                    origin,
                    &user_prompt,
                    &cand.normalized_response,
                    &cand.code,
                ) {
                    return Ok(DistillCkptRecord {
                        task_id: task.id.to_string(),
                        family: task.family.to_string(),
                        status: CkptStatus::DroppedFirewall,
                        response_mode: Some("direct_code".to_string()),
                        attempts_tried,
                        winning_attempt: None,
                        approx_tokens: Some(cand.approx_tokens),
                        reason: Some(hit),
                        row: None,
                        rejected_attempts,
                    });
                }
                let source = format!("curated_rust_fallback/{}", task.id);
                let row =
                    build_rft_train_row(task, teacher, origin, &source, &user_prompt, &cand, None);
                return Ok(DistillCkptRecord {
                    task_id: task.id.to_string(),
                    family: task.family.to_string(),
                    status: CkptStatus::KeptFallback,
                    response_mode: Some("direct_code".to_string()),
                    attempts_tried,
                    winning_attempt: None,
                    approx_tokens: Some(cand.approx_tokens),
                    reason: last_reason,
                    row: Some(row),
                    rejected_attempts,
                });
            }
            saw_tok_cap_pass = true;
            last_reason = Some(format!(
                "fallback curated direct exceeded max_keep_tokens (~{approx_tokens} > {max_keep_tokens})"
            ));
        }
    }

    Ok(DistillCkptRecord {
        task_id: task.id.to_string(),
        family: task.family.to_string(),
        status: if saw_tok_cap_pass {
            CkptStatus::DroppedTokCap
        } else {
            CkptStatus::FailedAllAttempts
        },
        response_mode: None,
        attempts_tried,
        winning_attempt: None,
        approx_tokens: None,
        reason: last_reason,
        row: None,
        rejected_attempts,
    })
}

/// Materialize `train.jsonl` + `provenance.json` deterministically from `ckpt_map` in `tasks` order.
pub(crate) fn materialize_rft_outputs(
    args: &DistillRustRftArgs,
    tasks: &[ExecRustCandidate],
    ckpt_map: &HashMap<String, DistillCkptRecord>,
    resumed_from_ckpt: usize,
) -> Result<DistillRustRftProvenance> {
    std::fs::create_dir_all(&args.output_dir)?;
    let train_path = args.output_dir.join("train.jsonl");
    let prov_path = args.output_dir.join("provenance.json");
    let ckpt_path = args.output_dir.join("distill_ckpt.jsonl");

    let mut kept_rows = 0usize;
    let mut kept_thinking_rows = 0usize;
    let mut kept_direct_rft_rows = 0usize;
    let mut kept_fallback_direct_rows = 0usize;
    let mut failed_all_attempts = 0usize;
    let mut dropped_tok_cap = 0usize;
    let mut dropped_firewall = 0usize;
    let mut orpo_paired_rows = 0usize;
    let mut family_kept_counts: BTreeMap<String, usize> = BTreeMap::new();
    let mut train_out = String::new();
    let mut seen_ids = HashSet::new();

    for task in tasks {
        let Some(rec) = ckpt_map.get(&task.id) else {
            continue;
        };
        if !seen_ids.insert(task.id.as_str()) {
            continue;
        }
        match rec.status {
            CkptStatus::Kept => {
                if let Some(row) = &rec.row {
                    let mut row_val = row.clone();
                    if row_val.get("difficulty").is_none_or(Value::is_null) {
                        row_val["difficulty"] = json!(2);
                    }
                    if row_val
                        .get("rejected")
                        .and_then(Value::as_str)
                        .is_none_or(|s| s.trim().is_empty())
                        && let Some(rej) = select_best_rejected(&rec.rejected_attempts)
                    {
                        attach_rejected_to_row(&mut row_val, rej);
                    }
                    if row_val
                        .get("rejected")
                        .and_then(Value::as_str)
                        .is_some_and(|s| !s.trim().is_empty())
                    {
                        orpo_paired_rows += 1;
                    }
                    train_out.push_str(&serde_json::to_string(&row_val)?);
                    train_out.push('\n');
                    kept_rows += 1;
                    let mode = rec
                        .response_mode
                        .as_deref()
                        .or_else(|| row_val.get("response_mode").and_then(Value::as_str))
                        .unwrap_or("thinking_code");
                    if mode == "direct_code" {
                        kept_direct_rft_rows += 1;
                    } else {
                        kept_thinking_rows += 1;
                    }
                    *family_kept_counts
                        .entry(task.family.to_string())
                        .or_default() += 1;
                }
            }
            CkptStatus::KeptFallback => {
                if let Some(row) = &rec.row {
                    let mut row_val = row.clone();
                    if row_val.get("difficulty").is_none_or(Value::is_null) {
                        row_val["difficulty"] = json!(2);
                    }
                    train_out.push_str(&serde_json::to_string(&row_val)?);
                    train_out.push('\n');
                    kept_rows += 1;
                    kept_fallback_direct_rows += 1;
                    *family_kept_counts
                        .entry(task.family.to_string())
                        .or_default() += 1;
                }
            }
            CkptStatus::FailedAllAttempts => failed_all_attempts += 1,
            CkptStatus::DroppedTokCap => dropped_tok_cap += 1,
            CkptStatus::DroppedFirewall => dropped_firewall += 1,
        }
    }

    std::fs::write(&train_path, train_out)?;
    let prov = DistillRustRftProvenance {
        schema_version: PROVENANCE_SCHEMA.to_string(),
        teacher: args.teacher.clone(),
        tasks_total: tasks.len(),
        tasks_processed: seen_ids.len(),
        kept_rows,
        kept_thinking_rows,
        kept_direct_rft_rows,
        kept_fallback_direct_rows,
        failed_all_attempts,
        dropped_tok_cap,
        dropped_firewall,
        resumed_from_ckpt,
        orpo_paired_rows,
        attempts_per_task: args.attempts.max(1),
        temperature: args.temperature,
        top_p: args.top_p,
        max_tokens: args.max_tokens,
        max_keep_tokens: args.max_keep_tokens,
        fallback_curated_direct: args.fallback_curated_direct,
        seed: args.seed,
        family_kept_counts,
        output_train_jsonl: train_path.display().to_string(),
        output_ckpt_jsonl: ckpt_path.display().to_string(),
    };
    std::fs::write(&prov_path, serde_json::to_string_pretty(&prov)? + "\n")?;
    Ok(prov)
}

#[cfg(feature = "gpu")]
fn resolve_teacher_dir(teacher: &str) -> Result<PathBuf> {
    let candidate = PathBuf::from(teacher);
    if candidate.is_dir() {
        return Ok(candidate);
    }
    let files = vox_populi::mens::hub::download_model_blocking(teacher)
        .with_context(|| format!("resolving teacher model '{teacher}'"))?;
    Ok(files.cache_dir)
}

fn has_unannotated_map_with_or_default(code: &str) -> bool {
    if !code.contains(".or_default()") {
        return false;
    }
    code.lines().any(|line| {
        let trimmed = line.trim();
        trimmed.starts_with("let ")
            && !trimmed.split('=').next().unwrap_or("").contains(':')
            && (trimmed.contains("BTreeMap::new()") || trimmed.contains("HashMap::new()"))
    })
}

fn extract_row_assistant_text(row: &Value) -> Option<&str> {
    if let Some(s) = row.get("response").and_then(Value::as_str)
        && !s.trim().is_empty()
    {
        return Some(s);
    }
    row.get("messages")
        .and_then(Value::as_array)
        .and_then(|msgs| {
            msgs.iter()
                .rev()
                .find(|m| m.get("role").and_then(Value::as_str) == Some("assistant"))
                .and_then(|m| m.get("content").and_then(Value::as_str))
        })
        .filter(|s| !s.trim().is_empty())
}

fn teacher_priority_rank(teacher: &str, attempt_idx: Option<usize>) -> (u8, u8) {
    let model_rank = if teacher.contains("Qwen4") {
        4
    } else if teacher.contains("Qwen3.5") {
        3
    } else if !teacher.is_empty() && !teacher.starts_with("curated") {
        2
    } else {
        1
    };
    let attempt_rank = if attempt_idx == Some(0) { 1 } else { 0 };
    (model_rank, attempt_rank)
}

pub(crate) fn merge_clean_direct_from_files(
    sources: &[PathBuf],
    output_dir: &Path,
    max_keep_tokens: usize,
    tasks: &[ExecRustCandidate],
    firewall: &HeldoutFirewall,
    dedup_best_per_task: bool,
) -> Result<DistillRustRftProvenance> {
    let task_map: HashMap<&str, &ExecRustCandidate> =
        tasks.iter().map(|t| (t.id.as_str(), t)).collect();
    let mut seen_pairs: HashSet<(String, String)> = HashSet::new();
    let mut accepted_per_task: HashMap<&str, usize> = HashMap::new();
    let mut best_teacher_by_task: HashMap<&str, ((u8, u8, usize), Value, &str)> = HashMap::new();
    let mut kept_rows_vec: Vec<Value> = Vec::new();
    let mut family_kept_counts: BTreeMap<String, usize> = BTreeMap::new();

    let mut kept_teacher_rows = 0usize;
    let mut kept_curated_rows = 0usize;
    let mut failed_verify = 0usize;
    let mut dropped_tok_cap = 0usize;
    let mut dropped_firewall = 0usize;
    let mut dropped_fallback = 0usize;
    let mut dropped_unannotated_map = 0usize;

    for src_path in sources {
        let file = std::fs::File::open(src_path)
            .with_context(|| format!("opening merge source {}", src_path.display()))?;
        let reader = BufReader::new(file);
        for (line_idx, line_res) in reader.lines().enumerate() {
            let line = line_res?;
            let trimmed = line.trim();
            if trimmed.is_empty() {
                continue;
            }
            let val: Value = serde_json::from_str(trimmed).with_context(|| {
                format!("parsing line {} of {}", line_idx + 1, src_path.display())
            })?;
            let Some(task_id) = val.get("id").and_then(Value::as_str) else {
                continue;
            };
            let Some(&task) = task_map.get(task_id) else {
                continue;
            };
            let origin = val.get("origin").and_then(Value::as_str).unwrap_or("");
            if origin.contains("fallback") {
                dropped_fallback += 1;
                continue;
            }
            let Some(raw_assistant) = extract_row_assistant_text(&val) else {
                continue;
            };
            let code = strip_cfg_test_and_doctests(&extract_candidate_code(raw_assistant));
            let code_trimmed = code.trim();
            if code_trimmed.is_empty() {
                continue;
            }
            if has_unannotated_map_with_or_default(code_trimmed) {
                dropped_unannotated_map += 1;
                continue;
            }
            let code_hash =
                vox_crypto::hex_encode(&vox_crypto::secure_hash(code_trimmed.as_bytes()));
            if !seen_pairs.insert((task.id.to_string(), code_hash)) {
                continue;
            }
            if !matches!(
                verify_standalone_rust_2024(
                    code_trimmed,
                    &task.test_code,
                    Duration::from_secs(20),
                    Duration::from_secs(10),
                ),
                ExecVerifyOutcome::Passed { .. }
            ) {
                failed_verify += 1;
                continue;
            }
            let normalized_response =
                format!("<think>\n\n</think>\n\n```rust\n{code_trimmed}\n```");
            let user_prompt = format_task_user_prompt(&task.prompt, &task.signature);
            let approx_tokens = estimate_row_tokens(&user_prompt, &normalized_response);
            if approx_tokens > max_keep_tokens {
                dropped_tok_cap += 1;
                continue;
            }
            let cand = ParsedCandidate {
                response_mode: "direct_code",
                code: code_trimmed.to_string(),
                normalized_response,
                approx_tokens,
            };
            let row_origin = "rust_direct_clean_v99";
            if row_hits_heldout_firewall(
                firewall,
                task,
                cand.response_mode,
                row_origin,
                &user_prompt,
                &cand.normalized_response,
                &cand.code,
            )
            .is_some()
            {
                dropped_firewall += 1;
                continue;
            }
            let teacher = val
                .get("teacher")
                .and_then(Value::as_str)
                .unwrap_or("unknown");
            let attempt_idx = val
                .get("attempt_index")
                .and_then(Value::as_u64)
                .map(|n| n as usize);
            let source = format!("merge_clean_direct/{teacher}/{}", task.id);
            let mut row = build_rft_train_row(
                task,
                teacher,
                row_origin,
                &source,
                &user_prompt,
                &cand,
                attempt_idx,
            );
            row["data_slice"] = json!("rust_direct_clean_v99");
            if dedup_best_per_task {
                let (m_rank, a_rank) = teacher_priority_rank(teacher, attempt_idx);
                // Prefer highest-tier teacher, greedy attempt 0, and clean uncommented code
                let comment_penalty = usize::from(cand.code.contains("//"));
                let score = (m_rank, a_rank, 1usize.saturating_sub(comment_penalty));
                let replace = best_teacher_by_task
                    .get(task.id.as_str())
                    .is_none_or(|(prev_score, _, _)| score > *prev_score);
                if replace {
                    best_teacher_by_task
                        .insert(task.id.as_str(), (score, row, task.family.as_str()));
                }
                *accepted_per_task.entry(task.id.as_str()).or_default() = 1;
            } else {
                kept_rows_vec.push(row);
                kept_teacher_rows += 1;
                *accepted_per_task.entry(task.id.as_str()).or_default() += 1;
                *family_kept_counts
                    .entry(task.family.to_string())
                    .or_default() += 1;
            }
        }
    }

    if dedup_best_per_task {
        for task in tasks {
            if let Some((_, row, fam)) = best_teacher_by_task.remove(task.id.as_str()) {
                kept_rows_vec.push(row);
                kept_teacher_rows += 1;
                *family_kept_counts.entry(fam.to_string()).or_default() += 1;
            }
        }
    }

    for task in tasks {
        if accepted_per_task
            .get(task.id.as_str())
            .copied()
            .unwrap_or(0)
            > 0
        {
            continue;
        }
        let code_trimmed = task.impl_code.trim();
        if code_trimmed.is_empty() {
            continue;
        }
        if has_unannotated_map_with_or_default(code_trimmed) {
            dropped_unannotated_map += 1;
            continue;
        }
        let code_hash = vox_crypto::hex_encode(&vox_crypto::secure_hash(code_trimmed.as_bytes()));
        if !seen_pairs.insert((task.id.to_string(), code_hash)) {
            continue;
        }
        if !matches!(
            verify_standalone_rust_2024(
                code_trimmed,
                &task.test_code,
                Duration::from_secs(20),
                Duration::from_secs(10),
            ),
            ExecVerifyOutcome::Passed { .. }
        ) {
            failed_verify += 1;
            continue;
        }
        let normalized_response = format!("<think>\n\n</think>\n\n```rust\n{code_trimmed}\n```");
        let user_prompt = format_task_user_prompt(&task.prompt, &task.signature);
        let approx_tokens = estimate_row_tokens(&user_prompt, &normalized_response);
        if approx_tokens > max_keep_tokens {
            dropped_tok_cap += 1;
            continue;
        }
        let cand = ParsedCandidate {
            response_mode: "direct_code",
            code: code_trimmed.to_string(),
            normalized_response,
            approx_tokens,
        };
        let row_origin = "rust_curated_clean_v99";
        if row_hits_heldout_firewall(
            firewall,
            task,
            cand.response_mode,
            row_origin,
            &user_prompt,
            &cand.normalized_response,
            &cand.code,
        )
        .is_some()
        {
            dropped_firewall += 1;
            continue;
        }
        let source = format!("curated_rust_clean/{}", task.id);
        let mut row = build_rft_train_row(
            task,
            "curated_v99",
            row_origin,
            &source,
            &user_prompt,
            &cand,
            None,
        );
        row["data_slice"] = json!("rust_direct_clean_v99");
        kept_rows_vec.push(row);
        kept_curated_rows += 1;
        *accepted_per_task.entry(task.id.as_str()).or_default() += 1;
        *family_kept_counts
            .entry(task.family.to_string())
            .or_default() += 1;
    }

    std::fs::create_dir_all(output_dir)?;
    let train_path = output_dir.join("train.jsonl");
    let prov_path = output_dir.join("provenance.json");
    let mut train_out = String::new();
    for row in &kept_rows_vec {
        train_out.push_str(&serde_json::to_string(row)?);
        train_out.push('\n');
    }
    std::fs::write(&train_path, train_out)?;

    let kept_rows = kept_teacher_rows + kept_curated_rows;
    let prov = DistillRustRftProvenance {
        schema_version: PROVENANCE_SCHEMA.to_string(),
        teacher: format!("merge_clean_direct({})", sources.len()),
        tasks_total: tasks.len(),
        tasks_processed: accepted_per_task.len(),
        kept_rows,
        kept_thinking_rows: 0,
        kept_direct_rft_rows: kept_teacher_rows,
        kept_fallback_direct_rows: kept_curated_rows,
        failed_all_attempts: failed_verify + dropped_fallback + dropped_unannotated_map,
        dropped_tok_cap,
        dropped_firewall,
        resumed_from_ckpt: 0,
        orpo_paired_rows: 0,
        attempts_per_task: 1,
        temperature: 0.0,
        top_p: 1.0,
        max_tokens: max_keep_tokens,
        max_keep_tokens,
        fallback_curated_direct: false,
        seed: 42,
        family_kept_counts,
        output_train_jsonl: train_path.display().to_string(),
        output_ckpt_jsonl: prov_path.display().to_string(),
    };
    std::fs::write(&prov_path, serde_json::to_string_pretty(&prov)? + "\n")?;
    eprintln!(
        "[merge-clean-direct] kept_rows={} (teacher={} curated={}) tasks_covered={}/{} dropped_fallback={} dropped_unannotated_map={} failed_verify={} dropped_tok_cap={} dropped_firewall={} -> {}",
        prov.kept_rows,
        kept_teacher_rows,
        kept_curated_rows,
        prov.tasks_processed,
        prov.tasks_total,
        dropped_fallback,
        dropped_unannotated_map,
        failed_verify,
        dropped_tok_cap,
        dropped_firewall,
        train_path.display()
    );
    Ok(prov)
}

fn run_merge_clean_direct(args: &DistillRustRftArgs) -> Result<()> {
    let repo_root = find_repo_root()?;
    let firewall = HeldoutFirewall::load_all_spoke_suites(&repo_root)
        .context("loading held-out spoke firewall")?;
    let mut tasks = load_task_bank(&args.bank)?;
    if let Some(lim) = args.limit {
        tasks.truncate(lim);
    }
    let _ = merge_clean_direct_from_files(
        &args.merge_clean_direct,
        &args.output_dir,
        args.max_keep_tokens,
        &tasks,
        &firewall,
        args.dedup_best_per_task,
    )?;
    Ok(())
}

pub(crate) type RetryFailedSeedMap = HashMap<String, (usize, Vec<RejectedCandidate>)>;

pub(crate) fn prepare_ckpt_for_run(
    ckpt_path: &Path,
    no_resume: bool,
    retry_failed: bool,
) -> Result<(HashMap<String, DistillCkptRecord>, RetryFailedSeedMap)> {
    if no_resume {
        if ckpt_path.is_file() {
            std::fs::remove_file(ckpt_path)?;
        }
        return Ok((HashMap::new(), HashMap::new()));
    }
    let mut loaded = load_checkpoint(ckpt_path)?;
    let mut retry_seeds = HashMap::new();
    if retry_failed {
        for (id, rec) in &loaded {
            if !matches!(rec.status, CkptStatus::Kept | CkptStatus::KeptFallback) {
                retry_seeds.insert(
                    id.clone(),
                    (rec.attempts_tried, rec.rejected_attempts.clone()),
                );
            }
        }
        loaded.retain(|_, r| matches!(r.status, CkptStatus::Kept | CkptStatus::KeptFallback));
    }
    Ok((loaded, retry_seeds))
}

/// Run `vox mens corpus distill-rust-rft`.
pub fn run_distill_rust_rft_cli(args: DistillRustRftArgs) -> Result<()> {
    if !args.merge_clean_direct.is_empty() {
        return run_merge_clean_direct(&args);
    }
    #[cfg(not(feature = "gpu"))]
    {
        let _ = args;
        bail!(
            "`vox mens corpus distill-rust-rft` requires `--features gpu`; rebuild with `--features gpu,mens-hf-hub`"
        );
    }

    #[cfg(feature = "gpu")]
    {
        if args.no_prefix_cache {
            // SAFETY: single-threaded CLI entrypoint prior to backend creation.
            #[allow(unsafe_code)]
            unsafe {
                std::env::set_var("VOX_MENS_PREFIX_CACHE", "0");
            }
        }
        let repo_root = find_repo_root()?;
        let firewall = HeldoutFirewall::load_all_spoke_suites(&repo_root)
            .context("loading held-out spoke firewall")?;
        let mut tasks = load_task_bank(&args.bank)?;
        if let Some(lim) = args.limit {
            tasks.truncate(lim);
        }

        std::fs::create_dir_all(&args.output_dir)?;
        let ckpt_path = args.output_dir.join("distill_ckpt.jsonl");
        let (mut ckpt_map, retry_seeds) =
            prepare_ckpt_for_run(&ckpt_path, args.no_resume, args.retry_failed)?;
        let resumed_from_ckpt = tasks
            .iter()
            .filter(|t| ckpt_map.contains_key(&t.id))
            .count();

        let pending: Vec<ExecRustCandidate> = tasks
            .iter()
            .filter(|t| !ckpt_map.contains_key(&t.id))
            .cloned()
            .collect();

        let effective_attempts = if args.anchors_only {
            1
        } else {
            args.attempts.max(1)
        };
        let effective_temp = if args.anchors_only {
            0.0
        } else {
            args.temperature
        };

        if !pending.is_empty() {
            let ckpt_file = std::fs::OpenOptions::new()
                .create(true)
                .append(true)
                .open(&ckpt_path)
                .with_context(|| format!("opening {} for append", ckpt_path.display()))?;
            let ckpt_state = Mutex::new((ckpt_file, ckpt_map));

            eprintln!(
                "[distill-rust-rft] bank={} teacher={} tasks={} pending={} resumed={} attempts={} concurrency={} retry_failed={} anchors_only={} temp={} top_p={} max_tokens={} max_keep_tokens={} require_thinking={} max_think_chars={:?} fallback_curated_direct={}",
                args.bank,
                args.teacher,
                tasks.len(),
                pending.len(),
                resumed_from_ckpt,
                effective_attempts,
                args.concurrency.clamp(1, 8),
                args.retry_failed,
                args.anchors_only,
                effective_temp,
                args.top_p,
                args.max_tokens,
                args.max_keep_tokens,
                args.require_thinking,
                args.max_think_chars,
                args.fallback_curated_direct && !args.anchors_only,
            );

            let run_task_with = |done_idx: usize,
                                 task: &ExecRustCandidate,
                                 infer: &mut dyn FnMut(&str) -> Result<String>|
             -> Result<()> {
                let user_prompt = format_task_user_prompt(&task.prompt, &task.signature);
                let chatml_prompt = format_task_chatml(&user_prompt);
                let (attempt_offset, seed_rejected) =
                    retry_seeds.get(&task.id).cloned().unwrap_or_default();
                let rec = distill_single_task_core_with_repair(
                    task,
                    &args.teacher,
                    effective_attempts,
                    attempt_offset,
                    seed_rejected,
                    args.anchors_only,
                    args.compiler_repair,
                    args.max_keep_tokens,
                    args.fallback_curated_direct,
                    args.require_thinking,
                    args.max_think_chars,
                    args.seed,
                    &firewall,
                    |attempt_idx, attempt_seed, prompt_override| {
                        let attempt_temp = if attempt_idx == 0 || args.anchors_only {
                            0.0
                        } else {
                            effective_temp
                        };
                        let active_prompt = prompt_override.unwrap_or(chatml_prompt.as_str());
                        let mut req_obj = json!({
                            "prompt": active_prompt,
                            "max_tokens": args.max_tokens,
                            "temperature": attempt_temp,
                            "seed": attempt_seed,
                        });
                        if attempt_temp > 0.0 {
                            req_obj["top_p"] = json!(args.top_p);
                        }
                        let raw_resp = infer(&req_obj.to_string())?;
                        Ok(crate::commands::mens::eval_spoke::extract_generated_text(
                            &raw_resp,
                        ))
                    },
                )?;
                let mut guard = ckpt_state
                    .lock()
                    .map_err(|_| anyhow::anyhow!("distill checkpoint mutex poisoned"))?;
                let (ref mut file, ref mut map) = *guard;
                append_checkpoint_record(file, &rec)?;
                let status_label = match (&rec.status, rec.response_mode.as_deref()) {
                    (CkptStatus::Kept, Some("direct_code")) => "kept(direct)",
                    (CkptStatus::Kept, _) => "kept(think)",
                    (CkptStatus::KeptFallback, _) => "kept(fallback)",
                    (CkptStatus::FailedAllAttempts, _) => "fail",
                    (CkptStatus::DroppedTokCap, _) => "tok_cap",
                    (CkptStatus::DroppedFirewall, _) => "firewall",
                };
                map.insert(rec.task_id.clone(), rec);
                if (done_idx + 1) % 10 == 0 || done_idx + 1 == pending.len() {
                    let kept_so_far = map
                        .values()
                        .filter(|r| matches!(r.status, CkptStatus::Kept | CkptStatus::KeptFallback))
                        .count();
                    eprintln!(
                        "  [distill-rust-rft {}/{}] {} -> {} (kept_total={})",
                        done_idx + 1,
                        pending.len(),
                        task.id,
                        status_label,
                        kept_so_far
                    );
                }
                Ok(())
            };

            if let Some(ref endpoint_url) = args.endpoint {
                let endpoint_model = args
                    .endpoint_model
                    .as_deref()
                    .unwrap_or(&args.teacher)
                    .to_string();
                let workers = args.concurrency.clamp(1, 8).min(pending.len());
                let next_idx = AtomicUsize::new(0);
                let completed = AtomicUsize::new(0);
                std::thread::scope(|s| -> Result<()> {
                    let mut handles = Vec::with_capacity(workers);
                    for _ in 0..workers {
                        handles.push(s.spawn(|| -> Result<()> {
                            let mut ep_infer = |req_json: &str| {
                                crate::commands::mens::http_endpoint_infer::infer_via_openai_endpoint(
                                    endpoint_url,
                                    &endpoint_model,
                                    req_json,
                                )
                            };
                            loop {
                                let i = next_idx.fetch_add(1, Ordering::Relaxed);
                                if i >= pending.len() {
                                    break;
                                }
                                let done_n = completed.fetch_add(1, Ordering::Relaxed);
                                run_task_with(done_n, &pending[i], &mut ep_infer)?;
                            }
                            Ok(())
                        }));
                    }
                    for h in handles {
                        h.join()
                            .map_err(|_| anyhow::anyhow!("distill endpoint worker panicked"))??;
                    }
                    Ok(())
                })?;
            } else {
                let teacher_dir = resolve_teacher_dir(&args.teacher)?;
                let (run_res, load_ms) = crate::commands::mens::reasoning_eval::with_backend_timed(
                    &teacher_dir,
                    true,
                    |backend_infer| -> Result<()> {
                        for (idx, task) in pending.iter().enumerate() {
                            run_task_with(idx, task, backend_infer)?;
                        }
                        Ok(())
                    },
                )?;
                run_res?;
                if let Some(ms) = load_ms {
                    eprintln!("[distill-rust-rft] teacher_load_ms={ms}");
                }
            }
            ckpt_map = ckpt_state
                .into_inner()
                .map_err(|_| anyhow::anyhow!("distill checkpoint mutex poisoned"))?
                .1;
        } else {
            eprintln!(
                "[distill-rust-rft] all {} tasks satisfied from checkpoint {}",
                tasks.len(),
                ckpt_path.display()
            );
        }

        if args.backfill_rejected_greedy {
            let backfill_targets: Vec<ExecRustCandidate> = tasks
                .iter()
                .filter(|t| {
                    ckpt_map.get(&t.id).is_some_and(|r| {
                        r.status == CkptStatus::Kept
                            && r.winning_attempt.unwrap_or(0) >= 1
                            && r.rejected_attempts.is_empty()
                            && r.row.as_ref().and_then(|v| v.get("rejected")).is_none()
                    })
                })
                .cloned()
                .collect();
            if !backfill_targets.is_empty() {
                eprintln!(
                    "[distill-rust-rft] backfilling greedy rejected attempts for {} stochastic-win tasks",
                    backfill_targets.len()
                );
                let teacher_dir = resolve_teacher_dir(&args.teacher)?;
                let mut ckpt_file = std::fs::OpenOptions::new()
                    .create(true)
                    .append(true)
                    .open(&ckpt_path)?;
                let (bf_res, _) = crate::commands::mens::reasoning_eval::with_backend_timed(
                    &teacher_dir,
                    true,
                    |backend_infer| -> Result<()> {
                        for (idx, task) in backfill_targets.iter().enumerate() {
                            let user_prompt =
                                format_task_user_prompt(&task.prompt, &task.signature);
                            let chatml_prompt = format_task_chatml(&user_prompt);
                            let seed = deterministic_task_seed(args.seed, &task.id, 0);
                            let req_obj = json!({
                                "prompt": chatml_prompt,
                                "max_tokens": args.max_tokens,
                                "temperature": 0.0,
                                "seed": seed,
                            });
                            let raw_resp = backend_infer(&req_obj.to_string())?;
                            let generated =
                                crate::commands::mens::eval_spoke::extract_generated_text(
                                    &raw_resp,
                                );
                            if let Ok(parsed) = parse_rft_completion_with_opts(
                                &generated,
                                &user_prompt,
                                args.max_keep_tokens,
                                args.require_thinking,
                                args.max_think_chars,
                            ) {
                                let outcome = verify_standalone_rust_2024(
                                    &parsed.code,
                                    &task.test_code,
                                    Duration::from_secs(20),
                                    Duration::from_secs(10),
                                );
                                if let Some((fc, err)) = classify_exec_failure(&outcome)
                                    && row_hits_heldout_firewall(
                                        &firewall,
                                        task,
                                        parsed.response_mode,
                                        "rust_rft_rejected_v103",
                                        &user_prompt,
                                        &parsed.normalized_response,
                                        &parsed.code,
                                    )
                                    .is_none()
                                {
                                    let rej = RejectedCandidate {
                                        attempt_index: 0,
                                        failure_class: fc.to_string(),
                                        error_summary: err.chars().take(240).collect(),
                                        response_mode: parsed.response_mode.to_string(),
                                        normalized_response: parsed.normalized_response,
                                        approx_tokens: parsed.approx_tokens,
                                    };
                                    if let Some(rec) = ckpt_map.get_mut(&task.id) {
                                        if let Some(ref mut row_val) = rec.row {
                                            attach_rejected_to_row(row_val, &rej);
                                        }
                                        rec.rejected_attempts.push(rej);
                                        append_checkpoint_record(&mut ckpt_file, rec)?;
                                    }
                                }
                            }
                            if (idx + 1) % 10 == 0 || idx + 1 == backfill_targets.len() {
                                eprintln!(
                                    "  [backfill-rejected {}/{}] {}",
                                    idx + 1,
                                    backfill_targets.len(),
                                    task.id
                                );
                            }
                        }
                        Ok(())
                    },
                )?;
                bf_res?;
            }
        }

        let prov = materialize_rft_outputs(&args, &tasks, &ckpt_map, resumed_from_ckpt)?;
        eprintln!(
            "[distill-rust-rft] done: kept={}/{} (thinking={} direct_rft={} fallback={}) failed={} tok_cap={} firewall={} -> {}",
            prov.kept_rows,
            prov.tasks_total,
            prov.kept_thinking_rows,
            prov.kept_direct_rft_rows,
            prov.kept_fallback_direct_rows,
            prov.failed_all_attempts,
            prov.dropped_tok_cap,
            prov.dropped_firewall,
            prov.output_train_jsonl
        );
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_task() -> ExecRustCandidate {
        ExecRustCandidate {
            id: "rft_test_clamp_sum".to_string(),
            family: "numeric".to_string(),
            prompt: "Return `a.saturating_add(b).min(cap)`.".to_string(),
            signature: "pub fn clamped_sum(a: u32, b: u32, cap: u32) -> u32".to_string(),
            impl_code: "pub fn clamped_sum(a: u32, b: u32, cap: u32) -> u32 { a.saturating_add(b).min(cap) }".to_string(),
            test_code: "#[cfg(test)] mod tests { use super::*; #[test] fn t() { assert_eq!(clamped_sum(5, 7, 10), 10); assert_eq!(clamped_sum(2, 3, 10), 5); } }".to_string(),
        }
    }

    #[test]
    fn extract_and_length_filter_accepts_native_direct_and_closed_think_rejects_unclosed() {
        let user_prompt =
            format_task_user_prompt("Compute gcd.", "pub fn gcd(a: u64, b: u64) -> u64");
        let unclosed = "<think>Euclidean algorithm never closed";
        assert!(parse_rft_completion(unclosed, &user_prompt, 900).is_err());

        let native_direct = "<think>\n\n</think>\n\n```rust\npub fn gcd(a: u64, b: u64) -> u64 { if b == 0 { a } else { gcd(b, a % b) } }\n```";
        let direct_parsed =
            parse_rft_completion(native_direct, &user_prompt, 900).expect("native direct valid");
        assert_eq!(direct_parsed.response_mode, "direct_code");
        assert!(
            direct_parsed
                .normalized_response
                .starts_with("<think>\n\n</think>\n\n```rust\n")
        );
        assert!(direct_parsed.code.contains("pub fn gcd"));

        let valid_think = "<think>\nUse Euclid's algorithm iteratively with modulo until b reaches 0.\n</think>\n\n```rust\npub fn gcd(mut a: u64, mut b: u64) -> u64 {\n    while b != 0 { let r = a % b; a = b; b = r; }\n    a\n}\n```";
        let parsed = parse_rft_completion(valid_think, &user_prompt, 900).expect("valid thinking");
        assert_eq!(parsed.response_mode, "thinking_code");
        assert!(parsed.approx_tokens <= 900);
        assert!(parsed.code.contains("pub fn gcd"));

        let err =
            parse_rft_completion(valid_think, &user_prompt, 20).expect_err("should hit tok_cap");
        assert!(err.contains("tok_cap exceeded"), "unexpected error: {err}");

        assert!(
            parse_rft_completion_with_opts(native_direct, &user_prompt, 900, true, None).is_err(),
            "require_thinking must reject empty <think> direct_code"
        );

        let think_with_fence = "<think>\nNeed Euclid's algorithm:\n```rust\nlet x = 1;\n```\nHandle b == 0 cleanly.\n</think>\n\n```rust\npub fn gcd(mut a: u64, mut b: u64) -> u64 { while b != 0 { let r = a % b; a = b; b = r; } a }\n```";
        let stripped =
            parse_rft_completion_with_opts(think_with_fence, &user_prompt, 900, true, Some(120))
                .expect("fenced block stripped from think_body");
        assert_eq!(stripped.response_mode, "thinking_code");
        assert!(!stripped.normalized_response.contains("let x = 1;"));
        assert!(
            stripped
                .normalized_response
                .contains("Handle b == 0 cleanly.")
        );

        let too_long =
            parse_rft_completion_with_opts(think_with_fence, &user_prompt, 900, true, Some(10))
                .expect_err("should reject think_body > max_think_chars");
        assert!(too_long.contains("max_think_chars"), "got: {too_long}");

        let task = sample_task();
        let with_cfg_test = "<think>\nUse saturating_add then min.\n</think>\n\n```rust\n/// Doc comment to strip\npub fn clamped_sum(a: u32, b: u32, cap: u32) -> u32 {\n    a.saturating_add(b).min(cap)\n}\n\n#[cfg(test)]\nmod tests {\n    use super::*;\n    #[test]\n    fn extra() { assert_eq!(clamped_sum(1, 2, 5), 3); }\n}\n```";
        let clean_parsed = parse_rft_completion_with_opts(
            with_cfg_test,
            &format_task_user_prompt(&task.prompt, &task.signature),
            900,
            true,
            Some(400),
        )
        .expect("should strip cfg(test) and doctests cleanly");
        assert!(!clean_parsed.code.contains("mod tests"));
        assert!(!clean_parsed.code.contains("/// Doc"));
        assert!(matches!(
            verify_standalone_rust_2024(
                &clean_parsed.code,
                &task.test_code,
                Duration::from_secs(20),
                Duration::from_secs(10),
            ),
            ExecVerifyOutcome::Passed { .. }
        ));
    }

    #[test]
    fn checkpoint_resume_roundtrip_and_torn_line_recovery() {
        let tmp = tempfile::tempdir().expect("tempdir");
        let ckpt = tmp.path().join("distill_ckpt.jsonl");
        let rec = DistillCkptRecord {
            task_id: "rft_test_clamp_sum".to_string(),
            family: "numeric".to_string(),
            status: CkptStatus::Kept,
            response_mode: Some("direct_code".to_string()),
            attempts_tried: 1,
            winning_attempt: Some(0),
            approx_tokens: Some(110),
            reason: None,
            row: Some(json!({"id": "rft_test_clamp_sum", "response": "ok"})),
            rejected_attempts: Vec::new(),
        };
        let mut f = std::fs::File::create(&ckpt).expect("create ckpt");
        append_checkpoint_record(&mut f, &rec).expect("append valid record");
        writeln!(f, "{{\"task_id\":\"torn_half_line").expect("write torn tail");
        drop(f);

        let loaded = load_checkpoint(&ckpt).expect("load ckpt ignoring torn last line");
        assert_eq!(loaded.len(), 1);
        assert!(matches!(
            loaded["rft_test_clamp_sum"].status,
            CkptStatus::Kept
        ));
    }

    #[test]
    fn firewall_reject_and_curated_direct_fallback_work_as_expected() {
        let repo_root = Path::new(env!("CARGO_MANIFEST_DIR"))
            .parent()
            .and_then(Path::parent)
            .expect("repo root");
        let firewall =
            HeldoutFirewall::load_all_spoke_suites(repo_root).expect("load spoke firewall");

        let clean_task = sample_task();
        let kept = distill_single_task(
            &clean_task,
            "Qwen/Qwen3.5-9B",
            3,
            900,
            false,
            42,
            &firewall,
            |attempt, _seed| {
                if attempt == 0 {
                    Ok("<think>\nAdd a and b and ignore cap first.\n</think>\n\n```rust\npub fn clamped_sum(a: u32, b: u32, _cap: u32) -> u32 { a + b }\n```".to_string())
                } else {
                    Ok("<think>\n\n</think>\n\n```rust\npub fn clamped_sum(a: u32, b: u32, cap: u32) -> u32 { a.saturating_add(b).min(cap) }\n```".to_string())
                }
            },
        )
        .expect("distill clean task");
        assert!(
            matches!(kept.status, CkptStatus::Kept),
            "expected Kept, got {kept:#?}"
        );
        assert_eq!(kept.response_mode.as_deref(), Some("direct_code"));
        assert_eq!(kept.winning_attempt, Some(1));

        let fallback_rec = distill_single_task(
            &clean_task,
            "Qwen/Qwen3.5-9B",
            2,
            900,
            true,
            42,
            &firewall,
            |_, _| Ok("<think>truncated mid-thought without closing tag".to_string()),
        )
        .expect("fallback direct task");
        assert!(
            matches!(fallback_rec.status, CkptStatus::KeptFallback),
            "expected KeptFallback, got {fallback_rec:#?}"
        );
        assert_eq!(fallback_rec.response_mode.as_deref(), Some("direct_code"));
        let fallback_row = fallback_rec.row.as_ref().expect("fallback row present");
        assert_eq!(fallback_row["origin"], "rust_curated_direct_fallback_v99");
        assert_eq!(fallback_row["response_mode"], "direct_code");

        let rust_bench_raw =
            std::fs::read_to_string(repo_root.join("mens/data/rust_bench/items.v1.jsonl"))
                .expect("read rust_bench");
        let leaked_item: Value =
            serde_json::from_str(rust_bench_raw.lines().next().expect("item 0"))
                .expect("parse item 0");
        let leak_task = ExecRustCandidate {
            id: "rft_leak_probe".to_string(),
            family: "leak".to_string(),
            prompt: leaked_item["prompt"].as_str().unwrap_or("leak").to_string(),
            signature: leaked_item["signature"]
                .as_str()
                .unwrap_or("pub fn x()")
                .to_string(),
            impl_code: clean_task.impl_code.clone(),
            test_code: clean_task.test_code.clone(),
        };
        let leaked_res = distill_single_task(
            &leak_task,
            "Qwen/Qwen3.5-9B",
            1,
            900,
            true,
            42,
            &firewall,
            |_, _| {
                Ok("<think>\n\n</think>\n\n```rust\npub fn clamped_sum(a: u32, b: u32, cap: u32) -> u32 { a.saturating_add(b).min(cap) }\n```".to_string())
            },
        )
        .expect("distill leak probe");
        assert!(
            matches!(leaked_res.status, CkptStatus::DroppedFirewall),
            "expected DroppedFirewall, got {leaked_res:#?}"
        );

        let leaked_fallback = distill_single_task(
            &leak_task,
            "Qwen/Qwen3.5-9B",
            1,
            900,
            true,
            42,
            &firewall,
            |_, _| Ok("<think>truncated".to_string()),
        )
        .expect("distill leak fallback");
        assert!(
            matches!(leaked_fallback.status, CkptStatus::DroppedFirewall),
            "expected fallback DroppedFirewall, got {leaked_fallback:#?}"
        );
    }

    #[test]
    fn merge_clean_direct_filters_fallback_and_unannotated_map_and_normalizes_empty_think() {
        let repo_root = Path::new(env!("CARGO_MANIFEST_DIR"))
            .parent()
            .and_then(Path::parent)
            .expect("repo root");
        let firewall =
            HeldoutFirewall::load_all_spoke_suites(repo_root).expect("load spoke firewall");
        let task = ExecRustCandidate {
            id: "rft_test_clamp_sum".to_string(),
            family: "numeric".to_string(),
            prompt: "Return `a.saturating_add(b).min(cap)`.".to_string(),
            signature: "pub fn clamped_sum(a: u32, b: u32, cap: u32) -> u32".to_string(),
            impl_code: "pub fn clamped_sum(a: u32, b: u32, cap: u32) -> u32 { a.saturating_add(b).min(cap) }".to_string(),
            test_code: "#[cfg(test)] mod tests { use super::*; #[test] fn t() { assert_eq!(clamped_sum(5, 7, 10), 10); } }".to_string(),
        };
        let bad_or_default = "let mut m = BTreeMap::new();\nm.entry(1).or_default().push(2);";
        assert!(has_unannotated_map_with_or_default(bad_or_default));
        let good_annotated = "let mut m: BTreeMap<usize, Vec<usize>> = BTreeMap::new();\nm.entry(1).or_default().push(2);";
        assert!(!has_unannotated_map_with_or_default(good_annotated));

        let tmp = tempfile::tempdir().expect("tempdir");
        let src = tmp.path().join("src.jsonl");
        let out_dir = tmp.path().join("out");
        let user_prompt = format_task_user_prompt(&task.prompt, &task.signature);

        let fallback_row = json!({
            "id": task.id,
            "origin": "rust_curated_direct_fallback_v99",
            "teacher": "Qwen/Qwen3.5-9B",
            "response": "<think>\n\n</think>\n\n```rust\npub fn clamped_sum(a: u32, b: u32, cap: u32) -> u32 { a.saturating_add(b).min(cap) }\n```",
            "prompt": user_prompt,
        });
        let teacher_think_row = json!({
            "id": task.id,
            "origin": "rust_rft_distilled_v99",
            "teacher": "Qwen4-35B",
            "response": "<think>\nAdd and clamp.\n</think>\n\n```rust\npub fn clamped_sum(a: u32, b: u32, cap: u32) -> u32 {\n    let s = a.saturating_add(b);\n    if s > cap { cap } else { s }\n}\n```",
            "prompt": user_prompt,
        });
        std::fs::write(
            &src,
            format!("{fallback_row}\n{teacher_think_row}\n{teacher_think_row}\n"),
        )
        .expect("write src");

        let prov = merge_clean_direct_from_files(
            &[src],
            &out_dir,
            900,
            std::slice::from_ref(&task),
            &firewall,
            false,
        )
        .expect("merge");
        assert_eq!(prov.kept_rows, 1);
        assert_eq!(prov.kept_thinking_rows, 0);
        assert_eq!(prov.kept_direct_rft_rows, 1);
        assert_eq!(prov.kept_fallback_direct_rows, 0);
        let written = std::fs::read_to_string(out_dir.join("train.jsonl")).expect("read train");
        let parsed: Value = serde_json::from_str(written.lines().next().expect("line 1")).unwrap();
        assert_eq!(parsed["response_mode"], "direct_code");
        assert!(
            parsed["response"]
                .as_str()
                .unwrap()
                .starts_with("<think>\n\n</think>\n\n```rust\n")
        );

        // Verify dedup_best_per_task keeps exactly 1 highest-priority teacher row per task.
        let src_multi = tmp.path().join("src_multi.jsonl");
        let out_dedup = tmp.path().join("out_dedup");
        let qwen35_row = json!({
            "id": task.id,
            "origin": "rust_rft_distilled_v99",
            "teacher": "Qwen/Qwen3.5-9B",
            "attempt_index": 0,
            "response": "<think>\n\n</think>\n\n```rust\npub fn clamped_sum(a: u32, b: u32, cap: u32) -> u32 { a.saturating_add(b).min(cap) }\n```",
            "prompt": user_prompt,
        });
        std::fs::write(&src_multi, format!("{qwen35_row}\n{teacher_think_row}\n"))
            .expect("write src_multi");
        let dedup_prov =
            merge_clean_direct_from_files(&[src_multi], &out_dedup, 900, &[task], &firewall, true)
                .expect("merge dedup");
        assert_eq!(dedup_prov.kept_rows, 1);
        let dedup_written =
            std::fs::read_to_string(out_dedup.join("train.jsonl")).expect("read dedup");
        let dedup_parsed: Value =
            serde_json::from_str(dedup_written.lines().next().expect("line 1")).unwrap();
        assert_eq!(dedup_parsed["teacher"], "Qwen4-35B");
    }

    #[test]
    fn mixed_attempts_capture_rejected_with_failure_class_and_emit_orpo_triple() {
        let repo_root = Path::new(env!("CARGO_MANIFEST_DIR"))
            .parent()
            .and_then(Path::parent)
            .expect("repo root");
        let firewall =
            HeldoutFirewall::load_all_spoke_suites(repo_root).expect("load spoke firewall");
        let task = sample_task();
        let rec = distill_single_task(
            &task,
            "Qwen/Qwen3.5-2B",
            3,
            900,
            false,
            42,
            &firewall,
            |attempt, _seed| {
                if attempt == 0 {
                    Ok("<think>\n\n</think>\n\n```rust\npub fn clamped_sum(a: u32, b: u32, _cap: u32) -> u32 { a + \"oops\" }\n```".to_string())
                } else {
                    Ok("<think>\n\n</think>\n\n```rust\npub fn clamped_sum(a: u32, b: u32, cap: u32) -> u32 { a.saturating_add(b).min(cap) }\n```".to_string())
                }
            },
        )
        .expect("distill mixed");

        assert_eq!(rec.status, CkptStatus::Kept);
        assert_eq!(rec.winning_attempt, Some(1));
        assert_eq!(rec.rejected_attempts.len(), 1);
        assert_eq!(rec.rejected_attempts[0].attempt_index, 0);
        assert_eq!(rec.rejected_attempts[0].failure_class, "compile_fail");

        let row = rec.row.as_ref().expect("kept row");
        assert!(row["prompt"].as_str().is_some_and(|s| !s.is_empty()));
        assert!(
            row["response"]
                .as_str()
                .is_some_and(|s| s.contains(".min(cap)"))
        );
        assert!(row["rejected"].as_str().is_some_and(|s| s.contains("oops")));
        assert_eq!(row["rejected_failure_class"], "compile_fail");
        assert_eq!(row["rejected_attempt_index"], 0);
    }

    #[test]
    fn anchors_only_emits_rustc_verified_greedy_rows_tagged_anchor() {
        let repo_root = Path::new(env!("CARGO_MANIFEST_DIR"))
            .parent()
            .and_then(Path::parent)
            .expect("repo root");
        let firewall =
            HeldoutFirewall::load_all_spoke_suites(repo_root).expect("load spoke firewall");
        let task = sample_task();
        let mut attempts_seen = Vec::new();
        let kept = distill_single_task_core(
            &task,
            "Qwen/Qwen3.5-2B",
            5,
            0,
            Vec::new(),
            true,
            900,
            true,
            false,
            None,
            42,
            &firewall,
            |attempt_idx, _seed| {
                attempts_seen.push(attempt_idx);
                Ok("<think>\n\n</think>\n\n```rust\npub fn clamped_sum(a: u32, b: u32, cap: u32) -> u32 { a.saturating_add(b).min(cap) }\n```".to_string())
            },
        )
        .expect("anchors_only kept");
        assert_eq!(
            attempts_seen,
            vec![0],
            "anchors_only must try only Attempt 0"
        );
        assert_eq!(kept.status, CkptStatus::Kept);
        let row = kept.row.as_ref().expect("row");
        assert_eq!(row["data_slice"], "anchor");
        assert_eq!(row["origin"], "rust_base_greedy_anchor_v103");

        let mut fail_seen = Vec::new();
        let failed = distill_single_task_core(
            &task,
            "Qwen/Qwen3.5-2B",
            5,
            0,
            Vec::new(),
            true,
            900,
            true,
            false,
            None,
            42,
            &firewall,
            |attempt_idx, _seed| {
                fail_seen.push(attempt_idx);
                Ok("<think>\n\n</think>\n\n```rust\npub fn clamped_sum(a: u32, b: u32, _cap: u32) -> u32 { a + b }\n```".to_string())
            },
        )
        .expect("anchors_only fail");
        assert_eq!(fail_seen, vec![0]);
        assert_eq!(
            failed.status,
            CkptStatus::FailedAllAttempts,
            "anchors_only must never use curated fallback"
        );
        assert_eq!(failed.rejected_attempts.len(), 1);
    }

    #[test]
    fn retry_failed_preserves_kept_resamples_only_failed_and_attaches_round1_rejected() {
        let repo_root = Path::new(env!("CARGO_MANIFEST_DIR"))
            .parent()
            .and_then(Path::parent)
            .expect("repo root");
        let firewall =
            HeldoutFirewall::load_all_spoke_suites(repo_root).expect("load spoke firewall");
        let t_fail = sample_task();
        let t_kept = ExecRustCandidate {
            id: "rft_test_kept_already".to_string(),
            family: "numeric".to_string(),
            prompt: "Return `x * 2`.".to_string(),
            signature: "pub fn dbl(x: i32) -> i32".to_string(),
            impl_code: "pub fn dbl(x: i32) -> i32 { x * 2 }".to_string(),
            test_code:
                "#[cfg(test)] mod tests { use super::*; #[test] fn t() { assert_eq!(dbl(3), 6); } }"
                    .to_string(),
        };

        let tmp = tempfile::tempdir().expect("tempdir");
        let ckpt_path = tmp.path().join("distill_ckpt.jsonl");

        // Round 1: t_kept passes Attempt 0; t_fail fails Attempt 0 (compile_fail).
        let r_kept = distill_single_task(
            &t_kept,
            "Qwen/Qwen3.5-2B",
            1,
            900,
            false,
            42,
            &firewall,
            |_, _| {
                Ok(
                    "<think>\n\n</think>\n\n```rust\npub fn dbl(x: i32) -> i32 { x * 2 }\n```"
                        .to_string(),
                )
            },
        )
        .unwrap();
        let r_fail = distill_single_task(
            &t_fail,
            "Qwen/Qwen3.5-2B",
            1,
            900,
            false,
            42,
            &firewall,
            |_, _| Ok("<think>\n\n</think>\n\n```rust\npub fn clamped_sum(a: u32, b: u32, _cap: u32) -> u32 { a + \"bad\" }\n```".to_string()),
        )
        .unwrap();
        assert_eq!(r_kept.status, CkptStatus::Kept);
        assert_eq!(r_fail.status, CkptStatus::FailedAllAttempts);
        assert_eq!(r_fail.rejected_attempts.len(), 1);
        assert_eq!(r_fail.rejected_attempts[0].attempt_index, 0);

        let mut ckpt_f = std::fs::File::create(&ckpt_path).unwrap();
        append_checkpoint_record(&mut ckpt_f, &r_kept).unwrap();
        append_checkpoint_record(&mut ckpt_f, &r_fail).unwrap();
        drop(ckpt_f);

        // Round 2: retry_failed skips t_kept, retries t_fail starting at attempt_offset=1,
        // and attaches Round 1's Attempt 0 failure as rejected.
        let (mut ckpt_map, retry_seeds) = prepare_ckpt_for_run(&ckpt_path, false, true).unwrap();
        assert!(ckpt_map.contains_key(&t_kept.id));
        assert!(!ckpt_map.contains_key(&t_fail.id));

        let tasks = [t_kept, t_fail];
        let mut called_ids = Vec::new();
        let mut seen_attempt_indices = Vec::new();
        for t in &tasks {
            if ckpt_map.contains_key(&t.id) {
                continue;
            }
            called_ids.push(t.id.as_str());
            let (offset, seed_rej) = retry_seeds.get(&t.id).cloned().unwrap_or_default();
            let rec = distill_single_task_core(
                t,
                "Qwen/Qwen3.5-2B",
                2,
                offset,
                seed_rej,
                false,
                900,
                false,
                false,
                None,
                1042,
                &firewall,
                |attempt_idx, _seed| {
                    seen_attempt_indices.push(attempt_idx);
                    Ok("<think>\n\n</think>\n\n```rust\npub fn clamped_sum(a: u32, b: u32, cap: u32) -> u32 { a.saturating_add(b).min(cap) }\n```".to_string())
                },
            )
            .unwrap();
            ckpt_map.insert(rec.task_id.clone(), rec);
        }
        assert_eq!(
            called_ids,
            vec![tasks[1].id.as_str()],
            "kept task must not be resampled"
        );
        assert_eq!(
            seen_attempt_indices,
            vec![1],
            "Round 2 must start at attempt_offset=1"
        );
        let updated = &ckpt_map[&tasks[1].id];
        assert_eq!(updated.status, CkptStatus::Kept);
        assert_eq!(updated.winning_attempt, Some(1));
        let row = updated.row.as_ref().unwrap();
        assert!(row["rejected"].as_str().unwrap().contains("bad"));
        assert_eq!(row["rejected_attempt_index"], 0);
        assert_eq!(row["rejected_failure_class"], "compile_fail");
    }

    #[test]
    fn load_task_bank_supports_v99_and_v113() {
        let v99 = load_task_bank("v99").expect("v99 bank");
        let v113 = load_task_bank("v113").expect("v113 bank");
        assert_eq!(v99.len(), 568);
        assert_eq!(v113.len(), 1368);
        assert!(load_task_bank("unknown").is_err());
    }

    #[test]
    fn strip_cfg_test_and_doctests_strips_bare_top_level_test_fns_and_multi_attrs() {
        let raw = "\
/// Outer doc
pub fn inc(x: i32) -> i32 {
    x + 1
}

#[test]
fn bare_unit_test() {
    assert_eq!(inc(1), 2);
}

#[test]
#[should_panic(expected = \"boom\")]
fn bare_panic_test() {
    if true {
        panic!(\"boom\");
    }
}

pub fn dec(x: i32) -> i32 {
    x - 1
}
";
        let cleaned = strip_cfg_test_and_doctests(raw);
        assert!(cleaned.contains("pub fn inc(x: i32) -> i32"));
        assert!(cleaned.contains("pub fn dec(x: i32) -> i32"));
        assert!(!cleaned.contains("bare_unit_test"), "got: {cleaned}");
        assert!(!cleaned.contains("bare_panic_test"), "got: {cleaned}");
        assert!(!cleaned.contains("#[test]"), "got: {cleaned}");
        assert!(!cleaned.contains("#[should_panic"), "got: {cleaned}");

        // CRITICAL-04 regressions: semicolon #[cfg(test)] items and '{' / '}' / '"' char literals
        let tricky = r#"
#[cfg(test)]
use super::*;

#[test]
fn brace_chars_in_test() {
    let open = '{';
    let quote = '"';
    assert_ne!(open, quote);
}

pub fn solve_after_semi_and_char_braces(x: i32) -> i32 {
    x + 42
}
"#;
        let tricky_cleaned = strip_cfg_test_and_doctests(tricky);
        assert!(
            tricky_cleaned.contains("pub fn solve_after_semi_and_char_braces"),
            "semicolon #[cfg(test)] or char braces ate solution: {tricky_cleaned}"
        );
        assert!(!tricky_cleaned.contains("brace_chars_in_test"));
        assert!(!tricky_cleaned.contains("use super::*;"));
    }

    #[test]
    fn compiler_repair_triggers_leak_free_turn_sets_attempt_1_and_handles_oversized_or_contaminated_attempt0()
     {
        let repo_root = Path::new(env!("CARGO_MANIFEST_DIR"))
            .parent()
            .and_then(Path::parent)
            .expect("repo root");
        let firewall =
            HeldoutFirewall::load_all_spoke_suites(repo_root).expect("load spoke firewall");

        let mut task = sample_task();
        task.test_code = "#[cfg(test)] mod tests { use super::*; const SECRET_TEST_HARNESS_CONST_999: u32 = 10; #[test] fn t() { assert_eq!(clamped_sum(5, 7, SECRET_TEST_HARNESS_CONST_999), 10); } }".to_string();

        // 1. Standalone CompileFail across 2 single-turn attempts -> post-loop repair turn (idx 2)
        //    receives sanitized rustc diagnostic + signature, zero test leakage, and normalizes to direct_code.
        let mut seen_prompts: Vec<Option<String>> = Vec::new();
        let rec = distill_single_task_core_with_repair(
            &task,
            "Qwen/Qwen3.5-4B",
            2,
            0,
            Vec::new(),
            false,
            true,
            900,
            false,
            false,
            None,
            42,
            &firewall,
            |attempt_idx, _seed, prompt_override| {
                seen_prompts.push(prompt_override.map(str::to_string));
                if attempt_idx < 2 {
                    Ok("<think>\n\n</think>\n\n```rust\npub fn clamped_sum(a: u32, b: u32, _cap: u32) -> u32 { a + \"bad_type\" }\n```".to_string())
                } else {
                    Ok("<think>\nLooking at the compiler error E0277 from my previous turn, I will fix it.\n</think>\n\n```rust\npub fn clamped_sum(a: u32, b: u32, cap: u32) -> u32 { a.saturating_add(b).min(cap) }\n```".to_string())
                }
            },
        )
        .expect("repair standalone compile fail");
        assert_eq!(rec.status, CkptStatus::Kept);
        assert_eq!(rec.winning_attempt, Some(2));
        assert_eq!(seen_prompts.len(), 3);
        assert!(seen_prompts[0].is_none());
        assert!(
            seen_prompts[1].is_none(),
            "stochastic attempt 1 must not be hijacked by repair"
        );
        let repair_chatml = seen_prompts[2]
            .as_deref()
            .expect("post-loop repair turn must get repair prompt");
        assert!(repair_chatml.contains(&task.signature));
        assert!(!repair_chatml.contains("SECRET_TEST_HARNESS_CONST_999"));
        assert!(!repair_chatml.contains("vox_rust_v98_sandbox_"));
        let row = rec.row.as_ref().expect("kept row");
        assert_eq!(row["response_mode"], "direct_code");
        assert!(
            !row["response"].as_str().unwrap().contains("previous turn"),
            "repaired chosen response must strip turn-2 CoT referencing omitted turn-1 diagnostics"
        );
        assert!(row["rejected"].as_str().unwrap().contains("bad_type"));
        assert_eq!(row["rejected_failure_class"], "compile_fail");

        // 2. Signature mismatch against `task.test_code` where standalone `rlib` compiles cleanly (`attempts = 1` -> `winning_attempt = Some(1)`):
        //    Repair prompt must ONLY remind of `task.signature` and NEVER leak `task.test_code` stderr!
        let mut sig_prompts: Vec<Option<String>> = Vec::new();
        let rec_sig = distill_single_task_core_with_repair(
            &task,
            "Qwen/Qwen3.5-4B",
            1,
            0,
            Vec::new(),
            false,
            true,
            900,
            false,
            false,
            None,
            42,
            &firewall,
            |attempt_idx, _seed, prompt_override| {
                sig_prompts.push(prompt_override.map(str::to_string));
                if attempt_idx == 0 {
                    Ok("<think>\n\n</think>\n\n```rust\npub fn wrong_fn_name(a: u32, b: u32, cap: u32) -> u32 { a.saturating_add(b).min(cap) }\n```".to_string())
                } else {
                    Ok("<think>\n\n</think>\n\n```rust\npub fn clamped_sum(a: u32, b: u32, cap: u32) -> u32 { a.saturating_add(b).min(cap) }\n```".to_string())
                }
            },
        )
        .expect("repair signature mismatch");
        assert_eq!(rec_sig.status, CkptStatus::Kept);
        assert_eq!(rec_sig.winning_attempt, Some(1));
        let sig_repair = sig_prompts[1].as_deref().expect("signature repair prompt");
        assert!(sig_repair.contains(&task.signature));
        assert!(!sig_repair.contains("SECRET_TEST_HARNESS_CONST_999"));

        // 3. `anchors_only == true` disables `compiler_repair` automatically.
        let mut anchor_calls = 0usize;
        let rec_anchor = distill_single_task_core_with_repair(
            &task,
            "Qwen/Qwen3.5-4B",
            3,
            0,
            Vec::new(),
            true,
            true,
            900,
            false,
            false,
            None,
            42,
            &firewall,
            |_attempt_idx, _seed, prompt_override| {
                anchor_calls += 1;
                assert!(prompt_override.is_none());
                Ok("<think>\n\n</think>\n\n```rust\npub fn clamped_sum(a: u32, b: u32, _cap: u32) -> u32 { a + \"bad\" }\n```".to_string())
            },
        )
        .expect("anchors_only disables repair");
        assert_eq!(anchor_calls, 1);
        assert_eq!(rec_anchor.status, CkptStatus::FailedAllAttempts);

        // 4. `RFT-03`: Oversized Attempt 0 (`approx_tokens > max_keep_tokens`) still repairs to valid `chosen` while omitting `rejected`.
        let huge_think = "Reasoning step ".repeat(300);
        let rec_oversized0 = distill_single_task_core_with_repair(
            &task,
            "Qwen/Qwen3.5-4B",
            1,
            0,
            Vec::new(),
            false,
            true,
            220,
            false,
            false,
            None,
            42,
            &firewall,
            |attempt_idx, _seed, _prompt_override| {
                if attempt_idx == 0 {
                    Ok(format!("<think>\n{huge_think}\n</think>\n\n```rust\npub fn clamped_sum(a: u32, b: u32, _cap: u32) -> u32 {{ a + \"bad\" }}\n```"))
                } else {
                    Ok("<think>\n\n</think>\n\n```rust\npub fn clamped_sum(a: u32, b: u32, cap: u32) -> u32 { a.saturating_add(b).min(cap) }\n```".to_string())
                }
            },
        )
        .expect("oversized attempt 0 repair");
        assert_eq!(rec_oversized0.status, CkptStatus::Kept);
        assert_eq!(rec_oversized0.winning_attempt, Some(1));
        assert!(rec_oversized0.rejected_attempts.is_empty());
        assert!(
            rec_oversized0
                .row
                .as_ref()
                .unwrap()
                .get("rejected")
                .is_none()
        );
    }
}
