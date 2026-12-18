/// Top-level subcommand enum for `vox mens` (AI/ML surfaces).
#[derive(clap::Subcommand)]
#[allow(clippy::large_enum_variant)]
#[command(
    name = "mens",
    about = "Vox AI/ML: train, serve, and corpus management",
    long_about = include_str!("populi_mens_long_about.txt")
)]
pub enum PopuliAction {
    /// Corpus extract/validate/pairs/eval and optional `vox mens train` (dogfood pipeline).
    #[cfg(feature = "mens-base")]
    Pipeline {
        /// Directory for `train.jsonl` (default matches legacy PS1 `target/dogfood`).
        #[arg(long, default_value = vox_corpus::training::CANONICAL_TRAIN_DATA_DIR)]
        data_dir: PathBuf,
        /// Run outputs (eval JSON, train checkpoints).
        #[arg(long, default_value = vox_scaling_policy::DEFAULT_MENS_RUNS_V1)]
        output_dir: PathBuf,
        /// Stop after corpus eval (no train stage).
        #[arg(long, default_value_t = false)]
        skip_train: bool,
        /// Stricter eval gate env for the train stage (`VOX_EVAL_STRICT`, min pass rate).
        #[arg(long, default_value_t = false)]
        strict_gate: bool,
        /// Passed to `vox mens train --device` when training runs (default `best` in the pipeline runner).
        #[arg(long)]
        device: Option<String>,
        /// HuggingFace model repo override (e.g. Qwen/Qwen3.5-4B).
        #[arg(long)]
        model: Option<String>,
        /// Number of training epochs (default: 3).
        #[arg(long)]
        epochs: Option<usize>,
        /// Configuration preset override (e.g. qwen_4080_16g).
        #[arg(long)]
        preset: Option<String>,
        /// Comma-separated list of stages to run (e.g. "extract,validate,pairs").
        #[arg(long)]
        stages: Option<String>,
        /// Dry-run mode: show what would happen without modifying files or starting training.
        #[arg(long, default_value_t = false)]
        dry_run: bool,
        /// Enable curriculum learning: epoch-gated difficulty sampling.
        #[arg(long, default_value_t = false)]
        curriculum: bool,
        /// Domain profile name to target (e.g. rust-expert).
        #[arg(long)]
        profile: Option<String>,
    },

