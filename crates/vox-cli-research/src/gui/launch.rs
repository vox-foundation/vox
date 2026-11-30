use anyhow::{Context, Result, bail};
use std::env;
use std::path::{Path, PathBuf};
use std::process::{Child, Command};

pub async fn run(args: super::args::GuiArgs) -> Result<()> {
    tracing::info!("Launching Vox Axis (Axis) — the native Vox GUI…");
    let mut cmd = gui_command()?;
    if let Some(cmd_val) = args.command {
        cmd.arg("--command").arg(cmd_val);
    }
    // Detach so the terminal is free; Drive subcommands manage their own lifecycle.
    let _child = spawn_gui_detached(cmd)?;
    Ok(())
}

fn gui_bin_name() -> &'static str {
    if cfg!(windows) {
        "vox-gui.exe"
    } else {
        "vox-gui"
    }
}

/// Cargo argv so later `.arg("--drive")` / `--command` reach vox-gui, not cargo.
pub(crate) fn debug_cargo_gui_forward_args() -> &'static [&'static str] {
    &["run", "-p", "vox-gui", "--"]
}

fn debug_gui_candidate(workspace_root: &Path, target_dir: Option<&Path>) -> PathBuf {
    let target = target_dir
        .map(Path::to_path_buf)
        .unwrap_or_else(|| workspace_root.join("target"));
    target.join("debug").join(gui_bin_name())
}

fn debug_gui_binary() -> Option<PathBuf> {
    let root = locate_workspace_root()?;
    let target_dir = env::var_os("CARGO_TARGET_DIR").map(PathBuf::from);
    let bin = debug_gui_candidate(&root, target_dir.as_deref());
    bin.is_file().then_some(bin)
}

/// Resolve the Axis binary for launch.
///
/// Order:
/// 1. `VOX_GUI_BIN` override
/// 2. debug binary beside the workspace (dev builds only)
/// 3. installed native locations (`~/.vox/bin`, Applications, etc.)
/// 4. sibling of the running `vox` binary
/// 5. cargo run (debug + workspace only)
/// 6. clear error (never silent cargo in release end-user installs)
pub fn gui_command() -> Result<Command> {
    if let Ok(override_path) = env::var("VOX_GUI_BIN") {
        let p = PathBuf::from(&override_path);
        if p.is_file() {
            return Ok(Command::new(p));
        }
        bail!("VOX_GUI_BIN is set to '{override_path}' but that path is not a file");
    }

    if cfg!(debug_assertions) {
        if let Some(bin) = debug_gui_binary() {
            return Ok(Command::new(bin));
        }
    }

    let exe_dir = env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(Path::to_path_buf));

    if let Some(path) = resolve_gui_binary(exe_dir.as_deref()) {
        return Ok(Command::new(path));
    }

    if cfg!(debug_assertions) {
        if locate_workspace_root().is_some() {
            let mut c = Command::new("cargo");
            c.args(debug_cargo_gui_forward_args());
            return Ok(c);
        }
    } else if let Some(workspace_root) = locate_workspace_root() {
        // Contributor release binary inside a checkout: offer a one-shot build path.
        return resolve_or_build_gui_in_checkout(&workspace_root);
    }

    bail!(gui_missing_message(exe_dir.as_deref()))
}

fn resolve_gui_binary(exe_dir: Option<&Path>) -> Option<PathBuf> {
    let home = dirs::home_dir().or_else(|| env::var_os("HOME").map(PathBuf::from));

    let mut candidates = Vec::new();
    if let Some(dir) = exe_dir {
        candidates.push(dir.join(gui_bin_name()));
    }
    if let Some(home) = home.as_ref() {
        candidates.push(home.join(".vox").join("bin").join(gui_bin_name()));
        candidates.push(home.join(".cargo").join("bin").join(gui_bin_name()));
        #[cfg(target_os = "macos")]
        {
            for root in [home.join("Applications"), PathBuf::from("/Applications")] {
                let macos_dir = root.join("Vox.app").join("Contents").join("MacOS");
                candidates.push(macos_dir.join("vox-gui"));
                candidates.push(macos_dir.join("Vox"));
            }
        }
        #[cfg(target_os = "linux")]
        {
            candidates.push(home.join(".local").join("bin").join(gui_bin_name()));
        }
        #[cfg(unix)]
        if let Some(path_os) = env::var_os("PATH") {
            for dir in env::split_paths(&path_os) {
                if !dir.as_os_str().is_empty() {
                    candidates.push(dir.join(gui_bin_name()));
                }
            }
        }
        #[cfg(target_os = "windows")]
        {
            candidates.push(
                home.join("AppData")
                    .join("Local")
                    .join("Vox")
                    .join("bin")
                    .join(gui_bin_name()),
            );
            if let Ok(pf) = env::var("ProgramFiles") {
                candidates.push(
                    PathBuf::from(pf)
                        .join("Vox")
                        .join("bin")
                        .join(gui_bin_name()),
                );
            }
        }
    }
    candidates.into_iter().find(|p| p.is_file())
}

