//! Single persistent TCP orchestrator daemon shared by the GUI.
//!
//! The GUI used to drive tool execution through an in-process `McpToolHost`
//! (its own `ServerState`) while HITL approvals and the status/event streams
//! talked to a *separate* daemon process spawned per `call_daemon`. Because a
//! one-shot stdio daemon is spawned per call, a parked dangerous-tool approval
//! gate and its later resolve could land in different processes.
//!
//! [`PersistentDaemon`] fixes this by ensuring exactly one long-lived TCP
//! daemon is reachable, so tool calls, approvals, and the live streams all hit
//! the same `ServerState`. On Axis exit, [`PersistentDaemon::shutdown_if_spawned`]
//! kills the child **only if this process spawned it**; adopted daemons are left
//! running for CLI / MCP reuse.

use std::process::Stdio;
use std::sync::atomic::{AtomicUsize, Ordering};

use super::process_util::quiet_command;

use tokio::sync::RwLock;
use vox_cli_core::daemon_ipc::process_supervision::{
    resolve_managed_binary_path, resolve_or_stage_daemon_with_version_hint,
};
use vox_config::timeouts::{D_5S, D_15S, D_100MS};
use vox_orchestrator::orch_daemon::OrchDaemonClient;

/// Deadline for the spawned daemon to become reachable via ping.
const DAEMON_CONNECT_TIMEOUT: std::time::Duration = D_15S;
/// Poll interval while waiting for the daemon to start.
const DAEMON_POLL_INTERVAL: std::time::Duration = D_100MS;
/// Interval for the background supervision task's liveness ping (T3.1).
/// A few seconds — frequent enough that a daemon death is noticed promptly,
/// not so aggressive it floods the daemon with pings.
pub const SUPERVISION_INTERVAL: std::time::Duration = D_5S;

/// Default loopback TCP address the GUI binds its orchestrator daemon to when
/// `VOX_ORCHESTRATOR_DAEMON_SOCKET` is not set to a TCP address.
const DEFAULT_DAEMON_ADDR: &str = "127.0.0.1:9745";

/// Environment variables forwarded from the GUI process to a spawned
/// `vox-orchestrator-d` child when present and non-blank.
pub(crate) const FORWARDED_DAEMON_ENV_KEYS: &[&str] = &[
    "VOX_SECRETS_VAULT_PATH",
    "OPENROUTER_API_KEY",
    "ANTHROPIC_API_KEY",
    "OPENAI_API_KEY",
    "GEMINI_API_KEY",
    "RUST_LOG",
    // ChatHop dogfood trail (Tier D); GUI may set VOX_DOGFOOD_TRACE_PATH.
    "VOX_DOGFOOD_TRACE_PATH",
    "RUST_MIN_STACK",
    // VoxLocal (`vox mens serve`) base URL — Metal e2e uses :11435.
    "VOX_LOCAL_ENDPOINT",
    // Active account & data-dir scoping (Phase 599).
    "VOX_ACCOUNT",
    "VOX_DATA_DIR",
    "VOX_HOME",
];

/// Well-known file the daemon writes its auth token to at startup (T0.2).
/// Mirrors `vox-orchestrator-d`'s `token_file_path()`.
fn token_file_path() -> std::path::PathBuf {
    vox_config::paths::dot_vox_user_dir()
        .join("run")
        .join("orchestrator-daemon.token")
}

/// Best-effort read of the well-known daemon token file; `None` if missing,
/// unreadable, or empty.
fn read_token_file() -> Option<String> {
    let contents = std::fs::read_to_string(token_file_path()).ok()?;
    let trimmed = contents.trim();
    if trimmed.is_empty() {
        None
    } else {
        Some(trimmed.to_string())
    }
}

fn read_daemon_stderr_tail(path: &std::path::Path) -> Option<String> {
    let contents = std::fs::read_to_string(path).ok()?;
    contents
        .lines()
        .rev()
        .map(str::trim)
        .find(|l| !l.is_empty() && !l.starts_with("at ") && !l.starts_with("0:"))
        .map(str::to_string)
}

fn allocate_ephemeral_loopback_addr() -> Option<String> {
    let listener = std::net::TcpListener::bind("127.0.0.1:0").ok()?;
    let addr = listener.local_addr().ok()?.to_string();
    drop(listener);
    Some(addr)
}

/// Tauri-managed holder for the one long-lived orchestrator daemon.
///
/// The resolved `(addr, token)` pair is cached in an [`RwLock`] rather than a
/// `OnceCell` (T3.1) so that a background supervision task — or any caller
/// that discovers the cached daemon has gone unreachable — can invalidate the
/// cache and force a fresh `ensure()` run (adopt-if-reachable, else
/// spawn-fresh) instead of returning a permanently stale address. The spawned
/// child (if we started one) is kept alive for the lifetime of the app so the
/// daemon is not reaped.
#[derive(Default)]
pub struct PersistentDaemon {
    resolved: RwLock<Option<(String, String)>>,
    child: std::sync::Mutex<Option<std::process::Child>>,
    /// In-flight orch tool_call count — refuse kill/respawn while > 0.
    in_flight: AtomicUsize,
    /// Serializes [`Self::reensure`] so concurrent `ensure`/`ensure_live`
    /// callers (e.g. the status stream, the event stream, and the
    /// supervisor's periodic tick all racing at once) cannot each spawn a
    /// competing `vox-orchestrator-d` process — mirrors the dedup guarantee
    /// `tokio::sync::OnceCell::get_or_try_init` gave the pre-T3.1 design.
    reensure_lock: tokio::sync::Mutex<()>,
    /// Last-detected mismatch between the daemon's self-reported version
    /// (from a ping response, or from `resolve_or_stage_daemon_with_version_hint`'s
    /// staged-binary hint) and this GUI binary's own version. `None` when no
    /// mismatch has been observed (matching versions, or unknown — see
    /// [`detect_version_mismatch`]'s doc on why "unknown" and "match" are not
    /// distinguished here).
    pub last_version_mismatch: tokio::sync::RwLock<Option<VersionMismatch>>,
    /// Most recent daemon resolution failure for observability/diagnostics.
    pub last_resolve_error: tokio::sync::RwLock<Option<String>>,
    /// Active harness lease id held by this GUI instance.
    pub lease_id: std::sync::Mutex<Option<String>>,
}

