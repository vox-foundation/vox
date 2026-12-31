use parking_lot::Mutex as PrMutex;
use parking_lot::RwLock as PrRwLock;
use std::collections::HashMap;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use tokio::sync::Mutex as TokMutex;
use tokio::sync::RwLock as TokRwLock;
use vox_actor_runtime::supervisor::spawn_supervised_infallible;
use vox_orchestrator::orch_daemon::OrchDaemonClient;
use vox_orchestrator::{
    BudgetManager, Observer, Orchestrator, OrchestratorConfig, RemotePopuliSnapshot, SessionConfig,
    SessionManager, models::prompt_profiles::ModelPromptRegistry,
};
use vox_skills::{SkillRegistry, install_builtins, new_registry_arc};

/// Opt-in webhook -> hopper intake poller (Phase 3 D-10/D-13) and signed webhook / scheduled tasks (`T3-WEBHOOK-IMPORT-01..02`).
pub mod webhook_intake;

/// Host-side registration of the nvml-probe plugin as the orchestrator's GPU probe.
pub mod vram_probe;

mod boot_gate;
pub use boot_gate::subsystem_not_booted_json;

#[derive(Debug, Clone)]
pub struct CachedCatalog {
    pub resolved: vox_repository::ResolvedRepoCatalog,
    pub manifest_mtime: std::time::SystemTime,
}

/// Cache key for the parsed graphify graph. `corpus_id` is part of the key for
/// correctness, not speed: `resolve_search_corpus` can pick a different corpus
/// on different calls, so a key of mtime + len alone could serve corpus A's
/// cached graph in answer to a request for corpus B.
#[derive(Debug, Clone)]
pub struct GraphCacheKey {
    pub corpus_id: String,
    pub mtime: std::time::SystemTime,
    pub len: u64,
}

impl GraphCacheKey {
    pub fn matches(&self, corpus_id: &str, mtime: std::time::SystemTime, len: u64) -> bool {
        self.corpus_id == corpus_id && self.mtime == mtime && self.len == len
    }
}

/// Parsed graphify graph, cached to avoid a ~10 s / ~500 MB re-parse per call.
/// Holds both representations: `value` serves `lexical_search_graph`, `reader`
/// serves BFS/path traversal. Both are kept because caching only the `Value`
/// would force a `from_ref` rebuild — seconds of HashMap construction — on
/// every BFS/path call.
#[derive(Clone)]
pub struct CachedGraph {
    pub key: GraphCacheKey,
    pub value: Arc<serde_json::Value>,
    pub reader: Arc<vox_graph_reader::GraphifyReader>,
}

#[derive(Clone)]
pub struct ServerState {
    pub orchestrator: Arc<Orchestrator>,
    pub orchestrator_config: OrchestratorConfig,
    pub db: Option<Arc<vox_db::VoxDb>>,
    pub repository: vox_repository::RepositoryContext,
    pub workspace_root: Option<std::path::PathBuf>,
    pub skill_registry: Arc<SkillRegistry>,

    /// Plugin install root (`$VOX_PLUGINS_DIR` or platform-local default).
    /// Kept so the GUI plugin tools can install into / remove from it and
    /// then re-run discover to refresh both registries.
    pub plugins_dir: Arc<std::path::PathBuf>,

    /// Live plugin-host [`vox_plugin_host::registry::Registry`] from `discover(plugins_dir)`. Wrapped in an
    /// async `RwLock` so `vox_plugin_install` / `vox_plugin_remove` can swap in a
    /// freshly-discovered registry after mutating the install dir.
    pub plugin_registry: Arc<TokRwLock<vox_plugin_host::registry::Registry>>,

    /// Map of `session_key` -> `cost_ms` representing how much "questioning attention" budget
    /// has been consumed by an agent's clarify/doubt loop.
    pub questioning_attention_spent_ms: Arc<PrRwLock<HashMap<String, u64>>>,

    /// Cache for repo catalog.
    pub catalog_cache: Arc<TokRwLock<Option<CachedCatalog>>>,

    /// Cache for the parsed graphify graph. See [`CachedGraph`].
    pub graph_cache: Arc<TokRwLock<Option<CachedGraph>>>,

    /// Atomic sticky bit: set to true if `vox-orchestrator-d` was reachable at boot and shared our `repository_id`.
    pub orch_daemon_repo_id_aligned: Arc<AtomicBool>,

    /// Join handles for background pollers.
    pub clarification_db_inbox_poll_join: Arc<PrRwLock<Option<tokio::task::JoinHandle<()>>>>,
    pub populi_poll_join: Arc<PrRwLock<Option<tokio::task::JoinHandle<()>>>>,
    pub populi_remote_result_poll_join: Arc<PrRwLock<Option<tokio::task::JoinHandle<()>>>>,
    pub populi_remote_worker_poll_join: Arc<PrRwLock<Option<tokio::task::JoinHandle<()>>>>,

    /// Latest snapshot of remote mesh status.
    pub populi_remote_snapshot: Arc<PrRwLock<RemotePopuliSnapshot>>,

    // -- Fields from lifecycle.rs --
    pub sqlite_capabilities: Option<vox_db::capabilities::SqliteProbeSnapshot>,
    pub session_manager: Arc<TokMutex<SessionManager>>,
    pub transient_events: Arc<TokMutex<Vec<vox_orchestrator::events::AgentEvent>>>,
    pub research_events: tokio::sync::broadcast::Sender<vox_research_events::ResearchEvent>,
    pub mcp_chat_model_override: Arc<PrRwLock<Option<String>>>,
    pub budget_manager: Arc<BudgetManager>,
    pub http_client: reqwest::Client,
    pub mention_path_cache: Arc<
        PrMutex<
            Option<(
                std::path::PathBuf,
                Arc<HashMap<String, Vec<std::path::PathBuf>>>,
            )>,
        >,
    >,
    pub observer: Arc<Observer>,
    /// B3 HITL: approvals awaiting a human decision (shared by the dangerous-tool
    /// gate in `dispatch.rs` and the `vox_pending_approvals` / `vox_resolve_approval`
    /// tools — all reach it via `&ServerState`).
    pub pending_approvals: Arc<crate::pending_approvals::PendingApprovals>,

    /// Soft HITL: feedback requests (clarifications, doubts).
    pub feedback: vox_orchestrator::feedback::FeedbackStore,

    /// Federated workspace `@tool` surface (Option A).
    pub workspace_mcp: Arc<parking_lot::RwLock<crate::workspace_mcp::WorkspaceMcpSurface>>,

    /// BM25 skill search index (rebuilt on install/hydrate).
    pub skill_search_index: Arc<parking_lot::RwLock<crate::skill_search_index::SkillSearchIndex>>,

    /// Active skill for per-skill MCP tool allowlist (`vox_skill_use` / chat composer).
    pub active_skill_id: Arc<parking_lot::RwLock<Option<String>>>,

    /// Learned per-model prompt profiles (Track F).  Hydrated from DB at startup;
    /// updated in-process as variants are promoted through the confidence state machine.
    pub model_prompt_registry: Arc<ModelPromptRegistry>,

    /// Capability profile this host serves (`dev` unless `--profile` / `VOX_PROFILE`).
    pub active_profile: Arc<crate::profiles::ActiveProfile>,

    /// Subsystems actually up. "Everything booted" until plan 03's conditioned boot.
    pub boot_report: Arc<PrRwLock<crate::profiles::BootReport>>,
    /// Live stateful PTY terminal bridge injected by `vox-orchestrator-d` (propagates across clones).
    pub terminal_bridge:
        Arc<PrRwLock<Option<Arc<dyn vox_orchestrator::terminal_bridge::TerminalBridge>>>>,
    /// Sticky `chat_thread_id -> terminal session_id` binding table shared across turns.
    pub chat_terminal_sessions: Arc<PrRwLock<HashMap<String, String>>>,
    /// Cached standalone ephemeral terminal bridge when no daemon PTY host is reachable.
    ephemeral_terminal_bridge:
        Arc<PrRwLock<Option<Arc<dyn vox_orchestrator::terminal_bridge::TerminalBridge>>>>,

