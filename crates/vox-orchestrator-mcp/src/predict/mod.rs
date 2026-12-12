//! Local-first prediction engine core (664-03): the privacy boundary that decides where a
//! prediction request may go and which text may leave the process.
//!
//! Layout: [`route`] resolves a route (a loopback model, or a cloud model only with a
//! [`route::CloudGrant`]); [`context`] builds the only text that may be sent; [`messages`]
//! assembles the three prompt messages; [`dispatch`] holds the single outbound call site.

pub mod benchmark;
pub mod candidate;
pub mod context;
pub mod deps;
pub mod dispatch;
pub mod engine;
pub mod filter;
pub mod gate;
pub mod memo;
pub mod messages;
pub mod model_check;
pub mod refusal;
pub mod route;
pub mod status;
pub mod supersede;
pub mod telemetry;
pub mod tier_runtime;
pub mod tool;

#[cfg(test)]
mod e2e_tests;

use serde::{Deserialize, Serialize};
use vox_populi::mens::predict_core::Kind;

pub use context::PredictContext;

/// The three things the engine can predict.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PredictKind {
    NextPrompt,
    LiveGhost,
    ReplyChips,
}

impl PredictKind {
    pub const ALL: [Self; 3] = [Self::NextPrompt, Self::LiveGhost, Self::ReplyChips];

    #[must_use]
    pub fn slug(self) -> &'static str {
        match self {
            Self::NextPrompt => "next_prompt",
            Self::LiveGhost => "live_ghost",
            Self::ReplyChips => "reply_chips",
        }
    }

    #[must_use]
    pub fn parse(s: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|k| k.slug() == s)
    }

    /// The same kind in the shared prompt-and-filter core.
    #[must_use]
    pub fn core(self) -> Kind {
        match self {
            Self::NextPrompt => Kind::NextPrompt,
            Self::LiveGhost => Kind::LiveGhost,
            Self::ReplyChips => Kind::ReplyChips,
        }
    }
}

/// Output token cap per kind: a ghost continuation is a few words, the others a short sentence.
#[must_use]
pub fn max_output_tokens(kind: PredictKind) -> u64 {
    kind.core().max_output_tokens()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn slugs_round_trip_and_serde_is_snake_case() {
        for k in PredictKind::ALL {
            assert_eq!(PredictKind::parse(k.slug()), Some(k));
            assert_eq!(
                serde_json::to_string(&k).unwrap(),
                format!("\"{}\"", k.slug())
            );
        }
        assert_eq!(PredictKind::parse("NextPrompt"), None);
        assert_eq!(PredictKind::parse(""), None);
    }

    #[test]
    fn every_kind_maps_to_the_shared_core_with_the_same_slug_order_and_caps() {
        let core: Vec<_> = PredictKind::ALL.iter().map(|k| k.core()).collect();
        assert_eq!(core, Kind::ALL.to_vec());
        for k in PredictKind::ALL {
            assert_eq!(k.core().slug(), k.slug());
            assert_eq!(k.core().max_output_tokens(), max_output_tokens(k));
            assert_eq!(
                k.core().single_line(),
                !matches!(k, PredictKind::ReplyChips),
                "{k:?}"
            );
        }
    }

    #[test]
    fn token_caps_follow_the_plan() {
        assert_eq!(max_output_tokens(PredictKind::LiveGhost), 24);
        assert_eq!(max_output_tokens(PredictKind::NextPrompt), 48);
        assert_eq!(max_output_tokens(PredictKind::ReplyChips), 48);
    }
}
