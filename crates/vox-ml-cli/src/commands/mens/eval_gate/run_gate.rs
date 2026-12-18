//! CLI entry for `vox mens eval-gate`.

use anyhow::Result;
use owo_colors::OwoColorize;
use std::path::PathBuf;

use super::check_run::check_run;

const DEFAULT_LADDER_POLICY_REL: &str = "mens/config/eval-gates-ladder.yaml";
const DEFAULT_VOX_LANG_POLICY_REL: &str = "mens/config/eval-gates.yaml";

fn resolve_default_policy_path(workspace_root: Option<&std::path::Path>) -> PathBuf {
    let cwd_ladder = PathBuf::from(DEFAULT_LADDER_POLICY_REL);
    if cwd_ladder.is_file() {
        return cwd_ladder;
    }
    if let Some(root) = workspace_root {
        let ws_ladder = root.join(DEFAULT_LADDER_POLICY_REL);
        if ws_ladder.is_file() {
            return ws_ladder;
        }
        let ws_vox_lang = root.join(DEFAULT_VOX_LANG_POLICY_REL);
        if ws_vox_lang.is_file() {
            return ws_vox_lang;
        }
    }
    let cwd_vox_lang = PathBuf::from(DEFAULT_VOX_LANG_POLICY_REL);
    if cwd_vox_lang.is_file() {
        return cwd_vox_lang;
    }
    cwd_ladder
}

fn normalize_policy_label(
    policy_path: &std::path::Path,
    workspace_root: Option<&std::path::Path>,
) -> String {
    if let Some(root) = workspace_root
        && let Ok(rel) = policy_path.strip_prefix(root)
    {
        return rel.to_string_lossy().replace('\\', "/");
    }
    policy_path.display().to_string()
}

