//! Desktop (Axis) install lifecycle for `voxup`.
//!
//! The CLI archive does not embed the Tauri app. Default/full tiers download a
//! separate `axis-<tag>-<target>` payload, place `vox-gui` next to `vox`, and
//! register a native launcher entry with the product icon when the payload
//! carries one.

use anyhow::{Context, Result, bail};
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};
use tracing::{info, warn};

use crate::profiles::DesktopSpec;

/// Relative directory under `~/.vox` that holds desktop provenance.
pub const DESKTOP_DIR_NAME: &str = "desktop";

/// Provenance filename written after a successful desktop install.
pub const PROVENANCE_FILE: &str = "provenance.json";

/// Current provenance schema.
pub const PROVENANCE_SCHEMA_VERSION: u32 = 1;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct DesktopProvenance {
    pub schema_version: u32,
    pub app_id: String,
    pub product_name: String,
    pub display_name: String,
    /// Absolute paths this install owns and may delete on uninstall.
    pub owned_paths: Vec<String>,
    /// Release tag the payload came from (e.g. `v0.6.0`).
    #[serde(default)]
    pub release_tag: String,
}

impl DesktopProvenance {
    pub fn new(
        spec: &DesktopSpec,
        owned_paths: Vec<PathBuf>,
        release_tag: impl Into<String>,
    ) -> Self {
        Self {
            schema_version: PROVENANCE_SCHEMA_VERSION,
            app_id: spec.app_id.clone(),
            product_name: spec.product_name.clone(),
            display_name: spec.display_name.clone(),
            owned_paths: owned_paths
                .into_iter()
                .map(|p| p.to_string_lossy().into_owned())
                .collect(),
            release_tag: release_tag.into(),
        }
    }
}

/// Archive basename for the Axis desktop payload on `target`.
///
/// Matches release-gui / packaging convention:
/// `axis-<tag>-<target>.tar.gz` (Unix) or `.zip` (Windows).
pub fn desktop_asset_name(prefix: &str, tag: &str, target: &str) -> String {
    let ext = if target.contains("windows") {
        "zip"
    } else {
        "tar.gz"
    };
    format!("{prefix}-{tag}-{target}.{ext}")
}

/// Candidate archive basenames for the Axis desktop payload on `target`, ordered
/// from most specific (`axis-<tag>-<arch>-apple-darwin.tar.gz`) to universal
/// macOS fallback (`axis-<tag>-universal-apple-darwin.tar.gz`).
pub fn desktop_asset_candidates(prefix: &str, tag: &str, target: &str) -> Vec<String> {
    let primary = desktop_asset_name(prefix, tag, target);
    if target.ends_with("-apple-darwin") && target != "universal-apple-darwin" {
        vec![
            primary,
            desktop_asset_name(prefix, tag, "universal-apple-darwin"),
        ]
    } else {
        vec![primary]
    }
}

/// Resolve the best matching Axis desktop archive name from `available_assets`,
/// preferring exact `target` (`axis-<tag>-<arch>-apple-darwin.tar.gz`) and falling
/// back to `axis-<tag>-universal-apple-darwin.tar.gz` on macOS.
pub fn select_desktop_asset_name(
    prefix: &str,
    tag: &str,
    target: &str,
    available_assets: &[&str],
) -> Result<String> {
    let candidates = desktop_asset_candidates(prefix, tag, target);
    for cand in &candidates {
        if available_assets.contains(&cand.as_str()) {
            return Ok(cand.clone());
        }
    }
    bail!(
        "default/full tiers require the Axis desktop archive ({}) in release {tag}, \
         but it is missing. Available: {}",
        candidates.join(" or "),
        available_assets.join(", ")
    )
}

/// Host target triple used when packaging/installing on this machine.
pub fn host_target_triple() -> &'static str {
    env!("TARGET")
}

/// `~/.vox/desktop` directory.
pub fn desktop_state_dir(home: &Path) -> PathBuf {
    home.join(".vox").join(DESKTOP_DIR_NAME)
}

/// Provenance path under `home`.
pub fn provenance_path(home: &Path) -> PathBuf {
    desktop_state_dir(home).join(PROVENANCE_FILE)
}

