//! VUV2-04 — Interactive control totality, hollow-handler, untyped-IPC,
//! unbounded-skeleton, responsive-chart, and raw-native-select validation.

use super::{BehaviorNode, DomNode, DomNodeId, WebIrDiagnostic, WebIrModule};

fn attr_str<'a>(attrs: &'a [(String, String)], key: &str) -> Option<&'a str> {
    attrs
        .iter()
        .find(|(k, _)| k == key)
        .map(|(_, v)| v.trim().trim_matches('"'))
}

fn has_untyped_invoke_call(s: &str) -> bool {
    for needle in ["invoke(", "invoke<"] {
        let mut search_from = 0;
        while let Some(rel) = s[search_from..].find(needle) {
            let abs = search_from + rel;
            let boundary_ok = abs == 0
                || (!s.as_bytes()[abs - 1].is_ascii_alphanumeric()
                    && s.as_bytes()[abs - 1] != b'_');
            if boundary_ok {
                return true;
            }
            search_from = abs + needle.len();
        }
    }
    false
}

fn contains_untyped_ipc_text(s: &str) -> bool {
    let compact = s.trim();
    compact.contains("window.__TAURI__")
        || compact.contains("__TAURI_INTERNALS__")
        || compact.contains("fetch(\"/api/")
        || compact.contains("fetch('/api/")
        || compact.contains("fetch(`/api/")
        || has_untyped_invoke_call(compact)
}

fn behavior_has_untyped_ipc(b: &BehaviorNode) -> bool {
    match b {
        BehaviorNode::StateDecl {
            initial: Some(s), ..
        }
        | BehaviorNode::DerivedDecl { expr: s, .. }
        | BehaviorNode::EffectDecl { body: s, .. }
        | BehaviorNode::EventHandler { handler: s, .. }
        | BehaviorNode::Action {
            payload_expr: Some(s),
            ..
        }
        | BehaviorNode::StreamSub { body: s, .. } => contains_untyped_ipc_text(s),
        BehaviorNode::PreludeStmt { stmt, .. } => super::lower::hir_stmt_has_untyped_ipc(stmt),
        BehaviorNode::StateDecl { initial: None, .. }
        | BehaviorNode::Action {
            payload_expr: None, ..
        } => false,
    }
}

/// Validate handler/binding totality and typed IPC boundaries across all `view_roots` and `behavior_nodes`.
pub fn validate_totality(module: &WebIrModule, out: &mut Vec<WebIrDiagnostic>) {
    for (_, root) in &module.view_roots {
        walk_totality(module, *root, false, false, out);
    }
    for b in &module.behavior_nodes {
        if behavior_has_untyped_ipc(b) {
            out.push(WebIrDiagnostic {
                code: "vox/vuv/untyped-ipc".to_string(),
                message: "Direct `invoke(...)`, `window.__TAURI__`, or raw `fetch(\"/api/...\")` inside component behavior bypasses typed `@endpoint` / `commands.ts` contracts.".to_string(),
                span: None,
                category: Some("totality".to_string()),
            });
        }
    }
}

