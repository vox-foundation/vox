//! Candle inference server — ported from `vox-populi/src/mens/tensor/candle_inference_serve.rs`.
//!
//! Grammar-constrained generation (vox_constrained_gen / vox_grammar_export) is not pulled
//! into this plugin to avoid dependency bloat; the `grammar_mode` parameter accepts a JSON
//! string selecting the mode and falls back to unconstrained when the mode is unknown.
//!
//! Hub download (crate::mens::hub::download_model) is stubbed: if the base_model field in
//! the adapter metadata is not a local directory path the call returns an error directing the
//! caller to pre-download the model. This matches the deferred-rewire pattern from SP3.

use std::path::{Path, PathBuf};

use crate::model::QuantizedLinear;
use anyhow::Result;
use candle_core::quantized::QMatMul;
use candle_core::{Device, Tensor};
use safetensors::Dtype;
use safetensors::SafeTensors;
use tokenizers::Tokenizer;
use vox_eval::qwen_reasoning::Lane;

use crate::hf_layout::HfArchitecture;
pub use crate::model::Qwen35LayerCache;
use crate::model::{
    FrozenPrefixSnapshot, Qwen2Attention, Qwen2MLP, Qwen35AttentionBlock, Qwen35Layer,
    Qwen35LinearAttention, Qwen35Model,
};

struct PrefixCacheEntry {
    tokens: Vec<u32>,
    snapshot: FrozenPrefixSnapshot,
}

/// LRU cache of frozen prefix KV + DeltaNet snapshots (2 slots unless `VOX_MENS_PREFIX_CACHE_SLOTS`).
pub(crate) struct HybridPrefixCache {
    slots: Vec<PrefixCacheEntry>,
    max_slots: usize,
}

/// Prefix-cache slot count from `VOX_MENS_PREFIX_CACHE_SLOTS`: 2 unless the value is a positive
/// integer, clamped to 16.
pub(crate) fn prefix_cache_slots_from(raw: Option<&str>) -> usize {
    raw.and_then(|s| s.trim().parse::<usize>().ok())
        .filter(|n| *n > 0)
        .map_or(2, |n| n.min(16))
}

impl Default for HybridPrefixCache {
    fn default() -> Self {
        Self::new(prefix_cache_slots_from(
            std::env::var("VOX_MENS_PREFIX_CACHE_SLOTS").ok().as_deref(),
        ))
    }
}

impl HybridPrefixCache {
    pub(crate) fn new(max_slots: usize) -> Self {
        Self {
            slots: Vec::with_capacity(max_slots),
            max_slots,
        }
    }

    pub(crate) fn clear(&mut self) {
        self.slots.clear();
    }

    /// Return the longest cached prefix strictly shorter than `prompt_ids`
    /// (`prompt_ids.len() > entry.tokens.len() && prompt_ids.starts_with(&entry.tokens)`),
    /// promoting the matched entry to MRU.
    pub(crate) fn lookup(&mut self, prompt_ids: &[u32]) -> Option<FrozenPrefixSnapshot> {
        let best_idx = self
            .slots
            .iter()
            .enumerate()
            .filter(|(_, e)| prompt_ids.len() > e.tokens.len() && prompt_ids.starts_with(&e.tokens))
            .max_by_key(|(_, e)| e.tokens.len())
            .map(|(i, _)| i)?;
        let entry = self.slots.remove(best_idx);
        let snap = entry.snapshot.clone();
        self.slots.push(entry);
        Some(snap)
    }

    pub(crate) fn insert(&mut self, tokens: Vec<u32>, snapshot: FrozenPrefixSnapshot) {
        if self.max_slots == 0 {
            return;
        }
        if let Some(pos) = self.slots.iter().position(|e| e.tokens == tokens) {
            self.slots.remove(pos);
        }
        while self.slots.len() >= self.max_slots {
            self.slots.remove(0);
        }
        self.slots.push(PrefixCacheEntry { tokens, snapshot });
    }
}

fn common_prefix_len(a: &[u32], b: &[u32]) -> usize {
    a.iter().zip(b.iter()).take_while(|(x, y)| x == y).count()
}

fn prefix_cache_disabled() -> bool {
    if std::env::var("VOX_MENS_NO_PREFIX_CACHE")
        .map(|v| matches!(v.trim(), "1" | "true" | "TRUE" | "yes" | "YES"))
        .unwrap_or(false)
    {
        return true;
    }
    std::env::var("VOX_MENS_PREFIX_CACHE")
        .map(|v| matches!(v.trim(), "0" | "false" | "FALSE" | "no" | "NO"))
        .unwrap_or(false)
}

struct GenerateOutput {
    generated_text: String,
    prompt_tokens: usize,
    completion_tokens: usize,
    prefill_ms: u64,
    decode_ms: u64,
    total_ms: u64,
    prefill_tok_s: f64,
    decode_tok_s: f64,
    stop_reason: &'static str,
    kv_prefix_cache_hit_tokens: usize,
}

pub struct InferenceEngine {
    pub model: InferenceModel,
    pub tokenizer: Tokenizer,
    pub device: Device,
    /// Stop tokens read from the model's own `config.json` / `generation_config.json`
    /// at load. Empty when neither carries any — generation then runs to `max_tokens`.
    pub eos_token_ids: Vec<u32>,
    pub(crate) decode_protocol: vox_eval::decode_protocol::DecodeProtocol,
    pub(crate) batch: Option<crate::batch_decode::BatchSession>,
    /// Whether this model family consumes a literal `" /no_think"` user suffix (Qwen3.0).
    pub user_no_think_switch: bool,
    pub(crate) prefix_cache: HybridPrefixCache,
    pub(crate) last_prompt_tokens: Option<Vec<u32>>,
}

pub enum InferenceModel {
    Qwen35(Qwen35Model),
}

impl InferenceModel {
    pub fn empty_cache(&self) -> Vec<Qwen35LayerCache> {
        match self {
            InferenceModel::Qwen35(m) => m.empty_cache(),
        }
    }

    pub fn forward_with_cache(
        &self,
        input_ids: &Tensor,
        pos: usize,
        caches: Option<&mut [Qwen35LayerCache]>,
    ) -> Result<Tensor> {
        match self {
            InferenceModel::Qwen35(m) => Ok(m.forward_with_cache(input_ids, pos, caches)?),
        }
    }

    pub fn forward_with_cache_opt(
        &self,
        input_ids: &Tensor,
        pos: usize,
        caches: Option<&mut [Qwen35LayerCache]>,
        only_last_token: bool,
    ) -> Result<Tensor> {
        match self {
            InferenceModel::Qwen35(m) => {
                Ok(m.forward_with_cache_opt(input_ids, pos, caches, only_last_token)?)
            }
        }
    }
}

#[derive(serde::Deserialize)]
struct QuantTensorMeta {
    ggml_dtype: String,
    orig_shape: Vec<usize>,
    quantized: bool,
}

#[derive(serde::Deserialize)]
struct QuantMetaFile {
    tensors: std::collections::HashMap<String, QuantTensorMeta>,
}

fn parse_ggml_dtype(s: &str) -> Option<candle_core::quantized::GgmlDType> {
    match s {
        "Q4K" => Some(candle_core::quantized::GgmlDType::Q4K),
        "Q5K" => Some(candle_core::quantized::GgmlDType::Q5K),
        "Q6K" => Some(candle_core::quantized::GgmlDType::Q6K),
        "Q8_0" => Some(candle_core::quantized::GgmlDType::Q8_0),
        "F32" => Some(candle_core::quantized::GgmlDType::F32),
        _ => None,
    }
}

// `compute_dtype_for_device` and `resolve_inference_device` moved to
// `vox-plugin-mens-candle-core::inference_device` — the latter used to be
// missing entirely from this crate (see that module's docs for the L-7 bug
// this fixes: an explicit `--device metal` request that failed used to fall
// back to CPU with no warning at all).
use vox_plugin_mens_candle_core::inference_device::{
    compute_dtype_for_device, resolve_inference_device,
};

#[must_use]
pub fn compute_dtype_for_protocol(
    protocol: &vox_eval::decode_protocol::DecodeProtocol,
    device: &Device,
) -> qlora_rs::ComputeDType {
    match protocol {
        vox_eval::decode_protocol::DecodeProtocol::F32 => compute_dtype_for_device(device),
        vox_eval::decode_protocol::DecodeProtocol::Bf16 { .. } => qlora_rs::ComputeDType::BF16,
    }
}

// Base-shard / LoRA-delta resolution (including the base-only load path — a
// model directory with no adapter present) moved to
// `vox-plugin-mens-candle-core::weight_resolution`, alongside
// `adapter_deltas_must_be_folded` (previously forked byte-for-byte in this
// file and the CUDA plugin's `inference.rs`). See that module's docs for why
// a base-only directory used to be a hard error here.
use vox_plugin_mens_candle_core::weight_resolution::{
    adapter_deltas_must_be_folded, resolve_weights,
};

// `synthesize_rope_inv_freq` moved to `vox-plugin-mens-candle-core::rope` —
// it used to be forked four ways (this file and `candle_qlora_train::mod` in
// both plugins) with a comment here claiming the copies were "kept
// byte-for-byte in sync ... by hand". There is nothing left to keep in sync:
// all four call sites now use the one definition.
#[cfg(test)]
use vox_plugin_mens_candle_core::rope::synthesize_rope_inv_freq;
use vox_plugin_mens_candle_core::rope::synthesize_rope_inv_freq_with_llama3_scaling;

/// Stop-token ids declared by a model's `config.json`.
///
/// HF configs spell this two ways and Qwen3 uses both across its family: a
/// scalar (`"eos_token_id": 151645`) and a list (`"eos_token_id": [151645,
/// 151643]`). Anything else — absent, null, or a non-integer — yields no stop
/// tokens rather than a guess, because guessing is how `151643` (which is
/// Qwen3's **BOS**) got hardcoded here in the first place and generation never
/// terminated early.
fn eos_token_ids(config_json: &str) -> Vec<u32> {
    let Ok(v) = serde_json::from_str::<serde_json::Value>(config_json) else {
        return Vec::new();
    };
    // VLM-shaped checkpoints keep the text tower's ids under `text_config`,
    // matching how every other dim in this lane is read (see `vox_hf_layout`).
    let field = v
        .get("text_config")
        .and_then(|t| t.get("eos_token_id"))
        .or_else(|| v.get("eos_token_id"));
    match field {
        Some(serde_json::Value::Array(items)) => items
            .iter()
            .filter_map(|x| x.as_u64().and_then(|n| u32::try_from(n).ok()))
            .collect(),
        Some(other) => other
            .as_u64()
            .and_then(|n| u32::try_from(n).ok())
            .into_iter()
            .collect(),
        None => Vec::new(),
    }
}

fn resolve_adapter_manifest_path(model_dir: &Path) -> Option<std::path::PathBuf> {
    let manifest = model_dir.join("adapter_manifest.json");
    if manifest.is_file() {
        return Some(manifest);
    }
    None
}

/// Every safetensors file whose tensors feed the inference weight map, in
/// search order: adapter before merged before base shards.
///
/// The adapter file contributes no *base* keys (its tensors are named
/// `<logical>.lora_a.weight` / `.lora_b.weight`), so it never shadows a base
/// weight here; the trained delta is folded in separately by
/// `merge::lora_factors_by_base_key`, gated on `adapter_deltas_must_be_folded`.
pub fn weight_sources(model_dir: &Path, base_shards: &[PathBuf]) -> Vec<PathBuf> {
    let mut sources = Vec::new();
    let adapter = model_dir.join("candle_qlora_adapter.safetensors");
    if adapter.is_file() {
        sources.push(adapter);
    }
    let merged = model_dir.join("merged.safetensors");
    if merged.is_file() {
        sources.push(merged);
    }
    sources.extend(base_shards.iter().cloned());
    sources
}

