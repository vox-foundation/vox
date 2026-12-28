//! Vox-workspace fast canonical `openwiki:auto` region renderers.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::Path;

use crate::pipeline::openwiki::{
    LayerCrateEntry, SUBSYSTEM_LAYERS, extract_deep_crate_symbols, parse_layers_toml,
};
use crate::pipeline::openwiki_polyglot::escape_cell;

use super::CanonicalAutoSyncError;
use super::region_renderers::{finish_checked_diagram, relative_link_path};

fn diagram_node_id(name: &str) -> String {
    name.chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '_' })
        .collect()
}

const COMPILER_PIPELINE_CRATES: &[(&str, &str)] = &[
    ("vox-ast", "Pure-data Vox AST, spans, and scalar mappings"),
    (
        "vox-grammar-export",
        "Grammar export artifacts for downstream tooling",
    ),
    (
        "vox-constrained-gen",
        "Grammar-constrained inference (Earley/PDA)",
    ),
    (
        "vox-compiler",
        "Lexer, parser, HIR lowering, typechecker, and evaluator",
    ),
    ("vox-codegen", "Rust, TypeScript/React, and WebIR emitters"),
    ("vox-rn-codegen", "React Native / Expo mobile emitter"),
    (
        "vox-deploy-codegen",
        "Container, Compose, and deploy manifest codegen",
    ),
    (
        "vox-lsp",
        "Language Server Protocol diagnostics and navigation",
    ),
    (
        "vox-doc-pipeline",
        "Doc linter, doctests, freshness claims, and OpenWiki engine",
    ),
];

const COMPILER_PIPELINE_EDGES: &[(&str, &str)] = &[
    ("vox-ast", "vox-compiler"),
    ("vox-ast", "vox-grammar-export"),
    ("vox-grammar-export", "vox-constrained-gen"),
    ("vox-compiler", "vox-codegen"),
    ("vox-compiler", "vox-rn-codegen"),
    ("vox-compiler", "vox-deploy-codegen"),
    ("vox-compiler", "vox-lsp"),
    ("vox-compiler", "vox-doc-pipeline"),
];

fn load_layers_entries(repo_root: &Path) -> Vec<LayerCrateEntry> {
    let layers_path = repo_root.join("docs/src/architecture/layers.toml");
    fs::read_to_string(&layers_path)
        .map(|raw| parse_layers_toml(&raw))
        .unwrap_or_default()
}

pub(super) fn render_compiler_pipeline_inventory(
    repo_root: &Path,
    doc_rel: &str,
) -> Result<String, CanonicalAutoSyncError> {
    let layers_map: BTreeMap<String, LayerCrateEntry> = load_layers_entries(repo_root)
        .into_iter()
        .map(|e| (e.name.clone(), e))
        .collect();

    let mut present: Vec<(&str, &str, Option<&LayerCrateEntry>, String)> = Vec::new();
    for &(crate_name, role) in COMPILER_PIPELINE_CRATES {
        let lib_rel = format!("crates/{crate_name}/src/lib.rs");
        let main_rel = format!("crates/{crate_name}/src/main.rs");
        let entry_rel = if repo_root.join(&lib_rel).is_file() {
            lib_rel
        } else if repo_root.join(&main_rel).is_file() {
            main_rel
        } else {
            continue;
        };
        let layer_entry = layers_map.get(crate_name);
        if !layers_map.is_empty() && layer_entry.is_none() {
            continue;
        }
        present.push((crate_name, role, layer_entry, entry_rel));
    }

    if present.is_empty() {
        return Ok("No compiler pipeline crates detected on disk.".to_string());
    }

    let present_set: BTreeSet<&str> = present.iter().map(|(name, _, _, _)| *name).collect();
    let mut diag = String::from("graph {\n    direction: right\n");
    for (name, _, entry, _) in &present {
        let id = diagram_node_id(name);
        let layer_tag = entry
            .map(|e| format!(" (L{})", e.layer))
            .unwrap_or_default();
        diag.push_str(&format!("    node {id}: \"{name}{layer_tag}\"\n"));
    }
    for &(from, to) in COMPILER_PIPELINE_EDGES {
        if present_set.contains(from) && present_set.contains(to) {
            diag.push_str(&format!(
                "    {} -> {}\n",
                diagram_node_id(from),
                diagram_node_id(to)
            ));
        }
    }
    let checked_diag = finish_checked_diagram(diag)?;

    let mut out = String::new();
    out.push_str("```vox-diagram\n");
    out.push_str(&checked_diag);
    out.push_str("```\n\n");
    out.push_str("| Crate | Layer | Kind | Role | API Reference | Entrypoint |\n");
    out.push_str("|---|---|---|---|---|---|\n");
    for (name, role, entry, entry_rel) in &present {
        let layer_str = entry
            .map(|e| format!("`L{}`", e.layer))
            .unwrap_or_else(|| "—".to_string());
        let kind_str = entry
            .map(|e| format!("`{}`", e.kind))
            .unwrap_or_else(|| "`library`".to_string());
        let api_rel = format!("docs/src/api/{name}.generated.md");
        let api_cell = if repo_root.join(&api_rel).is_file() {
            format!("[`{name}`]({})", relative_link_path(doc_rel, &api_rel))
        } else {
            "—".to_string()
        };
        let entry_href = relative_link_path(doc_rel, entry_rel);
        out.push_str(&format!(
            "| `{name}` | {layer_str} | {kind_str} | {} | {api_cell} | [`{entry_rel}#L1`]({entry_href}#L1) |\n",
            escape_cell(role)
        ));
    }
    Ok(out.trim_end().to_string())
}

