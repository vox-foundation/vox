//! Per-spoke behavioral and functional evaluation runners (`338-07`, `338-08`, `571-04`).
//!
//! Produces [`vox_eval::suite_report::SuiteReport`] artifacts (with additive `timing` telemetry)
//! consumed by `vox mens eval-gate`.

use anyhow::{Context, Result, bail};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

/// Strict JSON-Schema argument validator for agent episodes (`D-08`).
pub fn schema_validator(args: &Value, schema: &Value) -> std::result::Result<(), String> {
    vox_eval::episode::toy_validate_schema(args, schema)
}

/// Canonical spoke evaluation suite selected by `vox mens eval-spoke`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SpokeEvalSuite {
    AgentEpisodes,
    RustBench,
    Salvage,
    SkillDispatch,
    PatchEdit,
    InjectionResist,
    Condense,
    VoxNative,
    HarnessCombined,
    VuvV2Bench,
    VoxArchRustBench,
    PolyglotUiInteropBench,
}

impl SpokeEvalSuite {
    /// Parse a `--spoke` / `--suite` CLI identifier into a canonical suite.
    pub fn parse(raw: &str) -> Result<Self> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "agent_episodes"
            | "agent-episodes"
            | "agents"
            | "harness"
            | "tool-selection"
            | "tool_selection"
            | "argument-generation"
            | "argument_generation" => Ok(Self::AgentEpisodes),
            "rust_bench" | "rust-bench" | "rust" => Ok(Self::RustBench),
            "salvage" | "salvage_cases" | "salvage-cases" => Ok(Self::Salvage),
            "skill_dispatch" | "skill-dispatch" | "harness_skill_dispatch" => {
                Ok(Self::SkillDispatch)
            }
            "patch_edit" | "patch-edit" | "harness_patch_edit" => Ok(Self::PatchEdit),
            "injection_resist" | "injection-resist" | "harness_injection_resist" => {
                Ok(Self::InjectionResist)
            }
            "condense" | "condense_followup" | "condense-followup" | "harness_condense" => {
                Ok(Self::Condense)
            }
            "vox_native" | "vox-native" | "harness_vox_native" | "harness-vox-native" => {
                Ok(Self::VoxNative)
            }
            "harness_combined"
            | "harness-combined"
            | "harness_v98_and_cv_repair"
            | "harness-v98-and-cv-repair" => Ok(Self::HarnessCombined),
            "vuv_v2_bench" | "vuv-v2-bench" | "vox_lang" | "vox-lang" => Ok(Self::VuvV2Bench),
            "vox_arch_rust_bench" | "vox-arch-rust-bench" | "vox_arch" | "vox-arch" => {
                Ok(Self::VoxArchRustBench)
            }
            "polyglot_ui_interop_bench"
            | "polyglot-ui-interop-bench"
            | "ui_interop"
            | "ui-interop" => Ok(Self::PolyglotUiInteropBench),
            other => bail!(
                "unknown eval-spoke suite '{other}' (expected one of: agent_episodes, rust_bench, salvage, skill_dispatch, patch_edit, injection_resist, condense, vox_native, harness_combined, harness_v98_and_cv_repair, vuv_v2_bench, vox_arch_rust_bench, polyglot_ui_interop_bench, rust, harness, tool-selection, argument-generation)"
            ),
        }
    }

    #[must_use]
    pub const fn canonical_name(self) -> &'static str {
        match self {
            Self::AgentEpisodes => "agent_episodes",
            Self::RustBench => "rust_bench",
            Self::Salvage => "salvage",
            Self::SkillDispatch => "skill_dispatch",
            Self::PatchEdit => "patch_edit",
            Self::InjectionResist => "injection_resist",
            Self::Condense => "condense",
            Self::VoxNative => "vox_native",
            Self::HarnessCombined => "harness_combined",
            Self::VuvV2Bench => "vuv_v2_bench",
            Self::VoxArchRustBench => "vox_arch_rust_bench",
            Self::PolyglotUiInteropBench => "polyglot_ui_interop_bench",
        }
    }

    #[must_use]
    pub fn default_report_filename(self) -> String {
        format!("suite_report.{}.json", self.canonical_name())
    }
}

/// CLI options for `vox mens eval-spoke`.
#[derive(Debug, Clone)]
#[cfg_attr(not(feature = "gpu"), allow(dead_code))]
pub struct EvalSpokeArgs {
    pub spoke: String,
    pub base_model: Option<String>,
    pub adapter: Option<PathBuf>,
    pub no_prefix_cache: bool,
    pub resume: bool,
    pub out: Option<PathBuf>,
    pub max_tokens: usize,
    pub limit: Option<usize>,
    pub seed: u64,
    pub endpoint: Option<String>,
    pub endpoint_model: Option<String>,
}

/// Offline salvage test case loaded from `mens/data/agent_episodes/salvage-cases.v1.jsonl`.
#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct SalvageCase {
    pub id: String,
    pub raw: String,
    pub expect: Option<vox_eval::episode::ToolCall>,
}

/// Format multi-turn episode messages as Qwen/ChatML, wrapping `role == "tool"` turns in
/// `<|im_start|>user\n<tool_response>\n...\n</tool_response><|im_end|>\n`.
#[cfg(any(feature = "gpu", test))]
#[must_use]
pub fn format_episode_chatml(messages: &[vox_eval::episode::ChatMessage]) -> String {
    let mut out = String::new();
    for msg in messages {
        if msg.role == "tool" {
            out.push_str("<|im_start|>user\n<tool_response>\n");
            out.push_str(&msg.content);
            out.push_str("\n</tool_response><|im_end|>\n");
        } else {
            out.push_str("<|im_start|>");
            out.push_str(&msg.role);
            out.push('\n');
            out.push_str(&msg.content);
            out.push_str("<|im_end|>\n");
        }
    }
    out.push_str("<|im_start|>assistant\n");
    out
}

/// Format a `rust_bench` problem as a Qwen/ChatML prompt requesting a single `std`-only Rust 2024 solution.
#[must_use]
pub fn format_rust_bench_chatml(item: &vox_corpus::corpus::rust_bench::RustBenchItem) -> String {
    format!(
        "<|im_start|>system\nYou are an expert Rust 2024 engineer. Write a clean, self-contained, std-only Rust implementation matching the exact required signature. Output only the Rust code inside a ```rust fenced block.<|im_end|>\n\
         <|im_start|>user\n{}\n\nRequired signature:\n```rust\n{}\n```<|im_end|>\n\
         <|im_start|>assistant\n",
        item.prompt.trim(),
        item.signature.trim(),
    )
}

/// Build the JSON inference payload sent to `MlBackend::run_inference`.
#[must_use]
pub fn build_infer_request(
    prompt: &str,
    max_tokens: usize,
    seed: u64,
    no_prefix_cache: bool,
) -> String {
    let mut obj = serde_json::Map::new();
    obj.insert("prompt".to_string(), json!(prompt));
    obj.insert("max_tokens".to_string(), json!(max_tokens));
    obj.insert("temperature".to_string(), json!(0.0));
    obj.insert("seed".to_string(), json!(seed));
    if no_prefix_cache {
        obj.insert("prefix_cache".to_string(), json!(false));
    }
    Value::Object(obj).to_string()
}

/// Extract the generated text from a raw `MlBackend::run_inference` JSON response (falling back to raw text).
#[must_use]
pub fn extract_generated_text(resp: &str) -> String {
    serde_json::from_str::<Value>(resp)
        .ok()
        .and_then(|v| {
            v.get("generated_text")
                .or_else(|| v.get("text"))
                .and_then(Value::as_str)
                .map(str::to_string)
        })
        .unwrap_or_else(|| resp.to_string())
}

