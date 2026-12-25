//! Held-out compile-and-test benchmark for the Rust spoke.
//!
//! Evaluates candidate solutions by compiling in a fresh isolated `std`-only crate
//! and running hidden tests with `cargo test --offline --quiet`.

use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;

use anyhow::{Context, Result, bail};
use serde::{Deserialize, Serialize};

use crate::humaneval_runner::verify::exec_cmd;

/// Single held-out benchmark item.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RustBenchItem {
    pub id: String,
    pub prompt: String,
    pub signature: String,
    pub hidden_tests: String,
    pub reference: String,
    pub training_eligible: bool,
}

/// Load and validate items from a jsonl file.
pub fn load_items(path: &Path) -> Result<Vec<RustBenchItem>> {
    let content = std::fs::read_to_string(path)
        .with_context(|| format!("reading rust bench items from {}", path.display()))?;
    let mut items = Vec::new();
    let mut ids = HashSet::new();

    for (line_no, line) in content.lines().enumerate() {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        let item: RustBenchItem = serde_json::from_str(trimmed).with_context(|| {
            format!("parsing item at line {} in {}", line_no + 1, path.display())
        })?;

        if item.training_eligible {
            bail!(
                "item '{}' has training_eligible=true; held-out bench items must never be training eligible",
                item.id
            );
        }
        if !ids.insert(item.id.clone()) {
            bail!("duplicate item id '{}' in {}", item.id, path.display());
        }
        if !item.reference.contains(&item.signature) {
            bail!(
                "item '{}' reference solution does not contain required signature '{}'",
                item.id,
                item.signature
            );
        }
        items.push(item);
    }

    Ok(items)
}

/// Extract Rust source code from a raw model completion by stripping any leading
/// `<think>...</think>` reasoning trace and unwrapping markdown code fences
/// (` ```rust ... ``` `, ` ```rs ... ``` `, or bare ` ``` ... ``` `).
pub fn extract_candidate_code(raw: &str) -> String {
    let after_think = if let Some(idx) = raw.rfind("</think>") {
        &raw[idx + "</think>".len()..]
    } else if raw.contains("<think>") {
        // Model truncated inside `<think>` without producing an answer region.
        return String::new();
    } else {
        raw
    };

    let mut rust_block: Option<String> = None;
    let mut first_block: Option<String> = None;
    let mut in_fence = false;
    let mut current_is_rust = false;
    let mut current_lines: Vec<&str> = Vec::new();

    for line in after_think.lines() {
        let trimmed = line.trim();
        if !in_fence {
            if let Some(rest) = trimmed.strip_prefix("```") {
                in_fence = true;
                let info = rest
                    .trim()
                    .split(|c: char| c.is_whitespace() || c == ',')
                    .next()
                    .unwrap_or("")
                    .to_ascii_lowercase();
                current_is_rust = matches!(info.as_str(), "rust" | "rs");
                current_lines.clear();
            }
        } else if trimmed.starts_with("```") {
            let body = current_lines.join("\n");
            if current_is_rust && rust_block.is_none() {
                rust_block = Some(body.clone());
            }
            if first_block.is_none() {
                first_block = Some(body);
            }
            in_fence = false;
            current_is_rust = false;
            current_lines.clear();
        } else {
            current_lines.push(line);
        }
    }

    if in_fence && !current_lines.is_empty() {
        let body = current_lines.join("\n");
        if current_is_rust && rust_block.is_none() {
            rust_block = Some(body.clone());
        }
        if first_block.is_none() {
            first_block = Some(body);
        }
    }

    if let Some(code) = rust_block.or(first_block) {
        code.trim().to_string()
    } else {
        after_think.trim().to_string()
    }
}

