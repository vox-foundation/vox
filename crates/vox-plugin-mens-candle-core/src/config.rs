//! Shared training run configuration for all Mens native trainers (`--backend`).
//!
//! Canonical home: previously forked between `vox-plugin-mens-candle-metal` and
//! `vox-plugin-mens-candle-cuda`, differing only in a `launch_argv` field the CUDA
//! copy had gained and Metal hadn't (plus doc-comment drift). Both plugins now
//! re-export this module instead of defining their own, so a future field never
//! has to be added twice. This is pure-data (serde structs, no candle/tokio deps).

/// Where trained artifacts are intended to run (planner gates + manifest hints).
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, Hash, Default, serde::Serialize, serde::Deserialize,
)]
#[serde(rename_all = "snake_case")]
pub enum TrainingDeploymentTarget {
    /// Workstation / server Mens stack (default).
    #[default]
    Workstation,
    /// Export-oriented profile for phone / edge inference (train off-device).
    MobileEdge,
}

impl TrainingDeploymentTarget {
    /// Stable wire / manifest label.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Workstation => "workstation",
            Self::MobileEdge => "mobile_edge",
        }
    }
}

/// Tokenization strategy for training pairs.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, Hash, Default, serde::Serialize, serde::Deserialize,
)]
#[serde(rename_all = "snake_case")]
pub enum MensTokenizerMode {
    /// [`vox_tensor::data::VoxTokenizer`] (Burn LoRA default; corpus-native).
    #[default]
    Vox,
    /// Hugging Face `tokenizer.json` (`--tokenizer hf`; required for `--backend qlora`).
    Hf,
}

/// Non-default optimizer lane reserved for explicit experiments.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, Hash, Default, serde::Serialize, serde::Deserialize,
)]
#[serde(rename_all = "snake_case")]
pub enum OptimizerExperimentMode {
    /// Stable default behavior.
    #[default]
    Off,
    /// Reserved experimental lane for MuonClip-style optimizer studies.
    MuonClipLike,
}

/// ContextFilter used to filter training pairs based on categories, difficulty, and ratings.
#[derive(Debug, Clone, PartialEq, Eq, Default, serde::Serialize, serde::Deserialize)]
pub struct ContextFilter {
    pub categories: Option<Vec<String>>,
    pub difficulty_min: Option<u8>,
    pub difficulty_max: Option<u8>,
    pub rating_min: Option<u8>,
}

/// Dynamic curriculum schedule for difficult-gated training.
#[derive(Debug, Clone, PartialEq, Default, serde::Serialize, serde::Deserialize)]
pub struct CurriculumSchedule {
    pub epoch_1_max_difficulty: Option<u8>,
    pub epoch_2_max_difficulty: Option<u8>,
    pub epoch_3_max_difficulty: Option<u8>,
    /// Sequential phase labels for documentation/telemetry (e.g. ["syntax", "logic"])
    pub curriculum_phases: Option<Vec<String>>,
}

fn default_user_no_think_switch() -> bool {
    true
}

fn is_zero_f64(v: &f64) -> bool {
    *v == 0.0
}

/// Dynamic ChatML separator configuration (registry-driven).
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct ChatmlConfig {
    pub im_start: String,
    pub im_end: String,
    pub role_system: String,
    pub role_user: String,
    pub role_assistant: String,
    /// Emit Qwen3.0's `" /no_think"` suffix on direct-answer user turns.
    /// Defaults to `true` for Qwen3.0 compatibility; disabled for Qwen3.5/3.8/Granite.
    #[serde(default = "default_user_no_think_switch")]
    pub user_no_think_switch: bool,
    /// Keep `QWEN_EMPTY_THINK` (`<think>\n\n</think>\n\n`) inside the supervised completion
    /// instead of the masked prompt prefix so open-assistant eval prompts (`<|im_start|>assistant\n`)
    /// learn to emit `<think>\n\n</think>\n\n` directly.
    #[serde(default)]
    pub supervise_empty_think: bool,
}

