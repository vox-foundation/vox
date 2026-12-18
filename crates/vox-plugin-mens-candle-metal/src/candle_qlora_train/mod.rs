//! Native QLoRA training: NF4-quantized frozen base linears + trainable LoRA.
//!
//! Ported from `vox-populi/src/mens/tensor/candle_qlora_train/mod.rs` (SP3 sub-batch C).
//! Path rewrites:
//!   - `crate::mens::tensor::*` → `crate::*`
//!   - `crate::mens::tensor::candle_model_qwen::*` → `crate::model::*`
//!   - `super::device::DeviceKind` → `crate::device::DeviceKind`

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::time::Duration;

use crate::model::QuantizedLinear;
use anyhow::{Context, Result};
use candle_core::{DType, Device, Tensor};
use candle_nn::VarBuilder;
use peft_rs::training::{AdapterTrainingConfig, LrSchedule};
use qlora_rs::QLoraConfig;
use qlora_rs::quantization::ComputeDType;
use qlora_rs::training::{QLoraTrainer, QLoraTrainingConfig};
use tokenizers::Tokenizer;

use crate::config::LoraTrainingConfig;
use crate::device::DeviceKind;
use crate::hf_layout::HfArchitecture;
use crate::qlora_preflight::preflight_native_qlora;
use crate::train_jsonl_preflight::preflight_train_jsonl;
use crate::train_log;
// `load_adapter_into_trainer` itself is only called from
// `training_loop::checkpoint`, which is now a pure re-export of
// vox-plugin-mens-candle-core's copy — that copy calls the core crate's own
// `load_adapter_into_trainer` directly, so this crate's `mod.rs` no longer
// needs its own binding.

/// EMA alpha for ETA calculation.
pub(super) const QLORA_ETA_EMA_ALPHA: f64 = 0.2;

/// Global flag for graceful interruption (Ctrl+C).
pub(super) static PAUSE_FLAG: AtomicBool = AtomicBool::new(false);

/// Samples a training device's currently-allocated bytes on a background
/// thread, retaining the maximum observed value. This is what turns a
/// `CalibrationRecord::peak_bytes` (see `vox_populi::mens::tensor::calibration`)
/// into a real measurement of an actual `candle-metal` run instead of a
/// predicted estimate — no external tooling, no Python probe.
pub struct PeakSampler {
    peak_bytes: Arc<AtomicU64>,
    stop: Arc<AtomicBool>,
    handle: Option<std::thread::JoinHandle<()>>,
}

impl PeakSampler {
    /// Starts sampling `device` every `interval`, from before the first
    /// training step. A non-Metal device (CPU, CUDA, or a build without the
    /// `metal` feature) reports a constant 0 for the life of the sampler —
    /// an honest "unmeasured", not a fabricated number (same convention as
    /// `vox_populi::mens::tensor::accel_budget::query_accel_budget` on
    /// non-macOS).
    pub fn start(device: &Device, interval: Duration) -> Self {
        let peak_bytes = Arc::new(AtomicU64::new(0));
        let stop = Arc::new(AtomicBool::new(false));
        let handle =
            spawn_peak_sampler_thread(device, interval, Arc::clone(&peak_bytes), Arc::clone(&stop));
        Self {
            peak_bytes,
            stop,
            handle,
        }
    }

    /// The largest allocated-bytes value observed since `start`. Read this
    /// after the last training step.
    pub fn observed_peak_bytes(&self) -> u64 {
        self.peak_bytes.load(Ordering::Relaxed)
    }
}

impl Drop for PeakSampler {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        if let Some(handle) = self.handle.take() {
            let _ = handle.join();
        }
    }
}

#[cfg(any(feature = "metal", target_os = "macos"))]
fn spawn_peak_sampler_thread(
    device: &Device,
    interval: Duration,
    peak_bytes: Arc<AtomicU64>,
    stop: Arc<AtomicBool>,
) -> Option<std::thread::JoinHandle<()>> {
    let Device::Metal(metal_device) = device else {
        return None;
    };
    // Sample live tensor/buffer allocation on the `candle_core::MetalDevice`
    // (`live_allocated_size` subtracts idle cached pool entries via `try_read`).
    let metal_device = metal_device.clone();
    Some(std::thread::spawn(move || {
        while !stop.load(Ordering::Relaxed) {
            if let Some(live) = metal_device.live_allocated_size() {
                peak_bytes.fetch_max(live as u64, Ordering::Relaxed);
            }
            std::thread::sleep(interval);
        }
    }))
}

#[cfg(not(any(feature = "metal", target_os = "macos")))]
#[rustfmt::skip] // keeps the toestub-ignore comment pinned to the fn signature line
fn spawn_peak_sampler_thread( // toestub-ignore(skeleton/hollow-fn): honest "unmeasured" stub for builds without the `metal` feature, matching accel_budget::query_accel_budget's non-macOS `None` — there is no allocated-bytes reading to take.
    _device: &Device,
    _interval: Duration,
    _peak_bytes: Arc<AtomicU64>,
    _stop: Arc<AtomicBool>,
) -> Option<std::thread::JoinHandle<()>> {
    None
}

/// Resolve which tensor backs `lm_head.weight`: the real untied head when the
/// checkpoint has one, otherwise the tied-embeddings fallback.
///
/// This matches serve's preference for a real `lm_head.weight` when present:
/// without it, a model with an untied head (e.g. Qwen3.8-27B) computes logits
/// against the wrong matrix during training while serve uses the right one.
/// (Serve's `lm_head_key_candidates` in `inference.rs` mirrors this
/// `tie_word_embeddings` precedence on unmerged loads, because dense tied Qwen3
/// checkpoints like 0.6B/1.7B/4B ship both `lm_head.weight` and
/// `model.embed_tokens.weight` in `model.safetensors`.)
///
/// - `tie_word_embeddings == false` and `lm_head_tensor` is `Some` → use it.
/// - Otherwise (tied, or the key is genuinely absent from the checkpoint) →
///   fall back to deriving the head from `wte`, matching the historical
///   behavior small tied models depend on.
///
/// Returns the resolved weight tensor and the base-weight key name used to
/// load it (for `base_key_map` bookkeeping).
pub(super) fn resolve_lm_head_source(
    wte: &Tensor,
    lm_head_tensor: Option<&Tensor>,
    tie_word_embeddings: bool,
    embed_key: &str,
) -> Result<(Tensor, String)> {
    if !tie_word_embeddings && let Some(t) = lm_head_tensor {
        return Ok((t.clone(), "lm_head.weight".to_string()));
    }
    Ok((wte.clone(), embed_key.to_string()))
}

pub(super) enum TrainGraphModel {
    Qwen35(crate::model::Qwen35Model),
}

impl TrainGraphModel {
    pub fn forward(&self, input_ids: &Tensor) -> anyhow::Result<Tensor> {
        match self {
            Self::Qwen35(m) => Ok(m.forward(input_ids)?),
        }
    }

    /// Recompute one checkpoint segment. See
    /// [`crate::model::Qwen35Model::recompute_segment`].
    pub fn recompute_segment(
        &self,
        seg: &crate::model::CheckpointSegment,
    ) -> anyhow::Result<(candle_core::Var, Tensor)> {
        match self {
            Self::Qwen35(m) => Ok(m.recompute_segment(seg)?),
        }
    }

