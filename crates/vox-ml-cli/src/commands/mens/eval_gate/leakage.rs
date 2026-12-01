//! B7.0 — Leakage assertion: verifies no tool appears in both training and eval sets.
//!
//! Must run before any gate result is trusted.
//!
//! Task D3 (2026-09-12-mens-end-to-end-completion): `assert_no_leakage`
//! (tool-name 3-gram Jaccard, below) had zero non-test callers and — even if
//! wired up as-is — compares tool *names*, which is useless for a code
//! corpus. Rather than repurpose it, this module gained a sibling,
//! [`assert_no_text_leakage`], operating on normalized word n-grams of bench
//! **answers** vs. corpus **completions**; that sibling is what
//! `check_run.rs` wires in as a hard precondition. `assert_no_leakage` is
//! kept (dead outside its own tests) for the BFCL / tool-selection spoke,
//! where tool-name leakage is exactly the right check — wiring that spoke's
//! own hard precondition is out of scope for D3's vox-lang bench fix.
#![allow(dead_code)] // assert_no_leakage (tool-name path): not this task's spoke to wire

use anyhow::{Result, bail};
use std::collections::HashSet;
use std::path::Path;

/// Minimal split manifest — mirrors what B1.4 eval_split.rs writes.
#[derive(Debug, Clone, serde::Deserialize, serde::Serialize)]
pub struct SplitManifest {
    /// Tool names (or identifiers) present in the training partition.
    pub train_tools: Vec<String>,
    /// Tool names present in the eval partition.
    pub eval_tools: Vec<String>,
    /// Random seed used for the split.
    #[serde(default)]
    pub seed: u64,
    /// Fraction held out for eval (0.0–1.0).
    #[serde(default)]
    pub eval_frac: f64,
}

/// Load a `SplitManifest` from `split_manifest.json` in `corpus_dir`, or from
/// an explicit path if provided.
pub fn load_split_manifest(path: &Path) -> Result<SplitManifest> {
    let content = vox_bounded_fs::read_utf8_path_capped(path)?;
    let manifest: SplitManifest = serde_json::from_str(&content)?;
    Ok(manifest)
}

// ---------------------------------------------------------------------------
// 3-gram fingerprint helpers (inline — do NOT add vox-similarity dep here)
// ---------------------------------------------------------------------------

/// Normalise a tool name to a canonical form for near-dup comparison.
fn normalise(s: &str) -> String {
    s.to_lowercase()
        .chars()
        .filter(|c| c.is_alphanumeric() || *c == '_')
        .collect()
}

/// Produce the set of character-3-grams from a string.
fn trigrams(s: &str) -> HashSet<[char; 3]> {
    let chars: Vec<char> = s.chars().collect();
    chars.windows(3).map(|w| [w[0], w[1], w[2]]).collect()
}

/// Jaccard similarity between two sets of 3-grams (0.0–1.0).
fn jaccard(a: &HashSet<[char; 3]>, b: &HashSet<[char; 3]>) -> f64 {
    if a.is_empty() && b.is_empty() {
        return 1.0;
    }
    let inter = a.intersection(b).count() as f64;
    let union = a.union(b).count() as f64;
    if union == 0.0 { 1.0 } else { inter / union }
}

/// Near-dup threshold: two tool names with Jaccard ≥ this are considered duplicates.
const NEAR_DUP_THRESHOLD: f64 = 0.75;

/// Assert that no tool name (exact or near-duplicate) appears in both the
/// training and eval partitions of `manifest`.
///
/// Also reads corpus rows from `corpus_dir` (JSONL files `*.jsonl`) if present
/// and cross-checks tool names from rows against the split.
///
/// Returns `Ok(())` if clean, `Err(...)` describing leakage if not.
pub fn assert_no_leakage(corpus_dir: &Path, manifest: &SplitManifest) -> Result<()> {
    // Step 1: exact intersection of declared tool lists
    let train_set: HashSet<String> = manifest.train_tools.iter().cloned().collect();
    let eval_set: HashSet<String> = manifest.eval_tools.iter().cloned().collect();

    let exact_leaks: Vec<String> = train_set.intersection(&eval_set).cloned().collect();
    if !exact_leaks.is_empty() {
        bail!(
            "leakage detected: {} tool(s) appear in both train and eval splits: {:?}",
            exact_leaks.len(),
            exact_leaks
        );
    }

    // Step 2: near-dup check via 3-gram Jaccard
    let train_grams: Vec<(String, HashSet<[char; 3]>)> = manifest
        .train_tools
        .iter()
        .map(|t| {
            let n = normalise(t);
            let g = trigrams(&n);
            (t.clone(), g)
        })
        .collect();

    let eval_grams: Vec<(String, HashSet<[char; 3]>)> = manifest
        .eval_tools
        .iter()
        .map(|t| {
            let n = normalise(t);
            let g = trigrams(&n);
            (t.clone(), g)
        })
        .collect();

    let mut near_dup_leaks: Vec<(String, String, f64)> = Vec::new();
    for (et, eg) in &eval_grams {
        for (tt, tg) in &train_grams {
            let sim = jaccard(eg, tg);
            if sim >= NEAR_DUP_THRESHOLD && et != tt {
                near_dup_leaks.push((et.clone(), tt.clone(), sim));
            }
        }
    }
    if !near_dup_leaks.is_empty() {
        let details: Vec<String> = near_dup_leaks
            .iter()
            .map(|(e, t, sim)| format!("eval='{}' ~ train='{}' (sim={:.2})", e, t, sim))
            .collect();
        bail!(
            "near-duplicate leakage detected ({} pair(s)):\n{}",
            near_dup_leaks.len(),
            details.join("\n")
        );
    }

    // Step 3: cross-check corpus JSONL rows (if corpus_dir contains JSONL).
    // Row-partition-aware: a tool whose ROWS appear in both the train and eval
    // partition files is real row-level leakage.
    if corpus_dir.exists() {
        let corpus_leaks = check_corpus_rows(corpus_dir)?;
        if !corpus_leaks.is_empty() {
            bail!(
                "corpus row leakage: tool(s) have rows in both the train and eval partition files: {:?}",
                corpus_leaks
            );
        }
    }

    Ok(())
}

/// Classify a JSONL filename into a corpus partition by naming convention.
/// Returns `Some(true)` for a train-partition file, `Some(false)` for an
/// eval/validation/test-partition file, and `None` when the filename carries no
/// partition marker (the row check abstains for such files — no false protection).
fn partition_of(file_stem: &str) -> Option<bool> {
    let s = file_stem.to_ascii_lowercase();
    let is_eval = s.contains("eval")
        || s.contains("valid")
        || s.contains("test")
        || s.contains("heldout")
        || s.contains("held_out");
    let is_train = s.contains("train");
    match (is_train, is_eval) {
        (true, false) => Some(true),
        (false, true) => Some(false),
        // Neither marker, or BOTH markers (ambiguous) → cannot attribute a partition.
        _ => None,
    }
}

