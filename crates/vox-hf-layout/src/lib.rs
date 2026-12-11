//! Minimal Hugging Face `config.json` parsing for architecture diagnostics and layout validation.
//! SSOT for `vox-populi` MENS tensor code and `vox-plugin-mens-candle-cuda`.

use std::path::Path;

use anyhow::Context;

use serde::Deserialize;
use serde_json::Value;
use vox_bounded_fs::read_utf8_path_capped;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HfArchitecture {
    Gpt2,
    Qwen35,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConfigDims {
    pub n_embd: usize,
    pub n_head: usize,
    pub n_layer: usize,
    pub vocab_size: usize,
}

/// Llama-3.1 piecewise RoPE frequency scaling parameters (`rope_scaling.rope_type == "llama3"`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Llama3RopeScaling {
    pub factor: f64,
    pub low_freq_factor: f64,
    pub high_freq_factor: f64,
    pub original_max_position_embeddings: usize,
}

/// Structured transformer layout from HF `config.json` (GPT-2, Qwen2-style, qwen3_5-style).
#[derive(Debug, Clone, PartialEq)]
pub struct HfTransformerLayout {
    /// GPT-2 vs stacked causal LM family.
    pub architecture: HfArchitecture,
    pub model_type: String,
    pub architectures: Vec<String>,
    /// Layer namespace prefix used for weight key construction.
    pub namespace_prefix: String,
    pub hidden_size: usize,
    pub num_attention_heads: usize,
    /// Key/value head count for GQA. Falls back to `num_attention_heads` when absent.
    pub num_key_value_heads: usize,
    pub num_hidden_layers: usize,
    pub vocab_size: usize,
    pub intermediate_size: Option<usize>,
    pub max_position_embeddings: Option<usize>,
    pub rope_theta: Option<f64>,
    pub rope_partial_rotary_factor: Option<f64>,
    /// qwen3_5 hybrid stack metadata (`linear_attention` / `full_attention`).
    pub layer_types: Vec<String>,
    pub linear_attention_heads: Option<usize>,
    pub full_attention_heads: Option<usize>,
    /// Optional explicit per-head dim for attention projections.
    pub head_dim: Option<usize>,
    /// qwen3_5 linear-attention key/value and value projection geometry.
    pub linear_num_key_heads: Option<usize>,
    pub linear_num_value_heads: Option<usize>,
    pub linear_key_head_dim: Option<usize>,
    pub linear_value_head_dim: Option<usize>,
    pub linear_conv_kernel_dim: Option<usize>,
    /// Whether the checkpoint ties `lm_head.weight` to the input embedding matrix.
    /// Read from `text_config.tie_word_embeddings` when the checkpoint is
    /// VLM-shaped (the text tower's own block is authoritative, matching how every
    /// other dim here is read), falling back to the root-level key. Defaults to
    /// `true` (the legacy tied-embeddings behavior) when the key is absent from
    /// both, since small Qwen3 dense checkpoints rely on that default.
    pub tie_word_embeddings: bool,
    /// Same numbers as the HF fields above, in [`ConfigDims`] shape (legacy / graph code).
    pub dims: ConfigDims,
}

/// True for tensor keys belonging to VLM vision towers
/// (`model.visual.*`, `visual.*`) or multi-token-prediction heads (`mtp.*`, `model.mtp.*`) — neither
/// is part of the text tower this crate extracts a layout for, and neither
/// should be requested, downloaded, or validated against by a text-only
/// QLoRA loader.
pub fn is_vision_or_mtp_key(key: &str) -> bool {
    key.starts_with("model.visual.")
        || key.starts_with("visual.")
        || key.starts_with("mtp.")
        || key.starts_with("model.mtp.")
}

impl HfTransformerLayout {
    /// True when attention, layernorm, and final RMSNorm layers use Qwen3.5+ zero-centered `(1.0 + weight)` scaling.
    ///
    /// Note: `linear_attn.norm` (`Qwen3_5RMSNormGated`) remains `1.0`-centered even when this is `true`,
    /// while dense `qwen3`, `qwen2`, `llama`, `mistral`, `granite`, and `gpt2` stay `1.0`-centered everywhere.
    pub fn uses_zero_centered_rmsnorm(&self) -> bool {
        let mt = self.model_type.to_ascii_lowercase();
        mt.starts_with("qwen3_5")
            || mt.starts_with("qwen3_6")
            || mt.starts_with("qwen3_8")
            || mt.starts_with("qwen3_next")
            || self.layer_types.iter().any(|t| t == "linear_attention")
    }

    /// Effective per-head rotary dimension honoring `partial_rotary_factor` (e.g. `256 * 0.25 = 64`),
    /// rounded down to an even number and clamped to `[2, head_dim]`.
    pub fn effective_rope_dim(&self, head_dim: usize) -> usize {
        if head_dim < 2 {
            return head_dim;
        }
        match self.rope_partial_rotary_factor {
            Some(f) if f.is_finite() && f > 0.0 && f < 1.0 => {
                let raw = (head_dim as f64 * f).round() as usize;
                let even = (raw / 2) * 2;
                even.clamp(2, head_dim)
            }
            _ => head_dim,
        }
    }
    /// Parse `config.json` at `path` into a structured layout.
    pub fn from_config_path(path: &Path) -> anyhow::Result<Self> {
        let raw =
            read_utf8_path_capped(path).with_context(|| format!("read {}", path.display()))?;
        Self::from_config_json_str(&raw).with_context(|| format!("parse {}", path.display()))
    }

    /// Parse a `config.json` string (tests + tooling).
    pub fn from_config_json_str(raw: &str) -> anyhow::Result<Self> {
        let v: Value = serde_json::from_str(raw)?;
        Self::from_value(&v)
    }

    /// Extract `rms_norm_eps` from a `config.json` string (`text_config` first, then root).
    pub fn parse_rms_norm_eps_str(raw: &str) -> Option<f64> {
        let v: Value = serde_json::from_str(raw).ok()?;
        let arch = classify_hf_architecture(&v);
        let cfg_source = qwen35_text_config(&v, arch).unwrap_or(&v);
        json_f64(cfg_source, "rms_norm_eps").or_else(|| json_f64(&v, "rms_norm_eps"))
    }

    /// Extract `rms_norm_eps` from `config.json` at `path`.
    pub fn parse_rms_norm_eps_path(path: &Path) -> Option<f64> {
        let raw = read_utf8_path_capped(path).ok()?;
        Self::parse_rms_norm_eps_str(&raw)
    }

    /// Extract Llama-3.1 RoPE scaling (`rope_scaling.rope_type == "llama3"`) from `config.json`.
    pub fn parse_llama3_rope_scaling_str(raw: &str) -> Option<Llama3RopeScaling> {
        let v: Value = serde_json::from_str(raw).ok()?;
        let arch = classify_hf_architecture(&v);
        let cfg_source = qwen35_text_config(&v, arch).unwrap_or(&v);
        let rs = cfg_source
            .get("rope_scaling")
            .filter(|x| x.is_object())
            .or_else(|| v.get("rope_scaling").filter(|x| x.is_object()))?;
        let rope_type = rs
            .get("rope_type")
            .or_else(|| rs.get("type"))
            .and_then(|x| x.as_str())?;
        if !rope_type.eq_ignore_ascii_case("llama3") {
            return None;
        }
        let factor = json_f64(rs, "factor")?;
        let low_freq_factor = json_f64(rs, "low_freq_factor")?;
        let high_freq_factor = json_f64(rs, "high_freq_factor")?;
        let original_max_position_embeddings = json_usize(rs, "original_max_position_embeddings")?;
        if !(factor.is_finite()
            && low_freq_factor.is_finite()
            && high_freq_factor.is_finite()
            && factor > 0.0
            && high_freq_factor > low_freq_factor
            && original_max_position_embeddings > 0)
        {
            return None;
        }
        Some(Llama3RopeScaling {
            factor,
            low_freq_factor,
            high_freq_factor,
            original_max_position_embeddings,
        })
    }

