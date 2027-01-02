//! Phase 781 — External component box & touch-target contract validator (`@vuv_audited`).
//!
//! Checks [`super::InteropNode`] (`extern component`) box metadata (`intrinsic_min_w`,
//! `intrinsic_min_h`, `@vuv_audited`) and their DOM usage sites. When an extern component is
//! interactive or placed inside an interactive role and declares an intrinsic box dimension below
//! the `44px` minimum hit area without `@vuv_audited`, emits an advisory warning diagnostic
//! (`web_ir_validate.interop.touch_target_small`).

use std::collections::{HashMap, HashSet};

use super::{DomNode, DomNodeId, InteropNode, SourceSpanId, WebIrDiagnostic, WebIrModule};

/// Canonical advisory diagnostic code for sub-44px unaudited interactive extern components.
pub const INTEROP_TOUCH_TARGET_SMALL_CODE: &str = "web_ir_validate.interop.touch_target_small";

const TOUCH_TARGET_MIN_PX: f32 = 44.0;

#[derive(Debug, Clone, Default)]
struct ExternBoxMeta {
    min_w_px: Option<f32>,
    min_h_px: Option<f32>,
    audited: bool,
    self_interactive: bool,
    span: Option<SourceSpanId>,
}

fn clean_val(raw: &str) -> &str {
    raw.trim().trim_matches('"').trim_matches('\'')
}

/// Parse an extern box dimension (`"24"`, `"24px"`, `"24pt"`, `"2rem"`, `"1.5em"`) into CSS pixels.
///
/// Ignores TypeScript type names (`"number"`, `"string"`, `"never"`) stored on lowered `InteropNode`
/// param signature pairs so type-only declarations never false-positive as numeric sizes.
fn parse_box_dim_px(raw: &str) -> Option<f32> {
    let s = clean_val(raw).trim();
    if s.is_empty() {
        return None;
    }
    let parsed = if let Some(px) = s.strip_suffix("px") {
        px.trim().parse::<f32>().ok()
    } else if let Some(pt) = s.strip_suffix("pt") {
        pt.trim().parse::<f32>().ok()
    } else if let Some(rem) = s.strip_suffix("rem") {
        rem.trim().parse::<f32>().ok().map(|v| v * 16.0)
    } else if let Some(em) = s.strip_suffix("em") {
        em.trim().parse::<f32>().ok().map(|v| v * 16.0)
    } else {
        s.parse::<f32>().ok()
    };
    parsed.filter(|v| v.is_finite() && *v >= 0.0)
}

fn is_truthy_audit_flag(raw: &str) -> bool {
    let v = clean_val(raw).trim();
    v.is_empty()
        || v.eq_ignore_ascii_case("true")
        || v == "1"
        || v.eq_ignore_ascii_case("yes")
        || v.eq_ignore_ascii_case("audited")
        || v == "@vuv_audited"
}

fn is_audit_key(key: &str) -> bool {
    matches!(
        key,
        "@vuv_audited" | "vuv_audited" | "vuvAudited" | "data-vuv-audited" | "data-vox-vuv-audited"
    )
}

fn is_min_w_key(key: &str) -> bool {
    matches!(
        key,
        "intrinsic_min_w"
            | "intrinsicMinW"
            | "data-intrinsic-min-w"
            | "data-vox-intrinsic-min-w"
            | "min_w"
            | "minWidth"
            | "data-vox-min-w"
            | "w"
            | "width"
            | "data-vox-w"
    )
}

fn is_min_h_key(key: &str) -> bool {
    matches!(
        key,
        "intrinsic_min_h"
            | "intrinsicMinH"
            | "data-intrinsic-min-h"
            | "data-vox-intrinsic-min-h"
            | "min_h"
            | "minHeight"
            | "data-vox-min-h"
            | "h"
            | "height"
            | "data-vox-h"
    )
}

