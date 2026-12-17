//! Typed reader for the distribution SSOT (`contracts/distribution/profiles.v1.yaml`).
//!
//! The SSOT is embedded at compile time so release binaries can validate tiers
//! without needing access to the source repository.

/// The distribution SSOT, embedded at compile time.
pub const PROFILES_YAML: &str = include_str!("../profiles.v1.yaml");

use serde::Deserialize;

#[derive(Debug, Deserialize, PartialEq, Eq)]
pub struct Profiles {
    pub schema_version: u32,
    pub rust_version: String,
    pub binaries: Vec<String>,
    /// Axis desktop identity + asset naming. Required in the live SSOT;
    /// optional only so tiny unit-test fixtures stay short.
    #[serde(default)]
    pub desktop: Option<DesktopSpec>,
    pub tiers: std::collections::BTreeMap<String, Tier>,
    pub publish: Publish,
    pub non_publishable: Vec<String>,
}

/// Desktop (Axis) packaging identity from the distribution SSOT.
#[derive(Debug, Clone, Deserialize, PartialEq, Eq)]
pub struct DesktopSpec {
    pub product_name: String,
    pub display_name: String,
    pub app_id: String,
    pub binary: String,
    pub asset_prefix: String,
}

#[derive(Debug, Deserialize, PartialEq, Eq)]
pub struct Tier {
    pub description: String,
    pub binaries: Vec<String>,
    /// Layer-2 catalog bundle id (`vox-base` / `vox-fullstack` / `vox-dev`).
    /// Orthogonal to `binaries`; resolved by `vox_plugin_catalog::bundle_resolved`.
    #[serde(default)]
    pub bundle: Option<String>,
    /// When true, `voxup install` also fetches and installs the Axis desktop payload.
    #[serde(default)]
    pub include_desktop: bool,
    pub build_deps: Vec<String>,
    pub runtime_optional: Vec<String>,
}

#[derive(Debug, Deserialize, PartialEq, Eq)]
pub struct Publish {
    pub enabled: bool,
    pub crates: Vec<String>,
}

/// Parse the SSOT from a YAML string.
pub fn parse(yaml: &str) -> Result<Profiles, serde_yaml::Error> {
    serde_yaml::from_str(yaml)
}

/// Extract `versions.rust` from a workspace-toolchain.v1.yaml document.
// Used by crates/voxup/tests/distribution_parity.rs; clippy can't see cross-unit usage.
#[allow(dead_code)]
pub fn toolchain_rust_version(yaml: &str) -> Option<String> {
    let v: serde_yaml::Value = serde_yaml::from_str(yaml).ok()?;
    v["versions"]["rust"].as_str().map(String::from)
}

/// Extract crate names from `_public.toml`: `[[crates]] name = "..."` tables
/// (current format) or a legacy `crates = ["..."]` string array.
// Used by crates/voxup/tests/distribution_parity.rs; clippy can't see cross-unit usage.
#[allow(dead_code)]
pub fn public_toml_crates(toml_text: &str) -> Vec<String> {
    let v: toml::Value = match toml::from_str(toml_text) {
        Ok(v) => v,
        Err(_) => return Vec::new(),
    };
    v.get("crates")
        .and_then(|c| c.as_array())
        .map(|a| {
            a.iter()
                .filter_map(|x| x.as_str().or_else(|| x.get("name")?.as_str()))
                .map(String::from)
                .collect()
        })
        .unwrap_or_default()
}

/// True iff a Cargo.toml sets `[package] publish = false`.
// Used by crates/voxup/tests/distribution_parity.rs; clippy can't see cross-unit usage.
#[allow(dead_code)]
pub fn cargo_publish_is_false(cargo_toml_text: &str) -> bool {
    let v: toml::Value = match toml::from_str(cargo_toml_text) {
        Ok(v) => v,
        Err(_) => return false,
    };
    matches!(
        v.get("package").and_then(|p| p.get("publish")),
        Some(toml::Value::Boolean(false))
    )
}

/// Validate that `tier` names a tier declared in the distribution SSOT.
///
/// Returns `Ok(())` on a known tier, or `Err` with a human-readable message
/// listing the valid tier names (derived from the SSOT, not hard-coded).
pub fn validate_tier(profiles_yaml: &str, tier: &str) -> Result<(), String> {
    let profiles = parse(profiles_yaml).map_err(|e| format!("SSOT parse error: {e}"))?;
    if profiles.tiers.contains_key(tier) {
        return Ok(());
    }
    let mut valid: Vec<&str> = profiles.tiers.keys().map(String::as_str).collect();
    valid.sort_unstable();
    Err(format!(
        "unknown tier '{tier}'. Valid tiers: {}",
        valid.join(", ")
    ))
}

