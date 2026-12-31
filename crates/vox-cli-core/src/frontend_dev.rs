//! Shared frontend preview / dev-server helpers used by CLI and GUI.

use std::path::Path;

use anyhow::{Context, Result};

/// Default HTTP port for run/dev/bundle servers. Override with `VOX_PORT`.
pub const DEFAULT_PORT: u16 = 3000;

/// Resolve server port: `VOX_PORT` env, else [`DEFAULT_PORT`].
pub fn default_port() -> u16 {
    std::env::var("VOX_PORT")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(DEFAULT_PORT)
}

/// Basename of the **pnpm** CLI for this OS (`pnpm.cmd` on Windows, `pnpm` elsewhere).
#[must_use]
pub fn pnpm_executable() -> &'static str {
    if cfg!(windows) { "pnpm.cmd" } else { "pnpm" }
}

/// Spawns **`pnpm run dev:ssr-upstream`** by default (unless **`VOX_ORCHESTRATE_VITE=0`**) so Axum can proxy HTML to Vite (see **`VOX_SSR_DEV_URL`**).
pub struct OrchestratedViteGuard(Option<std::process::Child>);

impl OrchestratedViteGuard {
    /// No child process (default when frontend is skipped or orchestration is off).
    #[must_use]
    pub fn disabled() -> Self {
        Self(None)
    }

    /// Unless **`VOX_ORCHESTRATE_VITE=0`**, start Vite on port **3001**.
    ///
    /// Returns an optional **`VOX_SSR_DEV_URL`** pair for the **`cargo run`** child when unset
    /// (Rust 2024 avoids mutating process environment via `set_var` here).
    pub fn maybe_spawn(app_dir: &Path) -> Result<(Self, Option<(String, String)>)> {
        if std::env::var("VOX_ORCHESTRATE_VITE").ok().as_deref() == Some("0") {
            return Ok((Self(None), None));
        }
        let pkg_path = app_dir.join("package.json");
        let pkg_raw = std::fs::read_to_string(&pkg_path)
            .with_context(|| format!("failed to read {}", pkg_path.display()))?;
        let pkg_json: serde_json::Value = serde_json::from_str(&pkg_raw)
            .with_context(|| format!("failed to parse {}", pkg_path.display()))?;
        let has_script = |name: &str| {
            pkg_json
                .get("scripts")
                .and_then(|scripts| scripts.get(name))
                .and_then(|v| v.as_str())
                .is_some()
        };
        let (script, url) = if has_script("dev:ssr-upstream") {
            ("dev:ssr-upstream", "http://127.0.0.1:3001".to_string())
        } else if has_script("dev") {
            ("dev", format!("http://127.0.0.1:{}", default_port()))
        } else {
            anyhow::bail!(
                "{} has no `dev:ssr-upstream` or `dev` script",
                pkg_path.display()
            );
        };
        let pnpm = pnpm_executable();
        println!(
            "  Spawning preview server (pnpm run {script}) in {} (opt-out via VOX_ORCHESTRATE_VITE=0)...",
            app_dir.display(),
        );
        let child = std::process::Command::new(pnpm)
            .args(["run", script])
            .current_dir(app_dir)
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::inherit())
            .spawn()
            .with_context(|| {
                format!(
                    "failed to spawn pnpm dev:ssr-upstream in {}",
                    app_dir.display()
                )
            })?;
        std::thread::sleep(vox_config::timeouts::D_2S);
        let inject = if std::env::var("VOX_SSR_DEV_URL")
            .ok()
            .filter(|s| !s.trim().is_empty())
            .is_some()
        {
            None
        } else {
            println!("  Passing VOX_SSR_DEV_URL={url} to generated Axum (GET proxy for non-/api)");
            Some(("VOX_SSR_DEV_URL".to_string(), url))
        };
        Ok((Self(Some(child)), inject))
    }
}

impl Drop for OrchestratedViteGuard {
    fn drop(&mut self) {
        if let Some(mut c) = self.0.take() {
            let _ = c.kill();
            let _ = c.wait();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pnpm_executable_matches_platform() {
        let exe = pnpm_executable();
        if cfg!(windows) {
            assert_eq!(exe, "pnpm.cmd");
        } else {
            assert_eq!(exe, "pnpm");
        }
    }

    #[test]
    fn default_port_returns_nonzero_port() {
        let port = default_port();
        assert!(port > 0);
    }

    #[test]
    fn disabled_guard_holds_no_child() {
        let guard = OrchestratedViteGuard::disabled();
        assert!(guard.0.is_none());
    }
}
