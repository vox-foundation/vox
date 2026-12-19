//! Tail `vox mens` subcommands (eval-gate, bench, system prompt) — separate module for TOESTUB line budget.

use std::path::PathBuf;

use clap::Subcommand;

/// Eval-gate, completion bench, and system-prompt-template (flattened under [`PopuliAction`](super::PopuliAction)).
#[derive(Subcommand)]
pub enum PopuliMensTail {
    /// Check training/eval run against eval-gate policy thresholds.
    ///
    /// Reads mens/config/eval-gates.yaml and validates run artifacts.
    /// Exits 1 if any blocking gate fails.
    #[command(name = "eval-gate")]
    EvalGate {
        /// Run directory (manifest.json, metrics.jsonl, eval_results.json)
        #[arg(long, default_value = vox_scaling_policy::DEFAULT_MENS_RUNS_V1)]
        run_dir: PathBuf,
        /// Policy file (default: mens/config/eval-gates.yaml)
        #[arg(long)]
        policy: Option<PathBuf>,
        /// Run the 25-problem 5-spoke Mens before/after verification gate and write `mens_spoke_scorecard.json`.
        #[arg(long, default_value_t = false)]
        five_spokes: bool,
        /// Disable automatic Hugging Face Hub adapter publish when all blocking gates pass (`VOX_MENS_HF_SYNC=0` equivalent).
        #[arg(long, default_value_t = false)]
        no_hf_sync: bool,
        /// Gate only this spoke against its frozen base; never touches the root gate_receipt.json.
        #[arg(long, conflicts_with_all = ["policy", "five_spokes"])]
        spoke: Option<String>,
    },

    /// Evaluate a domain spoke (`agent_episodes`, `rust_bench`, `salvage`, `skill_dispatch`, `patch_edit`, `injection_resist`, `condense`) with
    /// crash-resumable per-item `.ckpt.jsonl` checkpointing and `suite_report.<spoke>.json` output.
    #[command(name = "eval-spoke")]
    EvalSpoke {
        /// Spoke or suite to evaluate (`agent_episodes`, `rust_bench`, `salvage`, `skill_dispatch`, `patch_edit`, `injection_resist`, `condense`, `rust`, `harness`, `tool-selection`, `argument-generation`).
        #[arg(long, alias = "suite")]
        spoke: String,
        /// Unadapted base model HF id or local snapshot directory.
        #[arg(long)]
        base_model: Option<String>,
        /// Trained adapter run directory (or safetensors path).
        #[arg(long)]
        adapter: Option<PathBuf>,
        /// Disable KV prefix caching during live inference.
        #[arg(long, default_value_t = false)]
        no_prefix_cache: bool,
        /// Resume from an existing `.ckpt.jsonl` sidecar next to `--out`.
        #[arg(long, default_value_t = false)]
        resume: bool,
        /// Output path for `suite_report.<spoke>.json` (default: `<adapter>/suite_report.<suite>.json`).
        #[arg(short = 'o', long)]
        out: Option<PathBuf>,
        /// Maximum generation tokens per turn/item.
        #[arg(long, default_value_t = 2048)]
        max_tokens: usize,
        /// Optional item limit for smoke runs.
        #[arg(long)]
        limit: Option<usize>,
        /// Deterministic episode/generation seed.
        #[arg(long, default_value_t = 42)]
        seed: u64,
        /// Optional local OpenAI-compatible HTTP endpoint base URL (e.g. `http://127.0.0.1:18080/v1`).
        #[arg(long)]
        endpoint: Option<String>,
        /// Model ID to send when `--endpoint` is set.
        #[arg(long)]
        endpoint_model: Option<String>,
        /// `vuv_v2_bench` items file to score instead of `mens/data/vuv_v2_bench/items.v1.jsonl`
        /// (e.g. the held-out `mens/data/vuv_v2_heldout/items.v1.jsonl`). Without `--out`,
        /// `vuv_v2_heldout` writes `suite_report.vuv_v2_heldout.json` and any other custom file
        /// writes `suite_report.vuv_v2_bench.<dir>.<stem>.json`, never overwriting the bench's own.
        #[arg(long)]
        vuv_items: Option<PathBuf>,
    },

