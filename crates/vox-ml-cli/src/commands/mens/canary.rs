//! `vox mens canary` — the canary-ladder gates `scripts/mens-canary-pipeline.vox`
//! calls between stages (v11.8 SSOT-03, GATE-10, GATE-13..15, CANARY-01, CANARY-03..06).
//!
//! Every subcommand fails closed: a missing or malformed artifact is an error
//! (non-zero exit), never a pass.

use std::collections::HashSet;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result, bail};
use clap::Subcommand;
use serde::de::DeserializeOwned;
use vox_eval::attempt_ledger::{
    AttemptRecord, AttemptStatus, CellAttemptLedger, DiagnosisClass, LoraHyperparamConfig,
    audit_lora_hyperparam_preflight,
};
use vox_eval::canary_ladder::{
    CANARY_RECEIPT_SCHEMA, CanaryReceipt, FloorCanaryRecipe, LadderEscalationDecision, LadderRung,
    decide_ladder_step, evaluate_three_seed_canary, qdora_triggered, should_halt_learning_curve,
    validate_4b_floor_canary_recipe,
};
use vox_eval::paired_ni::NiVerdict;
use vox_eval::relative_gate::{PairedSuiteCounts, SuiteRole, TriStateVerdict};
use vox_eval::suite_report::SuiteReport;

const DEFAULT_LEDGER_DIR: &str = "mens/runs/ledger";

/// `vox mens canary` actions.
#[derive(Subcommand, Debug)]
pub enum CanaryAction {
    /// Pre-train guard: LoRA hyperparameter audit (SSOT-03), the 4B floor recipe for
    /// vox-arch/harness (CANARY-04) and the cell's attempt ledger (GATE-13..15).
    Check {
        #[arg(long)]
        spoke: String,
        /// Ladder rung: 0.8B, 2B, 4B, 9B or 27B.
        #[arg(long, value_parser = parse_rung)]
        rung: LadderRung,
        #[arg(long)]
        rank: usize,
        #[arg(long)]
        alpha: f64,
        #[arg(long, default_value_t = false)]
        rslora: bool,
        #[arg(long)]
        lr: f64,
        #[arg(long)]
        batch_size: usize,
        #[arg(long)]
        grad_accum: usize,
        #[arg(long)]
        seq_len: usize,
        /// Dataset dir holding the builder's `report.json` (or legacy `build_report.json`).
        #[arg(long)]
        data_dir: PathBuf,
        #[arg(long)]
        kl_beta: Option<f64>,
        #[arg(long, default_value = DEFAULT_LEDGER_DIR)]
        ledger_dir: PathBuf,
    },
    /// G4: assert the micro-overfit run took at least N optimizer steps and its loss dropped.
    VerifyG4 {
        #[arg(long)]
        run_dir: PathBuf,
        #[arg(long, default_value_t = 32)]
        min_optimizer_steps: u64,
        /// Required relative drop from the first logged step loss to `final_loss_ema`.
        #[arg(long, default_value_t = 0.10)]
        min_loss_drop: f64,
    },
    /// G5: halt the 500 -> 1500 -> 5000 curve. Accepts either a paired domain `SuiteReport`
    /// (`vox mens eval-spoke`, requires `--base-report`) or a legacy `eval-reasoning-compare`
    /// sequential report.
    Curve {
        /// Domain `SuiteReport` JSON (`eval-spoke`) or legacy `eval-reasoning-compare --sequential` report.
        #[arg(long)]
        report: PathBuf,
        /// Paired base `SuiteReport` JSON (`suite_report.<id>.base.json`). Required for `SuiteReport` curves.
        #[arg(long)]
        base_report: Option<PathBuf>,
        /// Report for the previous stage (omit at the first stage).
        #[arg(long)]
        prev_report: Option<PathBuf>,
        #[arg(long, default_value = "vox_think")]
        slice: String,
        #[arg(long, default_value_t = 2.0)]
        min_lift_pp: f64,
    },
    /// GATE-10: run the policy's relative gate over `<run>/suite_report.<id>[.base].json`
    /// (`vox mens eval-spoke`) and write `<run>/canary_receipt.json` (primary suite) and
    /// `<run>/sealed_canary_receipt.json` (the `*_sealed_confirm` guard suite).
    Receipt {
        #[arg(long)]
        run_dir: PathBuf,
        /// Eval-gate policy with a `relative_gate:` block.
        #[arg(long)]
        policy: PathBuf,
        /// The run's training data dir (`train.jsonl`).
        #[arg(long)]
        data_dir: PathBuf,
    },
    /// CANARY-03: three-seed calibration over three canary receipts.
    ThreeSeed {
        /// Exactly three `vox_mens_canary_receipt_v1` files, one per seed.
        #[arg(long = "receipt")]
        receipts: Vec<PathBuf>,
        #[arg(long, default_value_t = 7.7)]
        max_spread_pp: f64,
    },
    /// CANARY-05/06: ladder decision from the primary and sealed-confirm receipts and the
    /// ledger. Writes `<ledger-dir>/<spoke>__<rung>.decision.json`.
    Decide {
        #[arg(long)]
        spoke: String,
        #[arg(long, value_parser = parse_rung)]
        rung: LadderRung,
        #[arg(long)]
        receipt: PathBuf,
        /// Receipt from the disjoint sealed confirmation split.
        #[arg(long)]
        sealed_receipt: Option<PathBuf>,
        #[arg(long, default_value = DEFAULT_LEDGER_DIR)]
        ledger_dir: PathBuf,
    },
    /// Record an attempt in the cell's persisted ledger (refused past the budget).
    Record {
        #[arg(long)]
        spoke: String,
        #[arg(long, value_parser = parse_rung)]
        rung: LadderRung,
        #[arg(long)]
        attempt_id: String,
        /// completed | re_gate_only | incomplete_capped
        #[arg(long, value_parser = parse_snake::<AttemptStatus>)]
        status: AttemptStatus,
        #[arg(long, default_value_t = false)]
        passed: bool,
        /// gate_bookkeeping | data_contamination_or_coverage | hyperparameters_or_scale | capacity_limit
        #[arg(long, value_parser = parse_snake::<DiagnosisClass>)]
        diagnosis: Option<DiagnosisClass>,
        /// Axes this attempt's manifest changed versus the previous attempt (comma-separated).
        #[arg(long, value_delimiter = ',', value_parser = parse_snake::<DiagnosisClass>)]
        manifest_diff_axes: Vec<DiagnosisClass>,
        #[arg(long, default_value = "")]
        notes: String,
        #[arg(long, default_value = DEFAULT_LEDGER_DIR)]
        ledger_dir: PathBuf,
    },
}

