//! Canonical unified Socrates escalation verdict reconciling [`crate::socrates`],
//! [`crate::confidence_fusion`], and [`crate::tier_cascade`] (`FUNNEL-04`).
//!
//! All evaluation functions are pure, deterministic, and allocation-free.

use serde::{Deserialize, Serialize};
use vox_orchestrator_types::socrates_policy::{ConfidencePolicy, RiskDecision};

use crate::confidence_fusion::FusionDecision;
use crate::socrates::SocratesGateOutcome;
use crate::tier_cascade::{AlarmLevel, CompositeSignal};

/// Canonical unified escalation action across Socrates grounding, confidence fusion,
/// and three-tier model cascade routing (`FUNNEL-04`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SocratesEscalationVerdict {
    /// Confidence satisfies shipping floor (`>= 0.85`, or `>= 0.70` when budget-capped) with clean grounding.
    Ship,
    /// Near-threshold variance (`[0.70, 0.85)`): resample at current tier to check self-consistency.
    Resample,
    /// Moderate evidence gap (`[0.55, 0.70)` or budget-capped tier upgrade): fetch additional RAG context.
    Retrieve,
    /// Low confidence (`[0.50, 0.55)`) or circuit-breaker `Warning+` stress while budget remains: escalate model tier.
    UpgradeTier,
    /// Deep uncertainty (`[0.35, 0.50)`) while budget remains: spawn dedicated Socratic research/clarification pass.
    SpawnSocrates,
    /// Hard safety block (`confidence < 0.35`, `contradiction_ratio > 0.40`, fabricated tool claim, or exhausted budget under deep uncertainty).
    Abstain,
}

impl std::fmt::Display for SocratesEscalationVerdict {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Ship => write!(f, "ship"),
            Self::Resample => write!(f, "resample"),
            Self::Retrieve => write!(f, "retrieve"),
            Self::UpgradeTier => write!(f, "upgrade_tier"),
            Self::SpawnSocrates => write!(f, "spawn_socrates"),
            Self::Abstain => write!(f, "abstain"),
        }
    }
}

impl From<FusionDecision> for SocratesEscalationVerdict {
    fn from(d: FusionDecision) -> Self {
        match d {
            FusionDecision::Ship => Self::Ship,
            FusionDecision::Resample => Self::Resample,
            FusionDecision::Retrieve => Self::Retrieve,
            FusionDecision::SpawnSocrates => Self::SpawnSocrates,
            FusionDecision::Abstain => Self::Abstain,
        }
    }
}

impl SocratesEscalationVerdict {
    /// Project unified verdict onto coarse [`RiskDecision`] triage (`Answer` / `Ask` / `Abstain`).
    #[must_use]
    #[inline]
    pub const fn to_risk_decision(self) -> RiskDecision {
        match self {
            Self::Ship | Self::Resample => RiskDecision::Answer,
            Self::Retrieve | Self::UpgradeTier | Self::SpawnSocrates => RiskDecision::Ask,
            Self::Abstain => RiskDecision::Abstain,
        }
    }

    /// True when no further retry/retrieval/escalation loop should be dispatched (`Ship` or `Abstain`).
    #[must_use]
    #[inline]
    pub const fn is_terminal(self) -> bool {
        matches!(self, Self::Ship | Self::Abstain)
    }
}