impl Default for ChatmlConfig {
    fn default() -> Self {
        Self {
            im_start: "<|im_start|>".to_string(),
            im_end: "<|im_end|>".to_string(),
            role_system: "system".to_string(),
            role_user: "user".to_string(),
            role_assistant: "assistant".to_string(),
            user_no_think_switch: true,
            supervise_empty_think: false,
        }
    }
}

/// Full configuration for one LoRA / QLoRA training run.
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct LoraTrainingConfig {
    pub base_model: Option<String>,
    /// Provenance: coarse family label for the upstream/base model lineage.
    pub base_model_family: Option<String>,
    /// Provenance: explicit upstream model id used as initialization source.
    pub upstream_model_id: Option<String>,
    /// Provenance: license class label (e.g. `apache-2.0`, `modified-mit`).
    pub license_class: Option<String>,
    /// Provenance: whether downstream artifact publication requires attribution.
    pub attribution_required: bool,
    pub base_model_paths: Option<(Vec<std::path::PathBuf>, std::path::PathBuf)>,
    pub tokenizer_path: Option<std::path::PathBuf>,
    pub train_file: Option<std::path::PathBuf>,
    pub rank: usize,
    pub alpha: f32,
    pub seq_len: usize,
    pub batch_size: usize,
    pub grad_accum: usize,
    pub resume_from: Option<std::path::PathBuf>,
    pub epochs: usize,
    pub learning_rate: f64,
    pub warmup_steps: usize,
    pub seed: u64,
    pub min_rating: u8,
    pub run_id: Option<String>,
    pub git_sha: Option<String>,
    pub device_profile: Option<String>,
    pub max_vram_fraction: Option<f32>,
    pub adapter_tag: Option<String>,
    pub context_filter: Option<ContextFilter>,
    pub validation_split_ratio: Option<f64>,
    pub tokenizer_mode: MensTokenizerMode,
    /// When false, sets qlora-rs `QuantizationConfig.double_quant` off (debug / ablation). Default: true.
    pub qlora_double_quant: bool,
    /// Set by `vox_populi::mens::tensor::lora_train::run_mens_training` from the execution plan.
    pub finetune_contract_digest: Option<String>,
    /// Candle QLoRA: fail preflight when middle projection keys are incomplete (`--qlora-require-full-proxy-stack`).
    pub qlora_require_full_proxy_stack: bool,
    /// Candle QLoRA: abort training when skip rate (skipped pairs / pair visits) exceeds this value in an epoch.
    pub qlora_max_skip_rate: Option<f32>,
    /// Candle QLoRA: reserved/deferred LM-head-only mode; current trainer rejects this and runs full graph only.
    pub qlora_lm_head_only: bool,
    /// Candle QLoRA: reserved/deferred partial-depth cap; current trainer rejects values below model depth.
    pub qlora_proxy_max_layers: Option<usize>,
    /// Candle QLoRA: next-token CE over the last **K** positions per JSONL row (default 64).
    pub qlora_ce_last_k: usize,
    /// Steps between mid-epoch checkpoints. None means only epoch-boundary checkpoints.
    pub checkpoint_every: Option<usize>,
    /// Ignore existing checkpoints and force a fresh run.
    pub force_restart: bool,
    /// Intended deployment surface for trained artifacts (planner gates + manifest).
    pub deployment_target: TrainingDeploymentTarget,
    /// Whether to use curriculum learning (epoch-gated difficulty sampling).
    pub curriculum: bool,
    /// Explicit schedule for curriculum difficulty ramp-up per epoch.
    pub curriculum_schedule: Option<CurriculumSchedule>,
    /// Experimental optimizer lane. Must stay `off` unless explicitly requested.
    pub optimizer_experiment_mode: OptimizerExperimentMode,
    /// Enable trajectory-aware sample weighting for agentic/tool traces.
    pub trajectory_weighting_enabled: bool,
    /// Multiplier for rows tagged as tool traces / trajectories.
    pub trajectory_tool_trace_boost: f32,
    /// Multiplier for rows tagged as failure/error trajectories.
    pub trajectory_failure_category_boost: f32,
    /// Optional minimum quality rating to apply quality boost.
    pub trajectory_quality_floor: Option<u8>,
    /// Multiplier for rows meeting `trajectory_quality_floor`.
    pub trajectory_quality_boost: f32,
    /// Require a real GPU execution path; fail if device selection falls back to CPU.
    pub require_gpu: bool,
    /// Allow automatic CPU fallback when `--device best` cannot initialize an accelerator.
    pub allow_cpu_fallback: bool,
    /// Dynamic ChatML separator configuration (registry-driven).
    pub chatml: ChatmlConfig,
    /// Optional dynamic hook for running code evaluations (e.g. "cargo_build")
    pub reward_hook: Option<String>,
    /// SFT-then-RLVR ordering: required (and checked) whenever `reward_hook` is set; the
    /// `canary_receipt.json` of the finished SFT run (`vox mens canary receipt`).
    pub sft_receipt: Option<std::path::PathBuf>,
    /// Process argv captured at training start — written to the manifest so a failed
    /// run can be relaunched with the exact same flags without operator memory.
    /// Mirrors `vox_populi::mens::LoraTrainingConfig::launch_argv` for wire compat.
    #[serde(default)]
    pub launch_argv: Vec<String>,
    /// Activation/gradient checkpointing: segment the transformer stack and
    /// recompute each segment's forward during backward so only ~1 segment's
    /// activations are retained at once. Trades ~1 extra forward for a much lower
    /// single-backward VRAM peak — required to train 3B QLoRA on a 16GB GPU.
    /// Default off (1.5B fits without it); segment count via `VOX_MENS_GC_SEGMENTS`.
    #[serde(default)]
    pub gradient_checkpointing: bool,
    /// Local run cap in seconds, measured from the start of the training loop (model load excluded);
    /// checked at optimizer-step boundaries.
    #[serde(default)]
    pub max_runtime_secs: Option<u64>,
    /// Provenance: content fingerprint of the resolved training data file, filled
    /// in by each backend right after loading `pairs` (never by the caller — hence
    /// `#[serde(default)]`). Compared against a resumed checkpoint's own
    /// fingerprint so `vox mens train` refuses to keep training an adapter on a
    /// dataset that isn't the one it was warmed up on (observed: a checkpoint
    /// from a 6,754-row mix silently resumed against an 883-row corpus).
    #[serde(default)]
    pub data_fingerprint: Option<String>,
    /// Exclude tied `lm_head` from trainable LoRA adapters to preserve base logits.
    #[serde(default)]
    pub lora_exclude_lm_head: bool,
    /// Enable rank-stabilized LoRA (`rsLoRA`: `alpha / sqrt(rank)` scaling).
    #[serde(default)]
    pub use_rslora: bool,
    /// Normalize backward loss by valid supervised tokens across each `grad_accum` window.
    #[serde(default)]
    pub token_normalized_grad_accum: bool,
    /// Pack multiple sequences into `seq_len` bins with block-diagonal causal masks and RoPE reset.
    #[serde(default)]
    pub sequence_packing: bool,
    /// Optional AdamW weight decay override (defaults to 0.01 when omitted).
    #[serde(default)]
    pub weight_decay: Option<f64>,
    /// Optional global gradient norm clipping threshold (defaults to `Some(1.0)` when omitted).
    #[serde(default)]
    pub max_grad_norm: Option<f64>,
    /// Odds-ratio preference optimization (ORPO) weight `lambda` (0.0 disables ORPO).
    #[serde(default)]
    pub orpo_lambda: f64,
    /// Nonnegative full-vocabulary chunked forward-KL anchor weight `beta` (`D_KL(pi_ref || pi_theta)`) against frozen NF4 base (`0.0` disables).
    #[serde(default, skip_serializing_if = "is_zero_f64")]
    pub kl_beta: f64,
    /// Reference-anchored DPO/RPO margin scale `beta` replacing ORPO log-odds when `> 0.0` (`0.0` uses ORPO).
    #[serde(default, skip_serializing_if = "is_zero_f64")]
    pub dpo_beta: f64,
    /// QDoRA: decompose each adapted weight into a trainable magnitude and a
    /// LoRA-updated direction (see [`crate::dora`]). Turn on when the
    /// `CANARY-03` 3-seed spread exceeds 7.7 pp ([`crate::dora::qdora_triggered`]).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub use_dora: bool,
    /// Dropout on the LoRA branch input (`0.0` = off). QDoRA requires 0.05..=0.10.
    #[serde(default, skip_serializing_if = "is_zero_f64")]
    pub lora_dropout: f64,
    /// OSFT dense-weight consolidation: trainable share of each target weight's
    /// rank (top `1 - ratio` singular directions frozen; see [`crate::osft`]).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub osft_unfreeze_rank_ratio: Option<f64>,
    /// `CANARY-03` calibration: challenger pass rates (percentage points) of the 3-seed canary
    /// run. When `use_dora` is unset and [`crate::dora::qdora_triggered`] fires on them,
    /// [`Self::apply_qdora_trigger`] switches the run to the QDoRA recipe.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub qdora_seed_pass_rates_pp: Option<Vec<f64>>,
}

