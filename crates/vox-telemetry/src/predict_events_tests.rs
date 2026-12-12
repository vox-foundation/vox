use super::*;
use crate::types::validate_research_metric_row;

fn ev(outcome: EventOutcome, reason: Option<EventReason>, ttft_ms: Option<u32>) -> PredictEvent {
    PredictEvent {
        kind: EventKind::LiveGhost,
        source: EventSource::Local,
        tier: EventTier::LocalLive,
        outcome,
        reason,
        latency_ms: 42,
        ttft_ms,
    }
}

fn ok_meta() -> String {
    ev(EventOutcome::Shown, None, Some(7))
        .to_research_metric()
        .metadata_json
        .unwrap()
}

fn row(session: &str, metric: &str, meta: Option<&str>) -> Result<(), TelemetryError> {
    validate_predict_event_row(session, metric, meta)
}

#[test]
fn the_converter_writes_the_constant_session_the_metric_type_and_the_latency() {
    let r = ev(EventOutcome::Shown, None, None).to_research_metric();
    assert_eq!(r.session_id, "predict");
    assert_eq!(r.metric_type, "predict.event");
    assert_eq!(r.metric_value, Some(42.0));
}

#[test]
fn metadata_holds_only_the_allowlisted_keys_and_the_optional_ones_only_when_set() {
    let bare = ev(EventOutcome::Shown, None, None).to_research_metric();
    let v: serde_json::Value = serde_json::from_str(&bare.metadata_json.unwrap()).unwrap();
    let mut keys: Vec<&str> = v.as_object().unwrap().keys().map(String::as_str).collect();
    keys.sort_unstable();
    assert_eq!(keys, ["kind", "outcome", "source", "tier"]);

    let full = ev(EventOutcome::Refused, Some(EventReason::TierOff), Some(9)).to_research_metric();
    let v: serde_json::Value = serde_json::from_str(&full.metadata_json.unwrap()).unwrap();
    let mut keys: Vec<&str> = v.as_object().unwrap().keys().map(String::as_str).collect();
    keys.sort_unstable();
    assert_eq!(
        keys,
        ["kind", "outcome", "reason", "source", "tier", "ttft_ms"]
    );
    assert_eq!(v["reason"], "tier_off");
    assert_eq!(v["ttft_ms"], 9);
}

#[test]
fn the_vocabularies_are_the_contract_words() {
    assert_eq!(
        EventKind::SLUGS,
        ["next_prompt", "live_ghost", "reply_chips"]
    );
    assert_eq!(EventSource::SLUGS, ["local", "cloud", "memo", "none"]);
    assert_eq!(
        EventTier::SLUGS,
        ["local-live", "local-turn-end", "off", "none"]
    );
    assert_eq!(
        EventOutcome::SLUGS,
        [
            "shown",
            "accepted",
            "dismissed",
            "cancelled",
            "refused",
            "empty",
            "error",
            "benchmarked"
        ]
    );
    assert_eq!(EventReason::SLUGS.len(), 18);
    for needed in [
        "model_unverified",
        "model_mismatch",
        "local_failed",
        "timeout",
    ] {
        assert!(EventReason::SLUGS.contains(&needed), "{needed}");
    }
}

#[test]
fn every_row_the_converter_can_produce_validates() {
    let mut n = 0;
    for kind in EventKind::ALL {
        for source in EventSource::ALL {
            for tier in EventTier::ALL {
                for outcome in EventOutcome::ALL {
                    let reasons = EventReason::ALL.iter().copied().map(Some).chain([None]);
                    for reason in reasons {
                        for ttft_ms in [None, Some(0), Some(u32::MAX)] {
                            let e = PredictEvent {
                                kind: *kind,
                                source: *source,
                                tier: *tier,
                                outcome: *outcome,
                                reason,
                                latency_ms: 1,
                                ttft_ms,
                            };
                            let r = e.to_research_metric();
                            validate_research_metric_row(
                                &r.session_id,
                                &r.metric_type,
                                r.metadata_json.as_deref(),
                            )
                            .unwrap_or_else(|e| panic!("{r:?}: {e}"));
                            n += 1;
                        }
                    }
                }
            }
        }
    }
    assert_eq!(n, 3 * 4 * 4 * 8 * 19 * 3);
}

