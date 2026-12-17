//! Advisory VRAM-fit estimation for local model scoring (Task 2.6).
//!
//! No surveyed coding tool does hardware/VRAM capability gating before
//! recommending a local model. Vox has a real NVML probe
//! (`vox-plugin-nvml-probe`), which hosts load as a plugin and register here
//! as a [`VramProbe`]. This module turns it into a **soft ranking signal only**:
//!
//! - A model estimated not to fit is deprioritized in scoring, never removed
//!   from candidates or hard-blocked. The estimate can be wrong — unusual
//!   setups, other GPU-using processes, quantizations Vox doesn't model.
//! - Non-NVIDIA hardware (Apple Silicon, AMD, integrated/no GPU) and any NVML
//!   failure (`ProbeError::LibraryUnavailable`, no device, etc.) must degrade
//!   to [`VramFit::Unknown`], which contributes **zero** score effect — never
//!   treated as an error, never defaulted to "fits" or "doesn't fit".
//!
//! Known limitation (by design, not a gap): NVIDIA/NVML only. AMD and Apple
//! Silicon VRAM probing are out of scope for this task — on that hardware the
//! signal is simply absent, which is the correct graceful-degradation
//! behavior, not a bug.

#[cfg(not(test))]
use std::sync::RwLock;

use super::ModelSpec;

/// Advisory VRAM-fit classification for a candidate model against the
/// current free-VRAM figure.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VramFit {
    /// Estimated footprint comfortably fits with headroom to spare.
    Comfortable,
    /// Estimated footprint fits, but with little margin.
    Tight,
    /// Estimated footprint exceeds the observed free VRAM.
    Exceeds,
    /// No signal available (no NVML/GPU, or no parameter-count data for this
    /// model). Must be treated as a true no-op by every caller.
    Unknown,
}

/// Assumed bytes-per-parameter when the model's quantization is unknown.
/// `0.55` approximates a common Q4-class local-model quantization (4 bits/param
/// plus rounding/overhead).
pub const BYTES_PER_PARAM_DEFAULT_Q4: f64 = 0.55;

/// Infer bytes per parameter from model ID, supported_parameters, or quantization hints.
/// - `q2/q3`: `0.40`
/// - `q4/awq/mlx-4bit`: `0.55`
/// - `q5/q6`: `0.75`
/// - `q8/8bit`: `1.05`
/// - `bf16/fp16/merged_bf16`: `2.05`
///
/// Default: `0.55`.
#[must_use]
pub fn infer_bytes_per_param(m: &ModelSpec) -> f64 {
    let mut check_str = m.id.to_lowercase();
    check_str.push(' ');
    check_str.push_str(&m.canonical_slug.to_lowercase());
    for p in &m.supported_parameters {
        check_str.push(' ');
        check_str.push_str(&p.to_lowercase());
    }

    // High precision / unquantized: bf16, fp16, merged_bf16
    if check_str.contains("merged_bf16")
        || check_str.contains("bf16")
        || check_str.contains("fp16")
        || check_str.contains("float16")
        || check_str.contains("f16")
    {
        return 2.05;
    }
    // 8-bit quantization: q8, 8bit, q8_0
    if check_str.contains("q8") || check_str.contains("8bit") || check_str.contains("int8") {
        return 1.05;
    }
    // 5/6-bit quantization: q5, q6
    if check_str.contains("q5") || check_str.contains("q6") {
        return 0.75;
    }
    // 2/3-bit quantization: q2, q3
    if check_str.contains("q2") || check_str.contains("q3") {
        return 0.40;
    }
    // 4-bit quantization or explicit awq/mlx-4bit
    if check_str.contains("q4")
        || check_str.contains("awq")
        || check_str.contains("mlx-4bit")
        || check_str.contains("4bit")
        || check_str.contains("int4")
    {
        return 0.55;
    }

    BYTES_PER_PARAM_DEFAULT_Q4
}

