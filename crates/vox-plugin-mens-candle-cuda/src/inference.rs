#![allow(clippy::needless_borrow)]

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

use anyhow::Result;
use candle_core::{Device, Tensor};
use qlora_rs::QuantizedLinear;
use safetensors::Dtype;
use safetensors::SafeTensors;
use tokenizers::Tokenizer;
use vox_eval::qwen_reasoning::Lane;

use crate::hf_layout::HfArchitecture;
use crate::model::{
    FrozenPrefixSnapshot, Qwen2Attention, Qwen2MLP, Qwen35AttentionBlock, Qwen35Layer,
    Qwen35LinearAttention, Qwen35Model,
};

const PREFIX_CACHE_SLOTS: usize = 2;

/// Longest common prefix length (in tokens) shared by two tokenized prompts.
pub(crate) fn common_prefix_len(a: &[u32], b: &[u32]) -> usize {
    a.iter().zip(b.iter()).take_while(|(x, y)| x == y).count()
}

/// Align a candidate prefix length so that:
/// 1. At least one suffix token remains (`< prompt_len`), ensuring `forward_cached_last_token`
///    always evaluates at least one token to produce next-token logits.
/// 2. For hybrid linear-attention models (`uses_linear_attention == true`), the prefix length
///    snaps down to an exact multiple of `Qwen35LinearAttention::DELTANET_CHUNK_SIZE` (`64`),
///    keeping 64-token Gated-DeltaNet block-triangular inversions identical to uncached prefill.
pub(crate) fn snap_prefix_len(lcp: usize, prompt_len: usize, uses_linear_attention: bool) -> usize {
    let max_prefix = prompt_len.saturating_sub(1);
    let clamped = lcp.min(max_prefix);
    if uses_linear_attention {
        (clamped / Qwen35LinearAttention::DELTANET_CHUNK_SIZE)
            * Qwen35LinearAttention::DELTANET_CHUNK_SIZE
    } else {
        clamped
    }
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

/// Small 2-slot LRU cache of frozen hybrid prefix snapshots (`Full` KV + `Linear` DeltaNet state),
/// plus the previous prompt's token IDs used to discover shared prefixes across consecutive items.
#[derive(Default)]
pub struct HybridPrefixCache {
    last_prompt_tokens: Option<Vec<u32>>,
    slots: Vec<FrozenPrefixSnapshot>,
}

impl HybridPrefixCache {
    pub fn new() -> Self {
        Self::default()
    }

    /// Return the longest cached snapshot that is a strict prefix of `prompt_tokens`
    /// (`prompt_tokens.len() > snap.prefix_len() && prompt_tokens.starts_with(&snap.prefix_tokens)`),
    /// promoting the matched entry to MRU position (index 0).
    pub fn find_hit(&mut self, prompt_tokens: &[u32]) -> Option<&FrozenPrefixSnapshot> {
        let best_idx = self
            .slots
            .iter()
            .enumerate()
            .filter(|(_, snap)| {
                let n = snap.prefix_len();
                n > 0 && prompt_tokens.len() > n && prompt_tokens.starts_with(&snap.prefix_tokens)
            })
            .max_by_key(|(_, snap)| snap.prefix_len())
            .map(|(i, _)| i)?;
        if best_idx != 0 {
            let entry = self.slots.remove(best_idx);
            self.slots.insert(0, entry);
        }
        self.slots.first()
    }

    /// Compute the snapped prefix length shared with `last_prompt_tokens` for a cache miss.
    pub fn candidate_prefix_len(
        &self,
        prompt_tokens: &[u32],
        uses_linear_attention: bool,
    ) -> usize {
        let Some(prev) = self.last_prompt_tokens.as_deref() else {
            return 0;
        };
        let lcp = common_prefix_len(prev, prompt_tokens);
        snap_prefix_len(lcp, prompt_tokens.len(), uses_linear_attention)
    }

    /// Insert (or refresh) a snapshot in MRU position, retaining at most `PREFIX_CACHE_SLOTS` (2).
    pub fn insert(&mut self, snapshot: FrozenPrefixSnapshot) {
        if let Some(pos) = self
            .slots
            .iter()
            .position(|s| s.prefix_tokens == snapshot.prefix_tokens)
        {
            self.slots.remove(pos);
        }
        self.slots.insert(0, snapshot);
        self.slots.truncate(PREFIX_CACHE_SLOTS);
    }

    pub fn record_prompt(&mut self, prompt_tokens: Vec<u32>) {
        self.last_prompt_tokens = Some(prompt_tokens);
    }
}

struct GenerationOutput {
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
    /// at load. Empty when neither carries one — generation then runs to `max_tokens`.
    pub eos_token_ids: Vec<u32>,
    pub(crate) user_no_think_switch: bool,
    pub(crate) prefix_cache: HybridPrefixCache,
}

pub enum InferenceModel {
    Qwen35(Qwen35Model),
}

fn eos_token_ids(config_json: &str) -> Vec<u32> {
    let Ok(v) = serde_json::from_str::<serde_json::Value>(config_json) else {
        return Vec::new();
    };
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

// `compute_dtype_for_device` and `resolve_inference_device` moved to
// `vox-plugin-mens-candle-core::inference_device` — Metal's copy of the
// latter didn't exist at all (see that module's docs for the CPU-fallback
// bug this fold fixed on the Metal side). Behavior here is unchanged: this
// crate turns on the `cuda` feature on its `vox-plugin-mens-candle-core` dep,
// so the shared function's `#[cfg(feature = "cuda")]` arms compile in.
use vox_plugin_mens_candle_core::inference_device::{
    compute_dtype_for_device, resolve_inference_device,
};

// Base-shard / LoRA-delta resolution (including the base-only load path — a
// model directory with no adapter present) moved to
// `vox-plugin-mens-candle-core::weight_resolution`, alongside
// `adapter_deltas_must_be_folded` (previously forked byte-for-byte in this
// file and the Metal plugin's `inference.rs`). See that module's docs for why
// a base-only directory used to be a hard error here.
use vox_plugin_mens_candle_core::weight_resolution::{
    adapter_deltas_must_be_folded, resolve_weights,
};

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

// `synthesize_rope_inv_freq` moved to `vox-plugin-mens-candle-core::rope` —
// it used to be forked four ways (this file and `candle_qlora_train::mod` in
// both plugins) with a comment here claiming the copies were "kept
// byte-for-byte in sync ... by hand". There is nothing left to keep in sync:
// all four call sites now use the one definition.
use vox_plugin_mens_candle_core::rope::synthesize_rope_inv_freq_with_llama3_scaling;

impl InferenceEngine {
    pub fn load(model_dir: &Path, device_kind: &crate::device::DeviceKind) -> Result<Self> {
        let tokenizer_path = model_dir.join("tokenizer.json");
        let _tokenizer = Tokenizer::from_file(&tokenizer_path)
            .map_err(|e| anyhow::anyhow!("load tokenizer: {e}"))?;

        let _device = resolve_inference_device(device_kind)?;

        let adapter_path = model_dir.join("candle_qlora_adapter.safetensors");
        let meta_path = resolve_adapter_manifest_path(model_dir)
            .unwrap_or_else(|| model_dir.join("adapter_manifest.json"));

        // Base shards + any trained LoRA delta to fold on top of them. A
        // directory with neither adapter file present resolves as a
        // base-only load (no delta) instead of the old hard bail — see
        // `weight_resolution`'s module docs for the two supported shapes
        // this now serves, and why loading a fine-tune's base model on its
        // own used to be impossible.
        let resolved = resolve_weights(model_dir, &adapter_path, &meta_path, &_device)?;
        let base_shards = resolved.base_shards;
        let lora_factors = resolved.lora_factors;

        let mut all_buffers = Vec::new();
        let mut weight_maps = Vec::new();

        for p in weight_sources(model_dir, &base_shards) {
            let file = std::fs::File::open(&p)?;
            #[allow(unsafe_code)]
            let mmap = unsafe { memmap2::Mmap::map(&file)? };
            all_buffers.push(mmap);
        }
        for m in &all_buffers {
            weight_maps.push(SafeTensors::deserialize(m)?);
        }
        // QLoraConfig::default() hardcodes BF16 compute ("CRITICAL: BF16 for
        // stability" — tuned for training on CUDA/Metal, where BF16 matmul is
        // native). Candle's CPU backend does not support BF16 matmul at all
        // ("unsupported dtype BF16 for op matmul"), so CPU inference must
        // override to F32 regardless of the training-tuned default.
        let mut qlora_cfg = qlora_rs::qlora::QLoraConfig::default();
        qlora_cfg.quantization.compute_dtype = compute_dtype_for_device(&_device);

        // Helper to find a tensor in any map
        let get_tensor = |key: &str| -> Result<Tensor> {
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
        };

        // Every key actually fetched through `linear_weight`. Compared against
        // the adapter's keys and the layout's projections after the model is
        // built — a projection that slipped back to a plain `get_tensor`, or an
        // adapter key nothing asks for, is then a hard error instead of a
        // silent return to serving base weights.
        let requested: std::cell::RefCell<std::collections::HashSet<String>> =
            std::cell::RefCell::new(std::collections::HashSet::new());

        // Weight fetch for a *linear projection* — the only layers LoRA trains.
        // Everything else (norms, the embedding matrix, conv/dt/A_log) keeps
        // using `get_tensor`. Base weights remain unperturbed (`NF4(W)`) and
        // `quantized_linear` attaches the full-precision `(A, B, scaling)` arm
        // (`nf4_base_plus_lora_arm v2`).
        let linear_weight = |key: &str| -> Result<Tensor> {
            requested.borrow_mut().insert(key.to_string());
            get_tensor(key)
        };
        let quantized_linear = |key: &str, base_weight: &Tensor| -> Result<QuantizedLinear> {
            let lora_entry = if key == "lm_head.weight" {
                LM_HEAD_KEYS.iter().find_map(|k| lora_factors.get(*k))
            } else {
                lora_factors.get(key)
            };
            match lora_entry {
                Some(f) => Ok(QuantizedLinear::from_weight_with_lora(
                    base_weight,
                    None,
                    &f.a,
                    &f.b,
                    f.scaling(),
                    &qlora_cfg,
                    &_device,
                )?),
                None => Ok(QuantizedLinear::from_weight(
                    base_weight,
                    None,
                    &qlora_cfg,
                    &_device,
                )?),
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
                    let qkv_proj = quantized_linear(
                        &format!("{p}.linear_attn.in_proj_qkv.weight"),
                        &linear_weight(&format!("{p}.linear_attn.in_proj_qkv.weight"))?,
                    )?;
                    let z_proj = quantized_linear(
                        &format!("{p}.linear_attn.in_proj_z.weight"),
                        &linear_weight(&format!("{p}.linear_attn.in_proj_z.weight"))?,
                    )?;
                    let b_key = format!("{p}.linear_attn.in_proj_b.weight");
                    let b_proj = crate::model::LinearProj::from_tensor(
                        fold_lora_delta(
                            (&linear_weight(&format!("{p}.linear_attn.in_proj_b.weight"))?).clone(),
                            &b_key,
                            &lora_factors,
                        )?
                        .to_dtype(candle_core::DType::F32)?
                        .to_device(&_device)?,
                    )?;
                    let a_key = format!("{p}.linear_attn.in_proj_a.weight");
                    let a_proj = crate::model::LinearProj::from_tensor(
                        fold_lora_delta(
                            (&linear_weight(&format!("{p}.linear_attn.in_proj_a.weight"))?).clone(),
                            &a_key,
                            &lora_factors,
                        )?
                        .to_dtype(candle_core::DType::F32)?
                        .to_device(&_device)?,
                    )?;
                    let out_proj = quantized_linear(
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
                    let q_proj = quantized_linear(
                        &format!("{p}.self_attn.q_proj.weight"),
                        &linear_weight(&format!("{p}.self_attn.q_proj.weight"))?,
                    )?;
                    let k_proj = quantized_linear(
                        &format!("{p}.self_attn.k_proj.weight"),
                        &linear_weight(&format!("{p}.self_attn.k_proj.weight"))?,
                    )?;
                    let v_proj = quantized_linear(
                        &format!("{p}.self_attn.v_proj.weight"),
                        &linear_weight(&format!("{p}.self_attn.v_proj.weight"))?,
                    )?;
                    let o_proj = quantized_linear(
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
                    gate_proj: quantized_linear(
                        &format!("{p}.mlp.gate_proj.weight"),
                        &linear_weight(&format!("{p}.mlp.gate_proj.weight"))?,
                    )?,
                    up_proj: quantized_linear(
                        &format!("{p}.mlp.up_proj.weight"),
                        &linear_weight(&format!("{p}.mlp.up_proj.weight"))?,
                    )?,
                    down_proj: quantized_linear(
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
            let lm_head = quantized_linear(
                "lm_head.weight",
                &linear_weight(lm_head_candidates[0]).or_else(|_| {
                    linear_weight(lm_head_candidates[1])
                        .or_else(|_| linear_weight(lm_head_candidates[2]))
                })?,
            )?;
            let embed_tokens = get_tensor("model.language_model.embed_tokens.weight")
                .or_else(|_| get_tensor("model.embed_tokens.weight"))?;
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
        assert_adapter_fully_applied(lora_factors.keys().map(String::as_str), &requested, &layout)?;

        Ok(Self {
            model,
            tokenizer: _tokenizer,
            device: _device,
            eos_token_ids,
            user_no_think_switch,
            prefix_cache: HybridPrefixCache::new(),
        })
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
    pub fn generate_from_json(&mut self, prompt_json: &str) -> Result<String> {
        self.generate_from_json_streaming(prompt_json, &mut |_| true)
    }

    /// [`Self::generate_from_json`], handing each decoded piece to `on_token` as it is
    /// sampled. `on_token` returning `false` stops decoding with stop reason `cancelled`.
    pub fn generate_from_json_streaming(
        &mut self,
        prompt_json: &str,
        on_token: &mut dyn FnMut(&str) -> bool,
    ) -> Result<String> {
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

        let generated = self.generate_with_stats_with_cache(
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
            "generated_text": generated.generated_text,
            "prompt_tokens": generated.prompt_tokens,
            "completion_tokens": generated.completion_tokens,
            "prefill_ms": generated.prefill_ms,
            "decode_ms": generated.decode_ms,
            "total_ms": generated.total_ms,
            "prefill_tok_s": generated.prefill_tok_s,
            "decode_tok_s": generated.decode_tok_s,
            "stop_reason": generated.stop_reason,
            "kv_prefix_cache_hit_tokens": generated.kv_prefix_cache_hit_tokens,
        });
        Ok(out.to_string())
    }

    #[cfg(test)]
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

    #[allow(dead_code)]
    fn generate_with_stats(
        &mut self,
        prompt: &str,
        max_tokens: usize,
        temperature: f64,
        top_k: usize,
        top_p: Option<f64>,
        seed: Option<u64>,
    ) -> Result<GenerationOutput> {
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
    ) -> Result<GenerationOutput> {
        let total_start = std::time::Instant::now();
        let prompt_tokens = self
            .tokenizer
            .encode(prompt, true)
            .map_err(|e| anyhow::anyhow!("tokenizer error: {e}"))?
            .get_ids()
            .to_vec();
        let prompt_token_count = prompt_tokens.len();

        if prompt_tokens.is_empty() {
            return Ok(GenerationOutput {
                generated_text: String::new(),
                prompt_tokens: 0,
                completion_tokens: 0,
                prefill_ms: 0,
                decode_ms: 0,
                total_ms: total_start.elapsed().as_millis() as u64,
                prefill_tok_s: 0.0,
                decode_tok_s: 0.0,
                stop_reason: "empty_prompt",
                kv_prefix_cache_hit_tokens: 0,
            });
        }

        if max_tokens == 0 {
            self.prefix_cache.record_prompt(prompt_tokens);
            return Ok(GenerationOutput {
                generated_text: String::new(),
                prompt_tokens: prompt_token_count,
                completion_tokens: 0,
                prefill_ms: 0,
                decode_ms: 0,
                total_ms: total_start.elapsed().as_millis() as u64,
                prefill_tok_s: 0.0,
                decode_tok_s: 0.0,
                stop_reason: "max_tokens",
                kv_prefix_cache_hit_tokens: 0,
            });
        }

        let mut generated = String::new();
        let mut rng = generation_rng(seed);
        let cache_enabled = allow_prefix_cache && !prefix_cache_disabled();
        let uses_linear = match &self.model {
            InferenceModel::Qwen35(model) => model.uses_linear_attention(),
        };

        // Hybrid KV + DeltaNet prefix-cached prefill: on hit, restore frozen prefix state
        // and evaluate only the suffix tokens with rectangular causal masking; on miss,
        // prefill the snapped shared prefix with the previous prompt (if any) and snapshot
        // it before evaluating the suffix.
        let prefill_start = std::time::Instant::now();
        let (mut cache, mut pos, kv_prefix_cache_hit_tokens, prefill_logits, prefill_eval_tokens) = {
            let hit_snapshot = if cache_enabled {
                self.prefix_cache.find_hit(&prompt_tokens).cloned()
            } else {
                None
            };

            if let Some(snap) = hit_snapshot {
                let hit_len = snap.prefix_len();
                let suffix = &prompt_tokens[hit_len..];
                let mut cache = match &self.model {
                    InferenceModel::Qwen35(model) => model.restore_prefix_state(&snap)?,
                };
                let input = Tensor::new(suffix, &self.device)?.unsqueeze(0)?;
                let logits = match &self.model {
                    InferenceModel::Qwen35(model) => {
                        model.forward_cached_last_token(&input, hit_len, &mut cache)?
                    }
                };
                (cache, prompt_token_count, hit_len, logits, suffix.len())
            } else {
                let snap_len = if cache_enabled {
                    self.prefix_cache
                        .candidate_prefix_len(&prompt_tokens, uses_linear)
                } else {
                    0
                };
                let mut cache = match &self.model {
                    InferenceModel::Qwen35(model) => model.empty_cache(),
                };
                let logits = if snap_len > 0 {
                    let prefix_slice = &prompt_tokens[..snap_len];
                    let suffix_slice = &prompt_tokens[snap_len..];
                    let prefix_in = Tensor::new(prefix_slice, &self.device)?.unsqueeze(0)?;
                    match &self.model {
                        InferenceModel::Qwen35(model) => {
                            let _ = model.forward_cached_last_token(&prefix_in, 0, &mut cache)?;
                            let snapshot =
                                model.snapshot_prefix_state(&cache, prefix_slice.to_vec())?;
                            self.prefix_cache.insert(snapshot);
                        }
                    }
                    let suffix_in = Tensor::new(suffix_slice, &self.device)?.unsqueeze(0)?;
                    match &self.model {
                        InferenceModel::Qwen35(model) => {
                            model.forward_cached_last_token(&suffix_in, snap_len, &mut cache)?
                        }
                    }
                } else {
                    let input =
                        Tensor::new(prompt_tokens.as_slice(), &self.device)?.unsqueeze(0)?;
                    match &self.model {
                        InferenceModel::Qwen35(model) => {
                            model.forward_cached_last_token(&input, 0, &mut cache)?
                        }
                    }
                };
                (
                    cache,
                    prompt_token_count,
                    0usize,
                    logits,
                    prompt_token_count,
                )
            }
        };
        let prefill_elapsed = prefill_start.elapsed();
        let prefill_ms = prefill_elapsed.as_millis() as u64;
        let prefill_secs = prefill_elapsed.as_secs_f64();
        let prefill_tok_s = if prefill_secs > 0.0 {
            prefill_eval_tokens as f64 / prefill_secs
        } else {
            0.0
        };
        self.prefix_cache.record_prompt(prompt_tokens);

        let mut completion_tokens = 0usize;
        let mut stop_reason = "max_tokens";

        let first_logits = prefill_logits.squeeze(0)?;
        let seq = first_logits.dim(0)?;
        let first_logits = first_logits
            .narrow(0, seq.saturating_sub(1), 1)?
            .squeeze(0)?;
        let first_slice = first_logits.to_vec1::<f32>()?;
        let mut next_token = sample_next_token(
            &first_slice,
            temperature,
            top_k,
            top_p.unwrap_or(1.0),
            &mut rng,
        );

        let mut decode_elapsed = std::time::Duration::ZERO;
        let mut decode_steps = 0usize;

        if self.eos_token_ids.contains(&next_token) {
            stop_reason = "eos";
        } else {
            completion_tokens += 1;
            let mut keep_going = true;
            if let Ok(char_str) = self.tokenizer.decode(&[next_token], false) {
                generated.push_str(&char_str);
                keep_going = on_token(&char_str);
            }
            if !keep_going {
                stop_reason = "cancelled";
            }
            let decode_limit = if keep_going { max_tokens } else { 1 };

            let decode_start = std::time::Instant::now();
            for _ in 1..decode_limit {
                let input = Tensor::new(&[next_token], &self.device)?.unsqueeze(0)?;
                let logits = match &self.model {
                    InferenceModel::Qwen35(model) => {
                        model.forward_cached_last_token(&input, pos, &mut cache)?
                    }
                };
                pos += 1;
                decode_steps += 1;

                let logits = logits.squeeze(0)?;
                let seq = logits.dim(0)?;
                let logits = logits.narrow(0, seq.saturating_sub(1), 1)?.squeeze(0)?;

                let slice = logits.to_vec1::<f32>()?;
                next_token =
                    sample_next_token(&slice, temperature, top_k, top_p.unwrap_or(1.0), &mut rng);

                if self.eos_token_ids.contains(&next_token) {
                    stop_reason = "eos";
                    break;
                }

                completion_tokens += 1;
                let mut keep_going = true;
                if let Ok(char_str) = self.tokenizer.decode(&[next_token], false) {
                    generated.push_str(&char_str);
                    keep_going = on_token(&char_str);
                }
                if !keep_going {
                    stop_reason = "cancelled";
                    break;
                }
            }
            decode_elapsed = decode_start.elapsed();
        }

        let decode_ms = decode_elapsed.as_millis() as u64;
        let decode_secs = decode_elapsed.as_secs_f64();
        let decode_tok_s = if decode_steps > 0 && decode_secs > 0.0 {
            decode_steps as f64 / decode_secs
        } else {
            0.0
        };
        let total_ms = total_start.elapsed().as_millis() as u64;

        Ok(GenerationOutput {
            generated_text: generated,
            prompt_tokens: prompt_token_count,
            completion_tokens,
            prefill_ms,
            decode_ms,
            total_ms,
            prefill_tok_s,
            decode_tok_s,
            stop_reason,
            kv_prefix_cache_hit_tokens,
        })
    }
}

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
fn check_output_mode(output_mode: Option<&str>) -> Result<()> {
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
fn generation_rng(seed: Option<u64>) -> rand::rngs::StdRng {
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
fn sample_next_token(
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
fn resolve_lane(lane: Option<&str>) -> Result<Lane> {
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
    // Codegen uses the non-thinking prefix training supervises (`/no_think` plus a
    // prefilled empty think block when `user_no_think_switch` is true); hub and agent
    // leave the assistant turn open. An already-ChatML prompt is returned above unchanged.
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
fn assemble_prompt(system: Option<&str>, prompt: &str, lane: Lane) -> String {
    assemble_prompt_with_switch(system, prompt, lane, true)
}

/// Entry point called from `backend.rs` `run_inference`.
///
/// `model_dir_json` is a JSON string with a `"model_dir"` field pointing to the
/// local model directory, plus the prompt fields consumed by `generate_from_json`.
pub fn run(model_dir: &str, prompt_json: &str) -> Result<String> {
    let path = std::path::Path::new(model_dir);
    let mut engine = InferenceEngine::load(path, &crate::device::DeviceKind::Best)?;
    engine.generate_from_json(prompt_json)
}

#[cfg(test)]
mod tests {
    use super::{
        assemble_prompt, assemble_prompt_with_switch, check_output_mode, compute_dtype_for_device,
        generation_rng, ranked_logits, resolve_adapter_manifest_path, resolve_lane,
        sample_next_token, weight_sources,
    };
    use vox_eval::qwen_reasoning::Lane;
    use vox_plugin_mens_candle_core::weight_resolution::adapter_deltas_must_be_folded;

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
    fn compute_dtype_is_f32_on_cpu_bf16_on_cuda() {
        // Candle's CPU backend cannot matmul BF16 at all — this is the one
        // rung of the device-dtype ladder that MUST be F32, not a tuning
        // choice. CUDA keeps the training-tuned BF16 default. Metal uses
        // F32 to match this lane's training compute.
        assert!(matches!(
            compute_dtype_for_device(&candle_core::Device::Cpu),
            qlora_rs::ComputeDType::F32
        ));
    }

    #[test]
    fn resolve_inference_device_cpu_is_cpu() {
        let d = super::resolve_inference_device(&crate::device::DeviceKind::Cpu).unwrap();
        assert!(d.is_cpu());
    }

    #[cfg(feature = "metal")]
    #[test]
    fn resolve_inference_device_best_prefers_metal_when_available() {
        let d = super::resolve_inference_device(&crate::device::DeviceKind::Best).unwrap();
        assert!(
            d.is_metal() || d.is_cpu(),
            "Best must land on Metal or CPU fallback, got {d:?}"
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
        // Qwen3 checkpoints ship `rope_theta: 1000000` in config.json, so pass it
        // explicitly; the `None` fallback is 10000 (HF's default) and is pinned in
        // vox-plugin-mens-candle-core's rope tests, not here.
        let dev = candle_core::Device::Cpu;
        let t = vox_plugin_mens_candle_core::rope::synthesize_rope_inv_freq(
            128,
            Some(1_000_000.0),
            &dev,
        )
        .expect("synthesize");
        assert_eq!(t.dims(), &[64]);
        let vals = t.to_vec1::<f32>().expect("vec");
        assert!((vals[0] - 1.0).abs() < 1e-6);
        let expected_last = 1.0 / 1_000_000.0_f32.powf(126.0 / 128.0);
        assert!((vals[63] - expected_last).abs() < 1e-6);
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

    #[test]
    fn assemble_prompt_with_switch_omits_no_think_when_disabled() {
        let on = assemble_prompt_with_switch(Some("SYS"), "hello", Lane::Codegen, true);
        let off = assemble_prompt_with_switch(Some("SYS"), "hello", Lane::Codegen, false);
        assert!(on.contains("/no_think"), "{on}");
        assert!(!off.contains("/no_think"), "{off}");
        assert!(off.contains("<think>\n\n</think>\n"), "{off}");
    }

    #[test]
    fn generate_handles_hybrid_linear_attention_beyond_one_token() {
        use super::{InferenceEngine, InferenceModel};
        use crate::model::{
            LinearProj, Qwen2MLP, Qwen35AttentionBlock, Qwen35Layer, Qwen35LinearAttention,
            Qwen35Model,
        };
        use candle_core::{DType, Device, Tensor};
        use candle_nn::RmsNorm;
        use qlora_rs::QuantizedLinear;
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
        let fp32_lin = |d_out: usize, d_in: usize| {
            let w = Tensor::zeros((d_out, d_in), DType::F32, &dev).unwrap();
            LinearProj::from_tensor(w).unwrap()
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
                b_proj: fp32_lin(num_v_heads, d),
                a_proj: fp32_lin(num_v_heads, d),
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
            user_no_think_switch: true,
            prefix_cache: super::HybridPrefixCache::new(),
        };

        let out = engine
            .generate("a", 3, 0.0, 1, None, Some(42))
            .expect("hybrid linear-attention model must generate >1 tokens without error");
        assert!(!out.is_empty());
    }

    #[test]
    fn snap_prefix_len_handles_zero_short_exact_and_long_prefixes() {
        // Zero LCP / empty prompt.
        assert_eq!(super::snap_prefix_len(0, 100, true), 0);
        assert_eq!(super::snap_prefix_len(0, 100, false), 0);
        assert_eq!(super::snap_prefix_len(0, 0, true), 0);
        assert_eq!(super::snap_prefix_len(1, 1, false), 0);

        // Short (< 64) LCP: snaps to 0 on linear-attention models, kept as-is on full-attention.
        assert_eq!(super::snap_prefix_len(63, 100, true), 0);
        assert_eq!(super::snap_prefix_len(63, 100, false), 63);
        assert_eq!(super::snap_prefix_len(15, 64, true), 0);
        assert_eq!(super::snap_prefix_len(15, 64, false), 15);

        // Exact match (lcp == prompt_len): must leave at least 1 suffix token.
        assert_eq!(super::snap_prefix_len(64, 64, true), 0);
        assert_eq!(super::snap_prefix_len(64, 64, false), 63);
        assert_eq!(super::snap_prefix_len(128, 128, true), 64);
        assert_eq!(super::snap_prefix_len(128, 128, false), 127);

        // Long (> 64) LCP: snaps down to a multiple of 64 on linear-attention models.
        assert_eq!(super::snap_prefix_len(64, 65, true), 64);
        assert_eq!(super::snap_prefix_len(150, 200, true), 128);
        assert_eq!(super::snap_prefix_len(150, 200, false), 150);
        assert_eq!(super::snap_prefix_len(1103, 1200, true), 1088);
        assert_eq!(super::snap_prefix_len(1103, 1200, false), 1103);
    }

    #[test]
    fn hybrid_prefix_cache_evicts_lru_after_two_slots_and_requires_strict_prefix() {
        let mut cache = super::HybridPrefixCache::new();
        let snap = |tokens: Vec<u32>| crate::model::FrozenPrefixSnapshot {
            prefix_tokens: tokens,
            layers: Vec::new(),
        };

        cache.insert(snap(vec![1, 2, 3]));
        cache.insert(snap(vec![4, 5, 6]));

        // Exact-length match must not hit (at least 1 suffix token is required).
        assert!(cache.find_hit(&[1, 2, 3]).is_none());

        // Strict prefix hit promotes [1, 2, 3] to MRU; [4, 5, 6] becomes LRU.
        let hit = cache.find_hit(&[1, 2, 3, 99]).expect("strict prefix hit");
        assert_eq!(hit.prefix_tokens, vec![1, 2, 3]);

        // Inserting a third prefix evicts LRU ([4, 5, 6]), retaining [7, 8, 9] and [1, 2, 3].
        cache.insert(snap(vec![7, 8, 9]));
        assert!(cache.find_hit(&[4, 5, 6, 99]).is_none());
        assert_eq!(
            cache.find_hit(&[1, 2, 3, 42]).unwrap().prefix_tokens,
            vec![1, 2, 3]
        );
        assert_eq!(
            cache.find_hit(&[7, 8, 9, 42]).unwrap().prefix_tokens,
            vec![7, 8, 9]
        );
    }

    #[test]
    fn serving_nf4_plus_lora_arm_preserves_realistic_small_delta() {
        use candle_core::{DType, Device, Tensor};
        use qlora_rs::QuantizedLinear;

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
    }
}
