use std::collections::{HashMap, VecDeque};
use std::sync::{
    Arc, RwLock,
    atomic::{AtomicBool, AtomicU64, AtomicUsize},
};

use crate::affinity::FileAffinityMap;
use crate::bulletin::BulletinBoard;
use crate::config::OrchestratorConfig;
use crate::groups::AffinityGroupRegistry;
use crate::locks::FileLockManager;
use crate::scope::ScopeGuard;
use crate::types::{AgentIdGenerator, TaskIdGenerator};

/// Build the live [`IsolationPlan`](crate::isolation::IsolationPlan) from config:
/// `default` from `isolation_strategy_default` and per-agent overrides mapped from
/// raw `u64` keys to [`AgentId`](crate::types::AgentId).
fn isolation_plan_from_config(config: &OrchestratorConfig) -> crate::isolation::IsolationPlan {
    let mut plan = crate::isolation::IsolationPlan {
        default: config.isolation_strategy_default,
        ..Default::default()
    };
    for (&id, &strategy) in &config.isolation_per_agent {
        plan.per_agent.insert(crate::types::AgentId(id), strategy);
    }
    plan
}

impl crate::orchestrator::Orchestrator {
    pub fn new(config: OrchestratorConfig) -> Self {
        // Tier-1 router: idempotent; lexical encoder unless an operator embedder installed one first.
        // `VOX_TIER1_EMBED_URL` selects the embedding encoder; `VOX_TIER2_EDGE_URL` latches the edge server.
        crate::models::tier1_calibrated_router::install_default_tier1_router(
            crate::models::tier1_calibrated_router::embed_fn_from_env(),
        );
        crate::models::tier1_calibrated_router::install_tier2_edge_from_env();
        let bulletin = BulletinBoard::new(config.bulletin_capacity);
        let skill_registry = vox_skills::new_registry_arc();
        let event_bus = crate::events::EventBus::new(1024);
        let inner_hopper = Arc::new(crate::hopper::store::InMemoryHopper::new(Arc::new(
            event_bus.clone(),
        )));
        let hopper = Arc::new(crate::hopper::store::SwappableHopper::new(inner_hopper));
        let agents = Arc::new(RwLock::new(HashMap::<
            crate::types::AgentId,
            std::sync::Arc<std::sync::RwLock<crate::queue::AgentQueue>>,
        >::new()));

        // Constructed here (rather than only in the `Self { .. }` literal below) so the
        // hopper dispatcher's `enqueue_closure` can populate it directly — previously
        // hopper-dispatched tasks were enqueued onto an agent's queue but never recorded
        // in `task_assignments`, so `complete_task`/`fail_task` (which look tasks up by
        // this map) couldn't find them (T1.1 hopper wiring; caught by a RED test).
        let task_assignments = Arc::new(RwLock::new(HashMap::<
            crate::types::TaskId,
            crate::types::AgentId,
        >::new()));

        // Constructed here (rather than only in the `Self { .. }` literal below) so the
        // hopper dispatcher — spawned before `Self` exists — can share the same resource
        // lock manager the rest of the orchestrator uses (Phase 5 D-08 / D-13).
        let resource_locks = crate::locks::ResourceLockManager::new();
        let resource_gate = crate::orchestrator::safety::ResourceGate::new(
            resource_locks.clone(),
            bulletin.clone(),
            event_bus.clone(),
            config.task_timeout_ms,
        );

        let enqueue_agents = Arc::clone(&agents);
        let enqueue_assignments = Arc::clone(&task_assignments);
        let enqueue_closure =
            move |task: crate::types::AgentTask| -> Option<crate::types::AgentId> {
                let agents_lock = enqueue_agents.read().unwrap();
                if let Some((&agent_id, queue_arc)) = agents_lock
                    .iter()
                    .min_by_key(|(_, q)| q.read().unwrap().len())
                {
                    let task_id = task.id;
                    let mut queue = queue_arc.write().unwrap();
                    queue.enqueue(task);
                    drop(queue);
                    enqueue_assignments
                        .write()
                        .unwrap()
                        .insert(task_id, agent_id);
                    Some(agent_id)
                } else {
                    tracing::warn!("No active agents available to enqueue task: {:?}", task.id);
                    None
                }
            };

        let reprio_agents = Arc::clone(&agents);
        let reprio_closure =
            move |task_id: crate::types::TaskId, priority: crate::types::TaskPriority| {
                let agents_lock = reprio_agents.read().unwrap();
                let mut found = false;
                for queue_arc in agents_lock.values() {
                    let mut queue = queue_arc.write().unwrap();
                    if queue.reorder(task_id, priority) {
                        found = true;
                        break;
                    }
                }
                if !found {
                    tracing::debug!(
                        "Task {:?} not found in any queue for reprioritization",
                        task_id
                    );
                }
            };

        let cancel_agents = Arc::clone(&agents);
        let cancel_resource_gate = resource_gate.clone();
        let cancel_closure = move |task_id: crate::types::TaskId| {
            let agents_lock = cancel_agents.read().unwrap();
            let mut found = false;
            for (&agent_id, queue_arc) in agents_lock.iter() {
                let mut queue = queue_arc.write().unwrap();
                if let Some(task) = queue.cancel(task_id) {
                    found = true;
                    drop(queue);
                    if let Some(ref resource) = task.resource_id {
                        cancel_resource_gate.release(
                            agent_id,
                            resource,
                            task.session_id.as_deref(),
                            Some(task.id),
                        );
                    }
                    break;
                }
            }
            if !found {
                tracing::debug!("Task {:?} not found in any queue for cancellation", task_id);
            }
        };

        // Constructed here (rather than only in the `Self { .. }` literal below) so the
        // hopper dispatcher — spawned before `Self` exists — can share the same durable
        // op-log the rest of the orchestrator uses (T1.1 hopper wiring).
        let oplog = Arc::new(RwLock::new(crate::oplog::OpLog::default()));

        if tokio::runtime::Handle::try_current().is_ok() {
            let dispatcher_rx = event_bus.subscribe();
            let dispatcher_hopper =
                Arc::clone(&hopper) as Arc<dyn crate::hopper::store::HopperIntake>;
            let dispatcher_oplog = Arc::clone(&oplog);
            tokio::spawn(crate::orchestrator::dispatch::run_dispatcher_with_oplog(
                dispatcher_rx,
                dispatcher_hopper,
                enqueue_closure,
                None,
                Some(dispatcher_oplog),
                Some(resource_gate.clone()),
            ));

            let cascade_rx = event_bus.subscribe();
            tokio::spawn(crate::orchestrator::dispatch::run_cascade(
                cascade_rx,
                reprio_closure,
                cancel_closure,
                None,
            ));
        }

        Self {
            config: Arc::new(RwLock::new(config.clone())),
            affinity_map: FileAffinityMap::new(),
            lock_manager: FileLockManager::new(),
            context_store: Arc::new(RwLock::new(crate::context::ContextStore::new())),
            budget_manager: Arc::new(RwLock::new({
                let bm = crate::budget::BudgetManager::new(None);
                bm.init_holistic_budgets(
                    config.attention_budget_ms,
                    config.financial_cost_budget_micros,
                    config.execution_time_budget_multiplier,
                );
                bm
            })),
            models: Arc::new(RwLock::new(
                if config.bulletin_capacity == 16
                    && config.lock_timeout_ms == 1000
                    && !config.toestub_gate
                {
                    crate::models::ModelRegistry::from_cache()
                } else {
                    crate::models::ModelRegistry::new()
                },
            )),
            bulletin,
            agents,
            groups: Arc::new(RwLock::new(AffinityGroupRegistry::defaults())),
            task_id_gen: TaskIdGenerator::new(),
            agent_id_gen: AgentIdGenerator::new(),
            task_assignments,
            qa_router: Arc::new(RwLock::new(crate::qa::QARouter::new())),
            monitor: Arc::new(RwLock::new(crate::monitor::AiMonitor::new(
                config.continuation_cooldown_ms,
                config.max_auto_continuations,
                config.stale_threshold_ms,
                skill_registry.clone(),
            ))),
            event_bus,
            hopper,
            message_bus: crate::a2a::MessageBus::new(100),
            dynamic_agents: Arc::new(RwLock::new(std::collections::HashSet::new())),
            agent_delegations: Arc::new(RwLock::new(HashMap::new())),
            dynamic_spawn_context: Arc::new(RwLock::new(HashMap::new())),
            #[cfg(feature = "runtime")]
            agent_handles: Arc::new(RwLock::new(HashMap::new())),
            heartbeat_monitor: Arc::new(RwLock::new(crate::heartbeat::HeartbeatMonitor::new(
                config.stale_threshold_ms,
            ))),
            #[cfg(feature = "system-metrics")]
            sys: Arc::new(RwLock::new(sysinfo::System::new_all())),
            load_history: Arc::new(RwLock::new(VecDeque::with_capacity(
                config.scaling_lookback_ticks,
            ))),
            scope_guard: Arc::new(RwLock::new(ScopeGuard::new(config.scope_enforcement))),
            isolation_policy: Arc::new(RwLock::new(isolation_plan_from_config(&config))),
            task_traces: Arc::new(RwLock::new(HashMap::new())),
            snapshot_store: Arc::new(RwLock::new(crate::snapshot::SnapshotStore::default())),
            oplog,
            conflict_manager: Arc::new(RwLock::new(crate::conflicts::ConflictManager::new())),
            workspace_manager: Arc::new(RwLock::new(crate::workspace::WorkspaceManager::new())),
            db: Arc::new(RwLock::new(None)),
            last_rebalance_at: Arc::new(RwLock::new(None)),
            last_activity_ms: AtomicU64::new(crate::types::now_unix_ms()),
            tavily_credits_used: Arc::new(AtomicUsize::new(0)),
            remote_populi_routing_hints: Arc::new(RwLock::new(Vec::new())),
            stop_flag: Arc::new(AtomicBool::new(false)),
            tool_ledger: Arc::new(RwLock::new(
                crate::tool_receipt::ToolReceiptLedger::from_config(&config),
            )),
            resource_locks,
            privacy_router: Arc::new(RwLock::new(crate::privacy_router::PrivacyRouter::new(
                crate::privacy_router::PrivacyRoutingPolicy::default(),
            ))),
            judge_model: Arc::new(RwLock::new(crate::judge_model::JudgeModel::new(
                crate::judge_model::JudgePolicy::Never,
            ))),
            agentos_policy_ledger: crate::agentos::policy_runtime::AgentosPolicyLedger::shared(),
            skill_registry,
            tenant_budget_gate: Arc::new(RwLock::new(
                crate::budget_gate::OrchestratorBudgetGate::new(
                    config.budget_gate_config.clone().unwrap_or_default(),
                ),
            )),
            feedback: crate::feedback::FeedbackStore::new(),
            oversight_registry: Arc::new(RwLock::new(
                crate::oversight::OversightSessionRegistry::default(),
            )),
            attention_inbox: Arc::new(RwLock::new(crate::oversight::AttentionInbox::default())),
            interrupt_flags: Arc::new(RwLock::new(HashMap::new())),
            pity_dispatcher: Arc::new(parking_lot::RwLock::new(
                crate::pity_dispatcher::PityDispatcher::new(
                    vox_orchestrator_queue::pity_queue::QueuePityPolicy::default(),
                ),
            )),
        }
    }

