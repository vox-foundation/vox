//! Svelte 5 / TypeScript emitter embedded into `vox-codegen::codegen_svelte`.
//!
//! Consumes projections exclusively through `crate::projection_bundle::project_bundle_from_hir`
//! and runs `EmissionProfile::for_target(Target::SvelteTs)` VUV v2 validation before emitting files.

pub mod component;
pub mod routes;
pub mod scaffold;
pub mod stores;
pub mod svelte5_audit;

pub use svelte5_audit::{
    Svelte4Violation, SvelteScaffoldConfig, audit_no_svelte4_syntax, emit_svelte5_ambient_dts,
};

use std::collections::{HashMap, HashSet};

use crate::codegen_ts::adt::generate_types;
use crate::codegen_ts::emitter::{
    BuildMode, CodegenOptions, CodegenOutput, check_for_missing_keys, check_route_completeness,
    maybe_web_ir_validate,
};
use crate::codegen_ts::reactive::ReactiveViewBridgeStats;
use crate::codegen_ts::tauri_commands_emit::{
    TAURI_COMMANDS_FILENAME, VOX_API_BARREL_FILENAME, VOX_RUNTIME_BARREL_FILENAME,
    emit_tauri_commands_ts, emit_vox_api_barrel, emit_vox_runtime_barrel,
};
use crate::codegen_ts::vox_client::{VOX_CLIENT_FILENAME, emit_vox_client};
use crate::codegen_ts::zod_emit::generate_zod_schemas;
use crate::emission_profile::EmissionProfile;
use crate::projection_bundle::project_bundle_from_hir;
use vox_compiler::hir::HirModule;
use vox_compiler::target::Target;

/// Generate Svelte 5 / TypeScript output with default options.
pub fn generate(hir: &HirModule) -> Result<CodegenOutput, String> {
    generate_with_options(hir, CodegenOptions::default())
}

