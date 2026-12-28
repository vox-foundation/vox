//! `vox ci gui-cli-claims` — validates `vox ...` CLI strings, `FALLBACK_ROWS`, `WORKFLOW_RECIPES`,
//! and `executeCommand` / `invokeCmd('execute_command', ...)` call sites inside `crates/vox-gui/`.
//!
//! Closes the blind spot where `docs_cli_claims` only scanned Markdown/MDC docs and ignored GUI
//! TypeScript/TSX/Vox source files.

use anyhow::{Result, bail};
use regex::Regex;
use serde::Serialize;
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::sync::LazyLock;
use walkdir::WalkDir;

static RE_CLI_STR: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r#"(?:cli_command\s*=\s*\{?\s*[`"'$]*|\$\s+|cli\s*:\s*['"`])(vox\s+[a-z0-9][a-z0-9_\s\-=\.\$\{\}\?:/<>]+)"#)
        .expect("valid cli string regex")
});
static RE_EXEC_CALL: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"\bexecuteCommand\(").expect("valid executeCommand regex"));
static RE_INVOKE_EXEC: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r#"['"]execute_command['"]\s*,\s*"#).expect("valid invoke execute_command regex")
});
/// Wrappers around those calls: `runAction('label', ['repo', 'status'], ['--json'])`.
static RE_RUN_WRAPPER: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r#"\brun\w*\(\s*(?:'[^'\n]*'|"[^"\n]*"|`[^`]*`)\s*,\s*\["#)
        .expect("valid run wrapper regex")
});
/// Command rows run later through a variable: `{ path: ['ci', 'pre-push'], fallbackPath: [...] }`.
static RE_PATH_ROW: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"\b(path|fallbackPath)\s*:\s*\[").expect("valid path row regex"));
static RE_ARGV_FLAG: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r#"['"](--[a-z0-9-]+)['"]"#).expect("valid argv flag regex"));
use super::capability_index::ratchet;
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

/// Items of the bracketed list opening at byte `open`, trimmed, plus the closing bracket's offset.
/// Strings and comments are skipped, so `${...}` inside a template literal does not end the list.
// ponytail: a template literal runs to the next backtick; one nested inside `${}` needs a TS lexer.
fn split_list(src: &str, open: usize) -> Option<(Vec<&str>, usize)> {
    let bytes = src.as_bytes();
    let (mut items, mut depth, mut start, mut i) = (Vec::new(), 0usize, open + 1, open);
    let mut quote: Option<u8> = None;
    while i < bytes.len() {
        let b = bytes[i];
        if let Some(q) = quote {
            if b == b'\\' {
                i += 1;
            } else if b == q {
                quote = None;
            }
        } else if src[i..].starts_with("//") {
            i += src[i..].find('\n')?;
        } else if src[i..].starts_with("/*") {
            i += src[i..].find("*/")? + 1;
        } else {
            match b {
                b'\'' | b'"' | b'`' => quote = Some(b),
                b'[' | b'{' | b'(' => depth += 1,
                b']' | b'}' | b')' => {
                    depth -= 1;
                    if depth == 0 {
                        items.push(src[start..i].trim());
                        items.retain(|t| !t.is_empty());
                        return Some((items, i));
                    }
                }
                b',' if depth == 1 => {
                    items.push(src[start..i].trim());
                    start = i + 1;
                }
                _ => {}
            }
        }
        i += 1;
        while i < bytes.len() && !src.is_char_boundary(i) {
            i += 1;
        }
    }
    None
}

/// The text of a plain string literal, or `None` for any other expression.
fn literal(expr: &str) -> Option<&str> {
    ['\'', '"'].iter().find_map(|q| {
        let text = expr.strip_prefix(*q)?.strip_suffix(*q)?;
        (!text.contains(*q)).then_some(text)
    })
}

/// Value of `name` in object-literal items; a shorthand `name` yields `name` itself.
fn field<'a>(items: &[&'a str], name: &str) -> Option<&'a str> {
    items.iter().find_map(|item| {
        let (key, value) = item.split_once(':').unwrap_or((item, item));
        (key.trim().trim_matches(['\'', '"']) == name).then(|| value.trim())
    })
}

/// What the source shows of a call's arguments (assembled like `command_catalog::form_argv`).
#[derive(Default)]
struct SeenArgs {
    flags: Vec<String>,
    /// Tokens that could fill a positional. A flag's separate value counts too, so this
    /// under-reports missing positionals and never invents one.
    values: usize,
    /// Part of the arguments is a variable or a spread.
    opaque: bool,
}

