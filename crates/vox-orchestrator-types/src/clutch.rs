use serde::{Deserialize, Serialize};

use crate::routing_values::CostPreference;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum QualityLevel {
    Flash,
    #[default]
    Balanced,
    Premium,
}

impl QualityLevel {
    /// Map quality level to a cost preference for model selection.
    ///
    /// - `Flash` resolves to [`CostPreference::Economy`].
    /// - `Balanced` resolves to [`CostPreference::Balanced`] (`MODE-02`).
    /// - `Premium` resolves to [`CostPreference::Performance`].
    #[must_use]
    pub fn to_cost_preference(self) -> CostPreference {
        match self {
            Self::Flash => CostPreference::Economy,
            Self::Balanced => CostPreference::Balanced,
            Self::Premium => CostPreference::Performance,
        }
    }
}

/// Budget-gate aggressiveness selected by the clutch.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum BudgetAggressiveness {
    Aggressive,
    Default,
    Relaxed,
}

impl BudgetAggressiveness {
    /// `(downgrade_fraction, halt_fraction)` for the orchestrator budget gate.
    #[must_use]
    pub fn thresholds(self) -> (f64, f64) {
        match self {
            Self::Aggressive => (0.70, 0.90),
            Self::Default => (0.80, 0.95),
            Self::Relaxed => (0.90, 1.0),
        }
    }
}

/// Resolved control knobs for one clutch detent. Pure data — no I/O.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ResolvedClutch {
    pub quality: QualityLevel,
    pub cost_preference: CostPreference,
    pub axes: (u8, u8, u8),
    pub force_free_pool: bool,
    pub always_delegate_free: bool,
    pub delegate_free_when_simple: bool,
    pub budget_gate: BudgetAggressiveness,
}

/// User-facing "how much gas" control. Single SSOT for the four detents.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum ClutchProfile {
    Free,
    #[default]
    Efficiency,
    Balanced,
    Genius,
}

impl ClutchProfile {
    /// Parse a GUI-supplied label into a profile. Case-insensitive; matches
    /// `lib/driveConsole.ts` `ClutchId` exactly (`free`|`efficiency`|`balanced`|`genius`).
    /// Unknown labels return `None`.
    #[must_use]
    pub fn from_label(label: &str) -> Option<Self> {
        match label.trim().to_ascii_lowercase().as_str() {
            "free" => Some(Self::Free),
            "efficiency" => Some(Self::Efficiency),
            "balanced" => Some(Self::Balanced),
            "genius" => Some(Self::Genius),
            _ => None,
        }
    }

    #[must_use]
    pub fn resolve(self) -> ResolvedClutch {
        match self {
            Self::Free => ResolvedClutch {
                quality: QualityLevel::Flash,
                cost_preference: CostPreference::Economy,
                axes: (70, 15, 15),
                force_free_pool: true,
                always_delegate_free: true,
                delegate_free_when_simple: true,
                budget_gate: BudgetAggressiveness::Aggressive,
            },
            Self::Efficiency => ResolvedClutch {
                quality: QualityLevel::Flash,
                cost_preference: CostPreference::Economy,
                axes: (70, 15, 15),
                force_free_pool: false,
                always_delegate_free: false,
                delegate_free_when_simple: true,
                budget_gate: BudgetAggressiveness::Default,
            },
            Self::Balanced => ResolvedClutch {
                quality: QualityLevel::Balanced,
                cost_preference: CostPreference::Balanced,
                axes: (33, 33, 34),
                force_free_pool: false,
                always_delegate_free: false,
                delegate_free_when_simple: false,
                budget_gate: BudgetAggressiveness::Default,
            },
            Self::Genius => ResolvedClutch {
                quality: QualityLevel::Premium,
                cost_preference: CostPreference::Performance,
                axes: (15, 15, 70),
                force_free_pool: false,
                always_delegate_free: false,
                delegate_free_when_simple: false,
                budget_gate: BudgetAggressiveness::Relaxed,
            },
        }
    }
}

/// Unified hybrid local-LAN / cloud routing mode reconciling user Clutch knobs
/// with [`ClutchProfile`] and privacy/fallback policies.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum HybridClutchMode {
    LocalOnly,
    #[default]
    LocalFirstCloudBurst,
    Balanced,
    CloudPriority,
}

/// Queue/wait thresholds controlling when a reachable-but-busy LAN GPU peer
/// holds work locally versus bursting to cloud APIs (e.g. OpenRouter).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct ClutchRoutingPolicy {
    pub mode: HybridClutchMode,
    pub max_local_queue_depth: usize,
    pub max_local_wait_ms: u64,
    pub allow_cloud_burst: bool,
    pub allow_mid_stream_replay: bool,
}

