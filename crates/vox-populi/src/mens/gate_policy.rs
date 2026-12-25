//! Mens gate policy loader, the fail-closed spoke-gate resolver, and per-spoke gate rows.

use std::path::Path;

use serde_json::Value;
use vox_eval::gate_state::{CurrentGate, GateState, SpokeGateRow, gate_state_bound};
use vox_eval::relative_gate_v2::RELATIVE_RULE;

use crate::mens::frozen_baselines;

const LADDER_REL: &str = "mens/config/eval-gates-ladder.yaml";

const EMBEDDED_LADDER: &str = include_str!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../mens/config/eval-gates-ladder.yaml"
));

/// Current collateral requirement from `mens/config/eval-gates-ladder.yaml` or embedded fallback.
pub fn ladder_requirement(workspace_root: Option<&Path>) -> vox_eval::CollateralRequirement {
    let text = workspace_root
        .and_then(|r| std::fs::read_to_string(r.join(LADDER_REL)).ok())
        .unwrap_or_else(|| EMBEDDED_LADDER.to_string());
    let yaml: serde_yaml::Value = serde_yaml::from_str(&text).expect("valid yaml for ladder gates");
    let policy = serde_json::to_value(yaml).expect("valid json conversion for ladder gates");
    vox_eval::CollateralRequirement::from_policy_json(&policy)
        .expect("valid collateral requirement")
}

/// Compute canonical BLAKE3 hash for a policy file relative to workspace root (or embedded ladder).
pub fn policy_blake3(workspace_root: Option<&Path>, rel: &str) -> Result<String, String> {
    let text = if rel == LADDER_REL {
        workspace_root
            .and_then(|r| std::fs::read_to_string(r.join(rel)).ok())
            .unwrap_or_else(|| EMBEDDED_LADDER.to_string())
    } else {
        let root = workspace_root
            .ok_or_else(|| "workspace_root required for non-ladder policy".to_string())?;
        std::fs::read_to_string(root.join(rel))
            .map_err(|e| format!("cannot read policy file {rel}: {e}"))?
    };
    let yaml: serde_yaml::Value =
        serde_yaml::from_str(&text).map_err(|e| format!("invalid yaml in {rel}: {e}"))?;
    let json_val =
        serde_json::to_value(yaml).map_err(|e| format!("failed converting {rel} to json: {e}"))?;
    let input = vox_eval::gate_state::policy_hash_input(&json_val);
    Ok(vox_crypto::facades::hex_encode(
        &vox_crypto::facades::secure_hash(&input),
    ))
}

fn read_json(path: &Path) -> Option<Value> {
    std::fs::read_to_string(path)
        .ok()
        .and_then(|raw| serde_json::from_str(&raw).ok())
}

fn read_adapter_sha256(dir: &Path) -> Option<String> {
    read_json(&dir.join("adapter_card.json"))?
        .get("adapter_sha256")
        .and_then(Value::as_str)
        .map(ToString::to_string)
}

fn non_empty_str(v: &Value, key: &str) -> Option<String> {
    v.get(key)
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(ToString::to_string)
}

/// The base pin a run was trained on: `adapter_card.json` `base_hf_id` (else `base_model`),
/// else `training_manifest.json` `base_model`. When both files name one they must agree.
/// There is no other source: the run directory's name is never read.
pub fn run_base_pin(run_dir: &Path) -> Result<String, String> {
    let card_path = run_dir.join("adapter_card.json");
    let from_card = read_json(&card_path)
        .and_then(|c| non_empty_str(&c, "base_hf_id").or_else(|| non_empty_str(&c, "base_model")));
    let from_manifest = read_json(&run_dir.join("training_manifest.json"))
        .and_then(|m| non_empty_str(&m, "base_model"));
    match (from_card, from_manifest) {
        (Some(card), Some(manifest)) if card != manifest => Err(format!(
            "base pin disagrees: {} names {card}, training_manifest.json names {manifest}",
            card_path.display()
        )),
        (Some(pin), _) | (None, Some(pin)) => Ok(pin),
        (None, None) => Err(format!(
            "missing base pin: {} has no base_hf_id or base_model and training_manifest.json has no base_model",
            card_path.display()
        )),
    }
}

/// How one claimed spoke is gated.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResolvedSpokeGate {
    pub spoke: String,
    /// Policy path relative to the workspace root, from the spoke's `eval_gate` only.
    pub policy_rel: String,
    pub base_pin: String,
    /// `rule: relative_v2`: judged against the tracked frozen base for `base_pin`.
    pub relative: bool,
}

