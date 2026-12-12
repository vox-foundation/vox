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
    ("cycles", "Cycle", "Bike Rentals", "bicycle", "Check out"),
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
/// `%T` title, `%N` item noun, `%M` its plural, `%a` the noun with its article, `%V` action\n/// verb, `%v` the verb in lower case.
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
        "toolbar() {\n    button(on_click={fn() { toolbar_runs = toolbar_runs + 1 }}) { \"%V\" }\n    text() { str(toolbar_runs) }\n}",
        "a `toolbar` whose '%V' button counts its presses",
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
        "button(radius=\"md\", min_h=\"44px\", aria_pressed=starred, on_click={fn() { starred = not starred }}) {\n    icon(name=\"star\") {}\n    text() { \"Favorite this %N\" }\n}",
        "a 44px favorite button that shows a star `icon` and sets `aria_pressed`",
    ),
    (
        "badge",
        "",
        "row(wrap=true, gap=\"2\") {\n    badge() { \"New %N\" }\n    badge() { \"Popular\" }\n}",
        "two `badge` labels in a wrapping gap-2 `row`",
    ),
    (
        "avatar",
        "",
        "row(gap=\"2\") {\n    avatar() { \"AK\" }\n    text() { \"Keeper of each %N\" }\n}",
        "an `avatar` beside the person responsible in a gap-2 `row`",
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
        "row(gap=\"2\") {\n    switch(aria_label=\"Alerts for new %M\", aria_checked=alerts_on, on_click={fn() { alerts_on = not alerts_on }}) {}\n    if alerts_on {\n        text() { \"Alerts on\" }\n    } else {\n        text() { \"Alerts off\" }\n    }\n}",
        "a gap-2 `row` holding a `switch` labelled 'Alerts for new %M' that sets `aria_checked` and toggles alerts, then a line saying whether they are on",
    ),
    (
        "slider",
        "state level: int = 40",
        "slider(aria_label=\"Target for each %N\", bind=level)",
        "a `slider` labelled 'Target for each %N' bound to a target level",
    ),
    (
        "rotary_knob",
        "state dial: int = 3",
        "rotary_knob(aria_label=\"Dial for each %N\", bind=dial) {\n    text() { \"Dial\" }\n}",
        "a `rotary_knob` labelled 'Dial for each %N' bound to a dial setting",
    ),
    (
        "tabs",
        "state active_tab: str = \"today\"",
        "tabs() {\n    tab(aria_selected={active_tab == \"today\"}, on_click={fn() { active_tab = \"today\" }}) { \"Today\" }\n    tab(aria_selected={active_tab == \"later\"}, on_click={fn() { active_tab = \"later\" }}) { \"Later\" }\n}",
        "`tabs` offering a Today and a Later `tab`",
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
        "a `popover` holding a short explanation",
    ),
    (
        "dropdown_menu",
        "state menu_open: bool = false\nstate sort_by: str = \"name\"",
        "column() {\n    button(radius=\"md\", on_click={fn() { menu_open = not menu_open }}) { \"Sort\" }\n    if sort_by == \"date\" {\n        text(size=\"xs\") { \"Sorted by date\" }\n    } else {\n        text(size=\"xs\") { \"Sorted by name\" }\n    }\n    if menu_open {\n        dropdown_menu(z=\"popover\") {\n            button(on_click={fn() { sort_by = \"date\" }}) { \"By date\" }\n        }\n    }\n}",
        "a `dropdown_menu` for sorting that names the current sort order",
    ),
    (
        "dialog",
        "state confirm_open: bool = false",
        "column() {\n    button(radius=\"md\", on_click={fn() { confirm_open = true }}) { \"Remove the %N\" }\n    if confirm_open {\n        dialog(z=\"modal\") {\n            text() { \"Remove this %N for good?\" }\n            button(radius=\"md\", on_click={fn() { confirm_open = false }}) { \"Keep it\" }\n        }\n    }\n}",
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
        "data_table(aria_label=\"All %M\") {\n    row(gap=\"4\") {\n        text() { \"Name\" }\n        text() { \"Due\" }\n    }\n}",
        "a `data_table` labelled 'All %M' whose gap-4 header `row` names Name and Due columns",
    ),
    (
        "stat_kpi",
        "",
        "stat_kpi() {\n    text() { \"Open %N count\" }\n    heading(level=3) { \"12\" }\n}",
        "a `stat_kpi` showing the open count as a level-3 heading",
    ),
    (
        "sparkline",
        "",
        "sparkline(fill_parent=true) {\n    text() { \"Weekly %N activity\" }\n}",
        "a `sparkline` that fills its parent",
    ),
    (
        "area_chart",
        "",
        "area_chart(fill_parent=true) {\n    text() { \"Monthly %N totals\" }\n}",
        "an `area_chart` that fills its parent",
    ),
    (
        "terminal_well",
        "",
        "terminal_well() {\n    text() { \"Last %N sync: ok\" }\n}",
        "a `terminal_well` showing the last sync line",
    ),
    (
        "empty_state",
        "state added: int = 0",
        "if added > 0 {\n    text() { \"Added so far\" }\n    text() { str(added) }\n    button(on_click={fn() { added = added + 1 }}) { \"Add another\" }\n} else {\n    empty_state() {\n        text() { \"No %M yet\" }\n        button(on_click={fn() { added = added + 1 }}) { \"Add the first one\" }\n    }\n}",
        "an `empty_state` whose add button gives way to a running count",
    ),
    (
        "skeleton",
        "",
        "skeleton(w=\"full\", h=\"48px\", loading_fallback=true) {\n    text() { \"Loading %N list\" }\n}",
        "a 48px-tall, full-width loading `skeleton` marked as the loading fallback",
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
        "a text `input` (placeholder 'Name the %N') bound to a draft",
    ),
    (
        "textarea",
        "state notes: str = \"\"",
        "textarea(aria_label=\"Notes on this %N\", bind=notes)",
        "a notes `textarea` labelled 'Notes on this %N' bound to the notes",
    ),
    (
        "button_state",
        "state done_count: int = 0",
        "column(gap=\"2\") {\n    text() { str(done_count) }\n    button(radius=\"md\", on_click={fn() { done_count = done_count + 1 }}) { \"%V %a\" }\n}",
        "a counter driven by the '%V %a' button",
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
        "column() {\n    button(radius=\"md\", on_click={fn() { help_open = true }}) { \"Help\" }\n    if help_open {\n        modal(z=\"modal\") {\n            text() { \"How to %v %a\" }\n            button(radius=\"md\", on_click={fn() { help_open = false }}) { \"Close\" }\n        }\n    }\n}",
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
        "column() {\n    button(radius=\"md\", on_click={fn() { saved = true }}) { \"Save\" }\n    if saved {\n        toast(z=\"toast\") {\n            text() { \"Saved the %N\" }\n        }\n    }\n}",
        "a save button that raises a `toast`",
    ),
    (
        "list_loop",
        "",
        "column(gap=\"1\") {\n    for entry in items key=entry {\n        list_item() {\n            text() { entry }\n        }\n    }\n}",
        "a keyed list of the `items` passed in",
    ),
];