    /// Whether any attention layer in this model is linear attention.
    #[allow(dead_code)]
    pub fn uses_linear_attention(&self) -> bool {
        match self {
            Self::Qwen35(m) => m.uses_linear_attention(),
        }
    }
}

impl vox_plugin_mens_candle_core::candle_qlora_train::training_loop::forward::ForwardCeGraph
    for TrainGraphModel
{
    type Segment = crate::model::CheckpointSegment;

    fn forward_hidden_eager(&self, input_ids: &Tensor) -> anyhow::Result<Tensor> {
        match self {
            Self::Qwen35(m) => Ok(m.forward_hidden(input_ids)?),
        }
    }

    fn forward_packed_hidden_eager(
        &self,
        input_ids: &Tensor,
        doc_ids: &[u32],
    ) -> anyhow::Result<Tensor> {
        match self {
            Self::Qwen35(m) => Ok(m.forward_packed_hidden(input_ids, doc_ids)?),
        }
    }

    fn forward_checkpointed_hidden_segments(
        &self,
        input_ids: &Tensor,
        n_segments: usize,
    ) -> anyhow::Result<(Tensor, Vec<Self::Segment>)> {
        match self {
            Self::Qwen35(m) => Ok(m.forward_checkpointed_hidden(input_ids, n_segments)?),
        }
    }

    fn forward_checkpointed_packed_hidden_segments(
        &self,
        input_ids: &Tensor,
        doc_ids: &[u32],
        n_segments: usize,
    ) -> anyhow::Result<(Tensor, Vec<Self::Segment>)> {
        match self {
            Self::Qwen35(m) => {
                Ok(m.forward_checkpointed_packed_hidden(input_ids, doc_ids, n_segments)?)
            }
        }
    }

    fn head_forward_rows(&self, hidden_2d: &Tensor) -> anyhow::Result<Tensor> {
        match self {
            Self::Qwen35(m) => Ok(m.head_forward_rows(hidden_2d)?),
        }
    }

    fn sync_device(&self) -> anyhow::Result<()> {
        match self {
            Self::Qwen35(m) => Ok(m.device().synchronize()?),
        }
    }

    fn num_layers(&self) -> usize {
        match self {
            Self::Qwen35(m) => m.layers.len(),
        }
    }
}

// ── DB message bus ────────────────────────────────────────────────────────────

// `TrainingDbEvent` moved to `vox-plugin-mens-candle-core` — byte-for-byte
// identical to the CUDA plugin's copy. `pub(super)` re-export (not `pub`)
// preserves the original visibility: only this crate's `candle_qlora_train`
// tree uses it.
pub(super) use vox_plugin_mens_candle_core::candle_qlora_train::db_event::TrainingDbEvent;

#[derive(Debug, Clone, Copy, Default)]
pub(super) struct TrainingLoopStats {
    pub skip_no_supervised_positions: u64,
    pub skip_short_seq: u64,
    pub skip_curriculum: u64,
    pub skip_token_id_oob: u64,
    /// `syntax_spans` the encoder could not place (summed over every encode, each epoch).
    pub skip_syntax_spans: u64,
    /// Rows longer than `seq_len` (answer tail clipped). Counts cover the current
    /// process only (a resume restarts them) and a row is counted once per epoch it
    /// is visited; training rows only, never the validation pass.
    pub truncated_rows: u64,
    /// Rows whose prompt middle was trimmed to fit `seq_len`. Same scope as
    /// `truncated_rows`.
    pub prompt_trimmed_rows: u64,
    /// Rows that reached the encoded stage: the denominator for the two counts above.
    /// Same scope as `truncated_rows`.
    pub rows_encoded: u64,
}

/// Calculate cosine learning rate with linear warmup.
fn compute_cosine_lr(step: u32, warmup: usize, total: u32, base_lr: f64) -> f64 {
    if (step as usize) < warmup {
        base_lr * (step as f64 + 1.0) / warmup.max(1) as f64
    } else {
        let progress = (step as usize - warmup) as f64 / (total as usize - warmup).max(1) as f64;
        let progress = progress.clamp(0.0, 1.0);
        base_lr * 0.5 * (1.0 + (std::f64::consts::PI * progress).cos())
    }
}

// Moved to `vox-plugin-mens-candle-core::rope` — see that module's docs for
// why (it used to be forked four ways: here, `inference.rs`, and both again
// in the CUDA plugin). `pub(crate)` re-export preserves the original
// visibility: `crate::candle_qlora_train::synthesize_rope_inv_freq` is used
// by `inference.rs`'s regression test that inference and training synthesize
// the same RoPE table.
#[cfg(test)]
pub(crate) use vox_plugin_mens_candle_core::rope::synthesize_rope_inv_freq;
pub(crate) use vox_plugin_mens_candle_core::rope::synthesize_rope_inv_freq_with_llama3_scaling;

// ── Entry point ───────────────────────────────────────────────────────────────

/// JSON wire format for `run_candle_qlora_train` — all parameters needed by the plugin.
/// The caller (vox-populi or CLI) serializes this; the plugin deserializes it.
#[derive(Debug, serde::Deserialize)]
pub struct TrainRequest {
    pub config: LoraTrainingConfig,
    #[serde(default)]
    pub data_dir: Option<String>,
    #[serde(default)]
    pub output_dir: Option<String>,
    #[serde(default = "default_device_kind")]
    pub device_kind: DeviceKind,
    #[serde(default)]
    pub system_prompt: String,
}

fn default_device_kind() -> DeviceKind {
    DeviceKind::Best
}

/// Build the `qlora-rs` training config from the resolved `LoraTrainingConfig`
/// and the already-computed warmup step count.
///
/// `use_paged_optimizer: false` is required, not cosmetic:
/// `patches/qlora-rs-1.0.5/src/training.rs`'s paged-optimizer branch
/// (`self.paged_optimizer`) has no call to `clip_grad_norm` at all, so
/// `max_grad_norm` below is silently ignored whenever the paged path is
/// active — which, absent this override, is always (the crate's default is
/// `true`). `false` selects the `self.optimizer` branch instead, which does
/// clip. (The paged optimizer's updates do land — it calls `var.set(&param)`
/// — so this is a gradient-clipping bug, not a frozen-weights one.)
pub(super) fn build_train_cfg(
    config: &LoraTrainingConfig,
    warmup_steps: usize,
) -> QLoraTrainingConfig {
    QLoraTrainingConfig {
        adapter_config: AdapterTrainingConfig {
            learning_rate: config.learning_rate,
            lr_schedule: LrSchedule::LinearWarmup { warmup_steps },
            weight_decay: config.weight_decay.unwrap_or(0.01),
            gradient_accumulation_steps: config.grad_accum.max(1),
            max_grad_norm: config.max_grad_norm.or(Some(1.0)),
        },
        num_epochs: config.epochs,
        use_paged_optimizer: false,
        ..Default::default()
    }
}

fn activation_compute_dtype(device: &Device) -> DType {
    if std::env::var_os("VOX_MENS_ACT_F32").is_some() {
        return DType::F32;
    }
    if device.is_metal() {
        DType::BF16
    } else {
        DType::F32
    }
}