fn is_interactive_aria_role(role: &str) -> bool {
    matches!(
        clean_val(role).to_ascii_lowercase().as_str(),
        "button"
            | "link"
            | "menuitem"
            | "menuitemcheckbox"
            | "menuitemradio"
            | "tab"
            | "switch"
            | "checkbox"
            | "radio"
            | "option"
            | "slider"
            | "combobox"
            | "spinbutton"
            | "treeitem"
            | "searchbox"
            | "textbox"
    )
}

fn is_interactive_prop_or_attr(key: &str, val: &str) -> bool {
    if key.eq_ignore_ascii_case("role") {
        return is_interactive_aria_role(val);
    }
    if key.eq_ignore_ascii_case("interactive") || key == "data-vox-has-binding" {
        return clean_val(val).eq_ignore_ascii_case("true") || clean_val(val) == "1";
    }
    key.starts_with("on_")
        || key.starts_with("on:")
        || matches!(
            key,
            "onClick"
                | "onPress"
                | "onChange"
                | "onInput"
                | "onSubmit"
                | "onSelect"
                | "onCheckedChange"
                | "onValueChange"
                | "onKeyDown"
                | "onKeyUp"
        )
}

fn is_interactive_dom_element(tag: &str, attrs: &[(String, String)]) -> bool {
    let lower_tag = tag.to_ascii_lowercase();
    if matches!(
        lower_tag.as_str(),
        "button" | "summary" | "input" | "select" | "textarea"
    ) {
        return true;
    }
    if lower_tag == "a"
        && attrs
            .iter()
            .any(|(k, _)| k.eq_ignore_ascii_case("href") || k.eq_ignore_ascii_case("to"))
    {
        return true;
    }
    if let Some((_, prim)) = attrs.iter().find(|(k, _)| k == "data-vox-primitive")
        && matches!(
            clean_val(prim),
            "button"
                | "link"
                | "tab"
                | "switch"
                | "slider"
                | "rotary_knob"
                | "combobox"
                | "input"
                | "select"
                | "textarea"
        )
    {
        return true;
    }
    attrs.iter().any(|(k, v)| is_interactive_prop_or_attr(k, v))
}

fn extract_meta_from_pairs(
    pairs: &[(String, String)],
    span: Option<SourceSpanId>,
) -> ExternBoxMeta {
    let mut meta = ExternBoxMeta {
        span,
        ..Default::default()
    };
    for (k, v) in pairs {
        let key = k.trim();
        if is_audit_key(key) && is_truthy_audit_flag(v) {
            meta.audited = true;
        }
        if is_min_w_key(key)
            && let Some(px) = parse_box_dim_px(v)
        {
            meta.min_w_px = Some(px);
        }
        if is_min_h_key(key)
            && let Some(px) = parse_box_dim_px(v)
        {
            meta.min_h_px = Some(px);
        }
        if is_interactive_prop_or_attr(key, v) {
            meta.self_interactive = true;
        }
    }
    meta
}

fn format_sub_floor_dims(min_w: Option<f32>, min_h: Option<f32>) -> Option<String> {
    let w_small = min_w.filter(|w| *w < TOUCH_TARGET_MIN_PX);
    let h_small = min_h.filter(|h| *h < TOUCH_TARGET_MIN_PX);
    match (w_small, h_small) {
        (Some(w), Some(h)) => Some(format!(
            "intrinsic_min_w={w:.0}px, intrinsic_min_h={h:.0}px"
        )),
        (Some(w), None) => Some(format!("intrinsic_min_w={w:.0}px")),
        (None, Some(h)) => Some(format!("intrinsic_min_h={h:.0}px")),
        (None, None) => None,
    }
}

