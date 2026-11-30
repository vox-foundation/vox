//! Multi-source `dogfood_v7` JSONL normalizer (`prompt`/`response`, `instruction`/`output`,
//! `messages`), 14-construct floor & `construct_richness_mean >= 0.150` checker, and
//! tail-truncation guard (`</think>` closure + balanced `{}` within token budget).

use std::collections::{BTreeMap, BTreeSet};
use std::io::{BufRead, BufReader};
use std::path::Path;

use anyhow::Context;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use vox_compiler::ast::decl::Decl;
use vox_compiler::lexer::{Token, lex};
use vox_compiler::parser::parse;
use xxhash_rust::xxh3::xxh3_64;

/// Canonical 14 Vox construct & task tags audited by the pre-train floor gate (`FEATURES.md` §4.3).
pub const CANONICAL_14_CONSTRUCTS: [&str; 14] = [
    "fn",
    "adt_match",
    "state_machine",
    "action",
    "query",
    "mutation",
    "workflow",
    "actor",
    "mcp_tool",
    "component",
    "page",
    "table",
    "test",
    "error_correction",
];

/// Unified `dogfood_v7` corpus record normalized across heterogeneous input schemas.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct V7CorpusRow {
    pub id: String,
    pub category: String,
    pub origin: String,
    pub response_mode: String,
    pub lane: String,
    pub task_family: String,
    pub source: String,
    pub prompt: String,
    pub response: String,
    pub think_tokens_est: usize,
    pub construct_tags: Vec<String>,
    pub rating: u8,
    pub difficulty: Option<u8>,
    pub mix_weight: f64,
    pub test_harness: Option<String>,
    pub training_eligible: bool,
}

impl V7CorpusRow {
    /// Conservative ChatML total token estimate (`STACK.md` §4.3):
    /// `ceil(bytes / 3.2) + 450` for system-prompted `code_only` and `+ 24` for systemless `<think>`.
    #[must_use]
    pub fn total_tokens_est(&self) -> usize {
        let content_bytes = self.prompt.len() + self.response.len();
        let body_toks = (content_bytes * 10).div_ceil(32);
        let overhead = if self.response_mode == "reasoning_trace" {
            24
        } else {
            450
        };
        body_toks + overhead
    }

    /// Serialize into canonical `vox_dogfood_v1` JSONL value with systemless 2-turn `messages`.
    #[must_use]
    pub fn to_dogfood_v1_json(&self) -> Value {
        let messages = if self.response_mode == "reasoning_trace" {
            json!([
                {"role": "system", "content": ""},
                {"role": "user", "content": self.prompt},
                {"role": "assistant", "content": self.response},
            ])
        } else {
            json!([
                {"role": "user", "content": self.prompt},
                {"role": "assistant", "content": self.response},
            ])
        };
        let mut obj = json!({
            "id": self.id,
            "prompt": self.prompt,
            "response": self.response,
            "instruction": self.prompt,
            "output": self.response,
            "messages": messages,
            "category": self.category,
            "origin": self.origin,
            "source": self.source,
            "lane": self.lane,
            "response_mode": self.response_mode,
            "task_family": self.task_family,
            "rating": self.rating,
            "mix_weight": self.mix_weight,
            "think_tokens_est": self.think_tokens_est,
            "construct_tags": self.construct_tags,
            "schema_version": "vox_dogfood_v1",
        });
        if let Some(d) = self.difficulty {
            obj["difficulty"] = json!(d);
        }
        if let Some(h) = &self.test_harness {
            obj["test_harness"] = json!(h);
        }
        obj
    }
}

/// Extract all fenced ```` ```vox ... ``` ```` or ```` ``` ... ``` ```` code blocks from `text`.
#[must_use]
pub fn extract_fenced_vox_blocks(text: &str) -> Vec<String> {
    let mut blocks = Vec::new();
    let mut rest = text;
    while let Some(open) = rest.find("```") {
        let after_open = &rest[open + 3..];
        let Some(nl) = after_open.find('\n') else {
            break;
        };
        let tag = after_open[..nl].trim().to_ascii_lowercase();
        let body_and_tail = &after_open[nl + 1..];
        let Some(close) = body_and_tail.find("```") else {
            break;
        };
        if tag.is_empty() || tag == "vox" {
            let block = body_and_tail[..close].trim();
            if !block.is_empty() {
                blocks.push(block.to_string());
            }
        }
        rest = &body_and_tail[close + 3..];
    }
    blocks
}