/// macOS application install directory (user-scoped, LaunchServices-indexed).
#[allow(dead_code)]
pub fn macos_applications_dir(home: &Path) -> PathBuf {
    home.join("Applications")
}

/// Expected `.app` bundle name from the product name.
pub fn macos_app_bundle_name(product_name: &str) -> String {
    format!("{product_name}.app")
}

/// Linux XDG applications directory for `.desktop` files.
#[allow(dead_code)]
pub fn linux_applications_dir(home: &Path) -> PathBuf {
    home.join(".local").join("share").join("applications")
}

/// Linux hicolor icon root under the user data dir.
#[allow(dead_code)]
pub fn linux_icons_root(home: &Path) -> PathBuf {
    home.join(".local")
        .join("share")
        .join("icons")
        .join("hicolor")
}

/// Windows Start Menu Programs directory (user-scoped).
#[allow(dead_code)]
pub fn windows_start_menu_programs_dir(home: &Path) -> PathBuf {
    home.join("AppData")
        .join("Roaming")
        .join("Microsoft")
        .join("Windows")
        .join("Start Menu")
        .join("Programs")
}

/// Generate the `.desktop` body for Axis (Linux).
#[allow(dead_code)]
pub fn linux_desktop_entry(
    display_name: &str,
    comment: &str,
    exec_path: &Path,
    icon_name: &str,
) -> String {
    format!(
        "\
[Desktop Entry]
Type=Application
Name={display_name}
Comment={comment}
Exec=\"{exec}\"
Icon={icon_name}
Terminal=false
Categories=Development;
MimeType=text/x-vox;
StartupWMClass={display_name}
",
        exec = exec_path.display()
    )
}

/// Read provenance if present.
pub fn read_provenance(home: &Path) -> Result<Option<DesktopProvenance>> {
    let path = provenance_path(home);
    if !path.exists() {
        return Ok(None);
    }
    let txt = fs::read_to_string(&path)
        .with_context(|| format!("read desktop provenance {}", path.display()))?;
    let p: DesktopProvenance = serde_json::from_str(&txt)
        .with_context(|| format!("parse desktop provenance {}", path.display()))?;
    Ok(Some(p))
}

/// Write provenance atomically.
pub fn write_provenance(home: &Path, provenance: &DesktopProvenance) -> Result<()> {
    let dir = desktop_state_dir(home);
    fs::create_dir_all(&dir).with_context(|| format!("create {}", dir.display()))?;
    let path = provenance_path(home);
    let tmp = dir.join(format!("{PROVENANCE_FILE}.tmp"));
    let body = serde_json::to_string_pretty(provenance).context("serialize desktop provenance")?;
    fs::write(&tmp, body).with_context(|| format!("write {}", tmp.display()))?;
    fs::rename(&tmp, &path).with_context(|| format!("promote {}", path.display()))?;
    Ok(())
}

/// Install a staged Axis payload into `home` and place the GUI binary in `bin_dir`.
///
/// Expected staging layouts (any combination):
/// - `Vox.app/` (macOS bundle; name follows `product_name`)
/// - `bin/vox-gui` or top-level `vox-gui` / `vox-gui.exe`
/// - `share/applications/*.desktop` (optional; regenerated if missing)
/// - `share/icons/hicolor/**` (optional)
///
/// Returns the list of owned paths recorded in provenance (including the bin copy).
pub fn install_desktop_payload(
    staging: &Path,
    home: &Path,
    bin_dir: &Path,
    spec: &DesktopSpec,
    release_tag: &str,
) -> Result<Vec<PathBuf>> {
    fs::create_dir_all(bin_dir).with_context(|| format!("create {}", bin_dir.display()))?;
    let gui_name = crate::install_plan::exe_name(&spec.binary);
    let gui_src = find_gui_binary(staging, &gui_name).with_context(|| {
        format!(
            "desktop payload missing '{gui_name}' under {}",
            staging.display()
        )
    })?;
    let gui_dest = bin_dir.join(&gui_name);
    copy_file(&gui_src, &gui_dest)?;
    set_executable(&gui_dest);

    let mut owned = vec![gui_dest.clone()];

    #[cfg(target_os = "macos")]
    {
        install_macos_app(staging, home, spec, &mut owned)?;
    }
    #[cfg(target_os = "linux")]
    {
        install_linux_launcher(staging, home, spec, &gui_dest, &mut owned)?;
    }
    #[cfg(target_os = "windows")]
    {
        install_windows_start_menu(home, spec, &gui_dest, &mut owned)?;
    }

    // Always own the provenance file itself so uninstall can clear state.
    owned.push(provenance_path(home));
    let prov = DesktopProvenance::new(spec, owned.clone(), release_tag);
    write_provenance(home, &prov)?;
    info!(
        "Axis desktop installed (tag={release_tag}, bin={})",
        gui_dest.display()
    );
    Ok(owned)
}