    /// T3 Wave 4 live battery and cost ledger (dual-unit BU + USD accounting).
    pub battery_ledger: Arc<PrMutex<vox_orchestrator::budget::tracker::BatteryAndCostLedger>>,
    /// T3 Wave 4 deterministic/cryptographic ID allocator for chat turns and messages.
    pub id_allocator: vox_orchestrator::id_allocator::SystemRandomIdAllocator,
    /// T3 Wave 4 per-thread run queue with steer promotion.
    pub thread_run_queue: Arc<PrMutex<vox_orchestrator::thread_run_queue::ThreadRunQueue>>,
    /// Promoted mid-turn steer interventions keyed by `session_id`, drained by `agent_loop.rs`.
    pub steered_prompts: Arc<PrMutex<HashMap<String, Vec<String>>>>,
    /// Resumable turn stream buffers keyed by `session_id` -> `(accumulated_text, completed)`.
    pub resumable_streams: Arc<PrMutex<HashMap<String, (String, bool)>>>,
    /// T3 Wave 5 (`T3-STREAM-QUEUE-01`) sequenced resumable turn stream registry (`after_seq` replay + cancellation).
    pub resumable_stream_registry:
        Arc<PrMutex<vox_orchestrator::models::spec::ResumableTurnStreamRegistry>>,
    /// T3 Wave 5 (`T3-PROMPT-LOOP-04`) lazy 3-tool MCP discovery registry (`list_mcp_servers`, `list_mcp_tools`, `resolve_call_mcp`).
    pub lazy_mcp_registry: Arc<PrMutex<crate::external_mcp::LazyMcpGroupRegistry>>,
    /// T3 Wave 5 (`T3-WORKTREE-CKPT-01`) stateful webhook deduplication and rate gate across poll ticks.
    pub webhook_gate: Arc<PrMutex<crate::server_state::webhook_intake::WebhookDedupeAndRateGate>>,
    /// T3 Wave 5 (`T3-WORKTREE-CKPT-02`) monotonic per-session sparse checkpoint turn counters (`turn/1`, `turn/2`, ...).
    pub checkpoint_turn_counters: Arc<PrMutex<HashMap<String, u32>>>,
    /// T3 Wave 5 (`T3-WORKTREE-CKPT-03`) persistent multi-variant Muse worktree pools keyed by `session_id`.
    pub muse_pools: Arc<
        PrMutex<HashMap<String, vox_orchestrator::agentos::muse_pool::MultiVariantWorktreePool>>,
    >,
    /// T3 Wave 5 (`T3-TOOLS-HARDENING-04`) persistent PR review guide service across MCP calls.
    pub pr_review_guide_service:
        Arc<PrMutex<vox_orchestrator::agentos::pr_reactors::PullRequestReviewGuideService>>,
    /// T3 Wave 4 stateful guest share link + moderation service.
    pub guest_share_service: Arc<PrMutex<vox_orchestrator::guest_share::GuestShareService>>,
    /// Milestone v4.9 (`URBS-QUARANTINE-01..02`) district path prefixes locked read-only by developer Clausura Ferrea.
    pub quarantined_paths: Arc<PrRwLock<std::collections::BTreeSet<String>>>,
    /// Lifecycle hook registry (`HookEvent::BeforeCompaction`, `HookEvent::AfterCompaction`, ...).
    pub hook_registry: Arc<vox_skills::HookRegistry>,
    /// Supervised local MENS / Ollama inference runtime (`vox_local_model_*` + daemon RPCs).
    pub local_supervisor: Arc<crate::local_supervisor::LocalModelSupervisor>,
}

/// Core context accessors for MCP tool handlers.
pub trait McpToolContext: Send + Sync {
    fn orchestrator(&self) -> &Arc<Orchestrator>;
    fn db(&self) -> Option<&Arc<vox_db::VoxDb>>;
    fn repository(&self) -> &vox_repository::RepositoryContext;
    fn workspace_root(&self) -> Option<&std::path::Path>;
    fn config(&self) -> &OrchestratorConfig;
    fn active_profile(&self) -> &crate::profiles::ActiveProfile;
}

impl McpToolContext for ServerState {
    fn orchestrator(&self) -> &Arc<Orchestrator> {
        &self.orchestrator
    }

    fn db(&self) -> Option<&Arc<vox_db::VoxDb>> {
        self.db.as_ref()
    }

    fn repository(&self) -> &vox_repository::RepositoryContext {
        &self.repository
    }

    fn workspace_root(&self) -> Option<&std::path::Path> {
        self.workspace_root.as_deref()
    }

    fn config(&self) -> &OrchestratorConfig {
        &self.orchestrator_config
    }

    fn active_profile(&self) -> &crate::profiles::ActiveProfile {
        &self.active_profile
    }
}

impl ServerState {
    pub fn feedback(&self) -> vox_orchestrator::feedback::FeedbackStore {
        self.feedback.clone()
    }

    /// Live attention configuration read from the orchestrator's `config_handle()`
    /// rather than the stale boot-time `orchestrator_config` snapshot.
    pub fn live_attention_config(&self) -> (bool, f64, u64) {
        let cfg = self.orchestrator.config_handle();
        let g = vox_orchestrator::sync_lock::rw_read(&*cfg);
        (
            g.attention_enabled,
            g.attention_alert_threshold,
            g.attention_interrupt_cost_ms,
        )
    }

    /// Check whether `raw_path` falls under any quarantined district prefix (`URBS-QUARANTINE-02`).
    pub fn is_path_quarantined(&self, raw_path: &str) -> Option<String> {
        let root = self
            .workspace_root
            .as_deref()
            .unwrap_or(&self.repository.root);
        self.is_path_quarantined_in_repo(root, self.repository.repository_id.as_str(), raw_path)
    }

    /// Check whether `raw_path` falls under any quarantined district prefix for `(repo_root, repository_id)` (`URBS-QUARANTINE-02`).
    ///
    /// Supports both repo-scoped entries (`<repository_id>:<prefix>`) and legacy bare entries (`<prefix>`).
    pub fn is_path_quarantined_in_repo(
        &self,
        repo_root: &std::path::Path,
        repository_id: &str,
        raw_path: &str,
    ) -> Option<String> {
        let mut normalized = raw_path.trim().replace('\\', "/");
        let root_str = repo_root.to_string_lossy().replace('\\', "/");
        let root_trimmed = root_str.trim_end_matches('/');
        if !root_trimmed.is_empty()
            && let Some(stripped) = normalized.strip_prefix(root_trimmed)
        {
            normalized = stripped.trim_start_matches('/').to_string();
        }
        let normalized = normalized.trim_start_matches("./").trim_start_matches('/');
        if normalized.is_empty() {
            return None;
        }
        let scoped_repo = repository_id.trim();
        let guard = self.quarantined_paths.read();
        for entry in guard.iter() {
            let trimmed_entry = entry.trim();
            // Support `<repository_id>:<prefix>` without misparsing Windows drive letters (e.g. `C:/...`).
            let raw_prefix = match trimmed_entry.split_once(':') {
                Some((entry_repo, rest))
                    if !entry_repo.is_empty()
                        && !entry_repo.contains('/')
                        && !entry_repo.contains('\\')
                        && !(entry_repo.len() == 1
                            && entry_repo.as_bytes()[0].is_ascii_alphabetic()
                            && (rest.starts_with('/') || rest.starts_with('\\'))) =>
                {
                    if scoped_repo.is_empty() || entry_repo != scoped_repo {
                        continue;
                    }
                    rest
                }
                _ => trimmed_entry,
            };
            let clean_prefix = raw_prefix
                .trim()
                .replace('\\', "/")
                .trim_matches('/')
                .to_string();
            if clean_prefix.is_empty() {
                continue;
            }
            if normalized == clean_prefix
                || normalized.starts_with(&format!("{clean_prefix}/"))
                || normalized.contains(&format!("/{clean_prefix}/"))
            {
                return Some(clean_prefix);
            }
        }
        None
    }

