//! `voxup update` — check for a newer Vox release and upgrade if found.

use anyhow::{Context, Result};
use semver::Version;
use std::path::Path;
use tracing::info;

pub fn parse_version_output(s: &str) -> Result<Version> {
    for token in s.split_whitespace() {
        let clean = token.trim_start_matches('v');
        if let Ok(v) = Version::parse(clean) {
            return Ok(v);
        }
    }
    anyhow::bail!("could not find a semver string in: {:?}", s)
}

pub fn read_installed_version(vox_bin: &Path) -> Result<Version> {
    let output = std::process::Command::new(vox_bin)
        .arg("--version")
        .output()
        .with_context(|| format!("run {} --version", vox_bin.display()))?;
    parse_version_output(&String::from_utf8_lossy(&output.stdout))
}

/// The release `voxup install` recorded as active. `vox --version` reports only
/// the crate version (`0.7.0+build.N`), so it cannot tell one rc from another,
/// or an rc from the final release.
fn active_release(home: &Path) -> Option<Version> {
    let active = std::fs::read_to_string(home.join(".vox/toolchains/active")).ok()?;
    Version::parse(active.trim()).ok()
}

/// Someone on a pre-release stays on the rc channel (which includes stable).
fn update_channel(installed: &Version) -> crate::channel::Channel {
    if installed.pre.is_empty() {
        crate::channel::Channel::Stable
    } else {
        crate::channel::Channel::Rc
    }
}

pub async fn run_update() -> Result<bool> {
    let home = dirs::home_dir().context("cannot determine home directory")?;
    let real_vox = crate::proxy::resolve_vox_bin(&home);
    if !real_vox.exists() {
        anyhow::bail!("real vox binary not found under toolchains — run `voxup install` first");
    }
    let installed = match active_release(&home) {
        Some(v) => v,
        None => read_installed_version(&real_vox)?,
    };
    info!("Installed: {installed}");
    let channel = update_channel(&installed);
    let client = crate::channel::make_client()?;
    let release = crate::channel::fetch_latest_for_channel(&client, channel).await?;
    let latest = Version::parse(&release.version)
        .with_context(|| format!("parse remote version {:?}", release.version))?;
    info!("Latest:    {latest}");
    if latest <= installed {
        println!("✅ Vox {installed} is already up to date.");
        return Ok(false);
    }
    println!("⬆  Upgrading {installed} → {latest}…");
    crate::install::run_install(
        "default",
        None,
        crate::install::InstallOpts {
            channel,
            ml: false,
            no_modify_path: false,
        },
    )
    .await?;
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_rc_install_follows_later_rcs_and_the_final_release() {
        let home = std::env::temp_dir().join(format!("voxup-update-{}", std::process::id()));
        let toolchains = home.join(".vox/toolchains");
        std::fs::create_dir_all(&toolchains).unwrap();
        assert!(active_release(&home).is_none());
        std::fs::write(toolchains.join("active"), "0.7.0-rc.9\n").unwrap();
        let installed = active_release(&home).unwrap();
        std::fs::remove_dir_all(&home).unwrap();

        assert_eq!(update_channel(&installed), crate::channel::Channel::Rc);
        assert!(Version::parse("0.7.0-rc.10").unwrap() > installed);
        assert!(Version::new(0, 7, 0) > installed);
        assert_eq!(
            update_channel(&Version::new(0, 7, 0)),
            crate::channel::Channel::Stable
        );
    }

    #[test]
    fn parse_version_output_handles_standard_format() {
        let v = parse_version_output("vox 0.6.0\n").unwrap();
        assert_eq!(v, Version::new(0, 6, 0));
    }

    #[test]
    fn parse_version_output_strips_leading_v() {
        let v = parse_version_output("vox v0.7.1\n").unwrap();
        assert_eq!(v, Version::new(0, 7, 1));
    }

    #[test]
    fn parse_version_output_fails_on_garbage() {
        let err = parse_version_output("no version here").unwrap_err();
        assert!(err.to_string().contains("could not find a semver"));
    }

    #[test]
    fn parse_version_output_works_with_build_metadata() {
        let v = parse_version_output("vox 0.6.0 (2026-06-18 abc1234)").unwrap();
        assert_eq!(v, Version::new(0, 6, 0));
    }
}
