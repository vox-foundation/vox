//! Color-vocabulary + pairwise-contrast validation for VUV style kwargs.
//!
//! The lowerer mirrors `color`/`bg`/`border_color` kwarg raw values into
//! `data-vox-color` / `data-vox-bg` / `data-vox-border-color` attrs (JSON-quoted,
//! same convention as `data-vox-surface`). This pass checks those values against
//! the vendored Tailwind palette (`contracts/tokens/tailwind-palette.v1.json`)
//! plus the project token registry, and — for resolvable fg/bg pairs — computes
//! the WCAG ratio.
//!
//! Codes:
//! - `web_ir_validate.style.unknown_color` (error) — value not in palette or registry.
//! - `web_ir_validate.a11y.insufficient_contrast` (error, <3:1) / `low_contrast`
//!   (warning, <4.5:1) — emitted when a node's fg and effective bg both resolve.

use std::collections::HashMap;
use std::sync::OnceLock;

use super::{DomNode, DomNodeId, WebIrDiagnostic, WebIrModule};

/// Vendored Tailwind default palette: `{ "version": 1, "colors": { "zinc.400": "#a1a1aa", … } }`.
pub const PALETTE_JSON: &str =
    include_str!("../../../../contracts/tokens/tailwind-palette.v1.json");

fn palette() -> &'static HashMap<String, String> {
    static PALETTE: OnceLock<HashMap<String, String>> = OnceLock::new();
    PALETTE.get_or_init(|| {
        let v: serde_json::Value =
            serde_json::from_str(PALETTE_JSON).expect("tailwind-palette.v1.json parses");
        v.get("colors")
            .and_then(|c| c.as_object())
            .map(|obj| {
                obj.iter()
                    .filter_map(|(k, val)| val.as_str().map(|s| (k.clone(), s.to_string())))
                    .collect()
            })
            .unwrap_or_default()
    })
}

/// Resolve a kwarg color value (`zinc.400`, `white`) to its hex via palette then registry.
/// Registry token keys are CSS-var style (`color-primary`); a kwarg `color.primary`
/// is normalized to that form for the fallback lookup.
#[must_use]
pub fn resolve_color(
    value: &str,
    registry: Option<&vox_compiler::tokens::TokenRegistry>,
) -> Option<String> {
    let v = value.trim_matches('"');
    if let Some(hex) = palette().get(v) {
        return Some(hex.clone());
    }
    if let Some(reg) = registry {
        let css_key = v.replace('.', "-");
        if let Some(hex) = reg.lookup(&css_key) {
            return Some(hex.to_string());
        }
        if let Some(hex) = reg
            .theme_profiles
            .values()
            .find_map(|m| m.get(&css_key).or_else(|| m.get(v)))
        {
            return Some(hex.clone());
        }
    }
    None
}

fn resolve_color_for_theme(
    value: &str,
    theme_name: &str,
    registry: Option<&vox_compiler::tokens::TokenRegistry>,
) -> Option<String> {
    let v = value.trim_matches('"');
    if let Some(reg) = registry
        && let Some(theme_map) = reg.theme_profiles.get(theme_name)
    {
        let css_key = v.replace('.', "-");
        if let Some(hex) = theme_map.get(&css_key).or_else(|| theme_map.get(v)) {
            return Some(hex.clone());
        }
    }
    resolve_color(v, registry)
}

/// Levenshtein-nearest palette/registry color name, if within edit distance 3.
fn suggest_color(
    input: &str,
    registry: Option<&vox_compiler::tokens::TokenRegistry>,
) -> Option<String> {
    let mut best: Option<(usize, String)> = None;
    let candidates = palette()
        .keys()
        .map(|s| s.as_str())
        .chain(registry.into_iter().flat_map(|r| r.all_keys()));
    for cand in candidates {
        let d = levenshtein(input, cand);
        if best.as_ref().is_none_or(|(bd, _)| d < *bd) {
            best = Some((d, cand.to_string()));
        }
    }
    best.filter(|(d, _)| *d <= 3).map(|(_, s)| s)
}