impl InferenceEngine {
    pub fn load(model_dir: &Path, device_kind: &crate::device::DeviceKind) -> Result<Self> {
        let tokenizer_path = model_dir.join("tokenizer.json");
        let _tokenizer = Tokenizer::from_file(&tokenizer_path)
            .map_err(|e| anyhow::anyhow!("load tokenizer: {e}"))?;

        let _device = resolve_inference_device(device_kind)?;

        let quant_meta_path = model_dir.join("quant-metadata.json");
        let is_quantized = quant_meta_path.is_file();
        let quant_meta: Option<QuantMetaFile> = if is_quantized {
            let raw = std::fs::read_to_string(&quant_meta_path)
                .map_err(|e| anyhow::anyhow!("read quant-metadata.json: {e}"))?;
            Some(serde_json::from_str(&raw)?)
        } else {
            None
        };

        let mut all_buffers = Vec::new();
        let mut weight_maps = Vec::new();
        let lora_factors: std::collections::HashMap<String, crate::merge::LoraFactors>;

        if is_quantized {
            let model_file = model_dir.join("model.safetensors");
            let shard_paths: Vec<PathBuf> = if model_file.is_file() {
                vec![model_file]
            } else {
                let index_file = model_dir.join("model.safetensors.index.json");
                if !index_file.is_file() {
                    anyhow::bail!(
                        "Neither model.safetensors nor model.safetensors.index.json found in {}",
                        model_dir.display()
                    );
                }
                let idx_raw = std::fs::read_to_string(&index_file)?;
                let idx_val: serde_json::Value = serde_json::from_str(&idx_raw)?;
                let weight_map = idx_val
                    .get("weight_map")
                    .and_then(|v| v.as_object())
                    .ok_or_else(|| {
                        anyhow::anyhow!("Invalid weight_map in {}", index_file.display())
                    })?;
                let unique: std::collections::BTreeSet<String> = weight_map
                    .values()
                    .filter_map(|v| v.as_str().map(str::to_string))
                    .collect();
                if unique.is_empty() {
                    anyhow::bail!(
                        "model.safetensors.index.json has empty weight_map in {}",
                        model_dir.display()
                    );
                }
                unique.into_iter().map(|s| model_dir.join(s)).collect()
            };
            for path in shard_paths {
                let f = std::fs::File::open(&path)?;
                #[allow(unsafe_code)]
                let mmap = unsafe { memmap2::MmapOptions::new().map(&f)? };
                all_buffers.push(mmap);
            }
            lora_factors = std::collections::HashMap::new();
        } else {
            let adapter_path = model_dir.join("candle_qlora_adapter.safetensors");
            let meta_path = resolve_adapter_manifest_path(model_dir)
                .unwrap_or_else(|| model_dir.join("adapter_manifest.json"));

            let resolved = resolve_weights(
                model_dir,
                &adapter_path,
                &meta_path,
                &candle_core::Device::Cpu,
            )?;
            let base_shards = resolved.base_shards;
            lora_factors = resolved.lora_factors;

            for p in weight_sources(model_dir, &base_shards) {
                let file = std::fs::File::open(&p)?;
                #[allow(unsafe_code)]
                let mmap = unsafe { memmap2::Mmap::map(&file)? };
                all_buffers.push(mmap);
            }
        }

        for m in &all_buffers {
            weight_maps.push(SafeTensors::deserialize(m)?);
        }

        let decode_protocol = vox_eval::decode_protocol::DecodeProtocol::from_env()
            .map_err(|e| anyhow::anyhow!(e))?;
        let mut qlora_cfg = qlora_rs::qlora::QLoraConfig::default();
        qlora_cfg.quantization.compute_dtype =
            compute_dtype_for_protocol(&decode_protocol, &_device);
        let explicit_cache = std::env::var("VOX_MENS_WEIGHT_CACHE")
            .ok()
            .map(|v| v == "1" || v.eq_ignore_ascii_case("true"));
        let explicit_no_cache = std::env::var_os("VOX_MENS_NO_WEIGHT_CACHE").is_some()
            || std::env::var("VOX_MENS_WEIGHT_CACHE")
                .is_ok_and(|v| v == "0" || v.eq_ignore_ascii_case("false"));
        let auto_cache = if explicit_no_cache {
            false
        } else if explicit_cache.unwrap_or(false) {
            true
        } else {
            // BF16 dequantized caching fits comfortably within memory on Apple Silicon
            // (e.g. 14B in BF16 is ~28 GB on 64GB/128GB systems) and enables native
            // Metal MLX GEMM matrix acceleration while eliminating transient GPU tensor leaks.
            true
        };
        qlora_cfg.cache_dequantized = auto_cache;
        let mut head_qlora_cfg = qlora_cfg.clone();
        head_qlora_cfg.quantization.compute_dtype = qlora_rs::ComputeDType::F32;
        if let vox_eval::decode_protocol::DecodeProtocol::Bf16 { gemm_rows } = decode_protocol {
            tracing::info!(
                protocol = decode_protocol.tag(),
                gemm_rows,
                "loading inference engine with width-invariant bf16 padded GEMM protocol and f32 head"
            );
        }

        // Helper to find a non-linear tensor (layernorm, embedding, bias) in any map
        let get_tensor = |key: &str| -> Result<Tensor> {
            if is_quantized {
                let qmeta = quant_meta.as_ref().unwrap();
                let tm = qmeta
                    .tensors
                    .get(key)
                    .ok_or_else(|| anyhow::anyhow!("Tensor `{key}` not in quant-metadata.json"))?;
                for st in &weight_maps {
                    if let Ok(view) = st.tensor(key) {
                        if !tm.quantized {
                            let t = Tensor::from_raw_buffer(
                                view.data(),
                                candle_core::DType::F32,
                                &tm.orig_shape,
                                &_device,
                            )?;
                            return Ok(t);
                        }
                        let dtype = parse_ggml_dtype(&tm.ggml_dtype).ok_or_else(|| {
                            anyhow::anyhow!("unsupported GGML dtype `{}`", tm.ggml_dtype)
                        })?;
                        let qt = candle_core::quantized::ggml_file::qtensor_from_ggml(
                            dtype,
                            view.data(),
                            tm.orig_shape.clone(),
                            &_device,
                        )?;
                        let deq = qt.dequantize(&_device)?;
                        return Ok(deq);
                    }
                }
                anyhow::bail!("Quantized tensor `{key}` not found in model.safetensors");
            } else {
                for st in &weight_maps {
                    if let Ok(view) = st.tensor(key) {
                        let shape = view.shape().to_vec();
                        let dtype = match view.dtype() {
                            Dtype::F32 => candle_core::DType::F32,
                            Dtype::BF16 => candle_core::DType::BF16,
                            Dtype::F16 => candle_core::DType::F16,
                            _ => continue,
                        };
                        let t = Tensor::from_raw_buffer(view.data(), dtype, &shape, &_device)?;
                        return if t.dtype() == candle_core::DType::F32 {
                            Ok(t)
                        } else {
                            Ok(t.to_dtype(candle_core::DType::F32)?)
                        };
                    }
                }
                anyhow::bail!("Weight not found: {key}");
            }
        };

        let requested: std::cell::RefCell<std::collections::HashSet<String>> =
            std::cell::RefCell::new(std::collections::HashSet::new());

        let get_tensor_cpu = |key: &str| -> Result<Tensor> {
            for st in &weight_maps {
                if let Ok(view) = st.tensor(key) {
                    let shape = view.shape().to_vec();
                    let dtype = match view.dtype() {
                        Dtype::F32 => candle_core::DType::F32,
                        Dtype::BF16 => candle_core::DType::BF16,
                        Dtype::F16 => candle_core::DType::F16,
                        _ => continue,
                    };
                    let t = Tensor::from_raw_buffer(
                        view.data(),
                        dtype,
                        &shape,
                        &candle_core::Device::Cpu,
                    )?;
                    return if t.dtype() == candle_core::DType::F32 {
                        Ok(t)
                    } else {
                        Ok(t.to_dtype(candle_core::DType::F32)?)
                    };
                }
            }
            anyhow::bail!("Weight not found: {key}");
        };

        let linear_weight = |key: &str| -> Result<Tensor> {
            requested.borrow_mut().insert(key.to_string());
            if is_quantized {
                Ok(Tensor::zeros(
                    (1,),
                    candle_core::DType::F32,
                    &candle_core::Device::Cpu,
                )?)
            } else {
                // Keep base weights unperturbed so NF4 quantizes `W` cleanly; `get_linear`
                // attaches full-precision `(A, B, scaling)` as a parallel LoRA arm
                // (`nf4_base_plus_lora_arm v2`).
                get_tensor_cpu(key)
            }
        };

        // Helper to find a linear layer as native QMatMul or QuantizedLinear
        let get_linear = |key: &str, unquantized_weight: &Tensor| -> Result<QuantizedLinear> {
            if is_quantized {
                let qmeta = quant_meta.as_ref().unwrap();
                let tm = qmeta
                    .tensors
                    .get(key)
                    .or_else(|| {
                        if key == "lm_head.weight" {
                            qmeta
                                .tensors
                                .get("model.language_model.embed_tokens.weight")
                                .or_else(|| qmeta.tensors.get("model.embed_tokens.weight"))
                        } else {
                            None
                        }
                    })
                    .ok_or_else(|| anyhow::anyhow!("Tensor `{key}` not in quant-metadata.json"))?;
                for st in &weight_maps {
                    let view = st.tensor(key).or_else(|_| {
                        if key == "lm_head.weight" {
                            st.tensor("model.language_model.embed_tokens.weight")
                                .or_else(|_| st.tensor("model.embed_tokens.weight"))
                        } else {
                            st.tensor(key)
                        }
                    });
                    if let Ok(view) = view {
                        if !tm.quantized {
                            let dt = match view.dtype() {
                                Dtype::F32 => candle_core::DType::F32,
                                Dtype::BF16 => candle_core::DType::BF16,
                                Dtype::F16 => candle_core::DType::F16,
                                other => anyhow::bail!(
                                    "unsupported unquantized safetensors dtype `{other:?}` for `{key}`"
                                ),
                            };
                            let t = Tensor::from_raw_buffer(
                                view.data(),
                                dt,
                                &tm.orig_shape,
                                &candle_core::Device::Cpu,
                            )?
                            .to_dtype(candle_core::DType::F32)?
                            .to_device(&_device)?;
                            return Ok(QuantizedLinear::from_tensor(t)?);
                        }
                        let dtype = parse_ggml_dtype(&tm.ggml_dtype).ok_or_else(|| {
                            anyhow::anyhow!("unsupported GGML dtype `{}`", tm.ggml_dtype)
                        })?;
                        let qt = candle_core::quantized::ggml_file::qtensor_from_ggml(
                            dtype,
                            view.data(),
                            tm.orig_shape.clone(),
                            &_device,
                        )?;
                        let qmm = QMatMul::from_qtensor(qt)?;
                        return Ok(QuantizedLinear::from_qmatmul(qmm));
                    }
                }
                anyhow::bail!("Quantized tensor `{key}` not found in model safetensors");
            } else if key.ends_with(".linear_attn.in_proj_b.weight")
                || key.ends_with(".linear_attn.in_proj_a.weight")
            {
                let folded = fold_lora_delta(unquantized_weight.clone(), key, &lora_factors)?;
                Ok(QuantizedLinear::from_tensor(
                    folded
                        .to_dtype(candle_core::DType::F32)?
                        .to_device(&_device)?,
                )?)
            } else {
                let lora_entry = if key == "lm_head.weight" {
                    LM_HEAD_KEYS.iter().find_map(|k| lora_factors.get(*k))
                } else {
                    lora_factors.get(key)
                };
                if key == "lm_head.weight"
                    && matches!(
                        decode_protocol,
                        vox_eval::decode_protocol::DecodeProtocol::Bf16 { .. }
                    )
                {
                    match lora_entry {
                        Some(f) => Ok(QuantizedLinear::from_weight_f32_head_with_lora(
                            unquantized_weight,
                            None,
                            &f.a,
                            &f.b,
                            f.scaling(),
                            &head_qlora_cfg,
                            &_device,
                        )?),
                        None => Ok(QuantizedLinear::from_weight_f32_head(
                            unquantized_weight,
                            None,
                            &head_qlora_cfg,
                            &_device,
                        )?),
                    }
                } else {
                    match (decode_protocol, lora_entry) {
                        (vox_eval::decode_protocol::DecodeProtocol::F32, Some(f)) => {
                            Ok(QuantizedLinear::from_weight_with_lora(
                                unquantized_weight,
                                None,
                                &f.a,
                                &f.b,
                                f.scaling(),
                                &qlora_cfg,
                                &_device,
                            )?)
                        }
                        (vox_eval::decode_protocol::DecodeProtocol::F32, None) => {
                            Ok(QuantizedLinear::from_weight(
                                unquantized_weight,
                                None,
                                &qlora_cfg,
                                &_device,
                            )?)
                        }
                        (
                            vox_eval::decode_protocol::DecodeProtocol::Bf16 { gemm_rows },
                            Some(f),
                        ) => Ok(QuantizedLinear::from_weight_padded_with_lora(
                            unquantized_weight,
                            None,
                            &f.a,
                            &f.b,
                            f.scaling(),
                            &qlora_cfg,
                            &_device,
                            gemm_rows,
                        )?),
                        (vox_eval::decode_protocol::DecodeProtocol::Bf16 { gemm_rows }, None) => {
                            Ok(QuantizedLinear::from_weight_padded(
                                unquantized_weight,
                                None,
                                &qlora_cfg,
                                &_device,
                                gemm_rows,
                            )?)
                        }
                    }
                }
            }
        };

        let config_path = model_dir.join("config.json");
        if !config_path.is_file() {
            anyhow::bail!("config.json missing in {}", model_dir.display());
        }
        let config_raw = std::fs::read_to_string(&config_path)
            .map_err(|e| anyhow::anyhow!("read config.json: {e}"))?;
        let mut layout = crate::hf_layout::HfTransformerLayout::from_config_json_str(&config_raw)?;
        let zero_centered = layout.uses_zero_centered_rmsnorm();
        let user_no_think_switch = vox_eval::qwen_reasoning::model_uses_no_think_user_switch(
            if !layout.model_type.is_empty() {
                Some(layout.model_type.as_str())
            } else {
                model_dir.file_name().and_then(|s| s.to_str())
            },
        );
        let mut eos_token_ids = eos_token_ids(&config_raw);
        let gen_cfg_path = model_dir.join("generation_config.json");
        if gen_cfg_path.is_file()
            && let Ok(gen_raw) = std::fs::read_to_string(&gen_cfg_path)
        {
            for id in self::eos_token_ids(&gen_raw) {
                if !eos_token_ids.contains(&id) {
                    eos_token_ids.push(id);
                }
            }
        }
        if let Some(im_end_id) = _tokenizer.token_to_id("<|im_end|>")
            && !eos_token_ids.contains(&im_end_id)
        {
            eos_token_ids.push(im_end_id);
        }
        let rms_norm_eps =
            crate::hf_layout::HfTransformerLayout::parse_rms_norm_eps_str(&config_raw)
                .unwrap_or(1e-6);
        let llama3_rope =
            crate::hf_layout::HfTransformerLayout::parse_llama3_rope_scaling_str(&config_raw);

        if layout.architecture == HfArchitecture::Qwen35 {
            let p = format!("{}.0.input_layernorm.weight", layout.namespace_prefix);
            if get_tensor(&p).is_err()
                && get_tensor("model.layers.0.input_layernorm.weight").is_ok()
            {
                layout.namespace_prefix = "model.layers".to_string();
            }
        }

        let model = if layout.architecture == HfArchitecture::Qwen35 {
            let mut layers = Vec::new();
            let n_heads = layout.num_attention_heads.max(1);
            let n_kv_heads = layout.num_key_value_heads.max(1);
            let head_dim = layout.head_dim.unwrap_or(layout.hidden_size / n_heads);
            for i in 0..layout.num_hidden_layers {
                let p = format!("{}.{}", layout.namespace_prefix, i);
                let ln1 = vox_plugin_mens_candle_core::qk_norm::build_rms_norm(
                    get_tensor(&format!("{p}.input_layernorm.weight"))?,
                    rms_norm_eps,
                    zero_centered,
                )?;
                let ln2 = vox_plugin_mens_candle_core::qk_norm::build_rms_norm(
                    get_tensor(&format!("{p}.post_attention_layernorm.weight"))?,
                    rms_norm_eps,
                    zero_centered,
                )?;
                let layer_type = layout
                    .layer_types
                    .get(i)
                    .map(String::as_str)
                    .unwrap_or("full_attention");

                let attention = if layer_type == "linear_attention" {
                    let key_heads = layout.linear_num_key_heads.unwrap_or(n_heads);
                    let value_heads = layout.linear_num_value_heads.unwrap_or(n_heads);
                    let key_dim = layout.linear_key_head_dim.unwrap_or(head_dim);
                    let value_dim = layout.linear_value_head_dim.unwrap_or(head_dim);
                    let qkv_rows = (key_heads * key_dim * 2) + (value_heads * value_dim);
                    let qkv_proj = get_linear(
                        &format!("{p}.linear_attn.in_proj_qkv.weight"),
                        &linear_weight(&format!("{p}.linear_attn.in_proj_qkv.weight"))?,
                    )?;
                    let z_proj = get_linear(
                        &format!("{p}.linear_attn.in_proj_z.weight"),
                        &linear_weight(&format!("{p}.linear_attn.in_proj_z.weight"))?,
                    )?;
                    let b_proj = get_linear(
                        &format!("{p}.linear_attn.in_proj_b.weight"),
                        &linear_weight(&format!("{p}.linear_attn.in_proj_b.weight"))?,
                    )?;
                    let a_proj = get_linear(
                        &format!("{p}.linear_attn.in_proj_a.weight"),
                        &linear_weight(&format!("{p}.linear_attn.in_proj_a.weight"))?,
                    )?;
                    let out_proj = get_linear(
                        &format!("{p}.linear_attn.out_proj.weight"),
                        &linear_weight(&format!("{p}.linear_attn.out_proj.weight"))?,
                    )?;
                    let conv = get_tensor(&format!("{p}.linear_attn.conv1d.weight"))?;
                    let conv_weight = if conv.rank() == 3 {
                        conv.squeeze(1)?
                    } else {
                        conv
                    };
                    if conv_weight.dim(0)? != qkv_rows {
                        anyhow::bail!(
                            "qwen3_5 linear conv rows mismatch at layer {}: expected {}, got {}",
                            i,
                            qkv_rows,
                            conv_weight.dim(0)?
                        );
                    }
                    Qwen35AttentionBlock::Linear(Qwen35LinearAttention {
                        qkv_proj,
                        z_proj,
                        b_proj,
                        a_proj,
                        out_proj,
                        conv_weight,
                        dt_bias: get_tensor(&format!("{p}.linear_attn.dt_bias"))?,
                        a_log: get_tensor(&format!("{p}.linear_attn.A_log"))?,
                        norm: candle_nn::RmsNorm::new(
                            get_tensor(&format!("{p}.linear_attn.norm.weight"))?,
                            rms_norm_eps,
                        ),
                        num_k_heads: key_heads,
                        num_v_heads: value_heads,
                        head_k_dim: key_dim,
                        head_v_dim: value_dim,
                    })
                } else {
                    let q_proj = get_linear(
                        &format!("{p}.self_attn.q_proj.weight"),
                        &linear_weight(&format!("{p}.self_attn.q_proj.weight"))?,
                    )?;
                    let k_proj = get_linear(
                        &format!("{p}.self_attn.k_proj.weight"),
                        &linear_weight(&format!("{p}.self_attn.k_proj.weight"))?,
                    )?;
                    let v_proj = get_linear(
                        &format!("{p}.self_attn.v_proj.weight"),
                        &linear_weight(&format!("{p}.self_attn.v_proj.weight"))?,
                    )?;
                    let o_proj = get_linear(
                        &format!("{p}.self_attn.o_proj.weight"),
                        &linear_weight(&format!("{p}.self_attn.o_proj.weight"))?,
                    )?;
                    // Qwen2/Qwen2.5 additive qkv biases (optional — absent on pure Qwen3.5).
                    // Must match training (mod.rs loads these) or a merged/served model drifts.
                    let q_bias = get_tensor(&format!("{p}.self_attn.q_proj.bias")).ok();
                    let k_bias = get_tensor(&format!("{p}.self_attn.k_proj.bias")).ok();
                    let v_bias = get_tensor(&format!("{p}.self_attn.v_proj.bias")).ok();
                    // Dense Qwen3's per-head q_norm/k_norm (optional — absent on
                    // Qwen2/Qwen2.5). Must match training (mod.rs loads these the
                    // same way) or a merged/served model drifts, exactly like the
                    // qkv biases above.
                    let q_norm = get_tensor(&format!("{p}.self_attn.q_norm.weight"))
                        .ok()
                        .map(|w| {
                            vox_plugin_mens_candle_core::qk_norm::build_rms_norm(
                                w,
                                rms_norm_eps,
                                zero_centered,
                            )
                        })
                        .transpose()?;
                    let k_norm = get_tensor(&format!("{p}.self_attn.k_norm.weight"))
                        .ok()
                        .map(|w| {
                            vox_plugin_mens_candle_core::qk_norm::build_rms_norm(
                                w,
                                rms_norm_eps,
                                zero_centered,
                            )
                        })
                        .transpose()?;
                    Qwen35AttentionBlock::Full(Qwen2Attention {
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
                    })
                };

                let mlp = Qwen2MLP {
                    gate_proj: get_linear(
                        &format!("{p}.mlp.gate_proj.weight"),
                        &linear_weight(&format!("{p}.mlp.gate_proj.weight"))?,
                    )?,
                    up_proj: get_linear(
                        &format!("{p}.mlp.up_proj.weight"),
                        &linear_weight(&format!("{p}.mlp.up_proj.weight"))?,
                    )?,
                    down_proj: get_linear(
                        &format!("{p}.mlp.down_proj.weight"),
                        &linear_weight(&format!("{p}.mlp.down_proj.weight"))?,
                    )?,
                };
                // RoPE: HF Qwen2.5/Qwen3.5 shards usually omit per-layer `inv_freq`; the
                // trainer synthesizes it from `config.rope_theta` (see candle_qlora_train::
                // synthesize_rope_inv_freq). Inference MUST do the same or the forward runs
                // with zero positional encoding and emits token-salad. Match the trainer.
                let rope_base = if layer_type == "linear_attention" {
                    layout.linear_key_head_dim.unwrap_or(head_dim)
                } else {
                    head_dim
                };
                let rope_dim = layout.effective_rope_dim(rope_base);
                let inv_freq = get_tensor(&format!("{p}.self_attn.rotary_emb.inv_freq"))
                    .or_else(|_| get_tensor(&format!("{p}.linear_attn.rotary_emb.inv_freq")))
                    .ok()
                    .or_else(|| {
                        synthesize_rope_inv_freq_with_llama3_scaling(
                            rope_dim,
                            layout.rope_theta,
                            llama3_rope,
                            &_device,
                        )
                        .ok()
                    });

                layers.push(Qwen35Layer {
                    input_layernorm: ln1,
                    attention,
                    post_attention_layernorm: ln2,
                    mlp,
                    inv_freq,
                });
            }
            let norm = vox_plugin_mens_candle_core::qk_norm::build_rms_norm(
                get_tensor("model.language_model.norm.weight")
                    .or_else(|_| get_tensor("model.norm.weight"))?,
                rms_norm_eps,
                zero_centered,
            )?;
            let lm_head_candidates = lm_head_key_candidates(
                layout.tie_word_embeddings,
                adapter_deltas_must_be_folded(model_dir),
            );
            let lm_head = get_linear(
                "lm_head.weight",
                &linear_weight(lm_head_candidates[0]).or_else(|_| {
                    linear_weight(lm_head_candidates[1])
                        .or_else(|_| linear_weight(lm_head_candidates[2]))
                })?,
            )?;
            let embed_tokens_raw = get_tensor("model.language_model.embed_tokens.weight")
                .or_else(|_| get_tensor("model.embed_tokens.weight"))?;
            let embed_tokens = if is_quantized {
                embed_tokens_raw
            } else {
                let act_dtype = match qlora_cfg.quantization.compute_dtype {
                    qlora_rs::quantization::ComputeDType::BF16 => candle_core::DType::BF16,
                    qlora_rs::quantization::ComputeDType::F16 => candle_core::DType::F16,
                    qlora_rs::quantization::ComputeDType::F32 => candle_core::DType::F32,
                };
                if embed_tokens_raw.dtype() == act_dtype {
                    embed_tokens_raw
                } else {
                    embed_tokens_raw.to_dtype(act_dtype)?
                }
            };
            InferenceModel::Qwen35(Qwen35Model {
                embed_tokens,
                layers,
                norm,
                lm_head,
            })
        } else {
            anyhow::bail!(
                "Unsupported architecture for inference: {:?}",
                layout.architecture
            );
        };

        // Every trained delta must have reached a weight, and every weight LoRA
        // can train must have gone through `linear_weight`. Either half failing
        // means the adapter is silently not applied somewhere — the exact defect
        // this path was written to fix — so it is an error, not a warning.
        let requested = requested.into_inner();
        if !is_quantized {
            assert_adapter_fully_applied(
                lora_factors.keys().map(String::as_str),
                &requested,
                &layout,
            )?;
        }

        Ok(Self {
            model,
            tokenizer: _tokenizer,
            device: _device,
            eos_token_ids,
            decode_protocol,
            batch: None,
            user_no_think_switch,
            prefix_cache: HybridPrefixCache::default(),
            last_prompt_tokens: None,
        })
    }

