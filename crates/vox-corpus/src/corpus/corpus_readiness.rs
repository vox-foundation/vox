//! B2.1 — Corpus readiness gate & `.vox` deterministic compiler/interpreter admission (`CORPUS-02`).
//!
//! Checks whether a corpus has enough rows AND sufficient semantic diversity
//! before any GPU training spend is authorized, and gates positive `.vox` training
//! records through `lex -> parse -> HIR -> typeck -> interp`.

/// Minimum thresholds a corpus must meet before training may proceed.
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct MinReadiness {
    /// Minimum number of training rows required.
    pub min_rows: usize,
    /// Minimum AST/semantic diversity score (0.0–1.0).
    pub min_ast_diversity: f64,
}

/// Report produced by [`assess_corpus_readiness`].
#[derive(Debug, Clone, serde::Serialize)]
pub struct ReadinessReport {
    /// Number of rows found in the corpus.
    pub rows: usize,
    /// Computed AST diversity score (0.0–1.0).
    pub ast_diversity: f64,
    /// Whether the row count meets the minimum.
    pub rows_ok: bool,
    /// Whether the diversity score meets the minimum.
    pub diversity_ok: bool,
    /// True only when both `rows_ok` and `diversity_ok` are true.
    pub ready: bool,
}

/// Assess whether a corpus (as a slice of JSONL rows) meets the minimum
/// readiness thresholds before GPU training spend is authorized.
///
/// Diversity is measured via [`vox_eval::eval_semantic_entropy`] over all
/// `"task"`, `"output"`, `"response"`, and `"vox_code"` strings found in the
/// rows.  When none are present the score is 0.0.
pub fn assess_corpus_readiness(rows: &[serde_json::Value], min: &MinReadiness) -> ReadinessReport {
    let rows_ok = rows.len() >= min.min_rows;

    // Collect candidate strings for diversity analysis.
    let mut strings: Vec<String> = Vec::with_capacity(rows.len());
    for row in rows {
        for field in &["task", "output", "response", "vox_code"] {
            if let Some(s) = row.get(field).and_then(|v| v.as_str()) {
                strings.push(s.to_owned());
                break; // one string per row is enough for diversity
            }
        }
    }

    let entropy = vox_eval::eval_semantic_entropy(&strings, min.min_ast_diversity);
    let ast_diversity = entropy.ast_diversity;
    let diversity_ok = ast_diversity >= min.min_ast_diversity;
    let ready = rows_ok && diversity_ok;

    ReadinessReport {
        rows: rows.len(),
        ast_diversity,
        rows_ok,
        diversity_ok,
        ready,
    }
}

fn strip_line_comment_preserving_urls(line: &str) -> &str {
    let bytes = line.as_bytes();
    let mut in_double = false;
    let mut in_single = false;
    let mut escaped = false;
    let mut i = 0usize;
    while i < bytes.len() {
        let b = bytes[i];
        if escaped {
            escaped = false;
            i += 1;
            continue;
        }
        if (in_double || in_single) && b == b'\\' {
            escaped = true;
            i += 1;
            continue;
        }
        if !in_single && b == b'"' {
            in_double = !in_double;
            i += 1;
            continue;
        }
        if !in_double && b == b'\'' {
            in_single = !in_single;
            i += 1;
            continue;
        }
        if !in_double
            && !in_single
            && b == b'/'
            && i + 1 < bytes.len()
            && bytes[i + 1] == b'/'
            && (i == 0 || bytes[i - 1] != b':')
        {
            return &line[..i];
        }
        i += 1;
    }
    line
}

