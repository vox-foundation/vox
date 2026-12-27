//! Region ID registry, validation, shared link/diagram helpers, and region renderer dispatch.

use std::path::{Component, Path};

use crate::pipeline::openwiki_polyglot::{
    PolyglotSymbolAnchor, PolyglotWikiSnapshot, anchor_markdown, escape_cell, render_symbol_table,
};

use super::CanonicalAutoSyncError;
use super::vox_renderers::{
    render_compiler_pipeline_inventory, render_docs_ssot_generator_inventory,
    render_openwiki_engine_anchors, render_workspace_layer_summary,
};

const FAST_VOX_REGION_IDS: &[&str] = &[
    "compiler-pipeline-inventory",
    "workspace-layer-summary",
    "docs-ssot-generator-inventory",
    "openwiki-engine-anchors",
    "openwiki-canonical-regions-catalog",
];

const POLYGLOT_REGION_IDS: &[&str] = &[
    "module-inventory",
    "interface-inventory",
    "schema-inventory",
    "surface-inventory",
    "workflow-inventory",
];

pub(super) fn is_polyglot_region_id(id: &str) -> bool {
    POLYGLOT_REGION_IDS.contains(&id) || id.starts_with("file-symbols:")
}

fn normalize_file_symbols_target(target_rel: &str) -> String {
    target_rel
        .split('/')
        .filter(|seg| !seg.is_empty() && *seg != ".")
        .collect::<Vec<_>>()
        .join("/")
}

fn validate_file_symbols_target(
    repo_root: &Path,
    target_rel: &str,
    rel_path: &str,
    line: usize,
) -> Result<String, CanonicalAutoSyncError> {
    if target_rel.is_empty()
        || target_rel.starts_with('/')
        || target_rel.starts_with('\\')
        || target_rel.contains('\\')
        || target_rel.contains('\0')
    {
        return Err(CanonicalAutoSyncError::MarkerSyntax {
            rel_path: rel_path.to_string(),
            line,
            message: format!(
                "invalid `file-symbols:` target `{target_rel}`; expected a repo-relative `/` path"
            ),
        });
    }
    let raw_p = Path::new(target_rel);
    if raw_p.is_absolute()
        || raw_p.components().any(|c| {
            matches!(
                c,
                Component::ParentDir | Component::RootDir | Component::Prefix(_)
            )
        })
    {
        return Err(CanonicalAutoSyncError::MarkerSyntax {
            rel_path: rel_path.to_string(),
            line,
            message: format!("`file-symbols:` target `{target_rel}` escapes repository root"),
        });
    }
    let normalized = normalize_file_symbols_target(target_rel);
    if normalized.is_empty() {
        return Err(CanonicalAutoSyncError::MarkerSyntax {
            rel_path: rel_path.to_string(),
            line,
            message: format!(
                "invalid `file-symbols:` target `{target_rel}`; expected a repo-relative `/` path"
            ),
        });
    }
    let rel_p = Path::new(&normalized);
    let full = repo_root.join(rel_p);
    if !full.is_file() {
        return Err(CanonicalAutoSyncError::MarkerSyntax {
            rel_path: rel_path.to_string(),
            line,
            message: format!("`file-symbols:` target `{normalized}` does not exist on disk"),
        });
    }
    let canon_root = repo_root
        .canonicalize()
        .map_err(|e| CanonicalAutoSyncError::Io(format!("canonicalize repo_root: {e}")))?;
    let canon_target = full
        .canonicalize()
        .map_err(|e| CanonicalAutoSyncError::MarkerSyntax {
            rel_path: rel_path.to_string(),
            line,
            message: format!("failed to resolve `file-symbols:{normalized}`: {e}"),
        })?;
    if !canon_target.starts_with(&canon_root) {
        return Err(CanonicalAutoSyncError::MarkerSyntax {
            rel_path: rel_path.to_string(),
            line,
            message: format!(
                "`file-symbols:` target `{normalized}` resolves outside repository root"
            ),
        });
    }
    Ok(normalized)
}

pub(super) fn validate_region_id(
    repo_root: &Path,
    id: &str,
    rel_path: &str,
    line: usize,
) -> Result<(), CanonicalAutoSyncError> {
    if FAST_VOX_REGION_IDS.contains(&id) || POLYGLOT_REGION_IDS.contains(&id) {
        return Ok(());
    }
    if let Some(target_rel) = id.strip_prefix("file-symbols:") {
        validate_file_symbols_target(repo_root, target_rel, rel_path, line)?;
        return Ok(());
    }
    Err(CanonicalAutoSyncError::MarkerSyntax {
        rel_path: rel_path.to_string(),
        line,
        message: format!("unknown openwiki:auto region id `{id}`"),
    })
}

