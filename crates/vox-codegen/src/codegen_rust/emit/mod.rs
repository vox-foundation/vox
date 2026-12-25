//! Rust codegen emission (Axum server, lib, tables, TS client).
//!
//! Split from the historical single `emit.rs` (OP-0204).

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use crate::projection_bundle::project_bundle_from_hir;
use vox_compiler::hir::HirModule;
use vox_compiler::rust_interop_support::{classify_rust_crate, is_template_managed_app_dependency};

use super::RustAppShell;

mod ai_fixture;
mod ai_schema_ctx;
mod client;
mod durability_lower;
mod http;
mod json_as_ctx;
mod main_boot;
mod method_emit;
pub(super) mod ownership;
mod param_borrow;
pub(super) mod script_db;
mod state_machine;
mod stmt_expr;
mod stmt_expr_tail;
pub mod tables;
mod types;
mod usage;
mod with_emit;
mod workflow;

pub use client::{PolyglotToolBundle, emit_tool_polyglot_artifacts};
pub use http::emit_realtime_stream_and_channel_routes;

/// Generated bundles that call `execute_search_plan` need local path resolution.
fn module_has_distributed_subagent(module: &HirModule) -> bool {
    use vox_compiler::hir::nodes::boilerplate_grafts::HirAiFixture;
    let scan = |f: &vox_compiler::hir::HirFn| {
        matches!(
            &f.ai_fixture,
            Some(HirAiFixture::Subagent(s)) if s.policy.eq_ignore_ascii_case("distributed")
        )
    };
    module.functions.iter().any(scan)
        || module.tests.iter().any(scan)
        || module.mcp_tools.iter().any(|t| scan(&t.func))
        || module.mcp_resources.iter().any(|r| scan(&r.func))
        || module.foralls.iter().any(|forall| scan(&forall.func))
}

fn module_needs_vox_search_docs(module: &HirModule) -> bool {
    use vox_compiler::hir::nodes::boilerplate_grafts::HirAiFixture;
    let scan = |f: &vox_compiler::hir::HirFn| {
        matches!(
            &f.ai_fixture,
            Some(HirAiFixture::Search(s)) if s.corpus.eq_ignore_ascii_case("docs")
        )
    };
    module.functions.iter().any(scan)
        || module.tests.iter().any(scan)
        || module.mcp_tools.iter().any(|t| scan(&t.func))
        || module.mcp_resources.iter().any(|r| scan(&r.func))
        || module.foralls.iter().any(|forall| scan(&forall.func))
}

/// True iff `module` needs `vox-orchestrator`: an `@ai(subagent(...))`
/// fixture (local or distributed dispatch both call
/// `vox_orchestrator::subagent_dispatch` / `a2a::bus` — see
/// `ai_fixture/llm.rs::emit_subagent_body`) or an
/// `@ai(search(corpus: "memory"))` fixture
/// (`vox_orchestrator::memory::manager::MemoryManager` — see
/// `emit_search_memory_body`). Other search corpora (`web`, `docs`) and
/// prompt/model-pin fixtures don't touch `vox-orchestrator`.
fn module_needs_vox_orchestrator(module: &HirModule) -> bool {
    use vox_compiler::hir::nodes::boilerplate_grafts::HirAiFixture;
    let scan = |f: &vox_compiler::hir::HirFn| {
        matches!(&f.ai_fixture, Some(HirAiFixture::Subagent(_)))
            || matches!(
                &f.ai_fixture,
                Some(HirAiFixture::Search(s)) if s.corpus.eq_ignore_ascii_case("memory")
            )
    };
    module.functions.iter().any(scan)
        || module.tests.iter().any(scan)
        || module.mcp_tools.iter().any(|t| scan(&t.func))
        || module.mcp_resources.iter().any(|r| scan(&r.func))
        || module.foralls.iter().any(|forall| scan(&forall.func))
}

/// True iff `module` calls the `Speech.transcribe(...)` builtin anywhere —
/// the only thing `vox-speech` is for (see
/// `method_emit.rs::emit_method_call`).
///
/// Detected as a substring search over the JSON-serialized HIR rather than
/// a bespoke recursive `HirExpr`/`HirStmt` walker: the walker would have to
/// track every enum variant (including ones nested inside `if`/`match`
/// arms), and a variant it forgets silently under-detects, which breaks the
/// generated build by dropping a dependency real code still references. A
/// stray substring false positive here just keeps the dep — always safe.
/// Reuses the same `serde_json::to_string(module)` call already made by
/// `emit_hir_embed_helper` for the embedded-HIR const, so this costs
/// nothing extra at runtime that the durable boot prelude doesn't already
/// pay.
fn module_needs_vox_speech(module: &HirModule) -> bool {
    let json = serde_json::to_string(module).unwrap_or_default();
    json.contains("\"Speech\"") && json.contains("\"transcribe\"")
}

/// Absolute path to the vox workspace root this `vox` binary was compiled
/// from, embedded at `vox-codegen`'s own build time (see `build.rs`).
/// Reliable only when `vox` was built
/// locally from a checkout; see `resolve_vox_repo_root`.
const COMPILED_REPO_ROOT: &str = env!("VOX_COMPILER_REPO_ROOT");

