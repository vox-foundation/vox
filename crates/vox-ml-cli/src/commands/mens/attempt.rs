//! `vox mens attempt record|status`: the per-cell training-attempt ledger (D-663-1).
//!
//! `record` turns one finished run directory into one ledger entry. The kind, receipt reference,
//! manifest snapshot and preflight all come from the run's own files; there is deliberately no
//! flag that sets the kind (D-663-16). The ledger is only ever written through
//! `attempt_ledger::append`, which applies the refusal rules first. File IO only, no GPU.

use std::path::{Path, PathBuf};

use anyhow::{Context, Result, anyhow, bail};
use serde::Serialize;
use serde_json::{Value, json};
use vox_populi::mens::attempt_ledger::{
    self as ledger, AppendError, CellLedger, Diagnosis, DiagnosisClass, Entry, Evidence,
    EvidenceStatus, Kind, ReceiptRef,
};
use vox_populi::mens::attempt_preflight::{
    merge_post_run, post_run_preflight, sibling_scales, summary_line,
};
use vox_populi::mens::attempt_rules::{CellSummary, cell_summary, check_new_attempt};
use vox_populi::mens::attempt_run::{
    derive_kind, read_receipt_ref, read_run_facts, resolve_pin_size,
};
use vox_populi::mens::frozen_baselines;
use vox_populi::mens::tensor::domain_profiles::DomainProfilesFile;

pub const STATUS_SCHEMA: &str = "vox_mens_attempt_status_v1";

#[derive(Debug, clap::Args)]
pub struct AttemptArgs {
    #[command(subcommand)]
    pub cmd: AttemptCmd,
}

#[derive(Debug, clap::Subcommand)]
pub enum AttemptCmd {
    /// Record one finished run as one ledger entry (kind derived from the run's files).
    Record(RecordArgs),
    /// Print counted attempts, logged entries and the active diagnosis per cell.
    Status(StatusArgs),
}

#[derive(Debug, Clone, Copy, clap::ValueEnum)]
pub enum DiagnosisArg {
    GateBookkeeping,
    Data,
    Hyperparameters,
    CapacityLimit,
}

impl From<DiagnosisArg> for DiagnosisClass {
    fn from(d: DiagnosisArg) -> Self {
        match d {
            DiagnosisArg::GateBookkeeping => Self::GateBookkeeping,
            DiagnosisArg::Data => Self::Data,
            DiagnosisArg::Hyperparameters => Self::Hyperparameters,
            DiagnosisArg::CapacityLimit => Self::CapacityLimit,
        }
    }
}

#[derive(Debug, Clone, clap::Args)]
pub struct RecordArgs {
    /// The finished run directory (required unless `--amend`).
    #[arg(long)]
    pub run_dir: Option<PathBuf>,
    /// The spoke being recorded.
    #[arg(long)]
    pub spoke: String,
    /// Cross-check against the size derived from the run's base pin; required with `--amend`.
    #[arg(long)]
    pub size: Option<String>,
    /// A gate receipt (default `<run-dir>/gate_receipt.<spoke>.json`).
    #[arg(long)]
    pub receipt: Option<PathBuf>,
    /// The diagnosis class of this attempt.
    #[arg(long, value_enum)]
    pub diagnosis: Option<DiagnosisArg>,
    /// A manifest field the diagnosis blames (repeatable).
    #[arg(long = "cause-field")]
    pub cause_field: Vec<String>,
    /// The diagnosis summary sentence.
    #[arg(long)]
    pub evidence: Option<String>,
    /// `field:status:text` with status verified, confounded or unverified (repeatable).
    #[arg(long)]
    pub observe: Vec<String>,
    /// Append a `diagnosis_update` to attempt `<seq>` instead of recording a run.
    #[arg(long)]
    pub amend: Option<u32>,
    /// Evaluate and print without writing.
    #[arg(long, default_value_t = false)]
    pub dry_run: bool,
    /// Also merge the post-run preflight into the run's `training-preflight.json`.
    #[arg(long, default_value_t = false)]
    pub write_preflight: bool,
}

#[derive(Debug, clap::Args)]
pub struct StatusArgs {
    /// Only this spoke (default: every spoke with an eval_gate).
    #[arg(long)]
    pub spoke: Option<String>,
    /// Print an object with `schema` and one row per cell.
    #[arg(long, default_value_t = false)]
    pub json: bool,
}

pub struct Outcome {
    pub text: String,
    pub accepted: bool,
}

fn snake<T: Serialize>(v: &T) -> String {
    serde_json::to_value(v)
        .ok()
        .and_then(|v| v.as_str().map(String::from))
        .unwrap_or_default()
}

