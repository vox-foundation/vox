use quote::ToTokens;
use std::collections::HashMap;
use std::path::Path;
use syn::spanned::Spanned;
use syn::visit::Visit;

/// Frontend callees that mark a backend boundary crossing. The arg0 string literal becomes
/// the target. TODO: a declarative config when a 3rd boundary kind lands — see spec §non-fork.
const BOUNDARY_CALLEES: &[&str] = &["invoke", "callTool"];

#[derive(serde::Serialize, serde::Deserialize, Clone, Debug, Default)]
pub struct ExtractedNode {
    pub id: String,
    pub label: String,
    pub kind: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub start_line: Option<usize>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub end_line: Option<usize>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub signature: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub doc_summary: Option<String>,
}

#[derive(serde::Serialize, serde::Deserialize, Clone, Debug)]
pub struct ExtractedEdge {
    pub source: String,
    pub target: String,
    #[serde(default = "default_confidence")]
    pub confidence: String,
    #[serde(default = "default_edge_kind")]
    pub kind: String,
}

pub(crate) fn default_confidence() -> String {
    "resolved".into()
}

pub(crate) fn default_edge_kind() -> String {
    "calls".into()
}

#[derive(serde::Serialize, serde::Deserialize, Clone, Debug)]
pub struct ExtractedGraph {
    pub nodes: Vec<ExtractedNode>,
    pub edges: Vec<ExtractedEdge>,
}

/// Bump when the extraction scheme changes (node-id format, edge rules). Folded into the
/// per-file cache key in `rebuild` so unchanged files re-extract instead of returning a
/// graph built under the old scheme.
pub const EXTRACTOR_VERSION: &str = "6";

// Symbol id scheme (EXTRACTOR_VERSION 5). Ids are unique and deterministic per file content:
//
//     <path>::<container>*::<name>[#<n>]
//
// * `<path>` is the repo-relative file path. It never contains `::`, so
//   `id.split("::").next()` is always the file and `id.rsplit("::").next()` the name.
// * `<container>` is zero or more enclosing scopes, outermost first: inline `mod` names,
//   enclosing fns (for nested items), Rust impl self types, trait names, TS/Python classes.
//   - inherent impl: the self type's last path segment without generics
//     (`impl<T> a::Foo<T>` -> `Foo`);
//   - trait impl: `<Self as Trait>`, Trait being the trait's last path segment WITH its
//     generic args (`impl From<u8> for Foo` -> `<Foo as From<u8>>`), so the several
//     `From<_>` impls of one type stay distinct;
//   - non-path self types (`&T`, `[T]`, tuples) render as compact tokens.
//   A rendered container never contains `::` (replaced by `.`), so every `::`-separated
//   segment is exactly one path / container / name.
// * Free top-level fns keep `<path>::<name>`.
// * `#<n>` (n >= 2, source order) disambiguates a residual same-file collision, e.g.
//   cfg-gated duplicate definitions. The first occurrence keeps the bare id.
//
// Kinds: `fn`, `method` (fn directly inside an impl / trait / class), `struct` (Rust
// structs, TS/Python classes), `enum`, `trait`, `type`.

/// Join `module_id`, the container scope, and `name` with `::`. Empty `module_id` yields
/// an unqualified id so the legacy `extract_ast` wrapper keeps bare names.
pub(crate) fn qualify_in(module_id: &str, scope: &[String], name: &str) -> String {
    let mut parts: Vec<&str> = Vec::with_capacity(scope.len() + 2);
    if !module_id.is_empty() {
        parts.push(module_id);
    }
    parts.extend(scope.iter().map(String::as_str));
    parts.push(name);
    parts.join("::")
}

/// Per-file id allocator: the n-th (n >= 2) occurrence of an id gets a `#n` suffix.
#[derive(Default)]
pub(crate) struct IdAlloc(HashMap<String, u32>);

impl IdAlloc {
    pub(crate) fn alloc(&mut self, id: String) -> String {
        let n = self.0.entry(id.clone()).or_insert(0);
        *n += 1;
        if *n == 1 { id } else { format!("{id}#{n}") }
    }
}

