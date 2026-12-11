//! The RN target must emit lifecycle hooks (`on mount`, effects) — previously
//! it dropped them, so a component that loaded data in `on mount:` rendered its
//! initial state forever. Async `@query`/`@mutation` calls in those bodies must
//! be awaited inside a fire-and-forget async IIFE (a `useEffect` callback can't
//! be async).

use vox_codegen::codegen_ts::CodegenOptions;
use vox_compiler::{hir::lower_module, lexer::cursor::lex, parser::parse};
use vox_rn_codegen::generate_rn;

fn rn_component(src: &str, component: &str) -> String {
    let m = parse(lex(src)).expect("parse");
    let hir = lower_module(&m);
    let out = generate_rn(&hir, &CodegenOptions::default()).expect("rn emit");
    let target = format!("{component}.tsx");
    out.files
        .into_iter()
        .find(|(name, _)| name == &target)
        .unwrap_or_else(|| panic!("no {target} emitted; files: see emit"))
        .1
}

const SRC: &str = r#"
query load_count() to int { return 0 }

component Dashboard() {
    state total: int = 0
    on mount: {
        total = load_count()
    }
    view: column {
        text { "Total: " + str(total) }
    }
}
"#;

#[test]
fn rn_emits_on_mount_useeffect() {
    let tsx = rn_component(SRC, "Dashboard");
    assert!(
        tsx.contains("useEffect(() => {"),
        "RN must emit a useEffect for `on mount`; got:\n{tsx}"
    );
    assert!(
        tsx.lines()
            .any(|l| l.contains("from \"react\"") && l.contains("useEffect")),
        "RN must import useEffect from react; got:\n{tsx}"
    );
}

#[test]
fn rn_on_mount_awaits_async_endpoint_in_iife() {
    let tsx = rn_component(SRC, "Dashboard");
    assert!(
        tsx.contains("set_total(await load_count())"),
        "async endpoint call in on-mount must be awaited; got:\n{tsx}"
    );
    assert!(
        tsx.contains("async () =>"),
        "awaited body must run in an async IIFE; got:\n{tsx}"
    );
}

const FIRE_FORGET_SRC: &str = r#"
mutation record_event(kind: str) to Result[str] { return Ok("x") }

component Logger() {
    state n: int = 0
    view: column(raw_class="root") {
        button(on_click={fn() {
            let _ = record_event("mood")
            n = n + 1
        }}) {
            "Log"
        }
    }
}
"#;

#[test]
fn rn_fire_and_forget_endpoint_call_is_catch_guarded() {
    // A discarded, un-awaited endpoint call in an RN handler must not become an
    // unhandled promise rejection (the live "tap → white screen / log error"
    // bug). It is wrapped in `.catch(...)`.
    let tsx = rn_component(FIRE_FORGET_SRC, "Logger");
    assert!(
        tsx.contains(".catch("),
        "fire-and-forget endpoint call must be catch-guarded; got:\n{tsx}"
    );
    assert!(
        !tsx.contains("const _ = record_event"),
        "discarded endpoint call must not emit a dead `const _ =` promise; got:\n{tsx}"
    );
}

const NAV_SRC: &str = r#"
component Menu() {
    view: row(raw_class="nav") {
        link(href="/timeline") { "Timeline" }
    }
}
"#;

const ROW_SRC: &str = r#"
component Bar() {
    view: column(raw_class="root") {
        row(raw_class="actions") {
            button(on_click={fn() {}}) { "A" }
            button(on_click={fn() {}}) { "B" }
        }
        row(raw_class="nav", scroll="horizontal") {
            link(href="/a") { "A" }
            link(href="/b") { "B" }
        }
    }
}
"#;

#[test]
fn rn_row_wraps_by_default_and_scroll_opts_into_scrollview() {
    let tsx = rn_component(ROW_SRC, "Bar");
    // Bare `row` cannot overflow: its style wraps.
    assert!(
        tsx.contains("flexWrap: \"wrap\""),
        "default row must wrap; got:\n{tsx}"
    );
    // `row(scroll="horizontal")` becomes a horizontal ScrollView.
    assert!(
        tsx.contains("<ScrollView horizontal"),
        "scroll=horizontal row must emit a horizontal ScrollView; got:\n{tsx}"
    );
    assert!(
        tsx.contains(
            "import { View, Text, Pressable, Image, TextInput, ScrollView, Modal, StyleSheet }"
        ),
        "ScrollView must be imported; got:\n{tsx}"
    );
}

const SCREEN_SRC: &str = r#"
component NavBar() {
    view: row(raw_class="nav") { text { "nav" } }
}

component Home() {
    view: column(raw_class="root") {
        NavBar()
        text { "hi" }
    }
}

