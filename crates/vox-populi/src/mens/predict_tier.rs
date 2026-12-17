//! Prediction latency tiers: the pure rules behind spike S1 (`vox mens predict-bench`).
//!
//! Percentiles are nearest-rank, so a reported p95 is always a value that was observed. The
//! sharing, slot and budget verdicts are functions of the measured cells and nothing else; the
//! checkers in this module recompute them, so a hand-edited number or verdict fails.

use serde::{Deserialize, Serialize};
use std::sync::OnceLock;

use super::predict_tier_policy::Policy;

/// The S1 receipt, relative to the workspace root.
pub const S1_RECEIPT_REL: &str = "contracts/reports/mens-predict-ttft-s1.v1.json";
/// The tier budgets plan 06 reads, relative to the workspace root.
pub const TIERS_REL: &str = "contracts/mens/predict-latency-tiers.v1.yaml";
/// Environment knob overriding the prefix-cache LRU slot count (default 2, clamped to 1..=16).
pub const PREFIX_CACHE_SLOTS_ENV: &str = "VOX_MENS_PREFIX_CACHE_SLOTS";
pub const RECEIPT_SCHEMA: &str = "vox_mens_predict_ttft_s1_v1";
pub const TIERS_SCHEMA: &str = "vox_predict_latency_tiers_v1";

/// Design budgets and hard ceilings, milliseconds of p95 time to first token.
pub const LIVE_DESIGN_MS: u64 = 150;
pub const LIVE_CEILING_MS: u64 = 300;
pub const TURN_END_DESIGN_MS: u64 = 1000;
pub const TURN_END_CEILING_MS: u64 = 2000;
/// Every committed cell carries at least this many samples.
pub const MIN_SAMPLES: usize = 40;
/// A hit cell is valid when at least this share of its requests saw prefix-cache hit tokens.
pub const MIN_HIT_FRACTION: f64 = 0.8;

/// The ten cells of the S1 matrix. The governing cells are the ones a budget is judged against.
pub const CELL_IDS: [&str; 10] = [
    "idle_hit_200",
    "idle_miss_200",
    "idle_hit_400",
    "idle_miss_400",
    "idle_hit_800",
    "idle_miss_800",
    CELL_SHARED_LOAD,
    CELL_DEDICATED_LOAD,
    CELL_SLOTS_2,
    CELL_SLOTS_8,
];
pub const CELL_SHARED_LOAD: &str = "shared_load_hit_400";
pub const CELL_DEDICATED_LOAD: &str = "dedicated_load_hit_400";
pub const CELL_SLOTS_2: &str = "slots2_interleave4_hit_400";
pub const CELL_SLOTS_8: &str = "slots8_interleave4_hit_400";
pub const CELL_LIVE_GOVERNING: &str = "idle_hit_400";
pub const CELL_TURN_END_GOVERNING: &str = "idle_miss_800";

/// Summary of one cell's time-to-first-token samples, in milliseconds.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Percentiles {
    pub n: usize,
    pub min: u64,
    pub p50: u64,
    pub p95: u64,
    pub max: u64,
}

/// One measured cell of the S1 matrix, as stored in the receipt. `valid` is false when the cell
/// failed its own cache expectation; such a cell keeps its numbers and reason for diagnosis but
/// feeds no decision, and a committed receipt holds none.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CellResult {
    pub id: String,
    /// `hit` or `miss`: what the cell expected of the prefix cache.
    pub cache: String,
    pub tail_tokens: usize,
    pub interleave: usize,
    pub n: usize,
    pub valid: bool,
    pub invalid_reason: Option<String>,
    pub client_ttft_ms: Option<Percentiles>,
    pub server_ttft_mean_ms: Option<f64>,
    pub hit_tokens_delta: u64,
    pub hit_request_fraction: f64,
    pub mean_prompt_tokens: f64,
}