/// A path "looks like" a vox checkout iff it has a `crates/vox-db/Cargo.toml`
/// — cheap, and every candidate root below is validated against it before
/// use so a wrong guess falls through to the next tier instead of emitting
/// an absolute path to nowhere.
fn looks_like_vox_checkout(root: &Path) -> bool {
    root.join("crates")
        .join("vox-db")
        .join("Cargo.toml")
        .is_file()
}

/// Resolve where the vox runtime crates (`vox-db`, `vox-actor-runtime`, …)
/// live on disk, so a generated `Cargo.toml`'s path dependencies work when
/// the generated project is built outside a vox checkout. See
/// `docs/src/architecture/generated-project-runtime-deps.md` for the full
/// design (including why a git dependency isn't tier 3 yet).
///
/// 1. `VOX_REPO_ROOT` env var — explicit override.
/// 2. The path this `vox` binary was itself compiled from.
/// 3. `None` — caller falls back to the historical repo-relative path,
///    which still works when generating inside a vox checkout.
fn resolve_vox_repo_root() -> Option<PathBuf> {
    if let Some(root) =
        vox_secrets::resolve_secret(vox_secrets::SecretId::VoxRepositoryRoot).expose()
    {
        let p = PathBuf::from(root);
        if looks_like_vox_checkout(&p) {
            return Some(p);
        }
    }
    let embedded = PathBuf::from(COMPILED_REPO_ROOT);
    if looks_like_vox_checkout(&embedded) {
        return Some(embedded);
    }
    None
}

/// Canonical repository URL used when a standalone `vox` binary (without a
/// local Vox source checkout on disk) emits `git` dependencies for generated
/// Rust projects.
const VOX_RUNTIME_GIT_REPO: &str = "https://github.com/vox-foundation/vox.git";

/// Format a `<crate_name> = { ... }` dependency line across the four resolution tiers:
/// 1–2. `resolved_root` (`Some(root)`) -> `{ path = "<root>/crates/<crate_name>"<extra> }`
/// 2.5. `git_rev` (`Some(rev)` non-empty and not `"unknown"`) -> `{ git = "https://github.com/vox-foundation/vox.git", rev = "<rev>"<extra> }`
/// 3. Fallback -> `{ path = "<relative_prefix>/crates/<crate_name>"<extra> }`
pub(crate) fn format_vox_crate_dep_line(
    crate_name: &str,
    resolved_root: Option<&Path>,
    git_rev: Option<&str>,
    relative_prefix: &str,
    extra: &str,
) -> String {
    if let Some(root) = resolved_root {
        let path = root.join("crates").join(crate_name).display().to_string();
        return format!("{crate_name} = {{ path = \"{path}\"{extra} }}\n");
    }
    if let Some(rev) = git_rev
        .map(str::trim)
        .filter(|r| !r.is_empty() && *r != "unknown")
    {
        return format!(
            "{crate_name} = {{ git = \"{VOX_RUNTIME_GIT_REPO}\", rev = \"{rev}\"{extra} }}\n"
        );
    }
    let path = format!("{relative_prefix}/crates/{crate_name}");
    format!("{crate_name} = {{ path = \"{path}\"{extra} }}\n")
}

/// Render a `<crate_name> = { path = "...", ... }` (or `git = ...` fallback)
/// dependency line for a vox-owned runtime crate. Uses an absolute path via
/// `resolve_vox_repo_root` when possible; otherwise falls back to a pinned
/// `git` dependency when `VOX_GIT_HASH` is embedded, or
/// `<relative_prefix>/crates/<crate_name>` as a last resort.
fn vox_crate_dep_line(crate_name: &str, relative_prefix: &str, extra: &str) -> String {
    let root = resolve_vox_repo_root();
    let git_rev = option_env!("VOX_GIT_HASH");
    format_vox_crate_dep_line(crate_name, root.as_deref(), git_rev, relative_prefix, extra)
}

/// vox-workflow-runtime plus `anyhow`, which activity lowering names in its return
/// type (`durability_lower::activity_inner_return_type`) — same pairing as the script lane.
fn workflow_runtime_deps(relative_prefix: &str) -> String {
    format!(
        "{}anyhow = \"1\"\n",
        vox_crate_dep_line(
            "vox-workflow-runtime",
            relative_prefix,
            ", default-features = false, features = [\"sql\"]"
        )
    )
}

fn emit_generated_extra_deps(module: &HirModule) -> String {
    let mut out = String::new();
    out.push_str(&vox_crate_dep_line("vox-telemetry", "../..", ""));
    if module_needs_vox_search_docs(module) {
        out.push_str(&vox_crate_dep_line(
            "vox-search",
            "../..",
            ", default-features = false",
        ));
        out.push_str(&vox_crate_dep_line("vox-repository", "../..", ""));
    }
    out
}

