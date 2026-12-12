//! Prediction latency tiers: the pure rules behind spike S1 (`vox mens predict-bench`).
//!
//! Percentiles are nearest-rank, so a reported p95 is always a value that was observed. The
//! sharing, slot and budget verdicts are functions of the measured cells and nothing else; the
//! checkers in this module recompute them, so a hand-edited number or verdict fails.

use serde::{Deserialize, Serialize};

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

#[cfg(test)]
#[path = "predict_tier_tests.rs"]
mod tests;