/// Strip a single outer markdown fence if present.
#[must_use]
pub fn strip_single_fence(text: &str) -> String {
    let t = text.trim();
    if let Some(blocks) = extract_fenced_vox_blocks(t).into_iter().last() {
        return blocks;
    }
    t.to_string()
}

fn estimate_think_tokens(response: &str) -> usize {
    let trimmed = response.trim_start();
    if let Some(open) = trimmed.find("<think>") {
        let after = &trimmed[open + "<think>".len()..];
        let think_body = match after.find("</think>") {
            Some(close) => &after[..close],
            None => after,
        };
        (think_body.len() * 10).div_ceil(32)
    } else {
        0
    }
}

/// Detect which of the 14 canonical constructs appear in `(category, task_family, prompt, response)`.
#[must_use]
pub fn classify_construct_tags(
    category: &str,
    task_family: &str,
    prompt: &str,
    response: &str,
) -> Vec<String> {
    let mut tags = BTreeSet::new();
    let cat = category.trim().to_ascii_lowercase();
    let fam = task_family.trim().to_ascii_lowercase();

    if cat == "error_correction" || fam == "error_correction" || cat.ends_with("_error_fix") {
        tags.insert("error_correction".to_string());
    }
    for mapped in [
        ("state_machine", "state_machine"),
        ("action", "action"),
        ("query", "query"),
        ("mutation", "mutation"),
        ("workflow", "workflow"),
        ("actor", "actor"),
        ("mcp_tool", "mcp_tool"),
        ("mcp_resource", "mcp_tool"),
        ("component", "component"),
        ("reactive_component", "component"),
        ("page", "page"),
        ("table", "table"),
        ("test", "test"),
        ("adt_match", "adt_match"),
    ] {
        if cat == mapped.0 {
            tags.insert(mapped.1.to_string());
        }
    }

    let target_code = if cat.starts_with("vox_reasoning") {
        extract_fenced_vox_blocks(prompt)
            .into_iter()
            .last()
            .unwrap_or_default()
    } else {
        let post = response
            .rfind("</think>")
            .map_or(response, |i| &response[i + "</think>".len()..]);
        if post.trim_start().starts_with('{')
            && let Ok(v) = serde_json::from_str::<Value>(post.trim())
            && let Some(sn) = v.get("vox_snippet").and_then(Value::as_str)
        {
            sn.to_string()
        } else {
            strip_single_fence(post)
        }
    };

    if target_code.trim().is_empty() {
        return tags.into_iter().collect();
    }

    let tokens = lex(&target_code);
    let mut saw_typedef = false;
    let mut saw_match = false;
    for sp in &tokens {
        match &sp.token {
            Token::Fn => {
                tags.insert("fn".to_string());
            }
            Token::TypeKw => saw_typedef = true,
            Token::Match => saw_match = true,
            Token::Workflow | Token::Activity => {
                tags.insert("workflow".to_string());
            }
            Token::Actor | Token::AtScheduled => {
                tags.insert("actor".to_string());
            }
            Token::AtMcpTool | Token::AtMcpResource | Token::AtTool | Token::AtResource => {
                tags.insert("mcp_tool".to_string());
            }
            Token::Component | Token::AtComponent | Token::AtV0 => {
                tags.insert("component".to_string());
            }
            Token::AtTest | Token::AtForall => {
                tags.insert("test".to_string());
            }
            Token::AtTable => {
                tags.insert("table".to_string());
            }
            Token::Ident(s) => match s.as_str() {
                "state_machine" => {
                    tags.insert("state_machine".to_string());
                }
                "action" | "server" => {
                    tags.insert("action".to_string());
                }
                "query" => {
                    tags.insert("query".to_string());
                }
                "mutation" => {
                    tags.insert("mutation".to_string());
                }
                "table" => {
                    tags.insert("table".to_string());
                }
                "routes" | "page" => {
                    tags.insert("page".to_string());
                }
                "tool" | "resource" => {
                    tags.insert("mcp_tool".to_string());
                }
                _ => {}
            },
            _ => {}
        }
    }
    if saw_typedef && saw_match {
        tags.insert("adt_match".to_string());
    }

    if let Ok(module) = parse(tokens) {
        let mut has_type_decl = false;
        for decl in &module.declarations {
            match decl {
                Decl::Function(_) => {
                    tags.insert("fn".to_string());
                }
                Decl::TypeDef(_) => has_type_decl = true,
                Decl::StateMachine(_) => {
                    tags.insert("state_machine".to_string());
                }
                Decl::Endpoint(ep) => {
                    use vox_compiler::ast::decl::EndpointKind;
                    match ep.kind {
                        EndpointKind::Query => tags.insert("query".to_string()),
                        EndpointKind::Mutation => tags.insert("mutation".to_string()),
                        EndpointKind::Server => tags.insert("action".to_string()),
                    };
                }
                Decl::Workflow(_) | Decl::Activity(_) => {
                    tags.insert("workflow".to_string());
                }
                Decl::Actor(_) | Decl::Scheduled(_) => {
                    tags.insert("actor".to_string());
                }
                Decl::McpTool(_) | Decl::McpResource(_) => {
                    tags.insert("mcp_tool".to_string());
                }
                Decl::ReactiveComponent(_) | Decl::V0Component(_) => {
                    tags.insert("component".to_string());
                }
                Decl::Page(_) | Decl::Routes(_) => {
                    tags.insert("page".to_string());
                }
                Decl::Table(_) => {
                    tags.insert("table".to_string());
                }
                Decl::Test(_) | Decl::Forall(_) => {
                    tags.insert("test".to_string());
                }
                _ => {}
            }
        }
        if has_type_decl && saw_match {
            tags.insert("adt_match".to_string());
        }
    }

    tags.into_iter().collect()
}

