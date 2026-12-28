use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use regex::Regex;

use crate::pipeline::openwiki_inplace::CodeFenceTracker;
use crate::pipeline::openwiki_polyglot::{PolyglotWikiSnapshot, extract_polyglot_wiki_snapshot};

use super::anchor_matching::{
    AutoRegionDelim, auto_region_marker, disambiguate_symbol_span, resolve_relative_href,
    rewrite_label_line_fragment,
};

/// Repair shifted `#L<start>-L<end>` or `:L<start>-L<end>` source references in `markdown` by
/// matching adjacent symbol identifiers against the live polyglot symbol index (`WIKI-03`).
/// Symbol line spans indexed by source file, built once per run. Building it parses the whole
/// polyglot repo snapshot, so callers repairing many pages must share one index.
pub struct AnchorIndex {
    /// file -> (symbol, (start, end)) sorted by symbol, matching the old `BTreeMap` iteration order.
    by_file: std::collections::HashMap<String, Vec<(String, (usize, usize))>>,
    link_re: Regex,
    cite_re: Regex,
}

impl AnchorIndex {
    pub fn build(repo_root: &Path) -> Option<Self> {
        Self::from_snapshot(&extract_polyglot_wiki_snapshot(repo_root))
    }

    pub fn from_snapshot(snapshot: &PolyglotWikiSnapshot) -> Option<Self> {
        Self::from_snapshot_filtered(snapshot, None)
    }

    /// Build an anchor index from `snapshot`, optionally restricted to `allowed_files`
    /// (normalized `/` repo-relative paths) and excluding any `(file, symbol)` or short-name key
    /// that maps to more than one distinct `(start_line, end_line)` span in the same file.
    pub fn from_snapshot_filtered(
        snapshot: &PolyglotWikiSnapshot,
        allowed_files: Option<&BTreeSet<String>>,
    ) -> Option<Self> {
        let mut by_file_and_symbol: BTreeMap<(String, String), Option<(usize, usize)>> =
            BTreeMap::new();
        let mut record_span =
            |file: String, sym: String, span: (usize, usize)| match by_file_and_symbol
                .entry((file, sym))
            {
                std::collections::btree_map::Entry::Vacant(e) => {
                    e.insert(Some(span));
                }
                std::collections::btree_map::Entry::Occupied(mut e) => {
                    if let Some(existing) = *e.get()
                        && existing != span
                    {
                        e.insert(None);
                    }
                }
            };

        for item in snapshot
            .interfaces
            .iter()
            .chain(snapshot.schemas.iter())
            .chain(snapshot.gui_surfaces.iter())
            .chain(snapshot.workflows.iter())
        {
            // Skip synthetic file-header catch-alls (e.g. YAML workflows / runbook L1-L40 spans)
            // that do not track a real named symbol span.
            if matches!(item.kind.as_str(), "ci_workflow" | "runbook" | "file")
                || item.name == "<file>"
            {
                continue;
            }
            let norm_path = item.rel_path.replace('\\', "/");
            if let Some(allowed) = allowed_files
                && !allowed.contains(&norm_path)
            {
                continue;
            }
            let span = (item.start_line, item.end_line);
            record_span(norm_path.clone(), item.name.clone(), span);
            if let Some(short) = item.name.rsplit("::").next()
                && short != item.name
            {
                record_span(norm_path, short.to_string(), span);
            }
        }
        let mut by_file: std::collections::HashMap<String, Vec<(String, (usize, usize))>> =
            std::collections::HashMap::new();
        for ((file, sym), span_opt) in by_file_and_symbol {
            if let Some(span) = span_opt {
                by_file.entry(file).or_default().push((sym, span));
            }
        }
        let link_re = Regex::new(r"\[([^\]]+)\]\(([^)\s#]+)(#L(\d+)(?:-L(\d+))?)\)").ok()?;
        let cite_re = Regex::new(r"\[([^\]\s:]+):L(\d+)(?:-L(\d+))?\]").ok()?;
        Some(Self {
            by_file,
            link_re,
            cite_re,
        })
    }
}

pub fn repair_shifted_line_anchors_in_markdown(
    repo_root: &Path,
    doc_rel_path: &str,
    markdown: &str,
) -> (String, usize) {
    match AnchorIndex::build(repo_root) {
        Some(index) => repair_shifted_line_anchors_with_index(&index, doc_rel_path, markdown),
        None => (markdown.to_string(), 0),
    }
}