    /// Install a live `TerminalBridge` (e.g. `LocalHostTerminalBridge` in `vox-orchestrator-d`),
    /// propagating immediately to all pre-existing [`ServerState`] clones.
    pub fn set_terminal_bridge(
        &self,
        bridge: Arc<dyn vox_orchestrator::terminal_bridge::TerminalBridge>,
    ) {
        *self.terminal_bridge.write() = Some(bridge);
    }

    /// Resolve the active `TerminalBridge`: in-process injected bridge first, running
    /// `vox-orchestrator-d` over loopback second, cached `EphemeralTerminalBridge` third.
    pub async fn resolve_terminal_bridge(
        &self,
    ) -> Arc<dyn vox_orchestrator::terminal_bridge::TerminalBridge> {
        if let Some(b) = self.terminal_bridge.read().clone() {
            return b;
        }
        if let Some(client) =
            vox_cli_core::daemon_ipc::orchestrator_daemon_ensure::ping_existing_daemon().await
        {
            return Arc::new(
                vox_orchestrator::terminal_bridge::OrchDaemonTerminalBridge::new(client),
            );
        }
        if let Some(cached) = self.ephemeral_terminal_bridge.read().clone() {
            return cached;
        }
        let mut guard = self.ephemeral_terminal_bridge.write();
        if let Some(cached) = guard.clone() {
            return cached;
        }
        let default_cwd = self
            .workspace_root
            .clone()
            .or_else(|| Some(self.repository.root.clone()));
        let created: Arc<dyn vox_orchestrator::terminal_bridge::TerminalBridge> =
            Arc::new(vox_orchestrator::terminal_bridge::EphemeralTerminalBridge::new(default_cwd));
        *guard = Some(Arc::clone(&created));
        created
    }

    /// Resolve or open a sticky terminal `session_id` bound to `chat_thread_id`.
    pub async fn bind_or_resolve_terminal_session(
        &self,
        chat_thread_id: Option<&str>,
        explicit_session_id: Option<&str>,
    ) -> anyhow::Result<(
        Arc<dyn vox_orchestrator::terminal_bridge::TerminalBridge>,
        String,
    )> {
        self.bind_or_resolve_terminal_session_scoped(
            None,
            chat_thread_id,
            explicit_session_id,
            None,
        )
        .await
    }

    /// Resolve or open a sticky terminal `session_id` scoped to `(project_id, chat_thread_id)`.
    ///
    /// Keys `chat_terminal_sessions` with collision-free length-prefixed keys
    /// `p{pid.len()}:{pid}:{tid}` (or `g:{tid}` when `project_id` is absent), validates that
    /// any explicit `session_id` is live (failing closed otherwise), and opens a fresh PTY
    /// at `target_cwd` (falling back to `workspace_root` / `repository.root`).
    pub async fn bind_or_resolve_terminal_session_scoped(
        &self,
        project_id: Option<&str>,
        chat_thread_id: Option<&str>,
        explicit_session_id: Option<&str>,
        target_cwd: Option<std::path::PathBuf>,
    ) -> anyhow::Result<(
        Arc<dyn vox_orchestrator::terminal_bridge::TerminalBridge>,
        String,
    )> {
        let bridge = self.resolve_terminal_bridge().await;
        let project_key = project_id.map(str::trim).filter(|p| !p.is_empty());
        let thread_key = chat_thread_id.map(str::trim).filter(|t| !t.is_empty());
        let binding_key = match (project_key, thread_key) {
            (Some(pid), Some(tid)) => Some(format!("p{}:{pid}:{tid}", pid.len())),
            (None, Some(tid)) => Some(format!("g:{tid}")),
            _ => None,
        };

        let live = bridge.list_sessions().await.unwrap_or_default();
        if let Some(explicit) = explicit_session_id.map(str::trim).filter(|s| !s.is_empty()) {
            if !live.iter().any(|s| s.session_id == explicit) {
                anyhow::bail!("terminal session `{explicit}` is not live or unknown");
            }
            if let Some(ref key) = binding_key {
                self.chat_terminal_sessions
                    .write()
                    .insert(key.clone(), explicit.to_string());
            }
            return Ok((bridge, explicit.to_string()));
        }

        if let Some(ref key) = binding_key
            && let Some(bound) = self.chat_terminal_sessions.read().get(key).cloned()
            && live.iter().any(|s| s.session_id == bound)
        {
            return Ok((bridge, bound));
        }

        let init_cwd = target_cwd
            .or_else(|| self.workspace_root.clone())
            .or_else(|| Some(self.repository.root.clone()));
        let sid = bridge.open_session(init_cwd).await?;
        if let Some(key) = binding_key {
            self.chat_terminal_sessions.write().insert(key, sid.clone());
        }
        Ok((bridge, sid))
    }

    /// Scope this state to `profile` (advertising and dispatch both honor it).
    pub fn with_profile(mut self, profile: crate::profiles::ActiveProfile) -> Self {
        self.active_profile = Arc::new(profile);
        self
    }

    /// The trusted caller role for this server (human vs agent), used to authorize
    /// privileged operations like the browser control lock. Derived from the
    /// launcher's environment (`VOX_MCP_CALLER_ROLE`), NOT from request bodies, so
    /// an agent cannot assert "human". See `caller_role::trusted_caller_role`.
    pub fn caller_role(&self) -> crate::caller_role::CallerRole {
        crate::caller_role::trusted_caller_role()
    }

    /// Rebuild the BM25 skill search index from the current registry manifests.
    pub fn rebuild_skill_search_index(&self) {
        let manifests = self.skill_registry.list(None);
        self.skill_search_index.write().rebuild(&manifests);
    }

    fn load_workspace_mcp(repo: &std::path::Path) -> crate::workspace_mcp::WorkspaceMcpSurface {
        let config = crate::workspace_mcp::load_scan_config(repo);
        match crate::workspace_mcp::WorkspaceMcpLoader::load_repo(repo, &config) {
            Ok(result) => {
                for err in &result.errors {
                    tracing::warn!(
                        path = %err.path.display(),
                        error = %err.message,
                        "workspace MCP scan skipped file"
                    );
                }
                if !result.surface.shadowed.is_empty() {
                    tracing::warn!(
                        shadowed = ?result.surface.shadowed,
                        "workspace MCP tools shadowed by static catalog"
                    );
                }
                result.surface
            }
            Err(e) => {
                tracing::warn!("workspace MCP load failed: {e}");
                crate::workspace_mcp::WorkspaceMcpSurface::default()
            }
        }
    }

    fn spawn_external_skill_hydration(
        registry: Arc<SkillRegistry>,
        hydrate_root: std::path::PathBuf,
        skill_search_index: Arc<parking_lot::RwLock<crate::skill_search_index::SkillSearchIndex>>,
    ) {
        spawn_supervised_infallible("hydrate_external_skills", async move {
            crate::skills_hydrate::hydrate_external_skills(&registry, &hydrate_root).await;
            skill_search_index.write().rebuild(&registry.list(None));
        });
    }