fn build_small_target_diagnostic(
    component: &str,
    dims_desc: &str,
    span: Option<SourceSpanId>,
) -> WebIrDiagnostic {
    WebIrDiagnostic {
        code: INTEROP_TOUCH_TARGET_SMALL_CODE.to_string(),
        message: format!(
            "warning: extern component `{component}` inside interactive role declares touch target ({dims_desc}) below {TOUCH_TARGET_MIN_PX:.0}px minimum — widen `intrinsic_min_w`/`intrinsic_min_h` to >= {TOUCH_TARGET_MIN_PX:.0}px or mark `@vuv_audited`"
        ),
        span,
        category: Some("interop".to_string()),
    }
}

fn has_explicit_extern_box_attrs(attrs: &[(String, String)]) -> bool {
    attrs.iter().any(|(k, _)| {
        matches!(
            k.as_str(),
            "intrinsic_min_w"
                | "intrinsicMinW"
                | "data-intrinsic-min-w"
                | "data-vox-intrinsic-min-w"
                | "intrinsic_min_h"
                | "intrinsicMinH"
                | "data-intrinsic-min-h"
                | "data-vox-intrinsic-min-h"
                | "data-vox-extern"
        ) || is_audit_key(k)
    })
}

fn is_extern_dom_element(
    tag: &str,
    attrs: &[(String, String)],
    extern_map: &HashMap<&str, ExternBoxMeta>,
) -> bool {
    extern_map.contains_key(tag)
        || has_explicit_extern_box_attrs(attrs)
        || (tag.chars().next().is_some_and(|c| c.is_ascii_uppercase())
            && !attrs.iter().any(|(k, _)| k == "data-vox-primitive"))
}

struct WalkCtx<'a> {
    module: &'a WebIrModule,
    extern_map: &'a HashMap<&'a str, ExternBoxMeta>,
    visited: HashSet<DomNodeId>,
    seen_components_in_dom: HashSet<String>,
    out: Vec<WebIrDiagnostic>,
}

impl<'a> WalkCtx<'a> {
    fn walk_node(&mut self, id: DomNodeId, ancestor_interactive: bool, ancestor_audited: bool) {
        if !self.visited.insert(id) {
            return;
        }
        let Some(node) = self.module.dom_nodes.get(id.0 as usize) else {
            return;
        };
        match node {
            DomNode::Element {
                tag,
                attrs,
                children,
                span,
                ..
            } => {
                let elem_meta = extract_meta_from_pairs(attrs, *span);
                let elem_interactive = is_interactive_dom_element(tag, attrs);
                let _ = ancestor_audited;
                let audited_here = elem_meta.audited;

                if is_extern_dom_element(tag, attrs, self.extern_map) {
                    self.seen_components_in_dom.insert(tag.clone());
                    let base = self.extern_map.get(tag.as_str());
                    let min_w = elem_meta.min_w_px.or_else(|| base.and_then(|b| b.min_w_px));
                    let min_h = elem_meta.min_h_px.or_else(|| base.and_then(|b| b.min_h_px));
                    let is_audited = audited_here || base.is_some_and(|b| b.audited);
                    let in_interactive = ancestor_interactive
                        || elem_interactive
                        || elem_meta.self_interactive
                        || base.is_some_and(|b| b.self_interactive);
                    let diag_span = span.or_else(|| base.and_then(|b| b.span));

                    if in_interactive
                        && !is_audited
                        && let Some(dims_desc) = format_sub_floor_dims(min_w, min_h)
                    {
                        self.out
                            .push(build_small_target_diagnostic(tag, &dims_desc, diag_span));
                    }
                }

                let next_interactive = ancestor_interactive || elem_interactive;
                for child in children {
                    self.walk_node(*child, next_interactive, audited_here);
                }
            }
            DomNode::Fragment { children, .. } => {
                for child in children {
                    self.walk_node(*child, ancestor_interactive, ancestor_audited);
                }
            }
            DomNode::Conditional {
                then_children,
                else_children,
                ..
            } => {
                for child in then_children.iter().chain(else_children.iter()) {
                    self.walk_node(*child, ancestor_interactive, ancestor_audited);
                }
            }
            DomNode::Loop { body, .. } => {
                for child in body {
                    self.walk_node(*child, ancestor_interactive, ancestor_audited);
                }
            }
            DomNode::Text { .. } | DomNode::Slot { .. } | DomNode::Expr { .. } => {}
        }
    }
}