/// A home-directory prefix or a drive-letter path in free text (tracked files carry no machine paths).
fn has_machine_path(s: &str) -> bool {
    let home = ["Users", "home"]
        .iter()
        .any(|seg| s.contains(&format!("/{seg}/")));
    let b = s.as_bytes();
    let drive = (1..b.len().saturating_sub(1)).any(|i| {
        b[i] == b':'
            && matches!(b[i + 1], b'/' | b'\\')
            && b[i - 1].is_ascii_alphabetic()
            && (i == 1 || !b[i - 2].is_ascii_alphanumeric())
    });
    home || drive
}

fn check_free_text(flag: &str, text: &str) -> Result<()> {
    if has_machine_path(text) {
        bail!(
            "{flag} contains an absolute home-directory or drive-letter path; tracked ledger \
             files carry no machine paths, so remove the path and retry"
        );
    }
    Ok(())
}

fn parse_observation(item: &str) -> Result<Evidence> {
    check_free_text("--observe", item)?;
    let form = || {
        anyhow!(
            "--observe {item:?} must look like field:status:text, with status verified, \
             confounded or unverified"
        )
    };
    let mut parts = item.splitn(3, ':');
    let (Some(field), Some(status), Some(text)) = (parts.next(), parts.next(), parts.next()) else {
        return Err(form());
    };
    let status = match status {
        "verified" => EvidenceStatus::Verified,
        "confounded" => EvidenceStatus::Confounded,
        "unverified" => EvidenceStatus::Unverified,
        _ => return Err(form()),
    };
    if field.trim().is_empty() || text.trim().is_empty() {
        return Err(form());
    }
    Ok(Evidence {
        field: field.into(),
        status,
        text: text.into(),
    })
}

fn build_diagnosis(args: &RecordArgs, observations: &[Evidence]) -> Result<Option<Diagnosis>> {
    let Some(arg) = args.diagnosis else {
        if !args.cause_field.is_empty() || args.evidence.is_some() {
            bail!("--cause-field and --evidence describe a diagnosis: add --diagnosis <class>");
        }
        return Ok(None);
    };
    let class = DiagnosisClass::from(arg);
    let summary = args.evidence.clone().unwrap_or_default();
    // capacity_limit with no summary is a rule refusal, not an input error.
    if summary.trim().is_empty() && class != DiagnosisClass::CapacityLimit {
        bail!("--diagnosis needs --evidence <one-sentence summary of why>");
    }
    Ok(Some(Diagnosis {
        class,
        cause_fields: args.cause_field.clone(),
        summary,
        evidence: observations
            .iter()
            .filter(|o| args.cause_field.contains(&o.field))
            .cloned()
            .collect(),
    }))
}

fn new_entry(kind: Kind) -> Entry {
    Entry {
        seq: 0,
        prev_blake3: String::new(),
        kind,
        run_id: None,
        adapter_sha256: None,
        receipt: None,
        manifest: None,
        preflight: None,
        diagnosis: None,
        observations: Vec::new(),
        target_seq: None,
    }
}

fn resolve_receipt(
    args: &RecordArgs,
    run_dir: &Path,
    root: &Path,
    adapter: Option<&str>,
) -> Result<Option<ReceiptRef>> {
    let path = args
        .receipt
        .clone()
        .unwrap_or_else(|| run_dir.join(format!("gate_receipt.{}.json", args.spoke)));
    // An explicit receipt that fails is an error; a missing default one just means no receipt.
    if args.receipt.is_none() && !path.exists() {
        return Ok(None);
    }
    let adapter =
        adapter.context("the run's adapter card has no adapter_sha256 to bind a receipt to")?;
    read_receipt_ref(&path, root, adapter, &args.spoke)
        .map(Some)
        .map_err(|e| anyhow!(e))
}

/// What a record or amend would append, with the report lines that explain it.
struct Draft {
    size: String,
    entry: Entry,
    head: Vec<String>,
    run: Option<(PathBuf, vox_populi::mens::attempt_ledger::PreflightSnapshot)>,
}