/// Run eval-gate and return exit code (0 = pass, 1 = fail).
///
/// Always writes `gate_receipt.json` to `run_dir` so orchestrators and A2A
/// consumers have a machine-readable record of the most recent gate run —
/// whether it passed or failed.
pub fn run_eval_gate(run_dir: PathBuf, policy_path: Option<PathBuf>) -> Result<i32> {
    let workspace_root = vox_corpus::training::contract::find_workspace_root();
    let policy_path =
        policy_path.unwrap_or_else(|| resolve_default_policy_path(workspace_root.as_deref()));
    let policy_label = normalize_policy_label(&policy_path, workspace_root.as_deref());
    if !policy_path.exists() {
        // Hard-fail: a missing policy file must never silently pass all gates.
        // Callers that intentionally want to skip gating should use VOX_MENS_SKIP_EVAL
        // or VOX_MENS_FORCE_TRAIN, not a non-existent policy path.
        eprintln!(
            "  {} Policy file not found: {} — gate aborted (fix --policy path)",
            "✗".red(),
            policy_label
        );
        return Ok(1);
    }

    eprintln!("{}", "╔══════════════════════════════════════════╗".cyan());
    eprintln!("{}", "║   Vox Mens — Eval Gate Check           ║".cyan());
    eprintln!("{}", "╚══════════════════════════════════════════╝".cyan());
    eprintln!("  Run dir: {}", run_dir.display());
    eprintln!("  Policy: {}", policy_label);
    eprintln!();

    let results = check_run(&run_dir, &policy_path)?;
    let mut failed_blocking = false;
    for r in &results {
        let icon = if r.passed {
            "✓".green().to_string()
        } else if r.block {
            "✗".red().to_string()
        } else {
            "⚠".yellow().to_string()
        };
        eprintln!("  {} {}: {}", icon, r.name, r.message);
        if !r.passed && r.block {
            failed_blocking = true;
        }
    }
    eprintln!();

    let overall_passed = !failed_blocking;
    if overall_passed {
        eprintln!("  {} All blocking gates passed.", "✓".green());
    } else {
        eprintln!("  {} Blocking gates failed.", "✗".red());
    }

    let policy_val = super::policy::load_policy_value(&policy_path)?;
    let hash_input = vox_eval::gate_state::policy_hash_input(&policy_val);
    let policy_blake3 = vox_crypto::hex_encode(&vox_crypto::secure_hash(&hash_input));

    let adapter_card_path = run_dir.join("adapter_card.json");
    let adapter_card: Option<serde_json::Value> = if adapter_card_path.is_file() {
        std::fs::read_to_string(&adapter_card_path)
            .ok()
            .and_then(|raw| serde_json::from_str(&raw).ok())
    } else {
        None
    };
    let adapter_sha256 = adapter_card.as_ref().and_then(|c| {
        c.get("adapter_sha256")
            .and_then(|s| s.as_str())
            .map(ToString::to_string)
    });
    let base_pin = adapter_card.as_ref().and_then(|c| {
        c.get("base_hf_id")
            .or_else(|| c.get("base_model"))
            .and_then(|s| s.as_str())
            .map(ToString::to_string)
    });

    let collateral_path = run_dir.join("collateral_damage_report.json");
    let collateral: Option<serde_json::Value> = if collateral_path.is_file() {
        std::fs::read_to_string(&collateral_path)
            .ok()
            .and_then(|raw| serde_json::from_str(&raw).ok())
    } else {
        None
    };

    let slice_blake3 = collateral
        .as_ref()
        .and_then(|c| c.get("slice_blake3").cloned())
        .unwrap_or(serde_json::json!({}));
    let grader = collateral
        .as_ref()
        .and_then(|c| {
            c.get("grader")
                .and_then(|s| s.as_str())
                .map(ToString::to_string)
        })
        .unwrap_or_else(|| vox_eval::qwen_reasoning::GRADER_ID.to_string());

    let decode_blake3 = if let Some(decode_obj) = collateral.as_ref().and_then(|c| c.get("decode"))
    {
        let mut canonical_decode = decode_obj.clone();
        if let Some(map) = canonical_decode.as_object_mut() {
            map.remove("batch_width");
            map.remove("batch_size");
        }
        let canonical_str = vox_eval::gate_state::canonical_json(&canonical_decode);
        Some(vox_crypto::hex_encode(&vox_crypto::secure_hash(
            canonical_str.as_bytes(),
        )))
    } else {
        None
    };

    // Write gate_receipt.json so orchestrators and A2A consumers can inspect
    // gate state without re-running the gate.  Always written (pass or fail)
    // so the receipt reflects the most-recent run.
    let receipt_path = run_dir.join("gate_receipt.json");
    let timestamp = {
        use std::time::{SystemTime, UNIX_EPOCH};
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0)
    };
    // Bind the policy's suite reports, their item files and scorer commit (empty for a suite-less policy).
    let bound_suites = workspace_root.as_deref().and_then(|root_dir| {
        vox_populi::mens::frozen_baselines::legacy_bound_inputs(
            &run_dir,
            root_dir,
            &vox_populi::mens::gate_policy::policy_suite_files(&policy_val),
        )
        .ok()
    });
    let mut receipt = serde_json::json!({
        "schema": vox_eval::gate_state::RECEIPT_SCHEMA,
        "timestamp_unix": timestamp,
        // The commit this binary was built from; only meaningful from a clean tree.
        "source_commit": env!("VOX_GIT_HASH"),
        "run_dir": run_dir.display().to_string(),
        "policy": policy_label,
        "policy_blake3": policy_blake3,
        "spoke": serde_json::Value::Null,
        "overall_passed": overall_passed,
        "gates": results.iter().map(|r| serde_json::json!({
            "name": r.name,
            "passed": r.passed,
            "block": r.block,
            "message": r.message,
        })).collect::<Vec<_>>(),
        "inputs": {
            "adapter_sha256": adapter_sha256,
            "base_pin": base_pin,
            "slice_blake3": slice_blake3,
            "grader": grader,
            "decode_blake3": decode_blake3,
            "suites": {},
            "datasets": []
        }
    });
    for (k, v) in bound_suites
        .as_ref()
        .and_then(|b| b.as_object())
        .into_iter()
        .flatten()
    {
        receipt["inputs"][k] = v.clone();
    }
    if let Ok(json) = serde_json::to_string_pretty(&receipt) {
        if let Err(e) = std::fs::write(&receipt_path, &json) {
            eprintln!("  ⚠ Could not write gate_receipt.json: {e}");
        } else {
            eprintln!("  Receipt: {}", receipt_path.display());
        }
    }

    let claimed_spokes: Vec<String> =
        match vox_populi::mens::tensor::domain_profiles::DomainProfilesFile::load(
            workspace_root.as_deref(),
        ) {
            Ok(profiles) => super::spokes_of_run(&run_dir, &profiles).0,
            Err(_) => Vec::new(),
        };

    // Every claimed spoke goes through the one fail-closed resolver (domain-profiles + base pin).
    let spoke_exit = workspace_root.as_deref().map_or(0, |root_dir| {
        super::check_relative::gate_claimed_spokes(
            &run_dir,
            root_dir,
            &claimed_spokes,
            None,
            super::check_relative::production_leakage,
        )
    });

    #[cfg(any(feature = "gpu", feature = "mens-hf-hub"))]
    {
        let root = workspace_root;
        let mut rows = vox_populi::mens::gate_policy::spoke_gate_rows(&run_dir, root.as_deref());
        rows = vox_populi::mens::gate_policy::applying_rows(&rows, &claimed_spokes);
        let spoke_gates = vox_eval::gate_state::spoke_gates_json(
            adapter_sha256.as_deref(),
            base_pin.as_deref(),
            &rows,
        );
        let spoke_gates_path = run_dir.join("spoke_gates.json");
        if let Ok(json) = serde_json::to_string_pretty(&spoke_gates) {
            let _ = std::fs::write(&spoke_gates_path, &json);
        }
        #[cfg(not(test))]
        {
            let sync_env = std::env::var(vox_populi::mens::hub_sync::HF_SYNC_ENV).ok();
            let ns_env = std::env::var(vox_populi::mens::hub_repo::NAMESPACE_ENV).ok();
            match vox_populi::mens::hub_sync::auto_sync_plan_for_gate(
                false,
                sync_env.as_deref(),
                ns_env.as_deref(),
                overall_passed,
                &rows,
            ) {
                vox_populi::mens::hub_sync::AutoSyncPlan::Skip { reason } => {
                    if overall_passed {
                        eprintln!("  {} {reason}", "⚠".yellow());
                    }
                }
                vox_populi::mens::hub_sync::AutoSyncPlan::RefreshCardsAndIndexOnly { reason } => {
                    eprintln!("  {} {reason}", "⚠".yellow());
                    if let Err(e) = vox_populi::mens::hub_sync::refresh_ladder_index_blocking(
                        root.as_deref(),
                        None,
                        false,
                    ) {
                        eprintln!("  {} HF index refresh failed: {e}", "⚠".yellow());
                    }
                }
                vox_populi::mens::hub_sync::AutoSyncPlan::PublishAndRefresh { spokes } => {
                    // HUBS-04/05: no publish without a passing live quantized-endpoint receipt.
                    let live_gate = super::live_promotion::require_live_endpoint_gate_for_publish(
                        &run_dir,
                        overall_passed,
                    );
                    if let Err(e) = &live_gate {
                        eprintln!("  {} HF publish refused: {e:#}", "✗".red());
                    }
                    for spoke in spokes.into_iter().filter(|_| live_gate.is_ok()) {
                        match vox_populi::mens::hub_sync::publish_adapter_run_dir_with_spoke_blocking(
                            &run_dir,
                            None,
                            false,
                            false,
                            spoke.as_deref(),
                        ) {
                            Ok(vox_populi::mens::hub_sync::PublishOutcome::Uploaded {
                                repo_id,
                                commit_oid,
                                version,
                                ..
                            }) => {
                                eprintln!(
                                    "  {} Auto-published adapter to Hugging Face Hub `{repo_id}` as {version} ({commit_oid})",
                                    "✓".green()
                                );
                            }
                            Ok(vox_populi::mens::hub_sync::PublishOutcome::SkippedUnchanged {
                                repo_id,
                                ..
                            }) => {
                                eprintln!(
                                    "  {} HF Hub `{repo_id}` already up-to-date (hash match; skipped upload)",
                                    "ℹ".cyan()
                                );
                            }
                            Err(e) => {
                                eprintln!("  {} HF auto-publish skipped: {e}", "⚠".yellow());
                            }
                        }
                    }
                    if let Err(e) = vox_populi::mens::hub_sync::refresh_ladder_index_blocking(
                        root.as_deref(),
                        None,
                        false,
                    ) {
                        eprintln!("  {} HF index refresh failed: {e}", "⚠".yellow());
                    }
                }
            }
        }
    }

    Ok(if overall_passed && spoke_exit == 0 {
        0
    } else {
        1
    })
}