impl SeenArgs {
    fn add_argv(&mut self, expr: &str) {
        let Some((items, _)) = expr.starts_with('[').then(|| split_list(expr, 0)).flatten() else {
            self.opaque = true;
            return;
        };
        for item in items {
            self.flags
                .extend(RE_ARGV_FLAG.captures_iter(item).map(|c| c[1].to_string()));
            match literal(item) {
                Some(text) if text.starts_with('-') || text.trim().is_empty() => {}
                None if item.starts_with("...") => self.opaque = true,
                _ => self.values += 1,
            }
        }
    }

    fn add_object(&mut self, expr: &str) {
        let Some((items, _)) = expr.starts_with('{').then(|| split_list(expr, 0)).flatten() else {
            self.opaque = true;
            return;
        };
        for item in items {
            if item.starts_with("...") {
                self.opaque = true;
                continue;
            }
            let (key, value) = item.split_once(':').unwrap_or((item, item));
            match key.trim().trim_matches(['\'', '"']) {
                "__argv" | "__positionals" => self.add_argv(value.trim()),
                "__flags" => self.opaque = true,
                key => self.flags.push(format!("--{}", key.replace('_', "-"))),
            }
        }
    }
}

/// Result of scanning one file.
pub(crate) struct GuiScan {
    pub findings: Vec<GuiCliFinding>,
    /// Command calls whose path or arguments are not fully visible in the source.
    pub unchecked: usize,
}

/// Pure scanner over one GUI source file's contents.
pub(crate) fn scan_gui_source(rel_path: &str, content: &str, surface: &CliSurface) -> GuiScan {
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
        if let Some(message) = bare_positional(static_prefix) {
            findings.push(GuiCliFinding {
                file: rel_path.to_string(),
                line,
                kind: "cli_claim_bare_positional".to_string(),
                raw: static_prefix.to_string(),
                message,
            });
        }
    }

    // 2. Command calls. `path` and `args` are source expressions; anything unparseable is unchecked.
    let mut unchecked = 0usize;
    let mut check = |at: usize, kind: &str, path: Option<&str>, args: SeenArgs| {
        let line = line_number_at(content, at);
        path.is_some_and(|p| {
            check_exec_invocation(rel_path, line, kind, p, args, surface, &mut findings)
        })
    };

    for m in RE_EXEC_CALL.find_iter(content) {
        let before = &content[..m.start()];
        if before.ends_with("async ") || before.ends_with("function ") {
            continue; // the transport's own definition
        }
        let items = split_list(content, m.end() - 1).map_or(vec![], |(items, _)| items);
        let mut args = SeenArgs::default();
        if let Some(expr) = items.get(1) {
            args.add_object(expr);
        }
        if !check(m.start(), "executeCommand", items.first().copied(), args) {
            unchecked += 1;
        }
    }

    let mut invoke_ranges = Vec::new();
    for m in RE_INVOKE_EXEC.find_iter(content) {
        let list = content[m.end()..]
            .starts_with('{')
            .then(|| split_list(content, m.end()))
            .flatten();
        let (items, end) = list.unwrap_or((vec![], m.end()));
        invoke_ranges.push(m.start()..end);
        let mut args = SeenArgs::default();
        if let Some(expr) = field(&items, "args") {
            args.add_object(expr);
        }
        if !check(m.start(), "execute_command", field(&items, "path"), args) {
            unchecked += 1;
        }
    }

    // 3. Wrapper calls and command rows. These feed a dynamic call that is already counted above.
    for m in RE_RUN_WRAPPER.find_iter(content) {
        let Some(open) = m.as_str().find('(') else {
            continue;
        };
        let items = split_list(content, m.start() + open).map_or(vec![], |(items, _)| items);
        let mut args = SeenArgs::default();
        if let Some(expr) = items.get(2) {
            args.add_argv(expr);
        }
        check(m.start(), "run_wrapper", items.get(1).copied(), args);
    }
    for cap in RE_PATH_ROW.captures_iter(content) {
        let (Some(m), Some(name)) = (cap.get(0), cap.get(1)) else {
            continue;
        };
        if invoke_ranges.iter().any(|r| r.contains(&m.start())) {
            continue;
        }
        let mut args = SeenArgs::default();
        let row = enclosing_object(content, m.start())
            .and_then(|open| split_list(content, open))
            .map_or(vec![], |(items, _)| items);
        // A row's own arguments belong to `path`; `fallbackPath` is run without them.
        if name.as_str() == "path" {
            if let Some(expr) = field(&row, "argv") {
                args.add_argv(expr);
            }
            if let Some(expr) = field(&row, "presetArgs") {
                args.add_object(expr);
            }
            args.opaque |= field(&row, "rawArgs").is_some();
        }
        check(m.start(), "path_row", content.get(m.end() - 1..), args);
    }

    GuiScan {
        findings,
        unchecked,
    }
}