/// Map a Rust target triple (e.g. `aarch64-apple-darwin`) to the plugin
/// artifact triple key used in `Plugin.toml` and release `.zip` filenames
/// (`<id>-v<version>-<triple>.zip`).
pub fn plugin_triple_for_target(target: &str) -> Option<&'static str> {
    match target {
        "aarch64-apple-darwin" => Some("macos-aarch64"),
        "x86_64-apple-darwin" => Some("macos-x86_64"),
        "x86_64-unknown-linux-gnu" => Some("linux-x86_64"),
        "aarch64-unknown-linux-gnu" => Some("linux-aarch64"),
        "x86_64-pc-windows-msvc" => Some("windows-x86_64"),
        "aarch64-pc-windows-msvc" => Some("windows-aarch64"),
        _ => None,
    }
}

/// Candidate opt-in ML/speech plugin ids for `--ml` installs on `triple`.
///
/// Ordered with GPU backend before CPU fallback so Linux hosts without CUDA
/// fall back to `mens-candle-cpu` cleanly.
pub fn ml_plugin_ids_for_triple(triple: &str) -> &'static [&'static str] {
    match triple {
        "macos-aarch64" => &["mens-candle-metal", "oratio"],
        "macos-x86_64" => &["mens-candle-metal"],
        "linux-x86_64" => &["mens-candle-cuda", "mens-candle-cpu", "oratio"],
        "windows-x86_64" => &["oratio"],
        _ => &[],
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_minimal_manifest() {
        let yaml = r#"
schema_version: 1
rust_version: "1.98.1"
binaries: [vox]
tiers:
  minimal:
    description: "x"
    binaries: [vox]
    build_deps: [rust]
    runtime_optional: []
publish:
  enabled: false
  crates: [voxup]
non_publishable: [vox-orchestrator-mcp]
"#;
        let p = parse(yaml).expect("must parse");
        assert_eq!(p.schema_version, 1);
        assert_eq!(p.rust_version, "1.98.1");
        assert!(p.tiers.contains_key("minimal"));
        assert!(!p.publish.enabled);
    }

    #[test]
    fn embedded_profiles_matches_contracts_ssot_if_present() {
        let repo_contracts_path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../contracts/distribution/profiles.v1.yaml");
        if repo_contracts_path.exists() {
            let ssot = std::fs::read_to_string(&repo_contracts_path)
                .expect("failed to read repo contracts distribution profiles");
            assert_eq!(
                PROFILES_YAML, ssot,
                "embedded profiles.v1.yaml must match contracts/distribution/profiles.v1.yaml"
            );
        }
    }

    #[test]
    fn embedded_ssot_default_and_full_include_desktop() {
        let p = parse(PROFILES_YAML).expect("embedded SSOT must parse");
        let desk = p.desktop.as_ref().expect("desktop block required");
        assert_eq!(desk.asset_prefix, "axis");
        assert_eq!(desk.binary, "vox-gui");
        assert_eq!(desk.display_name, "Axis");
        assert!(!p.tiers["minimal"].include_desktop);
        assert!(p.tiers["default"].include_desktop);
        assert!(p.tiers["full"].include_desktop);
        assert!(p.binaries.iter().any(|b| b == "vox-gui"));
    }

    #[test]
    fn plugin_triple_maps_supported_targets() {
        assert_eq!(
            plugin_triple_for_target("aarch64-apple-darwin"),
            Some("macos-aarch64")
        );
        assert_eq!(
            plugin_triple_for_target("x86_64-apple-darwin"),
            Some("macos-x86_64")
        );
        assert_eq!(
            plugin_triple_for_target("x86_64-unknown-linux-gnu"),
            Some("linux-x86_64")
        );
        assert_eq!(
            plugin_triple_for_target("x86_64-pc-windows-msvc"),
            Some("windows-x86_64")
        );
        assert_eq!(plugin_triple_for_target("riscv64-unknown-linux-gnu"), None);
    }

    #[test]
    fn ml_plugin_ids_include_expected_backends() {
        assert_eq!(
            ml_plugin_ids_for_triple("macos-aarch64"),
            &["mens-candle-metal", "oratio"]
        );
        assert_eq!(
            ml_plugin_ids_for_triple("linux-x86_64"),
            &["mens-candle-cuda", "mens-candle-cpu", "oratio"]
        );
        assert_eq!(ml_plugin_ids_for_triple("windows-x86_64"), &["oratio"]);
    }
}