    /// Read-only snapshot of the pity-timer scheduler queue at `now_ms`.
    ///
    /// If the explicit [`crate::pity_dispatcher::PityDispatcher`] queue is empty,
    /// inspects live queued [`crate::types::AgentTask`]s across `self.agents` under
    /// read locks only (zero side effects) and projects them through the active
    /// [`vox_orchestrator_types::pity_types::PitySchedulePolicy`].
    #[must_use]
    pub fn pity_scheduler_snapshot(
        &self,
        now_ms: u64,
    ) -> crate::pity_dispatcher::PityQueueSnapshot {
        let snap = self.pity_dispatcher.read().snapshot_queue_status(now_ms);
        if snap.pending_count > 0 {
            return snap;
        }

        let policy = vox_orchestrator_queue::pity_queue::QueuePityPolicy {
            grace_window_ms: snap.policy.grace_window_ms,
            aging_alpha: snap.policy.aging_alpha,
            aging_gamma: snap.policy.aging_gamma,
            starvation_ceiling_ms: snap.policy.starvation_ceiling_ms,
            foreground_monopoly_cap: snap.policy.foreground_monopoly_cap,
            model_affinity_bonus: snap.policy.model_affinity_bonus,
            vram_swap_penalty: snap.policy.vram_swap_penalty,
            ..vox_orchestrator_queue::pity_queue::QueuePityPolicy::default()
        };
        let mut projected = crate::pity_dispatcher::PityDispatcher::new(policy);

        if let Ok(agents) = self.agents.read() {
            for queue_arc in agents.values() {
                if let Ok(queue) = queue_arc.read() {
                    for task in &queue.tasks {
                        let tier = match task.priority {
                            crate::types::TaskPriority::Urgent => {
                                vox_orchestrator_types::project_capsule::ProjectPriorityTier::ForegroundInteractive
                            }
                            crate::types::TaskPriority::Normal => {
                                vox_orchestrator_types::project_capsule::ProjectPriorityTier::ActiveBackground
                            }
                            crate::types::TaskPriority::Background => {
                                vox_orchestrator_types::project_capsule::ProjectPriorityTier::ScheduledBatch
                            }
                        };
                        let agent_source = if task.chat_session_id.is_some() {
                            vox_orchestrator_types::project_capsule::AgentSourceKind::UiTab
                        } else {
                            vox_orchestrator_types::project_capsule::AgentSourceKind::SubAgent
                        };
                        projected.enqueue(crate::pity_dispatcher::DispatchSubmitRequest {
                            task_id: task.id.to_string(),
                            project_id: task
                                .session_id
                                .clone()
                                .unwrap_or_else(|| queue.name.clone()),
                            agent_source,
                            tier,
                            requested_model: task
                                .model_override
                                .clone()
                                .or_else(|| task.model_preference.clone()),
                            privacy: crate::pity_dispatcher::TaskPrivacyPolicy::LocalOnly,
                            enqueued_at_ms: task.created_at_ms,
                        });
                    }
                }
            }
        }

        if projected.pending_len() == 0 {
            return snap;
        }
        let mut projected_snap = projected.snapshot_queue_status(now_ms);
        projected_snap.foreground_share_pct = snap.foreground_share_pct;
        projected_snap.active_local_model = snap.active_local_model;
        projected_snap
    }