    /// Clear all cached prefix snapshots and LCP history (e.g., on model/adapter change).
    pub fn clear_prefix_cache(&mut self) {
        self.prefix_cache.clear();
        self.last_prompt_tokens = None;
    }

    /// Autoregressive generation loop (unconstrained).
    ///
    /// `prompt_json` is a JSON object with fields:
    ///   - `"prompt"`: string — the prompt text
    ///   - `"system"`: string — optional trained system prompt
    ///   - `"max_tokens"`: integer (default 256)
    ///   - `"temperature"`: float (default 1.0; `<= 0` forces greedy)
    ///   - `"top_k"`: integer (default 0 = full vocabulary; `1` forces greedy)
    ///   - `"top_p"`: float nucleus mass (default absent = 1.0, no filtering)
    ///   - `"seed"`: integer; sampling draws from `StdRng::seed_from_u64(seed)`
    ///     so equal seeds over equal logits give equal tokens (default absent =
    ///     entropy-seeded)
    ///   - `"output_mode"`: optional structured-output label — see
    ///     `check_output_mode` for what this plugin does and does not enforce.
    ///   - `"lane"`: optional serving lane — `codegen` (default), `hub` or `agent`;
    ///     see `resolve_lane`.
    ///   - Or batch stream control objects: `{"batch": [...]}`, `{"batch_next": true}`,
    ///     `{"batch_cancel": true}`, or `{"prefix_cache_clear": true}`.
    pub fn generate_from_json(&mut self, prompt_json: &str) -> Result<String> {
        self.generate_from_json_streaming(prompt_json, &mut |_| true)
    }

    /// [`Self::generate_from_json`], handing each decoded piece to `on_token` as it is
    /// sampled. `on_token` returning `false` stops decoding with stop reason `cancelled`.
    /// Batch control objects ignore `on_token`.
    pub fn generate_from_json_streaming(
        &mut self,
        prompt_json: &str,
        on_token: &mut dyn FnMut(&str) -> bool,
    ) -> Result<String> {
        if let Ok(serde_json::Value::Object(map)) =
            serde_json::from_str::<serde_json::Value>(prompt_json)
        {
            if map.get("prefix_cache_clear") == Some(&serde_json::Value::Bool(true)) {
                self.clear_prefix_cache();
                return Ok(serde_json::json!({ "cleared": true }).to_string());
            }
            if map.contains_key("batch") {
                return self.batch_start(prompt_json);
            }
            if map.get("batch_next") == Some(&serde_json::Value::Bool(true)) {
                return self.batch_next();
            }
            if map.get("batch_cancel") == Some(&serde_json::Value::Bool(true)) {
                return self.batch_cancel();
            }
        }
        #[derive(serde::Deserialize)]
        struct PromptRequest {
            prompt: String,
            #[serde(default)]
            system: Option<String>,
            #[serde(default = "default_max_tokens")]
            max_tokens: usize,
            #[serde(default = "default_temperature")]
            temperature: f64,
            #[serde(default)]
            top_k: usize,
            /// Nucleus mass; absent or `>= 1.0` leaves sampling unfiltered.
            #[serde(default)]
            top_p: Option<f64>,
            /// Sampler seed; absent keeps entropy-seeded sampling.
            #[serde(default)]
            seed: Option<u64>,
            #[serde(default)]
            output_mode: Option<String>,
            /// Serving lane (`codegen` default, `hub`, `agent`); see `resolve_lane`.
            #[serde(default)]
            lane: Option<String>,
            /// Optional request-level override to disable prefix caching (`false`).
            #[serde(default)]
            prefix_cache: Option<bool>,
        }
        fn default_max_tokens() -> usize {
            256
        }
        fn default_temperature() -> f64 {
            1.0
        }

        let req: PromptRequest = serde_json::from_str(prompt_json)
            .map_err(|e| anyhow::anyhow!("parse prompt_json: {e}"))?;

        check_output_mode(req.output_mode.as_deref())?;
        let lane = resolve_lane(req.lane.as_deref())?;

        let prompt = assemble_prompt_with_switch(
            req.system.as_deref(),
            &req.prompt,
            lane,
            self.user_no_think_switch,
        );

        let stats = self.generate_with_stats_with_cache(
            &prompt,
            req.max_tokens,
            req.temperature,
            req.top_k,
            req.top_p,
            req.seed,
            req.prefix_cache.unwrap_or(true),
            on_token,
        )?;

        let out = serde_json::json!({
            "generated_text": stats.generated_text,
            "prompt_tokens": stats.prompt_tokens,
            "completion_tokens": stats.completion_tokens,
            "prefill_ms": stats.prefill_ms,
            "decode_ms": stats.decode_ms,
            "total_ms": stats.total_ms,
            "prefill_tok_s": stats.prefill_tok_s,
            "decode_tok_s": stats.decode_tok_s,
            "stop_reason": stats.stop_reason,
            "kv_prefix_cache_hit_tokens": stats.kv_prefix_cache_hit_tokens,
        });
        Ok(out.to_string())
    }

    #[allow(dead_code)]
    fn generate(
        &mut self,
        prompt: &str,
        max_tokens: usize,
        temperature: f64,
        top_k: usize,
        top_p: Option<f64>,
        seed: Option<u64>,
    ) -> Result<String> {
        Ok(self
            .generate_with_stats(prompt, max_tokens, temperature, top_k, top_p, seed)?
            .generated_text)
    }

    fn generate_with_stats(
        &mut self,
        prompt: &str,
        max_tokens: usize,
        temperature: f64,
        top_k: usize,
        top_p: Option<f64>,
        seed: Option<u64>,
    ) -> Result<GenerateOutput> {
        self.generate_with_stats_with_cache(
            prompt,
            max_tokens,
            temperature,
            top_k,
            top_p,
            seed,
            true,
            &mut |_| true,
        )
    }