/// Main entry point — called from `crate::training::run_full_training`.
pub fn run_candle_qlora_train(
    data_dir: &Path,
    output_dir: Option<&Path>,
    config: &LoraTrainingConfig,
    device_kind: DeviceKind,
    system_prompt: &str,
) -> Result<crate::training_summary::TrainingSummary> {
    let mut qdora_cfg = config.clone();
    if qdora_cfg.apply_qdora_trigger() {
        train_log::info(
            "CANARY-03 seed spread above the QDoRA trigger: training with the QDoRA recipe (rank 16, DoRA, dropout 0.05)",
        );
    }
    let config = &qdora_cfg;
    config.validate_smart_tuning()?;
    let out_buf = output_dir.map(PathBuf::from).unwrap_or_else(|| {
        PathBuf::from("mens/runs").join(config.run_id.as_deref().unwrap_or("v1"))
    });
    std::fs::create_dir_all(&out_buf).context("create output dir")?;
    let out: &Path = out_buf.as_path();

    if config.force_restart
        && let Err(e) = device_select::purge_fresh_start_artifacts(out)
    {
        train_log::warn(&format!(
            "Could not remove previous run artifacts in {}: {e}",
            out.display()
        ));
    }

    let (device, device_label) =
        device_select::select_candle_device(device_kind, config.allow_cpu_fallback)?;
    if config.require_gpu && matches!(device, Device::Cpu) {
        anyhow::bail!(
            "GPU execution was required, but Candle selected CPU device '{}'. \
             Re-run with --device Metal (or metal on macOS) after fixing local accelerator setup.",
            device_label
        );
    }

    // ── Graceful pause (Ctrl+C) ──────────────────────────────────────────────
    PAUSE_FLAG.store(false, Ordering::SeqCst);
    let _ = ctrlc::set_handler(move || {
        if PAUSE_FLAG.load(Ordering::SeqCst) {
            std::process::exit(1);
        }
        train_log::warn("Ctrl+C detected — saving checkpoint and pausing after current step...");
        PAUSE_FLAG.store(true, Ordering::SeqCst);
    });

    let bundle = preflight_native_qlora(config).map_err(|e| {
        anyhow::anyhow!("Model preflight failed: {e}. Ensure you have run 'vox mens download --model <name>' and that tokenizer.json + safetensors are present.")
    })?;

    let n_layer = bundle.layout.num_hidden_layers;
    if config.qlora_lm_head_only {
        anyhow::bail!(
            "Candle QLoRA: `--qlora-lm-head-only` (partial adapter stack) is not implemented; \
             omit the flag to train the full graph (depth {} layers).",
            n_layer
        );
    }
    if let Some(0) = config.qlora_proxy_max_layers {
        anyhow::bail!(
            "Candle QLoRA: `--qlora-proxy-max-layers 0` selects LM-head-only training, which is not implemented; \
             omit the flag for a full stack."
        );
    }
    if let Some(cap) = config.qlora_proxy_max_layers
        && cap < n_layer
    {
        anyhow::bail!(
            "Candle QLoRA: `--qlora-proxy-max-layers={cap}` is less than model depth ({n_layer}); \
                 partial-stack training is not implemented. Omit the flag or set the cap to at least {n_layer}."
        );
    }

    let tokenizer = Tokenizer::from_file(&bundle.tokenizer_path)
        .map_err(|e| anyhow::anyhow!("load tokenizer: {e}"))?;

    let train_path: PathBuf = config
        .train_file
        .clone()
        .unwrap_or_else(|| data_dir.join("train.jsonl"));
    let _ = preflight_train_jsonl(&train_path, 1_000_000)?;
    if config.gradient_checkpointing {
        train_log::info(
            "gradient_checkpointing enabled: segmented forward + recompute backward active on Metal.",
        );
    }
    let jsonl_strict_resolved =
        vox_secrets::resolve_secret(vox_secrets::SecretId::VoxMensTrainJsonlStrict);
    let jsonl_policy = if jsonl_strict_resolved.expose().is_some_and(|s| s == "1") {
        vox_tensor::data::MalformedJsonlPolicy::FailFast
    } else {
        vox_tensor::data::MalformedJsonlPolicy::Skip
    };
    train_log::info(&format!(
        "Loading training data from {} (min_rating={})...",
        train_path.display(),
        config.min_rating
    ));
    let mut pairs =
        vox_tensor::data::load_all_with_policy(&train_path, config.min_rating, jsonl_policy)
            .with_context(|| format!("load training data from {}", train_path.display()))?;
    train_log::info(&format!("Loaded {} pairs.", pairs.len()));
    // Stamped once, here, so every checkpoint written below (and the resume-time
    // guard) can tell whether a later run is resuming against the same data.
    let mut config = config.clone();
    config.data_fingerprint =
        crate::checkpoint_state::fingerprint_file_with_objective(&train_path, &config);
    let config = &config;
    let mut computed_contamination = None;
    if let Some(filter) = config.context_filter.as_ref() {
        let before = pairs.len();
        let is_vox_pure = filter
            .categories
            .as_ref()
            .is_some_and(|cats| cats.iter().any(|c| c.eq_ignore_ascii_case("vox_pure")));
        let mut total_react_tokens = 0usize;
        let mut total_code_tokens = 0usize;

        pairs.retain(|p| {
            if let Some(r_min) = filter.rating_min
                && p.rating.unwrap_or(0) < r_min
            {
                return false;
            }
            if let Some(d) = p.difficulty {
                if let Some(d_min) = filter.difficulty_min
                    && d < d_min
                {
                    return false;
                }
                if let Some(d_max) = filter.difficulty_max
                    && d > d_max
                {
                    return false;
                }
            }
            if let Some(cats) = &filter.categories {
                if cats.is_empty() {
                    return true;
                }
                let mut matches = is_vox_pure;
                if !matches && let Some(c) = &p.category {
                    let text = c.to_ascii_lowercase();
                    if cats
                        .iter()
                        .any(|cat| text.contains(&cat.to_ascii_lowercase()))
                    {
                        matches = true;
                    }
                }
                if !matches && let Some(l) = &p.lane {
                    let text = l.to_ascii_lowercase();
                    if cats
                        .iter()
                        .any(|cat| text.contains(&cat.to_ascii_lowercase()))
                    {
                        matches = true;
                    }
                }
                if !matches && let Some(tf) = &p.task_family {
                    let text = tf.to_ascii_lowercase();
                    if cats
                        .iter()
                        .any(|cat| text.contains(&cat.to_ascii_lowercase()))
                    {
                        matches = true;
                    }
                }
                if !matches {
                    return false;
                }
            }

            if is_vox_pure && let Some(resp) = p.effective_response() {
                let hits = resp.matches("className=").count()
                    + resp.matches("import React").count()
                    + resp.matches("useEffect(").count()
                    + resp.matches("useState(").count()
                    + resp.matches("<div").count()
                    + resp.matches("onClick=").count();

                total_react_tokens += hits;
                total_code_tokens += resp.len().max(1) / 4;

                if hits > 3 {
                    return false;
                }
            }

            true
        });

        if is_vox_pure && total_code_tokens > 0 {
            computed_contamination = Some(total_react_tokens as f32 / total_code_tokens as f32);
        }

        train_log::info(&format!(
            "Applied context_filter: {} -> {} rows (contamination={:?})",
            before,
            pairs.len(),
            computed_contamination
        ));
    }
    if pairs.is_empty() {
        anyhow::bail!("No training pairs found in {}", train_path.display());
    }

    let val_count = {
        let pct_count =
            (pairs.len() as f64 * config.validation_split_ratio.unwrap_or(0.05)) as usize;
        if pairs.len() > 20 {
            pct_count.max(10).min(pairs.len() / 2)
        } else {
            pct_count
        }
    };
    let (pairs, eval_pairs) =
        vox_plugin_mens_candle_core::candle_qlora_train::validation::split_validation_by_response(
            pairs,
            val_count,
            config.seed ^ 0xA1B2_C3D4_E5F6_1122,
        );

    // ── GQA-aware dimensions ─────────────────────────────────────────────────
    let n_heads = bundle.layout.num_attention_heads;
    let n_kv_heads = bundle.layout.num_key_value_heads;
    let head_dim = bundle
        .layout
        .head_dim
        .unwrap_or_else(|| bundle.d_model / n_heads.max(1));
    let kv_dim = n_kv_heads * head_dim;

    // ── mmap base weights ─────────────────────────────────────────────────────
    train_log::info(&format!(
        "Mmapping base weights from {} files...",
        bundle.weight_paths.len()
    ));
    #[allow(unsafe_code)]
    let vb_mmap =
        unsafe { VarBuilder::from_mmaped_safetensors(&bundle.weight_paths, DType::F32, &device)? };
    // CPU-resident view of the SAME base weights. Apple Silicon is unified memory, so
    // there's no discrete VRAM pool to spare here the way there is on CUDA — but a
    // tensor placed on `Device::Metal(_)` still occupies a real, budgeted Metal-buffer
    // allocation tracked by the driver (the same "usable unified memory" resource
    // `vram_autodetect.rs` reasons about), separate from the bytes just sitting in
    // mmap'd host RAM. Loading the big per-layer projection weights (q/k/v/o) F32 on
    // the CPU and quantizing them there means the full-precision weight never occupies
    // a Metal buffer during construction — only the small NF4 result is uploaded to
    // build the BF16 cache, avoiding a Metal-buffer-residency peak at build time.
    // Embeddings, norms, biases stay on `vb_mmap` (device) since they're used directly
    // there without an intervening quantization step; the LM head does not — it
    // is quantized like the projections, so it loads from `vb_mmap_cpu` too.
    #[allow(unsafe_code)]
    let vb_mmap_cpu = unsafe {
        VarBuilder::from_mmaped_safetensors(
            &bundle.weight_paths,
            DType::F32,
            &candle_core::Device::Cpu,
        )?
    };
    let compute_dtype = activation_compute_dtype(&device);
    train_log::info(&format!(
        "Loading embeddings ('{}') to device (activation dtype {compute_dtype:?})...",
        bundle.embed_key
    ));
    let wte = vb_mmap
        .get((bundle.vocab, bundle.d_model), &bundle.embed_key)?
        .to_dtype(compute_dtype)?;
    train_log::info("Embeddings loaded.");

    // ── qlora-rs config ───────────────────────────────────────────────────────
    let rank = config.rank.max(1);
    let alpha_u = config.alpha.round().max(1.0) as usize;
    let mut qlora_cfg = QLoraConfig::preset_all_bf16(rank, alpha_u);
    qlora_cfg.lora.use_rslora = config.use_rslora;
    qlora_cfg.use_dora = config.use_dora;
    qlora_cfg.train_dropout = config.lora_dropout as f32;
    let explicit_no_cache = std::env::var_os("VOX_MENS_NO_WEIGHT_CACHE").is_some()
        || std::env::var("VOX_MENS_WEIGHT_CACHE")
            .is_ok_and(|v| v == "0" || v.eq_ignore_ascii_case("false"));
    let explicit_cache = std::env::var("VOX_MENS_WEIGHT_CACHE")
        .is_ok_and(|v| v == "1" || v.eq_ignore_ascii_case("true"));
    let approx_linear_params = (bundle.layout.num_hidden_layers as u64)
        .saturating_mul(12)
        .saturating_mul(bundle.d_model as u64)
        .saturating_mul(bundle.d_model as u64);
    let auto_cache = if explicit_no_cache {
        false
    } else if explicit_cache {
        true
    } else {
        // Cache BF16 dequantized weights only for compact models (<=10B approx linear params);
        // larger models (27B/32B+) stay compact GPU-resident NF4 by default and dequantize on the fly.
        approx_linear_params <= 10_000_000_000
    };
    train_log::info(&format!(
        "QLoRA base weight mode: cache_dequantized={auto_cache} (approx_linear_params={approx_linear_params})"
    ));
    qlora_cfg.cache_dequantized = auto_cache;
    qlora_cfg.quantization.compute_dtype = match compute_dtype {
        DType::BF16 => ComputeDType::BF16,
        DType::F16 => ComputeDType::F16,
        _ => ComputeDType::F32,
    };

    let total_steps_planned = (pairs.len() * config.epochs) as u32;
    let grad_accum = config.grad_accum.max(1) as u32;
    let total_optimizer_steps_planned = total_steps_planned.div_ceil(grad_accum);
    let warmup_steps = config.resolved_warmup_steps(total_optimizer_steps_planned as usize);

    let train_cfg = build_train_cfg(config, warmup_steps);

    let mut trainer = QLoraTrainer::new(train_cfg, device.clone());

    // ── Build transformer graph ───────────────────────────────────────────────
    let mut model_layers_qwen35 = Vec::with_capacity(bundle.layout.num_hidden_layers);
    let mut adapter_layer_order: Vec<String> = Vec::new();
    let mut base_key_map: HashMap<String, String> = HashMap::new();
    let model_type = bundle.layout.model_type.as_str();
    let zero_centered = bundle.layout.uses_zero_centered_rmsnorm();
    let mut effective_config = config.clone();
    effective_config.chatml.user_no_think_switch = config.chatml.user_no_think_switch
        && vox_eval::qwen_reasoning::model_uses_no_think_user_switch(if !model_type.is_empty() {
            Some(model_type)
        } else {
            config.base_model.as_deref()
        });

    let rms_norm_eps =
        crate::hf_layout::HfTransformerLayout::parse_rms_norm_eps_path(&bundle.config_path)
            .unwrap_or(1e-6);
    let llama3_rope =
        crate::hf_layout::HfTransformerLayout::parse_llama3_rope_scaling_path(&bundle.config_path);
    let synthesized_rope_inv_freq = synthesize_rope_inv_freq_with_llama3_scaling(
        bundle.layout.effective_rope_dim(head_dim),
        bundle.layout.rope_theta,
        llama3_rope,
        &device,
    )
    .ok();
    if synthesized_rope_inv_freq.is_some() {
        train_log::info(
            "RoPE inv_freq tensors are optional in some HF shards; using synthesized inv_freq from config rope_theta when per-layer tensors are absent.",
        );
    }

    let (final_norm, lm_head) = {
        let vb = trainer.var_builder();
        train_log::info(&format!(
            "Candle QLoRA: building full graph ({} layers, n_heads={}, n_kv_heads={}, head_dim={})",
            bundle.layout.num_hidden_layers, n_heads, n_kv_heads, head_dim
        ));

        for i in 0..bundle.layout.num_hidden_layers {
            if i % 8 == 0 {
                train_log::info(&format!(
                    "  [graph] building layer {i}/{}...",
                    bundle.layout.num_hidden_layers
                ));
            }
            let layer_prefix = format!("{}.{}", bundle.layout.namespace_prefix, i);
            let layer_type = bundle
                .layout
                .layer_types
                .get(i)
                .map(String::as_str)
                .unwrap_or("full_attention");
            let is_qwen35 = bundle.layout.architecture == HfArchitecture::Qwen35;
            if is_qwen35 && layer_type != "full_attention" && layer_type != "linear_attention" {
                anyhow::bail!(
                    "qwen3_5 layer_types[{i}]={layer_type:?} is unsupported at runtime; expected `full_attention` or `linear_attention`."
                );
            }
            // ── Layer norms ───────────────────────────────────────────────────
            let ln1_key = format!("{layer_prefix}.input_layernorm.weight");
            let ln2_key = format!("{layer_prefix}.post_attention_layernorm.weight");
            let w_ln1 = vb_mmap
                .get(bundle.d_model, &ln1_key)?
                .to_dtype(DType::F32)?;
            let w_ln2 = vb_mmap
                .get(bundle.d_model, &ln2_key)?
                .to_dtype(DType::F32)?;
            let ln1 = vox_plugin_mens_candle_core::qk_norm::build_rms_norm(
                w_ln1,
                rms_norm_eps,
                zero_centered,
            )?;
            let ln2 = vox_plugin_mens_candle_core::qk_norm::build_rms_norm(
                w_ln2,
                rms_norm_eps,
                zero_centered,
            )?;

            // ── Attention projections ────────────────────────────────────────
            let qwen35_attn = if is_qwen35 && layer_type == "linear_attention" {
                let qkv_key = format!("{layer_prefix}.linear_attn.in_proj_qkv.weight");
                let z_key = format!("{layer_prefix}.linear_attn.in_proj_z.weight");
                let b_key = format!("{layer_prefix}.linear_attn.in_proj_b.weight");
                let a_key = format!("{layer_prefix}.linear_attn.in_proj_a.weight");
                let o_key = format!("{layer_prefix}.linear_attn.out_proj.weight");
                let conv_key = format!("{layer_prefix}.linear_attn.conv1d.weight");
                let dt_key = format!("{layer_prefix}.linear_attn.dt_bias");
                let alog_key = format!("{layer_prefix}.linear_attn.A_log");
                let norm_key = format!("{layer_prefix}.linear_attn.norm.weight");

                let linear_key_heads = bundle.layout.linear_num_key_heads.unwrap_or(n_heads);
                let linear_value_heads = bundle.layout.linear_num_value_heads.unwrap_or(n_heads);
                let linear_key_dim = bundle.layout.linear_key_head_dim.unwrap_or(head_dim);
                let linear_value_dim = bundle.layout.linear_value_head_dim.unwrap_or(head_dim);
                let q_dim = linear_key_heads * linear_key_dim;
                let k_dim = linear_key_heads * linear_key_dim;
                let v_dim = linear_value_heads * linear_value_dim;
                let qkv_rows = q_dim + k_dim + v_dim;
                let w_qkv = vb_mmap_cpu
                    .get((qkv_rows, bundle.d_model), &qkv_key)?
                    .to_dtype(DType::F32)?;
                let w_z = vb_mmap_cpu
                    .get((v_dim, bundle.d_model), &z_key)?
                    .to_dtype(DType::F32)?;
                let w_b = vb_mmap_cpu
                    .get((linear_value_heads, bundle.d_model), &b_key)?
                    .to_dtype(DType::F32)?;
                let w_a = vb_mmap_cpu
                    .get((linear_value_heads, bundle.d_model), &a_key)?
                    .to_dtype(DType::F32)?;
                let w_o = vb_mmap_cpu
                    .get((bundle.d_model, v_dim), &o_key)?
                    .to_dtype(DType::F32)?;
                let w_conv = vb_mmap
                    .get(
                        (
                            qkv_rows,
                            1,
                            bundle.layout.linear_conv_kernel_dim.unwrap_or(4),
                        ),
                        &conv_key,
                    )
                    .or_else(|_| {
                        vb_mmap.get(
                            (qkv_rows, bundle.layout.linear_conv_kernel_dim.unwrap_or(4)),
                            &conv_key,
                        )
                    })?
                    .to_dtype(DType::F32)?;
                let conv_weight = if w_conv.rank() == 3 {
                    w_conv.squeeze(1)?
                } else {
                    w_conv
                };
                let dt_bias = vb_mmap
                    .get(linear_value_heads, &dt_key)?
                    .to_dtype(DType::F32)?;
                let a_log = vb_mmap
                    .get(linear_value_heads, &alog_key)?
                    .to_dtype(DType::F32)?;
                let norm_w = vb_mmap
                    .get(linear_value_dim, &norm_key)?
                    .to_dtype(DType::F32)?;

                let qkv_label = format!("l{i}.lin_qkv");
                let z_label = format!("l{i}.lin_z");
                let o_label = format!("l{i}.lin_o");

                let qkv_proj = QuantizedLinear::from_weight_with_varbuilder(
                    &w_qkv,
                    None,
                    &qlora_cfg,
                    vb.pp(&qkv_label),
                )?;
                let z_proj = QuantizedLinear::from_weight_with_varbuilder(
                    &w_z,
                    None,
                    &qlora_cfg,
                    vb.pp(&z_label),
                )?;
                let b_proj = crate::model::QuantizedLinear::from_tensor(w_b.to_device(&device)?)?;
                let a_proj = crate::model::QuantizedLinear::from_tensor(w_a.to_device(&device)?)?;
                let out_proj = QuantizedLinear::from_weight_with_varbuilder(
                    &w_o,
                    None,
                    &qlora_cfg,
                    vb.pp(&o_label),
                )?;

                adapter_layer_order.push(qkv_label.clone());
                base_key_map.insert(qkv_label, qkv_key);
                adapter_layer_order.push(z_label.clone());
                base_key_map.insert(z_label, z_key);
                adapter_layer_order.push(o_label.clone());
                base_key_map.insert(o_label, o_key);

                Some(crate::model::Qwen35AttentionBlock::Linear(
                    crate::model::Qwen35LinearAttention {
                        qkv_proj,
                        z_proj,
                        b_proj,
                        a_proj,
                        out_proj,
                        conv_weight,
                        dt_bias,
                        a_log,
                        norm: candle_nn::RmsNorm::new(norm_w, rms_norm_eps),
                        num_k_heads: linear_key_heads,
                        num_v_heads: linear_value_heads,
                        head_k_dim: linear_key_dim,
                        head_v_dim: linear_value_dim,
                    },
                ))
            } else if is_qwen35 {
                let q_key = format!("{layer_prefix}.self_attn.q_proj.weight");
                let k_key = format!("{layer_prefix}.self_attn.k_proj.weight");
                let v_key = format!("{layer_prefix}.self_attn.v_proj.weight");
                let o_key = format!("{layer_prefix}.self_attn.o_proj.weight");

                let q_rows = n_heads * head_dim;
                let q_fallback_rows = q_rows.saturating_mul(2);
                // Load projection weights on the CPU (vb_mmap_cpu) — they are quantized on
                // the CPU so the F32 base never occupies a Metal buffer during build.
                let w_q = vb_mmap_cpu
                    .get((q_rows, bundle.d_model), &q_key)
                    .or_else(|_| vb_mmap_cpu.get((q_fallback_rows, bundle.d_model), &q_key))?
                    .to_dtype(DType::F32)?;
                let w_k = vb_mmap_cpu
                    .get((kv_dim, bundle.d_model), &k_key)?
                    .to_dtype(DType::F32)?;
                let w_v = vb_mmap_cpu
                    .get((kv_dim, bundle.d_model), &v_key)?
                    .to_dtype(DType::F32)?;
                let w_o = vb_mmap_cpu
                    .get((bundle.d_model, q_rows), &o_key)?
                    .to_dtype(DType::F32)?;

                // Qwen2/Qwen2.5 q/k/v projection biases (frozen, not LoRA-adapted).
                // Optional: pure Qwen3.5 checkpoints may omit them.
                let load_bias =
                    |key_w: &str, rows: usize, fallback: Option<usize>| -> Option<Tensor> {
                        let bias_key = key_w.replace(".weight", ".bias");
                        let mut t = vb_mmap.get((rows,), &bias_key).ok();
                        if let (true, Some(fb)) = (t.is_none(), fallback) {
                            t = vb_mmap.get((fb,), &bias_key).ok();
                        }
                        t.and_then(|t| t.to_dtype(DType::F32).ok())
                    };
                let q_bias = load_bias(&q_key, q_rows, Some(q_fallback_rows));
                let k_bias = load_bias(&k_key, kv_dim, None);
                let v_bias = load_bias(&v_key, kv_dim, None);

                let q_norm = vox_plugin_mens_candle_core::qk_norm::load_qk_norm_with_eps(
                    &vb_mmap,
                    &q_key,
                    head_dim,
                    rms_norm_eps,
                    zero_centered,
                );
                let k_norm = vox_plugin_mens_candle_core::qk_norm::load_qk_norm_with_eps(
                    &vb_mmap,
                    &k_key,
                    head_dim,
                    rms_norm_eps,
                    zero_centered,
                );

                let q_label = format!("l{i}.q");
                let k_label = format!("l{i}.k");
                let v_label = format!("l{i}.v");
                let o_label = format!("l{i}.o");

                let q_proj = QuantizedLinear::from_weight_with_varbuilder(
                    &w_q,
                    None,
                    &qlora_cfg,
                    vb.pp(&q_label),
                )?;
                let k_proj = QuantizedLinear::from_weight_with_varbuilder(
                    &w_k,
                    None,
                    &qlora_cfg,
                    vb.pp(&k_label),
                )?;
                let v_proj = QuantizedLinear::from_weight_with_varbuilder(
                    &w_v,
                    None,
                    &qlora_cfg,
                    vb.pp(&v_label),
                )?;
                let o_proj = QuantizedLinear::from_weight_with_varbuilder(
                    &w_o,
                    None,
                    &qlora_cfg,
                    vb.pp(&o_label),
                )?;

                for (lbl, bk) in [
                    (&q_label, &q_key),
                    (&k_label, &k_key),
                    (&v_label, &v_key),
                    (&o_label, &o_key),
                ] {
                    adapter_layer_order.push(lbl.clone());
                    base_key_map.insert(lbl.clone(), bk.clone());
                }
                let attn = crate::model::Qwen2Attention {
                    q_proj,
                    k_proj,
                    v_proj,
                    o_proj,
                    q_bias,
                    k_bias,
                    v_bias,
                    n_heads,
                    n_kv_heads,
                    head_dim,
                    q_norm,
                    k_norm,
                };
                Some(crate::model::Qwen35AttentionBlock::Full(attn))
            } else {
                anyhow::bail!(
                    "Unsupported architecture for training: {:?}",
                    bundle.layout.architecture
                );
            };

            // ── MLP projections ───────────────────────────────────────────────
            let inter_sz = bundle
                .layout
                .intermediate_size
                .unwrap_or(bundle.d_model * 4);
            let gate_key = format!("{layer_prefix}.mlp.gate_proj.weight");
            let up_key = format!("{layer_prefix}.mlp.up_proj.weight");
            let down_key = format!("{layer_prefix}.mlp.down_proj.weight");

            let w_gate = vb_mmap_cpu
                .get((inter_sz, bundle.d_model), &gate_key)?
                .to_dtype(DType::F32)?;
            let w_up = vb_mmap_cpu
                .get((inter_sz, bundle.d_model), &up_key)?
                .to_dtype(DType::F32)?;
            let w_down = vb_mmap_cpu
                .get((bundle.d_model, inter_sz), &down_key)?
                .to_dtype(DType::F32)?;

            let gate_label = format!("l{i}.gate");
            let up_label = format!("l{i}.up");
            let down_label = format!("l{i}.down");

            let gate_proj = QuantizedLinear::from_weight_with_varbuilder(
                &w_gate,
                None,
                &qlora_cfg,
                vb.pp(&gate_label),
            )?;
            let up_proj = QuantizedLinear::from_weight_with_varbuilder(
                &w_up,
                None,
                &qlora_cfg,
                vb.pp(&up_label),
            )?;
            let down_proj = QuantizedLinear::from_weight_with_varbuilder(
                &w_down,
                None,
                &qlora_cfg,
                vb.pp(&down_label),
            )?;

            for (lbl, bk) in [
                (&gate_label, &gate_key),
                (&up_label, &up_key),
                (&down_label, &down_key),
            ] {
                adapter_layer_order.push(lbl.clone());
                base_key_map.insert(lbl.clone(), bk.clone());
            }

            // ── RoPE frequency table ─────────────────────────────────────────
            let rope_dim_base = if is_qwen35 && layer_type == "linear_attention" {
                bundle.layout.linear_key_head_dim.unwrap_or(head_dim)
            } else {
                head_dim
            };
            let rope_dim = bundle.layout.effective_rope_dim(rope_dim_base);
            let rope_half = (rope_dim / 2).max(1);
            let inv_candidates = if is_qwen35 && layer_type == "linear_attention" {
                vec![format!("{layer_prefix}.linear_attn.rotary_emb.inv_freq")]
            } else {
                vec![
                    format!("{layer_prefix}.self_attn.rotary_emb.inv_freq"),
                    format!("{layer_prefix}.linear_attn.rotary_emb.inv_freq"),
                ]
            };
            let inv_freq = inv_candidates
                .iter()
                .find_map(|inv_key| {
                    vb_mmap
                        .get((rope_half,), inv_key)
                        .ok()
                        .and_then(|t| t.to_dtype(DType::F32).ok())
                })
                .or_else(|| {
                    synthesize_rope_inv_freq_with_llama3_scaling(
                        rope_dim,
                        bundle.layout.rope_theta,
                        llama3_rope,
                        &device,
                    )
                    .ok()
                })
                .or_else(|| synthesized_rope_inv_freq.clone());

            let mlp = crate::model::Qwen2MLP {
                gate_proj,
                up_proj,
                down_proj,
            };
            if let Some(attn) = qwen35_attn {
                model_layers_qwen35.push(crate::model::Qwen35Layer {
                    input_layernorm: ln1,
                    attention: attn,
                    post_attention_layernorm: ln2,
                    mlp,
                    inv_freq,
                });
            } else {
                anyhow::bail!("Internal error: failed to build attention for layer {i}");
            }
        }

        // ── Final norm + LM head ─────────────────────────────────────────────
        let fnorm_w = if bundle.layout.architecture == HfArchitecture::Qwen35 {
            vb_mmap
                .get(bundle.d_model, "model.language_model.norm.weight")
                .or_else(|_| vb_mmap.get(bundle.d_model, "model.norm.weight"))?
                .to_dtype(DType::F32)?
        } else {
            vb_mmap
                .get(bundle.d_model, "model.norm.weight")?
                .to_dtype(DType::F32)?
        };
        let final_norm = vox_plugin_mens_candle_core::qk_norm::build_rms_norm(
            fnorm_w,
            rms_norm_eps,
            zero_centered,
        )?;
        // Load the untied head on the CPU (vb_mmap_cpu), like the projection
        // weights above: it is quantized during construction, and for
        // Qwen3.8-27B it is 248320x5120 F32 (~4.7 GiB) — a second multi-GiB
        // device allocation on top of the already-resident F32 embeddings if
        // taken from `vb_mmap`. `QuantizedLinear::from_weight_with_varbuilder`
        // quantizes on the base weight's own device and uploads only the BF16
        // cache, so the result is identical wherever the base lives.
        let lm_head_tensor = match vb_mmap_cpu
            .get((bundle.vocab, bundle.d_model), "lm_head.weight")
            .and_then(|t| t.to_dtype(DType::F32))
        {
            Ok(t) => Some(t),
            Err(e) => {
                // A genuinely tied checkpoint has no `lm_head.weight`, so an
                // error is expected and silent there. When the layout says the
                // head is untied, a failed load means a real head was expected
                // and we are about to silently train the derived one instead.
                if !bundle.layout.tie_word_embeddings {
                    train_log::warn(&format!(
                        "lm_head.weight load failed for an untied checkpoint ({e}); \
                         falling back to deriving the LM head from the embedding \
                         matrix — training and serving will disagree on the head."
                    ));
                }
                None
            }
        };
        let (w_lm, lm_base) = resolve_lm_head_source(
            &wte,
            lm_head_tensor.as_ref(),
            bundle.layout.tie_word_embeddings,
            &bundle.embed_key,
        )?;
        let w_lm = w_lm.to_dtype(DType::F32)?;
        let lm_label = "lm_head".to_string();
        let lm_head = if config.lora_exclude_lm_head {
            train_log::info(
                "lora_exclude_lm_head=true: keeping lm_head frozen (excluded from LoRA VarMap).",
            );
            QuantizedLinear::from_weight_frozen(&w_lm, None, &qlora_cfg, &device)?
        } else {
            let lm_head = QuantizedLinear::from_weight_with_varbuilder(
                &w_lm,
                None,
                &qlora_cfg,
                vb.pp(&lm_label),
            )?;
            adapter_layer_order.push(lm_label.clone());
            base_key_map.insert(lm_label, lm_base);
            lm_head
        };

        (final_norm, lm_head)
    };

    // Drop mmap handles to release virtual memory before training step loop
    drop(vb_mmap);
    drop(vb_mmap_cpu);

    trainer
        .init_optimizer(&[])
        .context("init qlora optimizer")?;

    // Standard LoRA init requires B=0 (delta starts at 0 → training begins AT the base
    // model). peft-rs builds lora_b with kaiming (nonzero), so without this the untrained
    // adapter is a ~2.6x-base random perturbation. Checkpoint resume overwrites
    // these with loaded trained weights, so unconditional zeroing here is safe.
    trainer.zero_lora_b().context("zero-init lora_b")?;

    let model = TrainGraphModel::Qwen35(crate::model::Qwen35Model {
        embed_tokens: wte,
        layers: model_layers_qwen35,
        norm: final_norm,
        lm_head,
    });

    // ── Async VoxDB writer ────────────────────────────────────────────────────
    let run_id = config.run_id.clone().unwrap_or_else(|| {
        format!(
            "qlora_{}",
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap_or_default()
                .as_secs()
        )
    });

    let db_tx = db_thread::spawn_training_db_writer(run_id.clone());

    let _ = db_tx.send(TrainingDbEvent::Start {
        run_id: run_id.clone(),
        adapter_tag: config.adapter_tag.clone(),
        model_name: config.base_model.clone(),
        output_dir: out.display().to_string(),
        data_dir: data_dir.display().to_string(),
        planned_steps: Some(total_steps_planned),
    });

    let resume = training_loop::apply_checkpoint_resume(&mut trainer, config, out, pairs.len())
        .context("QLoRA checkpoint resume")?;

    training_loop::preflight_masked_ce_finite(
        &model,
        &bundle,
        &pairs,
        &tokenizer,
        &device,
        &effective_config,
        system_prompt,
        resume.start_epoch,
    )
    .context("QLoRA masked CE numeric preflight")?;

    let result = training_loop::run_training_loop(
        &mut trainer,
        model,
        &bundle,
        resume,
        out,
        &effective_config,
        pairs,
        eval_pairs,
        &tokenizer,
        &device,
        &db_tx,
        &run_id,
        &device_label,
        &train_path,
        system_prompt,
        &adapter_layer_order,
        &base_key_map,
        total_steps_planned,
        total_optimizer_steps_planned,
        warmup_steps,
        computed_contamination,
    );

    if result.is_err() {
        let _ = db_tx.send(TrainingDbEvent::Failed {
            run_id: run_id.clone(),
            global_step: 0,
        });
    }

    result
}

