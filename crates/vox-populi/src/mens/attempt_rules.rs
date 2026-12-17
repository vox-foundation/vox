//! Refusal rules for the attempt ledger: the cap of 3 counted attempts, "capacity limit ends
//! the cell", and "the next counted attempt must change a blamed field".
//!
//! Only `trained` entries count; `regate`, `capped` and `incomplete` are logged and never
//! refused for counting reasons (D-1, D-663-14). Pure functions over [`CellLedger`].

use std::fmt;

use crate::mens::attempt_ledger::{
    COMPARABLE_FIELDS, CellLedger, Diagnosis, DiagnosisClass, Entry, Kind, MAX_COUNTED_ATTEMPTS,
    ManifestSnapshot, ReceiptRef,
};

#[derive(Debug, Clone, PartialEq)]
pub enum Refusal {
    CellEnded,
    CapReached {
        counted: usize,
    },
    GateBookkeepingPending,
    CauseUnchanged {
        blamed: Vec<String>,
    },
    ReceiptRequired,
    DiagnosisRequired {
        verdict: String,
    },
    IncompleteRunCannotCount,
    DiagnosisInvalid(String),
    UnknownTarget(u32),
    CapacityLimitNotEvidenced(String),
    /// A receipt path or observation that cannot be stored (absolute, `..`, empty text).
    EntryInvalid(String),
}

impl fmt::Display for Refusal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::CellEnded => f.write_str(
                "this cell is ended by a capacity-limit diagnosis: no new counted attempt or \
                 diagnosis is accepted; only capped, regate and incomplete log entries",
            ),
            Self::CapReached { counted } => write!(
                f,
                "this cell already has {counted} of {MAX_COUNTED_ATTEMPTS} counted attempts: \
                 only capped, regate and incomplete log entries are accepted"
            ),
            Self::GateBookkeepingPending => f.write_str(
                "the latest diagnosis is gate_bookkeeping: fix or re-run the gate and append a \
                 regate entry or a diagnosis_update; do not retrain",
            ),
            Self::CauseUnchanged { blamed } => write!(
                f,
                "the new attempt leaves every blamed field unchanged ({}): change at least one \
                 of them (a changed seed alone does not count, and a value that is unverified \
                 on either side counts as unchanged)",
                blamed.join(", ")
            ),
            Self::ReceiptRequired => f.write_str("a counted attempt needs a gate receipt"),
            Self::DiagnosisRequired { verdict } => write!(
                f,
                "a {verdict} attempt needs a diagnosis (one of gate_bookkeeping, data, \
                 hyperparameters, capacity_limit); only a pass may omit it"
            ),
            Self::IncompleteRunCannotCount => f.write_str(
                "the run did not complete: log it as capped or incomplete instead of a counted attempt",
            ),
            Self::DiagnosisInvalid(why) => write!(f, "invalid diagnosis: {why}"),
            Self::UnknownTarget(t) => write!(
                f,
                "diagnosis_update target_seq {t} must be an earlier non-update entry of this cell"
            ),
            Self::CapacityLimitNotEvidenced(why) => write!(
                f,
                "capacity_limit needs a clean trained attempt and a written summary: {why}"
            ),
            Self::EntryInvalid(why) => write!(f, "invalid entry: {why}"),
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ActiveDiagnosis {
    pub class: DiagnosisClass,
    pub cause_fields: Vec<String>,
    pub anchor_seq: u32,
    pub summary: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct CellSummary {
    pub counted: usize,
    pub cap: usize,
    pub logged: usize,
    pub ended: bool,
    pub exhausted: bool,
    pub diagnosis: Option<ActiveDiagnosis>,
    pub latest_kind: Option<Kind>,
    pub latest_receipt: Option<ReceiptRef>,
}

pub fn counted_attempts(cell: &CellLedger) -> usize {
    cell.entries
        .iter()
        .filter(|e| e.kind == Kind::Trained)
        .count()
}

fn is_ended(cell: &CellLedger) -> bool {
    cell.entries
        .iter()
        .filter_map(|e| e.diagnosis.as_ref())
        .any(|d| d.class == DiagnosisClass::CapacityLimit)
}

/// The latest diagnosis in file order and the entry whose manifest it blames.
pub fn active_diagnosis(cell: &CellLedger) -> Option<ActiveDiagnosis> {
    let e = cell.entries.iter().rev().find(|e| e.diagnosis.is_some())?;
    let d = e.diagnosis.as_ref()?;
    let anchor_seq = if e.kind == Kind::DiagnosisUpdate {
        e.target_seq?
    } else {
        e.seq
    };
    Some(ActiveDiagnosis {
        class: d.class,
        cause_fields: d.cause_fields.clone(),
        anchor_seq,
        summary: d.summary.clone(),
    })
}

/// Blamed fields whose value differs. A field counts only when both sides are verified;
/// `seed` and any non-comparable name never count.
pub fn changed_fields(
    prev: &ManifestSnapshot,
    new: &ManifestSnapshot,
    blamed: &[String],
) -> Vec<String> {
    blamed
        .iter()
        .filter(|f| match (prev.field(f), new.field(f)) {
            (Some(a), Some(b)) => a != b,
            _ => false,
        })
        .cloned()
        .collect()
}

pub fn cell_summary(cell: &CellLedger) -> CellSummary {
    let counted = counted_attempts(cell);
    CellSummary {
        counted,
        cap: MAX_COUNTED_ATTEMPTS,
        logged: cell
            .entries
            .iter()
            .filter(|e| matches!(e.kind, Kind::Regate | Kind::Capped | Kind::Incomplete))
            .count(),
        ended: is_ended(cell),
        exhausted: counted >= MAX_COUNTED_ATTEMPTS,
        diagnosis: active_diagnosis(cell),
        latest_kind: cell
            .entries
            .iter()
            .rev()
            .find(|e| e.kind != Kind::DiagnosisUpdate)
            .map(|e| e.kind),
        latest_receipt: cell.entries.iter().rev().find_map(|e| e.receipt.clone()),
    }
}

fn invalid(why: impl Into<String>) -> Refusal {
    Refusal::DiagnosisInvalid(why.into())
}

fn check_receipt_path(file: &str) -> Result<(), Refusal> {
    let bad = file.is_empty()
        || file.starts_with(['/', '~', '\\'])
        || file.split(['/', '\\']).any(|p| p == "..")
        || file.as_bytes().get(1) == Some(&b':')
        || file.contains(concat!("/", "Users/"))
        || file.contains(concat!("/", "home/"));
    if bad {
        return Err(Refusal::EntryInvalid(format!(
            "receipt file {file:?} must be a workspace-relative path"
        )));
    }
    Ok(())
}

/// `[A-Za-z0-9_.-]{1,64}`: a run id, schema name or revision that is safe to store and show.
pub fn is_safe_id(s: &str) -> bool {
    (1..=64).contains(&s.len())
        && s.chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '.' | '-'))
}

