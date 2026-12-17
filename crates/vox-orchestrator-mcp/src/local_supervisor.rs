//! Local model supervisor managing staged `vox-ml-cli mens serve`, tracking warmed
//! Ollama models, serializing hot-swaps, and handling lease lifecycle transitions.

use std::path::{Component, Path, PathBuf};
use std::process::{Child, Stdio};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use tokio::sync::Mutex as AsyncMutex;
use tokio::task::AbortHandle;
use vox_cli_core::daemon_ipc::process_supervision::resolve_managed_binary_path;
use vox_config::inference::{
    InferenceLocalKeepAlivePolicy as LocalKeepAlivePolicy,
    local_auto_load as local_auto_load_enabled, local_keep_alive_policy,
    record_vox_local_health_snapshot, vox_local_endpoint_probe_candidates,
};
use vox_orchestrator::Orchestrator;
use vox_orchestrator::catalog::{MensCatalog, ModelCatalog};

use crate::llm_bridge::providers::evict_ollama_model;

/// Validates a model id (`qwen3.5-4b`, `qwen3:8b`, `Qwen/Qwen3-8B`, `mens/qwen3.5-4b`).
/// Rejects empty strings, leading dashes (flag injection), backslashes, `..` traversal, and control/whitespace characters.
pub fn validate_model_arg(raw: &str) -> anyhow::Result<String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        anyhow::bail!("model identifier must not be empty");
    }
    if trimmed.starts_with('-')
        || trimmed.contains('\0')
        || trimmed.contains('\\')
        || trimmed.chars().any(|c| c.is_whitespace() || c.is_control())
    {
        anyhow::bail!("invalid model identifier `{trimmed}`");
    }
    if Path::new(trimmed).components().any(|c| {
        matches!(
            c,
            Component::ParentDir | Component::RootDir | Component::Prefix(_)
        )
    }) {
        anyhow::bail!("path traversal or root component rejected in `{trimmed}`");
    }
    let parts: Vec<&str> = trimmed.split('/').collect();
    let valid_seg = |s: &str| {
        !s.is_empty()
            && s != "."
            && s != ".."
            && s.chars()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-' | ':'))
    };
    match parts.as_slice() {
        [single] if valid_seg(single) => Ok((*single).to_string()),
        [org, name] if valid_seg(org) && valid_seg(name) => Ok(trimmed.to_string()),
        _ => anyhow::bail!("model identifier `{trimmed}` must be `<slug>` or `<org>/<repo>`"),
    }
}

/// Validates a Hugging Face namespace slug (single safe path segment, no leading dash).
pub fn validate_namespace_arg(raw: &str) -> anyhow::Result<String> {
    let trimmed = raw.trim();
    if trimmed.is_empty()
        || trimmed.starts_with('-')
        || trimmed == "."
        || trimmed == ".."
        || !trimmed
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-'))
    {
        anyhow::bail!("invalid namespace `{trimmed}`");
    }
    Ok(trimmed.to_string())
}

struct RunningServe {
    child: Child,
    port: u16,
    active_model: String,
}

/// State for the supervised `vox-ml-cli mens serve` child process.
#[derive(Default)]
struct StagedServeState {
    running: Mutex<Option<RunningServe>>,
}

impl StagedServeState {
    fn snapshot(&self) -> (bool, Option<u16>, Option<String>) {
        let Ok(mut slot) = self.running.lock() else {
            return (false, None, None);
        };
        let Some(ref mut proc_state) = *slot else {
            return (false, None, None);
        };
        match proc_state.child.try_wait() {
            Ok(Some(_)) => {
                *slot = None;
                (false, None, None)
            }
            Ok(None) | Err(_) => (
                true,
                Some(proc_state.port),
                Some(proc_state.active_model.clone()),
            ),
        }
    }

    fn is_running(&self) -> bool {
        self.snapshot().0
    }

    fn current_port(&self) -> Option<u16> {
        self.snapshot().1
    }

    #[cfg(test)]
    fn active_model_name(&self) -> Option<String> {
        self.snapshot().2
    }

    fn take_running(&self) -> Option<RunningServe> {
        self.running.lock().ok().and_then(|mut g| g.take())
    }
}