/// `(primitive with its article, opening call)` for the outer layout.
const SHELLS: [(&str, &str); 7] = [
    ("a `column`", "column(gap=\"4\", pad=\"4\")"),
    ("a `card`", "card(surface=\"slate\", pad=\"4\")"),
    ("a `panel`", "panel(surface=\"arcane\", pad=\"4\")"),
    (
        "an `app_shell`",
        "app_shell(surface=\"slate\", safe_area=\"all\")",
    ),
    ("a `dock_shell`", "dock_shell(surface=\"arcane\")"),
    ("a `split_pane`", "split_pane(gap=\"3\")"),
    ("a `scroll_area`", "scroll_area(pad=\"4\")"),
];

const PHRASINGS: [&str; 4] = [
    "Write a `.vox` component `%C` for %T with %A, laid out in %S.",
    "Build the `%C` screen (%T) in Vox: %S containing %A.",
    "In Vox VUV v2, author `%C`. Use %S and include %A. The page is about %T.",
    "I need a Vox component named `%C` for %T. It should have %A inside %S.",
];

type Domain = (
    &'static str,
    &'static str,
    &'static str,
    &'static str,
    &'static str,
);

/// Fills the `BLOCKS` placeholders for one domain.
fn fill(text: &str, (_, _, title, noun, verb): &Domain) -> String {
    let article = if noun.starts_with(['a', 'e', 'i', 'o', 'u']) {
        "an"
    } else {
        "a"
    };
    text.replace("%T", title)
        .replace("%M", &plural(noun))
        .replace("%a", &format!("{article} {noun}"))
        .replace("%N", noun)
        .replace("%V", verb)
        .replace("%v", &verb.to_lowercase())
}

fn indent(text: &str, by: usize) -> String {
    let pad = " ".repeat(by);
    text.lines()
        .map(|l| format!("{pad}{l}"))
        .collect::<Vec<_>>()
        .join("\n")
}