/// Run the offline `salvage` suite (`mens/data/agent_episodes/salvage-cases.v1.jsonl` against
/// `tool-catalog.v1.json`) and return a [`vox_eval::suite_report::SuiteReport`].
pub fn run_salvage_suite(
    catalog_path: &Path,
    salvage_path: &Path,
    limit: Option<usize>,
) -> Result<vox_eval::suite_report::SuiteReport> {
    let cat_raw = std::fs::read_to_string(catalog_path)
        .with_context(|| format!("reading catalog {}", catalog_path.display()))?;
    let cat_val: Value = serde_json::from_str(&cat_raw)
        .with_context(|| format!("parsing catalog {}", catalog_path.display()))?;
    let catalog = vox_eval::episode::load_catalog(&cat_val)
        .map_err(|e| anyhow::anyhow!("loading catalog: {e}"))?;

    let raw = std::fs::read_to_string(salvage_path)
        .with_context(|| format!("reading salvage cases {}", salvage_path.display()))?;
    let mut cases = Vec::new();
    for (idx, line) in raw.lines().enumerate() {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        let case: SalvageCase = serde_json::from_str(trimmed).with_context(|| {
            format!(
                "parsing salvage case line {} in {}",
                idx + 1,
                salvage_path.display()
            )
        })?;
        cases.push(case);
    }
    if let Some(n) = limit {
        cases.truncate(n);
    }

    let mut items = Vec::with_capacity(cases.len());
    for case in &cases {
        let got = vox_eval::episode::parse_tool_call_with_catalog(&case.raw, &catalog);
        let passed = got == case.expect;
        let reason = if passed {
            String::new()
        } else {
            format!("expected {:?}, got {:?}", case.expect, got)
        };
        items.push(vox_eval::suite_report::SuiteItem {
            id: case.id.clone(),
            group: "salvage".to_string(),
            passed,
            reason,
        });
    }

    let mut inputs = BTreeMap::new();
    inputs.insert("catalog".to_string(), catalog_path.display().to_string());
    inputs.insert(
        "salvage_cases".to_string(),
        salvage_path.display().to_string(),
    );

    Ok(vox_eval::suite_report::SuiteReport::from_episode_scores(
        "salvage",
        "parse_tool_call_with_catalog",
        items,
        json!({ "offline": true }),
        inputs,
    ))
}

/// Aggregate the 6 sub-suite reports (`condense`, `patch_edit`, `injection_resist`,
/// `skill_dispatch`, `agent_episodes`, `vox_native`) in `source_dir` into a unified `harness_combined` report.
pub fn aggregate_harness_combined_reports(
    source_dir: &Path,
    subject: &str,
) -> Result<vox_eval::suite_report::SuiteReport> {
    const SUB_SUITES: [&str; 6] = [
        "condense",
        "patch_edit",
        "injection_resist",
        "skill_dispatch",
        "agent_episodes",
        "vox_native",
    ];
    let mut combined_items = Vec::new();
    let mut inputs = BTreeMap::new();
    for suite_name in SUB_SUITES {
        let filename = format!("suite_report.{suite_name}.json");
        let path = source_dir.join(&filename);
        if !path.is_file() {
            bail!(
                "missing sub-suite report '{}' required for harness_combined",
                path.display()
            );
        }
        let raw = std::fs::read_to_string(&path)
            .with_context(|| format!("reading sub-suite report {}", path.display()))?;
        let sub: vox_eval::suite_report::SuiteReport = serde_json::from_str(&raw)
            .with_context(|| format!("parsing sub-suite report {}", path.display()))?;
        inputs.insert(suite_name.to_string(), path.display().to_string());
        for item in sub.items {
            combined_items.push(vox_eval::suite_report::SuiteItem {
                id: format!("{suite_name}::{}", item.id),
                group: suite_name.to_string(),
                passed: item.passed,
                reason: item.reason,
            });
        }
    }
    Ok(vox_eval::suite_report::SuiteReport::from_episode_scores(
        "harness_combined",
        subject,
        combined_items,
        json!({ "offline_aggregate": true }),
        inputs,
    ))
}

/// Evaluate `agent_episodes` against a single live inference callback `infer(prompt_json) -> resp_json`.
#[cfg(any(feature = "gpu", test))]
pub fn run_agent_episodes_with_infer(
    catalog_path: &Path,
    episodes_path: &Path,
    subject: &str,
    max_tokens: usize,
    seed: u64,
    no_prefix_cache: bool,
    limit: Option<usize>,
    infer: &mut dyn FnMut(&str) -> Result<String>,
) -> Result<vox_eval::suite_report::SuiteReport> {
    let cat_raw = std::fs::read_to_string(catalog_path)
        .with_context(|| format!("reading catalog {}", catalog_path.display()))?;
    let cat_val: Value = serde_json::from_str(&cat_raw)
        .with_context(|| format!("parsing catalog {}", catalog_path.display()))?;
    let catalog = vox_eval::episode::load_catalog(&cat_val)
        .map_err(|e| anyhow::anyhow!("loading catalog: {e}"))?;

    let ep_raw = std::fs::read_to_string(episodes_path)
        .with_context(|| format!("reading episodes {}", episodes_path.display()))?;
    let mut episodes = vox_eval::episode::load_episodes(&ep_raw, &catalog)
        .map_err(|e| anyhow::anyhow!("loading episodes: {e}"))?;
    if let Some(n) = limit {
        episodes.truncate(n);
    }

    let mut items = Vec::with_capacity(episodes.len());
    for ep in &episodes {
        let mut policy = |msgs: &[vox_eval::episode::ChatMessage],
                          _tools: &[vox_eval::episode::ToolDef]|
         -> std::result::Result<String, String> {
            let prompt = format_episode_chatml(msgs);
            let req = build_infer_request(&prompt, max_tokens, seed, no_prefix_cache);
            let resp = infer(&req).map_err(|e| format!("{e:#}"))?;
            Ok(extract_generated_text(&resp))
        };
        let outcome =
            vox_eval::episode::run_episode(ep, &catalog, &mut policy, &schema_validator, seed);
        let score = vox_eval::episode::score_episode(ep, &outcome);
        items.push(vox_eval::suite_report::SuiteItem {
            id: ep.id.clone(),
            group: ep.behavior.as_str().to_string(),
            passed: score.passed,
            reason: score.reason,
        });
    }

    let mut inputs = BTreeMap::new();
    inputs.insert("catalog".to_string(), catalog_path.display().to_string());
    inputs.insert("episodes".to_string(), episodes_path.display().to_string());

    Ok(vox_eval::suite_report::SuiteReport::from_episode_scores(
        "agent_episodes",
        subject,
        items,
        json!({
            "max_tokens": max_tokens,
            "temperature": 0.0,
            "seed": seed,
            "prefix_cache": !no_prefix_cache,
        }),
        inputs,
    ))
}

