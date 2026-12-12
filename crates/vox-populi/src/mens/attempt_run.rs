//! Facts about one finished training run, read from its own files, and the ledger kind they
//! imply (D-663-3, D-663-16). Nothing here takes a kind, a size or a verdict from a caller:
//! the run directory is untrusted JSON, parsed leniently and never allowed to panic.

use std::path::{Component, Path};

use serde_json::Value;

use crate::mens::attempt_ledger::{CellLedger, Kind, ManifestSnapshot, ReceiptRef};
use crate::mens::{frozen_baselines, gate_policy};

/// The training-skip counters; every one is `None` when the run did not record it.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct StatsFacts {
    pub schema: Option<String>,
    pub truncated_rows: Option<u64>,
    pub prompt_trimmed_rows: Option<u64>,
    pub rows_encoded: Option<u64>,
    pub skip_short_seq: Option<u64>,
    pub skip_curriculum: Option<u64>,
    pub skip_no_supervised: Option<u64>,
    pub skip_token_id_oob: Option<u64>,
}

/// Flags found in the manifest's `launch_argv`; `None` means the argv does not say.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ArgvFacts {
    pub lr: Option<f64>,
    pub use_rslora: Option<bool>,
    pub max_runtime_secs: Option<u64>,
    pub curriculum: Option<bool>,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct RunFacts {
    pub run_id: Option<String>,
    /// The train record status: `trained`, `capped`, `not_trained`, or `missing`.
    pub status: String,
    pub capped: bool,
    pub consistent: bool,
    pub inconsistencies: Vec<String>,
    pub adapter_sha256: Option<String>,
    pub spokes_claimed: Vec<String>,
    pub base_pin: Option<String>,
    pub size: Option<String>,
    pub epochs_configured: Option<u32>,
    /// Count of `epoch_complete` events, not of finished epochs: a capped run emits one for
    /// the partial epoch it was cut in. Never used to decide completeness.
    pub epoch_events: Option<u32>,
    pub optimizer_steps: Option<u64>,
    pub planned_optimizer_steps: Option<u64>,
    pub manifest: ManifestSnapshot,
    pub stats: StatsFacts,
}

fn read_json(path: &Path) -> Option<Value> {
    serde_json::from_str(&vox_bounded_fs::read_utf8_path_capped_opt(path)?).ok()
}

fn str_of(v: &Value, key: &str) -> Option<String> {
    v.get(key)?
        .as_str()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(String::from)
}

fn u64_of(v: &Value, key: &str) -> Option<u64> {
    v.get(key)?.as_u64()
}

fn u32_of(v: &Value, key: &str) -> Option<u32> {
    u64_of(v, key).and_then(|n| u32::try_from(n).ok())
}

fn split_flag(arg: &str) -> (&str, Option<&str>) {
    match arg.split_once('=') {
        Some((f, v)) if f.starts_with("--") => (f, Some(v)),
        _ => (arg, None),
    }
}

/// Read lr, rsLoRA, runtime cap and curriculum from a training command line (flag then value,
/// or `--flag=value`). An empty argv says nothing; a non-empty one without `--use-rslora`
/// means rsLoRA was off. Curriculum comes from the profile when no flag is given, so absence
/// stays `None`.
pub fn parse_launch_argv(argv: &[String]) -> ArgvFacts {
    let mut out = ArgvFacts::default();
    if argv.is_empty() {
        return out;
    }
    out.use_rslora = Some(false);
    let mut i = 0;
    while i < argv.len() {
        let (flag, inline) = split_flag(&argv[i]);
        let mut value = || {
            inline.map(String::from).or_else(|| {
                i += 1;
                argv.get(i).cloned()
            })
        };
        match flag {
            "--use-rslora" => out.use_rslora = Some(true),
            "--curriculum" => out.curriculum = Some(true),
            "--no-curriculum" => out.curriculum = Some(false),
            "--lr" => out.lr = value().and_then(|v| v.parse().ok()),
            "--max-runtime-secs" => out.max_runtime_secs = value().and_then(|v| v.parse().ok()),
            _ => {}
        }
        i += 1;
    }
    out
}

