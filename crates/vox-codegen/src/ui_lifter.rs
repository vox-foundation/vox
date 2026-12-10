//! Structural TSX / Svelte 5 / HTML → VUV v2 `.vox` lifter (`vox import-ui`).
//!
//! Parses component source using a recursive zero-dependency template + script
//! analyzer (never regex-only warnings), maps Tailwind utility classes and
//! React hooks / Svelte 5 runes into canonical VUV v2 30-primitive `.vox` components,
//! and immediately runs parse + typecheck + WebIR VUV v2 validation on the result.

use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use crate::type_importer::extract_types_from_source;
use crate::web_ir::{WebIrDiagnostic, WebIrDiagnosticSeverity};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum SourceUiKind {
    Tsx,
    Svelte,
    Html,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UiLiftReport {
    pub component_name: String,
    pub source_kind: SourceUiKind,
    pub vox_source: String,
    pub parse_errors: Vec<String>,
    pub typeck_errors: Vec<String>,
    pub vuv_diagnostics: Vec<WebIrDiagnostic>,
}

impl UiLiftReport {
    #[must_use]
    pub fn is_clean(&self) -> bool {
        self.parse_errors.is_empty()
            && self.typeck_errors.is_empty()
            && !self
                .vuv_diagnostics
                .iter()
                .any(|d| d.severity() == WebIrDiagnosticSeverity::Error)
    }
}

#[derive(Debug, Clone)]
struct StateBinding {
    name: String,
    setter: Option<String>,
    ty: String,
    init: String,
}

#[derive(Debug, Clone)]
struct DerivedBinding {
    name: String,
    expr: String,
}

#[derive(Debug, Clone)]
enum AttrVal {
    BoolTrue,
    Str(String),
    Expr(String),
}

#[derive(Debug, Clone)]
enum TemplateNode {
    Element {
        tag: String,
        attrs: Vec<(String, AttrVal)>,
        children: Vec<TemplateNode>,
    },
    Text(String),
    Expr(String),
    If {
        cond: String,
        then_nodes: Vec<TemplateNode>,
        else_nodes: Vec<TemplateNode>,
    },
    Each {
        list_expr: String,
        item_name: String,
        key_expr: Option<String>,
        body: Vec<TemplateNode>,
    },
}

/// Lift a TSX, Svelte 5, or HTML source file into canonical VUV v2 `.vox` and validate it.
#[must_use]
pub fn lift_ui_source(
    source: &str,
    file_path: &str,
    component_name_override: Option<&str>,
) -> UiLiftReport {
    let source_kind = detect_kind(source, file_path);
    let component_name = component_name_override
        .map(sanitize_pascal_ident)
        .filter(|s| !s.is_empty())
        .or_else(|| infer_component_name(source, file_path))
        .unwrap_or_else(|| "ImportedView".to_string());

    let (script_part, template_part) = split_script_and_template(source, source_kind);
    let (records_src, props) = extract_component_records_and_props(source, file_path);
    let states = extract_state_bindings(&script_part);
    let deriveds = extract_derived_bindings(&script_part);
    let effects = extract_effect_bodies(&script_part);

    let nodes = parse_template(&template_part);
    let mut ctx = EmitCtx {
        states: &states,
        indent: 1,
    };

    let mut vox = records_src;
    let prop_sigs: Vec<String> = props.iter().map(|(n, ty)| format!("{n}: {ty}")).collect();
    vox.push_str(&format!(
        "component {component_name}({}) {{\n",
        prop_sigs.join(", ")
    ));
    for st in &states {
        vox.push_str(&format!("    state {}: {} = {}\n", st.name, st.ty, st.init));
    }
    for der in &deriveds {
        vox.push_str(&format!("    derived {} = {}\n", der.name, der.expr));
    }
    for eff in &effects {
        vox.push_str(&format!("    effect: {{\n        {}\n    }}\n", eff));
    }

    let root_nodes = compact_template_nodes(&nodes);
    vox.push_str("    view: ");
    if root_nodes.is_empty() {
        vox.push_str("empty_state(title=\"Empty\")\n");
    } else if root_nodes.len() == 1 {
        let rendered = ctx.emit_node(&root_nodes[0], false);
        vox.push_str(rendered.trim_start());
        if !vox.ends_with('\n') {
            vox.push('\n');
        }
    } else {
        vox.push_str("column() {\n");
        ctx.indent = 2;
        for child in &root_nodes {
            vox.push_str(&ctx.emit_node(child, true));
        }
        vox.push_str("    }\n");
    }
    vox.push_str("}\n");

    validate_lifted_vox(component_name, source_kind, vox)
}

fn validate_lifted_vox(
    component_name: String,
    source_kind: SourceUiKind,
    vox_source: String,
) -> UiLiftReport {
    let mut parse_errors = Vec::new();
    let mut typeck_errors = Vec::new();
    let mut vuv_diagnostics = Vec::new();

    match vox_compiler::parser::parse(vox_compiler::lexer::cursor::lex(&vox_source)) {
        Ok(ast) => {
            for diag in vox_compiler::typeck::typecheck_ast_module(&vox_source, &ast) {
                if diag.severity == vox_compiler::typeck::diagnostics::TypeckSeverity::Error {
                    typeck_errors.push(diag.message);
                }
            }
            let hir = vox_compiler::hir::lower_module(&ast);
            let web_ir = crate::web_ir::lower::lower_hir_to_web_ir(&hir);
            vuv_diagnostics = crate::web_ir::validate::validate_web_ir(&web_ir);
        }
        Err(errs) => {
            parse_errors = errs.into_iter().map(|e| e.to_string()).collect();
        }
    }

    UiLiftReport {
        component_name,
        source_kind,
        vox_source,
        parse_errors,
        typeck_errors,
        vuv_diagnostics,
    }
}

fn detect_kind(source: &str, file_path: &str) -> SourceUiKind {
    let lower = file_path.to_ascii_lowercase();
    if lower.ends_with(".svelte") || source.contains("$state(") || source.contains("{#each") {
        SourceUiKind::Svelte
    } else if lower.ends_with(".tsx")
        || lower.ends_with(".jsx")
        || source.contains("useState")
        || source.contains("export default function")
        || source.contains("export function")
    {
        SourceUiKind::Tsx
    } else {
        SourceUiKind::Html
    }
}

fn sanitize_pascal_ident(raw: &str) -> String {
    let mut out = String::new();
    for seg in raw.split(|c: char| !c.is_ascii_alphanumeric()) {
        if seg.is_empty() {
            continue;
        }
        let mut chars = seg.chars();
        if let Some(first) = chars.next() {
            out.push(first.to_ascii_uppercase());
            out.extend(chars);
        }
    }
    out
}

fn infer_component_name(source: &str, file_path: &str) -> Option<String> {
    for marker in ["export default function ", "export function ", "function "] {
        if let Some(idx) = source.find(marker) {
            let after = source[idx + marker.len()..].trim_start();
            let end = after
                .find(|c: char| !(c.is_ascii_alphanumeric() || c == '_'))
                .unwrap_or(after.len());
            let candidate = &after[..end];
            if candidate
                .chars()
                .next()
                .is_some_and(|c| c.is_ascii_uppercase())
            {
                return Some(candidate.to_string());
            }
        }
    }
    Path::new(file_path)
        .file_stem()
        .and_then(|s| s.to_str())
        .map(sanitize_pascal_ident)
}

fn split_script_and_template(source: &str, kind: SourceUiKind) -> (String, String) {
    match kind {
        SourceUiKind::Svelte => {
            let mut scripts = String::new();
            let mut rest = source.to_string();
            while let Some(start) = rest.find("<script") {
                let Some(gt) = rest[start..].find('>') else {
                    break;
                };
                let body_start = start + gt + 1;
                let Some(end_rel) = rest[body_start..].find("</script>") else {
                    break;
                };
                scripts.push_str(&rest[body_start..body_start + end_rel]);
                scripts.push('\n');
                rest = format!(
                    "{}{}",
                    &rest[..start],
                    &rest[body_start + end_rel + "</script>".len()..]
                );
            }
            // Also strip `<style>...</style>` blocks from Svelte templates
            while let Some(start) = rest.find("<style") {
                if let Some(end_rel) = rest[start..].find("</style>") {
                    rest = format!(
                        "{}{}",
                        &rest[..start],
                        &rest[start + end_rel + "</style>".len()..]
                    );
                } else {
                    break;
                }
            }
            (scripts, rest)
        }
        SourceUiKind::Tsx => {
            if let Some(ret_idx) = find_component_return_jsx(source) {
                let script = source[..ret_idx].to_string();
                let jsx = extract_jsx_after_return(&source[ret_idx..]);
                (script, jsx)
            } else {
                (String::new(), source.to_string())
            }
        }
        SourceUiKind::Html => (String::new(), source.to_string()),
    }
}

fn find_component_return_jsx(src: &str) -> Option<usize> {
    let mut search_from = 0;
    let mut last_match = None;
    while let Some(rel) = src[search_from..].find("return") {
        let abs = search_from + rel;
        let after = src[abs + "return".len()..].trim_start();
        if after.starts_with('(') || after.starts_with('<') {
            last_match = Some(abs);
        }
        search_from = abs + "return".len();
    }
    last_match
}

fn extract_jsx_after_return(after_ret: &str) -> String {
    let after = after_ret
        .strip_prefix("return")
        .unwrap_or(after_ret)
        .trim_start();
    if let Some(inner) = after.strip_prefix('(') {
        let mut depth = 1i32;
        let mut quote: Option<char> = None;
        for (i, ch) in inner.char_indices() {
            if let Some(q) = quote {
                if ch == q {
                    quote = None;
                }
                continue;
            }
            match ch {
                '"' | '\'' | '`' => quote = Some(ch),
                '(' => depth += 1,
                ')' => {
                    depth -= 1;
                    if depth == 0 {
                        return inner[..i].trim().to_string();
                    }
                }
                _ => {}
            }
        }
    }
    after.to_string()
}

fn extract_component_records_and_props(
    source: &str,
    file_path: &str,
) -> (String, Vec<(String, String)>) {
    let Ok(extracted) = extract_types_from_source(source, file_path, None) else {
        return (String::new(), Vec::new());
    };
    let mut records_vox = String::new();
    for rec in &extracted.records {
        records_vox.push_str(&format!("type {} {{\n", rec.name));
        for f in &rec.fields {
            records_vox.push_str(&format!("    {}: {}\n", f.name, f.vox_type));
        }
        records_vox.push_str("}\n\n");
    }
    let props = extracted
        .components
        .into_iter()
        .next()
        .map(|c| c.props.into_iter().map(|p| (p.name, p.vox_type)).collect())
        .unwrap_or_default();
    (records_vox, props)
}

fn extract_state_bindings(script: &str) -> Vec<StateBinding> {
    let mut out = Vec::new();
    let mut seen = BTreeSet::new();

    // React: `const [x, setX] = useState(init)` or `useState<Type>(init)`
    let mut idx = 0;
    while let Some(rel) = script[idx..].find("useState") {
        let abs = idx + rel;
        let line_start = script[..abs].rfind('\n').map_or(0, |n| n + 1);
        let prefix = &script[line_start..abs];
        if let Some(lb) = prefix.find('[')
            && let Some(rb_rel) = prefix[lb..].find(']')
        {
            let pair = &prefix[lb + 1..lb + rb_rel];
            let mut parts = pair.split(',').map(str::trim);
            if let Some(name) = parts.next().filter(|s| !s.is_empty()) {
                let setter = parts.next().filter(|s| !s.is_empty()).map(str::to_string);
                if let Some((init, ty)) =
                    extract_call_arg_and_type(&script[abs + "useState".len()..])
                    && seen.insert(name.to_string())
                {
                    out.push(StateBinding {
                        name: name.to_string(),
                        setter,
                        ty,
                        init,
                    });
                }
            }
        }
        idx = abs + "useState".len();
    }

    // Svelte 5: `let x = $state(init)` or `let x: Type = $state(init)`
    let mut s_idx = 0;
    while let Some(rel) = script[s_idx..].find("$state") {
        let abs = s_idx + rel;
        let line_start = script[..abs].rfind('\n').map_or(0, |n| n + 1);
        let prefix = script[line_start..abs].trim();
        let name_part = prefix
            .trim_start_matches("let ")
            .trim_end_matches('=')
            .trim();
        let (raw_name, explicit_ty) = match name_part.split_once(':') {
            Some((n, t)) => (n.trim(), Some(t.trim())),
            None => (name_part, None),
        };
        if !raw_name.is_empty()
            && !raw_name.contains('{')
            && let Some((init, inferred_ty)) =
                extract_call_arg_and_type(&script[abs + "$state".len()..])
            && seen.insert(raw_name.to_string())
        {
            let ty = explicit_ty
                .and_then(|t| crate::type_importer::ts_type_to_vox(t, false).ok())
                .unwrap_or(inferred_ty);
            out.push(StateBinding {
                name: raw_name.to_string(),
                setter: None,
                ty,
                init,
            });
        }
        s_idx = abs + "$state".len();
    }

    out
}

fn extract_call_arg_and_type(after_callee: &str) -> Option<(String, String)> {
    let mut s = after_callee.trim_start();
    let mut explicit_ts = None;
    if s.starts_with('<')
        && let Some(gt) = s.find('>')
    {
        explicit_ts = Some(s[1..gt].trim());
        s = s[gt + 1..].trim_start();
    }
    if !s.starts_with('(') {
        return None;
    }
    let mut depth = 0i32;
    let mut end_idx = None;
    for (i, ch) in s.char_indices() {
        match ch {
            '(' => depth += 1,
            ')' => {
                depth -= 1;
                if depth == 0 {
                    end_idx = Some(i);
                    break;
                }
            }
            _ => {}
        }
    }
    let inner = s[1..end_idx?].trim();
    let (init_vox, inferred_ty) = normalize_init_expr(inner);
    let ty = explicit_ts
        .and_then(|t| crate::type_importer::ts_type_to_vox(t, false).ok())
        .unwrap_or(inferred_ty);
    Some((init_vox, ty))
}

fn normalize_init_expr(raw: &str) -> (String, String) {
    let t = raw.trim();
    if t.is_empty() || t == "null" || t == "undefined" {
        return ("None".to_string(), "Option[str]".to_string());
    }
    if t == "true" || t == "false" {
        return (t.to_string(), "bool".to_string());
    }
    if t.parse::<i64>().is_ok() {
        return (t.to_string(), "int".to_string());
    }
    if t.parse::<f64>().is_ok() {
        return (t.to_string(), "float".to_string());
    }
    if (t.starts_with('\'') && t.ends_with('\'') && t.len() >= 2)
        || (t.starts_with('"') && t.ends_with('"') && t.len() >= 2)
    {
        let inner = &t[1..t.len() - 1];
        return (
            format!("\"{}\"", inner.replace('"', "\\\"")),
            "str".to_string(),
        );
    }
    if t.starts_with('[') {
        if t == "[]" {
            return ("[]".to_string(), "list[str]".to_string());
        }
        return (t.replace('\'', "\""), "list[str]".to_string());
    }
    (t.replace('\'', "\""), "str".to_string())
}

fn extract_derived_bindings(script: &str) -> Vec<DerivedBinding> {
    let mut out = Vec::new();
    let mut idx = 0;
    while let Some(rel) = script[idx..].find("$derived") {
        let abs = idx + rel;
        let line_start = script[..abs].rfind('\n').map_or(0, |n| n + 1);
        let prefix = script[line_start..abs].trim();
        let name = prefix
            .trim_start_matches("let ")
            .trim_end_matches('=')
            .trim();
        if let Some((expr, _)) = extract_call_arg_and_type(&script[abs + "$derived".len()..])
            && !name.is_empty()
        {
            out.push(DerivedBinding {
                name: name.to_string(),
                expr: js_expr_to_vox(&expr, &[]),
            });
        }
        idx = abs + "$derived".len();
    }
    out
}

fn extract_effect_bodies(script: &str) -> Vec<String> {
    let mut out = Vec::new();
    for marker in ["$effect(", "useEffect("] {
        let mut idx = 0;
        while let Some(rel) = script[idx..].find(marker) {
            let abs = idx + rel + marker.len();
            if let Some((raw, _)) = extract_call_arg_and_type(&format!("({}", &script[abs..]))
                && let Some(body) = raw.split("=>").nth(1)
            {
                let cleaned = body
                    .trim()
                    .trim_start_matches('{')
                    .trim_end_matches('}')
                    .trim();
                if !cleaned.is_empty() {
                    out.push(cleaned.to_string());
                }
            }
            idx = abs;
        }
    }
    out
}

// ── Recursive Template Parser ────────────────────────────────────────────────

fn parse_template(src: &str) -> Vec<TemplateNode> {
    let bytes = src.as_bytes();
    let mut pos = 0;
    parse_node_list(src, bytes, &mut pos, &[])
}

fn parse_node_list(
    src: &str,
    bytes: &[u8],
    pos: &mut usize,
    stop_prefixes: &[&str],
) -> Vec<TemplateNode> {
    let mut nodes = Vec::new();
    while *pos < bytes.len() {
        let iter_start = *pos;
        let Some(tail) = src.get(*pos..) else {
            break;
        };
        for stop in stop_prefixes {
            if tail.starts_with(stop) {
                return nodes;
            }
        }
        if tail.starts_with("<!--") {
            if let Some(end) = tail.find("-->") {
                *pos += end + 3;
                continue;
            } else {
                break;
            }
        }
        if tail.starts_with("<!") {
            if let Some(gt) = tail.find('>') {
                *pos += gt + 1;
                continue;
            } else {
                break;
            }
        }
        if tail.starts_with("{/*") {
            if let Some(end) = tail.find("*/}") {
                *pos += end + 3;
                continue;
            } else {
                break;
            }
        }
        if tail.starts_with("{#if ") {
            if let Some(if_node) = parse_svelte_if(src, bytes, pos) {
                nodes.push(if_node);
                continue;
            }
        }
        if tail.starts_with("{#each ") {
            if let Some(each_node) = parse_svelte_each(src, bytes, pos) {
                nodes.push(each_node);
                continue;
            }
        }
        if bytes[*pos] == b'{' {
            if let Some(expr_nodes) = parse_curly_expr_or_jsx_control(src, bytes, pos) {
                nodes.extend(expr_nodes);
                continue;
            }
        }
        if bytes[*pos] == b'<' {
            if tail.starts_with("</") && !tail.starts_with("</>") {
                if stop_prefixes.is_empty() {
                    if let Some(gt) = tail.find('>') {
                        *pos += gt + 1;
                        continue;
                    }
                } else {
                    return nodes;
                }
            }
            if tail.starts_with("<>") {
                *pos += 2;
                let children = parse_node_list(src, bytes, pos, &["</>"]);
                if src.get(*pos..).is_some_and(|s| s.starts_with("</>")) {
                    *pos += 3;
                }
                nodes.extend(children);
                continue;
            }
            if let Some(el) = parse_element(src, bytes, pos) {
                nodes.push(el);
                continue;
            }
        }
        // Guarantee strict monotonic progress when a leading `<` or `{` was not a tag/expr
        // (e.g. `<= 5`, `< $10`, or unclosed `{`).
        let start = *pos;
        if *pos == iter_start
            && let Some(ch) = src.get(*pos..).and_then(|s| s.chars().next())
        {
            *pos += ch.len_utf8();
        }
        while *pos < bytes.len() && bytes[*pos] != b'<' && bytes[*pos] != b'{' {
            if let Some(ch) = src.get(*pos..).and_then(|s| s.chars().next()) {
                *pos += ch.len_utf8();
            } else {
                *pos += 1;
            }
        }
        let text = &src[start..*pos];
        if !text.trim().is_empty() {
            let trimmed = text.trim();
            if let Some(TemplateNode::Text(prev)) = nodes.last_mut() {
                prev.push(' ');
                prev.push_str(trimmed);
            } else {
                nodes.push(TemplateNode::Text(trimmed.to_string()));
            }
        }
    }
    nodes
}

fn parse_svelte_if(src: &str, bytes: &[u8], pos: &mut usize) -> Option<TemplateNode> {
    parse_svelte_if_branch(src, bytes, pos, "{#if ", true)
}

fn parse_svelte_if_branch(
    src: &str,
    bytes: &[u8],
    pos: &mut usize,
    open_prefix: &str,
    consume_close: bool,
) -> Option<TemplateNode> {
    let header_end = find_balanced_brace_end(src, *pos)?;
    let cond = src[*pos + open_prefix.len()..header_end].trim().to_string();
    *pos = header_end + 1;
    let then_nodes = parse_node_list(src, bytes, pos, &["{:else if ", "{:else}", "{/if}"]);
    let else_nodes = if src.get(*pos..).is_some_and(|s| s.starts_with("{:else if ")) {
        parse_svelte_if_branch(src, bytes, pos, "{:else if ", false)
            .into_iter()
            .collect()
    } else if src.get(*pos..).is_some_and(|s| s.starts_with("{:else}")) {
        *pos += "{:else}".len();
        parse_node_list(src, bytes, pos, &["{/if}"])
    } else {
        Vec::new()
    };
    if consume_close && src.get(*pos..).is_some_and(|s| s.starts_with("{/if}")) {
        *pos += "{/if}".len();
    }
    Some(TemplateNode::If {
        cond,
        then_nodes,
        else_nodes,
    })
}

fn parse_svelte_each(src: &str, bytes: &[u8], pos: &mut usize) -> Option<TemplateNode> {
    let header_end = find_balanced_brace_end(src, *pos)?;
    let header = src[*pos + "{#each ".len()..header_end].trim();
    *pos = header_end + 1;
    let (list_expr, rest) = header.split_once(" as ")?;
    let (item_raw, key_expr) = match rest.find('(') {
        Some(lp) => {
            let item = rest[..lp].trim();
            let k = rest[lp + 1..].trim_end_matches(')').trim();
            (item, Some(k.to_string()))
        }
        None => (rest.trim(), None),
    };
    let item_name = item_raw
        .split(',')
        .next()
        .unwrap_or("item")
        .trim()
        .to_string();
    let body = parse_node_list(src, bytes, pos, &["{:else}", "{/each}"]);
    if src.get(*pos..).is_some_and(|s| s.starts_with("{:else}")) {
        *pos += "{:else}".len();
        let _ = parse_node_list(src, bytes, pos, &["{/each}"]);
    }
    if src.get(*pos..).is_some_and(|s| s.starts_with("{/each}")) {
        *pos += "{/each}".len();
    }
    Some(TemplateNode::Each {
        list_expr: list_expr.trim().to_string(),
        item_name,
        key_expr,
        body,
    })
}

fn find_balanced_brace_end(src: &str, open_pos: usize) -> Option<usize> {
    let mut depth = 0i32;
    let mut quote: Option<char> = None;
    let mut escaped = false;
    for (rel, ch) in src[open_pos..].char_indices() {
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
        match ch {
            '"' | '\'' | '`' => quote = Some(ch),
            '{' => depth += 1,
            '}' => {
                depth -= 1;
                if depth == 0 {
                    return Some(open_pos + rel);
                }
            }
            _ => {}
        }
    }
    None
}

fn parse_curly_expr_or_jsx_control(
    src: &str,
    _bytes: &[u8],
    pos: &mut usize,
) -> Option<Vec<TemplateNode>> {
    let close = find_balanced_brace_end(src, *pos)?;
    let inner = src[*pos + 1..close].trim();
    *pos = close + 1;
    if inner.is_empty() {
        return Some(Vec::new());
    }
    // Check `{list.map((item) => (<El .../>))}`
    if let Some(map_pos) = inner.find(".map(")
        && let Some(arrow_pos) = inner[map_pos..].find("=>")
    {
        let list_expr = inner[..map_pos].trim().to_string();
        let params_slice = inner[map_pos + ".map(".len()..map_pos + arrow_pos].trim();
        let item_name = params_slice
            .trim_start_matches('(')
            .split([',', ')'])
            .next()
            .unwrap_or("item")
            .trim()
            .to_string();
        let body_raw = inner[map_pos + arrow_pos + 2..]
            .trim()
            .trim_end_matches(')')
            .trim();
        let body_trimmed = body_raw
            .strip_prefix('(')
            .and_then(|s| s.strip_suffix(')'))
            .unwrap_or(body_raw)
            .trim();
        if body_trimmed.starts_with('<') {
            let mut body = parse_template(body_trimmed);
            let mut key_expr = None;
            if let Some(TemplateNode::Element { attrs, .. }) = body.first_mut() {
                if let Some(k_idx) = attrs.iter().position(|(k, _)| k == "key") {
                    let (_, kval) = attrs.remove(k_idx);
                    key_expr = match kval {
                        AttrVal::Expr(e) | AttrVal::Str(e) => Some(e),
                        AttrVal::BoolTrue => None,
                    };
                }
            }
            return Some(vec![TemplateNode::Each {
                list_expr,
                item_name,
                key_expr,
                body,
            }]);
        }
    }
    // Check `{cond && (<El/>)}`
    if let Some(and_pos) = find_top_level_str_outside_angles(inner, "&&") {
        let cond = inner[..and_pos].trim().to_string();
        let rhs = inner[and_pos + 2..].trim();
        let rhs_trimmed = rhs
            .strip_prefix('(')
            .and_then(|s| s.strip_suffix(')'))
            .unwrap_or(rhs)
            .trim();
        if rhs_trimmed.starts_with('<') {
            return Some(vec![TemplateNode::If {
                cond,
                then_nodes: parse_template(rhs_trimmed),
                else_nodes: Vec::new(),
            }]);
        }
    }
    Some(vec![TemplateNode::Expr(inner.to_string())])
}

fn find_top_level_str_outside_angles(s: &str, needle: &str) -> Option<usize> {
    let mut depth = 0i32;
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
        match ch {
            '"' | '\'' | '`' => quote = Some(ch),
            '(' | '{' | '[' => depth += 1,
            ')' | '}' | ']' => depth = (depth - 1).max(0),
            _ if depth == 0 && s[i..].starts_with(needle) => return Some(i),
            _ => {}
        }
    }
    None
}