fn levenshtein(a: &str, b: &str) -> usize {
    let a: Vec<char> = a.chars().collect();
    let b: Vec<char> = b.chars().collect();
    let mut prev: Vec<usize> = (0..=b.len()).collect();
    let mut cur = vec![0usize; b.len() + 1];
    for (i, &ca) in a.iter().enumerate() {
        cur[0] = i + 1;
        for (j, &cb) in b.iter().enumerate() {
            let cost = usize::from(ca != cb);
            cur[j + 1] = (prev[j + 1] + 1).min(cur[j] + 1).min(prev[j] + cost);
        }
        std::mem::swap(&mut prev, &mut cur);
    }
    prev[b.len()]
}

/// Validate color-bearing kwargs against the palette/registry, and check pairwise
/// WCAG contrast for nodes whose fg + effective bg both resolve.
pub fn validate_palette(
    module: &WebIrModule,
    registry: Option<&vox_compiler::tokens::TokenRegistry>,
    out: &mut Vec<WebIrDiagnostic>,
) {
    // Vocabulary check: every color-bearing kwarg value must resolve.
    for node in &module.dom_nodes {
        let DomNode::Element { attrs, .. } = node else {
            continue;
        };
        for (k, v) in attrs {
            let kwarg = match k.as_str() {
                "data-vox-color" => "color",
                "data-vox-bg" => "bg",
                "data-vox-border-color" => "border_color",
                _ => continue,
            };
            let value = v.trim_matches('"');
            if resolve_color(value, registry).is_none() {
                let hint = match suggest_color(value, registry) {
                    Some(s) => format!(" Did you mean '{s}'?"),
                    None => String::new(),
                };
                out.push(WebIrDiagnostic {
                    code: "web_ir_validate.style.unknown_color".to_string(),
                    message: format!(
                        "Unknown color '{value}' for `{kwarg}` — not in the Tailwind palette or the project token registry. Use a palette name (e.g. zinc.400) or a declared token, not a raw hex.{hint}"
                    ),
                    span: None,
                    category: Some("style".to_string()),
                });
            }
        }
    }

    // A5: flag style-kwarg typos that would otherwise leak as raw HTML attrs.
    check_unknown_kwargs(module, out);

    // Pairwise WCAG contrast (A4): walk the arena tracking the nearest effective bg.
    check_contrast(module, registry, out);

    // VUV v2 (VUV2-01): simultaneous 4-theme matrix contrast, digital hue / brass-clash guard,
    // and terminal_well dark ANSI isolation.
    validate_palette_matrix(module, registry, out);
}

const DIGITAL_HUE_PREFIXES: &[&str] = &[
    "sky.", "cyan.", "indigo.", "violet.", "purple.", "fuchsia.", "sky-", "cyan-", "indigo-",
    "violet-", "purple-", "fuchsia-",
];

fn contains_digital_hue_token(val: &str) -> bool {
    let lower = val.trim_matches('"').to_ascii_lowercase();
    DIGITAL_HUE_PREFIXES.iter().any(|p| lower.starts_with(p))
        || lower.contains("oklch(")
        || lower.contains("#38bdf8")
        || lower.split_whitespace().any(|tok| {
            DIGITAL_HUE_PREFIXES.iter().any(|p| {
                tok.trim_start_matches("text-")
                    .trim_start_matches("bg-")
                    .trim_start_matches("border-")
                    .starts_with(p)
            })
        })
}

fn default_theme_surface_matrix(surface: &str) -> Option<[(&'static str, &'static str); 4]> {
    match surface {
        "arcane" | "carrara" | "card" | "card.elevated" | "elevated" | "surface" | "primary"
        | "slate" => Some([
            ("arcane", "#f5efe2"),
            ("glacier", "#f8fafc"),
            ("slate", "#0f172a"),
            ("high-contrast", "#000000"),
        ]),
        "void" => Some([
            ("arcane", "#18181b"),
            ("glacier", "#0f172a"),
            ("slate", "#09090b"),
            ("high-contrast", "#000000"),
        ]),
        _ => None,
    }
}

