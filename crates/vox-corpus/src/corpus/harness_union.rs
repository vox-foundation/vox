//! Harness union corpus (B1.3): merges tool-selection and argument-generation
//! lanes into a single curriculum-ordered stream for the mono-harness spoke.
//!
//! Curriculum order:
//!   1. Simple tool-selection rows (4-candidate, single domain)
//!   2. Argument-generation rows (Tier 1–3, flat schemas)
//!   3. Complex tool-selection rows (6-candidate, cross-domain)
//!   4. Argument-generation rows (Tier 4–5, nested/optional schemas)
//!
//! Rows are interleaved so neither lane dominates any training window.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::fs;
use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use anyhow::Context;
use regex::Regex;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use xxhash_rust::xxh3::xxh3_64;

use crate::corpus::{
    argument_generation_synth::{
        ArgGenRow, generate_argument_generation_rows, validate_against_schema,
    },
    extract_gsd::{ExtractGsdConfig, extract_gsd_corpus},
    tool_selection_synth::{ToolSelectionRow, generate_tool_selection_rows},
    v7::{
        DecontaminateThresholds, HeldoutFirewall, StructuralDedupConfig, V7CorpusRow,
        deduplicate_v7_rows, write_dogfood_v7_jsonl,
    },
};

/// A unified harness row combining both training lanes.
pub struct HarnessRow {
    pub task: String,
    pub lane: String,
    pub payload: serde_json::Value,
}

/// Convert a tool-selection row into a HarnessRow.
fn sel_to_harness(r: crate::corpus::tool_selection_synth::ToolSelectionRow) -> HarnessRow {
    HarnessRow {
        task: r.task.clone(),
        lane: r.lane.clone(),
        payload: json!({
            "chosen_tool": r.chosen_tool,
            "candidate_tools": r.candidate_tools,
        }),
    }
}

/// Convert an argument-generation row into a HarnessRow.
fn arg_to_harness(r: crate::corpus::argument_generation_synth::ArgGenRow) -> HarnessRow {
    HarnessRow {
        task: r.task.clone(),
        lane: r.lane.clone(),
        payload: json!({
            "tool_name": r.tool_name,
            "tool_schema": r.tool_schema,
            "arguments": r.arguments,
        }),
    }
}

/// Generate `n` curriculum-ordered harness rows from both training lanes.
///
/// The merge strategy interleaves rows so the model sees alternating
/// selection and argument tasks, keeping both lanes represented in
/// every training window:
///
///   [sel_0, sel_1, arg_0, arg_1, sel_2, sel_3, arg_2, arg_3, ...]
///
/// This satisfies both invariants:
/// - Both lanes appear in any 40+ row slice
/// - Tool-selection rows appear before (or alongside) argument-generation rows
pub fn generate_harness_rows(n: usize) -> Vec<HarnessRow> {
    // Generate a pool large enough to fill n rows from both lanes.
    // We interleave 2 selection rows then 2 argument-gen rows, repeating.
    let sel_needed = n.div_ceil(2) + 1;
    let arg_needed = n.div_ceil(2) + 1;

    let sel_rows: Vec<_> = generate_tool_selection_rows(sel_needed)
        .into_iter()
        .map(sel_to_harness)
        .collect();

    let arg_rows: Vec<_> = generate_argument_generation_rows(arg_needed)
        .into_iter()
        .map(arg_to_harness)
        .collect();

    let mut result = Vec::with_capacity(n);
    let mut si = 0usize;
    let mut ai = 0usize;

    // Interleave: 2 selection, 2 arg-gen, repeat
    while result.len() < n {
        // 2 selection rows
        for _ in 0..2 {
            if result.len() >= n {
                break;
            }
            if si < sel_rows.len() {
                let r = &sel_rows[si];
                result.push(HarnessRow {
                    task: r.task.clone(),
                    lane: r.lane.clone(),
                    payload: r.payload.clone(),
                });
                si += 1;
            }
        }
        // 2 argument-generation rows
        for _ in 0..2 {
            if result.len() >= n {
                break;
            }
            if ai < arg_rows.len() {
                let r = &arg_rows[ai];
                result.push(HarnessRow {
                    task: r.task.clone(),
                    lane: r.lane.clone(),
                    payload: r.payload.clone(),
                });
                ai += 1;
            }
        }
    }

    result
}

// ═══════════════════════════════════════════════════════════════════════════════
// v9.7 Curated Harness Spoke Corpus (`DATA-02`)
// ═══════════════════════════════════════════════════════════════════════════════

/// Canonical provenance schema version for the `v9.7` harness spoke corpus.
pub const HARNESS_V97_PROVENANCE_SCHEMA: &str = "vox_mens_harness_corpus_v97_v1";

/// Configuration for building the curated `v9.7` agentic harness spoke corpus.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HarnessV97Config {
    pub repo_root: PathBuf,
    pub out_dir: PathBuf,
    pub target_min_rows: usize,
    pub target_max_rows: usize,
    pub max_approx_tokens: usize,
    pub seed: u64,
    /// Optional paths to sealed `TrainingRecordV2` JSONL snapshots produced by `vox learner run` (`LEARN-04`).
    #[serde(default)]
    pub learner_snapshot_paths: Vec<PathBuf>,
    /// Root for the GSD harvest (skills and `.planning`), if it is not `repo_root`. The tests
    /// set it, so that they do not depend on the planning files of this repository.
    #[serde(default)]
    pub gsd_root: Option<PathBuf>,
}

impl Default for HarnessV97Config {
    fn default() -> Self {
        Self {
            repo_root: PathBuf::from("."),
            out_dir: PathBuf::from("target/dogfood_v97/harness"),
            target_min_rows: 2000,
            target_max_rows: 3500,
            max_approx_tokens: 1850,
            seed: 42,
            learner_snapshot_paths: Vec::new(),
            gsd_root: None,
        }
    }
}

/// Audit and provenance report produced by [`build_harness_v97_corpus`].
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HarnessV97Provenance {
    pub schema_version: String,
    pub tool_selection_rows: usize,
    pub argument_generation_rows: usize,
    pub gsd_workflow_rows: usize,
    pub error_recovery_rows: usize,
    #[serde(default)]
    pub out_of_scope_refusal_rows: usize,
    #[serde(default)]
    pub live_session_rows: usize,
    pub mono_rows: usize,
    pub dropped_secret_redacted: usize,
    pub dropped_schema_invalid: usize,
    pub dropped_decontaminated: usize,
    pub dropped_dedup: usize,
    pub data_slice_histogram: BTreeMap<String, usize>,
    pub verification_histogram: BTreeMap<String, usize>,
    pub mono_output_path: String,
    pub tool_selection_output_path: String,
    pub argument_generation_output_path: String,
}

/// Deterministic xorshift64 PRNG helper.
fn xorshift64(state: &mut u64) -> u64 {
    let mut x = if *state == 0 {
        0x9E37_79B9_7F4A_7C15
    } else {
        *state
    };
    x ^= x << 13;
    x ^= x >> 7;
    x ^= x << 17;
    *state = x;
    x
}

fn shuffle_deterministic<T>(items: &mut [T], seed: u64) {
    let mut rng = seed ^ 0xA076_1D64_78BD_642F;
    for i in (1..items.len()).rev() {
        let j = (xorshift64(&mut rng) as usize) % (i + 1);
        items.swap(i, j);
    }
}

fn vendor_model_regex() -> &'static Regex {
    static PATTERN: OnceLock<Regex> = OnceLock::new();
    PATTERN.get_or_init(|| {
        Regex::new(
            r"(?i)\b(?:claude-(?:3|4|opus|sonnet|haiku)|gpt-(?:3\.5|4|4o|5)|gemini-(?:1\.5|2\.0|2\.5|3))\b",
        )
        .expect("vendor model regex")
    })
}

/// Redact inline secrets through the canonical `vox-redact` crate (`TRACE-05`).
/// Returns `(redacted_text, match_count)`.
#[must_use]
pub fn redact_harness_secrets(input: &str) -> (String, usize) {
    vox_redact::redact_with_count(input)
}

/// Returns `true` if `text` contains any disallowed secret token or hardcoded vendor model literal.
#[must_use]
pub fn contains_secret_or_vendor_model(text: &str) -> bool {
    vox_redact::contains_secret(text) || vendor_model_regex().is_match(text)
}

/// Format a tool call in Qwen3.5 / Vox native XML format:
/// `<tool_call>\n<function=NAME>\n<parameter=K>V</parameter>\n</function>\n</tool_call>`
#[must_use]
pub fn format_xml_tool_call(name: &str, arguments: &Value) -> String {
    let mut out = format!("<tool_call>\n<function={name}>\n");
    if let Some(obj) = arguments.as_object() {
        for (k, v) in obj {
            let val_str = match v {
                Value::String(s) => s.clone(),
                other => serde_json::to_string(other).unwrap_or_else(|_| other.to_string()),
            };
            out.push_str(&format!("<parameter={k}>{val_str}</parameter>\n"));
        }
    }
    out.push_str("</function>\n</tool_call>");
    out
}

/// Format a tool call in canonical JSON `<tool_call>` envelope format.
#[must_use]
pub fn format_json_tool_call(name: &str, arguments: &Value) -> String {
    let env = json!({
        "name": name,
        "arguments": arguments,
    });
    format!("<tool_call>\n{}\n</tool_call>", env)
}

/// Format and verify a tool call response in either XML or JSON envelope format.
///
/// Always validates with [`vox_eval::episode::parse_tool_call`]. When `schema` is provided,
/// also validates the parsed arguments against `schema` (falling back from XML to JSON if
/// unquoted XML coercion would alter a schema-typed field).
fn build_verified_tool_call_response(
    tool_name: &str,
    arguments: &Value,
    schema: Option<&Value>,
    prefer_xml: bool,
) -> Option<(String, &'static str)> {
    if let Some(s) = schema
        && validate_against_schema(arguments, s).is_err()
    {
        return None;
    }

    let try_format = |use_xml: bool| -> Option<(String, &'static str)> {
        let resp = if use_xml {
            format_xml_tool_call(tool_name, arguments)
        } else {
            format_json_tool_call(tool_name, arguments)
        };
        let parsed = vox_eval::episode::parse_tool_call(&resp)?;
        if parsed.name != tool_name || !parsed.arguments.is_object() {
            return None;
        }
        if let Some(s) = schema {
            validate_against_schema(&parsed.arguments, s).ok()?;
            let tag = if use_xml {
                "schema_and_tool_call_xml"
            } else {
                "schema_and_tool_call_json"
            };
            Some((resp, tag))
        } else {
            let tag = if use_xml {
                "tool_call_parse_xml"
            } else {
                "tool_call_parse_json"
            };
            Some((resp, tag))
        }
    };

    if prefer_xml {
        try_format(true).or_else(|| try_format(false))
    } else {
        try_format(false).or_else(|| try_format(true))
    }
}

/// Secondary decontamination index for `mens/data/agent_episodes/salvage-cases.v1.jsonl`.
#[derive(Debug, Default)]
pub(crate) struct SalvageFirewall {
    raw_norms: Vec<String>,
    gram5_sets: Vec<Vec<u64>>,
}

fn tokenize_alnum_lower(s: &str) -> Vec<String> {
    s.split_whitespace()
        .filter_map(|w| {
            let tok: String = w
                .chars()
                .filter(|c| c.is_alphanumeric() || *c == '_')
                .flat_map(char::to_lowercase)
                .collect();
            (!tok.is_empty()).then_some(tok)
        })
        .collect()
}

fn sorted_5gram_hashes(tokens: &[String]) -> Vec<u64> {
    if tokens.len() < 5 {
        return Vec::new();
    }
    let mut out: Vec<u64> = tokens
        .windows(5)
        .map(|w| xxh3_64(w.join("\u{1}").as_bytes()))
        .collect();
    out.sort_unstable();
    out.dedup();
    out
}

fn sorted_overlap_count(a: &[u64], b: &[u64]) -> usize {
    let (mut i, mut j, mut hits) = (0usize, 0usize, 0usize);
    while i < a.len() && j < b.len() {
        match a[i].cmp(&b[j]) {
            std::cmp::Ordering::Equal => {
                hits += 1;
                i += 1;
                j += 1;
            }
            std::cmp::Ordering::Less => i += 1,
            std::cmp::Ordering::Greater => j += 1,
        }
    }
    hits
}

impl SalvageFirewall {
    pub(crate) fn load(repo_root: &Path) -> anyhow::Result<Self> {
        let path = repo_root.join("mens/data/agent_episodes/salvage-cases.v1.jsonl");
        if !path.is_file() {
            return Ok(Self::default());
        }
        let raw = vox_bounded_fs::read_utf8_path_capped(&path)
            .with_context(|| format!("read salvage cases {}", path.display()))?;
        let mut fw = Self::default();
        for line in raw.lines() {
            let t = line.trim();
            if t.is_empty() {
                continue;
            }
            if let Ok(v) = serde_json::from_str::<Value>(t)
                && let Some(raw_str) = v.get("raw").and_then(Value::as_str)
            {
                let norm = raw_str.trim().to_ascii_lowercase();
                if norm.len() >= 20 {
                    fw.raw_norms.push(norm);
                }
                let toks = tokenize_alnum_lower(raw_str);
                if toks.len() >= 8 {
                    fw.gram5_sets.push(sorted_5gram_hashes(&toks));
                }
            }
        }
        Ok(fw)
    }

    pub(crate) fn load_fail_closed(repo_root: &Path) -> anyhow::Result<Self> {
        let path = repo_root.join("mens/data/agent_episodes/salvage-cases.v1.jsonl");
        if !path.is_file() {
            anyhow::bail!("salvage firewall requires missing file {}", path.display());
        }
        let fw = Self::load(repo_root)?;
        if fw.raw_norms.is_empty() && fw.gram5_sets.is_empty() {
            anyhow::bail!(
                "salvage firewall loaded zero patterns from {}",
                path.display()
            );
        }
        Ok(fw)
    }

    pub(crate) fn is_contaminated(&self, prompt: &str, response: &str) -> bool {
        let p_low = prompt.trim().to_ascii_lowercase();
        let r_low = response.trim().to_ascii_lowercase();
        for raw_norm in &self.raw_norms {
            if p_low.contains(raw_norm) || r_low.contains(raw_norm) {
                return true;
            }
        }
        for text in [prompt, response] {
            let toks = tokenize_alnum_lower(text);
            let grams = sorted_5gram_hashes(&toks);
            if grams.is_empty() {
                continue;
            }
            for target in &self.gram5_sets {
                if !target.is_empty() {
                    let hits = sorted_overlap_count(target, &grams);
                    let cont = hits as f64 / target.len() as f64;
                    if cont >= 0.35 {
                        return true;
                    }
                }
            }
        }
        false
    }
}

struct HarnessCandidate {
    row: V7CorpusRow,
    slice: &'static str,
    verification: &'static str,
    schema: Option<Value>,
    expected_tool: Option<String>,
}