/// Offset of the `{` that encloses byte `at`.
fn enclosing_object(content: &str, at: usize) -> Option<usize> {
    let mut depth = 0usize;
    for (i, b) in content.as_bytes()[..at].iter().enumerate().rev() {
        match b {
            b'}' => depth += 1,
            b'{' if depth == 0 => return Some(i),
            b'{' => depth -= 1,
            _ => {}
        }
    }
    None
}

/// Error for `vox check workspace`-style commands: a file-taking verb given a bare word.
fn bare_positional(cmd: &str) -> Option<String> {
    let mut toks = cmd
        .split_whitespace()
        .skip(1)
        .take_while(|t| !t.starts_with('-'));
    let (verb, arg) = (toks.next()?, toks.next()?);
    let path_like = arg.contains(['/', '\\', '.']) || arg.starts_with(['<', '[']);
    (matches!(verb, "check" | "test" | "build" | "fmt") && !path_like)
        .then(|| format!("`vox {verb}` takes a file path, not subcommand `{arg}`"))
}

/// Validate one call. `path_expr` starts at the path expression (trailing source is ignored).
/// Returns whether the whole call was visible; the static part is checked either way.
fn check_exec_invocation(
    rel_path: &str,
    line: usize,
    kind: &str,
    path_expr: &str,
    args: SeenArgs,
    surface: &CliSurface,
    findings: &mut Vec<GuiCliFinding>,
) -> bool {
    let Some((items, _)) = path_expr
        .starts_with('[')
        .then(|| split_list(path_expr, 0))
        .flatten()
    else {
        return false;
    };
    let path_tokens: Vec<String> = items
        .iter()
        .map_while(|item| literal(item).map(str::to_string))
        .collect();
    if path_tokens.is_empty() {
        return false;
    }
    let whole_path = path_tokens.len() == items.len();
    let visible = whole_path && !args.opaque;
    let key = path_tokens.join(" ");
    let mut report = |suffix: &str, raw: String, message: String| {
        findings.push(GuiCliFinding {
            file: rel_path.to_string(),
            line,
            kind: format!("{kind}_{suffix}"),
            raw,
            message,
        });
    };

    let profile = classify_claim_profile(&path_tokens);
    if profile != ClaimProfile::Oneshot {
        report(
            "profile",
            format!("vox {key}"),
            format!(
                "`vox {key}` has execution_profile `{profile:?}` and cannot safely run via oneshot `{kind}` (route to supervised IPC or Scriptorium Console)"
            ),
        );
    }

    let cmd_str = format!("vox {key} {}", args.flags.join(" "))
        .trim_end()
        .to_string();
    let verdict = check_command(surface, &cmd_str);
    if verdict != CliVerdict::Ok {
        report("invalid", cmd_str, format_verdict(verdict));
        return visible;
    }
    if let Some(message) = bare_positional(&cmd_str) {
        report("bare_positional", cmd_str, message);
        return visible;
    }
    if visible
        && args.values == 0
        && let Some(node) = surface.compiled.get(&key)
        && node.required_positionals > 0
    {
        report(
            "missing_positional",
            cmd_str,
            format!(
                "`vox {key}` requires {} positional argument(s) but none were supplied",
                node.required_positionals
            ),
        );
    }
    visible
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

/// Scan every GUI source file: findings, plus an id (`file#n`) per call that cannot be checked.
pub(crate) fn scan_repo(root: &Path) -> Result<(Vec<GuiCliFinding>, BTreeSet<String>)> {
    let surface = cli_surface(root)?;
    let mut findings = Vec::new();
    let mut unchecked = BTreeSet::new();
    for file in collect_gui_source_files(root) {
        let rel = file
            .strip_prefix(root)
            .unwrap_or(&file)
            .to_string_lossy()
            .replace('\\', "/");
        let Ok(content) = vox_bounded_fs::read_utf8_path_capped(&file) else {
            continue;
        };
        let scan = scan_gui_source(&rel, &content, &surface);
        findings.extend(scan.findings);
        unchecked.extend((1..=scan.unchecked).map(|n| format!("{rel}#{n}")));
    }
    Ok((findings, unchecked))
}

pub(crate) fn run(root: &Path, report_only: bool, json: bool) -> Result<()> {
    let (findings, unchecked) = scan_repo(root)?;

    if json {
        println!(
            "{}",
            serde_json::to_string_pretty(&serde_json::json!({
                "schema_version": 1,
                "report_only": report_only,
                "finding_count": findings.len(),
                "unchecked_calls": unchecked,
                "findings": findings,
            }))?
        );
    } else if findings.is_empty() {
        println!(
            "gui-cli-claims: OK (0 findings; {} call(s) not statically checkable)",
            unchecked.len()
        );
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
    if !report_only {
        let spec = &ratchet::GUI_UNCHECKED_CALLS;
        let baseline: ratchet::RatchetBaseline =
            ratchet::load_baseline(root, spec, "vox ci capability-index --tighten")?;
        ratchet::check(&unchecked, &baseline, spec)?;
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
        let findings = scan_gui_source("test.tsx", src, &test_surface()).findings;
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
        let findings = scan_gui_source("test.tsx", src, &test_surface()).findings;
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
        let findings = scan_gui_source("ok.tsx", src, &test_surface()).findings;
        assert!(
            findings.is_empty(),
            "expected clean scan, got: {findings:?}"
        );
    }

    fn kinds(src: &str) -> Vec<String> {
        let scan = scan_gui_source("t.tsx", src, &test_surface());
        scan.findings.into_iter().map(|f| f.kind).collect()
    }

    fn unchecked(src: &str) -> usize {
        scan_gui_source("t.tsx", src, &test_surface()).unchecked
    }

    /// The calls that shipped broken (SSOT section 1.2), as they were written.
    #[test]
    fn flags_the_original_broken_calls() {
        for (src, want) in [
            (
                "invokeCmd<Out>('execute_command', {\n  path: ['check'],\n  args: { __argv: [] },\n})",
                "execute_command_missing_positional",
            ),
            (
                "runAction('Repository health', ['check', 'workspace'])",
                "run_wrapper_bare_positional",
            ),
            (
                "runAction('Vox check', ['check'])",
                "run_wrapper_missing_positional",
            ),
            (
                "runAction('List changed files', ['diff'])",
                "run_wrapper_invalid",
            ),
            (
                "voxTransport.executeCommand(['check'], { crate: crateName })",
                "executeCommand_invalid",
            ),
            (
                "invokeCmd('execute_command', { path: ['mens', 'serve'], args: { __argv: ['--port', '8089', '--model', `x/${m}`] } })",
                "execute_command_profile",
            ),
            (
                "invokeCmd('execute_command', { path: ['mens', 'corpus', 'generate'], args: { __argv: ['--spoke', id] } })",
                "execute_command_invalid",
            ),
            (
                "{ id: 'run-tests', label: 'Run', path: ['check'] },",
                "path_row_missing_positional",
            ),
            (
                "{ path: ['audit'], fallbackPath: ['check'] },",
                "path_row_missing_positional",
            ),
        ] {
            assert_eq!(kinds(src), [want], "{src}");
        }
    }

    #[test]
    fn checks_flags_after_a_template_literal() {
        let src = "invokeCmd('execute_command', { path: ['mens', 'serve2'], args: {} });
invokeCmd('execute_command', { path: ['mens', 'corpus', 'generate'], args: { __argv: ['--output', `${dir}/x`, '--spoke', id] } })";
        let scan = scan_gui_source("t.tsx", src, &test_surface());
        assert!(
            scan.findings.iter().any(|f| f.message.contains("--spoke")),
            "{:?}",
            scan.findings
        );
        assert_eq!(scan.unchecked, 0);
    }

    #[test]
    fn counts_calls_it_cannot_check() {
        for src in [
            "voxTransport.executeCommand(path, args)",
            "voxTransport.executeCommand(['audit', key], {})",
            "voxTransport.executeCommand([subcmd, '-p', crateName], {})",
            "voxTransport.executeCommand(['check', ...targets], {})",
            "invokeCmd('execute_command', { path: card.path, args: { __argv: [] } })",
            "invokeCmd('execute_command', { path: ['audit', 'code'], args: { __argv: argv } })",
            "invokeCmd('execute_command', payload)",
        ] {
            assert_eq!(unchecked(src), 1, "{src}");
            assert!(kinds(src).is_empty(), "{src}");
        }
        assert_eq!(
            unchecked("async executeCommand(\n path: string[],\n) {}"),
            0
        );
        assert_eq!(
            unchecked("voxTransport.executeCommand(['audit', 'code'], {})"),
            0
        );
    }

    #[test]
    fn accepts_rows_and_calls_that_supply_the_file() {
        for src in [
            "{ path: ['check'], rawArgs: 'scripts/setup.vox' }",
            "runAction(`Check ${f}`, ['check'], [selected])",
            "invokeCmd('execute_command', { path: ['check'], args: { __argv: ['--json', file] } })",
            "voxTransport.executeCommand(['check'], { __positionals: [file] })",
        ] {
            assert!(kinds(src).is_empty(), "{src}: {:?}", kinds(src));
        }
    }

    #[test]
    fn repo_gui_sources_are_clean_and_within_the_unchecked_baseline() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        crate::command_catalog::run_on_big_stack(|| run(&root, false, false)).expect("gate passes");
    }
}
