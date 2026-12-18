//! GPU-enabled training path (`vox mens train` with `gpu` feature).

use anyhow::Result;
use std::path::PathBuf;

#[allow(clippy::too_many_arguments)]
pub(super) async fn run_gpu_training(
    train_backend: vox_populi::mens::PopuliTrainBackend,
    mut model: Option<String>,
    device: String,
    data_dir: PathBuf,
    output_dir: PathBuf,
    resume: Option<PathBuf>,
    mut preset: Option<String>,
    size_pick: Option<vox_populi::mens::tensor::size_select::SizePick>,
    device_profile: vox_populi::mens::DeviceProfile,
    cli_overrides: vox_populi::mens::CliOverrides,
    gpu_info: vox_populi::mens::GpuInfo,
    device_kind: vox_populi::mens::DeviceKind,
    min_rating: Option<u8>,
    deployment_target: vox_populi::mens::TrainingDeploymentTarget,
    tokenizer_mode: vox_populi::mens::MensTokenizerMode,
    qlora_no_double_quant: bool,
    qlora_require_full_proxy_stack: bool,
    qlora_max_skip_rate: Option<f32>,
    qlora_lm_head_only: bool,
    qlora_proxy_max_layers: Option<usize>,
    qlora_ce_last_k: usize,
    checkpoint_every: Option<usize>,
    force_restart: bool,
    curriculum: bool,
    optimizer_experiment_mode: vox_populi::mens::OptimizerExperimentMode,
    require_gpu: bool,
    allow_cpu_fallback: bool,
    base_model_family: Option<String>,
    upstream_model_id: Option<String>,
    license_class: Option<String>,
    attribution_required: bool,
    trajectory_weighting_enabled: bool,
    trajectory_tool_trace_boost: f32,
    trajectory_failure_category_boost: f32,
    trajectory_quality_floor: Option<u8>,
    trajectory_quality_boost: f32,
    vram_limit_fraction: Option<f32>,
    adapter_tag: Option<String>,
    context_filter: Option<vox_populi::mens::tensor::training_config::ContextFilter>,
    validation_split_ratio: Option<f64>,
    seed: u64,
    curriculum_schedule: Option<vox_populi::mens::tensor::training_config::CurriculumSchedule>,
    chatml: vox_populi::mens::tensor::training_config::ChatmlConfig,
    mix_config: Option<PathBuf>,
    opts: super::TrainRunOpts,
) -> Result<Option<vox_populi::mens::tensor::size_select::SizePick>> {
    use owo_colors::OwoColorize;
    use vox_corpus::training::preflight::check_heldout_contamination;
    use vox_populi::mens::tensor::spoke_base_resolver::floor_notes;

    let workspace_root = vox_corpus::training::contract::find_workspace_root();
    let skip_mix = vox_corpus::training::mix_prepare::corpus_mix_skip_from_env();
    if skip_mix {
        eprintln!(
            "  {} Skipping corpus mix (`VOX_TRAIN_SKIP_CORPUS_MIX`); using train file under data-dir",
            "⏭".cyan()
        );
    }
    let mix_path = mix_config.unwrap_or_else(|| {
        vox_corpus::training::mix_prepare::resolve_mix_config_path(workspace_root.as_deref())
    });
    if !skip_mix
        && mix_path.is_file()
        && vox_corpus::training::mix_prepare::is_canonical_data_dir(
            workspace_root.as_deref(),
            &data_dir,
        )
    {
        eprintln!(
            "  {} Running corpus mix to refresh training data...",
            "🔄".cyan()
        );
    }
    let contract_override =
        vox_corpus::training::mix_prepare::refresh_train_contract_override_from_mix(
            workspace_root.as_deref(),
            &data_dir,
            skip_mix,
            Some(&mix_path),
        )?;

    let resolved = vox_corpus::training::preflight::validate_train_preflight(
        &data_dir,
        contract_override.as_deref(),
        workspace_root.as_deref(),
    )?;
    tracing::debug!(path = %resolved.path.display(), source = ?resolved.source, "Preflight resolved train input");
    crate::commands::corpus::build_spoke_dataset::verify_spoke_dataset_mix(&resolved.path)?;
    let heldout = check_heldout_contamination(&resolved.path, workspace_root.as_deref())?;
    eprintln!("  {} held-out check: {heldout}", "ℹ".cyan());

    // One re-read right before the download (D-05); the post-download `plan_for`
    // refusal below remains the backstop. An explicit `--preset` still wins.
    // The final pick goes back to the caller for the adapter card (CR-03).
    let mut final_pick = None;
    let mut reading = None;
    if let Some(pick) = size_pick {
        let (pick, live) =
            super::run_train::recheck_size_pick(pick, workspace_root.as_deref(), device_kind)?;
        reading = live;
        adopt_size_pick(&pick, &mut model, &mut preset);
        // The profile's size-ladder floors read VOX_BASE_MODEL (set by run_train).
        // SAFETY: CLI process; set before any training thread starts.
        #[allow(unsafe_code)]
        if let Some(m) = &model {
            unsafe { std::env::set_var("VOX_BASE_MODEL", m) };
        }
        final_pick = Some(pick);
    }

    // The old VRAM-tiered `auto_preset` lookup that used to pick `final_preset`
    // here was deleted (Task 8: it had no 27B rung and silently handed a 27B
    // model the 14B preset). Leaving `final_preset` unset for CUDA with no
    // explicit `--preset` is not a behavior change: `resolve_effective_profile`
    // already resolves an omitted CUDA preset to `DEFAULT_PRESET` ("4080")
    // regardless, so this was only ever a cosmetic early log line naming a
    // preset resolve_effective_profile would then independently reproduce.
    let final_preset = preset.clone();
    if final_preset.is_none() && device.to_lowercase() == "cuda" {
        eprintln!(
            "  {} {}",
            "⚙".cyan(),
            vox_populi::mens::tensor::vram_autodetect::vram_summary(true)
        );
    }

    // Captured before `cli_overrides` is moved into `resolve_effective_profile`
    // below: Step 4's "no sizing flags" case for the real `sweep`-based
    // auto-sizing default (see `auto_size_from_model_dir` further down) —
    // neither `--batch-size` nor `--seq-len` (nor a domain profile pin, which
    // also fills these fields) was supplied.
    let no_explicit_sizing = cli_overrides.seq_len.is_none() && cli_overrides.batch_size.is_none();
    let explicit_warmup = cli_overrides.warmup;

    let profile = vox_populi::mens::resolve_effective_profile(
        final_preset.as_deref(),
        device_profile,
        resolved.sample_count,
        cli_overrides,
    )?;
    let rank = profile.rank;
    let alpha = profile.alpha;
    let mut seq_len = profile.seq_len;
    if matches!(
        train_backend,
        vox_populi::mens::PopuliTrainBackend::CandleQlora
    ) {
        let k = qlora_ce_last_k;
        if k > 64 {
            anyhow::bail!("--qlora-ce-last-k must be at most 64 (got {k})");
        }
        if k > seq_len {
            anyhow::bail!(
                "--qlora-ce-last-k ({k}) cannot exceed effective sequence length ({seq_len})"
            );
        }
    }
    let mut batch_size = profile.batch_size;
    let grad_accum = profile.grad_accum;
    let epochs = profile.epochs;
    let warmup = effective_warmup_steps(explicit_warmup);
    let lr = profile.lr;
    if !trajectory_tool_trace_boost.is_finite() || trajectory_tool_trace_boost < 0.0 {
        anyhow::bail!(
            "--trajectory-tool-trace-boost must be finite and non-negative (got {trajectory_tool_trace_boost})"
        );
    }
    if !trajectory_failure_category_boost.is_finite() || trajectory_failure_category_boost < 0.0 {
        anyhow::bail!(
            "--trajectory-failure-category-boost must be finite and non-negative (got {trajectory_failure_category_boost})"
        );
    }
    if !trajectory_quality_boost.is_finite() || trajectory_quality_boost < 0.0 {
        anyhow::bail!(
            "--trajectory-quality-boost must be finite and non-negative (got {trajectory_quality_boost})"
        );
    }
    if let Some(q) = trajectory_quality_floor
        && !(1..=5).contains(&q)
    {
        anyhow::bail!("--trajectory-quality-floor must be between 1 and 5 (got {q})");
    }

    // Computed here (rather than after download, where it used to live) so the
    // auto-sizing sweep below — which needs a `CalKey` including this flag —
    // can use the same value the final `LoraTrainingConfig` uses.
    let gc_explicit = std::env::var("VOX_MENS_GRADIENT_CHECKPOINTING")
        .ok()
        .map(|v| v == "1" || v.eq_ignore_ascii_case("true"))
        .unwrap_or(false);
    let gradient_checkpointing =
        wants_gradient_checkpointing(gc_explicit, model.as_deref(), device_kind);
    if gradient_checkpointing {
        tracing::info!(
            explicit = gc_explicit,
            "activation/gradient checkpointing ENABLED for this run"
        );
    }

    // Resolve license_class from the base's `gpu-specs.yaml` `train_bases` entry;
    // `--license-class` (already collected as `license_class` above) is an
    // override, not the only source. Hard error (never a silent apache-2.0
    // fallback) when neither the base nor an override provides one.
    let (license_class, attribution_required) =
        vox_populi::mens::tensor::spoke_base_resolver::resolve_license_class(
            workspace_root.as_deref(),
            model.as_deref(),
            license_class,
        )
        .map(|(lic, attr)| (Some(lic), attr || attribution_required))?;
    if let Some(id) = model.as_deref() {
        for note in floor_notes(workspace_root.as_deref(), id)? {
            eprintln!("  {} base {id}: {note}", "ℹ".cyan());
        }
    }

    if opts.plan_only {
        let plan = super::plan_only::TrainPlan::new(
            model.as_deref(),
            final_pick.as_ref(),
            reading.or_else(|| super::run_train::live_free_memory(device_kind)),
            &device,
            preset.as_deref(),
            &profile,
            &resolved,
            license_class.clone(),
            workspace_root.as_deref(),
            heldout,
        )?;
        println!("{}", plan.render(opts.json));
        return Ok(final_pick);
    }

    refuse_resume_onto_another_base(
        resume.as_deref().unwrap_or(&output_dir),
        model.as_deref(),
        force_restart,
    )?;

    let mut base_model_paths = None::<(Vec<std::path::PathBuf>, std::path::PathBuf)>;
    let mut tokenizer_path = None::<std::path::PathBuf>;
    if let Some(ref repo_id) = model {
        eprintln!(
            "  {} Downloading base model from Hugging Face: {}",
            "📥".cyan(),
            repo_id
        );
        let files = vox_populi::mens::hub::download_model_blocking(repo_id).map_err(|e| {
            anyhow::anyhow!(
                "HF download failed for `{repo_id}` ({e}). \
                 Set HF token env vars if this is a gated repo and retry."
            )
        })?;
        if !files.is_safetensors() {
            anyhow::bail!(
                "HF model `{repo_id}` has no safetensors; QLoRA requires safetensors base weights."
            );
        }
        base_model_paths = Some((files.weights.clone(), files.config.clone()));
        tokenizer_path = files.tokenizer.clone();
        eprintln!("  {} Cached at {}", "✓".green(), files.cache_dir.display());

        // Step 4: now that the model is on disk, a real `ModelShape` exists,
        // so the live `sweep`/`plan_for` entry point (the same one
        // `vox mens probe --sweep` calls) can measure this run against this
        // host's real memory budget — not the Qwen-family/generic ladder's
        // params_b-based estimate.
        //
        // Two genuinely different cases, NOT one (fix round 2's CRITICAL
        // fix): `no_explicit_sizing` only controls WHICH measurement runs —
        // it must never control WHETHER one runs. The refusal below applies
        // in both branches identically, via the shared `apply_auto_size_
        // outcome`; an explicitly-sized run (`--seq-len`/`--batch-size`, or
        // a domain-profile pin) is arguably the higher-risk case, since a
        // user who hand-picked a size is exactly the person most likely to
        // have picked one too large — the old `train_arm.rs::budget_gate`
        // this replaces had NO such precondition and ran unconditionally.
        let auto_size_outcome = if no_explicit_sizing {
            // No explicit sizing: find the largest batch size that fits.
            auto_size_from_model_dir(
                &files.cache_dir,
                seq_len as u64,
                gradient_checkpointing,
                vram_limit_fraction,
            )
        } else {
            // Explicit sizing: the shape is already chosen — verify it
            // fits rather than searching for a different one. `plan_for`
            // reports on a request, it doesn't choose one (see its own doc
            // comment in memory_model.rs), which is exactly the primitive
            // for "does this already-picked size fit".
            verify_request_from_model_dir(
                &files.cache_dir,
                batch_size as u64,
                seq_len as u64,
                gradient_checkpointing,
                vram_limit_fraction,
            )
        };
        let mut calibrated_vram_checked = false;
        match auto_size_outcome {
            Ok(outcome) => {
                match apply_auto_size_outcome(
                    outcome,
                    super::run_train::force_train_env(),
                    batch_size,
                    seq_len,
                )? {
                    SizingDecision::Sized {
                        batch_size: b,
                        seq_len: s,
                    } => {
                        calibrated_vram_checked = true;
                        if no_explicit_sizing {
                            eprintln!(
                                "  {} Auto-sized via sweep: batch_size {} → {} at seq_len {} \
                             (largest shape that fits this host's real memory budget).",
                                "📐".cyan(),
                                batch_size,
                                b,
                                s
                            );
                        } else {
                            eprintln!(
                                "  {} VRAM check: batch_size={b}, seq_len={s} fits this host's \
                             measured budget.",
                                "✓".green()
                            );
                        }
                        batch_size = b;
                        seq_len = s;
                    }
                    SizingDecision::NoMeasurement { reason, .. } => {
                        // No calibration row for this lane — there is no
                        // measured basis to accept or refuse this config, so
                        // this is NOT the same as a measured refusal below.
                        eprintln!(
                            "  {} VRAM check unavailable ({reason}); proceeding with \
                         batch_size={batch_size}, seq_len={seq_len} UNVERIFIED. This lane is \
                         uncalibrated, so nothing here has confirmed this config fits — measure \
                         it with `vox mens probe --measure`.",
                            "⚠".yellow()
                        );
                    }
                    SizingDecision::ForcedPastRefusal { reason, .. } => {
                        calibrated_vram_checked = true;
                        // The lane IS calibrated and plan_for/sweep measured a
                        // refusal, but the operator explicitly overrode it.
                        eprintln!(
                            "  {} VOX_MENS_FORCE_TRAIN=1 — proceeding despite a measured VRAM \
                         refusal: {reason}",
                            "⚠".yellow()
                        );
                    }
                }
            }
            Err(e) => {
                // Could not even attempt a measurement (accelerator probe
                // failed, ModelShape unreadable, ...) — same "no basis to
                // refuse" bucket as NoMeasurement above, not a measured
                // refusal.
                eprintln!(
                    "  {} VRAM check unavailable ({e}); proceeding with batch_size={batch_size}, \
                     seq_len={seq_len} UNVERIFIED.",
                    "⚠".yellow()
                );
            }
        }

        if let Ok(arch) = vox_populi::mens::tensor::hf_load::detect_hf_architecture(&files.config) {
            // `HfArchitecture::Qwen35` is the generic stacked-causal-LM bucket
            // (Qwen2/3/3.5, Llama, Mistral) — printing it made dense Qwen3 read
            // as Qwen3.5. Show the checkpoint's own model_type and attention mix.
            let label =
                match vox_populi::mens::tensor::hf_load::HfTransformerLayout::from_config_path(
                    &files.config,
                ) {
                    Ok(l) => {
                        let linear = l
                            .layer_types
                            .iter()
                            .filter(|t| t.as_str() == "linear_attention")
                            .count();
                        format!(
                            "{} ({} layers, {} full-attention, {linear} linear-attention)",
                            l.model_type,
                            l.num_hidden_layers,
                            l.layer_types.len() - linear
                        )
                    }
                    Err(_) => format!("{arch:?}"),
                };
            eprintln!("  {} Architecture: {label}", "📐".cyan());
            let cfg = vox_populi::mens::tensor::hf_load::config_dims_for_architecture(
                &files.config,
                arch,
            )
            .map_err(|e| anyhow::anyhow!("HF config: {}", e))?;
            let tokenizer_src = tokenizer_path
                .as_ref()
                .map(|p| p.display().to_string())
                .unwrap_or_else(|| "Vox (built-in)".to_string());
            eprintln!("  {} Tokenizer: {}", "🔤".cyan(), tokenizer_src);
            let est_mb = if matches!(
                train_backend,
                vox_populi::mens::PopuliTrainBackend::CandleQlora
            ) {
                // `seq_len` here (not `profile.*`) so this estimate reflects the
                // post-sweep sizing when auto-sizing ran above.
                vox_populi::mens::estimate_training_vram_mb_qlora(
                    cfg.n_embd,
                    cfg.n_head,
                    cfg.n_layer,
                    cfg.vocab_size,
                    seq_len,
                    gradient_checkpointing,
                )
            } else {
                vox_populi::mens::estimate_training_vram_mb(
                    cfg.n_embd,
                    cfg.n_head,
                    cfg.n_layer,
                    cfg.vocab_size,
                    batch_size,
                    seq_len,
                )
            };
            // Legacy Metal safety fallback applies ONLY when `memory_model::plan_for` / `sweep`
            // did not evaluate a calibrated row (`NoMeasurement` or probe error). Once
            // `(CandleMetal, true)` is calibrated in `memory-model.v1.yaml`, `plan_for`/`sweep`
            // is authoritative and the uncalibrated heuristic must not override it.
            let metal = device_kind == vox_populi::mens::DeviceKind::Metal
                || (device_kind == vox_populi::mens::DeviceKind::Best && cfg!(target_os = "macos"));
            if metal
                && !calibrated_vram_checked
                && let Some(free) = super::run_train::live_free_memory(device_kind)
                && est_mb > free.mb
                && !super::run_train::force_train_env()
            {
                anyhow::bail!(
                    "estimated peak {est_mb} MB (every row at --seq-len {seq_len}, gradient \
                     checkpointing {gradient_checkpointing}) exceeds {} MB free ({}); lower \
                     --seq-len or free memory, or set VOX_MENS_FORCE_TRAIN=1 to try anyway",
                    free.mb,
                    free.source
                );
            }
            if !calibrated_vram_checked {
                if gpu_info.vram_mb > 0 && est_mb as f64 > gpu_info.vram_mb as f64 * 0.85 {
                    eprintln!(
                        "  {} VRAM risk: est. {} MB > 85% of {} MB. Try --batch-size 2 --seq-len 256 or VOX_TRAIN_PROFILE=safe",
                        "⚠".yellow(),
                        est_mb,
                        gpu_info.vram_mb
                    );
                } else if gpu_info.vram_mb > 0 {
                    eprintln!(
                        "  {} VRAM: est. ~{} MB / {} MB available",
                        "✓".green(),
                        est_mb,
                        gpu_info.vram_mb
                    );
                }
            }
        }
    } else {
        // No `--model` was passed (e.g. `--resume <checkpoint>` alone), so
        // no base model is downloaded and no `ModelShape` exists — the
        // `sweep`/`plan_for` VRAM check above never runs. This is the same
        // "no basis to refuse" bucket as `NoMeasurement`, not a measured
        // pass: say so explicitly rather than silently skipping the check
        // with no message at all.
        eprintln!(
            "  {} VRAM check skipped: no --model was given, so no on-disk model shape exists to \
             measure against. Proceeding with batch_size={batch_size}, seq_len={seq_len} \
             UNVERIFIED.",
            "⚠".yellow()
        );
    }

    let train_file_path =
        vox_corpus::training::mix_prepare::recover_train_input_path_after_prefetch(
            workspace_root.as_deref(),
            &data_dir,
            &mix_path,
            skip_mix,
            &resolved.path,
        )?;
    if train_file_path != resolved.path {
        check_heldout_contamination(&train_file_path, workspace_root.as_deref())?;
    }

    let run_id = vox_corpus::training::timestamp_string();
    let git_sha = option_env!("VOX_GIT_HASH").unwrap_or("unknown").to_string();
    let device_profile_str = if device_kind == vox_populi::mens::DeviceKind::Cpu {
        "cpu".to_string()
    } else {
        gpu_info.model_name.clone()
    };

    let config = vox_populi::mens::LoraTrainingConfig {
        base_model: model,
        base_model_family,
        upstream_model_id,
        license_class,
        attribution_required,
        base_model_paths,
        tokenizer_path,
        train_file: Some(train_file_path),
        rank,
        alpha,
        seq_len,
        batch_size,
        grad_accum,
        resume_from: resume,
        epochs,
        learning_rate: lr,
        warmup_steps: warmup,
        seed,
        min_rating: min_rating.unwrap_or(3),
        run_id: Some(run_id),
        git_sha: Some(git_sha),
        device_profile: Some(device_profile_str.clone()),
        max_vram_fraction: vram_limit_fraction,
        adapter_tag,
        context_filter,
        validation_split_ratio,
        tokenizer_mode,
        qlora_double_quant: !qlora_no_double_quant,
        finetune_contract_digest: None,
        qlora_require_full_proxy_stack,
        qlora_max_skip_rate,
        qlora_lm_head_only,
        qlora_proxy_max_layers,
        qlora_ce_last_k,
        checkpoint_every: checkpoint_every.or(Some(500)),
        force_restart,
        deployment_target,
        curriculum,
        optimizer_experiment_mode,
        trajectory_weighting_enabled,
        trajectory_tool_trace_boost,
        trajectory_failure_category_boost,
        trajectory_quality_floor,
        trajectory_quality_boost,
        require_gpu,
        allow_cpu_fallback,
        curriculum_schedule,
        chatml,
        reward_hook: opts.reward_hook.clone(),
        sft_receipt: opts.sft_receipt.clone(),
        launch_argv: std::env::args().collect(),
        gradient_checkpointing,
        max_runtime_secs: opts.max_runtime_secs,
        lora_exclude_lm_head: opts.lora_exclude_lm_head,
        use_rslora: opts.use_rslora,
        token_normalized_grad_accum: opts.token_normalized_grad_accum,
        sequence_packing: opts.sequence_packing,
        weight_decay: opts.weight_decay,
        max_grad_norm: opts.max_grad_norm,
        orpo_lambda: opts.orpo_lambda.unwrap_or(0.0),
        kl_beta: opts.kl_beta.unwrap_or(0.0),
        dpo_beta: opts.dpo_beta.unwrap_or(0.0),
        use_dora: opts.use_dora,
        lora_dropout: opts.lora_dropout.unwrap_or(0.0),
        osft_unfreeze_rank_ratio: opts.osft_unfreeze_rank_ratio,
        qdora_seed_pass_rates_pp: opts.qdora_seed_pass_rates_pp.clone(),
    };
    config.validate_smart_tuning()?;
    let model_name_for_stats = config
        .base_model
        .clone()
        .unwrap_or_else(|| "scratch".to_string());
    let preset_for_stats = preset.clone().unwrap_or_else(|| "unknown".to_string());

    let system_prompt = resolve_training_system_prompt(opts.system_prompt_path.as_deref());

    let summary = vox_populi::mens::run_mens_training(
        train_backend,
        &data_dir,
        Some(&output_dir),
        &config,
        device_kind,
        &system_prompt,
    )?;

    if let Ok(db) = vox_db::VoxDb::connect_default().await {
        let _ = db
            .local_log_train_run(
                &device_profile_str,
                &model_name_for_stats,
                &preset_for_stats,
                summary.wall_secs,
                summary.total_steps as i64,
                summary.total_tokens as i64,
                Some(summary.ms_per_step),
            )
            .await;
    }

    Ok(final_pick)
}

