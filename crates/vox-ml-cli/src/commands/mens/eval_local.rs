//! `vox mens eval-local` — evaluate trained model against heldout benchmark.

use super::eval_local_prompt::{
    PreparedBench, prepare_bench_item_for_model, sort_prepared_benches_lexicographic,
};
#[cfg(test)]
use super::metrics::verify_completion;
use super::metrics::verify_completion_with_harness;
use anyhow::Result;
use std::path::PathBuf;

use vox_bounded_fs::read_utf8_path_capped;
// `AstEvalReport::coverage_score()` is distinct-construct-*kind*-count / 8, not
// a body-substance metric: every task in `mens/data/heldout_bench/manifest.json`
// asks for exactly one top-level declaration, so a correct answer and an
// empty-body stub of it both declare the same single kind and score exactly
// 1/8 = 0.125 — the metric cannot tell them apart at any threshold. The old
// 0.20 floor didn't add stub protection, it just made this dimension reject
// every single-declaration answer, correct or not (verified empirically: the
// manifest's own hand-authored `answer` for `workflow_fetch_save` scores
// 0.125 and failed the gate). Floor it at the maximum a single declaration
// can reach instead; `placeholder_marker_hits` and `is_trivial_placeholder_output`
// (checked alongside this in `verify_completion`) are what actually catch a
// stubbed body — this dimension only rejects the *degenerate* case of zero
// declared constructs (parse failure or a fully empty module).
// The const lives in `metrics` (where `verify_completion` applies it); only the
// policy-parity tests below reference it here.
#[cfg(test)]
use super::metrics::ANTI_STUB_MIN_CONSTRUCT_RICHNESS;

/// Mutually exclusive completion outcome stage for one benchmark item.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum EvalFailureStage {
    Passed,
    Truncated,
    Parse,
    Typecheck,
    AntiStub,
    Signature,
    RuntimePanic,
    AssertionFailed,
}

/// 7-stage mutually exclusive completion failure funnel for `eval-local`.
///
/// Invariant:
/// `passed + truncated + parse + typecheck + anti_stub + signature + runtime_panic + assertion_failed == total_items`.
#[derive(Debug, Clone, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub(crate) struct EvalFailureFunnelV1 {
    pub(crate) total_items: usize,
    pub(crate) passed: usize,
    pub(crate) truncated: usize,
    pub(crate) parse: usize,
    pub(crate) typecheck: usize,
    pub(crate) anti_stub: usize,
    pub(crate) signature: usize,
    pub(crate) runtime_panic: usize,
    pub(crate) assertion_failed: usize,
}

impl EvalFailureFunnelV1 {
    /// Sum of `passed` and all 7 mutually exclusive failure buckets.
    pub(crate) fn sum_buckets(&self) -> usize {
        self.passed
            + self.truncated
            + self.parse
            + self.typecheck
            + self.anti_stub
            + self.signature
            + self.runtime_panic
            + self.assertion_failed
    }

    /// Build a mutually exclusive failure funnel over `eval_local_report`'s `results` array.
    pub(crate) fn from_results(results: &[serde_json::Value]) -> Self {
        let mut funnel = Self {
            total_items: results.len(),
            ..Self::default()
        };
        for item in results {
            let stage = classify_item_failure_stage(item);
            match stage {
                EvalFailureStage::Passed => funnel.passed += 1,
                EvalFailureStage::Truncated => funnel.truncated += 1,
                EvalFailureStage::Parse => funnel.parse += 1,
                EvalFailureStage::Typecheck => funnel.typecheck += 1,
                EvalFailureStage::AntiStub => funnel.anti_stub += 1,
                EvalFailureStage::Signature => funnel.signature += 1,
                EvalFailureStage::RuntimePanic => funnel.runtime_panic += 1,
                EvalFailureStage::AssertionFailed => funnel.assertion_failed += 1,
            }
        }
        debug_assert_eq!(funnel.sum_buckets(), funnel.total_items);
        funnel
    }
}

/// Classify one item entry from `eval_local_report["results"]` into a single
/// mutually exclusive stage (`Passed` if any sample passed, otherwise the first
/// sample's failure stage).
pub(crate) fn classify_item_failure_stage(item: &serde_json::Value) -> EvalFailureStage {
    let c = item.get("c").and_then(|v| v.as_u64()).unwrap_or(0);
    if c > 0 {
        return EvalFailureStage::Passed;
    }
    let Some(sample) = item
        .get("samples")
        .and_then(|v| v.as_array())
        .and_then(|arr| arr.first())
    else {
        return EvalFailureStage::RuntimePanic;
    };
    classify_sample_failure_stage(sample)
}

/// Classify a single sample JSON object into a mutually exclusive [`EvalFailureStage`].
pub(crate) fn classify_sample_failure_stage(sample: &serde_json::Value) -> EvalFailureStage {
    if sample
        .get("pass")
        .and_then(|v| v.as_bool())
        .unwrap_or(false)
    {
        return EvalFailureStage::Passed;
    }
    if sample.get("stop_reason").and_then(|v| v.as_str()) == Some("max_tokens") {
        return EvalFailureStage::Truncated;
    }
    let Some(checks) = sample.get("checks") else {
        return if sample.get("error").is_some() {
            EvalFailureStage::RuntimePanic
        } else {
            EvalFailureStage::Parse
        };
    };
    let non_empty = checks
        .get("non_empty")
        .and_then(|v| v.as_bool())
        .unwrap_or(false);
    let parse_ok = checks
        .get("parse_ok")
        .and_then(|v| v.as_bool())
        .unwrap_or(false);
    if !non_empty || !parse_ok {
        return EvalFailureStage::Parse;
    }
    let typecheck_ok = checks
        .get("typecheck_ok")
        .and_then(|v| v.as_bool())
        .unwrap_or(false);
    if !typecheck_ok {
        return EvalFailureStage::Typecheck;
    }
    let anti_stub_pass = checks
        .get("anti_stub_pass")
        .and_then(|v| v.as_bool())
        .unwrap_or(false);
    if !anti_stub_pass {
        return EvalFailureStage::AntiStub;
    }
    let harness_error = checks.get("harness_error").and_then(|v| v.as_str());
    let pass_exec = checks.get("pass_exec").and_then(|v| v.as_bool());
    let semantic_pass = checks
        .get("semantic_pass")
        .and_then(|v| v.as_bool())
        .unwrap_or(true);
    if let Some(err) = harness_error {
        let lower = err.to_ascii_lowercase();
        if lower.contains("typecheck")
            || lower.contains("frontend")
            || lower.contains("signature")
            || lower.contains("rebinds")
            || lower.contains("entrypoint")
        {
            return EvalFailureStage::Signature;
        }
        return EvalFailureStage::RuntimePanic;
    }
    if !semantic_pass && pass_exec != Some(false) {
        return EvalFailureStage::Signature;
    }
    if sample.get("error").is_some() {
        return EvalFailureStage::RuntimePanic;
    }
    EvalFailureStage::AssertionFailed
}

/// Unbiased per-problem pass@k (Chen et al. 2021) over one item's drawn
/// samples: `n` = samples drawn, `c` = samples that passed. Delegates to the
/// shared estimator so an item with 1 pass in 5 samples scores 0.2 at k = 1,
/// not the any-sample 1.0 (BENCH-02, D-03).
fn per_problem_pass_at_k(samples: &[bool], k: usize) -> f64 {
    let n = samples.len();
    let c = samples.iter().filter(|&&p| p).count();
    vox_eval::corpus_score::pass_at_k(n, c, k)
}

/// Per-sample sampler seed, derived from the run's `seed_base`, the problem id,
/// and the sample index so every drawn sample is individually reproducible.
///
/// Per D-11 internal derivations use BLAKE3 through vox-crypto. The byte
/// framing is unambiguous (length-prefixed id) and the result is masked to 31
/// bits so providers that parse seeds as i32/u32/JS numbers accept it.
fn sample_seed(base: u64, problem_id: &str, sample_index: usize) -> u64 {
    let mut buf = Vec::with_capacity(32 + problem_id.len());
    buf.extend_from_slice(&base.to_le_bytes());
    buf.extend_from_slice(&(problem_id.len() as u64).to_le_bytes());
    buf.extend_from_slice(problem_id.as_bytes());
    buf.extend_from_slice(&(sample_index as u64).to_le_bytes());
    let digest = vox_crypto::facades::secure_hash(&buf);
    let mut head = [0u8; 8];
    head.copy_from_slice(&digest[..8]);
    u64::from_le_bytes(head) & 0x7fff_ffff
}

/// `n` failed samples (every sample of an item that could not be attempted).
fn failed_samples(
    n: usize,
    seed_base: u64,
    problem_id: &str,
    error: &str,
) -> (Vec<bool>, Vec<serde_json::Value>) {
    let samples = (0..n)
        .map(|i| {
            serde_json::json!({
                "sample_index": i,
                "seed": sample_seed(seed_base, problem_id, i),
                "pass": false,
                "error": error,
            })
        })
        .collect();
    (vec![false; n], samples)
}