/// The base pin and frozen-baseline size of a run, from its card/manifest pin only (never the
/// directory name). The error names what is missing.
pub fn resolve_pin_size(run_dir: &Path, root: &Path) -> Result<(String, String), String> {
    let pin = gate_policy::run_base_pin(run_dir)?;
    let index = frozen_baselines::load_index(root)?;
    let size = frozen_baselines::entry_for_pin(&index, &pin)?.size.clone();
    Ok((pin, size))
}

struct Telemetry {
    capped: Option<bool>,
    epoch_events: u32,
    planned_optimizer_steps: Option<u64>,
}

/// Events of the run `run_id`: the last matching `train_complete`, and the `epoch_complete`
/// events between the matching `train_start` and the next one. `None` when the file cannot
/// be read, which is "unavailable", not agreement.
fn read_telemetry(path: &Path, run_id: &str) -> Option<Telemetry> {
    let text = vox_bounded_fs::read_utf8_path_capped_opt(path)?;
    let mut t = Telemetry {
        capped: None,
        epoch_events: 0,
        planned_optimizer_steps: None,
    };
    let mut in_run = false;
    for line in text.lines() {
        let Ok(ev) = serde_json::from_str::<Value>(line) else {
            continue;
        };
        let payload = ev.get("payload").unwrap_or(&Value::Null);
        let mine = str_of(payload, "run_id").as_deref() == Some(run_id);
        match ev.get("event").and_then(Value::as_str) {
            Some("train_start") => {
                in_run = mine;
                if mine {
                    t.epoch_events = 0;
                    t.planned_optimizer_steps = u64_of(payload, "planned_optimizer_steps_total");
                }
            }
            Some("epoch_complete") if in_run => t.epoch_events += 1,
            Some("train_complete") if mine => {
                t.capped = payload.get("capped").and_then(Value::as_bool)
            }
            _ => {}
        }
    }
    Some(t)
}

fn read_stats(dir: &Path, summary: Option<&Value>) -> StatsFacts {
    let s = read_json(&dir.join("training_skip_stats.json")).unwrap_or(Value::Null);
    // run_summary.json carries the truncation counters too; skip stats win when both exist.
    let pick = |key: &str| u64_of(&s, key).or_else(|| summary.and_then(|v| u64_of(v, key)));
    StatsFacts {
        schema: str_of(&s, "schema"),
        truncated_rows: pick("truncated_rows"),
        prompt_trimmed_rows: pick("prompt_trimmed_rows"),
        rows_encoded: pick("rows_encoded"),
        skip_short_seq: u64_of(&s, "skip_short_seq"),
        skip_curriculum: u64_of(&s, "skip_curriculum"),
        skip_no_supervised: u64_of(&s, "skip_no_supervised_positions"),
        skip_token_id_oob: u64_of(&s, "skip_token_id_oob"),
    }
}

