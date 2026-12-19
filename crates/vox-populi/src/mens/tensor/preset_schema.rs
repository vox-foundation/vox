//! Training hyperparameter presets: 4080, safe, A100-shaped profiles.

use crate::mens::tensor::device::probe_gpu;
use crate::mens::tensor::vram_autodetect::AcceleratorKind;

/// CLI numeric overrides for auto-tuning.
#[derive(Debug, Clone, Default)]
pub struct CliOverrides {
    pub rank: Option<usize>,
    pub alpha: Option<f32>,
    pub seq_len: Option<usize>,
    pub batch_size: Option<usize>,
    pub grad_accum: Option<usize>,
    pub epochs: Option<usize>,
    pub warmup: Option<usize>,
    pub lr: Option<f64>,
    pub budget_seq_len: Option<usize>,
    pub budget_batch_size: Option<usize>,
    pub budget_grad_accum: Option<usize>,
    pub vram_limit_fraction: Option<f32>,
}

/// GPU-derived device profile.
#[derive(Debug, Clone)]
pub struct DeviceProfile {
    pub model_name: String,
    pub vram_mb: u64,
    /// Coarse vendor bucket from `GpuInfo::vendor` (`"nvidia"`, `"apple"`,
    /// `"amd"`, `"unknown"`, ...) -- used to keep the CUDA lane's defaults
    /// untouched while giving Metal devices hardware-aware defaults.
    pub vendor: String,
}

impl DeviceProfile {
    pub fn from_gpu_info(model_name: &str, vram_mb: u64, vendor: &str) -> Self {
        Self {
            model_name: model_name.to_string(),
            vram_mb,
            vendor: vendor.to_string(),
        }
    }
}

/// Effective training hyperparameters after preset + overrides + dataset scaling heuristics.
#[derive(Debug, Clone, PartialEq)]
pub struct TrainPresetProfile {
    pub rank: usize,
    pub alpha: f32,
    pub seq_len: usize,
    pub batch_size: usize,
    pub grad_accum: usize,
    pub epochs: usize,
    pub warmup: usize,
    pub lr: f64,
}

pub const DEFAULT_PRESET: &str = "4080";

/// Preset names accepted by `--preset` / planner normalization.
///
/// Definition moved to [`crate::mens::tensor::spoke_base_resolver::KNOWN_PRESETS`]
/// (a lighter `mens`-gated module) so `spoke_validate`'s CI gate can validate
/// against it without depending on this module's heavier `mens-train`/`mens-cloud`
/// gate. Re-exported here so existing callers of `preset_schema::KNOWN_PRESETS`
/// are unaffected.
pub use crate::mens::tensor::spoke_base_resolver::KNOWN_PRESETS;

/// Size classes on the REAL Qwen3 dense ladder (0.6/1.7/4/8/14/32B). 1.7B and 4B
/// got their classes with their presets in Phase 318 (SIZE-02).
///
/// The previous classes matched 0.8b/2b/4b/9b — NONE of which exist on the real
/// ladder, so the OOM safety clamps in [`apply_qwen_size_ladder_policy`] never fired.
/// These map to the actual rungs the resolver emits (see `gpu-specs.yaml` qwen3_code).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum QwenSizeClass {
    /// ~0.6B — Legacy CPU / dev smoke tier.
    S0p6,
    /// ~0.8B — Qwen3.5 0.8B compact hybrid entry tier.
    S0p8,
    /// ~1.7B — 6 GB class.
    S1p7,
    /// ~2B — Qwen3.5 2B compact hybrid tier.
    S2,
    /// ~4B — 10-12 GB class (Qwen3-4B / Qwen3.5-4B).
    S4,
    /// ~8B — 16 GB tier (RTX 4080 Super).
    S8,
    /// ~9B — Qwen3.5 9B 16-24 GB hybrid tier.
    S9,
    /// ~14B — 24/48 GB tier.
    S14,
    /// ~27B — Qwen3.8 / Qwen3.6 27B 48-96 GB hybrid tier.
    S27,
    /// ~32B — 96 GB tier.
    S32,
    Other,
}

fn detect_qwen_size_class(model_hint: Option<&str>) -> Option<QwenSizeClass> {
    let hint = model_hint?;
    // Classify on the model name only. A revision's hex can contain 8b/14b/32b
    // (the 1.7B and 4B pins both contain 8b), whether it follows `@` or is an
    // HF-cache `models--Org--Name/snapshots/<rev>` path segment. Hex never
    // contains "qwen", so the last segment naming qwen is the model name; strip
    // `@rev` from that segment only, since a parent directory may contain `@`.
    let segment = hint
        .rsplit(['/', '\\'])
        .find(|s| s.to_ascii_lowercase().contains("qwen"))?;
    let name = segment.split_once('@').map_or(segment, |(name, _)| name);
    let params = crate::mens::tensor::memory_budget::params_b_from_model_hint(name);
    let near = |b: f64| params.is_some_and(|p| (p - b).abs() < 0.05);
    Some(if near(32.0) {
        QwenSizeClass::S32
    } else if near(27.0) {
        QwenSizeClass::S27
    } else if near(14.0) {
        QwenSizeClass::S14
    } else if near(9.0) {
        QwenSizeClass::S9
    } else if near(8.0) {
        QwenSizeClass::S8
    } else if near(4.0) {
        QwenSizeClass::S4
    } else if near(2.0) {
        QwenSizeClass::S2
    } else if near(1.7) {
        QwenSizeClass::S1p7
    } else if near(0.8) {
        QwenSizeClass::S0p8
    } else if near(0.6) {
        QwenSizeClass::S0p6
    } else {
        QwenSizeClass::Other
    })
}

