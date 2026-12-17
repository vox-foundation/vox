use super::*;
use crate::predict::engine::Prediction;

fn prediction(source: PredictSource, tier: &'static str) -> Prediction {
    Prediction {
        kind: PredictKind::LiveGhost,
        text: Some("secret draft continuation".into()),
        chips: vec!["chip text".into()],
        source,
        tier,
        model_id: "predict/qwen3.5-0.8b".into(),
        latency_ms: 40,
    }
}

#[test]
fn kinds_and_refusals_have_a_counterpart_in_the_telemetry_vocabularies() {
    let kinds: Vec<&str> = PredictKind::ALL.iter().map(|k| k.slug()).collect();
    assert_eq!(kinds.as_slice(), EventKind::SLUGS, "kind vocabulary drift");
    for r in Refusal::ALL {
        assert!(
            EventReason::SLUGS.contains(&r.slug()),
            "refusal {} has no telemetry reason",
            r.slug()
        );
        assert_eq!(event_reason(r).map(EventReason::slug), Some(r.slug()));
    }
    assert_eq!(
        EventReason::SLUGS.len(),
        Refusal::ALL.len(),
        "a telemetry reason that no refusal produces"
    );
}

#[test]
fn a_prediction_is_shown_with_its_source_tier_and_latency() {
    for (src, want) in [
        (PredictSource::Local, EventSource::Local),
        (PredictSource::Cloud, EventSource::Cloud),
        (PredictSource::Memo, EventSource::Memo),
    ] {
        let e = outcome_event(
            PredictKind::LiveGhost,
            &PredictOutcome::Ok(prediction(src, "local-live")),
            77,
        );
        assert_eq!(
            (e.outcome, e.source, e.tier, e.latency_ms, e.reason),
            (EventOutcome::Shown, want, EventTier::LocalLive, 77, None)
        );
    }
    let e = outcome_event(
        PredictKind::NextPrompt,
        &PredictOutcome::Ok(prediction(PredictSource::Local, "local-turn-end")),
        1,
    );
    assert_eq!(e.tier, EventTier::LocalTurnEnd);
    assert_eq!(e.kind, EventKind::NextPrompt);
}

#[test]
fn the_other_outcomes_map_to_their_slugs() {
    let k = PredictKind::ReplyChips;
    assert_eq!(
        outcome_event(k, &PredictOutcome::Empty, 3).outcome,
        EventOutcome::Empty
    );
    assert_eq!(
        outcome_event(k, &PredictOutcome::Superseded, 3).outcome,
        EventOutcome::Cancelled
    );
    for r in Refusal::ALL {
        let e = outcome_event(k, &PredictOutcome::Refused(r), 3);
        let failed = matches!(r, Refusal::LocalFailed | Refusal::Timeout);
        assert_eq!(
            e.outcome,
            if failed {
                EventOutcome::Error
            } else {
                EventOutcome::Refused
            },
            "{r:?}"
        );
        assert_eq!(e.reason.map(EventReason::slug), Some(r.slug()));
        assert_eq!((e.source, e.tier), (EventSource::None, EventTier::None));
    }
}

#[test]
fn every_event_the_engine_can_produce_validates_as_a_persisted_row() {
    let mut events = vec![
        outcome_event(PredictKind::LiveGhost, &PredictOutcome::Empty, 1),
        outcome_event(PredictKind::LiveGhost, &PredictOutcome::Superseded, 1),
        benchmark_event("local-live", 100, 900),
        feedback_event(PredictKind::NextPrompt, FeedbackOutcome::Accepted),
        feedback_event(PredictKind::NextPrompt, FeedbackOutcome::Dismissed),
    ];
    for r in Refusal::ALL {
        events.push(outcome_event(
            PredictKind::NextPrompt,
            &PredictOutcome::Refused(r),
            9,
        ));
    }
    for e in events {
        let row = e.to_research_metric();
        vox_telemetry::validate_research_metric_row(
            &row.session_id,
            &row.metric_type,
            row.metadata_json.as_deref(),
        )
        .unwrap_or_else(|err| panic!("{row:?}: {err}"));
    }
}

#[test]
fn feedback_is_accepted_or_dismissed_with_no_source_tier_or_latency() {
    for (f, want) in [
        (FeedbackOutcome::Accepted, EventOutcome::Accepted),
        (FeedbackOutcome::Dismissed, EventOutcome::Dismissed),
    ] {
        let e = feedback_event(PredictKind::LiveGhost, f);
        assert_eq!(
            (
                e.outcome,
                e.source,
                e.tier,
                e.latency_ms,
                e.reason,
                e.ttft_ms
            ),
            (want, EventSource::None, EventTier::None, 0, None, None)
        );
    }
}

#[test]
fn a_benchmark_event_carries_the_tier_and_the_live_p95_as_ttft() {
    let e = benchmark_event("local-turn-end", 400, 1200);
    assert_eq!(e.outcome, EventOutcome::Benchmarked);
    assert_eq!(e.tier, EventTier::LocalTurnEnd);
    assert_eq!(e.ttft_ms, Some(400));
    assert_eq!(e.latency_ms, 1200);
}

#[test]
fn an_unknown_tier_slug_is_none_never_free_text() {
    assert_eq!(event_tier("anything the model said"), EventTier::None);
}
