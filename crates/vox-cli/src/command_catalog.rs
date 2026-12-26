use std::collections::HashSet;
use std::path::Path;

use clap::{Command, CommandFactory, ValueEnum};
use serde::Serialize;

use crate::command_contract;

#[derive(Clone, Copy, Debug, Eq, PartialEq, ValueEnum)]
pub enum CatalogFormat {
    Text,
    Json,
}

pub use vox_cli_core::catalog_tier::{CatalogTier, tier_for_path};

/// Typed argument kind for GUI form generation, derived from the clap action.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ArgValueKind {
    /// Boolean flag (clap `SetTrue`/`SetFalse`) — presence-only, no value.
    Flag,
    /// Takes one or more values (clap `Set`/`Append`).
    Value,
    /// Repeatable counter (clap `Count`), e.g. `-vvv`.
    Count,
}

#[derive(Debug, Clone, Serialize)]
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
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize)]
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

#[derive(Debug, Clone, Serialize)]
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

#[derive(Debug, Clone, Serialize)]
pub struct CommandCatalog {
    pub generated_from: String,
    pub entries: Vec<CommandCatalogEntry>,
}

/// Top-level command groups that exist only behind a compile-time feature gate and are therefore
/// absent from a default (non-`dei`) binary's clap command tree.
///
/// `build_catalog()` reflects over `VoxCliRoot::command()`, which is built at compile time, so
/// `#[cfg(feature = "dei")]` clap variants (`crates/vox-cli/src/lib.rs`) are invisible to any
/// consumer derived from the catalog (e.g. the GUI surface-registry gate). Callers that must
/// reason about the *full* command surface — not just what this build compiled in — should union
/// these `(group, feature)` pairs with the compiled groups.
///
/// Returns `(group_name, feature_flag)` pairs. The names are the clap-derived (lowercased)
/// top-level command names.
pub fn feature_gated_group_names() -> Vec<(&'static str, &'static str)> {
    // Hand-listed: these are `#[cfg(feature = "dei")]` top-level variants in `lib.rs`. They are
    // not enumerated as top-level rows in the command registry (only `dei` itself is), so we can't
    // derive the full set from `command_contract::merged_feature_gate`. The
    // `feature_gated_group_names_are_real_commands` test pins them to actual clap variants when
    // the `dei` feature is compiled in, guarding against drift.
    vec![
        ("dei", "dei"),
        ("visus", "dei"),
        ("safety", "dei"),
        ("attention", "dei"),
    ]
}

pub fn build_catalog() -> CommandCatalog {
    let root = crate::VoxCliRoot::command();
    let mut entries = Vec::new();
    // Iterative DFS (rather than a recursive walk) to keep our own stack usage flat over the
    // deep `vox` command tree. Note: clap's internal recursive build of that tree inside
    // `command()` above is the dominant stack consumer — see `run_on_big_stack` (test-only),
    // which works around the default ~2 MiB libtest worker-thread stack on Windows.
    let mut stack: Vec<(&Command, Vec<String>)> = Vec::new();
    let top: Vec<_> = root.get_subcommands().collect();
    for sub in top.into_iter().rev() {
        stack.push((sub, vec![sub.get_name().to_string()]));
    }
    while let Some((cmd, path)) = stack.pop() {
        push_catalog_entry(cmd, &path, &mut entries);
        let children: Vec<_> = cmd.get_subcommands().collect();
        for sub in children.into_iter().rev() {
            let mut child_path = path.clone();
            child_path.push(sub.get_name().to_string());
            stack.push((sub, child_path));
        }
    }
    entries.sort_by(|a, b| a.path.cmp(&b.path));
    let repo_root = vox_repository::resolve_repo_root_for_ci();
    apply_capability_ids(&mut entries, &repo_root);
    CommandCatalog {
        generated_from: "clap::CommandFactory(VoxCliRoot)".to_string(),
        entries,
    }
}

fn apply_capability_ids(entries: &mut [CommandCatalogEntry], repo_root: &Path) {
    let Ok(doc) = vox_capability_registry::load_document(repo_root) else {
        return;
    };
    let exempt: HashSet<Vec<String>> = doc
        .exemptions
        .as_ref()
        .map(|e| e.cli_paths.iter().cloned().collect())
        .unwrap_or_default();
    for e in entries.iter_mut() {
        if exempt.contains(&e.path) {
            e.capability_id = None;
            continue;
        }
        e.capability_id = Some(vox_capability_registry::implicit_cli_capability_id(&e.path));
    }
}

pub fn render_text(entries: &[CommandCatalogEntry]) -> String {
    let mut out = String::new();
    out.push_str("Vox command catalog (clap-derived)\n");
    out.push_str("Command | Tier | Description\n");
    out.push_str("------- | ---- | -----------\n");
    for e in entries {
        let tier = match e.tier {
            CatalogTier::Recommended => "recommended",
            CatalogTier::Advanced => "advanced",
            CatalogTier::FeatureGated => "feature_gated",
        };
        out.push_str(&format!(
            "{} | {} | {}\n",
            e.command,
            tier,
            sanitize_about(&e.about)
        ));
    }
    out
}