    /// Extract Llama-3.1 RoPE scaling from `config.json` at `path`.
    pub fn parse_llama3_rope_scaling_path(path: &Path) -> Option<Llama3RopeScaling> {
        let raw = read_utf8_path_capped(path).ok()?;
        Self::parse_llama3_rope_scaling_str(&raw)
    }

    fn from_value(v: &Value) -> anyhow::Result<Self> {
        validate_supported_hf_config(v)?;
        let architecture = classify_hf_architecture(v);
        let tc = qwen35_text_config(v, architecture);
        let root_model_type = v.get("model_type").and_then(|x| x.as_str()).unwrap_or("");
        let tc_model_type = tc
            .and_then(|c| c.get("model_type"))
            .and_then(|x| x.as_str())
            .unwrap_or("");
        let model_type = if !tc_model_type.is_empty() {
            tc_model_type.to_string()
        } else {
            root_model_type.to_string()
        };
        let model_l = model_type.to_lowercase();

        // vox-deprecated-since="0.6.0" retire-by="0.8.0" reason="Retired in favor of Qwen 3 (Qwen/Qwen3-8B)" canonical="Qwen/Qwen3-8B"
        if (model_l.contains("qwen2") || model_l.contains("qwen2.5")) && !model_l.contains("qwen3")
        {
            tracing::warn!(
                "Qwen 2.5 / Qwen2 detected: This architecture is DEPRECATED in Vox. \
                 Qwen 3 (active fine-tuning on Qwen3-8B) and Qwen 3.5 are the production defaults. Please migrate your base weights."
            );
        }
        let architectures: Vec<String> = v
            .get("architectures")
            .and_then(|a| a.as_array())
            .map(|arr| {
                arr.iter()
                    .filter_map(|x| x.as_str().map(str::to_string))
                    .collect()
            })
            .unwrap_or_default();

        // Vision-language / multimodal checkpoints (e.g. Qwen3.5-2B/4B and
        // Qwen3.8-27B ship as `Qwen3_5ForConditionalGeneration` with a
        // `vision_config` + image/video token ids) are loadable TEXT-ONLY when
        // they carry a separate `text_config` block: `qwen35_text_config` below
        // reads dims exclusively from that block, never from `vision_config`, so
        // there is nothing vision-specific for the text QLoRA trainer to choke
        // on. The weight loader never *requests* `model.visual.*` / `mtp.*`
        // tensors in the first place, because every lookup here is by exact key
        // name built from `namespace_prefix` (`model.language_model.layers.*`
        // for this text_config-wrapped shape) — nothing enumerates shard keys,
        // so vision/MTP tensors are skipped as an emergent side effect, not an
        // explicit filter. [`is_vision_or_mtp_key`] is that explicit check,
        // for callers (validation passes, diagnostics, shard selection)
        // that do enumerate keys and need to exclude these towers on purpose.
        // What genuinely cannot be trained is a VLM with NO text_config at all
        // — there would be nothing to extract dims from.
        let is_conditional_generation = architectures
            .iter()
            .any(|a| a.contains("ForConditionalGeneration"));
        let has_vision = v.get("vision_config").is_some()
            || v.get("image_token_id").is_some()
            || v.get("video_token_id").is_some();
        let has_text_config = qwen35_text_config(v, architecture).is_some();
        if (is_conditional_generation || has_vision) && !has_text_config {
            anyhow::bail!(
                "This checkpoint is a vision-language / multimodal model (architectures={architectures:?}\
                {}) with no text_config block to load a text tower from. Use a text-only causal LM \
                 (e.g. a Qwen2.5-Coder-*-Instruct or a text-only dense Qwen checkpoint), or a VLM \
                 checkpoint that ships a text_config (e.g. Qwen3.8-27B).",
                if has_vision {
                    ", has vision_config/image_token"
                } else {
                    ""
                }
            );
        }

        let cfg_source = qwen35_text_config(v, architecture).unwrap_or(v);
        // Read from `cfg_source` first, falling back to the root, for the same
        // reason every other field above reads `cfg_source`: on a VLM-shaped
        // checkpoint the text tower's own `text_config` block is authoritative,
        // and a wrapper-level root value can describe the multimodal model rather
        // than the text tower we are extracting. Identical either way for the
        // common case where `cfg_source == v`. Defaults to `true` (legacy tied
        // behavior) when absent from both, since small Qwen3 dense checkpoints
        // rely on that default.
        let tie_word_embeddings = json_bool(cfg_source, "tie_word_embeddings")
            .or_else(|| json_bool(v, "tie_word_embeddings"))
            .unwrap_or(true);

        // Llama / Mistral / Qwen2 / Qwen3.5 and many causal LMs.
        if let (Some(h), Some(nh), Some(nl), Some(vs)) = (
            json_usize(cfg_source, "hidden_size"),
            json_usize(cfg_source, "num_attention_heads"),
            json_usize(cfg_source, "num_hidden_layers"),
            json_usize(cfg_source, "vocab_size"),
        ) {
            let n_kv = json_usize(cfg_source, "num_key_value_heads").unwrap_or(nh);
            if h == 0 || nh == 0 || n_kv == 0 || nl == 0 || vs == 0 {
                anyhow::bail!(
                    "config.json dimensions must all be non-zero (got hidden_size={h}, num_attention_heads={nh}, num_key_value_heads={n_kv}, num_hidden_layers={nl}, vocab_size={vs})"
                );
            }
            let dims = ConfigDims {
                n_embd: h,
                n_head: nh,
                n_layer: nl,
                vocab_size: vs,
            };
            let mut layer_types = json_string_vec(cfg_source, "layer_types").unwrap_or_default();
            if !layer_types.is_empty() && layer_types.len() != nl {
                anyhow::bail!(
                    "config.json layer_types length ({}) does not match num_hidden_layers ({nl})",
                    layer_types.len()
                );
            }
            if layer_types.is_empty() {
                layer_types = vec!["full_attention".to_string(); nl];
            }
            // The `language_model.` weight-key infix is a property of the
            // checkpoint's actual on-disk shape (text_config-wrapped, as
            // Qwen3.5's hybrid stack ships), not of the model family name —
            // "qwen3" and "qwen3_5" both `.contains("qwen3")`, but only
            // text_config-wrapped checkpoints use the wrapped prefix. A dense
            // Qwen3 checkpoint (e.g. Qwen/Qwen3-0.6B) has no `text_config`
            // block and uses the flat `model.layers` prefix, same as Qwen2/
            // Llama/Mistral.
            let namespace_prefix = if qwen35_text_config(v, architecture).is_some() {
                "model.language_model.layers".to_string()
            } else {
                "model.layers".to_string()
            };
            return Ok(Self {
                architecture,
                model_type,
                architectures,
                namespace_prefix,
                hidden_size: h,
                num_attention_heads: nh,
                num_key_value_heads: n_kv,
                num_hidden_layers: nl,
                vocab_size: vs,
                intermediate_size: json_usize(cfg_source, "intermediate_size"),
                max_position_embeddings: json_usize(cfg_source, "max_position_embeddings"),
                rope_theta: qwen35_rope_theta(cfg_source)
                    .or_else(|| json_f64(cfg_source, "rope_theta")),
                rope_partial_rotary_factor: qwen35_partial_rotary_factor(cfg_source)
                    .or_else(|| json_f64(cfg_source, "partial_rotary_factor")),
                layer_types,
                linear_attention_heads: json_usize(cfg_source, "num_linear_heads"),
                full_attention_heads: json_usize(cfg_source, "num_full_heads"),
                head_dim: json_usize(cfg_source, "head_dim"),
                linear_num_key_heads: json_usize(cfg_source, "linear_num_key_heads"),
                linear_num_value_heads: json_usize(cfg_source, "linear_num_value_heads"),
                linear_key_head_dim: json_usize(cfg_source, "linear_key_head_dim"),
                linear_value_head_dim: json_usize(cfg_source, "linear_value_head_dim"),
                linear_conv_kernel_dim: json_usize(cfg_source, "linear_conv_kernel_dim"),
                tie_word_embeddings,
                dims,
            });
        }

        // GPT-2 style
        if let (Some(n_embd), Some(n_head), Some(n_layer), Some(vs)) = (
            json_usize(v, "n_embd"),
            json_usize(v, "n_head"),
            json_usize(v, "n_layer"),
            json_usize(v, "vocab_size"),
        ) {
            if n_embd == 0 || n_head == 0 || n_layer == 0 || vs == 0 {
                anyhow::bail!(
                    "config.json GPT-2 dimensions must all be non-zero (got n_embd={n_embd}, n_head={n_head}, n_layer={n_layer}, vocab_size={vs})"
                );
            }
            let dims = ConfigDims {
                n_embd,
                n_head,
                n_layer,
                vocab_size: vs,
            };
            return Ok(Self {
                architecture,
                model_type,
                architectures,
                namespace_prefix: "h".to_string(),
                hidden_size: n_embd,
                num_attention_heads: n_head,
                num_key_value_heads: n_head, // GPT-2 is full MHA
                num_hidden_layers: n_layer,
                vocab_size: vs,
                intermediate_size: None, // GPT-2 uses linear 4x expansion in MLP
                max_position_embeddings: json_usize(v, "n_positions"),
                rope_theta: None,
                rope_partial_rotary_factor: None,
                layer_types: vec!["full_attention".to_string(); n_layer],
                linear_attention_heads: None,
                full_attention_heads: Some(n_head),
                head_dim: None,
                linear_num_key_heads: None,
                linear_num_value_heads: None,
                linear_key_head_dim: None,
                linear_value_head_dim: None,
                linear_conv_kernel_dim: None,
                tie_word_embeddings,
                dims,
            });
        }

        anyhow::bail!(
            "config.json: need either (hidden_size, num_attention_heads, num_hidden_layers, vocab_size) \
             or (n_embd, n_head, n_layer, vocab_size)"
        )
    }
}

