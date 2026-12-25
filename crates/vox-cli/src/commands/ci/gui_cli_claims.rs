//! `vox ci gui-cli-claims` — validates `vox ...` CLI strings, `FALLBACK_ROWS`, `WORKFLOW_RECIPES`,
//! and `executeCommand` / `invokeCmd('execute_command', ...)` call sites inside `crates/vox-gui/`.
//!
//! Closes the blind spot where `docs_cli_claims` only scanned Markdown/MDC docs and ignored GUI
//! TypeScript/TSX/Vox source files.

use anyhow::{Result, bail};
use regex::Regex;
use serde::Serialize;
use std::path::{Path, PathBuf};
use std::sync::LazyLock;
use walkdir::WalkDir;

static RE_CLI_STR: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r#"(?:cli_command\s*=\s*\{?\s*[`"'$]*|\$\s+|cli\s*:\s*['"`])(vox\s+[a-z0-9][a-z0-9_\s\-=\.\$\{\}\?:/<>]+)"#)
        .expect("valid cli string regex")
});
static RE_EXEC_CALL: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r#"executeCommand\(\s*\[([^\]]+)\]\s*(?:,\s*\{([^}]*)\})?"#)
        .expect("valid executeCommand regex")
});
static RE_INVOKE_EXEC: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r#"['"]execute_command['"]\s*,\s*\{\s*path\s*:\s*\[([^\]]+)\](?:\s*,\s*args\s*:\s*\{([^}]*)\})?"#,
    )
    .expect("valid invoke execute_command regex")
});
static RE_ARGV_FLAG: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r#"['"](--[a-z0-9-]+)['"]"#).expect("valid argv flag regex"));
static RE_OBJ_KEY: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r#"\b([a-zA-Z_][a-zA-Z0-9_]*)\s*:"#).expect("valid key regex"));

use super::docs_cli_claims::{CliSurface, CliVerdict, check_command, cli_surface};

/// Execution safety profile for commands invoked via GUI `execute_command` (oneshot `.output().await`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum ClaimProfile {
    Oneshot,
    InteractiveTty,
    LongLivedDaemon,
    StdinSecret,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub(crate) struct GuiCliFinding {
    pub file: String,
    pub line: usize,
    pub kind: String,
    pub raw: String,
    pub message: String,
}

fn classify_claim_profile(path: &[String]) -> ClaimProfile {
    crate::command_catalog::classify_execution_profile(path).into()
}

impl From<crate::command_catalog::ExecutionProfile> for ClaimProfile {
    fn from(p: crate::command_catalog::ExecutionProfile) -> Self {
        match p {
            crate::command_catalog::ExecutionProfile::Oneshot => ClaimProfile::Oneshot,
            crate::command_catalog::ExecutionProfile::InteractiveTty => {
                ClaimProfile::InteractiveTty
            }
            crate::command_catalog::ExecutionProfile::LongLivedDaemon => {
                ClaimProfile::LongLivedDaemon
            }
            crate::command_catalog::ExecutionProfile::StdinSecret => ClaimProfile::StdinSecret,
        }
    }
}

fn is_skipped_path(rel: &str) -> bool {
    rel.contains(".test.")
        || rel.contains(".spec.")
        || rel.contains("/__tests__/")
        || rel.contains("/__guards__/")
        || rel.contains("/e2e/")
        || rel.contains("/generated/")
        || rel.contains("/test-fixtures/")
}

fn collect_gui_source_files(root: &Path) -> Vec<PathBuf> {
    let mut files = Vec::new();
    for base in ["crates/vox-gui/ui/src", "crates/vox-gui/vox_src"] {
        let dir = root.join(base);
        if !dir.is_dir() {
            continue;
        }
        for entry in WalkDir::new(&dir).into_iter().filter_map(Result::ok) {
            let p = entry.path();
            if !p.is_file() {
                continue;
            }
            let ext = p.extension().and_then(|e| e.to_str()).unwrap_or("");
            if !matches!(ext, "ts" | "tsx" | "vox") {
                continue;
            }
            let rel = p
                .strip_prefix(root)
                .unwrap_or(p)
                .to_string_lossy()
                .replace('\\', "/");
            if is_skipped_path(&rel) {
                continue;
            }
            files.push(p.to_path_buf());
        }
    }
    files.sort();
    files
}