/// A confirmed daemon/GUI version mismatch, named (not a positional tuple) so
/// the wire format sent to the frontend is self-describing rather than
/// relying on both sides independently agreeing which array index is which
/// version. Serialized to `{ "daemonVersion": ..., "guiVersion": ... }` to
/// match the frontend's existing field naming.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct VersionMismatch {
    pub daemon_version: String,
    pub gui_version: String,
}

impl PersistentDaemon {
    /// Mark an in-flight orch RPC so respawn will not kill the child mid-call.
    pub fn begin_call(&self) {
        self.in_flight.fetch_add(1, Ordering::SeqCst);
    }

    /// Pair with [`Self::begin_call`]. Saturating — never wraps to `usize::MAX`.
    pub fn end_call(&self) {
        let _ = self
            .in_flight
            .fetch_update(Ordering::SeqCst, Ordering::SeqCst, |n| n.checked_sub(1));
    }

    fn refuse_kill_while_busy(&self) -> Result<(), String> {
        if self.in_flight.load(Ordering::SeqCst) > 0 {
            Err("refusing to kill orchestrator daemon while a tool_call is in flight".to_string())
        } else {
            Ok(())
        }
    }

    /// RAII: `begin_call` on construct, `end_call` on drop (panic-safe).
    pub fn in_flight_guard(&self) -> InFlightGuard<'_> {
        self.begin_call();
        InFlightGuard { daemon: self }
    }
}

/// Drops with [`PersistentDaemon::end_call`] so panics cannot stick `in_flight`.
pub struct InFlightGuard<'a> {
    daemon: &'a PersistentDaemon,
}

impl Drop for InFlightGuard<'_> {
    fn drop(&mut self) {
        self.daemon.end_call();
    }
}

impl PersistentDaemon {
    /// Ensure one long-lived TCP daemon is reachable; returns its address.
    ///
    /// Cached on success (subsequent calls reuse the address); failures are not
    /// cached, so a later call retries. If no daemon answers a ping, one is
    /// spawned and we poll until it is ready (or a ~15s deadline elapses).
    ///
    /// Auth (T0.2): reusing an already-running daemon requires a
    /// token-authenticated ping to actually succeed — a process that merely
    /// answers `orch.ping` unauthenticated is a port-squatter, not "our"
    /// daemon, and is never adopted. When spawning a fresh daemon, this
    /// generates a token, injects it into the child's environment, and stores
    /// it (retrieve via [`PersistentDaemon::token`] after `ensure()` resolves)
    /// so all subsequent calls from this `PersistentDaemon` are authenticated.
    ///
    /// T3.1: this now re-checks a cached address/token before trusting it —
    /// see [`Self::ensure_live`] doc for the supervised variant callers that
    /// need reconnection-on-death should prefer.
    // toestub-ignore(skeleton/untested-pub-api) — spawns/pings external vox-orchestrator-d process; covered by integration tests
    pub async fn ensure(&self) -> Result<String, String> {
        if let Some((addr, _token)) = self.resolved.read().await.clone() {
            return Ok(addr);
        }
        self.reensure().await
    }

    /// Like [`Self::ensure`], but first performs an authenticated liveness
    /// ping against any cached address (T3.1) and treats a failed ping as
    /// cache invalidation, forcing a full re-resolve (adopt-if-reachable else
    /// spawn-fresh) rather than returning the stale address. Callers on the
    /// hot path for reconnect loops (stream producers, the background
    /// supervisor) should use this instead of [`Self::ensure`] so a dead
    /// daemon is detected and replaced rather than silently returning a
    /// address nobody is listening on anymore.
    pub async fn ensure_live(&self) -> Result<String, String> {
        let cached = self.resolved.read().await.clone();
        if let Some((addr, token)) = cached.clone()
            && let Ok(resp) = OrchDaemonClient::with_token(addr.clone(), token)
                .ping()
                .await
        {
            *self.last_version_mismatch.write().await = detect_version_mismatch(&resp);
            *self.last_resolve_error.write().await = None;
            return Ok(addr);
        }
        // The cached entry (if any) failed its liveness ping — invalidate it
        // before calling `reensure` so its post-lock cache re-check does not
        // trust the same dead entry we just disproved.
        if cached.is_some() {
            *self.resolved.write().await = None;
        }
        self.reensure().await
    }

