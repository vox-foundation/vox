//! Binary-freshness self-check.
//!
//! Detects when *this* `vox` binary is older than the working tree it is being
//! run inside, by comparing the **embedded** build number (baked in at compile
//! time by `vox_build_meta::emit`) against the **live** build number computed
//! from the repo at run time (`git rev-list --count HEAD`).
//!
//! Motivation: a stale installed `vox.exe` runs outdated guard logic and
//! allowlists, so `vox ci *` can produce confidently-wrong verdicts that do not
//! reflect the current source. Build number (not semver) is the right signal —
//! it catches *same-version* staleness (`0.6.0+build.601` vs
//! `0.6.0+build.1917`) that a semver compare misses.
//!
//! Scope: enforcement runs only on `vox ci *` and the guard-running `vox audit`
//! subcommands (everything except the AI-judged `effort`/`effort-route`), and as a
//! non-fatal `vox doctor` check. We deliberately do not add a git subprocess to
//! every `vox` invocation.

use std::path::Path;
use std::process::Command;

use anyhow::{Result, anyhow};

/// Build number baked in at compile time (`git rev-list --count HEAD`), or
/// `"dev"` when git was unavailable during the build.
pub const EMBEDDED_BUILD_NUMBER: &str = env!("VOX_BUILD_NUMBER");

/// Short git hash baked in at compile time, for diagnostics only.
pub const EMBEDDED_GIT_HASH: &str = env!("VOX_GIT_HASH");

/// Environment variable that downgrades the `vox ci *` hard-fail to a note.
pub const SKIP_ENV: &str = "VOX_SKIP_FRESHNESS_CHECK";

/// Refresh guidance for a contributor (source checkout): both the
/// managed-install and source-checkout remedies.
///
/// Install-method aware and ordered by the canonical model: the managed
/// `~/.vox/bin` install refreshes via `vox upgrade`; a source checkout via
/// `cargo install` (argv is the [`crate::utils::install_policy`] SSOT). The
/// embedded `crates/vox-cli` path is asserted to match the SSOT by a unit test
/// so the two cannot drift.
///
/// Only shown behind [`refresh_guidance`]/[`refresh_guidance_from`]'s
/// contributor-mode gate (spec §9.1) — an installed, non-contributor user has
/// neither `cargo` nor a checkout, so they get [`INSTALLED_REFRESH_GUIDANCE`]
/// instead.
pub(crate) const CONTRIBUTOR_REFRESH_GUIDANCE: &str = "for a managed install run `vox upgrade`; \
     from a source checkout run `cargo install --locked --path crates/vox-cli --force`";

/// Refresh guidance for an installed, non-contributor user: the managed-install
/// remedy only. Must not name `cargo` or a repo-relative path (spec §9.1) —
/// neither applies to someone without a source checkout.
pub(crate) const INSTALLED_REFRESH_GUIDANCE: &str = "run `vox upgrade`";

/// Persona-aware refresh guidance, evaluated from an explicit start path.
///
/// Pure and testable without mutating `cwd` — mirrors
/// [`crate::contributor_mode::locate_workspace_root_from`], which this is
/// built on.
pub(crate) fn refresh_guidance_from(start: &Path) -> &'static str {
    if crate::contributor_mode::locate_workspace_root_from(start).is_some() {
        CONTRIBUTOR_REFRESH_GUIDANCE
    } else {
        INSTALLED_REFRESH_GUIDANCE
    }
}

/// Persona-aware refresh guidance for the running process's current directory.
pub(crate) fn refresh_guidance() -> &'static str {
    std::env::current_dir()
        .map(|cwd| refresh_guidance_from(&cwd))
        .unwrap_or(INSTALLED_REFRESH_GUIDANCE)
}