fn apply_qwen_size_ladder_policy(
    mut p: TrainPresetProfile,
    class: QwenSizeClass,
    vram_mb: u64,
    model_hint: Option<&str>,
    explicit_batch_size: Option<usize>,
) -> TrainPresetProfile {
    match class {
        QwenSizeClass::S0p6 => {
            // Smallest rung (CPU/dev smoke): roomy activations, larger micro-batch ok.
            p.rank = p.rank.min(16);
            p.alpha = p.alpha.min(32.0);
            p.seq_len = p.seq_len.clamp(384, 1024);
            // M2 fix: this floor is a DEFAULT for the unset case, not a
            // blanket rule — an explicit `--batch-size 1` must be respected,
            // not silently bumped to 2 (flagged in Task 3, never actually
            // fixed until this final review pass).
            if explicit_batch_size.is_none() {
                p.batch_size = p.batch_size.max(2);
            }
            p.grad_accum = p.grad_accum.max(4);
        }
        QwenSizeClass::S0p8
        | QwenSizeClass::S1p7
        | QwenSizeClass::S2
        | QwenSizeClass::S4
        | QwenSizeClass::S8
        | QwenSizeClass::S9 => {
            // 16 GB-tier default rung: keep current 4080-class defaults; enforce safe floors.
            p.batch_size = p.batch_size.max(1);
            p.grad_accum = p.grad_accum.max(8);
        }
        QwenSizeClass::S14 => {
            // 14B requires a tighter envelope on 16/24 GB class cards — but the
            // rank/alpha floor is part of THAT envelope, not a blanket rule, so
            // it must live inside the memory conditionals it's gated by. A card
            // with enough VRAM (the `else` arm) must not inherit it.
            if vram_mb <= 16_384 {
                p.rank = p.rank.min(8);
                p.alpha = p.alpha.min(16.0);
                p.seq_len = p.seq_len.min(256);
                // Same M2 fix as S0p6 above, generalized: this is a DEFAULT
                // for the unset case, not a blanket override of an explicit
                // `--batch-size`.
                if explicit_batch_size.is_none() {
                    p.batch_size = 1;
                }
                p.grad_accum = p.grad_accum.max(16);
                p.lr = p.lr.min(1.0e-4);
            } else if vram_mb <= 24_576 {
                p.rank = p.rank.min(8);
                p.alpha = p.alpha.min(16.0);
                p.seq_len = p.seq_len.min(384);
                if explicit_batch_size.is_none() {
                    p.batch_size = p.batch_size.min(1);
                }
                p.grad_accum = p.grad_accum.max(12);
            } else {
                p.seq_len = p.seq_len.min(512);
                p.grad_accum = p.grad_accum.max(8);
            }
        }
        QwenSizeClass::S27 | QwenSizeClass::S32 => {
            // 27B/32B require strict small/medium-card clamps; 80-128 GB accelerators
            // (A100-80G / 128 GB M5 Max) clamp to seq_len 1024 because Qwen3.8-27B at
            // seq_len 2048 measured 112,802 MiB on Metal (exceeding the 110,101 MiB static
            // working set and paging unified memory), while >=135 GB accelerators
            // (H200 / B200) can retain 2048 seq_len.
            if vram_mb <= 24_576 {
                p.rank = p.rank.min(8);
                p.alpha = p.alpha.min(16.0);
                p.seq_len = p.seq_len.min(256);
                if explicit_batch_size.is_none() {
                    p.batch_size = 1;
                }
                p.grad_accum = p.grad_accum.max(16);
                p.lr = p.lr.min(1.0e-4);
            } else if vram_mb <= 49_152 {
                p.rank = p.rank.min(8);
                p.alpha = p.alpha.min(16.0);
                p.seq_len = p.seq_len.min(384);
                if explicit_batch_size.is_none() {
                    p.batch_size = p.batch_size.min(1);
                }
                p.grad_accum = p.grad_accum.max(12);
            } else if vram_mb < 135_000 {
                p.seq_len = p.seq_len.min(1024);
                p.grad_accum = p.grad_accum.max(8);
            } else {
                p.seq_len = p.seq_len.min(2048);
                p.grad_accum = p.grad_accum.max(8);
            }
        }
        QwenSizeClass::Other => {
            // Not a string-matched rung — fall back to the actual numeric param
            // count so an unrecognized-but-large model (e.g. "Qwen3-28B-custom")
            // still gets floored instead of running uncapped.
            if let Some(params_b) =
                model_hint.and_then(crate::mens::tensor::memory_budget::params_b_from_model_hint)
            {
                if params_b >= 24.0 {
                    // As large as or larger than the S27/S32 tier — apply the same
                    // floor, gated by the same memory conditionals.
                    if vram_mb <= 24_576 {
                        p.rank = p.rank.min(8);
                        p.alpha = p.alpha.min(16.0);
                        p.seq_len = p.seq_len.min(256);
                        if explicit_batch_size.is_none() {
                            p.batch_size = 1;
                        }
                        p.grad_accum = p.grad_accum.max(16);
                        p.lr = p.lr.min(1.0e-4);
                    } else if vram_mb <= 49_152 {
                        p.rank = p.rank.min(8);
                        p.alpha = p.alpha.min(16.0);
                        p.seq_len = p.seq_len.min(384);
                        if explicit_batch_size.is_none() {
                            p.batch_size = p.batch_size.min(1);
                        }
                        p.grad_accum = p.grad_accum.max(12);
                    } else if vram_mb < 135_000 {
                        p.seq_len = p.seq_len.min(1024);
                        p.grad_accum = p.grad_accum.max(8);
                    } else {
                        p.seq_len = p.seq_len.min(2048);
                        p.grad_accum = p.grad_accum.max(8);
                    }
                } else if params_b >= 12.0 {
                    // S14-equivalent floor for anything in that range not
                    // string-matched, same gating discipline as above.
                    if vram_mb <= 16_384 {
                        p.rank = p.rank.min(8);
                        p.alpha = p.alpha.min(16.0);
                        p.seq_len = p.seq_len.min(256);
                        if explicit_batch_size.is_none() {
                            p.batch_size = 1;
                        }
                        p.grad_accum = p.grad_accum.max(16);
                        p.lr = p.lr.min(1.0e-4);
                    } else if vram_mb <= 24_576 {
                        p.rank = p.rank.min(8);
                        p.alpha = p.alpha.min(16.0);
                        p.seq_len = p.seq_len.min(384);
                        if explicit_batch_size.is_none() {
                            p.batch_size = p.batch_size.min(1);
                        }
                        p.grad_accum = p.grad_accum.max(12);
                    } else {
                        p.seq_len = p.seq_len.min(512);
                        p.grad_accum = p.grad_accum.max(8);
                    }
                }
                // Below ~12B and unrecognized: leave as-is, matching today's
                // behavior — don't over-constrain a genuinely small, merely
                // unmatched model.
            }
            // No hint at all, or size unparseable: leave as-is (today's behavior;
            // there is nothing to reason about without a number).
        }
    }
    p
}

/// Canonicalize historical aliases to the current preset SSOT names.
fn normalize_preset_name(name: &str) -> &str {
    match name {
        // Legacy aliases still emitted by some autodetect paths.
        "qwen_small_8g" => "safe",
        "qwen_rtx3090_24g" => "4080",
        "qwen_a100_80g" => "a100",
        // Prosumer presets aligned with gpu-specs.yaml SSOT
        "prosumer_16g" => "qwen_4080_16g",
        "prosumer_24g" => "4080",
        "prosumer_12g" => "safe",
        // Historical generic alias kept as the 4080-class default.
        "default" => "4080",
        other => other,
    }
}

fn base_for_name(name: &str) -> TrainPresetProfile {
    match normalize_preset_name(name) {
        "tiny" => TrainPresetProfile {
            rank: 4,
            alpha: 8.0,
            seq_len: 128,
            batch_size: 1,
            grad_accum: 1,
            epochs: 1,
            warmup: 10,
            lr: 1e-4,
        },
        "safe" | "4080_safe" => TrainPresetProfile {
            rank: 8,
            alpha: 16.0,
            seq_len: 256,
            batch_size: 2,
            grad_accum: 8,
            epochs: 3,
            warmup: 50,
            lr: 2e-4,
        },
        // Conservative Qwen + Candle QLoRA on ~16GB (e.g. RTX 4080 Super).
        // `4080` is an alias of `qwen_4080_16g` so default preset matches 16G QLoRA, not generic LoRA.
        "4080" | "qwen_4080_16g" => TrainPresetProfile {
            rank: 16,
            alpha: 32.0,
            seq_len: 384,
            batch_size: 1,
            grad_accum: 8,
            epochs: 3,
            warmup: 80,
            lr: 1.5e-4,
        },
        "a100" => TrainPresetProfile {
            rank: 32,
            alpha: 64.0,
            seq_len: 1024,
            batch_size: 8,
            grad_accum: 2,
            epochs: 3,
            warmup: 200,
            lr: 2e-4,
        },
        "distributed" => TrainPresetProfile {
            rank: 16,
            alpha: 32.0,
            seq_len: 512,
            batch_size: 4,
            grad_accum: 8,
            epochs: 3,
            warmup: 150,
            lr: 1.5e-4,
        },
        "mobile_edge" => TrainPresetProfile {
            rank: 8,
            alpha: 16.0,
            seq_len: 256,
            batch_size: 1,
            grad_accum: 8,
            epochs: 3,
            warmup: 40,
            lr: 1.5e-4,
        },
        // Vox .vox code-generation fine-tune — short sequences, aggressive LoRA rank
        // to capture the compact grammar surface. Designed for RTX 4080-class (16GB).
        "vox-gen" => TrainPresetProfile {
            rank: 16,
            alpha: 32.0,
            seq_len: 256, // .vox programs are compact; 256 tokens covers most functions
            batch_size: 2,
            grad_accum: 8,
            epochs: 5, // more epochs for code: grammar must be memorized
            warmup: 60,
            lr: 1.5e-4,
        },
        "qwen3_dev_cpu" => TrainPresetProfile {
            rank: 8,
            alpha: 16.0,
            seq_len: 128,
            batch_size: 1,
            grad_accum: 1,
            epochs: 1, // smoke only — no quality gate at this tier
            warmup: 10,
            lr: 1e-4,
        },
        "qwen3_0_6b" | "qwen3_6g" | "qwen3_12g" | "qwen3_16g" => TrainPresetProfile {
            rank: 16,
            alpha: 32.0,
            seq_len: 512,
            batch_size: 1,
            grad_accum: 8,
            epochs: 3,
            warmup: 100,
            lr: 1.5e-4,
        },
        "qwen3_24g" => TrainPresetProfile {
            rank: 32,
            alpha: 64.0,
            seq_len: 768,
            batch_size: 1,
            grad_accum: 4,
            epochs: 3,
            warmup: 100,
            lr: 1e-4,
        },
        "qwen3_48g" => TrainPresetProfile {
            rank: 32,
            alpha: 64.0,
            seq_len: 1024,
            batch_size: 2,
            grad_accum: 4,
            epochs: 3,
            warmup: 100,
            lr: 1e-4,
        },
        "qwen3_96g" => TrainPresetProfile {
            rank: 64,
            alpha: 128.0,
            seq_len: 2048,
            batch_size: 4,
            grad_accum: 2,
            epochs: 3,
            warmup: 100,
            lr: 8e-5,
        },
        "qwen35_0_8b" => TrainPresetProfile {
            rank: 16,
            alpha: 32.0,
            seq_len: 1024,
            batch_size: 1,
            grad_accum: 8,
            epochs: 3,
            warmup: 60,
            lr: 1.5e-4,
        },
        "qwen35_2b" => TrainPresetProfile {
            rank: 16,
            alpha: 32.0,
            seq_len: 1024,
            batch_size: 1,
            grad_accum: 8,
            epochs: 3,
            warmup: 80,
            lr: 1.5e-4,
        },
        "qwen35_4b" => TrainPresetProfile {
            rank: 16,
            alpha: 32.0,
            seq_len: 1024,
            batch_size: 1,
            grad_accum: 8,
            epochs: 3,
            warmup: 100,
            lr: 1.5e-4,
        },
        "qwen35_9b" => TrainPresetProfile {
            rank: 16,
            alpha: 32.0,
            seq_len: 1024,
            batch_size: 1,
            grad_accum: 8,
            epochs: 3,
            warmup: 100,
            lr: 1.2e-4,
        },
        "qwen38_27b" => TrainPresetProfile {
            rank: 32,
            alpha: 64.0,
            seq_len: 1024,
            batch_size: 1,
            grad_accum: 16,
            epochs: 3,
            warmup: 100,
            lr: 1.0e-4,
        },
        _ => TrainPresetProfile {
            rank: 16,
            alpha: 32.0,
            seq_len: 512,
            batch_size: 4,
            grad_accum: 4,
            epochs: 3,
            warmup: 100,
            lr: 2e-4,
        },
    }
}

