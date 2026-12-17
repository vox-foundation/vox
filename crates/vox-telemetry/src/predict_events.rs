//! Counts-and-latencies-only rows for the prediction engine (PRED-05).
//!
//! A [`PredictEvent`] has no field that can hold text, so a draft, a prediction, a prompt or a
//! session id cannot be put in one. The persisted row is checked again where rows are stored
//! (`validate_research_metric_row` calls [`validate_predict_event_row`]), so a producer that
//! builds its own row is held to the same closed vocabularies and the same constant session value.
//! Mirrored by `contracts/telemetry/predict-event.v1.schema.json`.

use crate::json_entries::ObjectEntries;
use crate::types::{ResearchMetricEvent, TelemetryError};

/// The one metric type of a prediction row. Not a `METRIC_TYPE_*` constant: the string constant is
/// the research-trial precedent, and the verbatim taxonomy list stays untouched.
pub const PREDICT_EVENT_METRIC_TYPE: &str = "predict.event";
/// The only session value a prediction row may carry; the caller's session id is never recorded.
pub const PREDICT_EVENT_SESSION: &str = "predict";
/// Every metric type in this family (any case, `-` read as `_`) is held to this module's rules.
const FAMILY: &str = "predict";

macro_rules! vocab {
    ($(#[$m:meta])* $name:ident { $($var:ident => $slug:literal),+ $(,)? }) => {
        $(#[$m])*
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
        pub enum $name { $($var),+ }

        impl $name {
            pub const ALL: &'static [Self] = &[$(Self::$var),+];
            pub const SLUGS: &'static [&'static str] = &[$($slug),+];

            #[must_use]
            pub fn slug(self) -> &'static str {
                match self { $(Self::$var => $slug),+ }
            }
        }
    };
}

vocab!(
    /// What was asked for.
    EventKind { NextPrompt => "next_prompt", LiveGhost => "live_ghost", ReplyChips => "reply_chips" }
);

vocab!(
    /// Where the answer came from.
    EventSource { Local => "local", Cloud => "cloud", Memo => "memo", None => "none" }
);

vocab!(
    /// The latency tier that was served.
    EventTier { LocalLive => "local-live", LocalTurnEnd => "local-turn-end", Off => "off", None => "none" }
);

vocab!(
    /// What happened to the request.
    EventOutcome {
        Shown => "shown",
        Accepted => "accepted",
        Dismissed => "dismissed",
        Cancelled => "cancelled",
        Refused => "refused",
        Empty => "empty",
        Error => "error",
        Benchmarked => "benchmarked",
    }
);

vocab!(
    /// Why a request was refused or failed: the engine's refusal slugs, nothing else.
    EventReason {
        GateNoOfflineResult => "gate_no_offline_result",
        GateStale => "gate_stale",
        GateUnreadable => "gate_unreadable",
        TierOff => "tier_off",
        TierUnmeasured => "tier_unmeasured",
        PrivacyNoTurn => "privacy_no_turn",
        PrivacySecret => "privacy_secret",
        PrivacyEmpty => "privacy_empty",
        PrivacyTooManyRedactions => "privacy_too_many_redactions",
        RouteNotLoopback => "route_not_loopback",
        RouteNoCandidate => "route_no_candidate",
        RouteMissingPredictTag => "route_missing_predict_tag",
        ModelUnverified => "model_unverified",
        ModelMismatch => "model_mismatch",
        DraftRequired => "draft_required",
        LocalFailed => "local_failed",
        Timeout => "timeout",
        CloudDenied => "cloud_denied",
    }
);

/// One prediction outcome: closed vocabularies and numbers only.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PredictEvent {
    pub kind: EventKind,
    pub source: EventSource,
    pub tier: EventTier,
    pub outcome: EventOutcome,
    pub reason: Option<EventReason>,
    pub latency_ms: u32,
    pub ttft_ms: Option<u32>,
}