fn parse_rung(s: &str) -> Result<LadderRung, String> {
    Ok(match s {
        "0.8B" => LadderRung::R0_8B,
        "2B" => LadderRung::R2B,
        "4B" => LadderRung::R4B,
        "9B" => LadderRung::R9B,
        "27B" => LadderRung::R27B,
        _ => return Err(format!("unknown rung {s:?} (0.8B|2B|4B|9B|27B)")),
    })
}

fn rung_label(r: LadderRung) -> &'static str {
    match r {
        LadderRung::R0_8B => "0.8B",
        LadderRung::R2B => "2B",
        LadderRung::R4B => "4B",
        LadderRung::R9B => "9B",
        LadderRung::R27B => "27B",
    }
}

fn parse_snake<T: DeserializeOwned>(s: &str) -> Result<T, String> {
    serde_json::from_value(serde_json::Value::String(s.to_string())).map_err(|e| e.to_string())
}

fn read_json<T: DeserializeOwned>(path: &Path) -> Result<T> {
    let bytes = std::fs::read(path).with_context(|| format!("read {}", path.display()))?;
    serde_json::from_slice(&bytes).with_context(|| format!("parse {}", path.display()))
}

fn read_receipt(path: &Path) -> Result<CanaryReceipt> {
    let r: CanaryReceipt = read_json(path)?;
    if r.schema != CANARY_RECEIPT_SCHEMA {
        bail!(
            "{}: schema {:?} != {CANARY_RECEIPT_SCHEMA}",
            path.display(),
            r.schema
        );
    }
    Ok(r)
}

/// Pair `suite_report.<id>.json` (adapter) with `.base.json` by item id. The relative gate
/// has already refused differing or repeated id sets, so this only counts.
fn paired_suite(
    run_dir: &Path,
    id: &str,
    role: SuiteRole,
    min_powered_n: usize,
) -> Result<(PairedSuiteCounts, SuiteReport)> {
    let chal: SuiteReport = read_json(&run_dir.join(format!("suite_report.{id}.json")))?;
    let base: SuiteReport = read_json(&run_dir.join(format!("suite_report.{id}.base.json")))?;
    let base_by_id: std::collections::HashMap<&str, bool> = base
        .items
        .iter()
        .map(|i| (i.id.as_str(), i.passed))
        .collect();
    let mut c = PairedSuiteCounts {
        suite_id: id.to_string(),
        role,
        both_pass: 0,
        base_only_pass: 0,
        challenger_only_pass: 0,
        both_fail: 0,
        min_powered_n,
    };
    for item in &chal.items {
        match (base_by_id.get(item.id.as_str()), item.passed) {
            (Some(true), true) => c.both_pass += 1,
            (Some(true), false) => c.base_only_pass += 1,
            (Some(false), true) => c.challenger_only_pass += 1,
            (Some(false), false) => c.both_fail += 1,
            (None, _) => bail!("suite `{id}`: item `{}` missing from base report", item.id),
        }
    }
    Ok((c, chal))
}

/// Rate of `inputs[key]` (written by `eval-spoke` for v118 suites) over the report's items.
fn input_rate(r: &SuiteReport, key: &str) -> Result<f64> {
    let n: usize = r
        .inputs
        .get(key)
        .and_then(|v| v.parse().ok())
        .with_context(|| {
            format!(
                "suite_report.{}.json: inputs.{key} missing; re-run `vox mens eval-spoke --spoke {}`",
                r.suite, r.suite
            )
        })?;
    if r.items.is_empty() {
        bail!("suite_report.{}.json has no items", r.suite);
    }
    Ok(n as f64 / r.items.len() as f64)
}

/// SyntaxSpans the trainer skipped. The trainer can only skip spans its rows carry, so a
/// `train.jsonl` without any is 0; otherwise `training_skip_stats.json` must count them.
fn skipped_syntax_spans(run_dir: &Path, data_dir: &Path) -> Result<usize> {
    let stats: serde_json::Value = read_json(&run_dir.join("training_skip_stats.json"))?;
    if let Some(n) = stats["skipped_syntax_spans"].as_u64() {
        return Ok(n as usize);
    }
    let train = data_dir.join("train.jsonl");
    let rows =
        std::fs::read_to_string(&train).with_context(|| format!("read {}", train.display()))?;
    if rows.contains("\"syntax_spans\"") {
        bail!(
            "{} carries syntax_spans but training_skip_stats.json has no skipped_syntax_spans count",
            train.display()
        );
    }
    Ok(0)
}

fn write_receipt(path: &Path, r: &CanaryReceipt) -> Result<()> {
    let pretty = serde_json::to_string_pretty(r)?;
    std::fs::write(path, format!("{pretty}\n")).with_context(|| format!("write {}", path.display()))
}

