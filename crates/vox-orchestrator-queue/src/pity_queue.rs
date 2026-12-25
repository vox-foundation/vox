//! Deterministic pity-timer + VRAM model-affinity fair queue (`SCHED-02..03`,
//! `DDD-P11`, `DDD-P12`).

use serde::{Deserialize, Serialize};
use std::collections::VecDeque;

/// Priority tier mirroring `vox_orchestrator_types::ProjectPriorityTier`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum QueuePriorityTier {
    ForegroundInteractive,
    ActiveBackground,
    ScheduledBatch,
}

impl QueuePriorityTier {
    /// Base priority weight before monotonic wait aging and affinity.
    #[must_use]
    pub const fn default_base_weight(self) -> f64 {
        match self {
            Self::ForegroundInteractive => 100.0,
            Self::ActiveBackground => 40.0,
            Self::ScheduledBatch => 10.0,
        }
    }
}

/// Policy parameters controlling aging, ceiling preemption, monopoly cap, and affinity.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct QueuePityPolicy {
    pub grace_window_ms: u64,
    pub aging_alpha: f64,
    pub aging_gamma: f64,
    pub starvation_ceiling_ms: u64,
    pub foreground_monopoly_cap: f64,
    pub model_affinity_bonus: f64,
    pub vram_swap_penalty: f64,
    pub monopoly_window_len: usize,
}

impl Default for QueuePityPolicy {
    fn default() -> Self {
        Self {
            grace_window_ms: 2_000,
            aging_alpha: 6.0,
            aging_gamma: 1.25,
            starvation_ceiling_ms: 15_000,
            foreground_monopoly_cap: 0.75,
            model_affinity_bonus: 25.0,
            vram_swap_penalty: 20.0,
            monopoly_window_len: 20,
        }
    }
}

/// Task enqueued onto [`PityFairQueue`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct QueueTask {
    pub task_id: String,
    pub project_id: String,
    pub agent_source: String,
    pub tier: QueuePriorityTier,
    pub requested_model: Option<String>,
    pub enqueued_at_ms: u64,
}

/// Inspectable per-task score breakdown produced by [`PityFairQueue::peek_scores`].
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PityQueueSnapshot {
    pub task_id: String,
    pub project_id: String,
    pub tier: QueuePriorityTier,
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
}

/// Fair queue enforcing monotonic pity aging, hard starvation ceiling preemption,
/// rolling foreground monopoly cap, and GPU VRAM model-affinity batching.
pub struct PityFairQueue {
    policy: QueuePityPolicy,
    pending: Vec<QueueTask>,
    recent_tiers: VecDeque<QueuePriorityTier>,
}

impl PityFairQueue {
    /// Create a queue governed by `policy`.
    #[must_use]
    pub fn new(policy: QueuePityPolicy) -> Self {
        Self {
            policy,
            pending: Vec::new(),
            recent_tiers: VecDeque::new(),
        }
    }

    /// Push a task onto the queue.
    pub fn enqueue(&mut self, task: QueueTask) {
        self.pending.push(task);
    }

    /// Number of tasks currently waiting.
    #[must_use]
    pub fn len(&self) -> usize {
        self.pending.len()
    }

