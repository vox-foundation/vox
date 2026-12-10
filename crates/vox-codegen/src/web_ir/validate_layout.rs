//! VUV2-03 — Static intrinsic box-layout & mobile touch-target solver.
//!
//! Catches desktop compact-viewport (`900x600`) and mobile (`375x812`) overflow,
//! unprioritized toolbar/status-bar wrapping, and sub-`44pt` touch targets before emit.

use super::{DomNode, DomNodeId, WebIrDiagnostic, WebIrModule};

const DESKTOP_MIN_VIEWPORT_PX: f32 = 900.0;
const MOBILE_MIN_VIEWPORT_PX: f32 = 375.0;
const TOOLBAR_WRAP_BUDGET_PX: f32 = 640.0;
const TOUCH_TARGET_MIN_PX: f32 = 44.0;

/// Parse a width/height dimension string (`"520px"`, `"33pt"`, `"2rem"`, or Tailwind spacing `"64"` → `256px`).
fn parse_dim_px(raw: &str) -> Option<f32> {
    let s = raw.trim().trim_matches('"');
    let parsed = if let Some(px) = s.strip_suffix("px") {
        px.trim().parse::<f32>().ok()
    } else if let Some(rem) = s.strip_suffix("rem") {
        rem.trim().parse::<f32>().ok().map(|v| v * 16.0)
    } else if let Some(pt) = s.strip_suffix("pt") {
        pt.trim().parse::<f32>().ok().map(|v| v * 1.3333)
    } else {
        // Numeric Tailwind scale (`w="10"` → `40px`, `gap="4"` → `16px`).
        s.parse::<f32>().ok().map(|v| v * 4.0)
    };
    parsed.filter(|v| v.is_finite() && *v >= 0.0)
}

fn attr_str<'a>(attrs: &'a [(String, String)], key: &str) -> Option<&'a str> {
    attrs
        .iter()
        .find(|(k, _)| k == key)
        .map(|(_, v)| v.trim().trim_matches('"'))
}

fn descendant_text_chars(module: &WebIrModule, id: DomNodeId) -> usize {
    let Some(node) = module.dom_nodes.get(id.0 as usize) else {
        return 0;
    };
    match node {
        DomNode::Text { content, .. } => content.chars().count(),
        DomNode::Element { children, .. } | DomNode::Fragment { children, .. } => children
            .iter()
            .map(|c| descendant_text_chars(module, *c))
            .sum(),
        _ => 0,
    }
}

fn intrinsic_min_width_px(module: &WebIrModule, id: DomNodeId) -> f32 {
    let Some(node) = module.dom_nodes.get(id.0 as usize) else {
        return 0.0;
    };
    match node {
        DomNode::Fragment { children, .. } => children
            .iter()
            .map(|c| intrinsic_min_width_px(module, *c))
            .sum(),
        DomNode::Element {
            tag,
            attrs,
            children,
            ..
        } => {
            if let Some(w) = attr_str(attrs, "data-vox-w").and_then(parse_dim_px) {
                return w;
            }
            if let Some(mw) = attr_str(attrs, "data-vox-min-w").and_then(parse_dim_px) {
                return mw;
            }
            if attr_str(attrs, "data-vox-shrink") == Some("true")
                || attr_str(attrs, "data-vox-shrink") == Some("1")
                || attr_str(attrs, "data-vox-ellipsis") == Some("true")
            {
                return 0.0;
            }
            let prim = attr_str(attrs, "data-vox-primitive").unwrap_or(tag.as_str());
            match prim {
                "input" | "select" | "combobox" => 120.0,
                "rotary_knob" => 44.0,
                "stat_kpi" => 140.0,
                "button" | "tab" => (descendant_text_chars(module, id) as f32) * 8.0 + 24.0,
                "row" | "toolbar" | "status_bar" => {
                    if matches!(attr_str(attrs, "data-vox-scroll"), Some("horizontal" | "x")) {
                        0.0
                    } else if attr_str(attrs, "data-vox-wrap") == Some("true") {
                        children
                            .iter()
                            .map(|c| intrinsic_min_width_px(module, *c))
                            .fold(0.0_f32, f32::max)
                    } else {
                        let gap = attr_str(attrs, "data-vox-gap")
                            .and_then(parse_dim_px)
                            .unwrap_or(0.0);
                        let sum: f32 = children
                            .iter()
                            .map(|c| intrinsic_min_width_px(module, *c))
                            .sum();
                        sum + (children.len().saturating_sub(1) as f32) * gap
                    }
                }
                "column" | "stack" | "panel" | "card" | "bento_card" => children
                    .iter()
                    .map(|c| intrinsic_min_width_px(module, *c))
                    .fold(0.0_f32, f32::max),
                _ => 0.0,
            }
        }
        _ => 0.0,
    }
}

