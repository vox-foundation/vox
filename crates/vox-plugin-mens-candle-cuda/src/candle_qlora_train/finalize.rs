//! Final adapter save, MODEL_CARD, adapter meta, telemetry completion.
//!
//! Ported from vox-populi (SP3 sub-batch C).

use std::path::Path;
use std::time::Instant;

use anyhow::{Context, Result};
use qlora_rs::training::QLoraTrainer;

use super::{TrainingDbEvent, TrainingLoopStats};
use crate::{
    adapter_schema_v3::{AdapterProvenanceFields, PopuliAdapterManifestV3},
    checkpoint_state::CheckpointState,
    config::LoraTrainingConfig,
    finetune_contract::{AdapterMethod, BaseQuantMode},
    manifest, model_card,
    qlora_preflight::QloraEmbedBundle,
    telemetry, telemetry_schema, train_log,
    training_summary::TrainingSummary,
};

fn adapter_provenance_from_config(config: &LoraTrainingConfig) -> Option<AdapterProvenanceFields> {
    let has_lineage = config.base_model_family.is_some()
        || config.upstream_model_id.is_some()
        || config.license_class.is_some()
        || config.attribution_required;
    if !has_lineage {
        return None;
    }
    Some(AdapterProvenanceFields {
        base_family: config.base_model_family.clone(),
        upstream_model_id: config.upstream_model_id.clone(),
        license_class: config.license_class.clone(),
        attribution_required: config.attribution_required,
    })
}

/// Effective LoRA scaling numerator recorded in manifests and downstream loaders.
/// Standard LoRA scales by `alpha / rank`; rsLoRA (`alpha / sqrt(rank)`) corresponds to an
/// equivalent effective alpha of `round(alpha * sqrt(rank))`.
pub(crate) fn effective_lora_alpha(alpha: f32, rank: usize, use_rslora: bool) -> usize {
    if use_rslora {
        (alpha * (rank.max(1) as f32).sqrt()).round().max(1.0) as usize
    } else {
        alpha.round().max(1.0) as usize
    }
}

fn build_adapter_manifest_v3(
    vocab: usize,
    d_model: usize,
    rank: usize,
    alpha: usize,
    config: &LoraTrainingConfig,
    adapter_layer_order: &[String],
    base_key_map: &std::collections::HashMap<String, String>,
    resolved_base_path: Option<String>,
) -> PopuliAdapterManifestV3 {
    PopuliAdapterManifestV3::new(
        AdapterMethod::Qlora,
        BaseQuantMode::Nf4,
        config.qlora_double_quant,
        base_key_map.clone(),
        adapter_layer_order.to_vec(),
        vocab,
        d_model,
        rank,
        alpha,
        // The snapshot dir training loaded, else a loadable dir derived from config.
        resolved_base_path.or_else(|| resolved_serve_base_model(config)),
        adapter_provenance_from_config(config),
    )
    .with_rslora(config.use_rslora)
    .with_dora_osft(config.use_dora, config.osft_unfreeze_rank_ratio)
}

/// Prefer a local snapshot directory for serve. HF ids like `Qwen/Qwen3-0.6B`
/// are not loadable by the plugin inference engine (`base_model` must be a dir).
fn resolved_serve_base_model(config: &LoraTrainingConfig) -> Option<String> {
    if let Some(ref id) = config.base_model
        && Path::new(id).is_dir()
    {
        return Some(id.clone());
    }
    if let Some((_, ref cfg)) = config.base_model_paths
        && let Some(parent) = cfg.parent()
        && parent.is_dir()
    {
        return Some(parent.display().to_string());
    }
    config.base_model.clone()
}

/// Copy tokenizer.json + config.json into the run dir so `vox mens serve` can
/// load without a second download / hand-copy.
fn stage_serve_sidecars(out: &Path, config: &LoraTrainingConfig) -> Result<()> {
    if let Some(ref tok) = config.tokenizer_path
        && tok.is_file()
    {
        std::fs::copy(tok, out.join("tokenizer.json"))
            .with_context(|| format!("copy tokenizer from {}", tok.display()))?;
    }
    if let Some((_, ref cfg)) = config.base_model_paths
        && cfg.is_file()
    {
        std::fs::copy(cfg, out.join("config.json"))
            .with_context(|| format!("copy config.json from {}", cfg.display()))?;
    }
    Ok(())
}