/// Renders dynamic Nushell completion signatures (`extern "vox" [...]` and `extern "vox <subcommand>" [...]`).
pub fn render_nushell_completions(catalog: &CommandCatalog) -> String {
    let mut out = String::new();
    out.push_str("# Nushell completions for vox\n");
    out.push_str("# Generated dynamically by vox completions nushell\n\n");

    // Root command declaration
    out.push_str("extern \"vox\" [\n");
    out.push_str("    --help(-h) # Display help for vox\n");
    out.push_str("    --version(-V) # Display version for vox\n");
    out.push_str("]\n\n");

    for entry in &catalog.entries {
        if !entry.compiled_in {
            continue;
        }
        let full_cmd = format!("vox {}", entry.path.join(" "));
        if !entry.about.is_empty() {
            out.push_str(&format!("# {}\n", entry.about.replace('\n', " ").trim()));
        }
        out.push_str(&format!("extern \"{}\" [\n", full_cmd));

        let mut has_help = false;
        for arg in &entry.arguments {
            if arg.name == "help" || arg.long.as_deref() == Some("help") {
                has_help = true;
            }

            let mut line = String::from("    ");
            if let Some(long) = &arg.long {
                line.push_str(&format!("--{}", long));
                if let Some(short) = arg.short {
                    line.push_str(&format!("(-{})", short));
                }
                if arg.takes_value {
                    line.push_str(": string");
                }
            } else {
                let safe_name = arg.name.to_lowercase().replace('-', "_");
                line.push_str(&safe_name);
                if !arg.required {
                    line.push('?');
                }
                line.push_str(": string");
            }

            if let Some(help) = &arg.help {
                line.push_str(&format!(" # {}", help.replace('\n', " ").trim()));
            }
            line.push('\n');
            out.push_str(&line);
        }

        if !has_help {
            out.push_str("    --help(-h) # Display help\n");
        }

        out.push_str("]\n\n");
    }

    out
}

pub fn select_entries(
    all_entries: Vec<CommandCatalogEntry>,
    recommended_only: bool,
    include_nested: bool,
) -> Vec<CommandCatalogEntry> {
    all_entries
        .into_iter()
        .filter(|e| include_nested || e.path.len() == 1)
        .filter(|e| !recommended_only || e.tier == CatalogTier::Recommended)
        .collect()
}

/// Filter and rank `entries` by fuzzy match against `pattern`.
///
/// Matches against the command path joined as a string (e.g. `"vox shell check"`)
/// and the `about` description.  Returns entries sorted by descending score with
/// zero-score (no match) entries excluded.
///
/// When the `fuzzy-search` feature is disabled, falls back to a case-insensitive
/// substring filter so call-sites work unconditionally.
/// Build the single searchable string for an entry.
/// Includes command path, all aliases, and the about text so that e.g.
/// searching `"fab"` surfaces `vox fabrica` (alias: `fab`).
#[cfg(feature = "fuzzy-search")]
fn entry_search_key(e: &CommandCatalogEntry) -> String {
    if e.aliases.is_empty() {
        format!("{} — {}", e.command, e.about)
    } else {
        format!("{} ({}) — {}", e.command, e.aliases.join(", "), e.about)
    }
}

/// Filter and rank `entries` by fuzzy match against `pattern`.
///
/// Candidates are built from `command`, all `aliases`, and `about` so that
/// alias-only matches (e.g. `"fab"` → `vox fabrica`) are surfaced.
/// Returns entries sorted by descending score; zero-score entries excluded.
///
/// Falls back to case-insensitive substring filter when `fuzzy-search` is disabled.
pub fn search_entries(
    entries: Vec<CommandCatalogEntry>,
    pattern: &str,
) -> Vec<CommandCatalogEntry> {
    search_entries_scored(entries, pattern)
        .into_iter()
        .map(|s| s.entry)
        .collect()
}

/// A search hit carrying both the matched entry and its match score.
///
/// `score` is non-zero when the `fuzzy-search` feature is enabled (nucleo
/// score; higher = better match) and `0` for the substring-fallback path
/// (where ordering is preserved from the input).
#[derive(Debug, Clone, Serialize)]
pub struct SearchResult {
    pub entry: CommandCatalogEntry,
    pub score: u32,
    /// Which field the pattern matched against ("command", "alias", or "about").
    /// Best-effort: only populated by the substring-fallback path; the fuzzy
    /// path scores against a concatenated key so it cannot attribute precisely.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub matched_via: Option<String>,
}

/// Same as [`search_entries`] but returns scores and match attribution for
/// JSON output and richer rendering.
pub fn search_entries_scored(
    entries: Vec<CommandCatalogEntry>,
    pattern: &str,
) -> Vec<SearchResult> {
    if pattern.is_empty() {
        return entries
            .into_iter()
            .map(|entry| SearchResult {
                entry,
                score: 0,
                matched_via: None,
            })
            .collect();
    }

    #[cfg(feature = "fuzzy-search")]
    {
        let mut matcher = crate::fuzzy::FuzzyMatcher::new();
        let candidates: Vec<String> = entries.iter().map(entry_search_key).collect();
        matcher
            .rank(pattern, &candidates)
            .into_iter()
            .map(|(idx, score)| SearchResult {
                entry: entries[idx].clone(),
                score,
                matched_via: None,
            })
            .collect()
    }

    #[cfg(not(feature = "fuzzy-search"))]
    {
        let pat = pattern.to_ascii_lowercase();
        entries
            .into_iter()
            .filter_map(|entry| {
                let matched_via = if entry.command.to_ascii_lowercase().contains(&pat) {
                    Some("command".to_owned())
                } else if entry
                    .aliases
                    .iter()
                    .any(|a| a.to_ascii_lowercase().contains(&pat))
                {
                    Some("alias".to_owned())
                } else if entry.about.to_ascii_lowercase().contains(&pat) {
                    Some("about".to_owned())
                } else {
                    return None;
                };
                Some(SearchResult {
                    entry,
                    score: 0,
                    matched_via,
                })
            })
            .collect()
    }
}

