//! Gate evaluation against run artifacts.

use anyhow::Result;
use std::path::{Path, PathBuf};

use super::io::{read_jsonl_nonempty_lines, read_utf8_path_capped};
use super::leakage::{PreparedBenchIndex, collect_corpus_jsonl_files, load_suite_items};
use super::policy::load_policy;

/// Gate check result.
#[derive(Debug)]
pub struct GateResult {
    pub name: String,
    pub passed: bool,
    pub message: String,
    pub block: bool,
}

/// All 8 held-out benchmark suites audited by the `eval-gate` leakage firewall
/// (`GUARD-01` + `SPOKE-04`: `heldout_bench`, `heldout_bench_v2`, `heldout_bench_v2_canary`,
/// `vox_think`, `gsm8k_think`, `math500_think`, `rust_bench`, `agent_episodes`).
pub(crate) const HELDOUT_SUITE_RELS: &[(&str, &str)] = &[
    ("heldout_bench", "mens/data/heldout_bench/manifest.json"),
    (
        "heldout_bench_v2",
        "mens/data/heldout_bench_v2/manifest.json",
    ),
    (
        "heldout_bench_v2_canary",
        "mens/data/heldout_bench_v2_canary/manifest.json",
    ),
    ("vox_think", "mens/data/vox_think/reasoning.jsonl"),
    ("gsm8k_think", "mens/data/gsm8k_think/reasoning.jsonl"),
    ("math500_think", "mens/data/math500_think/reasoning.jsonl"),
    ("rust_bench", "mens/data/rust_bench/items.v1.jsonl"),
    (
        "agent_episodes",
        "mens/data/agent_episodes/episodes.v1.jsonl",
    ),
];

fn find_upward_from(start: &Path, rel: &str) -> Option<PathBuf> {
    let mut dir = if start.is_file() {
        start.parent()?.to_path_buf()
    } else {
        start.to_path_buf()
    };
    loop {
        let candidate = dir.join(rel);
        if candidate.exists() {
            return Some(candidate);
        }
        if !dir.pop() {
            return None;
        }
    }
}