// ce_mask_align / db_thread / epoch_boundary / oom moved to
// vox-plugin-mens-candle-core — byte-for-byte identical to the CUDA plugin's
// copies. `validation` (the 3-line doc-only top-level placeholder, distinct
// from `training_loop::validation`) moved too but nothing in this crate
// names it by path, so it is not re-imported here.
use vox_plugin_mens_candle_core::candle_qlora_train::{
    ce_mask_align, db_thread, epoch_boundary, oom,
};

mod checkpoint_mid;
mod device_select;
mod finalize;
mod training_loop;

#[cfg(test)]
mod tests {
    use super::*;
    use vox_plugin_mens_candle_core::qk_norm::load_qk_norm;

    /// Dense Qwen3 q_norm/k_norm: found from the `_proj.weight` key, returned F32 (the
    /// attention runs the norm in F32 and inference loads it F32), absent => None.
    #[test]
    fn qk_norm_loads_f32_per_head_weight_from_the_proj_key() {
        let dev = Device::Cpu;
        let mut ts = std::collections::HashMap::new();
        let w = Tensor::new(&[1.0f32, 2.0, 3.0, 4.0], &dev).unwrap();
        ts.insert(
            "m.layers.0.self_attn.q_norm.weight".to_string(),
            w.to_dtype(DType::BF16).unwrap(),
        );
        let vb = VarBuilder::from_tensors(ts, DType::BF16, &dev);
        let norm = load_qk_norm(&vb, "m.layers.0.self_attn.q_proj.weight", 4).expect("q_norm");
        assert_eq!(norm.weight().dtype(), DType::F32);
        assert_eq!(norm.weight().dims(), &[4]);
        assert_eq!(
            norm.weight().to_vec1::<f32>().unwrap(),
            [1.0, 2.0, 3.0, 4.0]
        );
        assert!(load_qk_norm(&vb, "m.layers.0.self_attn.k_proj.weight", 4).is_none());
        assert!(load_qk_norm(&vb, "m.layers.0.self_attn.q_proj.weight", 8).is_none());
    }

