use crate::affected_cmd::valid_crate_name;
use crate::reader_map::row_for;
use crate::test_runtime_report::{CaseStatus, scan_testcases};
use std::collections::{BTreeMap, BTreeSet, VecDeque};

pub const CRATE_GRAPH_SENTINEL: &str = "contracts/ci/crate-graph.v1.json";

/// Paths that can change how every crate is built, linted or tested, or the PR gate itself.
/// This and [`SENTINEL_PREFIX`] are the only list of paths that select the whole workspace.
pub const SENTINEL_EXACT: &[&str] = &[
    "Cargo.toml",
    "Cargo.lock",
    "rust-toolchain.toml",
    "clippy.toml",
    ".github/workflows/ci.yml",
    CRATE_GRAPH_SENTINEL,
];
pub const SENTINEL_PREFIX: &[&str] = &[
    ".cargo/",
    ".config/",
    ".github/actions/",
    "contracts/toolchain/", // CI installs the Rust toolchain that this file names
    "crates/workspace-hack/",
];

pub const COMPILER_CRATES: &[&str] = &["vox-compiler", "vox-codegen", "vox-integration-tests"];

pub fn is_sentinel(path: &str) -> bool {
    SENTINEL_EXACT.contains(&path) || SENTINEL_PREFIX.iter().any(|p| path.starts_with(p))
}

/// Generated reports: written by `vox ci … --write`, read back only by `vox ci ssot-drift`,
/// which the PR `linux` job runs on every PR. A change confined to them needs no test run.
pub const GENERATED_CONTRACT_REPORTS: &str = "contracts/reports/";

/// Non-graph `contracts/**` edits can change SSOT surfaces workspace-wide; force a full PR gate.
/// Generated reports are the exception (see [`GENERATED_CONTRACT_REPORTS`]); every other
/// contracts path still forces a full run, so a new reader of a contract can never be skipped.
pub fn contracts_outside_graph_force_full(changed_files: &[String]) -> bool {
    changed_files.iter().any(|f| {
        f.starts_with("contracts/")
            && f != CRATE_GRAPH_SENTINEL
            && !f.starts_with(GENERATED_CONTRACT_REPORTS)
    })
}

/// CI workflow edits can change gate behavior workspace-wide; force a full PR gate.
pub fn ci_workflow_force_full(changed_files: &[String]) -> bool {
    changed_files
        .iter()
        .any(|f| f.starts_with(".github/workflows/"))
}

