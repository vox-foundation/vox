//! One reader for "what is this adapter's gate state", shared by serve, the catalog and the GUI.
//!
//! The answer is `passed`, `failed`, `inconclusive`, `needs_re_gate` or `unknown`. Unreadable or
//! missing data is `unknown`, never `passed`. A run that claims gated spokes is judged by those
//! spokes alone: its root ladder receipt is not consulted.

use std::path::{Path, PathBuf};

use serde_json::Value;
use vox_eval::gate_state::{GateState, SpokeGateRow};

use crate::mens::gate_policy::{applying_rows, spoke_gate_rows};

/// Harness policies that judged v98/v99 runs by absolute floors per size. Their failed root
/// receipts may be shown as a warning instead of blocking use, and no other policy qualifies.
pub const RETIRED_HARNESS_ROOT_POLICIES: &[&str] = &[
    "mens/config/eval-gates-harness-v98.yaml",
    "mens/config/eval-gates-harness-v99-0_8b.yaml",
    "mens/config/eval-gates-harness-v99-2b.yaml",
    "mens/config/eval-gates-harness-v99-4b.yaml",
    "mens/config/eval-gates-harness-v99-9b.yaml",
    "mens/config/eval-gates-harness-v99-27b.yaml",
];

#[derive(Debug, Clone, PartialEq, serde::Serialize)]
pub struct GateFlag {
    /// `passed`, `failed`, `inconclusive`, `needs_re_gate` or `unknown`.
    pub state: String,
    /// The spoke (or `ladder`) the state comes from.
    pub spoke: Option<String>,
    pub reason: String,
}

impl GateFlag {
    fn unknown(reason: impl Into<String>) -> Self {
        Self {
            state: "unknown".to_string(),
            spoke: None,
            reason: reason.into(),
        }
    }
}

/// Higher is worse: failed > inconclusive > needs_re_gate > unknown > passed.
fn severity(state: GateState) -> u8 {
    match state {
        GateState::Failed => 4,
        GateState::Inconclusive => 3,
        GateState::NeedsReGate => 2,
        GateState::NotRun => 1,
        GateState::Passed => 0,
    }
}

fn state_name(state: GateState) -> &'static str {
    match state {
        GateState::NotRun => "unknown",
        other => other.as_str(),
    }
}

fn flag_of(row: &SpokeGateRow) -> GateFlag {
    GateFlag {
        state: state_name(row.state).to_string(),
        spoke: Some(row.spoke.clone()),
        reason: row.reason.clone(),
    }
}

/// The gate state of the run in `run_dir`; see the module docs for the rules.
pub fn gate_flag(run_dir: &Path, workspace_root: Option<&Path>) -> GateFlag {
    let Some(root) = workspace_root else {
        return GateFlag::unknown("workspace root not found, so no gate policy can be read");
    };
    let card_path = run_dir.join("adapter_card.json");
    let claimed: Vec<String> = if card_path.is_file() {
        let card = std::fs::read_to_string(&card_path)
            .ok()
            .and_then(|raw| serde_json::from_str::<Value>(&raw).ok());
        let Some(card) = card else {
            return GateFlag::unknown("adapter_card.json is unreadable");
        };
        card.get("spokes")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .filter_map(|s| s.as_str().map(ToString::to_string))
            .collect()
    } else {
        Vec::new()
    };

    let rows = applying_rows(&spoke_gate_rows(run_dir, Some(root)), &claimed);
    // A claimed spoke with no `eval_gate` has no row at all: it is not gated and is ignored.
    let gated: Vec<&SpokeGateRow> = rows
        .iter()
        .filter(|r| r.spoke != "ladder" && claimed.contains(&r.spoke))
        .collect();
    let judged: Vec<&SpokeGateRow> = if gated.is_empty() {
        rows.iter().filter(|r| r.spoke == "ladder").collect()
    } else {
        gated
    };
    judged
        .into_iter()
        .max_by_key(|r| severity(r.state))
        .map_or_else(|| GateFlag::unknown("no gate rows"), flag_of)
}

/// The warning to show next to an adapter, or `None` when it passed.
pub fn warning_for(run_dir: &Path, workspace_root: Option<&Path>) -> Option<String> {
    let flag = gate_flag(run_dir, workspace_root);
    let head = match flag.state.as_str() {
        "passed" => return None,
        "failed" => "Gate: FAIL",
        "inconclusive" => "Gate: INCONCLUSIVE",
        "needs_re_gate" => "Gate: needs re-gate",
        _ => "Gate: unknown",
    };
    Some(match &flag.spoke {
        Some(spoke) => format!("{head} — {spoke}: {}", flag.reason),
        None => format!("{head} — {}", flag.reason),
    })
}

/// True only for a failed root receipt of a retired harness policy whose every failing blocking
/// row is a `suite.*` row. Pure over the receipt: unknown policies, the rust policy, leakage and
/// every other failing blocking row keep blocking.
pub fn retired_root_receipt(receipt: &Value) -> bool {
    if receipt.get("overall_passed").and_then(Value::as_bool) != Some(false) {
        return false;
    }
    let on_list = receipt
        .get("policy")
        .and_then(Value::as_str)
        .is_some_and(|p| RETIRED_HARNESS_ROOT_POLICIES.contains(&p));
    if !on_list {
        return false;
    }
    let failing: Vec<&str> = receipt
        .get("gates")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter(|g| {
            g.get("block").and_then(Value::as_bool) == Some(true)
                && g.get("passed").and_then(Value::as_bool) == Some(false)
        })
        .map(|g| g.get("name").and_then(Value::as_str).unwrap_or(""))
        .collect();
    !failing.is_empty() && failing.iter().all(|n| n.starts_with("suite."))
}

/// True when a failed retired-policy root receipt may be shown as a warning instead of blocking:
/// the receipt qualifies (`retired_root_receipt`) AND the run's own gate reads `passed`. The old
/// absolute floors are not evidence against a run the relative gate passed, but they are not a
/// reason to serve one it failed, left inconclusive or never judged.
pub fn root_failure_waived(run_dir: &Path, workspace_root: Option<&Path>, receipt: &Value) -> bool {
    retired_root_receipt(receipt) && gate_flag(run_dir, workspace_root).state == "passed"
}

/// The real workspace whose policies and frozen baselines judge every run: the Cargo workspace
/// around the current directory, else the one this crate was built in. It is never derived
/// from a run directory, which is untrusted input: a run dir that ships its own policy,
/// baselines and receipt would otherwise vouch for itself.
pub fn workspace_root() -> Option<PathBuf> {
    let is_workspace = |dir: &Path| dir.join("mens/config/domain-profiles.yaml").is_file();
    vox_corpus::training::contract::find_workspace_root()
        .filter(|dir| is_workspace(dir))
        .or_else(|| {
            Path::new(env!("CARGO_MANIFEST_DIR"))
                .ancestors()
                .find(|dir| is_workspace(dir))
                .map(Path::to_path_buf)
        })
}

#[cfg(test)]
#[path = "gate_flag_tests.rs"]
mod tests;