    /// Clear any cached `(addr, token)` and re-run the full ensure logic
    /// (adopt-if-reachable, else spawn-fresh). Used by [`Self::ensure_live`]
    /// when the cached daemon fails a liveness check, and by [`Self::ensure`]
    /// when nothing is cached yet.
    async fn reensure(&self) -> Result<String, String> {
        // Serialize concurrent re-resolves (see `reensure_lock`'s doc). Once
        // we hold the lock, re-check the cache: another caller may have
        // already re-resolved while we were waiting, in which case we can
        // return its result instead of spawning a second competing daemon.
        let _guard = self.reensure_lock.lock().await;
        if let Some((addr, _token)) = self.resolved.read().await.clone() {
            return Ok(addr);
        }

        let requested_profile = gui_requested_profile()?;

        let explicit_socket =
            vox_secrets::resolve_secret(vox_secrets::SecretId::VoxOrchestratorDaemonSocket)
                .expose()
                .filter(|s| s.contains(':'))
                .map(str::to_string);
        let mut addr = explicit_socket
            .clone()
            .unwrap_or_else(|| DEFAULT_DAEMON_ADDR.to_string());

        // A daemon is already running — only adopt it if a
        // token-authenticated ping actually succeeds. Reading the
        // token file and pinging with it rejects port-squatters: any
        // process that merely answers ping (but doesn't share our
        // token) is not adopted, and we fall through to spawning a
        // fresh daemon of our own.
        //
        // Axis Drive fail-closed: never adopt a foreign orch. Pre-existing
        // daemons were not spawned under VOX_GUI_DRIVE=1 and may lack the
        // forwarded vault path / cloud keys the Drive child injects.
        if !refuse_drive_foreign_adopt()
            && let Some(existing_token) = read_token_file()
            && let Ok(resp) = OrchDaemonClient::with_token(addr.clone(), existing_token.clone())
                .ping()
                .await
        {
            *self.last_version_mismatch.write().await = detect_version_mismatch(&resp);
            let role_ok = existing_daemon_is_adoptable_for_gui(&resp);
            let profile_ok =
                vox_cli_core::daemon_ipc::orchestrator_daemon_ensure::ping_profile_matches(
                    &resp,
                    &requested_profile,
                );
            if role_ok && profile_ok {
                *self.last_resolve_error.write().await = None;
                *self.resolved.write().await = Some((addr.clone(), existing_token));
                return Ok(addr);
            }
            if explicit_socket.is_some() {
                let err_msg = if !role_ok {
                    if resp.get("db_attached").and_then(|v| v.as_bool()) == Some(false) {
                        "existing vox-orchestrator-d booted without VoxDb attached (degraded); stop it and let the GUI spawn a fresh daemon".to_string()
                    } else {
                        "existing vox-orchestrator-d is not human-role; stop it and let the GUI spawn \
(or restart it with VOX_MCP_CALLER_ROLE=human)"
                            .to_string()
                    }
                } else {
                    vox_cli_core::daemon_ipc::orchestrator_daemon_ensure::profile_mismatch_error(
                        &resp,
                        &requested_profile,
                    )
                };
                *self.last_resolve_error.write().await = Some(err_msg.clone());
                return Err(err_msg);
            }
            tracing::warn!(
                target: "vox_gui::daemon",
                addr = %addr,
                role_ok,
                profile_ok,
                "existing vox-orchestrator-d on default socket is not adoptable; allocating dedicated GUI loopback port"
            );
        }

        // If `VOX_ORCHESTRATOR_DAEMON_SOCKET` was not explicitly pinned and the
        // default port (`127.0.0.1:9745`) is already bound by an unadoptable
        // listener (port-squatter, stale daemon with rotated token, or
        // `VOX_GUI_DRIVE=1` refusing foreign adopt), pick an ephemeral loopback
        // port so the spawned `vox-orchestrator-d` does not immediately fail
        // with `Address already in use (os error 48)`.
        if explicit_socket.is_none()
            && std::net::TcpListener::bind(&addr).is_err()
            && let Some(fallback_addr) = allocate_ephemeral_loopback_addr()
        {
            tracing::warn!(
                target: "vox_gui::daemon",
                occupied_addr = %addr,
                fallback_addr = %fallback_addr,
                "default daemon socket is already in use; spawning GUI vox-orchestrator-d on fallback loopback port"
            );
            addr = fallback_addr;
        }

        // Spawn a fresh daemon and keep the child alive.
        // Stage from target/ into ~/.vox/bin first so the running
        // daemon exe does not lock the target dir (os error 5 on rebuild).
        let home = vox_config::paths::user_home_dir();
        let bin_dir = home.join(".vox").join("bin");
        let target_sibling = std::env::current_exe()
            .ok()
            .and_then(|p| {
                p.parent().map(|d| {
                    let name = if cfg!(windows) {
                        "vox-orchestrator-d.exe"
                    } else {
                        "vox-orchestrator-d"
                    };
                    d.join(name)
                })
            })
            .unwrap_or_else(|| std::path::PathBuf::from("vox-orchestrator-d"));
        let (daemon_bin_result, version_hint) =
            resolve_or_stage_daemon_with_version_hint(&target_sibling, &bin_dir);
        let daemon_bin =
            daemon_bin_result.unwrap_or_else(|_| resolve_managed_binary_path("vox-orchestrator-d"));
        if let Some(daemon_version) = version_hint
            && daemon_version != env!("CARGO_PKG_VERSION")
        {
            *self.last_version_mismatch.write().await = Some(VersionMismatch {
                daemon_version,
                gui_version: env!("CARGO_PKG_VERSION").to_string(),
            });
        }

        // Generate a token ourselves and inject it into the child's
        // environment — this avoids a race with reading the token
        // file before the daemon has written it (the daemon still
        // writes the file too, for other clients to auto-resolve).
        let spawned_token = uuid::Uuid::new_v4().to_string();
        let mut cmd = quiet_command(daemon_bin);
        cmd.env("VOX_ORCHESTRATOR_DAEMON_SOCKET", &addr)
            .env("VOX_ORCHESTRATOR_DAEMON_TOKEN", &spawned_token)
            .env("VOX_MCP_CALLER_ROLE", "human")
            .env("VOX_PROFILE", &requested_profile)
            .stdin(Stdio::null())
            .stdout(Stdio::null());
        // Capture daemon stderr under ~/.vox/run so empty-frame tool_call
        // failures are diagnosable (spawn used to discard stderr entirely).
        let stderr_path = home
            .join(".vox")
            .join("run")
            .join("orchestrator-daemon.stderr.log");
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
        // Axis Drive injects cloud keys + vault path into the GUI process;
        // forward them so the orch child can resolve OpenRouter for sync chat.
        for key in FORWARDED_DAEMON_ENV_KEYS {
            if let Ok(v) = std::env::var(key)
                && !v.trim().is_empty()
            {
                cmd.env(key, v);
            }
        }
        // Default orch diagnostics when the parent did not set RUST_LOG.
        if std::env::var_os("RUST_LOG").is_none() {
            cmd.env("RUST_LOG", "info,vox_orchestrator_mcp=info");
        }
        // `vox_chat_message` futures are deep enough that the default ~2 MiB
        // tokio worker stack overflows (abort → empty TCP frame). Prior
        // Drive/Metal verify needed 32 MiB; set before the child creates its
        // runtime so RUST_MIN_STACK takes effect on worker threads.
        if std::env::var_os("RUST_MIN_STACK").is_none() {
            cmd.env("RUST_MIN_STACK", "33554432");
        }
        // Check in-flight *before* spawn so a refused respawn cannot orphan a child.
        self.refuse_kill_while_busy()?;
        let mut child = cmd.spawn().map_err(|e| {
            let msg = format!("failed to spawn vox-orchestrator-d: {e}");
            tracing::error!(target: "vox_gui::daemon", error = %msg);
            msg
        })?;
        // TOCTOU: a call may have started between the check and spawn.
        if let Err(e) = self.refuse_kill_while_busy() {
            let _ = child.kill();
            return Err(e);
        }
        // Hold the child slot only after a final busy check so we never kill
        // an adopted/previous daemon while a tool_call is in flight.
        if let Ok(mut slot) = self.child.lock() {
            if let Err(e) = self.refuse_kill_while_busy() {
                drop(slot);
                let _ = child.kill();
                return Err(e);
            }
            if let Some(mut old) = slot.replace(child) {
                let _ = old.kill();
            }
        }

        // Poll until the daemon answers an authenticated ping, the child exits
        // early, or the deadline elapses.
        let deadline = std::time::Instant::now() + DAEMON_CONNECT_TIMEOUT;
        while std::time::Instant::now() < deadline {
            if let Ok(resp) = OrchDaemonClient::with_token(addr.clone(), spawned_token.clone())
                .ping()
                .await
            {
                *self.last_version_mismatch.write().await = detect_version_mismatch(&resp);
                *self.last_resolve_error.write().await = None;
                *self.resolved.write().await = Some((addr.clone(), spawned_token));
                return Ok(addr);
            }
            let exited_status = if let Ok(mut slot) = self.child.lock()
                && let Some(ref mut spawned) = *slot
                && let Ok(Some(status)) = spawned.try_wait()
            {
                let _ = slot.take();
                Some(status)
            } else {
                None
            };
            if let Some(status) = exited_status {
                let tail = read_daemon_stderr_tail(&stderr_path)
                    .map(|t| format!(" ({t})"))
                    .unwrap_or_default();
                let err_msg = format!(
                    "vox-orchestrator-d exited early with {status} before becoming reachable at {addr}{tail}"
                );
                tracing::error!(
                    target: "vox_gui::daemon",
                    addr = %addr,
                    status = %status,
                    stderr_tail = %tail,
                    "spawned vox-orchestrator-d exited before answering ping"
                );
                *self.last_resolve_error.write().await = Some(err_msg.clone());
                return Err(err_msg);
            }
            tokio::time::sleep(DAEMON_POLL_INTERVAL).await;
        }

        if let Ok(mut slot) = self.child.lock()
            && let Some(mut spawned) = slot.take()
        {
            let _ = spawned.kill();
        }

        let tail = read_daemon_stderr_tail(&stderr_path)
            .map(|t| format!(" ({t})"))
            .unwrap_or_default();
        let err_msg =
            format!("vox-orchestrator-d did not become reachable at {addr} within 15s{tail}");
        *self.last_resolve_error.write().await = Some(err_msg.clone());
        Err(err_msg)
    }