/// Reconciled threshold ladder bridging `ConfidencePolicy`, `FusionConfig`, and `TierCascadeConfig`.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct UnifiedEscalationThresholds {
    /// Direct ship floor (`FusionConfig::default().ship = 0.85`).
    pub ship_confidence: f64,
    /// Self-consistency resample floor (`FusionConfig::default().resample = 0.70`).
    pub resample_confidence: f64,
    /// Tier-upgrade / clarification ceiling (`ConfidencePolicy::DEFAULT_ASK_FOR_HELP_THRESHOLD = 0.55`
    /// and `TierCascadeConfig::default().low_confidence_threshold = 0.55`).
    pub upgrade_tier_ceiling: f64,
    /// Local retrieval floor (`FusionConfig::default().retrieve = 0.50`).
    pub retrieve_floor: f64,
    /// Hard abstention floor (`ConfidencePolicy::DEFAULT_ABSTAIN_THRESHOLD = 0.35`).
    pub abstain_floor: f64,
    /// Maximum contradiction ratio permitted before forced abstention (`ConfidencePolicy::DEFAULT_MAX_CONTRADICTION_RATIO_FOR_ANSWER = 0.40`).
    pub max_contradiction_ratio: f64,
}

impl Default for UnifiedEscalationThresholds {
    fn default() -> Self {
        Self {
            ship_confidence: 0.85,
            resample_confidence: 0.70,
            upgrade_tier_ceiling: ConfidencePolicy::DEFAULT_ASK_FOR_HELP_THRESHOLD,
            retrieve_floor: 0.50,
            abstain_floor: ConfidencePolicy::DEFAULT_ABSTAIN_THRESHOLD,
            max_contradiction_ratio: ConfidencePolicy::DEFAULT_MAX_CONTRADICTION_RATIO_FOR_ANSWER,
        }
    }
}

/// Pure canonical evaluator reconciling Socrates confidence/contradiction gates,
/// composite confidence-fusion bands, and circuit-breaker / budget tier-cascade rules (`FUNNEL-04`).
#[must_use]
#[inline]
pub fn evaluate_unified_escalation(
    confidence: f64,
    contradiction_ratio: f64,
    fabricated_tool_claim: bool,
    alarm_warning_or_higher: bool,
    budget_exhausted: bool,
) -> SocratesEscalationVerdict {
    evaluate_unified_escalation_with_thresholds(
        confidence,
        contradiction_ratio,
        fabricated_tool_claim,
        alarm_warning_or_higher,
        budget_exhausted,
        &UnifiedEscalationThresholds::default(),
    )
}

/// [`evaluate_unified_escalation`] parameterized over explicit [`UnifiedEscalationThresholds`].
#[must_use]
#[inline]
pub fn evaluate_unified_escalation_with_thresholds(
    confidence: f64,
    contradiction_ratio: f64,
    fabricated_tool_claim: bool,
    alarm_warning_or_higher: bool,
    budget_exhausted: bool,
    thresholds: &UnifiedEscalationThresholds,
) -> SocratesEscalationVerdict {
    if fabricated_tool_claim || !confidence.is_finite() || !contradiction_ratio.is_finite() {
        return SocratesEscalationVerdict::Abstain;
    }
    let c = confidence.clamp(0.0, 1.0);
    let cr = contradiction_ratio.clamp(0.0, 1.0);

    // 1. Hard safety & abstention gates (`socrates.rs` / `ConfidencePolicy`).
    if cr > thresholds.max_contradiction_ratio || c < thresholds.abstain_floor {
        return SocratesEscalationVerdict::Abstain;
    }

    // 2. Circuit-breaker `Warning+` stress signal (`tier_cascade.rs`).
    if alarm_warning_or_higher {
        return if !budget_exhausted {
            SocratesEscalationVerdict::UpgradeTier
        } else if c < thresholds.upgrade_tier_ceiling {
            SocratesEscalationVerdict::Abstain
        } else {
            SocratesEscalationVerdict::Retrieve
        };
    }

    // 3. Deep uncertainty `[0.35, 0.50)` (`socrates.rs` + `confidence_fusion.rs`).
    if c < thresholds.retrieve_floor {
        return if budget_exhausted {
            SocratesEscalationVerdict::Abstain
        } else {
            SocratesEscalationVerdict::SpawnSocrates
        };
    }

    // 4. Low-confidence tier-upgrade band `[0.50, 0.55)` (`tier_cascade.rs` + `ConfidencePolicy`).
    if c < thresholds.upgrade_tier_ceiling {
        return if budget_exhausted {
            SocratesEscalationVerdict::Retrieve
        } else {
            SocratesEscalationVerdict::UpgradeTier
        };
    }

    // 5. Moderate evidence gap `[0.55, 0.70)` (`confidence_fusion.rs`).
    if c < thresholds.resample_confidence {
        return SocratesEscalationVerdict::Retrieve;
    }

    // 6. Self-consistency resample band `[0.70, 0.85)` (`confidence_fusion.rs`).
    if c < thresholds.ship_confidence {
        return if budget_exhausted {
            SocratesEscalationVerdict::Ship
        } else {
            SocratesEscalationVerdict::Resample
        };
    }

    // 7. High-confidence shipping floor `>= 0.85`.
    SocratesEscalationVerdict::Ship
}