component Bleeder() {
    view: column(bleed=true) {
        text { "edge to edge" }
    }
}

routes {
    "/" to Home
    "/b" to Bleeder
}
"#;

#[test]
fn rn_screen_root_gets_default_edge_padding() {
    let tsx = rn_component(SCREEN_SRC, "Home");
    assert!(
        tsx.contains("<View style={styles.screen}>"),
        "screen-root component must wrap its view in the padded screen container; got:\n{tsx}"
    );
    assert!(
        tsx.contains("screen: { flex: 1, paddingHorizontal: 16 }"),
        "screen style must define horizontal padding; got:\n{tsx}"
    );
}

#[test]
fn rn_nested_component_is_not_screen_padded() {
    // NavBar is rendered inside Home but is not itself a route → no screen pad
    // (prevents double-padding).
    let tsx = rn_component(SCREEN_SRC, "NavBar");
    assert!(
        !tsx.contains("styles.screen"),
        "non-route component must NOT get screen padding; got:\n{tsx}"
    );
}

#[test]
fn rn_bleed_opts_out_of_screen_padding() {
    let tsx = rn_component(SCREEN_SRC, "Bleeder");
    assert!(
        !tsx.contains("styles.screen"),
        "a screen root with `bleed` must opt out of default padding; got:\n{tsx}"
    );
}

#[test]
fn rn_link_emits_expo_router_link() {
    let tsx = rn_component(NAV_SRC, "Menu");
    assert!(
        tsx.contains("import { Link } from \"expo-router\""),
        "link element must import expo-router Link; got:\n{tsx}"
    );
    assert!(
        tsx.contains("<Link href={\"/timeline\"}>"),
        "link(href=...) must become <Link href={{...}}>; got:\n{tsx}"
    );
    // The label must be wrapped in <Text> (RN forbids bare strings in elements).
    assert!(
        tsx.contains("<Text") && tsx.contains("Timeline"),
        "link label must render inside <Text>; got:\n{tsx}"
    );
}

// ── Phase 5 S7: external react component imports on the RN target ──────────────

#[test]
fn rn_imported_react_component_emits_es_import_not_sibling_import() {
    let src = r#"
import react MyButton from "@acme/btn"

component Page() {
    view: column() {
        MyButton()
    }
}
"#;
    let tsx = rn_component(src, "Page");
    assert!(
        tsx.contains("import MyButton from \"@acme/btn\";"),
        "RN target must emit the external ES import, got:\n{tsx}"
    );
    assert!(
        tsx.contains("<MyButton"),
        "RN target must render MyButton as a component tag, got:\n{tsx}"
    );
    assert!(
        !tsx.contains("from \"./MyButton\""),
        "RN target must not emit a sibling ./MyButton import, got:\n{tsx}"
    );
}

#[test]
fn rn_named_react_imports_are_grouped_and_deterministic() {
    let src = r#"
import react { Card, Avatar } from "react-native-paper"

component Page() {
    view: column() {
        Card()
        Avatar()
    }
}
"#;
    let tsx = rn_component(src, "Page");
    assert!(
        tsx.contains("import { Avatar, Card } from \"react-native-paper\";"),
        "RN target must emit a grouped, sorted named import, got:\n{tsx}"
    );
}

#[test]
fn rn_paper_import_emits_provider_guidance() {
    let src = r#"
import react { Card } from "react-native-paper"

component Page() {
    view: column() {
        Card()
    }
}
"#;
    let tsx = rn_component(src, "Page");
    assert!(
        tsx.contains("requires <PaperProvider>"),
        "RN target must emit PaperProvider guidance for react-native-paper, got:\n{tsx}"
    );
}