    pub fn with_groups(config: OrchestratorConfig, groups: AffinityGroupRegistry) -> Self {
        let mut inst = Self::new(config);
        inst.groups = Arc::new(RwLock::new(groups));
        inst
    }

    /// Best-effort: spawn the in-process jj VCS actor for `root` and inject its
    /// handle into the `WorkspaceManager`. Off by default unless the orchestrator
    /// is built with the `jj` feature.
    ///
    /// `JjActor::spawn` blocks while opening the repo, so the open runs on a
    /// blocking thread. If `root` is not a jj repo (or the open fails), this
    /// logs and leaves `vcs = None` — the orchestrator still functions.
    #[cfg(feature = "jj")]
    pub fn enable_jj_vcs(self: &Arc<Self>, root: std::path::PathBuf) {
        let this = self.clone();
        tokio::task::spawn_blocking(move || match vox_vcs::spawn_jj_actor(root.clone()) {
            Ok(handle) => {
                if let Ok(mut wm) = this.workspace_manager.write() {
                    wm.set_vcs(handle);
                    tracing::info!(root = %root.display(), "jj VCS actor enabled");
                }
            }
            Err(e) => {
                tracing::debug!(root = %root.display(), error = %e, "jj VCS unavailable; continuing without it");
            }
        });
    }