#[cfg(test)]
mod tests {
    use super::run_eval_gate;

    #[test]
    fn a_missing_policy_fails_and_writes_no_receipt() {
        let dir = tempfile::tempdir().unwrap();
        let code = run_eval_gate(
            dir.path().to_path_buf(),
            Some(dir.path().join("absent.yaml")),
        )
        .unwrap();
        assert_eq!(code, 1);
        assert!(!dir.path().join("gate_receipt.json").exists());
    }

    #[test]
    fn receipt_v2() {
        let dir = tempfile::tempdir().unwrap();
        let policy_path = dir.path().join("policy.yaml");
        std::fs::write(&policy_path, "{}\n").unwrap();

        let code = run_eval_gate(dir.path().to_path_buf(), Some(policy_path.clone())).unwrap();
        assert_eq!(code, 0);

        let receipt_raw = std::fs::read_to_string(dir.path().join("gate_receipt.json")).unwrap();
        let receipt: serde_json::Value = serde_json::from_str(&receipt_raw).unwrap();

        assert_eq!(receipt["schema"], vox_eval::gate_state::RECEIPT_SCHEMA);
        let policy_val = super::super::policy::load_policy_value(&policy_path).unwrap();
        let hash_input = vox_eval::gate_state::policy_hash_input(&policy_val);
        let expected_hash = vox_crypto::hex_encode(&vox_crypto::secure_hash(&hash_input));
        assert_eq!(receipt["policy_blake3"], expected_hash);
        assert!(receipt.get("inputs").is_some());
    }