fn find_gui_binary(staging: &Path, gui_name: &str) -> Result<PathBuf> {
    let candidates = [
        staging.join("bin").join(gui_name),
        staging.join(gui_name),
        // Nested under Contents/MacOS inside a .app
        staging
            .join(macos_app_bundle_name("Vox"))
            .join("Contents")
            .join("MacOS")
            .join(gui_name.trim_end_matches(".exe")),
    ];
    for c in candidates {
        if c.is_file() {
            return Ok(c);
        }
    }
    // Scan one level of *.app/Contents/MacOS/*
    if let Ok(entries) = fs::read_dir(staging) {
        for entry in entries.flatten() {
            let p = entry.path();
            if p.extension().and_then(|e| e.to_str()) == Some("app") {
                let macos_dir = p.join("Contents").join("MacOS");
                if let Ok(bins) = fs::read_dir(&macos_dir) {
                    for b in bins.flatten() {
                        let bp = b.path();
                        if bp.is_file() {
                            return Ok(bp);
                        }
                    }
                }
            }
        }
    }
    bail!("no GUI binary named '{gui_name}' found in desktop payload")
}

#[cfg(target_os = "macos")]
fn install_macos_app(
    staging: &Path,
    home: &Path,
    spec: &DesktopSpec,
    owned: &mut Vec<PathBuf>,
) -> Result<()> {
    let bundle_name = macos_app_bundle_name(&spec.product_name);
    let src = staging.join(&bundle_name);
    if !src.is_dir() {
        // Payload may be binary-only (dev fixture); native app is optional then.
        warn!(
            "desktop payload has no {} — installed CLI-adjacent binary only",
            bundle_name
        );
        return Ok(());
    }
    let apps = macos_applications_dir(home);
    fs::create_dir_all(&apps).with_context(|| format!("create {}", apps.display()))?;
    let dest = apps.join(&bundle_name);
    if let Ok(meta) = fs::symlink_metadata(&dest) {
        if meta.file_type().is_symlink() || meta.file_type().is_file() {
            fs::remove_file(&dest)
                .with_context(|| format!("replace existing {}", dest.display()))?;
        } else {
            fs::remove_dir_all(&dest)
                .with_context(|| format!("replace existing {}", dest.display()))?;
        }
    }
    copy_dir_recursive(&src, &dest)
        .with_context(|| format!("copy {} -> {}", src.display(), dest.display()))?;
    owned.push(dest);
    // Best-effort Launch Services registration so Spotlight indexes immediately.
    let _ = std::process::Command::new("/System/Library/Frameworks/CoreServices.framework/Frameworks/LaunchServices.framework/Support/lsregister")
        .args(["-f"])
        .arg(apps.join(&bundle_name))
        .status();
    Ok(())
}

#[cfg(target_os = "linux")]
fn install_linux_launcher(
    staging: &Path,
    home: &Path,
    spec: &DesktopSpec,
    gui_dest: &Path,
    owned: &mut Vec<PathBuf>,
) -> Result<()> {
    let apps_dir = linux_applications_dir(home);
    fs::create_dir_all(&apps_dir).with_context(|| format!("create {}", apps_dir.display()))?;
    let desktop_name = format!("{}.desktop", spec.app_id);
    let desktop_path = apps_dir.join(&desktop_name);

    // Prefer a payload-provided desktop file; otherwise synthesize one.
    let staged_desktop = staging
        .join("share")
        .join("applications")
        .join(&desktop_name);
    if staged_desktop.is_file() {
        copy_file(&staged_desktop, &desktop_path)?;
    } else {
        let body = linux_desktop_entry(
            &spec.display_name,
            "Axis — the Vox desktop shell",
            gui_dest,
            &spec.app_id,
        );
        fs::write(&desktop_path, body)
            .with_context(|| format!("write {}", desktop_path.display()))?;
    }
    owned.push(desktop_path);

    // Optional icons from share/icons/hicolor
    let staged_icons = staging.join("share").join("icons").join("hicolor");
    if staged_icons.is_dir() {
        let dest_root = linux_icons_root(home);
        copy_dir_recursive(&staged_icons, &dest_root)?;
        owned.push(dest_root);
    }
    Ok(())
}