pub use client::{emit_api_client, emit_mcp_server};
pub use http::emit_main;
pub use main_boot::{
    BootPropagation, emit_durable_boot_helpers, emit_durable_boot_prelude, emit_main_boot,
};
pub use stmt_expr::{emit_expr, emit_main_stmt};
pub use tables::{
    emit_index_ddl, emit_schema_drift_verify, emit_table_ddl, emit_table_struct,
    validate_db_projection_suffixes_unique,
};
pub(crate) use types::emit_type;
pub use workflow::{emit_fn, emit_lib, emit_script_lib};

pub struct CodegenOutput {
    /// Relative path → file contents (e.g. `Cargo.toml`, `src/main.rs`).
    pub files: HashMap<String, String>,
    /// TypeScript API client for server functions (empty if no server fns)
    pub api_client_ts: String,
}

/// Emit a minimal Axum + Turso backend crate from `module` (paths relative to generated root).
fn format_generated_lib_rs(src: &str) -> String {
    match syn::parse_file(src) {
        Ok(ast) => prettyplease::unparse(&ast),
        Err(_) => src.to_string(),
    }
}

fn rust_app_shell_marker(shell: RustAppShell) -> &'static str {
    match shell {
        RustAppShell::AxumLocalServer => "// vox-generated rust_app_shell=AxumLocalServer\n",
        RustAppShell::TauriApp => "// vox-generated rust_app_shell=TauriApp\n",
    }
}

pub fn generate(
    module: &HirModule,
    package_name: &str,
    shell: RustAppShell,
) -> Result<CodegenOutput, miette::Error> {
    match shell {
        RustAppShell::TauriApp => generate_tauri_workspace(module, package_name),
        RustAppShell::AxumLocalServer => generate_axum_local_server(module, package_name, shell),
    }
}

/// Axum + embedded static assets (`native-binary` / default `vox build`).
fn generate_axum_local_server(
    module: &HirModule,
    package_name: &str,
    shell: RustAppShell,
) -> Result<CodegenOutput, miette::Error> {
    let mut files = HashMap::new();

    let table_projections = tables::collect_table_select_projections(module);
    for table in &module.tables {
        if let Some(projs) = table_projections.get(&table.name) {
            tables::validate_db_projection_suffixes_unique(&table.name, projs)?;
        }
    }

    // Cargo.toml
    files.insert(
        "Cargo.toml".to_string(),
        emit_cargo_toml(package_name, module),
    );

    let bundle = project_bundle_from_hir(module);

    // src/main.rs (Entry point + Routes)
    let main_rs = emit_main(module, package_name, &bundle.app);
    files.insert(
        "src/main.rs".to_string(),
        format!("{}{}", rust_app_shell_marker(shell), main_rs),
    );

    // src/lib.rs (Types, Actors, Workflows, Functions)
    let lib_rs = emit_lib(module);
    files.insert("src/lib.rs".to_string(), format_generated_lib_rs(&lib_rs));
    if let Ok(contract_json) = serde_json::to_string_pretty(&bundle.app) {
        files.insert("app_contract.json".to_string(), contract_json);
    }

    // Legacy `api.ts` emission removed — use Contract-IR-driven `vox-client.ts` from TS codegen.
    let api_client_ts = String::new();

    // MCP stdio server when `@mcp.tool` and/or `@mcp.resource` declarations are present.
    if !module.mcp_tools.is_empty() || !module.mcp_resources.is_empty() {
        files.insert(
            "src/mcp_server.rs".to_string(),
            emit_mcp_server(module, package_name),
        );
    }

    // Minimal static tree so `rust_embed::Embed` on `public/` always has compile-time inputs
    // (empty/missing folders break `#[derive(Embed)]` in generated `main.rs`).
    files.insert(
        "public/index.html".to_string(),
        concat!(
            "<!doctype html><html lang=\"en\"><head>",
            "<meta charset=\"utf-8\"/><title>Vox</title>",
            "</head><body></body></html>\n",
        )
        .to_string(),
    );

    Ok(CodegenOutput {
        files,
        api_client_ts,
    })
}

#[derive(Debug, Default, Clone, Copy)]
struct TauriPluginCaps {
    stt: bool,
    fs: bool,
    dialog: bool,
    notification: bool,
    http: bool,
    shell: bool,
}

impl TauriPluginCaps {
    fn from_capability_ids(ids: &[String]) -> Self {
        let mut caps = Self::default();
        for id in ids {
            match id.as_str() {
                "speech" | "microphone" => caps.stt = true,
                "fs" | "fs.read" | "fs.write" => caps.fs = true,
                "dialog" => caps.dialog = true,
                "notifications" | "notify" => caps.notification = true,
                "net.http" => caps.http = true,
                "shell" => caps.shell = true,
                _ => {}
            }
        }
        caps
    }
}