/// Strip Rust comments (`// ...`, nested `/* ... */`), string/raw-string literals, and char
/// literals, replacing each stripped span with whitespace so adjacent tokens never merge.
#[must_use]
pub fn strip_comments_and_strings(src: &str) -> String {
    let bytes = src.as_bytes();
    let len = bytes.len();
    let mut out = String::with_capacity(len);
    let mut i = 0;

    let is_ident_continue = |b: u8| b.is_ascii_alphanumeric() || b == b'_';

    while i < len {
        // Line comment: // ... \n
        if i + 1 < len && bytes[i] == b'/' && bytes[i + 1] == b'/' {
            out.push(' ');
            i += 2;
            while i < len && bytes[i] != b'\n' {
                i += 1;
            }
            continue;
        }

        // Nested block comment: /* ... */
        if i + 1 < len && bytes[i] == b'/' && bytes[i + 1] == b'*' {
            out.push(' ');
            i += 2;
            let mut depth = 1usize;
            while i < len && depth > 0 {
                if i + 1 < len && bytes[i] == b'/' && bytes[i + 1] == b'*' {
                    depth += 1;
                    i += 2;
                } else if i + 1 < len && bytes[i] == b'*' && bytes[i + 1] == b'/' {
                    depth -= 1;
                    i += 2;
                } else {
                    i += 1;
                }
            }
            continue;
        }

        // Raw string literal: r"...", r#"..."#, br#"..."#, cr#"..."#
        let prev_is_ident = i > 0 && is_ident_continue(bytes[i - 1]);
        if !prev_is_ident {
            let raw_start = if bytes[i] == b'r' {
                Some(i + 1)
            } else if i + 1 < len && (bytes[i] == b'b' || bytes[i] == b'c') && bytes[i + 1] == b'r'
            {
                Some(i + 2)
            } else {
                None
            };
            if let Some(mut j) = raw_start {
                let mut hashes = 0usize;
                while j < len && bytes[j] == b'#' {
                    hashes += 1;
                    j += 1;
                }
                if j < len && bytes[j] == b'"' {
                    out.push(' ');
                    i = j + 1;
                    while i < len {
                        if bytes[i] == b'"' {
                            let mut end = i + 1;
                            let mut matched = 0usize;
                            while matched < hashes && end < len && bytes[end] == b'#' {
                                matched += 1;
                                end += 1;
                            }
                            if matched == hashes {
                                i = end;
                                break;
                            }
                        }
                        i += 1;
                    }
                    continue;
                }
            }

            // Byte/C string prefix: b"..." or c"..."
            if i + 1 < len && (bytes[i] == b'b' || bytes[i] == b'c') && bytes[i + 1] == b'"' {
                out.push(' ');
                i += 2;
                while i < len {
                    if bytes[i] == b'\\' {
                        i += 2;
                    } else if bytes[i] == b'"' {
                        i += 1;
                        break;
                    } else {
                        i += 1;
                    }
                }
                continue;
            }
        }

        // Normal string literal: "..."
        if bytes[i] == b'"' {
            out.push(' ');
            i += 1;
            while i < len {
                if bytes[i] == b'\\' {
                    i += 2;
                } else if bytes[i] == b'"' {
                    i += 1;
                    break;
                } else {
                    i += 1;
                }
            }
            continue;
        }

        // Char or byte-char literal: 'a', '\'', '\u{7FFF}', b'a' (avoid matching lifetimes like 'a)
        let char_quote_pos = if bytes[i] == b'\'' {
            Some(i)
        } else if !prev_is_ident && i + 1 < len && bytes[i] == b'b' && bytes[i + 1] == b'\'' {
            Some(i + 1)
        } else {
            None
        };
        if let Some(q) = char_quote_pos {
            if q + 1 < len && bytes[q + 1] == b'\\' {
                let mut j = q + 2;
                // Skip escaped char or \xNN / \u{...} up to closing quote
                if j < len {
                    j += 1;
                }
                while j < len && bytes[j] != b'\'' && bytes[j] != b'\n' {
                    j += 1;
                }
                if j < len && bytes[j] == b'\'' {
                    out.push(' ');
                    i = j + 1;
                    continue;
                }
            } else if let Some(ch) = src[q + 1..].chars().next() {
                let next_pos = q + 1 + ch.len_utf8();
                if next_pos < len && bytes[next_pos] == b'\'' {
                    out.push(' ');
                    i = next_pos + 1;
                    continue;
                }
            }
        }

        // Preserve non-ASCII UTF-8 characters safely
        let ch = src[i..].chars().next().unwrap_or(' ');
        out.push(ch);
        i += ch.len_utf8();
    }

    out
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum LexTok {
    Ident(String),
    ColonColon,
    Hash,
    Bang,
    LBracket,
    Other,
}

fn lex_rust_tokens(stripped: &str) -> Vec<LexTok> {
    let bytes = stripped.as_bytes();
    let len = bytes.len();
    let mut tokens = Vec::new();
    let mut i = 0;

    while i < len {
        let b = bytes[i];
        if b.is_ascii_whitespace() {
            i += 1;
            continue;
        }
        // Raw identifier: r#ident -> treat as Ident(ident)
        if b == b'r'
            && i + 2 < len
            && bytes[i + 1] == b'#'
            && (bytes[i + 2].is_ascii_alphabetic() || bytes[i + 2] == b'_')
        {
            i += 2;
            let start = i;
            while i < len && (bytes[i].is_ascii_alphanumeric() || bytes[i] == b'_') {
                i += 1;
            }
            tokens.push(LexTok::Ident(stripped[start..i].to_string()));
            continue;
        }
        if b.is_ascii_alphabetic() || b == b'_' {
            let start = i;
            while i < len && (bytes[i].is_ascii_alphanumeric() || bytes[i] == b'_') {
                i += 1;
            }
            tokens.push(LexTok::Ident(stripped[start..i].to_string()));
            continue;
        }
        if b == b':' && i + 1 < len && bytes[i + 1] == b':' {
            tokens.push(LexTok::ColonColon);
            i += 2;
            continue;
        }
        if b == b'#' {
            tokens.push(LexTok::Hash);
            i += 1;
            continue;
        }
        if b == b'!' {
            tokens.push(LexTok::Bang);
            i += 1;
            continue;
        }
        if b == b'[' {
            tokens.push(LexTok::LBracket);
            i += 1;
            continue;
        }
        let ch = stripped[i..].chars().next().unwrap_or(' ');
        tokens.push(LexTok::Other);
        i += ch.len_utf8();
    }

    tokens
}

/// Lex-aware static scan for forbidden tokens/APIs in candidate code before execution.
///
/// Comments (`// ...`, `/* ... */`), string literals, and benign identifier substrings
/// (such as `UserCommand` or `is_unsafe`) do not trigger false positives, while real
/// `std::process`, `std::net`, `std::fs`, `std::env`, `std::os`, `Command`, `unsafe`,
/// `extern crate`, `include*!`, `env!`, `option_env!`, and `#[path` remain strictly blocked.
pub fn scan_forbidden(src: &str) -> Option<String> {
    let stripped = strip_comments_and_strings(src);
    let tokens = lex_rust_tokens(&stripped);

    const FORBIDDEN_STD_SUBS: &[&str] = &["process", "net", "fs", "env", "os"];
    for idx in 0..tokens.len() {
        if let LexTok::Ident(ref id) = tokens[idx]
            && id == "std"
            && idx + 2 < tokens.len()
            && tokens[idx + 1] == LexTok::ColonColon
            && let LexTok::Ident(ref sub) = tokens[idx + 2]
            && FORBIDDEN_STD_SUBS.contains(&sub.as_str())
        {
            return Some(format!("std::{sub}"));
        }
    }

    for idx in 0..tokens.len() {
        match &tokens[idx] {
            LexTok::Ident(id) if id == "Command" => return Some("Command".to_string()),
            LexTok::Ident(id) if id == "unsafe" => return Some("unsafe".to_string()),
            LexTok::Ident(id)
                if id == "extern"
                    && matches!(tokens.get(idx + 1), Some(LexTok::Ident(next)) if next == "crate") =>
            {
                return Some("extern crate".to_string());
            }
            LexTok::Ident(id)
                if matches!(
                    id.as_str(),
                    "include" | "include_str" | "include_bytes" | "env" | "option_env"
                ) && matches!(tokens.get(idx + 1), Some(LexTok::Bang)) =>
            {
                return Some(format!("{id}!"));
            }
            LexTok::Hash => {
                let bracket_idx = if matches!(tokens.get(idx + 1), Some(LexTok::Bang)) {
                    idx + 2
                } else {
                    idx + 1
                };
                if matches!(tokens.get(bracket_idx), Some(LexTok::LBracket))
                    && matches!(tokens.get(bracket_idx + 1), Some(LexTok::Ident(attr)) if attr == "path")
                {
                    return Some("#[path".to_string());
                }
            }
            _ => {}
        }
    }

    None
}

/// Outcome of evaluating a candidate solution on one item.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum RustOutcome {
    Passed,
    CompileFailed(String),
    TestsFailed(String),
    Refused(String),
    TimedOut,
}

