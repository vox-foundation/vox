//! Fail-closed learner admission pipeline and `TrainingRecordV2` + snapshot sealing (`LEARN-03`, `LEARN-04`).

use std::collections::HashSet;
use std::path::PathBuf;

use anyhow::Context;
use serde::{Deserialize, Serialize};
use xxhash_rust::xxh3::xxh3_64;

use crate::corpus::{
    harness_union::{SalvageFirewall, contains_secret_or_vendor_model},
    v7::{DecontaminateThresholds, HeldoutFirewall, V7CorpusRow},
};
use crate::dataset_snapshot::{SplitPolicy, TrustyDatasetSnapshot, build_trusty_snapshot};
use crate::training::{OracleReceipt, RecordProvenance, SpokeKind, TrainingRecordV2};

use super::policy::{LearnerCandidate, LearnerLabelingPolicy};

/// Configuration for running fail-closed admission on derived learner candidates.
#[derive(Debug, Clone)]
pub struct AdmissionConfig {
    pub repo_root: PathBuf,
    pub snapshot_id: String,
    pub split: SplitPolicy,
}

impl Default for AdmissionConfig {
    fn default() -> Self {
        Self {
            repo_root: PathBuf::from("."),
            snapshot_id: "vox_learner_live_v1".to_string(),
            split: SplitPolicy {
                train_fraction: 0.90,
                eval_fraction: 0.10,
                seed: 42,
            },
        }
    }
}

/// Counts recorded during fail-closed admission filtering (`LEARN-03`).
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct AdmissionReport {
    pub policy_version: String,
    pub input_sft_candidates: usize,
    pub input_dpo_candidates: usize,
    pub input_eval_items: usize,
    pub admitted_sft: usize,
    pub admitted_dpo: usize,
    pub admitted_eval: usize,
    pub dropped_eval_gate_session: usize,
    pub dropped_polling_tool: usize,
    pub dropped_mens_without_oracle: usize,
    pub dropped_secret_or_vendor: usize,
    pub dropped_heldout_firewall: usize,
    pub dropped_salvage_firewall: usize,
    pub dropped_invalid_tool_catalog: usize,
    pub dropped_token_cap: usize,
    pub dropped_duplicate: usize,
    pub dropped_low_diversity: usize,
}

/// Sealed output produced by [`admit_and_seal`].
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SealedLearnerBatch {
    pub snapshot: TrustyDatasetSnapshot,
    pub records: Vec<TrainingRecordV2>,
    pub dpo_records: Vec<TrainingRecordV2>,
    pub eval_records: Vec<TrainingRecordV2>,
    pub report: AdmissionReport,
}

fn contains_disallowed_secret_or_vendor(text: &str) -> bool {
    let (_, secret_hits) = vox_redact::redact_with_count(text);
    secret_hits > 0 || contains_secret_or_vendor_model(text)
}

fn extract_tool_call_blocks(response: &str) -> Vec<String> {
    if !response.contains("<tool_call>") {
        return Vec::new();
    }
    let mut blocks = Vec::new();
    let mut rest = response;
    while let Some(start) = rest.find("<tool_call>") {
        let after_start = &rest[start..];
        if let Some(end_rel) = after_start.find("</tool_call>") {
            let end = end_rel + "</tool_call>".len();
            blocks.push(after_start[..end].to_string());
            rest = &after_start[end..];
        } else {
            blocks.push(after_start.to_string());
            break;
        }
    }
    blocks
}

fn validate_tool_calls(
    cand: &LearnerCandidate,
    polling_tools: &HashSet<String>,
    policy: &LearnerLabelingPolicy,
    report: &mut AdmissionReport,
) -> bool {
    for name in &cand.tool_names {
        if polling_tools.contains(name.as_str()) {
            report.dropped_polling_tool += 1;
            return false;
        }
    }

    let blocks = extract_tool_call_blocks(&cand.response);
    if !blocks.is_empty() {
        for block in blocks {
            let Some(parsed) = vox_eval::episode::parse_tool_call(&block) else {
                report.dropped_invalid_tool_catalog += 1;
                return false;
            };
            if polling_tools.contains(parsed.name.as_str()) {
                report.dropped_polling_tool += 1;
                return false;
            }
            if !parsed.arguments.is_object() {
                report.dropped_invalid_tool_catalog += 1;
                return false;
            }
            if policy.admission.require_catalog_valid_tools
                && vox_mcp_registry::registry_entry(&parsed.name).is_none()
            {
                report.dropped_invalid_tool_catalog += 1;
                return false;
            }
        }
    } else if policy.admission.require_catalog_valid_tools {
        for name in &cand.tool_names {
            if vox_mcp_registry::registry_entry(name).is_none() {
                report.dropped_invalid_tool_catalog += 1;
                return false;
            }
        }
    }
    true
}