fn parse_element(src: &str, bytes: &[u8], pos: &mut usize) -> Option<TemplateNode> {
    let start = *pos;
    if bytes.get(*pos)? != &b'<' {
        return None;
    }
    *pos += 1;
    while *pos < bytes.len() && bytes[*pos].is_ascii_whitespace() {
        *pos += 1;
    }
    let tag_start = *pos;
    while *pos < bytes.len()
        && (bytes[*pos].is_ascii_alphanumeric()
            || bytes[*pos] == b'_'
            || bytes[*pos] == b'-'
            || bytes[*pos] == b'.')
    {
        *pos += 1;
    }
    let tag = src[tag_start..*pos].to_string();
    if tag.is_empty() {
        *pos = start;
        return None;
    }

    let mut attrs = Vec::new();
    let mut self_closing = false;
    loop {
        while *pos < bytes.len() && bytes[*pos].is_ascii_whitespace() {
            *pos += 1;
        }
        if *pos >= bytes.len() {
            break;
        }
        if bytes[*pos] == b'/' && bytes.get(*pos + 1) == Some(&b'>') {
            self_closing = true;
            *pos += 2;
            break;
        }
        if bytes[*pos] == b'>' {
            *pos += 1;
            break;
        }
        if bytes[*pos] == b'{' {
            if let Some(end) = find_balanced_brace_end(src, *pos) {
                let shorthand = src[*pos + 1..end].trim().trim_start_matches("...");
                if !shorthand.is_empty()
                    && shorthand
                        .chars()
                        .all(|c| c.is_ascii_alphanumeric() || c == '_')
                {
                    attrs.push((shorthand.to_string(), AttrVal::Expr(shorthand.to_string())));
                }
                *pos = end + 1;
                continue;
            }
        }
        let name_start = *pos;
        while *pos < bytes.len()
            && !bytes[*pos].is_ascii_whitespace()
            && bytes[*pos] != b'='
            && bytes[*pos] != b'>'
            && !(bytes[*pos] == b'/' && bytes.get(*pos + 1) == Some(&b'>'))
        {
            if let Some(ch) = src.get(*pos..).and_then(|s| s.chars().next()) {
                *pos += ch.len_utf8();
            } else {
                *pos += 1;
            }
        }
        let attr_name = src.get(name_start..*pos).unwrap_or("").to_string();
        if attr_name.is_empty() {
            if let Some(ch) = src.get(*pos..).and_then(|s| s.chars().next()) {
                *pos += ch.len_utf8();
            } else {
                *pos += 1;
            }
            continue;
        }
        while *pos < bytes.len() && bytes[*pos].is_ascii_whitespace() {
            *pos += 1;
        }
        if *pos < bytes.len() && bytes[*pos] == b'=' {
            *pos += 1;
            while *pos < bytes.len() && bytes[*pos].is_ascii_whitespace() {
                *pos += 1;
            }
            if *pos < bytes.len() && (bytes[*pos] == b'"' || bytes[*pos] == b'\'') {
                let q = bytes[*pos];
                *pos += 1;
                let v_start = *pos;
                while *pos < bytes.len() && bytes[*pos] != q {
                    if bytes[*pos] == b'\\' && *pos + 1 < bytes.len() {
                        *pos += 2;
                        continue;
                    }
                    *pos += 1;
                }
                let val = src.get(v_start..*pos).unwrap_or("").to_string();
                if *pos < bytes.len() {
                    *pos += 1;
                }
                attrs.push((attr_name, AttrVal::Str(val)));
            } else if *pos < bytes.len() && bytes[*pos] == b'{' {
                if let Some(end) = find_balanced_brace_end(src, *pos) {
                    let expr = src[*pos + 1..end].trim().to_string();
                    *pos = end + 1;
                    attrs.push((attr_name, AttrVal::Expr(expr)));
                } else {
                    *pos += 1;
                }
            }
        } else {
            attrs.push((attr_name, AttrVal::BoolTrue));
        }
    }

    let void_html = matches!(
        tag.to_ascii_lowercase().as_str(),
        "input" | "img" | "br" | "hr" | "meta" | "link"
    );
    let children = if self_closing || void_html {
        Vec::new()
    } else {
        let close_tag = format!("</{tag}>");
        let ch = parse_node_list(src, bytes, pos, &[close_tag.as_str()]);
        if src.get(*pos..).is_some_and(|s| s.starts_with(&close_tag)) {
            *pos += close_tag.len();
        }
        ch
    };
    Some(TemplateNode::Element {
        tag,
        attrs,
        children,
    })
}

