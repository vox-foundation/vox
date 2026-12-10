//! TypeScript / Svelte / `.d.ts` signature extractor for Vox interop (`vox import-types`).
//!
//! Parses `.d.ts`, `.tsx`, `.ts`, `.mjs`, and Svelte 5 `<script lang="ts">` blocks with zero
//! external dependencies, producing strict `.vox` `extern component` / `extern fn` / `type`
//! declarations and `.vox.types.json` metadata. Any `any` / `unknown` prop or parameter fails
//! fast with [`TypeImportError`] (`zero any fallback`).

use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;
use std::path::Path;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TypeImportError {
    pub code: String,
    pub message: String,
    pub symbol: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ImportedProp {
    pub name: String,
    pub ts_type: String,
    pub vox_type: String,
    pub optional: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ImportedComponent {
    pub name: String,
    pub module_spec: String,
    pub props: Vec<ImportedProp>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ImportedFunction {
    pub name: String,
    pub module_spec: String,
    pub params: Vec<ImportedProp>,
    pub return_ts_type: String,
    pub return_vox_type: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ImportedRecord {
    pub name: String,
    pub fields: Vec<ImportedProp>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TypeImportOutput {
    pub schema_version: u32,
    pub source_path: String,
    pub module_spec: String,
    pub records: Vec<ImportedRecord>,
    pub components: Vec<ImportedComponent>,
    pub functions: Vec<ImportedFunction>,
    #[serde(skip_serializing)]
    pub vox_source: String,
    #[serde(skip_serializing)]
    pub vox_types_json: String,
}

/// Extract typed component, record, and function signatures from TS / `.d.ts` / TSX / Svelte 5.
pub fn extract_types_from_source(
    source: &str,
    file_path: &str,
    module_spec_override: Option<&str>,
) -> Result<TypeImportOutput, Vec<TypeImportError>> {
    let default_stem = file_stem_pascal(file_path);
    let module_spec = module_spec_override
        .map(str::to_string)
        .unwrap_or_else(|| default_module_spec(file_path));
    let script_body = extract_ts_script_surface(source, file_path);

    let mut errors = Vec::new();
    let mut records = Vec::new();
    let mut components = Vec::new();
    let mut functions = Vec::new();
    let mut seen_components = BTreeSet::new();
    let mut seen_records = BTreeSet::new();
    let mut seen_functions = BTreeSet::new();

    // 1. Named `interface Foo { ... }` and `type Foo = { ... }` declarations.
    for (name, body) in extract_brace_type_decls(&script_body) {
        let props = parse_object_type_members(&name, &body, &mut errors);
        if name == "Props" {
            let comp_name = default_stem.clone();
            if seen_components.insert(comp_name.clone()) {
                components.push(ImportedComponent {
                    name: comp_name,
                    module_spec: module_spec.clone(),
                    props,
                });
            }
        } else if let Some(prefix) = name.strip_suffix("Props")
            && !prefix.is_empty()
            && is_pascal_case(prefix)
        {
            if seen_components.insert(prefix.to_string()) {
                components.push(ImportedComponent {
                    name: prefix.to_string(),
                    module_spec: module_spec.clone(),
                    props,
                });
            }
        } else if is_pascal_case(&name) && seen_records.insert(name.clone()) {
            records.push(ImportedRecord {
                name,
                fields: props,
            });
        }
    }

    // 2. Svelte 5 inline `let { ... }: { ... } = $props()` when no `interface Props` existed.
    if components.is_empty()
        && let Some(inline_body) = extract_svelte_inline_props(&script_body)
    {
        let comp_name = default_stem.clone();
        let props = parse_object_type_members(&comp_name, &inline_body, &mut errors);
        if seen_components.insert(comp_name.clone()) {
            components.push(ImportedComponent {
                name: comp_name,
                module_spec: module_spec.clone(),
                props,
            });
        }
    }

    // 3. Exported React components with inline prop object annotations + exported functions.
    for (name, params_raw, ret_raw) in extract_exported_functions(&script_body) {
        if is_pascal_case(&name) {
            if !seen_components.contains(&name)
                && let Some(inline_body) = extract_inline_component_props(&params_raw)
            {
                let props = parse_object_type_members(&name, &inline_body, &mut errors);
                seen_components.insert(name.clone());
                components.push(ImportedComponent {
                    name,
                    module_spec: module_spec.clone(),
                    props,
                });
            }
            continue;
        }
        if !seen_functions.insert(name.clone()) {
            continue;
        }
        let params = parse_fn_params(&name, &params_raw, &mut errors);
        let ret_ts = ret_raw
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .unwrap_or("void")
            .to_string();
        let return_vox_type = match ts_type_to_vox(&ret_ts, false) {
            Ok(v) => v,
            Err(reason) => {
                errors.push(TypeImportError {
                    code: "vox/import-types/untyped-return".to_string(),
                    message: format!("Function `{name}` return type rejected: {reason}"),
                    symbol: name.clone(),
                });
                "Unit".to_string()
            }
        };
        functions.push(ImportedFunction {
            name,
            module_spec: module_spec.clone(),
            params,
            return_ts_type: ret_ts,
            return_vox_type,
        });
    }

    if !errors.is_empty() {
        return Err(errors);
    }

    let vox_source = render_vox_decls(&records, &components, &functions);
    let mut out = TypeImportOutput {
        schema_version: 1,
        source_path: file_path.to_string(),
        module_spec,
        records,
        components,
        functions,
        vox_source,
        vox_types_json: String::new(),
    };
    out.vox_types_json =
        serde_json::to_string_pretty(&out).unwrap_or_else(|_| "{\"schema_version\":1}".into());
    Ok(out)
}

fn default_module_spec(file_path: &str) -> String {
    let file_name = Path::new(file_path)
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or(file_path);
    if let Some(stripped) = file_name.strip_suffix(".d.ts") {
        format!("./{stripped}")
    } else if let Some(stripped) = file_name.strip_suffix(".ts") {
        format!("./{stripped}")
    } else if let Some(stripped) = file_name.strip_suffix(".tsx") {
        format!("./{stripped}")
    } else {
        format!("./{file_name}")
    }
}

fn file_stem_pascal(file_path: &str) -> String {
    let raw = Path::new(file_path)
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("ImportedComponent");
    let raw = raw.strip_suffix(".d").unwrap_or(raw);
    let mut out = String::new();
    for part in raw.split(|c: char| !c.is_ascii_alphanumeric()) {
        if part.is_empty() {
            continue;
        }
        let mut chars = part.chars();
        if let Some(first) = chars.next() {
            out.push(first.to_ascii_uppercase());
            out.extend(chars);
        }
    }
    if out.is_empty() {
        "ImportedComponent".to_string()
    } else {
        out
    }
}

fn is_pascal_case(name: &str) -> bool {
    name.chars().next().is_some_and(|c| c.is_ascii_uppercase())
}

fn is_sfc_source(source: &str, file_path: &str) -> bool {
    let lower = file_path.to_ascii_lowercase();
    if lower.ends_with(".svelte") || lower.ends_with(".html") || lower.ends_with(".htm") {
        return true;
    }
    if lower.ends_with(".ts")
        || lower.ends_with(".tsx")
        || lower.ends_with(".mts")
        || lower.ends_with(".cts")
        || lower.ends_with(".mjs")
        || lower.ends_with(".cjs")
        || lower.ends_with(".js")
        || lower.ends_with(".jsx")
    {
        return false;
    }
    source.trim_start().starts_with('<')
}

fn extract_ts_script_surface(source: &str, file_path: &str) -> String {
    if is_sfc_source(source, file_path) {
        let mut buf = String::new();
        let mut rest = source;
        while let Some(open_idx) = rest.find("<script") {
            let after_open = &rest[open_idx..];
            let Some(gt) = after_open.find('>') else {
                break;
            };
            let after_gt = &after_open[gt + 1..];
            let Some(close_idx) = after_gt.find("</script>") else {
                break;
            };
            buf.push_str(&after_gt[..close_idx]);
            buf.push('\n');
            rest = &after_gt[close_idx + "</script>".len()..];
        }
        if !buf.is_empty() {
            return strip_ts_comments(&buf);
        }
    }
    strip_ts_comments(source)
}

fn strip_ts_comments(src: &str) -> String {
    let mut out = String::with_capacity(src.len());
    let mut chars = src.char_indices().peekable();
    let mut quote: Option<char> = None;
    while let Some((_, ch)) = chars.next() {
        if let Some(q) = quote {
            out.push(ch);
            if ch == '\\' {
                if let Some((_, next_ch)) = chars.next() {
                    out.push(next_ch);
                }
            } else if ch == q {
                quote = None;
            }
            continue;
        }
        if matches!(ch, '"' | '\'' | '`') {
            quote = Some(ch);
            out.push(ch);
            continue;
        }
        if ch == '/' {
            if chars.peek().is_some_and(|(_, next_ch)| *next_ch == '/') {
                let _ = chars.next();
                for (_, c) in chars.by_ref() {
                    if c == '\n' {
                        out.push('\n');
                        break;
                    }
                }
                continue;
            }
            if chars.peek().is_some_and(|(_, next_ch)| *next_ch == '*') {
                let _ = chars.next();
                while let Some((_, c)) = chars.next() {
                    if c == '\n' {
                        out.push('\n');
                    } else if c == '*' && chars.peek().is_some_and(|(_, next_ch)| *next_ch == '/') {
                        let _ = chars.next();
                        break;
                    }
                }
                continue;
            }
        }
        out.push(ch);
    }
    out
}

fn find_matching_delim(src: &str, open_idx: usize, open: u8, close: u8) -> Option<usize> {
    let open_ch = open as char;
    let close_ch = close as char;
    let slice = src.get(open_idx..)?;
    let mut depth = 0i32;
    let mut quote: Option<char> = None;
    let mut escaped = false;
    for (rel, ch) in slice.char_indices() {
        if let Some(q) = quote {
            if escaped {
                escaped = false;
                continue;
            }
            if ch == '\\' {
                escaped = true;
                continue;
            }
            if ch == q {
                quote = None;
            }
            continue;
        }
        if matches!(ch, '"' | '\'' | '`') {
            quote = Some(ch);
        } else if ch == open_ch {
            depth += 1;
        } else if ch == close_ch {
            depth -= 1;
            if depth == 0 {
                return Some(open_idx + rel);
            }
        }
    }
    None
}

fn extract_brace_type_decls(src: &str) -> Vec<(String, String)> {
    let mut out = Vec::new();
    let mut idx = 0;
    while idx < src.len() {
        let slice = &src[idx..];
        let next_iface = slice.find("interface ");
        let next_type = slice.find("type ");
        let (rel, kw_len) = match (next_iface, next_type) {
            (Some(a), Some(b)) if a <= b => (a, "interface ".len()),
            (Some(_), Some(b)) => (b, "type ".len()),
            (Some(a), None) => (a, "interface ".len()),
            (None, Some(b)) => (b, "type ".len()),
            (None, None) => break,
        };
        let abs = idx + rel;
        let boundary_ok = abs == 0
            || !src.as_bytes()[abs - 1].is_ascii_alphanumeric() && src.as_bytes()[abs - 1] != b'_';
        if !boundary_ok {
            idx = abs + kw_len;
            continue;
        }
        let after_kw = src[abs + kw_len..].trim_start();
        let name_end = after_kw
            .find(|c: char| !(c.is_ascii_alphanumeric() || c == '_'))
            .unwrap_or(after_kw.len());
        let name = &after_kw[..name_end];
        if name.is_empty() {
            idx = abs + kw_len;
            continue;
        }
        let rest_after_name = after_kw[name_end..].trim_start();
        let is_match = if kw_len == "interface ".len() {
            rest_after_name.starts_with('{') || rest_after_name.starts_with("extends ")
        } else {
            rest_after_name.starts_with('=') && rest_after_name[1..].trim_start().starts_with('{')
        };
        if !is_match {
            idx = abs + kw_len + name_end;
            continue;
        }
        let brace_rel = match src[abs..].find('{') {
            Some(b) => abs + b,
            None => break,
        };
        if let Some(close_idx) = find_matching_delim(src, brace_rel, b'{', b'}') {
            out.push((name.to_string(), src[brace_rel + 1..close_idx].to_string()));
            idx = close_idx + 1;
        } else {
            break;
        }
    }
    out
}

fn extract_svelte_inline_props(src: &str) -> Option<String> {
    let marker = "$props";
    let mut search_from = 0;
    while let Some(rel) = src[search_from..].find(marker) {
        let pos = search_from + rel;
        search_from = pos + marker.len();
        let after_marker = src[pos + marker.len()..].trim_start();
        if !after_marker.starts_with('(') && !after_marker.starts_with('<') {
            continue;
        }
        let before_props = src[..pos].trim_end();
        if !before_props.ends_with('=')
            || before_props.ends_with("==")
            || before_props.ends_with("!=")
            || before_props.ends_with("<=")
            || before_props.ends_with(">=")
        {
            continue;
        }
        let eq_idx = before_props.len() - 1;
        let prefix = &src[..eq_idx];
        for kw in ["let", "const"] {
            let mut kw_from = 0;
            while let Some(kw_rel) = prefix[kw_from..].find(kw) {
                let kw_abs = kw_from + kw_rel;
                kw_from = kw_abs + kw.len();
                let before_ok = kw_abs == 0
                    || (!prefix.as_bytes()[kw_abs - 1].is_ascii_alphanumeric()
                        && prefix.as_bytes()[kw_abs - 1] != b'_');
                let after_kw_slice = &prefix[kw_abs + kw.len()..];
                let after_ok = after_kw_slice
                    .chars()
                    .next()
                    .is_some_and(char::is_whitespace);
                if !before_ok || !after_ok {
                    continue;
                }
                let trimmed_lhs = after_kw_slice.trim_start();
                if !trimmed_lhs.starts_with('{') {
                    continue;
                }
                let lhs_open = eq_idx - trimmed_lhs.len();
                let Some(lhs_close) = find_matching_delim(src, lhs_open, b'{', b'}') else {
                    continue;
                };
                if lhs_close >= eq_idx {
                    continue;
                }
                let after_lhs = src[lhs_close + 1..eq_idx].trim_start();
                let Some(after_colon) = after_lhs.strip_prefix(':') else {
                    continue;
                };
                let trimmed_ty = after_colon.trim_start();
                if !trimmed_ty.starts_with('{') {
                    continue;
                }
                let ty_open = eq_idx - trimmed_ty.len();
                let Some(ty_close) = find_matching_delim(src, ty_open, b'{', b'}') else {
                    continue;
                };
                if ty_close < eq_idx && src[ty_close + 1..eq_idx].trim().is_empty() {
                    return Some(src[ty_open + 1..ty_close].to_string());
                }
            }
        }
    }
    None
}

fn scan_ts_return_type(after_colon: &str) -> String {
    let mut depth_paren = 0i32;
    let mut depth_brace = 0i32;
    let mut depth_bracket = 0i32;
    let mut depth_angle = 0i32;
    let mut quote: Option<char> = None;
    let mut escaped = false;
    let mut prev_sig = '\0';
    let mut last_sig = ':';

    for (i, ch) in after_colon.char_indices() {
        if let Some(q) = quote {
            if escaped {
                escaped = false;
                continue;
            }
            if ch == '\\' {
                escaped = true;
                continue;
            }
            if ch == q {
                quote = None;
                prev_sig = last_sig;
                last_sig = q;
            }
            continue;
        }
        let at_top = depth_paren == 0 && depth_brace == 0 && depth_bracket == 0 && depth_angle == 0;
        match ch {
            '"' | '\'' | '`' => {
                quote = Some(ch);
            }
            '(' => {
                depth_paren += 1;
            }
            ')' => {
                depth_paren = (depth_paren - 1).max(0);
                if depth_paren == 0 && depth_brace == 0 && depth_bracket == 0 && depth_angle == 0 {
                    prev_sig = last_sig;
                    last_sig = ')';
                }
            }
            '[' => {
                depth_bracket += 1;
            }
            ']' => {
                depth_bracket = (depth_bracket - 1).max(0);
                if depth_paren == 0 && depth_brace == 0 && depth_bracket == 0 && depth_angle == 0 {
                    prev_sig = last_sig;
                    last_sig = ']';
                }
            }
            '<' => {
                depth_angle += 1;
            }
            '>' => {
                if after_colon[..i].ends_with('=') {
                    if at_top {
                        prev_sig = '=';
                        last_sig = '>';
                    }
                } else {
                    depth_angle = (depth_angle - 1).max(0);
                    if depth_paren == 0
                        && depth_brace == 0
                        && depth_bracket == 0
                        && depth_angle == 0
                    {
                        prev_sig = last_sig;
                        last_sig = '>';
                    }
                }
            }
            '{' => {
                let starts_type_literal = at_top
                    && (matches!(last_sig, ':' | '|' | '&')
                        || (prev_sig == '=' && last_sig == '>'));
                if at_top && !starts_type_literal {
                    return after_colon[..i].trim().to_string();
                }
                depth_brace += 1;
            }
            '}' => {
                depth_brace = (depth_brace - 1).max(0);
                if depth_paren == 0 && depth_brace == 0 && depth_bracket == 0 && depth_angle == 0 {
                    prev_sig = last_sig;
                    last_sig = '}';
                }
            }
            ';' if at_top => {
                return after_colon[..i].trim().to_string();
            }
            '\n' if at_top => {
                let next_line = after_colon[i + 1..].trim_start();
                if next_line.starts_with("export ")
                    || next_line.starts_with("function ")
                    || next_line.starts_with("interface ")
                    || next_line.starts_with("type ")
                    || next_line.starts_with("declare ")
                {
                    return after_colon[..i].trim().to_string();
                }
            }
            _ => {
                if at_top && !ch.is_whitespace() {
                    prev_sig = last_sig;
                    last_sig = ch;
                }
            }
        }
    }
    after_colon.trim().to_string()
}

fn extract_exported_functions(src: &str) -> Vec<(String, String, Option<String>)> {
    let mut out = Vec::new();
    let mut idx = 0;
    while let Some(rel) = src[idx..].find("function ") {
        let abs = idx + rel;
        let line_start = src[..abs].rfind('\n').map_or(0, |n| n + 1);
        let prefix = src[line_start..abs].trim();
        let is_exported = prefix.split_whitespace().any(|w| w == "export");
        if !is_exported {
            idx = abs + "function ".len();
            continue;
        }
        let after_fn = src[abs + "function ".len()..].trim_start();
        let name_end = after_fn
            .find(|c: char| !(c.is_ascii_alphanumeric() || c == '_'))
            .unwrap_or(after_fn.len());
        let name = after_fn[..name_end].trim();
        let paren_rel = match after_fn[name_end..].find('(') {
            Some(p) => (src.len() - after_fn[name_end..].len()) + p,
            None => {
                idx = abs + "function ".len();
                continue;
            }
        };
        let Some(paren_close) = find_matching_delim(src, paren_rel, b'(', b')') else {
            break;
        };
        let params_raw = src[paren_rel + 1..paren_close].to_string();
        let tail = src[paren_close + 1..].trim_start();
        let ret_raw = tail.strip_prefix(':').map(scan_ts_return_type);
        if !name.is_empty() {
            out.push((name.to_string(), params_raw, ret_raw));
        }
        idx = paren_close + 1;
    }
    out
}

fn extract_inline_component_props(params_raw: &str) -> Option<String> {
    let trimmed = params_raw.trim();
    if trimmed.is_empty() {
        return Some(String::new());
    }
    let colon = find_top_level_char(trimmed, ':')?;
    let ty = trimmed[colon + 1..].trim();
    if ty.starts_with('{') && ty.ends_with('}') {
        Some(ty[1..ty.len() - 1].to_string())
    } else {
        None
    }
}

fn split_top_level_entries(body: &str, seps: &[char]) -> Vec<String> {
    let mut items = Vec::new();
    let mut cur = String::new();
    let mut depth_paren = 0i32;
    let mut depth_brace = 0i32;
    let mut depth_angle = 0i32;
    let mut depth_bracket = 0i32;
    let mut quote: Option<char> = None;
    let chars: Vec<char> = body.chars().collect();
    let mut i = 0;
    while i < chars.len() {
        let ch = chars[i];
        if let Some(q) = quote {
            cur.push(ch);
            if ch == '\\' && i + 1 < chars.len() {
                i += 1;
                cur.push(chars[i]);
            } else if ch == q {
                quote = None;
            }
            i += 1;
            continue;
        }
        match ch {
            '"' | '\'' | '`' => {
                quote = Some(ch);
                cur.push(ch);
            }
            '(' => {
                depth_paren += 1;
                cur.push(ch);
            }
            ')' => {
                depth_paren -= 1;
                cur.push(ch);
            }
            '{' => {
                depth_brace += 1;
                cur.push(ch);
            }
            '}' => {
                depth_brace -= 1;
                cur.push(ch);
            }
            '<' => {
                depth_angle += 1;
                cur.push(ch);
            }
            '>' => {
                if i > 0 && chars[i - 1] == '=' {
                    // `=>` arrow inside function signature, do not decrement angle depth
                } else if depth_angle > 0 {
                    depth_angle -= 1;
                }
                cur.push(ch);
            }
            '[' => {
                depth_bracket += 1;
                cur.push(ch);
            }
            ']' => {
                depth_bracket -= 1;
                cur.push(ch);
            }
            _ if depth_paren == 0
                && depth_brace == 0
                && depth_angle == 0
                && depth_bracket == 0
                && seps.contains(&ch) =>
            {
                let trimmed = cur.trim().to_string();
                if !trimmed.is_empty() {
                    items.push(trimmed);
                }
                cur.clear();
            }
            _ => cur.push(ch),
        }
        i += 1;
    }
    let tail = cur.trim().to_string();
    if !tail.is_empty() {
        items.push(tail);
    }
    items
}

fn find_top_level_char(s: &str, target: char) -> Option<usize> {
    let mut depth_paren = 0i32;
    let mut depth_brace = 0i32;
    let mut depth_bracket = 0i32;
    let mut depth_angle = 0i32;
    let mut quote: Option<char> = None;
    let mut escaped = false;
    for (i, ch) in s.char_indices() {
        if let Some(q) = quote {
            if escaped {
                escaped = false;
                continue;
            }
            if ch == '\\' {
                escaped = true;
                continue;
            }
            if ch == q {
                quote = None;
            }
            continue;
        }
        let at_top = depth_paren == 0 && depth_brace == 0 && depth_bracket == 0 && depth_angle == 0;
        if at_top && ch == target {
            return Some(i);
        }
        match ch {
            '"' | '\'' | '`' => quote = Some(ch),
            '(' => depth_paren += 1,
            ')' => depth_paren = (depth_paren - 1).max(0),
            '{' => depth_brace += 1,
            '}' => depth_brace = (depth_brace - 1).max(0),
            '[' => depth_bracket += 1,
            ']' => depth_bracket = (depth_bracket - 1).max(0),
            '<' => depth_angle += 1,
            '>' if !s[..i].ends_with('=') => {
                depth_angle = (depth_angle - 1).max(0);
            }
            _ => {}
        }
    }
    None
}

fn parse_object_type_members(
    owner: &str,
    body: &str,
    errors: &mut Vec<TypeImportError>,
) -> Vec<ImportedProp> {
    let mut out = Vec::new();
    for raw in split_top_level_entries(body, &[',', ';', '\n']) {
        let entry = raw.trim().trim_start_matches("readonly ").trim();
        if entry.is_empty() {
            continue;
        }
        if entry.starts_with('[') {
            errors.push(TypeImportError {
                code: "vox/import-types/forbidden-any".to_string(),
                message: format!(
                    "Index signature `{entry}` in `{owner}` is forbidden; use `Record<K, V>` or a named `interface`/`type` record"
                ),
                symbol: owner.to_string(),
            });
            continue;
        }
        let Some(colon) = find_top_level_char(entry, ':') else {
            errors.push(TypeImportError {
                code: "vox/import-types/untyped-prop".to_string(),
                message: format!("Member `{entry}` in `{owner}` has no TypeScript type annotation"),
                symbol: owner.to_string(),
            });
            continue;
        };
        let raw_name = entry[..colon].trim();
        let (name, optional) = if let Some(n) = raw_name.strip_suffix('?') {
            (n.trim().to_string(), true)
        } else {
            (raw_name.to_string(), false)
        };
        if name == "children" {
            continue;
        }
        let ts_type = entry[colon + 1..].trim().to_string();
        match ts_type_to_vox(&ts_type, optional) {
            Ok(vox_type) => {
                let is_opt = optional || vox_type.starts_with("Option[");
                out.push(ImportedProp {
                    name,
                    ts_type,
                    vox_type,
                    optional: is_opt,
                });
            }
            Err(reason) => {
                errors.push(TypeImportError {
                    code: "vox/import-types/forbidden-any".to_string(),
                    message: format!("Member `{owner}.{name}` rejected: {reason}"),
                    symbol: format!("{owner}.{name}"),
                });
            }
        }
    }
    out
}

fn parse_fn_params(
    owner: &str,
    params_raw: &str,
    errors: &mut Vec<TypeImportError>,
) -> Vec<ImportedProp> {
    let mut out = Vec::new();
    for raw in split_top_level_entries(params_raw, &[',']) {
        let entry = raw.trim().trim_start_matches("...");
        if entry.is_empty() {
            continue;
        }
        let Some(colon) = find_top_level_char(entry, ':') else {
            errors.push(TypeImportError {
                code: "vox/import-types/untyped-param".to_string(),
                message: format!(
                    "Parameter `{entry}` on `{owner}` lacks a type annotation (no any fallback)"
                ),
                symbol: format!("{owner}.{entry}"),
            });
            continue;
        };
        let raw_name = entry[..colon].trim();
        let (name, optional) = if let Some(n) = raw_name.strip_suffix('?') {
            (n.trim().to_string(), true)
        } else {
            (raw_name.to_string(), false)
        };
        let ts_type = entry[colon + 1..].trim().to_string();
        match ts_type_to_vox(&ts_type, optional) {
            Ok(vox_type) => {
                let is_opt = optional || vox_type.starts_with("Option[");
                out.push(ImportedProp {
                    name,
                    ts_type,
                    vox_type,
                    optional: is_opt,
                });
            }
            Err(reason) => errors.push(TypeImportError {
                code: "vox/import-types/forbidden-any".to_string(),
                message: format!("Parameter `{owner}.{name}` rejected: {reason}"),
                symbol: format!("{owner}.{name}"),
            }),
        }
    }
    out
}

/// Strictly map TypeScript types to canonical Vox types with ZERO `any` fallback.
pub fn ts_type_to_vox(ts_type: &str, optional: bool) -> Result<String, String> {
    let inner = map_ts_type_core(ts_type.trim())?;
    if optional && !inner.starts_with("Option[") {
        Ok(format!("Option[{inner}]"))
    } else {
        Ok(inner)
    }
}

fn is_valid_qualified_type_name(s: &str) -> bool {
    if s.is_empty() {
        return false;
    }
    s.split('.').all(|seg| {
        let mut chars = seg.chars();
        let Some(first) = chars.next() else {
            return false;
        };
        (first.is_ascii_alphabetic() || first == '_')
            && chars.all(|c| c.is_ascii_alphanumeric() || c == '_')
            && !matches!(seg, "any" | "unknown")
    })
}

fn map_ts_type_core(ts: &str) -> Result<String, String> {
    let t = ts.trim().trim_start_matches("readonly ").trim();
    if t.is_empty() {
        return Err("empty type".to_string());
    }
    if t == "any" || t == "unknown" {
        return Err(format!("`{t}` is forbidden; provide a concrete type"));
    }
    if t.starts_with('{') {
        return Err(format!(
            "inline anonymous object type `{t}` is forbidden; declare a named `interface` or `type` record"
        ));
    }
    if t.starts_with('[') {
        return Err(format!(
            "inline tuple or bracket type `{t}` is forbidden; declare a named `interface` or `type` record"
        ));
    }
    // Strip wrapping parens if balanced around the full string
    if t.starts_with('(')
        && let Some(close) = find_matching_delim(t, 0, b'(', b')')
        && close == t.len() - 1
    {
        return map_ts_type_core(&t[1..close]);
    }
    // Function signature: `(a: A, ...) => R`
    if t.starts_with('(')
        && let Some(close) = find_matching_delim(t, 0, b'(', b')')
        && let Some(arrow_rest) = t[close + 1..].trim_start().strip_prefix("=>")
    {
        let args_str = &t[1..close];
        let mut arg_types = Vec::new();
        for arg in split_top_level_entries(args_str, &[',']) {
            let arg_ty = match find_top_level_char(&arg, ':') {
                Some(colon) => arg[colon + 1..].trim(),
                None => arg.trim(),
            };
            arg_types.push(map_ts_type_core(arg_ty)?);
        }
        let ret = map_ts_type_core(arrow_rest.trim())?;
        return Ok(format!("fn({}) to {ret}", arg_types.join(", ")));
    }
    // Top-level union with null/undefined -> `Option[T]`
    let union_parts = split_top_level_entries(t, &['|']);
    if union_parts.len() > 1 {
        let non_null: Vec<String> = union_parts
            .into_iter()
            .filter(|p| {
                let p = p.trim();
                p != "undefined" && p != "null"
            })
            .collect();
        if non_null.len() == 1 {
            let mapped = map_ts_type_core(&non_null[0])?;
            return Ok(if mapped.starts_with("Option[") {
                mapped
            } else {
                format!("Option[{mapped}]")
            });
        }
        if non_null.iter().all(|p| {
            let trimmed = p.trim();
            trimmed.len() >= 2
                && ((trimmed.starts_with('"') && trimmed.ends_with('"'))
                    || (trimmed.starts_with('\'') && trimmed.ends_with('\'')))
        }) {
            return Ok("str".to_string());
        }
        return Err(format!(
            "complex TypeScript union `{t}` requires a named Vox `type` ADT"
        ));
    }
    // Array suffixes `T[]`
    if let Some(elem) = t.strip_suffix("[]") {
        let mapped = map_ts_type_core(elem)?;
        return Ok(format!("list[{mapped}]"));
    }
    // Generic wrappers `Array<T>`, `Promise<T>`, `Record<K, V>`
    if let Some(lt) = find_top_level_char(t, '<')
        && t.ends_with('>')
    {
        let base = t[..lt].trim();
        let inner = &t[lt + 1..t.len() - 1];
        let args = split_top_level_entries(inner, &[',']);
        match base {
            "Array" | "ReadonlyArray" if args.len() == 1 => {
                let mapped = map_ts_type_core(&args[0])?;
                return Ok(format!("list[{mapped}]"));
            }
            "Promise" if args.len() == 1 => {
                return map_ts_type_core(&args[0]);
            }
            "Record" if args.len() == 2 => {
                let k = map_ts_type_core(&args[0])?;
                let v = map_ts_type_core(&args[1])?;
                return Ok(format!("Map[{k}, {v}]"));
            }
            "Snippet" => return Ok("Element".to_string()),
            other if is_valid_qualified_type_name(other) => {
                let mapped: Result<Vec<String>, String> =
                    args.iter().map(|a| map_ts_type_core(a)).collect();
                return Ok(format!("{other}[{}]", mapped?.join(", ")));
            }
            other => {
                return Err(format!("unsupported generic base type `{other}`"));
            }
        }
    }
    match t {
        "string" => Ok("str".to_string()),
        "number" => Ok("float".to_string()),
        "bigint" => Ok("int".to_string()),
        "boolean" => Ok("bool".to_string()),
        "void" | "undefined" | "null" => Ok("Unit".to_string()),
        "ReactNode" | "React.ReactNode" | "JSX.Element" | "ReactElement" | "Snippet" => {
            Ok("Element".to_string())
        }
        literal
            if literal.len() >= 2
                && ((literal.starts_with('"') && literal.ends_with('"'))
                    || (literal.starts_with('\'') && literal.ends_with('\''))) =>
        {
            Ok("str".to_string())
        }
        other if is_valid_qualified_type_name(other) => Ok(other.to_string()),
        other => Err(format!(
            "unsupported TypeScript type `{other}`; declare a named `interface` or `type` record"
        )),
    }
}

fn render_vox_decls(
    records: &[ImportedRecord],
    components: &[ImportedComponent],
    functions: &[ImportedFunction],
) -> String {
    let mut out = String::new();
    for rec in records {
        out.push_str(&format!("type {} {{\n", rec.name));
        for f in &rec.fields {
            out.push_str(&format!("    {}: {}\n", f.name, f.vox_type));
        }
        out.push_str("}\n\n");
    }
    for comp in components {
        let params: Vec<String> = comp
            .props
            .iter()
            .map(|p| format!("{}: {}", p.name, p.vox_type))
            .collect();
        out.push_str(&format!(
            "extern component {}({}) = \"{}\"\n",
            comp.name,
            params.join(", "),
            comp.module_spec
        ));
    }
    if !components.is_empty() && !functions.is_empty() {
        out.push('\n');
    }
    for f in functions {
        let params: Vec<String> = f
            .params
            .iter()
            .map(|p| format!("{}: {}", p.name, p.vox_type))
            .collect();
        out.push_str(&format!(
            "extern fn {}({}) to {} = \"{}\"\n",
            f.name,
            params.join(", "),
            f.return_vox_type,
            f.module_spec
        ));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extracts_svelte5_props_and_functions_into_typecheckable_vox() {
        let svelte = r#"
<script lang="ts">
interface Point {
    label: string;
    value: number;
}
interface Props {
    title: string;
    series: Point[];
    subtitle?: string;
    on_select: (idx: number) => void;
}
let { title, series, subtitle, on_select }: Props = $props();
export function summarize(points: Point[]): string {
    return `${points.length}`;
}
</script>
<div>{title}</div>
"#;
        let out = extract_types_from_source(svelte, "src/ChartCard.svelte", None)
            .expect("extract svelte types");
        assert_eq!(out.components.len(), 1);
        assert_eq!(out.components[0].name, "ChartCard");
        assert!(out.vox_source.contains("type Point {"));
        assert!(out.vox_source.contains("extern component ChartCard("));
        assert!(out.vox_source.contains("series: list[Point]"));
        assert!(out.vox_source.contains("subtitle: Option[str]"));
        assert!(out.vox_source.contains("on_select: fn(float) to Unit"));
        assert!(
            out.vox_source.contains(
                "extern fn summarize(points: list[Point]) to str = \"./ChartCard.svelte\""
            )
        );

        let wrapped = format!(
            "{}\ncomponent Host() {{\n    state picked: float = 0.0\n    view: column() {{\n        ChartCard(title=\"Sales\", series=[], on_select={{fn(i: float) {{ picked = i }}}})\n    }}\n}}\n",
            out.vox_source
        );
        let ast = vox_compiler::parser::parse(vox_compiler::lexer::cursor::lex(&wrapped))
            .expect("generated vox must parse");
        let diags = vox_compiler::typeck::typecheck_ast_module(&wrapped, &ast);
        let errs: Vec<_> = diags
            .iter()
            .filter(|d| d.severity == vox_compiler::typeck::diagnostics::TypeckSeverity::Error)
            .collect();
        assert!(
            errs.is_empty(),
            "generated extern declarations + call site must typecheck with zero errors; got:\n{errs:#?}\nsource:\n{wrapped}"
        );
    }

    #[test]
    fn rejects_any_and_untyped_params_with_zero_any_fallback() {
        let bad_dts = r#"
export interface BadCardProps {
    title: string;
    payload: any;
}
"#;
        let err = extract_types_from_source(bad_dts, "BadCard.d.ts", None)
            .expect_err("`any` prop must be rejected");
        assert!(
            err.iter()
                .any(|e| e.code == "vox/import-types/forbidden-any"),
            "expected forbidden-any error, got: {err:#?}"
        );
    }

    #[test]
    fn extracts_svelte5_inline_props_annotation_accurately() {
        let svelte = r#"
<script lang="ts">
let { title = "A: B", count }: { title: string; count: number } = $props();
</script>
<h1>{title}: {count}</h1>
"#;
        let out = extract_types_from_source(svelte, "src/InlineCounter.svelte", None)
            .expect("inline $props() must extract cleanly");
        assert_eq!(out.components.len(), 1);
        assert_eq!(out.components[0].name, "InlineCounter");
        assert_eq!(out.components[0].props.len(), 2);
        assert_eq!(out.components[0].props[0].name, "title");
        assert_eq!(out.components[0].props[0].vox_type, "str");
        assert_eq!(out.components[0].props[1].name, "count");
        assert_eq!(out.components[0].props[1].vox_type, "float");
    }

    #[test]
    fn preserves_utf8_in_comments_and_unions_and_ignores_script_strings_in_ts() {
        let ts_src = r#"
// Header — José · 状态
/* Multi-line comment: 日本語 — CJK · José */
export interface GreetingProps {
    role: "José — Admin" | "Guest · 访客";
    label: "a:b" | "c;d";
}
const snippet = "<script>window.bad = true;</script>";
export function formatRole(name: string): "ok;1" | "err{2}" {
    return "ok;1";
}
"#;
        let stripped = strip_ts_comments(ts_src);
        assert!(stripped.contains("\"José — Admin\" | \"Guest · 访客\""));
        assert!(!stripped.contains("日本語"));

        let out = extract_types_from_source(ts_src, "src/Greeting.ts", None)
            .expect("UTF-8 comments/unions and TS <script> string literal must extract cleanly");
        assert_eq!(out.components.len(), 1);
        assert_eq!(out.components[0].name, "Greeting");
        assert_eq!(out.functions.len(), 1);
        assert_eq!(out.functions[0].name, "formatRole");
        assert_eq!(out.functions[0].return_vox_type, "str");
    }

    #[test]
    fn rejects_inline_anonymous_objects_tuples_and_index_signatures() {
        let inline_any = r#"
export interface NestedAnyProps {
    meta: { payload: any };
}
"#;
        let err = extract_types_from_source(inline_any, "NestedAny.d.ts", None)
            .expect_err("inline `{ payload: any }` must be rejected");
        assert!(
            err.iter()
                .any(|e| e.code == "vox/import-types/forbidden-any"),
            "expected forbidden-any on inline object, got: {err:#?}"
        );

        let index_sig = r#"
export interface BagProps {
    [key: string]: any;
}
"#;
        let err_idx = extract_types_from_source(index_sig, "Bag.d.ts", None)
            .expect_err("index signature `[key: string]: any` must be rejected");
        assert!(
            err_idx
                .iter()
                .any(|e| e.code == "vox/import-types/forbidden-any"),
            "expected forbidden-any on index signature, got: {err_idx:#?}"
        );

        let bad_ret = r#"
export function leakMeta(id: string): { payload: any } {
    return { payload: id };
}
"#;
        let err_ret = extract_types_from_source(bad_ret, "leakMeta.ts", None)
            .expect_err("inline anonymous return type `{ payload: any }` must be rejected");
        assert!(
            err_ret
                .iter()
                .any(|e| e.code == "vox/import-types/untyped-return"),
            "expected untyped-return error, got: {err_ret:#?}"
        );
    }
}