    /// Full-featured constructor for a native MCP server host.
    pub fn new_full(config: OrchestratorConfig) -> Self {
        let build = vox_orchestrator::bootstrap::build_repo_scoped_orchestrator(config, None);
        let repository = build.repository.clone();

        // Legacy migrations
        vox_repository::migrate_legacy_sessions_into_vox(
            &repository.root,
            &repository.repository_id,
        );
        vox_repository::migrate_legacy_memory_shard_into_vox_memory(
            &repository.root,
            &repository.repository_id,
        );

        let workspace_root = Some(repository.root.clone());

        // Session Manager
        let session_cfg = SessionConfig {
            repository_id: Some(repository.repository_id.clone()),
            sessions_dir: repository
                .root
                .join(vox_config::mcp_sessions_dir(&repository.repository_id)),
            ..SessionConfig::default()
        };
        let session_manager = match SessionManager::new(session_cfg) {
            Ok(sm) => sm,
            Err(e) => {
                tracing::warn!(
                    error = %e,
                    "session manager initialization failed; \
                     falling back to in-memory sessions (data will not persist across restarts)"
                );
                // SAFETY: `persist: false` skips `create_dir_all` — the only
                // fallible operation in `SessionManager::new`. This call is
                // therefore infallible and the `.expect` will never fire.
                let fallback_cfg = SessionConfig {
                    persist: false,
                    ..SessionConfig::default()
                };
                SessionManager::new(fallback_cfg)
                    .expect("in-memory SessionManager init is infallible")
            }
        };

        // Skill Registry
        let registry = new_registry_arc();
        let registry_for_builtins = registry.clone();
        spawn_supervised_infallible("install_builtins", async move {
            let _ = install_builtins(&registry_for_builtins).await;
        });

        // Bridge plugin-host discovered skills into the vox-skills registry.
        let install_dir = vox_plugin_host::resolve_plugins_root();
        // Discover the plugin-host registry once, synchronously, so we can KEEP it
        // on `ServerState` for the plugin MCP tools. The skills bridge then runs in
        // the background as before.
        let plugin_registry = vox_plugin_host::discover(&install_dir).unwrap_or_else(|e| {
            tracing::warn!("plugin-host discover failed at {install_dir:?}: {e}");
            vox_plugin_host::registry::Registry::new()
        });
        let plugins_dir = Arc::new(install_dir.clone());
        let plugin_registry = Arc::new(TokRwLock::new(plugin_registry));

        let registry_for_plugins = registry.clone();
        spawn_supervised_infallible("install_plugin_skills", async move {
            crate::plugin_skills_bridge::install_discovered_skills(
                &registry_for_plugins,
                &install_dir,
            )
            .await;
        });

        let registry_for_hydrate = registry.clone();
        let hydrate_root = workspace_root
            .clone()
            .unwrap_or_else(|| repository.root.clone());
        let index_for_hydrate = Arc::new(parking_lot::RwLock::new(
            crate::skill_search_index::SkillSearchIndex::from_manifests(&registry.list(None)),
        ));
        let index_for_hydrate_task = index_for_hydrate.clone();
        Self::spawn_external_skill_hydration(
            registry_for_hydrate,
            hydrate_root,
            index_for_hydrate_task,
        );

        let workspace_mcp = {
            let root = workspace_root
                .clone()
                .unwrap_or_else(|| repository.root.clone());
            Arc::new(parking_lot::RwLock::new(Self::load_workspace_mcp(&root)))
        };

        let skill_search_index = index_for_hydrate;

        let http_client = vox_http_client::client_builder()
            .timeout(vox_config::timeouts::D_120S)
            .build()
            .expect("reqwest client for vox-mcp");

        let orchestrator = Arc::new(build.orchestrator);
        let feedback = orchestrator.feedback.clone();
        let supervisor_root = workspace_root
            .as_deref()
            .unwrap_or(&repository.root)
            .to_path_buf();
        let local_supervisor = Arc::new(crate::local_supervisor::LocalModelSupervisor::new(
            supervisor_root,
            Arc::clone(&orchestrator),
        ));
        let state = Self {
            orchestrator,
            orchestrator_config: build.config,
            db: None,
            repository,
            workspace_root,
            plugins_dir,
            plugin_registry,
            questioning_attention_spent_ms: Arc::new(PrRwLock::new(HashMap::new())),
            catalog_cache: Arc::new(TokRwLock::new(None)),
            graph_cache: Arc::new(TokRwLock::new(None)),
            orch_daemon_repo_id_aligned: Arc::new(AtomicBool::new(false)),
            clarification_db_inbox_poll_join: Arc::new(PrRwLock::new(None)),
            populi_poll_join: Arc::new(PrRwLock::new(None)),
            populi_remote_result_poll_join: Arc::new(PrRwLock::new(None)),
            populi_remote_worker_poll_join: Arc::new(PrRwLock::new(None)),
            populi_remote_snapshot: Arc::new(PrRwLock::new(RemotePopuliSnapshot::default())),
            sqlite_capabilities: None,
            session_manager: Arc::new(TokMutex::new(session_manager)),
            skill_registry: registry,
            transient_events: Arc::new(TokMutex::new(Vec::new())),
            research_events: tokio::sync::broadcast::channel(256).0,
            mcp_chat_model_override: Arc::new(PrRwLock::new(None)),
            budget_manager: Arc::new(BudgetManager::new(None)),
            http_client,
            mention_path_cache: Arc::new(PrMutex::new(None)),
            observer: Arc::new(Observer::with_default_policy()),
            pending_approvals: Arc::new(crate::pending_approvals::PendingApprovals::default()),
            feedback,
            workspace_mcp,
            skill_search_index,
            active_skill_id: Arc::new(parking_lot::RwLock::new(None)),
            model_prompt_registry: Arc::new(ModelPromptRegistry::new()),
            active_profile: Arc::new(crate::profiles::ActiveProfile::dev()),
            boot_report: Arc::new(PrRwLock::new(crate::profiles::full_boot_report())),
            terminal_bridge: Arc::new(PrRwLock::new(None)),
            chat_terminal_sessions: Arc::new(PrRwLock::new(HashMap::new())),
            ephemeral_terminal_bridge: Arc::new(PrRwLock::new(None)),
            battery_ledger: Arc::new(PrMutex::new(
                vox_orchestrator::budget::tracker::BatteryAndCostLedger::default(),
            )),
            id_allocator: vox_orchestrator::id_allocator::SystemRandomIdAllocator,
            thread_run_queue: Arc::new(PrMutex::new(
                vox_orchestrator::thread_run_queue::ThreadRunQueue::default(),
            )),
            steered_prompts: Arc::new(PrMutex::new(HashMap::new())),
            resumable_streams: Arc::new(PrMutex::new(HashMap::new())),
            resumable_stream_registry: Arc::new(PrMutex::new(
                vox_orchestrator::models::spec::ResumableTurnStreamRegistry::default(),
            )),
            lazy_mcp_registry: Arc::new(PrMutex::new(
                crate::external_mcp::LazyMcpGroupRegistry::default(),
            )),
            webhook_gate: Arc::new(PrMutex::new(
                crate::server_state::webhook_intake::WebhookDedupeAndRateGate::default(),
            )),
            checkpoint_turn_counters: Arc::new(PrMutex::new(HashMap::new())),
            muse_pools: Arc::new(PrMutex::new(HashMap::new())),
            pr_review_guide_service: Arc::new(PrMutex::new(
                vox_orchestrator::agentos::pr_reactors::PullRequestReviewGuideService::default(),
            )),
            guest_share_service: Arc::new(PrMutex::new(
                vox_orchestrator::guest_share::GuestShareService::default(),
            )),
            quarantined_paths: Arc::new(PrRwLock::new(std::collections::BTreeSet::new())),
            hook_registry: Arc::new(vox_skills::HookRegistry::new()),
            local_supervisor,
        };

        // Spawn pollers
        state.spawn_populi_federation_poller();
        state.spawn_populi_remote_result_poller();
        state.spawn_populi_remote_worker_poller();

        state.spawn_scientia_research_mesh_background_jobs();
        // Phase 3 D-04: no [orchestrator.webhook] section => no-op.
        let _ = webhook_intake::spawn_webhook_intake_poller(
            state.orchestrator_config.webhook.as_ref(),
            state.orchestrator.hopper(),
        );
        vram_probe::register_nvml_vram_probe();

        state
    }

    /// Minimal constructor for vox-orchestrator-d daemon that already has an Orchestrator.
    pub fn new_for_daemon(
        orchestrator: Arc<Orchestrator>,
        orchestrator_config: OrchestratorConfig,
        repository: vox_repository::RepositoryContext,
        session_manager: Arc<TokMutex<SessionManager>>,
        skill_registry: Arc<SkillRegistry>,
    ) -> Self {
        Self::new_for_daemon_gated(
            orchestrator,
            orchestrator_config,
            repository,
            session_manager,
            skill_registry,
            true,
        )
    }