#[cfg(any(target_os = "windows", test))]
fn validate_shortcut_display_name(display_name: &str) -> Result<()> {
    let trimmed = display_name.trim();
    if trimmed.is_empty()
        || trimmed.contains('/')
        || trimmed.contains('\\')
        || trimmed.contains(':')
        || trimmed.contains("..")
        || trimmed.chars().any(char::is_control)
    {
        bail!("unsafe desktop shortcut display_name: {display_name:?}");
    }
    Ok(())
}

#[cfg(target_os = "windows")]
fn resolve_windows_powershell() -> PathBuf {
    if let Some(sys_root) = std::env::var_os("SystemRoot") {
        let candidate = PathBuf::from(sys_root)
            .join("System32")
            .join("WindowsPowerShell")
            .join("v1.0")
            .join("powershell.exe");
        if candidate.is_file() {
            return candidate;
        }
    }
    if let Some(path_os) = std::env::var_os("PATH") {
        for dir in std::env::split_paths(&path_os) {
            for bin in ["pwsh.exe", "powershell.exe"] {
                let cand = dir.join(bin);
                if cand.is_file() {
                    return cand;
                }
            }
        }
    }
    PathBuf::from("powershell.exe")
}

#[cfg(target_os = "windows")]
fn install_windows_start_menu(
    home: &Path,
    spec: &DesktopSpec,
    gui_dest: &Path,
    owned: &mut Vec<PathBuf>,
) -> Result<()> {
    const PS_CREATE_SHORTCUT: &str = "$ws = New-Object -ComObject WScript.Shell; \
        $s = $ws.CreateShortcut($env:VOX_LNK_PATH); \
        $s.TargetPath = $env:VOX_GUI_PATH; \
        $s.WorkingDirectory = $env:VOX_WORK_DIR; \
        $s.Description = 'Axis - the Vox desktop shell'; \
        $s.Save()";

    validate_shortcut_display_name(&spec.display_name)?;
    let programs = windows_start_menu_programs_dir(home);
    fs::create_dir_all(&programs).with_context(|| format!("create {}", programs.display()))?;
    let lnk_path = programs.join(format!("{}.lnk", spec.display_name.trim()));
    let work_dir = gui_dest.parent().unwrap_or_else(|| Path::new("."));
    let ps_exe = resolve_windows_powershell();
    // vox-arch-check: allow shell-spawn
    let status = std::process::Command::new(ps_exe)
        .args([
            "-NoProfile",
            "-NonInteractive",
            "-Command",
            PS_CREATE_SHORTCUT,
        ])
        .env("VOX_LNK_PATH", &lnk_path)
        .env("VOX_GUI_PATH", gui_dest)
        .env("VOX_WORK_DIR", work_dir)
        .status()
        .context("invoke powershell to create Start Menu shortcut")?;
    if !status.success() {
        bail!(
            "failed to create Start Menu shortcut at {}",
            lnk_path.display()
        );
    }
    owned.push(lnk_path);
    Ok(())
}