/// `[0-9a-fA-F]{16,64}`: a content digest.
pub fn is_hex_digest(s: &str) -> bool {
    (16..=64).contains(&s.len()) && s.chars().all(|c| c.is_ascii_hexdigit())
}

/// A home-directory, temp, volume or drive-letter path in free text. Tracked ledger files carry
/// no machine paths.
pub fn has_machine_path(s: &str) -> bool {
    const PREFIXES: [&str; 8] = [
        concat!("/", "Users/"),
        concat!("/", "home/"),
        "/private/",
        concat!("/", "var/folders/"),
        "/Volumes/",
        concat!("/", "root/"),
        "~/",
        "~\\",
    ];
    let b = s.as_bytes();
    let drive = (1..b.len().saturating_sub(1)).any(|i| {
        b[i] == b':'
            && matches!(b[i + 1], b'/' | b'\\')
            && b[i - 1].is_ascii_alphabetic()
            && (i == 1 || !b[i - 2].is_ascii_alphanumeric())
    });
    drive || PREFIXES.iter().any(|p| s.contains(p))
}

fn first_machine_path(v: &serde_json::Value) -> Option<String> {
    match v {
        serde_json::Value::String(s) => has_machine_path(s).then(|| s.clone()),
        serde_json::Value::Array(a) => a.iter().find_map(first_machine_path),
        serde_json::Value::Object(m) => m.values().find_map(first_machine_path),
        _ => None,
    }
}