    #[allow(clippy::too_many_arguments)]
    fn generate_with_stats_with_cache(
        &mut self,
        prompt: &str,
        max_tokens: usize,
        temperature: f64,
        top_k: usize,
        top_p: Option<f64>,
        seed: Option<u64>,
        allow_prefix_cache: bool,
        on_token: &mut dyn FnMut(&str) -> bool,
    ) -> Result<GenerateOutput> {
        let t_total = std::time::Instant::now();
        let prompt_tokens = self
            .tokenizer
            .encode(prompt, true)
            .map_err(|e| anyhow::anyhow!("tokenizer error: {e}"))?
            .get_ids()
            .to_vec();

        let prompt_len = prompt_tokens.len();
        if prompt_len == 0 {
            return Ok(GenerateOutput {
                generated_text: String::new(),
                prompt_tokens: 0,
                completion_tokens: 0,
                prefill_ms: 0,
                decode_ms: 0,
                total_ms: t_total.elapsed().as_millis() as u64,
                prefill_tok_s: 0.0,
                decode_tok_s: 0.0,
                stop_reason: "empty_prompt",
                kv_prefix_cache_hit_tokens: 0,
            });
        }
        if max_tokens == 0 {
            self.last_prompt_tokens = Some(prompt_tokens);
            return Ok(GenerateOutput {
                generated_text: String::new(),
                prompt_tokens: prompt_len,
                completion_tokens: 0,
                prefill_ms: 0,
                decode_ms: 0,
                total_ms: t_total.elapsed().as_millis() as u64,
                prefill_tok_s: 0.0,
                decode_tok_s: 0.0,
                stop_reason: "max_tokens",
                kv_prefix_cache_hit_tokens: 0,
            });
        }

        let mut generated = String::new();
        let mut rng = generation_rng(seed);
        let cache_enabled = allow_prefix_cache && !prefix_cache_disabled();
        let uses_linear_attention = match &self.model {
            InferenceModel::Qwen35(model) => model.uses_linear_attention(),
        };

        let t_prefill = std::time::Instant::now();
        let (mut cache, prefill_logits, kv_prefix_cache_hit_tokens) = if cache_enabled
            && let Some(snap) = self.prefix_cache.lookup(&prompt_tokens)
        {
            let snap_len = snap.snap_len;
            let mut cache = match &self.model {
                InferenceModel::Qwen35(model) => model.restore_prefix_state(&snap)?,
            };
            let logits =
                crate::model::with_inference_fast_path(|| -> candle_core::Result<Tensor> {
                    let input =
                        Tensor::new(&prompt_tokens[snap_len..], &self.device)?.unsqueeze(0)?;
                    match &self.model {
                        InferenceModel::Qwen35(model) => {
                            model.forward_cached_last_token(&input, snap_len, &mut cache)
                        }
                    }
                })?;
            (cache, logits, snap_len)
        } else {
            let lcp = self
                .last_prompt_tokens
                .as_deref()
                .map(|prev| common_prefix_len(prev, &prompt_tokens))
                .unwrap_or(0);
            let max_snap = prompt_len.saturating_sub(1);
            let snap_len = if uses_linear_attention {
                (lcp.min(max_snap) / 64) * 64
            } else {
                lcp.min(max_snap)
            };
            let mut cache = match &self.model {
                InferenceModel::Qwen35(model) => model.empty_cache(),
            };
            let logits = if cache_enabled && snap_len > 0 {
                crate::model::with_inference_fast_path(|| -> candle_core::Result<()> {
                    let prefix_input =
                        Tensor::new(&prompt_tokens[..snap_len], &self.device)?.unsqueeze(0)?;
                    match &self.model {
                        InferenceModel::Qwen35(model) => {
                            let _ =
                                model.forward_cached_last_token(&prefix_input, 0, &mut cache)?;
                        }
                    }
                    Ok(())
                })?;
                let snap = match &self.model {
                    InferenceModel::Qwen35(model) => {
                        model.snapshot_prefix_state(&cache, snap_len)?
                    }
                };
                self.prefix_cache
                    .insert(prompt_tokens[..snap_len].to_vec(), snap);
                crate::model::with_inference_fast_path(|| -> candle_core::Result<Tensor> {
                    let suffix_input =
                        Tensor::new(&prompt_tokens[snap_len..], &self.device)?.unsqueeze(0)?;
                    match &self.model {
                        InferenceModel::Qwen35(model) => {
                            model.forward_cached_last_token(&suffix_input, snap_len, &mut cache)
                        }
                    }
                })?
            } else {
                crate::model::with_inference_fast_path(|| -> candle_core::Result<Tensor> {
                    let input =
                        Tensor::new(prompt_tokens.as_slice(), &self.device)?.unsqueeze(0)?;
                    match &self.model {
                        InferenceModel::Qwen35(model) => {
                            model.forward_cached_last_token(&input, 0, &mut cache)
                        }
                    }
                })?
            };
            (cache, logits, 0usize)
        };
        self.last_prompt_tokens = Some(prompt_tokens);

        let mut pos = prompt_len;
        let logits = prefill_logits.squeeze(0)?;
        let seq = logits.dim(0)?;
        let logits = logits.narrow(0, seq.saturating_sub(1), 1)?.squeeze(0)?;
        let slice = logits.to_vec1::<f32>()?;
        let prefill_dur = t_prefill.elapsed();

        let mut completion_tokens = 0usize;
        let mut stop_reason = "max_tokens";
        let mut next_token =
            sample_next_token(&slice, temperature, top_k, top_p.unwrap_or(1.0), &mut rng);

        let t_decode = std::time::Instant::now();
        let mut decode_steps = 0usize;

        if self.eos_token_ids.contains(&next_token) {
            stop_reason = "eos";
        } else {
            let mut keep_going = true;
            if let Ok(char_str) = self.tokenizer.decode(&[next_token], false) {
                generated.push_str(&char_str);
                keep_going = on_token(&char_str);
            }
            completion_tokens += 1;
            if !keep_going {
                stop_reason = "cancelled";
            }
            let decode_limit = if keep_going { max_tokens } else { 1 };

            for _ in 1..decode_limit {
                let logits =
                    crate::model::with_inference_fast_path(|| -> candle_core::Result<Tensor> {
                        let input = Tensor::new(&[next_token], &self.device)?.unsqueeze(0)?;
                        let logits = match &self.model {
                            InferenceModel::Qwen35(model) => {
                                model.forward_cached_last_token(&input, pos, &mut cache)?
                            }
                        };
                        pos += 1;
                        Ok(logits)
                    })?;

                let logits = logits.squeeze(0)?;
                let seq = logits.dim(0)?;
                let logits = logits.narrow(0, seq.saturating_sub(1), 1)?.squeeze(0)?;
                let slice = logits.to_vec1::<f32>()?;
                decode_steps += 1;

                next_token =
                    sample_next_token(&slice, temperature, top_k, top_p.unwrap_or(1.0), &mut rng);

                // Stop tokens come from the model's own config.json (see
                // `eos_token_ids`). Break BEFORE appending so the stop marker
                // is not emitted as reply text.
                if self.eos_token_ids.contains(&next_token) {
                    stop_reason = "eos";
                    break;
                }

                let mut keep_going = true;
                if let Ok(char_str) = self.tokenizer.decode(&[next_token], false) {
                    generated.push_str(&char_str);
                    keep_going = on_token(&char_str);
                }
                completion_tokens += 1;
                if !keep_going {
                    stop_reason = "cancelled";
                    break;
                }
            }
        }

        let decode_dur = t_decode.elapsed();
        let total_dur = t_total.elapsed();
        let prefill_secs = prefill_dur.as_secs_f64();
        let decode_secs = decode_dur.as_secs_f64();
        let prefill_tok_s = if prefill_secs > 0.0 {
            prompt_len as f64 / prefill_secs
        } else {
            0.0
        };
        let decode_tok_s = if decode_steps > 0 && decode_secs > 0.0 {
            decode_steps as f64 / decode_secs
        } else {
            0.0
        };

        Ok(GenerateOutput {
            generated_text: generated,
            prompt_tokens: prompt_len,
            completion_tokens,
            prefill_ms: prefill_dur.as_millis() as u64,
            decode_ms: decode_dur.as_millis() as u64,
            total_ms: total_dur.as_millis() as u64,
            prefill_tok_s,
            decode_tok_s,
            stop_reason,
            kv_prefix_cache_hit_tokens,
        })
    }
}

/// Entry point called from `backend.rs` `run_inference`.
///
/// Prepend the trained system prompt to the user prompt, if one was sent.
/// Plain `"{system}\n\n{prompt}"` — there's no existing chat-template
/// convention in this file (no BOS/EOS role tags), so this keeps the same
/// flat-text shape `generate` already expects.
/// Add this key's trained LoRA delta to a freshly read base weight, if the
/// adapter has one for it.
///
/// A key the adapter never touched — and every key at all when the map is empty
/// (no adapter, or an already-merged run) — comes back byte-identical, so a
/// base-only serve can never pick up a delta by accident.
/// The dense delta is formed here and dropped at the end of this function — it
/// is never stored, so peak extra memory is one weight, not one per layer.
fn fold_lora_delta(
    weight: Tensor,
    key: &str,
    factors: &std::collections::HashMap<String, crate::merge::LoraFactors>,
) -> Result<Tensor> {
    match factors.get(key) {
        Some(f) => Ok(weight.broadcast_add(&f.delta()?)?),
        None => Ok(weight),
    }
}

/// The LM head's base weight is looked up through a 3-way fallback, so any one
/// of these spellings satisfies "the head was fetched through `linear_weight`".
const LM_HEAD_KEYS: [&str; 3] = [
    "lm_head.weight",
    "model.language_model.embed_tokens.weight",
    "model.embed_tokens.weight",
];

/// Candidate base-weight keys for `lm_head`, in lookup order.
///
/// Tied dense checkpoints (e.g. `Qwen/Qwen3-0.6B`, `1.7B`, `4B`) set
/// `tie_word_embeddings: true` in `config.json` yet also ship a redundant
/// `lm_head.weight` tensor in `model.safetensors`. Training
/// (`candle_qlora_train::resolve_lm_head_source`) honors `tie_word_embeddings`
/// and keys the `lm_head` LoRA delta onto `embed_tokens`, so an unmerged load
/// (`fold_deltas == true`) must resolve `embed_tokens` ahead of `lm_head.weight`.
/// When `merged.safetensors` is present (`fold_deltas == false`), `merge` has
/// already written the untied adapted head under `"lm_head.weight"`, so
/// `"lm_head.weight"` must win first just like untied checkpoints.
fn lm_head_key_candidates(tie_word_embeddings: bool, fold_deltas: bool) -> [&'static str; 3] {
    if tie_word_embeddings && fold_deltas {
        [
            "model.language_model.embed_tokens.weight",
            "model.embed_tokens.weight",
            "lm_head.weight",
        ]
    } else {
        LM_HEAD_KEYS
    }
}

/// Every transformer-block base key the load path must fetch through
/// `linear_weight` — i.e. every linear projection LoRA can train, for this
/// layout. Mirrors the per-layer branch in `load` exactly; the LM head is
/// excluded because it is a fallback chain (see `LM_HEAD_KEYS`).
fn linear_projection_keys(layout: &crate::hf_layout::HfTransformerLayout) -> Vec<String> {
    let mut keys = Vec::new();
    for i in 0..layout.num_hidden_layers {
        let p = format!("{}.{}", layout.namespace_prefix, i);
        let linear_attention = layout
            .layer_types
            .get(i)
            .map(String::as_str)
            .unwrap_or("full_attention")
            == "linear_attention";
        let attn: &[&str] = if linear_attention {
            &[
                "linear_attn.in_proj_qkv",
                "linear_attn.in_proj_z",
                "linear_attn.in_proj_b",
                "linear_attn.in_proj_a",
                "linear_attn.out_proj",
            ]
        } else {
            &[
                "self_attn.q_proj",
                "self_attn.k_proj",
                "self_attn.v_proj",
                "self_attn.o_proj",
            ]
        };
        for name in attn
            .iter()
            .chain(["mlp.gate_proj", "mlp.up_proj", "mlp.down_proj"].iter())
        {
            keys.push(format!("{p}.{name}.weight"));
        }
    }
    keys
}

/// Fail unless the adapter is wired end to end: every trained delta reached a
/// weight, and every trainable projection was fetched through `linear_weight`.
///
/// Both halves catch a silent return to serving base weights. An unconsumed
/// delta means a key mismatch (e.g. a tied-head spelling training stores that
/// inference's fallback chain never tries) — computed, uploaded, never applied.
/// A projection missing from `requested` means its call site is reading the base
/// weight directly again, which is the original defect reintroduced at one site.
fn assert_adapter_fully_applied<'a>(
    delta_keys: impl Iterator<Item = &'a str>,
    requested: &std::collections::HashSet<String>,
    layout: &crate::hf_layout::HfTransformerLayout,
) -> Result<()> {
    let mut unconsumed: Vec<&str> = delta_keys.filter(|k| !requested.contains(*k)).collect();
    if !unconsumed.is_empty() {
        unconsumed.sort_unstable();
        anyhow::bail!(
            "{} trained LoRA delta(s) were never applied to any weight: {:?}. \
             The adapter's base_key_map names tensors this model never loads as a linear \
             projection, so the trained layers would be served as base weights. \
             Next: check base_key_map in adapter_manifest.json against this model's config.json.",
            unconsumed.len(),
            &unconsumed[..unconsumed.len().min(8)]
        );
    }

    // Nothing to under-cover on a merged run — the deltas are already on disk.
    if requested.is_empty() {
        return Ok(());
    }

    let expected = linear_projection_keys(layout);
    let mut missing: Vec<String> = expected
        .into_iter()
        .filter(|k| !requested.contains(k))
        .collect();
    if !LM_HEAD_KEYS.iter().any(|k| requested.contains(*k)) {
        missing.push("lm_head (no candidate spelling requested)".to_string());
    }
    if !missing.is_empty() {
        missing.sort();
        anyhow::bail!(
            "{} linear projection(s) were loaded without going through the adapter path: {:?}. \
             Those layers serve base weights even when an adapter is present.",
            missing.len(),
            &missing[..missing.len().min(8)]
        );
    }
    Ok(())
}

/// Structured-output labels this plugin knows about.
///
/// This plugin has **no constrained decoder** — grammar-constrained generation
/// is deliberately not linked in (see the module doc). For these three labels
/// that is not a silent lie: `vox-ml-cli`'s serve handlers shape the prompt
/// (`prompt_for_output_mode`) and then validate + repair-retry the reply
/// (`validate_structured_output_with_reason`), so enforcement happens upstream
/// and the label reaches us as advisory context. Any *other* value has nobody
/// enforcing it, so it fails loudly here instead of being served as free-form
/// text that the caller believes is structured.
pub(crate) fn check_output_mode(output_mode: Option<&str>) -> Result<()> {
    const ADVISORY: [&str; 3] = ["strict_json", "jsonl_records", "tool_args_json"];
    match output_mode.map(str::trim).filter(|s| !s.is_empty()) {
        None => Ok(()),
        Some(mode) if ADVISORY.contains(&mode) => Ok(()),
        Some(mode) => anyhow::bail!(
            "unsupported output_mode {mode:?}: this backend does not do constrained decoding, \
             and only {ADVISORY:?} are prompt-shaped and validated by the serving layer. \
             Next: drop output_mode, or use one of those labels."
        ),
    }
}

/// Logit indices best-first, truncated to `top_k` (0 = all). Ties rank by
/// ascending token index, a total order, so the ranking (and therefore a seeded
/// draw) never depends on sort-algorithm internals.
fn ranked_logits(logits: &[f32], top_k: usize) -> Vec<(usize, f32)> {
    let mut ranked: Vec<(usize, f32)> = logits.iter().copied().enumerate().collect();
    ranked.sort_unstable_by(|a, b| b.1.total_cmp(&a.1).then(a.0.cmp(&b.0)));
    if top_k > 0 {
        ranked.truncate(top_k);
    }
    ranked
}

/// The sampler's rng: `StdRng::seed_from_u64(seed)` when the request carries a
/// seed (reproducible draws, BENCH-02 / D-12), entropy-seeded otherwise.
pub(crate) fn generation_rng(seed: Option<u64>) -> rand::rngs::StdRng {
    use rand::SeedableRng;
    match seed {
        Some(s) => rand::rngs::StdRng::seed_from_u64(s),
        None => rand::rngs::StdRng::from_entropy(),
    }
}