/// Tauri 2 desktop/mobile shell: workspace root + `src-tauri/` binary crate (no Axum in `main`).
///
/// `@endpoint` functions are lowered to strongly-typed `#[tauri::command]` handlers in
/// `src-tauri/src/main.rs` (`<Name>Request` + `VoxCommandError` + `Channel<T>` for `@live`).
fn generate_tauri_workspace(
    module: &HirModule,
    package_name: &str,
) -> Result<CodegenOutput, miette::Error> {
    let mut files = HashMap::new();

    let table_projections = tables::collect_table_select_projections(module);
    for table in &module.tables {
        if let Some(projs) = table_projections.get(&table.name) {
            tables::validate_db_projection_suffixes_unique(&table.name, projs)?;
        }
    }

    let bundle = project_bundle_from_hir(module);
    let cap_ids = &bundle.capabilities.capability_ids;
    let plugins = TauriPluginCaps::from_capability_ids(cap_ids);
    let needs_stt = plugins.stt;

    files.insert("Cargo.toml".to_string(), emit_workspace_root_toml());

    files.insert(
        "src-tauri/Cargo.toml".to_string(),
        emit_cargo_toml_tauri_app(package_name, module, plugins),
    );

    files.insert(
        "src-tauri/build.rs".to_string(),
        emit_tauri_build_rs(needs_stt),
    );

    let app = script_db::prepare_app_module(module);
    let marker = rust_app_shell_marker(RustAppShell::TauriApp);
    files.insert(
        "src-tauri/src/main.rs".to_string(),
        emit_tauri_main_rs(marker, &app, package_name, plugins),
    );

    let lib_rs = script_db::with_app_lane(&app, || emit_lib(&app));
    files.insert(
        "src-tauri/src/lib.rs".to_string(),
        format_generated_lib_rs(&lib_rs),
    );

    if let Ok(contract_json) = serde_json::to_string_pretty(&bundle.app) {
        files.insert("app_contract.json".to_string(), contract_json);
    }

    let display = package_name.replace('_', " ");
    let tauri_params = crate::tauri_codegen::TauriEmitParams {
        identifier: "com.vox.generated",
        display_name: &display,
        frontend_dist_relative: "../public",
    };
    let tauri_conf = crate::tauri_codegen::serialize_tauri_desktop_config(&tauri_params)
        .map_err(|e| miette::miette!("{:#}", e))?;
    files.insert("src-tauri/tauri.conf.json".to_string(), tauri_conf);

    files.insert(
        "src-tauri/capabilities/default.json".to_string(),
        crate::tauri_codegen::serialize_tauri_default_capability_json(cap_ids),
    );

    if !module.mcp_tools.is_empty() || !module.mcp_resources.is_empty() {
        files.insert(
            "src-tauri/src/mcp_server.rs".to_string(),
            emit_mcp_server(module, package_name),
        );
    }

    files.insert(
        "public/index.html".to_string(),
        concat!(
            "<!doctype html><html lang=\"en\"><head>",
            "<meta charset=\"utf-8\"/><title>Vox</title>",
            "</head><body></body></html>\n",
        )
        .to_string(),
    );

    Ok(CodegenOutput {
        files,
        // Intentionally empty — see module comment on [`generate_tauri_workspace`].
        api_client_ts: String::new(),
    })
}

fn emit_workspace_root_toml() -> String {
    r#"[workspace]
resolver = "2"
members = ["src-tauri"]
"#
    .to_string()
}

fn emit_tauri_build_rs(needs_stt: bool) -> String {
    if !needs_stt {
        return "fn main() {\n    tauri_build::build();\n}\n".to_string();
    }
    r#"fn main() {
    tauri_build::try_build(
        tauri_build::Attributes::new().plugin(
            "vox-stt",
            tauri_build::InlinedPlugin::new()
                .commands(&["transcribe"])
                .default_permission(tauri_build::DefaultPermissionRule::AllowAllCommands),
        ),
    )
    .expect("failed to run tauri-build (ACL / codegen)");
}
"#
    .to_string()
}

fn pascal_case_ident(raw: &str) -> String {
    raw.split('_')
        .filter(|s| !s.is_empty())
        .map(|part| {
            let mut chs = part.chars();
            match chs.next() {
                Some(first) => first.to_uppercase().to_string() + chs.as_str(),
                None => String::new(),
            }
        })
        .collect()
}

fn live_channel_item_rust_type(ret: Option<&vox_compiler::hir::HirType>) -> String {
    match ret {
        Some(vox_compiler::hir::HirType::Generic(name, args))
            if matches!(name.as_str(), "Stream" | "List" | "list") =>
        {
            args.first()
                .map(types::emit_type)
                .unwrap_or_else(|| "serde_json::Value".to_string())
        }
        other => other
            .map(types::emit_type)
            .unwrap_or_else(|| "serde_json::Value".to_string()),
    }
}