/// Token text with whitespace dropped except between two identifier characters, and `::`
/// replaced by `.` (see the id scheme above): `From < Vec < T > >` -> `From<Vec<T>>`.
fn compact_tokens(t: &impl quote::ToTokens) -> String {
    let raw = t.to_token_stream().to_string();
    let is_ident = |c: char| c.is_alphanumeric() || c == '_';
    let chars: Vec<char> = raw.chars().collect();
    let mut out = String::with_capacity(raw.len());
    for (i, &c) in chars.iter().enumerate() {
        if c == ' '
            && !(out.chars().last().is_some_and(is_ident)
                && chars.get(i + 1).copied().is_some_and(is_ident))
        {
            continue;
        }
        out.push(c);
    }
    out.replace("::", ".")
}

fn impl_container(node: &syn::ItemImpl) -> String {
    let self_ty = match &*node.self_ty {
        syn::Type::Path(p) => p
            .path
            .segments
            .last()
            .map(|s| s.ident.to_string())
            .unwrap_or_default(),
        other => compact_tokens(other),
    };
    match node
        .trait_
        .as_ref()
        .and_then(|(_, path, _)| path.segments.last())
    {
        Some(seg) => format!(
            "<{self_ty} as {}{}>",
            seg.ident,
            compact_tokens(&seg.arguments)
        ),
        None => self_ty,
    }
}

fn extract_doc_summary(attrs: &[syn::Attribute]) -> Option<String> {
    let mut doc_lines = Vec::new();
    for attr in attrs {
        if attr.path().is_ident("doc") {
            if let syn::Meta::NameValue(nv) = &attr.meta {
                if let syn::Expr::Lit(syn::ExprLit {
                    lit: syn::Lit::Str(s),
                    ..
                }) = &nv.value
                {
                    let val = s.value();
                    let trimmed = val.trim();
                    if !trimmed.is_empty() {
                        doc_lines.push(trimmed.to_string());
                    }
                }
            }
        }
    }
    if doc_lines.is_empty() {
        None
    } else {
        Some(doc_lines.join(" "))
    }
}

fn signature_from_item(item: &impl quote::ToTokens) -> Option<String> {
    let s = item.to_token_stream().to_string();
    let first = s.split('{').next().unwrap_or(&s).trim();
    let cleaned = first.trim_end_matches(';').trim();
    if cleaned.is_empty() {
        None
    } else {
        Some(cleaned.to_string())
    }
}

struct RustVisitor {
    module_id: String,
    /// Enclosing container segments (see the id scheme).
    scope: Vec<String>,
    /// Qualified prefix of the enclosing impl / trait, for resolving `Self::x()`.
    impl_prefix: Option<String>,
    ids: IdAlloc,
    nodes: Vec<ExtractedNode>,
    edges: Vec<ExtractedEdge>,
    current_fn: Option<String>,
}

impl RustVisitor {
    fn def(
        &mut self,
        name: String,
        kind: &str,
        span: proc_macro2::Span,
        sig: Option<String>,
        doc: Option<String>,
    ) -> String {
        let id = self
            .ids
            .alloc(qualify_in(&self.module_id, &self.scope, &name));
        let start_line = span.start().line;
        let end_line = span.end().line.max(start_line);
        self.nodes.push(ExtractedNode {
            id: id.clone(),
            label: name,
            kind: kind.to_string(),
            start_line: Some(start_line),
            end_line: Some(end_line),
            signature: sig,
            doc_summary: doc,
        });
        id
    }

    /// Define a fn/method and walk its body with it as the edge source and a scope.
    fn def_fn(
        &mut self,
        ident: &syn::Ident,
        kind: &str,
        span: proc_macro2::Span,
        sig: Option<String>,
        doc: Option<String>,
        walk: impl FnOnce(&mut Self),
    ) {
        let name = ident.to_string();
        let id = self.def(name.clone(), kind, span, sig, doc);
        let old_fn = self.current_fn.replace(id);
        self.scope.push(name);
        walk(self);
        self.scope.pop();
        self.current_fn = old_fn;
    }