/// Generate Svelte 5 / TypeScript output with explicit options.
pub fn generate_with_options(
    hir: &HirModule,
    options: CodegenOptions,
) -> Result<CodegenOutput, String> {
    check_for_missing_keys(hir)?;
    check_route_completeness(hir)?;

    let bundle = project_bundle_from_hir(hir);
    let token_registry = vox_compiler::tokens::TokenRegistry::load_from_str(
        &std::fs::read_to_string("vox.tokens.json").unwrap_or_default(),
    )
    .ok();

    // Run VUV v2 WebIR validation via Target::SvelteTs emission profile + gate.
    let profile_diags = EmissionProfile::for_target(Target::SvelteTs)
        .validate_bundle_with_registry(&bundle, token_registry.as_ref());
    maybe_web_ir_validate(&bundle.web, token_registry.as_ref())?;
    let diagnostics: Vec<crate::web_ir::WebIrDiagnostic> = profile_diags
        .into_iter()
        .map(|d| crate::web_ir::WebIrDiagnostic {
            code: d.code,
            message: d.message,
            span: None,
            category: Some("svelte_emission_profile".to_string()),
        })
        .collect();

    let mut files = Vec::new();
    let known_components: HashSet<String> = hir.components.iter().map(|c| c.name.clone()).collect();
    let extern_comp_modules: HashMap<String, String> = hir
        .components
        .iter()
        .filter_map(|c| {
            c.extern_module
                .as_ref()
                .map(|m| (c.name.clone(), m.clone()))
        })
        .collect();
    let endpoint_params: HashMap<String, Vec<String>> = hir
        .endpoint_fns
        .iter()
        .map(|e| {
            (
                e.name.clone(),
                e.params.iter().map(|p| p.name.clone()).collect(),
            )
        })
        .collect();

    for rc in &hir.components {
        if rc.extern_module.is_some() {
            continue;
        }
        let (filename, content) = component::emit_svelte_component(
            hir,
            rc,
            &known_components,
            &extern_comp_modules,
            &endpoint_params,
        );
        let target_path = if options.mode == BuildMode::Library {
            format!("components/{filename}")
        } else if options.no_emit_entry {
            filename
        } else {
            format!("src/lib/{filename}")
        };
        files.push((target_path, content));
    }

    for (filename, content) in stores::emit_svelte_stores(hir) {
        let target_path = if options.mode == BuildMode::Library || options.no_emit_entry {
            filename
        } else {
            format!("src/lib/{filename}")
        };
        files.push((target_path, content));
    }

    if let Ok(contract_json) = serde_json::to_string_pretty(&bundle.app) {
        files.push(("vox-app-contract.json".to_string(), contract_json));
    }

    let ts_types = generate_types(hir);
    let has_types = !ts_types.is_empty();
    if has_types {
        let p = if options.mode == BuildMode::Library || options.no_emit_entry {
            "types.ts".to_string()
        } else {
            "src/lib/types.ts".to_string()
        };
        files.push((p, ts_types));
    }

    let zod_schemas = generate_zod_schemas(hir);
    let has_schemas = !zod_schemas.is_empty();
    if has_schemas {
        let p = if options.mode == BuildMode::Library || options.no_emit_entry {
            "schemas.ts".to_string()
        } else {
            "src/lib/schemas.ts".to_string()
        };
        files.push((p, zod_schemas));
    }

    let has_endpoints = !hir.endpoint_fns.is_empty();
    let has_mobile = false;

    if has_endpoints {
        let client = emit_vox_client(hir);
        let p = if options.mode == BuildMode::Library || options.no_emit_entry {
            VOX_CLIENT_FILENAME.to_string()
        } else {
            format!("src/lib/{VOX_CLIENT_FILENAME}")
        };
        files.push((p, client));

        let cmds = emit_tauri_commands_ts(hir);
        if !cmds.is_empty() {
            let cp = if options.mode == BuildMode::Library || options.no_emit_entry {
                TAURI_COMMANDS_FILENAME.to_string()
            } else {
                format!("src/lib/{TAURI_COMMANDS_FILENAME}")
            };
            files.push((cp, cmds));
        }
    }

    if let Some(ref reg) = token_registry {
        let css = crate::codegen_ts::tokens_emit::emit_tokens_css(reg);
        let ts = crate::codegen_ts::tokens_emit::emit_tokens_ts(reg);
        if options.mode == BuildMode::Library || options.no_emit_entry {
            files.push(("vox-tokens.css".to_string(), css));
            files.push(("tokens.ts".to_string(), ts));
        } else {
            files.push(("src/lib/vox-tokens.css".to_string(), css));
            files.push(("src/lib/tokens.ts".to_string(), ts));
        }
    }

    let manifest_opt = routes::emit_svelte_route_manifest(&bundle.web);
    let has_routes = manifest_opt.is_some();
    if let Some(manifest) = manifest_opt {
        let p = if options.mode == BuildMode::Library || options.no_emit_entry {
            routes::SVELTE_ROUTE_MANIFEST_FILENAME.to_string()
        } else {
            format!("src/lib/{}", routes::SVELTE_ROUTE_MANIFEST_FILENAME)
        };
        files.push((p, manifest));
    }

    let prefix = if options.mode == BuildMode::Library || options.no_emit_entry {
        ""
    } else {
        "src/lib/"
    };
    files.push((
        format!("{prefix}{VOX_API_BARREL_FILENAME}"),
        emit_vox_api_barrel(has_types, has_schemas, has_endpoints, has_routes),
    ));
    files.push((
        format!("{prefix}{VOX_RUNTIME_BARREL_FILENAME}"),
        emit_vox_runtime_barrel(false, has_mobile),
    ));

    if options.mode != BuildMode::Library && !options.no_emit_entry {
        files.extend(scaffold::emit_sveltekit_scaffold(
            options.app_name.as_deref(),
            true,
        ));
        files.extend(routes::emit_sveltekit_route_pages(&bundle.web, hir));
    }

    Ok(CodegenOutput {
        files,
        reactive_stats: ReactiveViewBridgeStats::default(),
        diagnostics,
    })
}
