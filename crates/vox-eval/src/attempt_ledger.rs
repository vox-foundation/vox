//! Cell attempt ledger and LoRA hyperparameter preflight auditing.
//!
//! Enforces the D-1 attempt budget (re-gates and incomplete/capped runs never
//! burn an attempt), `CapacityLimit` lock-out, single-cause intervention rules,
//! and preflight detection of rsLoRA below r=64, non-standard alpha/r, oversized
//! batches (> 16 sequences), and sequence-length truncation. Ledgers persist as
//! one JSON file per cell (`vox mens canary record` / `check`).

use serde::{Deserialize, Serialize};

/// Root-cause classification for a failed evaluation/training attempt.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DiagnosisClass {
    GateBookkeeping,
    DataContaminationOrCoverage,
    HyperparametersOrScale,
    CapacityLimit,
}

/// Execution status of a recorded cell attempt.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AttemptStatus {
    /// Full training + eval attempt that consumes one attempt slot.
    Completed,
    /// Re-evaluation of an existing checkpoint under updated gate/receipt rules (does not burn budget).
    ReGateOnly,
    /// Run aborted/capped before reaching completion criteria (does not burn budget).
    IncompleteCapped,
}

/// LoRA training configuration audited prior to launching a cell run.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LoraHyperparamConfig {
    pub rank: usize,
    pub alpha: f64,
    pub use_rslora: bool,
    pub learning_rate: f64,
    pub effective_batch_seqs: usize,
    pub seq_len: usize,
    pub total_rows: usize,
    pub truncated_rows: usize,
    pub spoke_id: String,
}

/// Preflight audit report produced by [`audit_lora_hyperparam_preflight`].
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LoraPreflightReport {
    pub ok: bool,
    pub lora_scale: f64,
    pub effective_lora_lr: f64,
    pub truncated_ratio: f64,
    pub violations: Vec<String>,
}

/// Audit a LoRA training configuration before spending GPU/compute budget.
#[must_use]
pub fn audit_lora_hyperparam_preflight(cfg: &LoraHyperparamConfig) -> LoraPreflightReport {
    let mut violations = Vec::new();

    if !cfg.alpha.is_finite() || cfg.alpha <= 0.0 {
        violations.push(format!("alpha must be finite and > 0.0, got {}", cfg.alpha));
    }

    if !cfg.learning_rate.is_finite() || cfg.learning_rate <= 0.0 {
        violations.push(format!(
            "learning_rate must be finite and > 0.0, got {}",
            cfg.learning_rate
        ));
    }

    if cfg.truncated_rows > cfg.total_rows {
        violations.push(format!(
            "truncated_rows ({}) cannot exceed total_rows ({})",
            cfg.truncated_rows, cfg.total_rows
        ));
    }

    let lora_scale = if cfg.rank == 0 || !cfg.alpha.is_finite() || cfg.alpha <= 0.0 {
        if cfg.rank == 0 {
            violations.push("rank must be > 0".to_string());
        }
        0.0
    } else if cfg.use_rslora {
        cfg.alpha / (cfg.rank as f64).sqrt()
    } else {
        cfg.alpha / cfg.rank as f64
    };

    let effective_lora_lr = if cfg.learning_rate.is_finite() && cfg.learning_rate > 0.0 {
        cfg.learning_rate * (lora_scale / 2.0)
    } else {
        0.0
    };
    let truncated_ratio = if cfg.total_rows == 0 {
        0.0
    } else {
        cfg.truncated_rows as f64 / cfg.total_rows as f64
    };

    // SSOT-03: rsLoRA is reserved for r >= 64; below that its alpha/sqrt(r)
    // scale silently multiplies the effective LR (5.66x at r=32, alpha=64).
    if cfg.use_rslora && cfg.rank < 64 {
        violations.push(format!(
            "rslora reserved for rank >= 64: use_rslora=true with rank={} yields lora_scale={lora_scale:.3} and effective_lora_lr={effective_lora_lr:.2e}",
            cfg.rank
        ));
    }

    // SSOT-03: standard LoRA scaling alpha/r == 2.0 at the canonical ranks.
    if matches!(cfg.rank, 16 | 32) && (cfg.alpha / cfg.rank as f64 - 2.0).abs() > 1e-9 {
        violations.push(format!(
            "standard LoRA requires alpha/rank == 2.0 for rank {}, got alpha={} ({:.3})",
            cfg.rank,
            cfg.alpha,
            cfg.alpha / cfg.rank as f64
        ));
    }

    if cfg.rank > 0 && (cfg.alpha / cfg.rank as f64) < 1.0 {
        violations.push(format!(
            "under-scaled LoRA alpha/rank ratio: alpha={} / rank={} = {:.3} < 1.0",
            cfg.alpha,
            cfg.rank,
            cfg.alpha / cfg.rank as f64
        ));
    }

    if cfg.effective_batch_seqs > 16 {
        violations.push(format!(
            "effective_batch_seqs={} > 16 violates small-batch LoRA rule",
            cfg.effective_batch_seqs
        ));
    }

    if (cfg.spoke_id == "vox-lang" || cfg.spoke_id == "harness") && cfg.seq_len < 2048 {
        violations.push(format!(
            "seq_len={} < 2048 for spoke {:?} risks severe context truncation",
            cfg.seq_len, cfg.spoke_id
        ));
    }

    if truncated_ratio > 0.05 {
        violations.push(format!(
            "truncated_ratio={truncated_ratio:.4} ({}/{}) exceeds 0.05 threshold",
            cfg.truncated_rows, cfg.total_rows
        ));
    }

    LoraPreflightReport {
        ok: violations.is_empty(),
        lora_scale,
        effective_lora_lr,
        truncated_ratio,
        violations,
    }
}

