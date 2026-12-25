//! `vox mens serve` supervisor: a detached-child-process pattern for
//! `vox-ml-cli mens serve`, modeled on [`super::daemon::PersistentDaemon`].
//!
//! `vox mens serve` never exits (it's a long-lived HTTP server), so it cannot
//! go through `execute_command` (`.output().await` waits for process exit —
//! see `CommandCardsView`'s doc comment for why that component is the wrong
//! place for this). This module instead: resolves the `vox-ml-cli` sidecar via
//! [`resolve_managed_binary_path`] (the same helper Task C1 fixed
//! `crates/vox-cli/src/main.rs` to use), spawns it detached with stderr
//! redirected to `~/.vox/run/mens-serve.stderr.log`, holds the [`Child`] in a
//! slot, polls readiness by reusing [`vox_orchestrator_mcp::gui_ops::models::probe_vox_local_bases`]
//! (the exact same health-check logic `GET /api/v2/models/provider-status` already
//! uses for the VoxLocal row — not a second probe), and refuses to start a
//! second instance while one is already held (an unsafe restart would either
//! fail to bind the port or double-load a model into memory).

use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::Mutex;

use serde::Serialize;
use vox_cli_core::daemon_ipc::process_supervision::resolve_managed_binary_path;
use vox_config::timeouts::{D_60S, D_200MS};

use super::process_util::quiet_command;

/// Port `vox mens serve` binds when the caller doesn't specify one — mirrors
/// `vox_config::inference::VOX_LOCAL_ENDPOINT_OLLAMA_CONFLICT_ALT`
/// (`http://127.0.0.1:11435`), the alternate loopback port used when Ollama
/// already holds `:11434`. Kept as a parsed `u16` here (rather than adding a
/// bare-port constant to `vox-config`, which is out of scope for this task —
/// see Task E3) so the frontend never hardcodes the literal itself: it reads
/// this via [`MensServeStatusDto::default_port`] from [`mens_serve_status`].
fn default_port() -> u16 {
    vox_config::inference::VOX_LOCAL_ENDPOINT_OLLAMA_CONFLICT_ALT
        .rsplit(':')
        .next()
        .and_then(|p| p.parse().ok())
        .unwrap_or(11435)
}

/// Well-known file `vox mens serve`'s stderr is redirected to, mirroring
/// `daemon.rs`'s `~/.vox/run/orchestrator-daemon.stderr.log` convention.
fn stderr_log_path() -> std::path::PathBuf {
    vox_config::paths::user_home_dir()
        .join(".vox")
        .join("run")
        .join("mens-serve.stderr.log")
}

/// Tauri-managed holder for the (at most one) `vox-ml-cli mens serve` child
/// this GUI has spawned.
#[derive(Default)]
pub struct MensServeState {
    child: Mutex<Option<Child>>,
    port: Mutex<Option<u16>>,
    start_lock: tokio::sync::Mutex<()>,
}

impl MensServeState {
    /// Whether a spawned child is still alive, self-healing the slot if the
    /// process has exited on its own (crash, model load failure, `kill -9`
    /// from outside the GUI) so a stale `running: true` never lingers.
    pub(crate) fn is_running(&self) -> bool {
        let Ok(mut slot) = self.child.lock() else {
            return false;
        };
        match slot.as_mut() {
            None => false,
            Some(child) => match child.try_wait() {
                Ok(Some(_exit_status)) => {
                    *slot = None;
                    if let Ok(mut port) = self.port.lock() {
                        *port = None;
                    }
                    false
                }
                Ok(None) => true,
                // Can't determine status; assume still running rather than
                // silently dropping a live handle.
                Err(_) => true,
            },
        }
    }

    fn current_port(&self) -> Option<u16> {
        self.port.lock().ok().and_then(|p| *p)
    }

    pub(crate) fn running_port(&self) -> Option<u16> {
        self.is_running().then(|| self.current_port()).flatten()
    }

    fn status(&self) -> MensServeStatusDto {
        MensServeStatusDto {
            running: self.is_running(),
            port: self.current_port(),
            default_port: default_port(),
        }
    }