/// A strongly-typed `#[tauri::command]` wrapper (`TAURI2-01` / `TAURI2-02`) over the
/// endpoint's lib fn: uses typed `<Name>Request` structs, structured `VoxCommandError`,
/// and `tauri::ipc::Channel<T>` for `@live` streaming queries.
fn emit_tauri_command(
    sf: &vox_compiler::hir::HirEndpointFn,
    module: &HirModule,
    crate_ident: &str,
) -> String {
    let mut out = String::new();
    let req_struct = format!("{}Request", pascal_case_ident(&sf.name));
    let has_params = !sf.params.is_empty();

    if has_params {
        out.push_str(&format!(
            "#[derive(Debug, Clone, serde::Deserialize)]\npub struct {req_struct} {{\n"
        ));
        for p in &sf.params {
            let ty = match p.type_ann.as_ref().map(types::emit_type).as_deref() {
                None | Some("Json") | Some("serde_json::Value") => "serde_json::Value".to_string(),
                Some(t) => t.to_string(),
            };
            out.push_str(&format!("    pub {}: {ty},\n", p.name));
        }
        out.push_str("}\n\n");
    }

    let ret = sf.return_type.as_ref().map(types::emit_type);
    let returns_json = ret.as_deref() == Some("Json");
    let ret_rust = match ret.as_deref() {
        None => "()",
        Some("Json") => "serde_json::Value",
        Some(r) => r,
    };

    let mut sig_params = Vec::new();
    if has_params {
        sig_params.push(format!("request: {req_struct}"));
    }
    if sf.is_live {
        let item_ty = live_channel_item_rust_type(sf.return_type.as_ref());
        sig_params.push(format!("on_event: tauri::ipc::Channel<{item_ty}>"));
    }

    out.push_str(&format!(
        "#[tauri::command]\nasync fn {}({}) -> Result<{ret_rust}, VoxCommandError> {{\n",
        sf.name,
        sig_params.join(", ")
    ));

    let mut args = Vec::new();
    for p in &sf.params {
        let name = &p.name;
        match p.type_ann.as_ref().map(types::emit_type).as_deref() {
            Some("Json") => {
                out.push_str(&format!(
                    "    let {name} = {}(request.{name});\n",
                    types::VOX_JSON_RUST_TYPE
                ));
                args.push(name.clone());
            }
            _ => {
                args.push(format!("request.{name}"));
            }
        }
    }
    let is_async = module
        .functions
        .iter()
        .any(|f| f.name == sf.name && f.is_async);
    let call = format!(
        "{crate_ident}::{}({}){}",
        sf.name,
        args.join(", "),
        if is_async { ".await" } else { "" }
    );

    if sf.is_live {
        out.push_str(&format!("    let items = {call};\n"));
        out.push_str("    for item in &items {\n");
        out.push_str(
            "        on_event.send(item.clone()).map_err(|e| VoxCommandError::internal(e.to_string()))?;\n",
        );
        out.push_str("    }\n");
        out.push_str("    Ok(items)\n}\n\n");
    } else if returns_json {
        out.push_str(&format!("    Ok({call}.0)\n}}\n\n"));
    } else {
        out.push_str(&format!("    Ok({call})\n}}\n\n"));
    }
    out
}