/// VUV2-01: Multi-theme surface contrast matrix (`arcane`, `glacier`, `slate`, `high-contrast`),
/// digital hue / brass-clash guard, and `terminal_well` ANSI isolation.
pub fn validate_palette_matrix(
    module: &WebIrModule,
    registry: Option<&vox_compiler::tokens::TokenRegistry>,
    out: &mut Vec<WebIrDiagnostic>,
) {
    for (_, root) in &module.view_roots {
        walk_palette_matrix(module, *root, None, false, registry, out);
    }
}

fn walk_palette_matrix(
    module: &WebIrModule,
    id: DomNodeId,
    inherited_surface: Option<&str>,
    inside_terminal_or_chart: bool,
    registry: Option<&vox_compiler::tokens::TokenRegistry>,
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
            let prim = attrs
                .iter()
                .find(|(k, _)| k == "data-vox-primitive")
                .map(|(_, v)| v.trim_matches('"'));
            let is_isolated = inside_terminal_or_chart
                || matches!(prim, Some("terminal_well" | "sparkline" | "area_chart"))
                || matches!(
                    tag.as_str(),
                    "TerminalWell"
                        | "terminal_well"
                        | "Sparkline"
                        | "sparkline"
                        | "AreaChart"
                        | "area_chart"
                );

            if !is_isolated {
                for (k, v) in attrs {
                    if matches!(
                        k.as_str(),
                        "data-vox-color"
                            | "data-vox-bg"
                            | "data-vox-border-color"
                            | "data-vox-raw-class"
                    ) && contains_digital_hue_token(v)
                    {
                        out.push(WebIrDiagnostic {
                            code: "web_ir_validate.style.digital_hue_leak".to_string(),
                            message: format!(
                                "Digital hue '{}' violates Vox warm-classic surface harmony outside terminal_well/charts.",
                                v.trim_matches('"')
                            ),
                            span: None,
                            category: Some("style".to_string()),
                        });
                    }
                }
            }

            let own_surface = attrs
                .iter()
                .find(|(k, _)| k == "data-vox-surface")
                .map(|(_, v)| v.trim_matches('"'));
            let effective_surface = own_surface.or(inherited_surface);
            let has_explicit_bg = attrs.iter().any(|(k, _)| k == "data-vox-bg");

            if !has_explicit_bg
                && let Some(surface_name) = effective_surface
                && let Some(fg_raw) = attrs
                    .iter()
                    .find(|(k, _)| k == "data-vox-color")
                    .map(|(_, v)| v.trim_matches('"'))
            {
                let mut theme_bgs: Vec<(&str, String)> = Vec::new();
                if let Some(reg) = registry
                    && !reg.theme_profiles.is_empty()
                {
                    let surface_bg_key = reg
                        .lookup_surface(surface_name)
                        .map(|s| s.bg_key.clone())
                        .unwrap_or_else(|| format!("surface-{surface_name}-bg"));
                    for (t_name, t_map) in &reg.theme_profiles {
                        if let Some(bg_hex) = t_map.get(&surface_bg_key) {
                            theme_bgs.push((t_name.as_str(), bg_hex.clone()));
                        }
                    }
                }
                if theme_bgs.is_empty()
                    && let Some(defaults) = default_theme_surface_matrix(surface_name)
                {
                    for (t_name, hex) in defaults {
                        theme_bgs.push((t_name, hex.to_string()));
                    }
                }

                for (theme_name, bg_hex) in &theme_bgs {
                    let Some(fg_hex) = resolve_color_for_theme(fg_raw, theme_name, registry) else {
                        continue;
                    };
                    let floor = if *theme_name == "high-contrast" || is_isolated {
                        4.5
                    } else {
                        3.0
                    };
                    if let Some(ratio) =
                        vox_compiler::tokens::wcag21_contrast_ratio(&fg_hex, bg_hex)
                        && ratio < floor
                    {
                        out.push(WebIrDiagnostic {
                            code: "web_ir_validate.style.theme_matrix_contrast".to_string(),
                            message: format!(
                                "Foreground '{fg_raw}' ({fg_hex}) on surface '{surface_name}' fails WCAG contrast in theme '{theme_name}' ({bg_hex}): {ratio:.2}:1 < {floor:.1}:1."
                            ),
                            span: None,
                            category: Some("style".to_string()),
                        });
                        break;
                    }
                }
            }

            for c in children {
                walk_palette_matrix(module, *c, effective_surface, is_isolated, registry, out);
            }
        }
        DomNode::Fragment { children, .. } => {
            for c in children {
                walk_palette_matrix(
                    module,
                    *c,
                    inherited_surface,
                    inside_terminal_or_chart,
                    registry,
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
                walk_palette_matrix(
                    module,
                    *c,
                    inherited_surface,
                    inside_terminal_or_chart,
                    registry,
                    out,
                );
            }
        }
        DomNode::Loop { body, .. } => {
            for c in body {
                walk_palette_matrix(
                    module,
                    *c,
                    inherited_surface,
                    inside_terminal_or_chart,
                    registry,
                    out,
                );
            }
        }
        DomNode::Text { .. } | DomNode::Slot { .. } | DomNode::Expr { .. } => {}
    }
}