/// Context-scaled KV-cache overhead fraction. Base is `0.15` for standard ~8k context,
/// scaling upwards for large context windows (up to `0.30` at 128k+).
#[must_use]
pub fn context_scaled_kv_overhead_fraction(max_tokens: u64) -> f64 {
    if max_tokens >= 131_072 {
        0.30
    } else if max_tokens >= 65_536 {
        0.25
    } else if max_tokens >= 32_768 {
        0.20
    } else {
        0.15
    }
}

/// Headroom multiplier above the estimated requirement to call a fit
/// "Comfortable" rather than merely "Tight".
const COMFORTABLE_HEADROOM: f64 = 1.25;

const MIB: f64 = 1024.0 * 1024.0;

/// Estimate whether `m` fits in `free_vram_mb`.
///
/// Formula: `required_mb = (params_b * 1e9 * bpp) / MiB * (1 + kv_overhead)`.
/// If `free_vram_mb >= required_mb * COMFORTABLE_HEADROOM`, the fit is `Comfortable`;
/// else if `free_vram_mb >= required_mb`, the fit is `Tight`; otherwise `Exceeds`.
///
/// Returns [`VramFit::Unknown`] — never a guess — when either input is
/// missing: no parameter-count data for `m` (`capabilities.param_count_b`),
/// or no free-VRAM reading (`free_vram_mb` is `None`, e.g. no discrete GPU / probe).
#[must_use]
pub fn estimate_vram_fit(m: &ModelSpec, free_vram_mb: Option<u64>) -> VramFit {
    let (Some(params_b), Some(free_mb)) = (m.capabilities.param_count_b, free_vram_mb) else {
        return VramFit::Unknown;
    };
    if params_b <= 0.0 {
        return VramFit::Unknown;
    }

    let bpp = infer_bytes_per_param(m);
    let kv_overhead = context_scaled_kv_overhead_fraction(m.max_tokens);

    let params = f64::from(params_b) * 1e9;
    let weights_mb = (params * bpp) / MIB;
    let required_mb = weights_mb * (1.0 + kv_overhead);
    let free_mb = free_mb as f64;

    if free_mb >= required_mb * COMFORTABLE_HEADROOM {
        VramFit::Comfortable
    } else if free_mb >= required_mb {
        VramFit::Tight
    } else {
        VramFit::Exceeds
    }
}

/// Process-global cache of the most recently observed free-VRAM figure
/// (megabytes), refreshed once per catalog-refresh cycle rather than probed
/// per scoring call. `None` means "no signal" (no NVML/GPU, or probe hasn't
/// run yet) — scoring must treat that identically to a probe failure.
#[cfg(not(test))]
static FREE_VRAM_MB_HINT: RwLock<Option<u64>> = RwLock::new(None);

// Test builds keep the hint and the probe per thread: tests run in parallel in one process, so a
// test that registers a probe or refreshes the hint must not change what every scoring test reads.
#[cfg(test)]
thread_local! {
    static TEST_FREE_VRAM_MB_HINT: std::cell::Cell<Option<u64>> = const { std::cell::Cell::new(None) };
    static TEST_VRAM_PROBE: std::cell::Cell<Option<VramProbe>> = const { std::cell::Cell::new(None) };
}

/// Install (or clear, with `None`) the cached free-VRAM hint. Called once per
/// discovery/refresh pass after probing NVML — never per scoring call.
pub fn set_free_vram_mb_hint(v: Option<u64>) {
    #[cfg(test)]
    TEST_FREE_VRAM_MB_HINT.with(|h| h.set(v));
    #[cfg(not(test))]
    if let Ok(mut g) = FREE_VRAM_MB_HINT.write() {
        *g = v;
    }
}

/// The cached free-VRAM hint (megabytes), or `None` if unavailable.
#[must_use]
pub fn free_vram_mb_hint() -> Option<u64> {
    #[cfg(test)]
    return TEST_FREE_VRAM_MB_HINT.with(std::cell::Cell::get);
    #[cfg(not(test))]
    FREE_VRAM_MB_HINT.read().ok().and_then(|g| *g)
}