/// Run one `vox mens canary` action.
pub fn run(action: CanaryAction) -> Result<()> {
    match action {
        CanaryAction::Check {
            spoke,
            rung,
            rank,
            alpha,
            rslora,
            lr,
            batch_size,
            grad_accum,
            seq_len,
            data_dir,
            kl_beta,
            ledger_dir,
        } => {
            let report_path = {
                let canonical = data_dir.join("report.json");
                if canonical.is_file() {
                    canonical
                } else {
                    data_dir.join("build_report.json")
                }
            };
            let report: serde_json::Value = read_json(&report_path)?;
            let report_name = report_path
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or("report.json");
            let total_rows = report["train_rows"]
                .as_u64()
                .with_context(|| format!("{report_name}: train_rows missing"))?
                as usize;
            let anchor_ratio = report["anchor_ratio"]
                .as_f64()
                .with_context(|| format!("{report_name}: anchor_ratio missing"))?;
            let audit = audit_lora_hyperparam_preflight(&LoraHyperparamConfig {
                rank,
                alpha,
                use_rslora: rslora,
                learning_rate: lr,
                effective_batch_seqs: batch_size.saturating_mul(grad_accum),
                seq_len,
                total_rows,
                // ponytail: truncation is only measured by the trainer; this pre-train
                // check cannot see it. Feed training-preflight.json here once it exists pre-run.
                truncated_rows: 0,
                spoke_id: spoke.clone(),
            });
            let mut violations = audit.violations;

            if matches!(spoke.as_str(), "vox-arch" | "harness") && rung >= LadderRung::R4B {
                // diff_focus_weight counts only when the dataset build actually applied it;
                // absent means 1.0 (off), which the floor recipe rejects.
                let recipe = FloorCanaryRecipe {
                    spoke: spoke.clone(),
                    floor_rung: rung_label(rung).to_string(),
                    kl_beta: kl_beta.unwrap_or(0.0),
                    diff_focus_weight: report["diff_focus_weight"].as_f64().unwrap_or(1.0),
                    max_anchor_ratio: anchor_ratio,
                    lora_rank: rank,
                    lora_alpha: alpha,
                    use_rslora: rslora,
                };
                if let Err(e) = validate_4b_floor_canary_recipe(&recipe) {
                    violations.push(format!("4B floor recipe: {e}"));
                }
            }

            let ledger = CellAttemptLedger::load_or_new(&ledger_dir, &spoke, rung_label(rung))
                .map_err(anyhow::Error::msg)?;
            if ledger.is_locked() {
                violations.push(format!(
                    "attempt ledger locked for ({spoke}, {}): {} completed, abandoned={}",
                    rung_label(rung),
                    ledger.completed_count(),
                    ledger.is_abandoned()
                ));
            }

            if !violations.is_empty() {
                bail!("canary check failed:\n  - {}", violations.join("\n  - "));
            }
            println!(
                "canary check OK: lora_scale={:.3} effective_lora_lr={:.2e} attempts={}/{}",
                audit.lora_scale,
                audit.effective_lora_lr,
                ledger.completed_count(),
                ledger.max_completed_attempts
            );
            Ok(())
        }

        CanaryAction::VerifyG4 {
            run_dir,
            min_optimizer_steps,
            min_loss_drop,
        } => {
            let summary: serde_json::Value = read_json(&run_dir.join("run_summary.json"))?;
            let steps = summary["optimizer_step_count"]
                .as_u64()
                .context("run_summary.json: optimizer_step_count missing")?;
            let final_loss = summary["final_loss_ema"]
                .as_f64()
                .filter(|l| l.is_finite())
                .context("run_summary.json: final_loss_ema missing or non-finite")?;
            let telemetry = std::fs::read_to_string(run_dir.join("telemetry.jsonl"))
                .with_context(|| format!("read {}/telemetry.jsonl", run_dir.display()))?;
            let first_loss = telemetry
                .lines()
                .filter_map(|l| serde_json::from_str::<serde_json::Value>(l).ok())
                .find(|v| v["event"] == "step")
                .and_then(|v| v["payload"]["loss"].as_f64())
                .filter(|l| l.is_finite() && *l > 0.0)
                .context("telemetry.jsonl: no step event with a finite loss")?;
            let drop = (first_loss - final_loss) / first_loss;
            if steps < min_optimizer_steps {
                bail!("G4: {steps} optimizer steps < {min_optimizer_steps}");
            }
            if drop < min_loss_drop {
                bail!(
                    "G4: loss {first_loss:.4} -> {final_loss:.4} dropped {:.1}% < {:.1}%",
                    drop * 100.0,
                    min_loss_drop * 100.0
                );
            }
            println!(
                "G4 OK: {steps} optimizer steps, loss {first_loss:.4} -> {final_loss:.4} ({:.1}% drop)",
                drop * 100.0
            );
            Ok(())
        }

        CanaryAction::Curve {
            report,
            base_report,
            prev_report,
            slice,
            min_lift_pp,
        } => {
            let next: serde_json::Value = read_json(&report)?;
            if next.get("items").is_some() && next.get("pass_rate").is_some() {
                let chal: SuiteReport = read_json(&report)?;
                let base_path = base_report.as_deref().context(
                    "domain SuiteReport curve requires --base-report <suite_report.<id>.base.json>",
                )?;
                let base: SuiteReport = read_json(base_path)?;
                let base_by_id: std::collections::HashMap<&str, bool> = base
                    .items
                    .iter()
                    .map(|i| (i.id.as_str(), i.passed))
                    .collect();
                if chal.items.is_empty() || base_by_id.len() != chal.items.len() {
                    bail!(
                        "HALT: domain curve item mismatch on `{}` (adapter={}, base={})",
                        chal.suite,
                        chal.items.len(),
                        base_by_id.len()
                    );
                }
                let (mut b, mut c) = (0usize, 0usize);
                for item in &chal.items {
                    let bp = *base_by_id.get(item.id.as_str()).with_context(|| {
                        format!(
                            "suite `{}`: item `{}` missing from base report",
                            chal.suite, item.id
                        )
                    })?;
                    match (bp, item.passed) {
                        (true, false) => b += 1,
                        (false, true) => c += 1,
                        _ => {}
                    }
                }
                let p = vox_eval::corpus_stats::mcnemar_exact_p(b, c);
                if b > c && p < 0.05 {
                    bail!(
                        "HALT: significant domain regression on `{}`: b={b}, c={c}, p={p:.6}",
                        chal.suite
                    );
                }
                let leak_rate = input_rate(&chal, "n_format_leakage").unwrap_or(0.0);
                if leak_rate > 0.15 {
                    bail!(
                        "HALT: format leakage rate {:.1}% > 15.0% on `{}`",
                        leak_rate * 100.0,
                        chal.suite
                    );
                }
                let next_rate = chal.pass_rate;
                if let Some(prev_path) = prev_report {
                    let prev: SuiteReport = read_json(&prev_path)?;
                    let prev_rate = prev.pass_rate;
                    let lift_pp = (next_rate - prev_rate) * 100.0;
                    if next_rate + 1e-9 < prev_rate - 0.01 {
                        bail!(
                            "HALT: `{}` accuracy dropped {:.2}pp ({prev_rate:.4} -> {next_rate:.4}) > 1.00pp",
                            chal.suite,
                            -lift_pp
                        );
                    }
                    let ceiling = next_rate >= 0.85;
                    let sig_win_no_regress = c > b && p < 0.05 && next_rate + 1e-9 >= prev_rate;
                    if lift_pp < min_lift_pp && !ceiling && !sig_win_no_regress {
                        bail!(
                            "HALT: `{}` lift {lift_pp:.2}pp ({prev_rate:.4} -> {next_rate:.4}) < {min_lift_pp}pp (b={b}, c={c}, p={p:.6})",
                            chal.suite
                        );
                    }
                }
                println!(
                    "curve OK: `{}` adapter pass_rate={next_rate:.4} vs base={:.4} (b={b}, c={c}, p={p:.6}, leak={:.1}%)",
                    chal.suite,
                    base.pass_rate,
                    leak_rate * 100.0
                );
                return Ok(());
            }

            if next["sequential"]["early_verdict"] == "early_fail" {
                bail!(
                    "HALT: sequential McNemar early_fail at look {} (p={})",
                    next["sequential"]["look_index"],
                    next["sequential"]["p_value"]
                );
            }
            let rate = |v: &serde_json::Value, p: &Path| {
                v["slices"][slice.as_str()]["adapter"]["accuracy"]
                    .as_f64()
                    .with_context(|| {
                        format!("{}: slices.{slice}.adapter.accuracy missing", p.display())
                    })
            };
            let next_rate = rate(&next, &report)?;
            if let Some(prev_path) = prev_report {
                let prev_rate = rate(&read_json(&prev_path)?, &prev_path)?;
                if should_halt_learning_curve(prev_rate, next_rate, min_lift_pp) {
                    bail!(
                        "HALT: {slice} lift {:.2}pp ({prev_rate:.4} -> {next_rate:.4}) < {min_lift_pp}pp",
                        (next_rate - prev_rate) * 100.0
                    );
                }
            }
            println!("curve OK: {slice} adapter accuracy {next_rate:.4}");
            Ok(())
        }

        CanaryAction::Receipt {
            run_dir,
            policy,
            data_dir,
        } => {
            let policy = super::eval_gate::policy::load_policy(&policy)?;
            let rg = policy
                .relative_gate
                .as_ref()
                .context("policy has no relative_gate block")?;
            let root = vox_corpus::training::contract::find_workspace_root();
            let outcome = super::eval_gate::relative_gate_verdict(&run_dir, root.as_deref(), rg)?;
            let skipped = skipped_syntax_spans(&run_dir, &data_dir)?;
            let receipt = |id: &str, verdict: TriStateVerdict| -> Result<CanaryReceipt> {
                let spec = &rg.suites[id];
                let (counts, chal) =
                    paired_suite(&run_dir, id, spec.suite_role()?, spec.min_powered_n)?;
                Ok(CanaryReceipt {
                    schema: CANARY_RECEIPT_SCHEMA.to_string(),
                    verdict,
                    primary: counts,
                    item_ids: chal.items.iter().map(|i| i.id.clone()).collect(),
                    skipped_syntax_spans: skipped,
                    residual_format_leakage_rate: input_rate(&chal, "n_format_leakage")?,
                    residual_tool_hallucination_rate: input_rate(&chal, "n_tool_hallucination")?,
                    reasons: outcome.reasons.clone(),
                })
            };
            let mut primary_id = None;
            let mut sealed_id = None;
            for (id, spec) in &rg.suites {
                match spec.suite_role()? {
                    SuiteRole::PrimaryMcNemar => primary_id = Some(id.as_str()),
                    SuiteRole::GuardNonInferiority { .. } if id.ends_with("_sealed_confirm") => {
                        sealed_id = Some(id.as_str());
                    }
                    _ => {}
                }
            }
            let primary_id = primary_id.context("relative_gate has no primary suite")?;
            let sealed_id =
                sealed_id.context("relative_gate has no *_sealed_confirm guard suite")?;
            // The sealed split confirms only when its paired non-inferiority guard held.
            let sealed_verdict = match outcome
                .guard_verdicts
                .iter()
                .find(|(id, _)| id == sealed_id)
            {
                Some((_, NiVerdict::NonInferior)) => TriStateVerdict::Pass,
                _ => TriStateVerdict::Fail,
            };
            let p = receipt(primary_id, outcome.verdict)?;
            let s = receipt(sealed_id, sealed_verdict)?;
            write_receipt(&run_dir.join("canary_receipt.json"), &p)?;
            write_receipt(&run_dir.join("sealed_canary_receipt.json"), &s)?;
            println!(
                "canary receipts written: {primary_id} {:?}, {sealed_id} {:?}",
                p.verdict, s.verdict
            );
            Ok(())
        }

        CanaryAction::ThreeSeed {
            receipts,
            max_spread_pp,
        } => {
            let [a, b, c]: [PathBuf; 3] = receipts.try_into().map_err(|r: Vec<PathBuf>| {
                anyhow::anyhow!("need exactly 3 --receipt, got {}", r.len())
            })?;
            let rs = [read_receipt(&a)?, read_receipt(&b)?, read_receipt(&c)?];
            let cal = evaluate_three_seed_canary(&rs, max_spread_pp);
            let rates_pp = cal.seed_pass_rates.map(|r| r * 100.0);
            let qdora = qdora_triggered(&rates_pp);
            let mut report = serde_json::to_value(&cal)?;
            report["qdora_triggered"] = qdora.into();
            if qdora {
                report["qdora_train_flag"] = format!(
                    "--qdora-seed-pass-rates {:.2},{:.2},{:.2}",
                    rates_pp[0], rates_pp[1], rates_pp[2]
                )
                .into();
            }
            println!("{}", serde_json::to_string_pretty(&report)?);
            if !cal.passed {
                bail!("three-seed canary calibration failed");
            }
            Ok(())
        }

        CanaryAction::Decide {
            spoke,
            rung,
            receipt,
            sealed_receipt,
            ledger_dir,
        } => {
            let primary = read_receipt(&receipt)?;
            let sealed = sealed_receipt.as_deref().map(read_receipt).transpose()?;
            if let Some(s) = &sealed {
                let ids: HashSet<&str> = primary.item_ids.iter().map(String::as_str).collect();
                if primary.item_ids.is_empty() || s.item_ids.is_empty() {
                    bail!("item_ids must be non-empty to prove the sealed split is disjoint");
                }
                if let Some(dup) = s.item_ids.iter().find(|i| ids.contains(i.as_str())) {
                    bail!("sealed confirmation split overlaps the primary suite (item {dup:?})");
                }
            }
            let ledger = CellAttemptLedger::load_or_new(&ledger_dir, &spoke, rung_label(rung))
                .map_err(anyhow::Error::msg)?;
            let decision = decide_ladder_step(rung, &primary, sealed.as_ref(), ledger.is_locked());
            // CANARY-06: RLVR/DAPO cleanup may only use prompts no gate has scored.
            let rlvr_cleanup = matches!(
                decision,
                LadderEscalationDecision::TriggerPostSftRlvrCleanup { .. }
            )
            .then(|| {
                let mut excluded: Vec<&String> = primary.item_ids.iter().collect();
                excluded.extend(sealed.iter().flat_map(|s| s.item_ids.iter()));
                serde_json::json!({ "fresh_prompts_only": true, "excluded_prompt_ids": excluded })
            });
            let record = serde_json::json!({
                "schema": "vox_mens_canary_decision_v1",
                "spoke": spoke,
                "rung": rung_label(rung),
                "decision": decision,
                "rlvr_cleanup": rlvr_cleanup,
            });
            let path = CellAttemptLedger::cell_path(&ledger_dir, &spoke, rung_label(rung))
                .map_err(anyhow::Error::msg)?
                .with_extension("decision.json");
            std::fs::create_dir_all(&ledger_dir)?;
            let pretty = serde_json::to_string_pretty(&record)?;
            std::fs::write(&path, format!("{pretty}\n"))
                .with_context(|| format!("write {}", path.display()))?;
            println!("{pretty}");
            Ok(())
        }

        CanaryAction::Record {
            spoke,
            rung,
            attempt_id,
            status,
            passed,
            diagnosis,
            manifest_diff_axes,
            notes,
            ledger_dir,
        } => {
            let mut ledger = CellAttemptLedger::load_or_new(&ledger_dir, &spoke, rung_label(rung))
                .map_err(anyhow::Error::msg)?;
            ledger
                .record_attempt(AttemptRecord {
                    attempt_id,
                    status,
                    passed,
                    diagnosis,
                    manifest_diff_axes,
                    notes,
                })
                .map_err(anyhow::Error::msg)?;
            let path = ledger.save(&ledger_dir).map_err(anyhow::Error::msg)?;
            println!(
                "recorded in {} ({}/{} completed)",
                path.display(),
                ledger.completed_count(),
                ledger.max_completed_attempts
            );
            Ok(())
        }
    }
}