/// Resolve a model/family hint string from `--model` / `--base` (or its run/checkpoint
/// directory's `training_manifest.json`, `adapter_manifest.json`, or `config.json`) so
/// `eval-local` only appends the Qwen3.0 ` /no_think` toggle for Qwen3.0 checkpoints.
pub(crate) fn resolve_eval_model_hint(model_path: &std::path::Path) -> Option<String> {
    let dir = if model_path.is_file() {
        model_path.parent()
    } else {
        Some(model_path)
    };
    if let Some(d) = dir {
        for json_name in ["training_manifest.json", "adapter_manifest.json"] {
            let p = d.join(json_name);
            if p.is_file()
                && let Ok(raw) = std::fs::read_to_string(&p)
                && let Ok(val) = serde_json::from_str::<serde_json::Value>(&raw)
                && let Some(s) = val
                    .get("base_model")
                    .or_else(|| val.get("model_id"))
                    .and_then(|v| v.as_str())
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
            {
                return Some(s.to_string());
            }
        }
        let cfg = d.join("config.json");
        if cfg.is_file()
            && let Ok(raw) = std::fs::read_to_string(&cfg)
            && let Ok(val) = serde_json::from_str::<serde_json::Value>(&raw)
        {
            if let Some(mt) = val
                .get("model_type")
                .and_then(|v| v.as_str())
                .map(str::trim)
                .filter(|s| !s.is_empty())
            {
                return Some(mt.to_string());
            }
            if let Some(arch) = val
                .get("architectures")
                .and_then(|v| v.as_array())
                .and_then(|a| a.first())
                .and_then(|v| v.as_str())
                .map(str::trim)
                .filter(|s| !s.is_empty())
            {
                return Some(arch.to_string());
            }
        }
    }
    model_path
        .to_str()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string)
}

/// Runs the benchmark. All `samples` (n) generations are drawn for every item,
/// each with its own derived seed; `pass_rate_at_1` / `pass_rate_at_k` are the
/// means of the per-problem unbiased estimators at k = 1 and `k`. The semantic
/// and anti-stub aggregates are any-sample rates, not pass@k.
pub fn run_eval_local(
    model: Option<PathBuf>,
    base: Option<PathBuf>,
    bench: PathBuf,
    max_tokens: usize,
    temperature: f32,
    samples: usize,
    k: usize,
    seed_base: u64,
    output: Option<PathBuf>,
    force_restart: bool,
) -> Result<()> {
    run_eval_local_with_endpoint(
        model,
        base,
        bench,
        max_tokens,
        temperature,
        samples,
        k,
        seed_base,
        output,
        force_restart,
        None,
        None,
    )
}

#[allow(clippy::too_many_arguments)]
pub fn run_eval_local_with_endpoint(
    model: Option<PathBuf>,
    base: Option<PathBuf>,
    bench: PathBuf,
    max_tokens: usize,
    temperature: f32,
    samples: usize,
    k: usize,
    seed_base: u64,
    output: Option<PathBuf>,
    force_restart: bool,
    endpoint: Option<String>,
    endpoint_model: Option<String>,
) -> Result<()> {
    use owo_colors::OwoColorize;

    let n = samples.max(1);
    if k < 1 || k > n {
        anyhow::bail!("--k must satisfy 1 <= k <= --samples (got k = {k}, samples = {n})");
    }

    let use_endpoint = endpoint.is_some();
    let is_base_only = base.is_some() || use_endpoint;
    #[cfg_attr(not(any(feature = "gpu", feature = "mens-hf-hub")), allow(unused_mut))]
    let mut model = if let Some(ref ep_url) = endpoint {
        if model.is_some() || base.is_some() {
            anyhow::bail!("--endpoint cannot be combined with --model or --base");
        }
        PathBuf::from(endpoint_model.as_deref().unwrap_or(ep_url.as_str()))
    } else {
        match (model, base) {
            (Some(m), None) => m,
            (None, Some(b)) => b,
            (None, None) => anyhow::bail!("either --model, --base, or --endpoint is required"),
            (Some(_), Some(_)) => anyhow::bail!("--model and --base are mutually exclusive"),
        }
    };

    #[cfg(any(feature = "gpu", feature = "mens-hf-hub"))]
    if !is_base_only
        && !model.exists()
        && vox_populi::mens::hub_sync::resolve_ladder_adapter_target(&model, None).is_some()
    {
        model = vox_populi::mens::hub_sync::pull_adapter_if_missing_blocking(
            &model, None, None, false,
        )?;
    }

    if !use_endpoint && !model.exists() {
        anyhow::bail!(
            "Model checkpoint not found at {}.\n  Run `vox mens train` first.",
            model.display()
        );
    }

    let manifest_path = bench.join("manifest.json");
    let manifest: serde_json::Value = if manifest_path.exists() {
        let content = read_utf8_path_capped(&manifest_path)?;
        serde_json::from_str(&content)?
    } else {
        anyhow::bail!(
            "Benchmark manifest not found at {}",
            manifest_path.display()
        );
    };

    eprintln!("{}", "╔══════════════════════════════════════════╗".cyan());
    eprintln!("{}", "║   Vox Mens — Local Eval Harness        ║".cyan());
    eprintln!("{}", "╚══════════════════════════════════════════╝".cyan());
    eprintln!("  Model:  {}", model.display());
    eprintln!("  Bench:  {}", bench.display());
    eprintln!("  Tokens: {} per sample | temp {}", max_tokens, temperature);
    eprintln!();

    let benchmarks = manifest["benchmarks"]
        .as_array()
        .cloned()
        .unwrap_or_default();

    let model_size = std::fs::metadata(&model).map(|m| m.len()).unwrap_or(0);
    eprintln!(
        "  Checkpoint: {:.1} MB | {} benchmark samples",
        model_size as f64 / 1_048_576.0,
        benchmarks.len()
    );
    eprintln!(
        "  {} Prompt order: lexicographic by full prompt (prefix-cache friendly)",
        "ℹ".cyan()
    );
    eprintln!();

    #[cfg(feature = "gpu")]
    let _serve_cfg = crate::commands::ai::serve::ServeConfig {
        model_path: model.clone(),
        port: 0,
        host: std::net::Ipv4Addr::LOCALHOST.to_string(),
        max_tokens,
        temperature,
        system_prompt: None,
    };

    // Inference runs through the `MlBackend` plugin this host should use (CUDA
    // on an NVIDIA host, Metal on a Mac, CPU otherwise) — see
    // vox_populi::mens::select_mens_backend. Load the
    // model directory once (the handle carries the dir; `run_inference`
    // rebuilds the engine from disk per call), then dispatch one generation
    // per benchmark prompt below. `--model` must be the training run
    // directory containing the merged/adapter + manifest + tokenizer + config.
    // One generation per sample goes through a per-item checkpoint next to
    // `--output` (`<output>.ckpt.jsonl`), so a stopped eval resumes where it
    // stopped and its report is the one an uninterrupted run writes.
    let mut ck = match &output {
        Some(out) => {
            let model_ident = if let Some(ref ep_url) = endpoint {
                serde_json::json!({
                    "endpoint": ep_url,
                    "model": endpoint_model.as_deref().unwrap_or("default"),
                })
            } else {
                super::item_checkpoint::model_identity(&model)?
            };
            let inputs = checkpoint_inputs(
                model_ident,
                is_base_only,
                super::item_checkpoint::hash_json(&manifest),
                max_tokens,
                temperature,
                n,
                seed_base,
            );
            let ck = super::item_checkpoint::ItemCheckpoint::open(
                &out.with_extension("ckpt.jsonl"),
                &inputs,
                force_restart,
            )?;
            if ck.len() > 0 {
                eprintln!(
                    "  {} {} generations already in the checkpoint",
                    "ℹ".cyan(),
                    ck.len()
                );
            }
            Some(ck)
        }
        None => None,
    };
    let wall_start = std::time::Instant::now();
    let mut timing_acc = super::reasoning_eval::EvalTimingAccumulator::default();
    let (mut report, model_load_ms) = if let Some(ref ep_url) = endpoint {
        let ep_model = endpoint_model
            .clone()
            .unwrap_or_else(|| "default".to_string());
        let mut backend_infer = |prompt_json: &str| {
            super::http_endpoint_infer::infer_via_openai_endpoint(ep_url, &ep_model, prompt_json)
        };
        let mut infer = |prompt_json: &str| {
            let was_cached = ck.as_ref().is_some_and(|c| c.has(prompt_json));
            let res = match ck.as_mut() {
                Some(ck) => ck.infer(prompt_json, &mut backend_infer),
                None => backend_infer(prompt_json),
            };
            if let Ok(ref resp) = res {
                if was_cached {
                    timing_acc.record_cached();
                } else {
                    let wire = super::reasoning_eval::parse_inference_timing(resp);
                    timing_acc.record_generated(&wire);
                }
            }
            res
        };
        let rep = eval_local_report_with_options(
            &model,
            is_base_only,
            &bench,
            &benchmarks,
            max_tokens,
            temperature,
            n,
            k,
            seed_base,
            Some(ep_model.as_str()),
            true,
            &mut infer,
        );
        (rep, None)
    } else {
        super::reasoning_eval::with_backend_timed(&model, true, |backend_infer| {
            let mut infer = |prompt_json: &str| {
                let was_cached = ck.as_ref().is_some_and(|c| c.has(prompt_json));
                let res = match ck.as_mut() {
                    Some(ck) => ck.infer(prompt_json, &mut *backend_infer),
                    None => backend_infer(prompt_json),
                };
                if let Ok(ref resp) = res {
                    if was_cached {
                        timing_acc.record_cached();
                    } else {
                        let wire = super::reasoning_eval::parse_inference_timing(resp);
                        timing_acc.record_generated(&wire);
                    }
                }
                res
            };
            eval_local_report_with_options(
                &model,
                is_base_only,
                &bench,
                &benchmarks,
                max_tokens,
                temperature,
                n,
                k,
                seed_base,
                None,
                false,
                &mut infer,
            )
        })?
    };
    let timing_summary =
        timing_acc.finish(model_load_ms, Some(wall_start.elapsed().as_millis() as u64));
    if let Some(obj) = report.as_object_mut() {
        obj.insert("timing".to_string(), serde_json::to_value(&timing_summary)?);
    }
    let results = report["results"].as_array().cloned().unwrap_or_default();
    let total = benchmarks.len();
    let passed_1 = report["passed_at_1"].as_f64().unwrap_or(0.0);
    let passed_k = report["passed_at_k"].as_f64().unwrap_or(0.0);
    let pass_rate_at_1 = report["pass_rate_at_1"].as_f64().unwrap_or(0.0);
    let pass_rate_at_k = report["pass_rate_at_k"].as_f64().unwrap_or(0.0);

    if let Some(out_path) = output {
        std::fs::write(&out_path, serde_json::to_string_pretty(&report)?)?;
        eprintln!("  Report saved: {}", out_path.display());
        if let Some(parent) = out_path.parent() {
            let run_dir = if parent.file_name() == Some(std::ffi::OsStr::new("evidence")) {
                parent.parent().unwrap_or(parent)
            } else {
                parent
            };
            let passk_path = run_dir.join("benchmark_passatk.json");
            if !is_base_only || !passk_path.is_file() {
                std::fs::write(
                    &passk_path,
                    serde_json::to_string_pretty(&serde_json::json!({
                        "schema": "vox_mens_benchmark_passatk_v1",
                        "n": n,
                        "k": k,
                        "seed_base": seed_base,
                        "total": total,
                        "pass_rate_at_1": pass_rate_at_1,
                        "pass_rate_at_k": pass_rate_at_k
                    }))?,
                )?;
                eprintln!("  pass@k summary saved: {}", passk_path.display());
            }

            // Give eval-gates-agents.yaml's tool_call_salvage_rate a producer:
            // merge (not clobber) it into eval_results.json. rust_compile_rate /
            // clippy_clean_rate / tool_call_valid_json_rate / tool_name_exists_rate
            // are deliberately NOT touched here — see aggregate_gate_producer_keys's
            // doc comment for why (they already have real producers via
            // `vox corpus eval`, and this path used to silently overwrite them
            // with a weaker proxy).
            let eval_results_path = run_dir.join("eval_results.json");
            let mut eval_results_obj = read_json_object_or_empty(&eval_results_path);
            eval_results_obj.extend(aggregate_gate_producer_keys(&results));
            std::fs::write(
                &eval_results_path,
                serde_json::to_string_pretty(&serde_json::Value::Object(eval_results_obj))?,
            )?;
            eprintln!(
                "  eval_results.json updated: {}",
                eval_results_path.display()
            );

            // Mirror held-out non-thinking codegen reports and checkpoints into `evidence/`
            // so `vox mens hub sync` / `RunRecords::load` always sees the latest evaluation.
            if (run_dir.join("evidence").is_dir()
                || run_dir.join("candle_qlora_adapter.safetensors").is_file()
                || run_dir.join("training_manifest.json").is_file())
                && report["prompt_protocol"].as_str()
                    == Some(super::eval_local_prompt::HELDOUT_PROMPT_PROTOCOL)
            {
                let ev_dir = run_dir.join("evidence");
                std::fs::create_dir_all(&ev_dir)?;
                let stem = if is_base_only {
                    "heldout_base_nothink"
                } else {
                    "heldout_adapter_nothink"
                };
                let ev_json = ev_dir.join(format!("{stem}.json"));
                if ev_json != out_path {
                    std::fs::copy(&out_path, &ev_json)?;
                }
                let ckpt_src = out_path.with_extension("ckpt.jsonl");
                let ev_ckpt = ev_dir.join(format!("{stem}.ckpt.jsonl"));
                if ckpt_src.is_file() && ev_ckpt != ckpt_src {
                    std::fs::copy(&ckpt_src, &ev_ckpt)?;
                }
                if !is_base_only && passk_path.is_file() {
                    let ev_passk = ev_dir.join("benchmark_passatk.json");
                    if ev_passk != passk_path {
                        std::fs::copy(&passk_path, &ev_passk)?;
                    }
                }
            }
        }
    } else {
        println!("{}", serde_json::to_string_pretty(&report)?);
    }

    #[cfg(feature = "gpu")]
    vox_cli_core::benchmark_telemetry::record_opt_blocking(
        "eval_local",
        Some(pass_rate_at_k),
        Some(serde_json::json!({
            "total": total,
            "passed_at_1": passed_1,
            "passed_at_k": passed_k,
            "model": model.to_string_lossy(),
            "bench": bench.to_string_lossy(),
        })),
    );

    Ok(())
}

