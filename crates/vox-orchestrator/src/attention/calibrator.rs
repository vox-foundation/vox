//! Deterministic calibration: turn logged interruption outcomes into a per-channel *gain* offset.
//! Sign convention matches `attention_policy::apply_calibration`, which ADDS the offset to
//! `expected_information_gain_bits` (higher gain ⇒ MORE likely to ask). So a channel that wastes
//! attention (high reject rate) must get a NEGATIVE offset (ask less); a well-received channel
//! gets a small POSITIVE offset (ask a bit more freely). Counts include suppressed-then-logged
//! decisions, satisfying the SSOT's "learn from suppressed interruptions too."

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct ChannelOutcomeCounts {
    pub accepted: u32,
    pub rejected: u32,
    pub suppressed: u32,
}

/// Bounded gain offset in `[-0.15, +0.05]` bits. NEGATIVE = raise the ask bar (channel wastes attention).
/// Applies gentle suppression damping when most candidates are suppressed or deferred so channels
/// like `ChatClarification` (which rarely see explicit `Rejected`) cannot ratchet one-way positive.
#[must_use]
pub fn channel_gain_offset(c: ChannelOutcomeCounts) -> f64 {
    const MIN_SAMPLES: u32 = 5;
    let shown = c.accepted + c.rejected;
    if shown < MIN_SAMPLES {
        if c.suppressed >= MIN_SAMPLES {
            return (-0.01 * (c.suppressed as f64)).clamp(-0.08, 0.0);
        }
        return 0.0;
    }
    let reject_rate = c.rejected as f64 / shown as f64;
    // Center at a 25% acceptable reject rate. High reject ⇒ negative offset (ask less).
    let mut raw = (0.25 - reject_rate) * 0.20;
    if c.rejected == 0 && c.suppressed > c.accepted {
        let damp = ((c.suppressed - c.accepted) as f64 * 0.01).clamp(0.0, 0.05);
        raw -= damp;
    }
    raw.clamp(-0.15, 0.05)
}

