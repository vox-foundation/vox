//! Shared "ensure a running, authenticated `vox-orchestrator-d`" helper.
//!
//! T2.2: extracted from `vox-gui`'s `PersistentDaemon`
//! (`crates/vox-gui/src/commands/daemon.rs`) so non-GUI clients — the `vox
//! mcp` stdio server, and (per T2.3) `vox-cli`'s own daemon-routed commands —
//! can reach the *same* single shared orchestrator daemon the GUI talks to,
//! rather than each booting a private `ServerState`. `vox-gui`'s
//! `PersistentDaemon` is NOT reused directly here (it's a Tauri-specific type
//! with a `tauri::State`-managed lifetime) — this is a logically equivalent,
//! standalone implementation. Consolidating `PersistentDaemon` to wrap this
//! helper is a worthwhile follow-up but out of scope for T2.2 (see
//! docs/src/architecture/vox-axis-harness-reliability-spec-plan-2026-07-02.md).
//!
//! Ping-first: an already-running daemon is adopted only if a
//! token-authenticated ping succeeds (rejects port-squatters). Otherwise a
//! fresh `vox-orchestrator-d` is spawned (staged into `~/.vox/bin` first, so
//! the running daemon never locks a `target/` build dir), given a freshly
//! generated token via `VOX_ORCHESTRATOR_DAEMON_TOKEN`, and polled for
//! readiness until `DAEMON_CONNECT_TIMEOUT` passes or it exits.

use std::process::Stdio;
use std::sync::Mutex;

use tokio::sync::OnceCell;
use vox_config::timeouts::{D_60S, D_100MS};
use vox_orchestrator::orch_daemon::OrchDaemonClient;

use super::process_supervision::{resolve_managed_binary_path, resolve_or_stage_daemon};

/// Deadline for the spawned daemon to become reachable via ping; the desktop
/// app uses it too. A new program's first launch can take tens of seconds (an
/// Intel build on Apple Silicon is translated first). A daemon that exits is
/// reported at once, without waiting for this.
pub const DAEMON_CONNECT_TIMEOUT: std::time::Duration = D_60S;
/// Poll interval while waiting for the daemon to start.
const DAEMON_POLL_INTERVAL: std::time::Duration = D_100MS;

/// Default loopback TCP address `vox-orchestrator-d` binds to when
/// `VOX_ORCHESTRATOR_DAEMON_SOCKET` is not set to a TCP address.
const DEFAULT_DAEMON_ADDR: &str = "127.0.0.1:9745";

