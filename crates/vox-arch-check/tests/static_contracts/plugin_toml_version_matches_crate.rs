//! Plugin.toml version parity checks for candle plugins.

fn workspace_pkg_version() -> String {
    let raw = include_str!("../../../../Cargo.toml");
    let parsed: toml::Value = raw
        .parse()
        .expect("workspace Cargo.toml must be valid TOML");
    parsed["workspace"]["package"]["version"]
        .as_str()
        .expect("[workspace.package] version must be a string")
        .to_string()
}

#[test]
fn cuda_plugin_toml_version_matches_crate_version() {
    let expected = workspace_pkg_version();
    let main_src = include_str!("../../../vox-plugin-mens-candle-cuda/Plugin.toml");
    let cpu_src = include_str!("../../../vox-plugin-mens-candle-cuda/Plugin.cpu.toml");
    let get = |src: &str| -> (String, i64) {
        let v: toml::Value = src.parse().unwrap();
        (
            v["plugin"]["version"].as_str().unwrap().to_string(),
            v["plugin"]["payload"]["abi-version"].as_integer().unwrap(),
        )
    };
    let main = get(main_src);
    let cpu = get(cpu_src);
    assert_eq!(main.0, expected, "cuda Plugin.toml version mismatch");
    assert_eq!(
        cpu, main,
        "cuda Plugin.cpu.toml version/abi-version must match Plugin.toml"
    );
}

#[test]
fn metal_plugin_toml_version_matches_crate_version() {
    let expected = workspace_pkg_version();
    let manifest = include_str!("../../../vox-plugin-mens-candle-metal/Plugin.toml");
    let parsed: toml::Value = manifest.parse().expect("Plugin.toml must be valid TOML");
    let declared = parsed["plugin"]["version"]
        .as_str()
        .expect("Plugin.toml must have [plugin] version as a string");
    assert_eq!(declared, expected, "metal Plugin.toml version mismatch");
}