    /// [`Self::new_for_daemon`] with the Research-only scientia mesh jobs made optional (skipped when `Research` is outside the capability-profile closure).
    pub fn new_for_daemon_gated(
        orchestrator: Arc<Orchestrator>,
        orchestrator_config: OrchestratorConfig,
        repository: vox_repository::RepositoryContext,
        session_manager: Arc<TokMutex<SessionManager>>,
        skill_registry: Arc<SkillRegistry>,
        spawn_research_jobs: bool,
    ) -> Self {
        let workspace_root = Some(repository.root.clone());
        let workspace_mcp_root = workspace_root
            .clone()
            .unwrap_or_else(|| repository.root.clone());
        let skill_manifests = skill_registry.list(None);
        let http_client = vox_http_client::client_builder()
            .timeout(vox_config::timeouts::D_120S)
            .build()
            .expect("reqwest client for vox-mcp");

        let feedback = orchestrator.feedback.clone();
        let supervisor_root = workspace_root
            .as_deref()
            .unwrap_or(&repository.root)
            .to_path_buf();
        let local_supervisor = Arc::new(crate::local_supervisor::LocalModelSupervisor::new(
            supervisor_root,
            Arc::clone(&orchestrator),
        ));
        let state = Self {
            orchestrator,
            orchestrator_config,
            db: None,
            repository,
            workspace_root,
            plugins_dir: Arc::new(vox_plugin_host::resolve_plugins_root()),
            plugin_registry: Arc::new(TokRwLock::new(vox_plugin_host::registry::Registry::new())),
            questioning_attention_spent_ms: Arc::new(PrRwLock::new(HashMap::new())),
            catalog_cache: Arc::new(TokRwLock::new(None)),
            graph_cache: Arc::new(TokRwLock::new(None)),
            orch_daemon_repo_id_aligned: Arc::new(AtomicBool::new(false)),
            clarification_db_inbox_poll_join: Arc::new(PrRwLock::new(None)),
            populi_poll_join: Arc::new(PrRwLock::new(None)),
            populi_remote_result_poll_join: Arc::new(PrRwLock::new(None)),
            populi_remote_worker_poll_join: Arc::new(PrRwLock::new(None)),
            populi_remote_snapshot: Arc::new(PrRwLock::new(RemotePopuliSnapshot::default())),
            sqlite_capabilities: None,
            session_manager,
            skill_registry,
            transient_events: Arc::new(TokMutex::new(Vec::new())),
            research_events: tokio::sync::broadcast::channel(256).0,
            mcp_chat_model_override: Arc::new(PrRwLock::new(None)),
            budget_manager: Arc::new(BudgetManager::new(None)),
            http_client,
            mention_path_cache: Arc::new(PrMutex::new(None)),
            observer: Arc::new(Observer::with_default_policy()),
            pending_approvals: Arc::new(crate::pending_approvals::PendingApprovals::default()),
            feedback,
            workspace_mcp: {
                Arc::new(parking_lot::RwLock::new(Self::load_workspace_mcp(
                    &workspace_mcp_root,
                )))
            },
            skill_search_index: Arc::new(parking_lot::RwLock::new(
                crate::skill_search_index::SkillSearchIndex::from_manifests(&skill_manifests),
            )),
            active_skill_id: Arc::new(parking_lot::RwLock::new(None)),
            model_prompt_registry: Arc::new(ModelPromptRegistry::new()),
            active_profile: Arc::new(crate::profiles::ActiveProfile::dev()),
            boot_report: Arc::new(PrRwLock::new(crate::profiles::full_boot_report())),
            terminal_bridge: Arc::new(PrRwLock::new(None)),
            chat_terminal_sessions: Arc::new(PrRwLock::new(HashMap::new())),
            ephemeral_terminal_bridge: Arc::new(PrRwLock::new(None)),
            battery_ledger: Arc::new(PrMutex::new(
                vox_orchestrator::budget::tracker::BatteryAndCostLedger::default(),
            )),
            id_allocator: vox_orchestrator::id_allocator::SystemRandomIdAllocator,
            thread_run_queue: Arc::new(PrMutex::new(
                vox_orchestrator::thread_run_queue::ThreadRunQueue::default(),
            )),
            steered_prompts: Arc::new(PrMutex::new(HashMap::new())),
            resumable_streams: Arc::new(PrMutex::new(HashMap::new())),
            resumable_stream_registry: Arc::new(PrMutex::new(
                vox_orchestrator::models::spec::ResumableTurnStreamRegistry::default(),
            )),
            lazy_mcp_registry: Arc::new(PrMutex::new(
                crate::external_mcp::LazyMcpGroupRegistry::default(),
            )),
            webhook_gate: Arc::new(PrMutex::new(
                crate::server_state::webhook_intake::WebhookDedupeAndRateGate::default(),
            )),
            checkpoint_turn_counters: Arc::new(PrMutex::new(HashMap::new())),
            muse_pools: Arc::new(PrMutex::new(HashMap::new())),
            pr_review_guide_service: Arc::new(PrMutex::new(
                vox_orchestrator::agentos::pr_reactors::PullRequestReviewGuideService::default(),
            )),
            guest_share_service: Arc::new(PrMutex::new(
                vox_orchestrator::guest_share::GuestShareService::default(),
            )),
            quarantined_paths: Arc::new(PrRwLock::new(std::collections::BTreeSet::new())),
            hook_registry: Arc::new(vox_skills::HookRegistry::new()),
            local_supervisor,
        };
        Self::spawn_external_skill_hydration(
            state.skill_registry.clone(),
            workspace_mcp_root,
            state.skill_search_index.clone(),
        );
        if spawn_research_jobs {
            state.spawn_scientia_research_mesh_background_jobs();
        }
        // Phase 3 D-04: no [orchestrator.webhook] section => no-op.
        let _ = webhook_intake::spawn_webhook_intake_poller(
            state.orchestrator_config.webhook.as_ref(),
            state.orchestrator.hopper(),
        );
        vram_probe::register_nvml_vram_probe();
        state
    }

    /// SCIENTIA mesh tap + optional `vox-publisher` intake writes and promoted-ledger consumer.
    ///
    /// Does not require Codex; runs for MCP and daemon hosts as soon as [`ServerState`] exists.
    pub fn spawn_scientia_research_mesh_background_jobs(&self) {
        let opts = Some(vox_research_shim::research::ScientiaMeshSubscriberOptions {
            repo_root: self.repository.root.clone(),
            publisher_mesh_intake_enabled: self
                .orchestrator_config
                .research_mesh_intake_writer_active(),
        });
        vox_research_shim::research::spawn_scientia_mesh_research_event_subscriber(
            self.research_events.subscribe(),
            opts,
        );

        #[cfg(feature = "news-publish")]
        if self
            .orchestrator_config
            .scientia_research_mesh
            .intake_consumer_poll_enabled
        {
            let root = self.repository.root.clone();
            let ms = self
                .orchestrator_config
                .scientia_research_mesh
                .intake_consumer_poll_interval_ms
                .max(1_000);
            vox_publisher::research_mesh::spawn_research_mesh_intake_consumer(
                root,
                std::time::Duration::from_millis(ms),
            );
        }
    }

    fn mcp_env_truthy(id: vox_secrets::SecretId) -> bool {
        let resolved = vox_secrets::resolve_secret(id);
        resolved.expose().is_some_and(|v| {
            let t = v.trim();
            t == "1" || t.eq_ignore_ascii_case("true") || t.eq_ignore_ascii_case("yes")
        })
    }

    /// Read-RPC pilot gate: umbrella `VOX_MCP_ORCHESTRATOR_RPC_READS` OR the per-tool flag `id`.
    fn mcp_orch_daemon_reads_pilot_enabled(id: vox_secrets::SecretId) -> bool {
        Self::mcp_env_truthy(vox_secrets::SecretId::VoxMcpOrchestratorRpcReads)
            || Self::mcp_env_truthy(id)
    }