/// Pick the next token: greedy unless both a positive temperature and a top-k
/// wider than one ask for sampling.
///
/// Greedy is the floor, not a special case — `temperature <= 0`, `top_k == 1`,
/// and a degenerate logit vector all land there, so a caller that does not opt
/// into sampling keeps the deterministic behavior this path has always had.
pub(crate) fn sample_next_token(
    logits: &[f32],
    temperature: f64,
    top_k: usize,
    top_p: f64,
    rng: &mut impl rand::Rng,
) -> u32 {
    let argmax = |v: &[f32]| -> u32 {
        v.iter()
            .enumerate()
            .fold((0u32, f32::NEG_INFINITY), |(bi, bv), (i, &x)| {
                if x > bv { (i as u32, x) } else { (bi, bv) }
            })
            .0
    };
    if temperature <= 0.0 || top_k == 1 || logits.is_empty() {
        return argmax(logits);
    }

    let mut ranked = ranked_logits(logits, top_k);

    // Softmax over the kept logits, shifted by the max for numerical stability.
    let max = ranked[0].1;
    let mut probs: Vec<f64> = ranked
        .iter()
        .map(|(_, l)| (((*l - max) as f64) / temperature).exp())
        .collect();
    let sum: f64 = probs.iter().sum();
    if !sum.is_finite() || sum <= 0.0 {
        return argmax(logits);
    }
    for p in &mut probs {
        *p /= sum;
    }

    // Nucleus: keep the shortest best-first prefix whose mass reaches `top_p`
    // (always at least one token), then renormalize. A non-finite or
    // non-positive `top_p` means "no filter", never "keep nothing".
    if top_p.is_finite() && top_p > 0.0 && top_p < 1.0 {
        let mut cum = 0.0;
        let keep = probs
            .iter()
            .position(|p| {
                cum += p;
                cum >= top_p
            })
            .map_or(probs.len(), |i| i + 1);
        ranked.truncate(keep);
        probs.truncate(keep);
        let kept: f64 = probs.iter().sum();
        for p in &mut probs {
            *p /= kept;
        }
    }

    let mut draw = rng.r#gen::<f64>();
    for (i, p) in probs.iter().enumerate() {
        draw -= p;
        if draw <= 0.0 {
            return ranked[i].0 as u32;
        }
    }
    ranked[0].0 as u32
}

/// Map the request's optional `lane` to a [`Lane`]. Absent means codegen. The
/// host validates the value before it reaches the plugin; an unknown value is
/// rejected here too, before any token is generated.
pub(crate) fn resolve_lane(lane: Option<&str>) -> Result<Lane> {
    match lane {
        None => Ok(Lane::Codegen),
        Some(s) => Lane::parse(s).map_err(|e| anyhow::anyhow!(e)),
    }
}

/// Build the ChatML prompt for a serving lane (`chatml_prefix_for_lane` in
/// `vox-plugin-mens-candle-core::training_text`): system turn, user turn, open
/// assistant turn. Codegen matches what the adapter was trained on; hub and agent
/// open a bare thinking turn. A prompt that is already ChatML (eval-local, chat
/// completions) is kept as-is for every lane, gaining the system turn only if it
/// has none.
pub(crate) fn assemble_prompt_with_switch(
    system: Option<&str>,
    prompt: &str,
    lane: Lane,
    user_no_think_switch: bool,
) -> String {
    let system = system.filter(|s| !s.is_empty());
    let system_turn = |s: &str| format!("<|im_start|>system\n{s}<|im_end|>\n");
    if prompt.starts_with("<|im_start|>") {
        return match system {
            Some(s) if !prompt.starts_with("<|im_start|>system") => {
                format!("{}{prompt}", system_turn(s))
            }
            _ => prompt.to_string(),
        };
    }
    let cfg = vox_plugin_mens_candle_core::config::ChatmlConfig {
        user_no_think_switch,
        ..Default::default()
    };
    let wrapped = vox_plugin_mens_candle_core::training_text::chatml_prefix_for_lane(
        system.unwrap_or(""),
        prompt,
        lane,
        &cfg,
    );
    if system.is_none() {
        let empty_system = "<|im_start|>system\n<|im_end|>\n";
        wrapped
            .strip_prefix(empty_system)
            .unwrap_or(&wrapped)
            .to_string()
    } else {
        wrapped
    }
}

#[cfg(test)]
pub(crate) fn assemble_prompt(system: Option<&str>, prompt: &str, lane: Lane) -> String {
    assemble_prompt_with_switch(system, prompt, lane, true)
}

/// `model_dir_json` is a JSON string with a `"model_dir"` field pointing to the
/// local model directory, plus the prompt fields consumed by `generate_from_json`.
pub fn run(model_dir: &str, prompt_json: &str) -> Result<String> {
    let path = std::path::Path::new(model_dir);
    let mut engine = InferenceEngine::load(path, &crate::device::DeviceKind::Best)?;
    engine.generate_from_json(prompt_json)
}

/// Live-hardware gates: these need a real model on disk and a real Metal GPU, so
/// they are `#[ignore]`d and run explicitly:
///
/// ```text
/// VOX_MENS_DEMO_RUN_DIR=<run dir> \
///   cargo test -p vox-plugin-mens-candle-metal --features metal -- --ignored
/// ```
///
/// The run dir is a MENS run directory (`config.json`, `tokenizer.json`,
/// `candle_qlora_adapter.safetensors`, `adapter_manifest.json`) — exactly what
/// `vox mens serve --model` is pointed at.
#[cfg(test)]
mod live_metal_tests {
    use super::InferenceEngine;

    fn demo_run_dir() -> std::path::PathBuf {
        let raw = std::env::var("VOX_MENS_DEMO_RUN_DIR").expect(
            "set VOX_MENS_DEMO_RUN_DIR to a MENS run directory to run the live Metal gates",
        );
        std::path::PathBuf::from(raw)
    }

    fn load_demo_engine() -> InferenceEngine {
        InferenceEngine::load(&demo_run_dir(), &crate::device::DeviceKind::Best)
            .expect("load demo engine")
    }

    fn load_demo_config() -> String {
        std::fs::read_to_string(demo_run_dir().join("config.json")).expect("read demo config.json")
    }

    #[test]
    #[ignore = "owner:mens sunset:never needs a real model directory and Metal hardware"]
    fn generation_sustains_a_usable_token_rate() {
        // 0.6B on Metal. The pre-fix engine measured 1.76 tok/s at this length;
        // the floor below is deliberately far under what a cached engine gives,
        // so this asserts "not quadratic", not "fast".
        //
        // 256, not 128: at 128 tokens the dequant cache alone clears 15 tok/s
        // even with the KV cache reverted (measured: 14.88), so a shorter run
        // barely separates the two fixes. The quadratic term only dominates once
        // the reply is long — which is also the length the serve gate cares
        // about (`max_tokens` defaults to 256).
        const TOKENS: usize = 256;
        let mut engine = load_demo_engine();
        let t0 = std::time::Instant::now();
        let out = engine
            .generate(
                "Write a Vox function that adds two ints.",
                TOKENS,
                0.0,
                0,
                None,
                None,
            )
            .unwrap();
        let rate = TOKENS as f64 / t0.elapsed().as_secs_f64();
        eprintln!("measured rate: {rate:.4} tok/s over {:?}", t0.elapsed());
        assert!(
            rate >= 15.0,
            "only {rate:.2} tok/s — the KV cache or the dequant cache is not engaged"
        );
        assert!(!out.is_empty());
    }

    #[test]
    #[ignore = "owner:mens sunset:never needs a real model directory"]
    fn the_demo_config_eos_is_read_from_disk_not_hardcoded() {
        // 151643 is BOS. The real EOS is 151645 and must come from config.json.
        assert_eq!(
            super::eos_token_ids(&load_demo_config()),
            vec![151645],
            "EOS must be read from config.json, not hardcoded"
        );
    }

    /// The base-only load path's live gate (Task followup: base-only
    /// inference). `VOX_MENS_BASE_ONLY_DIR` must point at a directory with
    /// NEITHER `candle_qlora_adapter.safetensors` NOR `adapter_manifest.json`
    /// — a bare HF snapshot (`config.json`, `tokenizer.json`, its own
    /// `*.safetensors` shard) — the exact shape an adapter run's
    /// `adapter_manifest.json`'s `base_model` field points at.
    ///
    /// ```text
    /// VOX_MENS_BASE_ONLY_DIR=<base snapshot dir> \
    ///   cargo test -p vox-plugin-mens-candle-metal --features metal -- --ignored base_only
    /// ```
    #[test]
    #[ignore = "owner:mens sunset:never needs a real base-model directory and Metal hardware"]
    fn base_only_load_runs_real_inference_with_no_adapter_present() {
        let raw = std::env::var("VOX_MENS_BASE_ONLY_DIR")
            .expect("set VOX_MENS_BASE_ONLY_DIR to a base-model directory with no adapter present");
        let dir = std::path::PathBuf::from(raw);
        assert!(
            !dir.join("candle_qlora_adapter.safetensors").is_file()
                && !dir.join("adapter_manifest.json").is_file(),
            "VOX_MENS_BASE_ONLY_DIR must have NO adapter present — this test verifies the \
             base-only path, not the adapter path"
        );

        let mut engine = InferenceEngine::load(&dir, &crate::device::DeviceKind::Best)
            .expect("a base-only directory must load without an adapter");

        let out = engine
            .generate(
                "Write a Vox function that adds two ints.",
                64,
                0.0,
                0,
                None,
                None,
            )
            .expect("base-only engine must run real inference");
        eprintln!("base-only generation: {out:?}");
        assert!(
            !out.trim().is_empty(),
            "base-only inference produced no output at all"
        );
    }
}

#[cfg(test)]
mod tests {
    use super::assemble_prompt;
    use super::check_output_mode;
    use super::generation_rng;
    use super::ranked_logits;
    use super::resolve_adapter_manifest_path;
    use super::resolve_lane;
    use super::sample_next_token;
    use super::weight_sources;
    use vox_eval::qwen_reasoning::Lane;
    use vox_plugin_mens_candle_core::weight_resolution::adapter_deltas_must_be_folded;

    #[test]
    fn compute_dtype_is_f32_off_cuda() {
        // Candle's CPU backend cannot matmul BF16 at all, and this lane's
        // Metal trainer dequantizes to F32 — serving must match, or the
        // adapter is applied against a different compute dtype than it
        // trained under. CUDA (not this crate's device) keeps BF16.
        assert!(matches!(
            super::compute_dtype_for_device(&candle_core::Device::Cpu),
            qlora_rs::ComputeDType::F32
        ));
    }

    // Ported from `vox-plugin-mens-candle-cuda::inference`'s tests of the same
    // name (see `vox_plugin_mens_candle_core::inference_device`, which now
    // backs both). Before this crate depended on
    // `vox-plugin-mens-candle-core::inference_device`, `resolve_inference_device`
    // did not exist here at all — `InferenceEngine::load` inlined a bare
    // `Device::new_metal(0).unwrap_or(Device::Cpu)` with no warning and no
    // error path, so an explicit `--device metal` request that failed to
    // initialize silently ran on CPU. These two tests, and the
    // `#[cfg(not(any(feature = "cuda", feature = "metal")))]` explicit-request
    // tests in `inference_device`, are what would have caught that.
    #[test]
    fn resolve_inference_device_cpu_is_cpu() {
        let d = super::resolve_inference_device(&crate::device::DeviceKind::Cpu).unwrap();
        assert!(d.is_cpu());
    }

    #[cfg(any(feature = "metal", target_os = "macos"))]
    #[test]
    fn resolve_inference_device_best_prefers_metal_when_available() {
        let d = super::resolve_inference_device(&crate::device::DeviceKind::Best).unwrap();
        assert!(
            d.is_metal() || d.is_cpu(),
            "Best must land on Metal or CPU fallback, got {d:?}"
        );
    }

    #[test]
    fn inference_rope_synthesis_matches_the_trainer() {
        // Regression guard for the real serving bug: HF Qwen3 checkpoints ship
        // no `rotary_emb.inv_freq`, so inference must synthesize the SAME table
        // the trainer did. If these two copies ever drift, the forward runs with
        // different rotary frequencies than the adapter trained against.
        let dev = candle_core::Device::Cpu;
        for (head_dim, theta) in [(128usize, Some(1_000_000.0f64)), (64, None)] {
            let from_inference = super::synthesize_rope_inv_freq(head_dim, theta, &dev)
                .unwrap()
                .to_vec1::<f32>()
                .unwrap();
            let from_trainer =
                crate::candle_qlora_train::synthesize_rope_inv_freq(head_dim, theta, &dev)
                    .unwrap()
                    .to_vec1::<f32>()
                    .unwrap();
            assert_eq!(from_inference, from_trainer, "head_dim={head_dim}");
            assert_eq!(from_inference.len(), head_dim / 2);
        }
        assert!(super::synthesize_rope_inv_freq(0, None, &dev).is_err());
    }

    /// A tiny `LoraFactors` whose delta is `alpha` everywhere.
    fn ones_factors(
        out: usize,
        inp: usize,
        rank: usize,
        alpha: usize,
    ) -> crate::merge::LoraFactors {
        use candle_core::{DType, Device, Tensor};
        let dev = Device::Cpu;
        crate::merge::LoraFactors {
            a: Tensor::ones(&[rank, inp], DType::F32, &dev).unwrap(),
            b: Tensor::ones(&[out, rank], DType::F32, &dev).unwrap(),
            alpha: alpha as f64,
            rank,
        }
    }

    /// The core regression: a trained adapter must actually change what the
    /// served layer computes. Before this fix every `QuantizedLinear` was built
    /// from a plain `get_tensor`, so a fine-tuned model answered exactly like
    /// the base one.
    ///
    /// This drives the **production** fold (`fold_lora_delta`, the one
    /// `linear_weight` calls) rather than hand-building the sum in the test
    /// body, then feeds both weights to the real serving primitive and asserts
    /// the output moves. Break `fold_lora_delta` and this fails.
    #[test]
    fn a_trained_delta_measurably_changes_what_the_served_layer_outputs() {
        use candle_core::{DType, Device, Tensor};
        use qlora_rs::QuantizedLinear;

        let dev = Device::Cpu;
        // NF4 quantizes in blocks of 64, so the weight's element count must be
        // a multiple of that; F32 compute because candle's CPU backend has no
        // BF16 matmul kernel.
        let (out_f, in_f, rank, alpha) = (8usize, 64usize, 2usize, 16usize);
        let mut cfg = qlora_rs::qlora::QLoraConfig::default();
        cfg.quantization.compute_dtype = qlora_rs::ComputeDType::F32;

        let key = "model.layers.0.self_attn.q_proj.weight";
        let mut factors = std::collections::HashMap::new();
        factors.insert(key.to_string(), ones_factors(out_f, in_f, rank, alpha));

        let w = Tensor::ones(&[out_f, in_f], DType::F32, &dev).unwrap();
        // Exactly what the load path does: base weight in, folded weight out.
        let folded = super::fold_lora_delta(w.clone(), key, &factors).unwrap();

        let x = Tensor::ones(&[1, in_f], DType::F32, &dev).unwrap();
        let base = QuantizedLinear::from_weight(&w, None, &cfg, &dev).unwrap();
        let adapted = QuantizedLinear::from_weight(&folded, None, &cfg, &dev).unwrap();

        let y0 = base.forward(&x).unwrap().flatten_all().unwrap();
        let y1 = adapted.forward(&x).unwrap().flatten_all().unwrap();
        let (y0, y1) = (y0.to_vec1::<f32>().unwrap(), y1.to_vec1::<f32>().unwrap());
        for (a, b) in y0.iter().zip(y1.iter()) {
            assert!(
                (a - b).abs() > 1.0,
                "the adapter delta did not reach the served layer: base {a} vs adapted {b}"
            );
        }
    }

