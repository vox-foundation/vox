use vox_codegen::codegen_ts;
use vox_codegen::projection_bundle::project_bundle_from_hir;
use vox_compiler::app_contract::project_app_contract;
use vox_compiler::hir::lower_module;
use vox_compiler::lexer::cursor::lex;
use vox_compiler::parser::parse;

fn emit_ts(src: &str) -> codegen_ts::CodegenOutput {
    let ast = parse(lex(src)).expect("parse");
    let hir = lower_module(&ast);
    codegen_ts::generate(&hir).expect("codegen_ts::generate")
}

fn find_file<'a>(out: &'a codegen_ts::CodegenOutput, name: &str) -> &'a str {
    out.files
        .iter()
        .find(|(k, _)| k == name)
        .map(|(_, v)| v.as_str())
        .unwrap_or_else(|| panic!("expected emitted file {name}"))
}

#[test]
fn fmwk_01_02_route_manifest_emits_validate_search_loader_deps_and_error_component() {
    let src = r#"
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
        for item in data key=item {
            text() { item }
        }
    }
}

routes {
    "/items" to Items with (loader: list_items, search: { q: str = "", page: int = 1 }, pending: Spinner, error: ErrView)
}
"#;
    let out = emit_ts(src);
    let manifest = find_file(&out, "routes.manifest.ts");
    assert!(
        manifest.contains("validateSearch:"),
        "expected typed validateSearch in routes.manifest.ts; got:\n{manifest}"
    );
    assert!(
        manifest.contains("loaderDeps:"),
        "expected loaderDeps in routes.manifest.ts; got:\n{manifest}"
    );
    assert!(
        manifest.contains("errorComponent: ErrView,"),
        "expected errorComponent: ErrView in routes.manifest.ts; got:\n{manifest}"
    );
    assert!(
        manifest.contains("pendingComponent: Spinner,"),
        "expected pendingComponent: Spinner in routes.manifest.ts; got:\n{manifest}"
    );
    assert!(
        manifest.contains("loader: async ({ params, search }) => list_items({"),
        "expected typed search+params loader forwarding; got:\n{manifest}"
    );
}

#[test]
fn fmwk_03_04_05_vox_client_and_app_contract_emit_invalidates_and_sse_live_without_polling() {
    let src = r#"
@cache(ttl: "30s", tags: ["posts"])
query list_posts() to list[str] {
    return []
}

@live
query watch_posts(room: str) to Stream[str] {
    return []
}

mutation(invalidates: [list_posts]) add_post(title: str) to Result[str] {
    invalidate_tag("posts")
    return Ok(title)
}

component Feed() {
    view: text() { "Feed" }
}
"#;
    let ast = parse(lex(src)).expect("parse");
    let hir = lower_module(&ast);
    let _bundle = project_bundle_from_hir(&hir);
    let out = codegen_ts::generate(&hir).expect("codegen_ts::generate");
    let client_ts = find_file(&out, "vox-client.ts");

    assert!(
        client_ts.contains("invalidateQueries([\"list_posts\"])"),
        "expected invalidates post-mutation hook in vox-client.ts; got:\n{client_ts}"
    );
    assert!(
        client_ts.contains("export function invalidateTag("),
        "expected invalidateTag export in vox-client.ts; got:\n{client_ts}"
    );
    assert!(
        client_ts.contains("export function subscribe_watch_posts("),
        "expected subscribe_watch_posts for @live query; got:\n{client_ts}"
    );
    assert!(
        client_ts.contains("const base = voxApiBase();")
            && client_ts.contains("/api/query/watch_posts/stream")
            && client_ts.contains("voxQueryString({ room: args.room })")
            && client_ts.contains("new EventSource(`${url}${qs}`)"),
        "expected proper SSE URL interpolation; got:\n{client_ts}"
    );
    assert!(
        !client_ts.contains("setInterval"),
        "@live must use EventSource/SSE and never emit setInterval polling"
    );
    assert!(
        !client_ts.contains("StreamSchema"),
        "Stream[str] must project as wire array, never nonexistent StreamSchema; got:\n{client_ts}"
    );

    let contract = project_app_contract(&hir);
    let watch = contract
        .query_fns
        .iter()
        .find(|q| q.name == "watch_posts")
        .expect("watch_posts query in AppContractModule");
    assert!(watch.is_live, "watch_posts must carry is_live = true");
    let list = contract
        .query_fns
        .iter()
        .find(|q| q.name == "list_posts")
        .expect("list_posts query in AppContractModule");
    let cp = list.cache_policy.as_ref().expect("list_posts cache_policy");
    assert_eq!(cp.ttl.as_deref(), Some("30s"));
    assert_eq!(cp.tags, vec!["posts".to_string()]);
    let add = contract
        .mutation_fns
        .iter()
        .find(|m| m.name == "add_post")
        .expect("add_post mutation in AppContractModule");
    assert_eq!(add.invalidates, vec!["list_posts".to_string()]);
}