/// Scan JSONL files in `corpus_dir` for rows with a `tool` (or `tool_name`) field,
/// bucketing each row into the train or eval partition by the **filename** convention
/// (see [`partition_of`]), and return any tool whose ROWS appear in BOTH partitions.
///
/// This is the row-level leakage signal: the split is by tool identity, so a tool is
/// supposed to live entirely in one partition. If its rows show up under both a
/// `*train*.jsonl` and a `*eval*.jsonl` file, the corpus contradicts the split and the
/// eval set is contaminated.
///
/// Files without a partition marker in their name are skipped (we cannot attribute a
/// partition, so abstaining avoids both false protection and false positives). The
/// previous implementation bucketed by manifest membership, which made this check dead
/// (a manifest tool lands in at most one set, so the intersection was always empty).
fn check_corpus_rows(corpus_dir: &Path) -> Result<Vec<String>> {
    use std::io::{BufRead, BufReader};

    let mut seen_train: HashSet<String> = HashSet::new();
    let mut seen_eval: HashSet<String> = HashSet::new();

    let rd = std::fs::read_dir(corpus_dir)?;
    for entry in rd.flatten() {
        let path = entry.path();
        if path.extension().and_then(|e| e.to_str()) != Some("jsonl") {
            continue;
        }
        let stem = path.file_stem().and_then(|s| s.to_str()).unwrap_or("");
        let is_train = match partition_of(stem) {
            Some(p) => p,
            None => continue, // unattributable file → abstain
        };

        let file = std::fs::File::open(&path)?;
        let reader = BufReader::new(file);
        for line in reader.lines() {
            let line = line?;
            if line.is_empty() {
                continue;
            }
            let v: serde_json::Value = match serde_json::from_str(&line) {
                Ok(v) => v,
                Err(_) => continue,
            };
            let tool_name = v
                .get("tool")
                .or_else(|| v.get("tool_name"))
                .and_then(|t| t.as_str())
                .map(|s| s.to_string());
            if let Some(tool) = tool_name {
                if is_train {
                    seen_train.insert(tool);
                } else {
                    seen_eval.insert(tool);
                }
            }
        }
    }

    let mut leaks: Vec<String> = seen_train.intersection(&seen_eval).cloned().collect();
    leaks.sort();
    Ok(leaks)
}

// ---------------------------------------------------------------------------
// Text n-gram leakage: bench ANSWERS vs. corpus COMPLETIONS (Task D3, part 3)
// ---------------------------------------------------------------------------

/// One held-out bench task with its reference answer text, as read from
/// `mens/data/heldout_bench/manifest.json`.
#[derive(Debug, Clone)]
pub struct BenchTask {
    pub id: String,
    pub answer: String,
}

/// Word n-gram size for text leakage comparisons. Larger than the 3-*char*
/// grams used for tool-name near-dup matching above — those compare short
/// identifiers, this compares multi-line code bodies, so we n-gram over
/// whitespace-delimited tokens instead of characters.
pub const TEXT_NGRAM_SIZE: usize = 8;

/// Jaccard or 8-gram containment similarity at/above this threshold between a
/// bench reference item and a corpus row is treated as leakage (fail-closed).
pub const TEXT_LEAK_THRESHOLD: f64 = 0.5;

/// Vox declaration / statement keywords that distinguish tiny code tasks (such
/// as `fn ping() to int { return 1 }` in legacy manifests) from short numeric
/// or symbolic math answers (`"42"`, `"\\frac{14}{3}"`).
const VOX_CODE_KEYWORDS: &[&str] = &[
    "fn",
    "action",
    "workflow",
    "query",
    "mutation",
    "component",
    "page",
    "test",
    "actor",
    "type",
];

/// Returns `true` when `tokens` is shorter than [`TEXT_NGRAM_SIZE`] and lacks
/// any Vox declaration keyword — e.g. numeric/symbolic math answers like `"42"`
/// that cannot form an 8-gram and would otherwise false-positive on integer
/// outputs.
fn is_short_non_code_answer(tokens: &[String]) -> bool {
    tokens.len() < TEXT_NGRAM_SIZE
        && !tokens
            .iter()
            .any(|t| VOX_CODE_KEYWORDS.contains(&t.as_str()))
}

/// Strip a leading `// training_eligible: ...` metadata header line if present
/// on held-out HumanEval-Vox answers so metadata tokens do not dilute n-grams.
fn strip_eligibility_header(s: &str) -> &str {
    let trimmed = s.trim_start();
    if let Some(rest) = trimmed.strip_prefix("// training_eligible:") {
        rest.split_once('\n').map_or("", |(_, after)| after)
    } else {
        s
    }
}

/// Extract `post-</think>` stripped text variants from a completion containing
/// `<think>...</think>` reasoning blocks. Returns empty vec when no think tags
/// appear in `text`.
pub fn strip_think_blocks(text: &str) -> Vec<String> {
    if !text.contains("</think>") && !text.contains("<think>") {
        return Vec::new();
    }
    let mut out: Vec<String> = Vec::new();
    if let Some((_, after_last)) = text.rsplit_once("</think>") {
        let trimmed = after_last.trim();
        if !trimmed.is_empty() {
            out.push(trimmed.to_string());
        }
    }
    if text.contains("<think>") && text.contains("</think>") {
        let mut stripped = String::with_capacity(text.len());
        let mut rest = text;
        while let Some(start) = rest.find("<think>") {
            stripped.push_str(&rest[..start]);
            let after_open = &rest[start + "<think>".len()..];
            if let Some(end) = after_open.find("</think>") {
                rest = &after_open[end + "</think>".len()..];
            } else {
                // Unclosed trailing `<think>` block — drop remainder for stripped view;
                // full-completion 8-gram containment still audits inside `<think>`.
                rest = "";
                break;
            }
        }
        stripped.push_str(rest);
        let trimmed = stripped.trim();
        if !trimmed.is_empty() && !out.iter().any(|existing| existing == trimmed) {
            out.push(trimmed.to_string());
        }
    }
    out
}

/// Lowercase + collapse to whitespace-delimited tokens (drop punctuation-only
/// noise so formatting differences don't defeat the comparison).
fn tokenize(s: &str) -> Vec<String> {
    s.split_whitespace()
        .filter_map(|w| {
            let tok: String = if w.is_ascii() {
                w.bytes()
                    .filter(|b| b.is_ascii_alphanumeric() || *b == b'_')
                    .map(|b| b.to_ascii_lowercase() as char)
                    .collect()
            } else {
                w.chars()
                    .filter(|c| c.is_alphanumeric() || *c == '_')
                    .collect::<String>()
                    .to_lowercase()
            };
            (!tok.is_empty()).then_some(tok)
        })
        .collect()
}

/// Contiguous word n-grams (joined by a separator byte that cannot occur in a
/// normalized token) from a token stream. Bench answers are often short
/// (a handful of lines), so a token stream shorter than `n` falls back to a
/// single gram of the whole sequence rather than an empty set — that still
/// makes two short-and-identical answers compare as 100% overlap, while two
/// short-and-different answers compare as 0%, without a special-cased
/// "too short to compare" abstention hiding real leakage of tiny functions.
fn word_ngrams(tokens: &[String], n: usize) -> HashSet<String> {
    if tokens.is_empty() {
        return HashSet::new();
    }
    if tokens.len() < n {
        let mut set = HashSet::new();
        set.insert(tokens.join("\u{1}"));
        return set;
    }
    tokens.windows(n).map(|w| w.join("\u{1}")).collect()
}

/// Generic Jaccard similarity over two sets of n-grams (0.0–1.0). Empty vs.
/// empty is defined as "cannot compare" (0.0), unlike the tool-name
/// [`jaccard`] above — an empty answer or empty completion must never read as
/// "100% similar" and trip the leakage gate.
fn jaccard_ngrams(a: &HashSet<String>, b: &HashSet<String>) -> f64 {
    if a.is_empty() || b.is_empty() {
        return 0.0;
    }
    let inter = a.intersection(b).count() as f64;
    let union = a.union(b).count() as f64;
    if union == 0.0 { 0.0 } else { inter / union }
}

