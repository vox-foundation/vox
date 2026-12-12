//! Facts about one finished training run, read from its own files, and the ledger kind they
//! imply (D-663-3, D-663-16). Nothing here takes a kind, a size or a verdict from a caller:
//! the run directory is untrusted JSON, parsed leniently and never allowed to panic.

use std::path::{Component, Path};

use serde_json::Value;

use crate::mens::attempt_ledger::{CellLedger, Kind, ManifestSnapshot, ReceiptRef};
use crate::mens::attempt_rules::{is_hex_digest, is_safe_id};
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

/// Flags only the real trainer CLI takes; with the `train` subcommand they mark an argv as a
/// trainer command line.
const TRAINER_FLAGS: [&str; 7] = [
    "--lr",
    "--alpha",
    "--rank",
    "--data-dir",
    "--max-runtime-secs",
    "--curriculum",
    "--no-curriculum",
];

fn looks_like_trainer(argv: &[String]) -> bool {
    argv.iter()
        .any(|a| a == "train" || TRAINER_FLAGS.contains(&split_flag(a).0))
}

/// Read lr, rsLoRA, runtime cap and curriculum from a training command line (flag then value,
/// or `--flag=value`). Every fact is `None` unless the argv says it explicitly, with one
/// exception: `--use-rslora` is a bare bool in the real trainer CLI, so when the argv is
/// recognisably a trainer command (the `train` subcommand or a trainer flag) and never names
/// the flag, rsLoRA was off (`Some(false)`). An empty or unrecognisable argv stays `None`.
/// Curriculum comes from the profile when no flag is given.
pub fn parse_launch_argv(argv: &[String]) -> ArgvFacts {
    parse_launch_argv_checked(argv).0
}

/// [`parse_launch_argv`] plus one sentence per malformed flag. A value flag never consumes a
/// following `--token` as its value; it stays `None` and is reported.
pub fn parse_launch_argv_checked(argv: &[String]) -> (ArgvFacts, Vec<String>) {
    let mut out = ArgvFacts::default();
    let mut problems = Vec::new();
    let mut i = 0;
    let mut rslora_named = false;
    while i < argv.len() {
        let (flag, inline) = split_flag(&argv[i]);
        rslora_named |= matches!(flag, "--use-rslora" | "--no-use-rslora");
        let is_value_flag = matches!(flag, "--lr" | "--max-runtime-secs");
        let value = if !is_value_flag && !matches!(flag, "--use-rslora") {
            None
        } else if let Some(v) = inline {
            Some(v)
        } else if is_value_flag {
            match argv.get(i + 1).map(String::as_str) {
                Some(next) if !next.starts_with("--") => {
                    i += 1;
                    Some(next)
                }
                _ => {
                    problems.push(format!("launch_argv flag {flag} has no value"));
                    None
                }
            }
        } else {
            None
        };
        let bad = |problems: &mut Vec<String>| {
            problems.push(format!("launch_argv flag {flag} has an unreadable value"))
        };
        match (flag, value) {
            ("--use-rslora", None) => out.use_rslora = Some(true),
            ("--use-rslora", Some(v)) => match v.parse() {
                Ok(b) => out.use_rslora = Some(b),
                Err(_) => bad(&mut problems),
            },
            ("--no-use-rslora", _) => out.use_rslora = Some(false),
            ("--curriculum", _) => out.curriculum = Some(true),
            ("--no-curriculum", _) => out.curriculum = Some(false),
            ("--lr", Some(v)) => match v.parse() {
                Ok(x) => out.lr = Some(x),
                Err(_) => bad(&mut problems),
            },
            ("--max-runtime-secs", Some(v)) => match v.parse() {
                Ok(x) => out.max_runtime_secs = Some(x),
                Err(_) => bad(&mut problems),
            },
            _ => {}
        }
        i += 1;
    }
    if !rslora_named && looks_like_trainer(argv) {
        out.use_rslora = Some(false);
    }
    (out, problems)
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
    /// Number of `train_complete` events of any run.
    completes: usize,
    epoch_events: u32,
    planned_optimizer_steps: Option<u64>,
}

