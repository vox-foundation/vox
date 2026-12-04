//! Generate (instruction -> idiomatic Rust) SFT pairs from workspace .rs files,
//! and curate the `v9.7` Rust spoke corpus (`DATA-01`) with `syn::parse_file` validation,
//! orphan-`&self` rejection, forbidden-API filtering, 8-suite decontamination, MinHash+FPS
//! clone capping, and reasoning replay mixing.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};

use anyhow::{Context, bail};
use serde::{Deserialize, Serialize};
use serde_json::json;
use xxhash_rust::xxh3::{xxh3_64, xxh3_64_with_seed, xxh3_128, xxh3_128_with_seed};

use crate::corpus::rust_bench::{extract_candidate_code, scan_forbidden};
use crate::corpus::v7::decontaminate::{DecontaminateThresholds, HeldoutFirewall};
use crate::corpus::v7::ingest::{V7CorpusRow, normalize_jsonl_row};
use crate::corpus::v7::structural_dedup::{
    exact_sorted_jaccard, logarithmic_cluster_cap, minhash_64,
};

/// Build one SFT pair JSON from a function name + its source. Lane: vox_rust_authoring.
pub fn make_authoring_pair(fn_name: &str, rust_src: &str) -> serde_json::Value {
    let instruction = format!("Write an idiomatic Rust function named `{fn_name}`.");
    json!({
        "prompt": instruction,
        "response": format!("```rust\n{rust_src}\n```"),
        "messages": [
            {"role": "user", "content": instruction},
            {"role": "assistant", "content": format!("```rust\n{rust_src}\n```")}
        ],
        "category": "rust_authoring",
        "lane": "vox_rust_authoring",
        "origin": "human",
        "response_mode": "code_only",
        "task_family": "rust_authoring"
    })
}

/// Map a batch of `cargo check` JSON diagnostics back to per-snippet pass/fail.
/// `n` snippets were emitted as modules `snippet_0..snippet_{n-1}`; a snippet
/// fails iff any error diagnostic's span path contains its module name.
pub fn batch_pass_flags(n: usize, error_modules: &[String]) -> Vec<bool> {
    (0..n)
        .map(|i| !error_modules.iter().any(|m| m == &format!("snippet_{}", i)))
        .collect()
}

/// Compile `snippets` together as modules in a throwaway workspace member,
/// reusing the workspace target dir. Returns one pass-flag per snippet.
/// Wraps each snippet in `mod snippet_i { ... }` and parses `cargo check
/// --message-format=json` diagnostics via `batch_pass_flags`.
/// Spawns with the no-flashing-window helper on Windows.
pub fn compile_batch_in_workspace(
    workspace_root: &std::path::Path,
    snippets: &[String],
) -> Vec<bool> {
    run_batch_command_in_workspace(workspace_root, snippets, false)
}

/// Clippy version of `compile_batch_in_workspace`.
pub fn clippy_batch_in_workspace(
    workspace_root: &std::path::Path,
    snippets: &[String],
) -> Vec<bool> {
    run_batch_command_in_workspace(workspace_root, snippets, true)
}

fn run_batch_command_in_workspace(
    workspace_root: &std::path::Path,
    snippets: &[String],
    clippy: bool,
) -> Vec<bool> {
    let n = snippets.len();
    if n == 0 {
        return Vec::new();
    }

    let tmp_dir = workspace_root.join("crates").join("_corpus_verify_tmp");
    let src_dir = tmp_dir.join("src");

    // Create directories
    if let Err(e) = std::fs::create_dir_all(&src_dir) {
        eprintln!(
            "Failed to create directories for compile verification: {}",
            e
        );
        return vec![false; n];
    }

    // Write Cargo.toml
    let cargo_toml_content = r#"[package]
name = "_corpus_verify_tmp"
version = "0.1.0"
edition = "2024"

[dependencies]
anyhow = { workspace = true }
serde = { workspace = true }
serde_json = { workspace = true }
vox-compiler = { path = "../vox-compiler" }
vox-repository = { path = "../vox-repository" }
vox-bounded-fs = { path = "../vox-bounded-fs" }
"#;

    if let Err(e) = std::fs::write(tmp_dir.join("Cargo.toml"), cargo_toml_content) {
        eprintln!("Failed to write Cargo.toml: {}", e);
        let _ = std::fs::remove_dir_all(&tmp_dir);
        return vec![false; n];
    }

    // Write lib.rs declaring all modules and each snippet_i.rs
    let mut lib_content = String::new();
    for (i, snippet_src) in snippets.iter().enumerate().take(n) {
        lib_content.push_str(&format!("pub mod snippet_{};\n", i));

        if let Err(e) = std::fs::write(src_dir.join(format!("snippet_{}.rs", i)), snippet_src) {
            eprintln!("Failed to write snippet_{}.rs: {}", i, e);
            let _ = std::fs::remove_dir_all(&tmp_dir);
            return vec![false; n];
        }
    }

    if let Err(e) = std::fs::write(src_dir.join("lib.rs"), lib_content) {
        eprintln!("Failed to write lib.rs: {}", e);
        let _ = std::fs::remove_dir_all(&tmp_dir);
        return vec![false; n];
    }

    // Spawn command
    let mut cmd = std::process::Command::new("cargo");
    if clippy {
        cmd.args([
            "clippy",
            "-p",
            "_corpus_verify_tmp",
            "--message-format=json",
            "--",
            "-D",
            "warnings",
        ]);
    } else {
        cmd.args(["check", "-p", "_corpus_verify_tmp", "--message-format=json"]);
    }
    cmd.current_dir(workspace_root);

    // Apply Windows quiet spawn flags (CREATE_NO_WINDOW)
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }

    let output = match cmd.output() {
        Ok(out) => out,
        Err(e) => {
            eprintln!("Failed to execute cargo check/clippy: {}", e);
            let _ = std::fs::remove_dir_all(&tmp_dir);
            return vec![false; n];
        }
    };

    // Parse cargo JSON messages and collect failing snippet names
    let stdout_str = String::from_utf8_lossy(&output.stdout);
    let mut error_modules = std::collections::HashSet::new();

    for line in stdout_str.lines() {
        if let Ok(val) = serde_json::from_str::<serde_json::Value>(line)
            && val.get("reason").and_then(|r| r.as_str()) == Some("compiler-message")
            && let Some(msg) = val.get("message")
        {
            let level = msg.get("level").and_then(|l| l.as_str()).unwrap_or("");
            if level == "error"
                && let Some(spans) = msg.get("spans").and_then(|s| s.as_array())
            {
                for span in spans {
                    if let Some(file_name) = span.get("file_name").and_then(|f| f.as_str())
                        && let Some(start_idx) = file_name.find("snippet_")
                    {
                        let sub = &file_name[start_idx..];
                        let end_idx = sub.find(".rs").unwrap_or(sub.len());
                        let name = &sub[..end_idx];
                        error_modules.insert(name.to_string());
                    }
                }
            }
        }
    }

    // Clean up temporary crate directory
    let _ = std::fs::remove_dir_all(&tmp_dir);

    let error_modules_vec: Vec<String> = error_modules.into_iter().collect();
    batch_pass_flags(n, &error_modules_vec)
}