/// Aggregate per-row `(channel, outcome, event_type)` triples read from `attention_events` into
/// per-channel counts.
///
/// IMPORTANT — acceptance and suppression come from two DIFFERENT columns of the real schema, both
/// serialized as default PascalCase (no serde rename), so we match the *actual* variant names:
/// - **acceptance / rejection** live in the `outcome` column (`ApprovalOutcome`:
///   `Approved` / `Rejected` / `Modified` / `AutoApproved` / `TimedOut`);
/// - **suppression / deferral** lives in the `event_type` column
///   (`AttentionEventType::PolicyDeferred` / `PolicyProceedAuto`).
///
/// `AutoApproved` (zero attention cost) and `TimedOut` are not treated as learning signal.
#[must_use]
pub fn aggregate_counts(
    rows: &[(Option<String>, String, String)],
) -> std::collections::HashMap<String, ChannelOutcomeCounts> {
    let mut map: std::collections::HashMap<String, ChannelOutcomeCounts> =
        std::collections::HashMap::new();
    for (channel, outcome, event_type) in rows {
        let key = channel.clone().unwrap_or_else(|| "unknown".to_string());
        let e = map.entry(key).or_default();
        match outcome.as_str() {
            "Approved" | "Modified" => e.accepted += 1,
            "Rejected" => e.rejected += 1,
            _ => {}
        }
        if matches!(event_type.as_str(), "PolicyDeferred" | "PolicyProceedAuto") {
            e.suppressed += 1;
        }
    }
    map
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::attention::budget::{
        ApprovalOutcome, ApprovalTier, AttentionEvent, AttentionEventType,
    };
    use crate::types::AgentId;

    fn ev(
        channel: &str,
        outcome: ApprovalOutcome,
        event_type: AttentionEventType,
    ) -> AttentionEvent {
        AttentionEvent {
            agent_id: AgentId(0),
            task_id: None,
            event_type,
            tier: ApprovalTier::Confirm,
            cost_ms: 0,
            outcome,
            trust_score_at_time: 0.5,
            effective_complexity: 0.0,
            decision_entropy_bits: 0.0,
            timestamp_ms: 0,
            channel: Some(channel.to_string()),
            policy_reason: None,
        }
    }

    #[test]
    fn aggregate_events_matches_enums_directly() {
        let events = vec![
            ev(
                "vox_inline_edit",
                ApprovalOutcome::Approved,
                AttentionEventType::CommandApproval,
            ),
            ev(
                "vox_inline_edit",
                ApprovalOutcome::Modified,
                AttentionEventType::CodeReview,
            ),
            ev(
                "vox_inline_edit",
                ApprovalOutcome::Rejected,
                AttentionEventType::CommandApproval,
            ),
            ev(
                "vox_inline_edit",
                ApprovalOutcome::AutoApproved,
                AttentionEventType::PolicyDeferred,
            ),
        ];
        let m = aggregate_events(&events);
        assert_eq!(
            m["vox_inline_edit"],
            ChannelOutcomeCounts {
                accepted: 2,
                rejected: 1,
                suppressed: 1
            }
        );
    }

    #[test]
    fn small_samples_yield_neutral_offset() {
        // Below the minimum sample count, do not act on noise.
        let c = ChannelOutcomeCounts {
            accepted: 0,
            rejected: 3,
            suppressed: 0,
        };
        assert_eq!(channel_gain_offset(c), 0.0);
    }
    #[test]
    fn no_data_is_neutral() {
        assert_eq!(channel_gain_offset(ChannelOutcomeCounts::default()), 0.0);
    }
    #[test]
    fn high_reject_rate_lowers_gain_to_ask_less() {
        let c = ChannelOutcomeCounts {
            accepted: 1,
            rejected: 9,
            suppressed: 3,
        };
        assert!(
            channel_gain_offset(c) < 0.0,
            "frequent rejection ⇒ negative offset (ask less)"
        );
    }
    #[test]
    fn mostly_accepted_raises_gain_slightly() {
        let c = ChannelOutcomeCounts {
            accepted: 19,
            rejected: 1,
            suppressed: 0,
        };
        assert!(
            channel_gain_offset(c) > 0.0,
            "mostly-accepted ⇒ positive offset (ask a bit more)"
        );
    }
    #[test]
    fn offset_is_bounded() {
        assert!(
            channel_gain_offset(ChannelOutcomeCounts {
                accepted: 0,
                rejected: 100,
                suppressed: 0
            }) >= -0.15
        );
    }
    #[test]
    fn aggregate_buckets_by_real_outcome_and_event_type_strings() {
        // REAL serialized values: outcome ∈ ApprovalOutcome (Approved/Rejected/Modified/...),
        // event_type ∈ AttentionEventType (...PolicyDeferred/PolicyProceedAuto). No serde rename.
        let rows = vec![
            (
                Some("vox_inline_edit".into()),
                "Rejected".to_string(),
                "CommandApproval".to_string(),
            ),
            (
                Some("vox_inline_edit".into()),
                "Approved".to_string(),
                "CommandApproval".to_string(),
            ),
            (
                Some("vox_inline_edit".into()),
                "Modified".to_string(),
                "CodeReview".to_string(),
            ),
            (
                Some("vox_inline_edit".into()),
                "AutoApproved".to_string(),
                "PolicyDeferred".to_string(),
            ),
        ];
        let m = aggregate_counts(&rows);
        assert_eq!(
            m["vox_inline_edit"],
            ChannelOutcomeCounts {
                accepted: 2, // Approved + Modified
                rejected: 1,
                suppressed: 1 // PolicyDeferred (from event_type, not outcome)
            }
        );
    }

    #[test]
    fn aggregate_ignores_legacy_phantom_strings() {
        // Guard against the original bug: "Accepted"/"Answered" are NOT real ApprovalOutcome
        // variants and must contribute nothing.
        let rows = vec![
            (
                Some("x".into()),
                "Accepted".to_string(),
                "Other".to_string(),
            ),
            (
                Some("x".into()),
                "Answered".to_string(),
                "Other".to_string(),
            ),
        ];
        assert_eq!(
            aggregate_counts(&rows)["x"],
            ChannelOutcomeCounts::default()
        );
    }

    #[test]
    fn canonical_channel_labels_map_to_expected_channels() {
        assert_eq!(
            try_interruption_channel_for_surface("plan_review"),
            Some(InterruptionChannel::PlanReview)
        );
        assert_eq!(
            try_interruption_channel_for_surface("task_submit"),
            Some(InterruptionChannel::TaskSubmit)
        );
        assert_eq!(
            try_interruption_channel_for_surface("a2a_escalation"),
            Some(InterruptionChannel::A2AEscalation)
        );
        assert_eq!(
            try_interruption_channel_for_surface("inline_assist"),
            Some(InterruptionChannel::InlineAssist)
        );
        assert_eq!(
            try_interruption_channel_for_surface("chat_clarification"),
            Some(InterruptionChannel::ChatClarification)
        );
    }
}