fn rel_display(path: &Path) -> String {
    let normalize = |p: &Path| p.to_string_lossy().replace('\\', "/");
    if !path.is_absolute() {
        return normalize(path);
    }
    if let Ok(cwd) = std::env::current_dir() {
        let mut dir = cwd.as_path();
        loop {
            let manifest = dir.join("Cargo.toml");
            if manifest.is_file()
                && let Ok(contents) = std::fs::read_to_string(&manifest)
                && contents.lines().any(|l| l.trim() == "[workspace]")
            {
                if let Ok(rel) = path.strip_prefix(dir) {
                    return normalize(rel);
                }
                break;
            }
            let Some(parent) = dir.parent() else {
                break;
            };
            dir = parent;
        }
        if let Ok(rel) = path.strip_prefix(&cwd) {
            return normalize(rel);
        }
    }
    normalize(path)
}

fn no_supervised_skip_rate(stats: &TrainingLoopStats, total_step_count: u32) -> f64 {
    let total_seen =
        stats.skip_no_supervised_positions + stats.skip_short_seq + total_step_count as u64;
    if total_seen > 0 {
        stats.skip_no_supervised_positions as f64 / total_seen as f64
    } else {
        0.0
    }
}

/// The three truncation counters shared by the `train_complete` telemetry event,
/// `training_skip_stats.json` and `run_summary.json`. Counts cover the current
/// process only (a resume restarts them); see `TrainingLoopStats`.
fn truncation_counts_json(stats: &TrainingLoopStats) -> serde_json::Value {
    serde_json::json!({
        "truncated_rows": stats.truncated_rows,
        "prompt_trimmed_rows": stats.prompt_trimmed_rows,
        "rows_encoded": stats.rows_encoded,
    })
}

/// Copy every entry of the JSON object `src` into the JSON object `dst`.
fn merge_object(dst: &mut serde_json::Value, src: serde_json::Value) {
    if let (Some(d), serde_json::Value::Object(s)) = (dst.as_object_mut(), src) {
        d.extend(s);
    }
}

/// `training_skip_stats.json` (schema v2: v1 keys plus the truncation counters).
/// A reader that finds no `truncated_rows` key is looking at an older run and must
/// treat truncation as unknown, not zero.
fn skip_stats_json(
    stats: &TrainingLoopStats,
    optimizer_step_count: u32,
    total_step_count: u32,
) -> serde_json::Value {
    let no_supervised_skip_rate = no_supervised_skip_rate(stats, total_step_count);
    let mut doc = serde_json::json!({
        "schema": "vox_mens_training_skip_stats_v2",
        "optimizer_steps_executed": optimizer_step_count,
        "micro_steps_executed": total_step_count,
        "skip_no_supervised_positions": stats.skip_no_supervised_positions,
        "skip_short_seq": stats.skip_short_seq,
        "skip_curriculum": stats.skip_curriculum,
        "skip_token_id_oob": stats.skip_token_id_oob,
        "skipped_syntax_spans": stats.skip_syntax_spans,
        "no_supervised_skip_rate": no_supervised_skip_rate
    });
    merge_object(&mut doc, truncation_counts_json(stats));
    doc
}