/// Local model supervisor tracking local model lifecycle, leases, and hot swaps.
pub struct LocalModelSupervisor {
    repo_root: PathBuf,
    orch: Arc<Orchestrator>,
    serve_state: Arc<StagedServeState>,
    warmed_ollama_models: Arc<Mutex<Vec<String>>>,
    pending_shutdown: Mutex<Option<AbortHandle>>,
    active_turn_count: AtomicUsize,
    hot_swap_mutex: AsyncMutex<()>,
    http_client: reqwest::Client,
}

impl LocalModelSupervisor {
    /// Creates a new `LocalModelSupervisor`.
    pub fn new(repo_root: impl Into<PathBuf>, orch: Arc<Orchestrator>) -> Self {
        Self {
            repo_root: repo_root.into(),
            orch,
            serve_state: Arc::new(StagedServeState::default()),
            warmed_ollama_models: Arc::new(Mutex::new(Vec::new())),
            pending_shutdown: Mutex::new(None),
            active_turn_count: AtomicUsize::new(0),
            hot_swap_mutex: AsyncMutex::new(()),
            http_client: reqwest::Client::builder()
                .no_proxy()
                .timeout(Duration::from_secs(5))
                .build()
                .unwrap_or_default(),
        }
    }

    fn cancel_pending_shutdown(&self) {
        if let Ok(mut slot) = self.pending_shutdown.lock()
            && let Some(handle) = slot.take()
        {
            handle.abort();
        }
    }

    /// Increments in-flight turn counter.
    pub fn enter_turn(&self) {
        self.active_turn_count.fetch_add(1, Ordering::SeqCst);
    }

    /// Decrements in-flight turn counter without underflow.
    pub fn exit_turn(&self) {
        let _ = self
            .active_turn_count
            .fetch_update(Ordering::SeqCst, Ordering::SeqCst, |v| {
                Some(v.saturating_sub(1))
            });
    }

    /// Resolves preferred port, checking conflict with :11434 if needed.
    fn resolve_bind_port(&self) -> u16 {
        let candidates = vox_local_endpoint_probe_candidates();
        for cand in candidates {
            let trimmed = cand.trim_end_matches('/');
            if let Some(port_str) = trimmed.rsplit(':').next()
                && let Ok(port) = port_str.parse::<u16>()
                && port != 11434
            {
                return port;
            }
        }
        11435
    }

    /// Spawn or warm best local model when first client lease is acquired.
    pub async fn on_first_lease(&self) {
        if !local_auto_load_enabled() {
            tracing::debug!("local auto-load disabled by policy; skipping warm on first lease");
            return;
        }
        let _guard = self.hot_swap_mutex.lock().await;
        self.cancel_pending_shutdown();

        if self.serve_state.is_running() {
            return;
        }

        let model_to_serve = self.find_best_serveable_model().await;
        if let Some(model) = model_to_serve {
            let port = self.resolve_bind_port();
            tracing::info!(model = %model, port = port, "warming local model on first lease");
            let _ = self.start_serve(&model, port).await;
        }
    }

    /// Explicitly start the highest-priority serveable local model (even when auto-load is off).
    pub async fn start_best_available(&self, port: Option<u16>) -> anyhow::Result<u16> {
        let _guard = self.hot_swap_mutex.lock().await;
        self.cancel_pending_shutdown();
        if self.serve_state.is_running() {
            anyhow::bail!("mens serve is already running; stop it before restarting");
        }
        let model = self
            .find_best_serveable_model()
            .await
            .ok_or_else(|| anyhow::anyhow!("no serveable local MENS model found in mens/runs"))?;
        let bind_port = port.unwrap_or_else(|| self.resolve_bind_port());
        self.start_serve(&model, bind_port).await?;
        Ok(bind_port)
    }

    /// Handle last lease release or daemon shutdown.
    pub async fn on_last_lease_or_shutdown(&self, immediate: bool) {
        let _guard = self.hot_swap_mutex.lock().await;
        self.cancel_pending_shutdown();
        let policy = local_keep_alive_policy();
        match policy {
            LocalKeepAlivePolicy::Forever if !immediate => {
                tracing::debug!("local keep-alive is forever; retaining runtime");
            }
            LocalKeepAlivePolicy::Duration(d) if !immediate => {
                let this = self.serve_state.clone();
                let client = self.http_client.clone();
                let warmed_slot = self.warmed_ollama_models.clone();
                let handle = tokio::spawn(async move {
                    tokio::time::sleep(d).await;
                    let warmed = warmed_slot
                        .lock()
                        .ok()
                        .map(|mut g| std::mem::take(&mut *g))
                        .unwrap_or_default();
                    Self::perform_graceful_shutdown(&this, &client, &warmed).await;
                    record_vox_local_health_snapshot(None);
                });
                if let Ok(mut slot) = self.pending_shutdown.lock() {
                    *slot = Some(handle.abort_handle());
                }
            }
            _ => {
                let warmed = self
                    .warmed_ollama_models
                    .lock()
                    .ok()
                    .map(|mut g| std::mem::take(&mut *g))
                    .unwrap_or_default();
                Self::perform_graceful_shutdown(&self.serve_state, &self.http_client, &warmed)
                    .await;
                record_vox_local_health_snapshot(None);
            }
        }
    }

