//! What the prediction engine tells telemetry: closed-vocabulary outcomes and latencies, never text
//! (PRED-05). The row type has no field that can hold text, and the persistence path checks every
//! row again against its allowlist, so this module only maps and emits.

use vox_telemetry::TelemetryEvent;
use vox_telemetry::predict_events::{
    EventKind, EventOutcome, EventReason, EventSource, EventTier, PredictEvent,
};

use super::PredictKind;
use super::engine::{PredictOutcome, PredictSource, Refusal};

#[must_use]
pub fn event_kind(kind: PredictKind) -> EventKind {
    match kind {
        PredictKind::NextPrompt => EventKind::NextPrompt,
        PredictKind::LiveGhost => EventKind::LiveGhost,
        PredictKind::ReplyChips => EventKind::ReplyChips,
    }
}

fn event_source(source: PredictSource) -> EventSource {
    match source {
        PredictSource::Local => EventSource::Local,
        PredictSource::Cloud => EventSource::Cloud,
        PredictSource::Memo => EventSource::Memo,
    }
}

/// The reason with the refusal's own slug. The parity test proves every refusal has one.
fn event_reason(refusal: Refusal) -> Option<EventReason> {
    EventReason::ALL
        .iter()
        .copied()
        .find(|r| r.slug() == refusal.slug())
}

fn event_tier(slug: &str) -> EventTier {
    EventTier::ALL
        .iter()
        .copied()
        .find(|t| t.slug() == slug)
        .unwrap_or(EventTier::None)
}

fn bare(kind: PredictKind, outcome: EventOutcome, latency_ms: u32) -> PredictEvent {
    PredictEvent {
        kind: event_kind(kind),
        source: EventSource::None,
        tier: EventTier::None,
        outcome,
        reason: None,
        latency_ms,
        ttft_ms: None,
    }
}

/// The one event of a finished `run`: a prediction is `shown`, a replaced request `cancelled`, a
/// failure of the model call `error`, every other refusal `refused` with its slug.
#[must_use]
pub fn outcome_event(kind: PredictKind, outcome: &PredictOutcome, latency_ms: u32) -> PredictEvent {
    match outcome {
        PredictOutcome::Ok(p) => PredictEvent {
            source: event_source(p.source),
            tier: event_tier(p.tier),
            ..bare(kind, EventOutcome::Shown, latency_ms)
        },
        PredictOutcome::Superseded => bare(kind, EventOutcome::Cancelled, latency_ms),
        PredictOutcome::Empty => bare(kind, EventOutcome::Empty, latency_ms),
        PredictOutcome::Refused(r) => {
            let failed = matches!(r, Refusal::LocalFailed | Refusal::Timeout);
            PredictEvent {
                reason: event_reason(*r),
                ..bare(
                    kind,
                    if failed {
                        EventOutcome::Error
                    } else {
                        EventOutcome::Refused
                    },
                    latency_ms,
                )
            }
        }
    }
}

/// What the user did with a shown prediction. Nothing else can be reported as feedback.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FeedbackOutcome {
    Accepted,
    Dismissed,
}

#[must_use]
pub fn feedback_event(kind: PredictKind, outcome: FeedbackOutcome) -> PredictEvent {
    bare(
        kind,
        match outcome {
            FeedbackOutcome::Accepted => EventOutcome::Accepted,
            FeedbackOutcome::Dismissed => EventOutcome::Dismissed,
        },
        0,
    )
}

/// One successful self-benchmark: the assigned tier and the live p95 as `ttft_ms`; the latency
/// slot holds the turn-end p95.
#[must_use]
pub fn benchmark_event(tier_slug: &str, live_p95_ms: u32, turn_end_p95_ms: u32) -> PredictEvent {
    PredictEvent {
        source: EventSource::Local,
        tier: event_tier(tier_slug),
        ttft_ms: Some(live_p95_ms),
        ..bare(
            PredictKind::LiveGhost,
            EventOutcome::Benchmarked,
            turn_end_p95_ms,
        )
    }
}

/// Hand an event to the recorder (a no-op until a global recorder is set). The engine's only
/// telemetry call site.
pub fn emit(event: PredictEvent) {
    vox_telemetry::record_event!(&TelemetryEvent::ResearchMetric(event.to_research_metric()));
}

/// Report the user's accept or dismiss of a shown prediction (plan 08 exposes this).
pub fn emit_feedback(kind: PredictKind, outcome: FeedbackOutcome) {
    emit(feedback_event(kind, outcome));
}

#[cfg(test)]
#[path = "telemetry_tests.rs"]
mod tests;