/// Run-file-derived strings are stored in a tracked file: charset and length are checked, and no
/// string anywhere in the entry may carry a machine path.
fn check_stored_strings(entry: &Entry) -> Result<(), Refusal> {
    let bad = |what: &str, why: &str| Err(Refusal::EntryInvalid(format!("{what} {why}")));
    if let Some(id) = &entry.run_id {
        if !is_safe_id(id) {
            return bad("run_id", "must be 1-64 characters of A-Z a-z 0-9 _ . -");
        }
    }
    if let Some(h) = &entry.adapter_sha256 {
        if !is_hex_digest(h) {
            return bad("adapter_sha256", "must be a 16-64 digit hex digest");
        }
    }
    if let Some(m) = &entry.manifest {
        for (name, v) in [
            ("corpus_hash", &m.corpus_hash),
            ("train_data_sha256", &m.train_data_sha256),
        ] {
            if v.as_deref().is_some_and(|h| !is_hex_digest(h)) {
                return bad(name, "must be a 16-64 digit hex digest");
            }
        }
        if m.base_revision.as_deref().is_some_and(|r| !is_safe_id(r)) {
            return bad(
                "base_revision",
                "must be 1-64 characters of A-Z a-z 0-9 _ . -",
            );
        }
    }
    let as_json = serde_json::to_value(entry).unwrap_or(serde_json::Value::Null);
    if first_machine_path(&as_json).is_some() {
        return bad(
            "the entry",
            "contains a machine path; tracked ledger files carry none",
        );
    }
    Ok(())
}

fn check_shape(entry: &Entry) -> Result<(), Refusal> {
    check_stored_strings(entry)?;
    if let Some(r) = &entry.receipt {
        check_receipt_path(&r.file)?;
    }
    for o in &entry.observations {
        if o.field.trim().is_empty() || o.text.trim().is_empty() {
            return Err(Refusal::EntryInvalid(
                "an observation needs a field and a text".into(),
            ));
        }
    }
    Ok(())
}

/// Class-specific shape of a diagnosis, given the manifest of the entry it blames.
fn check_diagnosis(d: &Diagnosis, anchor: &Entry) -> Result<(), Refusal> {
    let needs_fields = matches!(
        d.class,
        DiagnosisClass::Data | DiagnosisClass::Hyperparameters
    );
    if needs_fields && d.cause_fields.is_empty() {
        return Err(invalid(
            "data and hyperparameters must name at least one cause field",
        ));
    }
    if !needs_fields && !d.cause_fields.is_empty() {
        return Err(invalid(
            "gate_bookkeeping and capacity_limit take no cause fields",
        ));
    }
    if let Some(f) = d
        .cause_fields
        .iter()
        .find(|f| !COMPARABLE_FIELDS.contains(&f.as_str()))
    {
        return Err(invalid(format!(
            "{f:?} is not a comparable manifest field (seed never is)"
        )));
    }
    if needs_fields && anchor.manifest.is_none() {
        return Err(invalid(
            "the blamed attempt has no manifest snapshot to compare against",
        ));
    }
    if d.class == DiagnosisClass::CapacityLimit {
        if d.summary.trim().is_empty() {
            return Err(Refusal::CapacityLimitNotEvidenced(
                "the summary is empty".into(),
            ));
        }
        if anchor.kind != Kind::Trained {
            return Err(Refusal::CapacityLimitNotEvidenced(
                "the blamed entry is not a trained attempt".into(),
            ));
        }
        if !anchor.preflight.as_ref().is_some_and(|p| p.clean) {
            return Err(Refusal::CapacityLimitNotEvidenced(
                "the blamed attempt has no clean preflight".into(),
            ));
        }
    }
    Ok(())
}

fn check_trained(cell: &CellLedger, entry: &Entry) -> Result<(), Refusal> {
    if is_ended(cell) {
        return Err(Refusal::CellEnded);
    }
    let counted = counted_attempts(cell);
    if counted >= MAX_COUNTED_ATTEMPTS {
        return Err(Refusal::CapReached { counted });
    }
    // A counted attempt needs a preflight that says the run finished; none is not "complete".
    if !entry.preflight.as_ref().is_some_and(|p| p.complete) {
        return Err(Refusal::IncompleteRunCannotCount);
    }
    let receipt = entry.receipt.as_ref().ok_or(Refusal::ReceiptRequired)?;
    if receipt.verdict != "pass" && entry.diagnosis.is_none() {
        return Err(Refusal::DiagnosisRequired {
            verdict: receipt.verdict.clone(),
        });
    }
    let standing = standing_diagnoses(cell);
    if standing
        .iter()
        .any(|(_, d)| d.class == DiagnosisClass::GateBookkeeping)
    {
        return Err(Refusal::GateBookkeepingPending);
    }
    // The new attempt is compared with the latest counted attempt: a diagnosis_update may add a
    // diagnosis but can never move the baseline back to an older run. With no counted attempt
    // yet, each diagnosis is compared with the entry it blames (a capped run, for instance).
    let latest_counted = cell.entries.iter().rev().find(|e| e.kind == Kind::Trained);
    let new = entry.manifest.clone().unwrap_or_default();
    for (target, d) in standing {
        let baseline = latest_counted
            .or_else(|| cell.entries.iter().find(|e| e.seq == target))
            .and_then(|e| e.manifest.clone())
            .unwrap_or_default();
        if changed_fields(&baseline, &new, &d.cause_fields).is_empty() {
            return Err(Refusal::CauseUnchanged {
                blamed: d.cause_fields.clone(),
            });
        }
    }
    Ok(())
}

