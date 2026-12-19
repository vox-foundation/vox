use crate::mens::hardware::probe::{HardwareProbe, ProbeError};
use crate::mens::hardware::types::HardwareSummary;
use async_trait::async_trait;

/// Hardware probe backend using the macOS Metal framework.
pub struct MacosMetalProbe;

#[async_trait]
impl HardwareProbe for MacosMetalProbe {
    fn name(&self) -> &'static str {
        "macos_metal"
    }
    fn applicable(&self) -> bool {
        cfg!(target_os = "macos")
    }
    async fn probe(&self) -> Result<Option<HardwareSummary>, ProbeError> {
        Ok(probe_metal())
    }
}

/// Live VRAM budget from the Metal framework's own advisory accessor.
///
/// Replaces the old `vram_autodetect::query_apple_available_memory` shell-out
/// (`vm_stat` + `sysctl`, a heuristic estimate of live-reclaimable memory).
/// `recommendedMaxWorkingSetSize` is the driver's own measured working-set
/// budget for this process on this device — the same accessor `monitor_metal`
/// already uses for live telemetry — so this is a real value from the
/// framework, not a shell-parsed guess. Leaf call: must not route through
/// `get_system_vram_info()` (that function's own fallback recurses into
/// `hardware::probe()` → this module).
#[cfg(target_os = "macos")]
fn recommended_vram_mb() -> u64 {
    use objc2_metal::MTLDevice;
    objc2_metal::MTLCreateSystemDefaultDevice()
        .map(|device| bytes_to_mb_ceil(device.recommendedMaxWorkingSetSize()))
        .unwrap_or(0)
}

#[cfg(target_os = "macos")]
pub fn probe_metal() -> Option<HardwareSummary> {
    use crate::mens::hardware::types::{ComputeBackend, GpuVendor};
    let vram_mb = recommended_vram_mb();
    let probe_failures = if vram_mb == 0 {
        Some(vec![
            "MTLCreateSystemDefaultDevice/recommendedMaxWorkingSetSize returned None or zero budget"
                .into(),
        ])
    } else {
        None
    };
    Some(HardwareSummary {
        model_name: "Apple Silicon GPU".into(),
        vram_mb,
        gpu_count: 1,
        vendor: GpuVendor::Apple,
        backend: ComputeBackend::Metal,
        driver_version: None,
        pci_bus_id: None,
        probe_failures,
    })
}

#[cfg(not(target_os = "macos"))]
#[rustfmt::skip] // keeps the toestub-ignore comment pinned to the fn signature line
pub fn probe_metal() -> Option<HardwareSummary> { // toestub-ignore(skeleton/hollow-fn): off-platform stub, this file builds Metal only
    None
}

/// Minimum safety reserve subtracted from live-reclaimable memory, in bytes,
/// even when the proportional margin would compute less — protects a
/// nearly-idle small Mac from a near-zero margin. Matches the constant this
/// logic used before the vram_autodetect ladder deletion (`MIN_LIVE_MEM_RESERVE_GIB`,
/// 2 GiB) and the plan's cited `max(15%, 2 GiB)` reserve.
#[cfg_attr(not(target_os = "macos"), allow(dead_code))] // runtime caller is macOS-only; tests run everywhere
const MIN_LIVE_PRESSURE_RESERVE_BYTES: u64 = 2 * 1024 * 1024 * 1024;

/// Proportional margin taken off live-reclaimable memory before it's treated
/// as available budget. Matches the deleted `vram_autodetect` default.
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
const LIVE_PRESSURE_MARGIN_PCT: f64 = 0.15;

/// Parse `vm_stat` output into `(page_size_bytes, free_pages, inactive_pages, speculative_pages)`.
/// `None` if any required field is missing or unparseable.
///
/// Ported from the deleted `vram_autodetect::parse_vm_stat` (English `vm_stat`
/// output only, same class of limitation as the `nvidia-smi` CSV parser).
/// Purgeable pages are omitted from the reclaimable sum by design.
#[cfg(target_os = "macos")]
fn parse_vm_stat(stdout: &str) -> Option<(u64, u64, u64, u64)> {
    fn trailing_count(rest: &str) -> Option<u64> {
        rest.trim().trim_end_matches('.').parse::<u64>().ok()
    }

    let mut page_size = None;
    let mut free = None;
    let mut inactive = None;
    let mut speculative = None;

    for line in stdout.lines() {
        let line = line.trim();
        if let Some(rest) = line.strip_prefix("Mach Virtual Memory Statistics: (page size of ") {
            let digits: String = rest.chars().take_while(|c| c.is_ascii_digit()).collect();
            page_size = digits.parse::<u64>().ok().filter(|&n| n > 0);
        } else if let Some(rest) = line.strip_prefix("Pages free:") {
            free = trailing_count(rest);
        } else if let Some(rest) = line.strip_prefix("Pages inactive:") {
            inactive = trailing_count(rest);
        } else if let Some(rest) = line.strip_prefix("Pages speculative:") {
            speculative = trailing_count(rest);
        }
    }

    Some((page_size?, free?, inactive?, speculative?))
}