fn draft_run(
    args: &RecordArgs,
    root: &Path,
    obs: Vec<Evidence>,
    dx: Option<Diagnosis>,
) -> Result<Draft> {
    let run_dir = args.run_dir.as_deref().context(
        "record needs --run-dir <finished run directory>, or --amend <seq> --size <size> to \
         diagnose an earlier attempt",
    )?;
    let facts = read_run_facts(run_dir, root).map_err(|e| anyhow!(e))?;
    let Some(size) = facts.size.clone() else {
        bail!(resolve_pin_size(run_dir, root)
            .err()
            .unwrap_or_else(|| "the run's base pin does not name a frozen-baseline size".into()));
    };
    if let Some(want) = args.size.as_ref().filter(|w| **w != size) {
        bail!(
            "--size {want} does not match size {size}, derived from the run's base pin {}",
            facts.base_pin.as_deref().unwrap_or("(unknown)")
        );
    }
    // Loading first lets the path allow-list reject a spoke or size that has no ledger.
    let cell = ledger::load_cell(root, &args.spoke, &size).map_err(|e| anyhow!(e))?;
    if !facts.spokes_claimed.is_empty() && !facts.spokes_claimed.contains(&args.spoke) {
        bail!(
            "the run's adapter card claims spoke(s) {} but --spoke is {}",
            facts.spokes_claimed.join(", "),
            args.spoke
        );
    }
    let (kind, why) = derive_kind(&facts, &cell);
    let receipt = resolve_receipt(args, run_dir, root, facts.adapter_sha256.as_deref())?;
    let preflight = post_run_preflight(&facts, &sibling_scales(root, &args.spoke, &size));
    let head = vec![
        format!("kind: {}  ({why})", snake(&kind)),
        format!("preflight: {}", summary_line(&preflight)),
        receipt.as_ref().map_or_else(
            || "receipt: none".to_string(),
            |r| format!("receipt: {} ({})", r.file, r.verdict),
        ),
    ];
    let mut entry = new_entry(kind);
    entry.run_id = facts.run_id;
    entry.adapter_sha256 = facts.adapter_sha256;
    entry.receipt = receipt;
    entry.manifest = Some(facts.manifest);
    entry.preflight = Some(preflight.clone());
    entry.diagnosis = dx;
    entry.observations = obs;
    Ok(Draft {
        size,
        entry,
        head,
        run: Some((run_dir.to_path_buf(), preflight)),
    })
}

fn draft_amend(
    args: &RecordArgs,
    seq: u32,
    obs: Vec<Evidence>,
    dx: Option<Diagnosis>,
) -> Result<Draft> {
    if args.run_dir.is_some() || args.receipt.is_some() || args.write_preflight {
        bail!("--amend records no run: drop --run-dir, --receipt and --write-preflight");
    }
    let size = args
        .size
        .clone()
        .context("--amend needs --size <size> to name the cell")?;
    let dx = dx.context("--amend needs --diagnosis <class> and --evidence <summary>")?;
    let mut entry = new_entry(Kind::DiagnosisUpdate);
    entry.target_seq = Some(seq);
    entry.diagnosis = Some(dx);
    entry.observations = obs;
    Ok(Draft {
        size,
        entry,
        head: vec![format!("amend: diagnosis_update for attempt {seq}")],
        run: None,
    })
}

fn cell_status_line(cell: &Result<CellLedger, String>) -> String {
    match cell {
        Ok(c) => cell_line(
            &c.spoke,
            &c.size,
            c.entries.is_empty(),
            &Ok(cell_summary(c)),
        ),
        Err(e) => format!("cell ledger UNREADABLE: {e}"),
    }
}

fn cell_line(spoke: &str, size: &str, empty: bool, s: &Result<CellSummary, String>) -> String {
    let s = match s {
        Err(e) => return format!("{spoke} {size}  UNREADABLE: {e}"),
        Ok(s) if empty => return format!("{spoke} {size}  0/{}  no ledger", s.cap),
        Ok(s) => s,
    };
    let mut line = format!(
        "{spoke} {size}  {}/{} counted, {} logged",
        s.counted, s.cap, s.logged
    );
    if s.ended {
        line.push_str("  ENDED: capacity limit");
    }
    if s.exhausted {
        line.push_str(&format!("  EXHAUSTED: {}/{}", s.counted, s.cap));
    }
    if let Some(d) = &s.diagnosis {
        let fields = if d.cause_fields.is_empty() {
            String::new()
        } else {
            format!(" ({})", d.cause_fields.join(", "))
        };
        line.push_str(&format!("  diagnosis: {}{fields}", snake(&d.class)));
    }
    line
}

/// Record (or, with `--amend`, diagnose) one attempt. `accepted: false` means a rule refused it
/// and nothing was written; a hard input error is `Err`.
pub fn record_output(args: &RecordArgs, root: &Path) -> Result<Outcome> {
    if let Some(e) = &args.evidence {
        check_free_text("--evidence", e)?;
    }
    let obs = args
        .observe
        .iter()
        .map(|o| parse_observation(o))
        .collect::<Result<Vec<_>>>()?;
    let dx = build_diagnosis(args, &obs)?;
    let draft = match args.amend {
        Some(seq) => draft_amend(args, seq, obs, dx)?,
        None => draft_run(args, root, obs, dx)?,
    };
    let Draft {
        size,
        entry,
        mut head,
        run,
    } = draft;
    let spoke = &args.spoke;
    let accepted = if args.dry_run {
        let cell = ledger::load_cell(root, spoke, &size).map_err(|e| anyhow!(e))?;
        let mut probe = entry;
        probe.seq = cell.entries.len() as u32 + 1;
        let verdict = check_new_attempt(&cell, &probe);
        head.push(match &verdict {
            Ok(()) => "would record (dry run, nothing written)".into(),
            Err(r) => format!("would refuse: {r} (dry run, nothing written)"),
        });
        verdict.is_ok()
    } else {
        match ledger::append(root, spoke, &size, entry) {
            Ok(e) => {
                head.push(format!(
                    "recorded as attempt seq {} of {spoke} {size}",
                    e.seq
                ));
                if let (true, Some((dir, pre))) = (args.write_preflight, &run) {
                    if let Err(why) = merge_post_run(dir, pre) {
                        head.push(format!(
                            "entry recorded, but training-preflight.json was not updated: {why}"
                        ));
                    }
                }
                true
            }
            Err(r @ AppendError::Refused(_)) => {
                head.push(format!("REFUSED, nothing written: {r}"));
                false
            }
            Err(f) => bail!("{f}"),
        }
    };
    head.push(cell_status_line(&ledger::load_cell(root, spoke, &size)));
    Ok(Outcome {
        text: head.join("\n") + "\n",
        accepted,
    })
}