fn emit_tauri_main_rs(
    shell_header: &str,
    module: &HirModule,
    package_name: &str,
    plugins: TauriPluginCaps,
) -> String {
    let mut out = format!(
        r#"{shell_header}// Generated by Vox Compiler — Tauri 2 application entry
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use tauri::Manager;
use {}::*;

"#,
        package_name.replace('-', "_")
    );

    if !module.endpoint_fns.is_empty() {
        out.push_str(
            r#"#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct VoxCommandError {
    pub code: String,
    pub message: String,
    pub retryable: bool,
}

impl VoxCommandError {
    pub fn internal(msg: impl Into<String>) -> Self {
        Self {
            code: "vox/command/error".to_string(),
            message: msg.into(),
            retryable: false,
        }
    }
}

"#,
        );
    }

    let has_tables = !module.tables.is_empty();
    let has_scheduled = module
        .functions
        .iter()
        .any(|f| f.schedule_interval.is_some());
    let needs_setup = has_tables || has_scheduled;
    let mut command_names = Vec::new();

    let crate_ident = package_name.replace('-', "_");
    for sf in &module.endpoint_fns {
        command_names.push(sf.name.clone());
        out.push_str(&emit_tauri_command(sf, module, &crate_ident));
    }

    out.push_str("fn main() {\n");
    out.push_str("    tauri::Builder::default()\n");
    if plugins.stt {
        out.push_str("        .plugin(vox_tauri_stt::plugin::init())\n");
    }
    if plugins.fs {
        out.push_str("        .plugin(tauri_plugin_fs::init())\n");
    }
    if plugins.dialog {
        out.push_str("        .plugin(tauri_plugin_dialog::init())\n");
    }
    if plugins.notification {
        out.push_str("        .plugin(tauri_plugin_notification::init())\n");
    }
    if plugins.http {
        out.push_str("        .plugin(tauri_plugin_http::init())\n");
    }
    if plugins.shell {
        out.push_str("        .plugin(tauri_plugin_shell::init())\n");
    }

    if !command_names.is_empty() {
        out.push_str(&format!(
            "        .invoke_handler(tauri::generate_handler![{}])\n",
            command_names.join(", ")
        ));
    }

    if needs_setup {
        // `app` is only referenced by the `app.manage(...)` block emitted for
        // tables; a scheduled-only setup never touches it, so use `_app` to
        // avoid an `unused variable: app` warning in the generated crate.
        let setup_param = if has_tables { "app" } else { "_app" };
        out.push_str(&format!("        .setup(|{setup_param}| {{\n"));
        if has_tables {
            out.push_str(
                r#"            // Resolve DB config via the secret-policy SSOT (VOX_DB_*, legacy
            // TURSO_*, or local file) — never read VOX_DB_* directly. Mirrors
            // `emit_db_setup` (tables/codegen.rs) + `emit_durable_boot_prelude`.
            // `Codex::connect` is async; the Tauri `.setup` closure is sync, so
            // run it to completion on Tauri's runtime.
            // Guard: Tauri table runtime is Codex/libsql in this phase; fail fast
            // if app-plane URL points at non-libsql backend.
            if let Some(app_url) = vox_db::resolve_app_db_url() {
                let u = app_url.to_ascii_lowercase();
                if u.starts_with("postgres://") || u.starts_with("postgresql://") || u.starts_with("mysql://") {
                    eprintln!("VOX_APP_DB_URL uses non-libsql backend ({}) but generated Tauri table runtime currently requires libsql/Codex", app_url);
                    std::process::exit(2);
                }
            }
            let codex = tauri::async_runtime::block_on(async {
                let cfg = match vox_db::DbConfig::resolve_canonical() {
                    Ok(cfg) => cfg,
                    Err(e) => {
                        eprintln!("Failed to resolve Codex DB config (VOX_DB_URL+TOKEN, or VOX_DB_PATH): {}", e);
                        std::process::exit(2);
                    }
                };
                match vox_db::Codex::connect(cfg).await {
                    Ok(db) => db,
                    Err(e) => {
                        eprintln!("Failed to open Codex database: {}", e);
                        std::process::exit(2);
                    }
                }
            });
"#,
            );
            out.push_str(
                "            tauri::async_runtime::block_on(async {\n\
                \x20               {\n\
                \x20                   let mut __vox_jm = match codex.connection().query(\"PRAGMA journal_mode=WAL;\", ()).await {\n\
                \x20                       Ok(rows) => rows,\n\
                \x20                       Err(e) => {\n\
                \x20                           eprintln!(\"PRAGMA journal_mode failed: {}\", e);\n\
                \x20                           std::process::exit(2);\n\
                \x20                       }\n\
                \x20                   };\n\
                \x20                   loop {\n\
                \x20                       match __vox_jm.next().await {\n\
                \x20                           Ok(Some(_)) => {}\n\
                \x20                           Ok(None) => break,\n\
                \x20                           Err(e) => {\n\
                \x20                               eprintln!(\"PRAGMA journal_mode row iteration failed: {}\", e);\n\
                \x20                               std::process::exit(2);\n\
                \x20                           }\n\
                \x20                       }\n\
                \x20                   }\n\
                \x20               }\n\
                \x20               if let Err(e) = codex.connection().execute_batch(\"PRAGMA foreign_keys=ON;\").await {\n\
                \x20                   eprintln!(\"PRAGMA foreign_keys failed: {}\", e);\n\
                \x20                   std::process::exit(2);\n\
                \x20               }\n\
                \x20               if let Err(e) = codex.connection().execute_batch(r#\"\n",
            );
            for table in &module.tables {
                out.push_str(&emit_table_ddl(table));
                out.push('\n');
            }
            for index in &module.indexes {
                out.push_str(&emit_index_ddl(index));
                out.push('\n');
            }
            out.push_str(
                "\"#).await {\n\
                \x20                   eprintln!(\"schema migration failed: {}\", e);\n\
                \x20                   std::process::exit(2);\n\
                \x20               }\n",
            );
            out.push_str(&emit_schema_drift_verify(module));
            out.push_str("            });\n");
            out.push_str("            let codex = std::sync::Arc::new(codex);\n");
            out.push_str(&format!(
                "            {}\n",
                script_db::set_app_db_stmt("codex.clone()")
            ));
            out.push_str("            app.manage(codex);\n");
        }
        if has_scheduled {
            // Tauri's `fn main()` is synchronous but the durable-boot prelude
            // emits `.await` sites, so run it inside `block_on`. The scheduler
            // handle is kept alive for the process lifetime via `mem::forget`.
            out.push_str("            tauri::async_runtime::block_on(async {\n");
            out.push_str(&main_boot::emit_durable_boot_prelude(
                module,
                "vox_durable_db",
                true,
                main_boot::BootPropagation::Expect,
            ));
            out.push_str("                std::mem::forget(scheduled_handle);\n");
            out.push_str("            });\n");
        }
        out.push_str("            Ok(())\n");
        out.push_str("        })\n");
    }

    out.push_str("        .run(tauri::generate_context!())\n");
    out.push_str("        .expect(\"error while running tauri application\");\n");
    out.push_str("}\n");

    if has_scheduled {
        out.push('\n');
        out.push_str(&main_boot::emit_durable_boot_helpers(module));
    }

    out
}

/// Path deps in `src-tauri/Cargo.toml` must reach the repo `crates/` tree (`..` ×3 from `target/generated/src-tauri/`).
fn adjust_crate_paths_for_src_tauri_manifest(deps: &str) -> String {
    deps.replace("../../crates/", "../../../crates/")
}

