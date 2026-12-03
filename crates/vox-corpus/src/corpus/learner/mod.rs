//! Automatic Session-Log Learner (`LEARN-01`..`LEARN-04`).
//!
//! Transforms append-only `vox.trace_event.v1` session trace logs and imported Claude Code /
//! Antigravity transcripts (prompts, tool calls/results, and deterministic oracle outcomes only)
//! into deterministic, firewalled, deduplicated `TrainingRecordV2` snapshots.

pub mod admission;
pub mod episode_builder;
pub mod importer;
pub mod policy;

#[cfg(test)]
mod tests;

use std::path::Path;

use anyhow::Context;
use serde::{Deserialize, Serialize};
use serde_json::Value;

pub use admission::{AdmissionConfig, AdmissionReport, SealedLearnerBatch, admit_and_seal};
pub use episode_builder::{
    EpisodeBuildResult, EpisodeLabel, EpisodeToolCall, EpisodeToolResult, EpisodeTurn,
    SessionEpisode, TurnProvenance, build_episodes,
};
pub use importer::{
    import_antigravity_jsonl, import_antigravity_path, import_claude_code_jsonl,
    import_claude_code_path,
};
pub use policy::{
    LearnerCandidate, LearnerLabelingPolicy, PolicyDerivationResult, derive_candidates,
    is_holdout_session,
};

/// Normalized `vox.trace_event.v1` record matching `vox learner export` JSONL and `VoxDb::load_*`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RawTraceEvent {
    #[serde(default)]
    pub id: i64,
    pub session_id: String,
    pub event_type: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub turn_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub trace_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub seq: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub schema_version: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub redaction_version: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub consent_tier: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub actor: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub parent_event_id: Option<i64>,
    #[serde(default)]
    pub created_at_ms: i64,
    #[serde(default)]
    pub payload: Value,
}

#[cfg(feature = "database")]
impl From<vox_db::TraceEventRow> for RawTraceEvent {
    fn from(row: vox_db::TraceEventRow) -> Self {
        let payload = serde_json::from_str::<Value>(&row.payload_json)
            .unwrap_or_else(|_| Value::String(row.payload_json));
        Self {
            id: row.id,
            session_id: row.session_id,
            event_type: row.event_type,
            turn_id: row.turn_id,
            trace_id: row.trace_id,
            seq: row.seq,
            schema_version: row.schema_version,
            redaction_version: row.redaction_version,
            consent_tier: row.consent_tier,
            actor: row.actor,
            parent_event_id: row.parent_event_id,
            created_at_ms: row.created_at_ms,
            payload,
        }
    }
}

/// Load `RawTraceEvent` rows from a JSONL file produced by `vox learner export`.
pub fn load_trace_events_jsonl(path: &Path) -> anyhow::Result<Vec<RawTraceEvent>> {
    let raw = vox_bounded_fs::read_utf8_path_capped(path)
        .with_context(|| format!("reading trace JSONL {}", path.display()))?;
    let mut out = Vec::new();
    for (idx, line) in raw.lines().enumerate() {
        let t = line.trim();
        if t.is_empty() {
            continue;
        }
        let evt: RawTraceEvent = serde_json::from_str(t).with_context(|| {
            format!("parsing trace event line {} in {}", idx + 1, path.display())
        })?;
        out.push(evt);
    }
    Ok(out)
}

/// Full output returned by [`run_learner_pipeline`].
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LearnerPipelineOutput {
    pub episode_build: EpisodeBuildResult,
    pub derivation: PolicyDerivationResult,
    pub sealed: SealedLearnerBatch,
}

/// Execute the pure automatic learner end-to-end: episodes -> policy -> fail-closed admission -> sealed snapshot.
pub fn run_learner_pipeline(
    events: &[RawTraceEvent],
    policy: &LearnerLabelingPolicy,
    cfg: &AdmissionConfig,
) -> anyhow::Result<LearnerPipelineOutput> {
    let episode_build = build_episodes(events);
    let derivation = derive_candidates(&episode_build.episodes, policy);
    let sealed = admit_and_seal(
        &derivation.sft_candidates,
        &derivation.dpo_candidates,
        &derivation.eval_items,
        policy,
        cfg,
    )?;
    Ok(LearnerPipelineOutput {
        episode_build,
        derivation,
        sealed,
    })
}