/// Checkpoint header inputs: everything that determines a generation.
fn checkpoint_inputs(
    model_identity: serde_json::Value,
    is_base_only: bool,
    bench_manifest_blake3: String,
    max_tokens: usize,
    temperature: f32,
    n: usize,
    seed_base: u64,
) -> serde_json::Value {
    serde_json::json!({
        "scorer": "eval_local verify_completion v1",
        "prompt_protocol": super::eval_local_prompt::HELDOUT_PROMPT_PROTOCOL,
        "model": model_identity,
        "base_only": is_base_only,
        "bench_manifest_blake3": bench_manifest_blake3,
        "max_tokens": max_tokens,
        "temperature": temperature,
        "samples": n,
        "seed_base": seed_base,
    })
}

/// Generate and verify every bench item through `infer` and build the report.
/// Writes nothing; the report depends only on the responses `infer` returns.
/// Test-only convenience over `eval_local_report_with_options` (production passes the options).
#[cfg(test)]
#[allow(clippy::too_many_arguments)]
fn eval_local_report(
    model: &std::path::Path,
    is_base_only: bool,
    bench: &std::path::Path,
    benchmarks: &[serde_json::Value],
    max_tokens: usize,
    temperature: f32,
    n: usize,
    k: usize,
    seed_base: u64,
    infer: &mut dyn FnMut(&str) -> Result<String>,
) -> serde_json::Value {
    eval_local_report_with_options(
        model,
        is_base_only,
        bench,
        benchmarks,
        max_tokens,
        temperature,
        n,
        k,
        seed_base,
        None,
        false,
        infer,
    )
}

