//! Versioned labeling policy turning [`SessionEpisode`]s into SFT, DPO, and eval rows (`LEARN-02`).

use std::collections::BTreeMap;
use std::path::Path;

use anyhow::Context;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use xxhash_rust::xxh3::xxh3_64;

use crate::corpus::harness_union::format_json_tool_call;

use super::episode_builder::{EpisodeLabel, EpisodeTurn, SessionEpisode};

const DEFAULT_POLICY_YAML: &str =
    include_str!("../../../../../contracts/mens/learner-labeling-policy.v1.yaml");

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SftPolicyRules {
    pub min_positive_score: f64,
    pub max_negative_score: f64,
    pub require_external_oracle_for_mens: bool,
    pub allow_implicit_success_for_non_mens: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DpoPolicyRules {
    pub enabled: bool,
    pub emit_on_auto_dpo_repair: bool,
    pub emit_on_reask_recovery: bool,
    pub min_score_margin: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct EvalPolicyRules {
    pub holdout_session_fraction: f64,
    pub holdout_salt: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AdmissionPolicyRules {
    pub dropped_polling_tools: Vec<String>,
    pub drop_eval_gate_sessions: bool,
    pub min_diversity: f64,
    pub max_approx_tokens: usize,
    pub require_catalog_valid_tools: bool,
}

/// Pure, versioned labeling policy loaded from `contracts/mens/learner-labeling-policy.v1.yaml`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LearnerLabelingPolicy {
    pub schema_version: String,
    pub policy_version: String,
    pub sft_rules: SftPolicyRules,
    pub dpo_rules: DpoPolicyRules,
    pub eval_rules: EvalPolicyRules,
    pub admission: AdmissionPolicyRules,
    pub label_weights: BTreeMap<String, f64>,
}

impl Default for LearnerLabelingPolicy {
    fn default() -> Self {
        Self::from_yaml_str(DEFAULT_POLICY_YAML).expect("embedded learner-labeling-policy.v1.yaml")
    }
}

impl LearnerLabelingPolicy {
    /// Parse a YAML policy document.
    pub fn from_yaml_str(yaml: &str) -> anyhow::Result<Self> {
        let parsed: Self =
            serde_yaml::from_str(yaml).context("parsing learner labeling policy YAML")?;
        anyhow::ensure!(
            parsed.schema_version == "vox.learner_policy.v1",
            "unsupported learner policy schema_version `{}`",
            parsed.schema_version
        );
        anyhow::ensure!(
            !parsed.policy_version.trim().is_empty(),
            "learner policy_version must not be empty"
        );
        Ok(parsed)
    }

    /// Load a YAML policy document from disk.
    pub fn load_from_yaml(path: &Path) -> anyhow::Result<Self> {
        let raw = vox_bounded_fs::read_utf8_path_capped(path)
            .with_context(|| format!("reading learner policy {}", path.display()))?;
        Self::from_yaml_str(&raw)
    }
}

/// Candidate row kind emitted by the pure policy stage before admission checks.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LearnerCandidate {
    pub session_id: String,
    pub turn_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub origin: Option<String>,
    pub prompt: String,
    pub system_context: String,
    pub response: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rejected_response: Option<String>,
    pub score: f64,
    pub mens_generated: bool,
    pub has_external_oracle: bool,
    pub oracle_stage: String,
    pub task_family: String,
    pub difficulty: u8,
    pub eval_gate_flagged: bool,
    #[serde(default)]
    pub tool_names: Vec<String>,
    #[serde(default)]
    pub source_event_ids: Vec<i64>,
}

/// Output of [`derive_candidates`].
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PolicyDerivationResult {
    pub policy_version: String,
    pub sft_candidates: Vec<LearnerCandidate>,
    pub dpo_candidates: Vec<LearnerCandidate>,
    pub eval_items: Vec<LearnerCandidate>,
    pub rejected_negative_turns: usize,
}

/// Deterministic whole-session holdout assignment by salted `xxh3_64` session hash (`LEARN-03`).
#[must_use]
pub fn is_holdout_session(session_id: &str, policy: &LearnerLabelingPolicy) -> bool {
    let frac = policy.eval_rules.holdout_session_fraction;
    if frac <= 0.0 {
        return false;
    }
    if frac >= 1.0 {
        return true;
    }
    let key = format!("{session_id}\0{}", policy.eval_rules.holdout_salt);
    let bucket = (xxh3_64(key.as_bytes()) % 10_000) as f64 / 10_000.0;
    bucket < frac
}

fn is_mens_turn(turn: &EpisodeTurn) -> bool {
    let Some(ref prov) = turn.provenance else {
        return false;
    };
    if prov
        .mens_adapter_digest
        .as_deref()
        .is_some_and(|s| !s.trim().is_empty())
    {
        return true;
    }
    let provider = prov.provider.as_deref().unwrap_or("").to_ascii_lowercase();
    if matches!(
        provider.as_str(),
        "vox_local" | "voxlocal" | "mens" | "ollama"
    ) {
        return true;
    }
    prov.model_id
        .as_deref()
        .is_some_and(|m| m.contains("vox-mens") || m.starts_with("vox-foundation/vox-mens"))
}

fn label_polarity(val: &Value) -> f64 {
    if let Some(n) = val.as_f64() {
        return n;
    }
    if let Some(b) = val.as_bool() {
        return if b { 1.0 } else { -1.0 };
    }
    if let Some(s) = val.as_str() {
        let low = s.trim().to_ascii_lowercase();
        if matches!(
            low.as_str(),
            "up" | "positive" | "pass" | "passed" | "ok" | "true" | "resolved"
        ) {
            return 1.0;
        }
        if matches!(
            low.as_str(),
            "down" | "negative" | "fail" | "failed" | "error" | "false" | "overrule"
        ) {
            return -1.0;
        }
    }
    1.0
}

fn is_external_oracle_source(source: &str) -> bool {
    let low = source.to_ascii_lowercase();
    matches!(
        low.as_str(),
        "verification_gate"
            | "ci"
            | "cargo_test"
            | "rustc"
            | "transcript_oracle"
            | "user_thumbs"
            | "human_feedback"
            | "feedback_store"
            | "feedback_resolved"
            | "eval_oracle"
    )
}

fn score_turn(
    turn: &EpisodeTurn,
    session_labels: &[EpisodeLabel],
    policy: &LearnerLabelingPolicy,
) -> (f64, bool, String) {
    let mut score = 0.0f64;
    let mut has_external_oracle = false;
    let mut stages: Vec<String> = Vec::new();

    for label in turn.labels.iter().chain(session_labels.iter()) {
        let pol = label_polarity(&label.value);
        let weight = policy
            .label_weights
            .get(&label.signal)
            .copied()
            .unwrap_or(0.0);
        // Negative signals defined with negative weights already subtract when polarity > 0;
        // if both weight and polarity are negative, keep it negative.
        let contribution = if weight < 0.0 && pol < 0.0 {
            weight * pol.abs()
        } else {
            weight * pol
        };
        score += contribution * label.confidence.clamp(0.0, 1.0);
        if contribution > 0.0 && is_external_oracle_source(&label.source) {
            has_external_oracle = true;
            stages.push(label.signal.clone());
        }
    }

    if turn.labels.is_empty() && !turn.tool_results.is_empty() {
        let all_ok = turn.tool_results.iter().all(|r| r.succeeded);
        let any_fail = turn.tool_results.iter().any(|r| !r.succeeded);
        if all_ok {
            if turn.imported_external {
                has_external_oracle = true;
                score += 1.0;
                stages.push("tool_result_ok".to_string());
            } else if policy.sft_rules.allow_implicit_success_for_non_mens && !is_mens_turn(turn) {
                score += 0.6;
                stages.push("implicit_tool_ok".to_string());
            }
        } else if any_fail {
            score -= 0.7;
        }
    }

    if let Some(ref end) = turn.turn_end
        && end
            .get("hit_iteration_limit")
            .and_then(Value::as_bool)
            .unwrap_or(false)
    {
        score -= 0.5;
    }

    let oracle_stage = if stages.is_empty() {
        "session_trace_policy".to_string()
    } else {
        stages.join("+")
    };
    (score, has_external_oracle, oracle_stage)
}

fn format_turn_response(turn: &EpisodeTurn) -> Option<(String, Vec<String>)> {
    if !turn.tool_calls.is_empty() {
        let mut rendered = Vec::with_capacity(turn.tool_calls.len());
        let mut names = Vec::with_capacity(turn.tool_calls.len());
        for tc in &turn.tool_calls {
            names.push(tc.name.clone());
            rendered.push(format_json_tool_call(&tc.name, &tc.arguments));
        }
        return Some((rendered.join("\n"), names));
    }
    if !turn.imported_external
        && let Some(last_text) = turn.assistant_texts.iter().rfind(|s| !s.trim().is_empty())
    {
        return Some((last_text.trim().to_string(), Vec::new()));
    }
    None
}

/// Apply `policy` purely over reconstructed [`SessionEpisode`]s to derive SFT, DPO, and eval items.
#[must_use]
pub fn derive_candidates(
    episodes: &[SessionEpisode],
    policy: &LearnerLabelingPolicy,
) -> PolicyDerivationResult {
    let mut sft_candidates = Vec::new();
    let mut dpo_candidates = Vec::new();
    let mut eval_items = Vec::new();
    let mut rejected_negative_turns = 0usize;

    for ep in episodes {
        let holdout = is_holdout_session(&ep.session_id, policy);
        let mut prev_rejected_candidate: Option<(String, f64)> = None;

        for turn in &ep.turns {
            // 1. Harvest structured Auto-DPO repair pairs emitted directly inside labels (`TRACE-04`).
            if policy.dpo_rules.enabled && policy.dpo_rules.emit_on_auto_dpo_repair {
                for label in &turn.labels {
                    if label.signal == "auto_dpo_repair"
                        && let Some(ref meta) = label.metadata
                        && let (Some(prompt), Some(resp), Some(rej)) = (
                            meta.get("prompt").and_then(Value::as_str),
                            meta.get("response").and_then(Value::as_str),
                            meta.get("rejected_response").and_then(Value::as_str),
                        )
                    {
                        let mut cand = LearnerCandidate {
                            session_id: ep.session_id.clone(),
                            turn_id: turn.turn_id.clone(),
                            origin: turn.origin.clone(),
                            prompt: prompt.to_string(),
                            system_context: meta
                                .get("system_context")
                                .and_then(Value::as_str)
                                .unwrap_or(&turn.system_context)
                                .to_string(),
                            response: resp.to_string(),
                            rejected_response: Some(rej.to_string()),
                            score: 1.0,
                            mens_generated: is_mens_turn(turn),
                            has_external_oracle: true,
                            oracle_stage: "auto_dpo_repair".to_string(),
                            task_family: meta
                                .get("provenance")
                                .and_then(|p| p.get("task_family"))
                                .and_then(Value::as_str)
                                .unwrap_or("live_session_dpo")
                                .to_string(),
                            difficulty: 7,
                            eval_gate_flagged: ep.eval_gate_flagged || turn.eval_gate_flagged,
                            tool_names: turn.tool_calls.iter().map(|tc| tc.name.clone()).collect(),
                            source_event_ids: turn.source_event_ids.clone(),
                        };
                        if holdout {
                            eval_items.push(cand);
                        } else {
                            cand.source_event_ids.sort_unstable();
                            cand.source_event_ids.dedup();
                            dpo_candidates.push(cand);
                        }
                    }
                }
            }

            if turn.user_prompt.trim().is_empty() {
                continue;
            }
            let Some((response, tool_names)) = format_turn_response(turn) else {
                continue;
            };
            let (score, has_external_oracle, oracle_stage) =
                score_turn(turn, &ep.session_labels, policy);
            let mens_generated = is_mens_turn(turn);

            if score <= policy.sft_rules.max_negative_score {
                rejected_negative_turns += 1;
                prev_rejected_candidate = Some((response, score));
                continue;
            }

            if score < policy.sft_rules.min_positive_score {
                continue;
            }

            let system_context = if turn.system_context.trim().is_empty() {
                "You are a Vox coding and orchestrator harness assistant.".to_string()
            } else {
                turn.system_context.clone()
            };

            let task_family = if !tool_names.is_empty() {
                format!("live_session:{}", tool_names[0])
            } else {
                "live_session:response".to_string()
            };

            let cand = LearnerCandidate {
                session_id: ep.session_id.clone(),
                turn_id: turn.turn_id.clone(),
                origin: turn.origin.clone(),
                prompt: turn.user_prompt.clone(),
                system_context,
                response: response.clone(),
                rejected_response: None,
                score,
                mens_generated,
                has_external_oracle,
                oracle_stage,
                task_family,
                difficulty: if tool_names.len() > 1 { 6 } else { 4 },
                eval_gate_flagged: ep.eval_gate_flagged || turn.eval_gate_flagged,
                tool_names,
                source_event_ids: turn.source_event_ids.clone(),
            };

            if holdout {
                eval_items.push(cand);
                prev_rejected_candidate = None;
                continue;
            }

            if policy.dpo_rules.enabled
                && policy.dpo_rules.emit_on_reask_recovery
                && let Some((rej_resp, rej_score)) = prev_rejected_candidate.take()
                && (score - rej_score) >= policy.dpo_rules.min_score_margin
                && rej_resp != response
            {
                let mut dpo_cand = cand.clone();
                dpo_cand.rejected_response = Some(rej_resp);
                dpo_candidates.push(dpo_cand);
            }

            sft_candidates.push(cand);
        }
    }

    PolicyDerivationResult {
        policy_version: policy.policy_version.clone(),
        sft_candidates,
        dpo_candidates,
        eval_items,
        rejected_negative_turns,
    }
}