/// True when `dir` is a Cargo build-output directory (`…/target/{debug,release}`
/// and below). Such dirs land on a developer's `PATH` and would otherwise make
/// the binary-SSOT check flag every in-progress local build as a divergence.
pub fn is_cargo_build_dir(dir: &std::path::Path) -> bool {
    let comps: Vec<&str> = dir
        .components()
        .filter_map(|c| c.as_os_str().to_str())
        .collect();
    comps
        .windows(2)
        .any(|w| w[0] == "target" && (w[1] == "debug" || w[1] == "release"))
}

/// Platform basename of the `vox` executable (`vox.exe` on Windows).
pub fn vox_binary_name() -> &'static str {
    if cfg!(windows) { "vox.exe" } else { "vox" }
}

/// Canonical install location for the `vox` binary: `~/.vox/bin/<vox>`.
///
/// Per the maintainer decision (2026-06-05), the voxup-managed `~/.vox/bin`
/// entry is the single source of truth (it is the user-facing proxy that
/// forwards to a managed toolchain). A second binary at `~/.cargo/bin` (see
/// [`cargo_install_path`]) that reports a different build number is a divergence
/// that [`crate::commands::diagnostics::doctor`] flags.
pub fn canonical_install_path() -> std::path::PathBuf {
    crate::fs_utils::user_home_dir()
        .join(".vox")
        .join("bin")
        .join(vox_binary_name())
}

/// The `cargo install` location for the `vox` binary: `~/.cargo/bin/<vox>`.
///
/// A known install root (what `cargo install --path crates/vox-cli` produces),
/// enumerated by the binary-SSOT check but **not** canonical — see
/// [`canonical_install_path`].
pub fn cargo_install_path() -> std::path::PathBuf {
    crate::fs_utils::user_home_dir()
        .join(".cargo")
        .join("bin")
        .join(vox_binary_name())
}

/// Extract the build number from a `vox --version` line such as
/// `vox 0.6.0+build.601 (abc1234)`. Returns `None` when the `+build.N` marker
/// is absent or non-numeric.
pub fn build_number_from_version_line(line: &str) -> Option<u64> {
    const MARKER: &str = "+build.";
    let start = line.find(MARKER)? + MARKER.len();
    let digits: String = line[start..]
        .chars()
        .take_while(char::is_ascii_digit)
        .collect();
    parse_build_number(&digits)
}

/// Distinct build numbers among a set of reports (ignoring non-responders).
///
/// More than one distinct value means installed `vox` binaries disagree — a
/// PATH-shadowing divergence.
pub fn distinct_build_numbers(reports: &[Option<u64>]) -> Vec<u64> {
    let mut seen: Vec<u64> = reports.iter().flatten().copied().collect();
    seen.sort_unstable();
    seen.dedup();
    seen
}

/// Result of comparing the embedded build number against the working tree.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Freshness {
    /// Binary is at or ahead of the working tree — safe.
    Fresh,
    /// Binary predates the working tree — its guard logic may be outdated.
    Stale { embedded: u64, live: u64 },
    /// Binary predates the tree, but no commit since its build touched any of
    /// its inputs (crate sources, embedded files, build files) — safe.
    Behind { embedded: u64, live: u64 },
    /// Could not determine (dev build, detached/no-git tree, parse failure).
    Unknown(&'static str),
}

/// Parse a build-number string into a comparable integer.
///
/// Returns `None` for the `"dev"` sentinel or any non-numeric value, which the
/// caller treats as [`Freshness::Unknown`] (never stale, never warn).
fn parse_build_number(s: &str) -> Option<u64> {
    s.trim().parse::<u64>().ok()
}

/// Pure classification of embedded-vs-live build numbers.
///
/// Only `embedded < live` is dangerous: the binary predates the source it is
/// judging. `embedded >= live` (a binary built at a newer commit than the
/// checked-out tree) is treated as fresh.
fn classify(embedded: Option<u64>, live: Option<u64>) -> Freshness {
    match (embedded, live) {
        (Some(embedded), Some(live)) => {
            if embedded < live {
                Freshness::Stale { embedded, live }
            } else {
                Freshness::Fresh
            }
        }
        (None, _) => Freshness::Unknown("binary has no numeric build number (dev build)"),
        (_, None) => {
            Freshness::Unknown("working tree build number unavailable (no git / detached)")
        }
    }
}