    /// Serve prefers a real `lm_head.weight` over the embedding matrix when the
    /// checkpoint is untied (`tie_word_embeddings == false`); train must resolve
    /// to the same tensor, not silently derive from `wte`. `wte` and `lm_head`
    /// are built from different RNG seeds so their data provably differs —
    /// asserting against `wte` here would fail if the fix regressed.
    #[test]
    fn untied_lm_head_is_loaded_not_derived_from_embeddings() {
        let device = Device::Cpu;
        let wte = Tensor::randn(0f32, 1f32, (8, 4), &device).unwrap();
        let lm_head = Tensor::randn(5f32, 1f32, (8, 4), &device).unwrap();

        let (resolved, base_key) =
            resolve_lm_head_source(&wte, Some(&lm_head), false, "model.embed_tokens.weight")
                .unwrap();

        let resolved_data = resolved.flatten_all().unwrap().to_vec1::<f32>().unwrap();
        let lm_head_data = lm_head.flatten_all().unwrap().to_vec1::<f32>().unwrap();
        let wte_data = wte.flatten_all().unwrap().to_vec1::<f32>().unwrap();

        assert_eq!(
            resolved_data, lm_head_data,
            "must resolve to lm_head.weight"
        );
        assert_ne!(
            resolved_data, wte_data,
            "must NOT derive from wte when the checkpoint ships an untied head"
        );
        assert_eq!(base_key, "lm_head.weight");
    }