/// `src-tauri/Cargo.toml` — Tauri binary + library; omits Axum/rust-embed server stack.
fn emit_cargo_toml_tauri_app(name: &str, module: &HirModule, plugins: TauriPluginCaps) -> String {
    let rust_import_deps =
        adjust_crate_paths_for_src_tauri_manifest(&emit_rust_import_dependencies(module));
    let fixture_deps =
        adjust_crate_paths_for_src_tauri_manifest(&emit_generated_extra_deps(module));
    let mut plugin_deps = String::new();
    if plugins.stt {
        plugin_deps.push_str(&vox_crate_dep_line(
            "vox-tauri-stt",
            "../../..",
            ", features = [\"tauri-plugin\"]",
        ));
    }
    if plugins.fs {
        plugin_deps.push_str("tauri-plugin-fs = \"2\"\n");
    }
    if plugins.dialog {
        plugin_deps.push_str("tauri-plugin-dialog = \"2\"\n");
    }
    if plugins.notification {
        plugin_deps.push_str("tauri-plugin-notification = \"2\"\n");
    }
    if plugins.http {
        plugin_deps.push_str("tauri-plugin-http = \"2\"\n");
    }
    if plugins.shell {
        plugin_deps.push_str("tauri-plugin-shell = \"2\"\n");
    }
    let stt_dep = plugin_deps;
    let orchestrator_dep = if module_needs_vox_orchestrator(module) {
        vox_crate_dep_line("vox-orchestrator", "../../..", "")
    } else {
        String::new()
    };
    let speech_dep = if module_needs_vox_speech(module) {
        vox_crate_dep_line("vox-speech", "../../..", "")
    } else {
        String::new()
    };
    let features_section = if module_has_distributed_subagent(module) {
        "[features]\ndefault = [\"populi-transport\"]\npopuli-transport = [\"vox-orchestrator/populi-transport\"]\n\n"
    } else {
        ""
    };
    let mcp_bin = if !module.mcp_tools.is_empty() || !module.mcp_resources.is_empty() {
        r#"

[[bin]]
name = "mcp_server"
path = "src/mcp_server.rs"
"#
    } else {
        ""
    };
    format!(
        r#"[package]
name = "{name}"
version = "0.1.0"
edition = "{edition}"
default-run = "{name}"

[lib]
name = "{lib_name}"
path = "src/lib.rs"

[[bin]]
name = "{name}"
path = "src/main.rs"

[build-dependencies]
tauri-build = "2"

{features_section}[dependencies]
tauri = "2"
tokio = {{ version = "1", features = ["full"] }}
serde = {{ version = "1", features = ["derive"] }}
serde_json = "1"
reqwest = {{ version = "0.12", default-features = false, features = ["rustls-tls"] }}
{vox_http_client_dep}tracing = "0.1"
tracing-subscriber = "0.3"
turso = {{ version = "0.6", default-features = false, features = ["sync"] }}
{vox_db_dep}{vox_actor_runtime_dep}{orchestrator_dep}{speech_dep}{stt_dep}# P9 (2026-05-24): durable boot prelude — see vox-codegen emit/main_boot.rs.
# Tauri main.rs now emits the prelude (inside .setup) when @scheduled fns are present.
{vox_compiler_dep}{vox_workflow_runtime_dep}{fixture_deps}{rust_import_deps}

[dev-dependencies]
proptest = "1"
{mcp_bin}"#,
        lib_name = name.replace('-', "_"),
        features_section = features_section,
        fixture_deps = fixture_deps,
        rust_import_deps = rust_import_deps,
        stt_dep = stt_dep,
        orchestrator_dep = orchestrator_dep,
        speech_dep = speech_dep,
        vox_http_client_dep = vox_crate_dep_line("vox-http-client", "../../..", ""),
        vox_db_dep =
            vox_crate_dep_line("vox-db", "../../..", ", features = [\"host-integration\"]"),
        vox_actor_runtime_dep = vox_crate_dep_line("vox-actor-runtime", "../../..", ""),
        vox_compiler_dep = vox_crate_dep_line("vox-compiler", "../../..", ""),
        vox_workflow_runtime_dep = workflow_runtime_deps("../../.."),
        mcp_bin = mcp_bin,
        edition = crate::codegen_rust::GENERATED_CARGO_EDITION,
    )
}

fn emit_rust_import_dependencies(module: &HirModule) -> String {
    let mut lines = std::collections::BTreeMap::<String, String>::new();
    for dep in &module.rust_imports {
        let crate_name = dep.crate_name.trim();
        if crate_name.is_empty() {
            continue;
        }
        if is_template_managed_app_dependency(crate_name) {
            continue;
        }
        let support = classify_rust_crate(crate_name).as_label();
        let dep_spec = if let Some(path) = &dep.path {
            format!("{crate_name} = {{ path = \"{path}\" }}")
        } else if let Some(git) = &dep.git {
            if let Some(rev) = &dep.rev {
                format!("{crate_name} = {{ git = \"{git}\", rev = \"{rev}\" }}")
            } else {
                format!("{crate_name} = {{ git = \"{git}\" }}")
            }
        } else if let Some(version) = &dep.version {
            format!("{crate_name} = \"{version}\"")
        } else {
            format!("{crate_name} = \"*\"")
        };
        let line = format!("# vox_rust_import support_class={support}\n{dep_spec}");
        lines.entry(crate_name.to_string()).or_insert(line);
    }
    if lines.is_empty() {
        String::new()
    } else {
        format!(
            "{}\n",
            lines.values().cloned().collect::<Vec<_>>().join("\n")
        )
    }
}

