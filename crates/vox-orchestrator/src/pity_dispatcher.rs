//! Unified multi-source Pity-Timer + VRAM model-affinity scheduler dispatcher
//! (`SCHED-01`, `SCHED-04`, `SCHED-05`, `SCHED-06`).
//!
//! All compute target routing stays policy-driven and never hardcodes vendor
//! URLs or provider SDK clients; actual CloudBurst execution routes exclusively
//! through `vox_actor_runtime::llm` / Clavis.

use serde::{Deserialize, Serialize};
use vox_orchestrator_queue::pity_queue::{
    PityFairQueue, PityQueueSnapshot as RawQueueSnapshot, QueuePityPolicy, QueuePriorityTier,
    QueueTask,
};
use vox_orchestrator_types::pity_types::{
    DispatchTargetKind, PitySchedulePolicy, PityScoreBreakdown,
};
use vox_orchestrator_types::project_capsule::{AgentSourceKind, ProjectPriorityTier};

/// Privacy/cost posture derived from Clutch or repository policy.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TaskPrivacyPolicy {
    /// Must never leave local hardware or LAN mesh peers.
    LocalOnly,
    /// Zero-cost local/LAN preferred; cloud burst disallowed for paid endpoints.
    FreeOnly,
    /// May burst to Clutch-governed cloud endpoints when local + LAN are saturated.
    Balanced,
    /// Uncapped cloud burst eligible for urgent or ceiling-expired work.
    Genius,
}

/// Live residency and saturation snapshot for a compute node.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct NodeResidencySnapshot {
    pub node_id: String,
    pub is_local: bool,
    pub resident_model: Option<String>,
    /// Normalized utilization ratio in `[0.0, 1.0]`.
    pub utilization: f64,
    pub available: bool,
}

/// Request submitted from any of the 5 unified agent sources.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DispatchSubmitRequest {
    pub task_id: String,
    pub project_id: String,
    pub agent_source: AgentSourceKind,
    pub tier: ProjectPriorityTier,
    pub requested_model: Option<String>,
    pub privacy: TaskPrivacyPolicy,
    pub enqueued_at_ms: u64,
}

/// Resolved scheduling decision returned by [`PityDispatcher::dispatch_next`].
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PityDispatchDecision {
    pub task_id: String,
    pub project_id: String,
    pub agent_source: AgentSourceKind,
    pub breakdown: PityScoreBreakdown,
    pub target: DispatchTargetKind,
    pub node_id: Option<String>,
}

fn to_queue_tier(tier: ProjectPriorityTier) -> QueuePriorityTier {
    match tier {
        ProjectPriorityTier::ForegroundInteractive => QueuePriorityTier::ForegroundInteractive,
        ProjectPriorityTier::ActiveBackground => QueuePriorityTier::ActiveBackground,
        ProjectPriorityTier::ScheduledBatch => QueuePriorityTier::ScheduledBatch,
    }
}

fn from_queue_tier(tier: QueuePriorityTier) -> ProjectPriorityTier {
    match tier {
        QueuePriorityTier::ForegroundInteractive => ProjectPriorityTier::ForegroundInteractive,
        QueuePriorityTier::ActiveBackground => ProjectPriorityTier::ActiveBackground,
        QueuePriorityTier::ScheduledBatch => ProjectPriorityTier::ScheduledBatch,
    }
}

fn source_label(src: AgentSourceKind) -> &'static str {
    match src {
        AgentSourceKind::UiTab => "ui_tab",
        AgentSourceKind::Cli => "cli",
        AgentSourceKind::Mcp => "mcp",
        AgentSourceKind::Cron => "cron",
        AgentSourceKind::SubAgent => "sub_agent",
    }
}

fn parse_source(s: &str) -> AgentSourceKind {
    match s {
        "cli" => AgentSourceKind::Cli,
        "mcp" => AgentSourceKind::Mcp,
        "cron" => AgentSourceKind::Cron,
        "sub_agent" => AgentSourceKind::SubAgent,
        _ => AgentSourceKind::UiTab,
    }
}

/// Inspectable queued task entry for [`PityQueueSnapshot`].
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PityQueueItemDto {
    pub task_id: String,
    pub agent_source: String,
    pub breakdown: PityScoreBreakdown,
}

/// Live read-only snapshot of the pity dispatcher queue and policy.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PityQueueSnapshot {
    pub policy: PitySchedulePolicy,
    pub pending_count: usize,
    pub items: Vec<PityQueueItemDto>,
    pub foreground_share_pct: f32,
    pub active_local_model: Option<String>,
}