/// Catch single-character typos of style kwargs (`colr` → `color`). An unrecognized
/// view-call kwarg survives lowering as a raw attribute of the same name; if that
/// name is edit-distance 1 from a known `UNIVERSAL_STYLE_KWARG`, it is almost
/// certainly a typo, not a deliberate HTML attribute. Distance is capped at 1 so
/// genuine attrs (e.g. `type` is distance 2 from `top`) never false-positive.
fn check_unknown_kwargs(module: &WebIrModule, out: &mut Vec<WebIrDiagnostic>) {
    use crate::web_ir::primitives::UNIVERSAL_STYLE_KWARGS;
    for node in &module.dom_nodes {
        let DomNode::Element { attrs, .. } = node else {
            continue;
        };
        for (k, _) in attrs {
            // Skip framework/HTML attrs that are never style kwargs.
            if k.contains('-')
                || k.starts_with("on")
                || k.starts_with("aria")
                || k.len() < 3
                || matches!(
                    k.as_str(),
                    "className" | "style" | "key" | "id" | "role" | "ref"
                )
            {
                continue;
            }
            // Already a valid kwarg → fine.
            if UNIVERSAL_STYLE_KWARGS.contains(&k.as_str()) {
                continue;
            }
            if let Some(suggestion) = UNIVERSAL_STYLE_KWARGS
                .iter()
                .find(|cand| levenshtein(k, cand) == 1)
            {
                out.push(WebIrDiagnostic {
                    code: "web_ir_validate.style.unknown_kwarg".to_string(),
                    message: format!(
                        "Unknown style kwarg `{k}` — did you mean `{suggestion}`? \
                         (escape hatch: prefix with `attr_` to emit a literal HTML attribute.)"
                    ),
                    span: None,
                    category: Some("style".to_string()),
                });
            }
        }
    }
}

/// Build a child→parent map and walk each view root, threading the nearest resolved
/// background so a node carrying `data-vox-color` can be paired against it.
fn check_contrast(
    module: &WebIrModule,
    registry: Option<&vox_compiler::tokens::TokenRegistry>,
    out: &mut Vec<WebIrDiagnostic>,
) {
    for (_, root) in &module.view_roots {
        walk_contrast(module, *root, None, registry, out);
    }
}