    /// The tied-embeddings fallback (small Qwen3 dense models, and checkpoints
    /// where `lm_head.weight` is genuinely absent) must keep working.
    #[test]
    fn tied_lm_head_falls_back_to_embeddings() {
        let device = Device::Cpu;
        let wte = Tensor::randn(0f32, 1f32, (8, 4), &device).unwrap();
        let lm_head = Tensor::randn(5f32, 1f32, (8, 4), &device).unwrap();

        // tie_word_embeddings == true: ignore a present lm_head.weight.
        let (resolved, base_key) =
            resolve_lm_head_source(&wte, Some(&lm_head), true, "model.embed_tokens.weight")
                .unwrap();
        let resolved_data = resolved.flatten_all().unwrap().to_vec1::<f32>().unwrap();
        let wte_data = wte.flatten_all().unwrap().to_vec1::<f32>().unwrap();
        assert_eq!(resolved_data, wte_data);
        assert_eq!(base_key, "model.embed_tokens.weight");

        // lm_head.weight genuinely absent: fall back regardless of the flag.
        let (resolved, base_key) =
            resolve_lm_head_source(&wte, None, false, "model.embed_tokens.weight").unwrap();
        let resolved_data = resolved.flatten_all().unwrap().to_vec1::<f32>().unwrap();
        assert_eq!(resolved_data, wte_data);
        assert_eq!(base_key, "model.embed_tokens.weight");
    }

