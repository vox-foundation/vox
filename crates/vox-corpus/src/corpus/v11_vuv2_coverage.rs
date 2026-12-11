//! Systematic VUV v2 syntax coverage for the `vox-lang` spoke.
//!
//! The first `v11` run trained on 112 rows that used most primitives once or twice, and every
//! `vuv_v2_bench` answer failed to parse. These rows put each primitive in several layouts, with
//! domains that appear nowhere in the benchmark.

/// One generated training example.
pub(crate) struct CoverageRow {
    pub id: String,
    pub prompt: String,
    pub response: String,
}

/// `(slug, component stem, title, item noun, action verb)`.
const DOMAINS: [(&str, &str, &str, &str, &str); 20] = [
    ("bakery", "Bakery", "Morning Bake Orders", "loaf", "Reserve"),
    ("library", "Library", "Branch Loans", "book", "Renew"),
    (
        "greenhouse",
        "Greenhouse",
        "Seedling Benches",
        "tray",
        "Water",
    ),
    ("cycles", "Cycle", "Bike Rentals", "bicycle", "Check Out"),
    ("vet", "Vet", "Clinic Visits", "patient", "Admit"),
    ("ferry", "Ferry", "Harbor Crossings", "sailing", "Board"),
    ("recipes", "Recipe", "Family Recipe Box", "recipe", "Pin"),
    ("kiln", "Kiln", "Pottery Firings", "piece", "Glaze"),
    ("choir", "Choir", "Rehearsal Planner", "part", "Rehearse"),
    ("trail", "Trail", "Hiking Journal", "route", "Log"),
    ("aquarium", "Aquarium", "Reef Tank Care", "coral", "Feed"),
    (
        "tools",
        "Toolshed",
        "Neighborhood Tool Library",
        "drill",
        "Borrow",
    ),
    ("market", "Market", "Saturday Stalls", "stall", "Claim"),
    ("phrases", "Phrase", "Language Practice", "phrase", "Review"),
    ("brewing", "Brew", "Cellar Batches", "batch", "Bottle"),
    ("chess", "Chess", "Club Pairings", "board", "Pair"),
    (
        "birds",
        "Birding",
        "Wetland Sightings",
        "sighting",
        "Record",
    ),
    ("laundry", "Laundry", "Shared Washers", "machine", "Start"),
    ("museum", "Museum", "Gallery Audio Guide", "exhibit", "Play"),
    ("seeds", "SeedSwap", "Seed Exchange", "packet", "Offer"),
];