    /// Core start logic: refuses an unsafe restart (already running), spawns
    /// via `spawn`, holds the child, then polls readiness against `port`
    /// until [`vox_orchestrator_mcp::gui_ops::models::probe_vox_local_bases`] reports the server
    /// reachable or `D_60S` elapses (model load can be slow). `spawn` is
    /// injected so tests can stand in a lightweight process instead of the
    /// real `vox-ml-cli` binary (mirrors `daemon.rs`'s tests binding a real
    /// in-process listener instead of spawning `vox-orchestrator-d`).
    async fn start_with(
        &self,
        port: u16,
        spawn: impl FnOnce() -> std::io::Result<Child>,
    ) -> Result<(), String> {
        if self.is_running() {
            return Err("mens serve is already running; stop it before restarting".to_string());
        }
        let child = spawn().map_err(|e| format!("failed to spawn vox-ml-cli: {e}"))?;
        if let Ok(mut slot) = self.child.lock() {
            *slot = Some(child);
        }
        if let Ok(mut p) = self.port.lock() {
            *p = Some(port);
        }

        let base = format!("http://127.0.0.1:{port}");
        let deadline = std::time::Instant::now() + D_60S;
        loop {
            let (reachable, _models) =
                vox_orchestrator_mcp::gui_ops::models::probe_vox_local_bases(std::slice::from_ref(
                    &base,
                ))
                .await;
            if reachable == Some(true) {
                return Ok(());
            }
            if !self.is_running() {
                self.stop();
                return Err(format!(
                    "vox-ml-cli mens serve exited before becoming ready on port {port}"
                ));
            }
            if std::time::Instant::now() >= deadline {
                self.stop();
                return Err(format!(
                    "vox-ml-cli mens serve did not become ready on port {port} within 60s"
                ));
            }
            tokio::time::sleep(D_200MS).await;
        }
    }

    /// Kill the held child, if any. Returns whether a child was actually
    /// stopped (idempotent: calling this with nothing running is a no-op).
    fn stop(&self) -> bool {
        let Ok(mut slot) = self.child.lock() else {
            return false;
        };
        let Some(mut child) = slot.take() else {
            return false;
        };
        let _ = child.kill();
        let _ = child.wait();
        if let Ok(mut port) = self.port.lock() {
            *port = None;
        }
        true
    }

    /// On Axis exit: kill the held `vox-ml-cli mens serve` child, if any —
    /// mirrors `daemon.rs`'s `PersistentDaemon::shutdown_if_spawned`, wired
    /// into `main.rs`'s `RunEvent::Exit` handler the same way. Unlike the
    /// orchestrator daemon, mens serve is never "adopted" (there is no
    /// pre-existing shared instance to leave running for other clients), so
    /// this always kills whatever is held rather than distinguishing
    /// spawned-by-us vs. adopted.
    pub fn shutdown_if_spawned(&self) {
        self.stop();
    }

    /// Start the best locally available MENS or cached HF base model on the
    /// default port if nothing is already running and `VOX_GUI_SKIP_AUTO_MENS_SERVE`
    /// is unset. Returns `Ok(None)` when skipped or when no local model exists.
    pub(crate) async fn ensure_started_best_local(
        &self,
        repo_root: &Path,
    ) -> Result<Option<u16>, String> {
        let hf_hub = default_hf_hub_dir();
        let port = default_port();
        self.ensure_started_best_local_with(repo_root, Some(&hf_hub), port, |model, p| {
            build_serve_command(model, p).spawn()
        })
        .await
    }

    async fn ensure_started_best_local_with<F>(
        &self,
        repo_root: &Path,
        hf_hub_dir: Option<&Path>,
        port: u16,
        spawn: F,
    ) -> Result<Option<u16>, String>
    where
        F: FnOnce(&str, u16) -> std::io::Result<Child>,
    {
        if skip_auto_mens_serve_env() {
            return Ok(None);
        }
        if let Some(p) = self.running_port() {
            return Ok(Some(p));
        }
        let _guard = self.start_lock.lock().await;
        if let Some(p) = self.running_port() {
            return Ok(Some(p));
        }
        let repo_owned = repo_root.to_path_buf();
        let hf_owned = hf_hub_dir.map(Path::to_path_buf);
        let model_dir = tokio::task::spawn_blocking(move || {
            discover_best_local_model_dir_with_hf_cache(&repo_owned, hf_owned.as_deref())
        })
        .await
        .map_err(|e| format!("failed to scan local models: {e}"))?;
        let Some(model_dir) = model_dir else {
            return Ok(None);
        };
        let model_arg = model_dir.to_string_lossy().to_string();
        self.start_with(port, move || spawn(&model_arg, port))
            .await?;
        Ok(Some(port))
    }
}

pub(crate) fn skip_auto_mens_serve_env() -> bool {
    std::env::var_os("VOX_GUI_SKIP_AUTO_MENS_SERVE").is_some_and(|v| !v.is_empty() && v != "0")
}