/// Nearest-rank summary: the value at 1-based rank `ceil(p / 100 * n)` over the sorted samples.
/// `None` for an empty slice.
pub fn summarize(samples_ms: &[u64]) -> Option<Percentiles> {
    if samples_ms.is_empty() {
        return None;
    }
    let mut sorted = samples_ms.to_vec();
    sorted.sort_unstable();
    let n = sorted.len();
    let at = |p: usize| sorted[(p * n).div_ceil(100).max(1) - 1];
    Some(Percentiles {
        n,
        min: sorted[0],
        p50: at(50),
        p95: at(95),
        max: sorted[n - 1],
    })
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Sharing {
    Shared,
    Dedicated,
}

/// Chat and prediction may share one engine only when chat load costs the prediction p95 at
/// most a quarter more than a dedicated engine under the same load does (D-664-1).
pub fn decide_sharing(shared_under_load_p95: u64, dedicated_under_load_p95: u64) -> Sharing {
    if shared_under_load_p95 * 4 <= dedicated_under_load_p95 * 5 {
        Sharing::Shared
    } else {
        Sharing::Dedicated
    }
}

/// Eight prefix-cache slots only when they raise the interleaved hit fraction by a quarter.
pub fn decide_slots(two_slot_hit_fraction: f64, eight_slot_hit_fraction: f64) -> usize {
    if eight_slot_hit_fraction - two_slot_hit_fraction >= 0.25 {
        8
    } else {
        2
    }
}

/// The smallest budget that leaves the reference host 25 percent headroom over its measured
/// p95, raised to the design value, or `None` when that exceeds the hard ceiling (then the host
/// never gets the tier).
pub fn feasible_budget(p95_ms: u64, design_ms: u64, ceiling_ms: u64) -> Option<u64> {
    let budget = (p95_ms * 5).div_ceil(4).max(design_ms);
    (budget <= ceiling_ms).then_some(budget)
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Hardware {
    pub id: String,
    pub os: String,
    pub arch: String,
    pub chip: String,
    pub backend: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Decisions {
    pub sharing: Sharing,
    pub slots: usize,
    pub live_budget_feasible_ms: Option<u64>,
    pub turn_end_budget_feasible_ms: Option<u64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Receipt {
    pub schema: String,
    pub recorded_at: String,
    pub build_id: String,
    pub hardware: Hardware,
    pub model: String,
    /// `models--Org--Repo/snapshots/<rev>` of the weights the engines served; never a full path.
    pub model_snapshot: String,
    pub base_pin: String,
    pub samples_per_cell: usize,
    pub warmup: usize,
    pub cache_slots_default: usize,
    pub cache_slots_more: usize,
    pub cells: Vec<CellResult>,
    /// `None` while any cell is invalid; a committed receipt always has it.
    pub decisions: Option<Decisions>,
    pub unmeasured: Vec<String>,
}

impl Receipt {
    pub fn cell(&self, id: &str) -> Option<&CellResult> {
        self.cells.iter().find(|c| c.id == id)
    }
}

fn p95_of(cells: &[CellResult], id: &str) -> Result<u64, String> {
    let cell = cells
        .iter()
        .find(|c| c.id == id)
        .ok_or_else(|| format!("cell {id} is missing"))?;
    if !cell.valid {
        return Err(format!("cell {id} is invalid and feeds no decision"));
    }
    cell.client_ttft_ms
        .map(|p| p.p95)
        .ok_or_else(|| format!("cell {id} has no percentiles"))
}

fn fraction_of(cells: &[CellResult], id: &str) -> Result<f64, String> {
    p95_of(cells, id)?;
    Ok(cells
        .iter()
        .find(|c| c.id == id)
        .map_or(0.0, |c| c.hit_request_fraction))
}

/// Every verdict, recomputed from the cells alone. The bench and both checkers call this.
pub fn decide_all(cells: &[CellResult]) -> Result<Decisions, String> {
    Ok(Decisions {
        sharing: decide_sharing(
            p95_of(cells, CELL_SHARED_LOAD)?,
            p95_of(cells, CELL_DEDICATED_LOAD)?,
        ),
        slots: decide_slots(
            fraction_of(cells, CELL_SLOTS_2)?,
            fraction_of(cells, CELL_SLOTS_8)?,
        ),
        live_budget_feasible_ms: feasible_budget(
            p95_of(cells, CELL_LIVE_GOVERNING)?,
            LIVE_DESIGN_MS,
            LIVE_CEILING_MS,
        ),
        turn_end_budget_feasible_ms: feasible_budget(
            p95_of(cells, CELL_TURN_END_GOVERNING)?,
            TURN_END_DESIGN_MS,
            TURN_END_CEILING_MS,
        ),
    })
}

/// `models--Org--Repo/snapshots/<rev>` to `Org/Repo@<rev>`; the last three path parts decide.
pub fn base_pin_from_snapshot(path: &str) -> Result<String, String> {
    let parts: Vec<&str> = path
        .trim_end_matches(['/', '\\'])
        .split(['/', '\\'])
        .collect();
    let [.., repo_dir, "snapshots", rev] = parts.as_slice() else {
        return Err(format!(
            "{path} is not a models--Org--Repo/snapshots/<rev> path"
        ));
    };
    let (org, repo) = repo_dir
        .strip_prefix("models--")
        .and_then(|s| s.split_once("--"))
        .ok_or_else(|| format!("{repo_dir} is not a models--Org--Repo directory"))?;
    if rev.is_empty() {
        return Err(format!("{path} has an empty revision"));
    }
    Ok(format!("{org}/{repo}@{rev}"))
}

fn check_cell(c: &CellResult) -> Result<(), String> {
    let id = &c.id;
    if !c.valid {
        return Err(format!(
            "cell {id} is marked invalid; a committed receipt holds valid cells only"
        ));
    }
    if c.n < MIN_SAMPLES {
        return Err(format!(
            "cell {id} has {} samples, fewer than {MIN_SAMPLES}",
            c.n
        ));
    }
    let p = c
        .client_ttft_ms
        .ok_or_else(|| format!("cell {id} has no percentiles"))?;
    if p.n != c.n || !(p.min <= p.p50 && p.p50 <= p.p95 && p.p95 <= p.max) {
        return Err(format!(
            "cell {id} has inconsistent percentiles {p:?} for n={}",
            c.n
        ));
    }
    match c.cache.as_str() {
        "hit" if c.hit_request_fraction < MIN_HIT_FRACTION => Err(format!(
            "hit cell {id} has hit fraction {} below {MIN_HIT_FRACTION}",
            c.hit_request_fraction
        )),
        "miss" if c.hit_tokens_delta != 0 => Err(format!(
            "miss cell {id} saw {} hit tokens",
            c.hit_tokens_delta
        )),
        "hit" | "miss" => Ok(()),
        other => Err(format!("cell {id} has unknown cache mode {other}")),
    }
}

/// Conformance of a committed S1 receipt: every cell valid and complete, the base pin implied by
/// the snapshot path, CUDA and CPU unmeasured, and every recorded decision equal to the one
/// recomputed from the cells.
pub fn check_s1_receipt(r: &Receipt) -> Result<(), String> {
    if r.schema != RECEIPT_SCHEMA {
        return Err(format!(
            "receipt schema {} is not {RECEIPT_SCHEMA}",
            r.schema
        ));
    }
    if r.hardware.id.trim().is_empty() {
        return Err("receipt has no hardware id".into());
    }
    for backend in ["cuda", "cpu"] {
        if !r.unmeasured.iter().any(|u| u == backend) {
            return Err(format!("receipt does not list {backend} as unmeasured"));
        }
    }
    if r.hardware.backend == "cuda" || r.hardware.backend == "cpu" {
        return Err(format!(
            "backend {} is recorded as unmeasured; this receipt is Metal only",
            r.hardware.backend
        ));
    }
    if r.cells.len() != CELL_IDS.len() {
        return Err(format!(
            "receipt has {} cells, expected {}",
            r.cells.len(),
            CELL_IDS.len()
        ));
    }
    for id in CELL_IDS {
        check_cell(r.cell(id).ok_or_else(|| format!("cell {id} is missing"))?)?;
    }
    let implied = base_pin_from_snapshot(&r.model_snapshot)?;
    if r.base_pin != implied {
        return Err(format!(
            "base_pin {} differs from the pin {implied} the snapshot path implies",
            r.base_pin
        ));
    }
    let recorded = r.decisions.as_ref().ok_or("receipt has no decisions")?;
    let recomputed = decide_all(&r.cells)?;
    if *recorded != recomputed {
        return Err(format!(
            "recorded decisions {recorded:?} differ from the recomputed {recomputed:?}"
        ));
    }
    Ok(())
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Tiers {
    pub schema: String,
    pub derived_from_receipt: String,
    pub receipt_blake3: String,
    pub reference_hardware_id: String,
    /// The p95 the budgets were compared with, copied from the receipt for readers.
    pub reference_live_p95_ms: u64,
    pub reference_turn_end_p95_ms: u64,
    /// `None` when no budget within the ceiling can leave 25 percent headroom.
    pub live_p95_ttft_ms: Option<u64>,
    pub turn_end_p95_ttft_ms: Option<u64>,
    pub sharing_verdict: Sharing,
    pub dedicated_default_endpoint: String,
    /// Runtime policy of the per-host tier decision (plan 664-06).
    pub policy: Policy,
}

/// A tracked loopback `http` URL; a small copy of the bench's boundary check because this
/// crate cannot depend on the bench crate.
// vox:defactored-from vox-ml-cli predict_bench::check_loopback 2026-12-11
fn is_loopback_http(url: &str) -> bool {
    let Some(rest) = url.strip_prefix("http://") else {
        return false;
    };
    let authority = rest.split(['/', '?', '#']).next().unwrap_or("");
    if authority.contains('@') {
        return false;
    }
    let host = match authority.strip_prefix('[') {
        Some(v6) => v6
            .split_once(']')
            .map(|(h, _)| format!("[{h}]"))
            .unwrap_or_default(),
        None => authority.split(':').next().unwrap_or("").to_string(),
    };
    matches!(host.as_str(), "127.0.0.1" | "localhost" | "[::1]")
}

fn check_budget(
    name: &str,
    budget: Option<u64>,
    p95: u64,
    feasible: Option<u64>,
    ceiling: u64,
) -> Result<(), String> {
    match (budget, feasible) {
        (Some(b), Some(_)) => {
            if b * 4 < p95 * 5 {
                return Err(format!(
                    "{name} budget {b} ms leaves under 25% headroom over the measured p95 {p95} ms"
                ));
            }
            if b > ceiling {
                return Err(format!(
                    "{name} budget {b} ms is above the {ceiling} ms ceiling"
                ));
            }
            Ok(())
        }
        (None, None) => Ok(()),
        (None, Some(f)) => Err(format!("{name} budget is null but {f} ms is feasible")),
        (Some(b), None) => Err(format!(
            "{name} budget {b} ms is set but no budget within {ceiling} ms can have the headroom"
        )),
    }
}

/// Conformance of the tier budgets against the receipt they were derived from.
pub fn check_tiers(t: &Tiers, r: &Receipt, receipt_blake3: &str) -> Result<(), String> {
    if t.schema != TIERS_SCHEMA {
        return Err(format!("tiers schema {} is not {TIERS_SCHEMA}", t.schema));
    }
    if t.derived_from_receipt != S1_RECEIPT_REL {
        return Err(format!(
            "tiers derive from {}, not {S1_RECEIPT_REL}",
            t.derived_from_receipt
        ));
    }
    if t.receipt_blake3 != receipt_blake3 {
        return Err(format!(
            "receipt_blake3 differs from the receipt file's digest {receipt_blake3}"
        ));
    }
    if t.reference_hardware_id != r.hardware.id {
        return Err("reference_hardware_id differs from the receipt's hardware id".into());
    }
    let live_p95 = p95_of(&r.cells, CELL_LIVE_GOVERNING)?;
    let turn_p95 = p95_of(&r.cells, CELL_TURN_END_GOVERNING)?;
    if (t.reference_live_p95_ms, t.reference_turn_end_p95_ms) != (live_p95, turn_p95) {
        return Err("recorded reference p95s differ from the receipt".into());
    }
    let d = decide_all(&r.cells)?;
    check_budget(
        "live",
        t.live_p95_ttft_ms,
        live_p95,
        d.live_budget_feasible_ms,
        LIVE_CEILING_MS,
    )?;
    check_budget(
        "turn-end",
        t.turn_end_p95_ttft_ms,
        turn_p95,
        d.turn_end_budget_feasible_ms,
        TURN_END_CEILING_MS,
    )?;
    if let (Some(live), Some(turn)) = (t.live_p95_ttft_ms, t.turn_end_p95_ttft_ms)
        && turn <= live
    {
        return Err(format!(
            "turn-end budget {turn} ms is not above the live budget {live} ms"
        ));
    }
    if t.sharing_verdict != d.sharing {
        return Err(format!(
            "sharing_verdict {:?} differs from the recomputed {:?}",
            t.sharing_verdict, d.sharing
        ));
    }
    t.policy.check()?;
    if !is_loopback_http(&t.dedicated_default_endpoint) {
        return Err(format!(
            "dedicated_default_endpoint {} is not a loopback http URL",
            t.dedicated_default_endpoint
        ));
    }
    Ok(())
}

/// Where a prediction goes when nothing names an endpoint.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DefaultEndpoint {
    /// The dedicated prediction engine at this loopback URL.
    Dedicated(String),
    /// S1 recorded `shared`: use the chat engine.
    Chat,
}

pub fn default_endpoint(t: &Tiers) -> DefaultEndpoint {
    match t.sharing_verdict {
        Sharing::Shared => DefaultEndpoint::Chat,
        Sharing::Dedicated => DefaultEndpoint::Dedicated(t.dedicated_default_endpoint.clone()),
    }
}

/// The tracked tier budgets, compiled in.
pub fn embedded_tiers() -> &'static Tiers {
    static TIERS: OnceLock<Tiers> = OnceLock::new();
    TIERS.get_or_init(|| {
        serde_yaml::from_str(include_str!(
            "../../../../contracts/mens/predict-latency-tiers.v1.yaml"
        ))
        .expect(
            "contracts/mens/predict-latency-tiers.v1.yaml is validated by the predict_tier tests",
        )
    })
}

#[cfg(test)]
#[path = "predict_tier_tests.rs"]
mod tests;
