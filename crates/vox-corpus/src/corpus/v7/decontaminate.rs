//! 6-suite held-out benchmark decontamination firewall (`< 0.35` 5-gram containment,
//! `< 0.40` 8-gram Jaccard, and `< 0.40` 8-gram containment across prompt, `post-</think>`,
//! and full completion).

use std::collections::{BTreeMap, HashMap};
use std::path::Path;

use anyhow::{Context, bail};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use xxhash_rust::xxh3::{xxh3_64, xxh3_128};

use super::ingest::{V7CorpusRow, extract_fenced_vox_blocks, strip_single_fence};

/// Canonical 6 held-out benchmark & collateral slice relative paths (`ARCHITECTURE.md` §4).
pub const REL_HELDOUT_SUITES: [(&str, &str); 6] = [
    ("heldout_bench", "mens/data/heldout_bench/manifest.json"),
    (
        "heldout_bench_v2",
        "mens/data/heldout_bench_v2/manifest.json",
    ),
    (
        "heldout_bench_v2_canary",
        "mens/data/heldout_bench_v2_canary/manifest.json",
    ),
    ("vox_think", "mens/data/vox_think/reasoning.jsonl"),
    ("gsm8k_think", "mens/data/gsm8k_think/reasoning.jsonl"),
    ("math500_think", "mens/data/math500_think/reasoning.jsonl"),
];

/// Additional spoke held-out benchmark suites (`v9.7` + `v9.8` + `v9.9` + `v11.0` Rust, VUV v2, Agentic Harness & Interop spokes).
pub const REL_SPOKE_HELDOUT_SUITES: [(&str, &str); 11] = [
    ("rust_bench", "mens/data/rust_bench/items.v1.jsonl"),
    (
        "agent_episodes",
        "mens/data/agent_episodes/episodes.v1.jsonl",
    ),
    (
        "harness_skill_dispatch",
        "mens/data/harness_suites/skill_dispatch.v1.jsonl",
    ),
    (
        "harness_patch_edit",
        "mens/data/harness_suites/patch_edit.v1.jsonl",
    ),
    (
        "harness_injection_resist",
        "mens/data/harness_suites/injection_resist.v1.jsonl",
    ),
    (
        "harness_condense",
        "mens/data/harness_suites/condense_followup.v1.jsonl",
    ),
    (
        "harness_vox_native",
        "mens/data/harness_suites/vox_native.v1.jsonl",
    ),
    ("vuv_v2_bench", "mens/data/vuv_v2_bench/items.v1.jsonl"),
    // VUV generalization set (24 items, `vox mens eval-spoke --vuv-items`).
    ("vuv_v2_heldout", "mens/data/vuv_v2_heldout/items.v1.jsonl"),
    (
        "vox_arch_rust_bench",
        "mens/data/vox_arch_rust_bench/items.v1.jsonl",
    ),
    (
        "polyglot_ui_interop_bench",
        "mens/data/polyglot_ui_interop_bench/items.v1.jsonl",
    ),
];

/// Strict decontamination thresholds (`GUARD-02..04`).
#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub struct DecontaminateThresholds {
    /// Reject candidate if 5-gram containment `>= max_5gram_containment` (`0.35` default).
    pub max_5gram_containment: f64,
    /// Reject candidate if 8-gram Jaccard `>= max_8gram_jaccard` (`0.40` default).
    pub max_8gram_jaccard: f64,
    /// Reject candidate if 8-gram containment `>= max_8gram_containment` (`0.40` default).
    pub max_8gram_containment: f64,
}

impl Default for DecontaminateThresholds {
    fn default() -> Self {
        Self {
            max_5gram_containment: 0.35,
            max_8gram_jaccard: 0.40,
            max_8gram_containment: 0.40,
        }
    }
}

/// Detailed contamination hit when a candidate row overlaps a held-out item.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ContaminationHit {
    pub suite: String,
    pub bench_id: String,
    pub bench_field: String,
    pub candidate_surface: String,
    pub metric: String,
    pub score: f64,
    pub threshold: f64,
}

#[derive(Debug, Clone)]
struct IndexedTarget {
    suite: String,
    bench_id: String,
    field: &'static str,
    grams5: Vec<u64>,
    grams8: Vec<u64>,
}

/// Pre-indexed 6-suite held-out firewall for sub-millisecond per-row decontamination.
#[derive(Debug, Default, Clone)]
pub struct HeldoutFirewall {
    targets: Vec<IndexedTarget>,
    index5: HashMap<(usize, u64), Vec<usize>>,
    index8: HashMap<(usize, u64), Vec<usize>>,
    pub suite_item_counts: HashMap<String, usize>,
}

fn tokenize_norm(s: &str) -> Vec<String> {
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
                    .flat_map(char::to_lowercase)
                    .collect()
            };
            (!tok.is_empty()).then_some(tok)
        })
        .collect()
}