fn plural(noun: &str) -> String {
    match noun {
        "loaf" => "loaves".to_string(),
        "batch" => "batches".to_string(),
        _ => format!("{noun}s"),
    }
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
            let domain = &DOMAINS[(i * 7 + k) % DOMAINS.len()];
            let (slug, stem, title, _, _) = *domain;
            let (shell, open) = SHELLS[(i + k) % SHELLS.len()];
            let mut parts = vec![block];
            let other = (i + 1 + k * 3) % BLOCKS.len();
            if k % 2 == 1 && other != i {
                parts.push(&BLOCKS[other]);
            }
            let fill = |s: &str| fill(s, domain);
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
                .join(" as well as ");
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

/// The `BLOCKS` slugs used as bento tiles: dashboard primitives and inline controls. Overlays
/// (`dialog`, `sheet`, `toast`, ...), `list_loop` (it needs an `items` parameter), `bento_grid`
/// itself and page chrome (`surface_header`, `status_bar`) are left out, as are a few inline
/// blocks (`icon`, `combobox`, `tabs`, `button_state`, `conditional`).
const TILE_BLOCKS: [&str; 15] = [
    "stat_kpi",
    "sparkline",
    "area_chart",
    "toolbar",
    "badge",
    "avatar",
    "switch",
    "slider",
    "rotary_knob",
    "terminal_well",
    "empty_state",
    "data_table",
    "input",
    "textarea",
    "skeleton",
];

/// `(opening call, how the prompt asks for it)`; the first entry is a bare grid.
const BENTO_WRAPPERS: [(&str, &str); 4] = [
    ("", ""),
    (
        "column(gap=\"4\", pad=\"4\")",
        "a `column` (gap 4, padding 4)",
    ),
    ("scroll_area(pad=\"4\")", "a `scroll_area` (padding 4)"),
    (
        "app_shell(surface=\"slate\", safe_area=\"all\")",
        "an `app_shell` on the `slate` surface, inset for all safe areas",
    ),
];

const BENTO_SCREENS: [&str; 4] = ["Overview", "Dashboard", "Home", "Insights"];

/// `(cols, top-level cards)`: every grid fills its rows.
const BENTO_GRIDS: [(usize, usize); 5] = [(3, 3), (2, 4), (4, 4), (3, 6), (2, 6)];

const BENTO_PHRASINGS: [&str; 4] = [
    "Write a Vox component `%C` for %T: %G that gives one `bento_card` each to %A.%X",
    "Build `%C` in Vox VUV v2 for %T. Use %G and give each of these its own `bento_card`: %A.%X",
    "Lay out %T as a bento in Vox: component `%C`, %G holding one `bento_card` each for %A.%X",
    "I need a Vox bento view named `%C` for %T. It is %G with one `bento_card` for each of these: %A.%X",
];

/// Seeded Fisher-Yates shuffle (splitmix-style mixing).
fn shuffle<T>(items: &mut [T], seed: &mut u64) {
    for i in (1..items.len()).rev() {
        *seed = seed.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = *seed;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z ^= z >> 31;
        items.swap(i, (z % (i as u64 + 1)) as usize);
    }
}

/// `n` distinct tile slugs for row `r`: the least-used tiles so far (`used` counts per
/// `TILE_BLOCKS` index), ties and order broken by a seeded shuffle.
fn pick_tiles(r: usize, n: usize, used: &mut [usize; TILE_BLOCKS.len()]) -> Vec<&'static str> {
    let mut seed = r as u64 + 1;
    let mut order: Vec<usize> = (0..TILE_BLOCKS.len()).collect();
    shuffle(&mut order, &mut seed);
    order.sort_by_key(|&i| used[i]);
    order.truncate(n);
    shuffle(&mut order, &mut seed);
    order
        .into_iter()
        .map(|i| {
            used[i] += 1;
            TILE_BLOCKS[i]
        })
        .collect()
}

fn block(slug: &str) -> &'static (&'static str, &'static str, &'static str, &'static str) {
    BLOCKS
        .iter()
        .find(|b| b.0 == slug)
        .expect("tile slug is a BLOCKS slug")
}

fn and_list(items: &[String]) -> String {
    match items {
        [] => String::new(),
        [one] => one.clone(),
        [rest @ .., last] => format!("{} and {last}", rest.join(", ")),
    }
}

/// `a; b; and c`: the tile asks carry their own commas and `and`s.
fn semi_list(items: &[String]) -> String {
    match items {
        [rest @ .., last] if !rest.is_empty() => format!("{}; and {last}", rest.join("; ")),
        _ => and_list(items),
    }
}

