//! Training run summary type.
//!
//! Ported from `vox-populi/src/mens/tensor/backend.rs` (SP3 sub-batch C).

use serde::{Deserialize, Serialize};

/// Summary of a completed training run.
#[derive(Debug, Serialize, Deserialize)]
pub struct TrainingSummary {
    pub wall_secs: f64,
    pub total_steps: usize,
    pub total_tokens: usize,
    pub ms_per_step: f64,
}

/// Per-reason skip counts of one training run, as written to `training_skip_stats.json`.
#[derive(Debug, Clone, Copy, Default)]
pub struct SkipCounts {
    pub optimizer_steps_executed: usize,
    pub micro_steps_executed: usize,
    pub skip_no_supervised_positions: u64,
    pub skip_short_seq: u64,
    pub skip_curriculum: u64,
    pub skip_token_id_oob: u64,
    /// `syntax_spans` the encoder could not place (summed over every encode).
    pub skipped_syntax_spans: u64,
}

/// Write `training_skip_stats.json` into `out`. `skipped_syntax_spans` is what
/// `vox ml canary receipt` reads: a run that skipped any span fails `CANARY-03` calibration.
/// Returns the no-supervised-position skip rate.
pub fn write_training_skip_stats(out: &std::path::Path, c: SkipCounts) -> anyhow::Result<f64> {
    let total_seen =
        c.skip_no_supervised_positions + c.skip_short_seq + c.micro_steps_executed as u64;
    let no_supervised_skip_rate = if total_seen > 0 {
        c.skip_no_supervised_positions as f64 / total_seen as f64
    } else {
        0.0
    };
    std::fs::write(
        out.join("training_skip_stats.json"),
        serde_json::to_string_pretty(&serde_json::json!({
            "schema": "vox_mens_training_skip_stats_v1",
            "optimizer_steps_executed": c.optimizer_steps_executed,
            "micro_steps_executed": c.micro_steps_executed,
            "skip_no_supervised_positions": c.skip_no_supervised_positions,
            "skip_short_seq": c.skip_short_seq,
            "skip_curriculum": c.skip_curriculum,
            "skip_token_id_oob": c.skip_token_id_oob,
            "skipped_syntax_spans": c.skipped_syntax_spans,
            "no_supervised_skip_rate": no_supervised_skip_rate
        }))?,
    )?;
    Ok(no_supervised_skip_rate)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn skip_stats_file_carries_skipped_syntax_spans() {
        let dir = tempfile::tempdir().unwrap();
        write_training_skip_stats(
            dir.path(),
            SkipCounts {
                micro_steps_executed: 9,
                skip_no_supervised_positions: 1,
                skipped_syntax_spans: 3,
                ..Default::default()
            },
        )
        .unwrap();
        let v: serde_json::Value = serde_json::from_str(
            &std::fs::read_to_string(dir.path().join("training_skip_stats.json")).unwrap(),
        )
        .unwrap();
        assert_eq!(v["skipped_syntax_spans"], 3);
        assert_eq!(v["schema"], "vox_mens_training_skip_stats_v1");
        assert!((v["no_supervised_skip_rate"].as_f64().unwrap() - 0.1).abs() < 1e-9);
    }
}