/// Load `{id, answer}` pairs from a `heldout_bench/manifest.json`-shaped file
/// (schema `vox_mens_bench_manifest_v1`: a top-level `benchmarks` array of
/// objects with `id` and `answer` string fields). Tasks without an `answer`
/// field are skipped (nothing to compare) rather than erroring, so older
/// manifests without answers don't hard-fail the gate.
pub fn load_bench_answers(bench_path: &Path) -> Result<Vec<BenchTask>> {
    load_bench_texts(bench_path, "answer")
}

/// Like [`load_bench_answers`] but reads any string `field` of each bench task
/// (e.g. `"description"`) into [`BenchTask::answer`]. Tasks lacking the field
/// are skipped.
pub fn load_bench_texts(bench_path: &Path, field: &str) -> Result<Vec<BenchTask>> {
    let content = vox_bounded_fs::read_utf8_path_capped(bench_path)?;
    let v: serde_json::Value = serde_json::from_str(&content)?;
    let benchmarks = v
        .get("benchmarks")
        .and_then(|b| b.as_array())
        .cloned()
        .unwrap_or_default();
    let tasks = benchmarks
        .iter()
        .filter_map(|item| {
            let id = item.get("id")?.as_str()?.to_string();
            let answer = item.get(field)?.as_str()?.to_string();
            Some(BenchTask { id, answer })
        })
        .collect();
    Ok(tasks)
}

/// Overlap of `other` against one bench text, combining adaptive-`n` Jaccard
/// and (when `|bench_ngrams| >= 8`) 8-gram containment across both full `other`
/// and `post-</think>` stripped `other`.
fn bench_overlap_text(bench_tokens: &[String], other_text: &str) -> f64 {
    if bench_tokens.is_empty() || is_short_non_code_answer(bench_tokens) {
        return 0.0;
    }
    let other_tokens = tokenize(other_text);
    if other_tokens.is_empty() {
        return 0.0;
    }
    let n = TEXT_NGRAM_SIZE.min(bench_tokens.len());
    let bench_grams = word_ngrams(bench_tokens, n);
    let other_grams = word_ngrams(&other_tokens, n);
    let mut best = jaccard_ngrams(&bench_grams, &other_grams);

    if n == TEXT_NGRAM_SIZE
        && bench_grams.len() >= TEXT_NGRAM_SIZE
        && other_tokens.len() >= TEXT_NGRAM_SIZE
    {
        let inter = bench_grams.intersection(&other_grams).count() as f64;
        let cont = inter / bench_grams.len() as f64;
        if cont > best {
            best = cont;
        }
    }

    if n == TEXT_NGRAM_SIZE {
        for stripped in strip_think_blocks(other_text) {
            let stoks = tokenize(&stripped);
            if stoks.len() < TEXT_NGRAM_SIZE {
                continue;
            }
            let sgrams = word_ngrams(&stoks, TEXT_NGRAM_SIZE);
            let inter = bench_grams.intersection(&sgrams).count();
            if inter == 0 {
                continue;
            }
            let union = bench_grams.len() + sgrams.len() - inter;
            let jac = if union == 0 {
                0.0
            } else {
                inter as f64 / union as f64
            };
            if jac > best {
                best = jac;
            }
            if bench_grams.len() >= TEXT_NGRAM_SIZE {
                let cont = inter as f64 / bench_grams.len() as f64;
                if cont > best {
                    best = cont;
                }
            }
        }
    }

    best
}

/// Per-row leakage check for corpus *producers* (synthesis stages): returns
/// the first bench task whose text overlaps `text` at or above the leakage
/// threshold, with its overlap score. `None` means the row is safe to emit.
pub fn leaked_bench_task<'a>(text: &str, bench: &'a [BenchTask]) -> Option<(&'a str, f64)> {
    bench.iter().find_map(|task| {
        let task_tokens = tokenize(strip_eligibility_header(&task.answer));
        if task_tokens.is_empty() || is_short_non_code_answer(&task_tokens) {
            return None;
        }
        let sim = bench_overlap_text(&task_tokens, text);
        (sim >= TEXT_LEAK_THRESHOLD).then_some((task.id.as_str(), sim))
    })
}

fn push_unique_nonempty(out: &mut Vec<String>, s: &str) {
    if !s.trim().is_empty() && !out.iter().any(|existing| existing == s) {
        out.push(s.to_string());
    }
}

fn extract_message_content(msg: &serde_json::Value) -> Option<String> {
    if let Some(s) = msg
        .get("content")
        .or_else(|| msg.get("value"))
        .and_then(|v| v.as_str())
    {
        return Some(s.to_string());
    }
    if let Some(parts) = msg.get("content").and_then(|v| v.as_array()) {
        let mut joined = String::new();
        for p in parts {
            if let Some(t) = p.get("text").and_then(|x| x.as_str()) {
                if !joined.is_empty() {
                    joined.push('\n');
                }
                joined.push_str(t);
            }
        }
        if !joined.is_empty() {
            return Some(joined);
        }
    }
    None
}

/// Extract all distinct assistant completion texts from a training JSONL row
/// across supported schemas (`response`, `completion`, `output`, `vox_code`,
/// and assistant turns in `messages`).
pub(crate) fn extract_row_completions(row: &serde_json::Value) -> Vec<String> {
    let mut out = Vec::new();
    for key in ["response", "completion", "output", "vox_code"] {
        if let Some(s) = row.get(key).and_then(|v| v.as_str()) {
            push_unique_nonempty(&mut out, s);
        }
    }
    if let Some(msgs) = row.get("messages").and_then(|v| v.as_array()) {
        for msg in msgs {
            let role = msg
                .get("role")
                .or_else(|| msg.get("from"))
                .and_then(|r| r.as_str())
                .unwrap_or("");
            if (role.eq_ignore_ascii_case("assistant") || role.eq_ignore_ascii_case("gpt"))
                && let Some(content) = extract_message_content(msg)
            {
                push_unique_nonempty(&mut out, &content);
            }
        }
    }
    out
}

/// Extract distinct user prompt / instruction texts from a training JSONL row
/// (`prompt`, `instruction`, `question`, and user turns in `messages`).
pub(crate) fn extract_row_prompts(row: &serde_json::Value) -> Vec<String> {
    let mut out = Vec::new();
    for key in ["prompt", "instruction", "question"] {
        if let Some(s) = row.get(key).and_then(|v| v.as_str()) {
            push_unique_nonempty(&mut out, s);
        }
    }
    if let Some(msgs) = row.get("messages").and_then(|v| v.as_array()) {
        for msg in msgs {
            let role = msg
                .get("role")
                .or_else(|| msg.get("from"))
                .and_then(|r| r.as_str())
                .unwrap_or("");
            if (role.eq_ignore_ascii_case("user") || role.eq_ignore_ascii_case("human"))
                && let Some(content) = extract_message_content(msg)
            {
                push_unique_nonempty(&mut out, &content);
            }
        }
    }
    out
}

#[derive(Debug, Clone)]
pub(crate) struct SuiteBenchItem {
    pub id: String,
    pub text: String,
    pub match_prompts_too: bool,
}

