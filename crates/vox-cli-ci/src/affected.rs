use crate::affected_cmd::valid_crate_name;
use crate::test_runtime_report::{CaseStatus, scan_testcases};
use std::collections::{BTreeMap, BTreeSet, VecDeque};

pub const CRATE_GRAPH_SENTINEL: &str = "contracts/ci/crate-graph.v1.json";

pub const SENTINEL_EXACT: &[&str] = &[
    "Cargo.toml",
    "Cargo.lock",
    "rust-toolchain.toml",
    ".config/hakari.toml",
    CRATE_GRAPH_SENTINEL,
];
pub const SENTINEL_PREFIX: &[&str] = &[".cargo/", "crates/workspace-hack/"];

pub const COMPILER_CRATES: &[&str] = &["vox-compiler", "vox-codegen", "vox-integration-tests"];

/// Crates whose tests read `examples/` (kept honest by `examples_consumers_matches_the_tree`).
pub const EXAMPLES_CONSUMERS: &[&str] = &[
    "vox-audit",
    "vox-cli",
    "vox-codegen",
    "vox-compiler",
    "vox-integration-tests",
    "vox-ml-cli",
    "vox-orchestrator-mcp",
    "vox-rn-codegen",
    "vox-workflow-runtime",
];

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

pub fn compute_affected(
    changed_files: &[String],
    graph: &BTreeMap<String, Vec<String>>,
) -> Affected {
    if changed_files.iter().any(|f| is_sentinel(f)) {
        return Affected::Full;
    }
    if contracts_outside_graph_force_full(changed_files) {
        return Affected::Full;
    }
    if ci_workflow_force_full(changed_files) {
        return Affected::Full;
    }
    let mut seeds: BTreeSet<String> = changed_files
        .iter()
        .filter_map(|f| file_to_crate(f))
        .map(String::from)
        .collect();
    if changed_files.iter().any(|f| f.starts_with("examples/")) {
        seeds.extend(EXAMPLES_CONSUMERS.iter().map(|s| s.to_string()));
    }
    if seeds.is_empty() {
        return Affected::None;
    }
    Affected::Crates(reverse_closure(graph, &seeds))
}

/// The narrow rule under evaluation (recorded by the shadow steps, never used to pick tests):
/// changed crates plus their direct dependents, one hop instead of the full closure.
///
/// Only paths that can change every crate's build, or the PR gate itself, make it full.
/// A path that belongs to no crate in the graph adds nothing.
pub fn compute_narrow(changed_files: &[String], graph: &BTreeMap<String, Vec<String>>) -> Affected {
    if changed_files.iter().any(|f| {
        is_sentinel(f) || f == ".github/workflows/ci.yml" || f.starts_with(".github/actions/")
    }) {
        return Affected::Full;
    }
    let dependents = invert(graph);
    let mut set: BTreeSet<String> = BTreeSet::new();
    for krate in changed_files.iter().filter_map(|f| file_to_crate(f)) {
        if graph.contains_key(krate) {
            set.insert(krate.to_string());
            set.extend(dependents.get(krate).into_iter().flatten().cloned());
        }
    }
    if changed_files.iter().any(|f| f.starts_with("examples/")) {
        set.extend(EXAMPLES_CONSUMERS.iter().map(|s| s.to_string()));
    }
    if set.is_empty() {
        Affected::None
    } else {
        Affected::Crates(set)
    }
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
    fn examples_only_seeds_examples_consumers() {
        let got = compute_affected(&["examples/golden/foo.vox".into()], &BTreeMap::new());
        let want: BTreeSet<String> = EXAMPLES_CONSUMERS.iter().map(|s| s.to_string()).collect();
        assert_eq!(got, Affected::Crates(want));
    }

    fn rs_files_mention_examples(dir: &std::path::Path) -> bool {
        let Ok(entries) = std::fs::read_dir(dir) else {
            return false;
        };
        entries.flatten().any(|e| {
            let p = e.path();
            if p.is_dir() {
                rs_files_mention_examples(&p)
            } else {
                // Comment-only mentions don't count (vox-cli-tests and vox-populi name
                // `examples/` in doc comments but read their own local fixtures).
                p.extension().is_some_and(|x| x == "rs")
                    && std::fs::read_to_string(&p)
                        .unwrap_or_default()
                        .lines()
                        .any(|l| {
                            !l.trim_start().starts_with("//")
                                && (l.contains("examples/") || l.contains(".join(\"examples\")"))
                        })
            }
        })
    }

    /// Every crate whose integration tests (`tests/**/*.rs`) read `examples/` must be in
    /// EXAMPLES_CONSUMERS, or an examples-only PR silently skips its tests. In-`src`
    /// `#[cfg(test)]` readers can't be told apart from non-test mentions by a scan, so
    /// they are listed by hand in SRC_TEST_READERS.
    #[test]
    fn examples_consumers_matches_the_tree() {
        const SRC_TEST_READERS: &[&str] = &["vox-ml-cli"]; // eval_local_prompt.rs golden smoke test
        let crates_dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
        let mut expected: BTreeSet<String> =
            SRC_TEST_READERS.iter().map(|s| s.to_string()).collect();
        for krate in std::fs::read_dir(&crates_dir).unwrap().flatten() {
            if rs_files_mention_examples(&krate.path().join("tests")) {
                expected.insert(krate.file_name().to_string_lossy().to_string());
            }
        }
        let listed: BTreeSet<String> = EXAMPLES_CONSUMERS.iter().map(|s| s.to_string()).collect();
        assert_eq!(expected, listed, "update EXAMPLES_CONSUMERS");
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
    fn docs_only_none() {
        assert_eq!(
            compute_affected(&["docs/x.md".into()], &BTreeMap::new()),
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

    #[test]
    fn narrow_examples_take_the_consumers_without_their_dependents() {
        let graph = BTreeMap::from([
            ("vox-compiler".to_string(), vec![]),
            ("x".to_string(), vec!["vox-compiler".to_string()]),
        ]);
        assert_eq!(
            compute_narrow(&["examples/golden/foo.vox".into()], &graph),
            Affected::Crates(set(EXAMPLES_CONSUMERS))
        );
    }

    #[test]
    fn narrow_is_full_only_for_build_wide_and_gate_paths() {
        for full in [
            "Cargo.lock",
            ".github/workflows/ci.yml",
            ".github/actions/setup-rust/action.yml",
        ] {
            assert_eq!(narrow(&[full]), Affected::Full, "{full}");
        }
        for none in [
            "contracts/x.yaml",
            ".github/workflows/nightly.yml",
            "crates/_public.toml",
            "docs/a.md",
        ] {
            assert_eq!(narrow(&[none]), Affected::None, "{none}");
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