enum AnchorMatch<'a> {
    MarkdownLink {
        start: usize,
        end: usize,
        label: &'a str,
        target_href: &'a str,
        old_frag: &'a str,
        old_start: usize,
        old_end: usize,
    },
    ColonCitation {
        start: usize,
        end: usize,
        raw_path: &'a str,
        old_start: usize,
        old_end: usize,
        had_range: bool,
    },
}

impl AnchorMatch<'_> {
    fn span(&self) -> (usize, usize) {
        match *self {
            Self::MarkdownLink { start, end, .. } | Self::ColonCitation { start, end, .. } => {
                (start, end)
            }
        }
    }
}

pub fn repair_shifted_line_anchors_with_index(
    index: &AnchorIndex,
    doc_rel_path: &str,
    markdown: &str,
) -> (String, usize) {
    let line_ending = if markdown.contains("\r\n") {
        "\r\n"
    } else {
        "\n"
    };
    let mut fence_tracker = CodeFenceTracker::default();
    let mut active_auto_region: Option<AutoRegionDelim> = None;
    let mut repairs = 0usize;
    let mut out = String::with_capacity(markdown.len());

    let is_mdx = doc_rel_path
        .rsplit('.')
        .next()
        .is_some_and(|ext| ext.eq_ignore_ascii_case("mdx"));
    for line in markdown.lines() {
        if fence_tracker.step(line) {
            out.push_str(line);
            out.push_str(line_ending);
            continue;
        }
        if let Some((delim, is_start)) = auto_region_marker(line, is_mdx) {
            if is_start {
                if active_auto_region.is_none() {
                    active_auto_region = Some(delim);
                }
            } else if active_auto_region == Some(delim) {
                active_auto_region = None;
            }
            out.push_str(line);
            out.push_str(line_ending);
            continue;
        }
        if active_auto_region.is_some() || (!line.contains("#L") && !line.contains(":L")) {
            out.push_str(line);
            out.push_str(line_ending);
            continue;
        }

        let mut matches: Vec<AnchorMatch<'_>> = Vec::new();
        if line.contains("#L") {
            for caps in index.link_re.captures_iter(line) {
                let Some(m) = caps.get(0) else { continue };
                let Some(label) = caps.get(1).map(|c| c.as_str()) else {
                    continue;
                };
                let Some(target_href) = caps.get(2).map(|c| c.as_str()) else {
                    continue;
                };
                let Some(old_frag) = caps.get(3).map(|c| c.as_str()) else {
                    continue;
                };
                let old_start = caps
                    .get(4)
                    .and_then(|c| c.as_str().parse::<usize>().ok())
                    .unwrap_or(0);
                let old_end = caps
                    .get(5)
                    .and_then(|c| c.as_str().parse::<usize>().ok())
                    .unwrap_or(old_start);
                matches.push(AnchorMatch::MarkdownLink {
                    start: m.start(),
                    end: m.end(),
                    label,
                    target_href,
                    old_frag,
                    old_start,
                    old_end,
                });
            }
        }
        if line.contains(":L") {
            let bytes = line.as_bytes();
            for caps in index.cite_re.captures_iter(line) {
                let Some(m) = caps.get(0) else { continue };
                if bytes.get(m.end()) == Some(&b'(') {
                    continue;
                }
                let Some(raw_path) = caps.get(1).map(|c| c.as_str()) else {
                    continue;
                };
                let old_start = caps
                    .get(2)
                    .and_then(|c| c.as_str().parse::<usize>().ok())
                    .unwrap_or(0);
                let end_cap = caps.get(3).and_then(|c| c.as_str().parse::<usize>().ok());
                let (old_end, had_range) = match end_cap {
                    Some(e) => (e, true),
                    None => (old_start, false),
                };
                matches.push(AnchorMatch::ColonCitation {
                    start: m.start(),
                    end: m.end(),
                    raw_path,
                    old_start,
                    old_end,
                    had_range,
                });
            }
        }

        if matches.is_empty() {
            out.push_str(line);
            out.push_str(line_ending);
            continue;
        }

        matches.sort_by_key(|m| m.span());
        let mut non_overlapping: Vec<AnchorMatch<'_>> = Vec::with_capacity(matches.len());
        let mut last_end = 0usize;
        for m in matches {
            let (s, e) = m.span();
            if s < last_end {
                continue;
            }
            last_end = e;
            non_overlapping.push(m);
        }

        let mut rebuilt = String::with_capacity(line.len());
        let mut cursor = 0usize;

        for (idx, m) in non_overlapping.iter().enumerate() {
            let (m_start, m_end) = m.span();
            let has_prev = idx > 0;
            let prev_match_end = if has_prev {
                non_overlapping[idx - 1].span().1
            } else {
                0
            };
            let has_next = idx + 1 < non_overlapping.len();
            let next_match_start = if has_next {
                non_overlapping[idx + 1].span().0
            } else {
                line.len()
            };

            let replacement = match *m {
                AnchorMatch::MarkdownLink {
                    label,
                    target_href,
                    old_frag,
                    old_start,
                    old_end,
                    ..
                } => {
                    let normalized_target = resolve_relative_href(doc_rel_path, target_href);
                    let norm_href = target_href.replace('\\', "/");
                    let trimmed_href = norm_href.trim_start_matches("./");
                    let (target_rel, syms) = if let Some(s) = index.by_file.get(&normalized_target)
                    {
                        (normalized_target.as_str(), Some(s))
                    } else if let Some(s) = index.by_file.get(trimmed_href) {
                        (trimmed_href, Some(s))
                    } else {
                        (normalized_target.as_str(), None)
                    };
                    syms.and_then(|s| {
                        disambiguate_symbol_span(
                            s,
                            target_rel,
                            Some(label),
                            line,
                            m_start,
                            m_end,
                            prev_match_end,
                            has_prev,
                            next_match_start,
                            has_next,
                        )
                    })
                    .filter(|&(new_start, new_end)| new_start != old_start || new_end != old_end)
                    .map(|(new_start, new_end)| {
                        let new_frag = if new_end > new_start {
                            format!("#L{new_start}-L{new_end}")
                        } else {
                            format!("#L{new_start}")
                        };
                        let new_label = rewrite_label_line_fragment(label, old_frag, &new_frag);
                        format!("[{new_label}]({target_href}{new_frag})")
                    })
                }
                AnchorMatch::ColonCitation {
                    raw_path,
                    old_start,
                    old_end,
                    had_range,
                    ..
                } => {
                    let norm_rel = raw_path.replace('\\', "/");
                    let trimmed_rel = norm_rel.trim_start_matches("./");
                    let resolved = resolve_relative_href(doc_rel_path, raw_path);
                    let (target_rel, syms) = if let Some(s) = index.by_file.get(trimmed_rel) {
                        (trimmed_rel, Some(s))
                    } else if let Some(s) = index.by_file.get(&resolved) {
                        (resolved.as_str(), Some(s))
                    } else {
                        (trimmed_rel, None)
                    };
                    syms.and_then(|s| {
                        disambiguate_symbol_span(
                            s,
                            target_rel,
                            None,
                            line,
                            m_start,
                            m_end,
                            prev_match_end,
                            has_prev,
                            next_match_start,
                            has_next,
                        )
                    })
                    .filter(|&(new_start, new_end)| new_start != old_start || new_end != old_end)
                    .map(|(new_start, new_end)| {
                        if new_end > new_start || had_range {
                            format!("[{raw_path}:L{new_start}-L{new_end}]")
                        } else {
                            format!("[{raw_path}:L{new_start}]")
                        }
                    })
                }
            };

            rebuilt.push_str(&line[cursor..m_start]);
            if let Some(repl) = replacement {
                rebuilt.push_str(&repl);
                repairs += 1;
            } else {
                rebuilt.push_str(&line[m_start..m_end]);
            }
            cursor = m_end;
        }
        rebuilt.push_str(&line[cursor..]);
        out.push_str(&rebuilt);
        out.push_str(line_ending);
    }

    if repairs == 0 {
        return (markdown.to_string(), 0);
    }
    if !markdown.ends_with('\n') && out.ends_with(line_ending) {
        out.truncate(out.len() - line_ending.len());
    }
    (out, repairs)
}