#[allow(clippy::too_many_arguments)]
pub(super) fn finalize_training_run(
    trainer: &mut QLoraTrainer,
    bundle: &QloraEmbedBundle,
    out: &Path,
    config: &LoraTrainingConfig,
    db_tx: &tokio::sync::mpsc::UnboundedSender<TrainingDbEvent>,
    run_id: &str,
    device_label: &str,
    adapter_layer_order: &[String],
    base_key_map: &std::collections::HashMap<String, String>,
    global_step: u32,
    optimizer_step_count: u32,
    total_tokens: usize,
    total_step_count: u32,
    total_loss_sum: f64,
    final_loss_ema: Option<f64>,
    last_avg_val_loss: Option<f64>,
    stats: TrainingLoopStats,
    run_start_inst: Instant,
    capped: bool,
) -> Result<TrainingSummary> {
    let final_path = out.join("candle_qlora_adapter.safetensors");
    trainer
        .save_adapter(&final_path)
        .context("save final adapter")?;
    if let Err(e) = stage_serve_sidecars(out, config) {
        train_log::warn(&format!(
            "serve sidecars (tokenizer.json/config.json) not staged: {e}"
        ));
    }

    // Copy tokenizer.json and config.json so the output directory is completely self-contained for eval & serving.
    let out_tokenizer = out.join("tokenizer.json");
    if !out_tokenizer.exists()
        && bundle.tokenizer_path.is_file()
        && let Err(e) = std::fs::copy(&bundle.tokenizer_path, &out_tokenizer)
    {
        train_log::warn(&format!(
            "failed to copy tokenizer.json to {}: {e}",
            out.display()
        ));
    }
    let out_config = out.join("config.json");
    if !out_config.exists()
        && bundle.config_path.is_file()
        && let Err(e) = std::fs::copy(&bundle.config_path, &out_config)
    {
        train_log::warn(&format!(
            "failed to copy config.json to {}: {e}",
            out.display()
        ));
    }
    if let Some(base_dir) = bundle.config_path.parent() {
        for extra_file in ["generation_config.json", "tokenizer_config.json"] {
            let src = base_dir.join(extra_file);
            let dst = out.join(extra_file);
            if !dst.exists()
                && src.is_file()
                && let Err(e) = std::fs::copy(&src, &dst)
            {
                train_log::warn(&format!(
                    "failed to copy {extra_file} to {}: {e}",
                    out.display()
                ));
            }
        }
    }

    let raw_alpha = config.alpha.round().max(1.0) as usize;
    let eff_alpha = effective_lora_alpha(config.alpha, config.rank, config.use_rslora);
    let final_avg_loss = if total_step_count > 0 {
        total_loss_sum / total_step_count as f64
    } else {
        0.0
    };
    let card = model_card::ModelCard {
        title: format!(
            "Vox LoRA Adapter — {}",
            config.adapter_tag.as_deref().unwrap_or("default")
        ),
        base_model: config.base_model.clone(),
        train_file: config
            .train_file
            .as_ref()
            .map(|p| p.display().to_string())
            .unwrap_or_else(|| "unknown".to_string()),
        vocab_size: bundle.vocab,
        d_model: bundle.d_model,
        n_layers: bundle.layout.num_hidden_layers,
        n_heads: bundle.layout.num_attention_heads,
        notes: format!(
            "rank={rank} α={alpha} effective_alpha={eff_alpha} rslora={rslora} epochs={epochs} steps={global_step} avg_loss={avg:.4}\nDevice: {device}\nCheckpoint: {ckpt}",
            rank = config.rank,
            alpha = config.alpha,
            rslora = config.use_rslora,
            epochs = config.epochs,
            avg = final_avg_loss,
            device = device_label,
            ckpt = final_path.display(),
        ),
        license_class: config.license_class.clone(),
        attribution_required: config.attribution_required,
    };
    if let Err(e) = model_card::write(out, &card) {
        train_log::warn(&format!("MODEL_CARD.md could not be written: {e}"));
    } else {
        train_log::info(&format!(
            "Wrote MODEL_CARD.md to {}",
            out.join("MODEL_CARD.md").display()
        ));
    }

    let resolved_base_dir = bundle
        .config_path
        .parent()
        .map(|p| p.to_string_lossy().to_string());

    train_log::info(&format!(
        "Finalizing QLoRA adapter manifest v3 (rank={}, raw_alpha={}, effective_alpha={}, use_rslora={})",
        config.rank, raw_alpha, eff_alpha, config.use_rslora
    ));
    let adapter_manifest_v3 = build_adapter_manifest_v3(
        bundle.vocab,
        bundle.d_model,
        config.rank,
        raw_alpha,
        config,
        adapter_layer_order,
        base_key_map,
        resolved_base_dir,
    );
    let manifest_json = serde_json::to_string_pretty(&adapter_manifest_v3)?;
    std::fs::write(out.join("adapter_manifest.json"), &manifest_json)?;

    CheckpointState::delete(out);

    // Delete intermediate step checkpoints to avoid leaking tens of gigabytes of disk space
    if let Ok(entries) = std::fs::read_dir(out) {
        for entry in entries.flatten() {
            let name = entry.file_name().to_string_lossy().to_string();
            if name.starts_with("checkpoint_step_") && name.ends_with(".safetensors") {
                let _ = std::fs::remove_file(entry.path());
            }
        }
    }

    let final_rel = rel_display(&final_path);
    let wall_secs = run_start_inst.elapsed().as_secs_f64();

    let _ = db_tx.send(TrainingDbEvent::Complete {
        run_id: run_id.to_string(),
        global_step,
        adapter_path: final_rel.clone(),
    });

    let mut complete_payload = serde_json::json!({
        "global_step": global_step,
        "optimizer_step": optimizer_step_count,
        "skip_no_supervised_positions": stats.skip_no_supervised_positions,
        "skip_short_seq": stats.skip_short_seq,
        "skip_curriculum": stats.skip_curriculum,
        "skip_token_id_oob": stats.skip_token_id_oob,
        "final_adapter": final_rel,
        "run_id": run_id,
        "final_loss_ema": final_loss_ema,
        "wall_secs": wall_secs,
        "capped": capped,
    });
    merge_object(&mut complete_payload, truncation_counts_json(&stats));
    telemetry::append(
        out,
        telemetry_schema::events::TRAIN_COMPLETE,
        complete_payload,
    )?;

    std::fs::write(
        out.join("training_skip_stats.json"),
        serde_json::to_string_pretty(&skip_stats_json(
            &stats,
            optimizer_step_count,
            total_step_count,
        ))?,
    )?;
    manifest::finalize_candle_qlora_training_manifest(
        out,
        optimizer_step_count as u64,
        0,
        0,
        stats.skip_short_seq,
        true,
    )?;
    let mut run_summary = serde_json::json!({
        "schema": "vox_mens_run_summary_v1",
        "run_id": run_id,
        "base_model": config.base_model,
        "adapter_tag": config.adapter_tag,
        "global_step": global_step,
        "optimizer_step_count": optimizer_step_count,
        "final_loss_ema": final_loss_ema,
        "avg_train_loss": final_avg_loss,
        "avg_val_loss_last_epoch": last_avg_val_loss,
        "total_tokens": total_tokens,
        "wall_secs": wall_secs,
        "capped": capped,
        "artifacts": {
            "final_adapter": rel_display(&final_path),
            "training_skip_stats": rel_display(&out.join("training_skip_stats.json")),
            "telemetry_jsonl": rel_display(&out.join("telemetry.jsonl")),
            "model_card": rel_display(&out.join("MODEL_CARD.md"))
        }
    });
    merge_object(&mut run_summary, truncation_counts_json(&stats));
    std::fs::write(
        out.join("run_summary.json"),
        serde_json::to_string_pretty(&run_summary)?,
    )?;

    let handoff = crate::external_serving_handoff::ExternalServingHandoffV1::schola_training_run(
        out,
        config.base_model.as_deref().unwrap_or("unknown"),
        final_path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("candle_qlora_adapter.safetensors"),
    );
    if let Err(e) = crate::external_serving_handoff::write_handoff(out, &handoff) {
        train_log::warn(&format!(
            "external_serving_handoff_v1.json not written: {e}"
        ));
    } else {
        train_log::info(&format!(
            "Wrote external_serving_handoff_v1.json to {}",
            out.join("external_serving_handoff_v1.json").display()
        ));
    }

    train_log::info(&format!(
        "Training complete — micro_steps={} optimizer_steps={} no_supervised_skip_rate={:.2}% — adapter: {}",
        global_step,
        optimizer_step_count,
        no_supervised_skip_rate(&stats, total_step_count) * 100.0,
        final_path.display(),
    ));

    let ms_per_step = if global_step > 0 {
        (wall_secs * 1000.0) / global_step as f64
    } else {
        0.0
    };

    Ok(TrainingSummary {
        wall_secs,
        total_steps: global_step as usize,
        total_tokens,
        ms_per_step,
    })
}