fn compact_template_nodes(nodes: &[TemplateNode]) -> Vec<TemplateNode> {
    nodes
        .iter()
        .filter(|n| match n {
            TemplateNode::Text(t) => !t.trim().is_empty(),
            TemplateNode::Expr(e) => !e.trim().is_empty(),
            _ => true,
        })
        .cloned()
        .collect()
}

// ── VUV v2 Emitter ───────────────────────────────────────────────────────────

struct EmitCtx<'a> {
    states: &'a [StateBinding],
    indent: usize,
}

impl<'a> EmitCtx<'a> {
    fn pad(&self) -> String {
        "    ".repeat(self.indent)
    }

    fn emit_node(&mut self, node: &TemplateNode, line_prefix: bool) -> String {
        let pad = if line_prefix {
            self.pad()
        } else {
            String::new()
        };
        match node {
            TemplateNode::Text(t) => self.emit_scrubbed_text(&pad, t),
            TemplateNode::Expr(e) => {
                let vox_e = js_expr_to_vox(e, self.states);
                format!("{pad}text() {{ {vox_e} }}\n")
            }
            TemplateNode::If {
                cond,
                then_nodes,
                else_nodes,
            } => {
                let mut out = format!("{pad}if {} {{\n", js_expr_to_vox(cond, self.states));
                self.indent += 1;
                for c in compact_template_nodes(then_nodes) {
                    out.push_str(&self.emit_node(&c, true));
                }
                self.indent -= 1;
                if !else_nodes.is_empty() {
                    out.push_str(&format!("{pad}}} else {{\n"));
                    self.indent += 1;
                    for c in compact_template_nodes(else_nodes) {
                        out.push_str(&self.emit_node(&c, true));
                    }
                    self.indent -= 1;
                }
                out.push_str(&format!("{pad}}}\n"));
                out
            }
            TemplateNode::Each {
                list_expr,
                item_name,
                key_expr,
                body,
            } => {
                let key_part = key_expr
                    .as_deref()
                    .map(|k| format!(" key={}", js_expr_to_vox(k, self.states)))
                    .unwrap_or_default();
                let mut out = format!(
                    "{pad}for {item_name} in {}{key_part} {{\n",
                    js_expr_to_vox(list_expr, self.states)
                );
                self.indent += 1;
                for c in compact_template_nodes(body) {
                    out.push_str(&self.emit_node(&c, true));
                }
                self.indent -= 1;
                out.push_str(&format!("{pad}}}\n"));
                out
            }
            TemplateNode::Element {
                tag,
                attrs,
                children,
            } => self.emit_element(&pad, tag, attrs, children),
        }
    }