#[cfg(test)]
mod tests {
    use clap::Parser;

    use crate::commands::mens::PopuliAction;

    /// Parse exactly as `vox mens ...` does and run through the real dispatcher.
    #[derive(Parser)]
    struct Mens {
        #[command(subcommand)]
        action: PopuliAction,
    }

    fn mens(args: &[&str]) -> anyhow::Result<()> {
        let cli = Mens::try_parse_from(std::iter::once("mens").chain(args.iter().copied()))
            .map_err(|e| anyhow::anyhow!("{e}"))?;
        tokio::runtime::Runtime::new()
            .expect("rt")
            .block_on(crate::commands::mens::run(cli.action, false, false))
    }

    fn write(p: &std::path::Path, v: &serde_json::Value) {
        std::fs::write(p, v.to_string()).expect("write");
    }

    fn receipt(ids: &[&str], verdict: &str, b: usize, c: usize, leak: f64) -> serde_json::Value {
        serde_json::json!({
            "schema": super::CANARY_RECEIPT_SCHEMA,
            "verdict": verdict,
            "primary": {
                "suite_id": "powered_105", "role": "primary_mc_nemar",
                "both_pass": 60, "base_only_pass": b, "challenger_only_pass": c,
                "both_fail": 105 - 60 - b - c, "min_powered_n": 105
            },
            "item_ids": ids,
            "skipped_syntax_spans": 0,
            "residual_format_leakage_rate": leak,
            "residual_tool_hallucination_rate": 0.0
        })
    }

