//! In-process `vox_compiler` frontend + 16 MiB scoped `Interpreter` harness oracle,
//! anti-tautology `wrong_stub` rejection, and `dogfood_v4` declaration-context scaffolding.

use std::sync::LazyLock;

use regex::Regex;
use serde::{Deserialize, Serialize};
use vox_compiler::eval::Interpreter;
use vox_compiler::pipeline::run_frontend_str;

use crate::humaneval_runner::{canary, compose};

/// Result of in-process compilation, anti-stub, and `__vox_eval_harness` execution.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OracleVerification {
    pub pass: bool,
    pub pass_compile: bool,
    pub pass_exec: Option<bool>,
    pub anti_stub_pass: bool,
    pub constraint_adherence: bool,
    pub construct_richness_score: f64,
    pub used_scaffolding: bool,
    pub error: Option<String>,
}

/// Result of `verify_with_wrong_stub_rejection(code, harness, wrong_stub)`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AntiTautologyVerification {
    pub valid: bool,
    pub code_verdict: OracleVerification,
    pub wrong_stub_verdict: OracleVerification,
    pub failure_reason: Option<String>,
}

/// Result of declaration-context scaffolding for context-dependent surface constructs.
#[derive(Debug, Clone)]
pub struct ScaffoldedSnippet {
    /// Combined module text submitted to `vox_compiler::pipeline::run_frontend_str`.
    pub combined_source: String,
    /// Extracted normalized assistant snippet (supervised target).
    pub extracted_snippet: String,
    /// Whether ambient prelude stubs or surface rewrites were applied.
    pub used_scaffolding: bool,
    /// Number of bodyless prelude function/endpoint signatures given dummy bodies.
    pub synthesized_stub_fns: usize,
}

/// Run compiler/interpreter verification on a dedicated 16 MiB stack thread.
pub fn with_oracle_stack<R: Send>(f: impl FnOnce() -> R + Send) -> R {
    std::thread::scope(|s| {
        std::thread::Builder::new()
            .name("vox-v7-harness-oracle".to_string())
            .stack_size(16 * 1024 * 1024)
            .spawn_scoped(s, f)
            .expect("spawn 16 MiB v7 harness oracle thread")
            .join()
            .unwrap_or_else(|e| std::panic::resume_unwind(e))
    })
}

/// Extract generated `.vox` source from raw model/corpus completion (strips `<think>`, JSON `vox_snippet`, fences).
#[must_use]
pub fn extract_vox_code(completion: &str) -> String {
    let post_think = if let Some(idx) = completion.rfind("</think>") {
        &completion[idx + "</think>".len()..]
    } else if completion.trim_start().starts_with("<think>") {
        ""
    } else {
        completion
    };
    let trimmed = post_think.trim();
    if trimmed.starts_with('{')
        && let Ok(val) = serde_json::from_str::<serde_json::Value>(trimmed)
        && let Some(snippet) = val.get("vox_snippet").and_then(|v| v.as_str())
    {
        return snippet.trim().to_string();
    }
    if let Some(start) = trimmed.find("```") {
        let after = &trimmed[start + 3..];
        let body_start = after.find('\n').map_or(0, |nl| nl + 1);
        let body = &after[body_start..];
        if let Some(end) = body.find("```") {
            return body[..end].trim().to_string();
        }
        return body.trim().to_string();
    }
    trimmed.to_string()
}

/// Count placeholder/stub marker categories (matching `vox-ml-cli` anti-stub semantics).
#[must_use]
pub fn placeholder_marker_hits(source: &str) -> usize {
    static CATEGORIES: LazyLock<[Regex; 8]> = LazyLock::new(|| {
        [
            Regex::new(r"(?i)todo!\s*\(").expect("regex"),
            Regex::new(r"(?i)unimplemented!\s*\(").expect("regex"),
            Regex::new(r"(?i)\btodo\b").expect("regex"),
            Regex::new(r"(?i)\btbd\b").expect("regex"),
            Regex::new(r"(?i)\bplaceholder\b").expect("regex"),
            Regex::new(r"(?i)\bstub\b").expect("regex"),
            Regex::new(r"(?i)not\s+implemented").expect("regex"),
            Regex::new(r"(?i)coming\s+soon").expect("regex"),
        ]
    });
    CATEGORIES.iter().filter(|re| re.is_match(source)).count()
}