impl LoraTrainingConfig {
    /// Explicit `warmup_steps`, else `ceil(0.03 * total_optimizer_steps)` (3% linear warmup).
    #[must_use]
    pub fn resolved_warmup_steps(&self, total_optimizer_steps: usize) -> usize {
        if self.warmup_steps > 0 {
            self.warmup_steps
        } else {
            total_optimizer_steps.saturating_mul(3).div_ceil(100)
        }
    }

    /// Apply the QDoRA recipe when the 3-seed calibration spread says 4-bit variance hurts
    /// (`qdora_triggered`). Never overrides an explicit `use_dora` / OSFT choice. Returns whether it fired.
    pub fn apply_qdora_trigger(&mut self) -> bool {
        let fire = !self.use_dora
            && self.osft_unfreeze_rank_ratio.is_none()
            && self
                .qdora_seed_pass_rates_pp
                .as_deref()
                .is_some_and(crate::dora::qdora_triggered);
        if fire {
            *self = std::mem::take(self).with_qdora_recipe();
        }
        fire
    }

    /// Validate smart-tuning regularization and preference hyperparameters before training.
    pub fn validate_smart_tuning(&self) -> anyhow::Result<()> {
        vox_eval::canary_ladder::require_sft_receipt_for_rlvr(
            self.reward_hook.as_deref(),
            self.sft_receipt.as_deref(),
        )
        .map_err(anyhow::Error::msg)?;
        if !self.orpo_lambda.is_finite() || self.orpo_lambda < 0.0 {
            anyhow::bail!(
                "orpo_lambda must be finite and >= 0.0 (got {})",
                self.orpo_lambda
            );
        }
        if !self.kl_beta.is_finite() || self.kl_beta < 0.0 {
            anyhow::bail!("kl_beta must be finite and >= 0.0 (got {})", self.kl_beta);
        }
        if !self.dpo_beta.is_finite() || self.dpo_beta < 0.0 {
            anyhow::bail!("dpo_beta must be finite and >= 0.0 (got {})", self.dpo_beta);
        }
        if self.dpo_beta > 0.0 && self.orpo_lambda <= 0.0 {
            anyhow::bail!(
                "dpo_beta > 0.0 ({}) requires orpo_lambda > 0.0 (got {}) so preference pairs are active",
                self.dpo_beta,
                self.orpo_lambda
            );
        }
        self.validate_qdora_osft()?;
        // Dropout masks differ between a checkpointed forward and its recompute.
        if self.lora_dropout > 0.0 && self.gradient_checkpointing {
            anyhow::bail!(
                "lora_dropout > 0 cannot be combined with gradient checkpointing (the recompute would draw a different mask)"
            );
        }
        Ok(())
    }

