//! `@ai` dispatch at the parser/HIR level: retired `@llm` spelling, call-site awaiting,
//! and dispatch validation with correction hints.

use vox_compiler::hir::{HirExpr, HirStmt, lower_module, validate_module};
use vox_compiler::lexer::cursor::lex;
use vox_compiler::parser::parse;

#[test]
fn retired_llm_decorator_points_at_ai() {
    let errs = parse(lex(
        "@llm(model = \"openrouter/auto\")\nfn f(x: str) to str\n",
    ))
    .expect_err("@llm must not compile");
    let r = errs
        .iter()
        .find_map(|e| e.replacement.as_ref())
        .expect("machine-applicable replacement");
    assert_eq!((r.from.as_str(), r.to.as_str()), ("@llm", "@ai"));
    assert_eq!(r.code, "vox/decorator/llm-retired");
    // Recovery parses it as `@ai`: no cascade of unrelated errors.
    assert_eq!(errs.len(), 1, "{errs:?}");
}

fn first_call_awaited(stmts: &[HirStmt]) -> Option<bool> {
    stmts.iter().find_map(|s| match s {
        HirStmt::Let { value, .. }
        | HirStmt::Return {
            value: Some(value), ..
        } => match value {
            HirExpr::Call(_, _, is_await, _) => Some(*is_await),
            _ => None,
        },
        _ => None,
    })
}

#[test]
fn ai_calls_are_awaited_transitively() {
    let src = r#"
@ai(model = "openrouter/auto")
@uses(net)
fn summarize(text: str) to str

fn tidy(text: str) to str {
    return summarize(text)
}

fn plain(x: int) to int {
    return x
}

server ask(q: str) to str {
    let s = tidy(q)
    return s
}
"#;
    let hir = lower_module(&parse(lex(src)).expect("parse"));
    let tidy = hir
        .functions
        .iter()
        .find(|f| f.name == "tidy")
        .expect("tidy");
    assert!(tidy.is_async);
    assert_eq!(first_call_awaited(&tidy.body), Some(true));
    let plain = hir
        .functions
        .iter()
        .find(|f| f.name == "plain")
        .expect("plain");
    assert!(!plain.is_async);
    let ask = hir
        .endpoint_fns
        .iter()
        .find(|f| f.name == "ask")
        .expect("ask");
    assert_eq!(first_call_awaited(&ask.body), Some(true));
    assert!(validate_module(&hir).is_empty());
}

#[test]
fn ai_dispatch_validation_has_correction_hints() {
    let src = r#"
@ai(model = "")
@uses(net)
fn blank(text: str) to str

@ai(model = "openrouter/auto")
@uses(net)
fn summarize(text: str) to str

fn many(xs: list[str]) to list[str] {
    return xs.map(fn(x) summarize(x))
}
"#;
    let hir = lower_module(&parse(lex(src)).expect("parse"));
    let errs = validate_module(&hir);
    let empty = errs
        .iter()
        .find(|e| e.message.contains("'blank' has an empty model"))
        .expect("empty model reported");
    assert!(
        empty
            .correction_hint
            .as_deref()
            .is_some_and(|h| h.contains("openrouter/auto"))
    );
    let lambda = errs
        .iter()
        .find(|e| e.message.contains("inside a lambda"))
        .expect("lambda call reported");
    assert!(
        lambda
            .correction_hint
            .as_deref()
            .is_some_and(|h| h.contains("outside the lambda"))
    );
}