/// Walk upward from the current working directory looking for `rel`. Used to
/// locate the repo-relative `mens/data/heldout_bench/manifest.json` (and
/// sibling corpus directories) regardless of which directory within the
/// workspace `check_run` happens to be invoked from.
fn find_upward(rel: &str) -> Option<PathBuf> {
    let cwd = std::env::current_dir().ok()?;
    find_upward_from(&cwd, rel)
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
struct FileFingerprint {
    path: PathBuf,
    len: u64,
    modified: Option<std::time::SystemTime>,
    small_hash: Option<[u8; 32]>,
}

fn fingerprint_file(path: &Path) -> FileFingerprint {
    let canonical = std::fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
    let meta = std::fs::metadata(&canonical).ok();
    let len = meta.as_ref().map_or(0, |m| m.len());
    let modified = meta.and_then(|m| m.modified().ok());
    let small_hash = if len > 0 && len <= 1_048_576 {
        std::fs::read(&canonical)
            .ok()
            .map(|bytes| vox_crypto::secure_hash(&bytes))
    } else {
        None
    };
    FileFingerprint {
        path: canonical,
        len,
        modified,
        small_hash,
    }
}

type SuiteIndexCacheMap =
    std::collections::HashMap<Vec<FileFingerprint>, std::sync::Arc<PreparedBenchIndex>>;
type FileScanOutcome = std::result::Result<std::result::Result<bool, Vec<(String, f64)>>, String>;
type FileLeakCacheMap =
    std::collections::HashMap<(Vec<FileFingerprint>, FileFingerprint), FileScanOutcome>;

static SUITE_INDEX_CACHE: std::sync::OnceLock<std::sync::Mutex<SuiteIndexCacheMap>> =
    std::sync::OnceLock::new();
static FILE_LEAK_CACHE: std::sync::OnceLock<std::sync::Mutex<FileLeakCacheMap>> =
    std::sync::OnceLock::new();

fn extract_manifest_corpus_candidates(doc: &serde_json::Value, out: &mut Vec<String>) {
    for key in [
        "train_file",
        "data_dir",
        "corpus_path",
        "dataset_path",
        "train_data",
    ] {
        if let Some(s) = doc.get(key).and_then(|v| v.as_str())
            && !s.trim().is_empty()
        {
            out.push(s.trim().to_string());
        }
    }
    if let Some(argv) = doc.get("launch_argv").and_then(|v| v.as_array()) {
        let strs: Vec<&str> = argv.iter().filter_map(|x| x.as_str()).collect();
        let mut i = 0;
        while i < strs.len() {
            let arg = strs[i];
            if matches!(arg, "--data-dir" | "--train-file" | "--input") {
                if let Some(&val) = strs.get(i + 1)
                    && !val.trim().is_empty()
                {
                    out.push(val.trim().to_string());
                }
                i += 2;
                continue;
            }
            for prefix in ["--data-dir=", "--train-file=", "--input="] {
                if let Some(val) = arg.strip_prefix(prefix)
                    && !val.trim().is_empty()
                {
                    out.push(val.trim().to_string());
                }
            }
            i += 1;
        }
    }
}

fn resolve_candidate_path(raw: &str, run_dir: &Path, repo_root: Option<&Path>) -> Option<PathBuf> {
    let p = Path::new(raw);
    if p.exists() {
        return Some(p.to_path_buf());
    }
    if p.is_relative() {
        let from_run = run_dir.join(p);
        if from_run.exists() {
            return Some(from_run);
        }
        if let Some(root) = repo_root {
            let from_root = root.join(p);
            if from_root.exists() {
                return Some(from_root);
            }
        }
    }
    None
}

/// Workspace corpus directories scanned for every run, whatever it trained on.
const DEFAULT_CORPUS_DIRS: [&str; 2] = ["mens/data", "target/dogfood"];

/// How many existing training files or directories the run's own manifests name. Zero means
/// the data the run trained on cannot be found, whatever else the workspace holds.
pub(crate) fn run_declared_training_targets(run_dir: &Path, repo_root: &Path) -> usize {
    let (dirs, files) = resolve_run_corpus_targets(Some(run_dir), Some(repo_root));
    files.len() + dirs.len() - DEFAULT_CORPUS_DIRS.len()
}

/// Resolve corpus directories and explicit training JSONL files recorded in
/// `<run_dir>/training_manifest.json`, `<run_dir>/manifest.json`, and
/// `<run_dir>/train-record.json` (in addition to default workspace corpus dirs).
pub(crate) fn resolve_run_corpus_targets(
    run_dir: Option<&Path>,
    repo_root: Option<&Path>,
) -> (Vec<PathBuf>, Vec<PathBuf>) {
    let mut dirs: Vec<PathBuf> = match repo_root {
        Some(root) => DEFAULT_CORPUS_DIRS.iter().map(|d| root.join(d)).collect(),
        None => Vec::new(),
    };
    let mut files: Vec<PathBuf> = Vec::new();

    if let Some(rd) = run_dir {
        let mut raw_candidates = Vec::new();
        for record_name in [
            "training_manifest.json",
            "manifest.json",
            "train-record.json",
        ] {
            let path = rd.join(record_name);
            if path.is_file()
                && let Ok(content) = read_utf8_path_capped(&path)
                && let Ok(doc) = serde_json::from_str::<serde_json::Value>(&content)
            {
                extract_manifest_corpus_candidates(&doc, &mut raw_candidates);
            }
        }
        for raw in raw_candidates {
            if let Some(resolved) = resolve_candidate_path(&raw, rd, repo_root) {
                if resolved.is_file() {
                    files.push(resolved);
                } else if resolved.is_dir() {
                    dirs.push(resolved);
                }
            }
        }
    }

    (dirs, files)
}

#[cfg(test)]
pub(crate) fn check_leakage_precondition(results: &mut Vec<GateResult>) {
    check_leakage_precondition_for_run(None, results);
}

pub(crate) fn check_leakage_precondition_for_run(
    run_dir: Option<&Path>,
    results: &mut Vec<GateResult>,
) {
    const BENCH_REL: &str = "mens/data/heldout_bench/manifest.json";
    let bench_anchor =
        find_upward(BENCH_REL).or_else(|| run_dir.and_then(|rd| find_upward_from(rd, BENCH_REL)));
    check_leakage_precondition_with_anchor(run_dir, bench_anchor, results);
}

pub(crate) fn check_leakage_precondition_with_anchor(
    run_dir: Option<&Path>,
    bench_anchor: Option<PathBuf>,
    results: &mut Vec<GateResult>,
) {
    const BENCH_REL: &str = "mens/data/heldout_bench/manifest.json";
    let Some(bench_path) = bench_anchor else {
        results.push(GateResult {
            name: "leakage".to_string(),
            passed: true,
            message: format!(
                "{BENCH_REL} not found relative to cwd — leakage precondition not applicable"
            ),
            block: false,
        });
        return;
    };
    let is_canonical_bench = bench_path.ends_with(Path::new(BENCH_REL));
    let repo_root = if is_canonical_bench {
        // bench_path = <repo_root>/mens/data/heldout_bench/manifest.json
        bench_path
            .parent() // heldout_bench
            .and_then(Path::parent) // mens/data
            .and_then(Path::parent) // mens
            .and_then(Path::parent) // repo_root
    } else {
        None
    };

    let suites: Vec<(&str, PathBuf)> = match repo_root {
        Some(root) => {
            let mut canonical = Vec::with_capacity(HELDOUT_SUITE_RELS.len());
            let mut missing = Vec::new();
            for &(name, rel) in HELDOUT_SUITE_RELS {
                let p = root.join(rel);
                if p.is_file() {
                    canonical.push((name, p));
                } else {
                    missing.push(format!("{name} ({})", p.display()));
                }
            }
            if !missing.is_empty() {
                results.push(GateResult {
                    name: "leakage".to_string(),
                    passed: false,
                    message: format!(
                        "missing required canonical held-out benchmark suite(s): {}",
                        missing.join(", ")
                    ),
                    block: true,
                });
                return;
            }
            canonical
        }
        None => vec![("heldout_bench", bench_path.clone())],
    };

    let suite_fps: Vec<FileFingerprint> = suites
        .iter()
        .map(|(_, path)| fingerprint_file(path))
        .collect();

    let index_res: std::result::Result<std::sync::Arc<PreparedBenchIndex>, String> = {
        let cache = SUITE_INDEX_CACHE
            .get_or_init(|| std::sync::Mutex::new(std::collections::HashMap::new()));
        let mut guard = cache.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(existing) = guard.get(&suite_fps) {
            Ok(std::sync::Arc::clone(existing))
        } else {
            // Fail-closed 8-suite decontamination check via HeldoutFirewall::load_all_spoke_suites
            // whenever running against a canonical repo layout.
            let mut load_err = if let Some(root) = repo_root {
                match vox_corpus::corpus::v7::decontaminate::HeldoutFirewall::load_all_spoke_suites(
                    root,
                ) {
                    Ok(_) => None,
                    Err(e) => Some(format!(
                        "8-suite decontamination firewall failed closed: {e}"
                    )),
                }
            } else {
                None
            };
            let mut all_items = Vec::new();
            if load_err.is_none() {
                for (suite_name, suite_path) in &suites {
                    match load_suite_items(Some(suite_name), suite_path) {
                        Ok(items) if is_canonical_bench && items.is_empty() => {
                            load_err = Some(format!(
                                "{}: held-out suite `{suite_name}` loaded 0 items",
                                suite_path.display()
                            ));
                            break;
                        }
                        Ok(items) => all_items.extend(items),
                        Err(e) => {
                            load_err = Some(format!("{}: {e}", suite_path.display()));
                            break;
                        }
                    }
                }
            }
            match load_err {
                Some(err) => Err(err),
                None => {
                    let built = std::sync::Arc::new(PreparedBenchIndex::from_items(all_items));
                    guard.insert(suite_fps.clone(), std::sync::Arc::clone(&built));
                    Ok(built)
                }
            }
        }
    };

    let index = match index_res {
        Ok(idx) => idx,
        Err(e) => {
            results.push(GateResult {
                name: "leakage".to_string(),
                passed: false,
                message: format!("failed to load held-out benchmark suites: {e}"),
                block: true,
            });
            return;
        }
    };

    let (corpus_dirs, corpus_files) = resolve_run_corpus_targets(run_dir, repo_root);
    let dir_refs: Vec<&Path> = corpus_dirs.iter().map(PathBuf::as_path).collect();
    let file_refs: Vec<&Path> = corpus_files.iter().map(PathBuf::as_path).collect();
    let jsonl_files = match collect_corpus_jsonl_files(&dir_refs, &file_refs) {
        Ok(f) => f,
        Err(e) => {
            results.push(GateResult {
                name: "leakage".to_string(),
                passed: false,
                message: format!("failed to enumerate corpus JSONL files: {e}"),
                block: true,
            });
            return;
        }
    };

    let file_cache =
        FILE_LEAK_CACHE.get_or_init(|| std::sync::Mutex::new(std::collections::HashMap::new()));
    let mut leak_best: std::collections::BTreeMap<String, f64> = std::collections::BTreeMap::new();
    let mut scan_error: Option<String> = None;

    for path in &jsonl_files {
        let fp = fingerprint_file(path);
        let cache_key = (suite_fps.clone(), fp);
        let outcome = {
            let guard = file_cache.lock().unwrap_or_else(|e| e.into_inner());
            guard.get(&cache_key).cloned()
        };
        let outcome = match outcome {
            Some(cached) => cached,
            None => {
                let computed = index
                    .scan_jsonl_file(path)
                    .map_err(|e| format!("{}: {e}", path.display()));
                let mut guard = file_cache.lock().unwrap_or_else(|e| e.into_inner());
                guard.insert(cache_key, computed.clone());
                computed
            }
        };

        match outcome {
            Ok(Ok(_saw)) => {}
            Ok(Err(leaks)) => {
                for (id, score) in leaks {
                    let entry = leak_best.entry(id).or_insert(0.0);
                    if score > *entry {
                        *entry = score;
                    }
                }
            }
            Err(e) => {
                scan_error = Some(e);
                break;
            }
        }
    }

    if let Some(err) = scan_error {
        results.push(GateResult {
            name: "leakage".to_string(),
            passed: false,
            message: err,
            block: true,
        });
    } else if !leak_best.is_empty() {
        let details: Vec<String> = leak_best
            .iter()
            .map(|(id, sim)| format!("{id} (overlap={sim:.2})"))
            .collect();
        results.push(GateResult {
            name: "leakage".to_string(),
            passed: false,
            message: format!(
                "bench-answer / corpus-completion leakage detected ({} task(s)): {}",
                leak_best.len(),
                details.join(", ")
            ),
            block: true,
        });
    } else {
        results.push(GateResult {
            name: "leakage".to_string(),
            passed: true,
            message: format!(
                "no bench-answer / corpus-completion n-gram overlap detected ({} suite(s), {} file(s))",
                suites.len(),
                jsonl_files.len()
            ),
            block: true,
        });
    }
}

/// Run gate checks against a run directory.
pub fn check_run(run_dir: &Path, policy_path: &Path) -> Result<Vec<GateResult>> {
    let policy = load_policy(policy_path)?;
    let mut results = Vec::new();

    // Hard precondition (Task D3 + Phase 565 GUARD-01): must run before any
    // other gate result is trusted. Always evaluated, never policy-gated.
    check_leakage_precondition_for_run(Some(run_dir), &mut results);

    // Trainer writes `training_manifest.json`; `manifest.json` is legacy/hand-written.
    // Prefer the canonical trainer output; fall back to the legacy name for older runs.
    let manifest_path = {
        let canonical = run_dir.join("training_manifest.json");
        let legacy = run_dir.join("manifest.json");
        if canonical.exists() {
            canonical
        } else {
            legacy
        }
    };
    let _manifest: Option<serde_json::Value> = if manifest_path.exists() {
        let content = read_utf8_path_capped(&manifest_path)?;
        serde_json::from_str(&content).ok()
    } else {
        None
    };

    // Trainer writes `telemetry.jsonl`; `metrics.jsonl` is the legacy alias.
    // Mirror the fallback used in `vox mens status` (status.rs).
    let metrics_path = {
        let legacy = run_dir.join("metrics.jsonl");
        let canonical = run_dir.join("telemetry.jsonl");
        if legacy.exists() { legacy } else { canonical }
    };
    let metrics_lines: Vec<String> = if metrics_path.exists() {
        read_jsonl_nonempty_lines(&metrics_path)?
    } else {
        Vec::new()
    };

    if policy.supervised_ratio.block || policy.supervised_ratio.min_pct > 0.0 {
        let sup_values: Vec<f64> = metrics_lines
            .iter()
            .filter_map(|l| {
                serde_json::from_str::<serde_json::Value>(l)
                    .ok()
                    .and_then(|v| {
                        let from_payload = v.get("payload").and_then(|p| {
                            p.get("supervised_ratio_pct")
                                .and_then(|x| x.as_f64())
                                .or_else(|| {
                                    let valid = p.get("valid_tokens").and_then(|x| x.as_u64())?;
                                    let theoretical =
                                        p.get("theoretical_tokens").and_then(|x| x.as_u64())?;
                                    if theoretical == 0 {
                                        Some(0.0)
                                    } else {
                                        Some((valid as f64 / theoretical as f64) * 100.0)
                                    }
                                })
                        });
                        from_payload
                            .or_else(|| v.get("supervised_ratio_pct").and_then(|x| x.as_f64()))
                            .or_else(|| {
                                let valid = v.get("valid_tokens").and_then(|x| x.as_u64())?;
                                let theoretical =
                                    v.get("theoretical_tokens").and_then(|x| x.as_u64())?;
                                if theoretical == 0 {
                                    Some(0.0)
                                } else {
                                    Some((valid as f64 / theoretical as f64) * 100.0)
                                }
                            })
                    })
            })
            .collect();
        if !sup_values.is_empty() {
            let sup_pct = sup_values.iter().sum::<f64>() / sup_values.len() as f64;
            let passed = sup_pct >= policy.supervised_ratio.min_pct;
            results.push(GateResult {
                name: "supervised_ratio".to_string(),
                passed,
                message: format!(
                    "supervised_ratio {:.1}% {} {:.1}%",
                    sup_pct,
                    if passed { ">=" } else { "<" },
                    policy.supervised_ratio.min_pct
                ),
                block: policy.supervised_ratio.block,
            });
        } else {
            results.push(GateResult {
                name: "supervised_ratio".to_string(),
                passed: !policy.supervised_ratio.block,
                message: "supervised_ratio missing from telemetry".to_string(),
                block: policy.supervised_ratio.block,
            });
        }
    }

    // --- anti_stub gate --------------------------------------------------------

    // anti_stub metrics (anti_stub_task_success, placeholder_event_rate,
    // trivial_placeholder_event_rate, construct_richness_mean) are written by
    // `vox mens eval-local` into eval_local_report.json — NOT by the corpus
    // evaluator (eval_results.json) or the QLoRA trainer.  Read from the
    // canonical eval-local output file so the gate can actually be satisfied.
    // Mirrors the pass_at_k pattern: missing file → failing GateResult whose
    // block flag is taken from the policy (block: true in full policy, false in
    // the post-train bootstrap policy).
    {
        let anti_stub_cfg = &policy.anti_stub;
        let anti_stub_active = anti_stub_cfg.block
            || anti_stub_cfg.min_pass_rate > 0.0
            || anti_stub_cfg.max_placeholder_event_rate > 0.0
            || anti_stub_cfg.max_trivial_placeholder_event_rate > 0.0
            || anti_stub_cfg.min_construct_richness_mean > 0.0;
        if anti_stub_active {
            let eval_local_report_path = run_dir.join("eval_local_report.json");
            if !eval_local_report_path.exists() {
                results.push(GateResult {
                    name: "anti_stub".to_string(),
                    passed: false,
                    message: format!(
                        "eval_local_report.json missing — run `vox mens eval-local \
                         --model {}/candle_qlora_adapter.safetensors \
                         --bench mens/data/heldout_bench \
                         -o {}/eval_local_report.json` first",
                        run_dir.display(),
                        run_dir.display()
                    ),
                    block: anti_stub_cfg.block,
                });
            } else {
                let content = read_utf8_path_capped(&eval_local_report_path)?;
                if let Ok(el) = serde_json::from_str::<serde_json::Value>(&content) {
                    // Recompute from per-sample checks when present so older reports
                    // (which folded parse failures into anti_stub_pass and averaged
                    // richness over unparseable zeros) are judged with current rules.
                    let m =
                        crate::commands::mens::metrics::anti_stub_metrics_from_eval_local_report(
                            &el,
                        );
                    let anti_stub_pass = m.anti_stub_task_success;
                    let placeholder_rate = m.placeholder_event_rate;
                    let trivial_placeholder_rate = m.trivial_placeholder_event_rate;
                    let construct_richness_mean = m.construct_richness_mean;
                    let pass_rate_ok = anti_stub_pass >= anti_stub_cfg.min_pass_rate;
                    let placeholder_ok = anti_stub_cfg.max_placeholder_event_rate <= 0.0
                        || placeholder_rate <= anti_stub_cfg.max_placeholder_event_rate;
                    let trivial_ok = anti_stub_cfg.max_trivial_placeholder_event_rate <= 0.0
                        || trivial_placeholder_rate
                            <= anti_stub_cfg.max_trivial_placeholder_event_rate;
                    let richness_ok = anti_stub_cfg.min_construct_richness_mean <= 0.0
                        || construct_richness_mean >= anti_stub_cfg.min_construct_richness_mean;
                    let passed = pass_rate_ok && placeholder_ok && trivial_ok && richness_ok;
                    results.push(GateResult {
                        name: "anti_stub".to_string(),
                        passed,
                        message: format!(
                            "anti_stub_pass={:.3} (min={:.3}) placeholder_rate={:.3} \
                             (max={:.3}) trivial_rate={:.3} (max={:.3}) \
                             richness_mean={:.3} (min={:.3}) [metrics:{:?}]",
                            anti_stub_pass,
                            anti_stub_cfg.min_pass_rate,
                            placeholder_rate,
                            anti_stub_cfg.max_placeholder_event_rate,
                            trivial_placeholder_rate,
                            anti_stub_cfg.max_trivial_placeholder_event_rate,
                            construct_richness_mean,
                            anti_stub_cfg.min_construct_richness_mean,
                            m.source,
                        ),
                        block: anti_stub_cfg.block,
                    });
                }
            }
        }
    }

    // --- pass_at_k gate --------------------------------------------------------
    let passk_cfg = &policy.pass_at_k;
    let passk_active = passk_cfg.block
        || passk_cfg.min_pass_rate_at_1 > 0.0
        || passk_cfg.min_pass_rate_at_k > 0.0
        || passk_cfg.baseline_file.is_some();
    if passk_active {
        let metrics_name = std::path::Path::new(&passk_cfg.metrics_file)
            .file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .to_string();
        let metrics_path = run_dir.join(if metrics_name.is_empty() {
            "benchmark_passatk.json"
        } else {
            &metrics_name
        });
        if !metrics_path.exists() {
            results.push(GateResult {
                name: "pass_at_k".to_string(),
                passed: false,
                message: format!(
                    "metrics file missing: {} — run `vox mens eval-local \
                     --model {}/candle_qlora_adapter.safetensors \
                     --bench mens/data/heldout_bench \
                     --samples <k> -o {}/eval_local_report.json` first",
                    metrics_path.display(),
                    run_dir.display(),
                    run_dir.display()
                ),
                block: passk_cfg.block,
            });
        } else {
            let content = read_utf8_path_capped(&metrics_path)?;
            let v: serde_json::Value = serde_json::from_str(&content)
                .map_err(|e| anyhow::anyhow!("{}: invalid JSON ({})", metrics_path.display(), e))?;
            let p1 = v
                .get("pass_rate_at_1")
                .and_then(|x| x.as_f64())
                .unwrap_or(0.0);
            let pk = v
                .get("pass_rate_at_k")
                .and_then(|x| x.as_f64())
                .unwrap_or(0.0);
            // With samples=1 / k=1, pass@k collapses to pass@1. Requiring a higher
            // pass@k floor then is a wiring trap, not a quality signal. Keep the
            // stricter pass@k floor when k > 1.
            let k = v.get("k").and_then(|x| x.as_u64()).unwrap_or(1);
            let min_pk = if k <= 1 {
                passk_cfg.min_pass_rate_at_1
            } else {
                passk_cfg.min_pass_rate_at_k
            };
            let mut pass = p1 >= passk_cfg.min_pass_rate_at_1 && pk >= min_pk;
            let mut msg = if k <= 1 {
                format!(
                    "pass@1={:.3} (min={:.3}) pass@k={:.3} (min={:.3}; k=1 collapses to pass@1)",
                    p1, passk_cfg.min_pass_rate_at_1, pk, min_pk
                )
            } else {
                format!(
                    "pass@1={:.3} (min={:.3}) pass@k={:.3} (min={:.3})",
                    p1, passk_cfg.min_pass_rate_at_1, pk, min_pk
                )
            };
            if let Some(baseline_name) = passk_cfg.baseline_file.as_deref() {
                let baseline_path = run_dir.join(
                    std::path::Path::new(baseline_name)
                        .file_name()
                        .unwrap_or_default(),
                );
                if baseline_path.exists() {
                    let bcontent = read_utf8_path_capped(&baseline_path)?;
                    if let Ok(bv) = serde_json::from_str::<serde_json::Value>(&bcontent) {
                        let b1 = bv
                            .get("pass_rate_at_1")
                            .and_then(|x| x.as_f64())
                            .unwrap_or(0.0);
                        let bk = bv
                            .get("pass_rate_at_k")
                            .and_then(|x| x.as_f64())
                            .unwrap_or(0.0);
                        let drop1 = b1 - p1;
                        let dropk = bk - pk;
                        if drop1 > passk_cfg.max_regression_drop
                            || dropk > passk_cfg.max_regression_drop
                        {
                            pass = false;
                        }
                        msg.push_str(&format!(
                            " baseline(pass@1={:.3},pass@k={:.3}) max_drop={:.3}",
                            b1, bk, passk_cfg.max_regression_drop
                        ));
                    }
                } else {
                    // A3 (c): a *configured* baseline_file that is absent must hard-fail
                    // the gate, not silently skip the regression check — the same defect
                    // class Task A1/A2 fixed elsewhere (a policy reading a file nobody
                    // produced yet reading as "pass"/"not applicable" instead of "broken").
                    pass = false;
                    msg.push_str(&format!(
                        " baseline file missing: {} — beat-base comparison required but not \
                         found (run `vox mens eval-local --base ...` to produce it)",
                        baseline_path.display()
                    ));
                }
            }
            results.push(GateResult {
                name: "pass_at_k".to_string(),
                passed: pass,
                message: msg,
                block: passk_cfg.block,
            });
        }
    }

    // --- collateral_damage gate ----------------------------------------------
    // Same artifact Hub publish reads. Active when block/require_report is set
    // (ladder policy) or when a report file is already present (surface status).
    {
        let cd = &policy.collateral_damage;
        let report_path = run_dir.join("collateral_damage_report.json");
        let req_rep = cd.require_report.unwrap_or(false);
        let active = cd.block || req_rep || report_path.exists();
        if active {
            if !report_path.exists() {
                results.push(GateResult {
                    name: "collateral_damage".to_string(),
                    passed: false,
                    message: "collateral_damage_report.json missing — run `vox mens eval-collateral-damage` (fail-fast default: gsm8k→math500→vox)".to_string(),
                    block: cd.block || req_rep,
                });
            } else {
                let content = read_utf8_path_capped(&report_path)?;
                match serde_json::from_str::<serde_json::Value>(&content) {
                    Ok(v) => {
                        let status = v.get("status").and_then(|s| s.as_str()).unwrap_or("");
                        let failed_on = v.get("failed_on").and_then(|x| x.as_str()).unwrap_or("-");
                        let fail_fast = v
                            .get("fail_fast")
                            .and_then(|x| x.as_bool())
                            .unwrap_or(false);
                        // The stored status is not trusted: verified via check_collateral_report
                        // against current slice pins, rule, alpha, and canonical grader.
                        let req_res = cd.to_requirement();
                        let (passed, detail) = match req_res {
                            Ok(req) => {
                                match vox_eval::collateral_evidence::check_collateral_report(
                                    &v, &req,
                                ) {
                                    Ok(()) => (
                                        true,
                                        format!(
                                            "paired McNemar alpha={} on the pinned item sets: no regression",
                                            req.alpha
                                        ),
                                    ),
                                    Err(refusal) => (false, format!("refused: {refusal}")),
                                }
                            }
                            Err(e) => (false, format!("refused: {e}")),
                        };
                        results.push(GateResult {
                            name: "collateral_damage".to_string(),
                            passed,
                            message: format!(
                                "status={status} failed_on={failed_on} fail_fast={fail_fast} {detail}"
                            )
                            .trim_end()
                            .to_string(),
                            block: cd.block || req_rep,
                        });
                    }
                    Err(e) => results.push(GateResult {
                        name: "collateral_damage".to_string(),
                        passed: false,
                        message: format!("invalid collateral_damage_report.json: {e}"),
                        block: cd.block || req_rep,
                    }),
                }
            }
        }
    }

    // --- suite gates (338-07 / 338-08) ---------------------------------------
    for (suite_name, gate) in &policy.suites {
        let rel = gate
            .report_file
            .clone()
            .unwrap_or_else(|| format!("suite_report.{suite_name}.json"));
        let report_path = run_dir.join(&rel);
        let req_rep = gate.require_report.unwrap_or(false);
        let block = gate.block || req_rep;
        if !report_path.is_file() {
            if block {
                results.push(GateResult {
                    name: format!("suite.{suite_name}"),
                    passed: false,
                    message: format!("{rel} missing"),
                    block: true,
                });
            }
            continue;
        }
        let content = read_utf8_path_capped(&report_path)?;
        match serde_json::from_str::<vox_eval::suite_report::SuiteReport>(&content) {
            Ok(report) => {
                let base_rel = format!("suite_report.{suite_name}.base.json");
                let base_path = run_dir.join(&base_rel);
                let base_report = if base_path.is_file() {
                    read_utf8_path_capped(&base_path).ok().and_then(|s| {
                        serde_json::from_str::<vox_eval::suite_report::SuiteReport>(&s).ok()
                    })
                } else {
                    None
                };
                let floors = vox_eval::suite_report::SuiteFloors {
                    min_pass_rate: gate.min_pass_rate.unwrap_or(0.0),
                    min_group_pass_rate: gate.min_group_pass_rate,
                    alpha: gate.max_mcnemar_p.unwrap_or(0.05),
                };
                let verdict =
                    vox_eval::suite_report::suite_verdict(&report, base_report.as_ref(), &floors);
                let mut passed = verdict.passed;
                let mut reasons = verdict.reasons;
                if let Some(min_n) = gate.min_problem_count
                    && report.n < min_n
                {
                    passed = false;
                    reasons.push(format!(
                        "suite item count {} below min_problem_count {min_n}",
                        report.n
                    ));
                }
                let msg = if passed {
                    format!(
                        "passed (n={}, pass_rate={:.3}, base_rate={})",
                        report.n,
                        report.pass_rate,
                        base_report
                            .as_ref()
                            .map_or_else(|| "none".to_string(), |b| format!("{:.3}", b.pass_rate))
                    )
                } else {
                    reasons.join("; ")
                };
                results.push(GateResult {
                    name: format!("suite.{suite_name}"),
                    passed,
                    message: msg,
                    block,
                });
            }
            Err(e) => results.push(GateResult {
                name: format!("suite.{suite_name}"),
                passed: false,
                message: format!("invalid {rel}: {e}"),
                block,
            }),
        }
    }

    if let Some(rg) = &policy.relative_gate {
        let repo_root = vox_corpus::training::contract::find_workspace_root();
        let (passed, message) = match relative_gate_verdict(run_dir, repo_root.as_deref(), rg) {
            Ok(outcome) => {
                let label = match outcome.verdict {
                    vox_eval::relative_gate::TriStateVerdict::Pass => "pass".to_string(),
                    vox_eval::relative_gate::TriStateVerdict::Fail => "fail".to_string(),
                    vox_eval::relative_gate::TriStateVerdict::Inconclusive {
                        power,
                        required_n,
                    } => format!("inconclusive (power={power:.3}, required_n={required_n})"),
                };
                (
                    outcome.verdict == vox_eval::relative_gate::TriStateVerdict::Pass,
                    format!("{label}: {}", outcome.reasons.join("; ")),
                )
            }
            Err(e) => (false, format!("fail: {e}")),
        };
        results.push(GateResult {
            name: "relative_gate".to_string(),
            passed,
            message,
            block: rg.block,
        });
    }

    Ok(results)
}

/// Pair `suite_report.<id>.json` against `suite_report.<id>.base.json` for every configured
/// suite (after verifying the frozen `v118_powered` digests) and run the tri-state relative gate.
/// Only `TriStateVerdict::Pass` passes; `Inconclusive` (underpowered) blocks like `Fail`.
pub(crate) fn relative_gate_verdict(
    run_dir: &Path,
    repo_root: Option<&Path>,
    rg: &super::policy::RelativeGateConfig,
) -> Result<vox_eval::relative_gate::RelativeGateOutcome> {
    use vox_eval::relative_gate::{PairedSuiteCounts, SuiteRole, evaluate_relative_gate};
    use vox_eval::suite_report::SuiteReport;

    let root = repo_root.ok_or_else(|| anyhow::anyhow!("workspace root not found"))?;
    let digests =
        vox_corpus::corpus::v7::decontaminate::HeldoutFirewall::verify_v118_powered_digests(root)
            .map_err(|e| anyhow::anyhow!("v118_powered digest verification failed: {e}"))?;

    let read_report = |name: String| -> Result<SuiteReport> {
        let p = run_dir.join(&name);
        let raw = read_utf8_path_capped(&p).map_err(|e| anyhow::anyhow!("{name}: {e}"))?;
        serde_json::from_str(&raw).map_err(|e| anyhow::anyhow!("invalid {name}: {e}"))
    };

    let mut suites = Vec::new();
    let mut observed_base_rate = f64::NAN;
    let (mut n_infra_errors, mut n_cheated) = (0usize, 0usize);
    for (id, spec) in &rg.suites {
        if !digests.contains_key(id) {
            anyhow::bail!("suite `{id}` is not a digest-verified v118_powered suite");
        }
        let chal = read_report(format!("suite_report.{id}.json"))?;
        let base = read_report(format!("suite_report.{id}.base.json"))?;
        let base_by_id: std::collections::HashMap<&str, bool> = base
            .items
            .iter()
            .map(|i| (i.id.as_str(), i.passed))
            .collect();
        let chal_ids: std::collections::HashSet<&str> =
            chal.items.iter().map(|i| i.id.as_str()).collect();
        if chal.items.is_empty()
            || chal_ids.len() != chal.items.len()
            || base_by_id.len() != base.items.len()
            || base_by_id.len() != chal.items.len()
        {
            anyhow::bail!(
                "suite `{id}`: challenger ({}) and base ({}) item sets differ or repeat ids",
                chal.items.len(),
                base_by_id.len()
            );
        }
        let mut counts = PairedSuiteCounts {
            suite_id: id.clone(),
            role: spec.suite_role()?,
            both_pass: 0,
            base_only_pass: 0,
            challenger_only_pass: 0,
            both_fail: 0,
            min_powered_n: spec.min_powered_n,
        };
        for item in &chal.items {
            let base_passed = *base_by_id.get(item.id.as_str()).ok_or_else(|| {
                anyhow::anyhow!("suite `{id}`: item `{}` missing from base report", item.id)
            })?;
            match (base_passed, item.passed) {
                (true, true) => counts.both_pass += 1,
                (true, false) => counts.base_only_pass += 1,
                (false, true) => counts.challenger_only_pass += 1,
                (false, false) => counts.both_fail += 1,
            }
        }
        for r in [&chal, &base] {
            let n = |k: &str| r.inputs.get(k).and_then(|v| v.parse::<usize>().ok());
            n_infra_errors += n("n_infra_errors").unwrap_or(0);
            n_cheated += n("n_cheated").unwrap_or(0);
        }
        if matches!(counts.role, SuiteRole::PrimaryMcNemar) {
            observed_base_rate = counts.base_pass_rate();
        }
        suites.push(counts);
    }

    let base_pin = read_utf8_path_capped(&run_dir.join("adapter_card.json"))
        .ok()
        .and_then(|raw| serde_json::from_str::<serde_json::Value>(&raw).ok())
        .and_then(|c| {
            c.get("base_hf_id")
                .or_else(|| c.get("base_model"))
                .and_then(|s| s.as_str())
                .map(ToString::to_string)
        })
        .unwrap_or_default();

    for id in rg.suites.keys() {
        let base = read_report(format!("suite_report.{id}.base.json"))?;
        if base.subject.contains('@') && !base_pin.is_empty() && base.subject != base_pin {
            anyhow::bail!(
                "suite `{id}`: base report subject `{}` != adapter base_pin `{base_pin}`",
                base.subject
            );
        }
    }

    Ok(evaluate_relative_gate(
        &rg.policy,
        observed_base_rate,
        &base_pin,
        n_infra_errors,
        n_cheated,
        &suites,
    ))
}
