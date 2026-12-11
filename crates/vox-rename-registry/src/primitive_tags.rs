//! Pure tag-set lookup for Vox GUI semantic primitives.
//!
//! This module holds ONLY the canonical list of primitive tag names and the
//! `is_primitive` predicate.
pub const PRIMITIVE_TAGS: &[&str] = &[
    "stack",
    "column",
    "row",
    "wrap",
    "text",
    "heading",
    "link",
    "image",
    "button",
    "panel",
    "card",
    "list",
    "list_item",
    "list-item",
    "route_outlet",
    "route-outlet",
    "overlay",
    "toast",
    "drawer",
    "modal",
    "input",
    "textarea",
    "select",
    "app_shell",
    "dock_shell",
    "split_pane",
    "bento_grid",
    "bento_card",
    "scroll_area",
    "surface_header",
    "toolbar",
    "status_bar",
    "icon",
    "badge",
    "avatar",
    "combobox",
    "switch",
    "slider",
    "rotary_knob",
    "tab",
    "tabs",
    "command_palette",
    "popover",
    "dropdown_menu",
    "dialog",
    "sheet",
    "data_table",
    "stat_kpi",
    "sparkline",
    "area_chart",
    "terminal_well",
    "empty_state",
    "skeleton",
];

#[must_use]
pub fn is_primitive(tag: &str) -> bool {
    PRIMITIVE_TAGS.contains(&tag)
}

#[must_use]
pub fn all_primitives() -> &'static [&'static str] {
    PRIMITIVE_TAGS
}