    /// Walk a container (inline mod, impl, trait). `is_impl` makes it the `Self` target.
    fn enter(&mut self, seg: String, is_impl: bool, walk: impl FnOnce(&mut Self)) {
        self.scope.push(seg);
        let old_impl = if is_impl {
            let prefix = self.scope.join("::");
            let prefix = if self.module_id.is_empty() {
                prefix
            } else {
                format!("{}::{prefix}", self.module_id)
            };
            self.impl_prefix.replace(prefix)
        } else {
            self.impl_prefix.clone()
        };
        walk(self);
        self.impl_prefix = old_impl;
        self.scope.pop();
    }
}

impl<'ast> Visit<'ast> for RustVisitor {
    fn visit_item_fn(&mut self, node: &'ast syn::ItemFn) {
        let doc = extract_doc_summary(&node.attrs);
        let sig = Some(node.sig.to_token_stream().to_string());
        self.def_fn(&node.sig.ident, "fn", node.span(), sig, doc, |v| {
            syn::visit::visit_item_fn(v, node)
        });
    }
    fn visit_impl_item_fn(&mut self, node: &'ast syn::ImplItemFn) {
        let doc = extract_doc_summary(&node.attrs);
        let sig = Some(node.sig.to_token_stream().to_string());
        self.def_fn(&node.sig.ident, "method", node.span(), sig, doc, |v| {
            syn::visit::visit_impl_item_fn(v, node)
        });
    }
    fn visit_trait_item_fn(&mut self, node: &'ast syn::TraitItemFn) {
        let doc = extract_doc_summary(&node.attrs);
        let sig = Some(node.sig.to_token_stream().to_string());
        self.def_fn(&node.sig.ident, "method", node.span(), sig, doc, |v| {
            syn::visit::visit_trait_item_fn(v, node)
        });
    }
    fn visit_item_impl(&mut self, node: &'ast syn::ItemImpl) {
        self.enter(impl_container(node), true, |v| {
            syn::visit::visit_item_impl(v, node)
        });
    }
    fn visit_item_trait(&mut self, node: &'ast syn::ItemTrait) {
        let name = node.ident.to_string();
        let doc = extract_doc_summary(&node.attrs);
        let sig = signature_from_item(node);
        self.def(name.clone(), "trait", node.span(), sig, doc);
        self.enter(name, true, |v| syn::visit::visit_item_trait(v, node));
    }
    fn visit_item_mod(&mut self, node: &'ast syn::ItemMod) {
        if node.content.is_some() {
            self.enter(node.ident.to_string(), false, |v| {
                syn::visit::visit_item_mod(v, node)
            });
        }
    }
    fn visit_item_struct(&mut self, node: &'ast syn::ItemStruct) {
        let doc = extract_doc_summary(&node.attrs);
        let sig = signature_from_item(node);
        self.def(node.ident.to_string(), "struct", node.span(), sig, doc);
        syn::visit::visit_item_struct(self, node);
    }
    fn visit_item_enum(&mut self, node: &'ast syn::ItemEnum) {
        let doc = extract_doc_summary(&node.attrs);
        let sig = signature_from_item(node);
        self.def(node.ident.to_string(), "enum", node.span(), sig, doc);
        syn::visit::visit_item_enum(self, node);
    }
    fn visit_item_type(&mut self, node: &'ast syn::ItemType) {
        let doc = extract_doc_summary(&node.attrs);
        let sig = signature_from_item(node);
        self.def(node.ident.to_string(), "type", node.span(), sig, doc);
        syn::visit::visit_item_type(self, node);
    }
    /// Call targets: `f()` -> bare `f` (free fns only); `Self::f()` -> the enclosing
    /// impl's qualified id; `a::Type::f()` (capitalized qualifier) -> `Type::f`, a method
    /// hint. All other paths (`module::f()`) -> bare `f`. Resolved in `rebuild`.
    fn visit_expr_call(&mut self, node: &'ast syn::ExprCall) {
        if let (syn::Expr::Path(expr_path), Some(current_fn)) = (&*node.func, &self.current_fn) {
            let segs = &expr_path.path.segments;
            if let Some(last) = segs.last() {
                let name = last.ident.to_string();
                let qualifier = segs.len().checked_sub(2).map(|i| &segs[i].ident);
                let target = match (qualifier, &self.impl_prefix) {
                    (Some(q), Some(prefix)) if q == "Self" => format!("{prefix}::{name}"),
                    (Some(q), _) if q.to_string().starts_with(char::is_uppercase) => {
                        format!("{q}::{name}")
                    }
                    _ => name,
                };
                self.edges.push(ExtractedEdge {
                    source: current_fn.clone(),
                    target,
                    confidence: "resolved".into(),
                    kind: "calls".into(),
                });
            }
        }
        syn::visit::visit_expr_call(self, node);
    }
}

