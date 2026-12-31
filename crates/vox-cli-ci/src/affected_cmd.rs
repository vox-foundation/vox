use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Serialize, Deserialize, Default)]
pub struct CrateGraph {
    pub schema_version: u32,
    pub crates: BTreeMap<String, Vec<String>>,
}

fn pkg_feature_map(pkg: &serde_json::Value) -> BTreeMap<&str, Vec<&str>> {
    let mut out = BTreeMap::new();
    if let Some(obj) = pkg["features"].as_object() {
        for (fname, items) in obj {
            let vals = items
                .as_array()
                .map(|arr| arr.iter().filter_map(|v| v.as_str()).collect())
                .unwrap_or_default();
            out.insert(fname.as_str(), vals);
        }
    }
    out
}

fn pkg_dep_by_key(pkg: &serde_json::Value) -> BTreeMap<&str, &serde_json::Value> {
    let mut out = BTreeMap::new();
    if let Some(deps) = pkg["dependencies"].as_array() {
        for d in deps {
            let key = d["rename"].as_str().or_else(|| d["name"].as_str());
            if let Some(k) = key {
                out.insert(k, d);
            }
        }
    }
    out
}

fn active_dep_keys_for_pkg<'a>(
    dep_by_key: &BTreeMap<&'a str, &'a serde_json::Value>,
    feats: &BTreeMap<&str, Vec<&'a str>>,
    enabled: &BTreeSet<String>,
) -> BTreeSet<&'a str> {
    let mut active: BTreeSet<&str> = dep_by_key
        .iter()
        .filter(|(_, d)| !d["optional"].as_bool().unwrap_or(false))
        .map(|(&k, _)| k)
        .collect();
    for f in enabled {
        if let Some(items) = feats.get(f.as_str()) {
            for item in items {
                if let Some(dep_name) = item.strip_prefix("dep:") {
                    active.insert(dep_name);
                } else if let Some((dep_part, _)) = item.split_once('/') {
                    if !dep_part.ends_with('?') {
                        active.insert(dep_part);
                    }
                } else if dep_by_key.contains_key(*item) {
                    active.insert(*item);
                }
            }
        }
    }
    active
}

fn graph_from_no_deps(meta: &serde_json::Value) -> CrateGraph {
    let empty_vec = vec![];
    let packages = meta["packages"].as_array().unwrap_or(&empty_vec);
    let pkgs_by_name: BTreeMap<&str, &serde_json::Value> = packages
        .iter()
        .filter_map(|p| p["name"].as_str().map(|n| (n, p)))
        .collect();

    let mut enabled_features: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    for (&name, &p) in &pkgs_by_name {
        let mut set = BTreeSet::new();
        if p["features"]["default"].is_array() {
            set.insert("default".to_string());
        }
        enabled_features.insert(name.to_string(), set);
    }

    loop {
        let mut changed = false;
        for (&name, &p) in &pkgs_by_name {
            let feats = pkg_feature_map(p);
            let snapshot: Vec<String> = enabled_features
                .get(name)
                .map(|s| s.iter().cloned().collect())
                .unwrap_or_default();
            for f in &snapshot {
                if let Some(items) = feats.get(f.as_str()) {
                    for item in items {
                        if !item.contains('/')
                            && !item.starts_with("dep:")
                            && feats.contains_key(*item)
                            && let Some(set) = enabled_features.get_mut(name)
                            && set.insert((*item).to_string())
                        {
                            changed = true;
                        }
                    }
                }
            }

            let dep_by_key = pkg_dep_by_key(p);
            let current_enabled = enabled_features.get(name).cloned().unwrap_or_default();
            let active_keys = active_dep_keys_for_pkg(&dep_by_key, &feats, &current_enabled);

            for key in &active_keys {
                let Some(d) = dep_by_key.get(key).copied() else {
                    continue;
                };
                let Some(target) = d["name"].as_str() else {
                    continue;
                };
                let Some(&target_pkg) = pkgs_by_name.get(target) else {
                    continue;
                };
                if d["uses_default_features"].as_bool().unwrap_or(true)
                    && target_pkg["features"]["default"].is_array()
                    && let Some(tset) = enabled_features.get_mut(target)
                    && tset.insert("default".to_string())
                {
                    changed = true;
                }
                if let Some(df_arr) = d["features"].as_array() {
                    for df in df_arr.iter().filter_map(|v| v.as_str()) {
                        if let Some(tset) = enabled_features.get_mut(target)
                            && tset.insert(df.to_string())
                        {
                            changed = true;
                        }
                    }
                }
            }

            for f in &current_enabled {
                if let Some(items) = feats.get(f.as_str()) {
                    for item in items {
                        let Some((dep_part, feat_part)) = item.split_once('/') else {
                            continue;
                        };
                        let dep_key = dep_part.strip_suffix('?').unwrap_or(dep_part);
                        if !active_keys.contains(dep_key) {
                            continue;
                        }
                        let Some(target) = dep_by_key.get(dep_key).and_then(|d| d["name"].as_str())
                        else {
                            continue;
                        };
                        if pkgs_by_name.contains_key(target)
                            && let Some(tset) = enabled_features.get_mut(target)
                            && tset.insert(feat_part.to_string())
                        {
                            changed = true;
                        }
                    }
                }
            }
        }
        if !changed {
            break;
        }
    }

    let mut crates = BTreeMap::new();
    for (&name, &p) in &pkgs_by_name {
        let feats = pkg_feature_map(p);
        let dep_by_key = pkg_dep_by_key(p);
        let current_enabled = enabled_features.get(name).cloned().unwrap_or_default();
        let active_keys = active_dep_keys_for_pkg(&dep_by_key, &feats, &current_enabled);
        let mut deps: Vec<String> = active_keys
            .into_iter()
            .filter_map(|k| dep_by_key.get(k).and_then(|d| d["name"].as_str()))
            .filter(|dep_name| pkgs_by_name.contains_key(*dep_name))
            .map(String::from)
            .collect();
        deps.sort();
        deps.dedup();
        crates.insert(name.to_string(), deps);
    }

    CrateGraph {
        schema_version: 1,
        crates,
    }
}