/// Resolve the system prompt from an optional domain-profile path, falling back
/// to the default corpus system prompt when unset or unreadable/empty.
/// Warmup handed to the trainer: the user's `--warmup`, else `0` (unset), which the trainer resolves to
/// `ceil(0.03 * total_steps)` (`TrainingConfig::resolved_warmup_steps`) instead of a preset constant.
fn effective_warmup_steps(explicit: Option<usize>) -> usize {
    explicit.unwrap_or(0)
}

fn resolve_training_system_prompt(system_prompt_path: Option<&std::path::Path>) -> String {
    if let Some(path) = system_prompt_path
        && path.is_file()
        && let Ok(raw) = std::fs::read_to_string(path)
    {
        let trimmed = raw.trim();
        if !trimmed.is_empty() {
            return trimmed.to_string();
        }
    }
    vox_corpus::training::generate_training_system_prompt()
}

/// The resume base invariant, checked before the base download and memory
/// estimate: a checkpoint in `checkpoint_root` trained on another base would be
/// refused by the trainer anyway (`apply_checkpoint_resume`), after both.
fn refuse_resume_onto_another_base(
    checkpoint_root: &std::path::Path,
    base: Option<&str>,
    force_restart: bool,
) -> Result<()> {
    if force_restart {
        return Ok(());
    }
    let path =
        checkpoint_root.join(vox_populi::mens::tensor::checkpoint_state::CHECKPOINT_FILENAME);
    let Ok(raw) = std::fs::read_to_string(&path) else {
        return Ok(());
    };
    let state: serde_json::Value = serde_json::from_str(&raw)
        .map_err(|e| anyhow::anyhow!("{} is not valid JSON: {e}", path.display()))?;
    let Some(was) = state.get("base_model").and_then(|v| v.as_str()) else {
        return Ok(()); // predates the recorded base; the trainer warns
    };
    if base == Some(was) {
        return Ok(());
    }
    let now = base.unwrap_or("(none)");
    anyhow::bail!(
        "Checkpoint in {} was trained on base {was}, but this run's base is {now}. \
         Resuming would attach that adapter to a different base model. Pass --model {was} \
         to keep training it, or --force-restart to discard the checkpoint and start fresh \
         on {now}.",
        checkpoint_root.display()
    )
}