/// Evaluate the unified escalation verdict directly from a [`SocratesGateOutcome`] and [`CompositeSignal`].
#[must_use]
#[inline]
pub fn evaluate_from_gate_and_signal(
    gate: &SocratesGateOutcome,
    fabricated_tool_claim: bool,
    signal: &CompositeSignal,
) -> SocratesEscalationVerdict {
    let effective_conf = gate.confidence.min(signal.confidence);
    evaluate_unified_escalation(
        effective_conf,
        gate.contradiction_ratio,
        fabricated_tool_claim,
        signal.alarm_level >= AlarmLevel::Warning,
        signal.budget_exhausted,
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use vox_orchestrator_types::socrates_policy::{RiskBand, SocratesResearchDecision};

    #[test]
    fn monotonic_confidence_ladder_reaches_all_six_verdicts() {
        assert_eq!(
            evaluate_unified_escalation(0.20, 0.0, false, false, false),
            SocratesEscalationVerdict::Abstain
        );
        assert_eq!(
            evaluate_unified_escalation(0.35, 0.0, false, false, false),
            SocratesEscalationVerdict::SpawnSocrates
        );
        assert_eq!(
            evaluate_unified_escalation(0.49, 0.0, false, false, false),
            SocratesEscalationVerdict::SpawnSocrates
        );
        assert_eq!(
            evaluate_unified_escalation(0.50, 0.0, false, false, false),
            SocratesEscalationVerdict::UpgradeTier
        );
        assert_eq!(
            evaluate_unified_escalation(0.54, 0.0, false, false, false),
            SocratesEscalationVerdict::UpgradeTier
        );
        assert_eq!(
            evaluate_unified_escalation(0.55, 0.0, false, false, false),
            SocratesEscalationVerdict::Retrieve
        );
        assert_eq!(
            evaluate_unified_escalation(0.69, 0.0, false, false, false),
            SocratesEscalationVerdict::Retrieve
        );
        assert_eq!(
            evaluate_unified_escalation(0.70, 0.0, false, false, false),
            SocratesEscalationVerdict::Resample
        );
        assert_eq!(
            evaluate_unified_escalation(0.84, 0.0, false, false, false),
            SocratesEscalationVerdict::Resample
        );
        assert_eq!(
            evaluate_unified_escalation(0.85, 0.0, false, false, false),
            SocratesEscalationVerdict::Ship
        );
    }

    #[test]
    fn fabricated_tool_claim_and_high_contradiction_force_abstain() {
        // Even at 0.99 confidence, fabricated tool claims or contradiction > 0.40 hard-abstain.
        assert_eq!(
            evaluate_unified_escalation(0.99, 0.0, true, false, false),
            SocratesEscalationVerdict::Abstain
        );
        assert_eq!(
            evaluate_unified_escalation(0.95, 0.41, false, false, false),
            SocratesEscalationVerdict::Abstain
        );
        // Exact 0.40 boundary is still permitted to proceed.
        assert_eq!(
            evaluate_unified_escalation(0.90, 0.40, false, false, false),
            SocratesEscalationVerdict::Ship
        );
        // Non-finite inputs fail closed to Abstain.
        assert_eq!(
            evaluate_unified_escalation(f64::NAN, 0.0, false, false, false),
            SocratesEscalationVerdict::Abstain
        );
    }

    #[test]
    fn circuit_breaker_warning_upgrades_tier_unless_budget_exhausted() {
        assert_eq!(
            evaluate_unified_escalation(0.88, 0.05, false, true, false),
            SocratesEscalationVerdict::UpgradeTier
        );
        // When budget is exhausted, UpgradeTier is blocked: high/moderate confidence falls back to Retrieve,
        // while low confidence (< 0.55) under Warning alarm abstains cleanly.
        assert_eq!(
            evaluate_unified_escalation(0.75, 0.05, false, true, true),
            SocratesEscalationVerdict::Retrieve
        );
        assert_eq!(
            evaluate_unified_escalation(0.52, 0.05, false, true, true),
            SocratesEscalationVerdict::Abstain
        );
    }

    #[test]
    fn budget_exhausted_caps_paid_escalations_across_bands() {
        // [0.35, 0.50) cannot spawn paid Socratic subagent -> Abstain
        assert_eq!(
            evaluate_unified_escalation(0.42, 0.0, false, false, true),
            SocratesEscalationVerdict::Abstain
        );
        // [0.50, 0.55) cannot upgrade model tier -> Retrieve
        assert_eq!(
            evaluate_unified_escalation(0.52, 0.0, false, false, true),
            SocratesEscalationVerdict::Retrieve
        );
        // [0.55, 0.70) local RAG Retrieve remains available
        assert_eq!(
            evaluate_unified_escalation(0.62, 0.0, false, false, true),
            SocratesEscalationVerdict::Retrieve
        );
        // [0.70, 0.85) skips paid extra resample tokens -> Ship
        assert_eq!(
            evaluate_unified_escalation(0.76, 0.0, false, false, true),
            SocratesEscalationVerdict::Ship
        );
    }

    #[test]
    fn conversions_and_gate_signal_bridge_are_consistent() {
        assert_eq!(
            SocratesEscalationVerdict::from(FusionDecision::Ship),
            SocratesEscalationVerdict::Ship
        );
        assert_eq!(
            SocratesEscalationVerdict::from(FusionDecision::SpawnSocrates),
            SocratesEscalationVerdict::SpawnSocrates
        );
        assert_eq!(
            SocratesEscalationVerdict::Ship.to_risk_decision(),
            RiskDecision::Answer
        );
        assert_eq!(
            SocratesEscalationVerdict::UpgradeTier.to_risk_decision(),
            RiskDecision::Ask
        );
        assert_eq!(
            SocratesEscalationVerdict::Abstain.to_risk_decision(),
            RiskDecision::Abstain
        );
        assert!(SocratesEscalationVerdict::Ship.is_terminal());
        assert!(SocratesEscalationVerdict::Abstain.is_terminal());
        assert!(!SocratesEscalationVerdict::UpgradeTier.is_terminal());
        assert_eq!(
            SocratesEscalationVerdict::UpgradeTier.to_string(),
            "upgrade_tier"
        );

        let gate = SocratesGateOutcome {
            decision: RiskDecision::Answer,
            confidence: 0.82,
            contradiction_ratio: 0.10,
            band: RiskBand::High,
            research_decision: SocratesResearchDecision {
                should_research: false,
                trigger: "ok".into(),
                suggested_query: None,
            },
        };
        let sig = CompositeSignal {
            complexity: 6,
            alarm_level: AlarmLevel::Warning,
            confidence: 0.80,
            budget_exhausted: false,
        };
        assert_eq!(
            evaluate_from_gate_and_signal(&gate, false, &sig),
            SocratesEscalationVerdict::UpgradeTier
        );
    }
}