/// Remove only provenance-owned desktop paths. Never deletes `~/.vox` or secrets.
pub fn uninstall_desktop(home: &Path, dry_run: bool) -> Result<Vec<PathBuf>> {
    let Some(prov) = read_provenance(home)? else {
        return Ok(Vec::new());
    };
    let mut removed = Vec::new();
    for raw in &prov.owned_paths {
        let path = PathBuf::from(raw);
        // Safety: only touch paths under home (or the recorded absolute owned list
        // that still resolves under home). Refuse anything outside home.
        if !is_under_home(home, &path) {
            warn!(
                "skipping desktop path outside home during uninstall: {}",
                path.display()
            );
            continue;
        }
        let Ok(meta) = fs::symlink_metadata(&path) else {
            continue;
        };
        if dry_run {
            println!("dry-run: would remove desktop path {}", path.display());
            removed.push(path);
            continue;
        }
        if meta.file_type().is_dir() {
            fs::remove_dir_all(&path)
                .with_context(|| format!("remove desktop dir {}", path.display()))?;
        } else {
            fs::remove_file(&path)
                .with_context(|| format!("remove desktop file {}", path.display()))?;
        }
        println!("removed {}", path.display());
        removed.push(path);
    }
    if !dry_run {
        // If provenance listed itself and was removed above, this is a no-op.
        let p = provenance_path(home);
        if p.symlink_metadata().is_ok() {
            let _ = fs::remove_file(&p);
        }
        let dir = desktop_state_dir(home);
        if dir.is_dir() {
            let _ = fs::remove_dir(&dir); // only if empty
        }
    }
    Ok(removed)
}

fn is_under_home(home: &Path, path: &Path) -> bool {
    if path
        .components()
        .any(|c| matches!(c, std::path::Component::ParentDir))
    {
        return false;
    }
    let home_c = canonicalize_best_effort(home);
    let Some(file_name) = path.file_name() else {
        return false;
    };
    let Some(parent) = path.parent() else {
        return false;
    };
    let parent_c = canonicalize_existing_ancestor(parent);
    let resolved = parent_c.join(file_name);
    resolved.starts_with(&home_c) && resolved != home_c
}

fn canonicalize_existing_ancestor(dir: &Path) -> PathBuf {
    let mut cur = dir;
    let mut tail = Vec::new();
    loop {
        if let Ok(canon) = cur.canonicalize() {
            let mut out = canon;
            for seg in tail.into_iter().rev() {
                out.push(seg);
            }
            return out;
        }
        if let Some(name) = cur.file_name() {
            tail.push(name.to_os_string());
            if let Some(parent) = cur.parent() {
                cur = parent;
                continue;
            }
        }
        return dir.to_path_buf();
    }
}

fn canonicalize_best_effort(path: &Path) -> PathBuf {
    path.canonicalize().unwrap_or_else(|_| path.to_path_buf())
}

fn copy_file(src: &Path, dst: &Path) -> Result<()> {
    if let Some(parent) = dst.parent() {
        fs::create_dir_all(parent).ok();
    }
    if dst.symlink_metadata().is_ok() {
        fs::remove_file(dst).ok();
    }
    fs::copy(src, dst).with_context(|| format!("copy {} -> {}", src.display(), dst.display()))?;
    if let Ok(meta) = fs::metadata(src) {
        let _ = fs::set_permissions(dst, meta.permissions());
    }
    Ok(())
}

fn copy_dir_recursive(src: &Path, dst: &Path) -> Result<()> {
    fs::create_dir_all(dst).with_context(|| format!("create {}", dst.display()))?;
    for entry in fs::read_dir(src).with_context(|| format!("read_dir {}", src.display()))? {
        let entry = entry?;
        let ft = entry
            .file_type()
            .with_context(|| format!("file_type {}", entry.path().display()))?;
        let from = entry.path();
        let to = dst.join(entry.file_name());
        if ft.is_symlink() {
            let link_target =
                fs::read_link(&from).with_context(|| format!("read_link {}", from.display()))?;
            if to.symlink_metadata().is_ok() {
                let _ = fs::remove_file(&to);
            }
            #[cfg(unix)]
            {
                std::os::unix::fs::symlink(&link_target, &to).with_context(|| {
                    format!("symlink {} -> {}", to.display(), link_target.display())
                })?;
            }
            #[cfg(not(unix))]
            {
                let _ = link_target;
                if from.is_dir() {
                    copy_dir_recursive(&from, &to)?;
                } else {
                    copy_file(&from, &to)?;
                }
            }
        } else if ft.is_dir() {
            copy_dir_recursive(&from, &to)?;
        } else {
            copy_file(&from, &to)?;
        }
    }
    Ok(())
}

fn set_executable(path: &Path) {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        if let Ok(meta) = fs::metadata(path) {
            let mut perms = meta.permissions();
            perms.set_mode(0o755);
            let _ = fs::set_permissions(path, perms);
        }
    }
    #[cfg(not(unix))]
    {
        let _ = path;
    }
}

