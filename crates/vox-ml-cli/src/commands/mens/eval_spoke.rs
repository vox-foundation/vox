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
    VuvV2Heldout,
    VoxArchRustBench,
    PolyglotUiInteropBench,
    SpeechToCode,
    /// A frozen `mens/data/v118_powered` suite (id from [`V118_SUITES`]), paired by the relative gate.
    V118(&'static str),
}

/// The frozen v11.8+ powered, sealed-confirm and control suites (`contracts/eval/heldout-digests.v2.json`).
/// `swe_bench_vox_seed` is mined from git history and is not digest-frozen.
pub const V118_SUITES: [&str; 20] = [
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
    "oratio_powered_105",
    "oratio_sealed_confirm",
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
            "vuv_v2_heldout" | "vuv-v2-heldout" => Ok(Self::VuvV2Heldout),
            "vox_arch_rust_bench" | "vox-arch-rust-bench" | "vox_arch" | "vox-arch" => {
                Ok(Self::VoxArchRustBench)
            }
            "polyglot_ui_interop_bench"
            | "polyglot-ui-interop-bench"
            | "ui_interop"
            | "ui-interop" => Ok(Self::PolyglotUiInteropBench),
            "speech_to_code" | "speech-to-code" | "oratio" => Ok(Self::SpeechToCode),
            other => bail!(
                "unknown eval-spoke suite '{other}' (expected one of: agent_episodes, rust_bench, salvage, skill_dispatch, patch_edit, injection_resist, condense, vox_native, harness_combined, harness_v98_and_cv_repair, vuv_v2_bench, vuv_v2_heldout, vox_arch_rust_bench, polyglot_ui_interop_bench, speech_to_code, oratio, rust, harness, tool-selection, argument-generation, or a v118 suite: {})",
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
            Self::VuvV2Heldout => "vuv_v2_heldout",
            Self::VoxArchRustBench => "vox_arch_rust_bench",
            Self::PolyglotUiInteropBench => "polyglot_ui_interop_bench",
            Self::SpeechToCode => "speech_to_code",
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
pub(crate) fn build_engine_wrapped_request(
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
pub(crate) fn extract_generic_fenced_code(raw: &str) -> String {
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

#[cfg_attr(not(feature = "gpu"), allow(unused_imports))]
pub use super::eval_vuv_scorer::run_vuv_v2_bench_with_infer;
#[cfg_attr(not(feature = "gpu"), allow(unused_imports))]
use super::eval_vuv_scorer::{
    VUV_BENCH_ITEMS, VUV_HELDOUT_ITEMS, resolve_dataset_path, resolve_vuv_items,
    run_vuv_v2_suite_with_infer,
};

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

fn strip_json_fence(raw: &str) -> &str {
    let t = raw.trim();
    if let Some(rest) = t.strip_prefix("```json").or_else(|| t.strip_prefix("```")) {
        let body = rest.trim_start();
        if let Some(end) = body.rfind("```") {
            return body[..end].trim();
        }
        return body.trim();
    }
    t
}

/// Evaluate `oratio_powered_105`, `oratio_sealed_confirm`, or `speech_to_code`:
/// scores both `asr_cli_json_refine` (JSON contract + protected tokens + hallucination guard)
/// and `speech_to_vox_code` (`verify_vox_admission_hir` + zero blocking VUV v2 WebIR errors +
/// zero React/JSX + required symbols).
pub fn run_oratio_suite_with_infer(
    suite_name: &str,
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
    let mut rows = Vec::new();
    for (idx, line) in raw
        .lines()
        .enumerate()
        .filter(|(_, l)| !l.trim().is_empty())
    {
        let item: Value = serde_json::from_str(line)
            .with_context(|| format!("parsing line {} in {}", idx + 1, items_path.display()))?;
        if item.get("training_eligible").and_then(Value::as_bool) != Some(false) {
            bail!(
                "held-out oratio item line {} missing training_eligible=false",
                idx + 1
            );
        }
        rows.push(item);
    }
    if let Some(n) = limit {
        rows.truncate(n);
    }

    let vox_system = vox_corpus::training::generate_training_system_prompt();
    let mut suite_items = Vec::with_capacity(rows.len());
    for item in &rows {
        let id = item["id"].as_str().unwrap_or("unknown").to_string();
        let group = item["group"].as_str().unwrap_or("unknown").to_string();
        let prompt = item["prompt"].as_str().unwrap_or_default();
        let reason = match group.as_str() {
            "asr_cli_json_refine" => {
                let sys = item["system_prompt"]
                    .as_str()
                    .unwrap_or("You correct ASR transcripts. Output JSON only; booleans lowercase; confidence between 0 and 1 inclusive.");
                let resp = infer(&build_engine_wrapped_request(
                    prompt,
                    sys,
                    max_tokens,
                    seed,
                    no_prefix_cache,
                ))?;
                let generated = extract_generated_text(&resp);
                let body = generated.rsplit("</think>").next().unwrap_or(&generated);
                let raw_text = item["raw_text"].as_str().unwrap_or_default();
                let expected = item["expected_text"].as_str().unwrap_or_default();
                let expect_keep = item["keep_original"].as_bool().unwrap_or(false);
                let cleaned = strip_json_fence(body);
                if cleaned.len() > raw_text.len() * 6 + 200 {
                    "hallucination_guard: output exceeded length cap".to_string()
                } else {
                    match serde_json::from_str::<Value>(cleaned) {
                        Err(e) => format!("invalid JSON: {e}"),
                        Ok(v) => {
                            let mut errs = Vec::new();
                            let conf_ok = v
                                .get("confidence")
                                .and_then(Value::as_f64)
                                .is_some_and(|c| c.is_finite() && (0.0..=1.0).contains(&c));
                            if !conf_ok {
                                errs.push("confidence missing or outside [0,1]".to_string());
                            }
                            if !v.get("changes").is_some_and(Value::is_array) {
                                errs.push("changes must be array".to_string());
                            }
                            let keep = v.get("keep_original").and_then(Value::as_bool);
                            let Some(keep_b) = keep else {
                                errs.push("keep_original must be bool".to_string());
                                suite_items.push(vox_eval::suite_report::SuiteItem {
                                    id,
                                    group,
                                    passed: false,
                                    reason: errs.join("; "),
                                });
                                continue;
                            };
                            let corrected = v
                                .get("corrected_text")
                                .and_then(Value::as_str)
                                .unwrap_or_default()
                                .trim();
                            if corrected.len() > raw_text.len() * 3 + 20 {
                                errs.push(
                                    "hallucination_guard: corrected_text exceeded length cap"
                                        .to_string(),
                                );
                            }
                            if keep_b != expect_keep {
                                errs.push(format!(
                                    "keep_original={keep_b} != expected {expect_keep}"
                                ));
                            }
                            if corrected.split_whitespace().collect::<Vec<_>>()
                                != expected.split_whitespace().collect::<Vec<_>>()
                            {
                                errs.push(format!(
                                    "corrected_text `{corrected}` != expected `{expected}`"
                                ));
                            }
                            if let Some(prots) = item["protected_tokens"].as_array() {
                                for tok in prots.iter().filter_map(Value::as_str) {
                                    if !corrected.contains(tok) {
                                        errs.push(format!("missing protected token `{tok}`"));
                                    }
                                }
                            }
                            errs.join("; ")
                        }
                    }
                }
            }
            "speech_to_vox_code" => {
                let resp = infer(&build_engine_wrapped_request(
                    prompt,
                    &vox_system,
                    max_tokens,
                    seed,
                    no_prefix_cache,
                ))?;
                let code = extract_generic_fenced_code(&extract_generated_text(&resp));
                let mut errs =
                    vox_corpus::corpus::corpus_readiness::check_vox_react_jsx_contamination(&code);
                if errs.is_empty() {
                    match vox_corpus::corpus::corpus_readiness::verify_vox_admission_hir(&code) {
                        Err(r) => errs.push(format!("{}: {}", r.stage, r.diagnostics.join("; "))),
                        Ok(hir) => {
                            let (web_ir, _) =
                                vox_codegen::web_ir::lower::lower_hir_to_web_ir_with_summary(&hir);
                            let (diags, _) =
                                vox_codegen::web_ir::validate::validate_web_ir_with_metrics(
                                    &web_ir,
                                );
                            for d in diags.iter().filter(|d| {
                                !vox_codegen::web_ir::validate::is_advisory_diagnostic(d)
                            }) {
                                errs.push(format!("{}: {}", d.code, d.message));
                            }
                        }
                    }
                }
                if let Some(reqs) = item["required_patterns"].as_array() {
                    for pat in reqs.iter().filter_map(Value::as_str) {
                        if !code.contains(pat) {
                            errs.push(format!("missing required `{pat}`"));
                        }
                    }
                }
                errs.join("; ")
            }
            other => format!("unknown oratio group `{other}`"),
        };
        suite_items.push(vox_eval::suite_report::SuiteItem {
            id,
            group,
            passed: reason.is_empty(),
            reason,
        });
    }

    let mut inputs = BTreeMap::new();
    inputs.insert("items".to_string(), items_path.display().to_string());
    inputs.insert("scorer".to_string(), "oratio-json+vox-hir-v1".to_string());
    inputs.insert("prompt".to_string(), "training-chatml".to_string());
    Ok(vox_eval::suite_report::SuiteReport::from_episode_scores(
        suite_name,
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
            _ if id.starts_with("oratio_") => {
                run_oratio_suite_with_infer(id, path, subj, mt, sd, npc, limit, &mut observe)?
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

/// Report path when `--out` is not given: next to the adapter, else under
/// `mens/runs/eval_spoke`. `vuv_v2_heldout` writes `suite_report.vuv_v2_heldout.json`,
/// and any other non-bench `--vuv-items` file is named in the file name
/// (`suite_report.vuv_v2_bench.<dir>.<stem>.json`), so it never overwrites or resumes
/// the bench's report.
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
        Some(items) if items.ends_with(VUV_HELDOUT_ITEMS) => {
            "suite_report.vuv_v2_heldout.json".to_string()
        }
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
    let default_vuv_rel = match suite {
        SpokeEvalSuite::VuvV2Heldout => VUV_HELDOUT_ITEMS,
        _ => VUV_BENCH_ITEMS,
    };
    let vuv_items = match &args.vuv_items {
        Some(p)
            if !matches!(
                suite,
                SpokeEvalSuite::VuvV2Bench | SpokeEvalSuite::VuvV2Heldout
            ) =>
        {
            bail!(
                "--vuv-items {} only applies to vuv_v2_bench or vuv_v2_heldout, not {}",
                p.display(),
                suite.canonical_name()
            )
        }
        p => resolve_vuv_items(p.as_deref(), default_vuv_rel)?,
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
                            None => resolve_dataset_path(VUV_BENCH_ITEMS)?,
                        };
                        run_vuv_v2_suite_with_infer(
                            suite.canonical_name(),
                            &items_path,
                            &subject,
                            args.max_tokens,
                            args.seed,
                            args.no_prefix_cache,
                            args.limit,
                            &mut infer,
                        )
                    }
                    SpokeEvalSuite::VuvV2Heldout => {
                        let items_path = match &vuv_items {
                            Some(p) => p.clone(),
                            None => resolve_dataset_path(VUV_HELDOUT_ITEMS)?,
                        };
                        run_vuv_v2_suite_with_infer(
                            suite.canonical_name(),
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
                    SpokeEvalSuite::SpeechToCode => {
                        let items_path = resolve_dataset_path(&format!(
                            "{}/oratio_powered_105.v1.jsonl",
                            vox_corpus::corpus::v118_powered_suites::V118_POWERED_DIR
                        ))?;
                        run_oratio_suite_with_infer(
                            suite.canonical_name(),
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
        crate::commands::mens::ensure_v118_suites()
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
        // Naming the active suite's default file is the same run as the default.
        let bench = resolve_vuv_items(
            Some(Path::new("mens/data/vuv_v2_bench/items.v1.jsonl")),
            VUV_BENCH_ITEMS,
        );
        assert_eq!(bench.unwrap(), None);
        let heldout_default = resolve_vuv_items(
            Some(Path::new("mens/data/vuv_v2_heldout/items.v1.jsonl")),
            VUV_HELDOUT_ITEMS,
        );
        assert_eq!(heldout_default.unwrap(), None);
        let heldout = resolve_vuv_items(
            Some(Path::new("mens/data/vuv_v2_heldout/items.v1.jsonl")),
            VUV_BENCH_ITEMS,
        )
        .unwrap()
        .unwrap();
        let default_out = default_report_path(&args, suite, None);
        let heldout_out = default_report_path(&args, suite, Some(&heldout));
        assert_eq!(
            default_out,
            PathBuf::from("runs/adapter/suite_report.vuv_v2_bench.json")
        );
        assert_eq!(
            heldout_out,
            PathBuf::from("runs/adapter/suite_report.vuv_v2_heldout.json")
        );
        assert_eq!(
            default_report_path(&args, SpokeEvalSuite::VuvV2Heldout, None),
            PathBuf::from("runs/adapter/suite_report.vuv_v2_heldout.json")
        );
        assert_ne!(heldout_out, default_out);
        let model = json!("m");
        assert_ne!(
            checkpoint_inputs(suite, &model, &args, None),
            checkpoint_inputs(suite, &model, &args, Some(&heldout))
        );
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
            SpokeEvalSuite::parse("vuv_v2_heldout").unwrap(),
            SpokeEvalSuite::VuvV2Heldout
        );
        assert_eq!(
            SpokeEvalSuite::parse("vuv-v2-heldout").unwrap(),
            SpokeEvalSuite::VuvV2Heldout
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
            SpokeEvalSuite::parse("oratio").unwrap(),
            SpokeEvalSuite::SpeechToCode
        );
        assert_eq!(
            SpokeEvalSuite::parse("speech_to_code").unwrap(),
            SpokeEvalSuite::SpeechToCode
        );
        assert_eq!(
            SpokeEvalSuite::parse("harness_v98_and_cv_repair").unwrap(),
            SpokeEvalSuite::HarnessCombined
        );
        assert!(SpokeEvalSuite::parse("unknown_spoke").is_err());
    }

    #[test]
    fn oratio_suite_scores_references_100_pct_and_rejects_broken_outputs() {
        let suites = vox_corpus::corpus::v118_powered_suites::build_all_v118_suites();
        for suite in ["oratio_powered_105", "oratio_sealed_confirm"] {
            let tmp = tempfile::tempdir().unwrap();
            let path = tmp.path().join(format!("{suite}.v1.jsonl"));
            let rows = &suites[suite].1;
            let body: String = rows
                .iter()
                .map(|r| serde_json::to_string(r).unwrap() + "\n")
                .collect();
            std::fs::write(&path, body).unwrap();
            let ok = run_oratio_suite_with_infer(
                suite,
                &path,
                "oracle",
                512,
                42,
                false,
                None,
                &mut |req| {
                    let v: Value = serde_json::from_str(req)?;
                    let prompt = v["prompt"].as_str().unwrap_or_default();
                    let row = rows
                        .iter()
                        .find(|r| r["prompt"].as_str() == Some(prompt))
                        .expect("matching prompt");
                    Ok(json!({ "generated_text": row["reference"] }).to_string())
                },
            )
            .unwrap();
            assert_eq!(
                ok.passed,
                rows.len(),
                "{suite} failed: {:?}",
                ok.items
                    .iter()
                    .filter(|i| !i.passed)
                    .take(3)
                    .collect::<Vec<_>>()
            );

            let bad = run_oratio_suite_with_infer(
                suite,
                &path,
                "broken",
                512,
                42,
                false,
                Some(6),
                &mut |_| Ok(json!({ "generated_text": "not json or code" }).to_string()),
            )
            .unwrap();
            assert_eq!(bad.passed, 0);
        }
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