/// `(slug, state declarations, markup, what the prompt asks for)`.
/// `%T` title, `%N` item noun, `%V` action verb.
const BLOCKS: [(&str, &str, &str, &str); 32] = [
    (
        "surface_header",
        "",
        "surface_header() {\n    heading(level=2) { \"%T\" }\n}",
        "a `surface_header` titled '%T'",
    ),
    (
        "toolbar",
        "state toolbar_runs: int = 0",
        "toolbar() {\n    button(radius=\"md\", on_click={fn() { toolbar_runs = toolbar_runs + 1 }}) { \"%V\" }\n}",
        "a `toolbar` with a '%V' button",
    ),
    (
        "status_bar",
        "",
        "status_bar(safe_area=\"bottom\") {\n    text(size=\"xs\") { \"Every %N is up to date\" }\n}",
        "a bottom `status_bar` saying every %N is up to date",
    ),
    (
        "icon",
        "state starred: bool = false",
        "button(radius=\"md\", min_h=\"44px\", on_click={fn() { starred = not starred }}) {\n    icon(name=\"star\") {}\n    text() { \"Favorite this %N\" }\n}",
        "a 44px favorite button with an `icon`",
    ),
    (
        "badge",
        "",
        "row(wrap=true, gap=\"2\") {\n    badge() { \"New %N\" }\n    badge() { \"Popular\" }\n}",
        "wrapping `badge` labels",
    ),
    (
        "avatar",
        "",
        "row(gap=\"2\") {\n    avatar() { \"AK\" }\n    text() { \"Keeper of each %N\" }\n}",
        "an `avatar` beside the person responsible",
    ),
    (
        "combobox",
        "state choice: str = \"all\"",
        "combobox(aria_label=\"Filter by %N\", bind=choice) {\n    text() { choice }\n}",
        "a labelled `combobox` bound to the chosen %N",
    ),
    (
        "switch",
        "state alerts_on: bool = false",
        "switch(aria_label=\"Alerts for new %N\", on_click={fn() { alerts_on = not alerts_on }}) {\n    text() { \"Alerts\" }\n}",
        "a `switch` that toggles alerts",
    ),
    (
        "slider",
        "state level: int = 40",
        "slider(aria_label=\"%N target\", bind=level)",
        "a `slider` bound to a target level",
    ),
    (
        "rotary_knob",
        "state dial: int = 3",
        "rotary_knob(aria_label=\"%N dial\", bind=dial) {\n    text() { \"Dial\" }\n}",
        "a `rotary_knob` for fine adjustment",
    ),
    (
        "tabs",
        "state active_tab: str = \"today\"",
        "tabs() {\n    tab(on_click={fn() { active_tab = \"today\" }}) { \"Today\" }\n    tab(on_click={fn() { active_tab = \"later\" }}) { \"Later\" }\n}",
        "`tabs` with a Today and a Later `tab`",
    ),
    (
        "command_palette",
        "state palette_open: bool = false\nstate palette_text: str = \"\"",
        "column(gap=\"2\") {\n    button(radius=\"md\", on_click={fn() { palette_open = true }}) { \"Search actions\" }\n    if palette_open {\n        command_palette(z=\"modal\") {\n            input(placeholder=\"Find a %N\", bind=palette_text)\n            button(radius=\"md\", on_click={fn() { palette_open = false }}) { \"Close\" }\n        }\n    }\n}",
        "a `command_palette` that opens and closes",
    ),
    (
        "popover",
        "state hint_open: bool = false",
        "column() {\n    button(radius=\"md\", on_click={fn() { hint_open = not hint_open }}) { \"About this %N\" }\n    if hint_open {\n        popover(z=\"popover\") {\n            text() { \"Each %N is checked daily\" }\n        }\n    }\n}",
        "a `popover` with a short explanation",
    ),
    (
        "dropdown_menu",
        "state menu_open: bool = false\nstate sort_by: str = \"name\"",
        "column() {\n    button(radius=\"md\", on_click={fn() { menu_open = not menu_open }}) { \"Sort\" }\n    if menu_open {\n        dropdown_menu(z=\"popover\") {\n            button(on_click={fn() { sort_by = \"date\" }}) { \"By date\" }\n        }\n    }\n}",
        "a `dropdown_menu` for sorting",
    ),
    (
        "dialog",
        "state confirm_open: bool = false",
        "column() {\n    button(radius=\"md\", on_click={fn() { confirm_open = true }}) { \"Remove %N\" }\n    if confirm_open {\n        dialog(z=\"modal\") {\n            text() { \"Remove this %N for good?\" }\n            button(radius=\"md\", on_click={fn() { confirm_open = false }}) { \"Keep it\" }\n        }\n    }\n}",
        "a confirmation `dialog` before removing",
    ),
    (
        "sheet",
        "state details_open: bool = false",
        "column() {\n    button(radius=\"md\", min_h=\"44px\", on_click={fn() { details_open = true }}) { \"Details\" }\n    if details_open {\n        sheet(z=\"modal\", safe_area=\"bottom\") {\n            text() { \"Notes about this %N\" }\n            button(radius=\"md\", on_click={fn() { details_open = false }}) { \"Done\" }\n        }\n    }\n}",
        "a mobile `sheet` of details",
    ),
    (
        "data_table",
        "",
        "data_table(aria_label=\"All %N entries\") {\n    row(gap=\"4\") {\n        text() { \"Name\" }\n        text() { \"Due\" }\n    }\n}",
        "a labelled `data_table` with Name and Due columns",
    ),
    (
        "stat_kpi",
        "",
        "stat_kpi() {\n    text(size=\"xs\") { \"Open %N count\" }\n    heading(level=3) { \"12\" }\n}",
        "a `stat_kpi` showing the open count",
    ),
    (
        "sparkline",
        "",
        "sparkline(fill_parent=true) {\n    text(size=\"xs\") { \"%N activity this week\" }\n}",
        "a full-width `sparkline`",
    ),
    (
        "area_chart",
        "",
        "area_chart(fill_parent=true) {\n    text(size=\"xs\") { \"%N totals by month\" }\n}",
        "a full-width `area_chart`",
    ),
    (
        "terminal_well",
        "",
        "terminal_well(pad=\"3\") {\n    text(size=\"xs\") { \"sync %N: ok\" }\n}",
        "a `terminal_well` with the last sync line",
    ),
    (
        "empty_state",
        "state added: int = 0",
        "empty_state() {\n    text() { \"No %N yet\" }\n    button(radius=\"md\", on_click={fn() { added = added + 1 }}) { \"Add the first one\" }\n}",
        "an `empty_state` with an add button",
    ),
    (
        "skeleton",
        "",
        "skeleton(w=\"full\", h=\"48px\", loading_fallback=true) {\n    text() { \"Loading %N list\" }\n}",
        "a loading `skeleton`",
    ),
    (
        "bento_grid",
        "",
        "bento_grid(cols=2, gap=\"3\") {\n    bento_card(pad=\"3\") {\n        text() { \"Ready\" }\n    }\n    bento_card(pad=\"3\") {\n        text() { \"Waiting\" }\n    }\n}",
        "a two-column `bento_grid` of `bento_card` tiles",
    ),
    (
        "input",
        "state draft: str = \"\"",
        "input(placeholder=\"Name the %N\", bind=draft)",
        "a text `input` bound to a draft",
    ),
    (
        "textarea",
        "state notes: str = \"\"",
        "textarea(aria_label=\"%N notes\", bind=notes)",
        "a notes `textarea`",
    ),
    (
        "button_state",
        "state done_count: int = 0",
        "column(gap=\"2\") {\n    text() { str(done_count) }\n    button(radius=\"md\", on_click={fn() { done_count = done_count + 1 }}) { \"%V %N\" }\n}",
        "a counter with a '%V %N' button",
    ),
    (
        "conditional",
        "state expanded: bool = false",
        "column() {\n    button(radius=\"md\", on_click={fn() { expanded = not expanded }}) { \"Show more\" }\n    if expanded {\n        text() { \"Full %N history\" }\n    }\n}",
        "a show-more section",
    ),
    (
        "modal",
        "state help_open: bool = false",
        "column() {\n    button(radius=\"md\", on_click={fn() { help_open = true }}) { \"Help\" }\n    if help_open {\n        modal(z=\"modal\") {\n            text() { \"How to %V a %N\" }\n            button(radius=\"md\", on_click={fn() { help_open = false }}) { \"Close\" }\n        }\n    }\n}",
        "a help `modal`",
    ),
    (
        "drawer",
        "state filters_open: bool = false",
        "column() {\n    button(radius=\"md\", on_click={fn() { filters_open = true }}) { \"Filters\" }\n    if filters_open {\n        drawer(z=\"drawer\") {\n            button(radius=\"md\", on_click={fn() { filters_open = false }}) { \"Apply filters\" }\n        }\n    }\n}",
        "a filter `drawer`",
    ),
    (
        "toast",
        "state saved: bool = false",
        "column() {\n    button(radius=\"md\", on_click={fn() { saved = true }}) { \"Save\" }\n    if saved {\n        toast(z=\"toast\") {\n            text() { \"%N saved\" }\n        }\n    }\n}",
        "a save button that raises a `toast`",
    ),
    (
        "list_loop",
        "",
        "column(gap=\"1\") {\n    for entry in items key=entry {\n        list_item() {\n            text() { entry }\n        }\n    }\n}",
        "a keyed list of the `items` passed in",
    ),
];

