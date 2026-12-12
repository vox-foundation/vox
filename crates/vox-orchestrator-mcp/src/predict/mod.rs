//! Local-first prediction engine core (664-03): the privacy boundary that decides where a
//! prediction request may go and which text may leave the process.
//!
//! Layout: [`route`] resolves a route (a loopback model, or a cloud model only with a
//! [`route::CloudGrant`]); [`context`] builds the only text that may be sent; [`messages`]
//! assembles the three prompt messages; [`dispatch`] holds the single outbound call site.

pub mod benchmark;
pub mod candidate;
pub mod context;
pub mod dispatch;
pub mod engine;
pub mod filter;
pub mod memo;
pub mod messages;
pub mod model_check;
pub mod refusal;
pub mod route;
pub mod supersede;
pub mod telemetry;
pub mod tier_runtime;
pub mod tool;

use serde::{Deserialize, Serialize};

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
}

/// Output token cap per kind: a ghost continuation is a few words, the others a short sentence.
#[must_use]
pub fn max_output_tokens(kind: PredictKind) -> u64 {
    match kind {
        PredictKind::LiveGhost => 24,
        PredictKind::NextPrompt | PredictKind::ReplyChips => 48,
    }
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
    fn token_caps_follow_the_plan() {
        assert_eq!(max_output_tokens(PredictKind::LiveGhost), 24);
        assert_eq!(max_output_tokens(PredictKind::NextPrompt), 48);
        assert_eq!(max_output_tokens(PredictKind::ReplyChips), 48);
    }
}