fn default_hf_hub_dir() -> PathBuf {
    if let Some(p) = std::env::var_os("HF_HUB_CACHE").filter(|v| !v.is_empty()) {
        return PathBuf::from(p);
    }
    if let Some(p) = std::env::var_os("HF_HOME").filter(|v| !v.is_empty()) {
        return PathBuf::from(p).join("hub");
    }
    vox_config::paths::user_home_dir()
        .join(".cache")
        .join("huggingface")
        .join("hub")
}

fn read_json_field_str(path: &Path, key: &str) -> Option<String> {
    let text = std::fs::read_to_string(path).ok()?;
    let val: serde_json::Value = serde_json::from_str(&text).ok()?;
    val.get(key).and_then(|v| v.as_str()).map(str::to_string)
}

/// True when the root gate receipt failed, which hides a run from auto-select. A receipt judged
/// by a retired harness policy on `suite.*` rows alone, for a run whose own spoke gate passed,
/// does not: that run is served with the gate badge as its warning.
fn root_receipt_blocks(path: &Path) -> bool {
    let receipt = std::fs::read_to_string(path)
        .ok()
        .and_then(|text| serde_json::from_str::<serde_json::Value>(&text).ok());
    let run_dir = path.parent().unwrap_or(path);
    receipt.is_some_and(|r| {
        r.get("overall_passed").and_then(|v| v.as_bool()) == Some(false)
            && !vox_orchestrator::catalog::root_failure_waived(
                run_dir,
                vox_orchestrator::catalog::workspace_root().as_deref(),
                &r,
            )
    })
}

fn run_name_rank(name: &str) -> u8 {
    let lower = name.to_ascii_lowercase();
    match lower.as_str() {
        "qwen3.5-2b" => 0,
        "qwen3.5-0.8b" => 1,
        "qwen3.5-4b" => 2,
        "v99-harness-v2-2b" => 3,
        _ if lower.contains("2b") => 4,
        _ if lower.contains("0.8b") || lower.contains("0.6b") => 5,
        _ if lower.contains("4b") => 6,
        _ => 7,
    }
}

fn hf_qwen35_size_rank(dir_name: &str) -> u8 {
    let suffix = dir_name
        .strip_prefix("models--Qwen--Qwen3.5-")
        .unwrap_or("")
        .to_ascii_lowercase();
    if suffix == "2b" || suffix.starts_with("2b-") {
        0
    } else if suffix == "0.8b" || suffix.starts_with("0.8b-") {
        1
    } else if suffix == "4b" || suffix.starts_with("4b-") {
        2
    } else if suffix == "9b" || suffix.starts_with("9b-") {
        3
    } else {
        4
    }
}

fn index_has_existing_shards(dir: &Path) -> bool {
    let index_path = dir.join("model.safetensors.index.json");
    let Ok(raw) = std::fs::read_to_string(&index_path) else {
        return false;
    };
    let Ok(val) = serde_json::from_str::<serde_json::Value>(&raw) else {
        return false;
    };
    let Some(weight_map) = val.get("weight_map").and_then(|v| v.as_object()) else {
        return false;
    };
    if weight_map.is_empty() {
        return false;
    }
    let mut seen = std::collections::HashSet::new();
    for v in weight_map.values() {
        let Some(name) = v.as_str() else {
            return false;
        };
        let p = Path::new(name);
        if name.is_empty()
            || p.is_absolute()
            || p.components()
                .any(|c| !matches!(c, std::path::Component::Normal(_)))
        {
            return false;
        }
        if seen.insert(name) && !dir.join(p).is_file() {
            return false;
        }
    }
    true
}

fn hf_snapshot_is_serveable(dir: &Path) -> bool {
    dir.is_dir()
        && dir.join("tokenizer.json").is_file()
        && dir.join("config.json").is_file()
        && (dir.join("model.safetensors").is_file() || index_has_existing_shards(dir))
}

/// Discover the best locally serveable MENS run directory or cached HF Qwen3.5
/// base model snapshot.
#[allow(dead_code)]
pub(crate) fn discover_best_local_model_dir(repo_root: &Path) -> Option<PathBuf> {
    discover_best_local_model_dir_with_hf_cache(repo_root, Some(&default_hf_hub_dir()))
}