    async fn perform_graceful_shutdown(
        serve_state: &Arc<StagedServeState>,
        client: &reqwest::Client,
        warmed_ollama: &[String],
    ) {
        if let Some(port) = serve_state.current_port() {
            let admin_url = format!("http://127.0.0.1:{port}/v1/admin/shutdown");
            tracing::info!(port, "sending graceful shutdown to mens serve");
            let _ = client.post(&admin_url).send().await;
            tokio::time::sleep(Duration::from_millis(300)).await;
        }

        if let Some(mut running) = serve_state.take_running() {
            let _ = tokio::task::spawn_blocking(move || {
                let _ = running.child.kill();
                let _ = running.child.wait();
            })
            .await;
        }

        let ollama_base = "http://127.0.0.1:11434";
        for tag in warmed_ollama {
            let _ = evict_ollama_model(client, ollama_base, tag).await;
        }
    }

    /// Serializes runtime switch: validate -> drain active turns -> unload current -> poll memory rebound -> start target.
    pub async fn hot_swap(&self, target_model: &str, backend: &str) -> anyhow::Result<()> {
        let valid_model = validate_model_arg(target_model)?;
        let valid_backend = match backend.trim() {
            "" | "auto" => "auto",
            "mens_serve" => "mens_serve",
            "ollama" => "ollama",
            other => {
                anyhow::bail!("unsupported backend `{other}`; expected auto, mens_serve, or ollama")
            }
        };

        let _guard = self.hot_swap_mutex.lock().await;
        self.cancel_pending_shutdown();

        // 1. Drain active turns
        let deadline = std::time::Instant::now() + Duration::from_secs(10);
        while self.active_turn_count.load(Ordering::SeqCst) > 0
            && std::time::Instant::now() < deadline
        {
            tokio::time::sleep(Duration::from_millis(50)).await;
        }

        // 2. Unload / evict current runtime
        let warmed = self
            .warmed_ollama_models
            .lock()
            .ok()
            .map(|mut g| std::mem::take(&mut *g))
            .unwrap_or_default();
        Self::perform_graceful_shutdown(&self.serve_state, &self.http_client, &warmed).await;

        // 3. Poll memory rebound
        let memory_rebound_deadline = std::time::Instant::now() + Duration::from_secs(5);
        while std::time::Instant::now() < memory_rebound_deadline {
            if vox_populi::mens::tensor::size_select::read_free_memory().is_some() {
                break;
            }
            tokio::time::sleep(Duration::from_millis(100)).await;
        }

        // 4. Start target runtime
        if valid_backend == "mens_serve" || valid_backend == "auto" {
            let port = self.resolve_bind_port();
            self.start_serve(&valid_model, port).await?;
        } else if valid_backend == "ollama"
            && let Ok(mut w) = self.warmed_ollama_models.lock()
            && !w.contains(&valid_model)
        {
            w.push(valid_model);
        }

        Ok(())
    }

    /// Scans MENS catalog and registers newly completed/passing models into Orchestrator.
    pub async fn poll_mens_runs_promotion(&self) {
        let catalog = MensCatalog::new(&self.repo_root);
        if let Ok(models) = catalog.refresh().await {
            let handle = self.orch.models_handle();
            if let Ok(mut reg) = handle.write() {
                for m in models {
                    reg.register_mens_spec(m);
                }
            }
        }
    }