/// Read a run directory. The adapter card is required; every other file is optional and a
/// missing or malformed one leaves its facts empty. `root` is the workspace holding the
/// frozen-baseline index that maps the base pin to a size.
pub fn read_run_facts(run_dir: &Path, root: &Path) -> Result<RunFacts, String> {
    let card_path = run_dir.join("adapter_card.json");
    let card = read_json(&card_path)
        .filter(Value::is_object)
        .ok_or_else(|| format!("cannot read the adapter card {}", card_path.display()))?;
    let record = read_json(&run_dir.join("train-record.json"));
    let summary = read_json(&run_dir.join("run_summary.json"));
    let manifest = read_json(&run_dir.join("training_manifest.json")).unwrap_or(Value::Null);
    let mut bad: Vec<String> = Vec::new();

    let summary_capped = summary.as_ref().and_then(|s| s.get("capped")?.as_bool());
    let status = match (&record, &summary) {
        (Some(r), _) => str_of(r, "status").unwrap_or_else(|| "missing".into()),
        (None, Some(_)) if summary_capped == Some(true) => "capped".into(),
        (None, Some(_)) => "trained".into(),
        (None, None) => "missing".into(),
    };
    let record_capped = status == "capped";
    if record.is_some() && matches!(status.as_str(), "trained" | "capped") {
        if let Some(sc) = summary_capped {
            if sc != record_capped {
                bad.push(format!(
                    "train-record.json says {status} but run_summary.json says capped is {sc}"
                ));
            }
        }
    }

    let run_id = summary
        .as_ref()
        .and_then(|s| str_of(s, "run_id"))
        .or_else(|| str_of(&manifest, "run_id"));
    let tele = run_id
        .as_deref()
        .and_then(|id| read_telemetry(&run_dir.join("telemetry.jsonl"), id));
    let tele_capped = tele.as_ref().and_then(|t| t.capped);
    if let (Some(tc), Some(sc)) = (tele_capped, summary_capped) {
        if tc != sc {
            bad.push(format!(
                "telemetry train_complete says capped is {tc} but run_summary.json says {sc}"
            ));
        }
    }

    let (base_pin, size) =
        resolve_pin_size(run_dir, root).map_or((None, None), |(p, s)| (Some(p), Some(s)));
    let argv: Vec<String> = manifest
        .get("launch_argv")
        .and_then(Value::as_array)
        .map(|a| {
            a.iter()
                .filter_map(|v| v.as_str().map(String::from))
                .collect()
        })
        .unwrap_or_default();
    let argv = parse_launch_argv(&argv);
    let rec = record.as_ref().unwrap_or(&Value::Null);
    let optimizer_steps = u64_of(rec, "optimizer_steps").or_else(|| {
        summary
            .as_ref()
            .and_then(|s| u64_of(s, "optimizer_step_count"))
    });

    let snap = ManifestSnapshot {
        lora_rank: u32_of(&card, "lora_rank").or_else(|| u32_of(&manifest, "rank")),
        lora_alpha: card
            .get("lora_alpha")
            .and_then(Value::as_f64)
            .or_else(|| manifest.get("alpha").and_then(Value::as_f64)),
        use_rslora: argv.use_rslora,
        lr: argv.lr,
        epochs: u32_of(&manifest, "epochs").or_else(|| u32_of(rec, "epochs")),
        seq_len: u32_of(&manifest, "seq_len").or_else(|| u32_of(rec, "seq_len")),
        grad_accum: u32_of(&manifest, "grad_accum"),
        steps: u64_of(rec, "optimizer_steps")
            .or_else(|| u64_of(&manifest, "candle_qlora_training_steps_executed")),
        max_runtime_secs: u64_of(rec, "max_runtime_secs").or(argv.max_runtime_secs),
        curriculum: argv.curriculum,
        corpus_hash: str_of(&card, "corpus_hash"),
        train_data_sha256: str_of(&card, "train_data_sha256"),
        base_revision: str_of(&card, "base_revision"),
        seed: u64_of(&manifest, "seed").or_else(|| u64_of(&card, "seed")),
    };
    if let (Some(c), Some(m)) = (snap.lora_rank, u32_of(&manifest, "rank")) {
        if c != m {
            bad.push(format!(
                "adapter card rank {c} differs from manifest rank {m}"
            ));
        }
    }
    if let (Some(c), Some(m)) = (
        snap.lora_alpha,
        manifest.get("alpha").and_then(Value::as_f64),
    ) {
        if (c - m).abs() > f64::EPSILON {
            bad.push(format!(
                "adapter card alpha {c} differs from manifest alpha {m}"
            ));
        }
    }

    let spokes_claimed = [&card, rec]
        .iter()
        .find_map(|v| v.get("spokes").and_then(Value::as_array))
        .map(|a| {
            a.iter()
                .filter_map(|s| s.as_str().map(String::from))
                .collect()
        })
        .unwrap_or_default();
    Ok(RunFacts {
        run_id,
        capped: record_capped || summary_capped == Some(true) || tele_capped == Some(true),
        consistent: bad.is_empty(),
        inconsistencies: bad,
        adapter_sha256: str_of(&card, "adapter_sha256"),
        spokes_claimed,
        base_pin,
        size,
        epochs_configured: snap.epochs,
        epoch_events: tele.as_ref().map(|t| t.epoch_events),
        optimizer_steps,
        planned_optimizer_steps: tele.as_ref().and_then(|t| t.planned_optimizer_steps),
        stats: read_stats(run_dir, summary.as_ref()),
        manifest: snap,
        status,
    })
}