fn format_suite_task_id(suite_name: Option<&str>, id: &str) -> String {
    match suite_name {
        Some(suite) if !suite.is_empty() => format!("{suite}:{id}"),
        _ => id.to_string(),
    }
}

/// Load held-out benchmark items from either a `manifest.json` file
/// (`heldout_bench`, `heldout_bench_v2`, `heldout_bench_v2_canary` — including
/// `answer` and `test_harness` when substantial) or a reasoning JSONL file
/// (`vox_think`, `gsm8k_think`, `math500_think` — skipping `< 8`-token numeric
/// answers like `"42"` cleanly so short numbers never false-positive).
pub(crate) fn load_suite_items(
    suite_name: Option<&str>,
    suite_path: &Path,
) -> Result<Vec<SuiteBenchItem>> {
    use std::io::{BufRead, BufReader};

    let ext = suite_path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("");
    if ext.eq_ignore_ascii_case("jsonl") {
        let file = std::fs::File::open(suite_path)?;
        let reader = BufReader::new(file);
        let mut items = Vec::new();
        for (idx, line) in reader.lines().enumerate() {
            let line = line?;
            if line.trim().is_empty() {
                continue;
            }
            let v: serde_json::Value = serde_json::from_str(&line)?;
            let raw_id = v
                .get("id")
                .and_then(|x| x.as_str())
                .map(ToString::to_string)
                .unwrap_or_else(|| format!("row_{idx}"));
            let base_id = format_suite_task_id(suite_name, &raw_id);

            for ans_key in ["answer", "solution", "reference"] {
                if let Some(ans) = v.get(ans_key).and_then(|x| x.as_str()) {
                    let toks = tokenize(ans);
                    // Skip short numeric/symbolic answers (< 8 tokens, e.g. "42") cleanly.
                    if toks.len() >= TEXT_NGRAM_SIZE
                        && word_ngrams(&toks, TEXT_NGRAM_SIZE).len() >= TEXT_NGRAM_SIZE
                    {
                        let id = if ans_key == "answer" {
                            base_id.clone()
                        } else {
                            format!("{base_id}#{ans_key}")
                        };
                        items.push(SuiteBenchItem {
                            id,
                            text: ans.to_string(),
                            match_prompts_too: false,
                        });
                    }
                }
            }

            let has_program = if let Some(prog) = v.get("program").and_then(|x| x.as_str()) {
                let toks = tokenize(prog);
                if toks.len() >= TEXT_NGRAM_SIZE
                    && word_ngrams(&toks, TEXT_NGRAM_SIZE).len() >= TEXT_NGRAM_SIZE
                {
                    items.push(SuiteBenchItem {
                        id: format!("{base_id}#program"),
                        text: prog.to_string(),
                        match_prompts_too: true,
                    });
                }
                true
            } else {
                false
            };

            // For math/word-problem JSONLs (`gsm8k_think`, `math500_think`), `rust_bench`
            // (`prompt`), and `agent_episodes` (`user_request` + `reference` array), audit
            // substantive text (`|ngrams| >= 8`) so leaked eval problems are caught.
            if !has_program {
                for q_key in ["question", "prompt", "user_request"] {
                    if let Some(q) = v.get(q_key).and_then(|x| x.as_str()) {
                        let toks = tokenize(q);
                        if toks.len() >= TEXT_NGRAM_SIZE
                            && word_ngrams(&toks, TEXT_NGRAM_SIZE).len() >= TEXT_NGRAM_SIZE
                        {
                            items.push(SuiteBenchItem {
                                id: format!("{base_id}#{q_key}"),
                                text: q.to_string(),
                                match_prompts_too: true,
                            });
                        }
                    }
                }
            }
            if let Some(refs) = v.get("reference").and_then(|x| x.as_array()) {
                let joined: String = refs
                    .iter()
                    .filter_map(|x| x.as_str())
                    .collect::<Vec<_>>()
                    .join("\n");
                let toks = tokenize(&joined);
                if toks.len() >= TEXT_NGRAM_SIZE
                    && word_ngrams(&toks, TEXT_NGRAM_SIZE).len() >= TEXT_NGRAM_SIZE
                {
                    items.push(SuiteBenchItem {
                        id: format!("{base_id}#reference"),
                        text: joined,
                        match_prompts_too: false,
                    });
                }
            }
        }
        return Ok(items);
    }

    let content = vox_bounded_fs::read_utf8_path_capped(suite_path)?;
    let v: serde_json::Value = serde_json::from_str(&content)?;
    let benchmarks = v
        .get("benchmarks")
        .and_then(|b| b.as_array())
        .cloned()
        .unwrap_or_default();
    let mut items = Vec::with_capacity(benchmarks.len() * 2);
    for item in &benchmarks {
        let Some(raw_id) = item.get("id").and_then(|x| x.as_str()) else {
            continue;
        };
        let base_id = format_suite_task_id(suite_name, raw_id);
        if let Some(ans) = item
            .get("answer")
            .or_else(|| item.get("reference"))
            .or_else(|| item.get("solution"))
            .and_then(|x| x.as_str())
        {
            let cleaned = strip_eligibility_header(ans);
            let toks = tokenize(cleaned);
            if !toks.is_empty() && !is_short_non_code_answer(&toks) {
                items.push(SuiteBenchItem {
                    id: base_id.clone(),
                    text: cleaned.to_string(),
                    match_prompts_too: false,
                });
            }
        }
        for harness_key in ["test_harness", "canonical_harness"] {
            if let Some(harness) = item.get(harness_key).and_then(|x| x.as_str()) {
                let toks = tokenize(harness);
                if toks.len() >= TEXT_NGRAM_SIZE
                    && word_ngrams(&toks, TEXT_NGRAM_SIZE).len() >= TEXT_NGRAM_SIZE
                {
                    items.push(SuiteBenchItem {
                        id: format!("{base_id}#{harness_key}"),
                        text: harness.to_string(),
                        match_prompts_too: false,
                    });
                }
            }
        }
    }
    Ok(items)
}

/// Public helper loading [`BenchTask`] entries from any supported suite file
/// (`manifest.json` or `reasoning.jsonl`).
pub fn load_suite_bench_tasks(
    suite_name: Option<&str>,
    suite_path: &Path,
) -> Result<Vec<BenchTask>> {
    Ok(load_suite_items(suite_name, suite_path)?
        .into_iter()
        .map(|it| BenchTask {
            id: it.id,
            answer: it.text,
        })
        .collect())
}

struct PreparedBenchTask {
    id: String,
    n: usize,
    grams: HashSet<String>,
    allow_containment: bool,
    allow_post_think_jaccard: bool,
    match_prompts_too: bool,
}

/// Pre-indexed multi-suite benchmark n-gram table for fast per-JSONL-file
/// scanning and caching.
pub(crate) struct PreparedBenchIndex {
    tasks: Vec<PreparedBenchTask>,
    bench_vocab: HashSet<String>,
    gram_index: std::collections::BTreeMap<usize, std::collections::HashMap<String, Vec<usize>>>,
}