#[test]
fn another_metric_type_in_the_predict_family_is_rejected() {
    for t in [
        "predict.other",
        "predict",
        "predict.events",
        "Predict.Event",
        "PREDICT.EVENT",
        "predict-event",
        "predict_event",
        "predict:event",
        "prediction.event",
    ] {
        assert!(row("predict", t, Some(&ok_meta())).is_err(), "{t}");
    }
    assert!(row("predict", "predict.event", Some(&ok_meta())).is_ok());
}

#[test]
fn rows_outside_the_family_are_not_touched() {
    assert!(row("anything", "research_trial.run", None).is_ok());
    assert!(row("s1", "model_call_event", Some("{\"text\":\"free\"}")).is_ok());
}

#[test]
fn a_session_value_other_than_the_constant_is_rejected() {
    for s in ["", "sess-1", "Predict", "predict ", "predict2"] {
        assert!(row(s, "predict.event", Some(&ok_meta())).is_err(), "{s:?}");
    }
}

#[test]
fn a_key_outside_the_allowlist_is_rejected_and_content_keys_by_name() {
    for key in [
        "text",
        "draft",
        "prompt",
        "content",
        "session_id",
        "query",
        "output",
        "latency_ms",
        "model_id",
        "chips",
    ] {
        let meta = format!(
            "{{\"kind\":\"next_prompt\",\"source\":\"local\",\"tier\":\"off\",\"outcome\":\"shown\",\"{key}\":\"x\"}}"
        );
        assert!(
            row("predict", "predict.event", Some(&meta)).is_err(),
            "{key}"
        );
    }
}

#[test]
fn a_duplicate_key_is_rejected_even_when_the_shadowing_value_is_clean() {
    let meta = r#"{"kind":"user asked about X","kind":"next_prompt","source":"local","tier":"off","outcome":"shown"}"#;
    assert!(row("predict", "predict.event", Some(meta)).is_err());
}

#[test]
fn a_string_outside_the_closed_set_for_its_key_is_rejected() {
    let base = |k: &str, v: &str| {
        let mut m: serde_json::Map<String, serde_json::Value> =
            serde_json::from_str(&ok_meta()).unwrap();
        m.insert(k.into(), v.into());
        serde_json::Value::Object(m).to_string()
    };
    for (k, v) in [
        ("kind", "NextPrompt"),
        ("kind", "write me a poem"),
        ("source", "cloud2"),
        ("tier", "local_live"),
        ("outcome", "shown "),
        ("reason", "the user typed a secret"),
        ("reason", ""),
    ] {
        assert!(
            row("predict", "predict.event", Some(&base(k, v))).is_err(),
            "{k}={v}"
        );
    }
    assert!(row("predict", "predict.event", Some(&base("reason", "timeout"))).is_ok());
}

#[test]
fn ttft_must_be_a_non_negative_integer_within_u32() {
    let with = |v: &str| {
        format!(
            "{{\"kind\":\"next_prompt\",\"source\":\"local\",\"tier\":\"off\",\"outcome\":\"shown\",\"ttft_ms\":{v}}}"
        )
    };
    for bad in [
        "-1",
        "1.5",
        "5.0",
        "\"7\"",
        "null",
        "true",
        "4294967296",
        "[1]",
        "{\"a\":1}",
    ] {
        assert!(
            row("predict", "predict.event", Some(&with(bad))).is_err(),
            "{bad}"
        );
    }
    for good in ["0", "7", "4294967295"] {
        assert!(
            row("predict", "predict.event", Some(&with(good))).is_ok(),
            "{good}"
        );
    }
}

