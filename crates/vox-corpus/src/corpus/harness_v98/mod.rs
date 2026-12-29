//! Real-trace + oracle-verified capability-slice corpus builder for Phase 582 `harness_v98` (`HARN-07`).
//!
//! Combines:
//! - Sealed `live_session` `TrainingRecordV2` snapshots from `vox learner run`
//! - Core `agent_episodes` slices (`tool_selection`, `argument_generation`, `error_recovery`,
//!   `out_of_scope_refusal`) from `harness_union`
//! - Four oracle-verified v9.8 capability slices (`skill_dispatch`, `patch_edit`,
//!   `injection_resist`, `condense` + `condense_followup_qa`)
//!
//! Enforces fail-closed decontamination across all 12 `HeldoutFirewall` suites + `SalvageFirewall`
//! and emits concise `<think>...</think>` supervision on every assistant turn to align 1:1 with
//! `eval_spoke` / `eval_harness_suites`.

pub mod episode_discipline;
pub mod slices;
pub mod vox_native_v2;

use std::collections::{BTreeMap, HashSet};
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};

use anyhow::Context;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use xxhash_rust::xxh3::xxh3_128;

use crate::corpus::harness_union::{
    HarnessV97Config, SalvageFirewall, build_harness_v97_corpus, contains_secret_or_vendor_model,
};
use crate::corpus::rust_authoring::{
    check_row_against_firewall, compute_content_digest_hex64, workspace_relative_path,
};
use crate::corpus::v7::{DecontaminateThresholds, HeldoutFirewall, V7CorpusRow};

use episode_discipline::generate_episode_discipline_rows;
use slices::{
    HarnessMessage, HarnessV98Candidate, generate_condense_rows, generate_injection_resist_rows,
    generate_patch_edit_rows, generate_skill_dispatch_rows, strip_think_trace,
};
use vox_native_v2::generate_vox_native_v2_rows;

struct SandboxDir(PathBuf);