    /// Range checks for the QDoRA and OSFT options (no trainer-wiring check).
    pub fn validate_qdora_osft(&self) -> anyhow::Result<()> {
        use crate::dora::{QDORA_DROPOUT_MAX, QDORA_DROPOUT_MIN};
        if !self.lora_dropout.is_finite() || !(0.0..1.0).contains(&self.lora_dropout) {
            anyhow::bail!("lora_dropout must be in [0, 1) (got {})", self.lora_dropout);
        }
        if self.use_dora && !(QDORA_DROPOUT_MIN..=QDORA_DROPOUT_MAX).contains(&self.lora_dropout) {
            anyhow::bail!(
                "use_dora needs lora_dropout in [{QDORA_DROPOUT_MIN}, {QDORA_DROPOUT_MAX}] (got {})",
                self.lora_dropout
            );
        }
        if let Some(r) = self.osft_unfreeze_rank_ratio {
            if !(r > 0.0 && r <= 1.0) {
                anyhow::bail!("osft_unfreeze_rank_ratio must be in (0, 1] (got {r})");
            }
            if self.use_dora {
                anyhow::bail!("OSFT (dense consolidation) and use_dora (adapter) are exclusive");
            }
        }
        Ok(())
    }

    /// Apply the QDoRA recipe: rank 16, alpha 32, dropout 0.05, `use_dora`.
    #[must_use]
    pub fn with_qdora_recipe(mut self) -> Self {
        self.use_dora = true;
        self.rank = crate::dora::QDORA_RANK;
        self.alpha = 2.0 * crate::dora::QDORA_RANK as f32;
        self.lora_dropout = crate::dora::QDORA_DROPOUT_MIN;
        self
    }
}