fn qwen35_text_config(v: &Value, architecture: HfArchitecture) -> Option<&Value> {
    if architecture == HfArchitecture::Qwen35 {
        return v.get("text_config");
    }
    let model_l = v
        .get("model_type")
        .and_then(|x| x.as_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    let arch_l = v
        .get("architectures")
        .and_then(|a| a.as_array())
        .and_then(|a| a.first())
        .and_then(|x| x.as_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    if model_l == "gpt2" || arch_l.contains("gpt2") {
        return None;
    }
    v.get("text_config")
        .filter(|tc| tc.is_object() && tc.get("hidden_size").is_some())
}

fn qwen35_rope_parameters(v: &Value) -> Option<&Value> {
    v.get("rope_parameters")
}

fn qwen35_rope_theta(v: &Value) -> Option<f64> {
    qwen35_rope_parameters(v)
        .and_then(|rp| rp.get("rope_theta"))
        .and_then(|x| x.as_f64())
}

fn qwen35_partial_rotary_factor(v: &Value) -> Option<f64> {
    qwen35_rope_parameters(v)
        .and_then(|rp| rp.get("partial_rotary_factor"))
        .and_then(|x| x.as_f64())
}

fn json_usize(v: &Value, key: &str) -> Option<usize> {
    v.get(key).and_then(|x| x.as_u64()).map(|u| u as usize)
}

fn json_f64(v: &Value, key: &str) -> Option<f64> {
    v.get(key).and_then(|x| x.as_f64())
}

fn json_bool(v: &Value, key: &str) -> Option<bool> {
    v.get(key).and_then(|x| x.as_bool())
}

fn json_string_vec(v: &Value, key: &str) -> Option<Vec<String>> {
    v.get(key).and_then(|a| a.as_array()).map(|arr| {
        arr.iter()
            .filter_map(|x| x.as_str().map(str::to_string))
            .collect()
    })
}

fn is_unsupported_moe_or_arch_model_type(mt: &str) -> bool {
    let m = mt.to_ascii_lowercase();
    if m.is_empty() {
        return false;
    }
    matches!(
        m.as_str(),
        "qwen3_5_moe"
            | "qwen3_5_moe_text"
            | "qwen3_moe"
            | "qwen2_moe"
            | "qwen3_next"
            | "qwen4_exp"
            | "qwen4_exp_text"
            | "glm4_moe"
            | "deepseek_v2"
            | "deepseek_v3"
            | "mixtral"
            | "gpt_oss"
            | "gemma3"
            | "gemma3_text"
            | "gemma4"
            | "gemma4_text"
            | "gemma4_unified"
            | "mamba"
            | "rwkv"
    ) || m.ends_with("_moe")
        || m.ends_with("_moe_text")
        || m.contains("moe")
        || m.starts_with("qwen4")
}

/// Fail closed at `config.json` parse for sparse MoE and unsupported architectures
/// (`qwen3_5_moe`, `qwen3_next`, `qwen4_exp*`, `gpt_oss`, `glm4_moe`, `gemma3/4`, etc.)
/// so they never fall through into dense QLoRA or GPT-2 weight loading.
pub fn validate_supported_hf_config(v: &Value) -> anyhow::Result<()> {
    let root_model_type = v.get("model_type").and_then(|x| x.as_str()).unwrap_or("");
    let tc = v.get("text_config").filter(|x| x.is_object());
    let tc_model_type = tc
        .and_then(|c| c.get("model_type"))
        .and_then(|x| x.as_str())
        .unwrap_or("");
    let architectures: Vec<&str> = v
        .get("architectures")
        .and_then(|a| a.as_array())
        .map(|arr| arr.iter().filter_map(|x| x.as_str()).collect())
        .unwrap_or_default();

    for (source, mt) in [("root", root_model_type), ("text_config", tc_model_type)] {
        if is_unsupported_moe_or_arch_model_type(mt) {
            anyhow::bail!(
                "unsupported model architecture: {source}.model_type={mt:?} \
                 (architectures={architectures:?}); sparse MoE and non-dense \
                 architectures cannot load in the dense QLoRA trainer"
            );
        }
    }

    for arch in &architectures {
        let a = arch.to_ascii_lowercase();
        if a.contains("moe")
            || a.contains("qwen3next")
            || a.contains("qwen4")
            || a.contains("gptoss")
            || a.contains("gemma3")
            || a.contains("gemma4")
            || a.contains("mamba")
            || a.contains("rwkv")
        {
            anyhow::bail!(
                "unsupported model architecture: architectures={architectures:?} \
                 (model_type={root_model_type:?}); sparse MoE and unsupported \
                 architectures are rejected before weight loading"
            );
        }
    }

    let cfg_source = tc.unwrap_or(v);
    let moe_experts = json_usize(cfg_source, "num_experts")
        .or_else(|| json_usize(v, "num_experts"))
        .or_else(|| json_usize(cfg_source, "num_local_experts"))
        .or_else(|| json_usize(v, "num_local_experts"))
        .or_else(|| json_usize(cfg_source, "n_routed_experts"))
        .or_else(|| json_usize(v, "n_routed_experts"))
        .unwrap_or(0);
    let moe_inter = json_usize(cfg_source, "moe_intermediate_size")
        .or_else(|| json_usize(v, "moe_intermediate_size"))
        .unwrap_or(0);
    if moe_experts > 1 || moe_inter > 0 {
        anyhow::bail!(
            "unsupported sparse MoE config (num_experts={moe_experts}, \
             moe_intermediate_size={moe_inter}, model_type={root_model_type:?}, \
             text_config.model_type={tc_model_type:?}); dense QLoRA trainer rejects MoE checkpoints early"
        );
    }

    Ok(())
}

fn classify_hf_architecture(v: &Value) -> HfArchitecture {
    let arch = v
        .get("architectures")
        .and_then(|a| a.as_array())
        .and_then(|a| a.first())
        .and_then(|x| x.as_str())
        .unwrap_or("");
    let model_type = v
        .get("model_type")
        .and_then(|x| x.as_str())
        .or_else(|| {
            v.get("text_config")
                .and_then(|tc| tc.get("model_type"))
                .and_then(|x| x.as_str())
        })
        .unwrap_or("");
    let arch_l = arch.to_lowercase();
    let model_l = model_type.to_lowercase();
    if is_unsupported_moe_or_arch_model_type(&model_l)
        || arch_l.contains("moe")
        || arch_l.contains("qwen3next")
        || arch_l.contains("qwen4")
    {
        return HfArchitecture::Gpt2;
    }
    if model_l == "qwen3_5"
        || model_l == "qwen3_5_text"
        || model_l == "qwen35"
        || model_l == "qwen3_8"
        || model_l == "qwen3_8_text"
        || model_l == "qwen3"
        || (model_l.contains("qwen3") && !model_l.contains("moe") && !model_l.contains("next"))
    {
        return HfArchitecture::Qwen35;
    }
    if arch_l.contains("qwen3") && !arch_l.contains("moe") && !arch_l.contains("next") {
        return HfArchitecture::Qwen35;
    }
    if (arch_l.contains("qwen") && !arch_l.contains("moe"))
        || (model_l.contains("qwen") && !model_l.contains("moe"))
        || model_l == "qwen2"
    {
        return HfArchitecture::Qwen35;
    }
    if arch_l.contains("llama") || model_l.contains("llama") || model_l == "llama" {
        return HfArchitecture::Qwen35;
    }
    if arch_l.contains("mistral") || model_l.contains("mistral") {
        return HfArchitecture::Qwen35;
    }
    if arch_l.contains("granite") || model_l.contains("granite") {
        return HfArchitecture::Qwen35;
    }
    HfArchitecture::Gpt2
}

impl From<&HfTransformerLayout> for ConfigDims {
    fn from(h: &HfTransformerLayout) -> Self {
        h.dims.clone()
    }
}

/// Layout + coarse [`HfArchitecture`] bucket (GPT-2 vs stacked causal LM field layout).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParsedTransformerLayout {
    pub architecture: HfArchitecture,
    pub dims: ConfigDims,
    /// First entry in `architectures[]`, or `model_type` when empty.
    pub primary_architecture: String,
}

/// Parse `config.json` and classify architecture for legacy CLI / tests.
pub fn parse_transformer_layout(path: &Path) -> anyhow::Result<ParsedTransformerLayout> {
    let layout = HfTransformerLayout::from_config_path(path)?;
    let architecture = layout.architecture;
    let primary_architecture = layout
        .architectures
        .first()
        .cloned()
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| layout.model_type.clone());
    let dims = layout.dims.clone();
    Ok(ParsedTransformerLayout {
        architecture,
        dims,
        primary_architecture,
    })
}