/// True if `source` is empty or has only hollow stub bodies (`{}`, `...`, `pass`, `todo!()`).
#[must_use]
pub fn is_trivial_placeholder_output(source: &str) -> bool {
    let trimmed = source.trim();
    if trimmed.is_empty() || matches!(trimmed, ";" | "{}" | "..." | "return") {
        return true;
    }
    let is_hollow = |line: &str| {
        let s = line
            .trim()
            .trim_end_matches(';')
            .trim()
            .to_ascii_lowercase();
        s.is_empty()
            || matches!(
                s.as_str(),
                "..." | "todo!()" | "unimplemented!()" | "pass" | "return" | "return ()" | "()"
            )
    };
    let lines: Vec<&str> = trimmed
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty() && !l.starts_with("//"))
        .collect();
    if lines.is_empty() || lines.iter().all(|l| is_hollow(l)) {
        return true;
    }
    if let (Some(open), Some(close)) = (trimmed.find('{'), trimmed.rfind('}'))
        && close > open
    {
        let body: Vec<&str> = trimmed[open + 1..close]
            .lines()
            .map(str::trim)
            .filter(|l| !l.is_empty() && !l.starts_with("//"))
            .collect();
        if body.is_empty() || body.iter().all(|l| is_hollow(l)) {
            return true;
        }
    }
    false
}

/// Check negative surface constraints (zero retired `@endpoint`/`@query`/`@mutation`/`@table` decorators or chatty prose).
#[must_use]
pub fn check_negative_constraints(raw_completion: &str) -> bool {
    let lower = raw_completion.to_ascii_lowercase();
    let retired = [
        "@endpoint",
        "@mutation",
        "@server",
        "@query",
        "@table",
        "@tool",
        "@resource",
        "@form",
        "@index",
    ];
    let chatty = [
        "here is the",
        "here's the",
        "certainly!",
        "sure!",
        "i hope this helps",
        "as an ai",
    ];
    !retired.iter().any(|d| lower.contains(d)) && !chatty.iter().any(|p| lower.contains(p))
}

fn rejects_harness_rebinding(candidate: &str, allow_candidate_main: bool) -> Option<String> {
    if let Some(reason) = canary::rejects_at_ingest(candidate)
        && (!allow_candidate_main || !reason.contains("`main`"))
    {
        return Some(reason);
    }
    for line in candidate.lines() {
        let trimmed = line.trim_start();
        for kw in ["let ", "fn "] {
            if let Some(rest) = trimmed.strip_prefix(kw) {
                let name: String = rest
                    .trim_start()
                    .trim_start_matches("mut ")
                    .chars()
                    .take_while(|c| c.is_alphanumeric() || *c == '_')
                    .collect();
                if name == "__vox_eval_harness" {
                    return Some("candidate rebinds `__vox_eval_harness`".to_string());
                }
            }
        }
    }
    None
}

fn new_bounded_interpreter() -> Interpreter {
    let mut interp = Interpreter::new(100_000);
    interp.max_eval_depth = 96;
    interp.max_string_bytes = Some(1_048_576);
    interp
}

fn run_module_tests(hir: &vox_compiler::hir::HirModule) -> Option<bool> {
    if hir.tests.is_empty() {
        return None;
    }
    let mut interp = new_bounded_interpreter();
    if interp.run_module(hir).is_err() {
        return Some(false);
    }
    for t in &hir.tests {
        if interp.call(&t.name, vec![]).is_err() {
            return Some(false);
        }
    }
    Some(true)
}