/// Activation/gradient checkpointing policy. An explicit
/// `VOX_MENS_GRADIENT_CHECKPOINTING` always wins; otherwise on for ~3B+ models,
/// which OOM the single-backward peak on a 16 GB GPU without it, and always on
/// Metal, where an eager 0.6B row already needs ~41 GB at 512 tokens (320 S2).
fn wants_gradient_checkpointing(
    explicit: bool,
    model: Option<&str>,
    device_kind: vox_populi::mens::DeviceKind,
) -> bool {
    use vox_populi::mens::DeviceKind;
    explicit
        || device_kind == DeviceKind::Metal
        || (device_kind == DeviceKind::Best && cfg!(target_os = "macos"))
        || model
            .and_then(vox_populi::mens::tensor::memory_budget::params_b_from_model_hint)
            .is_some_and(|b| b >= 2.9)
}

/// Point the run at a re-checked size pick (D-05): its pin becomes the model
/// (and `VOX_BASE_MODEL`), and its preset fills an unset `--preset`; an explicit
/// `--preset` still wins.
fn adopt_size_pick(
    pick: &vox_populi::mens::tensor::size_select::SizePick,
    model: &mut Option<String>,
    preset: &mut Option<String>,
) {
    *model = Some(pick.rung.hf_id.clone());
    if preset.is_none() {
        *preset = Some(pick.rung.preset.to_string());
    }
}