    /// TCP client for `VOX_ORCHESTRATOR_DAEMON_SOCKET`, only when the boot probe
    /// confirmed the daemon shares our `repository_id`.
    pub fn orch_daemon_tcp_client_when_repo_aligned(&self) -> Option<OrchDaemonClient> {
        if !self.orch_daemon_repo_id_aligned.load(Ordering::SeqCst) {
            return None;
        }
        let resolved =
            vox_secrets::resolve_secret(vox_secrets::SecretId::VoxOrchestratorDaemonSocket);
        let addr = resolved.expose()?;
        // Same normalization as the boot probe, so a `tcp://` prefix works here too.
        Some(OrchDaemonClient::new(
            vox_orchestrator::orch_daemon::normalize_tcp_bind_addr(addr),
        ))
    }

    /// `vox_orchestrator_status` pilot: attach the aligned daemon's `orch.status`.
    pub fn orch_daemon_client_for_status_tool_rpc(&self) -> Option<OrchDaemonClient> {
        if !Self::mcp_orch_daemon_reads_pilot_enabled(
            vox_secrets::SecretId::VoxMcpOrchestratorStatusToolRpc,
        ) {
            return None;
        }
        self.orch_daemon_tcp_client_when_repo_aligned()
    }

    pub fn mcp_agent_fleet_env_enabled() -> bool {
        Self::mcp_env_truthy(vox_secrets::SecretId::VoxMcpAgentFleet)
    }

    pub fn record_attention_event(&self, mut event: vox_orchestrator::AttentionEvent) {
        let disable_mirror_resolved =
            vox_secrets::resolve_secret(vox_secrets::SecretId::VoxQuestioningMirrorGlobalAttention);
        let disable_mirror = disable_mirror_resolved
            .expose()
            .is_some_and(|v| v == "0" || v.eq_ignore_ascii_case("false"));
        if disable_mirror {
            event.cost_ms = 0;
        }
        let bm = self.orchestrator.budget_manager_handle();
        vox_orchestrator::sync_lock::rw_write(&*bm).record_attention(&event);
        self.persist_attention_event_if_possible(event);
    }

    fn persist_attention_event_if_possible(&self, event: vox_orchestrator::AttentionEvent) {
        let Some(db) = self.db.as_ref().cloned() else {
            return;
        };
        spawn_supervised_infallible("attention_tracker_persist", async move {
            let tracker = vox_orchestrator::attention_tracker::AttentionTracker::new(&db);
            if let Err(e) = tracker.record_event(&event).await {
                tracing::debug!(error = %e, "attention tracker persistence failed");
            }
        });
    }

    pub fn record_clarification_interrupt(
        &self,
        session_key: &str,
        scaled_cost: u64,
        evt: vox_orchestrator::AttentionEvent,
    ) {
        {
            let mut spent = self.questioning_attention_spent_ms.write();
            let entry = spent.entry(session_key.to_string()).or_insert(0);
            *entry += scaled_cost;
        }
        self.record_attention_event(evt);
    }

    pub fn record_questioning_attention_spend(&self, session_key: &str, cost_ms: u64) {
        let mut spent = self.questioning_attention_spent_ms.write();
        let entry = spent.entry(session_key.to_string()).or_insert(0);
        *entry += cost_ms;
    }

    pub fn questioning_attention_bounds(&self, session_key: &str) -> (u64, u64) {
        let spent = *self
            .questioning_attention_spent_ms
            .read()
            .get(session_key)
            .unwrap_or(&0);
        let max_res =
            vox_secrets::resolve_secret(vox_secrets::SecretId::VoxQuestioningMaxAttentionMs);
        let max = max_res
            .expose()
            .and_then(|s| s.parse().ok())
            .unwrap_or(20_000);
        (spent, max)
    }

    pub async fn probe_external_orchestrator_daemon_if_configured(&self) {
        let raw_resolved =
            vox_secrets::resolve_secret(vox_secrets::SecretId::VoxOrchestratorDaemonSocket);
        let Some(raw) = raw_resolved.expose() else {
            return;
        };
        let addr = raw.trim();
        if addr.is_empty() || addr == "0" || addr.eq_ignore_ascii_case("off") {
            return;
        }
        if vox_orchestrator::orch_daemon::is_stdio_transport(addr) {
            return;
        }
        let strict_repo_resolved = vox_secrets::resolve_secret(
            vox_secrets::SecretId::VoxMcpOrchestratorDaemonRepositoryIdStrict,
        );
        let strict_repo = strict_repo_resolved
            .expose()
            .is_some_and(|v| v == "1" || v.eq_ignore_ascii_case("true"));

        let client = vox_orchestrator::orch_daemon::OrchDaemonClient::new(
            vox_orchestrator::orch_daemon::normalize_tcp_bind_addr(addr),
        );
        match client.ping().await {
            Ok(v) => {
                let local = self.repository.repository_id.as_str();
                let remote = v
                    .get("repository_id")
                    .and_then(|x| x.as_str())
                    .unwrap_or("");
                let aligned = !remote.is_empty() && remote == local;
                self.orch_daemon_repo_id_aligned
                    .store(aligned, Ordering::SeqCst);
                if !remote.is_empty() && remote != local {
                    if strict_repo {
                        tracing::error!(local_repository_id = %local, remote_repository_id = %remote, "Repository ID mismatch with daemon");
                    } else {
                        tracing::warn!(local_repository_id = %local, remote_repository_id = %remote, "Repository ID mismatch with daemon");
                    }
                }
            }
            Err(_) => {
                self.orch_daemon_repo_id_aligned
                    .store(false, Ordering::SeqCst);
            }
        }
    }

    pub async fn load_attention_preferences_from_db(&self) {
        if let Some(db) = &self.db {
            if let Ok(Some(val)) = db
                .get_user_preference("local_user", "attention_enabled")
                .await
            {
                if let Ok(b) = val.parse::<bool>() {
                    let cfg_handle = self.orchestrator.config_handle();
                    let mut cfg = vox_orchestrator::sync_lock::rw_write(&*cfg_handle);
                    cfg.attention_enabled = b;
                }
            }
            // ... (rest of budget/threshold loading)
        }
    }

    pub fn reset_all_questioning_attention(&self) {
        let mut spent = self.questioning_attention_spent_ms.write();
        spent.clear();
    }

    pub fn dogfood_trace_path_for(&self, name: &str) -> Option<std::path::PathBuf> {
        let resolved = vox_secrets::resolve_secret(vox_secrets::SecretId::VoxDogfoodTracePath);
        let base = resolved.expose()?;
        if base.is_empty() {
            return None;
        }
        Some(std::path::PathBuf::from(base).join(name))
    }

    pub fn spawn_populi_federation_poller(&self) {
        // Implementation logic for populi poller
    }
    pub fn spawn_populi_remote_result_poller(&self) {
        // Implementation logic for remote result poller
    }
    pub fn spawn_populi_remote_worker_poller(&self) {
        // Implementation logic for remote worker poller
    }

    /// Attach a workspace journey database to the state and all relevant subsystems.
    pub async fn with_db_initialized(mut self, db: Arc<vox_db::VoxDb>) -> Self {
        self.orchestrator.attach_db(db.clone()).await;
        let mut sm = self.session_manager.lock().await;
        sm.attach_db(db.clone());
        drop(sm);
        self.budget_manager.attach_db(db.clone()).await;
        // F3/C1: populate model-prompt registry from DB in the background.
        let reg = Arc::clone(&self.model_prompt_registry);
        let db_reg = db.clone();
        tokio::spawn(async move {
            if let Err(e) = reg.populate_from_db(&db_reg).await {
                tracing::warn!("model_prompt_registry populate_from_db failed: {e}");
            }
        });
        // RET-03: copy legacy VoxKB rows into the findings inbox (idempotent, never fatal).
        let (db_kb, root_kb) = (db.clone(), self.repository.root.clone());
        tokio::spawn(async move {
            match crate::kb_tools::findings::migrate_legacy_kb_entries(&db_kb, &root_kb).await {
                Ok(r) if r.kb_entries + r.knowledge_bases + r.kb_routing_rules > 0 => {
                    tracing::info!(?r, "legacy VoxKB rows counted and migrated to kb_findings");
                }
                Ok(_) => {}
                Err(e) => tracing::warn!("legacy VoxKB migration failed: {e}"),
            }
        });
        self.db = Some(db);
        self.load_attention_preferences_from_db().await;

        // T1.4: restore visibility for approvals/feedback that were open (no
        // matching *Resolved in the durable oplog) as of the last restart —
        // see `hitl_rehydrate` module docs for exactly what "restored" means.
        crate::hitl_rehydrate::rehydrate_open_hitl_from_oplog(&self).await;

        self
    }
}