fn run_harness_inner(candidate_code: &str, harness_src: &str) -> Result<bool, String> {
    let h = harness_src.trim();
    if h.is_empty() {
        return Ok(true);
    }
    let uses_eval_harness = h.contains("fn __vox_eval_harness");
    let harness_uses_main =
        !uses_eval_harness && (h.starts_with("fn main(") || h.contains("\nfn main("));
    let body = if harness_uses_main {
        compose::strip_candidate_main(candidate_code)
    } else {
        candidate_code.to_string()
    };
    if let Some(reason) = rejects_harness_rebinding(&body, !harness_uses_main) {
        return Err(reason);
    }
    let combined = format!("{}\n\n{}\n", body.trim_end(), h);
    let res = run_frontend_str(&combined, "v7_oracle_harness.vox")
        .map_err(|e| format!("harness parse error: {e}"))?;
    if res.has_errors() {
        return Err(format!(
            "harness typecheck failed ({} errors)",
            res.error_count()
        ));
    }
    let mut interp = new_bounded_interpreter();
    if interp.run_module(&res.hir).is_err() {
        return Ok(false);
    }
    let mut executed = false;
    if res
        .hir
        .functions
        .iter()
        .any(|f| f.name == "__vox_eval_harness")
    {
        executed = true;
        if interp.call("__vox_eval_harness", vec![]).is_err() {
            return Ok(false);
        }
    } else if harness_uses_main && res.hir.functions.iter().any(|f| f.name == "main") {
        executed = true;
        if interp.call("main", vec![]).is_err() {
            return Ok(false);
        }
    }
    for test_fn in &res.hir.tests {
        executed = true;
        if interp.call(&test_fn.name, vec![]).is_err() {
            return Ok(false);
        }
    }
    if !executed {
        return Err(
            "test_harness defined no runnable entrypoint (__vox_eval_harness, main, or @test)"
                .to_string(),
        );
    }
    Ok(true)
}

/// Verify `completion` in-process (`parse` + `typeck` + optional `__vox_eval_harness` on 16 MiB stack).
#[must_use]
pub fn verify_with_harness(completion: &str, test_harness: Option<&str>) -> OracleVerification {
    with_oracle_stack(|| verify_source_inner(completion, None, test_harness, false, false))
}

fn verify_source_inner(
    raw_completion: &str,
    compile_override: Option<&str>,
    test_harness: Option<&str>,
    used_scaffolding: bool,
    skip_auto_tests: bool,
) -> OracleVerification {
    let extracted = extract_vox_code(raw_completion);
    let compile_target = compile_override.unwrap_or(&extracted);
    let non_empty = !extracted.trim().is_empty();
    let placeholder_hits = placeholder_marker_hits(&extracted);
    let trivial = is_trivial_placeholder_output(&extracted);
    let anti_stub_pass = placeholder_hits == 0 && !trivial;
    let constraint_adherence = check_negative_constraints(&extracted);
    let richness = vox_compiler::ast_eval(compile_target).coverage_score();

    let mut pass_compile = false;
    let mut pass_exec = None;
    let mut error = None;

    if non_empty {
        match run_frontend_str(compile_target, "v7_oracle_candidate.vox") {
            Ok(res) => {
                if !res.has_errors() {
                    pass_compile = true;
                    if !skip_auto_tests {
                        pass_exec = run_module_tests(&res.hir);
                    }
                } else {
                    error = res.diagnostics.first().map(|d| d.message.clone());
                }
            }
            Err(e) => error = Some(e.to_string()),
        }
    }

    let normalized_harness = test_harness.map(str::trim).filter(|s| !s.is_empty());
    if let Some(h) = normalized_harness {
        if pass_compile {
            match run_harness_inner(compile_target, h) {
                Ok(ok) => pass_exec = Some(ok),
                Err(e) => {
                    pass_exec = Some(false);
                    error = Some(e);
                }
            }
        } else {
            pass_exec = Some(false);
        }
    }

    let pass = if normalized_harness.is_some() {
        pass_compile && anti_stub_pass && constraint_adherence && pass_exec == Some(true)
    } else {
        pass_compile && anti_stub_pass && constraint_adherence && pass_exec.unwrap_or(true)
    };

    OracleVerification {
        pass,
        pass_compile,
        pass_exec,
        anti_stub_pass,
        constraint_adherence,
        construct_richness_score: richness,
        used_scaffolding,
        error,
    }
}