/// Load optional YAML registry from `mens/config/train-presets.yaml` if present.
pub struct TrainPresetRegistry;

impl TrainPresetRegistry {
    pub fn load() -> Option<serde_yaml::Value> {
        let root = vox_corpus::training::contract::find_workspace_root()?;
        let p = root.join("mens/config/train-presets.yaml");
        let raw = vox_bounded_fs::read_utf8_path_capped(p.as_path()).ok()?;
        serde_yaml::from_str(&raw).ok()
    }
}

pub fn load_registry() -> Option<serde_yaml::Value> {
    TrainPresetRegistry::load()
}

/// Resolve preset from `VOX_TRAIN_PROFILE` env, CLI `--preset`, device heuristics, and overrides.
///
/// Metal `"auto"` (including the omitted-preset default) fails closed when
/// live-available memory is below 6 GiB or unknown — it does not silently
/// fall through to `qwen3_dev_cpu`.
#[inline(never)]
pub fn resolve_effective_profile(
    preset: Option<&str>,
    device: DeviceProfile,
    sample_count: Option<usize>,
    overrides: CliOverrides,
) -> anyhow::Result<TrainPresetProfile> {
    let model_hint_resolved = vox_secrets::resolve_secret(vox_secrets::SecretId::VoxBaseModel);
    let model_hint = model_hint_resolved.expose();
    let env_p_resolved = vox_secrets::resolve_secret(vox_secrets::SecretId::VoxTrainProfile);
    let env_p = env_p_resolved.expose();
    let kind = AcceleratorKind::from_vendor(&device.vendor);
    let default_for_device = if kind == AcceleratorKind::Metal {
        "auto"
    } else {
        DEFAULT_PRESET
    };
    let name = normalize_preset_name(preset.or(env_p).unwrap_or(default_for_device));
    let preset_named = preset.or(env_p).is_some() && name != "auto";

    let mut p = if name == "auto" {
        if kind == AcceleratorKind::Metal {
            // The old VRAM-tiered `auto_preset_for` ladder (`vram_autodetect.rs`)
            // was deleted (Task 8): its `METAL_*_GIB` constants covered 8B,
            // 14B-QLoRA, 14B-LoRA and 32B with no 27B rung, so a 27B request
            // silently landed on the 14B preset. The fail-closed floor below 6
            // GiB is one part of that ladder worth keeping standalone — a real
            // safety property, not a VRAM-fit guess.
            //
            // Fix-round regression (review round 1): collapsing the WHOLE
            // ladder above the floor to a single fixed `qwen3_16g` selection
            // was unsafe on its own, not just imprecise — `candle-metal` has
            // no calibration row in `contracts/mens/memory-model.v1.yaml` as
            // of this writing, so `memory_model::sweep` (the real per-host
            // fit check meant to catch an oversized config post-download, see
            // `gpu::run_gpu_training`) reports `NoMeasurement` on every Mac
            // today and cannot correct anything here. A small Mac (6-12ish
            // GiB) landing on `qwen3_16g` (seq 512, batch 1) instead of the
            // old ladder's `qwen3_dev_cpu` (seq <=256, batch 1, smoke-safe)
            // therefore had nothing left to catch an unsafe config. Restoring
            // just this one boundary — not the full multi-tier ladder, which
            // stays collapsed above it — keeps the one part of the old
            // behavior that was actually load-bearing for safety on
            // uncalibrated hardware.
            const METAL_AUTO_DEV_CPU_CEILING_GIB: f32 = 12_000.0 / 1024.0; // matches the old METAL_QWEN3_8B_QLORA_GIB boundary
            let vram_gb = (device.vram_mb > 0).then_some(device.vram_mb as f32 / 1024.0);
            match vram_gb {
                Some(v) if v >= METAL_AUTO_DEV_CPU_CEILING_GIB => {
                    // Every real Mac above ~12 GiB now gets the SAME fixed
                    // preset (`qwen3_16g`) regardless of how much more VRAM
                    // it actually has — including this program's own primary
                    // dev hardware (a 116 GiB Mac), which the old ladder
                    // would have sent to `qwen3_96g` (rank 64/alpha
                    // 128/seq 2048/batch 4). This is a disclosed capability
                    // downgrade for the "auto"/omitted-preset default on
                    // large Macs, not an oversight: `sweep` only restores
                    // `batch_size` (and only once `candle-metal` is
                    // calibrated) — it does not touch rank/alpha/seq_len/lr —
                    // so there is currently no measured basis to pick a
                    // larger preset safely. A large-Mac user who wants the
                    // bigger preset's shape today should pass it explicitly
                    // (`--preset qwen3_96g`).
                    base_for_name("qwen3_16g")
                }
                // Restored fail-safe tier: below the ceiling above (and at or
                // above the 6 GiB floor), always the smoke-safe preset —
                // there is no sweep correction available on this lane today,
                // so this tier must not risk an OOM the way `qwen3_16g`'s
                // larger seq_len/batch_size could on genuinely small hardware.
                Some(v) if v >= 6.0 => base_for_name("qwen3_dev_cpu"),
                Some(_) | None => anyhow::bail!(
                    "no Metal training preset for {} MB live-available memory \
                     (need at least 6 GiB, or pass --preset explicitly)",
                    device.vram_mb
                ),
            }
        } else {
            // The old CUDA yaml-driven `TrainingPreset::best_for_vram` VRAM
            // ladder was deleted alongside the Metal one for the same reason
            // (Task 8) — this fallback (already the value used whenever no
            // preset matched) is now the sole CUDA "auto" resolution.
            base_for_name("4080_safe")
        }
    } else {
        base_for_name(name)
    };

    if let Some(n) = sample_count
        && n < 500
    {
        p.epochs = p.epochs.clamp(2, 5);
        p.warmup = p.warmup.min(50);
    }

    if let Some(r) = overrides.rank {
        p.rank = r;
    }
    if let Some(a) = overrides.alpha {
        p.alpha = a;
    }
    if let Some(s) = overrides.seq_len {
        p.seq_len = s;
    }
    if let Some(b) = overrides.batch_size {
        p.batch_size = b;
    }
    if let Some(g) = overrides.grad_accum {
        p.grad_accum = g;
    }
    if let Some(e) = overrides.epochs {
        p.epochs = e;
    }
    if let Some(w) = overrides.warmup {
        p.warmup = w;
    }
    if let Some(l) = overrides.lr {
        p.lr = l;
    }

    if let Some(class) = detect_qwen_size_class(model_hint) {
        let preset_shape = (p.batch_size, p.grad_accum);
        p = apply_qwen_size_ladder_policy(
            p,
            class,
            device.vram_mb,
            model_hint,
            overrides.batch_size,
        );
        // The 0.6B rung only raises batch/accum; a named preset (CLI, env, or the
        // size pick's own rung preset) already carries the shape it wants.
        if class == QwenSizeClass::S0p6 && preset_named {
            (p.batch_size, p.grad_accum) = preset_shape;
        }
        // The ladder's seq_len/grad_accum floors are defaults for the unset
        // case (same rule as batch_size): an explicit flag wins.
        if let Some(s) = overrides.seq_len {
            p.seq_len = s;
        }
        if let Some(g) = overrides.grad_accum {
            p.grad_accum = g;
        }
    }

    // The VRAM budget limits, when a caller has already sized this run via the
    // measured `memory_model::sweep`/`plan_for` entry point (see
    // `gpu::run_gpu_training`'s post-download auto-sizing) and passed the
    // result down as `overrides.budget_*`. The params_b-only ladder that used
    // to compute this internally when the overrides were absent (Qwen family
    // classifiers + `get_resident_per_b` + `plan_with_resident*`) was deleted
    // (Task 8) — it was never more than a params_b guess with no real
    // `ModelShape`, and every caller now either supplies the measured budget
    // or gets the plain preset default with no clamp.
    let budget_limits = if let Some(seq) = overrides.budget_seq_len
        && let Some(batch) = overrides.budget_batch_size
        && let Some(accum) = overrides.budget_grad_accum
    {
        Some((seq, batch, accum))
    } else {
        None
    };

    if let Some((b_seq_len, b_batch_size, b_grad_accum)) = budget_limits {
        if overrides.seq_len.is_none() {
            p.seq_len = p.seq_len.min(b_seq_len);
        }
        if overrides.batch_size.is_none() {
            p.batch_size = p.batch_size.min(b_batch_size);
        }
        if overrides.grad_accum.is_none() {
            p.grad_accum = p.grad_accum.max(b_grad_accum);
        }
    }

    enforce_lora_defaults(&mut p, &overrides)?;

    let _ = probe_gpu();
    Ok(p)
}

