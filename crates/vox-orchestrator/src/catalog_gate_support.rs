//! Fixtures for tests that need a run directory with a real, correctly bound gate receipt. Shared
//! with `vox-gui`'s tests through the `test-support` feature, because building a bound receipt needs
//! `vox-populi` and that crate must not gain a second consumer edge. A workspace holds only what the
//! 4B harness gate reads; the adapter card and suite reports come from the tracked
//! `contracts/reports/mens/v99-regate`. Callers own the directories (no `tempfile` here).

use std::path::{Path, PathBuf};

use serde_json::{Value, json};
use vox_populi::mens::{frozen_baselines, gate_flag, gate_policy};

pub const HARNESS: &str = "mens/config/eval-gates-harness.v2.yaml";
const SUITES: [&str; 7] = [
    "harness_combined",
    "agent_episodes",
    "vox_native",
    "skill_dispatch",
    "patch_edit",
    "injection_resist",
    "condense",
];
const TRACKED_4B: &str = "contracts/reports/mens/v99-regate/qwen35_4b";

pub fn real_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .ancestors()
        .nth(2)
        .unwrap()
        .to_path_buf()
}

fn copy_file(dest_root: &Path, rel: &str) {
    let to = dest_root.join(rel);
    std::fs::create_dir_all(to.parent().unwrap()).unwrap();
    std::fs::copy(real_root().join(rel), to).unwrap();
}

/// Fill `dest` with the policies, the frozen 4B base and the item files its gate hashes.
pub fn populate_workspace(dest: &Path) {
    let root = real_root();
    for rel in [
        "mens/config/domain-profiles.yaml",
        "mens/config/eval-gates-ladder.yaml",
        "mens/config/eval-gates.yaml",
        HARNESS,
        "mens/config/eval-gates-rust.v2.yaml",
        frozen_baselines::INDEX_REL,
    ] {
        copy_file(dest, rel);
    }
    let index = frozen_baselines::load_index(&root).unwrap();
    let pin = gate_policy::run_base_pin(&root.join(TRACKED_4B)).unwrap();
    let entry = frozen_baselines::entry_for_pin(&index, &pin).unwrap();
    for f in std::fs::read_dir(root.join(&entry.dir)).unwrap() {
        copy_file(
            dest,
            &format!("{}/{}", entry.dir, f.unwrap().file_name().to_string_lossy()),
        );
    }
    for item in entry.suites.values().flat_map(|s| &s.items) {
        copy_file(dest, item);
    }
}

/// `<ws>/mens/runs/<name>`: the tracked 4B card and reports (never a tracked receipt) plus the
/// artifacts that make the run listable.
pub fn stage_run(ws: &Path, name: &str) -> PathBuf {
    let run = ws.join("mens/runs").join(name);
    std::fs::create_dir_all(&run).unwrap();
    for f in std::fs::read_dir(real_root().join(TRACKED_4B)).unwrap() {
        let f = f.unwrap();
        let n = f.file_name().to_string_lossy().to_string();
        if n.starts_with("suite_report.") || n == "adapter_card.json" {
            std::fs::copy(f.path(), run.join(n)).unwrap();
        }
    }
    for n in [
        "tokenizer.json",
        "candle_qlora_adapter.safetensors",
        "adapter_manifest.json",
    ] {
        std::fs::write(run.join(n), b"").unwrap();
    }
    run
}

/// A harness receipt with `verdict` whose bound inputs are what the gate binds right now.
pub fn write_receipt(run: &Path, ws: &Path, verdict: &str) {
    let index = frozen_baselines::load_index(ws).unwrap();
    let pin = gate_policy::run_base_pin(run).unwrap();
    let entry = frozen_baselines::entry_for_pin(&index, &pin).unwrap();
    let names: Vec<String> = SUITES.iter().map(ToString::to_string).collect();
    let mut inputs = frozen_baselines::bound_inputs(run, ws, entry, &names).unwrap();
    let card: Value =
        serde_json::from_str(&std::fs::read_to_string(run.join("adapter_card.json")).unwrap())
            .unwrap();
    inputs["adapter_sha256"] = card["adapter_sha256"].clone();
    let receipt = json!({
        "schema": "vox_mens_gate_receipt_v2",
        "policy": HARNESS,
        "policy_blake3": gate_policy::policy_blake3(Some(ws), HARNESS).unwrap(),
        "spoke": "harness",
        "verdict": verdict,
        "verdict_reason": format!("test verdict {verdict}"),
        "overall_passed": verdict == "pass",
        "relative": {},
        "gates": [],
        "inputs": inputs,
    });
    std::fs::write(
        run.join("gate_receipt.harness.json"),
        serde_json::to_string_pretty(&receipt).unwrap(),
    )
    .unwrap();
}

/// A harness receipt as the retired per-size policy wrote it: judged by that policy, no bound
/// inputs, `overall_passed` true.
pub fn write_v98_receipt(run: &Path) {
    let retired = gate_flag::RETIRED_HARNESS_ROOT_POLICIES
        .iter()
        .find(|p| p.contains("v98"))
        .unwrap();
    std::fs::write(
        run.join("gate_receipt.harness.json"),
        json!({"policy": retired, "overall_passed": true}).to_string(),
    )
    .unwrap();
}