    /// Capture a base-model BFCL baseline so the beat-base eval gate has a real
    /// point of comparison.
    ///
    /// Run the BFCL eval harness against the BASE model (no adapter) to produce
    /// `bfcl_results.json` in `--base-eval-dir`, then run this to write
    /// `baseline_report.json`. Without a captured baseline, beat-base silently
    /// skips.
    #[command(name = "baseline")]
    Baseline {
        /// Spoke identifier this baseline applies to (e.g. vox-lang, tool-selection).
        #[arg(long)]
        spoke: String,
        /// Directory containing the base-model `bfcl_results.json`.
        #[arg(long)]
        base_eval_dir: PathBuf,
        /// Output path for baseline_report.json
        /// (default: <base-eval-dir>/baseline_report.json).
        #[arg(long)]
        out: Option<PathBuf>,
    },

    /// Check for catastrophic forgetting against a static benchmark
    #[command(name = "eval-collateral-damage", visible_alias = "eval")]
    EvalCollateralDamage {
        /// Baseline score JSON path
        #[arg(long)]
        pre_score: PathBuf,
        /// Adapter path to evaluate
        #[arg(long, id = "post")]
        post_adapter: PathBuf,
        /// Fail-fast slice order (comma-separated). Default when omitted:
        /// `gsm8k_think,math500_think,vox_think` (stop at first failing slice).
        /// A subset is allowed for smoke tests; Hub-eligible pass still needs
        /// all three slices scored.
        #[arg(long, value_delimiter = ',')]
        fail_fast: Option<Vec<String>>,
        /// Score the full baseline suite without early exit (disables fail-fast).
        #[arg(long, default_value_t = false)]
        no_fail_fast: bool,
        /// Discard this run's per-item checkpoint instead of resuming from it
        #[arg(long)]
        force_restart: bool,
        /// Discard the base side's checkpoint generations as well (default: keep base)
        #[arg(long)]
        force_restart_base: bool,
    },

    /// Build collateral pre-score JSON from an `eval-reasoning-compare` report:
    /// six reasoning keys from a compared report, or the keys of the scored
    /// slices from a partial (`--slices`) one, which only `--fail-fast` accepts.
    #[command(name = "baseline-from-compare")]
    BaselineFromCompare {
        /// Compared reasoning_before_after.v1 report path
        #[arg(long)]
        compare: PathBuf,
        /// Write baseline JSON here (default: stdout)
        #[arg(short = 'o', long)]
        out: Option<PathBuf>,
    },

    /// Score a pinned base and its adapter on the hash-pinned reasoning slices; writes an absence record when either is not on disk. Not a serve-gate input.
    #[command(name = "eval-reasoning-compare")]
    EvalReasoningCompare {
        /// Base: a Qwen3 size name (resolved through gpu-specs `train_bases`) or `hf_id@<40-hex sha>`
        /// (default: the pinned Qwen/Qwen3-8B)
        #[arg(long)]
        base: Option<String>,
        /// Adapter run directory trained on that base
        #[arg(long)]
        adapter: Option<PathBuf>,
        /// Hugging Face hub cache root (default, hf-hub order: HF_HUB_CACHE, HUGGINGFACE_HUB_CACHE,
        /// HF_HOME/hub, XDG_CACHE_HOME/huggingface/hub, ~/.cache/huggingface/hub)
        #[arg(long)]
        hub_root: Option<PathBuf>,
        /// Directory holding the `<slice>/reasoning.jsonl` files
        #[arg(long, default_value = "mens/data")]
        bench_root: PathBuf,
        /// Report path (default: mens/runs/reasoning_compare/<size>-<rev12>.json)
        #[arg(long)]
        out: Option<PathBuf>,
        /// Score only these slices (comma-separated); the report is `partial`
        /// unless every slice is named. Generations are kept in the per-item
        /// checkpoint, so a later full run only generates the rest.
        #[arg(long, value_delimiter = ',')]
        slices: Option<Vec<String>>,
        /// Build the report from the per-item checkpoint only; never load a
        /// model. An item with no recorded generation leaves its slice not scored.
        #[arg(long)]
        merge_only: bool,
        /// Discard this run's per-item checkpoint instead of resuming from it
        #[arg(long)]
        force_restart: bool,
        /// Discard the base side's checkpoint generations as well (default: keep base)
        #[arg(long)]
        force_restart_base: bool,
        /// Run fast 3x32 Look 1..4 group-sequential McNemar screening (`screening_only: true`;
        /// full 3x128 fixed_n is still required for release `eval-gate`).
        #[arg(long)]
        sequential: bool,
    },