#[derive(Debug, Deserialize)]
struct Gpt2Cfg {
    n_embd: usize,
    n_head: usize,
    n_layer: usize,
    vocab_size: usize,
}

#[derive(Debug, Deserialize)]
struct StackedCausalCfg {
    hidden_size: usize,
    num_attention_heads: usize,
    num_hidden_layers: usize,
    vocab_size: usize,
}

pub fn detect_hf_architecture(config_path: &Path) -> anyhow::Result<HfArchitecture> {
    let raw = read_utf8_path_capped(config_path)
        .with_context(|| format!("read {}", config_path.display()))?;
    let v: Value = serde_json::from_str(&raw)?;
    validate_supported_hf_config(&v)?;
    Ok(classify_hf_architecture(&v))
}

fn gpt2_config_from_path(config_path: &Path) -> anyhow::Result<Gpt2Cfg> {
    let raw = read_utf8_path_capped(config_path)?;
    let v: Value = serde_json::from_str(&raw)?;
    validate_supported_hf_config(&v)?;
    let parsed: Gpt2Cfg = serde_json::from_value(v)?;
    if parsed.n_embd == 0 || parsed.n_head == 0 || parsed.n_layer == 0 || parsed.vocab_size == 0 {
        anyhow::bail!("GPT-2 config dimensions must all be non-zero");
    }
    Ok(parsed)
}

fn stacked_causal_config_from_path(config_path: &Path) -> anyhow::Result<StackedCausalCfg> {
    let raw = read_utf8_path_capped(config_path)?;
    let v: Value = serde_json::from_str(&raw)?;
    validate_supported_hf_config(&v)?;
    let parsed: StackedCausalCfg = if let Ok(root_cfg) = serde_json::from_value(v.clone()) {
        root_cfg
    } else if let Some(text) = v.get("text_config") {
        serde_json::from_value(text.clone())?
    } else {
        anyhow::bail!(
            "stacked-causal config requires hidden_size/num_attention_heads/num_hidden_layers/vocab_size"
        )
    };
    if parsed.hidden_size == 0
        || parsed.num_attention_heads == 0
        || parsed.num_hidden_layers == 0
        || parsed.vocab_size == 0
    {
        anyhow::bail!("stacked-causal config dimensions must all be non-zero");
    }
    Ok(parsed)
}

/// Load [`ConfigDims`] from a Hugging Face `config.json` for `arch`.
///
/// Prefer [`HfTransformerLayout::from_config_path`] for new code; this keeps older call sites stable.
pub fn config_dims_for_architecture(
    config_path: &Path,
    arch: HfArchitecture,
) -> anyhow::Result<ConfigDims> {
    match arch {
        HfArchitecture::Gpt2 => Ok(gpt2_config_from_path(config_path)?.into()),
        HfArchitecture::Qwen35 => Ok(stacked_causal_config_from_path(config_path)?.into()),
    }
}

impl From<Gpt2Cfg> for ConfigDims {
    fn from(c: Gpt2Cfg) -> Self {
        Self {
            n_embd: c.n_embd,
            n_head: c.n_head,
            n_layer: c.n_layer,
            vocab_size: c.vocab_size,
        }
    }
}

impl From<StackedCausalCfg> for ConfigDims {
    fn from(c: StackedCausalCfg) -> Self {
        Self {
            n_embd: c.hidden_size,
            n_head: c.num_attention_heads,
            n_layer: c.num_hidden_layers,
            vocab_size: c.vocab_size,
        }
    }
}

/// MLX LoRA hyperparameters embedded inside `adapter_config.json` (`OMLX-02`).
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct MlxLoraParameters {
    pub rank: usize,
    pub scale: f64,
    pub dropout: f64,
    #[serde(skip_serializing_if = "Vec::is_empty", default)]
    pub keys: Vec<String>,
}

/// Top-level `adapter_config.json` payload emitted for `mlx-lm` / `oMLX` LoRA serving (`OMLX-02`).
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct MlxLoraAdapterConfig {
    pub fine_tune_type: String,
    pub num_layers: usize,
    pub lora_parameters: MlxLoraParameters,
}

impl MlxLoraAdapterConfig {
    /// Construct a standard LoRA `adapter_config.json` payload.
    #[must_use]
    pub fn lora(num_layers: usize, rank: usize, scale: f64, dropout: f64) -> Self {
        Self {
            fine_tune_type: "lora".to_string(),
            num_layers,
            lora_parameters: MlxLoraParameters {
                rank,
                scale,
                dropout,
                keys: Vec::new(),
            },
        }
    }
}

/// Map a Candle/Hugging Face base weight key (e.g.
/// `"model.layers.0.self_attn.q_proj.weight"` or
/// `"model.language_model.layers.0.self_attn.q_proj.weight"`) into its paired
/// MLX `adapters.safetensors` keys `(lora_a, lora_b)`.
///
/// Vision tower and multi-token prediction weights are excluded cleanly.
#[must_use]
pub fn candle_weight_key_to_mlx_lora_pair(weight_key: &str) -> Option<(String, String)> {
    let trimmed = weight_key.trim();
    if trimmed.is_empty() || is_vision_or_mtp_key(trimmed) {
        return None;
    }
    let module_prefix = trimmed
        .strip_suffix(".lora_a.weight")
        .or_else(|| trimmed.strip_suffix(".lora_b.weight"))
        .or_else(|| trimmed.strip_suffix(".weight"))
        .unwrap_or(trimmed);
    if module_prefix.is_empty() || is_vision_or_mtp_key(module_prefix) {
        return None;
    }
    Some((
        format!("{module_prefix}.lora_a"),
        format!("{module_prefix}.lora_b"),
    ))
}