/// The diagnoses a new counted attempt must answer, each with the seq of the attempt it blames.
/// A counted attempt answers every diagnosis recorded before it, so only diagnoses recorded at
/// or after the latest counted attempt stand (all of them while none is counted). Per blamed
/// attempt only the latest diagnosis stands; a `diagnosis_update` replaces the diagnosis of its
/// target but cannot lower the baseline the new attempt is compared with.
fn standing_diagnoses(cell: &CellLedger) -> Vec<(u32, &Diagnosis)> {
    let floor = cell
        .entries
        .iter()
        .rev()
        .find(|e| e.kind == Kind::Trained)
        .map_or(0, |e| e.seq);
    let mut standing: Vec<(u32, &Diagnosis)> = Vec::new();
    for e in cell.entries.iter().filter(|e| e.seq >= floor) {
        let Some(d) = &e.diagnosis else { continue };
        let target = if e.kind == Kind::DiagnosisUpdate {
            match e.target_seq {
                Some(t) => t,
                None => continue,
            }
        } else {
            e.seq
        };
        standing.retain(|(t, _)| *t != target);
        standing.push((target, d));
    }
    standing
}

/// Replay the counted-attempt invariants over a stored ledger, for load time: the ledger is
/// unkeyed, so a hand-edited file can carry a valid chain and still hold a fourth counted
/// attempt, a counted attempt after a capacity limit, or a counted attempt with no complete
/// preflight or no receipt. The error names the first offending `seq`.
pub fn verify_counted_invariants(cell: &CellLedger) -> Result<(), String> {
    let mut counted = 0usize;
    let mut ended = false;
    for e in &cell.entries {
        let bad = |why: String| format!("ledger entry {} breaks the attempt rules: {why}", e.seq);
        if ended && e.diagnosis.is_some() {
            return Err(bad("a diagnosis follows a capacity-limit diagnosis".into()));
        }
        if e.kind == Kind::Trained {
            if ended {
                return Err(bad(
                    "a counted attempt follows a capacity-limit diagnosis".into()
                ));
            }
            if counted >= MAX_COUNTED_ATTEMPTS {
                return Err(bad(format!(
                    "a counted attempt beyond the cap of {MAX_COUNTED_ATTEMPTS}"
                )));
            }
            if !e.preflight.as_ref().is_some_and(|p| p.complete) {
                return Err(bad("a counted attempt without a complete preflight".into()));
            }
            if e.receipt.is_none() {
                return Err(bad("a counted attempt without a receipt".into()));
            }
            counted += 1;
        }
        ended |= e
            .diagnosis
            .as_ref()
            .is_some_and(|d| d.class == DiagnosisClass::CapacityLimit);
    }
    Ok(())
}

/// Decide whether `entry` (with `seq` already set to its would-be position) may join `cell`.
pub fn check_new_attempt(cell: &CellLedger, entry: &Entry) -> Result<(), Refusal> {
    check_shape(entry)?;
    // The entry a diagnosis blames: itself, or the target of an update.
    let target = if entry.kind == Kind::DiagnosisUpdate {
        let t = entry.target_seq.unwrap_or(0);
        let found = cell
            .entries
            .iter()
            .find(|e| e.seq == t && e.kind != Kind::DiagnosisUpdate);
        Some(found.ok_or(Refusal::UnknownTarget(t))?)
    } else {
        None
    };
    if entry.kind == Kind::DiagnosisUpdate && entry.diagnosis.is_none() {
        return Err(invalid("a diagnosis_update needs a diagnosis"));
    }
    if let Some(d) = &entry.diagnosis {
        if is_ended(cell) {
            return Err(Refusal::CellEnded);
        }
        check_diagnosis(d, target.unwrap_or(entry))?;
    }
    if entry.kind == Kind::Trained {
        check_trained(cell, entry)?;
    }
    Ok(())
}

#[cfg(test)]
#[path = "attempt_rules_tests.rs"]
mod tests;
