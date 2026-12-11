//! Deterministic Candle QLoRA (`candle_qlora_adapter.safetensors`) to Apple Silicon
//! `mlx-lm` / `oMLX` LoRA (`adapters.safetensors` + `adapter_config.json`) exporter (`OMLX-02`).

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use anyhow::{Context, bail};
use candle_core::{DType, Device, Tensor};
use safetensors::{Dtype as SafeDtype, SafeTensors};
use vox_hf_layout::{MlxLoraAdapterConfig, candle_weight_key_to_mlx_lora_pair};

use crate::adapter_schema_v3::PopuliAdapterManifestV3;

/// Output summary produced by [`export_candle_qlora_to_mlx`].
#[derive(Debug, Clone, PartialEq)]
pub struct MlxExportSummary {
    pub adapter_safetensors_path: PathBuf,
    pub adapter_config_path: PathBuf,
    pub num_layers: usize,
    pub tensor_count: usize,
    pub rank: usize,
    pub scale: f64,
}

fn safe_dtype_to_candle(dt: SafeDtype) -> anyhow::Result<DType> {
    match dt {
        SafeDtype::F32 => Ok(DType::F32),
        SafeDtype::BF16 => Ok(DType::BF16),
        SafeDtype::F16 => Ok(DType::F16),
        other => bail!("unsupported safetensors dtype for MLX LoRA export: {other:?}"),
    }
}

fn load_2d_factor(st: &SafeTensors<'_>, key: &str) -> anyhow::Result<Tensor> {
    let view = st
        .tensor(key)
        .with_context(|| format!("missing Candle LoRA tensor {key}"))?;
    let dtype = safe_dtype_to_candle(view.dtype())?;
    let shape = view.shape();
    if shape.len() != 2 {
        bail!("expected 2D LoRA tensor for {key}, got shape {shape:?}");
    }
    Tensor::from_raw_buffer(view.data(), dtype, shape, &Device::Cpu)
        .with_context(|| format!("reconstruct tensor {key} from safetensors"))
}

fn is_embedding_weight_key(weight_key: &str) -> bool {
    let trimmed = weight_key.trim();
    trimmed == "wte"
        || trimmed == "wte.weight"
        || trimmed.starts_with("wte.")
        || trimmed.ends_with(".wte")
        || trimmed.ends_with(".wte.weight")
        || trimmed.contains("embed_tokens")
}

fn mlx_target_module_name(mlx_a_key: &str) -> String {
    let module_prefix = mlx_a_key.strip_suffix(".lora_a").unwrap_or(mlx_a_key);
    for layer_root in [
        "model.language_model.layers.",
        "model.layers.",
        "layers.",
        "h.",
    ] {
        if let Some(rest) = module_prefix.strip_prefix(layer_root)
            && let Some((idx, submod)) = rest.split_once('.')
            && !idx.is_empty()
            && idx.bytes().all(|b| b.is_ascii_digit())
            && !submod.is_empty()
        {
            return submod.to_string();
        }
    }
    module_prefix.to_string()
}