pub fn file_to_crate(path: &str) -> Option<&str> {
    let rest = path.strip_prefix("crates/")?;
    let name = rest.split('/').next()?;
    if name.is_empty() { None } else { Some(name) }
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct PathFlags {
    pub affects_golden: bool,
    pub affects_contracts: bool,
    pub affects_scripts: bool,
    pub affects_gui: bool,
    pub affects_web: bool,
    pub affects_plugins: bool,
}

pub fn compute_path_flags(changed_files: &[String]) -> PathFlags {
    let mut flags = PathFlags::default();
    for f in changed_files {
        if f.starts_with("examples/golden/") {
            flags.affects_golden = true;
        }
        if f.starts_with("contracts/") {
            flags.affects_contracts = true;
        }
        if f.starts_with("scripts/") {
            flags.affects_scripts = true;
        }
        if f.starts_with("crates/vox-gui/") || f.starts_with("apps/editor/vox-vscode/") {
            flags.affects_gui = true;
        }
        if f.starts_with("crates/vox-integration-tests/")
            || f.starts_with("crates/vox-compiler/src/codegen_ts/")
            || f.starts_with("crates/vox-codegen-ts/")
            || f.starts_with("examples/golden-ts/")
            || f.starts_with("apps/experimental/visualizer/")
        {
            flags.affects_web = true;
        }
        if f == "examples/mesh-compose.yml" {
            flags.affects_scripts = true;
        }
        if f.starts_with("crates/vox-plugin-") {
            flags.affects_plugins = true;
        }
    }
    flags
}

pub fn invert(graph: &BTreeMap<String, Vec<String>>) -> BTreeMap<String, BTreeSet<String>> {
    let mut rev: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    for (krate, deps) in graph {
        rev.entry(krate.clone()).or_default();
        for dep in deps {
            rev.entry(dep.clone()).or_default().insert(krate.clone());
        }
    }
    rev
}

pub fn reverse_closure(
    graph: &BTreeMap<String, Vec<String>>,
    seeds: &BTreeSet<String>,
) -> BTreeSet<String> {
    let rev = invert(graph);
    let mut out = BTreeSet::new();
    let mut q: VecDeque<String> = seeds.iter().cloned().collect();
    while let Some(c) = q.pop_front() {
        if !out.insert(c.clone()) {
            continue;
        }
        if let Some(deps) = rev.get(&c) {
            for d in deps {
                if !out.contains(d) {
                    q.push_back(d.clone());
                }
            }
        }
    }
    out
}

pub fn set_includes_compiler(set: &BTreeSet<String>) -> bool {
    set.iter().any(|c| COMPILER_CRATES.contains(&c.as_str()))
}

#[derive(Debug, PartialEq, Eq)]
pub enum Affected {
    Full,
    None,
    Crates(BTreeSet<String>),
}

/// The crates that changed, and the crates that read a changed file outside the crates.
struct Touched {
    crates: BTreeSet<String>,
    readers: BTreeSet<String>,
}

/// What the changed paths touch, or `None` for everything. The one rule for a path, in order:
/// a build-wide path is everything; a file of a workspace crate is that crate; a path in the
/// reader map is its readers, which can be none; any other path is unknown, so everything.
///
/// An empty list is everything too: it means that nobody knows what changed.
fn touched(changed_files: &[String], graph: &BTreeMap<String, Vec<String>>) -> Option<Touched> {
    if changed_files.is_empty() {
        return None;
    }
    let mut out = Touched {
        crates: BTreeSet::new(),
        readers: BTreeSet::new(),
    };
    for path in changed_files {
        if is_sentinel(path) {
            return None;
        }
        if let Some(krate) = file_to_crate(path).filter(|k| graph.contains_key(*k)) {
            out.crates.insert(krate.to_string());
        } else {
            let (_, readers, _) = row_for(path)?;
            out.readers.extend(readers.iter().map(|r| r.to_string()));
        }
    }
    Some(out)
}

fn some_or_none(crates: BTreeSet<String>) -> Affected {
    if crates.is_empty() {
        Affected::None
    } else {
        Affected::Crates(crates)
    }
}

/// The rule CI uses: changed crates and readers, plus everything that depends on them.
pub fn compute_affected(
    changed_files: &[String],
    graph: &BTreeMap<String, Vec<String>>,
) -> Affected {
    if contracts_outside_graph_force_full(changed_files) || ci_workflow_force_full(changed_files) {
        return Affected::Full;
    }
    let Some(Touched { crates, readers }) = touched(changed_files, graph) else {
        return Affected::Full;
    };
    let seeds = crates.into_iter().chain(readers).collect();
    some_or_none(reverse_closure(graph, &seeds))
}

/// The narrow rule under evaluation (recorded by the shadow steps, never used to pick tests):
/// changed crates plus their direct dependents, one hop instead of the full closure, and the
/// readers without their dependents.
pub fn compute_narrow(changed_files: &[String], graph: &BTreeMap<String, Vec<String>>) -> Affected {
    let Some(Touched { crates, readers }) = touched(changed_files, graph) else {
        return Affected::Full;
    };
    let dependents = invert(graph);
    let mut set = readers;
    for krate in crates {
        set.extend(dependents.get(&krate).into_iter().flatten().cloned());
        set.insert(krate);
    }
    some_or_none(set)
}

/// What one nextest JUnit file says about failures.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct JunitFailures {
    /// Tests that belong to a crate (setup scripts are not tests).
    pub tests_run: usize,
    /// Crate name to the names of its failed tests.
    pub failed: BTreeMap<String, Vec<String>>,
    /// Something failed that belongs to no crate, such as a nextest setup script.
    pub unattributed_failure: bool,
}

