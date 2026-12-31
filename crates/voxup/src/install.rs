use anyhow::{Context, Result, bail};
use std::fs;
use std::path::Path;
use tracing::{info, warn};

/// Place the real `vox` binary at the canonical user-facing path, and install
/// `voxup` itself alongside it.
///
/// This is extracted from `run_install` so it can be unit-tested independently.
///
/// - `extracted_vox`: The `vox` binary from the downloaded release archive.
/// - `canonical`: `~/.vox/bin/vox[.exe]` — the path users invoke.
/// - `secondary`: `~/.cargo/bin/vox[.exe]` — backward-compat hard-link.
/// - `current_voxup`: The currently running `voxup` process binary.
/// - `voxup_canonical`: `~/.vox/bin/voxup[.exe]` — where voxup lives post-install.
pub(crate) fn place_binaries(
    extracted_vox: &Path,
    canonical: &Path,
    secondary: &Path,
    current_voxup: &Path,
    voxup_canonical: &Path,
) -> Result<()> {
    if let Some(parent) = canonical.parent() {
        fs::create_dir_all(parent)?;
    }
    if let Some(parent) = secondary.parent() {
        fs::create_dir_all(parent)?;
    }
    if let Some(parent) = voxup_canonical.parent() {
        fs::create_dir_all(parent)?;
    }

    replace_file(extracted_vox, canonical)?;
    establish_single_binary(canonical, secondary)?;
    replace_file(current_voxup, voxup_canonical)?;
    info!("voxup installed at {}", voxup_canonical.display());
    Ok(())
}

/// Staging dir for an in-progress extraction of `version` under `cache_dir`.
///
/// Built as a string, not `tc_dir.with_extension("incoming")` — `with_extension`
/// replaces everything after the LAST dot, so "vox-0.7.0" would collide with
/// "vox-0.7.5" at the same "vox-0.7.incoming" staging path, letting one
/// in-progress install's `remove_dir_all` delete another's.
fn staging_dir_for(cache_dir: &Path, version: &str) -> std::path::PathBuf {
    cache_dir.join(format!("vox-{version}.incoming"))
}

pub struct InstallOpts {
    pub channel: crate::channel::Channel,
    pub ml: bool,
    pub no_modify_path: bool,
}

