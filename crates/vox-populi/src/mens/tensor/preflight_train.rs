//! Single **preflight entry** for native training: dispatches HF checks by execution kernel.

use std::fs;
use std::path::Path;

use super::execution_planner::preflight_model_bundle;
use super::finetune_contract::FineTuneContract;
use super::train_backend::PopuliTrainBackend;
use super::training_config::LoraTrainingConfig;

/// Machine-readable preflight record aligned with `contracts/mens/training-preflight.schema.json`.
#[derive(Debug, Clone, serde::Serialize)]
pub struct TrainingPreflightRecord {
    pub schema_version: String,
    pub contract_digest: String,
    /// Stable kernel label (`qlora` / `lora`); matches [`PopuliTrainBackend`] display.
    pub execution_kernel: String,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub notes: Vec<String>,
}

impl TrainingPreflightRecord {
    #[must_use]
    pub fn new(
        contract_digest: impl Into<String>,
        kernel: PopuliTrainBackend,
        notes: Vec<String>,
    ) -> Self {
        Self {
            schema_version: "vox.mens.preflight.v0".into(),
            contract_digest: contract_digest.into(),
            execution_kernel: kernel.to_string(),
            notes,
        }
    }
}

/// Write [`TrainingPreflightRecord`] as JSON next to run artifacts (`training-preflight.json`).
pub fn write_training_preflight_json(
    path: &Path,
    record: &TrainingPreflightRecord,
) -> anyhow::Result<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let text = serde_json::to_string_pretty(record)?;
    fs::write(path, text)?;
    Ok(())
}

/// Fail-closed LoRA hyperparameter audit (`SSOT-03`) before any compute is spent.
pub fn audit_lora_config_preflight(config: &LoraTrainingConfig) -> anyhow::Result<()> {
    let report = vox_eval::attempt_ledger::audit_lora_hyperparam_preflight(
        &vox_eval::attempt_ledger::LoraHyperparamConfig {
            rank: config.rank,
            alpha: f64::from(config.alpha),
            use_rslora: config.use_rslora,
            learning_rate: config.learning_rate,
            effective_batch_seqs: config.batch_size.saturating_mul(config.grad_accum.max(1)),
            seq_len: config.seq_len,
            total_rows: 0,
            truncated_rows: 0,
            spoke_id: config.adapter_tag.clone().unwrap_or_default(),
        },
    );
    if !report.ok {
        anyhow::bail!(
            "LoRA hyperparameter preflight failed: {}",
            report.violations.join("; ")
        );
    }
    Ok(())
}

/// Run model/tokenizer preflight for the resolved kernel (Candle qlora bundle or Burn HF paths).
pub fn preflight_for_contract(
    kernel: PopuliTrainBackend,
    contract: &FineTuneContract,
) -> anyhow::Result<()> {
    preflight_model_bundle(kernel, contract)
}

#[cfg(all(test, feature = "mens-train"))]
mod tests {
    use super::*;

    #[test]
    fn lora_audit_rejects_oversized_batch_and_accepts_defaults() {
        let mut cfg = LoraTrainingConfig::default();
        audit_lora_config_preflight(&cfg).expect("default config passes");
        cfg.batch_size = 8;
        cfg.grad_accum = 8;
        let err = audit_lora_config_preflight(&cfg).unwrap_err().to_string();
        assert!(err.contains("effective_batch_seqs"), "{err}");
    }

    #[test]
    fn preflight_record_serializes_schema_version_and_kernel() {
        let r = TrainingPreflightRecord::new(
            "digest-test",
            PopuliTrainBackend::CandleQlora,
            vec!["ok".into()],
        );
        let v = serde_json::to_value(&r).unwrap();
        assert_eq!(v["schema_version"], "vox.mens.preflight.v0");
        assert_eq!(v["contract_digest"], "digest-test");
        assert_eq!(v["execution_kernel"], "qlora");
        assert_eq!(v["notes"], serde_json::json!(["ok"]));
    }
}