/// Walk workspace Rust sources and emit `vox_rust_authoring` SFT pairs.
///
/// Uses `extract_rs::walk_and_extract` for extraction, then re-frames each
/// function as a `make_authoring_pair` row (lane = vox_rust_authoring).
/// The function name is extracted from the first `pub fn` / `fn` token in the response.
pub fn corpus_from_workspace(
    workspace_root: &std::path::Path,
) -> anyhow::Result<Vec<serde_json::Value>> {
    let config = crate::corpus::extract_rs::ExtractRsConfig {
        root: workspace_root.join("crates"),
        skip_tests: true,
        ..Default::default()
    };
    let pairs = crate::corpus::extract_rs::walk_and_extract(&config)?;
    let mut out = Vec::with_capacity(pairs.len());
    for pair in &pairs {
        let fn_name = extract_fn_name(&pair.response).unwrap_or_else(|| "unnamed".to_string());
        out.push(make_authoring_pair(&fn_name, &pair.response));
    }
    Ok(out)
}

/// Extract the first function name from a Rust source snippet.
///
/// Finds the `fn ` keyword as a standalone token (start of line or after
/// whitespace), so it handles every modifier combination — `pub fn`,
/// `pub(crate) fn`, `async fn`, `pub async fn`, `const fn`, `unsafe fn`,
/// `pub unsafe fn`, etc. — not just the bare `pub fn` / `fn` prefixes.
fn extract_fn_name(src: &str) -> Option<String> {
    for line in src.lines() {
        let bytes = line.as_bytes();
        let mut search = 0;
        while let Some(rel) = line[search..].find("fn ") {
            let idx = search + rel;
            let boundary_ok = idx == 0 || bytes[idx - 1].is_ascii_whitespace();
            if boundary_ok {
                let rest = &line[idx + 3..];
                let name: String = rest
                    .chars()
                    .take_while(|c| c.is_alphanumeric() || *c == '_')
                    .collect();
                if !name.is_empty() {
                    return Some(name);
                }
            }
            search = idx + 3;
        }
    }
    None
}

/// Raw Rust spoke training sources scanned in priority order by [`build_rust_v97_corpus`].
pub const RAW_RUST_V97_SOURCES: [&str; 3] = [
    "mens/data/mix_sources/rust_source.jsonl",
    "target/dogfood/rust_authoring.validated.jsonl",
    "target/dogfood/rust_pairs.validated.jsonl",
];

/// External reasoning replay sources scanned for ~15–20% `<think>` replay mixing.
const EXTERNAL_REPLAY_SOURCES: [&str; 2] = [
    "mens/data/mix_sources/reasoning_replay.jsonl",
    "target/dogfood_v7/train.jsonl",
];

/// Provenance schema identifier for `v9.7` Rust spoke corpus curation (`DATA-01`).
pub const RUST_V97_PROVENANCE_SCHEMA: &str = "vox_mens_rust_corpus_v97_v1";

/// Configuration for building the curated `v9.7` Rust spoke training corpus (`DATA-01`).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RustV97Config {
    pub repo_root: PathBuf,
    pub out_dir: PathBuf,
    pub target_min_rows: usize,
    pub target_max_rows: usize,
    pub max_approx_tokens: usize,
    pub seed: u64,
}

impl Default for RustV97Config {
    fn default() -> Self {
        Self {
            repo_root: PathBuf::from("."),
            out_dir: PathBuf::from("target/dogfood_v97/rust"),
            target_min_rows: 3500,
            target_max_rows: 5500,
            max_approx_tokens: 1850,
            seed: 42,
        }
    }
}

/// Audit provenance returned by [`build_rust_v97_corpus`].
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RustV97Provenance {
    pub schema_version: String,
    pub raw_rows_scanned: usize,
    pub dropped_parse_fail: usize,
    pub dropped_orphan_self: usize,
    pub dropped_forbidden_api: usize,
    pub dropped_over_token_cap: usize,
    pub dropped_decontaminated: usize,
    pub dropped_dedup_fps: usize,
    pub reasoning_replay_rows: usize,
    pub final_rows: usize,
    pub verification_histogram: BTreeMap<String, usize>,
    pub data_slice_histogram: BTreeMap<String, usize>,
    pub output_path: String,
    pub output_sha256: String,
}

#[derive(Debug, Clone)]
struct CuratedRustRow {
    row: V7CorpusRow,
    code: String,
    data_slice: String,
    verification_tier: String,
    crate_bucket: String,
    construct_kind: String,
    fn_count: usize,
    item_summary: String,
    code_shingles: Vec<u64>,
    surf_3grams: Vec<u64>,
}

fn approx_tokens(prompt: &str, response: &str) -> usize {
    (prompt.len() + response.len()).div_ceil(3)
}

fn has_orphan_self_receiver(items: &[syn::Item]) -> bool {
    for item in items {
        match item {
            syn::Item::Fn(item_fn) => {
                if item_fn
                    .sig
                    .inputs
                    .iter()
                    .any(|arg| matches!(arg, syn::FnArg::Receiver(_)))
                {
                    return true;
                }
            }
            syn::Item::Mod(item_mod) => {
                if let Some((_, sub_items)) = &item_mod.content
                    && has_orphan_self_receiver(sub_items)
                {
                    return true;
                }
            }
            _ => {}
        }
    }
    false
}

fn classify_rust_file(file: &syn::File) -> (String, usize, String) {
    let mut fn_count = 0usize;
    let mut struct_count = 0usize;
    let mut enum_count = 0usize;
    let mut trait_count = 0usize;
    let mut impl_count = 0usize;
    let mut names: Vec<String> = Vec::new();

    for item in &file.items {
        match item {
            syn::Item::Fn(f) => {
                fn_count += 1;
                if names.len() < 4 {
                    names.push(format!("fn {}", f.sig.ident));
                }
            }
            syn::Item::Struct(s) => {
                struct_count += 1;
                if names.len() < 4 {
                    names.push(format!("struct {}", s.ident));
                }
            }
            syn::Item::Enum(e) => {
                enum_count += 1;
                if names.len() < 4 {
                    names.push(format!("enum {}", e.ident));
                }
            }
            syn::Item::Trait(t) => {
                trait_count += 1;
                if names.len() < 4 {
                    names.push(format!("trait {}", t.ident));
                }
            }
            syn::Item::Impl(im) => {
                impl_count += 1;
                for impl_item in &im.items {
                    if let syn::ImplItem::Fn(m) = impl_item {
                        fn_count += 1;
                        if names.len() < 4 {
                            names.push(format!("method {}", m.sig.ident));
                        }
                    }
                }
            }
            _ => {}
        }
    }

    let kind = if file.items.len() > 1 {
        "multi_item"
    } else if impl_count > 0 {
        "impl"
    } else if trait_count > 0 {
        "trait"
    } else if enum_count > 0 {
        "enum"
    } else if struct_count > 0 {
        "struct"
    } else if fn_count > 0 {
        "fn"
    } else {
        "other"
    };

    let summary = if names.is_empty() {
        format!("{} top-level Rust item(s)", file.items.len())
    } else {
        names.join(", ")
    };

    (kind.to_string(), fn_count, summary)
}

