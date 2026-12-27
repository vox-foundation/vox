//! Repo-agnostic 5-layer Polyglot OpenWiki Synthesis and non-destructive OKF auto-fence merger
//! (`WIKI-01`, `WIKI-02`).

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::fs;
use std::path::{Path, PathBuf};

use regex::Regex;
use serde::{Deserialize, Serialize};

use crate::claims::hasher::hash_normalized_code;
use crate::pipeline::openwiki::parse_layers_toml;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct PolyglotModuleRecord {
    pub name: String,
    pub stack: String,
    pub manifest_rel: String,
    pub summary: String,
    pub start_line: usize,
    pub end_line: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct PolyglotSymbolAnchor {
    pub layer: u8,
    pub kind: String,
    pub stack: String,
    pub name: String,
    pub signature: String,
    pub rel_path: String,
    pub start_line: usize,
    pub end_line: usize,
    pub doc_summary: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, Default)]
pub struct PolyglotWikiSnapshot {
    pub repo_name: String,
    pub detected_stacks: Vec<String>,
    pub modules: Vec<PolyglotModuleRecord>,
    pub interfaces: Vec<PolyglotSymbolAnchor>,
    pub schemas: Vec<PolyglotSymbolAnchor>,
    pub gui_surfaces: Vec<PolyglotSymbolAnchor>,
    pub workflows: Vec<PolyglotSymbolAnchor>,
    pub cross_edge_count: usize,
    pub leiden_communities: HashMap<String, String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct OpenWikiPageSpec {
    pub rel_path: String,
    pub full_markdown: String,
    pub regions: BTreeMap<String, String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct OpenWikiManifestPageEntry {
    pub rel_path: String,
    pub content_hash: String,
    pub region_hashes: BTreeMap<String, String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct OpenWikiManifest {
    pub schema_version: u32,
    pub repo_name: String,
    pub detected_stacks: Vec<String>,
    pub manifest_hash: String,
    pub pages: Vec<OpenWikiManifestPageEntry>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct OpenWikiBuildReport {
    pub repo_root: String,
    pub output_dir: String,
    pub manifest_path: String,
    pub detected_stacks: Vec<String>,
    pub generated_pages: Vec<String>,
    pub updated_pages: Vec<String>,
    pub unchanged_pages: Vec<String>,
    pub updated_regions: Vec<(String, Vec<String>)>,
    pub manifest_hash: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct OpenWikiPageStatus {
    pub rel_path: String,
    pub exists: bool,
    pub region_ids: Vec<String>,
    pub stale: bool,
    pub stale_regions: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct OpenWikiStatusReport {
    pub initialized: bool,
    pub manifest_present: bool,
    pub wiki_dir: String,
    pub manifest_path: String,
    pub detected_stacks: Vec<String>,
    pub pages: Vec<OpenWikiPageStatus>,
    pub total_pages: usize,
    pub stale_pages: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct OpenWikiPageDiff {
    pub rel_path: String,
    pub changed: bool,
    pub updated_regions: Vec<String>,
    pub legacy_mermaid_blocks: usize,
    pub existing_bytes: usize,
    pub rendered_bytes: usize,
    pub preview: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct OpenWikiDiffReport {
    pub wiki_dir: String,
    pub detected_stacks: Vec<String>,
    pub diffs: Vec<OpenWikiPageDiff>,
    pub has_changes: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum AutoCommentDelim {
    Html,
    Mdx,
}

/// Extract deterministic `openwiki:auto` regions keyed by region `id`, skipping CommonMark
/// fenced code blocks and supporting both HTML (`<!-- openwiki:auto:... -->`) and MDX JSX
/// (`{/* openwiki:auto:... */}`) comment markers with matching delimiter styles.
pub fn extract_openwiki_auto_regions(markdown: &str) -> BTreeMap<String, String> {
    let mut regions = BTreeMap::new();
    let mut active: Option<(AutoCommentDelim, String, Vec<String>)> = None;
    let mut fences = crate::pipeline::openwiki_inplace::CodeFenceTracker::default();

    for raw_line in markdown.lines() {
        let in_fence = fences.step(raw_line);
        if !in_fence {
            let trimmed = raw_line.trim();
            if let Some((delim, id)) = parse_auto_start(trimmed) {
                if let Some((_, prev_id, buf)) = active.take() {
                    regions.insert(prev_id, buf.join("\n").trim().to_string());
                }
                active = Some((delim, id, Vec::new()));
                continue;
            }
            if let Some(end_delim) = parse_auto_end(trimmed)
                && active
                    .as_ref()
                    .is_some_and(|(open_delim, _, _)| *open_delim == end_delim)
            {
                if let Some((_, id, buf)) = active.take() {
                    regions.insert(id, buf.join("\n").trim().to_string());
                }
                continue;
            }
        }
        if let Some((_, _, ref mut buf)) = active {
            buf.push(raw_line.to_string());
        }
    }
    regions
}

/// Merge generated deterministic regions into `existing_markdown`, preserving 100% of human prose,
/// frontmatter, custom headings, fenced code examples, and comments outside `openwiki:auto` fences.
pub fn merge_openwiki_auto_regions(
    existing_markdown: &str,
    generated_regions: &BTreeMap<String, String>,
) -> Result<(String, Vec<String>), String> {
    let norm = existing_markdown.replace("\r\n", "\n");
    let mut out_lines: Vec<String> = Vec::new();
    let mut updated_ids: Vec<String> = Vec::new();
    let mut seen_ids: BTreeSet<String> = BTreeSet::new();
    let mut active: Option<(AutoCommentDelim, String)> = None;
    let mut existing_buf: Vec<String> = Vec::new();
    let mut fences = crate::pipeline::openwiki_inplace::CodeFenceTracker::default();

    for line in norm.lines() {
        if fences.step(line) {
            if active.is_some() {
                existing_buf.push(line.to_string());
            } else {
                out_lines.push(line.to_string());
            }
            continue;
        }

        let trimmed = line.trim();
        if let Some((open_delim, ref cur_id)) = active {
            if parse_auto_end(trimmed) == Some(open_delim) {
                let old_body = existing_buf.join("\n").trim().to_string();
                let replacement = generated_regions
                    .get(cur_id)
                    .map(|s| s.trim().to_string())
                    .unwrap_or_else(|| old_body.clone());
                if replacement != old_body {
                    updated_ids.push(cur_id.clone());
                }
                if !replacement.is_empty() {
                    for rline in replacement.lines() {
                        out_lines.push(rline.to_string());
                    }
                }
                out_lines.push(line.to_string());
                active = None;
                existing_buf.clear();
            } else {
                existing_buf.push(line.to_string());
            }
            continue;
        }

        if let Some((delim, id)) = parse_auto_start(trimmed) {
            seen_ids.insert(id.clone());
            out_lines.push(line.to_string());
            active = Some((delim, id));
            existing_buf.clear();
        } else {
            out_lines.push(line.to_string());
        }
    }

    if let Some((_, unclosed)) = active {
        return Err(format!(
            "unclosed openwiki:auto:start fence for id `{unclosed}`"
        ));
    }

    for (id, body) in generated_regions {
        if !seen_ids.contains(id) {
            if !out_lines.is_empty() && !out_lines.last().is_some_and(String::is_empty) {
                out_lines.push(String::new());
            }
            out_lines.push(format!("## Deterministic Section: `{id}`"));
            out_lines.push(String::new());
            out_lines.push(format!("<!-- openwiki:auto:start id=\"{id}\" -->"));
            let body_trimmed = body.trim();
            if !body_trimmed.is_empty() {
                for b in body_trimmed.lines() {
                    out_lines.push(b.to_string());
                }
            }
            out_lines.push(format!("<!-- openwiki:auto:end id=\"{id}\" -->"));
            updated_ids.push(id.clone());
        }
    }

    let mut merged = out_lines.join("\n");
    if !merged.ends_with('\n') {
        merged.push('\n');
    }
    Ok((merged, updated_ids))
}

fn strip_auto_comment_inner(trimmed_line: &str) -> Option<(AutoCommentDelim, &str)> {
    if let Some(rest) = trimmed_line.strip_prefix("<!--") {
        let body = rest.strip_suffix("-->")?;
        if body.contains("-->") {
            return None;
        }
        Some((AutoCommentDelim::Html, body.trim()))
    } else if let Some(rest) = trimmed_line.strip_prefix("{/*") {
        let body = rest.strip_suffix("*/}")?;
        if body.contains("*/}") {
            return None;
        }
        Some((AutoCommentDelim::Mdx, body.trim()))
    } else {
        None
    }
}

fn parse_auto_start(trimmed_line: &str) -> Option<(AutoCommentDelim, String)> {
    let (delim, inner) = strip_auto_comment_inner(trimmed_line)?;
    let after_start = inner.strip_prefix("openwiki:auto:start")?;
    if !after_start.starts_with(char::is_whitespace) {
        return None;
    }
    let rest = after_start.trim();
    let after_id = rest.strip_prefix("id=")?.trim();
    let quote = after_id.chars().next()?;
    if quote != '"' && quote != '\'' {
        return None;
    }
    let end = after_id[1..].find(quote)?;
    let trailing = after_id[1 + end + 1..].trim();
    if !trailing.is_empty() {
        return None;
    }
    let id = after_id[1..1 + end].trim();
    (!id.is_empty()).then(|| (delim, id.to_string()))
}

fn parse_auto_end(trimmed_line: &str) -> Option<AutoCommentDelim> {
    let (delim, inner) = strip_auto_comment_inner(trimmed_line)?;
    let after_end = inner.strip_prefix("openwiki:auto:end")?;
    if after_end.is_empty() || after_end.starts_with(char::is_whitespace) {
        Some(delim)
    } else {
        None
    }
}

fn is_ignored_dir_name(
    depth: usize,
    file_type: Option<std::fs::FileType>,
    name: &std::ffi::OsStr,
) -> bool {
    if depth == 0 || !file_type.is_some_and(|t| t.is_dir()) {
        return false;
    }
    matches!(
        name.to_string_lossy().as_ref(),
        ".git"
            | ".vox"
            | "target"
            | "node_modules"
            | "dist"
            | "build"
            | ".venv"
            | "__pycache__"
            | ".next"
            | "coverage"
            | "vendor"
            | "third_party"
            | "patches"
    )
}

/// Group `items` under one `### <top-level module>` heading per first path segment (or the
/// first two for `crates/` / `packages/` / `apps/` monorepo layouts), sorted by group name.
fn module_group(rel_path: &str) -> String {
    let mut segs = rel_path.split('/');
    let first = segs.next().unwrap_or("");
    if matches!(first, "crates" | "packages" | "apps" | "services" | "libs")
        && let Some(second) = segs.next()
        && rel_path.matches('/').count() >= 2
    {
        return format!("{first}/{second}");
    }
    if rel_path.contains('/') {
        first.to_string()
    } else {
        "(root)".to_string()
    }
}

pub(crate) fn escape_cell(s: &str) -> String {
    s.replace('\r', "")
        .replace('\n', " ")
        .replace('|', "\\|")
        .trim()
        .to_string()
}

/// Markdown link to a repo-relative source span. `up` is how many directories the page sits below
/// the repo root (`docs/wiki/x.md` → 2, `docs/src/openwiki/x.md` → 3).
pub(crate) fn anchor_markdown(
    rel_path: &str,
    start_line: usize,
    end_line: usize,
    up: usize,
) -> String {
    let norm = rel_path.replace('\\', "/");
    let prefix = "../".repeat(up);
    if end_line > start_line {
        format!("[`{norm}#L{start_line}-L{end_line}`]({prefix}{norm}#L{start_line}-L{end_line})")
    } else {
        format!("[`{norm}#L{start_line}`]({prefix}{norm}#L{start_line})")
    }
}

fn diagram_id(raw: &str) -> String {
    let mut out: String = raw
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '_' })
        .collect();
    if out.is_empty() || out.chars().next().is_some_and(|c| c.is_ascii_digit()) {
        out.insert(0, 'n');
    }
    out
}

fn finish_diagram(mut body: String) -> Result<String, String> {
    body.push_str("}\n");
    let report = vox_diagram::check(&body);
    if !report.valid {
        return Err(format!(
            "VoxDiagram validation failed: {:?}",
            report.diagnostics
        ));
    }
    Ok(body)
}

/// Extract polyglot 5-layer architectural facts from any repository root deterministically.
pub fn extract_polyglot_wiki_snapshot(repo_root: &Path) -> PolyglotWikiSnapshot {
    extract_polyglot_wiki_snapshot_for_paths(repo_root, None)
}

/// Extract polyglot 5-layer architectural facts, optionally restricted to an explicit set of
/// normalized repo-relative paths (`only_rel_paths`). When `Some`, skips walking the whole tree.
pub fn extract_polyglot_wiki_snapshot_for_paths(
    repo_root: &Path,
    only_rel_paths: Option<&BTreeSet<String>>,
) -> PolyglotWikiSnapshot {
    let repo_name = repo_root
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "repository".to_string());

    let mut stacks: BTreeSet<String> = BTreeSet::new();
    let mut modules: Vec<PolyglotModuleRecord> = Vec::new();
    let mut interfaces: Vec<PolyglotSymbolAnchor> = Vec::new();
    let mut schemas: Vec<PolyglotSymbolAnchor> = Vec::new();
    let mut gui_surfaces: Vec<PolyglotSymbolAnchor> = Vec::new();
    let mut workflows: Vec<PolyglotSymbolAnchor> = Vec::new();

    let parse_layers =
        only_rel_paths.is_none_or(|allowed| allowed.contains("docs/src/architecture/layers.toml"));
    if parse_layers
        && let Ok(raw_layers) =
            fs::read_to_string(repo_root.join("docs/src/architecture/layers.toml"))
    {
        stacks.insert("Rust/Cargo".to_string());
        for entry in parse_layers_toml(&raw_layers) {
            if entry.name == "workspace-hack" {
                continue;
            }
            modules.push(PolyglotModuleRecord {
                name: entry.name,
                stack: "Rust/Cargo".to_string(),
                manifest_rel: "docs/src/architecture/layers.toml".to_string(),
                summary: format!("Layer {} ({})", entry.layer, entry.kind),
                start_line: 1,
                end_line: 1,
            });
        }
    }

    let pages_rel = format!("{}/", openwiki_pages_rel(repo_root));
    let mut files: Vec<(String, PathBuf)> = Vec::new();
    if let Some(allowed) = only_rel_paths {
        let Ok(canon_root) = repo_root.canonicalize() else {
            return PolyglotWikiSnapshot::default();
        };
        for raw_rel in allowed {
            let rel = raw_rel.trim().replace('\\', "/");
            let rel_path = Path::new(&rel);
            let safe_rel = !rel.is_empty()
                && !rel_path.is_absolute()
                && !rel_path.components().any(|c| {
                    matches!(
                        c,
                        std::path::Component::ParentDir
                            | std::path::Component::RootDir
                            | std::path::Component::Prefix(_)
                    )
                });
            if !safe_rel || rel.starts_with(&pages_rel) || rel.starts_with("docs/src/archive/") {
                continue;
            }
            let path = repo_root.join(&rel);
            let no_symlink_escape = path
                .canonicalize()
                .is_ok_and(|canon| canon.starts_with(&canon_root));
            if path.is_file() && no_symlink_escape {
                files.push((rel, path));
            }
        }
    } else {
        let walker = ignore::WalkBuilder::new(repo_root)
            .hidden(false)
            .git_ignore(true)
            .git_global(false)
            .git_exclude(false)
            .parents(false)
            .follow_links(false)
            .filter_entry(|e| !is_ignored_dir_name(e.depth(), e.file_type(), e.file_name()))
            .build();
        for entry in walker.flatten() {
            if !entry.file_type().is_some_and(|t| t.is_file()) {
                continue;
            }
            let path = entry.path().to_path_buf();
            let rel = path
                .strip_prefix(repo_root)
                .unwrap_or(&path)
                .to_string_lossy()
                .replace('\\', "/");
            if rel.starts_with(&pages_rel) || rel.starts_with("docs/src/archive/") {
                continue;
            }
            files.push((rel, path));
        }
    }
    files.sort_by(|a, b| a.0.cmp(&b.0));

    let re_sql =
        Regex::new(r"(?i)^\s*create\s+table\s+(?:if\s+not\s+exists\s+)?([a-zA-Z0-9_`\.]+)").ok();
    let re_ts_iface = Regex::new(r"^\s*export\s+(?:interface|type)\s+([A-Za-z0-9_]+)").ok();
    let re_ts_fn = Regex::new(r"^\s*export\s+(?:async\s+)?function\s+([A-Za-z0-9_]+)").ok();
    let re_ts_comp =
        Regex::new(r"^\s*export\s+(?:default\s+)?(?:function|const)\s+([A-Z][A-Za-z0-9_]+)").ok();
    let re_py_fn = Regex::new(r"^\s*(?:async\s+)?def\s+([a-zA-Z_][a-zA-Z0-9_]*)").ok();
    let re_py_cls = Regex::new(r"^\s*class\s+([A-Z][a-zA-Z0-9_]*)").ok();
    let re_go_fn = Regex::new(r"^\s*func\s+(?:\([^)]+\)\s*)?([A-Z][A-Za-z0-9_]*)\s*\(").ok();
    let re_go_struct = Regex::new(r"^\s*type\s+([A-Z][A-Za-z0-9_]*)\s+(?:struct|interface)\b").ok();
    let re_http_route = Regex::new(r#"(?i)(?:\.route|app\.(?:get|post|put|delete)|router\.(?:get|post)|http\.HandleFunc)\s*\(\s*["']([^"']+)["']"#).ok();
    let re_vox_wf =
        Regex::new(r"^\s*(workflow|actor|activity|fn|type|@table)\s+([A-Za-z_][A-Za-z0-9_]*)").ok();

    for (rel, path) in files {
        let Ok(content) = vox_bounded_fs::read_utf8_path_capped(&path) else {
            continue;
        };
        let file_name = Path::new(&rel)
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("");
        let ext = Path::new(&rel)
            .extension()
            .and_then(|e| e.to_str())
            .unwrap_or("");

        // Manifest detection (Layer 1)
        if file_name == "Cargo.toml" && !rel.contains("/target/") {
            stacks.insert("Rust/Cargo".to_string());
            if let Some(pkg) = parse_toml_name(&content)
                && !modules
                    .iter()
                    .any(|m| m.name == pkg && m.stack == "Rust/Cargo")
            {
                modules.push(PolyglotModuleRecord {
                    name: pkg,
                    stack: "Rust/Cargo".to_string(),
                    manifest_rel: rel.clone(),
                    summary: "Cargo crate/package".to_string(),
                    start_line: 1,
                    end_line: content.lines().count().min(12),
                });
            }
        } else if file_name == "package.json" {
            stacks.insert("TypeScript/Node".to_string());
            if let Ok(val) = serde_json::from_str::<serde_json::Value>(&content) {
                let pkg = val
                    .get("name")
                    .and_then(|v| v.as_str())
                    .unwrap_or("node-package")
                    .to_string();
                modules.push(PolyglotModuleRecord {
                    name: pkg,
                    stack: "TypeScript/Node".to_string(),
                    manifest_rel: rel.clone(),
                    summary: "Node/TypeScript package".to_string(),
                    start_line: 1,
                    end_line: content.lines().count().min(20),
                });
            }
        } else if file_name == "pyproject.toml" {
            stacks.insert("Python".to_string());
            let pkg = parse_toml_name(&content).unwrap_or_else(|| "python-package".to_string());
            modules.push(PolyglotModuleRecord {
                name: pkg,
                stack: "Python".to_string(),
                manifest_rel: rel.clone(),
                summary: "Python pyproject package".to_string(),
                start_line: 1,
                end_line: content.lines().count().min(15),
            });
        } else if file_name == "go.mod" {
            stacks.insert("Go".to_string());
            let mod_name = content
                .lines()
                .find_map(|l| {
                    l.trim()
                        .strip_prefix("module ")
                        .map(|s| s.trim().to_string())
                })
                .unwrap_or_else(|| "go-module".to_string());
            modules.push(PolyglotModuleRecord {
                name: mod_name,
                stack: "Go".to_string(),
                manifest_rel: rel.clone(),
                summary: "Go module".to_string(),
                start_line: 1,
                end_line: content.lines().count().min(10),
            });
        } else if file_name == "Vox.toml" {
            stacks.insert("Vox".to_string());
            let pkg = parse_toml_name(&content).unwrap_or_else(|| "vox-project".to_string());
            modules.push(PolyglotModuleRecord {
                name: pkg,
                stack: "Vox".to_string(),
                manifest_rel: rel.clone(),
                summary: "Vox workspace package".to_string(),
                start_line: 1,
                end_line: content.lines().count().min(15),
            });
        }

        // Layer 5 CI workflows & runbooks
        if (rel.starts_with(".github/workflows/") && (ext == "yml" || ext == "yaml"))
            || (rel.starts_with("scripts/") && matches!(ext, "vox" | "sh" | "ps1"))
        {
            let lines_len = content.lines().count().max(1);
            let title = content
                .lines()
                .find_map(|l| {
                    l.trim()
                        .strip_prefix("name:")
                        .map(|s| s.trim().trim_matches('"').to_string())
                })
                .unwrap_or_else(|| file_name.to_string());
            workflows.push(PolyglotSymbolAnchor {
                layer: 5,
                kind: if rel.starts_with("scripts/") {
                    "runbook"
                } else {
                    "ci_workflow"
                }
                .to_string(),
                stack: "Automation".to_string(),
                name: title,
                signature: rel.clone(),
                rel_path: rel.clone(),
                start_line: 1,
                end_line: lines_len.min(40),
                doc_summary: "Repository automation or runbook definition".to_string(),
            });
        }

        match ext {
            "rs" => {
                stacks.insert("Rust/Cargo".to_string());
                if !rel.contains("/tests/") {
                    scan_rust_file_with_graph_reader(&content, &rel, &mut interfaces, &mut schemas);
                }
                scan_http_routes(
                    &content,
                    &rel,
                    "Rust/Cargo",
                    &re_http_route,
                    &mut interfaces,
                );
            }
            "ts" | "tsx" | "js" | "jsx" => {
                stacks.insert("TypeScript/Node".to_string());
                scan_ts_file_with_graph_reader(
                    &content,
                    &rel,
                    ext,
                    &re_ts_iface,
                    &re_ts_fn,
                    &re_ts_comp,
                    &re_http_route,
                    &mut interfaces,
                    &mut schemas,
                    &mut gui_surfaces,
                );
            }
            "py" => {
                stacks.insert("Python".to_string());
                scan_py_file_with_graph_reader(
                    &content,
                    &rel,
                    &re_py_fn,
                    &re_py_cls,
                    &re_http_route,
                    &mut interfaces,
                    &mut schemas,
                );
            }
            "go" => {
                stacks.insert("Go".to_string());
                scan_go_file_with_graph_reader(
                    &content,
                    &rel,
                    &re_go_fn,
                    &re_go_struct,
                    &re_http_route,
                    &mut interfaces,
                    &mut schemas,
                );
            }
            "sql" => {
                stacks.insert("SQL".to_string());
                let before = schemas.len();
                scan_sql_file_with_graph_reader(&content, &rel, &re_sql, &mut schemas);
                annotate_sql_references(&content, &rel, &mut schemas[before..]);
            }
            "vox" => {
                stacks.insert("Vox".to_string());
                scan_vox_file_with_graph_reader(
                    &content,
                    &rel,
                    &re_vox_wf,
                    &mut interfaces,
                    &mut schemas,
                    &mut gui_surfaces,
                    &mut workflows,
                );
            }
            _ => {}
        }
    }

    modules.sort_by(|a, b| a.stack.cmp(&b.stack).then_with(|| a.name.cmp(&b.name)));
    for list in [
        &mut interfaces,
        &mut schemas,
        &mut gui_surfaces,
        &mut workflows,
    ] {
        list.sort_by(|a, b| {
            a.rel_path
                .cmp(&b.rel_path)
                .then_with(|| a.start_line.cmp(&b.start_line))
                .then_with(|| a.name.cmp(&b.name))
        });
        list.dedup_by(|a, b| {
            a.rel_path == b.rel_path && a.name == b.name && a.start_line == b.start_line
        });
    }

    // Materialize Code <-> Doc <-> Decision cross-edges and Leiden communities
    let mut all_extracted_nodes = Vec::new();
    for anchor in interfaces
        .iter()
        .chain(schemas.iter())
        .chain(gui_surfaces.iter())
        .chain(workflows.iter())
    {
        all_extracted_nodes.push(vox_graph_reader::ast::ExtractedNode {
            id: format!("{}::{}", anchor.rel_path, anchor.name),
            label: anchor.name.clone(),
            kind: anchor.kind.clone(),
            start_line: Some(anchor.start_line),
            end_line: Some(anchor.end_line),
            signature: Some(anchor.signature.clone()),
            doc_summary: if anchor.doc_summary.is_empty() {
                None
            } else {
                Some(anchor.doc_summary.clone())
            },
        });
    }

    let mut doc_files = Vec::new();
    let walker_docs = ignore::WalkBuilder::new(repo_root)
        .hidden(false)
        .git_ignore(true)
        .git_global(false)
        .git_exclude(false)
        .parents(false)
        .follow_links(false)
        .filter_entry(|e| !is_ignored_dir_name(e.depth(), e.file_type(), e.file_name()))
        .build();
    for entry in walker_docs.flatten() {
        if !entry.file_type().is_some_and(|t| t.is_file()) {
            continue;
        }
        let p = entry.path();
        if let Some(ext) = p.extension().and_then(|e| e.to_str())
            && (ext == "md" || ext == "mdx")
        {
            let rel = p
                .strip_prefix(repo_root)
                .unwrap_or(p)
                .to_string_lossy()
                .replace('\\', "/");
            if !rel.starts_with(&pages_rel)
                && !rel.starts_with("docs/src/archive/")
                && let Ok(c) = vox_bounded_fs::read_utf8_path_capped(p)
            {
                doc_files.push((rel, c));
            }
        }
    }

    let cross_edges =
        vox_graph_reader::polyglot::materialize_cross_edges(&all_extracted_nodes, &doc_files);
    let cross_edge_count = cross_edges.len();

    let cluster_nodes: Vec<vox_graph_reader::cluster::ClusterNode> = all_extracted_nodes
        .iter()
        .map(|n| vox_graph_reader::cluster::ClusterNode {
            id: n.id.clone(),
            label: n.label.clone(),
        })
        .collect();
    let cluster_edges: Vec<vox_graph_reader::cluster::ClusterEdge> = cross_edges
        .iter()
        .map(|e| vox_graph_reader::cluster::ClusterEdge {
            source: e.source.clone(),
            target: e.target.clone(),
        })
        .collect();
    let leiden_communities =
        vox_graph_reader::cluster::cluster_nodes(&cluster_nodes, &cluster_edges);

    PolyglotWikiSnapshot {
        repo_name,
        detected_stacks: stacks.into_iter().collect(),
        modules,
        interfaces,
        schemas,
        gui_surfaces,
        workflows,
        cross_edge_count,
        leiden_communities,
    }
}

fn parse_toml_name(content: &str) -> Option<String> {
    content.lines().find_map(|line| {
        let trimmed = line.trim();
        let rest = trimmed.strip_prefix("name")?.trim();
        let val = rest
            .strip_prefix('=')?
            .trim()
            .trim_matches('"')
            .trim_matches('\'');
        (!val.is_empty()).then(|| val.to_string())
    })
}

fn scan_http_routes(
    content: &str,
    rel: &str,
    stack: &str,
    re_route: &Option<Regex>,
    interfaces: &mut Vec<PolyglotSymbolAnchor>,
) {
    let Some(re) = re_route else {
        return;
    };
    for (idx, line) in content.lines().enumerate() {
        if let Some(cap) = re.captures(line) {
            let endpoint = cap[1].to_string();
            interfaces.push(PolyglotSymbolAnchor {
                layer: 2,
                kind: "endpoint".to_string(),
                stack: stack.to_string(),
                name: endpoint.clone(),
                signature: line.trim().to_string(),
                rel_path: rel.to_string(),
                start_line: idx + 1,
                end_line: idx + 1,
                doc_summary: format!("Route handler `{endpoint}`"),
            });
        }
    }
}

fn refine_rust_decl_start_and_sig(
    lines: &[&str],
    raw_start: usize,
    raw_end: usize,
    fallback_sig: &str,
) -> (usize, String) {
    if lines.is_empty() || raw_start == 0 || raw_start > lines.len() {
        return (raw_start.max(1), fallback_sig.to_string());
    }
    let end = raw_end.min(lines.len()).max(raw_start);
    let mut idx = raw_start - 1;
    let mut attr_bracket_depth: i32 = 0;
    let mut in_block_comment = false;

    while idx < end {
        let trimmed = lines[idx].trim();
        if in_block_comment {
            if let Some(pos) = trimmed.find("*/") {
                in_block_comment = false;
                let after = trimmed[pos + 2..].trim();
                if after.is_empty() || after.starts_with("//") {
                    idx += 1;
                    continue;
                }
            } else {
                idx += 1;
                continue;
            }
        }
        if attr_bracket_depth > 0 {
            for ch in trimmed.chars() {
                if ch == '[' {
                    attr_bracket_depth += 1;
                } else if ch == ']' {
                    attr_bracket_depth -= 1;
                }
            }
            idx += 1;
            continue;
        }
        if trimmed.is_empty() || trimmed.starts_with("//") {
            idx += 1;
            continue;
        }
        if trimmed.starts_with("/*") {
            if !trimmed.contains("*/") {
                in_block_comment = true;
            }
            idx += 1;
            continue;
        }
        if trimmed.starts_with("#[") {
            let mut depth = 0i32;
            for ch in trimmed.chars() {
                if ch == '[' {
                    depth += 1;
                } else if ch == ']' {
                    depth -= 1;
                }
            }
            if depth > 0 {
                attr_bracket_depth = depth;
            }
            idx += 1;
            continue;
        }
        break;
    }

    let decl_start = if idx < end { idx + 1 } else { raw_start };
    let mut header_parts = Vec::new();
    for line in &lines[decl_start - 1..end] {
        let code_part = line.split("//").next().unwrap_or(line).trim();
        if code_part.is_empty() {
            continue;
        }
        if let Some(before_brace) = code_part.split_once('{').map(|(b, _)| b.trim()) {
            if !before_brace.is_empty() {
                header_parts.push(before_brace);
            }
            break;
        }
        if let Some(before_semi) = code_part.split_once(';').map(|(b, _)| b.trim()) {
            if !before_semi.is_empty() {
                header_parts.push(before_semi);
            }
            break;
        }
        header_parts.push(code_part);
    }
    let joined = header_parts
        .join(" ")
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ");
    let sig = if joined.is_empty() {
        fallback_sig.to_string()
    } else {
        joined
    };
    (decl_start, sig)
}

fn scan_rust_file_with_graph_reader(
    content: &str,
    rel: &str,
    interfaces: &mut Vec<PolyglotSymbolAnchor>,
    schemas: &mut Vec<PolyglotSymbolAnchor>,
) {
    let g = vox_graph_reader::ast::extract_ast_in_module(Path::new(rel), content, rel);
    let lines: Vec<&str> = content.lines().collect();
    let mut extracted_any = false;
    for node in g.nodes {
        if node.kind == "endpoint" {
            continue;
        }
        let is_schema = node.kind == "struct" || node.kind == "enum" || node.kind == "type";
        let layer = if is_schema { 3 } else { 2 };
        let raw_start = node.start_line.unwrap_or(1);
        let end = node.end_line.unwrap_or(raw_start);
        let fallback_sig = node.signature.clone().unwrap_or_else(|| node.label.clone());
        let (start, sig) = refine_rust_decl_start_and_sig(&lines, raw_start, end, &fallback_sig);
        let doc = node.doc_summary.clone().unwrap_or_default();
        let anchor = PolyglotSymbolAnchor {
            layer,
            kind: node.kind.clone(),
            stack: "Rust/Cargo".to_string(),
            name: node.label.clone(),
            signature: sig,
            rel_path: rel.to_string(),
            start_line: start,
            end_line: end,
            doc_summary: doc,
        };
        if layer == 3 {
            schemas.push(anchor);
        } else {
            interfaces.push(anchor);
        }
        extracted_any = true;
    }

    if !extracted_any {
        for sym in crate::pipeline::openwiki::extract_deep_crate_symbols(content, rel) {
            let anchor = PolyglotSymbolAnchor {
                layer: if sym.kind == "struct" || sym.kind == "enum" {
                    3
                } else {
                    2
                },
                kind: sym.kind.clone(),
                stack: "Rust/Cargo".to_string(),
                name: sym.name,
                signature: sym.signature,
                rel_path: rel.to_string(),
                start_line: sym.start_line,
                end_line: sym.end_line,
                doc_summary: sym.doc_summary,
            };
            if anchor.layer == 3 {
                schemas.push(anchor);
            } else {
                interfaces.push(anchor);
            }
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn scan_ts_file_with_graph_reader(
    content: &str,
    rel: &str,
    ext: &str,
    re_iface: &Option<Regex>,
    re_fn: &Option<Regex>,
    re_comp: &Option<Regex>,
    re_route: &Option<Regex>,
    interfaces: &mut Vec<PolyglotSymbolAnchor>,
    schemas: &mut Vec<PolyglotSymbolAnchor>,
    gui_surfaces: &mut Vec<PolyglotSymbolAnchor>,
) {
    let g = vox_graph_reader::ast::extract_ast_in_module(Path::new(rel), content, rel);
    let is_ui =
        ext == "tsx" || ext == "jsx" || rel.contains("/components/") || rel.contains("/pages/");
    let mut extracted_any = false;
    for node in g.nodes {
        if node.kind == "endpoint" {
            continue;
        }
        let start = node.start_line.unwrap_or(1);
        let end = node.end_line.unwrap_or(start);
        let sig = node.signature.clone().unwrap_or_else(|| node.label.clone());
        let doc = node.doc_summary.clone().unwrap_or_default();
        let (layer, kind) = match node.kind.as_str() {
            "trait" | "type" => (3u8, "type".to_string()),
            "struct" => (3u8, "type".to_string()),
            "fn" | "method" => {
                let first_upper = node
                    .label
                    .chars()
                    .next()
                    .is_some_and(|c| c.is_ascii_uppercase());
                if is_ui && first_upper {
                    (4u8, "component".to_string())
                } else {
                    (2u8, "function".to_string())
                }
            }
            _ => {
                let first_upper = node
                    .label
                    .chars()
                    .next()
                    .is_some_and(|c| c.is_ascii_uppercase());
                if is_ui && first_upper {
                    (4u8, "component".to_string())
                } else {
                    (2u8, node.kind.clone())
                }
            }
        };

        let anchor = PolyglotSymbolAnchor {
            layer,
            kind,
            stack: "TypeScript/Node".to_string(),
            name: node.label.clone(),
            signature: sig,
            rel_path: rel.to_string(),
            start_line: start,
            end_line: end,
            doc_summary: if layer == 4 && doc.is_empty() {
                "UI surface or React component".to_string()
            } else {
                doc
            },
        };
        match layer {
            3 => schemas.push(anchor),
            4 => gui_surfaces.push(anchor),
            _ => interfaces.push(anchor),
        }
        extracted_any = true;
    }

    if !extracted_any {
        scan_ts_file(
            content,
            rel,
            ext,
            re_iface,
            re_fn,
            re_comp,
            re_route,
            interfaces,
            schemas,
            gui_surfaces,
        );
    } else {
        scan_http_routes(content, rel, "TypeScript/Node", re_route, interfaces);
    }
}

fn scan_py_file_with_graph_reader(
    content: &str,
    rel: &str,
    re_fn: &Option<Regex>,
    re_cls: &Option<Regex>,
    re_route: &Option<Regex>,
    interfaces: &mut Vec<PolyglotSymbolAnchor>,
    schemas: &mut Vec<PolyglotSymbolAnchor>,
) {
    let g = vox_graph_reader::ast::extract_ast_in_module(Path::new(rel), content, rel);
    let mut extracted_any = false;
    for node in g.nodes {
        if node.kind == "endpoint" {
            continue;
        }
        let start = node.start_line.unwrap_or(1);
        let end = node.end_line.unwrap_or(start);
        let sig = node.signature.clone().unwrap_or_else(|| node.label.clone());
        let doc = node.doc_summary.clone().unwrap_or_default();
        let (layer, kind) = match node.kind.as_str() {
            "struct" => (3u8, "class".to_string()),
            "method" => (2u8, "method".to_string()),
            "fn" => (2u8, "function".to_string()),
            _ => (2u8, node.kind.clone()),
        };
        let anchor = PolyglotSymbolAnchor {
            layer,
            kind,
            stack: "Python".to_string(),
            name: node.label.clone(),
            signature: sig,
            rel_path: rel.to_string(),
            start_line: start,
            end_line: end,
            doc_summary: doc,
        };
        if layer == 3 {
            schemas.push(anchor);
        } else {
            interfaces.push(anchor);
        }
        extracted_any = true;
    }

    if !extracted_any {
        scan_py_file(content, rel, re_fn, re_cls, re_route, interfaces, schemas);
    } else {
        scan_http_routes(content, rel, "Python", re_route, interfaces);
    }
}

fn scan_go_file_with_graph_reader(
    content: &str,
    rel: &str,
    re_fn: &Option<Regex>,
    re_struct: &Option<Regex>,
    re_route: &Option<Regex>,
    interfaces: &mut Vec<PolyglotSymbolAnchor>,
    schemas: &mut Vec<PolyglotSymbolAnchor>,
) {
    let g = vox_graph_reader::ast::extract_ast_in_module(Path::new(rel), content, rel);
    let mut extracted_any = false;
    for node in g.nodes {
        if node.kind == "endpoint" || node.kind == "go-package" {
            continue;
        }
        let start = node.start_line.unwrap_or(1);
        let end = node.end_line.unwrap_or(start);
        let sig = node.signature.clone().unwrap_or_else(|| node.label.clone());
        let doc = node.doc_summary.clone().unwrap_or_default();
        let (layer, kind) = match node.kind.as_str() {
            "struct" | "trait" | "type" => (3u8, node.kind.clone()),
            "fn" | "method" => (2u8, "func".to_string()),
            _ => (2u8, node.kind.clone()),
        };
        let anchor = PolyglotSymbolAnchor {
            layer,
            kind,
            stack: "Go".to_string(),
            name: node.label.clone(),
            signature: sig,
            rel_path: rel.to_string(),
            start_line: start,
            end_line: end,
            doc_summary: doc,
        };
        if layer == 3 {
            schemas.push(anchor);
        } else {
            interfaces.push(anchor);
        }
        extracted_any = true;
    }

    if !extracted_any {
        scan_go_file(
            content, rel, re_fn, re_struct, re_route, interfaces, schemas,
        );
    } else {
        scan_http_routes(content, rel, "Go", re_route, interfaces);
    }
}

fn scan_sql_file_with_graph_reader(
    content: &str,
    rel: &str,
    re_sql: &Option<Regex>,
    schemas: &mut Vec<PolyglotSymbolAnchor>,
) {
    let g = vox_graph_reader::ast::extract_ast_in_module(Path::new(rel), content, rel);
    let mut extracted_any = false;
    for node in g.nodes {
        if node.kind == "sql-table" {
            let start = node.start_line.unwrap_or(1);
            let end = node.end_line.unwrap_or(start);
            let sig = node
                .signature
                .clone()
                .unwrap_or_else(|| format!("CREATE TABLE {}", node.label));
            let doc = node
                .doc_summary
                .clone()
                .unwrap_or_else(|| "SQL table DDL schema".to_string());
            schemas.push(PolyglotSymbolAnchor {
                layer: 3,
                kind: "table".to_string(),
                stack: "SQL".to_string(),
                name: node.label.clone(),
                signature: sig,
                rel_path: rel.to_string(),
                start_line: start,
                end_line: end,
                doc_summary: doc,
            });
            extracted_any = true;
        }
    }

    if !extracted_any {
        scan_sql_file(content, rel, re_sql, schemas);
    }
}

fn scan_vox_file_with_graph_reader(
    content: &str,
    rel: &str,
    re_vox: &Option<Regex>,
    interfaces: &mut Vec<PolyglotSymbolAnchor>,
    schemas: &mut Vec<PolyglotSymbolAnchor>,
    gui_surfaces: &mut Vec<PolyglotSymbolAnchor>,
    workflows: &mut Vec<PolyglotSymbolAnchor>,
) {
    let g = vox_graph_reader::ast::extract_ast_in_module(Path::new(rel), content, rel);
    let mut extracted_any = false;
    for node in g.nodes {
        if node.kind == "endpoint" {
            continue;
        }
        let start = node.start_line.unwrap_or(1);
        let end = node.end_line.unwrap_or(start);
        let sig = node.signature.clone().unwrap_or_else(|| node.label.clone());
        let doc = node.doc_summary.clone().unwrap_or_default();
        let (layer, kind) = match node.kind.as_str() {
            "table" | "type" | "struct" | "enum" => (3u8, node.kind.clone()),
            "component" | "page" | "form" | "routes" => (4u8, "vox_surface".to_string()),
            "workflow" | "actor" | "activity" | "state_machine" => (5u8, node.kind.clone()),
            _ => (2u8, node.kind.clone()),
        };
        let anchor = PolyglotSymbolAnchor {
            layer,
            kind,
            stack: "Vox".to_string(),
            name: node.label.clone(),
            signature: sig,
            rel_path: rel.to_string(),
            start_line: start,
            end_line: end,
            doc_summary: if layer == 4 && doc.is_empty() {
                "Vox reactive UI component or route".to_string()
            } else {
                doc
            },
        };
        match layer {
            3 => schemas.push(anchor),
            4 => gui_surfaces.push(anchor),
            5 => workflows.push(anchor),
            _ => interfaces.push(anchor),
        }
        extracted_any = true;
    }

    if !extracted_any {
        scan_vox_file(
            content,
            rel,
            re_vox,
            interfaces,
            schemas,
            gui_surfaces,
            workflows,
        );
    }
}

#[allow(clippy::too_many_arguments)]
fn scan_ts_file(
    content: &str,
    rel: &str,
    ext: &str,
    re_iface: &Option<Regex>,
    re_fn: &Option<Regex>,
    re_comp: &Option<Regex>,
    re_route: &Option<Regex>,
    interfaces: &mut Vec<PolyglotSymbolAnchor>,
    schemas: &mut Vec<PolyglotSymbolAnchor>,
    gui_surfaces: &mut Vec<PolyglotSymbolAnchor>,
) {
    let is_ui =
        ext == "tsx" || ext == "jsx" || rel.contains("/components/") || rel.contains("/pages/");
    for (idx, line) in content.lines().enumerate() {
        let ln = idx + 1;
        if let Some(re) = re_iface
            && let Some(cap) = re.captures(line)
        {
            schemas.push(PolyglotSymbolAnchor {
                layer: 3,
                kind: "type".to_string(),
                stack: "TypeScript/Node".to_string(),
                name: cap[1].to_string(),
                signature: line.trim().trim_end_matches('{').trim().to_string(),
                rel_path: rel.to_string(),
                start_line: ln,
                end_line: ln,
                doc_summary: String::new(),
            });
        }
        if is_ui
            && let Some(re) = re_comp
            && let Some(cap) = re.captures(line)
        {
            gui_surfaces.push(PolyglotSymbolAnchor {
                layer: 4,
                kind: "component".to_string(),
                stack: "TypeScript/Node".to_string(),
                name: cap[1].to_string(),
                signature: line.trim().trim_end_matches('{').trim().to_string(),
                rel_path: rel.to_string(),
                start_line: ln,
                end_line: ln,
                doc_summary: "UI surface or React component".to_string(),
            });
        } else if let Some(re) = re_fn
            && let Some(cap) = re.captures(line)
        {
            interfaces.push(PolyglotSymbolAnchor {
                layer: 2,
                kind: "function".to_string(),
                stack: "TypeScript/Node".to_string(),
                name: cap[1].to_string(),
                signature: line.trim().trim_end_matches('{').trim().to_string(),
                rel_path: rel.to_string(),
                start_line: ln,
                end_line: ln,
                doc_summary: String::new(),
            });
        }
    }
    scan_http_routes(content, rel, "TypeScript/Node", re_route, interfaces);
}

fn scan_py_file(
    content: &str,
    rel: &str,
    re_fn: &Option<Regex>,
    re_cls: &Option<Regex>,
    re_route: &Option<Regex>,
    interfaces: &mut Vec<PolyglotSymbolAnchor>,
    schemas: &mut Vec<PolyglotSymbolAnchor>,
) {
    for (idx, line) in content.lines().enumerate() {
        let ln = idx + 1;
        if let Some(re) = re_cls
            && let Some(cap) = re.captures(line)
        {
            let name = cap[1].to_string();
            let is_model = line.contains("BaseModel")
                || line.contains("TypedDict")
                || line.contains("SQLModel")
                || idx.checked_sub(1).is_some_and(|prev| {
                    content
                        .lines()
                        .nth(prev)
                        .is_some_and(|p| p.contains("@dataclass"))
                });
            let anchor = PolyglotSymbolAnchor {
                layer: if is_model { 3 } else { 2 },
                kind: if is_model { "model" } else { "class" }.to_string(),
                stack: "Python".to_string(),
                name,
                signature: line.trim().trim_end_matches(':').to_string(),
                rel_path: rel.to_string(),
                start_line: ln,
                end_line: ln,
                doc_summary: String::new(),
            };
            if is_model {
                schemas.push(anchor);
            } else {
                interfaces.push(anchor);
            }
        } else if let Some(re) = re_fn
            && let Some(cap) = re.captures(line)
        {
            let name = cap[1].to_string();
            if !name.starts_with('_') {
                interfaces.push(PolyglotSymbolAnchor {
                    layer: 2,
                    kind: "function".to_string(),
                    stack: "Python".to_string(),
                    name,
                    signature: line.trim().trim_end_matches(':').to_string(),
                    rel_path: rel.to_string(),
                    start_line: ln,
                    end_line: ln,
                    doc_summary: String::new(),
                });
            }
        }
    }
    scan_http_routes(content, rel, "Python", re_route, interfaces);
}

fn scan_go_file(
    content: &str,
    rel: &str,
    re_fn: &Option<Regex>,
    re_struct: &Option<Regex>,
    re_route: &Option<Regex>,
    interfaces: &mut Vec<PolyglotSymbolAnchor>,
    schemas: &mut Vec<PolyglotSymbolAnchor>,
) {
    for (idx, line) in content.lines().enumerate() {
        let ln = idx + 1;
        if let Some(re) = re_struct
            && let Some(cap) = re.captures(line)
        {
            schemas.push(PolyglotSymbolAnchor {
                layer: 3,
                kind: "struct".to_string(),
                stack: "Go".to_string(),
                name: cap[1].to_string(),
                signature: line.trim().trim_end_matches('{').trim().to_string(),
                rel_path: rel.to_string(),
                start_line: ln,
                end_line: ln,
                doc_summary: String::new(),
            });
        } else if let Some(re) = re_fn
            && let Some(cap) = re.captures(line)
        {
            interfaces.push(PolyglotSymbolAnchor {
                layer: 2,
                kind: "func".to_string(),
                stack: "Go".to_string(),
                name: cap[1].to_string(),
                signature: line.trim().trim_end_matches('{').trim().to_string(),
                rel_path: rel.to_string(),
                start_line: ln,
                end_line: ln,
                doc_summary: String::new(),
            });
        }
    }
    scan_http_routes(content, rel, "Go", re_route, interfaces);
}

/// Add foreign-key (`REFERENCES`) relations, extracted by `vox-graph-reader`, to each table
/// anchor's rendered signature (`... → references users, orgs`).
fn annotate_sql_references(content: &str, rel: &str, anchors: &mut [PolyglotSymbolAnchor]) {
    let graph = vox_graph_reader::polyglot::extract_sql_in_module(content, rel);
    for anchor in anchors.iter_mut() {
        let id = format!("sql:{}", anchor.name);
        let mut refs: Vec<String> = graph
            .edges
            .iter()
            .filter(|e| e.kind == "references_table" && e.source == id)
            .map(|e| e.target.trim_start_matches("sql:").to_string())
            .collect();
        refs.sort();
        refs.dedup();
        if !refs.is_empty() {
            anchor.signature = format!("{} → references {}", anchor.signature, refs.join(", "));
        }
    }
}

fn scan_sql_file(
    content: &str,
    rel: &str,
    re_sql: &Option<Regex>,
    schemas: &mut Vec<PolyglotSymbolAnchor>,
) {
    let Some(re) = re_sql else {
        return;
    };
    for (idx, line) in content.lines().enumerate() {
        if let Some(cap) = re.captures(line) {
            schemas.push(PolyglotSymbolAnchor {
                layer: 3,
                kind: "table".to_string(),
                stack: "SQL".to_string(),
                name: cap[1].trim_matches('`').to_string(),
                signature: line.trim().trim_end_matches('(').trim().to_string(),
                rel_path: rel.to_string(),
                start_line: idx + 1,
                end_line: idx + 1,
                doc_summary: "SQL table DDL schema".to_string(),
            });
        }
    }
}

fn scan_vox_file(
    content: &str,
    rel: &str,
    re_vox: &Option<Regex>,
    interfaces: &mut Vec<PolyglotSymbolAnchor>,
    schemas: &mut Vec<PolyglotSymbolAnchor>,
    gui_surfaces: &mut Vec<PolyglotSymbolAnchor>,
    workflows: &mut Vec<PolyglotSymbolAnchor>,
) {
    for (idx, line) in content.lines().enumerate() {
        let ln = idx + 1;
        let trimmed = line.trim();
        if trimmed.starts_with("@island")
            || trimmed.starts_with("component ")
            || trimmed.starts_with("page ")
        {
            let name = trimmed
                .split_whitespace()
                .nth(1)
                .unwrap_or("surface")
                .trim_matches(|c: char| !c.is_ascii_alphanumeric() && c != '_');
            gui_surfaces.push(PolyglotSymbolAnchor {
                layer: 4,
                kind: "vox_surface".to_string(),
                stack: "Vox".to_string(),
                name: name.to_string(),
                signature: trimmed.trim_end_matches('{').trim().to_string(),
                rel_path: rel.to_string(),
                start_line: ln,
                end_line: ln,
                doc_summary: "Vox reactive UI component or route".to_string(),
            });
            continue;
        }
        if let Some(re) = re_vox
            && let Some(cap) = re.captures(line)
        {
            let kw = &cap[1];
            let name = cap[2].to_string();
            let anchor = PolyglotSymbolAnchor {
                layer: match kw {
                    "@table" | "type" => 3,
                    "workflow" | "actor" | "activity" => 5,
                    _ => 2,
                },
                kind: kw.to_string(),
                stack: "Vox".to_string(),
                name,
                signature: trimmed.trim_end_matches('{').trim().to_string(),
                rel_path: rel.to_string(),
                start_line: ln,
                end_line: ln,
                doc_summary: String::new(),
            };
            match anchor.layer {
                3 => schemas.push(anchor),
                5 => workflows.push(anchor),
                _ => interfaces.push(anchor),
            }
        }
    }
}

fn render_okf_frontmatter(title: &str, description: &str, topic: &str, domain: &str) -> String {
    format!(
        "---\n\
         title: \"{title}\"\n\
         description: \"{description}\"\n\
         category: \"Architecture SSOTs\"\n\
         status: \"current\"\n\
         topic: \"{topic}\"\n\
         domain: \"{domain}\"\n\
         authorship: \"llm-generated\"\n\
         authorship_model: \"vox-openwiki-v7.9\"\n\
         training_eligible: false\n\
         ---\n"
    )
}

pub(crate) fn render_symbol_table(
    items: &[PolyglotSymbolAnchor],
    empty_note: &str,
    up: usize,
) -> String {
    if items.is_empty() {
        return format!("{empty_note}\n");
    }
    let mut groups: BTreeMap<String, Vec<&PolyglotSymbolAnchor>> = BTreeMap::new();
    for item in items {
        groups
            .entry(module_group(&item.rel_path))
            .or_default()
            .push(item);
    }
    let mut out = String::new();
    for (group, rows) in groups {
        out.push_str(&format!(
            "### `{}` ({})\n\n",
            escape_cell(&group),
            rows.len()
        ));
        out.push_str("| Stack | Kind | Symbol | Signature | Source |\n|---|---|---|---|---|\n");
        for item in rows {
            out.push_str(&format!(
                "| `{}` | `{}` | `{}` | `{}` | {} |\n",
                escape_cell(&item.stack),
                escape_cell(&item.kind),
                escape_cell(&item.name),
                escape_cell(&item.signature),
                anchor_markdown(&item.rel_path, item.start_line, item.end_line, up)
            ));
        }
        out.push('\n');
    }
    out
}

/// Above this many rows a layer's table is split into one sub-page per module group, and the
/// layer page keeps only a rollup index (hierarchical, deterministic, no silent truncation).
const INLINE_ROW_LIMIT: usize = 400;

fn group_slug(group: &str) -> String {
    group
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '-' || c == '.' {
                c
            } else {
                '_'
            }
        })
        .collect()
}

/// Static facts about one layer used when splitting its table into sub-pages.
struct SectionMeta<'a> {
    stem: &'a str,
    repo_name: &'a str,
    topic: &'a str,
    domain: &'a str,
    /// Directories between the layer page and the repo root (see [`anchor_markdown`]).
    up: usize,
}

/// Render a layer's symbol table; when it exceeds [`INLINE_ROW_LIMIT`] emit per-group
/// sub-pages `<stem>/<group>.md` into `sub_pages` and return a rollup index with links.
fn render_symbol_section(
    items: &[PolyglotSymbolAnchor],
    empty_note: &str,
    meta: &SectionMeta<'_>,
    sub_pages: &mut Vec<OpenWikiPageSpec>,
) -> String {
    let SectionMeta {
        stem,
        repo_name,
        topic,
        domain,
        up,
    } = *meta;
    if items.len() <= INLINE_ROW_LIMIT {
        return render_symbol_table(items, empty_note, up)
            .trim_end()
            .to_string();
    }
    let mut groups: BTreeMap<String, Vec<PolyglotSymbolAnchor>> = BTreeMap::new();
    for item in items {
        groups
            .entry(module_group(&item.rel_path))
            .or_default()
            .push(item.clone());
    }
    let mut index = format!(
        "{} symbols across {} modules; detail tables live in per-module pages.\n\n| Module | Symbols | Detail |\n|---|---|---|\n",
        items.len(),
        groups.len()
    );
    for (group, rows) in &groups {
        let slug = group_slug(group);
        let rel = format!("{stem}/{slug}.md");
        index.push_str(&format!(
            "| `{}` | {} | [{}](./{rel}) |\n",
            escape_cell(group),
            rows.len(),
            escape_cell(&format!("{stem}/{slug}"))
        ));
        let table = render_symbol_table(rows, empty_note, up + 1)
            .trim_end()
            .to_string();
        let region_id = format!("{stem}-{slug}")
            .to_ascii_lowercase()
            .replace(['.', '_'], "-");
        let summary = format!(
            "This detail page lists every extracted symbol that {repo_name} defines under the module group {group}, including its implementation stack, kind, canonical signature, and exact source line anchor. The table sits inside a deterministic auto-fence that rebuilds whenever code changes, so contributors and coding agents can verify behavior against live definitions instead of stale prose, while human notes outside the fence remain untouched."
        );
        let spec = build_page(
            &rel,
            &format!("{repo_name} — {stem} — {group}"),
            &format!("Source-anchored symbols for module group {group} in {repo_name}."),
            topic,
            domain,
            &summary,
            vec![(region_id.as_str(), table)],
        );
        sub_pages.push(spec);
    }
    index.trim_end().to_string()
}

fn render_layer_diagram(hub_label: &str, labels: &[String]) -> Result<String, String> {
    let mut body = String::from("graph {\n    direction: down\n");
    body.push_str(&format!(
        "    node hub: \"{}\"\n",
        hub_label.replace('"', "'")
    ));
    let mut seen = BTreeSet::from(["hub".to_string()]);
    for label in labels.iter().take(12) {
        let id = diagram_id(label);
        if seen.insert(id.clone()) {
            let safe = label.replace('"', "'");
            body.push_str(&format!("    node {id}: \"{safe}\"\n"));
            body.push_str(&format!("    hub -> {id}\n"));
        }
    }
    if labels.len() > 12 {
        body.push_str(&format!(
            "    node more: \"... +{} more (see tables)\"\n    hub -> more\n",
            labels.len() - 12
        ));
    }
    finish_diagram(body)
}

/// Render all OKF-compliant OpenWiki pages (`README.md` + 5 system layers, plus per-module
/// detail sub-pages for layers too large to inline), assuming pages live two directories below
/// the repo root (`docs/wiki/`, `docs/openwiki/`).
pub fn render_polyglot_openwiki_pages(
    snapshot: &PolyglotWikiSnapshot,
) -> Result<Vec<OpenWikiPageSpec>, String> {
    render_polyglot_openwiki_pages_at(snapshot, 2)
}

/// Like [`render_polyglot_openwiki_pages`], with `up` = directories between the pages and the
/// repo root so source anchors resolve (`docs/src/openwiki/` → 3).
pub fn render_polyglot_openwiki_pages_at(
    snapshot: &PolyglotWikiSnapshot,
    up: usize,
) -> Result<Vec<OpenWikiPageSpec>, String> {
    let stacks_text = if snapshot.detected_stacks.is_empty() {
        "Polyglot".to_string()
    } else {
        snapshot.detected_stacks.join(", ")
    };

    let hub_diagram = render_layer_diagram(
        &format!("{} (5-Layer OpenWiki)", snapshot.repo_name),
        &[
            "Layer 1: Architecture & Modules".to_string(),
            "Layer 2: CLI, HTTP & API Interfaces".to_string(),
            "Layer 3: Data Models & Schemas".to_string(),
            "Layer 4: GUI & Frontend Surfaces".to_string(),
            "Layer 5: Workflows & Runbooks".to_string(),
        ],
    )?;

    let cross_edges_part = if snapshot.cross_edge_count > 0 {
        format!(" · **Cross-Edges:** {}", snapshot.cross_edge_count)
    } else {
        String::new()
    };
    let overview_region = format!(
        "- **Repository:** `{}`\n- **Detected Stacks:** {}\n- **Modules:** {} · **Interfaces:** {} · **Schemas:** {} · **GUI Surfaces:** {} · **Workflows:** {}{}",
        snapshot.repo_name,
        stacks_text,
        snapshot.modules.len(),
        snapshot.interfaces.len(),
        snapshot.schemas.len(),
        snapshot.gui_surfaces.len(),
        snapshot.workflows.len(),
        cross_edges_part
    );
    let diagram_region = format!("```vox-diagram\n{hub_diagram}```");
    let layers_index_region = "\
| Layer | Wiki Page | Coverage |\n\
|---|---|---|\n\
| Layer 1 | [Architecture & Module Topology](./architecture-topology.md) | Packages, workspaces, crates, modules |\n\
| Layer 2 | [CLI, HTTP, MCP & API Interfaces](./interfaces-and-apis.md) | Endpoints, commands, exported functions |\n\
| Layer 3 | [Data Models & SQL/VoxDb Schemas](./data-models-and-schemas.md) | SQL tables, structs, typed models |\n\
| Layer 4 | [GUI / Frontend Surfaces & Flows](./gui-surfaces-and-flows.md) | Components, views, reactive surfaces |\n\
| Layer 5 | [Workflows, Actors & Runbooks](./workflows-and-runbooks.md) | CI pipelines, actors, automation scripts |"
        .to_string();

    let mut pages = Vec::new();
    pages.push(build_page(
        "README.md",
        &format!("{} OpenWiki Hub", snapshot.repo_name),
        &format!("Five-layer OpenWiki documentation hub and module map for {}.", snapshot.repo_name),
        "doc-pipeline",
        "documentation",
        &format!(
            "This OpenWiki hub indexes the deterministic architecture, interface, schema, frontend surface, and workflow documentation for {}. Automatically synchronized machine-readable regions reside inside explicit auto-fences so verified code locations, source line anchors, package manifests, cross-layer relationships, and VoxDiagram topologies stay current across repository updates while human engineering rationale remains completely preserved.",
            snapshot.repo_name
        ),
        vec![
            ("repo-overview", overview_region),
            ("wiki-overview-diagram", diagram_region),
            ("wiki-layers-index", layers_index_region),
        ],
    ));

    let mod_labels: Vec<String> = snapshot.modules.iter().map(|m| m.name.clone()).collect();
    let l1_diag = format!(
        "```vox-diagram\n{}```",
        render_layer_diagram(&format!("{} Modules", snapshot.repo_name), &mod_labels)?
    );
    let mut mod_table = if snapshot.modules.is_empty() {
        "No package manifests detected yet.\n".to_string()
    } else {
        let mut t = String::from("| Module | Stack | Role | Manifest |\n|---|---|---|---|\n");
        for m in snapshot.modules.iter() {
            t.push_str(&format!(
                "| `{}` | `{}` | {} | {} |\n",
                escape_cell(&m.name),
                escape_cell(&m.stack),
                escape_cell(&m.summary),
                anchor_markdown(&m.manifest_rel, m.start_line, m.end_line, up)
            ));
        }
        t
    };
    mod_table = mod_table.trim_end().to_string();
    pages.push(build_page(
        "architecture-topology.md",
        &format!("{} — Layer 1: Architecture & Module Topology", snapshot.repo_name),
        &format!("Detected stacks, workspace manifests, and package topology for {}.", snapshot.repo_name),
        "search-retrieval",
        "knowledge",
        &format!(
            "Layer 1 documents the top-level structural topology of {} spanning {} across workspaces, packages, and system modules. Every detected Rust crate, Node package, Python module, Go module, or Vox workspace manifest is anchored directly to its authoritative manifest file and rendered as a validated VoxDiagram topology graph so contributors can inspect module boundaries before diving into source files.",
            snapshot.repo_name, stacks_text
        ),
        vec![
            ("layer1-topology-diagram", l1_diag),
            ("layer1-modules-table", mod_table),
        ],
    ));

    let l2_labels: Vec<String> = snapshot.interfaces.iter().map(|s| s.name.clone()).collect();
    let l2_diag = format!(
        "```vox-diagram\n{}```",
        render_layer_diagram("Layer 2 Interfaces & Endpoints", &l2_labels)?
    );
    let mut sub_pages: Vec<OpenWikiPageSpec> = Vec::new();
    let l2_tbl = render_symbol_section(
        &snapshot.interfaces,
        "No public API endpoints or exported interface functions extracted.",
        &SectionMeta {
            stem: "interfaces-and-apis",
            repo_name: &snapshot.repo_name,
            topic: "cli-surface",
            domain: "platform",
            up,
        },
        &mut sub_pages,
    );
    pages.push(build_page(
        "interfaces-and-apis.md",
        &format!("{} — Layer 2: CLI, HTTP, MCP & API Interfaces", snapshot.repo_name),
        &format!("Source-anchored public functions, CLI commands, and HTTP/API routes in {}.", snapshot.repo_name),
        "cli-surface",
        "platform",
        &format!(
            "Layer 2 catalogs the exported programmatic functions, CLI commands, trait contracts, and HTTP or API endpoints discovered across {}. Each documented interface entry records its implementation language stack, canonical type signature, and exact line-range source anchor so human developers and autonomous coding agents verify behavior against live repository definitions instead of stale assumptions.",
            snapshot.repo_name
        ),
        vec![
            ("layer2-interface-diagram", l2_diag),
            ("layer2-endpoints-and-symbols", l2_tbl),
        ],
    ));

    let l3_labels: Vec<String> = snapshot.schemas.iter().map(|s| s.name.clone()).collect();
    let l3_diag = format!(
        "```vox-diagram\n{}```",
        render_layer_diagram("Layer 3 Data Models & Schemas", &l3_labels)?
    );
    let l3_tbl = render_symbol_section(
        &snapshot.schemas,
        "No SQL tables or typed data model definitions extracted.",
        &SectionMeta {
            stem: "data-models-and-schemas",
            repo_name: &snapshot.repo_name,
            topic: "database",
            domain: "data",
            up,
        },
        &mut sub_pages,
    );
    pages.push(build_page(
        "data-models-and-schemas.md",
        &format!("{} — Layer 3: Data Models & SQL/VoxDb Schemas", snapshot.repo_name),
        &format!("Database tables, typed structs, interfaces, and data schemas in {}.", snapshot.repo_name),
        "database",
        "data",
        &format!(
            "Layer 3 summarizes persistent SQL DDL tables alongside core domain data structures in {} across Rust structs and enums, TypeScript interfaces and types, Python data models, Go structs, and Vox table definitions. Tracking schema sources and field contracts inside deterministic auto-fences highlights structural drift immediately whenever migrations or serialized payload definitions evolve.",
            snapshot.repo_name
        ),
        vec![
            ("layer3-schema-diagram", l3_diag),
            ("layer3-models-and-tables", l3_tbl),
        ],
    ));

    let l4_labels: Vec<String> = snapshot
        .gui_surfaces
        .iter()
        .map(|s| s.name.clone())
        .collect();
    let l4_diag = format!(
        "```vox-diagram\n{}```",
        render_layer_diagram("Layer 4 GUI & Frontend Surfaces", &l4_labels)?
    );
    let l4_tbl = render_symbol_section(
        &snapshot.gui_surfaces,
        "No frontend UI components or interactive views detected.",
        &SectionMeta {
            stem: "gui-surfaces-and-flows",
            repo_name: &snapshot.repo_name,
            topic: "desktop-app",
            domain: "gui",
            up,
        },
        &mut sub_pages,
    );
    pages.push(build_page(
        "gui-surfaces-and-flows.md",
        &format!("{} — Layer 4: GUI & Frontend Surfaces", snapshot.repo_name),
        &format!("Extracted UI components, pages, views, and frontend surfaces in {}.", snapshot.repo_name),
        "desktop-app",
        "gui",
        &format!(
            "Layer 4 maps user-facing presentation components, React or TSX views, dashboard panels, and Vox reactive UI islands across {}. Maintaining a deterministic, source-anchored inventory of rendered surfaces and component coordinates enables frontend contributors, design reviewers, and visual auditing tools to trace rendered application behavior directly back to exact implementation modules.",
            snapshot.repo_name
        ),
        vec![
            ("layer4-surface-diagram", l4_diag),
            ("layer4-surfaces-table", l4_tbl),
        ],
    ));

    let l5_labels: Vec<String> = snapshot.workflows.iter().map(|s| s.name.clone()).collect();
    let l5_diag = format!(
        "```vox-diagram\n{}```",
        render_layer_diagram("Layer 5 Workflows & Runbooks", &l5_labels)?
    );
    let l5_tbl = render_symbol_section(
        &snapshot.workflows,
        "No durable workflows, CI pipelines, or operational runbooks detected.",
        &SectionMeta {
            stem: "workflows-and-runbooks",
            repo_name: &snapshot.repo_name,
            topic: "durable-workflows",
            domain: "runtime",
            up,
        },
        &mut sub_pages,
    );
    pages.push(build_page(
        "workflows-and-runbooks.md",
        &format!("{} — Layer 5: Workflows, Actors & Runbooks", snapshot.repo_name),
        &format!("CI workflows, durable actor pipelines, and operational runbooks in {}.", snapshot.repo_name),
        "durable-workflows",
        "runtime",
        &format!(
            "Layer 5 inventories durable workflows, actor definitions, continuous integration pipelines, and repository operational runbooks within {}. Keeping workflow entrypoints, job manifests, and automation helpers source-anchored inside deterministic fences ensures operators and coding agents always locate executable pipeline definitions without relying on unverified manual links or stale instructions.",
            snapshot.repo_name
        ),
        vec![
            ("layer5-workflow-diagram", l5_diag),
            ("layer5-workflows-table", l5_tbl),
        ],
    ));

    pages.extend(sub_pages);
    Ok(pages)
}

fn build_page(
    rel_path: &str,
    title: &str,
    description: &str,
    topic: &str,
    domain: &str,
    summary_text: &str,
    auto_regions: Vec<(&str, String)>,
) -> OpenWikiPageSpec {
    let mut md = render_okf_frontmatter(title, description, topic, domain);
    md.push_str(&format!(
        "\n# {title}\n\n<!-- kb:summary -->\n{summary_text}\n<!-- /kb:summary -->\n"
    ));

    let mut regions_map = BTreeMap::new();
    for (id, body) in auto_regions {
        let heading = id.replace('-', " ");
        md.push_str(&format!("\n## {heading}\n\n<!-- openwiki:auto:start id=\"{id}\" -->\n{body}\n<!-- openwiki:auto:end id=\"{id}\" -->\n"));
        regions_map.insert(id.to_string(), body);
    }
    md.push_str("\n## Human Architecture Notes\n\nDocument design rationale, invariants, and operational caveats here; OpenWiki preserves prose outside `openwiki:auto` fences.\n");

    OpenWikiPageSpec {
        rel_path: rel_path.to_string(),
        full_markdown: md,
        regions: regions_map,
    }
}

/// Repo-relative (`/`-separated) directory that holds the generated OpenWiki layer pages.
///
/// Precedence: an existing `docs/wiki/` (back-compat) → `docs/src/openwiki` (Vox / Starlight
/// `voxlang.org` docs root) → `docs/openwiki`. Never creates a `docs/wiki/` on repos that
/// do not already have one.
#[must_use]
pub fn openwiki_pages_rel(repo_root: &Path) -> String {
    if repo_root.join("docs/wiki").is_dir() {
        "docs/wiki".to_string()
    } else if repo_root.join("docs/src").is_dir() {
        "docs/src/openwiki".to_string()
    } else {
        "docs/openwiki".to_string()
    }
}

/// Absolute form of [`openwiki_pages_rel`].
#[must_use]
pub fn openwiki_pages_dir(repo_root: &Path) -> PathBuf {
    repo_root.join(openwiki_pages_rel(repo_root))
}

/// Directories between the page location and the repo root, for source-anchor links.
fn pages_up(repo_root: &Path, output_override: Option<&Path>) -> usize {
    if output_override.is_some() {
        return 2;
    }
    openwiki_pages_rel(repo_root).matches('/').count() + 1
}

fn resolve_paths(repo_root: &Path, output_override: Option<&Path>) -> (PathBuf, PathBuf) {
    match output_override {
        Some(dir) => (dir.join("wiki"), dir.join("manifest.v1.json")),
        None => (
            openwiki_pages_dir(repo_root),
            repo_root
                .join(".vox")
                .join("cache")
                .join("openwiki")
                .join("manifest.v1.json"),
        ),
    }
}

/// Initialize OpenWiki (pages under [`openwiki_pages_dir`] + manifest if writing).
pub fn openwiki_init(
    repo_root: &Path,
    output_override: Option<&Path>,
) -> Result<OpenWikiBuildReport, String> {
    openwiki_build(repo_root, true, output_override)
}

/// Build or check 5-layer Polyglot OpenWiki pages using non-destructive OKF auto-fence merging.
pub fn openwiki_build(
    repo_root: &Path,
    write: bool,
    output_override: Option<&Path>,
) -> Result<OpenWikiBuildReport, String> {
    let snapshot = extract_polyglot_wiki_snapshot(repo_root);
    openwiki_build_with_snapshot(repo_root, &snapshot, write, output_override)
}

/// Build or check 5-layer Polyglot OpenWiki pages reusing a pre-extracted `&PolyglotWikiSnapshot`.
pub fn openwiki_build_with_snapshot(
    repo_root: &Path,
    snapshot: &PolyglotWikiSnapshot,
    write: bool,
    output_override: Option<&Path>,
) -> Result<OpenWikiBuildReport, String> {
    let (wiki_dir, manifest_path) = resolve_paths(repo_root, output_override);
    let pages = render_polyglot_openwiki_pages_at(snapshot, pages_up(repo_root, output_override))?;

    if write {
        fs::create_dir_all(&wiki_dir)
            .map_err(|e| format!("failed to create {}: {e}", wiki_dir.display()))?;
        if let Some(parent) = manifest_path.parent() {
            fs::create_dir_all(parent)
                .map_err(|e| format!("failed to create {}: {e}", parent.display()))?;
        }
    }

    let mut generated_pages = Vec::new();
    let mut updated_pages = Vec::new();
    let mut unchanged_pages = Vec::new();
    let mut updated_regions = Vec::new();
    let mut manifest_entries = Vec::new();

    for spec in &pages {
        let target = wiki_dir.join(&spec.rel_path);
        let (final_md, changed_regs, is_changed) = if target.is_file() {
            let existing = fs::read_to_string(&target)
                .map_err(|e| format!("failed to read {}: {e}", target.display()))?;
            let (merged, regs) = merge_openwiki_auto_regions(&existing, &spec.regions)?;
            let changed = merged != existing.replace("\r\n", "\n");
            (merged, regs, changed)
        } else {
            let regs: Vec<String> = spec.regions.keys().cloned().collect();
            (spec.full_markdown.clone(), regs, true)
        };

        if write && is_changed {
            if let Some(parent) = target.parent() {
                fs::create_dir_all(parent)
                    .map_err(|e| format!("failed to create {}: {e}", parent.display()))?;
            }
            fs::write(&target, &final_md)
                .map_err(|e| format!("failed to write {}: {e}", target.display()))?;
        }
        let rel_display = format!("{}/{}", openwiki_pages_rel(repo_root), spec.rel_path);
        generated_pages.push(rel_display.clone());
        if is_changed {
            updated_pages.push(rel_display.clone());
            updated_regions.push((rel_display.clone(), changed_regs));
        } else {
            unchanged_pages.push(rel_display.clone());
        }

        let region_hashes = spec
            .regions
            .iter()
            .map(|(k, v)| (k.clone(), hash_normalized_code(v)))
            .collect();
        manifest_entries.push(OpenWikiManifestPageEntry {
            rel_path: spec.rel_path.clone(),
            content_hash: hash_normalized_code(&final_md),
            region_hashes,
        });
    }

    let manifest_payload = serde_json::to_string_pretty(&manifest_entries).unwrap_or_default();
    let manifest_hash = hash_normalized_code(&manifest_payload);
    if write {
        let manifest = OpenWikiManifest {
            schema_version: 1,
            repo_name: snapshot.repo_name.clone(),
            detected_stacks: snapshot.detected_stacks.clone(),
            manifest_hash: manifest_hash.clone(),
            pages: manifest_entries,
        };
        let yaml_or_json = serde_json::to_string_pretty(&manifest)
            .map_err(|e| format!("failed to serialize OpenWiki manifest: {e}"))?;
        fs::write(&manifest_path, yaml_or_json)
            .map_err(|e| format!("failed to write {}: {e}", manifest_path.display()))?;
    }

    // Prune stale orphaned `<stem>/*.md` sub-pages when write is true
    if write {
        let managed_stems = [
            "interfaces-and-apis",
            "data-models-and-schemas",
            "gui-surfaces-and-flows",
            "workflows-and-runbooks",
        ];
        let valid_rel_paths: BTreeSet<&str> = pages.iter().map(|p| p.rel_path.as_str()).collect();

        for stem in managed_stems {
            let stem_dir = wiki_dir.join(stem);
            if stem_dir.is_dir()
                && let Ok(entries) = fs::read_dir(&stem_dir)
            {
                for entry in entries.flatten() {
                    let path = entry.path();
                    if path.is_file() && path.extension().and_then(|e| e.to_str()) == Some("md") {
                        let file_name = path.file_name().and_then(|n| n.to_str()).unwrap_or("");
                        let candidate_rel = format!("{stem}/{file_name}");
                        if !valid_rel_paths.contains(candidate_rel.as_str()) {
                            let _ = fs::remove_file(&path);
                        }
                    }
                }
            }
        }
    }

    Ok(OpenWikiBuildReport {
        repo_root: repo_root.display().to_string(),
        output_dir: wiki_dir.display().to_string(),
        manifest_path: manifest_path.display().to_string(),
        detected_stacks: snapshot.detected_stacks.clone(),
        generated_pages,
        updated_pages,
        unchanged_pages,
        updated_regions,
        manifest_hash,
    })
}

/// Check live OpenWiki status without mutating disk files.
pub fn openwiki_status(
    repo_root: &Path,
    output_override: Option<&Path>,
) -> Result<OpenWikiStatusReport, String> {
    let snapshot = extract_polyglot_wiki_snapshot(repo_root);
    openwiki_status_with_snapshot(repo_root, &snapshot, output_override)
}

/// Check live OpenWiki status without mutating disk files, reusing a pre-extracted `&PolyglotWikiSnapshot`.
pub fn openwiki_status_with_snapshot(
    repo_root: &Path,
    snapshot: &PolyglotWikiSnapshot,
    output_override: Option<&Path>,
) -> Result<OpenWikiStatusReport, String> {
    let (wiki_dir, manifest_path) = resolve_paths(repo_root, output_override);
    let specs = render_polyglot_openwiki_pages_at(snapshot, pages_up(repo_root, output_override))?;
    let mut pages = Vec::new();
    let mut stale_pages = 0usize;

    for spec in &specs {
        let target = wiki_dir.join(&spec.rel_path);
        if !target.is_file() {
            stale_pages += 1;
            pages.push(OpenWikiPageStatus {
                rel_path: spec.rel_path.clone(),
                exists: false,
                region_ids: spec.regions.keys().cloned().collect(),
                stale: true,
                stale_regions: spec.regions.keys().cloned().collect(),
            });
            continue;
        }
        let existing = fs::read_to_string(&target)
            .map_err(|e| format!("failed to read {}: {e}", target.display()))?;
        let (_, stale_regions) = merge_openwiki_auto_regions(&existing, &spec.regions)?;
        let stale = !stale_regions.is_empty();
        if stale {
            stale_pages += 1;
        }
        pages.push(OpenWikiPageStatus {
            rel_path: spec.rel_path.clone(),
            exists: true,
            region_ids: extract_openwiki_auto_regions(&existing)
                .into_keys()
                .collect(),
            stale,
            stale_regions,
        });
    }

    let initialized = pages.iter().all(|p| p.exists);
    Ok(OpenWikiStatusReport {
        initialized,
        manifest_present: manifest_path.is_file(),
        wiki_dir: wiki_dir.display().to_string(),
        manifest_path: manifest_path.display().to_string(),
        detected_stacks: snapshot.detected_stacks.clone(),
        total_pages: specs.len(),
        pages,
        stale_pages,
    })
}

/// Check OpenWiki status quickly from the cached `manifest.v1.json` and on-disk wiki pages
/// without walking or re-extracting the repository. Returns `None` when the manifest is absent,
/// unreadable, or invalid so callers can fall back to [`openwiki_status`].
pub fn openwiki_fast_manifest_status(
    repo_root: &Path,
    output_override: Option<&Path>,
) -> Option<OpenWikiStatusReport> {
    let (wiki_dir, manifest_path) = resolve_paths(repo_root, output_override);
    if !fs::symlink_metadata(&manifest_path)
        .ok()
        .is_some_and(|m| m.file_type().is_file())
    {
        return None;
    }
    let canon_wiki = wiki_dir.canonicalize().ok()?;
    let raw_manifest = vox_bounded_fs::read_utf8_path_capped(&manifest_path).ok()?;
    let manifest: OpenWikiManifest = serde_json::from_str(&raw_manifest).ok()?;

    let mut pages = Vec::with_capacity(manifest.pages.len());
    let mut stale_pages = 0usize;

    for entry in &manifest.pages {
        if entry.rel_path.is_empty()
            || entry.rel_path.contains('\\')
            || entry.rel_path.contains('\0')
        {
            return None;
        }
        let rel_path = Path::new(&entry.rel_path);
        if rel_path.is_absolute() {
            return None;
        }
        let mut normal_segments = Vec::new();
        for comp in rel_path.components() {
            match comp {
                std::path::Component::Normal(seg) => normal_segments.push(seg),
                std::path::Component::CurDir => {}
                std::path::Component::ParentDir
                | std::path::Component::RootDir
                | std::path::Component::Prefix(_) => return None,
            }
        }
        if normal_segments.is_empty() {
            return None;
        }

        let mut cur = wiki_dir.clone();
        let mut missing = false;
        for seg in &normal_segments {
            cur.push(seg);
            match fs::symlink_metadata(&cur) {
                Ok(meta) => {
                    if meta.file_type().is_symlink() {
                        return None;
                    }
                }
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                    missing = true;
                    break;
                }
                Err(_) => return None,
            }
        }

        if missing || !fs::symlink_metadata(&cur).ok()?.file_type().is_file() {
            stale_pages += 1;
            let expected_ids: Vec<String> = entry.region_hashes.keys().cloned().collect();
            pages.push(OpenWikiPageStatus {
                rel_path: entry.rel_path.clone(),
                exists: false,
                region_ids: expected_ids.clone(),
                stale: true,
                stale_regions: expected_ids,
            });
            continue;
        }
        let canon_target = cur.canonicalize().ok()?;
        if !canon_target.starts_with(&canon_wiki) {
            return None;
        }
        let text = vox_bounded_fs::read_utf8_path_capped(&canon_target).ok()?;
        let regions = extract_openwiki_auto_regions(&text);
        let mut stale_regions = Vec::new();
        for (id, expected_hash) in &entry.region_hashes {
            match regions.get(id) {
                Some(body) if hash_normalized_code(body) == *expected_hash => {}
                _ => stale_regions.push(id.clone()),
            }
        }
        let stale = !stale_regions.is_empty();
        if stale {
            stale_pages += 1;
        }
        pages.push(OpenWikiPageStatus {
            rel_path: entry.rel_path.clone(),
            exists: true,
            region_ids: regions.into_keys().collect(),
            stale,
            stale_regions,
        });
    }

    let total_pages = pages.len();
    let initialized = !pages.is_empty() && pages.iter().all(|p| p.exists);
    Some(OpenWikiStatusReport {
        initialized,
        manifest_present: true,
        wiki_dir: wiki_dir.display().to_string(),
        manifest_path: manifest_path.display().to_string(),
        detected_stacks: manifest.detected_stacks,
        total_pages,
        pages,
        stale_pages,
    })
}

/// Preview deterministic OpenWiki updates without writing files.
pub fn openwiki_diff(
    repo_root: &Path,
    output_override: Option<&Path>,
) -> Result<OpenWikiDiffReport, String> {
    let snapshot = extract_polyglot_wiki_snapshot(repo_root);
    openwiki_diff_with_snapshot(repo_root, &snapshot, output_override)
}

/// Preview deterministic OpenWiki updates without writing files, reusing a pre-extracted `&PolyglotWikiSnapshot`.
pub fn openwiki_diff_with_snapshot(
    repo_root: &Path,
    snapshot: &PolyglotWikiSnapshot,
    output_override: Option<&Path>,
) -> Result<OpenWikiDiffReport, String> {
    let (wiki_dir, _) = resolve_paths(repo_root, output_override);
    let specs = render_polyglot_openwiki_pages_at(snapshot, pages_up(repo_root, output_override))?;
    let mut diffs = Vec::new();
    let mut has_changes = false;

    for spec in &specs {
        let target = wiki_dir.join(&spec.rel_path);
        let (existing, updated_regions, merged) = if target.is_file() {
            let ex = fs::read_to_string(&target)
                .map_err(|e| format!("failed to read {}: {e}", target.display()))?;
            let (m, regs) = merge_openwiki_auto_regions(&ex, &spec.regions)?;
            (ex, regs, m)
        } else {
            (
                String::new(),
                spec.regions.keys().cloned().collect(),
                spec.full_markdown.clone(),
            )
        };
        let changed = merged != existing.replace("\r\n", "\n");
        if changed {
            has_changes = true;
        }
        let legacy_mermaid_blocks = vox_diagram::fence::extract(&merged, "mermaid").len();
        let preview: String = merged.lines().take(24).collect::<Vec<_>>().join("\n");
        diffs.push(OpenWikiPageDiff {
            rel_path: spec.rel_path.clone(),
            changed,
            updated_regions,
            legacy_mermaid_blocks,
            existing_bytes: existing.len(),
            rendered_bytes: merged.len(),
            preview,
        });
    }

    Ok(OpenWikiDiffReport {
        wiki_dir: wiki_dir.display().to_string(),
        detected_stacks: snapshot.detected_stacks.clone(),
        diffs,
        has_changes,
    })
}

#[cfg(test)]
#[path = "openwiki_polyglot_tests.rs"]
mod tests;

#[cfg(test)]
mod fence_merge_regression_tests {
    use super::*;

    #[test]
    fn merge_openwiki_auto_regions_preserves_fenced_examples_and_enforces_delimiter_and_whitespace()
    {
        let existing = concat!(
            "# Demo\n\n",
            "```markdown\n",
            "<!-- openwiki:auto:start id=\"repo-overview\" -->\n",
            "fenced example body must stay verbatim\n",
            "<!-- openwiki:auto:end -->\n",
            "```\n\n",
            "<!-- openwiki:auto:start id=\"repo-overview\" -->\n",
            "stale live body\n",
            "<!-- openwiki:auto:end -->\n",
        );
        let mut regions = BTreeMap::new();
        regions.insert("repo-overview".to_string(), "fresh live body".to_string());

        let (merged, updated) = merge_openwiki_auto_regions(existing, &regions).expect("merge");
        assert_eq!(updated, vec!["repo-overview".to_string()]);
        assert!(
            merged.contains("fenced example body must stay verbatim"),
            "fenced example must not be overwritten:\n{merged}"
        );
        assert!(
            merged.contains("fresh live body"),
            "live region must be updated:\n{merged}"
        );
        assert!(
            !merged.contains("stale live body"),
            "stale live body must be replaced:\n{merged}"
        );

        // Missing whitespace between `start` and `id=` must NOT parse as a marker.
        assert!(parse_auto_start("<!-- openwiki:auto:startid=\"foo\" -->").is_none());
        let extracted_no_ws = extract_openwiki_auto_regions(
            "<!-- openwiki:auto:startid=\"foo\" -->\nbody\n<!-- openwiki:auto:end -->\n",
        );
        assert!(extracted_no_ws.is_empty(), "{extracted_no_ws:?}");

        // Mismatched delimiter styles (HTML start + JSX end) must NOT close the region.
        let mismatched = concat!(
            "<!-- openwiki:auto:start id=\"repo-overview\" -->\n",
            "body\n",
            "{/* openwiki:auto:end */}\n",
        );
        assert!(
            merge_openwiki_auto_regions(mismatched, &regions).is_err(),
            "mismatched JSX end must not close HTML start in merge"
        );
        assert!(
            extract_openwiki_auto_regions(mismatched).is_empty(),
            "mismatched JSX end must not close HTML start in extract"
        );
    }

    #[test]
    fn openwiki_fast_manifest_status_tracks_absence_clean_init_and_modified_pages() {
        let root = std::env::temp_dir().join(format!(
            "vox-openwiki-fast-manifest-status-{}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(root.join("src")).unwrap();
        fs::write(
            root.join("Cargo.toml"),
            "[package]\nname = \"fast-status-demo\"\nversion = \"0.1.0\"\n",
        )
        .unwrap();
        fs::write(
            root.join("src/lib.rs"),
            "/// Greeting helper.\npub fn greet() -> bool { true }\n",
        )
        .unwrap();

        // 1. Before init, no manifest exists -> returns None.
        assert!(openwiki_fast_manifest_status(&root, None).is_none());

        // 2. Right after openwiki_init -> initialized with 0 stale pages.
        openwiki_init(&root, None).expect("openwiki_init");
        let clean = openwiki_fast_manifest_status(&root, None)
            .expect("fast manifest status must return Some after openwiki_init");
        assert!(clean.initialized, "{clean:?}");
        assert!(clean.manifest_present, "{clean:?}");
        assert_eq!(clean.stale_pages, 0, "{clean:?}");
        assert_eq!(clean.total_pages, 6, "{clean:?}");
        assert!(
            clean
                .pages
                .iter()
                .all(|p| p.exists && !p.stale && p.stale_regions.is_empty()),
            "{clean:?}"
        );

        // Verify openwiki_status_with_snapshot agrees with clean state.
        let snapshot = extract_polyglot_wiki_snapshot(&root);
        let live = openwiki_status_with_snapshot(&root, &snapshot, None)
            .expect("openwiki_status_with_snapshot");
        assert!(live.initialized);
        assert_eq!(live.stale_pages, 0);
        assert_eq!(live.total_pages, clean.total_pages);

        // 2b. Editing human prose outside `openwiki:auto` regions must NOT mark the page stale.
        let readme_path = openwiki_pages_dir(&root).join("README.md");
        let orig = fs::read_to_string(&readme_path).unwrap();
        let human_edited =
            format!("{orig}\nExtra human architecture commentary outside auto fences.\n");
        fs::write(&readme_path, &human_edited).unwrap();
        let after_human_edit = openwiki_fast_manifest_status(&root, None)
            .expect("fast manifest status after human prose edit");
        assert_eq!(
            after_human_edit.stale_pages, 0,
            "human prose edits outside openwiki:auto fences must not mark page stale: {after_human_edit:?}"
        );

        // 3. Mutate inside an `openwiki:auto` region -> fast status detects stale_pages >= 1.
        let mutated = human_edited.replace("Repository:", "MutatedRepository:");
        assert_ne!(human_edited, mutated);
        fs::write(&readme_path, &mutated).unwrap();

        let dirty = openwiki_fast_manifest_status(&root, None)
            .expect("fast manifest status still Some when page is mutated");
        assert!(
            dirty.stale_pages >= 1,
            "expected stale_pages >= 1 after modifying README.md: {dirty:?}"
        );
        let readme_status = dirty
            .pages
            .iter()
            .find(|p| p.rel_path == "README.md")
            .expect("README.md page entry");
        assert!(readme_status.exists);
        assert!(readme_status.stale);
        assert!(
            readme_status
                .stale_regions
                .contains(&"repo-overview".to_string()),
            "expected repo-overview in stale_regions: {:?}",
            readme_status.stale_regions
        );

        let _ = fs::remove_dir_all(&root);
    }

    #[cfg(unix)]
    #[test]
    fn extract_for_paths_rejects_parent_traversal_and_external_symlink() {
        let ns = std::time::UNIX_EPOCH
            .elapsed()
            .unwrap_or_default()
            .as_nanos();
        let base = std::env::temp_dir().join(format!("vox-poly-jail-{}-{ns}", std::process::id()));
        let root = base.join("repo");
        let outside = base.join("outside");
        fs::create_dir_all(root.join("crates/demo/src")).unwrap();
        fs::create_dir_all(&outside).unwrap();
        fs::write(
            root.join("crates/demo/src/lib.rs"),
            "pub fn inside_ok() {}\n",
        )
        .unwrap();
        let secret = outside.join("outside.rs");
        fs::write(&secret, "pub fn leaked_outside_sym() {}\n").unwrap();
        std::os::unix::fs::symlink(&secret, root.join("crates/demo/src/escape.rs")).unwrap();

        let allowed: BTreeSet<String> = [
            "crates/demo/src/lib.rs".to_string(),
            "crates/demo/src/escape.rs".to_string(),
            "../outside.rs".to_string(),
        ]
        .into_iter()
        .collect();
        let snap = extract_polyglot_wiki_snapshot_for_paths(&root, Some(&allowed));
        assert!(
            !snap
                .interfaces
                .iter()
                .any(|s| s.name == "leaked_outside_sym" || s.rel_path.contains("escape.rs")),
            "external symlink leaked into snapshot: {snap:?}"
        );
        let _ = fs::remove_dir_all(&base);
    }

    #[test]
    fn openwiki_fast_manifest_status_rejects_parent_traversal_and_symlink_rel_paths() {
        let ns = std::time::UNIX_EPOCH
            .elapsed()
            .unwrap_or_default()
            .as_nanos();
        let base = std::env::temp_dir().join(format!(
            "vox-openwiki-manifest-jail-{}-{ns}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&base);
        let root = base.join("repo");
        let outside = base.join("outside.md");
        fs::create_dir_all(root.join("src")).unwrap();
        fs::write(&outside, "# Secret outside file\n").unwrap();
        fs::write(
            root.join("Cargo.toml"),
            "[package]\nname = \"jail-demo\"\nversion = \"0.1.0\"\n",
        )
        .unwrap();
        fs::write(root.join("src/lib.rs"), "pub fn ok() {}\n").unwrap();

        openwiki_init(&root, None).expect("openwiki_init");
        let (wiki_dir, manifest_path) = resolve_paths(&root, None);
        let _ = &wiki_dir;
        let orig_manifest = fs::read_to_string(&manifest_path).unwrap();

        // 1. Parent traversal (`../`) in manifest `rel_path` must return `None`.
        let mut parsed: OpenWikiManifest = serde_json::from_str(&orig_manifest).unwrap();
        parsed.pages[0].rel_path = "../outside.md".to_string();
        fs::write(
            &manifest_path,
            serde_json::to_string_pretty(&parsed).unwrap(),
        )
        .unwrap();
        assert!(
            openwiki_fast_manifest_status(&root, None).is_none(),
            "parent traversal rel_path in manifest.v1.json must be rejected"
        );

        // 2. Symlinked `rel_path` inside `wiki_dir` must return `None`.
        #[cfg(unix)]
        {
            let link = wiki_dir.join("symlinked.md");
            std::os::unix::fs::symlink(&outside, &link).unwrap();
            let mut sym_manifest: OpenWikiManifest = serde_json::from_str(&orig_manifest).unwrap();
            sym_manifest.pages[0].rel_path = "symlinked.md".to_string();
            fs::write(
                &manifest_path,
                serde_json::to_string_pretty(&sym_manifest).unwrap(),
            )
            .unwrap();
            assert!(
                openwiki_fast_manifest_status(&root, None).is_none(),
                "symlinked rel_path in manifest.v1.json must be rejected"
            );
        }

        let _ = fs::remove_dir_all(&base);
    }
}