/// Back-compat wrapper: bare ids. Used by `ast_tests` (which assert on `label`, unaffected).
pub fn extract_ast(path: &Path, content: &str) -> ExtractedGraph {
    extract_ast_in_module(path, content, "")
}

/// Per-file AST. Definition ids and edge sources are qualified with `module_id`; edge
/// targets are left bare for global resolution in `rebuild`.
pub fn extract_ast_in_module(path: &Path, content: &str, module_id: &str) -> ExtractedGraph {
    extract_ast_in_module_with_wrappers(path, content, module_id, &HashMap::new())
}

/// Like `extract_ast_in_module`, but with a `voxTransport.<method>` → target map so wrapper
/// calls become declared boundary edges. `invoke`/`callTool` boundary crossings are detected
/// from their arg0 string literal regardless of the map.
pub fn extract_ast_in_module_with_wrappers(
    path: &Path,
    content: &str,
    module_id: &str,
    wrappers: &HashMap<String, String>,
) -> ExtractedGraph {
    if path.extension().is_some_and(|ext| ext == "vox") {
        let mut g = crate::ast_vox::extract_vox_ast_in_module(content, module_id);
        let inline = crate::polyglot::extract_inline_sql_and_endpoints(content, module_id);
        g.nodes.extend(inline.nodes);
        g.edges.extend(inline.edges);
        return g;
    }

    if let Some(ext) = path.extension().and_then(|e| e.to_str())
        && matches!(ext, "go" | "sql" | "md" | "mdx")
    {
        return crate::polyglot::extract_polyglot_in_module(ext, content, module_id);
    }

    let mut nodes = Vec::new();
    let mut edges = Vec::new();

    if path.extension().is_some_and(|ext| ext == "rs") {
        if let Ok(file) = syn::parse_file(content) {
            let mut visitor = RustVisitor {
                module_id: module_id.to_string(),
                scope: Vec::new(),
                impl_prefix: None,
                ids: IdAlloc::default(),
                nodes: Vec::new(),
                edges: Vec::new(),
                current_fn: None,
            };
            visitor.visit_file(&file);
            nodes = visitor.nodes;
            edges = visitor.edges;
        }
    } else {
        #[cfg(feature = "tree-sitter-grammars")]
        if let Some(ext) = path.extension().and_then(|e| e.to_str()) {
            crate::ast_ts::extract_ts_ast(
                ext,
                content,
                module_id,
                wrappers,
                BOUNDARY_CALLEES,
                &mut nodes,
                &mut edges,
            );
        }
        #[cfg(not(feature = "tree-sitter-grammars"))]
        let _ = (wrappers, BOUNDARY_CALLEES);
    }

    let inline = crate::polyglot::extract_inline_sql_and_endpoints(content, module_id);
    nodes.extend(inline.nodes);
    edges.extend(inline.edges);

    ExtractedGraph { nodes, edges }
}