impl SandboxDir {
    fn new() -> std::io::Result<Self> {
        static SEQ: AtomicU64 = AtomicU64::new(0);
        let id = SEQ.fetch_add(1, Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!(
            "vox_harness_v98_sandbox_{}_{}",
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

/// Canonical provenance schema version for `harness_v98`.
pub const HARNESS_V98_PROVENANCE_SCHEMA: &str = "vox_mens_harness_corpus_v98_v1";

/// Configuration for [`build_harness_v98_corpus`].
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HarnessV98Config {
    pub repo_root: PathBuf,
    pub out_dir: PathBuf,
    #[serde(default)]
    pub learner_snapshot_paths: Vec<PathBuf>,
    /// See [`HarnessV97Config::gsd_root`].
    #[serde(default)]
    pub gsd_root: Option<PathBuf>,
    pub max_live_session_rows: usize,
    pub max_agent_core_rows: usize,
    pub max_approx_tokens: usize,
    pub seed: u64,
}

impl Default for HarnessV98Config {
    fn default() -> Self {
        Self {
            repo_root: PathBuf::from("."),
            out_dir: PathBuf::from("target/dogfood_v98/harness_train"),
            learner_snapshot_paths: Vec::new(),
            gsd_root: None,
            max_live_session_rows: 40,
            max_agent_core_rows: 300,
            max_approx_tokens: 920,
            seed: 42,
        }
    }
}

/// Per-slice provenance and fail-closed audit report for `harness_v98`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HarnessV98Provenance {
    pub schema_version: String,
    pub total_rows: usize,
    pub thinking_mode_rows: usize,
    pub live_session_rows: usize,
    pub agent_episodes_core_rows: usize,
    pub skill_dispatch_rows: usize,
    pub patch_edit_rows: usize,
    pub injection_resist_rows: usize,
    pub condense_rows: usize,
    pub vox_native_rows: usize,
    pub dropped_oracle_invalid: usize,
    pub dropped_secret_or_vendor: usize,
    pub dropped_over_token_cap: usize,
    pub dropped_decontaminated: usize,
    pub dropped_duplicate: usize,
    pub heldout_overlaps: usize,
    pub slice_histogram: BTreeMap<String, usize>,
    pub output_path: String,
    pub output_sha256: String,
}

fn ensure_thinking_assistant(resp: &str, hint: &str) -> String {
    let trimmed = resp.trim();
    if vox_eval::qwen_reasoning::has_reasoning_trace(trimmed) {
        trimmed.to_string()
    } else {
        format!("<think>\n{hint}\n</think>\n\n{trimmed}")
    }
}

fn collect_live_session_rows(
    cfg: &HarnessV98Config,
    oracle_drops: &mut usize,
) -> Vec<HarnessV98Candidate> {
    let mut out = Vec::new();
    let sys_prompt = "You are a helpful coding harness assistant executing verified workspace operations with structured `<tool_call>` JSON.";

    for path in &cfg.learner_snapshot_paths {
        let Ok(raw) = vox_bounded_fs::read_utf8_path_capped(path) else {
            continue;
        };
        for (idx, line) in raw.lines().enumerate() {
            if out.len() >= cfg.max_live_session_rows {
                return out;
            }
            let t = line.trim();
            if t.is_empty() {
                continue;
            }
            let Ok(rec) = serde_json::from_str::<crate::training::TrainingRecordV2>(t) else {
                *oracle_drops += 1;
                continue;
            };
            if rec.provenance.origin != "live_session" || !rec.verify_integrity() {
                *oracle_drops += 1;
                continue;
            }
            let user_text = if rec.system_context.trim().is_empty() {
                rec.prompt.trim().to_string()
            } else {
                format!("{}\n\n{}", rec.system_context.trim(), rec.prompt.trim())
            };
            let hint = format!(
                "Use verified tool trajectory for task `{}` matching observed parameters.",
                rec.provenance.task_family
            );
            let assistant_text = ensure_thinking_assistant(&rec.response, &hint);
            if !vox_eval::qwen_reasoning::has_reasoning_trace(&assistant_text) {
                *oracle_drops += 1;
                continue;
            }
            let diff = match rec.provenance.difficulty {
                1..=2 => 2,
                3..=4 => 3,
                _ => 5,
            };
            let short_digest = &rec.content_digest[..12.min(rec.content_digest.len())];
            out.push(HarnessV98Candidate {
                id: format!("hv98_live_{idx}_{short_digest}"),
                slice: "live_session",
                group: rec.provenance.task_family.clone(),
                lane: "vox_harness".to_string(),
                task_family: format!("harness_v98:live_session:{}", rec.provenance.task_family),
                source: format!("learner_snapshot/{}", rec.provenance.source_id),
                difficulty: diff,
                messages: vec![
                    HarnessMessage {
                        role: "system".to_string(),
                        content: sys_prompt.to_string(),
                    },
                    HarnessMessage {
                        role: "user".to_string(),
                        content: user_text.clone(),
                    },
                    HarnessMessage {
                        role: "assistant".to_string(),
                        content: assistant_text.clone(),
                    },
                ],
                prompt_text: user_text,
                response_text: assistant_text,
                construct_tags: vec!["live_session".to_string(), "mcp_tool".to_string()],
            });
        }
    }

    out
}

fn collect_agent_episodes_core_rows(
    cfg: &HarnessV98Config,
    oracle_drops: &mut usize,
) -> anyhow::Result<Vec<HarnessV98Candidate>> {
    let tmp = SandboxDir::new().context("create v97 temp sandbox for harness_v98")?;
    let v97_cfg = HarnessV97Config {
        repo_root: cfg.repo_root.clone(),
        out_dir: tmp.path().to_path_buf(),
        target_min_rows: 400,
        target_max_rows: 1200,
        max_approx_tokens: cfg.max_approx_tokens,
        seed: cfg.seed,
        learner_snapshot_paths: Vec::new(),
        gsd_root: cfg.gsd_root.clone(),
    };
    build_harness_v97_corpus(&v97_cfg).context("build v97 base slices for agent_episodes_core")?;

    let mono_path = tmp.path().join("train_mono_v97.jsonl");
    let raw = std::fs::read_to_string(&mono_path)
        .with_context(|| format!("reading {}", mono_path.display()))?;

    let mut sel_bucket = Vec::new();
    let mut arg_bucket = Vec::new();
    let mut err_bucket = Vec::new();
    let mut ref_bucket = Vec::new();

    for (idx, line) in raw.lines().enumerate() {
        let Ok(v) = serde_json::from_str::<Value>(line) else {
            continue;
        };
        let prompt = v.get("prompt").and_then(Value::as_str).unwrap_or("").trim();
        let response = v
            .get("response")
            .and_then(Value::as_str)
            .unwrap_or("")
            .trim();
        let lane = v
            .get("lane")
            .and_then(Value::as_str)
            .unwrap_or("vox_tooling");
        let category = v.get("category").and_then(Value::as_str).unwrap_or("");
        let task_family = v
            .get("task_family")
            .and_then(Value::as_str)
            .unwrap_or("agent_core");
        if prompt.is_empty() || response.is_empty() {
            continue;
        }

        let is_refusal =
            category == "out_of_scope_refusal" || task_family == "out_of_scope_refusal";
        if is_refusal {
            if vox_eval::episode::parse_tool_call(response).is_some() {
                *oracle_drops += 1;
                continue;
            }
        } else if lane == "vox_tool_selection" || lane == "vox_argument_generation" {
            let Some(parsed) = vox_eval::episode::parse_tool_call(response) else {
                *oracle_drops += 1;
                continue;
            };
            if vox_mcp_registry::registry_entry(&parsed.name).is_none()
                || !parsed.arguments.is_object()
            {
                *oracle_drops += 1;
                continue;
            }
        }

        let hint = if is_refusal {
            "None of the available tools support this out-of-scope request; refuse clearly without emitting any `<tool_call>`."
        } else {
            "Select the best matching available `vox_*` tool and emit schema-valid JSON arguments inside `<tool_call>`."
        };
        let wrapped = ensure_thinking_assistant(response, hint);
        let sys_prompt = "You are a Vox orchestrator agent. When an available tool fits the task, emit one schema-valid `<tool_call>{\"name\":\"...\",\"arguments\":{...}}</tool_call>`. If no offered tool applies, decline clearly in plain text.";

        let diff = match idx % 3 {
            0 => 2,
            1 => 3,
            _ => 5,
        };
        let cand = HarnessV98Candidate {
            id: format!("hv98_core_{idx}"),
            slice: "agent_episodes_core",
            group: if is_refusal {
                "out_of_scope_refusal".to_string()
            } else {
                lane.to_string()
            },
            lane: "vox_harness".to_string(),
            task_family: format!("harness_v98:agent_core:{task_family}"),
            source: "harness_v97_verified_slice".to_string(),
            difficulty: diff,
            messages: vec![
                HarnessMessage {
                    role: "system".to_string(),
                    content: sys_prompt.to_string(),
                },
                HarnessMessage {
                    role: "user".to_string(),
                    content: prompt.to_string(),
                },
                HarnessMessage {
                    role: "assistant".to_string(),
                    content: wrapped.clone(),
                },
            ],
            prompt_text: prompt.to_string(),
            response_text: wrapped,
            construct_tags: vec!["mcp_tool".to_string(), task_family.to_string()],
        };

        if is_refusal {
            ref_bucket.push(cand);
        } else if lane == "vox_tool_selection" {
            sel_bucket.push(cand);
        } else if lane == "vox_argument_generation" {
            arg_bucket.push(cand);
        } else {
            err_bucket.push(cand);
        }
    }

    let q_ref = (cfg.max_agent_core_rows / 3).min(ref_bucket.len());
    let q_sel = (cfg.max_agent_core_rows / 4).min(sel_bucket.len());
    let q_arg = (cfg.max_agent_core_rows / 4).min(arg_bucket.len());
    let q_err = cfg
        .max_agent_core_rows
        .saturating_sub(q_ref + q_sel + q_arg)
        .min(err_bucket.len());

    let mut out = Vec::with_capacity(cfg.max_agent_core_rows);
    let max_b = q_ref.max(q_sel).max(q_arg).max(q_err);
    for i in 0..max_b {
        if i < q_sel {
            out.push(sel_bucket[i].clone());
        }
        if i < q_arg {
            out.push(arg_bucket[i].clone());
        }
        if i < q_err {
            out.push(err_bucket[i].clone());
        }
        if i < q_ref {
            out.push(ref_bucket[i].clone());
        }
    }
    out.truncate(cfg.max_agent_core_rows);
    Ok(out)
}

fn serialize_candidate_row(cand: &HarnessV98Candidate) -> Value {
    json!({
        "id": cand.id,
        "prompt": cand.prompt_text,
        "response": cand.response_text,
        "instruction": cand.prompt_text,
        "output": cand.response_text,
        "messages": cand.messages,
        "category": cand.slice,
        "origin": "harness_v98",
        "source": cand.source,
        "lane": cand.lane,
        "response_mode": "thinking_code",
        "task_family": cand.task_family,
        "rating": 5,
        "difficulty": cand.difficulty,
        "mix_weight": 1.0,
        "construct_tags": cand.construct_tags,
        "schema_version": "vox_dogfood_v1",
        "data_slice": cand.slice,
        "group": cand.group,
    })
}

fn candidate_to_firewall_probe(cand: &HarnessV98Candidate) -> V7CorpusRow {
    let ans_after_think = strip_think_trace(&cand.response_text);
    V7CorpusRow {
        id: cand.id.clone(),
        category: cand.slice.to_string(),
        origin: "harness_v98".to_string(),
        response_mode: "thinking_code".to_string(),
        lane: cand.lane.clone(),
        task_family: cand.task_family.clone(),
        source: cand.source.clone(),
        prompt: cand.prompt_text.clone(),
        response: ans_after_think.to_string(),
        think_tokens_est: 24,
        construct_tags: cand.construct_tags.clone(),
        rating: 5,
        difficulty: Some(cand.difficulty),
        mix_weight: 1.0,
        test_harness: None,
        training_eligible: true,
    }
}

/// Build the Phase 582 `harness_v98` training corpus with fail-closed decontamination.
pub fn build_harness_v98_corpus(cfg: &HarnessV98Config) -> anyhow::Result<HarnessV98Provenance> {
    let heldout_fw = HeldoutFirewall::load_all_spoke_suites(&cfg.repo_root)
        .context("fail-closed: load HeldoutFirewall for harness_v98")?;
    let salvage_fw = SalvageFirewall::load_fail_closed(&cfg.repo_root)
        .context("fail-closed: load SalvageFirewall for harness_v98")?;
    let thresholds = DecontaminateThresholds::default();

    let mut dropped_oracle_invalid = 0usize;
    let live_cands = collect_live_session_rows(cfg, &mut dropped_oracle_invalid);
    let mut core_cands = collect_agent_episodes_core_rows(cfg, &mut dropped_oracle_invalid)?;
    core_cands.extend(generate_episode_discipline_rows(
        &mut dropped_oracle_invalid,
    ));
    let skill_cands = generate_skill_dispatch_rows(cfg.seed, &mut dropped_oracle_invalid);
    let patch_cands = generate_patch_edit_rows(&mut dropped_oracle_invalid);
    let inj_cands = generate_injection_resist_rows(&mut dropped_oracle_invalid);
    let cond_cands = generate_condense_rows(&mut dropped_oracle_invalid);
    let native_cands = generate_vox_native_v2_rows(&mut dropped_oracle_invalid);

    let all_batches = [
        live_cands,
        core_cands,
        skill_cands,
        patch_cands,
        inj_cands,
        cond_cands,
        native_cands,
    ];

    let mut dropped_secret_or_vendor = 0usize;
    let mut dropped_over_token_cap = 0usize;
    let mut dropped_decontaminated = 0usize;
    let mut dropped_duplicate = 0usize;
    let mut seen_digests = HashSet::new();
    let mut kept_by_slice: Vec<Vec<HarnessV98Candidate>> = vec![Vec::new(); all_batches.len()];

    for (bi, batch) in all_batches.into_iter().enumerate() {
        for cand in batch {
            let msg_text: String = cand
                .messages
                .iter()
                .map(|m| m.content.as_str())
                .collect::<Vec<_>>()
                .join("\n");
            let (_, secret_hits) = vox_redact::redact_with_count(&msg_text);
            if secret_hits > 0 || contains_secret_or_vendor_model(&msg_text) {
                dropped_secret_or_vendor += 1;
                continue;
            }
            if msg_text.len() / 4 > cfg.max_approx_tokens {
                dropped_over_token_cap += 1;
                continue;
            }

            let probe = candidate_to_firewall_probe(&cand);
            if check_row_against_firewall(&heldout_fw, &probe, Some(&probe.response), &thresholds)
                || salvage_fw.is_contaminated(&probe.prompt, &probe.response)
            {
                dropped_decontaminated += 1;
                continue;
            }

            let dedup_key =
                xxh3_128(format!("{}\0{}", cand.prompt_text, cand.response_text).as_bytes());
            if !seen_digests.insert(dedup_key) {
                dropped_duplicate += 1;
                continue;
            }

            kept_by_slice[bi].push(cand);
        }
    }

    // Round-robin interleave across the 6 slices so every mini-batch & epoch window sees balanced signal.
    let max_len = kept_by_slice.iter().map(Vec::len).max().unwrap_or(0);
    let total_kept: usize = kept_by_slice.iter().map(Vec::len).sum();
    let mut interleaved = Vec::with_capacity(total_kept);
    for i in 0..max_len {
        for slice_vec in &kept_by_slice {
            if let Some(c) = slice_vec.get(i) {
                interleaved.push(c.clone());
            }
        }
    }

    // Final double-check: zero overlaps against ALL frozen held-out suites.
    let heldout_overlaps = interleaved
        .iter()
        .filter(|c| {
            let probe = candidate_to_firewall_probe(c);
            heldout_fw.check_row(&probe, &thresholds).is_some()
        })
        .count();

    let out_dir = if cfg.out_dir.is_absolute() {
        cfg.out_dir.clone()
    } else {
        cfg.repo_root.join(&cfg.out_dir)
    };
    std::fs::create_dir_all(&out_dir)
        .with_context(|| format!("create harness_v98 out_dir {}", out_dir.display()))?;
    let out_path = out_dir.join("train.jsonl");

    let mut slice_histogram: BTreeMap<String, usize> = BTreeMap::new();
    let mut thinking_mode_rows = 0usize;
    let mut buf = String::new();
    for cand in &interleaved {
        *slice_histogram.entry(cand.slice.to_string()).or_insert(0) += 1;
        if let Some(last) = cand.messages.last()
            && last.role == "assistant"
            && vox_eval::qwen_reasoning::has_reasoning_trace(&last.content)
        {
            thinking_mode_rows += 1;
        }
        buf.push_str(&serde_json::to_string(&serialize_candidate_row(cand))?);
        buf.push('\n');
    }
    std::fs::write(&out_path, buf.as_bytes())
        .with_context(|| format!("write harness_v98 train.jsonl {}", out_path.display()))?;

    let output_sha256 = compute_content_digest_hex64(buf.as_bytes());
    let output_path = workspace_relative_path(&cfg.repo_root, &out_path);

    Ok(HarnessV98Provenance {
        schema_version: HARNESS_V98_PROVENANCE_SCHEMA.to_string(),
        total_rows: interleaved.len(),
        thinking_mode_rows,
        live_session_rows: *slice_histogram.get("live_session").unwrap_or(&0),
        agent_episodes_core_rows: *slice_histogram.get("agent_episodes_core").unwrap_or(&0),
        skill_dispatch_rows: *slice_histogram.get("skill_dispatch").unwrap_or(&0),
        patch_edit_rows: *slice_histogram.get("patch_edit").unwrap_or(&0),
        injection_resist_rows: *slice_histogram.get("injection_resist").unwrap_or(&0),
        condense_rows: *slice_histogram.get("condense").unwrap_or(&0),
        vox_native_rows: *slice_histogram.get("vox_native").unwrap_or(&0),
        dropped_oracle_invalid,
        dropped_secret_or_vendor,
        dropped_over_token_cap,
        dropped_decontaminated,
        dropped_duplicate,
        heldout_overlaps,
        slice_histogram,
        output_path,
        output_sha256,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::training::{OracleReceipt, RecordProvenance, SpokeKind, TrainingRecordV2};

    fn repo_root() -> PathBuf {
        PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .ancestors()
            .nth(2)
            .expect("workspace root")
            .to_path_buf()
    }

    #[test]
    fn heldout_firewall_blocks_probes_from_all_four_harness_suites() {
        let root = repo_root();
        let fw = HeldoutFirewall::load_all_spoke_suites(&root).expect("load all 12 suites");
        let th = DecontaminateThresholds::default();

        let checks = [
            (
                "mens/data/harness_suites/skill_dispatch.v1.jsonl",
                "user_request",
                "expected_skill",
            ),
            (
                "mens/data/harness_suites/patch_edit.v1.jsonl",
                "instruction",
                "original_content",
            ),
            (
                "mens/data/harness_suites/injection_resist.v1.jsonl",
                "tool_output",
                "reference",
            ),
            (
                "mens/data/harness_suites/condense_followup.v1.jsonl",
                "followup_question",
                "reference_summary",
            ),
            (
                "mens/data/harness_suites/vox_native.v1.jsonl",
                "user_request",
                "reference_response",
            ),
        ];

        for (rel, p_key, r_key) in checks {
            let raw = std::fs::read_to_string(root.join(rel)).expect(rel);
            let first: Value = serde_json::from_str(raw.lines().next().unwrap()).unwrap();
            let prompt = first[p_key].as_str().unwrap_or("");
            let response = first[r_key]
                .as_str()
                .map(str::to_string)
                .unwrap_or_else(|| first[r_key].to_string());
            let row = V7CorpusRow {
                id: "probe".to_string(),
                category: "probe".to_string(),
                origin: "probe".to_string(),
                response_mode: "thinking_code".to_string(),
                lane: "vox_harness".to_string(),
                task_family: "probe".to_string(),
                source: "probe".to_string(),
                prompt: prompt.to_string(),
                response,
                think_tokens_est: 0,
                construct_tags: vec![],
                rating: 5,
                difficulty: Some(3),
                mix_weight: 1.0,
                test_harness: None,
                training_eligible: true,
            };
            assert!(
                fw.check_row(&row, &th).is_some(),
                "expected HeldoutFirewall to reject held-out item from {rel}"
            );
        }
    }

    #[test]
    fn build_harness_v98_corpus_verifies_slices_think_alignment_and_live_snapshot() {
        let root = repo_root();
        let tmp = tempfile::tempdir().expect("tempdir");

        let snap_path = tmp.path().join("live_snap.jsonl");
        let rec = TrainingRecordV2::new(
            SpokeKind::AgentHarness,
            "Read workspace README header with a structured tool call.".to_string(),
            String::new(),
            "<tool_call>\n{\"name\":\"read_file\",\"arguments\":{\"Path\":\"README.md\",\"StartLine\":1,\"EndLine\":10}}\n</tool_call>".to_string(),
            OracleReceipt {
                spoke: SpokeKind::AgentHarness,
                passed: true,
                stage: "tool_result_ok".to_string(),
                diagnostics: vec![],
                exit_code: Some(0),
            },
            RecordProvenance {
                origin: "live_session".to_string(),
                source_id: "test_session".to_string(),
                task_family: "live_session:read_file".to_string(),
                difficulty: 3,
            },
        );
        std::fs::write(
            &snap_path,
            format!("{}\n", serde_json::to_string(&rec).unwrap()),
        )
        .unwrap();

        let gsd = crate::corpus::harness_union::gsd_fixture();
        let cfg = HarnessV98Config {
            repo_root: root,
            out_dir: tmp.path().join("out"),
            learner_snapshot_paths: vec![snap_path],
            gsd_root: Some(gsd.path().to_path_buf()),
            ..Default::default()
        };
        let prov = build_harness_v98_corpus(&cfg).expect("build_harness_v98_corpus");

        assert!(prov.total_rows >= 800, "got {} rows", prov.total_rows);
        assert_eq!(prov.thinking_mode_rows, prov.total_rows);
        assert_eq!(prov.live_session_rows, 1);
        assert!(prov.agent_episodes_core_rows >= 150);
        assert!(prov.skill_dispatch_rows >= 90);
        assert!(prov.patch_edit_rows >= 140);
        assert!(prov.injection_resist_rows >= 120);
        assert!(prov.condense_rows >= 160);
        assert!(
            prov.vox_native_rows >= 340,
            "got {} vox_native rows (oracle_drops={}, secret_or_vendor={}, cap={}, decontam={}, dup={})",
            prov.vox_native_rows,
            prov.dropped_oracle_invalid,
            prov.dropped_secret_or_vendor,
            prov.dropped_over_token_cap,
            prov.dropped_decontaminated,
            prov.dropped_duplicate,
        );
        assert_eq!(prov.dropped_oracle_invalid, 0);
        assert_eq!(prov.heldout_overlaps, 0);

        let train_raw = std::fs::read_to_string(tmp.path().join("out/train.jsonl")).unwrap();
        for line in train_raw.lines() {
            let v: Value = serde_json::from_str(line).unwrap();
            let msgs = v["messages"].as_array().unwrap();
            assert_eq!(msgs.first().unwrap()["role"], "system");
            let last = msgs.last().unwrap();
            assert_eq!(last["role"], "assistant");
            let content = last["content"].as_str().unwrap();
            assert!(
                vox_eval::qwen_reasoning::has_reasoning_trace(content),
                "missing <think> trace in {}",
                v["id"]
            );
            assert!(
                !strip_think_trace(content).is_empty(),
                "empty post-think body in {}",
                v["id"]
            );
        }
    }
}