/// A host-supplied GPU probe. vox-orchestrator (L3) must not link the L4
/// `vox-plugin-nvml-probe` cdylib, so hosts that load plugins through
/// vox-plugin-host (vox-orchestrator-mcp, vox-cli, vox-gui) register one here.
/// Both functions return the plugin's `HardwareProbe` JSON:
/// `probe_summary_json` -> `{"devices":[{"vram_total_mb":..},..]}`,
/// `device_metrics_json` -> `{"metrics":[{"memory_free_mb":..},..]}`.
pub use vox_orchestrator_models::VramProbe;

#[cfg(not(test))]
static VRAM_PROBE: RwLock<Option<VramProbe>> = RwLock::new(None);

/// Install the host's GPU probe (replaces any earlier one).
pub fn register_vram_probe(probe: VramProbe) {
    #[cfg(test)]
    TEST_VRAM_PROBE.with(|p| p.set(Some(probe)));
    #[cfg(not(test))]
    {
        *VRAM_PROBE.write().unwrap_or_else(|p| p.into_inner()) = Some(probe);
    }
}

/// The registered GPU probe, or `None` when no host registered one.
#[must_use]
pub fn registered_vram_probe() -> Option<VramProbe> {
    #[cfg(test)]
    return TEST_VRAM_PROBE.with(std::cell::Cell::get);
    #[cfg(not(test))]
    *VRAM_PROBE.read().unwrap_or_else(|p| p.into_inner())
}

#[cfg(test)]
pub(crate) fn clear_vram_probe_for_test() {
    TEST_VRAM_PROBE.with(|p| p.set(None));
}

/// Serializes the tests that register a probe (they share the process-wide slot).
#[cfg(test)]
pub(crate) static VRAM_PROBE_TEST_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());

/// Minimum per-device free VRAM (MiB) from the registered probe. The minimum
/// (not sum/max) keeps the advisory signal conservative on multi-GPU boxes,
/// where a model must fit on a single device. No probe, a probe error (no
/// NVML library: Apple Silicon, AMD, no discrete GPU) or an unparseable report
/// all mean "no signal". That is the expected path on non-NVIDIA hardware, so
/// it is logged at debug, never as an error.
pub(crate) fn free_vram_mb_from_probe() -> Option<u64> {
    device_free_mb_from_probe()?
        .into_iter()
        .map(|(_, mb)| mb)
        .min()
}

/// Per-device `(NVML index, free MiB)` from the registered probe; `None` as for
/// [`free_vram_mb_from_probe`].
pub(crate) fn device_free_mb_from_probe() -> Option<Vec<(u32, u64)>> {
    let Some(probe) = registered_vram_probe() else {
        tracing::debug!(
            target: "vox.orchestrator.vram",
            "no GPU probe registered; VRAM-fit advisory signal disabled this cycle"
        );
        return None;
    };
    match (probe.device_metrics_json)() {
        Ok(json) => parse_device_free_mb(&json),
        Err(e) => {
            tracing::debug!(
                target: "vox.orchestrator.vram",
                error = %e,
                "GPU probe unavailable; VRAM-fit advisory signal disabled this cycle"
            );
            None
        }
    }
}

/// Probes the registered GPU probe once (blocking FFI call — run via
/// `spawn_blocking` from async contexts) and caches the result via
/// [`set_free_vram_mb_hint`]; see `free_vram_mb_from_probe`.
pub fn refresh_free_vram_hint_from_nvml() {
    set_free_vram_mb_hint(free_vram_mb_from_probe());
}

/// Refreshes the free VRAM hint by querying the registered probe first,
/// falling back to host accelerator reading (Metal on macOS, nvidia-smi on Linux/Windows)
/// via `vox_populi::mens::tensor::size_select::read_free_memory()` when available.
pub fn refresh_free_vram_mb_hint_from_host() {
    let probe_mb = free_vram_mb_from_probe();
    if probe_mb.is_some() {
        set_free_vram_mb_hint(probe_mb);
        return;
    }

    #[cfg(feature = "runtime")]
    {
        if let Some(free) = vox_populi::mens::tensor::size_select::read_free_memory() {
            set_free_vram_mb_hint(Some(free.mb));
            return;
        }
    }

    set_free_vram_mb_hint(None);
}