    /// Spawns background tasks (observer loop, telemetry, catalog refresh) into the current Tokio runtime.
    pub fn spawn_background_tasks(self: Arc<Self>) {
        // Best-effort: bring up the in-process jj VCS actor for the repo root
        // discovered from CWD. No-op without the `jj` feature or outside a repo.
        #[cfg(feature = "jj")]
        {
            let cwd = std::env::current_dir().unwrap_or_else(|_| std::path::PathBuf::from("."));
            let root = vox_repository::find_project_manifest_root(&cwd).unwrap_or(cwd);
            self.enable_jj_vcs(root);
        }

        // Observer loop
        let orch = self.clone();
        tokio::spawn(async move {
            crate::orchestrator::observer_loop::run_observer_loop(orch).await;
        });

        // Catalog refresh loop — fetches OpenRouter + LiteLLM every 6 h (±20 min jitter).
        let orch2 = self.clone();
        tokio::spawn(async move {
            crate::orchestrator::catalog_refresh::run_catalog_refresh_loop(orch2).await;
        });
    }

    /// Hot-reloads configuration from Vox.toml (discovers from CWD or repo root)
    pub fn reload_config(&self) {
        let cwd = std::env::current_dir().unwrap_or_else(|_| std::path::PathBuf::from("."));
        let mut candidates = Vec::new();
        if let Some(root) = vox_repository::find_project_manifest_root(&cwd) {
            candidates.push(root.join("Vox.toml"));
        }
        candidates.push(std::path::PathBuf::from("Vox.toml"));

        for toml_path in candidates {
            if toml_path.is_file() {
                if let Ok(mut new_cfg) = OrchestratorConfig::load_from_toml(&toml_path) {
                    new_cfg.merge_env_overrides();
                    if let Ok(mut guard) = self.config.write() {
                        *guard = new_cfg;
                    }
                    self.event_bus
                        .emit(crate::events::AgentEventKind::AttentionConfigReloaded);
                    tracing::info!(path = %toml_path.display(), "hot-reloaded orchestrator config from Vox.toml");
                    return;
                }
            }
        }
        tracing::warn!(
            "hot-reload failed: could not load Vox.toml from current dir or repository root"
        );
    }
}

