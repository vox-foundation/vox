//! Global (cross-worktree) build coordination.
//!
//! The per-worktree [`crate::queue`] only orders builds that share one target.
//! With many worktrees and agents on one machine the real problems are
//! machine-wide: too many concurrent `cargo` builds saturate CPU/RAM/IO and pile
//! up on cargo's global package-cache lock. This module adds a **machine-wide
//! concurrency cap** (an N-slot cross-process semaphore) plus a single global
//! log, all stored OUTSIDE any repo (`~/.vox/build-broker`) so concurrent agents'
//! git operations can't wipe it.

use anyhow::Result;
use fs2::FileExt;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};

use crate::metrics::now_ms;
use crate::queue::FairQueue;
use crate::resolve::BuildLane;

static SLOT_META_NONCE: AtomicU64 = AtomicU64::new(0);

/// Coarse host memory pressure level used to gate additional concurrent builds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MemoryPressure {
    Normal,
    Warn,
    Critical,
}

/// Cumulative CPU tick counters used to compute real idle percentage across poll intervals.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CpuTicks {
    pub active: u64,
    pub idle: u64,
}

/// Compute CPU idle percentage (`0.0..=100.0`) from two cumulative [`CpuTicks`] snapshots.
pub fn cpu_idle_percent(before: CpuTicks, after: CpuTicks) -> Option<f64> {
    let active_d = after.active.saturating_sub(before.active);
    let idle_d = after.idle.saturating_sub(before.idle);
    let total = active_d.saturating_add(idle_d);
    if total == 0 {
        return None;
    }
    Some((idle_d as f64 / total as f64) * 100.0)
}

/// Parse Linux `/proc/meminfo` text into [`MemoryPressure`].
pub fn parse_linux_meminfo_pressure(meminfo: &str) -> MemoryPressure {
    let mut total_kb: u64 = 0;
    let mut avail_kb: u64 = 0;
    for line in meminfo.lines() {
        if let Some(rest) = line.strip_prefix("MemTotal:") {
            total_kb = rest
                .split_whitespace()
                .next()
                .and_then(|s| s.parse().ok())
                .unwrap_or(0);
        } else if let Some(rest) = line.strip_prefix("MemAvailable:") {
            avail_kb = rest
                .split_whitespace()
                .next()
                .and_then(|s| s.parse().ok())
                .unwrap_or(0);
        }
    }
    if total_kb == 0 || avail_kb == 0 {
        return MemoryPressure::Normal;
    }
    let pct = avail_kb.saturating_mul(100) / total_kb;
    if pct < 8 {
        MemoryPressure::Critical
    } else if pct < 15 {
        MemoryPressure::Warn
    } else {
        MemoryPressure::Normal
    }
}

/// Parse the aggregate `cpu ` line from Linux `/proc/stat` into [`CpuTicks`].
pub fn parse_linux_proc_stat_cpu(stat: &str) -> Option<CpuTicks> {
    let first = stat.lines().next()?.strip_prefix("cpu ")?;
    let cols: Vec<u64> = first
        .split_whitespace()
        .filter_map(|s| s.parse::<u64>().ok())
        .collect();
    if cols.len() < 4 {
        return None;
    }
    // user, nice, system, idle, iowait, irq, softirq, steal
    let idle = cols[3].saturating_add(*cols.get(4).unwrap_or(&0));
    let active = cols[0]
        .saturating_add(cols[1])
        .saturating_add(cols[2])
        .saturating_add(*cols.get(5).unwrap_or(&0))
        .saturating_add(*cols.get(6).unwrap_or(&0))
        .saturating_add(*cols.get(7).unwrap_or(&0));
    Some(CpuTicks { active, idle })
}

/// Sample host memory pressure without spawning subprocesses.
#[allow(unsafe_code)]
pub fn sample_memory_pressure() -> MemoryPressure {
    #[cfg(target_os = "macos")]
    {
        let mut level: libc::c_int = 1;
        let mut size = std::mem::size_of::<libc::c_int>();
        // SAFETY: `kern.memorystatus_vm_pressure_level` writes a single `c_int` into `level`.
        let rc = unsafe {
            libc::sysctlbyname(
                c"kern.memorystatus_vm_pressure_level".as_ptr(),
                (&mut level as *mut libc::c_int).cast(),
                &mut size,
                std::ptr::null_mut(),
                0,
            )
        };
        if rc != 0 {
            return MemoryPressure::Normal;
        }
        if level >= 4 {
            MemoryPressure::Critical
        } else if level >= 2 {
            MemoryPressure::Warn
        } else {
            MemoryPressure::Normal
        }
    }
    #[cfg(target_os = "linux")]
    {
        std::fs::read_to_string("/proc/meminfo")
            .map(|s| parse_linux_meminfo_pressure(&s))
            .unwrap_or(MemoryPressure::Normal)
    }
    #[cfg(not(any(target_os = "macos", target_os = "linux")))]
    {
        MemoryPressure::Normal
    }
}