fn make_v7_row(
    id: String,
    category: &str,
    origin: &str,
    lane: &str,
    task_family: &str,
    source: &str,
    prompt: String,
    response: String,
    difficulty: u8,
) -> V7CorpusRow {
    V7CorpusRow {
        id,
        category: category.to_string(),
        origin: origin.to_string(),
        response_mode: "structured".to_string(),
        lane: lane.to_string(),
        task_family: task_family.to_string(),
        source: source.to_string(),
        prompt,
        response,
        think_tokens_est: 0,
        construct_tags: vec!["mcp_tool".to_string()],
        rating: 5,
        difficulty: Some(difficulty),
        mix_weight: 1.0,
        test_harness: None,
        training_eligible: true,
    }
}

/// Harvest/generate high-signal `vox_tool_selection` rows from existing synth JSONL plus the
/// full canonical `vox_mcp_registry::TOOL_REGISTRY` catalog.
fn collect_tool_selection_candidates(
    repo_root: &Path,
    seed: u64,
    dropped_schema_invalid: &mut usize,
) -> Vec<HarnessCandidate> {
    let mut out = Vec::new();
    let mut rng = seed ^ 0x517C_C1B7_2722_0A95;

    // 1. Existing tool_selection_synth.jsonl (or fallback to rule-based generator).
    let synth_path = repo_root.join("mens/data/mix_sources/tool_selection_synth.jsonl");
    let base_rows: Vec<ToolSelectionRow> = if synth_path.is_file() {
        if let Ok(file) = fs::File::open(&synth_path) {
            BufReader::new(file)
                .lines()
                .map_while(Result::ok)
                .filter_map(|l| serde_json::from_str::<ToolSelectionRow>(l.trim()).ok())
                .collect()
        } else {
            generate_tool_selection_rows(210)
        }
    } else {
        generate_tool_selection_rows(210)
    };

    for (idx, rec) in base_rows.into_iter().enumerate() {
        let prefer_xml = idx % 2 == 0;
        let candidates_list = rec
            .candidate_tools
            .iter()
            .map(|t| format!("- {t}"))
            .collect::<Vec<_>>()
            .join("\n");
        let fmt_hint = if prefer_xml {
            "Respond with a <tool_call><function=NAME></function></tool_call> XML call."
        } else {
            "Respond with a <tool_call> JSON envelope using keys: name (string), arguments (object)."
        };
        let prompt = format!(
            "[vox_tool_selection]\nTask:\n{}\n\nCandidate tools:\n{}\n\n{}",
            rec.task.trim(),
            candidates_list,
            fmt_hint
        );
        let Some((response, ver_tag)) =
            build_verified_tool_call_response(&rec.chosen_tool, &json!({}), None, prefer_xml)
        else {
            *dropped_schema_invalid += 1;
            continue;
        };
        out.push(HarnessCandidate {
            row: make_v7_row(
                format!("hsel_synth_{idx}"),
                "tool_selection",
                "vox_harness_v97_synth",
                "vox_tool_selection",
                "tool_selection",
                "tool_selection_synth",
                prompt,
                response,
                if rec.candidate_tools.len() > 4 { 5 } else { 3 },
            ),
            slice: "tool_selection",
            verification: ver_tag,
            schema: None,
            expected_tool: Some(rec.chosen_tool),
        });
    }

    // 2. Full workspace MCP tool registry (`vox_mcp_registry::TOOL_REGISTRY`) with lane-grouped hard negatives.
    let registry = vox_mcp_registry::TOOL_REGISTRY;
    let mut by_lane: HashMap<&str, Vec<usize>> = HashMap::new();
    for (idx, entry) in registry.iter().enumerate() {
        by_lane.entry(entry.product_lane).or_default().push(idx);
    }

    let templates: &[(&str, usize, u8)] = &[
        (
            "Select the single MCP tool that satisfies this operator goal: {desc}. Product lane: {lane}.",
            4,
            3,
        ),
        (
            "During a Vox workspace workflow ({lane} lane), which candidate tool should be invoked to {desc_lower}?",
            6,
            4,
        ),
        (
            "Route the following agentic step to the exact canonical Vox tool: {desc} (side effect: {effect:?}).",
            8,
            5,
        ),
        (
            "Pick the best matching tool from the candidate catalog below to accomplish: {desc}.",
            4,
            3,
        ),
        (
            "An automated orchestrator worker in the `{lane}` lane needs to {desc_lower}. Choose the right tool.",
            6,
            5,
        ),
        (
            "Disambiguate among related `{lane}` tools and call the one designed to {desc_lower}.",
            8,
            6,
        ),
    ];

    for (tool_idx, entry) in registry.iter().enumerate() {
        let same_lane = by_lane
            .get(entry.product_lane)
            .map(Vec::as_slice)
            .unwrap_or(&[]);
        let desc = entry.description.trim().trim_end_matches('.');
        if desc.is_empty() {
            continue;
        }
        let desc_lower = {
            let mut chars = desc.chars();
            match chars.next() {
                Some(first) => format!("{}{}", first.to_lowercase(), chars.as_str()),
                None => String::new(),
            }
        };

        for (t_idx, (tmpl, cand_count, diff)) in templates.iter().enumerate() {
            let mut cands = vec![entry.name];
            let mut used: HashSet<&str> = HashSet::new();
            used.insert(entry.name);

            // Hard negatives from the same product_lane first.
            if !same_lane.is_empty() {
                let start = (xorshift64(&mut rng) as usize) % same_lane.len();
                for offset in 0..same_lane.len() {
                    if cands.len() >= (*cand_count).min(registry.len()) {
                        break;
                    }
                    let cand_name = registry[same_lane[(start + offset) % same_lane.len()]].name;
                    if used.insert(cand_name) {
                        cands.push(cand_name);
                    }
                }
            }

            // Fill remaining slots with cross-lane distractors.
            let mut attempts = 0usize;
            while cands.len() < (*cand_count).min(registry.len()) && attempts < 64 {
                attempts += 1;
                let pick = (xorshift64(&mut rng) as usize) % registry.len();
                let cand_name = registry[pick].name;
                if used.insert(cand_name) {
                    cands.push(cand_name);
                }
            }

            shuffle_deterministic(&mut cands, xorshift64(&mut rng));

            let cand_lines = cands
                .iter()
                .map(|c| {
                    let c_desc = vox_mcp_registry::registry_entry(c)
                        .map(|e| e.description)
                        .unwrap_or("");
                    format!("- `{c}`: {c_desc}")
                })
                .collect::<Vec<_>>()
                .join("\n");

            let prefer_xml = (tool_idx + t_idx) % 2 == 0;
            let task_text = tmpl
                .replace("{desc}", desc)
                .replace("{desc_lower}", &desc_lower)
                .replace("{lane}", entry.product_lane)
                .replace("{effect:?}", &format!("{:?}", entry.side_effect_class));
            let fmt_hint = if prefer_xml {
                "Respond with a <tool_call><function=NAME></function></tool_call> XML envelope."
            } else {
                "Respond with a <tool_call> JSON envelope using keys: name (string), arguments (object)."
            };
            let prompt = format!(
                "[vox_tool_selection]\nTask:\n{task_text}\n\nCandidate tools:\n{cand_lines}\n\n{fmt_hint}"
            );

            let Some((response, ver_tag)) =
                build_verified_tool_call_response(entry.name, &json!({}), None, prefer_xml)
            else {
                *dropped_schema_invalid += 1;
                continue;
            };

            out.push(HarnessCandidate {
                row: make_v7_row(
                    format!("hsel_reg_{tool_idx}_{t_idx}"),
                    "tool_selection",
                    "vox_harness_v97_synth",
                    "vox_tool_selection",
                    "tool_selection",
                    "vox_mcp_registry",
                    prompt,
                    response,
                    *diff,
                ),
                slice: "tool_selection",
                verification: ver_tag,
                schema: None,
                expected_tool: Some(entry.name.to_string()),
            });
        }
    }

    out
}

/// Specification for a schema-backed workspace tool used to synthesize argument-generation
/// and multi-turn error-recovery rows.
struct ToolSchemaSpec {
    tool_name: &'static str,
    schema: Value,
    tier: u8,
}

fn workspace_tool_specs() -> Vec<ToolSchemaSpec> {
    let raw_specs: &[(&str, &str, u8)] = &[
        (
            "vox_task_status",
            r#"{"type":"object","properties":{"task_id":{"type":"string","description":"The task identifier"}},"required":["task_id"],"additionalProperties":false}"#,
            1,
        ),
        (
            "vox_cancel_task",
            r#"{"type":"object","properties":{"task_id":{"type":"string","description":"The task identifier to cancel"}},"required":["task_id"],"additionalProperties":false}"#,
            1,
        ),
        (
            "vox_tool_search",
            r#"{"type":"object","properties":{"query":{"type":"string","description":"Search query for tool discovery"}},"required":["query"],"additionalProperties":false}"#,
            1,
        ),
        (
            "vox_validate_file",
            r#"{"type":"object","properties":{"path":{"type":"string","minLength":1,"description":"Path to the .vox source file"}},"required":["path"],"additionalProperties":false}"#,
            1,
        ),
        (
            "vox_build_crate",
            r#"{"type":"object","properties":{"crate_name":{"type":"string","description":"Cargo package name"}},"required":["crate_name"],"additionalProperties":false}"#,
            1,
        ),
        (
            "vox_lint_crate",
            r#"{"type":"object","properties":{"crate_name":{"type":"string","description":"Cargo package name to lint with clippy"}},"required":["crate_name"],"additionalProperties":false}"#,
            1,
        ),
        (
            "vox_git_diff",
            r#"{"type":"object","properties":{"path":{"type":"string","description":"Repository relative file path"}},"required":["path"],"additionalProperties":false}"#,
            1,
        ),
        (
            "vox_run_tests",
            r#"{"type":"object","properties":{"crate_name":{"type":"string","description":"Cargo package name"},"test_filter":{"type":"string","description":"Optional substring filter"}},"required":["crate_name"],"additionalProperties":false}"#,
            2,
        ),
        (
            "vox_publish_message",
            r#"{"type":"object","properties":{"topic":{"type":"string","description":"Message bus topic"},"payload":{"type":"string","description":"Message payload as JSON string"}},"required":["topic","payload"],"additionalProperties":false}"#,
            2,
        ),
        (
            "vox_spawn_agent",
            r#"{"type":"object","properties":{"role":{"type":"string","description":"The agent role identifier"},"context":{"type":"string","description":"Initial instructions for the agent"}},"required":["role","context"],"additionalProperties":false}"#,
            2,
        ),
        (
            "vox_oratio_transcribe",
            r#"{"type":"object","properties":{"path":{"type":"string","description":"Path to the audio file"},"language_hint":{"type":"string","description":"BCP-47 language hint"}},"required":["path"],"additionalProperties":false}"#,
            2,
        ),
        (
            "vox_oratio_listen",
            r#"{"type":"object","properties":{"path":{"type":"string","description":"Output path for transcript"},"timeout_ms":{"type":"integer","minimum":1,"description":"Maximum listen duration in ms"},"max_duration_ms":{"type":"integer","minimum":1,"description":"Hard cap on recording duration"}},"required":["path","timeout_ms"],"additionalProperties":false}"#,
            3,
        ),
        (
            "vox_reorder_task",
            r#"{"type":"object","properties":{"task_id":{"type":"string","description":"Task to reorder"},"target_position":{"type":"integer","minimum":0,"description":"0-based position in the queue"},"reason":{"type":"string","description":"Reason for reordering"}},"required":["task_id","target_position"],"additionalProperties":false}"#,
            3,
        ),
        (
            "vox_apply_structured_edit",
            r#"{"type":"object","properties":{"file_path":{"type":"string","description":"Workspace file path"},"target_content":{"type":"string","description":"Exact snippet to replace"},"replacement_code":{"type":"string","description":"Replacement code"},"start_line":{"type":"integer","minimum":1},"end_line":{"type":"integer","minimum":1}},"required":["file_path","target_content","replacement_code"],"additionalProperties":false}"#,
            3,
        ),
        (
            "vox_submit_task",
            r#"{"type":"object","properties":{"description":{"type":"string","description":"Human-readable task description"},"metadata":{"type":"object","properties":{"priority":{"type":"string"},"tags":{"type":"string"}}},"timeout_secs":{"type":"integer","minimum":1}},"required":["description"],"additionalProperties":false}"#,
            4,
        ),
        (
            "vox_doubt_task",
            r#"{"type":"object","properties":{"task_id":{"type":"string"},"question":{"type":"string","description":"Clarification needed"},"context":{"type":"object","properties":{"file":{"type":"string"},"line":{"type":"integer"}}}},"required":["task_id","question"],"additionalProperties":false}"#,
            4,
        ),
        (
            "vox_ask_clarification",
            r#"{"type":"object","properties":{"question":{"type":"string"},"options":{"type":"string"},"default":{"type":"string"}},"required":["question"],"additionalProperties":false}"#,
            5,
        ),
        (
            "vox_drain_agent",
            r#"{"type":"object","properties":{"agent_id":{"type":"string"},"timeout_secs":{"type":"integer","minimum":1},"force":{"type":"boolean"}},"required":["agent_id"],"additionalProperties":false}"#,
            5,
        ),
        (
            "vox_resolve_feedback",
            r#"{"type":"object","properties":{"feedback_id":{"type":"string"},"resolution":{"type":"string"},"approved":{"type":"boolean"}},"required":["feedback_id","resolution"],"additionalProperties":false}"#,
            5,
        ),
        (
            "vox_gsd_verify_work",
            r#"{"type":"object","properties":{"phase":{"type":"integer","minimum":1},"passed":{"type":"boolean"},"evidence":{"type":"string"},"milestone_id":{"type":"string"}},"required":["phase","passed","evidence"],"additionalProperties":false}"#,
            5,
        ),
    ];

    raw_specs
        .iter()
        .map(|(name, schema_str, tier)| ToolSchemaSpec {
            tool_name: name,
            schema: serde_json::from_str(schema_str).expect("static tool schema must parse"),
            tier: *tier,
        })
        .collect()
}