/// Reduce a reclaimable-memory pool (bytes) by a proportional margin, floored
/// at a minimum absolute reserve so a small pool isn't left with almost no
/// margin. Pure function, independently testable without a real Mac.
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
fn apply_live_pressure_margin(
    reclaimable_bytes: u64,
    margin_pct: f64,
    min_reserve_bytes: u64,
) -> u64 {
    let margin = ((reclaimable_bytes as f64 * margin_pct) as u64).max(min_reserve_bytes);
    reclaimable_bytes.saturating_sub(margin)
}

const APPLE_LIVE_BUDGET_FLOOR_MIB: u64 = 11_000;

/// Compute the live Apple Silicon memory budget in MiB from `vm_stat` page counts (`HUBS-07`).
///
/// Sums `(free + inactive + speculative) * page_size`, subtracts `max(raw * margin_pct, 2 GiB)`,
/// converts to MiB, and fails closed if `< 11_000` MiB.
pub fn compute_apple_live_budget_mb(
    page_size: u64,
    free_pages: u64,
    inactive_pages: u64,
    speculative_pages: u64,
    margin_pct: f64,
) -> Result<u64, String> {
    if page_size == 0 {
        return Err("Apple vm_stat page_size must be > 0".to_string());
    }
    if !margin_pct.is_finite() || !(margin_pct > 0.0 && margin_pct < 1.0) {
        return Err(format!(
            "Apple live memory margin_pct ({margin_pct}) must be finite and in (0.0, 1.0)"
        ));
    }
    let total_pages = free_pages
        .checked_add(inactive_pages)
        .and_then(|sum| sum.checked_add(speculative_pages))
        .ok_or_else(|| "Apple vm_stat total_pages overflowed u64".to_string())?;
    let raw_bytes = total_pages
        .checked_mul(page_size)
        .ok_or_else(|| "Apple vm_stat raw_bytes overflowed u64".to_string())?;
    let net_bytes =
        apply_live_pressure_margin(raw_bytes, margin_pct, MIN_LIVE_PRESSURE_RESERVE_BYTES);
    let budget_mib = net_bytes / crate::mens::hardware::types::BYTES_TO_MB;
    if budget_mib < APPLE_LIVE_BUDGET_FLOOR_MIB {
        return Err(format!(
            "Apple live memory budget {budget_mib} MiB is below {APPLE_LIVE_BUDGET_FLOOR_MIB} MiB floor"
        ));
    }
    Ok(budget_mib)
}

/// Enforce the single Metal GPU mutex between resident oMLX serving and active training (`HUBS-07`).
pub fn validate_omlx_single_metal_gpu_mutex(
    omlx_resident: bool,
    training_active: bool,
) -> Result<(), String> {
    if omlx_resident && training_active {
        return Err(
            "oMLX cannot remain resident while Metal training is active (single Metal GPU mutex)"
                .to_string(),
        );
    }
    Ok(())
}

/// Gate for starting a resident oMLX server (`HUBS-07`): enforces the single Metal GPU mutex
/// against `training_active`, then reads live `vm_stat` and requires the Apple budget floor.
/// Returns the live budget in MiB. Non-Apple hosts fail closed (oMLX is Apple Silicon only).
pub fn validate_omlx_serve_start(training_active: bool) -> Result<u64, String> {
    validate_omlx_single_metal_gpu_mutex(true, training_active)?;
    #[cfg(target_os = "macos")]
    {
        let out = std::process::Command::new("vm_stat")
            .output()
            .map_err(|e| format!("vm_stat failed to run: {e}"))?;
        let (page_size, free, inactive, speculative) =
            parse_vm_stat(&String::from_utf8_lossy(&out.stdout))
                .ok_or_else(|| "could not parse vm_stat output".to_string())?;
        compute_apple_live_budget_mb(
            page_size,
            free,
            inactive,
            speculative,
            LIVE_PRESSURE_MARGIN_PCT,
        )
    }
    #[cfg(not(target_os = "macos"))]
    {
        Err("oMLX serving requires an Apple Silicon host".to_string())
    }
}