/// Sample cumulative host CPU ticks via Mach `host_statistics` (macOS) or `/proc/stat` (Linux).
#[allow(unsafe_code)]
pub fn sample_cpu_ticks() -> Option<CpuTicks> {
    #[cfg(target_os = "macos")]
    #[allow(deprecated)]
    // Avoid adding a `mach2` crate dependency for one host_statistics call.
    {
        static HOST_PORT: std::sync::OnceLock<libc::mach_port_t> = std::sync::OnceLock::new();
        // SAFETY: `mach_host_self` returns the host Mach port once per process (no port leak).
        let host = *HOST_PORT.get_or_init(|| unsafe { libc::mach_host_self() });
        let mut info: libc::host_cpu_load_info = unsafe { std::mem::zeroed() };
        let mut count = libc::HOST_CPU_LOAD_INFO_COUNT;
        // SAFETY: `info` has size `HOST_CPU_LOAD_INFO_COUNT` natural_t words as required by Mach.
        let kr = unsafe {
            libc::host_statistics(
                host,
                libc::HOST_CPU_LOAD_INFO,
                (&mut info as *mut libc::host_cpu_load_info).cast(),
                &mut count,
            )
        };
        if kr != 0 {
            return None;
        }
        let user = info.cpu_ticks[libc::CPU_STATE_USER as usize] as u64;
        let sys = info.cpu_ticks[libc::CPU_STATE_SYSTEM as usize] as u64;
        let nice = info.cpu_ticks[libc::CPU_STATE_NICE as usize] as u64;
        let idle = info.cpu_ticks[libc::CPU_STATE_IDLE as usize] as u64;
        Some(CpuTicks {
            active: user.saturating_add(sys).saturating_add(nice),
            idle,
        })
    }
    #[cfg(target_os = "linux")]
    {
        std::fs::read_to_string("/proc/stat")
            .ok()
            .and_then(|s| parse_linux_proc_stat_cpu(&s))
    }
    #[cfg(not(any(target_os = "macos", target_os = "linux")))]
    {
        None
    }
}

/// Root dir for global broker state. Outside any repo → survives git clean/checkout.
/// Overridable with `VOX_BROKER_HOME` (used by tests).
pub fn global_root() -> PathBuf {
    if let Some(d) = std::env::var_os("VOX_BROKER_HOME") {
        return PathBuf::from(d);
    }
    let home = std::env::var_os("USERPROFILE")
        .or_else(|| std::env::var_os("HOME"))
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."));
    home.join(".vox").join("build-broker")
}

/// Max concurrent cargo builds machine-wide. `VOX_BROKER_MAX_CONCURRENT` overrides;
/// otherwise the machine's available parallelism (floored at 1).
pub fn max_concurrent() -> usize {
    let raw = std::env::var("VOX_BROKER_MAX_CONCURRENT").ok();
    let par = std::thread::available_parallelism()
        .map(|n| n.get())
        .unwrap_or(4);
    max_concurrent_from(raw.as_deref(), par)
}

/// Pure core of [`max_concurrent`], split out so it's testable without mutating
/// the process environment (which would require `unsafe` under edition 2024).
/// When unset, falls back to `(parallelism / 3).clamp(2, 8).min(parallelism.max(1))`.
pub fn max_concurrent_from(raw: Option<&str>, parallelism: usize) -> usize {
    if let Some(n) = raw
        .and_then(|v| v.parse::<usize>().ok())
        .filter(|&n| n >= 1)
    {
        return n;
    }
    let ceil = parallelism.max(1);
    (parallelism / 3).clamp(2, 8).min(ceil)
}

/// Compute adaptive `CARGO_BUILD_JOBS` from host parallelism and 1-minute load average.
/// Reserves half the reported load from compiler threads so concurrent workloads do not thrash.
pub fn adaptive_build_jobs(parallelism: usize, load_1m: Option<f64>) -> usize {
    let ceil = parallelism.max(1);
    let floor = ceil.clamp(1, 4);
    match load_1m {
        Some(load) => {
            ((parallelism as f64 - (load * 0.5)).round().max(0.0) as usize).clamp(floor, ceil)
        }
        None => ceil,
    }
}

/// Compute `CARGO_BUILD_JOBS` from host parallelism, active broker slot count, and memory
/// pressure — avoiding macOS Metal/IO load-average false throttling while preventing N-way CPU
/// oversubscription across concurrent brokered builds.
pub fn slot_aware_build_jobs(
    parallelism: usize,
    active_slots: usize,
    mem: MemoryPressure,
) -> usize {
    let ceil = parallelism.max(1);
    let floor = ceil.clamp(1, 4);
    let mut per_slot = ceil / active_slots.max(1);
    if mem != MemoryPressure::Normal {
        per_slot /= 2;
    }
    per_slot.clamp(floor, ceil)
}

/// Slots reserved for a build domain the filesystem semaphore cannot see (a
/// containerised CI runner sharing this host's CPU but not its mount
/// namespace). `VOX_BROKER_RESERVED_SLOTS` overrides; unset, unparseable, or
/// negative is treated as 0 reserved slots.
pub fn reserved_slots() -> usize {
    let raw = std::env::var("VOX_BROKER_RESERVED_SLOTS").ok();
    reserved_slots_from(raw.as_deref())
}

/// Pure core of [`reserved_slots`], split out for the same reason as
/// [`max_concurrent_from`].
pub fn reserved_slots_from(raw: Option<&str>) -> usize {
    raw.and_then(|v| v.parse::<usize>().ok()).unwrap_or(0)
}

/// The effective machine-wide concurrency cap: [`max_concurrent`] reduced by
/// [`reserved_slots`], floored at 1 (never 0 — `acquire_slot` loops until a
/// slot frees, and a cap of 0 slots never frees one).
pub fn effective_max_concurrent() -> usize {
    let max_raw = std::env::var("VOX_BROKER_MAX_CONCURRENT").ok();
    let reserved_raw = std::env::var("VOX_BROKER_RESERVED_SLOTS").ok();
    let par = std::thread::available_parallelism()
        .map(|n| n.get())
        .unwrap_or(4);
    effective_max_concurrent_from(max_raw.as_deref(), reserved_raw.as_deref(), par)
}