    /// The daemon auth token resolved as a side effect of [`PersistentDaemon::ensure`]
    /// (or [`PersistentDaemon::ensure_live`]). Call one of those first; `None`
    /// if neither has yet succeeded.
    pub async fn token(&self) -> Option<String> {
        self.resolved.read().await.clone().map(|(_, token)| token)
    }

    /// Force the cache to be dropped and re-resolved on the next `ensure`/
    /// `ensure_live` call, without performing a liveness ping itself. Useful
    /// for callers that already know the cached daemon is gone (e.g. a
    /// stream that just observed its connection close) and want the next
    /// `ensure()` to re-resolve rather than pinging first.
    pub async fn invalidate(&self) {
        *self.resolved.write().await = None;
    }

    /// Restart the local orchestrator daemon after an active-account switch so the
    /// new process attaches to the newly active account's `VoxDb` and preferences.
    pub async fn restart_for_account_switch(&self) -> Result<String, String> {
        self.refuse_kill_while_busy()?;
        self.release_lease().await;
        self.shutdown_if_spawned();
        self.invalidate().await;
        self.ensure_live().await
    }

    /// Spawn a background task that periodically (every [`SUPERVISION_INTERVAL`])
    /// calls [`Self::ensure_live`] against `self`, so a daemon that dies
    /// mid-session is detected and replaced even if no GUI stream or command
    /// happens to touch the daemon in the meantime (T3.1). Intended to be
    /// spawned once from `main.rs`'s `.setup()` hook, alongside the existing
    /// stream-spawn calls.
    pub fn spawn_supervisor(self: std::sync::Arc<Self>) {
        let this = self.clone();
        tokio::spawn(async move {
            loop {
                tokio::time::sleep(SUPERVISION_INTERVAL).await;
                if let Err(e) = this.ensure_live().await {
                    tracing::debug!("orchestrator daemon supervision: {e}");
                }
                // Acquire or maintain lease heartbeat on startup and across daemon restarts
                let current_lease = this.lease_id.lock().ok().and_then(|g| g.clone());
                match current_lease {
                    Some(lid) => {
                        if this.heartbeat_lease(&lid).await != Ok(true) {
                            let _ = this.acquire_lease().await;
                        }
                    }
                    None => {
                        let _ = this.acquire_lease().await;
                    }
                }
            }
        });
    }