/// Validate [`InteropNode`] and extern component box/touch-target metadata across `module`.
#[must_use]
pub fn validate_extern_component_contracts(module: &WebIrModule) -> Vec<WebIrDiagnostic> {
    let mut extern_map: HashMap<&str, ExternBoxMeta> = HashMap::new();
    let mut ordered_react_refs: Vec<(&str, ExternBoxMeta)> = Vec::new();

    for node in &module.interop_nodes {
        if let InteropNode::ReactComponentRef {
            component,
            props,
            span,
            ..
        } = node
            && !component.is_empty()
        {
            let meta = extract_meta_from_pairs(props, *span);
            extern_map.insert(component.as_str(), meta.clone());
            ordered_react_refs.push((component.as_str(), meta));
        }
    }

    let mut ctx = WalkCtx {
        module,
        extern_map: &extern_map,
        visited: HashSet::new(),
        seen_components_in_dom: HashSet::new(),
        out: Vec::new(),
    };

    for (_, root_id) in &module.view_roots {
        ctx.walk_node(*root_id, false, false);
    }

    // Also inspect any standalone DOM nodes not linked from `view_roots` (isolated unit fixtures).
    for idx in 0..module.dom_nodes.len() {
        let id = DomNodeId(idx as u32);
        if !ctx.visited.contains(&id) {
            ctx.walk_node(id, false, false);
        }
    }

    // Check standalone `InteropNode::ReactComponentRef` contracts that have no DOM call site yet.
    for (component, meta) in ordered_react_refs {
        if ctx.seen_components_in_dom.contains(component) {
            continue;
        }
        if meta.self_interactive
            && !meta.audited
            && let Some(dims_desc) = format_sub_floor_dims(meta.min_w_px, meta.min_h_px)
        {
            ctx.out.push(build_small_target_diagnostic(
                component, &dims_desc, meta.span,
            ));
        }
    }

    ctx.out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::web_ir::WebIrDiagnosticSeverity;

    #[test]
    fn flags_unaudited_sub_44_interactive_interop_component_with_warning_severity() {
        let mut module = WebIrModule::default();
        module.interop_nodes.push(InteropNode::ReactComponentRef {
            component: "MiniChip".to_string(),
            import_source: "./MiniChip.tsx".to_string(),
            props: vec![
                ("role".to_string(), "button".to_string()),
                ("intrinsic_min_w".to_string(), "32px".to_string()),
                ("intrinsic_min_h".to_string(), "24px".to_string()),
            ],
            span: None,
        });

        let diags = validate_extern_component_contracts(&module);
        assert_eq!(diags.len(), 1, "expected 1 diagnostic, got: {diags:#?}");
        assert_eq!(diags[0].code, INTEROP_TOUCH_TARGET_SMALL_CODE);
        assert_eq!(diags[0].category.as_deref(), Some("interop"));
        assert_eq!(diags[0].severity(), WebIrDiagnosticSeverity::Warning);
        assert!(diags[0].message.contains("MiniChip"));
        assert!(diags[0].message.contains("intrinsic_min_w=32px"));
        assert!(diags[0].message.contains("intrinsic_min_h=24px"));
    }

    #[test]
    fn vuv_audited_waives_sub_44_interactive_extern_component() {
        let mut module = WebIrModule::default();
        module.interop_nodes.push(InteropNode::ReactComponentRef {
            component: "RomanBrassGauge".to_string(),
            import_source: "../../components/ui/RomanTooltip".to_string(),
            props: vec![
                ("onClick".to_string(), "() => void".to_string()),
                ("intrinsic_min_w".to_string(), "88px".to_string()),
                ("intrinsic_min_h".to_string(), "24px".to_string()),
                ("@vuv_audited".to_string(), "true".to_string()),
            ],
            span: None,
        });

        let diags = validate_extern_component_contracts(&module);
        assert!(
            diags.is_empty(),
            "@vuv_audited extern component must not emit touch_target_small: {diags:#?}"
        );
    }

    #[test]
    fn flags_extern_component_inside_interactive_ancestor_role_unless_audited() {
        let mut unaudited = WebIrModule::default();
        unaudited
            .interop_nodes
            .push(InteropNode::ReactComponentRef {
                component: "IconGlyph".to_string(),
                import_source: "lucide-react".to_string(),
                props: vec![("name".to_string(), "string".to_string())],
                span: None,
            });
        unaudited.dom_nodes.push(DomNode::Element {
            id: DomNodeId(0),
            tag: "div".to_string(),
            attrs: vec![("role".to_string(), "\"button\"".to_string())],
            children: vec![DomNodeId(1)],
            span: None,
        });
        unaudited.dom_nodes.push(DomNode::Element {
            id: DomNodeId(1),
            tag: "IconGlyph".to_string(),
            attrs: vec![
                ("intrinsic_min_w".to_string(), "20".to_string()),
                ("intrinsic_min_h".to_string(), "20".to_string()),
            ],
            children: vec![],
            span: None,
        });
        unaudited
            .view_roots
            .push(("Toolbar".to_string(), DomNodeId(0)));

        let diags = validate_extern_component_contracts(&unaudited);
        assert_eq!(diags.len(), 1, "expected 1 diagnostic, got: {diags:#?}");
        assert_eq!(diags[0].code, INTEROP_TOUCH_TARGET_SMALL_CODE);

        // Marking `vuv_audited="true"` at the call site suppresses the diagnostic.
        let mut audited = unaudited.clone();
        if let DomNode::Element { attrs, .. } = &mut audited.dom_nodes[1] {
            attrs.push(("vuv_audited".to_string(), "\"true\"".to_string()));
        }
        assert!(validate_extern_component_contracts(&audited).is_empty());
    }

    #[test]
    fn passes_44px_interactive_and_sub_44_passive_or_unspecified_extern_components() {
        let mut module = WebIrModule::default();
        // 1. 44x44 interactive extern component -> passes
        module.interop_nodes.push(InteropNode::ReactComponentRef {
            component: "PrimaryCta".to_string(),
            import_source: "./PrimaryCta.tsx".to_string(),
            props: vec![
                ("onClick".to_string(), "() => void".to_string()),
                ("intrinsic_min_w".to_string(), "44px".to_string()),
                ("intrinsic_min_h".to_string(), "44px".to_string()),
            ],
            span: None,
        });
        // 2. Passive non-interactive sparkline with 20px height -> passes
        module.interop_nodes.push(InteropNode::ReactComponentRef {
            component: "InlineSparkline".to_string(),
            import_source: "./InlineSparkline.tsx".to_string(),
            props: vec![
                ("intrinsic_min_w".to_string(), "120px".to_string()),
                ("intrinsic_min_h".to_string(), "20px".to_string()),
            ],
            span: None,
        });
        // 3. Unannotated extern component with TS type names in `props` -> passes
        module.interop_nodes.push(InteropNode::ReactComponentRef {
            component: "Dialog".to_string(),
            import_source: "@radix-ui/react-dialog".to_string(),
            props: vec![
                ("open".to_string(), "boolean".to_string()),
                (
                    "onOpenChange".to_string(),
                    "(open: boolean) => void".to_string(),
                ),
            ],
            span: None,
        });

        let diags = validate_extern_component_contracts(&module);
        assert!(
            diags.is_empty(),
            "44px interactive, passive non-interactive, and unspecified extern components must pass: {diags:#?}"
        );
    }
}