/// Returns true if autonomous research during chat turns is enabled.
/// Controlled via Clavis `SecretId::VoxChatResearchEnabled`. Defaults to true.
pub fn is_chat_research_enabled() -> bool {
    vox_secrets::resolve_secret(vox_secrets::SecretId::VoxChatResearchEnabled)
        .expose()
        .map(|v| v.trim() != "false" && v.trim() != "0")
        .unwrap_or(true)
}

mod accessors;
pub mod checkpoint;
mod init;
mod lineage;
mod rehydrate;
mod telemetry;
mod temporal;
mod usage;

#[cfg(test)]
mod isolation_policy_tests {
    use crate::orchestrator::Orchestrator;

    #[test]
    fn isolation_policy_seeds_from_config_default() {
        let cfg = crate::config::OrchestratorConfig {
            isolation_strategy_default: crate::isolation::IsolationStrategy::SplitChanges,
            ..Default::default()
        };
        let orch = Orchestrator::new(cfg);
        let handle = orch.isolation_policy_handle();
        let plan = crate::sync_lock::rw_read(&handle);
        assert_eq!(
            plan.default,
            crate::isolation::IsolationStrategy::SplitChanges
        );
    }

    #[test]
    fn isolation_policy_seeds_per_agent_overrides_from_config() {
        let mut cfg = crate::config::OrchestratorConfig::default();
        cfg.isolation_per_agent
            .insert(5, crate::isolation::IsolationStrategy::SeparateBranches);
        let orch = Orchestrator::new(cfg);
        let handle = orch.isolation_policy_handle();
        let plan = crate::sync_lock::rw_read(&handle);
        assert_eq!(
            plan.strategy_for(crate::types::AgentId(5)),
            crate::isolation::IsolationStrategy::SeparateBranches
        );
    }