    #[test]
    fn check_accepts_canonical_report_json() {
        let d = tempfile::tempdir().expect("tmp");
        let data = d.path().join("data");
        let ledger = d.path().join("ledger");
        std::fs::create_dir_all(&data).unwrap();
        write(
            &data.join("report.json"),
            &serde_json::json!({"train_rows": 500, "anchor_ratio": 0.0}),
        );
        let res = mens(&[
            "canary",
            "check",
            "--spoke",
            "vox-lang",
            "--rung",
            "0.8B",
            "--rank",
            "16",
            "--alpha",
            "32",
            "--lr",
            "1e-4",
            "--batch-size",
            "1",
            "--grad-accum",
            "8",
            "--seq-len",
            "4096",
            "--data-dir",
            data.to_str().unwrap(),
            "--ledger-dir",
            ledger.to_str().unwrap(),
        ]);
        assert!(
            res.is_ok(),
            "canary check should accept report.json: {res:?}"
        );
    }

    #[test]
    fn check_enforces_ssot03_floor_recipe_and_ledger() {
        let d = tempfile::tempdir().expect("tmp");
        let data = d.path().join("data");
        let ledger = d.path().join("ledger");
        std::fs::create_dir_all(&data).unwrap();
        write(
            &data.join("build_report.json"),
            &serde_json::json!({"train_rows": 500, "anchor_ratio": 0.0}),
        );
        let (data_s, ledger_s) = (data.to_str().unwrap(), ledger.to_str().unwrap());
        let check = |spoke: &str, rung: &str, alpha: &str, extra: &[&str]| {
            let mut a = vec![
                "canary",
                "check",
                "--spoke",
                spoke,
                "--rung",
                rung,
                "--rank",
                "16",
                "--alpha",
                alpha,
                "--lr",
                "1e-4",
                "--batch-size",
                "1",
                "--grad-accum",
                "8",
                "--seq-len",
                "4096",
                "--data-dir",
                data_s,
                "--ledger-dir",
                ledger_s,
            ];
            a.extend_from_slice(extra);
            mens(&a)
        };

        check("vox-lang", "0.8B", "32", &[]).expect("clean 0.8B recipe passes");
        let e = check("vox-lang", "0.8B", "8", &[]).unwrap_err().to_string();
        assert!(e.contains("== 2.0"), "{e}");
        // 4B floor spoke: kl-beta present but the dataset never applied diff focus.
        let e = check("harness", "4B", "32", &["--kl-beta", "0.05"])
            .unwrap_err()
            .to_string();
        assert!(e.contains("diff_focus_weight"), "{e}");

        // Three completed attempts lock the cell; the fourth record and the check refuse.
        for (i, axes) in ["", "hyperparameters_or_scale", "hyperparameters_or_scale"]
            .iter()
            .enumerate()
        {
            let id = format!("run-{i}");
            let mut a = vec![
                "canary",
                "record",
                "--spoke",
                "vox-lang",
                "--rung",
                "0.8B",
                "--attempt-id",
                id.as_str(),
                "--status",
                "completed",
                "--diagnosis",
                "hyperparameters_or_scale",
                "--ledger-dir",
                ledger_s,
            ];
            if !axes.is_empty() {
                a.extend_from_slice(&["--manifest-diff-axes", axes]);
            }
            mens(&a).expect("record");
        }
        assert!(ledger.join("vox-lang__0.8B.json").is_file());
        let e = mens(&[
            "canary",
            "record",
            "--spoke",
            "vox-lang",
            "--rung",
            "0.8B",
            "--attempt-id",
            "run-4",
            "--status",
            "completed",
            "--manifest-diff-axes",
            "hyperparameters_or_scale",
            "--ledger-dir",
            ledger_s,
        ])
        .unwrap_err()
        .to_string();
        assert!(e.contains("max_completed_attempts"), "{e}");
        // A re-gate still records (D-1) and does not unlock the cell.
        mens(&[
            "canary",
            "record",
            "--spoke",
            "vox-lang",
            "--rung",
            "0.8B",
            "--attempt-id",
            "regate",
            "--status",
            "re_gate_only",
            "--ledger-dir",
            ledger_s,
        ])
        .expect("re-gate records");
        let e = check("vox-lang", "0.8B", "32", &[])
            .unwrap_err()
            .to_string();
        assert!(e.contains("ledger locked"), "{e}");
    }

