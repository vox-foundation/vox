//! Toolchain upgrade: release lane (checksum-verified binary via `self_update`) and repo lane
//! (`commands::repo_upgrade`). Does not touch `Vox.toml` / `vox.lock`. See `vox upgrade` in CLI docs.

use crate::cli_args::{UpgradeLane, UpgradeReleaseProvider, UpgradeToolchainArgs};
use crate::utils::install_policy::{DEFAULT_RELEASE_GITHUB_OWNER, DEFAULT_RELEASE_GITHUB_REPO};
use anyhow::{Context, Result, anyhow};
use self_update::{
    ArchiveKind, Compression, Download, Extract, Move, TempDir,
    backends::{github, gitlab},
    update::{Release, ReleaseAsset, ReleaseUpdate},
};
use self_update::{get_target, version};
use semver::Version;
use std::path::{Path, PathBuf};

/// Blocking entry (call from `spawn_blocking`).
pub fn run_toolchain_upgrade(args: &UpgradeToolchainArgs, json_output: bool) -> Result<()> {
    if args.lane == UpgradeLane::Repo {
        return crate::commands::repo_upgrade::run_repo_upgrade(args, json_output);
    }

    let triple = get_target().to_string();
    let current_str = env!("CARGO_PKG_VERSION");
    let current_ver = Version::parse(current_str)
        .map_err(|e| anyhow!("internal: CARGO_PKG_VERSION semver: {e}"))?;

    let provider = resolve_provider(args)?;
    let channel = normalize_channel(&args.channel)?;
    let allow_pre = args.allow_prerelease || matches!(channel, Channel::Next);

    let auth = AuthTokens {
        github: optional_env(&["GITHUB_TOKEN", "GH_TOKEN", "VOX_GITHUB_TOKEN"]),
        gitlab: optional_env(&["GITLAB_TOKEN", "VOX_GITLAB_TOKEN"]),
    };

    let outcome = resolve_candidate(
        &provider,
        &triple,
        current_str,
        &current_ver,
        args,
        channel,
        allow_pre,
        &auth,
    )
    .map_err(map_self_update)?;

    let candidate = match outcome {
        CandidateOutcome::Found(c) => c,
        CandidateOutcome::NoUpdate => {
            return emit_up_to_date(json_output, current_str, &triple, provider.describe());
        }
        CandidateOutcome::NoReleases => {
            return emit_no_releases(json_output, &triple, provider.describe());
        }
    };

    if !args.apply {
        return emit_check_only(
            json_output,
            current_str,
            &candidate,
            &triple,
            provider.describe(),
        );
    }

    install_candidate(&candidate, &auth, json_output, current_str, &triple)?;

    if json_output {
        println!(
            "{}",
            serde_json::json!({
                "toolchain_upgrade": {
                    "status": "installed",
                    "current_version": current_str,
                    "installed_version": candidate.release.version,
                    "asset": candidate.asset.name,
                    "target_triple": triple,
                    "source": provider.describe(),
                    "manifest_graph_touched": false,
                }
            })
        );
    } else {
        println!(
            "Installed vox {} for {} (was {}).",
            candidate.release.version, triple, current_str
        );
    }
    Ok(())
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Channel {
    Stable,
    Next,
}

fn normalize_channel(s: &str) -> Result<Channel> {
    match s.trim().to_ascii_lowercase().as_str() {
        "stable" => Ok(Channel::Stable),
        "next" => Ok(Channel::Next),
        other => Err(anyhow!(
            "unknown upgrade channel `{other}` (use `stable` or `next`)"
        )),
    }
}

#[derive(Clone, Debug)]
enum Provider {
    Github {
        owner: String,
        repo: String,
        api_base: Option<String>,
    },
    Gitlab {
        host: String,
        owner: String,
        repo: String,
    },
    Http {
        base: String,
        tag: String,
    },
}

impl Provider {
    fn describe(&self) -> serde_json::Value {
        match self {
            Provider::Github { owner, repo, .. } => {
                serde_json::json!({"kind": "github", "owner": owner, "repo": repo})
            }
            Provider::Gitlab { host, owner, repo } => {
                serde_json::json!({"kind": "gitlab", "host": host, "owner": owner, "repo": repo})
            }
            Provider::Http { base, tag } => {
                serde_json::json!({"kind": "http", "base": base, "tag": tag})
            }
        }
    }
}

#[derive(Clone, Debug)]
struct AuthTokens {
    github: Option<String>,
    gitlab: Option<String>,
}

#[derive(Clone, Debug)]
struct Candidate {
    release: Release,
    asset: ReleaseAsset,
    checksums_url: String,
}

fn resolve_provider(args: &UpgradeToolchainArgs) -> Result<Provider> {
    let from_env = std::env::var("VOX_UPGRADE_PROVIDER")
        .ok()
        .map(|s| s.to_ascii_lowercase());
    let src = args.provider.or_else(|| {
        from_env.as_deref().and_then(|e| match e {
            "gitlab" => Some(UpgradeReleaseProvider::Gitlab),
            "http" => Some(UpgradeReleaseProvider::Http),
            "github" => Some(UpgradeReleaseProvider::Github),
            _ => None,
        })
    });

    let repo_arg = args
        .repo
        .clone()
        .or_else(|| std::env::var("VOX_UPGRADE_REPO").ok());

    match src.unwrap_or(UpgradeReleaseProvider::Github) {
        UpgradeReleaseProvider::Http => {
            let base = args
                .base_url
                .clone()
                .or_else(|| std::env::var("VOX_UPGRADE_BASE_URL").ok())
                .ok_or_else(|| {
                    anyhow!("`--provider http` requires `--base-url` or `VOX_UPGRADE_BASE_URL`")
                })?;
            let tag = args
                .version
                .clone()
                .or_else(|| std::env::var("VOX_UPGRADE_VERSION").ok())
                .ok_or_else(|| {
                    anyhow!("`--provider http` requires `--version` (release tag) or `VOX_UPGRADE_VERSION`")
                })?;
            Ok(Provider::Http {
                base: base.trim_end_matches('/').to_string(),
                tag: normalize_tag(&tag),
            })
        }
        UpgradeReleaseProvider::Gitlab => {
            eprintln!(
                "warning: `--provider gitlab` is DEPRECATED (2026-06-03) and no longer supported. \
                 GitLab release upgrades will be removed in a future version; use `--provider github` \
                 (or `--provider http`) instead."
            );
            tracing::warn!("vox upgrade: deprecated GitLab release provider selected");
            let (owner, repo) = parse_owner_repo(
                &repo_arg,
                DEFAULT_RELEASE_GITHUB_OWNER,
                DEFAULT_RELEASE_GITHUB_REPO,
            )?;
            let host = args
                .gitlab_host
                .clone()
                .or_else(|| std::env::var("VOX_UPGRADE_GITLAB_HOST").ok())
                .unwrap_or_else(|| "https://gitlab.com".to_string());
            Ok(Provider::Gitlab {
                host: host.trim_end_matches('/').to_string(),
                owner,
                repo,
            })
        }
        UpgradeReleaseProvider::Github => {
            let (owner, repo) = parse_owner_repo(
                &repo_arg,
                DEFAULT_RELEASE_GITHUB_OWNER,
                DEFAULT_RELEASE_GITHUB_REPO,
            )?;
            let api_base = args
                .github_api_url
                .clone()
                .or_else(|| std::env::var("VOX_UPGRADE_GITHUB_API_URL").ok());
            Ok(Provider::Github {
                owner,
                repo,
                api_base,
            })
        }
    }
}

fn parse_owner_repo(
    repo: &Option<String>,
    def_owner: &str,
    def_repo: &str,
) -> Result<(String, String)> {
    let s = repo
        .clone()
        .unwrap_or_else(|| format!("{def_owner}/{def_repo}"));
    let mut it = s.splitn(2, '/');
    let owner = it
        .next()
        .filter(|o| !o.is_empty())
        .ok_or_else(|| anyhow!("invalid repo `{s}` (expected owner/repo)"))?
        .to_string();
    let repo_name = it
        .next()
        .filter(|r| !r.is_empty())
        .ok_or_else(|| anyhow!("invalid repo `{s}` (expected owner/repo)"))?
        .to_string();
    Ok((owner, repo_name))
}

fn optional_env(keys: &[&str]) -> Option<String> {
    for k in keys {
        if let Ok(v) = std::env::var(k) {
            let t = v.trim().to_string();
            if !t.is_empty() {
                return Some(t);
            }
        }
    }
    None
}

fn normalize_tag(v: &str) -> String {
    let v = v.trim();
    if v.starts_with('v') {
        v.to_string()
    } else {
        format!("v{v}")
    }
}

fn tag_prefix_for_urls(version_field: &str) -> String {
    // `Release.version` from self_update is tag without leading `v`.
    format!("v{version_field}")
}

fn map_self_update(e: self_update::errors::Error) -> anyhow::Error {
    anyhow!("toolchain upgrade: {e}")
}

/// Distinguishes "the provider has zero published releases" from "releases
/// exist but none are eligible for this version/channel/policy" — these are
/// different user-facing outcomes (a hard error vs. a normal up-to-date report).
#[derive(Debug)]
enum CandidateOutcome {
    Found(Candidate),
    NoUpdate,
    NoReleases,
}

/// True when `releases` reflects a provider with nothing published at all.
fn no_releases_published(releases: &[Release]) -> bool {
    releases.is_empty()
}

fn resolve_candidate(
    provider: &Provider,
    triple: &str,
    current_str: &str,
    current_ver: &Version,
    args: &UpgradeToolchainArgs,
    channel: Channel,
    allow_pre: bool,
    auth: &AuthTokens,
) -> Result<CandidateOutcome, self_update::errors::Error> {
    let allow_breaking = args.allow_breaking;

    if let Some(ver) = &args.version {
        let tag = normalize_tag(ver);
        return Ok(CandidateOutcome::Found(fetch_pinned(
            provider, triple, &tag, auth,
        )?));
    }

    match provider {
        Provider::Http { .. } => Ok(CandidateOutcome::NoUpdate),
        Provider::Github {
            owner,
            repo,
            api_base,
        } => {
            let mut list_b = github::ReleaseList::configure();
            list_b.repo_owner(owner).repo_name(repo).with_target(triple);
            if let Some(t) = &auth.github {
                list_b.auth_token(t);
            }
            if let Some(u) = api_base {
                list_b.with_url(u);
            }
            let mut releases = list_b.build()?.fetch()?;
            if no_releases_published(&releases) {
                return Ok(CandidateOutcome::NoReleases);
            }
            releases.sort_by(|a, b| cmp_release_versions(b, a));
            let picked = pick_from_releases_github(
                releases,
                triple,
                current_str,
                current_ver,
                channel,
                allow_pre,
                allow_breaking,
                owner,
                repo,
            )?;
            Ok(match picked {
                Some(c) => CandidateOutcome::Found(c),
                None => CandidateOutcome::NoUpdate,
            })
        }
        Provider::Gitlab { host, owner, repo } => {
            let mut list_b = gitlab::ReleaseList::configure();
            list_b.with_host(host);
            list_b.repo_owner(owner).repo_name(repo).with_target(triple);
            if let Some(t) = &auth.gitlab {
                list_b.auth_token(t);
            }
            let mut releases = list_b.build()?.fetch()?;
            if no_releases_published(&releases) {
                return Ok(CandidateOutcome::NoReleases);
            }
            releases.sort_by(|a, b| cmp_release_versions(b, a));
            let picked = pick_from_releases_gitlab(
                releases,
                triple,
                current_str,
                current_ver,
                channel,
                allow_pre,
                allow_breaking,
            )?;
            Ok(match picked {
                Some(c) => CandidateOutcome::Found(c),
                None => CandidateOutcome::NoUpdate,
            })
        }
    }
}

fn cmp_release_versions(a: &Release, b: &Release) -> std::cmp::Ordering {
    let va = Version::parse(&a.version).ok();
    let vb = Version::parse(&b.version).ok();
    match (va, vb) {
        (Some(a), Some(b)) => a.cmp(&b),
        _ => std::cmp::Ordering::Equal,
    }
}

fn release_eligible(
    rel: &Release,
    triple: &str,
    current_str: &str,
    current_ver: &Version,
    allow_pre: bool,
    allow_breaking: bool,
) -> Option<ReleaseAsset> {
    let ver_parsed = Version::parse(&rel.version).ok()?;
    if ver_parsed <= *current_ver {
        return None;
    }
    if !ver_parsed.pre.is_empty() && !allow_pre {
        return None;
    }
    let compatible = version::bump_is_compatible(current_str, &rel.version).unwrap_or(false);
    if !compatible && !allow_breaking {
        return None;
    }
    rel.asset_for(triple, Some("vox-"))
}

fn pick_from_releases_github(
    releases: Vec<Release>,
    triple: &str,
    current_str: &str,
    current_ver: &Version,
    _channel: Channel,
    allow_pre: bool,
    allow_breaking: bool,
    owner: &str,
    repo: &str,
) -> Result<Option<Candidate>, self_update::errors::Error> {
    for rel in releases {
        let Some(asset) = release_eligible(
            &rel,
            triple,
            current_str,
            current_ver,
            allow_pre,
            allow_breaking,
        ) else {
            continue;
        };
        let tag = tag_prefix_for_urls(&rel.version);
        let checksums_url = github_checksums_url(owner, repo, &tag);
        return Ok(Some(Candidate {
            release: rel,
            asset,
            checksums_url,
        }));
    }
    Ok(None)
}

fn pick_from_releases_gitlab(
    releases: Vec<Release>,
    triple: &str,
    current_str: &str,
    current_ver: &Version,
    _channel: Channel,
    allow_pre: bool,
    allow_breaking: bool,
) -> Result<Option<Candidate>, self_update::errors::Error> {
    for rel in releases {
        let Some(asset) = release_eligible(
            &rel,
            triple,
            current_str,
            current_ver,
            allow_pre,
            allow_breaking,
        ) else {
            continue;
        };
        let checksums_url = gitlab_checksums_url(&rel)?;
        return Ok(Some(Candidate {
            release: rel,
            asset,
            checksums_url,
        }));
    }
    Ok(None)
}

fn github_checksums_url(owner: &str, repo: &str, tag: &str) -> String {
    format!("https://github.com/{owner}/{repo}/releases/download/{tag}/checksums.txt")
}

fn gitlab_checksums_url(release: &Release) -> Result<String, self_update::errors::Error> {
    release
        .assets
        .iter()
        .find(|a| {
            a.name == "checksums.txt"
                || a.name.ends_with("/checksums.txt")
                || a.name.contains("checksums.txt")
        })
        .map(|a| a.download_url.clone())
        .ok_or_else(|| {
            self_update::errors::Error::Release(
                "No checksums.txt link in GitLab release assets".into(),
            )
        })
}

fn fetch_pinned(
    provider: &Provider,
    triple: &str,
    tag: &str,
    auth: &AuthTokens,
) -> Result<Candidate, self_update::errors::Error> {
    let release = match provider {
        Provider::Github {
            owner,
            repo,
            api_base,
        } => {
            let mut b = github::Update::configure();
            b.repo_owner(owner).repo_name(repo);
            b.current_version("0.0.0")
                .bin_name("vox")
                .bin_path_in_archive(bin_inside_archive())
                .show_output(false)
                .no_confirm(true)
                .show_download_progress(false);
            if let Some(t) = &auth.github {
                b.auth_token(t);
            }
            if let Some(u) = api_base {
                b.with_url(u);
            }
            let u = b.build()?;
            ReleaseUpdate::get_release_version(u.as_ref(), tag)?
        }
        Provider::Gitlab { host, owner, repo } => {
            let mut b = gitlab::Update::configure();
            b.with_host(host);
            b.repo_owner(owner).repo_name(repo);
            b.current_version("0.0.0")
                .bin_name("vox")
                .bin_path_in_archive(bin_inside_archive())
                .show_output(false)
                .no_confirm(true)
                .show_download_progress(false);
            if let Some(t) = &auth.gitlab {
                b.auth_token(t);
            }
            let u = b.build()?;
            ReleaseUpdate::get_release_version(u.as_ref(), tag)?
        }
        Provider::Http { base, .. } => {
            let ext = archive_ext();
            let basename = format!("vox-{tag}-{triple}.{ext}");
            let asset_url = format!("{base}/download/{tag}/{basename}");
            let checksums_url = format!("{base}/download/{tag}/checksums.txt");
            let asset = ReleaseAsset {
                name: basename.clone(),
                download_url: asset_url.clone(),
            };
            return Ok(Candidate {
                release: Release {
                    name: tag.to_string(),
                    version: tag.trim_start_matches('v').to_string(),
                    date: String::new(),
                    body: None,
                    assets: vec![asset.clone()],
                },
                asset,
                checksums_url,
            });
        }
    };

    let asset = release
        .asset_for(triple, Some("vox-"))
        .ok_or_else(|| self_update::errors::Error::Release("no vox asset for target".into()))?;

    let checksums_url = match provider {
        Provider::Github { owner, repo, .. } => github_checksums_url(owner, repo, tag),
        Provider::Gitlab { .. } => gitlab_checksums_url(&release)?,
        Provider::Http { .. } => unreachable!(),
    };

    Ok(Candidate {
        release,
        asset,
        checksums_url,
    })
}

fn bin_inside_archive() -> &'static str {
    if cfg!(target_os = "windows") {
        "vox.exe"
    } else {
        "vox"
    }
}