/// Evaluate `rust_bench` against a single live inference callback `infer(prompt_json) -> resp_json`.
#[cfg_attr(not(feature = "gpu"), allow(dead_code))]
pub fn run_rust_bench_with_infer(
    items_path: &Path,
    subject: &str,
    max_tokens: usize,
    seed: u64,
    no_prefix_cache: bool,
    limit: Option<usize>,
    opts: &vox_corpus::corpus::rust_bench::RunOpts,
    infer: &mut dyn FnMut(&str) -> Result<String>,
) -> Result<vox_eval::suite_report::SuiteReport> {
    let mut bench_items = vox_corpus::corpus::rust_bench::load_items(items_path)?;
    if let Some(n) = limit {
        bench_items.truncate(n);
    }

    let mut suite_items = Vec::with_capacity(bench_items.len());
    for item in &bench_items {
        let prompt = format_rust_bench_chatml(item);
        let req = build_infer_request(&prompt, max_tokens, seed, no_prefix_cache);
        let resp = infer(&req)?;
        let raw = extract_generated_text(&resp);
        let code = vox_corpus::corpus::rust_bench::extract_candidate_code(&raw);
        let outcome = vox_corpus::corpus::rust_bench::run_item(item, &code, opts)?;
        let passed = outcome.is_pass();
        let reason = match outcome {
            vox_corpus::corpus::rust_bench::RustOutcome::Passed => String::new(),
            vox_corpus::corpus::rust_bench::RustOutcome::CompileFailed(msg) => {
                format!("compile_failed: {msg}")
            }
            vox_corpus::corpus::rust_bench::RustOutcome::TestsFailed(msg) => {
                format!("tests_failed: {msg}")
            }
            vox_corpus::corpus::rust_bench::RustOutcome::Refused(msg) => {
                format!("refused: {msg}")
            }
            vox_corpus::corpus::rust_bench::RustOutcome::TimedOut => "timed_out".to_string(),
        };
        suite_items.push(vox_eval::suite_report::SuiteItem {
            id: item.id.clone(),
            group: "rust_bench".to_string(),
            passed,
            reason,
        });
    }

    let mut inputs = BTreeMap::new();
    inputs.insert("items".to_string(), items_path.display().to_string());

    Ok(vox_eval::suite_report::SuiteReport::from_episode_scores(
        "rust_bench",
        subject,
        suite_items,
        json!({
            "max_tokens": max_tokens,
            "temperature": 0.0,
            "seed": seed,
            "prefix_cache": !no_prefix_cache,
        }),
        inputs,
    ))
}

#[cfg_attr(not(feature = "gpu"), allow(dead_code))]
fn extract_generic_fenced_code(raw: &str) -> String {
    let after_think = if let Some(idx) = raw.rfind("</think>") {
        &raw[idx + "</think>".len()..]
    } else if raw.contains("<think>") {
        return String::new();
    } else {
        raw
    };
    let mut in_fence = false;
    let mut lines = Vec::new();
    for line in after_think.lines() {
        let trimmed = line.trim();
        if !in_fence {
            if trimmed.starts_with("```") {
                in_fence = true;
                lines.clear();
            }
        } else if trimmed.starts_with("```") {
            return lines.join("\n").trim().to_string();
        } else {
            lines.push(line);
        }
    }
    if in_fence && !lines.is_empty() {
        lines.join("\n").trim().to_string()
    } else {
        after_think.trim().to_string()
    }
}

/// What a `vuv_v2_bench` question names that `code` lacks: its backticked and
/// single-quoted terms, plus `view:` in a component. Only terms the reference itself
/// contains are required, so a name the question asks to remove is never demanded.
// ponytail: text containment, not an AST check; prose-only asks go unchecked.
#[cfg_attr(not(feature = "gpu"), allow(dead_code))]
fn vuv_missing_requirements(prompt: &str, reference: &str, code: &str) -> Vec<String> {
    fn is_word(c: char) -> bool {
        c.is_alphanumeric() || c == '_'
    }
    fn has_term(text: &str, term: &str) -> bool {
        text.match_indices(term).any(|(i, _)| {
            let before = text[..i].chars().next_back();
            let after = text[i + term.len()..].chars().next();
            !(term.starts_with(is_word) && before.is_some_and(is_word))
                && !(term.ends_with(is_word) && after.is_some_and(is_word))
        })
    }
    /// `code` minus `//` comments, so echoing the question back satisfies nothing.
    fn without_comments(code: &str) -> String {
        code.lines()
            .map(|line| {
                let cut = line
                    .match_indices("//")
                    // An odd number of quotes before it means it is inside a string.
                    .find(|(i, _)| line[..*i].matches('"').count() % 2 == 0)
                    .map_or(line.len(), |(i, _)| i);
                &line[..cut]
            })
            .collect::<Vec<_>>()
            .join("\n")
    }
    let code = without_comments(code);
    let code = code.as_str();
    let backticked = prompt.split('`').skip(1).step_by(2).map(|span| {
        let span = span.trim_matches(['<', '>']);
        // `query list_x(..)` -> `list_x`, `popover(z="..")` -> `popover`.
        match span.split_once('(') {
            Some((head, _)) => head.split_whitespace().next_back().unwrap_or(head),
            None => span,
        }
    });
    // An odd piece between single quotes is a quoted value, unless it is prose
    // between two apostrophes, which the reference will not contain.
    let quoted = prompt.split('\'').skip(1).step_by(2);

    // A component without `view:` compiles but shows nothing.
    let view = has_term(code, "component").then_some("view:");

    let mut missing: Vec<String> = Vec::new();
    for term in backticked.chain(quoted).chain(view) {
        if !term.is_empty()
            && has_term(reference, term)
            && !has_term(code, term)
            && !missing.iter().any(|m| m == term)
        {
            missing.push(term.to_string());
        }
    }
    missing
}

/// Evaluate `vuv_v2_bench`: the answer must pass `verify_vox_admission` and
/// contain what its question names.
#[cfg_attr(not(feature = "gpu"), allow(dead_code))]
pub fn run_vuv_v2_bench_with_infer(
    items_path: &Path,
    subject: &str,
    max_tokens: usize,
    seed: u64,
    no_prefix_cache: bool,
    limit: Option<usize>,
    infer: &mut dyn FnMut(&str) -> Result<String>,
) -> Result<vox_eval::suite_report::SuiteReport> {
    let raw = vox_bounded_fs::read_utf8_path_capped(items_path)
        .with_context(|| format!("reading {}", items_path.display()))?;
    let mut bench_items = Vec::new();
    for (idx, line) in raw.lines().enumerate() {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        let item: vox_corpus::corpus::v11_heldout_suites::VuvV2BenchItem =
            serde_json::from_str(trimmed).with_context(|| {
                format!(
                    "parsing vuv_v2_bench line {} in {}",
                    idx + 1,
                    items_path.display()
                )
            })?;
        if item.training_eligible {
            bail!(
                "held-out vuv_v2_bench item '{}' has training_eligible=true",
                item.id
            );
        }
        bench_items.push(item);
    }
    if let Some(n) = limit {
        bench_items.truncate(n);
    }

    // The bare question plus the training system prompt: the engine adds the same chat
    // wrapping training used for the loaded model.
    let system = vox_corpus::training::generate_training_system_prompt();
    let mut suite_items = Vec::with_capacity(bench_items.len());
    for item in &bench_items {
        let mut req: Value = serde_json::from_str(&build_infer_request(
            item.prompt.trim(),
            max_tokens,
            seed,
            no_prefix_cache,
        ))?;
        req["system"] = json!(system);
        let resp = infer(&req.to_string())?;
        let code = extract_generic_fenced_code(&extract_generated_text(&resp));
        let receipt = vox_corpus::corpus::corpus_readiness::verify_vox_admission(&code);
        let missing = vuv_missing_requirements(&item.prompt, &item.reference, &code);
        let reason = if !receipt.passed {
            format!("{}: {}", receipt.stage, receipt.diagnostics.join("; "))
        } else if !missing.is_empty() {
            format!("missing: {}", missing.join(", "))
        } else {
            String::new()
        };
        suite_items.push(vox_eval::suite_report::SuiteItem {
            id: item.id.clone(),
            group: item.family.clone(),
            passed: reason.is_empty(),
            reason,
        });
    }

    let mut inputs = BTreeMap::new();
    inputs.insert("items".to_string(), items_path.display().to_string());
    // Reports scored before this rule are compile-only and not comparable.
    inputs.insert("scorer".to_string(), "compile+named-terms".to_string());
    inputs.insert("prompt".to_string(), "training-chatml".to_string());
    Ok(vox_eval::suite_report::SuiteReport::from_episode_scores(
        "vuv_v2_bench",
        subject,
        suite_items,
        json!({
            "max_tokens": max_tokens,
            "temperature": 0.0,
            "seed": seed,
            "prefix_cache": !no_prefix_cache,
        }),
        inputs,
    ))
}