use crate::attention::budget::{
    ApprovalOutcome, AttentionEvent, AttentionEventType, InterruptionCalibrationConfig,
};
use crate::attention::interruption_policy::InterruptionChannel;

/// Type-safe aggregation from the in-memory event ring. Matches enum variants directly, so it
/// cannot regress to phantom-string matching (cf. the 2026-06-19 `aggregate_counts` fix). This is
/// the path the live calibration job uses.
#[must_use]
pub fn aggregate_events(
    events: &[AttentionEvent],
) -> std::collections::HashMap<String, ChannelOutcomeCounts> {
    let mut map: std::collections::HashMap<String, ChannelOutcomeCounts> =
        std::collections::HashMap::new();
    for ev in events {
        let key = ev.channel.clone().unwrap_or_else(|| "unknown".to_string());
        let e = map.entry(key).or_default();
        match ev.outcome {
            ApprovalOutcome::Approved | ApprovalOutcome::Modified => e.accepted += 1,
            ApprovalOutcome::Rejected => e.rejected += 1,
            _ => {}
        }
        if matches!(
            ev.event_type,
            AttentionEventType::PolicyDeferred | AttentionEventType::PolicyProceedAuto
        ) {
            e.suppressed += 1;
        }
    }
    map
}

/// Map real recorded surface strings to their canonical [`InterruptionChannel`].
/// Returns `None` for unknown or legacy strings so they never pollute or overwrite known channels.
#[must_use]
pub fn try_interruption_channel_for_surface(surface: &str) -> Option<InterruptionChannel> {
    match surface {
        "vox_plan" | "vox_replan" | "vox_plan_status" | "plan_review" => {
            Some(InterruptionChannel::PlanReview)
        }
        "vox_submit_task" | "task_submit" => Some(InterruptionChannel::TaskSubmit),
        "a2a_send" | "a2a_broadcast" | "vox_ask_agent" | "a2a_escalation" => {
            Some(InterruptionChannel::A2AEscalation)
        }
        "vox_inline_edit" | "vox_ghost_text" | "inline_assist" => {
            Some(InterruptionChannel::InlineAssist)
        }
        "vox_chat_message"
        | "mcp_chat"
        | "vox_questioning_submit_answer"
        | "vox_ask_clarification"
        | "clarification"
        | "chat_clarification" => Some(InterruptionChannel::ChatClarification),
        _ => None,
    }
}

/// Pure recalibration step: aggregate recent events and fold the learned per-channel offsets into
/// `base`. This is the body the interval job runs each tick.
#[must_use]
pub fn recalibrate(
    base: InterruptionCalibrationConfig,
    events: &[AttentionEvent],
) -> InterruptionCalibrationConfig {
    apply_learned_offsets(base, &aggregate_events(events))
}

fn channel_sort_key(ch: InterruptionChannel) -> u8 {
    match ch {
        InterruptionChannel::PlanReview => 0,
        InterruptionChannel::TaskSubmit => 1,
        InterruptionChannel::A2AEscalation => 2,
        InterruptionChannel::InlineAssist => 3,
        InterruptionChannel::ChatClarification => 4,
        InterruptionChannel::Other => 5,
    }
}

/// Produce a calibrated config by **deterministically pooling** counts across all surfaces
/// mapped to the same [`InterruptionChannel`] before computing `channel_gain_offset`.
/// Non-channel fields (backlog, trust) are preserved from `base`.
#[must_use]
pub fn apply_learned_offsets(
    base: InterruptionCalibrationConfig,
    counts: &std::collections::HashMap<String, ChannelOutcomeCounts>,
) -> InterruptionCalibrationConfig {
    let mut pooled: std::collections::BTreeMap<u8, (InterruptionChannel, ChannelOutcomeCounts)> =
        std::collections::BTreeMap::new();
    for (surface, c) in counts {
        let Some(ch) = try_interruption_channel_for_surface(surface) else {
            continue;
        };
        let entry = pooled
            .entry(channel_sort_key(ch))
            .or_insert_with(|| (ch, ChannelOutcomeCounts::default()));
        entry.1.accepted = entry.1.accepted.saturating_add(c.accepted);
        entry.1.rejected = entry.1.rejected.saturating_add(c.rejected);
        entry.1.suppressed = entry.1.suppressed.saturating_add(c.suppressed);
    }

    let mut cfg = base;
    for (_, (ch, total)) in pooled {
        let offset = channel_gain_offset(total);
        match ch {
            InterruptionChannel::PlanReview => cfg.plan_review_gain_offset_bits = offset,
            InterruptionChannel::TaskSubmit => cfg.task_submit_gain_offset_bits = offset,
            InterruptionChannel::A2AEscalation => cfg.a2a_escalation_gain_offset_bits = offset,
            InterruptionChannel::InlineAssist => cfg.inline_assist_gain_offset_bits = offset,
            InterruptionChannel::ChatClarification => {
                cfg.chat_clarification_gain_offset_bits = offset
            }
            InterruptionChannel::Other => {}
        }
    }
    cfg
}