/// The daemon that `vox` sends MCP tool calls to. Archives of older releases lack it.
fn daemon_inside_archive() -> &'static str {
    if cfg!(target_os = "windows") {
        "vox-orchestrator-d.exe"
    } else {
        "vox-orchestrator-d"
    }
}

fn archive_ext() -> &'static str {
    if cfg!(target_os = "windows") {
        "zip"
    } else {
        "tar.gz"
    }
}

/// Writes `into/bin` from a release archive (`.zip`, otherwise `.tar.gz`). Zip goes
/// through our own `zip` dependency: `self_update`'s is an older, vulnerable release.
pub(crate) fn extract_binary(
    archive: &std::path::Path,
    into: &std::path::Path,
    bin: &str,
) -> Result<()> {
    if archive.extension().is_some_and(|e| e == "zip") {
        let mut zip = zip::ZipArchive::new(std::fs::File::open(archive)?)?;
        let mut entry = zip.by_name(bin)?;
        std::io::copy(&mut entry, &mut std::fs::File::create(into.join(bin))?)?;
    } else {
        Extract::from_source(archive)
            .archive(ArchiveKind::Tar(Some(Compression::Gz)))
            .extract_file(into, bin)
            .map_err(map_self_update)?;
    }
    Ok(())
}

fn install_bin_dir() -> Result<PathBuf> {
    if let Ok(cargo_home) = std::env::var("CARGO_HOME") {
        return Ok(PathBuf::from(cargo_home).join("bin"));
    }
    if cfg!(target_os = "windows") {
        let user = std::env::var("USERPROFILE")
            .map_err(|_| anyhow!("USERPROFILE is not set (needed to locate ~/.cargo/bin)"))?;
        Ok(PathBuf::from(user).join(".cargo").join("bin"))
    } else {
        let home = std::env::var("HOME")
            .map_err(|_| anyhow!("HOME is not set (needed to locate ~/.cargo/bin)"))?;
        Ok(PathBuf::from(home).join(".cargo").join("bin"))
    }
}