impl Default for LoraTrainingConfig {
    fn default() -> Self {
        Self {
            base_model: None,
            base_model_family: None,
            upstream_model_id: None,
            license_class: None,
            attribution_required: false,
            base_model_paths: None,
            tokenizer_path: None,
            train_file: None,
            rank: 16,
            alpha: 32.0,
            seq_len: 256,
            batch_size: 4,
            grad_accum: 4,
            resume_from: None,
            epochs: 3,
            learning_rate: 2e-4,
            warmup_steps: 0,
            seed: 42,
            min_rating: 3,
            run_id: None,
            git_sha: None,
            device_profile: None,
            max_vram_fraction: None,
            adapter_tag: None,
            context_filter: None,
            validation_split_ratio: Some(0.05),
            tokenizer_mode: MensTokenizerMode::Hf,
            qlora_double_quant: true,
            finetune_contract_digest: None,
            qlora_require_full_proxy_stack: false,
            qlora_max_skip_rate: None,
            qlora_lm_head_only: false,
            qlora_proxy_max_layers: None,
            qlora_ce_last_k: 0,
            checkpoint_every: Some(500),
            force_restart: false,
            deployment_target: TrainingDeploymentTarget::default(),
            curriculum: false,
            curriculum_schedule: None,
            optimizer_experiment_mode: OptimizerExperimentMode::Off,
            trajectory_weighting_enabled: false,
            trajectory_tool_trace_boost: 1.1,
            trajectory_failure_category_boost: 1.15,
            trajectory_quality_floor: None,
            trajectory_quality_boost: 1.05,
            require_gpu: false,
            allow_cpu_fallback: true,
            chatml: ChatmlConfig::default(),
            reward_hook: None,
            sft_receipt: None,
            launch_argv: Vec::new(),
            gradient_checkpointing: false,
            max_runtime_secs: None,
            data_fingerprint: None,
            lora_exclude_lm_head: false,
            use_rslora: false,
            token_normalized_grad_accum: false,
            sequence_packing: false,
            weight_decay: None,
            max_grad_norm: None,
            orpo_lambda: 0.0,
            kl_beta: 0.0,
            dpo_beta: 0.0,
            use_dora: false,
            lora_dropout: 0.0,
            osft_unfreeze_rank_ratio: None,
            qdora_seed_pass_rates_pp: None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn deployment_target_as_str_is_stable() {
        assert_eq!(
            TrainingDeploymentTarget::Workstation.as_str(),
            "workstation"
        );
        assert_eq!(TrainingDeploymentTarget::MobileEdge.as_str(), "mobile_edge");
    }

    #[test]
    fn qdora_osft_options_validate_and_stay_off_the_default_wire() {
        let def = serde_json::to_value(LoraTrainingConfig::default()).unwrap();
        let obj = def.as_object().unwrap();
        for k in ["use_dora", "lora_dropout", "osft_unfreeze_rank_ratio"] {
            assert!(!obj.contains_key(k), "{k} must be omitted at default");
        }
        let q = LoraTrainingConfig::default().with_qdora_recipe();
        assert_eq!((q.rank, q.lora_dropout), (16, 0.05));
        assert!(q.validate_qdora_osft().is_ok());
        // The layer build applies DoRA + dropout now; only checkpointed dropout is refused.
        assert!(q.validate_smart_tuning().is_ok());
        let ckpt = LoraTrainingConfig {
            gradient_checkpointing: true,
            ..q.clone()
        };
        assert!(ckpt.validate_smart_tuning().is_err());
        let bad = LoraTrainingConfig {
            lora_dropout: 0.2,
            ..q.clone()
        };
        assert!(bad.validate_qdora_osft().is_err());
        let osft = LoraTrainingConfig {
            osft_unfreeze_rank_ratio: Some(0.25),
            ..Default::default()
        };
        assert!(osft.validate_qdora_osft().is_ok());
        let both = LoraTrainingConfig {
            osft_unfreeze_rank_ratio: Some(0.25),
            ..q
        };
        assert!(both.validate_qdora_osft().is_err());
        for r in [0.0, 1.5, f64::NAN] {
            let o = LoraTrainingConfig {
                osft_unfreeze_rank_ratio: Some(r),
                ..Default::default()
            };
            assert!(o.validate_qdora_osft().is_err());
        }
    }

    #[test]
    fn warmup_defaults_to_three_percent_of_optimizer_steps() {
        let cfg = LoraTrainingConfig::default();
        assert_eq!(cfg.warmup_steps, 0);
        assert_eq!(cfg.resolved_warmup_steps(1000), 30);
        assert_eq!(cfg.resolved_warmup_steps(101), 4);
        let explicit = LoraTrainingConfig {
            warmup_steps: 7,
            ..Default::default()
        };
        assert_eq!(explicit.resolved_warmup_steps(1000), 7);
    }

    #[test]
    fn rlvr_config_is_refused_without_a_completed_sft_receipt() {
        let mut cfg = LoraTrainingConfig {
            reward_hook: Some("cargo_build".to_string()),
            ..Default::default()
        };
        let err = cfg.validate_smart_tuning().unwrap_err();
        assert!(format!("{err:#}").contains("--sft-receipt"), "{err:#}");
        cfg.sft_receipt = Some(std::path::PathBuf::from("/nonexistent/canary_receipt.json"));
        assert!(cfg.validate_smart_tuning().is_err());
        cfg.reward_hook = None;
        assert!(cfg.validate_smart_tuning().is_ok());
    }

    #[test]
    fn qdora_trigger_switches_the_run_to_the_recipe_only_above_the_spread() {
        let mut wide = LoraTrainingConfig {
            qdora_seed_pass_rates_pp: Some(vec![40.0, 44.0, 47.9]),
            ..Default::default()
        };
        assert!(wide.apply_qdora_trigger());
        assert!(wide.use_dora && wide.rank == 16 && wide.lora_dropout == 0.05);
        assert!(wide.validate_smart_tuning().is_ok());
        let mut tight = LoraTrainingConfig {
            qdora_seed_pass_rates_pp: Some(vec![40.0, 44.0, 47.6]),
            ..Default::default()
        };
        assert!(!tight.apply_qdora_trigger() && !tight.use_dora);
        let mut osft = LoraTrainingConfig {
            qdora_seed_pass_rates_pp: Some(vec![10.0, 44.0, 70.0]),
            osft_unfreeze_rank_ratio: Some(0.25),
            ..Default::default()
        };
        assert!(
            !osft.apply_qdora_trigger(),
            "an explicit OSFT choice is never overridden"
        );
    }

    #[test]
    fn gradient_checkpointing_defaults_off() {
        assert!(!LoraTrainingConfig::default().gradient_checkpointing);
    }

    #[test]
    fn launch_argv_defaults_empty() {
        assert!(LoraTrainingConfig::default().launch_argv.is_empty());
    }

    #[test]
    fn max_runtime_secs_round_trips_and_defaults_none() {
        let mut cfg = LoraTrainingConfig::default();
        assert_eq!(cfg.max_runtime_secs, None);
        cfg.max_runtime_secs = Some(5);
        let json = serde_json::to_string(&cfg).expect("serialize");
        let parsed: LoraTrainingConfig = serde_json::from_str(&json).expect("deserialize");
        assert_eq!(parsed.max_runtime_secs, Some(5));

        let mut raw: serde_json::Value = serde_json::from_str(&json).expect("value");
        raw.as_object_mut()
            .expect("object")
            .remove("max_runtime_secs");
        let omitted: LoraTrainingConfig = serde_json::from_value(raw).expect("omitted default");
        assert_eq!(omitted.max_runtime_secs, None);
    }

    #[test]
    fn smart_tuning_betas_validate_and_preserve_default_json_schema() {
        let cfg_default = LoraTrainingConfig::default();
        assert_eq!(cfg_default.kl_beta, 0.0);
        assert_eq!(cfg_default.dpo_beta, 0.0);
        assert!(cfg_default.validate_smart_tuning().is_ok());

        let json_default = serde_json::to_value(&cfg_default).expect("serialize default");
        let obj = json_default.as_object().expect("object");
        assert!(
            !obj.contains_key("kl_beta") && !obj.contains_key("dpo_beta"),
            "zero default kl_beta/dpo_beta must be omitted from JSON wire schema"
        );

        let mut cfg_active = LoraTrainingConfig {
            kl_beta: 0.05,
            dpo_beta: 0.1,
            orpo_lambda: 0.25,
            ..Default::default()
        };
        assert!(cfg_active.validate_smart_tuning().is_ok());
        let json_active = serde_json::to_string(&cfg_active).expect("serialize active");
        let parsed: LoraTrainingConfig = serde_json::from_str(&json_active).expect("round-trip");
        assert!((parsed.kl_beta - 0.05).abs() < 1e-12);
        assert!((parsed.dpo_beta - 0.1).abs() < 1e-12);

        // dpo_beta > 0 without positive orpo_lambda must fail validation instead of silently no-oping
        cfg_active.orpo_lambda = 0.0;
        assert!(cfg_active.validate_smart_tuning().is_err());

        for bad in [-0.01, f64::NAN, f64::INFINITY] {
            let bad_kl = LoraTrainingConfig {
                kl_beta: bad,
                ..Default::default()
            };
            assert!(bad_kl.validate_smart_tuning().is_err());
            let bad_dpo = LoraTrainingConfig {
                dpo_beta: bad,
                orpo_lambda: 0.25,
                ..Default::default()
            };
            assert!(bad_dpo.validate_smart_tuning().is_err());
        }
    }
}