/// Strip comments and replace string-literal interiors with spaces so structural scans
/// never trigger on comments or literal strings (preserving brace balance).
fn strip_comments_and_strings(source: &str) -> String {
    let mut out = String::with_capacity(source.len());
    for line in source.lines() {
        let code = strip_line_comment_preserving_urls(line);
        let bytes = code.as_bytes();
        let mut in_double = false;
        let mut in_single = false;
        let mut escaped = false;
        let mut i = 0usize;
        while i < bytes.len() {
            let b = bytes[i];
            if escaped {
                escaped = false;
                out.push(' ');
                i += 1;
                continue;
            }
            if (in_double || in_single) && b == b'\\' {
                escaped = true;
                out.push(' ');
                i += 1;
                continue;
            }
            if !in_single && b == b'"' {
                in_double = !in_double;
                out.push('"');
                i += 1;
                continue;
            }
            if !in_double && b == b'\'' {
                in_single = !in_single;
                out.push('\'');
                i += 1;
                continue;
            }
            if in_double || in_single {
                out.push(' ');
                i += 1;
                continue;
            }
            if b.is_ascii() {
                out.push(b as char);
                i += 1;
            } else if let Some(ch) = code[i..].chars().next() {
                out.push(ch);
                i += ch.len_utf8();
            } else {
                break;
            }
        }
        out.push('\n');
    }
    out
}

fn extract_brace_bodies_after_keyword(
    code: &str,
    keyword: &str,
    require_word_boundary: bool,
) -> Vec<String> {
    let mut bodies = Vec::new();
    let bytes = code.as_bytes();
    let mut search_from = 0usize;
    while let Some(rel) = code[search_from..].find(keyword) {
        let start = search_from + rel;
        let prev_ok = !require_word_boundary
            || start == 0
            || !(bytes[start - 1].is_ascii_alphanumeric() || bytes[start - 1] == b'_');
        let after_idx = start + keyword.len();
        let next_ok = !require_word_boundary
            || after_idx >= bytes.len()
            || !(bytes[after_idx].is_ascii_alphanumeric() || bytes[after_idx] == b'_');
        search_from = after_idx;
        if !prev_ok || !next_ok {
            continue;
        }
        if let Some(open_rel) = code[after_idx..].find('{') {
            let body_start = after_idx + open_rel;
            let mut depth = 0usize;
            let mut body_end = None;
            for (offset, ch) in code[body_start..].char_indices() {
                if ch == '{' {
                    depth += 1;
                } else if ch == '}' {
                    depth = depth.saturating_sub(1);
                    if depth == 0 {
                        body_end = Some(body_start + offset + 1);
                        break;
                    }
                }
            }
            if let Some(end) = body_end {
                bodies.push(code[body_start..end].to_string());
                search_from = end;
            }
        }
    }
    bodies
}

fn contains_retired_syntax(haystack: &str, retired: &str) -> bool {
    let starts_with_word = retired
        .as_bytes()
        .first()
        .is_some_and(|b| b.is_ascii_alphanumeric() || *b == b'_');
    if !starts_with_word {
        return haystack.contains(retired);
    }
    let bytes = haystack.as_bytes();
    let mut offset = 0usize;
    while let Some(pos) = haystack[offset..].find(retired) {
        let start = offset + pos;
        let prev_ok = start == 0
            || !(bytes[start - 1] == b'@'
                || bytes[start - 1].is_ascii_alphanumeric()
                || bytes[start - 1] == b'_');
        if prev_ok {
            return true;
        }
        offset = start + retired.len();
    }
    false
}