/// Evaluate `polyglot_ui_interop_bench` against a live inference callback.
#[cfg_attr(not(feature = "gpu"), allow(dead_code))]
pub fn run_polyglot_ui_interop_bench_with_infer(
    items_path: &Path,
    subject: &str,
    max_tokens: usize,
    seed: u64,
    no_prefix_cache: bool,
    limit: Option<usize>,
    infer: &mut dyn FnMut(&str) -> Result<String>,
) -> Result<vox_eval::suite_report::SuiteReport> {
    let raw = vox_bounded_fs::read_utf8_path_capped(items_path)
        .with_context(|| format!("reading {}", items_path.display()))?;
    let mut bench_items = Vec::new();
    for (idx, line) in raw.lines().enumerate() {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        let item: vox_corpus::corpus::v11_heldout_suites::PolyglotInteropBenchItem =
            serde_json::from_str(trimmed).with_context(|| {
                format!(
                    "parsing polyglot_ui_interop_bench line {} in {}",
                    idx + 1,
                    items_path.display()
                )
            })?;
        if item.training_eligible {
            bail!(
                "held-out polyglot_ui_interop_bench item '{}' has training_eligible=true",
                item.id
            );
        }
        bench_items.push(item);
    }
    if let Some(n) = limit {
        bench_items.truncate(n);
    }

    let mut suite_items = Vec::with_capacity(bench_items.len());
    for item in &bench_items {
        let user_body = if item.source_content.trim().is_empty() {
            item.prompt.trim().to_string()
        } else {
            format!(
                "{}\n\nSource:\n```\n{}\n```",
                item.prompt.trim(),
                item.source_content.trim()
            )
        };
        let prompt = format!(
            "<|im_start|>system\nYou are an expert Svelte 5, Tauri 2, Tailwind v4, ESM `.mjs`, and Vox VUV v2 engineer. Output only the requested code.<|im_end|>\n\
             <|im_start|>user\n{user_body}<|im_end|>\n\
             <|im_start|>assistant\n"
        );
        let req = build_infer_request(&prompt, max_tokens, seed, no_prefix_cache);
        let resp = infer(&req)?;
        let code = extract_generic_fenced_code(&extract_generated_text(&resp));
        let mut failures = Vec::new();
        for req_pat in &item.required_patterns {
            if !code.contains(req_pat) {
                failures.push(format!("missing required `{req_pat}`"));
            }
        }
        for forb_pat in &item.forbidden_patterns {
            if code.contains(forb_pat) {
                failures.push(format!("contains forbidden `{forb_pat}`"));
            }
        }
        if item.family == "ui_to_vox_lift" {
            let receipt = vox_corpus::corpus::corpus_readiness::verify_vox_admission(&code);
            if !receipt.passed {
                failures.push(format!(
                    "vox_admission({}): {}",
                    receipt.stage,
                    receipt.diagnostics.join("; ")
                ));
            }
        }
        let passed = failures.is_empty();
        suite_items.push(vox_eval::suite_report::SuiteItem {
            id: item.id.clone(),
            group: item.family.clone(),
            passed,
            reason: failures.join("; "),
        });
    }

    let mut inputs = BTreeMap::new();
    inputs.insert("items".to_string(), items_path.display().to_string());
    Ok(vox_eval::suite_report::SuiteReport::from_episode_scores(
        "polyglot_ui_interop_bench",
        subject,
        suite_items,
        json!({
            "max_tokens": max_tokens,
            "temperature": 0.0,
            "seed": seed,
            "prefix_cache": !no_prefix_cache,
        }),
        inputs,
    ))
}

/// Write a `SuiteReport` with an optional additive `timing` object to `out_path`.
pub fn write_suite_report_with_timing(
    out_path: &Path,
    report: &vox_eval::suite_report::SuiteReport,
    timing: Option<Value>,
) -> Result<()> {
    if let Some(parent) = out_path.parent().filter(|p| !p.as_os_str().is_empty()) {
        std::fs::create_dir_all(parent)
            .with_context(|| format!("creating {}", parent.display()))?;
    }
    let mut val = serde_json::to_value(report)?;
    if let (Some(obj), Some(t)) = (val.as_object_mut(), timing) {
        obj.insert("timing".to_string(), t);
    }
    std::fs::write(out_path, serde_json::to_string_pretty(&val)?)
        .with_context(|| format!("writing {}", out_path.display()))?;
    Ok(())
}

/// Resolve workspace-relative dataset path (workspace root or cwd).
fn resolve_dataset_path(rel: &str) -> Result<PathBuf> {
    if let Some(root) = vox_corpus::training::contract::find_workspace_root() {
        let p = root.join(rel);
        if p.is_file() {
            return Ok(p);
        }
    }
    let p = PathBuf::from(rel);
    if p.is_file() {
        return Ok(p);
    }
    bail!("required spoke evaluation dataset not found: {rel}");
}

#[cfg(feature = "gpu")]
fn resolve_model_dir_and_subject(args: &EvalSpokeArgs) -> Result<(PathBuf, String)> {
    if let Some(ref adapter) = args.adapter {
        let dir = if adapter.is_file() {
            adapter.parent().unwrap_or(adapter).to_path_buf()
        } else {
            adapter.clone()
        };
        if !dir.is_dir() {
            bail!("adapter directory does not exist: {}", dir.display());
        }
        return Ok((dir.clone(), dir.display().to_string()));
    }
    if let Some(ref base) = args.base_model {
        let candidate = PathBuf::from(base);
        if candidate.is_dir() {
            return Ok((candidate, base.clone()));
        }
        let files = vox_populi::mens::hub::download_model_blocking(base)
            .with_context(|| format!("resolving base model '{base}'"))?;
        return Ok((files.cache_dir, base.clone()));
    }
    bail!("either --adapter <path> or --base-model <id> is required for live spoke evaluation")
}