fn line_number_at(content: &str, byte_offset: usize) -> usize {
    content[..byte_offset.min(content.len())]
        .bytes()
        .filter(|&b| b == b'\n')
        .count()
        + 1
}

/// Pure scanner over one GUI source file's contents.
pub(crate) fn scan_gui_source(
    rel_path: &str,
    content: &str,
    surface: &CliSurface,
) -> Vec<GuiCliFinding> {
    let mut findings = Vec::new();

    // 1. CLI display strings: cli_command={`$ vox ...`}, "$ vox ...", cli: 'vox ...'
    for cap in RE_CLI_STR.captures_iter(content) {
        let m = cap.get(1).unwrap();
        let raw_line = m.as_str().trim();
        let cleaned = raw_line
            .split(['`', '"', '\'', '\n', ')', '}', ',', ';', '<'])
            .next()
            .unwrap_or("")
            .trim();
        // Truncate dynamic template interpolation `${...}` while keeping prior static tokens.
        let static_prefix = cleaned.split("${").next().unwrap_or("").trim();
        if static_prefix.is_empty() || static_prefix == "vox" {
            continue;
        }
        // Skip prose descriptions containing spaces after colon/period or lowercase sentence words not matching CLI claims.
        let line = line_number_at(content, m.start());
        let verdict = check_command(surface, static_prefix);
        if verdict != CliVerdict::Ok {
            findings.push(GuiCliFinding {
                file: rel_path.to_string(),
                line,
                kind: "cli_claim".to_string(),
                raw: static_prefix.to_string(),
                message: format_verdict(verdict),
            });
            continue;
        }
        // Catch hallucinated subcommands on file-taking commands (`vox check run`, `vox check workspace`).
        let toks: Vec<&str> = static_prefix
            .split_whitespace()
            .skip(1)
            .take_while(|t| !t.starts_with('-'))
            .collect();
        if toks.len() >= 2 && matches!(toks[0], "check" | "test" | "build" | "fmt") {
            let arg = toks[1];
            let looks_like_path_or_placeholder = arg.contains('/')
                || arg.contains('\\')
                || arg.contains('.')
                || arg.starts_with('<')
                || arg.starts_with('[');
            if !looks_like_path_or_placeholder {
                findings.push(GuiCliFinding {
                    file: rel_path.to_string(),
                    line,
                    kind: "cli_claim_bare_positional".to_string(),
                    raw: static_prefix.to_string(),
                    message: format!(
                        "`vox {}` takes a file path, not subcommand `{arg}`",
                        toks[0]
                    ),
                });
            }
        }
    }

    // 2. Literal executeCommand(['cmd', 'sub', ...], ...) call sites
    for cap in RE_EXEC_CALL.captures_iter(content) {
        let full = cap.get(0).unwrap();
        let path_inner = cap.get(1).unwrap().as_str();
        let args_inner = cap.get(2).map(|m| m.as_str()).unwrap_or("");
        let line = line_number_at(content, full.start());
        check_exec_invocation(
            rel_path,
            line,
            "executeCommand",
            path_inner,
            args_inner,
            surface,
            &mut findings,
        );
    }

    // 3. Literal invokeCmd(..., 'execute_command', { path: ['cmd', ...], args: { __argv: [...] } })
    for cap in RE_INVOKE_EXEC.captures_iter(content) {
        let full = cap.get(0).unwrap();
        let path_inner = cap.get(1).unwrap().as_str();
        let args_inner = cap.get(2).map(|m| m.as_str()).unwrap_or("");
        let line = line_number_at(content, full.start());
        check_exec_invocation(
            rel_path,
            line,
            "execute_command",
            path_inner,
            args_inner,
            surface,
            &mut findings,
        );
    }

    findings
}

