//! Canary learning-curve gating, three-seed calibration, 4B floor recipes,
//! and ladder escalation decisions (`CANARY-03` through `CANARY-06`).

use serde::{Deserialize, Serialize};

use crate::relative_gate::{PairedSuiteCounts, TriStateVerdict};

/// Schema of the per-run canary receipt (`<run>/canary_receipt.json`,
/// `<run>/sealed_canary_receipt.json`).
pub const CANARY_RECEIPT_SCHEMA: &str = "vox_mens_canary_receipt_v1";

/// Relative-gate result for one canary run, written by `vox mens canary receipt` from
/// [`crate::relative_gate::evaluate_relative_gate`] over paired adapter/base suite reports.
/// The three-seed calibration and the ladder decision read these, never a bare verdict.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CanaryReceipt {
    pub schema: String,
    pub verdict: TriStateVerdict,
    /// Paired counts of the suite this receipt judges (primary, or the sealed split).
    pub primary: PairedSuiteCounts,
    /// Item ids scored; proves the sealed split is disjoint and keeps RLVR cleanup on fresh prompts.
    pub item_ids: Vec<String>,
    pub skipped_syntax_spans: usize,
    pub residual_format_leakage_rate: f64,
    pub residual_tool_hallucination_rate: f64,
    /// Gate reasons, for the operator.
    #[serde(default)]
    pub reasons: Vec<String>,
}

/// Sequential curve stages for micro-overfit and learning-curve canary checks.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum CanaryCurveStage {
    G4MicroOverfit32Steps,
    G5Curve500,
    G5Curve1500,
    G5Curve5000,
}

/// Returns `true` when the percentage-point lift from `prev_pass_rate` to
/// `next_pass_rate` is strictly below `min_lift_pp`, halting the curve early.
///
/// Fails closed (`true`) when any input is non-finite (`NaN`/`Inf`) or negative.
#[must_use]
pub fn should_halt_learning_curve(
    prev_pass_rate: f64,
    next_pass_rate: f64,
    min_lift_pp: f64,
) -> bool {
    if !prev_pass_rate.is_finite()
        || !next_pass_rate.is_finite()
        || !min_lift_pp.is_finite()
        || prev_pass_rate < 0.0
        || next_pass_rate < 0.0
        || min_lift_pp < 0.0
    {
        return true;
    }
    (next_pass_rate - prev_pass_rate) * 100.0 < min_lift_pp
}

/// SFT-then-RLVR ordering: RLVR (any run with a `reward_hook`) is refused unless `sft_receipt`
/// points at a completed SFT run's canary receipt (`<run>/canary_receipt.json`) that scored items
/// and passed its relative gate. SFT-only runs (`reward_hook = None`) need no receipt.
///
/// # Errors
/// A message naming what is missing or failed, with the fix.
pub fn require_sft_receipt_for_rlvr(
    reward_hook: Option<&str>,
    sft_receipt: Option<&std::path::Path>,
) -> Result<(), String> {
    let Some(hook) = reward_hook else {
        return Ok(());
    };
    let Some(path) = sft_receipt else {
        return Err(format!(
            "RLVR (reward_hook `{hook}`) must follow SFT: pass --sft-receipt <sft run>/canary_receipt.json \
             from `vox mens canary receipt` on the finished SFT run"
        ));
    };
    let raw = std::fs::read_to_string(path)
        .map_err(|e| format!("read SFT receipt {}: {e}", path.display()))?;
    let receipt: CanaryReceipt = serde_json::from_str(&raw).map_err(|e| {
        format!(
            "SFT receipt {} is not a canary receipt: {e}",
            path.display()
        )
    })?;
    if receipt.schema != CANARY_RECEIPT_SCHEMA {
        return Err(format!(
            "SFT receipt {} has schema `{}`, expected `{CANARY_RECEIPT_SCHEMA}`",
            path.display(),
            receipt.schema
        ));
    }
    if receipt.primary.total() == 0 {
        return Err(format!(
            "SFT receipt {} scored no items: SFT is not complete",
            path.display()
        ));
    }
    if receipt.verdict != TriStateVerdict::Pass {
        return Err(format!(
            "SFT receipt {} verdict is {:?}, not Pass: finish SFT before RLVR",
            path.display(),
            receipt.verdict
        ));
    }
    Ok(())
}