/// Events of the run `run_id`: the last matching `train_complete`, and the `epoch_complete`
/// events between the matching `train_start` and the next one. With no run id nothing matches.
/// An unreadable file or a line that is not JSON is an error: it is missing evidence, not
/// agreement.
fn read_telemetry(path: &Path, run_id: Option<&str>) -> Result<Telemetry, String> {
    let text = vox_bounded_fs::read_utf8_path_capped(path)
        .map_err(|e| format!("telemetry.jsonl cannot be read ({e:#})"))?;
    let mut t = Telemetry {
        capped: None,
        completes: 0,
        epoch_events: 0,
        planned_optimizer_steps: None,
    };
    let mut in_run = false;
    for line in text.lines().filter(|l| !l.trim().is_empty()) {
        let ev = serde_json::from_str::<Value>(line)
            .map_err(|_| "telemetry.jsonl has a line that is not valid JSON".to_string())?;
        let payload = ev.get("payload").unwrap_or(&Value::Null);
        let mine = run_id.is_some() && str_of(payload, "run_id").as_deref() == run_id;
        match ev.get("event").and_then(Value::as_str) {
            Some("train_start") => {
                in_run = mine;
                if mine {
                    t.epoch_events = 0;
                    t.planned_optimizer_steps = u64_of(payload, "planned_optimizer_steps_total");
                }
            }
            Some("epoch_complete") if in_run => t.epoch_events += 1,
            Some("train_complete") => {
                t.completes += 1;
                if mine {
                    t.capped = payload.get("capped").and_then(Value::as_bool);
                }
            }
            _ => {}
        }
    }
    Ok(t)
}

/// Parse an optional file; a file that exists but is not JSON is recorded as an inconsistency.
fn read_optional(path: &Path, bad: &mut Vec<String>) -> Option<Value> {
    let v = read_json(path);
    if v.is_none() && path.exists() {
        bad.push(format!(
            "{} exists but cannot be parsed",
            path.file_name()
                .map_or_else(String::new, |n| n.to_string_lossy().into_owned())
        ));
    }
    v
}

fn read_stats(stats: Option<Value>, summary: Option<&Value>) -> StatsFacts {
    let s = stats.unwrap_or(Value::Null);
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
    let mut bad: Vec<String> = Vec::new();
    let record = read_optional(&run_dir.join("train-record.json"), &mut bad);
    let summary = read_optional(&run_dir.join("run_summary.json"), &mut bad);
    let manifest =
        read_optional(&run_dir.join("training_manifest.json"), &mut bad).unwrap_or(Value::Null);
    let stats_doc = read_optional(&run_dir.join("training_skip_stats.json"), &mut bad);
    let summary_capped = summary.as_ref().and_then(|s| s.get("capped")?.as_bool());

    let run_id = summary
        .as_ref()
        .and_then(|s| str_of(s, "run_id"))
        .or_else(|| str_of(&manifest, "run_id"));
    let tele_path = run_dir.join("telemetry.jsonl");
    let tele = if tele_path.exists() {
        match read_telemetry(&tele_path, run_id.as_deref()) {
            Ok(t) => Some(t),
            Err(e) => {
                bad.push(e);
                None
            }
        }
    } else {
        None
    };
    if let Some(t) = &tele {
        match &run_id {
            None => bad.push(
                "telemetry.jsonl exists but no run id could be read from run_summary.json or the manifest"
                    .into(),
            ),
            Some(id) if t.completes > 0 && t.capped.is_none() => bad.push(format!(
                "telemetry.jsonl has train_complete events but none for run {id} that says whether it was capped"
            )),
            Some(_) => {}
        }
    }
    let tele_capped = tele.as_ref().and_then(|t| t.capped);
    if let (Some(tc), Some(sc)) = (tele_capped, summary_capped) {
        if tc != sc {
            bad.push(format!(
                "telemetry train_complete says capped is {tc} but run_summary.json says {sc}"
            ));
        }
    }

    // Without a train record the status is `missing` unless the summary says capped is false
    // AND the matching telemetry train_complete independently says the run finished.
    let status = match (&record, &summary) {
        // Exact string, not trimmed: " trained" is not "trained".
        (Some(r), _) => r
            .get("status")
            .and_then(Value::as_str)
            .map_or_else(|| "missing".into(), String::from),
        (None, Some(_)) if summary_capped == Some(false) && tele_capped == Some(false) => {
            "trained".into()
        }
        _ => "missing".into(),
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
    let (argv, argv_problems) = parse_launch_argv_checked(&argv);
    bad.extend(argv_problems);
    let rec = record.as_ref().unwrap_or(&Value::Null);
    let optimizer_steps = u64_of(rec, "optimizer_steps").or_else(|| {
        summary
            .as_ref()
            .and_then(|s| u64_of(s, "optimizer_step_count"))
    });

    let mut snap = ManifestSnapshot {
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

    // Strings that end up in a tracked ledger file: anything that is not a plain identifier or
    // digest is dropped and reported, never stored (run files are untrusted input).
    let mut stats = read_stats(stats_doc, summary.as_ref());
    let mut keep = |name: &str, v: &mut Option<String>, ok: fn(&str) -> bool| {
        if v.as_deref().is_some_and(|s| !ok(s)) {
            bad.push(format!(
                "{name} is not a plain identifier or digest, so it is not recorded"
            ));
            *v = None;
        }
    };
    let mut run_id = run_id;
    let mut adapter_sha256 = str_of(&card, "adapter_sha256");
    keep("run_id", &mut run_id, is_safe_id);
    keep("adapter_sha256", &mut adapter_sha256, is_hex_digest);
    keep("corpus_hash", &mut snap.corpus_hash, is_hex_digest);
    keep(
        "train_data_sha256",
        &mut snap.train_data_sha256,
        is_hex_digest,
    );
    keep("base_revision", &mut snap.base_revision, is_safe_id);
    keep("training_skip_stats schema", &mut stats.schema, is_safe_id);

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
        adapter_sha256,
        spokes_claimed,
        base_pin,
        size,
        epochs_configured: snap.epochs,
        epoch_events: tele.as_ref().map(|t| t.epoch_events),
        optimizer_steps,
        planned_optimizer_steps: tele.as_ref().and_then(|t| t.planned_optimizer_steps),
        stats,
        manifest: snap,
        status,
    })
}