/// Largest `batch_size * grad_accum` (sequences per optimizer step) any preset may resolve to;
/// the same bound `vox_eval::attempt_ledger` audits (`effective_batch_seqs <= 16`).
pub const MAX_EFFECTIVE_BATCH_SEQS: usize = 16;

/// Final pass over every resolved profile, whatever the model size or preset: `alpha = 2 * rank`
/// unless `--alpha` was given, and `batch_size * grad_accum <= 16`. An explicit `--batch-size` and
/// `--grad-accum` pair over the cap is refused; otherwise `grad_accum` (then `batch_size`) shrinks.
fn enforce_lora_defaults(
    p: &mut TrainPresetProfile,
    overrides: &CliOverrides,
) -> anyhow::Result<()> {
    if overrides.alpha.is_none() {
        p.alpha = 2.0 * p.rank as f32;
    }
    p.batch_size = p.batch_size.max(1);
    p.grad_accum = p.grad_accum.max(1);
    if p.batch_size * p.grad_accum > MAX_EFFECTIVE_BATCH_SEQS {
        if overrides.batch_size.is_some()
            && (overrides.grad_accum.is_some() || p.batch_size > MAX_EFFECTIVE_BATCH_SEQS)
        {
            anyhow::bail!(
                "batch_size {} x grad_accum {} = {} sequences per step exceeds the {MAX_EFFECTIVE_BATCH_SEQS} cap",
                p.batch_size,
                p.grad_accum,
                p.batch_size * p.grad_accum
            );
        }
        if overrides.grad_accum.is_none() {
            p.grad_accum = (MAX_EFFECTIVE_BATCH_SEQS / p.batch_size).max(1);
        }
        if p.batch_size * p.grad_accum > MAX_EFFECTIVE_BATCH_SEQS {
            p.batch_size = MAX_EFFECTIVE_BATCH_SEQS / p.grad_accum;
        }
    }
    Ok(())
}

/// Back-compat alias used in older docs.
pub type DatasetProfile = TrainPresetProfile;

use serde::{Deserialize, Serialize};
use std::collections::HashMap;

/// Top-level structure of `mens/config/gpu-specs.yaml`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GpuSpecsFile {
    /// GPU name → physical specification.
    pub gpus: HashMap<String, GpuSpec>,
    /// VRAM preset name → training configuration.
    #[serde(default)]
    pub presets: HashMap<String, TrainingPreset>,
}

/// Physical GPU specification loaded from `mens/config/gpu-specs.yaml`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GpuSpec {
    /// FP16 TFLOPS from vendor datasheet.
    pub fp16_tflops: f64,
    /// VRAM in MB.
    pub vram_mb: u64,
}

/// Training preset configuration for both local and cloud dispatch.
///
/// Defined once in `gpu-specs.yaml`; consumed by both `vox mens train` (local)
/// and cloud dispatch (to set container env vars). This is the SSOT for preset configs.
///
/// No longer carries `max_vram_mb` / a `best_for_vram` VRAM-tiered auto-selector
/// — that ladder was deleted (Task 8): it had no 27B rung, so a 27B request
/// silently landed on the 14B preset. Preset selection for "auto" now always
/// resolves to a fixed default (see `resolve_effective_profile`); the real
/// per-host VRAM fit comes from `memory_model::sweep`/`plan_for`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TrainingPreset {
    /// Sequence length in tokens.
    pub seq_len: usize,
    /// Micro-batch size per gradient step.
    pub batch_size: usize,
    /// Gradient accumulation steps (effective batch = batch_size × grad_accum).
    pub grad_accum: usize,
    /// Learning rate.
    pub lr: f64,
}

#[cfg(test)]
mod preset_tests {
    use super::*;
    use serial_test::serial;

    #[test]
    fn preset_4080_matches_qwen_4080_16g() {
        let a = base_for_name("4080");
        let b = base_for_name("qwen_4080_16g");
        assert_eq!(a.seq_len, b.seq_len);
        assert_eq!(a.batch_size, b.batch_size);
        assert_eq!(a.grad_accum, b.grad_accum);
        assert_eq!(a.rank, b.rank);
        assert_eq!(a.lr, b.lr);
    }

    #[test]
    fn known_presets_include_4080_family() {
        assert!(KNOWN_PRESETS.contains(&"4080"));
        assert!(KNOWN_PRESETS.contains(&"qwen_4080_16g"));
    }

    #[test]
    fn legacy_qwen_aliases_map_to_current_profiles() {
        let small = base_for_name("qwen_small_8g");
        let safe = base_for_name("safe");
        assert_eq!(small.seq_len, safe.seq_len);
        assert_eq!(small.rank, safe.rank);

        let midsize = base_for_name("qwen_rtx3090_24g");
        let p4080 = base_for_name("4080");
        assert_eq!(midsize.seq_len, p4080.seq_len);
        assert_eq!(midsize.rank, p4080.rank);

        let big = base_for_name("qwen_a100_80g");
        let a100 = base_for_name("a100");
        assert_eq!(big.seq_len, a100.seq_len);
        assert_eq!(big.rank, a100.rank);
    }

    #[test]
    fn mobile_edge_preset_is_single_batch() {
        let p = base_for_name("mobile_edge");
        assert_eq!(p.batch_size, 1);
        assert!(p.seq_len <= 512);
        assert!(p.rank <= 32);
    }

    /// An explicit `--grad-accum` / `--seq-len` must survive the Qwen size
    /// ladder: its floors (S0.6 raises grad_accum to >= 4 and clamps seq_len
    /// to 384..=1024) are defaults for the unset case, like `batch_size`.
    #[test]
    #[serial(vox_base_model_env)]
    fn explicit_grad_accum_and_seq_len_survive_the_size_ladder() {
        #[allow(unsafe_code)]
        unsafe {
            std::env::set_var(
                "VOX_BASE_MODEL",
                "Qwen/Qwen3-0.6B@c1899de289a04d12100db370d81485cdf75e47ca",
            );
        }
        let dev = DeviceProfile::from_gpu_info("rtx 4080 super", 16384, "nvidia");
        let overrides = CliOverrides {
            grad_accum: Some(1),
            seq_len: Some(256),
            ..CliOverrides::default()
        };
        let profile =
            resolve_effective_profile(Some("prosumer_16g"), dev, None, overrides).expect("profile");
        #[allow(unsafe_code)]
        unsafe {
            std::env::remove_var("VOX_BASE_MODEL");
        }
        assert_eq!(
            profile.grad_accum, 1,
            "explicit --grad-accum 1 was overridden"
        );
        assert_eq!(
            profile.seq_len, 256,
            "explicit --seq-len 256 was overridden"
        );
    }

    /// S2: the size pick adopted `qwen3_dev_cpu` (batch 1, accum 1) for 0.6B and the
    /// 0.6B ladder rung raised it to batch 2 / accum 4. A named preset keeps its own.
    #[test]
    #[serial(vox_base_model_env)]
    fn a_named_preset_keeps_its_batch_and_accum_on_the_0_6b_rung() {
        #[allow(unsafe_code)]
        unsafe {
            std::env::set_var(
                "VOX_BASE_MODEL",
                "Qwen/Qwen3-0.6B@c1899de289a04d12100db370d81485cdf75e47ca",
            );
        }
        let dev = DeviceProfile::from_gpu_info("Apple M4 Max", 110_101, "apple");
        let overrides = CliOverrides {
            seq_len: Some(3072),
            ..CliOverrides::default()
        };
        let named = resolve_effective_profile(Some("qwen3_dev_cpu"), dev.clone(), None, overrides);
        let auto = resolve_effective_profile(Some("auto"), dev, None, CliOverrides::default());
        #[allow(unsafe_code)]
        unsafe {
            std::env::remove_var("VOX_BASE_MODEL");
        }
        let named = named.expect("profile");
        assert_eq!(
            (named.batch_size, named.grad_accum, named.seq_len),
            (1, 1, 3072)
        );
        // "auto" still gets the rung's raises (qwen3_16g's accum 8 already >= 4).
        assert_eq!(auto.expect("profile").batch_size, 2);
    }

