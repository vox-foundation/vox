//! Resolve the latest Vox release from the GitHub Releases API.

use anyhow::{Context, Result, bail};
use clap::ValueEnum;
use reqwest::Client;
use serde::Deserialize;

/// Release channel selected by `voxup install`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, ValueEnum)]
pub enum Channel {
    /// Published non-draft, non-prerelease `v*` releases.
    #[default]
    Stable,
    /// Release candidates and published `v*` prereleases (plus stable if newer).
    #[value(name = "rc", alias = "pre-release", alias = "prerelease")]
    Rc,
    /// Automated nightly builds (`nightly-*` tags).
    Nightly,
}

// NOT `/releases/latest`: we list releases so `--channel rc` and `--nightly`
// can resolve prereleases/nightly tags, while `Channel::Stable` explicitly
// filters out `prerelease: true`, `draft: true`, and `nightly-*` tags.
const API_RELEASES: &str = "https://api.github.com/repos/vox-foundation/vox/releases?per_page=30";
// Tag lookup for a specific prerelease (e.g. a nightly), which the listing
// above intentionally cannot name.
const API_TAGS: &str = "https://api.github.com/repos/vox-foundation/vox/releases/tags";
const CLIENT_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(30);

#[derive(Debug, Deserialize, Clone)]
pub struct GhAsset {
    pub name: String,
    pub browser_download_url: String,
    pub size: u64,
}

#[derive(Debug)]
pub struct ReleaseInfo {
    pub tag: String,
    pub version: String,
    pub assets: Vec<GhAsset>,
}

impl ReleaseInfo {
    pub fn find_asset(&self, name: &str) -> Option<&GhAsset> {
        self.assets.iter().find(|a| a.name == name)
    }
}

/// Archive name for one tier binary (`vox`, `vox-lsp`, `vox-langtool`,
/// `vox-ml-cli`): release-binaries.yml ships each in its own archive.
///
/// `tag` is the raw GitHub tag, e.g. `"v0.7.0"`; release asset names keep the `v`.
pub fn binary_asset_name(binary: &str, tag: &str) -> String {
    let target = env!("TARGET");
    let ext = if cfg!(windows) { "zip" } else { "tar.gz" };
    format!("{binary}-{tag}-{target}.{ext}")
}

pub fn make_client() -> Result<Client> {
    let mut builder = Client::builder().timeout(CLIENT_TIMEOUT);

    // Support FORGE_TOKEN/GITHUB_TOKEN/GH_TOKEN for auth header (Clavis: SecretId::ForgeToken).
    if let Some(token) = vox_secrets::resolve_secret(vox_secrets::SecretId::ForgeToken).expose() {
        let mut headers = reqwest::header::HeaderMap::new();
        if let Ok(auth_val) = reqwest::header::HeaderValue::from_str(&format!("Bearer {token}")) {
            headers.insert(reqwest::header::AUTHORIZATION, auth_val);
            builder = builder.default_headers(headers);
        }
    }

    builder.build().context("failed to build reqwest Client")
}

/// Archive name for a first-party plugin zip (`<id>-v<workspace_semver>-<triple>.zip`).
///
/// Strips any `-rc.*` / prerelease suffix from `tag` (so `v0.7.0-rc.5` resolves
/// `mens-candle-metal-v0.7.0-macos-aarch64.zip`). For `nightly-*` tags that
/// do not carry a semver, falls back to `CARGO_PKG_VERSION`.
pub fn workspace_semver_from_tag(tag: &str) -> String {
    if let Some(rest) = tag.strip_prefix('v') {
        let core = rest.split('-').next().unwrap_or(rest);
        if !core.is_empty() {
            return core.to_string();
        }
    }
    let pkg = env!("CARGO_PKG_VERSION");
    pkg.split('-').next().unwrap_or(pkg).to_string()
}

/// Expected plugin archive name for `plugin_id` on `triple` under release `tag`.
pub fn plugin_asset_name(plugin_id: &str, tag: &str, triple: &str) -> String {
    let semver = workspace_semver_from_tag(tag);
    format!("{plugin_id}-v{semver}-{triple}.zip")
}

