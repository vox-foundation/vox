//! Destructive CLI execution gate and GUI form -> argv assembly.

use std::collections::HashMap;
use std::sync::OnceLock;

use super::{DestructiveCliRow, bundled_snapshot};

/// Prefix of the refusal `gate_execution` returns for a destructive invocation without consent
/// (D-03). The TS mirror lives in `crates/vox-gui/ui/src/lib/capabilityRun.ts`; the parity test
/// in `capabilityRun.test.ts` reads this literal.
pub const CONFIRMATION_REQUIRED_PREFIX: &str = "confirmation_required: ";

/// Id returned by the gate when the alias table could not be built: fail closed.
pub const UNRESOLVED_ALIAS_ID: &str = "cli.unresolved";

/// Aliases hidden behind a `#[cfg(feature = ...)]` variant are invisible to the compiled clap
/// tree, but the sidecar binary may include them (e.g. `dei` -> `orchestrator`).
pub const GATED_ALIAS_SUPPLEMENT: &[(&[&str], &str)] = &[
    (&["recensio"], "rec"),
    (&["gamify"], "ludus"),
    (&["gui"], "axis"),
    (&["bundle-app"], "bapp"),
    (&["dei"], "orchestrator"),
    (&["openclaw"], "oc"),
    (&["ext", "openclaw"], "oc"),
];

/// Canonical command path -> alternate spellings (clap aliases) of that path's LAST segment.
pub type CliAliases = HashMap<Vec<String>, Vec<String>>;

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

// vox:defactored-from vox-capability-registry 2026-12-31
fn is_ordered_subsequence(path: &[String], tokens: &[&str], aliases: &CliAliases) -> bool {
    if path.is_empty() {
        return false;
    }
    let mut rest = tokens.iter();
    (0..path.len()).all(|i| {
        let alts = aliases.get(&path[..=i]);
        rest.any(|t| *t == path[i] || alts.is_some_and(|a| a.iter().any(|x| x == t)))
    })
}

/// Match `argv` against `rows` using `aliases`; returns [`UNRESOLVED_ALIAS_ID`] when `aliases` is `None`.
#[must_use]
pub fn destructive_cli_id_with_rows(
    argv: &[String],
    rows: &[DestructiveCliRow],
    aliases: Option<&CliAliases>,
) -> Option<String> {
    let Some(aliases) = aliases else {
        return Some(UNRESOLVED_ALIAS_ID.to_string());
    };
    let tokens: Vec<&str> = argv
        .iter()
        .map(String::as_str)
        .filter(|t| !t.starts_with('-'))
        .collect();
    rows.iter()
        .find(|r| is_ordered_subsequence(&r.path, &tokens, aliases))
        .map(|r| r.id.clone())
}

/// Alias table decoded from [`bundled_snapshot`] plus [`GATED_ALIAS_SUPPLEMENT`].
#[must_use]
pub fn bundled_cli_aliases() -> &'static CliAliases {
    static TABLE: OnceLock<CliAliases> = OnceLock::new();
    TABLE.get_or_init(|| {
        let mut table = CliAliases::new();
        for (k, v) in &bundled_snapshot().aliases {
            let path: Vec<String> = k
                .split(' ')
                .filter(|s| !s.is_empty())
                .map(str::to_string)
                .collect();
            if !path.is_empty() {
                table.insert(path, v.clone());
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
    })
}

/// Id of the destructive row the effective `argv` walks to in the bundled snapshot, if any.
#[must_use]
pub fn destructive_cli_id(argv: &[String]) -> Option<String> {
    destructive_cli_id_with_rows(
        argv,
        &bundled_snapshot().destructive_cli_rows,
        Some(bundled_cli_aliases()),
    )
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

/// Single pre-spawn step for GUI command execution: assemble argv and apply the D-03 gate.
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

#[cfg(test)]
mod tests {
    use super::*;

    fn sv(tokens: &[&str]) -> Vec<String> {
        tokens.iter().map(|t| (*t).to_string()).collect()
    }

    #[test]
    fn form_argv_merges_structured_and_raw_tokens() {
        let args = serde_json::json!({"path": "src", "verbose": true, "__argv": ["--json"]});
        assert_eq!(
            form_argv(sv(&["check"]), &args),
            sv(&["check", "--path", "src", "--verbose", "--json"])
        );
    }

    #[test]
    fn destructive_cli_id_with_rows_matches_aliases_and_fails_closed() {
        let rows = vec![DestructiveCliRow {
            id: "cli.plugin.remove".to_string(),
            path: sv(&["plugin", "remove"]),
        }];
        let mut aliases = CliAliases::new();
        aliases.insert(sv(&["plugin"]), sv(&["plug"]));
        assert_eq!(
            destructive_cli_id_with_rows(
                &sv(&["plug", "--json", "remove", "x"]),
                &rows,
                Some(&aliases)
            )
            .as_deref(),
            Some("cli.plugin.remove")
        );
        assert_eq!(
            destructive_cli_id_with_rows(&sv(&["features"]), &rows, None).as_deref(),
            Some(UNRESOLVED_ALIAS_ID)
        );
        assert_eq!(
            destructive_cli_id_with_rows(&sv(&["remove", "plugin"]), &rows, Some(&aliases)),
            None
        );
    }

    #[test]
    fn bundled_cli_aliases_contains_supplement() {
        let aliases = bundled_cli_aliases();
        assert!(aliases[&sv(&["dei"])].contains(&"orchestrator".to_string()));
    }

    #[test]
    fn destructive_cli_id_gate_and_prepare_accept_non_destructive() {
        assert_eq!(destructive_cli_id(&sv(&["features"])), None);
        assert_eq!(gate_execution(&sv(&["features"]), None), Ok(()));
        let args = serde_json::json!({"__argv": ["--json"]});
        assert_eq!(
            prepare_execution(sv(&["features"]), &args, None),
            Ok(sv(&["features", "--json"]))
        );
    }
}
