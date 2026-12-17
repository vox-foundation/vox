//! Why a prediction request was refused. Every refusal means no text left the process.

use super::context::ContextRefusal;
use super::dispatch::DispatchError;
use super::route::RouteRefusal;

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
    /// The host was measured and is too slow for this kind (or the tier is demoted).
    Off,
    /// This host has no valid measurement yet; a background benchmark may be running.
    Unmeasured,
}

/// Closed set of reasons a request was refused.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Refusal {
    GateNoOfflineResult,
    GateStale,
    GateUnreadable,
    TierOff,
    TierUnmeasured,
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
    pub const ALL: [Self; 18] = [
        Self::GateNoOfflineResult,
        Self::GateStale,
        Self::GateUnreadable,
        Self::TierOff,
        Self::TierUnmeasured,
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
            Self::TierUnmeasured => "tier_unmeasured",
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

impl From<TierRefusal> for Refusal {
    fn from(t: TierRefusal) -> Self {
        match t {
            TierRefusal::Off => Self::TierOff,
            TierRefusal::Unmeasured => Self::TierUnmeasured,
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
pub(crate) fn refusal_for(err: DispatchError) -> Refusal {
    match err {
        DispatchError::Route(RouteRefusal::NotLoopback) => Refusal::RouteNotLoopback,
        DispatchError::Route(RouteRefusal::MissingPredictTag) => Refusal::RouteMissingPredictTag,
        DispatchError::Route(_) => Refusal::RouteNoCandidate,
        DispatchError::Local(_) | DispatchError::Cloud(_) => Refusal::LocalFailed,
        DispatchError::LocalSkipped => Refusal::ModelUnverified,
        DispatchError::Timeout => Refusal::Timeout,
        DispatchError::CloudDenied { local, .. } => refusal_for(*local),
    }
}
