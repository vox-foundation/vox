//! Line-oriented `openwiki:auto` marker parsing and region nesting validation.

use std::collections::BTreeSet;
use std::path::Path;

use super::region_renderers::validate_region_id;
use super::{CanonicalAutoSyncError, CodeFenceTracker, LineSpan};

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
pub(super) struct ParsedRegion {
    pub(super) id: String,
    pub(super) start_line_idx: usize,
    pub(super) end_line_idx: usize,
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
    if let Some(prefix) = id
        .strip_prefix("env-vars:")
        .or_else(|| id.strip_prefix("mcp-tools:"))
    {
        return !prefix.is_empty()
            && prefix
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | ':' | '-'));
    }
    if let Some(prefix) = id.strip_prefix("cli-subcommand:") {
        let Some(&first) = prefix.as_bytes().first() else {
            return false;
        };
        return (first.is_ascii_lowercase() || first.is_ascii_digit())
            && prefix.chars().all(|c| {
                c.is_ascii_lowercase() || c.is_ascii_digit() || matches!(c, ' ' | '_' | ':' | '-')
            });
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
                "invalid openwiki:auto region id `{id}` (allowed: `[a-z0-9:._/-]+`, `file-symbols:<path>`, `crate-overview:<crate>`, `cli-subcommand:<prefix>`, `mcp-tools:<prefix>`, or `env-vars:<prefix>`)"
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

pub(super) fn parse_doc_regions(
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