fn eval_gate_of(workspace_root: &Path, spoke: &str) -> Result<Option<String>, String> {
    let path = workspace_root.join("mens/config/domain-profiles.yaml");
    let raw = std::fs::read_to_string(&path)
        .map_err(|e| format!("cannot read {}: {e}", path.display()))?;
    let file: Value =
        serde_yaml::from_str(&raw).map_err(|e| format!("invalid {}: {e}", path.display()))?;
    Ok(file
        .pointer(&format!("/profiles/{spoke}/eval_gate"))
        .and_then(Value::as_str)
        .map(ToString::to_string))
}

fn load_policy_json(workspace_root: &Path, rel: &str) -> Result<Value, String> {
    let path = workspace_root.join(rel);
    let raw = std::fs::read_to_string(&path)
        .map_err(|e| format!("cannot read policy file {rel}: {e}"))?;
    serde_yaml::from_str(&raw).map_err(|e| format!("invalid yaml in {rel}: {e}"))
}

/// Resolve the gate for `spoke` from `domain-profiles.yaml` and the run's base pin only.
///
/// `Ok(None)` means the spoke has no `eval_gate`: it is not gated, which is neither an error nor
/// a warning. Every gated spoke needs a pin, and a relative policy needs that pin in the frozen
/// index; otherwise this fails closed with a message naming what is missing.
pub fn resolve_spoke_gate(
    run_dir: &Path,
    workspace_root: &Path,
    spoke: &str,
) -> Result<Option<ResolvedSpokeGate>, String> {
    let Some(policy_rel) = eval_gate_of(workspace_root, spoke)? else {
        return Ok(None);
    };
    let base_pin = run_base_pin(run_dir)?;
    let policy = load_policy_json(workspace_root, &policy_rel)?;
    let relative = policy.get("rule").and_then(Value::as_str) == Some(RELATIVE_RULE);
    if relative {
        let index = frozen_baselines::load_index(workspace_root)?;
        frozen_baselines::entry_for_pin(&index, &base_pin)?;
    }
    Ok(Some(ResolvedSpokeGate {
        spoke: spoke.to_string(),
        policy_rel,
        base_pin,
        relative,
    }))
}

/// `(suite, report file)` for every entry of a legacy policy's `suites` map.
pub fn policy_suite_files(policy: &Value) -> Vec<(String, String)> {
    let Some(suites) = policy.get("suites").and_then(Value::as_object) else {
        return Vec::new();
    };
    suites
        .iter()
        .map(|(name, gate)| {
            let file = gate
                .get("report_file")
                .and_then(Value::as_str)
                .map_or_else(|| format!("suite_report.{name}.json"), ToString::to_string);
            (name.clone(), file)
        })
        .collect()
}

/// The suites a relative policy judges: its primary suite, then `combined_of`.
fn relative_suites(policy: &Value) -> Vec<String> {
    let primary = policy.pointer("/primary/suite").and_then(Value::as_str);
    let combined = policy
        .get("combined_of")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(Value::as_str);
    primary
        .into_iter()
        .chain(combined)
        .map(ToString::to_string)
        .collect()
}

/// What the ladder receipt binds: its policy's listed suite reports and their item files
/// (an empty object for the suite-less ladder policy, which binds nothing). `Ok(None)` when
/// there is no workspace root; `Err` when the inputs exist but cannot be read, which a caller
/// must treat as stale, never as "nothing to bind".
pub fn ladder_bound_inputs(
    run_dir: &Path,
    workspace_root: Option<&Path>,
) -> Result<Option<Value>, String> {
    let Some(root) = workspace_root else {
        return Ok(None);
    };
    // Same source as `policy_blake3`: the workspace file, else the embedded copy.
    let text = std::fs::read_to_string(root.join(LADDER_REL))
        .unwrap_or_else(|_| EMBEDDED_LADDER.to_string());
    let policy: Value =
        serde_yaml::from_str(&text).map_err(|e| format!("invalid yaml in {LADDER_REL}: {e}"))?;
    frozen_baselines::legacy_bound_inputs(run_dir, root, &policy_suite_files(&policy)).map(Some)
}

/// State of the ladder receipt against `current` and the ladder's bound inputs. A bound-input
/// error is `needs_re_gate` with a receipt and `not_run` without, never a skipped check.
pub fn ladder_gate_state(
    receipt: Option<&Value>,
    current: &CurrentGate,
    bound: Result<Option<Value>, String>,
    run_dir: &Path,
    workspace_root: Option<&Path>,
) -> (GateState, String) {
    match bound {
        Ok(bound) => gate_state_bound(receipt, current, bound.as_ref()),
        Err(e) => {
            let e = workspace_root.map_or(e.clone(), |root| redact_paths(&e, root, run_dir));
            if receipt.is_some() {
                (
                    GateState::NeedsReGate,
                    format!("cannot recompute the ladder's inputs: {e}"),
                )
            } else {
                (GateState::NotRun, e)
            }
        }
    }
}