/// Normalize one heterogeneous JSONL line (`prompt`/`response`, `instruction`/`output`, `messages`).
pub fn normalize_jsonl_row(
    line: &str,
    default_origin: &str,
) -> Result<Option<V7CorpusRow>, String> {
    let trimmed = line.trim();
    if trimmed.is_empty() {
        return Ok(None);
    }
    let v: Value = serde_json::from_str(trimmed).map_err(|e| format!("invalid JSON: {e}"))?;
    if v.get("training_eligible").and_then(Value::as_bool) == Some(false) {
        return Ok(None);
    }

    let mut prompt = v
        .get("prompt")
        .and_then(Value::as_str)
        .or_else(|| v.get("instruction").and_then(Value::as_str))
        .unwrap_or("")
        .to_string();
    if let Some(inp) = v.get("input").and_then(Value::as_str)
        && !inp.trim().is_empty()
        && !prompt.contains(inp.trim())
    {
        prompt = format!("{}\n\n{}", prompt.trim_end(), inp.trim());
    }

    let mut response = v
        .get("response")
        .and_then(Value::as_str)
        .or_else(|| v.get("output").and_then(Value::as_str))
        .or_else(|| v.get("completion").and_then(Value::as_str))
        .or_else(|| v.get("vox_code").and_then(Value::as_str))
        .unwrap_or("")
        .to_string();

    if (prompt.trim().is_empty() || response.trim().is_empty())
        && let Some(msgs) = v.get("messages").and_then(Value::as_array)
    {
        if prompt.trim().is_empty() {
            let users: Vec<&str> = msgs
                .iter()
                .filter(|m| m.get("role").and_then(Value::as_str) == Some("user"))
                .filter_map(|m| m.get("content").and_then(Value::as_str))
                .collect();
            prompt = users.join("\n\n");
        }
        if response.trim().is_empty()
            && let Some(asst) = msgs
                .iter()
                .rev()
                .find(|m| m.get("role").and_then(Value::as_str) == Some("assistant"))
                .and_then(|m| m.get("content").and_then(Value::as_str))
        {
            response = asst.to_string();
        }
    }

    if prompt.trim().is_empty() || response.trim().is_empty() {
        return Ok(None);
    }

    let has_think = response.trim_start().starts_with("<think>");
    let response_mode = v
        .get("response_mode")
        .and_then(Value::as_str)
        .map(str::to_string)
        .unwrap_or_else(|| {
            if has_think {
                "reasoning_trace".to_string()
            } else {
                "code_only".to_string()
            }
        });

    let category = v
        .get("category")
        .and_then(Value::as_str)
        .or_else(|| v.get("record_type").and_then(Value::as_str))
        .unwrap_or("function")
        .to_string();
    let lane = v
        .get("lane")
        .and_then(Value::as_str)
        .unwrap_or("vox_codegen")
        .to_string();
    let task_family = v
        .get("task_family")
        .and_then(Value::as_str)
        .unwrap_or_else(|| {
            if category == "error_correction" {
                "error_correction"
            } else if response_mode == "reasoning_trace" {
                "vox_reasoning"
            } else {
                "vox_codegen"
            }
        })
        .to_string();
    let source = v
        .get("source")
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_string();
    let origin = v
        .get("origin")
        .and_then(Value::as_str)
        .filter(|s| !s.trim().is_empty())
        .map(str::to_string)
        .unwrap_or_else(|| {
            if category == "reasoning_replay" {
                "reasoning_replay".to_string()
            } else if source.contains("humaneval-vox") {
                "humaneval_vox_training_eligible".to_string()
            } else if source.starts_with("apps/")
                || source.starts_with("examples/")
                || source.starts_with("scripts/")
            {
                "human".to_string()
            } else {
                default_origin.to_string()
            }
        });

    let id = v
        .get("id")
        .and_then(Value::as_str)
        .filter(|s| !s.trim().is_empty())
        .map(str::to_string)
        .unwrap_or_else(|| {
            let h = xxh3_64(format!("{prompt}\0{response}").as_bytes());
            format!("v7-{h:016x}")
        });

    let think_tokens_est = estimate_think_tokens(&response);
    let construct_tags = classify_construct_tags(&category, &task_family, &prompt, &response);
    let rating = v
        .get("rating")
        .and_then(Value::as_u64)
        .map(|r| r.min(5) as u8)
        .unwrap_or(5);
    let difficulty = v
        .get("difficulty")
        .and_then(Value::as_u64)
        .map(|d| d.min(10) as u8);
    let mix_weight = v.get("mix_weight").and_then(Value::as_f64).unwrap_or(1.0);
    let test_harness = v
        .get("test_harness")
        .and_then(Value::as_str)
        .map(str::to_string);

    Ok(Some(V7CorpusRow {
        id,
        category,
        origin,
        response_mode,
        lane,
        task_family,
        source,
        prompt,
        response,
        think_tokens_est,
        construct_tags,
        rating,
        difficulty,
        mix_weight,
        test_harness,
        training_eligible: true,
    }))
}