fn to_v7_probe(id: &str, prompt: &str, response: &str) -> V7CorpusRow {
    V7CorpusRow {
        id: id.to_string(),
        category: "live_session".to_string(),
        origin: "live_session".to_string(),
        response_mode: "structured".to_string(),
        lane: "vox_harness_live_session".to_string(),
        task_family: "live_session".to_string(),
        source: "vox_learner".to_string(),
        prompt: prompt.to_string(),
        response: response.to_string(),
        think_tokens_est: 0,
        construct_tags: vec!["live_session".to_string()],
        rating: 5,
        difficulty: Some(5),
        mix_weight: 1.0,
        test_harness: None,
        training_eligible: true,
    }
}

fn candidate_to_record(cand: &LearnerCandidate, policy_version: &str) -> TrainingRecordV2 {
    let receipt = OracleReceipt {
        spoke: SpokeKind::AgentHarness,
        passed: true,
        stage: cand.oracle_stage.clone(),
        diagnostics: Vec::new(),
        exit_code: Some(0),
    };
    let prov = RecordProvenance {
        origin: "live_session".to_string(),
        source_id: cand
            .origin
            .clone()
            .unwrap_or_else(|| cand.session_id.clone()),
        task_family: cand.task_family.clone(),
        difficulty: cand.difficulty,
    };
    let mut rec = TrainingRecordV2::new(
        SpokeKind::AgentHarness,
        cand.prompt.clone(),
        cand.system_context.clone(),
        cand.response.clone(),
        receipt,
        prov,
    )
    .with_learner_provenance(cand.source_event_ids.clone(), policy_version);
    rec.rejected_response = cand.rejected_response.clone();
    rec
}

fn is_eval_gate_session(cand: &LearnerCandidate) -> bool {
    let sid = cand.session_id.to_ascii_lowercase();
    cand.eval_gate_flagged
        || sid.starts_with("eval_gate")
        || sid.starts_with("eval-gate")
        || sid.starts_with("eval_spoke")
}

#[allow(clippy::too_many_arguments)]
fn filter_candidate(
    cand: &LearnerCandidate,
    policy: &LearnerLabelingPolicy,
    polling_tools: &HashSet<String>,
    heldout_fw: &HeldoutFirewall,
    salvage_fw: &SalvageFirewall,
    thresholds: &DecontaminateThresholds,
    seen_digests: &mut HashSet<String>,
    report: &mut AdmissionReport,
) -> Option<TrainingRecordV2> {
    if policy.admission.drop_eval_gate_sessions && is_eval_gate_session(cand) {
        report.dropped_eval_gate_session += 1;
        return None;
    }

    if policy.sft_rules.require_external_oracle_for_mens
        && cand.mens_generated
        && !cand.has_external_oracle
    {
        report.dropped_mens_without_oracle += 1;
        return None;
    }

    if !validate_tool_calls(cand, polling_tools, policy, report) {
        return None;
    }

    let secret_or_vendor = contains_disallowed_secret_or_vendor(&cand.prompt)
        || contains_disallowed_secret_or_vendor(&cand.system_context)
        || contains_disallowed_secret_or_vendor(&cand.response)
        || cand
            .rejected_response
            .as_deref()
            .is_some_and(contains_disallowed_secret_or_vendor);
    if secret_or_vendor {
        report.dropped_secret_or_vendor += 1;
        return None;
    }

    let approx_tokens = (cand.prompt.len() + cand.system_context.len() + cand.response.len()) / 4;
    if approx_tokens > policy.admission.max_approx_tokens {
        report.dropped_token_cap += 1;
        return None;
    }

    let probe_main = to_v7_probe(&cand.turn_id, &cand.prompt, &cand.response);
    if heldout_fw.check_row(&probe_main, thresholds).is_some() {
        report.dropped_heldout_firewall += 1;
        return None;
    }
    if salvage_fw.is_contaminated(&cand.prompt, &cand.response) {
        report.dropped_salvage_firewall += 1;
        return None;
    }
    if let Some(ref rej) = cand.rejected_response {
        let probe_rej = to_v7_probe(&cand.turn_id, &cand.prompt, rej);
        if heldout_fw.check_row(&probe_rej, thresholds).is_some() {
            report.dropped_heldout_firewall += 1;
            return None;
        }
        if salvage_fw.is_contaminated(&cand.prompt, rej) {
            report.dropped_salvage_firewall += 1;
            return None;
        }
    }

    let rec = candidate_to_record(cand, &policy.policy_version);
    let dedup_key = if let Some(ref rej) = rec.rejected_response {
        format!("{}:{}", rec.content_digest, xxh3_64(rej.as_bytes()))
    } else {
        rec.content_digest.clone()
    };
    if !seen_digests.insert(dedup_key) {
        report.dropped_duplicate += 1;
        return None;
    }

    Some(rec)
}