/// Outcome of attempting to auto-size against the real per-host memory
/// model. Distinguishes two genuinely different cases the caller must NOT
/// treat the same way:
///
/// - [`Self::NoMeasurement`]: the lane has no calibration row (e.g.
///   `candle-metal` today) or the attempt could not even be made (no
///   accelerator budget, unreadable `ModelShape`, ...). There is no
///   measured basis to accept or refuse this config — warn and fall back.
/// - [`Self::Refused`]: the lane IS calibrated and `plan_for` measured that
///   this config does not fit, even at the smallest batch size. This is a
///   REAL, measured refusal, not an absence of data.
///
/// Flattening both into one warn-and-proceed branch was a real regression
/// (fix round 1 of Task 8): it silently dropped the old `train_arm.rs`
/// `budget_gate`'s refusal-with-`VOX_MENS_FORCE_TRAIN`-override contract for
/// the (now much more common) case of a calibrated lane whose measured
/// prediction genuinely exceeds the usable budget.
#[derive(Debug)]
enum AutoSizeOutcome {
    Sized(vox_populi::mens::tensor::memory_model::Request),
    NoMeasurement(String),
    Refused(String),
}

/// Resolve this host's `(DeviceBudget, Lane)` from the real accelerator
/// (`accel_budget::query_accel_budget`) rather than trusting the CLI's
/// `--device` intent, since that can be `Best`. Shared by both the
/// auto-sizing (`sweep`) and explicit-sizing (`plan_for`) verification
/// paths below, so they can never disagree about what "this host's real
/// budget" is. `None` means no basis to measure anything (e.g. no
/// accelerator detected) — the caller's own outcome type carries that as
/// `NoMeasurement`, not an `Err`.
///
/// `vram_limit_fraction` (I1 fix) is the CLI's `--vram-limit-fraction` /
/// `--background`-implied value — it MUST land in `operator_fraction` here
/// so it actually composes with `SAFETY_FRACTION` (see `memory_model::
/// usable_bytes`); before this fix it was hardcoded to `None` and the flag
/// had zero effect on sizing or refusal.
fn accel_budget_and_lane(
    vram_limit_fraction: Option<f32>,
) -> Option<(
    vox_populi::mens::tensor::memory_model::DeviceBudget,
    vox_populi::mens::tensor::memory_model::Lane,
)> {
    use vox_populi::mens::tensor::accel_budget::{BudgetSource, query_accel_budget};
    use vox_populi::mens::tensor::memory_model::{DeviceBudget, Lane};

    let accel = query_accel_budget()?;
    let lane = match accel.source {
        BudgetSource::Metal => Lane::CandleMetal,
        BudgetSource::Cuda => Lane::CandleCuda,
    };
    Some((
        DeviceBudget {
            working_set_bytes: accel.working_set_bytes,
            operator_fraction: vram_limit_fraction.map(f64::from),
        },
        lane,
    ))
}