#[allow(clippy::too_many_arguments)]
fn eval_local_report_with_options(
    model: &std::path::Path,
    is_base_only: bool,
    bench: &std::path::Path,
    benchmarks: &[serde_json::Value],
    max_tokens: usize,
    temperature: f32,
    n: usize,
    k: usize,
    seed_base: u64,
    model_hint_override: Option<&str>,
    allow_missing_model_dir: bool,
    infer: &mut dyn FnMut(&str) -> Result<String>,
) -> serde_json::Value {
    use owo_colors::OwoColorize;

    let mut results: Vec<serde_json::Value> = Vec::new();
    // Sums of per-problem unbiased estimates; the report rates are their means.
    let mut passed_k = 0.0_f64;
    let mut passed_1 = 0.0_f64;
    let mut semantic_passed_k = 0usize;
    let mut anti_stub_passed_k = 0usize;
    let mut construct_richness_parse_ok_n = 0usize;
    let mut placeholder_event_count = 0usize;
    let mut trivial_placeholder_event_count = 0usize;
    let mut construct_richness_sum = 0.0_f64;
    // Ordered, so the report is byte-identical across runs.
    let mut category_stats: std::collections::BTreeMap<String, (f64, f64, usize)> =
        std::collections::BTreeMap::new();

    #[cfg(feature = "gpu")]
    let _eval_session: Option<String> = None;

    let model_hint = model_hint_override
        .map(str::to_string)
        .or_else(|| resolve_eval_model_hint(model));
    let mut prepared: Vec<PreparedBench> = benchmarks
        .iter()
        .enumerate()
        .map(|(i, item)| prepare_bench_item_for_model(bench, i, item, model_hint.as_deref()))
        .collect();
    sort_prepared_benches_lexicographic(&mut prepared);

    for w in prepared {
        let prompt = w.prompt;
        let id = w.id;
        let file = w.file;
        let category = w.category;
        let description = w.description;
        let context_files = w.context_files;
        let semantic_expected_contains = w.semantic_expected_contains;
        let test_harness = w.test_harness;
        let manifest_index = w.manifest_index;

        let (passes, samples_json): (Vec<bool>, Vec<serde_json::Value>) = if prompt.is_empty()
            || (!allow_missing_model_dir && !model.exists())
        {
            failed_samples(n, seed_base, &id, "no prompt or model")
        } else {
            #[cfg(feature = "gpu")]
            {
                let mut passes = Vec::with_capacity(n);
                let mut samples_json = Vec::with_capacity(n);
                for i in 0..n {
                    let seed = sample_seed(seed_base, &id, i);
                    let prompt_json = serde_json::json!({
                        "prompt": &prompt,
                        "max_tokens": max_tokens,
                        "temperature": temperature,
                        "seed": seed,
                    })
                    .to_string();
                    match infer(&prompt_json) {
                        Ok(resp) => {
                            let parsed_resp =
                                serde_json::from_str::<serde_json::Value>(resp.as_str()).ok();
                            let raw = parsed_resp
                                .as_ref()
                                .and_then(|v| {
                                    v.get("generated_text")
                                        .and_then(|x| x.as_str())
                                        .map(str::to_string)
                                })
                                .unwrap_or_default();
                            let stop_reason = parsed_resp
                                .as_ref()
                                .and_then(|v| v.get("stop_reason").and_then(|x| x.as_str()))
                                .map(str::to_string);
                            // Score only the final answer: text after the last
                            // `</think>`, nothing for a think block left open.
                            let completion = vox_eval::qwen_reasoning::answer_region(&raw);
                            let v = verify_completion_with_harness(
                                completion,
                                bench,
                                &file,
                                &id,
                                manifest_index,
                                &semantic_expected_contains,
                                test_harness.as_deref(),
                            );
                            passes.push(v.pass);
                            let mut sample_obj = serde_json::json!({
                                "sample_index": i,
                                "seed": seed,
                                "pass": v.pass,
                                "pass_compile": v.pass_compile,
                                "pass_ast": v.pass_ast,
                                "pass_exec": v.pass_exec,
                                "semantic_pass": v.semantic_pass,
                                "anti_stub_pass": v.anti_stub_pass,
                                "distinct_4_ratio": v.distinct_4_ratio,
                                "constraint_adherence": v.constraint_adherence,
                                "symbol_binding_accuracy": v.symbol_binding_accuracy,
                                "tool_call_json_valid": looks_like_json_tool_call(completion),
                                "tool_name_exists": tool_call_names_a_tool(completion),
                                "tool_call_salvaged": tool_call_was_salvaged(completion),
                                "opened_think": vox_eval::qwen_reasoning::opened_nonempty_think(&raw),
                                "checks": v.checks,
                                "completion_preview": completion.chars().take(240).collect::<String>(),
                            });
                            if let (Some(sr), Some(map)) = (stop_reason, sample_obj.as_object_mut())
                            {
                                map.insert("stop_reason".to_string(), serde_json::json!(sr));
                            }
                            samples_json.push(sample_obj);
                        }
                        // An inference error is a failed sample, so every item
                        // still has exactly n samples.
                        Err(e) => {
                            passes.push(false);
                            samples_json.push(serde_json::json!({
                                "sample_index": i,
                                "seed": seed,
                                "pass": false,
                                "error": format!("run_inference: {e}"),
                            }));
                        }
                    }
                }
                (passes, samples_json)
            }
            #[cfg(not(feature = "gpu"))]
            {
                failed_samples(
                    n,
                    seed_base,
                    &id,
                    &format!(
                        "CPU: GPU needed for inference — model {:.1}MB, prompt {} chars",
                        model_size as f64 / 1_048_576.0,
                        prompt.len()
                    ),
                )
            }
        };
        let c = passes.iter().filter(|&&p| p).count();
        let pass_at_1 = per_problem_pass_at_k(&passes, 1);
        let pass_at_k = per_problem_pass_at_k(&passes, k);

        let semantic_pass_at_k = samples_json.iter().any(|v| {
            v.get("semantic_pass")
                .and_then(|x| x.as_bool())
                .unwrap_or(false)
        });
        let entry = serde_json::json!({
            "manifest_index": manifest_index,
            "id": id,
            "file": file,
            "context_files": context_files,
            "category": category,
            "description": description,
            "n": n,
            "c": c,
            "k": k,
            "pass_at_1": pass_at_1,
            "pass_at_k": pass_at_k,
            "semantic_pass_at_k": semantic_pass_at_k,
            "samples": samples_json,
        });
        results.push(entry);

        let (p1, pk, t) = category_stats
            .entry(category.clone())
            .or_insert((0.0, 0.0, 0));
        *t += 1;
        *p1 += pass_at_1;
        passed_1 += pass_at_1;
        *pk += pass_at_k;
        passed_k += pass_at_k;
        if semantic_pass_at_k {
            semantic_passed_k += 1;
        }
        if samples_json.iter().any(|v| {
            v.get("anti_stub_pass")
                .and_then(|x| x.as_bool())
                .unwrap_or(false)
        }) {
            anti_stub_passed_k += 1;
        }
        if samples_json.iter().any(|v| {
            v.get("checks")
                .and_then(|c| c.get("placeholder_marker_hits"))
                .and_then(|x| x.as_u64())
                .unwrap_or(0)
                > 0
        }) {
            placeholder_event_count += 1;
        }
        if samples_json.iter().any(|v| {
            v.get("checks")
                .and_then(|c| c.get("trivial_placeholder_output"))
                .and_then(|x| x.as_bool())
                .unwrap_or(false)
        }) {
            trivial_placeholder_event_count += 1;
        }
        // Mean construct richness over parse_ok samples only. Averaging zeros
        // from unparseable answers double-counts the same failure already in
        // pass@k and makes the richness floor unreachable whenever parse rate
        // is below 1.0 — even when every successful parse is fully rich.
        let construct_richness_best = samples_json
            .iter()
            .filter(|v| {
                v.get("checks")
                    .and_then(|c| c.get("parse_ok"))
                    .and_then(|x| x.as_bool())
                    .unwrap_or(false)
            })
            .filter_map(|v| {
                v.get("checks")
                    .and_then(|c| c.get("construct_richness_score"))
                    .and_then(|x| x.as_f64())
            })
            .fold(None, |acc: Option<f64>, x| {
                Some(acc.map_or(x, |a| a.max(x)))
            });
        if let Some(best) = construct_richness_best {
            construct_richness_sum += best;
            construct_richness_parse_ok_n += 1;
        }

        let icon = if c > 0 {
            "✓".green().to_string()
        } else {
            "✗".red().to_string()
        };
        eprintln!(
            "  {} [{:8}] {} — {} (c={}/{} p@1={:.3} p@k={:.3})",
            icon, category, id, description, c, n, pass_at_1, pass_at_k
        );
    }

    results.sort_by(|a, b| {
        let ia = a
            .get("manifest_index")
            .and_then(|x| x.as_u64())
            .unwrap_or(0);
        let ib = b
            .get("manifest_index")
            .and_then(|x| x.as_u64())
            .unwrap_or(0);
        ia.cmp(&ib)
    });

    let total = benchmarks.len();
    let pass_rate_at_1 = if total > 0 {
        passed_1 / total as f64
    } else {
        0.0
    };
    let pass_rate_at_k = if total > 0 {
        passed_k / total as f64
    } else {
        0.0
    };
    let semantic_task_success = if total > 0 {
        semantic_passed_k as f64 / total as f64
    } else {
        0.0
    };
    let anti_stub_task_success = if total > 0 {
        anti_stub_passed_k as f64 / total as f64
    } else {
        0.0
    };
    let placeholder_event_rate = if total > 0 {
        placeholder_event_count as f64 / total as f64
    } else {
        0.0
    };
    let trivial_placeholder_event_rate = if total > 0 {
        trivial_placeholder_event_count as f64 / total as f64
    } else {
        0.0
    };
    let construct_richness_mean = if construct_richness_parse_ok_n > 0 {
        construct_richness_sum / construct_richness_parse_ok_n as f64
    } else {
        0.0
    };
    eprintln!();
    eprintln!("  {}", "─".repeat(54));
    eprintln!(
        "  Overall: pass@1 {:.2}/{} ({:.0}%) | pass@{} {:.2}/{} ({:.0}%) | semantic {:.0}%",
        passed_1,
        total,
        pass_rate_at_1 * 100.0,
        k,
        passed_k,
        total,
        pass_rate_at_k * 100.0,
        semantic_task_success * 100.0
    );
    for (cat, (p1, pk, t)) in &category_stats {
        eprintln!("    {:12} p@1 {:.2}/{} p@k {:.2}/{}", cat, p1, t, pk, t);
    }
    eprintln!();

    let failure_funnel = EvalFailureFunnelV1::from_results(&results);
    let report = serde_json::json!({
        "model": model.to_string_lossy(),
        "base_only": is_base_only,
        "bench": bench.to_string_lossy(),
        "prompt_protocol": super::eval_local_prompt::HELDOUT_PROMPT_PROTOCOL,
        "max_tokens": max_tokens,
        "temperature": temperature,
        "n": n,
        "k": k,
        "seed_base": seed_base,
        "total": total,
        "passed_at_1": passed_1,
        "passed_at_k": passed_k,
        "pass_rate_at_1": pass_rate_at_1,
        "pass_rate_at_k": pass_rate_at_k,
        "semantic_task_success": semantic_task_success,
        "anti_stub_task_success": anti_stub_task_success,
        "placeholder_event_rate": placeholder_event_rate,
        "trivial_placeholder_event_rate": trivial_placeholder_event_rate,
        "construct_richness_mean": construct_richness_mean,
        "failure_funnel": failure_funnel,
        "category_stats": category_stats.iter().map(|(k, (p1, pk, t))| {
            serde_json::json!({
                "category": k,
                "passed_at_1": p1,
                "passed_at_k": pk,
                "total": t,
                "pass_rate_at_1": *p1 / (*t as f64).max(1.0),
                "pass_rate_at_k": *pk / (*t as f64).max(1.0)
            })
        }).collect::<Vec<_>>(),
        "results": results,
    });

    report
}

/// Lightweight shape check — not a second verifier, just "does this completion
/// parse as JSON" — mirroring `placeholder_marker_hits`'s role as a cheap
/// format signal alongside the real `verify_completion` pass/fail.
fn looks_like_json_tool_call(source: &str) -> bool {
    serde_json::from_str::<serde_json::Value>(source.trim()).is_ok()
}

/// Cheap shape check mirroring `agent_loop.rs`'s `is_tool_call_shape`: an
/// object with a `"name"` key whose value is a string. Deliberately does
/// *not* require `"arguments"` — the live route's `fenced_json_candidate`
/// doesn't either (see `extract_tool_call_json`'s doc comment).
fn is_tool_call_shape(v: &serde_json::Value) -> bool {
    v.as_object()
        .is_some_and(|o| o.get("name").is_some_and(serde_json::Value::is_string))
}