#[cfg(test)]
mod tests {
    use super::{HfArchitecture, HfTransformerLayout, is_vision_or_mtp_key};

    #[test]
    fn vision_and_mtp_keys_are_excluded_from_required_key_set() {
        // Real key shapes from the Qwen3.8-27B checkpoint (verified this session).
        assert!(is_vision_or_mtp_key(
            "model.visual.blocks.0.attn.qkv.weight"
        ));
        assert!(is_vision_or_mtp_key("mtp.fc.weight"));
        assert!(!is_vision_or_mtp_key(
            "model.language_model.layers.0.self_attn.q_proj.weight"
        ));
    }

    #[test]
    fn vlm_checkpoint_with_text_config_loads_the_text_tower_only() {
        // Real shape (fetched from Qwen/Qwen3.8-27B's config.json this session):
        // model_type "qwen3_5", architectures ["Qwen3_5ForConditionalGeneration"],
        // a text_config block with the same hybrid-attention shape Qwen3.5 already
        // parses, PLUS a vision_config block and image/video token ids. The old
        // blanket bail on `ForConditionalGeneration` / vision_config rejected this
        // outright — but qwen35_text_config already extracts only the text_config
        // block, ignoring vision_config entirely, so there is no reason a VLM
        // checkpoint that HAS a text_config can't be loaded text-only.
        let raw = r#"{
            "model_type":"qwen3_5",
            "architectures":["Qwen3_5ForConditionalGeneration"],
            "text_config":{
                "hidden_size":5120,
                "num_attention_heads":24,
                "num_key_value_heads":4,
                "num_hidden_layers":8,
                "vocab_size":248320,
                "intermediate_size":17408,
                "max_position_embeddings":262144,
                "linear_num_key_heads":16,
                "linear_num_value_heads":48,
                "layer_types":["linear_attention","linear_attention","linear_attention","full_attention",
                               "linear_attention","linear_attention","linear_attention","full_attention"]
            },
            "vision_config":{
                "depth":27,
                "hidden_size":1152
            },
            "image_token_id":248056,
            "video_token_id":248057
        }"#;
        let layout =
            HfTransformerLayout::from_config_json_str(raw).expect("VLM-with-text-config must load");
        assert_eq!(layout.architecture, HfArchitecture::Qwen35);
        assert_eq!(
            layout.hidden_size, 5120,
            "must read dims from text_config, not top-level (which has none)"
        );
        assert_eq!(layout.num_hidden_layers, 8);
        assert_eq!(layout.vocab_size, 248320);
        assert_eq!(layout.namespace_prefix, "model.language_model.layers");
    }

    #[test]
    fn qwen38_27b_config_yields_expected_layout_dims() {
        // Regression guard, not a bug-fix test: the underlying parse already
        // works (see `vlm_checkpoint_with_text_config_loads_the_text_tower_only`
        // above). This pins the REAL, full-scale Qwen/Qwen3.8-27B config.json
        // values (verified this session) so a future change to
        // `qwen35_text_config` or the layer_types parser that silently breaks
        // this specific checkpoint gets caught.
        //
        // full_attention_interval:4 -> every 4th layer (0-indexed 3, 7, 11...)
        // is full_attention, the rest linear_attention: 16 full / 48 linear
        // across the real 64-layer stack.
        let layer_types_json = (0..64)
            .map(|i| {
                if i % 4 == 3 {
                    "\"full_attention\""
                } else {
                    "\"linear_attention\""
                }
            })
            .collect::<Vec<_>>()
            .join(",");
        let raw = format!(
            r#"{{
                "model_type":"qwen3_5",
                "architectures":["Qwen3_5ForConditionalGeneration"],
                "text_config":{{
                    "hidden_size":5120,
                    "num_attention_heads":24,
                    "num_key_value_heads":4,
                    "num_hidden_layers":64,
                    "vocab_size":248320,
                    "intermediate_size":17408,
                    "max_position_embeddings":262144,
                    "head_dim":256,
                    "layer_types":[{layer_types_json}]
                }},
                "vision_config":{{
                    "depth":27,
                    "hidden_size":1152
                }},
                "image_token_id":248056,
                "video_token_id":248057
            }}"#
        );
        let layout = HfTransformerLayout::from_config_json_str(&raw)
            .expect("real Qwen3.8-27B config must load");
        assert_eq!(layout.architecture, HfArchitecture::Qwen35);
        assert_eq!(layout.hidden_size, 5120);
        assert_eq!(layout.num_hidden_layers, 64);
        assert_eq!(layout.num_attention_heads, 24);
        assert_eq!(
            layout.num_key_value_heads, 4,
            "real model uses GQA, not MHA"
        );
        assert_eq!(layout.vocab_size, 248320);
        assert_eq!(layout.intermediate_size, Some(17408));
        assert_eq!(layout.max_position_embeddings, Some(262144));
        assert_eq!(
            layout.head_dim,
            Some(256),
            "explicit head_dim field, not hidden_size/num_attention_heads division"
        );
        assert_eq!(layout.namespace_prefix, "model.language_model.layers");
        assert_eq!(layout.layer_types.len(), 64);
        let full_count = layout
            .layer_types
            .iter()
            .filter(|t| t.as_str() == "full_attention")
            .count();
        let linear_count = layout
            .layer_types
            .iter()
            .filter(|t| t.as_str() == "linear_attention")
            .count();
        assert_eq!(full_count, 16);
        assert_eq!(linear_count, 48);
        assert_eq!(
            layout.layer_types[3], "full_attention",
            "4th layer (0-indexed 3) must be full_attention per full_attention_interval:4"
        );
        assert_eq!(
            &layout.layer_types[0..3],
            &["linear_attention", "linear_attention", "linear_attention"]
        );
    }

    #[test]
    fn vlm_checkpoint_without_text_config_still_rejected() {
        // A vision-language checkpoint with genuinely no separable text
        // path (no text_config at all) must still be refused — the fix is
        // "load the text tower when one exists", not "accept any VLM".
        let raw = r#"{
            "model_type":"qwen3_5",
            "architectures":["Qwen3_5ForConditionalGeneration"],
            "vision_config":{"depth":27,"hidden_size":1152},
            "image_token_id":248056
        }"#;
        let err = HfTransformerLayout::from_config_json_str(raw)
            .expect_err("a VLM with no text_config must still be rejected");
        assert!(
            err.to_string().contains("vision"),
            "error must explain why, got: {err}"
        );
    }

    #[test]
    fn dense_qwen3_without_text_config_uses_flat_namespace_prefix() {
        // A real dense Qwen3 checkpoint (e.g. Qwen/Qwen3-0.6B) has model_type
        // "qwen3" (which `.contains("qwen3")`) but is NOT wrapped in a
        // `text_config` block the way Qwen3.5's hybrid stack is — its weight
        // tensors are named `model.layers.N....`, not
        // `model.language_model.layers.N....`. Deciding the namespace prefix
        // from a substring match on the model name (rather than from whether
        // `text_config` is actually present) misnames every weight key and
        // makes the checkpoint fail to load with "missing weight".
        let raw = r#"{
            "model_type":"qwen3",
            "architectures":["Qwen3ForCausalLM"],
            "hidden_size":1024,
            "num_attention_heads":16,
            "num_key_value_heads":8,
            "num_hidden_layers":28,
            "vocab_size":151936,
            "intermediate_size":3072
        }"#;
        let layout = HfTransformerLayout::from_config_json_str(raw).expect("dense qwen3 parse");
        assert_eq!(
            layout.namespace_prefix, "model.layers",
            "a checkpoint with no text_config block must use the flat weight-key prefix"
        );
    }

    #[test]
    fn parses_qwen35_nested_text_config_layout() {
        let raw = r#"{
            "model_type":"qwen3_5",
            "architectures":["Qwen3_5ForCausalLM"],
            "text_config":{
                "hidden_size":1024,
                "num_attention_heads":16,
                "num_key_value_heads":8,
                "num_hidden_layers":4,
                "vocab_size":151936,
                "intermediate_size":2816,
                "max_position_embeddings":262144,
                "layer_types":["linear_attention","full_attention","linear_attention","full_attention"]
            }
        }"#;
        let layout = HfTransformerLayout::from_config_json_str(raw).expect("qwen3_5 parse");
        assert_eq!(layout.architecture, HfArchitecture::Qwen35);
        assert_eq!(layout.namespace_prefix, "model.language_model.layers");
        assert_eq!(layout.num_hidden_layers, 4);
        assert_eq!(layout.layer_types.len(), 4);
        assert_eq!(layout.layer_types[0], "linear_attention");
    }

    #[test]
    fn parses_tie_word_embeddings_false_at_root() {
        // Qwen3.8-27B ships an untied lm_head.weight: tie_word_embeddings=false
        // at root level, alongside a nested text_config block.
        let raw = r#"{
            "model_type":"qwen3_5",
            "architectures":["Qwen3_5ForCausalLM"],
            "tie_word_embeddings":false,
            "text_config":{
                "hidden_size":1024,
                "num_attention_heads":16,
                "num_hidden_layers":4,
                "vocab_size":151936
            }
        }"#;
        let layout = HfTransformerLayout::from_config_json_str(raw).expect("qwen3_5 parse");
        assert!(
            !layout.tie_word_embeddings,
            "untied checkpoint must not report tie_word_embeddings=true"
        );
    }

    #[test]
    fn parses_tie_word_embeddings_false_nested_under_text_config() {
        // This model's config shape nests text fields under text_config; the
        // key must also be honored from there, not just the root.
        let raw = r#"{
            "model_type":"qwen3_5",
            "architectures":["Qwen3_5ForCausalLM"],
            "text_config":{
                "hidden_size":1024,
                "num_attention_heads":16,
                "num_hidden_layers":4,
                "vocab_size":151936,
                "tie_word_embeddings":false
            }
        }"#;
        let layout = HfTransformerLayout::from_config_json_str(raw).expect("qwen3_5 parse");
        assert!(
            !layout.tie_word_embeddings,
            "nested tie_word_embeddings=false under text_config must be honored"
        );
    }

    #[test]
    fn nested_tie_word_embeddings_wins_over_a_conflicting_root() {
        // When a VLM-shaped config declares the key in BOTH places and they
        // disagree, the text tower's own `text_config` value is authoritative —
        // the root can describe the wrapper multimodal model, not the text tower
        // this layout represents. Reading the root here would make an untied text
        // tower look tied, and the QLoRA trainer would then derive the LM head
        // from the embedding matrix instead of loading the real `lm_head.weight`.
        let raw = r#"{
            "model_type":"qwen3_5",
            "architectures":["Qwen3_5ForConditionalGeneration"],
            "tie_word_embeddings":true,
            "text_config":{
                "hidden_size":1024,
                "num_attention_heads":16,
                "num_hidden_layers":4,
                "vocab_size":151936,
                "tie_word_embeddings":false
            }
        }"#;
        let layout = HfTransformerLayout::from_config_json_str(raw).expect("qwen3_5 parse");
        assert!(
            !layout.tie_word_embeddings,
            "text_config.tie_word_embeddings must win over a conflicting root value"
        );
    }

    #[test]
    fn tie_word_embeddings_true_is_parsed() {
        let raw = r#"{
            "model_type":"qwen3",
            "architectures":["Qwen3ForCausalLM"],
            "tie_word_embeddings":true,
            "hidden_size":1024,
            "num_attention_heads":16,
            "num_hidden_layers":28,
            "vocab_size":151936
        }"#;
        let layout = HfTransformerLayout::from_config_json_str(raw).expect("dense qwen3 parse");
        assert!(layout.tie_word_embeddings);
    }

    #[test]
    fn tie_word_embeddings_defaults_to_true_when_absent() {
        // Small Qwen3 dense checkpoints below tying scale rely on the
        // derive-from-wte fallback continuing to work when the key is missing.
        let raw = r#"{
            "model_type":"qwen3",
            "architectures":["Qwen3ForCausalLM"],
            "hidden_size":1024,
            "num_attention_heads":16,
            "num_hidden_layers":28,
            "vocab_size":151936
        }"#;
        let layout = HfTransformerLayout::from_config_json_str(raw).expect("dense qwen3 parse");
        assert!(
            layout.tie_word_embeddings,
            "missing tie_word_embeddings must default to true (tied) for legacy checkpoints"
        );
    }

    #[test]
    fn qwen35_defaults_layer_types_to_full_attention() {
        let raw = r#"{
            "model_type":"qwen3_5",
            "text_config":{
                "hidden_size":512,
                "num_attention_heads":8,
                "num_hidden_layers":2,
                "vocab_size":32000
            }
        }"#;
        let layout = HfTransformerLayout::from_config_json_str(raw).expect("qwen3_5 parse");
        assert_eq!(layout.layer_types, vec!["full_attention", "full_attention"]);
    }

    #[test]
    fn parses_qwen35_conditional_generation_with_text_config() {
        let raw = r#"{
            "model_type":"qwen3_5",
            "architectures":["Qwen3_5ForConditionalGeneration"],
            "image_token_id": 248056,
            "vision_config": {
                "hidden_size": 1152
            },
            "text_config":{
                "hidden_size":5120,
                "num_attention_heads":24,
                "num_key_value_heads":4,
                "num_hidden_layers":4,
                "vocab_size":248320,
                "intermediate_size":17408,
                "max_position_embeddings":262144,
                "layer_types":["linear_attention","linear_attention","linear_attention","full_attention"]
            }
        }"#;
        let layout = HfTransformerLayout::from_config_json_str(raw)
            .expect("qwen3_5 conditional with text_config");
        assert_eq!(layout.architecture, HfArchitecture::Qwen35);
        assert_eq!(layout.namespace_prefix, "model.language_model.layers");
        assert_eq!(layout.num_hidden_layers, 4);
        assert_eq!(layout.hidden_size, 5120);
    }

    #[test]
    fn parses_qwen3_8b_causal_lm_without_text_config() {
        let raw = r#"{
            "architectures": ["Qwen3ForCausalLM"],
            "model_type": "qwen3",
            "hidden_size": 4096,
            "num_attention_heads": 32,
            "num_key_value_heads": 8,
            "num_hidden_layers": 36,
            "vocab_size": 151936,
            "intermediate_size": 12288,
            "max_position_embeddings": 40960
        }"#;
        let layout = HfTransformerLayout::from_config_json_str(raw).expect("qwen3 8b parse");
        assert_eq!(layout.architecture, HfArchitecture::Qwen35);
        assert_eq!(layout.namespace_prefix, "model.layers");
        assert_eq!(layout.num_hidden_layers, 36);
        assert_eq!(layout.layer_types[0], "full_attention");
    }

    #[test]
    fn mlx_lora_key_mapper_preserves_layers_and_skips_vision_mtp() {
        assert_eq!(
            super::candle_weight_key_to_mlx_lora_pair("model.layers.0.self_attn.q_proj.weight"),
            Some((
                "model.layers.0.self_attn.q_proj.lora_a".to_string(),
                "model.layers.0.self_attn.q_proj.lora_b".to_string(),
            ))
        );
        assert_eq!(
            super::candle_weight_key_to_mlx_lora_pair(
                "model.language_model.layers.12.mlp.down_proj.weight"
            ),
            Some((
                "model.language_model.layers.12.mlp.down_proj.lora_a".to_string(),
                "model.language_model.layers.12.mlp.down_proj.lora_b".to_string(),
            ))
        );
        assert_eq!(
            super::candle_weight_key_to_mlx_lora_pair("model.visual.blocks.0.attn.qkv.weight"),
            None
        );
        assert_eq!(
            super::candle_weight_key_to_mlx_lora_pair("mtp.layers.0.proj.weight"),
            None
        );

        let cfg = super::MlxLoraAdapterConfig::lora(36, 16, 2.0, 0.0);
        assert_eq!(cfg.fine_tune_type, "lora");
        assert_eq!(cfg.num_layers, 36);
        assert_eq!(cfg.lora_parameters.rank, 16);
        assert!((cfg.lora_parameters.scale - 2.0).abs() < 1e-12);
    }
}