/// Live working-tree build number: `git -C <repo_root> rev-list --count HEAD`.
fn live_build_number(repo_root: &Path) -> Option<u64> {
    // vox-arch-check: allow git-exec
    let out = Command::new("git")
        .arg("-C")
        .arg(repo_root)
        .args(["rev-list", "--count", "HEAD"])
        .output()
        .ok()?;
    if !out.status.success() {
        return None;
    }
    let s = String::from_utf8(out.stdout).ok()?;
    parse_build_number(s.trim())
}

/// Evaluate this binary's freshness against `repo_root`.
///
/// Commit count alone over-reports: a docs- or asset-only commit makes every
/// installed binary "stale" and blocks all `vox ci` guards (phase 647). When the
/// count says stale we narrow it: only commits that touched an input of *this*
/// binary count. Anything we cannot prove irrelevant stays [`Freshness::Stale`].
pub fn evaluate(repo_root: &Path) -> Freshness {
    let verdict = classify(
        parse_build_number(EMBEDDED_BUILD_NUMBER),
        live_build_number(repo_root),
    );
    let Freshness::Stale { embedded, live } = verdict else {
        return verdict;
    };
    match (
        changed_paths_since(repo_root, EMBEDDED_GIT_HASH),
        binary_inputs(repo_root, BINARY_CRATE_DIR),
    ) {
        (Some(changed), Some(inputs)) if !touches_inputs(&changed, &inputs) => {
            Freshness::Behind { embedded, live }
        }
        _ => verdict,
    }
}

/// Repo-relative directory of the crate that builds this binary.
const BINARY_CRATE_DIR: &str = "crates/vox-cli";

/// Workspace files whose change rebuilds every crate.
const WORKSPACE_BUILD_INPUTS: &[&str] = &[
    "Cargo.toml",
    "Cargo.lock",
    "rust-toolchain.toml",
    "rust-toolchain",
    ".cargo/config.toml",
];

/// Repo-relative paths changed between `since` and `HEAD`, or `None` when the
/// embedded commit is unknown locally (shallow clone, foreign build).
fn changed_paths_since(repo_root: &Path, since: &str) -> Option<Vec<String>> {
    if since.is_empty() || since == "dev" || since == "unknown" {
        return None;
    }
    // vox-arch-check: allow git-exec
    let out = Command::new("git")
        .arg("-C")
        .arg(repo_root)
        .args(["diff", "--name-only", since, "HEAD", "--"])
        .output()
        .ok()?;
    if !out.status.success() {
        return None;
    }
    Some(
        String::from_utf8(out.stdout)
            .ok()?
            .lines()
            .filter(|l| !l.is_empty())
            .map(str::to_owned)
            .collect(),
    )
}

/// Pure: does any changed path equal or sit under one of `inputs`?
fn touches_inputs(changed: &[String], inputs: &[String]) -> bool {
    changed.iter().any(|c| {
        inputs
            .iter()
            .any(|i| c == i || c.starts_with(&format!("{}/", i.trim_end_matches('/'))))
    })
}