pub fn graph_from_metadata(meta: &serde_json::Value) -> CrateGraph {
    let empty_vec = vec![];
    let Some(resolve_nodes) = meta["resolve"]["nodes"].as_array() else {
        return graph_from_no_deps(meta);
    };
    let members: std::collections::BTreeSet<String> = meta["workspace_members"]
        .as_array()
        .unwrap_or(&empty_vec)
        .iter()
        .filter_map(|v| v.as_str().map(String::from))
        .collect();
    let mut id_name = BTreeMap::new();
    for p in meta["packages"].as_array().unwrap_or(&empty_vec) {
        if let (Some(id), Some(name)) = (p["id"].as_str(), p["name"].as_str()) {
            id_name.insert(id.to_string(), name.to_string());
        }
    }
    let mut crates: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for node in resolve_nodes {
        let id = node["id"].as_str().unwrap_or("");
        if !members.contains(id) {
            continue;
        }
        let name = match id_name.get(id) {
            Some(n) => n.clone(),
            None => continue,
        };
        let mut deps: Vec<String> = node["deps"]
            .as_array()
            .unwrap_or(&empty_vec)
            .iter()
            .filter_map(|d| d["pkg"].as_str())
            .filter(|pid| members.contains(*pid))
            .filter_map(|pid| id_name.get(pid).cloned())
            .collect();
        deps.sort();
        deps.dedup();
        crates.insert(name, deps);
    }
    CrateGraph {
        schema_version: 1,
        crates,
    }
}

fn workspace_metadata_no_deps(target_file: &std::path::Path) -> Result<serde_json::Value, String> {
    let manifest_path = target_file
        .parent()
        .and_then(|p| p.parent())
        .and_then(|p| p.parent())
        .map(|p| {
            if p.as_os_str().is_empty() {
                std::path::PathBuf::from("Cargo.toml")
            } else {
                p.join("Cargo.toml")
            }
        })
        .filter(|m| m.is_file());
    let mut cmd = std::process::Command::new("cargo");
    cmd.args(["metadata", "--no-deps", "--format-version", "1"]);
    if let Some(m) = &manifest_path {
        cmd.arg("--manifest-path").arg(m);
    }
    let output = cmd.output().map_err(|e| format!("cargo metadata: {e}"))?;
    if !output.status.success() {
        return Err(format!(
            "cargo metadata failed ({}): {}",
            output.status,
            String::from_utf8_lossy(&output.stderr).trim()
        ));
    }
    serde_json::from_slice(&output.stdout).map_err(|e| e.to_string())
}

pub fn regen_graph(out_path: &std::path::Path) -> Result<(), String> {
    let meta = workspace_metadata_no_deps(out_path)?;
    let graph = graph_from_metadata(&meta);
    let json = serde_json::to_string_pretty(&graph).map_err(|e| e.to_string())? + "\n";
    std::fs::create_dir_all(out_path.parent().unwrap_or(std::path::Path::new("."))).ok();
    std::fs::write(out_path, json).map_err(|e| e.to_string())?;
    Ok(())
}

pub fn check_graph(committed: &std::path::Path) -> Result<(), String> {
    let meta = workspace_metadata_no_deps(committed)?;
    let fresh = serde_json::to_string_pretty(&graph_from_metadata(&meta))
        .map_err(|e| e.to_string())?
        + "\n";
    let on_disk = std::fs::read_to_string(committed).unwrap_or_default();
    if fresh != on_disk {
        return Err(format!(
            "crate-graph drift: run `vox ci affected-crates --regen --out {}`",
            committed.display()
        ));
    }
    Ok(())
}

pub(crate) fn valid_crate_name(name: &str) -> bool {
    !name.is_empty()
        && name
            .chars()
            .all(|ch| ch.is_alphanumeric() || ch == '-' || ch == '_')
}

