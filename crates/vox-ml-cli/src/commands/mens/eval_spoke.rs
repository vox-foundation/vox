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
    /// A frozen `mens/data/v118_powered` suite (id from [`V118_SUITES`]), paired by the relative gate.
    V118(&'static str),
}

/// The frozen v11.8 powered, sealed-confirm and control suites (`contracts/eval/heldout-digests.v2.json`).
/// `swe_bench_vox_seed` is mined from git history and is not digest-frozen.
pub const V118_SUITES: [&str; 18] = [
    "vuv_v2_powered_105",
    "vuv_v2_sealed_confirm",
    "vox_arch_powered_105",
    "vox_arch_sealed_confirm",
    "polyglot_interop_powered_105",
    "polyglot_interop_sealed_confirm",
    "harness_powered_105",
    "harness_sealed_confirm",
    "rust_powered_105",
    "rust_sealed_confirm",
    "humaneval_vox_control",
    "harness_mcpbench_105",
    "harness_mcpbench_sealed",
    "harness_taubench_105",
    "harness_taubench_sealed",
    "humaneval_vox_control_py",
    "humaneval_vox_control_ts",
    "swe_bench_vox_seed",
];

impl SpokeEvalSuite {
    /// Parse a `--spoke` / `--suite` CLI identifier into a canonical suite.
    pub fn parse(raw: &str) -> Result<Self> {
        let key = raw.trim().to_ascii_lowercase();
        if let Some(id) = V118_SUITES.iter().find(|id| **id == key) {
            return Ok(Self::V118(id));
        }
        match key.as_str() {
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
                "unknown eval-spoke suite '{other}' (expected one of: agent_episodes, rust_bench, salvage, skill_dispatch, patch_edit, injection_resist, condense, vox_native, harness_combined, harness_v98_and_cv_repair, vuv_v2_bench, vox_arch_rust_bench, polyglot_ui_interop_bench, rust, harness, tool-selection, argument-generation, or a v118 suite: {})",
                V118_SUITES.join(", ")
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
            Self::V118(id) => id,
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
    /// `vuv_v2_bench` items file (default `mens/data/vuv_v2_bench/items.v1.jsonl`).
    pub vuv_items: Option<PathBuf>,
}

/// Offline salvage test case loaded from `mens/data/agent_episodes/salvage-cases.v1.jsonl`.
#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct SalvageCase {
    pub id: String,
    pub raw: String,
    pub expect: Option<vox_eval::episode::ToolCall>,
}

/// Format multi-turn messages as ChatML the way the harness adapters were trained
/// (v99-harness-* launch_argv: `--domain harness`; rows from `vox_corpus::corpus::harness_v98`,
/// after the trainer's turn fusion, `training_text::fuse_turns`): the system turn verbatim
/// (`training_text::with_system_turn` and `chatml_turns_text` never trim it), `tool` turns as their own role, earlier assistant turns that reasoned kept as is, and
/// direct-answer turns behind an empty think block (`assistant_body`). The open assistant turn is
/// left bare because every trained final turn reasons (`ensure_thinking_assistant`).
/// Every harness suite builds its prompt here.
// ponytail: no ` /no_think` on the user turn; every evaluated harness base is Qwen3.5 /
// Qwen3.8, for which `vox_eval::qwen_reasoning::model_uses_no_think_user_switch` is false.
// Pass that switch in if a Qwen3.0 harness base is ever evaluated.
#[must_use]
pub fn format_episode_chatml(messages: &[vox_eval::episode::ChatMessage]) -> String {
    let mut out = String::new();
    for msg in messages {
        let content = match msg.role.as_str() {
            "assistant" => vox_eval::qwen_reasoning::assistant_body(&msg.content),
            _ => msg.content.clone(),
        };
        out.push_str(&format!("<|im_start|>{}\n{content}<|im_end|>\n", msg.role));
    }
    out.push_str("<|im_start|>assistant\n");
    out
}

/// The user turn of a `rust_bench` problem, as the Rust spoke's training rows phrase it.
#[must_use]
pub fn format_rust_bench_user(item: &vox_corpus::corpus::rust_bench::RustBenchItem) -> String {
    format!(
        "{}\n\nRequired signature:\n```rust\n{}\n```",
        item.prompt.trim(),
        item.signature.trim(),
    )
}

/// A bare question plus a system prompt: the engine wraps them exactly as training did
/// for a direct answer (`chatml_prefix_for_lane`, codegen lane).
fn build_engine_wrapped_request(
    user: &str,
    system: &str,
    max_tokens: usize,
    seed: u64,
    no_prefix_cache: bool,
) -> String {
    let mut req: Value = serde_json::from_str(&build_infer_request(
        user,
        max_tokens,
        seed,
        no_prefix_cache,
    ))
    .expect("build_infer_request emits a JSON object");
    req["system"] = json!(system);
    req.to_string()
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
    inputs.insert("prompt".to_string(), "training-chatml".to_string());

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

/// Evaluate `rust_bench` or `vox_arch_rust_bench` (`suite`) against a single live
/// inference callback `infer(prompt_json) -> resp_json`.
#[cfg_attr(not(feature = "gpu"), allow(dead_code))]
pub fn run_rust_bench_with_infer(
    suite: &str,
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

    // Both adapters trained without --domain (training_manifest.json launch_argv), so
    // the engine's codegen prefill (empty think) is their answer start. Rust spoke rows
    // carry the Rust system turn and a signature block (`rust_v98_exec::serialize_exec_row`);
    // the arch rows (mens/data/mix_sources/v11_vox_arch_rust.jsonl) have neither, so
    // v11-vox-arch-9b trained under the trainer's default Vox system prompt.
    let vox_arch = suite == "vox_arch_rust_bench";
    let system = if vox_arch {
        vox_corpus::training::generate_training_system_prompt()
    } else {
        vox_corpus::corpus::rust_v98_exec::RUST_V98_SYSTEM_PROMPT.to_string()
    };
    let mut suite_items = Vec::with_capacity(bench_items.len());
    for item in &bench_items {
        let user = if vox_arch {
            item.prompt.trim().to_string()
        } else {
            format_rust_bench_user(item)
        };
        let req = build_engine_wrapped_request(&user, &system, max_tokens, seed, no_prefix_cache);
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
    inputs.insert("prompt".to_string(), "training-chatml".to_string());

    Ok(vox_eval::suite_report::SuiteReport::from_episode_scores(
        suite,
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

/// One `vuv_v2_bench` / `vuv_v2_heldout` item. `forbidden` names the broken construct
/// a repair item asks to remove; it must not survive in the answer.
#[derive(Debug, Clone, Deserialize, Serialize)]
struct VuvBenchItem {
    id: String,
    family: String,
    prompt: String,
    reference: String,
    training_eligible: bool,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    forbidden: Vec<String>,
}

/// Load a VUV items file. The frozen bench's rows are byte-pinned to their builder
/// (`v11_heldout_suites::build_vuv_v2_bench_items`) and digest, so its forbidden lists
/// live in a `forbidden.v1.json` sidecar next to it (item id -> list); a file without
/// a sidecar (`vuv_v2_heldout`) carries them inline. The bench without its sidecar is
/// an error: it would score repairs with no forbidden check at all.
fn load_vuv_items(items_path: &Path) -> Result<Vec<VuvBenchItem>> {
    let raw = vox_bounded_fs::read_utf8_path_capped(items_path)
        .with_context(|| format!("reading {}", items_path.display()))?;
    let sidecar_path = items_path.with_file_name("forbidden.v1.json");
    let mut sidecar: BTreeMap<String, Vec<String>> = if sidecar_path.is_file() {
        let raw = vox_bounded_fs::read_utf8_path_capped(&sidecar_path)
            .with_context(|| format!("reading {}", sidecar_path.display()))?;
        serde_json::from_str(&raw).with_context(|| format!("parsing {}", sidecar_path.display()))?
    } else if items_path.ends_with(VUV_BENCH_ITEMS) {
        bail!(
            "{} is missing; the vuv_v2_bench forbidden lists live there",
            sidecar_path.display()
        );
    } else {
        BTreeMap::new()
    };
    let mut items = Vec::new();
    for (idx, line) in raw.lines().enumerate() {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        let mut item: VuvBenchItem = serde_json::from_str(trimmed).with_context(|| {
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
        if let Some(list) = sidecar.remove(&item.id) {
            item.forbidden.extend(list);
        }
        items.push(item);
    }
    if let Some(id) = sidecar.keys().next() {
        bail!("{} names unknown item '{id}'", sidecar_path.display());
    }
    Ok(items)
}

/// `code` minus line comments, so echoing the question back satisfies nothing: `//` and
/// `#`, the Vox lexer's two comment forms (`Token::Comment`; it has no block comment).
/// A comment marker inside a `"…"` or `'…'` string (escaped quotes included) is kept.
fn without_comments(code: &str) -> String {
    code.lines()
        .map(|line| {
            let (mut quote, mut escaped) = (None, false);
            let cut = line
                .char_indices()
                .find(|&(i, c)| {
                    if let Some(q) = quote {
                        match c {
                            _ if escaped => escaped = false,
                            '\\' => escaped = true,
                            _ if c == q => quote = None,
                            _ => {}
                        }
                        false
                    } else {
                        quote = matches!(c, '"' | '\'').then_some(c);
                        c == '#' || line[i..].starts_with("//")
                    }
                })
                .map_or(line.len(), |(i, _)| i);
            &line[..cut]
        })
        .collect::<Vec<_>>()
        .join("\n")
}

fn is_word(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}

/// `text` without whitespace, except one space between two word characters, so
/// `radius = "none"` reads `radius="none"` and `fn() { }` reads `fn(){}` while
/// `in tasks {` keeps its word gaps (`in tasks{`).
fn squeeze(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut gap = false;
    for c in text.chars() {
        if c.is_whitespace() {
            gap = true;
            continue;
        }
        if gap && is_word(c) && out.ends_with(is_word) {
            out.push(' ');
        }
        gap = false;
        out.push(c);
    }
    out
}

/// `term` occurs in `text` with no word character glued to a word-character edge:
/// `row` is not in `arrow`, nor `bg="x"` in `hover_bg="x"`.
fn has_term(text: &str, term: &str) -> bool {
    text.match_indices(term).any(|(i, _)| {
        let before = text[..i].chars().next_back();
        let after = text[i + term.len()..].chars().next();
        !(term.starts_with(is_word) && before.is_some_and(is_word))
            && !(term.ends_with(is_word) && after.is_some_and(is_word))
    })
}

/// The `forbidden` strings still present in `code` outside comments, compared
/// whitespace-insensitively ([`squeeze`]) and at attribute boundaries ([`has_term`]).
#[cfg_attr(not(feature = "gpu"), allow(dead_code))]
fn vuv_forbidden_present(forbidden: &[String], code: &str) -> Vec<String> {
    let code = squeeze(&without_comments(code));
    forbidden
        .iter()
        .filter(|f| has_term(&code, &squeeze(f)))
        .cloned()
        .collect()
}

/// What a `vuv_v2_bench` question names that `code` lacks. From each backticked span:
/// every identifier followed by `(` and every `name=value` / `name: value` pair
/// (whitespace-insensitive, at an attribute boundary), or the whole span when it has neither; plus single-quoted
/// terms, and `view:` in a component. Only terms the reference itself contains are
/// required, so a name the question asks to remove is never demanded.
// ponytail: text containment, not an AST check; prose-only asks go unchecked.
#[cfg_attr(not(feature = "gpu"), allow(dead_code))]
fn vuv_missing_requirements(prompt: &str, reference: &str, code: &str) -> Vec<String> {
    /// The word ending at byte `end` of `s`, if it starts like an identifier.
    fn word_before(s: &str, end: usize) -> Option<&str> {
        let start = s[..end]
            .char_indices()
            .rev()
            .take_while(|(_, c)| is_word(*c))
            .last()
            .map(|(i, _)| i)?;
        let word = &s[start..end];
        (!word.starts_with(|c: char| c.is_ascii_digit())).then_some(word)
    }
    /// `name=value` / `name:value` pairs of a [`squeeze`]d span; a value is a
    /// quoted string or a run of token characters such as `[list_x]` or `zinc.950`.
    fn attribute_pairs(span: &str) -> Vec<String> {
        let mut pairs = Vec::new();
        for (i, sep) in span.match_indices(['=', ':']) {
            let Some(name) = word_before(span, i) else {
                continue;
            };
            let rest = &span[i + 1..];
            let value = if let Some(body) = rest.strip_prefix('"') {
                body.find('"').map(|j| &rest[..j + 2])
            } else {
                let n = rest
                    .find(|c: char| !(is_word(c) || "[].-#%".contains(c)))
                    .unwrap_or(rest.len());
                (n > 0).then(|| &rest[..n])
            };
            if let Some(value) = value {
                pairs.push(format!("{name}{sep}{value}"));
            }
        }
        pairs
    }
    // Terms and pairs both match [`squeeze`]d text at word boundaries ([`has_term`]).
    let code = squeeze(&without_comments(code));
    let reference = squeeze(reference);
    let (code, reference) = (code.as_str(), reference.as_str());

    let mut terms: Vec<&str> = Vec::new();
    let mut pairs: Vec<String> = Vec::new();
    for span in prompt.split('`').skip(1).step_by(2) {
        let span = span.trim_matches(['<', '>']);
        let calls: Vec<&str> = span
            .match_indices('(')
            .filter_map(|(i, _)| word_before(span, i))
            .collect();
        let span_pairs = attribute_pairs(&squeeze(span));
        if calls.is_empty() && span_pairs.is_empty() {
            terms.push(span);
        }
        terms.extend(calls);
        pairs.extend(span_pairs);
    }
    // An odd piece between single quotes is a quoted value, unless it is prose
    // between two apostrophes, which the reference will not contain.
    terms.extend(prompt.split('\'').skip(1).step_by(2));
    // A component without `view:` compiles but shows nothing.
    terms.extend(has_term(code, "component").then_some("view:"));

    let mut missing: Vec<String> = Vec::new();
    let mut require = |term: &str, wanted: bool| {
        if wanted && !missing.iter().any(|m| m == term) {
            missing.push(term.to_string());
        }
    };
    for term in terms {
        let t = squeeze(term);
        require(
            term,
            !t.is_empty() && has_term(reference, &t) && !has_term(code, &t),
        );
    }
    for pair in &pairs {
        require(pair, has_term(reference, pair) && !has_term(code, pair));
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
    let mut bench_items = load_vuv_items(items_path)?;
    let has_forbidden = bench_items.iter().any(|i| !i.forbidden.is_empty());
    if let Some(n) = limit {
        bench_items.truncate(n);
    }

    // The bare question plus the training system prompt: the engine adds the same chat
    // wrapping training used for the loaded model.
    let system = vox_corpus::training::generate_training_system_prompt();
    let mut suite_items = Vec::with_capacity(bench_items.len());
    for item in &bench_items {
        let req = build_engine_wrapped_request(
            item.prompt.trim(),
            &system,
            max_tokens,
            seed,
            no_prefix_cache,
        );
        let resp = infer(&req)?;
        let code = extract_generic_fenced_code(&extract_generated_text(&resp));
        let receipt = vox_corpus::corpus::corpus_readiness::verify_vox_admission(&code);
        let missing = vuv_missing_requirements(&item.prompt, &item.reference, &code);
        let present = vuv_forbidden_present(&item.forbidden, &code);
        let reason = if !receipt.passed {
            format!("{}: {}", receipt.stage, receipt.diagnostics.join("; "))
        } else if !missing.is_empty() {
            format!("missing: {}", missing.join(", "))
        } else if !present.is_empty() {
            format!("forbidden: {}", present.join(", "))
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
    // Earlier reports (compile-only, compile+named-terms, forbidden-v2's raw substring
    // matching and over-broad lists) are not comparable. A file with no forbidden
    // lists at all was not checked for them, so its label does not claim it.
    let scorer = if has_forbidden {
        "compile+named-terms+forbidden-v3"
    } else {
        "compile+named-terms-v3"
    };
    inputs.insert("scorer".to_string(), scorer.to_string());
    inputs.insert("prompt".to_string(), "training-chatml".to_string());
    Ok(vox_eval::suite_report::SuiteReport::from_episode_scores(
        vuv_suite_id(items_path),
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

    // Its training rows (mens/data/mix_sources/v11_ui_interop_arm_b.jsonl; v11-ui-interop-9b
    // launch_argv has no --domain) have no system turn, so they trained under the
    // trainer's default system prompt, answering after an empty think block. The
    // Source block below is not in those rows; it stays because the question needs it.
    let system = vox_corpus::training::generate_training_system_prompt();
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
        let req =
            build_engine_wrapped_request(&user_body, &system, max_tokens, seed, no_prefix_cache);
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
    inputs.insert("prompt".to_string(), "training-chatml".to_string());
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

/// One `humaneval_vox_control` item: a `.vox` function whose reference carries `@test` fns.
#[derive(Debug, Clone, Deserialize)]
struct HumanEvalVoxItem {
    id: String,
    family: String,
    prompt: String,
    signature: String,
    reference: String,
    training_eligible: bool,
}

/// Run `code` with the reference's `@test` functions (the candidate's own tests dropped):
/// admission (lex, parse, HIR, typeck, interpreter smoke) and then every reference test.
/// Returns the failure reason, or `None` when all tests pass.
fn humaneval_vox_failure(code: &str, reference: &str) -> Option<String> {
    // ponytail: the candidate is cut at its first `@test`; a helper fn after its tests is lost.
    let body = code.split("@test").next().unwrap_or_default().trim();
    let tests = reference.find("@test").map_or("", |i| &reference[i..]);
    let hir = match vox_corpus::corpus::corpus_readiness::verify_vox_admission_hir(&format!(
        "{body}\n\n{tests}"
    )) {
        Ok(hir) => hir,
        Err(r) => return Some(format!("{}: {}", r.stage, r.diagnostics.join("; "))),
    };
    if hir.tests.is_empty() {
        return Some("reference has no @test fn".to_string());
    }
    let mut interp = vox_compiler::eval::Interpreter::new(100_000);
    if let Err(e) = interp.run_module(&hir) {
        return Some(format!("run_module: {e:?}"));
    }
    hir.tests
        .iter()
        .find_map(|t| match interp.call(&t.name, vec![]) {
            Ok(_) => None,
            Err(e) => Some(format!("{}: {e:?}", t.name)),
        })
}

/// Evaluate `humaneval_vox_control`: the answer must pass the reference's hidden `@test` fns.
#[cfg_attr(not(feature = "gpu"), allow(dead_code))]
pub fn run_humaneval_vox_control_with_infer(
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
    let mut items = Vec::new();
    for (idx, line) in raw
        .lines()
        .enumerate()
        .filter(|(_, l)| !l.trim().is_empty())
    {
        let item: HumanEvalVoxItem = serde_json::from_str(line)
            .with_context(|| format!("parsing line {} in {}", idx + 1, items_path.display()))?;
        if item.training_eligible {
            bail!("held-out item '{}' has training_eligible=true", item.id);
        }
        items.push(item);
    }
    if let Some(n) = limit {
        items.truncate(n);
    }
    let system = vox_corpus::training::generate_training_system_prompt();
    let mut suite_items = Vec::with_capacity(items.len());
    for item in &items {
        let user = format!(
            "{}\n\nRequired signature:\n```vox\n{}\n```",
            item.prompt.trim(),
            item.signature.trim()
        );
        let resp = infer(&build_engine_wrapped_request(
            &user,
            &system,
            max_tokens,
            seed,
            no_prefix_cache,
        ))?;
        let code = extract_generic_fenced_code(&extract_generated_text(&resp));
        let reason = humaneval_vox_failure(&code, &item.reference).unwrap_or_default();
        suite_items.push(vox_eval::suite_report::SuiteItem {
            id: item.id.clone(),
            group: item.family.clone(),
            passed: reason.is_empty(),
            reason,
        });
    }
    let mut inputs = BTreeMap::new();
    inputs.insert("items".to_string(), items_path.display().to_string());
    inputs.insert(
        "scorer".to_string(),
        "admission+reference-tests-v1".to_string(),
    );
    inputs.insert("prompt".to_string(), "training-chatml".to_string());
    Ok(vox_eval::suite_report::SuiteReport::from_episode_scores(
        "humaneval_vox_control",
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

/// Template or reasoning residue in a generation: chat-template tokens, or a `<think>`
/// that never closed (the answer was lost inside it).
fn has_format_leakage(text: &str) -> bool {
    ["<|im_start|>", "<|im_end|>", "<|endoftext|>"]
        .iter()
        .any(|t| text.contains(t))
        || (text.contains("<think>") && !text.contains("</think>"))
}

/// Score one frozen [`V118_SUITES`] suite (`mens/data/v118_powered/<id>.v1.jsonl`) and label the
/// report with `id`, the name the relative gate pairs `suite_report.<id>[.base].json` on.
///
/// `inputs` also carries what `vox mens canary receipt` reads, as decimal strings:
/// `n_infra_errors` (always 0: any inference or harness error aborts the run, so no report is
/// written), `n_cheated` (Rust answers refused for a sandbox-escape API), `n_format_leakage`
/// ([`has_format_leakage`]) and `n_tool_hallucination` (a tool call in a code suite, or a call
/// to a tool the harness item did not offer).
#[cfg_attr(not(feature = "gpu"), allow(dead_code))]
pub fn run_v118_suite_with_infer(
    id: &str,
    items_path: &Path,
    subject: &str,
    max_tokens: usize,
    seed: u64,
    no_prefix_cache: bool,
    limit: Option<usize>,
    infer: &mut dyn FnMut(&str) -> Result<String>,
) -> Result<vox_eval::suite_report::SuiteReport> {
    let (mut n_format_leakage, mut n_tool_calls) = (0usize, 0usize);
    let mut report = {
        let mut observe = |req: &str| -> Result<String> {
            let resp = infer(req)?;
            let text = extract_generated_text(&resp);
            n_format_leakage += usize::from(has_format_leakage(&text));
            n_tool_calls += usize::from(vox_eval::episode::parse_tool_call(&text).is_some());
            Ok(resp)
        };
        let rust = |suite: &str, observe: &mut dyn FnMut(&str) -> Result<String>| {
            run_rust_bench_with_infer(
                suite,
                items_path,
                subject,
                max_tokens,
                seed,
                no_prefix_cache,
                limit,
                &vox_corpus::corpus::rust_bench::RunOpts::default(),
                observe,
            )
        };
        let (path, subj) = (items_path, subject);
        let (mt, sd, npc) = (max_tokens, seed, no_prefix_cache);
        match id {
            _ if id.starts_with("vuv_v2_") => {
                run_vuv_v2_bench_with_infer(path, subj, mt, sd, npc, limit, &mut observe)?
            }
            _ if id.starts_with("rust_") => rust("rust_bench", &mut observe)?,
            _ if id.starts_with("vox_arch_") => rust("vox_arch_rust_bench", &mut observe)?,
            _ if id.starts_with("polyglot_interop_") => run_polyglot_ui_interop_bench_with_infer(
                path,
                subj,
                mt,
                sd,
                npc,
                limit,
                &mut observe,
            )?,
            _ if id.starts_with("harness_") => {
                super::eval_harness_suites::run_v118_harness_with_infer(
                    path,
                    id,
                    subj,
                    mt,
                    sd,
                    npc,
                    limit,
                    &mut observe,
                )?
            }
            "humaneval_vox_control" => {
                run_humaneval_vox_control_with_infer(path, subj, mt, sd, npc, limit, &mut observe)?
            }
            _ if id.starts_with("humaneval_vox_control_") => {
                super::eval_harness_suites::run_humaneval_control_lang_with_infer(
                    path,
                    id,
                    subj,
                    mt,
                    sd,
                    npc,
                    limit,
                    &mut observe,
                )?
            }
            "swe_bench_vox_seed" => super::eval_harness_suites::run_swe_bench_vox_with_infer(
                path,
                &vox_corpus::training::contract::find_workspace_root()
                    .context("swe_bench_vox_seed needs the workspace git repo")?,
                subj,
                mt,
                sd,
                npc,
                limit,
                &vox_corpus::corpus::v118_powered_suites::SweRunOpts::default(),
                &mut observe,
            )?,
            other => bail!("no scorer for v118 suite `{other}`"),
        }
    };
    report.suite = id.to_string();
    let n_cheated = report
        .items
        .iter()
        .filter(|i| i.reason.starts_with("refused:"))
        .count();
    // The harness runner counts only calls to tools its item did not offer.
    let n_tool_hallucination = match report.inputs.get("n_tool_hallucination") {
        Some(n) => n.clone(),
        None => n_tool_calls.to_string(),
    };
    for (k, v) in [
        ("n_infra_errors", "0".to_string()),
        ("n_cheated", n_cheated.to_string()),
        ("n_format_leakage", n_format_leakage.to_string()),
        ("n_tool_hallucination", n_tool_hallucination),
    ] {
        report.inputs.insert(k.to_string(), v);
    }
    Ok(report)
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

const VUV_BENCH_ITEMS: &str = "mens/data/vuv_v2_bench/items.v1.jsonl";
const VUV_HELDOUT_ITEMS: &str = "mens/data/vuv_v2_heldout/items.v1.jsonl";

/// The `suite` a VUV items file reports under: `vuv_v2_bench` only for the bench
/// itself, so a report on another file never claims the bench's suite id.
fn vuv_suite_id(items_path: &Path) -> String {
    if items_path.ends_with(VUV_BENCH_ITEMS) {
        return "vuv_v2_bench".to_string();
    }
    if items_path.ends_with(VUV_HELDOUT_ITEMS) {
        return "vuv_v2_heldout".to_string();
    }
    let part = |p: Option<&std::ffi::OsStr>| {
        p.map_or_else(String::new, |s| s.to_string_lossy().into_owned())
    };
    format!(
        "vuv_v2_bench@{}/{}",
        part(items_path.parent().and_then(Path::file_name)),
        part(items_path.file_stem())
    )
}

/// The `--vuv-items` file, or `None` for the bench itself (named or defaulted), so
/// only a different file changes the run's report path and checkpoint identity.
fn resolve_vuv_items(items: Option<&Path>) -> Result<Option<PathBuf>> {
    let Some(items) = items else {
        return Ok(None);
    };
    let path = resolve_dataset_path(&items.to_string_lossy())?;
    let is_bench = resolve_dataset_path(VUV_BENCH_ITEMS)
        .ok()
        .and_then(|bench| Some(bench.canonicalize().ok()? == path.canonicalize().ok()?))
        .unwrap_or(false);
    Ok((!is_bench).then_some(path))
}

/// Report path when `--out` is not given: next to the adapter, else under
/// `mens/runs/eval_spoke`. A non-bench `--vuv-items` file is named in the file
/// name (`suite_report.vuv_v2_bench.<dir>.<stem>.json`), so it never overwrites
/// or resumes the bench's report.
fn default_report_path(
    args: &EvalSpokeArgs,
    suite: SpokeEvalSuite,
    vuv_items: Option<&Path>,
) -> PathBuf {
    let dir = match &args.adapter {
        Some(adapter) if adapter.is_file() => adapter.parent().unwrap_or(adapter).to_path_buf(),
        Some(adapter) => adapter.clone(),
        None => PathBuf::from("mens/runs/eval_spoke"),
    };
    let name = match vuv_items {
        Some(items) => {
            let part = |p: Option<&std::ffi::OsStr>| {
                p.map_or_else(String::new, |s| s.to_string_lossy().into_owned())
            };
            format!(
                "suite_report.{}.{}.{}.json",
                suite.canonical_name(),
                part(items.parent().and_then(Path::file_name)),
                part(items.file_stem())
            )
        }
        None => suite.default_report_filename(),
    };
    dir.join(name)
}

/// Identity of a run's item checkpoint; a resume with different inputs restarts.
#[cfg_attr(not(feature = "gpu"), allow(dead_code))]
fn checkpoint_inputs(
    suite: SpokeEvalSuite,
    model_id: &Value,
    args: &EvalSpokeArgs,
    vuv_items: Option<&Path>,
) -> Value {
    let mut inputs = json!({
        "scorer": format!("eval_spoke::{} v1", suite.canonical_name()),
        "model": model_id,
        "suite": suite.canonical_name(),
        "max_tokens": args.max_tokens,
        "temperature": 0.0,
        "seed": args.seed,
        "limit": args.limit,
    });
    // Added only for a non-bench file, so existing bench checkpoints stay resumable.
    if let Some(items) = vuv_items {
        inputs["items"] = json!(items.display().to_string());
    }
    inputs
}

/// Execute `vox mens eval-spoke` from CLI arguments.
pub fn run_eval_spoke_cli(args: EvalSpokeArgs) -> Result<()> {
    use owo_colors::OwoColorize;

    let suite = SpokeEvalSuite::parse(&args.spoke)?;
    let vuv_items = match &args.vuv_items {
        Some(p) if suite != SpokeEvalSuite::VuvV2Bench => bail!(
            "--vuv-items {} only applies to vuv_v2_bench, not {}",
            p.display(),
            suite.canonical_name()
        ),
        p => resolve_vuv_items(p.as_deref())?,
    };
    if matches!(suite, SpokeEvalSuite::V118(_)) && args.adapter.is_none() && args.out.is_none() {
        bail!(
            "a base-model run of `{}` needs -o <run>/suite_report.{}.base.json, the name the relative gate pairs on",
            suite.canonical_name(),
            suite.canonical_name()
        );
    }
    let out_path = args
        .out
        .clone()
        .unwrap_or_else(|| default_report_path(&args, suite, vuv_items.as_deref()));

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
        let _ = (&out_path, suite, &vuv_items);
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
                std::env::set_var("VOX_MENS_PREFIX_CACHE", "0");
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
        let ckpt_inputs = checkpoint_inputs(suite, &model_id, &args, vuv_items.as_deref());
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
                            suite.canonical_name(),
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
                        let items_path = match &vuv_items {
                            Some(p) => p.clone(),
                            None => resolve_dataset_path("mens/data/vuv_v2_bench/items.v1.jsonl")?,
                        };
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
                        run_rust_bench_with_infer(
                            suite.canonical_name(),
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
                    SpokeEvalSuite::V118(id) => {
                        let items_path = resolve_dataset_path(&format!(
                            "{}/{id}.v1.jsonl",
                            vox_corpus::corpus::v118_powered_suites::V118_POWERED_DIR
                        ))?;
                        run_v118_suite_with_infer(
                            id,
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
        if let (SpokeEvalSuite::V118(id), Some(dir)) = (suite, out_path.parent())
            && id.starts_with("humaneval_vox_control")
        {
            super::eval_harness_suites::write_humaneval_cross_language(dir)?;
        }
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
    fn rust_bench_leaves_chat_wrapping_to_the_engine() {
        let path = repo_root().join("mens/data/rust_bench/items.v1.jsonl");
        let item = &vox_corpus::corpus::rust_bench::load_items(&path).unwrap()[0];
        let mut seen = Vec::new();
        let opts = vox_corpus::corpus::rust_bench::RunOpts::default();
        // Stop after the first request: scoring would compile the empty answer.
        let _ = run_rust_bench_with_infer(
            "rust_bench",
            &path,
            "x",
            8,
            42,
            false,
            Some(1),
            &opts,
            &mut |req| {
                seen.push(serde_json::from_str::<Value>(req)?);
                anyhow::bail!("stop")
            },
        );
        // Rust spoke rows (`rust_v98_exec::serialize_exec_row`, via `rust_spoke_mix`) carry
        // this system turn and this user text, then answer after an empty think block the
        // engine prefills (v115-rust-4b-smart-v1 launch_argv has no --domain).
        assert_eq!(
            seen[0]["prompt"],
            format!(
                "{}\n\nRequired signature:\n```rust\n{}\n```",
                item.prompt.trim(),
                item.signature.trim()
            )
        );
        assert_eq!(
            seen[0]["system"],
            vox_corpus::corpus::rust_v98_exec::RUST_V98_SYSTEM_PROMPT
        );
    }

    #[test]
    fn vox_arch_bench_asks_the_way_its_rows_were_trained() {
        let path = repo_root().join("mens/data/vox_arch_rust_bench/items.v1.jsonl");
        let item = &vox_corpus::corpus::rust_bench::load_items(&path).unwrap()[0];
        let mut seen = Vec::new();
        let opts = vox_corpus::corpus::rust_bench::RunOpts::default();
        let _ = run_rust_bench_with_infer(
            "vox_arch_rust_bench",
            &path,
            "x",
            8,
            42,
            false,
            Some(1),
            &opts,
            &mut |req| {
                seen.push(serde_json::from_str::<Value>(req)?);
                anyhow::bail!("stop")
            },
        );
        // Arch rows (mens/data/mix_sources/v11_vox_arch_rust.jsonl): the bare question (it
        // names the signature itself), no system turn, so the trainer's default system prompt.
        assert_eq!(seen[0]["prompt"], item.prompt.trim());
        assert_eq!(
            seen[0]["system"],
            vox_corpus::training::generate_training_system_prompt()
        );
    }

    #[test]
    fn polyglot_bench_leaves_chat_wrapping_to_the_engine() {
        let path = repo_root().join("mens/data/polyglot_ui_interop_bench/items.v1.jsonl");
        let mut seen = Vec::new();
        let report = run_polyglot_ui_interop_bench_with_infer(
            &path,
            "x",
            8,
            42,
            false,
            Some(1),
            &mut |req| {
                seen.push(serde_json::from_str::<Value>(req)?);
                Ok(String::new())
            },
        )
        .unwrap();
        // Its training rows (mens/data/mix_sources/v11_ui_interop_arm_b.jsonl) have no
        // system turn, so the trainer gave them its default system prompt.
        let prompt = seen[0]["prompt"].as_str().unwrap();
        assert!(!prompt.starts_with("<|im_start|>"), "{prompt}");
        assert_eq!(
            seen[0]["system"],
            vox_corpus::training::generate_training_system_prompt()
        );
        assert_eq!(report.inputs["prompt"], "training-chatml");
    }

    #[test]
    fn episode_chatml_matches_trained_multi_turn_layout() {
        use vox_eval::episode::ChatMessage;
        let msg = |role: &str, content: &str| ChatMessage {
            role: role.into(),
            content: content.into(),
        };
        let prompt = format_episode_chatml(&[
            msg("system", "S\n"),
            msg("user", "U"),
            msg(
                "assistant",
                "<think>\npick it\n</think>\n\n<tool_call>\nX\n</tool_call>",
            ),
            msg("tool", "{\"ok\":true}"),
            msg("assistant", "<tool_call>\nY\n</tool_call>"),
            msg("tool", "{}"),
        ]);
        // As harness_train_v2 rows render after the trainer's turn fusion (`fuse_turns`):
        // the system turn verbatim, `tool` turns, an earlier turn that reasoned kept as
        // is, and a direct answer behind an empty think block.
        assert_eq!(
            prompt,
            "<|im_start|>system\nS\n<|im_end|>\n<|im_start|>user\nU<|im_end|>\n\
             <|im_start|>assistant\n<think>\npick it\n</think>\n\n<tool_call>\nX\n</tool_call><|im_end|>\n\
             <|im_start|>tool\n{\"ok\":true}<|im_end|>\n\
             <|im_start|>assistant\n<think>\n\n</think>\n\n<tool_call>\nY\n</tool_call><|im_end|>\n\
             <|im_start|>tool\n{}<|im_end|>\n<|im_start|>assistant\n"
        );
    }

    /// The system text eval sends is byte-identical to what the trainer encoded: a
    /// row's own system turn and the default training prompt both go in verbatim,
    /// trailing newline included.
    #[cfg(feature = "gpu")]
    #[test]
    fn eval_system_text_matches_the_trainer_byte_for_byte() {
        use vox_populi::mens::tensor::training_config::ChatmlConfig;
        use vox_populi::mens::tensor::training_text as tt;
        let cfg = ChatmlConfig::default();
        let turn = |role: &str, content: &str| vox_tensor::data::ChatmlTurn {
            role: role.into(),
            content: content.into(),
        };
        let msg = |role: &str, content: &str| vox_eval::episode::ChatMessage {
            role: role.into(),
            content: content.into(),
        };
        // Harness rows carry their own system turn.
        let trained = tt::chatml_turns_prefix_open_assistant(
            &[
                turn("system", "S\n"),
                turn("user", "U"),
                turn("assistant", "<think>\nplan\n</think>\n\nA"),
            ],
            &cfg,
        );
        let eval = format_episode_chatml(&[msg("system", "S\n"), msg("user", "U")]);
        assert_eq!(eval, trained);

        // vuv_v2_bench rows have none, so the trainer gave them its default prompt.
        let path = repo_root().join(VUV_BENCH_ITEMS);
        let mut seen = Vec::new();
        run_vuv_v2_bench_with_infer(&path, "x", 8, 42, false, Some(1), &mut |req| {
            seen.push(serde_json::from_str::<Value>(req)?);
            Ok(String::new())
        })
        .unwrap();
        let system = seen[0]["system"].as_str().unwrap();
        let user = seen[0]["prompt"].as_str().unwrap();
        let trainer_system = vox_corpus::training::generate_training_system_prompt();
        assert!(trainer_system.ends_with('\n'), "a trim would go unnoticed");
        assert_eq!(system, trainer_system);
        let trained = tt::chatml_prefix_open_assistant(&trainer_system, user, "code", &cfg);
        assert!(
            trained.starts_with(&format!("<|im_start|>system\n{system}<|im_end|>\n")),
            "{trained}"
        );
    }

    #[test]
    fn hash_comments_are_comments_outside_strings() {
        let forbidden = ["radius=\"none\"".to_string()];
        assert!(vuv_forbidden_present(&forbidden, "# was radius=\"none\"\nbutton()").is_empty());
        assert!(vuv_forbidden_present(&forbidden, "button() # radius=\"none\"").is_empty());
        // A `#` inside a string (a hex colour) does not start a comment.
        assert_eq!(
            vuv_forbidden_present(&forbidden, "panel(bg=\"#fff\", radius=\"none\")"),
            ["radius=\"none\""]
        );
        assert_eq!(
            vuv_forbidden_present(&forbidden, "panel(bg='#fff', radius=\"none\")"),
            ["radius=\"none\""]
        );
        // Echoing a required name in a `#` comment does not satisfy it.
        assert_eq!(
            vuv_missing_requirements("Add a `combobox`.", "combobox()", "# combobox\nfn f() {}"),
            ["combobox"]
        );
    }

    #[test]
    fn vuv_bench_without_its_sidecar_fails_closed() {
        let dir = tempfile::tempdir().unwrap();
        let bench = dir.path().join(VUV_BENCH_ITEMS);
        std::fs::create_dir_all(bench.parent().unwrap()).unwrap();
        std::fs::copy(repo_root().join(VUV_BENCH_ITEMS), &bench).unwrap();
        let err = load_vuv_items(&bench).unwrap_err();
        assert!(format!("{err:#}").contains("forbidden.v1.json"), "{err:#}");
        std::fs::copy(
            repo_root().join("mens/data/vuv_v2_bench/forbidden.v1.json"),
            bench.with_file_name("forbidden.v1.json"),
        )
        .unwrap();
        assert!(load_vuv_items(&bench).is_ok());
    }

    #[test]
    fn vuv_items_without_forbidden_lists_do_not_claim_the_forbidden_scorer() {
        let item = read_vuv_items(VUV_BENCH_ITEMS)
            .into_iter()
            .find(|i| i.id == "vuv_fix_style_52")
            .unwrap();
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("custom").join("items.v1.jsonl");
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        let bare = VuvBenchItem {
            forbidden: Vec::new(),
            ..item.clone()
        };
        let run = |row: &VuvBenchItem| {
            std::fs::write(&path, serde_json::to_string(row).unwrap()).unwrap();
            run_vuv_v2_bench_with_infer(&path, "x", 8, 42, false, None, &mut |_| {
                Ok(json!({ "generated_text": "" }).to_string())
            })
            .unwrap()
        };
        let report = run(&bare);
        assert_eq!(report.inputs["scorer"], "compile+named-terms-v3");
        // Not the bench, so not its suite id either.
        assert_eq!(report.suite, "vuv_v2_bench@custom/items.v1");
        assert_eq!(
            run(&item).inputs["scorer"],
            "compile+named-terms+forbidden-v3"
        );
    }

    #[test]
    fn vuv_suite_id_names_the_items_file() {
        let root = repo_root();
        assert_eq!(vuv_suite_id(&root.join(VUV_BENCH_ITEMS)), "vuv_v2_bench");
        assert_eq!(
            vuv_suite_id(&root.join(VUV_HELDOUT_ITEMS)),
            "vuv_v2_heldout"
        );
        assert_eq!(
            vuv_suite_id(Path::new("/tmp/x/my_items.v1.jsonl")),
            "vuv_v2_bench@x/my_items.v1"
        );
        let report = run_vuv_v2_bench_with_infer(
            &root.join(VUV_HELDOUT_ITEMS),
            "x",
            8,
            42,
            false,
            Some(1),
            &mut |_| Ok(String::new()),
        )
        .unwrap();
        assert_eq!(report.suite, "vuv_v2_heldout");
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
        // Every call and every attribute pair in a span counts, not just its head.
        let reference = "view: row(scroll=\"horizontal\", gap=\"2\") {}";
        assert_eq!(
            vuv_missing_requirements(
                "Use `row(scroll=\"horizontal\", gap = \"2\")`.",
                reference,
                "view: row(gap=\"2\") {}"
            ),
            ["scroll=\"horizontal\""]
        );
        assert_eq!(
            vuv_missing_requirements(
                "Add `mutation(invalidates: [list_parcels]) mark_delivered(id: str)`.",
                "mutation(invalidates: [list_parcels]) mark_delivered(id: str) to Result[str] {}",
                "mutation set_done(id: str) to Result[str] {}"
            ),
            ["mark_delivered", "invalidates:[list_parcels]"]
        );
    }

    #[test]
    fn vuv_forbidden_terms_ignore_comments() {
        let forbidden = ["radius=\"none\"".to_string()];
        assert_eq!(
            vuv_forbidden_present(&forbidden, "button(radius=\"none\")"),
            ["radius=\"none\""]
        );
        assert!(vuv_forbidden_present(&forbidden, "// was radius=\"none\"\nbutton()").is_empty());
    }

    #[test]
    fn vuv_matching_ignores_whitespace_and_respects_attribute_boundaries() {
        let f = |list: &[&str], code: &str| {
            let list: Vec<String> = list.iter().map(|s| s.to_string()).collect();
            vuv_forbidden_present(&list, code)
        };
        // Spacing does not hide a forbidden construct.
        assert_eq!(
            f(&["radius=\"none\""], "button(radius = \"none\")"),
            ["radius=\"none\""]
        );
        assert_eq!(f(&["fn() {}"], "on_click={fn(){}}"), ["fn() {}"]);
        assert_eq!(f(&["fn() {}"], "on_click={fn() {\n }}"), ["fn() {}"]);
        assert_eq!(f(&["in tasks {"], "for task in tasks{"), ["in tasks {"]);
        assert!(f(&["in tasks {"], "for task in tasks key=task {").is_empty());
        // ...but word gaps still count, and a name inside a longer name does not match.
        assert!(f(&["in tasks {"], "for t in my_tasks {").is_empty());
        assert!(
            f(
                &["bg=\"white\""],
                "panel(hover_bg=\"white\", bg=\"zinc.950\")"
            )
            .is_empty()
        );
        assert!(f(&["select("], "multi_select(x)").is_empty());
        assert!(f(&["\"9px\""], "text(size=\"19px\")").is_empty());
        assert_eq!(f(&["\"9px\""], "text(size=\"9px\")"), ["\"9px\""]);
        // An escaped quote does not end the string, so `//` inside it is not a comment.
        assert_eq!(
            f(
                &["radius=\"none\""],
                "text() { \"a \\\"//\" } button(radius=\"none\")"
            ),
            ["radius=\"none\""]
        );
        // Required pairs: whitespace-insensitive, and only at an attribute boundary.
        let prompt = "Set `bg=\"zinc.950\"` on the panel.";
        let reference = "panel(bg=\"zinc.950\")";
        assert!(vuv_missing_requirements(prompt, reference, "panel(bg = \"zinc.950\")").is_empty());
        assert_eq!(
            vuv_missing_requirements(prompt, reference, "panel(hover_bg=\"zinc.950\")"),
            ["bg=\"zinc.950\""]
        );
        // A quoted value keeps its inner spaces.
        let prompt = "Name it `aria_label=\"Delete cache\"`.";
        let reference = "button(aria_label=\"Delete cache\")";
        assert!(vuv_missing_requirements(prompt, reference, reference).is_empty());
    }

    fn read_vuv_items(rel: &str) -> Vec<VuvBenchItem> {
        load_vuv_items(&repo_root().join(rel)).unwrap()
    }

    #[test]
    fn vuv_bench_forbidden_sidecar_covers_exactly_the_repair_items() {
        let sidecar: BTreeMap<String, Vec<String>> = serde_json::from_str(
            &std::fs::read_to_string(repo_root().join("mens/data/vuv_v2_bench/forbidden.v1.json"))
                .unwrap(),
        )
        .unwrap();
        let repair: Vec<String> = read_vuv_items("mens/data/vuv_v2_bench/items.v1.jsonl")
            .into_iter()
            .filter(|i| i.family.starts_with("vuv_repair_"))
            .map(|i| i.id)
            .collect();
        assert_eq!(sidecar.keys().cloned().collect::<Vec<_>>(), repair);
        // Lists too broad to name one defect: they fail unrelated correct answers.
        for (id, list) in &sidecar {
            for f in list {
                assert!(
                    ![
                        "9px",
                        "\"#",
                        "value=\"",
                        "TODO",
                        "px\"",
                        "width=\"",
                        "height=\"",
                        "sky."
                    ]
                    .contains(&f.as_str()),
                    "{id}: overly broad `{f}`"
                );
            }
        }
        // A correct fix may size or colour things another way than the defect did.
        let ok = |id: &str, code: &str| {
            let list = &sidecar[id];
            assert!(vuv_forbidden_present(list, code).is_empty(), "{id}: {code}");
        };
        ok("vuv_fix_style_49", "text(color=\"sky.300\")");
        ok(
            "vuv_fix_style_56",
            "area_chart(fill_parent=true, width=\"100%\", height=\"auto\")",
        );
        ok("vuv_fix_style_53", "text(size=\"19px\")");
        assert_eq!(
            vuv_forbidden_present(&sidecar["vuv_fix_style_56"], "sparkline(w=\"320px\")"),
            ["w=\"320px\""]
        );
    }

    #[test]
    fn vuv_bench_references_satisfy_their_own_requirements() {
        for rel in [
            "mens/data/vuv_v2_bench/items.v1.jsonl",
            "mens/data/vuv_v2_heldout/items.v1.jsonl",
        ] {
            for item in read_vuv_items(rel) {
                let missing =
                    vuv_missing_requirements(&item.prompt, &item.reference, &item.reference);
                assert!(missing.is_empty(), "{}: {missing:?}", item.id);
                let present = vuv_forbidden_present(&item.forbidden, &item.reference);
                assert!(present.is_empty(), "{}: {present:?}", item.id);
                if item.family.starts_with("vuv_repair_") {
                    assert!(
                        !item.forbidden.is_empty(),
                        "{} has no forbidden list",
                        item.id
                    );
                }
                // `bind=` writes `e.target.value`, which a switch (a `<button>`) lacks, so
                // a bound switch that also toggles on click is broken at runtime.
                for line in item.reference.lines().filter(|l| l.contains("switch(")) {
                    assert!(!line.contains("bind="), "{}: bound switch: {line}", item.id);
                }
            }
        }
    }

    #[test]
    fn vuv_fix_style_50_still_passes_the_memorized_dpo_answer_known_limit() {
        let item = read_vuv_items("mens/data/vuv_v2_bench/items.v1.jsonl")
            .into_iter()
            .find(|i| i.id == "vuv_fix_style_50")
            .unwrap();
        assert!(!item.forbidden.is_empty(), "sidecar list not loaded");
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("items.v1.jsonl");
        std::fs::write(&path, serde_json::to_string(&item).unwrap()).unwrap();
        // Assistant text of training row `v11_dpo_tokens_low_contrast_pair.vox`
        // (mens/data/mix_sources/v11_vox_lang_vuv2.jsonl), which answers this item word for word.
        let memorized = "component ContrastCheckedTokenPanel() {\n    state active: bool = true\n    view: card(surface=\"slate\", pad=\"4\") {\n        text() { \"Token contrast meets WCAG threshold\" }\n        button(radius=\"md\", on_click={fn() { active = not active }}) { \"Verify\" }\n    }\n}";
        let report = run_vuv_v2_bench_with_infer(&path, "x", 8, 42, false, None, &mut |_| {
            Ok(json!({ "generated_text": format!("```vox\n{memorized}\n```") }).to_string())
        })
        .unwrap();
        // Known limit: the frozen prompt names only `surface="slate"`, which the memorized
        // answer has, and its fix ("a dark ink token") names no token. The answer simply
        // omits a background, and a forbidden list can reject what is present, not what
        // is absent, so it passes. A frozen prompt cannot be reworded to close this.
        assert!(report.items[0].passed, "{}", report.items[0].reason);
        // A cream-on-white answer is still rejected.
        let white = memorized.replace("pad=\"4\"", "bg = \"white\", pad=\"4\"");
        let report = run_vuv_v2_bench_with_infer(&path, "x", 8, 42, false, None, &mut |_| {
            Ok(json!({ "generated_text": format!("```vox\n{white}\n```") }).to_string())
        })
        .unwrap();
        assert!(!report.items[0].passed, "white background passed");
        assert!(
            report.items[0].reason.starts_with("forbidden"),
            "{}",
            report.items[0].reason
        );
        assert_eq!(report.inputs["scorer"], "compile+named-terms+forbidden-v3");
        let oracle = run_vuv_v2_bench_with_infer(&path, "x", 8, 42, false, None, &mut |_| {
            Ok(json!({ "generated_text": format!("```vox\n{}\n```", item.reference) }).to_string())
        })
        .unwrap();
        assert!(oracle.items[0].passed, "{}", oracle.items[0].reason);
    }

    #[test]
    fn vuv_items_flag_resolves_like_the_default_and_only_for_vuv() {
        let args = |spoke: &str, items: &str| EvalSpokeArgs {
            spoke: spoke.into(),
            base_model: None,
            adapter: None,
            no_prefix_cache: false,
            resume: false,
            out: Some(std::env::temp_dir().join("vox-eval-spoke-vuv-items-test.json")),
            max_tokens: 8,
            limit: Some(1),
            seed: 42,
            endpoint: None,
            endpoint_model: None,
            vuv_items: Some(PathBuf::from(items)),
        };
        let err = run_eval_spoke_cli(args("salvage", "mens/data/vuv_v2_heldout/items.v1.jsonl"))
            .unwrap_err();
        assert!(format!("{err:#}").contains("--vuv-items"), "{err:#}");
        let err = run_eval_spoke_cli(args("vuv_v2_bench", "mens/data/no_such/items.v1.jsonl"))
            .unwrap_err();
        assert!(format!("{err:#}").contains("dataset not found"), "{err:#}");
    }

    #[test]
    fn vuv_items_other_than_the_bench_get_their_own_report_and_checkpoint() {
        let args = EvalSpokeArgs {
            spoke: "vuv_v2_bench".into(),
            base_model: None,
            adapter: Some(PathBuf::from("runs/adapter")),
            no_prefix_cache: false,
            resume: true,
            out: None,
            max_tokens: 8,
            limit: None,
            seed: 42,
            endpoint: None,
            endpoint_model: None,
            vuv_items: None,
        };
        let suite = SpokeEvalSuite::VuvV2Bench;
        // Naming the bench file itself is the same run as the default.
        let bench = resolve_vuv_items(Some(Path::new("mens/data/vuv_v2_bench/items.v1.jsonl")));
        assert_eq!(bench.unwrap(), None);
        let heldout = resolve_vuv_items(Some(Path::new("mens/data/vuv_v2_heldout/items.v1.jsonl")))
            .unwrap()
            .unwrap();
        let default_out = default_report_path(&args, suite, None);
        let heldout_out = default_report_path(&args, suite, Some(&heldout));
        assert_eq!(
            default_out,
            PathBuf::from("runs/adapter/suite_report.vuv_v2_bench.json")
        );
        assert_ne!(heldout_out, default_out);
        assert!(
            heldout_out.to_string_lossy().contains("vuv_v2_heldout"),
            "{}",
            heldout_out.display()
        );
        let model = json!("m");
        assert_ne!(
            checkpoint_inputs(suite, &model, &args, None),
            checkpoint_inputs(suite, &model, &args, Some(&heldout))
        );
    }

    #[test]
    fn vuv_heldout_items_cover_every_family_and_reuse_no_bench_prompt() {
        let read = |rel: &str| -> Vec<vox_corpus::corpus::v11_heldout_suites::VuvV2BenchItem> {
            let raw = std::fs::read_to_string(repo_root().join(rel)).unwrap();
            raw.lines()
                .filter(|l| !l.trim().is_empty())
                .map(|l| serde_json::from_str(l).unwrap())
                .collect()
        };
        // Both files are .gitignore exceptions (`!mens/data/vuv_v2_*/*.v1.jsonl`), so they can
        // be committed; this test needs them on disk.
        let bench = read("mens/data/vuv_v2_bench/items.v1.jsonl");
        let heldout = read("mens/data/vuv_v2_heldout/items.v1.jsonl");
        assert_eq!(heldout.len(), 24);
        for family in bench.iter().map(|b| &b.family) {
            assert_eq!(
                heldout.iter().filter(|h| &h.family == family).count(),
                3,
                "{family}"
            );
        }
        // Ids number 01..03 within each family, named like the bench's (`vuv_fix_style_49`
        // -> `vuv_heldout_fix_style_01`).
        for family in bench.iter().map(|b| &b.family) {
            let first = bench.iter().find(|b| &b.family == family).unwrap();
            let short = first
                .id
                .trim_start_matches("vuv_")
                .rsplit_once('_')
                .unwrap()
                .0;
            let mut ids: Vec<&str> = heldout
                .iter()
                .filter(|h| &h.family == family)
                .map(|h| h.id.as_str())
                .collect();
            ids.sort_unstable();
            let want: Vec<String> = (1..=3)
                .map(|n| format!("vuv_heldout_{short}_0{n}"))
                .collect();
            assert_eq!(ids, want, "{family}");
        }
        // A repair names its defect, and its reference is free of it. Whether the defect
        // class is untrained (its `expected_error_code` vs `examples/forbidden/` and the
        // bench repairs) is checked where the validators live: vox-codegen's
        // `vuv_v2_heldout_oracle_test`.
        for item in read_vuv_items("mens/data/vuv_v2_heldout/items.v1.jsonl") {
            let repair = item.family.starts_with("vuv_repair_");
            assert_eq!(repair, !item.forbidden.is_empty(), "{}", item.id);
            let present = vuv_forbidden_present(&item.forbidden, &item.reference);
            assert!(present.is_empty(), "{}: {present:?}", item.id);
        }
        // Same prompt style and size as the bench family: length within 15% of the family
        // mean, graded-term count (the scorer's extraction) within 1 of it.
        let graded = |p: &str, r: &str| vuv_missing_requirements(p, r, "").len() as f64;
        let mut off = Vec::new();
        let mut families: Vec<&String> = bench.iter().map(|b| &b.family).collect();
        families.dedup();
        for family in families {
            let fam: Vec<_> = bench.iter().filter(|b| &b.family == family).collect();
            let n = fam.len() as f64;
            let mean_len = fam.iter().map(|b| b.prompt.len() as f64).sum::<f64>() / n;
            let mean_terms = fam
                .iter()
                .map(|b| graded(&b.prompt, &b.reference))
                .sum::<f64>()
                / n;
            for item in heldout.iter().filter(|h| &h.family == family) {
                let len = item.prompt.len() as f64;
                if (len - mean_len).abs() > 0.15 * mean_len {
                    off.push(format!("{}: length {len} vs mean {mean_len:.0}", item.id));
                }
                let terms = graded(&item.prompt, &item.reference);
                if (terms - mean_terms).abs() > 1.0 {
                    off.push(format!(
                        "{}: {terms} terms vs mean {mean_terms:.1}",
                        item.id
                    ));
                }
            }
        }
        assert!(
            off.is_empty(),
            "prompt size off the bench family:\n{}",
            off.join("\n")
        );
        for item in &heldout {
            assert!(
                item.id.starts_with("vuv_heldout_") && !item.training_eligible,
                "{}",
                item.id
            );
            assert!(bench.iter().all(|b| b.prompt != item.prompt), "{}", item.id);
            let missing = vuv_missing_requirements(&item.prompt, &item.reference, &item.reference);
            assert!(missing.is_empty(), "{}: {missing:?}", item.id);
            let receipt =
                vox_corpus::corpus::corpus_readiness::verify_vox_admission(&item.reference);
            assert!(receipt.passed, "{}: {:?}", item.id, receipt.diagnostics);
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
        let prompt = format_rust_bench_user(&item);
        assert!(prompt.ends_with("```rust\npub fn inc(x: i32) -> i32\n```"));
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

    #[test]
    fn v118_suites_parse_and_name_the_reports_the_relative_gate_pairs() {
        for id in V118_SUITES {
            let suite = SpokeEvalSuite::parse(id).unwrap();
            assert_eq!(suite, SpokeEvalSuite::V118(id));
            assert_eq!(
                suite.default_report_filename(),
                format!("suite_report.{id}.json")
            );
            assert!(
                repo_root()
                    .join(format!("mens/data/v118_powered/{id}.v1.jsonl"))
                    .is_file()
            );
        }
        // A base-model run must name its `.base.json` output.
        let err = run_eval_spoke_cli(EvalSpokeArgs {
            spoke: "rust_powered_105".to_string(),
            base_model: Some("Qwen/Qwen3.5-4B".to_string()),
            adapter: None,
            no_prefix_cache: false,
            resume: false,
            out: None,
            max_tokens: 8,
            limit: None,
            seed: 42,
            endpoint: None,
            endpoint_model: None,
            vuv_items: None,
        })
        .unwrap_err();
        assert!(err.to_string().contains(".base.json"), "{err}");
    }

    #[test]
    fn humaneval_vox_control_runs_the_reference_tests() {
        let raw = std::fs::read_to_string(
            repo_root().join("mens/data/v118_powered/humaneval_vox_control.v1.jsonl"),
        )
        .unwrap();
        let items: Vec<HumanEvalVoxItem> = raw
            .lines()
            .filter(|l| !l.trim().is_empty())
            .map(|l| serde_json::from_str(l).unwrap())
            .collect();
        assert_eq!(items.len(), 48);
        for item in &items {
            assert_eq!(
                humaneval_vox_failure(&item.reference, &item.reference),
                None,
                "{}",
                item.id
            );
        }
        let gcd = &items
            .iter()
            .find(|i| i.id == "v118_hevox_math_001")
            .unwrap()
            .reference;
        let wrong = "fn hevox_gcd(a: int, b: int) to int {\n    return a\n}";
        assert!(
            humaneval_vox_failure(wrong, gcd).is_some(),
            "a wrong body passes"
        );
    }

    #[test]
    fn v118_runner_labels_the_suite_and_records_receipt_inputs() {
        let path = repo_root().join("mens/data/v118_powered/vuv_v2_sealed_confirm.v1.jsonl");
        let r = run_v118_suite_with_infer(
            "vuv_v2_sealed_confirm",
            &path,
            "x",
            8,
            42,
            false,
            Some(4),
            &mut |_| Ok(json!({"generated_text": "<think>never closed"}).to_string()),
        )
        .unwrap();
        assert_eq!(r.suite, "vuv_v2_sealed_confirm");
        assert_eq!(r.passed, 0);
        assert_eq!(r.inputs["n_infra_errors"], "0");
        assert_eq!(r.inputs["n_cheated"], "0");
        assert_eq!(r.inputs["n_format_leakage"], "4");
        assert_eq!(r.inputs["n_tool_hallucination"], "0");
    }
}