/// Bound inputs a receipt for `resolved` must carry, recomputed from the files as they are now.
fn current_bound_inputs(
    resolved: &ResolvedSpokeGate,
    dir: &Path,
    root: &Path,
) -> Result<Value, String> {
    let policy = load_policy_json(root, &resolved.policy_rel)?;
    if resolved.relative {
        let index = frozen_baselines::load_index(root)?;
        let entry = frozen_baselines::entry_for_pin(&index, &resolved.base_pin)?;
        frozen_baselines::bound_inputs(dir, root, entry, &relative_suites(&policy))
    } else {
        frozen_baselines::legacy_bound_inputs(dir, root, &policy_suite_files(&policy))
    }
}

/// State of one gated spoke. When the gate cannot be resolved or its inputs cannot be bound the
/// row is `not_run` without a receipt and `needs_re_gate` with one, never `passed`.
fn gated_state(
    name: &str,
    dir: &Path,
    root: &Path,
    receipt: Option<&Value>,
    policy_blake3: &str,
) -> (GateState, String) {
    let current = CurrentGate {
        policy_blake3: policy_blake3.to_string(),
        adapter_sha256: read_adapter_sha256(dir),
    };
    let resolved = resolve_spoke_gate(dir, root, name);
    // Without the card's hash a relative receipt binds `null`, which matches any adapter whose
    // card also omits it: the receipt is tied to no weights.
    if receipt.is_some()
        && current.adapter_sha256.is_none()
        && matches!(&resolved, Ok(Some(r)) if r.relative)
    {
        return (
            GateState::NeedsReGate,
            format!(
                "adapter_card.json has no adapter_sha256, so the receipt is bound to no weights (re-run `vox mens eval-gate --spoke {name}`)"
            ),
        );
    }
    let bound = resolved.and_then(|resolved| match resolved {
        Some(r) => current_bound_inputs(&r, dir, root),
        None => Ok(serde_json::json!({})),
    });
    match bound {
        Ok(bound) => gate_state_bound(receipt, &current, Some(&bound)),
        Err(e) if receipt.is_some() => (
            GateState::NeedsReGate,
            format!(
                "cannot recompute the gate's inputs: {}",
                redact_paths(&e, root, dir)
            ),
        ),
        Err(e) => (GateState::NotRun, redact_paths(&e, root, dir)),
    }
}

/// `msg` with paths under the workspace root made root-relative and an absolute run directory
/// named `<run dir>`, so a gate reason never carries a home directory into `spoke_gates.json`,
/// a published bundle, the serve warning or the GUI.
fn redact_paths(msg: &str, root: &Path, run_dir: &Path) -> String {
    let sep = std::path::MAIN_SEPARATOR;
    let root = root.to_string_lossy();
    let mut out = msg
        .replace(&format!("{root}{sep}"), "")
        .replace(root.as_ref(), ".");
    if run_dir.is_absolute() {
        let run = run_dir.to_string_lossy();
        out = out
            .replace(&format!("{run}{sep}"), "<run dir>/")
            .replace(run.as_ref(), "<run dir>");
    }
    out
}