    /// Acquire a lease from the daemon if not already held.
    pub async fn acquire_lease(&self) -> Result<String, String> {
        let addr = self.ensure().await?;
        let token = self.token().await.unwrap_or_default();
        let client = OrchDaemonClient::with_token(addr, token);
        let pid = std::process::id();
        let res = client
            .call(
                "orch.lease.acquire",
                serde_json::json!({
                    "client_kind": "gui",
                    "pid": pid,
                    "ttl_secs": 30,
                }),
            )
            .await
            .map_err(|e| e.to_string())?;

        let id = res
            .get("lease_id")
            .and_then(|v| v.as_str())
            .ok_or_else(|| "missing lease_id in daemon response".to_string())?
            .to_string();

        if let Ok(mut slot) = self.lease_id.lock() {
            *slot = Some(id.clone());
        }
        Ok(id)
    }

    /// Send heartbeat for the active lease.
    pub async fn heartbeat_lease(&self, lease_id: &str) -> Result<bool, String> {
        let Some(addr) = self.resolved.read().await.as_ref().map(|(a, _)| a.clone()) else {
            return Ok(false);
        };
        let token = self.token().await.unwrap_or_default();
        let client = OrchDaemonClient::with_token(addr, token);
        let res = client
            .call(
                "orch.lease.heartbeat",
                serde_json::json!({ "lease_id": lease_id }),
            )
            .await
            .map_err(|e| e.to_string())?;
        Ok(res.get("ok").and_then(|v| v.as_bool()).unwrap_or(false))
    }

    /// Release active lease on daemon (called even when attached to adopted daemon).
    pub async fn release_lease(&self) {
        let lease_to_release = self.lease_id.lock().ok().and_then(|mut g| g.take());
        if let Some(lid) = lease_to_release
            && let Some((addr, token)) = self.resolved.read().await.clone()
        {
            let client = OrchDaemonClient::with_token(addr, token);
            let _ = client
                .call("orch.lease.release", serde_json::json!({ "lease_id": lid }))
                .await;
        }
    }

    /// On Axis exit: kill `vox-orchestrator-d` **only if this process spawned it**.
    ///
    /// Adopted daemons (pre-existing on the socket; `child` slot empty) are left
    /// running so CLI / `vox mcp` clients keep a shared daemon. Policy: kill-if-
    /// spawned (operator choice 2026-09-09).
    pub fn shutdown_if_spawned(&self) {
        // Release lease synchronously or on best-effort basis (even for adopted daemons)
        if let Some(lid) = self.lease_id.lock().ok().and_then(|mut g| g.take())
            && let Ok(guard) = self.resolved.try_read()
            && let Some((addr, token)) = guard.clone()
        {
            let client = OrchDaemonClient::with_token(addr, token);
            let _ = std::thread::spawn(move || {
                let rt = tokio::runtime::Builder::new_current_thread()
                    .enable_all()
                    .build();
                if let Ok(rt) = rt {
                    let _ = rt.block_on(
                        client.call("orch.lease.release", serde_json::json!({ "lease_id": lid })),
                    );
                }
            })
            .join();
        }

        // Avoid aborting an in-flight tool_call (empty TCP frame). Brief wait
        // only — Axis is exiting and must not hang forever.
        // drift-allow(timeout-literal,duplicate-numeric-literal): local wait/poll bound, not an HTTP request timeout; a shared constant needs a vox-config edge
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
        while self.in_flight.load(Ordering::SeqCst) > 0 && std::time::Instant::now() < deadline {
            // drift-allow(timeout-literal,duplicate-numeric-literal): local wait/poll bound, not an HTTP request timeout; a shared constant needs a vox-config edge
            std::thread::sleep(std::time::Duration::from_millis(50));
        }
        if self.in_flight.load(Ordering::SeqCst) > 0 {
            tracing::warn!(
                in_flight = self.in_flight.load(Ordering::SeqCst),
                "stopping Axis-spawned orch while tool_call still in flight"
            );
        }
        let Ok(mut slot) = self.child.lock() else {
            return;
        };
        if let Some(mut child) = slot.take() {
            tracing::info!(
                pid = child.id(),
                "stopping Axis-spawned vox-orchestrator-d on exit"
            );
            let _ = child.kill();
            let _ = child.wait();
        }
    }

    /// Whether this handle currently owns a Child it spawned (test/diagnostics).
    #[cfg(test)]
    pub fn holds_spawned_child(&self) -> bool {
        self.child.lock().map(|g| g.is_some()).unwrap_or(false)
    }
}

/// Returns whether the shared orchestrator daemon answers an authenticated ping
/// (adopting or spawning as needed). Used by Axis Drive to stamp `orch_fresh`.
#[tauri::command]
pub async fn orchestrator_daemon_ready(
    state: tauri::State<'_, std::sync::Arc<crate::remote::backend::BackendState>>,
) -> Result<bool, String> {
    Ok(match state.current().await {
        crate::remote::backend::Backend::Local(daemon) => daemon.ensure_live().await.is_ok(),
        crate::remote::backend::Backend::Remote(_) => true,
    })
}

/// Axis Drive must not adopt a foreign orch that predates this process's
/// forwarded vault path / cloud keys. Fail closed: skip adopt and spawn fresh
/// under `VOX_GUI_DRIVE=1` (e2e Step 0 stops a conflicting listener first).
fn refuse_drive_foreign_adopt() -> bool {
    std::env::var("VOX_GUI_DRIVE").ok().as_deref() == Some("1")
}

/// Returns the last-detected daemon/GUI version mismatch, if any (T2/Task 2).
/// `None` when versions match or no mismatch has been observed yet.
#[tauri::command]
pub async fn orchestrator_version_mismatch(
    state: tauri::State<'_, std::sync::Arc<crate::remote::backend::BackendState>>,
) -> Result<Option<VersionMismatch>, String> {
    Ok(match state.current().await {
        crate::remote::backend::Backend::Local(daemon) => {
            daemon.last_version_mismatch.read().await.clone()
        }
        // Remote major.minor is enforced at connect time (`version_mismatch`).
        crate::remote::backend::Backend::Remote(_) => None,
    })
}

