//! The spoke x size scorecard: one honest row per cell of the three gated spokes by the five
//! frozen sizes, built from the attempt ledger and the gate receipts.
//!
//! The verdict is never stored and never read from the ledger. For a cell with entries it is the
//! state `gate_flag` recomputes from the directory of the cell's latest receipt, so a stale
//! receipt reads `needs_re_gate` and a receipt file that no longer matches the digest the ledger
//! recorded reads `unknown`. A cell with no ledger entry is `not_trained`; entries with no receipt
//! are `no_receipt`. Neither is ever a pass. A broken ledger breaks only its own cell (`unknown`,
//! with the reason); every cell yields exactly one row.
//!
//! A `passed` verdict can still be provisional: if the gated adapter came from a capped,
//! incomplete or re-gate entry, or the cell is ended by a capacity limit, the row carries
//! `provisional` and the UI must not show a plain pass.

use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::{Component, Path};

use serde::Serialize;

use crate::mens::attempt_ledger::{CellLedger, Kind, load_cell};
use crate::mens::attempt_rules::cell_summary;
use crate::mens::frozen_baselines::{file_blake3, load_index};
use crate::mens::gate_flag::{GateFlag, gate_flag};
use crate::mens::tensor::domain_profiles::DomainProfilesFile;

pub const SCHEMA: &str = "vox_mens_cell_scorecard_v1";

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Attempts {
    pub counted: usize,
    pub cap: usize,
    pub logged: usize,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct DiagnosisView {
    pub class: String,
    pub cause_fields: Vec<String>,
    pub summary: String,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct CellRow {
    pub spoke: String,
    pub size: String,
    /// `not_trained`, `no_receipt`, `passed`, `failed`, `inconclusive`, `needs_re_gate`, `unknown`.
    /// The recomputed gate state; see `provisional` for a pass that is not a plain pass.
    pub verdict: String,
    /// Why the verdict is `unknown` or `no_receipt`; gate verdicts carry theirs in `gate_flag`.
    pub reason: Option<String>,
    pub attempts: Option<Attempts>,
    pub ended: bool,
    pub exhausted: bool,
    pub diagnosis: Option<DiagnosisView>,
    pub latest_kind: Option<String>,
    /// Set only when `verdict` is `passed` but the pass does not come from a complete counted
    /// run: `capped`, `incomplete`, `regate`, `unverified` (the run that produced the gated
    /// adapter was not a counted attempt) or `ended` (a capacity limit closed the cell). A
    /// provisional pass must never render as a plain pass.
    pub provisional: Option<String>,
    pub gate_flag: Option<GateFlag>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct CellScorecard {
    pub schema: String,
    pub spokes: Vec<String>,
    pub sizes: Vec<String>,
    pub rows: Vec<CellRow>,
}

/// The scorecard of one workspace whose ledgers, gate policy and frozen baselines share a root.
pub fn cell_scorecard(root: &Path) -> Result<CellScorecard, String> {
    cell_scorecard_with(root, root)
}

/// `ledger_root` holds the ledgers and the receipts they name; `gate_root` holds the gate policy,
/// domain profiles and frozen baselines.
pub fn cell_scorecard_with(ledger_root: &Path, gate_root: &Path) -> Result<CellScorecard, String> {
    let profiles = DomainProfilesFile::load(Some(gate_root)).map_err(|e| format!("{e:#}"))?;
    let mut spokes: Vec<String> = profiles
        .profiles
        .iter()
        .filter(|(_, p)| p.eval_gate.as_deref().is_some_and(|g| !g.is_empty()))
        .map(|(name, _)| name.clone())
        .collect();
    spokes.sort();
    let index = load_index(gate_root)?;
    let mut sizes: Vec<String> = index.entries.values().map(|e| e.size.clone()).collect();
    sizes.sort_by(|a, b| size_key(a).cmp(&size_key(b)));
    sizes.dedup();
    if spokes.is_empty() || sizes.is_empty() {
        return Err("no gated spokes or no frozen sizes to build the grid from".into());
    }
    let mut rows = Vec::with_capacity(spokes.len() * sizes.len());
    for spoke in &spokes {
        for size in &sizes {
            let row = catch_unwind(AssertUnwindSafe(|| {
                build_row(ledger_root, gate_root, spoke, size)
            }))
            .unwrap_or_else(|_| unknown(spoke, size, "the cell could not be computed".into()));
            rows.push(row);
        }
    }
    Ok(CellScorecard {
        schema: SCHEMA.into(),
        spokes,
        sizes,
        rows,
    })
}

/// Numeric part first (an unparsable size sorts last), then the text.
fn size_key(size: &str) -> (bool, u64, String) {
    let digits: String = size
        .chars()
        .take_while(|c| c.is_ascii_digit() || *c == '.')
        .collect();
    match digits.parse::<f64>() {
        Ok(n) => (false, (n * 1000.0) as u64, size.to_string()),
        Err(_) => (true, 0, size.to_string()),
    }
}

fn unknown(spoke: &str, size: &str, reason: String) -> CellRow {
    CellRow {
        spoke: spoke.into(),
        size: size.into(),
        verdict: "unknown".into(),
        reason: Some(reason),
        attempts: None,
        ended: false,
        exhausted: false,
        diagnosis: None,
        latest_kind: None,
        provisional: None,
        gate_flag: None,
    }
}

/// Why a `passed` verdict is not a plain pass, or `None` when it is one. The pass belongs to the
/// newest receipt-bearing entry; that entry (or, for a re-gate, the entry that first recorded
/// the same adapter) must be a counted `trained` attempt with a complete preflight. A cell
/// ended by a capacity limit is never a plain pass either. `exhausted` does not qualify a pass:
/// a pass on the last allowed attempt is still a pass.
fn provisional_of(cell: &CellLedger) -> Option<&'static str> {
    let latest = cell.entries.iter().rev().find(|e| e.receipt.is_some())?;
    let origin = latest
        .adapter_sha256
        .as_ref()
        .and_then(|h| {
            cell.entries
                .iter()
                .find(|e| e.adapter_sha256.as_ref() == Some(h))
        })
        .unwrap_or(latest);
    let complete = origin.preflight.as_ref().is_some_and(|p| p.complete);
    match origin.kind {
        Kind::Trained if complete && !cell_summary(cell).ended => None,
        Kind::Trained if complete => Some("ended"),
        Kind::Trained | Kind::Incomplete => Some("incomplete"),
        Kind::Capped => Some("capped"),
        Kind::Regate => Some("regate"),
        Kind::DiagnosisUpdate => Some("unverified"),
    }
}

fn snake<T: Serialize>(value: &T) -> String {
    serde_json::to_value(value)
        .ok()
        .and_then(|v| v.as_str().map(str::to_string))
        .unwrap_or_default()
}

fn build_row(ledger_root: &Path, gate_root: &Path, spoke: &str, size: &str) -> CellRow {
    let cell = match load_cell(ledger_root, spoke, size) {
        // A ledger error names its file by absolute path; the grid shows the cell, not the machine.
        Err(e) => {
            let e = e.replace(&ledger_root.display().to_string(), ".");
            return unknown(spoke, size, e);
        }
        Ok(cell) => cell,
    };
    let (verdict, reason, flag) = if cell.entries.is_empty() {
        ("not_trained".to_string(), None, None)
    } else {
        verdict_of(&cell, spoke, ledger_root, gate_root)
    };
    let s = cell_summary(&cell);
    let provisional = if verdict == "passed" {
        provisional_of(&cell).map(String::from)
    } else {
        None
    };
    CellRow {
        spoke: spoke.into(),
        size: size.into(),
        verdict,
        reason,
        attempts: Some(Attempts {
            counted: s.counted,
            cap: s.cap,
            logged: s.logged,
        }),
        ended: s.ended,
        exhausted: s.exhausted,
        diagnosis: s.diagnosis.map(|d| DiagnosisView {
            class: snake(&d.class),
            cause_fields: d.cause_fields,
            summary: d.summary,
        }),
        latest_kind: s.latest_kind.as_ref().map(snake),
        provisional,
        gate_flag: flag,
    }
}

type Verdict = (String, Option<String>, Option<GateFlag>);

fn unknown_verdict(reason: &str) -> Verdict {
    ("unknown".into(), Some(reason.into()), None)
}

/// The `adapter_sha256` of the adapter card next to a receipt, if it has a readable one.
fn card_adapter_sha256(dir: &Path) -> Option<String> {
    let text = std::fs::read_to_string(dir.join("adapter_card.json")).ok()?;
    let card: serde_json::Value = serde_json::from_str(&text).ok()?;
    card.get("adapter_sha256")?.as_str().map(str::to_string)
}

/// The verdict of a cell that has entries. The receipt's stored verdict is deliberately unread.
/// The receipt must belong to this cell: the gate that judged it must be this spoke's, and the
/// adapter card next to it must name the adapter the ledger entry recorded.
fn verdict_of(cell: &CellLedger, spoke: &str, ledger_root: &Path, gate_root: &Path) -> Verdict {
    let Some((latest, receipt)) = cell
        .entries
        .iter()
        .rev()
        .find_map(|e| e.receipt.as_ref().map(|r| (e, r)))
    else {
        return (
            "no_receipt".into(),
            Some("the ledger has entries but none names a gate receipt".into()),
            None,
        );
    };
    let rel = Path::new(&receipt.file);
    let plain = !receipt.file.starts_with(['/', '~', '\\'])
        && !rel.is_absolute()
        && rel.components().all(|c| matches!(c, Component::Normal(_)));
    if !plain {
        return unknown_verdict("the receipt path is not a plain workspace-relative path");
    }
    let path = ledger_root.join(rel);
    match file_blake3(&path) {
        Err(_) => return unknown_verdict(&format!("receipt {} cannot be read", receipt.file)),
        Ok(digest) if digest != receipt.blake3 => {
            return unknown_verdict("receipt changed since it was recorded");
        }
        Ok(_) => {}
    }
    let Some(dir) = path.parent() else {
        return unknown_verdict("the receipt has no directory");
    };
    let flag = gate_flag(dir, Some(gate_root));
    if flag.spoke.as_deref() != Some(spoke) {
        return unknown_verdict(&format!(
            "the receipt was judged for {}, not for {spoke}",
            flag.spoke.as_deref().unwrap_or("no spoke")
        ));
    }
    match (latest.adapter_sha256.as_deref(), card_adapter_sha256(dir)) {
        (Some(want), Some(got)) if want == got => {}
        _ => {
            return unknown_verdict(
                "the adapter card next to the receipt does not name the adapter the ledger recorded",
            );
        }
    }
    (flag.state.clone(), None, Some(flag))
}

#[cfg(test)]
#[path = "cell_scorecard_tests.rs"]
mod tests;