fn verify_checksum(asset_bytes: &[u8], checksums_txt: &str, asset_name: &str) -> Result<()> {
    crate::utils::checksum_manifest::verify_checksum(asset_bytes, checksums_txt, asset_name)
        .map_err(|e| anyhow!(e))
}

fn download_bytes(url: &str, auth: &AuthTokens) -> Result<Vec<u8>> {
    let mut d = Download::from_url(url);
    d.set_header(
        reqwest::header::ACCEPT,
        reqwest::header::HeaderValue::from_static("application/octet-stream"),
    );
    if url.contains("github.com") {
        if let Some(ref t) = auth.github {
            d.set_header(
                reqwest::header::AUTHORIZATION,
                reqwest::header::HeaderValue::from_str(&format!("token {t}"))
                    .map_err(|e| anyhow!("Authorization header: {e}"))?,
            );
        }
    } else if url.contains("gitlab") {
        if let Some(ref t) = auth.gitlab {
            d.set_header(
                reqwest::header::HeaderName::from_static("PRIVATE-TOKEN"),
                reqwest::header::HeaderValue::from_str(t)
                    .map_err(|e| anyhow!("PRIVATE-TOKEN header: {e}"))?,
            );
        }
    }
    let mut buf = Vec::new();
    d.download_to(&mut buf).map_err(map_self_update)?;
    Ok(buf)
}