/// Every repo-relative input that can change this binary: the crate and its
/// transitive non-dev workspace path dependencies, files they embed via
/// `include_str!`/`include_bytes!`, `rerun-if-changed` paths in their build
/// scripts, and workspace build files. `None` when the manifests cannot be read.
pub(crate) fn binary_inputs(repo_root: &Path, crate_dir: &str) -> Option<Vec<String>> {
    let root_manifest: toml::Value =
        toml::from_str(&std::fs::read_to_string(repo_root.join("Cargo.toml")).ok()?).ok()?;
    let ws_deps = root_manifest
        .get("workspace")
        .and_then(|w| w.get("dependencies"))
        .and_then(toml::Value::as_table);

    let mut crates: Vec<String> = Vec::new();
    let mut queue = vec![crate_dir.to_owned()];
    while let Some(dir) = queue.pop() {
        if crates.contains(&dir) {
            continue;
        }
        let manifest: toml::Value =
            toml::from_str(&std::fs::read_to_string(repo_root.join(&dir).join("Cargo.toml")).ok()?)
                .ok()?;
        for (name, spec) in normal_and_build_deps(&manifest) {
            let path = match spec.get("path").and_then(toml::Value::as_str) {
                Some(p) => Some(normalize(&format!("{dir}/{p}"))),
                None if spec.get("workspace").and_then(toml::Value::as_bool) == Some(true) => {
                    ws_deps
                        .and_then(|t| t.get(&name))
                        .and_then(|s| s.get("path"))
                        .and_then(toml::Value::as_str)
                        .map(normalize)
                }
                None => None,
            };
            if let Some(p) = path {
                queue.push(p);
            }
        }
        crates.push(dir);
    }

    let mut inputs: Vec<String> = WORKSPACE_BUILD_INPUTS
        .iter()
        .map(|s| (*s).to_owned())
        .collect();
    for dir in &crates {
        inputs.extend(embedded_paths(repo_root, dir));
        inputs.push(dir.clone());
    }
    inputs.sort();
    inputs.dedup();
    Some(inputs)
}

/// `(name, spec)` for `[dependencies]`, `[build-dependencies]` and their
/// `[target.*]` variants. Dev-dependencies never reach the binary.
fn normal_and_build_deps(manifest: &toml::Value) -> Vec<(String, toml::Value)> {
    let mut tables = vec![manifest];
    if let Some(targets) = manifest.get("target").and_then(toml::Value::as_table) {
        tables.extend(targets.values());
    }
    let mut out = Vec::new();
    for t in tables {
        for key in ["dependencies", "build-dependencies"] {
            if let Some(deps) = t.get(key).and_then(toml::Value::as_table) {
                out.extend(deps.iter().map(|(k, v)| (k.clone(), v.clone())));
            }
        }
    }
    out
}