/// Adopt only when ping proves the daemon was launched with a human MCP role
/// and did not degrade its `VoxDb` attachment (`db_attached == Some(false)`).
/// A missing `caller_role` (older daemon) fails closed.
pub fn existing_daemon_is_adoptable_for_gui(ping_response: &serde_json::Value) -> bool {
    let role_ok = ping_response
        .get("caller_role")
        .and_then(|v| v.as_str())
        .is_some_and(|s| s.eq_ignore_ascii_case("human"));
    let db_ok = ping_response.get("db_attached").and_then(|v| v.as_bool()) != Some(false);
    role_ok && db_ok
}

/// Capability profile Axis asks its local daemon to serve: `VOX_PROFILE` when set, else `dev`.
pub fn gui_requested_profile() -> Result<String, String> {
    vox_orchestrator_mcp::profiles::ActiveProfile::from_env()
        .map(|p| p.id_string())
        .map_err(|e| e.to_string())
}

/// Compares the daemon's self-reported `version` (from its ping response)
/// against this GUI binary's own compile-time version. Returns `None` when
/// they match (or the daemon's response is missing the field — an older
/// daemon binary pre-dating Task 1, treated as "unknown, don't warn" rather
/// than "mismatch", since we can't distinguish an old-but-compatible daemon
/// from a genuinely incompatible one without the field). Returns
/// `Some(VersionMismatch { .. })` on a confirmed mismatch.
pub fn detect_version_mismatch(ping_response: &serde_json::Value) -> Option<VersionMismatch> {
    let daemon_version = ping_response.get("version")?.as_str()?.to_string();
    let gui_version = env!("CARGO_PKG_VERSION").to_string();
    if daemon_version != gui_version {
        Some(VersionMismatch {
            daemon_version,
            gui_version,
        })
    } else {
        None
    }
}

#[cfg(test)]
mod version_mismatch_tests {
    use super::*;

    #[test]
    fn adopt_requires_human_caller_role() {
        assert!(!existing_daemon_is_adoptable_for_gui(&serde_json::json!({
            "ok": true,
            "version": env!("CARGO_PKG_VERSION")
        })));
        assert!(!existing_daemon_is_adoptable_for_gui(&serde_json::json!({
            "ok": true,
            "caller_role": "agent"
        })));
        assert!(existing_daemon_is_adoptable_for_gui(&serde_json::json!({
            "ok": true,
            "caller_role": "human"
        })));
        assert!(existing_daemon_is_adoptable_for_gui(&serde_json::json!({
            "ok": true,
            "caller_role": "HUMAN"
        })));
        assert!(existing_daemon_is_adoptable_for_gui(&serde_json::json!({
            "ok": true,
            "caller_role": "human",
            "db_attached": true
        })));
        assert!(!existing_daemon_is_adoptable_for_gui(&serde_json::json!({
            "ok": true,
            "caller_role": "human",
            "db_attached": false
        })));
    }

    #[test]
    fn gui_requested_profile_is_env_profile_or_dev() {
        let want = vox_orchestrator_mcp::profiles::ActiveProfile::from_env()
            .map(|p| p.id_string())
            .map_err(|e| e.to_string());
        assert_eq!(gui_requested_profile(), want);
    }

    #[test]
    fn no_mismatch_when_versions_match() {
        let resp = serde_json::json!({"ok": true, "version": env!("CARGO_PKG_VERSION")});
        assert_eq!(detect_version_mismatch(&resp), None);
    }

    #[test]
    fn mismatch_detected_when_versions_differ() {
        let resp = serde_json::json!({"ok": true, "version": "0.0.1-stale"});
        let result = detect_version_mismatch(&resp);
        assert_eq!(
            result,
            Some(VersionMismatch {
                daemon_version: "0.0.1-stale".to_string(),
                gui_version: env!("CARGO_PKG_VERSION").to_string(),
            })
        );
    }

    #[test]
    fn no_mismatch_reported_when_version_field_missing() {
        let resp = serde_json::json!({"ok": true});
        assert_eq!(detect_version_mismatch(&resp), None);
    }

    #[test]
    fn drive_foreign_adopt_refused_when_drive_env_set() {
        let prev = std::env::var_os("VOX_GUI_DRIVE");
        unsafe {
            std::env::remove_var("VOX_GUI_DRIVE");
        }
        assert!(!refuse_drive_foreign_adopt());
        unsafe {
            std::env::set_var("VOX_GUI_DRIVE", "1");
        }
        assert!(refuse_drive_foreign_adopt());
        unsafe {
            match prev {
                Some(v) => std::env::set_var("VOX_GUI_DRIVE", v),
                None => std::env::remove_var("VOX_GUI_DRIVE"),
            }
        }
    }

    #[tokio::test]
    async fn cached_mismatch_field_clears_on_a_later_matching_ping() {
        // Reproduces the exact assignment used at every ping-response call site
        // in `PersistentDaemon::ensure_live`/`reensure`: the cached field must be
        // unconditionally overwritten with the fresh detection result (not only
        // written on `Some`), so a later matching ping clears a stale mismatch.
        let cached = tokio::sync::RwLock::new(None::<VersionMismatch>);

        let stale_resp = serde_json::json!({"ok": true, "version": "0.0.1-stale"});
        *cached.write().await = detect_version_mismatch(&stale_resp);
        assert!(cached.read().await.is_some(), "mismatch should be cached");

        let matching_resp = serde_json::json!({"ok": true, "version": env!("CARGO_PKG_VERSION")});
        *cached.write().await = detect_version_mismatch(&matching_resp);
        assert_eq!(
            *cached.read().await,
            None,
            "a later matching ping must clear the cached mismatch"
        );
    }

