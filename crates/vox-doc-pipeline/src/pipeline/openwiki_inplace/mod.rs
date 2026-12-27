//! In-place `docs/src/` living-region synchronization engine (`WIKI-01`).
//!
//! Scans canonical `docs/src/**/*.{md,mdx}` pages (excluding `archive/`, `openwiki/`,
//! `.well-known/`, `SUMMARY.md`, and `*.generated.md`), ignores markers inside CommonMark
//! fenced code blocks, enforces HTML comments in `.md` and MDX JSX comments in `.mdx`,
//! fails loudly with `rel_path:line` diagnostics on malformed markers, and replaces inner
//! region bodies in full while preserving 100% of surrounding bytes.

mod contract_renderers;
mod fence_tracker;
mod marker_parser;
mod region_renderers;
mod vox_renderers;

#[cfg(test)]
mod renderer_tests;
#[cfg(test)]
mod tests;

use std::fmt;
use std::fs;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use walkdir::WalkDir;

use crate::pipeline::openwiki_polyglot::{PolyglotWikiSnapshot, extract_polyglot_wiki_snapshot};

pub use fence_tracker::CodeFenceTracker;

use marker_parser::{ParsedRegion, parse_doc_regions};
use region_renderers::{is_polyglot_region_id, render_region};

/// Error returned by in-place canonical `docs/src/` `openwiki:auto` synchronization.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CanonicalAutoSyncError {
    MarkerSyntax {
        rel_path: String,
        line: usize,
        message: String,
    },
    StaleRegions {
        stale_files: Vec<String>,
    },
    Io(String),
}

impl CanonicalAutoSyncError {
    /// Returns `true` when the failure is a marker syntax or validation error (never auto-healable).
    #[must_use]
    pub fn is_marker_syntax_error(&self) -> bool {
        matches!(self, Self::MarkerSyntax { .. })
    }
}

impl fmt::Display for CanonicalAutoSyncError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::MarkerSyntax {
                rel_path,
                line,
                message,
            } => write!(f, "{rel_path}:{line}: {message}"),
            Self::StaleRegions { stale_files } => write!(
                f,
                "stale in-place openwiki:auto region(s) in {}; run `vox ci wiki-sync --write`",
                stale_files.join(", ")
            ),
            Self::Io(msg) => write!(f, "{msg}"),
        }
    }
}

impl std::error::Error for CanonicalAutoSyncError {}

/// Summary report of in-place canonical `docs/src/` `openwiki:auto` synchronization.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct CanonicalAutoSyncReport {
    pub scanned_files: usize,
    pub files_with_regions: usize,
    pub updated_files: Vec<String>,
    pub updated_regions: Vec<(String, Vec<String>)>,
}

#[derive(Debug, Clone)]
struct LineSpan {
    start: usize,
    content_end: usize,
    next_start: usize,
}

fn split_line_spans(raw: &str) -> Vec<LineSpan> {
    let bytes = raw.as_bytes();
    let mut spans = Vec::new();
    let mut pos = 0usize;
    while pos < bytes.len() {
        let line_start = pos;
        while pos < bytes.len() && bytes[pos] != b'\n' {
            pos += 1;
        }
        let mut content_end = pos;
        if content_end > line_start && bytes[content_end - 1] == b'\r' {
            content_end -= 1;
        }
        if pos < bytes.len() && bytes[pos] == b'\n' {
            pos += 1;
        }
        spans.push(LineSpan {
            start: line_start,
            content_end,
            next_start: pos,
        });
    }
    spans
}

#[derive(Debug, Clone)]
struct ScannedDoc {
    rel_path: String,
    abs_path: PathBuf,
    raw: String,
    spans: Vec<LineSpan>,
    regions: Vec<ParsedRegion>,
}

fn should_skip_canonical_doc(rel_path: &str) -> bool {
    if rel_path.starts_with("docs/src/archive/")
        || rel_path.starts_with("docs/src/openwiki/")
        || rel_path.starts_with("docs/src/.well-known/")
        || rel_path.contains("/.well-known/")
    {
        return true;
    }
    let file_name = rel_path.rsplit('/').next().unwrap_or(rel_path);
    file_name == "SUMMARY.md" || file_name.ends_with(".generated.md")
}

fn gather_canonical_docs(repo_root: &Path) -> Vec<(String, PathBuf)> {
    let docs_src = repo_root.join("docs/src");
    if !docs_src.is_dir() {
        return Vec::new();
    }
    let mut out = Vec::new();
    for entry in WalkDir::new(&docs_src)
        .follow_links(false)
        .into_iter()
        .flatten()
    {
        if !entry.file_type().is_file() {
            continue;
        }
        let path = entry.path().to_path_buf();
        let ext = path.extension().and_then(|e| e.to_str());
        if !matches!(ext, Some("md" | "mdx")) {
            continue;
        }
        let Ok(rel) = path.strip_prefix(repo_root) else {
            continue;
        };
        let rel_str = rel.to_string_lossy().replace('\\', "/");
        if should_skip_canonical_doc(&rel_str) {
            continue;
        }
        out.push((rel_str, path));
    }
    out.sort_by(|a, b| a.0.cmp(&b.0));
    out
}