fn to_schedule_policy(policy: &QueuePityPolicy) -> PitySchedulePolicy {
    PitySchedulePolicy {
        grace_window_ms: policy.grace_window_ms,
        aging_alpha: policy.aging_alpha,
        aging_gamma: policy.aging_gamma,
        starvation_ceiling_ms: policy.starvation_ceiling_ms,
        foreground_monopoly_cap: policy.foreground_monopoly_cap,
        model_affinity_bonus: policy.model_affinity_bonus,
        vram_swap_penalty: policy.vram_swap_penalty,
    }
}

fn to_breakdown(snap: RawQueueSnapshot, target: DispatchTargetKind) -> PityScoreBreakdown {
    PityScoreBreakdown {
        task_id: snap.task_id,
        project_id: snap.project_id,
        tier: from_queue_tier(snap.tier),
        base_weight: snap.base_weight,
        wait_ms: snap.wait_ms,
        grace_remaining_ms: snap.grace_remaining_ms,
        pity_bonus: snap.pity_bonus,
        ceiling_remaining_ms: snap.ceiling_remaining_ms,
        ceiling_override: snap.ceiling_override,
        affinity_bonus: snap.affinity_bonus,
        swap_penalty: snap.swap_penalty,
        total_score: snap.total_score,
        queue_position: snap.queue_position,
        dispatch_target: target,
    }
}

/// Multi-source orchestrator dispatcher combining [`PityFairQueue`], GPU model
/// affinity scoring, and Clutch privacy-safe target selection.
pub struct PityDispatcher {
    policy: QueuePityPolicy,
    queue: PityFairQueue,
    /// Metadata keyed by `(project_id, task_id, enqueued_at_ms)` using a VecDeque
    /// per `(task_id)`? Better: monotonic sequence prevents duplicate `task_id`
    /// privacy overwrites (`CR-04`).
    next_seq: u64,
    task_privacy: std::collections::HashMap<
        String,
        std::collections::VecDeque<(u64, TaskPrivacyPolicy, Option<String>, AgentSourceKind)>,
    >,
    recent_tiers: std::collections::VecDeque<ProjectPriorityTier>,
    active_local_model: Option<String>,
    saturation_threshold: f64,
}

impl PityDispatcher {
    /// Construct a new dispatcher governed by `policy`.
    #[must_use]
    pub fn new(policy: QueuePityPolicy) -> Self {
        Self {
            queue: PityFairQueue::new(policy.clone()),
            policy,
            next_seq: 0,
            task_privacy: std::collections::HashMap::new(),
            recent_tiers: std::collections::VecDeque::new(),
            active_local_model: None,
            saturation_threshold: 0.90,
        }
    }

    /// Submit a task from any agent source (`UiTab`, `Cli`, `Mcp`, `Cron`, `SubAgent`).
    pub fn enqueue(&mut self, req: DispatchSubmitRequest) {
        let seq = self.next_seq;
        self.next_seq = self.next_seq.wrapping_add(1);
        self.task_privacy
            .entry(req.task_id.clone())
            .or_default()
            .push_back((
                seq,
                req.privacy,
                req.requested_model.clone(),
                req.agent_source,
            ));
        self.queue.enqueue(QueueTask {
            task_id: req.task_id,
            project_id: req.project_id,
            agent_source: source_label(req.agent_source).to_owned(),
            tier: to_queue_tier(req.tier),
            requested_model: req.requested_model,
            enqueued_at_ms: req.enqueued_at_ms,
        });
    }

    /// Number of waiting tasks across all sources.
    #[must_use]
    pub fn pending_len(&self) -> usize {
        self.queue.len()
    }

