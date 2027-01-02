//! TypeScript / Svelte / `.d.ts` signature extractor for Vox interop (`vox import-types`).
//!
//! Parses `.d.ts`, `.tsx`, `.ts`, `.mjs`, and Svelte 5 `<script lang="ts">` blocks with zero
//! external dependencies, producing strict `.vox` `extern component` / `extern fn` / `type`
//! declarations and `.vox.types.json` metadata. Any `any` / `unknown` prop or parameter fails
//! fast with [`TypeImportError`] (`zero any fallback`).

use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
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
    let mut known_object_shapes: BTreeMap<String, Vec<ImportedProp>> = BTreeMap::new();
    let mut type_aliases: BTreeMap<String, String> = BTreeMap::new();

    // 1. Named `interface Foo [extends ...] { ... }` and `type Foo = ...` declarations.
    for decl in extract_ts_type_decls(&script_body) {
        match decl {
            TsTypeDecl::Interface {
                name,
                extends,
                body,
            } => {
                let mut merged_props = Vec::new();
                for base_expr in &extends {
                    if let Some(base_props) = try_resolve_object_type_expr(
                        &name,
                        base_expr,
                        &known_object_shapes,
                        &type_aliases,
                        &mut errors,
                    ) {
                        merge_imported_props(&mut merged_props, base_props);
                    }
                }
                let own_props = parse_object_type_members_with_aliases(
                    &name,
                    &body,
                    &type_aliases,
                    &mut errors,
                );
                merge_imported_props(&mut merged_props, own_props);
                known_object_shapes.insert(name.clone(), merged_props.clone());
                register_named_object_decl(
                    &name,
                    merged_props,
                    &default_stem,
                    &module_spec,
                    &mut seen_components,
                    &mut seen_records,
                    &mut components,
                    &mut records,
                );
            }
            TsTypeDecl::TypeAlias { name, rhs } => {
                if let Some(props) = try_resolve_object_type_expr(
                    &name,
                    &rhs,
                    &known_object_shapes,
                    &type_aliases,
                    &mut errors,
                ) {
                    known_object_shapes.insert(name.clone(), props.clone());
                    register_named_object_decl(
                        &name,
                        props,
                        &default_stem,
                        &module_spec,
                        &mut seen_components,
                        &mut seen_records,
                        &mut components,
                        &mut records,
                    );
                } else if contains_explicit_any_or_unknown_token(&rhs) {
                    errors.push(TypeImportError {
                        code: "vox/import-types/forbidden-any".to_string(),
                        message: format!(
                            "Type alias `{name}` rejected: `any`/`unknown` is forbidden; provide a concrete type"
                        ),
                        symbol: name,
                    });
                } else if let Ok(vox_ty) = map_ts_type_with_aliases(&rhs, &type_aliases) {
                    type_aliases.insert(name, vox_ty);
                }
            }
        }
    }

    // 2. Svelte 5 inline `let { ... }: { ... } = $props()` when no `interface Props` existed.
    if components.is_empty()
        && let Some(inline_body) = extract_svelte_inline_props(&script_body)
    {
        let comp_name = default_stem.clone();
        let props = parse_object_type_members_with_aliases(
            &comp_name,
            &inline_body,
            &type_aliases,
            &mut errors,
        );
        if seen_components.insert(comp_name.clone()) {
            components.push(ImportedComponent {
                name: comp_name,
                module_spec: module_spec.clone(),
                props,
            });
        }
    }

    // 3. Exported React 19 `const` / `declare const` component wrappers (`FC`, `FunctionComponent`,
    //    `MemoExoticComponent`, `ForwardRefExoticComponent`).
    for (name, ty_raw) in extract_exported_const_type_annotations(&script_body) {
        if !is_pascal_case(&name) {
            continue;
        }
        let Some(props_expr) = unwrap_react_component_type_expr(&ty_raw) else {
            continue;
        };
        let props = resolve_component_props_expr(
            &name,
            &props_expr,
            &known_object_shapes,
            &type_aliases,
            &mut errors,
        );
        if seen_components.insert(name.clone()) {
            components.push(ImportedComponent {
                name,
                module_spec: module_spec.clone(),
                props,
            });
        }
    }

    // 4. Exported React components with prop annotations + exported functions.
    for (name, params_raw, ret_raw) in extract_exported_functions(&script_body) {
        if is_pascal_case(&name) {
            if let Some(ret) = ret_raw.as_deref().map(str::trim).filter(|s| !s.is_empty())
                && contains_explicit_any_or_unknown_token(ret)
            {
                errors.push(TypeImportError {
                    code: "vox/import-types/untyped-return".to_string(),
                    message: format!(
                        "Component `{name}` return type `{ret}` rejected: `any`/`unknown` is forbidden"
                    ),
                    symbol: name.clone(),
                });
            }
            if !seen_components.contains(&name)
                && let Some(props_expr) = extract_component_param_type_expr(&params_raw)
            {
                let props = resolve_component_props_expr(
                    &name,
                    &props_expr,
                    &known_object_shapes,
                    &type_aliases,
                    &mut errors,
                );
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
        let params = parse_fn_params_with_aliases(&name, &params_raw, &type_aliases, &mut errors);
        let ret_ts = ret_raw
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .unwrap_or("void")
            .to_string();
        let return_vox_type = match ts_type_to_vox_with_aliases(&ret_ts, false, &type_aliases) {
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

#[derive(Debug, Clone)]
enum TsTypeDecl {
    Interface {
        name: String,
        extends: Vec<String>,
        body: String,
    },
    TypeAlias {
        name: String,
        rhs: String,
    },
}

#[allow(clippy::too_many_arguments)]
fn register_named_object_decl(
    name: &str,
    props: Vec<ImportedProp>,
    default_stem: &str,
    module_spec: &str,
    seen_components: &mut BTreeSet<String>,
    seen_records: &mut BTreeSet<String>,
    components: &mut Vec<ImportedComponent>,
    records: &mut Vec<ImportedRecord>,
) {
    if name == "Props" {
        let comp_name = default_stem.to_string();
        if seen_components.insert(comp_name.clone()) {
            components.push(ImportedComponent {
                name: comp_name,
                module_spec: module_spec.to_string(),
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
                module_spec: module_spec.to_string(),
                props,
            });
        }
    } else if is_pascal_case(name) && seen_records.insert(name.to_string()) {
        records.push(ImportedRecord {
            name: name.to_string(),
            fields: props,
        });
    }
}

fn merge_imported_props(into: &mut Vec<ImportedProp>, next: Vec<ImportedProp>) {
    for prop in next {
        if let Some(existing) = into.iter_mut().find(|p| p.name == prop.name) {
            *existing = prop;
        } else {
            into.push(prop);
        }
    }
}

fn scan_ts_type_rhs(after_eq: &str) -> (String, usize) {
    let mut depth_paren = 0i32;
    let mut depth_brace = 0i32;
    let mut depth_bracket = 0i32;
    let mut depth_angle = 0i32;
    let mut quote: Option<char> = None;
    let mut escaped = false;

    for (i, ch) in after_eq.char_indices() {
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
        match ch {
            '"' | '\'' | '`' => quote = Some(ch),
            '(' => depth_paren += 1,
            ')' => depth_paren = (depth_paren - 1).max(0),
            '{' => depth_brace += 1,
            '}' => depth_brace = (depth_brace - 1).max(0),
            '[' => depth_bracket += 1,
            ']' => depth_bracket = (depth_bracket - 1).max(0),
            '<' => depth_angle += 1,
            '>' if !after_eq[..i].ends_with('=') => {
                depth_angle = (depth_angle - 1).max(0);
            }
            ';' if at_top => {
                return (after_eq[..i].trim().to_string(), i + 1);
            }
            '\n' if at_top => {
                let trimmed_so_far = after_eq[..i].trim();
                let next_line = after_eq[i + 1..].trim_start();
                let continues = trimmed_so_far.is_empty()
                    || trimmed_so_far.ends_with('|')
                    || trimmed_so_far.ends_with('&')
                    || trimmed_so_far.ends_with('=')
                    || next_line.starts_with('|')
                    || next_line.starts_with('&');
                if !continues {
                    return (trimmed_so_far.to_string(), i + 1);
                }
            }
            _ => {}
        }
    }
    (after_eq.trim().to_string(), after_eq.len())
}

fn extract_ts_type_decls(src: &str) -> Vec<TsTypeDecl> {
    let mut out = Vec::new();
    let mut idx = 0;
    while idx < src.len() {
        let slice = &src[idx..];
        let next_iface = slice.find("interface ");
        let next_type = slice.find("type ");
        let (rel, is_iface, kw_len) = match (next_iface, next_type) {
            (Some(a), Some(b)) if a <= b => (a, true, "interface ".len()),
            (Some(_), Some(b)) => (b, false, "type ".len()),
            (Some(a), None) => (a, true, "interface ".len()),
            (None, Some(b)) => (b, false, "type ".len()),
            (None, None) => break,
        };
        let abs = idx + rel;
        let boundary_ok = abs == 0
            || !src.as_bytes()[abs - 1].is_ascii_alphanumeric() && src.as_bytes()[abs - 1] != b'_';
        if !boundary_ok {
            idx = abs + kw_len;
            continue;
        }
        // Reject `import type ...` or `export type { ... }` re-exports.
        let line_start = src[..abs].rfind('\n').map_or(0, |n| n + 1);
        let line_prefix = src[line_start..abs].trim();
        if !is_iface && line_prefix.ends_with("import") {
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
        let mut rest_after_name = after_kw[name_end..].trim_start();
        // Skip optional generic parameter list `<T, ...>` on declaration head.
        if rest_after_name.starts_with('<') {
            let angle_abs = src.len() - rest_after_name.len();
            if let Some(angle_close) = find_matching_delim(src, angle_abs, b'<', b'>') {
                rest_after_name = src[angle_close + 1..].trim_start();
            } else {
                break;
            }
        }
        if is_iface {
            let mut extends = Vec::new();
            let brace_abs = if let Some(after_ext) = rest_after_name.strip_prefix("extends ") {
                let ext_abs = src.len() - after_ext.len();
                let Some(rel_brace) = find_top_level_char(&src[ext_abs..], '{') else {
                    break;
                };
                let ext_clause = src[ext_abs..ext_abs + rel_brace].trim();
                extends = split_top_level_entries(ext_clause, &[',']);
                ext_abs + rel_brace
            } else if rest_after_name.starts_with('{') {
                src.len() - rest_after_name.len()
            } else {
                idx = abs + kw_len + name_end;
                continue;
            };
            if let Some(close_idx) = find_matching_delim(src, brace_abs, b'{', b'}') {
                out.push(TsTypeDecl::Interface {
                    name: name.to_string(),
                    extends,
                    body: src[brace_abs + 1..close_idx].to_string(),
                });
                idx = close_idx + 1;
            } else {
                break;
            }
        } else {
            if !rest_after_name.starts_with('=') || rest_after_name.starts_with("==") {
                idx = abs + kw_len + name_end;
                continue;
            }
            let eq_abs = src.len() - rest_after_name.len();
            let after_eq = &src[eq_abs + 1..];
            let (rhs, consumed) = scan_ts_type_rhs(after_eq);
            if !rhs.is_empty() {
                out.push(TsTypeDecl::TypeAlias {
                    name: name.to_string(),
                    rhs,
                });
            }
            idx = eq_abs + 1 + consumed;
        }
    }
    out
}

fn extract_exported_const_type_annotations(src: &str) -> Vec<(String, String)> {
    let mut out = Vec::new();
    let mut idx = 0;
    while let Some(rel) = src[idx..].find("const ") {
        let abs = idx + rel;
        let boundary_ok = abs == 0
            || !src.as_bytes()[abs - 1].is_ascii_alphanumeric() && src.as_bytes()[abs - 1] != b'_';
        if !boundary_ok {
            idx = abs + "const ".len();
            continue;
        }
        let line_start = src[..abs].rfind('\n').map_or(0, |n| n + 1);
        let prefix = src[line_start..abs].trim();
        let is_exported = prefix.split_whitespace().any(|w| w == "export");
        if !is_exported {
            idx = abs + "const ".len();
            continue;
        }
        let after_const = src[abs + "const ".len()..].trim_start();
        let name_end = after_const
            .find(|c: char| !(c.is_ascii_alphanumeric() || c == '_'))
            .unwrap_or(after_const.len());
        let name = after_const[..name_end].trim();
        let after_name = after_const[name_end..].trim_start();
        let Some(after_colon) = after_name.strip_prefix(':') else {
            idx = abs + "const ".len() + name_end;
            continue;
        };
        let colon_rhs_abs = src.len() - after_colon.len();
        let (raw_ty, consumed) = scan_const_type_annotation(after_colon);
        if !name.is_empty() && !raw_ty.is_empty() {
            out.push((name.to_string(), raw_ty));
        }
        idx = colon_rhs_abs + consumed;
    }
    out
}

fn scan_const_type_annotation(after_colon: &str) -> (String, usize) {
    let mut depth_paren = 0i32;
    let mut depth_brace = 0i32;
    let mut depth_bracket = 0i32;
    let mut depth_angle = 0i32;
    let mut quote: Option<char> = None;
    let mut escaped = false;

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
            }
            continue;
        }
        let at_top = depth_paren == 0 && depth_brace == 0 && depth_bracket == 0 && depth_angle == 0;
        match ch {
            '"' | '\'' | '`' => quote = Some(ch),
            '(' => depth_paren += 1,
            ')' => depth_paren = (depth_paren - 1).max(0),
            '{' => depth_brace += 1,
            '}' => depth_brace = (depth_brace - 1).max(0),
            '[' => depth_bracket += 1,
            ']' => depth_bracket = (depth_bracket - 1).max(0),
            '<' => depth_angle += 1,
            '>' if !after_colon[..i].ends_with('=') => {
                depth_angle = (depth_angle - 1).max(0);
            }
            ';' | '\n' if at_top => {
                return (after_colon[..i].trim().to_string(), i + 1);
            }
            '=' if at_top && !after_colon[i..].starts_with("=>") => {
                return (after_colon[..i].trim().to_string(), i + 1);
            }
            _ => {}
        }
    }
    (after_colon.trim().to_string(), after_colon.len())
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

fn extract_component_param_type_expr(params_raw: &str) -> Option<String> {
    let trimmed = params_raw.trim();
    if trimmed.is_empty() {
        return Some(String::new());
    }
    let colon = find_top_level_char(trimmed, ':')?;
    let mut ty = trimmed[colon + 1..].trim();
    if let Some(eq_idx) = find_top_level_char(ty, '=')
        && !ty[eq_idx..].starts_with("=>")
    {
        ty = ty[..eq_idx].trim();
    }
    Some(ty.to_string())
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

fn strip_wrapping_parens(mut t: &str) -> &str {
    t = t.trim();
    while t.starts_with('(')
        && let Some(close) = find_matching_delim(t, 0, b'(', b')')
        && close == t.len() - 1
    {
        t = t[1..close].trim();
    }
    t
}

fn contains_explicit_any_or_unknown_token(src: &str) -> bool {
    let bytes = src.as_bytes();
    let mut quote: Option<u8> = None;
    let mut i = 0usize;
    while i < bytes.len() {
        let b = bytes[i];
        if let Some(q) = quote {
            if b == b'\\' && i + 1 < bytes.len() {
                i += 2;
                continue;
            }
            if b == q {
                quote = None;
            }
            i += 1;
            continue;
        }
        if matches!(b, b'"' | b'\'' | b'`') {
            quote = Some(b);
            i += 1;
            continue;
        }
        for kw in ["any", "unknown"] {
            let kw_bytes = kw.as_bytes();
            if bytes[i..].starts_with(kw_bytes) {
                let prev_ok = i == 0
                    || (!bytes[i - 1].is_ascii_alphanumeric()
                        && bytes[i - 1] != b'_'
                        && bytes[i - 1] != b'$'
                        && bytes[i - 1] != b'-');
                let end = i + kw_bytes.len();
                let next_ok = end == bytes.len()
                    || (!bytes[end].is_ascii_alphanumeric()
                        && bytes[end] != b'_'
                        && bytes[end] != b'$'
                        && bytes[end] != b'-');
                if prev_ok && next_ok {
                    return true;
                }
            }
        }
        i += 1;
    }
    false
}

fn extract_string_literal_keys(expr: &str) -> Result<BTreeSet<String>, String> {
    if contains_explicit_any_or_unknown_token(expr) {
        return Err("`any`/`unknown` is forbidden in `Pick`/`Omit` key selector".to_string());
    }
    let mut keys = BTreeSet::new();
    for part in split_top_level_entries(expr, &['|']) {
        let p = strip_wrapping_parens(&part);
        if (p.starts_with('"') && p.ends_with('"') && p.len() >= 2)
            || (p.starts_with('\'') && p.ends_with('\'') && p.len() >= 2)
        {
            keys.insert(p[1..p.len() - 1].to_string());
        } else if let Some(rest) = p.strip_prefix("keyof ")
            && is_valid_qualified_type_name(rest.trim())
        {
            // Symbolic `keyof T` allowed as valid non-any key filter.
        } else {
            return Err(format!(
                "unsupported `Pick`/`Omit` key selector `{p}`; expected string literal key(s)"
            ));
        }
    }
    Ok(keys)
}

fn unwrap_react_component_type_expr(raw_ty: &str) -> Option<String> {
    let t = strip_wrapping_parens(raw_ty);
    if matches!(
        t,
        "FC" | "React.FC"
            | "FunctionComponent"
            | "React.FunctionComponent"
            | "ComponentType"
            | "React.ComponentType"
    ) {
        return Some(String::new());
    }
    if let Some(lt) = find_top_level_char(t, '<')
        && t.ends_with('>')
    {
        let base = t[..lt].trim();
        let inner = t[lt + 1..t.len() - 1].trim();
        let args = split_top_level_entries(inner, &[',']);
        match base {
            "FC"
            | "React.FC"
            | "FunctionComponent"
            | "React.FunctionComponent"
            | "ComponentType"
            | "React.ComponentType"
            | "ForwardRefExoticComponent"
            | "React.ForwardRefExoticComponent"
            | "NamedExoticComponent"
            | "React.NamedExoticComponent" => {
                return Some(args.first().cloned().unwrap_or_default());
            }
            "MemoExoticComponent" | "React.MemoExoticComponent" => {
                let first = args.first()?;
                return unwrap_react_component_type_expr(first).or_else(|| Some(first.clone()));
            }
            _ => {}
        }
    }
    if t.starts_with('(')
        && let Some(close) = find_matching_delim(t, 0, b'(', b')')
        && let Some(arrow_rest) = t[close + 1..].trim_start().strip_prefix("=>")
        && let Ok(ret_vox) = map_ts_type_core(arrow_rest.trim())
        && ret_vox == "Element"
    {
        let params = t[1..close].trim();
        if params.is_empty() {
            return Some(String::new());
        }
        return extract_component_param_type_expr(params);
    }
    None
}

fn try_resolve_object_type_expr(
    owner: &str,
    expr: &str,
    known_shapes: &BTreeMap<String, Vec<ImportedProp>>,
    aliases: &BTreeMap<String, String>,
    errors: &mut Vec<TypeImportError>,
) -> Option<Vec<ImportedProp>> {
    let t = strip_wrapping_parens(expr);
    if t.is_empty() || t == "{}" || t == "Record<string, never>" {
        return Some(Vec::new());
    }
    if t.starts_with('{')
        && let Some(close) = find_matching_delim(t, 0, b'{', b'}')
        && close == t.len() - 1
    {
        return Some(parse_object_type_members_with_aliases(
            owner,
            &t[1..close],
            aliases,
            errors,
        ));
    }
    let intersection_parts = split_top_level_entries(t, &['&']);
    if intersection_parts.len() > 1 {
        let mut merged = Vec::new();
        for part in &intersection_parts {
            let part_props =
                try_resolve_object_type_expr(owner, part, known_shapes, aliases, errors)?;
            merge_imported_props(&mut merged, part_props);
        }
        return Some(merged);
    }
    if let Some(lt) = find_top_level_char(t, '<')
        && t.ends_with('>')
    {
        let base = t[..lt].trim();
        let inner = &t[lt + 1..t.len() - 1];
        let args = split_top_level_entries(inner, &[',']);
        match base {
            "PropsWithChildren" | "React.PropsWithChildren" => {
                if args.is_empty() {
                    return Some(Vec::new());
                }
                if args.len() == 1 {
                    return try_resolve_object_type_expr(
                        owner,
                        &args[0],
                        known_shapes,
                        aliases,
                        errors,
                    );
                }
            }
            "Readonly" | "NonNullable" if args.len() == 1 => {
                return try_resolve_object_type_expr(
                    owner,
                    &args[0],
                    known_shapes,
                    aliases,
                    errors,
                );
            }
            "Partial" if args.len() == 1 => {
                let inner_props =
                    try_resolve_object_type_expr(owner, &args[0], known_shapes, aliases, errors)?;
                return Some(
                    inner_props
                        .into_iter()
                        .map(|mut p| {
                            p.optional = true;
                            if !p.vox_type.starts_with("Option[") {
                                p.vox_type = format!("Option[{}]", p.vox_type);
                            }
                            p
                        })
                        .collect(),
                );
            }
            "Required" if args.len() == 1 => {
                let inner_props =
                    try_resolve_object_type_expr(owner, &args[0], known_shapes, aliases, errors)?;
                return Some(
                    inner_props
                        .into_iter()
                        .map(|mut p| {
                            p.optional = false;
                            if let Some(stripped) = p
                                .vox_type
                                .strip_prefix("Option[")
                                .and_then(|s| s.strip_suffix(']'))
                            {
                                p.vox_type = stripped.to_string();
                            }
                            p
                        })
                        .collect(),
                );
            }
            "Pick" | "Omit" if args.len() == 2 => {
                let keys = match extract_string_literal_keys(&args[1]) {
                    Ok(k) => k,
                    Err(reason) => {
                        errors.push(TypeImportError {
                            code: "vox/import-types/forbidden-any".to_string(),
                            message: format!("Type `{owner}` rejected: {reason}"),
                            symbol: owner.to_string(),
                        });
                        return Some(Vec::new());
                    }
                };
                if keys.is_empty() {
                    errors.push(TypeImportError {
                        code: "vox/import-types/unresolved-key-selector".to_string(),
                        message: format!(
                            "Type `{owner}` uses `{base}` with no statically resolvable string literal keys"
                        ),
                        symbol: owner.to_string(),
                    });
                    return Some(Vec::new());
                }
                let inner_props =
                    try_resolve_object_type_expr(owner, &args[0], known_shapes, aliases, errors)?;
                let is_pick = base == "Pick";
                return Some(
                    inner_props
                        .into_iter()
                        .filter(|p| {
                            if is_pick {
                                keys.contains(&p.name)
                            } else {
                                !keys.contains(&p.name)
                            }
                        })
                        .collect(),
                );
            }
            "RefAttributes"
            | "React.RefAttributes"
            | "ClassAttributes"
            | "React.ClassAttributes"
                if args.len() == 1 =>
            {
                if contains_explicit_any_or_unknown_token(&args[0]) {
                    errors.push(TypeImportError {
                        code: "vox/import-types/forbidden-any".to_string(),
                        message: format!(
                            "Type `{owner}` rejected: `any`/`unknown` is forbidden inside `{base}`"
                        ),
                        symbol: owner.to_string(),
                    });
                }
                return Some(Vec::new());
            }
            _ => {}
        }
    }
    known_shapes.get(t).cloned()
}

fn resolve_component_props_expr(
    owner: &str,
    expr: &str,
    known_shapes: &BTreeMap<String, Vec<ImportedProp>>,
    aliases: &BTreeMap<String, String>,
    errors: &mut Vec<TypeImportError>,
) -> Vec<ImportedProp> {
    let trimmed = strip_wrapping_parens(expr);
    if trimmed.is_empty() {
        return Vec::new();
    }
    if let Some(props) = try_resolve_object_type_expr(owner, trimmed, known_shapes, aliases, errors)
    {
        return props;
    }
    if contains_explicit_any_or_unknown_token(trimmed) {
        errors.push(TypeImportError {
            code: "vox/import-types/forbidden-any".to_string(),
            message: format!(
                "Component `{owner}` props `{trimmed}` rejected: `any`/`unknown` is forbidden"
            ),
            symbol: owner.to_string(),
        });
        return Vec::new();
    }
    match ts_type_to_vox_with_aliases(trimmed, false, aliases) {
        Ok(vox_ty) if vox_ty == "Unit" => Vec::new(),
        Ok(vox_ty) => vec![ImportedProp {
            name: "props".to_string(),
            ts_type: trimmed.to_string(),
            vox_type: vox_ty,
            optional: false,
        }],
        Err(reason) => {
            errors.push(TypeImportError {
                code: "vox/import-types/forbidden-any".to_string(),
                message: format!("Component `{owner}` props rejected: {reason}"),
                symbol: owner.to_string(),
            });
            Vec::new()
        }
    }
}

fn parse_object_type_members_with_aliases(
    owner: &str,
    body: &str,
    aliases: &BTreeMap<String, String>,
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
        let raw_lhs = entry[..colon].trim();
        let ret_or_prop_ty = entry[colon + 1..].trim();
        // Support both standard property syntax (`name?: T`) and TS interface method syntax (`name?(a: A): R`).
        let (name, optional, ts_type) = if let Some(paren_idx) = raw_lhs.find('(')
            && raw_lhs.ends_with(')')
        {
            let raw_method_name = raw_lhs[..paren_idx].trim();
            let (m_name, m_opt) = if let Some(n) = raw_method_name.strip_suffix('?') {
                (n.trim().to_string(), true)
            } else {
                (raw_method_name.to_string(), false)
            };
            let params_inside = &raw_lhs[paren_idx + 1..raw_lhs.len() - 1];
            for p in split_top_level_entries(params_inside, &[',']) {
                if !p.trim().is_empty() && find_top_level_char(&p, ':').is_none() {
                    errors.push(TypeImportError {
                        code: "vox/import-types/untyped-param".to_string(),
                        message: format!(
                            "Method `{owner}.{m_name}` parameter `{p}` lacks a type annotation"
                        ),
                        symbol: format!("{owner}.{m_name}"),
                    });
                }
            }
            (
                m_name,
                m_opt,
                format!("({params_inside}) => {ret_or_prop_ty}"),
            )
        } else {
            let (p_name, p_opt) = if let Some(n) = raw_lhs.strip_suffix('?') {
                (n.trim().to_string(), true)
            } else {
                (raw_lhs.to_string(), false)
            };
            (p_name, p_opt, ret_or_prop_ty.to_string())
        };
        if name == "children" {
            continue;
        }
        match ts_type_to_vox_with_aliases(&ts_type, optional, aliases) {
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

fn parse_fn_params_with_aliases(
    owner: &str,
    params_raw: &str,
    aliases: &BTreeMap<String, String>,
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
        match ts_type_to_vox_with_aliases(&ts_type, optional, aliases) {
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
    ts_type_to_vox_with_aliases(ts_type, optional, &BTreeMap::new())
}

/// Map a standalone TypeScript type annotation to its canonical Vox type, unwrapping
/// React 19 utility types and failing fast with [`TypeImportError`] on `any`/`unknown`.
pub fn map_ts_type_to_vox(ts_type: &str) -> Result<String, TypeImportError> {
    ts_type_to_vox(ts_type, false).map_err(|reason| TypeImportError {
        code: "vox/import-types/forbidden-any".to_string(),
        message: reason,
        symbol: ts_type.trim().to_string(),
    })
}

fn ts_type_to_vox_with_aliases(
    ts_type: &str,
    optional: bool,
    aliases: &BTreeMap<String, String>,
) -> Result<String, String> {
    let inner = map_ts_type_with_aliases(ts_type.trim(), aliases)?;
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

fn is_ts_string_literal(s: &str) -> bool {
    let t = s.trim();
    t.len() >= 2
        && ((t.starts_with('"') && t.ends_with('"')) || (t.starts_with('\'') && t.ends_with('\'')))
}

fn is_ts_number_literal(s: &str) -> bool {
    let t = s.trim();
    if t.is_empty() {
        return false;
    }
    let digits = t
        .strip_prefix('-')
        .or_else(|| t.strip_prefix('+'))
        .unwrap_or(t);
    !digits.is_empty()
        && digits.chars().next().is_some_and(|c| c.is_ascii_digit())
        && digits.replace('_', "").parse::<f64>().is_ok()
}

fn is_ref_attributes_expr(expr: &str, aliases: &BTreeMap<String, String>) -> Result<bool, String> {
    let t = strip_wrapping_parens(expr);
    if let Some(lt) = find_top_level_char(t, '<')
        && t.ends_with('>')
    {
        let base = t[..lt].trim();
        if matches!(
            base,
            "RefAttributes" | "React.RefAttributes" | "ClassAttributes" | "React.ClassAttributes"
        ) {
            let inner = &t[lt + 1..t.len() - 1];
            for arg in split_top_level_entries(inner, &[',']) {
                let _ = map_ts_type_with_aliases(&arg, aliases)?;
            }
            return Ok(true);
        }
    }
    Ok(false)
}

fn map_ts_type_core(ts: &str) -> Result<String, String> {
    map_ts_type_with_aliases(ts, &BTreeMap::new())
}

fn map_ts_type_with_aliases(
    ts: &str,
    aliases: &BTreeMap<String, String>,
) -> Result<String, String> {
    let mut t = ts.trim();
    while let Some(rest) = t.strip_prefix("readonly ") {
        t = rest.trim();
    }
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
        return map_ts_type_with_aliases(&t[1..close], aliases);
    }
    // Function signature: `(a: A, ...) => R`
    if t.starts_with('(')
        && let Some(close) = find_matching_delim(t, 0, b'(', b')')
        && let Some(arrow_rest) = t[close + 1..].trim_start().strip_prefix("=>")
    {
        let args_str = &t[1..close];
        let mut arg_types = Vec::new();
        for arg in split_top_level_entries(args_str, &[',']) {
            let arg_clean = arg.trim().trim_start_matches("...");
            let (arg_ty, arg_opt) = match find_top_level_char(arg_clean, ':') {
                Some(colon) => {
                    let pname = arg_clean[..colon].trim();
                    (arg_clean[colon + 1..].trim(), pname.ends_with('?'))
                }
                None => (arg_clean, false),
            };
            let mapped = ts_type_to_vox_with_aliases(arg_ty, arg_opt, aliases)?;
            arg_types.push(mapped);
        }
        let ret = map_ts_type_with_aliases(arrow_rest.trim(), aliases)?;
        return Ok(format!("fn({}) to {ret}", arg_types.join(", ")));
    }
    // Top-level union (`T | null`, string/number/boolean literal unions, homogeneous element unions)
    let union_parts = split_top_level_entries(t, &['|']);
    if union_parts.len() > 1 {
        for arm in &union_parts {
            let trimmed_arm = strip_wrapping_parens(arm);
            if trimmed_arm == "any" || trimmed_arm == "unknown" {
                return Err(format!(
                    "`{trimmed_arm}` is forbidden inside union `{t}`; provide a concrete type"
                ));
            }
        }
        let total_arms = union_parts.len();
        let non_null: Vec<String> = union_parts
            .into_iter()
            .filter(|p| {
                let p = strip_wrapping_parens(p);
                p != "undefined" && p != "null"
            })
            .collect();
        let had_nullish = non_null.len() < total_arms;
        let wrap_opt = |ty: String| -> String {
            if had_nullish && ty != "Unit" && !ty.starts_with("Option[") {
                format!("Option[{ty}]")
            } else {
                ty
            }
        };
        if non_null.is_empty() {
            return Ok("Unit".to_string());
        }
        if non_null.len() == 1 {
            let mapped = map_ts_type_with_aliases(&non_null[0], aliases)?;
            return Ok(wrap_opt(mapped));
        }
        if non_null.iter().all(|p| is_ts_string_literal(p)) {
            return Ok(wrap_opt("str".to_string()));
        }
        if non_null.iter().all(|p| is_ts_number_literal(p)) {
            return Ok(wrap_opt("float".to_string()));
        }
        if non_null
            .iter()
            .all(|p| matches!(p.trim(), "true" | "false"))
        {
            return Ok(wrap_opt("bool".to_string()));
        }
        let mapped_arms: Result<Vec<String>, String> = non_null
            .iter()
            .map(|p| map_ts_type_with_aliases(p, aliases))
            .collect();
        if let Ok(arms) = mapped_arms
            && let Some(first) = arms.first()
            && arms.iter().all(|a| a == first)
        {
            return Ok(wrap_opt(first.clone()));
        }
        return Err(format!(
            "complex TypeScript union `{t}` requires a named Vox `type` ADT"
        ));
    }
    // Top-level intersection (`Props & RefAttributes<HTMLInputElement>`)
    let intersection_parts = split_top_level_entries(t, &['&']);
    if intersection_parts.len() > 1 {
        let mut kept = Vec::new();
        for arm in &intersection_parts {
            if is_ref_attributes_expr(arm, aliases)? {
                continue;
            }
            kept.push(arm.as_str());
        }
        if kept.is_empty() {
            return Ok("Unit".to_string());
        }
        if kept.len() == 1 {
            return map_ts_type_with_aliases(kept[0], aliases);
        }
        return Err(format!(
            "inline intersection type `{t}` requires a named `interface` or `type` record"
        ));
    }
    // Array suffixes `T[]`
    if let Some(elem) = t.strip_suffix("[]") {
        let mapped = map_ts_type_with_aliases(elem, aliases)?;
        return Ok(format!("list[{mapped}]"));
    }
    // Generic wrappers & React 19 utility types
    if let Some(lt) = find_top_level_char(t, '<')
        && t.ends_with('>')
    {
        let base = t[..lt].trim();
        let inner = &t[lt + 1..t.len() - 1];
        let args = split_top_level_entries(inner, &[',']);
        match base {
            "Array" | "ReadonlyArray" | "Set" | "ReadonlySet" if args.len() == 1 => {
                let mapped = map_ts_type_with_aliases(&args[0], aliases)?;
                return Ok(format!("list[{mapped}]"));
            }
            "Promise" if args.len() == 1 => {
                return map_ts_type_with_aliases(&args[0], aliases);
            }
            "Record" | "Map" | "ReadonlyMap" if args.len() == 2 => {
                let k = map_ts_type_with_aliases(&args[0], aliases)?;
                let v = map_ts_type_with_aliases(&args[1], aliases)?;
                return Ok(format!("Map[{k}, {v}]"));
            }
            "PropsWithChildren" | "React.PropsWithChildren" => {
                if args.is_empty() {
                    return Ok("Unit".to_string());
                }
                if args.len() == 1 {
                    return map_ts_type_with_aliases(&args[0], aliases);
                }
            }
            "Readonly" | "Partial" | "Required" | "NonNullable" if args.len() == 1 => {
                return map_ts_type_with_aliases(&args[0], aliases);
            }
            "Pick" | "Omit" if args.len() == 2 => {
                let _ = extract_string_literal_keys(&args[1])?;
                return map_ts_type_with_aliases(&args[0], aliases);
            }
            "FC"
            | "React.FC"
            | "FunctionComponent"
            | "React.FunctionComponent"
            | "ComponentType"
            | "React.ComponentType" => {
                if args.is_empty()
                    || args[0].trim() == "{}"
                    || args[0].trim() == "Record<string, never>"
                {
                    return Ok("fn() to Element".to_string());
                }
                if args.len() == 1 {
                    let props_ty = map_ts_type_with_aliases(&args[0], aliases)?;
                    return if props_ty == "Unit" {
                        Ok("fn() to Element".to_string())
                    } else {
                        Ok(format!("fn({props_ty}) to Element"))
                    };
                }
            }
            "MemoExoticComponent"
            | "React.MemoExoticComponent"
            | "NamedExoticComponent"
            | "React.NamedExoticComponent"
                if args.len() == 1 =>
            {
                let inner_ty = map_ts_type_with_aliases(&args[0], aliases)?;
                return if inner_ty.starts_with("fn(") {
                    Ok(inner_ty)
                } else if inner_ty == "Unit" {
                    Ok("fn() to Element".to_string())
                } else {
                    Ok(format!("fn({inner_ty}) to Element"))
                };
            }
            "ForwardRefExoticComponent" | "React.ForwardRefExoticComponent" if args.len() == 1 => {
                let inner_ty = map_ts_type_with_aliases(&args[0], aliases)?;
                return if inner_ty.starts_with("fn(") {
                    Ok(inner_ty)
                } else if inner_ty == "Unit" {
                    Ok("fn() to Element".to_string())
                } else {
                    Ok(format!("fn({inner_ty}) to Element"))
                };
            }
            "RefAttributes"
            | "React.RefAttributes"
            | "ClassAttributes"
            | "React.ClassAttributes"
                if args.len() == 1 =>
            {
                let _ = map_ts_type_with_aliases(&args[0], aliases)?;
                return Ok("Unit".to_string());
            }
            "ReactElement" | "React.ReactElement" | "JSX.Element" | "React.JSX.Element"
            | "Snippet" => {
                for a in &args {
                    let _ = map_ts_type_with_aliases(a, aliases)?;
                }
                return Ok("Element".to_string());
            }
            other if is_valid_qualified_type_name(other) => {
                let mapped: Result<Vec<String>, String> = args
                    .iter()
                    .map(|a| map_ts_type_with_aliases(a, aliases))
                    .collect();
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
        "boolean" | "true" | "false" => Ok("bool".to_string()),
        "void" | "undefined" | "null" => Ok("Unit".to_string()),
        "ReactNode" | "React.ReactNode" | "JSX.Element" | "React.JSX.Element" | "ReactElement"
        | "React.ReactElement" | "Snippet" => Ok("Element".to_string()),
        "FC"
        | "React.FC"
        | "FunctionComponent"
        | "React.FunctionComponent"
        | "ComponentType"
        | "React.ComponentType" => Ok("fn() to Element".to_string()),
        literal if is_ts_string_literal(literal) => Ok("str".to_string()),
        num_lit if is_ts_number_literal(num_lit) => Ok("float".to_string()),
        other => {
            if let Some(aliased) = aliases.get(other) {
                return Ok(aliased.clone());
            }
            if is_valid_qualified_type_name(other) {
                Ok(other.to_string())
            } else {
                Err(format!(
                    "unsupported TypeScript type `{other}`; declare a named `interface` or `type` record"
                ))
            }
        }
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

    #[test]
    fn unwraps_react19_utility_types_literal_unions_and_callbacks_with_zero_any() {
        assert_eq!(
            map_ts_type_to_vox("PropsWithChildren<CardConfig>").expect("PropsWithChildren"),
            "CardConfig"
        );
        assert_eq!(
            map_ts_type_to_vox("React.PropsWithChildren<Readonly<CardConfig>>")
                .expect("React.PropsWithChildren"),
            "CardConfig"
        );
        assert_eq!(
            map_ts_type_to_vox("Partial<Required<CardConfig>>").expect("Partial/Required"),
            "CardConfig"
        );
        assert_eq!(
            map_ts_type_to_vox("Pick<CardConfig, 'id' | 'title'>").expect("Pick"),
            "CardConfig"
        );
        assert_eq!(
            map_ts_type_to_vox("Omit<CardConfig, 'internal'>").expect("Omit"),
            "CardConfig"
        );
        assert_eq!(
            map_ts_type_to_vox("FC<CardConfig>").expect("FC"),
            "fn(CardConfig) to Element"
        );
        assert_eq!(
            map_ts_type_to_vox("React.FunctionComponent<CardConfig>")
                .expect("React.FunctionComponent"),
            "fn(CardConfig) to Element"
        );
        assert_eq!(
            map_ts_type_to_vox("MemoExoticComponent<FC<CardConfig>>").expect("MemoExoticComponent"),
            "fn(CardConfig) to Element"
        );
        assert_eq!(
            map_ts_type_to_vox(
                "ForwardRefExoticComponent<CardConfig & RefAttributes<HTMLDivElement>>"
            )
            .expect("ForwardRefExoticComponent"),
            "fn(CardConfig) to Element"
        );
        assert_eq!(
            map_ts_type_to_vox("ReactNode").expect("ReactNode"),
            "Element"
        );
        assert_eq!(
            map_ts_type_to_vox("React.ReactNode").expect("React.ReactNode"),
            "Element"
        );
        assert_eq!(
            map_ts_type_to_vox("JSX.Element").expect("JSX.Element"),
            "Element"
        );
        assert_eq!(
            map_ts_type_to_vox("React.JSX.Element").expect("React.JSX.Element"),
            "Element"
        );
        assert_eq!(
            map_ts_type_to_vox("200 | 204 | 404").expect("numeric literal union"),
            "float"
        );
        assert_eq!(
            map_ts_type_to_vox("'sm' | 'md' | 'lg' | undefined")
                .expect("nullable string literal union"),
            "Option[str]"
        );
        assert_eq!(
            map_ts_type_to_vox("(id: string, active?: boolean) => React.JSX.Element")
                .expect("callback"),
            "fn(str, Option[bool]) to Element"
        );

        // Strict zero-any rejection inside every utility wrapper
        for bad in [
            "PropsWithChildren<any>",
            "React.FC<unknown>",
            "Readonly<any>",
            "Partial<unknown>",
            "Omit<CardConfig, any>",
            "Pick<unknown, 'id'>",
            "ForwardRefExoticComponent<any>",
            "CardConfig & RefAttributes<any>",
            "(arg: unknown) => void",
            "'ok' | any",
        ] {
            let err = map_ts_type_to_vox(bad).expect_err(bad);
            assert_eq!(err.code, "vox/import-types/forbidden-any");
        }
    }

    #[test]
    fn extracts_react19_fc_memo_forward_ref_and_utility_type_decls() {
        let dts = r#"
export type Tone = 'neutral' | 'accent' | 'danger';
export type Elevation = 0 | 1 | 2 | 3;
export interface BaseControl {
    id: string;
    label: string;
    tone?: Tone;
    elevation?: Elevation;
    secretToken?: string;
}
export type CompactControlProps = Pick<BaseControl, 'id' | 'label'>;
export declare const ActionButton: React.FC<PropsWithChildren<{
    caption: string;
    disabled?: boolean;
    onPress: (code: Elevation) => void;
}>>;
export declare const MemoToolbar: MemoExoticComponent<FunctionComponent<Omit<BaseControl, 'secretToken'>>>;
export declare const TextInput: ForwardRefExoticComponent<PropsWithChildren<BaseControl> & RefAttributes<HTMLInputElement>>;
"#;
        let out = extract_types_from_source(dts, "controls.d.ts", Some("@acme/controls"))
            .expect("React 19 component wrappers must extract cleanly");

        let comp_names: Vec<&str> = out.components.iter().map(|c| c.name.as_str()).collect();
        assert_eq!(
            comp_names,
            vec!["CompactControl", "ActionButton", "MemoToolbar", "TextInput"]
        );
        assert!(!out.vox_source.contains("any") && !out.vox_source.contains("unknown"));
        assert!(
            out.vox_source.contains(
                "extern component CompactControl(id: str, label: str) = \"@acme/controls\""
            )
        );
        assert!(
            out.vox_source.contains(
                "extern component ActionButton(caption: str, disabled: Option[bool], onPress: fn(float) to Unit) = \"@acme/controls\""
            )
        );
        assert!(
            !out.components
                .iter()
                .find(|c| c.name == "MemoToolbar")
                .expect("MemoToolbar")
                .props
                .iter()
                .any(|p| p.name == "secretToken"),
            "Omit<BaseControl, 'secretToken'> must strip secretToken from MemoToolbar props"
        );
    }
}