fn download_checksum_manifest(url: &str, auth: &AuthTokens) -> Result<String> {
    let bytes = download_bytes(url, auth)?;
    String::from_utf8(bytes).map_err(|e| anyhow!("checksums.txt is not UTF-8: {e}"))
}

fn install_candidate(
    candidate: &Candidate,
    auth: &AuthTokens,
    json_output: bool,
    _current_str: &str,
    target_triple: &str,
) -> Result<()> {
    let asset_bytes = download_bytes(&candidate.asset.download_url, auth)?;
    let checksum_txt = download_checksum_manifest(&candidate.checksums_url, auth)?;
    verify_checksum(&asset_bytes, &checksum_txt, &candidate.asset.name)?;

    let dest_dir = install_bin_dir()?;
    std::fs::create_dir_all(&dest_dir).map_err(|e| anyhow!(e))?;

    // Inside the install directory: the last step is a rename, which does not work
    // between file systems, and `/tmp` is often on another one.
    let tmp = TempDir::new_in(&dest_dir).map_err(|e| anyhow!("temp dir: {e}"))?;
    let archive_path = tmp.path().join(&candidate.asset.name);
    std::fs::write(&archive_path, &asset_bytes).map_err(|e| anyhow!(e))?;

    unpack_release(&archive_path, tmp.path())?;

    let dest = dest_dir.join(bin_inside_archive());

    if let Ok(cur) = std::env::current_exe() {
        if cur != dest && !json_output {
            eprintln!(
                "note: running executable is `{}`, install target is `{}` (PATH may pick a different copy).",
                cur.display(),
                dest.display()
            );
        }
    }

    if place_programs(tmp.path(), &dest_dir)? && !json_output {
        eprintln!(
            "note: a vox-orchestrator-d that is already running stays on the old version until it \
             is stopped or the computer restarts."
        );
    }

    maybe_install_openclaw_sidecar(
        candidate,
        auth,
        target_triple,
        &checksum_txt,
        &dest_dir,
        json_output,
    )?;

    Ok(())
}

