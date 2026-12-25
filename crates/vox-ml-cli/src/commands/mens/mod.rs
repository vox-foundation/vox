//! `vox mens` — the unified AI/ML command surface for Vox.
//!
//! All model training, serving, and corpus management lives here.
//! This is the canonical entry point; the deprecated top-level `vox train` remains
//! for Together / legacy native paths (see registry + `commands::ai::train`).
//!
//! ## Subcommands
//!
//! ```text
//! vox mens train       — Fine-tune: Candle QLoRA (default) or Burn LoRA (`--backend lora` deprecated)
//! vox mens serve      — Local: in-process server for a QLoRA run dir (requires `execution-api`); no standalone `vox-schola` binary exists.
//! vox mens corpus     — Training data pipeline (extract, validate, mix, eval…)
//! vox mens probe      — Detect GPU capabilities and print recommended LoRA training config
//! vox mens status     — Show training run status from the latest telemetry log
//! vox mens watch-telemetry — Periodic tail of train.err.log + JSONL (alias: `watch`)
//! vox mens eval-local — Evaluate a trained model against the heldout benchmark set
//! Oratio speech-to-text lives at **`vox oratio`** (top-level), not under `mens`.
//! ```

pub(crate) mod attempt;
#[cfg(feature = "gpu")]
pub(crate) mod baseline_from_compare;
/// Latency and throughput benchmarking for completions.
pub mod bench_completion;
pub(crate) mod canary;
#[cfg(feature = "cloud")]
pub mod cloud_estimate;
#[cfg(feature = "gpu")]
pub mod eval_collateral;
pub(crate) mod eval_gate;
pub(crate) mod eval_harness_suites;
#[cfg(feature = "gpu")]
mod eval_local;
mod eval_local_prompt;
pub(crate) mod eval_spoke;
pub(crate) mod eval_vuv_scorer;
#[cfg(feature = "quantize")]
pub mod export_mlx;
#[cfg(feature = "gpu")]
pub(crate) mod http_endpoint_infer;
#[cfg(feature = "gpu")]
pub(crate) mod item_checkpoint;
#[cfg(feature = "gpu")]
pub(crate) mod ladder_serve;
pub mod metrics;
#[cfg(feature = "gpu")]
pub mod models;
#[cfg(feature = "mens-base")]
mod pipeline;
/// Self-healing for the `mens-candle-cuda` runtime plugin (rebuild + reinstall
/// on a stale/missing/ABI-mismatched plugin before CUDA training).
#[cfg(feature = "gpu")]
pub mod plugin_heal;
/// Time to first token against a loopback serve endpoint (spike S1).
pub mod predict_bench;
/// Run a frozen prediction set against a loopback serve endpoint, score it, optionally record it.
pub mod predict_eval;
#[cfg(feature = "gpu")]
pub(crate) mod reasoning_compare;
#[cfg(all(test, not(feature = "gpu"), feature = "mens-base"))]
#[allow(dead_code)]
#[path = "reasoning_compare/detect.rs"]
mod reasoning_compare_detect;
#[cfg(feature = "gpu")]
pub(crate) mod reasoning_eval;
#[cfg(feature = "mens-base")]
pub(crate) mod training_selection;

pub mod hub;
pub mod parity_report;
pub mod preflight;

mod probe;
mod status;
mod system_prompt_template;
mod watch_telemetry;

mod populi;

#[cfg(test)]
mod v94_eval_corpus;

/// The frozen v11.8 suites are generated, not committed (`*.jsonl` is gitignored), so a clean
/// checkout or CI has none. Tests that read them call this first; it writes them once.
#[cfg(test)]
pub(crate) fn ensure_v118_suites() -> std::path::PathBuf {
    static ONCE: std::sync::Once = std::sync::Once::new();
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    ONCE.call_once(|| {
        let probe = root.join("mens/data/v118_powered/vuv_v2_powered_105.v1.jsonl");
        if !probe.exists() {
            vox_corpus::corpus::v118_powered_suites::write_and_verify_v118_powered_suites(&root)
                .expect("generate the v11.8 suites");
        }
    });
    root
}

#[cfg(feature = "gpu")]
pub use populi::{MensTokenizerCli, PopuliTrainBackendCli, TrainingDeploymentTargetCli};
pub use populi::{PipelineProgress, PipelineStage, PopuliAction, run};

#[cfg(all(test, feature = "gpu"))]
mod tests {
    include!("populi/gpu_tests_body.rs");
}