fn extract_crate_bucket(source: &str, category: &str) -> String {
    let norm = source.replace('\\', "/");
    if let Some(rest) = norm.strip_prefix("crates/")
        && let Some(crate_name) = rest.split('/').next()
        && !crate_name.is_empty()
    {
        return crate_name.to_string();
    }
    if !category.trim().is_empty() {
        return category.trim().to_ascii_lowercase();
    }
    "workspace".to_string()
}

fn rust_code_shingles(code: &str) -> Vec<u64> {
    let mut toks: Vec<String> = Vec::new();
    let bytes = code.as_bytes();
    let mut i = 0usize;
    while i < bytes.len() {
        let b = bytes[i];
        if b.is_ascii_whitespace() {
            i += 1;
            continue;
        }
        if b == b'/' && i + 1 < bytes.len() && bytes[i + 1] == b'/' {
            while i < bytes.len() && bytes[i] != b'\n' {
                i += 1;
            }
            continue;
        }
        if b.is_ascii_alphabetic() || b == b'_' {
            let start = i;
            while i < bytes.len() && (bytes[i].is_ascii_alphanumeric() || bytes[i] == b'_') {
                i += 1;
            }
            let ident = &code[start..i];
            let norm = match ident {
                "pub" | "fn" | "struct" | "enum" | "impl" | "trait" | "for" | "while" | "loop"
                | "match" | "if" | "else" | "let" | "mut" | "const" | "async" | "await"
                | "return" | "use" | "mod" | "where" | "type" | "Result" | "Option" | "Ok"
                | "Err" | "Some" | "None" | "Vec" | "String" | "str" | "Self" | "self" => {
                    ident.to_string()
                }
                _ => "$ID".to_string(),
            };
            toks.push(norm);
            continue;
        }
        if b.is_ascii_digit() {
            while i < bytes.len() && (bytes[i].is_ascii_alphanumeric() || bytes[i] == b'_') {
                i += 1;
            }
            toks.push("$NUM".to_string());
            continue;
        }
        if b == b'"' {
            i += 1;
            while i < bytes.len() {
                if bytes[i] == b'\\' {
                    i += 2;
                } else if bytes[i] == b'"' {
                    i += 1;
                    break;
                } else {
                    i += 1;
                }
            }
            toks.push("$STR".to_string());
            continue;
        }
        let ch = code[i..].chars().next().unwrap_or(' ');
        toks.push(ch.to_string());
        i += ch.len_utf8();
    }

    if toks.is_empty() {
        return Vec::new();
    }
    let k = 5.min(toks.len());
    let mut out: Vec<u64> = toks
        .windows(k)
        .map(|w| xxh3_64(w.join("\u{1f}").as_bytes()))
        .collect();
    out.sort_unstable();
    out.dedup();
    out
}

fn surface_word_3grams(prompt: &str, code: &str) -> Vec<u64> {
    let mut toks: Vec<String> = Vec::new();
    for text in [prompt, code] {
        for w in text.split_whitespace() {
            let norm: String = w
                .chars()
                .filter(|c| c.is_alphanumeric() || *c == '_')
                .flat_map(char::to_lowercase)
                .collect();
            if !norm.is_empty() {
                toks.push(norm);
            }
        }
    }
    if toks.is_empty() {
        return Vec::new();
    }
    let k = 3.min(toks.len());
    let mut out: Vec<u64> = toks
        .windows(k)
        .map(|w| xxh3_64(w.join("\u{1f}").as_bytes()))
        .collect();
    out.sort_unstable();
    out.dedup();
    out
}

fn lsh_bands_16x4(sig: &[u32; 64]) -> [u64; 16] {
    let mut bands = [0u64; 16];
    for (b, slot) in bands.iter_mut().enumerate() {
        let base = b * 4;
        let mut bytes = [0u8; 17];
        bytes[0] = b as u8;
        for r in 0..4 {
            bytes[1 + r * 4..5 + r * 4].copy_from_slice(&sig[base + r].to_le_bytes());
        }
        *slot = xxh3_64(&bytes);
    }
    bands
}

fn greedy_fps_indices(
    members: &[usize],
    k_max: usize,
    surf_3grams: &[Vec<u64>],
    priority: &[usize],
    seed: u64,
) -> Vec<usize> {
    if members.len() <= k_max {
        return members.to_vec();
    }
    if k_max == 0 {
        return Vec::new();
    }

    let first = *members
        .iter()
        .max_by_key(|&&idx| {
            let tie = xxh3_64_with_seed(&idx.to_le_bytes(), seed);
            (priority[idx], surf_3grams[idx].len(), tie)
        })
        .expect("non-empty members");

    let mut selected = Vec::with_capacity(k_max);
    selected.push(first);
    let mut is_sel: HashSet<usize> = HashSet::with_capacity(k_max);
    is_sel.insert(first);

    let mut min_dist: Vec<f64> = members
        .iter()
        .map(|&idx| {
            if idx == first {
                0.0
            } else {
                1.0 - exact_sorted_jaccard(&surf_3grams[idx], &surf_3grams[first])
            }
        })
        .collect();

    while selected.len() < k_max {
        let mut best_pos = None;
        let mut best_score = (-1.0_f64, 0usize, 0u64);
        for (pos, &idx) in members.iter().enumerate() {
            if is_sel.contains(&idx) {
                continue;
            }
            let tie = xxh3_64_with_seed(&idx.to_le_bytes(), seed);
            let cand = (min_dist[pos], priority[idx], tie);
            if cand > best_score {
                best_score = cand;
                best_pos = Some(pos);
            }
        }
        let Some(chosen_pos) = best_pos else { break };
        let chosen_idx = members[chosen_pos];
        is_sel.insert(chosen_idx);
        selected.push(chosen_idx);
        for (pos, &idx) in members.iter().enumerate() {
            if !is_sel.contains(&idx) {
                let d = 1.0 - exact_sorted_jaccard(&surf_3grams[idx], &surf_3grams[chosen_idx]);
                if d < min_dist[pos] {
                    min_dist[pos] = d;
                }
            }
        }
    }
    selected
}