fn splice_regions(
    raw: &str,
    spans: &[LineSpan],
    regions: &[ParsedRegion],
    rendered_bodies: &[String],
) -> (String, Vec<String>) {
    let line_ending = if raw.contains("\r\n") { "\r\n" } else { "\n" };
    let mut out = String::with_capacity(raw.len());
    let mut cursor = 0usize;
    let mut changed_ids = Vec::new();

    for (region, body) in regions.iter().zip(rendered_bodies.iter()) {
        let inner_start = spans[region.start_line_idx].next_start;
        let inner_end = spans[region.end_line_idx].start;
        out.push_str(&raw[cursor..inner_start]);

        let trimmed_body = body.trim_matches(|c| c == '\r' || c == '\n');
        let replacement = if trimmed_body.is_empty() {
            String::new()
        } else {
            let mut buf = String::new();
            for line in trimmed_body.lines() {
                buf.push_str(line.trim_end_matches('\r'));
                buf.push_str(line_ending);
            }
            buf
        };

        if replacement != raw[inner_start..inner_end] {
            changed_ids.push(region.id.clone());
        }
        out.push_str(&replacement);
        cursor = inner_end;
    }

    out.push_str(&raw[cursor..]);
    (out, changed_ids)
}

/// Synchronize (when `write == true`) or verify (when `write == false`) all in-place
/// `openwiki:auto` regions across canonical `docs/src/**/*.{md,mdx}` pages.
pub fn sync_canonical_docs_auto_regions(
    repo_root: &Path,
    write: bool,
) -> Result<CanonicalAutoSyncReport, CanonicalAutoSyncError> {
    sync_canonical_docs_auto_regions_with_snapshot(repo_root, None, write)
}

/// Synchronize or verify in-place `openwiki:auto` regions, reusing `snapshot_opt` if any
/// page requests a polyglot/source-scoped region.
pub fn sync_canonical_docs_auto_regions_with_snapshot(
    repo_root: &Path,
    snapshot_opt: Option<&PolyglotWikiSnapshot>,
    write: bool,
) -> Result<CanonicalAutoSyncReport, CanonicalAutoSyncError> {
    let candidates = gather_canonical_docs(repo_root);
    let scanned_files = candidates.len();

    // Pass 1: parse & validate all canonical docs and collect region catalog + polyglot need.
    let mut docs_with_regions: Vec<ScannedDoc> = Vec::new();
    let mut catalog_entries: Vec<(String, String)> = Vec::new();
    let mut needs_polyglot = false;

    for (rel_path, abs_path) in candidates {
        let raw = fs::read_to_string(&abs_path).map_err(|e| {
            CanonicalAutoSyncError::Io(format!("failed to read {}: {e}", abs_path.display()))
        })?;
        let spans = split_line_spans(&raw);
        let regions = parse_doc_regions(repo_root, &rel_path, &raw, &spans)?;
        if !regions.is_empty() {
            for r in &regions {
                if is_polyglot_region_id(&r.id) {
                    needs_polyglot = true;
                }
                catalog_entries.push((rel_path.clone(), r.id.clone()));
            }
            docs_with_regions.push(ScannedDoc {
                rel_path,
                abs_path,
                raw,
                spans,
                regions,
            });
        }
    }

    catalog_entries.sort();

    // Lazily extract PolyglotWikiSnapshot only when at least one page needs a polyglot region.
    let owned_snapshot = if needs_polyglot && snapshot_opt.is_none() {
        Some(extract_polyglot_wiki_snapshot(repo_root))
    } else {
        None
    };
    let effective_snapshot = snapshot_opt.or(owned_snapshot.as_ref());

    // Pass 2: render regions and splice byte-identically outside markers.
    let mut updated_files = Vec::new();
    let mut updated_regions = Vec::new();
    let mut pending_writes: Vec<(PathBuf, String)> = Vec::new();

    for doc in &docs_with_regions {
        let mut rendered_bodies = Vec::with_capacity(doc.regions.len());
        for region in &doc.regions {
            let body = render_region(
                repo_root,
                &doc.rel_path,
                &region.id,
                &catalog_entries,
                effective_snapshot,
            )?;
            rendered_bodies.push(body);
        }

        let (rebuilt, changed_ids) =
            splice_regions(&doc.raw, &doc.spans, &doc.regions, &rendered_bodies);
        if rebuilt != doc.raw {
            updated_files.push(doc.rel_path.clone());
            updated_regions.push((doc.rel_path.clone(), changed_ids));
            if write {
                pending_writes.push((doc.abs_path.clone(), rebuilt));
            }
        }
    }

    if !write && !updated_files.is_empty() {
        return Err(CanonicalAutoSyncError::StaleRegions {
            stale_files: updated_files,
        });
    }

    if write {
        for (path, content) in pending_writes {
            fs::write(&path, content).map_err(|e| {
                CanonicalAutoSyncError::Io(format!("failed to write {}: {e}", path.display()))
            })?;
        }
    }

    Ok(CanonicalAutoSyncReport {
        scanned_files,
        files_with_regions: docs_with_regions.len(),
        updated_files,
        updated_regions,
    })
}