pub(crate) fn discover_best_local_model_dir_with_hf_cache(
    repo_root: &Path,
    hf_hub_dir: Option<&Path>,
) -> Option<PathBuf> {
    let mut best: Option<((u8, u8, String), PathBuf)> = None;
    let mut consider = |tier: u8, rank: u8, label: String, path: PathBuf| {
        let key = (tier, rank, label);
        let replace = match &best {
            None => true,
            Some((cur_key, _)) => &key < cur_key,
        };
        if replace {
            best = Some((key, path));
        }
    };

    let runs_dir = repo_root.join("mens").join("runs");
    if let Ok(entries) = std::fs::read_dir(&runs_dir) {
        for entry in entries.flatten() {
            let dir = entry.path();
            if !dir.is_dir() {
                continue;
            }
            let has_adapter = dir.join("candle_qlora_adapter.safetensors").is_file()
                && dir.join("adapter_manifest.json").is_file()
                && dir.join("tokenizer.json").is_file();
            let has_merged =
                dir.join("merged.safetensors").is_file() && dir.join("tokenizer.json").is_file();
            let has_base = hf_snapshot_is_serveable(&dir);
            if !(has_adapter || has_merged || has_base) {
                continue;
            }

            let collateral_path = dir.join("collateral_damage_report.json");
            let collateral_pass = if collateral_path.is_file() {
                match read_json_field_str(&collateral_path, "status") {
                    Some(s) if s == "pass" => true,
                    _ => continue,
                }
            } else {
                false
            };

            let receipt_path = dir.join("gate_receipt.json");
            if root_receipt_blocks(&receipt_path) {
                continue;
            }

            let requires_gate = dir.join("training_manifest.json").is_file() || has_adapter;
            let tier = if collateral_pass {
                0
            } else if !requires_gate && (has_merged || has_base) {
                1
            } else {
                3
            };
            let name = entry.file_name().to_string_lossy().to_string();
            consider(tier, run_name_rank(&name), name.to_ascii_lowercase(), dir);
        }
    }

    if let Some(hub) = hf_hub_dir
        && let Ok(entries) = std::fs::read_dir(hub)
    {
        for entry in entries.flatten() {
            let dir = entry.path();
            if !dir.is_dir() {
                continue;
            }
            let name = entry.file_name().to_string_lossy().to_string();
            if !name.starts_with("models--Qwen--Qwen3.5-") {
                continue;
            }
            let snapshots_dir = dir.join("snapshots");
            if !snapshots_dir.is_dir() {
                continue;
            }
            let main_snap = std::fs::read_to_string(dir.join("refs").join("main"))
                .ok()
                .map(|h| snapshots_dir.join(h.trim()))
                .filter(|p| hf_snapshot_is_serveable(p));
            let snap = main_snap.or_else(|| {
                let mut snaps: Vec<PathBuf> = std::fs::read_dir(&snapshots_dir)
                    .ok()?
                    .flatten()
                    .map(|e| e.path())
                    .filter(|p| hf_snapshot_is_serveable(p))
                    .collect();
                snaps.sort();
                snaps.into_iter().next()
            });
            if let Some(snap_dir) = snap {
                consider(
                    2,
                    hf_qwen35_size_rank(&name),
                    name.to_ascii_lowercase(),
                    snap_dir,
                );
            }
        }
    }

    best.map(|(_, path)| path)
}

#[derive(Debug, Clone, Serialize)]
pub struct MensServeStatusDto {
    pub running: bool,
    pub port: Option<u16>,
    /// SSOT default port for the frontend's port field — see [`default_port`].
    pub default_port: u16,
}

fn build_serve_command(model: &str, port: u16) -> Command {
    let binary = resolve_managed_binary_path("vox-ml-cli");
    let mut cmd = quiet_command(binary);
    cmd.args(["mens", "serve", "--model", model, "--port"])
        .arg(port.to_string())
        .stdin(Stdio::null())
        .stdout(Stdio::null());
    let stderr_path = stderr_log_path();
    if let Some(parent) = stderr_path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    match std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(&stderr_path)
    {
        Ok(file) => {
            cmd.stderr(Stdio::from(file));
        }
        Err(_) => {
            cmd.stderr(Stdio::null());
        }
    }
    cmd
}