/// Unpack `vox`, and the daemon if the archive has it, into `into`.
fn unpack_release(archive: &Path, into: &Path) -> Result<()> {
    extract_binary(archive, into, bin_inside_archive())?;
    // Asked first, so that a failed extraction is not taken for an older archive.
    if has_member(archive, daemon_inside_archive())? {
        extract_binary(archive, into, daemon_inside_archive())?;
    }
    Ok(())
}

fn has_member(archive: &Path, name: &str) -> Result<bool> {
    let file = std::fs::File::open(archive)?;
    if archive.extension().is_some_and(|e| e == "zip") {
        return Ok(zip::ZipArchive::new(file)?.index_for_name(name).is_some());
    }
    for entry in tar::Archive::new(flate2::read::GzDecoder::new(file)).entries()? {
        if entry?.path()? == Path::new(name) {
            return Ok(true);
        }
    }
    Ok(false)
}

/// Move the programs that `unpack_release` put in `unpacked` into `dest_dir`: the
/// daemon first, so that a daemon that cannot be replaced leaves `vox` as it was.
/// Returns whether an existing daemon was replaced.
///
/// Each existing file is renamed to `<name>.old` first. Windows refuses to overwrite
/// a running program but lets it be renamed, and both may be running: the daemon
/// outlives the `vox` that started it, and `vox` is the program doing the upgrade.
fn place_programs(unpacked: &Path, dest_dir: &Path) -> Result<bool> {
    let old = |name: &str| dest_dir.join(format!("{name}.old"));
    let place = |name: &str| {
        Move::from_source(&unpacked.join(name))
            .replace_using_temp(&old(name))
            .to_dest(&dest_dir.join(name))
            .map_err(map_self_update)
    };
    let (vox, daemon) = (bin_inside_archive(), daemon_inside_archive());
    // Fails for a program that still runs; the next upgrade tries again.
    let delete_old = || {
        for name in [vox, daemon] {
            let _ = std::fs::remove_file(old(name));
        }
    };
    delete_old();

    let has_daemon = unpacked.join(daemon).exists();
    let daemon_dest = dest_dir.join(daemon);
    let replaces_daemon = has_daemon && daemon_dest.exists();
    if has_daemon {
        place(daemon).with_context(|| {
            let mut hint = format!(
                "could not replace {}; vox was not changed",
                daemon_dest.display()
            );
            if cfg!(windows) {
                hint.push_str(
                    ". The background program vox-orchestrator-d may still be running. Stop it \
                     in PowerShell with `Stop-Process -Name vox-orchestrator-d`, then run \
                     `vox upgrade` again",
                );
            }
            hint
        })?;
    }
    if let Err(error) = place(vox) {
        // Never leave the two at different versions.
        let undone = if replaces_daemon {
            std::fs::rename(old(daemon), &daemon_dest)
        } else if has_daemon {
            std::fs::remove_file(&daemon_dest)
        } else {
            Ok(())
        };
        let mut failure = format!("could not replace {}", dest_dir.join(vox).display());
        if let Err(undo) = undone {
            failure.push_str(&format!(
                " (and {} is already the new version: {undo})",
                daemon_dest.display()
            ));
        }
        return Err(error.context(failure));
    }
    delete_old();
    Ok(replaces_daemon)
}