    #[test]
    fn chat_research_enabled_defaults_to_true() {
        assert!(crate::is_chat_research_enabled());
    }

    #[test]
    fn orchestrator_pity_scheduler_snapshot_reflects_enqueued_task_aging() {
        let orch = Orchestrator::new(crate::config::OrchestratorConfig::default());

        // 1. Live queued AgentTask projection when explicit pity_dispatcher is empty.
        let agent_id = crate::types::AgentId(1);
        let mut q = crate::queue::AgentQueue::new(agent_id, "worker-a");
        let mut task = crate::types::AgentTask::new(
            crate::types::TaskId(42),
            "background indexing",
            crate::types::TaskPriority::Background,
            vec![],
        );
        task.created_at_ms = 1_000;
        q.enqueue(task);
        orch.agents
            .write()
            .unwrap()
            .insert(agent_id, std::sync::Arc::new(std::sync::RwLock::new(q)));

        let live_t0 = orch.pity_scheduler_snapshot(1_000);
        assert_eq!(live_t0.pending_count, 1);
        assert_eq!(live_t0.items.len(), 1);
        assert_eq!(live_t0.items[0].breakdown.wait_ms, 0);
        assert_eq!(live_t0.items[0].breakdown.pity_bonus, 0.0);

        let live_t15 = orch.pity_scheduler_snapshot(16_000);
        assert_eq!(live_t15.pending_count, 1);
        assert_eq!(live_t15.items[0].breakdown.wait_ms, 15_000);
        assert!(live_t15.items[0].breakdown.pity_bonus > 0.0);
        assert!(live_t15.items[0].breakdown.ceiling_override);
        // Zero side effects: task remains queued on the agent.
        assert_eq!(
            orch.agents.read().unwrap()[&agent_id].read().unwrap().len(),
            1
        );

        // 2. Explicit pity_dispatcher entries take precedence and age monotonically without popping.
        orch.pity_dispatcher
            .write()
            .enqueue(crate::pity_dispatcher::DispatchSubmitRequest {
                task_id: "pity-explicit-1".into(),
                project_id: "proj-x".into(),
                agent_source: vox_orchestrator_types::project_capsule::AgentSourceKind::Mcp,
                tier:
                    vox_orchestrator_types::project_capsule::ProjectPriorityTier::ActiveBackground,
                requested_model: Some("qwen3-coder".into()),
                privacy: crate::pity_dispatcher::TaskPrivacyPolicy::LocalOnly,
                enqueued_at_ms: 0,
            });

        let disp_t0 = orch.pity_scheduler_snapshot(0);
        let disp_t15 = orch.pity_scheduler_snapshot(15_000);
        assert_eq!(disp_t0.pending_count, 1);
        assert_eq!(disp_t0.items[0].task_id, "pity-explicit-1");
        assert_eq!(disp_t0.items[0].breakdown.wait_ms, 0);
        assert_eq!(disp_t15.items[0].breakdown.wait_ms, 15_000);
        assert!(disp_t15.items[0].breakdown.pity_bonus > disp_t0.items[0].breakdown.pity_bonus);
        assert_eq!(orch.pity_dispatcher.read().pending_len(), 1);
    }
}