/// Split crates into at most `n` groups of near-equal weight (longest-processing-time greedy:
/// heaviest first, each into the currently lightest group). Each CI shard then compiles and
/// runs only its own group's test binaries — compiling every test binary in every shard (hash
/// sharding) cost 17-19 min per shard. Empty groups are dropped; ties break by name.
pub fn partition_crates(weights: &[(String, u64)], n: usize) -> Vec<Vec<String>> {
    let n = n.max(1);
    let mut sorted: Vec<&(String, u64)> = weights.iter().collect();
    sorted.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
    let mut groups: Vec<(u64, Vec<String>)> = vec![(0, Vec::new()); n];
    for (name, w) in sorted {
        let lightest = groups
            .iter_mut()
            .min_by_key(|(total, _)| *total)
            .expect("n >= 1 groups");
        lightest.0 += (*w).max(1);
        lightest.1.push(name.clone());
    }
    groups
        .into_iter()
        .filter(|(_, g)| !g.is_empty())
        .map(|(_, mut g)| {
            g.sort();
            g
        })
        .collect()
}

/// Optional committed weights (`contracts/ci/shard-weights.v1.json`).
const DEFAULT_SHARD_WEIGHTS: &str = "contracts/ci/shard-weights.v1.json";

#[derive(Debug, Clone, serde::Deserialize)]
struct ShardWeightsFile {
    #[serde(default)]
    crates: std::collections::BTreeMap<String, u64>,
    #[serde(default = "default_weight_one")]
    #[allow(dead_code)]
    default_weight: u64,
}

fn default_weight_one() -> u64 {
    1
}

fn load_shard_weights(path: &std::path::Path) -> Option<ShardWeightsFile> {
    let raw = std::fs::read_to_string(path).ok()?;
    serde_json::from_str(&raw).ok()
}

/// Weight of a crate for sharding: prefers `contracts/ci/shard-weights.v1.json`,
/// else `.rs` file count (each integration-test file is a separate binary). Missing dir -> 1.
fn crate_weight(name: &str) -> u64 {
    if let Some(file) = load_shard_weights(std::path::Path::new(DEFAULT_SHARD_WEIGHTS))
        && let Some(w) = file.crates.get(name)
    {
        return (*w).max(1);
    }
    fn count(dir: &std::path::Path) -> u64 {
        std::fs::read_dir(dir).map_or(0, |rd| {
            rd.flatten()
                .map(|e| {
                    let p = e.path();
                    if p.is_dir() {
                        count(&p)
                    } else {
                        u64::from(p.extension().is_some_and(|x| x == "rs"))
                    }
                })
                .sum()
        })
    }
    count(&std::path::Path::new("crates").join(name)).max(1)
}

fn write_github_output(path: &str, lines: &str) -> std::io::Result<()> {
    use std::io::Write;
    let mut f = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(path)?;
    write!(f, "{lines}")
}

/// What a PR run selected and what the narrow rule would select. Written by the `build` job,
/// read by each test shard and by `ci-telemetry.yml`. It never decides which tests run.
#[derive(Debug, Serialize, Deserialize)]
struct ShadowPlan {
    schema_version: u32,
    changed_paths: Vec<String>,
    narrow_full: bool,
    narrow_crates: BTreeSet<String>,
    closure_full: bool,
    closure_crates: BTreeSet<String>,
    ran_workspace: bool,
    ran_crates: BTreeSet<String>,
}

/// One test shard compared with the plan. `scored: false` means "unknown", never "no miss".
#[derive(Debug, Default, Serialize)]
struct ShadowPart {
    schema_version: u32,
    scored: bool,
    reason: Option<String>,
    tests_run: usize,
    failed_count: usize,
    failed_crates: BTreeSet<String>,
    failed_tests: Vec<String>,
    /// Failed crates the narrow rule would not have run.
    misses: Vec<String>,
    /// Failed crates that even today's full closure does not contain.
    misses_beyond_closure: Vec<String>,
}

const SHADOW_MAX_TEST_NAMES: usize = 200;

fn read_list(path: &str) -> std::io::Result<Vec<String>> {
    Ok(std::fs::read_to_string(path)?
        .lines()
        .map(|l| l.trim().to_string())
        .filter(|l| !l.is_empty())
        .collect())
}

/// `ran` is the cargo package selection of the workflow: `--workspace …` or `-p a -p b`.
fn shadow_plan(changed: Vec<String>, graph: &CrateGraph, ran: &str) -> ShadowPlan {
    use crate::affected::{Affected, compute_affected, compute_narrow};
    let split = |a: Affected| match a {
        Affected::Full => (true, BTreeSet::new()),
        Affected::None => (false, BTreeSet::new()),
        Affected::Crates(c) => (false, c),
    };
    let (narrow_full, narrow_crates) = split(compute_narrow(&changed, &graph.crates));
    let (closure_full, closure_crates) = split(compute_affected(&changed, &graph.crates));
    let words: Vec<&str> = ran.split_whitespace().collect();
    ShadowPlan {
        schema_version: 1,
        changed_paths: changed,
        narrow_full,
        narrow_crates,
        closure_full,
        closure_crates,
        ran_workspace: words.contains(&"--workspace"),
        ran_crates: words
            .windows(2)
            .filter(|w| w[0] == "-p")
            .map(|w| w[1].to_string())
            .collect(),
    }
}