impl ServerState {
    /// Create a minimally initialized `ServerState` for unit testing with full control over
    /// members.
    ///
    /// Not `#[cfg(test)]`-gated: `vox harness eval`'s `agent-loop-terminates` golden task
    /// (`chat_tools::chat::agent_loop::eval_gate_agent_loop_terminates_check`) is a real,
    /// non-test call site in `vox-cli` that needs exactly this hermetic, no-IO `ServerState`
    /// to drive `run_agent_turn` against a mock model server outside `cargo test`.
    pub fn hermetic_stub(
        orchestrator_config: OrchestratorConfig,
        repository: vox_repository::RepositoryContext,
        orchestrator: Arc<Orchestrator>,
        session_manager: Arc<TokMutex<SessionManager>>,
        skill_registry: Arc<SkillRegistry>,
    ) -> Self {
        let feedback = orchestrator.feedback.clone();
        let local_supervisor = Arc::new(crate::local_supervisor::LocalModelSupervisor::new(
            repository.root.clone(),
            Arc::clone(&orchestrator),
        ));
        Self {
            orchestrator,
            orchestrator_config,
            db: None,
            repository,
            workspace_root: None,
            skill_registry,
            plugins_dir: Arc::new(vox_plugin_host::resolve_plugins_root()),
            plugin_registry: Arc::new(TokRwLock::new(vox_plugin_host::registry::Registry::new())),
            questioning_attention_spent_ms: Arc::new(PrRwLock::new(HashMap::new())),
            catalog_cache: Arc::new(TokRwLock::new(None)),
            graph_cache: Arc::new(TokRwLock::new(None)),
            orch_daemon_repo_id_aligned: Arc::new(AtomicBool::new(false)),
            clarification_db_inbox_poll_join: Arc::new(PrRwLock::new(None)),
            populi_poll_join: Arc::new(PrRwLock::new(None)),
            populi_remote_result_poll_join: Arc::new(PrRwLock::new(None)),
            populi_remote_worker_poll_join: Arc::new(PrRwLock::new(None)),
            populi_remote_snapshot: Arc::new(PrRwLock::new(RemotePopuliSnapshot::default())),
            sqlite_capabilities: None,
            session_manager,
            transient_events: Arc::new(TokMutex::new(Vec::new())),
            research_events: tokio::sync::broadcast::channel(256).0,
            mcp_chat_model_override: Arc::new(PrRwLock::new(None)),
            budget_manager: Arc::new(BudgetManager::new(None)),
            http_client: vox_http_client::client(),
            mention_path_cache: Arc::new(PrMutex::new(None)),
            observer: Arc::new(Observer::with_default_policy()),
            pending_approvals: Arc::new(crate::pending_approvals::PendingApprovals::default()),
            feedback,
            workspace_mcp: Arc::new(parking_lot::RwLock::new(
                crate::workspace_mcp::WorkspaceMcpSurface::default(),
            )),
            skill_search_index: Arc::new(parking_lot::RwLock::new(
                crate::skill_search_index::SkillSearchIndex::default(),
            )),
            active_skill_id: Arc::new(parking_lot::RwLock::new(None)),
            model_prompt_registry: Arc::new(ModelPromptRegistry::new()),
            active_profile: Arc::new(crate::profiles::ActiveProfile::dev()),
            boot_report: Arc::new(PrRwLock::new(crate::profiles::full_boot_report())),
            terminal_bridge: Arc::new(PrRwLock::new(None)),
            chat_terminal_sessions: Arc::new(PrRwLock::new(HashMap::new())),
            ephemeral_terminal_bridge: Arc::new(PrRwLock::new(None)),
            battery_ledger: Arc::new(PrMutex::new(
                vox_orchestrator::budget::tracker::BatteryAndCostLedger::default(),
            )),
            id_allocator: vox_orchestrator::id_allocator::SystemRandomIdAllocator,
            thread_run_queue: Arc::new(PrMutex::new(
                vox_orchestrator::thread_run_queue::ThreadRunQueue::default(),
            )),
            steered_prompts: Arc::new(PrMutex::new(HashMap::new())),
            resumable_streams: Arc::new(PrMutex::new(HashMap::new())),
            resumable_stream_registry: Arc::new(PrMutex::new(
                vox_orchestrator::models::spec::ResumableTurnStreamRegistry::default(),
            )),
            lazy_mcp_registry: Arc::new(PrMutex::new(
                crate::external_mcp::LazyMcpGroupRegistry::default(),
            )),
            webhook_gate: Arc::new(PrMutex::new(
                crate::server_state::webhook_intake::WebhookDedupeAndRateGate::default(),
            )),
            checkpoint_turn_counters: Arc::new(PrMutex::new(HashMap::new())),
            muse_pools: Arc::new(PrMutex::new(HashMap::new())),
            pr_review_guide_service: Arc::new(PrMutex::new(
                vox_orchestrator::agentos::pr_reactors::PullRequestReviewGuideService::default(),
            )),
            guest_share_service: Arc::new(PrMutex::new(
                vox_orchestrator::guest_share::GuestShareService::default(),
            )),
            quarantined_paths: Arc::new(PrRwLock::new(std::collections::BTreeSet::new())),
            hook_registry: Arc::new(vox_skills::HookRegistry::new()),
            local_supervisor,
        }
    }

    /// Default test state using testing config and a full repo-scoped orchestrator build.
    pub async fn new_test() -> Self {
        Self::new_full(OrchestratorConfig::for_testing())
    }
}

/// Returns true when JSON looks like `ToolResult` with `success: false` (MCP `is_error` signal).
pub fn tool_json_envelope_is_error(json: &str) -> bool {
    let Ok(v) = serde_json::from_str::<serde_json::Value>(json) else {
        return false;
    };
    v.get("success").and_then(|s| s.as_bool()) == Some(false)
        || crate::profiles::is_profile_denial_json(&v)
}

#[cfg(test)]
mod tests {
    use super::*;
    use vox_orchestrator::feedback::FeedbackKind;
    use vox_orchestrator::types::TaskId;

    #[tokio::test]
    async fn with_profile_replaces_active_profile_and_keeps_boot_report() {
        let state = ServerState::new_test().await;
        let models = crate::profiles::ActiveProfile::resolve(&["models"]).expect("models");
        let scoped = state.with_profile(models.clone());
        assert_eq!(*scoped.active_profile, models);
        assert_eq!(
            *scoped.boot_report.read(),
            crate::profiles::full_boot_report()
        );
    }

    #[tokio::test]
    async fn feedback_shared() {
        let state = ServerState::new_test().await;
        let id = state.feedback().register(
            FeedbackKind::Clarification,
            "Shared test?".into(),
            vec![],
            vec![TaskId(9)],
            None,
            0.5,
            100,
            vox_orchestrator::feedback::Surface::NeedsYou,
            None,
            None,
            123,
            None,
        );
        let req = state.orchestrator.feedback().get(&id);
        assert!(req.is_some());
        assert_eq!(req.unwrap().prompt, "Shared test?");
    }

    const STATUS_PILOT_ENVS: [&str; 3] = [
        "VOX_MCP_ORCHESTRATOR_RPC_READS",
        "VOX_MCP_ORCHESTRATOR_STATUS_TOOL_RPC",
        "VOX_ORCHESTRATOR_DAEMON_SOCKET",
    ];