pub async fn run_install(profile: &str, tag: Option<&str>, opts: InstallOpts) -> Result<()> {
    // Validate tier before touching the network.
    crate::profiles::validate_tier(crate::profiles::PROFILES_YAML, profile)
        .map_err(|e| anyhow::anyhow!("{e}"))?;

    let profiles = crate::profiles::parse(crate::profiles::PROFILES_YAML)
        .expect("embedded SSOT must be valid");
    let tier_binaries = crate::install_plan::binaries_for_tier(&profiles, profile)?;
    let mut effective_binaries: Vec<String> = tier_binaries.to_vec();
    if opts.ml && !effective_binaries.iter().any(|b| b == "vox-ml-cli") {
        effective_binaries.push("vox-ml-cli".to_string());
    }
    let bundle_id = crate::install_plan::bundle_id_for_tier(&profiles, profile)?;
    if let Some(tier) = profiles.tiers.get(profile) {
        info!(
            "Installing Vox ({profile}) — {} [bundle={bundle_id}, binaries={}]",
            tier.description,
            effective_binaries.join(",")
        );
    }

    let home = crate::home::require_home()?;
    let bin_dir = home.join(".vox").join("bin");
    let cache_dir = home.join(".vox").join("toolchains");
    fs::create_dir_all(&bin_dir)?;
    fs::create_dir_all(&cache_dir)?;

    let client = crate::channel::make_client()?;
    let release = match tag {
        Some(tag) => {
            info!("Fetching release '{tag}' from GitHub…");
            crate::channel::fetch_by_tag(&client, tag).await?
        }
        None => {
            info!(
                "Fetching latest Vox release (channel: {:?}) from GitHub…",
                opts.channel
            );
            crate::channel::fetch_latest_for_channel(&client, opts.channel).await?
        }
    };
    info!("Release: {} ({})", release.tag, release.version);

    // Download and parse checksums.txt
    let ck_asset = release
        .find_asset("checksums.txt")
        .context("checksums.txt not found in GitHub release assets")?;
    let ck_bytes = crate::download::fetch_bytes(&client, &ck_asset.browser_download_url).await?;
    let ck_text = String::from_utf8(ck_bytes).context("checksums.txt is not valid UTF-8")?;
    let checksums = crate::download::parse_checksums(&ck_text);

    // Extract to versioned dir. A mid-extraction failure must not leave a
    // partially-populated version dir behind for the next run, so extract into
    // a sibling staging dir and rename on success.
    let tc_dir = cache_dir.join(format!("vox-{}", release.version));
    let staging = staging_dir_for(&cache_dir, &release.version);
    let _ = fs::remove_dir_all(&staging);

    // Each tier binary ships in its own archive (`<binary>-<tag>-<target>`);
    // fetch, verify and extract every one the tier names into the same staging
    // dir. voxup is the running binary and is placed from current_exe.
    for binary in effective_binaries.iter().filter(|b| b.as_str() != "voxup") {
        let archive_name = crate::channel::binary_asset_name(binary, &release.tag);
        let ar_asset = release.find_asset(&archive_name).with_context(|| {
            format!(
                "Expected asset '{archive_name}' not in release {}. Available: {}",
                release.tag,
                release
                    .assets
                    .iter()
                    .map(|a| a.name.as_str())
                    .collect::<Vec<_>>()
                    .join(", ")
            )
        })?;
        let expected_hash = checksums
            .get(&archive_name)
            .with_context(|| format!("No checksum for '{archive_name}' in checksums.txt"))?;

        info!("Downloading {} ({} bytes)…", archive_name, ar_asset.size);
        let ar_bytes =
            crate::download::fetch_bytes(&client, &ar_asset.browser_download_url).await?;
        crate::download::verify_sha256(&ar_bytes, expected_hash)
            .with_context(|| format!("Integrity check failed for {archive_name}"))?;
        info!("Checksum OK: {archive_name}");
        crate::download::extract(&ar_bytes, &staging, &archive_name)?;
    }
    // Move the existing version aside rather than deleting it outright: if the
    // promote below fails after a delete, the user is left with NO install at
    // all. Retire the old copy only once the new one is in place.
    let retired = cache_dir.join(format!("vox-{}.retired", release.version));
    let _ = fs::remove_dir_all(&retired);
    let had_previous = tc_dir.exists();
    if had_previous {
        fs::rename(&tc_dir, &retired)
            .with_context(|| format!("set aside {} before promoting", tc_dir.display()))?;
    }
    if let Err(e) = fs::rename(&staging, &tc_dir) {
        // Put the working install back before surfacing the failure.
        if had_previous {
            let _ = fs::rename(&retired, &tc_dir);
        }
        return Err(e)
            .with_context(|| format!("promote {} -> {}", staging.display(), tc_dir.display()));
    }
    let _ = fs::remove_dir_all(&retired);

    // Write active version and the bundle this install honoured.
    fs::write(cache_dir.join("active"), &release.version)
        .with_context(|| format!("failed to write active file in {}", cache_dir.display()))?;
    fs::write(cache_dir.join("active-bundle"), bundle_id)
        .with_context(|| format!("failed to write active-bundle in {}", cache_dir.display()))?;

    let current_voxup = std::env::current_exe().context("cannot get current exe path")?;
    let voxup_canonical = bin_dir.join(crate::install_plan::exe_name("voxup"));
    let placed = place_tier_binaries(
        &tc_dir,
        &bin_dir,
        &home,
        &effective_binaries,
        &current_voxup,
        &voxup_canonical,
    )?;

    if crate::install_plan::tier_includes_desktop(&profiles, profile)? {
        install_desktop_component(&client, &release, &checksums, &home, &bin_dir, &profiles)
            .await?;
    }

    let mut installed_plugins = Vec::new();
    if opts.ml {
        installed_plugins = install_ml_plugins(&client, &release, &checksums, &home).await?;
    }

    match crate::uninstall::prune_old_toolchains(
        &cache_dir,
        crate::uninstall::DEFAULT_KEEP_PREVIOUS,
    ) {
        Ok(pruned) if !pruned.is_empty() => {
            info!("Pruned {} previous toolchain(s)", pruned.len());
        }
        Ok(_) => {}
        Err(e) => warn!("toolchain prune skipped: {e}"),
    }

    // Persistent PATH — skipped when `--no-modify-path` is set (packaging / CI).
    let modified = if opts.no_modify_path {
        info!("--no-modify-path: leaving shell profiles untouched");
        Vec::new()
    } else {
        crate::shell::add_to_path(&home, &bin_dir)
    };
    if !opts.no_modify_path && modified.is_empty() {
        info!(
            "No shell profiles found. Add {} to your PATH manually.",
            bin_dir.display()
        );
    } else if !modified.is_empty() {
        info!("Updated {} shell profile(s).", modified.len());
    }

    println!("\n✅ Vox {} installed!", release.version);
    println!("   tier:   {profile} (bundle {bundle_id})");
    for p in &placed {
        println!("   bin:    {}", p.display());
    }
    for (plugin_id, plugin_dir) in &installed_plugins {
        println!("   plugin: {} ({})", plugin_id, plugin_dir.display());
    }
    if crate::install_plan::tier_includes_desktop(&profiles, profile).unwrap_or(false) {
        let gui_name = crate::install_plan::exe_name(
            profiles
                .desktop
                .as_ref()
                .map(|d| d.binary.as_str())
                .unwrap_or("vox-gui"),
        );
        let gui = bin_dir.join(&gui_name);
        if gui.exists() {
            println!("   gui:    {}", gui.display());
            println!("   launch: vox gui   (alias: vox axis)");
        }
    }
    println!("   voxup:  {}", voxup_canonical.display());
    if let Some(secondary) = cargo_vox_path(&home)
        && secondary.exists()
    {
        println!(
            "   also:   {} (hardlink of ~/.vox/bin/vox — same inode; \
             not a second copy)",
            secondary.display()
        );
    }
    println!("   Run: vox --version");
    // Name the profile that was actually modified. Hardcoding ~/.bashrc told
    // macOS users (zsh by default, and where voxup now creates ~/.zshrc on a
    // pristine account) to source a file it had not touched — and which usually
    // does not exist there.
    if opts.no_modify_path {
        println!(
            "   --no-modify-path: add {} to PATH yourself, then restart your shell",
            bin_dir.display()
        );
    } else {
        match modified.first() {
            Some(profile) => println!("   Restart your shell or: source {}", profile.display()),
            None => println!(
                "   Add {} to your PATH, then restart your shell",
                bin_dir.display()
            ),
        }
    }
    Ok(())
}

fn cargo_vox_path(home: &Path) -> Option<std::path::PathBuf> {
    Some(
        home.join(".cargo")
            .join("bin")
            .join(crate::install_plan::exe_name("vox")),
    )
}