fn check_exec_invocation(
    rel_path: &str,
    line: usize,
    kind: &str,
    path_inner: &str,
    args_inner: &str,
    surface: &CliSurface,
    findings: &mut Vec<GuiCliFinding>,
) {
    // Only validate static string literal prefix before any variable or spread.
    let mut path_tokens = Vec::new();
    for part in path_inner.split(',') {
        let p = part.trim();
        if p.is_empty() {
            continue;
        }
        if (p.starts_with('\'') && p.ends_with('\'')) || (p.starts_with('"') && p.ends_with('"')) {
            let tok = &p[1..p.len() - 1];
            path_tokens.push(tok.to_string());
        } else {
            break;
        }
    }
    if path_tokens.is_empty() {
        return;
    }

    let profile = classify_claim_profile(&path_tokens);
    if profile != ClaimProfile::Oneshot {
        findings.push(GuiCliFinding {
            file: rel_path.to_string(),
            line,
            kind: format!("{kind}_profile"),
            raw: format!("vox {}", path_tokens.join(" ")),
            message: format!(
                "`vox {}` has execution_profile `{profile:?}` and cannot safely run via oneshot `{kind}` (route to supervised IPC or Scriptorium Console)",
                path_tokens.join(" ")
            ),
        });
    }

    // Collect literal flags passed via `__argv: ['--foo', ...]` or `{ crate: ... }` keys.
    let mut extra_tokens: Vec<String> = Vec::new();
    if args_inner.contains("__argv") {
        for m in RE_ARGV_FLAG.find_iter(args_inner) {
            let s = m.as_str().trim_matches(|c| c == '\'' || c == '"');
            extra_tokens.push(s.to_string());
        }
    } else if !args_inner.trim().is_empty() {
        for cap in RE_OBJ_KEY.captures_iter(args_inner) {
            let k = cap.get(1).unwrap().as_str();
            if k != "__argv" && k != "confirmed" {
                extra_tokens.push(format!("--{}", k.replace('_', "-")));
            }
        }
    }

    let cmd_str = if extra_tokens.is_empty() {
        format!("vox {}", path_tokens.join(" "))
    } else {
        format!("vox {} {}", path_tokens.join(" "), extra_tokens.join(" "))
    };
    let verdict = check_command(surface, &cmd_str);
    if verdict != CliVerdict::Ok {
        findings.push(GuiCliFinding {
            file: rel_path.to_string(),
            line,
            kind: format!("{kind}_invalid"),
            raw: cmd_str,
            message: format_verdict(verdict),
        });
        return;
    }

    // Check missing required positional when no extra args/argv were supplied.
    let key = path_tokens.join(" ");
    if extra_tokens.is_empty() && !args_inner.contains("__argv") && !path_inner.contains("...") {
        if let Some(node) = surface.compiled.get(&key) {
            if node.required_positionals > 0 {
                findings.push(GuiCliFinding {
                    file: rel_path.to_string(),
                    line,
                    kind: format!("{kind}_missing_positional"),
                    raw: cmd_str,
                    message: format!(
                        "`vox {key}` requires {} positional argument(s) but none were supplied",
                        node.required_positionals
                    ),
                });
            }
        }
    }
}

fn format_verdict(v: CliVerdict) -> String {
    match v {
        CliVerdict::Ok => "ok".to_string(),
        CliVerdict::UnknownCommand(c) => format!("unknown command `vox {c}`"),
        CliVerdict::UnknownSubcommand { parent, token } => {
            format!("unknown subcommand `{token}` under `vox {parent}`")
        }
        CliVerdict::UnknownFlag { path, flag } => {
            format!("unknown flag `{flag}` for `vox {path}`")
        }
        CliVerdict::Retired(c) => format!("command `vox {c}` is retired"),
    }
}