    #[test]
    #[cfg(feature = "gpu")]
    fn policy_hash_parity() {
        let root = vox_corpus::training::contract::find_workspace_root().unwrap();
        let ladder_rel = "mens/config/eval-gates-ladder.yaml";
        let ladder_path = root.join(ladder_rel);

        let policy_val = super::super::policy::load_policy_value(&ladder_path).unwrap();
        let hash_input = vox_eval::gate_state::policy_hash_input(&policy_val);
        let ml_cli_hash = vox_crypto::hex_encode(&vox_crypto::secure_hash(&hash_input));

        let populi_hash =
            vox_populi::mens::gate_policy::policy_blake3(Some(&root), ladder_rel).unwrap();
        assert_eq!(
            ml_cli_hash, populi_hash,
            "cross-crate policy hash must match"
        );
    }

    #[test]
    #[cfg(any(feature = "gpu", feature = "mens-hf-hub"))]
    fn spoke_gates_schema() {
        let dir = tempfile::tempdir().unwrap();
        let policy_path = dir.path().join("policy.yaml");
        std::fs::write(&policy_path, "{}\n").unwrap();

        let _ = run_eval_gate(dir.path().to_path_buf(), Some(policy_path)).unwrap();

        let spoke_gates_file = dir.path().join("spoke_gates.json");
        assert!(spoke_gates_file.exists());
        let raw = std::fs::read_to_string(&spoke_gates_file).unwrap();
        let val: serde_json::Value = serde_json::from_str(&raw).unwrap();

        let root = vox_corpus::training::contract::find_workspace_root().unwrap();
        let schema_path = root.join("contracts/mens/spoke-gate-state.v1.schema.json");
        let schema_str = std::fs::read_to_string(&schema_path).unwrap();
        let validator =
            vox_jsonschema_util::compile_validator_from_utf8(&schema_str, &schema_path).unwrap();

        assert!(vox_jsonschema_util::validate(&val, &validator, "spoke_gates.json").is_ok());

        // Deliberately invalid: state = "pass" instead of "passed"
        let mut invalid_val = val.clone();
        if let Some(rows) = invalid_val.get_mut("rows").and_then(|r| r.as_array_mut())
            && let Some(first) = rows.get_mut(0)
        {
            first["state"] = serde_json::json!("pass");
        }
        let bad_res =
            vox_jsonschema_util::validate(&invalid_val, &validator, "invalid spoke_gates.json");
        assert!(
            bad_res.is_err(),
            "document with invalid state `pass` must be rejected"
        );
    }

    #[test]
    fn receipt_schema() {
        let dir = tempfile::tempdir().unwrap();
        let policy_path = dir.path().join("policy.yaml");
        std::fs::write(&policy_path, "{}\n").unwrap();

        let _ = run_eval_gate(dir.path().to_path_buf(), Some(policy_path)).unwrap();

        let receipt_file = dir.path().join("gate_receipt.json");
        assert!(receipt_file.exists());
        let raw = std::fs::read_to_string(&receipt_file).unwrap();
        let val: serde_json::Value = serde_json::from_str(&raw).unwrap();

        let root = vox_corpus::training::contract::find_workspace_root().unwrap();
        let schema_path = root.join("contracts/mens/gate-receipt.v2.schema.json");
        let schema_str = std::fs::read_to_string(&schema_path).unwrap();
        let validator =
            vox_jsonschema_util::compile_validator_from_utf8(&schema_str, &schema_path).unwrap();

        assert!(vox_jsonschema_util::validate(&val, &validator, "gate_receipt.json").is_ok());

        // Deliberately invalid: removing policy_blake3
        let mut invalid_val = val.clone();
        invalid_val.as_object_mut().unwrap().remove("policy_blake3");
        let bad_res =
            vox_jsonschema_util::validate(&invalid_val, &validator, "invalid gate_receipt.json");
        assert!(
            bad_res.is_err(),
            "receipt without policy_blake3 must be rejected"
        );
    }

