//! Post-run preflight (D-663-6, D-663-17): marks a capped run incomplete, reports truncation
//! as known numbers or as `unknown` (never a invented 0), and compares LoRA scale against
//! the other sizes of the same spoke by effective scale. The result is the ledger's
//! [`PreflightSnapshot`] and is also merged into `training-preflight.json` as `post_run`.

use std::collections::BTreeSet;
use std::path::Path;

use serde::Serialize;
use serde_json::{Value, json};

use crate::mens::attempt_ledger::{self, Kind, PreflightSnapshot};
use crate::mens::attempt_run::RunFacts;
use crate::mens::frozen_baselines;

/// A known truncation rate above this is not clean.
pub const TRUNCATION_CLEAN_MAX_RATE: f64 = 0.02;
/// Effective scale at least this many times (or at most 1/this of) the sibling median is flagged.
pub const SCALE_FLAG_RATIO: f64 = 2.0;

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct SiblingScale {
    pub size: String,
    pub lora_alpha: Option<f64>,
    pub use_rslora: Option<bool>,
    pub effective_scale: Option<f64>,
}

/// LoRA scale: `alpha / sqrt(rank)` with rsLoRA, `alpha / rank` without. This is the
/// definition in adapter schema v3 (`effective_alpha = alpha * sqrt(rank)`, `scale =
/// effective_alpha / rank`). That the trainer (qlora-rs) applies the same formula was not
/// read, so every report marks it `unverified_in_trainer`.
pub fn effective_scale(rank: u32, alpha: f64, use_rslora: bool) -> f64 {
    let r = f64::from(rank);
    if use_rslora {
        alpha / r.sqrt()
    } else {
        alpha / r
    }
}

fn median(mut v: Vec<f64>) -> Option<f64> {
    v.sort_by(f64::total_cmp);
    let n = v.len();
    match n {
        0 => None,
        _ if n % 2 == 1 => Some(v[n / 2]),
        _ => Some((v[n / 2 - 1] + v[n / 2]) / 2.0),
    }
}

/// The other frozen-baseline sizes of `spoke`: newest non-update ledger entry with a manifest.
/// Unreadable cells are skipped.
pub fn sibling_scales(root: &Path, spoke: &str, exclude_size: &str) -> Vec<SiblingScale> {
    let Ok(index) = frozen_baselines::load_index(root) else {
        return vec![];
    };
    let sizes: BTreeSet<&str> = index.entries.values().map(|e| e.size.as_str()).collect();
    sizes
        .into_iter()
        .filter(|s| *s != exclude_size)
        .filter_map(|size| {
            let cell = attempt_ledger::load_cell(root, spoke, size).ok()?;
            let m = cell
                .entries
                .iter()
                .rev()
                .find(|e| e.kind != Kind::DiagnosisUpdate)?
                .manifest
                .clone()?;
            let effective_scale = match (m.lora_rank, m.lora_alpha, m.use_rslora) {
                (Some(r), Some(a), Some(rs)) if r > 0 => Some(effective_scale(r, a, rs)),
                _ => None,
            };
            Some(SiblingScale {
                size: size.into(),
                lora_alpha: m.lora_alpha,
                use_rslora: m.use_rslora,
                effective_scale,
            })
        })
        .collect()
}

fn truncation(facts: &RunFacts, flags: &mut BTreeSet<&'static str>) -> (Value, bool) {
    let s = &facts.stats;
    if let (Some(t), Some(p), Some(n)) = (s.truncated_rows, s.prompt_trimmed_rows, s.rows_encoded) {
        if n > 0 {
            let rate = t as f64 / n as f64;
            if rate > TRUNCATION_CLEAN_MAX_RATE {
                flags.insert("truncation_high");
            }
            let note = "counts cover the recording process only and a row counts once per epoch visited; a resumed run under-counts";
            let known = json!({"state": "known", "truncated_rows": t, "prompt_trimmed_rows": p,
                               "rows_encoded": n, "truncated_rate": rate, "note": note});
            return (known, rate <= TRUNCATION_CLEAN_MAX_RATE);
        }
    }
    flags.insert("truncation_unknown");
    let reason = match s.schema.as_deref() {
        None => "no training_skip_stats.json with truncation counters was found for this run"
            .to_string(),
        Some(schema) => format!(
            "{schema} has no usable truncation counters (written before they existed, or no rows were encoded)"
        ),
    };
    (json!({"state": "unknown", "reason": reason}), false)
}

fn scale(facts: &RunFacts, siblings: &[SiblingScale], flags: &mut BTreeSet<&'static str>) -> Value {
    let m = &facts.manifest;
    let own = match (m.lora_rank, m.lora_alpha, m.use_rslora) {
        (Some(r), Some(a), Some(rs)) if r > 0 => Some((a, effective_scale(r, a, rs))),
        _ => None,
    };
    let sib_eff = median(siblings.iter().filter_map(|s| s.effective_scale).collect());
    let sib_alpha = median(siblings.iter().filter_map(|s| s.lora_alpha).collect());
    match (own, sib_eff) {
        (Some((alpha, eff)), Some(med)) => {
            let raw = sib_alpha.map(|a| alpha.total_cmp(&a));
            let raw_lower = raw == Some(std::cmp::Ordering::Less);
            let raw_higher = raw == Some(std::cmp::Ordering::Greater);
            let ratio = eff / med;
            let (eff_higher, eff_lower) =
                (ratio >= SCALE_FLAG_RATIO, ratio <= 1.0 / SCALE_FLAG_RATIO);
            for (on, flag) in [
                (raw_lower, "scale_raw_alpha_lower"),
                (raw_higher, "scale_raw_alpha_higher"),
                (eff_higher, "scale_effective_higher"),
                (eff_lower, "scale_effective_lower"),
                (
                    (raw_lower && eff_higher) || (raw_higher && eff_lower),
                    "scale_direction_disagrees",
                ),
            ] {
                if on {
                    flags.insert(flag);
                }
            }
        }
        _ => {
            flags.insert("scale_unverified");
        }
    }
    json!({"lora_rank": m.lora_rank, "lora_alpha": m.lora_alpha, "use_rslora": m.use_rslora,
           "effective_scale": own.map(|(_, e)| e), "formula_status": "unverified_in_trainer",
           "siblings": siblings, "sibling_median_effective": sib_eff, "sibling_median_alpha": sib_alpha})
}

