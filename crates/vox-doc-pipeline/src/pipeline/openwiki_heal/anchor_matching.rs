use std::path::Path;

fn replace_line_token_with_boundary(label: &str, old_tok: &str, new_tok: &str) -> String {
    if old_tok == new_tok || !label.contains(old_tok) {
        return label.to_string();
    }
    let bytes = label.as_bytes();
    let old_has_range = old_tok.contains("-L");
    let mut out = String::with_capacity(label.len() + new_tok.len());
    let mut cursor = 0usize;
    while let Some(rel) = label[cursor..].find(old_tok) {
        let start = cursor + rel;
        let end = start + old_tok.len();
        let next_byte = bytes.get(end).copied();
        let boundary_ok = !matches!(next_byte, Some(b'0'..=b'9'))
            && (old_has_range || !label[end..].starts_with("-L"));
        if boundary_ok {
            out.push_str(&label[cursor..start]);
            out.push_str(new_tok);
        } else {
            out.push_str(&label[cursor..end]);
        }
        cursor = end;
    }
    out.push_str(&label[cursor..]);
    out
}

pub(super) fn rewrite_label_line_fragment(label: &str, old_frag: &str, new_frag: &str) -> String {
    if old_frag == new_frag {
        return label.to_string();
    }
    let updated = replace_line_token_with_boundary(label, old_frag, new_frag);
    if let (Some(old_rest), Some(new_rest)) =
        (old_frag.strip_prefix('#'), new_frag.strip_prefix('#'))
    {
        let old_colon = format!(":{old_rest}");
        let new_colon = format!(":{new_rest}");
        replace_line_token_with_boundary(&updated, &old_colon, &new_colon)
    } else {
        updated
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum AutoRegionDelim {
    Html,
    Mdx,
}

pub(super) fn auto_region_marker(line: &str, is_mdx: bool) -> Option<(AutoRegionDelim, bool)> {
    let trimmed = line.trim();
    let (delim, inner) = if is_mdx {
        let rest = trimmed.strip_prefix("{/*")?;
        let inner = rest.strip_suffix("*/}")?;
        if inner.contains("*/}") {
            return None;
        }
        (AutoRegionDelim::Mdx, inner.trim())
    } else {
        let rest = trimmed.strip_prefix("<!--")?;
        let inner = rest.strip_suffix("-->")?;
        if inner.contains("-->") {
            return None;
        }
        (AutoRegionDelim::Html, inner.trim())
    };
    if let Some(after_start) = inner.strip_prefix("openwiki:auto:start")
        && (after_start.is_empty() || after_start.starts_with(char::is_whitespace))
    {
        return Some((delim, true));
    }
    if let Some(after_end) = inner.strip_prefix("openwiki:auto:end")
        && (after_end.is_empty() || after_end.starts_with(char::is_whitespace))
    {
        return Some((delim, false));
    }
    None
}

fn is_file_path_label(label: &str, target_rel: &str) -> bool {
    let clean = label.trim().trim_matches('`').trim();
    if clean.is_empty() {
        return false;
    }
    let no_frag = clean
        .split('#')
        .next()
        .unwrap_or(clean)
        .split(":L")
        .next()
        .unwrap_or(clean)
        .replace('\\', "/");
    let trimmed = no_frag.trim_start_matches("./").trim_start_matches("../");
    if trimmed.is_empty() {
        return false;
    }
    let norm_target = target_rel.replace('\\', "/");
    let file_name = Path::new(&norm_target)
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("");
    trimmed == norm_target
        || (!file_name.is_empty() && trimmed == file_name)
        || ((trimmed.contains('/') || trimmed.contains('.')) && norm_target.ends_with(trimmed))
}

fn contains_symbol_ident(haystack: &str, sym: &str) -> bool {
    if sym.is_empty() {
        return false;
    }
    let is_ident_or_path_byte =
        |b: u8| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-' | b'.' | b'/');
    let bytes = haystack.as_bytes();
    for (idx, _) in haystack.match_indices(sym) {
        let before_ok = idx == 0 || !is_ident_or_path_byte(bytes[idx - 1]);
        let after_idx = idx + sym.len();
        let after_ok = after_idx >= bytes.len() || !is_ident_or_path_byte(bytes[after_idx]);
        if before_ok && after_ok {
            return true;
        }
    }
    false
}

fn extract_backticked_spans(s: &str) -> Vec<&str> {
    let bytes = s.as_bytes();
    let mut spans = Vec::new();
    let mut i = 0usize;
    while i < bytes.len() {
        if bytes[i] == b'`' {
            let tick_start = i;
            while i < bytes.len() && bytes[i] == b'`' {
                i += 1;
            }
            let tick_len = i - tick_start;
            let content_start = i;
            let mut j = i;
            let mut found = None;
            while j < bytes.len() {
                if bytes[j] == b'`' {
                    let close_start = j;
                    while j < bytes.len() && bytes[j] == b'`' {
                        j += 1;
                    }
                    if j - close_start == tick_len {
                        found = Some((close_start, j));
                        break;
                    }
                } else {
                    j += 1;
                }
            }
            if let Some((content_end, next_i)) = found {
                spans.push(&s[content_start..content_end]);
                i = next_i;
            }
        } else {
            i += 1;
        }
    }
    spans
}

#[allow(clippy::too_many_arguments)]
pub(super) fn disambiguate_symbol_span(
    syms: &[(String, (usize, usize))],
    target_rel: &str,
    label: Option<&str>,
    line: &str,
    match_start: usize,
    match_end: usize,
    prev_match_end: usize,
    has_prev_match: bool,
    next_match_start: usize,
    has_next_match: bool,
) -> Option<(usize, usize)> {
    // (1) Non-file-path Markdown link label: match ONLY a backticked identifier inside `label`
    // or an exact trimmed symbol (`sym` / `sym()`). If no symbol matches, return `None`
    // immediately so an explicit symbol link (e.g. `[`old_fn`]`) or prose label never falls
    // through and grabs an unrelated symbol elsewhere on the line.
    if let Some(lbl) = label
        && !is_file_path_label(lbl, target_rel)
    {
        let trimmed = lbl.trim();
        let backticked = extract_backticked_spans(lbl);
        return syms
            .iter()
            .filter(|(sym, _)| {
                trimmed == sym.as_str()
                    || (trimmed.ends_with("()") && &trimmed[..trimmed.len() - 2] == sym.as_str())
                    || backticked
                        .iter()
                        .any(|code| contains_symbol_ident(code, sym.as_str()))
            })
            .max_by_key(|(sym, _)| sym.len())
            .map(|(_, span)| *span);
    }

    // (2) Bracket citations and file-path Markdown links: search ONLY the neighboring windows
    // `[prev_match_end..match_start]` and `[match_end..next_match_start]` for backticked
    // `` `{sym}` `` / `` `{sym}()` `` occurrences, excluding symbols strictly closer to a
    // neighboring match and choosing the closest symbol by byte distance.
    let left_window = &line[prev_match_end..match_start];
    let right_window = &line[match_end..next_match_start];
    let mut best: Option<((usize, u8, std::cmp::Reverse<usize>), (usize, usize))> = None;

    for (sym, span) in syms {
        let needles = [format!("`{sym}`"), format!("`{sym}()`")];
        for needle in &needles {
            for (rel_start, _) in left_window.match_indices(needle.as_str()) {
                let occ_start = prev_match_end + rel_start;
                let occ_end = occ_start + needle.len();
                let dist_to_cur = match_start - occ_end;
                if has_prev_match && (occ_start - prev_match_end) < dist_to_cur {
                    continue;
                }
                let key = (dist_to_cur, 0u8, std::cmp::Reverse(sym.len()));
                if best.is_none_or(|(best_key, _)| key < best_key) {
                    best = Some((key, *span));
                }
            }
            for (rel_start, _) in right_window.match_indices(needle.as_str()) {
                let occ_start = match_end + rel_start;
                let occ_end = occ_start + needle.len();
                let dist_to_cur = occ_start - match_end;
                if has_next_match && (next_match_start - occ_end) < dist_to_cur {
                    continue;
                }
                let key = (dist_to_cur, 1u8, std::cmp::Reverse(sym.len()));
                if best.is_none_or(|(best_key, _)| key < best_key) {
                    best = Some((key, *span));
                }
            }
        }
    }
    if let Some((_, span)) = best {
        return Some(span);
    }

    // Require an explicit symbol match in `label` or nearby backticks; never rewrite unnamed
    // file/line anchors (e.g. YAML line ranges, script anchors, or `lib.rs#L1`) blindly.
    None
}

pub(super) fn resolve_relative_href(doc_rel_path: &str, href: &str) -> String {
    let mut doc_parts: Vec<String> = Path::new(doc_rel_path)
        .parent()
        .map(|p| {
            p.iter()
                .filter_map(|c| c.to_str().map(str::to_string))
                .collect()
        })
        .unwrap_or_default();
    for seg in href.replace('\\', "/").split('/') {
        match seg {
            "" | "." => {}
            ".." => {
                let _ = doc_parts.pop();
            }
            other => doc_parts.push(other.to_string()),
        }
    }
    doc_parts.join("/")
}