impl PreparedBenchIndex {
    pub(crate) fn from_items(items: Vec<SuiteBenchItem>) -> Self {
        use std::collections::{BTreeMap, HashMap};

        let mut tasks: Vec<PreparedBenchTask> = Vec::with_capacity(items.len());
        let mut bench_vocab: HashSet<String> = HashSet::new();
        let mut gram_index: BTreeMap<usize, HashMap<String, Vec<usize>>> = BTreeMap::new();

        for item in items {
            let task_tokens = tokenize(strip_eligibility_header(&item.text));
            if task_tokens.is_empty() || is_short_non_code_answer(&task_tokens) {
                continue;
            }
            let n = TEXT_NGRAM_SIZE.min(task_tokens.len());
            let grams = word_ngrams(&task_tokens, n);
            if grams.is_empty() {
                continue;
            }
            // 8-gram containment (`|bench_ngrams ∩ row_ngrams| / |bench_ngrams|`)
            // applies whenever `|bench_ngrams| >= 8` (true 8-grams).
            let allow_containment = n == TEXT_NGRAM_SIZE && grams.len() >= TEXT_NGRAM_SIZE;
            let allow_post_think_jaccard = n == TEXT_NGRAM_SIZE;

            for tok in &task_tokens {
                bench_vocab.insert(tok.clone());
            }
            let ti = tasks.len();
            let map = gram_index.entry(n).or_default();
            for g in &grams {
                map.entry(g.clone()).or_default().push(ti);
            }
            tasks.push(PreparedBenchTask {
                id: item.id,
                n,
                grams,
                allow_containment,
                allow_post_think_jaccard,
                match_prompts_too: item.match_prompts_too,
            });
        }

        Self {
            tasks,
            bench_vocab,
            gram_index,
        }
    }

    fn score_tokens(
        &self,
        ctoks: &[String],
        is_post_think: bool,
        is_prompt: bool,
        best: &mut [f64],
    ) {
        if ctoks.is_empty() || self.tasks.is_empty() {
            return;
        }
        if (is_post_think || is_prompt) && ctoks.len() < TEXT_NGRAM_SIZE {
            return;
        }

        for (&n, gram_map) in &self.gram_index {
            if (is_post_think || is_prompt) && n < TEXT_NGRAM_SIZE {
                continue;
            }
            let mut hit_indices: Vec<usize> = Vec::new();
            if ctoks.len() < n {
                if ctoks.iter().all(|t| self.bench_vocab.contains(t.as_str())) {
                    let key = ctoks.join("\u{1}");
                    if let Some(indices) = gram_map.get(&key) {
                        hit_indices.extend_from_slice(indices);
                    }
                }
            } else {
                for w in ctoks.windows(n) {
                    if w.iter().all(|t| self.bench_vocab.contains(t.as_str())) {
                        let key = w.join("\u{1}");
                        if let Some(indices) = gram_map.get(&key) {
                            hit_indices.extend_from_slice(indices);
                        }
                    }
                }
            }
            if hit_indices.is_empty() {
                continue;
            }
            hit_indices.sort_unstable();
            hit_indices.dedup();
            let comp_grams = word_ngrams(ctoks, n);
            for ti in hit_indices {
                let task = &self.tasks[ti];
                debug_assert_eq!(task.n, n);
                if is_prompt && (!task.match_prompts_too || !task.allow_containment) {
                    continue;
                }
                let inter = task.grams.intersection(&comp_grams).count();
                if inter == 0 {
                    continue;
                }
                let mut sim = 0.0_f64;
                if !is_prompt && (!is_post_think || task.allow_post_think_jaccard) {
                    let union = task.grams.len() + comp_grams.len() - inter;
                    if union > 0 {
                        sim = sim.max(inter as f64 / union as f64);
                    }
                }
                if task.allow_containment && ctoks.len() >= TEXT_NGRAM_SIZE {
                    let cont = inter as f64 / task.grams.len() as f64;
                    sim = sim.max(cont);
                }
                if sim > best[ti] {
                    best[ti] = sim;
                }
            }
        }
    }

    /// Scan a single JSONL file against this benchmark index.
    /// Returns `Ok(saw_any_completion)` when clean, or `Err(vec_of_leaked_id_and_score)`.
    pub(crate) fn scan_jsonl_file(
        &self,
        path: &Path,
    ) -> Result<std::result::Result<bool, Vec<(String, f64)>>> {
        use std::io::{BufRead, BufReader};

        let file = std::fs::File::open(path)?;
        let reader = BufReader::new(file);
        let mut best = vec![0.0_f64; self.tasks.len()];
        let mut saw_any_completion = false;
        let has_prompt_tasks = self.tasks.iter().any(|t| t.match_prompts_too);

        for line in reader.lines() {
            let line = line?;
            if line.trim().is_empty() {
                continue;
            }
            let Ok(row) = serde_json::from_str::<serde_json::Value>(&line) else {
                continue;
            };
            let completions = extract_row_completions(&row);
            if !completions.is_empty() {
                saw_any_completion = true;
            }
            for text in &completions {
                let ctoks = tokenize(text);
                self.score_tokens(&ctoks, false, false, &mut best);
                for stripped in strip_think_blocks(text) {
                    let stoks = tokenize(&stripped);
                    self.score_tokens(&stoks, true, false, &mut best);
                }
            }
            if has_prompt_tasks {
                for ptext in extract_row_prompts(&row) {
                    let ptoks = tokenize(&ptext);
                    self.score_tokens(&ptoks, false, true, &mut best);
                }
            }
        }

        let leaks: Vec<(String, f64)> = self
            .tasks
            .iter()
            .zip(best)
            .filter(|(_, score)| *score >= TEXT_LEAK_THRESHOLD)
            .map(|(t, score)| (t.id.clone(), score))
            .collect();

        if leaks.is_empty() {
            Ok(Ok(saw_any_completion))
        } else {
            Ok(Err(leaks))
        }
    }
}

/// Collect sorted, deduplicated `.jsonl` paths from `corpus_dirs` plus any
/// explicit `corpus_files` that exist on disk.
pub(crate) fn collect_corpus_jsonl_files(
    corpus_dirs: &[&Path],
    corpus_files: &[&Path],
) -> Result<Vec<std::path::PathBuf>> {
    let mut seen = HashSet::new();
    let mut files = Vec::new();

    for dir in corpus_dirs {
        if !dir.exists() || !dir.is_dir() {
            continue;
        }
        let rd = std::fs::read_dir(dir)?;
        for entry in rd.flatten() {
            let path = entry.path();
            if path.extension().and_then(|e| e.to_str()) != Some("jsonl") || !path.is_file() {
                continue;
            }
            let canon = std::fs::canonicalize(&path).unwrap_or_else(|_| path.clone());
            if seen.insert(canon) {
                files.push(path);
            }
        }
    }

    for &f in corpus_files {
        if !f.exists() || !f.is_file() {
            continue;
        }
        let canon = std::fs::canonicalize(f).unwrap_or_else(|_| f.to_path_buf());
        if seen.insert(canon) {
            files.push(f.to_path_buf());
        }
    }

    files.sort();
    Ok(files)
}