pub(super) fn render_workspace_layer_summary(
    repo_root: &Path,
    doc_rel: &str,
) -> Result<String, CanonicalAutoSyncError> {
    let entries: Vec<LayerCrateEntry> = load_layers_entries(repo_root)
        .into_iter()
        .filter(|e| e.name != "workspace-hack")
        .collect();

    let mut out = String::new();
    out.push_str(
        "| Layer | Subsystem Hub | Libraries | Binaries | Plugins | Test / Other | Total Crates |\n",
    );
    out.push_str("|---|---|---|---|---|---|---|\n");
    let mut grand_total = 0usize;

    for spec in SUBSYSTEM_LAYERS {
        let layer_entries: Vec<&LayerCrateEntry> =
            entries.iter().filter(|e| e.layer == spec.layer).collect();
        let libs = layer_entries.iter().filter(|e| e.kind == "library").count();
        let bins = layer_entries.iter().filter(|e| e.kind == "binary").count();
        let plugins = layer_entries.iter().filter(|e| e.kind == "plugin").count();
        let total = layer_entries.len();
        let other = total.saturating_sub(libs + bins + plugins);
        grand_total += total;

        let hub_rel = format!(
            "docs/src/architecture/subsystems/{}.generated.md",
            spec.slug
        );
        let hub_cell = if repo_root.join(&hub_rel).is_file() {
            format!(
                "[{}]({})",
                spec.title,
                relative_link_path(doc_rel, &hub_rel)
            )
        } else {
            spec.title.to_string()
        };
        out.push_str(&format!(
            "| `L{}` | {hub_cell} | {libs} | {bins} | {plugins} | {other} | {total} |\n",
            spec.layer
        ));
    }

    let layers_rel = "docs/src/architecture/layers.toml";
    let layers_ref = if repo_root.join(layers_rel).is_file() {
        format!(
            "[`{layers_rel}`]({})",
            relative_link_path(doc_rel, layers_rel)
        )
    } else {
        format!("`{layers_rel}`")
    };
    out.push_str(&format!(
        "\nWorkspace total (excluding `workspace-hack`): **{grand_total} crates** across 6 layers (`L0`–`L5`), derived from {layers_ref}."
    ));
    Ok(out)
}

fn extract_quoted_strings(s: &str) -> Vec<String> {
    let mut items = Vec::new();
    let bytes = s.as_bytes();
    let mut i = 0usize;
    while i < bytes.len() {
        if bytes[i] == b'"' {
            i += 1;
            let start = i;
            while i < bytes.len() && bytes[i] != b'"' {
                if bytes[i] == b'\\' && i + 1 < bytes.len() {
                    i += 2;
                } else {
                    i += 1;
                }
            }
            items.push(s[start..i].to_string());
            if i < bytes.len() {
                i += 1;
            }
        } else {
            i += 1;
        }
    }
    items
}