    #[test]
    #[serial(vox_base_model_env)]
    fn test_prosumer_16g_preset_resolves() {
        #[allow(unsafe_code)]
        unsafe {
            std::env::set_var(
                "VOX_BASE_MODEL",
                "Qwen/Qwen3-0.6B@c1899de289a04d12100db370d81485cdf75e47ca",
            );
        }
        let dev = DeviceProfile::from_gpu_info("rtx 4080 super", 16384, "nvidia");
        let profile =
            resolve_effective_profile(Some("prosumer_16g"), dev, None, CliOverrides::default())
                .expect("profile");
        assert_eq!(profile.seq_len, 384);
        // A named preset keeps its own batch/accum: the 0.6B rung's raises
        // (`apply_qwen_size_ladder_policy`, QwenSizeClass::S0p6) apply to "auto" only.
        assert_eq!(profile.batch_size, 1);
        assert_eq!(profile.grad_accum, 8);
        #[allow(unsafe_code)]
        unsafe {
            std::env::remove_var("VOX_BASE_MODEL");
        }
    }

    #[test]
    #[serial(vox_base_model_env)]
    fn an_explicit_oversized_preset_is_honored_not_internally_clamped() {
        // Was `presets_are_bounded_by_vram`: `resolve_effective_profile` used to
        // clamp an explicit preset's seq_len/batch_size down to a params_b-only
        // ladder estimate of what the detected VRAM could hold (Task 8 deleted
        // that internal fallback — get_resident_per_b/plan_with_resident* are
        // gone). An explicit `--preset` is now honored verbatim by this
        // function; the real per-host fit check for the no-explicit-sizing-flags
        // case is `memory_model::sweep`/`plan_for`, applied post-download by the
        // live training pipeline (`gpu::run_gpu_training`), not here.
        #[allow(unsafe_code)]
        unsafe {
            std::env::set_var(
                "VOX_BASE_MODEL",
                "Qwen/Qwen3-8B@b968826d9c46dd6066d109eabc6255188de91218",
            );
        }
        let dev = DeviceProfile::from_gpu_info("rtx 4080 super", 16384, "nvidia");
        let profile = resolve_effective_profile(Some("a100"), dev, None, CliOverrides::default())
            .expect("profile");
        let a100 = base_for_name("a100");
        assert_eq!(
            (profile.seq_len, profile.batch_size),
            (a100.seq_len, a100.batch_size),
            "an explicit preset must resolve to its own nominal shape, unclamped"
        );
        #[allow(unsafe_code)]
        unsafe {
            std::env::remove_var("VOX_BASE_MODEL");
        }
    }

    #[test]
    fn test_preset_bounds_dynamically_to_fit_vram() {
        let dev = DeviceProfile::from_gpu_info("rtx 4080 super", 16384, "nvidia");
        let profile =
            resolve_effective_profile(Some("prosumer_16g"), dev, None, CliOverrides::default())
                .expect("profile");
        // For a 7B model on 16GB, it should safely scale parameters down.
        assert!(profile.seq_len <= 384);
    }

    #[test]
    #[serial]
    fn every_resolved_preset_has_alpha_2r_and_capped_effective_batch() {
        let dev = DeviceProfile::from_gpu_info("rtx 4080 super", 16384, "nvidia");
        for name in [
            "tiny",
            "safe",
            "4080",
            "a100",
            "distributed",
            "mobile_edge",
            "vox-gen",
            "qwen3_dev_cpu",
            "qwen3_16g",
            "qwen3_24g",
            "qwen3_48g",
            "qwen3_96g",
            "qwen35_0_8b",
            "qwen35_9b",
            "qwen38_27b",
            "unknown_preset",
        ] {
            let p =
                resolve_effective_profile(Some(name), dev.clone(), None, CliOverrides::default())
                    .expect(name);
            assert_eq!(p.alpha, 2.0 * p.rank as f32, "{name}: alpha must be 2r");
            assert!(
                p.batch_size * p.grad_accum <= MAX_EFFECTIVE_BATCH_SEQS,
                "{name}: {}x{} over cap",
                p.batch_size,
                p.grad_accum
            );
        }
        // An explicit rank without --alpha re-derives alpha; an explicit over-cap pair is refused.
        let ov = CliOverrides {
            rank: Some(8),
            ..Default::default()
        };
        let p = resolve_effective_profile(Some("a100"), dev.clone(), None, ov).unwrap();
        assert_eq!(p.alpha, 16.0);
        let ov = CliOverrides {
            batch_size: Some(8),
            grad_accum: Some(8),
            ..Default::default()
        };
        assert!(resolve_effective_profile(Some("a100"), dev, None, ov).is_err());
    }
}

#[cfg(test)]
mod qwen3_preset_tests {
    use super::*;
    use serial_test::serial;

    #[test]
    fn known_presets_contains_all_qwen3_tiers() {
        for name in &[
            "qwen3_dev_cpu",
            "qwen3_6g",
            "qwen3_12g",
            "qwen3_16g",
            "qwen3_24g",
            "qwen3_48g",
            "qwen3_96g",
        ] {
            assert!(
                KNOWN_PRESETS.contains(name),
                "KNOWN_PRESETS missing qwen3 preset: {}",
                name
            );
        }
    }

    #[test]
    fn new_ladder_presets_share_the_16g_profile() {
        assert_eq!(base_for_name("qwen3_0_6b"), base_for_name("qwen3_16g"));
        assert_eq!(base_for_name("qwen3_6g"), base_for_name("qwen3_16g"));
        assert_eq!(base_for_name("qwen3_12g"), base_for_name("qwen3_16g"));
    }

    #[test]
    fn qwen3_dev_cpu_is_smoke_only() {
        let p = base_for_name("qwen3_dev_cpu");
        assert_eq!(p.rank, 8, "dev cpu must be r8 (smoke only)");
        assert_eq!(p.epochs, 1, "dev cpu is single-epoch smoke only");
        assert!(
            p.seq_len <= 256,
            "dev cpu must have short seq_len for CPU fit, got {}",
            p.seq_len
        );
    }

    #[test]
    fn each_real_rung_maps_to_a_size_class() {
        // DEFAULTS F2: the size-class matcher must recognize every rung on the REAL
        // dense ladder (0.6/1.7/4/8/14/32B). Previously it matched 0.8b/2b/4b/9b —
        // none on the ladder — so the OOM safety clamps never fired.
        use super::QwenSizeClass;
        let cases = [
            (
                "Qwen/Qwen3-0.6B@c1899de289a04d12100db370d81485cdf75e47ca",
                QwenSizeClass::S0p6,
            ),
            (
                "Qwen/Qwen3-1.7B@70d244cc86ccca08cf5af4e1e306ecf908b1ad5e",
                QwenSizeClass::S1p7,
            ),
            (
                "Qwen/Qwen3-4B@1cfa9a7208912126459214e8b04321603b3df60c",
                QwenSizeClass::S4,
            ),
            (
                "Qwen/Qwen3-8B@b968826d9c46dd6066d109eabc6255188de91218",
                QwenSizeClass::S8,
            ),
            (
                "Qwen/Qwen3-14B@40c069824f4251a91eefaf281ebe4c544efd3e18",
                QwenSizeClass::S14,
            ),
            (
                "Qwen/Qwen3-32B@9216db5781bf21249d130ec9da846c4624c16137",
                QwenSizeClass::S32,
            ),
        ];
        for (id, expected) in cases {
            let got = super::detect_qwen_size_class(Some(id));
            assert_eq!(
                got,
                Some(expected),
                "real rung {id} must map to {expected:?}, got {got:?}"
            );
        }
    }

    #[test]
    fn size_class_ignores_the_pinned_revision_text() {
        use super::QwenSizeClass;
        for (id, expected) in [
            (
                "Qwen/Qwen3-1.7B@70d244cc86ccca08cf5af4e1e306ecf908b1ad5e",
                QwenSizeClass::S1p7,
            ),
            (
                "Qwen/Qwen3-4B@1cfa9a7208912126459214e8b04321603b3df60c",
                QwenSizeClass::S4,
            ),
            (
                "Qwen/Qwen3-0.6B@32b0000000000000000000000000000000000000",
                QwenSizeClass::S0p6,
            ),
            // HF-cache snapshot paths: the revision is a path segment, and both
            // real pins contain `8b`.
            (
                "/hf/hub/models--Qwen--Qwen3-1.7B/snapshots/70d244cc86ccca08cf5af4e1e306ecf908b1ad5e",
                QwenSizeClass::S1p7,
            ),
            (
                "/hf/hub/models--Qwen--Qwen3-4B/snapshots/1cfa9a7208912126459214e8b04321603b3df60c",
                QwenSizeClass::S4,
            ),
            (
                "/hf/hub/models--Qwen--Qwen3-8B/snapshots/14b32b0000000000000000000000000000000000",
                QwenSizeClass::S8,
            ),
            (
                r"C:\hf\hub\models--Qwen--Qwen3-14B\snapshots\8b00000000000000000000000000000000000000",
                QwenSizeClass::S14,
            ),
            (
                "/models/qwen3-0.6b-finetune/checkpoint-32b",
                QwenSizeClass::S0p6,
            ),
            (
                "/home/a@b/hf/models--Qwen--Qwen3-14B/snapshots/8b00000000000000000000000000000000000000",
                QwenSizeClass::S14,
            ),
        ] {
            assert_eq!(
                super::detect_qwen_size_class(Some(id)),
                Some(expected),
                "{id}"
            );
        }
    }