impl PredictEvent {
    /// The row to persist. The session value is the constant, never a caller's id.
    #[must_use]
    pub fn to_research_metric(&self) -> ResearchMetricEvent {
        let mut meta = serde_json::Map::new();
        meta.insert("kind".into(), self.kind.slug().into());
        meta.insert("source".into(), self.source.slug().into());
        meta.insert("tier".into(), self.tier.slug().into());
        meta.insert("outcome".into(), self.outcome.slug().into());
        if let Some(r) = self.reason {
            meta.insert("reason".into(), r.slug().into());
        }
        if let Some(t) = self.ttft_ms {
            meta.insert("ttft_ms".into(), t.into());
        }
        ResearchMetricEvent {
            session_id: PREDICT_EVENT_SESSION.to_string(),
            metric_type: PREDICT_EVENT_METRIC_TYPE.to_string(),
            metric_value: Some(f64::from(self.latency_ms)),
            metadata_json: Some(serde_json::Value::Object(meta).to_string()),
        }
    }
}

/// Keys a prediction row may carry, with the closed set each string key is held to.
const REQUIRED: [&str; 4] = ["kind", "source", "tier", "outcome"];

fn vocabulary(key: &str) -> Option<&'static [&'static str]> {
    match key {
        "kind" => Some(EventKind::SLUGS),
        "source" => Some(EventSource::SLUGS),
        "tier" => Some(EventTier::SLUGS),
        "outcome" => Some(EventOutcome::SLUGS),
        "reason" => Some(EventReason::SLUGS),
        _ => None,
    }
}

/// The keys of the allowlist, in contract order (the schema test compares against this).
pub const ALLOWLIST: [&str; 6] = ["kind", "source", "tier", "outcome", "reason", "ttft_ms"];

fn reject(msg: String) -> Result<(), TelemetryError> {
    Err(TelemetryError::Validation(format!("predict_event: {msg}")))
}

/// Checks for one `research_metrics` row. Any metric type that begins with `predict` in any case,
/// with `_` or `-` as the separator, is held to this module's rules, so a prefix variant cannot
/// skip the allowlist. Other rows are not affected.
pub fn validate_predict_event_row(
    session_id: &str,
    metric_type: &str,
    metadata_json: Option<&str>,
) -> Result<(), TelemetryError> {
    if !metric_type
        .to_ascii_lowercase()
        .replace('-', "_")
        .starts_with(FAMILY)
    {
        return Ok(());
    }
    if metric_type != PREDICT_EVENT_METRIC_TYPE {
        return reject(format!("unknown metric_type {metric_type:?}"));
    }
    if session_id != PREDICT_EVENT_SESSION {
        return reject("session value is not the constant".into());
    }
    let Some(raw) = metadata_json else {
        return reject("metadata_json is required".into());
    };
    let entries = match serde_json::from_str::<ObjectEntries>(raw) {
        Ok(ObjectEntries(entries)) => entries,
        Err(e) => return reject(format!("metadata_json must be a JSON object: {e}")),
    };
    let mut seen = std::collections::HashSet::new();
    for (key, val) in &entries {
        if !seen.insert(key.as_str()) {
            return reject(format!("duplicate key {key:?}"));
        }
        if !ALLOWLIST.contains(&key.as_str()) {
            return reject(format!("key {key:?} is not allowlisted"));
        }
        match (vocabulary(key), val) {
            (Some(set), serde_json::Value::String(s)) if set.contains(&s.as_str()) => {}
            (Some(_), _) => return reject(format!("value of {key:?} is outside its closed set")),
            (None, serde_json::Value::Number(n))
                if n.as_u64().is_some_and(|v| u32::try_from(v).is_ok()) => {}
            (None, _) => return reject(format!("value of {key:?} must be a non-negative integer")),
        }
    }
    if let Some(missing) = REQUIRED.iter().find(|k| !seen.contains(*k)) {
        return reject(format!("missing key {missing:?}"));
    }
    Ok(())
}

#[cfg(test)]
#[path = "predict_events_tests.rs"]
mod tests;
