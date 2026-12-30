//! Bundled skills are instructions a model follows, so each one must be true: it names only
//! tools that Vox registers.
//!
//! There is no allowlist. If a correct sentence trips a check, reword the sentence.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use regex::Regex;

use super::vendor_skills_fixture_test::repo_root;

fn entries(dir: &Path) -> Vec<PathBuf> {
    let mut paths: Vec<PathBuf> = std::fs::read_dir(dir)
        .unwrap_or_else(|e| panic!("reading {}: {e}", dir.display()))
        .map(|e| e.expect("directory entry").path())
        .collect();
    paths.sort();
    paths
}

fn name_of(path: &Path) -> &str {
    path.file_name().and_then(|n| n.to_str()).unwrap_or("")
}

fn read(path: &Path) -> String {
    std::fs::read_to_string(path).unwrap_or_else(|e| panic!("reading {}: {e}", path.display()))
}

fn plugin_dirs(root: &Path) -> Vec<PathBuf> {
    entries(&root.join("crates"))
        .into_iter()
        .filter(|dir| dir.is_dir() && name_of(dir).starts_with("vox-plugin-"))
        .collect()
}

/// `assets/skills/*/SKILL.md` and `crates/vox-plugin-*/*.skill.md`.
fn bundled_skills(root: &Path) -> Vec<PathBuf> {
    let mut files: Vec<PathBuf> = entries(&root.join("assets/skills"))
        .into_iter()
        .map(|dir| dir.join("SKILL.md"))
        .filter(|file| file.is_file())
        .collect();
    files.extend(
        plugin_dirs(root)
            .iter()
            .flat_map(|dir| entries(dir))
            .filter(|file| name_of(file).ends_with(".skill.md")),
    );
    assert!(files.len() > 40, "read only {} skill files", files.len());
    files
}

/// Print a finding as `path: fault`, relative to the repository.
fn finding(root: &Path, file: &Path, fault: &str) -> String {
    let file = file.strip_prefix(root).unwrap_or(file);
    format!("{}: {fault}", file.display())
}

/// The `vox_` names in `text` that are neither a registered tool nor a crate.
///
/// `vox_x_*` stands for the registered tools that start with `vox_x_`; there must be one.
fn unknown_tools(
    text: &str,
    registered: &BTreeSet<&str>,
    crate_idents: &BTreeSet<String>,
) -> Vec<String> {
    let token = Regex::new(r"\bvox_[a-z0-9_]+\*?").expect("valid regex");
    let known = |token: &str| match token.strip_suffix('*') {
        Some(prefix) => registered.iter().any(|name| name.starts_with(prefix)),
        None => {
            crate_idents.contains(token)
                || registered.contains(vox_orchestrator_mcp::canonical_tool_name(token))
        }
    };
    let unknown: BTreeSet<&str> = token
        .find_iter(text)
        .map(|m| m.as_str())
        .filter(|token| !known(token))
        .collect();
    unknown.into_iter().map(str::to_string).collect()
}

fn registered_tools() -> BTreeSet<&'static str> {
    vox_mcp_registry::TOOL_REGISTRY
        .iter()
        .map(|tool| tool.name)
        .collect()
}

/// The directories below `crates/`, spelled as Rust names.
fn crate_idents(root: &Path) -> BTreeSet<String> {
    entries(&root.join("crates"))
        .iter()
        .filter(|dir| dir.is_dir())
        .map(|dir| name_of(dir).replace('-', "_"))
        .collect()
}

#[test]
fn bundled_skills_name_only_registered_tools() {
    let root = repo_root();
    let (registered, crates) = (registered_tools(), crate_idents(&root));

    // The plugin manifests and the catalog repeat the tool names and descriptions.
    let mut files = bundled_skills(&root);
    files.extend(
        plugin_dirs(&root)
            .iter()
            .map(|dir| dir.join("Plugin.toml"))
            .filter(|file| file.is_file()),
    );
    files.push(root.join("crates/vox-plugin-catalog/catalog.toml"));

    let findings: Vec<String> = files
        .iter()
        .flat_map(|file| {
            unknown_tools(&read(file), &registered, &crates)
                .into_iter()
                .map(|token| finding(&root, file, &token))
        })
        .collect();
    assert!(
        findings.is_empty(),
        "skills name tools that Vox does not have:\n{}",
        findings.join("\n")
    );
}

#[test]
fn bundled_skills_check_reports_an_unknown_tool() {
    let (registered, crates) = (registered_tools(), crate_idents(&repo_root()));
    let unknown = |text: &str| unknown_tools(text, &registered, &crates);

    assert_eq!(unknown("Call `vox_no_such_tool`."), ["vox_no_such_tool"]);
    assert_eq!(unknown("`vox_no_such_crate::run`"), ["vox_no_such_crate"]);
    assert_eq!(unknown("the `vox_nope_*` tools"), ["vox_nope_*"]);

    let alias = "vox_ludus_progress_snapshot";
    assert!(!registered.contains(alias), "{alias} must be an alias");
    for text in [
        "vox_repo_query_text",
        alias,
        "vox_browser_*",
        "vox_orchestrator",
        "vox_orchestrator::planning",
    ] {
        assert!(unknown(text).is_empty(), "{text} is known");
    }
}