    /// `qlora-rs`'s paged-optimizer branch never calls `clip_grad_norm`
    /// (`patches/qlora-rs-1.0.5/src/training.rs`, `self.paged_optimizer` arm),
    /// so `max_grad_norm` is silently ignored whenever the paged optimizer is
    /// active — which is always, absent an explicit override, since that's
    /// the crate's default. `build_train_cfg` must disable it so the
    /// `self.optimizer` branch (which does clip) runs instead, matching CUDA.
    #[test]
    fn metal_train_cfg_disables_paged_optimizer_so_grad_clipping_applies() {
        let config = LoraTrainingConfig::default();
        let cfg = build_train_cfg(&config, 10);
        assert!(
            !cfg.use_paged_optimizer,
            "paged optimizer skips clip_grad_norm entirely; must be disabled"
        );
        assert!((cfg.adapter_config.weight_decay - 0.01).abs() < 1e-12);
        assert_eq!(cfg.adapter_config.max_grad_norm, Some(1.0));

        let custom = LoraTrainingConfig {
            weight_decay: Some(0.05),
            max_grad_norm: Some(0.5),
            ..Default::default()
        };
        let custom_cfg = build_train_cfg(&custom, 10);
        assert!((custom_cfg.adapter_config.weight_decay - 0.05).abs() < 1e-12);
        assert_eq!(custom_cfg.adapter_config.max_grad_norm, Some(0.5));
    }

