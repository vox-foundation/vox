use std::collections::{BTreeMap, HashSet};
use std::path::Path;

use clap::{Command, CommandFactory};

use crate::command_contract;

pub use vox_cli_core::command_catalog::{
    ArgValueKind, CONFIRMATION_REQUIRED_PREFIX, CatalogFormat, CatalogTier, CommandCatalog,
    CommandCatalogArgument, CommandCatalogEntry, CommandCatalogSnapshot, DestructiveCliRow,
    ExecutionProfile, GATED_ALIAS_SUPPLEMENT, SearchOutput, SearchResult, UNRESOLVED_ALIAS_ID,
    classify_execution_profile, feature_gated_group_names, form_argv, render_nushell_completions,
    render_search_results, render_text, search_entries, search_entries_scored, select_entries,
    tier_for_path,
};

pub fn build_catalog() -> CommandCatalog {
    let root = crate::VoxCliRoot::command();
    let mut entries = Vec::new();
    // Iterative DFS (rather than a recursive walk) to keep our own stack usage flat over the
    // deep `vox` command tree. Note: clap's internal recursive build of that tree inside
    // `command()` above is the dominant stack consumer — see `run_on_big_stack`,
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

/// Build the full snapshot (live catalog + alias table + destructive CLI rows)
/// embedded in `vox-cli-core/src/command_catalog/command-catalog.v1.json`.
pub fn build_live_snapshot() -> CommandCatalogSnapshot {
    let catalog = build_catalog();
    let mut aliases = BTreeMap::new();
    for (path, mut alts) in build_alias_table() {
        alts.sort();
        alts.dedup();
        aliases.insert(path.join(" "), alts);
    }
    let destructive_cli_rows = vox_capability_registry::bundled_index()
        .rows
        .iter()
        .filter(|r| {
            r.kind == vox_capability_registry::RowKind::Cli
                && r.side_effect_class.as_deref() == Some("destructive")
        })
        .filter_map(|r| {
            r.cli.as_ref().map(|c| DestructiveCliRow {
                id: r.id.clone(),
                path: c.path.clone(),
            })
        })
        .collect();
    CommandCatalogSnapshot {
        catalog,
        aliases,
        destructive_cli_rows,
    }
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
/// `vox commands` / `vox ci …` call these on the main thread, which has an ample
/// stack, so the bump lives here rather than in the catalog builder; `docs_cli_claims`
/// also uses it outside tests, because it parses many command lines. The recursion
/// itself is inside `clap` (third-party), so a larger stack is the appropriate lever.
/// Scoped so callers may borrow locals; a panic inside `f` (e.g. an assertion) is
/// re-raised here so test output is preserved.
pub(crate) fn run_on_big_stack<T, F>(f: F) -> T
where
    F: FnOnce() -> T + Send,
    T: Send,
{
    std::thread::scope(|scope| {
        let handle = std::thread::Builder::new()
            .stack_size(32 * 1024 * 1024)
            .spawn_scoped(scope, f)
            .expect("spawn big-stack thread");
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

    /// `vox mcp` and `vox skill` work in every build, so neither has a gate.
    /// `vox stop` is an unconditional clap variant whose handler falls back to a
    /// runtime feature check (`dei`). Before the 2026-09-21 fix, the command
    /// registry had no row for it, so `merged_feature_gate` silently returned
    /// `None` and the catalog reported `compiled_in: true, feature_gate: None` —
    /// indistinguishable from a command that actually works in a default build.
    /// Pin the real gates here.
    #[test]
    fn stub_commands_report_their_real_feature_gate() {
        let catalog = run_on_big_stack(build_catalog);
        for path in ["mcp", "skill"] {
            let entry = catalog
                .entries
                .iter()
                .find(|e| e.path == [path])
                .unwrap_or_else(|| panic!("`vox {path}` is compiled in"));
            assert!(entry.compiled_in);
            assert_eq!(entry.feature_gate, None, "vox {path} is in every build");
        }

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
            .find("let shell_args = vox_cli_core::command_catalog::prepare_execution(path, &args, confirmed)?;")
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

    #[test]
    fn embedded_command_catalog_matches_live_clap_and_destructive_index() {
        run_on_big_stack(|| {
            let live = build_live_snapshot();
            let snap_path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("../vox-cli-core/src/command_catalog/command-catalog.v1.json");
            if std::env::var_os("UPDATE_CLI_CATALOG_SNAPSHOT").is_some() {
                let mut json = serde_json::to_string_pretty(&live).expect("serialize snapshot");
                json.push('\n');
                std::fs::write(&snap_path, json).expect("write command-catalog.v1.json");
                return;
            }
            assert_eq!(
                vox_cli_core::command_catalog::bundled_snapshot(),
                &live,
                "embedded command-catalog.v1.json drifted from live clap/destructive index; \
                 run UPDATE_CLI_CATALOG_SNAPSHOT=1 cargo test -p vox-cli --lib \
                 command_catalog::tests::embedded_command_catalog_matches_live_clap_and_destructive_index"
            );
            let table = cli_aliases().expect("alias table builds");
            for row in vox_capability_registry::bundled_index()
                .rows
                .iter()
                .filter(|r| {
                    r.kind == vox_capability_registry::RowKind::Cli
                        && r.side_effect_class.as_deref() == Some("destructive")
                })
            {
                let Some(cli) = &row.cli else { continue };
                for argv in spellings(&cli.path, table) {
                    assert_eq!(
                        vox_cli_core::command_catalog::gate_execution(&argv, None),
                        gate_execution(&argv, None),
                        "bundled gate diverged from live gate for {argv:?}"
                    );
                    assert_eq!(
                        vox_cli_core::command_catalog::gate_execution(&argv, Some(true)),
                        gate_execution(&argv, Some(true)),
                        "bundled gate (confirmed) diverged from live gate for {argv:?}"
                    );
                }
            }
        });
    }
}
