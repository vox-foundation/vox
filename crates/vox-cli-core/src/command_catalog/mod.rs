//! Shared command catalog types, bundled snapshot, execution gating, and rendering.

use std::collections::BTreeMap;
use std::sync::OnceLock;

use clap::ValueEnum;
use serde::{Deserialize, Serialize};

pub use crate::catalog_tier::{CatalogTier, tier_for_path};

mod gate;
mod render;

pub use gate::*;
pub use render::*;

#[derive(Clone, Copy, Debug, Eq, PartialEq, ValueEnum)]
pub enum CatalogFormat {
    Text,
    Json,
}

/// Typed argument kind for GUI form generation, derived from the clap action.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ArgValueKind {
    /// Boolean flag (clap `SetTrue`/`SetFalse`) — presence-only, no value.
    Flag,
    /// Takes one or more values (clap `Set`/`Append`).
    Value,
    /// Repeatable counter (clap `Count`), e.g. `-vvv`.
    Count,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CommandCatalogArgument {
    pub name: String,
    pub short: Option<char>,
    pub long: Option<String>,
    pub help: Option<String>,
    pub required: bool,
    pub takes_value: bool,
    /// Typed argument kind for GUI form generation (flag vs value vs count).
    pub value_kind: ArgValueKind,
    /// Enumerated accepted values (clap `value_enum` / possible values); empty when unconstrained.
    #[serde(default)]
    pub possible_values: Vec<String>,
    /// Default values clap applies when the argument is omitted; empty when none.
    #[serde(default)]
    pub default_values: Vec<String>,
}

/// Execution safety profile for GUI form execution (`execute_command` awaits `.output().await`).
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ExecutionProfile {
    /// Bounded command that exits cleanly without TTY or persistent listener.
    Oneshot,
    /// Requires an interactive terminal / PTY (`vox term` / Scriptorium Console).
    InteractiveTty,
    /// Long-lived server/watcher/daemon; must use supervised IPC or terminal, never `execute_command`.
    LongLivedDaemon,
    /// Reads sensitive input from stdin (e.g. `vox secrets set`).
    StdinSecret,
}

/// Deterministic classifier mapping a CLI path to its [`ExecutionProfile`].
pub fn classify_execution_profile(path: &[String]) -> ExecutionProfile {
    let joined = path.join(" ");
    match joined.as_str() {
        "repl" | "term" | "shell repl" => ExecutionProfile::InteractiveTty,
        "serve"
        | "lsp"
        | "mcp"
        | "dev"
        | "share"
        | "mens serve"
        | "mens watch-telemetry"
        | "mens watch"
        | "populi serve"
        | "populi node"
        | "orchestrator serve" => ExecutionProfile::LongLivedDaemon,
        "secrets set" => ExecutionProfile::StdinSecret,
        _ => ExecutionProfile::Oneshot,
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CommandCatalogEntry {
    pub path: Vec<String>,
    pub command: String,
    pub about: String,
    pub aliases: Vec<String>,
    pub has_subcommands: bool,
    pub compiled_in: bool,
    pub source_group: String,
    pub feature_gate: Option<String>,
    pub tier: CatalogTier,
    pub execution_profile: ExecutionProfile,
    /// Transport-independent capability id (`cli.*`) when `contracts/capability` loads.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub capability_id: Option<String>,
    #[serde(default)]
    pub arguments: Vec<CommandCatalogArgument>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CommandCatalog {
    pub generated_from: String,
    pub entries: Vec<CommandCatalogEntry>,
}

/// Minimal destructive CLI row stored in the bundled snapshot for GUI gating.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DestructiveCliRow {
    pub id: String,
    pub path: Vec<String>,
}

/// Snapshot emitted by `vox-cli` tests and embedded in `vox-cli-core` so
/// consumers like `vox-gui` do not need to link `vox-cli`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CommandCatalogSnapshot {
    pub catalog: CommandCatalog,
    /// Canonical path joined by `" "` mapped to clap alias spellings.
    pub aliases: BTreeMap<String, Vec<String>>,
    pub destructive_cli_rows: Vec<DestructiveCliRow>,
}

/// Top-level command groups that exist only behind a compile-time feature gate and are therefore
/// absent from a default (non-`dei`) binary's clap command tree.
pub fn feature_gated_group_names() -> Vec<(&'static str, &'static str)> {
    vec![
        ("dei", "dei"),
        ("visus", "dei"),
        ("safety", "dei"),
        ("attention", "dei"),
    ]
}

/// Snapshot JSON generated from `vox-cli`'s clap tree and destructive capability index.
pub const EMBEDDED_COMMAND_CATALOG_JSON: &str = include_str!("command-catalog.v1.json");

/// Parse and cache [`EMBEDDED_COMMAND_CATALOG_JSON`].
#[must_use]
pub fn bundled_snapshot() -> &'static CommandCatalogSnapshot {
    static SNAPSHOT: OnceLock<CommandCatalogSnapshot> = OnceLock::new();
    SNAPSHOT.get_or_init(|| {
        serde_json::from_str(EMBEDDED_COMMAND_CATALOG_JSON)
            .expect("embedded command-catalog.v1.json must parse")
    })
}

/// Return a cloned [`CommandCatalog`] from the embedded snapshot.
#[must_use]
pub fn build_catalog() -> CommandCatalog {
    bundled_snapshot().catalog.clone()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn classify_execution_profile_identifies_special_commands() {
        let sv = |s: &[&str]| s.iter().map(|v| (*v).to_string()).collect::<Vec<_>>();
        assert_eq!(
            classify_execution_profile(&sv(&["term"])),
            ExecutionProfile::InteractiveTty
        );
        assert_eq!(
            classify_execution_profile(&sv(&["mens", "serve"])),
            ExecutionProfile::LongLivedDaemon
        );
        assert_eq!(
            classify_execution_profile(&sv(&["secrets", "set"])),
            ExecutionProfile::StdinSecret
        );
        assert_eq!(
            classify_execution_profile(&sv(&["check"])),
            ExecutionProfile::Oneshot
        );
    }

    #[test]
    fn feature_gated_group_names_lists_dei_groups() {
        let groups = feature_gated_group_names();
        assert_eq!(groups.len(), 4);
        assert!(groups.contains(&("dei", "dei")));
    }

    #[test]
    fn bundled_snapshot_and_build_catalog_parse() {
        let snap = bundled_snapshot();
        let cat = build_catalog();
        assert_eq!(cat, snap.catalog);
        assert_eq!(cat.generated_from, "clap::CommandFactory(VoxCliRoot)");
    }
}