/// `vox mens train`'s no-sizing-flags default (Step 4): the largest batch
/// size that fits this host's REAL memory budget for the model now sitting
/// at `model_dir`, via the same `memory_model::sweep`/`plan_for` entry point
/// `vox mens probe --sweep` calls — not a second, parallel sizing algorithm.
/// Returns `Ok(AutoSizeOutcome::NoMeasurement(_))` — never an `Err` — for an
/// uncalibrated lane or an unattemptable measurement, so the caller can fall
/// back to preset sizing without treating that the same as a measured
/// refusal (see [`AutoSizeOutcome`]). `Err` is reserved for genuinely
/// exceptional setup failures the caller should still surface.
fn auto_size_from_model_dir(
    model_dir: &std::path::Path,
    seq_len: u64,
    gradient_checkpointing: bool,
    vram_limit_fraction: Option<f32>,
) -> Result<AutoSizeOutcome> {
    use vox_populi::mens::tensor::memory_model::MemoryModels;

    let Some((budget, lane)) = accel_budget_and_lane(vram_limit_fraction) else {
        return Ok(AutoSizeOutcome::NoMeasurement(
            "no accelerator budget available on this host".to_string(),
        ));
    };
    let models = MemoryModels::load_default()?;
    auto_size_with_budget(
        model_dir,
        seq_len,
        gradient_checkpointing,
        &budget,
        lane,
        &models,
    )
}

/// The pure decision `auto_size_from_model_dir` delegates to, with the
/// hardware query and contract load already resolved by the caller — split
/// out so this can be exercised without live hardware, while still calling
/// the real `sweep`/`MemoryModels::get`, never a reimplementation of them.
///
/// Checks calibration presence itself (via `models.get`) BEFORE calling
/// `sweep`, specifically so an uncalibrated lane can be told apart from a
/// calibrated lane `sweep` refused — `plan_for`'s own `Verdict` type
/// flattens both into `Refused(reason)` internally (a differently-worded
/// string is the only difference), so that distinction has to be made here,
/// one layer up, not inside `sweep`/`plan_for` themselves.
fn auto_size_with_budget(
    model_dir: &std::path::Path,
    seq_len: u64,
    gradient_checkpointing: bool,
    budget: &vox_populi::mens::tensor::memory_model::DeviceBudget,
    lane: vox_populi::mens::tensor::memory_model::Lane,
    models: &vox_populi::mens::tensor::memory_model::MemoryModels,
) -> Result<AutoSizeOutcome> {
    use vox_populi::mens::tensor::memory_model::{CalKey, ModelShape, sweep};

    let key = CalKey::new(lane, gradient_checkpointing)?;
    let shape = ModelShape::from_model_dir_for_qlora(model_dir)?;

    if let Err(e) = models.get(&key) {
        return Ok(AutoSizeOutcome::NoMeasurement(e.to_string()));
    }

    Ok(match sweep(budget, models, &key, &shape, seq_len) {
        Ok(req) => AutoSizeOutcome::Sized(req),
        Err(e) => AutoSizeOutcome::Refused(e.to_string()),
    })
}

/// The explicit-sizing counterpart to `auto_size_from_model_dir` (fix round
/// 2: the CRITICAL gap — an explicitly-sized run, via `--seq-len`/
/// `--batch-size` or a domain-profile pin, previously got NO measured VRAM
/// check at all, since the whole `sweep` call was gated behind
/// `no_explicit_sizing`). `sweep` searches for the largest fitting shape,
/// which is wrong here — the shape is already chosen; what's needed is
/// `plan_for`, which — per its own doc comment ("it reports, it does not
/// choose") — is exactly the right primitive for "does this already-picked
/// request fit". Reuses the same calibration-presence check, `CalKey`, and
/// `ModelShape` construction as the auto-sizing path so the two can never
/// disagree about calibration state.
fn verify_request_from_model_dir(
    model_dir: &std::path::Path,
    batch_size: u64,
    seq_len: u64,
    gradient_checkpointing: bool,
    vram_limit_fraction: Option<f32>,
) -> Result<AutoSizeOutcome> {
    use vox_populi::mens::tensor::memory_model::MemoryModels;

    let Some((budget, lane)) = accel_budget_and_lane(vram_limit_fraction) else {
        return Ok(AutoSizeOutcome::NoMeasurement(
            "no accelerator budget available on this host".to_string(),
        ));
    };
    let models = MemoryModels::load_default()?;
    verify_request_with_budget(
        model_dir,
        batch_size,
        seq_len,
        gradient_checkpointing,
        &budget,
        lane,
        &models,
    )
}

/// The pure decision `verify_request_from_model_dir` delegates to — the
/// `plan_for`-based sibling of `auto_size_with_budget`. Same calibration
/// check, same key/shape construction; the only difference is verifying
/// ONE already-chosen `Request` via `plan_for` instead of searching for the
/// largest fitting one via `sweep`.
fn verify_request_with_budget(
    model_dir: &std::path::Path,
    batch_size: u64,
    seq_len: u64,
    gradient_checkpointing: bool,
    budget: &vox_populi::mens::tensor::memory_model::DeviceBudget,
    lane: vox_populi::mens::tensor::memory_model::Lane,
    models: &vox_populi::mens::tensor::memory_model::MemoryModels,
) -> Result<AutoSizeOutcome> {
    use vox_populi::mens::tensor::memory_model::{CalKey, ModelShape, Request, Verdict, plan_for};

    let key = CalKey::new(lane, gradient_checkpointing)?;
    let shape = ModelShape::from_model_dir_for_qlora(model_dir)?;

    if let Err(e) = models.get(&key) {
        return Ok(AutoSizeOutcome::NoMeasurement(e.to_string()));
    }

    let request = Request {
        batch_size,
        seq_len,
    };
    let plan = plan_for(budget, models, &key, &shape, &request);
    Ok(match plan.verdict {
        Verdict::Fits => AutoSizeOutcome::Sized(request),
        Verdict::Refused(reason) => AutoSizeOutcome::Refused(reason),
    })
}