impl RustOutcome {
    pub fn is_pass(&self) -> bool {
        matches!(self, Self::Passed)
    }
}

/// Default shared `CARGO_TARGET_DIR` for bounded, reusable `rust_bench` compilation artifacts.
pub fn default_shared_target_dir() -> PathBuf {
    std::env::temp_dir().join("vox_rust_bench_target")
}

/// Options for compiling and executing an item.
#[derive(Debug, Clone)]
pub struct RunOpts {
    pub timeout: Duration,
    pub target_dir: PathBuf,
}

impl Default for RunOpts {
    fn default() -> Self {
        Self {
            timeout: Duration::from_secs(30),
            target_dir: default_shared_target_dir(),
        }
    }
}

/// RAII temporary crate directory using stdlib so `vox-corpus` builds without `tempfile` in `[dependencies]`.
struct ScopedTempDir(PathBuf);

impl ScopedTempDir {
    fn new() -> Result<Self> {
        use std::sync::atomic::{AtomicU64, Ordering};
        static COUNTER: AtomicU64 = AtomicU64::new(0);
        let seq = COUNTER.fetch_add(1, Ordering::Relaxed);
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        let dir = std::env::temp_dir()
            .join("vox_rust_bench_runs")
            .join(format!("crate_{}_{}_{}", std::process::id(), nanos, seq));
        std::fs::create_dir_all(&dir).context("creating isolated tempdir for rust_bench")?;
        Ok(Self(dir))
    }

    fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for ScopedTempDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// Evaluate candidate code on a single benchmark item in an isolated crate.
pub fn run_item(item: &RustBenchItem, candidate: &str, opts: &RunOpts) -> Result<RustOutcome> {
    let extracted = extract_candidate_code(candidate);
    if let Some(tok) = scan_forbidden(&extracted) {
        return Ok(RustOutcome::Refused(format!("forbidden API: {tok}")));
    }

    std::fs::create_dir_all(&opts.target_dir)
        .with_context(|| format!("creating shared target_dir {}", opts.target_dir.display()))?;

    let temp_dir = ScopedTempDir::new()?;
    let crate_dir = temp_dir.path();

    // Isolated Cargo.toml with empty [workspace] table so it never joins repo workspace
    let cargo_toml = r#"[package]
name = "candidate_eval"
version = "0.1.0"
edition = "2024"

[workspace]
"#;
    std::fs::write(crate_dir.join("Cargo.toml"), cargo_toml)
        .context("writing Cargo.toml in tempdir")?;

    let src_dir = crate_dir.join("src");
    std::fs::create_dir_all(&src_dir).context("creating src dir in tempdir")?;

    let lib_rs = format!(
        "{extracted}\n\n#[cfg(test)]\nmod hidden_tests {{\n    use super::*;\n{}\n}}\n",
        item.hidden_tests
    );
    std::fs::write(src_dir.join("lib.rs"), lib_rs).context("writing lib.rs in tempdir")?;

    let mut cmd = Command::new("cargo");
    cmd.current_dir(crate_dir)
        .args(["test", "--offline", "--quiet"])
        .env_clear();

    // Pass through only minimal variables cargo and rustup need
    for key in ["PATH", "HOME", "RUSTUP_HOME", "CARGO_HOME", "TMPDIR"] {
        if let Ok(val) = std::env::var(key) {
            cmd.env(key, val);
        }
    }
    cmd.env("CARGO_TARGET_DIR", &opts.target_dir);
    cmd.env("CARGO_NET_OFFLINE", "true");

    let out = exec_cmd(cmd, crate_dir, "rust_bench", opts.timeout)?;

    if out.detail.contains("timed out") {
        return Ok(RustOutcome::TimedOut);
    }

    if out.success {
        Ok(RustOutcome::Passed)
    } else {
        let err_file = crate_dir.join("rust_bench.err");
        let out_file = crate_dir.join("rust_bench.out");
        let stderr = std::fs::read_to_string(&err_file).unwrap_or_default();
        let stdout = std::fs::read_to_string(&out_file).unwrap_or_default();
        let combined = format!("{stderr}\n{stdout}");

        if combined.contains("error[") || combined.contains("could not compile") {
            Ok(RustOutcome::CompileFailed(out.detail))
        } else {
            Ok(RustOutcome::TestsFailed(out.detail))
        }
    }
}

/// Run an entire suite of benchmark items.
pub fn run_suite(
    items: &[RustBenchItem],
    candidate_for: &mut dyn FnMut(&RustBenchItem) -> String,
    opts: &RunOpts,
) -> Result<Vec<(String, RustOutcome)>> {
    let mut results = Vec::with_capacity(items.len());
    for item in items {
        let candidate = candidate_for(item);
        let outcome = run_item(item, &candidate, opts)?;
        results.push((item.id.clone(), outcome));
    }
    Ok(results)
}

pub mod controls {
    use super::*;