/// JSON wrapper for search-mode output (richer than [`CommandCatalog`]).
#[derive(Debug, Clone, Serialize)]
pub struct SearchOutput {
    pub generated_from: String,
    pub pattern: String,
    pub match_count: usize,
    pub results: Vec<SearchResult>,
}

/// Render search results with alias context shown inline.
///
/// Differs from [`render_text`] in that the aliases column is included so users
/// can see which alias triggered the match.
pub fn render_search_results(entries: &[CommandCatalogEntry], pattern: &str) -> String {
    let mut out = String::new();
    out.push_str(&format!(
        "Search results for {:?} ({} match{})\n",
        pattern,
        entries.len(),
        if entries.len() == 1 { "" } else { "es" }
    ));
    out.push_str("Command | Aliases | Tier | Description\n");
    out.push_str("------- | ------- | ---- | -----------\n");
    for e in entries {
        let tier = match e.tier {
            CatalogTier::Recommended => "recommended",
            CatalogTier::Advanced => "advanced",
            CatalogTier::FeatureGated => "feature_gated",
        };
        let aliases = if e.aliases.is_empty() {
            "-".to_owned()
        } else {
            e.aliases.join(", ")
        };
        out.push_str(&format!(
            "{} | {} | {} | {}\n",
            e.command,
            aliases,
            tier,
            sanitize_about(&e.about)
        ));
    }
    out
}

fn push_catalog_entry(cmd: &Command, path: &[String], out: &mut Vec<CommandCatalogEntry>) {
    let feature_gate = command_contract::merged_feature_gate(path);
    let tier = tier_for_path(path, feature_gate.is_some());
    out.push(CommandCatalogEntry {
        command: format!("vox {}", path.join(" ")),
        about: cmd
            .get_about()
            .map(|s| s.to_string())
            .unwrap_or_else(|| "(no description)".to_string()),
        aliases: collect_aliases(cmd),
        has_subcommands: cmd.has_subcommands(),
        compiled_in: true,
        source_group: command_contract::catalog_source_group(path),
        feature_gate,
        path: path.to_vec(),
        tier,
        execution_profile: classify_execution_profile(path),
        capability_id: None,
        arguments: cmd
            .get_arguments()
            .map(|arg| {
                let action = arg.get_action();
                let value_kind = match action {
                    clap::ArgAction::SetTrue | clap::ArgAction::SetFalse => ArgValueKind::Flag,
                    clap::ArgAction::Count => ArgValueKind::Count,
                    _ => ArgValueKind::Value,
                };
                CommandCatalogArgument {
                    name: arg.get_id().to_string(),
                    short: arg.get_short(),
                    long: arg.get_long().map(|s| s.to_string()),
                    help: arg.get_help().map(|s| s.to_string()),
                    required: arg.is_required_set(),
                    takes_value: matches!(action, clap::ArgAction::Set | clap::ArgAction::Append),
                    value_kind,
                    possible_values: arg
                        .get_possible_values()
                        .iter()
                        .map(|pv| pv.get_name().to_string())
                        .collect(),
                    default_values: arg
                        .get_default_values()
                        .iter()
                        .map(|v| v.to_string_lossy().into_owned())
                        .collect(),
                }
            })
            .collect(),
    });
}

fn collect_aliases(cmd: &Command) -> Vec<String> {
    let mut aliases: Vec<String> = cmd.get_all_aliases().map(ToString::to_string).collect();
    aliases.sort();
    aliases.dedup();
    aliases
}

fn sanitize_about(about: &str) -> String {
    about.replace('\n', " ").trim().to_string()
}

/// Prefix of the refusal `gate_execution` returns for a destructive invocation without consent
/// (D-03). The TS mirror lives in `crates/vox-gui/ui/src/lib/capabilityRun.ts`; plan 06.3-09 adds
/// a parity test that reads this literal.
pub const CONFIRMATION_REQUIRED_PREFIX: &str = "confirmation_required: ";

/// The GUI Catalog form -> CLI argv contract: `path`, then the structured `args` object
/// (flags / `__positionals` / `__flags`), then raw `__argv` tokens (D-16: both reach the CLI).
#[must_use]
pub fn form_argv(path: Vec<String>, args: &serde_json::Value) -> Vec<String> {
    use serde_json::Value;
    let mut out = path;
    if let Value::Object(map) = args {
        for (k, v) in map {
            match k.as_str() {
                "__argv" => continue,
                "__positionals" => {
                    if let Value::Array(values) = v {
                        for value in values {
                            if let Some(s) = value.as_str() {
                                out.push(s.to_string());
                            } else if !value.is_null() {
                                out.push(value.to_string());
                            }
                        }
                    }
                    continue;
                }
                "__flags" => {
                    if let Value::Array(flags) = v {
                        out.extend(
                            flags
                                .iter()
                                .filter_map(Value::as_str)
                                .map(|f| format!("--{f}")),
                        );
                    }
                    continue;
                }
                _ => {}
            }
            let flag = format!("--{}", k.replace('_', "-"));
            match v {
                Value::Null | Value::Bool(true) => out.push(flag),
                Value::String(s) if s.is_empty() => out.push(flag),
                Value::String(s) => out.extend([flag, s.clone()]),
                Value::Bool(false) => {}
                Value::Array(items) => {
                    for item in items {
                        out.push(flag.clone());
                        if let Some(s) = item.as_str() {
                            out.push(s.to_string());
                        } else if !item.is_null() {
                            out.push(item.to_string());
                        }
                    }
                }
                other => out.extend([flag, other.to_string()]),
            }
        }
    }
    // D-16: raw `__argv` tokens are appended AFTER the structured args, never instead of them.
    if let Some(argv) = args.get("__argv").and_then(Value::as_array) {
        out.extend(
            argv.iter()
                .filter_map(Value::as_str)
                .filter(|t| !t.trim().is_empty())
                .map(str::to_string),
        );
    }
    out
}