/// Resolve per-spoke gate rows for a run directory.
///
/// Always evaluates the ladder row (`gate_receipt.json`) with `applies: true`.
/// If `workspace_root` is present, also inspects domain profiles in `mens/config/domain-profiles.yaml`
/// that specify an `eval_gate`, sorted by profile name, each evaluated against `gate_receipt.<profile>.json`
/// (or sibling `spokes/<profile>/gate_receipt.<profile>.json` for matrix visibility without changing `applies`).
///
/// Every receipt is checked against the hashes of its inputs as they are now, so editing a
/// bound report, baseline or item file turns it into `needs_re_gate`.
pub fn spoke_gate_rows(run_dir: &Path, workspace_root: Option<&Path>) -> Vec<SpokeGateRow> {
    let mut rows = Vec::new();

    // 1. Ladder row
    let ladder_hash = policy_blake3(workspace_root, LADDER_REL).unwrap_or_default();
    let ladder_receipt_file = "gate_receipt.json";
    let ladder_receipt_val = read_json(&run_dir.join(ladder_receipt_file));
    let ladder_current = CurrentGate {
        policy_blake3: ladder_hash.clone(),
        adapter_sha256: read_adapter_sha256(run_dir),
    };
    let ladder_bound = ladder_bound_inputs(run_dir, workspace_root);
    let (ladder_state, ladder_reason) = ladder_gate_state(
        ladder_receipt_val.as_ref(),
        &ladder_current,
        ladder_bound,
        run_dir,
        workspace_root,
    );
    rows.push(SpokeGateRow {
        spoke: "ladder".to_string(),
        policy_file: LADDER_REL.to_string(),
        policy_blake3: ladder_hash,
        receipt_file: ladder_receipt_val
            .is_some()
            .then(|| ladder_receipt_file.to_string()),
        state: ladder_state,
        reason: ladder_reason,
        applies: true,
    });

    let Some(root) = workspace_root else {
        return rows;
    };

    // 2. Domain profiles with an eval_gate
    let profiles_path = root.join("mens/config/domain-profiles.yaml");
    if let Ok(raw) = std::fs::read_to_string(&profiles_path)
        && let Ok(file_val) = serde_yaml::from_str::<Value>(&raw)
        && let Some(profiles_map) = file_val.get("profiles").and_then(Value::as_object)
    {
        let mut sorted_profiles: Vec<_> = profiles_map.iter().collect();
        sorted_profiles.sort_by_key(|(k, _)| (*k).clone());

        for (name, prof) in sorted_profiles {
            let Some(eval_gate_rel) = prof.get("eval_gate").and_then(Value::as_str) else {
                continue;
            };
            let receipt_name = format!("gate_receipt.{name}.json");
            let sub_dir = run_dir.join("spokes").join(name);
            // A receipt beside the run wins; otherwise one under spokes/<name> is shown for
            // the matrix without making the spoke apply to the root run.
            let is_sub_spoke =
                !run_dir.join(&receipt_name).is_file() && sub_dir.join(&receipt_name).is_file();
            let (dir, receipt_file) = if is_sub_spoke {
                (sub_dir.as_path(), format!("spokes/{name}/{receipt_name}"))
            } else {
                (run_dir, receipt_name.clone())
            };
            let receipt_val = read_json(&dir.join(&receipt_name));
            let prof_hash = policy_blake3(Some(root), eval_gate_rel).unwrap_or_default();
            let (state, reason) = gated_state(name, dir, root, receipt_val.as_ref(), &prof_hash);

            rows.push(SpokeGateRow {
                spoke: name.clone(),
                policy_file: eval_gate_rel.to_string(),
                policy_blake3: prof_hash,
                applies: !is_sub_spoke && receipt_val.is_some(),
                receipt_file: receipt_val.is_some().then_some(receipt_file),
                state,
                reason,
            });
        }
    }

    rows
}

/// Filter/annotate `rows` according to the `spokes` claimed by an adapter run (`338-06`).
///
/// The `ladder` row always applies. Any profile row whose `spoke` appears in `spokes` (or that
/// already has a receipt on disk) is marked `applies = true`; non-applying rows keep `applies = false`.
pub fn applying_rows(rows: &[SpokeGateRow], spokes: &[String]) -> Vec<SpokeGateRow> {
    rows.iter()
        .cloned()
        .map(|mut r| {
            if r.spoke == "ladder"
                || spokes.iter().any(|s| s == &r.spoke)
                || r.receipt_file
                    .as_deref()
                    .is_some_and(|p| !p.starts_with("spokes/"))
            {
                r.applies = true;
            }
            r
        })
        .collect()
}

#[cfg(test)]
pub fn passing_collateral_report(req: &vox_eval::CollateralRequirement) -> serde_json::Value {
    use vox_eval::reasoning_bench::{SLICE_NAMES, SLICE_SIZE};
    use vox_eval::reasoning_slice::{
        ReasoningSliceVerdict, eval_reasoning_slice, pooled_accuracy, reasoning_slices_json,
    };

    let flags = |n: usize, f: Box<dyn Fn(usize) -> bool>| -> Vec<(String, bool)> {
        (0..n).map(|i| (format!("item_{i}"), f(i))).collect()
    };
    let base = flags(SLICE_SIZE, Box::new(|i| i < 16));
    let adapter = flags(SLICE_SIZE, Box::new(|i| i < 15));
    let all_true = flags(SLICE_SIZE, Box::new(|_| true));
    let verdicts: Vec<ReasoningSliceVerdict> = SLICE_NAMES
        .iter()
        .map(|s| {
            eval_reasoning_slice(s, (&base, &adapter), (&all_true, &all_true), req.alpha).unwrap()
        })
        .collect();
    let pooled = pooled_accuracy(&verdicts, req.alpha).unwrap();
    let mut slices_map = serde_json::Map::new();
    for (k, v) in &req.slices {
        slices_map.insert(k.clone(), serde_json::Value::String(v.clone()));
    }
    serde_json::json!({
        "status": "pass",
        "failed_on": null,
        "threshold": req.alpha,
        "reports": [],
        "reasoning_slices": reasoning_slices_json(&verdicts, Some(&pooled), req.alpha),
        "slice_blake3": slices_map,
        "grader": req.grader,
    })
}

#[cfg(test)]
#[path = "gate_policy_tests.rs"]
pub(crate) mod tests;