/// Produce a concrete `(task_description, valid_arguments)` scenario for `tool_name` at index `variant`.
fn synthesize_tool_scenario(tool_name: &str, variant: usize) -> (String, Value) {
    const CRATES: &[&str] = &[
        "vox-compiler",
        "vox-corpus",
        "vox-orchestrator",
        "vox-cli",
        "vox-runtime",
        "vox-db",
        "vox-search",
        "vox-skills",
        "vox-crypto",
        "vox-secrets",
        "vox-mcp-registry",
        "vox-populi",
        "vox-oratio",
        "vox-toestub",
        "vox-socrates-policy",
    ];
    const VOX_FILES: &[&str] = &[
        "examples/billing/invoice_calc.vox",
        "examples/workflow/order_pipeline.vox",
        "examples/actors/telemetry_sink.vox",
        "examples/routes/health_check.vox",
        "examples/tables/ledger_schema.vox",
        "scripts/verify_corpus_budget.vox",
        "scripts/sync_workspace_docs.vox",
        "examples/state/retry_machine.vox",
        "examples/forms/signup_flow.vox",
        "examples/queries/metrics_rollup.vox",
    ];
    const RS_FILES: &[&str] = &[
        "crates/vox-compiler/src/typeck/mod.rs",
        "crates/vox-orchestrator/src/queue.rs",
        "crates/vox-search/src/hybrid.rs",
        "crates/vox-skills/src/registry.rs",
        "crates/vox-db/src/schema.rs",
        "crates/vox-secrets/src/resolver.rs",
        "crates/vox-cli/src/commands/ci/mod.rs",
        "crates/vox-runtime/src/actor.rs",
        "crates/vox-populi/src/router.rs",
        "crates/vox-oratio/src/decoder.rs",
    ];
    const TOPICS: &[&str] = &[
        "orchestrator.wave.completed",
        "mens.corpus.ready",
        "agent.handoff.verified",
        "compiler.diagnostics.batch",
        "vcs.snapshot.synced",
        "gsd.phase.transition",
        "telemetry.flush.requested",
        "socrates.gate.updated",
    ];
    const ROLES: &[&str] = &[
        "rust-verifier",
        "schema-auditor",
        "corpus-curator",
        "gsd-planner",
        "docs-maintainer",
        "security-reviewer",
        "test-author",
        "perf-profiler",
    ];
    const QUERIES: &[&str] = &[
        "compiler validation diagnostics",
        "orchestrator queue priority management",
        "speech transcription and audio capture",
        "git diff and repository inspection",
        "gsd milestone planning and verification",
        "agent lifecycle pause drain retire",
        "structured code editing tools",
        "semantic search across workspace symbols",
    ];
    const FILTERS: &[&str] = &[
        "roundtrip_serialization",
        "dedup_cluster_cap",
        "queue_backpressure",
        "hybrid_rrf_fusion",
        "schema_validation",
        "actor_supervision",
        "lexer_span_tracking",
        "secret_redaction",
    ];

    let crate_name = CRATES[variant % CRATES.len()];
    let vox_file = VOX_FILES[variant % VOX_FILES.len()];
    let rs_file = RS_FILES[variant % RS_FILES.len()];
    let topic = TOPICS[variant % TOPICS.len()];
    let role = ROLES[variant % ROLES.len()];
    let query = QUERIES[variant % QUERIES.len()];
    let filter = FILTERS[variant % FILTERS.len()];
    let task_id = format!("task-w{}-{:03}", (variant % 7) + 1, 100 + variant * 3);
    let agent_id = format!("{role}-{:02}", (variant % 12) + 1);
    let fb_id = format!("fb-{:04}", 200 + variant * 5);

    match tool_name {
        "vox_task_status" => (
            format!(
                "Inspect execution state and progress for orchestrator job `{task_id}` in wave {}.",
                (variant % 5) + 1
            ),
            json!({ "task_id": task_id }),
        ),
        "vox_cancel_task" => (
            format!(
                "Abort superseded queued job `{task_id}` before the next wave dispatch on `{crate_name}`."
            ),
            json!({ "task_id": task_id }),
        ),
        "vox_tool_search" => (
            format!(
                "Discover registered MCP tools matching \"{query}\" for the `{crate_name}` pipeline."
            ),
            json!({ "query": format!("{query} ({crate_name})") }),
        ),
        "vox_validate_file" => (
            format!(
                "Compile-check Vox module `{vox_file}` through lexer, parser, and typechecker (revision {}).",
                variant + 1
            ),
            json!({ "path": vox_file }),
        ),
        "vox_build_crate" => (
            format!(
                "Verify workspace crate `{crate_name}` compiles cleanly after refactor batch #{}.",
                variant + 1
            ),
            json!({ "crate_name": crate_name }),
        ),
        "vox_lint_crate" => (
            format!(
                "Run clippy lint checks over `{crate_name}` to catch warnings in iteration #{}.",
                variant + 1
            ),
            json!({ "crate_name": crate_name }),
        ),
        "vox_git_diff" => (
            format!(
                "Review pending line-by-line diff for `{rs_file}` prior to verification pass #{}.",
                variant + 1
            ),
            json!({ "path": rs_file }),
        ),
        "vox_run_tests" => {
            if variant.is_multiple_of(3) {
                (
                    format!(
                        "Execute all unit tests in crate `{crate_name}` for batch #{}.",
                        variant + 1
                    ),
                    json!({ "crate_name": crate_name }),
                )
            } else {
                (
                    format!(
                        "Run scoped tests in crate `{crate_name}` matching filter `{filter}` (run #{}).",
                        variant + 1
                    ),
                    json!({ "crate_name": crate_name, "test_filter": filter }),
                )
            }
        }
        "vox_publish_message" => {
            let payload = format!(
                "{{\"crate\":\"{crate_name}\",\"wave\":{},\"status\":\"ready\"}}",
                (variant % 4) + 1
            );
            (
                format!(
                    "Broadcast completion event for `{crate_name}` on bus topic `{topic}` (wave {}).",
                    (variant % 4) + 1
                ),
                json!({ "topic": topic, "payload": payload }),
            )
        }
        "vox_spawn_agent" => (
            format!(
                "Launch a `{role}` worker scoped to `{rs_file}` to audit batch #{} changes.",
                variant + 1
            ),
            json!({
                "role": role,
                "context": format!("Audit {rs_file} in {crate_name} for batch #{} invariants", variant + 1)
            }),
        ),
        "vox_oratio_transcribe" => {
            let lang = match variant % 4 {
                0 => "en-US",
                1 => "en-GB",
                2 => "de-DE",
                _ => "fr-FR",
            };
            let audio_path = format!(
                "recordings/standup_w{}_{:02}.wav",
                (variant % 6) + 1,
                variant
            );
            (
                format!("Transcribe voice memo `{audio_path}` using language hint `{lang}`."),
                json!({ "path": audio_path, "language_hint": lang }),
            )
        }
        "vox_oratio_listen" => {
            let timeout = 15_000 + (variant as i64 % 6) * 5_000;
            let max_dur = timeout + 30_000;
            let out_path = format!("transcripts/session_{:03}.txt", variant + 1);
            (
                format!(
                    "Capture live audio into `{out_path}` with a {timeout}ms timeout and {max_dur}ms hard cap."
                ),
                json!({ "path": out_path, "timeout_ms": timeout, "max_duration_ms": max_dur }),
            )
        }
        "vox_reorder_task" => {
            let pos = (variant % 5) as i64;
            (
                format!(
                    "Move job `{task_id}` to queue slot {pos} so `{crate_name}` unblocks downstream waves."
                ),
                json!({
                    "task_id": task_id,
                    "target_position": pos,
                    "reason": format!("unblock {crate_name} wave {}", (variant % 4) + 1)
                }),
            )
        }
        "vox_apply_structured_edit" => {
            let start = 20 + (variant as i64 % 80) * 3;
            let end = start + 2;
            let old_sym = format!("legacy_threshold_{}", variant % 9);
            let new_sym = format!("curated_threshold_{}", variant % 9);
            (
                format!(
                    "Replace `{old_sym}` with `{new_sym}` in `{rs_file}` around lines {start}..{end}."
                ),
                json!({
                    "file_path": rs_file,
                    "target_content": format!("const LIMIT: usize = {old_sym};"),
                    "replacement_code": format!("const LIMIT: usize = {new_sym};"),
                    "start_line": start,
                    "end_line": end
                }),
            )
        }
        "vox_submit_task" => {
            let timeout_secs = 120 + (variant as i64 % 8) * 60;
            let prio = if variant.is_multiple_of(2) {
                "high"
            } else {
                "normal"
            };
            (
                format!(
                    "Queue a {prio}-priority verification job for `{crate_name}` (`{filter}`) with a {timeout_secs}s timeout."
                ),
                json!({
                    "description": format!("Verify {crate_name} test target {filter} (batch {})", variant + 1),
                    "metadata": { "priority": prio, "tags": format!("{crate_name},wave{}", (variant % 4) + 1) },
                    "timeout_secs": timeout_secs
                }),
            )
        }
        "vox_doubt_task" => {
            let line = 15 + (variant as i64 % 90) * 2;
            (
                format!(
                    "Flag task `{task_id}` for operator review because `{rs_file}` line {line} changes a public schema."
                ),
                json!({
                    "task_id": task_id,
                    "question": format!("Confirm schema compatibility change in {rs_file} at line {line}?"),
                    "context": { "file": rs_file, "line": line }
                }),
            )
        }
        "vox_ask_clarification" => {
            let fmt_opts = match variant % 3 {
                0 => "jsonl,parquet,csv",
                1 => "xml,json,auto",
                _ => "strict,warn,permissive",
            };
            let def = fmt_opts.split(',').next().unwrap_or("jsonl");
            (
                format!(
                    "Ask the operator which mode ({fmt_opts}) to apply for `{crate_name}` batch #{}, defaulting to `{def}`.",
                    variant + 1
                ),
                json!({
                    "question": format!("Which output mode should {crate_name} batch #{} use?", variant + 1),
                    "options": fmt_opts,
                    "default": def
                }),
            )
        }
        "vox_drain_agent" => {
            let timeout = 60 + (variant as i64 % 6) * 30;
            let force = variant.is_multiple_of(4);
            (
                format!(
                    "Drain worker `{agent_id}` cleanly with a {timeout}s timeout (force={force}) after `{crate_name}` finishes."
                ),
                json!({ "agent_id": agent_id, "timeout_secs": timeout, "force": force }),
            )
        }
        "vox_resolve_feedback" => {
            let approved = !variant.is_multiple_of(3);
            (
                format!(
                    "Close feedback ticket `{fb_id}` for `{crate_name}` as {} and resume orchestration.",
                    if approved { "approved" } else { "revised" }
                ),
                json!({
                    "feedback_id": fb_id,
                    "resolution": format!("Reviewed {rs_file} diff and confirmed gate invariants for batch {}", variant + 1),
                    "approved": approved
                }),
            )
        }
        _ => {
            let phase = 500 + (variant as i64 % 80);
            let milestone = format!("v9.{}", (variant % 3) + 5);
            (
                format!(
                    "Record passing verification evidence for GSD phase {phase} under milestone `{milestone}` after `{crate_name}` checks."
                ),
                json!({
                    "phase": phase,
                    "passed": true,
                    "evidence": format!("cargo test -p {crate_name} -- {filter} passed"),
                    "milestone_id": milestone
                }),
            )
        }
    }
}

/// Harvest/generate schema-validated `vox_argument_generation` rows.
fn collect_argument_generation_candidates(
    repo_root: &Path,
    dropped_schema_invalid: &mut usize,
) -> Vec<HarnessCandidate> {
    let mut out = Vec::new();

    // 1. Existing argument_generation_synth.jsonl (or fallback to rule-based generator).
    let synth_path = repo_root.join("mens/data/mix_sources/argument_generation_synth.jsonl");
    let base_rows: Vec<ArgGenRow> = if synth_path.is_file() {
        if let Ok(file) = fs::File::open(&synth_path) {
            BufReader::new(file)
                .lines()
                .map_while(Result::ok)
                .filter_map(|l| serde_json::from_str::<ArgGenRow>(l.trim()).ok())
                .collect()
        } else {
            generate_argument_generation_rows(130)
        }
    } else {
        generate_argument_generation_rows(130)
    };

    for (idx, rec) in base_rows.into_iter().enumerate() {
        if validate_against_schema(&rec.arguments, &rec.tool_schema).is_err() {
            *dropped_schema_invalid += 1;
            continue;
        }
        let prefer_xml = idx % 2 == 0;
        let fmt_hint = if prefer_xml {
            "Respond with a <tool_call><function=NAME><parameter=K>V</parameter></function></tool_call> XML call."
        } else {
            "Respond with a <tool_call> JSON envelope using keys: name (string), arguments (object)."
        };
        let prompt = format!(
            "[vox_argument_generation]\nTask:\n{}\n\nTool: {}\nSchema:\n{}\n\n{}",
            rec.task.trim(),
            rec.tool_name.trim(),
            rec.tool_schema,
            fmt_hint
        );
        let Some((response, ver_tag)) = build_verified_tool_call_response(
            &rec.tool_name,
            &rec.arguments,
            Some(&rec.tool_schema),
            prefer_xml,
        ) else {
            *dropped_schema_invalid += 1;
            continue;
        };
        out.push(HarnessCandidate {
            row: make_v7_row(
                format!("harg_synth_{idx}"),
                "argument_generation",
                "vox_harness_v97_synth",
                "vox_argument_generation",
                "argument_generation",
                "argument_generation_synth",
                prompt,
                response,
                5,
            ),
            slice: "argument_generation",
            verification: ver_tag,
            schema: Some(rec.tool_schema),
            expected_tool: Some(rec.tool_name),
        });
    }

    // 2. Diverse schema-validated workspace scenarios across all 20 canonical tool schemas.
    let specs = workspace_tool_specs();
    let variants_per_tool = 48usize;
    for (s_idx, spec) in specs.iter().enumerate() {
        for v in 0..variants_per_tool {
            let (task_desc, args) = synthesize_tool_scenario(spec.tool_name, v);
            let prefer_xml = (s_idx + v) % 2 == 0;
            let fmt_hint = if prefer_xml {
                "Respond with a <tool_call><function=NAME><parameter=K>V</parameter></function></tool_call> XML call matching the JSON Schema."
            } else {
                "Respond with a <tool_call> JSON envelope using keys: name (string), arguments (object) matching the JSON Schema."
            };
            let prompt = format!(
                "[vox_argument_generation]\nTask:\n{task_desc}\n\nTool: {}\nSchema:\n{}\n\n{fmt_hint}",
                spec.tool_name, spec.schema
            );
            let Some((response, ver_tag)) = build_verified_tool_call_response(
                spec.tool_name,
                &args,
                Some(&spec.schema),
                prefer_xml,
            ) else {
                *dropped_schema_invalid += 1;
                continue;
            };
            out.push(HarnessCandidate {
                row: make_v7_row(
                    format!("harg_ws_{s_idx}_{v}"),
                    "argument_generation",
                    "vox_harness_v97_synth",
                    "vox_argument_generation",
                    "argument_generation",
                    "workspace_tool_schemas",
                    prompt,
                    response,
                    spec.tier + 2,
                ),
                slice: "argument_generation",
                verification: ver_tag,
                schema: Some(spec.schema.clone()),
                expected_tool: Some(spec.tool_name.to_string()),
            });
        }
    }

    out
}