/// Anti-tautology gate: proves `harness` passes `code` AND rejects `wrong_stub`.
#[must_use]
pub fn verify_with_wrong_stub_rejection(
    code: &str,
    harness: &str,
    wrong_stub: &str,
) -> AntiTautologyVerification {
    with_oracle_stack(|| {
        let h = harness.trim();
        if h.is_empty() {
            let empty_v = verify_source_inner(code, None, None, false, false);
            return AntiTautologyVerification {
                valid: false,
                code_verdict: empty_v.clone(),
                wrong_stub_verdict: empty_v,
                failure_reason: Some("empty test_harness cannot reject wrong_stub".to_string()),
            };
        }
        let code_v = verify_source_inner(code, None, Some(h), false, false);
        let stub_v = verify_source_inner(wrong_stub, None, Some(h), false, false);
        let code_ok = code_v.pass && code_v.pass_compile && code_v.pass_exec == Some(true);
        // Note: `stub_v` may have `anti_stub_pass == false` on a stub while a tautological
        // harness still returns `pass_exec == Some(true)`! Must check `pass_exec == Some(false)`!
        let stub_rejected = !stub_v.pass && stub_v.pass_exec == Some(false);
        let failure_reason = if !code_ok {
            Some(format!(
                "reference code failed harness (compile={}, exec={:?}, err={:?})",
                code_v.pass_compile, code_v.pass_exec, code_v.error
            ))
        } else if !stub_rejected {
            Some(format!(
                "tautological harness accepted wrong_stub (pass={}, exec={:?})",
                stub_v.pass, stub_v.pass_exec
            ))
        } else {
            None
        };
        AntiTautologyVerification {
            valid: code_ok && stub_rejected,
            code_verdict: code_v,
            wrong_stub_verdict: stub_v,
            failure_reason,
        }
    })
}

fn default_expr_for_return_type(ret_ty: &str) -> String {
    let t = ret_ty.trim();
    if t.is_empty() || t == "Unit" {
        return "()".to_string();
    }
    if t == "int" {
        return "0".to_string();
    }
    if t == "float" || t == "dec" {
        return "0.0".to_string();
    }
    if t == "bool" {
        return "true".to_string();
    }
    if t == "str" {
        return "\"ok\"".to_string();
    }
    if t.starts_with("list[") {
        return "[]".to_string();
    }
    if t.starts_with("Option[") {
        return "None".to_string();
    }
    if let Some(inner) = t.strip_prefix("Result[").and_then(|s| s.strip_suffix(']')) {
        let ok_ty = inner.split(',').next().unwrap_or("str").trim();
        return format!("Ok({})", default_expr_for_return_type(ok_ty));
    }
    "()".to_string()
}

fn normalize_surface_construct_heads(src: &str) -> (String, bool) {
    let mut out = Vec::new();
    let mut pending_routes: Vec<(String, String)> = Vec::new();
    let mut pending_route_path: Option<String> = None;
    let mut changed = false;

    for line in src.lines() {
        let trimmed = line.trim();
        if let Some(rest) = trimmed
            .strip_prefix("@route(")
            .and_then(|s| s.strip_suffix(')'))
        {
            let path = rest.trim().trim_matches('"').to_string();
            pending_route_path = Some(path);
            changed = true;
            continue;
        }
        // `@auth(scheme: bearer)` legacy key -> canonical `@auth(provider: "bearer")`
        if trimmed.starts_with("@auth(") && trimmed.contains("scheme:") {
            out.push(line.replace("scheme:", "provider:"));
            changed = true;
            continue;
        }
        // `action name(...)` or `@action fn name(...)` -> canonical `server name(...)`
        if let Some(rest) = trimmed
            .strip_prefix("@action fn ")
            .or_else(|| trimmed.strip_prefix("@action "))
            .or_else(|| trimmed.strip_prefix("action "))
            && rest
                .chars()
                .next()
                .is_some_and(|c| c.is_ascii_alphabetic() || c == '_')
        {
            out.push(format!("server {rest}"));
            changed = true;
            continue;
        }
        // `page Name(...) { ... }` -> `component Name(...) { ... }`
        if let Some(rest) = trimmed.strip_prefix("page ")
            && rest.chars().next().is_some_and(char::is_uppercase)
        {
            let comp_name: String = rest
                .chars()
                .take_while(|c| c.is_alphanumeric() || *c == '_')
                .collect();
            let with_parens = if rest[comp_name.len()..].trim_start().starts_with('{') {
                format!("component {comp_name}() {}", &rest[comp_name.len()..])
            } else {
                format!("component {rest}")
            };
            if let Some(p) = pending_route_path.take() {
                pending_routes.push((p, comp_name));
            }
            out.push(with_parens);
            changed = true;
            continue;
        }
        if let Some(rest) = trimmed.strip_prefix("component ")
            && let Some(p) = pending_route_path.take()
        {
            let comp_name: String = rest
                .chars()
                .take_while(|c| c.is_alphanumeric() || *c == '_')
                .collect();
            if !comp_name.is_empty() {
                pending_routes.push((p, comp_name));
            }
        }
        // Legacy `test my_test { ... }` without `@test fn` -> `@test\nfn my_test() { ... }`
        if let Some(rest) = trimmed.strip_prefix("test ")
            && rest.contains('{')
            && !rest.contains('(')
        {
            let name: String = rest
                .chars()
                .take_while(|c| c.is_alphanumeric() || *c == '_')
                .collect();
            let tail = rest[name.len()..].trim_start();
            out.push(format!("@test\nfn {name}() {tail}"));
            changed = true;
            continue;
        }
        out.push(line.to_string());
    }

    if !pending_routes.is_empty() {
        out.push("routes {".to_string());
        for (p, comp) in pending_routes {
            out.push(format!("    \"{p}\" to {comp}"));
        }
        out.push("}".to_string());
    }
    (out.join("\n"), changed)
}