fn resolve_or_build_gui_in_checkout(workspace_root: &Path) -> Result<Command> {
    let installed = env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|d| d.join(gui_bin_name())));
    if let Some(ref path) = installed {
        if path.is_file() {
            return Ok(Command::new(path));
        }
    }

    tracing::info!(
        "Vox GUI not installed; building from source (cargo build -p vox-gui --release)…"
    );
    let status = Command::new("cargo")
        .args(["build", "-p", "vox-gui", "--release"])
        .current_dir(workspace_root)
        .status()
        .context("failed to invoke `cargo build -p vox-gui`")?;
    if !status.success() {
        bail!(
            "`cargo build -p vox-gui --release` failed. The GUI is a Tauri app and needs its \
             frontend toolchain (Node + the platform webview deps) and a built `ui/dist`; see \
             crates/vox-gui for setup."
        );
    }

    let target_dir = env::var_os("CARGO_TARGET_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| workspace_root.join("target"));
    let built = target_dir.join("release").join(gui_bin_name());
    if !built.exists() {
        bail!(
            "GUI build reported success but no binary was found at {}.",
            built.display()
        );
    }
    if let Some(dest) = installed {
        if let Some(parent) = dest.parent() {
            let _ = std::fs::create_dir_all(parent);
            if std::fs::copy(&built, &dest).is_ok() {
                tracing::info!("Installed Vox GUI to {}", dest.display());
                return Ok(Command::new(dest));
            }
        }
    }
    Ok(Command::new(built))
}

pub fn spawn_gui_detached(mut cmd: Command) -> Result<Child> {
    cmd.stdin(std::process::Stdio::null());
    cmd.stdout(std::process::Stdio::null());
    cmd.stderr(std::process::Stdio::null());
    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt;
        cmd.process_group(0);
    }
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const DETACHED_PROCESS: u32 = 0x00000008;
        const CREATE_NEW_PROCESS_GROUP: u32 = 0x00000200;
        cmd.creation_flags(DETACHED_PROCESS | CREATE_NEW_PROCESS_GROUP);
    }
    cmd.spawn().context("spawn vox-gui")
}

fn locate_workspace_root() -> Option<PathBuf> {
    vox_cli_core::contributor_mode::locate_workspace_root()
}

fn gui_missing_message(exe_dir: Option<&Path>) -> String {
    let sibling = exe_dir
        .map(|d| d.join(gui_bin_name()).display().to_string())
        .unwrap_or_else(|| format!("<dir>/{}", gui_bin_name()));
    format!(
        "Axis (the Vox desktop app) is not installed.\n\
         Looked for a sibling binary at {sibling} and standard install locations \
         (~/.vox/bin/{bin}, Applications/Vox.app, …).\n\
         Install with: curl --proto '=https' --tlsv1.2 -sSf https://voxlang.org/voxup | sh\n\
         (or `voxup install default` once a published release includes the axis desktop archive),\n\
         then run `vox gui` or `vox axis`.\n\
         Contributors can build with `cargo build -p vox-gui --release` inside a checkout.",
        bin = gui_bin_name(),
    )
}

#[cfg(test)]
mod gui_missing_message_tests {
    use super::*;

    #[test]
    fn missing_message_names_install_path_and_aliases() {
        let msg = gui_missing_message(Some(Path::new("/opt/vox/bin")));
        assert!(msg.contains("not installed"));
        assert!(msg.contains("/opt/vox/bin"));
        assert!(msg.contains("vox gui"));
        assert!(msg.contains("vox axis"));
        assert!(!msg.contains("don't ship yet"));
    }

    #[test]
    fn cargo_fallback_forwards_binary_args_after_double_dash() {
        let args = debug_cargo_gui_forward_args();
        assert_eq!(args.last().copied(), Some("--"));
        assert!(args.contains(&"vox-gui"));
    }

    #[test]
    fn debug_gui_candidate_uses_debug_dir() {
        let path = debug_gui_candidate(Path::new("/ws"), None);
        assert_eq!(path, PathBuf::from("/ws/target/debug").join(gui_bin_name()));
        let custom = debug_gui_candidate(Path::new("/ws"), Some(Path::new("/custom-target")));
        assert_eq!(
            custom,
            PathBuf::from("/custom-target/debug").join(gui_bin_name())
        );
    }

    #[test]
    fn resolve_finds_sibling_binary() {
        let dir = tempfile::tempdir().unwrap();
        let bin = dir.path().join(gui_bin_name());
        std::fs::write(&bin, b"x").unwrap();
        let found = resolve_gui_binary(Some(dir.path())).expect("sibling");
        assert_eq!(found, bin);
    }

    #[test]
    fn resolve_finds_path_with_spaces() {
        let dir = tempfile::tempdir().unwrap();
        let spaced = dir.path().join("My Apps");
        std::fs::create_dir_all(&spaced).unwrap();
        let bin = spaced.join(gui_bin_name());
        std::fs::write(&bin, b"x").unwrap();
        let found = resolve_gui_binary(Some(&spaced)).expect("spaced path");
        assert!(found.to_string_lossy().contains("My Apps"));
    }
}