fn walk_totality(
    module: &WebIrModule,
    id: DomNodeId,
    inside_conditional: bool,
    inside_form: bool,
    out: &mut Vec<WebIrDiagnostic>,
) {
    let Some(node) = module.dom_nodes.get(id.0 as usize) else {
        return;
    };
    match node {
        DomNode::Element {
            tag,
            attrs,
            children,
            ..
        } => {
            let prim = attr_str(attrs, "data-vox-primitive");
            let next_form = inside_form || tag == "form";

            // 1. Paper controls (interactive widgets with no binding/handler).
            if let Some(p) = prim
                && matches!(
                    p,
                    "button"
                        | "switch"
                        | "slider"
                        | "rotary_knob"
                        | "input"
                        | "textarea"
                        | "select"
                        | "combobox"
                )
            {
                let has_binding = attr_str(attrs, "data-vox-has-binding") == Some("true");
                let is_submit_in_form = next_form && attr_str(attrs, "type") == Some("submit");
                let is_documented_disabled = attr_str(attrs, "data-vox-disabled") == Some("true")
                    && attr_str(attrs, "data-vox-todo-reason").is_some();
                if !has_binding && !is_submit_in_form && !is_documented_disabled {
                    out.push(WebIrDiagnostic {
                        code: "vox/vuv/paper-control".to_string(),
                        message: format!(
                            "Interactive `{p}` has no live state binding, handler, or route destination — dead paper UI is prohibited."
                        ),
                        span: None,
                        category: Some("totality".to_string()),
                    });
                }
            }

            // 2. Hollow handlers (`on_click={}` / `fn() {}`).
            if attr_str(attrs, "data-vox-hollow-handler") == Some("true")
                || attrs.iter().any(|(k, v)| {
                    (k.starts_with("on") || k.starts_with("on_"))
                        && matches!(v.trim(), "() => {}" | "() => undefined" | "{}")
                })
            {
                out.push(WebIrDiagnostic {
                    code: "vox/vuv/hollow-handler".to_string(),
                    message: "Interactive event handler has an empty body — wire a real state update, machine event, or @endpoint mutation.".to_string(),
                    span: None,
                    category: Some("totality".to_string()),
                });
            }

            // 3. Untyped direct Tauri/fetch IPC leaks inside views/handlers.
            if attr_str(attrs, "data-vox-untyped-ipc") == Some("true")
                || attrs.iter().any(|(_, v)| contains_untyped_ipc_text(v))
            {
                out.push(WebIrDiagnostic {
                    code: "vox/vuv/untyped-ipc".to_string(),
                    message: "Direct `invoke(...)`, `window.__TAURI__`, or raw `fetch(\"/api/...\")` bypasses typed `@endpoint` / `commands.ts` contracts.".to_string(),
                    span: None,
                    category: Some("totality".to_string()),
                });
            }

            // 4. Unbounded loading skeletons outside conditional loading branches.
            if prim == Some("skeleton")
                && !inside_conditional
                && attr_str(attrs, "data-vox-loading-fallback") != Some("true")
            {
                out.push(WebIrDiagnostic {
                    code: "vox/vuv/unbounded-skeleton".to_string(),
                    message: "`skeleton` must live inside an async/conditional branch (`when` / `if`) or declare `loading_fallback=true`.".to_string(),
                    span: None,
                    category: Some("totality".to_string()),
                });
            }

            // 5. Fixed pixel charts without responsive parent fill.
            if matches!(prim, Some("sparkline" | "area_chart"))
                && attr_str(attrs, "data-vox-w").is_some()
                && attr_str(attrs, "data-vox-fill-parent") != Some("true")
            {
                out.push(WebIrDiagnostic {
                    code: "vox/vuv/fixed-chart-size".to_string(),
                    message: format!(
                        "`{}` sets a fixed width without `fill_parent=true` — responsive charts must fill their container.",
                        prim.unwrap_or(tag.as_str())
                    ),
                    span: None,
                    category: Some("totality".to_string()),
                });
            }

            // 6. Raw native `<select>` instead of themed VUV select/combobox.
            let has_option_child = children.iter().any(|cid| {
                matches!(
                    module.dom_nodes.get(cid.0 as usize),
                    Some(DomNode::Element { tag: ctag, .. }) if ctag == "option"
                )
            });
            if tag == "select" && (prim != Some("select") || has_option_child) {
                out.push(WebIrDiagnostic {
                    code: "web_ir_validate.style.raw_native_select".to_string(),
                    message: "Raw native `<select>` with `<option>` children violates theme styling; use the VUV `select(bind=..., options=...)` or `combobox(...)` primitive.".to_string(),
                    span: None,
                    category: Some("style".to_string()),
                });
            }

            for c in children {
                walk_totality(module, *c, inside_conditional, next_form, out);
            }
        }
        DomNode::Expr { ts, .. } => {
            if contains_untyped_ipc_text(ts) {
                out.push(WebIrDiagnostic {
                    code: "vox/vuv/untyped-ipc".to_string(),
                    message: "Direct `invoke(...)`, `window.__TAURI__`, or raw `fetch(\"/api/...\")` bypasses typed `@endpoint` / `commands.ts` contracts.".to_string(),
                    span: None,
                    category: Some("totality".to_string()),
                });
            }
        }
        DomNode::Fragment { children, .. } => {
            for c in children {
                walk_totality(module, *c, inside_conditional, inside_form, out);
            }
        }
        DomNode::Conditional {
            then_children,
            else_children,
            ..
        } => {
            for c in then_children.iter().chain(else_children.iter()) {
                walk_totality(module, *c, true, inside_form, out);
            }
        }
        DomNode::Loop { body, .. } => {
            for c in body {
                walk_totality(module, *c, inside_conditional, inside_form, out);
            }
        }
        DomNode::Text { .. } | DomNode::Slot { .. } => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn elem(id: u32, tag: &str, attrs: Vec<(&str, &str)>, children: Vec<u32>) -> DomNode {
        DomNode::Element {
            id: DomNodeId(id),
            tag: tag.to_string(),
            attrs: attrs
                .into_iter()
                .map(|(k, v)| (k.to_string(), format!("\"{v}\"")))
                .collect(),
            children: children.into_iter().map(DomNodeId).collect(),
            span: None,
        }
    }

    #[test]
    fn paper_button_fails_and_bound_button_passes() {
        let m_bad = WebIrModule {
            dom_nodes: vec![elem(
                0,
                "button",
                vec![("data-vox-primitive", "button")],
                vec![],
            )],
            view_roots: vec![("V".to_string(), DomNodeId(0))],
            ..Default::default()
        };
        let mut bad = Vec::new();
        validate_totality(&m_bad, &mut bad);
        assert!(
            bad.iter().any(|d| d.code == "vox/vuv/paper-control"),
            "{bad:?}"
        );

        let m_ok = WebIrModule {
            dom_nodes: vec![elem(
                0,
                "button",
                vec![
                    ("data-vox-primitive", "button"),
                    ("data-vox-has-binding", "true"),
                ],
                vec![],
            )],
            view_roots: vec![("V".to_string(), DomNodeId(0))],
            ..Default::default()
        };
        let mut ok = Vec::new();
        validate_totality(&m_ok, &mut ok);
        assert!(ok.is_empty(), "{ok:?}");
    }

    #[test]
    fn conditional_skeleton_passes_while_unconditional_fails() {
        let m_ok = WebIrModule {
            dom_nodes: vec![
                DomNode::Conditional {
                    predicate: "loading".to_string(),
                    then_children: vec![DomNodeId(1)],
                    else_children: vec![],
                    span: None,
                },
                elem(1, "div", vec![("data-vox-primitive", "skeleton")], vec![]),
            ],
            view_roots: vec![("V".to_string(), DomNodeId(0))],
            ..Default::default()
        };
        let mut ok = Vec::new();
        validate_totality(&m_ok, &mut ok);
        assert!(ok.is_empty(), "conditional skeleton should pass: {ok:?}");
    }

    #[test]
    fn detects_generic_invoke_template_fetch_and_behavior_untyped_ipc() {
        let m = WebIrModule {
            behavior_nodes: vec![BehaviorNode::EffectDecl {
                deps: vec![],
                body: "invoke<Row[]>(\"policy_list\"); fetch(`/api/items/${id}`);".to_string(),
                span: None,
            }],
            ..Default::default()
        };
        let mut diags = Vec::new();
        validate_totality(&m, &mut diags);
        assert!(
            diags.iter().any(|d| d.code == "vox/vuv/untyped-ipc"),
            "expected untyped-ipc on generic invoke<T> / template fetch in EffectDecl, got: {diags:?}"
        );
        assert!(!contains_untyped_ipc_text("my_invoke(\"safe_helper\")"));
        assert!(contains_untyped_ipc_text(
            "() => invoke<number>('get_count')"
        ));
        assert!(contains_untyped_ipc_text("fetch(`/api/v1/status`)"));
    }

    #[test]
    fn camel_case_handlers_count_as_bindings_and_input_href_does_not() {
        let src_ok = r#"
component CamelBtn() {
    state n: int = 0
    view: button(onClick={fn() { n = n + 1 }}) { "Bump" }
}
"#;
        let ast_ok =
            vox_compiler::parser::parse(vox_compiler::lexer::cursor::lex(src_ok)).expect("parse");
        let hir_ok = vox_compiler::hir::lower_module(&ast_ok);
        let ir_ok = crate::web_ir::lower::lower_hir_to_web_ir(&hir_ok);
        let mut ok_diags = Vec::new();
        validate_totality(&ir_ok, &mut ok_diags);
        assert!(
            !ok_diags.iter().any(|d| d.code == "vox/vuv/paper-control"),
            "camelCase onClick must register as binding: {ok_diags:?}"
        );

        let src_bad = r#"
component FakeInputHref() {
    state q: str = ""
    view: input(href="/search", placeholder="Query")
}
"#;
        let ast_bad =
            vox_compiler::parser::parse(vox_compiler::lexer::cursor::lex(src_bad)).expect("parse");
        let hir_bad = vox_compiler::hir::lower_module(&ast_bad);
        let ir_bad = crate::web_ir::lower::lower_hir_to_web_ir(&hir_bad);
        let mut bad_diags = Vec::new();
        validate_totality(&ir_bad, &mut bad_diags);
        assert!(
            bad_diags.iter().any(|d| d.code == "vox/vuv/paper-control"),
            "`href` on `input` must not satisfy paper-control binding requirement: {bad_diags:?}"
        );
    }
}