/// Live memory-pressure-derived working-set estimate, in bytes: current
/// free+inactive+speculative pages (the standard macOS reclaimable-memory
/// definition, read via `vm_stat`) minus a reserve for the OS/GUI.
///
/// This is an ADDITIONAL, more conservative signal alongside
/// `recommendedMaxWorkingSetSize` — it reacts to what other processes are
/// currently using, which the driver's static advisory does not. It does not
/// replace the driver advisory (see `query_accel_budget`'s doc comment) and
/// it is not a resurrection of the deleted static VRAM ladder: it produces
/// one number, not a lookup table.
///
/// `None` if `vm_stat` fails to run or its output can't be parsed. The
/// budget then falls back to the driver advisory alone, flagged by
/// `AccelBudget::working_set_is_live`; the size selector refuses that (D-01).
#[cfg(target_os = "macos")]
pub(crate) fn live_pressure_budget_bytes() -> Option<u64> {
    let out = std::process::Command::new("vm_stat").output().ok()?;
    if !out.status.success() {
        return None;
    }
    let (page_size, free, inactive, speculative) =
        parse_vm_stat(&String::from_utf8_lossy(&out.stdout))?;
    let total_pages = free.checked_add(inactive)?.checked_add(speculative)?;
    let reclaimable_bytes = total_pages.checked_mul(page_size)?;
    Some(apply_live_pressure_margin(
        reclaimable_bytes,
        LIVE_PRESSURE_MARGIN_PCT,
        MIN_LIVE_PRESSURE_RESERVE_BYTES,
    ))
}

/// Rounds a byte count up to the nearest whole megabyte.
///
/// `MTLDevice.currentAllocatedSize` on a freshly-created device context is
/// typically tens of KB of driver bookkeeping (well under 1 MB): floor
/// division would report that as `0`, indistinguishable from "no telemetry" —
/// the exact ambiguity this feature exists to eliminate. Ceiling division
/// keeps any genuine nonzero usage visibly nonzero at MB granularity.
#[cfg(target_os = "macos")]
fn bytes_to_mb_ceil(bytes: u64) -> u64 {
    use crate::mens::hardware::types::BYTES_TO_MB;
    bytes.div_ceil(BYTES_TO_MB)
}

/// Live (uncached) GPU memory telemetry via Metal's `MTLDevice` accessors.
///
/// `currentAllocatedSize` is the device's live allocated-memory counter;
/// `recommendedMaxWorkingSetSize` is the driver's advisory memory budget.
/// Metal exposes no temperature/power/fan/utilization counters, so those
/// `GpuTelemetry` fields are reported as `0.0` (unknown) rather than guessed.
#[cfg(target_os = "macos")]
pub fn monitor_metal() -> Option<crate::mens::hardware::types::GpuTelemetry> {
    use crate::mens::hardware::types::GpuTelemetry;
    use objc2_metal::MTLDevice;

    let device = objc2_metal::MTLCreateSystemDefaultDevice()?;
    let used_mb = bytes_to_mb_ceil(device.currentAllocatedSize() as u64);
    let budget_mb = bytes_to_mb_ceil(device.recommendedMaxWorkingSetSize());
    Some(GpuTelemetry {
        temperature_c: 0.0,
        power_usage_w: 0.0,
        fan_speed_pct: 0.0,
        memory_used_mb: used_mb,
        memory_free_mb: budget_mb.saturating_sub(used_mb),
        utilization_pct: 0.0,
    })
}