/// Deterministic check for retired Vox decorators, deprecated keywords (`LEXER_DEPRECATED_DECORATORS`,
/// `LEXER_DEPRECATED_KEYWORDS`), bare-keyword Grammar Unification rules, and VoxLang sandbox invariants.
#[must_use]
pub fn check_vox_retired_and_enforcement_rules(source: &str) -> Vec<String> {
    let trimmed = source.trim();
    let sanitized = strip_comments_and_strings(trimmed);
    let mut violations = Vec::new();

    for (retired, canonical) in [
        ("@island", "component Name() { ... }"),
        ("@endpoint", "server / query / mutation bare-keyword block"),
        ("@component", "component Name() { ... }"),
        ("@table", "table Name { ... }"),
        ("@index", "index Table.idx on (...)"),
        ("@query", "query name(...) to T { ... }"),
        ("@mutation", "mutation name(...) to T { ... }"),
        ("@server", "server name(...) to T { ... }"),
        ("@tool", "tool name(...) to T { ... }"),
        ("@mcp.tool", "tool name(...) to T { ... }"),
        ("@resource", "resource \"uri\" \"desc\" name() to T { ... }"),
        (
            "@mcp.resource",
            "resource \"uri\" \"desc\" name() to T { ... }",
        ),
        ("@form", "form Name { ... }"),
        ("@mobile.native", "@place(native)"),
        ("@native", "@place(native)"),
        (
            "@py.import",
            "VoxLang std.* builtins (Python interop retired)",
        ),
        ("@v0", "remove retired @v0 decorator"),
        ("@llm", "@ai"),
        ("query fn ", "query name(...) to T (no `fn`)"),
        ("mutation fn ", "mutation name(...) to T (no `fn`)"),
        ("server fn ", "server name(...) to T (no `fn`)"),
        ("component fn ", "component Name(...) { ... } (no `fn`)"),
        ("durable fn ", "@durable fn"),
        ("pure fn ", "@pure fn"),
        ("scheduled fn ", "@scheduled fn"),
    ] {
        if contains_retired_syntax(&sanitized, retired) {
            violations.push(format!(
                "Retired syntax `{retired}` is forbidden; use `{canonical}` instead"
            ));
        }
    }

    for line in trimmed.lines() {
        let code_line = strip_line_comment_preserving_urls(line).trim();
        if code_line == "ret"
            || code_line.starts_with("ret ")
            || code_line.contains(" ret ")
            || code_line.contains("{ ret ")
        {
            violations.push(
                "Retired keyword `ret` is forbidden (`LEXER_DEPRECATED_KEYWORDS`); use `return`"
                    .to_string(),
            );
            break;
        }
        if code_line.starts_with("environment ") {
            violations.push(
                "Retired keyword `environment` is forbidden (`LEXER_DEPRECATED_KEYWORDS`)"
                    .to_string(),
            );
            break;
        }
        if code_line.contains("fn ") && code_line.contains(") -> ") {
            violations.push(
                "Retired return syntax `) ->` on `fn` is forbidden; use `to <Type>` instead"
                    .to_string(),
            );
            break;
        }
    }

    if trimmed.contains("shell_exec(") {
        violations.push(
            "VoxLang security violation: `shell_exec` sandbox bypass is forbidden; use `std.process`".to_string(),
        );
    }
    for disallowed_pattern in [
        "env.get(\"OPENAI_API_KEY\"",
        "env.get(\"ANTHROPIC_API_KEY\"",
        "env.get(\"GEMINI_API_KEY\"",
        "env.get(\"VOX_SECRET",
    ] {
        if trimmed.contains(disallowed_pattern) {
            violations.push(format!(
                "VoxLang secret-env-guard: direct secret read `{disallowed_pattern}` is forbidden; use `vox_secrets::resolve_secret`"
            ));
        }
    }

    for pure_body in extract_brace_bodies_after_keyword(&sanitized, "@pure", false) {
        for forbidden_effect in [
            "http.",
            "net.",
            "std.fs.",
            "db.",
            "random(",
            "time.now(",
            "std.process.",
        ] {
            if pure_body.contains(forbidden_effect) {
                violations.push(format!(
                    "Effect violation: `@pure fn` must not call side-effectful `{forbidden_effect}`"
                ));
            }
        }
    }

    for wf_body in extract_brace_bodies_after_keyword(&sanitized, "workflow", true) {
        for nondet in ["time.now()", "random(", "uuid()", "crypto.random_bytes()"] {
            if wf_body.contains(nondet) {
                violations.push(format!(
                    "Determinism violation: `workflow` body must not call non-deterministic `{nondet}`; move to an `activity`"
                ));
            }
        }
    }

    violations
}