pub(super) fn render_docs_ssot_generator_inventory(
    repo_root: &Path,
    doc_rel: &str,
) -> Result<String, CanonicalAutoSyncError> {
    let script_rel = "scripts/ssot-regen.vox";
    let script_path = repo_root.join(script_rel);
    let raw = fs::read_to_string(&script_path).unwrap_or_default();

    let mut generators: Vec<(usize, String)> = Vec::new();
    for (idx, line) in raw.lines().enumerate() {
        let trimmed = line.trim();
        if trimmed.starts_with("//") {
            continue;
        }
        let Some(pos) = trimmed.find("regen([") else {
            continue;
        };
        let after_bracket = &trimmed[pos + "regen([".len()..];
        let Some(end_bracket) = after_bracket.find(']') else {
            continue;
        };
        let args = extract_quoted_strings(&after_bracket[..end_bracket]);
        let cmd_parts: Vec<&str> = args
            .iter()
            .map(String::as_str)
            .filter(|a| *a != "--quiet")
            .collect();
        if !cmd_parts.is_empty() {
            generators.push((idx + 1, format!("vox {}", cmd_parts.join(" "))));
        }
    }

    let hubs_dir = repo_root.join("docs/src/architecture/subsystems");
    let hub_count = if hubs_dir.is_dir() {
        fs::read_dir(&hubs_dir)
            .into_iter()
            .flatten()
            .flatten()
            .filter(|e| {
                e.path()
                    .file_name()
                    .and_then(|n| n.to_str())
                    .is_some_and(|n| n.ends_with(".generated.md"))
            })
            .count()
    } else {
        0
    };

    let mut out = String::new();
    if generators.is_empty() {
        out.push_str("No `regen([...], ...)` calls found in `scripts/ssot-regen.vox`.\n");
    } else {
        let script_href = relative_link_path(doc_rel, script_rel);
        out.push_str("| Order | Generator Command | Source Anchor |\n");
        out.push_str("|---|---|---|\n");
        for (order, (line_no, cmd)) in generators.iter().enumerate() {
            out.push_str(&format!(
                "| {} | `{}` | [`{script_rel}#L{line_no}`]({script_href}#L{line_no}) |\n",
                order + 1,
                escape_cell(cmd)
            ));
        }
    }
    out.push_str(&format!(
        "\nActive subsystem architecture hubs under `docs/src/architecture/subsystems/`: **{hub_count}** (`*.generated.md`)."
    ));
    Ok(out)
}

const OPENWIKI_ENGINE_MODULES: &[(&str, &str)] = &[
    (
        "openwiki",
        "crates/vox-doc-pipeline/src/pipeline/openwiki.rs",
    ),
    (
        "openwiki_inplace",
        "crates/vox-doc-pipeline/src/pipeline/openwiki_inplace/mod.rs",
    ),
    (
        "openwiki_polyglot",
        "crates/vox-doc-pipeline/src/pipeline/openwiki_polyglot.rs",
    ),
    (
        "openwiki_heal",
        "crates/vox-doc-pipeline/src/pipeline/openwiki_heal/mod.rs",
    ),
];

pub(super) fn render_openwiki_engine_anchors(
    repo_root: &Path,
    doc_rel: &str,
) -> Result<String, CanonicalAutoSyncError> {
    let diag = finish_checked_diagram(
        "graph {\n\
         \x20   direction: right\n\
         \x20   node openwiki: \"openwiki.rs (Facade & Hubs)\"\n\
         \x20   node openwiki_inplace: \"openwiki_inplace.rs (In-Place Sync)\"\n\
         \x20   node openwiki_polyglot: \"openwiki_polyglot.rs (5-Layer Polyglot)\"\n\
         \x20   node openwiki_heal: \"openwiki_heal.rs (Tier-1 & Tier-2 Heal)\"\n\
         \x20   openwiki -> openwiki_inplace\n\
         \x20   openwiki -> openwiki_polyglot\n\
         \x20   openwiki -> openwiki_heal\n\
         \x20   openwiki_inplace -> openwiki_polyglot\n\
         \x20   openwiki_heal -> openwiki_inplace\n\
         \x20   openwiki_heal -> openwiki_polyglot\n"
            .to_string(),
    )?;

    let mut out = String::new();
    out.push_str("```vox-diagram\n");
    out.push_str(&diag);
    out.push_str("```\n\n");
    out.push_str("| Kind | Module | Symbol | Source Anchor |\n");
    out.push_str("|---|---|---|---|\n");

    let mut rows_emitted = 0usize;
    for &(mod_name, rel_path) in OPENWIKI_ENGINE_MODULES {
        let full = repo_root.join(rel_path);
        let Ok(src) = fs::read_to_string(&full) else {
            continue;
        };
        let href = relative_link_path(doc_rel, rel_path);
        for sym in extract_deep_crate_symbols(&src, rel_path) {
            if sym.kind != "fn" {
                continue;
            }
            let anchor = if sym.end_line > sym.start_line {
                format!(
                    "[`{}#L{}-L{}`]({href}#L{}-L{})",
                    rel_path, sym.start_line, sym.end_line, sym.start_line, sym.end_line
                )
            } else {
                format!(
                    "[`{}#L{}`]({href}#L{})",
                    rel_path, sym.start_line, sym.start_line
                )
            };
            out.push_str(&format!(
                "| `{}` | `{mod_name}` | `{}` | {anchor} |\n",
                sym.kind,
                escape_cell(&sym.name)
            ));
            rows_emitted += 1;
        }
    }

    if rows_emitted == 0 {
        out.push_str("| — | — | No OpenWiki pipeline modules found on disk | — |\n");
    }

    Ok(out.trim_end().to_string())
}