/// The ledger kind a run implies, with a one-sentence reason. First match wins; no caller can
/// assert a kind.
pub fn derive_kind(facts: &RunFacts, ledger: &CellLedger) -> (Kind, String) {
    let incomplete = |why: String| (Kind::Incomplete, why);
    if matches!(facts.status.as_str(), "missing" | "not_trained") {
        return incomplete(format!(
            "the run's train record says {}, so it is logged and does not count",
            facts.status
        ));
    }
    if !facts.consistent {
        return incomplete(format!(
            "the run's own files contradict each other ({}), so it is logged and does not count",
            facts.inconsistencies.join("; ")
        ));
    }
    let Some(hash) = &facts.adapter_sha256 else {
        return incomplete("the adapter card has no adapter_sha256, so the run is bound to no weights and does not count".into());
    };
    if ledger
        .entries
        .iter()
        .any(|e| e.adapter_sha256.as_ref() == Some(hash))
    {
        return (
            Kind::Regate,
            "this adapter is already in the ledger, so this is a re-gate: logged, not counted"
                .into(),
        );
    }
    if facts.capped {
        let steps = match (facts.optimizer_steps, facts.planned_optimizer_steps) {
            (Some(d), Some(p)) => format!(" after {d} of {p} planned optimizer steps"),
            _ => String::new(),
        };
        return (
            Kind::Capped,
            format!(
                "the run was capped by its runtime limit{steps}, so it is logged and does not count"
            ),
        );
    }
    (
        Kind::Trained,
        "the run finished without a cap and its files agree".into(),
    )
}

/// Reference a gate receipt for a run. The receipt must name the same adapter hash and spoke,
/// carry a known verdict and live under `root`; the ledger only ever holds the relative path.
pub fn read_receipt_ref(
    receipt: &Path,
    root: &Path,
    adapter_sha256: &str,
    spoke: &str,
) -> Result<ReceiptRef, String> {
    let shown = receipt.display();
    let doc: Value = serde_json::from_str(
        &vox_bounded_fs::read_utf8_path_capped(receipt)
            .map_err(|e| format!("cannot read receipt {shown}: {e:#}"))?,
    )
    .map_err(|e| format!("receipt {shown} is not valid JSON: {e}"))?;
    let got_spoke = str_of(&doc, "spoke").unwrap_or_default();
    if got_spoke != spoke {
        return Err(format!(
            "receipt {shown} is for spoke {got_spoke:?}, not {spoke:?}"
        ));
    }
    let got_hash = doc
        .get("inputs")
        .and_then(|i| str_of(i, "adapter_sha256"))
        .unwrap_or_default();
    if got_hash != adapter_sha256 {
        return Err(format!(
            "receipt {shown} is bound to adapter {got_hash:?} but the run's adapter is {adapter_sha256}"
        ));
    }
    let verdict = str_of(&doc, "verdict").unwrap_or_default();
    if !matches!(verdict.as_str(), "pass" | "fail" | "inconclusive") {
        return Err(format!(
            "receipt {shown} has verdict {verdict:?}, not pass, fail or inconclusive"
        ));
    }
    let abs = std::path::absolute(receipt).map_err(|e| format!("{shown}: {e}"))?;
    let rel = abs
        .strip_prefix(std::path::absolute(root).map_err(|e| e.to_string())?)
        .map_err(|_| format!("receipt {shown} is outside the workspace; the ledger holds only workspace-relative paths"))?;
    let mut parts = Vec::new();
    for c in rel.components() {
        match c {
            Component::Normal(p) => parts.push(p.to_str().ok_or("receipt path is not UTF-8")?),
            _ => return Err(format!("receipt {shown} has a non-plain path component")),
        }
    }
    Ok(ReceiptRef {
        file: parts.join("/"),
        blake3: frozen_baselines::file_blake3(receipt)?,
        verdict,
    })
}

#[cfg(test)]
#[path = "attempt_run_tests.rs"]
mod tests;