fn maybe_install_openclaw_sidecar(
    candidate: &Candidate,
    auth: &AuthTokens,
    target_triple: &str,
    checksum_txt: &str,
    dest_dir: &std::path::Path,
    json_output: bool,
) -> Result<()> {
    if std::env::var(crate::utils::install_policy::VOX_OPENCLAW_SIDECAR_DISABLE_ENV)
        .ok()
        .is_some_and(|v| v == "1" || v.eq_ignore_ascii_case("true"))
    {
        return Ok(());
    }
    let ext = if cfg!(target_os = "windows") {
        ".zip"
    } else {
        ".tar.gz"
    };
    let sidecar_asset = find_sidecar_asset(checksum_txt, target_triple, ext)
        .ok_or_else(|| anyhow!("OpenClaw sidecar asset not found in release checksums. Set VOX_OPENCLAW_SIDECAR_DISABLE_ENV=1 to skip."))?;

    let mut base = candidate.asset.download_url.clone();
    if let Some(idx) = base.rfind('/') {
        base.truncate(idx + 1);
    }
    let sidecar_url = format!("{base}{sidecar_asset}");
    let sidecar_bytes = download_bytes(&sidecar_url, auth)
        .map_err(|e| anyhow!("Failed to download OpenClaw sidecar: {e}"))?;

    verify_checksum(&sidecar_bytes, checksum_txt, &sidecar_asset)
        .map_err(|e| anyhow!("OpenClaw sidecar checksum verification failed: {e}"))?;

    let tmp = TempDir::new_in(dest_dir).map_err(|e| anyhow!("temp dir: {e}"))?;
    let archive_path = tmp.path().join(&sidecar_asset);
    std::fs::write(&archive_path, &sidecar_bytes).map_err(|e| anyhow!(e))?;
    let sidecar_bin = if cfg!(target_os = "windows") {
        format!(
            "{}.exe",
            crate::utils::install_policy::OPENCLAW_SIDECAR_BIN_BASENAME
        )
    } else {
        crate::utils::install_policy::OPENCLAW_SIDECAR_BIN_BASENAME.to_string()
    };
    extract_binary(&archive_path, tmp.path(), &sidecar_bin)
        .map_err(|e| anyhow!("Failed to extract OpenClaw sidecar: {e}"))?;

    let extracted = tmp.path().join(&sidecar_bin);
    let dest = dest_dir.join(&sidecar_bin);
    Move::from_source(extracted.as_path())
        .to_dest(dest.as_path())
        .map_err(|e| anyhow!("Failed to move OpenClaw sidecar to destination: {e}"))?;

    if !json_output {
        eprintln!("Installed OpenClaw sidecar: {}", dest.display());
    }
    Ok(())
}

fn find_sidecar_asset(checksum_txt: &str, target_triple: &str, ext: &str) -> Option<String> {
    for line in checksum_txt.lines() {
        let mut parts = line.split_whitespace();
        let Some(_hash) = parts.next() else {
            continue;
        };
        let Some(path) = parts.next() else {
            continue;
        };
        let file = path.rsplit('/').next().unwrap_or(path).to_string();
        if !file.contains(target_triple) || !file.ends_with(ext) {
            continue;
        }
        if crate::utils::install_policy::OPENCLAW_SIDECAR_ASSET_PREFIXES
            .iter()
            .any(|prefix| file.starts_with(prefix))
        {
            return Some(file);
        }
    }
    None
}

fn emit_up_to_date(
    json_output: bool,
    current: &str,
    triple: &str,
    source: serde_json::Value,
) -> Result<()> {
    if json_output {
        println!(
            "{}",
            serde_json::json!({
                "toolchain_upgrade": {
                    "status": "up_to_date",
                    "current_version": current,
                    "target_triple": triple,
                    "source": source,
                    "manifest_graph_touched": false,
                    "hint": "No newer eligible release for this channel/policy, or use `--provider http` with `--version` for static mirrors.",
                }
            })
        );
    } else {
        println!("Toolchain is up to date (v{current}, target {triple}).");
        println!("Use `--apply` after reviewing release notes to install an upgrade.");
    }
    Ok(())
}