/// Stream and normalize all eligible rows from a JSONL file on disk.
pub fn ingest_jsonl_file(path: &Path, default_origin: &str) -> anyhow::Result<Vec<V7CorpusRow>> {
    let f = std::fs::File::open(path)
        .with_context(|| format!("open corpus JSONL {}", path.display()))?;
    let reader = BufReader::new(f);
    let mut rows = Vec::new();
    for (idx, line) in reader.lines().enumerate() {
        let line = line?;
        match normalize_jsonl_row(&line, default_origin) {
            Ok(Some(r)) => rows.push(r),
            Ok(None) => {}
            Err(e) => anyhow::bail!("{}:{}: {e}", path.display(), idx + 1),
        }
    }
    Ok(rows)
}

fn strip_block_comments_preserving_strings(code: &str) -> Option<String> {
    let bytes = code.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0usize;
    while i < bytes.len() {
        let b = bytes[i];
        // Line comments: `//...` or `#...`
        if (b == b'/' && i + 1 < bytes.len() && bytes[i + 1] == b'/') || b == b'#' {
            while i < bytes.len() && bytes[i] != b'\n' {
                out.push(bytes[i]);
                i += 1;
            }
            continue;
        }
        // Block comments: `/* ... */`
        if b == b'/' && i + 1 < bytes.len() && bytes[i + 1] == b'*' {
            i += 2;
            let mut closed = false;
            while i + 1 < bytes.len() {
                if bytes[i] == b'*' && bytes[i + 1] == b'/' {
                    i += 2;
                    closed = true;
                    break;
                }
                if bytes[i] == b'\n' {
                    out.push(b'\n');
                }
                i += 1;
            }
            if !closed {
                return None;
            }
            out.push(b' ');
            continue;
        }
        // Raw string literals: `r"..."`, `r#"..."#`, etc.
        if b == b'r' {
            let mut hashes = 0usize;
            while i + 1 + hashes < bytes.len() && bytes[i + 1 + hashes] == b'#' {
                hashes += 1;
            }
            if i + 1 + hashes < bytes.len() && bytes[i + 1 + hashes] == b'"' {
                let start = i;
                i += 2 + hashes;
                let mut closed = false;
                while i < bytes.len() {
                    if bytes[i] == b'"'
                        && i + hashes < bytes.len()
                        && bytes[i + 1..=i + hashes].iter().all(|&h| h == b'#')
                    {
                        i += 1 + hashes;
                        closed = true;
                        break;
                    }
                    i += 1;
                }
                if !closed {
                    return None;
                }
                out.extend_from_slice(&bytes[start..i]);
                continue;
            }
        }
        // Quoted string literals: `"..."` or `'...'`
        if b == b'"' || b == b'\'' {
            let quote = b;
            out.push(quote);
            i += 1;
            let mut closed = false;
            while i < bytes.len() {
                let ch = bytes[i];
                out.push(ch);
                i += 1;
                if ch == b'\\' {
                    if i < bytes.len() {
                        out.push(bytes[i]);
                        i += 1;
                    } else {
                        return None;
                    }
                } else if ch == quote {
                    closed = true;
                    break;
                }
            }
            if !closed {
                return None;
            }
            continue;
        }
        out.push(b);
        i += 1;
    }
    String::from_utf8(out).ok()
}