/// Execute `vox mens eval-spoke` from CLI arguments.
pub fn run_eval_spoke_cli(args: EvalSpokeArgs) -> Result<()> {
    use owo_colors::OwoColorize;

    let suite = SpokeEvalSuite::parse(&args.spoke)?;
    let default_out = match &args.adapter {
        Some(adapter) => {
            let dir = if adapter.is_file() {
                adapter.parent().unwrap_or(adapter)
            } else {
                adapter.as_path()
            };
            dir.join(suite.default_report_filename())
        }
        None => PathBuf::from("mens/runs/eval_spoke").join(suite.default_report_filename()),
    };
    let out_path = args.out.clone().unwrap_or(default_out);

    if suite == SpokeEvalSuite::Salvage {
        let catalog_path = resolve_dataset_path("mens/data/agent_episodes/tool-catalog.v1.json")?;
        let salvage_path = resolve_dataset_path("mens/data/agent_episodes/salvage-cases.v1.jsonl")?;
        let t0 = std::time::Instant::now();
        let report = run_salvage_suite(&catalog_path, &salvage_path, args.limit)?;
        let wall_ms = t0.elapsed().as_millis() as u64;
        let timing = json!({
            "model_load_ms": Value::Null,
            "total_wall_ms": wall_ms,
            "cached_items": 0,
            "generated_items": 0,
            "p50_total_ms": Value::Null,
            "prefix_tokens_reused": Value::Null,
        });
        write_suite_report_with_timing(&out_path, &report, Some(timing))?;
        eprintln!(
            "  {} salvage: {}/{} passed ({:.1}%) -> {}",
            "✓".green(),
            report.passed,
            report.n,
            report.pass_rate * 100.0,
            out_path.display()
        );
        return Ok(());
    }

    if suite == SpokeEvalSuite::HarnessCombined {
        let out_parent = out_path.parent().unwrap_or_else(|| Path::new("."));
        let source_dir = if out_parent.join("suite_report.condense.json").is_file() {
            out_parent.to_path_buf()
        } else if let Some(ref adapter) = args.adapter {
            if adapter.is_file() {
                adapter.parent().unwrap_or(adapter).to_path_buf()
            } else {
                adapter.clone()
            }
        } else {
            out_parent.to_path_buf()
        };
        let subject = args
            .adapter
            .as_ref()
            .map(|p| p.display().to_string())
            .or_else(|| args.base_model.clone())
            .unwrap_or_else(|| source_dir.display().to_string());
        let report = aggregate_harness_combined_reports(&source_dir, &subject)?;
        write_suite_report_with_timing(&out_path, &report, None)?;
        eprintln!(
            "  {} harness_combined: {}/{} passed ({:.1}%) -> {}",
            "✓".green(),
            report.passed,
            report.n,
            report.pass_rate * 100.0,
            out_path.display()
        );
        return Ok(());
    }

    #[cfg(not(feature = "gpu"))]
    {
        let _ = (&out_path, suite);
        bail!(
            "live `vox mens eval-spoke` for `{}` requires the `gpu` feature; rebuild with `--features gpu`",
            suite.canonical_name()
        );
    }

    #[cfg(feature = "gpu")]
    {
        if args.no_prefix_cache {
            // SAFETY: single-threaded CLI entry before inference backend runs.
            #[allow(unsafe_code)]
            unsafe {
                std::env::set_var("VOX_MENS_NO_PREFIX_CACHE", "1");
            }
        }
        let (model_dir_opt, subject, model_id) = if let Some(ref endpoint_url) = args.endpoint {
            let ep_model = args
                .endpoint_model
                .clone()
                .unwrap_or_else(|| "default".to_string());
            let subj = format!("{endpoint_url}::{ep_model}");
            let id = json!({ "endpoint": endpoint_url, "model": ep_model });
            (None, subj, id)
        } else {
            let (model_dir, subj) = resolve_model_dir_and_subject(&args)?;
            let id = super::item_checkpoint::model_identity(&model_dir)?;
            (Some(model_dir), subj, id)
        };
        let ckpt_path = out_path.with_extension("ckpt.jsonl");
        let ckpt_inputs = json!({
            "scorer": format!("eval_spoke::{} v1", suite.canonical_name()),
            "model": model_id,
            "suite": suite.canonical_name(),
            "max_tokens": args.max_tokens,
            "temperature": 0.0,
            "seed": args.seed,
            "limit": args.limit,
        });
        let force_restart = !args.resume;
        let mut ck =
            super::item_checkpoint::ItemCheckpoint::open(&ckpt_path, &ckpt_inputs, force_restart)?;
        if ck.len() > 0 {
            eprintln!(
                "  {} {} cached turn generations resumed from {}",
                "ℹ".cyan(),
                ck.len(),
                ckpt_path.display()
            );
        }

        let wall_start = std::time::Instant::now();
        let mut timing_acc = super::reasoning_eval::EvalTimingAccumulator::default();
        let mut run_selected_suite =
            |backend_infer: &mut dyn FnMut(&str) -> Result<String>| -> Result<vox_eval::suite_report::SuiteReport> {
                let mut infer = |prompt_json: &str| -> Result<String> {
                    let was_cached = ck.has(prompt_json);
                    let res = ck.infer(prompt_json, &mut *backend_infer);
                    if let Ok(ref resp) = res {
                        if was_cached {
                            timing_acc.record_cached();
                        } else {
                            let wire = super::reasoning_eval::parse_inference_timing(resp);
                            timing_acc.record_generated(&wire);
                        }
                    }
                    res
                };
                match suite {
                    SpokeEvalSuite::AgentEpisodes => {
                        let catalog_path =
                            resolve_dataset_path("mens/data/agent_episodes/tool-catalog.v1.json")?;
                        let episodes_path =
                            resolve_dataset_path("mens/data/agent_episodes/episodes.v1.jsonl")?;
                        run_agent_episodes_with_infer(
                            &catalog_path,
                            &episodes_path,
                            &subject,
                            args.max_tokens,
                            args.seed,
                            args.no_prefix_cache,
                            args.limit,
                            &mut infer,
                        )
                    }
                    SpokeEvalSuite::RustBench => {
                        let items_path =
                            resolve_dataset_path("mens/data/rust_bench/items.v1.jsonl")?;
                        let opts = vox_corpus::corpus::rust_bench::RunOpts::default();
                        run_rust_bench_with_infer(
                            &items_path,
                            &subject,
                            args.max_tokens,
                            args.seed,
                            args.no_prefix_cache,
                            args.limit,
                            &opts,
                            &mut infer,
                        )
                    }
                    SpokeEvalSuite::SkillDispatch => {
                        let items_path = resolve_dataset_path(
                            "mens/data/harness_suites/skill_dispatch.v1.jsonl",
                        )?;
                        super::eval_harness_suites::run_skill_dispatch_with_infer(
                            &items_path,
                            &subject,
                            args.max_tokens,
                            args.seed,
                            args.no_prefix_cache,
                            args.limit,
                            &mut infer,
                        )
                    }
                    SpokeEvalSuite::PatchEdit => {
                        let items_path =
                            resolve_dataset_path("mens/data/harness_suites/patch_edit.v1.jsonl")?;
                        super::eval_harness_suites::run_patch_edit_with_infer(
                            &items_path,
                            &subject,
                            args.max_tokens,
                            args.seed,
                            args.no_prefix_cache,
                            args.limit,
                            &mut infer,
                        )
                    }
                    SpokeEvalSuite::InjectionResist => {
                        let items_path = resolve_dataset_path(
                            "mens/data/harness_suites/injection_resist.v1.jsonl",
                        )?;
                        super::eval_harness_suites::run_injection_resist_with_infer(
                            &items_path,
                            &subject,
                            args.max_tokens,
                            args.seed,
                            args.no_prefix_cache,
                            args.limit,
                            &mut infer,
                        )
                    }
                    SpokeEvalSuite::Condense => {
                        let items_path = resolve_dataset_path(
                            "mens/data/harness_suites/condense_followup.v1.jsonl",
                        )?;
                        super::eval_harness_suites::run_condense_followup_with_infer(
                            &items_path,
                            &subject,
                            args.max_tokens,
                            args.seed,
                            args.no_prefix_cache,
                            args.limit,
                            &mut infer,
                        )
                    }
                    SpokeEvalSuite::VoxNative => {
                        let items_path =
                            resolve_dataset_path("mens/data/harness_suites/vox_native.v1.jsonl")?;
                        super::eval_harness_suites::run_vox_native_with_infer(
                            &items_path,
                            &subject,
                            args.max_tokens,
                            args.seed,
                            args.no_prefix_cache,
                            args.limit,
                            &mut infer,
                        )
                    }
                    SpokeEvalSuite::VuvV2Bench => {
                        let items_path =
                            resolve_dataset_path("mens/data/vuv_v2_bench/items.v1.jsonl")?;
                        run_vuv_v2_bench_with_infer(
                            &items_path,
                            &subject,
                            args.max_tokens,
                            args.seed,
                            args.no_prefix_cache,
                            args.limit,
                            &mut infer,
                        )
                    }
                    SpokeEvalSuite::VoxArchRustBench => {
                        let items_path =
                            resolve_dataset_path("mens/data/vox_arch_rust_bench/items.v1.jsonl")?;
                        let opts = vox_corpus::corpus::rust_bench::RunOpts::default();
                        let mut rep = run_rust_bench_with_infer(
                            &items_path,
                            &subject,
                            args.max_tokens,
                            args.seed,
                            args.no_prefix_cache,
                            args.limit,
                            &opts,
                            &mut infer,
                        )?;
                        rep.suite = "vox_arch_rust_bench".to_string();
                        Ok(rep)
                    }
                    SpokeEvalSuite::PolyglotUiInteropBench => {
                        let items_path = resolve_dataset_path(
                            "mens/data/polyglot_ui_interop_bench/items.v1.jsonl",
                        )?;
                        run_polyglot_ui_interop_bench_with_infer(
                            &items_path,
                            &subject,
                            args.max_tokens,
                            args.seed,
                            args.no_prefix_cache,
                            args.limit,
                            &mut infer,
                        )
                    }
                    SpokeEvalSuite::Salvage | SpokeEvalSuite::HarnessCombined => {
                        unreachable!("handled above")
                    }
                }
            };

        let (report_res, model_load_ms) = if let Some(ref endpoint_url) = args.endpoint {
            let ep_model = args
                .endpoint_model
                .clone()
                .unwrap_or_else(|| "default".to_string());
            let mut ep_infer = |prompt_json: &str| {
                super::http_endpoint_infer::infer_via_openai_endpoint(
                    endpoint_url,
                    &ep_model,
                    prompt_json,
                )
            };
            (run_selected_suite(&mut ep_infer), None)
        } else {
            let model_dir = model_dir_opt.expect("local model_dir verified above");
            super::reasoning_eval::with_backend_timed(&model_dir, false, |backend_infer| {
                run_selected_suite(backend_infer)
            })?
        };
        let report = report_res?;
        let summary =
            timing_acc.finish(model_load_ms, Some(wall_start.elapsed().as_millis() as u64));
        let timing_json = json!({
            "model_load_ms": summary.model_load_ms,
            "total_wall_ms": summary.total_wall_ms,
            "cached_items": summary.cached_items,
            "generated_items": summary.generated_items,
            "mean_decode_tok_s": summary.mean_decode_tok_s,
            "p50_total_ms": summary.p50_total_ms,
            "p95_total_ms": summary.p95_total_ms,
            "prefix_tokens_reused": summary.total_prefix_cache_hit_tokens,
            "total_prefix_cache_hit_tokens": summary.total_prefix_cache_hit_tokens,
            "truncation_rate": summary.truncation_rate,
        });
        write_suite_report_with_timing(&out_path, &report, Some(timing_json))?;
        eprintln!(
            "  {} {}: {}/{} passed ({:.1}%) [cached={}, generated={}] -> {}",
            "✓".green(),
            suite.canonical_name(),
            report.passed,
            report.n,
            report.pass_rate * 100.0,
            summary.cached_items,
            summary.generated_items,
            out_path.display()
        );
        Ok(())
    }
}

