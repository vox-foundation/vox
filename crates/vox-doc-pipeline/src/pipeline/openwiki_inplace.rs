//! In-place `docs/src/` living-region synchronization engine (`WIKI-01`).
//!
//! Scans canonical `docs/src/**/*.{md,mdx}` pages (excluding `archive/`, `openwiki/`,
//! `.well-known/`, `SUMMARY.md`, and `*.generated.md`), ignores markers inside CommonMark
//! fenced code blocks, enforces HTML comments in `.md` and MDX JSX comments in `.mdx`,
//! fails loudly with `rel_path:line` diagnostics on malformed markers, and replaces inner
//! region bodies in full while preserving 100% of surrounding bytes.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::fs;
use std::path::{Component, Path, PathBuf};

use serde::{Deserialize, Serialize};
use walkdir::WalkDir;

use crate::pipeline::openwiki::{
    LayerCrateEntry, SUBSYSTEM_LAYERS, extract_deep_crate_symbols, parse_layers_toml,
};
use crate::pipeline::openwiki_polyglot::{
    PolyglotSymbolAnchor, PolyglotWikiSnapshot, anchor_markdown, escape_cell,
    extract_polyglot_wiki_snapshot, render_symbol_table,
};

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

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct ActiveFence {
    fence_char: char,
    len: usize,
    indent: usize,
    blockquote_depth: usize,
}

/// CommonMark fenced code block tracker.
///
/// Tracks 3+ `` ` `` or `~` fences (including fences inside list/blockquote/MDX containers),
/// enforces that backtick fence info strings contain no backticks, tracks opening blockquote
/// depth so `> ``` ` inside a non-quoted fence never closes it while fences inside blockquotes
/// close cleanly if a subsequent line leaves the blockquote, and closes only on a matching fence
/// character of length `>=` opener length with empty trailing text and indentation within `<= 3`
/// spaces of the opening container indent.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct CodeFenceTracker {
    active: Option<ActiveFence>,
}

impl CodeFenceTracker {
    /// Advance the tracker by one line. Returns `true` if `line` is a fence delimiter or
    /// lies inside a fenced code block.
    pub fn step(&mut self, line: &str) -> bool {
        let (bq_depth, stripped_bq) = strip_blockquote_prefix(line);

        if let Some(open) = self.active {
            if bq_depth < open.blockquote_depth {
                // Leaving the enclosing blockquote terminates any fence opened inside it;
                // fall through so this line is processed normally (and may open a new fence).
                self.active = None;
            } else if bq_depth > open.blockquote_depth {
                // Deeper blockquote prefix (e.g. `> ``` ` inside a non-quoted fence) is literal
                // content and must not close the outer fence.
                return true;
            } else {
                let indent = stripped_bq.bytes().take_while(|&b| b == b' ').count();
                let after_spaces = &stripped_bq[indent..];
                if indent <= open.indent + 3 {
                    let close_len = after_spaces
                        .bytes()
                        .take_while(|&b| b == open.fence_char as u8)
                        .count();
                    if close_len >= open.len && after_spaces[close_len..].trim().is_empty() {
                        self.active = None;
                    }
                }
                return true;
            }
        }

        let indent = stripped_bq.bytes().take_while(|&b| b == b' ').count();
        let after_spaces = &stripped_bq[indent..];
        let first = after_spaces.as_bytes().first().copied();
        if matches!(first, Some(b'`' | b'~')) {
            let fence_byte = first.unwrap();
            let fence_char = fence_byte as char;
            let len = after_spaces
                .bytes()
                .take_while(|&b| b == fence_byte)
                .count();
            if len >= 3 {
                let info = &after_spaces[len..];
                if fence_char == '`' && info.contains('`') {
                    return false;
                }
                self.active = Some(ActiveFence {
                    fence_char,
                    len,
                    indent,
                    blockquote_depth: bq_depth,
                });
                return true;
            }
        }
        false
    }

    /// Returns `true` if the tracker is currently inside an open fenced code block.
    #[must_use]
    pub fn is_in_fence(&self) -> bool {
        self.active.is_some()
    }
}