#[cfg(test)]
mod semcov_wave5_tests {
    use super::*;

    // --- qwen35_text_config ---

    #[test]
    fn qwen35_text_config_returns_none_for_gpt2_architecture() {
        let raw = serde_json::json!({
            "model_type": "gpt2",
            "architectures": ["GPT2LMHeadModel"],
            "text_config": {
                "hidden_size": 9999
            }
        });
        let arch = classify_hf_architecture(&raw);
        assert_eq!(arch, HfArchitecture::Gpt2);
        let result = qwen35_text_config(&raw, HfArchitecture::Gpt2);
        assert!(result.is_none(), "expected None for Gpt2 architecture");
    }

    #[test]
    fn qwen35_text_config_returns_inner_for_qwen35_architecture() {
        let raw = serde_json::json!({
            "model_type": "qwen3_5",
            "text_config": { "hidden_size": 1024 }
        });
        let result = qwen35_text_config(&raw, HfArchitecture::Qwen35);
        assert!(result.is_some(), "expected Some for Qwen35 architecture");
        let inner = result.unwrap();
        assert_eq!(
            inner.get("hidden_size").and_then(|v| v.as_u64()),
            Some(1024)
        );
    }

    // --- qwen35_rope_theta ---

    #[test]
    fn qwen35_rope_theta_returns_value_from_rope_parameters() {
        let v = serde_json::json!({
            "rope_parameters": { "rope_theta": 10000.0, "partial_rotary_factor": 0.5 }
        });
        let result = qwen35_rope_theta(&v);
        assert_eq!(result, Some(10000.0));
    }