/// Resolve a plugin `.zip` asset in `release`, preferring the exact semver-derived
/// filename (`<id>-v<semver>-<triple>.zip`) and falling back to prefix/suffix
/// matching on `<id>-v*-<triple>.zip` (for nightly tags whose Cargo version
/// differs from `voxup`'s compiled version).
pub fn resolve_plugin_asset<'a>(
    release: &'a ReleaseInfo,
    plugin_id: &str,
    triple: &str,
) -> Option<&'a GhAsset> {
    let exact = plugin_asset_name(plugin_id, &release.tag, triple);
    if let Some(asset) = release.find_asset(&exact) {
        return Some(asset);
    }
    let prefix = format!("{plugin_id}-v");
    let suffix = format!("-{triple}.zip");
    release
        .assets
        .iter()
        .find(|a| a.name.starts_with(&prefix) && a.name.ends_with(&suffix))
}

/// A single release as returned by either endpoint above.
#[derive(Deserialize)]
pub(crate) struct GhRelease {
    tag_name: String,
    assets: Vec<GhAsset>,
    #[serde(default)]
    draft: bool,
    #[serde(default)]
    prerelease: bool,
    /// `None` while a release is still a draft. Ordering on this rather than
    /// on the API's default `created_at` matters: `created_at` is the tag's
    /// commit date, so a hotfix cut from an older commit would otherwise win.
    #[serde(default)]
    published_at: Option<String>,
}

/// Return `true` when `s` is a safe single path segment (no separators, drive
/// prefixes, empty strings, `.` / `..`, or traversal sequences).
pub(crate) fn is_safe_single_segment(s: &str, allow_plus: bool) -> bool {
    !s.is_empty()
        && s != "."
        && s != ".."
        && !s.contains("..")
        && s.bytes().all(|b| {
            b.is_ascii_alphanumeric()
                || matches!(b, b'.' | b'_' | b'-')
                || (allow_plus && b == b'+')
        })
}

fn into_release_info(rel: GhRelease) -> Result<ReleaseInfo> {
    let version = rel.tag_name.trim_start_matches('v').to_string();
    if version.is_empty() {
        bail!("release tag {:?} has no version after 'v'", rel.tag_name);
    }
    if !is_safe_single_segment(&version, true) {
        bail!(
            "refusing unsafe release version {version:?} derived from tag {:?}",
            rel.tag_name
        );
    }
    Ok(ReleaseInfo {
        tag: rel.tag_name,
        version,
        assets: rel.assets,
    })
}

fn get(client: &Client, url: &str) -> reqwest::RequestBuilder {
    client
        .get(url)
        .header("User-Agent", concat!("voxup/", env!("CARGO_PKG_VERSION")))
        .header("Accept", "application/vnd.github+json")
}

pub(crate) fn select_release(releases: Vec<GhRelease>, channel: Channel) -> Result<ReleaseInfo> {
    let rel = releases
        .into_iter()
        .filter(|r| !r.draft && r.published_at.is_some())
        .filter(|r| match channel {
            Channel::Stable => !r.prerelease && !r.tag_name.starts_with("nightly-"),
            Channel::Rc => !r.tag_name.starts_with("nightly-"),
            Channel::Nightly => r.tag_name.starts_with("nightly-"),
        })
        .max_by(|a, b| a.published_at.cmp(&b.published_at))
        .with_context(|| match channel {
            Channel::Stable => {
                "no published stable release found (drafts and prereleases are excluded; \
                 pass --channel rc or --nightly)"
            }
            Channel::Rc => {
                "no published release or release-candidate found (all drafts, or no v* releases yet)"
            }
            Channel::Nightly => "no published nightly-* release found",
        })?;
    into_release_info(rel)
}

pub async fn fetch_latest_for_channel(client: &Client, channel: Channel) -> Result<ReleaseInfo> {
    let releases: Vec<GhRelease> = get(client, API_RELEASES)
        .send()
        .await
        .context("GET GitHub releases")?
        .error_for_status()
        .context("GitHub API returned an error")?
        .json()
        .await
        .context("parse GitHub release JSON")?;

    select_release(releases, channel)
}

pub async fn fetch_latest(client: &Client) -> Result<ReleaseInfo> {
    fetch_latest_for_channel(client, Channel::Stable).await
}