/// Parses `device_metrics()`'s `{"metrics":[{"index": .., "memory_free_mb": ..}]}`
/// JSON into `(index, memory_free_mb)` per device (the position stands in for a
/// missing `index`), or `None` if the report is empty/unparseable.
fn parse_device_free_mb(json: &str) -> Option<Vec<(u32, u64)>> {
    let v: serde_json::Value = serde_json::from_str(json).ok()?;
    let metrics = v.get("metrics")?.as_array()?;
    let devices: Vec<(u32, u64)> = metrics
        .iter()
        .enumerate()
        .filter_map(|(pos, m)| {
            let index = m.get("index").and_then(serde_json::Value::as_u64);
            let index = u32::try_from(index.unwrap_or(pos as u64)).ok()?;
            Some((index, m.get("memory_free_mb")?.as_u64()?))
        })
        .collect();
    (!devices.is_empty()).then_some(devices)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::{ModelCapabilities, ProviderType};

    fn spec_with_params(param_count_b: Option<f32>) -> ModelSpec {
        ModelSpec {
            id: "test/local".into(),
            canonical_slug: "ollama/test-local".into(),
            provider: "ollama".into(),
            provider_type: ProviderType::Ollama,
            max_tokens: 8192,
            cost_per_1k: 0.0,
            cost_per_1k_input: 0.0,
            cost_per_1k_output: 0.0,
            is_free: true,
            observed_cost_per_1k: None,
            strengths: vec![],
            capabilities: ModelCapabilities {
                param_count_b,
                ..Default::default()
            },
            cache_creation_cost_per_1k: 0.0,
            cache_read_cost_per_1k: 0.0,
            supports_prompt_caching: false,
            pricing_source: crate::models::spec::PricingSource::Bootstrap,
            supported_parameters: vec![],
        }
    }

    #[test]
    fn small_model_plenty_of_vram_is_comfortable() {
        // ~1B params @ Q4 ~= 465 MiB weights * 1.15 KV overhead ~= 535 MiB required.
        let m = spec_with_params(Some(1.0));
        assert_eq!(estimate_vram_fit(&m, Some(20_000)), VramFit::Comfortable);
    }

    #[test]
    fn large_model_little_vram_exceeds() {
        // ~70B params @ Q4 ~= huge weight footprint, far beyond 2 GiB free.
        let m = spec_with_params(Some(70.0));
        assert_eq!(estimate_vram_fit(&m, Some(2_000)), VramFit::Exceeds);
    }

    #[test]
    fn missing_param_data_is_unknown() {
        let m = spec_with_params(None);
        assert_eq!(estimate_vram_fit(&m, Some(20_000)), VramFit::Unknown);
    }

    #[test]
    fn missing_free_vram_is_unknown_even_with_param_data() {
        let m = spec_with_params(Some(7.0));
        assert_eq!(estimate_vram_fit(&m, None), VramFit::Unknown);
    }

    #[test]
    fn borderline_case_is_tight_not_exceeds_or_comfortable() {
        // ~7B params @ Q4 (0.55 bpp): weights ~= 3671.6 MiB, required (with 1.15 KV overhead)
        // ~= 4222.4 MiB. Free = 4_500 is >= required (4222.4) but < 1.25x (5278 MiB), so Tight.
        let m = spec_with_params(Some(7.0));
        assert_eq!(estimate_vram_fit(&m, Some(4_500)), VramFit::Tight);
    }

    #[test]
    fn dtype_bytes_per_param_inference_and_fit() {
        let mut q2 = spec_with_params(Some(8.0));
        q2.id = "qwen3-8b-q2_k".into();
        assert_eq!(infer_bytes_per_param(&q2), 0.40);

        let mut q4 = spec_with_params(Some(8.0));
        q4.id = "qwen3-8b-awq".into();
        assert_eq!(infer_bytes_per_param(&q4), 0.55);

        let mut q8 = spec_with_params(Some(8.0));
        q8.id = "qwen3-8b-q8_0".into();
        assert_eq!(infer_bytes_per_param(&q8), 1.05);

        let mut bf16 = spec_with_params(Some(8.0));
        bf16.id = "qwen3-8b-bf16".into();
        assert_eq!(infer_bytes_per_param(&bf16), 2.05);

        // In 10_000 MB VRAM:
        // 8B Q2 required ~ 8e9 * 0.40 / 1048576 * 1.15 ~= 3509 MiB -> Comfortable
        // 8B BF16 required ~ 8e9 * 2.05 / 1048576 * 1.15 ~= 17989 MiB -> Exceeds
        assert_eq!(estimate_vram_fit(&q2, Some(10_000)), VramFit::Comfortable);
        assert_eq!(estimate_vram_fit(&bf16, Some(10_000)), VramFit::Exceeds);
    }

    #[test]
    fn parse_device_free_mb_reads_every_device() {
        let json = r#"{"metrics":[
            {"index":0,"utilization_pct":10.0,"memory_used_mb":100,"memory_free_mb":20000,"temperature_c":50.0,"power_usage_w":100.0,"fan_speed_pct":null},
            {"index":1,"utilization_pct":10.0,"memory_used_mb":100,"memory_free_mb":6000,"temperature_c":50.0,"power_usage_w":100.0,"fan_speed_pct":null}
        ]}"#;
        assert_eq!(
            parse_device_free_mb(json),
            Some(vec![(0, 20_000), (1, 6_000)])
        );
    }

    #[test]
    fn parse_device_free_mb_empty_metrics_is_none() {
        let json = r#"{"metrics":[]}"#;
        assert_eq!(parse_device_free_mb(json), None);
    }

    fn fake_summary() -> Result<String, String> {
        Ok(r#"{"devices":[{"vram_total_mb":24576}]}"#.into())
    }
    fn fake_metrics() -> Result<String, String> {
        // 12_345 MiB free: a 70B Q4 model Exceeds, an 8B one fits (so this value is
        // harmless to scoring tests that read the process-wide hint concurrently).
        Ok(r#"{"metrics":[{"memory_free_mb":12345},{"memory_free_mb":20000}]}"#.into())
    }
    fn failing_metrics() -> Result<String, String> {
        Err("NVML unavailable".into())
    }

    /// Registered fake probe -> its free-VRAM figure reaches the scoring penalty;
    /// unregistered or failing probe -> no signal, zero score effect (the
    /// pre-registration fallback).
    #[test]
    fn registered_probe_feeds_scoring_and_unregistered_falls_back() {
        let _g = VRAM_PROBE_TEST_LOCK
            .lock()
            .unwrap_or_else(|p| p.into_inner());
        let big = spec_with_params(Some(70.0));

        clear_vram_probe_for_test();
        assert!(registered_vram_probe().is_none());
        assert_eq!(free_vram_mb_from_probe(), None);
        assert_eq!(
            crate::models::scoring::vram_score_delta(&big, free_vram_mb_from_probe()),
            0.0
        );

        register_vram_probe(VramProbe {
            probe_summary_json: fake_summary,
            device_metrics_json: fake_metrics,
        });
        let probe = registered_vram_probe().expect("registered");
        assert_eq!((probe.probe_summary_json)(), fake_summary());
        assert_eq!(free_vram_mb_from_probe(), Some(12_345));
        assert!(
            crate::models::scoring::vram_score_delta(&big, free_vram_mb_from_probe()) < 0.0,
            "the registered probe's VRAM figure must reach the scoring penalty"
        );

        register_vram_probe(VramProbe {
            probe_summary_json: fake_summary,
            device_metrics_json: failing_metrics,
        });
        assert_eq!(free_vram_mb_from_probe(), None);

        clear_vram_probe_for_test();
    }

    #[test]
    fn free_vram_hint_defaults_to_none_and_round_trips() {
        set_free_vram_mb_hint(None);
        assert_eq!(free_vram_mb_hint(), None);
        set_free_vram_mb_hint(Some(12_345));
        assert_eq!(free_vram_mb_hint(), Some(12_345));
        // Reset for other tests sharing this process-global.
        set_free_vram_mb_hint(None);
    }
}
