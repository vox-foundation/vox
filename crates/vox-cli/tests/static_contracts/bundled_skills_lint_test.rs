//! Bundled skills are instructions a model follows, so each one must be true: it names only
//! tools that Vox registers, its manifest is valid, and the files it points at exist.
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

#[test]
fn bundled_skills_have_valid_manifests() {
    let root = repo_root();
    let checked = vox_cli_ci::agentskills_compliance::run_at(&root).expect("valid manifests");
    assert!(checked > 40, "checked only {checked} skill files");

    let findings: Vec<String> = bundled_skills(&root)
        .iter()
        .filter_map(|file| {
            let err = vox_plugin_host::skill_parser::parse_skill_md(&read(file)).err()?;
            Some(finding(&root, file, &err.to_string()))
        })
        .collect();
    assert!(findings.is_empty(), "{}", findings.join("\n"));
}

/// The relative paths in a skill that do not exist below `skill_dir`, outside fenced code.
///
/// Checked: markdown link targets, and backtick paths that start with a usual skill folder or a
/// folder of this skill. A `*` in the file name must match at least one file.
///
/// Not checked: a bare file name in backticks. When this was written, 60 of them had no file
/// beside the skill, and every one was an output or an outside file (`ROADMAP.md`,
/// `package.json`). So a misspelt bare name of a skill's own file is not caught.
fn missing_files(skill_dir: &Path, text: &str) -> Vec<String> {
    let mut folders: Vec<String> = [
        "./",
        "skills/",
        "scripts/",
        "references/",
        "reference/",
        "assets/",
        "templates/",
    ]
    .map(str::to_string)
    .to_vec();
    folders.extend(
        entries(skill_dir)
            .iter()
            .filter(|path| path.is_dir())
            .map(|path| format!("{}/", name_of(path))),
    );
    let exists = |path: &str| {
        let path = skill_dir.join(path);
        match (name_of(&path).split_once('*'), path.parent()) {
            (Some((start, end)), Some(dir)) => {
                dir.is_dir()
                    && entries(dir).iter().any(|file| {
                        name_of(file)
                            .strip_prefix(start)
                            .is_some_and(|rest| rest.ends_with(end))
                    })
            }
            _ => path.exists(),
        }
    };

    let code = Regex::new(r"`([^`]+)`").expect("valid regex");
    let link = Regex::new(r"\]\(([^)\s]+)").expect("valid regex");
    let mut missing = Vec::new();
    let mut fence: Option<(char, usize)> = None;
    for line in text.lines().map(str::trim_start) {
        let mark = line.chars().next().filter(|c| "`~".contains(*c));
        if let Some(mark) = mark {
            let rest = line.trim_start_matches(mark);
            let len = line.len() - rest.len();
            match fence {
                None if len >= 3 && !rest.contains('`') => {
                    fence = Some((mark, len));
                    continue;
                }
                Some((open, min)) if mark == open && len >= min && rest.trim().is_empty() => {
                    fence = None;
                    continue;
                }
                _ => {}
            }
        }
        if fence.is_some() {
            continue;
        }
        let paths = code
            .captures_iter(line)
            // `scripts/x.py --help` names the file `scripts/x.py`.
            .filter_map(|c| c.get(1)?.as_str().split_whitespace().next())
            .filter(|path| folders.iter().any(|folder| path.starts_with(folder)));
        let without_code = code.replace_all(line, "");
        let links = link
            .captures_iter(&without_code)
            .filter_map(|c| c.get(1)?.as_str().split('#').next())
            .filter(|target| {
                !target.is_empty() && !target.contains("://") && !target.starts_with("mailto:")
            });
        missing.extend(
            paths
                .chain(links)
                .filter(|path| !exists(path))
                .map(str::to_string),
        );
    }
    missing
}

#[test]
fn bundled_skills_point_at_existing_files() {
    let root = repo_root();
    let findings: Vec<String> = bundled_skills(&root)
        .iter()
        .flat_map(|file| {
            let dir = file.parent().expect("a skill is in a directory");
            missing_files(dir, &read(file))
                .into_iter()
                .map(|path| finding(&root, file, &path))
        })
        .collect();
    assert!(
        findings.is_empty(),
        "skills point at files that do not exist:\n{}",
        findings.join("\n")
    );
}

#[test]
fn bundled_skills_check_reports_a_missing_file() {
    let skill = tempfile::tempdir().expect("tempdir");
    std::fs::create_dir(skill.path().join("themes")).expect("mkdir");
    std::fs::write(skill.path().join("themes/dark-1.md"), "").expect("write");
    let missing = |text: &str| missing_files(skill.path(), text);

    assert_eq!(missing("See [guide](guide.md#top)."), ["guide.md"]);
    assert_eq!(missing("Run `scripts/x.py --help`."), ["scripts/x.py"]);
    assert_eq!(missing("Use `themes/light.md`."), ["themes/light.md"]);
    assert_eq!(missing("Read `themes/light-*.md`."), ["themes/light-*.md"]);
    assert_eq!(missing("```sh\nls\n```\n[a](b.md)"), ["b.md"]);

    for text in [
        "[dark](themes/dark-1.md) and `themes/dark-*.md`",
        "```md\n[a](b.md) `scripts/x.py`\n```",
        "[web](https://example.com/a.md) [mail](mailto:a@example.com) [top](#top)",
        "Write `STATE.md`.",
    ] {
        assert!(missing(text).is_empty(), "{text}: {:?}", missing(text));
    }
}
