//! Exec-verified standalone `std`-only Rust 2024 corpus builder (`RUST-05`).
//!
//! Every candidate row compiles under `rustc --edition 2024 --test` inside an isolated temporary
//! crate with `#![forbid(unsafe_code)]`, passes its unit tests in a cleaned environment, passes
//! `scan_forbidden` (`std::fs`/`process`/`net`/`unsafe`), and clears the 12-suite fail-closed
//! `HeldoutFirewall` (including the expanded 80-item `rust_bench`) with `0` overlaps.

pub mod bank;
pub mod bank_ext;
pub mod bank_v99;

use std::collections::{BTreeMap, HashSet};
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};

struct SandboxDir(PathBuf);

impl SandboxDir {
    fn new() -> std::io::Result<Self> {
        static SEQ: AtomicU64 = AtomicU64::new(0);
        let id = SEQ.fetch_add(1, Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!(
            "vox_rust_v98_sandbox_{}_{}",
            std::process::id(),
            id
        ));
        std::fs::create_dir_all(&dir)?;
        Ok(Self(dir))
    }

    fn path(&self) -> &std::path::Path {
        &self.0
    }
}

impl Drop for SandboxDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

use anyhow::Context;
use rayon::prelude::*;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use xxhash_rust::xxh3::xxh3_128;

use crate::corpus::rust_authoring::{
    check_row_against_firewall, compute_content_digest_hex64, workspace_relative_path,
};
use crate::corpus::rust_bench::scan_forbidden;
use crate::corpus::v7::decontaminate::{DecontaminateThresholds, HeldoutFirewall};
use crate::corpus::v7::ingest::V7CorpusRow;

/// Schema version stamped into [`RustV98ExecProvenance`].
pub const RUST_V98_EXEC_PROVENANCE_SCHEMA: &str = "vox_mens_rust_corpus_v98_v1";

/// System prompt matching `eval_spoke::format_rust_bench_chatml` so trained weights align 1:1.
pub const RUST_V98_SYSTEM_PROMPT: &str = "You are an expert Rust 2024 engineer. Write a clean, self-contained, std-only Rust implementation matching the exact required signature. Output only the Rust code inside a ```rust fenced block.";

/// Candidate problem+implementation+tests fed into the exec-verified builder.
#[derive(Debug, Clone)]
pub struct ExecRustCandidate {
    pub id: String,
    pub family: String,
    pub prompt: String,
    pub signature: String,
    pub impl_code: String,
    pub test_code: String,
}

impl From<&bank::CuratedRustTask> for ExecRustCandidate {
    fn from(t: &bank::CuratedRustTask) -> Self {
        Self {
            id: t.id.to_string(),
            family: t.family.to_string(),
            prompt: t.prompt.to_string(),
            signature: t.signature.to_string(),
            impl_code: t.impl_code.to_string(),
            test_code: t.test_code.to_string(),
        }
    }
}

/// Configuration for [`build_rust_v98_exec_corpus`].
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RustV98ExecConfig {
    pub repo_root: PathBuf,
    pub out_dir: PathBuf,
    pub seed: u64,
    pub max_approx_tokens: usize,
    pub compile_timeout_secs: u64,
    pub run_timeout_secs: u64,
}

impl Default for RustV98ExecConfig {
    fn default() -> Self {
        Self {
            repo_root: PathBuf::from("."),
            out_dir: PathBuf::from("target/dogfood_v98/rust_train"),
            seed: 42,
            max_approx_tokens: 1024,
            compile_timeout_secs: 20,
            run_timeout_secs: 10,
        }
    }
}

/// Drop reason reported by [`verify_standalone_rust_2024`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ExecVerifyOutcome {
    Passed { passed_tests: usize },
    ParseFail(String),
    ForbiddenApi(String),
    CompileFail(String),
    TestFail(String),
}