/// Repo-relative files embedded by `crate_dir`'s sources or watched by its build
/// script that live outside the crate directory itself.
fn embedded_paths(repo_root: &Path, crate_dir: &str) -> Vec<String> {
    let include = regex::Regex::new(
        r#"include_(?:str|bytes)!\(\s*(concat!\(\s*env!\(\s*"CARGO_MANIFEST_DIR"\s*\)\s*,\s*)?"([^"]+)""#,
    )
    .expect("static regex");
    let rerun = regex::Regex::new(r#"rerun-if-changed=([^"\s}]+)"#).expect("static regex");
    let mut out = Vec::new();
    for entry in walkdir::WalkDir::new(repo_root.join(crate_dir))
        .into_iter()
        .filter_map(Result::ok)
        .filter(|e| e.path().extension().is_some_and(|x| x == "rs"))
    {
        let Ok(src) = std::fs::read_to_string(entry.path()) else {
            continue;
        };
        let Ok(rel_file) = entry.path().strip_prefix(repo_root) else {
            continue;
        };
        let file_dir = rel_file
            .parent()
            .map(|p| p.to_string_lossy().replace('\\', "/"))
            .unwrap_or_default();
        for cap in include.captures_iter(&src) {
            let lit = &cap[2];
            let joined = if cap.get(1).is_some() {
                format!("{crate_dir}/{}", lit.trim_start_matches('/'))
            } else {
                format!("{file_dir}/{lit}")
            };
            out.push(normalize(&joined));
        }
        if entry.file_name() == "build.rs" {
            for cap in rerun.captures_iter(&src) {
                out.push(normalize(&format!("{crate_dir}/{}", &cap[1])));
            }
        }
    }
    out.retain(|p| !p.starts_with(&format!("{crate_dir}/")) && !p.starts_with(".."));
    out
}

/// Lexically resolve `.`/`..` in a `/`-separated repo-relative path.
fn normalize(path: &str) -> String {
    let mut parts: Vec<&str> = Vec::new();
    for seg in path.split('/') {
        match seg {
            "" | "." => {}
            ".." => {
                if parts.pop().is_none() {
                    parts.push("..");
                }
            }
            s => parts.push(s),
        }
    }
    parts.join("/")
}

/// Whether the operator asked to skip the freshness gate.
fn skip_requested() -> bool {
    std::env::var_os(SKIP_ENV).is_some_and(|v| !v.is_empty())
}

/// Human-readable staleness message for a verdict, or `None` when fresh/unknown.
fn staleness_message(freshness: &Freshness) -> Option<String> {
    match freshness {
        Freshness::Stale { embedded, live } => {
            let guidance = refresh_guidance();
            Some(format!(
                "installed vox is stale: built at commit {embedded} ({EMBEDDED_GIT_HASH}), \
                 but the working tree is at commit {live}. Its guard logic and allowlists \
                 may be outdated. Refresh: {guidance}."
            ))
        }
        Freshness::Fresh | Freshness::Behind { .. } | Freshness::Unknown(_) => None,
    }
}

/// Human-readable staleness message, or `None` when fresh/unknown.
pub fn staleness_warning(repo_root: &Path) -> Option<String> {
    staleness_message(&evaluate(repo_root))
}

/// Pure gate: hard-fail on `Stale` unless `skip` is set (then warn to stderr).
fn gate(freshness: &Freshness, skip: bool) -> Result<()> {
    let Some(msg) = staleness_message(freshness) else {
        return Ok(());
    };
    if skip {
        eprintln!("warning: {msg} ({SKIP_ENV} set — running anyway)");
        return Ok(());
    }
    Err(anyhow!(
        "{msg}\n\
         `vox ci` will not run a guard with a stale binary — its verdict would not \
         reflect the current source. Set {SKIP_ENV}=1 to override."
    ))
}

/// Gate for `vox ci *`: hard-fail when the binary is stale.
///
/// A stale guard verdict is worse than no verdict, so `vox ci` refuses to run
/// on a stale binary. Set [`SKIP_ENV`] to downgrade this to a printed note.
pub fn enforce_for_ci(repo_root: &Path) -> Result<()> {
    gate(&evaluate(repo_root), skip_requested())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_rejects_dev_and_garbage() {
        assert_eq!(parse_build_number("601"), Some(601));
        assert_eq!(parse_build_number("  1917 "), Some(1917));
        assert_eq!(parse_build_number("dev"), None);
        assert_eq!(parse_build_number(""), None);
        assert_eq!(parse_build_number("12a"), None);
    }

    #[test]
    fn classify_stale_only_when_binary_older() {
        assert_eq!(
            classify(Some(601), Some(1917)),
            Freshness::Stale {
                embedded: 601,
                live: 1917
            }
        );
    }

    #[test]
    fn classify_equal_is_fresh() {
        assert_eq!(classify(Some(1917), Some(1917)), Freshness::Fresh);
    }

    #[test]
    fn classify_ahead_is_fresh() {
        // Binary built at a newer commit than the checked-out tree is not "stale".
        assert_eq!(classify(Some(2000), Some(1917)), Freshness::Fresh);
    }

    #[test]
    fn classify_unknown_when_either_missing() {
        assert!(matches!(classify(None, Some(1)), Freshness::Unknown(_)));
        assert!(matches!(classify(Some(1), None), Freshness::Unknown(_)));
        assert!(matches!(classify(None, None), Freshness::Unknown(_)));
    }

    #[test]
    fn gate_blocks_stale_without_skip() {
        let stale = Freshness::Stale {
            embedded: 601,
            live: 1917,
        };
        assert!(gate(&stale, false).is_err());
        assert!(gate(&stale, true).is_ok());
    }

    #[test]
    fn gate_allows_fresh_and_unknown() {
        assert!(gate(&Freshness::Fresh, false).is_ok());
        assert!(gate(&Freshness::Unknown("dev"), false).is_ok());
        assert!(
            gate(
                &Freshness::Behind {
                    embedded: 1,
                    live: 9
                },
                false
            )
            .is_ok()
        );
    }

    #[test]
    fn normalize_resolves_dot_segments() {
        assert_eq!(
            normalize("crates/a/src/../../../contracts/x.json"),
            "contracts/x.json"
        );
        assert_eq!(normalize("./crates//a/"), "crates/a");
    }

    #[test]
    fn touches_inputs_matches_files_and_dirs_not_prefixes() {
        let inputs = vec!["crates/a".to_owned(), "contracts/x.json".to_owned()];
        assert!(touches_inputs(&["crates/a/src/lib.rs".into()], &inputs));
        assert!(touches_inputs(&["contracts/x.json".into()], &inputs));
        assert!(!touches_inputs(&["crates/ab/src/lib.rs".into()], &inputs));
        assert!(!touches_inputs(
            &["docs/src/assets/axis/hd/a.webp".into()],
            &inputs
        ));
    }

    /// Phase 647 before/after: the old count-only check called the binary stale
    /// for any commit; the input-aware check only for commits that touch what the
    /// binary compiles or embeds.
    #[test]
    fn binary_inputs_follow_deps_embeds_and_skip_dev_deps() {
        let tmp = tempfile::tempdir().unwrap();
        let r = tmp.path();
        let w = |p: &str, s: &str| {
            let f = r.join(p);
            std::fs::create_dir_all(f.parent().unwrap()).unwrap();
            std::fs::write(f, s).unwrap();
        };
        w(
            "Cargo.toml",
            "[workspace]\nmembers=[\"crates/*\"]\n[workspace.dependencies]\na={path=\"crates/a\"}\n",
        );
        w(
            "crates/bin/Cargo.toml",
            "[package]\nname=\"bin\"\n[dependencies]\na={workspace=true}\n\
             [target.'cfg(unix)'.dependencies]\nu={path=\"../u\"}\n\
             [dev-dependencies]\nt={path=\"../t\"}\n",
        );
        w(
            "crates/bin/build.rs",
            "fn main(){println!(\"cargo:rerun-if-changed=../../templates/t.txt\");}",
        );
        w("crates/a/Cargo.toml", "[package]\nname=\"a\"\n");
        w(
            "crates/a/src/lib.rs",
            "const X:&str=include_str!(\"../../../contracts/x.json\");\n\
             const Y:&str=include_str!(concat!(env!(\"CARGO_MANIFEST_DIR\"),\"/../../examples/e.vox\"));",
        );
        w("crates/u/Cargo.toml", "[package]\nname=\"u\"\n");
        w("crates/t/Cargo.toml", "[package]\nname=\"t\"\n");

        let inputs = binary_inputs(r, "crates/bin").expect("manifests readable");
        for want in [
            "crates/bin",
            "crates/a",
            "crates/u",
            "contracts/x.json",
            "examples/e.vox",
            "templates/t.txt",
            "Cargo.lock",
        ] {
            assert!(
                inputs.iter().any(|i| i == want),
                "missing {want} in {inputs:?}"
            );
        }
        assert!(
            !inputs.iter().any(|i| i == "crates/t"),
            "dev-dep leaked: {inputs:?}"
        );

        let docs_only = vec!["docs/src/assets/axis/hd/research-light-1280.webp".to_owned()];
        assert!(
            !touches_inputs(&docs_only, &inputs),
            "after: docs-only change no longer blocks"
        );
        for relevant in [
            "contracts/x.json",
            "crates/a/src/lib.rs",
            "Cargo.lock",
            "crates/u/x.rs",
        ] {
            assert!(
                touches_inputs(&[relevant.to_owned()], &inputs),
                "{relevant} must still block"
            );
        }
        assert!(!touches_inputs(
            &["crates/t/src/lib.rs".to_owned()],
            &inputs
        ));
    }

    #[test]
    fn real_vox_cli_inputs_include_embedded_contracts() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let inputs = binary_inputs(&root, BINARY_CRATE_DIR).expect("workspace manifests");
        assert!(inputs.iter().any(|i| i == "crates/vox-cli"));
        assert!(
            inputs.iter().any(|i| i.starts_with("contracts/")),
            "{inputs:?}"
        );
        assert!(!inputs.iter().any(|i| i.starts_with("docs/src/assets")));
    }

    #[test]
    fn build_number_parsed_from_version_line() {
        assert_eq!(
            build_number_from_version_line("vox 0.6.0+build.601 (abc1234)"),
            Some(601)
        );
        assert_eq!(
            build_number_from_version_line("0.6.0+build.1917"),
            Some(1917)
        );
        // No marker / dev build → None.
        assert_eq!(build_number_from_version_line("vox 0.6.0 (dev)"), None);
        assert_eq!(build_number_from_version_line("vox 0.6.0+build.dev"), None);
    }

    #[test]
    fn contributor_refresh_guidance_matches_install_policy_ssot() {
        // The source-install path embedded in the contributor message must
        // equal the SSOT, and it must also mention the managed-install path.
        assert!(
            CONTRIBUTOR_REFRESH_GUIDANCE
                .contains(crate::utils::install_policy::SOURCE_INSTALL_CLI_REL_PATH)
        );
        assert!(CONTRIBUTOR_REFRESH_GUIDANCE.contains("--locked"));
        assert!(CONTRIBUTOR_REFRESH_GUIDANCE.contains("vox upgrade"));
    }

    #[test]
    fn installed_refresh_guidance_names_no_cargo_and_no_repo_path() {
        // Spec §9.1: an installed, non-contributor user must never be told to
        // run `cargo` or shown a repo-relative path.
        assert!(!INSTALLED_REFRESH_GUIDANCE.contains("cargo"));
        assert!(!INSTALLED_REFRESH_GUIDANCE.contains("crates/"));
        assert!(INSTALLED_REFRESH_GUIDANCE.contains("vox upgrade"));
    }

    #[test]
    fn refresh_guidance_from_is_persona_aware() {
        // Inside this real workspace checkout: contributor guidance.
        let here = std::env::current_dir().expect("cwd");
        assert_eq!(refresh_guidance_from(&here), CONTRIBUTOR_REFRESH_GUIDANCE);

        // A bare temp dir has no workspace above it: installed-user guidance,
        // with no `cargo` and no repo-relative path.
        let tmp = tempfile::tempdir().expect("tempdir");
        let guidance = refresh_guidance_from(tmp.path());
        assert_eq!(guidance, INSTALLED_REFRESH_GUIDANCE);
        assert!(!guidance.contains("cargo"));
        assert!(!guidance.contains("crates/"));
    }

    #[test]
    fn cargo_build_dirs_recognized() {
        use std::path::Path;
        assert!(is_cargo_build_dir(Path::new("/repo/target/debug")));
        assert!(is_cargo_build_dir(Path::new("/repo/target/debug/deps")));
        assert!(is_cargo_build_dir(Path::new("/repo/target/release")));
        // vox-arch-check: allow abs-path
        assert!(!is_cargo_build_dir(Path::new("/home/user/.cargo/bin")));
        // vox-arch-check: allow abs-path
        assert!(!is_cargo_build_dir(Path::new("/home/user/.vox/bin")));
        // vox-arch-check: allow abs-path
        assert!(!is_cargo_build_dir(Path::new("/usr/local/bin")));
    }

    #[test]
    fn distinct_build_numbers_ignores_nonresponders_and_dedups() {
        assert_eq!(
            distinct_build_numbers(&[Some(601), None, Some(601), Some(1917)]),
            vec![601, 1917]
        );
        assert_eq!(distinct_build_numbers(&[None, None]), Vec::<u64>::new());
        assert_eq!(distinct_build_numbers(&[Some(5)]), vec![5]);
    }
}