/// What to do with an [`AutoSizeOutcome`] once it's known — the ONE
/// decision every call site (auto-sizing and explicit-sizing alike) must
/// make identically, and the safety-critical branch fix round 2 exists to
/// make directly testable (per this repo's AGENTS.md: "verify
/// security-relevant guards by mutation, not by observing green tests" —
/// round 1's tests only pinned `AutoSizeOutcome`'s type-level distinction,
/// not this decision itself; swapping the `bail!` below for an `eprintln!`
/// would have left every prior test green).
#[derive(Debug, PartialEq)]
enum SizingDecision {
    /// A real measured fit — either `sweep` found the largest batch size
    /// that fits, or `plan_for` confirmed the requested (batch_size,
    /// seq_len) fits. Use these values.
    Sized { batch_size: usize, seq_len: usize },
    /// No calibration row for this lane — no measured basis to accept or
    /// refuse, so fall back to the caller's own (unverified) values.
    NoMeasurement {
        batch_size: usize,
        seq_len: usize,
        reason: String,
    },
    /// The lane IS calibrated and `plan_for`/`sweep` measured a refusal,
    /// but `VOX_MENS_FORCE_TRAIN=1` is set — proceed with the caller's own
    /// values anyway, at the operator's explicit request.
    ForcedPastRefusal {
        batch_size: usize,
        seq_len: usize,
        reason: String,
    },
}

/// Pure and side-effect-free (the caller does the printing) so the
/// bail-vs-proceed decision is unit-testable without a live host. `Err` is
/// the ONLY outcome for `Refused` without `force` — this is the fail-closed
/// branch this whole fix round exists to protect: never silently proceed
/// into a measured OOM.
fn apply_auto_size_outcome(
    outcome: AutoSizeOutcome,
    force: bool,
    fallback_batch_size: usize,
    fallback_seq_len: usize,
) -> Result<SizingDecision> {
    match outcome {
        AutoSizeOutcome::Sized(req) => Ok(SizingDecision::Sized {
            batch_size: req.batch_size as usize,
            seq_len: req.seq_len as usize,
        }),
        AutoSizeOutcome::NoMeasurement(reason) => Ok(SizingDecision::NoMeasurement {
            batch_size: fallback_batch_size,
            seq_len: fallback_seq_len,
            reason,
        }),
        AutoSizeOutcome::Refused(reason) if force => Ok(SizingDecision::ForcedPastRefusal {
            batch_size: fallback_batch_size,
            seq_len: fallback_seq_len,
            reason,
        }),
        AutoSizeOutcome::Refused(reason) => Err(anyhow::anyhow!(
            "model does not fit in the detected VRAM at batch_size={fallback_batch_size}, \
             seq_len={fallback_seq_len}: {reason}\n\
             reduce --seq-len/--batch-size, pick a smaller model, or set \
             VOX_MENS_FORCE_TRAIN=1 to proceed anyway."
        )),
    }
}

#[cfg(test)]
mod checkpointing_policy_tests {
    use super::wants_gradient_checkpointing as gc;
    use vox_populi::mens::DeviceKind::{Cuda, Metal};

    const Q06: &str = "Qwen/Qwen3-0.6B@c1899de289a04d12100db370d81485cdf75e47ca";

    /// S2: a 0.6B Metal run at seq_len 3072 ran eager and one 2333-token row
    /// reached ~374 GB of Metal memory; eager 0.6B already needs ~41 GB at 512
    /// tokens. Metal always checkpoints; CUDA keeps its size rule.
    #[test]
    fn metal_always_checkpoints() {
        assert!(gc(false, Some(Q06), Metal));
        assert!(!gc(false, Some(Q06), Cuda));
        assert!(gc(false, Some("Qwen/Qwen3-4B"), Cuda));
        assert!(gc(true, Some(Q06), Cuda));
    }
}

#[cfg(test)]
mod size_pick_tests {
    use super::adopt_size_pick;
    use vox_populi::mens::tensor::size_select::{self, FreeMemory, Selection, SizePick};

    fn overlay() -> std::collections::HashMap<
        String,
        Vec<vox_populi::mens::tensor::spoke_base_resolver::TrainBase>,
    > {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        size_select::load_ladder_overlay(Some(&root)).expect("overlay")
    }

    fn free(mb: u64) -> FreeMemory {
        FreeMemory { mb, source: "test" }
    }

    fn qlora_floor(repo: &str) -> u32 {
        let overlay = overlay();
        overlay
            .get("qwen3_code")
            .and_then(|rungs| {
                rungs
                    .iter()
                    .find(|b| b.hf_id.starts_with(repo) && b.methods.iter().any(|m| m == "qlora"))
            })
            .map(|b| b.floor_mb)
            .unwrap_or_else(|| panic!("QLoRA rung {repo}"))
    }

    /// An auto 14B pick re-checked with less free memory: steps down to 8B.
    fn stepped_down() -> (SizePick, SizePick) {
        let overlay = overlay();
        let free_14b = u64::from(qlora_floor("Qwen/Qwen3-14B@")) + 1_000;
        let free_8b = u64::from(qlora_floor("Qwen/Qwen3-8B@")) + 1_000;
        let Selection::Size(first) =
            size_select::select_size(&overlay, Some(&free(free_14b)), None, false).expect("pick")
        else {
            panic!("an auto pick is a size");
        };
        let down =
            size_select::recheck_before_load(first.clone(), &overlay, Some(&free(free_8b)), false)
                .expect("8B still fits");
        (first, down)
    }

    /// WR-05: after a step-down the run must train (and download) the smaller
    /// size with the smaller size's preset, not the original size.
    #[test]
    fn a_stepped_down_pick_replaces_the_model_and_fills_the_preset() {
        let (first, down) = stepped_down();
        assert_eq!(
            (first.rung.size.as_str(), down.rung.size.as_str()),
            ("14B", "8B")
        );
        let mut model = Some(first.rung.hf_id.clone());
        let mut preset = None;
        adopt_size_pick(&down, &mut model, &mut preset);
        assert_eq!(model.as_deref(), Some(down.rung.hf_id.as_str()));
        assert!(model.as_deref().unwrap().starts_with("Qwen/Qwen3-8B@"));
        assert_eq!(preset.as_deref(), Some("qwen3_16g"));
    }

    #[test]
    fn an_explicit_preset_survives_the_pick() {
        let (_, down) = stepped_down();
        let mut model = None;
        let mut preset = Some("qwen3_24g".to_string());
        adopt_size_pick(&down, &mut model, &mut preset);
        assert_eq!(model.as_deref(), Some(down.rung.hf_id.as_str()));
        assert_eq!(preset.as_deref(), Some("qwen3_24g"));
    }
}

#[cfg(test)]
mod auto_size_tests {
    use super::{
        AutoSizeOutcome, SizingDecision, accel_budget_and_lane, apply_auto_size_outcome,
        auto_size_with_budget, verify_request_with_budget,
    };
    use vox_populi::mens::tensor::memory_model::{DeviceBudget, Lane, MemoryModels};