fn shadow_part(junit: Option<&str>, plan: Option<&ShadowPlan>, job_status: &str) -> ShadowPart {
    let mut part = ShadowPart {
        schema_version: 1,
        ..Default::default()
    };
    let unscored = |mut part: ShadowPart, why: &str| {
        part.reason = Some(why.to_string());
        part
    };
    let Some(junit) = junit else {
        return unscored(part, "no JUnit file");
    };
    let Ok(run) = crate::affected::junit_failures(junit) else {
        return unscored(part, "JUnit file is malformed");
    };
    part.tests_run = run.tests_run;
    part.failed_count = run.failed.values().map(Vec::len).sum();
    part.failed_crates = run.failed.keys().cloned().collect();
    part.failed_tests = run
        .failed
        .iter()
        .flat_map(|(krate, tests)| tests.iter().map(move |t| format!("{krate} {t}")))
        .take(SHADOW_MAX_TEST_NAMES)
        .collect();
    if job_status.is_empty() {
        return unscored(part, "job status is missing");
    }
    if run.unattributed_failure {
        return unscored(part, "a failure outside any crate (setup script)");
    }
    if job_status != "success" && part.failed_crates.is_empty() {
        return unscored(
            part,
            "the job failed without a failed test in the JUnit file",
        );
    }
    let Some(plan) = plan else {
        return unscored(part, "no readable shadow plan");
    };
    part.scored = true;
    if !plan.narrow_full {
        part.misses = crate::affected::shadow_misses(&part.failed_crates, &plan.narrow_crates);
    }
    if !plan.closure_full {
        part.misses_beyond_closure =
            crate::affected::shadow_misses(&part.failed_crates, &plan.closure_crates);
    }
    part
}

fn write_json(path: &str, value: &impl Serialize) -> Result<(), String> {
    let json = serde_json::to_string(value).map_err(|e| e.to_string())?;
    std::fs::write(path, json + "\n").map_err(|e| format!("{path}: {e}"))
}

/// An unreadable input is an error. A default would look like "nothing changed" or "no crates".
fn read_inputs(changed: &str, graph: &str) -> Result<(Vec<String>, CrateGraph), String> {
    let list = read_list(changed).map_err(|e| format!("{changed}: {e}"))?;
    let raw = std::fs::read_to_string(graph).map_err(|e| format!("{graph}: {e}"))?;
    let parsed = serde_json::from_str(&raw).map_err(|e| format!("{graph}: {e}"))?;
    Ok((list, parsed))
}

/// `--shadow-plan-out`: unreadable inputs are errors, so a wrong plan is never written.
fn run_shadow_plan(changed: &str, graph: &str, ran: &str, out: &str) -> Result<(), String> {
    let (changed, graph) = read_inputs(changed, graph)?;
    let plan = shadow_plan(changed, &graph, ran);
    write_json(out, &plan)?;
    println!(
        "shadow plan: {} changed paths, narrow {} crates (full={}), closure {} crates (full={})",
        plan.changed_paths.len(),
        plan.narrow_crates.len(),
        plan.narrow_full,
        plan.closure_crates.len(),
        plan.closure_full
    );
    Ok(())
}

/// `--shadow-junit`: a miss or an unscored shard is a result, so only a failed write is an error.
/// Prints counts only: test names come from the PR and could carry workflow commands.
fn run_shadow_shard(junit: &str, plan: &str, status: &str, out: &str) -> Result<(), String> {
    let junit = std::fs::read_to_string(junit).ok();
    let plan: Option<ShadowPlan> = std::fs::read_to_string(plan)
        .ok()
        .and_then(|raw| serde_json::from_str(&raw).ok());
    let part = shadow_part(junit.as_deref(), plan.as_ref(), status);
    write_json(out, &part)?;
    println!(
        "shadow shard: scored={}, {} tests, {} failed, {} missed by the narrow rule",
        part.scored,
        part.tests_run,
        part.failed_count,
        part.misses.len()
    );
    Ok(())
}