/// Export a trained Candle QLoRA adapter checkpoint (`candle_qlora_adapter.safetensors` +
/// [`PopuliAdapterManifestV3`]) into an Apple Silicon MLX LoRA bundle
/// (`adapters.safetensors` + `adapter_config.json`).
///
/// Candle stores `lora_a` as `[rank, in_features]` and `lora_b` as `[out_features, rank]`;
/// MLX `LoRALinear` multiplies `x @ lora_a @ lora_b * scale`, so each factor is transposed into
/// `[in_features, rank]` and `[rank, out_features]` while preserving the source dtype.
/// Keys are written in deterministic `BTreeMap` order so repeated exports are byte-identical.
pub fn export_candle_qlora_to_mlx(
    candle_adapter_safetensors: &Path,
    manifest: &PopuliAdapterManifestV3,
    num_layers: usize,
    out_dir: &Path,
) -> anyhow::Result<MlxExportSummary> {
    if manifest.rank == 0 {
        bail!("cannot export MLX LoRA adapter with rank 0");
    }
    if num_layers == 0 {
        bail!("cannot export MLX LoRA adapter with num_layers 0");
    }

    let raw = std::fs::read(candle_adapter_safetensors).with_context(|| {
        format!(
            "read Candle QLoRA adapter {}",
            candle_adapter_safetensors.display()
        )
    })?;
    let st = SafeTensors::deserialize(&raw).with_context(|| {
        format!(
            "deserialize safetensors {}",
            candle_adapter_safetensors.display()
        )
    })?;

    let ordered_logicals: Vec<&str> = if manifest.layer_order.is_empty() {
        let mut keys: Vec<&str> = manifest.base_key_map.keys().map(String::as_str).collect();
        keys.sort_unstable();
        keys
    } else {
        manifest.layer_order.iter().map(String::as_str).collect()
    };

    let mut mlx_tensors: BTreeMap<String, Tensor> = BTreeMap::new();
    let mut target_module_keys: BTreeSet<String> = BTreeSet::new();
    for logical in ordered_logicals {
        let Some(raw_base_key) = manifest.base_key_map.get(logical) else {
            continue;
        };
        // Match `merge.rs`: tied checkpoints store `base_key_map["lm_head"] = "model.embed_tokens.weight"`
        // (or `"wte.weight"`), which MUST export to `"lm_head.lora_{a,b}"` so MLX applies linear
        // output-head LoRA instead of corrupting input token embeddings with linear transpose shapes.
        let effective_weight_key = if logical == "lm_head" {
            "lm_head.weight"
        } else {
            raw_base_key.as_str()
        };
        if is_embedding_weight_key(effective_weight_key) {
            bail!(
                "cannot export embedding weight `{effective_weight_key}` (logical `{logical}`) with linear LoRA transpose conventions"
            );
        }
        let Some((mlx_a_key, mlx_b_key)) = candle_weight_key_to_mlx_lora_pair(effective_weight_key)
        else {
            continue;
        };
        if mlx_tensors.contains_key(&mlx_a_key) || mlx_tensors.contains_key(&mlx_b_key) {
            bail!(
                "duplicate MLX LoRA target key `{mlx_a_key}` while exporting logical layer `{logical}`"
            );
        }
        let candle_a_key = format!("{logical}.lora_a.weight");
        let candle_b_key = format!("{logical}.lora_b.weight");
        let a_candle = load_2d_factor(&st, &candle_a_key)?;
        let b_candle = load_2d_factor(&st, &candle_b_key)?;

        let (a_rank, _in_dim) = a_candle.dims2()?;
        let (_out_dim, b_rank) = b_candle.dims2()?;
        if a_rank != manifest.rank || b_rank != manifest.rank {
            bail!(
                "LoRA rank mismatch for {logical}: manifest rank={}, lora_a dims={:?}, lora_b dims={:?}",
                manifest.rank,
                a_candle.dims(),
                b_candle.dims()
            );
        }

        target_module_keys.insert(mlx_target_module_name(&mlx_a_key));
        let a_mlx = a_candle.t()?.contiguous()?;
        let b_mlx = b_candle.t()?.contiguous()?;
        mlx_tensors.insert(mlx_a_key, a_mlx);
        mlx_tensors.insert(mlx_b_key, b_mlx);
    }

    if mlx_tensors.is_empty() {
        bail!(
            "no exportable LoRA tensor pairs found in {} using manifest layer_order/base_key_map",
            candle_adapter_safetensors.display()
        );
    }

    std::fs::create_dir_all(out_dir)
        .with_context(|| format!("create MLX adapter output dir {}", out_dir.display()))?;

    let tensor_count = mlx_tensors.len();
    let adapter_safetensors_path = out_dir.join("adapters.safetensors");
    safetensors::tensor::serialize_to_file(mlx_tensors, None, &adapter_safetensors_path)
        .map_err(|e| anyhow::anyhow!("write {}: {e}", adapter_safetensors_path.display()))?;

    let scale = manifest.effective_alpha_f64() / (manifest.rank as f64);
    let mut cfg = MlxLoraAdapterConfig::lora(num_layers, manifest.rank, scale, 0.0);
    cfg.lora_parameters.keys = target_module_keys.into_iter().collect();
    let cfg_json =
        serde_json::to_string_pretty(&cfg).context("serialize MLX adapter_config.json")?;
    let adapter_config_path = out_dir.join("adapter_config.json");
    std::fs::write(&adapter_config_path, cfg_json)
        .with_context(|| format!("write {}", adapter_config_path.display()))?;

    Ok(MlxExportSummary {
        adapter_safetensors_path,
        adapter_config_path,
        num_layers,
        tensor_count,
        rank: manifest.rank,
        scale,
    })
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;

    use candle_core::{DType, Device, Tensor};
    use safetensors::SafeTensors;
    use vox_hf_layout::MlxLoraAdapterConfig;

    use super::export_candle_qlora_to_mlx;
    use crate::adapter_schema_v3::PopuliAdapterManifestV3;
    use crate::finetune_contract::{AdapterMethod, BaseQuantMode};

    fn fixture_manifest() -> PopuliAdapterManifestV3 {
        let mut base_key_map = HashMap::new();
        base_key_map.insert(
            "blk0.q_proj".to_string(),
            "model.layers.0.self_attn.q_proj.weight".to_string(),
        );
        base_key_map.insert(
            "vis0.qkv".to_string(),
            "model.visual.blocks.0.attn.qkv.weight".to_string(),
        );
        PopuliAdapterManifestV3::new(
            AdapterMethod::Qlora,
            BaseQuantMode::Nf4,
            true,
            base_key_map,
            vec!["blk0.q_proj".to_string()],
            151936,
            4,
            2,
            4,
            Some("Qwen/Qwen3-8B".to_string()),
            None,
        )
    }

    fn write_fixture_safetensors(path: &std::path::Path, dtype: DType) {
        let a = Tensor::from_vec(
            vec![0.5_f32, -0.25, 0.75, 1.0, -0.5, 0.25, 0.125, -1.25],
            (2, 4),
            &Device::Cpu,
        )
        .unwrap()
        .to_dtype(dtype)
        .unwrap();
        let b = Tensor::from_vec(
            vec![
                0.25_f32, -0.5, 1.0, 0.75, -0.25, 0.5, 0.125, 0.25, -0.75, 0.5, 0.375, -0.125,
            ],
            (6, 2),
            &Device::Cpu,
        )
        .unwrap()
        .to_dtype(dtype)
        .unwrap();
        let mut map = HashMap::new();
        map.insert("blk0.q_proj.lora_a.weight".to_string(), a);
        map.insert("blk0.q_proj.lora_b.weight".to_string(), b);
        safetensors::tensor::serialize_to_file(map, None, path).expect("write candle adapter");
    }

    #[test]
    fn export_transposes_candle_qlora_preserving_numerical_equivalence_and_dtype() {
        let dir = tempfile::tempdir().expect("tempdir");
        let candle_path = dir.path().join("candle_qlora_adapter.safetensors");
        write_fixture_safetensors(&candle_path, DType::BF16);

        let manifest = fixture_manifest();
        let out_dir = dir.path().join("mlx_out");
        let summary = export_candle_qlora_to_mlx(&candle_path, &manifest, 36, &out_dir)
            .expect("export mlx adapter");

        assert_eq!(summary.tensor_count, 2);
        assert_eq!(summary.num_layers, 36);
        assert_eq!(summary.rank, 2);
        assert!((summary.scale - 2.0).abs() < 1e-12);

        let cfg: MlxLoraAdapterConfig = serde_json::from_str(
            &std::fs::read_to_string(&summary.adapter_config_path).expect("read config"),
        )
        .expect("parse config");
        assert_eq!(cfg.fine_tune_type, "lora");
        assert_eq!(cfg.num_layers, 36);
        assert_eq!(cfg.lora_parameters.rank, 2);

        let mlx_bytes = std::fs::read(&summary.adapter_safetensors_path).expect("read mlx");
        let st_mlx = SafeTensors::deserialize(&mlx_bytes).expect("parse mlx safetensors");
        let mut names = st_mlx.names();
        names.sort_unstable();
        assert_eq!(
            names,
            vec![
                "model.layers.0.self_attn.q_proj.lora_a",
                "model.layers.0.self_attn.q_proj.lora_b",
            ]
        );
        let a_view = st_mlx
            .tensor("model.layers.0.self_attn.q_proj.lora_a")
            .unwrap();
        let b_view = st_mlx
            .tensor("model.layers.0.self_attn.q_proj.lora_b")
            .unwrap();
        assert_eq!(a_view.shape(), &[4, 2]);
        assert_eq!(b_view.shape(), &[2, 6]);
        assert_eq!(a_view.dtype(), safetensors::Dtype::BF16);
        assert_eq!(b_view.dtype(), safetensors::Dtype::BF16);

        // Numerical equivalence: (x @ A_mlx) @ B_mlx * scale == x @ (B_candle @ A_candle)^T * scale
        let candle_bytes = std::fs::read(&candle_path).expect("read candle");
        let st_c = SafeTensors::deserialize(&candle_bytes).unwrap();
        let a_c = Tensor::from_raw_buffer(
            st_c.tensor("blk0.q_proj.lora_a.weight").unwrap().data(),
            DType::BF16,
            &[2, 4],
            &Device::Cpu,
        )
        .unwrap()
        .to_dtype(DType::F32)
        .unwrap();
        let b_c = Tensor::from_raw_buffer(
            st_c.tensor("blk0.q_proj.lora_b.weight").unwrap().data(),
            DType::BF16,
            &[6, 2],
            &Device::Cpu,
        )
        .unwrap()
        .to_dtype(DType::F32)
        .unwrap();

        let a_m = Tensor::from_raw_buffer(a_view.data(), DType::BF16, &[4, 2], &Device::Cpu)
            .unwrap()
            .to_dtype(DType::F32)
            .unwrap();
        let b_m = Tensor::from_raw_buffer(b_view.data(), DType::BF16, &[2, 6], &Device::Cpu)
            .unwrap()
            .to_dtype(DType::F32)
            .unwrap();

        let x = Tensor::from_vec(vec![0.3_f32, -1.1, 0.7, 0.2], (1, 4), &Device::Cpu).unwrap();
        let y_candle = x
            .matmul(&b_c.matmul(&a_c).unwrap().t().unwrap())
            .unwrap()
            .affine(summary.scale, 0.0)
            .unwrap()
            .to_vec2::<f32>()
            .unwrap();
        let y_mlx = x
            .matmul(&a_m)
            .unwrap()
            .matmul(&b_m)
            .unwrap()
            .affine(summary.scale, 0.0)
            .unwrap()
            .to_vec2::<f32>()
            .unwrap();
        for (vc, vm) in y_candle[0].iter().zip(y_mlx[0].iter()) {
            assert!(
                (vc - vm).abs() < 1e-5,
                "Candle vs MLX forward mismatch: {vc} vs {vm}"
            );
        }
    }

    #[test]
    fn export_is_byte_for_byte_deterministic_across_runs() {
        let dir = tempfile::tempdir().expect("tempdir");
        let candle_path = dir.path().join("candle_qlora_adapter.safetensors");
        write_fixture_safetensors(&candle_path, DType::F32);
        let manifest = fixture_manifest();

        let out_a = dir.path().join("run_a");
        let out_b = dir.path().join("run_b");
        export_candle_qlora_to_mlx(&candle_path, &manifest, 28, &out_a).unwrap();
        export_candle_qlora_to_mlx(&candle_path, &manifest, 28, &out_b).unwrap();

        assert_eq!(
            std::fs::read(out_a.join("adapters.safetensors")).unwrap(),
            std::fs::read(out_b.join("adapters.safetensors")).unwrap()
        );
        assert_eq!(
            std::fs::read(out_a.join("adapter_config.json")).unwrap(),
            std::fs::read(out_b.join("adapter_config.json")).unwrap()
        );
    }

    #[test]
    fn export_rejects_mismatched_rank_shapes() {
        let dir = tempfile::tempdir().expect("tempdir");
        let candle_path = dir.path().join("candle_qlora_adapter.safetensors");
        write_fixture_safetensors(&candle_path, DType::F32);
        let mut manifest = fixture_manifest();
        manifest.rank = 8; // fixture tensor uses rank=2

        let err = export_candle_qlora_to_mlx(&candle_path, &manifest, 28, &dir.path().join("out"))
            .expect_err("rank mismatch must error");
        assert!(err.to_string().contains("rank mismatch"), "got: {err}");
    }

    #[test]
    fn tied_lm_head_remaps_from_embed_tokens_and_populates_lora_keys() {
        let dir = tempfile::tempdir().expect("tempdir");
        let candle_path = dir.path().join("candle_qlora_adapter.safetensors");

        let a_q = Tensor::ones((2, 4), DType::F32, &Device::Cpu).unwrap();
        let b_q = Tensor::ones((6, 2), DType::F32, &Device::Cpu).unwrap();
        let a_head = Tensor::ones((2, 4), DType::F32, &Device::Cpu).unwrap();
        let b_head = Tensor::ones((10, 2), DType::F32, &Device::Cpu).unwrap();
        let mut tensors = HashMap::new();
        tensors.insert("blk0.q_proj.lora_a.weight".to_string(), a_q);
        tensors.insert("blk0.q_proj.lora_b.weight".to_string(), b_q);
        tensors.insert("lm_head.lora_a.weight".to_string(), a_head);
        tensors.insert("lm_head.lora_b.weight".to_string(), b_head);
        // Unreferenced stale key in base_key_map (absent from layer_order and safetensors)
        // must be skipped because layer_order is authoritative.
        safetensors::tensor::serialize_to_file(tensors, None, &candle_path).unwrap();

        let mut base_key_map = HashMap::new();
        base_key_map.insert(
            "blk0.q_proj".to_string(),
            "model.layers.0.self_attn.q_proj.weight".to_string(),
        );
        base_key_map.insert(
            "lm_head".to_string(),
            "model.embed_tokens.weight".to_string(),
        );
        base_key_map.insert(
            "stale_unadapted".to_string(),
            "model.layers.0.mlp.up_proj.weight".to_string(),
        );
        let manifest = PopuliAdapterManifestV3::new(
            AdapterMethod::Qlora,
            BaseQuantMode::Nf4,
            true,
            base_key_map,
            vec!["blk0.q_proj".to_string(), "lm_head".to_string()],
            10,
            4,
            2,
            4,
            Some("Qwen/Qwen3-4B".to_string()),
            None,
        );

        let out_dir = dir.path().join("mlx_tied");
        let summary =
            export_candle_qlora_to_mlx(&candle_path, &manifest, 36, &out_dir).expect("export tied");
        assert_eq!(summary.tensor_count, 4);

        let mlx_bytes = std::fs::read(&summary.adapter_safetensors_path).unwrap();
        let st = SafeTensors::deserialize(&mlx_bytes).unwrap();
        let mut names = st.names();
        names.sort_unstable();
        assert_eq!(
            names,
            vec![
                "lm_head.lora_a",
                "lm_head.lora_b",
                "model.layers.0.self_attn.q_proj.lora_a",
                "model.layers.0.self_attn.q_proj.lora_b",
            ]
        );
        assert_eq!(st.tensor("lm_head.lora_a").unwrap().shape(), &[4, 2]);
        assert_eq!(st.tensor("lm_head.lora_b").unwrap().shape(), &[2, 10]);

        let cfg: MlxLoraAdapterConfig =
            serde_json::from_str(&std::fs::read_to_string(&summary.adapter_config_path).unwrap())
                .unwrap();
        assert_eq!(
            cfg.lora_parameters.keys,
            vec!["lm_head".to_string(), "self_attn.q_proj".to_string()]
        );
    }

    #[test]
    fn export_rejects_non_lm_head_embedding_weights_and_duplicate_target_keys() {
        let dir = tempfile::tempdir().expect("tempdir");
        let candle_path = dir.path().join("candle_qlora_adapter.safetensors");
        let a = Tensor::ones((2, 4), DType::F32, &Device::Cpu).unwrap();
        let b = Tensor::ones((6, 2), DType::F32, &Device::Cpu).unwrap();
        let mut tensors = HashMap::new();
        tensors.insert("tok_emb.lora_a.weight".to_string(), a.clone());
        tensors.insert("tok_emb.lora_b.weight".to_string(), b.clone());
        tensors.insert("dup_1.lora_a.weight".to_string(), a.clone());
        tensors.insert("dup_1.lora_b.weight".to_string(), b.clone());
        tensors.insert("dup_2.lora_a.weight".to_string(), a);
        tensors.insert("dup_2.lora_b.weight".to_string(), b);
        safetensors::tensor::serialize_to_file(tensors, None, &candle_path).unwrap();

        let mut emb_map = HashMap::new();
        emb_map.insert(
            "tok_emb".to_string(),
            "model.embed_tokens.weight".to_string(),
        );
        let emb_manifest = PopuliAdapterManifestV3::new(
            AdapterMethod::Qlora,
            BaseQuantMode::Nf4,
            true,
            emb_map,
            vec!["tok_emb".to_string()],
            6,
            4,
            2,
            4,
            None,
            None,
        );
        let emb_err =
            export_candle_qlora_to_mlx(&candle_path, &emb_manifest, 4, &dir.path().join("out_emb"))
                .expect_err("non-lm_head embed_tokens must be rejected");
        assert!(emb_err.to_string().contains("embedding"), "got: {emb_err}");

        let mut dup_map = HashMap::new();
        dup_map.insert(
            "dup_1".to_string(),
            "model.layers.0.self_attn.q_proj.weight".to_string(),
        );
        dup_map.insert(
            "dup_2".to_string(),
            "model.layers.0.self_attn.q_proj.weight".to_string(),
        );
        let dup_manifest = PopuliAdapterManifestV3::new(
            AdapterMethod::Qlora,
            BaseQuantMode::Nf4,
            true,
            dup_map,
            vec!["dup_1".to_string(), "dup_2".to_string()],
            6,
            4,
            2,
            4,
            None,
            None,
        );
        let dup_err =
            export_candle_qlora_to_mlx(&candle_path, &dup_manifest, 4, &dir.path().join("out_dup"))
                .expect_err("duplicate MLX target key must error");
        assert!(dup_err.to_string().contains("duplicate"), "got: {dup_err}");
    }
}