    fn emit_element(
        &mut self,
        pad: &str,
        tag: &str,
        attrs: &[(String, AttrVal)],
        children: &[TemplateNode],
    ) -> String {
        let classes: Vec<&str> = attrs
            .iter()
            .filter(|(k, _)| k == "class" || k == "className")
            .filter_map(|(_, v)| match v {
                AttrVal::Str(s) => Some(s.as_str()),
                _ => None,
            })
            .flat_map(|s| s.split_whitespace())
            .collect();

        let primitive = map_tag_and_classes_to_vuv(tag, attrs, &classes);
        let mut kwargs =
            map_attrs_and_classes_to_kwargs(primitive, tag, attrs, &classes, self.states);
        let children = compact_template_nodes(children);

        // Extract inline label for `surface_header` / `badge` / `tab` / `empty_state` if applicable
        if matches!(primitive, "heading")
            && let Some(level) = heading_level(tag)
        {
            kwargs.insert("level".to_string(), level.to_string());
        }

        let kwarg_str = if kwargs.is_empty() {
            "()".to_string()
        } else {
            let parts: Vec<String> = kwargs.iter().map(|(k, v)| format!("{k}={v}")).collect();
            format!("({})", parts.join(", "))
        };

        if children.is_empty() {
            if matches!(primitive, "button" | "text" | "heading" | "link") {
                let placeholder = if primitive == "button" {
                    "Action"
                } else {
                    "Content"
                };
                format!("{pad}{primitive}{kwarg_str} {{ \"{placeholder}\" }}\n")
            } else {
                format!("{pad}{primitive}{kwarg_str}\n")
            }
        } else if children.len() == 1
            && matches!(primitive, "heading" | "text" | "button" | "link" | "badge")
            && matches!(&children[0], TemplateNode::Text(t) if !t.chars().any(is_pictographic_emoji))
        {
            if let TemplateNode::Text(t) = &children[0] {
                let clean = scrub_copy(t);
                format!(
                    "{pad}{primitive}{kwarg_str} {{ \"{}\" }}\n",
                    escape_vox_str(&clean)
                )
            } else {
                unreachable!()
            }
        } else if children.len() == 1
            && matches!(primitive, "heading" | "text" | "button" | "link" | "badge")
            && matches!(&children[0], TemplateNode::Expr(_))
        {
            if let TemplateNode::Expr(e) = &children[0] {
                let vox_e = js_expr_to_vox(e, self.states);
                format!("{pad}{primitive}{kwarg_str} {{ {vox_e} }}\n")
            } else {
                unreachable!()
            }
        } else {
            let effective_open = if primitive == "text" {
                "row(gap=2, align=\"center\")".to_string()
            } else {
                format!("{primitive}{kwarg_str}")
            };
            let mut out = format!("{pad}{effective_open} {{\n");
            self.indent += 1;
            for c in &children {
                out.push_str(&self.emit_node(c, true));
            }
            self.indent -= 1;
            out.push_str(&format!("{pad}}}\n"));
            out
        }
    }

