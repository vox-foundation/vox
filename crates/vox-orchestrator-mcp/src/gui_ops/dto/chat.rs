//! Wire DTOs for the Axis chat-session surface (plan 07 Task 4).
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ChatSessionDto {
    pub session_id: String,
    pub title: String,
    pub updated_at: String,
    pub message_count: i64,
    pub conversation_id: i64,
    pub repository_id: Option<String>,
    /// Parent session ID when this session was branched from an existing turn (`BRANCH-REWIND-01`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub parent_session_id: Option<String>,
    /// Source message ID in `parent_session_id` where the branch forked (`BRANCH-REWIND-01`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fork_from_message_id: Option<i64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ChatTurnProvenanceDto {
    pub tier: Option<String>,
    pub provider: Option<String>,
    pub endpoint_label: Option<String>,
    pub via_gateway: Option<String>,
    pub resolved_from: Option<String>,
    pub selection_source: Option<String>,
    pub reason: Option<String>,
    pub mode: Option<String>,
    pub top_candidates: Option<serde_json::Value>,
    pub fallback_hops: Option<serde_json::Value>,
    pub repaired_by_model: Option<String>,
    pub ttft_ms: Option<u64>,
    pub tpot_ms: Option<u64>,
    pub tokens_in: Option<u64>,
    pub tokens_out: Option<u64>,
    pub cost_usd: Option<f64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ChatMessageDto {
    pub id: i64,
    pub role: String,
    pub content: String,
    pub created_at: String,
    pub task_id: Option<String>,
    /// Model that produced this message, if recorded at append time.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub model_id: Option<String>,
    /// Turn latency in milliseconds, if recorded at append time (synchronous
    /// chat replies only).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub latency_ms: Option<u64>,
    /// Human-readable reason the model was chosen, if recorded at append time
    /// (synchronous chat replies only).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub selection_reason: Option<String>,
    /// True when the opt-in post-reply grounding check flagged this reply as
    /// low-confidence. `None` when the check was not run.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub grounding_flagged: Option<bool>,
    /// Snapshot VCS (`vox-vcs` / Jujutsu) checkpoint operation ID recorded at turn time (`BRANCH-REWIND-02`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub vcs_checkpoint_op_id: Option<String>,
    /// Challenger model ID when this turn was chosen via Side-by-Side Arena comparison (`ARENA-COMPARE-01`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub arena_challenger_model: Option<String>,
    /// Context compaction audit metadata recorded for this turn (`749 C1`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub compaction_audit: Option<serde_json::Value>,
    /// Posture audit metadata recorded for this turn (`749 C1`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub posture_audit: Option<serde_json::Value>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub provenance: Option<ChatTurnProvenanceDto>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub events: Option<Vec<serde_json::Value>>,
}

/// One candidate arm in a Side-by-Side Arena turn comparison (`ARENA-COMPARE-01`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ArenaCandidateTurnDto {
    pub arm: String,
    pub model_id: String,
    pub content: String,
    pub latency_ms: u64,
    pub ttft_ms: Option<u64>,
    pub selection_reason: Option<String>,
    pub estimated_tokens: usize,
    pub is_local_or_mens: bool,
}

/// Side-by-Side Arena turn comparison result (`ARENA-COMPARE-01`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ArenaTurnComparisonDto {
    pub comparison_id: String,
    pub session_id: String,
    pub prompt: String,
    pub arm_a: ArenaCandidateTurnDto,
    pub arm_b: ArenaCandidateTurnDto,
}

/// Outcome of voting on a Side-by-Side Arena comparison (`ARENA-COMPARE-02`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ArenaVoteOutcomeDto {
    pub comparison_id: String,
    pub session_id: String,
    pub winner: String,
    pub chosen_model_id: String,
    pub persisted_message_id: i64,
    pub quality_a: f64,
    pub quality_b: f64,
    pub quality_delta_winner: f64,
    pub dpo_harvested: bool,
    pub telemetry_queued: bool,
}

/// Outcome of rewinding a chat session to an earlier turn checkpoint (`BRANCH-REWIND-02`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ChatRewindOutcomeDto {
    pub session_id: String,
    pub rewound_to_message_id: i64,
    pub kept_messages: usize,
    pub dropped_messages: usize,
    pub vcs_checkpoint_op_id: String,
}