/// Single attempt entry stored in [`CellAttemptLedger`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AttemptRecord {
    pub attempt_id: String,
    pub status: AttemptStatus,
    pub passed: bool,
    pub diagnosis: Option<DiagnosisClass>,
    pub manifest_diff_axes: Vec<DiagnosisClass>,
    #[serde(default)]
    pub notes: String,
}

/// Per-(spoke, model_size) ledger enforcing D-1 attempt budgets and single-cause diagnosis discipline.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CellAttemptLedger {
    pub spoke_id: String,
    pub model_size: String,
    pub max_completed_attempts: usize,
    pub records: Vec<AttemptRecord>,
}

impl CellAttemptLedger {
    /// Default budget is 3 completed attempts per cell.
    pub const DEFAULT_MAX_COMPLETED_ATTEMPTS: usize = 3;

    /// Construct a new empty ledger with the default 3-attempt budget.
    #[must_use]
    pub fn new(spoke_id: impl Into<String>, model_size: impl Into<String>) -> Self {
        Self {
            spoke_id: spoke_id.into(),
            model_size: model_size.into(),
            max_completed_attempts: Self::DEFAULT_MAX_COMPLETED_ATTEMPTS,
            records: Vec::new(),
        }
    }

    /// Number of [`AttemptStatus::Completed`] attempts recorded so far.
    #[must_use]
    pub fn completed_count(&self) -> usize {
        self.records
            .iter()
            .filter(|r| r.status == AttemptStatus::Completed)
            .count()
    }

    /// Whether the cell has been abandoned due to [`DiagnosisClass::CapacityLimit`].
    #[must_use]
    pub fn is_abandoned(&self) -> bool {
        self.records
            .iter()
            .any(|r| r.diagnosis == Some(DiagnosisClass::CapacityLimit))
    }

    /// Append a new attempt record after enforcing D-1 budget, capacity lock, and single-cause rules.
    pub fn record_attempt(&mut self, record: AttemptRecord) -> Result<(), String> {
        if matches!(
            record.status,
            AttemptStatus::ReGateOnly | AttemptStatus::IncompleteCapped
        ) {
            self.records.push(record);
            return Ok(());
        }

        if self.is_abandoned() {
            return Err(format!(
                "cell ({}, {}) is abandoned after CapacityLimit diagnosis",
                self.spoke_id, self.model_size
            ));
        }

        let completed = self.completed_count();
        if completed >= self.max_completed_attempts {
            return Err(format!(
                "cell ({}, {}) exhausted max_completed_attempts ({completed}/{})",
                self.spoke_id, self.model_size, self.max_completed_attempts
            ));
        }

        // GATE-15 needs a diagnosis to hold the next attempt to; an undiagnosed
        // failure would let the next attempt change nothing.
        if !record.passed && record.diagnosis.is_none() {
            return Err(format!(
                "failed completed attempt {:?} must carry a DiagnosisClass",
                record.attempt_id
            ));
        }

        if let Some(prev_completed) = self
            .records
            .iter()
            .rev()
            .find(|r| r.status == AttemptStatus::Completed)
            && !prev_completed.passed
            && let Some(prev_diag) = prev_completed.diagnosis
            && !record.manifest_diff_axes.contains(&prev_diag)
        {
            return Err(format!(
                "single-cause intervention rule: prior failed attempt {:?} diagnosed {:?}, but manifest_diff_axes ({:?}) does not include it",
                prev_completed.attempt_id, prev_diag, record.manifest_diff_axes
            ));
        }

        self.records.push(record);
        Ok(())
    }

