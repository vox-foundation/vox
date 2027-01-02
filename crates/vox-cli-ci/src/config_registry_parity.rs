//! `vox ci config-registry-parity`: every operational VOX_* env knob read in code
//! must be a row in vox_config::config_registry::CONFIG_KEYS (the searchable SSOT),
//! and every Env-homed registry row should be read in code. Baseline ratchet
//! grandfathers today's registration backlog (mirrors config-hygiene).

use std::collections::BTreeSet;
use std::path::Path;

/// Returns (unregistered_used, registered_unused).
pub fn parity(
    used: &BTreeSet<String>,
    registered: &BTreeSet<String>,
) -> (Vec<String>, Vec<String>) {
    (
        used.difference(registered).cloned().collect(),
        registered.difference(used).cloned().collect(),
    )
}

/// True if `used` is registered, either exactly or via a registered prefix row
/// (a registry name ending in `_` that prefixes `used`, e.g. `VOX_DB_`).
fn is_registered(used: &str, registered: &BTreeSet<String>) -> bool {
    if registered.contains(used) {
        return true;
    }
    registered
        .iter()
        .any(|reg| reg.ends_with('_') && used.starts_with(reg.as_str()))
}

/// `VOX_*` names that appear as a whole string literal (`"VOX_FOO"`) in `src`.
///
/// An env knob is read through a string literal (directly or via a `const`), so
/// that is what counts as a use. Bare identifiers (`VOX_LOCAL_ENDPOINT_DEFAULT`
/// is a URL const), names inside prose (doc comments, error hints, "this is not
/// a toggle" messages) and fragments of longer identifiers (`__VOX_DRIVE_LIVE__`)
/// are not reads.
fn quoted_env_names(src: &str) -> impl Iterator<Item = &str> {
    static RE: std::sync::OnceLock<regex::Regex> = std::sync::OnceLock::new();
    RE.get_or_init(|| regex::Regex::new(r#""(VOX_[A-Z0-9_]+)""#).unwrap())
        .captures_iter(src)
        .filter_map(|c| c.get(1).map(|m| m.as_str()))
}

/// `src` without its trailing inline test module (`#[cfg(test)]` + `mod …` at column 0).
/// Test code that names a var it asserts is *never* passed is not a read.
fn without_test_module(src: &str) -> &str {
    match src.find("\n#[cfg(test)]\nmod ") {
        Some(i) => &src[..i],
        None => src,
    }
}

/// Scan all non-test `.rs` under `crates/` for quoted `VOX_*` env-knob names,
/// skipping integration-test dirs, this gate file and the registry-definition
/// files (so we count *uses*, not the registry/operator definitions themselves).
fn scan_env_uses(root: &Path) -> BTreeSet<String> {
    let mut used = BTreeSet::new();
    collect_rs_files(&root.join("crates"), &mut |path, src| {
        let rel = path
            .strip_prefix(root)
            .unwrap_or(path)
            .display()
            .to_string()
            .replace('\\', "/");
        if rel.contains("config_registry_parity.rs")
            || rel.contains("config_registry.rs")
            || rel.contains("operator_registry.rs")
            || rel.contains("/tests/")
            // Example programs as data: VOX_* names in them are fixture strings, not reads.
            || rel.ends_with("rust_v98_exec/bank.rs")
        {
            return;
        }
        used.extend(quoted_env_names(without_test_module(src)).map(str::to_string));
    });
    used
}

/// The federated set of registered env-knob names, unioned across all SSOT
/// sources so the parity gate doesn't falsely flag a var that is registered in
/// only one of them:
///   1. the YAML registry (`contracts/config/registry.v1.yaml`, config-hygiene Check D),
///   2. Clavis-managed secret env names,
///   3. the typed Rust `CONFIG_KEYS` registry,
///   4. keys contributed by caller-supplied `#[derive(VoxConfig)]` domains (so
///      derived knobs need no hand-written `CONFIG_KEYS` rows while keeping
///      `vox-cli-ci` decoupled from heavy domain crates such as `vox-orchestrator`).
pub fn unified_registered_set_with_domains(
    root: &Path,
    domain_keys: &[vox_config::config_key::ConfigKey],
) -> BTreeSet<String> {
    let mut set = BTreeSet::new();
    // Source 1: YAML registry — parse via the same helper Check D uses.
    if let Ok(yaml) = std::fs::read_to_string(root.join("contracts/config/registry.v1.yaml")) {
        set.extend(crate::config_hygiene::load_registered_env_vars(&yaml));
    }
    // Source 2: Clavis-managed secret env names.
    set.extend(
        vox_secrets::managed_secret_env_names()
            .into_iter()
            .map(|s| s.to_string()),
    );
    // Source 3: typed Rust CONFIG_KEYS registry.
    set.extend(vox_config::config_registry::registered_keys().map(|k| k.to_string()));
    // Source 4: keys from caller-supplied #[derive(VoxConfig)] domains.
    for k in domain_keys {
        set.insert(k.key.to_string());
    }
    set
}

/// Convenience wrapper around [`unified_registered_set_with_domains`] with no extra
/// domain-derived keys.
pub fn unified_registered_set(root: &Path) -> BTreeSet<String> {
    unified_registered_set_with_domains(root, &[])
}

/// Path to the registration-backlog baseline, relative to repo root.
const BASELINE_REL_PATH: &str = "contracts/config/config-registry-baseline.txt";

/// Load baseline knob names. Non-empty, non-`#` lines are names. A missing file
/// yields an empty set (gate then fails on every unregistered name).
fn load_baseline(root: &Path) -> BTreeSet<String> {
    let mut set = BTreeSet::new();
    let path = root.join(BASELINE_REL_PATH);
    if let Ok(text) = std::fs::read_to_string(&path) {
        for raw in text.lines() {
            let line = raw.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            set.insert(line.to_string());
        }
    }
    set
}

/// Run the config-registry-parity gate with caller-supplied `#[derive(VoxConfig)]`
/// domain keys.
///
/// Every operational `VOX_*` env knob read in code must be a registry row (or
/// covered by a registered prefix row). A baseline ratchet grandfathers today's
/// registration backlog; the gate fails only on NEW unregistered names. With
/// `update_baseline`, regenerate the baseline from the current tree.
pub fn run_with_domains(
    update_baseline: bool,
    domain_keys: &[vox_config::config_key::ConfigKey],
) -> anyhow::Result<()> {
    let root = std::env::current_dir()?;
    let used = scan_env_uses(&root);
    let registered = unified_registered_set_with_domains(&root, domain_keys);

    // Unregistered = used names not covered by any registered exact/prefix row.
    let unregistered: BTreeSet<String> = used
        .iter()
        .filter(|u| !is_registered(u, &registered))
        .cloned()
        .collect();

    if update_baseline {
        let mut out = String::from(
            "# config-registry-parity baseline — registration backlog; burn down to 0. \
             Regenerate: vox ci config-registry-parity --update-baseline\n",
        );
        for name in &unregistered {
            out.push_str(name);
            out.push('\n');
        }
        let path = root.join(BASELINE_REL_PATH);
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        std::fs::write(&path, out)?;
        println!(
            "config-registry-parity: wrote {} grandfathered name(s) to {}",
            unregistered.len(),
            BASELINE_REL_PATH
        );
        return Ok(());
    }

    // Phantom/declared registry rows: registered but never read in code.
    let (_unreg_vec, registered_unused) = parity(&used, &registered);
    for name in &registered_unused {
        eprintln!(
            "[config-registry-parity] WARN registered but never read in code (phantom/declared): {name}"
        );
    }

    let baseline = load_baseline(&root);
    let news: Vec<&String> = unregistered
        .iter()
        .filter(|u| !baseline.contains(*u))
        .collect();
    let grandfathered = unregistered.len() - news.len();

    if news.is_empty() {
        println!("config-registry-parity OK: {grandfathered} grandfathered, 0 new");
        return Ok(());
    }
    for name in &news {
        eprintln!(
            "[config-registry-parity] {name} is read in code but not registered in CONFIG_KEYS"
        );
    }
    anyhow::bail!(
        "config-registry-parity found {} NEW unregistered env knob(s) ({} grandfathered). \
         Register them in vox_config::config_registry::CONFIG_KEYS, or run \
         `vox ci config-registry-parity --update-baseline` to grandfather.",
        news.len(),
        grandfathered
    )
}

/// Run the config-registry-parity gate without extra domain-derived keys.
pub fn run(update_baseline: bool) -> anyhow::Result<()> {
    run_with_domains(update_baseline, &[])
}

/// Recursive `.rs` walker (copied from config_hygiene): skips `target/` and
/// `*_tests.rs`/`tests.rs` so test-file references don't count.
fn collect_rs_files(dir: &Path, f: &mut impl FnMut(&Path, &str)) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            if path.file_name().is_some_and(|n| n == "target") {
                continue;
            }
            collect_rs_files(&path, f);
        } else if path.extension().is_some_and(|e| e == "rs") {
            let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("");
            if name.ends_with("_tests.rs") || name == "tests.rs" {
                continue;
            }
            if let Ok(src) = std::fs::read_to_string(&path) {
                f(&path, &src);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn flags_unregistered_and_phantom() {
        let used: BTreeSet<String> = ["VOX_A".into(), "VOX_B".into()].into_iter().collect();
        let reg: BTreeSet<String> = ["VOX_A".into(), "VOX_C".into()].into_iter().collect();
        let (unreg, unused) = parity(&used, &reg);
        assert_eq!(unreg, vec!["VOX_B".to_string()]);
        assert_eq!(unused, vec!["VOX_C".to_string()]);
    }

    #[test]
    fn only_whole_quoted_literals_count_as_uses() {
        let src = r#"
            let a = read_env("VOX_REAL_KNOB");
            const B: &str = "VOX_CONST_HELD_KNOB";
            pub const VOX_LOCAL_ENDPOINT_DEFAULT: &str = "http://127.0.0.1:11434";
            // add VOX_COMMENTED_IDEA if ever needed
            let hint = "point VOX_PROSE_MENTION at a dir";
            window.eval("window.__VOX_DRIVE_LIVE__=true;");
        "#;
        let got: Vec<&str> = quoted_env_names(src).collect();
        assert_eq!(got, vec!["VOX_REAL_KNOB", "VOX_CONST_HELD_KNOB"]);
    }

    #[test]
    fn an_inline_test_module_is_not_a_use() {
        // A test asserting a var is *never* passed (drive.rs: `k != "VOX_GUI_DRIVE_TOKEN"`)
        // was counted as a read and failed the gate.
        let src = "fn f() { read_env(\"VOX_REAL\"); }\n\n#[cfg(test)]\nmod tests {\n    fn t() { assert!(k != \"VOX_FORBIDDEN\"); }\n}\n";
        let got: Vec<&str> = quoted_env_names(without_test_module(src)).collect();
        assert_eq!(got, vec!["VOX_REAL"]);
    }

    #[test]
    fn prefix_row_covers_used_name() {
        let reg: BTreeSet<String> = ["VOX_DB_".into()].into_iter().collect();
        assert!(is_registered("VOX_DB_PATH", &reg));
        assert!(!is_registered("VOX_OTHER", &reg));
    }

    #[test]
    fn unified_registered_set_with_domains_merges_caller_domain_keys() {
        use vox_config::config_key::{ConfigKey, ConfigKind, DefaultValue, Group, Home, Status};
        use vox_config::operator_registry::ConfigClass;

        let dir = tempfile::tempdir().unwrap();
        let extra = [ConfigKey {
            key: "VOX_SYNTHETIC_DOMAIN_KEY_TEST",
            kind: ConfigKind::Int,
            default: DefaultValue::Literal("1"),
            bound: None,
            group: Group::Runtime,
            class: ConfigClass::NodeLocal,
            home: Home::Env,
            gui: None,
            secret: false,
            status: Status::Active,
            label: "synthetic",
            hint: "test domain key",
        }];
        let base = unified_registered_set(dir.path());
        assert!(!base.contains("VOX_SYNTHETIC_DOMAIN_KEY_TEST"));
        let merged = unified_registered_set_with_domains(dir.path(), &extra);
        assert!(merged.contains("VOX_SYNTHETIC_DOMAIN_KEY_TEST"));
    }

    #[test]
    fn run_with_domains_signature_callable() {
        let _fn_ptr: fn(bool, &[vox_config::config_key::ConfigKey]) -> anyhow::Result<()> =
            run_with_domains;
    }
}