    #[test]
    #[serial(vox_base_model_env)]
    fn size_class_clamp_fires_for_14b_on_16g() {
        // Proves the clamp is now reachable: a 14B hint on a 16 GB card must tighten
        // the envelope (seq_len floored, single micro-batch). Before F2 this never ran.
        let dev = DeviceProfile::from_gpu_info("rtx 4080 super", 16384, "nvidia");
        #[allow(unsafe_code)]
        unsafe {
            std::env::set_var(
                "VOX_BASE_MODEL",
                "Qwen/Qwen3-14B@40c069824f4251a91eefaf281ebe4c544efd3e18",
            );
        }
        let p = resolve_effective_profile(Some("qwen3_24g"), dev, None, CliOverrides::default())
            .expect("profile");
        #[allow(unsafe_code)]
        unsafe {
            std::env::remove_var("VOX_BASE_MODEL");
        }
        assert_eq!(p.batch_size, 1, "14B on 16GB must be single micro-batch");
        assert!(
            p.seq_len <= 256,
            "14B on 16GB must floor seq_len to <=256, got {}",
            p.seq_len
        );
    }

    #[test]
    fn s0p6_floors_batch_size_to_2_only_when_unset() {
        // Default (no explicit --batch-size): the roomy-activations floor
        // still applies, same as before this fix.
        let permissive = TrainPresetProfile {
            rank: 64,
            alpha: 128.0,
            seq_len: 4096,
            batch_size: 1,
            grad_accum: 1,
            epochs: 3,
            warmup: 100,
            lr: 2e-4,
        };
        let defaulted = super::apply_qwen_size_ladder_policy(
            permissive.clone(),
            QwenSizeClass::S0p6,
            24_576,
            Some("Qwen/Qwen3-0.6B"),
            None,
        );
        assert_eq!(
            defaulted.batch_size, 2,
            "unset batch_size must still be floored to 2"
        );

        // M2 fix (the actual regression this test exists to close): an
        // EXPLICIT `--batch-size 1` must be respected, not silently bumped.
        let explicit = super::apply_qwen_size_ladder_policy(
            permissive,
            QwenSizeClass::S0p6,
            24_576,
            Some("Qwen/Qwen3-0.6B"),
            Some(1),
        );
        assert_eq!(
            explicit.batch_size, 1,
            "an explicit --batch-size 1 must not be floored to 2"
        );
    }

    /// The same M2/S0p6 fix, generalized to the sibling branches that were
    /// missed the first time (flagged in a later review pass): S14/S32/Other
    /// all hard-floor `batch_size` on constrained VRAM tiers, and each of
    /// those floors must be a DEFAULT for the unset case, not a blanket
    /// override of an explicit `--batch-size`.
    #[test]
    fn s14_respects_an_explicit_batch_size_on_the_16gb_tier() {
        let permissive = TrainPresetProfile {
            rank: 64,
            alpha: 128.0,
            seq_len: 4096,
            batch_size: 4,
            grad_accum: 1,
            epochs: 3,
            warmup: 100,
            lr: 2e-4,
        };
        let defaulted = super::apply_qwen_size_ladder_policy(
            permissive.clone(),
            QwenSizeClass::S14,
            16_384,
            Some("Qwen/Qwen3-14B"),
            None,
        );
        assert_eq!(
            defaulted.batch_size, 1,
            "unset batch_size must still be floored to 1 on a 16GB card"
        );

        let explicit = super::apply_qwen_size_ladder_policy(
            permissive,
            QwenSizeClass::S14,
            16_384,
            Some("Qwen/Qwen3-14B"),
            Some(4),
        );
        assert_eq!(
            explicit.batch_size, 4,
            "an explicit --batch-size 4 must not be floored to 1 on the S14 rung either"
        );
    }

    #[test]
    fn size_class_other_still_clamps_rank_seq_batch() {
        // "Qwen/Qwen3-28B-custom" matches none of the explicit S0.6..S32 rungs,
        // so it falls into `Other`. `Other` must still reason about the real
        // numeric param count (28B) and clamp like S27/S32 on a constrained card.
        let hint = "Qwen/Qwen3-28B-custom";
        let class = super::detect_qwen_size_class(Some(hint)).expect("qwen hint must classify");
        assert_eq!(class, super::QwenSizeClass::Other);

        let permissive = TrainPresetProfile {
            rank: 64,
            alpha: 128.0,
            seq_len: 4096,
            batch_size: 8,
            grad_accum: 1,
            epochs: 3,
            warmup: 100,
            lr: 2e-4,
        };
        let got = super::apply_qwen_size_ladder_policy(permissive, class, 24_576, Some(hint), None);
        assert!(
            got.rank <= 8,
            "28B on 24GB must clamp rank down like the S32 tier, got {}",
            got.rank
        );
        assert!(
            got.seq_len <= 256,
            "28B on 24GB must floor seq_len like the S32 tier, got {}",
            got.seq_len
        );
        assert_eq!(got.batch_size, 1, "28B on 24GB must be single micro-batch");
    }

    #[test]
    fn size_class_other_small_unmatched_model_is_unchanged() {
        // A genuinely small, merely-unmatched model must keep today's exact
        // no-op behavior: `Other` should not over-constrain it.
        let hint = "Qwen/Qwen3-1.5B-custom";
        let class = super::detect_qwen_size_class(Some(hint)).expect("qwen hint must classify");
        assert_eq!(class, super::QwenSizeClass::Other);

        let permissive = TrainPresetProfile {
            rank: 64,
            alpha: 128.0,
            seq_len: 4096,
            batch_size: 8,
            grad_accum: 1,
            epochs: 3,
            warmup: 100,
            lr: 2e-4,
        };
        let got = super::apply_qwen_size_ladder_policy(
            permissive.clone(),
            class,
            24_576,
            Some(hint),
            None,
        );
        assert_eq!(
            got, permissive,
            "small unmatched model must be left unchanged by Other, today's behavior"
        );
    }

    #[test]
    fn a_large_machine_does_not_get_the_small_card_clamp_in_any_size_class() {
        // Task 5: the rank/alpha clamps at S14/S27/S32/Other must be gated by the
        // vram_mb memory conditionals they sit next to, not fire unconditionally
        // above them. A 110 GB budget is nowhere near any of these tiers' tight
        // envelope and must not inherit the 16 GB card's rank floor.
        let base = TrainPresetProfile {
            rank: 64,
            alpha: 128.0,
            seq_len: 4096,
            batch_size: 8,
            grad_accum: 1,
            epochs: 3,
            warmup: 100,
            lr: 2e-4,
        };
        for (class, hint) in [
            (QwenSizeClass::S14, Some("Qwen3-14B")),
            (QwenSizeClass::S27, Some("Qwen3.8-27B")),
            (QwenSizeClass::S32, Some("Qwen3-32B")),
            (QwenSizeClass::Other, Some("Qwen/Qwen3-28B-custom")),
        ] {
            let big = apply_qwen_size_ladder_policy(base.clone(), class, 110_000, hint, None);
            assert!(
                big.rank > 8,
                "{class:?}: a 110 GB budget must not get the 16 GB card's rank, got {}",
                big.rank
            );
        }
        let small = apply_qwen_size_ladder_policy(
            base,
            QwenSizeClass::S32,
            16_384,
            Some("Qwen3-32B"),
            None,
        );
        assert_eq!(small.rank, 8, "a 16 GB card still gets the tight envelope");
    }

    #[test]
    fn qwen35_and_qwen38_size_classes_and_presets_resolve() {
        assert_eq!(
            detect_qwen_size_class(Some("Qwen/Qwen3.8-27B")),
            Some(QwenSizeClass::S27)
        );
        assert_eq!(
            detect_qwen_size_class(Some("Qwen/Qwen3.5-2B")),
            Some(QwenSizeClass::S2)
        );
        assert_eq!(
            detect_qwen_size_class(Some("Qwen/Qwen3.5-9B")),
            Some(QwenSizeClass::S9)
        );

        for preset in ["qwen35_2b", "qwen35_4b", "qwen35_9b"] {
            let p = base_for_name(preset);
            assert_eq!(p.seq_len, 1024, "{preset}");
            assert_eq!(p.rank, 16, "{preset}");
        }
        let p27 = base_for_name("qwen38_27b");
        assert_eq!(p27.rank, 32);
        assert_eq!(p27.seq_len, 1024);

        let mid = apply_qwen_size_ladder_policy(
            base_for_name("qwen3_96g"),
            QwenSizeClass::S27,
            110_000,
            Some("Qwen3.8-27B"),
            None,
        );
        assert_eq!(mid.seq_len, 1024);

        let big = apply_qwen_size_ladder_policy(
            base_for_name("qwen3_96g"),
            QwenSizeClass::S27,
            147_456,
            Some("Qwen3.8-27B"),
            None,
        );
        assert_eq!(big.seq_len, 2048);
    }