    fn emit_scrubbed_text(&self, pad: &str, raw: &str) -> String {
        let mut out = String::new();
        let mut buf = String::new();
        for ch in raw.chars() {
            if is_variation_or_zwj(ch) {
                continue;
            }
            if is_pictographic_emoji(ch) {
                let clean = scrub_copy(&buf);
                if !clean.is_empty() {
                    out.push_str(&format!(
                        "{pad}text() {{ \"{}\" }}\n",
                        escape_vox_str(&clean)
                    ));
                }
                buf.clear();
                let icon_name = emoji_to_lucide_name(ch);
                out.push_str(&format!("{pad}icon(name=\"{icon_name}\")\n"));
            } else {
                buf.push(ch);
            }
        }
        let clean = scrub_copy(&buf);
        if !clean.is_empty() || out.is_empty() {
            let label = if clean.is_empty() { "Text" } else { &clean };
            out.push_str(&format!(
                "{pad}text() {{ \"{}\" }}\n",
                escape_vox_str(label)
            ));
        }
        out
    }
}

fn map_tag_and_classes_to_vuv(
    tag: &str,
    attrs: &[(String, AttrVal)],
    classes: &[&str],
) -> &'static str {
    let lower = tag.to_ascii_lowercase();
    match lower.as_str() {
        "main" => "app_shell",
        "aside" => "dock_shell",
        "header" => "surface_header",
        "nav" => "toolbar",
        "footer" => "status_bar",
        "h1" | "h2" | "h3" | "h4" | "h5" | "h6" | "heading" => "heading",
        "p" | "span" | "label" | "text" => "text",
        "button" => "button",
        "a" | "link" => "link",
        "img" | "image" => "image",
        "select" | "combobox" => "combobox",
        "switch" => "switch",
        "slider" => "slider",
        "rotaryknob" | "rotary_knob" => "rotary_knob",
        "input" => {
            let ty = attrs.iter().find_map(|(k, v)| match (k.as_str(), v) {
                ("type", AttrVal::Str(s)) => Some(s.as_str()),
                _ => None,
            });
            match ty {
                Some("checkbox") => "switch",
                Some("range") => "slider",
                _ => "input",
            }
        }
        "textarea" => "textarea",
        "table" | "datatable" | "data_table" => "data_table",
        "pre" | "code" | "terminalwell" | "terminal_well" => "terminal_well",
        "dialog" => "dialog",
        "modal" => "dialog",
        "sheet" | "drawer" => "sheet",
        "popover" => "popover",
        "dropdownmenu" | "dropdown_menu" => "dropdown_menu",
        "commandpalette" | "command_palette" | "command" => "command_palette",
        "tabs" => "tabs",
        "tab" | "tabstrigger" => "tab",
        "badge" => "badge",
        "avatar" => "avatar",
        "skeleton" => "skeleton",
        "scrollarea" | "scroll_area" => "scroll_area",
        "card" | "bentocard" | "bento_card" => "bento_card",
        "bentogrid" | "bento_grid" => "bento_grid",
        "statkpi" | "stat_kpi" => "stat_kpi",
        "sparkline" => "sparkline",
        "areachart" | "area_chart" => "area_chart",
        "emptystate" | "empty_state" => "empty_state",
        "splitpane" | "split_pane" => "split_pane",
        _ => {
            if classes
                .iter()
                .any(|c| *c == "grid" || c.starts_with("grid-cols-"))
            {
                "bento_grid"
            } else if classes
                .iter()
                .any(|c| c.contains("overflow-y-auto") || c.contains("overflow-auto"))
            {
                "scroll_area"
            } else if classes
                .iter()
                .any(|c| *c == "rounded-lg" || *c == "rounded-xl")
                && classes
                    .iter()
                    .any(|c| *c == "border" || c.starts_with("border-"))
            {
                "bento_card"
            } else if classes.contains(&"flex-row")
                || (classes.contains(&"flex") && !classes.contains(&"flex-col"))
            {
                "row"
            } else {
                "column"
            }
        }
    }
}