pub fn run_affected_cmd(args: &[String]) -> i32 {
    let get = |k: &str| {
        args.iter()
            .position(|a| a == k)
            .and_then(|i| args.get(i + 1))
            .cloned()
    };

    if args.iter().any(|a| a == "--regen") {
        let out = get("--out").unwrap_or_else(|| "contracts/ci/crate-graph.v1.json".into());
        return match regen_graph(std::path::Path::new(&out)) {
            Ok(_) => {
                eprintln!("wrote {out}");
                0
            }
            Err(e) => {
                eprintln!("{e}");
                1
            }
        };
    }

    if args.iter().any(|a| a == "--check") {
        return match check_graph(std::path::Path::new("contracts/ci/crate-graph.v1.json")) {
            Ok(_) => 0,
            Err(e) => {
                eprintln!("::error::{e}");
                1
            }
        };
    }

    if let Some(junit) = get("--shadow-junit") {
        let Some(out) = get("--out") else {
            eprintln!("--out required with --shadow-junit");
            return 1;
        };
        let plan = get("--shadow-plan").unwrap_or_default();
        let status = get("--shadow-job-status").unwrap_or_default();
        return match run_shadow_shard(&junit, &plan, &status, &out) {
            Ok(()) => 0,
            Err(e) => {
                eprintln!("{e}");
                1
            }
        };
    }

    let changed_path = match get("--changed") {
        Some(p) => p,
        None => {
            eprintln!("--changed required");
            return 1;
        }
    };
    let graph_path = get("--graph").unwrap_or_else(|| "contracts/ci/crate-graph.v1.json".into());

    if let Some(out) = get("--shadow-plan-out") {
        let ran = get("--shadow-ran").unwrap_or_default();
        return match run_shadow_plan(&changed_path, &graph_path, &ran, &out) {
            Ok(()) => 0,
            Err(e) => {
                eprintln!("{e}");
                1
            }
        };
    }

    let (changed, graph) = match read_inputs(&changed_path, &graph_path) {
        Ok(inputs) => inputs,
        Err(e) => {
            eprintln!("::error::{e}");
            return 1;
        }
    };

    let path_flags = crate::affected::compute_path_flags(&changed);
    // Only a pull_request run passes `--narrow`; without it the wide rule applies.
    let aff = if args.iter().any(|a| a == "--narrow") {
        crate::affected::compute_narrow(&changed, &graph.crates)
    } else {
        crate::affected::compute_affected(&changed, &graph.crates)
    };

    let selected = match &aff {
        crate::affected::Affected::Crates(s) => s.clone(),
        _ => BTreeSet::new(),
    };

    for c in &selected {
        if !valid_crate_name(c) {
            eprintln!("::error::invalid crate name in affected set: {c}");
            return 1;
        }
    }

    let full = matches!(aff, crate::affected::Affected::Full);
    let list: String = selected.iter().cloned().collect::<Vec<_>>().join(" ");
    let affects_compiler =
        full || crate::affected::set_includes_compiler(&selected) || path_flags.affects_golden;

    let p_args = if list.is_empty() {
        String::new()
    } else {
        list.split_whitespace()
            .map(|c| format!("-p {c}"))
            .collect::<Vec<_>>()
            .join(" ")
    };
    let out_line = format!(
        "full={full}\n\
         affected_crates={list}\n\
         affected_p_args={p_args}\n\
         affects_compiler={affects_compiler}\n\
         affects_golden={}\n\
         affects_contracts={}\n\
         affects_scripts={}\n\
         affects_gui={}\n\
         affects_web={}\n\
         affects_plugins={}\n",
        path_flags.affects_golden,
        path_flags.affects_contracts,
        path_flags.affects_scripts,
        path_flags.affects_gui,
        path_flags.affects_web,
        path_flags.affects_plugins,
    );

    // `--shards N`: crate-level shards for the PR test jobs (`--exclude <crate>` repeatable).
    let mut out_line = out_line;
    if let Some(n) = get("--shards").and_then(|v| v.parse::<usize>().ok()) {
        let excluded: BTreeSet<String> = args
            .windows(2)
            .filter(|w| w[0] == "--exclude")
            .map(|w| w[1].clone())
            .collect();
        // An empty set that is not `full` means that nothing reads the changed files.
        let pool: Vec<String> = if full {
            graph.crates.keys().cloned().collect()
        } else {
            selected.iter().cloned().collect()
        };
        let weights: Vec<(String, u64)> = pool
            .into_iter()
            .filter(|c| !excluded.contains(c) && valid_crate_name(c))
            .map(|c| {
                let w = crate_weight(&c);
                (c, w)
            })
            .collect();
        let groups = partition_crates(&weights, n);
        let ids: Vec<String> = (1..=groups.len()).map(|i| i.to_string()).collect();
        out_line.push_str(&format!("shard_list=[{}]\n", ids.join(",")));
        for i in 1..=n {
            let args = groups
                .get(i - 1)
                .map(|g| {
                    g.iter()
                        .map(|c| format!("-p {c}"))
                        .collect::<Vec<_>>()
                        .join(" ")
                })
                .unwrap_or_default();
            out_line.push_str(&format!("shard_{i}_p_args={args}\n"));
        }
    }

    if let Some(go) = get("--github-output") {
        if let Err(e) = write_github_output(&go, &out_line) {
            eprintln!("::error::failed to write github output: {e}");
            return 1;
        }
    } else {
        print!("{out_line}");
    }
    0
}

#[cfg(test)]
mod tests {
    use super::{partition_crates, run_affected_cmd};