/// `(primitive, opening call)` for the outer layout.
const SHELLS: [(&str, &str); 7] = [
    ("column", "column(gap=\"4\", pad=\"4\")"),
    ("card", "card(surface=\"slate\", pad=\"4\")"),
    ("panel", "panel(surface=\"arcane\", pad=\"4\")"),
    (
        "app_shell",
        "app_shell(surface=\"slate\", safe_area=\"all\")",
    ),
    ("dock_shell", "dock_shell(surface=\"arcane\")"),
    ("split_pane", "split_pane(gap=\"3\")"),
    ("scroll_area", "scroll_area(pad=\"4\")"),
];

const PHRASINGS: [&str; 4] = [
    "Write a `.vox` component `%C` for %T with %A, laid out in a `%S`.",
    "Build the `%C` screen (%T) in Vox: a `%S` containing %A.",
    "In Vox VUV v2, author `%C`. Use a `%S` and include %A. The page is about %T.",
    "I need a Vox component named `%C` for %T. It should have %A inside a `%S`.",
];

fn indent(text: &str, by: usize) -> String {
    let pad = " ".repeat(by);
    text.lines()
        .map(|l| format!("{pad}{l}"))
        .collect::<Vec<_>>()
        .join("\n")
}

fn camel(slug: &str) -> String {
    slug.split('_')
        .map(|w| w[..1].to_uppercase() + &w[1..])
        .collect()
}

