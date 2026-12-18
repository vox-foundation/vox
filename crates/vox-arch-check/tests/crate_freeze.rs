//! Rule 21 (workspace freeze) — exercises `vox_arch_check::crate_freeze` against a
//! temp repo layout and asserts the live repo passes.

use std::collections::HashSet;
use std::fs;
use std::path::Path;

use vox_arch_check::crate_freeze::{ALLOWLIST_REL, check_crate_freeze};

fn add_crate(root: &Path, name: &str) {
    let dir = root.join("crates").join(name);
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join("Cargo.toml"), "[package]\n").unwrap();
}

fn write_allowlist(root: &Path, body: &str) {
    let p = root.join(ALLOWLIST_REL);
    fs::create_dir_all(p.parent().unwrap()).unwrap();
    fs::write(p, body).unwrap();
}

fn set(names: &[&str]) -> HashSet<String> {
    names.iter().map(|s| s.to_string()).collect()
}

#[test]
fn new_crate_outside_layers_and_allowlist_fails() {
    let tmp = tempfile::tempdir().unwrap();
    add_crate(tmp.path(), "vox-known");
    add_crate(tmp.path(), "vox-new");
    let errs = check_crate_freeze(tmp.path(), &set(&["vox-known"]));
    assert_eq!(errs.len(), 1, "{errs:?}");
    assert!(errs[0].contains("crates/vox-new/"), "{errs:?}");
}

#[test]
fn source_only_dir_without_manifest_is_ignored() {
    let tmp = tempfile::tempdir().unwrap();
    fs::create_dir_all(tmp.path().join("crates/vox-codegen-ts/src")).unwrap();
    assert!(check_crate_freeze(tmp.path(), &set(&[])).is_empty());
}

#[test]
fn allowlisted_crate_with_existing_adr_passes() {
    let tmp = tempfile::tempdir().unwrap();
    add_crate(tmp.path(), "vox-new");
    fs::create_dir_all(tmp.path().join("docs/src/adr")).unwrap();
    fs::write(tmp.path().join("docs/src/adr/099-vox-new.md"), "# ADR\n").unwrap();
    write_allowlist(
        tmp.path(),
        r#"{"crates":[{"name":"vox-new","adr":"docs/src/adr/099-vox-new.md"}]}"#,
    );
    assert!(check_crate_freeze(tmp.path(), &set(&[])).is_empty());
}

#[test]
fn allowlist_entry_with_missing_adr_fails_and_does_not_admit() {
    let tmp = tempfile::tempdir().unwrap();
    add_crate(tmp.path(), "vox-new");
    write_allowlist(
        tmp.path(),
        r#"{"crates":[{"name":"vox-new","adr":"docs/src/adr/404.md"}]}"#,
    );
    let errs = check_crate_freeze(tmp.path(), &set(&[]));
    assert_eq!(errs.len(), 2, "{errs:?}");
    assert!(errs.iter().any(|e| e.contains("404.md")), "{errs:?}");
}

#[test]
fn live_repo_respects_the_freeze() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let layers: toml::Value = toml::from_str(
        &fs::read_to_string(root.join("docs/src/architecture/layers.toml")).unwrap(),
    )
    .unwrap();
    let names: HashSet<String> = layers["crates"]
        .as_table()
        .unwrap()
        .keys()
        .cloned()
        .collect();
    let errs = check_crate_freeze(&root, &names);
    assert!(errs.is_empty(), "{errs:#?}");
}