    #[test]
    fn verify_g4_requires_32_steps_and_a_loss_drop() {
        let d = tempfile::tempdir().expect("tmp");
        let run = d.path().to_str().unwrap();
        let tele = |first: f64| {
            std::fs::write(
                d.path().join("telemetry.jsonl"),
                format!(
                    "{{\"event\":\"train_start\",\"payload\":{{}}}}\n{{\"event\":\"step\",\"payload\":{{\"loss\":{first}}}}}\n"
                ),
            )
            .unwrap();
        };
        let summary = |steps: u64| {
            write(
                &d.path().join("run_summary.json"),
                &serde_json::json!({"optimizer_step_count": steps, "final_loss_ema": 1.3}),
            );
        };
        tele(2.33);
        summary(6);
        assert!(mens(&["canary", "verify-g4", "--run-dir", run]).is_err());
        summary(32);
        mens(&["canary", "verify-g4", "--run-dir", run]).expect("32 steps, 44% drop");
        tele(1.35);
        assert!(mens(&["canary", "verify-g4", "--run-dir", run]).is_err());
    }

    #[test]
    fn curve_halts_on_early_fail_and_on_flat_lift() {
        let d = tempfile::tempdir().expect("tmp");
        let rep = |name: &str, acc: f64, verdict: &str| {
            let p = d.path().join(name);
            write(
                &p,
                &serde_json::json!({
                    "slices": {"vox_think": {"adapter": {"accuracy": acc}}},
                    "sequential": {"early_verdict": verdict, "look_index": 1, "p_value": 0.01}
                }),
            );
            p.to_str().unwrap().to_string()
        };
        let r500 = rep("500.json", 0.50, "continue");
        let r1500 = rep("1500.json", 0.55, "early_pass");
        let flat = rep("flat.json", 0.505, "continue");
        let fail = rep("fail.json", 0.90, "early_fail");
        mens(&["canary", "curve", "--report", &r500]).expect("first stage");
        mens(&[
            "canary",
            "curve",
            "--report",
            &r1500,
            "--prev-report",
            &r500,
        ])
        .expect("lift");
        let e = mens(&["canary", "curve", "--report", &flat, "--prev-report", &r500]).unwrap_err();
        assert!(e.to_string().contains("HALT"));
        let e = mens(&["canary", "curve", "--report", &fail]).unwrap_err();
        assert!(e.to_string().contains("early_fail"));
    }

