//! Native Mens training entrypoints (`vox mens train`).
//!
//! **SSOT:** Canonical CLI entry is `vox mens train`. The sole active backend is
//! Candle+qlora-rs (`--backend qlora`). Burn LoRA is permanently deprecated.
//!
//! Dispatch is **contract-first**: [`FineTuneContract`] + [`ExecutionPlanner`] → kernel.

use std::path::Path;

use crate::mens::tensor::backend::TrainingBackend;
use crate::mens::tensor::backend_candle_qlora::CandleQloraBackend;
use crate::mens::tensor::device::DeviceKind;
use crate::mens::tensor::execution_planner::ExecutionPlanner;
use crate::mens::tensor::finetune_contract::FineTuneContract;
use crate::mens::tensor::preflight_train::{
    TrainingPreflightRecord, audit_lora_config_preflight, preflight_for_contract,
    write_training_preflight_json,
};
use crate::mens::tensor::train_backend::PopuliTrainBackend;
use crate::mens::tensor::training_config::LoraTrainingConfig;

/// Dispatch training by execution kernel after contract validation and preflight.
///
/// The only valid backend is [`PopuliTrainBackend::CandleQlora`].
/// Requesting [`PopuliTrainBackend::BurnLora`] returns an instructive error.
pub fn run_mens_training(
    backend: PopuliTrainBackend,
    data_dir: &Path,
    output_dir: Option<&Path>,
    config: &LoraTrainingConfig,
    device_kind: DeviceKind,
    system_prompt: &str,
) -> anyhow::Result<crate::mens::tensor::backend::TrainingSummary> {
    config.validate_smart_tuning()?;
    audit_lora_config_preflight(config)?;
    let contract = FineTuneContract::from_training_config(config, backend);
    let planner = ExecutionPlanner {
        force_kernel: Some(backend),
    };
    let plan = planner.plan(&contract)?;
    preflight_for_contract(plan.kernel, &contract)?;

    if let Some(out) = output_dir {
        let preflight_path = out.join("training-preflight.json");
        let record =
            TrainingPreflightRecord::new(plan.contract_digest.clone(), plan.kernel, vec![]);
        write_training_preflight_json(&preflight_path, &record)?;
    }

    let mut cfg = config.clone();
    cfg.finetune_contract_digest = Some(plan.contract_digest.clone());
    if cfg.warmup_steps == 0 {
        // Unset: 3% of planned optimizer steps (rows from the train file; legacy 100 if unreadable).
        let rows = cfg
            .train_file
            .as_deref()
            .and_then(|p| std::fs::read_to_string(p).ok())
            .map(|t| t.lines().filter(|l| !l.trim().is_empty()).count());
        cfg.warmup_steps = rows.map_or(100, |r| {
            cfg.resolved_warmup_steps((r * cfg.epochs).div_ceil(cfg.grad_accum.max(1)))
        });
    }

    match plan.kernel {
        PopuliTrainBackend::BurnLora => {
            anyhow::bail!(
                "Burn LoRA backend is permanently deprecated. \
                 Use `vox mens train --backend qlora --tokenizer hf --model <hf_repo>`. \
                 See docs/src/architecture/mens-training-ssot.md."
            )
        }
        PopuliTrainBackend::CandleQlora => {
            CandleQloraBackend.run(data_dir, output_dir, &cfg, device_kind, system_prompt)
        }
    }
}
