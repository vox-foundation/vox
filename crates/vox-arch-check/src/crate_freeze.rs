//! Rule 21 — workspace freeze guard (policy: `crates/_frozen.md`).
//!
//! Every `crates/<name>/` directory that holds a `Cargo.toml` must be either a
//! `[crates]` row in `docs/src/architecture/layers.toml` or an entry in the
//! ADR-gated allowlist `contracts/ci/crate-freeze-allowlist.v1.json`. Each
//! allowlist entry must name an ADR file that exists. Directories without a
//! `Cargo.toml` (source-only trees embedded via `#[path]`, skill data) are not
//! crates and are ignored.

use std::collections::HashSet;
use std::path::Path;

use serde::Deserialize;

/// Repo-relative path of the ADR-gated allowlist.
pub const ALLOWLIST_REL: &str = "contracts/ci/crate-freeze-allowlist.v1.json";

#[derive(Debug, Deserialize)]
struct Allowlist {
    #[serde(default)]
    crates: Vec<AllowEntry>,
}

#[derive(Debug, Deserialize)]
struct AllowEntry {
    name: String,
    /// Repo-relative path of the ADR that approved the crate.
    adr: String,
}

/// Returns one message per violation; empty means the freeze holds.
///
/// `layers_crates` is the set of `[crates]` keys from `layers.toml`. A missing
/// allowlist file is treated as an empty allowlist.
pub fn check_crate_freeze(repo_root: &Path, layers_crates: &HashSet<String>) -> Vec<String> {
    let mut errs = Vec::new();
    let allow_path = repo_root.join(ALLOWLIST_REL);
    let allow = match std::fs::read_to_string(&allow_path) {
        Ok(body) => match serde_json::from_str::<Allowlist>(&body) {
            Ok(a) => a.crates,
            Err(e) => {
                errs.push(format!("{ALLOWLIST_REL}: parse error: {e}"));
                Vec::new()
            }
        },
        Err(_) => Vec::new(),
    };
    let mut allowed = HashSet::new();
    for entry in &allow {
        if entry.adr.trim().is_empty() || !repo_root.join(&entry.adr).is_file() {
            errs.push(format!(
                "{ALLOWLIST_REL}: `{}` names ADR `{}`, which does not exist (new crates need an accepted ADR; see crates/_frozen.md)",
                entry.name, entry.adr
            ));
            continue;
        }
        allowed.insert(entry.name.as_str());
    }

    let Ok(dir) = std::fs::read_dir(repo_root.join("crates")) else {
        return errs;
    };
    let mut names: Vec<String> = dir
        .flatten()
        .filter(|e| e.path().join("Cargo.toml").is_file())
        .filter_map(|e| e.file_name().to_str().map(str::to_string))
        .collect();
    names.sort();
    for name in names {
        if !layers_crates.contains(&name) && !allowed.contains(name.as_str()) {
            errs.push(format!(
                "crates/{name}/ is a crate that is in neither layers.toml [crates] nor {ALLOWLIST_REL}. \
                 The workspace is frozen: a new crate needs an ADR and an allowlist entry (see crates/_frozen.md)"
            ));
        }
    }
    errs
}