/// Fetch a specific release by its exact git tag (e.g. a nightly prerelease
/// like `v0.6.0-nightly.4812`). This is how `voxup install --tag <tag>`
/// fetches one for local use, without requiring a full local `cargo build`.
///
/// `fetch_latest` lists releases rather than calling `/releases/latest`,
/// because that endpoint excludes prereleases and 404s while every published
/// release is one -- so a tag lookup is the only way to name a specific nightly.
pub async fn fetch_by_tag(client: &Client, tag: &str) -> Result<ReleaseInfo> {
    let url = format!("{API_TAGS}/{tag}");
    let rel: GhRelease = get(client, &url)
        .send()
        .await
        .with_context(|| format!("GET {url}"))?
        .error_for_status()
        .context("GitHub API returned an error")?
        .json()
        .await
        .context("parse GitHub release JSON")?;
    into_release_info(rel)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn asset_name_contains_version_and_target() {
        let name = binary_asset_name("vox", "v0.7.0");
        assert!(name.starts_with("vox-v0.7.0-"), "got: {name}");
        assert!(name.contains(env!("TARGET")), "got: {name}");
    }

    #[test]
    fn asset_name_has_correct_extension() {
        let name = binary_asset_name("vox", "v1.2.3");
        if cfg!(windows) {
            assert!(name.ends_with(".zip"), "got: {name}");
        } else {
            assert!(name.ends_with(".tar.gz"), "got: {name}");
        }
    }

    #[test]
    fn find_asset_locates_by_exact_name() {
        let info = ReleaseInfo {
            tag: "v0.7.0".into(),
            version: "0.7.0".into(),
            assets: vec![
                GhAsset {
                    name: "checksums.txt".into(),
                    browser_download_url: "https://example.com/checksums.txt".into(),
                    size: 512,
                },
                GhAsset {
                    name: "vox-0.7.0-x86_64-unknown-linux-gnu.tar.gz".into(),
                    browser_download_url: "https://example.com/vox.tar.gz".into(),
                    size: 4_000_000,
                },
            ],
        };
        assert_eq!(
            info.find_asset("checksums.txt").unwrap().name,
            "checksums.txt"
        );
        assert!(info.find_asset("nonexistent.zip").is_none());
    }

    #[test]
    fn binary_asset_name_matches_per_package_release_archives() {
        // release-binaries.yml ships one archive per binary:
        // vox-, vox-lsp-, vox-langtool-, vox-ml-cli-<tag>-<target>.<ext>
        let target = env!("TARGET");
        let ext = if cfg!(windows) { "zip" } else { "tar.gz" };
        assert_eq!(
            binary_asset_name("vox-lsp", "v0.7.0-rc.1"),
            format!("vox-lsp-v0.7.0-rc.1-{target}.{ext}")
        );
    }

    #[test]
    fn asset_name_includes_v_prefix_to_match_ci_artifact_filename() {
        // CI calls: artifact_filename("vox", "v0.7.0", target) → "vox-v0.7.0-{target}.{ext}"
        // voxup must look for: "vox-v0.7.0-{target}.{ext}" — WITH the 'v'
        // The CI-side contract is locked in vox-cli/release_build.rs::artifact_filename_contract_is_stable
        let name = binary_asset_name("vox", "v0.7.0");
        assert!(
            name.starts_with("vox-v0.7.0-"),
            "archive name must keep the 'v' prefix to match CI artifact names, got: {name}"
        );
    }

    #[test]
    fn test_make_client_creates_client() {
        let _client = make_client().unwrap();
    }

    fn gh_release(
        tag: &str,
        draft: bool,
        prerelease: bool,
        published_at: Option<&str>,
    ) -> GhRelease {
        GhRelease {
            tag_name: tag.to_string(),
            assets: Vec::new(),
            draft,
            prerelease,
            published_at: published_at.map(str::to_string),
        }
    }

    #[test]
    fn stable_channel_filters_out_drafts_prereleases_and_nightlies() {
        let releases = vec![
            gh_release("v0.7.0", false, false, Some("2026-12-01T00:00:00Z")),
            gh_release("v0.7.1-rc.1", false, true, Some("2026-12-10T00:00:00Z")),
            gh_release(
                "nightly-20261215",
                false,
                true,
                Some("2026-12-15T00:00:00Z"),
            ),
            gh_release("v0.8.0", true, false, Some("2026-12-16T00:00:00Z")),
        ];
        let picked = select_release(releases, Channel::Stable).expect("stable exists");
        assert_eq!(picked.tag, "v0.7.0");
    }

    #[test]
    fn stable_channel_fails_when_only_prereleases_exist() {
        let releases = vec![
            gh_release("v0.7.0-rc.5", false, true, Some("2026-12-15T00:00:00Z")),
            gh_release("v0.7.0", true, false, None),
        ];
        let err = select_release(releases, Channel::Stable).unwrap_err();
        assert!(err.to_string().contains("no published stable release"));
    }

    #[test]
    fn rc_channel_selects_newest_prerelease_and_skips_nightly() {
        let releases = vec![
            gh_release("v0.6.0", false, false, Some("2026-11-01T00:00:00Z")),
            gh_release("v0.7.0-rc.5", false, true, Some("2026-12-10T00:00:00Z")),
            gh_release(
                "nightly-20261216",
                false,
                true,
                Some("2026-12-16T00:00:00Z"),
            ),
            gh_release("v0.7.0-rc.6", true, true, None),
        ];
        let picked = select_release(releases, Channel::Rc).expect("rc exists");
        assert_eq!(picked.tag, "v0.7.0-rc.5");
    }

    #[test]
    fn nightly_channel_selects_newest_nightly_tag() {
        let releases = vec![
            gh_release("v0.7.0", false, false, Some("2026-12-16T00:00:00Z")),
            gh_release(
                "nightly-20261214",
                false,
                true,
                Some("2026-12-14T07:00:00Z"),
            ),
            gh_release(
                "nightly-20261215",
                false,
                true,
                Some("2026-12-15T07:00:00Z"),
            ),
            gh_release("nightly-20261216", true, true, None),
        ];
        let picked = select_release(releases, Channel::Nightly).expect("nightly exists");
        assert_eq!(picked.tag, "nightly-20261215");
    }

    #[test]
    fn workspace_semver_strips_rc_suffix_for_plugin_assets() {
        assert_eq!(workspace_semver_from_tag("v0.7.0-rc.5"), "0.7.0");
        assert_eq!(workspace_semver_from_tag("v0.7.0"), "0.7.0");
        assert_eq!(
            plugin_asset_name("mens-candle-metal", "v0.7.0-rc.5", "macos-aarch64"),
            "mens-candle-metal-v0.7.0-macos-aarch64.zip"
        );
    }

    #[test]
    fn resolve_plugin_asset_matches_rc_and_nightly_releases() {
        let rc = ReleaseInfo {
            tag: "v0.7.0-rc.5".into(),
            version: "0.7.0-rc.5".into(),
            assets: vec![GhAsset {
                name: "mens-candle-metal-v0.7.0-macos-aarch64.zip".into(),
                browser_download_url: "https://example.com/metal.zip".into(),
                size: 1024,
            }],
        };
        assert_eq!(
            resolve_plugin_asset(&rc, "mens-candle-metal", "macos-aarch64")
                .expect("rc plugin match")
                .name,
            "mens-candle-metal-v0.7.0-macos-aarch64.zip"
        );

        let nightly = ReleaseInfo {
            tag: "nightly-20261216".into(),
            version: "nightly-20261216".into(),
            assets: vec![GhAsset {
                name: "mens-candle-metal-v0.99.0-macos-aarch64.zip".into(),
                browser_download_url: "https://example.com/nightly-metal.zip".into(),
                size: 1024,
            }],
        };
        assert_eq!(
            resolve_plugin_asset(&nightly, "mens-candle-metal", "macos-aarch64")
                .expect("nightly fallback match")
                .name,
            "mens-candle-metal-v0.99.0-macos-aarch64.zip"
        );
    }

    #[test]
    fn into_release_info_rejects_unsafe_tag_names() {
        for bad in [
            "v../evil",
            "v.",
            "v..",
            "v0.7.0/../../etc",
            "v0.7.0\\evil",
            "vC:foo",
            "v",
        ] {
            let rel = gh_release(bad, false, false, Some("2026-12-16T00:00:00Z"));
            assert!(
                into_release_info(rel).is_err(),
                "expected unsafe tag {bad:?} to be rejected"
            );
        }
    }

    #[test]
    fn into_release_info_accepts_valid_semver_and_nightly_tags() {
        for (tag, expected_version) in [
            ("v0.7.0", "0.7.0"),
            ("v0.7.0-rc.5", "0.7.0-rc.5"),
            ("v0.7.0+build.1", "0.7.0+build.1"),
            ("nightly-20261216", "nightly-20261216"),
        ] {
            let rel = gh_release(tag, false, false, Some("2026-12-16T00:00:00Z"));
            let info = into_release_info(rel).expect("valid tag must parse");
            assert_eq!(info.version, expected_version);
        }
    }
}