/// The provider has zero published releases — distinct from "up to date"
/// (which implies at least one release exists). Exits non-zero either way,
/// including under `--json`, since there is nothing to install.
fn emit_no_releases(json_output: bool, triple: &str, source: serde_json::Value) -> Result<()> {
    if json_output {
        println!(
            "{}",
            serde_json::json!({
                "toolchain_upgrade": {
                    "status": "no_releases",
                    "target_triple": triple,
                    "source": source,
                    "manifest_graph_touched": false,
                    "hint": "No releases have been published for this repo yet. Build from source (`--source repo`) or use `--provider http` with `--version` for a static mirror.",
                }
            })
        );
    } else {
        eprintln!(
            "No published releases found for {} (target {}).",
            source, triple
        );
        eprintln!(
            "Build from source with `vox upgrade --source repo`, or use `--provider http --version <tag>` for a static mirror."
        );
    }
    Err(anyhow!("no published releases"))
}

fn emit_check_only(
    json_output: bool,
    current: &str,
    c: &Candidate,
    triple: &str,
    source: serde_json::Value,
) -> Result<()> {
    if json_output {
        println!(
            "{}",
            serde_json::json!({
                "toolchain_upgrade": {
                    "status": "update_available",
                    "current_version": current,
                    "candidate_version": c.release.version,
                    "asset": c.asset.name,
                    "target_triple": triple,
                    "source": source,
                    "manifest_graph_touched": false,
                    "hint": "Re-run with `--apply` to download (checksum-verified) and install into CARGO_HOME/bin.",
                }
            })
        );
    } else {
        println!(
            "Update available: v{} → v{} ({}) — {}",
            current, c.release.version, triple, c.asset.name
        );
        println!("Run: vox upgrade --apply");
    }
    Ok(())
}

#[cfg(test)]
mod policy_tests {
    use super::*;

    /// Repro for the 2026-09-21 bug: an empty (mocked) release list — as
    /// returned by a repo with zero published GitHub releases — must be
    /// reported as "no releases", not silently treated the same as "no
    /// eligible update" (which implies releases exist).
    #[test]
    fn empty_release_list_is_detected_as_no_releases_published() {
        let empty: Vec<Release> = Vec::new();
        assert!(no_releases_published(&empty));
    }

    #[test]
    fn nonempty_release_list_is_not_no_releases_published() {
        let releases = vec![Release {
            name: "x".into(),
            version: "0.1.0".into(),
            date: String::new(),
            body: None,
            assets: vec![],
        }];
        assert!(!no_releases_published(&releases));
    }

    #[test]
    fn stable_channel_skips_prerelease() {
        let rel = Release {
            name: "x".into(),
            version: "0.2.0-beta.1".into(),
            date: String::new(),
            body: None,
            assets: vec![ReleaseAsset {
                name: format!("vox-v0.2.0-beta.1-{}-fake.tar.gz", get_target()),
                download_url: "http://x".into(),
            }],
        };
        assert!(
            release_eligible(
                &rel,
                get_target(),
                "0.1.0",
                &Version::new(0, 1, 0),
                false,
                true
            )
            .is_none()
        );
        assert!(
            release_eligible(
                &rel,
                get_target(),
                "0.1.0",
                &Version::new(0, 1, 0),
                true,
                true
            )
            .is_some()
        );
    }

    #[test]
    fn breaking_major_skipped_without_flag() {
        let rel = Release {
            name: "x".into(),
            version: "1.0.0".into(),
            date: String::new(),
            body: None,
            assets: vec![ReleaseAsset {
                name: format!("vox-v1.0.0-{}-fake.tar.gz", get_target()),
                download_url: "http://x".into(),
            }],
        };
        assert!(
            release_eligible(
                &rel,
                get_target(),
                "0.9.0",
                &Version::new(0, 9, 0),
                false,
                false
            )
            .is_none()
        );
        assert!(
            release_eligible(
                &rel,
                get_target(),
                "0.9.0",
                &Version::new(0, 9, 0),
                false,
                true
            )
            .is_some()
        );
    }

    #[test]
    fn extract_binary_reads_named_entry_from_zip() {
        use std::io::Write as _;
        let tmp = TempDir::new().expect("tmp");
        let archive = tmp.path().join("vox.zip");
        let mut w = zip::ZipWriter::new(std::fs::File::create(&archive).expect("create"));
        w.start_file("vox.exe", zip::write::SimpleFileOptions::default())
            .expect("start");
        w.write_all(b"bin").expect("write");
        w.finish().expect("finish");
        extract_binary(&archive, tmp.path(), "vox.exe").expect("extract");
        assert_eq!(
            std::fs::read(tmp.path().join("vox.exe")).expect("read"),
            b"bin"
        );
    }