    /// Whether the queue has no pending tasks.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.pending.is_empty()
    }

    fn score_task(
        &self,
        task: &QueueTask,
        now_ms: u64,
        resident_model: Option<&str>,
    ) -> PityQueueSnapshot {
        let wait_ms = now_ms.saturating_sub(task.enqueued_at_ms);
        let grace_remaining_ms = self.policy.grace_window_ms.saturating_sub(wait_ms);
        let aged_ms = wait_ms.saturating_sub(self.policy.grace_window_ms);
        let pity_bonus = if aged_ms == 0 {
            0.0
        } else {
            let raw =
                self.policy.aging_alpha * (aged_ms as f64 / 1000.0).powf(self.policy.aging_gamma);
            if raw.is_finite() { raw } else { 1.0e9 }
        };
        let ceiling_remaining_ms = self.policy.starvation_ceiling_ms.saturating_sub(wait_ms);
        let ceiling_override = wait_ms >= self.policy.starvation_ceiling_ms;

        let (affinity_bonus, swap_penalty) = match (resident_model, task.requested_model.as_deref())
        {
            (Some(res), Some(req)) if res == req => (self.policy.model_affinity_bonus, 0.0),
            (Some(_), Some(_)) => (0.0, self.policy.vram_swap_penalty),
            _ => (0.0, 0.0),
        };
        let base_weight = task.tier.default_base_weight();
        let total_score = base_weight + pity_bonus + affinity_bonus - swap_penalty;

        PityQueueSnapshot {
            task_id: task.task_id.clone(),
            project_id: task.project_id.clone(),
            tier: task.tier,
            base_weight,
            wait_ms,
            grace_remaining_ms,
            pity_bonus,
            ceiling_remaining_ms,
            ceiling_override,
            affinity_bonus,
            swap_penalty,
            total_score,
            queue_position: 0,
        }
    }

    fn foreground_share_would_exceed_cap(&self) -> bool {
        let window = self.policy.monopoly_window_len.max(1);
        if self.recent_tiers.len() < window.min(4) {
            return false;
        }
        let fg_count = self
            .recent_tiers
            .iter()
            .filter(|t| **t == QueuePriorityTier::ForegroundInteractive)
            .count();
        let evicts_fg = self.recent_tiers.len() == window
            && matches!(
                self.recent_tiers.front(),
                Some(QueuePriorityTier::ForegroundInteractive)
            );
        let next_fg = fg_count + usize::from(!evicts_fg);
        let denom =
            (self.recent_tiers.len() + usize::from(self.recent_tiers.len() < window)) as f64;
        (next_fg as f64) / denom > self.policy.foreground_monopoly_cap
    }

    fn ranked_indices(
        &self,
        now_ms: u64,
        resident_model: Option<&str>,
    ) -> Vec<(usize, PityQueueSnapshot)> {
        let mut scored: Vec<(usize, PityQueueSnapshot)> = self
            .pending
            .iter()
            .enumerate()
            .map(|(idx, t)| (idx, self.score_task(t, now_ms, resident_model)))
            .collect();
        let has_waiting_non_fg = scored.iter().any(|(_, s)| {
            s.tier != QueuePriorityTier::ForegroundInteractive
                && s.wait_ms >= self.policy.grace_window_ms
        });
        let throttle_fg = has_waiting_non_fg && self.foreground_share_would_exceed_cap();

        scored.sort_by(|(ia, a), (ib, b)| {
            // 1. Expired starvation ceiling preempts first (oldest first).
            b.ceiling_override
                .cmp(&a.ceiling_override)
                .then_with(|| {
                    if throttle_fg && !a.ceiling_override && !b.ceiling_override {
                        let a_fg = a.tier == QueuePriorityTier::ForegroundInteractive;
                        let b_fg = b.tier == QueuePriorityTier::ForegroundInteractive;
                        a_fg.cmp(&b_fg)
                    } else if a.ceiling_override && b.ceiling_override {
                        self.pending[*ia]
                            .enqueued_at_ms
                            .cmp(&self.pending[*ib].enqueued_at_ms)
                    } else {
                        std::cmp::Ordering::Equal
                    }
                })
                .then_with(|| {
                    b.total_score
                        .partial_cmp(&a.total_score)
                        .unwrap_or(std::cmp::Ordering::Equal)
                })
                .then_with(|| {
                    self.pending[*ia]
                        .enqueued_at_ms
                        .cmp(&self.pending[*ib].enqueued_at_ms)
                })
        });

        for (pos, (_, snap)) in scored.iter_mut().enumerate() {
            snap.queue_position = pos + 1;
        }
        scored
    }

    /// Inspect ranked score breakdowns without mutating the queue.
    #[must_use]
    pub fn peek_scores(&self, now_ms: u64, resident_model: Option<&str>) -> Vec<PityQueueSnapshot> {
        self.ranked_indices(now_ms, resident_model)
            .into_iter()
            .map(|(_, s)| s)
            .collect()
    }

    /// Pop the next task honoring ceiling preemption, monopoly cap, and score/FIFO tiebreak.
    pub fn pop_next(
        &mut self,
        now_ms: u64,
        resident_model: Option<&str>,
    ) -> Option<(QueueTask, PityQueueSnapshot)> {
        let ranked = self.ranked_indices(now_ms, resident_model);
        let (idx, snap) = ranked.into_iter().next()?;
        let task = self.pending.remove(idx);
        let window = self.policy.monopoly_window_len.max(1);
        if self.recent_tiers.len() == window {
            self.recent_tiers.pop_front();
        }
        self.recent_tiers.push_back(task.tier);
        Some((task, snap))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn task(
        id: &str,
        proj: &str,
        tier: QueuePriorityTier,
        model: Option<&str>,
        enqueued_at_ms: u64,
    ) -> QueueTask {
        QueueTask {
            task_id: id.into(),
            project_id: proj.into(),
            agent_source: "ui_tab".into(),
            tier,
            requested_model: model.map(str::to_owned),
            enqueued_at_ms,
        }
    }

    #[test]
    fn ddd_p11_foreground_burst_cannot_starve_background_or_batch() {
        let policy = QueuePityPolicy {
            grace_window_ms: 2_000,
            starvation_ceiling_ms: 10_000,
            foreground_monopoly_cap: 0.75,
            monopoly_window_len: 20,
            ..QueuePityPolicy::default()
        };
        let mut q = PityFairQueue::new(policy.clone());
        q.enqueue(task(
            "bg-tab2",
            "tab2",
            QueuePriorityTier::ActiveBackground,
            None,
            0,
        ));
        q.enqueue(task(
            "batch-tab3",
            "tab3",
            QueuePriorityTier::ScheduledBatch,
            None,
            0,
        ));

        let mut dispatched = Vec::new();
        for tick in 0..25u64 {
            let now = tick * 500;
            q.enqueue(task(
                &format!("fg-{tick}"),
                "tab1",
                QueuePriorityTier::ForegroundInteractive,
                None,
                now,
            ));
            let (t, _snap) = q.pop_next(now, None).unwrap();
            dispatched.push((now, t));
        }

        let bg_time = dispatched
            .iter()
            .find(|(_, t)| t.task_id == "bg-tab2")
            .map(|(ms, _)| *ms)
            .expect("tab2 background task must dispatch");
        let batch_time = dispatched
            .iter()
            .find(|(_, t)| t.task_id == "batch-tab3")
            .map(|(ms, _)| *ms)
            .expect("tab3 batch task must dispatch");
        assert!(bg_time <= policy.starvation_ceiling_ms);
        assert!(batch_time <= policy.starvation_ceiling_ms);

        // Verify rolling cap while lower tiers were waiting past grace.
        let fg_first_8 = dispatched
            .iter()
            .take(8)
            .filter(|(_, t)| t.tier == QueuePriorityTier::ForegroundInteractive)
            .count();
        assert!(fg_first_8 <= 6, "fg share exceeded 75%: {fg_first_8}/8");
    }

    #[test]
    fn ddd_p12_model_affinity_batches_warm_model_and_reduces_swaps() {
        let mut q = PityFairQueue::new(QueuePityPolicy::default());
        for i in 0..8 {
            let model = if i % 2 == 0 { "model-a" } else { "model-b" };
            q.enqueue(task(
                &format!("t-{i}"),
                "alpha",
                QueuePriorityTier::ForegroundInteractive,
                Some(model),
                i,
            ));
        }
        let mut resident = Some("model-a".to_owned());
        let mut swaps = 0usize;
        while let Some((t, _)) = q.pop_next(100, resident.as_deref()) {
            if t.requested_model != resident {
                swaps += 1;
                resident = t.requested_model;
            }
        }
        assert!(swaps <= 1, "expected <= 1 VRAM swap, got {swaps}");
    }

    #[test]
    fn score_monotonic_and_inspectable_breakdown() {
        let policy = QueuePityPolicy::default();
        let mut q = PityFairQueue::new(policy.clone());
        q.enqueue(task(
            "bg",
            "beta",
            QueuePriorityTier::ActiveBackground,
            Some("m"),
            0,
        ));

        let before = q.peek_scores(policy.grace_window_ms - 1, Some("m"))[0].clone();
        assert_eq!(before.pity_bonus, 0.0);
        assert!(!before.ceiling_override);

        let mid = q.peek_scores(policy.grace_window_ms + 3_000, Some("m"))[0].clone();
        assert!(mid.pity_bonus > 0.0);
        assert!(!mid.ceiling_override);

        let late = q.peek_scores(policy.starvation_ceiling_ms, Some("m"))[0].clone();
        assert!(late.pity_bonus > mid.pity_bonus);
        assert!(late.ceiling_override);
    }
}