/// Locate a symbol definition in file content and return `(start_line, end_line, slice_text)`.
/// Lines are 1-based.
pub fn find_symbol_span_in_file(
    path: &Path,
    content: &str,
    symbol: &str,
) -> Option<(usize, usize, String)> {
    let symbol = symbol.trim();
    if symbol.is_empty() {
        return None;
    }
    let g = extract_ast_in_module(path, content, "");
    let parts: Vec<&str> = symbol
        .split("::")
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .collect();
    let clean_sym = parts.last().copied().unwrap_or(symbol);
    if clean_sym.is_empty() {
        return None;
    }
    let container = if parts.len() >= 2 {
        Some(parts[parts.len() - 2])
    } else {
        None
    };
    let is_upper_container =
        |c: &str| c.starts_with('<') || c.chars().next().is_some_and(|ch| ch.is_ascii_uppercase());
    let has_uppercase_container = container.is_some_and(is_upper_container);

    let slice_from_node = |node: &ExtractedNode| -> Option<(usize, usize, String)> {
        let (s, e) = (node.start_line?, node.end_line?);
        let lines: Vec<&str> = content.lines().collect();
        if s >= 1 && s <= lines.len() {
            let end = e.min(lines.len()).max(s);
            let slice = lines[s - 1..end].join("\n");
            Some((s, end, slice))
        } else {
            None
        }
    };

    // First pass: prefer container-qualified matches when `symbol` contains `::`.
    if symbol.contains("::") {
        let suffix_sym = format!("::{symbol}");
        let last_two = container.map(|c| format!("{c}::{clean_sym}"));
        let suffix_last_two = last_two.as_ref().map(|lt| format!("::{lt}"));
        let trait_impl_prefix = container.map(|c| format!("<{c} as "));
        if let Some(node) = g.nodes.iter().find(|n| {
            let base = n.id.split('#').next().unwrap_or(&n.id);
            base == symbol
                || base.ends_with(&suffix_sym)
                || last_two.as_deref().is_some_and(|lt| base == lt)
                || suffix_last_two
                    .as_deref()
                    .is_some_and(|slt| base.ends_with(slt))
                || trait_impl_prefix.as_deref().is_some_and(|tp| {
                    base.contains(tp) && base.rsplit("::").next() == Some(clean_sym)
                })
        }) && let Some(span) = slice_from_node(node)
        {
            return Some(span);
        }
    }

    let conflicting_nodes = has_uppercase_container
        && g.nodes.iter().any(|n| {
            let base = n.id.split('#').next().unwrap_or(&n.id);
            let leaf_matches = n.label == clean_sym || base.rsplit("::").next() == Some(clean_sym);
            if !leaf_matches {
                return false;
            }
            let n_parts: Vec<&str> = base.split("::").collect();
            if n_parts.len() < 2 {
                return false;
            }
            let node_container = n_parts[n_parts.len() - 2];
            is_upper_container(node_container) && Some(node_container) != container
        });

    // Second pass: bare symbol fallback only when no conflicting uppercase container exists.
    let allow_bare = !symbol.contains("::") || !has_uppercase_container || !conflicting_nodes;
    if allow_bare
        && let Some(node) = g.nodes.iter().find(|n| {
            let base = n.id.split('#').next().unwrap_or(&n.id);
            n.label == clean_sym || base.rsplit("::").next() == Some(clean_sym)
        })
        && let Some(span) = slice_from_node(node)
    {
        return Some(span);
    }

    if has_uppercase_container && conflicting_nodes {
        return None;
    }

    // Fallback: heuristic scan if AST didn't capture or lacked line bounds
    let lines: Vec<&str> = content.lines().collect();
    let needles = [
        format!("fn {clean_sym}"),
        format!("struct {clean_sym}"),
        format!("enum {clean_sym}"),
        format!("trait {clean_sym}"),
        format!("type {clean_sym}"),
        format!("function {clean_sym}"),
        format!("interface {clean_sym}"),
        format!("class {clean_sym}"),
        format!("const {clean_sym}"),
        format!("component {clean_sym}"),
        format!("actor {clean_sym}"),
        format!("workflow {clean_sym}"),
        format!("table {clean_sym}"),
        format!("def {clean_sym}"),
        format!("func {clean_sym}"),
    ];
    for (i, line) in lines.iter().enumerate() {
        let trimmed = line.trim();
        if needles.iter().any(|needle| trimmed.contains(needle)) {
            let start_line = i + 1;
            let mut depth = 0i32;
            let mut opened = false;
            let mut end_idx = i;
            for (j, l) in lines.iter().enumerate().skip(i) {
                for ch in l.chars() {
                    if ch == '{' {
                        depth += 1;
                        opened = true;
                    } else if ch == '}' {
                        depth -= 1;
                    }
                }
                end_idx = j;
                if opened && depth <= 0 {
                    break;
                }
                if !opened && l.trim().ends_with(';') {
                    break;
                }
            }
            let slice = lines[i..=end_idx].join("\n");
            return Some((start_line, end_idx + 1, slice));
        }
    }

    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn compact_tokens_is_stable_and_colon_free() {
        let ty: syn::Type = syn::parse_str("From < std :: vec :: Vec < & 'a str > >").unwrap();
        assert_eq!(compact_tokens(&ty), "From<std.vec.Vec<&'a str>>");
        let dyn_ty: syn::Type = syn::parse_str("Box<dyn Fn(u8) -> u8>").unwrap();
        assert_eq!(compact_tokens(&dyn_ty), "Box<dyn Fn(u8)->u8>");
    }

    #[test]
    fn id_alloc_suffixes_repeats_in_order() {
        let mut ids = IdAlloc::default();
        assert_eq!(ids.alloc("a.rs::f".into()), "a.rs::f");
        assert_eq!(ids.alloc("a.rs::f".into()), "a.rs::f#2");
        assert_eq!(ids.alloc("a.rs::g".into()), "a.rs::g");
        assert_eq!(ids.alloc("a.rs::f".into()), "a.rs::f#3");
    }

    #[test]
    fn extract_ast_keeps_unqualified_ids() {
        let g = extract_ast(Path::new("m.rs"), "struct S; impl S { fn f() {} }");
        let ids: Vec<&str> = g.nodes.iter().map(|n| n.id.as_str()).collect();
        assert_eq!(ids, vec!["S", "S::f"]);
    }

    #[test]
    fn extract_rust_ast_line_spans_signatures_and_docstrings() {
        let mut code = String::new();
        for _ in 0..35 {
            code.push_str("// padding line to verify line numbers past 30\n");
        }
        code.push_str(
            r#"
/// A widget representing an entity.
pub struct Widget {
    pub id: u64,
}

/// Operations on widgets.
pub trait WidgetOps {
    fn run(&self);
}

impl WidgetOps for Widget {
    /// Execute the widget operation.
    pub fn run(&self) {
        let _ = 1;
    }
}

/// Standalone helper function.
pub fn calculate_metric(x: i32) -> i32 {
    x * 2
}
"#,
        );

        let g = extract_ast_in_module(Path::new("widget.rs"), &code, "widget");
        let widget_struct = g.nodes.iter().find(|n| n.label == "Widget").unwrap();
        assert!(widget_struct.start_line.unwrap() > 30);
        assert!(widget_struct.end_line.unwrap() >= widget_struct.start_line.unwrap());
        assert_eq!(
            widget_struct.doc_summary.as_deref(),
            Some("A widget representing an entity.")
        );
        assert!(
            widget_struct
                .signature
                .as_deref()
                .unwrap()
                .contains("struct Widget")
        );

        let run_fn = g
            .nodes
            .iter()
            .find(|n| n.id == "widget::<Widget as WidgetOps>::run" && n.kind == "method")
            .unwrap();
        assert!(run_fn.start_line.unwrap() > 40);
        assert_eq!(
            run_fn.doc_summary.as_deref(),
            Some("Execute the widget operation.")
        );
        assert!(run_fn.signature.as_deref().unwrap().contains("fn run"));

        let calc_fn = g
            .nodes
            .iter()
            .find(|n| n.label == "calculate_metric")
            .unwrap();
        assert!(calc_fn.start_line.unwrap() > 50);
        assert_eq!(
            calc_fn.doc_summary.as_deref(),
            Some("Standalone helper function.")
        );

        let span = find_symbol_span_in_file(Path::new("widget.rs"), &code, "calculate_metric")
            .expect("find_symbol_span_in_file should find calculate_metric");
        assert_eq!(span.0, calc_fn.start_line.unwrap());
        assert_eq!(span.1, calc_fn.end_line.unwrap());
        assert!(span.2.contains("pub fn calculate_metric"));
    }

    #[test]
    fn find_symbol_span_prefers_container_qualified_impl_method_over_earlier_bare_method() {
        let code = r#"
pub struct Alpha;

impl Alpha {
    pub fn validate(&self) -> u32 {
        101
    }
}

pub struct Beta;

impl Beta {
    pub fn validate(&self) -> u32 {
        202
    }
}
"#;
        let path = Path::new("validators.rs");
        let beta_span = find_symbol_span_in_file(path, code, "Beta::validate")
            .expect("Beta::validate must resolve to Beta's impl method");
        assert!(
            beta_span.2.contains("202"),
            "expected Beta::validate body, got: {}",
            beta_span.2
        );
        assert!(
            !beta_span.2.contains("101"),
            "Beta::validate must not match Alpha's earlier validate method"
        );

        let pkg_beta_span = find_symbol_span_in_file(path, code, "vox_pkg::Beta::validate")
            .expect("vox_pkg::Beta::validate must resolve to Beta's impl method");
        assert_eq!(pkg_beta_span, beta_span);

        assert!(
            find_symbol_span_in_file(path, code, "Missing::validate").is_none(),
            "Missing::validate must not fall back to Alpha::validate"
        );
    }

    #[cfg(feature = "tree-sitter-grammars")]
    #[test]
    fn extract_ts_python_ast_spans_and_docstrings() {
        let ts_code = r#"
/**
 * User account representation.
 */
export interface UserAccount {
    id: string;
    email: string;
}

/**
 * Service function to fetch user.
 */
export function fetchUser(id: string): UserAccount {
    return { id, email: "a@b.com" };
}

/**
 * Functional component renderer.
 */
export const UserView = (props: { id: string }) => {
    return null;
};
"#;
        let g = extract_ast_in_module(Path::new("user.ts"), ts_code, "user");
        let iface = g.nodes.iter().find(|n| n.label == "UserAccount").unwrap();
        assert_eq!(iface.kind, "trait");
        assert_eq!(iface.start_line, Some(5));
        assert!(iface.end_line.unwrap() >= 8);
        assert_eq!(
            iface.doc_summary.as_deref(),
            Some("User account representation.")
        );

        let fn_node = g.nodes.iter().find(|n| n.label == "fetchUser").unwrap();
        assert_eq!(fn_node.kind, "fn");
        assert_eq!(fn_node.start_line, Some(13));
        assert_eq!(
            fn_node.doc_summary.as_deref(),
            Some("Service function to fetch user.")
        );

        let comp_node = g.nodes.iter().find(|n| n.label == "UserView").unwrap();
        assert_eq!(comp_node.start_line, Some(20));

        let span = find_symbol_span_in_file(Path::new("user.ts"), ts_code, "fetchUser").unwrap();
        assert_eq!(span.0, 13);
        assert!(span.2.contains("export function fetchUser"));

        let py_code = r#"
class DataEngine:
    """Core processor for telemetry."""
    def process(self, batch):
        """Process incoming batch."""
        return len(batch)
"#;
        let g_py = extract_ast_in_module(Path::new("engine.py"), py_code, "engine");
        let cls_node = g_py.nodes.iter().find(|n| n.label == "DataEngine").unwrap();
        assert_eq!(cls_node.kind, "struct");
        assert_eq!(cls_node.start_line, Some(2));
        assert_eq!(
            cls_node.doc_summary.as_deref(),
            Some("Core processor for telemetry.")
        );

        let method_node = g_py.nodes.iter().find(|n| n.label == "process").unwrap();
        assert_eq!(method_node.kind, "method");
        assert_eq!(method_node.start_line, Some(4));
        assert_eq!(
            method_node.doc_summary.as_deref(),
            Some("Process incoming batch.")
        );
    }
}