/// Download, verify, extract, and install the Axis desktop payload for this host.
///
/// Fails closed when the release has no matching `axis-…` asset — default/full
/// tiers must not report success without the desktop component.
async fn install_desktop_component(
    client: &reqwest::Client,
    release: &crate::channel::ReleaseInfo,
    checksums: &std::collections::HashMap<String, String>,
    home: &Path,
    bin_dir: &Path,
    profiles: &crate::profiles::Profiles,
) -> Result<()> {
    let spec = profiles
        .desktop
        .as_ref()
        .context("tier includes desktop but profiles.v1.yaml has no top-level desktop: block")?;
    let target = crate::desktop::host_target_triple();
    let available: Vec<&str> = release.assets.iter().map(|a| a.name.as_str()).collect();
    let archive_name = crate::desktop::select_desktop_asset_name(
        &spec.asset_prefix,
        &release.tag,
        target,
        &available,
    )?;
    let ar_asset = release
        .find_asset(&archive_name)
        .expect("selected desktop asset must exist in release.assets");
    // Desktop hashes may live in checksums.txt (combined release) or the
    // separate axis-checksums.txt asset produced by release-gui.yml.
    let mut merged = checksums.clone();
    if !merged.contains_key(&archive_name)
        && let Some(axis_ck) = release.find_asset("axis-checksums.txt")
    {
        let ck_bytes = crate::download::fetch_bytes(client, &axis_ck.browser_download_url).await?;
        let ck_text =
            String::from_utf8(ck_bytes).context("axis-checksums.txt is not valid UTF-8")?;
        for (k, v) in crate::download::parse_checksums(&ck_text) {
            merged.entry(k).or_insert(v);
        }
    }
    let expected_hash = merged.get(&archive_name).with_context(|| {
        format!(
            "No checksum for desktop archive '{archive_name}' in checksums.txt or axis-checksums.txt"
        )
    })?;

    info!(
        "Downloading Axis desktop {} ({} bytes)…",
        archive_name, ar_asset.size
    );
    let ar_bytes = crate::download::fetch_bytes(client, &ar_asset.browser_download_url).await?;
    info!("Verifying Axis desktop SHA-256…");
    crate::download::verify_sha256(&ar_bytes, expected_hash)
        .with_context(|| format!("Integrity check failed for {archive_name}"))?;

    let staging = home
        .join(".vox")
        .join("desktop")
        .join(format!("{}.incoming", release.version));
    let _ = fs::remove_dir_all(&staging);
    crate::download::extract(&ar_bytes, &staging, &archive_name)?;
    crate::desktop::install_desktop_payload(&staging, home, bin_dir, spec, &release.tag)?;
    let _ = fs::remove_dir_all(&staging);
    Ok(())
}

/// Resolve the plugin install root, matching `vox_plugin_host::resolve_plugins_root`.
fn resolve_plugins_root(home: &Path) -> std::path::PathBuf {
    if let Ok(p) = std::env::var("VOX_PLUGINS_DIR")
        && !p.trim().is_empty()
    {
        return std::path::PathBuf::from(p);
    }
    dirs::data_local_dir()
        .map(|p| p.join("vox").join("plugins"))
        .unwrap_or_else(|| home.join(".vox").join("plugins"))
}

fn has_nvidia_gpu() -> bool {
    if Path::new("/dev/nvidiactl").exists() {
        return true;
    }
    std::process::Command::new("nvidia-smi")
        .arg("-L")
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .status()
        .is_ok_and(|s| s.success())
}

/// Select the ML/speech plugin release assets to install for `triple`.
///
/// On Linux x86_64, chooses `mens-candle-cuda` when `prefer_cuda` is true and
/// the asset exists, otherwise falling back to `mens-candle-cpu` so hosts
/// without NVIDIA drivers do not pull an unloadable CUDA plugin.
pub(crate) fn select_ml_plugin_assets<'a>(
    release: &'a crate::channel::ReleaseInfo,
    triple: &str,
    prefer_cuda: bool,
) -> Vec<(&'static str, &'a crate::channel::GhAsset)> {
    let mut selected = Vec::new();
    let candidates = crate::profiles::ml_plugin_ids_for_triple(triple);
    let mut ml_backend_picked = false;

    for &id in candidates {
        if triple == "linux-x86_64" && (id == "mens-candle-cuda" || id == "mens-candle-cpu") {
            if ml_backend_picked {
                continue;
            }
            if id == "mens-candle-cuda" && !prefer_cuda {
                continue;
            }
        }
        if let Some(asset) = crate::channel::resolve_plugin_asset(release, id, triple) {
            if id == "mens-candle-cuda" || id == "mens-candle-cpu" {
                ml_backend_picked = true;
            }
            selected.push((id, asset));
        }
    }
    selected
}

/// Place an extracted plugin directory (`Plugin.toml` + cdylib) into
/// `<plugins_root>/<id>/<version>/`.
pub(crate) fn install_plugin_from_staging(
    staging: &Path,
    plugins_root: &Path,
) -> Result<(String, std::path::PathBuf)> {
    let manifest_path = staging.join("Plugin.toml");
    let raw = fs::read_to_string(&manifest_path)
        .with_context(|| format!("missing Plugin.toml in {}", staging.display()))?;
    let manifest: toml::Value =
        toml::from_str(&raw).with_context(|| format!("parse {}", manifest_path.display()))?;
    let plugin_tbl = manifest
        .get("plugin")
        .and_then(|v| v.as_table())
        .context("Plugin.toml missing [plugin] table")?;
    let id = plugin_tbl
        .get("id")
        .and_then(|v| v.as_str())
        .filter(|s| !s.is_empty())
        .context("Plugin.toml missing plugin.id")?
        .to_string();
    let version = plugin_tbl
        .get("version")
        .and_then(|v| v.as_str())
        .filter(|s| !s.is_empty())
        .context("Plugin.toml missing plugin.version")?
        .to_string();

    if !crate::channel::is_safe_single_segment(&id, false) {
        bail!("refusing unsafe plugin id {id:?}");
    }
    if !crate::channel::is_safe_single_segment(&version, false) {
        bail!("refusing unsafe plugin version {version:?}");
    }

    let dest = plugins_root.join(&id).join(&version);
    fs::create_dir_all(&dest).with_context(|| format!("create {}", dest.display()))?;
    copy_dir_recursive(staging, &dest)?;
    Ok((id, dest))
}