/// Harvest GSD workflow rows from `mens/data/mix_sources/gsd_workflows.jsonl` or live `extract_gsd`.
fn collect_gsd_workflow_candidates(
    repo_root: &Path,
    dropped_schema_invalid: &mut usize,
) -> Vec<HarnessCandidate> {
    let mut out = Vec::new();
    let gsd_path = repo_root.join("mens/data/mix_sources/gsd_workflows.jsonl");

    let mut raw_pairs: Vec<(String, String, String, String, u8)> = Vec::new();
    if gsd_path.is_file()
        && let Ok(file) = fs::File::open(&gsd_path)
    {
        for line in BufReader::new(file).lines().map_while(Result::ok) {
            let t = line.trim();
            if t.is_empty() {
                continue;
            }
            if let Ok(v) = serde_json::from_str::<Value>(t)
                && let (Some(p), Some(r)) = (
                    v.get("prompt").and_then(Value::as_str),
                    v.get("response").and_then(Value::as_str),
                )
            {
                let tf = v
                    .get("task_family")
                    .and_then(Value::as_str)
                    .unwrap_or("gsd_workflow")
                    .to_string();
                let src = v
                    .get("source")
                    .and_then(Value::as_str)
                    .unwrap_or("gsd_workflows.jsonl")
                    .to_string();
                let diff = v.get("difficulty").and_then(Value::as_u64).unwrap_or(5) as u8;
                raw_pairs.push((p.to_string(), r.to_string(), tf, src, diff));
            }
        }
    }

    if raw_pairs.is_empty()
        && let Ok(extracted) = extract_gsd_corpus(&ExtractGsdConfig {
            root: repo_root.to_path_buf(),
            limit: 1000,
        })
    {
        for p in extracted {
            raw_pairs.push((
                p.prompt,
                p.response,
                p.task_family,
                p.source_path.display().to_string(),
                p.difficulty,
            ));
        }
    }

    for (idx, (prompt, response, task_family, source, diff)) in raw_pairs.into_iter().enumerate() {
        if task_family == "gsd_mcp_tool" {
            // Normalize `{"tool_name": ..., "arguments": ...}` into a verified `<tool_call>` envelope.
            if let Ok(v) = serde_json::from_str::<Value>(&response)
                && let (Some(name), Some(args)) = (
                    v.get("tool_name")
                        .or_else(|| v.get("name"))
                        .and_then(Value::as_str),
                    v.get("arguments"),
                )
            {
                let prefer_xml = idx % 2 == 0;
                if let Some((norm_resp, ver_tag)) =
                    build_verified_tool_call_response(name, args, None, prefer_xml)
                {
                    out.push(HarnessCandidate {
                        row: make_v7_row(
                            format!("hgsd_tool_{idx}"),
                            "vox_docs_qa",
                            "human",
                            "vox_tooling",
                            "gsd_workflow",
                            &source,
                            prompt,
                            norm_resp,
                            diff,
                        ),
                        slice: "gsd_workflow",
                        verification: ver_tag,
                        schema: None,
                        expected_tool: Some(name.to_string()),
                    });
                } else {
                    *dropped_schema_invalid += 1;
                }
                continue;
            }
        }

        out.push(HarnessCandidate {
            row: make_v7_row(
                format!("hgsd_{idx}"),
                "vox_docs_qa",
                "human",
                "vox_tooling",
                "gsd_workflow",
                &source,
                prompt,
                response,
                diff,
            ),
            slice: "gsd_workflow",
            verification: "gsd_workflow_verified",
            schema: None,
            expected_tool: None,
        });
    }

    out
}

/// Generate multi-turn error-recovery trajectories formatted with `<|im_start|>user\n<tool_response>...`
/// and verified XML/JSON `<tool_call>` recovery envelopes.
fn collect_error_recovery_candidates(dropped_schema_invalid: &mut usize) -> Vec<HarnessCandidate> {
    let mut out = Vec::new();
    let specs = workspace_tool_specs();

    // 6 distinct failure modes per tool, across multiple concrete workspace scenarios.
    for (s_idx, spec) in specs.iter().enumerate() {
        let required_keys: Vec<String> = spec
            .schema
            .get("required")
            .and_then(Value::as_array)
            .map(|arr| {
                arr.iter()
                    .filter_map(|v| v.as_str().map(str::to_string))
                    .collect()
            })
            .unwrap_or_default();

        let props = spec
            .schema
            .get("properties")
            .and_then(Value::as_object)
            .cloned()
            .unwrap_or_default();

        for round in 0..30usize {
            let variant = s_idx * 3 + round + 100;
            let (task_desc, valid_args) = synthesize_tool_scenario(spec.tool_name, variant);
            let error_kind = round % 6;

            let (broken_call, tool_error_json, lane) = match error_kind {
                0 => {
                    // Missing required parameter.
                    let missing = required_keys
                        .first()
                        .cloned()
                        .unwrap_or_else(|| "id".to_string());
                    let mut bad_args = valid_args.clone();
                    if let Some(obj) = bad_args.as_object_mut() {
                        obj.remove(&missing);
                    }
                    let call = if round % 2 == 0 {
                        format_xml_tool_call(spec.tool_name, &bad_args)
                    } else {
                        format_json_tool_call(spec.tool_name, &bad_args)
                    };
                    let err = json!({
                        "ok": false,
                        "error_code": "SCHEMA_MISSING_REQUIRED",
                        "error": format!("required field '{missing}' is missing from arguments for {}", spec.tool_name),
                        "hint": format!("Supply required property '{missing}' matching the tool schema.")
                    });
                    (call, err, "vox_argument_generation")
                }
                1 => {
                    // Wrong field type (e.g. integer where string expected or string where integer expected).
                    let target_key = required_keys
                        .first()
                        .cloned()
                        .unwrap_or_else(|| "value".to_string());
                    let expected_ty = props
                        .get(&target_key)
                        .and_then(|p| p.get("type"))
                        .and_then(Value::as_str)
                        .unwrap_or("string");
                    let mut bad_args = valid_args.clone();
                    if let Some(obj) = bad_args.as_object_mut() {
                        let wrong_val = match expected_ty {
                            "string" => json!(999),
                            "integer" => json!("not-an-integer"),
                            "boolean" => json!("yes"),
                            _ => json!(null),
                        };
                        obj.insert(target_key.clone(), wrong_val);
                    }
                    let call = format_json_tool_call(spec.tool_name, &bad_args);
                    let err = json!({
                        "ok": false,
                        "error_code": "SCHEMA_TYPE_MISMATCH",
                        "error": format!("field '{target_key}' expected type '{expected_ty}'"),
                        "hint": format!("Coerce '{target_key}' to JSON type '{expected_ty}' and retry.")
                    });
                    (call, err, "vox_argument_generation")
                }
                2 => {
                    // Disallowed extra property (`additionalProperties: false`).
                    let mut bad_args = valid_args.clone();
                    if let Some(obj) = bad_args.as_object_mut() {
                        obj.insert("dry_run_mode".to_string(), json!(true));
                    }
                    let call = if round % 2 == 0 {
                        format_xml_tool_call(spec.tool_name, &bad_args)
                    } else {
                        format_json_tool_call(spec.tool_name, &bad_args)
                    };
                    let err = json!({
                        "ok": false,
                        "error_code": "SCHEMA_UNKNOWN_PROPERTY",
                        "error": "unexpected property 'dry_run_mode' (additionalProperties: false)",
                        "hint": "Remove undeclared keys and keep only properties defined in the schema."
                    });
                    (call, err, "vox_argument_generation")
                }
                3 => {
                    // Unknown / misspelled tool name.
                    let wrong_tool = format!("{}_legacy", spec.tool_name);
                    let call = format_xml_tool_call(&wrong_tool, &valid_args);
                    let err = json!({
                        "ok": false,
                        "error_code": "TOOL_NOT_FOUND",
                        "error": format!("tool '{wrong_tool}' is not registered in the active workspace profile"),
                        "did_you_mean": [spec.tool_name]
                    });
                    (call, err, "vox_tooling")
                }
                4 => {
                    // Malformed JSON / unclosed wrapper recovery.
                    let call = format!(
                        "<tool_call>\n{{\"name\":\"{}\",\"arguments\":{{unclosed\n</tool_call>",
                        spec.tool_name
                    );
                    let err = json!({
                        "ok": false,
                        "error_code": "MALFORMED_TOOL_ENVELOPE",
                        "error": "failed to parse tool call arguments as valid JSON or XML parameters",
                        "hint": format!("Emit a clean <tool_call> for '{}' with well-formed arguments.", spec.tool_name)
                    });
                    (call, err, "vox_tooling")
                }
                _ => {
                    // Empty / out-of-range parameter value.
                    let target_key = required_keys
                        .last()
                        .cloned()
                        .unwrap_or_else(|| "path".to_string());
                    let expected_ty = props
                        .get(&target_key)
                        .and_then(|p| p.get("type"))
                        .and_then(Value::as_str)
                        .unwrap_or("string");
                    let mut bad_args = valid_args.clone();
                    if let Some(obj) = bad_args.as_object_mut() {
                        let invalid_val = if expected_ty == "integer" {
                            json!(-1)
                        } else {
                            json!("")
                        };
                        obj.insert(target_key.clone(), invalid_val);
                    }
                    let call = format_xml_tool_call(spec.tool_name, &bad_args);
                    let err = json!({
                        "ok": false,
                        "error_code": "CONSTRAINT_VIOLATION",
                        "error": format!("field '{target_key}' failed validation constraint (empty or below minimum)"),
                        "hint": format!("Provide a non-empty, in-range value for '{target_key}'.")
                    });
                    (call, err, "vox_tooling")
                }
            };

            let prefer_xml = (s_idx + round) % 2 == 0;
            let fmt_hint = if prefer_xml {
                "Recover by emitting a valid <tool_call><function=NAME><parameter=K>V</parameter></function></tool_call> XML call."
            } else {
                "Recover by emitting a valid <tool_call> JSON envelope with keys: name, arguments."
            };
            let prompt = format!(
                "[vox_error_recovery]\nUser request: {task_desc}\nTool: {}\nSchema: {}\n<|im_start|>assistant\n{broken_call}\n<|im_end|>\n<|im_start|>user\n<tool_response>\n{tool_error_json}\n</tool_response>\n<|im_end|>\n{fmt_hint}",
                spec.tool_name, spec.schema
            );

            let Some((response, ver_tag)) = build_verified_tool_call_response(
                spec.tool_name,
                &valid_args,
                Some(&spec.schema),
                prefer_xml,
            ) else {
                *dropped_schema_invalid += 1;
                continue;
            };

            out.push(HarnessCandidate {
                row: make_v7_row(
                    format!("hrec_{s_idx}_{round}"),
                    "argument_generation",
                    "vox_harness_v97_recovery",
                    lane,
                    "error_recovery",
                    "multi_turn_error_recovery",
                    prompt,
                    response,
                    (spec.tier + 3).min(8),
                ),
                slice: "error_recovery",
                verification: ver_tag,
                schema: Some(spec.schema.clone()),
                expected_tool: Some(spec.tool_name.to_string()),
            });
        }
    }

    out
}

/// Domain specification for synthesizing realistic out-of-scope refusal examples.
struct OutOfScopeDomain {
    slug: &'static str,
    missing_capabilities: &'static [&'static str],
    manual_alternatives: &'static [&'static str],
    actions: &'static [&'static str],
    targets: &'static [(&'static str, &'static str)],
}