    #[test]
    fn shard_weights_file_lists_known_heavy_crates() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../..")
            .canonicalize()
            .expect("repo root");
        let raw = std::fs::read_to_string(root.join("contracts/ci/shard-weights.v1.json"))
            .expect("shard-weights contract present");
        let v: serde_json::Value = serde_json::from_str(&raw).unwrap();
        assert_eq!(v["schema_version"], 1);
        assert!(
            v["crates"]["vox-compiler"].as_u64().unwrap()
                > v["crates"]["vox-cli-ci"].as_u64().unwrap()
        );
    }

    #[test]
    fn partition_balances_by_weight_and_drops_empty_groups() {
        let w = |pairs: &[(&str, u64)]| -> Vec<(String, u64)> {
            pairs.iter().map(|(n, w)| (n.to_string(), *w)).collect()
        };
        let groups = partition_crates(
            &w(&[
                ("big", 10),
                ("mid", 6),
                ("small-a", 4),
                ("small-b", 3),
                ("tiny", 1),
            ]),
            3,
        );
        assert_eq!(groups.len(), 3);
        // LPT: big alone; mid + tiny; small-a + small-b.
        assert!(groups.contains(&vec!["big".to_string()]));
        assert!(groups.contains(&vec!["mid".to_string(), "tiny".to_string()]));
        assert!(groups.contains(&vec!["small-a".to_string(), "small-b".to_string()]));
        // Fewer crates than shards: no empty shard.
        assert_eq!(
            partition_crates(&w(&[("only", 5)]), 3),
            vec![vec!["only".to_string()]]
        );
        // Every crate lands in exactly one group.
        let all: Vec<String> =
            partition_crates(&w(&[("a", 2), ("b", 2), ("c", 2), ("d", 2)]), 3).concat();
        assert_eq!(all.len(), 4);
    }

    #[test]
    fn affected_cmd_leaves_out_indirect_dependents_only_with_narrow() {
        let dir = tempfile::tempdir().unwrap();
        let at = |name: &str| dir.path().join(name).to_string_lossy().into_owned();
        let graph = r#"{"schema_version":1,"crates":
            {"leaf":[],"mid":["leaf"],"top":["mid"],"vox-cli":[],"vox-cli-ci":[]}}"#;
        std::fs::write(at("graph.json"), graph).unwrap();
        let lines = |changed: &str, narrow: &[&str]| {
            std::fs::write(at("changed.txt"), changed).unwrap();
            let _ = std::fs::remove_file(at("out.txt"));
            let mut args = vec!["--changed".to_string(), at("changed.txt")];
            args.extend(["--graph".into(), at("graph.json")]);
            args.extend(["--github-output".into(), at("out.txt")]);
            args.extend(["--shards".into(), "1".into()]);
            args.extend(narrow.iter().map(|a| a.to_string()));
            assert_eq!(run_affected_cmd(&args), 0);
            let text = std::fs::read_to_string(at("out.txt")).unwrap();
            let line = |key: &str| {
                let found = text.lines().find_map(|l| l.strip_prefix(key));
                found.unwrap_or_else(|| panic!("no {key}")).to_string()
            };
            [
                line("full="),
                line("affected_p_args="),
                line("shard_1_p_args="),
            ]
        };
        let some = |crates: &str| ["false", crates, crates].map(String::from);
        let leaf = "crates/leaf/src/lib.rs";
        assert_eq!(lines(leaf, &[]), some("-p leaf -p mid -p top"));
        assert_eq!(lines(leaf, &["--narrow"]), some("-p leaf -p mid"));

        // A file with readers: they run under both rules.
        for narrow in [&[][..], &["--narrow"]] {
            let got = lines("contracts/cli/command-registry.yaml", narrow);
            assert!(got[1].contains("-p vox-cli-ci"), "{narrow:?} {got:?}");
            // Nobody knows what these touch, so both rules run everything.
            for unknown in ["Cargo.lock", "no-such-place/a.txt", ""] {
                assert_eq!(lines(unknown, narrow)[0], "true", "{narrow:?} {unknown}");
            }
        }
    }

    /// Runs the command as CI does. `None` leaves that input file out.
    fn select(changed: Option<&str>, graph: Option<&str>) -> (i32, Vec<String>) {
        let dir = tempfile::tempdir().expect("tempdir");
        let at = |name: &str| dir.path().join(name).to_string_lossy().into_owned();
        for (name, text) in [("changed.txt", changed), ("graph.json", graph)] {
            if let Some(text) = text {
                std::fs::write(at(name), text).unwrap();
            }
        }
        let code = run_affected_cmd(
            &[
                "--changed",
                &at("changed.txt"),
                "--graph",
                &at("graph.json"),
                "--github-output",
                &at("out"),
                "--shards",
                "5",
                "--exclude",
                "vox-gui",
            ]
            .map(String::from),
        );
        let out = std::fs::read_to_string(at("out")).unwrap_or_default();
        (code, out.lines().map(String::from).collect())
    }

    const GRAPH: &str = include_str!("../../../contracts/ci/crate-graph.v1.json");

    #[test]
    fn affected_cmd_fails_on_an_unreadable_input() {
        let list = Some("crates/vox-db/src/lib.rs");
        assert_eq!(select(list, Some(GRAPH)).0, 0);
        for (what, changed, graph) in [
            ("no list", None, Some(GRAPH)),
            ("no graph", list, None),
            ("malformed graph", list, Some("not json")),
        ] {
            assert_eq!(select(changed, graph), (1, vec![]), "{what}");
        }
        // The message names the file.
        let readable = concat!(env!("CARGO_MANIFEST_DIR"), "/Cargo.toml");
        for (changed, graph, named) in [
            ("/no/such/list", readable, "/no/such/list"),
            (readable, "/no/such/graph", "/no/such/graph"),
            (readable, readable, readable),
        ] {
            let err = super::read_inputs(changed, graph).err().unwrap();
            assert!(err.contains(named), "{err}");
        }
    }

    #[test]
    fn affected_cmd_selects_nothing_for_a_path_without_readers() {
        let (code, out) = select(Some("packaging/x\n"), Some(GRAPH));
        assert_eq!(code, 0);
        for line in [
            "full=false",
            "affected_p_args=",
            "shard_list=[]",
            "shard_1_p_args=",
        ] {
            assert!(out.iter().any(|l| l == line), "{line}: {out:?}");
        }
    }

    #[test]
    fn affected_cmd_puts_every_crate_into_a_shard_when_nothing_is_known() {
        let graph: super::CrateGraph = serde_json::from_str(GRAPH).unwrap();
        for list in ["", "brand-new/x\n"] {
            let (code, out) = select(Some(list), Some(GRAPH));
            assert_eq!(code, 0);
            assert!(out.iter().any(|l| l == "full=true"), "{list:?}: {out:?}");
            let crates: usize = out
                .iter()
                .filter(|l| l.starts_with("shard_") && l.contains("_p_args="))
                .map(|l| l.matches("-p ").count())
                .sum();
            assert_eq!(crates, graph.crates.len() - 1, "all but vox-gui");
        }
    }

    #[test]
    fn affected_cmd_puts_readers_into_p_args() {
        for (changed, reader) in [
            ("examples/golden/foo.vox", "vox-compiler"),
            ("docs/src/reference/cli.md", "vox-doc-pipeline"),
            ("crates/_public.toml", "voxup"),
        ] {
            let (code, out) = select(Some(changed), Some(GRAPH));
            assert_eq!(code, 0, "{changed}");
            let args = out
                .iter()
                .find_map(|l| l.strip_prefix("affected_p_args="))
                .unwrap();
            assert!(args.split(' ').any(|w| w == reader), "{changed}: {args}");
        }
    }

    const ONE_FAILURE: &str = include_str!("../tests/fixtures/shadow/one-failure.xml");
    const SETUP_FAILURE: &str = include_str!("../tests/fixtures/shadow/setup-failure.xml");

    /// Runs plan mode (one changed crate) and then shard mode, through files as CI does.
    /// `None` for `junit` or `changed` leaves that file out.
    fn shadow_shard(changed: Option<&str>, junit: Option<&str>, status: &str) -> serde_json::Value {
        let dir = tempfile::tempdir().expect("tempdir");
        let at = |name: &str| dir.path().join(name).to_string_lossy().into_owned();
        std::fs::write(
            at("graph.json"),
            r#"{"schema_version":1,"crates":{"vox-db":[],"vox-compiler":[],"far":["vox-db"],"farther":["far"]}}"#,
        )
        .unwrap();
        if let Some(changed) = changed {
            std::fs::write(at("changed.txt"), changed).unwrap();
            let code = run_affected_cmd(&[
                "--changed".into(),
                at("changed.txt"),
                "--graph".into(),
                at("graph.json"),
                "--shadow-ran".into(),
                "-p vox-db -p far".into(),
                "--shadow-plan-out".into(),
                at("plan.json"),
            ]);
            assert_eq!(code, 0);
        }
        if let Some(junit) = junit {
            std::fs::write(at("junit.xml"), junit).unwrap();
        }
        let code = run_affected_cmd(&[
            "--shadow-junit".into(),
            at("junit.xml"),
            "--shadow-plan".into(),
            at("plan.json"),
            "--shadow-job-status".into(),
            status.into(),
            "--out".into(),
            at("part.json"),
        ]);
        assert_eq!(
            code, 0,
            "a miss or an unscored shard is a result, not an error"
        );
        serde_json::from_str(&std::fs::read_to_string(at("part.json")).unwrap()).unwrap()
    }

    #[test]
    fn shadow_failure_outside_the_narrow_set_is_a_miss() {
        let part = shadow_shard(
            Some("crates/vox-db/src/lib.rs"),
            Some(ONE_FAILURE),
            "failure",
        );
        assert_eq!(part["scored"], true);
        assert_eq!(part["tests_run"], 2);
        assert_eq!(part["failed_count"], 1);
        assert_eq!(part["failed_crates"], serde_json::json!(["vox-compiler"]));
        assert_eq!(part["misses"], serde_json::json!(["vox-compiler"]));
        assert_eq!(
            part["misses_beyond_closure"],
            serde_json::json!(["vox-compiler"])
        );
    }

    #[test]
    fn shadow_failure_inside_the_narrow_set_is_not_a_miss() {
        let part = shadow_shard(
            Some("crates/vox-compiler/src/lib.rs"),
            Some(ONE_FAILURE),
            "failure",
        );
        assert_eq!(part["scored"], true);
        assert_eq!(part["misses"], serde_json::json!([]));
    }

    #[test]
    fn shadow_empty_narrow_set_misses_every_failure() {
        let part = shadow_shard(Some("packaging/x"), Some(ONE_FAILURE), "failure");
        assert_eq!(part["misses"], serde_json::json!(["vox-compiler"]));
    }

    #[test]
    fn shadow_full_narrow_set_misses_nothing() {
        let part = shadow_shard(Some("Cargo.lock"), Some(ONE_FAILURE), "failure");
        assert_eq!(part["scored"], true);
        assert_eq!(part["misses"], serde_json::json!([]));
        assert_eq!(part["misses_beyond_closure"], serde_json::json!([]));
    }

    #[test]
    fn shadow_unknown_results_are_unscored_never_clean() {
        let db = Some("crates/vox-db/src/lib.rs");
        let passing = ONE_FAILURE
            .replace("<failure", "<system-out")
            .replace("</failure>", "</system-out>");
        for (what, part) in [
            ("no junit", shadow_shard(db, None, "failure")),
            (
                "malformed",
                shadow_shard(db, Some("<testsuites><testcase"), "failure"),
            ),
            ("no plan", shadow_shard(None, Some(ONE_FAILURE), "failure")),
            ("no job status", shadow_shard(db, Some(ONE_FAILURE), "")),
            (
                "setup script",
                shadow_shard(db, Some(SETUP_FAILURE), "failure"),
            ),
            (
                "failed without a failed test",
                shadow_shard(db, Some(&passing), "failure"),
            ),
        ] {
            assert_eq!(part["scored"], false, "{what}");
            assert!(part["reason"].is_string(), "{what}");
            assert_eq!(part["misses"], serde_json::json!([]), "{what}");
        }
        let green = shadow_shard(db, Some(&passing), "success");
        assert_eq!(green["scored"], true);
        assert_eq!(green["misses"], serde_json::json!([]));
    }

    #[test]
    fn shadow_plan_keeps_unowned_paths_and_what_ran() {
        let graph: super::CrateGraph = serde_json::from_str(
            r#"{"schema_version":1,"crates":{"vox-db":[],"far":["vox-db"],"farther":["far"]}}"#,
        )
        .unwrap();
        let changed = vec![
            "crates/vox-db/src/lib.rs".to_string(),
            "packaging/x".to_string(),
        ];
        let set = |names: &[&str]| {
            names
                .iter()
                .map(|s| s.to_string())
                .collect::<super::BTreeSet<_>>()
        };

        let plan = super::shadow_plan(changed.clone(), &graph, "-p vox-db -p far");
        assert_eq!(plan.changed_paths, changed);
        assert_eq!(plan.narrow_crates, set(&["far", "vox-db"]));
        assert_eq!(plan.closure_crates, set(&["far", "farther", "vox-db"]));
        assert!(!plan.ran_workspace);
        assert_eq!(plan.ran_crates, set(&["far", "vox-db"]));

        let whole = super::shadow_plan(changed.clone(), &graph, "--workspace --exclude vox-gui");
        assert!(whole.ran_workspace && whole.ran_crates.is_empty());
        let nothing = super::shadow_plan(changed, &graph, "");
        assert!(!nothing.ran_workspace && nothing.ran_crates.is_empty());
    }

    #[test]
    fn shadow_plan_with_an_unreadable_input_fails_and_writes_nothing() {
        let dir = tempfile::tempdir().expect("tempdir");
        let at = |name: &str| dir.path().join(name).to_string_lossy().into_owned();
        let run = || {
            run_affected_cmd(&[
                "--changed".into(),
                at("changed.txt"),
                "--graph".into(),
                at("graph.json"),
                "--shadow-plan-out".into(),
                at("plan.json"),
            ])
        };
        std::fs::write(at("graph.json"), r#"{"schema_version":1,"crates":{}}"#).unwrap();
        assert_ne!(run(), 0, "missing --changed file");
        std::fs::write(at("changed.txt"), "docs/a.md\n").unwrap();
        std::fs::write(at("graph.json"), "not json").unwrap();
        assert_ne!(run(), 0, "malformed graph");
        assert!(!dir.path().join("plan.json").exists());
    }

    #[test]
    fn check_graph_matches_committed_contract_offline() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../..")
            .canonicalize()
            .expect("repo root");
        super::check_graph(&root.join("contracts/ci/crate-graph.v1.json"))
            .expect("no-deps graph matches committed crate-graph.v1.json");
    }
}