fn copy_dir_recursive(src: &Path, dst: &Path) -> Result<()> {
    for entry in fs::read_dir(src).with_context(|| format!("read {}", src.display()))? {
        let entry = entry?;
        let ty = entry.file_type()?;
        let entry_path = entry.path();
        if ty.is_symlink() {
            bail!(
                "refusing symlink entry in plugin staging dir: {}",
                entry_path.display()
            );
        }
        let target = dst.join(entry.file_name());
        if ty.is_dir() {
            fs::create_dir_all(&target).with_context(|| format!("create {}", target.display()))?;
            copy_dir_recursive(&entry_path, &target)?;
        } else if ty.is_file() {
            fs::copy(&entry_path, &target).with_context(|| {
                format!("copy {} -> {}", entry_path.display(), target.display())
            })?;
        } else {
            bail!(
                "unsupported entry type in plugin staging dir: {}",
                entry_path.display()
            );
        }
    }
    Ok(())
}

async fn install_ml_plugins(
    client: &reqwest::Client,
    release: &crate::channel::ReleaseInfo,
    checksums: &std::collections::HashMap<String, String>,
    home: &Path,
) -> Result<Vec<(String, std::path::PathBuf)>> {
    let target = env!("TARGET");
    let Some(triple) = crate::profiles::plugin_triple_for_target(target) else {
        warn!("--ml: no plugin triple mapping for target '{target}'; skipping plugin zips");
        return Ok(Vec::new());
    };
    let assets = select_ml_plugin_assets(release, triple, has_nvidia_gpu());
    if assets.is_empty() {
        warn!(
            "--ml: no ML plugin archives matched triple '{triple}' in release {}",
            release.tag
        );
        return Ok(Vec::new());
    }

    let plugins_root = resolve_plugins_root(home);
    let mut installed = Vec::new();
    for (id, asset) in assets {
        let expected_hash = checksums.get(&asset.name).with_context(|| {
            format!(
                "No checksum for ML plugin archive '{}' in checksums.txt",
                asset.name
            )
        })?;
        info!(
            "Downloading ML plugin {} ({}, {} bytes)…",
            id, asset.name, asset.size
        );
        let bytes = crate::download::fetch_bytes(client, &asset.browser_download_url).await?;
        crate::download::verify_sha256(&bytes, expected_hash)
            .with_context(|| format!("Integrity check failed for {}", asset.name))?;
        info!("Checksum OK: {}", asset.name);

        let staging = home
            .join(".vox")
            .join("plugins-staging")
            .join(format!("{id}-{}.incoming", release.version));
        let _ = fs::remove_dir_all(&staging);
        crate::download::extract(&bytes, &staging, &asset.name)?;
        let (installed_id, dest) = install_plugin_from_staging(&staging, &plugins_root)?;
        let _ = fs::remove_dir_all(&staging);
        installed.push((installed_id, dest));
    }
    Ok(installed)
}

/// Place each binary the tier ships, plus `voxup` itself (so uninstall works
/// even for `minimal`). `vox` also gets the disclosed `~/.cargo/bin/vox` hardlink, and
/// brings its daemon, which is in the same archive and in no tier list.
pub(crate) fn place_tier_binaries(
    tc_dir: &Path,
    bin_dir: &Path,
    home: &Path,
    binaries: &[String],
    current_voxup: &Path,
    voxup_canonical: &Path,
) -> Result<Vec<std::path::PathBuf>> {
    let mut placed = Vec::new();
    for binary in binaries {
        if binary == "voxup" {
            continue;
        }
        let exe = crate::install_plan::exe_name(binary);
        let extracted = tc_dir.join(&exe);
        if !extracted.exists() {
            bail!(
                "Extraction succeeded but '{exe}' (tier binary '{binary}') not found in {}",
                tc_dir.display()
            );
        }
        let dest = bin_dir.join(&exe);
        if binary == "vox" {
            // First, so that a daemon that cannot be replaced leaves `vox` as it was.
            let daemon = place_daemon(tc_dir, bin_dir)?;
            let secondary = cargo_vox_path(home).expect("cargo path");
            place_binaries(
                &extracted,
                &dest,
                &secondary,
                current_voxup,
                voxup_canonical,
            )
            .with_context(|| match &daemon {
                Some(daemon) => format!(
                    "could not finish installing vox. {} is already the new version, so the two \
                     may not match; run voxup again",
                    daemon.display()
                ),
                None => "could not finish installing vox".to_string(),
            })?;
            placed.extend(daemon);
        } else {
            if let Some(parent) = dest.parent() {
                fs::create_dir_all(parent)?;
            }
            replace_file(&extracted, &dest)?;
        }
        placed.push(dest);
    }
    // Always leave a current voxup on the allowlisted bin dir, even if the
    // tier already listed it (overwrite with the running installer).
    if let Some(parent) = voxup_canonical.parent() {
        fs::create_dir_all(parent)?;
    }
    replace_file(current_voxup, voxup_canonical)?;
    info!("voxup installed at {}", voxup_canonical.display());
    Ok(placed)
}

/// Place `vox-orchestrator-d`, which `vox` starts for MCP tool calls, if the unpacked
/// `vox` archive has it. Older releases do not.
fn place_daemon(tc_dir: &Path, bin_dir: &Path) -> Result<Option<std::path::PathBuf>> {
    let exe = crate::install_plan::exe_name("vox-orchestrator-d");
    let extracted = tc_dir.join(&exe);
    if !extracted.exists() {
        return Ok(None);
    }
    fs::create_dir_all(bin_dir)?;
    let dest = bin_dir.join(&exe);
    let replaced = dest.exists();
    replace_file(&extracted, &dest).with_context(|| {
        let mut hint = format!("could not replace {}; vox was not changed", dest.display());
        if cfg!(windows) {
            hint.push_str(
                ". The background program vox-orchestrator-d may still be running. Stop it in \
                 PowerShell with `Stop-Process -Name vox-orchestrator-d`, then run voxup again",
            );
        }
        hint
    })?;
    if replaced {
        println!(
            "A vox-orchestrator-d that is already running stays on the old version until it is \
             stopped or the computer restarts."
        );
    }
    Ok(Some(dest))
}