/// Build the post-run snapshot for a run against its siblings.
pub fn post_run_preflight(facts: &RunFacts, siblings: &[SiblingScale]) -> PreflightSnapshot {
    let mut flags: BTreeSet<&'static str> = BTreeSet::new();
    if facts.capped {
        flags.insert("incomplete_capped");
    } else if facts.status != "trained" {
        flags.insert("incomplete_not_trained");
    }
    if !facts.consistent {
        flags.insert("inconsistent_run_files");
    }
    let complete = !facts.capped && facts.status == "trained" && facts.consistent;
    let (trunc, trunc_ok) = truncation(facts, &mut flags);
    let scale = scale(facts, siblings, &mut flags);
    let s = &facts.stats;
    let skips = [
        s.skip_short_seq,
        s.skip_curriculum,
        s.skip_no_supervised,
        s.skip_token_id_oob,
    ];
    let skips = if skips.iter().all(Option::is_none) {
        Value::Null
    } else {
        json!({"skip_short_seq": s.skip_short_seq, "skip_curriculum": s.skip_curriculum,
               "skip_no_supervised_positions": s.skip_no_supervised, "skip_token_id_oob": s.skip_token_id_oob})
    };
    let blocking = [
        "scale_effective_higher",
        "scale_effective_lower",
        "scale_direction_disagrees",
    ];
    let clean = complete && trunc_ok && !blocking.iter().any(|f| flags.contains(f));
    PreflightSnapshot {
        capped: facts.capped,
        run_status: facts.status.clone(),
        complete,
        clean,
        flags: flags.into_iter().map(String::from).collect(),
        details: json!({
            "truncation": trunc,
            "skips": skips,
            "progress": {"optimizer_steps": facts.optimizer_steps,
                         "planned_optimizer_steps": facts.planned_optimizer_steps,
                         "epoch_complete_events": facts.epoch_events,
                         "epochs_configured": facts.epochs_configured,
                         "note": "an epoch event can mark a partial epoch on a capped run"},
            "scale": scale,
        }),
    }
}

/// One operator-facing sentence for a snapshot.
pub fn summary_line(p: &PreflightSnapshot) -> String {
    let steps = |k: &str| p.details["progress"][k].as_u64();
    if p.capped {
        let at = match (steps("optimizer_steps"), steps("planned_optimizer_steps")) {
            (Some(d), Some(t)) => format!(" at {d} of {t} planned optimizer steps"),
            (Some(d), None) => format!(" after {d} optimizer steps"),
            _ => String::new(),
        };
        return format!("INCOMPLETE: the run was capped{at}; it is logged, not counted");
    }
    if !p.complete {
        return format!(
            "INCOMPLETE: the run did not finish cleanly (status {}); it is logged, not counted",
            p.run_status
        );
    }
    if p.clean {
        return "CLEAN: the run finished, truncation is within limits and LoRA scale is in line with the other sizes".into();
    }
    format!("COMPLETE with warnings: {}", p.flags.join(", "))
}

/// Add (or replace) `post_run` in `<run_dir>/training-preflight.json`. The file must already
/// exist and hold its three required keys; it is never created and nothing else is touched.
pub fn merge_post_run(run_dir: &Path, snapshot: &PreflightSnapshot) -> Result<(), String> {
    let path = run_dir.join("training-preflight.json");
    let text = vox_bounded_fs::read_utf8_path_capped(&path)
        .map_err(|e| format!("cannot read {}: {e:#}", path.display()))?;
    let mut doc: Value = serde_json::from_str(&text)
        .map_err(|e| format!("{} is not valid JSON: {e}", path.display()))?;
    let obj = doc
        .as_object_mut()
        .ok_or_else(|| format!("{} is not a JSON object", path.display()))?;
    for key in ["schema_version", "contract_digest", "execution_kernel"] {
        if !obj.contains_key(key) {
            return Err(format!(
                "{} is missing {key}; refusing to add post_run to it",
                path.display()
            ));
        }
    }
    obj.insert(
        "post_run".into(),
        serde_json::to_value(snapshot).map_err(|e| e.to_string())?,
    );
    let mut out = serde_json::to_string_pretty(&doc).map_err(|e| e.to_string())?;
    out.push('\n');
    let tmp = path.with_extension("json.tmp");
    std::fs::write(&tmp, out).map_err(|e| format!("{}: {e}", tmp.display()))?;
    std::fs::rename(&tmp, &path).map_err(|e| format!("{}: {e}", path.display()))
}

#[cfg(test)]
#[path = "attempt_preflight_tests.rs"]
mod tests;
