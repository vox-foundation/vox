use vox_compiler::hir::lower_module;
use vox_compiler::lexer::cursor::lex;
use vox_compiler::parser::parse;
use vox_compiler::typeck::diagnostics::TypeckSeverity;
use vox_compiler::typeck::typecheck_ast_module;

fn check_errors(src: &str) -> Vec<(String, String)> {
    let m = parse(lex(src)).expect("parse");
    typecheck_ast_module(src, &m)
        .into_iter()
        .filter(|d| d.severity == TypeckSeverity::Error)
        .map(|d| (d.code.unwrap_or_default(), d.message))
        .collect()
}

#[test]
fn valid_extern_component_parses_lowers_and_typechecks() {
    let src = r#"
extern component ChartCard(title: str, series: list[float], subtitle: Option[str], on_select: fn(int) to Unit) = "./ChartCard.svelte"

component Dashboard() {
    state selected: int = 0
    view: column() {
        ChartCard(title="Revenue", series=[1.0, 2.5], on_select={fn(i: int) { selected = i }})
    }
}
"#;
    let m = parse(lex(src)).expect("parse extern component");
    let hir = lower_module(&m);
    assert_eq!(hir.components.len(), 2);
    assert_eq!(
        hir.components[0].extern_module.as_deref(),
        Some("./ChartCard.svelte")
    );
    let errs = check_errors(src);
    assert!(
        errs.is_empty(),
        "valid extern component call must typecheck cleanly; got:\n{errs:#?}"
    );
}

#[test]
fn extern_component_rejects_unknown_prop() {
    let src = r#"
extern component ChartCard(title: str, series: list[float]) = "./ChartCard.tsx"

component Dashboard() {
    view: column() {
        ChartCard(title="Revenue", series=[1.0], bogus=true)
    }
}
"#;
    let errs = check_errors(src);
    assert!(
        errs.iter()
            .any(|(c, m)| c == "vox/types/field-not-found" && m.contains("bogus")),
        "unknown prop must error cleanly; got:\n{errs:#?}"
    );
}

#[test]
fn extern_component_rejects_missing_required_prop() {
    let src = r#"
extern component ChartCard(title: str, series: list[float], subtitle: Option[str]) = "./ChartCard.svelte"

component Dashboard() {
    view: column() {
        ChartCard(title="Revenue")
    }
}
"#;
    let errs = check_errors(src);
    assert!(
        errs.iter()
            .any(|(c, m)| c == "vox/types/arg-count-mismatch" && m.contains("series")),
        "missing required prop `series` must error cleanly; got:\n{errs:#?}"
    );
}

#[test]
fn extern_component_rejects_prop_type_mismatch() {
    let src = r#"
extern component ChartCard(title: str, series: list[float]) = "./ChartCard.tsx"

component Dashboard() {
    view: column() {
        ChartCard(title=123, series=[1.0])
    }
}
"#;
    let errs = check_errors(src);
    assert!(
        errs.iter()
            .any(|(c, m)| c == "vox/types/arg-type-mismatch" && m.contains("title")),
        "prop type mismatch on `title` must error cleanly; got:\n{errs:#?}"
    );
}

#[test]
fn extern_component_rejects_any_prop_fallback() {
    let src = r#"
extern component UnsafeCard(payload: any) = "./UnsafeCard.tsx"
"#;
    let errs = check_errors(src);
    assert!(
        errs.iter()
            .any(|(c, m)| c == "vox/types/unresolved-type" && m.contains("payload")),
        "extern component with `any` prop must be rejected; got:\n{errs:#?}"
    );
}