fn scaffold_prelude_block(raw_prelude: &str) -> (String, usize) {
    let (norm, _) = normalize_surface_construct_heads(raw_prelude);
    let lines: Vec<&str> = norm.lines().collect();
    let mut out = Vec::new();
    let mut i = 0usize;
    let mut stub_count = 0usize;

    while i < lines.len() {
        let t = lines[i].trim();
        // Ensure `table Name {` without `id:` or `(pk:` gets `table(pk: <first_col>) Name {` (E1042).
        if let Some(rest) = t.strip_prefix("table ")
            && rest.ends_with('{')
            && !t.starts_with("table(")
        {
            let mut body_lines = Vec::new();
            let mut j = i + 1;
            let mut has_id = false;
            let mut first_col: Option<String> = None;
            while j < lines.len() {
                let bt = lines[j].trim();
                body_lines.push(lines[j]);
                if bt == "}" {
                    break;
                }
                if !bt.starts_with("//")
                    && let Some((col, _)) = bt.split_once(':')
                {
                    let c = col.trim();
                    if c == "id" {
                        has_id = true;
                    }
                    if first_col.is_none() && !c.is_empty() {
                        first_col = Some(c.to_string());
                    }
                }
                j += 1;
            }
            if !has_id && let Some(pk) = first_col {
                out.push(format!("table(pk: {pk}) {rest}"));
            } else {
                out.push(lines[i].to_string());
            }
            for bl in body_lines {
                out.push(bl.to_string());
            }
            i = (j + 1).min(lines.len());
            continue;
        }

        // Bodyless component stub in `"The file already defines:"` prelude (e.g. `component NavBar()`):
        if t.starts_with("component ") && !t.contains('{') {
            let head = if t.contains('(') {
                lines[i].trim_end().to_string()
            } else {
                format!("{}()", lines[i].trim_end())
            };
            out.push(format!(
                "{head} {{\n    view: stack() {{ text() {{ \"ok\" }} }}\n}}"
            ));
            stub_count += 1;
            i += 1;
            continue;
        }

        // Bodyless signature stub in `"The file already defines:"` prelude:
        let is_sig_head = [
            "fn ",
            "query ",
            "mutation ",
            "server ",
            "activity ",
            "workflow ",
        ]
        .iter()
        .any(|kw| t.starts_with(kw));
        if is_sig_head && !t.ends_with('{') && !t.contains('{') {
            let ret_ty = t
                .rsplit_once(" to ")
                .map(|(_, r)| r.trim())
                .unwrap_or("Unit");
            let def_expr = default_expr_for_return_type(ret_ty);
            out.push(format!(
                "{} {{\n    return {def_expr}\n}}",
                lines[i].trim_end()
            ));
            stub_count += 1;
            i += 1;
            continue;
        }

        out.push(lines[i].to_string());
        i += 1;
    }
    (out.join("\n"), stub_count)
}