#[test]
fn missing_required_keys_nested_values_and_missing_metadata_are_rejected() {
    for missing in ["kind", "source", "tier", "outcome"] {
        let mut m: serde_json::Map<String, serde_json::Value> =
            serde_json::from_str(&ok_meta()).unwrap();
        m.remove(missing);
        assert!(
            row(
                "predict",
                "predict.event",
                Some(&serde_json::Value::Object(m).to_string())
            )
            .is_err(),
            "{missing}"
        );
    }
    let nested = r#"{"kind":{"a":"next_prompt"},"source":"local","tier":"off","outcome":"shown"}"#;
    assert!(row("predict", "predict.event", Some(nested)).is_err());
    assert!(row("predict", "predict.event", None).is_err());
    assert!(row("predict", "predict.event", Some("not json")).is_err());
    assert!(row("predict", "predict.event", Some("[]")).is_err());
}

#[test]
fn the_persistence_path_enforces_the_allowlist_not_only_this_module() {
    // The rows are stored through `validate_research_metric_row` (VoxDb calls it on every write).
    let with_text =
        r#"{"kind":"next_prompt","source":"local","tier":"off","outcome":"shown","text":"hello"}"#;
    assert!(validate_research_metric_row("predict", "predict.event", Some(with_text)).is_err());
    let clean = r#"{"kind":"next_prompt","source":"local","tier":"off","outcome":"shown"}"#;
    assert!(validate_research_metric_row("predict", "predict.event", Some(clean)).is_ok());
    assert!(validate_research_metric_row("sess-1", "predict.event", Some(clean)).is_err());
}

#[test]
fn allowlist_never_contains_content_keys() {
    const CONTENT: &[&str] = &[
        "query",
        "answer",
        "url",
        "title",
        "snippet",
        "excerpt",
        "prompt",
        "response",
        "text",
        "content",
        "draft",
        "output",
        "chips",
        "session_id",
        "message",
        "history",
    ];
    for key in ALLOWLIST {
        assert!(!CONTENT.contains(&key), "allowlist holds content key {key}");
    }
}

fn schema() -> serde_json::Value {
    serde_json::from_str(include_str!("fixtures/predict-event.v1.schema.json"))
        .expect("schema parses")
}

#[test]
fn contract_schema_matches_the_allowlist_and_the_vocabularies() {
    let schema = schema();
    let defs = schema["$defs"].as_object().expect("$defs object");
    assert_eq!(defs.keys().collect::<Vec<_>>(), ["predict.event"]);
    let def = &defs["predict.event"];
    assert_eq!(def["additionalProperties"], serde_json::Value::Bool(false));
    let props = def["properties"].as_object().expect("properties");
    let mut got: Vec<&str> = props.keys().map(String::as_str).collect();
    got.sort_unstable();
    let mut want = ALLOWLIST.to_vec();
    want.sort_unstable();
    assert_eq!(got, want, "schema drift");
    for (key, slugs) in [
        ("kind", EventKind::SLUGS),
        ("source", EventSource::SLUGS),
        ("tier", EventTier::SLUGS),
        ("outcome", EventOutcome::SLUGS),
        ("reason", EventReason::SLUGS),
    ] {
        let listed: Vec<&str> = props[key]["enum"]
            .as_array()
            .unwrap_or_else(|| panic!("{key} has no enum"))
            .iter()
            .map(|v| v.as_str().unwrap())
            .collect();
        assert_eq!(listed, slugs, "enumeration drift for {key}");
    }
    assert_eq!(props["ttft_ms"]["type"], "integer");
    assert_eq!(props["ttft_ms"]["minimum"], 0);
    let mut required: Vec<&str> = def["required"]
        .as_array()
        .unwrap()
        .iter()
        .map(|v| v.as_str().unwrap())
        .collect();
    required.sort_unstable();
    assert_eq!(required, ["kind", "outcome", "source", "tier"]);
    assert_eq!(schema["x-vox-session"], PREDICT_EVENT_SESSION);
}

#[test]
fn vendored_schema_matches_workspace_contract() {
    let workspace_contract = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../contracts/telemetry/predict-event.v1.schema.json");
    if workspace_contract.exists() {
        let live = std::fs::read_to_string(&workspace_contract)
            .expect("read workspace contracts/telemetry/predict-event.v1.schema.json");
        let vendored = include_str!("fixtures/predict-event.v1.schema.json");
        assert_eq!(
            vendored, live,
            "vendored fixtures/predict-event.v1.schema.json must match workspace contract"
        );
    }
}