    /// Fine-tune: Burn LoRA (`--backend lora`) or Candle HF-embed adapter (`--backend qlora` + `--tokenizer hf`).
    #[cfg(feature = "gpu")]
    Train {
        /// HuggingFace model repo to fine-tune (e.g. Qwen/Qwen3.5-4B).
        /// When omitted on `--backend qlora`, defaults to VoxMens SSOT `DEFAULT_MODEL_ID`.
        /// When set, weights are downloaded natively via hf-hub before training.
        #[arg(long)]
        model: Option<String>,
        /// GPU backend: cpu, best, vulkan, dx12, or metal
        #[arg(long, default_value = "best")]
        device: String,
        /// Trainer: `qlora` = Candle qlora-rs NF4 (needs `--tokenizer hf`; `--model` optional—SSOT default when omitted; default backend); `lora` = Burn+wGPU + `--tokenizer vox` (deprecated).
        #[arg(long, value_enum, default_value_t = PopuliTrainBackendCli::Qlora)]
        backend: PopuliTrainBackendCli,
        /// Directory containing train.jsonl (produced by `vox mens corpus pairs`).
        /// Canonical path: target/dogfood (matches corpus merge output).
        #[arg(long, default_value = vox_corpus::training::CANONICAL_TRAIN_DATA_DIR)]
        data_dir: PathBuf,
        /// Where to save the trained adapter / checkpoint
        #[arg(long, default_value = "mens/runs/latest")]
        output_dir: PathBuf,
        /// LoRA rank (r). Higher = more expressiveness. Default: 16 (or auto-tuned)
        #[arg(long)]
        rank: Option<usize>,
        /// LoRA alpha scaling factor. Default: 32 (or r*2)
        #[arg(long)]
        alpha: Option<f32>,
        /// Maximum sequence length. When omitted, sized automatically from detected VRAM
        /// and model size (see `vox_populi::mens::tensor::memory_budget`) so it fits without
        /// OOM; pass an explicit value to override the VRAM-aware default.
        #[arg(long)]
        seq_len: Option<usize>,
        /// Batch size per step. Default: 4 (or auto-tuned)
        #[arg(long)]
        batch_size: Option<usize>,
        /// Gradient accumulation steps. Default: 4
        #[arg(long)]
        grad_accum: Option<usize>,
        /// Resume from a checkpoint directory
        #[arg(long)]
        resume: Option<PathBuf>,
        /// Number of epochs to train (default: 3)
        #[arg(long)]
        epochs: Option<usize>,
        /// Learning rate (default: 2e-4)
        #[arg(long)]
        lr: Option<f64>,
        /// Warmup steps (default: 100 or 10% of total)
        #[arg(long)]
        warmup: Option<usize>,
        /// Random seed for reproducibility (0 = random)
        #[arg(long, default_value = "42")]
        seed: u64,
        /// Minimum quality rating (1-5) to include. 0 = all. Default 3 matches mix.
        #[arg(long)]
        min_rating: Option<u8>,
        /// O029: Preset: tiny, safe, 4080 / qwen_4080_16g, a100, mobile_edge (implies `--deployment-target mobile_edge`), or auto.
        #[arg(long)]
        preset: Option<String>,
        /// Domain profile name to apply (loads from mens/config/domain-profiles.yaml)
        #[arg(long)]
        domain: Option<String>,
        /// Train for workstation (default) or mobile edge export (requires `--device cpu`; see mobile-edge-ai SSOT).
        #[arg(long, value_enum, default_value_t = TrainingDeploymentTargetCli::Workstation)]
        deployment_target: TrainingDeploymentTargetCli,
        /// Process priority: low (BELOW_NORMAL/nice 10) or normal. Default: normal. Use low when training while browsing.
        #[arg(long, default_value = "normal")]
        process_priority: String,
        /// Cap VRAM usage at this fraction (0.0–1.0). E.g. 0.8 = 80%. Unset = adaptive 85%. Use with --process-priority low for background training.
        #[arg(long)]
        vram_limit_fraction: Option<f32>,
        /// Convenience: implies --process-priority low and --vram-limit-fraction 0.8 for training while browsing.
        #[arg(long)]
        background: bool,
        /// Run training in background and write all output to this directory (e.g. mens/runs/logs or a temp path).
        /// Creates `train_<timestamp>.log`. Use to avoid IDE timeouts; tail the log to monitor progress.
        #[arg(long)]
        log_dir: Option<PathBuf>,
        /// Dual-mode adapter tag. Sets the output directory suffix (e.g. "target" → runs/lora-target/).
        /// Use "target" for Vox app-code mode, "meta" for codebase reasoning mode.
        /// When set, automatically applies a matching context filter unless --context-filter is also specified.
        #[arg(long)]
        adapter_tag: Option<String>,
        /// Filter training records by context field. One of: target, meta, both.
        /// Records tagged "both" always pass any filter. Defaults to the adapter_tag if set.
        #[arg(long)]
        context_filter: Option<String>,
        /// Tokenizer mode: `hf` for Hugging Face `tokenizer.json` (default; native qlora preflight). `vox` for corpus JSONL (Burn LoRA).
        #[arg(long, value_enum, default_value_t = MensTokenizerCli::Hf)]
        tokenizer: MensTokenizerCli,
        /// Disable qlora-rs double quantization of NF4 scales (default: double quant **on** for smaller VRAM).
        #[arg(long)]
        qlora_no_double_quant: bool,
        /// Candle QLoRA: strict preflight for full-graph training (requires expected projection/block tensors in safetensors).
        /// On `--device cuda`, this defaults to **on** unless `--qlora-allow-partial-proxy-stack` is set.
        #[arg(long)]
        qlora_require_full_proxy_stack: bool,
        /// Candle QLoRA: opt out of the CUDA default full proxy-stack preflight (partial / experimental graphs only).
        #[arg(long, default_value_t = false)]
        qlora_allow_partial_proxy_stack: bool,
        /// Candle QLoRA: reserved/deferred flag for LM-head-only mode; currently rejected by trainer (full graph only).
        #[arg(long)]
        qlora_lm_head_only: bool,
        /// Candle QLoRA: abort an epoch if skipped pairs / pair visits exceed this rate (0.0–1.0).
        #[arg(long)]
        qlora_max_skip_rate: Option<f32>,
        /// Candle QLoRA: reserved/deferred partial-depth flag; values below model depth are currently rejected by trainer.
        #[arg(long)]
        qlora_proxy_max_layers: Option<usize>,
        /// Candle QLoRA: restrict next-token CE to the last **K** positions of each row (still masked to the
        /// assistant turn). Default 0 = supervise the whole assistant response. Capped by effective `--seq-len` and 64.
        #[arg(long, default_value_t = 0)]
        qlora_ce_last_k: usize,
        /// Steps between mid-epoch checkpoints. Saves adapter and resume state to `--output-dir/checkpoint_state.json`. Default: 500.
        #[arg(long, default_value = "500")]
        checkpoint_every: Option<usize>,
        /// Fraction (0.0–1.0) of training pairs held out for mid-epoch validation. Default 0.05.
        #[arg(long, default_value_t = 0.05)]
        validation_split_ratio: f64,
        /// Ignore existing resume state and force a fresh run from step 0.
        #[arg(long)]
        force_restart: bool,
        /// Activation/gradient checkpointing: recompute each layer-segment's forward during
        /// backward so only ~1 segment's activations are retained, bounding the single-backward
        /// VRAM peak. Trades ~1 extra forward for a much lower peak — required for 3B QLoRA on
        /// a 16GB GPU. Default off (1.5B fits without it). Segment count via `VOX_MENS_GC_SEGMENTS`.
        #[arg(long, default_value_t = false)]
        gradient_checkpointing: bool,
        /// Disable automatic rebuild/reinstall of the `mens-candle-cuda` plugin when it is
        /// missing, stale, or ABI-mismatched. By default `--device cuda` self-heals the plugin
        /// before training (also disableable via `VOX_MENS_NO_AUTO_HEAL=1`).
        #[cfg(feature = "gpu")]
        #[arg(long, default_value_t = false)]
        no_auto_heal: bool,
        /// Require accelerator execution. Fails if selected runtime resolves to CPU.
        #[arg(long, default_value_t = false)]
        require_gpu: bool,
        /// Allow CPU fallback when `--device best` cannot initialize CUDA/Metal.
        #[arg(long, default_value_t = true)]
        allow_cpu_fallback: bool,
        /// Enable curriculum learning: epoch-gated difficulty sampling (Candle QLoRA).
        #[arg(long, default_value_t = false)]
        curriculum: bool,
        /// Experimental optimizer lane (guarded by VOX_MENS_EXPERIMENTAL_OPTIMIZER when non-off).
        #[arg(long, value_enum, default_value_t = OptimizerExperimentModeCli::Off)]
        optimizer_experiment_mode: OptimizerExperimentModeCli,
        /// How to refresh training inputs before the trainer runs (`strict` = abort on refresh failures; reproducible full corpus path). Use `auto-refresh` for lenient legacy behavior.
        #[cfg(feature = "gpu")]
        #[arg(long, value_enum, default_value_t = TrainDataModeCli::Strict)]
        data_mode: TrainDataModeCli,
        /// Use existing `train.jsonl` in `--data-dir` only; skip mix-driven refresh (`VOX_TRAIN_SKIP_CORPUS_MIX`). For dev/tests — default off for a full corpus pipeline when stale.
        #[cfg(feature = "gpu")]
        #[arg(long, default_value_t = false)]
        fast_corpus: bool,
        /// Resolve the run (size pick, preset, corpus, contamination) and print it, then exit
        /// before downloading or training. Add --json for one JSON object on stdout.
        #[cfg(feature = "gpu")]
        #[arg(long, default_value_t = false, conflicts_with_all = ["background", "log_dir"])]
        plan_only: bool,
        /// Provenance: coarse family label for upstream lineage (e.g. `kimi-k2.5`, `qwen2.5`).
        #[arg(long)]
        base_model_family: Option<String>,
        /// Provenance: explicit upstream model id used as initialization source.
        #[arg(long)]
        upstream_model_id: Option<String>,
        /// Provenance: license class for downstream attribution/compliance policy.
        #[arg(long)]
        license_class: Option<String>,
        /// Provenance: mark downstream artifact publication as attribution-required.
        #[arg(long, default_value_t = false)]
        attribution_required: bool,
        /// Enable trajectory-aware weighting for tool/failure rows.
        #[arg(long, default_value_t = false)]
        trajectory_weighting_enabled: bool,
        /// Multiplier for tool-trace/trajectory categories.
        #[arg(long, default_value_t = 1.1)]
        trajectory_tool_trace_boost: f32,
        /// Multiplier for failure/error categories.
        #[arg(long, default_value_t = 1.15)]
        trajectory_failure_category_boost: f32,
        /// Minimum rating (1-5) to apply quality boost.
        #[arg(long)]
        trajectory_quality_floor: Option<u8>,
        /// Multiplier for rows that meet `--trajectory-quality-floor`.
        #[arg(long, default_value_t = 1.05)]
        trajectory_quality_boost: f32,

        /// Cloud provider (auto, vast, runpod, local)
        #[arg(long, default_value = "local")]
        cloud: String,
        /// Max budget USD
        #[arg(long)]
        max_budget: Option<f64>,
        /// Training data on HF Hub
        #[arg(long)]
        train_data_hf: Option<String>,
        /// HF Hub repo to upload the trained adapter
        #[arg(long)]
        adapter_upload_hf: Option<String>,
        /// Hard cap on run time in seconds. Cloud: the job's limit. Local Metal: training stops
        /// at the first optimizer step after this many seconds of training (model load excluded)
        /// and writes the adapter with `capped: true` in run_summary.json.
        #[arg(long)]
        max_runtime_secs: Option<u64>,
        /// Transition cloud deployments to long-lived mesh nodes after training.
        #[arg(long, default_value_t = false)]
        persistent: bool,
        /// Disable automatic Hugging Face Hub adapter publish after gated training (`VOX_MENS_HF_SYNC=0` equivalent).
        #[arg(long, default_value_t = false)]
        no_hf_sync: bool,
        /// Exclude `lm_head` from trainable LoRA adapters (protects tied-embedding representations).
        #[arg(long, default_value_t = false)]
        lora_exclude_lm_head: bool,
        /// Enable rank-stabilized LoRA (`rsLoRA`: `alpha / sqrt(rank)` scaling).
        #[arg(long, default_value_t = false)]
        use_rslora: bool,
        /// Normalize backward loss by supervised token count across each `grad_accum` window.
        #[arg(long, default_value_t = false)]
        token_normalized_grad_accum: bool,
        /// Enable document-masked sequence packing with per-document RoPE position reset.
        #[arg(long, default_value_t = false)]
        sequence_packing: bool,
        /// Monolithic ORPO odds-ratio loss weight `lambda` (default off: 0.0).
        #[arg(long)]
        orpo_lambda: Option<f64>,
        /// Clamped Schulman `k3` reverse-KL anchor weight `beta` against frozen NF4 base (default off: 0.0).
        #[arg(long)]
        kl_beta: Option<f64>,
        /// Reference-anchored DPO/RPO margin scale `beta` replacing ORPO log-odds when `> 0.0` (requires `--orpo-lambda > 0`).
        #[arg(long)]
        dpo_beta: Option<f64>,
        /// QDoRA: trainable per-output magnitude over the LoRA direction (needs `--lora-dropout` 0.05..=0.10; Candle QLoRA only).
        #[arg(long, default_value_t = false)]
        use_dora: bool,
        /// Dropout on the LoRA branch input (default off; incompatible with gradient checkpointing).
        #[arg(long)]
        lora_dropout: Option<f64>,
        /// OSFT consolidation: trainable share of each weight's rank, applied when the adapter is merged (exclusive with `--use-dora`).
        #[arg(long)]
        osft_unfreeze_rank_ratio: Option<f64>,
        /// Three CANARY-03 challenger pass rates in percentage points; a spread above 7.7 pp switches the run to QDoRA.
        #[arg(long, value_delimiter = ',', num_args = 3)]
        qdora_seed_pass_rates: Option<Vec<f64>>,
        /// RLVR reward hook (e.g. `cargo_build`); refused unless `--sft-receipt` points at a passing SFT canary receipt.
        #[arg(long)]
        reward_hook: Option<String>,
        /// `canary_receipt.json` of the finished SFT run (`vox mens canary receipt`); required with `--reward-hook`.
        #[arg(long)]
        sft_receipt: Option<PathBuf>,
    },

