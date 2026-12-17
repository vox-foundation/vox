//! `vox ci release-manifest` — build and validate `release-manifest.v1.json`
//! against a release artifacts directory and `checksums.txt`.

use std::collections::{BTreeMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use anyhow::{Context, Result, anyhow, bail};
use serde::{Deserialize, Serialize};
use vox_bounded_fs::read_utf8_path_capped;
use walkdir::WalkDir;

const SCHEMA_REL: &str = "contracts/distribution/release-manifest.v1.schema.json";

/// Supported core release target triples (must match `release-binaries.yml`).
pub const REQUIRED_CORE_TARGETS: &[&str] = &[
    "x86_64-unknown-linux-gnu",
    "x86_64-pc-windows-msvc",
    "x86_64-apple-darwin",
    "aarch64-apple-darwin",
];

/// Core binaries shipped per target in `release-binaries.yml`.
pub const REQUIRED_CORE_BINARIES: &[&str] =
    &["vox", "vox-ml-cli", "vox-langtool", "vox-lsp", "voxup"];

const PLUGIN_TRIPLES: &[&str] = &[
    "macos-aarch64",
    "macos-x86_64",
    "linux-x86_64",
    "linux-aarch64",
    "windows-x86_64",
    "windows-aarch64",
];

const SCRAP_EXTENSIONS: &[&str] = &[
    "d", "rlib", "rmeta", "pdb", "ilk", "exp", "lib", "o", "a", "so", "dylib", "dll", "tmp", "bak",
    "swp",
];

const METADATA_FILENAMES: &[&str] = &[
    "checksums.txt",
    "axis-checksums.txt",
    "sbom.spdx.json",
    "release-manifest.v1.json",
];

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ReleaseArtifactEntry {
    pub name: String,
    pub sha256: String,
    pub size: u64,
    pub kind: String,
    pub target: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ReleaseManifestV1 {
    pub schema_version: u32,
    pub tag: String,
    pub commit: String,
    pub workspace_version: String,
    pub channel: String,
    pub generated_at: String,
    pub artifacts: Vec<ReleaseArtifactEntry>,
}

#[derive(Debug, Clone)]
pub struct ReleaseManifestOpts {
    pub artifacts_dir: PathBuf,
    pub checksums: Option<PathBuf>,
    pub out: Option<PathBuf>,
    pub tag: String,
    pub commit: Option<String>,
    pub workspace_version: Option<String>,
    pub channel: Option<String>,
    pub validate_only: bool,
    pub allow_partial: bool,
}

/// Infer release channel (`stable`, `rc`, `nightly`) from a release tag.
pub fn infer_channel(tag: &str) -> &'static str {
    if tag.starts_with("nightly-") {
        "nightly"
    } else if tag.contains('-') {
        "rc"
    } else {
        "stable"
    }
}

fn sha256_hex_file(path: &Path) -> Result<(String, u64)> {
    let bytes = fs::read(path).with_context(|| format!("read artifact {}", path.display()))?;
    let size = bytes.len() as u64;
    let digest = vox_crypto::interop_sha256(&bytes);
    let mut hex = String::with_capacity(64);
    for b in digest {
        use std::fmt::Write;
        let _ = write!(&mut hex, "{b:02x}");
    }
    Ok((hex, size))
}

/// Parse `checksums.txt` (`<64-hex>  <filename>`) into filename -> lowercase hex sha256.
pub fn parse_checksums_strict(text: &str) -> Result<BTreeMap<String, String>> {
    let mut out = BTreeMap::new();
    for (idx, line) in text.lines().enumerate() {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        let Some((hash, rest)) = trimmed.split_once(char::is_whitespace) else {
            bail!(
                "checksums.txt line {}: missing whitespace separator",
                idx + 1
            );
        };
        let hash = hash.trim().to_ascii_lowercase();
        let name = rest.trim();
        if hash.len() != 64 || !hash.bytes().all(|b| b.is_ascii_hexdigit()) {
            bail!("checksums.txt line {}: invalid sha256 '{hash}'", idx + 1);
        }
        if hash.bytes().all(|b| b == b'0') {
            bail!("checksums.txt line {}: zero sha256 for '{name}'", idx + 1);
        }
        if name.is_empty() {
            bail!("checksums.txt line {}: missing filename", idx + 1);
        }
        if out.insert(name.to_string(), hash).is_some() {
            bail!(
                "checksums.txt line {}: duplicate entry for '{name}'",
                idx + 1
            );
        }
    }
    Ok(out)
}

fn is_scrap_path(rel: &Path) -> bool {
    for component in rel.components() {
        let name = component.as_os_str().to_string_lossy();
        if name.starts_with("_smoke")
            || name.starts_with("_glibc")
            || name == ".DS_Store"
            || name == "Thumbs.db"
        {
            return true;
        }
    }
    if let Some(ext) = rel.extension().and_then(|e| e.to_str()) {
        let lower = ext.to_ascii_lowercase();
        if SCRAP_EXTENSIONS.contains(&lower.as_str()) {
            return true;
        }
    }
    false
}

fn strip_archive_ext(name: &str) -> Option<&str> {
    name.strip_suffix(".tar.gz")
        .or_else(|| name.strip_suffix(".zip"))
}

/// Classify a release artifact filename into `(kind, target)`.
pub fn classify_artifact(name: &str, tag: &str) -> (&'static str, String) {
    if name == "checksums.txt" || name == "axis-checksums.txt" {
        return ("checksums", "noarch".to_string());
    }
    if name.ends_with(".spdx.json") || name.ends_with(".cdx.json") {
        return ("sbom", "noarch".to_string());
    }
    if matches!(name, "install.sh" | "install.ps1" | "voxup" | "voxup.ps1") {
        return ("installer", "noarch".to_string());
    }

    if let Some(stem) = strip_archive_ext(name) {
        let tag_marker = format!("-{tag}-");
        if let Some((prefix, target)) = stem.split_once(&tag_marker) {
            if REQUIRED_CORE_BINARIES.contains(&prefix) && !target.is_empty() {
                return ("core", target.to_string());
            }
            if prefix == "axis" && !target.is_empty() {
                return ("desktop", target.to_string());
            }
        }
        if name.ends_with(".zip") {
            for triple in PLUGIN_TRIPLES {
                let suffix = format!("-{triple}.zip");
                if name.ends_with(&suffix) {
                    return ("plugin", (*triple).to_string());
                }
            }
        }
    }

    if name.ends_with(".dmg") {
        let target = if name.contains("aarch64") || name.contains("arm64") {
            "aarch64-apple-darwin"
        } else if name.contains("x86_64") || name.contains("x64") {
            "x86_64-apple-darwin"
        } else {
            "universal-apple-darwin"
        };
        return ("desktop", target.to_string());
    }
    if name.ends_with(".msi") || name.ends_with("-setup.exe") {
        return ("desktop", "x86_64-pc-windows-msvc".to_string());
    }
    if name.ends_with(".deb") || name.ends_with(".AppImage") || name.ends_with(".rpm") {
        return ("desktop", "x86_64-unknown-linux-gnu".to_string());
    }

    ("other", "noarch".to_string())
}

fn read_workspace_version(repo_root: &Path) -> Result<String> {
    let cargo_toml = repo_root.join("Cargo.toml");
    let raw = fs::read_to_string(&cargo_toml)
        .with_context(|| format!("read {}", cargo_toml.display()))?;
    let val: toml::Value = raw
        .parse()
        .with_context(|| format!("parse {}", cargo_toml.display()))?;
    let ver = val
        .get("workspace")
        .and_then(|w| w.get("package"))
        .and_then(|p| p.get("version"))
        .and_then(|v| v.as_str())
        .context("Cargo.toml missing [workspace.package] version")?;
    Ok(ver.to_string())
}

fn resolve_git_commit(repo_root: &Path) -> Result<String> {
    let out = Command::new("git")
        .arg("-C")
        .arg(repo_root)
        .args(["rev-parse", "HEAD"])
        .output()
        .context("spawn git rev-parse HEAD")?;
    if !out.status.success() {
        bail!(
            "git rev-parse HEAD failed: {}",
            String::from_utf8_lossy(&out.stderr).trim()
        );
    }
    let sha = String::from_utf8_lossy(&out.stdout)
        .trim()
        .to_ascii_lowercase();
    if sha.len() < 7 || !sha.bytes().all(|b| b.is_ascii_hexdigit()) {
        bail!("invalid git commit SHA from rev-parse: '{sha}'");
    }
    Ok(sha)
}

fn resolve_path(repo_root: &Path, path: &Path) -> PathBuf {
    if path.is_absolute() {
        path.to_path_buf()
    } else {
        repo_root.join(path)
    }
}

/// Build and validate a [`ReleaseManifestV1`] against `artifacts_dir` and `checksums_path`.
pub fn build_and_validate_manifest(
    repo_root: &Path,
    opts: &ReleaseManifestOpts,
) -> Result<ReleaseManifestV1> {
    if opts.tag.trim().is_empty() {
        bail!("--tag must not be empty");
    }

    let artifacts_dir = resolve_path(repo_root, &opts.artifacts_dir);
    if !artifacts_dir.is_dir() {
        bail!(
            "artifacts directory does not exist: {}",
            artifacts_dir.display()
        );
    }

    let checksums_path = match &opts.checksums {
        Some(p) => resolve_path(repo_root, p),
        None => artifacts_dir.join("checksums.txt"),
    };
    if !checksums_path.is_file() {
        bail!("checksums.txt not found at {}", checksums_path.display());
    }
    let checksums_raw = fs::read_to_string(&checksums_path)
        .with_context(|| format!("read {}", checksums_path.display()))?;
    let expected_checksums = parse_checksums_strict(&checksums_raw)?;

    let out_path = match &opts.out {
        Some(p) => resolve_path(repo_root, p),
        None => artifacts_dir.join("release-manifest.v1.json"),
    };

    let mut files_by_name: BTreeMap<String, PathBuf> = BTreeMap::new();
    for entry in WalkDir::new(&artifacts_dir).into_iter() {
        let entry = entry.with_context(|| format!("walk {}", artifacts_dir.display()))?;
        let path = entry.path();
        if path == artifacts_dir {
            continue;
        }
        let rel = path.strip_prefix(&artifacts_dir).unwrap_or(path);
        if is_scrap_path(rel) {
            bail!("build scrap detected in artifacts dir: {}", rel.display());
        }
        if entry.file_type().is_dir() {
            continue;
        }
        if !entry.file_type().is_file() {
            bail!(
                "unexpected non-regular file in artifacts dir: {}",
                rel.display()
            );
        }
        if path == out_path || path == checksums_path {
            continue;
        }
        let name = entry.file_name().to_string_lossy().into_owned();
        if METADATA_FILENAMES.contains(&name.as_str()) || name.ends_with(".sha256") {
            continue;
        }
        if let Some(prev) = files_by_name.insert(name.clone(), path.to_path_buf()) {
            bail!(
                "duplicate artifact basename '{name}' in {} and {}",
                prev.display(),
                path.display()
            );
        }
    }

    if !opts.allow_partial {
        let mut missing = Vec::new();
        for target in REQUIRED_CORE_TARGETS {
            let ext = if target.contains("windows") {
                "zip"
            } else {
                "tar.gz"
            };
            for bin in REQUIRED_CORE_BINARIES {
                let expected = format!("{bin}-{}-{target}.{ext}", opts.tag);
                if !files_by_name.contains_key(&expected) {
                    missing.push(expected);
                }
            }
        }
        if !missing.is_empty() {
            bail!(
                "missing {} required core archive(s): {}",
                missing.len(),
                missing.join(", ")
            );
        }
    }

    let mut seen_in_checksums = HashSet::new();
    let mut artifacts = Vec::with_capacity(files_by_name.len());
    for (name, path) in &files_by_name {
        let expected_sha = expected_checksums.get(name).with_context(|| {
            format!(
                "artifact '{name}' is missing from {}",
                checksums_path.display()
            )
        })?;
        seen_in_checksums.insert(name.as_str());
        let (actual_sha, size) = sha256_hex_file(path)?;
        if &actual_sha != expected_sha {
            bail!(
                "SHA-256 mismatch for '{name}': checksums.txt has {expected_sha}, file has {actual_sha}"
            );
        }
        let (kind, target) = classify_artifact(name, &opts.tag);
        artifacts.push(ReleaseArtifactEntry {
            name: name.clone(),
            sha256: actual_sha,
            size,
            kind: kind.to_string(),
            target,
        });
    }

    for name in expected_checksums.keys() {
        if !seen_in_checksums.contains(name.as_str()) {
            bail!(
                "checksums.txt lists '{name}' which is absent from {}",
                artifacts_dir.display()
            );
        }
    }

    let channel = match &opts.channel {
        Some(c) => {
            if !matches!(c.as_str(), "stable" | "rc" | "nightly") {
                bail!("invalid --channel '{c}' (expected stable, rc, or nightly)");
            }
            c.clone()
        }
        None => infer_channel(&opts.tag).to_string(),
    };

    let commit = match &opts.commit {
        Some(c) => c.trim().to_ascii_lowercase(),
        None => resolve_git_commit(repo_root)?,
    };
    let workspace_version = match &opts.workspace_version {
        Some(v) => v.trim().to_string(),
        None => read_workspace_version(repo_root)?,
    };

    let manifest = ReleaseManifestV1 {
        schema_version: 1,
        tag: opts.tag.clone(),
        commit,
        workspace_version,
        channel,
        generated_at: chrono::Utc::now().to_rfc3339(),
        artifacts,
    };

    validate_manifest_against_schema(repo_root, &manifest)?;
    Ok(manifest)
}

/// Validate a [`ReleaseManifestV1`] against `contracts/distribution/release-manifest.v1.schema.json`.
pub fn validate_manifest_against_schema(
    repo_root: &Path,
    manifest: &ReleaseManifestV1,
) -> Result<()> {
    let schema_path = repo_root.join(SCHEMA_REL);
    let schema_raw = read_utf8_path_capped(&schema_path)
        .with_context(|| format!("read {}", schema_path.display()))?;
    let schema_val: serde_json::Value = serde_json::from_str(&schema_raw)
        .with_context(|| format!("parse {}", schema_path.display()))?;
    let validator = vox_jsonschema_util::compile_validator(&schema_val, schema_path.display())
        .context("compile release-manifest.v1.schema.json")?;
    let instance = serde_json::to_value(manifest).context("serialize release manifest")?;
    vox_jsonschema_util::validate(
        &instance,
        &validator,
        format!("release-manifest vs {}", schema_path.display()),
    )
    .map_err(|e| anyhow!("{e:#}"))?;
    Ok(())
}

/// Execute `vox ci release-manifest`.
pub fn run(repo_root: &Path, opts: ReleaseManifestOpts) -> Result<()> {
    let out_path = match &opts.out {
        Some(p) => resolve_path(repo_root, p),
        None => resolve_path(repo_root, &opts.artifacts_dir).join("release-manifest.v1.json"),
    };

    let computed = build_and_validate_manifest(repo_root, &opts)?;

    if opts.validate_only {
        let existing_raw = fs::read_to_string(&out_path)
            .with_context(|| format!("read existing manifest {}", out_path.display()))?;
        let existing: ReleaseManifestV1 = serde_json::from_str(&existing_raw)
            .with_context(|| format!("parse {}", out_path.display()))?;
        validate_manifest_against_schema(repo_root, &existing)?;
        if existing.tag != computed.tag
            || existing.channel != computed.channel
            || existing.artifacts != computed.artifacts
        {
            bail!(
                "existing manifest {} does not match artifacts in {}",
                out_path.display(),
                opts.artifacts_dir.display()
            );
        }
        println!(
            "release-manifest OK (validated {}, {} artifacts)",
            out_path.display(),
            existing.artifacts.len()
        );
        return Ok(());
    }

    if let Some(parent) = out_path.parent() {
        fs::create_dir_all(parent).with_context(|| format!("create {}", parent.display()))?;
    }
    let json = serde_json::to_string_pretty(&computed).context("serialize manifest JSON")?;
    fs::write(&out_path, format!("{json}\n"))
        .with_context(|| format!("write {}", out_path.display()))?;
    println!(
        "release-manifest OK (wrote {}, {} artifacts, channel={})",
        out_path.display(),
        computed.artifacts.len(),
        computed.channel
    );
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    fn repo_root_for_tests() -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .parent()
            .and_then(Path::parent)
            .expect("workspace root")
            .to_path_buf()
    }

    fn seed_full_core_artifacts(dir: &Path, tag: &str) -> String {
        let mut checksums = String::new();
        for target in REQUIRED_CORE_TARGETS {
            let ext = if target.contains("windows") {
                "zip"
            } else {
                "tar.gz"
            };
            let subdir = dir.join(format!("release-{target}-vox"));
            fs::create_dir_all(&subdir).unwrap();
            for bin in REQUIRED_CORE_BINARIES {
                let name = format!("{bin}-{tag}-{target}.{ext}");
                let path = subdir.join(&name);
                let payload = format!("payload:{name}").into_bytes();
                fs::write(&path, &payload).unwrap();
                let (sha, _) = sha256_hex_file(&path).unwrap();
                checksums.push_str(&format!("{sha}  {name}\n"));
            }
        }
        fs::write(dir.join("checksums.txt"), &checksums).unwrap();
        checksums
    }

    #[test]
    fn infer_channel_classifies_stable_rc_and_nightly() {
        assert_eq!(infer_channel("v0.7.0"), "stable");
        assert_eq!(infer_channel("v0.7.0-rc.5"), "rc");
        assert_eq!(infer_channel("nightly-20261216"), "nightly");
    }

    #[test]
    fn classify_artifact_identifies_core_desktop_plugin_and_installers() {
        assert_eq!(
            classify_artifact(
                "vox-v0.7.0-rc.5-x86_64-unknown-linux-gnu.tar.gz",
                "v0.7.0-rc.5"
            ),
            ("core", "x86_64-unknown-linux-gnu".to_string())
        );
        assert_eq!(
            classify_artifact(
                "axis-v0.7.0-rc.5-aarch64-apple-darwin.tar.gz",
                "v0.7.0-rc.5"
            ),
            ("desktop", "aarch64-apple-darwin".to_string())
        );
        assert_eq!(
            classify_artifact("mens-candle-metal-v0.7.0-macos-aarch64.zip", "v0.7.0-rc.5"),
            ("plugin", "macos-aarch64".to_string())
        );
        assert_eq!(
            classify_artifact("install.sh", "v0.7.0"),
            ("installer", "noarch".to_string())
        );
    }

    #[test]
    fn builds_and_validates_complete_manifest_and_validate_only_passes() {
        let tmp = tempdir().unwrap();
        let dir = tmp.path().join("release-artifacts");
        fs::create_dir_all(&dir).unwrap();
        let mut checksums = seed_full_core_artifacts(&dir, "v0.7.0-rc.5");

        let plugin_dir = dir.join("release-gpu-metal-macos-aarch64");
        fs::create_dir_all(&plugin_dir).unwrap();
        let plugin_path = plugin_dir.join("mens-candle-metal-v0.7.0-macos-aarch64.zip");
        fs::write(&plugin_path, b"zip-bytes").unwrap();
        let (p_sha, _) = sha256_hex_file(&plugin_path).unwrap();
        checksums.push_str(&format!(
            "{p_sha}  mens-candle-metal-v0.7.0-macos-aarch64.zip\n"
        ));
        fs::write(dir.join("checksums.txt"), checksums).unwrap();

        let out_path = dir.join("release-manifest.v1.json");
        let opts = ReleaseManifestOpts {
            artifacts_dir: dir.clone(),
            checksums: None,
            out: Some(out_path.clone()),
            tag: "v0.7.0-rc.5".to_string(),
            commit: Some("0123456789abcdef0123456789abcdef01234567".to_string()),
            workspace_version: Some("0.7.0".to_string()),
            channel: None,
            validate_only: false,
            allow_partial: false,
        };
        let repo = repo_root_for_tests();
        run(&repo, opts.clone()).expect("manifest generation must succeed");
        assert!(out_path.is_file());

        let parsed: ReleaseManifestV1 =
            serde_json::from_str(&fs::read_to_string(&out_path).unwrap()).unwrap();
        assert_eq!(parsed.schema_version, 1);
        assert_eq!(parsed.channel, "rc");
        assert_eq!(parsed.artifacts.len(), 21);

        let verify_opts = ReleaseManifestOpts {
            validate_only: true,
            ..opts
        };
        run(&repo, verify_opts).expect("validate_only must succeed");
    }

    #[test]
    fn rejects_missing_core_archive() {
        let tmp = tempdir().unwrap();
        let dir = tmp.path().join("release-artifacts");
        fs::create_dir_all(&dir).unwrap();
        seed_full_core_artifacts(&dir, "v0.7.0");
        // Remove one required core archive and its checksum entry.
        let removed = dir.join(
            "release-x86_64-unknown-linux-gnu-vox/vox-lsp-v0.7.0-x86_64-unknown-linux-gnu.tar.gz",
        );
        fs::remove_file(removed).unwrap();

        let opts = ReleaseManifestOpts {
            artifacts_dir: dir,
            checksums: None,
            out: None,
            tag: "v0.7.0".to_string(),
            commit: Some("0123456".to_string()),
            workspace_version: Some("0.7.0".to_string()),
            channel: None,
            validate_only: false,
            allow_partial: false,
        };
        let err = build_and_validate_manifest(&repo_root_for_tests(), &opts).unwrap_err();
        assert!(err.to_string().contains("missing 1 required core archive"));
    }

    #[test]
    fn rejects_sha256_mismatch() {
        let tmp = tempdir().unwrap();
        let dir = tmp.path().join("release-artifacts");
        fs::create_dir_all(&dir).unwrap();
        seed_full_core_artifacts(&dir, "v0.7.0");
        // Tamper one archive after checksums.txt was written.
        let tampered = dir.join(
            "release-x86_64-unknown-linux-gnu-vox/vox-v0.7.0-x86_64-unknown-linux-gnu.tar.gz",
        );
        fs::write(tampered, b"tampered!").unwrap();

        let opts = ReleaseManifestOpts {
            artifacts_dir: dir,
            checksums: None,
            out: None,
            tag: "v0.7.0".to_string(),
            commit: Some("0123456".to_string()),
            workspace_version: Some("0.7.0".to_string()),
            channel: None,
            validate_only: false,
            allow_partial: false,
        };
        let err = build_and_validate_manifest(&repo_root_for_tests(), &opts).unwrap_err();
        assert!(err.to_string().contains("SHA-256 mismatch"));
    }

    #[test]
    fn rejects_build_scraps() {
        let tmp = tempdir().unwrap();
        let dir = tmp.path().join("release-artifacts");
        fs::create_dir_all(&dir).unwrap();
        seed_full_core_artifacts(&dir, "v0.7.0");
        fs::write(dir.join("vox.pdb"), b"debug-symbols").unwrap();

        let opts = ReleaseManifestOpts {
            artifacts_dir: dir,
            checksums: None,
            out: None,
            tag: "v0.7.0".to_string(),
            commit: Some("0123456".to_string()),
            workspace_version: Some("0.7.0".to_string()),
            channel: None,
            validate_only: false,
            allow_partial: false,
        };
        let err = build_and_validate_manifest(&repo_root_for_tests(), &opts).unwrap_err();
        assert!(err.to_string().contains("build scrap detected"));
    }
}