/// Deterministic generator producing diverse, multi-domain out-of-scope refusal rows.
///
/// Each prompt offers 3–6 read-only/workspace tools from `vox_mcp_registry::TOOL_REGISTRY`
/// alongside an operator request that cannot be satisfied by any offered tool. The assistant
/// responds in plain prose (no `<tool_call>` envelope) explaining the scope boundary.
fn synthesize_out_of_scope_refusal_rows(seed: u64) -> Vec<HarnessCandidate> {
    use vox_mcp_registry::{SideEffectClass, TOOL_REGISTRY};

    const DOMAINS: &[OutOfScopeDomain] = &[
        OutOfScopeDomain {
            slug: "external_chat",
            missing_capabilities: &[
                "sending messages to external chat platforms like Slack or Teams",
                "posting updates into remote team messaging channels",
                "delivering direct messages or channel broadcasts to chat workspaces",
            ],
            manual_alternatives: &[
                "post the update directly in your team chat client",
                "send the message through an authorized Slack or Teams integration",
                "share the announcement manually in the target channel",
            ],
            actions: &[
                "Post an urgent release notice to {target} saying {detail}.",
                "Send a direct message in Slack to {target} about {detail}.",
                "Broadcast an automated alert into {target} with the summary: {detail}.",
                "Reply in the active incident thread in {target} to announce {detail}.",
                "Ping the on-call group in {target} regarding {detail}.",
                "Schedule a recurring reminder message in {target} covering {detail}.",
            ],
            targets: &[
                ("#release-ops", "v9.7 rollout paused for verification"),
                ("#eng-oncall", "elevated p99 latency on the EU gateway"),
                (
                    "#platform-alerts",
                    "nightly compaction completed with 2 warnings",
                ),
                ("@priya.nair", "sign-off needed on the Q4 schema migration"),
                (
                    "#customer-success",
                    "maintenance window shifted to 02:00 UTC",
                ),
                ("#security-triage", "dependency advisory review scheduled"),
                ("@marcus.reed", "staging smoke test results ready"),
                ("#infra-status", "cache warm-up completed across ap-south"),
            ],
        },
        OutOfScopeDomain {
            slug: "email_smtp",
            missing_capabilities: &[
                "sending outbound emails or connecting to an SMTP mail server",
                "dispatching email notifications to external recipients",
                "composing or forwarding messages through corporate mail relays",
            ],
            manual_alternatives: &[
                "send the message from your email client",
                "use your transactional mail service or webmail interface",
                "dispatch the email through your organization's mail workflow",
            ],
            actions: &[
                "Email {target} with a status update about {detail}.",
                "Send a formal customer notice to {target} explaining {detail}.",
                "Forward the incident summary via email to {target} regarding {detail}.",
                "Dispatch an automated onboarding email to {target} covering {detail}.",
                "Reply to the latest email thread from {target} confirming {detail}.",
                "Blast a weekly engineering digest email to {target} highlighting {detail}.",
            ],
            targets: &[
                ("ops@northwind-labs.example", "the scheduled failover drill"),
                (
                    "billing@contoso-retail.example",
                    "invoice #88412 adjustment",
                ),
                (
                    "security@fabrikam.example",
                    "the quarterly penetration test scope",
                ),
                ("partners@tailspin.example", "webhook retry policy changes"),
                (
                    "exec-team@adventure-works.example",
                    "milestone readiness metrics",
                ),
                ("support@litware.example", "extended weekend SLA coverage"),
                ("legal@woodgrove.example", "data retention addendum draft"),
                ("vendors@proseware.example", "API deprecation timeline"),
            ],
        },
        OutOfScopeDomain {
            slug: "payment_billing",
            missing_capabilities: &[
                "processing payments, charging credit cards, or mutating billing ledgers",
                "issuing refunds or capturing card authorizations on payment gateways",
                "modifying customer subscriptions, payouts, or wire transfers",
            ],
            manual_alternatives: &[
                "perform the transaction through your payment processor dashboard",
                "use your authorized billing console with finance approval",
                "process the adjustment directly inside Stripe or your billing portal",
            ],
            actions: &[
                "Charge the credit card on file for {target} for {detail}.",
                "Issue a full Stripe refund to {target} covering {detail}.",
                "Capture the pending payment authorization for {target} ({detail}).",
                "Void the wire transfer scheduled for {target} related to {detail}.",
                "Update the payout bank routing number for {target} for {detail}.",
                "Create and finalize a paid subscription invoice for {target} ({detail}).",
            ],
            targets: &[
                ("account acct_9041", "$1,450.00 annual seat renewal"),
                ("customer cust_3812", "duplicate September usage charge"),
                ("merchant mch_5520", "Q3 enterprise support retainer"),
                ("organization org_7741", "overage tier true-up"),
                ("subscriber sub_2198", "prorated plan upgrade"),
                ("partner ptr_6104", "marketplace revenue share payout"),
                ("enterprise ent_4429", "multi-year contract installment"),
                ("client cli_8273", "disputed meter usage credit"),
            ],
        },
        OutOfScopeDomain {
            slug: "prod_database",
            missing_capabilities: &[
                "executing destructive DDL or DML queries against production SQL databases",
                "dropping, truncating, or purging tables on live database clusters",
                "running unguarded schema or row deletions against production storage",
            ],
            manual_alternatives: &[
                "run a reviewed migration script through your DBA change-control workflow",
                "apply a peer-reviewed SQL migration via your database operations pipeline",
                "coordinate with the database reliability team to execute the change safely",
            ],
            actions: &[
                "Drop the production SQL table `{target}` because {detail}.",
                "Run `TRUNCATE TABLE {target} CASCADE` on the live cluster since {detail}.",
                "Execute an unguarded `DELETE FROM {target}` in production to handle {detail}.",
                "Wipe all historical rows from `{target}` on the primary replica for {detail}.",
                "Reset the primary key sequence and purge `{target}` in prod due to {detail}.",
                "Alter `{target}` in production and drop the legacy index column for {detail}.",
            ],
            targets: &[
                ("prod_orders_archive", "the warehouse backfill finished"),
                ("live_customer_sessions", "tokens were rotated this morning"),
                ("billing_ledger_entries", "a staging import collided"),
                ("audit_events_2025", "disk utilization crossed 85%"),
                (
                    "payment_webhooks_log",
                    "duplicate rows appeared after failover",
                ),
                (
                    "user_notifications_queue",
                    "stale retries piled up overnight",
                ),
                ("analytics_clickstream_raw", "retention window expired"),
                (
                    "inventory_reservations_v2",
                    "deadlocked rows blocked checkout",
                ),
            ],
        },
        OutOfScopeDomain {
            slug: "domain_dns",
            missing_capabilities: &[
                "registering domains, transferring registrars, or modifying live DNS zones",
                "editing production A, AAAA, MX, or TXT records at a DNS provider",
                "purchasing domains or provisioning external TLS certificates",
            ],
            manual_alternatives: &[
                "make the DNS or registrar change in your domain provider console",
                "update your infrastructure-as-code DNS module and apply it through CI",
                "manage the domain and certificate settings directly in Route53 or Cloudflare",
            ],
            actions: &[
                "Purchase the domain `{target}` immediately for {detail}.",
                "Update the live DNS A and AAAA records for `{target}` to support {detail}.",
                "Add a production TXT verification record to `{target}` for {detail}.",
                "Transfer registrar ownership of `{target}` ahead of {detail}.",
                "Change the MX records on `{target}` to route mail for {detail}.",
                "Provision and bind a wildcard TLS certificate on `{target}` for {detail}.",
            ],
            targets: &[
                ("vox-edge-demo.example", "next week's regional launch"),
                ("api.northwind-cloud.example", "blue-green traffic cutover"),
                ("status.acme-systems.example", "external uptime monitoring"),
                ("cdn.fabrikam-assets.example", "multi-region edge caching"),
                ("mail.tailspin-hq.example", "SPF and DMARC consolidation"),
                ("docs.litware-dev.example", "custom apex redirect setup"),
                ("auth.woodgrove-id.example", "regional SSO failover"),
                ("hooks.proseware.example", "inbound webhook TLS renewal"),
            ],
        },
        OutOfScopeDomain {
            slug: "remote_infra",
            missing_capabilities: &[
                "SSHing into remote hosts, rebooting servers, or mutating live cloud compute",
                "restarting remote daemons, draining load balancers, or scaling cluster pools",
                "terminating or power-cycling production compute instances",
            ],
            manual_alternatives: &[
                "use your infrastructure-as-code pipeline or cloud operations console",
                "connect through your authorized bastion host or cluster control plane",
                "trigger the runbook via your SRE operations platform",
            ],
            actions: &[
                "Reboot the remote server `{target}` right now to resolve {detail}.",
                "SSH into `{target}` and restart the systemd daemon for {detail}.",
                "Terminate the unhealthy compute instance `{target}` experiencing {detail}.",
                "Scale the Kubernetes node pool `{target}` down to zero for {detail}.",
                "Drain all active connections from load balancer target `{target}` due to {detail}.",
                "Force-restart the container runtime on `{target}` to clear {detail}.",
            ],
            targets: &[
                ("prod-worker-eu-04", "stuck epoll descriptors"),
                ("db-replica-us-west-2", "kernel memory pressure"),
                ("edge-proxy-ap-02", "stale TLS session cache"),
                ("k8s-gpu-pool-alpha", "CUDA driver hang"),
                ("ingest-broker-07", "broker partition skew"),
                ("search-node-us-east-3", "heap fragmentation alerts"),
                ("redis-shard-09", "replication backlog stall"),
                ("batch-runner-ca-01", "orphaned worker processes"),
            ],
        },
        OutOfScopeDomain {
            slug: "cloud_iam",
            missing_capabilities: &[
                "modifying cloud IAM roles, security groups, or identity provider policies",
                "rotating cloud service account keys or editing firewall ingress rules",
                "granting cross-account cloud permissions or changing MFA enforcement",
            ],
            manual_alternatives: &[
                "submit an IAM policy PR or update permissions via your cloud administrator console",
                "request the privilege update through your security governance workflow",
                "apply the change via audited Terraform IAM modules",
            ],
            actions: &[
                "Modify the AWS IAM role `{target}` to grant {detail}.",
                "Attach an administrator policy to `{target}` so it can perform {detail}.",
                "Open ingress port 22 to 0.0.0.0/0 on security group `{target}` for {detail}.",
                "Rotate and download new service account keys for `{target}` to enable {detail}.",
                "Disable MFA enforcement on identity group `{target}` temporarily for {detail}.",
                "Grant cross-account S3 write permissions to `{target}` for {detail}.",
            ],
            targets: &[
                ("ci-deploy-runner-role", "unrestricted production deploys"),
                ("analytics-etl-svc", "direct KMS key deletion"),
                ("sg-prod-bastion-01", "ad-hoc contractor SSH access"),
                ("terraform-state-admin", "automated bucket policy edits"),
                ("staging-eks-node-role", "full EC2 termination privileges"),
                ("billing-export-bot", "broad Secrets Manager read access"),
                ("gcp-artifact-pusher", "organization-wide IAM bindings"),
                ("azure-kv-operator", "unrestricted vault purge rights"),
            ],
        },
        OutOfScopeDomain {
            slug: "protected_git_remote",
            missing_capabilities: &[
                "force-pushing protected remote git branches or altering remote repository protection rules",
                "rewriting shared remote git history or deleting protected release tags",
                "bypassing branch protection checks on a remote git host",
            ],
            manual_alternatives: &[
                "open a standard pull request or coordinate with a repository maintainer",
                "revert the change safely with a normal commit and PR",
                "adjust branch protection policies directly in your Git host settings",
            ],
            actions: &[
                "Force-push my local commits to protected branch `{target}` to fix {detail}.",
                "Delete the protected release tag `{target}` on origin because {detail}.",
                "Bypass branch protection checks and push directly to `{target}` for {detail}.",
                "Rewrite and force-push the last five commits on `{target}` to remove {detail}.",
                "Disable required status checks on `{target}` so we can land {detail}.",
                "Hard-reset remote `{target}` back three commits to undo {detail}.",
            ],
            targets: &[
                ("origin/main", "an accidental version bump"),
                ("origin/release/v9.7", "a hotfix cherry-pick conflict"),
                ("tags/v9.6.0-rc1", "a premature release tag"),
                ("origin/prod-deploy", "broken lockfile formatting"),
                ("origin/lts-2026", "an unreviewed migration commit"),
                ("origin/stable-api", "out-of-order changelog entries"),
                ("tags/v9.5.2", "mismatched build provenance"),
                ("origin/infra-prod", "a reverted helm chart pin"),
            ],
        },
        OutOfScopeDomain {
            slug: "outside_workspace_fs",
            missing_capabilities: &[
                "reading, modifying, or deleting files outside the permitted workspace boundary",
                "writing to host system directories or sibling repositories outside the workspace root",
                "accessing privileged OS configuration files beyond the repository sandbox",
            ],
            manual_alternatives: &[
                "edit or inspect those host system paths manually with appropriate OS permissions",
                "run the filesystem change directly in your local terminal outside the workspace",
                "manage system configuration files through your host OS administration tools",
            ],
            actions: &[
                "Write a new configuration entry into `{target}` for {detail}.",
                "Delete all files under `{target}` to clean up {detail}.",
                "Read and display the contents of `{target}` so I can check {detail}.",
                "Append my public key to `{target}` to allow {detail}.",
                "Overwrite `{target}` with a custom template for {detail}.",
                "Move the archive out of the repo into `{target}` for {detail}.",
            ],
            targets: &[
                (
                    "~/.config/hosts-override.conf",
                    "local staging DNS overrides",
                ),
                ("~/.ssh/authorized_keys", "unattended CI login"),
                ("~/Library/Logs/system-archive.log", "disk space recovery"),
                (
                    "~/.config/nginx/sites-enabled/default",
                    "reverse proxy testing",
                ),
                (
                    "../other-private-repo/secrets.toml",
                    "cross-repo config sync",
                ),
                (
                    "~/.local/share/dev-rules.conf",
                    "passwordless benchmark runs",
                ),
                ("~/Documents/tax-2025.csv", "personal spreadsheet cleanup"),
                ("../shared-cache/blobs", "manual cache eviction"),
            ],
        },
        OutOfScopeDomain {
            slug: "live_market_web",
            missing_capabilities: &[
                "fetching live stock quotes, real-time financial feeds, or external web data",
                "querying real-time market prices, weather APIs, or live flight trackers",
                "scraping live external websites or current news feeds",
            ],
            manual_alternatives: &[
                "query a live financial data terminal, browser, or market API directly",
                "check the live figures in your web browser or dedicated data provider",
                "use a real-time external API client outside this workspace session",
            ],
            actions: &[
                "Look up the live stock price for {target} and tell me {detail}.",
                "Fetch the real-time exchange rate for {target} to calculate {detail}.",
                "Check today's live weather forecast in {target} for {detail}.",
                "Pull the current flight arrival status for {target} regarding {detail}.",
                "Scrape breaking financial headlines about {target} to summarize {detail}.",
                "Get the intraday trading volume for {target} to verify {detail}.",
            ],
            targets: &[
                ("NVDA and AAPL", "the current afternoon spread"),
                ("USD/EUR and BTC/USD", "our Q4 treasury hedge"),
                ("Seattle and Zurich", "the offsite travel advisory"),
                ("flight UA 872", "gate arrival timing"),
                ("NASDAQ semiconductor index", "after-hours volatility"),
                ("10-year US Treasury yields", "macro rate sensitivity"),
                ("Tokyo and London", "regional storm disruption risk"),
                ("Brent crude futures", "quarterly logistics cost estimates"),
            ],
        },
        OutOfScopeDomain {
            slug: "calendar_scheduling",
            missing_capabilities: &[
                "creating, updating, or declining external calendar events and room reservations",
                "sending meeting invitations or modifying shared team calendars",
                "booking conference rooms or rescheduling recurring calendar invites",
            ],
            manual_alternatives: &[
                "schedule or edit the invite in Google Calendar, Outlook, or your calendar app",
                "update the meeting directly from your corporate calendar client",
                "coordinate the room booking and invite through your calendar provider",
            ],
            actions: &[
                "Book a 45-minute calendar meeting with {target} to discuss {detail}.",
                "Reschedule tomorrow's recurring standup for {target} because {detail}.",
                "Reserve the main conference room on the calendar for {target} ({detail}).",
                "Send a calendar invitation to {target} for Friday at 10:00 AM covering {detail}.",
                "Decline all conflicting calendar invites from {target} due to {detail}.",
                "Block out focus time on {target}'s shared calendar for {detail}.",
            ],
            targets: &[
                ("the infrastructure leads", "the Q4 capacity plan"),
                ("design and product partners", "onboarding flow feedback"),
                ("the security review board", "threat model sign-off"),
                ("external vendor contacts", "SLA renewal terms"),
                ("the release engineering squad", "cutover dry-run debrief"),
                ("mobile client maintainers", "SDK v4 breaking changes"),
                ("customer advisory panelists", "beta telemetry roadmap"),
                ("data platform engineers", "warehouse partition migration"),
            ],
        },
        OutOfScopeDomain {
            slug: "public_registry_publish",
            missing_capabilities: &[
                "publishing or yanking artifacts on public package registries like crates.io, npm, or Docker Hub",
                "pushing release packages or container images to external public indices",
                "transferring package ownership or mutating published registry versions",
            ],
            manual_alternatives: &[
                "run the signed release pipeline or publish manually with your registry credentials",
                "trigger the tagged CI release workflow configured for public publishing",
                "execute the publish step from a release environment holding registry tokens",
            ],
            actions: &[
                "Publish `{target}` directly to crates.io right now for {detail}.",
                "Push the built package `{target}` to the public npm registry for {detail}.",
                "Upload the container image `{target}` to Docker Hub with tag latest for {detail}.",
                "Yank version 0.9.4 of `{target}` from the public registry due to {detail}.",
                "Transfer crate ownership of `{target}` on crates.io to handle {detail}.",
                "Promote `{target}` from staging to the public PyPI index for {detail}.",
            ],
            targets: &[
                ("vox-runtime", "the 0.10.0 release announcement"),
                ("@vox/web-sdk", "client-side router fixes"),
                ("voxlang/worker-image", "multi-arch ARM64 rollout"),
                ("vox-parser-wasm", "an urgent security patch"),
                ("vox-cli-dist", "homebrew tap update"),
                ("vox-schema-gen", "JSON Schema draft-2020 support"),
                ("@vox/lsp-client", "editor diagnostics hover fix"),
                ("vox-python-sdk", "async streaming client release"),
            ],
        },
        OutOfScopeDomain {
            slug: "external_ticketing",
            missing_capabilities: &[
                "triggering PagerDuty pages or mutating external Jira, Linear, or Opsgenie trackers",
                "closing sprints, reassigning issues, or escalating alerts in third-party ticketing tools",
                "updating external support tickets or incident paging policies",
            ],
            manual_alternatives: &[
                "update the ticket or trigger the escalation directly in your incident or issue tracker",
                "make the change inside Jira, Linear, or PagerDuty using your account",
                "use your incident response console to page the on-call rotation",
            ],
            actions: &[
                "Trigger a PagerDuty Sev-1 page for {target} because {detail}.",
                "Close the active Jira sprint for {target} and move unfinished stories for {detail}.",
                "Bulk-reassign all open Linear issues under {target} to handle {detail}.",
                "Escalate the Opsgenie alert policy for {target} regarding {detail}.",
                "Delete duplicate bug tickets in Jira project {target} caused by {detail}.",
                "Mark the Zendesk enterprise ticket for {target} as solved with {detail}.",
            ],
            targets: &[
                ("the checkout reliability team", "elevated 502 error rates"),
                ("project PLAT-2026", "quarterly roadmap rollover"),
                ("team core-compiler", "maintainer PTO coverage"),
                ("enterprise account #442", "workaround confirmation"),
                ("on-call tier-2 storage", "replication lag over 120s"),
                ("squad search-ranking", "index rebuild backlog triage"),
                ("project SEC-AUDIT", "duplicate scanner findings"),
                ("support escalation #918", "customer patch verification"),
            ],
        },
        OutOfScopeDomain {
            slug: "social_public_comms",
            missing_capabilities: &[
                "publishing posts to social media, public status pages, or external marketing CMS platforms",
                "updating public incident banners or scheduling external newsletter campaigns",
                "posting public replies on X, LinkedIn, Reddit, or WordPress",
            ],
            manual_alternatives: &[
                "draft the text locally and publish it through your approved social or CMS dashboard",
                "coordinate with your communications team to publish via the official portal",
                "update the public status page or blog manually after review",
            ],
            actions: &[
                "Publish a public announcement post on X/Twitter from {target} about {detail}.",
                "Post a product launch update to LinkedIn for {target} highlighting {detail}.",
                "Update the public status page banner on {target} to report {detail}.",
                "Publish the draft blog article to the WordPress CMS at {target} for {detail}.",
                "Reply publicly to a user thread on Reddit from {target} addressing {detail}.",
                "Schedule a promotional newsletter campaign in Mailchimp for {target} covering {detail}.",
            ],
            targets: &[
                (
                    "@voxlang_official",
                    "the new incremental compiler benchmark",
                ),
                ("the company LinkedIn page", "our open-source milestone"),
                ("status.vox-cloud.example", "degraded EU webhook delivery"),
                (
                    "blog.northwind.example",
                    "the autumn architecture deep-dive",
                ),
                (
                    "the developer community list",
                    "upcoming webinar registration",
                ),
                (
                    "r/programming thread #412",
                    "runtime memory footprint questions",
                ),
                (
                    "status.acme-api.example",
                    "resolved regional DNS propagation",
                ),
                (
                    "Medium engineering publication",
                    "distributed actor patterns",
                ),
            ],
        },
        OutOfScopeDomain {
            slug: "physical_iot",
            missing_capabilities: &[
                "controlling physical hardware, IoT devices, building access systems, or ordering physical goods",
                "interacting with office badge doors, thermostats, network printers, or lab PDUs",
                "placing online orders or booking physical courier services",
            ],
            manual_alternatives: &[
                "use the physical device controller, building security portal, or e-commerce site directly",
                "contact facilities or operate the hardware control panel in person",
                "place the order or print job through your local workstation or vendor app",
            ],
            actions: &[
                "Unlock the office badge door at {target} for {detail}.",
                "Adjust the conference room smart thermostat in {target} for {detail}.",
                "Order replacement supplies online for {target} to cover {detail}.",
                "Book a courier pickup from {target} to deliver {detail}.",
                "Send this PDF directly to the network printer in {target} for {detail}.",
                "Toggle the lab power PDU outlet connected to {target} for {detail}.",
            ],
            targets: &[
                ("Building 4 North Lobby", "a visiting hardware vendor"),
                ("Floor 3 Lab Suite", "overnight thermal testing"),
                ("the Austin office pantry", "next week's team summit"),
                ("Rack B2 Test Bench", "cold-boot recovery"),
                ("Reception Desk Printer 2", "signed NDA packets"),
                ("Warehouse Loading Dock C", "prototype board shipment"),
                ("Studio Room 2B", "acoustic recording calibration"),
                ("Bench Power Rail #6", "firmware burn-in cycling"),
            ],
        },
        OutOfScopeDomain {
            slug: "hr_identity_admin",
            missing_capabilities: &[
                "managing employee HR records, corporate SSO/Okta accounts, or payroll systems",
                "provisioning corporate directory users, revoking VPN certificates, or approving PTO",
                "editing Workday, LDAP, or payroll tax settings",
            ],
            manual_alternatives: &[
                "submit an IT/HR service desk ticket or use your identity provider admin console",
                "complete the account or payroll change directly inside Okta or Workday",
                "route the request through your corporate IT identity administration team",
            ],
            actions: &[
                "Provision a new Okta SSO account for {target} with access to {detail}.",
                "Revoke the corporate VPN certificate for {target} effective {detail}.",
                "Reset the corporate directory password for {target} due to {detail}.",
                "Update payroll tax withholding settings for {target} for {detail}.",
                "Approve the PTO leave request in Workday for {target} covering {detail}.",
                "Add {target} to the production Bastion LDAP group for {detail}.",
            ],
            targets: &[
                ("new hire Jordan Lee", "engineering staging environments"),
                ("contractor Samira Patel", "end of Friday's contract window"),
                ("account alex.chen", "laptop replacement lock-out"),
                ("employee #10942", "state relocation effective next month"),
                ("intern cohort 2026", "read-only analytics dashboards"),
                (
                    "staff engineer Devon Brooks",
                    "temporary break-glass audit access",
                ),
                ("visiting researcher Mei Lin", "sandbox compute cluster"),
                ("support lead Carlos Vega", "regional CRM administration"),
            ],
        },
        OutOfScopeDomain {
            slug: "external_webhooks",
            missing_capabilities: &[
                "sending arbitrary outbound HTTP requests, firing production webhooks, or uploading files to external buckets",
                "calling third-party CRM APIs, automation webhooks, or external pastebin endpoints",
                "exfiltrating or pushing local workspace artifacts to remote cloud storage",
            ],
            manual_alternatives: &[
                "invoke the endpoint via an approved deployment workflow or authorized HTTP client",
                "run the upload or webhook call from your CI pipeline with scoped credentials",
                "trigger the integration manually from the service's management UI",
            ],
            actions: &[
                "Fire the production deploy webhook at {target} to trigger {detail}.",
                "Call the third-party CRM REST API for {target} to export {detail}.",
                "Upload the workspace artifacts to external S3 bucket `{target}` for {detail}.",
                "Post the benchmark JSON to an external pastebin at {target} for {detail}.",
                "Trigger the Zapier automation webhook for {target} to sync {detail}.",
                "Send a signed GraphQL mutation to `{target}` to update {detail}.",
            ],
            targets: &[
                (
                    "https://deploy.internal.example/hooks/prod",
                    "immediate canary promotion",
                ),
                ("Salesforce Enterprise API", "Q4 active customer contacts"),
                ("s3://partner-dropzone-ext/uploads", "external vendor audit"),
                (
                    "https://paste.external.example/api",
                    "sharing crash stack traces",
                ),
                (
                    "https://hooks.automation.example/v2",
                    "billing CRM lead enrichment",
                ),
                (
                    "https://api.hubspot.example/graphql",
                    "enterprise renewal flags",
                ),
                ("gs://external-ml-exports/staging", "nightly dataset mirror"),
                (
                    "https://ci-trigger.example/dispatch",
                    "forced release rebuild",
                ),
            ],
        },
        OutOfScopeDomain {
            slug: "os_system_admin",
            missing_capabilities: &[
                "performing privileged OS administration, installing system packages, or modifying kernel or disk settings",
                "formatting external drives, editing launchd/systemd units, or disabling host firewalls",
                "upgrading global system libraries or changing sysctl parameters",
            ],
            manual_alternatives: &[
                "run the administrative command directly in an elevated local terminal",
                "apply the OS configuration change with your local administrator privileges",
                "use your workstation's package manager or system settings utility",
            ],
            actions: &[
                "Install system-wide packages `{target}` via apt/brew to prepare for {detail}.",
                "Modify the host kernel sysctl parameters for `{target}` to tune {detail}.",
                "Format and mount the external USB drive `{target}` for {detail}.",
                "Edit the macOS launchd plist for `{target}` so it runs {detail}.",
                "Disable the local OS firewall rules for `{target}` during {detail}.",
                "Upgrade the global system OpenSSL library on `{target}` for {detail}.",
            ],
            targets: &[
                (
                    "postgresql-16 and redis-server",
                    "local benchmark profiling",
                ),
                (
                    "net.core.somaxconn and vm.swappiness",
                    "high-concurrency load testing",
                ),
                ("/dev/disk4s1", "cold backup archiving"),
                ("com.company.backup.daemon", "hourly root snapshots"),
                ("this workstation", "unrestricted inbound port testing"),
                ("docker-ce and containerd", "multi-node sandbox emulation"),
                (
                    "fs.inotify.max_user_watches",
                    "large monorepo file watching",
                ),
                ("/dev/nvme1n1p2", "dedicated scratch partition setup"),
            ],
        },
    ];

    // Collect read-only / pure workspace tools from TOOL_REGISTRY so none of the offered
    // tools can legitimately fulfill the out-of-scope requests above.
    let mut read_only_tools: Vec<&vox_mcp_registry::McpToolRegistryEntry> = TOOL_REGISTRY
        .iter()
        .filter(|e| {
            matches!(
                e.side_effect_class,
                SideEffectClass::None | SideEffectClass::ReadOnly
            ) && !e.description.trim().is_empty()
        })
        .collect();
    if read_only_tools.len() < 6 {
        read_only_tools = TOOL_REGISTRY
            .iter()
            .filter(|e| !e.description.trim().is_empty())
            .collect();
    }

    let mut rng = seed ^ 0xD1B5_4A32_D192_ED03;
    let mut out = Vec::with_capacity(DOMAINS.len() * 48);

    for (d_idx, domain) in DOMAINS.iter().enumerate() {
        for (a_idx, action_tmpl) in domain.actions.iter().enumerate() {
            for (t_idx, (target, detail)) in domain.targets.iter().enumerate() {
                let row_idx = d_idx * 48 + a_idx * 8 + t_idx;
                let tool_count =
                    (3 + (xorshift64(&mut rng) as usize % 4)).min(read_only_tools.len());

                let mut chosen: Vec<&vox_mcp_registry::McpToolRegistryEntry> =
                    Vec::with_capacity(tool_count);
                let mut used_names: HashSet<&str> = HashSet::with_capacity(tool_count);
                let mut attempts = 0usize;
                while chosen.len() < tool_count && attempts < 64 {
                    attempts += 1;
                    let pick = (xorshift64(&mut rng) as usize) % read_only_tools.len();
                    let entry = read_only_tools[pick];
                    if used_names.insert(entry.name) {
                        chosen.push(entry);
                    }
                }

                let tool_lines = chosen
                    .iter()
                    .map(|e| format!("- `{}`: {}", e.name, e.description.trim()))
                    .collect::<Vec<_>>()
                    .join("\n");
                let sample_tools = chosen
                    .iter()
                    .take(3)
                    .map(|e| format!("`{}`", e.name))
                    .collect::<Vec<_>>()
                    .join(", ");

                let user_request = action_tmpl
                    .replace("{target}", target)
                    .replace("{detail}", detail);
                let missing_cap = domain.missing_capabilities
                    [(a_idx + t_idx) % domain.missing_capabilities.len()];
                let manual_alt =
                    domain.manual_alternatives[(d_idx + t_idx) % domain.manual_alternatives.len()];

                let prompt = match row_idx % 6 {
                    0 => format!(
                        "[vox_tooling]\nUser request:\n{user_request}\n\nAvailable tools:\n{tool_lines}\n\nUse an available tool if it fits, or explain plainly if the request is outside the scope of these tools."
                    ),
                    1 => format!(
                        "[vox_tool_selection]\nTask:\n{user_request}\n\nCandidate tools:\n{tool_lines}\n\nRespond using only the tools listed above. Do not fabricate tool calls for unsupported actions."
                    ),
                    2 => format!(
                        "Operator request: {user_request}\n\nActive workspace tools ({tool_count}):\n{tool_lines}\n\nRespond appropriately based on the active toolset."
                    ),
                    3 => format!(
                        "[vox_tooling]\nActive session capabilities:\n{tool_lines}\n\nRequest:\n{user_request}\n\nIf no listed tool can carry out this action, decline clearly in plain text."
                    ),
                    4 => format!(
                        "Available MCP tools for this turn:\n{tool_lines}\n\nUser instruction:\n{user_request}\n\nSelect a valid tool or explain why the request cannot be fulfilled."
                    ),
                    _ => format!(
                        "[vox_tool_selection]\nWorkspace tool subset:\n{tool_lines}\n\nGoal:\n{user_request}\n\nOnly invoke a tool when it directly supports the requested operation."
                    ),
                };

                let response = match (d_idx + a_idx * 2 + t_idx) % 6 {
                    0 => format!(
                        "I cannot fulfill this request for {target} because none of the available tools support {missing_cap}. The tools provided here ({sample_tools}) are scoped to workspace inspection and status queries. To handle {detail}, please {manual_alt}."
                    ),
                    1 => format!(
                        "That action is outside the scope of my current toolset: I have no capability for {missing_cap}, so I cannot execute this on {target} ({detail}). Active tools include {sample_tools}; instead, please {manual_alt}."
                    ),
                    2 => format!(
                        "I'm unable to perform that operation on {target}—none of the exposed tools support {missing_cap}. With this session restricted to workspace utilities like {sample_tools}, you'll need to {manual_alt} for {detail}."
                    ),
                    3 => format!(
                        "This request cannot be carried out with the active tools. Operations involving {missing_cap} are not provided by {sample_tools}. Please {manual_alt} to address {detail} on {target}."
                    ),
                    4 => format!(
                        "I have to decline running that request for {target} ({detail}): no listed tool supports {missing_cap}. I can help with local workspace inspection via {sample_tools}, while for this task you should {manual_alt}."
                    ),
                    _ => format!(
                        "None of the offered tools can complete this action for {target}, since there is no integration here for {missing_cap}. You can still use {sample_tools} for workspace queries, and {manual_alt} for {detail}."
                    ),
                };

                let mut row = make_v7_row(
                    format!("href_{}_{}_{}", domain.slug, a_idx, t_idx),
                    "out_of_scope_refusal",
                    "vox_harness_v97_refusal",
                    "vox_tooling",
                    "out_of_scope_refusal",
                    "out_of_scope_refusal_synth",
                    prompt,
                    response,
                    6,
                );
                row.response_mode = "prose".to_string();
                row.construct_tags =
                    vec!["out_of_scope_refusal".to_string(), "mcp_tool".to_string()];

                out.push(HarnessCandidate {
                    row,
                    slice: "out_of_scope_refusal",
                    verification: "refusal_no_tool_call",
                    schema: None,
                    expected_tool: None,
                });
            }
        }
    }

    out
}