impl ChatMessageDto {
    /// A stored `conversation_messages` row, with display metadata read back out of its
    /// `payload_json` (unparseable payloads contribute nothing).
    pub fn from_row(
        id: i64,
        role: String,
        content: String,
        created_at: String,
        payload: Option<&str>,
    ) -> Self {
        let v = payload
            .and_then(|p| serde_json::from_str::<serde_json::Value>(p).ok())
            .unwrap_or(serde_json::Value::Null);
        let text = |k: &str| v.get(k).and_then(|x| x.as_str()).map(str::to_string);
        Self {
            id,
            role,
            content,
            created_at,
            task_id: text("task_id"),
            model_id: text("model_id"),
            latency_ms: v.get("latency_ms").and_then(|l| l.as_u64()),
            selection_reason: text("selection_reason"),
            grounding_flagged: v.get("grounding_flagged").and_then(|g| g.as_bool()),
            vcs_checkpoint_op_id: text("vcs_checkpoint_op_id"),
            arena_challenger_model: text("arena_challenger_model"),
            compaction_audit: v.get("compaction_audit").cloned(),
            posture_audit: v.get("posture_audit").cloned(),
            provenance: v
                .get("provenance")
                .and_then(|p| serde_json::from_value(p.clone()).ok()),
            events: v.get("events").and_then(|e| e.as_array().cloned()),
        }
    }
}

/// `payload_json` for an assistant reply: only the fields that are present, or `None` when
/// nothing was recorded.
pub fn reply_metadata_json(
    model_id: Option<&str>,
    latency_ms: Option<u64>,
    selection_reason: Option<&str>,
    grounding_flagged: Option<bool>,
    provenance: Option<&ChatTurnProvenanceDto>,
    events: Option<&[serde_json::Value]>,
) -> Option<String> {
    reply_metadata_json_with_audits(
        model_id,
        latency_ms,
        selection_reason,
        grounding_flagged,
        provenance,
        events,
        None,
        None,
    )
}