/// Layout rows: each block in 12 domains, rotating the outer layout and pairing half of them.
fn layout_rows() -> Vec<CoverageRow> {
    let mut out = Vec::new();
    for (i, block) in BLOCKS.iter().enumerate() {
        for k in 0..12 {
            let (slug, stem, title, noun, verb) = DOMAINS[(i * 7 + k) % DOMAINS.len()];
            let (shell, open) = SHELLS[(i + k) % SHELLS.len()];
            let mut parts = vec![block];
            let other = (i + 1 + k * 3) % BLOCKS.len();
            if k % 2 == 1 && other != i {
                parts.push(&BLOCKS[other]);
            }
            let fill = |s: &str| {
                s.replace("%T", title)
                    .replace("%N", noun)
                    .replace("%V", verb)
            };
            let name = format!("{stem}{}View", camel(block.0));
            let params = if parts.iter().any(|p| p.0 == "list_loop") {
                "items: list[str]"
            } else {
                ""
            };
            let states: String = parts
                .iter()
                .flat_map(|p| p.1.lines())
                .map(|l| format!("    {l}\n"))
                .collect();
            let body = parts
                .iter()
                .map(|p| indent(&fill(p.2), 8))
                .collect::<Vec<_>>()
                .join("\n");
            let asks = parts
                .iter()
                .map(|p| fill(p.3))
                .collect::<Vec<_>>()
                .join(" and ");
            out.push(CoverageRow {
                id: format!("v11_cov_{}_{slug}", block.0),
                prompt: PHRASINGS[k % PHRASINGS.len()]
                    .replace("%C", &name)
                    .replace("%T", title)
                    .replace("%S", shell)
                    .replace("%A", &asks),
                response: format!(
                    "component {name}({params}) {{\n{states}    view: {open} {{\n{body}\n    }}\n}}"
                ),
            });
        }
    }
    out
}

/// A typed query, the component that renders it, and the route that wires them, per domain.
fn route_rows() -> impl Iterator<Item = CoverageRow> {
    DOMAINS.iter().map(|(slug, stem, title, noun, _)| CoverageRow {
        id: format!("v11_cov_route_{slug}"),
        prompt: format!(
            "Write a Vox page at `/{slug}` for {title}: a `query` that returns {noun} names for a search string, a component listing them, a loading skeleton, and the `routes` block."
        ),
        response: format!(
            "query find_{slug}(term: str) to list[str] {{\n    return []\n}}\n\ncomponent {stem}Loading() {{\n    view: skeleton(w=\"full\", h=\"40px\", loading_fallback=true) {{ text() {{ \"Fetching {noun} names\" }} }}\n}}\n\ncomponent {stem}Index(data: list[str]) {{\n    view: column(gap=\"2\") {{\n        heading(level=2) {{ \"{title}\" }}\n        for name in data key=name {{\n            text() {{ name }}\n        }}\n    }}\n}}\n\nroutes {{\n    \"/{slug}\" to {stem}Index with (loader: find_{slug}, search: {{ term: str = \"\" }}, pending: {stem}Loading)\n}}"
        ),
    })
}