#[cfg(not(target_os = "macos"))]
#[rustfmt::skip] // keeps the toestub-ignore comment pinned to the fn signature line
pub fn monitor_metal() -> Option<crate::mens::hardware::types::GpuTelemetry> { // toestub-ignore(skeleton/hollow-fn): off-platform stub, this file builds Metal only
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[cfg(target_os = "macos")]
    fn probe_metal_matches_the_recommended_working_set_accessor() {
        // `probe_metal` must report the SAME value `recommended_vram_mb` reads
        // directly from Metal — no independent shell-based estimate anymore.
        let expected = recommended_vram_mb();
        let summary = probe_metal().expect("macOS always returns Some");
        assert_eq!(summary.vram_mb, expected);
    }

    #[test]
    #[cfg(not(target_os = "macos"))]
    fn probe_metal_is_none_off_macos() {
        assert!(probe_metal().is_none());
    }

    #[test]
    #[cfg(target_os = "macos")]
    fn monitor_metal_reports_nonzero_memory_on_a_real_device() {
        let telemetry = monitor_metal().expect("macOS always has a default Metal device");
        assert!(
            telemetry.memory_used_mb > 0,
            "a stub returning a zeroed struct is the same bug wearing a different shape"
        );
    }

    #[test]
    #[cfg(not(target_os = "macos"))]
    fn monitor_metal_is_none_off_macos() {
        assert!(monitor_metal().is_none());
    }

    #[test]
    #[cfg(target_os = "macos")]
    fn bytes_to_mb_ceil_rounds_up_sub_megabyte_remainders() {
        assert_eq!(bytes_to_mb_ceil(0), 0);
        assert_eq!(bytes_to_mb_ceil(65_536), 1);
        assert_eq!(bytes_to_mb_ceil(1024 * 1024), 1);
        assert_eq!(bytes_to_mb_ceil(1024 * 1024 + 1), 2);
    }

    #[test]
    #[cfg(target_os = "macos")]
    fn parse_vm_stat_reads_page_size_and_reclaimable_pages() {
        // Real `vm_stat` output shape (page size of 16384 bytes).
        let sample = "Mach Virtual Memory Statistics: (page size of 16384 bytes)\n\
Pages free:                                    53189.\n\
Pages active:                                3598773.\n\
Pages inactive:                              2935813.\n\
Pages speculative:                            712573.\n\
Pages throttled:                                   0.\n\
Pages wired down:                             413750.\n\
Pages purgeable:                               17793.\n";
        let (page_size, free, inactive, speculative) = parse_vm_stat(sample).expect("parses");
        assert_eq!(page_size, 16384);
        assert_eq!(free, 53189);
        assert_eq!(inactive, 2935813);
        assert_eq!(speculative, 712573);
    }

    #[test]
    #[cfg(target_os = "macos")]
    fn parse_vm_stat_rejects_missing_fields() {
        assert!(parse_vm_stat("").is_none());
        assert!(
            parse_vm_stat("Mach Virtual Memory Statistics: (page size of 16384 bytes)\n").is_none()
        );
    }

    #[test]
    fn apply_live_pressure_margin_uses_proportional_reserve_above_the_floor() {
        // 40 GiB reclaimable, 15% margin -> 6 GiB margin (above the 2 GiB floor) -> 34 GiB.
        let gib = 1024u64 * 1024 * 1024;
        assert_eq!(
            apply_live_pressure_margin(40 * gib, 0.15, MIN_LIVE_PRESSURE_RESERVE_BYTES),
            34 * gib
        );
    }

    #[test]
    fn apply_live_pressure_margin_floors_the_reserve_on_small_pools() {
        // 5 GiB reclaimable, 15% would be 0.75 GiB -- the 2 GiB floor wins.
        let gib = 1024u64 * 1024 * 1024;
        assert_eq!(
            apply_live_pressure_margin(5 * gib, 0.15, MIN_LIVE_PRESSURE_RESERVE_BYTES),
            3 * gib
        );
    }

    #[test]
    fn apply_live_pressure_margin_never_underflows() {
        let gib = 1024u64 * 1024 * 1024;
        assert_eq!(
            apply_live_pressure_margin(gib, 0.15, MIN_LIVE_PRESSURE_RESERVE_BYTES),
            0
        );
    }

    #[test]
    fn compute_apple_live_budget_mb_enforces_margin_floor_and_fails_closed() {
        // 16 KiB pages: 1_048_576 pages = 16 GiB raw; minus 15% (2.4 GiB > 2 GiB floor) = 13.6 GiB = 13_926 MiB >= 11_000 MiB.
        let mib = compute_apple_live_budget_mb(16_384, 500_000, 400_000, 148_576, 0.15)
            .expect("16 GiB raw with 15% margin clears 11_000 MiB floor");
        assert_eq!(mib, 13_926);

        // 12 GiB raw minus 15% (1.8 GiB < 2 GiB floor, so 2 GiB subtracted) = 10 GiB = 10_240 MiB < 11_000 MiB -> Err.
        let pages_12gib = (12 * 1024 * 1024 * 1024) / 16_384;
        let err = compute_apple_live_budget_mb(16_384, pages_12gib, 0, 0, 0.15).unwrap_err();
        assert!(err.contains("11000 MiB"), "{err}");

        // Invalid inputs fail closed.
        assert!(compute_apple_live_budget_mb(0, 100, 0, 0, 0.15).is_err());
        assert!(compute_apple_live_budget_mb(16_384, pages_12gib * 2, 0, 0, 1.0).is_err());
        assert!(compute_apple_live_budget_mb(16_384, pages_12gib * 2, 0, 0, 0.0).is_err());
        assert!(compute_apple_live_budget_mb(16_384, u64::MAX, 1, 0, 0.15).is_err());
        assert!(compute_apple_live_budget_mb(16_384, u64::MAX / 2, 0, 0, 0.15).is_err());
    }

    #[test]
    fn validate_omlx_single_metal_gpu_mutex_rejects_concurrent_residence() {
        assert!(validate_omlx_single_metal_gpu_mutex(false, false).is_ok());
        assert!(validate_omlx_single_metal_gpu_mutex(true, false).is_ok());
        assert!(validate_omlx_single_metal_gpu_mutex(false, true).is_ok());
        let err = validate_omlx_single_metal_gpu_mutex(true, true).unwrap_err();
        assert!(err.contains("mutex"), "{err}");
    }

    #[test]
    fn omlx_serve_start_fails_closed_while_training_is_active() {
        let err = validate_omlx_serve_start(true).unwrap_err();
        assert!(err.contains("mutex"), "{err}");
    }
}
