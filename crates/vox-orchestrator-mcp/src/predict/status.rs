//! The `vox_predict_status` and `vox_predict_feedback` MCP tools (664-08).
//!
//! Status reports the host's tier and the measurement behind it, the endpoint source (a slug,
//! never the URL), the recorded sharing verdict and, per kind, whether it is enabled and why not.
//! Its DTO has no field that can hold prediction text. Feedback takes two closed enums and
//! reports a count-only event. Neither tool's arguments or results are stored by any generic
//! capture path (`capture_exempt`).

use serde::Deserialize;
use serde_json::Value;
use vox_populi::mens::predict_base::PREDICT_BASE_PIN;
use vox_populi::mens::predict_offline::{self, OfflineEntry};

use super::PredictKind;
use super::deps::PredictDeps;
use super::engine::Refusal;
use super::route::served_name;
use super::telemetry::FeedbackOutcome;
use super::tier_runtime::{TierStatus, unix_ms};
use crate::gui_ops::dto::predict::{
    BudgetsDto, KindStatusDto, MeasurementDto, ModelBindingDto, OfflineDto, PredictStatusDto,
};
use crate::params::ToolResult;

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct StatusArgs {
    #[serde(default)]
    run_benchmark: Option<bool>,
}

fn tier_reason(s: &TierStatus) -> String {
    match (s.invalid, s.demoted, s.tier) {
        (Some(why), _, _) => format!("unmeasured_{why}"),
        (None, true, _) => "demoted".to_string(),
        (None, false, "off") => "over_budget".to_string(),
        (None, false, _) => "measured".to_string(),
    }
}

fn narrow(v: usize) -> u32 {
    u32::try_from(v).unwrap_or(u32::MAX)
}

fn offline_entry(deps: &PredictDeps, kind: PredictKind) -> Option<OfflineEntry> {
    let file = predict_offline::parse_offline(deps.offline_text.as_deref()?).ok()?;
    file.entries
        .get(PREDICT_BASE_PIN)?
        .get(kind.slug())
        .cloned()
}

fn kind_status(deps: &PredictDeps, kind: PredictKind, now_ms: u64) -> KindStatusDto {
    let gate = (deps.gate)(kind);
    let gate_open = gate.is_ok();
    // The tier is asked without its side effect: reading status never starts a benchmark.
    let tier = deps.runtime.servable(kind, now_ms);
    let refusal = match (gate, &tier) {
        (Err(g), _) => Some(Refusal::from(g)),
        (Ok(()), Err(t)) => Some(Refusal::from(*t)),
        (Ok(()), Ok(_)) => None,
    };
    KindStatusDto {
        kind: kind.slug().to_string(),
        enabled: refusal.is_none(),
        gate_open,
        quality_floor: "record_only".to_string(),
        refusal: refusal.map(|r| r.slug().to_string()),
        offline: offline_entry(deps, kind).map(|e| {
            let echo = e.baselines.last_message_echo.pass_rate;
            OfflineDto {
                n: narrow(e.n),
                passed: narrow(e.passed),
                pass_rate: e.pass_rate,
                echo_pass_rate: echo,
                beats_echo: e.pass_rate > echo,
            }
        }),
    }
}

/// The status DTO over `deps` at `now_ms`.
#[must_use]
pub fn build_status(deps: &PredictDeps, now_ms: u64) -> PredictStatusDto {
    let s = deps.runtime.status(now_ms);
    PredictStatusDto {
        tier: s.tier.to_string(),
        tier_reason: tier_reason(&s),
        measurement: s
            .measurement
            .zip(s.measured_at_unix_ms)
            .map(|(m, at)| MeasurementDto {
                live_p95_ms: m.live_p95,
                turn_end_p95_ms: m.turn_end_p95,
                n: m.n,
                measured_at_unix_ms: at,
            }),
        budgets: BudgetsDto {
            live_p95_ttft_ms: s.budgets.live_p95_ttft_ms,
            turn_end_p95_ttft_ms: s.budgets.turn_end_p95_ttft_ms,
        },
        benchmark: s.benchmark.to_string(),
        cloud_fallback: deps.privacy.cloud_fallback,
        sharing_verdict: s.sharing_verdict.to_string(),
        endpoint_source: s.endpoint_source.to_string(),
        model: ModelBindingDto {
            served_model: served_name(),
            verified_by: "served_model_id".to_string(),
            revision_verified: false,
        },
        kinds: PredictKind::ALL
            .into_iter()
            .map(|k| kind_status(deps, k, now_ms))
            .collect(),
    }
}

/// Handler body of `vox_predict_status`. `run_benchmark: true` asks for the one background
/// benchmark (never waited for); an absent or false flag never starts one.
pub fn predict_status_with(args: &Value, deps: &PredictDeps) -> String {
    let parsed: StatusArgs = match serde_json::from_value(args.clone()) {
        Ok(a) => a,
        Err(e) => return ToolResult::<()>::err(e.to_string()).to_json(),
    };
    let now = unix_ms();
    if parsed.run_benchmark == Some(true) {
        deps.runtime.request_benchmark(now);
    }
    match serde_json::to_value(build_status(deps, now)) {
        Ok(v) => ToolResult::ok(v).to_json(),
        Err(e) => ToolResult::<()>::err(e.to_string()).to_json(),
    }
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct FeedbackArgs {
    kind: String,
    outcome: String,
}

/// Parse and validate the feedback arguments.
pub fn parse_feedback(args: &Value) -> Result<(PredictKind, FeedbackOutcome), String> {
    let raw: FeedbackArgs = serde_json::from_value(args.clone()).map_err(|e| e.to_string())?;
    let kind = PredictKind::parse(&raw.kind).ok_or_else(|| {
        format!(
            "kind: unknown value `{}`",
            raw.kind.chars().take(40).collect::<String>()
        )
    })?;
    let outcome = match raw.outcome.as_str() {
        "accepted" => FeedbackOutcome::Accepted,
        "dismissed" => FeedbackOutcome::Dismissed,
        other => {
            return Err(format!(
                "outcome: must be accepted or dismissed, got `{}`",
                other.chars().take(40).collect::<String>()
            ));
        }
    };
    Ok((kind, outcome))
}

/// Handler body of `vox_predict_feedback`: one count-only event, nothing else.
pub fn predict_feedback_with(args: &Value, deps: &PredictDeps) -> String {
    match parse_feedback(args) {
        Ok((kind, outcome)) => {
            (deps.feedback)(kind, outcome);
            ToolResult::ok(serde_json::json!({"recorded": true})).to_json()
        }
        Err(e) => ToolResult::<()>::err(e).to_json(),
    }
}