/// Pure core of [`effective_max_concurrent`]. The reservation is applied
/// *after* `VOX_BROKER_MAX_CONCURRENT` — an explicit override is still
/// subject to it, because the reserved slots are physically in use by a
/// kernel this semaphore can't see regardless of what the override says.
pub fn effective_max_concurrent_from(
    max_raw: Option<&str>,
    reserved_raw: Option<&str>,
    parallelism: usize,
) -> usize {
    let base = max_concurrent_from(max_raw, parallelism);
    let reserved = reserved_slots_from(reserved_raw);
    base.saturating_sub(reserved).max(1)
}

/// Whether a build may start now. The first build always runs. Another runs only while the
/// 1-minute load average is below the machine's parallelism (idle cores exist), and never past
/// `cap` slots. Without a load reading (non-unix), builds run one at a time.
pub fn should_admit(load_1m: Option<f64>, parallelism: usize, held: usize, cap: usize) -> bool {
    if held == 0 {
        return true;
    }
    if held >= cap {
        return false;
    }
    match load_1m {
        Some(load) => load < parallelism as f64,
        None => false,
    }
}

/// Pressure-aware admission for slots `2..=cap`. Uses real CPU idle percentage and memory
/// pressure instead of raw macOS 1-minute load average (which spikes under Metal/GPU and
/// uninterruptible I/O even when CPU cores are idle). Falls back to `load_1m < parallelism`
/// on tick 0 before a CPU delta is sampled or on platforms without CPU tick counters.
pub fn should_admit_pressure(
    cpu_idle_pct: Option<f64>,
    mem: MemoryPressure,
    load_1m: Option<f64>,
    parallelism: usize,
    held: usize,
    cap: usize,
) -> bool {
    if held == 0 {
        return true;
    }
    if held >= cap || mem == MemoryPressure::Critical {
        return false;
    }
    if mem == MemoryPressure::Warn && held >= 2 {
        return false;
    }
    if let Some(idle) = cpu_idle_pct {
        return idle >= 15.0;
    }
    match load_1m {
        Some(load) => load < parallelism as f64,
        None => false,
    }
}

/// Metadata written atomically to an unlocked `slot_<name>.meta` sibling while `slot_<name>`
/// is exclusively locked (0-byte lock file + unlocked `.meta` stays Windows-safe).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct SlotMeta {
    pub slot_name: String,
    pub pid: u32,
    pub lane: String,
    pub subcmd: String,
    pub worktree: String,
    pub started_ms: u128,
}

/// A held global slot; dropping it frees the lock and removes its sibling `.meta` file.
pub struct Slot {
    _f: std::fs::File,
    slot_name: String,
    meta_path: Option<PathBuf>,
}

impl Slot {
    /// Name of the acquired slot (e.g. `"slot_0"`, `"slot_fast"`).
    pub fn name(&self) -> &str {
        &self.slot_name
    }
}

impl Drop for Slot {
    fn drop(&mut self) {
        if let Some(p) = self.meta_path.take() {
            let _ = std::fs::remove_file(p);
        }
    }
}

fn write_slot_meta(slots_dir: &Path, slot_name: &str, base: &SlotMeta) -> Option<PathBuf> {
    let mut meta = base.clone();
    meta.slot_name = slot_name.to_string();
    if meta.started_ms == 0 {
        meta.started_ms = now_ms();
    }
    let dest = slots_dir.join(format!("{slot_name}.meta"));
    let nonce = SLOT_META_NONCE.fetch_add(1, Ordering::Relaxed);
    let tmp = slots_dir.join(format!(
        ".{slot_name}.meta.tmp.{}.{nonce}",
        std::process::id()
    ));
    let bytes = serde_json::to_vec(&meta).ok()?;
    if std::fs::write(&tmp, bytes).is_ok() && std::fs::rename(&tmp, &dest).is_ok() {
        Some(dest)
    } else {
        let _ = std::fs::remove_file(&tmp);
        None
    }
}

fn try_acquire_named_slot(
    root: &Path,
    slot_name: &str,
    meta: Option<&SlotMeta>,
) -> Result<Option<Slot>> {
    let slots_dir = root.join("slots");
    std::fs::create_dir_all(&slots_dir)?;
    let f = std::fs::OpenOptions::new()
        .create(true)
        .read(true)
        .write(true)
        .truncate(false)
        .open(slots_dir.join(slot_name))?;
    match f.try_lock_exclusive() {
        Ok(()) => {
            let meta_path = meta.and_then(|m| write_slot_meta(&slots_dir, slot_name, m));
            Ok(Some(Slot {
                _f: f,
                slot_name: slot_name.to_string(),
                meta_path,
            }))
        }
        Err(_) => Ok(None),
    }
}

fn try_acquire_slot_with_meta(
    root: &Path,
    n: usize,
    meta: Option<&SlotMeta>,
) -> Result<Option<(Slot, usize)>> {
    let slots_dir = root.join("slots");
    std::fs::create_dir_all(&slots_dir)?;
    let mut busy = 0;
    for i in 0..n.max(1) {
        let slot_name = format!("slot_{i}");
        let f = std::fs::OpenOptions::new()
            .create(true)
            .read(true)
            .write(true)
            .truncate(false)
            .open(slots_dir.join(&slot_name))?;
        match f.try_lock_exclusive() {
            Ok(()) => {
                let meta_path = meta.and_then(|m| write_slot_meta(&slots_dir, &slot_name, m));
                return Ok(Some((
                    Slot {
                        _f: f,
                        slot_name,
                        meta_path,
                    },
                    busy,
                )));
            }
            Err(_) => busy += 1,
        }
    }
    Ok(None)
}