    #[test]
    fn version_mismatch_serializes_to_camel_case_named_fields() {
        let mismatch = VersionMismatch {
            daemon_version: "0.5.9".to_string(),
            // drift-allow(version-string): fixture version, independent of the workspace version
            gui_version: "0.6.0".to_string(),
        };
        let json = serde_json::to_value(&mismatch).unwrap();
        assert_eq!(
            json,
            serde_json::json!({"daemonVersion": "0.5.9", "guiVersion": "0.6.0"})
        );
    }

    #[test]
    fn forwarded_daemon_env_keys_includes_vox_home() {
        assert!(FORWARDED_DAEMON_ENV_KEYS.contains(&"VOX_HOME"));
    }
}

#[cfg(test)]
mod tests {
    //! T3.1 RED tests: `PersistentDaemon`'s liveness re-check must genuinely
    //! detect a dead daemon and re-resolve rather than returning a stale
    //! cached address forever.
    //!
    //! These tests exercise the *cache-invalidation and re-resolve* logic
    //! directly (bind a real in-process `vox-orchestrator-d` TCP listener via
    //! `orch_daemon::serve_listener_with_extra`, no external process spawn —
    //! matching `crates/vox-orchestrator/tests/orchestrator_daemon_tcp.rs`'s
    //! pattern) rather than spawning the real `vox-orchestrator-d` binary,
    //! which isn't available/practical in a unit-test sandbox. A dedicated
    //! `#[tokio::test(flavor = "multi_thread")]` per test avoids cross-test
    //! interference since each test binds its own ephemeral port and mutates
    //! only its own `PersistentDaemon` instance (no shared process-global
    //! env-var state is required by these tests: `ensure_live`/`reensure`'s
    //! liveness re-check path is driven purely from the cached `(addr, token)`
    //! pair, not from re-reading `VOX_ORCHESTRATOR_DAEMON_SOCKET`).
    use super::*;
    use std::sync::Arc;
    use tokio::net::TcpListener;
    use vox_orchestrator::{Orchestrator, OrchestratorConfig, orch_daemon};

    /// Bind a fresh in-process orchestrator daemon on an ephemeral port with
    /// the given `token`; returns `(addr, join_handle)`. Aborting the handle
    /// simulates the daemon process dying (connection refused thereafter).
    async fn spawn_test_daemon(token: &str) -> (String, tokio::task::JoinHandle<()>) {
        let orch = Arc::new(Orchestrator::new(OrchestratorConfig::for_testing()));
        let listener = TcpListener::bind("127.0.0.1:0").await.expect("bind");
        let addr = listener.local_addr().expect("local addr").to_string();
        let bind_label = addr.clone();
        let tok: Arc<str> = Arc::from(token);
        let handle = tokio::spawn(async move {
            let _ = orch_daemon::serve_listener_with_extra(
                listener,
                bind_label,
                "t3-1-test-repo".to_string(),
                orch,
                None,
                Some(tok),
            )
            .await;
        });

        // Wait for readiness via authenticated ping (mirrors
        // orchestrator_daemon_tcp.rs's wait_until_async pattern).
        let deadline = std::time::Instant::now() + D_15S;
        while std::time::Instant::now() < deadline {
            if OrchDaemonClient::with_token(addr.clone(), token.to_string())
                .ping()
                .await
                .is_ok()
            {
                break;
            }
            tokio::time::sleep(D_100MS).await;
        }
        (addr, handle)
    }

    /// `ensure_live()` on a freshly-cached, live daemon must return the same
    /// address without disturbing the cache (the happy path — no false
    /// invalidation of a daemon that is actually still up).
    #[tokio::test(flavor = "multi_thread")]
    async fn ensure_live_reuses_cache_when_daemon_still_reachable() {
        let (addr, _daemon_handle) = spawn_test_daemon("tok-alive").await;

        let pd = PersistentDaemon::default();
        *pd.resolved.write().await = Some((addr.clone(), "tok-alive".to_string()));

        let resolved = pd.ensure_live().await.expect("ensure_live");
        assert_eq!(
            resolved, addr,
            "ensure_live must reuse the still-live cached address"
        );
    }

    /// Core T3.1 regression: once the cached daemon goes unreachable (process
    /// killed / connection refused), `ensure_live()` must NOT keep returning
    /// the stale cached address — it must detect the failure and clear the
    /// cache so a subsequent full `reensure()` can adopt or spawn a
    /// replacement, rather than silently handing back a dead address forever
    /// (the bug this task fixes: the old `OnceCell` cached the address
    /// permanently after first success).
    #[tokio::test(flavor = "multi_thread")]
    async fn ensure_live_detects_dead_daemon_and_invalidates_cache() {
        let (addr, daemon_handle) = spawn_test_daemon("tok-dying").await;

        // `reensure()`'s fallback path reads `VOX_ORCHESTRATOR_DAEMON_SOCKET`
        // (defaulting to port 9745) to decide where to adopt-or-spawn. Pin it
        // to this test's own (now-dying) ephemeral address so the assertions
        // below aren't polluted by a real `vox-orchestrator-d` that may
        // already be running on the developer's machine at the default port
        // — without this, `reensure` would legitimately adopt that unrelated
        // live daemon and the "must fail to reconnect" assertion would be
        // testing the wrong thing.
        // SAFETY: single-threaded w.r.t. this env var within this test's
        // lifetime; `--test-threads=1` or per-test isolation is required for
        // other tests reading/writing the same var to not race this one.
        unsafe {
            std::env::set_var("VOX_ORCHESTRATOR_DAEMON_SOCKET", &addr);
        }

        let pd = PersistentDaemon::default();
        *pd.resolved.write().await = Some((addr.clone(), "tok-dying".to_string()));

        // Simulate the daemon process dying: abort the listener task (Rust
        // JoinHandle::abort — matches the plan's "process-kill uses the Rust
        // Child::kill path, not shell" constraint in spirit; here the
        // in-process equivalent since this test doesn't spawn a real child
        // process).
        daemon_handle.abort();
        // Give the OS a moment to actually tear down the listening socket.
        let deadline = std::time::Instant::now() + D_15S;
        loop {
            if OrchDaemonClient::with_token(addr.clone(), "tok-dying".to_string())
                .ping()
                .await
                .is_err()
            {
                break;
            }
            if std::time::Instant::now() >= deadline {
                panic!("test daemon did not actually go unreachable after abort()");
            }
            tokio::time::sleep(D_20MS).await;
        }

        // Re-occupy the now-freed port with a listener that accepts
        // connections but never replies, so any ping against it times out /
        // gets a connection-reset rather than a valid response — and, load
        // bearing for *not spawning a real daemon process from this unit
        // test*: with the port held, `reensure`'s spawn-fresh fallback's
        // `vox-orchestrator-d` child fails to bind and exits immediately,
        // so `reensure` fails fast via its own poll-timeout instead of
        // successfully starting (and orphaning) a real daemon process.
        let blocker = TcpListener::bind(&addr).await.expect("reclaim port");
        let _blocker_task = tokio::spawn(async move {
            loop {
                if blocker.accept().await.is_err() {
                    break;
                }
                // Accept and immediately drop the connection without
                // replying — never a valid `orch.ping` response.
            }
        });

        // No replacement daemon is reachable at this address (nothing else is
        // listening with our token), so `ensure_live` must fail to
        // *reconnect* — but the important assertion is that it does NOT
        // report success with the stale address, and it must have cleared
        // the cache rather than leaving the dead entry in place for a future
        // caller to trust.
        let result = pd.ensure_live().await;
        unsafe {
            std::env::remove_var("VOX_ORCHESTRATOR_DAEMON_SOCKET");
        }
        assert!(
            result.is_err(),
            "ensure_live must not report success once the cached daemon is unreachable \
             and nothing else is listening at its address"
        );
        assert!(
            pd.resolved.read().await.is_none(),
            "ensure_live must clear the stale cache entry on liveness-check failure, \
             not leave the dead (addr, token) pair cached for future callers"
        );
    }

