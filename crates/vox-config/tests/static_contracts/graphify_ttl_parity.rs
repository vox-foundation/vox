//! Guard: the graphify staleness TTL has exactly one source of truth.
//!
//! `resolve_ttl_days` lets `VOX_GRAPHIFY_TTL_DAYS` override the contract value.
//! That is fine for an ad-hoc local run, but a workflow must not pin it. The test for that is
//! `graphify_ttl_is_not_pinned_by_a_workflow` in `vox-cli-ci`: here, every workflow change
//! would select this crate and almost every other one, because they depend on it.

use std::path::{Path, PathBuf};

fn repo_root() -> PathBuf {
    // crates/vox-config/ -> repo root
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .and_then(Path::parent)
        .expect("repo root")
        .to_path_buf()
}

#[test]
fn contract_ttl_is_the_value_every_caller_resolves() {
    // The invariant that the workflow guard protects: absent an env override, the
    // contract value is what every caller sees. Asserted through the pure
    // helper rather than by reading (or mutating) process env, which would
    // make this test order-dependent under the parallel test runner.
    let root = repo_root();
    let reg = vox_config::graphify::load_graphify_corpora(&root).expect("load contract");
    assert!(
        reg.ttl_days_default > 0,
        "contract ttl_days_default must be a real window"
    );
    // The relation the test name promises. Safe as written: this is its own test
    // binary and nothing in it touches VOX_GRAPHIFY_TTL_DAYS.
    assert_eq!(
        vox_config::graphify::resolve_ttl_days(reg.ttl_days_default),
        reg.ttl_days_default,
        "with the env var unset, resolve_ttl_days must return the contract value"
    );
    assert!(
        !vox_config::graphify::ttl_env_override_active(None),
        "with the env var unset the contract must be in control"
    );
    assert!(
        vox_config::graphify::ttl_env_override_active(Some("7")),
        "a pinned env value must register as an override"
    );
}