    /// I1 fix: `--vram-limit-fraction` (or `--background`'s implicit 0.8) must
    /// actually reach `DeviceBudget::operator_fraction` — before this fix
    /// `accel_budget_and_lane` hardcoded `operator_fraction: None`, so the
    /// flag had zero effect on sizing or refusal. A GPU-less host (no
    /// `AccelBudget` at all) is a valid, non-panicking answer here too — same
    /// convention as `accel_budget::query_accel_budget`'s own same-file test.
    #[test]
    fn accel_budget_and_lane_threads_vram_limit_fraction_into_operator_fraction() {
        if let Some((budget, _lane)) = accel_budget_and_lane(Some(0.8)) {
            assert_eq!(
                budget.operator_fraction,
                Some(f64::from(0.8f32)),
                "--vram-limit-fraction must land in operator_fraction, not be dropped"
            );
        }
        // `None` (no accelerator on this host) is also a valid answer.
        let _ = accel_budget_and_lane(None);
    }

    // Synthetic fixture — not a real candle-metal measurement, matches the
    // convention in memory_model.rs's own tests.
    const SEED_YAML: &str = r#"
schema: vox.mens.memory-model.v1
lanes:
  - lane: candle-metal
    gradient_checkpointing: false
    act_bytes_per_lht: 100.0
    source: measured
"#;

    fn model_dir_fixture() -> tempfile::TempDir {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(
            dir.path().join("config.json"),
            r#"{"num_hidden_layers":64,"hidden_size":5120}"#,
        )
        .unwrap();
        std::fs::write(
            dir.path().join("model.safetensors"),
            vec![0u8; 1], // artifact_bytes doesn't affect this test; kept tiny
        )
        .unwrap();
        dir
    }

    /// This is the test the review round asked for: confirm the real
    /// `vox mens train`-path auto-sizing decision actually calls `sweep`
    /// (not a parallel reimplementation) by checking its answer against
    /// `sweep`'s own documented property — the largest batch size that
    /// fits, not the first.
    #[test]
    fn auto_size_with_budget_matches_sweeps_largest_fitting_answer() {
        let dir = model_dir_fixture();
        let budget = DeviceBudget {
            working_set_bytes: 128 * 1024 * 1024 * 1024,
            operator_fraction: None,
        };
        let models = MemoryModels::load_from_str(SEED_YAML).unwrap();

        let outcome =
            auto_size_with_budget(dir.path(), 512, false, &budget, Lane::CandleMetal, &models)
                .expect("no setup error for a calibrated lane and a readable model dir");
        let AutoSizeOutcome::Sized(via_wrapper) = outcome else {
            panic!("expected Sized for a calibrated lane and a 128 GiB budget, got {outcome:?}");
        };

        // Directly reconstruct what `sweep` alone would answer for the same
        // inputs and assert byte-for-byte equality — proving the wrapper is
        // a pass-through, not a second algorithm.
        use vox_populi::mens::tensor::memory_model::{CalKey, ModelShape, sweep};
        let key = CalKey::new(Lane::CandleMetal, false).unwrap();
        let shape = ModelShape::from_model_dir(dir.path()).unwrap();
        let direct = sweep(&budget, &models, &key, &shape, 512).unwrap();

        assert_eq!(via_wrapper.batch_size, direct.batch_size);
        assert_eq!(via_wrapper.seq_len, direct.seq_len);
    }

    /// An uncalibrated lane (no `candle-metal` row) must report
    /// `NoMeasurement` naming why, rather than fabricating a batch size OR
    /// being conflated with a measured refusal — the caller (`gpu.rs`'s
    /// `run_gpu_training`) treats these as genuinely different outcomes.
    #[test]
    fn auto_size_with_budget_reports_no_measurement_for_an_uncalibrated_lane() {
        let dir = model_dir_fixture();
        let budget = DeviceBudget {
            working_set_bytes: 128 * 1024 * 1024 * 1024,
            operator_fraction: None,
        };
        let empty =
            MemoryModels::load_from_str("schema: vox.mens.memory-model.v1\nlanes: []\n").unwrap();
        let outcome =
            auto_size_with_budget(dir.path(), 512, false, &budget, Lane::CandleMetal, &empty)
                .expect("no setup error just because the lane is uncalibrated");
        match outcome {
            AutoSizeOutcome::NoMeasurement(reason) => {
                assert!(reason.contains("candle-metal"));
            }
            other => panic!("expected NoMeasurement for an uncalibrated lane, got {other:?}"),
        }
    }

    /// **Fix-round regression test (the critical safety gap this round
    /// exists to close):** a CALIBRATED lane whose measured `plan_for`
    /// verdict refuses even `batch_size=1` must report `Refused`, distinct
    /// from `NoMeasurement` above — never silently treated as "no data,
    /// proceed anyway". The old `train_arm.rs::budget_gate` used to `bail!`
    /// on exactly this case (a real ModelPlan.over_budget); this is its
    /// replacement's unit-level equivalent. `run_gpu_training`'s call site
    /// is what turns `Refused` into a `bail!` unless
    /// `VOX_MENS_FORCE_TRAIN=1` — this test pins the type-level distinction
    /// that decision depends on.
    #[test]
    fn auto_size_with_budget_refuses_for_a_calibrated_lane_that_does_not_fit() {
        let dir = model_dir_fixture();
        // 1 KiB: nothing fits at any batch size for this shape, and the
        // lane below IS calibrated — so this must be a measured refusal,
        // not an absence of data.
        let budget = DeviceBudget {
            working_set_bytes: 1024,
            operator_fraction: None,
        };
        let models = MemoryModels::load_from_str(SEED_YAML).unwrap();
        let outcome =
            auto_size_with_budget(dir.path(), 512, false, &budget, Lane::CandleMetal, &models)
                .expect("no setup error for a calibrated lane, even when it refuses");
        match outcome {
            AutoSizeOutcome::Refused(reason) => {
                assert!(!reason.is_empty());
            }
            other => panic!(
                "expected a measured Refused for a 1 KiB budget on a calibrated lane, got {other:?}"
            ),
        }
    }

    // ── verify_request_with_budget (the CRITICAL fix: explicit sizing) ──

    /// The explicit-sizing counterpart to
    /// `auto_size_with_budget_matches_sweeps_largest_fitting_answer`: a
    /// calibrated lane and a request that comfortably fits must report
    /// `Sized` with the SAME (batch_size, seq_len) that was asked for —
    /// `plan_for` verifies, it does not resize.
    #[test]
    fn verify_request_with_budget_confirms_a_fitting_request() {
        let dir = model_dir_fixture();
        let budget = DeviceBudget {
            working_set_bytes: 128 * 1024 * 1024 * 1024,
            operator_fraction: None,
        };
        let models = MemoryModels::load_from_str(SEED_YAML).unwrap();
        let outcome = verify_request_with_budget(
            dir.path(),
            2,
            512,
            false,
            &budget,
            Lane::CandleMetal,
            &models,
        )
        .expect("no setup error for a calibrated lane and a readable model dir");
        match outcome {
            AutoSizeOutcome::Sized(req) => {
                assert_eq!(req.batch_size, 2);
                assert_eq!(req.seq_len, 512);
            }
            other => panic!("expected Sized for a comfortably-fitting request, got {other:?}"),
        }
    }