fn strip_blockquote_prefix(mut s: &str) -> (usize, &str) {
    let mut depth = 0usize;
    loop {
        let spaces = s.bytes().take_while(|&b| b == b' ').count();
        if spaces <= 3 && s.as_bytes().get(spaces) == Some(&b'>') {
            depth += 1;
            let after_gt = &s[spaces + 1..];
            s = after_gt.strip_prefix(' ').unwrap_or(after_gt);
        } else {
            return (depth, s);
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum MarkerDelimiter {
    Html,
    Mdx,
}

impl MarkerDelimiter {
    fn label(self) -> &'static str {
        match self {
            Self::Html => "HTML (`<!-- ... -->`)",
            Self::Mdx => "MDX JSX (`{/* ... */}`)",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum MarkerEvent {
    Start {
        id: String,
        delim: MarkerDelimiter,
    },
    End {
        id: Option<String>,
        delim: MarkerDelimiter,
    },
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
struct ParsedRegion {
    id: String,
    start_line_idx: usize,
    end_line_idx: usize,
}

#[derive(Debug, Clone)]
struct ScannedDoc {
    rel_path: String,
    abs_path: PathBuf,
    raw: String,
    spans: Vec<LineSpan>,
    regions: Vec<ParsedRegion>,
}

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

fn is_polyglot_region_id(id: &str) -> bool {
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

fn validate_region_id(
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

fn is_valid_id_chars(id: &str) -> bool {
    if id.is_empty() {
        return false;
    }
    if let Some(target) = id.strip_prefix("file-symbols:") {
        return !target.is_empty()
            && target
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, ':' | '.' | '_' | '/' | '-'));
    }
    id.chars().all(|c| {
        c.is_ascii_lowercase() || c.is_ascii_digit() || matches!(c, ':' | '.' | '_' | '/' | '-')
    })
}

fn parse_quoted_id_attr(
    rest: &str,
    rel_path: &str,
    line: usize,
) -> Result<String, CanonicalAutoSyncError> {
    let after_id = rest
        .strip_prefix("id=")
        .ok_or_else(|| CanonicalAutoSyncError::MarkerSyntax {
            rel_path: rel_path.to_string(),
            line,
            message: format!(
                "expected `id=\"...\"` attribute in openwiki:auto marker, got `{rest}`"
            ),
        })?
        .trim();
    let Some(quote) = after_id.chars().next().filter(|&c| c == '"' || c == '\'') else {
        return Err(CanonicalAutoSyncError::MarkerSyntax {
            rel_path: rel_path.to_string(),
            line,
            message: "openwiki:auto `id` attribute must be quoted (`id=\"...\"`)".to_string(),
        });
    };
    let tail = &after_id[1..];
    let Some(close_idx) = tail.find(quote) else {
        return Err(CanonicalAutoSyncError::MarkerSyntax {
            rel_path: rel_path.to_string(),
            line,
            message: "unterminated quote in openwiki:auto `id` attribute".to_string(),
        });
    };
    let trailing = tail[close_idx + 1..].trim();
    if !trailing.is_empty() {
        return Err(CanonicalAutoSyncError::MarkerSyntax {
            rel_path: rel_path.to_string(),
            line,
            message: format!("unexpected trailing text `{trailing}` in openwiki:auto marker"),
        });
    }
    let id = &tail[..close_idx];
    if id.is_empty() {
        return Err(CanonicalAutoSyncError::MarkerSyntax {
            rel_path: rel_path.to_string(),
            line,
            message: "openwiki:auto marker `id` must not be empty".to_string(),
        });
    }
    if !is_valid_id_chars(id) {
        return Err(CanonicalAutoSyncError::MarkerSyntax {
            rel_path: rel_path.to_string(),
            line,
            message: format!(
                "invalid openwiki:auto region id `{id}` (allowed: `[a-z0-9:._/-]+` or `file-symbols:<path>`)"
            ),
        });
    }
    Ok(id.to_string())
}

fn strip_inline_code_spans(line: &str) -> String {
    let bytes = line.as_bytes();
    let mut out = String::with_capacity(line.len());
    let mut i = 0usize;
    while i < bytes.len() {
        if bytes[i] == b'`' {
            let tick_start = i;
            while i < bytes.len() && bytes[i] == b'`' {
                i += 1;
            }
            let tick_len = i - tick_start;
            let mut j = i;
            let mut matched_end = None;
            while j < bytes.len() {
                if bytes[j] == b'`' {
                    let close_start = j;
                    while j < bytes.len() && bytes[j] == b'`' {
                        j += 1;
                    }
                    if j - close_start == tick_len {
                        matched_end = Some(j);
                        break;
                    }
                } else {
                    j += 1;
                }
            }
            if let Some(end) = matched_end {
                out.push(' ');
                i = end;
            } else {
                out.push_str(&line[tick_start..i]);
            }
        } else {
            let ch = line[i..].chars().next().unwrap();
            out.push(ch);
            i += ch.len_utf8();
        }
    }
    out
}

fn contains_unquoted_auto_marker(line: &str) -> bool {
    if !line.contains("openwiki:auto") {
        return false;
    }
    let stripped = strip_inline_code_spans(line);
    for opener in ["<!--", "{/*"] {
        let mut cursor = 0usize;
        while let Some(rel) = stripped[cursor..].find(opener) {
            let after = &stripped[cursor + rel + opener.len()..];
            if after.trim_start().starts_with("openwiki:auto") {
                return true;
            }
            cursor += rel + opener.len();
        }
    }
    false
}

fn parse_marker_line(
    line: &str,
    rel_path: &str,
    line_no: usize,
    is_mdx: bool,
) -> Result<Option<MarkerEvent>, CanonicalAutoSyncError> {
    let trimmed = line.trim();
    let (delim, inner) = if let Some(after_open) = trimmed.strip_prefix("<!--")
        && after_open.trim_start().starts_with("openwiki:auto")
    {
        if is_mdx {
            return Err(CanonicalAutoSyncError::MarkerSyntax {
                rel_path: rel_path.to_string(),
                line: line_no,
                message: "raw HTML `<!-- openwiki:auto:... -->` comment is forbidden in `.mdx`; use JSX `{/* openwiki:auto:... */}`".to_string(),
            });
        }
        let Some(body) = after_open.strip_suffix("-->") else {
            return Err(CanonicalAutoSyncError::MarkerSyntax {
                rel_path: rel_path.to_string(),
                line: line_no,
                message: "unterminated or trailing-text HTML openwiki:auto marker (must end with `-->` on its own line)".to_string(),
            });
        };
        if body.contains("-->") {
            return Err(CanonicalAutoSyncError::MarkerSyntax {
                rel_path: rel_path.to_string(),
                line: line_no,
                message: "inline or multiple HTML openwiki:auto markers on one line are forbidden; place each marker alone on its own line".to_string(),
            });
        }
        (MarkerDelimiter::Html, body.trim())
    } else if let Some(after_open) = trimmed.strip_prefix("{/*")
        && after_open.trim_start().starts_with("openwiki:auto")
    {
        if !is_mdx {
            return Err(CanonicalAutoSyncError::MarkerSyntax {
                rel_path: rel_path.to_string(),
                line: line_no,
                message: "MDX JSX `{/* openwiki:auto:... */}` comment is forbidden in `.md`; use HTML `<!-- openwiki:auto:... -->`".to_string(),
            });
        }
        let Some(body) = after_open.strip_suffix("*/}") else {
            return Err(CanonicalAutoSyncError::MarkerSyntax {
                rel_path: rel_path.to_string(),
                line: line_no,
                message: "unterminated or trailing-text MDX JSX openwiki:auto marker (must end with `*/}` on its own line)".to_string(),
            });
        };
        if body.contains("*/}") {
            return Err(CanonicalAutoSyncError::MarkerSyntax {
                rel_path: rel_path.to_string(),
                line: line_no,
                message: "inline or multiple MDX JSX openwiki:auto markers on one line are forbidden; place each marker alone on its own line".to_string(),
            });
        }
        (MarkerDelimiter::Mdx, body.trim())
    } else if contains_unquoted_auto_marker(trimmed) {
        return Err(CanonicalAutoSyncError::MarkerSyntax {
            rel_path: rel_path.to_string(),
            line: line_no,
            message: "inline or prefixed openwiki:auto marker is forbidden; place markers alone on their own line".to_string(),
        });
    } else {
        return Ok(None);
    };

    if let Some(after_start) = inner.strip_prefix("openwiki:auto:start") {
        if after_start.is_empty() {
            return Err(CanonicalAutoSyncError::MarkerSyntax {
                rel_path: rel_path.to_string(),
                line: line_no,
                message: "openwiki:auto:start marker is missing required `id=\"...\"`".to_string(),
            });
        }
        if !after_start.starts_with(char::is_whitespace) {
            return Err(CanonicalAutoSyncError::MarkerSyntax {
                rel_path: rel_path.to_string(),
                line: line_no,
                message: format!("malformed openwiki:auto marker `{inner}`"),
            });
        }
        let id = parse_quoted_id_attr(after_start.trim(), rel_path, line_no)?;
        return Ok(Some(MarkerEvent::Start { id, delim }));
    }

    if let Some(after_end) = inner.strip_prefix("openwiki:auto:end") {
        if after_end.is_empty() {
            return Ok(Some(MarkerEvent::End { id: None, delim }));
        }
        if !after_end.starts_with(char::is_whitespace) {
            return Err(CanonicalAutoSyncError::MarkerSyntax {
                rel_path: rel_path.to_string(),
                line: line_no,
                message: format!("malformed openwiki:auto marker `{inner}`"),
            });
        }
        let id = parse_quoted_id_attr(after_end.trim(), rel_path, line_no)?;
        return Ok(Some(MarkerEvent::End {
            id: Some(id),
            delim,
        }));
    }

    Err(CanonicalAutoSyncError::MarkerSyntax {
        rel_path: rel_path.to_string(),
        line: line_no,
        message: format!(
            "unrecognized openwiki:auto directive `{inner}` (expected `openwiki:auto:start` or `openwiki:auto:end`)"
        ),
    })
}

fn parse_doc_regions(
    repo_root: &Path,
    rel_path: &str,
    raw: &str,
    spans: &[LineSpan],
) -> Result<Vec<ParsedRegion>, CanonicalAutoSyncError> {
    let is_mdx = rel_path.ends_with(".mdx");
    let mut fences = CodeFenceTracker::default();
    let mut active: Option<(String, usize, usize, MarkerDelimiter)> = None;
    let mut seen_ids: BTreeSet<String> = BTreeSet::new();
    let mut regions = Vec::new();

    for (idx, span) in spans.iter().enumerate() {
        let line = &raw[span.start..span.content_end];
        if fences.step(line) {
            continue;
        }
        let line_no = idx + 1;
        let Some(event) = parse_marker_line(line, rel_path, line_no, is_mdx)? else {
            continue;
        };
        match event {
            MarkerEvent::Start { id, delim } => {
                if let Some((open_id, _, open_line, _)) = &active {
                    return Err(CanonicalAutoSyncError::MarkerSyntax {
                        rel_path: rel_path.to_string(),
                        line: line_no,
                        message: format!(
                            "nested openwiki:auto:start `{id}` while `{open_id}` (opened at line {open_line}) is still open"
                        ),
                    });
                }
                if !seen_ids.insert(id.clone()) {
                    return Err(CanonicalAutoSyncError::MarkerSyntax {
                        rel_path: rel_path.to_string(),
                        line: line_no,
                        message: format!(
                            "duplicate openwiki:auto region id `{id}` in the same file"
                        ),
                    });
                }
                validate_region_id(repo_root, &id, rel_path, line_no)?;
                active = Some((id, idx, line_no, delim));
            }
            MarkerEvent::End { id: end_id, delim } => {
                let Some((open_id, start_idx, open_line, open_delim)) = active.take() else {
                    return Err(CanonicalAutoSyncError::MarkerSyntax {
                        rel_path: rel_path.to_string(),
                        line: line_no,
                        message: "stray openwiki:auto:end marker without a matching start"
                            .to_string(),
                    });
                };
                if open_delim != delim {
                    return Err(CanonicalAutoSyncError::MarkerSyntax {
                        rel_path: rel_path.to_string(),
                        line: line_no,
                        message: format!(
                            "mismatched delimiter style on openwiki:auto:end: opened with {} at line {open_line}, closed with {}",
                            open_delim.label(),
                            delim.label()
                        ),
                    });
                }
                if let Some(eid) = end_id
                    && eid != open_id
                {
                    return Err(CanonicalAutoSyncError::MarkerSyntax {
                        rel_path: rel_path.to_string(),
                        line: line_no,
                        message: format!(
                            "mismatched openwiki:auto:end id `{eid}` (expected `{open_id}` opened at line {open_line})"
                        ),
                    });
                }
                regions.push(ParsedRegion {
                    id: open_id,
                    start_line_idx: start_idx,
                    end_line_idx: idx,
                });
            }
        }
    }

    if let Some((open_id, _, open_line, _)) = active {
        return Err(CanonicalAutoSyncError::MarkerSyntax {
            rel_path: rel_path.to_string(),
            line: open_line,
            message: format!("unclosed openwiki:auto:start marker for `{open_id}`"),
        });
    }

    Ok(regions)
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

/// Compute a POSIX relative link path from a hosting document (`from_doc_rel`, e.g.
/// `docs/src/explanation/expl-architecture.md`) to any repo-relative target file
/// (`to_target_rel`, e.g. `docs/src/api/vox-compiler.generated.md` or
/// `crates/vox-compiler/src/lib.rs`).
fn relative_link_path(from_doc_rel: &str, to_target_rel: &str) -> String {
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

fn finish_checked_diagram(mut body: String) -> Result<String, CanonicalAutoSyncError> {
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

fn render_compiler_pipeline_inventory(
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

fn render_workspace_layer_summary(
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

fn render_docs_ssot_generator_inventory(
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
        "crates/vox-doc-pipeline/src/pipeline/openwiki_inplace.rs",
    ),
    (
        "openwiki_polyglot",
        "crates/vox-doc-pipeline/src/pipeline/openwiki_polyglot.rs",
    ),
    (
        "openwiki_heal",
        "crates/vox-doc-pipeline/src/pipeline/openwiki_heal.rs",
    ),
];

fn render_openwiki_engine_anchors(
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

fn render_region(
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pipeline::openwiki_polyglot::{
        extract_openwiki_auto_regions, openwiki_build_with_snapshot, openwiki_diff_with_snapshot,
    };
    use std::sync::atomic::{AtomicUsize, Ordering};

    static FIXTURE_COUNTER: AtomicUsize = AtomicUsize::new(0);

    struct TempDirGuard(PathBuf);

    impl TempDirGuard {
        fn new(prefix: &str) -> Self {
            let n = FIXTURE_COUNTER.fetch_add(1, Ordering::Relaxed);
            let dir = std::env::temp_dir().join(format!(
                "vox-openwiki-inplace-{prefix}-{}-{n}",
                std::process::id()
            ));
            let _ = fs::remove_dir_all(&dir);
            fs::create_dir_all(&dir).expect("create temp fixture dir");
            Self(dir)
        }

        fn path(&self) -> &Path {
            &self.0
        }
    }

    impl Drop for TempDirGuard {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn malformed_duplicate_unclosed_nested_mismatched_unknown_and_raw_mdx_html_markers_fail_with_file_and_line()
     {
        let cases: &[(&str, &str, &str, usize)] = &[
            (
                "missing-id",
                "docs/src/case.md",
                "# Title\n\n<!-- openwiki:auto:start -->\nbody\n<!-- openwiki:auto:end -->\n",
                3,
            ),
            (
                "empty-id",
                "docs/src/case.md",
                "# Title\n<!-- openwiki:auto:start id=\"\" -->\n<!-- openwiki:auto:end -->\n",
                2,
            ),
            (
                "duplicate-id",
                "docs/src/case.md",
                "# Title\n<!-- openwiki:auto:start id=\"workspace-layer-summary\" -->\n<!-- openwiki:auto:end -->\n<!-- openwiki:auto:start id=\"workspace-layer-summary\" -->\n<!-- openwiki:auto:end -->\n",
                4,
            ),
            (
                "unclosed-start",
                "docs/src/case.md",
                "# Title\n\n<!-- openwiki:auto:start id=\"workspace-layer-summary\" -->\nno end here\n",
                3,
            ),
            (
                "nested-start",
                "docs/src/case.md",
                "# Title\n<!-- openwiki:auto:start id=\"workspace-layer-summary\" -->\n<!-- openwiki:auto:start id=\"compiler-pipeline-inventory\" -->\n<!-- openwiki:auto:end -->\n<!-- openwiki:auto:end -->\n",
                3,
            ),
            (
                "stray-end",
                "docs/src/case.md",
                "# Title\n\n\n<!-- openwiki:auto:end -->\n",
                4,
            ),
            (
                "mismatched-end-id",
                "docs/src/case.md",
                "# Title\n<!-- openwiki:auto:start id=\"workspace-layer-summary\" -->\n<!-- openwiki:auto:end id=\"other-id\" -->\n",
                3,
            ),
            (
                "mismatched-delimiter",
                "docs/src/case.md",
                "# Title\n<!-- openwiki:auto:start id=\"workspace-layer-summary\" -->\n{/* openwiki:auto:end */}\n",
                3,
            ),
            (
                "unknown-region-id",
                "docs/src/case.md",
                "# Title\n<!-- openwiki:auto:start id=\"nonexistent-region-xyz\" -->\n<!-- openwiki:auto:end -->\n",
                2,
            ),
            (
                "raw-html-in-mdx",
                "docs/src/case.mdx",
                "# Title\n\n<!-- openwiki:auto:start id=\"openwiki-canonical-regions-catalog\" -->\n<!-- openwiki:auto:end -->\n",
                3,
            ),
            (
                "file-symbols-traversal",
                "docs/src/case.md",
                "# Title\n<!-- openwiki:auto:start id=\"file-symbols:../outside.rs\" -->\n<!-- openwiki:auto:end -->\n",
                2,
            ),
            (
                "file-symbols-missing",
                "docs/src/case.md",
                "# Title\n<!-- openwiki:auto:start id=\"file-symbols:src/does_not_exist.rs\" -->\n<!-- openwiki:auto:end -->\n",
                2,
            ),
        ];

        for (label, rel_path, content, expected_line) in cases {
            let tmp = TempDirGuard::new(label);
            let full = tmp.path().join(rel_path);
            fs::create_dir_all(full.parent().unwrap()).unwrap();
            fs::write(&full, content).unwrap();

            let err = sync_canonical_docs_auto_regions(tmp.path(), false)
                .expect_err(&format!("case `{label}` must fail"));
            assert!(
                err.is_marker_syntax_error(),
                "case `{label}` expected MarkerSyntax, got: {err:?}"
            );
            let expected_prefix = format!("{rel_path}:{expected_line}");
            assert!(
                err.to_string().contains(&expected_prefix),
                "case `{label}` error `{err}` must contain `{expected_prefix}`"
            );
        }
    }

    #[test]
    fn fenced_code_examples_in_md_and_mdx_are_ignored_while_live_regions_sync() {
        let tmp = TempDirGuard::new("fenced-mdx");
        let mdx_rel = "docs/src/tutorials/demo.mdx";
        let mdx_path = tmp.path().join(mdx_rel);
        fs::create_dir_all(mdx_path.parent().unwrap()).unwrap();

        let input = concat!(
            "# Tutorial Demo\n\n",
            "   ```markdown\n",
            "   <!-- openwiki:auto:start id=\"interface-inventory\" -->\n",
            "   | Interface | Kind | Source Anchor |\n",
            "   |---|---|---|\n",
            "   | `complete_task` | MCP Tool | `src/main.vox#L14-L18` |\n",
            "   <!-- openwiki:auto:end -->\n",
            "   ```\n\n",
            "       ```diff\n",
            "        <!-- openwiki:auto:start id=\"interface-inventory\" -->\n",
            "       -| `charge_invoice(id: Id[Invoice])` | MCP Tool | `src/billing.vox#L14-L18` |\n",
            "       +| `charge_invoice(id: Id[Invoice], key: str)` | MCP Tool | `src/billing.vox#L28-L34` |\n",
            "        <!-- openwiki:auto:end -->\n",
            "       ```\n\n",
            "~~~markdown\n",
            "<!-- openwiki:auto:start id=\"unknown-in-tilde-fence\" -->\n",
            "```\n",
            "<!-- openwiki:auto:end -->\n",
            "~~~\n\n",
            "## Live Regions Catalog\n\n",
            "{/* openwiki:auto:start id=\"openwiki-canonical-regions-catalog\" */}\n",
            "stale placeholder\n",
            "{/* openwiki:auto:end */}\n"
        );
        fs::write(&mdx_path, input).unwrap();

        let report =
            sync_canonical_docs_auto_regions(tmp.path(), true).expect("mdx sync should succeed");
        assert_eq!(report.files_with_regions, 1);
        assert_eq!(report.updated_files, vec![mdx_rel.to_string()]);

        let updated = fs::read_to_string(&mdx_path).unwrap();
        assert!(updated.contains("   <!-- openwiki:auto:start id=\"interface-inventory\" -->\n   | Interface | Kind | Source Anchor |\n   |---|---|---|\n   | `complete_task` | MCP Tool | `src/main.vox#L14-L18` |\n   <!-- openwiki:auto:end -->"));
        assert!(updated.contains("        <!-- openwiki:auto:start id=\"interface-inventory\" -->\n       -| `charge_invoice(id: Id[Invoice])` | MCP Tool | `src/billing.vox#L14-L18` |\n       +| `charge_invoice(id: Id[Invoice], key: str)` | MCP Tool | `src/billing.vox#L28-L34` |\n        <!-- openwiki:auto:end -->"));
        assert!(!updated.contains("stale placeholder"));
        assert!(updated.contains("openwiki-canonical-regions-catalog"));

        // Verify extract_openwiki_auto_regions skips fenced blocks and extracts MDX JSX regions.
        let extracted = extract_openwiki_auto_regions(&updated);
        assert_eq!(extracted.len(), 1, "{extracted:?}");
        assert!(extracted.contains_key("openwiki-canonical-regions-catalog"));
        assert!(!extracted.contains_key("interface-inventory"));

        // Second check in read-only mode must pass cleanly (idempotent)
        let verify = sync_canonical_docs_auto_regions(tmp.path(), false)
            .expect("verify after write must succeed");
        assert!(verify.updated_files.is_empty());

        // CodeFenceTracker CommonMark backtick info string & tilde closure checks
        let mut tracker = CodeFenceTracker::default();
        assert!(!tracker.is_in_fence());
        assert!(!tracker.step("```inline`code```"));
        assert!(!tracker.is_in_fence());
        assert!(tracker.step("````markdown"));
        assert!(tracker.is_in_fence());
        assert!(tracker.step("```")); // shorter fence does not close
        assert!(tracker.is_in_fence());
        assert!(tracker.step("```` trailing")); // non-empty trailing text does not close
        assert!(tracker.is_in_fence());
        assert!(tracker.step("````"));
        assert!(!tracker.is_in_fence());
    }

    #[test]
    fn inplace_sync_replaces_inner_body_in_full_prunes_removed_items_preserves_prose_and_creates_zero_standalone_wiki_dirs()
     {
        let tmp = TempDirGuard::new("full-replace-prune");
        fs::create_dir_all(tmp.path().join("src")).unwrap();
        fs::create_dir_all(tmp.path().join("docs/src")).unwrap();

        fs::write(
            tmp.path().join("Cargo.toml"),
            "[package]\nname = \"demo-pkg\"\nversion = \"0.1.0\"\n",
        )
        .unwrap();
        fs::write(
            tmp.path().join("src/lib.rs"),
            "pub fn alpha_fn(x: i32) -> i32 {\n    x + 1\n}\n\npub fn beta_removed() -> bool {\n    true\n}\n",
        )
        .unwrap();

        let above =
            "# Human Guide\r\n\r\nHand-written intro paragraph stays byte-identical.\r\n\r\n";
        let below =
            "\r\n## Trailing Human Rationale\r\n\r\nDo not touch this closing rationale.\r\n";
        let doc_path = tmp.path().join("docs/src/guide.md");
        fs::write(
            &doc_path,
            format!(
                "{above}<!-- openwiki:auto:start id=\"interface-inventory\" -->\r\nold content\r\n<!-- openwiki:auto:end -->{below}"
            ),
        )
        .unwrap();

        let first = sync_canonical_docs_auto_regions(tmp.path(), true).expect("first sync");
        assert_eq!(first.updated_files, vec!["docs/src/guide.md".to_string()]);
        let after_first = fs::read_to_string(&doc_path).unwrap();
        assert!(after_first.contains("alpha_fn"));
        assert!(after_first.contains("beta_removed"));
        assert!(after_first.starts_with(above));
        assert!(after_first.ends_with(below));
        assert!(after_first.contains("\r\n"), "CRLF line endings preserved");

        // Mutate source: remove beta_removed and update alpha_fn signature + line shift
        fs::write(
            tmp.path().join("src/lib.rs"),
            "// header line 1\n// header line 2\npub fn alpha_fn(x: i32, y: i32) -> i32 {\n    x + y\n}\n",
        )
        .unwrap();

        // Read-only check must fail with StaleRegions (NOT MarkerSyntax) naming docs/src/guide.md
        let stale_err = sync_canonical_docs_auto_regions(tmp.path(), false)
            .expect_err("stale check must fail after source change");
        assert!(!stale_err.is_marker_syntax_error(), "{stale_err:?}");
        assert!(
            stale_err.to_string().contains("docs/src/guide.md"),
            "{stale_err}"
        );

        // Write sync reusing an explicit PolyglotWikiSnapshot prunes beta_removed and updates alpha_fn
        let snap = extract_polyglot_wiki_snapshot(tmp.path());
        let second = sync_canonical_docs_auto_regions_with_snapshot(tmp.path(), Some(&snap), true)
            .expect("second sync");
        assert_eq!(second.updated_files, vec!["docs/src/guide.md".to_string()]);
        let after_second = fs::read_to_string(&doc_path).unwrap();
        assert!(
            !after_second.contains("beta_removed"),
            "removed symbol must be pruned:\n{after_second}"
        );
        assert!(
            after_second.contains("alpha_fn(x: i32, y: i32) -> i32"),
            "updated signature missing:\n{after_second}"
        );
        assert!(
            after_second.contains("#L3-L5"),
            "updated line anchor missing:\n{after_second}"
        );
        assert!(after_second.starts_with(above));
        assert!(after_second.ends_with(below));
        assert!(!tmp.path().join("docs/wiki").exists());
        assert!(!tmp.path().join("docs/src/openwiki").exists());

        // Exercise snapshot-reusing openwiki_build_with_snapshot / openwiki_diff_with_snapshot into out_dir
        let out_dir = tmp.path().join("isolated-out");
        let built = openwiki_build_with_snapshot(tmp.path(), &snap, true, Some(&out_dir))
            .expect("build with snapshot");
        assert_eq!(built.generated_pages.len(), 6);
        let diff = openwiki_diff_with_snapshot(tmp.path(), &snap, Some(&out_dir))
            .expect("diff with snapshot");
        assert!(!diff.has_changes);
    }

    #[test]
    fn all_five_vox_canonical_region_renderers_emit_valid_diagrams_and_on_disk_targets_in_real_repo()
     {
        let repo_root = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../..")
            .canonicalize()
            .expect("workspace root");

        let specs = [
            (
                "docs/src/explanation/expl-architecture.md",
                "compiler-pipeline-inventory",
            ),
            (
                "docs/src/architecture/where-things-live.md",
                "workspace-layer-summary",
            ),
            (
                "docs/src/architecture/docs-system-ssot.md",
                "docs-ssot-generator-inventory",
            ),
            (
                "docs/src/architecture/openwiki-self-healing-docs-ssot-2026.md",
                "openwiki-engine-anchors",
            ),
            (
                "docs/src/tutorials/tut-knowledgebase-and-openwiki.mdx",
                "openwiki-canonical-regions-catalog",
            ),
        ];

        let catalog: Vec<(String, String)> = specs
            .iter()
            .map(|(doc, id)| ((*doc).to_string(), (*id).to_string()))
            .collect();

        let link_re = regex::Regex::new(r"\]\(([^)#\s]+)(?:#[^)\s]*)?\)").unwrap();

        for (doc_rel, region_id) in specs {
            let rendered_1 = render_region(&repo_root, doc_rel, region_id, &catalog, None)
                .unwrap_or_else(|e| panic!("render {region_id} failed: {e}"));
            let rendered_2 = render_region(&repo_root, doc_rel, region_id, &catalog, None)
                .unwrap_or_else(|e| panic!("render {region_id} second pass failed: {e}"));
            assert!(
                !rendered_1.trim().is_empty(),
                "region `{region_id}` rendered empty"
            );
            assert_eq!(
                rendered_1, rendered_2,
                "region `{region_id}` must be deterministic"
            );
            assert!(
                !rendered_1.contains("```mermaid"),
                "region `{region_id}` must never emit legacy mermaid"
            );
            for fence in vox_diagram::fence::extract(&rendered_1, "vox-diagram") {
                let report = vox_diagram::check(&fence.body);
                assert!(
                    report.valid,
                    "region `{region_id}` emitted invalid vox-diagram: {:?}\n{}",
                    report.diagnostics, fence.body
                );
            }
            let doc_dir = repo_root.join(doc_rel).parent().unwrap().to_path_buf();
            for cap in link_re.captures_iter(&rendered_1) {
                let href = &cap[1];
                if href.starts_with("http://") || href.starts_with("https://") {
                    continue;
                }
                let target = doc_dir.join(href);
                assert!(
                    target.exists(),
                    "region `{region_id}` in `{doc_rel}` emitted broken link `{href}` -> {}",
                    target.display()
                );
            }
        }
    }

    #[test]
    fn rejects_mdx_jsx_markers_in_md_and_inline_or_prefixed_markers_while_allowing_backticked_prose()
     {
        let bad_cases: &[(&str, &str, &str, usize, &str)] = &[
            (
                "jsx-in-md",
                "docs/src/case.md",
                "# Title\n\n{/* openwiki:auto:start id=\"workspace-layer-summary\" */}\n{/* openwiki:auto:end */}\n",
                3,
                "<!-- openwiki:auto:... -->",
            ),
            (
                "prefixed-html-marker",
                "docs/src/case.md",
                "# Title\nSome prose <!-- openwiki:auto:start id=\"workspace-layer-summary\" -->\n<!-- openwiki:auto:end -->\n",
                2,
                "inline or prefixed",
            ),
            (
                "blockquote-prefixed-marker",
                "docs/src/case.md",
                "# Title\n> <!-- openwiki:auto:start id=\"workspace-layer-summary\" -->\n<!-- openwiki:auto:end -->\n",
                2,
                "inline or prefixed",
            ),
            (
                "trailing-text-after-html-marker",
                "docs/src/case.md",
                "# Title\n<!-- openwiki:auto:start id=\"workspace-layer-summary\" --> trailing\n<!-- openwiki:auto:end -->\n",
                2,
                "unterminated or trailing-text",
            ),
            (
                "inline-double-marker",
                "docs/src/case.md",
                "# Title\n<!-- openwiki:auto:start id=\"workspace-layer-summary\" --><!-- openwiki:auto:end -->\n",
                2,
                "inline or multiple",
            ),
            (
                "prefixed-jsx-marker-in-mdx",
                "docs/src/case.mdx",
                "# Title\nProse {/* openwiki:auto:start id=\"openwiki-canonical-regions-catalog\" */}\n{/* openwiki:auto:end */}\n",
                2,
                "inline or prefixed",
            ),
        ];

        for (label, rel_path, content, expected_line, expected_msg) in bad_cases {
            let tmp = TempDirGuard::new(label);
            let full = tmp.path().join(rel_path);
            fs::create_dir_all(full.parent().unwrap()).unwrap();
            fs::write(&full, content).unwrap();

            let err = sync_canonical_docs_auto_regions(tmp.path(), false)
                .expect_err(&format!("case `{label}` must fail"));
            assert!(err.is_marker_syntax_error(), "{label}: {err:?}");
            let msg = err.to_string();
            assert!(
                msg.contains(&format!("{rel_path}:{expected_line}")),
                "{label}: missing file:line in `{msg}`"
            );
            assert!(
                msg.contains(expected_msg),
                "{label}: expected `{expected_msg}` in `{msg}`"
            );
        }

        // Backticked inline mentions in prose must NOT trigger MarkerSyntax.
        let tmp = TempDirGuard::new("backticked-prose-ok");
        let doc = tmp.path().join("docs/src/prose.md");
        fs::create_dir_all(doc.parent().unwrap()).unwrap();
        fs::write(
            &doc,
            "# Prose\n\nUse `<!-- openwiki:auto:start id=\"foo\" -->` and ``{/* openwiki:auto:end */}`` inside docs.\n",
        )
        .unwrap();
        let rep = sync_canonical_docs_auto_regions(tmp.path(), false)
            .expect("backticked prose mentions must pass");
        assert_eq!(rep.files_with_regions, 0);
    }

    #[test]
    fn code_fence_tracker_respects_blockquote_depth() {
        // Non-quoted fence must NOT be closed by `> ``` `.
        let mut t1 = CodeFenceTracker::default();
        assert!(t1.step("```markdown"));
        assert!(t1.is_in_fence());
        assert!(t1.step("> ```"));
        assert!(
            t1.is_in_fence(),
            "`> ``` ` inside non-quoted fence must not close it"
        );
        assert!(t1.step("<!-- openwiki:auto:start id=\"fake\" -->"));
        assert!(t1.is_in_fence());
        assert!(t1.step("```"));
        assert!(!t1.is_in_fence());

        // Fence opened inside a blockquote must close when a line leaves the blockquote.
        let mut t2 = CodeFenceTracker::default();
        assert!(t2.step("> ```markdown"));
        assert!(t2.is_in_fence());
        assert!(t2.step("> <!-- openwiki:auto:start id=\"quoted-example\" -->"));
        assert!(t2.is_in_fence());
        // Dropping below blockquote depth terminates the quoted fence so this line is live prose.
        assert!(!t2.step("<!-- openwiki:auto:start id=\"workspace-layer-summary\" -->"));
        assert!(!t2.is_in_fence());

        // Dropping below blockquote depth onto a new outer fence opens that new fence.
        let mut t3 = CodeFenceTracker::default();
        assert!(t3.step("> ```rust"));
        assert!(t3.is_in_fence());
        assert!(t3.step("~~~text"));
        assert!(t3.is_in_fence());
        assert!(t3.step("~~~"));
        assert!(!t3.is_in_fence());
    }

    #[test]
    fn workspace_layer_summary_counts_test_only_and_other_kinds_so_rows_sum_to_total() {
        let tmp = TempDirGuard::new("layer-summary-math");
        fs::create_dir_all(tmp.path().join("docs/src/architecture")).unwrap();
        fs::write(
            tmp.path().join("docs/src/architecture/layers.toml"),
            concat!(
                "[crates]\n",
                "core-types = { layer = 0, kind = \"library\" }\n",
                "runtime-a = { layer = 3, kind = \"library\" }\n",
                "runtime-bin = { layer = 3, kind = \"binary\" }\n",
                "runtime-harness = { layer = 3, kind = \"test-only\" }\n",
                "plugin-a = { layer = 4, kind = \"plugin\" }\n",
                "cli-bin = { layer = 5, kind = \"binary\" }\n",
                "cli-tests = { layer = 5, kind = \"test-only\" }\n",
                "cli-custom = { layer = 5, kind = \"experimental\" }\n",
            ),
        )
        .unwrap();

        let rendered = render_workspace_layer_summary(
            tmp.path(),
            "docs/src/architecture/where-things-live.md",
        )
        .expect("render workspace layer summary");
        assert!(
            rendered.contains("| Test / Other | Total Crates |"),
            "{rendered}"
        );

        let mut parsed_rows = 0usize;
        let mut grand_sum = 0usize;
        for line in rendered.lines() {
            if !line.starts_with("| `L") {
                continue;
            }
            let cells: Vec<&str> = line.split('|').map(str::trim).collect();
            // ["", "`L0`", hub, libs, bins, plugins, other, total, ""]
            let libs: usize = cells[3].parse().unwrap();
            let bins: usize = cells[4].parse().unwrap();
            let plugins: usize = cells[5].parse().unwrap();
            let other: usize = cells[6].parse().unwrap();
            let total: usize = cells[7].parse().unwrap();
            assert_eq!(
                libs + bins + plugins + other,
                total,
                "row math mismatch on line: {line}"
            );
            grand_sum += total;
            parsed_rows += 1;
        }
        assert_eq!(parsed_rows, 6);
        assert_eq!(grand_sum, 8);
        assert!(rendered.contains("| `L3` |"), "{rendered}");
        assert!(rendered.contains("| 1 | 1 | 0 | 1 | 3 |"), "{rendered}");
        assert!(rendered.contains("| 0 | 1 | 0 | 2 | 3 |"), "{rendered}");
    }

    #[test]
    fn file_symbols_normalizes_dot_slash_and_double_slash_targets() {
        let tmp = TempDirGuard::new("file-symbols-norm");
        fs::create_dir_all(tmp.path().join("src")).unwrap();
        fs::create_dir_all(tmp.path().join("docs/src")).unwrap();
        fs::write(
            tmp.path().join("Cargo.toml"),
            "[package]\nname = \"norm-demo\"\nversion = \"0.1.0\"\n",
        )
        .unwrap();
        fs::write(
            tmp.path().join("src/lib.rs"),
            "pub fn normalized_target_fn() -> u32 {\n    9\n}\n",
        )
        .unwrap();
        let doc = tmp.path().join("docs/src/ref.md");
        fs::write(
            &doc,
            "# Ref\n\n<!-- openwiki:auto:start id=\"file-symbols:./src//lib.rs\" -->\nold\n<!-- openwiki:auto:end -->\n",
        )
        .unwrap();

        let rep = sync_canonical_docs_auto_regions(tmp.path(), true)
            .expect("normalized file-symbols target must sync");
        assert_eq!(rep.updated_files, vec!["docs/src/ref.md".to_string()]);
        let updated = fs::read_to_string(&doc).unwrap();
        assert!(
            updated.contains("normalized_target_fn"),
            "expected extracted symbol after path normalization:\n{updated}"
        );
    }
}