/// `CANARY-03` QDoRA trigger: a 3-seed QLoRA pass-rate spread above this many percentage points
/// means 4-bit variance is hurting reasoning; rerun with QDoRA.
pub const QDORA_SEED_SPREAD_TRIGGER_PP: f64 = 7.7;

/// `true` when 3 or more seed pass rates (percentage points) spread (`max - min`) above
/// [`QDORA_SEED_SPREAD_TRIGGER_PP`]. Fewer than 3 seeds, or any non-finite rate, never triggers.
#[must_use]
pub fn qdora_triggered(seed_pass_rates_pp: &[f64]) -> bool {
    if seed_pass_rates_pp.len() < 3 || seed_pass_rates_pp.iter().any(|r| !r.is_finite()) {
        return false;
    }
    let max = seed_pass_rates_pp.iter().copied().fold(f64::MIN, f64::max);
    let min = seed_pass_rates_pp.iter().copied().fold(f64::MAX, f64::min);
    max - min > QDORA_SEED_SPREAD_TRIGGER_PP
}

/// Three-seed canary stability and regression calibration summary (`CANARY-03`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ThreeSeedCalibration {
    pub seed_pass_rates: [f64; 3],
    pub mean_pass_rate: f64,
    pub spread_pp: f64,
    pub max_allowed_spread_pp: f64,
    pub skipped_syntax_spans: usize,
    pub passed: bool,
}

/// Evaluate three-seed canary calibration (`CANARY-03`) over one receipt per seed.
///
/// Passes only when every seed's verdict is `Pass`, no seed skipped a `SyntaxSpan`,
/// the worst seed's `b_only <= 3`, every receipt scored items, and the challenger
/// pass-rate spread is `<= max_allowed_spread_pp`.
#[must_use]
pub fn evaluate_three_seed_canary(
    receipts: &[CanaryReceipt; 3],
    max_allowed_spread_pp: f64,
) -> ThreeSeedCalibration {
    let seed_pass_rates = [0, 1, 2].map(|i| receipts[i].primary.challenger_pass_rate());
    let skipped_syntax_spans = receipts.iter().map(|r| r.skipped_syntax_spans).sum();
    let all_pass = receipts.iter().all(|r| r.verdict == TriStateVerdict::Pass);
    let b_only = receipts
        .iter()
        .map(|r| r.primary.base_only_pass)
        .max()
        .unwrap_or(0);
    let all_scored = receipts.iter().all(|r| r.primary.total() > 0);
    let mean_pass_rate = (seed_pass_rates[0] + seed_pass_rates[1] + seed_pass_rates[2]) / 3.0;
    let min_rate = seed_pass_rates
        .iter()
        .copied()
        .fold(f64::INFINITY, f64::min);
    let max_rate = seed_pass_rates
        .iter()
        .copied()
        .fold(f64::NEG_INFINITY, f64::max);
    let spread_pp = (max_rate - min_rate) * 100.0;

    let all_finite = seed_pass_rates.iter().all(|r| r.is_finite() && *r >= 0.0)
        && max_allowed_spread_pp.is_finite()
        && max_allowed_spread_pp >= 0.0
        && spread_pp.is_finite();

    let passed = all_finite
        && all_scored
        && skipped_syntax_spans == 0
        && all_pass
        && b_only <= 3
        && spread_pp <= max_allowed_spread_pp;

    ThreeSeedCalibration {
        seed_pass_rates,
        mean_pass_rate,
        spread_pp,
        max_allowed_spread_pp,
        skipped_syntax_spans,
        passed,
    }
}