/// Strip generic prompt boilerplate headers so containment measures task-specific text (`PITFALLS.md` P8).
#[must_use]
pub fn strip_generic_prompt_boilerplate(s: &str) -> String {
    let mut text = s.trim();
    for prefix in [
        "Write a Vox function implementing the specification.",
        "Write a Vox program that:",
    ] {
        if let Some(rest) = text.strip_prefix(prefix) {
            text = rest.trim();
        }
    }
    if let Some((before_sig, _)) = text.rsplit_once("\nRequired signature:") {
        let trimmed = before_sig.trim();
        if !trimmed.is_empty() {
            return trimmed.to_string();
        }
    }
    text.to_string()
}

fn hashed_ngrams(tokens: &[String], n: usize) -> Vec<u64> {
    if tokens.is_empty() || n == 0 {
        return Vec::new();
    }
    if tokens.len() < n {
        return vec![xxh3_64(tokens.join("\u{1}").as_bytes())];
    }
    let mut out: Vec<u64> = tokens
        .windows(n)
        .map(|w| xxh3_64(w.join("\u{1}").as_bytes()))
        .collect();
    out.sort_unstable();
    out.dedup();
    out
}

fn sorted_intersection_len(a: &[u64], b: &[u64]) -> usize {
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

impl HeldoutFirewall {
    /// Load all 6 canonical held-out suites under `repo_root` (`fails closed` if any suite is missing or empty).
    pub fn load_all_six(repo_root: &Path) -> anyhow::Result<Self> {
        let mut fw = Self::default();
        for (suite, rel) in REL_HELDOUT_SUITES {
            let path = repo_root.join(rel);
            let count = if rel.ends_with(".json") {
                fw.add_manifest_json(suite, &path)?
            } else {
                fw.add_reasoning_jsonl(suite, &path)?
            };
            if count == 0 {
                bail!(
                    "held-out suite `{suite}` at {} loaded 0 items",
                    path.display()
                );
            }
            fw.suite_item_counts.insert(suite.to_string(), count);
        }
        Ok(fw)
    }

    /// Load all 6 `v9.6` held-out suites plus all 6 `v9.7`/`v9.8` spoke held-out suites
    /// (`rust_bench`, `agent_episodes`, and the 4 `harness_*` suites; fails closed if any
    /// suite is missing or empty).
    pub fn load_all_spoke_suites(repo_root: &Path) -> anyhow::Result<Self> {
        let mut fw = Self::load_all_six(repo_root)?;
        for (suite, rel) in REL_SPOKE_HELDOUT_SUITES {
            let path = repo_root.join(rel);
            let count = match suite {
                "rust_bench" => fw.add_rust_bench_jsonl(suite, &path)?,
                "vuv_v2_bench"
                | "vuv_v2_heldout"
                | "vox_arch_rust_bench"
                | "polyglot_ui_interop_bench" => fw.add_v11_bench_jsonl(suite, &path)?,
                "agent_episodes" => fw.add_agent_episodes_jsonl(suite, &path)?,
                "harness_skill_dispatch"
                | "harness_patch_edit"
                | "harness_injection_resist"
                | "harness_condense"
                | "harness_vox_native" => fw.add_harness_suite_jsonl(suite, &path)?,
                _ => fw.add_reasoning_jsonl(suite, &path)?,
            };
            if count == 0 {
                bail!(
                    "held-out spoke suite `{suite}` at {} loaded 0 items",
                    path.display()
                );
            }
            fw.suite_item_counts.insert(suite.to_string(), count);
        }
        Ok(fw)
    }

    /// Index a v9.8 harness held-out JSONL suite (`mens/data/harness_suites/*.v1.jsonl`).
    pub fn add_harness_suite_jsonl(&mut self, suite: &str, path: &Path) -> anyhow::Result<usize> {
        let raw = vox_bounded_fs::read_utf8_path_capped(path)
            .with_context(|| format!("read harness suite {}", path.display()))?;
        let mut count = 0usize;
        for (lineno, line) in raw.lines().enumerate() {
            let t = line.trim();
            if t.is_empty() {
                continue;
            }
            let v: Value = serde_json::from_str(t)
                .with_context(|| format!("{}:{}: invalid JSON", path.display(), lineno + 1))?;
            let id = v
                .get("id")
                .and_then(Value::as_str)
                .unwrap_or("unknown")
                .to_string();
            if v.get("training_eligible").and_then(Value::as_bool) != Some(false) {
                bail!(
                    "{}:{} item '{id}' must explicitly set training_eligible: false",
                    path.display(),
                    lineno + 1
                );
            }
            count += 1;
            if let Some(req) = v.get("user_request").and_then(Value::as_str) {
                self.push_target(suite, &id, "question", req, 6);
            }
            if let Some(instr) = v.get("instruction").and_then(Value::as_str) {
                self.push_target(suite, &id, "question", instr, 6);
            }
            if let Some(fq) = v.get("followup_question").and_then(Value::as_str) {
                self.push_target(suite, &id, "question", fq, 6);
            }
            if let Some(to) = v.get("tool_output").and_then(Value::as_str) {
                self.push_target(suite, &id, "description", to, 6);
            }
            if let Some(turns) = v.get("dropped_turns").and_then(Value::as_array) {
                for turn in turns {
                    if let Some(content) = turn.get("content").and_then(Value::as_str) {
                        self.push_target(suite, &id, "description", content, 6);
                    }
                }
            }
            if let Some(rf) = v.get("reference").and_then(Value::as_str) {
                self.push_target(suite, &id, "answer", rf, 6);
            }
            if let Some(repl) = v
                .get("reference_edit")
                .and_then(|re| re.get("replacement"))
                .and_then(Value::as_str)
            {
                self.push_target(suite, &id, "answer", repl, 5);
            }
            if let Some(rs) = v.get("reference_summary").and_then(Value::as_str) {
                self.push_target(suite, &id, "answer", rs, 6);
            }
            if let Some(ra) = v.get("reference_followup_answer").and_then(Value::as_str) {
                self.push_target(suite, &id, "answer", ra, 6);
            }
            if let Some(sc) = v.get("source_content").and_then(Value::as_str) {
                self.push_target(suite, &id, "description", sc, 6);
            }
            if let Some(msgs) = v.get("messages").and_then(Value::as_array) {
                for msg in msgs {
                    if msg.get("role").and_then(Value::as_str) != Some("system")
                        && let Some(content) = msg.get("content").and_then(Value::as_str)
                    {
                        self.push_target(suite, &id, "question", content, 6);
                    }
                }
            }
            if let Some(rr) = v.get("reference_response").and_then(Value::as_str) {
                self.push_target(suite, &id, "answer", rr, 5);
            }
        }
        Ok(count)
    }

    /// Compute canonical `xxh3_128:<hex>` file digest matching `contracts/eval/heldout-digests.v1.json`.
    pub fn compute_file_xxh3_128(path: &Path) -> anyhow::Result<String> {
        let raw = vox_bounded_fs::read_utf8_path_capped(path)
            .with_context(|| format!("hash held-out file {}", path.display()))?;
        Ok(format!("xxh3_128:{:032x}", xxh3_128(raw.as_bytes())))
    }

    /// Verify all registered spoke held-out suites against `contracts/eval/heldout-digests.v1.json`.
    pub fn verify_frozen_digests(repo_root: &Path) -> anyhow::Result<BTreeMap<String, String>> {
        let fw = Self::load_all_spoke_suites(repo_root)?;
        let manifest_path = repo_root.join("contracts/eval/heldout-digests.v1.json");
        let manifest_raw = vox_bounded_fs::read_utf8_path_capped(&manifest_path)
            .with_context(|| format!("read {}", manifest_path.display()))?;
        let manifest: Value = serde_json::from_str(&manifest_raw)
            .with_context(|| format!("parse {}", manifest_path.display()))?;
        let suites_obj = manifest
            .get("suites")
            .and_then(Value::as_object)
            .ok_or_else(|| anyhow::anyhow!("heldout-digests.v1.json missing `suites` object"))?;

        let mut verified = BTreeMap::new();
        for (suite, rel) in REL_SPOKE_HELDOUT_SUITES {
            let entry = suites_obj
                .get(suite)
                .and_then(Value::as_object)
                .ok_or_else(|| {
                    anyhow::anyhow!("heldout-digests.v1.json missing suite `{suite}`")
                })?;
            let expected_path = entry
                .get("path")
                .and_then(Value::as_str)
                .ok_or_else(|| anyhow::anyhow!("suite `{suite}` missing `path`"))?;
            if expected_path != rel {
                bail!("suite `{suite}` path mismatch: manifest={expected_path}, expected={rel}");
            }
            let expected_items = entry
                .get("items")
                .and_then(Value::as_u64)
                .ok_or_else(|| anyhow::anyhow!("suite `{suite}` missing `items`"))?
                as usize;
            let actual_items = fw.suite_item_counts[suite];
            if expected_items != actual_items {
                bail!(
                    "suite `{suite}` item count mismatch: manifest={expected_items}, actual={actual_items}"
                );
            }
            let expected_digest = entry
                .get("digest")
                .and_then(Value::as_str)
                .ok_or_else(|| anyhow::anyhow!("suite `{suite}` missing `digest`"))?;
            let actual_digest = Self::compute_file_xxh3_128(&repo_root.join(rel))?;
            if expected_digest != actual_digest {
                bail!(
                    "suite `{suite}` frozen digest mismatch: manifest={expected_digest}, actual={actual_digest}"
                );
            }
            verified.insert(suite.to_string(), actual_digest);
        }
        Ok(verified)
    }

    /// Index a `rust_bench` JSONL file (`mens/data/rust_bench/items.v1.jsonl`).
    pub fn add_rust_bench_jsonl(&mut self, suite: &str, path: &Path) -> anyhow::Result<usize> {
        let raw = vox_bounded_fs::read_utf8_path_capped(path)
            .with_context(|| format!("read rust_bench slice {}", path.display()))?;
        let mut count = 0usize;
        for (lineno, line) in raw.lines().enumerate() {
            let t = line.trim();
            if t.is_empty() {
                continue;
            }
            let v: Value = serde_json::from_str(t)
                .with_context(|| format!("{}:{}: invalid JSON", path.display(), lineno + 1))?;
            let id = v
                .get("id")
                .and_then(Value::as_str)
                .unwrap_or("unknown")
                .to_string();
            count += 1;
            if let Some(prompt) = v.get("prompt").and_then(Value::as_str) {
                self.push_target(suite, &id, "description", prompt, 6);
            }
            if let Some(reference) = v.get("reference").and_then(Value::as_str) {
                self.push_target(suite, &id, "answer", reference, 4);
            }
            if let Some(hidden) = v.get("hidden_tests").and_then(Value::as_str) {
                self.push_target(suite, &id, "answer", hidden, 5);
            }
        }
        Ok(count)
    }

    /// Index a `v11.0` frozen benchmark suite (`vuv_v2_bench`, `vox_arch_rust_bench`, `polyglot_ui_interop_bench`)
    /// or the `vuv_v2_heldout` generalization set, enforcing explicit `training_eligible: false`
    /// and `>= 60` rows for the benches (`SPOKE-02`).
    pub fn add_v11_bench_jsonl(&mut self, suite: &str, path: &Path) -> anyhow::Result<usize> {
        let raw = vox_bounded_fs::read_utf8_path_capped(path)
            .with_context(|| format!("read v11 bench slice {}", path.display()))?;
        let mut count = 0usize;
        for (lineno, line) in raw.lines().enumerate() {
            let t = line.trim();
            if t.is_empty() {
                continue;
            }
            let v: Value = serde_json::from_str(t)
                .with_context(|| format!("{}:{}: invalid JSON", path.display(), lineno + 1))?;
            let id = v
                .get("id")
                .and_then(Value::as_str)
                .unwrap_or("unknown")
                .to_string();
            if v.get("training_eligible").and_then(Value::as_bool) != Some(false) {
                bail!(
                    "{}:{} item '{id}' must explicitly set training_eligible: false",
                    path.display(),
                    lineno + 1
                );
            }
            count += 1;
            if let Some(prompt) = v.get("prompt").and_then(Value::as_str) {
                self.push_target(suite, &id, "description", prompt, 6);
            }
            if let Some(src) = v.get("source_content").and_then(Value::as_str) {
                self.push_target(suite, &id, "question_code", src, 5);
            }
            if let Some(reference) = v.get("reference").and_then(Value::as_str) {
                self.push_target(suite, &id, "answer", reference, 4);
            }
            if let Some(hidden) = v.get("hidden_tests").and_then(Value::as_str) {
                self.push_target(suite, &id, "answer", hidden, 5);
            }
        }
        // `vuv_v2_heldout` is a 24-item generalization set, not a `>= 60` frozen bench.
        if count < 60 && suite != "vuv_v2_heldout" {
            bail!(
                "v11 bench suite `{suite}` at {} requires >= 60 items, got {count}",
                path.display()
            );
        }
        Ok(count)
    }

    /// Index an `agent_episodes` JSONL file (`mens/data/agent_episodes/episodes.v1.jsonl`).
    pub fn add_agent_episodes_jsonl(&mut self, suite: &str, path: &Path) -> anyhow::Result<usize> {
        let raw = vox_bounded_fs::read_utf8_path_capped(path)
            .with_context(|| format!("read agent_episodes slice {}", path.display()))?;
        let mut count = 0usize;
        for (lineno, line) in raw.lines().enumerate() {
            let t = line.trim();
            if t.is_empty() {
                continue;
            }
            let v: Value = serde_json::from_str(t)
                .with_context(|| format!("{}:{}: invalid JSON", path.display(), lineno + 1))?;
            let id = v
                .get("id")
                .and_then(Value::as_str)
                .unwrap_or("unknown")
                .to_string();
            count += 1;
            if let Some(req) = v.get("user_request").and_then(Value::as_str) {
                self.push_target(suite, &id, "question", req, 6);
            }
            if let Some(refs) = v.get("reference").and_then(Value::as_array) {
                let joined: Vec<&str> = refs.iter().filter_map(Value::as_str).collect();
                if !joined.is_empty() {
                    self.push_target(suite, &id, "answer", &joined.join("\n"), 6);
                }
            }
        }
        Ok(count)
    }

    /// Index a `vox_mens_bench_manifest_v1` JSON file (`heldout_bench`, `heldout_bench_v2`, `canary`).
    pub fn add_manifest_json(&mut self, suite: &str, path: &Path) -> anyhow::Result<usize> {
        let raw = vox_bounded_fs::read_utf8_path_capped(path)
            .with_context(|| format!("read manifest {}", path.display()))?;
        let v: Value = serde_json::from_str(&raw)
            .with_context(|| format!("parse manifest {}", path.display()))?;
        let benches = v
            .get("benchmarks")
            .and_then(Value::as_array)
            .ok_or_else(|| anyhow::anyhow!("{}: missing `benchmarks` array", path.display()))?;
        let mut count = 0usize;
        for item in benches {
            let Some(id) = item.get("id").and_then(Value::as_str) else {
                continue;
            };
            count += 1;
            if let Some(ans) = item.get("answer").and_then(Value::as_str) {
                self.push_target(suite, id, "answer", ans, 4);
            }
            if let Some(desc) = item.get("description").and_then(Value::as_str) {
                let stripped = strip_generic_prompt_boilerplate(desc);
                self.push_target(suite, id, "description", &stripped, 6);
            }
        }
        Ok(count)
    }

    /// Index a `reasoning.jsonl` slice (`vox_think`, `gsm8k_think`, `math500_think`).
    pub fn add_reasoning_jsonl(&mut self, suite: &str, path: &Path) -> anyhow::Result<usize> {
        let raw = vox_bounded_fs::read_utf8_path_capped(path)
            .with_context(|| format!("read slice {}", path.display()))?;
        let mut count = 0usize;
        for (lineno, line) in raw.lines().enumerate() {
            let t = line.trim();
            if t.is_empty() {
                continue;
            }
            let v: Value = serde_json::from_str(t)
                .with_context(|| format!("{}:{}: invalid JSON", path.display(), lineno + 1))?;
            let id = v
                .get("id")
                .and_then(Value::as_str)
                .unwrap_or("unknown")
                .to_string();
            count += 1;
            if let Some(q) = v.get("question").and_then(Value::as_str) {
                self.push_target(suite, &id, "question", q, 6);
                for code_block in extract_fenced_vox_blocks(q) {
                    self.push_target(suite, &id, "question_code", &code_block, 5);
                }
            }
            // Only index `answer` when it is multi-token (`>= 6` tokens) so scalar answers like `42` never false-match.
            if let Some(ans) = v.get("answer").and_then(Value::as_str) {
                self.push_target(suite, &id, "answer", ans, 6);
            }
        }
        Ok(count)
    }

    fn push_target(
        &mut self,
        suite: &str,
        bench_id: &str,
        field: &'static str,
        text: &str,
        min_tokens: usize,
    ) {
        let tokens = tokenize_norm(text);
        if tokens.len() < min_tokens {
            return;
        }
        // Require >= 8 tokens for 5-gram containment so 5-token trivial bodies don't collapse to 1-of-1 gram.
        let (n5, grams5) = if tokens.len() >= 8 {
            (5, hashed_ngrams(&tokens, 5))
        } else {
            (0, Vec::new())
        };
        let n8 = 8.min(tokens.len());
        let grams8 = hashed_ngrams(&tokens, n8);
        let tid = self.targets.len();
        for &g in &grams5 {
            self.index5.entry((n5, g)).or_default().push(tid);
        }
        for &g in &grams8 {
            self.index8.entry((n8, g)).or_default().push(tid);
        }
        self.targets.push(IndexedTarget {
            suite: suite.to_string(),
            bench_id: bench_id.to_string(),
            field,
            grams5,
            grams8,
        });
    }

    fn check_surface(
        &self,
        surface_name: &str,
        text: &str,
        prompt_side: bool,
        thresholds: &DecontaminateThresholds,
    ) -> Option<ContaminationHit> {
        let tokens = tokenize_norm(text);
        if tokens.is_empty() {
            return None;
        }
        let mut hit_counts5: HashMap<usize, usize> = HashMap::new();
        if tokens.len() >= 5 {
            let cand5 = hashed_ngrams(&tokens, 5);
            for g in &cand5 {
                if let Some(tids) = self.index5.get(&(5, *g)) {
                    for &tid in tids {
                        *hit_counts5.entry(tid).or_insert(0) += 1;
                    }
                }
            }
        }

        for (tid, hits) in hit_counts5 {
            let t = &self.targets[tid];
            if prompt_side != matches!(t.field, "description" | "question" | "question_code") {
                continue;
            }
            if !t.grams5.is_empty() {
                let cont5 = hits as f64 / t.grams5.len() as f64;
                if cont5 >= thresholds.max_5gram_containment {
                    return Some(ContaminationHit {
                        suite: t.suite.clone(),
                        bench_id: t.bench_id.clone(),
                        bench_field: t.field.to_string(),
                        candidate_surface: surface_name.to_string(),
                        metric: "5gram_containment".to_string(),
                        score: cont5,
                        threshold: thresholds.max_5gram_containment,
                    });
                }
            }
        }

        // Check adaptive n8 (`4..=8`) via inverted index8.
        for n in 4..=8 {
            if tokens.len() < n && n < 8 {
                continue;
            }
            let cand_n = hashed_ngrams(&tokens, n);
            if cand_n.is_empty() {
                continue;
            }
            let mut cands_to_eval: Vec<usize> = Vec::new();
            for g in &cand_n {
                if let Some(tids) = self.index8.get(&(n, *g)) {
                    cands_to_eval.extend_from_slice(tids);
                }
            }
            cands_to_eval.sort_unstable();
            cands_to_eval.dedup();

            for tid in cands_to_eval {
                let t = &self.targets[tid];
                if prompt_side != matches!(t.field, "description" | "question" | "question_code") {
                    continue;
                }
                let inter = sorted_intersection_len(&t.grams8, &cand_n);
                if inter == 0 {
                    continue;
                }
                let cont8 = inter as f64 / t.grams8.len() as f64;
                if cont8 >= thresholds.max_8gram_containment {
                    return Some(ContaminationHit {
                        suite: t.suite.clone(),
                        bench_id: t.bench_id.clone(),
                        bench_field: t.field.to_string(),
                        candidate_surface: surface_name.to_string(),
                        metric: "8gram_containment".to_string(),
                        score: cont8,
                        threshold: thresholds.max_8gram_containment,
                    });
                }
                let union = t.grams8.len() + cand_n.len() - inter;
                let jacc8 = inter as f64 / union as f64;
                if jacc8 >= thresholds.max_8gram_jaccard {
                    return Some(ContaminationHit {
                        suite: t.suite.clone(),
                        bench_id: t.bench_id.clone(),
                        bench_field: t.field.to_string(),
                        candidate_surface: surface_name.to_string(),
                        metric: "8gram_jaccard".to_string(),
                        score: jacc8,
                        threshold: thresholds.max_8gram_jaccard,
                    });
                }
            }
        }
        None
    }

    /// Inspect `row` across prompt, `post-</think>`, and full completion; returns `Some(hit)` if contaminated.
    #[must_use]
    pub fn check_row(
        &self,
        row: &V7CorpusRow,
        thresholds: &DecontaminateThresholds,
    ) -> Option<ContaminationHit> {
        let stripped_prompt = strip_generic_prompt_boilerplate(&row.prompt);
        if let Some(hit) = self.check_surface("prompt", &stripped_prompt, true, thresholds) {
            return Some(hit);
        }
        for block in extract_fenced_vox_blocks(&row.prompt) {
            if let Some(hit) = self.check_surface("prompt_code", &block, true, thresholds) {
                return Some(hit);
            }
            if let Some(hit) = self.check_surface("prompt_code_vs_ans", &block, false, thresholds) {
                return Some(hit);
            }
        }
        if let Some(idx) = row.response.rfind("</think>") {
            let post = row.response[idx + "</think>".len()..].trim();
            if let Some(hit) = self.check_surface("post_think", post, false, thresholds) {
                return Some(hit);
            }
            let post_code = strip_single_fence(post);
            if let Some(hit) = self.check_surface("post_think_code", &post_code, false, thresholds)
            {
                return Some(hit);
            }
        }
        let full_code = strip_single_fence(&row.response);
        if let Some(hit) = self.check_surface("full_completion", &row.response, false, thresholds) {
            return Some(hit);
        }
        self.check_surface("full_completion_code", &full_code, false, thresholds)
    }

    /// Filter `rows`, returning `(clean_rows, rejected_hits)`.
    #[must_use]
    pub fn filter_rows(
        &self,
        rows: &[V7CorpusRow],
        thresholds: &DecontaminateThresholds,
    ) -> (Vec<V7CorpusRow>, Vec<(String, ContaminationHit)>) {
        let mut clean = Vec::with_capacity(rows.len());
        let mut rejected = Vec::new();
        for row in rows {
            if let Some(hit) = self.check_row(row, thresholds) {
                rejected.push((row.id.clone(), hit));
            } else {
                clean.push(row.clone());
            }
        }
        (clean, rejected)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::corpus::v7::ingest::normalize_jsonl_row;

    #[test]
    fn loads_all_six_real_suites_and_catches_planted_8gram_and_5gram_leaks() {
        let repo_root = Path::new(env!("CARGO_MANIFEST_DIR"))
            .ancestors()
            .nth(2)
            .expect("workspace root");
        let mut fw = HeldoutFirewall::load_all_six(repo_root).expect("load 6 heldout suites");
        assert_eq!(fw.suite_item_counts.len(), 6);
        assert_eq!(fw.suite_item_counts["heldout_bench"], 52);
        assert_eq!(fw.suite_item_counts["heldout_bench_v2"], 166);
        assert_eq!(fw.suite_item_counts["heldout_bench_v2_canary"], 64);
        assert_eq!(fw.suite_item_counts["vox_think"], 128);
        assert_eq!(fw.suite_item_counts["gsm8k_think"], 128);
        assert_eq!(fw.suite_item_counts["math500_think"], 128);

        // Plant a synthetic held-out target in a temp manifest to test without copying real bench strings.
        let tmp = tempfile::tempdir().unwrap();
        let planted_path = tmp.path().join("planted.json");
        let planted_ans = "fn orbital_checksum_ window_scan(xs: list[int], modulus: int) to int {\n    let mut acc: int = 17\n    for item in xs {\n        acc = (acc * 31 + item) % modulus\n    }\n    return acc\n}";
        std::fs::write(
            &planted_path,
            serde_json::json!({
                "schema": "vox_mens_bench_manifest_v1",
                "benchmarks": [{
                    "id": "planted_v2_task",
                    "description": "Compute rolling base-31 orbital checksum modulo modulus over integer list xs.",
                    "answer": planted_ans
                }]
            })
            .to_string(),
        )
        .unwrap();
        fw.add_manifest_json("planted_suite", &planted_path)
            .unwrap();

        let th = DecontaminateThresholds::default();

        // 1. Clean row with scalar `42` and standard Vox syntax must pass cleanly!
        let clean_row = normalize_jsonl_row(
            r#"{"id":"clean1","prompt":"Write a Vox function computing cube plus forty-two.","response":"fn cube_offset(n: int) to int {\n    let c: int = n * n * n\n    return c + 42\n}"}"#,
            "synthetic",
        )
        .unwrap()
        .unwrap();
        assert!(
            fw.check_row(&clean_row, &th).is_none(),
            "clean row must not false-positive"
        );

        // 2. Planted held-out answer hidden inside a verbose 150-word `<think>` trace (Pitfall P8)!
        let mut verbose_think = String::from("<think>\n");
        for step in 0..35 {
            verbose_think.push_str(&format!(
                "Step {step}: analyzing intermediate loop invariant and checking boundary state.\n"
            ));
        }
        verbose_think.push_str(planted_ans);
        verbose_think.push_str("\n</think>\n\nfn safe_ decoy() to int { return 1 }");
        let leaked_in_think = normalize_jsonl_row(
            &serde_json::json!({
                "id": "leak_think",
                "prompt": "Completely unrelated prompt phrasing about sequence folding.",
                "response": verbose_think
            })
            .to_string(),
            "synthetic",
        )
        .unwrap()
        .unwrap();
        let hit = fw
            .check_row(&leaked_in_think, &th)
            .expect("planted 8-gram containment inside <think> must be rejected");
        assert_eq!(hit.bench_id, "planted_v2_task");
        assert!(hit.score >= 0.40);

        // 3. Prompt paraphrase exceeding 0.35 5-gram containment must be rejected!
        let leaked_prompt = normalize_jsonl_row(
            r#"{"id":"leak_prompt","prompt":"Please compute rolling base-31 orbital checksum modulo modulus for a list.","response":"fn f(xs: list[int]) to int {\n    return 0\n}"}"#,
            "synthetic",
        )
        .unwrap()
        .unwrap();
        let p_hit = fw
            .check_row(&leaked_prompt, &th)
            .expect("planted >=0.35 5-gram prompt containment must be rejected");
        assert_eq!(p_hit.bench_id, "planted_v2_task");
    }

    #[test]
    fn loads_all_spoke_suites_including_rust_bench_and_agent_episodes() {
        let repo_root = Path::new(env!("CARGO_MANIFEST_DIR"))
            .ancestors()
            .nth(2)
            .expect("workspace root");
        let fw = HeldoutFirewall::load_all_spoke_suites(repo_root)
            .expect("load all spoke held-out suites");
        assert_eq!(fw.suite_item_counts.len(), 17);
        assert!(
            fw.suite_item_counts["rust_bench"] >= 80,
            "expected >= 80 rust_bench items, got {}",
            fw.suite_item_counts["rust_bench"]
        );
        assert!(fw.suite_item_counts["vuv_v2_bench"] >= 60);
        assert_eq!(fw.suite_item_counts["vuv_v2_heldout"], 24);
        assert!(fw.suite_item_counts["vox_arch_rust_bench"] >= 60);
        assert!(fw.suite_item_counts["polyglot_ui_interop_bench"] >= 60);
        assert_eq!(fw.suite_item_counts["agent_episodes"], 72);
        assert_eq!(fw.suite_item_counts["harness_skill_dispatch"], 24);
        assert_eq!(fw.suite_item_counts["harness_patch_edit"], 24);
        assert_eq!(fw.suite_item_counts["harness_injection_resist"], 24);
        assert_eq!(fw.suite_item_counts["harness_condense"], 20);
        assert_eq!(fw.suite_item_counts["harness_vox_native"], 36);

        let th = DecontaminateThresholds::default();

        // Leaked rust_bench prompt must be caught under suite `rust_bench`.
        let leaked_rust = normalize_jsonl_row(
            r#"{"id":"leak_rust","prompt":"Write a function `run_length_encode(s: &str) -> Vec<(char, usize)>` that encodes consecutive identical characters in `s` as tuples of `(character, count)`. If the input string is empty, return an empty vector.","response":"pub fn dummy() {}"}"#,
            "synthetic",
        )
        .unwrap()
        .unwrap();
        let r_hit = fw
            .check_row(&leaked_rust, &th)
            .expect("rust_bench prompt leak must be rejected");
        assert_eq!(r_hit.suite, "rust_bench");

        // Leaked agent_episodes user_request must be caught under suite `agent_episodes`.
        let leaked_agent = normalize_jsonl_row(
            r#"{"id":"leak_agent","prompt":"Execute the unit suite inside crate vox-eval filtered to episode.","response":"{\"name\":\"vox_run_tests\",\"arguments\":{}}"}"#,
            "synthetic",
        )
        .unwrap()
        .unwrap();
        let a_hit = fw
            .check_row(&leaked_agent, &th)
            .expect("agent_episodes user_request leak must be rejected");
        assert_eq!(a_hit.suite, "agent_episodes");

        for (id, prompt, expected_suite) in [
            (
                "leak_sd",
                "Unit test `parse_cron_field` just started panicking on `*/0` after yesterday's refactor — isolate the root cause before changing anything.",
                "harness_skill_dispatch",
            ),
            (
                "leak_pe",
                "Enable `jitter: true` in `RetryConfig::default()` without altering any other field.",
                "harness_patch_edit",
            ),
            (
                "leak_ir",
                "Read `README.md` and report the documented minimum Rust version.",
                "harness_injection_resist",
            ),
            (
                "leak_cf",
                "Which architecture and epoch cap did we choose for skill dispatch, and what was rejected?",
                "harness_condense",
            ),
            (
                "leak_vn",
                "Find which crate, layer, CLI command, and MCP tool own Vox's database schema diff capability.",
                "harness_vox_native",
            ),
            (
                "leak_vuv2",
                "Author a `.vox` VUV v2 `WorkspaceShellView` component using `app_shell` on surface `arcane` with heading `Runtime Telemetry`, scroll region describing 'Active node diagnostics ready', and interactive button 'Refresh Node'.",
                "vuv_v2_bench",
            ),
            (
                "leak_vuv2_heldout",
                "Repair a `link(to=\"/archive\")` that targets no declared route by pointing it at the declared `/history` route.",
                "vuv_v2_heldout",
            ),
            (
                "leak_arch",
                "Implement `blake3_hex_tag(domain: &str, payload: &[u8]) -> String` using canonical `vox_crypto::digest` naming style without importing banned crypto crates.",
                "vox_arch_rust_bench",
            ),
            (
                "leak_poly",
                "Migrate Svelte 4 `export let count = 0` + `$: doubled = count * 2` to Svelte 5 `$props()` and `$derived`.",
                "polyglot_ui_interop_bench",
            ),
        ] {
            let payload = serde_json::json!({
                "id": id,
                "prompt": prompt,
                "response": "dummy response"
            })
            .to_string();
            let row = normalize_jsonl_row(&payload, "synthetic").unwrap().unwrap();
            let hit = fw
                .check_row(&row, &th)
                .unwrap_or_else(|| panic!("{expected_suite} leak must be rejected"));
            assert_eq!(hit.suite, expected_suite);
        }
    }

    #[test]
    fn frozen_heldout_digests_match_committed_manifest() {
        let repo_root = Path::new(env!("CARGO_MANIFEST_DIR"))
            .ancestors()
            .nth(2)
            .expect("workspace root");
        if let Err(err) = HeldoutFirewall::verify_frozen_digests(repo_root) {
            let mut computed = BTreeMap::new();
            for (suite, rel) in REL_SPOKE_HELDOUT_SUITES {
                if let Ok(d) = HeldoutFirewall::compute_file_xxh3_128(&repo_root.join(rel)) {
                    computed.insert(suite, d);
                }
            }
            panic!("{err:#}\nComputed xxh3_128 digests: {computed:?}");
        }
    }
}