/// Check balanced `{}` delimiters over `vox_compiler::lexer::lex`, accounting for
/// line/block comments, raw strings, single-quoted strings, and template strings.
#[must_use]
pub fn has_balanced_braces(code: &str) -> bool {
    let Some(cleaned) = strip_block_comments_preserving_strings(code) else {
        return false;
    };
    let mut depth = 0i32;
    for sp in lex(&cleaned) {
        match sp.token {
            Token::LBrace => depth += 1,
            Token::RBrace => {
                depth -= 1;
                if depth < 0 {
                    return false;
                }
            }
            Token::Unknown('"' | '\'') => return false,
            _ => {}
        }
    }
    depth == 0
}

/// Tail-truncation guard: verifies `<think>` rows close `</think>`, code blocks have balanced `{}`,
/// and total estimated ChatML tokens fit within `max_total_tokens` (`1850` for `seq_len = 2048`).
pub fn check_tail_truncation(row: &V7CorpusRow, max_total_tokens: usize) -> Result<(), String> {
    if row.response_mode == "reasoning_trace"
        || row.response.contains("<think>")
        || row.response.contains("</think>")
    {
        let Some(open) = row.response.find("<think>") else {
            return Err(format!("row `{}` missing opening <think> tag", row.id));
        };
        let Some(close) = row.response.rfind("</think>") else {
            return Err(format!(
                "row `{}` truncated before closing </think> tag",
                row.id
            ));
        };
        if close <= open + "<think>".len() {
            return Err(format!("row `{}` has empty <think> block", row.id));
        }
        let post = row.response[close + "</think>".len()..].trim();
        if post.is_empty() {
            return Err(format!(
                "row `{}` has empty completion after </think>",
                row.id
            ));
        }
    }

    let post_think = row
        .response
        .rfind("</think>")
        .map_or(row.response.as_str(), |i| {
            &row.response[i + "</think>".len()..]
        });
    let blocks = extract_fenced_vox_blocks(post_think);
    if !blocks.is_empty() {
        for b in &blocks {
            if !has_balanced_braces(b) {
                return Err(format!(
                    "row `{}` has unbalanced `{{}}` in fenced code",
                    row.id
                ));
            }
        }
    } else if row.response_mode == "code_only"
        && row.lane == "vox_codegen"
        && !has_balanced_braces(post_think)
    {
        return Err(format!(
            "row `{}` has unbalanced `{{}}` in code response",
            row.id
        ));
    }

    let est = row.total_tokens_est();
    if est > max_total_tokens {
        return Err(format!(
            "row `{}` estimated tokens {est} exceeds budget {max_total_tokens}",
            row.id
        ));
    }
    Ok(())
}