    /// Read-only snapshot of live queue status with monotonic wait aging at `now_ms`.
    /// Does not mutate or pop any queued entries.
    #[must_use]
    pub fn snapshot_queue_status(&self, now_ms: u64) -> PityQueueSnapshot {
        let scores = self
            .queue
            .peek_scores(now_ms, self.active_local_model.as_deref());
        let items = scores
            .into_iter()
            .map(|snap| {
                let (privacy, req_model, agent_source) = self
                    .task_privacy
                    .get(&snap.task_id)
                    .and_then(|q| q.front())
                    .map(|(_, p, m, s)| (*p, m.as_deref(), *s))
                    .unwrap_or((TaskPrivacyPolicy::LocalOnly, None, AgentSourceKind::UiTab));
                let (target, _) =
                    self.choose_target(req_model, privacy, snap.ceiling_override, &[]);
                let breakdown = to_breakdown(snap, target);
                PityQueueItemDto {
                    task_id: breakdown.task_id.clone(),
                    agent_source: source_label(agent_source).to_owned(),
                    breakdown,
                }
            })
            .collect();
        let foreground_share_pct = if self.recent_tiers.is_empty() {
            0.0
        } else {
            let fg_count = self
                .recent_tiers
                .iter()
                .filter(|t| **t == ProjectPriorityTier::ForegroundInteractive)
                .count();
            (fg_count as f32 / self.recent_tiers.len() as f32) * 100.0
        };
        PityQueueSnapshot {
            policy: to_schedule_policy(&self.policy),
            pending_count: self.queue.len(),
            items,
            foreground_share_pct,
            active_local_model: self.active_local_model.clone(),
        }
    }

    /// Inspect ranked score breakdowns without dequeueing.
    #[must_use]
    pub fn peek_queue(
        &self,
        now_ms: u64,
        nodes: &[NodeResidencySnapshot],
    ) -> Vec<PityScoreBreakdown> {
        let local_resident = nodes
            .iter()
            .find(|n| n.is_local && n.available)
            .and_then(|n| n.resident_model.as_deref());
        self.queue
            .peek_scores(now_ms, local_resident)
            .into_iter()
            .map(|snap| {
                let (privacy, req_model) = self
                    .task_privacy
                    .get(&snap.task_id)
                    .and_then(|q| q.front())
                    .map(|(_, p, m, _)| (*p, m.as_deref()))
                    .unwrap_or((TaskPrivacyPolicy::LocalOnly, None));
                let (target, _) =
                    self.choose_target(req_model, privacy, snap.ceiling_override, nodes);
                to_breakdown(snap, target)
            })
            .collect()
    }

    /// Choose the best compute target honoring warm VRAM affinity and Clutch privacy policy.
    fn choose_target(
        &self,
        requested_model: Option<&str>,
        privacy: TaskPrivacyPolicy,
        ceiling_override: bool,
        nodes: &[NodeResidencySnapshot],
    ) -> (DispatchTargetKind, Option<String>) {
        // 1. Prefer an available unsaturated node that already holds `requested_model` warm.
        if let Some(req_model) = requested_model {
            if let Some(warm) = nodes
                .iter()
                .filter(|n| {
                    n.available
                        && n.utilization.is_finite()
                        && n.utilization < self.saturation_threshold
                        && n.resident_model.as_deref() == Some(req_model)
                })
                .min_by(|a, b| {
                    a.utilization
                        .partial_cmp(&b.utilization)
                        .unwrap_or(std::cmp::Ordering::Equal)
                })
            {
                let target = if warm.is_local {
                    DispatchTargetKind::LocalGpu
                } else {
                    DispatchTargetKind::LanMeshPeer
                };
                return (target, Some(warm.node_id.clone()));
            }
        }

        // 2. Otherwise pick least-loaded unsaturated local or LAN node.
        if let Some(best) = nodes
            .iter()
            .filter(|n| {
                n.available
                    && n.utilization.is_finite()
                    && n.utilization < self.saturation_threshold
            })
            .min_by(|a, b| {
                a.utilization
                    .partial_cmp(&b.utilization)
                    .unwrap_or(std::cmp::Ordering::Equal)
            })
        {
            let target = if best.is_local {
                DispatchTargetKind::LocalGpu
            } else {
                DispatchTargetKind::LanMeshPeer
            };
            return (target, Some(best.node_id.clone()));
        }

        // 3. Saturated local + LAN: obey Clutch privacy boundary strictly.
        //    Never burst to cloud if any available node has non-finite (unknown) utilization.
        let has_unknown_util = nodes
            .iter()
            .any(|n| n.available && !n.utilization.is_finite());
        let cloud_allowed = !has_unknown_util
            && matches!(
                privacy,
                TaskPrivacyPolicy::Balanced | TaskPrivacyPolicy::Genius
            );
        if cloud_allowed && (ceiling_override || privacy == TaskPrivacyPolicy::Genius) {
            return (DispatchTargetKind::CloudBurst, None);
        }

        // 4. Privacy forbids cloud burst (or task is not ceiling-expired under Balanced):
        //    keep on least-loaded available local/LAN node.
        let fallback = nodes.iter().filter(|n| n.available).min_by(|a, b| {
            let au = if a.utilization.is_finite() {
                a.utilization
            } else {
                1.0
            };
            let bu = if b.utilization.is_finite() {
                b.utilization
            } else {
                1.0
            };
            au.partial_cmp(&bu).unwrap_or(std::cmp::Ordering::Equal)
        });
        match fallback {
            Some(node) if node.is_local => {
                (DispatchTargetKind::LocalGpu, Some(node.node_id.clone()))
            }
            Some(node) => (DispatchTargetKind::LanMeshPeer, Some(node.node_id.clone())),
            None => (DispatchTargetKind::LocalGpu, None),
        }
    }