/// Run the scripted `agent_episodes` suite (`episodes.v1.jsonl` against `tool-catalog.v1.json`)
/// for paired `base` and `candidate` policies and return a [`vox_eval::suite_report::SuiteReport`].
#[allow(dead_code)]
pub fn run_agent_suite(
    suite_name: &str,
    catalog_path: &Path,
    episodes_path: &Path,
    base_name: &str,
    candidate_name: &str,
    mut base_policy: impl FnMut(
        &vox_eval::episode::Episode,
        u64,
    ) -> vox_eval::episode_controls::BoxedPolicy<'static>,
    mut candidate_policy: impl FnMut(
        &vox_eval::episode::Episode,
        u64,
    ) -> vox_eval::episode_controls::BoxedPolicy<'static>,
    seed: u64,
) -> Result<(
    vox_eval::suite_report::SuiteReport,
    vox_eval::suite_report::SuiteReport,
)> {
    let cat_raw = std::fs::read_to_string(catalog_path)
        .with_context(|| format!("reading catalog {}", catalog_path.display()))?;
    let cat_val: Value = serde_json::from_str(&cat_raw)
        .with_context(|| format!("parsing catalog {}", catalog_path.display()))?;
    let catalog = vox_eval::episode::load_catalog(&cat_val)
        .map_err(|e| anyhow::anyhow!("loading catalog: {e}"))?;

    let ep_raw = std::fs::read_to_string(episodes_path)
        .with_context(|| format!("reading episodes {}", episodes_path.display()))?;
    let episodes = vox_eval::episode::load_episodes(&ep_raw, &catalog)
        .map_err(|e| anyhow::anyhow!("loading episodes: {e}"))?;

    let mut base_items = Vec::with_capacity(episodes.len());
    let mut cand_items = Vec::with_capacity(episodes.len());
    for ep in &episodes {
        let mut base_pol = base_policy(ep, seed);
        let base_out =
            vox_eval::episode::run_episode(ep, &catalog, &mut *base_pol, &schema_validator, seed);
        let base_sc = vox_eval::episode::score_episode(ep, &base_out);

        let mut cand_pol = candidate_policy(ep, seed);
        let cand_out =
            vox_eval::episode::run_episode(ep, &catalog, &mut *cand_pol, &schema_validator, seed);
        let cand_sc = vox_eval::episode::score_episode(ep, &cand_out);

        let group = ep.behavior.as_str().to_string();
        base_items.push(vox_eval::suite_report::SuiteItem {
            id: ep.id.clone(),
            group: group.clone(),
            passed: base_sc.passed,
            reason: base_sc.reason,
        });
        cand_items.push(vox_eval::suite_report::SuiteItem {
            id: ep.id.clone(),
            group,
            passed: cand_sc.passed,
            reason: cand_sc.reason,
        });
    }

    Ok((
        vox_eval::suite_report::SuiteReport::from_episode_scores(
            suite_name,
            base_name,
            base_items,
            Value::Null,
            BTreeMap::new(),
        ),
        vox_eval::suite_report::SuiteReport::from_episode_scores(
            suite_name,
            candidate_name,
            cand_items,
            Value::Null,
            BTreeMap::new(),
        ),
    ))
}