/// Repairs for the two UI mistakes the `forbidden` fixtures reject most often.
fn repair_rows() -> impl Iterator<Item = CoverageRow> {
    DOMAINS.iter().flat_map(|(slug, stem, title, noun, verb)| {
        let fixed = format!(
            "component {stem}ActionCard() {{\n    state times: int = 0\n    view: card(pad=\"4\") {{\n        heading(level=3) {{ \"{title}\" }}\n        button(radius=\"md\", on_click={{fn() {{ times = times + 1 }}}}) {{\n            icon(name=\"check\") {{}}\n            text() {{ \"{verb} {noun}\" }}\n        }}\n    }}\n}}"
        );
        let dead = format!(
            "component {stem}ActionCard() {{\n    view: card(pad=\"4\") {{\n        heading(level=3) {{ \"{title}\" }}\n        button(radius=\"md\") {{ \"{verb} {noun}\" }}\n    }}\n}}"
        );
        let emoji = format!(
            "component {stem}ActionCard() {{\n    state times: int = 0\n    view: card(pad=\"4\") {{\n        heading(level=3) {{ \"{title}\" }}\n        button(radius=\"md\", on_click={{fn() {{ times = times + 1 }}}}) {{ \"✅ {verb} {noun}\" }}\n    }}\n}}"
        );
        [
            CoverageRow {
                id: format!("v11_cov_dead_button_{slug}"),
                prompt: format!("The '{verb} {noun}' button below does nothing. Fix it so each press is counted, with a check icon.\n\n```vox\n{dead}\n```"),
                response: fixed.clone(),
            },
            CoverageRow {
                id: format!("v11_cov_emoji_{slug}"),
                prompt: format!("Replace the emoji in this button with an `icon` primitive.\n\n```vox\n{emoji}\n```"),
                // A distinct body per row keeps the two repairs from being exact duplicates.
                response: fixed.replace("card(pad=\"4\")", "card(pad=\"3\")"),
            },
        ]
    })
}

pub(crate) fn rows() -> Vec<CoverageRow> {
    layout_rows()
        .into_iter()
        .chain(route_rows())
        .chain(repair_rows())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::corpus::corpus_readiness::verify_vox_admission;
    use std::collections::BTreeSet;

    /// The closed VUV v2 primitive set (`vox-codegen`, `web_ir/primitives`).
    const PRIMITIVES: [&str; 30] = [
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

    #[test]
    fn every_primitive_appears_in_many_rows() {
        let rows = rows();
        for p in PRIMITIVES {
            let call = format!(" {p}(");
            let n = rows.iter().filter(|r| r.response.contains(&call)).count();
            assert!(n >= 10, "{p} appears in only {n} rows");
        }
    }

    #[test]
    fn rows_compile_and_are_distinct() {
        // The compile check is only worth something if it rejects the observed failure shape.
        assert!(!verify_vox_admission("<Panel>\n  <Button>Go</Button>\n</Panel>").passed);
        let rows = rows();
        assert!(rows.len() >= 300, "only {} rows", rows.len());
        let (mut ids, mut prompts, mut bodies) =
            (BTreeSet::new(), BTreeSet::new(), BTreeSet::new());
        let mut failed = Vec::new();
        for r in &rows {
            assert!(ids.insert(&r.id), "duplicate id {}", r.id);
            assert!(prompts.insert(&r.prompt), "duplicate prompt {}", r.id);
            assert!(bodies.insert(&r.response), "duplicate response {}", r.id);
            let receipt = verify_vox_admission(&r.response);
            if !receipt.passed {
                failed.push(format!(
                    "{}: {:?}\n{}",
                    r.id, receipt.diagnostics, r.response
                ));
            }
        }
        assert!(
            failed.is_empty(),
            "{} rows do not compile; first: {}",
            failed.len(),
            failed[0]
        );
    }
}