/// Compute a POSIX relative link path from a hosting document (`from_doc_rel`, e.g.
/// `docs/src/explanation/expl-architecture.md`) to any repo-relative target file
/// (`to_target_rel`, e.g. `docs/src/api/vox-compiler.generated.md` or
/// `crates/vox-compiler/src/lib.rs`).
pub(super) fn relative_link_path(from_doc_rel: &str, to_target_rel: &str) -> String {
    let from_parts: Vec<&str> = from_doc_rel.split('/').collect();
    let from_dir = if from_parts.len() > 1 {
        &from_parts[..from_parts.len() - 1]
    } else {
        &[][..]
    };
    let to_parts: Vec<&str> = to_target_rel.split('/').collect();

    let max_common = from_dir.len().min(to_parts.len().saturating_sub(1));
    let mut common = 0usize;
    while common < max_common && from_dir[common] == to_parts[common] {
        common += 1;
    }
    let up_count = from_dir.len() - common;
    let mut rel = String::new();
    if up_count == 0 {
        rel.push_str("./");
    } else {
        for _ in 0..up_count {
            rel.push_str("../");
        }
    }
    rel.push_str(&to_parts[common..].join("/"));
    rel
}

pub(super) fn finish_checked_diagram(mut body: String) -> Result<String, CanonicalAutoSyncError> {
    body.push_str("}\n");
    let report = vox_diagram::check(&body);
    if !report.valid {
        return Err(CanonicalAutoSyncError::Io(format!(
            "generated invalid vox-diagram: {:?}",
            report.diagnostics
        )));
    }
    Ok(body)
}

fn describe_region_ssot(region_id: &str) -> String {
    match region_id {
        "compiler-pipeline-inventory" => {
            "Compiler & codegen crate topology derived from `docs/src/architecture/layers.toml` and `crates/*/src/lib.rs`".to_string()
        }
        "workspace-layer-summary" => {
            "Live L0–L5 crate counts and subsystem hub links derived from `docs/src/architecture/layers.toml`".to_string()
        }
        "docs-ssot-generator-inventory" => {
            "Ordered SSOT regenerators parsed from `scripts/ssot-regen.vox` plus subsystem hub count".to_string()
        }
        "openwiki-engine-anchors" => {
            "OpenWiki module dependency graph and `#Lstart-Lend` public function anchors from `crates/vox-doc-pipeline/src/pipeline/openwiki*.rs`".to_string()
        }
        "openwiki-canonical-regions-catalog" => {
            "Two-pass catalog of all active in-place `openwiki:auto` regions discovered under `docs/src/`".to_string()
        }
        "module-inventory" => "Polyglot Layer-1 module and package manifest inventory".to_string(),
        "interface-inventory" => {
            "Polyglot Layer-2 public API, CLI, MCP, and exported function inventory".to_string()
        }
        "schema-inventory" => {
            "Polyglot Layer-3 SQL table, struct, and typed data schema inventory".to_string()
        }
        "surface-inventory" => {
            "Polyglot Layer-4 GUI, React/TSX, and frontend surface inventory".to_string()
        }
        "workflow-inventory" => {
            "Polyglot Layer-5 workflow, actor, CI pipeline, and runbook inventory".to_string()
        }
        other => {
            if let Some(target) = other.strip_prefix("file-symbols:") {
                format!("Source-scoped symbol table extracted from `{target}`")
            } else {
                "Deterministic OpenWiki living region".to_string()
            }
        }
    }
}

fn render_canonical_regions_catalog(doc_rel: &str, catalog_entries: &[(String, String)]) -> String {
    if catalog_entries.is_empty() {
        return "No active in-place `openwiki:auto` regions discovered under `docs/src/`."
            .to_string();
    }
    let mut out = String::new();
    out.push_str("| Document | Region ID | SSOT Input |\n");
    out.push_str("|---|---|---|\n");
    for (target_doc, region_id) in catalog_entries {
        let href = relative_link_path(doc_rel, target_doc);
        out.push_str(&format!(
            "| [`{target_doc}`]({href}) | `{region_id}` | {} |\n",
            escape_cell(&describe_region_ssot(region_id))
        ));
    }
    out.trim_end().to_string()
}