    /// Whether no further [`AttemptStatus::Completed`] attempt may be recorded
    /// (abandoned after `CapacityLimit`, or the attempt budget is spent).
    #[must_use]
    pub fn is_locked(&self) -> bool {
        self.is_abandoned() || self.completed_count() >= self.max_completed_attempts
    }

    /// Path of the persisted ledger for a cell: `<dir>/<spoke>__<size>.json`.
    pub fn cell_path(
        dir: &std::path::Path,
        spoke_id: &str,
        model_size: &str,
    ) -> Result<std::path::PathBuf, String> {
        for part in [spoke_id, model_size] {
            if part.is_empty()
                || !part
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'))
                || part.starts_with('.')
            {
                return Err(format!("invalid ledger cell component {part:?}"));
            }
        }
        Ok(dir.join(format!("{spoke_id}__{model_size}.json")))
    }

    /// Load a cell's persisted ledger, or start a fresh one when none exists.
    /// A corrupt file or a file for a different cell is an error, never a reset.
    pub fn load_or_new(
        dir: &std::path::Path,
        spoke_id: &str,
        model_size: &str,
    ) -> Result<Self, String> {
        let path = Self::cell_path(dir, spoke_id, model_size)?;
        let bytes = match std::fs::read(&path) {
            Ok(b) => b,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                return Ok(Self::new(spoke_id, model_size));
            }
            Err(e) => return Err(format!("read {}: {e}", path.display())),
        };
        let ledger: Self =
            serde_json::from_slice(&bytes).map_err(|e| format!("parse {}: {e}", path.display()))?;
        if ledger.spoke_id != spoke_id || ledger.model_size != model_size {
            return Err(format!(
                "{} holds cell ({}, {}), expected ({spoke_id}, {model_size})",
                path.display(),
                ledger.spoke_id,
                ledger.model_size
            ));
        }
        Ok(ledger)
    }

    /// Persist the ledger as `<dir>/<spoke>__<size>.json` (write-then-rename).
    pub fn save(&self, dir: &std::path::Path) -> Result<std::path::PathBuf, String> {
        let path = Self::cell_path(dir, &self.spoke_id, &self.model_size)?;
        std::fs::create_dir_all(dir).map_err(|e| format!("mkdir {}: {e}", dir.display()))?;
        let json = serde_json::to_string_pretty(self).map_err(|e| e.to_string())?;
        let tmp = path.with_extension("json.tmp");
        std::fs::write(&tmp, format!("{json}\n"))
            .and_then(|()| std::fs::rename(&tmp, &path))
            .map_err(|e| format!("write {}: {e}", path.display()))?;
        Ok(path)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn completed_record(
        id: &str,
        passed: bool,
        diagnosis: Option<DiagnosisClass>,
        manifest_diff_axes: Vec<DiagnosisClass>,
    ) -> AttemptRecord {
        AttemptRecord {
            attempt_id: id.to_string(),
            status: AttemptStatus::Completed,
            passed,
            diagnosis,
            manifest_diff_axes,
            notes: String::new(),
        }
    }

    #[test]
    fn re_gate_and_incomplete_capped_do_not_burn_attempt_budget() {
        let mut ledger = CellAttemptLedger::new("vox-lang", "4B");

        ledger
            .record_attempt(AttemptRecord {
                attempt_id: "regate-0".to_string(),
                status: AttemptStatus::ReGateOnly,
                passed: false,
                diagnosis: Some(DiagnosisClass::GateBookkeeping),
                manifest_diff_axes: vec![],
                notes: "re-score receipt".to_string(),
            })
            .unwrap();
        ledger
            .record_attempt(AttemptRecord {
                attempt_id: "capped-0".to_string(),
                status: AttemptStatus::IncompleteCapped,
                passed: false,
                diagnosis: None,
                manifest_diff_axes: vec![],
                notes: "wallclock cap".to_string(),
            })
            .unwrap();

        assert_eq!(ledger.completed_count(), 0);
        assert_eq!(ledger.records.len(), 2);

        ledger
            .record_attempt(completed_record(
                "run-1",
                false,
                Some(DiagnosisClass::HyperparametersOrScale),
                vec![],
            ))
            .unwrap();
        assert_eq!(ledger.completed_count(), 1);
    }

    #[test]
    fn fourth_completed_attempt_is_refused() {
        let mut ledger = CellAttemptLedger::new("vox-lang", "4B");

        ledger
            .record_attempt(completed_record(
                "run-1",
                false,
                Some(DiagnosisClass::HyperparametersOrScale),
                vec![],
            ))
            .unwrap();
        ledger
            .record_attempt(completed_record(
                "run-2",
                false,
                Some(DiagnosisClass::DataContaminationOrCoverage),
                vec![DiagnosisClass::HyperparametersOrScale],
            ))
            .unwrap();
        ledger
            .record_attempt(completed_record(
                "run-3",
                false,
                Some(DiagnosisClass::GateBookkeeping),
                vec![DiagnosisClass::DataContaminationOrCoverage],
            ))
            .unwrap();

        let err = ledger
            .record_attempt(completed_record(
                "run-4",
                true,
                None,
                vec![DiagnosisClass::GateBookkeeping],
            ))
            .unwrap_err();
        assert!(err.contains("max_completed_attempts"));
        assert_eq!(ledger.completed_count(), 3);
    }

    #[test]
    fn capacity_limit_locks_subsequent_completed_attempts() {
        let mut ledger = CellAttemptLedger::new("harness", "0.8B");
        ledger
            .record_attempt(completed_record(
                "run-1",
                false,
                Some(DiagnosisClass::CapacityLimit),
                vec![],
            ))
            .unwrap();
        assert!(ledger.is_abandoned());

        let err = ledger
            .record_attempt(completed_record(
                "run-2",
                false,
                None,
                vec![DiagnosisClass::CapacityLimit],
            ))
            .unwrap_err();
        assert!(err.contains("abandoned"));
    }

    #[test]
    fn single_cause_intervention_rule_enforced() {
        let mut ledger = CellAttemptLedger::new("vox-lang", "4B");
        ledger
            .record_attempt(completed_record(
                "run-1",
                false,
                Some(DiagnosisClass::HyperparametersOrScale),
                vec![],
            ))
            .unwrap();

        // Missing HyperparametersOrScale in manifest_diff_axes must fail.
        let err = ledger
            .record_attempt(completed_record(
                "run-2-bad",
                false,
                Some(DiagnosisClass::DataContaminationOrCoverage),
                vec![DiagnosisClass::GateBookkeeping],
            ))
            .unwrap_err();
        assert!(err.contains("single-cause"));

        // Including HyperparametersOrScale succeeds.
        ledger
            .record_attempt(completed_record(
                "run-2-ok",
                true,
                None,
                vec![DiagnosisClass::HyperparametersOrScale],
            ))
            .unwrap();
        assert_eq!(ledger.completed_count(), 2);
    }

    #[test]
    fn rslora_5_66x_lr_blowup_rejected_by_preflight() {
        let cfg = LoraHyperparamConfig {
            rank: 32,
            alpha: 64.0,
            use_rslora: true,
            learning_rate: 1e-4,
            effective_batch_seqs: 8,
            seq_len: 4096,
            total_rows: 1000,
            truncated_rows: 10,
            spoke_id: "vox-lang".to_string(),
        };
        let report = audit_lora_hyperparam_preflight(&cfg);
        assert!(!report.ok);
        assert!((report.lora_scale - (64.0 / 32.0f64.sqrt())).abs() < 1e-9);
        assert!(
            (report.effective_lora_lr / 1e-4 - 5.656_854_249).abs() < 1e-4,
            "expected ~5.66x LR multiplier, got {}",
            report.effective_lora_lr / 1e-4
        );
        assert!(report.violations.iter().any(|v| v.contains("rslora")));
    }

    #[test]
    fn preflight_catches_underscaled_alpha_large_batch_short_seq_and_truncation() {
        let cfg = LoraHyperparamConfig {
            rank: 32,
            alpha: 8.0,
            use_rslora: false,
            learning_rate: 1e-4,
            effective_batch_seqs: 32,
            seq_len: 1024,
            total_rows: 100,
            truncated_rows: 10,
            spoke_id: "harness".to_string(),
        };
        let report = audit_lora_hyperparam_preflight(&cfg);
        assert!(!report.ok);
        assert!(report.violations.iter().any(|v| v.contains("alpha/rank")));
        assert!(
            report
                .violations
                .iter()
                .any(|v| v.contains("effective_batch_seqs"))
        );
        assert!(report.violations.iter().any(|v| v.contains("seq_len")));
        assert!(
            report
                .violations
                .iter()
                .any(|v| v.contains("truncated_ratio"))
        );
    }

    #[test]
    fn ssot_03_rules_alpha_ratio_rslora_floor_and_batch_cap() {
        let base = LoraHyperparamConfig {
            rank: 16,
            alpha: 32.0,
            use_rslora: false,
            learning_rate: 1e-5,
            effective_batch_seqs: 16,
            seq_len: 4096,
            total_rows: 100,
            truncated_rows: 0,
            spoke_id: "vox-lang".to_string(),
        };
        assert!(audit_lora_hyperparam_preflight(&base).ok);

        let mut ratio = base.clone();
        ratio.alpha = 24.0; // 1.5x: above the old < 1.0 floor, still wrong
        let r = audit_lora_hyperparam_preflight(&ratio);
        assert!(r.violations.iter().any(|v| v.contains("== 2.0")));

        let mut rs = base.clone();
        rs.use_rslora = true; // tiny LR used to slip past the blowup check
        assert!(!audit_lora_hyperparam_preflight(&rs).ok);
        rs.rank = 64;
        rs.alpha = 128.0;
        assert!(audit_lora_hyperparam_preflight(&rs).ok);

        let mut batch = base;
        batch.effective_batch_seqs = 17;
        let r = audit_lora_hyperparam_preflight(&batch);
        assert!(
            r.violations
                .iter()
                .any(|v| v.contains("effective_batch_seqs"))
        );
    }

    #[test]
    fn ledger_persists_per_cell_and_keeps_budget_across_loads() {
        let dir = tempfile::tempdir().expect("tempdir");
        let mut ledger = CellAttemptLedger::load_or_new(dir.path(), "harness", "4B").unwrap();
        ledger
            .record_attempt(completed_record(
                "run-1",
                false,
                Some(DiagnosisClass::CapacityLimit),
                vec![],
            ))
            .unwrap();
        let path = ledger.save(dir.path()).unwrap();
        assert!(path.ends_with("harness__4B.json"));

        let reloaded = CellAttemptLedger::load_or_new(dir.path(), "harness", "4B").unwrap();
        assert_eq!(reloaded, ledger);
        assert!(reloaded.is_locked());
        assert!(CellAttemptLedger::cell_path(dir.path(), "../x", "4B").is_err());
        std::fs::write(&path, "{not json").unwrap();
        assert!(CellAttemptLedger::load_or_new(dir.path(), "harness", "4B").is_err());
    }

    #[test]
    fn clean_lora_config_passes_preflight() {
        let cfg = LoraHyperparamConfig {
            rank: 32,
            alpha: 64.0,
            use_rslora: false,
            learning_rate: 1e-4,
            effective_batch_seqs: 8,
            seq_len: 4096,
            total_rows: 1000,
            truncated_rows: 20,
            spoke_id: "vox-lang".to_string(),
        };
        let report = audit_lora_hyperparam_preflight(&cfg);
        assert!(
            report.ok,
            "expected clean config to pass, violations: {:?}",
            report.violations
        );
        assert!(report.violations.is_empty());
        assert!((report.lora_scale - 2.0).abs() < 1e-12);
        assert!((report.effective_lora_lr - 1e-4).abs() < 1e-12);
        assert!((report.truncated_ratio - 0.02).abs() < 1e-12);
    }

    #[test]
    fn preflight_rejects_non_finite_non_positive_and_impossible_row_counts() {
        let base = LoraHyperparamConfig {
            rank: 32,
            alpha: 64.0,
            use_rslora: false,
            learning_rate: 1e-4,
            effective_batch_seqs: 8,
            seq_len: 4096,
            total_rows: 1000,
            truncated_rows: 10,
            spoke_id: "vox-lang".to_string(),
        };

        for bad_alpha in [0.0, -4.0, f64::NAN, f64::INFINITY] {
            let mut cfg = base.clone();
            cfg.alpha = bad_alpha;
            let report = audit_lora_hyperparam_preflight(&cfg);
            assert!(!report.ok);
            assert!(report.violations.iter().any(|v| v.contains("alpha")));
        }

        for bad_lr in [0.0, -1e-4, f64::NAN, f64::INFINITY] {
            let mut cfg = base.clone();
            cfg.learning_rate = bad_lr;
            let report = audit_lora_hyperparam_preflight(&cfg);
            assert!(!report.ok);
            assert!(
                report
                    .violations
                    .iter()
                    .any(|v| v.contains("learning_rate"))
            );
        }

        let mut bad_trunc = base;
        bad_trunc.total_rows = 50;
        bad_trunc.truncated_rows = 51;
        let report = audit_lora_hyperparam_preflight(&bad_trunc);
        assert!(!report.ok);
        assert!(
            report
                .violations
                .iter()
                .any(|v| v.contains("truncated_rows"))
        );
    }
}