#[cfg(test)]
mod tests {
    use super::{
        TrainingLoopStats, build_adapter_manifest_v3, effective_lora_alpha,
        resolved_serve_base_model, skip_stats_json, stage_serve_sidecars, truncation_counts_json,
    };
    use crate::config::LoraTrainingConfig;
    use std::fs;

    /// The snapshot directory training actually loaded wins over anything
    /// derived from the config (merge a7cdfdb8e silently dropped it).
    #[test]
    fn manifest_base_model_is_the_resolved_snapshot_dir() {
        let cfg = LoraTrainingConfig {
            base_model: Some("Qwen/Qwen3-0.6B".into()),
            ..Default::default()
        };
        let m = build_adapter_manifest_v3(
            8,
            8,
            4,
            8,
            &cfg,
            &[],
            &Default::default(),
            Some("/snapshots/qwen3".into()),
        );
        assert_eq!(m.base_model.as_deref(), Some("/snapshots/qwen3"));
    }

    #[test]
    fn resolved_serve_base_model_keeps_existing_directory() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().display().to_string();
        let cfg = LoraTrainingConfig {
            base_model: Some(path.clone()),
            ..Default::default()
        };
        assert_eq!(resolved_serve_base_model(&cfg), Some(path));
    }

    #[test]
    fn resolved_serve_base_model_uses_config_parent_for_hf_id() {
        let snap = tempfile::tempdir().unwrap();
        let cfg_path = snap.path().join("config.json");
        fs::write(&cfg_path, "{}").unwrap();
        let expected = snap.path().display().to_string();
        let cfg = LoraTrainingConfig {
            base_model: Some("Qwen/Qwen3-0.6B".into()),
            base_model_paths: Some((vec![], cfg_path)),
            ..Default::default()
        };
        assert_eq!(resolved_serve_base_model(&cfg), Some(expected));
    }

    #[test]
    fn stage_serve_sidecars_copies_tokenizer_and_config() {
        let src = tempfile::tempdir().unwrap();
        let out = tempfile::tempdir().unwrap();
        let tok = src.path().join("tokenizer.json");
        let cfg_path = src.path().join("config.json");
        fs::write(&tok, "tok").unwrap();
        fs::write(&cfg_path, "{}").unwrap();
        let cfg = LoraTrainingConfig {
            tokenizer_path: Some(tok),
            base_model_paths: Some((vec![], cfg_path)),
            ..Default::default()
        };
        stage_serve_sidecars(out.path(), &cfg).unwrap();
        assert_eq!(
            fs::read_to_string(out.path().join("tokenizer.json")).unwrap(),
            "tok"
        );
        assert_eq!(
            fs::read_to_string(out.path().join("config.json")).unwrap(),
            "{}"
        );
    }

    fn sample_stats() -> TrainingLoopStats {
        TrainingLoopStats {
            skip_short_seq: 2,
            truncated_rows: 7,
            prompt_trimmed_rows: 3,
            rows_encoded: 100,
            ..Default::default()
        }
    }

    #[test]
    fn truncation_counts_json_has_exactly_the_three_counters() {
        let v = truncation_counts_json(&sample_stats());
        assert_eq!(v.as_object().unwrap().len(), 3);
        assert_eq!(v["truncated_rows"], 7);
        assert_eq!(v["prompt_trimmed_rows"], 3);
        assert_eq!(v["rows_encoded"], 100);
        let z = truncation_counts_json(&TrainingLoopStats::default());
        assert_eq!(z["truncated_rows"], 0);
        assert_eq!(z["prompt_trimmed_rows"], 0);
        assert_eq!(z["rows_encoded"], 0);
    }

    #[test]
    fn truncation_skip_stats_json_is_v2_and_keeps_v1_keys() {
        let v = skip_stats_json(&sample_stats(), 5, 10);
        assert_eq!(v["schema"], "vox_mens_training_skip_stats_v2");
        for key in [
            "optimizer_steps_executed",
            "micro_steps_executed",
            "skip_no_supervised_positions",
            "skip_short_seq",
            "skip_curriculum",
            "skip_token_id_oob",
            "no_supervised_skip_rate",
        ] {
            assert!(v.get(key).is_some(), "missing v1 key {key}");
        }
        assert_eq!(v["optimizer_steps_executed"], 5);
        assert_eq!(v["micro_steps_executed"], 10);
        assert_eq!(v["skip_short_seq"], 2);
        assert_eq!(v["truncated_rows"], 7);
        assert_eq!(v["prompt_trimmed_rows"], 3);
        assert_eq!(v["rows_encoded"], 100);
    }

    #[test]
    fn effective_lora_alpha_scales_by_sqrt_rank_when_rslora_enabled() {
        assert_eq!(effective_lora_alpha(16.0, 16, false), 16);
        assert_eq!(effective_lora_alpha(16.0, 16, true), 64);
        assert_eq!(effective_lora_alpha(32.0, 4, true), 64);
    }
}