    #[test]
    fn qwen35_rope_theta_returns_none_when_rope_parameters_absent() {
        let v = serde_json::json!({ "rope_theta": 5000.0 });
        let result = qwen35_rope_theta(&v);
        assert!(result.is_none());
    }

    #[test]
    fn qwen35_rope_theta_returns_none_when_rope_theta_key_absent_in_rope_parameters() {
        let v = serde_json::json!({ "rope_parameters": { "partial_rotary_factor": 0.25 } });
        let result = qwen35_rope_theta(&v);
        assert!(result.is_none());
    }

    // --- qwen35_partial_rotary_factor ---

    #[test]
    fn qwen35_partial_rotary_factor_returns_value_from_rope_parameters() {
        let v = serde_json::json!({
            "rope_parameters": { "partial_rotary_factor": 0.25, "rope_theta": 10000.0 }
        });
        let result = qwen35_partial_rotary_factor(&v);
        assert_eq!(result, Some(0.25));
    }

    #[test]
    fn qwen35_partial_rotary_factor_returns_none_when_key_absent() {
        let v = serde_json::json!({ "rope_parameters": { "rope_theta": 10000.0 } });
        let result = qwen35_partial_rotary_factor(&v);
        assert!(result.is_none());
    }

    #[test]
    fn qwen35_partial_rotary_factor_returns_none_when_rope_parameters_absent() {
        let v = serde_json::json!({ "partial_rotary_factor": 0.5 });
        let result = qwen35_partial_rotary_factor(&v);
        assert!(result.is_none());
    }

    // --- classify_hf_architecture ---

    #[test]
    fn classify_gpt2_returns_gpt2() {
        let v = serde_json::json!({ "model_type": "gpt2", "architectures": ["GPT2LMHeadModel"] });
        assert_eq!(classify_hf_architecture(&v), HfArchitecture::Gpt2);
    }

    #[test]
    fn classify_llama_returns_qwen35() {
        let v = serde_json::json!({ "model_type": "llama", "architectures": ["LlamaForCausalLM"] });
        assert_eq!(classify_hf_architecture(&v), HfArchitecture::Qwen35);
    }

    #[test]
    fn classify_mistral_returns_qwen35() {
        let v =
            serde_json::json!({ "model_type": "mistral", "architectures": ["MistralForCausalLM"] });
        assert_eq!(classify_hf_architecture(&v), HfArchitecture::Qwen35);
    }

    #[test]
    fn classify_qwen2_via_arch_string_returns_qwen35() {
        let v = serde_json::json!({ "architectures": ["Qwen2ForCausalLM"] });
        assert_eq!(classify_hf_architecture(&v), HfArchitecture::Qwen35);
    }

    #[test]
    fn classify_empty_json_returns_gpt2_fallback() {
        let v = serde_json::json!({});
        assert_eq!(classify_hf_architecture(&v), HfArchitecture::Gpt2);
    }

    #[test]
    fn from_config_json_str_parses_gpt2_flat_config() {
        let raw = r#"{"model_type":"gpt2","architectures":["GPT2LMHeadModel"],"n_embd":768,"n_head":12,"n_layer":12,"vocab_size":50257,"n_positions":1024}"#;
        let layout = HfTransformerLayout::from_config_json_str(raw).expect("gpt2 parse");
        assert_eq!(layout.architecture, HfArchitecture::Gpt2);
        assert_eq!(layout.hidden_size, 768);
        assert_eq!(layout.num_attention_heads, 12);
        assert_eq!(layout.num_hidden_layers, 12);
        assert_eq!(layout.vocab_size, 50257);
        assert_eq!(layout.max_position_embeddings, Some(1024));
        assert_eq!(layout.namespace_prefix, "h");
        assert_eq!(layout.num_key_value_heads, 12);
        assert_eq!(layout.layer_types, vec!["full_attention"; 12]);
    }