    /// `invalidate()` unconditionally drops the cache so the next `ensure()`
    /// re-resolves, without itself performing a network ping.
    #[tokio::test(flavor = "multi_thread")]
    async fn invalidate_clears_cache_without_pinging() {
        let pd = PersistentDaemon::default();
        *pd.resolved.write().await = Some(("127.0.0.1:1".to_string(), "tok".to_string()));
        pd.invalidate().await;
        assert!(pd.resolved.read().await.is_none());
    }

    #[test]
    fn shutdown_if_spawned_is_noop_when_daemon_was_only_adopted() {
        let pd = PersistentDaemon::default();
        assert!(!pd.holds_spawned_child());
        pd.shutdown_if_spawned();
        assert!(!pd.holds_spawned_child());
    }

    #[test]
    fn refuse_kill_while_busy_when_in_flight() {
        let pd = PersistentDaemon::default();
        assert!(pd.refuse_kill_while_busy().is_ok());
        pd.begin_call();
        assert!(pd.refuse_kill_while_busy().is_err());
        pd.end_call();
        assert!(pd.refuse_kill_while_busy().is_ok());
    }

    #[test]
    fn end_call_does_not_underflow_in_flight() {
        let pd = PersistentDaemon::default();
        pd.end_call();
        pd.end_call();
        assert_eq!(pd.in_flight.load(Ordering::SeqCst), 0);
        assert!(pd.refuse_kill_while_busy().is_ok());
    }

    #[test]
    fn allocate_ephemeral_loopback_addr_returns_valid_non_zero_port() {
        let addr = allocate_ephemeral_loopback_addr().expect("ephemeral loopback addr");
        assert!(addr.starts_with("127.0.0.1:"), "unexpected addr: {addr}");
        let port: u16 = addr
            .strip_prefix("127.0.0.1:")
            .unwrap()
            .parse()
            .expect("valid port");
        assert!(port > 0);
    }

    #[test]
    fn read_daemon_stderr_tail_truncates_and_trims() {
        let tmp = tempfile::NamedTempFile::new().expect("temp file");
        let stderr_log = "2026-10-14 INFO starting\n  Error: Address already in use (os error 48)  \n  0: std::backtrace::Backtrace::create\n  at crates/vox-orchestrator-d/src/bin/vox_orchestrator_d.rs:101\n\n";
        std::fs::write(tmp.path(), stderr_log).expect("write stderr");
        let tail = read_daemon_stderr_tail(tmp.path()).expect("stderr tail");
        assert_eq!(tail, "Error: Address already in use (os error 48)");
    }

    #[tokio::test]
    async fn last_resolve_error_records_and_clears_failure_reason() {
        let pd = PersistentDaemon::default();
        assert_eq!(*pd.last_resolve_error.read().await, None);
        *pd.last_resolve_error.write().await = Some("spawn timeout on 127.0.0.1:9745".to_string());
        assert_eq!(
            pd.last_resolve_error.read().await.as_deref(),
            Some("spawn timeout on 127.0.0.1:9745")
        );
        *pd.last_resolve_error.write().await = None;
        assert_eq!(*pd.last_resolve_error.read().await, None);
    }

    #[tokio::test]
    async fn restart_for_account_switch_refuses_while_busy_and_invalidates_when_idle() {
        let pd = PersistentDaemon::default();
        *pd.resolved.write().await = Some(("127.0.0.1:9999".to_string(), "tok-old".to_string()));

        // Busy guard refuses restart and preserves cached (addr, token).
        let guard = pd.in_flight_guard();
        let err = pd.restart_for_account_switch().await.unwrap_err();
        assert!(
            err.contains("in flight"),
            "unexpected busy error message: {err}"
        );
        assert_eq!(pd.token().await.as_deref(), Some("tok-old"));
        drop(guard);

        // Once idle, shutdown + invalidate drops cached daemon coordinates.
        pd.shutdown_if_spawned();
        pd.invalidate().await;
        assert_eq!(pd.token().await, None);
    }

    const D_20MS: std::time::Duration = std::time::Duration::from_millis(20);
}