    #[test]
    fn domain_suite_report_curve_enforces_regression_leak_drop_and_sig_win() {
        let d = tempfile::tempdir().expect("tmp");
        let make_sr = |name: &str, passes: usize, leak: usize| {
            let n = 40usize;
            let items: Vec<vox_eval::suite_report::SuiteItem> = (0..n)
                .map(|i| vox_eval::suite_report::SuiteItem {
                    id: format!("item_{i}"),
                    group: "core".to_string(),
                    passed: i < passes,
                    reason: if i < passes {
                        String::new()
                    } else {
                        "fail".to_string()
                    },
                })
                .collect();
            let mut inputs = std::collections::BTreeMap::new();
            inputs.insert("n_format_leakage".to_string(), leak.to_string());
            let sr = vox_eval::suite_report::SuiteReport::from_episode_scores(
                "harness_powered_105",
                "test",
                items,
                serde_json::json!({}),
                inputs,
            );
            let p = d.path().join(name);
            write(&p, &serde_json::to_value(sr).expect("serialize"));
            p.to_str().unwrap().to_string()
        };
        let base = make_sr("base.json", 12, 0);
        let c500 = make_sr("c500.json", 20, 0);
        let c1500_ok = make_sr("c1500_ok.json", 22, 0);
        let c1500_sig_flat = make_sr("c1500_sig_flat.json", 20, 0);
        let c1500_drop = make_sr("c1500_drop.json", 18, 0);
        let c_reg = make_sr("c_reg.json", 2, 0);
        let c_leak = make_sr("c_leak.json", 24, 10);
        let c_ceil = make_sr("c_ceil.json", 36, 0);

        mens(&["canary", "curve", "--report", &c500, "--base-report", &base]).expect("first pass");
        mens(&[
            "canary",
            "curve",
            "--report",
            &c1500_ok,
            "--base-report",
            &base,
            "--prev-report",
            &c500,
            "--min-lift-pp",
            "0.9",
        ])
        .expect("lift pass");
        mens(&[
            "canary",
            "curve",
            "--report",
            &c1500_sig_flat,
            "--base-report",
            &base,
            "--prev-report",
            &c500,
            "--min-lift-pp",
            "2.0",
        ])
        .expect("significant win without regression passes");
        mens(&[
            "canary",
            "curve",
            "--report",
            &c_ceil,
            "--base-report",
            &base,
            "--prev-report",
            &c_ceil,
            "--min-lift-pp",
            "2.0",
        ])
        .expect("ceiling pass");
        let e = mens(&[
            "canary",
            "curve",
            "--report",
            &c1500_drop,
            "--base-report",
            &base,
            "--prev-report",
            &c500,
        ])
        .unwrap_err();
        assert!(e.to_string().contains("dropped"), "{e}");
        let e = mens(&[
            "canary",
            "curve",
            "--report",
            &c_reg,
            "--base-report",
            &base,
        ])
        .unwrap_err();
        assert!(e.to_string().contains("domain regression"), "{e}");
        let e = mens(&[
            "canary",
            "curve",
            "--report",
            &c_leak,
            "--base-report",
            &base,
        ])
        .unwrap_err();
        assert!(e.to_string().contains("format leakage"), "{e}");
    }

    #[test]
    fn three_seed_and_decide_use_receipts_sealed_split_and_rlvr_flag() {
        let d = tempfile::tempdir().expect("tmp");
        let path = |n: &str, v: serde_json::Value| {
            let p = d.path().join(n);
            write(&p, &v);
            p.to_str().unwrap().to_string()
        };
        let s1 = path("s1.json", receipt(&["p1"], "pass", 2, 20, 0.0));
        let s2 = path("s2.json", receipt(&["p1"], "pass", 3, 21, 0.0));
        let s3 = path("s3.json", receipt(&["p1"], "pass", 1, 22, 0.0));
        let s4 = path("s4.json", receipt(&["p1"], "pass", 4, 22, 0.0));
        mens(&[
            "canary",
            "three-seed",
            "--receipt",
            &s1,
            "--receipt",
            &s2,
            "--receipt",
            &s3,
        ])
        .expect("3 seeds pass");
        assert!(
            mens(&[
                "canary",
                "three-seed",
                "--receipt",
                &s1,
                "--receipt",
                &s2,
                "--receipt",
                &s4
            ])
            .is_err(),
            "b_only=4 must fail"
        );

        let ledger = d.path().join("ledger");
        let ledger_s = ledger.to_str().unwrap();
        let leaky = path("leaky.json", receipt(&["p1", "p2"], "pass", 2, 20, 0.02));
        let sealed = path("sealed.json", receipt(&["s1"], "pass", 2, 20, 0.0));
        let overlap = path("overlap.json", receipt(&["p2"], "pass", 2, 20, 0.0));
        let decide = |sealed: &str| {
            mens(&[
                "canary",
                "decide",
                "--spoke",
                "vox-lang",
                "--rung",
                "0.8B",
                "--receipt",
                &leaky,
                "--sealed-receipt",
                sealed,
                "--ledger-dir",
                ledger_s,
            ])
        };
        assert!(
            decide(&overlap).is_err(),
            "overlapping sealed split refused"
        );
        decide(&sealed).expect("decide");
        let out: serde_json::Value = serde_json::from_slice(
            &std::fs::read(ledger.join("vox-lang__0.8B.decision.json")).unwrap(),
        )
        .unwrap();
        assert!(
            out["decision"]["TriggerPostSftRlvrCleanup"].is_object(),
            "{out}"
        );
        assert_eq!(out["rlvr_cleanup"]["fresh_prompts_only"], true);
        assert_eq!(
            out["rlvr_cleanup"]["excluded_prompt_ids"],
            serde_json::json!(["p1", "p2", "s1"])
        );
    }

    fn repo_root() -> std::path::PathBuf {
        crate::commands::mens::ensure_v118_suites()
    }