#[cfg(test)]
mod close_loop_tests {
    use super::*;
    use crate::attention::budget::{
        ApprovalOutcome, ApprovalTier, AttentionEvent, AttentionEventType,
    };
    use crate::types::AgentId;

    fn ev(
        channel: &str,
        outcome: ApprovalOutcome,
        event_type: AttentionEventType,
    ) -> AttentionEvent {
        AttentionEvent {
            agent_id: AgentId(0),
            task_id: None,
            event_type,
            tier: ApprovalTier::Confirm,
            cost_ms: 0,
            outcome,
            trust_score_at_time: 0.5,
            effective_complexity: 0.0,
            decision_entropy_bits: 0.0,
            timestamp_ms: 0,
            channel: Some(channel.to_string()),
            policy_reason: None,
        }
    }

    #[test]
    fn recalibrate_lowers_gain_for_a_wasteful_channel() {
        let events: Vec<AttentionEvent> = (0..10)
            .map(|i| {
                let outcome = if i == 0 {
                    ApprovalOutcome::Approved
                } else {
                    ApprovalOutcome::Rejected
                };
                ev(
                    "vox_inline_edit",
                    outcome,
                    AttentionEventType::CommandApproval,
                )
            })
            .collect();
        let cfg = recalibrate(InterruptionCalibrationConfig::default(), &events);
        assert!(
            cfg.inline_assist_gain_offset_bits < 0.0,
            "9/10 rejected ⇒ ask less on this channel"
        );
    }

    #[test]
    fn wasteful_channel_gets_negative_offset_into_config() {
        let mut counts = std::collections::HashMap::new();
        // Use a REAL surface string (what events actually carry), not "mcp_chat".
        counts.insert(
            "vox_inline_edit".to_string(),
            ChannelOutcomeCounts {
                accepted: 1,
                rejected: 9,
                suppressed: 0,
            },
        );
        let cfg = apply_learned_offsets(InterruptionCalibrationConfig::default(), &counts);
        assert!(
            cfg.inline_assist_gain_offset_bits < 0.0,
            "wasteful inline channel ⇒ ask less"
        );
        // non-channel knobs preserved
        assert_eq!(
            cfg.backlog_cost_penalty_per_item,
            InterruptionCalibrationConfig::default().backlog_cost_penalty_per_item
        );
    }

    #[test]
    fn apply_learned_offsets_pools_multi_surface_channels_deterministically() {
        let mut counts = std::collections::HashMap::new();
        counts.insert(
            "a2a_send".to_string(),
            ChannelOutcomeCounts {
                accepted: 1,
                rejected: 9,
                suppressed: 0,
            },
        );
        // Below MIN_SAMPLES on its own: must NOT wipe out a2a_send's learned negative offset.
        counts.insert(
            "vox_ask_agent".to_string(),
            ChannelOutcomeCounts {
                accepted: 1,
                rejected: 0,
                suppressed: 0,
            },
        );
        counts.insert(
            "vox_submit_task".to_string(),
            ChannelOutcomeCounts {
                accepted: 0,
                rejected: 6,
                suppressed: 0,
            },
        );
        // Unknown label must not pollute ChatClarification.
        counts.insert(
            "bogus_surface".to_string(),
            ChannelOutcomeCounts {
                accepted: 0,
                rejected: 50,
                suppressed: 0,
            },
        );
        // Heavy suppression dampens ChatClarification even with zero explicit rejections.
        counts.insert(
            "vox_chat_message".to_string(),
            ChannelOutcomeCounts {
                accepted: 0,
                rejected: 0,
                suppressed: 6,
            },
        );
        let cfg = apply_learned_offsets(InterruptionCalibrationConfig::default(), &counts);
        assert!(cfg.a2a_escalation_gain_offset_bits < 0.0);
        assert!(cfg.task_submit_gain_offset_bits < 0.0);
        assert!(cfg.chat_clarification_gain_offset_bits < 0.0);
        assert_eq!(cfg.inline_assist_gain_offset_bits, 0.0);
    }
}