/// The ledger kind a run implies, with a one-sentence reason. First match wins; no caller can
/// assert a kind.
pub fn derive_kind(facts: &RunFacts, ledger: &CellLedger) -> (Kind, String) {
    let incomplete = |why: String| (Kind::Incomplete, why);
    let known_adapter = |hash: &String| {
        ledger
            .entries
            .iter()
            .any(|e| e.adapter_sha256.as_ref() == Some(hash))
    };
    // A capped signal from any source decides the cap question: a damaged, missing or
    // contradicting sibling file can turn a run into one that does not count, but it can never
    // hide the cap. Capped and incomplete both log without counting.
    if facts.capped {
        if facts.adapter_sha256.as_ref().is_some_and(known_adapter) {
            return (
                Kind::Regate,
                "this adapter is already in the ledger, so this is a re-gate: logged, not counted"
                    .into(),
            );
        }
        let steps = match (facts.optimizer_steps, facts.planned_optimizer_steps) {
            (Some(d), Some(p)) => format!(" after {d} of {p} planned optimizer steps"),
            _ => String::new(),
        };
        let flaws = if facts.consistent {
            String::new()
        } else {
            format!(
                "; its files also disagree ({}), which does not hide the cap",
                facts.inconsistencies.join("; ")
            )
        };
        return (
            Kind::Capped,
            format!(
                "the run was capped by its runtime limit{steps}{flaws}, so it is logged and does not count"
            ),
        );
    }
    // Allowlist: only these two exact strings can ever reach Trained or Capped.
    if !matches!(facts.status.as_str(), "trained" | "capped") {
        return incomplete(format!(
            "the run's status is {:?}, not trained or capped, so it is logged and does not count",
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
    if known_adapter(hash) {
        return (
            Kind::Regate,
            "this adapter is already in the ledger, so this is a re-gate: logged, not counted"
                .into(),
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
    // Canonicalize first and read that exact path once: the stored name, the digest and the
    // checked fields all come from one resolved file and one in-memory buffer.
    let canon = receipt
        .canonicalize()
        .map_err(|e| format!("cannot resolve receipt {shown}: {e}"))?;
    let canon_root = root
        .canonicalize()
        .map_err(|e| format!("cannot resolve workspace root {}: {e}", root.display()))?;
    let rel = canon.strip_prefix(&canon_root).map_err(|_| {
        format!("receipt {shown} is outside the workspace; the ledger holds only workspace-relative paths")
    })?;
    let mut parts = Vec::new();
    for c in rel.components() {
        match c {
            Component::Normal(p) => parts.push(p.to_str().ok_or("receipt path is not UTF-8")?),
            _ => return Err(format!("receipt {shown} has a non-plain path component")),
        }
    }
    let text = vox_bounded_fs::read_utf8_path_capped(&canon)
        .map_err(|e| format!("cannot read receipt {shown}: {e:#}"))?;
    let blake3 = frozen_baselines::blake3_hex(text.as_bytes());
    let doc: Value = serde_json::from_str(&text)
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
    Ok(ReceiptRef {
        file: parts.join("/"),
        blake3,
        verdict,
    })
}

#[cfg(test)]
#[path = "attempt_run_tests.rs"]
mod tests;