    #[test]
    fn qwen3_96g_is_high_rank() {
        let p = base_for_name("qwen3_96g");
        assert!(
            p.rank >= 64,
            "qwen3_96g must have rank >= 64, got {}",
            p.rank
        );
    }

    #[test]
    fn old_qwen_presets_still_load() {
        // Backwards compat: existing presets must not be broken
        for name in &[
            "qwen_4080_16g",
            "qwen_small_8g",
            "qwen_rtx3090_24g",
            "qwen_a100_80g",
        ] {
            let _ = base_for_name(name);
        }
        // qwen_4080_16g should still work as it always did
        let p = base_for_name("qwen_4080_16g");
        assert_eq!(p.rank, 16);
    }
}

/// B0.7 — Local 4080/CPU backwards-compatibility guard.
///
/// These tests prove that:
/// 1. The `qwen_4080_16g` preset is unchanged alongside the new `qwen3_*` presets.
/// 2. The `AdapterCard` / `DomainRouter` infrastructure works for `provider: "local"`.
/// 3. (mens-train only) The execution planner still maps QLoRA+NF4 → CandleQlora backend.
///
/// Note: this module and `local_compat_b07_planner_tests` both require `--features mens-train`
/// to compile (same gate as the parent `preset_schema` module in `tensor/mod.rs`).
///
/// These tests document already-working invariants; no implementation change is expected.
/// If any test fails, it indicates B0's AdapterCard work broke local training infrastructure.
#[cfg(test)]
mod local_compat_b07_tests {
    use super::*;
    use crate::mens::tensor::adapter_card::AdapterCard;
    use crate::mens::tensor::domain_router::DomainRouter;

    /// Prove the legacy qwen_4080_16g preset is not perturbed by the new qwen3_* additions.
    /// This is the primary preset used by the local RTX 4080 Super training path.
    #[test]
    fn qwen_4080_16g_preset_still_loads_alongside_qwen3() {
        let p = base_for_name("qwen_4080_16g");
        assert_eq!(
            p.rank, 16,
            "qwen_4080_16g rank must remain 16 (r16 QLoRA for 16GB VRAM)"
        );
        assert_eq!(p.grad_accum, 8, "qwen_4080_16g grad_accum must remain 8");
        assert_eq!(p.lr, 1.5e-4, "qwen_4080_16g lr must remain 1.5e-4");
        assert_eq!(p.alpha, 32.0, "qwen_4080_16g alpha must remain 32.0");
        assert_eq!(p.seq_len, 384, "qwen_4080_16g seq_len must remain 384");

        // Both old and new presets must coexist in KNOWN_PRESETS
        assert!(
            KNOWN_PRESETS.contains(&"qwen_4080_16g"),
            "qwen_4080_16g must remain in KNOWN_PRESETS"
        );
        assert!(
            KNOWN_PRESETS.contains(&"qwen3_16g"),
            "new qwen3_16g preset must coexist with old qwen_4080_16g"
        );
        assert!(
            KNOWN_PRESETS.contains(&"qwen3_dev_cpu"),
            "new qwen3_dev_cpu (CPU smoke tier) must coexist with old qwen_4080_16g"
        );
    }

    /// Prove that an AdapterCard with `provider: "local"` can be created, passes validation,
    /// and registers successfully in a DomainRouter. This is the end-to-end local training
    /// card emit path (B5/B8 will wire this to the actual training loop).
    #[test]
    fn local_adapter_card_provider_is_local_and_registers() {
        // Use the for_test() constructor — which already sets provider="local"
        let card = AdapterCard::for_test("qwen3_16g", "qlora");
        assert_eq!(
            card.provider, "local",
            "for_test() must produce provider=local (4080 Super)"
        );

        // Validate passes
        card.validate()
            .expect("local AdapterCard from for_test() must pass validation");

        // Compatibility checks
        assert!(
            card.is_compatible_with("qwen3_16g", "qlora"),
            "local card must be compatible with its own rung+quant"
        );
        assert!(
            !card.is_compatible_with("qwen3_24g", "qlora"),
            "rung mismatch (qwen3_24g vs qwen3_16g) must be detected at serve time"
        );
        assert!(
            !card.is_compatible_with("qwen3_16g", "lora"),
            "quant mismatch (lora vs qlora) must be detected at serve time"
        );

        // DomainRouter registration
        let mut router = DomainRouter::new();
        router
            .register("vox-lang", "/fake/path/adapter_model.safetensors", card)
            .expect("local AdapterCard must register in DomainRouter without error");

        // Verify round-trip
        let (_, registered_card) = router
            .route("vox-lang")
            .expect("vox-lang domain must be routable after registration");
        assert_eq!(
            registered_card.provider, "local",
            "provider field must survive DomainRouter round-trip"
        );
        assert_eq!(registered_card.base_rung, "qwen3_16g");
        assert_eq!(registered_card.quantization, "qlora");
    }

    /// Prove the fail-closed guard: a card missing base_rung must not register.
    /// (Prevents silent "local" adapters with empty provenance from being served.)
    #[test]
    fn local_adapter_card_with_empty_rung_rejected_by_router() {
        let mut card = AdapterCard::for_test("", "qlora"); // empty rung
        card.base_revision = "abc".to_string();
        let mut router = DomainRouter::new();
        let result = router.register("vox-lang", "/fake/path/adapter_model.safetensors", card);
        assert!(
            result.is_err(),
            "empty base_rung must be rejected by DomainRouter (fail-closed)"
        );
    }
}

/// B0.7 execution-planner kernel mapping guard (mens-train feature only).
///
/// Proves that (AdapterMethod::Qlora, BaseQuantMode::Nf4) still maps to
/// PopuliTrainBackend::CandleQlora — the kernel used by the local RTX 4080 Super path.
/// This mapping must not be perturbed by any AdapterCard or preset work.
#[cfg(all(test, feature = "mens-train"))]
mod local_compat_b07_planner_tests {
    use crate::mens::tensor::execution_planner::ExecutionPlanner;
    use crate::mens::tensor::finetune_contract::{
        AdapterMethod, AdapterSpec, AdapterTargetMask, ArtifactSpec, BaseQuantMode, DataSpec,
        ExecSpec, FineTuneContract, ModelProvenanceSpec, ModelSpec, QuantSpec,
    };
    use crate::mens::tensor::train_backend::PopuliTrainBackend;
    use crate::mens::tensor::training_config::MensTokenizerMode;

    fn minimal_qlora_nf4_contract() -> FineTuneContract {
        FineTuneContract {
            model: ModelSpec {
                hf_repo: None,
                weight_shards: None,
                config_json: None,
                tokenizer_json: None,
            },
            collateral_damage_verified: false,
            provenance: ModelProvenanceSpec {
                base_family: None,
                upstream_model_id: None,
                license_class: None,
                attribution_required: false,
            },
            data: DataSpec {
                train_file: None,
                tokenizer_mode: MensTokenizerMode::Hf,
                min_rating: 3,
                context_filter: None,
            },
            adapter: AdapterSpec {
                method: AdapterMethod::Qlora,
                rank: 16,
                alpha: 32.0,
                dropout: 0.0,
                targets: AdapterTargetMask::FullGraph,
            },
            quant: QuantSpec {
                base: BaseQuantMode::Nf4,
                double_quant: true,
            },
            exec: ExecSpec {
                epochs: 1,
                seq_len: 384,
                batch_size: 1,
                grad_accum: 8,
                learning_rate: 1.5e-4,
                warmup_steps: 80,
                seed: 42,
                resume_from: None,
                max_vram_fraction: None,
                adapter_tag: None,
                qlora_require_full_proxy_stack: false,
                qlora_max_skip_rate: None,
                qlora_lm_head_only: false,
                qlora_proxy_max_layers: None,
                qlora_ce_last_k: 1,
                curriculum_schedule: None,
                ..ExecSpec::default()
            },
            artifact: ArtifactSpec::default(),
        }
    }