/// 4B floor canary training recipe (`CANARY-04`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FloorCanaryRecipe {
    pub spoke: String,
    pub floor_rung: String,
    pub kl_beta: f64,
    pub diff_focus_weight: f64,
    pub max_anchor_ratio: f64,
    pub lora_rank: usize,
    pub lora_alpha: f64,
    pub use_rslora: bool,
}

/// Validate a 4B floor canary recipe against `CANARY-04` hyperparameters.
///
/// Enforces `kl_beta >= 0.05`, `diff_focus_weight >= 2.0`, `max_anchor_ratio <= 0.35`,
/// `!use_rslora` when `lora_rank <= 32`, and standard `lora_alpha / lora_rank == 2.0`.
pub fn validate_4b_floor_canary_recipe(recipe: &FloorCanaryRecipe) -> Result<(), String> {
    if !recipe.kl_beta.is_finite() || recipe.kl_beta < 0.05 {
        return Err(format!(
            "kl_beta must be finite and >= 0.05, got {}",
            recipe.kl_beta
        ));
    }
    if !recipe.diff_focus_weight.is_finite() || recipe.diff_focus_weight < 2.0 {
        return Err(format!(
            "diff_focus_weight must be finite and >= 2.0, got {}",
            recipe.diff_focus_weight
        ));
    }
    if !recipe.max_anchor_ratio.is_finite() || recipe.max_anchor_ratio > 0.35 {
        return Err(format!(
            "max_anchor_ratio must be finite and <= 0.35, got {}",
            recipe.max_anchor_ratio
        ));
    }
    if recipe.lora_rank == 0 {
        return Err("lora_rank must be > 0".to_string());
    }
    if recipe.use_rslora && recipe.lora_rank <= 32 {
        return Err(format!(
            "use_rslora must be false when lora_rank <= 32 (got rank={})",
            recipe.lora_rank
        ));
    }
    let ratio = recipe.lora_alpha / recipe.lora_rank as f64;
    if !recipe.lora_alpha.is_finite() || (ratio - 2.0).abs() > 1e-9 {
        return Err(format!(
            "standard LoRA requires lora_alpha / lora_rank == 2.0, got {}/{} = {ratio}",
            recipe.lora_alpha, recipe.lora_rank
        ));
    }
    Ok(())
}

/// Ordered capacity ladder rungs from smallest to largest.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum LadderRung {
    R0_8B,
    R2B,
    R4B,
    R9B,
    R27B,
}

impl LadderRung {
    /// Returns the next larger rung on the ladder, or `None` at the top (`R27B`).
    #[must_use]
    pub fn next_rung(self) -> Option<Self> {
        match self {
            Self::R0_8B => Some(Self::R2B),
            Self::R2B => Some(Self::R4B),
            Self::R4B => Some(Self::R9B),
            Self::R9B => Some(Self::R27B),
            Self::R27B => None,
        }
    }
}

/// Escalation or routing decision emitted for a ladder step (`CANARY-05`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum LadderEscalationDecision {
    EscalateToNextRung(LadderRung),
    PromoteAfterSealedConfirm,
    TriggerPostSftRlvrCleanup { residual_leakage_rate: f64 },
    HoldAtBaseRouting { reason: String },
    BlockedByLedger { reason: String },
}

/// Returns `true` only when SFT passed (`sft_passed`) and residual format leakage
/// or tool hallucination remains strictly positive (`CANARY-06`).
///
/// Fails closed (`true` when `sft_passed` is true) on non-finite or negative rates.
#[must_use]
pub fn evaluate_post_sft_rlvr_trigger(
    sft_passed: bool,
    residual_format_leakage_rate: f64,
    residual_tool_hallucination_rate: f64,
) -> bool {
    if !residual_format_leakage_rate.is_finite()
        || !residual_tool_hallucination_rate.is_finite()
        || residual_format_leakage_rate < 0.0
        || residual_tool_hallucination_rate < 0.0
    {
        return sft_passed;
    }
    sft_passed && (residual_format_leakage_rate > 0.0 || residual_tool_hallucination_rate > 0.0)
}