/// Bento screens: four per domain, rotating tiles, grid and card props, wrapper and nesting.
fn bento_rows() -> Vec<CoverageRow> {
    let mut out = Vec::new();
    let mut used = [0; TILE_BLOCKS.len()];
    for (d, domain) in DOMAINS.iter().enumerate() {
        let (slug, stem, title, _, _) = *domain;
        for (s, screen) in BENTO_SCREENS.iter().enumerate() {
            let r = d * BENTO_SCREENS.len() + s;
            let fill = |t: &str| fill(t, domain);
            let (cols, top) = BENTO_GRIDS[(r / 2) % BENTO_GRIDS.len()];
            let nested = r % 5 < 2;
            // A nested card holds two tiles, so it adds one tile beyond the top-level cards.
            let n = top + usize::from(nested);
            let tiles: Vec<_> = pick_tiles(r, n, &mut used).into_iter().map(block).collect();
            let gap = ["2", "3", "4", "6"][r % 4];
            let motion = ["", "subtle", "reduced_safe"][(r / 2) % 3];
            let surface = ["", "card", "card.elevated", "elevated"][(r / 4 + r) % 4];
            let pad = ["3", "4", "5"][(d + s) % 3];
            let radius = ["md", "lg", "xl"][(d + 2 * s) % 3];
            let mut card = format!("pad=\"{pad}\", radius=\"{radius}\"");
            if !surface.is_empty() {
                card = format!("surface=\"{surface}\", {card}");
            }
            let (wrap, wrap_ask) = BENTO_WRAPPERS[(r / 5) % BENTO_WRAPPERS.len()];
            let header = !wrap.is_empty() && r.is_multiple_of(2);

            let tile = |t: &(&str, &str, &str, &str)| {
                format!("bento_card({card}) {{\n{}\n}}", indent(&fill(t.2), 4))
            };
            let split = if nested { n - 2 } else { n };
            let mut cards: Vec<_> = tiles[..split].iter().map(|t| tile(t)).collect();
            if nested {
                let inner = tiles[split..]
                    .iter()
                    .map(|t| indent(&tile(t), 4))
                    .collect::<Vec<_>>()
                    .join("\n");
                cards.push(format!(
                    "bento_card({card}) {{\n    bento_grid(cols=2, gap=\"2\") {{\n{}\n    }}\n}}",
                    indent(&inner, 4)
                ));
            }
            let motion_attr = if motion.is_empty() {
                String::new()
            } else {
                format!(", motion=\"{motion}\"")
            };
            let mut grid = format!(
                "bento_grid(cols={cols}, gap=\"{gap}\"{motion_attr}) {{\n{}\n}}",
                indent(&cards.join("\n"), 4)
            );
            if header {
                grid = format!("{}\n{grid}", fill(block("surface_header").2));
            }
            let view = if wrap.is_empty() {
                indent(&grid, 4).trim_start().to_string()
            } else {
                format!("{wrap} {{\n{}\n    }}", indent(&grid, 8))
            };

            let grid_ask = if motion.is_empty() {
                format!("a {cols}-column `bento_grid` (gap {gap})")
            } else {
                format!("a {cols}-column `bento_grid` (gap {gap}, `{motion}` motion)")
            };
            let mut extra = String::new();
            if nested {
                extra.push_str(
                    " Put the last two tiles in a nested two-column `bento_grid` (gap 2) inside one more `bento_card`.",
                );
            }
            let mut props = vec![format!("padding {pad}"), format!("radius `{radius}`")];
            if !surface.is_empty() {
                props.push(format!("the `{surface}` surface"));
            }
            extra.push_str(&format!(" Every card has {}.", and_list(&props)));
            if !wrap.is_empty() {
                extra.push_str(&format!(" Wrap everything in {wrap_ask}"));
                if header {
                    extra.push_str(&format!(
                        ", with {} above the grid",
                        fill(block("surface_header").3)
                    ));
                }
                extra.push('.');
            }
            let asks: Vec<_> = tiles.iter().map(|t| fill(t.3)).collect();
            let states: String = tiles
                .iter()
                .flat_map(|t| t.1.lines())
                .map(|l| format!("    {l}\n"))
                .collect();
            let name = format!("{stem}{screen}Tiles");
            out.push(CoverageRow {
                id: format!("v11_cov_bento_layout_{}_{slug}", screen.to_lowercase()),
                prompt: BENTO_PHRASINGS[r % BENTO_PHRASINGS.len()]
                    .replace("%C", &name)
                    .replace("%T", title)
                    .replace("%G", &grid_ask)
                    .replace("%A", &semi_list(&asks))
                    .replace("%X", &extra),
                response: format!("component {name}() {{\n{states}    view: {view}\n}}"),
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

/// Route search schemas: `(name, type, default, value used by links and buttons)` per field.
const SEARCHES: [&[(&str, &str, &str, &str)]; 6] = [
    &[
        ("term", "str", "\"\"", "\"new\""),
        ("shelf", "int", "1", "3"),
    ],
    &[
        ("status", "str", "\"open\"", "\"closed\""),
        ("max_rows", "int", "20", "60"),
    ],
    &[("archived", "bool", "false", "true")],
    &[("owner", "str", "\"anyone\"", "\"me\"")],
    &[
        ("region", "str", "\"north\"", "\"south\""),
        ("newest", "bool", "true", "false"),
    ],
    &[("min_count", "int", "0", "5")],
];

/// Ways to list `data`, as `(markup, what the prompt asks for)`.
const LISTINGS: [(&str, &str); 3] = [
    (
        "for name in data key=name {\n    text() { name }\n}",
        "a `text` per item",
    ),
    (
        "list() {\n    for name in data key=name {\n        list_item() { text() { name } }\n    }\n}",
        "a `list`",
    ),
    (
        "row(wrap=true, gap=\"2\") {\n    for name in data key=name {\n        badge() { name }\n    }\n}",
        "wrapping `badge` chips",
    ),
];

const FRAMEWORK_KINDS: [&str; 7] = [
    "link",
    "navigate",
    "cache",
    "auth",
    "mutate",
    "cache_mutate",
    "live",
];

const FRAMEWORK_PHRASINGS: [&str; 3] = [
    "Write a `.vox` file for %T: %A.",
    "In Vox VUV v2, build %T with %A.",
    "%T needs %A. Write the Vox source.",
];

/// Framework features (typed search routes, caching, auth, mutations, live queries), each in 12
/// domains. The `recipes` domain is skipped because `/recipes` is a held-out eval route.
fn framework_rows() -> Vec<CoverageRow> {
    let domains: Vec<_> = DOMAINS.iter().filter(|d| d.0 != "recipes").collect();
    let mut out = Vec::new();
    for (f, kind) in FRAMEWORK_KINDS.iter().enumerate() {
        for k in 0..12 {
            let domain = domains[(f * 5 + k) % domains.len()];
            let (slug, stem, title, noun, _) = *domain;
            let many = plural(noun);
            let search = SEARCHES[(f + k) % SEARCHES.len()];
            let (listing, listing_ask) = LISTINGS[(f + k) % LISTINGS.len()];
            let join = |each: &dyn Fn(&(&str, &str, &str, &str)) -> String| {
                search.iter().map(each).collect::<Vec<_>>().join(", ")
            };
            let params = join(&|s| format!("{}: {}", s.0, s.1));
            let schema = join(&|s| format!("{}: {} = {}", s.0, s.1, s.2));
            let values = join(&|s| format!("{}: {}", s.0, s.3));
            let ttl = ["20s", "75s", "3m", "10m"][k % 4];
            // Links and buttons need a declared route; the other kinds have one half the time.
            let searched = matches!(*kind, "link" | "navigate");
            let routed = searched || (*kind != "live" && k % 2 == 0);
            let fallbacks = *kind == "link" || (routed && k % 4 == 0);

            let screen = format!("{stem}{}", camel(kind));
            let query = format!("{}_{slug}", ["list", "fetch", "load"][k % 3]);
            let change = format!("add_{noun}");
            let args = if searched { params.as_str() } else { "" };
            let cache = format!("@cache(ttl: \"{ttl}\", tags: [\"{slug}\"]");
            let sample =
                format!("query {query}({args}) to list[str] {{\n    return [\"First {noun}\"]\n}}");
            let mutation = |extra: &str| {
                format!(
                    "\n\nmutation(invalidates: [{query}]) {change}(label: str) to Result[str] {{\n{extra}    return Ok(label)\n}}"
                )
            };
            let form = format!(
                "input(placeholder=\"New {noun}\", bind=draft)\nbutton(radius=\"md\", on_click={{fn() {{ {change}(draft) }}}}) {{ \"Add {noun}\" }}\n"
            );
            let form_ask = format!(
                "a `mutation(invalidates: [{query}]) {change}(label: str) to Result[str]`, and a `{screen}` view with an input and an 'Add {noun}' button that calls the mutation above {listing_ask}"
            );

            // `(data layer, state, markup before the listing, markup after it, ask)`.
            let (data, state, before, after, mut ask) = match *kind {
                "link" => (
                    sample,
                    "",
                    String::new(),
                    format!("\nlink(to=\"/{slug}\", search={{ {values} }}) {{ \"More {many}\" }}"),
                    format!(
                        "a `query {query}({params}) to list[str]`, and a `{screen}` view showing {listing_ask} and a typed `link(search=...)` labelled 'More {many}' to `{{ {values} }}`"
                    ),
                ),
                "navigate" => (
                    sample,
                    "",
                    format!(
                        "button(radius=\"md\", on_click={{fn() {{ navigate(\"/{slug}\", {{ {values} }}) }}}}) {{ \"Change filter\" }}\n"
                    ),
                    String::new(),
                    format!(
                        "a `query {query}({params}) to list[str]`, and a `{screen}` view showing {listing_ask} under a 'Change filter' button that calls `navigate` with `{{ {values} }}`"
                    ),
                ),
                "cache" => (
                    format!("{cache})\n{sample}"),
                    "",
                    String::new(),
                    String::new(),
                    format!(
                        "a public `@cache(ttl: \"{ttl}\", tags: [\"{slug}\"])` query `{query}`, and a `{screen}` view showing {listing_ask}"
                    ),
                ),
                "auth" => (
                    format!("{cache}, vary: [\"user\"])\n@auth(\"jwt\")\n{sample}"),
                    "",
                    String::new(),
                    String::new(),
                    format!(
                        "a signed-in user's `{query}` query with `@auth(\"jwt\")` and `@cache(ttl: \"{ttl}\", tags: [\"{slug}\"], vary: [\"user\"])` so no user sees another's data, and a `{screen}` view showing {listing_ask}"
                    ),
                ),
                "mutate" => (
                    format!("{sample}{}", mutation("")),
                    "    state draft: str = \"\"\n",
                    form,
                    String::new(),
                    format!("a `query {query}`, {form_ask}"),
                ),
                "cache_mutate" => (
                    format!(
                        "{cache})\n{sample}{}",
                        mutation(&format!("    invalidate_tag(\"{slug}\")\n"))
                    ),
                    "    state draft: str = \"\"\n",
                    form,
                    String::new(),
                    format!(
                        "a `@cache(ttl: \"{ttl}\", tags: [\"{slug}\"])` query `{query}`, {form_ask}. The mutation also invalidates the `{slug}` tag"
                    ),
                ),
                "live" => {
                    out.push(CoverageRow {
                        id: format!("v11_cov_fw_live_{slug}"),
                        prompt: FRAMEWORK_PHRASINGS[k % FRAMEWORK_PHRASINGS.len()]
                            .replace("%T", title)
                            .replace(
                                "%A",
                                &format!(
                                    "a `@live` query `watch_{slug}({}: {}) to Stream[str]` and a `{screen}` view with a pause button that shows whether updates are paused",
                                    search[0].0, search[0].1
                                ),
                            ),
                        response: format!(
                            "@live\nquery watch_{slug}({}: {}) to Stream[str] {{\n    return [\"{noun}:updated\"]\n}}\n\ncomponent {screen}() {{\n    state paused: bool = false\n    view: {} {{\n        heading(level=3) {{ \"{title}\" }}\n        button(radius=\"md\", on_click={{fn() {{ paused = not paused }}}}) {{ \"Pause updates\" }}\n        if paused {{\n            badge() {{ \"Paused\" }}\n        }} else {{\n            badge() {{ \"Live\" }}\n        }}\n    }}\n}}",
                            search[0].0,
                            search[0].1,
                            ["column(gap=\"3\")", "card(pad=\"4\")", "terminal_well(pad=\"4\")"][k % 3]
                        ),
                    });
                    continue;
                }
                other => unreachable!("framework kind {other}"),
            };

            let mut response = data;
            if fallbacks {
                let failed = ["empty_state()", "card(pad=\"4\")"][k / 2 % 2];
                response.push_str(&format!(
                    "\n\ncomponent {stem}Waiting() {{\n    view: skeleton(w=\"full\", h=\"{}px\", loading_fallback=true) {{ text() {{ \"Fetching {many}\" }} }}\n}}\n\ncomponent {stem}Offline() {{\n    view: {failed} {{ text() {{ \"Could not load {many}\" }} }}\n}}",
                    40 + 8 * (k % 4)
                ));
            }
            response.push_str(&format!(
                "\n\ncomponent {screen}(data: list[str]) {{\n{state}    view: column(gap=\"3\", pad=\"4\") {{\n        heading(level=2) {{ \"{title}\" }}\n{}\n    }}\n}}",
                indent(&format!("{before}{listing}{after}"), 8)
            ));
            if routed {
                let mut with = format!("loader: {query}");
                ask.push_str(&format!(". Route it at `/{slug}`"));
                if searched {
                    with.push_str(&format!(", search: {{ {schema} }}"));
                    ask.push_str(&format!(" with search `{{ {schema} }}`"));
                }
                if fallbacks {
                    with.push_str(&format!(", pending: {stem}Waiting, error: {stem}Offline"));
                    ask.push_str(&format!(
                        ", a pending skeleton `{stem}Waiting` and an error view `{stem}Offline`"
                    ));
                }
                response.push_str(&format!(
                    "\n\nroutes {{\n    \"/{slug}\" to {screen} with ({with})\n}}"
                ));
            }
            out.push(CoverageRow {
                id: format!("v11_cov_fw_{kind}_{slug}"),
                prompt: FRAMEWORK_PHRASINGS[k % FRAMEWORK_PHRASINGS.len()]
                    .replace("%T", title)
                    .replace("%A", &ask),
                response,
            });
        }
    }
    out
}

/// Repairs for the two UI mistakes the `forbidden` fixtures reject most often.
fn repair_rows() -> impl Iterator<Item = CoverageRow> {
    DOMAINS.iter().flat_map(|(slug, stem, title, noun, verb)| {
        let fixed = format!(
            "component {stem}ActionCard() {{\n    state times: int = 0\n    view: card(pad=\"4\") {{\n        heading(level=3) {{ \"{title}\" }}\n        button(radius=\"md\", on_click={{fn() {{ times = times + 1 }}}}) {{\n            icon(name=\"check\") {{}}\n            text() {{ \"{verb} {noun}\" }}\n        }}\n        text(size=\"xs\") {{ str(times) }}\n    }}\n}}"
        );
        let dead = format!(
            "component {stem}ActionCard() {{\n    view: card(pad=\"4\") {{\n        heading(level=3) {{ \"{title}\" }}\n        button(radius=\"md\") {{ \"{verb} {noun}\" }}\n    }}\n}}"
        );
        let emoji = format!(
            "component {stem}ActionCard() {{\n    state times: int = 0\n    view: card(pad=\"4\") {{\n        heading(level=3) {{ \"{title}\" }}\n        button(radius=\"md\", on_click={{fn() {{ times = times + 1 }}}}) {{ \"✅ {verb} {noun}\" }}\n        text(size=\"xs\") {{ str(times) }}\n    }}\n}}"
        );
        [
            CoverageRow {
                id: format!("v11_cov_dead_button_{slug}"),
                prompt: format!("The '{verb} {noun}' button below does nothing. Fix it so each press is counted and the count shows below it, and give it a check icon.\n\n```vox\n{dead}\n```"),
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
        .chain(bento_rows())
        .chain(route_rows())
        .chain(framework_rows())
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
    fn framework_features_appear_in_many_rows() {
        let rows = rows();
        let fw: Vec<_> = rows
            .iter()
            .filter(|r| r.id.starts_with("v11_cov_fw_"))
            .collect();
        for feature in [
            "@cache(ttl: ",
            "vary: [\"user\"]",
            "@auth(\"jwt\")",
            "@live\n",
            "mutation(invalidates: [",
            "invalidate_tag(",
            "link(to=\"/",
            "navigate(\"/",
            "pending: ",
            "error: ",
        ] {
            let n = fw.iter().filter(|r| r.response.contains(feature)).count();
            assert!(n >= 10, "`{feature}` appears in only {n} framework rows");
        }
        let searches: BTreeSet<_> = fw
            .iter()
            .filter_map(|r| r.response.split_once("search: {")?.1.split_once('}'))
            .map(|x| x.0)
            .collect();
        assert!(searches.len() >= 5, "search schemas {searches:?}");
        for r in &fw {
            // `/recipes` is a route in the held-out eval set.
            assert!(!r.response.contains("recipes"), "{} uses recipes", r.id);
            // A cached query behind auth must vary by user.
            assert_eq!(
                r.response.contains("@auth("),
                r.response.contains("vary: ["),
                "{}",
                r.id
            );
            // The features the answer uses are the features the prompt asks for.
            for (feature, ask) in [
                ("@cache(", "`@cache("),
                ("@auth(", "`@auth("),
                ("@live", "`@live`"),
                ("mutation(", "`mutation(invalidates: "),
                ("link(to=", "`link"),
                ("navigate(", "`navigate`"),
                ("search: {", "search `{"),
                ("pending: ", "pending"),
                ("error: ", "error"),
                ("routes {", "Route it at `/"),
            ] {
                assert_eq!(
                    r.response.contains(feature),
                    r.prompt.contains(ask),
                    "{}: `{feature}` prompt/response",
                    r.id
                );
            }
        }
    }

    #[test]
    fn bento_layouts_are_many_and_varied() {
        let rows = rows();
        let bento: Vec<_> = rows
            .iter()
            .filter(|r| r.id.starts_with("v11_cov_bento_layout_"))
            .collect();
        assert!(
            (60..=90).contains(&bento.len()),
            "{} bento layout rows",
            bento.len()
        );
        let mut cols = BTreeSet::new();
        let mut skeletons = std::collections::BTreeMap::<String, usize>::new();
        let mut tile_sets = std::collections::BTreeMap::<Vec<&str>, usize>::new();
        let mut successors = std::collections::BTreeMap::<&str, BTreeSet<&str>>::new();
        for r in &bento {
            let (head, grid) = r
                .response
                .split_once("bento_grid(cols=")
                .unwrap_or_else(|| panic!("{} has no bento_grid(cols=", r.id));
            let digits: String = grid.chars().take_while(char::is_ascii_digit).collect();
            let n_cols = digits.parse::<usize>().expect("numeric cols");
            cols.insert(n_cols);
            // Direct children only: lines one indent level below the outer grid's line.
            let line = head.rsplit('\n').next().unwrap_or(head);
            let grid_indent = line.len() - line.trim_start().len();
            let child = format!("\n{}bento_card(", " ".repeat(grid_indent + 4));
            let cards = grid.matches(&child).count();
            assert!(
                cards >= 3 && cards.is_multiple_of(n_cols),
                "{} has {cards} top-level bento_card tiles in {n_cols} columns",
                r.id
            );
            assert!(
                !r.response.contains("Bento()"),
                "{} reuses the bench's Bento suffix",
                r.id
            );
            // Tiles asked for and tiles rendered match in both directions.
            let mut order: Vec<(usize, &str)> = Vec::new();
            for t in TILE_BLOCKS {
                let asked = r.prompt.contains(&format!("`{t}`"));
                let at = r.response.find(&format!(" {t}("));
                assert_eq!(asked, at.is_some(), "{} tile `{t}` prompt/response", r.id);
                if let Some(at) = at {
                    order.push((at, t));
                }
            }
            order.sort();
            let seq: Vec<&str> = order.iter().map(|x| x.1).collect();
            for w in seq.windows(2) {
                successors.entry(w[0]).or_default().insert(w[1]);
            }
            let mut set = seq.clone();
            set.sort();
            *tile_sets.entry(set).or_default() += 1;
            // Every card sets exactly the props the prompt's card sentence asks for.
            let asked = r
                .prompt
                .split_once(" Every card has ")
                .map(|x| {
                    x.1.split_once(". ")
                        .map_or(x.1.trim_end_matches('.'), |y| y.0)
                })
                .unwrap_or_else(|| panic!("{} asks for no card props", r.id));
            let mut want = BTreeSet::new();
            for part in asked.split(", ").flat_map(|p| p.split(" and ")) {
                let tick = |p: &str| p.split('`').nth(1).expect("ticked value").to_string();
                want.insert(match part {
                    p if p.starts_with("padding ") => ("pad", p["padding ".len()..].to_string()),
                    p if p.starts_with("radius ") => ("radius", tick(p)),
                    p if p.ends_with(" surface") => ("surface", tick(p)),
                    p => panic!("{}: unknown card prop '{p}'", r.id),
                });
            }
            let mut n_cards = 0;
            for card in r.response.split("bento_card(").skip(1) {
                n_cards += 1;
                let got: BTreeSet<_> = attrs(card.split_once(')').expect("card attrs").0)
                    .into_iter()
                    .map(|(k, v)| (k, v.trim_matches('"').to_string()))
                    .collect();
                assert_eq!(got, want, "{} card props", r.id);
            }
            assert!(n_cards >= cards, "{} has {n_cards} cards", r.id);
            for sentence in r.prompt.split(". ") {
                assert!(
                    sentence.matches(" with ").count() <= 1,
                    "{}: '{sentence}'",
                    r.id
                );
            }
            // Every wrapper in the response must be one the prompt asked for.
            for w in ["app_shell", "surface_header", "scroll_area", "column"] {
                if r.response.contains(&format!("{w}(")) {
                    assert!(r.prompt.contains(&format!("`{w}`")), "{} adds `{w}`", r.id);
                }
            }
            *skeletons.entry(skeleton(&r.response)).or_default() += 1;
        }
        assert!(cols.len() >= 3, "bento column counts {cols:?}");
        assert!(
            tile_sets.len() >= 40,
            "{} distinct tile sets",
            tile_sets.len()
        );
        let reused = tile_sets.values().max().copied().unwrap_or(0);
        assert!(reused <= 3, "one tile set is used {reused} times");
        for (t, next) in &successors {
            assert!(next.len() >= 3, "`{t}` is only followed by {next:?}");
        }
        assert!(
            skeletons.len() >= 12,
            "only {} distinct bento skeletons",
            skeletons.len()
        );
        let most = skeletons.values().max().copied().unwrap_or(0);
        assert!(
            most * 100 <= bento.len() * 15,
            "one skeleton covers {most} of {} bento rows",
            bento.len()
        );
    }

    /// `key=value` attributes of a call's argument text, in order (`on_click` skipped).
    fn attrs(args: &str) -> Vec<(&str, &str)> {
        let mut out = Vec::new();
        for (i, _) in args.match_indices('=') {
            let (before, after) = (&args[..i], &args[i + 1..]);
            if after.starts_with('=') || before.ends_with(['=', '!', '<', '>']) {
                continue;
            }
            let key_at = before
                .rfind(|c: char| !(c.is_ascii_alphanumeric() || c == '_'))
                .map_or(0, |j| j + 1);
            let key = &before[key_at..];
            if key.is_empty() || key == "on_click" {
                continue;
            }
            let end = if let Some(rest) = after.strip_prefix('"') {
                rest.find('"').map(|j| j + 2)
            } else {
                after.find([',', ')', ' '])
            };
            out.push((key, &after[..end.unwrap_or(after.len())]));
        }
        out
    }

    /// Identifiers the view reads: string literals, handler bodies and attribute keys removed.
    fn read_idents(view: &str) -> BTreeSet<&str> {
        let mut out = BTreeSet::new();
        let mut in_str = false;
        let mut handler = 0usize;
        let mut start = None;
        let bytes = view.as_bytes();
        for (i, &c) in bytes.iter().enumerate() {
            if view[i..].starts_with("on_click={") {
                handler = 1;
            }
            let word = c.is_ascii_alphanumeric() || c == b'_';
            if word && start.is_none() && !in_str {
                start = Some(i);
            }
            if !word && let Some(s) = start.take() {
                let is_key = c == b'=' && bytes.get(i + 1) != Some(&b'=');
                if handler == 0 && !is_key {
                    out.insert(&view[s..i]);
                }
            }
            match c {
                b'"' => in_str = !in_str,
                b'{' if handler > 0 && !in_str => handler += 1,
                b'}' if handler > 1 && !in_str => {
                    handler -= 1;
                    if handler == 1 {
                        handler = 0;
                    }
                }
                _ => {}
            }
        }
        out
    }

    #[test]
    fn read_idents_skips_handlers_keys_and_strings() {
        let view = "heading(level=3) { \"level\" } button(on_click={fn() { hit = hit + 1 }}) { str(n) } if a == \"x\" {}";
        let got: Vec<_> = read_idents(view).into_iter().collect();
        assert_eq!(got, ["3", "a", "button", "heading", "if", "n", "str"]);
        assert_eq!(
            attrs("pad=\"3\", radius=\"md\", bind=x"),
            [("pad", "\"3\""), ("radius", "\"md\""), ("bind", "x")]
        );
    }

    #[test]
    fn views_read_their_state_and_label_in_sentence_case() {
        for r in rows() {
            let (decls, view) = r.response.split_once("view:").unwrap_or(("", ""));
            let reads = read_idents(view);
            for decl in decls
                .lines()
                .filter_map(|l| l.trim().strip_prefix("state "))
            {
                let name = decl.split_once(':').expect("typed state").0;
                assert!(reads.contains(name), "{}: state {name} is never read", r.id);
            }
            for label in r
                .response
                .split("{ \"")
                .skip(1)
                .chain(r.response.split("aria_label=\"").skip(1))
            {
                let first = label.chars().next().unwrap_or('X');
                assert!(
                    !first.is_ascii_lowercase(),
                    "{}: label '{}'",
                    r.id,
                    &label[..20.min(label.len())]
                );
            }
        }
        // The switch reports its state and keeps its text out of the 24x44 pill.
        let switch = block("switch").2;
        assert!(switch.contains("aria_checked=alerts_on"), "{switch}");
        assert!(switch.contains("}}) {}\n"), "{switch}");
        // The empty state's count keeps growing after the first add.
        let added = block("empty_state")
            .2
            .split_once("} else {")
            .expect("two branches")
            .0;
        assert!(added.contains("added = added + 1"), "{added}");
    }

    #[test]
    fn tile_attributes_are_all_asked_for() {
        for t in TILE_BLOCKS {
            let b = block(t);
            for domain in &DOMAINS {
                let (markup, ask) = (fill(b.2, domain), fill(b.3, domain));
                for (k, v) in attrs(&markup) {
                    let s = v.trim_matches('"');
                    let phrase = match k {
                        "aria_label" | "placeholder" => format!("'{s}'"),
                        "gap" => format!("gap-{s}"),
                        "level" => format!("level-{s}"),
                        "h" => format!("{s}-tall"),
                        "w" if s == "full" => "full-width".to_string(),
                        "wrap" => "wrapping".to_string(),
                        "fill_parent" => "fills its parent".to_string(),
                        "loading_fallback" => "loading fallback".to_string(),
                        "bind" => "bound to".to_string(),
                        "aria_checked" => "`aria_checked`".to_string(),
                        _ => panic!("{t}: no prompt phrase for `{k}={v}`"),
                    };
                    assert!(ask.contains(&phrase), "{t}: `{k}={v}` not asked in '{ask}'");
                }
            }
        }
    }

    #[test]
    fn bento_tile_usage_is_balanced() {
        let rows = rows();
        let mut used = std::collections::BTreeMap::<&str, usize>::new();
        for r in rows
            .iter()
            .filter(|r| r.id.starts_with("v11_cov_bento_layout_"))
        {
            for t in TILE_BLOCKS {
                if r.response.contains(&format!(" {t}(")) {
                    *used.entry(t).or_default() += 1;
                }
            }
        }
        assert_eq!(used.len(), TILE_BLOCKS.len(), "{used:?}");
        let max = used.values().max().copied().unwrap_or(0);
        let min = used.values().min().copied().unwrap_or(0);
        assert!(max * 10 <= min * 11, "tile usage {min}..{max}: {used:?}");
    }

    /// The view with string literals, digits and the component name removed.
    fn skeleton(response: &str) -> String {
        let body = response.split_once('(').map_or(response, |x| x.1);
        let mut out = String::new();
        let mut in_str = false;
        for c in body.chars() {
            match c {
                '"' => in_str = !in_str,
                _ if in_str || c.is_ascii_digit() || c.is_whitespace() => {}
                _ => out.push(c),
            }
        }
        out
    }

    #[test]
    fn skeleton_ignores_names_strings_and_numbers() {
        let a = "component A() {\n    view: bento_grid(cols=2, gap=\"3\") { text() { \"x\" } }\n}";
        let b =
            "component Bb() {\n    view: bento_grid(cols=12, gap=\"4\") { text() { \"yy\" } }\n}";
        assert_eq!(skeleton(a), skeleton(b));
        assert_ne!(skeleton(a), skeleton(&a.replace("text()", "badge()")));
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