/// Deterministic `.vox` compiler + interpreter admission gate (`CORPUS-02`).
///
/// Runs `vox_compiler::pipeline::run_frontend_str` (`lex -> parse -> HIR -> typeck`),
/// rejects retired decorator/keyword syntax and language-enforcement violations,
/// and runs an in-process `Interpreter::run_module` smoke check on the lowered HIR.
#[must_use]
pub fn verify_vox_admission(source: &str) -> crate::training::OracleReceipt {
    match verify_vox_admission_hir(source) {
        Ok(_) => crate::training::OracleReceipt {
            spoke: crate::training::SpokeKind::VoxLang,
            passed: true,
            stage: "lex+parse+hir+typeck+interp".to_string(),
            diagnostics: Vec::new(),
            exit_code: Some(0),
        },
        Err(receipt) => receipt,
    }
}

/// Same gate as [`verify_vox_admission`] (the `vox check` frontend: lex, parse, HIR, typeck, plus
/// the interpreter smoke), returning the lowered HIR so callers can run further static passes
/// (`CORP-03` WebIR / VUV v2 validators) without re-parsing.
pub fn verify_vox_admission_hir(
    source: &str,
) -> Result<vox_compiler::hir::HirModule, crate::training::OracleReceipt> {
    use crate::training::{OracleReceipt, SpokeKind};

    let trimmed = source.trim();
    if trimmed.is_empty() {
        return Err(OracleReceipt {
            spoke: SpokeKind::VoxLang,
            passed: false,
            stage: "empty_check".to_string(),
            diagnostics: vec!["Empty .vox snippet rejected".to_string()],
            exit_code: Some(1),
        });
    }

    let rule_violations = check_vox_retired_and_enforcement_rules(trimmed);
    if !rule_violations.is_empty() {
        return Err(OracleReceipt {
            spoke: SpokeKind::VoxLang,
            passed: false,
            stage: "grammar_unification_gate".to_string(),
            diagnostics: rule_violations,
            exit_code: Some(1),
        });
    }

    match vox_compiler::pipeline::run_frontend_str(trimmed, "<corpus_admission.vox>") {
        Ok(res) => {
            let errors: Vec<String> = res
                .diagnostics
                .iter()
                .filter(|d| d.severity == vox_compiler::typeck::diagnostics::TypeckSeverity::Error)
                .map(|d| d.message.clone())
                .collect();
            if !errors.is_empty() {
                return Err(OracleReceipt {
                    spoke: SpokeKind::VoxLang,
                    passed: false,
                    stage: "typeck".to_string(),
                    diagnostics: errors,
                    exit_code: Some(1),
                });
            }

            let mut interp = vox_compiler::eval::Interpreter::new(10_000);
            if let Err(e) = interp.run_module(&res.hir) {
                return Err(OracleReceipt {
                    spoke: SpokeKind::VoxLang,
                    passed: false,
                    stage: "interp_smoke".to_string(),
                    diagnostics: vec![format!("Interpreter module registration failed: {e:?}")],
                    exit_code: Some(1),
                });
            }

            Ok(res.hir)
        }
        Err(err) => Err(OracleReceipt {
            spoke: SpokeKind::VoxLang,
            passed: false,
            stage: "parse".to_string(),
            diagnostics: vec![err.to_string()],
            exit_code: Some(1),
        }),
    }
}

/// Gate a candidate `(prompt, response)` `.vox` pair and construct a verified [`crate::training::TrainingRecordV2`]
/// if and only if [`verify_vox_admission`] passes (`CORPUS-02`).
#[must_use]
pub fn admit_vox_record(
    prompt: &str,
    response: &str,
    origin: &str,
    source_id: &str,
    task_family: &str,
) -> Option<crate::training::TrainingRecordV2> {
    let receipt = verify_vox_admission(response);
    if !receipt.passed {
        return None;
    }
    let provenance = crate::training::RecordProvenance {
        origin: origin.to_string(),
        source_id: source_id.to_string(),
        task_family: task_family.to_string(),
        difficulty: crate::training::construct_difficulty(task_family, "vox_source"),
    };
    Some(crate::training::TrainingRecordV2::new(
        crate::training::SpokeKind::VoxLang,
        prompt,
        crate::training::builtin_system_prompt(),
        response,
        receipt,
        provenance,
    ))
}