fn extract_prompt_prelude(prompt: &str) -> Option<String> {
    let marker = "The file already defines:";
    let idx = prompt.find(marker)?;
    let tail = &prompt[idx + marker.len()..];
    let fence_start = tail.find("```")?;
    let after = &tail[fence_start + 3..];
    let body_start = after.find('\n').map_or(0, |nl| nl + 1);
    let body = &after[body_start..];
    let end = body.find("```").unwrap_or(body.len());
    let extracted = body[..end].trim();
    (!extracted.is_empty()).then(|| extracted.to_string())
}

fn scaffold_missing_jsx_components(source: &str) -> (String, bool) {
    static ROUTE_TARGET_RE: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r#""[^"]+"\s+to\s+([A-Z][A-Za-z0-9_]*)"#).expect("regex"));
    static CALL_COMP_RE: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"\b([A-Z][A-Za-z0-9_]*)\s*\(\s*\)").expect("regex"));
    let mut extras = Vec::new();
    for re in [&*ROUTE_TARGET_RE, &*CALL_COMP_RE] {
        for cap in re.captures_iter(source) {
            let comp = &cap[1];
            if matches!(comp, "Ok" | "Err" | "Error" | "Some" | "None") {
                continue;
            }
            let decl_pat = format!("component {comp}");
            let form_pat = format!("form {comp}");
            let type_pat = format!("type {comp}");
            if !source.contains(&decl_pat)
                && !source.contains(&form_pat)
                && !source.contains(&type_pat)
                && !extras.iter().any(|s: &String| s.contains(&decl_pat))
            {
                extras.push(format!(
                    "component {comp}() {{\n    view: stack() {{ text() {{ \"ok\" }} }}\n}}"
                ));
            }
        }
    }
    if extras.is_empty() {
        (source.to_string(), false)
    } else {
        (format!("{}\n\n{}", extras.join("\n\n"), source), true)
    }
}

/// Build declaration-context scaffolding for surface constructs (`action`, `workflow`, `page`, `query`, `mutation`, `@test`).
#[must_use]
pub fn scaffold_declaration_context(
    prompt: &str,
    raw_completion: &str,
    _category_hint: Option<&str>,
) -> ScaffoldedSnippet {
    let extracted = extract_vox_code(raw_completion);
    let (norm_snippet, rewrote_head) = normalize_surface_construct_heads(&extracted);
    let mut used_scaffolding = rewrote_head;
    let mut synthesized_stub_fns = 0usize;

    let with_prelude = if let Some(raw_prelude) = extract_prompt_prelude(prompt) {
        let (scaff_prelude, stubs) = scaffold_prelude_block(&raw_prelude);
        synthesized_stub_fns = stubs;
        used_scaffolding = true;
        format!("{scaff_prelude}\n\n{norm_snippet}")
    } else {
        norm_snippet.clone()
    };

    let (final_src, added_comp) = scaffold_missing_jsx_components(&with_prelude);
    if added_comp {
        used_scaffolding = true;
    }

    ScaffoldedSnippet {
        combined_source: final_src,
        extracted_snippet: extracted,
        used_scaffolding,
        synthesized_stub_fns,
    }
}