/// Try to grab one free slot without blocking. Returns `(slot, busy_count)` where
/// `busy_count` is how many of the N slots were already taken, or `None` if all
/// N are busy.
pub fn try_acquire_slot(root: &Path, n: usize) -> Result<Option<(Slot, usize)>> {
    try_acquire_slot_with_meta(root, n, None)
}

/// Acquire one of N slots, polling until one frees. Returns the held slot, the
/// time spent waiting (ms), and how many slots were busy when we got in.
pub fn acquire_slot(root: &Path, n: usize) -> Result<(Slot, u64, usize)> {
    let start = now_ms();
    loop {
        if let Some((slot, busy)) = try_acquire_slot(root, n)? {
            let waited = now_ms().saturating_sub(start) as u64;
            return Ok((slot, waited, busy));
        }
        std::thread::sleep(Duration::from_millis(150));
    }
}

/// Strictly read-only probe of whether the dedicated fast-lane slot (`slots/slot_fast`) is held.
pub fn probe_fast_slot_busy(root: &Path) -> bool {
    let path = root.join("slots").join("slot_fast");
    if !path.is_file() {
        return false;
    }
    let Ok(f) = std::fs::OpenOptions::new()
        .read(true)
        .write(true)
        .open(&path)
    else {
        return false;
    };
    match f.try_lock_exclusive() {
        Ok(()) => {
            let _ = f.unlock();
            false
        }
        Err(_) => true,
    }
}

/// Strictly read-only inspection of currently locked global slots (`slot_0..slot_{cap-1}` plus
/// `slot_fast`) and their sibling `.meta` holder records. Never creates files or directories.
pub fn inspect_active_slots(root: &Path, cap: usize) -> Vec<SlotMeta> {
    let slots_dir = root.join("slots");
    if !slots_dir.is_dir() {
        return Vec::new();
    }
    let mut names: Vec<String> = (0..cap.max(1)).map(|i| format!("slot_{i}")).collect();
    names.push("slot_fast".to_string());
    let mut out = Vec::new();
    for name in names {
        let path = slots_dir.join(&name);
        if !path.is_file() {
            continue;
        }
        let Ok(f) = std::fs::OpenOptions::new()
            .read(true)
            .write(true)
            .open(&path)
        else {
            continue;
        };
        match f.try_lock_exclusive() {
            Ok(()) => {
                let _ = f.unlock();
            }
            Err(_) => {
                let meta_path = slots_dir.join(format!("{name}.meta"));
                let parsed = std::fs::read_to_string(&meta_path)
                    .ok()
                    .and_then(|s| serde_json::from_str::<SlotMeta>(&s).ok())
                    .unwrap_or(SlotMeta {
                        slot_name: name.clone(),
                        pid: 0,
                        lane: "unknown".into(),
                        subcmd: "cargo".into(),
                        worktree: String::new(),
                        started_ms: 0,
                    });
                out.push(parsed);
            }
        }
    }
    out
}

/// Compact one-line summary of active slot holders for stderr wait messages and `vox-broker status`.
pub fn format_active_slots_brief(slots: &[SlotMeta], now: u128) -> String {
    if slots.is_empty() {
        return "none".to_string();
    }
    slots
        .iter()
        .map(|s| {
            let wt = Path::new(&s.worktree)
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or(&s.worktree);
            let age_s = if s.started_ms > 0 {
                now.saturating_sub(s.started_ms) / 1000
            } else {
                0
            };
            format!(
                "{}:pid={}({},{},{}s)",
                s.slot_name, s.pid, s.subcmd, wt, age_s
            )
        })
        .collect::<Vec<_>>()
        .join(", ")
}

fn fast_lane_enabled_from_env() -> bool {
    !std::env::var("VOX_BROKER_FAST_LANE").is_ok_and(|v| {
        matches!(
            v.trim().to_ascii_lowercase().as_str(),
            "0" | "false" | "no" | "off"
        )
    })
}

#[allow(clippy::too_many_arguments)]
fn try_claim_lane_slot(
    root: &Path,
    cap: usize,
    lane: BuildLane,
    fast_lane_enabled: bool,
    meta: &SlotMeta,
    cpu_idle_pct: Option<f64>,
    mem: MemoryPressure,
    load_1m: Option<f64>,
    parallelism: usize,
) -> Result<Option<(Slot, usize)>> {
    if lane == BuildLane::Fast
        && fast_lane_enabled
        && mem != MemoryPressure::Critical
        && let Some(slot) = try_acquire_named_slot(root, "slot_fast", Some(meta))?
    {
        let busy = probe_busy_slots(root, cap)?;
        return Ok(Some((slot, busy)));
    }
    let held = probe_busy_slots(root, cap)?;
    if should_admit_pressure(cpu_idle_pct, mem, load_1m, parallelism, held, cap)
        && let Some((slot, busy)) = try_acquire_slot_with_meta(root, cap, Some(meta))?
    {
        return Ok(Some((slot, busy)));
    }
    Ok(None)
}