pub(crate) fn check_row_against_firewall(
    firewall: &HeldoutFirewall,
    row: &V7CorpusRow,
    extracted_code: Option<&str>,
    thresholds: &DecontaminateThresholds,
) -> bool {
    if firewall.check_row(row, thresholds).is_some() {
        return true;
    }
    if let Some(code) = extracted_code
        && code != row.response
    {
        let mut raw_row = row.clone();
        raw_row.response = code.to_string();
        if firewall.check_row(&raw_row, thresholds).is_some() {
            return true;
        }
    }
    false
}

pub(crate) fn compute_content_digest_hex64(bytes: &[u8]) -> String {
    let hi = xxh3_128(bytes);
    let lo = xxh3_128_with_seed(bytes, 0x9e37_79b9_7f4a_7c15);
    format!("{hi:032x}{lo:032x}")
}

pub(crate) fn workspace_relative_path(repo_root: &Path, target: &Path) -> String {
    let rel = target.strip_prefix(repo_root).unwrap_or(target);
    rel.to_string_lossy().replace('\\', "/")
}

fn serialize_v97_row(item: &CuratedRustRow) -> serde_json::Value {
    let mut obj = item.row.to_dogfood_v1_json();
    obj["lane"] = json!("vox_rust_authoring");
    obj["data_slice"] = json!(item.data_slice);
    obj["verification_tier"] = json!(item.verification_tier);
    obj
}

fn interleave_curated_rows(
    rust_rows: Vec<CuratedRustRow>,
    replay_rows: Vec<CuratedRustRow>,
) -> Vec<CuratedRustRow> {
    if replay_rows.is_empty() {
        return rust_rows;
    }
    if rust_rows.is_empty() {
        return replay_rows;
    }
    let total = rust_rows.len() + replay_rows.len();
    let mut out = Vec::with_capacity(total);
    let (mut ri, mut pi) = (0usize, 0usize);
    for pos in 0..total {
        let want_replay = pi < replay_rows.len() && (pos * replay_rows.len()) / total >= pi;
        if want_replay {
            out.push(replay_rows[pi].clone());
            pi += 1;
        } else if ri < rust_rows.len() {
            out.push(rust_rows[ri].clone());
            ri += 1;
        } else {
            out.push(replay_rows[pi].clone());
            pi += 1;
        }
    }
    out
}

fn synthesize_rust_reasoning_row(src: &CuratedRustRow, idx: usize) -> CuratedRustRow {
    let think_prompt = format!(
        "Plan the Rust types, ownership/borrowing boundaries, and control flow concisely inside `<think>...</think>`, then implement the requested Rust code.\n\n{}",
        src.row.prompt.trim()
    );
    let think_body = format!(
        "<think>\nAnalyze the Rust specification ({kind}) in crate `{crate_b}`.\nIdentify the required declarations ({summary}) and verify that all signatures are self-contained without orphan receivers or forbidden process/fs/net/unsafe APIs.\nStructure the implementation cleanly with idiomatic ownership, explicit error/option handling, and zero unused scaffolding.\n</think>\n\n```rust\n{code}\n```",
        kind = src.construct_kind,
        crate_b = src.crate_bucket,
        summary = src.item_summary,
        code = src.code.trim(),
    );
    let mut row = src.row.clone();
    row.id = format!("rust_v97_think_{idx:05}_{}", row.id);
    row.prompt = think_prompt;
    row.response = think_body;
    row.lane = "vox_rust_authoring".to_string();
    row.response_mode = "reasoning_trace".to_string();
    row.task_family = "rust_reasoning_replay".to_string();
    row.think_tokens_est = 64;
    CuratedRustRow {
        row,
        code: src.code.clone(),
        data_slice: "rust_reasoning_replay_v97".to_string(),
        verification_tier: "syn_parse_verified".to_string(),
        crate_bucket: src.crate_bucket.clone(),
        construct_kind: src.construct_kind.clone(),
        fn_count: src.fn_count,
        item_summary: src.item_summary.clone(),
        code_shingles: Vec::new(),
        surf_3grams: Vec::new(),
    }
}