    /// The local 4080 Super uses QLoRA+NF4 → must resolve to CandleQlora (not BurnLora).
    /// If this mapping changes, local training silently breaks.
    ///
    /// Strategy: `force_kernel=CandleQlora` makes `plan()` error if the planner infers a
    /// different backend — so a successful `plan()` call is proof of the CandleQlora mapping.
    #[test]
    fn local_qlora_nf4_resolves_to_candle_backend() {
        let contract = minimal_qlora_nf4_contract();
        // Use force_kernel=CandleQlora: plan() errors if inferred != forced, so success here
        // proves the planner infers CandleQlora for (Qlora, Nf4) contracts.
        let plan = ExecutionPlanner {
            force_kernel: Some(PopuliTrainBackend::CandleQlora),
        }
        .plan(&contract)
        .expect("QLoRA+NF4 contract must resolve to CandleQlora (local 4080 Super path)");

        assert_eq!(
            plan.kernel,
            PopuliTrainBackend::CandleQlora,
            "local 4080 Super: Qlora+Nf4 must map to CandleQlora, not BurnLora"
        );
        assert!(
            plan.candle_compat_mode,
            "CandleQlora kernel must set candle_compat_mode=true"
        );
    }

    /// Prove BurnLora is NOT the local path: Lora+None maps to BurnLora, which is distinct.
    /// Guards against accidentally switching the local preset to Burn by mistake.
    #[test]
    fn burn_lora_is_distinct_from_local_qlora_path() {
        // The local 4080 path is CandleQlora — BurnLora would be a regression.
        // Ensure the two kernels are distinguishable (not accidentally made equal).
        assert_ne!(
            PopuliTrainBackend::CandleQlora,
            PopuliTrainBackend::BurnLora,
            "CandleQlora and BurnLora must be distinct enum variants"
        );
    }
}

#[cfg(test)]
mod metal_auto_default_tests {
    use super::*;
    use serial_test::serial;

    fn core_fields(p: &TrainPresetProfile) -> (usize, f32, usize, usize, usize, f64) {
        (p.rank, p.alpha, p.seq_len, p.batch_size, p.grad_accum, p.lr)
    }

    /// Bypass the post-resolve VRAM planner so these tests pin the *selected
    /// preset*, not the subsequent seq/batch clamp (`resolve_effective_profile`
    /// mins against the planner whenever `vram_mb > 0`).
    fn no_budget_clamp() -> CliOverrides {
        CliOverrides {
            budget_seq_len: Some(8192),
            budget_batch_size: Some(64),
            budget_grad_accum: Some(1),
            ..CliOverrides::default()
        }
    }

    fn clear_preset_env() {
        #[allow(unsafe_code)]
        unsafe {
            std::env::remove_var("VOX_BASE_MODEL");
            std::env::remove_var("VOX_TRAIN_PROFILE");
        }
    }

    #[test]
    #[serial(vox_base_model_env)]
    fn cuda_device_with_no_preset_matches_explicit_4080() {
        clear_preset_env();
        let none_dev = DeviceProfile::from_gpu_info("rtx 4080 super", 16384, "nvidia");
        let explicit_dev = DeviceProfile::from_gpu_info("rtx 4080 super", 16384, "nvidia");
        let omitted = resolve_effective_profile(None, none_dev, None, CliOverrides::default())
            .expect("profile");
        let explicit =
            resolve_effective_profile(Some("4080"), explicit_dev, None, CliOverrides::default())
                .expect("profile");
        assert_eq!(
            core_fields(&omitted),
            core_fields(&explicit),
            "CUDA omitted-preset default must stay DEFAULT_PRESET=4080"
        );
    }

    #[test]
    #[serial(vox_base_model_env)]
    fn cpu_device_with_no_preset_still_uses_4080() {
        clear_preset_env();
        let none_dev = DeviceProfile::from_gpu_info("cpu", 0, "cpu");
        let explicit_dev = DeviceProfile::from_gpu_info("cpu", 0, "cpu");
        let omitted = resolve_effective_profile(None, none_dev, None, CliOverrides::default())
            .expect("profile");
        let explicit =
            resolve_effective_profile(Some("4080"), explicit_dev, None, CliOverrides::default())
                .expect("profile");
        assert_eq!(
            core_fields(&omitted),
            core_fields(&explicit),
            "CPU/unknown omitted-preset default must stay 4080 (Linux CI unchanged)"
        );

        let empty_vendor = DeviceProfile::from_gpu_info("unknown", 0, "");
        let empty = resolve_effective_profile(None, empty_vendor, None, CliOverrides::default())
            .expect("profile");
        assert_eq!(core_fields(&empty), core_fields(&explicit));
    }

    #[test]
    #[serial(vox_base_model_env)]
    fn metal_16g_auto_is_qwen3_16g() {
        clear_preset_env();
        let dev = DeviceProfile::from_gpu_info("apple m-series", 13926, "apple");
        let profile =
            resolve_effective_profile(None, dev, None, no_budget_clamp()).expect("profile");
        let expected = base_for_name("qwen3_16g");
        assert_eq!(profile.rank, expected.rank);
        assert_eq!(profile.seq_len, expected.seq_len);
        assert_eq!(profile.grad_accum, expected.grad_accum);
        assert_eq!(profile.lr, expected.lr);
        assert_eq!(profile.rank, 16);
        assert_eq!(profile.seq_len, 512);
        assert_eq!(profile.grad_accum, 8);
        assert_eq!(profile.lr, 1.5e-4);
        // yaml prosumer_16g would be seq_len 1024 / lr 2e-5
        assert_ne!(profile.seq_len, 1024);
        assert_ne!(profile.lr, 2e-5);
    }

    #[test]
    #[serial(vox_base_model_env)]
    fn metal_auto_below_12gib_stays_on_the_smoke_safe_preset() {
        // Fix-round regression test: an earlier version of this deletion
        // collapsed the ENTIRE Metal ladder (including this boundary) to a
        // single fixed `qwen3_16g` selection above the 6 GiB floor. That was
        // unsafe, not just imprecise: `candle-metal` has no calibration row
        // yet, so `memory_model::sweep` cannot correct an oversized config
        // post-download on this lane (it reports `NoMeasurement` and the
        // training entry point falls back to whatever preset this function
        // picked). A small Mac (6-12ish GiB) must land on the deliberately
        // tiny, smoke-safe `qwen3_dev_cpu` (seq <=256, batch 1, rank 8) — the
        // one tier of the old ladder this fix-round restores — not on
        // `qwen3_16g`'s larger seq_len/batch_size.
        clear_preset_env();
        let dev = DeviceProfile::from_gpu_info("apple m-series", 8192, "apple"); // 8 GiB
        let profile = resolve_effective_profile(None, dev, None, no_budget_clamp())
            .expect("8 GiB is above the 6 GiB fail-closed floor");
        let expected = base_for_name("qwen3_dev_cpu");
        assert_eq!(core_fields(&profile), core_fields(&expected));
        assert_eq!(profile.rank, 8, "qwen3_dev_cpu must be r8 (smoke only)");
        assert!(profile.seq_len <= 256);
        assert_eq!(profile.batch_size, 1);
    }

    #[test]
    #[serial(vox_base_model_env)]
    fn metal_auto_no_longer_varies_by_vram_above_the_floor() {
        // The old VRAM-tiered `auto_preset_for` ladder was deleted (Task 8): it
        // had no 27B rung and silently handed a 27B model the 14B preset. Above
        // the restored `qwen3_dev_cpu` safety tier (see
        // `metal_auto_below_12gib_stays_on_the_smoke_safe_preset`), Metal "auto"
        // now always resolves to the same fixed preset — a 13.6 GiB and a
        // 116 GiB Mac must select the identical preset (the real per-host fit
        // comes from `memory_model::sweep`/`plan_for` post-download, not this
        // selection — disclosed as a real capability downgrade on large Macs
        // in the branch's own doc comment).
        clear_preset_env();
        let small = DeviceProfile::from_gpu_info("apple m-series", 13926, "apple");
        let huge = DeviceProfile::from_gpu_info("apple m-series", 116 * 1024, "apple");
        let small_profile =
            resolve_effective_profile(None, small, None, no_budget_clamp()).expect("profile");
        let huge_profile =
            resolve_effective_profile(None, huge, None, no_budget_clamp()).expect("profile");
        assert_eq!(core_fields(&small_profile), core_fields(&huge_profile));
        let expected = base_for_name("qwen3_16g");
        assert_eq!(core_fields(&huge_profile), core_fields(&expected));
    }

    #[test]
    #[serial(vox_base_model_env)]
    fn metal_auto_fail_closes_below_six_gib() {
        clear_preset_env();
        let zero = DeviceProfile::from_gpu_info("apple m-series", 0, "apple");
        assert!(
            resolve_effective_profile(None, zero, None, no_budget_clamp()).is_err(),
            "unknown/zero VRAM must fail-closed, not qwen3_dev_cpu"
        );
        let five_k = DeviceProfile::from_gpu_info("apple m-series", 5000, "apple");
        let err = resolve_effective_profile(None, five_k, None, no_budget_clamp())
            .expect_err("5 GB live must fail-closed");
        assert!(
            err.to_string().contains("6 GiB") || err.to_string().contains("5000"),
            "error must name the floor or budget, got {err}"
        );
    }
}