/// Id returned by the gate when the alias table could not be built: fail closed.
pub const UNRESOLVED_ALIAS_ID: &str = "cli.unresolved";

/// Aliases hidden behind a `#[cfg(feature = ...)]` variant are invisible to the compiled clap
/// tree, but the sidecar binary may include them (e.g. `dei` -> `orchestrator`). Hand-listed;
/// `gated_variant_aliases_in_source_are_all_known` fails when an alias in `lib.rs` / `ext.rs` is
/// in neither the compiled tree nor this list. Entries are (canonical path, alias).
const GATED_ALIAS_SUPPLEMENT: &[(&[&str], &str)] = &[
    (&["recensio"], "rec"),
    (&["gamify"], "ludus"),
    (&["gui"], "axis"),
    (&["bundle-app"], "bapp"),
    (&["dei"], "orchestrator"),
    (&["openclaw"], "oc"),
    (&["ext", "openclaw"], "oc"),
];

/// CR-01: every clap alias in the command tree, keyed by the canonical path of the command it
/// names, plus [`GATED_ALIAS_SUPPLEMENT`]. Built once, on a big-stack thread (clap's recursive
/// build of this tree overflows a default async-worker stack). `None` means it could not be built.
fn cli_aliases() -> Option<&'static vox_capability_registry::CliAliases> {
    static TABLE: std::sync::OnceLock<Option<vox_capability_registry::CliAliases>> =
        std::sync::OnceLock::new();
    TABLE
        .get_or_init(|| {
            std::thread::Builder::new()
                .stack_size(32 * 1024 * 1024)
                .spawn(build_alias_table)
                .ok()?
                .join()
                .ok()
        })
        .as_ref()
}

fn build_alias_table() -> vox_capability_registry::CliAliases {
    let mut table = vox_capability_registry::CliAliases::new();
    let root = crate::VoxCliRoot::command();
    let mut stack: Vec<(&Command, Vec<String>)> = root
        .get_subcommands()
        .map(|sub| (sub, vec![sub.get_name().to_string()]))
        .collect();
    while let Some((cmd, path)) = stack.pop() {
        let aliases: Vec<String> = cmd.get_all_aliases().map(str::to_string).collect();
        if !aliases.is_empty() {
            table.insert(path.clone(), aliases);
        }
        for sub in cmd.get_subcommands() {
            let mut child = path.clone();
            child.push(sub.get_name().to_string());
            stack.push((sub, child));
        }
    }
    for (path, alias) in GATED_ALIAS_SUPPLEMENT {
        let entry = table
            .entry(path.iter().map(|s| (*s).to_string()).collect())
            .or_default();
        if !entry.iter().any(|a| a == alias) {
            entry.push((*alias).to_string());
        }
    }
    table
}

/// Id of the destructive index row the effective `argv` walks to, if any (D-15). Clap aliases
/// resolve to their canonical path (CR-01); if the alias table is unavailable the gate fails closed.
#[must_use]
pub fn destructive_cli_id(argv: &[String]) -> Option<String> {
    destructive_cli_id_with(argv, cli_aliases())
}

fn destructive_cli_id_with(
    argv: &[String],
    aliases: Option<&vox_capability_registry::CliAliases>,
) -> Option<String> {
    let Some(aliases) = aliases else {
        return Some(UNRESOLVED_ALIAS_ID.to_string());
    };
    vox_capability_registry::bundled_index()
        .confirmation_required_with(argv, aliases)
        .map(|r| r.id.clone())
}

/// D-03 consent gate: refuse a destructive invocation unless `confirmed == Some(true)`.
///
/// # Errors
/// `confirmation_required: <row id>` when the argv is destructive and not confirmed.
pub fn gate_execution(argv: &[String], confirmed: Option<bool>) -> Result<(), String> {
    if confirmed != Some(true)
        && let Some(id) = destructive_cli_id(argv)
    {
        return Err(format!("{CONFIRMATION_REQUIRED_PREFIX}{id}"));
    }
    Ok(())
}

/// The single pre-spawn step of `execute_command` (WR-02): assemble the argv and apply the D-03
/// consent gate. The GUI sidecar spawn takes its argv only from here, so it cannot be reached with
/// an ungated invocation; `execute.rs` has a source tripwire that it keeps calling this.
///
/// # Errors
/// `confirmation_required: <row id>` when the argv is destructive and not confirmed.
pub fn prepare_execution(
    path: Vec<String>,
    args: &serde_json::Value,
    confirmed: Option<bool>,
) -> Result<Vec<String>, String> {
    let argv = form_argv(path, args);
    gate_execution(&argv, confirmed)?;
    Ok(argv)
}

