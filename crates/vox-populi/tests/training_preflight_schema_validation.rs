//! Emit [`TrainingPreflightRecord`] JSON validates against `contracts/mens/training-preflight.schema.json`.

#![cfg(feature = "mens-train")]

use jsonschema::Validator;
use serde_json::json;
use std::fs;
use std::path::PathBuf;

#[test]
fn training_preflight_record_validates_against_contract_schema() {
    let manifest_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let schema_path = manifest_dir.join("../../contracts/mens/training-preflight.schema.json");
    let schema_raw = fs::read_to_string(&schema_path)
        .unwrap_or_else(|e| panic!("read {}: {e}", schema_path.display()));
    let schema_val: serde_json::Value = serde_json::from_str(&schema_raw).expect("schema JSON");
    let compiled = Validator::new(&schema_val).expect("compile JSON Schema");

    let good = json!({
        "schema_version": "vox.mens.preflight.v0",
        "contract_digest": "sha256:test",
        "execution_kernel": "qlora",
        "notes": ["ok"]
    });
    compiled
        .validate(&good)
        .expect("valid preflight record must validate");

    let missing_digest = json!({
        "schema_version": "vox.mens.preflight.v0",
        "execution_kernel": "qlora"
    });
    assert!(
        compiled.validate(&missing_digest).is_err(),
        "schema should require contract_digest"
    );
}

#[test]
fn training_preflight_post_run_validates_and_a_malformed_one_is_rejected() {
    use vox_populi::mens::attempt_ledger::PreflightSnapshot;

    let manifest_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let schema_path = manifest_dir.join("../../contracts/mens/training-preflight.schema.json");
    let schema_val: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(schema_path).unwrap()).expect("schema JSON");
    let compiled = Validator::new(&schema_val).expect("compile JSON Schema");

    let snap = PreflightSnapshot {
        capped: true,
        run_status: "capped".into(),
        complete: false,
        clean: false,
        flags: vec!["incomplete_capped".into()],
        details: json!({"truncation": {"state": "unknown", "reason": "v1 stats"}}),
    };
    let base = json!({
        "schema_version": "vox.mens.preflight.v0",
        "contract_digest": "sha256:test",
        "execution_kernel": "qlora",
    });
    let mut good = base.clone();
    good["post_run"] = serde_json::to_value(&snap).unwrap();
    compiled
        .validate(&good)
        .expect("a post_run snapshot must validate");

    let mut clean_string = good.clone();
    clean_string["post_run"]["clean"] = json!("yes");
    assert!(
        compiled.validate(&clean_string).is_err(),
        "clean must be a boolean"
    );
    let mut no_flags = good.clone();
    no_flags["post_run"]
        .as_object_mut()
        .unwrap()
        .remove("flags");
    assert!(compiled.validate(&no_flags).is_err(), "flags is required");
    compiled.validate(&base).expect("post_run stays optional");
}