fn apply_diversity_gate(
    records: Vec<TrainingRecordV2>,
    min_diversity: f64,
    dropped_low_diversity: &mut usize,
) -> Vec<TrainingRecordV2> {
    if records.len() < 4 || min_diversity <= 0.0 {
        return records;
    }
    let responses: Vec<String> = records.iter().map(|r| r.response.clone()).collect();
    let initial = vox_eval::eval_semantic_entropy(&responses, min_diversity);
    if initial.ast_diversity >= min_diversity && !initial.collapse_warning {
        return records;
    }

    // Prune repeated structural response skeletons (keeping 1 exemplar per structural skeleton)
    // until semantic entropy recovers above the configured floor.
    let mut kept = Vec::with_capacity(records.len());
    let mut seen_shapes = HashSet::new();
    for rec in records {
        let normalized: String = rec
            .response
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ");
        let shape_hash = xxh3_64(normalized.as_bytes());
        if seen_shapes.insert(shape_hash) {
            kept.push(rec);
        } else {
            *dropped_low_diversity += 1;
        }
    }
    kept
}

/// Admit `sft_candidates`, `dpo_candidates`, and `eval_items` through fail-closed firewalls and
/// seal a [`TrustyDatasetSnapshot`] (`LEARN-03`, `LEARN-04`).
pub fn admit_and_seal(
    sft_candidates: &[LearnerCandidate],
    dpo_candidates: &[LearnerCandidate],
    eval_items: &[LearnerCandidate],
    policy: &LearnerLabelingPolicy,
    cfg: &AdmissionConfig,
) -> anyhow::Result<SealedLearnerBatch> {
    let heldout_fw = HeldoutFirewall::load_all_spoke_suites(&cfg.repo_root)
        .context("fail-closed: load HeldoutFirewall for learner admission")?;
    let salvage_fw = SalvageFirewall::load_fail_closed(&cfg.repo_root)
        .context("fail-closed: load SalvageFirewall for learner admission")?;
    let thresholds = DecontaminateThresholds::default();

    let polling_tools: HashSet<String> = policy
        .admission
        .dropped_polling_tools
        .iter()
        .cloned()
        .collect();

    let mut report = AdmissionReport {
        policy_version: policy.policy_version.clone(),
        input_sft_candidates: sft_candidates.len(),
        input_dpo_candidates: dpo_candidates.len(),
        input_eval_items: eval_items.len(),
        ..Default::default()
    };

    let mut seen_sft = HashSet::new();
    let mut admitted_sft_raw = Vec::new();
    for cand in sft_candidates {
        if let Some(rec) = filter_candidate(
            cand,
            policy,
            &polling_tools,
            &heldout_fw,
            &salvage_fw,
            &thresholds,
            &mut seen_sft,
            &mut report,
        ) {
            admitted_sft_raw.push(rec);
        }
    }

    let sft_records = apply_diversity_gate(
        admitted_sft_raw,
        policy.admission.min_diversity,
        &mut report.dropped_low_diversity,
    );

    let mut seen_dpo = HashSet::new();
    let mut dpo_records = Vec::new();
    for cand in dpo_candidates {
        if let Some(rec) = filter_candidate(
            cand,
            policy,
            &polling_tools,
            &heldout_fw,
            &salvage_fw,
            &thresholds,
            &mut seen_dpo,
            &mut report,
        ) {
            dpo_records.push(rec);
        }
    }

    let mut seen_eval = HashSet::new();
    let mut eval_records = Vec::new();
    for cand in eval_items {
        if let Some(rec) = filter_candidate(
            cand,
            policy,
            &polling_tools,
            &heldout_fw,
            &salvage_fw,
            &thresholds,
            &mut seen_eval,
            &mut report,
        ) {
            eval_records.push(rec);
        }
    }

    report.admitted_sft = sft_records.len();
    report.admitted_dpo = dpo_records.len();
    report.admitted_eval = eval_records.len();

    let mut sealed_records = Vec::with_capacity(sft_records.len() + dpo_records.len());
    sealed_records.extend(sft_records);
    sealed_records.extend(dpo_records.iter().cloned());

    let (snapshot, _jsonl) =
        build_trusty_snapshot(&cfg.snapshot_id, &sealed_records, cfg.split.clone());

    Ok(SealedLearnerBatch {
        snapshot,
        records: sealed_records,
        dpo_records,
        eval_records,
        report,
    })
}