fn map_attrs_and_classes_to_kwargs(
    primitive: &str,
    _tag: &str,
    attrs: &[(String, AttrVal)],
    classes: &[&str],
    states: &[StateBinding],
) -> BTreeMap<String, String> {
    let mut kwargs = BTreeMap::new();

    for c in classes {
        if let Some(rest) = c.strip_prefix("gap-")
            && rest.parse::<u32>().is_ok()
        {
            kwargs.insert("gap".to_string(), rest.to_string());
        } else if let Some(rest) = c.strip_prefix("p-")
            && rest.parse::<u32>().is_ok()
        {
            kwargs.insert("pad".to_string(), rest.to_string());
        } else if let Some(rest) = c.strip_prefix("grid-cols-")
            && rest.parse::<u32>().is_ok()
            && primitive == "bento_grid"
        {
            kwargs.insert("cols".to_string(), rest.to_string());
        } else if *c == "items-center" {
            kwargs.insert("align".to_string(), "\"center\"".to_string());
        } else if *c == "justify-between" {
            kwargs.insert("justify".to_string(), "\"between\"".to_string());
        }
    }

    for (k, v) in attrs {
        match k.as_str() {
            "class" | "className" | "key" | "type" | "data-testid" => {}
            "onClick" | "on:click" | "onclick" | "on_click" => {
                if let AttrVal::Expr(e) = v {
                    kwargs.insert("on_click".to_string(), wrap_handler_lambda(e, states));
                }
            }
            "onChange" | "on:change" | "onchange" | "on_change" | "onCheckedChange" => {
                if let AttrVal::Expr(e) = v {
                    kwargs.insert("on_change".to_string(), wrap_handler_lambda(e, states));
                }
            }
            "href" | "to" if primitive == "link" => {
                if let Some(lit) = attr_val_to_vox(v, states) {
                    kwargs.insert("href".to_string(), lit);
                }
            }
            "bind:value" => {
                if let AttrVal::Expr(e) = v {
                    kwargs.insert("value".to_string(), js_expr_to_vox(e, states));
                }
            }
            "bind:checked" => {
                if let AttrVal::Expr(e) = v {
                    kwargs.insert("checked".to_string(), js_expr_to_vox(e, states));
                }
            }
            "aria-label" | "aria_label" => {
                if let Some(lit) = attr_val_to_vox(v, states) {
                    kwargs.insert("aria_label".to_string(), lit);
                }
            }
            "checked" | "value" | "placeholder" | "title" | "label" | "name" | "src" | "alt"
            | "open" | "variant" => {
                if let Some(lit) = attr_val_to_vox(v, states) {
                    kwargs.insert(k.clone(), lit);
                }
            }
            _ => {}
        }
    }

    if matches!(
        primitive,
        "switch" | "input" | "textarea" | "combobox" | "slider" | "rotary_knob"
    ) && !kwargs.contains_key("aria_label")
        && !kwargs.contains_key("aria_labelledby")
    {
        let fallback = kwargs
            .get("label")
            .or_else(|| kwargs.get("placeholder"))
            .or_else(|| kwargs.get("name"))
            .cloned()
            .unwrap_or_else(|| {
                if primitive == "switch" {
                    "\"Toggle\"".to_string()
                } else {
                    "\"Control\"".to_string()
                }
            });
        kwargs.insert("aria_label".to_string(), fallback);
    }

    if primitive == "area_chart" || primitive == "sparkline" {
        kwargs.insert("fill_parent".to_string(), "true".to_string());
    }

    kwargs
}