/// Candidate paths `vox gui` / `vox axis` should try when resolving Axis.
#[allow(dead_code)]
pub fn gui_discovery_candidates(
    home: &Path,
    vox_exe_dir: Option<&Path>,
    binary: &str,
) -> Vec<PathBuf> {
    let exe = crate::install_plan::exe_name(binary);
    let mut out = Vec::new();
    if let Some(dir) = vox_exe_dir {
        out.push(dir.join(&exe));
    }
    out.push(home.join(".vox").join("bin").join(&exe));
    out.push(home.join(".cargo").join("bin").join(&exe));
    #[cfg(target_os = "macos")]
    {
        let app = macos_applications_dir(home)
            .join(macos_app_bundle_name("Vox"))
            .join("Contents")
            .join("MacOS");
        // Prefer the named binary if present; else any executable in MacOS/.
        out.push(app.join(binary));
        out.push(app.join("vox-gui"));
        out.push(
            PathBuf::from("/Applications")
                .join(macos_app_bundle_name("Vox"))
                .join("Contents")
                .join("MacOS")
                .join(binary),
        );
    }
    #[cfg(target_os = "linux")]
    {
        out.push(home.join(".local").join("bin").join(&exe));
    }
    #[cfg(unix)]
    if let Some(path_os) = std::env::var_os("PATH") {
        for dir in std::env::split_paths(&path_os) {
            if !dir.as_os_str().is_empty() {
                out.push(dir.join(&exe));
            }
        }
    }
    #[cfg(target_os = "windows")]
    {
        out.push(
            home.join("AppData")
                .join("Local")
                .join("Vox")
                .join("bin")
                .join(&exe),
        );
        if let Ok(pf) = std::env::var("ProgramFiles") {
            out.push(PathBuf::from(pf).join("Vox").join("bin").join(&exe));
        }
    }
    out
}