/// A real `vox` executable is multi-megabyte; the legacy proxy stub this
/// replaced was a tiny shell/batch script. Anything below this size is treated
/// as "not a real binary" (a stub or placeholder to be overwritten).
const MIN_REAL_BINARY_BYTES: u64 = 64 * 1024;

/// True when `path` is an existing file large enough to be a real `vox` binary
/// (not the legacy echo-stub proxy).
pub(crate) fn is_real_binary(path: &Path) -> bool {
    fs::metadata(path)
        .map(|m| m.is_file() && m.len() >= MIN_REAL_BINARY_BYTES)
        .unwrap_or(false)
}

/// Back **both** `canonical` (`~/.vox/bin/vox`) and `secondary`
/// (`~/.cargo/bin/vox`) with a single real binary, by hard-linking the two
/// paths to one inode.
///
/// The real bytes are sourced from whichever location already holds a real
/// binary (preferring `canonical`); they are placed at `canonical`, then
/// `secondary` is hard-linked to it. If hard-linking fails (e.g. the two paths
/// live on different volumes) it falls back to a copy and warns — the two would
/// then be able to drift, which `vox doctor`'s binary-SSOT check surfaces.
pub(crate) fn establish_single_binary(canonical: &Path, secondary: &Path) -> Result<()> {
    let source = if is_real_binary(canonical) {
        canonical.to_path_buf()
    } else if is_real_binary(secondary) {
        secondary.to_path_buf()
    } else {
        anyhow::bail!(
            "no real `vox` binary found at {} or {} — install one first \
             (`cargo install --locked --path crates/vox-cli`), then re-run `voxup install`",
            canonical.display(),
            secondary.display()
        );
    };

    if let Some(parent) = canonical.parent() {
        fs::create_dir_all(parent).ok();
    }
    if let Some(parent) = secondary.parent() {
        fs::create_dir_all(parent).ok();
    }

    // Ensure the real bytes live at the canonical path.
    if source != *canonical {
        replace_file(&source, canonical).with_context(|| {
            format!(
                "seed canonical binary {} from {}",
                canonical.display(),
                source.display()
            )
        })?;
    }

    // Point the secondary path at the canonical inode: one real binary, two paths.
    link_or_copy(canonical, secondary)
        .with_context(|| format!("link {} -> {}", secondary.display(), canonical.display()))?;

    info!(
        "vox binary unified: {} and {} now share one inode",
        canonical.display(),
        secondary.display()
    );
    Ok(())
}

/// Overwrite `dst` with a byte-for-byte copy of `src` (removing any prior stub).
/// Does nothing when both are the same file, as for `voxup update` run from
/// `~/.vox/bin`: removing `dst` would remove the source.
fn replace_file(src: &Path, dst: &Path) -> Result<()> {
    if let (Ok(src), Ok(dst)) = (src.canonicalize(), dst.canonicalize())
        && src == dst
    {
        return Ok(());
    }
    let beside = |suffix: &str| {
        let mut name = dst.file_name().unwrap_or_default().to_owned();
        name.push(suffix);
        dst.with_file_name(name)
    };
    // Copied beside `dst` first, so that a failed copy leaves the old file in place.
    let (new, old) = (beside(".new"), beside(".old"));
    let placed = fs::copy(src, &new).and_then(|_| {
        set_executable(&new);
        match fs::rename(&new, dst) {
            // Windows refuses to replace a running program but lets it be renamed.
            Err(_) if cfg!(windows) => {
                let _ = fs::remove_file(&old);
                fs::rename(dst, &old)?;
                fs::rename(&new, dst).inspect_err(|_| {
                    let _ = fs::rename(&old, dst);
                })?;
                let _ = fs::remove_file(&old); // fails while it runs; the next install retries
                Ok(())
            }
            renamed => renamed,
        }
    });
    if placed.is_err() {
        let _ = fs::remove_file(&new);
    }
    placed.with_context(|| format!("copy {} -> {}", src.display(), dst.display()))
}

/// Hard-link `dst` to `src`; fall back to a copy (with a warning) if that fails.
fn link_or_copy(src: &Path, dst: &Path) -> Result<()> {
    if dst.exists() {
        fs::remove_file(dst).with_context(|| format!("remove {}", dst.display()))?;
    }
    match fs::hard_link(src, dst) {
        Ok(()) => Ok(()),
        Err(e) => {
            warn!(
                "could not hard-link {} -> {} ({e}); copying instead — the two may drift",
                dst.display(),
                src.display()
            );
            fs::copy(src, dst)
                .with_context(|| format!("copy {} -> {}", src.display(), dst.display()))?;
            set_executable(dst);
            Ok(())
        }
    }
}

/// Mark `path` executable on Unix; a no-op on Windows.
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
    let _ = path;
}