fn attr_val_to_vox(val: &AttrVal, states: &[StateBinding]) -> Option<String> {
    match val {
        AttrVal::BoolTrue => Some("true".to_string()),
        AttrVal::Str(s) => Some(format!("\"{}\"", escape_vox_str(&scrub_copy(s)))),
        AttrVal::Expr(e) => Some(js_expr_to_vox(e, states)),
    }
}

fn wrap_handler_lambda(raw: &str, states: &[StateBinding]) -> String {
    let trimmed = raw.trim();
    if trimmed.starts_with("fn(") {
        return trimmed.to_string();
    }
    if let Some((_, body)) = trimmed.split_once("=>") {
        let converted = rewrite_setters_to_assigns(
            body.trim()
                .trim_start_matches('{')
                .trim_end_matches('}')
                .trim(),
            states,
        );
        return format!("{{fn() {{ {converted} }}}}",);
    }
    let converted = rewrite_setters_to_assigns(trimmed, states);
    format!("{{fn() {{ {converted} }}}}")
}

fn rewrite_setters_to_assigns(body: &str, states: &[StateBinding]) -> String {
    let mut s = js_expr_to_vox(body, states);
    for st in states {
        if let Some(setter) = &st.setter {
            let needle = format!("{setter}(");
            if let Some(idx) = s.find(&needle)
                && let Some(close_rel) = s[idx + needle.len()..].rfind(')')
            {
                let arg = &s[idx + needle.len()..idx + needle.len() + close_rel];
                let replacement = format!("{} = {}", st.name, arg.trim());
                s = format!(
                    "{}{}{}",
                    &s[..idx],
                    replacement,
                    &s[idx + needle.len() + close_rel + 1..]
                );
            }
        }
    }
    s
}

fn js_expr_to_vox(raw: &str, _states: &[StateBinding]) -> String {
    let mut s = raw.trim().replace("===", "==").replace("!==", "!=");
    if s.contains(" && ") {
        s = s.replace(" && ", " and ");
    }
    if s.contains(" || ") {
        s = s.replace(" || ", " or ");
    }
    if s.starts_with('\'') && s.ends_with('\'') && s.len() >= 2 {
        s = format!("\"{}\"", &s[1..s.len() - 1]);
    }
    let mut out = String::with_capacity(s.len() + 8);
    let chars: Vec<char> = s.chars().collect();
    let mut quote: Option<char> = None;
    let mut i = 0;
    while i < chars.len() {
        let ch = chars[i];
        if let Some(q) = quote {
            out.push(ch);
            if ch == '\\' && i + 1 < chars.len() {
                i += 1;
                out.push(chars[i]);
            } else if ch == q {
                quote = None;
            }
            i += 1;
            continue;
        }
        if ch == '"' || ch == '\'' {
            quote = Some(ch);
            out.push(ch);
        } else if ch == '!' && chars.get(i + 1) != Some(&'=') {
            out.push_str("not ");
        } else {
            out.push(ch);
        }
        i += 1;
    }
    out
}

fn heading_level(tag: &str) -> Option<u32> {
    match tag.to_ascii_lowercase().as_str() {
        "h1" => Some(1),
        "h2" => Some(2),
        "h3" => Some(3),
        "h4" => Some(4),
        "h5" => Some(5),
        "h6" => Some(6),
        _ => None,
    }
}

fn is_pictographic_emoji(ch: char) -> bool {
    let cp = ch as u32;
    (0x1F300..=0x1FAFF).contains(&cp) || (0x2600..=0x27BF).contains(&cp)
}

fn emoji_to_lucide_name(ch: char) -> &'static str {
    match ch {
        '✨' => "sparkles",
        '🚀' => "rocket",
        '🔥' => "flame",
        '⚡' => "zap",
        '🔍' => "search",
        '✅' => "check-circle",
        '❌' => "x-circle",
        '⚙' | '🛠' => "settings",
        _ => "circle",
    }
}

fn is_variation_or_zwj(ch: char) -> bool {
    matches!(ch, '\u{FE0E}' | '\u{FE0F}' | '\u{200D}')
}

