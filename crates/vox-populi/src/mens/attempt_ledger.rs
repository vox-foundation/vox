//! Append-only, hash-chained training-attempt ledger, one tracked file per (spoke, size) cell.
//!
//! Stored at `contracts/mens/attempt-ledger/<spoke>/<size>.v1.json` and validated by
//! `contracts/mens/attempt-ledger.v1.schema.json`. The refusal rules live in
//! [`crate::mens::attempt_rules`]; this module owns the types, the path allow-list, the hash
//! chain and the file round trip.

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::mens::frozen_baselines;

pub const LEDGER_SCHEMA: &str = "vox_mens_attempt_ledger_v1";
pub const LEDGER_DIR_REL: &str = "contracts/mens/attempt-ledger";
pub const SCHEMA_REL: &str = "contracts/mens/attempt-ledger.v1.schema.json";
pub const MAX_COUNTED_ATTEMPTS: usize = 3;
/// `prev_blake3` of the first entry.
pub const GENESIS: &str = "genesis";
/// Manifest fields a diagnosis may blame. `seed` is absent on purpose: a new seed alone is
/// not a change of cause (D-663-5).
pub const COMPARABLE_FIELDS: &[&str] = &[
    "lora_rank",
    "lora_alpha",
    "use_rslora",
    "lr",
    "epochs",
    "seq_len",
    "grad_accum",
    "steps",
    "max_runtime_secs",
    "curriculum",
    "corpus_hash",
    "train_data_sha256",
    "base_revision",
];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    Trained,
    Regate,
    Capped,
    Incomplete,
    DiagnosisUpdate,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DiagnosisClass {
    GateBookkeeping,
    Data,
    Hyperparameters,
    CapacityLimit,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EvidenceStatus {
    Verified,
    Confounded,
    Unverified,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Evidence {
    pub field: String,
    pub status: EvidenceStatus,
    pub text: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Diagnosis {
    pub class: DiagnosisClass,
    pub cause_fields: Vec<String>,
    pub summary: String,
    pub evidence: Vec<Evidence>,
}

/// Whitelisted training-manifest fields. `None` means "not verified", never "zero".
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ManifestSnapshot {
    pub lora_rank: Option<u32>,
    pub lora_alpha: Option<f64>,
    pub use_rslora: Option<bool>,
    pub lr: Option<f64>,
    pub epochs: Option<u32>,
    pub seq_len: Option<u32>,
    pub grad_accum: Option<u32>,
    pub steps: Option<u64>,
    pub max_runtime_secs: Option<u64>,
    pub curriculum: Option<bool>,
    pub corpus_hash: Option<String>,
    pub train_data_sha256: Option<String>,
    pub base_revision: Option<String>,
    pub seed: Option<u64>,
}

impl ManifestSnapshot {
    /// The value of a comparable field, or `None` when unset or not comparable.
    pub fn field(&self, name: &str) -> Option<Value> {
        if !COMPARABLE_FIELDS.contains(&name) {
            return None;
        }
        serde_json::to_value(self)
            .ok()?
            .get(name)
            .filter(|v| !v.is_null())
            .cloned()
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ReceiptRef {
    /// Workspace-relative path of the gate receipt.
    pub file: String,
    pub blake3: String,
    /// `pass`, `fail` or `inconclusive`.
    pub verdict: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PreflightSnapshot {
    pub capped: bool,
    pub run_status: String,
    pub complete: bool,
    pub clean: bool,
    pub flags: Vec<String>,
    pub details: Value,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Entry {
    pub seq: u32,
    pub prev_blake3: String,
    pub kind: Kind,
    pub run_id: Option<String>,
    pub adapter_sha256: Option<String>,
    pub receipt: Option<ReceiptRef>,
    pub manifest: Option<ManifestSnapshot>,
    pub preflight: Option<PreflightSnapshot>,
    pub diagnosis: Option<Diagnosis>,
    pub observations: Vec<Evidence>,
    pub target_seq: Option<u32>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CellLedger {
    pub schema: String,
    pub spoke: String,
    pub size: String,
    pub entries: Vec<Entry>,
}

#[derive(Debug)]
pub enum AppendError {
    Refused(crate::mens::attempt_rules::Refusal),
    Failed(String),
}

impl std::fmt::Display for AppendError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Refused(r) => write!(f, "refused: {r}"),
            Self::Failed(e) => f.write_str(e),
        }
    }
}

fn safe_component(what: &str, value: &str) -> Result<(), String> {
    let ok = !value.is_empty()
        && !value.contains("..")
        && value
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'));
    if ok {
        Ok(())
    } else {
        Err(format!(
            "{what} {value:?} is not a valid ledger path component"
        ))
    }
}

/// The ledger file of a cell. Only gated spokes and frozen-baseline sizes yield a path.
pub fn ledger_path(root: &Path, spoke: &str, size: &str) -> Result<PathBuf, String> {
    safe_component("spoke", spoke)?;
    safe_component("size", size)?;
    let profiles = crate::mens::tensor::domain_profiles::DomainProfilesFile::load(Some(root))
        .map_err(|e| format!("{e:#}"))?;
    if profiles
        .profiles
        .get(spoke)
        .is_none_or(|p| p.eval_gate.is_none())
    {
        return Err(format!(
            "spoke {spoke:?} is not a profile with an eval_gate"
        ));
    }
    let index = frozen_baselines::load_index(root)?;
    if !index.entries.values().any(|e| e.size == size) {
        return Err(format!("size {size:?} is not a frozen-baseline size"));
    }
    Ok(root
        .join(LEDGER_DIR_REL)
        .join(spoke)
        .join(format!("{size}.v1.json")))
}

/// Rebuild a JSON value with every object's keys in sorted order. `serde_json` keeps insertion
/// order when any crate in the build enables `preserve_order` (the workspace-hack does for some
/// builds) and sorts otherwise, so free-form values must be sorted before they are hashed.
fn sorted_keys(v: &Value) -> Value {
    match v {
        Value::Object(m) => {
            let mut keys: Vec<&String> = m.keys().collect();
            keys.sort();
            let mut out = serde_json::Map::new();
            for k in keys {
                out.insert(k.clone(), sorted_keys(&m[k]));
            }
            Value::Object(out)
        }
        Value::Array(a) => Value::Array(a.iter().map(sorted_keys).collect()),
        other => other.clone(),
    }
}

/// Hash of one entry. Struct fields serialize in declaration order, and the only free-form
/// value (`preflight.details`) is key-sorted first, so the hash does not depend on which
/// `serde_json` features the building binary was linked with.
pub fn entry_blake3(entry: &Entry) -> String {
    let mut canonical = entry.clone();
    if let Some(p) = canonical.preflight.as_mut() {
        p.details = sorted_keys(&p.details);
    }
    frozen_baselines::blake3_hex(&serde_json::to_vec(&canonical).expect("entry serializes"))
}

/// Check seq runs 1..n and every `prev_blake3` matches. Names the first bad `seq`.
///
/// The newest entry is only protected once a later append chains to it; PR review of the
/// tracked file is the other control (D-663-1).
pub fn verify_chain(cell: &CellLedger) -> Result<(), String> {
    let mut prev = GENESIS.to_string();
    for (i, e) in cell.entries.iter().enumerate() {
        let want = i as u32 + 1;
        if e.seq != want {
            return Err(format!("ledger entry {want}: found seq {}", e.seq));
        }
        if e.prev_blake3 != prev {
            return Err(format!(
                "ledger chain broken at seq {}: an earlier entry was edited or removed",
                e.seq
            ));
        }
        prev = entry_blake3(e);
    }
    Ok(())
}

/// Load and verify a cell ledger; a missing file is an empty ledger.
pub fn load_cell(root: &Path, spoke: &str, size: &str) -> Result<CellLedger, String> {
    let path = ledger_path(root, spoke, size)?;
    if !path.exists() {
        return Ok(CellLedger {
            schema: LEDGER_SCHEMA.into(),
            spoke: spoke.into(),
            size: size.into(),
            entries: Vec::new(),
        });
    }
    let text = vox_bounded_fs::read_utf8_path_capped(&path)
        .map_err(|e| format!("cannot read {}: {e:#}", path.display()))?;
    let cell: CellLedger = serde_json::from_str(&text)
        .map_err(|e| format!("invalid ledger {}: {e}", path.display()))?;
    if cell.schema != LEDGER_SCHEMA || cell.spoke != spoke || cell.size != size {
        return Err(format!(
            "{} is not the {LEDGER_SCHEMA} ledger of {spoke}/{size}",
            path.display()
        ));
    }
    verify_chain(&cell)?;
    crate::mens::attempt_rules::verify_counted_invariants(&cell)
        .map_err(|e| format!("{}: {e}", path.display()))?;
    Ok(cell)
}

/// Add one entry. `seq` and `prev_blake3` are assigned here; an unreadable or tampered
/// file is an error and is never overwritten.
///
/// The whole load, check and write runs under an exclusive lock on `<cell>.v1.json.lock` (an
/// untracked sidecar file), so two concurrent records cannot both read the same tail and lose
/// one entry. The new file is written to a temp file and renamed into place, so a crash or a
/// full disk leaves the old ledger intact.
pub fn append(
    root: &Path,
    spoke: &str,
    size: &str,
    mut entry: Entry,
) -> Result<Entry, AppendError> {
    let fail = AppendError::Failed;
    let path = ledger_path(root, spoke, size).map_err(fail)?;
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)
            .map_err(|e| AppendError::Failed(format!("{}: {e}", dir.display())))?;
    }
    let lock_path = path.with_extension("json.lock");
    let lock = std::fs::OpenOptions::new()
        .create(true)
        .truncate(false)
        .write(true)
        .open(&lock_path)
        .map_err(|e| AppendError::Failed(format!("{}: {e}", lock_path.display())))?;
    lock.lock()
        .map_err(|e| AppendError::Failed(format!("{}: {e}", lock_path.display())))?;
    // The lock is released when `lock` drops, after the rename below.
    let mut cell = load_cell(root, spoke, size).map_err(AppendError::Failed)?;
    entry.seq = cell.entries.len() as u32 + 1;
    entry.prev_blake3 = cell
        .entries
        .last()
        .map_or_else(|| GENESIS.to_string(), entry_blake3);
    crate::mens::attempt_rules::check_new_attempt(&cell, &entry).map_err(AppendError::Refused)?;
    cell.entries.push(entry.clone());
    let mut text =
        serde_json::to_string_pretty(&cell).map_err(|e| AppendError::Failed(e.to_string()))?;
    text.push('\n');
    let tmp = path.with_extension("json.tmp");
    let write = |tmp: &Path| -> std::io::Result<()> {
        use std::io::Write;
        let mut f = std::fs::File::create(tmp)?;
        f.write_all(text.as_bytes())?;
        f.sync_all()?;
        std::fs::rename(tmp, &path)
    };
    write(&tmp).map_err(|e| {
        // Best effort: a failed write must not leave a half-written temp file behind.
        let _ = std::fs::remove_file(&tmp);
        AppendError::Failed(format!("{}: {e}", path.display()))
    })?;
    Ok(entry)
}

#[cfg(test)]
#[path = "attempt_ledger_tests.rs"]
pub(crate) mod tests;