    /// Pop and route the next task from the unified queue.
    pub fn dispatch_next(
        &mut self,
        now_ms: u64,
        nodes: &[NodeResidencySnapshot],
    ) -> Option<PityDispatchDecision> {
        let local_resident = nodes
            .iter()
            .find(|n| n.is_local && n.available)
            .and_then(|n| n.resident_model.as_deref());
        self.active_local_model = local_resident.map(str::to_owned);
        let (task, snap) = self.queue.pop_next(now_ms, local_resident)?;
        let window = self.policy.monopoly_window_len.max(1);
        if self.recent_tiers.len() == window {
            self.recent_tiers.pop_front();
        }
        self.recent_tiers.push_back(from_queue_tier(task.tier));
        let privacy = self
            .task_privacy
            .get_mut(&task.task_id)
            .and_then(|q| q.pop_front())
            .map(|(_, p, _, _)| p)
            .unwrap_or(TaskPrivacyPolicy::LocalOnly);
        if self
            .task_privacy
            .get(&task.task_id)
            .is_some_and(std::collections::VecDeque::is_empty)
        {
            self.task_privacy.remove(&task.task_id);
        }
        let (target, node_id) = self.choose_target(
            task.requested_model.as_deref(),
            privacy,
            snap.ceiling_override,
            nodes,
        );
        let breakdown = to_breakdown(snap, target);
        Some(PityDispatchDecision {
            task_id: task.task_id,
            project_id: task.project_id,
            agent_source: parse_source(&task.agent_source),
            breakdown,
            target,
            node_id,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn node(
        id: &str,
        is_local: bool,
        model: Option<&str>,
        utilization: f64,
    ) -> NodeResidencySnapshot {
        NodeResidencySnapshot {
            node_id: id.into(),
            is_local,
            resident_model: model.map(str::to_owned),
            utilization,
            available: true,
        }
    }

    fn req(
        id: &str,
        src: AgentSourceKind,
        tier: ProjectPriorityTier,
        model: Option<&str>,
        privacy: TaskPrivacyPolicy,
        enqueued_at_ms: u64,
    ) -> DispatchSubmitRequest {
        DispatchSubmitRequest {
            task_id: id.into(),
            project_id: "proj-a".into(),
            agent_source: src,
            tier,
            requested_model: model.map(str::to_owned),
            privacy,
            enqueued_at_ms,
        }
    }

    #[test]
    fn all_five_agent_sources_share_one_queue() {
        let mut d = PityDispatcher::new(QueuePityPolicy::default());
        let sources = [
            AgentSourceKind::UiTab,
            AgentSourceKind::Cli,
            AgentSourceKind::Mcp,
            AgentSourceKind::Cron,
            AgentSourceKind::SubAgent,
        ];
        for (i, src) in sources.iter().enumerate() {
            d.enqueue(req(
                &format!("t-{i}"),
                *src,
                ProjectPriorityTier::ActiveBackground,
                None,
                TaskPrivacyPolicy::Balanced,
                i as u64 * 10,
            ));
        }
        assert_eq!(d.pending_len(), 5);
        let nodes = vec![node("local-0", true, None, 0.2)];
        let mut seen = Vec::new();
        while let Some(dec) = d.dispatch_next(500, &nodes) {
            seen.push(dec.agent_source);
        }
        assert_eq!(seen.len(), 5);
        for src in sources {
            assert!(seen.contains(&src), "missing source {src:?}");
        }
    }

    #[test]
    fn ceiling_override_respects_local_only_privacy() {
        let mut d = PityDispatcher::new(QueuePityPolicy {
            starvation_ceiling_ms: 5_000,
            ..QueuePityPolicy::default()
        });
        d.enqueue(req(
            "priv-bg",
            AgentSourceKind::Cron,
            ProjectPriorityTier::ScheduledBatch,
            None,
            TaskPrivacyPolicy::LocalOnly,
            0,
        ));
        let saturated = vec![
            node("local-0", true, None, 0.99),
            node("lan-1", false, None, 0.98),
        ];
        let dec = d.dispatch_next(6_000, &saturated).unwrap();
        assert!(dec.breakdown.ceiling_override);
        assert_ne!(dec.target, DispatchTargetKind::CloudBurst);
        assert_eq!(dec.target, DispatchTargetKind::LanMeshPeer);
    }

    #[test]
    fn balanced_burst_dispatches_to_cloud_when_local_and_lan_saturated() {
        let mut d = PityDispatcher::new(QueuePityPolicy {
            starvation_ceiling_ms: 5_000,
            ..QueuePityPolicy::default()
        });
        d.enqueue(req(
            "bal-bg",
            AgentSourceKind::Mcp,
            ProjectPriorityTier::ActiveBackground,
            None,
            TaskPrivacyPolicy::Balanced,
            0,
        ));
        let saturated = vec![
            node("local-0", true, None, 0.97),
            node("lan-1", false, None, 0.95),
        ];
        let dec = d.dispatch_next(6_000, &saturated).unwrap();
        assert!(dec.breakdown.ceiling_override);
        assert_eq!(dec.target, DispatchTargetKind::CloudBurst);
        assert!(dec.node_id.is_none());
    }

    #[test]
    fn affinity_prefers_warm_lan_peer_over_cold_local_gpu() {
        let mut d = PityDispatcher::new(QueuePityPolicy::default());
        d.enqueue(req(
            "req-b",
            AgentSourceKind::UiTab,
            ProjectPriorityTier::ForegroundInteractive,
            Some("model-b"),
            TaskPrivacyPolicy::LocalOnly,
            0,
        ));
        let nodes = vec![
            node("local-0", true, Some("model-a"), 0.1),
            node("lan-1", false, Some("model-b"), 0.4),
        ];
        let dec = d.dispatch_next(100, &nodes).unwrap();
        assert_eq!(dec.target, DispatchTargetKind::LanMeshPeer);
        assert_eq!(dec.node_id.as_deref(), Some("lan-1"));
    }

    #[test]
    fn snapshot_queue_status_ages_monotonically_without_popping() {
        let mut d = PityDispatcher::new(QueuePityPolicy::default());
        d.enqueue(req(
            "aging-bg",
            AgentSourceKind::Mcp,
            ProjectPriorityTier::ActiveBackground,
            Some("qwen3-coder"),
            TaskPrivacyPolicy::LocalOnly,
            0,
        ));

        let snap_t0 = d.snapshot_queue_status(0);
        assert_eq!(d.pending_len(), 1);
        assert_eq!(snap_t0.pending_count, 1);
        assert_eq!(snap_t0.items.len(), 1);
        assert_eq!(snap_t0.items[0].task_id, "aging-bg");
        assert_eq!(snap_t0.items[0].agent_source, "mcp");
        assert_eq!(snap_t0.items[0].breakdown.wait_ms, 0);
        assert_eq!(snap_t0.items[0].breakdown.pity_bonus, 0.0);
        assert_eq!(
            snap_t0.items[0].breakdown.ceiling_remaining_ms,
            snap_t0.policy.starvation_ceiling_ms
        );
        assert_eq!(snap_t0.items[0].breakdown.queue_position, 1);
        assert_eq!(
            snap_t0.items[0].breakdown.dispatch_target,
            DispatchTargetKind::LocalGpu
        );

        let snap_t15 = d.snapshot_queue_status(15_000);
        assert_eq!(d.pending_len(), 1, "snapshot must not pop queued tasks");
        assert_eq!(snap_t15.pending_count, 1);
        assert_eq!(snap_t15.items.len(), 1);
        assert_eq!(snap_t15.items[0].breakdown.wait_ms, 15_000);
        assert!(
            snap_t15.items[0].breakdown.pity_bonus > snap_t0.items[0].breakdown.pity_bonus,
            "pity_bonus must advance monotonically"
        );
        assert!(snap_t15.items[0].breakdown.total_score > snap_t0.items[0].breakdown.total_score);
        assert_eq!(snap_t15.items[0].breakdown.ceiling_remaining_ms, 0);
        assert!(snap_t15.items[0].breakdown.ceiling_override);
        assert_eq!(snap_t15.items[0].breakdown.queue_position, 1);
    }
}