    #[cfg(not(feature = "gpu"))]
    #[command(name = "train")]
    TrainStub {
        #[arg(allow_hyphen_values = true, trailing_var_arg = true)]
        _args: Vec<String>,
    },

    /// Dogfood training alias. A zero-config command to execute the canonical Qwen QLoRA training pipeline.
    #[cfg(feature = "gpu")]
    Dogfood {
        /// Where to save checkpoints
        #[arg(long, default_value = vox_scaling_policy::DEFAULT_MENS_RUNS_V1)]
        output_dir: PathBuf,
        /// Steps between mid-epoch checkpoints. Saves adapter and resume state to `--output-dir/checkpoint_state.json`.
        #[arg(long, default_value_t = 500)]
        checkpoint_every: usize,
        /// Ignore existing resume state and force a fresh run from step 0.
        #[arg(long)]
        force_restart: bool,
    },

    #[cfg(not(feature = "gpu"))]
    #[command(name = "dogfood")]
    DogfoodStub {
        #[arg(allow_hyphen_values = true, trailing_var_arg = true)]
        _args: Vec<String>,
    },

    /// Retired: UV/Python quantized training path removed; dispatch prints migration guidance.
    /// Use native **`vox mens train`** (QLoRA) or follow docs for your GPU setup.
    TrainUv {
        /// HuggingFace model ID (e.g. Qwen/Qwen3.5-4B)
        #[arg(long)]
        model: Option<String>,
        /// Directory containing train.jsonl
        #[arg(long, default_value = vox_corpus::training::CANONICAL_TRAIN_DATA_DIR)]
        data_dir: PathBuf,
        /// Where to write run_manifest.json, metrics.jsonl
        #[arg(long, default_value = vox_scaling_policy::DEFAULT_MENS_RUNS_UV_OUTPUT)]
        output_dir: PathBuf,
        /// LoRA rank (default 16)
        #[arg(long)]
        rank: Option<usize>,
        /// LoRA alpha (default 32)
        #[arg(long)]
        alpha: Option<f32>,
        /// Number of epochs (default 3)
        #[arg(long)]
        epochs: Option<usize>,
    },