/// Global FIFO, pressure-aware, fast/heavy-lane slot acquisition with pre-wait progress callbacks
/// and termination-signal cancellation (`Ok(None)` when interrupted by SIGINT/SIGTERM/SIGHUP).
pub fn acquire_slot_for_lane(
    root: &Path,
    cap: usize,
    lane: BuildLane,
    meta: SlotMeta,
    heartbeat: Duration,
    mut on_wait: impl FnMut(usize, usize, &[SlotMeta], Duration),
) -> Result<Option<(Slot, u64, usize)>> {
    let start = Instant::now();
    let fast_lane_enabled = fast_lane_enabled_from_env();
    let parallelism = std::thread::available_parallelism()
        .map(|n| n.get())
        .unwrap_or(1);

    // Zero-wait fast path for Fast lane when slot_fast is open and memory is not critical.
    if lane == BuildLane::Fast && fast_lane_enabled {
        let mem = sample_memory_pressure();
        if mem != MemoryPressure::Critical
            && let Some(slot) = try_acquire_named_slot(root, "slot_fast", Some(&meta))?
        {
            let busy = probe_busy_slots(root, cap)?;
            return Ok(Some((slot, start.elapsed().as_millis() as u64, busy)));
        }
    }

    // Enter lane-scoped global FIFO queue so waiters never starve in polling races.
    let gq = FairQueue::new(&root.join("global-queue"), lane.as_str())?;
    let seq = gq.take_ticket(&meta.subcmd)?;
    let mut logged_wait = false;
    let Some(turn_ticket) = gq.acquire_with_progress(seq, heartbeat, |pos, el| {
        logged_wait = true;
        let active = inspect_active_slots(root, cap);
        let busy = probe_busy_slots(root, cap).unwrap_or(0);
        on_wait(pos, busy, &active, el);
    })?
    else {
        return Ok(None);
    };

    // Head-of-line: poll until admitted + slot claimed, sampling real CPU idle delta across ticks.
    let mut last_log = Instant::now();
    let mut prev_ticks = sample_cpu_ticks();
    let mut cpu_idle_pct: Option<f64> = None;
    loop {
        if crate::resolve::received_termination_signal().is_some() {
            drop(turn_ticket);
            return Ok(None);
        }
        let mem = sample_memory_pressure();
        let load_1m = load_average_1m();
        if let Some((slot, busy)) = try_claim_lane_slot(
            root,
            cap,
            lane,
            fast_lane_enabled,
            &meta,
            cpu_idle_pct,
            mem,
            load_1m,
            parallelism,
        )? {
            drop(turn_ticket);
            return Ok(Some((slot, start.elapsed().as_millis() as u64, busy)));
        }
        if !logged_wait || (!heartbeat.is_zero() && last_log.elapsed() >= heartbeat) {
            logged_wait = true;
            last_log = Instant::now();
            let active = inspect_active_slots(root, cap);
            let busy = probe_busy_slots(root, cap).unwrap_or(0);
            on_wait(0, busy, &active, start.elapsed());
        }
        std::thread::sleep(Duration::from_millis(150));
        if let (Some(before), Some(after)) = (prev_ticks, sample_cpu_ticks()) {
            cpu_idle_pct = cpu_idle_percent(before, after);
            prev_ticks = Some(after);
        }
    }
}

/// Count how many of the N slots are currently held, WITHOUT disturbing them:
/// each slot is probed with a non-blocking lock attempt and immediately
/// released if acquired (never held past the probe). Unlike
/// [`try_acquire_slot`] this never returns a slot to the caller, so calling it
/// (e.g. from a read-only status viewer) can't itself perturb the count it's
/// trying to measure.
///
/// This is inherently a **sample, not a snapshot**: another process may take
/// or release a slot between this probing two different slot files, so the
/// count can be stale the instant it's returned.
pub fn probe_busy_slots(root: &Path, n: usize) -> Result<usize> {
    let slots_dir = root.join("slots");
    if !slots_dir.is_dir() {
        return Ok(0);
    }
    let mut busy = 0;
    for i in 0..n.max(1) {
        let path = slots_dir.join(format!("slot_{i}"));
        if !path.is_file() {
            continue; // never claimed yet -> free
        }
        let f = std::fs::OpenOptions::new()
            .read(true)
            .write(true)
            .open(&path)?;
        match f.try_lock_exclusive() {
            Ok(()) => {
                let _ = f.unlock();
            }
            Err(_) => busy += 1,
        }
    }
    Ok(busy)
}

/// 1-minute load average, or `None` where the OS does not report one.
#[allow(unsafe_code)]
pub fn load_average_1m() -> Option<f64> {
    #[cfg(unix)]
    {
        let mut v = [0f64; 3];
        // SAFETY: getloadavg writes at most `nelem` doubles into the provided buffer.
        let n = unsafe { libc::getloadavg(v.as_mut_ptr(), 3) };
        (n >= 1).then_some(v[0])
    }
    #[cfg(not(unix))]
    {
        None
    }
}

/// Like [`acquire_slot`], but a free slot is taken only when [`should_admit`] agrees.
pub fn acquire_slot_adaptive(root: &Path, cap: usize) -> Result<(Slot, u64, usize)> {
    let start = now_ms();
    let parallelism = std::thread::available_parallelism()
        .map(|n| n.get())
        .unwrap_or(1);
    loop {
        let held = probe_busy_slots(root, cap)?;
        if should_admit(load_average_1m(), parallelism, held, cap)
            && let Some((slot, busy)) = try_acquire_slot(root, cap)?
        {
            return Ok((slot, now_ms().saturating_sub(start) as u64, busy));
        }
        // drift-allow(timeout-literal,duplicate-numeric-literal): local wait/poll bound, not an HTTP request timeout; a shared constant needs a vox-config edge
        // drift-allow(timeout-literal,duplicate-numeric-literal): local wait/poll bound, not an HTTP request timeout; a shared constant needs a vox-config edge
        std::thread::sleep(Duration::from_millis(500));
    }
}