fn walk_contrast(
    module: &WebIrModule,
    id: DomNodeId,
    inherited_bg: Option<String>,
    registry: Option<&vox_compiler::tokens::TokenRegistry>,
    out: &mut Vec<WebIrDiagnostic>,
) {
    let Some(node) = module.dom_nodes.get(id.0 as usize) else {
        return;
    };
    match node {
        DomNode::Element {
            attrs, children, ..
        } => {
            // Effective bg for this node: own data-vox-bg, else own surface bg token, else inherited.
            let own_bg_hex = attrs
                .iter()
                .find(|(k, _)| k == "data-vox-bg")
                .and_then(|(_, v)| resolve_color(v.trim_matches('"'), registry))
                .or_else(|| surface_bg_hex(attrs, registry));
            let effective_bg = own_bg_hex.or(inherited_bg);

            // If this node sets a text color and we know the bg, check the ratio.
            if let Some(fg_raw) = attrs
                .iter()
                .find(|(k, _)| k == "data-vox-color")
                .map(|(_, v)| v)
            {
                if let (Some(fg_hex), Some(bg_hex)) = (
                    resolve_color(fg_raw.trim_matches('"'), registry),
                    effective_bg.clone(),
                ) {
                    if let Some(ratio) =
                        vox_compiler::tokens::wcag21_contrast_ratio(&fg_hex, &bg_hex)
                    {
                        let fg = fg_raw.trim_matches('"');
                        if ratio < 3.0 {
                            out.push(WebIrDiagnostic {
                                code: "web_ir_validate.a11y.insufficient_contrast".to_string(),
                                message: format!(
                                    "Text color '{fg}' ({fg_hex}) on background ({bg_hex}) has contrast {ratio:.2}:1 — below the 3:1 hard floor. Pick a darker/lighter pair (WCAG AA needs 4.5:1 for body text)."
                                ),
                                span: None,
                                category: Some("a11y".to_string()),
                            });
                        } else if ratio < 4.5 {
                            out.push(WebIrDiagnostic {
                                code: "web_ir_validate.a11y.low_contrast".to_string(),
                                message: format!(
                                    "Text color '{fg}' on background is {ratio:.2}:1 — below WCAG AA 4.5:1 for body text."
                                ),
                                span: None,
                                category: Some("a11y".to_string()),
                            });
                        }
                    }
                }
            }

            for child in children {
                walk_contrast(module, *child, effective_bg.clone(), registry, out);
            }
        }
        DomNode::Fragment { children, .. } => {
            for child in children {
                walk_contrast(module, *child, inherited_bg.clone(), registry, out);
            }
        }
        DomNode::Conditional {
            then_children,
            else_children,
            ..
        } => {
            for child in then_children.iter().chain(else_children.iter()) {
                walk_contrast(module, *child, inherited_bg.clone(), registry, out);
            }
        }
        DomNode::Loop { body, .. } => {
            for child in body {
                walk_contrast(module, *child, inherited_bg.clone(), registry, out);
            }
        }
        DomNode::Text { .. } | DomNode::Slot { .. } | DomNode::Expr { .. } => {}
    }
}