pub(crate) fn run(root: &Path, report_only: bool, json: bool) -> Result<()> {
    let surface = cli_surface(root)?;
    let files = collect_gui_source_files(root);
    let mut findings = Vec::new();
    for file in files {
        let rel = file
            .strip_prefix(root)
            .unwrap_or(&file)
            .to_string_lossy()
            .replace('\\', "/");
        let Ok(content) = vox_bounded_fs::read_utf8_path_capped(&file) else {
            continue;
        };
        findings.extend(scan_gui_source(&rel, &content, &surface));
    }

    if json {
        println!(
            "{}",
            serde_json::to_string_pretty(&serde_json::json!({
                "schema_version": 1,
                "report_only": report_only,
                "finding_count": findings.len(),
                "findings": findings,
            }))?
        );
    } else if findings.is_empty() {
        println!("gui-cli-claims: OK (0 findings)");
    } else {
        for f in &findings {
            eprintln!(
                "gui-cli-claims: [{}] {}:{} `{}` — {}",
                f.kind, f.file, f.line, f.raw, f.message
            );
        }
        eprintln!("gui-cli-claims: {} finding(s)", findings.len());
    }

    if !findings.is_empty() && !report_only {
        bail!("gui-cli-claims: {} finding(s)", findings.len());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::commands::ci::docs_cli_claims::{CompiledNode, merge_ml_surface_from_json};
    use std::collections::{HashMap, HashSet};

    fn test_surface() -> CliSurface {
        let mut compiled = HashMap::new();
        compiled.insert(
            "check".to_string(),
            CompiledNode {
                path: vec!["check".to_string()],
                has_subcommands: false,
                takes_positional: true,
                required_positionals: 1,
                long_flags: ["json".to_string()].into_iter().collect(),
            },
        );
        compiled.insert(
            "audit".to_string(),
            CompiledNode {
                path: vec!["audit".to_string()],
                has_subcommands: true,
                takes_positional: false,
                required_positionals: 0,
                long_flags: HashSet::new(),
            },
        );
        compiled.insert(
            "audit code".to_string(),
            CompiledNode {
                path: vec!["audit".to_string(), "code".to_string()],
                has_subcommands: false,
                takes_positional: false,
                required_positionals: 0,
                long_flags: HashSet::new(),
            },
        );
        let ml_json = r#"{
            "schema_version": 1,
            "groups": {
                "mens": { "path": ["mens"], "has_subcommands": true, "takes_positional": false, "required_positionals": 0, "long_flags": [] },
                "mens serve": { "path": ["mens", "serve"], "has_subcommands": false, "takes_positional": false, "required_positionals": 0, "long_flags": ["port", "model"] },
                "mens corpus generate": { "path": ["mens", "corpus", "generate"], "has_subcommands": false, "takes_positional": false, "required_positionals": 0, "long_flags": ["output", "dry-run"] }
            }
        }"#;
        merge_ml_surface_from_json(&mut compiled, ml_json).expect("merge ml");
        CliSurface {
            compiled,
            registry_only: HashSet::new(),
            registry_retired: HashSet::new(),
            root_long_flags: ["quiet".to_string()].into_iter().collect(),
        }
    }

    #[test]
    fn flags_hallucinated_cli_claim_and_fallback_row() {
        let src = r#"
<Header cli_command={`$ vox approvals list --mode strict`} />
const FALLBACK_ROWS = [
  { cli: 'vox check run' },
];
"#;
        let findings = scan_gui_source("test.tsx", src, &test_surface());
        assert!(
            findings.iter().any(|f| f.raw.contains("approvals")),
            "expected approvals claim finding: {findings:?}"
        );
        assert!(
            findings.iter().any(|f| f.raw.contains("check run")),
            "expected fallback row finding: {findings:?}"
        );
    }

    #[test]
    fn flags_broken_execute_command_flags_and_missing_positional() {
        let src = r#"
await voxTransport.executeCommand(['check'], { crate: 'vox-cli' });
await voxTransport.executeCommand(['check'], {});
await invokeCmd('execute_command', { path: ['mens', 'serve'], args: { __argv: ['--port', '8089'] } });
await invokeCmd('execute_command', { path: ['mens', 'corpus', 'generate'], args: { __argv: ['--spoke', 'rust'] } });
"#;
        let findings = scan_gui_source("test.tsx", src, &test_surface());
        assert!(
            findings
                .iter()
                .any(|f| f.kind == "executeCommand_invalid" && f.raw.contains("--crate")),
            "expected --crate invalid flag: {findings:?}"
        );
        assert!(
            findings
                .iter()
                .any(|f| f.kind == "executeCommand_missing_positional"),
            "expected missing positional finding: {findings:?}"
        );
        assert!(
            findings
                .iter()
                .any(|f| f.kind == "execute_command_profile" && f.raw.contains("mens serve")),
            "expected daemon profile finding: {findings:?}"
        );
        assert!(
            findings
                .iter()
                .any(|f| f.kind == "execute_command_invalid" && f.raw.contains("--spoke")),
            "expected mens corpus generate --spoke finding: {findings:?}"
        );
    }

    #[test]
    fn allows_valid_oneshot_commands() {
        let src = r#"
<Header cli_command={`$ vox check examples/hello.vox`} />
await voxTransport.executeCommand(['audit', 'code'], {});
await invokeCmd('execute_command', { path: ['mens', 'corpus', 'generate'], args: { __argv: ['--dry-run'] } });
"#;
        let findings = scan_gui_source("ok.tsx", src, &test_surface());
        assert!(
            findings.is_empty(),
            "expected clean scan, got: {findings:?}"
        );
    }
}
