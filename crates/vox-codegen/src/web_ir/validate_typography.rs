//! VUV2-05 — Typography, banned pictographic glyph, clean label, and bevel budgets.

use std::collections::BTreeSet;

use super::{DomNode, DomNodeId, WebIrDiagnostic, WebIrModule};

const MAX_SURFACE_FONT_FAMILIES: usize = 2;
const MAX_SURFACE_FONT_SIZES: usize = 5;

fn attr_str<'a>(attrs: &'a [(String, String)], key: &str) -> Option<&'a str> {
    attrs
        .iter()
        .find(|(k, _)| k == key)
        .map(|(_, v)| v.trim().trim_matches('"'))
}

fn contains_pictographic_glyph(s: &str) -> bool {
    s.chars().any(|c| {
        let cp = c as u32;
        (0x2600..=0x27BF).contains(&cp)
            || (0x1F300..=0x1FAFF).contains(&cp)
            || cp == 0xFE0E
            || cp == 0xFE0F
    })
}

fn is_bracketed_placeholder(s: &str) -> bool {
    let t = s.trim();
    t.len() >= 3
        && t.starts_with('[')
        && t.ends_with(']')
        && t[1..t.len() - 1]
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == ' ' || c == '_' || c == '-')
}

fn is_sub_floor_size(size: &str) -> bool {
    let s = size.trim().to_ascii_lowercase();
    if matches!(s.as_str(), "2xs" | "xxs") {
        return true;
    }
    if let Some(px) = s
        .strip_suffix("px")
        .and_then(|v| v.trim().parse::<f32>().ok())
    {
        return px < 11.0;
    }
    if let Some(rel) = s
        .strip_suffix("rem")
        .or_else(|| s.strip_suffix("em"))
        .and_then(|v| v.trim().parse::<f32>().ok())
    {
        return rel < 0.6875;
    }
    false
}