/// Resolve a node's surface (`data-vox-surface`) to its background hex via the registry.
fn surface_bg_hex(
    attrs: &[(String, String)],
    registry: Option<&vox_compiler::tokens::TokenRegistry>,
) -> Option<String> {
    let reg = registry?;
    let surface = attrs
        .iter()
        .find(|(k, _)| k == "data-vox-surface")
        .map(|(_, v)| v.trim_matches('"'))?;
    let pair = reg.lookup_surface(surface)?;
    reg.lookup(&pair.bg_key).map(|s| s.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::web_ir::{DomNode, DomNodeId, WebIrModule};

    fn module_with_attrs(attrs: Vec<(&str, &str)>) -> WebIrModule {
        let mut m = WebIrModule::default();
        m.dom_nodes.push(DomNode::Element {
            id: DomNodeId(0),
            tag: "span".to_string(),
            attrs: attrs
                .into_iter()
                .map(|(k, v)| (k.to_string(), format!("\"{v}\"")))
                .collect(),
            children: vec![],
            span: None,
        });
        m.view_roots.push(("V".to_string(), DomNodeId(0)));
        m
    }

    fn parent_child(
        parent_attrs: Vec<(&str, &str)>,
        child_attrs: Vec<(&str, &str)>,
    ) -> WebIrModule {
        let enc = |a: Vec<(&str, &str)>| {
            a.into_iter()
                .map(|(k, v)| (k.to_string(), format!("\"{v}\"")))
                .collect::<Vec<_>>()
        };
        let mut m = WebIrModule::default();
        m.dom_nodes.push(DomNode::Element {
            id: DomNodeId(0),
            tag: "div".to_string(),
            attrs: enc(parent_attrs),
            children: vec![DomNodeId(1)],
            span: None,
        });
        m.dom_nodes.push(DomNode::Element {
            id: DomNodeId(1),
            tag: "span".to_string(),
            attrs: enc(child_attrs),
            children: vec![],
            span: None,
        });
        m.view_roots.push(("V".to_string(), DomNodeId(0)));
        m
    }

    // ── A3: vocabulary ──────────────────────────────────────────────────────

    #[test]
    fn known_palette_color_passes() {
        let m = module_with_attrs(vec![("data-vox-color", "zinc.400")]);
        let mut out = vec![];
        validate_palette(&m, None, &mut out);
        assert!(
            !out.iter()
                .any(|d| d.code == "web_ir_validate.style.unknown_color"),
            "{out:?}"
        );
    }

    #[test]
    fn unknown_color_is_rejected_with_suggestion() {
        let m = module_with_attrs(vec![("data-vox-color", "zink.400")]);
        let mut out = vec![];
        validate_palette(&m, None, &mut out);
        let d = out
            .iter()
            .find(|d| d.code == "web_ir_validate.style.unknown_color")
            .expect("unknown color must be rejected");
        assert!(
            d.message.contains("zinc.400"),
            "did-you-mean expected: {}",
            d.message
        );
    }

    #[test]
    fn raw_hex_is_rejected() {
        let m = module_with_attrs(vec![("data-vox-bg", "#aaaaaa")]);
        let mut out = vec![];
        validate_palette(&m, None, &mut out);
        assert!(
            out.iter()
                .any(|d| d.code == "web_ir_validate.style.unknown_color")
        );
    }

    // ── A5: unknown style kwargs ────────────────────────────────────────────

    #[test]
    fn typo_of_style_kwarg_is_flagged_with_suggestion() {
        // A raw attr `colr` survives lowering; it is distance 1 from `color`.
        let mut m = WebIrModule::default();
        m.dom_nodes.push(DomNode::Element {
            id: DomNodeId(0),
            tag: "span".to_string(),
            attrs: vec![("colr".to_string(), "\"zinc.400\"".to_string())],
            children: vec![],
            span: None,
        });
        m.view_roots.push(("V".to_string(), DomNodeId(0)));
        let mut out = vec![];
        validate_palette(&m, None, &mut out);
        let d = out
            .iter()
            .find(|d| d.code == "web_ir_validate.style.unknown_kwarg")
            .expect("typo'd kwarg must be flagged");
        assert!(d.message.contains("color"), "did-you-mean: {}", d.message);
    }

    #[test]
    fn legitimate_html_attrs_are_not_flagged() {
        let mut m = WebIrModule::default();
        for (i, attr) in [
            ("href", "\"/x\""),
            ("type", "\"text\""),
            ("src", "\"a.png\""),
        ]
        .into_iter()
        .enumerate()
        {
            m.dom_nodes.push(DomNode::Element {
                id: DomNodeId(i as u32),
                tag: "a".to_string(),
                attrs: vec![(attr.0.to_string(), attr.1.to_string())],
                children: vec![],
                span: None,
            });
            m.view_roots.push((format!("V{i}"), DomNodeId(i as u32)));
        }
        let mut out = vec![];
        validate_palette(&m, None, &mut out);
        assert!(
            !out.iter()
                .any(|d| d.code == "web_ir_validate.style.unknown_kwarg"),
            "real HTML attrs must not be flagged: {out:?}"
        );
    }

    // ── A4: pairwise contrast ───────────────────────────────────────────────

    #[test]
    fn gray_text_on_white_panel_is_a_hard_error() {
        let m = parent_child(
            vec![("data-vox-bg", "white")],
            vec![("data-vox-color", "gray.300")],
        );
        let mut out = vec![];
        validate_palette(&m, None, &mut out);
        assert!(
            out.iter()
                .any(|d| d.code == "web_ir_validate.a11y.insufficient_contrast"),
            "gray.300 on white is ~1.5:1 and must hard-fail, got: {out:?}"
        );
    }

    #[test]
    fn marginal_contrast_warns_not_errors() {
        // gray.500 (#6b7280) on gray.100 (#f3f4f6) ≈ 4.2:1 → AA-fail but >3:1.
        let m = parent_child(
            vec![("data-vox-bg", "gray.100")],
            vec![("data-vox-color", "gray.500")],
        );
        let mut out = vec![];
        validate_palette(&m, None, &mut out);
        assert!(
            out.iter()
                .any(|d| d.code == "web_ir_validate.a11y.low_contrast"),
            "{out:?}"
        );
        assert!(
            !out.iter()
                .any(|d| d.code == "web_ir_validate.a11y.insufficient_contrast"),
            "{out:?}"
        );
    }

    #[test]
    fn high_contrast_pair_passes() {
        let m = parent_child(
            vec![("data-vox-bg", "white")],
            vec![("data-vox-color", "zinc.900")],
        );
        let mut out = vec![];
        validate_palette(&m, None, &mut out);
        assert!(out.iter().all(|d| !d.code.contains("contrast")), "{out:?}");
    }

    #[test]
    fn no_known_background_means_no_check() {
        let m = parent_child(vec![], vec![("data-vox-color", "gray.300")]);
        let mut out = vec![];
        validate_palette(&m, None, &mut out);
        assert!(out.iter().all(|d| !d.code.contains("contrast")), "{out:?}");
    }

    #[test]
    fn digital_hue_blocked_outside_terminal_well_and_allowed_inside() {
        let mut bad = WebIrModule::default();
        bad.dom_nodes.push(DomNode::Element {
            id: DomNodeId(0),
            tag: "div".to_string(),
            attrs: vec![
                ("data-vox-primitive".to_string(), "\"panel\"".to_string()),
                ("data-vox-surface".to_string(), "\"arcane\"".to_string()),
                ("data-vox-bg".to_string(), "\"zinc.900\"".to_string()),
                ("data-vox-color".to_string(), "\"sky.400\"".to_string()),
            ],
            children: vec![],
            span: None,
        });
        bad.view_roots.push(("V".to_string(), DomNodeId(0)));
        let mut out_bad = vec![];
        validate_palette_matrix(&bad, None, &mut out_bad);
        assert!(
            out_bad
                .iter()
                .any(|d| d.code == "web_ir_validate.style.digital_hue_leak"),
            "{out_bad:?}"
        );

        let mut ok = WebIrModule::default();
        ok.dom_nodes.push(DomNode::Element {
            id: DomNodeId(0),
            tag: "div".to_string(),
            attrs: vec![
                (
                    "data-vox-primitive".to_string(),
                    "\"terminal_well\"".to_string(),
                ),
                ("data-vox-bg".to_string(), "\"zinc.900\"".to_string()),
                ("data-vox-color".to_string(), "\"sky.400\"".to_string()),
            ],
            children: vec![],
            span: None,
        });
        ok.view_roots.push(("V".to_string(), DomNodeId(0)));
        let mut out_ok = vec![];
        validate_palette_matrix(&ok, None, &mut out_ok);
        assert!(
            out_ok.is_empty(),
            "terminal_well ANSI hues must pass: {out_ok:?}"
        );
    }

    #[test]
    fn theme_adaptive_fg_token_passes_matrix_and_void_surface_stays_dark() {
        let tokens_json = r##"{
            "color": { "ink": "#18181b" },
            "surface": {
                "card": { "$surface_pair": true, "fg": "color.ink", "bg": "surface.card.bg" }
            },
            "themes": {
                "arcane": { "color": { "ink": "#18181b" }, "surface": { "card": { "bg": "#f5efe2" } } },
                "slate": { "color": { "ink": "#f8fafc" }, "surface": { "card": { "bg": "#0f172a" } } },
                "high-contrast": { "color": { "ink": "#ffffff" }, "surface": { "card": { "bg": "#000000" } } }
            }
        }"##;
        let reg = vox_compiler::tokens::TokenRegistry::load_from_str(tokens_json).expect("tokens");
        let m = parent_child(
            vec![("data-vox-surface", "card")],
            vec![("data-vox-color", "color.ink")],
        );
        let mut out = vec![];
        validate_palette_matrix(&m, Some(&reg), &mut out);
        assert!(
            out.is_empty(),
            "theme-adaptive color.ink must pass light + dark theme matrix, got: {out:?}"
        );

        let void_ok = parent_child(
            vec![("data-vox-surface", "void")],
            vec![("data-vox-color", "zinc.100")],
        );
        let mut out_void_ok = vec![];
        validate_palette_matrix(&void_ok, None, &mut out_void_ok);
        assert!(
            out_void_ok.is_empty(),
            "light ink on dark `void` surface must pass all themes: {out_void_ok:?}"
        );

        let void_bad = parent_child(
            vec![("data-vox-surface", "void")],
            vec![("data-vox-color", "zinc.900")],
        );
        let mut out_void_bad = vec![];
        validate_palette_matrix(&void_bad, None, &mut out_void_bad);
        assert!(
            out_void_bad
                .iter()
                .any(|d| d.code == "web_ir_validate.style.theme_matrix_contrast"),
            "dark ink on dark `void` surface must fail contrast: {out_void_bad:?}"
        );
    }

    #[test]
    fn walk_contrast_recurses_through_conditional_fragment_and_loop() {
        let mut m = WebIrModule::default();
        m.dom_nodes.push(DomNode::Element {
            id: DomNodeId(0),
            tag: "div".to_string(),
            attrs: vec![("data-vox-bg".to_string(), "\"white\"".to_string())],
            children: vec![DomNodeId(1)],
            span: None,
        });
        m.dom_nodes.push(DomNode::Conditional {
            predicate: "cond".to_string(),
            then_children: vec![DomNodeId(2)],
            else_children: vec![],
            span: None,
        });
        m.dom_nodes.push(DomNode::Fragment {
            children: vec![DomNodeId(3)],
            span: None,
        });
        m.dom_nodes.push(DomNode::Loop {
            iterator: "xs".to_string(),
            key: None,
            body: vec![DomNodeId(4)],
            span: None,
        });
        m.dom_nodes.push(DomNode::Element {
            id: DomNodeId(4),
            tag: "span".to_string(),
            attrs: vec![("data-vox-color".to_string(), "\"gray.300\"".to_string())],
            children: vec![],
            span: None,
        });
        m.view_roots.push(("V".to_string(), DomNodeId(0)));

        let mut out = vec![];
        validate_palette(&m, None, &mut out);
        assert!(
            out.iter()
                .any(|d| d.code == "web_ir_validate.a11y.insufficient_contrast"),
            "contrast walk must traverse Conditional -> Fragment -> Loop, got: {out:?}"
        );
    }
}