/// First existing candidate path, if any.
#[allow(dead_code)]
pub fn resolve_installed_gui(
    home: &Path,
    vox_exe_dir: Option<&Path>,
    binary: &str,
) -> Option<PathBuf> {
    gui_discovery_candidates(home, vox_exe_dir, binary)
        .into_iter()
        .find(|p| p.is_file())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::home::assert_test_home_is_isolated;
    use crate::profiles::DesktopSpec;

    fn sample_spec() -> DesktopSpec {
        DesktopSpec {
            product_name: "Vox".into(),
            display_name: "Axis".into(),
            app_id: "org.vox-foundation.gui".into(),
            binary: "vox-gui".into(),
            asset_prefix: "axis".into(),
        }
    }

    #[test]
    fn desktop_asset_name_unix_shape() {
        let n = desktop_asset_name("axis", "v0.6.0", "aarch64-apple-darwin");
        assert_eq!(n, "axis-v0.6.0-aarch64-apple-darwin.tar.gz");
    }

    #[test]
    fn desktop_asset_name_windows_shape() {
        let n = desktop_asset_name("axis", "v0.6.0", "x86_64-pc-windows-msvc");
        assert_eq!(n, "axis-v0.6.0-x86_64-pc-windows-msvc.zip");
    }

    #[test]
    fn linux_desktop_entry_quotes_exec_with_spaces() {
        let body = linux_desktop_entry(
            "Axis",
            "Axis — the Vox desktop shell",
            Path::new("/home/me/My Apps/vox-gui"),
            "org.vox-foundation.gui",
        );
        assert!(body.contains("Exec=\"/home/me/My Apps/vox-gui\""));
        assert!(body.contains("Name=Axis"));
        assert!(body.contains("MimeType=text/x-vox;"));
        assert!(body.contains("Categories=Development;"));
    }

    #[test]
    fn install_and_uninstall_round_trip_binary_only() {
        let outer = std::env::var_os("HOME")
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from("/tmp"));
        let tmp = tempfile::tempdir().unwrap();
        let home = tmp.path().join("home");
        fs::create_dir_all(&home).unwrap();
        assert_test_home_is_isolated(&home, tmp.path(), &outer);

        let staging = tmp.path().join("stage");
        fs::create_dir_all(staging.join("bin")).unwrap();
        let gui_name = crate::install_plan::exe_name("vox-gui");
        fs::write(staging.join("bin").join(&gui_name), b"fake-gui-binary").unwrap();

        let bin_dir = home.join(".vox").join("bin");
        let owned =
            install_desktop_payload(&staging, &home, &bin_dir, &sample_spec(), "v0.6.0").unwrap();
        assert!(bin_dir.join(&gui_name).is_file());
        assert!(provenance_path(&home).is_file());
        assert!(owned.iter().any(|p| p.ends_with(&gui_name)));

        let removed = uninstall_desktop(&home, false).unwrap();
        assert!(!bin_dir.join(&gui_name).exists());
        assert!(!provenance_path(&home).exists());
        assert!(!removed.is_empty());
    }

    #[test]
    fn uninstall_refuses_paths_outside_home() {
        let outer = std::env::var_os("HOME")
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from("/tmp"));
        let tmp = tempfile::tempdir().unwrap();
        let home = tmp.path().join("home");
        fs::create_dir_all(&home).unwrap();
        assert_test_home_is_isolated(&home, tmp.path(), &outer);

        // Plant a provenance that points outside home — must be skipped.
        let outside = tmp.path().join("outside-file");
        fs::write(&outside, b"keep-me").unwrap();
        let mut prov = DesktopProvenance::new(&sample_spec(), vec![outside.clone()], "v0");
        // Force a path that is under tmp but NOT under home.
        prov.owned_paths = vec![outside.to_string_lossy().into_owned()];
        write_provenance(&home, &prov).unwrap();

        let removed = uninstall_desktop(&home, false).unwrap();
        assert!(outside.exists(), "path outside home must not be deleted");
        assert!(removed.is_empty());
    }

    #[test]
    fn discovery_prefers_vox_bin() {
        let tmp = tempfile::tempdir().unwrap();
        let home = tmp.path().join("home");
        let bin = home.join(".vox").join("bin");
        fs::create_dir_all(&bin).unwrap();
        let gui = crate::install_plan::exe_name("vox-gui");
        fs::write(bin.join(&gui), b"x").unwrap();
        let found = resolve_installed_gui(&home, None, "vox-gui").unwrap();
        assert_eq!(found, bin.join(&gui));
    }

    #[test]
    fn discovery_handles_path_with_spaces_in_exe_dir() {
        let tmp = tempfile::tempdir().unwrap();
        let home = tmp.path().join("home");
        let dir = tmp.path().join("My Tools");
        fs::create_dir_all(&dir).unwrap();
        let gui = crate::install_plan::exe_name("vox-gui");
        fs::write(dir.join(&gui), b"x").unwrap();
        let found = resolve_installed_gui(&home, Some(&dir), "vox-gui").unwrap();
        assert!(found.to_string_lossy().contains("My Tools"));
    }

    #[test]
    fn os_launcher_paths_and_shortcut_name_validation() {
        let home = Path::new("/home/alice");
        assert_eq!(macos_applications_dir(home), home.join("Applications"));
        assert_eq!(
            linux_applications_dir(home),
            home.join(".local/share/applications")
        );
        assert_eq!(
            linux_icons_root(home),
            home.join(".local/share/icons/hicolor")
        );
        assert!(windows_start_menu_programs_dir(home).ends_with("Programs"));
        assert!(validate_shortcut_display_name("Axis").is_ok());
        assert!(validate_shortcut_display_name("../Axis").is_err());
        assert!(validate_shortcut_display_name("sub/Axis").is_err());
        assert!(validate_shortcut_display_name("sub\\Axis").is_err());
    }

    #[test]
    fn macos_desktop_asset_falls_back_to_universal_apple_darwin() {
        let universal_only = ["axis-v0.6.0-universal-apple-darwin.tar.gz"];
        let matched_arm =
            select_desktop_asset_name("axis", "v0.6.0", "aarch64-apple-darwin", &universal_only)
                .unwrap();
        assert_eq!(matched_arm, "axis-v0.6.0-universal-apple-darwin.tar.gz");
        let matched_x86 =
            select_desktop_asset_name("axis", "v0.6.0", "x86_64-apple-darwin", &universal_only)
                .unwrap();
        assert_eq!(matched_x86, "axis-v0.6.0-universal-apple-darwin.tar.gz");
        assert!(
            select_desktop_asset_name(
                "axis",
                "v0.6.0",
                "x86_64-unknown-linux-gnu",
                &universal_only,
            )
            .is_err()
        );

        // When an arch-specific macOS asset is present alongside universal, prefer exact arch.
        let both = [
            "axis-v0.6.0-universal-apple-darwin.tar.gz",
            "axis-v0.6.0-aarch64-apple-darwin.tar.gz",
        ];
        let exact =
            select_desktop_asset_name("axis", "v0.6.0", "aarch64-apple-darwin", &both).unwrap();
        assert_eq!(exact, "axis-v0.6.0-aarch64-apple-darwin.tar.gz");
    }

    #[cfg(unix)]
    #[test]
    fn copy_dir_preserves_symlinks_and_modes_and_uninstall_removes_dangling_symlinks() {
        use std::os::unix::fs::PermissionsExt;

        let outer = std::env::var_os("HOME")
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from("/tmp"));
        let tmp = tempfile::tempdir().unwrap();
        let home = tmp.path().join("home");
        fs::create_dir_all(&home).unwrap();
        assert_test_home_is_isolated(&home, tmp.path(), &outer);

        let src_bundle = tmp.path().join("src.app");
        let res_dir = src_bundle.join("Contents/Resources");
        let macos_dir = src_bundle.join("Contents/MacOS");
        fs::create_dir_all(&res_dir).unwrap();
        fs::create_dir_all(&macos_dir).unwrap();

        let plist = src_bundle.join("Contents/Info.plist");
        fs::write(&plist, b"<plist/>").unwrap();
        fs::set_permissions(&plist, fs::Permissions::from_mode(0o644)).unwrap();

        let bin = macos_dir.join("vox-gui");
        fs::write(&bin, b"#!/bin/sh\n").unwrap();
        fs::set_permissions(&bin, fs::Permissions::from_mode(0o755)).unwrap();

        let rel_link = src_bundle.join("Contents/Current");
        std::os::unix::fs::symlink("Resources", &rel_link).unwrap();

        let dst_bundle = home.join("Applications/Vox.app");
        copy_dir_recursive(&src_bundle, &dst_bundle).unwrap();

        let dst_plist_mode = fs::metadata(dst_bundle.join("Contents/Info.plist"))
            .unwrap()
            .permissions()
            .mode()
            & 0o777;
        assert_eq!(dst_plist_mode, 0o644, "non-executable plist must keep 0644");
        let dst_bin_mode = fs::metadata(dst_bundle.join("Contents/MacOS/vox-gui"))
            .unwrap()
            .permissions()
            .mode()
            & 0o777;
        assert_eq!(dst_bin_mode, 0o755, "executable binary must keep 0755");

        let dst_link_meta = fs::symlink_metadata(dst_bundle.join("Contents/Current")).unwrap();
        assert!(
            dst_link_meta.file_type().is_symlink(),
            "framework/bundle symlink must remain a symlink"
        );
        assert_eq!(
            fs::read_link(dst_bundle.join("Contents/Current")).unwrap(),
            PathBuf::from("Resources")
        );

        // Dangling symlink and symlink pointing outside `home` owned under `home` must uninstall cleanly.
        let outside_target = tmp.path().join("outside-target");
        fs::write(&outside_target, b"keep").unwrap();
        let owned_ext_link = home.join(".vox/bin/ext-link");
        let dangling_link = home.join(".vox/bin/dangling-link");
        fs::create_dir_all(home.join(".vox/bin")).unwrap();
        std::os::unix::fs::symlink(&outside_target, &owned_ext_link).unwrap();
        std::os::unix::fs::symlink(tmp.path().join("nonexistent-target"), &dangling_link).unwrap();

        let prov = DesktopProvenance::new(
            &sample_spec(),
            vec![owned_ext_link.clone(), dangling_link.clone()],
            "v0.6.0",
        );
        write_provenance(&home, &prov).unwrap();

        let removed = uninstall_desktop(&home, false).unwrap();
        assert_eq!(removed.len(), 2);
        assert!(owned_ext_link.symlink_metadata().is_err());
        assert!(dangling_link.symlink_metadata().is_err());
        assert!(
            outside_target.is_file(),
            "external symlink target must remain intact"
        );
    }
}