/// Floor configuration for the 14 Vox constructs + `construct_richness_mean` (`>= 0.150`).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ConstructFloorPolicy {
    pub floors: BTreeMap<String, usize>,
    pub min_construct_richness_mean: f64,
}

impl Default for ConstructFloorPolicy {
    fn default() -> Self {
        let floors = BTreeMap::from([
            ("fn".to_string(), 1200),
            ("adt_match".to_string(), 320),
            ("state_machine".to_string(), 180),
            ("action".to_string(), 50),
            ("query".to_string(), 50),
            ("mutation".to_string(), 50),
            ("workflow".to_string(), 50),
            ("actor".to_string(), 30),
            ("mcp_tool".to_string(), 35),
            ("component".to_string(), 55),
            ("page".to_string(), 40),
            ("table".to_string(), 25),
            ("test".to_string(), 65),
            ("error_correction".to_string(), 180),
        ]);
        Self {
            floors,
            min_construct_richness_mean: 0.150,
        }
    }
}

impl ConstructFloorPolicy {
    /// Evaluate all 14 construct floors and `construct_richness_mean` against `rows`.
    #[must_use]
    pub fn evaluate(&self, rows: &[V7CorpusRow]) -> ConstructFloorReport {
        check_construct_floors(rows, self)
    }
}

/// Audit report from [`check_construct_floors`].
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ConstructFloorReport {
    pub passed: bool,
    pub construct_counts: BTreeMap<String, usize>,
    pub construct_richness_mean: f64,
    pub deficits: BTreeMap<String, usize>,
    pub violations: Vec<String>,
}