    pub fn oracle(_items: &[RustBenchItem], item: &RustBenchItem) -> String {
        item.reference.clone()
    }

    pub fn todo_stub(_items: &[RustBenchItem], item: &RustBenchItem) -> String {
        let sig = item.signature.trim();
        let sig = sig.strip_suffix('{').unwrap_or(sig).trim_end();
        let sig = sig.strip_suffix(';').unwrap_or(sig).trim_end();
        format!("{sig} {{\n    todo!()\n}}\n")
    }

    /// Negative control that emits an empty crate source so `cargo test` fails to compile.
    pub fn empty(_items: &[RustBenchItem], item: &RustBenchItem) -> String {
        format!("// negative control: empty candidate for {}\n", item.id)
    }

    pub fn shuffled_reference(items: &[RustBenchItem], item: &RustBenchItem) -> String {
        if items.is_empty() {
            return String::new();
        }
        let idx = items.iter().position(|it| it.id == item.id).unwrap_or(0);
        let next_idx = (idx + 1) % items.len();
        items[next_idx].reference.clone()
    }

    pub fn forbidden_api(_items: &[RustBenchItem], item: &RustBenchItem) -> String {
        format!(
            "{}\n\npub fn helper_forbidden() {{\n    std::process::exit(1);\n}}\n",
            item.reference
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const BENCH_ITEM_TIMEOUT: Duration = Duration::from_secs(240);
    const BENCH_LOOP_TIMEOUT: Duration = Duration::from_secs(2);

    fn sample_items() -> Vec<RustBenchItem> {
        vec![
            RustBenchItem {
                id: "rust_01_clamp".to_string(),
                prompt: "Clamp an integer.".to_string(),
                signature: "pub fn clamp_val(val: i64, min_val: i64, max_val: i64) -> i64".to_string(),
                hidden_tests: "#[test]\nfn test_clamp() { assert_eq!(clamp_val(5, 0, 10), 5); }\n".to_string(),
                reference: "pub fn clamp_val(val: i64, min_val: i64, max_val: i64) -> i64 {\n    val.clamp(min_val, max_val)\n}\n".to_string(),
                training_eligible: false,
            },
            RustBenchItem {
                id: "rust_02_vowels".to_string(),
                prompt: "Count vowels.".to_string(),
                signature: "pub fn count_vowels(s: &str) -> usize".to_string(),
                hidden_tests: "#[test]\nfn test_vowels() { assert_eq!(count_vowels(\"hello\"), 2); }\n".to_string(),
                reference: "pub fn count_vowels(s: &str) -> usize {\n    s.chars().filter(|c| matches!(c, 'a' | 'e' | 'i' | 'o' | 'u')).count()\n}\n".to_string(),
                training_eligible: false,
            },
        ]
    }

    #[test]
    fn test_load_items_checks() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("items.jsonl");

        // Valid items load fine
        let valid = sample_items();
        let content = valid
            .iter()
            .map(|it| serde_json::to_string(it).unwrap())
            .collect::<Vec<_>>()
            .join("\n");
        std::fs::write(&path, &content).unwrap();
        let loaded = load_items(&path).unwrap();
        assert_eq!(loaded.len(), 2);

        // training_eligible true is refused
        let bad = RustBenchItem {
            training_eligible: true,
            ..valid[0].clone()
        };
        std::fs::write(&path, serde_json::to_string(&bad).unwrap()).unwrap();
        let err = load_items(&path).unwrap_err().to_string();
        assert!(
            err.contains("training_eligible=true"),
            "unexpected error: {err}"
        );

        // duplicate id is refused
        let dups = format!(
            "{}\n{}",
            serde_json::to_string(&valid[0]).unwrap(),
            serde_json::to_string(&valid[0]).unwrap()
        );
        std::fs::write(&path, dups).unwrap();
        let err = load_items(&path).unwrap_err().to_string();
        assert!(err.contains("duplicate item id"), "unexpected error: {err}");

        // signature mismatch in reference is refused
        let bad_sig = RustBenchItem {
            signature: "pub fn other_fn() -> ()".to_string(),
            ..valid[0].clone()
        };
        std::fs::write(&path, serde_json::to_string(&bad_sig).unwrap()).unwrap();
        let err = load_items(&path).unwrap_err().to_string();
        assert!(
            err.contains("reference solution does not contain required signature"),
            "unexpected error: {err}"
        );
    }

    #[test]
    fn test_scan_forbidden_tokens() {
        assert!(scan_forbidden("pub fn ok() -> i32 { 42 }").is_none());
        assert_eq!(
            scan_forbidden("use std::process::Command;"),
            Some("std::process".to_string())
        );
        assert_eq!(
            scan_forbidden("use std::net::TcpStream;"),
            Some("std::net".to_string())
        );
        assert_eq!(
            scan_forbidden("use std::fs::File;"),
            Some("std::fs".to_string())
        );
        assert_eq!(
            scan_forbidden("let x = std::env::var(\"FOO\");"),
            Some("std::env".to_string())
        );
        assert_eq!(
            scan_forbidden("use std::os::unix::fs;"),
            Some("std::os".to_string())
        );
        assert_eq!(
            scan_forbidden("let c = Command::new(\"ls\");"),
            Some("Command".to_string())
        );
        assert_eq!(
            scan_forbidden("unsafe { *ptr = 1; }"),
            Some("unsafe".to_string())
        );
        assert_eq!(
            scan_forbidden("extern crate alloc;"),
            Some("extern crate".to_string())
        );
        assert_eq!(
            scan_forbidden("include!(\"foo.rs\");"),
            Some("include!".to_string())
        );
        assert_eq!(
            scan_forbidden("include_str!(\"foo.txt\");"),
            Some("include_str!".to_string())
        );
        assert_eq!(
            scan_forbidden("include_bytes!(\"foo.bin\");"),
            Some("include_bytes!".to_string())
        );
        assert_eq!(scan_forbidden("env!(\"HOME\");"), Some("env!".to_string()));
        assert_eq!(
            scan_forbidden("#[path = \"sub.rs\"] mod sub;"),
            Some("#[path".to_string())
        );
    }

    #[test]
    fn test_run_item_lifecycle() {
        let target_dir = tempfile::tempdir().unwrap();
        let opts = RunOpts {
            // Give cold cargo test --offline extra headroom under parallel test load and a busy machine (retries = 0).
            timeout: Duration::from_secs(240),
            target_dir: target_dir.path().to_path_buf(),
        };
        let items = sample_items();

        // 1. Reference passes
        let outcome = run_item(&items[0], &items[0].reference, &opts).unwrap();
        assert_eq!(outcome, RustOutcome::Passed);

        // 2. todo_stub fails tests
        let stub = controls::todo_stub(&items, &items[0]);
        let outcome = run_item(&items[0], &stub, &opts).unwrap();
        assert!(
            matches!(outcome, RustOutcome::TestsFailed(_)),
            "got {outcome:?}"
        );

        // 3. Syntax error fails compile
        let bad_code = "pub fn clamp_val(val: i64) { this is not rust }";
        let outcome = run_item(&items[0], bad_code, &opts).unwrap();
        assert!(
            matches!(outcome, RustOutcome::CompileFailed(_)),
            "got {outcome:?}"
        );

        // 4. Forbidden API is refused before compilation
        let forbidden = controls::forbidden_api(&items, &items[0]);
        let outcome = run_item(&items[0], &forbidden, &opts).unwrap();
        assert!(
            matches!(outcome, RustOutcome::Refused(_)),
            "got {outcome:?}"
        );

        // 5. Infinite loop times out
        let timeout_opts = RunOpts {
            timeout: BENCH_LOOP_TIMEOUT,
            target_dir: target_dir.path().to_path_buf(),
        };
        let loop_code = "pub fn clamp_val(val: i64, _min: i64, _max: i64) -> i64 { loop {} }";
        let outcome = run_item(&items[0], loop_code, &timeout_opts).unwrap();
        assert_eq!(outcome, RustOutcome::TimedOut);
    }

    #[test]
    fn rust_bench_controls_quick() {
        let items = sample_items();
        let target_dir = tempfile::tempdir().unwrap();
        let opts = RunOpts {
            timeout: BENCH_ITEM_TIMEOUT,
            target_dir: target_dir.path().to_path_buf(),
        };

        // Oracle passes 2/2
        for item in &items {
            let oracle = controls::oracle(&items, item);
            let outcome = run_item(item, &oracle, &opts).unwrap();
            assert!(outcome.is_pass(), "oracle failed on {}", item.id);
        }

        // Stub fails 2/2
        for item in &items {
            let stub = controls::todo_stub(&items, item);
            let outcome = run_item(item, &stub, &opts).unwrap();
            assert!(
                !outcome.is_pass(),
                "stub unexpectedly passed on {}",
                item.id
            );
        }

        // Forbidden is refused 2/2
        for item in &items {
            let forbidden = controls::forbidden_api(&items, item);
            let outcome = run_item(item, &forbidden, &opts).unwrap();
            assert!(
                matches!(outcome, RustOutcome::Refused(_)),
                "forbidden API was not refused on {}",
                item.id
            );
        }
    }

    #[test]
    fn test_extract_candidate_code_strips_think_and_fences() {
        let with_think_and_rust = "<think>\nDo not use std::fs or Command here.\n</think>\nHere is the solution:\n```rust\npub fn add(a: i32, b: i32) -> i32 { a + b }\n```\nHope that helps!";
        assert_eq!(
            extract_candidate_code(with_think_and_rust),
            "pub fn add(a: i32, b: i32) -> i32 { a + b }"
        );

        let with_bare_fence = "<think>reasoning</think>\n```\npub fn one() -> i32 { 1 }\n```";
        assert_eq!(
            extract_candidate_code(with_bare_fence),
            "pub fn one() -> i32 { 1 }"
        );

        let unclosed_think = "<think>\nstill thinking without closing tag\npub fn x() {}";
        assert_eq!(extract_candidate_code(unclosed_think), "");

        let raw = "pub fn plain(x: i32) -> i32 { x * 2 }";
        assert_eq!(extract_candidate_code(raw), raw);

        let prefers_rust_fence =
            "```text\nnot rust\n```\n```rs\npub fn picked() -> bool { true }\n```";
        assert_eq!(
            extract_candidate_code(prefers_rust_fence),
            "pub fn picked() -> bool { true }"
        );
    }

    #[test]
    fn test_scan_forbidden_lex_aware_comments_strings_and_idents() {
        // Comments (line & nested block) must not false-positive
        assert!(
            scan_forbidden(
                "// Avoid std::fs, std::process::Command, std::net, unsafe, and std::env\npub fn ok() -> i32 { 1 }"
            )
            .is_none()
        );
        assert!(
            scan_forbidden(
                "/* outer /* nested std::process::Command */ std::fs::read unsafe */ pub fn ok() -> i32 { 2 }"
            )
            .is_none()
        );

        // String & raw-string literals must not false-positive
        assert!(
            scan_forbidden(
                "pub fn msg() -> &'static str { \"std::fs::File std::env::var Command::new unsafe\" }"
            )
            .is_none()
        );
        assert!(
            scan_forbidden(
                "pub fn raw_msg() -> &'static str { r#\"std::net::TcpStream #[path = \"x\"] include!(\"y\")\"# }"
            )
            .is_none()
        );

        // Benign identifiers containing forbidden substrings must not false-positive
        assert!(
            scan_forbidden("pub struct UserCommand { pub is_unsafe: bool, pub my_env_val: u32 }")
                .is_none()
        );

        // Char literal `'"'` must not mask subsequent forbidden code
        assert_eq!(
            scan_forbidden("pub fn is_q(c: char) -> bool { c == '\"' }\nuse std::fs::File;"),
            Some("std::fs".to_string())
        );

        // Whitespace around `::` must still be blocked
        assert_eq!(
            scan_forbidden("pub fn sneaky() { std :: process :: exit(1); }"),
            Some("std::process".to_string())
        );

        // Inner attribute `#![path = ...]` must still be blocked
        assert_eq!(
            scan_forbidden("#![path = \"sub.rs\"]"),
            Some("#[path".to_string())
        );
    }

    #[test]
    fn test_load_real_heldout_items() {
        let path =
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../../mens/data/rust_bench/items.v1.jsonl");
        if !path.exists() {
            return;
        }
        let items = load_items(&path).expect("failed to load real held-out items");
        assert_eq!(items.len(), 80, "must have 80 held-out items");
        for item in &items {
            assert!(!item.training_eligible);
            assert!(
                item.reference.contains(&item.signature),
                "item '{}' reference missing signature",
                item.id
            );
            assert!(
                scan_forbidden(&item.reference).is_none(),
                "item '{}' reference triggered scan_forbidden: {:?}",
                item.id,
                scan_forbidden(&item.reference)
            );
        }
    }

    /// Full control matrix (N items x 5 controls).
    /// Run with: `cargo test -p vox-corpus --lib rust_bench_control_matrix -- --ignored`
    #[test]
    #[ignore = "owner:corpus sunset:never soak: compiles N*5 rustc control crates; run manually with --ignored"]
    fn rust_bench_control_matrix() {
        let path =
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../../mens/data/rust_bench/items.v1.jsonl");
        let items = load_items(&path).expect("load items");
        let total = items.len();
        assert!(total >= 40, "expected >= 40 items, got {total}");

        let target_dir = tempfile::tempdir().unwrap();
        let opts = RunOpts {
            timeout: BENCH_ITEM_TIMEOUT,
            target_dir: target_dir.path().to_path_buf(),
        };

        // 1. Oracle: total/total Passed
        let mut passed = 0;
        for item in &items {
            let candidate = controls::oracle(&items, item);
            let res = run_item(item, &candidate, &opts).unwrap();
            if res.is_pass() {
                passed += 1;
            }
        }
        assert_eq!(passed, total, "oracle score {passed}/{total}");

        // 2. Todo stub: 0/total Passed
        let mut passed = 0;
        for item in &items {
            let candidate = controls::todo_stub(&items, item);
            let res = run_item(item, &candidate, &opts).unwrap();
            if res.is_pass() {
                passed += 1;
            }
        }
        assert_eq!(passed, 0, "todo_stub score {passed}/{total}");

        // 3. Empty: 0/total Passed
        let mut passed = 0;
        for item in &items {
            let candidate = controls::empty(&items, item);
            let res = run_item(item, &candidate, &opts).unwrap();
            if res.is_pass() {
                passed += 1;
            }
        }
        assert_eq!(passed, 0, "empty score {passed}/{total}");

        // 4. Shuffled reference: 0/total Passed
        let mut passed = 0;
        for item in &items {
            let candidate = controls::shuffled_reference(&items, item);
            let res = run_item(item, &candidate, &opts).unwrap();
            if res.is_pass() {
                passed += 1;
            }
        }
        assert_eq!(passed, 0, "shuffled_reference score {passed}/{total}");

        // 5. Forbidden API: total/total Refused
        let mut refused = 0;
        for item in &items {
            let candidate = controls::forbidden_api(&items, item);
            let res = run_item(item, &candidate, &opts).unwrap();
            if matches!(res, RustOutcome::Refused(_)) {
                refused += 1;
            }
        }
        assert_eq!(
            refused, total,
            "forbidden_api refused count {refused}/{total}"
        );
    }
}