fn render_module_inventory(snapshot: &PolyglotWikiSnapshot, up: usize) -> String {
    if snapshot.modules.is_empty() {
        return "No package manifests detected yet.".to_string();
    }
    let mut t = String::from("| Module | Stack | Role | Manifest |\n|---|---|---|---|\n");
    for m in &snapshot.modules {
        t.push_str(&format!(
            "| `{}` | `{}` | {} | {} |\n",
            escape_cell(&m.name),
            escape_cell(&m.stack),
            escape_cell(&m.summary),
            anchor_markdown(&m.manifest_rel, m.start_line, m.end_line, up)
        ));
    }
    t.trim_end().to_string()
}

fn render_file_symbols(snapshot: &PolyglotWikiSnapshot, target_rel: &str, up: usize) -> String {
    let normalized = normalize_file_symbols_target(target_rel);
    let mut matched: Vec<PolyglotSymbolAnchor> = snapshot
        .interfaces
        .iter()
        .chain(snapshot.schemas.iter())
        .chain(snapshot.gui_surfaces.iter())
        .chain(snapshot.workflows.iter())
        .filter(|item| item.rel_path == normalized)
        .cloned()
        .collect();
    matched.sort_by(|a, b| {
        a.start_line
            .cmp(&b.start_line)
            .then_with(|| a.name.cmp(&b.name))
            .then_with(|| a.kind.cmp(&b.kind))
    });
    matched.dedup();
    render_symbol_table(
        &matched,
        &format!("No symbols extracted from `{normalized}`."),
        up,
    )
    .trim_end()
    .to_string()
}

pub(super) fn render_region(
    repo_root: &Path,
    doc_rel: &str,
    region_id: &str,
    catalog_entries: &[(String, String)],
    snapshot: Option<&PolyglotWikiSnapshot>,
) -> Result<String, CanonicalAutoSyncError> {
    let up = doc_rel.matches('/').count();
    match region_id {
        "compiler-pipeline-inventory" => render_compiler_pipeline_inventory(repo_root, doc_rel),
        "workspace-layer-summary" => render_workspace_layer_summary(repo_root, doc_rel),
        "docs-ssot-generator-inventory" => render_docs_ssot_generator_inventory(repo_root, doc_rel),
        "openwiki-engine-anchors" => render_openwiki_engine_anchors(repo_root, doc_rel),
        "openwiki-canonical-regions-catalog" => {
            Ok(render_canonical_regions_catalog(doc_rel, catalog_entries))
        }
        "module-inventory" => {
            let snap = snapshot.ok_or_else(|| {
                CanonicalAutoSyncError::Io(
                    "missing PolyglotWikiSnapshot for `module-inventory`".to_string(),
                )
            })?;
            Ok(render_module_inventory(snap, up))
        }
        "interface-inventory" => {
            let snap = snapshot.ok_or_else(|| {
                CanonicalAutoSyncError::Io(
                    "missing PolyglotWikiSnapshot for `interface-inventory`".to_string(),
                )
            })?;
            Ok(render_symbol_table(
                &snap.interfaces,
                "No public API endpoints or exported interface functions extracted.",
                up,
            )
            .trim_end()
            .to_string())
        }
        "schema-inventory" => {
            let snap = snapshot.ok_or_else(|| {
                CanonicalAutoSyncError::Io(
                    "missing PolyglotWikiSnapshot for `schema-inventory`".to_string(),
                )
            })?;
            Ok(render_symbol_table(
                &snap.schemas,
                "No SQL tables or typed data model definitions extracted.",
                up,
            )
            .trim_end()
            .to_string())
        }
        "surface-inventory" => {
            let snap = snapshot.ok_or_else(|| {
                CanonicalAutoSyncError::Io(
                    "missing PolyglotWikiSnapshot for `surface-inventory`".to_string(),
                )
            })?;
            Ok(render_symbol_table(
                &snap.gui_surfaces,
                "No frontend UI components or interactive views detected.",
                up,
            )
            .trim_end()
            .to_string())
        }
        "workflow-inventory" => {
            let snap = snapshot.ok_or_else(|| {
                CanonicalAutoSyncError::Io(
                    "missing PolyglotWikiSnapshot for `workflow-inventory`".to_string(),
                )
            })?;
            Ok(render_symbol_table(
                &snap.workflows,
                "No durable workflows, CI pipelines, or operational runbooks detected.",
                up,
            )
            .trim_end()
            .to_string())
        }
        other => {
            if let Some(target_rel) = other.strip_prefix("file-symbols:") {
                let snap = snapshot.ok_or_else(|| {
                    CanonicalAutoSyncError::Io(format!(
                        "missing PolyglotWikiSnapshot for `{other}`"
                    ))
                })?;
                Ok(render_file_symbols(snap, target_rel, up))
            } else {
                Err(CanonicalAutoSyncError::Io(format!(
                    "unknown region id `{other}`"
                )))
            }
        }
    }
}