/// Well-known file the daemon writes its auth token to at startup (T0.2).
fn token_file_path() -> std::path::PathBuf {
    vox_config::paths::user_home_dir()
        .join(".vox")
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

/// Spawn helper mirroring `vox-gui`'s `process_util::quiet_command` — sets
/// `CREATE_NO_WINDOW` on Windows so spawning `vox-orchestrator-d` from a
/// console-attached process (e.g. `vox mcp` run under an MCP client that
/// hides the console) never flashes an extra window.
fn quiet_command(program: impl AsRef<std::ffi::OsStr>) -> std::process::Command {
    // `mut` is only exercised by the cfg(windows) block below; without the
    // cfg_attr, non-Windows clippy fails the -D warnings gate on unused_mut.
    #[cfg_attr(not(windows), allow(unused_mut))]
    let mut cmd = std::process::Command::new(program);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
    cmd
}

/// Ensures exactly one long-lived TCP `vox-orchestrator-d` is reachable,
/// spawning it if absent. Logically equivalent to `vox-gui`'s
/// `PersistentDaemon`, but usable from any process (no Tauri dependency).
///
/// Cheap to construct — typically held as a `once_cell`/`static`/long-lived
/// field by the caller so `ensure()`'s address/token cache is reused across
/// calls within one process.
#[derive(Default)]
pub struct OrchestratorDaemonEnsure {
    addr: OnceCell<String>,
    token: OnceCell<String>,
    child: Mutex<Option<std::process::Child>>,
    /// Canonical capability-profile id to adopt/spawn; empty means `dev`.
    profile: String,
}

impl OrchestratorDaemonEnsure {
    /// Ensure helper that only adopts (or spawns) a daemon serving `profile_id`
    /// (`ActiveProfile::id_string()`; empty ⇒ `dev`).
    pub fn for_profile(profile_id: impl Into<String>) -> Self {
        Self {
            profile: profile_id.into(),
            ..Default::default()
        }
    }

    fn requested_profile(&self) -> &str {
        if self.profile.trim().is_empty() {
            "dev"
        } else {
            self.profile.trim()
        }
    }

    /// Ensure one long-lived TCP daemon is reachable; returns its address.
    ///
    /// Cached on success (subsequent calls reuse the address); failures are
    /// not cached, so a later call retries. If no daemon answers an
    /// authenticated ping, one is spawned and this polls until it is ready
    /// (or `DAEMON_CONNECT_TIMEOUT` passes, or the daemon exits).
    #[inline(never)]
    pub async fn ensure(&self) -> Result<String, String> {
        self.addr
            .get_or_try_init(|| async {
                let addr = match vox_secrets::resolve_secret(
                    vox_secrets::SecretId::VoxOrchestratorDaemonSocket,
                )
                .expose()
                {
                    Some(s) if s.contains(':') => s.to_string(),
                    _ => DEFAULT_DAEMON_ADDR.to_string(),
                };

                // A daemon may already be running — only adopt it if a
                // token-authenticated ping actually succeeds. This rejects
                // port-squatters: any process that merely answers ping (but
                // doesn't share our token) is not adopted.
                if let Some(existing_token) = read_token_file()
                    && let Ok(resp) =
                        OrchDaemonClient::with_token(addr.clone(), existing_token.clone())
                            .ping()
                            .await
                {
                    if !ping_profile_matches(&resp, self.requested_profile()) {
                        return Err(profile_mismatch_error(&resp, self.requested_profile()));
                    }
                    let _ = self.token.set(existing_token);
                    return Ok(addr);
                }

                // Spawn a fresh daemon and keep the child alive. Stage from
                // target/ into ~/.vox/bin first so the running daemon exe
                // does not lock the target dir (os error 5 on rebuild).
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
                let daemon_bin = resolve_or_stage_daemon(&target_sibling, &bin_dir)
                    .unwrap_or_else(|_| resolve_managed_binary_path("vox-orchestrator-d"));

                // Generate a token ourselves and inject it into the child's
                // environment — avoids a race with reading the token file
                // before the daemon has written it (the daemon still writes
                // the file too, for other clients to auto-resolve).
                let spawned_token = uuid::Uuid::new_v4().to_string();
                let child = quiet_command(daemon_bin)
                    .env("VOX_ORCHESTRATOR_DAEMON_SOCKET", &addr)
                    .env("VOX_ORCHESTRATOR_DAEMON_TOKEN", &spawned_token)
                    .env("VOX_PROFILE", self.requested_profile())
                    .stdin(Stdio::null())
                    .stdout(Stdio::null())
                    .stderr(Stdio::null())
                    .spawn()
                    .map_err(|e| format!("failed to spawn vox-orchestrator-d: {e}"))?;
                if let Ok(mut slot) = self.child.lock()
                    && let Some(mut old) = slot.replace(child)
                {
                    let _ = old.kill();
                }

                wait_until_reachable(&self.child, &addr, &spawned_token, DAEMON_CONNECT_TIMEOUT)
                    .await?;
                let _ = self.token.set(spawned_token);
                Ok(addr)
            })
            .await
            .cloned()
    }

    /// The daemon auth token resolved as a side effect of
    /// [`OrchestratorDaemonEnsure::ensure`]. Call `ensure()` first; `None` if
    /// `ensure()` has not yet succeeded.
    pub async fn token(&self) -> Option<String> {
        self.token.get().cloned()
    }

    /// Build an [`OrchDaemonClient`] for `addr`, using the resolved token if
    /// available (falling back to the client's own best-effort token-file
    /// read otherwise). Convenience wrapper around `ensure()` + `token()`.
    #[inline(never)]
    pub async fn client(&self) -> Result<OrchDaemonClient, String> {
        let addr = self.ensure().await?;
        Ok(match self.token().await {
            Some(token) => OrchDaemonClient::with_token(addr, token),
            None => OrchDaemonClient::new(addr),
        })
    }
}

/// Poll until the spawned daemon in `child` answers an authenticated ping, it
/// exits, or `timeout` passes. On timeout the child is stopped.
async fn wait_until_reachable(
    child: &Mutex<Option<std::process::Child>>,
    addr: &str,
    token: &str,
    timeout: std::time::Duration,
) -> Result<(), String> {
    let deadline = std::time::Instant::now() + timeout;
    while std::time::Instant::now() < deadline {
        if OrchDaemonClient::with_token(addr.to_string(), token.to_string())
            .ping()
            .await
            .is_ok()
        {
            return Ok(());
        }
        if let Ok(mut slot) = child.lock()
            && let Some(spawned) = slot.as_mut()
            && let Ok(Some(status)) = spawned.try_wait()
        {
            let _ = slot.take();
            return Err(format!(
                "vox-orchestrator-d exited with {status} before becoming reachable at {addr}"
            ));
        }
        tokio::time::sleep(DAEMON_POLL_INTERVAL).await;
    }

    if let Ok(mut slot) = child.lock()
        && let Some(mut spawned) = slot.take()
    {
        let _ = spawned.kill();
    }

    Err(format!(
        "vox-orchestrator-d did not become reachable at {addr} within {}s",
        timeout.as_secs()
    ))
}

/// Best-effort check for an **already-running** `vox-orchestrator-d`, without
/// spawning one. `None` if no daemon answers a token-authenticated ping at
/// the configured/default address.
///
/// Unlike [`OrchestratorDaemonEnsure::ensure`], this never spawns a fresh
/// daemon. Some callers (`vox rollback`) need the *specific* daemon instance
/// whose in-memory operation log holds the thing to act on — a freshly
/// spawned daemon would have an empty log, so silently starting one there
/// would be worse than useless (and every stdio-mode spawn from
/// `vox-orchestrator-d`'s own `main()` used to unconditionally rewrite the
/// shared `orchestrator-daemon.token` file, which could rotate the token out
/// from under an unrelated long-lived TCP daemon a GUI session was using —
/// see `crates/vox-orchestrator-d/src/bin/vox_orchestrator_d.rs`).
fn ping_profile(ping: &serde_json::Value) -> &str {
    ping.get("profile")
        .and_then(|v| v.as_str())
        .unwrap_or("dev")
}

/// True when the daemon's ping reports `requested` (canonical id string; empty means `dev`).
/// A daemon predating capability profiles reports none and counts as `dev`.
pub fn ping_profile_matches(ping: &serde_json::Value, requested: &str) -> bool {
    let requested = if requested.trim().is_empty() {
        "dev"
    } else {
        requested.trim()
    };
    ping_profile(ping) == requested
}

pub fn profile_mismatch_error(ping: &serde_json::Value, requested: &str) -> String {
    format!(
        "profile_mismatch: the running vox-orchestrator-d serves profile `{}`, but `{requested}` was requested; stop that daemon or request `--profile {}`",
        ping_profile(ping),
        ping_profile(ping)
    )
}

#[inline(never)]
pub async fn ping_existing_daemon() -> Option<OrchDaemonClient> {
    let addr = match std::env::var("VOX_ORCHESTRATOR_DAEMON_SOCKET") {
        Ok(s) if s.contains(':') => s,
        _ => DEFAULT_DAEMON_ADDR.to_string(),
    };
    let token = read_token_file()?;
    let client = OrchDaemonClient::with_token(addr, token);
    client.ping().await.ok()?;
    Some(client)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Smoke test: constructing the helper and reading its (unset) token
    /// before `ensure()` is called must not panic.
    #[test]
    fn ping_profile_matches_treats_missing_as_dev() {
        let old = serde_json::json!({"ok": true});
        assert!(ping_profile_matches(&old, "dev"));
        assert!(ping_profile_matches(&old, ""));
        assert!(!ping_profile_matches(&old, "models"));
        let models = serde_json::json!({"ok": true, "profile": "knowledge,models"});
        assert!(ping_profile_matches(&models, "knowledge,models"));
        assert!(!ping_profile_matches(&models, "dev"));
    }

    #[test]
    fn profile_mismatch_error_names_both_profiles() {
        let msg = profile_mismatch_error(&serde_json::json!({"profile": "mesh"}), "models");
        assert!(msg.starts_with("profile_mismatch:"), "{msg}");
        assert!(msg.contains("`mesh`") && msg.contains("`models`"), "{msg}");
    }

    #[test]
    fn for_profile_defaults_empty_to_dev() {
        assert_eq!(
            OrchestratorDaemonEnsure::for_profile("").requested_profile(),
            "dev"
        );
        assert_eq!(
            OrchestratorDaemonEnsure::default().requested_profile(),
            "dev"
        );
        assert_eq!(
            OrchestratorDaemonEnsure::for_profile("models").requested_profile(),
            "models"
        );
    }

    #[tokio::test]
    async fn a_daemon_that_exits_is_reported_without_waiting_out_the_limit() {
        // Any program that ends by itself; this test binary is one everywhere.
        let exits = std::process::Command::new(std::env::current_exe().unwrap())
            .arg("--list")
            .stdout(Stdio::null())
            .spawn()
            .unwrap();
        let child = Mutex::new(Some(exits));
        let limit = std::time::Duration::from_secs(20);

        let err = wait_until_reachable(&child, "127.0.0.1:1", "token", limit)
            .await
            .unwrap_err();

        assert!(err.contains("exited"), "{err}");
    }

    #[tokio::test]
    async fn token_is_none_before_ensure() {
        let ensure = OrchestratorDaemonEnsure::default();
        assert_eq!(ensure.token().await, None);
    }

    /// RED test for the rollback-daemon-token fix: `ping_existing_daemon`
    /// must NOT spawn anything, and must return `None` when nothing answers
    /// at the configured address — even though a token file is present.
    /// Points at an address nothing binds (`127.0.0.1:1`, a privileged port)
    /// so the connection fails fast without relying on HOME isolation.
    #[tokio::test]
    #[serial_test::serial(orchestrator_daemon_socket_env)]
    async fn ping_existing_daemon_is_none_when_nothing_listens() {
        // SAFETY: serialized via `#[serial_test::serial]` on every test that
        // mutates this env var.
        #[allow(unsafe_code)]
        unsafe {
            std::env::set_var("VOX_ORCHESTRATOR_DAEMON_SOCKET", "127.0.0.1:1");
        }

        let result = ping_existing_daemon().await;

        #[allow(unsafe_code)]
        unsafe {
            std::env::remove_var("VOX_ORCHESTRATOR_DAEMON_SOCKET");
        }

        assert!(
            result.is_none(),
            "ping_existing_daemon must return None (and must not spawn) when no daemon \
             answers at the configured address"
        );
    }
}