/// Marker for an in-flight build identity; holds an exclusive lock on its entry for
/// the build's lifetime. Dropping it unlocks and removes the marker.
pub struct Inflight {
    _f: Option<std::fs::File>,
    path: PathBuf,
}

impl Drop for Inflight {
    fn drop(&mut self) {
        if let Some(f) = self._f.take() {
            let _ = f.unlock();
            drop(f);
        }
        let _ = std::fs::remove_file(&self.path);
    }
}

/// Register this build's identity (`key`) and report whether another in-flight
/// build already shares it (a true coalescing opportunity, cross-worktree).
/// Holds an exclusive lock on its entry for the build's lifetime, and removes any
/// stale entry whose lock can be acquired (its owner is gone).
pub fn register_inflight(root: &Path, key: &str) -> Result<(Inflight, bool)> {
    let dir = root.join("inflight");
    std::fs::create_dir_all(&dir)?;
    let mut coalesce = false;
    if let Ok(rd) = std::fs::read_dir(&dir) {
        for e in rd.flatten() {
            let p = e.path();
            if !p.is_file() {
                continue;
            }
            let Ok(f) = std::fs::OpenOptions::new().read(true).write(true).open(&p) else {
                if std::fs::read_to_string(&p)
                    .map(|s| s.trim() == key)
                    .unwrap_or(false)
                {
                    coalesce = true;
                }
                continue;
            };

            match f.try_lock_exclusive() {
                Ok(()) => {
                    // Lock acquired -> owner is gone -> reap stale entry.
                    let _ = f.unlock();
                    drop(f);
                    let _ = std::fs::remove_file(&p);
                }
                Err(_) => {
                    // Entry is locked by an active process -> still in-flight.
                    drop(f);
                    if std::fs::read_to_string(&p)
                        .map(|s| s.trim() == key)
                        .unwrap_or(false)
                    {
                        coalesce = true;
                    }
                }
            }
        }
    }
    static COUNTER: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let seq = COUNTER.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let mine = dir.join(format!("{}-{}-{}", std::process::id(), now_ms(), seq));
    let mut f = std::fs::OpenOptions::new()
        .create(true)
        .read(true)
        .write(true)
        .truncate(true)
        .open(&mine)?;
    f.try_lock_exclusive()?;
    use std::io::Write;
    f.write_all(key.as_bytes())?;
    f.flush()?;
    Ok((
        Inflight {
            _f: Some(f),
            path: mine,
        },
        coalesce,
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn semaphore_caps_concurrency() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path();
        // N=2: take both slots, the 3rd try must fail until one is released.
        let (s1, b1) = try_acquire_slot(root, 2).unwrap().unwrap();
        assert_eq!(b1, 0);
        let (_s2, b2) = try_acquire_slot(root, 2).unwrap().unwrap();
        assert_eq!(b2, 1);
        assert!(
            try_acquire_slot(root, 2).unwrap().is_none(),
            "3rd must be blocked"
        );
        drop(s1);
        assert!(
            try_acquire_slot(root, 2).unwrap().is_some(),
            "freed slot reusable"
        );
    }

    #[test]
    fn semaphore_caps_concurrency_with_reservation() {
        // Same shape as `semaphore_caps_concurrency`, but exercising the
        // scenario the reservation exists for: an effective cap of 1 (base 3,
        // reserved 2) must serialize -- hold a slot, prove the second
        // acquisition is blocked, release, and prove it succeeds again. This
        // is the deliberate proof the brief asks for in place of a timing race.
        let n = effective_max_concurrent_from(Some("3"), Some("2"), 24);
        assert_eq!(n, 1);
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path();
        let (s1, b1) = try_acquire_slot(root, n).unwrap().unwrap();
        assert_eq!(b1, 0);
        assert!(
            try_acquire_slot(root, n).unwrap().is_none(),
            "reserved-down cap of 1 must block a second acquisition"
        );
        drop(s1);
        assert!(
            try_acquire_slot(root, n).unwrap().is_some(),
            "freed slot reusable"
        );
    }

    #[test]
    fn probe_busy_slots_never_holds_what_it_counts() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path();
        assert_eq!(probe_busy_slots(root, 2).unwrap(), 0, "nothing held yet");

        let (_s1, _) = try_acquire_slot(root, 2).unwrap().unwrap();
        assert_eq!(probe_busy_slots(root, 2).unwrap(), 1);

        // The probe must not itself hold the free slot: a real acquire must
        // still succeed right after probing.
        let (_s2, busy) = try_acquire_slot(root, 2).unwrap().unwrap();
        assert_eq!(busy, 1);
        assert_eq!(probe_busy_slots(root, 2).unwrap(), 2);
    }

    #[test]
    fn probe_busy_slots_on_missing_root_is_zero() {
        let tmp = tempfile::tempdir().unwrap();
        // Root exists but `slots/` was never created -- broker never ran.
        assert_eq!(probe_busy_slots(tmp.path(), 4).unwrap(), 0);
    }

    #[test]
    fn reserved_slots_logic() {
        assert_eq!(reserved_slots_from(None), 0);
        assert_eq!(reserved_slots_from(Some("0")), 0);
        assert_eq!(reserved_slots_from(Some("3")), 3);
        assert_eq!(reserved_slots_from(Some("-1")), 0, "negative -> ignored");
        assert_eq!(reserved_slots_from(Some("xx")), 0, "unparseable -> ignored");
    }

    #[test]
    fn effective_max_concurrent_logic() {
        // No reservation: falls through to (parallelism / 3).clamp(2, 8) -> 8 for 24 cores.
        assert_eq!(effective_max_concurrent_from(None, None, 24), 8);
        assert_eq!(effective_max_concurrent_from(None, Some("0"), 24), 8);
        // Normal reservation: base 8, reserve 3 -> 5.
        assert_eq!(effective_max_concurrent_from(None, Some("3"), 24), 5);
        // Reservation exceeding the base cap floors at 1, never 0.
        assert_eq!(effective_max_concurrent_from(None, Some("99"), 24), 1);
        // Reservation applies AFTER an explicit override too.
        assert_eq!(effective_max_concurrent_from(Some("4"), Some("1"), 24), 3);
        assert_eq!(effective_max_concurrent_from(Some("4"), Some("10"), 24), 1);
        // Unparseable reservation is ignored (treated as 0).
        assert_eq!(
            effective_max_concurrent_from(Some("4"), Some("nope"), 24),
            4
        );
    }

    #[test]
    fn inflight_detects_same_key() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path();
        let (_a, c1) = register_inflight(root, "build|h1").unwrap();
        assert!(!c1); // first of its kind
        let (_b, c2) = register_inflight(root, "build|h1").unwrap();
        assert!(c2); // matches the in-flight one
        let (_d, c3) = register_inflight(root, "test|h2").unwrap();
        assert!(!c3); // different identity
    }

    #[test]
    fn inflight_marker_removed_on_drop() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path();
        {
            let (_g, _) = register_inflight(root, "k").unwrap();
            let count = std::fs::read_dir(root.join("inflight")).unwrap().count();
            assert_eq!(count, 1);
        }
        let count = std::fs::read_dir(root.join("inflight")).unwrap().count();
        assert_eq!(count, 0);
    }

    #[test]
    fn admits_the_first_build_regardless_of_load() {
        assert!(should_admit(Some(1000.0), 8, 0, 8));
    }

    #[test]
    fn admits_another_build_only_while_the_machine_has_idle_cores() {
        assert!(should_admit(Some(5.0), 8, 1, 8));
        assert!(!should_admit(Some(8.0), 8, 1, 8));
        assert!(!should_admit(Some(12.5), 8, 2, 8));
    }

    #[test]
    fn never_exceeds_the_slot_cap() {
        assert!(!should_admit(Some(0.0), 8, 8, 8));
    }

    #[test]
    fn without_a_load_reading_admits_one_build_at_a_time() {
        assert!(should_admit(None, 8, 0, 8));
        assert!(!should_admit(None, 8, 1, 8));
    }

    #[test]
    fn default_cap_follows_the_machine_with_clamped_thirds() {
        assert_eq!(max_concurrent_from(None, 18), 6);
        assert_eq!(max_concurrent_from(None, 24), 8);
        assert_eq!(max_concurrent_from(None, 1), 1);
        assert_eq!(max_concurrent_from(Some("3"), 18), 3);
        // Invalid or zero overrides fall back to the machine default.
        assert_eq!(max_concurrent_from(Some("0"), 18), 6);
        assert_eq!(max_concurrent_from(Some("xx"), 18), 6);
    }

    #[test]
    fn adaptive_build_jobs_scales_with_load_and_respects_bounds() {
        assert_eq!(adaptive_build_jobs(18, None), 18);
        assert_eq!(adaptive_build_jobs(18, Some(0.0)), 18);
        assert_eq!(adaptive_build_jobs(18, Some(14.4)), 11);
        assert_eq!(adaptive_build_jobs(18, Some(60.0)), 4);
        assert_eq!(adaptive_build_jobs(2, Some(10.0)), 2);
    }

    #[test]
    fn stale_inflight_entry_is_reaped_while_locked_one_survives() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path();
        let inflight_dir = root.join("inflight");
        std::fs::create_dir_all(&inflight_dir).unwrap();

        // 1. Hold a live locked inflight entry.
        let (live, _) = register_inflight(root, "live_key").unwrap();
        assert!(live.path.exists());

        // 2. Create an unlocked entry (simulating a dead process that crashed).
        let stale = inflight_dir.join("stale_unlocked");
        std::fs::write(&stale, "stale_key").unwrap();
        assert!(stale.exists());

        // 3. Register a new entry; this must reap the unlocked stale file.
        let (_another, _) = register_inflight(root, "another_key").unwrap();

        assert!(!stale.exists(), "stale unlocked entry should be reaped");
        assert!(live.path.exists(), "locked entry must survive reaping");
    }

    #[test]
    fn pressure_admission_uses_cpu_idle_and_memory_instead_of_macos_load_spike() {
        // First build always runs even under critical memory or massive load.
        assert!(should_admit_pressure(
            Some(0.0),
            MemoryPressure::Critical,
            Some(200.0),
            18,
            0,
            6
        ));
        // High macOS Metal/IO load_1m (144) with real 40% CPU idle & normal RAM MUST admit slot #2!
        assert!(should_admit_pressure(
            Some(40.0),
            MemoryPressure::Normal,
            Some(144.0),
            18,
            1,
            6
        ));
        // Genuinely saturated CPU (< 15% idle) refuses slot #2 even if load_1m is low.
        assert!(!should_admit_pressure(
            Some(5.0),
            MemoryPressure::Normal,
            Some(4.0),
            18,
            1,
            6
        ));
        // Critical memory pressure blocks all additional slots regardless of idle CPU.
        assert!(!should_admit_pressure(
            Some(80.0),
            MemoryPressure::Critical,
            Some(1.0),
            18,
            1,
            6
        ));
        // Warn memory pressure caps at 2 concurrent builds.
        assert!(should_admit_pressure(
            Some(80.0),
            MemoryPressure::Warn,
            Some(1.0),
            18,
            1,
            6
        ));
        assert!(!should_admit_pressure(
            Some(80.0),
            MemoryPressure::Warn,
            Some(1.0),
            18,
            2,
            6
        ));
        // Without CPU delta yet, falls back to load < parallelism.
        assert!(should_admit_pressure(
            None,
            MemoryPressure::Normal,
            Some(6.0),
            18,
            1,
            6
        ));
        assert!(!should_admit_pressure(
            None,
            MemoryPressure::Normal,
            Some(90.0),
            18,
            1,
            6
        ));
    }

    #[test]
    fn slot_aware_build_jobs_divides_cores_by_active_slots_and_memory_pressure() {
        assert_eq!(slot_aware_build_jobs(18, 1, MemoryPressure::Normal), 18);
        assert_eq!(slot_aware_build_jobs(18, 2, MemoryPressure::Normal), 9);
        assert_eq!(slot_aware_build_jobs(18, 3, MemoryPressure::Normal), 6);
        assert_eq!(slot_aware_build_jobs(18, 6, MemoryPressure::Normal), 4);
        assert_eq!(slot_aware_build_jobs(18, 1, MemoryPressure::Warn), 9);
        assert_eq!(slot_aware_build_jobs(18, 2, MemoryPressure::Critical), 4);
        assert_eq!(slot_aware_build_jobs(2, 4, MemoryPressure::Normal), 2);
    }

    #[test]
    fn cpu_and_linux_parsers_and_host_samplers_work() {
        let a = CpuTicks {
            active: 100,
            idle: 100,
        };
        let b = CpuTicks {
            active: 130,
            idle: 170,
        };
        assert_eq!(cpu_idle_percent(a, b), Some(70.0));
        assert_eq!(cpu_idle_percent(a, a), None);

        assert_eq!(
            parse_linux_meminfo_pressure("MemTotal: 10000 kB\nMemAvailable: 5000 kB\n"),
            MemoryPressure::Normal
        );
        assert_eq!(
            parse_linux_meminfo_pressure("MemTotal: 10000 kB\nMemAvailable: 1200 kB\n"),
            MemoryPressure::Warn
        );
        assert_eq!(
            parse_linux_meminfo_pressure("MemTotal: 10000 kB\nMemAvailable: 500 kB\n"),
            MemoryPressure::Critical
        );

        let parsed = parse_linux_proc_stat_cpu("cpu  100 20 30 400 50 10 5 0\n").unwrap();
        assert_eq!(
            parsed,
            CpuTicks {
                active: 165,
                idle: 450
            }
        );

        // Live platform samplers must not panic and on macOS/Linux return valid ticks.
        let _ = sample_memory_pressure();
        #[cfg(any(target_os = "macos", target_os = "linux"))]
        assert!(sample_cpu_ticks().is_some());
    }

    #[test]
    fn fast_lane_bypasses_saturated_heavy_slots_and_inspects_active_meta() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path();

        // Read-only probes on empty root return clean defaults without creating dirs.
        assert!(!probe_fast_slot_busy(root));
        assert!(inspect_active_slots(root, 2).is_empty());
        assert_eq!(format_active_slots_brief(&[], 1000), "none");

        let heavy_meta = SlotMeta {
            slot_name: String::new(),
            pid: 1111,
            lane: "heavy".into(),
            subcmd: "build".into(),
            worktree: "/tmp/vox-pr-823".into(),
            started_ms: 1000,
        };
        let (heavy_slot, _, _) = acquire_slot_for_lane(
            root,
            1,
            BuildLane::Heavy,
            heavy_meta,
            Duration::from_secs(1),
            |_, _, _, _| {},
        )
        .unwrap()
        .expect("heavy slot acquired");
        assert_eq!(heavy_slot.name(), "slot_0");

        let fast_meta = SlotMeta {
            slot_name: String::new(),
            pid: 2222,
            lane: "fast".into(),
            subcmd: "check".into(),
            worktree: "/tmp/vox".into(),
            started_ms: 2000,
        };
        let (fast_slot, _, _) = acquire_slot_for_lane(
            root,
            1,
            BuildLane::Fast,
            fast_meta,
            Duration::from_secs(1),
            |_, _, _, _| panic!("fast slot must not wait behind heavy slot_0"),
        )
        .unwrap()
        .expect("fast slot acquired immediately");
        assert_eq!(fast_slot.name(), "slot_fast");
        assert!(probe_fast_slot_busy(root));

        let active = inspect_active_slots(root, 1);
        assert_eq!(active.len(), 2);
        let brief = format_active_slots_brief(&active, 6000);
        assert!(
            brief.contains("slot_0:pid=1111(build,vox-pr-823,5s)"),
            "{brief}"
        );
        assert!(
            brief.contains("slot_fast:pid=2222(check,vox,4s)"),
            "{brief}"
        );

        drop(fast_slot);
        drop(heavy_slot);
        assert!(!probe_fast_slot_busy(root));
        assert!(inspect_active_slots(root, 1).is_empty());
    }
}