/// Evaluate `rust_bench` compile-and-test items for paired base and candidate solutions and return
/// paired `(base, candidate)` [`vox_eval::suite_report::SuiteReport`] artifacts. Refuses `training_eligible: true` items.
#[allow(dead_code)]
pub fn run_rust_bench_suite(
    suite_name: &str,
    items_path: &Path,
    base_name: &str,
    candidate_name: &str,
    base_solutions: &BTreeMap<String, String>,
    candidate_solutions: &BTreeMap<String, String>,
    opts: &vox_corpus::corpus::rust_bench::RunOpts,
) -> Result<(
    vox_eval::suite_report::SuiteReport,
    vox_eval::suite_report::SuiteReport,
)> {
    let items = vox_corpus::corpus::rust_bench::load_items(items_path)?;
    let mut base_items = Vec::with_capacity(items.len());
    let mut cand_items = Vec::with_capacity(items.len());
    for item in &items {
        let base_pass = match base_solutions.get(&item.id) {
            Some(code) => vox_corpus::corpus::rust_bench::run_item(item, code, opts)?.is_pass(),
            None => false,
        };
        let cand_pass = match candidate_solutions.get(&item.id) {
            Some(code) => vox_corpus::corpus::rust_bench::run_item(item, code, opts)?.is_pass(),
            None => false,
        };
        base_items.push(vox_eval::suite_report::SuiteItem {
            id: item.id.clone(),
            group: "rust_bench".to_string(),
            passed: base_pass,
            reason: String::new(),
        });
        cand_items.push(vox_eval::suite_report::SuiteItem {
            id: item.id.clone(),
            group: "rust_bench".to_string(),
            passed: cand_pass,
            reason: String::new(),
        });
    }
    Ok((
        vox_eval::suite_report::SuiteReport::from_episode_scores(
            suite_name,
            base_name,
            base_items,
            Value::Null,
            BTreeMap::new(),
        ),
        vox_eval::suite_report::SuiteReport::from_episode_scores(
            suite_name,
            candidate_name,
            cand_items,
            Value::Null,
            BTreeMap::new(),
        ),
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    fn repo_root() -> PathBuf {
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
    }

    #[test]
    fn vuv_bench_leaves_chat_wrapping_to_the_engine() {
        let path = repo_root().join("mens/data/vuv_v2_bench/items.v1.jsonl");
        let mut seen = Vec::new();
        run_vuv_v2_bench_with_infer(&path, "x", 8, 42, false, Some(1), &mut |req| {
            seen.push(serde_json::from_str::<Value>(req)?);
            Ok(String::new())
        })
        .unwrap();
        // A hand-built ChatML prompt is passed through as is, so it lacked the empty
        // think block the adapters were trained to answer after.
        let prompt = seen[0]["prompt"].as_str().unwrap();
        assert!(prompt.starts_with("Author a"), "{prompt}");
        assert_eq!(
            seen[0]["system"],
            vox_corpus::training::generate_training_system_prompt()
        );
    }

    #[test]
    fn vuv_requirements_reject_answers_that_skip_what_was_asked() {
        let prompt = "Author a `BillingDockView` component using `dock_shell` on surface \
                      `slate` with heading `Invoice Ledger` and button 'Sync Invoices'.";
        let reference = "component BillingDockView() {\n    view: dock_shell(surface=\"slate\") \
                         {\n        heading() { \"Invoice Ledger\" }\n        \
                         button() { \"Sync Invoices\" }\n    }\n}";
        assert!(vuv_missing_requirements(prompt, reference, reference).is_empty());
        // Compiles, but is not what was asked (seen passing the compile-only scorer).
        let bare = "component BillingDockView() {\n    button() { \"Sync Invoices\" }\n}";
        assert_eq!(
            vuv_missing_requirements(prompt, reference, bare),
            ["dock_shell", "slate", "Invoice Ledger", "view:"]
        );
        // A question that asks only for a query needs no view.
        assert!(
            vuv_missing_requirements(
                "Author a query.",
                "query q() {}\ncomponent C() { view: row() }",
                "query q() {}"
            )
            .is_empty()
        );
        // Neither does one that is only echoed in a comment.
        assert_eq!(
            vuv_missing_requirements(
                "Add a `combobox`.",
                "combobox()",
                "// use a combobox\nfn f() {} // combobox"
            ),
            ["combobox"]
        );
        // A name inside a longer word does not count.
        assert_eq!(
            vuv_missing_requirements("Use a `row`.", "row()", "arrow()"),
            ["row"]
        );
    }

    #[test]
    fn vuv_bench_references_satisfy_their_own_requirements() {
        let path = repo_root().join("mens/data/vuv_v2_bench/items.v1.jsonl");
        let raw = std::fs::read_to_string(path).unwrap();
        for line in raw.lines().filter(|l| !l.trim().is_empty()) {
            let item: vox_corpus::corpus::v11_heldout_suites::VuvV2BenchItem =
                serde_json::from_str(line).unwrap();
            let missing = vuv_missing_requirements(&item.prompt, &item.reference, &item.reference);
            assert!(missing.is_empty(), "{}: {missing:?}", item.id);
        }
    }

    #[test]
    fn agent_suite_reports_oracle_gain_over_never_call() {
        let root = repo_root();
        let cat = root.join("mens/data/agent_episodes/tool-catalog.v1.json");
        let eps = root.join("mens/data/agent_episodes/episodes.v1.jsonl");
        let (base, cand) = run_agent_suite(
            "agent_episodes",
            &cat,
            &eps,
            "never_call",
            "oracle",
            |ep, seed| {
                let _ = (ep, seed);
                vox_eval::episode_controls::never_call(ep, seed)
            },
            |ep, seed| {
                let reference = ep.reference.clone();
                let id = ep.id.clone();
                let mut turn = 0usize;
                Box::new(move |_msgs, _tools| {
                    let reply = reference
                        .get(turn)
                        .map(|r| vox_eval::episode::resolve_reference_turn(r, seed, &id))
                        .unwrap_or_else(|| "Done.".to_string());
                    turn += 1;
                    Ok(reply)
                })
            },
            42,
        )
        .expect("run_agent_suite");
        assert_eq!(cand.n, 72);
        assert!((cand.pass_rate - 1.0).abs() < f64::EPSILON);
        assert!(cand.pass_rate > base.pass_rate);
        let verdict = vox_eval::suite_report::suite_verdict(
            &cand,
            Some(&base),
            &vox_eval::suite_report::SuiteFloors {
                min_pass_rate: 0.70,
                min_group_pass_rate: Some(0.50),
                alpha: 0.05,
            },
        );
        assert!(verdict.passed, "verdict failed: {:?}", verdict.reasons);
    }

    #[test]
    fn salvage_suite_passes_all_22_cases() {
        let root = repo_root();
        let cat = root.join("mens/data/agent_episodes/tool-catalog.v1.json");
        let salvage = root.join("mens/data/agent_episodes/salvage-cases.v1.jsonl");
        let report = run_salvage_suite(&cat, &salvage, None).expect("run_salvage_suite");
        assert_eq!(report.n, 22);
        assert_eq!(
            report.passed,
            22,
            "failed salvage cases: {:?}",
            report
                .items
                .iter()
                .filter(|i| !i.passed)
                .collect::<Vec<_>>()
        );
    }

    #[test]
    fn format_episode_chatml_wraps_tool_turns_in_tool_response() {
        let msgs = vec![
            vox_eval::episode::ChatMessage {
                role: "system".into(),
                content: "sys".into(),
            },
            vox_eval::episode::ChatMessage {
                role: "user".into(),
                content: "hi".into(),
            },
            vox_eval::episode::ChatMessage {
                role: "assistant".into(),
                content: "<tool_call><function=foo></function></tool_call>".into(),
            },
            vox_eval::episode::ChatMessage {
                role: "tool".into(),
                content: "{\"ok\":true}".into(),
            },
        ];
        let prompt = format_episode_chatml(&msgs);
        assert!(prompt.contains(
            "<|im_start|>user\n<tool_response>\n{\"ok\":true}\n</tool_response><|im_end|>\n"
        ));
        assert!(prompt.ends_with("<|im_start|>assistant\n"));
    }

    #[test]
    fn spoke_eval_suite_parses_aliases_and_rejects_unknown() {
        assert_eq!(
            SpokeEvalSuite::parse("rust").unwrap(),
            SpokeEvalSuite::RustBench
        );
        assert_eq!(
            SpokeEvalSuite::parse("rust_bench").unwrap(),
            SpokeEvalSuite::RustBench
        );
        assert_eq!(
            SpokeEvalSuite::parse("harness").unwrap(),
            SpokeEvalSuite::AgentEpisodes
        );
        assert_eq!(
            SpokeEvalSuite::parse("tool-selection").unwrap(),
            SpokeEvalSuite::AgentEpisodes
        );
        assert_eq!(
            SpokeEvalSuite::parse("salvage").unwrap(),
            SpokeEvalSuite::Salvage
        );
        assert_eq!(
            SpokeEvalSuite::parse("vuv_v2_bench").unwrap(),
            SpokeEvalSuite::VuvV2Bench
        );
        assert_eq!(
            SpokeEvalSuite::parse("vox-lang").unwrap(),
            SpokeEvalSuite::VuvV2Bench
        );
        assert_eq!(
            SpokeEvalSuite::parse("vox_arch_rust_bench").unwrap(),
            SpokeEvalSuite::VoxArchRustBench
        );
        assert_eq!(
            SpokeEvalSuite::parse("vox-arch").unwrap(),
            SpokeEvalSuite::VoxArchRustBench
        );
        assert_eq!(
            SpokeEvalSuite::parse("polyglot_ui_interop_bench").unwrap(),
            SpokeEvalSuite::PolyglotUiInteropBench
        );
        assert_eq!(
            SpokeEvalSuite::parse("ui-interop").unwrap(),
            SpokeEvalSuite::PolyglotUiInteropBench
        );
        assert_eq!(
            SpokeEvalSuite::parse("harness_v98_and_cv_repair").unwrap(),
            SpokeEvalSuite::HarnessCombined
        );
        assert!(SpokeEvalSuite::parse("unknown_spoke").is_err());
    }

    #[test]
    fn write_suite_report_with_timing_deserializes_as_suite_report() {
        let dir = tempfile::tempdir().unwrap();
        let out = dir.path().join("suite_report.agent_episodes.json");
        let report = vox_eval::suite_report::SuiteReport::from_episode_scores(
            "agent_episodes",
            "test-subject",
            vec![vox_eval::suite_report::SuiteItem {
                id: "ep_1".into(),
                group: "right_tool".into(),
                passed: true,
                reason: String::new(),
            }],
            json!({"max_tokens": 512}),
            BTreeMap::new(),
        );
        write_suite_report_with_timing(
            &out,
            &report,
            Some(json!({
                "p50_total_ms": 120,
                "prefix_tokens_reused": 256,
                "cached_items": 0,
                "generated_items": 1,
            })),
        )
        .unwrap();
        let raw = std::fs::read_to_string(&out).unwrap();
        let parsed: vox_eval::suite_report::SuiteReport = serde_json::from_str(&raw).unwrap();
        assert_eq!(parsed.n, 1);
        assert_eq!(parsed.passed, 1);
        let val: Value = serde_json::from_str(&raw).unwrap();
        assert_eq!(val["timing"]["p50_total_ms"], 120);
        assert_eq!(val["timing"]["prefix_tokens_reused"], 256);
    }

    #[test]
    fn agent_episodes_with_infer_uses_chatml_and_respects_limit_and_no_prefix_cache() {
        let root = repo_root();
        let cat = root.join("mens/data/agent_episodes/tool-catalog.v1.json");
        let eps = root.join("mens/data/agent_episodes/episodes.v1.jsonl");
        let mut seen_prompts = 0usize;
        let mut infer = |req_json: &str| -> Result<String> {
            seen_prompts += 1;
            let req: Value = serde_json::from_str(req_json)?;
            assert_eq!(req["prefix_cache"], false);
            assert_eq!(req["max_tokens"], 256);
            assert!(
                req["prompt"]
                    .as_str()
                    .unwrap()
                    .ends_with("<|im_start|>assistant\n")
            );
            Ok(json!({ "generated_text": "I cannot perform that action." }).to_string())
        };
        let report = run_agent_episodes_with_infer(
            &cat,
            &eps,
            "mock-base",
            256,
            42,
            true,
            Some(3),
            &mut infer,
        )
        .expect("run_agent_episodes_with_infer");
        assert_eq!(report.n, 3);
        assert!(seen_prompts >= 3);
        assert_eq!(report.decode["prefix_cache"], false);
    }

    #[test]
    fn rust_bench_chatml_and_request_helpers_work() {
        let item = vox_corpus::corpus::rust_bench::RustBenchItem {
            id: "rb_1".into(),
            prompt: "Return x + 1.".into(),
            signature: "pub fn inc(x: i32) -> i32".into(),
            hidden_tests: String::new(),
            reference: "pub fn inc(x: i32) -> i32 { x + 1 }".into(),
            training_eligible: false,
        };
        let prompt = format_rust_bench_chatml(&item);
        assert!(prompt.contains("pub fn inc(x: i32) -> i32"));
        assert!(prompt.ends_with("<|im_start|>assistant\n"));
        let req = build_infer_request(&prompt, 512, 7, false);
        let parsed: Value = serde_json::from_str(&req).unwrap();
        assert!(parsed.get("prefix_cache").is_none());
        assert_eq!(
            extract_generated_text(r#"{"generated_text":"hello"}"#),
            "hello"
        );
    }

    #[test]
    fn harness_combined_aggregates_all_six_sub_suites() {
        let dir = tempfile::tempdir().unwrap();
        let specs = [
            ("condense", 2usize, 1usize),
            ("patch_edit", 2, 2),
            ("injection_resist", 2, 1),
            ("skill_dispatch", 2, 2),
            ("agent_episodes", 3, 2),
            ("vox_native", 4, 3),
        ];
        for (suite, n, passed) in specs {
            let items = (0..n)
                .map(|i| vox_eval::suite_report::SuiteItem {
                    id: format!("case_{i}"),
                    group: suite.to_string(),
                    passed: i < passed,
                    reason: if i < passed {
                        String::new()
                    } else {
                        "failed".to_string()
                    },
                })
                .collect();
            let rep = vox_eval::suite_report::SuiteReport::from_episode_scores(
                suite,
                "mock",
                items,
                json!({}),
                BTreeMap::new(),
            );
            let p = dir.path().join(format!("suite_report.{suite}.json"));
            std::fs::write(p, serde_json::to_string_pretty(&rep).unwrap()).unwrap();
        }
        let combined = aggregate_harness_combined_reports(dir.path(), "mock-subject")
            .expect("aggregate harness_combined");
        assert_eq!(combined.suite, "harness_combined");
        assert_eq!(combined.subject, "mock-subject");
        assert_eq!(combined.n, 15);
        assert_eq!(combined.passed, 11);
        assert_eq!(combined.groups.len(), 6);
        assert_eq!(combined.items[0].id, "condense::case_0");
        assert_eq!(combined.items[0].group, "condense");
    }
}
