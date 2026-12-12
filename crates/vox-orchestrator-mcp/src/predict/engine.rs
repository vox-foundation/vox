//! The prediction engine: one fixed order, every refusal before any network call.
//!
//! gate hook -> tier hook -> kind input check -> context -> dispatch -> wrap. The two hooks are
//! fail closed in production (`production_gate`, `production_tier`): plans 06 and 07 supply the
//! measured tier and the offline result that open them. The whole request, after the hooks, runs
//! under one deadline; plan 03's per-attempt deadline cannot add up to more than that.

use std::time::{Duration, Instant};

use vox_orchestrator::models::ModelRegistry;

use super::PredictKind;
use super::context::{ContextRefusal, TurnRef, build_context, scrub_draft};
use super::dispatch::{DispatchError, DispatchRequest, Source, dispatch};
use super::memo::Memo;
use super::model_check::ModelCheckCache;
use super::route::{PredictPrivacyCfg, RouteRefusal};
use super::supersede::SupersedeRegistry;

/// A stored turn, owned (the tool reads the history out of the orchestrator context).
#[derive(Debug, Clone)]
pub struct OwnedTurn {
    pub id: String,
    pub role: String,
    pub content: String,
}

#[derive(Debug, Clone)]
pub struct PredictRequest {
    pub session_id: String,
    pub kind: PredictKind,
    pub draft: Option<String>,
    pub request_id: Option<u64>,
    pub history: Vec<OwnedTurn>,
}

/// Why the offline-result gate for a kind is closed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GateRefusal {
    NoOfflineResult,
    Stale,
    Unreadable,
}

/// Why no latency tier is available for a kind.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TierRefusal {
    Off,
}

/// Closed set of reasons a request was refused. Every one means no text left the process.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Refusal {
    GateNoOfflineResult,
    GateStale,
    GateUnreadable,
    TierOff,
    PrivacyNoTurn,
    PrivacySecret,
    PrivacyEmpty,
    PrivacyTooManyRedactions,
    RouteNotLoopback,
    RouteNoCandidate,
    RouteMissingPredictTag,
    ModelUnverified,
    ModelMismatch,
    DraftRequired,
    LocalFailed,
    Timeout,
    CloudDenied,
}

impl Refusal {
    pub const ALL: [Self; 17] = [
        Self::GateNoOfflineResult,
        Self::GateStale,
        Self::GateUnreadable,
        Self::TierOff,
        Self::PrivacyNoTurn,
        Self::PrivacySecret,
        Self::PrivacyEmpty,
        Self::PrivacyTooManyRedactions,
        Self::RouteNotLoopback,
        Self::RouteNoCandidate,
        Self::RouteMissingPredictTag,
        Self::ModelUnverified,
        Self::ModelMismatch,
        Self::DraftRequired,
        Self::LocalFailed,
        Self::Timeout,
        Self::CloudDenied,
    ];

    #[must_use]
    pub fn slug(self) -> &'static str {
        match self {
            Self::GateNoOfflineResult => "gate_no_offline_result",
            Self::GateStale => "gate_stale",
            Self::GateUnreadable => "gate_unreadable",
            Self::TierOff => "tier_off",
            Self::PrivacyNoTurn => "privacy_no_turn",
            Self::PrivacySecret => "privacy_secret",
            Self::PrivacyEmpty => "privacy_empty",
            Self::PrivacyTooManyRedactions => "privacy_too_many_redactions",
            Self::RouteNotLoopback => "route_not_loopback",
            Self::RouteNoCandidate => "route_no_candidate",
            Self::RouteMissingPredictTag => "route_missing_predict_tag",
            Self::ModelUnverified => "model_unverified",
            Self::ModelMismatch => "model_mismatch",
            Self::DraftRequired => "draft_required",
            Self::LocalFailed => "local_failed",
            Self::Timeout => "timeout",
            Self::CloudDenied => "cloud_denied",
        }
    }
}

impl From<GateRefusal> for Refusal {
    fn from(g: GateRefusal) -> Self {
        match g {
            GateRefusal::NoOfflineResult => Self::GateNoOfflineResult,
            GateRefusal::Stale => Self::GateStale,
            GateRefusal::Unreadable => Self::GateUnreadable,
        }
    }
}