/// Provenance report emitted by [`build_rust_v98_exec_corpus`].
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RustV98ExecProvenance {
    pub schema_version: String,
    pub candidates_evaluated: usize,
    pub kept_exec_verified: usize,
    pub thinking_mode_rows: usize,
    pub direct_mode_rows: usize,
    pub dropped_parse_fail: usize,
    pub dropped_forbidden_api: usize,
    pub dropped_compile_fail: usize,
    pub dropped_test_fail: usize,
    pub dropped_over_token_cap: usize,
    pub dropped_decontaminated: usize,
    pub dropped_duplicate: usize,
    pub rust_bench_overlaps: usize,
    pub output_path: String,
    pub output_sha256: String,
    pub slice_histogram: BTreeMap<String, usize>,
}

fn wait_child_with_timeout(
    child: &mut std::process::Child,
    timeout: Duration,
) -> std::io::Result<Option<std::process::ExitStatus>> {
    let start = Instant::now();
    loop {
        if let Some(status) = child.try_wait()? {
            return Ok(Some(status));
        }
        if start.elapsed() >= timeout {
            let _ = child.kill();
            let _ = child.wait();
            return Ok(None);
        }
        std::thread::sleep(Duration::from_millis(10));
    }
}

fn apply_sandbox_env(cmd: &mut Command) {
    let keep = ["PATH", "HOME", "RUSTUP_HOME", "CARGO_HOME", "TMPDIR"];
    let preserved: Vec<(String, std::ffi::OsString)> = keep
        .iter()
        .filter_map(|k| std::env::var_os(k).map(|v| ((*k).to_string(), v)))
        .collect();
    cmd.env_clear();
    for (k, v) in preserved {
        cmd.env(k, v);
    }
}

fn parse_passed_test_count(stdout: &str) -> Option<usize> {
    for line in stdout.lines() {
        let t = line.trim();
        if let Some(rest) = t.strip_prefix("test result: ok.")
            && let Some(num_str) = rest.split("passed").next()
            && let Ok(n) = num_str.trim().parse::<usize>()
        {
            return Some(n);
        }
    }
    None
}