    /// The big frozen projection weights must load through a CPU-resident
    /// `VarBuilder` (`vb_mmap_cpu`), not the training-device one (`vb_mmap`),
    /// so quantization happens before anything is uploaded to the Metal
    /// device. This proves the underlying property: a `VarBuilder` built on
    /// `Device::Cpu` yields tensors whose `.device()` really is `Device::Cpu`
    /// — distinct from the same weight loaded through a `VarBuilder` on the
    /// real training device — using a real on-disk `.safetensors` fixture,
    /// the same mechanism `vb_mmap_cpu` uses in production.
    #[test]
    fn metal_projection_weights_load_on_cpu_varbuilder() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("fixture.safetensors");

        // Write one small tensor standing in for a q_proj weight.
        let src = Tensor::randn(0f32, 1f32, (4, 4), &Device::Cpu).unwrap();
        src.save_safetensors("q_proj.weight", &path).unwrap();
        let paths = vec![path];

        // Real training device: Metal when available, Cpu fallback in a
        // sandboxed/no-GPU test environment (mirrors device_select.rs).
        let train_device = Device::new_metal(0).unwrap_or(Device::Cpu);

        #[allow(unsafe_code)]
        let vb_mmap_cpu = unsafe {
            VarBuilder::from_mmaped_safetensors(&paths, DType::F32, &Device::Cpu).unwrap()
        };
        #[allow(unsafe_code)]
        let vb_mmap = unsafe {
            VarBuilder::from_mmaped_safetensors(&paths, DType::F32, &train_device).unwrap()
        };

        let w_cpu = vb_mmap_cpu.get((4, 4), "q_proj.weight").unwrap();
        let w_device = vb_mmap.get((4, 4), "q_proj.weight").unwrap();

        assert!(
            matches!(w_cpu.device(), Device::Cpu),
            "vb_mmap_cpu must yield CPU-resident tensors, got {:?}",
            w_cpu.device()
        );
        if !matches!(train_device, Device::Cpu) {
            assert!(
                !matches!(w_device.device(), Device::Cpu),
                "training-device VarBuilder should not yield a CPU tensor when a real \
                 Metal device is present, proving the two builders are distinct"
            );
        }
    }

    /// A non-Metal device (CPU here; also true for CUDA and for a build
    /// without the `metal` feature) must report 0, not a fabricated number —
    /// the same "honest unmeasured" convention `accel_budget::query_accel_budget`
    /// uses on non-macOS.
    #[test]
    fn peak_sampler_on_a_non_metal_device_reports_zero() {
        let sampler = PeakSampler::start(&Device::Cpu, std::time::Duration::from_millis(1));
        // drift-allow(timeout-literal,duplicate-numeric-literal): test fixture duration, not an HTTP request timeout; a shared constant needs a vox-config edge
        std::thread::sleep(std::time::Duration::from_millis(20));
        assert_eq!(sampler.observed_peak_bytes(), 0);
    }
}