struct Row {
    spoke: String,
    size: String,
    empty: bool,
    summary: Result<CellSummary, String>,
}

fn row_json(r: &Row) -> Value {
    let (spoke, size) = (&r.spoke, &r.size);
    match &r.summary {
        Err(e) => json!({"spoke": spoke, "size": size, "unreadable": e, "counted": null,
            "cap": null, "logged": null, "ended": null, "exhausted": null, "diagnosis": null,
            "latest_kind": null, "latest_receipt": null}),
        Ok(s) => json!({"spoke": spoke, "size": size, "unreadable": null, "counted": s.counted,
            "cap": s.cap, "logged": s.logged, "ended": s.ended, "exhausted": s.exhausted,
            "diagnosis": s.diagnosis.as_ref().map(|d| json!({"class": snake(&d.class),
                "cause_fields": d.cause_fields, "anchor_seq": d.anchor_seq, "summary": d.summary})),
            "latest_kind": s.latest_kind.map(|k| snake(&k)),
            "latest_receipt": s.latest_receipt}),
    }
}

/// Every requested spoke crossed with every frozen size (smallest first), one line or row each.
pub fn status_output(args: &StatusArgs, root: &Path) -> Result<Outcome> {
    let profiles = DomainProfilesFile::load(Some(root)).map_err(|e| anyhow!("{e:#}"))?;
    let gated: Vec<String> = profiles
        .profiles
        .iter()
        .filter(|(_, p)| p.eval_gate.is_some())
        .map(|(n, _)| n.clone())
        .collect();
    let spokes = match &args.spoke {
        Some(s) if gated.contains(s) => vec![s.clone()],
        Some(s) => bail!(
            "spoke {s:?} has no eval_gate; spokes that do: {}",
            gated.join(", ")
        ),
        None => gated,
    };
    let index = frozen_baselines::load_index(root).map_err(|e| anyhow!(e))?;
    let mut sizes: Vec<String> = index.entries.values().map(|e| e.size.clone()).collect();
    let key = |s: &str| {
        s.trim_end_matches(['B', 'b'])
            .parse::<f64>()
            .unwrap_or(f64::MAX)
    };
    sizes.sort_by(|a, b| key(a).total_cmp(&key(b)));
    sizes.dedup();
    let mut rows = Vec::new();
    for spoke in &spokes {
        for size in &sizes {
            let cell = ledger::load_cell(root, spoke, size);
            rows.push(Row {
                spoke: spoke.clone(),
                size: size.clone(),
                empty: cell.as_ref().is_ok_and(|c| c.entries.is_empty()),
                summary: cell.map(|c| cell_summary(&c)),
            });
        }
    }
    let accepted = rows.iter().all(|r| r.summary.is_ok());
    let text = if args.json {
        let doc = json!({"schema": STATUS_SCHEMA, "cells": rows.iter().map(row_json).collect::<Vec<_>>()});
        serde_json::to_string_pretty(&doc)? + "\n"
    } else {
        rows.iter()
            .map(|r| cell_line(&r.spoke, &r.size, r.empty, &r.summary) + "\n")
            .collect()
    };
    Ok(Outcome { text, accepted })
}

/// Exit code 0 when accepted, 1 when a rule refused or a ledger is unreadable.
pub fn run(args: AttemptArgs) -> Result<i32> {
    let root = vox_corpus::training::contract::find_workspace_root()
        .context("attempt needs the vox workspace root")?;
    let outcome = match &args.cmd {
        AttemptCmd::Record(a) => record_output(a, &root)?,
        AttemptCmd::Status(a) => status_output(a, &root)?,
    };
    print!("{}", outcome.text);
    Ok(i32::from(!outcome.accepted))
}

#[cfg(test)]
#[path = "attempt_tests.rs"]
mod tests;