/// `Cargo.toml` body for the generated Rust package `name` (Axum local-server shell).
pub fn emit_cargo_toml(name: &str, module: &HirModule) -> String {
    let rust_import_deps = emit_rust_import_dependencies(module);
    let fixture_deps = emit_generated_extra_deps(module);
    let orchestrator_dep = if module_needs_vox_orchestrator(module) {
        vox_crate_dep_line("vox-orchestrator", "../..", "")
    } else {
        String::new()
    };
    let speech_dep = if module_needs_vox_speech(module) {
        vox_crate_dep_line("vox-speech", "../..", "")
    } else {
        String::new()
    };
    let features_section = if module_has_distributed_subagent(module) {
        "[features]\ndefault = [\"populi-transport\"]\npopuli-transport = [\"vox-orchestrator/populi-transport\"]\n\n"
    } else {
        ""
    };
    let mcp_bin = if !module.mcp_tools.is_empty() || !module.mcp_resources.is_empty() {
        r#"

[[bin]]
name = "mcp_server"
path = "src/mcp_server.rs"
"#
    } else {
        ""
    };
    format!(
        r#"[package]
name = "{name}"
version = "0.1.0"
edition = "{edition}"

{features_section}[workspace]

[dependencies]
tokio = {{ version = "1", features = ["full"] }}
# tokio-stream + futures-util drive the SSE handler emitted for
# `@endpoint(kind: stream)` (axum::response::sse::Sse). The `sync`
# feature on tokio-stream provides BroadcastStream, which the
# `subscribe(Actor)` bridge wraps around the actor's SubscriptionManager
# channel.
tokio-stream = {{ version = "0.1", features = ["sync"] }}
futures-util = "0.3"
serde = {{ version = "1", features = ["derive"] }}
serde_json = "1"
axum = "0.7"
tower = "0.4"
tower-http = {{ version = "0.5", features = ["cors", "trace", "request-id"] }}
governor = "0.10"
rust-embed = "8"
mime_guess = "2"
reqwest = {{ version = "0.12", default-features = false, features = ["rustls-tls"] }}
{vox_http_client_dep}tracing = "0.1"
tracing-subscriber = "0.3"
turso = {{ version = "0.6", default-features = false, features = ["sync"] }}
{vox_db_dep}{vox_actor_runtime_dep}{orchestrator_dep}{speech_dep}# P9 (2026-05-24): durable boot prelude in main.rs references both — see
# crates/vox-codegen/src/codegen_rust/emit/main_boot.rs (HirModule embed
# + scheduled runner + set_current_hir_module).
{vox_compiler_dep}{vox_workflow_runtime_dep}{fixture_deps}{rust_import_deps}{mcp_bin}"#,
        features_section = features_section,
        fixture_deps = fixture_deps,
        rust_import_deps = rust_import_deps,
        orchestrator_dep = orchestrator_dep,
        speech_dep = speech_dep,
        vox_http_client_dep = vox_crate_dep_line("vox-http-client", "../..", ""),
        vox_db_dep = vox_crate_dep_line("vox-db", "../..", ", features = [\"host-integration\"]"),
        vox_actor_runtime_dep = vox_crate_dep_line("vox-actor-runtime", "../..", ""),
        vox_compiler_dep = vox_crate_dep_line("vox-compiler", "../..", ""),
        vox_workflow_runtime_dep = workflow_runtime_deps("../.."),
        mcp_bin = mcp_bin,
        edition = crate::codegen_rust::GENERATED_CARGO_EDITION,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn format_dep_prefers_local_repo_root_when_present() {
        let root = Path::new("/opt/vox-checkout");
        let line = format_vox_crate_dep_line(
            "vox-db",
            Some(root),
            Some("deadbeef1234"),
            "../..",
            ", features = [\"host-integration\"]",
        );
        assert_eq!(
            line,
            "vox-db = { path = \"/opt/vox-checkout/crates/vox-db\", features = [\"host-integration\"] }\n"
        );
    }

    #[test]
    fn format_dep_uses_git_rev_when_no_local_checkout_exists() {
        let line = format_vox_crate_dep_line(
            "vox-db",
            None,
            Some("deadbeef1234"),
            "../..",
            ", features = [\"host-integration\"]",
        );
        assert_eq!(
            line,
            "vox-db = { git = \"https://github.com/vox-foundation/vox.git\", rev = \"deadbeef1234\", features = [\"host-integration\"] }\n"
        );
    }

    #[test]
    fn format_dep_falls_back_to_relative_path_when_git_rev_unknown() {
        let line =
            format_vox_crate_dep_line("vox-actor-runtime", None, Some("unknown"), "../..", "");
        assert_eq!(
            line,
            "vox-actor-runtime = { path = \"../../crates/vox-actor-runtime\" }\n"
        );
    }
}