/// Run static intrinsic box-layout and mobile touch-target checks over all `view_roots`.
pub fn validate_layout(module: &WebIrModule, out: &mut Vec<WebIrDiagnostic>) {
    for (_, root) in &module.view_roots {
        walk_layout(module, *root, false, None, out);
    }
}

fn walk_layout(
    module: &WebIrModule,
    id: DomNodeId,
    mobile_ctx: bool,
    enclosing_budget_px: Option<f32>,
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
            let has_active_safe_area = attr_str(attrs, "data-vox-safe-area")
                .is_some_and(|v| !matches!(v.to_ascii_lowercase().as_str(), "false" | "none" | ""));
            let is_mobile = mobile_ctx || has_active_safe_area;
            let prim = attr_str(attrs, "data-vox-primitive").unwrap_or(tag.as_str());
            let own_w = attr_str(attrs, "data-vox-w").and_then(parse_dim_px);
            let budget = own_w.or(enclosing_budget_px).unwrap_or(if is_mobile {
                MOBILE_MIN_VIEWPORT_PX
            } else {
                DESKTOP_MIN_VIEWPORT_PX
            });

            // 1. Non-wrapping horizontal rows must fit inside the viewport/container floor.
            let is_row = prim == "row";
            let is_nowrap = attr_str(attrs, "data-vox-wrap") == Some("false");
            let is_hscroll = matches!(attr_str(attrs, "data-vox-scroll"), Some("horizontal" | "x"));
            if is_row && is_nowrap && !is_hscroll && !children.is_empty() {
                let gap = attr_str(attrs, "data-vox-gap")
                    .and_then(parse_dim_px)
                    .unwrap_or(0.0);
                let sum_w: f32 = children
                    .iter()
                    .map(|c| intrinsic_min_width_px(module, *c))
                    .sum();
                let total_w = sum_w + (children.len().saturating_sub(1) as f32) * gap;
                if total_w > budget {
                    out.push(WebIrDiagnostic {
                        code: "web_ir_validate.layout.overflow_risk".to_string(),
                        message: format!(
                            "Non-wrapping `row(wrap=false)` intrinsic width {total_w:.0}px exceeds {budget:.0}px budget — allow wrapping, enable `scroll=\"horizontal\"`, or mark children `shrink=true`."
                        ),
                        span: None,
                        category: Some("layout".to_string()),
                    });
                }
            }

            // 2. Multi-item toolbars / status_bars exceeding 640px require `collapse_priority`.
            if matches!(prim, "toolbar" | "status_bar") && children.len() > 3 {
                let gap = attr_str(attrs, "data-vox-gap")
                    .and_then(parse_dim_px)
                    .unwrap_or(4.0);
                let total_w: f32 = children
                    .iter()
                    .map(|c| intrinsic_min_width_px(module, *c))
                    .sum::<f32>()
                    + (children.len().saturating_sub(1) as f32) * gap;
                let prioritized = children
                    .iter()
                    .filter(|c| {
                        matches!(
                            module.dom_nodes.get(c.0 as usize),
                            Some(DomNode::Element { attrs: ca, .. }) if attr_str(ca, "data-vox-collapse-priority").is_some()
                        )
                    })
                    .count();
                if total_w > TOOLBAR_WRAP_BUDGET_PX
                    && prioritized < children.len().saturating_sub(2)
                {
                    out.push(WebIrDiagnostic {
                        code: "web_ir_validate.layout.toolbar_wrap_risk".to_string(),
                        message: format!(
                            "`{prim}` width {total_w:.0}px across {} items risks wrapping at 900x600 without `collapse_priority` on optional segments.",
                            children.len()
                        ),
                        span: None,
                        category: Some("layout".to_string()),
                    });
                }
            }

            // 3. Touch target >= 44px on interactive controls when explicit size is below floor.
            if matches!(prim, "button" | "switch" | "tab" | "rotary_knob" | "slider") {
                let w_too_small = attr_str(attrs, "data-vox-w")
                    .and_then(parse_dim_px)
                    .is_some_and(|w| w < TOUCH_TARGET_MIN_PX);
                let h_too_small = attr_str(attrs, "data-vox-h")
                    .and_then(parse_dim_px)
                    .is_some_and(|h| h < TOUCH_TARGET_MIN_PX);
                let mobile_xs = is_mobile && attr_str(attrs, "data-vox-size") == Some("xs");
                if w_too_small || h_too_small || mobile_xs {
                    out.push(WebIrDiagnostic {
                        code: "web_ir_validate.layout.touch_target_too_small".to_string(),
                        message: format!(
                            "Interactive `{prim}` touch target is below the {TOUCH_TARGET_MIN_PX:.0}px minimum hit area."
                        ),
                        span: None,
                        category: Some("layout".to_string()),
                    });
                }
            }

            for c in children {
                walk_layout(module, *c, is_mobile, own_w.or(enclosing_budget_px), out);
            }
        }
        DomNode::Fragment { children, .. } => {
            for c in children {
                walk_layout(module, *c, mobile_ctx, enclosing_budget_px, out);
            }
        }
        DomNode::Conditional {
            then_children,
            else_children,
            ..
        } => {
            for c in then_children.iter().chain(else_children.iter()) {
                walk_layout(module, *c, mobile_ctx, enclosing_budget_px, out);
            }
        }
        DomNode::Loop { body, .. } => {
            for c in body {
                walk_layout(module, *c, mobile_ctx, enclosing_budget_px, out);
            }
        }
        DomNode::Text { .. } | DomNode::Slot { .. } | DomNode::Expr { .. } => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::web_ir::WebIrModule;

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
    fn wrapping_row_or_hscroll_row_passes_and_nowrap_fails_doubt_check() {
        let m_fail = WebIrModule {
            dom_nodes: vec![
                elem(
                    0,
                    "div",
                    vec![("data-vox-primitive", "row"), ("data-vox-wrap", "false")],
                    vec![1, 2],
                ),
                elem(1, "div", vec![("data-vox-w", "500px")], vec![]),
                elem(2, "div", vec![("data-vox-w", "500px")], vec![]),
            ],
            view_roots: vec![("V".to_string(), DomNodeId(0))],
            ..Default::default()
        };
        let mut diags = Vec::new();
        validate_layout(&m_fail, &mut diags);
        assert!(
            diags
                .iter()
                .any(|d| d.code == "web_ir_validate.layout.overflow_risk"),
            "expected overflow_risk on 1000px nowrap row: {diags:?}"
        );

        // Mutation check: flipping to scroll="horizontal" must allow the same row cleanly.
        let m_pass = WebIrModule {
            dom_nodes: vec![
                elem(
                    0,
                    "div",
                    vec![
                        ("data-vox-primitive", "row"),
                        ("data-vox-wrap", "false"),
                        ("data-vox-scroll", "horizontal"),
                    ],
                    vec![1, 2],
                ),
                elem(1, "div", vec![("data-vox-w", "500px")], vec![]),
                elem(2, "div", vec![("data-vox-w", "500px")], vec![]),
            ],
            view_roots: vec![("V".to_string(), DomNodeId(0))],
            ..Default::default()
        };
        let mut ok_diags = Vec::new();
        validate_layout(&m_pass, &mut ok_diags);
        assert!(
            ok_diags.is_empty(),
            "scroll=horizontal should pass: {ok_diags:?}"
        );
    }

    #[test]
    fn sub_44px_button_fails_and_44px_button_passes() {
        let m_bad = WebIrModule {
            dom_nodes: vec![elem(
                0,
                "button",
                vec![("data-vox-primitive", "button"), ("data-vox-w", "24px")],
                vec![],
            )],
            view_roots: vec![("V".to_string(), DomNodeId(0))],
            ..Default::default()
        };
        let mut diags = Vec::new();
        validate_layout(&m_bad, &mut diags);
        assert!(
            diags
                .iter()
                .any(|d| d.code == "web_ir_validate.layout.touch_target_too_small"),
            "{diags:?}"
        );

        let m_ok = WebIrModule {
            dom_nodes: vec![elem(
                0,
                "button",
                vec![
                    ("data-vox-primitive", "button"),
                    ("data-vox-w", "44px"),
                    ("data-vox-h", "44px"),
                ],
                vec![],
            )],
            view_roots: vec![("V".to_string(), DomNodeId(0))],
            ..Default::default()
        };
        let mut ok_diags = Vec::new();
        validate_layout(&m_ok, &mut ok_diags);
        assert!(ok_diags.is_empty(), "{ok_diags:?}");
    }

    #[test]
    fn parse_dim_handles_pt_and_rejects_negative_or_non_finite() {
        assert_eq!(parse_dim_px("-20px"), None);
        assert_eq!(parse_dim_px("NaN"), None);
        assert_eq!(parse_dim_px("inf"), None);
        let pt30 = parse_dim_px("30pt").expect("30pt");
        assert!((pt30 - 39.999).abs() < 0.01);
    }

    #[test]
    fn disabled_safe_area_does_not_activate_mobile_budget_and_nested_containers_propagate_width() {
        // safe_area="false" keeps desktop 900px budget so two 300px columns pass.
        let desktop = WebIrModule {
            dom_nodes: vec![
                elem(
                    0,
                    "div",
                    vec![
                        ("data-vox-primitive", "row"),
                        ("data-vox-wrap", "false"),
                        ("data-vox-safe-area", "false"),
                    ],
                    vec![1, 2],
                ),
                elem(1, "div", vec![("data-vox-w", "300px")], vec![]),
                elem(2, "div", vec![("data-vox-w", "300px")], vec![]),
            ],
            view_roots: vec![("V".to_string(), DomNodeId(0))],
            ..Default::default()
        };
        let mut d_ok = Vec::new();
        validate_layout(&desktop, &mut d_ok);
        assert!(
            d_ok.is_empty(),
            "safe_area=false must keep desktop budget: {d_ok:?}"
        );

        // Nested Fragment + nested column inside nowrap row must propagate 500px + 500px > 900px.
        let nested = WebIrModule {
            dom_nodes: vec![
                elem(
                    0,
                    "div",
                    vec![("data-vox-primitive", "row"), ("data-vox-wrap", "false")],
                    vec![1, 3],
                ),
                DomNode::Fragment {
                    children: vec![DomNodeId(2)],
                    span: None,
                },
                elem(2, "div", vec![("data-vox-w", "500px")], vec![]),
                elem(3, "div", vec![("data-vox-primitive", "column")], vec![4]),
                elem(4, "div", vec![("data-vox-w", "500px")], vec![]),
            ],
            view_roots: vec![("V".to_string(), DomNodeId(0))],
            ..Default::default()
        };
        let mut d_nested = Vec::new();
        validate_layout(&nested, &mut d_nested);
        assert!(
            d_nested
                .iter()
                .any(|d| d.code == "web_ir_validate.layout.overflow_risk"),
            "Fragment + nested column widths must propagate to nowrap row: {d_nested:?}"
        );
    }
}