impl From<ContextRefusal> for Refusal {
    fn from(c: ContextRefusal) -> Self {
        match c {
            ContextRefusal::NoTurn => Self::PrivacyNoTurn,
            ContextRefusal::SecretRemains => Self::PrivacySecret,
            ContextRefusal::TooManyRedactions => Self::PrivacyTooManyRedactions,
            ContextRefusal::EmptyAfterScrub => Self::PrivacyEmpty,
        }
    }
}

/// The user-facing reason for a dispatch failure. A denied cloud fallback reports the local
/// failure that led to it, never the denial (plan 03 note).
fn refusal_for(err: DispatchError) -> Refusal {
    match err {
        DispatchError::Route(RouteRefusal::NotLoopback) => Refusal::RouteNotLoopback,
        DispatchError::Route(RouteRefusal::MissingPredictTag) => Refusal::RouteMissingPredictTag,
        DispatchError::Route(_) => Refusal::RouteNoCandidate,
        DispatchError::Local(_) | DispatchError::Cloud(_) => Refusal::LocalFailed,
        DispatchError::Timeout => Refusal::Timeout,
        DispatchError::CloudDenied { local, .. } => refusal_for(*local),
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PredictSource {
    Local,
    Cloud,
    Memo,
}

impl PredictSource {
    #[must_use]
    pub fn slug(self) -> &'static str {
        match self {
            Self::Local => "local",
            Self::Cloud => "cloud",
            Self::Memo => "memo",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Prediction {
    pub kind: PredictKind,
    /// `next_prompt` and `live_ghost`: the single line.
    pub text: Option<String>,
    /// `reply_chips`: the chips.
    pub chips: Vec<String>,
    pub source: PredictSource,
    /// `local-live` or `local-turn-end`.
    pub tier: &'static str,
    pub model_id: String,
    pub latency_ms: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PredictOutcome {
    Ok(Prediction),
    Refused(Refusal),
    /// A newer request replaced this one (plan 05).
    Superseded,
    /// The model answered but nothing usable survived.
    Empty,
}

pub type GateFn = dyn Fn(PredictKind) -> Result<(), GateRefusal> + Send + Sync;
pub type TierFn = dyn Fn(PredictKind) -> Result<&'static str, TierRefusal> + Send + Sync;

/// Production gate: closed. Plan 07 replaces it with the per-kind offline-result check.
pub fn production_gate(_kind: PredictKind) -> Result<(), GateRefusal> {
    Err(GateRefusal::NoOfflineResult)
}

/// Production tier: off. Plan 06 replaces it with the measured-latency tier.
pub fn production_tier(_kind: PredictKind) -> Result<&'static str, TierRefusal> {
    Err(TierRefusal::Off)
}

/// Whole-request budget per kind: a ghost continuation is worthless late.
#[must_use]
pub fn default_deadline(kind: PredictKind) -> Duration {
    match kind {
        PredictKind::LiveGhost => Duration::from_millis(1000),
        PredictKind::NextPrompt | PredictKind::ReplyChips => Duration::from_millis(5000),
    }
}

/// Everything the engine depends on, so tests inject their own and production passes statics.
pub struct EngineDeps<'a> {
    pub privacy: &'a PredictPrivacyCfg,
    pub registry: &'a ModelRegistry,
    pub gate: &'a GateFn,
    pub tier: &'a TierFn,
    pub memo: &'a Memo,
    pub supersede: &'a SupersedeRegistry,
    pub model_cache: &'a ModelCheckCache,
    /// Milliseconds on a monotonic clock; memo and model-check expiry read it.
    pub clock: &'a (dyn Fn() -> u64 + Send + Sync),
    pub deadline: fn(PredictKind) -> Duration,
}

fn turn_refs(history: &[OwnedTurn]) -> Vec<TurnRef<'_>> {
    history
        .iter()
        .map(|t| TurnRef {
            id: &t.id,
            role: &t.role,
            content: &t.content,
        })
        .collect()
}

/// Wrap the model's raw text. Plan 04 task 3 replaces this with the per-kind filters.
fn wrap(kind: PredictKind, raw: &str) -> (Option<String>, Vec<String>) {
    match kind {
        PredictKind::ReplyChips => (
            None,
            raw.lines()
                .map(str::trim)
                .filter(|l| !l.is_empty())
                .take(3)
                .map(str::to_string)
                .collect(),
        ),
        _ => (Some(raw.trim().to_string()), Vec::new()),
    }
}

async fn run_inner(
    req: &PredictRequest,
    deps: &EngineDeps<'_>,
    tier: &'static str,
    draft: Option<String>,
    started: Instant,
) -> PredictOutcome {
    let context = match build_context(&turn_refs(&req.history)) {
        Ok(c) => c,
        Err(e) => return PredictOutcome::Refused(e.into()),
    };
    let budget = (deps.deadline)(req.kind);
    let dispatched = dispatch(&DispatchRequest {
        kind: req.kind,
        context: &context,
        draft: draft.as_deref(),
        registry: deps.registry,
        privacy: deps.privacy,
        deadline: budget,
    })
    .await;
    match dispatched {
        Err(e) => PredictOutcome::Refused(refusal_for(e)),
        Ok(out) => {
            let (text, chips) = wrap(req.kind, &out.text);
            if text.as_deref().is_none_or(str::is_empty) && chips.is_empty() {
                return PredictOutcome::Empty;
            }
            PredictOutcome::Ok(Prediction {
                kind: req.kind,
                text: text.filter(|t| !t.is_empty()),
                chips,
                source: match out.source {
                    Source::Local => PredictSource::Local,
                    Source::Cloud => PredictSource::Cloud,
                },
                tier,
                model_id: out.model_id,
                latency_ms: u32::try_from(started.elapsed().as_millis()).unwrap_or(u32::MAX),
            })
        }
    }
}

/// Run one prediction request.
pub async fn run(req: &PredictRequest, deps: &EngineDeps<'_>) -> PredictOutcome {
    let started = Instant::now();
    if let Err(g) = (deps.gate)(req.kind) {
        return PredictOutcome::Refused(g.into());
    }
    let tier = match (deps.tier)(req.kind) {
        Ok(t) => t,
        Err(TierRefusal::Off) => return PredictOutcome::Refused(Refusal::TierOff),
    };
    let draft = match req.kind {
        PredictKind::LiveGhost => {
            let Some(raw) = req.draft.as_deref().filter(|d| !d.trim().is_empty()) else {
                return PredictOutcome::Refused(Refusal::DraftRequired);
            };
            match scrub_draft(raw) {
                Ok(d) if !d.trim().is_empty() => Some(d),
                Ok(_) => return PredictOutcome::Refused(Refusal::DraftRequired),
                Err(e) => return PredictOutcome::Refused(e.into()),
            }
        }
        _ => None,
    };
    let budget = (deps.deadline)(req.kind);
    tokio::time::timeout(budget, run_inner(req, deps, tier, draft, started))
        .await
        .unwrap_or(PredictOutcome::Refused(Refusal::Timeout))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn refusal_slugs_are_unique_snake_case_and_complete() {
        let mut seen = std::collections::BTreeSet::new();
        for r in Refusal::ALL {
            let s = r.slug();
            assert!(s.chars().all(|c| c.is_ascii_lowercase() || c == '_'), "{s}");
            assert!(seen.insert(s), "duplicate slug {s}");
        }
        assert_eq!(seen.len(), 17);
    }

    #[test]
    fn the_production_hooks_refuse_every_kind() {
        for k in PredictKind::ALL {
            assert_eq!(production_gate(k), Err(GateRefusal::NoOfflineResult));
            assert_eq!(production_tier(k), Err(TierRefusal::Off));
        }
    }

    #[test]
    fn a_denied_cloud_fallback_reports_the_local_failure() {
        use super::super::route::CloudDenied;
        let e = DispatchError::CloudDenied {
            local: Box::new(DispatchError::Timeout),
            why: CloudDenied::FlagOff,
        };
        assert_eq!(refusal_for(e), Refusal::Timeout);
        assert_eq!(
            refusal_for(DispatchError::Route(RouteRefusal::NotLoopback)),
            Refusal::RouteNotLoopback
        );
    }

    #[test]
    fn chips_keep_at_most_three_nonblank_lines_and_text_is_trimmed() {
        let (t, c) = wrap(PredictKind::ReplyChips, "a\n\n b \nc\nd");
        assert!(t.is_none());
        assert_eq!(c, vec!["a", "b", "c"]);
        let (t, c) = wrap(PredictKind::NextPrompt, "  hi there \n");
        assert_eq!(t.as_deref(), Some("hi there"));
        assert!(c.is_empty());
    }

    #[test]
    fn the_ghost_budget_is_tighter_than_the_others() {
        assert!(
            default_deadline(PredictKind::LiveGhost) < default_deadline(PredictKind::NextPrompt)
        );
    }
}
