//! L0 pure-data contracts for the pity-timer + model-affinity scheduler (`SCHED-02..06`).

use crate::project_capsule::ProjectPriorityTier;
use serde::{Deserialize, Serialize};

/// Compute target selected by the unified mesh + cloud scheduler.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DispatchTargetKind {
    LocalGpu,
    LanMeshPeer,
    CloudBurst,
}

/// Configurable policy parameters for monotonic pity aging and VRAM affinity.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PitySchedulePolicy {
    pub grace_window_ms: u64,
    pub aging_alpha: f64,
    pub aging_gamma: f64,
    pub starvation_ceiling_ms: u64,
    pub foreground_monopoly_cap: f64,
    pub model_affinity_bonus: f64,
    pub vram_swap_penalty: f64,
}

impl Default for PitySchedulePolicy {
    fn default() -> Self {
        Self {
            grace_window_ms: 2_000,
            aging_alpha: 6.0,
            aging_gamma: 1.25,
            starvation_ceiling_ms: 15_000,
            foreground_monopoly_cap: 0.75,
            model_affinity_bonus: 25.0,
            vram_swap_penalty: 20.0,
        }
    }
}

impl PitySchedulePolicy {
    /// Reject negative, non-finite, or logically inverted scheduling parameters.
    pub fn validate(&self) -> Result<(), String> {
        let non_neg_finite = |name: &str, v: f64| -> Result<(), String> {
            if !v.is_finite() || v < 0.0 {
                return Err(format!("{name} must be finite and >= 0.0, got {v}"));
            }
            Ok(())
        };
        non_neg_finite("aging_alpha", self.aging_alpha)?;
        non_neg_finite("aging_gamma", self.aging_gamma)?;
        non_neg_finite("model_affinity_bonus", self.model_affinity_bonus)?;
        non_neg_finite("vram_swap_penalty", self.vram_swap_penalty)?;
        if !self.foreground_monopoly_cap.is_finite()
            || self.foreground_monopoly_cap <= 0.0
            || self.foreground_monopoly_cap > 1.0
        {
            return Err(format!(
                "foreground_monopoly_cap must be in (0.0, 1.0], got {}",
                self.foreground_monopoly_cap
            ));
        }
        if self.grace_window_ms >= self.starvation_ceiling_ms {
            return Err(format!(
                "grace_window_ms ({}) must be < starvation_ceiling_ms ({})",
                self.grace_window_ms, self.starvation_ceiling_ms
            ));
        }
        Ok(())
    }
}

/// Inspectable per-task scheduling score breakdown surfaced in APIs and GUI.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PityScoreBreakdown {
    pub task_id: String,
    pub project_id: String,
    pub tier: ProjectPriorityTier,
    pub base_weight: f64,
    pub wait_ms: u64,
    pub grace_remaining_ms: u64,
    pub pity_bonus: f64,
    pub ceiling_remaining_ms: u64,
    pub ceiling_override: bool,
    pub affinity_bonus: f64,
    pub swap_penalty: f64,
    pub total_score: f64,
    pub queue_position: usize,
    pub dispatch_target: DispatchTargetKind,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_policy_validates() {
        assert!(PitySchedulePolicy::default().validate().is_ok());
    }

    #[test]
    fn rejects_nan_inf_bad_cap_and_inverted_windows() {
        let p = PitySchedulePolicy {
            aging_alpha: f64::NAN,
            ..Default::default()
        };
        assert!(p.validate().is_err());

        let p = PitySchedulePolicy {
            aging_gamma: f64::INFINITY,
            ..Default::default()
        };
        assert!(p.validate().is_err());

        let p = PitySchedulePolicy {
            model_affinity_bonus: -1.0,
            ..Default::default()
        };
        assert!(p.validate().is_err());

        let p = PitySchedulePolicy {
            foreground_monopoly_cap: 1.5,
            ..Default::default()
        };
        assert!(p.validate().is_err());

        let p = PitySchedulePolicy {
            foreground_monopoly_cap: 0.0,
            ..Default::default()
        };
        assert!(p.validate().is_err());

        let default = PitySchedulePolicy::default();
        let p = PitySchedulePolicy {
            grace_window_ms: default.starvation_ceiling_ms,
            ..default
        };
        assert!(p.validate().is_err());
    }
}