    /// Explicitly start `vox mens serve` for `model` on `port` (or resolved default port).
    pub async fn start_explicit(&self, model: &str, port: Option<u16>) -> anyhow::Result<u16> {
        let valid_model = validate_model_arg(model)?;
        let _guard = self.hot_swap_mutex.lock().await;
        self.cancel_pending_shutdown();
        if self.serve_state.is_running() {
            anyhow::bail!("mens serve is already running; stop it before restarting");
        }
        let bind_port = port.unwrap_or_else(|| self.resolve_bind_port());
        self.start_serve(&valid_model, bind_port).await?;
        Ok(bind_port)
    }

    async fn find_best_serveable_model(&self) -> Option<String> {
        let catalog = MensCatalog::new(&self.repo_root);
        if let Ok(specs) = catalog.refresh().await
            && let Some(first) = specs.into_iter().next()
        {
            return Some(first.id);
        }
        None
    }

    async fn start_serve(&self, model: &str, port: u16) -> anyhow::Result<()> {
        let valid_model = validate_model_arg(model)?;
        let binary = resolve_managed_binary_path("vox-ml-cli");
        let mut cmd = std::process::Command::new(binary);
        cmd.current_dir(&self.repo_root)
            .args([
                "mens",
                "serve",
                &format!("--model={valid_model}"),
                &format!("--port={port}"),
            ])
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null());

        let child = cmd.spawn()?;
        if let Ok(mut slot) = self.serve_state.running.lock() {
            *slot = Some(RunningServe {
                child,
                port,
                active_model: valid_model,
            });
        }

        record_vox_local_health_snapshot(Some(format!("http://127.0.0.1:{port}")));
        Ok(())
    }

    /// Returns running status and port of supervised serve process.
    pub fn serve_status(&self) -> (bool, Option<u16>, Option<String>) {
        self.serve_state.snapshot()
    }

    /// Stops supervised mens serve process.
    pub async fn stop_serve(&self) {
        let _guard = self.hot_swap_mutex.lock().await;
        self.cancel_pending_shutdown();
        let warmed = self
            .warmed_ollama_models
            .lock()
            .ok()
            .map(|mut g| std::mem::take(&mut *g))
            .unwrap_or_default();
        Self::perform_graceful_shutdown(&self.serve_state, &self.http_client, &warmed).await;
        record_vox_local_health_snapshot(None);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn staged_serve_state_initial_is_not_running() {
        let state = StagedServeState::default();
        assert!(!state.is_running());
        assert_eq!(state.current_port(), None);
        assert_eq!(state.active_model_name(), None);
    }

    #[test]
    fn local_supervisor_turns_counter() {
        let orch = Arc::new(Orchestrator::new(
            vox_orchestrator::OrchestratorConfig::for_testing(),
        ));
        let sup = LocalModelSupervisor::new(PathBuf::from("."), orch);
        assert_eq!(sup.active_turn_count.load(Ordering::SeqCst), 0);
        sup.enter_turn();
        assert_eq!(sup.active_turn_count.load(Ordering::SeqCst), 1);
        sup.exit_turn();
        assert_eq!(sup.active_turn_count.load(Ordering::SeqCst), 0);
    }

    #[tokio::test]
    async fn poll_mens_runs_promotion_registers_newly_gated_run_into_orchestrator() {
        let tmp = tempfile::tempdir().expect("tempdir");
        let run_dir = tmp.path().join("mens").join("runs").join("qwen3.5-4b");
        std::fs::create_dir_all(&run_dir).expect("create run dir");
        std::fs::write(run_dir.join("tokenizer.json"), b"{}").unwrap();
        std::fs::write(run_dir.join("candle_qlora_adapter.safetensors"), b"stub").unwrap();
        std::fs::write(run_dir.join("adapter_manifest.json"), b"{}").unwrap();

        let orch = Arc::new(Orchestrator::new(
            vox_orchestrator::OrchestratorConfig::for_testing(),
        ));
        let sup = LocalModelSupervisor::new(tmp.path(), orch.clone());

        // Ungated run is NOT promoted yet
        sup.poll_mens_runs_promotion().await;
        assert!(
            orch.models_handle()
                .read()
                .unwrap()
                .get("mens/qwen3.5-4b")
                .is_none()
        );

        // Gate receipt lands -> promoted immediately with zero restart
        std::fs::write(
            run_dir.join("gate_receipt.json"),
            r#"{"overall_passed": true}"#,
        )
        .unwrap();
        sup.poll_mens_runs_promotion().await;
        assert!(
            orch.models_handle()
                .read()
                .unwrap()
                .get("mens/qwen3.5-4b")
                .is_some()
        );
    }
}