/// Run `f` on a worker thread with a large (32 MiB) stack and return its result.
///
/// `build_catalog()` and `VoxCliRoot::command()` trigger clap's *recursive* build
/// of vox's large, deeply-nested command tree. That recursion exceeds the default
/// ~2 MiB libtest worker-thread stack on Windows, aborting the whole
/// `cargo test -p vox-cli --lib` process with `STATUS_STACK_OVERFLOW` (0xc00000fd)
/// and masking every other test result. (It is depth-driven, not parallelism: a
/// single-threaded run overflows on the first catalog test too.)
///
/// Production is unaffected — `vox commands` / `vox ci …` call these on the main
/// thread, which has an ample stack. Only libtest worker threads are too small,
/// so the bump lives here in test-only code rather than changing the catalog
/// builder. The recursion itself is inside `clap` (third-party), so a larger
/// stack is the appropriate lever. Scoped so callers may borrow locals; a panic
/// inside `f` (e.g. an assertion) is re-raised here so test output is preserved.
#[cfg(test)]
pub(crate) fn run_on_big_stack<T, F>(f: F) -> T
where
    F: FnOnce() -> T + Send,
    T: Send,
{
    std::thread::scope(|scope| {
        let handle = std::thread::Builder::new()
            .stack_size(32 * 1024 * 1024)
            .spawn_scoped(scope, f)
            .expect("spawn big-stack test thread");
        match handle.join() {
            Ok(value) => value,
            Err(payload) => std::panic::resume_unwind(payload),
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn build_catalog_has_expected_top_level_commands() {
        let catalog = run_on_big_stack(build_catalog);
        let commands: Vec<&str> = catalog
            .entries
            .iter()
            .filter(|e| e.path.len() == 1)
            .map(|e| e.path[0].as_str())
            .collect();
        for required in ["build", "check", "run", "doctor", "commands", "ci"] {
            assert!(
                commands.contains(&required),
                "missing top-level `{required}`; got {commands:?}"
            );
        }
    }

    #[test]
    fn feature_gated_group_names_returns_dei_groups() {
        let names: Vec<&str> = feature_gated_group_names()
            .into_iter()
            .map(|(g, _)| g)
            .collect();
        for g in ["dei", "visus", "safety", "attention"] {
            assert!(names.contains(&g), "missing feature-gated group {g:?}");
        }
        for (_, feat) in feature_gated_group_names() {
            assert_eq!(feat, "dei", "all listed groups are `dei`-gated");
        }
    }

    /// When the `dei` feature IS compiled in, every hand-listed feature-gated group name must
    /// correspond to a real top-level clap command. This pins the hand-list to reality so the
    /// list can't silently drift if a command is renamed or removed.
    #[cfg(feature = "dei")]
    #[test]
    fn feature_gated_group_names_are_real_commands() {
        let catalog = run_on_big_stack(build_catalog);
        let compiled: Vec<&str> = catalog
            .entries
            .iter()
            .filter(|e| e.path.len() == 1)
            .map(|e| e.path[0].as_str())
            .collect();
        for (g, _) in feature_gated_group_names() {
            assert!(
                compiled.contains(&g),
                "feature-gated group {g:?} is not a real top-level command in a dei build; got {compiled:?}"
            );
        }
    }

    #[test]
    fn select_entries_recommended_only_yields_known_starter_set() {
        let catalog = run_on_big_stack(build_catalog);
        let selected = select_entries(catalog.entries, true, false);
        assert!(!selected.is_empty());
        for e in &selected {
            assert_eq!(
                e.tier,
                CatalogTier::Recommended,
                "{} should be recommended tier",
                e.command
            );
            assert_eq!(e.path.len(), 1, "{} should be top-level only", e.command);
        }
        let names: Vec<&str> = selected.iter().map(|e| e.path[0].as_str()).collect();
        for starter in [
            "build",
            "check",
            "run",
            "test",
            "bundle",
            "dev",
            "doctor",
            "completions",
        ] {
            assert!(
                names.contains(&starter),
                "recommended set should include `{starter}`; got {names:?}"
            );
        }
    }

    #[test]
    fn select_entries_top_level_excludes_nested_paths() {
        let catalog = run_on_big_stack(build_catalog);
        let flat = select_entries(catalog.entries.clone(), false, false);
        assert!(flat.iter().all(|e| e.path.len() == 1));

        let nested = select_entries(catalog.entries, false, true);
        assert!(
            nested.iter().any(|e| e.path.len() > 1),
            "with include_nested, expect at least one multi-segment path"
        );
    }

    /// `vox mcp` and `vox stop` are unconditional clap variants (no `#[cfg]`)
    /// whose handlers fall back to a runtime feature check (`mcp-server` /
    /// `dei`) rather than being compiled out. Before the 2026-09-21 fix, the
    /// command registry had no row for either path, so `merged_feature_gate`
    /// silently returned `None` and the catalog reported `compiled_in: true,
    /// feature_gate: None` — indistinguishable from a command that actually
    /// works in a default build. Pin the real gate here.
    #[test]
    fn stub_commands_report_their_real_feature_gate() {
        let catalog = run_on_big_stack(build_catalog);
        let mcp = catalog
            .entries
            .iter()
            .find(|e| e.path == ["mcp"])
            .expect("`vox mcp` is compiled in (unconditional clap variant)");
        assert!(mcp.compiled_in);
        assert_eq!(
            mcp.feature_gate.as_deref(),
            Some("mcp-server"),
            "vox mcp must report its real runtime feature gate, not null"
        );

        let stop = catalog
            .entries
            .iter()
            .find(|e| e.path == ["stop"])
            .expect("`vox stop` is compiled in (unconditional clap variant)");
        assert!(stop.compiled_in);
        assert_eq!(
            stop.feature_gate.as_deref(),
            Some("dei"),
            "vox stop must report its real runtime feature gate, not null"
        );
    }

    #[test]
    fn feature_gated_commands_marked_tier() {
        let catalog = run_on_big_stack(build_catalog);
        let mens = catalog
            .entries
            .iter()
            .find(|e| e.path == ["mens"])
            .expect("default vox-cli build includes `mens`");
        assert_eq!(mens.tier, CatalogTier::FeatureGated);
        assert_eq!(mens.feature_gate.as_deref(), Some("mens-base|gpu"));
    }

    #[test]
    fn render_text_contains_command_and_tier_labels() {
        let catalog = run_on_big_stack(build_catalog);
        let subset: Vec<_> = catalog
            .entries
            .into_iter()
            .filter(|e| e.path == ["build"])
            .collect();
        assert_eq!(subset.len(), 1);
        let text = render_text(&subset);
        assert!(text.contains("vox build"));
        assert!(text.contains("recommended"));
    }

    #[test]
    fn search_entries_returns_matches() {
        let catalog = run_on_big_stack(build_catalog);
        // "shell" should match `vox shell` and `vox shell check`/`vox shell repl`.
        let results = search_entries(catalog.entries, "shell");
        assert!(
            !results.is_empty(),
            "search for 'shell' should return at least one entry"
        );
        assert!(
            results.iter().any(|e| e.command.contains("shell")),
            "expected a 'shell' command in results; got: {:?}",
            results.iter().map(|e| &e.command).collect::<Vec<_>>()
        );
    }

    #[test]
    fn search_entries_empty_pattern_returns_all() {
        let catalog = run_on_big_stack(build_catalog);
        let total = catalog.entries.len();
        let results = search_entries(catalog.entries, "");
        assert_eq!(results.len(), total);
    }

    #[test]
    fn search_entries_no_match_returns_empty() {
        let catalog = run_on_big_stack(build_catalog);
        let results = search_entries(catalog.entries, "zzz_no_such_command_xyzzy");
        assert!(
            results.is_empty(),
            "expected no results for nonsense pattern"
        );
    }

    #[test]
    fn catalog_arguments_carry_value_kind_and_possible_values() {
        let catalog = run_on_big_stack(build_catalog);
        let commands = catalog
            .entries
            .iter()
            .find(|e| e.path == ["commands"])
            .expect("`commands` subcommand present in default build");
        // `--format` is a value_enum (text|json) → Value kind with possible values.
        let format = commands
            .arguments
            .iter()
            .find(|a| a.name == "format")
            .expect("`commands` has a `format` argument");
        assert_eq!(format.value_kind, ArgValueKind::Value);
        assert!(
            format.possible_values.iter().any(|v| v == "json"),
            "format should expose enum value 'json'; got {:?}",
            format.possible_values
        );
        // `--recommended` is a bool flag → Flag kind. (clap reports the
        // synthetic `["true","false"]` possible values for bool flags; the GUI
        // renders a checkbox from `value_kind`, so that is the load-bearing field.)
        let recommended = commands
            .arguments
            .iter()
            .find(|a| a.name == "recommended")
            .expect("`commands` has a `recommended` argument");
        assert_eq!(recommended.value_kind, ArgValueKind::Flag);
    }

    fn sv(tokens: &[&str]) -> Vec<String> {
        tokens.iter().map(|t| (*t).to_string()).collect()
    }

    #[test]
    fn form_argv_argv_only() {
        let a = serde_json::json!({"__argv": ["--json", "x"]});
        assert_eq!(form_argv(sv(&["check"]), &a), sv(&["check", "--json", "x"]));
    }

    #[test]
    fn form_argv_structured_only() {
        let a = serde_json::json!({"limit": "5", "verbose": true});
        assert_eq!(
            form_argv(sv(&["scientia", "claims"]), &a),
            sv(&["scientia", "claims", "--limit", "5", "--verbose"])
        );
    }

    /// D-16 regression: structured values used to be dropped whenever `__argv` was present.
    #[test]
    fn form_argv_both() {
        let a = serde_json::json!({"path": "src", "__argv": ["--json"]});
        assert_eq!(
            form_argv(sv(&["check"]), &a),
            sv(&["check", "--path", "src", "--json"])
        );
    }

    #[test]
    fn form_argv_positionals_and_flags() {
        let p = serde_json::json!({"__positionals": ["a", 2]});
        assert_eq!(form_argv(sv(&["x"]), &p), sv(&["x", "a", "2"]));
        let f = serde_json::json!({"__flags": ["force"]});
        assert_eq!(form_argv(sv(&["x"]), &f), sv(&["x", "--force"]));
        let b = serde_json::json!({"__argv": ["", "  ", "y"]});
        assert_eq!(form_argv(sv(&["x"]), &b), sv(&["x", "y"]));
    }

    #[test]
    fn form_argv_bool_false_and_array() {
        let f = serde_json::json!({"dry_run": false});
        assert_eq!(form_argv(sv(&["x"]), &f), sv(&["x"]));
        let t = serde_json::json!({"tag": ["a", "b"]});
        assert_eq!(
            form_argv(sv(&["x"]), &t),
            sv(&["x", "--tag", "a", "--tag", "b"])
        );
        let n = serde_json::json!({"only": null});
        assert_eq!(form_argv(sv(&["x"]), &n), sv(&["x", "--only"]));
        let e = serde_json::json!({"only": ""});
        assert_eq!(form_argv(sv(&["x"]), &e), sv(&["x", "--only"]));
    }

    #[test]
    fn destructive_cli_id_via_argv() {
        let a = serde_json::json!({"__argv": ["remove", "x"]});
        let argv = form_argv(sv(&["plugin"]), &a);
        assert_eq!(
            destructive_cli_id(&argv).as_deref(),
            Some("cli.plugin.remove")
        );
        assert_eq!(destructive_cli_id(&sv(&["features"])), None);
    }

    #[test]
    fn gate_refuses_destructive_without_confirmation() {
        let argv = sv(&["plugin", "remove", "x"]);
        let want = Err("confirmation_required: cli.plugin.remove".to_string());
        assert_eq!(gate_execution(&argv, None), want);
        assert_eq!(gate_execution(&argv, Some(false)), want);
    }

    #[test]
    fn gate_allows_destructive_with_confirmed_true() {
        assert_eq!(
            gate_execution(&sv(&["plugin", "remove", "x"]), Some(true)),
            Ok(())
        );
    }

    #[test]
    fn gate_allows_non_destructive() {
        assert_eq!(gate_execution(&sv(&["features"]), None), Ok(()));
    }

    /// CR-01: clap resolves aliases to the canonical command, so the gate must too.
    #[test]
    fn gate_refuses_alias_spellings_of_destructive_rows() {
        for (spelling, row) in [
            (
                &["models", "preferences", "reset"][..],
                "cli.model.preferences.reset",
            ),
            (
                &["orchestrator", "snapshot", "restore"][..],
                "cli.dei.snapshot.restore",
            ),
        ] {
            assert_eq!(
                gate_execution(&sv(spelling), None),
                Err(format!("{CONFIRMATION_REQUIRED_PREFIX}{row}")),
                "alias spelling {spelling:?} must be gated",
            );
            assert_eq!(gate_execution(&sv(spelling), Some(true)), Ok(()));
        }
    }

    /// Every spelling (canonical or alias) of each segment of `path`, as full argv vectors.
    fn spellings(path: &[String], table: &vox_capability_registry::CliAliases) -> Vec<Vec<String>> {
        let mut out: Vec<Vec<String>> = vec![vec![]];
        for i in 0..path.len() {
            let mut names = vec![path[i].clone()];
            names.extend(table.get(&path[..=i]).cloned().unwrap_or_default());
            out = out
                .iter()
                .flat_map(|p| {
                    names.iter().map(|n| {
                        let mut q = p.clone();
                        q.push(n.clone());
                        q
                    })
                })
                .collect();
        }
        out
    }

    /// CR-01: every alias spelling of every destructive CLI row is gated.
    #[test]
    fn every_alias_spelling_of_every_destructive_row_is_gated() {
        let table = cli_aliases().expect("alias table builds");
        let mut checked_alias_spellings = 0;
        for row in vox_capability_registry::bundled_index()
            .rows
            .iter()
            .filter(|r| r.side_effect_class.as_deref() == Some("destructive"))
        {
            let Some(cli) = &row.cli else { continue };
            for argv in spellings(&cli.path, table) {
                // Any destructive row may win when rows overlap (`ars skill` vs `ext ars skill`).
                let refusal = gate_execution(&argv, None).expect_err("must refuse unconfirmed");
                assert!(
                    refusal.starts_with(CONFIRMATION_REQUIRED_PREFIX),
                    "{argv:?} must be gated as {}: {refusal}",
                    row.id
                );
                if argv != cli.path {
                    checked_alias_spellings += 1;
                }
            }
        }
        assert!(
            checked_alias_spellings >= 2,
            "model + dei alias spellings are exercised"
        );
    }

    #[test]
    fn alias_table_covers_known_aliases() {
        let table = cli_aliases().expect("alias table builds");
        assert!(table[&sv(&["model"])].contains(&"models".to_string()));
        assert!(table[&sv(&["graph"])].contains(&"graphify".to_string()));
        assert!(table[&sv(&["graph"])].contains(&"search".to_string()));
        assert!(table[&sv(&["dei"])].contains(&"orchestrator".to_string()));
    }

    #[test]
    fn gate_fails_closed_when_alias_table_is_unavailable() {
        assert_eq!(
            destructive_cli_id_with(&sv(&["features"]), None).as_deref(),
            Some(UNRESOLVED_ALIAS_ID)
        );
    }

    /// A new `alias = "x"` in the top-level command enums must reach the gate's table, including
    /// feature-gated variants the compiled tree cannot see (hence the supplement).
    #[test]
    fn gated_variant_aliases_in_source_are_all_known() {
        let table = cli_aliases().expect("alias table builds");
        let known: std::collections::HashSet<&str> =
            table.values().flatten().map(String::as_str).collect();
        for (file, text) in [
            ("lib.rs", include_str!("lib.rs")),
            ("commands/ext.rs", include_str!("commands/ext.rs")),
        ] {
            for line in text.lines().filter(|l| l.contains("#[command(")) {
                let mut rest = line;
                while let Some(at) = rest.find("alias = \"") {
                    rest = &rest[at + "alias = \"".len()..];
                    let alias = &rest[..rest.find('"').expect("closing quote")];
                    assert!(
                        known.contains(alias),
                        "{file}: alias {alias:?} is not in the gate's alias table; add it to GATED_ALIAS_SUPPLEMENT"
                    );
                }
            }
        }
    }

    /// WR-02: the argv the sidecar receives only ever comes out of `prepare_execution`.
    #[test]
    fn prepare_execution_refuses_ungated_destructive_argv() {
        let smuggled = serde_json::json!({"__argv": ["remove", "demo"]});
        let err = prepare_execution(sv(&["plugin"]), &smuggled, None).expect_err("gated");
        assert_eq!(err, "confirmation_required: cli.plugin.remove");
        assert_eq!(
            prepare_execution(sv(&["plugin"]), &smuggled, Some(true)),
            Ok(sv(&["plugin", "remove", "demo"]))
        );
        let alias = serde_json::json!({"__argv": ["preferences", "reset"]});
        assert!(prepare_execution(sv(&["models"]), &alias, Some(false)).is_err());
    }

    #[test]
    fn prepare_execution_passes_non_destructive_argv_through() {
        let a = serde_json::json!({"__argv": ["--json"]});
        assert_eq!(
            prepare_execution(sv(&["features"]), &a, None),
            Ok(sv(&["features", "--json"]))
        );
    }

    /// Tripwire (WR-02): a unit test of the gate stays green with the call site deleted, so assert
    /// the call site itself. Lives here, not in `vox-gui`, because hosted CI does not run
    /// `vox-gui` tests. `execute_command` must take its argv from `prepare_execution`, must not
    /// assemble one itself, and the call must precede the sidecar spawn.
    #[test]
    fn gui_execute_command_takes_its_argv_from_prepare_execution() {
        let src = include_str!("../../vox-gui/src/commands/execute.rs");
        let start = src
            .find("pub async fn execute_command")
            .expect("execute_command");
        let body = &src[start..src.find("#[cfg(test)]").expect("test module")];
        let prepare = body
            .find("let shell_args = vox_cli::command_catalog::prepare_execution(path, &args, confirmed)?;")
            .expect("execute_command must bind its argv from prepare_execution(path, &args, confirmed)?");
        let spawn = body.find(".sidecar(").expect("sidecar spawn");
        assert!(
            prepare < spawn,
            "the gate must run before the sidecar spawn"
        );
        assert!(
            body.contains(".args(shell_args)"),
            "the spawn must use the gated argv"
        );
        assert!(
            !body.contains("form_argv("),
            "execute_command must not assemble argv itself"
        );
    }

    /// WR-01: destructive verbs found unclassified in review are now gated from the index.
    #[test]
    fn handler_verified_destructive_verbs_are_gated() {
        for (argv, row) in [
            (&["db", "prune-apply"][..], "cli.db.prune-apply"),
            (
                &["db", "publication-media-delete", "p", "a"][..],
                "cli.db.publication-media-delete",
            ),
            (
                &["ci", "artifact-prune", "--apply"][..],
                "cli.ci.artifact-prune",
            ),
            (&["logout"][..], "cli.logout"),
        ] {
            assert_eq!(
                gate_execution(&sv(argv), None),
                Err(format!("{CONFIRMATION_REQUIRED_PREFIX}{row}")),
                "{argv:?}"
            );
        }
        // Ends processes and deletes nothing (rubric: spawns_process), so it is not gated.
        assert_eq!(
            gate_execution(&sv(&["ci", "kill-stuck-tests"]), None),
            Ok(())
        );
    }

    #[test]
    fn render_nushell_completions_emits_valid_signatures() {
        let catalog = build_catalog();
        let rendered = render_nushell_completions(&catalog);
        assert!(rendered.contains("extern \"vox\" ["));
        assert!(rendered.contains("extern \"vox run\" ["));
        assert!(rendered.contains("extern \"vox build\" ["));
        assert!(rendered.contains("--help(-h)"));
    }

    #[test]
    fn every_compiled_clap_path_is_in_command_registry() {
        let root = vox_repository::resolve_repo_root_for_ci();
        let registered: std::collections::BTreeSet<String> =
            vox_cli_ci::gui_surface_coverage::collect_command_paths(&root)
                .expect("collect command paths")
                .into_iter()
                .map(|p| p.path)
                .collect();
        let missing: Vec<String> = build_catalog()
            .entries
            .into_iter()
            .map(|e| e.path.join(" "))
            .filter(|p| !registered.contains(p))
            .collect();
        assert!(
            missing.is_empty(),
            "clap paths missing from contracts/cli/command-registry.yaml (add them to \
             contracts/operations/catalog.v1.yaml, then `vox ci operations-sync --target all --write`): {missing:?}"
        );
    }

    #[test]
    fn term_cli_exposes_attach_and_local_flags() {
        run_on_big_stack(|| {
            use clap::Parser;

            let cases: &[(&[&str], Option<&str>, bool)] = &[
                (&["vox", "term"], None, false),
                (&["vox", "term", "--attach"], Some("latest"), false),
                (
                    &["vox", "term", "--attach", "--local"],
                    Some("latest"),
                    true,
                ),
                (
                    &["vox", "term", "--attach", "term-2"],
                    Some("term-2"),
                    false,
                ),
                (
                    &["vox", "term", "--attach=term-7", "--local"],
                    Some("term-7"),
                    true,
                ),
            ];

            for &(argv, expected_attach, expected_local) in cases {
                let parsed = crate::VoxCliRoot::try_parse_from(argv)
                    .unwrap_or_else(|e| panic!("failed to parse {argv:?}: {e}"));
                match parsed.cmd {
                    crate::Cli::Term { attach, local } => {
                        assert_eq!(attach.as_deref(), expected_attach, "argv={argv:?}");
                        assert_eq!(local, expected_local, "argv={argv:?}");
                    }
                    _ => panic!("expected Cli::Term for {argv:?}"),
                }
            }

            let catalog = build_catalog();
            let term_entries: Vec<_> = catalog
                .entries
                .iter()
                .filter(|e| e.path.first().map(String::as_str) == Some("term"))
                .collect();
            assert_eq!(
                term_entries.len(),
                1,
                "expected single top-level `term` entry without nested subcommands"
            );
            let entry = term_entries[0];
            assert_eq!(entry.path, vec!["term".to_string()]);
            assert!(!entry.has_subcommands);

            let attach_arg = entry
                .arguments
                .iter()
                .find(|a| a.long.as_deref() == Some("attach"))
                .expect("`vox term` catalog entry must expose `--attach`");
            assert!(attach_arg.takes_value);
            assert!(!attach_arg.required);
            assert_eq!(attach_arg.value_kind, ArgValueKind::Value);

            let local_arg = entry
                .arguments
                .iter()
                .find(|a| a.long.as_deref() == Some("local"))
                .expect("`vox term` catalog entry must expose `--local`");
            assert!(!local_arg.takes_value);
            assert_eq!(local_arg.value_kind, ArgValueKind::Flag);
        });
    }
}