/// Evaluate all 14 construct floors and `construct_richness_mean` (`>= 0.150`) across `rows`.
#[must_use]
pub fn check_construct_floors(
    rows: &[V7CorpusRow],
    policy: &ConstructFloorPolicy,
) -> ConstructFloorReport {
    let mut counts: BTreeMap<String, usize> = CANONICAL_14_CONSTRUCTS
        .iter()
        .map(|&k| (k.to_string(), 0usize))
        .collect();
    let mut rich_sum = 0.0_f64;
    let mut rich_n = 0usize;

    for row in rows {
        // Per `FEATURES.md` §4.3: a single multi-construct file may satisfy up to 3 construct counters.
        // Prioritize specific surface/modeling constructs ahead of ubiquitous `fn` so multi-construct
        // modules credit `workflow`, `test`, `table`, `page`, and `state_machine` before `fn`.
        let mut ordered_tags: Vec<&String> = row.construct_tags.iter().collect();
        ordered_tags.sort_by_key(|t| (t.as_str() == "fn", t.as_str()));
        for tag in ordered_tags.into_iter().take(3) {
            *counts.entry(tag.clone()).or_insert(0) += 1;
        }
        let code_tags = row
            .construct_tags
            .iter()
            .filter(|t| t.as_str() != "error_correction")
            .count();
        if code_tags > 0 {
            let ast_score =
                vox_compiler::ast_eval(&strip_single_fence(&row.response)).coverage_score();
            let tag_score = (code_tags as f64 / 8.0).min(1.0);
            rich_sum += ast_score.max(tag_score);
            rich_n += 1;
        }
    }

    let construct_richness_mean = if rich_n > 0 {
        rich_sum / rich_n as f64
    } else {
        0.0
    };
    let mut deficits = BTreeMap::new();
    let mut violations = Vec::new();
    for (construct, &min_req) in &policy.floors {
        let actual = counts.get(construct).copied().unwrap_or(0);
        if actual < min_req {
            deficits.insert(construct.clone(), min_req - actual);
            violations.push(format!(
                "construct `{construct}` count {actual} < floor {min_req}"
            ));
        }
    }
    if construct_richness_mean < policy.min_construct_richness_mean {
        violations.push(format!(
            "construct_richness_mean {construct_richness_mean:.4} < {:.4}",
            policy.min_construct_richness_mean
        ));
    }

    ConstructFloorReport {
        passed: violations.is_empty(),
        construct_counts: counts,
        construct_richness_mean,
        deficits,
        violations,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalizes_all_three_jsonl_schemas_and_enforces_tail_guard() {
        let l1 = r#"{"prompt":"Write add","response":"fn add(a: int, b: int) to int {\n    return a + b\n}","category":"function"}"#;
        let l2 = r#"{"instruction":"Fix query","output":"query q() to int {\n    return 1\n}","category":"error_correction"}"#;
        let l3 = r#"{"messages":[{"role":"user","content":"Trace code"},{"role":"assistant","content":"<think>\nStep 1: a = 3\n</think>\n\n3"}]}"#;

        let r1 = normalize_jsonl_row(l1, "human").unwrap().unwrap();
        let r2 = normalize_jsonl_row(l2, "synthetic").unwrap().unwrap();
        let r3 = normalize_jsonl_row(l3, "synthetic").unwrap().unwrap();

        assert_eq!(r1.response_mode, "code_only");
        assert!(r1.construct_tags.contains(&"fn".to_string()));
        assert!(r2.construct_tags.contains(&"error_correction".to_string()));
        assert!(r2.construct_tags.contains(&"query".to_string()));
        assert_eq!(r3.response_mode, "reasoning_trace");
        assert!(r3.think_tokens_est > 0);
        assert!(check_tail_truncation(&r1, 1850).is_ok());
        assert!(check_tail_truncation(&r3, 1850).is_ok());

        let mut broken_think = r3.clone();
        broken_think.response = "<think>\nUnclosed reasoning chain...".to_string();
        assert!(check_tail_truncation(&broken_think, 1850).is_err());

        let mut broken_brace = r1.clone();
        broken_brace.response = "fn add(a: int, b: int) to int {\n    return a + b".to_string();
        assert!(check_tail_truncation(&broken_brace, 1850).is_err());

        assert!(has_balanced_braces(
            "/* unmatched { inside block comment */\nfn f(x: str) to str {\n    let a: str = r#\"raw { bracket [\"#\n    let b: str = '{'\n    let c: str = \"hello {x}\"\n    return a + b + c\n}"
        ));
        assert!(!has_balanced_braces(
            "fn f() to int { /* unclosed comment }"
        ));
        assert!(!has_balanced_braces("fn f() to int { return 0 }}"));
    }

    #[test]
    fn construct_floor_checker_verifies_14_constructs_and_richness() {
        let multi = normalize_jsonl_row(
            r#"{"prompt":"Module","response":"type Status = | Ready | Busy\n\nfn check(s: Status) to bool {\n    return match s { Ready => true, Busy => false }\n}\n\n@test\nfn t() {\n    assert(check(Ready))\n}"}"#,
            "human",
        )
        .unwrap()
        .unwrap();
        let mut custom = ConstructFloorPolicy {
            floors: CANONICAL_14_CONSTRUCTS
                .iter()
                .map(|&k| (k.to_string(), 0usize))
                .collect(),
            min_construct_richness_mean: 0.150,
        };
        custom.floors.insert("fn".to_string(), 1);
        custom.floors.insert("adt_match".to_string(), 1);
        custom.floors.insert("test".to_string(), 1);
        let rep = check_construct_floors(&[multi], &custom);
        assert!(rep.passed, "expected pass, got {:?}", rep.violations);
        assert!(rep.construct_richness_mean >= 0.30);
    }
}