/// Compile and execute `impl_code + test_code` in a clean temporary directory under `rustc --edition 2024 --test`.
pub fn verify_standalone_rust_2024(
    impl_code: &str,
    test_code: &str,
    compile_timeout: Duration,
    run_timeout: Duration,
) -> ExecVerifyOutcome {
    if let Err(err) = syn::parse_file(impl_code) {
        return ExecVerifyOutcome::ParseFail(err.to_string());
    }
    if let Some(hit) = scan_forbidden(impl_code) {
        return ExecVerifyOutcome::ForbiddenApi(hit);
    }
    if let Some(hit) = scan_forbidden(test_code) {
        return ExecVerifyOutcome::ForbiddenApi(hit);
    }

    let tmp = match SandboxDir::new() {
        Ok(d) => d,
        Err(e) => return ExecVerifyOutcome::CompileFail(e.to_string()),
    };
    let src_path = tmp.path().join("lib.rs");
    let bin_path = tmp.path().join(if cfg!(windows) {
        "test_bin.exe"
    } else {
        "test_bin"
    });
    let combined = format!(
        "#![forbid(unsafe_code)]\n{}\n{}\n",
        impl_code.trim(),
        test_code.trim()
    );
    if let Err(e) = std::fs::write(&src_path, combined) {
        return ExecVerifyOutcome::CompileFail(e.to_string());
    }

    let mut compile_cmd = Command::new("rustc");
    compile_cmd
        .arg("--edition")
        .arg("2024")
        .arg("--test")
        .arg("--crate-type")
        .arg("bin")
        .arg(&src_path)
        .arg("-o")
        .arg(&bin_path)
        .current_dir(tmp.path())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    apply_sandbox_env(&mut compile_cmd);

    let mut compile_child = match compile_cmd.spawn() {
        Ok(c) => c,
        Err(e) => return ExecVerifyOutcome::CompileFail(e.to_string()),
    };
    match wait_child_with_timeout(&mut compile_child, compile_timeout) {
        Ok(Some(st)) if st.success() => {}
        Ok(Some(_)) => {
            let out = compile_child.wait_with_output().ok();
            let msg = out
                .map(|o| String::from_utf8_lossy(&o.stderr).to_string())
                .unwrap_or_else(|| "rustc exited non-zero".to_string());
            return ExecVerifyOutcome::CompileFail(msg);
        }
        Ok(None) => return ExecVerifyOutcome::CompileFail("rustc compile timed out".to_string()),
        Err(e) => return ExecVerifyOutcome::CompileFail(e.to_string()),
    }

    let mut run_cmd = Command::new(&bin_path);
    run_cmd
        .current_dir(tmp.path())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    apply_sandbox_env(&mut run_cmd);

    let mut run_child = match run_cmd.spawn() {
        Ok(c) => c,
        Err(e) => return ExecVerifyOutcome::TestFail(e.to_string()),
    };
    let status = match wait_child_with_timeout(&mut run_child, run_timeout) {
        Ok(Some(st)) => st,
        Ok(None) => return ExecVerifyOutcome::TestFail("test binary timed out".to_string()),
        Err(e) => return ExecVerifyOutcome::TestFail(e.to_string()),
    };
    let out = run_child.wait_with_output().ok();
    let stdout = out
        .as_ref()
        .map(|o| String::from_utf8_lossy(&o.stdout).to_string())
        .unwrap_or_default();
    let stderr = out
        .as_ref()
        .map(|o| String::from_utf8_lossy(&o.stderr).to_string())
        .unwrap_or_default();
    if !status.success() {
        return ExecVerifyOutcome::TestFail(format!("tests failed: {stdout}\n{stderr}"));
    }
    let Some(passed_tests) = parse_passed_test_count(&stdout) else {
        return ExecVerifyOutcome::TestFail(format!("missing test result summary: {stdout}"));
    };
    if passed_tests == 0 {
        return ExecVerifyOutcome::TestFail("0 tests passed".to_string());
    }
    ExecVerifyOutcome::Passed { passed_tests }
}

fn family_difficulty(family: &str) -> u8 {
    match family {
        "math_num"
        | "slice_window"
        | "string_lex"
        | "result_err"
        | "ownership_borrowing"
        | "numeric_precision"
        | "iterator_adapters"
        | "error_recovery" => 2,
        "intervals" | "grouping_map" | "bit_bytes" | "format_parse" | "rust_2024_idioms"
        | "collections_order" | "combinatorics_num" | "parsing_grammar" => 3,
        _ => 5,
    }
}

fn first_concise_sentence(text: &str, max_chars: usize) -> String {
    let trimmed = text.trim();
    let sentence = trimmed
        .split_terminator(". ")
        .next()
        .unwrap_or(trimmed)
        .trim()
        .trim_end_matches('.');
    if sentence.len() <= max_chars {
        return sentence.to_string();
    }
    let mut end = max_chars;
    while end > 0 && !sentence.is_char_boundary(end) {
        end -= 1;
    }
    if let Some(space) = sentence[..end].rfind(' ') {
        end = space;
    }
    sentence[..end].trim().to_string()
}