/// Task B2 (MENS end-to-end completion): extract a tool-call-shaped JSON
/// object (`{"name": ...}`) from `source`, via the same fenced-block /
/// bare-text brace-matching extraction `vox-orchestrator-mcp`'s
/// `agent_loop.rs` salvage policy (`salvage_tool_call_from_text`) performs on
/// a live turn — duplicated here (not a shared crate edge: see the
/// dependency-discipline defactor policy) because this benchmark harness
/// calls the raw inference engine directly (`run_inference`), never the
/// `/v1/chat/completions` HTTP route, so there is no live turn to observe the
/// salvage from.
///
/// Mirrors the live route's two-tier strictness *exactly*, because a looser
/// match here made `tool_call_salvage_rate` read more optimistic than what a
/// real turn would recover (found in review after this duplicate first
/// diverged from `agent_loop.rs`):
///   - a fenced ` ```json {...} ``` ` block only needs `"name"` to be a
///     string (`is_tool_call_shape`, no `"arguments"` requirement) — same as
///     `fenced_json_candidate`.
///   - bare (non-fenced) text — including a whole completion that happens to
///     be top-level JSON — requires `"name"` and `"arguments"` to appear as
///     an *adjacent* literal key pair before brace-matching is even
///     attempted, same as `bare_json_candidate`. A model emitting an extra
///     key between them, or `"arguments"` before `"name"`, is a shape the
///     live salvage step does NOT recover, so this harness must not credit
///     it either.
fn extract_tool_call_json(source: &str) -> Option<serde_json::Value> {
    static FENCE_RE: std::sync::OnceLock<regex::Regex> = std::sync::OnceLock::new();
    let fence_re = FENCE_RE
        .get_or_init(|| regex::Regex::new(r"(?s)```json\s*(\{.*?\})\s*```").expect("static regex"));
    for caps in fence_re.captures_iter(source) {
        if let Ok(v) = serde_json::from_str::<serde_json::Value>(&caps[1])
            && is_tool_call_shape(&v)
        {
            return Some(v);
        }
    }
    static NAME_RE: std::sync::OnceLock<regex::Regex> = std::sync::OnceLock::new();
    let name_re = NAME_RE.get_or_init(|| {
        regex::Regex::new(r#""name"\s*:\s*"[^"]+"\s*,\s*"arguments"\s*:"#).expect("static regex")
    });
    for m in name_re.find_iter(source) {
        let bytes = source.as_bytes();
        let mut depth = 0i32;
        let mut start = None;
        let mut i = m.start();
        loop {
            match bytes.get(i) {
                Some(b'}') => depth += 1,
                Some(b'{') => {
                    if depth == 0 {
                        start = Some(i);
                        break;
                    }
                    depth -= 1;
                }
                _ => {}
            }
            if i == 0 {
                break;
            }
            i -= 1;
        }
        let Some(start) = start else { continue };
        let mut depth = 0i32;
        for (j, b) in bytes.iter().enumerate().skip(start) {
            match b {
                b'{' => depth += 1,
                b'}' => {
                    depth -= 1;
                    if depth == 0 {
                        if let Some(slice) = source.get(start..=j)
                            && let Ok(v) = serde_json::from_str::<serde_json::Value>(slice)
                            && is_tool_call_shape(&v)
                        {
                            return Some(v);
                        }
                        break;
                    }
                }
                _ => {}
            }
        }
    }
    None
}

/// Task B2: cheap format signal — does `source` contain a tool-call-shaped
/// JSON object naming a (non-empty-string) tool at all, structured or
/// salvaged. Like `looks_like_json_tool_call`, this is not a verifier that
/// the name is a real registered tool: this harness has no tool catalog to
/// check names against (unlike the live `/v1/chat/completions` route, which
/// does — see `vox-ml-cli`'s `serve/handlers.rs`).
fn tool_call_names_a_tool(source: &str) -> bool {
    extract_tool_call_json(source)
        .and_then(|v| {
            v.get("name")
                .and_then(|n| n.as_str())
                .map(|s| !s.is_empty())
        })
        .unwrap_or(false)
}

/// Task B2: true when a tool-call-shaped JSON object was only recoverable
/// via prose/fenced-block extraction (`source.trim()` alone does not parse
/// as JSON) — the same "step 2" condition `agent_loop.rs`'s salvage policy
/// uses to tag `tool_call_salvaged: true` on a live turn.
fn tool_call_was_salvaged(source: &str) -> bool {
    if serde_json::from_str::<serde_json::Value>(source.trim()).is_ok() {
        return false;
    }
    extract_tool_call_json(source).is_some()
}

/// Aggregate the `eval_results.json` keys eval-local can *honestly* produce
/// from its own already-computed per-item results — the same
/// `verify_completion` pass / json-shape signal, not a second verifier.
///
/// Only `tool_call_salvage_rate` is emitted here. `rust_compile_rate` /
/// `clippy_clean_rate` / `tool_call_valid_json_rate` / `tool_name_exists_rate`
/// are deliberately **not** computed by this function: each already has a
/// real, corpus-derived producer wired into `vox corpus eval`
/// (`crates/vox-ml-cli/src/commands/corpus/stats.rs::run_eval`), which writes
/// into the same `run_dir/eval_results.json` this function's caller also
/// targets, as part of the mens pipeline's `Eval` stage — i.e. *before*
/// eval-local runs, per the natural pipeline order (train -> corpus-eval ->
/// eval-local).
///
/// - `rust_compile_rate`/`clippy_clean_rate`: `compute_rust_spoke_metrics`
///   (`vox-corpus/src/corpus/eval_rust_metrics.rs`) spawns actual `cargo
///   build`/`cargo clippy`.
/// - `tool_call_valid_json_rate`/`tool_name_exists_rate`:
///   `compute_agentic_spoke_metrics`
///   (`vox-corpus/src/corpus/eval_agentic_metrics.rs`) checks the training
///   corpus's own agent_trace/tool_trace rows against the real tool
///   registry (`vox_mcp_registry`), the same "written by the eval step"
///   producer `eval-gates-agents.yaml`'s header comment documents.
///
/// eval-local's own verifier never runs a Rust compiler, clippy, or the real
/// tool registry — its `pass_at_k`/`anti_stub_pass`/`tool_call_json_valid`/
/// `tool_name_exists` sample flags are all downstream of the same
/// benchmark-completion heuristics, not the ground-truth checks the real
/// producers use. A prior version of this function computed
/// `rust_compile_rate`/`clippy_clean_rate` from that proxy and — because it
/// ran *after* the real producer in the natural pipeline order — silently
/// overwrote the real compiler/linter signal with it (see Task A3 report,
/// "Part (a) fix"). Emitting `tool_call_valid_json_rate`/
/// `tool_name_exists_rate` here would reintroduce the identical collision
/// against `compute_agentic_spoke_metrics`'s output now that it is wired
/// into `run_eval`, so those two keys were removed from this function's
/// output (a mens-end-to-end-completion fast-follow) the same way the rust
/// keys never appear here.
///
/// `tool_call_salvage_rate` has no other producer, so it stays here.
///
/// A category with zero rows omits `tool_call_salvage_rate` entirely
/// (matches the existing "not applicable" semantics elsewhere in
/// `check_run.rs`).
fn aggregate_gate_producer_keys(
    results: &[serde_json::Value],
) -> serde_json::Map<String, serde_json::Value> {
    fn category_of(entry: &serde_json::Value) -> &str {
        entry.get("category").and_then(|c| c.as_str()).unwrap_or("")
    }
    fn any_sample_flag(entry: &serde_json::Value, flag: &str) -> bool {
        entry
            .get("samples")
            .and_then(|s| s.as_array())
            .is_some_and(|samples| {
                samples
                    .iter()
                    .any(|s| s.get(flag).and_then(|v| v.as_bool()).unwrap_or(false))
            })
    }

    let mut out = serde_json::Map::new();

    let agent_rows: Vec<&serde_json::Value> = results
        .iter()
        .filter(|e| matches!(category_of(e), "agent_trace" | "tool_trace"))
        .collect();
    if !agent_rows.is_empty() {
        let n = agent_rows.len() as f64;
        let salvaged = agent_rows
            .iter()
            .filter(|e| any_sample_flag(e, "tool_call_salvaged"))
            .count() as f64;
        out.insert(
            "tool_call_salvage_rate".to_string(),
            serde_json::json!(salvaged / n),
        );
    }

    out
}

/// Read `path` as a JSON object, or an empty object if absent/unparseable.
/// Used to merge eval-local's producer keys into `eval_results.json` without
/// clobbering keys another producer (e.g. `vox corpus eval`) already wrote
/// there — `vox_parse_rate`, `construct_coverage_pct`, `context_breakdown`.
fn read_json_object_or_empty(path: &std::path::Path) -> serde_json::Map<String, serde_json::Value> {
    std::fs::read_to_string(path)
        .ok()
        .and_then(|s| serde_json::from_str::<serde_json::Value>(&s).ok())
        .and_then(|v| v.as_object().cloned())
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A three-item bench (prompts built from `description`) in `dir`.
    fn tiny_bench(dir: &std::path::Path) -> Vec<serde_json::Value> {
        let items: Vec<serde_json::Value> = (0..3)
            .map(|i| {
                serde_json::json!({
                    "id": format!("tiny_{i}"),
                    "category": if i == 1 { "b" } else { "a" },
                    "description": format!("define a function named `f{i}` returning {i}"),
                    "answer": format!("fn f{i}() to int {{\n    return {i}\n}}"),
                })
            })
            .collect();
        std::fs::write(
            dir.join("manifest.json"),
            serde_json::json!({ "benchmarks": items }).to_string(),
        )
        .expect("manifest");
        items
    }

    /// One report over the tiny bench through checkpoint `ck`; counts generations.
    fn tiny_report(
        bench: &std::path::Path,
        items: &[serde_json::Value],
        ck: &std::path::Path,
        calls: &mut usize,
    ) -> String {
        let mut ck = crate::commands::mens::item_checkpoint::ItemCheckpoint::open(
            ck,
            &serde_json::json!({ "fixture": "tiny" }),
            false,
        )
        .expect("ck");
        let mut generate = |prompt_json: &str| -> Result<String> {
            *calls += 1;
            let v: serde_json::Value = serde_json::from_str(prompt_json).expect("json");
            let i = v["prompt"].as_str().expect("prompt").len() % 3;
            Ok(serde_json::json!({
                "generated_text": format!("fn f{i}() to int {{\n    return {i}\n}}")
            })
            .to_string())
        };
        let mut infer = |p: &str| ck.infer(p, &mut generate);
        let report = eval_local_report(bench, false, bench, items, 64, 0.0, 2, 1, 7, &mut infer);
        serde_json::to_string_pretty(&report).expect("report")
    }

    #[test]
    fn a_resumed_eval_writes_the_report_an_uninterrupted_one_does() {
        let bench = tempfile::tempdir().expect("bench");
        let items = tiny_bench(bench.path());
        let mut calls = 0;
        let whole = tiny_report(
            bench.path(),
            &items,
            &bench.path().join("whole.jsonl"),
            &mut calls,
        );
        assert_eq!(calls, 6, "3 items x 2 samples");

        let ck = bench.path().join("killed.jsonl");
        tiny_report(bench.path(), &items, &ck, &mut calls);
        // A kill mid-write: header and two generations kept, the third torn.
        let text = std::fs::read_to_string(&ck).expect("ck");
        let keep: usize = text.lines().take(3).map(|l| l.len() + 1).sum();
        std::fs::write(&ck, &text.as_bytes()[..keep + 15]).expect("truncate");
        calls = 0;
        let resumed = tiny_report(bench.path(), &items, &ck, &mut calls);
        assert_eq!(calls, 4, "only the torn and unstarted generations run");
        assert_eq!(resumed, whole);
    }

    /// `--base <base-model-dir>` is the new base-only load path (Task
    /// followup: base-only inference); `--model` is unchanged. Neither or
    /// both being set is a usage error caught before any inference backend
    /// is touched, not a guess at which one the caller meant.
    #[test]
    fn run_eval_local_requires_exactly_one_of_model_or_base() {
        let bench = PathBuf::from("mens/data/heldout_bench");

        let neither = run_eval_local(None, None, bench.clone(), 8, 0.0, 1, 1, 0, None, false);
        let err = neither.expect_err("neither --model nor --base must be a usage error");
        assert!(
            err.to_string()
                .contains("either --model, --base, or --endpoint"),
            "{err}"
        );

        let both = run_eval_local(
            Some(PathBuf::from("/a")),
            Some(PathBuf::from("/b")),
            bench,
            8,
            0.0,
            1,
            1,
            0,
            None,
            false,
        );
        let err = both.expect_err("--model and --base together must be a usage error");
        assert!(err.to_string().contains("mutually exclusive"), "{err}");
    }

    #[test]
    fn unbiased_pass_at_1_is_not_any_sample() {
        // One pass in five draws is 0.2, not the any-sample rate of 1.0.
        let samples = [true, false, false, false, false];
        assert!((per_problem_pass_at_k(&samples, 1) - 0.2).abs() < 1e-12);
    }

    #[test]
    fn unbiased_pass_at_k_matches_estimator() {
        // 1 - C(3,3)/C(5,3) = 0.9
        let samples = [true, true, false, false, false];
        assert!((per_problem_pass_at_k(&samples, 3) - 0.9).abs() < 1e-12);
    }

    #[test]
    fn unbiased_pass_at_k_equals_one_when_n_minus_c_below_k() {
        let samples = [true, false, false, false, false];
        assert_eq!(per_problem_pass_at_k(&samples, 5), 1.0);
    }

    #[test]
    fn sample_seed_is_deterministic_and_input_sensitive() {
        let s = sample_seed(7, "001", 0);
        assert_eq!(s, sample_seed(7, "001", 0));
        assert!(s < 1 << 31);
        assert_ne!(s, sample_seed(8, "001", 0));
        assert_ne!(s, sample_seed(7, "002", 0));
        assert_ne!(s, sample_seed(7, "001", 1));
        // Pinned: 12-02's defactored copy asserts the same constant.
        assert_eq!(s, 780_188_561);
    }

    /// Think text never reaches the scorer: a chatty `<think>` body ("here is
    /// the") would fail `constraint_adherence` if the raw completion were scored.
    #[cfg(feature = "gpu")]
    #[test]
    fn think_text_is_stripped_before_scoring() {
        let bench = tempfile::tempdir().expect("bench");
        let items = tiny_bench(bench.path());
        let mut infer = |_: &str| -> Result<String> {
            Ok(serde_json::json!({
                "generated_text": "<think>\nOkay, here is the plan.\n</think>\n\nfn f0() to int {\n    return 0\n}"
            })
            .to_string())
        };
        let report = eval_local_report(
            bench.path(),
            false,
            bench.path(),
            &items[..1],
            64,
            0.0,
            1,
            1,
            7,
            &mut infer,
        );
        let s = &report["results"][0]["samples"][0];
        assert_eq!(s["constraint_adherence"], true, "{s}");
        assert_eq!(s["opened_think"], true, "{s}");
        let preview = s["completion_preview"].as_str().expect("preview");
        assert!(!preview.contains("here is the"), "{preview}");
        assert_eq!(
            report["prompt_protocol"],
            crate::commands::mens::eval_local_prompt::HELDOUT_PROMPT_PROTOCOL
        );
    }

    /// The 128-token think-mode checkpoints already on disk are refused, not
    /// reused: the header key differs even at the same budget and model.
    #[test]
    fn the_old_think_mode_checkpoint_header_is_refused() {
        use crate::commands::mens::item_checkpoint::{ItemCheckpoint, hash_json};
        const MANIFEST: &str = "d475b94aee6d3d39f33e980bfb2576eab814298929154d4475b13e13f7944595";
        // Header inputs from mens/runs/qwen3-4b/evidence/heldout_adapter.ckpt.jsonl.
        let model = serde_json::json!({
            "adapter_weights_blake3": "44ddbfc99b0fc48b52bb3ce5010889b38f9de5de71b95f33820027d0dd404149",
            "adapter_manifest_blake3": "0e97cea9aa18ed2445fadb0e89200054a256701931ada34346076b6ae9cafc18",
        });
        let old = serde_json::json!({
            "scorer": "eval_local verify_completion v1",
            "model": model,
            "base_only": false,
            "bench_manifest_blake3": MANIFEST,
            "max_tokens": 128,
            "temperature": 0.0,
            "samples": 1,
            "seed_base": 1337,
        });
        assert_eq!(
            hash_json(&old),
            "32beb8bf38352f2b1e4f053294105875d3f5b56d39149877c5a3ec10d56b35d4",
            "fixture must reproduce the on-disk key"
        );
        let new = checkpoint_inputs(model, false, MANIFEST.to_string(), 128, 0.0, 1, 1337);
        assert_ne!(hash_json(&new), hash_json(&old));
        assert_eq!(
            new["prompt_protocol"],
            crate::commands::mens::eval_local_prompt::HELDOUT_PROMPT_PROTOCOL
        );

        let dir = tempfile::tempdir().expect("dir");
        let path = dir.path().join("old.ckpt.jsonl");
        drop(ItemCheckpoint::open(&path, &old, false).expect("old"));
        assert!(
            ItemCheckpoint::open(&path, &new, false).is_err(),
            "an old-protocol checkpoint must be refused"
        );
    }

    #[test]
    fn rejects_k_zero_and_k_above_samples() {
        let bench = PathBuf::from("mens/data/heldout_bench");
        for (samples, k) in [(3, 0), (3, 4), (0, 2)] {
            let err = run_eval_local(
                Some(PathBuf::from("/a")),
                None,
                bench.clone(),
                8,
                0.0,
                samples,
                k,
                0,
                None,
                false,
            )
            .expect_err("an out-of-range k must be rejected");
            assert!(err.to_string().contains("--k must satisfy"), "{err}");
        }
        // k == samples passes validation and only then fails on the missing model.
        let err = run_eval_local(
            Some(PathBuf::from("/a")),
            None,
            bench,
            8,
            0.0,
            3,
            3,
            0,
            None,
            false,
        )
        .expect_err("model dir does not exist");
        assert!(
            err.to_string().contains("Model checkpoint not found"),
            "{err}"
        );
    }

    fn entry(category: &str, pass_at_k: bool, anti_stub_pass: bool) -> serde_json::Value {
        serde_json::json!({
            "category": category,
            "pass_at_k": pass_at_k,
            "samples": [
                {"anti_stub_pass": anti_stub_pass, "tool_call_json_valid": false}
            ],
        })
    }

    #[test]
    fn aggregate_gate_producer_keys_never_emits_rust_keys() {
        // Fix for review finding #1 (Task A3 follow-up): eval-local's own
        // verifier never runs cargo build/clippy — its old rust_compile_rate
        // and clippy_clean_rate were both downstream of the same
        // anti_stub_pass heuristic (rust_compile_rate <= clippy_clean_rate by
        // construction, since `pass = pass && anti_stub_pass`), so it was a
        // proxy pretending to be a compiler signal. Even feeding it a
        // rust_authoring row that would previously have produced
        // rust_compile_rate=1.0 must emit neither key now.
        let results = vec![entry("rust_authoring", true, true)];
        let keys = aggregate_gate_producer_keys(&results);
        assert!(
            !keys.contains_key("rust_compile_rate"),
            "eval-local must never compute rust_compile_rate (no compiler runs here): {keys:?}"
        );
        assert!(
            !keys.contains_key("clippy_clean_rate"),
            "eval-local must never compute clippy_clean_rate (no clippy runs here): {keys:?}"
        );
    }

    #[test]
    fn aggregate_gate_producer_keys_never_emits_tool_call_valid_json_rate() {
        // mens-end-to-end-completion fast-follow: `compute_agentic_spoke_metrics`
        // (wired into `vox corpus eval`'s `run_eval`) is now the real,
        // corpus-derived producer for `tool_call_valid_json_rate`. eval-local
        // must never emit it, or it clobbers that real signal on merge (the
        // exact collision class already fixed for the rust keys below).
        let mut passing = entry("agent_trace", true, true);
        passing["samples"][0]["tool_call_json_valid"] = serde_json::json!(true);
        let failing = entry("tool_trace", false, false);
        let results = vec![passing, failing];
        let keys = aggregate_gate_producer_keys(&results);
        assert!(
            !keys.contains_key("tool_call_valid_json_rate"),
            "eval-local must defer to compute_agentic_spoke_metrics for tool_call_valid_json_rate: {keys:?}"
        );
    }

    #[test]
    fn looks_like_json_tool_call_accepts_json_rejects_prose() {
        assert!(looks_like_json_tool_call(
            r#"{"tool_name":"x","arguments":{}}"#
        ));
        assert!(!looks_like_json_tool_call("not json at all"));
    }

    #[test]
    fn tool_call_names_a_tool_accepts_clean_and_salvaged_shapes() {
        assert!(tool_call_names_a_tool(
            r#"{"name":"read_file","arguments":{}}"#
        ));
        assert!(tool_call_names_a_tool(
            "I'll use it. ```json\n{\"name\":\"read_file\",\"arguments\":{}}\n```"
        ));
        assert!(!tool_call_names_a_tool("just prose, no tool call here"));
        assert!(!tool_call_names_a_tool(r#"{"arguments":{}}"#));
    }

    #[test]
    fn extract_tool_call_json_rejects_extra_key_between_name_and_arguments() {
        // Fix for the salvage-regex divergence (Task followup): the live
        // `/v1/chat/completions` route's `bare_json_candidate`
        // (crates/vox-orchestrator-mcp/src/chat_tools/chat/agent_loop.rs)
        // requires `"name"` and `"arguments"` to appear as an adjacent
        // literal key pair before it will brace-match and salvage a bare
        // (non-fenced) tool call. A model emitting an extra key wedged in
        // between is a shape the live route does NOT recover — this harness
        // must not credit it as a salvage/tool-name-exists hit either, or
        // `tool_call_salvage_rate` reads more optimistic than what users
        // actually experience.
        let text = r#"{"name": "read_file", "notes": "some extra context", "arguments": {}}"#;
        assert!(
            extract_tool_call_json(text).is_none(),
            "extra key between name and arguments must not be salvaged"
        );
        assert!(!tool_call_names_a_tool(text));
    }

    #[test]
    fn extract_tool_call_json_rejects_arguments_before_name() {
        // Same divergence, other direction: agent_loop.rs's regex anchors on
        // `"name"` occurring before `"arguments"` — arguments-first ordering
        // does not match it, so the live route completes the turn as plain
        // text rather than salvaging.
        let text = r#"{"arguments": {}, "name": "read_file"}"#;
        assert!(
            extract_tool_call_json(text).is_none(),
            "arguments-before-name ordering must not be salvaged"
        );
        assert!(!tool_call_names_a_tool(text));
    }

    #[test]
    fn tool_call_was_salvaged_only_when_extraction_was_needed() {
        assert!(
            !tool_call_was_salvaged(r#"{"name":"read_file","arguments":{}}"#),
            "clean top-level JSON is not a salvage"
        );
        assert!(tool_call_was_salvaged(
            "I'll use it. ```json\n{\"name\":\"read_file\",\"arguments\":{}}\n```"
        ));
        assert!(!tool_call_was_salvaged("no tool call in this text at all"));
    }

    #[test]
    fn tool_name_exists_rate_never_emitted_but_salvage_rate_is() {
        // mens-end-to-end-completion fast-follow: same deferral as
        // tool_call_valid_json_rate above, for `tool_name_exists_rate` —
        // `compute_agentic_spoke_metrics` is now its real producer.
        // `tool_call_salvage_rate` has no other producer, so it still comes
        // from here.
        fn entry_with_flags(
            category: &str,
            name_exists: bool,
            salvaged: bool,
        ) -> serde_json::Value {
            serde_json::json!({
                "category": category,
                "pass_at_k": true,
                "samples": [
                    {"tool_call_json_valid": false, "tool_name_exists": name_exists, "tool_call_salvaged": salvaged}
                ],
            })
        }
        let results = vec![
            entry_with_flags("agent_trace", true, false),
            entry_with_flags("agent_trace", true, true),
            entry_with_flags("tool_trace", false, false),
            entry_with_flags("tool_trace", false, false),
        ];
        let keys = aggregate_gate_producer_keys(&results);
        assert!(
            !keys.contains_key("tool_name_exists_rate"),
            "eval-local must defer to compute_agentic_spoke_metrics for tool_name_exists_rate: {keys:?}"
        );
        assert_eq!(
            keys.get("tool_call_salvage_rate").and_then(|v| v.as_f64()),
            Some(0.25)
        );
    }

    #[test]
    fn eval_results_json_merges_without_clobbering_other_producers() {
        // Another producer (`vox corpus eval`) may have already written
        // vox_parse_rate / construct_coverage_pct into eval_results.json — our
        // write must not destroy those keys.
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("eval_results.json");
        std::fs::write(
            &path,
            r#"{"vox_parse_rate": 0.99, "construct_coverage_pct": 42.0}"#,
        )
        .unwrap();

        let mut merged = read_json_object_or_empty(&path);
        merged.extend(aggregate_gate_producer_keys(&[entry(
            "agent_trace",
            true,
            true,
        )]));
        std::fs::write(
            &path,
            serde_json::to_string_pretty(&serde_json::Value::Object(merged)).unwrap(),
        )
        .unwrap();

        let v: serde_json::Value =
            serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
        assert_eq!(v["vox_parse_rate"], 0.99);
        assert_eq!(v["construct_coverage_pct"], 42.0);
    }

    #[test]
    fn eval_results_json_merge_leaves_real_rust_producer_values_untouched() {
        // Fix for review finding #2 (Task A3 follow-up): `vox corpus eval`
        // (compute_rust_spoke_metrics — real cargo build/clippy) may already
        // have written rust_compile_rate/clippy_clean_rate into
        // eval_results.json before eval-local runs (the natural pipeline
        // order is train -> corpus-eval -> eval-local). eval-local's merge
        // must never touch those two keys, no matter what its own results
        // contain — proven here by feeding it a rust_authoring row that
        // would previously (before the fix) have produced
        // rust_compile_rate=0.0, and confirming the real producer's 0.87/0.91
        // survive exactly.
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("eval_results.json");
        std::fs::write(
            &path,
            r#"{"rust_compile_rate": 0.87, "clippy_clean_rate": 0.91}"#,
        )
        .unwrap();

        let mut merged = read_json_object_or_empty(&path);
        merged.extend(aggregate_gate_producer_keys(&[entry(
            "rust_authoring",
            false,
            false,
        )]));
        std::fs::write(
            &path,
            serde_json::to_string_pretty(&serde_json::Value::Object(merged)).unwrap(),
        )
        .unwrap();

        let v: serde_json::Value =
            serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
        assert_eq!(
            v["rust_compile_rate"], 0.87,
            "real compiler-backed rust_compile_rate must survive eval-local's merge untouched"
        );
        assert_eq!(
            v["clippy_clean_rate"], 0.91,
            "real clippy-backed clippy_clean_rate must survive eval-local's merge untouched"
        );
    }

    #[test]
    fn eval_results_json_merge_leaves_real_agentic_producer_values_untouched() {
        // mens-end-to-end-completion fast-follow, agentic-key analogue of the
        // rust test above: `vox corpus eval` (compute_agentic_spoke_metrics —
        // real tool-registry-backed check) may already have written
        // tool_call_valid_json_rate/tool_name_exists_rate into
        // eval_results.json before eval-local runs. eval-local's merge must
        // never touch those two keys, no matter what its own results
        // contain — proven here by feeding it an agent_trace row that would
        // previously (before this fix) have produced
        // tool_call_valid_json_rate=0.0/tool_name_exists_rate=0.0, and
        // confirming the real producer's 0.93/0.88 survive exactly.
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("eval_results.json");
        std::fs::write(
            &path,
            r#"{"tool_call_valid_json_rate": 0.93, "tool_name_exists_rate": 0.88}"#,
        )
        .unwrap();

        let mut merged = read_json_object_or_empty(&path);
        merged.extend(aggregate_gate_producer_keys(&[entry(
            "agent_trace",
            false,
            false,
        )]));
        std::fs::write(
            &path,
            serde_json::to_string_pretty(&serde_json::Value::Object(merged)).unwrap(),
        )
        .unwrap();

        let v: serde_json::Value =
            serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
        assert_eq!(
            v["tool_call_valid_json_rate"], 0.93,
            "real corpus-backed tool_call_valid_json_rate must survive eval-local's merge untouched"
        );
        assert_eq!(
            v["tool_name_exists_rate"], 0.88,
            "real corpus-backed tool_name_exists_rate must survive eval-local's merge untouched"
        );
    }

    /// Fast-follow (Task -1A corpus-ceiling kill test): every task in
    /// `mens/data/heldout_bench/manifest.json` asks for exactly one
    /// top-level declaration, so `AstEvalReport::coverage_score()`
    /// (distinct construct kinds / 8) tops out at 1/8 = 0.125 for *any*
    /// correct single-declaration answer — below the old 0.20 anti-stub
    /// floor. This reproduces that with the manifest's own hand-authored,
    /// verified-correct answer for `workflow_fetch_save`.
    #[test]
    fn anti_stub_gate_accepts_correct_single_declaration_answer() {
        let answer = "workflow fetch_and_save(url: str) to str {\n    let data = http.get(url)\n    fs.write_file(\"output.txt\", data)\n    return data\n}";
        let dir = tempfile::tempdir().unwrap();
        let v = verify_completion(answer, dir.path(), "", "workflow_fetch_save", 0, &[]);

        let richness = v.checks["construct_richness_score"].as_f64().unwrap();
        assert!(
            (richness - 0.125).abs() < 1e-9,
            "a single top-level declaration can only reach 1/8 distinct \
             construct kinds; got {richness}"
        );
        assert!(
            v.anti_stub_pass,
            "a verified-correct single-declaration answer must pass the \
             anti-stub gate: {:?}",
            v.checks
        );
    }

    /// The per-answer fix above (`ANTI_STUB_MIN_CONSTRUCT_RICHNESS = 0.125`) is necessary but
    /// not sufficient: `construct_richness_mean` (the MEAN of this same score across a whole
    /// eval run) feeds a *separate* blocking gate read from `mens/config/eval-gates.yaml` by
    /// `check_run.rs`, which was never updated in the same fix and stayed at the old 0.20 floor
    /// — still structurally unpassable by a perfect single-declaration-per-task bench, by the
    /// identical argument. This asserts both real YAML policy files carry the corrected
    /// threshold, so the "fixed one, forgot the other" bug class can't silently recur.
    #[test]
    fn eval_gate_yaml_thresholds_match_anti_stub_min_construct_richness() {
        let config_dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../mens/config");
        for name in ["eval-gates.yaml", "eval-gates-post-train.yaml"] {
            let path = config_dir.join(name);
            let policy = crate::commands::mens::eval_gate::load_policy(&path)
                .unwrap_or_else(|e| panic!("failed to load {}: {e}", path.display()));
            assert_eq!(
                policy.anti_stub.min_construct_richness_mean, ANTI_STUB_MIN_CONSTRUCT_RICHNESS,
                "{name}'s anti_stub.min_construct_richness_mean must match \
                 ANTI_STUB_MIN_CONSTRUCT_RICHNESS in eval_local.rs — they gate the same \
                 per-answer construct-richness score (per-answer floor vs. run-mean floor) \
                 and must move together"
            );
        }
    }

    /// Acceptance test for the blocking-gate fix itself: a perfect run whose every answer is a
    /// correct single-declaration bench solution has `construct_richness_mean == 0.125` (the
    /// mean of identical per-answer scores). Confirm that value now clears the real
    /// `eval-gates.yaml` blocking threshold — reproducing the exact comparison
    /// `check_run.rs::check_run` performs, without needing a full training run directory.
    #[test]
    fn perfect_run_construct_richness_mean_clears_fixed_blocking_gate() {
        let construct_richness_mean = ANTI_STUB_MIN_CONSTRUCT_RICHNESS; // perfect single-decl run
        let config_dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../mens/config");
        let policy =
            crate::commands::mens::eval_gate::load_policy(&config_dir.join("eval-gates.yaml"))
                .expect("load eval-gates.yaml");
        assert!(
            construct_richness_mean >= policy.anti_stub.min_construct_richness_mean,
            "a perfect single-declaration bench run (mean={construct_richness_mean}) must clear \
             the blocking construct-richness-mean gate ({}), or every correct model is rejected",
            policy.anti_stub.min_construct_richness_mean
        );
    }

    /// Companion to the test above: a genuinely stubbed body for the same
    /// task must still fail the anti-stub gate after the fix — the
    /// construct-richness floor was never what caught this class of stub
    /// (a stub's `fn`/`workflow` kind scores identically to a correct
    /// answer's); `placeholder_marker_hits` is, and must keep working.
    #[test]
    fn anti_stub_gate_still_rejects_placeholder_stub_for_same_task() {
        let stub = "workflow fetch_and_save(url: str) to str {\n    // TODO: implement\n}";
        let dir = tempfile::tempdir().unwrap();
        let v = verify_completion(stub, dir.path(), "", "workflow_fetch_save", 0, &[]);

        assert!(
            !v.anti_stub_pass,
            "a TODO-stubbed body must still fail the anti-stub gate: {:?}",
            v.checks
        );
    }

    #[test]
    fn resolve_eval_model_hint_prefers_manifest_and_config_over_path() {
        let dir = tempfile::tempdir().unwrap();
        let q35 = dir.path().join("q35_run");
        std::fs::create_dir_all(&q35).unwrap();
        std::fs::write(
            q35.join("training_manifest.json"),
            r#"{"base_model":"Qwen/Qwen3.5-4B@851bf6e806efd8d0a36b00ddf55e13ccb7b8cd0a"}"#,
        )
        .unwrap();
        let hint35 = super::resolve_eval_model_hint(&q35).unwrap();
        assert!(!vox_eval::qwen_reasoning::model_uses_no_think_user_switch(
            Some(&hint35)
        ));

        let recombined = dir.path().join("recombined_full");
        std::fs::create_dir_all(&recombined).unwrap();
        std::fs::write(
            recombined.join("config.json"),
            r#"{"model_type":"qwen3_5_text","architectures":["Qwen3_5ForCausalLM"]}"#,
        )
        .unwrap();
        let hint_cfg = super::resolve_eval_model_hint(&recombined).unwrap();
        assert!(!vox_eval::qwen_reasoning::model_uses_no_think_user_switch(
            Some(&hint_cfg)
        ));

        let q30 = dir.path().join("q30_run");
        std::fs::create_dir_all(&q30).unwrap();
        std::fs::write(
            q30.join("training_manifest.json"),
            r#"{"base_model":"Qwen/Qwen3-0.6B@c1899de289a04d12100db370d81485cdf75e47ca"}"#,
        )
        .unwrap();
        let hint30 = super::resolve_eval_model_hint(&q30).unwrap();
        assert!(vox_eval::qwen_reasoning::model_uses_no_think_user_switch(
            Some(&hint30)
        ));
    }

    #[test]
    fn eval_failure_funnel_v1_mutually_exclusive_sum_to_n_all_stages() {
        let results = vec![
            // 1. passed
            serde_json::json!({
                "id": "t_pass",
                "c": 1,
                "samples": [{ "pass": true, "checks": { "non_empty": true, "parse_ok": true, "typecheck_ok": true, "anti_stub_pass": true, "pass_exec": true, "semantic_pass": true } }]
            }),
            // 2. truncated (hit max_tokens even if parse also fails)
            serde_json::json!({
                "id": "t_trunc",
                "c": 0,
                "samples": [{ "pass": false, "stop_reason": "max_tokens", "checks": { "non_empty": true, "parse_ok": false, "typecheck_ok": false, "anti_stub_pass": true } }]
            }),
            // 3. parse
            serde_json::json!({
                "id": "t_parse",
                "c": 0,
                "samples": [{ "pass": false, "stop_reason": "eos", "checks": { "non_empty": true, "parse_ok": false, "typecheck_ok": false, "anti_stub_pass": true } }]
            }),
            // 4. typecheck
            serde_json::json!({
                "id": "t_type",
                "c": 0,
                "samples": [{ "pass": false, "stop_reason": "eos", "checks": { "non_empty": true, "parse_ok": true, "typecheck_ok": false, "anti_stub_pass": true } }]
            }),
            // 5. anti_stub
            serde_json::json!({
                "id": "t_stub",
                "c": 0,
                "samples": [{ "pass": false, "checks": { "non_empty": true, "parse_ok": true, "typecheck_ok": true, "anti_stub_pass": false } }]
            }),
            // 6. signature (harness typecheck mismatch)
            serde_json::json!({
                "id": "t_sig",
                "c": 0,
                "samples": [{ "pass": false, "checks": { "non_empty": true, "parse_ok": true, "typecheck_ok": true, "anti_stub_pass": true, "harness_error": "harness typecheck failed (1 errors)", "pass_exec": false } }]
            }),
            // 7. runtime_panic (interpreter step limit / error)
            serde_json::json!({
                "id": "t_panic",
                "c": 0,
                "samples": [{ "pass": false, "checks": { "non_empty": true, "parse_ok": true, "typecheck_ok": true, "anti_stub_pass": true, "harness_error": "interpreter exceeded 100000 step limit", "pass_exec": false } }]
            }),
            // 8. assertion_failed
            serde_json::json!({
                "id": "t_assert",
                "c": 0,
                "samples": [{ "pass": false, "checks": { "non_empty": true, "parse_ok": true, "typecheck_ok": true, "anti_stub_pass": true, "harness_error": null, "pass_exec": false, "semantic_pass": true } }]
            }),
        ];
        let funnel = EvalFailureFunnelV1::from_results(&results);
        assert_eq!(funnel.total_items, 8);
        assert_eq!(funnel.passed, 1);
        assert_eq!(funnel.truncated, 1);
        assert_eq!(funnel.parse, 1);
        assert_eq!(funnel.typecheck, 1);
        assert_eq!(funnel.anti_stub, 1);
        assert_eq!(funnel.signature, 1);
        assert_eq!(funnel.runtime_panic, 1);
        assert_eq!(funnel.assertion_failed, 1);
        assert_eq!(funnel.sum_buckets(), funnel.total_items);
    }

    #[test]
    fn checkpoint_inputs_hash_is_unchanged_after_timing_and_funnel_additions() {
        use crate::commands::mens::item_checkpoint::hash_json;
        let model = serde_json::json!({ "snapshot": "/fixed/qwen3.5-4b" });
        let inputs = checkpoint_inputs(
            model.clone(),
            false,
            "manifest_hash_abc".to_string(),
            512,
            0.0,
            1,
            1337,
        );
        let expected = serde_json::json!({
            "scorer": "eval_local verify_completion v1",
            "prompt_protocol": crate::commands::mens::eval_local_prompt::HELDOUT_PROMPT_PROTOCOL,
            "model": model,
            "base_only": false,
            "bench_manifest_blake3": "manifest_hash_abc",
            "max_tokens": 512,
            "temperature": 0.0_f32,
            "samples": 1,
            "seed_base": 1337_u64,
        });
        assert_eq!(inputs, expected);
        assert_eq!(hash_json(&inputs), hash_json(&expected));
    }
}