    #[test]
    fn default_policy_resolves_to_ladder_yaml() {
        let root = vox_corpus::training::contract::find_workspace_root().unwrap();
        let resolved = super::resolve_default_policy_path(Some(&root));
        assert!(
            resolved.ends_with("mens/config/eval-gates-ladder.yaml"),
            "expected default policy to resolve to ladder yaml, got {}",
            resolved.display()
        );
        assert_eq!(
            super::normalize_policy_label(&resolved, Some(&root)),
            "mens/config/eval-gates-ladder.yaml"
        );
    }

    #[test]
    #[cfg(feature = "gpu")]
    fn default_policy_hash_matches_ladder_ssot() {
        let dir = tempfile::tempdir().unwrap();
        let code = run_eval_gate(dir.path().to_path_buf(), None).unwrap();
        assert_eq!(code, 1, "empty run_dir must fail blocking ladder gates");
        let receipt_raw = std::fs::read_to_string(dir.path().join("gate_receipt.json")).unwrap();
        let receipt: serde_json::Value = serde_json::from_str(&receipt_raw).unwrap();
        assert_eq!(receipt["policy"], "mens/config/eval-gates-ladder.yaml");
        let root = vox_corpus::training::contract::find_workspace_root().unwrap();
        let expected_hash = vox_populi::mens::gate_policy::policy_blake3(
            Some(&root),
            "mens/config/eval-gates-ladder.yaml",
        )
        .unwrap();
        assert_eq!(receipt["policy_blake3"], expected_hash);
    }

    #[test]
    fn a_claimed_spoke_without_a_base_pin_gets_no_receipt_and_blocks() {
        let dir = tempfile::tempdir().unwrap();
        let policy_path = dir.path().join("policy.yaml");
        std::fs::write(&policy_path, "{}\n").unwrap();
        // No base pin in the card: no spoke can be judged, whatever the run directory is called.
        std::fs::write(
            dir.path().join("adapter_card.json"),
            serde_json::json!({
                "spokes": ["rust", "harness", "tool-selection", "argument-generation"]
            })
            .to_string(),
        )
        .unwrap();

        let code = run_eval_gate(dir.path().to_path_buf(), Some(policy_path)).unwrap();

        assert_eq!(code, 1);
        for spoke in ["rust", "harness", "tool-selection", "argument-generation"] {
            let path = dir.path().join(format!("gate_receipt.{spoke}.json"));
            assert!(!path.exists(), "{} must not be written", path.display());
        }
    }

    #[test]
    fn the_root_receipt_binds_the_policys_suite_reports_and_items() {
        let dir = tempfile::tempdir().unwrap();
        let policy_path = dir.path().join("policy.yaml");
        std::fs::write(
            &policy_path,
            "suites:\n  vox_lang_bench:\n    report_file: suite_report.vox_lang_bench.json\n    block: false\n",
        )
        .unwrap();
        std::fs::write(
            dir.path().join("suite_report.vox_lang_bench.json"),
            serde_json::json!({"schema": "vox_mens_suite_report_v1", "suite": "vox_lang_bench",
                "subject": "x", "n": 0, "passed": 0, "pass_rate": 0.0,
                "inputs": {"items": "mens/data/rust_bench/items.v1.jsonl", "scorer_commit": "abc"}})
            .to_string(),
        )
        .unwrap();

        let _ = run_eval_gate(dir.path().to_path_buf(), Some(policy_path)).unwrap();

        let raw = std::fs::read_to_string(dir.path().join("gate_receipt.json")).unwrap();
        let receipt: serde_json::Value = serde_json::from_str(&raw).unwrap();
        let bound = &receipt["inputs"]["suites"]["vox_lang_bench"];
        assert_eq!(bound["report_blake3"].as_str().unwrap().len(), 64);
        assert_eq!(bound["items_blake3"].as_str().unwrap().len(), 64);
        assert_eq!(receipt["inputs"]["scorer_commit"]["vox_lang_bench"], "abc");
    }

    #[test]
    fn a_suite_less_policy_binds_an_empty_suite_map() {
        let dir = tempfile::tempdir().unwrap();
        let policy_path = dir.path().join("policy.yaml");
        std::fs::write(&policy_path, "{}\n").unwrap();
        let _ = run_eval_gate(dir.path().to_path_buf(), Some(policy_path)).unwrap();
        let raw = std::fs::read_to_string(dir.path().join("gate_receipt.json")).unwrap();
        let receipt: serde_json::Value = serde_json::from_str(&raw).unwrap();
        assert_eq!(receipt["inputs"]["suites"], serde_json::json!({}));
    }
}
