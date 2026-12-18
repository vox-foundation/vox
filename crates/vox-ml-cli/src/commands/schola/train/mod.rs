//! `vox mens train` — native LoRA training worker (implementation under `commands::schola::train`).

#[cfg(feature = "gpu")]
mod gpu;
#[cfg(feature = "gpu")]
mod plan_only;
mod run_train;
mod spawn;

pub(crate) use run_train::force_train_env;
pub use run_train::run_train;
pub use spawn::spawn_train_with_log;

/// Per-invocation switches for `vox mens train` that are not training knobs.
#[derive(Debug, Clone, Default)]
pub struct TrainRunOpts {
    /// Resolve and print the run, then return before the base-model download
    /// (no weights loaded, nothing written to the output directory).
    pub plan_only: bool,
    /// Render the plan as one JSON object on stdout instead of text.
    pub json: bool,
    /// `--max-runtime-secs`: local run cap, forwarded to the trainer config.
    pub max_runtime_secs: Option<u64>,
    /// `--lora-exclude-lm-head`: keep `lm_head` frozen outside LoRA adapters.
    pub lora_exclude_lm_head: bool,
    /// `--use-rslora`: enable `alpha / sqrt(rank)` rsLoRA scaling.
    pub use_rslora: bool,
    /// `--token-normalized-grad-accum`: scale window loss by valid supervised tokens.
    pub token_normalized_grad_accum: bool,
    /// `--sequence-packing`: pack sequences with block-diagonal causal masks & RoPE reset.
    pub sequence_packing: bool,
    /// Optional domain-profile system prompt file resolved via `--domain`.
    pub system_prompt_path: Option<std::path::PathBuf>,
    /// Optional AdamW weight decay resolved via `--domain`.
    pub weight_decay: Option<f64>,
    /// Optional global gradient norm clip threshold resolved via `--domain`.
    pub max_grad_norm: Option<f64>,
    /// `--orpo-lambda`: monolithic ORPO odds-ratio loss weight (0.0 disables ORPO).
    pub orpo_lambda: Option<f64>,
    /// `--kl-beta`: Schulman `k3` reverse-KL anchor weight against frozen NF4 base (0.0 disables).
    pub kl_beta: Option<f64>,
    /// `--dpo-beta`: reference-anchored DPO/RPO margin scale replacing ORPO log-odds (requires `--orpo-lambda > 0`).
    pub dpo_beta: Option<f64>,
    /// `--use-dora`: QDoRA (needs `--lora-dropout` in 0.05..=0.10).
    pub use_dora: bool,
    /// `--reward-hook`: RLVR reward hook (e.g. `cargo_build`); needs `--sft-receipt`.
    pub reward_hook: Option<String>,
    /// `--sft-receipt`: finished SFT run's `canary_receipt.json`.
    pub sft_receipt: Option<std::path::PathBuf>,
    /// `--lora-dropout`: dropout on the LoRA branch input.
    pub lora_dropout: Option<f64>,
    /// `--osft-unfreeze-rank-ratio`: OSFT consolidation applied when the adapter is merged.
    pub osft_unfreeze_rank_ratio: Option<f64>,
    /// `--qdora-seed-pass-rates`: three CANARY-03 pass rates (pp); a spread above 7.7 pp turns QDoRA on.
    pub qdora_seed_pass_rates_pp: Option<Vec<f64>>,
}
