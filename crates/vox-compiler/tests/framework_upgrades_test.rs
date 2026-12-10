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
fn fmwk_01_02_route_search_schema_and_loader_prop_flow() {
    let valid_src = r#"
query list_items(q: str, page: int) to list[str] {
    return []
}

component Spinner() {
    view: text() { "Loading..." }
}

component ErrView() {
    view: text() { "Error" }
}

component Items(data: list[str]) {
    view: column() {
        for item in data {
            text() { item }
        }
        link(to="/items", search={ q: "vox", page: 2 }) { "Refresh" }
        button(on_click={fn() { navigate("/items", { q: "next", page: 3 }) }}) { "Next" }
    }
}

routes {
    "/items" to Items with (loader: list_items, search: { q: str = "", page: int = 1 }, pending: Spinner, error: ErrView)
}
"#;
    let errs = check_errors(valid_src);
    assert!(
        errs.is_empty(),
        "valid FMWK-01/02 route search + loader prop flow must typecheck cleanly; got:\n{errs:#?}"
    );

    // Negative FMWK-01: wrong search param type
    let bad_search_ty = valid_src.replace("page: 2", "page: \"two\"");
    let errs_ty = check_errors(&bad_search_ty);
    assert!(
        !errs_ty.is_empty(),
        "wrong search param type `page: \"two\"` must fail typecheck"
    );

    // Negative FMWK-01: unknown route path
    let bad_route = valid_src.replace("to=\"/items\"", "to=\"/nonexistent\"");
    let errs_route = check_errors(&bad_route);
    assert!(
        errs_route.iter().any(|(_, m)| m.contains("/nonexistent")),
        "unknown route path in link(to=...) must fail typecheck; got:\n{errs_route:#?}"
    );

    // Negative FMWK-02: loader return type mismatch with component `data` prop
    let bad_loader_ty = valid_src.replace(
        "query list_items(q: str, page: int) to list[str] {\n    return []\n}",
        "query list_items(q: str, page: int) to int {\n    return 0\n}",
    );
    let errs_loader = check_errors(&bad_loader_ty);
    assert!(
        errs_loader
            .iter()
            .any(|(c, m)| c == "vox/types/type-mismatch" && m.contains("loader")),
        "loader -> component `data` prop type mismatch must fail typecheck; got:\n{errs_loader:#?}"
    );
}

#[test]
fn fmwk_03_04_05_mutation_invalidates_live_queries_and_cache_purity() {
    let valid_src = r#"
query list_posts() to list[str] {
    return []
}

@live
query watch_posts() to Stream[str] {
    return []
}

@cache(ttl: "30s", tags: ["posts"])
query public_posts() to list[str] {
    return []
}

@cache(ttl: "30s", tags: ["posts"], vary: ["user"])
@auth("jwt")
query user_posts() to list[str] {
    return []
}

mutation(invalidates: [list_posts]) add_post(title: str) to Result[str] {
    invalidate_tag("posts")
    return Ok(title)
}
"#;
    let ast = parse(lex(valid_src)).expect("parse fmwk-03..05");
    let hir = lower_module(&ast);
    assert!(
        hir.endpoint_fns
            .iter()
            .any(|e| e.name == "watch_posts" && e.is_live)
    );
    assert!(
        hir.endpoint_fns
            .iter()
            .any(|e| e.name == "public_posts" && e.cache_policy.is_some())
    );
    assert!(
        hir.endpoint_fns
            .iter()
            .any(|e| e.name == "add_post" && e.invalidates == vec!["list_posts".to_string()])
    );

    let errs = check_errors(valid_src);
    assert!(
        errs.is_empty(),
        "valid FMWK-03/04/05 endpoints must typecheck cleanly; got:\n{errs:#?}"
    );

    // Negative FMWK-03: unknown invalidated query
    let bad_inv = valid_src.replace("invalidates: [list_posts]", "invalidates: [does_not_exist]");
    let errs_inv = check_errors(&bad_inv);
    assert!(
        errs_inv.iter().any(|(_, m)| m.contains("does_not_exist")),
        "invalidates naming nonexistent query must fail; got:\n{errs_inv:#?}"
    );

    // Negative FMWK-05: @cache + @auth without `vary: ["user"]` / `"auth"`
    let bad_cache = valid_src.replace(", vary: [\"user\"]", "");
    let errs_cache = check_errors(&bad_cache);
    assert!(
        errs_cache
            .iter()
            .any(|(c, _)| c == "vox/cache/impure-unvaried-context"),
        "@cache with @auth but without `vary:` must fail with vox/cache/impure-unvaried-context; got:\n{errs_cache:#?}"
    );
}