#[tauri::command]
pub async fn mens_serve_status(
    state: tauri::State<'_, std::sync::Arc<MensServeState>>,
    daemon: tauri::State<'_, std::sync::Arc<super::daemon::PersistentDaemon>>,
) -> Result<MensServeStatusDto, String> {
    if let Ok(addr) = daemon.ensure().await
        && let Some(token) = daemon.token().await
    {
        let client = vox_orchestrator::orch_daemon::OrchDaemonClient::with_token(addr, token);
        if let Ok(res) = client
            .call("orch.local_model.status", serde_json::json!({}))
            .await
            && let Some(running) = res.get("running").and_then(|v| v.as_bool())
        {
            let port = res
                .get("port")
                .and_then(|v| v.as_u64())
                .and_then(|p| u16::try_from(p).ok());
            if running || !state.is_running() {
                return Ok(MensServeStatusDto {
                    running,
                    port,
                    default_port: default_port(),
                });
            }
        }
    }
    Ok(state.status())
}

#[tauri::command]
pub async fn mens_serve_start(
    state: tauri::State<'_, std::sync::Arc<MensServeState>>,
    daemon: tauri::State<'_, std::sync::Arc<super::daemon::PersistentDaemon>>,
    model: String,
    port: Option<u16>,
) -> Result<MensServeStatusDto, String> {
    let port = port.unwrap_or_else(default_port);
    let _ = daemon.acquire_lease().await;
    if let Ok(addr) = daemon.ensure().await
        && let Some(token) = daemon.token().await
    {
        let client = vox_orchestrator::orch_daemon::OrchDaemonClient::with_token(addr, token);
        if let Ok(res) = client
            .call(
                "orch.local_model.start",
                serde_json::json!({ "model": model, "port": port }),
            )
            .await
            && res.get("running").and_then(|v| v.as_bool()) == Some(true)
        {
            let bound_port = res
                .get("port")
                .and_then(|v| v.as_u64())
                .and_then(|p| u16::try_from(p).ok())
                .unwrap_or(port);
            return Ok(MensServeStatusDto {
                running: true,
                port: Some(bound_port),
                default_port: default_port(),
            });
        }
    }
    state
        .start_with(port, move || build_serve_command(&model, port).spawn())
        .await?;
    Ok(state.status())
}

#[tauri::command]
pub async fn mens_serve_stop(
    state: tauri::State<'_, std::sync::Arc<MensServeState>>,
    daemon: tauri::State<'_, std::sync::Arc<super::daemon::PersistentDaemon>>,
) -> Result<MensServeStatusDto, String> {
    if let Ok(addr) = daemon.ensure().await
        && let Some(token) = daemon.token().await
    {
        let client = vox_orchestrator::orch_daemon::OrchDaemonClient::with_token(addr, token);
        let _ = client
            .call("orch.local_model.stop", serde_json::json!({}))
            .await;
    }
    state.stop();
    Ok(state.status())
}

#[cfg(test)]
mod tests {
    //! RED tests for the mens-serve supervisor. Mirrors `daemon.rs`'s test
    //! style: exercise `MensServeState`'s real async logic directly (a real
    //! spawned OS process + a real bound TCP listener answering the exact
    //! health contract `vox_local_health_identifies_serve` checks), rather
    //! than the `#[tauri::command]` wrappers (which need a live Tauri
    //! `AppHandle` to construct `State<'_, _>` from) or the real `vox-ml-cli`
    //! binary (which needs a trained checkpoint + GPU plugin — infeasible in
    //! a unit test sandbox).
    use super::*;
    use std::io::{Read, Write};
    use std::net::TcpListener;

    /// A long-running, harmless child process any dev machine has, standing
    /// in for the real `vox-ml-cli mens serve` process so `start_with` has a
    /// genuine OS process to hold and later kill.
    fn spawn_dummy_child() -> std::io::Result<Child> {
        #[cfg(unix)]
        {
            Command::new("sleep")
                .arg("60")
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .spawn()
        }
        #[cfg(windows)]
        {
            Command::new("cmd")
                .args(["/C", "timeout", "/T", "60", "/NOBREAK"])
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .spawn()
        }
    }