    /// Serve a trained Mens checkpoint via HTTP (OpenAI-compatible API)
    #[cfg(feature = "gpu")]
    Serve {
        /// Path to model checkpoint (.safetensors from `vox mens train`). Required for local.
        #[arg(long)]
        model: Option<PathBuf>,
        /// HTTP port to listen on
        #[arg(long, default_value_t = crate::commands::ai::inference_defaults::DEFAULT_INFERENCE_PORT)]
        port: u16,
        /// Host to bind (use 0.0.0.0 for network access)
        #[arg(long, default_value = crate::commands::ai::inference_defaults::DEFAULT_INFERENCE_HOST)]
        host: String,
        /// Maximum tokens to generate per request
        #[arg(
            long,
            default_value_t = crate::commands::ai::inference_defaults::DEFAULT_INFERENCE_MAX_TOKENS
        )]
        max_tokens: usize,
        /// Sampling temperature (0.0 = greedy, 1.0 = random)
        #[arg(
            long,
            default_value_t = crate::commands::ai::inference_defaults::DEFAULT_INFERENCE_TEMPERATURE
        )]
        temperature: f32,

        /// Cloud provider (auto, vast, runpod, local)
        #[arg(long, default_value = "local")]
        cloud: String,
        /// Max budget USD
        #[arg(long)]
        max_budget: Option<f64>,
        /// HF Hub model to pull and serve (required for cloud)
        #[arg(long)]
        model_hf: Option<String>,
        /// Absolute hard cap for runtime in seconds
        #[arg(long)]
        max_runtime_secs: Option<u64>,
        /// Transition cloud deployments to long-lived mesh nodes.
        #[arg(long, default_value_t = false)]
        persistent: bool,
        /// External engine to launch instead of the built-in server: `vllm` or `omlx`.
        /// `--model-hf` names the model; hub policy (LoRA slots/rank, oMLX Metal gate) is enforced first.
        #[arg(long)]
        engine: Option<String>,
        /// vLLM only: opt in to fp8 KV cache (enable only after the eval gate passes on this model).
        #[arg(long, default_value_t = false)]
        kv_cache_fp8: bool,
        /// oMLX only: Metal training is running; refuses to start (single Metal GPU mutex).
        #[arg(long, default_value_t = false)]
        training_active: bool,
        /// With `--engine vllm`: constrain decoding. `none` (default) or `vox` (full-module GBNF).
        #[arg(long, default_value = "none")]
        grammar: String,
        /// With `--engine vllm`: JSON Schema file to constrain output to (overrides `--grammar`).
        #[arg(long)]
        grammar_schema: Option<std::path::PathBuf>,
        /// Grammar engine pin, e.g. `llama.cpp>55abc39` (default: `vllm>=<VOX_VLLM_VERSION>`); must be CVE-2026-2069 safe.
        #[arg(long)]
        grammar_engine_pin: Option<String>,
        /// With `--engine vllm`: JSON `AloraLatePromptConfig` enabling aLoRA KV prefix sharing
        /// (needs vLLM >= 0.35.0, >= 2 promoted spokes, rank >= 16). Validated before launch.
        #[arg(long)]
        alora_config: Option<std::path::PathBuf>,
    },

    /// Send one aLoRA late-prompted request per spoke to a running vLLM, sharing the prefix KV cache.
    #[cfg(feature = "gpu")]
    AloraDispatch {
        /// vLLM base URL.
        #[arg(long, default_value = "http://127.0.0.1:8000")]
        base_url: String,
        /// JSON `AloraLatePromptConfig` (same file as `serve --alora-config`).
        #[arg(long)]
        alora_config: std::path::PathBuf,
        /// Shared system prompt (the prefix whose KV blocks are shared).
        #[arg(long)]
        system: String,
        /// Invocation trigger appended after the shared prefix.
        #[arg(long)]
        trigger: String,
        /// Spoke adapter names, comma separated.
        #[arg(long, value_delimiter = ',', required = true)]
        spokes: Vec<String>,
    },

    #[cfg(not(feature = "gpu"))]
    #[command(name = "serve")]
    ServeStub {
        #[arg(allow_hyphen_values = true, trailing_var_arg = true)]
        _args: Vec<String>,
    },

    /// Training data pipeline: extract, validate, mix, eval, audit…
    #[command(subcommand)]
    Corpus(CorpusAction),

    /// Detect GPU capabilities and print recommended LoRA training configuration
    Probe {
        /// Show detailed hardware metadata and recommended hyperparameter presets.
        #[arg(long, short = 'd')]
        detailed: bool,
        /// HF Hub model to check with `--detailed`: the dry run of `vox mens
        /// train --model <repo>` — downloads (or reuses the cached) model
        /// and reports the real `sweep`/`plan_for` fit verdict against this
        /// host's actual memory budget, instead of a VRAM-only estimate.
        #[arg(long)]
        model: Option<String>,
        /// Report this host's real accelerator memory budget (working-set /
        /// max single-allocation bytes) as a calibration measurement — the
        /// fix named by an "uncalibrated lane" error from `vox mens train`.
        #[arg(long)]
        measure: bool,
        /// Sweep batch sizes at a fixed --seq-len and print the largest one
        /// that fits this host's real memory budget for --model-dir, using
        /// the same `plan_for`/`sweep` memory model `vox mens train` uses.
        #[arg(long)]
        sweep: bool,
        /// Local model directory (config.json + *.safetensors) to size for
        /// `--sweep`.
        #[arg(long)]
        model_dir: Option<PathBuf>,
        /// Fixed sequence length to sweep batch sizes at.
        #[arg(long, default_value_t = 512)]
        seq_len: u64,
        /// Enable the gradient-checkpointing calibration cell for --sweep.
        #[arg(long)]
        gradient_checkpointing: bool,
    },

    /// Show training run status or BYOK quota usage
    Status {
        /// Path to telemetry JSONL (default: mens/runs/latest/telemetry.jsonl)
        #[arg(long)]
        run_dir: Option<PathBuf>,
        /// Show BYOK quota usage vs limits (Wave 2)
        #[arg(long, default_value = "false")]
        quotas: bool,
        /// Show current agent/orchestrator inference configuration (Wave 7)
        #[arg(long, default_value = "false")]
        config: bool,
        /// Show cloud GPU dispatch summary and accrued cost.
        #[arg(long, default_value = "false")]
        cloud: bool,
        /// Query MENS intelligence metrics from the Arca database.
        #[arg(long, default_value = "false")]
        db: bool,
    },

    /// Tail `train.err.log` + training JSONL telemetry (periodic summary; default poll 3s).
    #[command(name = "watch-telemetry", visible_alias = "watch")]
    WatchTelemetry {
        /// Training telemetry JSONL path (`"event":"train"` lines).
        #[arg(long, default_value = "target/dogfood/telemetry.jsonl")]
        telemetry: std::path::PathBuf,
        /// Engine stderr log path (build + runtime banners).
        #[arg(long, default_value = "target/dogfood/train.err.log")]
        err_log: std::path::PathBuf,
        /// Poll interval in milliseconds.
        #[arg(long, default_value_t = 3000)]
        interval_ms: u64,
    },

    #[cfg(feature = "gpu")]
    /// List all trained models in the local registry
    Models,

    /// Two-step MLX export: dequantize+fuse to fp16, then 4-bit (group 64) convert. Refuses mxfp4/Q3.
    #[cfg(feature = "quantize")]
    #[command(name = "export-mlx")]
    ExportMlx(crate::commands::mens::export_mlx::ExportMlxArgs),

    /// Merge a DoRA adapter into base weights (same output as `merge-qlora`; refuses non-DoRA adapters).
    /// Serving refuses unmerged DoRA adapters; run this first and serve the merged weights.
    #[cfg(feature = "gpu")]
    #[command(name = "merge-dora")]
    MergeDora {
        /// Base model safetensors shard path (repeat `--base-shard` for each file).
        #[arg(long = "base-shard", required = true)]
        base_shard: Vec<PathBuf>,
        /// `candle_qlora_adapter.safetensors` from a `--use-dora` training run.
        #[arg(long, required = true)]
        adapter: PathBuf,
        /// `adapter_manifest.json` of that run.
        #[arg(long, required = true)]
        meta: PathBuf,
        /// Output safetensors path (merged keys only).
        #[arg(long, required = true)]
        output: PathBuf,
    },

    /// Dense OSFT consolidation of one linear weight: trains `--tensor` on `x`/`y` data while
    /// the top singular directions stay frozen.
    #[cfg(feature = "gpu")]
    #[command(name = "osft-consolidate")]
    OsftConsolidate {
        /// Safetensors file holding the weight (`[out, in]`).
        #[arg(long, required = true)]
        weights: PathBuf,
        /// Tensor name inside `--weights`.
        #[arg(long, required = true)]
        tensor: String,
        /// Safetensors file with `x` (`[n, in]`) and `y` (`[n, out]`).
        #[arg(long, required = true)]
        data: PathBuf,
        /// Trainable share of the weight's rank, in (0, 1].
        #[arg(long, default_value_t = 0.25)]
        unfreeze_rank_ratio: f64,
        #[arg(long, default_value_t = 200)]
        steps: usize,
        #[arg(long, default_value_t = 0.01)]
        lr: f64,
        /// Output safetensors path (all tensors, consolidated one replaced).
        #[arg(long, required = true)]
        output: PathBuf,
    },

    /// Merge Candle QLoRA adapter v2 (`candle_qlora_adapter*.safetensors`) into base f32 weights (writes merged keys only).
    /// Canonical: `merge-qlora`. Alias: `merge-adapter` (same flags).
    #[cfg(feature = "gpu")]
    #[command(name = "merge-qlora", visible_alias = "merge-adapter")]
    MergeQlora {
        /// Base model safetensors shard path (repeat `--base-shard` for each file).
        #[arg(long = "base-shard", required = true)]
        base_shard: Vec<PathBuf>,
        /// `candle_qlora_adapter.safetensors` from a qlora-rs training run.
        #[arg(long, required = true)]
        adapter: PathBuf,
        /// `candle_qlora_adapter_meta.json` (format v2).
        #[arg(long, required = true)]
        meta: PathBuf,
        /// Output safetensors path (subset of merged keys).
        #[arg(long, required = true)]
        output: PathBuf,
        /// After merging, recombine over base and quantize to this mixture
        /// (q4_k_m|q5_k_m|q6_k|q8_0). Writes a quantized artifact next to --output.
        #[arg(long)]
        quantize: Option<String>,
        /// Keep `recombined_full/` (merged SafeTensors + config + tokenizer +
        /// Modelfile) so `ollama create -q q4_K_M <name> -f Modelfile` can
        /// consume it. Without this the directory is deleted after quantizing.
        #[arg(long, default_value_t = false)]
        keep_merged: bool,
        /// Write a quantized GGUF here via llama.cpp. Required for Qwen3
        /// bases, which `ollama create` refuses. Implies --keep-merged.
        #[arg(long)]
        gguf_out: Option<PathBuf>,
        /// Path to a cloned and built llama.cpp checkout (provides
        /// convert_hf_to_gguf.py and llama-quantize). Required with
        /// --gguf-out. A flag rather than an env var: the checkout is a
        /// per-invocation input, and a new VOX_* var would need rows in
        /// registry.v1.yaml, env-vars.v1.yaml and config-registry-baseline.txt
        /// plus bumps to two exact-count config gates.
        #[arg(long, requires = "gguf_out")]
        llama_cpp: Option<PathBuf>,
        /// Provenance override: license class for the Ollama Modelfile's `LICENSE`
        /// block (only consulted with `--keep-merged`). Overrides the base model's
        /// resolved `license:` entry in `mens/config/gpu-specs.yaml`; required when
        /// the base has no such entry (hard error otherwise, never a silent default).
        #[arg(long)]
        license_class: Option<String>,
    },

    /// Export merged safetensors weights to GGUF (not yet implemented).
    ///
    /// Prerequisite: run `vox mens merge-qlora` to produce merged `.safetensors`
    /// first. `merge-qlora` is only available in GPU-enabled builds (`--features
    /// gpu`, or the `gpu` distribution bundle) — it does not appear in a
    /// non-GPU build's `vox mens --help`.
    #[command(name = "export-gguf")]
    ExportGguf {
        /// Merged safetensors path (output of `merge-qlora`).
        #[arg(long, required = true)]
        input: PathBuf,
        /// Destination `.gguf` path.
        #[arg(long, required = true)]
        output: PathBuf,
    },

    /// AI-powered code generation from a natural language prompt
    #[cfg(feature = "mens-dei")]
    Generate {
        /// Natural language prompt
        prompt: String,
        /// Path to write the generated code
        #[arg(short = 'o', long)]
        output: Option<std::path::PathBuf>,
        /// Skip syntactic validation of the output
        #[arg(long, default_value = "false")]
        no_validate: bool,
        /// Custom inference server URL
        #[arg(long)]
        server_url: Option<String>,
        /// Max retries on network failure
        #[arg(long)]
        max_retries: Option<u32>,
        /// P015: Output mode (strict_json, jsonl_records, tool_args_json) for constrained decoding
        #[arg(long)]
        output_mode: Option<String>,
        /// P016: JSON schema path for post-generation validation (requires output_mode)
        #[arg(long)]
        schema: Option<std::path::PathBuf>,
        /// Context assembly mode: minimal | repo-aware | schema-only | graph-aware | full
        #[arg(long, default_value = "minimal")]
        context_mode: String,
        /// Conversation ID for graph-aware context (pulls versions/edges from Codex)
        #[arg(long)]
        conversation_id: Option<i64>,
        /// Track job in Codex task_jobs (queue-aware, sync execution). Fallback to direct when Codex unavailable.
        #[arg(long, default_value = "false")]
        queue: bool,
        /// Execution mode: efficient | fast | verbose | precision
        #[arg(long)]
        mode: Option<String>,
    },

    /// AI-powered code review for one or more paths
    #[cfg(feature = "mens-dei")]
    Review {
        /// Path(s) to files or directories to review
        #[arg(default_value = ".")]
        targets: Vec<std::path::PathBuf>,
        /// LLM model override
        #[arg(long)]
        model: Option<String>,
        /// Output format (text, json, markdown)
        #[arg(long)]
        format: Option<String>,
        /// Minimum severity to report
        #[arg(long)]
        severity: Option<String>,
        /// Restrict to free providers
        #[arg(long, default_value = "false")]
        free_only: bool,
        /// Review the current git diff only
        #[arg(long, default_value = "false")]
        diff: bool,
        /// CI mode: exit non-zero on issues
        #[arg(long, default_value = "false")]
        ci: bool,
        /// Add review as PR comments (GitHub)
        #[arg(long, default_value = "false")]
        pr_comment: bool,
        /// Git base ref for diff-based review
        #[arg(long)]
        diff_base: Option<String>,
        /// Execution mode profile
        #[arg(long)]
        mode: Option<String>,
    },

    /// Inspect and run Vox workflow definitions
    #[cfg(feature = "mens-dei")]
    #[command(subcommand)]
    Workflow(vox_cli_core::cli_actions::WorkflowAction),

    /// AI-powered code check for potential bugs or anti-patterns (alias: verify)
    #[cfg(feature = "mens-dei")]
    #[command(alias = "verify")]
    Check {
        /// File to check
        #[arg(required = true)]
        file: std::path::PathBuf,
    },

    /// Attempt to automatically fix compiler errors using AI
    #[cfg(feature = "mens-dei")]
    Fix {
        /// File to fix
        #[arg(required = true)]
        file: std::path::PathBuf,
        /// Optional: specific compiler errors to fix (omit to re-run check)
        #[arg(long)]
        errors: Option<String>,
    },

    /// Evaluate a trained model checkpoint against the heldout benchmark set.
    ///
    /// Runs inference on each sample in the benchmark directory and reports
    /// per-sample completion quality and pass rates by category.
    #[cfg(feature = "gpu")]
    #[command(name = "eval-local")]
    EvalLocal {
        /// Path to model checkpoint (.safetensors from `vox mens train`).
        /// Exactly one of `--model`/`--base` is required.
        #[arg(long)]
        model: Option<PathBuf>,
        /// Path to a base-model snapshot directory (no adapter present) —
        /// produces the baseline side of a pass@k/BFCL candidate-vs-base
        /// comparison. Exactly one of `--model`/`--base` is required.
        #[arg(long)]
        base: Option<PathBuf>,
        /// Path to heldout benchmark directory (default: mens/data/heldout_bench)
        #[arg(long, default_value = "mens/data/heldout_bench")]
        bench: PathBuf,
        /// Maximum tokens to generate per sample (fits the longest held-out
        /// reference answer about 3x over)
        #[arg(long, default_value_t = crate::commands::mens::eval_local_prompt::HELDOUT_MAX_TOKENS)]
        max_tokens: usize,
        /// Sampling temperature (0.0 = greedy)
        #[arg(long, default_value = "0.0")]
        temperature: f32,
        /// Samples drawn per benchmark item (n). All n are always drawn; pass@k
        /// uses the unbiased estimator.
        #[arg(long, default_value = "1")]
        samples: usize,
        /// k for pass@k; must satisfy 1 <= k <= --samples
        #[arg(long, default_value = "1")]
        k: usize,
        /// Base RNG seed for sampled generations (used when temperature > 0)
        #[arg(long, default_value = "1337")]
        seed_base: u64,
        /// Output JSON results to this path; generations are checkpointed
        /// beside it (`<output>.ckpt.jsonl`) and a rerun resumes from there
        #[arg(short = 'o', long)]
        output: Option<PathBuf>,
        /// Discard this run's per-item checkpoint instead of resuming from it
        #[arg(long)]
        force_restart: bool,
        /// Optional local OpenAI-compatible HTTP endpoint base URL (e.g. `http://127.0.0.1:18080/v1`).
        #[arg(long)]
        endpoint: Option<String>,
        /// Model ID to send when `--endpoint` is set.
        #[arg(long)]
        endpoint_model: Option<String>,
    },

    /// Hugging Face Hub operations (upload / download model artifacts)
    #[command(subcommand)]
    Hub(crate::commands::mens::hub::HubAction),

    #[command(flatten)]
    MensTail(super::mens_tail_subcommands::PopuliMensTail),
}