/// Build the curated `v9.7` Rust spoke training corpus (`DATA-01`) and emit `train_v97.jsonl`.
///
/// Pipeline stages:
/// 1. Fail-closed load of all 8 held-out benchmark suites via
///    [`HeldoutFirewall::load_all_spoke_suites`].
/// 2. Stream raw Rust sources (`rust_source.jsonl`, `rust_authoring.validated.jsonl`,
///    `rust_pairs.validated.jsonl`), skipping missing files gracefully and failing if zero rows.
/// 3. Filter via `syn::parse_file` (in-process, never touching `crates/_corpus_verify_tmp`),
///    orphan `&self`/`&mut self` rejection, [`scan_forbidden`], token cap, and 8-suite firewall.
/// 4. Deduplicate & cap clones using 64-perm Tabulation MinHash + 16×4 LSH + Greedy FPS
///    (reusing `v7::structural_dedup` helpers) and stratified crate/construct budget capping.
/// 5. Mix ~15–20% decontaminated `<think>` reasoning replay rows (external or synthesized).
/// 6. Write `cfg.out_dir.join("train_v97.jsonl")` and return [`RustV97Provenance`].
pub fn build_rust_v97_corpus(cfg: &RustV97Config) -> anyhow::Result<RustV97Provenance> {
    let firewall = HeldoutFirewall::load_all_spoke_suites(&cfg.repo_root)
        .context("load 8-suite held-out decontamination firewall for Rust v9.7 corpus")?;
    let thresholds = DecontaminateThresholds::default();

    let mut raw_rows_scanned = 0usize;
    let mut dropped_parse_fail = 0usize;
    let mut dropped_orphan_self = 0usize;
    let mut dropped_forbidden_api = 0usize;
    let mut dropped_over_token_cap = 0usize;
    let mut dropped_decontaminated = 0usize;
    let mut dropped_dedup_fps = 0usize;

    let mut seen_exact: HashSet<u128> = HashSet::new();
    let mut candidates: Vec<CuratedRustRow> = Vec::new();

    for rel_src in RAW_RUST_V97_SOURCES {
        let src_path = cfg.repo_root.join(rel_src);
        if !src_path.is_file() {
            continue;
        }
        let f = std::fs::File::open(&src_path)
            .with_context(|| format!("open raw Rust source {}", src_path.display()))?;
        let reader = BufReader::new(f);
        for line in reader.lines() {
            let line = line?;
            if line.trim().is_empty() {
                continue;
            }
            let Ok(Some(mut row)) = normalize_jsonl_row(&line, "rust_workspace") else {
                continue;
            };
            raw_rows_scanned += 1;

            let code = extract_candidate_code(&row.response);
            if code.trim().is_empty() {
                dropped_parse_fail += 1;
                continue;
            }

            let Ok(parsed) = syn::parse_file(&code) else {
                dropped_parse_fail += 1;
                continue;
            };

            if has_orphan_self_receiver(&parsed.items) {
                dropped_orphan_self += 1;
                continue;
            }

            if scan_forbidden(&code).is_some() {
                dropped_forbidden_api += 1;
                continue;
            }

            if approx_tokens(&row.prompt, &row.response) > cfg.max_approx_tokens {
                dropped_over_token_cap += 1;
                continue;
            }

            if check_row_against_firewall(&firewall, &row, Some(&code), &thresholds) {
                dropped_decontaminated += 1;
                continue;
            }

            let exact_key = xxh3_128(format!("{}\0{}", row.prompt.trim(), code.trim()).as_bytes());
            if !seen_exact.insert(exact_key) {
                dropped_dedup_fps += 1;
                continue;
            }

            let (construct_kind, fn_count, item_summary) = classify_rust_file(&parsed);
            let crate_bucket = extract_crate_bucket(&row.source, &row.category);
            let code_shingles = rust_code_shingles(&code);
            let surf_3grams = surface_word_3grams(&row.prompt, &code);

            row.lane = "vox_rust_authoring".to_string();
            row.response_mode = "code_only".to_string();
            if row.task_family.trim().is_empty() {
                row.task_family = "rust_authoring".to_string();
            }

            candidates.push(CuratedRustRow {
                row,
                code,
                data_slice: "rust_authoring_v97".to_string(),
                verification_tier: "syn_parse_verified".to_string(),
                crate_bucket,
                construct_kind,
                fn_count,
                item_summary,
                code_shingles,
                surf_3grams,
            });
        }
    }

    if raw_rows_scanned == 0 {
        bail!(
            "build_rust_v97_corpus: scanned 0 raw Rust rows across {:?} under {}",
            RAW_RUST_V97_SOURCES,
            cfg.repo_root.display()
        );
    }

    // Stage 1: 64-perm Tabulation MinHash + 16x4 LSH clustering confirmed by exact Jaccard >= 0.72.
    let n = candidates.len();
    let surf_vecs: Vec<Vec<u64>> = candidates.iter().map(|c| c.surf_3grams.clone()).collect();
    let priorities: Vec<usize> = candidates
        .iter()
        .map(|c| usize::from(c.fn_count >= 2) * 2 + usize::from(c.construct_kind == "multi_item"))
        .collect();

    struct Cluster {
        medoid: usize,
        members: Vec<usize>,
    }
    let mut clusters: Vec<Cluster> = Vec::new();
    let mut lsh_buckets: HashMap<(u8, u64), Vec<usize>> = HashMap::new();

    for idx in 0..n {
        let sig = minhash_64(&candidates[idx].code_shingles);
        let bands = lsh_bands_16x4(&sig);
        let mut cand_cids: Vec<usize> = Vec::new();
        for (b, &bh) in bands.iter().enumerate() {
            if let Some(cids) = lsh_buckets.get(&(b as u8, bh)) {
                cand_cids.extend_from_slice(cids);
            }
        }
        cand_cids.sort_unstable();
        cand_cids.dedup();

        let mut best_cid: Option<(usize, f64)> = None;
        for cid in cand_cids {
            let med = clusters[cid].medoid;
            let jac = exact_sorted_jaccard(
                &candidates[idx].code_shingles,
                &candidates[med].code_shingles,
            );
            if jac >= 0.72 && best_cid.is_none_or(|(_, best_j)| jac > best_j) {
                best_cid = Some((cid, jac));
            }
        }

        if let Some((cid, _)) = best_cid {
            clusters[cid].members.push(idx);
        } else {
            let cid = clusters.len();
            for (b, &bh) in bands.iter().enumerate() {
                lsh_buckets.entry((b as u8, bh)).or_default().push(cid);
            }
            clusters.push(Cluster {
                medoid: idx,
                members: vec![idx],
            });
        }
    }

    let mut cluster_kept_indices: Vec<usize> = Vec::new();
    for cluster in &clusters {
        let cap = logarithmic_cluster_cap(cluster.members.len());
        let chosen = greedy_fps_indices(&cluster.members, cap, &surf_vecs, &priorities, cfg.seed);
        dropped_dedup_fps += cluster.members.len().saturating_sub(chosen.len());
        cluster_kept_indices.extend(chosen);
    }
    cluster_kept_indices.sort_unstable();

    // Stage 2: Reserve ~18% room for reasoning replay and apply stratified crate/construct FPS cap
    // so total `final_rows <= cfg.target_max_rows`.
    let max_replay_budget = (cfg.target_max_rows * 18) / 100;
    let rust_budget = cfg.target_max_rows.saturating_sub(max_replay_budget);

    let final_rust_indices: Vec<usize> = if cluster_kept_indices.len() <= rust_budget {
        cluster_kept_indices
    } else {
        let mut strata: BTreeMap<(String, String), Vec<usize>> = BTreeMap::new();
        for &idx in &cluster_kept_indices {
            let key = (
                candidates[idx].crate_bucket.clone(),
                candidates[idx].construct_kind.clone(),
            );
            strata.entry(key).or_default().push(idx);
        }

        // Round-robin quota allocation across `(crate_bucket, construct_kind)` strata so small
        // crates and rare constructs (`trait`, `impl`, `multi_item`) retain representation.
        let mut quotas: BTreeMap<(String, String), usize> =
            strata.keys().cloned().map(|k| (k, 0usize)).collect();
        let mut remaining = rust_budget;
        while remaining > 0 {
            let mut progressed = false;
            for (k, members) in &strata {
                if remaining == 0 {
                    break;
                }
                let q = quotas.get_mut(k).expect("quota key exists");
                if *q < members.len() {
                    *q += 1;
                    remaining -= 1;
                    progressed = true;
                }
            }
            if !progressed {
                break;
            }
        }

        let mut selected = Vec::with_capacity(rust_budget);
        for (k, members) in &strata {
            let q = quotas[k];
            let chosen = greedy_fps_indices(members, q, &surf_vecs, &priorities, cfg.seed);
            dropped_dedup_fps += members.len().saturating_sub(chosen.len());
            selected.extend(chosen);
        }
        selected.sort_unstable();
        selected
    };

    let rust_rows: Vec<CuratedRustRow> = final_rust_indices
        .into_iter()
        .map(|idx| candidates[idx].clone())
        .collect();

    // Stage 3: Mix ~15–20% reasoning replay rows (external if available, else synthesized from
    // verified multi-function/multi-item Rust rows), decontaminated by the same 8-suite firewall.
    let desired_replay = if rust_rows.is_empty() || cfg.target_max_rows == 0 {
        0
    } else {
        let target_share = ((rust_rows.len() * 18) / 82).max(usize::from(max_replay_budget > 0));
        target_share.min(cfg.target_max_rows.saturating_sub(rust_rows.len()))
    };

    let mut replay_candidates: Vec<CuratedRustRow> = Vec::new();
    let mut seen_replay: HashSet<u128> = HashSet::new();

    if desired_replay > 0 {
        for rel_replay in EXTERNAL_REPLAY_SOURCES {
            let replay_path = cfg.repo_root.join(rel_replay);
            if !replay_path.is_file() {
                continue;
            }
            let f = std::fs::File::open(&replay_path)
                .with_context(|| format!("open reasoning replay {}", replay_path.display()))?;
            let reader = BufReader::new(f);
            for line in reader.lines() {
                let line = line?;
                if line.trim().is_empty() {
                    continue;
                }
                let Ok(Some(mut row)) = normalize_jsonl_row(&line, "reasoning_replay") else {
                    continue;
                };
                let has_closed_think =
                    row.response.contains("<think>") && row.response.contains("</think>");
                let is_replay_like = has_closed_think
                    && (row.response_mode == "reasoning_trace"
                        || matches!(
                            row.category.as_str(),
                            "reasoning_replay" | "math_replay" | "math_symbolic_replay"
                        ));
                if !is_replay_like {
                    continue;
                }
                if approx_tokens(&row.prompt, &row.response) > cfg.max_approx_tokens {
                    continue;
                }
                if check_row_against_firewall(&firewall, &row, None, &thresholds) {
                    dropped_decontaminated += 1;
                    continue;
                }
                let key =
                    xxh3_128(format!("{}\0{}", row.prompt.trim(), row.response.trim()).as_bytes());
                if !seen_replay.insert(key) {
                    continue;
                }
                row.lane = "vox_rust_authoring".to_string();
                row.response_mode = "reasoning_trace".to_string();
                replay_candidates.push(CuratedRustRow {
                    row,
                    code: String::new(),
                    data_slice: "rust_reasoning_replay_v97".to_string(),
                    verification_tier: "reasoning_replay_verified".to_string(),
                    crate_bucket: "replay".to_string(),
                    construct_kind: "reasoning_replay".to_string(),
                    fn_count: 0,
                    item_summary: String::new(),
                    code_shingles: Vec::new(),
                    surf_3grams: Vec::new(),
                });
            }
        }
    }

    // Deterministically order external replay candidates (prefer math/reasoning replay first, then
    // seeded hash tie-break) and take up to `desired_replay`.
    replay_candidates.sort_by_key(|c| {
        let is_pure_replay = matches!(
            c.row.category.as_str(),
            "reasoning_replay" | "math_replay" | "math_symbolic_replay"
        );
        let h = xxh3_64_with_seed(c.row.id.as_bytes(), cfg.seed);
        (std::cmp::Reverse(is_pure_replay), h)
    });
    let mut replay_rows: Vec<CuratedRustRow> =
        replay_candidates.into_iter().take(desired_replay).collect();

    // Synthesize `<think>`-tagged Rust reasoning pairs if no/insufficient external replay rows exist.
    if replay_rows.len() < desired_replay && !rust_rows.is_empty() {
        let mut synth_pool: Vec<&CuratedRustRow> = rust_rows.iter().collect();
        synth_pool.sort_by_key(|c| {
            let multi = c.fn_count >= 2 || c.construct_kind == "multi_item";
            let h = xxh3_64_with_seed(c.row.id.as_bytes(), cfg.seed ^ 0x5151_5151);
            (std::cmp::Reverse(multi), std::cmp::Reverse(c.fn_count), h)
        });
        for (idx, src) in synth_pool.into_iter().enumerate() {
            if replay_rows.len() >= desired_replay {
                break;
            }
            let synth = synthesize_rust_reasoning_row(src, idx);
            if approx_tokens(&synth.row.prompt, &synth.row.response) > cfg.max_approx_tokens {
                continue;
            }
            if check_row_against_firewall(&firewall, &synth.row, Some(&synth.code), &thresholds) {
                dropped_decontaminated += 1;
                continue;
            }
            replay_rows.push(synth);
        }
    }

    let reasoning_replay_rows = replay_rows.len();
    let final_interleaved = interleave_curated_rows(rust_rows, replay_rows);

    std::fs::create_dir_all(&cfg.out_dir)
        .with_context(|| format!("create output dir {}", cfg.out_dir.display()))?;
    let out_path = cfg.out_dir.join("train_v97.jsonl");

    let mut verification_histogram: BTreeMap<String, usize> = BTreeMap::new();
    let mut data_slice_histogram: BTreeMap<String, usize> = BTreeMap::new();
    let mut buf = String::new();
    for item in &final_interleaved {
        *verification_histogram
            .entry(item.verification_tier.clone())
            .or_insert(0) += 1;
        *data_slice_histogram
            .entry(item.data_slice.clone())
            .or_insert(0) += 1;
        buf.push_str(&serde_json::to_string(&serialize_v97_row(item))?);
        buf.push('\n');
    }

    std::fs::write(&out_path, buf.as_bytes())
        .with_context(|| format!("write curated Rust v9.7 corpus {}", out_path.display()))?;

    let output_sha256 = compute_content_digest_hex64(buf.as_bytes());
    let output_path = workspace_relative_path(&cfg.repo_root, &out_path);

    Ok(RustV97Provenance {
        schema_version: RUST_V97_PROVENANCE_SCHEMA.to_string(),
        raw_rows_scanned,
        dropped_parse_fail,
        dropped_orphan_self,
        dropped_forbidden_api,
        dropped_over_token_cap,
        dropped_decontaminated,
        dropped_dedup_fps,
        reasoning_replay_rows,
        final_rows: final_interleaved.len(),
        verification_histogram,
        data_slice_histogram,
        output_path,
        output_sha256,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pair_has_lane_and_assistant_turn() {
        let p = make_authoring_pair("add", "fn add(a: i32, b: i32) -> i32 { a + b }");
        assert_eq!(p["lane"], "vox_rust_authoring");
        let msgs = p["messages"].as_array().unwrap();
        assert_eq!(msgs.last().unwrap()["role"], "assistant");
    }

    #[test]
    fn flags_only_failing_modules() {
        let flags = batch_pass_flags(3, &["snippet_1".to_string()]);
        assert_eq!(flags, vec![true, false, true]);
    }

    #[test]
    fn empty_errors_all_pass() {
        assert_eq!(batch_pass_flags(2, &[]), vec![true, true]);
    }

    #[test]
    fn extract_fn_name_finds_pub_fn() {
        assert_eq!(
            extract_fn_name("pub fn compute_rate(x: usize) -> f64 { x as f64 }"),
            Some("compute_rate".to_string())
        );
    }

    #[test]
    fn extract_fn_name_finds_bare_fn() {
        assert_eq!(extract_fn_name("fn inner() {}"), Some("inner".to_string()));
    }

    #[test]
    fn extract_fn_name_returns_none_for_non_fn() {
        assert_eq!(extract_fn_name("let x = 42;"), None);
    }

    #[test]
    fn extract_fn_name_handles_modifiers() {
        // The bare strip_prefix approach returned "unnamed" for all of these.
        assert_eq!(
            extract_fn_name("pub async fn fetch(url: &str) -> Bytes { todo!() }"),
            Some("fetch".to_string())
        );
        assert_eq!(
            extract_fn_name("pub(crate) fn helper() {}"),
            Some("helper".to_string())
        );
        assert_eq!(
            extract_fn_name("const fn sized() -> usize { 8 }"),
            Some("sized".to_string())
        );
        assert_eq!(
            extract_fn_name("    unsafe fn raw(p: *const u8) {}"),
            Some("raw".to_string())
        );
        assert_eq!(
            extract_fn_name("async fn run() {}"),
            Some("run".to_string())
        );
    }

    #[test]
    fn corpus_from_workspace_returns_vox_rust_authoring_lane() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .ancestors()
            .nth(2)
            .unwrap();
        let pairs = corpus_from_workspace(root).expect("corpus_from_workspace");
        assert!(!pairs.is_empty(), "should find Rust fns in workspace");
        for p in &pairs {
            assert_eq!(
                p["lane"], "vox_rust_authoring",
                "all pairs have correct lane"
            );
            assert_eq!(p["category"], "rust_authoring");
        }
    }

    #[test]
    fn zero_leakage_against_rust_bench() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .ancestors()
            .nth(2)
            .unwrap();
        let bench_path = root.join("mens/data/rust_bench/items.v1.jsonl");
        let raw = std::fs::read_to_string(&bench_path).expect("read rust_bench items.v1.jsonl");
        let mut prompts = Vec::new();
        let mut sigs = Vec::new();
        for line in raw.lines().filter(|l| !l.trim().is_empty()) {
            let v: serde_json::Value = serde_json::from_str(line).expect("valid rust_bench JSON");
            if let Some(p) = v.get("prompt").and_then(|s| s.as_str()) {
                prompts.push(p.trim().to_ascii_lowercase());
            }
            if let Some(s) = v.get("signature").and_then(|s| s.as_str()) {
                sigs.push(s.trim().to_string());
            }
        }
        assert!(!prompts.is_empty() && !sigs.is_empty());

        let pairs = corpus_from_workspace(root).expect("corpus_from_workspace");
        for pair in &pairs {
            let msgs = pair["messages"].as_array().expect("messages array");
            let user_txt = msgs[0]["content"]
                .as_str()
                .unwrap_or_default()
                .to_ascii_lowercase();
            let asst_txt = msgs[1]["content"].as_str().unwrap_or_default();
            for p in &prompts {
                assert!(
                    !user_txt.contains(p.as_str()),
                    "rust_authoring prompt leaked rust_bench prompt"
                );
            }
            for s in &sigs {
                assert!(
                    !asst_txt.contains(s.as_str()),
                    "rust_authoring completion leaked rust_bench signature: {s}"
                );
            }
        }
    }

    fn stage_all_eight_heldout_suites(repo_root: &Path, dest_root: &Path) {
        use crate::corpus::v7::decontaminate::{REL_HELDOUT_SUITES, REL_SPOKE_HELDOUT_SUITES};
        for (_, rel) in REL_HELDOUT_SUITES
            .iter()
            .chain(REL_SPOKE_HELDOUT_SUITES.iter())
        {
            let src = repo_root.join(rel);
            let dst = dest_root.join(rel);
            std::fs::create_dir_all(dst.parent().unwrap()).unwrap();
            std::fs::copy(&src, &dst).unwrap();
        }
    }

    #[test]
    fn v97_orphan_self_detector_distinguishes_standalone_vs_impl_and_trait() {
        let orphan_ref = syn::parse_file("pub fn get_len(&self) -> usize { 0 }").unwrap();
        assert!(has_orphan_self_receiver(&orphan_ref.items));

        let orphan_mut = syn::parse_file("fn reset(&mut self) {}").unwrap();
        assert!(has_orphan_self_receiver(&orphan_mut.items));

        let orphan_in_mod = syn::parse_file("mod inner { pub fn bad(&self) {} }").unwrap();
        assert!(has_orphan_self_receiver(&orphan_in_mod.items));

        let valid_impl = syn::parse_file(
            "pub struct Counter(usize);\nimpl Counter { pub fn get(&self) -> usize { self.0 } }",
        )
        .unwrap();
        assert!(!has_orphan_self_receiver(&valid_impl.items));

        let valid_trait = syn::parse_file("pub trait Meter { fn read(&self) -> u64; }").unwrap();
        assert!(!has_orphan_self_receiver(&valid_trait.items));

        let valid_fn = syn::parse_file("pub fn add(a: i32, b: i32) -> i32 { a + b }").unwrap();
        assert!(!has_orphan_self_receiver(&valid_fn.items));
    }

    #[test]
    fn v97_builder_filters_parse_orphan_forbidden_tokencap_decontam_and_dedups() {
        let real_root = Path::new(env!("CARGO_MANIFEST_DIR"))
            .ancestors()
            .nth(2)
            .unwrap();
        let tmp = tempfile::tempdir().unwrap();
        stage_all_eight_heldout_suites(real_root, tmp.path());

        let raw_path = tmp.path().join("mens/data/mix_sources/rust_source.jsonl");
        std::fs::create_dir_all(raw_path.parent().unwrap()).unwrap();

        let mut lines: Vec<String> = Vec::new();
        // 1. Parse failure (broken Rust syntax)
        lines.push(
            json!({
                "prompt": "Write broken_fn in Rust.",
                "response": "pub fn broken_fn( -> i32 { let = ; }",
                "source": "crates/vox-demo/src/lib.rs",
                "lane": "rust_context"
            })
            .to_string(),
        );
        // 2. Orphan &self receiver outside impl/trait
        lines.push(
            json!({
                "prompt": "Write an orphan method with &self.",
                "response": "pub fn orphan_value(&self) -> usize { 42 }",
                "source": "crates/vox-demo/src/lib.rs",
                "lane": "rust_context"
            })
            .to_string(),
        );
        // 3. Forbidden API (`std::process` / `unsafe`)
        lines.push(
            json!({
                "prompt": "Run a shell command in Rust.",
                "response": "pub fn spawn_it() { let _ = std::process::Command::new(\"ls\"); }",
                "source": "crates/vox-demo/src/lib.rs",
                "lane": "rust_context"
            })
            .to_string(),
        );
        lines.push(
            json!({
                "prompt": "Use unsafe pointer deref.",
                "response": "pub fn raw_read(p: *const u8) -> u8 { unsafe { *p } }",
                "source": "crates/vox-demo/src/lib.rs",
                "lane": "rust_context"
            })
            .to_string(),
        );
        // 4. Over token cap (`max_approx_tokens = 250` in this test)
        let huge_body = "let x = 1usize;\n".repeat(120);
        lines.push(
            json!({
                "prompt": "Write a huge function exceeding token cap.",
                "response": format!("pub fn huge_fn() -> usize {{\n{huge_body}    0\n}}"),
                "source": "crates/vox-demo/src/lib.rs",
                "lane": "rust_context"
            })
            .to_string(),
        );
        // 5. Held-out leak against `rust_bench`
        lines.push(
            json!({
                "prompt": "Write a function `run_length_encode(s: &str) -> Vec<(char, usize)>` that encodes consecutive identical characters in `s` as tuples of `(character, count)`. If the input string is empty, return an empty vector.",
                "response": "pub fn run_length_encode(s: &str) -> Vec<(char, usize)> { Vec::new() }",
                "source": "crates/vox-demo/src/lib.rs",
                "lane": "rust_context"
            })
            .to_string(),
        );
        // 6. Held-out leak against `agent_episodes`
        lines.push(
            json!({
                "prompt": "Execute the unit suite inside crate vox-eval filtered to episode.",
                "response": "pub fn run_suite_helper() -> bool { true }",
                "source": "crates/vox-demo/src/lib.rs",
                "lane": "rust_context"
            })
            .to_string(),
        );
        // 7. 10 near-duplicate clones to verify MinHash + FPS logarithmic cluster capping
        for i in 0..10 {
            lines.push(
                json!({
                    "prompt": format!("Implement harmonic_step_{i} in Rust."),
                    "response": format!(
                        "pub fn harmonic_step_{i}(xs: &[i64], scale: i64) -> i64 {{\n    let mut acc = {i};\n    for &v in xs {{\n        if v > 0 {{\n            acc = acc.saturating_add(v * scale);\n        }}\n    }}\n    acc\n}}"
                    ),
                    "source": "crates/vox-math/src/harmonic.rs",
                    "lane": "rust_context"
                })
                .to_string(),
            );
        }
        // 8. Clean multi-function struct+impl row (valid `&self` inside `impl`)
        lines.push(
            json!({
                "prompt": "Implement a bounded RingCounter struct with increment and value methods.",
                "response": "pub struct RingCounter {\n    value: usize,\n    limit: usize,\n}\n\nimpl RingCounter {\n    pub fn new(limit: usize) -> Self {\n        Self { value: 0, limit: limit.max(1) }\n    }\n    pub fn tick(&mut self) -> usize {\n        self.value = (self.value + 1) % self.limit;\n        self.value\n    }\n    pub fn current(&self) -> usize {\n        self.value\n    }\n}",
                "source": "crates/vox-ring/src/counter.rs",
                "lane": "rust_context"
            })
            .to_string(),
        );
        // 9. Clean enum row
        lines.push(
            json!({
                "prompt": "Define a SignalLevel enum in Rust.",
                "response": "#[derive(Debug, Clone, Copy, PartialEq, Eq)]\npub enum SignalLevel {\n    Low,\n    Nominal,\n    High,\n}",
                "source": "crates/vox-signal/src/level.rs",
                "lane": "rust_context"
            })
            .to_string(),
        );

        std::fs::write(&raw_path, format!("{}\n", lines.join("\n"))).unwrap();

        let out_dir = tmp.path().join("target/dogfood_v97/rust");
        let cfg = RustV97Config {
            repo_root: tmp.path().to_path_buf(),
            out_dir: out_dir.clone(),
            target_min_rows: 1,
            target_max_rows: 20,
            max_approx_tokens: 250,
            seed: 42,
        };

        let prov = build_rust_v97_corpus(&cfg).expect("build_rust_v97_corpus should succeed");
        assert_eq!(prov.schema_version, RUST_V97_PROVENANCE_SCHEMA);
        assert_eq!(prov.raw_rows_scanned, lines.len());
        assert_eq!(prov.dropped_parse_fail, 1);
        assert_eq!(prov.dropped_orphan_self, 1);
        assert_eq!(prov.dropped_forbidden_api, 2);
        assert_eq!(prov.dropped_over_token_cap, 1);
        assert_eq!(prov.dropped_decontaminated, 2);
        assert!(
            prov.dropped_dedup_fps >= 6,
            "10 near-duplicate clones must be capped by MinHash+FPS; dropped_dedup_fps={}",
            prov.dropped_dedup_fps
        );
        assert!(
            prov.reasoning_replay_rows >= 1,
            "expected synthesized reasoning replay rows when no external replay file exists"
        );
        assert!(prov.final_rows <= cfg.target_max_rows);
        assert_eq!(prov.output_path, "target/dogfood_v97/rust/train_v97.jsonl");
        assert_eq!(prov.output_sha256.len(), 64);
        assert!(
            !tmp.path().join("crates/_corpus_verify_tmp").exists(),
            "build_rust_v97_corpus must never create crates/_corpus_verify_tmp"
        );

        // Verify emitted JSONL rows have required v9.7 tags and valid <think> replay formatting.
        let written = std::fs::read_to_string(out_dir.join("train_v97.jsonl")).unwrap();
        let emitted: Vec<serde_json::Value> = written
            .lines()
            .map(|l| serde_json::from_str(l).unwrap())
            .collect();
        assert_eq!(emitted.len(), prov.final_rows);
        assert!(emitted.iter().all(|v| v["lane"] == "vox_rust_authoring"));
        assert!(
            emitted
                .iter()
                .any(|v| v["data_slice"] == "rust_authoring_v97"
                    && v["verification_tier"] == "syn_parse_verified")
        );
        assert!(emitted.iter().any(|v| {
            v["data_slice"] == "rust_reasoning_replay_v97"
                && v["response"]
                    .as_str()
                    .is_some_and(|r| r.contains("<think>") && r.contains("</think>"))
        }));
    }

    #[test]
    fn v97_builder_fails_closed_when_heldout_suites_missing() {
        let tmp = tempfile::tempdir().unwrap();
        let cfg = RustV97Config {
            repo_root: tmp.path().to_path_buf(),
            out_dir: tmp.path().join("out"),
            ..Default::default()
        };
        let err =
            build_rust_v97_corpus(&cfg).expect_err("missing held-out suites must fail closed");
        let msg = format!("{err:#}");
        assert!(
            msg.contains("8-suite") || msg.contains("manifest") || msg.contains("held-out"),
            "unexpected error: {msg}"
        );
    }
}

#[cfg(test)]
mod verify_tests {
    use super::*;

    #[test]
    #[ignore = "owner:corpus sunset:never requires cargo + workspace; run locally with --ignored"]
    fn batch_accepts_valid_rejects_invalid() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .ancestors()
            .nth(2)
            .unwrap();
        let flags = compile_batch_in_workspace(
            root,
            &[
                "pub fn add(a: i32, b: i32) -> i32 { a + b }".to_string(),
                "pub fn broken() -> i32 { return }".to_string(),
            ],
        );
        assert_eq!(flags, vec![true, false]);
    }
}