// Removed run_proxy (now in proxy.rs)

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    fn write_fake_binary(path: &Path, byte: u8) {
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, vec![byte; (MIN_REAL_BINARY_BYTES + 1) as usize]).unwrap();
    }

    #[test]
    fn staging_dir_keeps_full_dotted_version_and_does_not_collide() {
        let cache_dir = Path::new("/cache");
        let staging_070 = staging_dir_for(cache_dir, "0.7.0");
        let staging_075 = staging_dir_for(cache_dir, "0.7.5");
        assert_eq!(
            staging_070.file_name().unwrap().to_str().unwrap(),
            "vox-0.7.0.incoming"
        );
        assert_ne!(
            staging_070, staging_075,
            "distinct patch versions must not collide"
        );
    }

    #[test]
    fn is_real_binary_rejects_stub_accepts_large() {
        let dir = tempdir().unwrap();
        let stub = dir.path().join("vox-stub");
        fs::write(&stub, b"@echo off\r\necho Vox Proxy Wrapper\r\n").unwrap();
        assert!(!is_real_binary(&stub));

        let real = dir.path().join("vox-real");
        write_fake_binary(&real, 0xAB);
        assert!(is_real_binary(&real));

        assert!(!is_real_binary(&dir.path().join("does-not-exist")));
    }

    #[test]
    fn establish_unifies_both_paths_to_one_real_binary() {
        let dir = tempdir().unwrap();
        let canonical = dir.path().join("vox-bin").join("vox");
        let cargo = dir.path().join("cargo-bin").join("vox");
        // Only the cargo location has a real binary to start.
        write_fake_binary(&cargo, 0x42);

        establish_single_binary(&canonical, &cargo).unwrap();

        // Both exist, are real, and hold identical bytes.
        assert!(is_real_binary(&canonical));
        assert!(is_real_binary(&cargo));
        assert_eq!(fs::read(&canonical).unwrap(), fs::read(&cargo).unwrap());

        // On Unix we can assert they share one inode (true hard link).
        #[cfg(unix)]
        {
            use std::os::unix::fs::MetadataExt;
            assert_eq!(
                fs::metadata(&canonical).unwrap().ino(),
                fs::metadata(&cargo).unwrap().ino()
            );
        }
    }

    #[test]
    fn establish_overwrites_stub_at_canonical() {
        let dir = tempdir().unwrap();
        let canonical = dir.path().join("vox-bin").join("vox");
        let cargo = dir.path().join("cargo-bin").join("vox");
        // Canonical holds a stub; cargo holds the real binary.
        fs::create_dir_all(canonical.parent().unwrap()).unwrap();
        fs::write(&canonical, b"echo stub").unwrap();
        write_fake_binary(&cargo, 0x7E);

        establish_single_binary(&canonical, &cargo).unwrap();

        assert!(is_real_binary(&canonical));
        assert_eq!(fs::read(&canonical).unwrap(), fs::read(&cargo).unwrap());
    }

    #[test]
    fn establish_errors_when_no_real_binary_present() {
        let dir = tempdir().unwrap();
        let canonical = dir.path().join("vox-bin").join("vox");
        let cargo = dir.path().join("cargo-bin").join("vox");
        // Both are stubs (too small).
        fs::create_dir_all(canonical.parent().unwrap()).unwrap();
        fs::write(&canonical, b"stub").unwrap();
        let err = establish_single_binary(&canonical, &cargo).unwrap_err();
        assert!(err.to_string().contains("no real `vox` binary"));
    }

    #[test]
    fn place_tier_binaries_places_only_listed_bins() {
        let dir = tempdir().unwrap();
        let exe_lt = crate::install_plan::exe_name("vox-langtool");
        let voxup_exe = crate::install_plan::exe_name("voxup");
        let tc_dir = dir.path().join("tc");
        write_fake_binary(&tc_dir.join(daemon_exe()), 0x44);
        write_fake_binary(&tc_dir.join(&exe_lt), 0x11);
        write_fake_binary(&tc_dir.join(crate::install_plan::exe_name("vox")), 0x22);
        write_fake_binary(
            &tc_dir.join(crate::install_plan::exe_name("vox-ml-cli")),
            0x33,
        );
        let fake_voxup = dir.path().join(&voxup_exe);
        write_fake_binary(&fake_voxup, 0xBB);
        let bin_dir = dir.path().join("bin");
        let home = dir.path().join("home");
        let voxup_canonical = bin_dir.join(&voxup_exe);

        let placed = place_tier_binaries(
            &tc_dir,
            &bin_dir,
            &home,
            &["vox-langtool".to_string()],
            &fake_voxup,
            &voxup_canonical,
        )
        .unwrap();

        assert_eq!(placed.len(), 1);
        assert!(bin_dir.join(&exe_lt).exists());
        assert!(!bin_dir.join(crate::install_plan::exe_name("vox")).exists());
        assert!(
            !bin_dir
                .join(crate::install_plan::exe_name("vox-ml-cli"))
                .exists()
        );
        assert!(
            !bin_dir.join(daemon_exe()).exists(),
            "the daemon only comes with vox"
        );
        assert!(voxup_canonical.exists(), "voxup is always placed");
        assert!(
            !home
                .join(".cargo")
                .join("bin")
                .join(crate::install_plan::exe_name("vox"))
                .exists()
        );
    }

    fn daemon_exe() -> String {
        crate::install_plan::exe_name("vox-orchestrator-d")
    }

    /// Place the tier `[vox]` from `dir/tc` into `dir/bin`, with a fake home in `dir`
    /// and `running_voxup` as the program doing it.
    fn place_vox_tier(dir: &Path, running_voxup: &Path) -> Result<Vec<std::path::PathBuf>> {
        let vox = crate::install_plan::exe_name("vox");
        write_fake_binary(&dir.join("tc").join(vox), 0x22);
        let bin_dir = dir.join("bin");
        place_tier_binaries(
            &dir.join("tc"),
            &bin_dir,
            &dir.join("home"),
            &["vox".to_string()],
            running_voxup,
            &bin_dir.join(crate::install_plan::exe_name("voxup")),
        )
    }

    fn downloaded_voxup(dir: &Path) -> std::path::PathBuf {
        let voxup = dir.join("download").join("voxup");
        write_fake_binary(&voxup, 0xBB);
        voxup
    }

    #[test]
    fn place_tier_binaries_places_the_daemon_from_the_vox_archive() {
        let dir = tempdir().unwrap();
        let daemon = dir.path().join("bin").join(daemon_exe());
        write_fake_binary(&daemon, 0x01);
        write_fake_binary(&dir.path().join("tc").join(daemon_exe()), 0x44);

        let placed = place_vox_tier(dir.path(), &downloaded_voxup(dir.path())).unwrap();

        assert!(placed.contains(&daemon), "{placed:?}");
        assert_eq!(fs::read(&daemon).unwrap()[0], 0x44, "the old one stayed");
    }

    #[test]
    fn place_tier_binaries_accepts_an_older_archive_without_the_daemon() {
        let dir = tempdir().unwrap();
        let placed = place_vox_tier(dir.path(), &downloaded_voxup(dir.path())).unwrap();
        assert_eq!(placed.len(), 1, "{placed:?}");
        assert!(!dir.path().join("bin").join(daemon_exe()).exists());
    }

    #[test]
    fn place_tier_binaries_leaves_vox_alone_when_the_daemon_is_stuck() {
        let dir = tempdir().unwrap();
        let bin_dir = dir.path().join("bin");
        let vox = bin_dir.join(crate::install_plan::exe_name("vox"));
        write_fake_binary(&vox, 0x01);
        write_fake_binary(&dir.path().join("tc").join(daemon_exe()), 0x44);
        // Neither a delete nor a rename gets a full directory out of the way.
        for name in [daemon_exe(), format!("{}.old", daemon_exe())] {
            write_fake_binary(&bin_dir.join(name).join("file"), 0x02);
        }

        let err = place_vox_tier(dir.path(), &downloaded_voxup(dir.path())).unwrap_err();

        let err = format!("{err:#}");
        assert!(err.contains("vox-orchestrator-d"), "{err}");
        assert_eq!(
            err.contains("Stop-Process -Name vox-orchestrator-d"),
            cfg!(windows),
            "{err}"
        );
        assert_eq!(fs::read(&vox).unwrap()[0], 0x01, "vox was replaced");
    }

    #[test]
    fn place_tier_binaries_says_that_the_daemon_is_new_when_vox_is_stuck() {
        let dir = tempdir().unwrap();
        let bin_dir = dir.path().join("bin");
        write_fake_binary(&dir.path().join("tc").join(daemon_exe()), 0x44);
        let vox = crate::install_plan::exe_name("vox");
        for name in [vox.clone(), format!("{vox}.old")] {
            write_fake_binary(&bin_dir.join(name).join("file"), 0x02);
        }

        let err = place_vox_tier(dir.path(), &downloaded_voxup(dir.path())).unwrap_err();

        let err = format!("{err:#}");
        assert!(err.contains("vox-orchestrator-d"), "{err}");
        assert!(err.contains("run voxup again"), "{err}");
    }

    #[test]
    fn replace_file_keeps_the_old_file_when_the_copy_fails() {
        let dir = tempdir().unwrap();
        let dst = dir.path().join("vox");
        fs::write(&dst, "old").unwrap();
        // Stands for a full disk: a folder cannot be copied as a file.
        let src = dir.path().join("src");
        fs::create_dir(&src).unwrap();
        replace_file(&src, &dst).unwrap_err();
        assert_eq!(fs::read_to_string(&dst).unwrap(), "old");
        assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 2, "left a file");
    }

    /// `voxup update` runs from the very path that voxup is placed at.
    #[test]
    fn place_tier_binaries_keeps_the_running_voxup_when_it_is_already_in_place() {
        let dir = tempdir().unwrap();
        let voxup = dir
            .path()
            .join("bin")
            .join(crate::install_plan::exe_name("voxup"));
        write_fake_binary(&voxup, 0xBB);

        let placed = place_vox_tier(dir.path(), &voxup);

        assert!(voxup.exists(), "voxup deleted itself: {placed:?}");
        placed.unwrap();
        assert!(is_real_binary(&voxup));
    }

    #[test]
    fn place_binaries_installs_extracted_vox_not_running_voxup() {
        let dir = tempdir().unwrap();
        let exe = if cfg!(windows) { "vox.exe" } else { "vox" };
        let voxup_exe = if cfg!(windows) { "voxup.exe" } else { "voxup" };

        // The extracted vox binary — byte 0xAA identifies it
        let tc_dir = dir.path().join("toolchains").join("vox-1.0.0");
        let extracted_vox = tc_dir.join(exe);
        write_fake_binary(&extracted_vox, 0xAA);

        // A fake "running voxup" — byte 0xBB identifies it
        let fake_voxup = dir.path().join(voxup_exe);
        write_fake_binary(&fake_voxup, 0xBB);

        let canonical = dir.path().join("bin").join(exe);
        let secondary = dir.path().join("cargo-bin").join(exe);
        let voxup_canonical = dir.path().join("bin").join(voxup_exe);

        place_binaries(
            &extracted_vox,
            &canonical,
            &secondary,
            &fake_voxup,
            &voxup_canonical,
        )
        .unwrap();

        // ~/.vox/bin/vox must contain the extracted vox bytes (0xAA), not voxup bytes (0xBB)
        let canonical_bytes = fs::read(&canonical).unwrap();
        assert!(
            canonical_bytes.iter().all(|&b| b == 0xAA),
            "~/.vox/bin/vox must be the extracted vox binary, not voxup"
        );

        // ~/.vox/bin/voxup must contain the voxup bytes (0xBB)
        let voxup_bytes = fs::read(&voxup_canonical).unwrap();
        assert!(
            voxup_bytes.iter().all(|&b| b == 0xBB),
            "~/.vox/bin/voxup must be the running voxup binary"
        );
    }

    #[test]
    fn select_ml_plugin_assets_resolves_rc_metal_and_linux_cpu_fallback() {
        let mac_rc = crate::channel::ReleaseInfo {
            tag: "v0.7.0-rc.5".into(),
            version: "0.7.0-rc.5".into(),
            assets: vec![
                crate::channel::GhAsset {
                    name: "mens-candle-metal-v0.7.0-macos-aarch64.zip".into(),
                    browser_download_url: "https://example.com/metal.zip".into(),
                    size: 100,
                },
                crate::channel::GhAsset {
                    name: "oratio-v0.7.0-macos-aarch64.zip".into(),
                    browser_download_url: "https://example.com/oratio.zip".into(),
                    size: 100,
                },
            ],
        };
        let picked = select_ml_plugin_assets(&mac_rc, "macos-aarch64", false);
        assert_eq!(picked.len(), 2);
        assert_eq!(picked[0].0, "mens-candle-metal");
        assert_eq!(
            picked[0].1.name,
            "mens-candle-metal-v0.7.0-macos-aarch64.zip"
        );
        assert_eq!(picked[1].0, "oratio");

        let linux_rc = crate::channel::ReleaseInfo {
            tag: "v0.7.0-rc.5".into(),
            version: "0.7.0-rc.5".into(),
            assets: vec![
                crate::channel::GhAsset {
                    name: "mens-candle-cuda-v0.7.0-linux-x86_64.zip".into(),
                    browser_download_url: "https://example.com/cuda.zip".into(),
                    size: 100,
                },
                crate::channel::GhAsset {
                    name: "mens-candle-cpu-v0.7.0-linux-x86_64.zip".into(),
                    browser_download_url: "https://example.com/cpu.zip".into(),
                    size: 100,
                },
            ],
        };
        let cpu_only = select_ml_plugin_assets(&linux_rc, "linux-x86_64", false);
        assert_eq!(cpu_only.len(), 1);
        assert_eq!(cpu_only[0].0, "mens-candle-cpu");

        let with_cuda = select_ml_plugin_assets(&linux_rc, "linux-x86_64", true);
        assert_eq!(with_cuda.len(), 1);
        assert_eq!(with_cuda[0].0, "mens-candle-cuda");
    }

    #[test]
    fn install_plugin_from_staging_places_manifest_and_dylib() {
        let tmp = tempdir().unwrap();
        let staging = tmp.path().join("staging");
        let plugins_root = tmp.path().join("plugins");
        fs::create_dir_all(&staging).unwrap();
        fs::write(
            staging.join("Plugin.toml"),
            "[plugin]\nid = \"mens-candle-metal\"\nversion = \"0.7.0\"\n",
        )
        .unwrap();
        fs::write(staging.join("libmens.dylib"), b"dylib-bytes").unwrap();

        let (id, dest) = install_plugin_from_staging(&staging, &plugins_root).unwrap();
        assert_eq!(id, "mens-candle-metal");
        assert_eq!(dest, plugins_root.join("mens-candle-metal").join("0.7.0"));
        assert!(dest.join("Plugin.toml").is_file());
        assert_eq!(
            fs::read(dest.join("libmens.dylib")).unwrap(),
            b"dylib-bytes"
        );
    }

    #[test]
    fn install_plugin_from_staging_rejects_unsafe_plugin_ids_and_versions() {
        let tmp = tempdir().unwrap();
        let plugins_root = tmp.path().join("plugins");

        for bad_id in [".", "..", "C:foo", "bad/id", "bad\\id", "foo..bar"] {
            let staging = tmp.path().join("staging_bad_id");
            let _ = fs::remove_dir_all(&staging);
            fs::create_dir_all(&staging).unwrap();
            fs::write(
                staging.join("Plugin.toml"),
                format!("[plugin]\nid = {bad_id:?}\nversion = \"0.7.0\"\n"),
            )
            .unwrap();
            let err = install_plugin_from_staging(&staging, &plugins_root).unwrap_err();
            assert!(
                err.to_string().contains("unsafe plugin id"),
                "id {bad_id:?} produced unexpected error: {err}"
            );
        }

        for bad_ver in [".", "..", "0.7.0+meta", "0.7.0/1", "C:1.0"] {
            let staging = tmp.path().join("staging_bad_ver");
            let _ = fs::remove_dir_all(&staging);
            fs::create_dir_all(&staging).unwrap();
            fs::write(
                staging.join("Plugin.toml"),
                format!("[plugin]\nid = \"mens-candle-metal\"\nversion = {bad_ver:?}\n"),
            )
            .unwrap();
            let err = install_plugin_from_staging(&staging, &plugins_root).unwrap_err();
            assert!(
                err.to_string().contains("unsafe plugin version"),
                "version {bad_ver:?} produced unexpected error: {err}"
            );
        }
    }

    #[test]
    fn install_plugin_from_staging_copies_nested_subdirectories() {
        let tmp = tempdir().unwrap();
        let staging = tmp.path().join("staging");
        let plugins_root = tmp.path().join("plugins");
        fs::create_dir_all(staging.join("assets").join("models")).unwrap();
        fs::write(
            staging.join("Plugin.toml"),
            "[plugin]\nid = \"oratio\"\nversion = \"0.7.0-rc.5\"\n",
        )
        .unwrap();
        fs::write(
            staging.join("assets").join("models").join("weights.bin"),
            b"nested-weights",
        )
        .unwrap();

        let (id, dest) = install_plugin_from_staging(&staging, &plugins_root).unwrap();
        assert_eq!(id, "oratio");
        assert_eq!(
            fs::read(dest.join("assets").join("models").join("weights.bin")).unwrap(),
            b"nested-weights"
        );
    }

    #[cfg(unix)]
    #[test]
    fn install_plugin_from_staging_rejects_symlinks() {
        let tmp = tempdir().unwrap();
        let staging = tmp.path().join("staging");
        let plugins_root = tmp.path().join("plugins");
        fs::create_dir_all(&staging).unwrap();
        fs::write(
            staging.join("Plugin.toml"),
            "[plugin]\nid = \"oratio\"\nversion = \"0.7.0\"\n",
        )
        .unwrap();
        std::os::unix::fs::symlink("/etc/passwd", staging.join("sneaky")).unwrap();

        let err = install_plugin_from_staging(&staging, &plugins_root).unwrap_err();
        assert!(
            err.to_string().contains("symlink"),
            "expected symlink rejection, got: {err}"
        );
    }
}