    /// Binds a real TCP listener on an ephemeral port and answers every
    /// request on a background thread with the exact `/health` body
    /// `vox_local_health_identifies_serve` requires
    /// (`{"service":"vox-ml-cli"}`) — the real contract `probe_vox_local_bases`
    /// checks, not a mocked function.
    fn spawn_fake_health_server() -> u16 {
        let listener = TcpListener::bind("127.0.0.1:0").expect("bind ephemeral port");
        let port = listener.local_addr().expect("local addr").port();
        std::thread::spawn(move || {
            for stream in listener.incoming() {
                let Ok(mut stream) = stream else { break };
                let mut buf = [0u8; 512];
                let _ = stream.read(&mut buf);
                let body = r#"{"status":"ok","service":"vox-ml-cli"}"#;
                let resp = format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                    body.len(),
                    body
                );
                let _ = stream.write_all(resp.as_bytes());
            }
        });
        port
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn start_spawns_a_real_child_and_reaches_ready() {
        let state = MensServeState::default();
        let port = spawn_fake_health_server();

        state
            .start_with(port, spawn_dummy_child)
            .await
            .expect("start_with should report ready once the health server answers");

        assert!(state.is_running(), "a spawned child must be held");
        assert_eq!(state.current_port(), Some(port));

        // Cleanup: stop, don't leak the dummy child past this test.
        assert!(state.stop());
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn start_refuses_a_second_spawn_while_one_is_running() {
        let state = MensServeState::default();
        let port = spawn_fake_health_server();
        state
            .start_with(port, spawn_dummy_child)
            .await
            .expect("first start should succeed");

        let second_port = spawn_fake_health_server();
        let result = state.start_with(second_port, spawn_dummy_child).await;
        assert!(
            result.is_err(),
            "starting again while already running must be refused, not spawn a second child"
        );

        assert!(state.stop());
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn stop_kills_the_held_child() {
        let state = MensServeState::default();
        let port = spawn_fake_health_server();
        state
            .start_with(port, spawn_dummy_child)
            .await
            .expect("start should succeed");
        assert!(state.is_running());

        let stopped = state.stop();
        assert!(
            stopped,
            "stop() must report that a child was actually stopped"
        );
        assert!(!state.is_running(), "the slot must be empty after stop()");

        // stop() is idempotent: nothing to stop the second time.
        assert!(!state.stop());
    }

    /// Reviewer finding: `shutdown_if_spawned` exists (mirroring
    /// `daemon.rs::PersistentDaemon::shutdown_if_spawned`) but was not
    /// originally wired into `main.rs`'s `RunEvent::Exit` handler, so a
    /// server started from the panel and left running would be orphaned when
    /// the GUI quit — precisely the failure mode this module's own doc
    /// comment warns about. `RunEvent::Exit`'s closure itself isn't
    /// unit-testable (it needs a live Tauri `AppHandle`, same as
    /// `daemon.rs`'s equivalent — that method has no wiring-level test
    /// either, only a method-level one below), so this tests at the same
    /// level `daemon.rs` does: the shutdown method's own behavior, called
    /// directly, proving a *running* child is actually killed by it (not
    /// just a no-op check, which wouldn't catch "never wired up").
    #[tokio::test(flavor = "multi_thread")]
    async fn shutdown_if_spawned_kills_a_running_child() {
        let state = MensServeState::default();
        let port = spawn_fake_health_server();
        state
            .start_with(port, spawn_dummy_child)
            .await
            .expect("start should succeed");
        assert!(state.is_running(), "precondition: a child must be held");

        state.shutdown_if_spawned();

        assert!(
            !state.is_running(),
            "shutdown_if_spawned must kill a held child, mirroring daemon.rs's exit policy"
        );
    }

    /// Mirrors `daemon.rs`'s `shutdown_if_spawned_is_noop_when_daemon_was_only_adopted`:
    /// calling shutdown with nothing running must not panic or error.
    #[test]
    fn shutdown_if_spawned_is_noop_when_nothing_is_running() {
        let state = MensServeState::default();
        assert!(!state.is_running());
        state.shutdown_if_spawned();
        assert!(!state.is_running());
    }

    #[test]
    fn build_serve_command_shape_matches_the_real_cli() {
        // Regression for the exact argv `vox-ml-cli mens serve` expects
        // (crates/vox-ml-cli/src/commands/mens/populi/action_populi_enum.rs's
        // `Serve` variant: `--model <path>` then `--port <n>`).
        let cmd = build_serve_command("/tmp/some-run-dir", 11435);
        let args: Vec<String> = cmd
            .get_args()
            .map(|a| a.to_string_lossy().to_string())
            .collect();
        assert_eq!(
            args,
            vec![
                "mens",
                "serve",
                "--model",
                "/tmp/some-run-dir",
                "--port",
                "11435"
            ]
        );
    }

    #[test]
    fn a_failed_root_receipt_hides_a_run_unless_retired_and_the_spoke_gate_passed() {
        use vox_orchestrator::catalog::gate_test_support::{real_root, stage_run, write_receipt};
        let tmp = tempfile::TempDir::new().expect("tempdir");
        let repo = tmp.path();
        let run = stage_run(repo, "v99-harness-v2-27b");
        let tracked = real_root()
            .join("contracts/reports/mens/v99-regate/qwen38_27b/v99_root_gate_receipt.json");
        let mut receipt: serde_json::Value =
            serde_json::from_str(&std::fs::read_to_string(tracked).unwrap()).unwrap();
        let pick = |receipt: &serde_json::Value| {
            std::fs::write(run.join("gate_receipt.json"), receipt.to_string()).unwrap();
            discover_best_local_model_dir_with_hf_cache(repo, None)
        };

        assert_eq!(pick(&receipt), None, "no spoke verdict, no waiver");
        for verdict in ["fail", "inconclusive"] {
            write_receipt(&run, &real_root(), verdict);
            assert_eq!(pick(&receipt), None, "spoke {verdict}");
        }
        write_receipt(&run, &real_root(), "pass");
        assert_eq!(
            pick(&receipt),
            Some(run.clone()),
            "retired policy, spoke passed: warn, keep"
        );
        receipt["policy"] = "mens/config/eval-gates-rust.v2.yaml".into();
        assert_eq!(pick(&receipt), None, "rust policy still blocks");
        receipt["policy"] = "mens/config/eval-gates-ladder.yaml".into();
        assert_eq!(
            pick(&receipt),
            None,
            "a failing ladder receipt still blocks"
        );
    }

    #[test]
    fn default_port_matches_the_ollama_conflict_alt_constant() {
        assert_eq!(default_port(), 11435);
    }

    #[test]
    fn discover_best_local_model_dir_prefers_passing_gate_runs_then_hf_base_then_adapter() {
        let tmp = tempfile::TempDir::new().expect("tempdir");
        let repo = tmp.path().join("repo");
        let hf = tmp.path().join("hf_hub");
        let runs = repo.join("mens").join("runs");
        std::fs::create_dir_all(&runs).unwrap();
        std::fs::create_dir_all(&hf).unwrap();

        assert_eq!(
            discover_best_local_model_dir_with_hf_cache(&repo, Some(&hf)),
            None
        );

        // Incomplete adapter run (missing adapter_manifest.json / tokenizer.json) must be skipped.
        let incomplete = runs.join("incomplete-run");
        std::fs::create_dir_all(&incomplete).unwrap();
        std::fs::write(
            incomplete.join("candle_qlora_adapter.safetensors"),
            b"partial",
        )
        .unwrap();
        assert_eq!(
            discover_best_local_model_dir_with_hf_cache(&repo, Some(&hf)),
            None
        );

        // Un-gated adapter run (no collateral_damage_report.json)
        let ungated = runs.join("qwen3.5-0.8b");
        std::fs::create_dir_all(&ungated).unwrap();
        std::fs::write(ungated.join("candle_qlora_adapter.safetensors"), b"adapter").unwrap();
        std::fs::write(ungated.join("adapter_manifest.json"), b"{}").unwrap();
        std::fs::write(ungated.join("tokenizer.json"), b"{}").unwrap();
        assert_eq!(
            discover_best_local_model_dir_with_hf_cache(&repo, Some(&hf)),
            Some(ungated.clone())
        );

        // Cached HF Qwen3.5-4B & Qwen3.5-2B base models: HF 2B beats un-gated adapter and 4B.
        let hf_4b = hf
            .join("models--Qwen--Qwen3.5-4B")
            .join("snapshots")
            .join("s4b");
        let hf_2b = hf
            .join("models--Qwen--Qwen3.5-2B")
            .join("snapshots")
            .join("s2b");
        std::fs::create_dir_all(&hf_4b).unwrap();
        std::fs::create_dir_all(&hf_2b).unwrap();
        std::fs::write(hf_4b.join("tokenizer.json"), b"{}").unwrap();
        std::fs::write(hf_4b.join("config.json"), b"{}").unwrap();
        std::fs::write(
            hf_4b.join("model.safetensors.index.json"),
            r#"{"weight_map":{"w":"model-00001-of-00001.safetensors"}}"#,
        )
        .unwrap();
        std::fs::write(hf_4b.join("model-00001-of-00001.safetensors"), b"shard").unwrap();
        std::fs::write(hf_2b.join("tokenizer.json"), b"{}").unwrap();
        std::fs::write(hf_2b.join("config.json"), b"{}").unwrap();
        std::fs::write(hf_2b.join("model.safetensors"), b"weights").unwrap();
        assert_eq!(
            discover_best_local_model_dir_with_hf_cache(&repo, Some(&hf)),
            Some(hf_2b.clone())
        );

        // Failed collateral run must be ignored.
        let failed = runs.join("qwen3.5-2b-bad");
        std::fs::create_dir_all(&failed).unwrap();
        std::fs::write(failed.join("candle_qlora_adapter.safetensors"), b"adapter").unwrap();
        std::fs::write(failed.join("adapter_manifest.json"), b"{}").unwrap();
        std::fs::write(failed.join("tokenizer.json"), b"{}").unwrap();
        std::fs::write(
            failed.join("collateral_damage_report.json"),
            r#"{"status":"fail"}"#,
        )
        .unwrap();
        assert_eq!(
            discover_best_local_model_dir_with_hf_cache(&repo, Some(&hf)),
            Some(hf_2b)
        );

        // Passing collateral gate run beats HF base models.
        let passing = runs.join("qwen3.5-2b");
        std::fs::create_dir_all(&passing).unwrap();
        std::fs::write(passing.join("candle_qlora_adapter.safetensors"), b"adapter").unwrap();
        std::fs::write(passing.join("adapter_manifest.json"), b"{}").unwrap();
        std::fs::write(passing.join("tokenizer.json"), b"{}").unwrap();
        std::fs::write(
            passing.join("collateral_damage_report.json"),
            r#"{"status":"pass"}"#,
        )
        .unwrap();
        assert_eq!(
            discover_best_local_model_dir_with_hf_cache(&repo, Some(&hf)),
            Some(passing)
        );
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn start_with_fails_fast_when_child_exits_immediately() {
        let state = MensServeState::default();
        let listener = TcpListener::bind("127.0.0.1:0").expect("bind ephemeral port");
        let dead_port = listener.local_addr().expect("local addr").port();
        drop(listener);

        let started = std::time::Instant::now();
        let err = state
            .start_with(dead_port, || {
                #[cfg(unix)]
                {
                    Command::new("true")
                        .stdout(Stdio::null())
                        .stderr(Stdio::null())
                        .spawn()
                }
                #[cfg(windows)]
                {
                    Command::new("cmd")
                        .args(["/C", "exit", "1"])
                        .stdout(Stdio::null())
                        .stderr(Stdio::null())
                        .spawn()
                }
            })
            .await
            .expect_err("exiting child must abort readiness wait");
        assert!(err.contains("exited before becoming ready"), "got: {err}");
        assert!(
            started.elapsed() < std::time::Duration::from_secs(5),
            "dead child must fail fast rather than waiting 60s (took {:?})",
            started.elapsed()
        );
        assert!(!state.is_running());
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn ensure_started_best_local_boots_discovered_model_and_reuses_running_child() {
        let tmp = tempfile::TempDir::new().expect("tempdir");
        let repo = tmp.path().join("repo");
        let hf = tmp.path().join("hf_hub");
        let run = repo.join("mens").join("runs").join("qwen3.5-2b");
        std::fs::create_dir_all(&run).unwrap();
        std::fs::create_dir_all(&hf).unwrap();
        std::fs::write(run.join("candle_qlora_adapter.safetensors"), b"adapter").unwrap();
        std::fs::write(run.join("adapter_manifest.json"), b"{}").unwrap();
        std::fs::write(run.join("tokenizer.json"), b"{}").unwrap();
        std::fs::write(
            run.join("collateral_damage_report.json"),
            r#"{"status":"pass"}"#,
        )
        .unwrap();

        let state = MensServeState::default();
        let port = spawn_fake_health_server();
        let spawn_count = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let count_a = spawn_count.clone();
        let started_port = state
            .ensure_started_best_local_with(&repo, Some(&hf), port, |model, _p| {
                assert_eq!(model, run.to_string_lossy());
                count_a.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
                spawn_dummy_child()
            })
            .await
            .expect("ensure_started_best_local_with should succeed");
        assert_eq!(started_port, Some(port));
        assert_eq!(spawn_count.load(std::sync::atomic::Ordering::SeqCst), 1);

        // Second call reuses the already-running child without spawning again.
        let count_b = spawn_count.clone();
        let reused_port = state
            .ensure_started_best_local_with(&repo, Some(&hf), port, |_, _| {
                count_b.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
                spawn_dummy_child()
            })
            .await
            .expect("reuse should succeed");
        assert_eq!(reused_port, Some(port));
        assert_eq!(spawn_count.load(std::sync::atomic::Ordering::SeqCst), 1);

        assert!(state.stop());
    }
}