    /// Set exactly `vars` (others in [`STATUS_PILOT_ENVS`] cleared).
    #[allow(unsafe_code)] // Rust 2024 set_var/remove_var; callers are #[serial].
    fn set_status_pilot_env(vars: &[(&str, &str)]) {
        for name in STATUS_PILOT_ENVS {
            // SAFETY: `#[serial]` — no concurrent env mutation in this crate's tests.
            unsafe {
                match vars.iter().find(|(k, _)| *k == name) {
                    Some((_, v)) => std::env::set_var(name, v),
                    None => std::env::remove_var(name),
                }
            }
        }
    }

    async fn status_tool_client(aligned: bool, vars: &[(&str, &str)]) -> bool {
        set_status_pilot_env(vars);
        let state = ServerState::new_test().await;
        state
            .orch_daemon_repo_id_aligned
            .store(aligned, Ordering::SeqCst);
        let got = state.orch_daemon_client_for_status_tool_rpc().is_some();
        set_status_pilot_env(&[]);
        got
    }

    #[tokio::test]
    #[serial_test::serial]
    async fn status_tool_rpc_off_without_pilot_flag() {
        let sock = ("VOX_ORCHESTRATOR_DAEMON_SOCKET", "127.0.0.1:9");
        assert!(!status_tool_client(true, &[sock]).await);
    }

    #[tokio::test]
    #[serial_test::serial]
    async fn status_tool_rpc_off_when_repo_not_aligned() {
        let sock = ("VOX_ORCHESTRATOR_DAEMON_SOCKET", "127.0.0.1:9");
        let flag = ("VOX_MCP_ORCHESTRATOR_STATUS_TOOL_RPC", "1");
        assert!(!status_tool_client(false, &[flag, sock]).await);
    }

    #[tokio::test]
    #[serial_test::serial]
    async fn status_tool_rpc_on_with_flag_alignment_and_socket() {
        let sock = ("VOX_ORCHESTRATOR_DAEMON_SOCKET", "127.0.0.1:9");
        for flag in [
            ("VOX_MCP_ORCHESTRATOR_STATUS_TOOL_RPC", "1"),
            ("VOX_MCP_ORCHESTRATOR_RPC_READS", "true"),
        ] {
            assert!(status_tool_client(true, &[flag, sock]).await, "{flag:?}");
        }
    }

    #[tokio::test]
    async fn terminal_bridge_propagates_across_clones_and_binds_sticky_thread_sessions() {
        let state = ServerState::new_test().await;
        let cloned = state.clone();
        assert!(cloned.terminal_bridge.read().is_none());

        let ephem = Arc::new(vox_orchestrator::terminal_bridge::EphemeralTerminalBridge::new(None));
        state.set_terminal_bridge(ephem);
        assert!(
            cloned.terminal_bridge.read().is_some(),
            "set_terminal_bridge must propagate to pre-existing ServerState clones"
        );

        let (_, s1) = cloned
            .bind_or_resolve_terminal_session(Some("thread-alpha"), None)
            .await
            .expect("bind thread-alpha");
        let (_, s2) = state
            .bind_or_resolve_terminal_session(Some("thread-alpha"), None)
            .await
            .expect("re-resolve thread-alpha");
        assert_eq!(s1, s2, "sticky chat_thread_id must reuse same session_id");

        assert!(
            state
                .bind_or_resolve_terminal_session(Some("thread-alpha"), Some("custom-session-9"))
                .await
                .is_err(),
            "unknown explicit session_id must fail closed"
        );

        let live_sid = cloned
            .resolve_terminal_bridge()
            .await
            .open_session(None)
            .await
            .expect("open live session");
        let (_, explicit) = state
            .bind_or_resolve_terminal_session(Some("thread-alpha"), Some(&live_sid))
            .await
            .expect("explicit override for live session");
        assert_eq!(explicit, live_sid);
        assert_eq!(
            cloned
                .chat_terminal_sessions
                .read()
                .get("g:thread-alpha")
                .map(String::as_str),
            Some(live_sid.as_str())
        );
    }

    #[tokio::test]
    async fn bind_or_resolve_terminal_session_scoped_never_hijacks_other_tabs_pty() {
        let state = ServerState::new_test().await;
        let ephem = Arc::new(vox_orchestrator::terminal_bridge::EphemeralTerminalBridge::new(None));
        state.set_terminal_bridge(ephem);

        let (_, sid_a) = state
            .bind_or_resolve_terminal_session_scoped(
                Some("proj-a"),
                Some("tab-1"),
                None,
                Some(std::path::PathBuf::from("/tmp/repo-a")),
            )
            .await
            .expect("open tab A session");
        let (_, sid_a_again) = state
            .bind_or_resolve_terminal_session_scoped(Some("proj-a"), Some("tab-1"), None, None)
            .await
            .expect("reuse tab A session");
        assert_eq!(sid_a, sid_a_again, "same project+thread must stay sticky");

        let (_, sid_b_other_proj) = state
            .bind_or_resolve_terminal_session_scoped(
                Some("proj-b"),
                Some("tab-1"),
                None,
                Some(std::path::PathBuf::from("/tmp/repo-b")),
            )
            .await
            .expect("open tab B session in proj-b");
        assert_ne!(
            sid_a, sid_b_other_proj,
            "Tab B in proj-b must never hijack Tab A's live PTY"
        );

        let (_, sid_c_other_thread) = state
            .bind_or_resolve_terminal_session_scoped(
                Some("proj-a"),
                Some("tab-2"),
                None,
                Some(std::path::PathBuf::from("/tmp/repo-a")),
            )
            .await
            .expect("open tab 2 session in proj-a");
        assert_ne!(sid_a, sid_c_other_thread);
        assert_ne!(sid_b_other_proj, sid_c_other_thread);

        let (_, sid_unbound) = state
            .bind_or_resolve_terminal_session_scoped(None, None, None, None)
            .await
            .expect("open unbound session");
        assert_ne!(
            sid_a, sid_unbound,
            "unbound call must open a fresh PTY rather than hijacking live.first()"
        );

        let (_, sid_col_1) = state
            .bind_or_resolve_terminal_session_scoped(Some("a:b"), Some("c"), None, None)
            .await
            .expect("bind a:b / c");
        let (_, sid_col_2) = state
            .bind_or_resolve_terminal_session_scoped(Some("a"), Some("b:c"), None, None)
            .await
            .expect("bind a / b:c");
        assert_ne!(
            sid_col_1, sid_col_2,
            "length-prefixed keys must prevent colon-boundary collisions"
        );
        assert!(state.chat_terminal_sessions.read().contains_key("p3:a:b:c"));
        assert!(state.chat_terminal_sessions.read().contains_key("p1:a:b:c"));
    }

    #[tokio::test]
    async fn is_path_quarantined_in_repo_supports_scoped_and_legacy_entries() {
        let state = ServerState::new_test().await;
        {
            let mut q = state.quarantined_paths.write();
            q.insert("repo-a:crates/secret".to_string());
            q.insert("legacy/locked".to_string());
        }
        assert_eq!(
            state.is_path_quarantined_in_repo(
                std::path::Path::new("/ws/repo-a"),
                "repo-a",
                "/ws/repo-a/crates/secret/key.rs"
            ),
            Some("crates/secret".to_string())
        );
        assert_eq!(
            state.is_path_quarantined_in_repo(
                std::path::Path::new("/ws/repo-b"),
                "repo-b",
                "/ws/repo-b/crates/secret/key.rs"
            ),
            None,
            "repo-a scoped quarantine must not block repo-b"
        );
        assert_eq!(
            state.is_path_quarantined_in_repo(
                std::path::Path::new("/ws/repo-b"),
                "repo-b",
                "legacy/locked/mod.rs"
            ),
            Some("legacy/locked".to_string()),
            "legacy bare prefix applies across repos"
        );
    }
}