/// `payload_json` for an assistant reply including optional compaction and posture
/// audit objects: only the fields that are present, or `None` when nothing was recorded.
#[allow(clippy::too_many_arguments)]
pub fn reply_metadata_json_with_audits(
    model_id: Option<&str>,
    latency_ms: Option<u64>,
    selection_reason: Option<&str>,
    grounding_flagged: Option<bool>,
    provenance: Option<&ChatTurnProvenanceDto>,
    events: Option<&[serde_json::Value]>,
    compaction_audit: Option<&serde_json::Value>,
    posture_audit: Option<&serde_json::Value>,
) -> Option<String> {
    let mut obj = serde_json::Map::new();
    if let Some(m) = model_id {
        obj.insert("model_id".into(), m.into());
    }
    if let Some(l) = latency_ms {
        obj.insert("latency_ms".into(), l.into());
    }
    if let Some(r) = selection_reason {
        obj.insert("selection_reason".into(), r.into());
    }
    if let Some(g) = grounding_flagged {
        obj.insert("grounding_flagged".into(), g.into());
    }
    if let Some(p) = provenance {
        obj.insert(
            "provenance".into(),
            serde_json::to_value(p).unwrap_or(serde_json::Value::Null),
        );
    }
    if let Some(e) = events {
        if !e.is_empty() {
            obj.insert(
                "events".into(),
                serde_json::to_value(e).unwrap_or(serde_json::Value::Null),
            );
        }
    }
    if let Some(audit) = compaction_audit {
        obj.insert("compaction_audit".into(), audit.clone());
    }
    if let Some(audit) = posture_audit {
        obj.insert("posture_audit".into(), audit.clone());
    }
    (!obj.is_empty()).then(|| serde_json::Value::Object(obj).to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn message_dto_reads_display_metadata_from_payload() {
        let payload = reply_metadata_json(
            Some("m/x"),
            Some(842),
            Some("scorer"),
            Some(true),
            None,
            None,
        );
        let dto = ChatMessageDto::from_row(
            1,
            "assistant".into(),
            "hi".into(),
            "now".into(),
            payload.as_deref(),
        );
        assert_eq!(dto.model_id.as_deref(), Some("m/x"));
        assert_eq!(dto.latency_ms, Some(842));
        assert_eq!(dto.selection_reason.as_deref(), Some("scorer"));
        assert_eq!(dto.grounding_flagged, Some(true));
        assert_eq!(dto.task_id, None);
    }

    #[test]
    fn provenance_and_events_round_trip_through_payload_json() {
        let prov = ChatTurnProvenanceDto {
            tier: Some("mesh".into()),
            provider: Some("populi_mesh".into()),
            endpoint_label: Some("iroh:peer-1234".into()),
            via_gateway: None,
            resolved_from: Some("mesh".into()),
            selection_source: Some("decide".into()),
            reason: Some("mesh GPU fastest".into()),
            mode: Some("balanced".into()),
            top_candidates: Some(serde_json::json!([{"id": "mesh/qwen3.5-9b", "score": 0.92}])),
            fallback_hops: None,
            repaired_by_model: None,
            ttft_ms: Some(180),
            tpot_ms: Some(12),
            tokens_in: Some(100),
            tokens_out: Some(50),
            cost_usd: Some(0.0),
        };
        let evs = [serde_json::json!({"kind": "routing_decision", "resolved_from": "mesh"})];
        let payload = reply_metadata_json(
            Some("mesh/qwen3.5-9b"),
            Some(780),
            Some("mesh GPU fastest"),
            Some(false),
            Some(&prov),
            Some(&evs),
        );
        let dto = ChatMessageDto::from_row(
            9,
            "assistant".into(),
            "done".into(),
            "now".into(),
            payload.as_deref(),
        );
        assert_eq!(
            dto.provenance.as_ref().and_then(|p| p.tier.as_deref()),
            Some("mesh")
        );
        assert_eq!(
            dto.provenance
                .as_ref()
                .and_then(|p| p.endpoint_label.as_deref()),
            Some("iroh:peer-1234")
        );
        assert_eq!(dto.events.as_ref().map(|e| e.len()), Some(1));
    }

    #[test]
    fn message_dto_tolerates_missing_or_garbage_payload() {
        for p in [None, Some("not json"), Some("[1,2]")] {
            let dto = ChatMessageDto::from_row(2, "user".into(), "x".into(), "t".into(), p);
            assert!(dto.model_id.is_none() && dto.task_id.is_none() && dto.latency_ms.is_none());
        }
    }

    #[test]
    fn reply_metadata_is_none_when_nothing_was_recorded() {
        assert_eq!(
            reply_metadata_json(None, None, None, None, None, None),
            None
        );
        let j = reply_metadata_json(None, Some(5), None, None, None, None).unwrap();
        assert_eq!(j, r#"{"latency_ms":5}"#);
    }

    #[test]
    fn absent_optionals_are_omitted_from_the_wire() {
        let dto = ChatMessageDto::from_row(3, "user".into(), "hello".into(), "now".into(), None);
        let j = serde_json::to_string(&dto).unwrap();
        for k in [
            "model_id",
            "latency_ms",
            "selection_reason",
            "grounding_flagged",
        ] {
            assert!(!j.contains(k), "{k} absent when None: {j}");
        }
        let back: ChatMessageDto = serde_json::from_str(&j).unwrap();
        assert_eq!(back.content, "hello");
    }

    #[test]
    fn compaction_and_posture_audits_round_trip_from_payload_json() {
        let payload = serde_json::json!({
            "compaction_audit": { "tokens_before": 12000, "tokens_after": 3200, "strategy": "summary" },
            "posture_audit": { "posture": "guarded", "escalated": false }
        })
        .to_string();
        let dto = ChatMessageDto::from_row(
            12,
            "assistant".into(),
            "ok".into(),
            "now".into(),
            Some(&payload),
        );
        assert_eq!(
            dto.compaction_audit,
            Some(serde_json::json!({
                "tokens_before": 12000,
                "tokens_after": 3200,
                "strategy": "summary"
            }))
        );
        assert_eq!(
            dto.posture_audit,
            Some(serde_json::json!({
                "posture": "guarded",
                "escalated": false
            }))
        );
        let wire = serde_json::to_string(&dto).unwrap();
        let round_trip: ChatMessageDto = serde_json::from_str(&wire).unwrap();
        assert_eq!(round_trip.compaction_audit, dto.compaction_audit);
        assert_eq!(round_trip.posture_audit, dto.posture_audit);

        let empty = ChatMessageDto::from_row(13, "user".into(), "hi".into(), "now".into(), None);
        let empty_wire = serde_json::to_string(&empty).unwrap();
        assert!(!empty_wire.contains("compaction_audit"));
        assert!(!empty_wire.contains("posture_audit"));
    }

    #[test]
    fn reply_metadata_json_with_audits_serializes_and_round_trips_audits() {
        assert_eq!(
            reply_metadata_json_with_audits(None, None, None, None, None, None, None, None),
            None
        );

        let compaction = serde_json::json!({ "tokens_saved": 300 });
        let posture = serde_json::json!({ "mode": "guarded" });
        let audits_only = reply_metadata_json_with_audits(
            None,
            None,
            None,
            None,
            None,
            None,
            Some(&compaction),
            Some(&posture),
        );
        let dto_only = ChatMessageDto::from_row(
            14,
            "assistant".into(),
            "ok".into(),
            "now".into(),
            audits_only.as_deref(),
        );
        assert_eq!(dto_only.compaction_audit, Some(compaction.clone()));
        assert_eq!(dto_only.posture_audit, Some(posture.clone()));
        assert_eq!(dto_only.model_id, None);

        let full = reply_metadata_json_with_audits(
            Some("m/audit"),
            Some(99),
            Some("best"),
            Some(false),
            None,
            None,
            Some(&compaction),
            Some(&posture),
        );
        let dto_full = ChatMessageDto::from_row(
            15,
            "assistant".into(),
            "ok".into(),
            "now".into(),
            full.as_deref(),
        );
        assert_eq!(dto_full.model_id.as_deref(), Some("m/audit"));
        assert_eq!(dto_full.latency_ms, Some(99));
        assert_eq!(dto_full.compaction_audit, Some(compaction));
        assert_eq!(dto_full.posture_audit, Some(posture));
    }
}