/// Assert that no item across multiple held-out benchmark suites (`manifest.json`
/// or `reasoning.jsonl`) leaks into any JSONL file in `corpus_dirs` or
/// `corpus_files` via symmetric n-gram Jaccard or 8-gram containment (on both
/// full completions and `post-</think>` stripped completions).
pub fn assert_no_multi_suite_leakage(
    suites: &[(&str, &Path)],
    corpus_dirs: &[&Path],
    corpus_files: &[&Path],
) -> Result<()> {
    let mut all_items = Vec::new();
    for &(suite_name, suite_path) in suites {
        if !suite_path.exists() {
            continue;
        }
        let label = (!suite_name.is_empty()).then_some(suite_name);
        all_items.extend(load_suite_items(label, suite_path)?);
    }
    let index = PreparedBenchIndex::from_items(all_items);
    let jsonl_files = collect_corpus_jsonl_files(corpus_dirs, corpus_files)?;

    let mut saw_any_completion = false;
    let mut leak_best: std::collections::BTreeMap<String, f64> = std::collections::BTreeMap::new();

    for path in &jsonl_files {
        match index.scan_jsonl_file(path)? {
            Ok(saw) => {
                saw_any_completion |= saw;
            }
            Err(leaks) => {
                saw_any_completion = true;
                for (id, score) in leaks {
                    let entry = leak_best.entry(id).or_insert(0.0);
                    if score > *entry {
                        *entry = score;
                    }
                }
            }
        }
    }

    if !saw_any_completion && leak_best.is_empty() {
        return Ok(());
    }

    if !leak_best.is_empty() {
        let details: Vec<String> = leak_best
            .iter()
            .map(|(id, sim)| format!("{id} (overlap={sim:.2})"))
            .collect();
        bail!(
            "bench-answer / corpus-completion leakage detected ({} task(s)): {}",
            leak_best.len(),
            details.join(", ")
        );
    }
    Ok(())
}

/// Assert that no bench task's `answer` (or `test_harness`) in `bench_path` is
/// verbatim or contained (8-gram Jaccard / 8-gram containment, full and
/// `post-</think>`) in any corpus completion under `corpus_dirs`.
///
/// Returns `Ok(())` when clean, `Err(...)` naming every leaked task id and
/// its overlap score otherwise.
pub fn assert_no_text_leakage(bench_path: &Path, corpus_dirs: &[&Path]) -> Result<()> {
    assert_no_multi_suite_leakage(&[("", bench_path)], corpus_dirs, &[])
}