/// Canonical VUV v2 underscore primitive tag names from `vox_compiler::lowering_shared::primitive_tags::all_primitives()`,
/// filtering out dashed legacy aliases (`list-item`, `route-outlet`).
#[must_use]
pub fn canonical_vuv_v2_primitives() -> Vec<&'static str> {
    vox_compiler::lowering_shared::primitive_tags::all_primitives()
        .iter()
        .copied()
        .filter(|tag| !matches!(*tag, "list-item" | "route-outlet"))
        .collect()
}

fn contains_ident_followed_by(source: &str, ident: &str, openers: &[char]) -> bool {
    let bytes = source.as_bytes();
    let mut offset = 0usize;
    while let Some(pos) = source[offset..].find(ident) {
        let start = offset + pos;
        let prev_ok =
            start == 0 || !(bytes[start - 1].is_ascii_alphanumeric() || bytes[start - 1] == b'_');
        if prev_ok {
            let after = source[start + ident.len()..].trim_start();
            if after.chars().next().is_some_and(|c| openers.contains(&c)) {
                return true;
            }
        }
        offset = start + ident.len();
    }
    false
}

fn contains_html_tag(source: &str, tag_prefix: &str) -> bool {
    let mut offset = 0usize;
    while let Some(pos) = source[offset..].find(tag_prefix) {
        let after_idx = offset + pos + tag_prefix.len();
        if source[after_idx..]
            .chars()
            .next()
            .is_some_and(|c| c.is_ascii_whitespace() || c == '>' || c == '/')
        {
            return true;
        }
        offset = after_idx;
    }
    false
}

/// Reject React/JSX/Tailwind leaks and hallucinated VUV tags in `.vox` output (`CORP-04`).
#[must_use]
pub fn check_vox_react_jsx_contamination(source: &str) -> Vec<String> {
    let mut violations = Vec::new();
    for (pattern, reason) in [
        ("import react.", "React module import"),
        ("from \"react\"", "React JS import"),
        ("from 'react'", "React JS import"),
        ("use_state", "React-style use_state hook leak"),
    ] {
        if source.contains(pattern) {
            violations.push(format!("React/JSX/VUV violation (`{pattern}`): {reason}"));
        }
    }

    for (ident, openers, label, reason) in [
        (
            "useState",
            &['('][..],
            "useState(",
            "React useState hook leak",
        ),
        (
            "useEffect",
            &['('][..],
            "useEffect(",
            "React useEffect hook leak",
        ),
        (
            "className",
            &['='][..],
            "className=",
            "JSX className attribute leak",
        ),
        (
            "raw_class",
            &['='][..],
            "raw_class=",
            "raw Tailwind escape attribute leak",
        ),
        (
            "onClick",
            &['='][..],
            "onClick=",
            "JSX camelCase onClick attribute leak",
        ),
        (
            "onChange",
            &['='][..],
            "onChange=",
            "JSX camelCase onChange attribute leak",
        ),
        (
            "onSubmit",
            &['='][..],
            "onSubmit=",
            "JSX camelCase onSubmit attribute leak",
        ),
        (
            "scroll_region",
            &['(', '{'][..],
            "scroll_region(",
            "hallucinated VUV tag `scroll_region(` (use canonical `scroll_area(`)",
        ),
        (
            "list_view",
            &['(', '{'][..],
            "list_view(",
            "hallucinated VUV tag `list_view(` (use canonical `list(`)",
        ),
        (
            "tree_view",
            &['(', '{'][..],
            "tree_view(",
            "hallucinated VUV tag `tree_view(`",
        ),
    ] {
        if contains_ident_followed_by(source, ident, openers) {
            violations.push(format!("React/JSX/VUV violation (`{label}`): {reason}"));
        }
    }

    for (tag, label, reason) in [
        ("<div", "<div", "HTML <div> element leak"),
        ("<span", "<span", "HTML <span> element leak"),
        ("<button", "<button", "HTML <button> element leak"),
    ] {
        if contains_html_tag(source, tag) {
            violations.push(format!("React/JSX/VUV violation (`{label}`): {reason}"));
        }
    }

    violations
}