    /// **The CRITICAL regression this fix round exists to close:** an
    /// explicitly-sized request (what a user passes via `--batch-size`/
    /// `--seq-len`, or gets from a domain-profile pin) on a CALIBRATED lane
    /// that measurably does not fit must report `Refused` — the exact same
    /// outcome the auto-sizing path already produced. Before this fix
    /// round, explicit sizing never called `plan_for`/`sweep` at all (the
    /// whole check lived behind `if no_explicit_sizing`), so this case
    /// silently proceeded toward an OOM with only a cosmetic 85% warning.
    #[test]
    fn verify_request_with_budget_refuses_an_explicit_request_that_does_not_fit() {
        let dir = model_dir_fixture();
        let budget = DeviceBudget {
            working_set_bytes: 1024, // nothing fits
            operator_fraction: None,
        };
        let models = MemoryModels::load_from_str(SEED_YAML).unwrap();
        let outcome = verify_request_with_budget(
            dir.path(),
            8,
            4096,
            false,
            &budget,
            Lane::CandleMetal,
            &models,
        )
        .expect("no setup error for a calibrated lane, even when it refuses");
        match outcome {
            AutoSizeOutcome::Refused(reason) => assert!(!reason.is_empty()),
            other => panic!(
                "expected a measured Refused for an oversized explicit request, got {other:?}"
            ),
        }
    }

    #[test]
    fn verify_request_with_budget_reports_no_measurement_for_an_uncalibrated_lane() {
        let dir = model_dir_fixture();
        let budget = DeviceBudget {
            working_set_bytes: 128 * 1024 * 1024 * 1024,
            operator_fraction: None,
        };
        let empty =
            MemoryModels::load_from_str("schema: vox.mens.memory-model.v1\nlanes: []\n").unwrap();
        let outcome = verify_request_with_budget(
            dir.path(),
            2,
            512,
            false,
            &budget,
            Lane::CandleMetal,
            &empty,
        )
        .expect("no setup error just because the lane is uncalibrated");
        match outcome {
            AutoSizeOutcome::NoMeasurement(reason) => assert!(reason.contains("candle-metal")),
            other => panic!("expected NoMeasurement for an uncalibrated lane, got {other:?}"),
        }
    }

    // ── apply_auto_size_outcome (mutation-testable bail/proceed decision) ──
    //
    // Round 1's tests only pinned `AutoSizeOutcome`'s type-level distinction
    // — nothing exercised the actual bail-vs-proceed DECISION, so swapping
    // `bail!` for `eprintln!` at the call site would have left every prior
    // test green. These call the decision function directly.

    #[test]
    fn apply_auto_size_outcome_sized_uses_the_measured_values_not_the_fallback() {
        use vox_populi::mens::tensor::memory_model::Request;
        let decision = apply_auto_size_outcome(
            AutoSizeOutcome::Sized(Request {
                batch_size: 4,
                seq_len: 1024,
            }),
            false,
            999, // fallback — must NOT appear in the result
            999,
        )
        .expect("Sized never errors");
        assert_eq!(
            decision,
            SizingDecision::Sized {
                batch_size: 4,
                seq_len: 1024
            }
        );
    }

    #[test]
    fn apply_auto_size_outcome_no_measurement_uses_the_fallback_and_never_errors() {
        let decision = apply_auto_size_outcome(
            AutoSizeOutcome::NoMeasurement("uncalibrated".into()),
            false,
            2,
            512,
        )
        .expect("NoMeasurement never errors, regardless of `force`");
        assert_eq!(
            decision,
            SizingDecision::NoMeasurement {
                batch_size: 2,
                seq_len: 512,
                reason: "uncalibrated".into()
            }
        );
    }

    /// **The exact assertion this fix round exists to make mutation-proof:**
    /// a measured refusal, with NO operator override, MUST be an `Err` —
    /// never `Ok`. Deliberately break this (e.g. change `Err` to
    /// `SizingDecision::ForcedPastRefusal` unconditionally) and this test
    /// fails; that is the point.
    #[test]
    fn apply_auto_size_outcome_refused_without_force_is_an_error() {
        let result =
            apply_auto_size_outcome(AutoSizeOutcome::Refused("won't fit".into()), false, 2, 512);
        assert!(
            result.is_err(),
            "a measured refusal with no VOX_MENS_FORCE_TRAIN override must be Err, got {result:?}"
        );
        let msg = result.unwrap_err().to_string();
        assert!(msg.contains("won't fit"));
        assert!(msg.contains("VOX_MENS_FORCE_TRAIN"));
    }

    #[test]
    fn apply_auto_size_outcome_refused_with_force_proceeds_with_the_fallback() {
        let decision =
            apply_auto_size_outcome(AutoSizeOutcome::Refused("won't fit".into()), true, 2, 512)
                .expect("force=true must turn a refusal into Ok, not Err");
        assert_eq!(
            decision,
            SizingDecision::ForcedPastRefusal {
                batch_size: 2,
                seq_len: 512,
                reason: "won't fit".into()
            }
        );
    }
}

#[cfg(test)]
mod resume_base_tests {
    use super::refuse_resume_onto_another_base;

    const OLD: &str = "Qwen/Qwen3-0.6B@c1899de289a04d12100db370d81485cdf75e47ca";
    const NEW: &str = "Qwen/Qwen3-1.7B@70d244cc86ccca08cf5af4e1e306ecf908b1ad5e";

    fn dir_with_checkpoint(base: Option<&str>) -> tempfile::TempDir {
        let d = tempfile::tempdir().unwrap();
        let state = serde_json::json!({ "schema": "vox_mens_checkpoint_v1", "base_model": base });
        std::fs::write(d.path().join("checkpoint_state.json"), state.to_string()).unwrap();
        d
    }

    /// 320 S2: a re-run onto another base downloaded 4 GB and ran the memory
    /// estimate before the plugin refused the resume. It must refuse first.
    #[test]
    fn a_checkpoint_from_another_base_is_refused_before_the_download() {
        let d = dir_with_checkpoint(Some(OLD));
        let err = refuse_resume_onto_another_base(d.path(), Some(NEW), false).unwrap_err();
        assert!(err.to_string().contains(OLD) && err.to_string().contains("--force-restart"));
        refuse_resume_onto_another_base(d.path(), Some(OLD), false).unwrap();
        refuse_resume_onto_another_base(d.path(), Some(NEW), true).unwrap();
        // No checkpoint, or one that predates the recorded base: nothing to refuse.
        refuse_resume_onto_another_base(tempfile::tempdir().unwrap().path(), Some(NEW), false)
            .unwrap();
        refuse_resume_onto_another_base(dir_with_checkpoint(None).path(), Some(NEW), false)
            .unwrap();
    }
}

#[cfg(test)]
mod warmup_tests {
    use super::effective_warmup_steps;
    use vox_populi::mens::tensor::LoraTrainingConfig;

    #[test]
    fn unset_warmup_resolves_to_three_percent_of_steps() {
        let mut cfg = LoraTrainingConfig::default();
        cfg.warmup_steps = effective_warmup_steps(None);
        assert_eq!(cfg.warmup_steps, 0);
        assert_eq!(cfg.resolved_warmup_steps(1000), 30);
        assert_eq!(effective_warmup_steps(Some(7)), 7);
    }
}