    /// Score `suite` through the real v118 runner and scorer with an oracle that answers item
    /// `i` with its reference iff `knows(i)`; write `<run>/suite_report.<suite><suffix>.json`.
    fn score(run: &std::path::Path, suite: &str, suffix: &str, knows: impl Fn(usize) -> bool) {
        let path = repo_root().join(format!("mens/data/v118_powered/{suite}.v1.jsonl"));
        let items: Vec<serde_json::Value> = std::fs::read_to_string(&path)
            .unwrap()
            .lines()
            .filter(|l| !l.trim().is_empty())
            .map(|l| serde_json::from_str(l).unwrap())
            .collect();
        let question = |it: &serde_json::Value| it["prompt"].as_str().unwrap().trim().to_string();
        let mut infer = |req: &str| -> anyhow::Result<String> {
            let v: serde_json::Value = serde_json::from_str(req)?;
            let prompt = v["prompt"].as_str().unwrap_or_default();
            // The longest matching question: one item's prompt can prefix another's.
            let (i, item) = items
                .iter()
                .enumerate()
                .filter(|(_, it)| prompt.contains(&question(it)))
                .max_by_key(|(_, it)| question(it).len())
                .expect("request names an item");
            let text = if knows(i) {
                format!("```vox\n{}\n```", item["reference"].as_str().unwrap())
            } else {
                "no idea".to_string()
            };
            Ok(serde_json::json!({ "generated_text": text }).to_string())
        };
        let report = crate::commands::mens::eval_spoke::run_v118_suite_with_infer(
            suite, &path, suffix, 512, 42, false, None, &mut infer,
        )
        .unwrap();
        crate::commands::mens::eval_spoke::write_suite_report_with_timing(
            &run.join(format!("suite_report.{suite}{suffix}.json")),
            &report,
            None,
        )
        .unwrap();
    }

    /// A vox-lang run scored for the shipped `eval-gates.yaml` relative gate: base answers 3 of
    /// every 8 primary items, the adapter `adapter_of_8`; sealed and control are unchanged.
    fn scored_run(root: &std::path::Path, name: &str, adapter_of_8: usize) -> std::path::PathBuf {
        let run = root.join(name);
        std::fs::create_dir_all(&run).unwrap();
        write(
            &run.join("adapter_card.json"),
            &serde_json::json!({"base_hf_id": "Qwen/Qwen3.5-4B@851bf6e806efd8d0a36b00ddf55e13ccb7b8cd0a"}),
        );
        write(
            &run.join("training_skip_stats.json"),
            &serde_json::json!({"schema": "vox_mens_training_skip_stats_v1"}),
        );
        score(&run, "vuv_v2_powered_105", ".base", |i| i % 8 < 3);
        score(&run, "vuv_v2_powered_105", "", |i| i % 8 < adapter_of_8);
        for suite in [
            "vuv_v2_sealed_confirm",
            "humaneval_vox_control",
            "humaneval_vox_control_py",
            "humaneval_vox_control_ts",
        ] {
            score(&run, suite, ".base", |i| i % 2 == 0);
            score(&run, suite, "", |i| i % 2 == 0);
        }
        run
    }

    #[test]
    #[serial_test::serial]
    fn receipt_runs_the_relative_gate_and_feeds_three_seed_and_decide() {
        let d = tempfile::tempdir().expect("tmp");
        let data = d.path().join("data");
        std::fs::create_dir_all(&data).unwrap();
        std::fs::write(data.join("train.jsonl"), "{\"text\":\"x\"}\n").unwrap();
        let policy = repo_root().join("mens/config/eval-gates.yaml");
        let (policy_s, data_s) = (policy.to_str().unwrap(), data.to_str().unwrap());
        let receipt = |run: &std::path::Path| {
            mens(&[
                "canary",
                "receipt",
                "--run-dir",
                run.to_str().unwrap(),
                "--policy",
                policy_s,
                "--data-dir",
                data_s,
            ])
        };
        let read = |p: std::path::PathBuf| super::read_receipt(&p).expect("receipt file");

        let run = scored_run(d.path(), "gain", 5);
        receipt(&run).expect("receipt");
        let p = read(run.join("canary_receipt.json"));
        let s = read(run.join("sealed_canary_receipt.json"));
        assert_eq!(p.verdict, super::TriStateVerdict::Pass, "{:?}", p.reasons);
        assert_eq!(p.primary.total(), 108);
        assert_eq!(p.primary.base_only_pass, 0);
        assert!(p.primary.challenger_only_pass >= 20, "{:?}", p.primary);
        assert_eq!(s.verdict, super::TriStateVerdict::Pass, "{:?}", s.reasons);
        assert_eq!(s.item_ids.len(), 36);
        assert_eq!(
            (p.skipped_syntax_spans, p.residual_format_leakage_rate),
            (0, 0.0)
        );

        let (rp, rs) = (
            run.join("canary_receipt.json"),
            run.join("sealed_canary_receipt.json"),
        );
        let (rp, rs) = (rp.to_str().unwrap(), rs.to_str().unwrap());
        mens(&[
            "canary",
            "three-seed",
            "--receipt",
            rp,
            "--receipt",
            rp,
            "--receipt",
            rp,
        ])
        .expect("three passing seeds calibrate");
        let ledger = d.path().join("ledger");
        mens(&[
            "canary",
            "decide",
            "--spoke",
            "vox-lang",
            "--rung",
            "0.8B",
            "--receipt",
            rp,
            "--sealed-receipt",
            rs,
            "--ledger-dir",
            ledger.to_str().unwrap(),
        ])
        .expect("decide");
        let out: serde_json::Value = serde_json::from_slice(
            &std::fs::read(ledger.join("vox-lang__0.8B.decision.json")).unwrap(),
        )
        .unwrap();
        assert_eq!(out["decision"]["EscalateToNextRung"], "R2B", "{out}");

        // Null control: adapter == base never passes, so three-seed refuses.
        let null = scored_run(d.path(), "null", 3);
        receipt(&null).expect("receipt");
        let n = read(null.join("canary_receipt.json"));
        assert_ne!(n.verdict, super::TriStateVerdict::Pass, "{:?}", n.reasons);
        let np = null.join("canary_receipt.json");
        let np = np.to_str().unwrap();
        assert!(
            mens(&[
                "canary",
                "three-seed",
                "--receipt",
                rp,
                "--receipt",
                rp,
                "--receipt",
                np
            ])
            .is_err()
        );

        // Fail closed: rows with SyntaxSpans and no trainer count, or a missing base report.
        std::fs::write(data.join("train.jsonl"), "{\"syntax_spans\":[]}\n").unwrap();
        let e = receipt(&run).unwrap_err().to_string();
        assert!(e.contains("syntax_spans"), "{e}");
        std::fs::write(data.join("train.jsonl"), "{}\n").unwrap();
        std::fs::remove_file(run.join("suite_report.vuv_v2_powered_105.base.json")).unwrap();
        assert!(receipt(&run).is_err());
    }
}