/// Reject ToS-restricted proprietary teacher distillation origins/sources while allowing
/// permissive open-weight teachers, human/repo sources, and synthetic Vox data (`CORP-05`).
pub fn check_permissive_origin_license(origin: &str, source: &str) -> Result<(), String> {
    const RESTRICTED_TOKENS: &[&str] = &[
        "gpt-4",
        "gpt4",
        "gpt-3.5",
        "claude-",
        "anthropic",
        "openai",
        "gemini-1",
        "gemini-2",
        "gemini-pro",
        "proprietary",
    ];
    const PERMISSIVE_TOKENS: &[&str] = &[
        "mit_teacher",
        "apache2_teacher",
        "qwen",
        "deepseek",
        "human",
        "repo_source_pool",
        "vox.",
        "v11",
        "synthetic",
    ];

    let origin_lc = origin.trim().to_ascii_lowercase();
    let source_lc = source.trim().to_ascii_lowercase();

    let origin_is_permissive = PERMISSIVE_TOKENS.iter().any(|p| origin_lc.contains(p));
    let source_is_permissive = PERMISSIVE_TOKENS.iter().any(|p| source_lc.contains(p));

    if let Some(tok) = RESTRICTED_TOKENS.iter().find(|t| origin_lc.contains(*t))
        && !origin_is_permissive
    {
        return Err(format!(
            "Disallowed proprietary/ToS-restricted origin `{origin}` matched `{tok}`"
        ));
    }

    if let Some(tok) = RESTRICTED_TOKENS.iter().find(|t| source_lc.contains(*t))
        && !origin_is_permissive
        && !source_is_permissive
    {
        return Err(format!(
            "Disallowed proprietary/ToS-restricted source `{source}` matched `{tok}`"
        ));
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ready_when_above_thresholds() {
        let templates: Vec<&str> = vec![
            "fn alpha() -> Result { ok() }",
            "if ready { process() } else { skip() }",
            "match mode { A => op_a() _ => op_b() }",
            "for item in batch { handle(item) }",
            "let val = fetch().await?; val",
            "while running { tick() sleep() }",
            "pub struct Config { field: Type }",
            "impl Trait for Foo { fn method(&self) -> R { body() } }",
            "use crate::module::Thing;",
            "pub enum Kind { Alpha Beta Gamma }",
            "async fn serve(ctx: Ctx) -> Response { ctx.run().await }",
            "return Err(anyhow::anyhow!(msg))",
            "let _ = spawn(async move { worker().await });",
            "tracing::info!(target: msg)",
            "assert_eq!(left right msg)",
            "vec![alpha beta gamma delta]",
            "Box::new(handler(config))",
            "Arc::clone(&shared_state)",
            "serde_json::from_str::<T>(raw)?",
            "tokio::select! { a = fut_a => handle_a(a) b = fut_b => handle_b(b) }",
        ];
        let rows: Vec<_> = (0..200)
            .map(|i| {
                serde_json::json!({
                    "task": templates[i % templates.len()],
                    "lane": "test"
                })
            })
            .collect();
        let r = assess_corpus_readiness(
            &rows,
            &MinReadiness {
                min_rows: 100,
                min_ast_diversity: 0.1,
            },
        );
        assert!(r.rows_ok, "200 rows should meet min_rows=100");
        assert!(
            r.ready,
            "should be ready with sufficient rows and diversity (got ast_diversity={})",
            r.ast_diversity
        );
    }

    #[test]
    fn not_ready_when_too_few_rows() {
        let rows: Vec<_> = (0..5)
            .map(|i| serde_json::json!({"task": format!("t{i}")}))
            .collect();
        let r = assess_corpus_readiness(
            &rows,
            &MinReadiness {
                min_rows: 100,
                min_ast_diversity: 0.0,
            },
        );
        assert!(!r.rows_ok, "5 rows should not meet min_rows=100");
        assert!(!r.ready, "not ready with too few rows");
    }

    #[test]
    fn empty_corpus_is_not_ready() {
        let r = assess_corpus_readiness(
            &[],
            &MinReadiness {
                min_rows: 1,
                min_ast_diversity: 0.0,
            },
        );
        assert!(!r.ready);
        assert_eq!(r.rows, 0);
        assert_eq!(r.ast_diversity, 0.0);
    }

    #[test]
    fn diversity_gate_can_block_even_with_enough_rows() {
        let rows: Vec<_> = (0..200)
            .map(|_| serde_json::json!({"task": "same task every time"}))
            .collect();
        let r = assess_corpus_readiness(
            &rows,
            &MinReadiness {
                min_rows: 100,
                min_ast_diversity: 0.9,
            },
        );
        assert!(r.rows_ok, "200 rows meet min_rows");
        assert!(
            !r.diversity_ok,
            "identical rows should fail high diversity threshold"
        );
        assert!(!r.ready);
    }

    #[test]
    fn verify_vox_admission_accepts_valid_vox_and_rejects_broken_or_retired() {
        let valid = "fn add(a: int, b: int) to int { return a + b }";
        let receipt = verify_vox_admission(valid);
        assert!(receipt.passed, "valid vox must pass: {:?}", receipt);
        assert_eq!(receipt.stage, "lex+parse+hir+typeck+interp");

        let rec = admit_vox_record(
            "Write an add function in Vox",
            valid,
            "repo_source",
            "examples/add.vox",
            "vox_fn",
        )
        .expect("admit valid vox record");
        assert!(rec.verify_integrity());

        let retired = "@table type User { name: str }";
        let retired_receipt = verify_vox_admission(retired);
        assert!(!retired_receipt.passed);
        assert_eq!(retired_receipt.stage, "grammar_unification_gate");

        let broken = "fn broken(a: int to int { return a }";
        let broken_receipt = verify_vox_admission(broken);
        assert!(!broken_receipt.passed);
        assert!(admit_vox_record("broken", broken, "synthetic", "broken.vox", "vox_fn").is_none());
    }

    #[test]
    fn canonical_vuv_v2_primitives_returns_51_clean_underscore_tags() {
        let prims = canonical_vuv_v2_primitives();
        assert_eq!(prims.len(), 51, "expected 51 canonical VUV v2 primitives");
        for expected in [
            "scroll_area",
            "app_shell",
            "dock_shell",
            "split_pane",
            "status_bar",
            "rotary_knob",
            "list_item",
            "route_outlet",
        ] {
            assert!(
                prims.contains(&expected),
                "missing canonical primitive {expected}"
            );
        }
        assert!(!prims.contains(&"list-item"));
        assert!(!prims.contains(&"route-outlet"));
        assert!(!prims.contains(&"scroll_region"));
    }

    #[test]
    fn react_jsx_contamination_rejects_leaks_and_accepts_scroll_area() {
        let leaks = [
            "import react.useState\ncomponent Bad() { view: text() { \"x\" } }",
            "import { useState } from \"react\"",
            "import { useEffect } from 'react'",
            "let [x, setX] = use_state(0)",
            "let [x, setX] = useState(0)",
            "useEffect(fn() {})",
            "component Bad() { view: panel(className=\"p-4\") { text() { \"x\" } } }",
            "component Bad() { view: panel(raw_class=\"absolute\") { text() { \"x\" } } }",
            "component Bad() { view: button(onClick={fn() {}}) { \"Go\" } }",
            "component Bad() { view: input(onChange={fn() {}}) }",
            "component Bad() { view: form(onSubmit={fn() {}}) {} }",
            "component Bad() { view: <div class=\"x\">\"hi\"</div> }",
            "component Bad() { view: <span id=\"y\">\"hi\"</span> }",
            "component Bad() { view: <button type=\"button\">\"hi\"</button> }",
            "component Bad() { view: scroll_region(max_h=\"200px\") { text() { \"hi\" } } }",
            "component Bad() { view: list_view() { text() { \"hi\" } } }",
            "component Bad() { view: tree_view() { text() { \"hi\" } } }",
        ];
        for sample in leaks {
            let hits = check_vox_react_jsx_contamination(sample);
            assert!(
                !hits.is_empty(),
                "expected contamination rejection for sample: {sample}"
            );
        }

        let clean = "component TelemetryLog(rows: list[str]) {\n    view: app_shell(surface=\"slate\") {\n        scroll_area(max_h=\"280px\") {\n            list() {\n                for item in rows key=item { list_item() { text() { item } } }\n            }\n        }\n    }\n}";
        let clean_hits = check_vox_react_jsx_contamination(clean);
        assert!(
            clean_hits.is_empty(),
            "clean VUV v2 scroll_area snippet must pass: {clean_hits:?}"
        );

        for boundary_leak in [
            "component Bad() { view: <div>\"hi\"</div> }",
            "component Bad() { view: <span>\"hi\"</span> }",
            "component Bad() { view: <button>\"hi\"</button> }",
            "component Bad() { view: panel(className = \"p-4\") { text() { \"x\" } } }",
            "let [x, setX] = useState (0)",
            "component Bad() { view: scroll_region { text() { \"hi\" } } }",
            "component Bad() { view: scroll_region (max_h=\"100px\") { text() { \"hi\" } } }",
        ] {
            let hits = check_vox_react_jsx_contamination(boundary_leak);
            assert!(
                !hits.is_empty(),
                "expected whitespace/boundary contamination hit for: {boundary_leak}"
            );
        }
    }

    #[test]
    fn canonical_isnt_urls_and_scoped_pure_workflow_do_not_false_positive() {
        let valid_with_isnt_and_url = r#"
fn check_endpoint(url: str) to bool {
    let base: str = "https://example.com/api" // trailing ret comment should be stripped
    return url isnt ""
}
@pure fn pure_add(a: int, b: int) to int {
    return a + b
}
fn impure_helper() to str {
    return db.query("select 1")
}
"#;
        let hits = check_vox_retired_and_enforcement_rules(valid_with_isnt_and_url);
        assert!(
            hits.is_empty(),
            "canonical isnt, URL literal, and separate impure fn must not false-positive: {hits:?}"
        );

        let pure_violation = "@pure fn bad_pure() to str { return db.query(\"x\") }";
        assert!(
            !check_vox_retired_and_enforcement_rules(pure_violation).is_empty(),
            "actual @pure effect violation must still be flagged"
        );
    }

    #[test]
    fn permissive_origin_license_filters_proprietary_teachers() {
        for (origin, source) in [
            ("gpt-4", "distill.jsonl"),
            ("gpt4_turbo", "synth.jsonl"),
            ("gpt-3.5-turbo", "chat.jsonl"),
            ("claude-3-5-sonnet", "distill.jsonl"),
            ("anthropic_teacher", "data.jsonl"),
            ("openai", "responses.jsonl"),
            ("gemini-1.5-pro", "traces.jsonl"),
            ("gemini-2.0-flash", "traces.jsonl"),
            ("gemini-pro", "traces.jsonl"),
            ("proprietary_vendor", "dump.jsonl"),
            ("distilled", "mens/data/openai_teacher.jsonl"),
        ] {
            assert!(
                check_permissive_origin_license(origin, source).is_err(),
                "expected rejection for origin={origin} source={source}"
            );
        }

        for (origin, source) in [
            (
                "mit_teacher_rft_v94",
                "mens/data/mix_sources/mit_teacher_rft_v94.jsonl",
            ),
            ("apache2_teacher", "mens/data/qwen_traces.jsonl"),
            ("qwen", "qwen3_distill.jsonl"),
            ("deepseek", "deepseek_v3.jsonl"),
            (
                "human",
                "docs/src/contributors/claude-code-sonnet-handoff-limitations.md",
            ),
            (
                "repo_source_pool",
                "crates/vox-openai/src/chat_completion.rs",
            ),
            (
                "vox.repair_trace",
                "mens/data/mix_sources/v7_teacher_repairs.jsonl",
            ),
            (
                "v11_verified_synth",
                "crates/vox-corpus/v11_sft/v11_sft_01.vox",
            ),
            ("synthetic", "target/dogfood/synthetic.jsonl"),
        ] {
            assert!(
                check_permissive_origin_license(origin, source).is_ok(),
                "expected acceptance for origin={origin} source={source}"
            );
        }
    }
}