/// Minimum paired primary-suite size before a ladder decision may escalate.
pub const MIN_PRIMARY_N: usize = 105;

/// Decide the next ladder action for a spoke at `current_rung` (`CANARY-05`).
///
/// Order: ledger lock, primary `n >= MIN_PRIMARY_N`, primary verdict, sealed
/// confirmation, then the post-SFT RLVR trigger (`CANARY-06`). The sealed
/// confirm runs before the RLVR trigger so a leaking spoke is still confirmed.
#[must_use]
pub fn decide_ladder_step(
    current_rung: LadderRung,
    primary: &CanaryReceipt,
    sealed_confirm: Option<&CanaryReceipt>,
    ledger_locked: bool,
) -> LadderEscalationDecision {
    let primary_n = primary.primary.total();
    let primary_verdict = primary.verdict;
    let sealed_confirm_verdict = sealed_confirm.map(|s| s.verdict);
    let residual_format_leakage_rate = primary.residual_format_leakage_rate;
    let residual_tool_hallucination_rate = primary.residual_tool_hallucination_rate;
    if ledger_locked {
        return LadderEscalationDecision::BlockedByLedger {
            reason: "cell attempt ledger is locked".to_string(),
        };
    }

    if primary_n < MIN_PRIMARY_N {
        return LadderEscalationDecision::HoldAtBaseRouting {
            reason: format!("primary suite n={primary_n} < {MIN_PRIMARY_N}"),
        };
    }

    if primary_verdict != TriStateVerdict::Pass {
        return LadderEscalationDecision::HoldAtBaseRouting {
            reason: format!(
                "primary relative gate verdict {primary_verdict:?}; spoke remains routed to base"
            ),
        };
    }

    match sealed_confirm_verdict {
        Some(TriStateVerdict::Pass) => {}
        Some(other) => {
            return LadderEscalationDecision::HoldAtBaseRouting {
                reason: format!("sealed confirmation split returned {other:?}"),
            };
        }
        None => {
            return LadderEscalationDecision::HoldAtBaseRouting {
                reason: "disjoint sealed confirmation split not yet evaluated".into(),
            };
        }
    }

    if !residual_format_leakage_rate.is_finite()
        || !residual_tool_hallucination_rate.is_finite()
        || residual_format_leakage_rate < 0.0
        || residual_tool_hallucination_rate < 0.0
    {
        return LadderEscalationDecision::HoldAtBaseRouting {
            reason: format!(
                "invalid non-finite or negative residual rate (format={residual_format_leakage_rate}, tool={residual_tool_hallucination_rate})"
            ),
        };
    }

    if evaluate_post_sft_rlvr_trigger(
        true,
        residual_format_leakage_rate,
        residual_tool_hallucination_rate,
    ) {
        return LadderEscalationDecision::TriggerPostSftRlvrCleanup {
            residual_leakage_rate: residual_format_leakage_rate
                .max(residual_tool_hallucination_rate),
        };
    }

    match current_rung.next_rung() {
        Some(next) => LadderEscalationDecision::EscalateToNextRung(next),
        None => LadderEscalationDecision::PromoteAfterSealedConfirm,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn valid_floor_recipe() -> FloorCanaryRecipe {
        FloorCanaryRecipe {
            spoke: "vox-lang".to_string(),
            floor_rung: "4B".to_string(),
            kl_beta: 0.05,
            diff_focus_weight: 2.0,
            max_anchor_ratio: 0.35,
            lora_rank: 16,
            lora_alpha: 32.0,
            use_rslora: false,
        }
    }

    #[test]
    fn learning_curve_halt_threshold_respects_min_lift_pp() {
        assert!(should_halt_learning_curve(0.50, 0.519, 2.0));
        assert!(!should_halt_learning_curve(0.50, 0.525, 2.0));
        assert!(should_halt_learning_curve(0.60, 0.58, 0.0));
    }

    /// Receipt over `n` paired items: `pass` both pass, `b` base-only passes.
    fn rc(
        n: usize,
        pass: usize,
        b: usize,
        verdict: TriStateVerdict,
        fmt: f64,
        tool: f64,
    ) -> CanaryReceipt {
        CanaryReceipt {
            schema: CANARY_RECEIPT_SCHEMA.to_string(),
            verdict,
            primary: PairedSuiteCounts {
                suite_id: "p".to_string(),
                role: crate::relative_gate::SuiteRole::PrimaryMcNemar,
                both_pass: pass,
                base_only_pass: b,
                challenger_only_pass: 0,
                both_fail: n - pass - b,
                min_powered_n: MIN_PRIMARY_N,
            },
            item_ids: Vec::new(),
            skipped_syntax_spans: 0,
            residual_format_leakage_rate: fmt,
            residual_tool_hallucination_rate: tool,
            reasons: Vec::new(),
        }
    }

    fn seed(pass_pct: usize, b: usize, verdict: TriStateVerdict) -> CanaryReceipt {
        rc(100, pass_pct, b, verdict, 0.0, 0.0)
    }

    fn ok(n: usize, fmt: f64, tool: f64) -> CanaryReceipt {
        rc(n, n / 2, 2, TriStateVerdict::Pass, fmt, tool)
    }

    #[test]
    fn rlvr_is_refused_without_a_passing_scored_sft_receipt() {
        use TriStateVerdict::{Fail, Pass};
        let dir = tempfile::tempdir().unwrap();
        let write = |name: &str, r: &CanaryReceipt| {
            let p = dir.path().join(name);
            std::fs::write(&p, serde_json::to_string(r).unwrap()).unwrap();
            p
        };
        // SFT-only runs need no receipt.
        assert!(require_sft_receipt_for_rlvr(None, None).is_ok());
        // RLVR without one is refused, with the fix named.
        let err = require_sft_receipt_for_rlvr(Some("cargo_build"), None).unwrap_err();
        assert!(err.contains("--sft-receipt"), "{err}");
        // Missing file, failed SFT, unscored SFT: refused. A passing scored receipt: accepted.
        assert!(
            require_sft_receipt_for_rlvr(Some("cargo_test"), Some(&dir.path().join("nope.json")))
                .is_err()
        );
        let failed = write("fail.json", &seed(70, 0, Fail));
        assert!(require_sft_receipt_for_rlvr(Some("cargo_test"), Some(&failed)).is_err());
        let unscored = write("empty.json", &rc(0, 0, 0, Pass, 0.0, 0.0));
        assert!(require_sft_receipt_for_rlvr(Some("cargo_test"), Some(&unscored)).is_err());
        let good = write("ok.json", &seed(70, 0, Pass));
        assert!(require_sft_receipt_for_rlvr(Some("cargo_test"), Some(&good)).is_ok());
    }

    #[test]
    fn three_seed_canary_enforces_all_canary_03_invariants() {
        use TriStateVerdict::{Fail, Pass};
        let three = |a, b, c| evaluate_three_seed_canary(&[a, b, c], 3.0);
        let ok3 = three(seed(70, 3, Pass), seed(72, 0, Pass), seed(71, 0, Pass));
        assert!(ok3.passed);
        assert!((ok3.mean_pass_rate - 0.71).abs() < 1e-12);
        assert!((ok3.spread_pp - 2.0).abs() < 1e-9);

        let mut skipped = seed(70, 0, Pass);
        skipped.skipped_syntax_spans = 1;
        assert!(!three(skipped, seed(72, 0, Pass), seed(71, 0, Pass)).passed);

        assert!(!three(seed(70, 0, Pass), seed(72, 0, Fail), seed(71, 0, Pass)).passed);
        let inconclusive = TriStateVerdict::Inconclusive {
            power: 0.65,
            required_n: 200,
        };
        assert!(
            !three(
                seed(70, 0, Pass),
                seed(72, 0, Pass),
                seed(71, 0, inconclusive)
            )
            .passed
        );
        // b_only is the worst seed's.
        assert!(!three(seed(70, 0, Pass), seed(72, 4, Pass), seed(71, 0, Pass)).passed);
        assert!(!three(seed(65, 0, Pass), seed(72, 0, Pass), seed(71, 0, Pass)).passed);
        // A receipt that scored nothing never calibrates.
        assert!(
            !three(
                rc(0, 0, 0, Pass, 0.0, 0.0),
                seed(0, 0, Pass),
                seed(0, 0, Pass)
            )
            .passed
        );
    }

    #[test]
    fn floor_canary_recipe_validates_canary_04_constraints() {
        assert!(validate_4b_floor_canary_recipe(&valid_floor_recipe()).is_ok());

        let mut bad_kl = valid_floor_recipe();
        bad_kl.kl_beta = 0.04;
        assert!(validate_4b_floor_canary_recipe(&bad_kl).is_err());

        let mut bad_diff = valid_floor_recipe();
        bad_diff.diff_focus_weight = 1.5;
        assert!(validate_4b_floor_canary_recipe(&bad_diff).is_err());

        let mut bad_anchor = valid_floor_recipe();
        bad_anchor.max_anchor_ratio = 0.36;
        assert!(validate_4b_floor_canary_recipe(&bad_anchor).is_err());

        let mut bad_rslora = valid_floor_recipe();
        bad_rslora.lora_rank = 32;
        bad_rslora.lora_alpha = 64.0;
        bad_rslora.use_rslora = true;
        assert!(validate_4b_floor_canary_recipe(&bad_rslora).is_err());

        let mut ok_rslora_high_rank = valid_floor_recipe();
        ok_rslora_high_rank.lora_rank = 64;
        ok_rslora_high_rank.lora_alpha = 128.0;
        ok_rslora_high_rank.use_rslora = true;
        assert!(validate_4b_floor_canary_recipe(&ok_rslora_high_rank).is_ok());

        let mut bad_ratio = valid_floor_recipe();
        bad_ratio.lora_alpha = 16.0;
        assert!(validate_4b_floor_canary_recipe(&bad_ratio).is_err());
    }

    #[test]
    fn ladder_rung_progression_matches_order() {
        assert_eq!(LadderRung::R0_8B.next_rung(), Some(LadderRung::R2B));
        assert_eq!(LadderRung::R2B.next_rung(), Some(LadderRung::R4B));
        assert_eq!(LadderRung::R4B.next_rung(), Some(LadderRung::R9B));
        assert_eq!(LadderRung::R9B.next_rung(), Some(LadderRung::R27B));
        assert_eq!(LadderRung::R27B.next_rung(), None);
        assert!(LadderRung::R0_8B < LadderRung::R27B);
    }

    #[test]
    fn post_sft_rlvr_trigger_fires_only_when_sft_passed_with_residual_leakage() {
        assert!(!evaluate_post_sft_rlvr_trigger(false, 0.1, 0.1));
        assert!(!evaluate_post_sft_rlvr_trigger(true, 0.0, 0.0));
        assert!(evaluate_post_sft_rlvr_trigger(true, 0.02, 0.0));
        assert!(evaluate_post_sft_rlvr_trigger(true, 0.0, 0.03));
    }

    #[test]
    fn decide_ladder_step_covers_all_branches() {
        use TriStateVerdict::Fail;
        let sealed_pass = ok(36, 0.0, 0.0);
        let sealed_fail = rc(36, 10, 2, Fail, 0.0, 0.0);
        let r4 = LadderRung::R4B;
        assert!(matches!(
            decide_ladder_step(r4, &ok(105, 0.0, 0.0), Some(&sealed_pass), true),
            LadderEscalationDecision::BlockedByLedger { .. }
        ));
        assert!(matches!(
            decide_ladder_step(
                r4,
                &rc(105, 60, 2, Fail, 0.0, 0.0),
                Some(&sealed_pass),
                false
            ),
            LadderEscalationDecision::HoldAtBaseRouting { .. }
        ));
        assert_eq!(
            decide_ladder_step(r4, &ok(105, 0.02, 0.05), Some(&sealed_pass), false),
            LadderEscalationDecision::TriggerPostSftRlvrCleanup {
                residual_leakage_rate: 0.05,
            }
        );
        assert_eq!(
            decide_ladder_step(r4, &ok(105, 0.0, 0.0), Some(&sealed_pass), false),
            LadderEscalationDecision::EscalateToNextRung(LadderRung::R9B)
        );
        assert_eq!(
            decide_ladder_step(
                LadderRung::R27B,
                &ok(105, 0.0, 0.0),
                Some(&sealed_pass),
                false
            ),
            LadderEscalationDecision::PromoteAfterSealedConfirm
        );
        assert!(matches!(
            decide_ladder_step(r4, &ok(105, 0.0, 0.0), Some(&sealed_fail), false),
            LadderEscalationDecision::HoldAtBaseRouting { .. }
        ));
        assert!(matches!(
            decide_ladder_step(r4, &ok(105, 0.0, 0.0), None, false),
            LadderEscalationDecision::HoldAtBaseRouting { .. }
        ));
        // Underpowered primary suite never escalates.
        assert!(matches!(
            decide_ladder_step(r4, &ok(104, 0.0, 0.0), Some(&sealed_pass), false),
            LadderEscalationDecision::HoldAtBaseRouting { .. }
        ));
        // Leakage without a sealed confirm holds; it does not skip to RLVR.
        assert!(matches!(
            decide_ladder_step(r4, &ok(105, 0.05, 0.0), None, false),
            LadderEscalationDecision::HoldAtBaseRouting { .. }
        ));
    }

    #[test]
    fn canary_curve_stage_roundtrips_serde() {
        let stage = CanaryCurveStage::G5Curve1500;
        let json = serde_json::to_string(&stage).expect("serialize");
        let back: CanaryCurveStage = serde_json::from_str(&json).expect("deserialize");
        assert_eq!(stage, back);
    }

    #[test]
    fn canary_gates_fail_closed_on_non_finite_and_negative_inputs() {
        assert!(should_halt_learning_curve(f64::NAN, 0.80, 2.0));
        assert!(should_halt_learning_curve(0.50, f64::INFINITY, 2.0));
        assert!(should_halt_learning_curve(0.50, 0.60, f64::NAN));
        assert!(should_halt_learning_curve(-0.1, 0.60, 2.0));
        assert!(should_halt_learning_curve(0.50, -0.1, 2.0));
        assert!(should_halt_learning_curve(0.50, 0.60, -1.0));

        assert!(evaluate_post_sft_rlvr_trigger(true, f64::NAN, 0.0));
        assert!(evaluate_post_sft_rlvr_trigger(true, 0.0, f64::INFINITY));
        assert!(evaluate_post_sft_rlvr_trigger(true, -0.05, 0.0));
        assert!(!evaluate_post_sft_rlvr_trigger(false, f64::NAN, -0.1));

        let sealed = ok(36, 0.0, 0.0);
        for (fmt, tool) in [(f64::NAN, 0.0), (0.0, f64::INFINITY), (-0.01, 0.0)] {
            assert!(matches!(
                decide_ladder_step(LadderRung::R4B, &ok(105, fmt, tool), Some(&sealed), false),
                LadderEscalationDecision::HoldAtBaseRouting { .. }
            ));
        }

        let s = seed(70, 0, TriStateVerdict::Pass);
        let nan_spread = evaluate_three_seed_canary(&[s.clone(), s.clone(), s], f64::NAN);
        assert!(!nan_spread.passed);
    }
}