/// Synthesize a compact, AST-grounded `<think>...</think>` block (~30-55 tokens) so Qwen3.5
/// thinking-mode SFT supervises bare `<|im_start|>assistant\n` alignment matching `eval_spoke`.
fn synthesize_concise_think(cand: &ExecRustCandidate) -> String {
    let mut imports = Vec::new();
    if let Ok(file) = syn::parse_file(&cand.impl_code) {
        for item in file.items {
            if let syn::Item::Use(u) = item {
                let s = quote::quote!(#u).to_string();
                imports.push(
                    s.trim_start_matches("use ")
                        .trim_end_matches(';')
                        .replace(" :: ", "::")
                        .replace(" , ", ", ")
                        .replace("{ ", "{")
                        .replace(" }", "}")
                        .trim()
                        .to_string(),
                );
            }
        }
    }
    let import_summary = if imports.is_empty() {
        "std prelude only".to_string()
    } else {
        imports.join("; ")
    };
    let plan = first_concise_sentence(&cand.prompt, 160);
    format!(
        "<think>\nSignature: `{}`.\nImports: {}.\nPlan: {}; verify exact return type, ownership/borrowing, and empty/boundary cases in std-only Rust 2024.\n</think>",
        cand.signature.trim(),
        import_summary,
        plan
    )
}

fn serialize_exec_row(row: &V7CorpusRow) -> Value {
    let prompt_trimmed = row.prompt.trim();
    let resp_trimmed = row.response.trim();
    json!({
        "id": row.id,
        "prompt": prompt_trimmed,
        "response": resp_trimmed,
        "instruction": prompt_trimmed,
        "output": resp_trimmed,
        "system_prompt": RUST_V98_SYSTEM_PROMPT,
        "messages": [
            {"role": "system", "content": RUST_V98_SYSTEM_PROMPT},
            {"role": "user", "content": prompt_trimmed},
            {"role": "assistant", "content": resp_trimmed}
        ],
        "category": row.category,
        "origin": row.origin,
        "source": row.source,
        "lane": row.lane,
        "response_mode": row.response_mode,
        "task_family": row.task_family,
        "rating": row.rating,
        "difficulty": row.difficulty,
        "mix_weight": row.mix_weight,
        "schema_version": "vox_dogfood_v1",
        "data_slice": "rust_exec_verified_v98",
        "verification_tier": "rustc_2024_test_passed"
    })
}

/// All curated standalone Rust 2024 training tasks (`bank` + `bank_ext` + `bank_v99`, >= 500 tasks).
pub fn all_rust_v99_tasks() -> Vec<bank::CuratedRustTask> {
    let mut tasks = bank::curated_rust_2024_tasks();
    tasks.extend(bank_ext::extended_rust_2024_tasks());
    tasks.extend(bank_v99::v99_rust_2024_tasks());
    tasks
}

/// Build the curated + sandbox-verified Rust 2024 training corpus (`target/dogfood_v98/rust_train/train.jsonl`).
pub fn build_rust_v98_exec_corpus(
    cfg: &RustV98ExecConfig,
) -> anyhow::Result<RustV98ExecProvenance> {
    let tasks = all_rust_v99_tasks();
    let candidates: Vec<ExecRustCandidate> = tasks.iter().map(ExecRustCandidate::from).collect();
    build_rust_v98_exec_corpus_from_candidates(cfg, &candidates)
}

/// Core builder parameterized by `candidates` so unit tests can inject failing/overlapping probes.
pub fn build_rust_v98_exec_corpus_from_candidates(
    cfg: &RustV98ExecConfig,
    candidates: &[ExecRustCandidate],
) -> anyhow::Result<RustV98ExecProvenance> {
    let firewall = HeldoutFirewall::load_all_spoke_suites(&cfg.repo_root)
        .context("fail-closed: load HeldoutFirewall for Rust v9.8 exec corpus")?;
    let thresholds = DecontaminateThresholds::default();

    let compile_to = Duration::from_secs(cfg.compile_timeout_secs.max(1));
    let run_to = Duration::from_secs(cfg.run_timeout_secs.max(1));

    let outcomes: Vec<(usize, ExecVerifyOutcome)> = candidates
        .par_iter()
        .enumerate()
        .map(|(idx, cand)| {
            (
                idx,
                verify_standalone_rust_2024(&cand.impl_code, &cand.test_code, compile_to, run_to),
            )
        })
        .collect();

    let mut dropped_parse_fail = 0usize;
    let mut dropped_forbidden_api = 0usize;
    let mut dropped_compile_fail = 0usize;
    let mut dropped_test_fail = 0usize;
    let mut dropped_over_token_cap = 0usize;
    let mut dropped_decontaminated = 0usize;
    let mut dropped_duplicate = 0usize;
    let mut seen_digests = HashSet::new();
    let mut kept_rows: Vec<(V7CorpusRow, String)> = Vec::new();
    let mut slice_histogram: BTreeMap<String, usize> = BTreeMap::new();
    let mut thinking_mode_rows = 0usize;
    let mut direct_mode_rows = 0usize;

    for (idx, outcome) in outcomes {
        let cand = &candidates[idx];
        match outcome {
            ExecVerifyOutcome::ParseFail(_msg) => {
                #[cfg(test)]
                if cand.id != "leak_probe" {
                    eprintln!("[rust_v98_exec drop parse] {}: {_msg}", cand.id);
                }
                dropped_parse_fail += 1;
                continue;
            }
            ExecVerifyOutcome::ForbiddenApi(_msg) => {
                #[cfg(test)]
                if cand.id != "leak_probe" {
                    eprintln!("[rust_v98_exec drop forbidden] {}: {_msg}", cand.id);
                }
                dropped_forbidden_api += 1;
                continue;
            }
            ExecVerifyOutcome::CompileFail(_msg) => {
                #[cfg(test)]
                if cand.id != "leak_probe" {
                    eprintln!("[rust_v98_exec drop compile] {}: {_msg}", cand.id);
                }
                dropped_compile_fail += 1;
                continue;
            }
            ExecVerifyOutcome::TestFail(_msg) => {
                #[cfg(test)]
                if cand.id != "leak_probe" {
                    eprintln!("[rust_v98_exec drop test] {}: {_msg}", cand.id);
                }
                dropped_test_fail += 1;
                continue;
            }
            ExecVerifyOutcome::Passed { .. } => {}
        }

        let prompt = format!(
            "{}\n\nRequired signature:\n```rust\n{}\n```",
            cand.prompt.trim(),
            cand.signature.trim()
        );
        let use_thinking = idx % 7 != 0;
        let (response, response_mode, think_tokens_est) = if use_thinking {
            let think = synthesize_concise_think(cand);
            debug_assert!(vox_eval::qwen_reasoning::has_reasoning_trace(&think));
            let resp = format!("{think}\n\n```rust\n{}\n```", cand.impl_code.trim());
            let est = (think.len() / 4).max(1);
            (resp, "thinking_code".to_string(), est)
        } else {
            (
                format!("```rust\n{}\n```", cand.impl_code.trim()),
                "code_only".to_string(),
                0usize,
            )
        };

        let approx_tokens = (prompt.len() + response.len() + RUST_V98_SYSTEM_PROMPT.len()) / 4;
        if approx_tokens > cfg.max_approx_tokens {
            #[cfg(test)]
            if cand.id != "leak_probe" {
                eprintln!(
                    "[rust_v98_exec drop tok_cap] {} (~{approx_tokens})",
                    cand.id
                );
            }
            dropped_over_token_cap += 1;
            continue;
        }

        let row = V7CorpusRow {
            id: cand.id.clone(),
            category: "rust_authoring".to_string(),
            origin: "rust_exec_verified_v98".to_string(),
            response_mode,
            lane: "vox_rust_authoring".to_string(),
            task_family: format!("rust_v98:{}", cand.family),
            source: format!("curated_rust_v98/{}", cand.id),
            prompt: prompt.clone(),
            response: response.clone(),
            think_tokens_est,
            construct_tags: vec!["rust_2024".to_string(), cand.family.clone()],
            rating: 5,
            difficulty: Some(family_difficulty(&cand.family)),
            mix_weight: 1.0,
            test_harness: None,
            training_eligible: true,
        };

        if check_row_against_firewall(&firewall, &row, Some(&cand.impl_code), &thresholds) {
            #[cfg(test)]
            if cand.id != "leak_probe" {
                eprintln!("[rust_v98_exec drop firewall] {}", cand.id);
            }
            dropped_decontaminated += 1;
            continue;
        }

        let dedup_digest =
            xxh3_128(format!("{}\0{}", prompt.trim(), cand.impl_code.trim()).as_bytes());
        if !seen_digests.insert(dedup_digest) {
            #[cfg(test)]
            if cand.id != "leak_probe" {
                eprintln!("[rust_v98_exec drop dup] {}", cand.id);
            }
            dropped_duplicate += 1;
            continue;
        }

        if use_thinking {
            thinking_mode_rows += 1;
        } else {
            direct_mode_rows += 1;
        }
        *slice_histogram.entry(cand.family.clone()).or_insert(0) += 1;
        kept_rows.push((row, cand.family.clone()));
    }

    // Double-check 0 overlap against the frozen rust_bench suite explicitly.
    let rust_bench_overlaps = kept_rows
        .iter()
        .filter(|(r, _)| {
            firewall
                .check_row(r, &thresholds)
                .is_some_and(|hit| hit.suite == "rust_bench")
        })
        .count();

    let out_dir = if cfg.out_dir.is_absolute() {
        cfg.out_dir.clone()
    } else {
        cfg.repo_root.join(&cfg.out_dir)
    };
    std::fs::create_dir_all(&out_dir)
        .with_context(|| format!("create rust v98 out_dir {}", out_dir.display()))?;
    let out_path = out_dir.join("train.jsonl");

    let mut buf = String::new();
    for (row, _) in &kept_rows {
        buf.push_str(&serde_json::to_string(&serialize_exec_row(row))?);
        buf.push('\n');
    }
    std::fs::write(&out_path, buf.as_bytes())
        .with_context(|| format!("write rust v98 corpus {}", out_path.display()))?;

    let output_sha256 = compute_content_digest_hex64(buf.as_bytes());
    let output_path = workspace_relative_path(&cfg.repo_root, &out_path);

    Ok(RustV98ExecProvenance {
        schema_version: RUST_V98_EXEC_PROVENANCE_SCHEMA.to_string(),
        candidates_evaluated: candidates.len(),
        kept_exec_verified: kept_rows.len(),
        thinking_mode_rows,
        direct_mode_rows,
        dropped_parse_fail,
        dropped_forbidden_api,
        dropped_compile_fail,
        dropped_test_fail,
        dropped_over_token_cap,
        dropped_decontaminated,
        dropped_duplicate,
        rust_bench_overlaps,
        output_path,
        output_sha256,
        slice_histogram,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn repo_root() -> PathBuf {
        PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .ancestors()
            .nth(2)
            .expect("workspace root")
            .to_path_buf()
    }

    #[test]
    fn verify_rejects_compile_fail_test_fail_and_forbidden_apis() {
        let bad_compile = verify_standalone_rust_2024(
            "pub fn f(x: i32) -> i32 { x + \"oops\" }",
            "#[cfg(test)] mod t { #[test] fn a() {} }",
            Duration::from_secs(15),
            Duration::from_secs(5),
        );
        assert!(matches!(bad_compile, ExecVerifyOutcome::CompileFail(_)));

        let bad_test = verify_standalone_rust_2024(
            "pub fn f(x: i32) -> i32 { x + 2 }",
            "#[cfg(test)] mod t { use super::*; #[test] fn a() { assert_eq!(f(1), 2); } }",
            Duration::from_secs(15),
            Duration::from_secs(5),
        );
        assert!(matches!(bad_test, ExecVerifyOutcome::TestFail(_)));

        let forbidden = verify_standalone_rust_2024(
            "pub fn f() -> usize { std::fs::read_dir(\".\").unwrap().count() }",
            "#[cfg(test)] mod t { #[test] fn a() {} }",
            Duration::from_secs(15),
            Duration::from_secs(5),
        );
        assert!(matches!(forbidden, ExecVerifyOutcome::ForbiddenApi(_)));
    }

    #[test]
    fn builder_drops_heldout_overlap_and_curated_bank_passes_100pct() {
        let root = repo_root();
        let heldout_raw = std::fs::read_to_string(root.join("mens/data/rust_bench/items.v1.jsonl"))
            .expect("read rust_bench");
        let first_item: Value = serde_json::from_str(heldout_raw.lines().next().unwrap()).unwrap();
        let rb_prompt = first_item["prompt"].as_str().unwrap().to_string();
        let rb_sig = first_item["signature"].as_str().unwrap().to_string();
        let rb_ref = first_item["reference"].as_str().unwrap().to_string();

        let tmp = tempfile::tempdir().expect("tempdir");
        let probe = vec![
            ExecRustCandidate {
                id: "leak_probe".to_string(),
                family: "probe".to_string(),
                prompt: rb_prompt,
                signature: rb_sig,
                impl_code: rb_ref,
                test_code: "#[cfg(test)] mod tests { use super::*; #[test] fn ok() { assert_eq!(clamp_val(5, 0, 10), 5); } }".to_string(),
            },
        ];
        let leak_prov = build_rust_v98_exec_corpus_from_candidates(
            &RustV98ExecConfig {
                repo_root: root.clone(),
                out_dir: tmp.path().join("leak_out"),
                ..Default::default()
            },
            &probe,
        )
        .expect("probe build");
        assert_eq!(leak_prov.dropped_decontaminated, 1);
        assert_eq!(leak_prov.kept_exec_verified, 0);

        let full_prov = build_rust_v98_exec_corpus(&RustV98ExecConfig {
            repo_root: root,
            out_dir: tmp.path().join("full_out"),
            ..Default::default()
        })
        .expect("curated rust v98 bank build");
        assert!(
            full_prov.kept_exec_verified >= 500,
            "expected >= 500 exec-verified rows, got {}: {full_prov:#?}",
            full_prov.kept_exec_verified
        );
        assert!(
            full_prov.thinking_mode_rows >= 420,
            "expected >= 420 thinking_mode_rows, got {}",
            full_prov.thinking_mode_rows
        );
        assert!(
            full_prov.direct_mode_rows >= 60,
            "expected >= 60 direct_mode_rows, got {}",
            full_prov.direct_mode_rows
        );
        assert_eq!(full_prov.dropped_parse_fail, 0);
        assert_eq!(full_prov.dropped_forbidden_api, 0);
        assert_eq!(full_prov.dropped_compile_fail, 0);
        assert_eq!(full_prov.dropped_test_fail, 0);
        assert_eq!(full_prov.dropped_over_token_cap, 0);
        assert_eq!(full_prov.dropped_decontaminated, 0);
        assert_eq!(full_prov.rust_bench_overlaps, 0);

        let train_path = tmp.path().join("full_out/train.jsonl");
        assert!(train_path.is_file());
        let train_raw = std::fs::read_to_string(&train_path).expect("read train.jsonl");
        for line in train_raw.lines() {
            let row: Value = serde_json::from_str(line).expect("valid json row");
            let mode = row["response_mode"].as_str().expect("response_mode");
            let resp = row["response"].as_str().expect("response");
            match mode {
                "thinking_code" => {
                    assert!(
                        vox_eval::qwen_reasoning::has_reasoning_trace(resp),
                        "expected reasoning trace for {}",
                        row["id"]
                    );
                }
                "code_only" => {
                    assert!(
                        !vox_eval::qwen_reasoning::has_reasoning_trace(resp),
                        "did not expect reasoning trace for {}",
                        row["id"]
                    );
                }
                other => panic!("unexpected response_mode {other}"),
            }
            let code = crate::corpus::rust_bench::extract_candidate_code(resp);
            assert!(
                !code.trim().is_empty(),
                "empty extracted code for {}",
                row["id"]
            );
            syn::parse_file(&code)
                .unwrap_or_else(|e| panic!("syn::parse_file failed for {}: {e}", row["id"]));
        }
    }
}