impl ClutchRoutingPolicy {
    /// Derive the hybrid routing policy from a [`ClutchProfile`] and privacy flag.
    #[must_use]
    pub fn from_clutch_profile(profile: ClutchProfile, local_only: bool) -> Self {
        if local_only {
            return Self {
                mode: HybridClutchMode::LocalOnly,
                max_local_queue_depth: usize::MAX,
                max_local_wait_ms: u64::MAX,
                allow_cloud_burst: false,
                allow_mid_stream_replay: true,
            };
        }
        match profile {
            ClutchProfile::Free => Self {
                mode: HybridClutchMode::LocalFirstCloudBurst,
                max_local_queue_depth: 8,
                max_local_wait_ms: 15_000,
                allow_cloud_burst: false,
                allow_mid_stream_replay: true,
            },
            ClutchProfile::Efficiency => Self {
                mode: HybridClutchMode::LocalFirstCloudBurst,
                max_local_queue_depth: 4,
                max_local_wait_ms: 5_000,
                allow_cloud_burst: true,
                allow_mid_stream_replay: true,
            },
            ClutchProfile::Balanced => Self {
                mode: HybridClutchMode::Balanced,
                max_local_queue_depth: 2,
                max_local_wait_ms: 2_000,
                allow_cloud_burst: true,
                allow_mid_stream_replay: true,
            },
            ClutchProfile::Genius => Self {
                mode: HybridClutchMode::CloudPriority,
                max_local_queue_depth: 0,
                max_local_wait_ms: 0,
                allow_cloud_burst: true,
                allow_mid_stream_replay: true,
            },
        }
    }

    /// Return `true` when the request should burst to cloud APIs given live local
    /// reachability, queue depth, and time already waited for local capacity.
    #[must_use]
    pub fn should_burst_to_cloud(
        &self,
        local_reachable: bool,
        local_queue_depth: usize,
        waited_ms: u64,
    ) -> bool {
        if !self.allow_cloud_burst || self.mode == HybridClutchMode::LocalOnly {
            return false;
        }
        if self.mode == HybridClutchMode::CloudPriority {
            return true;
        }
        if !local_reachable {
            return true;
        }
        local_queue_depth > self.max_local_queue_depth || waited_ms >= self.max_local_wait_ms
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hybrid_clutch_policy_respects_busy_lan_thresholds_and_local_only() {
        let local_only = ClutchRoutingPolicy::from_clutch_profile(ClutchProfile::Genius, true);
        assert_eq!(local_only.mode, HybridClutchMode::LocalOnly);
        assert!(!local_only.should_burst_to_cloud(false, 999, 999_999));

        let free = ClutchRoutingPolicy::from_clutch_profile(ClutchProfile::Free, false);
        assert!(!free.should_burst_to_cloud(false, 99, 60_000));

        let eff = ClutchRoutingPolicy::from_clutch_profile(ClutchProfile::Efficiency, false);
        assert_eq!(eff.mode, HybridClutchMode::LocalFirstCloudBurst);
        // Reachable & busy within thresholds -> hold locally instead of paying cloud.
        assert!(!eff.should_burst_to_cloud(true, 3, 1_000));
        // Queue depth exceeded -> burst.
        assert!(eff.should_burst_to_cloud(true, 5, 500));
        // Wait timeout exceeded -> burst.
        assert!(eff.should_burst_to_cloud(true, 1, 5_000));
        // Local peer offline -> burst.
        assert!(eff.should_burst_to_cloud(false, 0, 0));

        let genius = ClutchRoutingPolicy::from_clutch_profile(ClutchProfile::Genius, false);
        assert_eq!(genius.mode, HybridClutchMode::CloudPriority);
        assert!(genius.should_burst_to_cloud(true, 0, 0));
    }

    #[test]
    fn quality_level_and_clutch_profiles_resolve_distinct_cost_preferences() {
        assert_eq!(
            QualityLevel::Flash.to_cost_preference(),
            CostPreference::Economy
        );
        assert_eq!(
            QualityLevel::Balanced.to_cost_preference(),
            CostPreference::Balanced
        );
        assert_eq!(
            QualityLevel::Premium.to_cost_preference(),
            CostPreference::Performance
        );

        assert_eq!(
            ClutchProfile::Free.resolve().cost_preference,
            CostPreference::Economy
        );
        assert_eq!(
            ClutchProfile::Efficiency.resolve().cost_preference,
            CostPreference::Economy
        );
        assert_eq!(
            ClutchProfile::Balanced.resolve().cost_preference,
            CostPreference::Balanced
        );
        assert_eq!(
            ClutchProfile::Genius.resolve().cost_preference,
            CostPreference::Performance
        );
    }
}