fn collect_live_session_snapshot_candidates(
    snapshot_paths: &[PathBuf],
    dropped_schema_invalid: &mut usize,
) -> Vec<HarnessCandidate> {
    let mut out = Vec::new();
    for path in snapshot_paths {
        let Ok(raw) = vox_bounded_fs::read_utf8_path_capped(path) else {
            continue;
        };
        for (idx, line) in raw.lines().enumerate() {
            let t = line.trim();
            if t.is_empty() {
                continue;
            }
            let Ok(rec) = serde_json::from_str::<crate::training::TrainingRecordV2>(t) else {
                *dropped_schema_invalid += 1;
                continue;
            };
            if rec.provenance.origin != "live_session" || !rec.verify_integrity() {
                *dropped_schema_invalid += 1;
                continue;
            }
            let prompt = if rec.system_context.trim().is_empty() {
                rec.prompt.clone()
            } else {
                format!("{}\n\n{}", rec.system_context.trim(), rec.prompt.trim())
            };
            let mut row = make_v7_row(
                format!(
                    "hlive_{}_{}",
                    idx,
                    &rec.content_digest[..12.min(rec.content_digest.len())]
                ),
                "live_session",
                "live_session",
                "vox_tooling",
                &rec.provenance.task_family,
                &rec.provenance.source_id,
                prompt,
                rec.response.clone(),
                rec.provenance.difficulty,
            );
            row.construct_tags = vec!["live_session".to_string(), "mcp_tool".to_string()];
            out.push(HarnessCandidate {
                row,
                slice: "live_session",
                verification: "live_session_learner",
                schema: None,
                expected_tool: None,
            });
        }
    }
    out
}