/// Compile-verify a `dogfood_v4` / `v7` snippet directly first, falling back to declaration-context scaffolding.
#[must_use]
pub fn verify_with_scaffolding(
    prompt: &str,
    raw_completion: &str,
    category_hint: Option<&str>,
    test_harness: Option<&str>,
) -> OracleVerification {
    with_oracle_stack(|| {
        let direct = verify_source_inner(raw_completion, None, test_harness, false, false);
        if direct.pass {
            return direct;
        }
        let scaff = scaffold_declaration_context(prompt, raw_completion, category_hint);
        if !scaff.used_scaffolding {
            return direct;
        }
        let mut res = verify_source_inner(
            raw_completion,
            Some(&scaff.combined_source),
            test_harness,
            true,
            scaff.synthesized_stub_fns > 0 && test_harness.is_none(),
        );
        // Surface legacy `@action` / `@auth(scheme: ...)` normalized cleanly in `combined_source`:
        res.constraint_adherence = check_negative_constraints(&scaff.combined_source);
        res.pass = if test_harness.map(str::trim).is_some_and(|s| !s.is_empty()) {
            res.pass_compile
                && res.anti_stub_pass
                && res.constraint_adherence
                && res.pass_exec == Some(true)
        } else {
            res.pass_compile
                && res.anti_stub_pass
                && res.constraint_adherence
                && res.pass_exec.unwrap_or(true)
        };
        res
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn verify_with_wrong_stub_rejection_catches_tautological_harness() {
        let good_code = "fn double_val(x: int) to int {\n    return x * 2\n}";
        let wrong_stub = "fn double_val(x: int) to int {\n    return 0\n}";
        let real_harness = "fn __vox_eval_harness() to str {\n    assert(double_val(0) == 0)\n    assert(double_val(7) == 14)\n    return \"ok\"\n}";
        let taut_harness = "fn __vox_eval_harness() to str {\n    assert(double_val(0) == 0)\n    return \"ok\"\n}";

        let ok = verify_with_wrong_stub_rejection(good_code, real_harness, wrong_stub);
        assert!(
            ok.valid,
            "honest harness must pass: {:?}",
            ok.failure_reason
        );
        assert_eq!(ok.code_verdict.pass_exec, Some(true));
        assert_eq!(ok.wrong_stub_verdict.pass_exec, Some(false));

        let bad = verify_with_wrong_stub_rejection(good_code, taut_harness, wrong_stub);
        assert!(
            !bad.valid,
            "tautological harness accepting 0 stub must be rejected"
        );
    }

    #[test]
    fn scaffolding_verifies_dogfood_v4_surface_constructs() {
        // 1. query + prompt table without `id` field (E1042)
        let q_prompt = "Write a Vox query\n\nThe file already defines:\n```vox\ntable Message {\n    room_id: str\n    body: str\n}\n```";
        let q_resp = "query list_messages() to list[Message] {\n    return []\n}";
        assert!(verify_with_scaffolding(q_prompt, q_resp, Some("query"), None).pass);

        // 2. mutation + prompt ADT
        let m_prompt = "Create mutation\n\nThe file already defines:\n```vox\ntype AddErr =\n    | BadInput(msg: str)\n```";
        let m_resp =
            "mutation create_item(name: str) to Result[str, AddErr] {\n    return Ok(name)\n}";
        assert!(verify_with_scaffolding(m_prompt, m_resp, Some("mutation"), None).pass);

        // 3. @test + bodyless signature stub in prompt
        let t_prompt = "Write test\n\nThe file already defines:\n```vox\nfn is_valid_body(body: str) to bool\n```";
        let t_resp = "@test\nfn test_valid_body() {\n    assert(is_valid_body(\"hi\") is true)\n}";
        assert!(verify_with_scaffolding(t_prompt, t_resp, Some("test"), None).pass);

        // 4. workflow + bodyless activity signature in prompt
        let w_prompt = "Write workflow\n\nThe file already defines:\n```vox\nactivity charge_card(amount: int) to Result[str]\n```";
        let w_resp = "workflow checkout(amount: int) to Result[str] {\n    let tx = charge_card(amount)?\n    return Ok(tx)\n}";
        assert!(verify_with_scaffolding(w_prompt, w_resp, Some("workflow"), None).pass);

        // 5. action surface construct
        let a_resp = "action archive_ticket(ticket_id: str) to Result[str] {\n    if len(ticket_id) is 0 { return Error(\"empty\") }\n    return Ok(ticket_id)\n}";
        assert!(verify_with_scaffolding("Write action", a_resp, Some("action"), None).pass);

        // 6. page / routes surface construct (`page Dashboard` + `@route` + child `NavBar()`)
        let p_resp = "{\"construct\":\"page\",\"name\":\"Dashboard\",\"vox_snippet\":\"@route(\\\"/dash\\\")\\npage Dashboard() {\\n  view: stack() {\\n    NavBar()\\n    heading(level=1) { \\\"Dashboard\\\" }\\n  }\\n}\"}";
        let p_verdict = verify_with_scaffolding("Write Dashboard page", p_resp, Some("page"), None);
        assert!(
            p_verdict.pass,
            "page scaffolding failed: {:?}",
            p_verdict.error
        );
        // Also verify standalone `routes { ... }` referencing external page component
        let r_verdict = verify_with_scaffolding(
            "Define routes",
            "routes {\n    \"/home\" to HomePage\n}",
            Some("page"),
            None,
        );
        assert!(
            r_verdict.pass,
            "routes scaffolding failed: {:?}",
            r_verdict.error
        );
    }
}