    /// Benchmark FIM completion server latency
    BenchCompletion {
        /// URL of the completions API Endpoint
        #[arg(long, default_value = "http://127.0.0.1:8080/v1/completions")]
        url: String,
        /// Number of benchmark iteration runs
        #[arg(short = 'c', long, default_value = "100")]
        count: usize,
        /// Number of initial warmup requests
        #[arg(short = 'w', long, default_value = "5")]
        warmup: usize,
    },

    /// Rank live cloud GPU offers for a training run and print the estimated bill.
    ///
    /// Read-only: resolves and ranks, never provisions. Requires VOX_VAST_API_KEY
    /// and/or VOX_RUNPOD_API_KEY for the rented rows; the local row needs neither.
    #[cfg(feature = "cloud")]
    #[command(name = "cloud-estimate")]
    CloudEstimate {
        /// Path to the model directory (read for layers / hidden / artifact bytes).
        #[arg(long)]
        model_dir: PathBuf,
        /// Provider to query: auto, vast, runpod, local.
        #[arg(long, default_value = "auto")]
        target: String,
        /// Refuse to list offers above this total run cost.
        #[arg(long, default_value_t = 100.0)]
        max_budget: f64,
        /// Micro-batch size (drives the memory-model prediction and the
        /// resolver's cost estimate). Matches `vox mens train`'s default.
        #[arg(long, default_value_t = 4)]
        batch_size: usize,
        /// Training sequence length. Matches `vox mens train`'s default.
        #[arg(long, default_value_t = 512)]
        seq_len: usize,
        /// Total number of training pairs (cost-estimate input only).
        #[arg(long, default_value_t = 5000)]
        num_samples: usize,
        /// Number of training epochs (cost-estimate input only).
        #[arg(long, default_value_t = 3)]
        epochs: usize,
    },

    /// Generate the canonical system prompt template for IDE integration (Cursor, Claude, etc.)
    #[command(name = "system-prompt-template")]
    SystemPromptTemplate {
        /// Optional: write the template to a file instead of stdout
        #[arg(short, long)]
        output: Option<PathBuf>,
        /// Optional: wrap in IDE-specific format: text (default), cursor, claude, copilot, or wind-pro (Windsurf)
        #[arg(long, default_value = "text")]
        format: String,
    },

    /// Copy the workspace release plugin dylib and update Plugin.toml artifacts-sha3 in the local plugins root.
    #[command(name = "sync-local-plugin")]
    SyncLocalPlugin {
        /// Plugin identifier (e.g. `mens-candle-metal`, `mens-candle-cuda`).
        #[arg(long, default_value = "mens-candle-metal")]
        plugin: String,
    },

    /// Canary-ladder gates for `scripts/mens-canary-pipeline.vox` (check, verify-g4, curve, three-seed, decide, record).
    #[command(subcommand)]
    Canary(crate::commands::mens::canary::CanaryAction),
    /// Show each adapter run's per-spoke gate state from its receipts (no GPU).
    #[command(name = "gate-status")]
    GateStatus(crate::commands::mens::eval_gate::gate_status::GateStatusArgs),

    /// Record a finished training run in the per-cell attempt ledger, or print each cell's n/3 status.
    #[command(name = "attempt")]
    Attempt(crate::commands::mens::attempt::AttemptArgs),

    /// Measure time to first token against a loopback `vox mens serve` endpoint and write a receipt.
    #[command(name = "predict-bench")]
    PredictBench(crate::commands::mens::predict_bench::PredictBenchArgs),

    /// Run a frozen prediction set against a loopback `vox mens serve` endpoint, score it with the pre-registered rule and optionally record the offline result the engine gate reads.
    #[command(name = "predict-eval")]
    PredictEval(crate::commands::mens::predict_eval::PredictEvalArgs),
}