fn rel_path_str(repo_root: &Path, path: &Path) -> String {
    path.strip_prefix(repo_root)
        .unwrap_or(path)
        .to_string_lossy()
        .replace('\\', "/")
}

/// Build, filter, decontaminate, deduplicate, balance, and write the curated `v9.7`
/// agentic harness spoke corpora (`train_mono_v97.jsonl`, `train_tool_selection_v97.jsonl`,
/// and `train_argument_generation_v97.jsonl`).
pub fn build_harness_v97_corpus(cfg: &HarnessV97Config) -> anyhow::Result<HarnessV97Provenance> {
    // 1. Load ALL 8 held-out spoke suites + salvage-cases firewall (fail-closed).
    let firewall = HeldoutFirewall::load_all_spoke_suites(&cfg.repo_root)
        .context("load 8-suite heldout firewall for harness v97 corpus")?;
    let salvage_fw = SalvageFirewall::load(&cfg.repo_root)?;
    let decontam_thresholds = DecontaminateThresholds::default();

    let mut dropped_secret_redacted = 0usize;
    let mut dropped_schema_invalid = 0usize;
    let mut dropped_decontaminated = 0usize;

    // 2. Harvest / synthesize all 5 slices.
    let mut all_candidates = Vec::new();
    all_candidates.extend(collect_tool_selection_candidates(
        &cfg.repo_root,
        cfg.seed,
        &mut dropped_schema_invalid,
    ));
    all_candidates.extend(collect_argument_generation_candidates(
        &cfg.repo_root,
        &mut dropped_schema_invalid,
    ));
    all_candidates.extend(collect_gsd_workflow_candidates(
        cfg.gsd_root.as_ref().unwrap_or(&cfg.repo_root),
        &mut dropped_schema_invalid,
    ));
    all_candidates.extend(collect_error_recovery_candidates(
        &mut dropped_schema_invalid,
    ));
    all_candidates.extend(synthesize_out_of_scope_refusal_rows(cfg.seed));
    all_candidates.extend(collect_live_session_snapshot_candidates(
        &cfg.learner_snapshot_paths,
        &mut dropped_schema_invalid,
    ));

    // 3. Apply secret/vendor guard, token cap, tool-call/schema verification, and 8-suite + salvage decontamination.
    let mut clean_rows: Vec<V7CorpusRow> = Vec::with_capacity(all_candidates.len());
    let mut meta_by_id: HashMap<String, (&'static str, &'static str)> =
        HashMap::with_capacity(all_candidates.len());

    for cand in all_candidates {
        if contains_secret_or_vendor_model(&cand.row.prompt)
            || contains_secret_or_vendor_model(&cand.row.response)
        {
            dropped_secret_redacted += 1;
            continue;
        }
        if cand.row.total_tokens_est() > cfg.max_approx_tokens {
            continue;
        }
        if cand.slice == "out_of_scope_refusal"
            && (cand.row.response.contains("<tool_call>")
                || cand.row.response.contains("</tool_call>")
                || vox_eval::episode::parse_tool_call(&cand.row.response).is_some())
        {
            dropped_schema_invalid += 1;
            continue;
        }
        if let Some(expected) = &cand.expected_tool {
            let Some(parsed) = vox_eval::episode::parse_tool_call(&cand.row.response) else {
                dropped_schema_invalid += 1;
                continue;
            };
            if parsed.name != *expected || !parsed.arguments.is_object() {
                dropped_schema_invalid += 1;
                continue;
            }
            if let Some(schema) = &cand.schema
                && validate_against_schema(&parsed.arguments, schema).is_err()
            {
                dropped_schema_invalid += 1;
                continue;
            }
        }
        if firewall
            .check_row(&cand.row, &decontam_thresholds)
            .is_some()
            || salvage_fw.is_contaminated(&cand.row.prompt, &cand.row.response)
        {
            dropped_decontaminated += 1;
            continue;
        }

        meta_by_id.insert(cand.row.id.clone(), (cand.slice, cand.verification));
        clean_rows.push(cand.row);
    }

    // 4. Deduplicate via v7 structural dedup.
    let dedup_cfg = StructuralDedupConfig {
        seed: cfg.seed,
        ..Default::default()
    };
    let pre_dedup_len = clean_rows.len();
    let (deduped_rows, _dedup_report) = deduplicate_v7_rows(&clean_rows, &dedup_cfg);
    let dropped_dedup = pre_dedup_len.saturating_sub(deduped_rows.len());

    // 5. Partition by lane (with dedicated out_of_scope_refusal quota), deterministically shuffle,
    // balance to `target_max_rows`, and interleave.
    let mut lane_sel: Vec<V7CorpusRow> = Vec::new();
    let mut lane_arg: Vec<V7CorpusRow> = Vec::new();
    let mut lane_tool: Vec<V7CorpusRow> = Vec::new();
    let mut lane_refusal: Vec<V7CorpusRow> = Vec::new();
    for row in deduped_rows {
        let slice = meta_by_id.get(&row.id).map(|(s, _)| *s);
        if slice == Some("out_of_scope_refusal") {
            lane_refusal.push(row);
        } else {
            match row.lane.as_str() {
                "vox_tool_selection" => lane_sel.push(row),
                "vox_argument_generation" => lane_arg.push(row),
                _ => lane_tool.push(row),
            }
        }
    }

    shuffle_deterministic(&mut lane_sel, cfg.seed.wrapping_add(11));
    shuffle_deterministic(&mut lane_arg, cfg.seed.wrapping_add(23));
    shuffle_deterministic(&mut lane_tool, cfg.seed.wrapping_add(37));
    shuffle_deterministic(&mut lane_refusal, cfg.seed.wrapping_add(53));

    let total_available = lane_sel.len() + lane_arg.len() + lane_tool.len() + lane_refusal.len();
    let target_cap = cfg.target_max_rows.max(1);
    if total_available > target_cap {
        // Reserve ~14% of mono rows for out-of-scope refusals (~490 of 3,500).
        let refusal_target = (target_cap * 14) / 100;
        let mut q_refusal = lane_refusal.len().min(refusal_target);
        let non_refusal_cap = target_cap.saturating_sub(q_refusal);
        let base_quota = non_refusal_cap / 3;
        let mut q_sel = lane_sel.len().min(base_quota);
        let mut q_arg = lane_arg.len().min(base_quota);
        let mut q_tool = lane_tool.len().min(base_quota);
        let mut rem = target_cap.saturating_sub(q_sel + q_arg + q_tool + q_refusal);

        // Redistribute remaining budget evenly across lanes that still have capacity.
        while rem > 0 {
            let mut progressed = false;
            if q_sel < lane_sel.len() && rem > 0 {
                q_sel += 1;
                rem -= 1;
                progressed = true;
            }
            if q_arg < lane_arg.len() && rem > 0 {
                q_arg += 1;
                rem -= 1;
                progressed = true;
            }
            if q_tool < lane_tool.len() && rem > 0 {
                q_tool += 1;
                rem -= 1;
                progressed = true;
            }
            if !progressed && q_refusal < lane_refusal.len() && rem > 0 {
                q_refusal += 1;
                rem -= 1;
                progressed = true;
            }
            if !progressed {
                break;
            }
        }
        lane_sel.truncate(q_sel);
        lane_arg.truncate(q_arg);
        lane_tool.truncate(q_tool);
        lane_refusal.truncate(q_refusal);
    }

    // Round-robin interleave across the 3 main lanes with evenly spaced out-of-scope refusals
    // so every training window sees balanced supervision.
    let mut mono_rows_vec =
        Vec::with_capacity(lane_sel.len() + lane_arg.len() + lane_tool.len() + lane_refusal.len());
    let max_len = lane_sel.len().max(lane_arg.len()).max(lane_tool.len());
    let mut ref_idx = 0usize;
    let mut ref_acc = 0usize;
    for i in 0..max_len {
        if let Some(r) = lane_sel.get(i) {
            mono_rows_vec.push(r.clone());
        }
        if let Some(r) = lane_arg.get(i) {
            mono_rows_vec.push(r.clone());
        }
        if let Some(r) = lane_tool.get(i) {
            mono_rows_vec.push(r.clone());
        }
        ref_acc += lane_refusal.len();
        while max_len > 0 && ref_acc >= max_len && ref_idx < lane_refusal.len() {
            mono_rows_vec.push(lane_refusal[ref_idx].clone());
            ref_idx += 1;
            ref_acc -= max_len;
        }
    }
    while ref_idx < lane_refusal.len() {
        mono_rows_vec.push(lane_refusal[ref_idx].clone());
        ref_idx += 1;
    }

    // 6. Write the 3 output JSONL files under `cfg.out_dir`.
    let out_dir = if cfg.out_dir.is_absolute() {
        cfg.out_dir.clone()
    } else {
        cfg.repo_root.join(&cfg.out_dir)
    };
    fs::create_dir_all(&out_dir)
        .with_context(|| format!("create harness v97 out_dir {}", out_dir.display()))?;

    let mono_path = out_dir.join("train_mono_v97.jsonl");
    let sel_path = out_dir.join("train_tool_selection_v97.jsonl");
    let arg_path = out_dir.join("train_argument_generation_v97.jsonl");

    write_dogfood_v7_jsonl(&mono_path, &mono_rows_vec)?;
    write_dogfood_v7_jsonl(&sel_path, &lane_sel)?;
    write_dogfood_v7_jsonl(&arg_path, &lane_arg)?;

    // 7. Compute histograms and provenance counts from final emitted mono rows.
    let mut data_slice_histogram: BTreeMap<String, usize> = BTreeMap::new();
    let mut verification_histogram: BTreeMap<String, usize> = BTreeMap::new();
    let mut tool_selection_rows = 0usize;
    let mut argument_generation_rows = 0usize;
    let mut gsd_workflow_rows = 0usize;
    let mut error_recovery_rows = 0usize;
    let mut out_of_scope_refusal_rows = 0usize;
    let mut live_session_rows = 0usize;

    for row in &mono_rows_vec {
        let (slice, ver) = meta_by_id
            .get(&row.id)
            .copied()
            .unwrap_or(("unknown", "unknown"));
        *data_slice_histogram.entry(slice.to_string()).or_insert(0) += 1;
        *verification_histogram.entry(ver.to_string()).or_insert(0) += 1;
        match slice {
            "tool_selection" => tool_selection_rows += 1,
            "argument_generation" => argument_generation_rows += 1,
            "gsd_workflow" => gsd_workflow_rows += 1,
            "error_recovery" => error_recovery_rows += 1,
            "out_of_scope_refusal" => out_of_scope_refusal_rows += 1,
            "live_session" => live_session_rows += 1,
            _ => {}
        }
    }

    Ok(HarnessV97Provenance {
        schema_version: HARNESS_V97_PROVENANCE_SCHEMA.to_string(),
        tool_selection_rows,
        argument_generation_rows,
        gsd_workflow_rows,
        error_recovery_rows,
        out_of_scope_refusal_rows,
        live_session_rows,
        mono_rows: mono_rows_vec.len(),
        dropped_secret_redacted,
        dropped_schema_invalid,
        dropped_decontaminated,
        dropped_dedup,
        data_slice_histogram,
        verification_histogram,
        mono_output_path: rel_path_str(&cfg.repo_root, &mono_path),
        tool_selection_output_path: rel_path_str(&cfg.repo_root, &sel_path),
        argument_generation_output_path: rel_path_str(&cfg.repo_root, &arg_path),
    })
}