fn scrub_copy(raw: &str) -> String {
    let filtered: String = raw
        .chars()
        .filter(|c| *c != '`' && !is_variation_or_zwj(*c) && !is_pictographic_emoji(*c))
        .collect();
    let trimmed = filtered.trim();
    if trimmed.starts_with('[') && trimmed.ends_with(']') && trimmed.len() >= 2 {
        trimmed[1..trimmed.len() - 1].trim().to_string()
    } else {
        trimmed.to_string()
    }
}

fn escape_vox_str(s: &str) -> String {
    s.replace('\\', "\\\\").replace('"', "\\\"")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lifts_v0_tsx_bento_dashboard_to_validated_vuv_v2_vox() {
        let tsx = r#"
import React, { useState } from "react";

export function AnalyticsPanel() {
    const [active, setActive] = useState(false);
    const [filter, setFilter] = useState("all");
    return (
        <main>
            <header>
                <h1>Metrics Overview</h1>
            </header>
            <div className="grid grid-cols-2 gap-4">
                <Card>
                    <p>✨ Live Throughput</p>
                    <Button onClick={() => setActive(true)}>Activate</Button>
                </Card>
                <Card>
                    <Switch checked={active} onCheckedChange={() => setActive(false)} />
                    <input value={filter} onChange={() => setFilter("recent")} placeholder="Filter..." />
                </Card>
            </div>
        </main>
    );
}
"#;
        let report = lift_ui_source(tsx, "AnalyticsPanel.tsx", None);
        assert_eq!(report.component_name, "AnalyticsPanel");
        assert!(report.vox_source.contains("state active: bool = false"));
        assert!(report.vox_source.contains("app_shell"));
        assert!(report.vox_source.contains("bento_grid(cols=2, gap=4)"));
        assert!(report.vox_source.contains("bento_card()"));
        assert!(report.vox_source.contains("icon(name=\"sparkles\")"));
        assert!(report.vox_source.contains("active = true"));
        assert!(
            report.is_clean(),
            "lifted TSX must parse, typecheck, and pass VUV v2 validation cleanly; report:\n{report:#?}"
        );
    }

    #[test]
    fn lifts_svelte5_runes_and_control_flow_to_validated_vuv_v2_vox() {
        let svelte = r#"
<script lang="ts">
interface Item {
    id: string;
    label: string;
}
interface Props {
    title: string;
    items: Item[];
}
let { title, items }: Props = $props();
let showEmpty = $state(false);
</script>

<main>
    <header>
        <h2>{title}</h2>
    </header>
    <nav>
        <button onclick={() => showEmpty = !showEmpty}>Toggle</button>
    </nav>
    {#if showEmpty}
        <EmptyState title="Nothing here" />
    {:else}
        <div class="flex flex-col gap-3">
            {#each items as item (item.id)}
                <Card>
                    <p>{item.label}</p>
                </Card>
            {/each}
        </div>
    {/if}
</main>
"#;
        let report = lift_ui_source(svelte, "ItemsBoard.svelte", None);
        assert_eq!(report.component_name, "ItemsBoard");
        assert!(
            report
                .vox_source
                .contains("component ItemsBoard(title: str, items: list[Item])")
        );
        assert!(report.vox_source.contains("state showEmpty: bool = false"));
        assert!(report.vox_source.contains("for item in items key=item.id"));
        assert!(report.vox_source.contains("toolbar()"));
        assert!(
            report
                .vox_source
                .contains("empty_state(title=\"Nothing here\")")
        );
        assert!(
            report.is_clean(),
            "lifted Svelte must parse, typecheck, and have zero blocking VUV v2 diagnostics; report:\n{report:#?}"
        );
    }

    #[test]
    fn lifted_static_hollow_button_triggers_vuv2_diagnostic() {
        let html = r#"
<main>
    <button>Hollow Click</button>
</main>
"#;
        let report = lift_ui_source(html, "Mock.html", None);
        assert!(
            report
                .vuv_diagnostics
                .iter()
                .any(|d| d.code == "vox/vuv/paper-control" || d.code == "vox/vuv/hollow-handler"),
            "lifted un-wired HTML button must trigger VUV2 blocking totality diagnostic; got: {report:#?}"
        );
    }

    #[test]
    fn lifts_doctype_and_stray_close_tag_and_comparison_text_without_hanging() {
        let html = r#"<!DOCTYPE html>
</div>
<main>
    <p>Price <= 5 and < $10</p>
    <p>Unclosed { brace stays text</p>
</main>
"#;
        let report = lift_ui_source(html, "Pricing.html", None);
        assert!(
            report.vox_source.contains("Price <= 5 and < $10"),
            "comparison `<` must lift as text without stalling; got:\n{}",
            report.vox_source
        );
        assert!(
            report.vox_source.contains("Unclosed { brace stays text"),
            "unclosed `{{` must lift as text without stalling; got:\n{}",
            report.vox_source
        );
        assert!(
            report.is_clean(),
            "DOCTYPE + comparison + unclosed brace HTML must lift cleanly:\n{report:#?}"
        );
    }

    #[test]
    fn lifts_non_ascii_jsx_conditionals_and_variation_selector_emoji_cleanly() {
        let tsx = r#"
import React, { useState } from "react";

export function ProfileSettings() {
    const [open, setOpen] = useState(false);
    const [author] = useState("José");
    return (
        <main>
            {author === "José ✨" && (<p>Hola José</p>)}
            <button onClick={() => setOpen(true)} aria-label="⚙️ Settings">⚙️ Settings</button>
        </main>
    );
}
"#;
        let report = lift_ui_source(tsx, "ProfileSettings.tsx", None);
        assert!(
            report.vox_source.contains("icon(name=\"settings\")"),
            "gear emoji must lift to settings icon:\n{}",
            report.vox_source
        );
        assert!(
            !report.vox_source.contains('\u{FE0F}'),
            "variation selector U+FE0F must be stripped:\n{}",
            report.vox_source
        );
        assert!(
            report.is_clean(),
            "non-ASCII JSX + ⚙️ Settings must lift cleanly without vox/vuv/banned-glyph:\n{report:#?}"
        );
    }

    #[test]
    fn lifts_svelte_else_if_and_nested_brace_conditions_cleanly() {
        let svelte = r#"
<script lang="ts">
let count = $state(0);
</script>
<main>
    <button onclick={() => count = count + 1}>Increment</button>
    {#if count == 0}
        <p>Zero</p>
    {:else if count == 1}
        <p>One</p>
    {:else}
        <p>Many</p>
    {/if}
</main>
"#;
        let report = lift_ui_source(svelte, "CounterSteps.svelte", None);
        assert!(report.vox_source.contains("if count == 0"));
        assert!(report.vox_source.contains("if count == 1"));
        assert!(report.vox_source.contains("\"Many\""));
        assert!(
            report.is_clean(),
            "Svelte {{:else if}} chain must lift cleanly:\n{report:#?}"
        );
    }
}