#[test]
fn rn_lowers_all_30_vuv_v2_primitives_and_safe_area_without_unsupported_diagnostics() {
    let src = r#"
component KitchenSink() {
    state active: bool = false
    state open_dlg: bool = false
    state open_sheet: bool = false
    view: app_shell(safe_area=true) {
        dock_shell() {
            surface_header(title="Overview")
            toolbar() {
                button(on_click={fn() { open_dlg = true }}) { "Open" }
                switch(checked=active, on_change={fn(v: bool) { active = v }})
                icon(name="sparkles")
                badge(label="v2")
                avatar(name="Vox")
            }
            split_pane() {
                scroll_area() {
                    bento_grid() {
                        bento_card() {
                            stat_kpi(label="Hits", value="42")
                            sparkline()
                            area_chart(fill_parent=true)
                        }
                        bento_card() {
                            combobox()
                            slider()
                            rotary_knob()
                            tabs() {
                                tab(label="One") {
                                    data_table()
                                }
                            }
                        }
                    }
                    terminal_well()
                    empty_state(title="None")
                    skeleton()
                }
            }
            status_bar()
            dialog(open=open_dlg) { text { "Dialog" } }
            sheet(open=open_sheet) { text { "Sheet" } }
            popover(open=false) { text { "Pop" } }
            dropdown_menu(open=false) { text { "Menu" } }
            command_palette(open=false) { text { "Cmd" } }
        }
    }
}
"#;
    let m = parse(lex(src)).expect("parse");
    let hir = lower_module(&m);
    let out = generate_rn(&hir, &CodegenOptions::default()).expect("rn emit");
    let unsupported: Vec<_> = out
        .diagnostics
        .iter()
        .filter(|d| d.code == "vox/codegen/rn-unsupported-tag")
        .collect();
    assert!(
        unsupported.is_empty(),
        "all 30 VUV v2 primitives must lower cleanly without rn-unsupported-tag; got:\n{unsupported:#?}"
    );
    let tsx = out
        .files
        .iter()
        .find(|(n, _)| n == "KitchenSink.tsx")
        .map(|(_, c)| c.as_str())
        .expect("KitchenSink.tsx");
    assert!(
        tsx.contains("SafeAreaView") && tsx.contains("react-native-safe-area-context"),
        "safe_area must emit <SafeAreaView>; got:\n{tsx}"
    );
    assert!(
        tsx.contains("<Switch") && tsx.contains("Switch, StyleSheet"),
        "switch primitive must emit <Switch> and import Switch; got:\n{tsx}"
    );
    assert!(
        tsx.contains("<Modal ") && tsx.contains("<ScrollView"),
        "modal/sheet/scroll_area must map to RN Modal and ScrollView; got:\n{tsx}"
    );
}

#[test]
fn rn_wires_back_button_deep_link_and_push_into_mobile_ts_and_app_entries() {
    let base = r#"
query handle_back() to bool { return true }
query resolve_link(url: str) to str { return "/home" }
mutation save_token(token: str) to str { return token }

@back_button { on_press: handle_back }
@deep_link { scheme: "voxapp" universal_link: "app.vox.dev" on_link: resolve_link }
@push { on_register: save_token }

component Home() {
    view: column(safe_area=true) {
        text { "Home" }
    }
}
"#;
    // Routed Expo Router case
    let routed_src = format!("{base}\nroutes {{\n    \"/\" to Home\n}}\n");
    let m_routed = parse(lex(&routed_src)).expect("parse routed");
    let hir_routed = lower_module(&m_routed);
    let out_routed = generate_rn(&hir_routed, &CodegenOptions::default()).expect("rn routed");

    let mobile_ts = out_routed
        .files
        .iter()
        .find(|(n, _)| n == "mobile.ts")
        .map(|(_, c)| c.as_str())
        .expect("mobile.ts");
    let first_export = mobile_ts.find("export ").unwrap_or(mobile_ts.len());
    let use_effect_import = mobile_ts.find("import { useEffect } from 'react';");
    assert!(
        use_effect_import.is_some_and(|idx| idx < first_export),
        "mobile.ts must hoist React import to top of file; got:\n{mobile_ts}"
    );
    assert!(
        mobile_ts.contains("endpoints.resolve_link({ url:"),
        "mobile.ts deep-link handler must use named-object vox-client param shape; got:\n{mobile_ts}"
    );

    let layout = out_routed
        .files
        .iter()
        .find(|(n, _)| n == "app/_layout.tsx")
        .map(|(_, c)| c.as_str())
        .expect("app/_layout.tsx");
    assert!(
        layout.contains("installBackButtonHandler()")
            && layout.contains("useDeepLinkRouting(")
            && layout.contains("installPushNotifications()"),
        "app/_layout.tsx must wire @back_button, @deep_link, and @push; got:\n{layout}"
    );

    let app_json = out_routed
        .files
        .iter()
        .find(|(n, _)| n == "app.json")
        .map(|(_, c)| c.as_str())
        .expect("app.json");
    assert!(
        app_json.contains("\"scheme\": \"voxapp\"")
            && app_json.contains("\"applinks:app.vox.dev\""),
        "app.json must propagate @deep_link scheme and associatedDomains; got:\n{app_json}"
    );

    // Unrouted App.tsx fallback case
    let m_flat = parse(lex(base)).expect("parse flat");
    let hir_flat = lower_module(&m_flat);
    let out_flat = generate_rn(&hir_flat, &CodegenOptions::default()).expect("rn flat");
    let app_tsx = out_flat
        .files
        .iter()
        .find(|(n, _)| n == "App.tsx")
        .map(|(_, c)| c.as_str())
        .expect("App.tsx");
    assert!(
        app_tsx.contains("installBackButtonHandler()")
            && app_tsx.contains("installPushNotifications()"),
        "App.tsx must wire @back_button and @push in useEffect; got:\n{app_tsx}"
    );
}