    #[test]
    fn parses_hermes3_llama3_1_70b_rms_norm_eps_and_rope_scaling() {
        let raw = r#"{
            "model_type": "llama",
            "architectures": ["LlamaForCausalLM"],
            "hidden_size": 8192,
            "num_attention_heads": 64,
            "num_key_value_heads": 8,
            "num_hidden_layers": 80,
            "vocab_size": 128256,
            "rms_norm_eps": 1e-5,
            "rope_theta": 500000.0,
            "rope_scaling": {
                "rope_type": "llama3",
                "factor": 8.0,
                "low_freq_factor": 1.0,
                "high_freq_factor": 4.0,
                "original_max_position_embeddings": 8192
            }
        }"#;
        assert_eq!(HfTransformerLayout::parse_rms_norm_eps_str(raw), Some(1e-5));
        assert_eq!(
            HfTransformerLayout::parse_llama3_rope_scaling_str(raw),
            Some(super::Llama3RopeScaling {
                factor: 8.0,
                low_freq_factor: 1.0,
                high_freq_factor: 4.0,
                original_max_position_embeddings: 8192,
            })
        );
    }

    #[test]
    fn qwen3_null_rope_scaling_and_rms_norm_eps() {
        let raw = r#"{
            "model_type": "qwen3",
            "architectures": ["Qwen3ForCausalLM"],
            "hidden_size": 4096,
            "num_attention_heads": 32,
            "num_hidden_layers": 36,
            "vocab_size": 151936,
            "rms_norm_eps": 1e-6,
            "rope_scaling": null
        }"#;
        assert_eq!(HfTransformerLayout::parse_rms_norm_eps_str(raw), Some(1e-6));
        assert_eq!(
            HfTransformerLayout::parse_llama3_rope_scaling_str(raw),
            None
        );
    }

    #[test]
    fn uses_zero_centered_rmsnorm_distinguishes_qwen35_from_qwen3_and_granite() {
        let q35 = HfTransformerLayout::from_config_json_str(
            r#"{"model_type":"qwen3_5","text_config":{"model_type":"qwen3_5_text","hidden_size":2048,"num_attention_heads":8,"num_hidden_layers":4,"vocab_size":248320,"rope_parameters":{"rope_theta":10000000.0,"partial_rotary_factor":0.25}}}"#,
        )
        .unwrap();
        assert!(q35.uses_zero_centered_rmsnorm());
        assert_eq!(q35.effective_rope_dim(256), 64);

        let q3 = HfTransformerLayout::from_config_json_str(
            r#"{"model_type":"qwen3","architectures":["Qwen3ForCausalLM"],"hidden_size":4096,"num_attention_heads":32,"num_hidden_layers":36,"vocab_size":151936}"#,
        )
        .unwrap();
        assert!(!q3.uses_zero_centered_rmsnorm());
        assert_eq!(q3.effective_rope_dim(128), 128);

        let granite = HfTransformerLayout::from_config_json_str(
            r#"{"model_type":"granite","architectures":["GraniteForCausalLM"],"hidden_size":4096,"num_attention_heads":32,"num_hidden_layers":32,"vocab_size":49152}"#,
        )
        .unwrap();
        assert_eq!(granite.architecture, HfArchitecture::Qwen35);
        assert!(!granite.uses_zero_centered_rmsnorm());
    }

    #[test]
    fn is_vision_or_mtp_key_covers_all_vlm_and_mtp_prefixes() {
        assert!(is_vision_or_mtp_key("model.visual.blocks.0.attn.weight"));
        assert!(is_vision_or_mtp_key("visual.patch_embed.proj.weight"));
        assert!(is_vision_or_mtp_key("mtp.layers.0.fc.weight"));
        assert!(is_vision_or_mtp_key("model.mtp.fc.weight"));
        assert!(!is_vision_or_mtp_key(
            "model.language_model.layers.0.linear_attn.in_proj_a.weight"
        ));
    }

    #[test]
    fn qwen3_5_moe_and_qwen3_6_35b_a3b_rejected_early_with_clear_error() {
        let raw = r#"{
            "model_type":"qwen3_5_moe",
            "architectures":["Qwen3_5MoeForConditionalGeneration"],
            "text_config":{
                "model_type":"qwen3_5_moe_text",
                "hidden_size":2048,
                "num_attention_heads":16,
                "num_hidden_layers":40,
                "vocab_size":248320,
                "num_experts":256,
                "moe_intermediate_size":512
            }
        }"#;
        let err = HfTransformerLayout::from_config_json_str(raw)
            .expect_err("qwen3_5_moe must be rejected early");
        assert!(
            err.to_string().contains("qwen3_5_moe"),
            "diagnostic should name model_type, got: {err}"
        );

        let cfg = std::env::temp_dir().join(format!(
            "vox_hf_layout_moe_reject_{}.json",
            std::process::id()
        ));
        std::fs::write(&cfg, raw).unwrap();
        let detect_err = detect_hf_architecture(&cfg)
            .expect_err("detect_hf_architecture must also fail closed on qwen3_5_moe");
        let _ = std::fs::remove_file(&cfg);
        assert!(
            detect_err.to_string().contains("qwen3_5_moe"),
            "detect_hf_architecture error should name model_type, got: {detect_err}"
        );
    }

    #[test]
    fn qwen3_next_80b_and_coder_next_rejected_early() {
        let raw = r#"{
            "model_type":"qwen3_next",
            "architectures":["Qwen3NextForCausalLM"],
            "hidden_size":2048,
            "num_attention_heads":16,
            "num_hidden_layers":48,
            "vocab_size":151936,
            "num_experts":512,
            "moe_intermediate_size":512
        }"#;
        let err = HfTransformerLayout::from_config_json_str(raw)
            .expect_err("qwen3_next must be rejected early");
        assert!(
            err.to_string().contains("qwen3_next"),
            "diagnostic should name qwen3_next, got: {err}"
        );

        let v: serde_json::Value = serde_json::from_str(raw).unwrap();
        assert_ne!(
            classify_hf_architecture(&v),
            HfArchitecture::Qwen35,
            "qwen3_next must never classify as dense Qwen35"
        );
    }

    #[test]
    fn unsupported_gpt_oss_glm4_moe_qwen4_exp_and_gemma_rejected_early() {
        for (model_type, arch) in [
            ("gpt_oss", "GptOssForCausalLM"),
            ("glm4_moe", "Glm4MoeForCausalLM"),
            ("qwen4_exp_text", "Qwen4ExpForCausalLM"),
            ("gemma3", "Gemma3ForConditionalGeneration"),
            ("gemma4_text", "Gemma4ForCausalLM"),
        ] {
            let raw = format!(
                r#"{{
                    "model_type":"{model_type}",
                    "architectures":["{arch}"],
                    "hidden_size":2048,
                    "num_attention_heads":16,
                    "num_hidden_layers":24,
                    "vocab_size":151936
                }}"#
            );
            let err = HfTransformerLayout::from_config_json_str(&raw)
                .expect_err(&format!("{model_type} must be rejected early"));
            assert!(
                err.to_string().contains(model_type),
                "error for {model_type} must name model_type, got: {err}"
            );
        }
    }

    #[test]
    fn rejects_zero_dimensions_mismatched_layer_types_and_moe_in_config_dims_for_architecture() {
        for bad in [
            r#"{"model_type":"qwen3","hidden_size":0,"num_attention_heads":16,"num_hidden_layers":4,"vocab_size":100}"#,
            r#"{"model_type":"qwen3","hidden_size":64,"num_attention_heads":0,"num_hidden_layers":4,"vocab_size":100}"#,
            r#"{"model_type":"qwen3","hidden_size":64,"num_attention_heads":16,"num_key_value_heads":0,"num_hidden_layers":4,"vocab_size":100}"#,
            r#"{"model_type":"qwen3","hidden_size":64,"num_attention_heads":16,"num_hidden_layers":0,"vocab_size":100}"#,
            r#"{"model_type":"qwen3","hidden_size":64,"num_attention_heads":16,"num_hidden_layers":4,"vocab_size":0}"#,
            r#"{"model_type":"gpt2","n_embd":0,"n_head":4,"n_layer":2,"vocab_size":100}"#,
            r#"{"model_type":"qwen3_5","text_config":{"hidden_size":64,"num_attention_heads":4,"num_hidden_layers":4,"vocab_size":100,"layer_types":["full_attention","linear_attention"]}}"#,
        ] {
            assert!(
                HfTransformerLayout::from_config_json_str(bad).is_err(),
                "must reject invalid config: {bad}"
            );
        }

        let moe_cfg = std::env::temp_dir().join(format!(
            "vox_hf_layout_dims_moe_{}.json",
            std::process::id()
        ));
        std::fs::write(
            &moe_cfg,
            r#"{"model_type":"qwen3_moe","hidden_size":2048,"num_attention_heads":16,"num_hidden_layers":24,"vocab_size":151936,"num_experts":64}"#,
        )
        .unwrap();
        assert!(config_dims_for_architecture(&moe_cfg, HfArchitecture::Qwen35).is_err());
        let _ = std::fs::remove_file(&moe_cfg);

        let mut mlx_cfg = MlxLoraAdapterConfig::lora(28, 8, 2.0, 0.0);
        let json_empty = serde_json::to_value(&mlx_cfg).unwrap();
        assert!(json_empty["lora_parameters"].get("keys").is_none());
        mlx_cfg.lora_parameters.keys = vec!["lm_head".into(), "self_attn.q_proj".into()];
        let json_keys = serde_json::to_value(&mlx_cfg).unwrap();
        assert_eq!(
            json_keys["lora_parameters"]["keys"],
            serde_json::json!(["lm_head", "self_attn.q_proj"])
        );
    }
}
