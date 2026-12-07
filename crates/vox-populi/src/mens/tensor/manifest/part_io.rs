pub fn load_manifest(run_dir: &Path) -> anyhow::Result<Option<TrainingManifest>> {
    let p = run_dir.join("training_manifest.json");
    if !p.is_file() {
        return Ok(None);
    }
    let raw = std::fs::read_to_string(&p)?;
    let m: TrainingManifest = serde_json::from_str(&raw)?;
    if m.manifest_schema_version < TRAINING_MANIFEST_SCHEMA_VERSION {
        tracing::debug!(
            path = %p.display(),
            file_schema = m.manifest_schema_version,
            current = TRAINING_MANIFEST_SCHEMA_VERSION,
            "older training manifest (reader tolerant; fields default-filled)"
        );
    }
    Ok(Some(m))
}

/// Ensure checkpoint file exists and is non-trivial; cross-check manifest when present.
pub fn validate_checkpoint_manifest(
    checkpoint: &Path,
    run_dir: &Path,
    params: ValidateParams,
) -> anyhow::Result<()> {
    // A QLoRA checkpoint is a *run directory* (adapter + manifest + tokenizer),
    // which is what `vox mens serve --model` is given and what the serve dispatch
    // arm itself probes with `model.join(...)`. Sizing the directory's own inode
    // (192–224 bytes on macOS) rejected every such run as "too small"; size the
    // weights inside it instead.
    let sized = if checkpoint.is_dir() {
        [
            "candle_qlora_adapter.safetensors",
            "merged.safetensors",
            "model.safetensors",
            "model.safetensors.index.json",
        ]
        .iter()
        .map(|f| checkpoint.join(f))
        .find(|p| p.is_file())
        .ok_or_else(|| {
            anyhow::anyhow!(
                "checkpoint directory {} holds no candle_qlora_adapter.safetensors, merged.safetensors, model.safetensors, or model.safetensors.index.json",
                checkpoint.display()
            )
        })?
    } else {
        checkpoint.to_path_buf()
    };
    if sized
        .file_name()
        .is_some_and(|n| n == "model.safetensors.index.json")
    {
        let raw = std::fs::read_to_string(&sized)?;
        let val: serde_json::Value = serde_json::from_str(&raw).map_err(|e| {
            anyhow::anyhow!("invalid safetensors index JSON at {}: {e}", sized.display())
        })?;
        let weight_map = val
            .get("weight_map")
            .and_then(|v| v.as_object())
            .filter(|m| !m.is_empty())
            .ok_or_else(|| {
                anyhow::anyhow!(
                    "safetensors index {} missing non-empty weight_map",
                    sized.display()
                )
            })?;
        let base_dir = sized.parent().unwrap_or(run_dir);
        let mut checked = std::collections::HashSet::new();
        for shard_val in weight_map.values() {
            let shard_name = shard_val.as_str().ok_or_else(|| {
                anyhow::anyhow!(
                    "safetensors index {} has non-string weight_map shard entry",
                    sized.display()
                )
            })?;
            let rel = std::path::Path::new(shard_name);
            if shard_name.is_empty()
                || rel.is_absolute()
                || rel
                    .components()
                    .any(|c| !matches!(c, std::path::Component::Normal(_)))
            {
                anyhow::bail!(
                    "safetensors index {} contains unsafe shard path {shard_name:?}",
                    sized.display()
                );
            }
            if checked.insert(shard_name.to_string()) {
                let shard_path = base_dir.join(rel);
                let shard_meta = std::fs::metadata(&shard_path).map_err(|e| {
                    anyhow::anyhow!(
                        "safetensors index {} references missing shard {}: {e}",
                        sized.display(),
                        shard_path.display()
                    )
                })?;
                if shard_meta.len() < 256 {
                    anyhow::bail!(
                        "checkpoint shard {} too small ({} bytes)",
                        shard_path.display(),
                        shard_meta.len()
                    );
                }
            }
        }
    } else {
        let meta = std::fs::metadata(&sized)?;
        if meta.len() < 256 {
            anyhow::bail!(
                "checkpoint {} too small ({} bytes)",
                sized.display(),
                meta.len()
            );
        }
    }
    if let Ok(Some(m)) = load_manifest(run_dir) {
        if m.vocab_size != params.vocab_size {
            anyhow::bail!(
                "manifest vocab_size {} != expected {}",
                m.vocab_size,
                params.vocab_size
            );
        }
        if m.d_model != params.d_model
            || m.n_heads != params.n_heads
            || m.n_layers != params.n_layers
        {
            anyhow::bail!(
                "manifest arch mismatch vs checkpoint validation params (d_model/n_heads/n_layers)"
            );
        }
    }
    let _ = params.kind;
    Ok(())
}

#[cfg(test)]
mod part_io_tests {
    use super::validate_checkpoint_manifest;
    use crate::mens::tensor::manifest::{ArchParams, CheckpointKind};

    /// A QLoRA run is a directory, and `vox mens serve --model <run-dir>` passes
    /// it here. Sizing the directory inode itself rejected every real adapter run
    /// with "checkpoint ... too small (224 bytes)" — the weights are inside it.
    #[test]
    fn a_run_directory_is_sized_by_its_adapter_not_its_inode() {
        let dir = std::env::temp_dir().join(format!("vox-ckpt-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let params = ArchParams::default().to_validate_params(Some(CheckpointKind::Lora));

        // No weights in the directory at all: still an error, with a message
        // that names what is missing rather than an inode byte count.
        let err = validate_checkpoint_manifest(&dir, &dir, params.clone()).unwrap_err();
        assert!(
            err.to_string().contains("candle_qlora_adapter.safetensors"),
            "got: {err}"
        );

        std::fs::write(dir.join("candle_qlora_adapter.safetensors"), vec![0u8; 512]).unwrap();
        validate_checkpoint_manifest(&dir, &dir, params.clone())
            .expect("a run directory holding a real adapter must validate");

        // A too-small adapter is still rejected.
        std::fs::write(dir.join("candle_qlora_adapter.safetensors"), vec![0u8; 8]).unwrap();
        assert!(validate_checkpoint_manifest(&dir, &dir, params).is_err());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn base_hf_model_directory_validates_with_single_or_sharded_safetensors() {
        let base = std::env::temp_dir().join(format!("vox-hf-ckpt-{}", std::process::id()));
        let single = base.join("single");
        let sharded = base.join("sharded");
        let _ = std::fs::remove_dir_all(&base);
        std::fs::create_dir_all(&single).unwrap();
        std::fs::create_dir_all(&sharded).unwrap();

        let params = ArchParams::default().to_validate_params(None);

        std::fs::write(single.join("model.safetensors"), vec![0u8; 512]).unwrap();
        validate_checkpoint_manifest(&single, &single, params.clone())
            .expect("raw HF directory with model.safetensors must validate");

        std::fs::write(
            sharded.join("model.safetensors.index.json"),
            r#"{"weight_map":{"w":"model-00001-of-00001.safetensors"}}"#,
        )
        .unwrap();
        assert!(
            validate_checkpoint_manifest(&sharded, &sharded, params.clone()).is_err(),
            "index JSON with missing shard must fail validation"
        );
        std::fs::write(
            sharded.join("model-00001-of-00001.safetensors"),
            vec![0u8; 512],
        )
        .unwrap();
        validate_checkpoint_manifest(&sharded, &sharded, params)
            .expect("sharded HF directory with valid index and shard must validate");

        let _ = std::fs::remove_dir_all(&base);
    }
}