/// Read failures from nextest JUnit. An incomplete file is an error, never "no failures".
pub fn junit_failures(junit_xml: &str) -> anyhow::Result<JunitFailures> {
    let doc = junit_xml.trim_end();
    // `scan_testcases` accepts any text without a `<testcase`, so check the document's frame.
    let complete = doc.contains("<testsuites") && doc.ends_with("</testsuites>");
    anyhow::ensure!(complete, "JUnit file is incomplete");

    let mut out = JunitFailures::default();
    for case in scan_testcases(doc)? {
        let failed = matches!(case.status, CaseStatus::Failure | CaseStatus::Error);
        // nextest: classname is the binary id, `crate` or `crate::binary`.
        let krate = case
            .classname
            .as_deref()
            .and_then(|c| c.split("::").next())
            .filter(|c| valid_crate_name(c));
        match krate {
            Some(krate) => {
                out.tests_run += 1;
                if failed {
                    out.failed
                        .entry(krate.to_string())
                        .or_default()
                        .push(case.name);
                }
            }
            None => out.unattributed_failure |= failed,
        }
    }
    Ok(out)
}

/// Failed crates that a selection would not have run. An empty selection misses all of them.
pub fn shadow_misses(failed: &BTreeSet<String>, selected: &BTreeSet<String>) -> Vec<String> {
    failed.difference(selected).cloned().collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn root_toml_sentinel() {
        assert!(is_sentinel("Cargo.toml"));
    }

    #[test]
    fn crate_toml_not_sentinel() {
        assert!(!is_sentinel("crates/vox-gui/Cargo.toml"));
    }

    #[test]
    fn cargo_config_sentinel() {
        assert!(is_sentinel(".cargo/config.toml"));
    }

    #[test]
    fn lockfile_sentinel() {
        assert!(is_sentinel("Cargo.lock"));
    }

    #[test]
    fn workspace_hack_sentinel() {
        assert!(is_sentinel("crates/workspace-hack/Cargo.toml"));
    }

    #[test]
    fn crate_graph_file_sentinel() {
        assert!(is_sentinel(CRATE_GRAPH_SENTINEL));
    }

    #[test]
    fn normal_file_not_sentinel() {
        assert!(!is_sentinel("crates/vox-gui/src/App.tsx"));
    }

    #[test]
    fn maps_crate_src() {
        assert_eq!(file_to_crate("crates/vox-db/src/lib.rs"), Some("vox-db"));
    }

    #[test]
    fn non_crate_none() {
        assert_eq!(file_to_crate("docs/foo.md"), Option::None);
    }

    #[test]
    fn golden_path_sets_flag() {
        let flags = compute_path_flags(&["examples/golden/foo.vox".into()]);
        assert!(flags.affects_golden);
    }

    #[test]
    fn codegen_ts_crate_sets_affects_web() {
        // crates/vox-codegen-ts/ is the TS emitter's real source (pulled into vox-codegen
        // via #[path]); a change here must set affects_web, or web-vite-build-smoke and
        // visualizer-ingest-smoke silently skip on emitter-only PRs.
        let flags = compute_path_flags(&["crates/vox-codegen-ts/src/emitter.rs".into()]);
        assert!(flags.affects_web);
    }

    #[test]
    fn contracts_outside_graph_force_full_flag() {
        assert!(super::contracts_outside_graph_force_full(&[
            "contracts/db/foo.v1.yaml".into()
        ]));
        assert!(!super::contracts_outside_graph_force_full(&[
            CRATE_GRAPH_SENTINEL.into()
        ]));
    }

    #[test]
    fn generated_reports_alone_do_not_force_a_full_run_but_other_contracts_still_do() {
        assert!(!super::contracts_outside_graph_force_full(&[
            "contracts/reports/gui-surface-coverage.v1.json".into()
        ]));
        assert!(super::contracts_outside_graph_force_full(&[
            "contracts/reports/gui-surface-coverage.v1.json".into(),
            "contracts/ci/crate-edges.allow.v1.json".into()
        ]));
        assert!(super::contracts_outside_graph_force_full(&[
            "contracts/brand-new-dir/x.yaml".into()
        ]));
    }

    #[test]
    fn contracts_outside_graph_in_compute_affected() {
        assert_eq!(
            compute_affected(
                &["contracts/config/env-vars.v1.yaml".into()],
                &BTreeMap::new()
            ),
            Affected::Full
        );
    }

    #[test]
    fn ci_workflow_force_full_flag() {
        assert!(ci_workflow_force_full(&[".github/workflows/ci.yml".into()]));
        assert!(!ci_workflow_force_full(&[
            "docs/ci/runner-contract.md".into()
        ]));
    }

    #[test]
    fn ci_workflow_in_compute_affected() {
        assert_eq!(
            compute_affected(&[".github/workflows/ci.yml".into()], &BTreeMap::new()),
            Affected::Full
        );
    }

    #[test]
    fn set_includes_compiler_membership() {
        let mut set = BTreeSet::from(["vox-db".into()]);
        assert!(!set_includes_compiler(&set));
        set.insert("vox-compiler".into());
        assert!(set_includes_compiler(&set));
    }

    #[test]
    fn unknown_seed_still_in_closure() {
        let g = BTreeMap::from([("vox-new".into(), vec![])]);
        let aff = compute_affected(&["crates/vox-new/src/lib.rs".into()], &g);
        assert_eq!(aff, Affected::Crates(BTreeSet::from(["vox-new".into()])));
    }

    fn g() -> BTreeMap<String, Vec<String>> {
        BTreeMap::from([
            ("a".into(), vec!["b".into()]),
            ("b".into(), vec!["c".into()]),
            ("c".into(), vec![]),
            ("d".into(), vec!["b".into()]),
        ])
    }

    #[test]
    fn leaf_only_itself() {
        assert_eq!(
            reverse_closure(&g(), &BTreeSet::from(["a".to_string()])),
            BTreeSet::from(["a".to_string()])
        );
    }

    #[test]
    fn base_pulls_all() {
        assert_eq!(
            reverse_closure(&g(), &BTreeSet::from(["c".to_string()])),
            BTreeSet::from(["a".into(), "b".into(), "c".into(), "d".into()])
        );
    }

    #[test]
    fn sentinel_forces_full() {
        assert_eq!(
            compute_affected(&["Cargo.lock".into()], &g()),
            Affected::Full
        );
    }

    #[test]
    fn a_path_without_readers_selects_nothing() {
        assert_eq!(
            compute_affected(&["packaging/x".into()], &BTreeMap::new()),
            Affected::None
        );
    }

    fn set(names: &[&str]) -> BTreeSet<String> {
        names.iter().map(|s| s.to_string()).collect()
    }

    fn narrow(paths: &[&str]) -> Affected {
        let paths: Vec<String> = paths.iter().map(|s| s.to_string()).collect();
        compute_narrow(&paths, &g())
    }

    #[test]
    fn narrow_is_one_hop_while_the_closure_is_transitive() {
        // g(): a -> b -> c, d -> b
        assert_eq!(
            narrow(&["crates/c/src/lib.rs"]),
            Affected::Crates(set(&["b", "c"]))
        );
        assert_eq!(
            compute_affected(&["crates/c/src/lib.rs".into()], &g()),
            Affected::Crates(set(&["a", "b", "c", "d"]))
        );
    }

    type Rule = fn(&[String], &BTreeMap<String, Vec<String>>) -> Affected;
    const RULES: [(&str, Rule); 2] = [("wide", compute_affected), ("narrow", compute_narrow)];

    fn real_graph() -> BTreeMap<String, Vec<String>> {
        let json = include_str!("../../../contracts/ci/crate-graph.v1.json");
        serde_json::from_str::<crate::affected_cmd::CrateGraph>(json)
            .unwrap()
            .crates
    }

    fn select(rule: Rule, paths: &[&str]) -> Affected {
        let paths: Vec<String> = paths.iter().map(|s| s.to_string()).collect();
        rule(&paths, &real_graph())
    }

    #[test]
    fn affected_full_for_build_wide_unknown_and_missing_paths() {
        for (name, rule) in RULES {
            assert_eq!(select(rule, &[]), Affected::Full, "{name}: empty list");
            for path in [
                "Cargo.toml",
                "Cargo.lock",
                "rust-toolchain.toml",
                "clippy.toml",
                ".cargo/config.toml",
                ".config/nextest.toml",
                "contracts/ci/crate-graph.v1.json",
                "contracts/toolchain/workspace-toolchain.v1.yaml",
                "crates/workspace-hack/Cargo.toml",
                ".github/workflows/ci.yml",
                ".github/actions/setup-rust/action.yml",
                "brand-new/x",
                "crates/not-a-crate/src/a.rs",
                "patches/aegis-0.9.8x/a",
            ] {
                assert_eq!(select(rule, &[path]), Affected::Full, "{name}: {path}");
                let with_crate = ["crates/vox-db/src/lib.rs", path];
                assert_eq!(select(rule, &with_crate), Affected::Full, "{name}: {path}");
            }
        }
    }

    #[test]
    fn affected_none_only_for_paths_listed_without_readers() {
        for (name, rule) in RULES {
            for path in ["packaging/x", ".planning/ROADMAP.md"] {
                assert_eq!(select(rule, &[path]), Affected::None, "{name}: {path}");
                let krate = "crates/vox-db/src/lib.rs";
                assert_eq!(select(rule, &[krate, path]), select(rule, &[krate]));
            }
        }
    }

    #[test]
    fn affected_selects_the_readers_of_each_family() {
        for (name, rule) in RULES {
            for (path, reader) in [
                ("docs/src/reference/cli.md", "vox-doc-pipeline"),
                ("mens/config/x.yaml", "vox-populi"),
                ("scripts/ssot-regen.vox", "vox-cli"),
                ("apps/editor/x", "vox-config"),
                ("examples/golden/x.vox", "vox-compiler"),
                ("README.md", "vox-doc-pipeline"),
                ("AGENTS.md", "vox-doc-pipeline"),
                ("patches/qlora-rs-1.0.5/src/lib.rs", "vox-populi"),
                ("crates/vox-codegen-ts/src/emitter.rs", "vox-codegen"),
                // Starts like `.github/actions/`, but is another folder.
                (".github/actionsX/a", "vox-cli"),
            ] {
                match select(rule, &[path]) {
                    Affected::Crates(c) => assert!(c.contains(reader), "{name}: {path}: {c:?}"),
                    other => panic!("{name}: {path}: {other:?}"),
                }
            }
        }
    }

    #[test]
    fn affected_wide_adds_the_dependents_of_a_reader_and_narrow_does_not() {
        for path in [
            "docs/src/reference/cli.md",
            "contracts/operations/catalog.v1.yaml",
            ".github/workflows/docs-quality.yml",
        ] {
            let readers = set(row_for(path).unwrap().1);
            let narrow = Affected::Crates(readers.clone());
            assert_eq!(select(compute_narrow, &[path]), narrow, "{path}");
            if path.starts_with("docs/") {
                let closure = reverse_closure(&real_graph(), &readers);
                assert!(closure.len() > readers.len());
                let wide = Affected::Crates(closure);
                assert_eq!(select(compute_affected, &[path]), wide, "{path}");
            } else {
                // Any contract and any workflow still selects everything.
                assert_eq!(select(compute_affected, &[path]), Affected::Full, "{path}");
            }
        }
    }

    #[test]
    fn junit_attributes_failures_to_the_crate_not_the_test_name() {
        let got = junit_failures(include_str!("../tests/fixtures/shadow/one-failure.xml")).unwrap();
        assert_eq!(got.tests_run, 2);
        assert_eq!(got.failed.keys().collect::<Vec<_>>(), vec!["vox-compiler"]);
        assert!(!got.unattributed_failure);
    }

    #[test]
    fn junit_setup_script_failure_is_not_a_crate() {
        let got =
            junit_failures(include_str!("../tests/fixtures/shadow/setup-failure.xml")).unwrap();
        assert!(got.failed.is_empty());
        assert!(got.unattributed_failure);
    }

    #[test]
    fn junit_incomplete_file_is_an_error() {
        let whole = include_str!("../tests/fixtures/shadow/one-failure.xml");
        // Cut after a complete testcase: every testcase still parses, but later ones are gone.
        let cut = whole.find("</testcase>").unwrap() + "</testcase>".len();
        for bad in ["", "not xml", &whole[..cut]] {
            assert!(junit_failures(bad).is_err(), "{bad:?}");
        }
    }

    #[test]
    fn shadow_misses_are_failed_crates_outside_the_selection() {
        let failed = set(&["vox-compiler"]);
        assert_eq!(shadow_misses(&failed, &set(&["vox-db"])), ["vox-compiler"]);
        assert!(shadow_misses(&failed, &set(&["vox-compiler", "vox-db"])).is_empty());
        // An empty selection runs nothing, so it misses everything.
        assert_eq!(shadow_misses(&failed, &set(&[])), ["vox-compiler"]);
    }
}