    /// Install a release archive holding `members` (all reading "new") over a folder
    /// where `vox` reads "old", the way `install_candidate` does after the download.
    fn upgrade_with(dir: &Path, members: &[&str]) -> Result<()> {
        use crate::utils::release_artifacts::{package_tar_gz, package_zip};
        std::fs::write(dir.join(bin_inside_archive()), "old").expect("old vox");
        let program = dir.join("program");
        std::fs::write(&program, "new").expect("write");
        let members: Vec<_> = members.iter().map(|m| (program.as_path(), *m)).collect();
        let archive = dir.join(format!("vox.{}", archive_ext()));
        if cfg!(windows) {
            package_zip(&members, &archive).expect("zip");
        } else {
            package_tar_gz(&members, &archive).expect("tar");
        }
        let unpacked = TempDir::new_in(dir).expect("tmp");
        unpack_release(&archive, unpacked.path())?;
        place_programs(unpacked.path(), dir)?;
        Ok(())
    }

    fn read(dir: &Path, name: &str) -> String {
        std::fs::read_to_string(dir.join(name)).expect(name)
    }

    fn no_old_files_in(dir: &Path) {
        for name in [bin_inside_archive(), daemon_inside_archive()] {
            assert!(!dir.join(format!("{name}.old")).exists(), "{name}.old");
        }
    }

    #[test]
    fn upgrade_installs_the_daemon_from_the_archive() {
        let dir = TempDir::new().expect("tmp");
        std::fs::write(dir.path().join(daemon_inside_archive()), "old").expect("old daemon");
        upgrade_with(dir.path(), &[bin_inside_archive(), daemon_inside_archive()])
            .expect("upgrade");
        assert_eq!(read(dir.path(), bin_inside_archive()), "new");
        assert_eq!(read(dir.path(), daemon_inside_archive()), "new");
        no_old_files_in(dir.path());
    }

    #[test]
    fn upgrade_finds_the_daemon_in_both_archive_kinds() {
        use crate::utils::release_artifacts::{package_tar_gz, package_zip};
        let dir = TempDir::new().expect("tmp");
        let program = dir.path().join("program");
        std::fs::write(&program, "new").expect("write");
        for (file, pack) in [
            (
                "a.tar.gz",
                package_tar_gz as fn(&[(&Path, &str)], &Path) -> Result<()>,
            ),
            ("a.zip", package_zip),
        ] {
            let archive = dir.path().join(file);
            pack(&[(&program, "vox"), (&program, "daemon")], &archive).expect("pack");
            assert!(has_member(&archive, "daemon").expect("read"), "{file}");
            assert!(!has_member(&archive, "other").expect("read"), "{file}");
        }
    }

    #[test]
    fn upgrade_accepts_an_archive_without_the_daemon() {
        let dir = TempDir::new().expect("tmp");
        upgrade_with(dir.path(), &[bin_inside_archive()]).expect("upgrade");
        assert_eq!(read(dir.path(), bin_inside_archive()), "new");
        assert!(!dir.path().join(daemon_inside_archive()).exists());
        no_old_files_in(dir.path());
    }

    #[test]
    fn upgrade_leaves_vox_alone_when_the_daemon_is_stuck() {
        let dir = TempDir::new().expect("tmp");
        // No rename replaces a full directory, on any system.
        for name in [
            daemon_inside_archive().to_string(),
            format!("{}.old", daemon_inside_archive()),
        ] {
            std::fs::create_dir(dir.path().join(&name)).expect("dir");
            std::fs::write(dir.path().join(&name).join("file"), "").expect("file");
        }
        let err = upgrade_with(dir.path(), &[bin_inside_archive(), daemon_inside_archive()])
            .expect_err("the daemon cannot be replaced");
        let err = format!("{err:#}");
        assert!(err.contains("vox-orchestrator-d"), "{err}");
        assert_eq!(
            err.contains("Stop-Process -Name vox-orchestrator-d"),
            cfg!(windows),
            "{err}"
        );
        assert_eq!(read(dir.path(), bin_inside_archive()), "old");
    }

    #[test]
    fn upgrade_puts_the_old_daemon_back_when_vox_is_stuck() {
        let dir = TempDir::new().expect("tmp");
        std::fs::write(dir.path().join(daemon_inside_archive()), "old").expect("old daemon");
        let vox_old = dir.path().join(format!("{}.old", bin_inside_archive()));
        std::fs::create_dir(&vox_old).expect("dir");
        std::fs::write(vox_old.join("file"), "").expect("file");
        upgrade_with(dir.path(), &[bin_inside_archive(), daemon_inside_archive()])
            .expect_err("vox cannot be replaced");
        assert_eq!(read(dir.path(), bin_inside_archive()), "old");
        assert_eq!(read(dir.path(), daemon_inside_archive()), "old");
    }

    #[test]
    fn sidecar_asset_discovery_matches_prefix_and_target() {
        let txt = "abc123  openclaw-gateway-v1.2.3-x86_64-unknown-linux-gnu.tar.gz\n";
        let found = find_sidecar_asset(txt, "x86_64-unknown-linux-gnu", ".tar.gz");
        assert_eq!(
            found.as_deref(),
            Some("openclaw-gateway-v1.2.3-x86_64-unknown-linux-gnu.tar.gz")
        );
    }
}