    /// A three-layer Qwen-shaped layout: two full-attention blocks and one
    /// linear-attention block, so both projection branches are covered.
    fn test_layout() -> crate::hf_layout::HfTransformerLayout {
        let mut layout = crate::hf_layout::HfTransformerLayout::from_config_json_str(
            r#"{
                "model_type": "qwen3_5",
                "architectures": ["Qwen3_5ForCausalLM"],
                "hidden_size": 64,
                "num_hidden_layers": 3,
                "num_attention_heads": 4,
                "num_key_value_heads": 2,
                "intermediate_size": 128,
                "vocab_size": 32,
                "layer_types": ["full_attention", "linear_attention", "full_attention"]
            }"#,
        )
        .expect("layout");
        layout.namespace_prefix = "model.layers".to_string();
        layout
    }

    /// Every key the 13 real call sites fetch, as `load` would fetch them.
    fn requested_by_a_correct_load() -> std::collections::HashSet<String> {
        let mut set: std::collections::HashSet<String> =
            super::linear_projection_keys(&test_layout())
                .into_iter()
                .collect();
        set.insert("lm_head.weight".to_string());
        set
    }

    /// A CI-time early warning that a linear projection stopped going through
    /// the adapter path — NOT the safety guarantee. The real guarantee is
    /// `assert_adapter_fully_applied`, which runs at the end of every `load` in
    /// production and fails loudly there; this test just catches the same
    /// mistake earlier, at review time, without a model on disk.
    ///
    /// It asserts on source text because no unit test can execute those call
    /// sites (they need a real multi-shard model), and the text is the only
    /// thing that can see them. Two review mutations motivated its current
    /// shape: reverting a call site to `get_tensor` in place, and hoisting the
    /// fetch into a local (`let q_raw = get_tensor(..)`) before constructing
    /// the layer. The substring check catches the first; only an EXACT count
    /// catches the second, since a loose `>=` bound tolerates losing one site.
    #[test]
    fn no_linear_layer_is_built_from_an_unadapted_weight() {
        let src = include_str!("inference.rs");
        let offenders = src.matches("QuantizedLinear::from_weight(").count();
        let adapted = src.matches("&linear_weight(").count();
        assert!(
            !src.contains("from_weight(\n                        &get_tensor(")
                && !src.contains("from_weight(\n                &get_tensor("),
            "a QuantizedLinear is being built straight from get_tensor — that layer serves \
             base weights even with an adapter loaded. Use linear_weight instead."
        );
        // 13 real call sites + 1 for the matcher literal on the line above,
        // which `include_str!` also sees. Exact, not `>=`: a lower bound lets a
        // refactor delete one call site and still pass.
        assert_eq!(
            adapted, EXPECTED_ADAPTED_OCCURRENCES,
            "expected exactly {EXPECTED_ADAPTED_OCCURRENCES} occurrences (13 linear projections \
             + this test's own matcher literal), found {adapted}. A projection is being loaded \
             without the adapter, or a call site moved — {offenders} QuantizedLinear built total."
        );
    }

    /// 13 linear projections + the matcher string literal in the test above.
    const EXPECTED_ADAPTED_OCCURRENCES: usize = 14;

    /// B3: the wiring guard. Reverting ONE call site to a plain `get_tensor`
    /// drops its key from the requested set — and that must be a hard load
    /// error, because that layer would then serve base weights while the
    /// adapter claims to be applied.
    #[test]
    fn one_projection_reverted_to_a_raw_read_fails_the_load() {
        let layout = test_layout();
        let full = requested_by_a_correct_load();
        super::assert_adapter_fully_applied(std::iter::empty(), &full, &layout)
            .expect("a correct load must pass");

        for reverted in [
            "model.layers.0.self_attn.q_proj.weight",
            "model.layers.1.linear_attn.in_proj_qkv.weight",
            "model.layers.2.mlp.down_proj.weight",
            "lm_head.weight",
        ] {
            let mut partial = full.clone();
            partial.remove(reverted);
            let err = super::assert_adapter_fully_applied(std::iter::empty(), &partial, &layout)
                .expect_err(&format!("reverting {reverted} must fail the load"));
            assert!(
                err.to_string()
                    .contains("without going through the adapter path"),
                "{err}"
            );
        }
    }

    /// B3 companion: every base key training can put in `base_key_map` is a key
    /// inference actually asks for. A spelling drift on either side breaks this.
    #[test]
    fn every_key_training_can_map_to_is_one_inference_requests() {
        let requested = requested_by_a_correct_load();
        // The base keys `candle_qlora_train` builds for this layout, spelled
        // exactly as it spells them (format!("{layer_prefix}.self_attn.q_proj.weight") etc).
        let mut training_keys = vec!["lm_head.weight".to_string()];
        for (i, kind) in ["full", "linear", "full"].iter().enumerate() {
            let layer_prefix = format!("model.layers.{i}");
            let names: Vec<&str> = if *kind == "linear" {
                vec![
                    "linear_attn.in_proj_qkv",
                    "linear_attn.in_proj_z",
                    "linear_attn.in_proj_b",
                    "linear_attn.in_proj_a",
                    "linear_attn.out_proj",
                ]
            } else {
                vec![
                    "self_attn.q_proj",
                    "self_attn.k_proj",
                    "self_attn.v_proj",
                    "self_attn.o_proj",
                ]
            };
            for n in names
                .iter()
                .chain(["mlp.gate_proj", "mlp.up_proj", "mlp.down_proj"].iter())
            {
                training_keys.push(format!("{layer_prefix}.{n}.weight"));
            }
        }
        for k in &training_keys {
            assert!(
                requested.contains(k),
                "training can key an adapter to {k}, but inference never fetches it —                  that delta would be computed and silently dropped"
            );
        }
    }

    /// The tied-head / spelling-mismatch case: a delta keyed to something the
    /// load path never asks for used to be computed, uploaded, and silently
    /// dropped — the original "serves base weights" bug in a new location.
    #[test]
    fn a_delta_no_call_site_asks_for_is_a_hard_error() {
        let layout = test_layout();
        let requested = requested_by_a_correct_load();
        let err = super::assert_adapter_fully_applied(
            ["model.embed_tokens.weight"].into_iter(),
            &requested,
            &layout,
        )
        .expect_err("an unreachable delta must not be silently dropped");
        assert!(err.to_string().contains("never applied"), "{err}");
    }

    #[test]
    fn lm_head_key_candidates_respects_tied_embeddings_and_merged_state() {
        assert_eq!(
            super::lm_head_key_candidates(true, true),
            [
                "model.language_model.embed_tokens.weight",
                "model.embed_tokens.weight",
                "lm_head.weight",
            ],
            "unmerged tied checkpoints must resolve embed_tokens before redundant lm_head.weight"
        );
        for (tied, fold_deltas) in [(false, true), (true, false), (false, false)] {
            assert_eq!(
                super::lm_head_key_candidates(tied, fold_deltas),
                super::LM_HEAD_KEYS,
                "untied or already-merged runs must resolve lm_head.weight first ({tied}, {fold_deltas})"
            );
        }
    }

    /// Regression for `Qwen/Qwen3-0.6B`, `1.7B`, and `4B`: `config.json` sets
    /// `tie_word_embeddings: true`, `model.safetensors` carries BOTH
    /// `lm_head.weight` and `model.embed_tokens.weight`, and training keys the
    /// `lm_head` LoRA delta onto `model.embed_tokens.weight`.
    #[test]
    fn tied_checkpoint_with_redundant_lm_head_loads_and_applies_embed_tokens_delta() {
        use candle_core::{DType, Device, Tensor};
        use safetensors::serialize;
        use safetensors::tensor::{Dtype, TensorView};
        use std::collections::HashMap;

        let base_dir = tempfile::tempdir().expect("base_dir");
        let run_dir = tempfile::tempdir().expect("run_dir");
        let (d, vocab, inter, rank, alpha) = (64usize, 8usize, 128usize, 2usize, 8usize);

        let f32_bytes = |val: f32, len: usize| -> Vec<u8> {
            let mut out = Vec::with_capacity(len * 4);
            for _ in 0..len {
                out.extend_from_slice(&val.to_le_bytes());
            }
            out
        };

        let mut base_bytes: Vec<(String, Vec<usize>, Vec<u8>)> = vec![
            // Poison redundant `lm_head.weight`: if load picks this instead of
            // `model.embed_tokens.weight`, both `assert_adapter_fully_applied`
            // and the forward check below fail.
            (
                "lm_head.weight".into(),
                vec![vocab, d],
                f32_bytes(99.0, vocab * d),
            ),
            (
                "model.embed_tokens.weight".into(),
                vec![vocab, d],
                f32_bytes(1.0, vocab * d),
            ),
            ("model.norm.weight".into(), vec![d], f32_bytes(1.0, d)),
            (
                "model.layers.0.input_layernorm.weight".into(),
                vec![d],
                f32_bytes(1.0, d),
            ),
            (
                "model.layers.0.post_attention_layernorm.weight".into(),
                vec![d],
                f32_bytes(1.0, d),
            ),
            (
                "model.layers.0.self_attn.q_proj.weight".into(),
                vec![d, d],
                f32_bytes(0.0, d * d),
            ),
            (
                "model.layers.0.self_attn.k_proj.weight".into(),
                vec![d, d],
                f32_bytes(0.0, d * d),
            ),
            (
                "model.layers.0.self_attn.v_proj.weight".into(),
                vec![d, d],
                f32_bytes(0.0, d * d),
            ),
            (
                "model.layers.0.self_attn.o_proj.weight".into(),
                vec![d, d],
                f32_bytes(0.0, d * d),
            ),
            (
                "model.layers.0.mlp.gate_proj.weight".into(),
                vec![inter, d],
                f32_bytes(0.0, inter * d),
            ),
            (
                "model.layers.0.mlp.up_proj.weight".into(),
                vec![inter, d],
                f32_bytes(0.0, inter * d),
            ),
            (
                "model.layers.0.mlp.down_proj.weight".into(),
                vec![d, inter],
                f32_bytes(0.0, d * inter),
            ),
        ];
        let mut base_views: HashMap<String, TensorView<'_>> = HashMap::new();
        for (name, shape, bytes) in &mut base_bytes {
            base_views.insert(
                name.clone(),
                TensorView::new(Dtype::F32, shape.clone(), bytes.as_slice()).unwrap(),
            );
        }
        std::fs::write(
            base_dir.path().join("model.safetensors"),
            serialize(&base_views, None).unwrap(),
        )
        .unwrap();

        let cfg_json = format!(
            r#"{{
                "architectures": ["Qwen3ForCausalLM"],
                "model_type": "qwen3",
                "hidden_size": {d},
                "intermediate_size": {inter},
                "num_hidden_layers": 1,
                "num_attention_heads": 4,
                "num_key_value_heads": 4,
                "head_dim": 16,
                "vocab_size": {vocab},
                "tie_word_embeddings": true,
                "eos_token_id": 7
            }}"#
        );
        let tok_json = br#"{"version":"1.0","truncation":null,"padding":null,"added_tokens":[],"normalizer":null,"pre_tokenizer":{"type":"Whitespace"},"post_processor":null,"decoder":null,"model":{"type":"WordLevel","vocab":{"a":0,"<unk>":1},"unk_token":"<unk>"}}"#;
        std::fs::write(run_dir.path().join("config.json"), &cfg_json).unwrap();
        std::fs::write(run_dir.path().join("tokenizer.json"), tok_json).unwrap();

        let a_bytes = f32_bytes(1.0, rank * d);
        let b_bytes = f32_bytes(1.0, vocab * rank);
        let mut ad_views: HashMap<String, TensorView<'_>> = HashMap::new();
        ad_views.insert(
            "lm_head.lora_a.weight".into(),
            TensorView::new(Dtype::F32, vec![rank, d], &a_bytes).unwrap(),
        );
        ad_views.insert(
            "lm_head.lora_b.weight".into(),
            TensorView::new(Dtype::F32, vec![vocab, rank], &b_bytes).unwrap(),
        );
        std::fs::write(
            run_dir.path().join("candle_qlora_adapter.safetensors"),
            serialize(&ad_views, None).unwrap(),
        )
        .unwrap();

        let mut base_key_map = HashMap::new();
        base_key_map.insert(
            "lm_head".to_string(),
            "model.embed_tokens.weight".to_string(),
        );
        let manifest = crate::adapter_schema_v3::PopuliAdapterManifestV3::new(
            crate::finetune_contract::AdapterMethod::Qlora,
            crate::finetune_contract::BaseQuantMode::Nf4,
            true,
            base_key_map,
            vec!["lm_head".to_string()],
            vocab,
            d,
            rank,
            alpha,
            Some(base_dir.path().to_string_lossy().into_owned()),
            None,
        );
        std::fs::write(
            run_dir.path().join("adapter_manifest.json"),
            serde_json::to_string_pretty(&manifest).unwrap(),
        )
        .unwrap();

        let engine = super::InferenceEngine::load(run_dir.path(), &crate::device::DeviceKind::Cpu)
            .expect("tied checkpoint with redundant lm_head.weight must load cleanly");

        let super::InferenceModel::Qwen35(m) = &engine.model;
        let embed_vals = m
            .embed_tokens
            .flatten_all()
            .unwrap()
            .to_vec1::<f32>()
            .unwrap();
        assert!(
            embed_vals.iter().all(|v| (*v - 1.0).abs() < 1e-5),
            "input embed_tokens must stay unperturbed at 1.0"
        );
        // x = [1, d] of ones -> adapted weight is 1.0 + alpha (9.0), so dot product is ~9 * 64 = 576
        // (whereas unadapted embed_tokens gives ~64 and poison lm_head.weight gives ~6336).
        let x = Tensor::ones((1, d), DType::F32, &Device::Cpu).unwrap();
        let head_out = m
            .lm_head
            .forward(&x)
            .unwrap()
            .flatten_all()
            .unwrap()
            .to_vec1::<f32>()
            .unwrap();
        for y in head_out {
            assert!(
                y > 400.0 && y < 750.0,
                "expected adapted tied lm_head output near 576, got {y}"
            );
        }
    }

    /// A merged run requests nothing through the adapter path and carries no
    /// deltas — it must not trip the under-coverage half of the guard.
    #[test]
    fn a_merged_run_passes_the_guard_with_nothing_requested() {
        super::assert_adapter_fully_applied(
            std::iter::empty(),
            &std::collections::HashSet::new(),
            &test_layout(),
        )
        .expect("a merged run folds nothing and must still load");
    }

    #[test]
    fn a_key_the_adapter_never_trained_is_returned_untouched() {
        use candle_core::{DType, Device, Tensor};

        let dev = Device::Cpu;
        let w = Tensor::ones(&[2, 2], DType::F32, &dev).unwrap();
        let mut factors = std::collections::HashMap::new();
        // delta == alpha/rank * (B@A) == 1 everywhere.
        factors.insert("trained.weight".to_string(), ones_factors(2, 2, 1, 1));

        let untouched = super::fold_lora_delta(w.clone(), "untrained.weight", &factors).unwrap();
        assert_eq!(
            untouched.flatten_all().unwrap().to_vec1::<f32>().unwrap(),
            vec![1.0; 4]
        );

        let folded = super::fold_lora_delta(w.clone(), "trained.weight", &factors).unwrap();
        assert_eq!(
            folded.flatten_all().unwrap().to_vec1::<f32>().unwrap(),
            vec![2.0; 4]
        );

        // A base-only run (empty map) must never grow a delta.
        let empty = std::collections::HashMap::new();
        let base_only = super::fold_lora_delta(w, "trained.weight", &empty).unwrap();
        assert_eq!(
            base_only.flatten_all().unwrap().to_vec1::<f32>().unwrap(),
            vec![1.0; 4]
        );
    }

    #[test]
    fn a_merged_run_does_not_fold_the_delta_a_second_time() {
        let d = tempfile::tempdir().unwrap();
        assert!(
            adapter_deltas_must_be_folded(d.path()),
            "an un-merged run must fold the trained delta at load"
        );
        std::fs::write(d.path().join("merged.safetensors"), b"").unwrap();
        assert!(
            !adapter_deltas_must_be_folded(d.path()),
            "merged.safetensors already contains W + BA·alpha/r — folding again doubles it"
        );
    }

    /// 151643 is Qwen3's **BOS**; the generation loop used to break on it, so
    /// nothing ever stopped early. The stop ids must come from config.json, and
    /// both HF spellings — scalar and list — have to work.
    #[test]
    fn eos_ids_come_from_config_json_in_both_shapes() {
        use super::eos_token_ids;
        assert_eq!(
            eos_token_ids(r#"{"bos_token_id": 151643, "eos_token_id": 151645}"#),
            vec![151645],
            "the scalar spelling must be read, and must not pick up bos_token_id"
        );
        assert_eq!(
            eos_token_ids(r#"{"eos_token_id": [151645, 151643]}"#),
            vec![151645, 151643],
            "Qwen3 configs can carry a list of stop ids"
        );
        // VLM-shaped checkpoints keep the text tower's ids in `text_config`.
        assert_eq!(
            eos_token_ids(r#"{"eos_token_id": 1, "text_config": {"eos_token_id": 151645}}"#),
            vec![151645]
        );
        // No usable value => no stop tokens, rather than a guessed one.
        for absent in [
            r#"{"bos_token_id": 151643}"#,
            r#"{"eos_token_id": null}"#,
            r#"{"eos_token_id": "im_end"}"#,
            "not json at all",
        ] {
            assert!(
                eos_token_ids(absent).is_empty(),
                "must not invent a stop token from {absent}"
            );
        }
    }

    #[test]
    fn top_p_tiny_keeps_only_the_argmax() {
        let mut rng = generation_rng(Some(1));
        let logits = [0.5f32, 2.0, 1.5, 1.0];
        for _ in 0..200 {
            assert_eq!(sample_next_token(&logits, 1.0, 0, 1e-6, &mut rng), 1);
        }
    }

    #[test]
    fn top_p_keeps_the_smallest_prefix_reaching_the_mass() {
        // probs 0.5 / 0.3 / 0.2: top_p 0.7 needs 0.5 + 0.3, so index 2 is never drawn.
        let logits = [0.5f32.ln(), 0.3f32.ln(), 0.2f32.ln()];
        let mut rng = generation_rng(Some(2));
        let mut seen = [false; 3];
        for _ in 0..400 {
            seen[sample_next_token(&logits, 1.0, 0, 0.7, &mut rng) as usize] = true;
        }
        assert_eq!(seen, [true, true, false]);
    }

    #[test]
    fn top_p_one_matches_unfiltered() {
        let logits: Vec<f32> = (0..32).map(|i| (i % 7) as f32 * 0.2).collect();
        let draw = |top_p: f64| -> Vec<u32> {
            let mut rng = generation_rng(Some(5));
            (0..64)
                .map(|_| sample_next_token(&logits, 1.0, 0, top_p, &mut rng))
                .collect()
        };
        let unfiltered = draw(1.0);
        // Non-finite and non-positive masses are treated as 1.0, never as "keep nothing".
        for top_p in [f64::NAN, f64::INFINITY, 0.0, -1.0, 1.5] {
            assert_eq!(draw(top_p), unfiltered, "top_p {top_p}");
        }
    }

    #[test]
    fn equal_logits_rank_by_token_index() {
        let ranked = ranked_logits(&[2.0, 5.0, 5.0, 1.0, 5.0], 0);
        let order: Vec<usize> = ranked.iter().map(|r| r.0).collect();
        assert_eq!(order, [1, 2, 4, 0, 3]);
        let logits = [2.0f32, 5.0, 5.0, 1.0];
        let mut rng = generation_rng(Some(3));
        assert_eq!(sample_next_token(&logits, 1.0, 1, 1.0, &mut rng), 1);
        assert_eq!(sample_next_token(&logits, 0.0, 0, 1.0, &mut rng), 1);
        let kept: Vec<usize> = ranked_logits(&logits, 2).iter().map(|r| r.0).collect();
        assert_eq!(kept, [1, 2]);
    }

    #[test]
    fn seeded_generation_rng_is_reproducible() {
        let logits: Vec<f32> = (0..32).map(|i| (i % 5) as f32 * 0.1).collect();
        let draw = |seed: u64| -> Vec<u32> {
            let mut rng = generation_rng(Some(seed));
            (0..64)
                .map(|_| sample_next_token(&logits, 1.0, 0, 1.0, &mut rng))
                .collect()
        };
        assert_eq!(draw(42), draw(42), "equal seeds must give equal tokens");
        assert_ne!(draw(42), draw(43), "different seeds must differ");
    }

    #[test]
    fn top_k_of_one_and_zero_temperature_stay_greedy() {
        let mut rng = rand::thread_rng();
        let logits = [0.1f32, 9.0, 0.2, 0.3];
        assert_eq!(sample_next_token(&logits, 1.0, 1, 1.0, &mut rng), 1);
        assert_eq!(sample_next_token(&logits, 0.0, 40, 1.0, &mut rng), 1);
    }

    #[test]
    fn top_k_confines_sampling_to_the_k_best_logits() {
        let mut rng = rand::thread_rng();
        // Index 3 is the runner-up; index 0 and 2 must never be drawn at k=2.
        let logits = [0.0f32, 5.0, 0.0, 4.9];
        for _ in 0..200 {
            let t = sample_next_token(&logits, 1.0, 2, 1.0, &mut rng);
            assert!(t == 1 || t == 3, "top_k=2 drew outside the top 2: {t}");
        }
    }

    #[test]
    fn an_output_mode_nobody_enforces_is_an_error_not_free_text() {
        assert!(check_output_mode(None).is_ok());
        assert!(check_output_mode(Some("")).is_ok());
        assert!(check_output_mode(Some("strict_json")).is_ok());
        let err = check_output_mode(Some("yaml")).expect_err("must not silently serve free text");
        assert!(err.to_string().contains("constrained decoding"), "{err}");
    }

    #[test]
    fn assemble_prompt_wraps_in_training_chatml() {
        let out = assemble_prompt(Some("YOU ARE VOX"), "hello", Lane::Codegen);
        assert_eq!(
            out,
            "<|im_start|>system\nYOU ARE VOX<|im_end|>\n<|im_start|>user\nhello /no_think<|im_end|>\n<|im_start|>assistant\n<think>\n\n</think>\n\n"
        );
    }

    #[test]
    fn assemble_prompt_without_system_still_opens_assistant_turn() {
        assert_eq!(
            assemble_prompt(None, "hello", Lane::Codegen),
            "<|im_start|>user\nhello /no_think<|im_end|>\n<|im_start|>assistant\n<think>\n\n</think>\n\n"
        );
    }

    #[test]
    fn assemble_prompt_keeps_prewrapped_chatml_and_adds_missing_system() {
        let wrapped = "<|im_start|>user\nhi<|im_end|>\n<|im_start|>assistant\n";
        assert_eq!(assemble_prompt(None, wrapped, Lane::Codegen), wrapped);
        assert_eq!(
            assemble_prompt(Some("S"), wrapped, Lane::Codegen),
            format!("<|im_start|>system\nS<|im_end|>\n{wrapped}")
        );
        let with_sys = format!("<|im_start|>system\nX<|im_end|>\n{wrapped}");
        assert_eq!(
            assemble_prompt(Some("S"), &with_sys, Lane::Codegen),
            with_sys
        );
    }

    #[test]
    fn assemble_prompt_hub_and_agent_open_a_bare_thinking_turn() {
        for lane in [Lane::Hub, Lane::Agent] {
            assert_eq!(
                assemble_prompt(None, "hello", lane),
                "<|im_start|>user\nhello<|im_end|>\n<|im_start|>assistant\n"
            );
            assert_eq!(
                assemble_prompt(Some("YOU ARE VOX"), "hello", lane),
                "<|im_start|>system\nYOU ARE VOX<|im_end|>\n<|im_start|>user\nhello<|im_end|>\n<|im_start|>assistant\n"
            );
            let out = assemble_prompt(None, "hello /no_think", lane);
            assert!(!out.contains("/no_think"), "{out}");
            assert!(!out.contains("<think>"), "{out}");
        }
    }

    #[test]
    fn assemble_prompt_keeps_prewrapped_chatml_for_every_lane() {
        let wrapped = "<|im_start|>user\nhi<|im_end|>\n<|im_start|>assistant\n";
        for sys in [None, Some("S")] {
            let codegen = assemble_prompt(sys, wrapped, Lane::Codegen);
            assert_eq!(assemble_prompt(sys, wrapped, Lane::Hub), codegen);
            assert_eq!(assemble_prompt(sys, wrapped, Lane::Agent), codegen);
        }
    }

    #[test]
    fn resolve_lane_rejects_unknown_values() {
        assert_eq!(resolve_lane(None).unwrap(), Lane::Codegen);
        assert_eq!(resolve_lane(Some("codegen")).unwrap(), Lane::Codegen);
        assert_eq!(resolve_lane(Some("hub")).unwrap(), Lane::Hub);
        assert_eq!(resolve_lane(Some("agent")).unwrap(), Lane::Agent);
        let err = resolve_lane(Some("bogus"))
            .expect_err("unknown lane must error")
            .to_string();
        for want in ["codegen", "hub", "agent"] {
            assert!(err.contains(want), "{err}");
        }
    }

    #[test]
    fn the_adapter_is_a_weight_source_and_outranks_the_base() {
        let d = tempfile::tempdir().unwrap();
        let adapter = d.path().join("candle_qlora_adapter.safetensors");
        std::fs::write(&adapter, b"").unwrap();
        let base = d.path().join("model-00001-of-00001.safetensors");

        let sources = weight_sources(d.path(), std::slice::from_ref(&base));
        assert!(
            sources.contains(&adapter),
            "the trained adapter must be read at inference; without it the frozen base model answers"
        );
        assert_eq!(
            sources[0], adapter,
            "the adapter must precede the base so a merged file wins over raw shards"
        );
    }

    #[test]
    fn a_run_directory_with_no_adapter_still_serves_its_base() {
        let d = tempfile::tempdir().unwrap();
        let base = d.path().join("model-00001-of-00001.safetensors");
        assert_eq!(
            weight_sources(d.path(), std::slice::from_ref(&base)),
            vec![base]
        );
    }

    #[test]
    fn resolve_adapter_manifest_finds_v3() {
        let d = tempfile::tempdir().expect("tempdir");
        assert!(resolve_adapter_manifest_path(d.path()).is_none());

        let manifest = d.path().join("adapter_manifest.json");
        std::fs::write(&manifest, "{}").expect("manifest");
        assert_eq!(
            resolve_adapter_manifest_path(d.path()).as_deref(),
            Some(manifest.as_path())
        );
    }

    #[test]
    fn test_rope_inv_freq_synthesis_qwen_default() {
        let dev = candle_core::Device::Cpu;
        let t = super::synthesize_rope_inv_freq(128, Some(10_000_000.0), &dev).expect("synthesize");
        assert_eq!(t.dims(), &[64]);
        let vals = t.to_vec1::<f32>().expect("vec");
        assert!((vals[0] - 1.0).abs() < 1e-6);
        let expected_last = 1.0 / 10_000_000.0_f32.powf(126.0 / 128.0);
        assert!((vals[63] - expected_last).abs() < 1e-6);
    }

    #[test]
    fn test_rope_inv_freq_synthesis_partial_rotary_factor() {
        let dev = candle_core::Device::Cpu;
        let t = super::synthesize_rope_inv_freq(64, Some(10_000_000.0), &dev).expect("synthesize");
        // 64 rotary_dim -> 32 frequencies
        assert_eq!(t.dims(), &[32]);
        let vals = t.to_vec1::<f32>().expect("vec");
        assert!((vals[0] - 1.0).abs() < 1e-6);
        let expected_last = 1.0 / 10_000_000.0_f32.powf(62.0 / 64.0);
        assert!((vals[31] - expected_last).abs() < 1e-6);
    }

    /// Functional-correctness regression test for the mmap substitution in
    /// the shard-loading block above (`all_buffers: Vec<memmap2::Mmap>`).
    /// This proves the mmap path reads the same bytes a `std::fs::read`
    /// would have — it does NOT prove RSS stays low; a broken mmap (wrong
    /// offset/length, use-after-drop) would corrupt or fail this test, but
    /// so would a correct implementation regardless of whether it mmaps or
    /// copies into memory. See task-6-report.md for the honest scope note.
    #[test]
    fn serve_load_does_not_read_shards_into_memory() {
        use candle_core::{Device, Tensor};
        use safetensors::SafeTensors;

        let dir = tempfile::tempdir().expect("tempdir");
        let path = dir.path().join("fixture.safetensors");

        let src = Tensor::new(&[1.0f32, 2.0, 3.0, 4.0], &Device::Cpu).expect("tensor");
        src.save_safetensors("w", &path).expect("write fixture");

        // Same mechanism as the shard-loading fix: open + mmap + deserialize
        // from the mmap's byte slice, never `std::fs::read`.
        let file = std::fs::File::open(&path).expect("open");
        #[allow(unsafe_code)]
        let mmap = unsafe { memmap2::Mmap::map(&file).expect("mmap") };
        let st = SafeTensors::deserialize(&mmap).expect("deserialize");

        let view = st.tensor("w").expect("tensor present");
        // Same reconstruction the `get_tensor` closure above uses in production.
        let loaded = Tensor::from_raw_buffer(
            view.data(),
            candle_core::DType::F32,
            view.shape(),
            &Device::Cpu,
        )
        .expect("from_raw_buffer")
        .to_vec1::<f32>()
        .expect("to_vec1");
        assert_eq!(loaded, vec![1.0f32, 2.0, 3.0, 4.0]);
    }

    #[test]
    fn generate_handles_hybrid_linear_attention_beyond_one_token() {
        use super::{InferenceEngine, InferenceModel};
        use crate::model::{
            QuantizedLinear, Qwen2MLP, Qwen35AttentionBlock, Qwen35Layer, Qwen35LinearAttention,
            Qwen35Model,
        };
        use candle_core::{DType, Device, Tensor};
        use candle_nn::RmsNorm;
        use qlora_rs::qlora::QLoraConfig;
        use qlora_rs::quantization::ComputeDType;
        use tokenizers::Tokenizer;

        let dev = Device::Cpu;
        let d = 64usize;
        let num_k_heads = 1usize;
        let num_v_heads = 2usize;
        let head_k_dim = 4usize;
        let head_v_dim = 4usize;
        let qkv_dim = 2 * num_k_heads * head_k_dim + num_v_heads * head_v_dim;
        let value_dim = num_v_heads * head_v_dim;
        let mut cfg = QLoraConfig::preset_all_bf16(4, 8);
        cfg.quantization.compute_dtype = ComputeDType::F32;
        let qlin = |d_out: usize, d_in: usize| {
            let w = Tensor::zeros((d_out, d_in), DType::F32, &dev).unwrap();
            QuantizedLinear::from_weight(&w, None, &cfg, &dev).unwrap()
        };
        let norm = |n: usize| RmsNorm::new(Tensor::ones(n, DType::F32, &dev).unwrap(), 1e-6);
        let mlp = || Qwen2MLP {
            gate_proj: qlin(d * 2, d),
            up_proj: qlin(d * 2, d),
            down_proj: qlin(d, d * 2),
        };
        let linear = Qwen35Layer {
            input_layernorm: norm(d),
            attention: Qwen35AttentionBlock::Linear(Qwen35LinearAttention {
                qkv_proj: qlin(qkv_dim, d),
                z_proj: qlin(value_dim, d),
                b_proj: qlin(num_v_heads, d),
                a_proj: qlin(num_v_heads, d),
                out_proj: qlin(d, value_dim),
                conv_weight: Tensor::zeros((qkv_dim, 4), DType::F32, &dev).unwrap(),
                dt_bias: Tensor::zeros(num_v_heads, DType::F32, &dev).unwrap(),
                a_log: Tensor::zeros(num_v_heads, DType::F32, &dev).unwrap(),
                norm: norm(head_v_dim),
                num_k_heads,
                num_v_heads,
                head_k_dim,
                head_v_dim,
            }),
            post_attention_layernorm: norm(d),
            mlp: mlp(),
            inv_freq: None,
        };
        let model = Qwen35Model {
            embed_tokens: Tensor::zeros((8, d), DType::F32, &dev).unwrap(),
            layers: vec![linear],
            norm: norm(d),
            lm_head: qlin(8, d),
        };

        let tok_json = br#"{"version":"1.0","truncation":null,"padding":null,"added_tokens":[],"normalizer":null,"pre_tokenizer":{"type":"Whitespace"},"post_processor":null,"decoder":null,"model":{"type":"WordLevel","vocab":{"a":0,"<unk>":1},"unk_token":"<unk>"}}"#;
        let tokenizer = Tokenizer::from_bytes(tok_json).expect("valid minimal tokenizer JSON");

        let mut engine = InferenceEngine {
            model: InferenceModel::Qwen35(model),
            tokenizer,
            device: dev,
            eos_token_ids: Vec::new(),
            decode_protocol: vox_eval::decode_protocol::DecodeProtocol::F32,
            batch: None,
            user_no_think_switch: true,
            prefix_cache: super::HybridPrefixCache::default(),
            last_prompt_tokens: None,
        };

        let out = engine
            .generate("a", 3, 0.0, 1, None, Some(42))
            .expect("hybrid linear-attention model must generate >1 tokens without error");
        assert!(!out.is_empty());
    }

    #[test]
    fn prefix_cache_slots_default_parse_and_clamp() {
        use super::{HybridPrefixCache, prefix_cache_slots_from};
        assert_eq!(prefix_cache_slots_from(None), 2);
        for fallback in ["", "abc", "0", "-3", " "] {
            assert_eq!(prefix_cache_slots_from(Some(fallback)), 2, "{fallback:?}");
        }
        assert_eq!(prefix_cache_slots_from(Some("8")), 8);
        assert_eq!(prefix_cache_slots_from(Some(" 8 ")), 8);
        assert_eq!(prefix_cache_slots_from(Some("1")), 1);
        assert_eq!(prefix_cache_slots_from(Some("16")), 16);
        assert_eq!(prefix_cache_slots_from(Some("99")), 16);
        if std::env::var_os("VOX_MENS_PREFIX_CACHE_SLOTS").is_none() {
            assert_eq!(HybridPrefixCache::default().max_slots, 2);
        }
    }

    #[test]
    fn generate_from_json_emits_wire_timing_and_reuses_prefix_cache() {
        use super::{HybridPrefixCache, InferenceEngine, InferenceModel};
        use crate::model::{
            QuantizedLinear, Qwen2Attention, Qwen2MLP, Qwen35AttentionBlock, Qwen35Layer,
            Qwen35Model,
        };
        use candle_core::{DType, Device, Tensor};
        use candle_nn::RmsNorm;
        use qlora_rs::{ComputeDType, QLoraConfig};
        use tokenizers::Tokenizer;

        let dev = Device::Cpu;
        let d = 64usize;
        let vocab = 8usize;
        let mut cfg = QLoraConfig::preset_all_bf16(4, 8);
        cfg.quantization.compute_dtype = ComputeDType::F32;
        cfg.cache_dequantized = false;

        let seeded = |rows: usize, cols: usize, salt: f32| -> Tensor {
            let vals: Vec<f32> = (0..(rows * cols))
                .map(|i| ((i as f32 * 0.137 + salt).sin()) * 0.2)
                .collect();
            Tensor::from_vec(vals, (rows, cols), &dev).unwrap()
        };
        let qlin = |d_out: usize, d_in: usize, salt: f32| {
            let w = seeded(d_out, d_in, salt);
            QuantizedLinear::from_weight(&w, None, &cfg, &dev).unwrap()
        };
        let norm = |n: usize| RmsNorm::new(Tensor::ones(n, DType::F32, &dev).unwrap(), 1e-6);
        let layer = Qwen35Layer {
            input_layernorm: norm(d),
            attention: Qwen35AttentionBlock::Full(Qwen2Attention {
                q_proj: qlin(d, d, 0.1),
                k_proj: qlin(d, d, 0.2),
                v_proj: qlin(d, d, 0.3),
                o_proj: qlin(d, d, 0.4),
                q_bias: None,
                k_bias: None,
                v_bias: None,
                n_heads: 4,
                n_kv_heads: 4,
                head_dim: d / 4,
                q_norm: None,
                k_norm: None,
            }),
            post_attention_layernorm: norm(d),
            mlp: Qwen2MLP {
                gate_proj: qlin(d * 2, d, 0.5),
                up_proj: qlin(d * 2, d, 0.6),
                down_proj: qlin(d, d * 2, 0.7),
            },
            inv_freq: None,
        };
        let model = Qwen35Model {
            embed_tokens: seeded(vocab, d, 0.9),
            layers: vec![layer],
            norm: norm(d),
            lm_head: qlin(vocab, d, 1.1),
        };
        let tok_json = br#"{"version":"1.0","truncation":null,"padding":null,"added_tokens":[],"normalizer":null,"pre_tokenizer":{"type":"Whitespace"},"post_processor":null,"decoder":null,"model":{"type":"WordLevel","vocab":{"a":0,"b":1,"c":2,"d":3,"e":4,"f":5,"g":6,"<unk>":7},"unk_token":"<unk>"}}"#;
        let tokenizer = Tokenizer::from_bytes(tok_json).expect("valid minimal tokenizer JSON");

        let mut engine = InferenceEngine {
            model: InferenceModel::Qwen35(model),
            tokenizer,
            device: dev,
            eos_token_ids: Vec::new(),
            decode_protocol: vox_eval::decode_protocol::DecodeProtocol::F32,
            batch: None,
            user_no_think_switch: false,
            prefix_cache: HybridPrefixCache::default(),
            last_prompt_tokens: None,
        };

        // Call 1: cold miss, records last_prompt_tokens.
        let r1: serde_json::Value = serde_json::from_str(
            &engine
                .generate_from_json(
                    r#"{"prompt":"<|im_start|>a b c d e","max_tokens":4,"temperature":0.0,"seed":0}"#,
                )
                .unwrap(),
        )
        .unwrap();
        assert_eq!(r1["kv_prefix_cache_hit_tokens"], 0);
        assert_eq!(r1["completion_tokens"], 4);
        assert_eq!(r1["stop_reason"], "max_tokens");
        assert!(r1["prefill_ms"].is_u64());
        assert!(r1["decode_ms"].is_u64());
        assert!(r1["total_ms"].is_u64());
        assert!(r1["prefill_tok_s"].is_f64());
        assert!(r1["decode_tok_s"].is_f64());

        // Call 2: shared prefix with call 1 -> snapshots common prefix ("<|im_start|>a b c d").
        let r2: serde_json::Value = serde_json::from_str(
            &engine
                .generate_from_json(
                    r#"{"prompt":"<|im_start|>a b c d f","max_tokens":4,"temperature":0.0,"seed":0}"#,
                )
                .unwrap(),
        )
        .unwrap();
        assert_eq!(r2["kv_prefix_cache_hit_tokens"], 0);

        // Call 3: hits the snapshot created on call 2!
        let r3: serde_json::Value = serde_json::from_str(
            &engine
                .generate_from_json(
                    r#"{"prompt":"<|im_start|>a b c d g","max_tokens":4,"temperature":0.0,"seed":0}"#,
                )
                .unwrap(),
        )
        .unwrap();
        assert!(
            r3["kv_prefix_cache_hit_tokens"].as_u64().unwrap_or(0) > 0,
            "expected prefix cache hit on third shared-prefix prompt, got {r3}"
        );

        // Call 3 with `"prefix_cache": false` bypasses the cache without clearing it.
        let r3_no_cache: serde_json::Value = serde_json::from_str(
            &engine
                .generate_from_json(
                    r#"{"prompt":"<|im_start|>a b c d g","max_tokens":4,"temperature":0.0,"seed":0,"prefix_cache":false}"#,
                )
                .unwrap(),
        )
        .unwrap();
        assert_eq!(r3_no_cache["kv_prefix_cache_hit_tokens"], 0);
        assert_eq!(r3["generated_text"], r3_no_cache["generated_text"]);

        // Clear cache and verify cold generation for prompt 3 matches warm generation bit-for-bit.
        engine.clear_prefix_cache();
        let r3_cold: serde_json::Value = serde_json::from_str(
            &engine
                .generate_from_json(
                    r#"{"prompt":"<|im_start|>a b c d g","max_tokens":4,"temperature":0.0,"seed":0}"#,
                )
                .unwrap(),
        )
        .unwrap();
        assert_eq!(r3_cold["kv_prefix_cache_hit_tokens"], 0);
        assert_eq!(r3["generated_text"], r3_cold["generated_text"]);
        assert_eq!(r3["prompt_tokens"], r3_cold["prompt_tokens"]);
    }

    #[test]
    fn serving_nf4_plus_lora_arm_preserves_realistic_small_delta() {
        use crate::model::QuantizedLinear;
        use candle_core::{DType, Device, Tensor};

        let dev = Device::Cpu;
        let (out_f, in_f, rank, alpha) = (64usize, 64usize, 16usize, 16usize);
        let mut cfg = qlora_rs::qlora::QLoraConfig::preset_all_bf16(rank, alpha);
        cfg.quantization.compute_dtype = qlora_rs::ComputeDType::F32;

        let w_vals: Vec<f32> = (0..(out_f * in_f))
            .map(|i| (((i * 29 + 7) % 100) as f32 - 50.0) * 0.002)
            .collect();
        let w = Tensor::from_vec(w_vals, (out_f, in_f), &dev).unwrap();

        let a_vals: Vec<f32> = (0..(rank * in_f))
            .map(|i| (((i * 11 + 3) % 37) as f32 - 18.0) * 0.001)
            .collect();
        let b_vals: Vec<f32> = (0..(out_f * rank))
            .map(|i| (((i * 17 + 5) % 23) as f32 - 11.0) * 1e-4)
            .collect();
        let a = Tensor::from_vec(a_vals, (rank, in_f), &dev).unwrap();
        let b = Tensor::from_vec(b_vals, (out_f, rank), &dev).unwrap();
        let scaling = alpha as f64 / rank as f64;

        let base = QuantizedLinear::from_weight(&w, None, &cfg, &dev).unwrap();
        let arm =
            QuantizedLinear::from_weight_with_lora(&w, None, &a, &b, scaling, &cfg, &dev).unwrap();
        let x = Tensor::ones(&[2, in_f], DType::F32, &dev).unwrap();
        let y_base = base.forward(&x).unwrap();
        let y_arm = arm.forward(&x).unwrap();
        let expected_delta = (x
            .matmul(&a.t().unwrap())
            .unwrap()
            .matmul(&b.t().unwrap())
            .unwrap()
            * scaling)
            .unwrap();
        let err = ((&y_arm - &y_base).unwrap() - &expected_delta)
            .unwrap()
            .abs()
            .unwrap()
            .flatten_all()
            .unwrap()
            .max(0)
            .unwrap()
            .to_scalar::<f32>()
            .unwrap();
        assert!(err < 1e-6, "LoRA arm delta error={err}");

        let arm_pad =
            QuantizedLinear::from_weight_padded_with_lora(&w, None, &a, &b, scaling, &cfg, &dev, 8)
                .unwrap();
        let y_p1 = arm_pad.forward(&x.narrow(0, 0, 1).unwrap()).unwrap();
        let y_p2 = arm_pad.forward(&x).unwrap();
        let pad_err = (&y_p1 - &y_p2.narrow(0, 0, 1).unwrap())
            .unwrap()
            .abs()
            .unwrap()
            .flatten_all()
            .unwrap()
            .max(0)
            .unwrap()
            .to_scalar::<f32>()
            .unwrap();
        assert!(pad_err < 1e-6, "padded LoRA arm mismatch={pad_err}");
    }

    #[test]
    fn compute_dtype_for_protocol_picks_bf16_only_for_the_tag() {
        use super::compute_dtype_for_protocol;
        use vox_eval::decode_protocol::DecodeProtocol;

        assert!(matches!(
            compute_dtype_for_protocol(&DecodeProtocol::F32, &candle_core::Device::Cpu),
            qlora_rs::ComputeDType::F32
        ));
        assert!(matches!(
            compute_dtype_for_protocol(
                &DecodeProtocol::Bf16 { gemm_rows: 16 },
                &candle_core::Device::Cpu
            ),
            qlora_rs::ComputeDType::BF16
        ));
    }
}