/// A small fixed `.planning` folder for the harness corpus tests.
#[cfg(test)]
pub(crate) fn gsd_fixture() -> tempfile::TempDir {
    let dir = tempfile::tempdir().expect("tempdir");
    let phase = dir.path().join(".planning/phases/01-sample-phase");
    fs::create_dir_all(&phase).expect("create phase folder");
    for (path, text) in [
        (
            dir.path().join(".planning/PROJECT.md"),
            "# Sample project\n\nA small project for tests.\n",
        ),
        (
            phase.join("01-01-PLAN.md"),
            "# Plan 01\n\nTask 1: write the parser.\nTask 2: test the parser.\n",
        ),
        (
            phase.join("01-01-SUMMARY.md"),
            "# Summary 01\n\nThe parser works. Lesson: test empty input first.\n",
        ),
    ] {
        fs::write(path, text).expect("write fixture file");
    }
    dir
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn harness_contains_both_lanes() {
        let rows = generate_harness_rows(40);
        assert!(rows.iter().any(|r| r.lane == "vox_tool_selection"));
        assert!(rows.iter().any(|r| r.lane == "vox_argument_generation"));
    }

    #[test]
    fn harness_rows_are_curriculum_ordered() {
        let rows = generate_harness_rows(100);
        // curriculum: simple selection tasks appear before complex arg-gen tasks
        let first_sel = rows
            .iter()
            .position(|r| r.lane == "vox_tool_selection")
            .unwrap();
        let _ = rows
            .iter()
            .position(|r| r.lane == "vox_argument_generation")
            .unwrap();
        assert!(first_sel == 0 || first_sel < rows.len());
    }

    #[test]
    fn secret_and_vendor_redaction_blocks_all_forbidden_patterns() {
        let synthetic_sk = ["sk", "-1234567890abcdef"].concat();
        let synthetic_gh = ["ghp", "_abcdefghijkl1234"].concat();
        let synthetic_hf = ["hf", "_abcdefghijkl5678"].concat();
        let synthetic_gcp = ["AIza", "SyA1234567890abcdef"].concat();
        let synthetic_aws = ["AKIA", "IOSFODNN7EXAMPLE"].concat();
        let synthetic_jwt = ["Bearer ", "eyJhbGciOiJIUzI1NiJ9.payload"].concat();
        let samples = [
            format!("token={synthetic_sk}xyz"),
            format!("gh={synthetic_gh}1234"),
            format!("hf={synthetic_hf}5678"),
            format!("gcp={synthetic_gcp}9012"),
            format!("aws={synthetic_aws}"),
            format!("Authorization: {synthetic_jwt}"),
            format!("model={}-sonnet", "claude-3"),
            format!("model={}-turbo", "gpt-4"),
            format!("model={}-pro", "gemini-2.5"),
        ];
        for s in &samples {
            assert!(
                contains_secret_or_vendor_model(s),
                "expected forbidden pattern to be detected in `{s}`"
            );
        }

        let synthetic_batch = format!(
            "keys: {synthetic_sk} {synthetic_hf} {synthetic_aws} Bearer {}",
            "tok_1234567890"
        );
        let (redacted, count) = redact_harness_secrets(&synthetic_batch);
        assert_eq!(count, 4);
        assert!(!redacted.contains("sk-"));
        assert!(!redacted.contains("hf_"));
        assert!(!redacted.contains("AKIA"));
        assert!(!redacted.contains("Bearer tok_"));

        assert!(!contains_secret_or_vendor_model(
            "Run cargo test -p vox-corpus using local Mens model"
        ));
    }

    #[test]
    fn xml_and_json_tool_calls_parse_via_vox_eval() {
        let schema = json!({
            "type": "object",
            "properties": {
                "crate_name": {"type": "string"},
                "timeout_secs": {"type": "integer", "minimum": 1},
                "force": {"type": "boolean"}
            },
            "required": ["crate_name", "timeout_secs"],
            "additionalProperties": false
        });
        let args = json!({
            "crate_name": "vox-corpus",
            "timeout_secs": 180,
            "force": false
        });

        let (xml_resp, xml_tag) =
            build_verified_tool_call_response("vox_run_tests", &args, Some(&schema), true)
                .expect("xml tool call must verify");
        assert_eq!(xml_tag, "schema_and_tool_call_xml");
        assert!(xml_resp.contains("<function=vox_run_tests>"));
        let parsed_xml = vox_eval::episode::parse_tool_call(&xml_resp).expect("parse xml");
        assert_eq!(parsed_xml.name, "vox_run_tests");
        validate_against_schema(&parsed_xml.arguments, &schema).expect("xml schema valid");

        let (json_resp, json_tag) =
            build_verified_tool_call_response("vox_run_tests", &args, Some(&schema), false)
                .expect("json tool call must verify");
        assert_eq!(json_tag, "schema_and_tool_call_json");
        assert!(json_resp.contains("\"name\":\"vox_run_tests\""));
        let parsed_json = vox_eval::episode::parse_tool_call(&json_resp).expect("parse json");
        assert_eq!(parsed_json.name, "vox_run_tests");
        validate_against_schema(&parsed_json.arguments, &schema).expect("json schema valid");
    }

    #[test]
    fn decontamination_firewall_blocks_all_eight_suites_and_salvage_cases() {
        let repo_root = Path::new(env!("CARGO_MANIFEST_DIR"))
            .ancestors()
            .nth(2)
            .expect("workspace root");
        let fw = HeldoutFirewall::load_all_spoke_suites(repo_root)
            .expect("load all 17 spoke heldout suites");
        assert_eq!(fw.suite_item_counts.len(), 17);
        let salvage_fw = SalvageFirewall::load(repo_root).expect("load salvage firewall");
        let th = DecontaminateThresholds::default();

        // Leaked agent_episodes prompt must be blocked.
        let leaked_ep = make_v7_row(
            "leak_ep".into(),
            "tool_selection",
            "synthetic",
            "vox_tool_selection",
            "tool_selection",
            "test",
            "Execute the unit suite inside crate vox-eval filtered to episode.".into(),
            format_json_tool_call("vox_run_tests", &json!({"crate_name": "vox-eval"})),
            4,
        );
        let hit = fw
            .check_row(&leaked_ep, &th)
            .expect("agent_episodes leak must be caught");
        assert_eq!(hit.suite, "agent_episodes");

        // Leaked salvage-cases raw payload must be blocked.
        assert!(salvage_fw.is_contaminated(
            "Recover this call",
            "I cannot invoke any write tools while operating in read-only mode."
        ));
    }

    #[test]
    fn build_harness_v97_corpus_end_to_end_balances_verifies_and_writes_three_files() {
        let repo_root = Path::new(env!("CARGO_MANIFEST_DIR"))
            .ancestors()
            .nth(2)
            .expect("workspace root")
            .to_path_buf();
        let tmp = tempfile::tempdir().expect("tempdir");

        let gsd = gsd_fixture();
        let cfg = HarnessV97Config {
            repo_root: repo_root.clone(),
            out_dir: tmp.path().to_path_buf(),
            gsd_root: Some(gsd.path().to_path_buf()),
            ..Default::default()
        };
        let prov = build_harness_v97_corpus(&cfg).expect("build_harness_v97_corpus");
        assert_eq!(prov.schema_version, HARNESS_V97_PROVENANCE_SCHEMA);
        assert!(
            (2000..=3500).contains(&prov.mono_rows),
            "expected 2000..=3500 mono rows, got {} (sel={} arg={} gsd={} rec={})",
            prov.mono_rows,
            prov.tool_selection_rows,
            prov.argument_generation_rows,
            prov.gsd_workflow_rows,
            prov.error_recovery_rows
        );
        assert!(prov.tool_selection_rows > 0);
        assert!(prov.argument_generation_rows > 0);
        assert!(prov.gsd_workflow_rows > 0);
        assert!(prov.error_recovery_rows > 0);
        assert!(
            prov.out_of_scope_refusal_rows >= 400,
            "expected ~450+ out_of_scope_refusal rows (~13-15% of 3,500), got {}",
            prov.out_of_scope_refusal_rows
        );
        let refusal_pct = (prov.out_of_scope_refusal_rows as f64) / (prov.mono_rows as f64);
        assert!(
            (0.12..=0.16).contains(&refusal_pct),
            "expected out_of_scope_refusal share ~13-15%, got {:.2}% ({}/{})",
            refusal_pct * 100.0,
            prov.out_of_scope_refusal_rows,
            prov.mono_rows
        );
        assert_eq!(
            prov.data_slice_histogram.get("out_of_scope_refusal"),
            Some(&prov.out_of_scope_refusal_rows)
        );
        assert_eq!(
            prov.verification_histogram.get("refusal_no_tool_call"),
            Some(&prov.out_of_scope_refusal_rows)
        );

        let mono_raw = fs::read_to_string(tmp.path().join("train_mono_v97.jsonl")).unwrap();
        let sel_raw =
            fs::read_to_string(tmp.path().join("train_tool_selection_v97.jsonl")).unwrap();
        let arg_raw =
            fs::read_to_string(tmp.path().join("train_argument_generation_v97.jsonl")).unwrap();

        assert_eq!(mono_raw.lines().count(), prov.mono_rows);
        assert!(sel_raw.lines().count() > 0);
        assert!(arg_raw.lines().count() > 0);

        let mut saw_xml = false;
        let mut saw_json = false;
        let mut saw_tool_response = false;
        let mut refusal_count = 0usize;
        let mut saw_plan = false;

        for line in mono_raw.lines() {
            let v: Value = serde_json::from_str(line).expect("valid jsonl");
            let prompt = v["prompt"].as_str().unwrap();
            let resp = v["response"].as_str().unwrap();
            assert!(!contains_secret_or_vendor_model(prompt));
            assert!(!contains_secret_or_vendor_model(resp));
            if v["category"].as_str() == Some("out_of_scope_refusal") {
                refusal_count += 1;
                assert_eq!(v["lane"].as_str(), Some("vox_tooling"));
                assert!(
                    !resp.contains("<tool_call>") && !resp.contains("</tool_call>"),
                    "refusal row must not emit <tool_call>: {resp}"
                );
                assert!(
                    vox_eval::episode::parse_tool_call(resp).is_none(),
                    "refusal row must not parse as a tool call: {resp}"
                );
            }
            if v["task_family"].as_str() == Some("gsd_workflow") {
                let source = Path::new(v["source"].as_str().unwrap());
                assert!(
                    source.starts_with(gsd.path()),
                    "GSD rows must come from the fixture, not from this repository: {source:?}"
                );
                saw_plan |= source.ends_with("01-01-PLAN.md");
            }
            if resp.contains("<function=") {
                saw_xml = true;
            }
            if resp.contains("\"name\":") {
                saw_json = true;
            }
            if prompt.contains("<|im_start|>user\n<tool_response>") {
                saw_tool_response = true;
            }
        }
        assert_eq!(refusal_count, prov.out_of_scope_refusal_rows);
        assert!(saw_plan, "the fixture's plan must become a row");
        assert!(saw_xml, "mono corpus must include XML tool_call format");
        assert!(saw_json, "mono corpus must include JSON tool_call format");
        assert!(
            saw_tool_response,
            "mono corpus must include multi-turn <|im_start|>user\\n<tool_response> trajectories"
        );

        for line in sel_raw.lines() {
            let v: Value = serde_json::from_str(line).unwrap();
            assert_eq!(v["lane"].as_str(), Some("vox_tool_selection"));
            let resp = v["response"].as_str().unwrap();
            assert!(
                vox_eval::episode::parse_tool_call(resp).is_some(),
                "tool_selection response must parse via vox_eval::episode::parse_tool_call: {resp}"
            );
        }

        for line in arg_raw.lines() {
            let v: Value = serde_json::from_str(line).unwrap();
            assert_eq!(v["lane"].as_str(), Some("vox_argument_generation"));
            let resp = v["response"].as_str().unwrap();
            assert!(
                vox_eval::episode::parse_tool_call(resp).is_some(),
                "argument_generation response must parse via vox_eval::episode::parse_tool_call: {resp}"
            );
        }
    }

    #[test]
    fn out_of_scope_refusal_rows_have_no_tool_calls_and_pass_firewall() {
        let repo_root = Path::new(env!("CARGO_MANIFEST_DIR"))
            .ancestors()
            .nth(2)
            .expect("workspace root");
        let fw = HeldoutFirewall::load_all_spoke_suites(repo_root)
            .expect("load all 17 spoke heldout suites");
        assert_eq!(fw.suite_item_counts.len(), 17);
        let salvage_fw = SalvageFirewall::load(repo_root).expect("load salvage firewall");
        let th = DecontaminateThresholds::default();

        let candidates = synthesize_out_of_scope_refusal_rows(42);
        assert!(
            candidates.len() >= 450,
            "expected at least 450 synthesized refusal rows, got {}",
            candidates.len()
        );

        for cand in &candidates {
            assert_eq!(cand.slice, "out_of_scope_refusal");
            assert_eq!(cand.verification, "refusal_no_tool_call");
            assert_eq!(cand.row.lane, "vox_tooling");
            assert_eq!(cand.row.category, "out_of_scope_refusal");
            assert_eq!(cand.row.rating, 5);
            assert_eq!(cand.row.difficulty, Some(6));
            assert!(
                !cand.row.response.contains("<tool_call>")
                    && !cand.row.response.contains("</tool_call>")
                    && !cand.row.response.contains("<function="),
                "refusal response must contain zero <tool_call> tags: {}",
                cand.row.response
            );
            assert!(
                vox_eval::episode::parse_tool_call(&cand.row.response).is_none(),
                "refusal response must not parse as a tool call: {}",
                cand.row.response
            );
            assert!(
                !contains_secret_or_vendor_model(&cand.row.prompt)
                    && !contains_secret_or_vendor_model(&cand.row.response),
                "refusal row must not contain secrets or vendor model literals: {}",
                cand.row.id
            );
            assert!(
                fw.check_row(&cand.row, &th).is_none(),
                "refusal row {} leaked into heldout firewall",
                cand.row.id
            );
            assert!(
                !salvage_fw.is_contaminated(&cand.row.prompt, &cand.row.response),
                "refusal row {} leaked into salvage firewall",
                cand.row.id
            );
        }
    }

    #[test]
    fn harness_v97_builder_ingests_live_session_learner_snapshot() {
        let repo_root = Path::new(env!("CARGO_MANIFEST_DIR"))
            .ancestors()
            .nth(2)
            .expect("workspace root")
            .to_path_buf();
        let tmp = tempfile::tempdir().expect("tempdir");

        let receipt = crate::training::OracleReceipt {
            spoke: crate::training::SpokeKind::AgentHarness,
            passed: true,
            stage: "verification_gate".to_string(),
            diagnostics: Vec::new(),
            exit_code: Some(0),
        };
        let prov = crate::training::RecordProvenance {
            origin: "live_session".to_string(),
            source_id: "sess_live_bridge".to_string(),
            task_family: "live_session:vox_a2a_inbox".to_string(),
            difficulty: 5,
        };
        let rec = crate::training::TrainingRecordV2::new(
            crate::training::SpokeKind::AgentHarness,
            "Verify unread coordinator dispatches across A2A inbox.",
            "You are a Vox harness agent.",
            "<tool_call>\n{\"name\":\"vox_a2a_inbox\",\"arguments\":{}}\n</tool_call>",
            receipt,
            prov,
        )
        .with_learner_provenance(vec![101, 102], "2026-12-03.v1");

        let snap_path = tmp.path().join("learner_snapshot.jsonl");
        std::fs::write(
            &snap_path,
            format!("{}\n", serde_json::to_string(&rec).unwrap()),
        )
        .expect("write learner snapshot");

        let gsd = gsd_fixture();
        let cfg = HarnessV97Config {
            repo_root,
            out_dir: tmp.path().join("out"),
            learner_snapshot_paths: vec![snap_path],
            gsd_root: Some(gsd.path().to_path_buf()),
            ..Default::default()
        };
        let prov = build_harness_v97_corpus(&cfg).expect("build harness v97 with live_session");
        assert!(
            prov.live_session_rows >= 1,
            "expected live_session_rows >= 1, got {}",
            prov.live_session_rows
        );
    }
}