/// Run VUV v2 typography, glyph, label-copy, and bevel checks across all `view_roots`.
pub fn validate_typography(module: &WebIrModule, out: &mut Vec<WebIrDiagnostic>) {
    for (_, root) in &module.view_roots {
        let mut font_families: BTreeSet<String> = BTreeSet::new();
        let mut font_sizes: BTreeSet<String> = BTreeSet::new();
        walk_typography(
            module,
            *root,
            false,
            false,
            None,
            &mut font_families,
            &mut font_sizes,
            out,
        );
        if font_families.len() > MAX_SURFACE_FONT_FAMILIES {
            out.push(WebIrDiagnostic {
                code: "web_ir_validate.style.font_budget_exceeded".to_string(),
                message: format!(
                    "Surface uses {} distinct font families (max {MAX_SURFACE_FONT_FAMILIES}): {:?}.",
                    font_families.len(),
                    font_families
                ),
                span: None,
                category: Some("style".to_string()),
            });
        }
        if font_sizes.len() > MAX_SURFACE_FONT_SIZES {
            out.push(WebIrDiagnostic {
                code: "web_ir_validate.style.font_budget_exceeded".to_string(),
                message: format!(
                    "Surface uses {} distinct font size steps (max {MAX_SURFACE_FONT_SIZES}): {:?}.",
                    font_sizes.len(),
                    font_sizes
                ),
                span: None,
                category: Some("style".to_string()),
            });
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn walk_typography(
    module: &WebIrModule,
    id: DomNodeId,
    inside_terminal_well: bool,
    inside_code: bool,
    parent_prim: Option<&str>,
    font_families: &mut BTreeSet<String>,
    font_sizes: &mut BTreeSet<String>,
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
            let prim = attr_str(attrs, "data-vox-primitive").unwrap_or(tag.as_str());
            let in_terminal = inside_terminal_well || prim == "terminal_well";
            let in_code = inside_code || matches!(tag.as_str(), "code" | "pre" | "kbd");

            if !in_terminal {
                if let Some(ff) = attr_str(attrs, "data-vox-font-family")
                    && !ff.is_empty()
                {
                    font_families.insert(ff.to_string());
                }
                if let Some(sz) = attr_str(attrs, "data-vox-size")
                    && !sz.is_empty()
                {
                    font_sizes.insert(sz.to_string());
                    if is_sub_floor_size(sz) {
                        out.push(WebIrDiagnostic {
                            code: "web_ir_validate.style.sub_floor_font".to_string(),
                            message: format!(
                                "Font size '{sz}' is below the 11px (`xs`) readability floor."
                            ),
                            span: None,
                            category: Some("style".to_string()),
                        });
                    }
                }
                if let Some(rc) = attr_str(attrs, "data-vox-raw-class")
                    && rc.split_whitespace().any(|tok| {
                        tok.strip_prefix("text-[")
                            .and_then(|rest| rest.strip_suffix(']'))
                            .is_some_and(is_sub_floor_size)
                    })
                {
                    out.push(WebIrDiagnostic {
                        code: "web_ir_validate.style.sub_floor_font".to_string(),
                        message:
                            "Raw micro-font utility (<11px) violates surface readability floor."
                                .to_string(),
                        span: None,
                        category: Some("style".to_string()),
                    });
                }
            }

            for (k, v) in attrs {
                let is_text_bearing = k.starts_with("data-vox-")
                    || matches!(
                        k.as_str(),
                        "title" | "label" | "placeholder" | "aria-label" | "aria_label" | "alt"
                    );
                if is_text_bearing && contains_pictographic_glyph(v) {
                    out.push(WebIrDiagnostic {
                        code: "vox/vuv/banned-glyph".to_string(),
                        message: format!(
                            "UI attribute `{k}` ({v}) contains a Unicode emoji/dingbat — use `icon(name=...)` vector icons instead."
                        ),
                        span: None,
                        category: Some("typography".to_string()),
                    });
                }
            }

            if matches!(prim, "button" | "card" | "bento_card") {
                let bad_radius = matches!(
                    attr_str(attrs, "data-vox-radius"),
                    Some("none" | "0" | "0px")
                ) || attr_str(attrs, "data-vox-raw-class")
                    .is_some_and(|rc| rc.split_whitespace().any(|t| t == "rounded-none"));
                if bad_radius {
                    out.push(WebIrDiagnostic {
                        code: "web_ir_validate.style.unbeveled_control".to_string(),
                        message: format!(
                            "`{prim}` must use beveled corners (`radius >= \"sm\"`); `radius=\"none\"` is banned."
                        ),
                        span: None,
                        category: Some("style".to_string()),
                    });
                }
            }

            for c in children {
                walk_typography(
                    module,
                    *c,
                    in_terminal,
                    in_code,
                    Some(prim),
                    font_families,
                    font_sizes,
                    out,
                );
            }
        }
        DomNode::Text { content, .. } => {
            if contains_pictographic_glyph(content) {
                out.push(WebIrDiagnostic {
                    code: "vox/vuv/banned-glyph".to_string(),
                    message: format!(
                        "UI text {:?} contains a Unicode emoji/dingbat — use `icon(name=...)` vector icons instead.",
                        content
                    ),
                    span: None,
                    category: Some("typography".to_string()),
                });
            }
            if !inside_terminal_well
                && !inside_code
                && matches!(
                    parent_prim,
                    Some(
                        "button"
                            | "heading"
                            | "h1"
                            | "h2"
                            | "h3"
                            | "h4"
                            | "h5"
                            | "h6"
                            | "tab"
                            | "badge"
                            | "label"
                    )
                )
            {
                if content.contains('`') {
                    out.push(WebIrDiagnostic {
                        code: "vox/vuv/raw-backtick-label".to_string(),
                        message: format!(
                            "UI label {:?} contains raw markdown backticks — render structured copy or `<code>`.",
                            content
                        ),
                        span: None,
                        category: Some("typography".to_string()),
                    });
                }
                if is_bracketed_placeholder(content) {
                    out.push(WebIrDiagnostic {
                        code: "vox/vuv/bracketed-label".to_string(),
                        message: format!(
                            "UI label {:?} looks like an unreplaced bracketed placeholder.",
                            content
                        ),
                        span: None,
                        category: Some("typography".to_string()),
                    });
                }
            }
        }
        DomNode::Fragment { children, .. } => {
            for c in children {
                walk_typography(
                    module,
                    *c,
                    inside_terminal_well,
                    inside_code,
                    parent_prim,
                    font_families,
                    font_sizes,
                    out,
                );
            }
        }
        DomNode::Conditional {
            then_children,
            else_children,
            ..
        } => {
            for c in then_children.iter().chain(else_children.iter()) {
                walk_typography(
                    module,
                    *c,
                    inside_terminal_well,
                    inside_code,
                    parent_prim,
                    font_families,
                    font_sizes,
                    out,
                );
            }
        }
        DomNode::Loop { body, .. } => {
            for c in body {
                walk_typography(
                    module,
                    *c,
                    inside_terminal_well,
                    inside_code,
                    parent_prim,
                    font_families,
                    font_sizes,
                    out,
                );
            }
        }
        DomNode::Slot { .. } | DomNode::Expr { .. } => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn banned_emoji_fails_and_clean_text_passes() {
        let m_bad = WebIrModule {
            dom_nodes: vec![
                DomNode::Element {
                    id: DomNodeId(0),
                    tag: "button".to_string(),
                    attrs: vec![("data-vox-primitive".to_string(), "\"button\"".to_string())],
                    children: vec![DomNodeId(1)],
                    span: None,
                },
                DomNode::Text {
                    content: "🚀 Launch".to_string(),
                    span: None,
                },
            ],
            view_roots: vec![("V".to_string(), DomNodeId(0))],
            ..Default::default()
        };
        let mut bad = Vec::new();
        validate_typography(&m_bad, &mut bad);
        assert!(
            bad.iter().any(|d| d.code == "vox/vuv/banned-glyph"),
            "{bad:?}"
        );

        let m_ok = WebIrModule {
            dom_nodes: vec![
                DomNode::Element {
                    id: DomNodeId(0),
                    tag: "button".to_string(),
                    attrs: vec![("data-vox-primitive".to_string(), "\"button\"".to_string())],
                    children: vec![DomNodeId(1)],
                    span: None,
                },
                DomNode::Text {
                    content: "Launch".to_string(),
                    span: None,
                },
            ],
            view_roots: vec![("V".to_string(), DomNodeId(0))],
            ..Default::default()
        };
        let mut ok = Vec::new();
        validate_typography(&m_ok, &mut ok);
        assert!(ok.is_empty(), "{ok:?}");
    }

    #[test]
    fn sub_floor_rem_em_and_attribute_emojis_fail_typography_gate() {
        assert!(is_sub_floor_size("0.5rem"));
        assert!(is_sub_floor_size("0.625em"));
        assert!(!is_sub_floor_size("0.6875rem"));
        assert!(!is_sub_floor_size("0.75rem"));

        let m = WebIrModule {
            dom_nodes: vec![DomNode::Element {
                id: DomNodeId(0),
                tag: "input".to_string(),
                attrs: vec![
                    ("data-vox-primitive".to_string(), "\"input\"".to_string()),
                    ("data-vox-size".to_string(), "\"0.5rem\"".to_string()),
                    ("placeholder".to_string(), "\"🔍 Search\"".to_string()),
                ],
                children: vec![],
                span: None,
            }],
            view_roots: vec![("V".to_string(), DomNodeId(0))],
            ..Default::default()
        };
        let mut diags = Vec::new();
        validate_typography(&m, &mut diags);
        assert!(
            diags
                .iter()
                .any(|d| d.code == "web_ir_validate.style.sub_floor_font"),
            "expected sub_floor_font on 0.5rem: {diags:?}"
        );
        assert!(
            diags.iter().any(|d| d.code == "vox/vuv/banned-glyph"),
            "expected banned-glyph on placeholder emoji: {diags:?}"
        );
    }
}