/// Containment (not Jaccard) leakage check for a whole candidate *file*: the share of a
/// bench answer's word n-grams that appear in `text`. Jaccard dilutes toward 0 when a short
/// answer is embedded in a long file, so the corpus source-pool guard uses containment.
/// Skips short non-code math answers (`< 8` tokens such as `"42"`). Returns the first task
/// at/above [`TEXT_LEAK_THRESHOLD`] with its score.
pub fn leaked_bench_task_contained(tasks: &[BenchTask], text: &str) -> Option<(String, f64)> {
    let text_tokens = tokenize(text);
    for task in tasks {
        let task_tokens = tokenize(strip_eligibility_header(&task.answer));
        if task_tokens.is_empty() || is_short_non_code_answer(&task_tokens) {
            continue;
        }
        let n = TEXT_NGRAM_SIZE.min(task_tokens.len());
        let task_grams = word_ngrams(&task_tokens, n);
        let text_grams = word_ngrams(&text_tokens, n);
        let hit = task_grams.intersection(&text_grams).count() as f64;
        let score = hit / task_grams.len() as f64;
        if score >= TEXT_LEAK_THRESHOLD {
            return Some((task.id.clone(), score));
        }
    }
    None
}

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    fn manifest(train: &[&str], eval: &[&str]) -> SplitManifest {
        SplitManifest {
            train_tools: train.iter().map(|s| s.to_string()).collect(),
            eval_tools: eval.iter().map(|s| s.to_string()).collect(),
            seed: 42,
            eval_frac: 0.2,
        }
    }

    #[test]
    fn clean_corpus_passes() {
        let dir = tempfile::tempdir().unwrap();
        let m = manifest(
            &["read_file", "write_file"],
            &["search_code", "grep_pattern"],
        );
        assert_no_leakage(dir.path(), &m).expect("clean corpus should pass");
    }

    #[test]
    fn exact_leakage_fails() {
        let dir = tempfile::tempdir().unwrap();
        let m = manifest(
            &["read_file", "write_file", "shell_exec"],
            &["search_code", "write_file"], // write_file in both
        );
        let err = assert_no_leakage(dir.path(), &m).unwrap_err();
        assert!(
            err.to_string().contains("leakage detected"),
            "expected leakage error, got: {err}"
        );
    }

    #[test]
    fn near_dup_leakage_fails() {
        let dir = tempfile::tempdir().unwrap();
        // "read_file" and "read_files" are very similar (high Jaccard on 3-grams)
        let m = manifest(
            &["read_file_content"],
            &["read_file_contents"], // near-dup
        );
        let result = assert_no_leakage(dir.path(), &m);
        // These names have high trigram similarity — should fail
        assert!(
            result.is_err(),
            "near-duplicate tool names should trigger leakage check"
        );
    }

    #[test]
    fn distinct_names_pass_near_dup_check() {
        let dir = tempfile::tempdir().unwrap();
        // Completely different names
        let m = manifest(
            &["write_file", "shell_exec"],
            &["search_semantic", "list_branches"],
        );
        assert_no_leakage(dir.path(), &m).expect("distinct names should pass");
    }

    #[test]
    fn corpus_row_leakage_detected_across_partition_files() {
        // F5: REAL row-level leakage — the SAME tool has rows in BOTH the train and
        // eval partition files (filenames carry the partition). This is the failure the
        // old `check_corpus_rows` could never catch (it bucketed by manifest membership,
        // so a tool could only ever land in one bucket → intersection always empty).
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(
            dir.path().join("corpus.train.jsonl"),
            "{\"tool\":\"shared_tool\",\"output\":\"x\"}\n",
        )
        .unwrap();
        std::fs::write(
            dir.path().join("corpus.eval.jsonl"),
            "{\"tool\":\"shared_tool\",\"output\":\"y\"}\n",
        )
        .unwrap();
        // Manifest itself is clean (no exact/near-dup overlap) — the leakage is purely
        // at the row level across the two partition files.
        let m = manifest(&["alpha_tool"], &["beta_tool"]);
        let err = assert_no_leakage(dir.path(), &m).unwrap_err();
        assert!(
            err.to_string().contains("row leakage"),
            "row-level cross-partition leakage should be detected: {err}"
        );
    }

    #[test]
    fn corpus_rows_partitioned_cleanly_pass() {
        // A tool confined to a single partition file is NOT leakage.
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(
            dir.path().join("corpus.train.jsonl"),
            "{\"tool\":\"train_only\",\"output\":\"x\"}\n",
        )
        .unwrap();
        std::fs::write(
            dir.path().join("corpus.eval.jsonl"),
            "{\"tool\":\"eval_only\",\"output\":\"y\"}\n",
        )
        .unwrap();
        let m = manifest(&["train_only"], &["eval_only"]);
        assert_no_leakage(dir.path(), &m).expect("cleanly partitioned rows must pass");
    }

    #[test]
    fn corpus_without_partition_filenames_is_skipped() {
        // Files with no partition marker can't be attributed to a partition; the row
        // check abstains (no false protection, no false positive).
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(
            dir.path().join("corpus.jsonl"),
            "{\"tool\":\"ambiguous_tool\",\"output\":\"x\"}\n",
        )
        .unwrap();
        let m = manifest(&["alpha_tool"], &["beta_tool"]);
        assert_no_leakage(dir.path(), &m).expect("unpartitioned corpus must not false-fail");
    }

    #[test]
    fn split_manifest_round_trips() {
        let m = manifest(&["tool_a", "tool_b"], &["tool_c"]);
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("split_manifest.json");
        std::fs::write(&path, serde_json::to_string(&m).unwrap()).unwrap();
        let loaded = load_split_manifest(&path).unwrap();
        assert_eq!(loaded.train_tools, m.train_tools);
        assert_eq!(loaded.eval_tools, m.eval_tools);
        assert_eq!(loaded.seed, 42);
    }

    // -----------------------------------------------------------------
    // Text n-gram leakage (Task D3, step 1: the failing test written
    // before `assert_no_text_leakage` existed — kept as the permanent
    // regression test now that it passes).
    // -----------------------------------------------------------------

    fn write_bench(dir: &Path, tasks: &[(&str, &str)]) -> std::path::PathBuf {
        let benchmarks: Vec<serde_json::Value> = tasks
            .iter()
            .map(|(id, answer)| serde_json::json!({"id": id, "answer": answer}))
            .collect();
        let doc = serde_json::json!({
            "schema": "vox_mens_bench_manifest_v1",
            "benchmarks": benchmarks,
        });
        let path = dir.join("manifest.json");
        std::fs::write(&path, serde_json::to_string(&doc).unwrap()).unwrap();
        path
    }

    fn write_corpus_jsonl(dir: &Path, name: &str, completions: &[&str]) {
        let body: String = completions
            .iter()
            .map(|c| serde_json::json!({"response": c}).to_string() + "\n")
            .collect();
        std::fs::write(dir.join(name), body).unwrap();
    }

    const FN_ADD_BODY: &str =
        "fn add(a: int, b: int) to int {\n    let sum = a + b\n    return sum\n}";

    #[test]
    fn text_leakage_detected_when_answer_appears_verbatim_in_corpus() {
        let bench_dir = tempfile::tempdir().unwrap();
        let bench_path = write_bench(bench_dir.path(), &[("fn_add", FN_ADD_BODY)]);

        let corpus_dir = tempfile::tempdir().unwrap();
        write_corpus_jsonl(corpus_dir.path(), "train.jsonl", &[FN_ADD_BODY]);

        let err = assert_no_text_leakage(&bench_path, &[corpus_dir.path()]).unwrap_err();
        assert!(
            err.to_string().contains("fn_add"),
            "expected leaked task id in error, got: {err}"
        );
    }

    #[test]
    fn text_leakage_clean_when_answer_absent_from_corpus() {
        let bench_dir = tempfile::tempdir().unwrap();
        let bench_path = write_bench(bench_dir.path(), &[("fn_add", FN_ADD_BODY)]);

        let corpus_dir = tempfile::tempdir().unwrap();
        write_corpus_jsonl(
            corpus_dir.path(),
            "train.jsonl",
            &["fn totally_unrelated_thing(x: str) to str {\n    return x.to_upper()\n}"],
        );

        assert_no_text_leakage(&bench_path, &[corpus_dir.path()])
            .expect("distinct completion must not trip the leakage gate");
    }

    #[test]
    fn text_leakage_ignores_missing_corpus_dir() {
        let bench_dir = tempfile::tempdir().unwrap();
        let bench_path = write_bench(bench_dir.path(), &[("fn_add", FN_ADD_BODY)]);
        let missing = std::path::Path::new("/does/not/exist/target/dogfood");
        assert_no_text_leakage(&bench_path, &[missing])
            .expect("a missing (not-yet-built) corpus dir must not fail the gate");
    }

    #[test]
    fn leaked_bench_task_flags_verbatim_text_and_passes_distinct_text() {
        let bench = vec![BenchTask {
            id: "fn_add".into(),
            answer: FN_ADD_BODY.into(),
        }];
        let hit = leaked_bench_task(&format!("// wrapper\n{FN_ADD_BODY}"), &bench);
        assert_eq!(hit.map(|(id, _)| id), Some("fn_add"));
        assert!(
            leaked_bench_task("fn mul(a: int, b: int) to int { return a * b }", &bench).is_none()
        );
    }

    #[test]
    fn load_bench_texts_reads_any_string_field() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("manifest.json");
        std::fs::write(
            &path,
            r#"{"benchmarks":[{"id":"a","description":"define fn a","answer":"fn a() {}"},{"id":"b"}]}"#,
        )
        .unwrap();
        let descs = load_bench_texts(&path, "description").unwrap();
        assert_eq!(descs.len(), 1);
        assert_eq!(descs[0].answer, "define fn a");
    }

    /// Step 5/6 mutation-verification companion: reproduces the 4 tasks
    /// named leaked in docs/superpowers/plans/2026-09-12-mens-end-to-end-completion.md
    /// (§L-4) — `fn_add`, `fn_greet`, `query_list_items`, `component_button`
    /// — against a corpus containing their (former) verbatim answers, and
    /// confirms every one is caught.
    #[test]
    fn all_four_originally_leaked_tasks_are_caught() {
        let bench_dir = tempfile::tempdir().unwrap();
        let bench_path = write_bench(
            bench_dir.path(),
            &[
                ("fn_add", FN_ADD_BODY),
                (
                    "fn_greet",
                    "fn greet(name: str) to str {\n    return \"Hello, \" + name\n}",
                ),
                (
                    "query_list_items",
                    "query list_items() to list[Item] {\n    return db.query(\"select * from items\")\n}",
                ),
                (
                    "component_button",
                    "component Button(label: str) {\n    render button(label)\n}",
                ),
            ],
        );

        let corpus_dir = tempfile::tempdir().unwrap();
        write_corpus_jsonl(
            corpus_dir.path(),
            "train.jsonl",
            &[
                FN_ADD_BODY,
                "fn greet(name: str) to str {\n    return \"Hello, \" + name\n}",
                "query list_items() to list[Item] {\n    return db.query(\"select * from items\")\n}",
                "component Button(label: str) {\n    render button(label)\n}",
            ],
        );

        let err = assert_no_text_leakage(&bench_path, &[corpus_dir.path()]).unwrap_err();
        let msg = err.to_string();
        for id in ["fn_add", "fn_greet", "query_list_items", "component_button"] {
            assert!(msg.contains(id), "expected '{id}' in leakage error: {msg}");
        }
    }

    #[test]
    fn leaked_bench_task_catches_answer_embedded_in_long_file() {
        let tasks = vec![BenchTask {
            id: "fn_add".into(),
            answer: FN_ADD_BODY.into(),
        }];
        let mut file = String::new();
        for i in 0..40 {
            file.push_str(&format!(
                "fn helper_{i}(x: int) to int {{\n    return x * {i} + 7\n}}\n"
            ));
        }
        file.push_str(FN_ADD_BODY);
        let hit =
            leaked_bench_task_contained(&tasks, &file).expect("embedded answer must be caught");
        assert_eq!(hit.0, "fn_add");
        assert!(
            leaked_bench_task_contained(&tasks, "fn other(y: str) to str {\n    return y\n}")
                .is_none()
        );
    }

    #[test]
    fn text_leakage_fast_index_matches_short_and_long_answers_across_rows() {
        let short_answer = "fn ping() to int { return 1 }"; // < 8 tokens
        let long_answer = FN_ADD_BODY; // >= 8 tokens
        let bench_dir = tempfile::tempdir().unwrap();
        let bench_path = write_bench(
            bench_dir.path(),
            &[
                ("short_task", short_answer),
                ("long_task", long_answer),
                (
                    "clean_task",
                    "fn untouched(z: bool) to bool { return not z }",
                ),
            ],
        );

        let corpus_dir = tempfile::tempdir().unwrap();
        let rows = [
            serde_json::json!({"prompt": "noise", "response": "fn unrelated(x: int) to int { return x + 99 }"}).to_string(),
            serde_json::json!({"prompt": "p1", "completion": short_answer}).to_string(),
            serde_json::json!({"prompt": "p2", "vox_code": long_answer}).to_string(),
        ]
        .join("\n")
            + "\n";
        std::fs::write(corpus_dir.path().join("mix.jsonl"), rows).unwrap();

        let err = assert_no_text_leakage(&bench_path, &[corpus_dir.path()]).unwrap_err();
        let msg = err.to_string();
        assert!(msg.contains("short_task"), "missing short_task: {msg}");
        assert!(msg.contains("long_task"), "missing long_task: {msg}");
        assert!(!msg.contains("clean_task"), "unexpected clean_task: {msg}");
    }

    const STRING_IS_ROTATION_V2: &str = "fn string_is_rotation(a: str, b: str) to bool {\n    if a.len() != b.len() {\n        return false\n    }\n    let doubled: str = a + a\n    return doubled.contains(b)\n}";

    fn build_300_token_think_prefix() -> String {
        let mut s = String::from("<think>\n");
        for step in 1..=35 {
            s.push_str(&format!(
                "Step {step}: inspect rotation invariants over candidate buffer alpha_{step} and verify index offset delta_{step} remains within slice bounds.\n"
            ));
        }
        s.push_str("</think>\n\n");
        s
    }

    #[test]
    fn containment_catches_20_token_bench_solution_inside_350_token_think_across_all_row_schemas() {
        let think_prefix = build_300_token_think_prefix();
        let wrapped_post_think = format!(
            "{think_prefix}{STRING_IS_ROTATION_V2}\n\nfn unrelated_post_helper(k: int) to int {{\n    let mut acc: int = 0\n    let mut idx: int = 0\n    while idx < k {{\n        acc = acc + idx * 3 + 1\n        idx = idx + 1\n    }}\n    return acc\n}}"
        );
        // Verify symmetric Jaccard alone would miss `wrapped_post_think` (`~0.04 << 0.50`).
        let bench_grams = word_ngrams(&tokenize(STRING_IS_ROTATION_V2), TEXT_NGRAM_SIZE);
        let full_grams = word_ngrams(&tokenize(&wrapped_post_think), TEXT_NGRAM_SIZE);
        let sym_jaccard = jaccard_ngrams(&bench_grams, &full_grams);
        assert!(
            sym_jaccard < 0.10,
            "expected symmetric Jaccard dilution < 0.10, got {sym_jaccard:.4}"
        );
        assert!(bench_grams.len() >= TEXT_NGRAM_SIZE);

        // Also test unclosed `<think>` (full-completion 8-gram containment path).
        let unclosed_think = format!(
            "<think>\n{}\n{STRING_IS_ROTATION_V2}\nStill reasoning about edge cases without closing tag.",
            think_prefix
                .replace("<think>\n", "")
                .replace("</think>\n\n", "")
        );

        let bench_dir = tempfile::tempdir().unwrap();
        let bench_path = write_bench(
            bench_dir.path(),
            &[("string_is_rotation", STRING_IS_ROTATION_V2)],
        );

        for (schema_label, row_json) in [
            (
                "response_post_think_plus_helper",
                serde_json::json!({"response": wrapped_post_think}),
            ),
            (
                "output_unclosed_think",
                serde_json::json!({"output": unclosed_think}),
            ),
            (
                "messages_assistant_only",
                serde_json::json!({
                    "messages": [
                        {"role": "user", "content": "Write string_is_rotation"},
                        {"role": "assistant", "content": format!("{think_prefix}{STRING_IS_ROTATION_V2}")}
                    ]
                }),
            ),
        ] {
            let corpus_dir = tempfile::tempdir().unwrap();
            std::fs::write(
                corpus_dir.path().join("train.jsonl"),
                format!("{row_json}\n"),
            )
            .unwrap();
            let err = assert_no_text_leakage(&bench_path, &[corpus_dir.path()]).expect_err(
                &format!("schema {schema_label} must fail closed on leaked bench fn"),
            );
            assert!(
                err.to_string().contains("string_is_rotation"),
                "schema {schema_label} error should name leaked task: {err}"
            );
        }
    }

    #[test]
    fn short_numeric_and_symbolic_math_answers_never_false_positive() {
        let suite_dir = tempfile::tempdir().unwrap();
        let math_jsonl = suite_dir.path().join("reasoning.jsonl");
        let math_rows = [
            serde_json::json!({
                "id": "math-short-42",
                "question": "A regular hexagon has equilateral triangles of perimeter 21 inches; find hexagon perimeter.",
                "answer": "42"
            })
            .to_string(),
            serde_json::json!({
                "id": "math-short-frac",
                "question": "Evaluate common fraction value for a distinct rational expression over non-overlapping polynomials.",
                "answer": "\\frac{14}{3}"
            })
            .to_string(),
        ]
        .join("\n")
            + "\n";
        std::fs::write(&math_jsonl, math_rows).unwrap();

        let manifest_with_42 = write_bench(suite_dir.path(), &[("manifest_short_42", "42")]);

        let corpus_dir = tempfile::tempdir().unwrap();
        let train_rows = [
            serde_json::json!({"response": "42"}).to_string(),
            serde_json::json!({"output": "<think>\nCompute 6 * 7 = 42.\n</think>\n\n42"}).to_string(),
            serde_json::json!({
                "messages": [
                    {"role": "user", "content": "What is 6 times 7?"},
                    {"role": "assistant", "content": "<think>\nMultiply six by seven to obtain 42.\n</think>\n\n42"}
                ]
            })
            .to_string(),
            serde_json::json!({"response": "fn answer_meaning() to int {\n    return 42\n}"}).to_string(),
        ]
        .join("\n")
            + "\n";
        std::fs::write(corpus_dir.path().join("train.jsonl"), train_rows).unwrap();

        assert_no_multi_suite_leakage(
            &[
                ("math500_think", &math_jsonl),
                ("heldout_bench", &manifest_with_42),
            ],
            &[corpus_dir.path()],
            &[],
        )
        .expect("short <8-token numeric/math answers like '42' must never false-positive");
    }

    #[test]
    fn clean_distinct_vox_functions_with_think_traces_pass_cleanly() {
        let bench_dir = tempfile::tempdir().unwrap();
        let bench_path = write_bench(
            bench_dir.path(),
            &[
                ("string_is_rotation", STRING_IS_ROTATION_V2),
                ("fn_add", FN_ADD_BODY),
            ],
        );
        let think_prefix = build_300_token_think_prefix();
        let clean_fn = format!(
            "{think_prefix}fn rolling_checksum(values: list[int], modulus: int) to int {{\n    let mut acc: int = 1\n    let mut idx: int = 0\n    while idx < values.len() {{\n        acc = (acc * 31 + values[idx].unwrap()) % modulus\n        idx = idx + 1\n    }}\n    return acc\n}}"
        );
        let corpus_dir = tempfile::tempdir().unwrap();
        let row = serde_json::json!({
            "response": clean_fn,
            "output": clean_fn,
            "messages": [
                {"role": "user", "content": "Implement rolling_checksum"},
                {"role": "assistant", "content": clean_fn}
            ]
        });
        std::fs::write(corpus_dir.path().join("train.jsonl"), format!("{row}\n")).unwrap();

        assert_no_text_leakage(&bench_path, &[corpus_dir.path()])
            .expect("clean distinct Vox functions with <think> must pass cleanly");
    }
}
