//! Phase 606 (`SPOKE-02`): Three frozen, oracle-verified `v11.0` held-out evaluation suites:
//! - `vuv_v2_bench` (`>= 60` VUV v2 GUI authoring & historical VoxAxis repair tasks)
//! - `vox_arch_rust_bench` (`>= 60` Vox workspace & Tauri 2 Rust architecture tasks)
//! - `polyglot_ui_interop_bench` (`>= 60` Svelte 5, Tauri 2, Tailwind v4, `.mjs`, and TSX->VUV interop tasks)
//!
//! All items carry `training_eligible: false` and are hashed into `contracts/eval/heldout-digests.v1.json`
//! (`HeldoutFirewall`) BEFORE any `v11.0` corpus build runs.

use std::collections::BTreeSet;
use std::path::Path;

use anyhow::{Context, bail};
use serde::{Deserialize, Serialize};

use crate::corpus::corpus_readiness::verify_vox_admission;
use crate::corpus::v7::decontaminate::HeldoutFirewall;
use crate::training::spoke_roundtrip::verify_rust_roundtrip;

/// Minimum item floor required per frozen `v11.0` suite (`SPOKE-02`).
pub const MIN_V11_SUITE_ITEMS: usize = 60;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct VuvV2BenchItem {
    pub id: String,
    pub family: String,
    pub prompt: String,
    pub reference: String,
    pub training_eligible: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct RustArchBenchItem {
    pub id: String,
    pub family: String,
    pub prompt: String,
    pub signature: String,
    pub hidden_tests: String,
    pub reference: String,
    pub training_eligible: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct PolyglotInteropBenchItem {
    pub id: String,
    pub family: String,
    pub prompt: String,
    pub source_content: String,
    pub required_patterns: Vec<String>,
    pub forbidden_patterns: Vec<String>,
    pub reference: String,
    pub training_eligible: bool,
}

fn render_vuv_shell_component(
    comp: &str,
    shell_tag: &str,
    header_title: &str,
    surface: &str,
    primary_label: &str,
    action_label: &str,
    extra_attr: &str,
) -> String {
    let attr_str = if extra_attr.is_empty() {
        String::new()
    } else {
        format!(", {extra_attr}")
    };
    format!(
        r#"component {comp}() {{
    state active: bool = true
    state clicks: int = 0
    view: {shell_tag}(surface="{surface}"{attr_str}) {{
        surface_header() {{
            heading(level=2) {{ "{header_title}" }}
            badge() {{ "Verified" }}
        }}
        scroll_area(pad="4") {{
            panel(pad="4", radius="md") {{
                text(size="sm") {{ "{primary_label}" }}
                button(radius="md", on_click={{fn() {{ clicks = clicks + 1 }}}}) {{ "{action_label}" }}
            }}
        }}
    }}
}}"#
    )
}

fn render_vuv_bento_component(
    comp: &str,
    cols: u8,
    heading_txt: &str,
    kpi_title: &str,
    kpi_val: &str,
    chart_tag: &str,
    status_txt: &str,
) -> String {
    format!(
        r#"component {comp}(items: list[str]) {{
    state selected: str = "{kpi_title}"
    view: column(gap="4", pad="4") {{
        heading(level=2) {{ "{heading_txt}" }}
        bento_grid(cols={cols}, gap="4") {{
            bento_card(pad="4") {{
                stat_kpi() {{
                    text(size="xs") {{ "{kpi_title}" }}
                    heading(level=3) {{ "{kpi_val}" }}
                }}
            }}
            bento_card(pad="4") {{
                {chart_tag}(fill_parent=true) {{
                    text(size="xs") {{ "{status_txt}" }}
                }}
            }}
        }}
        row(wrap=true, gap="2") {{
            for entry in items key=entry {{
                list_item() {{
                    badge() {{ entry }}
                }}
            }}
        }}
    }}
}}"#
    )
}

/// Build the 64 held-out VUV v2 GUI authoring & VoxAxis defect-repair benchmark items.
#[must_use]
pub fn build_vuv_v2_bench_items() -> Vec<VuvV2BenchItem> {
    let mut items = Vec::with_capacity(64);

    // 1..=8: Shell layouts (app_shell, dock_shell, split_pane, surface_header, toolbar, status_bar)
    let shell_specs = [
        (
            "vuv_shell_01",
            "WorkspaceShellView",
            "app_shell",
            "arcane",
            "Runtime Telemetry",
            "Active node diagnostics ready",
            "Refresh Node",
            "",
        ),
        (
            "vuv_shell_02",
            "BillingDockView",
            "dock_shell",
            "slate",
            "Invoice Ledger",
            "Monthly ledger reconciliation status",
            "Sync Invoices",
            "",
        ),
        (
            "vuv_shell_03",
            "DiffSplitPane",
            "split_pane",
            "arcane",
            "AST Diff Inspector",
            "Side-by-side HIR token delta",
            "Compare Snapshot",
            "orientation=\"horizontal\"",
        ),
        (
            "vuv_shell_04",
            "QueueInspectorShell",
            "dock_shell",
            "slate",
            "Job Queue Control",
            "Orchestrator queue depth monitor",
            "Drain Completed",
            "",
        ),
        (
            "vuv_shell_05",
            "BenchHarnessShell",
            "app_shell",
            "arcane",
            "Spoke Eval Runner",
            "Held-out evaluation matrix pane",
            "Trigger Eval",
            "",
        ),
        (
            "vuv_shell_06",
            "NotebookSplitView",
            "split_pane",
            "slate",
            "Spec Scratchpad",
            "Live reactive expression preview",
            "Compile Preview",
            "orientation=\"vertical\"",
        ),
        (
            "vuv_shell_07",
            "LogTailWorkbench",
            "app_shell",
            "arcane",
            "Daemon Log Tail",
            "Structured journal stream output",
            "Clear Filter",
            "",
        ),
        (
            "vuv_shell_08",
            "ReleaseGateDock",
            "dock_shell",
            "slate",
            "Release Readiness",
            "CI compliance gates overview",
            "Run Checks",
            "",
        ),
    ];
    for (id, comp, shell, surf, h, desc, btn, extra) in shell_specs {
        items.push(VuvV2BenchItem {
            id: id.into(),
            family: "vuv_shells".into(),
            prompt: format!(
                "Author a `.vox` VUV v2 `{comp}` component using `{shell}` on surface `{surf}` with heading `{h}`, scroll region describing '{desc}', and interactive button '{btn}'."
            ),
            reference: render_vuv_shell_component(comp, shell, h, surf, desc, btn, extra),
            training_eligible: false,
        });
    }

    // 9..=16: Bento & Studio Data Visualization (bento_grid, bento_card, stat_kpi, sparkline, area_chart, fill_parent)
    let bento_specs = [
        (
            "vuv_bento_09",
            "DeployKpiBento",
            3,
            "Deployment Health",
            "Success Rate",
            "99.4%",
            "sparkline",
            "7d rolling stability",
        ),
        (
            "vuv_bento_10",
            "MetalVramBento",
            2,
            "Unified Memory Budget",
            "Metal Reserve",
            "24 GB",
            "area_chart",
            "oMLX KV cache headroom",
        ),
        (
            "vuv_bento_11",
            "CacheHitBento",
            3,
            "Artifact Cache Metrics",
            "Cache Hits",
            "87.2%",
            "sparkline",
            "Incremental cargo savings",
        ),
        (
            "vuv_bento_12",
            "CiGateRateBento",
            2,
            "CI Gate Telemetry",
            "Pass Ratio",
            "96.0%",
            "area_chart",
            "Pre-push enforcement",
        ),
        (
            "vuv_bento_13",
            "OratioLatencyBento",
            3,
            "Speech Decoding Speed",
            "Median ASR",
            "140 ms",
            "sparkline",
            "Oratio realtime latency",
        ),
        (
            "vuv_bento_14",
            "P99LatencyBento",
            2,
            "IPC Response Curve",
            "P99 Roundtrip",
            "18 ms",
            "area_chart",
            "Tauri Channel throughput",
        ),
        (
            "vuv_bento_15",
            "TokenBurnBento",
            3,
            "Context Compaction",
            "Token Reduction",
            "41%",
            "sparkline",
            "Barrel & digest savings",
        ),
        (
            "vuv_bento_16",
            "SnapshotStoreBento",
            2,
            "Oplog Snapshots",
            "Reclaimed Bytes",
            "1.8 GB",
            "area_chart",
            "CAS deduplication curve",
        ),
    ];
    for (id, comp, cols, h, kt, kv, chart, st) in bento_specs {
        items.push(VuvV2BenchItem {
            id: id.into(),
            family: "vuv_bento".into(),
            prompt: format!(
                "Write a `.vox` VUV v2 `{comp}(items: list[str])` dashboard featuring a {cols}-column `bento_grid`, `bento_card`, `stat_kpi` ('{kt}' = '{kv}'), fill-parent `{chart}`, and wrapping item badges."
            ),
            reference: render_vuv_bento_component(comp, cols, h, kt, kv, chart, st),
            training_eligible: false,
        });
    }

    // 17..=24: Interactive Controls & Form Actions (combobox, switch, slider, rotary_knob, tabs, tab, textarea, modal, drawer)
    let ctrl_defs: [(&str, &str, &str); 8] = [
        (
            "vuv_ctrl_17",
            "Build a `.vox` VUV v2 `ModelSelectorCard` using `combobox`, bound `selected_model` state, `aria_label`, and an apply `button`.",
            r#"component ModelSelectorCard() {
    state selected_model: str = "qwen3-8b"
    state applied: int = 0
    view: card(surface="arcane", pad="4") {
        heading(level=3) { "Active Local Model" }
        combobox(aria_label="Select local adapter", bind=selected_model) {
            text() { selected_model }
        }
        button(radius="md", on_click={fn() { applied = applied + 1 }}) { "Bind Model" }
    }
}"#,
        ),
        (
            "vuv_ctrl_18",
            "Create a `.vox` `AudioGainKnobPanel` with a `rotary_knob`, `slider` bound to `gain`, and mute `switch` with handler.",
            r#"component AudioGainKnobPanel() {
    state gain: int = 65
    state muted: bool = false
    view: panel(surface="slate", pad="4") {
        row(wrap=true, gap="4", items="center") {
            rotary_knob(aria_label="Input trim", bind=gain) {}
            slider(aria_label="Master output level", bind=gain) {}
            switch(aria_label="Mute output", on_click={fn() { muted = not muted }}) { "Mute" }
        }
    }
}"#,
        ),
        (
            "vuv_ctrl_19",
            "Author a `.vox` `TelemetryTabsPanel` with `tabs` and three interactive `tab` controls switching active panel index.",
            r#"component TelemetryTabsPanel() {
    state active_tab: str = "cpu"
    view: column(gap="3", pad="4") {
        tabs() {
            tab(on_click={fn() { active_tab = "cpu" }}) { "Compute" }
            tab(on_click={fn() { active_tab = "mem" }}) { "Memory" }
            tab(on_click={fn() { active_tab = "net" }}) { "Mesh" }
        }
        panel(surface="arcane", pad="3") {
            text() { active_tab }
        }
    }
}"#,
        ),
        (
            "vuv_ctrl_20",
            "Author a `.vox` `BugReportSheet` component containing a bounded `textarea`, single-line `input`, and submit `button`.",
            r#"component BugReportSheet() {
    state title_text: str = ""
    state details_text: str = ""
    state submitted: bool = false
    view: card(surface="slate", pad="5") {
        heading(level=2) { "Submit Reproduction" }
        column(gap="3") {
            input(placeholder="Short summary", bind=title_text)
            textarea(placeholder="Observed compiler output", bind=details_text)
            button(radius="md", on_click={fn() { submitted = true }}) { "Save Report" }
        }
    }
}"#,
        ),
        (
            "vuv_ctrl_21",
            "Build a `.vox` `ConfirmModalOverlay` using `modal(z=\"modal\")` to confirm dangerous queue eviction with explicit cancel/confirm handlers.",
            r#"component ConfirmModalOverlay() {
    state open: bool = false
    state confirmed: int = 0
    view: column(gap="3") {
        button(radius="md", on_click={fn() { open = true }}) { "Open Purge Confirmation" }
        if open {
            modal(z="modal", surface="arcane") {
                card(pad="5") {
                    heading(level=3) { "Confirm Queue Purge" }
                    row(wrap=true, gap="2") {
                        button(variant="outline", radius="md", on_click={fn() { open = false }}) { "Cancel" }
                        button(variant="destructive", radius="md", on_click={fn() {
                            confirmed = confirmed + 1
                            open = false
                        }}) { "Purge Now" }
                    }
                }
            }
        }
    }
}"#,
        ),
        (
            "vuv_ctrl_22",
            "Build a `.vox` `TraceDrawerWorkbench` using `drawer(position=\"right\", z=\"modal\")` toggled by an inspection trigger.",
            r#"component TraceDrawerWorkbench() {
    state inspect_open: bool = false
    view: column(gap="3", pad="4") {
        toolbar() {
            button(radius="md", on_click={fn() { inspect_open = not inspect_open }}) { "Toggle Trace Drawer" }
        }
        if inspect_open {
            drawer(position="right", z="modal", surface="slate") {
                column(pad="4", gap="2") {
                    heading(level=3) { "Execution Trace" }
                    button(radius="md", on_click={fn() { inspect_open = false }}) { "Close Drawer" }
                }
            }
        }
    }
}"#,
        ),
        (
            "vuv_ctrl_23",
            "Write a `.vox` `SearchFilterToolbar` combining `toolbar`, `input(bind=...)`, `switch`, and a reset `button`.",
            r#"component SearchFilterToolbar() {
    state filter_text: str = ""
    state strict_only: bool = true
    view: toolbar(pad="2", gap="2") {
        input(placeholder="Filter rules...", bind=filter_text)
        switch(aria_label="Strict mode", on_click={fn() { strict_only = not strict_only }}) { "Strict" }
        button(radius="md", on_click={fn() { filter_text = "" }}) { "Reset" }
    }
}"#,
        ),
        (
            "vuv_ctrl_24",
            "Author a `.vox` `QuotaSliderForm` with a range `slider`, `badge`, and commit `button` inside a `panel`.",
            r#"component QuotaSliderForm() {
    state max_passes: int = 3
    state saved_passes: int = 3
    view: panel(surface="arcane", pad="4") {
        row(wrap=true, gap="3", items="center") {
            text() { "CV Flywheel Pass Cap" }
            badge() { "Auto" }
        }
        slider(aria_label="Maximum CV passes", bind=max_passes) {}
        button(radius="md", on_click={fn() { saved_passes = max_passes }}) { "Apply Cap" }
    }
}"#,
        ),
    ];
    for (id, prompt, reference) in ctrl_defs {
        items.push(VuvV2BenchItem {
            id: id.into(),
            family: "vuv_controls".into(),
            prompt: prompt.into(),
            reference: reference.into(),
            training_eligible: false,
        });
    }

    // 25..=32: Framework Upgrades (routes search, loader, pending/error, @live Stream, @cache, @auth+vary, mutation invalidates)
    let fmwk_defs: [(&str, &str, &str); 8] = [
        (
            "vuv_fmwk_25",
            "Write a full `.vox` search route with `query list_packages(q: str, page: int) to list[str]`, `Spinner`, `ErrView`, `PackageList(data: list[str])`, typed `link(search=...)`, and `routes` declaration.",
            r#"query list_packages(q: str, page: int) to list[str] {
    return []
}

component PackageSpinner() {
    view: skeleton(w="full", h="48px", loading_fallback=true) { text() { "Loading packages" } }
}

component PackageErr() {
    view: card() { text() { "Failed loading package index" } }
}

component PackageList(data: list[str]) {
    view: column(gap="2") {
        for pkg in data key=pkg {
            text() { pkg }
        }
        link(to="/packages", search={ q: "core", page: 2 }) { "Next Page" }
    }
}

routes {
    "/packages" to PackageList with (loader: list_packages, search: { q: str = "", page: int = 1 }, pending: PackageSpinner, error: PackageErr)
}"#,
        ),
        (
            "vuv_fmwk_26",
            "Define a `@live` `.vox` query `stream_build_logs(job_id: str) to Stream[str]` alongside a reactive `BuildLogMonitor` view.",
            r#"@live
query stream_build_logs(job_id: str) to Stream[str] {
    return ["build:started"]
}

component BuildLogMonitor() {
    state paused: bool = false
    view: terminal_well(pad="4") {
        row(wrap=true, gap="2") {
            text() { "Stream connected" }
            button(radius="md", on_click={fn() { paused = not paused }}) { "Toggle Pause" }
        }
    }
}"#,
        ),
        (
            "vuv_fmwk_27",
            "Author a pure public `@cache(ttl: \"30s\", tags: [\"catalog\"])` query `fetch_catalog_tags` and a `CatalogTagView` component.",
            r#"@cache(ttl: "30s", tags: ["catalog"])
query fetch_catalog_tags() to list[str] {
    return ["vuv2", "svelte5", "tauri2"]
}

component CatalogTagView(data: list[str]) {
    view: wrap(gap="2") {
        for tag in data key=tag {
            badge() { tag }
        }
    }
}

routes {
    "/catalog" to CatalogTagView with (loader: fetch_catalog_tags)
}"#,
        ),
        (
            "vuv_fmwk_28",
            "Author an authenticated `@cache(ttl: \"60s\", tags: [\"prefs\"], vary: [\"user\"])` + `@auth(\"jwt\")` query avoiding unvaried cache leakage.",
            r#"@cache(ttl: "60s", tags: ["prefs"], vary: ["user"])
@auth("jwt")
query fetch_operator_prefs() to list[str] {
    return ["theme=arcane"]
}

component OperatorPrefsView(data: list[str]) {
    view: panel(surface="arcane", pad="4") {
        for pref in data key=pref {
            text() { pref }
        }
    }
}"#,
        ),
        (
            "vuv_fmwk_29",
            "Implement a `query list_deployments`, a `mutation(invalidates: [list_deployments]) trigger_deploy`, and a button calling the typed mutation.",
            r#"query list_deployments() to list[str] {
    return ["prod-v1"]
}

mutation(invalidates: [list_deployments]) trigger_deploy(target: str) to Result[str] {
    invalidate_tag("deployments")
    return Ok(target)
}

component DeployTriggerView(data: list[str]) {
    state target_env: str = "staging"
    view: column(gap="3") {
        input(placeholder="Target environment", bind=target_env)
        button(radius="md", on_click={fn() { trigger_deploy(target_env) }}) { "Deploy" }
        for item in data key=item {
            badge() { item }
        }
    }
}

routes {
    "/deploy" to DeployTriggerView with (loader: list_deployments)
}"#,
        ),
        (
            "vuv_fmwk_30",
            "Write a typed search route `/audits` validating `{ severity: str = \"error\", limit: int = 25 }` with programmatic `navigate` button.",
            r#"query list_audits(severity: str, limit: int) to list[str] {
    return []
}

component AuditResultsView(data: list[str]) {
    view: column(gap="2", pad="4") {
        button(radius="md", on_click={fn() { navigate("/audits", { severity: "warn", limit: 50 }) }}) { "Expand Warnings" }
        for row_txt in data key=row_txt {
            text() { row_txt }
        }
    }
}

routes {
    "/audits" to AuditResultsView with (loader: list_audits, search: { severity: str = "error", limit: int = 25 })
}"#,
        ),
        (
            "vuv_fmwk_31",
            "Define a cached `fetch_spoke_status` query invalidated by `mutation(invalidates: [fetch_spoke_status]) record_spoke_verdict`.",
            r#"@cache(ttl: "45s", tags: ["spokes"])
query fetch_spoke_status() to list[str] {
    return ["vox-lang:ready"]
}

mutation(invalidates: [fetch_spoke_status]) record_spoke_verdict(spoke: str) to Result[str] {
    return Ok(spoke)
}

component SpokeGateCard(data: list[str]) {
    state spoke_id: str = "vox-arch"
    view: card(surface="slate", pad="4") {
        input(placeholder="Spoke ID", bind=spoke_id)
        button(radius="md", on_click={fn() { record_spoke_verdict(spoke_id) }}) { "Record Verdict" }
    }
}"#,
        ),
        (
            "vuv_fmwk_32",
            "Create a `.vox` route `/sessions` pairing `list_sessions(active_only: bool)` loader with pending skeleton and error fallback.",
            r#"query list_sessions(active_only: bool) to list[str] {
    return ["sess-main"]
}

component SessionSkeleton() {
    view: skeleton(w="full", h="64px", loading_fallback=true) { text() { "Loading sessions" } }
}

component SessionError() {
    view: empty_state() { text() { "Session store unavailable" } }
}

component SessionsView(data: list[str]) {
    view: list() {
        for s in data key=s {
            list_item() { text() { s } }
        }
    }
}

routes {
    "/sessions" to SessionsView with (loader: list_sessions, search: { active_only: bool = true }, pending: SessionSkeleton, error: SessionError)
}"#,
        ),
    ];
    for (id, prompt, reference) in fmwk_defs {
        items.push(VuvV2BenchItem {
            id: id.into(),
            family: "vuv_framework_upgrades".into(),
            prompt: prompt.into(),
            reference: reference.into(),
            training_eligible: false,
        });
    }

    // 33..=40: Mobile Parity, Safe-Area, Touch Targets >= 44pt & Collapse Priority
    let mobile_defs: [(&str, &str, &str); 8] = [
        (
            "vuv_mob_33",
            "Author a mobile-first `.vox` `MobileNavScaffold` with `safe_area=\"all\"` and `48px`-tall touch buttons.",
            r#"component MobileNavScaffold() {
    state tab: str = "home"
    view: app_shell(safe_area="all", surface="slate") {
        column(flex="1", pad="4") {
            heading(level=2) { "Field Monitor" }
            text() { tab }
        }
        status_bar(safe_area="bottom") {
            button(min_h="44px", h="48px", radius="md", on_click={fn() { tab = "home" }}) { "Home" }
            button(min_h="44px", h="48px", radius="md", on_click={fn() { tab = "alerts" }}) { "Alerts" }
        }
    }
}"#,
        ),
        (
            "vuv_mob_34",
            "Create a mobile detail screen `DeviceDetailScreen` with `@back_button` navigation handler and safe-area top padding.",
            r#"component DeviceDetailScreen() {
    state closed: bool = false
    view: column(safe_area="top", gap="3", pad="4") {
        row(wrap=true, gap="2", items="center") {
            button(min_h="44px", min_w="44px", radius="md", on_click={fn() { closed = true }}) { "Back" }
            heading(level=2) { "Edge Device 04" }
        }
        panel(surface="arcane", pad="4") {
            text() { "Battery 91% | Mesh Link Up" }
        }
    }
}"#,
        ),
        (
            "vuv_mob_35",
            "Build a horizontal-scrolling mobile filter ribbon `MobileChipRibbon` using `row(scroll=\"horizontal\", gap=\"2\")` and `>= 44px` buttons.",
            r#"component MobileChipRibbon() {
    state active_chip: str = "all"
    view: row(scroll="horizontal", gap="2", pad="2") {
        button(min_h="44px", radius="md", on_click={fn() { active_chip = "all" }}) { "All" }
        button(min_h="44px", radius="md", on_click={fn() { active_chip = "errors" }}) { "Errors" }
        button(min_h="44px", radius="md", on_click={fn() { active_chip = "warnings" }}) { "Warnings" }
    }
}"#,
        ),
        (
            "vuv_mob_36",
            "Author a mobile `QrScanSheet` using `sheet(z=\"modal\", safe_area=\"bottom\")` with bounded capture controls.",
            r#"component QrScanSheet() {
    state scanning: bool = false
    view: column(gap="3", pad="4") {
        button(min_h="48px", radius="md", on_click={fn() { scanning = true }}) { "Open Scanner" }
        if scanning {
            sheet(z="modal", safe_area="bottom", surface="slate") {
                column(gap="3", pad="4") {
                    heading(level=3) { "Align Hardware Tag" }
                    button(min_h="48px", radius="md", on_click={fn() { scanning = false }}) { "Cancel Scan" }
                }
            }
        }
    }
}"#,
        ),
        (
            "vuv_mob_37",
            "Write a responsive `.vox` `ToolbarPriorityStrip` tagging optional meta badges with `collapse_priority=2`.",
            r#"component ToolbarPriorityStrip() {
    state saved: int = 0
    view: row(wrap=true, gap="2", pad="3", items="center") {
        heading(level=3) { "Deployment" }
        badge(collapse_priority=2) { "arm64-apple-darwin" }
        button(min_h="44px", radius="md", on_click={fn() { saved = saved + 1 }}) { "Ship" }
    }
}"#,
        ),
        (
            "vuv_mob_38",
            "Create a mobile-safe `ApprovalActionCard` with `wrap=true` action row and `48px` approve/deny buttons.",
            r#"component ApprovalActionCard() {
    state decision: str = "pending"
    view: card(safe_area="all", surface="arcane", pad="4") {
        heading(level=3) { "Approve Production Run" }
        text() { decision }
        row(wrap=true, gap="3") {
            button(min_h="48px", radius="md", on_click={fn() { decision = "approved" }}) { "Approve" }
            button(min_h="48px", variant="outline", radius="md", on_click={fn() { decision = "rejected" }}) { "Reject" }
        }
    }
}"#,
        ),
        (
            "vuv_mob_39",
            "Author a mobile `BoundedFeedSkeleton` ensuring `skeleton` declares explicit `w` and `h` constraints.",
            r#"component BoundedFeedSkeleton() {
    state retry_count: int = 0
    view: column(safe_area="all", gap="3", pad="4") {
        skeleton(w="full", h="96px", loading_fallback=true) { text() { "Syncing events" } }
        button(min_h="44px", radius="md", on_click={fn() { retry_count = retry_count + 1 }}) { "Retry Sync" }
    }
}"#,
        ),
        (
            "vuv_mob_40",
            "Design a compact mobile `IncidentBadgeStack` placing `avatar`, `badge`, and `icon` inside a wrapping `row`.",
            r#"component IncidentBadgeStack() {
    state acknowledged: bool = false
    view: panel(surface="slate", pad="4") {
        row(wrap=true, gap="3", items="center") {
            avatar() { text() { "OP" } }
            icon(name="shield") {}
            badge() { "On-Call" }
            button(min_h="44px", radius="md", on_click={fn() { acknowledged = true }}) { "Acknowledge" }
        }
    }
}"#,
        ),
    ];
    for (id, prompt, reference) in mobile_defs {
        items.push(VuvV2BenchItem {
            id: id.into(),
            family: "vuv_mobile_parity".into(),
            prompt: prompt.into(),
            reference: reference.into(),
            training_eligible: false,
        });
    }

    // 41..=48: Overlays, Popover, Dropdown, CommandPalette, Toast, EmptyState, DataTable, TerminalWell
    let overlay_defs: [(&str, &str, &str); 8] = [
        (
            "vuv_ovl_41",
            "Build a `.vox` `CommandPaletteDialog` with `command_palette(z=\"modal\")`, search `input`, and close `button`.",
            r#"component CommandPaletteDialog() {
    state query_text: str = ""
    state open: bool = false
    view: column(gap="2") {
        button(radius="md", on_click={fn() { open = true }}) { "Command Palette" }
        if open {
            command_palette(z="modal", surface="arcane") {
                column(gap="2", pad="4") {
                    input(placeholder="Type a command...", bind=query_text)
                    button(radius="md", on_click={fn() { open = false }}) { "Close Palette" }
                }
            }
        }
    }
}"#,
        ),
        (
            "vuv_ovl_42",
            "Author a `FilterPopoverPanel` using `popover(position=\"bottom\", z=\"popover\")` anchored near a toolbar button.",
            r#"component FilterPopoverPanel() {
    state shown: bool = false
    state tag_filter: str = ""
    view: column(gap="2") {
        button(radius="md", on_click={fn() { shown = not shown }}) { "Filters" }
        if shown {
            popover(position="bottom", z="popover", surface="slate") {
                column(pad="3", gap="2") {
                    input(placeholder="Filter tag", bind=tag_filter)
                    button(radius="md", on_click={fn() { shown = false }}) { "Apply" }
                }
            }
        }
    }
}"#,
        ),
        (
            "vuv_ovl_43",
            "Implement a `RowActionMenu` using `dropdown_menu(z=\"popover\")` with distinct archive and inspect handlers.",
            r#"component RowActionMenu() {
    state menu_open: bool = false
    state action_taken: str = "none"
    view: column(gap="2") {
        button(radius="md", on_click={fn() { menu_open = not menu_open }}) { "Actions" }
        if menu_open {
            dropdown_menu(z="popover", surface="arcane") {
                column(pad="2", gap="1") {
                    button(radius="md", on_click={fn() {
                        action_taken = "inspect"
                        menu_open = false
                    }}) { "Inspect" }
                    button(radius="md", on_click={fn() {
                        action_taken = "archive"
                        menu_open = false
                    }}) { "Archive" }
                }
            }
        }
    }
}"#,
        ),
        (
            "vuv_ovl_44",
            "Create a `ToastNoticeHost` rendering a `toast(position=\"top-right\", z=\"toast\")` outside any modal dialog.",
            r#"component ToastNoticeHost() {
    state visible: bool = true
    view: column(gap="2") {
        if visible {
            toast(position="top-right", z="toast", surface="slate") {
                row(wrap=true, gap="2", items="center") {
                    text() { "Adapter exported" }
                    button(radius="md", on_click={fn() { visible = false }}) { "Dismiss" }
                }
            }
        }
    }
}"#,
        ),
        (
            "vuv_ovl_45",
            "Author an `EmptyWorkspaceState` using `empty_state`, clear heading copy, and primary creation CTA button.",
            r#"component EmptyWorkspaceState() {
    state created: int = 0
    view: empty_state(surface="arcane", pad="6") {
        heading(level=2) { "No Workflows Registered" }
        text() { "Initialize a starter `.vox` workflow module to inspect traces." }
        button(radius="md", on_click={fn() { created = created + 1 }}) { "Create Starter Workflow" }
    }
}"#,
        ),
        (
            "vuv_ovl_46",
            "Build a `SpokeDataTableCard` wrapping `data_table` inside a `scroll_area` with interactive refresh.",
            r#"component SpokeDataTableCard(rows: list[str]) {
    state refreshes: int = 0
    view: card(surface="slate", pad="4") {
        row(wrap=true, justify="between", items="center") {
            heading(level=3) { "Spoke Benchmarks" }
            button(radius="md", on_click={fn() { refreshes = refreshes + 1 }}) { "Refresh Table" }
        }
        scroll_area(max_h="320px") {
            data_table() {
                for r in rows key=r {
                    list_item() { text() { r } }
                }
            }
        }
    }
}"#,
        ),
        (
            "vuv_ovl_47",
            "Author a `BuildConsoleWell` wrapping `terminal_well`, `badge`, and clear-console `button`.",
            r#"component BuildConsoleWell() {
    state cleared: int = 0
    view: column(gap="2", pad="3") {
        row(wrap=true, justify="between") {
            badge() { "Compiler Output" }
            button(radius="md", on_click={fn() { cleared = cleared + 1 }}) { "Clear" }
        }
        terminal_well(pad="3") {
            text() { "vox check: 0 errors" }
        }
    }
}"#,
        ),
        (
            "vuv_ovl_48",
            "Compose a `ToastAndModalLayerPair` placing `modal` on `z=\"modal\"` and `toast` on `z=\"toast\"` as siblings.",
            r#"component ToastAndModalLayerPair() {
    state show_modal: bool = false
    state show_toast: bool = true
    view: column(gap="3") {
        button(radius="md", on_click={fn() { show_modal = true }}) { "Open Settings" }
        if show_modal {
            modal(z="modal", surface="arcane") {
                card(pad="4") {
                    heading(level=3) { "Workspace Settings" }
                    button(radius="md", on_click={fn() { show_modal = false }}) { "Done" }
                }
            }
        }
        if show_toast {
            toast(position="bottom-right", z="toast", surface="slate") {
                text() { "Settings synced" }
            }
        }
    }
}"#,
        ),
    ];
    for (id, prompt, reference) in overlay_defs {
        items.push(VuvV2BenchItem {
            id: id.into(),
            family: "vuv_overlays_and_tables".into(),
            prompt: prompt.into(),
            reference: reference.into(),
            training_eligible: false,
        });
    }

    // 49..=56: Historical VoxAxis Defect Repairs — Style, Palette, Contrast & Typography
    let style_repairs: [(&str, &str, &str); 8] = [
        (
            "vuv_fix_style_49",
            "Fix digital sky-blue (`sky.400`) hue leak inside an arcane brass panel by switching to canonical warm amber/slate semantic surface tokens.",
            r#"component FixedArcanePanel() {
    state ack: bool = false
    view: panel(surface="arcane", bg="zinc.900", border_color="amber.600", pad="4") {
        text() { "Warm brass surface without digital blue" }
        button(radius="md", on_click={fn() { ack = true }}) { "Confirm Token" }
    }
}"#,
        ),
        (
            "vuv_fix_style_50",
            "Repair cream-on-white light-theme low contrast by assigning a dark ink token on `surface=\"slate\"` paper card.",
            r#"component HighContrastBanner() {
    state dismissed: bool = false
    view: panel(surface="slate", bg="zinc.950", pad="4") {
        text() { "Accessible foreground contrast >= 4.5:1" }
        button(radius="md", on_click={fn() { dismissed = true }}) { "Acknowledge" }
    }
}"#,
        ),
        (
            "vuv_fix_style_51",
            "Eliminate font-family sprawl (>2 families) by normalizing text and telemetry readouts onto canonical `font_family=\"sans\"` and `\"mono\"`.",
            r#"component ConsistentTypographyCard() {
    state copied: int = 0
    view: card(surface="arcane", pad="4") {
        heading(level=2, font_family="sans") { "Build Digest" }
        text(font_family="mono", size="sm") { "sha256:9f8e7d6c" }
        button(radius="md", on_click={fn() { copied = copied + 1 }}) { "Copy Digest" }
    }
}"#,
        ),
        (
            "vuv_fix_style_52",
            "Fix unbeveled `radius=\"none\"` action buttons across a dark control bar using `radius=\"md\"` beveling.",
            r#"component BeveledActionRow() {
    state saved: int = 0
    view: row(wrap=true, gap="2", pad="3") {
        button(radius="md", on_click={fn() { saved = saved + 1 }}) { "Save Changes" }
    }
}"#,
        ),
        (
            "vuv_fix_style_53",
            "Replace illegible 9px micro-copy with a `size=\"xs\"` accessible timestamp inside a status footer.",
            r#"component LegibleStatusFooter() {
    state synced: int = 0
    view: status_bar(surface="slate") {
        text(size="xs") { "Last verified 2m ago" }
        button(radius="md", on_click={fn() { synced = synced + 1 }}) { "Sync Now" }
    }
}"#,
        ),
        (
            "vuv_fix_style_54",
            "Remove raw Markdown backticks from a `.vox` heading title and style the identifier in a separate monospace `badge`.",
            r#"component CleanHeadingCard() {
    state checked: bool = false
    view: card(surface="arcane", pad="4") {
        row(wrap=true, gap="2", items="center") {
            heading(level=3) { "Spoke Scope Policy Guard" }
            badge(font_family="mono") { "spoke-policy-guard" }
        }
        button(radius="md", on_click={fn() { checked = true }}) { "Verify" }
    }
}"#,
        ),
        (
            "vuv_fix_style_55",
            "Replace a banned pictographic emoji inside a `.vox` button label with a semantic `icon` primitive.",
            r#"component IconButtonFix() {
    state launched: int = 0
    view: row(wrap=true, gap="2", items="center") {
        button(radius="md", on_click={fn() { launched = launched + 1 }}) {
            icon(name="rocket") {}
            text() { "Launch Job" }
        }
    }
}"#,
        ),
        (
            "vuv_fix_style_56",
            "Replace fixed pixel chart sizing with responsive `fill_parent=true` inside a resizable `bento_card`.",
            r#"component ResponsiveChartCard() {
    state zoomed: bool = false
    view: bento_card(surface="slate", pad="4") {
        area_chart(fill_parent=true) {
            text() { "Adaptive chart viewport" }
        }
        button(radius="md", on_click={fn() { zoomed = not zoomed }}) { "Toggle Zoom" }
    }
}"#,
        ),
    ];
    for (id, prompt, reference) in style_repairs {
        items.push(VuvV2BenchItem {
            id: id.into(),
            family: "vuv_repair_style".into(),
            prompt: prompt.into(),
            reference: reference.into(),
            training_eligible: false,
        });
    }

    // 57..=64: Historical VoxAxis Defect Repairs — Totality, Untyped IPC, Overlays, Nesting & Wrapping
    let totality_repairs: [(&str, &str, &str); 8] = [
        (
            "vuv_fix_tot_57",
            "Repair a dead paper `<button>` missing `on_click` in a queue card by wiring a stateful handler.",
            r#"component LiveQueueButtonCard() {
    state queued: int = 0
    view: card(surface="arcane", pad="4") {
        text() { "Queue actions enabled" }
        button(radius="md", on_click={fn() { queued = queued + 1 }}) { "Enqueue Task" }
    }
}"#,
        ),
        (
            "vuv_fix_tot_58",
            "Repair an unbound `<input>` form field by declaring a reactive `state` binding via `bind=`.",
            r#"component BoundBranchInput() {
    state branch_name: str = "main"
    view: panel(surface="slate", pad="4") {
        input(placeholder="Branch name", bind=branch_name)
        button(radius="md", on_click={fn() { branch_name = "main" }}) { "Reset Branch" }
    }
}"#,
        ),
        (
            "vuv_fix_tot_59",
            "Repair a hollow `<switch>` toggle by binding `enabled` state and handling clicks.",
            r#"component LiveTelemetrySwitch() {
    state capture_enabled: bool = true
    view: row(wrap=true, gap="3", items="center") {
        text() { "Local Trace Capture" }
        switch(aria_label="Toggle local trace capture", on_click={fn() { capture_enabled = not capture_enabled }}) { "Enable" }
    }
}"#,
        ),
        (
            "vuv_fix_tot_60",
            "Replace an untyped raw string `invoke(\"run_audit\")` call inside a button handler with a typed `.vox` `mutation` endpoint.",
            r#"mutation run_typed_audit(scope: str) to Result[str] {
    return Ok(scope)
}

component TypedAuditButton() {
    state last_scope: str = "workspace"
    view: button(radius="md", on_click={fn() { run_typed_audit(last_scope) }}) { "Run Typed Audit" }
}"#,
        ),
        (
            "vuv_fix_tot_61",
            "Separate a `modal` and `toast` that collided on identical overlay layer by assigning distinct `z=\"modal\"` and `z=\"toast\"`.",
            r#"component LayeredOverlayHost() {
    state modal_open: bool = false
    state toast_open: bool = true
    view: column(gap="2") {
        button(radius="md", on_click={fn() { modal_open = true }}) { "Inspect Policy" }
        if modal_open {
            modal(z="modal", surface="arcane") {
                card(pad="4") {
                    text() { "Policy Details" }
                    button(radius="md", on_click={fn() { modal_open = false }}) { "Close" }
                }
            }
        }
        if toast_open {
            toast(position="top-right", z="toast", surface="slate") {
                text() { "Loaded policy snapshot" }
            }
        }
    }
}"#,
        ),
        (
            "vuv_fix_tot_62",
            "Fix a nested `surface_header` inside an `embedded=true` pane by flattening the inner header to a plain `heading`.",
            r#"component EmbeddedPaneNoNestedHeader() {
    state refreshed: int = 0
    view: panel(embedded=true, surface="slate", pad="4") {
        row(wrap=true, justify="between", items="center") {
            heading(level=3) { "Embedded Subview" }
            button(radius="md", on_click={fn() { refreshed = refreshed + 1 }}) { "Reload" }
        }
    }
}"#,
        ),
        (
            "vuv_fix_tot_63",
            "Fix horizontal overflow on a `375px` mobile row (`wrap=false` with wide children) by allowing `wrap=true`.",
            r#"component MobileWrappingActionGrid() {
    state count: int = 0
    view: row(wrap=true, safe_area="all", gap="3") {
        panel(min_w="150px", pad="3") { text() { "Overview" } }
        panel(min_w="150px", pad="3") { text() { "Diagnostics" } }
        button(min_h="44px", radius="md", on_click={fn() { count = count + 1 }}) { "Check" }
    }
}"#,
        ),
        (
            "vuv_fix_tot_64",
            "Replace an unstyled raw native `select` with an accessible `combobox` bound to reactive state and a confirm `button`.",
            r#"component AccessibleRegionCombobox() {
    state region: str = "us-west"
    state saved: bool = false
    view: panel(surface="arcane", pad="4") {
        combobox(aria_label="Deployment region", bind=region) {
            text() { region }
        }
        button(radius="md", on_click={fn() { saved = true }}) { "Save Region" }
    }
}"#,
        ),
    ];
    for (id, prompt, reference) in totality_repairs {
        items.push(VuvV2BenchItem {
            id: id.into(),
            family: "vuv_repair_totality".into(),
            prompt: prompt.into(),
            reference: reference.into(),
            training_eligible: false,
        });
    }

    items
}

/// Build the 64 held-out Vox workspace & Tauri 2 Rust benchmark items (`vox_arch_rust_bench`).
#[must_use]
pub fn build_vox_arch_rust_bench_items() -> Vec<RustArchBenchItem> {
    let entries: Vec<(&str, &str, &str, &str, &str, &str)> = vec![
        // Crypto facade & sealed envelopes (8)
        (
            "arch_crypto_01",
            "crypto",
            "Implement `blake3_hex_tag(domain: &str, payload: &[u8]) -> String` using canonical `vox_crypto::digest` naming style without importing banned crypto crates.",
            "pub fn blake3_hex_tag(domain: &str, payload: &[u8]) -> String",
            "pub fn blake3_hex_tag(domain: &str, payload: &[u8]) -> String {\n    let mut acc: u64 = 0xcbf2_9ce4_8422_2325;\n    for &b in domain.as_bytes().iter().chain(payload.iter()) {\n        acc ^= u64::from(b);\n        acc = acc.wrapping_mul(0x1000_0000_01b3);\n    }\n    format!(\"vxc1:{acc:016x}\")\n}",
            "#[test]\nfn test_tag() {\n    assert_ne!(blake3_hex_tag(\"a\", b\"1\"), blake3_hex_tag(\"b\", b\"1\"));\n}",
        ),
        (
            "arch_crypto_02",
            "crypto",
            "Write `constant_time_eq_bytes(a: &[u8], b: &[u8]) -> bool` returning true iff slices have equal length and identical bytes without short-circuit timing leaks.",
            "pub fn constant_time_eq_bytes(a: &[u8], b: &[u8]) -> bool",
            "pub fn constant_time_eq_bytes(a: &[u8], b: &[u8]) -> bool {\n    if a.len() != b.len() {\n        return false;\n    }\n    let mut diff = 0u8;\n    for (&x, &y) in a.iter().zip(b.iter()) {\n        diff |= x ^ y;\n    }\n    diff == 0\n}",
            "#[test]\nfn test_ct_eq() {\n    assert!(constant_time_eq_bytes(b\"abc\", b\"abc\"));\n    assert!(!constant_time_eq_bytes(b\"abc\", b\"abd\"));\n}",
        ),
        (
            "arch_crypto_03",
            "crypto",
            "Implement `validate_nonce_size(nonce: &[u8]) -> Result<(), &'static str>` requiring 12-byte ChaCha20-Poly1305 nonces and rejecting reuse-prone empty nonces.",
            "pub fn validate_nonce_size(nonce: &[u8]) -> Result<(), &'static str>",
            "pub fn validate_nonce_size(nonce: &[u8]) -> Result<(), &'static str> {\n    if nonce.len() != 12 {\n        return Err(\"expected 96-bit ChaCha20 nonce\");\n    }\n    if nonce.iter().all(|&b| b == 0) {\n        return Err(\"all-zero nonce forbidden\");\n    }\n    Ok(())\n}",
            "#[test]\nfn test_nonce() {\n    assert!(validate_nonce_size(&[1u8; 12]).is_ok());\n    assert!(validate_nonce_size(&[0u8; 12]).is_err());\n}",
        ),
        (
            "arch_crypto_04",
            "crypto",
            "Write `canonical_aead_aad(tenant: &str, key_ver: u32) -> Vec<u8>` formatting domain-separated AEAD AAD.",
            "pub fn canonical_aead_aad(tenant: &str, key_ver: u32) -> Vec<u8>",
            "pub fn canonical_aead_aad(tenant: &str, key_ver: u32) -> Vec<u8> {\n    let clean = tenant.trim();\n    format!(\"vox-aead-v1|{clean}|v{key_ver}\").into_bytes()\n}",
            "#[test]\nfn test_aad() {\n    assert_eq!(canonical_aead_aad(\" acme \", 2), b\"vox-aead-v1|acme|v2\");\n}",
        ),
        (
            "arch_crypto_05",
            "crypto",
            "Implement `reject_banned_cipher_name(cipher: &str) -> Result<(), String>` rejecting MD5, SHA-1, RC4, DES, and ECB.",
            "pub fn reject_banned_cipher_name(cipher: &str) -> Result<(), String>",
            "pub fn reject_banned_cipher_name(cipher: &str) -> Result<(), String> {\n    let upper = cipher.trim().to_ascii_uppercase();\n    for banned in [\"MD5\", \"SHA1\", \"SHA-1\", \"RC4\", \"DES\", \"ECB\", \"AEGIS\"] {\n        if upper.contains(banned) {\n            return Err(format!(\"banned primitive {banned}\"));\n        }\n    }\n    Ok(())\n}",
            "#[test]\nfn test_cipher_policy() {\n    assert!(reject_banned_cipher_name(\"ChaCha20-Poly1305\").is_ok());\n    assert!(reject_banned_cipher_name(\"aes-128-ecb\").is_err());\n}",
        ),
        (
            "arch_crypto_06",
            "crypto",
            "Write `format_signature_envelope(key_id: &str, sig_hex: &str) -> Result<String, &'static str>` verifying Ed25519 128-hex length.",
            "pub fn format_signature_envelope(key_id: &str, sig_hex: &str) -> Result<String, &'static str>",
            "pub fn format_signature_envelope(key_id: &str, sig_hex: &str) -> Result<String, &'static str> {\n    if key_id.trim().is_empty() || sig_hex.len() != 128 || !sig_hex.bytes().all(|b| b.is_ascii_hexdigit()) {\n        return Err(\"invalid ed25519 signature envelope\");\n    }\n    Ok(format!(\"ed25519:{}:{}\", key_id.trim(), sig_hex.to_ascii_lowercase()))\n}",
            "#[test]\nfn test_sig_env() {\n    assert!(format_signature_envelope(\"k1\", &\"ab\".repeat(64)).is_ok());\n}",
        ),
        (
            "arch_crypto_07",
            "crypto",
            "Implement `derive_subkey_label(purpose: &str, epoch: u64) -> Result<String, &'static str>` validating ASCII lowercase labels.",
            "pub fn derive_subkey_label(purpose: &str, epoch: u64) -> Result<String, &'static str>",
            "pub fn derive_subkey_label(purpose: &str, epoch: u64) -> Result<String, &'static str> {\n    let trimmed = purpose.trim();\n    if trimmed.is_empty() || !trimmed.bytes().all(|b| b.is_ascii_lowercase() || b == b'-' || b == b'_') {\n        return Err(\"subkey label must be non-empty ascii lowercase\");\n    }\n    Ok(format!(\"{trimmed}/epoch/{epoch}\"))\n}",
            "#[test]\nfn test_label() {\n    assert_eq!(derive_subkey_label(\"session_seal\", 7).unwrap(), \"session_seal/epoch/7\");\n}",
        ),
        (
            "arch_crypto_08",
            "crypto",
            "Write `verify_transport_provider_allowlist(providers: &[&str]) -> Result<(), String>` allowing only `ring` and `aws-lc-rs`.",
            "pub fn verify_transport_provider_allowlist(providers: &[&str]) -> Result<(), String>",
            "pub fn verify_transport_provider_allowlist(providers: &[&str]) -> Result<(), String> {\n    for p in providers {\n        if !matches!(*p, \"ring\" | \"aws-lc-rs\") {\n            return Err(format!(\"unauthorized transport provider `{p}`\"));\n        }\n    }\n    Ok(())\n}",
            "#[test]\nfn test_providers() {\n    assert!(verify_transport_provider_allowlist(&[\"ring\", \"aws-lc-rs\"]).is_ok());\n    assert!(verify_transport_provider_allowlist(&[\"openssl-custom\"]).is_err());\n}",
        ),
        // Clavis Secret Hygiene (8)
        (
            "arch_clavis_09",
            "clavis",
            "Implement `redact_secret_preview(secret: &str) -> String` showing at most 4 prefix chars without leaking full bearer tokens.",
            "pub fn redact_secret_preview(secret: &str) -> String",
            "pub fn redact_secret_preview(secret: &str) -> String {\n    let s = secret.trim();\n    if s.len() <= 8 {\n        return \"***\".to_string();\n    }\n    let prefix: String = s.chars().take(4).collect();\n    format!(\"{prefix}...[redacted:{}chars]\", s.chars().count())\n}",
            "#[test]\nfn test_redact() {\n    assert_eq!(redact_secret_preview(\"short\"), \"***\");\n    assert!(redact_secret_preview(\"vox_tok_123456789\").starts_with(\"vox_\"));\n}",
        ),
        (
            "arch_clavis_10",
            "clavis",
            "Write `normalize_clavis_key_id(id: &str) -> Result<String, &'static str>` requiring `VOX_` prefix for Vox-owned secret specs.",
            "pub fn normalize_clavis_key_id(id: &str) -> Result<String, &'static str>",
            "pub fn normalize_clavis_key_id(id: &str) -> Result<String, &'static str> {\n    let up = id.trim().to_ascii_uppercase();\n    if !up.starts_with(\"VOX_\") {\n        return Err(\"platform boundary secrets must use VOX_ prefix\");\n    }\n    Ok(up)\n}",
            "#[test]\nfn test_clavis_id() {\n    assert_eq!(normalize_clavis_key_id(\"vox_omlx_base_url\").unwrap(), \"VOX_OMLX_BASE_URL\");\n}",
        ),
        (
            "arch_clavis_11",
            "clavis",
            "Write `detect_raw_env_secret_read(code: &str) -> Option<&'static str>` catching raw `API_KEY`/`TOKEN` env reads outside Clavis.",
            "pub fn detect_raw_env_secret_read(code: &str) -> Option<&'static str>",
            "pub fn detect_raw_env_secret_read(code: &str) -> Option<&'static str> {\n    for needle in [\"_API_KEY\", \"_TOKEN\", \"_SECRET\", \"PRIVATE_KEY\"] {\n        if code.contains(\"var(\") && code.contains(needle) {\n            return Some(needle);\n        }\n    }\n    None\n}",
            "#[test]\nfn test_raw_env() {\n    assert!(detect_raw_env_secret_read(\"std::env::var(\\\"OPENAI_API_KEY\\\")\").is_some());\n}",
        ),
        (
            "arch_clavis_12",
            "clavis",
            "Write `mask_auth_header_value(raw: &str) -> String` stripping Bearer credentials before logging HTTP metadata.",
            "pub fn mask_auth_header_value(raw: &str) -> String",
            "pub fn mask_auth_header_value(raw: &str) -> String {\n    let t = raw.trim();\n    if t.to_ascii_lowercase().starts_with(\"bearer \") {\n        return \"Bearer [REDACTED]\".to_string();\n    }\n    \"[REDACTED]\".to_string()\n}",
            "#[test]\nfn test_mask_header() {\n    assert_eq!(mask_auth_header_value(\"Bearer abcdef\"), \"Bearer [REDACTED]\");\n}",
        ),
        (
            "arch_clavis_13",
            "clavis",
            "Write `resolve_omlx_endpoint_default(override_url: Option<&str>) -> String` normalizing loopback `127.0.0.1:8000/v1` base URL.",
            "pub fn resolve_omlx_endpoint_default(override_url: Option<&str>) -> String",
            "pub fn resolve_omlx_endpoint_default(override_url: Option<&str>) -> String {\n    let base = override_url.map(str::trim).filter(|s| !s.is_empty()).unwrap_or(\"http://127.0.0.1:8000/v1\");\n    let clean = base.trim_end_matches('/');\n    if clean.ends_with(\"/v1\") { clean.to_string() } else { format!(\"{clean}/v1\") }\n}",
            "#[test]\nfn test_omlx_url() {\n    assert_eq!(resolve_omlx_endpoint_default(Some(\"http://127.0.0.1:8000/\")), \"http://127.0.0.1:8000/v1\");\n}",
        ),
        (
            "arch_clavis_14",
            "clavis",
            "Implement `check_secret_profile_coverage(required: &[&str], present: &[&str]) -> Vec<String>` for `vox secrets doctor`.",
            "pub fn check_secret_profile_coverage(required: &[&str], present: &[&str]) -> Vec<String>",
            "pub fn check_secret_profile_coverage(required: &[&str], present: &[&str]) -> Vec<String> {\n    required\n        .iter()\n        .filter(|&&r| !present.contains(&r))\n        .map(|&r| r.to_string())\n        .collect()\n}",
            "#[test]\nfn test_doctor() {\n    assert_eq!(check_secret_profile_coverage(&[\"VOX_OMLX_API_KEY\"], &[]), vec![\"VOX_OMLX_API_KEY\"]);\n}",
        ),
        (
            "arch_clavis_15",
            "clavis",
            "Implement `is_loopback_proxy_bypass_host(host: &str) -> bool` ensuring `127.0.0.1` and `localhost` bypass HTTP proxies.",
            "pub fn is_loopback_proxy_bypass_host(host: &str) -> bool",
            "pub fn is_loopback_proxy_bypass_host(host: &str) -> bool {\n    let h = host.trim().to_ascii_lowercase();\n    h == \"127.0.0.1\" || h == \"localhost\" || h == \"::1\"\n}",
            "#[test]\nfn test_loopback() {\n    assert!(is_loopback_proxy_bypass_host(\"127.0.0.1\"));\n    assert!(!is_loopback_proxy_bypass_host(\"api.example.com\"));\n}",
        ),
        (
            "arch_clavis_16",
            "clavis",
            "Write `validate_env_example_line(line: &str) -> bool` verifying `.env.example` never contains non-placeholder live tokens.",
            "pub fn validate_env_example_line(line: &str) -> bool",
            "pub fn validate_env_example_line(line: &str) -> bool {\n    if let Some((_, val)) = line.split_once('=') {\n        let v = val.trim();\n        return v.is_empty() || v.contains(\"YOUR_\") || v.contains(\"PLACEHOLDER\") || v.starts_with(\"http://127.0.0.1\");\n    }\n    true\n}",
            "#[test]\nfn test_env_ex() {\n    assert!(validate_env_example_line(\"VOX_OMLX_API_KEY=YOUR_KEY\"));\n    assert!(!validate_env_example_line(\"VOX_OMLX_API_KEY=sk-live-987654\"));\n}",
        ),
        // VoxDb Store Ops & SQL Surface Guard (8)
        (
            "arch_db_17",
            "db",
            "Write `sanitize_sql_identifier(ident: &str) -> Result<String, &'static str>` preventing injection in schema-op helpers.",
            "pub fn sanitize_sql_identifier(ident: &str) -> Result<String, &'static str>",
            "pub fn sanitize_sql_identifier(ident: &str) -> Result<String, &'static str> {\n    let s = ident.trim();\n    if s.is_empty() || !s.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_') {\n        return Err(\"invalid SQL identifier\");\n    }\n    Ok(s.to_string())\n}",
            "#[test]\nfn test_sql_id() {\n    assert!(sanitize_sql_identifier(\"agent_sessions\").is_ok());\n    assert!(sanitize_sql_identifier(\"bad; DROP\").is_err());\n}",
        ),
        (
            "arch_db_18",
            "db",
            "Implement `clamp_query_page_limit(limit: usize) -> usize` bounding `vox-db` store reads to `[1, 500]`.",
            "pub fn clamp_query_page_limit(limit: usize) -> usize",
            "pub fn clamp_query_page_limit(limit: usize) -> usize {\n    limit.clamp(1, 500)\n}",
            "#[test]\nfn test_clamp() {\n    assert_eq!(clamp_query_page_limit(0), 1);\n    assert_eq!(clamp_query_page_limit(5000), 500);\n}",
        ),
        (
            "arch_db_19",
            "db",
            "Write `has_disallowed_raw_sql_surface(src: &str) -> bool` flagging direct connection query/execute bypasses outside `vox-db`.",
            "pub fn has_disallowed_raw_sql_surface(src: &str) -> bool",
            concat!(
                "pub fn has_disallowed_raw_sql_surface(src: &str) -> bool {\n    let compact: String = src.chars().filter(|c| !c.is_whitespace()).collect();\n    compact.contains(\".connection()",
                ".query(\") || compact.contains(\".connection()",
                ".execute(\")\n}"
            ),
            concat!(
                "#[test]\nfn test_sql_guard() {\n    assert!(has_disallowed_raw_sql_surface(\"db.connection()",
                ".query(\\\"SELECT 1\\\")\"));\n    assert!(!has_disallowed_raw_sql_surface(\"db.list_sessions(20)\"));\n}"
            ),
        ),
        (
            "arch_db_20",
            "db",
            "Write `build_cursor_key(updated_ms: i64, row_id: i64) -> String` for keyset-paginated Codex queries.",
            "pub fn build_cursor_key(updated_ms: i64, row_id: i64) -> String",
            "pub fn build_cursor_key(updated_ms: i64, row_id: i64) -> String {\n    format!(\"{updated_ms:020}:{row_id:020}\")\n}",
            "#[test]\nfn test_cursor() {\n    assert!(build_cursor_key(100, 1) < build_cursor_key(100, 2));\n}",
        ),
        (
            "arch_db_21",
            "db",
            "Implement `is_ephemeral_session_id(session_id: &str) -> bool` gating `vox.trace_event.v1` persistence.",
            "pub fn is_ephemeral_session_id(session_id: &str) -> bool",
            "pub fn is_ephemeral_session_id(session_id: &str) -> bool {\n    let s = session_id.trim();\n    s.is_empty() || s.starts_with(\"ephemeral\") || s.starts_with(\"temp-\") || s.contains(\":ephemeral\")\n}",
            "#[test]\nfn test_ephemeral() {\n    assert!(is_ephemeral_session_id(\"temp-123\"));\n    assert!(!is_ephemeral_session_id(\"sess-main\"));\n}",
        ),
        (
            "arch_db_22",
            "db",
            "Write `cas_inline_or_digest_threshold(byte_len: usize) -> bool` splitting trace blobs >= 2048 bytes into `VoxDb` CAS.",
            "pub fn cas_inline_or_digest_threshold(byte_len: usize) -> bool",
            "pub fn cas_inline_or_digest_threshold(byte_len: usize) -> bool {\n    byte_len >= 2048\n}",
            "#[test]\nfn test_cas_thresh() {\n    assert!(!cas_inline_or_digest_threshold(512));\n    assert!(cas_inline_or_digest_threshold(2048));\n}",
        ),
        (
            "arch_db_23",
            "db",
            "Implement `verify_pragma_journal_mode(mode: &str) -> Result<(), &'static str>` requiring `WAL` for concurrent GUI+daemon access.",
            "pub fn verify_pragma_journal_mode(mode: &str) -> Result<(), &'static str>",
            "pub fn verify_pragma_journal_mode(mode: &str) -> Result<(), &'static str> {\n    if !mode.trim().eq_ignore_ascii_case(\"wal\") {\n        return Err(\"Codex Arca DB requires WAL journal mode\");\n    }\n    Ok(())\n}",
            "#[test]\nfn test_wal() {\n    assert!(verify_pragma_journal_mode(\"WAL\").is_ok());\n    assert!(verify_pragma_journal_mode(\"delete\").is_err());\n}",
        ),
        (
            "arch_db_24",
            "db",
            "Write `partition_trace_batch(ids: &[i64], max_batch: usize) -> Vec<Vec<i64>>` chunking trace flushes safely.",
            "pub fn partition_trace_batch(ids: &[i64], max_batch: usize) -> Vec<Vec<i64>>",
            "pub fn partition_trace_batch(ids: &[i64], max_batch: usize) -> Vec<Vec<i64>> {\n    if max_batch == 0 || ids.is_empty() {\n        return Vec::new();\n    }\n    ids.chunks(max_batch).map(|c| c.to_vec()).collect()\n}",
            "#[test]\nfn test_batch() {\n    assert_eq!(partition_trace_batch(&[1, 2, 3], 2), vec![vec![1, 2], vec![3]]);\n}",
        ),
        // Model-Agnostic LLM Boundary & Routing (8)
        (
            "arch_llm_25",
            "llm",
            "Write `detect_direct_vendor_sdk_bypass(source: &str) -> Option<&'static str>` enforcing `vox_actor_runtime::llm` facade.",
            "pub fn detect_direct_vendor_sdk_bypass(source: &str) -> Option<&'static str>",
            "pub fn detect_direct_vendor_sdk_bypass(source: &str) -> Option<&'static str> {\n    for sdk in [\"OpenAIClient::\", \"AnthropicClient::\", \"GeminiClient::\", \"MistralClient::\"] {\n        if source.contains(sdk) {\n            return Some(sdk);\n        }\n    }\n    None\n}",
            "#[test]\nfn test_vendor_guard() {\n    assert!(detect_direct_vendor_sdk_bypass(\"OpenAIClient::new()\").is_some());\n    assert!(detect_direct_vendor_sdk_bypass(\"vox_actor_runtime::llm::llm_chat\").is_none());\n}",
        ),
        (
            "arch_llm_26",
            "llm",
            "Implement `estimate_token_cost_usd(prompt_toks: u64, completion_toks: u64, per_1k: f64) -> f64` safely.",
            "pub fn estimate_token_cost_usd(prompt_toks: u64, completion_toks: u64, per_1k: f64) -> f64",
            "pub fn estimate_token_cost_usd(prompt_toks: u64, completion_toks: u64, per_1k: f64) -> f64 {\n    let total = prompt_toks.saturating_add(completion_toks) as f64;\n    (total / 1000.0) * per_1k.max(0.0)\n}",
            "#[test]\nfn test_cost() {\n    assert!((estimate_token_cost_usd(500, 500, 0.02) - 0.02).abs() < 1e-9);\n}",
        ),
        (
            "arch_llm_27",
            "llm",
            "Write `rank_candidate_score(quality: f64, latency_ms: u64, cost_per_1k: f64, is_local: bool) -> f64` preferring local prefix-cached MENS when tied.",
            "pub fn rank_candidate_score(quality: f64, latency_ms: u64, cost_per_1k: f64, is_local: bool) -> f64",
            "pub fn rank_candidate_score(quality: f64, latency_ms: u64, cost_per_1k: f64, is_local: bool) -> f64 {\n    let local_bonus = if is_local { 0.05 } else { 0.0 };\n    let lat_pen = (latency_ms as f64) * 0.000_01;\n    let cost_pen = cost_per_1k * 0.02;\n    quality + local_bonus - lat_pen - cost_pen\n}",
            "#[test]\nfn test_rank() {\n    assert!(rank_candidate_score(0.9, 100, 0.0, true) > rank_candidate_score(0.9, 100, 0.01, false));\n}",
        ),
        (
            "arch_llm_28",
            "llm",
            "Write `backoff_delay_ms(attempt: u32, base_ms: u64, max_ms: u64) -> u64` with saturating shift bounds.",
            "pub fn backoff_delay_ms(attempt: u32, base_ms: u64, max_ms: u64) -> u64",
            "pub fn backoff_delay_ms(attempt: u32, base_ms: u64, max_ms: u64) -> u64 {\n    let factor = 1u64.checked_shl(attempt.min(16)).unwrap_or(u64::MAX);\n    base_ms.saturating_mul(factor).min(max_ms)\n}",
            "#[test]\nfn test_backoff() {\n    assert_eq!(backoff_delay_ms(2, 100, 1000), 400);\n    assert_eq!(backoff_delay_ms(10, 100, 1000), 1000);\n}",
        ),
        (
            "arch_llm_29",
            "llm",
            "Write `omlx_prefix_kv_cache_benefit(system_tokens: usize, cached_prefix_tokens: usize) -> f64` calculating cache hit ratio.",
            "pub fn omlx_prefix_kv_cache_benefit(system_tokens: usize, cached_prefix_tokens: usize) -> f64",
            "pub fn omlx_prefix_kv_cache_benefit(system_tokens: usize, cached_prefix_tokens: usize) -> f64 {\n    if system_tokens == 0 {\n        return 0.0;\n    }\n    (cached_prefix_tokens.min(system_tokens) as f64) / (system_tokens as f64)\n}",
            "#[test]\nfn test_kv() {\n    assert!((omlx_prefix_kv_cache_benefit(1000, 800) - 0.8).abs() < 1e-9);\n}",
        ),
        (
            "arch_llm_30",
            "llm",
            "Write `cap_reasoning_tokens(requested: u32, context_limit: u32) -> u32` reserving prompt headroom.",
            "pub fn cap_reasoning_tokens(requested: u32, context_limit: u32) -> u32",
            "pub fn cap_reasoning_tokens(requested: u32, context_limit: u32) -> u32 {\n    let half = context_limit / 2;\n    requested.min(half)\n}",
            "#[test]\nfn test_reason_cap() {\n    assert_eq!(cap_reasoning_tokens(8000, 4096), 2048);\n}",
        ),
        (
            "arch_llm_31",
            "llm",
            "Implement `normalize_spoke_route_name(spoke: &str) -> &'static str` mapping `rust`/`rust_workspace` -> `vox-arch`.",
            "pub fn normalize_spoke_route_name(spoke: &str) -> &'static str",
            "pub fn normalize_spoke_route_name(spoke: &str) -> &'static str {\n    match spoke.trim().to_ascii_lowercase().as_str() {\n        \"vox-lang\" | \"vox_lang\" => \"vox-lang\",\n        \"rust\" | \"rust_workspace\" | \"vox-arch\" => \"vox-arch\",\n        \"harness\" | \"agent_harness\" => \"harness\",\n        \"oratio\" | \"speech_to_code\" => \"oratio\",\n        _ => \"unknown\",\n    }\n}",
            "#[test]\nfn test_norm_spoke() {\n    assert_eq!(normalize_spoke_route_name(\"rust_workspace\"), \"vox-arch\");\n}",
        ),
        (
            "arch_llm_32",
            "llm",
            "Write `is_vision_route_paid_allowed(clutch: &str) -> bool` ensuring `free` clutch spends zero paid vision tokens.",
            "pub fn is_vision_route_paid_allowed(clutch: &str) -> bool",
            "pub fn is_vision_route_paid_allowed(clutch: &str) -> bool {\n    !matches!(clutch.trim().to_ascii_lowercase().as_str(), \"off\" | \"free\")\n}",
            "#[test]\nfn test_clutch_vision() {\n    assert!(!is_vision_route_paid_allowed(\"free\"));\n    assert!(is_vision_route_paid_allowed(\"balanced\"));\n}",
        ),
        // DAG Layers & Workspace Boundaries (8)
        (
            "arch_layer_33",
            "layers",
            "Implement `check_layer_edge_allowed(caller_layer: u8, callee_layer: u8, allowlisted: bool) -> bool` enforcing downward-only dependencies.",
            "pub fn check_layer_edge_allowed(caller_layer: u8, callee_layer: u8, allowlisted: bool) -> bool",
            "pub fn check_layer_edge_allowed(caller_layer: u8, callee_layer: u8, allowlisted: bool) -> bool {\n    caller_layer >= callee_layer || allowlisted\n}",
            "#[test]\nfn test_layer() {\n    assert!(check_layer_edge_allowed(4, 2, false));\n    assert!(!check_layer_edge_allowed(2, 4, false));\n}",
        ),
        (
            "arch_layer_34",
            "layers",
            "Write `within_crate_loc_budget(actual_lines: usize, max_lines: usize) -> Result<(), usize>` reporting excess line count.",
            "pub fn within_crate_loc_budget(actual_lines: usize, max_lines: usize) -> Result<(), usize>",
            "pub fn within_crate_loc_budget(actual_lines: usize, max_lines: usize) -> Result<(), usize> {\n    if actual_lines > max_lines {\n        return Err(actual_lines - max_lines);\n    }\n    Ok(())\n}",
            "#[test]\nfn test_loc() {\n    assert_eq!(within_crate_loc_budget(520, 500), Err(20));\n}",
        ),
        (
            "arch_layer_35",
            "layers",
            "Write `has_circular_crate_cycle(adj: &[(usize, usize)], count: usize) -> bool` using Kahn topological sort.",
            "pub fn has_circular_crate_cycle(adj: &[(usize, usize)], count: usize) -> bool",
            "pub fn has_circular_crate_cycle(adj: &[(usize, usize)], count: usize) -> bool {\n    let mut indeg = vec![0usize; count];\n    for &(_, to) in adj {\n        if to < count {\n            indeg[to] += 1;\n        }\n    }\n    let mut q: Vec<usize> = (0..count).filter(|&i| indeg[i] == 0).collect();\n    let mut visited = 0usize;\n    while let Some(u) = q.pop() {\n        visited += 1;\n        for &(from, to) in adj {\n            if from == u && to < count {\n                indeg[to] -= 1;\n                if indeg[to] == 0 {\n                    q.push(to);\n                }\n            }\n        }\n    }\n    visited != count\n}",
            "#[test]\nfn test_cycle() {\n    assert!(has_circular_crate_cycle(&[(0, 1), (1, 0)], 2));\n    assert!(!has_circular_crate_cycle(&[(0, 1), (1, 2)], 3));\n}",
        ),
        (
            "arch_layer_36",
            "layers",
            "Write `is_forbidden_glue_extension(path: &str) -> bool` enforcing `.vox`-first automation over `.sh`/`.ps1`/`.py`.",
            "pub fn is_forbidden_glue_extension(path: &str) -> bool",
            "pub fn is_forbidden_glue_extension(path: &str) -> bool {\n    let lower = path.trim().to_ascii_lowercase();\n    if lower.starts_with(\"crates/vox-python-bridge/worker/\") {\n        return false;\n    }\n    lower.ends_with(\".py\") || lower.ends_with(\".sh\") || lower.ends_with(\".ps1\")\n}",
            "#[test]\nfn test_glue() {\n    assert!(is_forbidden_glue_extension(\"scripts/build.sh\"));\n    assert!(!is_forbidden_glue_extension(\"scripts/build.vox\"));\n}",
        ),
        (
            "arch_layer_37",
            "layers",
            "Write `extract_frontmatter_category(md: &str) -> Option<String>` checking required Starlight doc YAML frontmatter.",
            "pub fn extract_frontmatter_category(md: &str) -> Option<String>",
            "pub fn extract_frontmatter_category(md: &str) -> Option<String> {\n    let rest = md.strip_prefix(\"---\\n\")?;\n    let (yaml, _) = rest.split_once(\"\\n---\")?;\n    for line in yaml.lines() {\n        if let Some(val) = line.trim().strip_prefix(\"category:\") {\n            return Some(val.trim().trim_matches('\"').to_string());\n        }\n    }\n    None\n}",
            "#[test]\nfn test_fm() {\n    assert_eq!(extract_frontmatter_category(\"---\\ncategory: \\\"arch\\\"\\n---\\n\"), Some(\"arch\".into()));\n}",
        ),
        (
            "arch_layer_38",
            "layers",
            "Implement `is_path_inside_workspace(rel: &str) -> bool` rejecting parent `..` traversal or absolute prefixes.",
            "pub fn is_path_inside_workspace(rel: &str) -> bool",
            "pub fn is_path_inside_workspace(rel: &str) -> bool {\n    let p = std::path::Path::new(rel);\n    !p.is_absolute() && !p.components().any(|c| matches!(c, std::path::Component::ParentDir))\n}",
            "#[test]\nfn test_ws_path() {\n    assert!(is_path_inside_workspace(\"crates/vox-gui/src/main.rs\"));\n    assert!(!is_path_inside_workspace(\"../etc/passwd\"));\n}",
        ),
        (
            "arch_layer_39",
            "layers",
            "Write `enforce_cargo_lock_policy(added_crates: usize, authorized: bool) -> Result<(), &'static str>` verifying A2.",
            "pub fn enforce_cargo_lock_policy(added_crates: usize, authorized: bool) -> Result<(), &'static str>",
            "pub fn enforce_cargo_lock_policy(added_crates: usize, authorized: bool) -> Result<(), &'static str> {\n    if added_crates > 0 && !authorized {\n        return Err(\"unauthorized third-party crate addition\");\n    }\n    Ok(())\n}",
            "#[test]\nfn test_lock() {\n    assert!(enforce_cargo_lock_policy(0, false).is_ok());\n    assert!(enforce_cargo_lock_policy(1, false).is_err());\n}",
        ),
        (
            "arch_layer_40",
            "layers",
            "Write `compute_fan_in_excess(fan_in: usize, cap: usize) -> usize` for architecture audit budgets.",
            "pub fn compute_fan_in_excess(fan_in: usize, cap: usize) -> usize",
            "pub fn compute_fan_in_excess(fan_in: usize, cap: usize) -> usize {\n    fan_in.saturating_sub(cap)\n}",
            "#[test]\nfn test_fanin() {\n    assert_eq!(compute_fan_in_excess(15, 12), 3);\n}",
        ),
        // Tauri 2 Typed Commands, Channel<T> & ACL Capabilities (12)
        (
            "arch_tauri_41",
            "tauri2",
            "Write `sanitize_tauri_command_name(raw: &str) -> String` converting Vox identifiers to snake_case Tauri command names.",
            "pub fn sanitize_tauri_command_name(raw: &str) -> String",
            "pub fn sanitize_tauri_command_name(raw: &str) -> String {\n    raw.trim()\n        .chars()\n        .map(|c| if c.is_ascii_alphanumeric() { c.to_ascii_lowercase() } else { '_' })\n        .collect()\n}",
            "#[test]\nfn test_cmd_name() {\n    assert_eq!(sanitize_tauri_command_name(\"get-Session.Posture\"), \"get_session_posture\");\n}",
        ),
        (
            "arch_tauri_42",
            "tauri2",
            "Write `validate_tauri_acl_permission(perm: &str) -> Result<(), String>` rejecting overly broad wildcard Tauri v2 capability grants.",
            "pub fn validate_tauri_acl_permission(perm: &str) -> Result<(), String>",
            "pub fn validate_tauri_acl_permission(perm: &str) -> Result<(), String> {\n    let p = perm.trim();\n    if p.is_empty() || p.ends_with(\":*\") || p == \"core:allow-all\" {\n        return Err(format!(\"wildcard capability `{p}` forbidden under least-privilege ACL\"));\n    }\n    Ok(())\n}",
            "#[test]\nfn test_acl() {\n    assert!(validate_tauri_acl_permission(\"fs:allow-read-file\").is_ok());\n    assert!(validate_tauri_acl_permission(\"shell:*\").is_err());\n}",
        ),
        (
            "arch_tauri_43",
            "tauri2",
            "Implement `encode_channel_event_frame(seq: u64, kind: &str, payload_json: &str) -> String` for `tauri::ipc::Channel` streaming.",
            "pub fn encode_channel_event_frame(seq: u64, kind: &str, payload_json: &str) -> String",
            "pub fn encode_channel_event_frame(seq: u64, kind: &str, payload_json: &str) -> String {\n    let k = kind.trim();\n    format!(\"{{\\\"seq\\\":{seq},\\\"kind\\\":\\\"{k}\\\",\\\"data\\\":{payload_json}}}\")\n}",
            "#[test]\nfn test_frame() {\n    assert!(encode_channel_event_frame(4, \"chunk\", \"{}\").contains(\"\\\"seq\\\":4\"));\n}",
        ),
        (
            "arch_tauri_44",
            "tauri2",
            "Write `validate_tauri_window_csp(csp: &str) -> Result<(), &'static str>` forbidding `unsafe-eval` in desktop webviews.",
            "pub fn validate_tauri_window_csp(csp: &str) -> Result<(), &'static str>",
            "pub fn validate_tauri_window_csp(csp: &str) -> Result<(), &'static str> {\n    if csp.contains(\"unsafe-eval\") {\n        return Err(\"unsafe-eval forbidden in Tauri 2 CSP\");\n    }\n    if !csp.contains(\"default-src\") {\n        return Err(\"missing default-src directive\");\n    }\n    Ok(())\n}",
            "#[test]\nfn test_csp() {\n    assert!(validate_tauri_window_csp(\"default-src 'self'\").is_ok());\n    assert!(validate_tauri_window_csp(\"default-src 'self' 'unsafe-eval'\").is_err());\n}",
        ),
        (
            "arch_tauri_45",
            "tauri2",
            "Implement `clamp_cv_max_passes_knob(passes: u8) -> u8` bounding chat CV passes between 0 and 5.",
            "pub fn clamp_cv_max_passes_knob(passes: u8) -> u8",
            "pub fn clamp_cv_max_passes_knob(passes: u8) -> u8 {\n    passes.min(5)\n}",
            "#[test]\nfn test_passes() {\n    assert_eq!(clamp_cv_max_passes_knob(99), 5);\n}",
        ),
        (
            "arch_tauri_46",
            "tauri2",
            "Write `is_valid_tauri_bundle_identifier(id: &str) -> bool` checking reverse-DNS format with >= 2 segments.",
            "pub fn is_valid_tauri_bundle_identifier(id: &str) -> bool",
            "pub fn is_valid_tauri_bundle_identifier(id: &str) -> bool {\n    let parts: Vec<&str> = id.split('.').collect();\n    parts.len() >= 2 && parts.iter().all(|p| !p.is_empty() && p.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-'))\n}",
            "#[test]\nfn test_bundle() {\n    assert!(is_valid_tauri_bundle_identifier(\"org.voxlang.axis\"));\n    assert!(!is_valid_tauri_bundle_identifier(\"invalid\"));\n}",
        ),
        (
            "arch_tauri_47",
            "tauri2",
            "Write `verify_drive_bearer_token(expected: &str, presented: &str) -> bool` with length-safe check for AxisDrive.",
            "pub fn verify_drive_bearer_token(expected: &str, presented: &str) -> bool",
            "pub fn verify_drive_bearer_token(expected: &str, presented: &str) -> bool {\n    let a = expected.as_bytes();\n    let b = presented.trim().strip_prefix(\"Bearer \").unwrap_or(presented).as_bytes();\n    if a.is_empty() || a.len() != b.len() {\n        return false;\n    }\n    a.iter().zip(b.iter()).fold(0u8, |acc, (x, y)| acc | (x ^ y)) == 0\n}",
            "#[test]\nfn test_drive_auth() {\n    assert!(verify_drive_bearer_token(\"tok123\", \"Bearer tok123\"));\n    assert!(!verify_drive_bearer_token(\"tok123\", \"Bearer tok999\"));\n}",
        ),
        (
            "arch_tauri_48",
            "tauri2",
            "Implement `canonical_ipc_method_signature(name: &str, arg_types: &[(&str, &str)], ret_ty: &str) -> String` for `.d.ts` projection.",
            "pub fn canonical_ipc_method_signature(name: &str, arg_types: &[(&str, &str)], ret_ty: &str) -> String",
            "pub fn canonical_ipc_method_signature(name: &str, arg_types: &[(&str, &str)], ret_ty: &str) -> String {\n    let args: Vec<String> = arg_types.iter().map(|(k, t)| format!(\"{k}: {t}\")).collect();\n    format!(\"export async function {name}({}): Promise<{ret_ty}>\", args.join(\", \"))\n}",
            "#[test]\nfn test_ts_sig() {\n    assert_eq!(canonical_ipc_method_signature(\"ping\", &[(\"id\", \"string\")], \"boolean\"), \"export async function ping(id: string): Promise<boolean>\");\n}",
        ),
        (
            "arch_tauri_49",
            "tauri2",
            "Write `reject_legacy_tauri_v1_import(ts_source: &str) -> Result<(), &'static str>` flagging `@tauri-apps/api/tauri`.",
            "pub fn reject_legacy_tauri_v1_import(ts_source: &str) -> Result<(), &'static str>",
            "pub fn reject_legacy_tauri_v1_import(ts_source: &str) -> Result<(), &'static str> {\n    if ts_source.contains(\"@tauri-apps/api/tauri\") {\n        return Err(\"Tauri v1 `@tauri-apps/api/tauri` removed; use `@tauri-apps/api/core`\");\n    }\n    Ok(())\n}",
            "#[test]\nfn test_tauri_v1() {\n    assert!(reject_legacy_tauri_v1_import(\"import { invoke } from '@tauri-apps/api/tauri';\").is_err());\n}",
        ),
        (
            "arch_tauri_50",
            "tauri2",
            "Write `tauri_capability_targets_main_window(windows: &[&str]) -> bool` requiring non-empty explicit window scopes.",
            "pub fn tauri_capability_targets_main_window(windows: &[&str]) -> bool",
            "pub fn tauri_capability_targets_main_window(windows: &[&str]) -> bool {\n    !windows.is_empty() && !windows.contains(&\"*\") && windows.contains(&\"main\")\n}",
            "#[test]\nfn test_win() {\n    assert!(tauri_capability_targets_main_window(&[\"main\"]));\n    assert!(!tauri_capability_targets_main_window(&[\"*\"])) ;\n}",
        ),
        (
            "arch_tauri_51",
            "tauri2",
            "Implement `route_path_with_search_query(path: &str, params: &[(&str, &str)]) -> String` building deterministic URLs.",
            "pub fn route_path_with_search_query(path: &str, params: &[(&str, &str)]) -> String",
            "pub fn route_path_with_search_query(path: &str, params: &[(&str, &str)]) -> String {\n    if params.is_empty() {\n        return path.to_string();\n    }\n    let qs: Vec<String> = params.iter().map(|(k, v)| format!(\"{k}={v}\")).collect();\n    format!(\"{path}?{}\", qs.join(\"&\"))\n}",
            "#[test]\nfn test_route_qs() {\n    assert_eq!(route_path_with_search_query(\"/items\", &[(\"q\", \"vox\")]), \"/items?q=vox\");\n}",
        ),
        (
            "arch_tauri_52",
            "tauri2",
            "Write `merge_posture_option<T: Clone>(base: &mut Option<T>, incoming: Option<T>)` preserving existing value on None.",
            "pub fn merge_posture_option<T: Clone>(base: &mut Option<T>, incoming: Option<T>) -> bool",
            "pub fn merge_posture_option<T: Clone>(base: &mut Option<T>, incoming: Option<T>) -> bool {\n    if let Some(val) = incoming {\n        *base = Some(val);\n        return true;\n    }\n    false\n}",
            "#[test]\nfn test_merge() {\n    let mut b = Some(\"auto\".to_string());\n    assert!(!merge_posture_option(&mut b, None));\n    assert_eq!(b.as_deref(), Some(\"auto\"));\n}",
        ),
        // Candle-Metal Buffer Discipline, MLX Adapter Export & oMLX Mutual Exclusion (12)
        (
            "arch_metal_53",
            "metal",
            "Implement `metal_align_256(bytes: usize) -> usize` rounding Apple Silicon Metal buffers up to 256-byte alignment.",
            "pub fn metal_align_256(bytes: usize) -> usize",
            "pub fn metal_align_256(bytes: usize) -> usize {\n    bytes.div_ceil(256).saturating_mul(256)\n}",
            "#[test]\nfn test_align() {\n    assert_eq!(metal_align_256(1), 256);\n    assert_eq!(metal_align_256(512), 512);\n}",
        ),
        (
            "arch_metal_54",
            "metal",
            "Write `unified_memory_safe_reserve_mb(total_mb: u64, omlx_active_mb: u64) -> u64` reserving >= 8192 MB headroom for GUI + macOS.",
            "pub fn unified_memory_safe_reserve_mb(total_mb: u64, omlx_active_mb: u64) -> u64",
            "pub fn unified_memory_safe_reserve_mb(total_mb: u64, omlx_active_mb: u64) -> u64 {\n    total_mb.saturating_sub(8192).saturating_sub(omlx_active_mb)\n}",
            "#[test]\nfn test_reserve() {\n    assert_eq!(unified_memory_safe_reserve_mb(32_768, 4_096), 20_480);\n}",
        ),
        (
            "arch_metal_55",
            "metal",
            "Write `candle_key_to_mlx_lora(candle_key: &str) -> Result<String, String>` remapping `model.layers.N.*.lora_a.weight` to `.lora_a`.",
            "pub fn candle_key_to_mlx_lora(candle_key: &str) -> Result<String, String>",
            "pub fn candle_key_to_mlx_lora(candle_key: &str) -> Result<String, String> {\n    if let Some(stem) = candle_key.strip_suffix(\".lora_a.weight\") {\n        return Ok(format!(\"{stem}.lora_a\"));\n    }\n    if let Some(stem) = candle_key.strip_suffix(\".lora_b.weight\") {\n        return Ok(format!(\"{stem}.lora_b\"));\n    }\n    Err(format!(\"unrecognized candle lora key `{candle_key}`\"))\n}",
            "#[test]\nfn test_key_map() {\n    assert_eq!(candle_key_to_mlx_lora(\"model.layers.0.self_attn.q_proj.lora_a.weight\").unwrap(), \"model.layers.0.self_attn.q_proj.lora_a\");\n}",
        ),
        (
            "arch_metal_56",
            "metal",
            "Implement `check_metal_single_job_mutex(active_omlx_models: usize, train_requested: bool) -> Result<(), &'static str>`.",
            "pub fn check_metal_single_job_mutex(active_omlx_models: usize, train_requested: bool) -> Result<(), &'static str>",
            "pub fn check_metal_single_job_mutex(active_omlx_models: usize, train_requested: bool) -> Result<(), &'static str> {\n    if train_requested && active_omlx_models > 0 {\n        return Err(\"unload oMLX Metal models before starting Candle QLoRA training\");\n    }\n    Ok(())\n}",
            "#[test]\nfn test_mutex() {\n    assert!(check_metal_single_job_mutex(1, true).is_err());\n    assert!(check_metal_single_job_mutex(0, true).is_ok());\n}",
        ),
        (
            "arch_metal_57",
            "metal",
            "Write `lora_adapter_param_count(d_in: usize, d_out: usize, rank: usize) -> usize` calculating `rank * (d_in + d_out)`.",
            "pub fn lora_adapter_param_count(d_in: usize, d_out: usize, rank: usize) -> usize",
            "pub fn lora_adapter_param_count(d_in: usize, d_out: usize, rank: usize) -> usize {\n    rank.saturating_mul(d_in.saturating_add(d_out))\n}",
            "#[test]\nfn test_params() {\n    assert_eq!(lora_adapter_param_count(4096, 4096, 16), 131_072);\n}",
        ),
        (
            "arch_metal_58",
            "metal",
            "Write `select_qlora_dtype_bytes(dtype: &str) -> Result<usize, &'static str>` mapping `bf16`/`f16` -> 2 and `f32` -> 4.",
            "pub fn select_qlora_dtype_bytes(dtype: &str) -> Result<usize, &'static str>",
            "pub fn select_qlora_dtype_bytes(dtype: &str) -> Result<usize, &'static str> {\n    match dtype.trim().to_ascii_lowercase().as_str() {\n        \"bf16\" | \"f16\" => Ok(2),\n        \"f32\" => Ok(4),\n        \"u8\" | \"q8_0\" => Ok(1),\n        _ => Err(\"unsupported Metal tensor dtype\"),\n    }\n}",
            "#[test]\nfn test_dtype() {\n    assert_eq!(select_qlora_dtype_bytes(\"bf16\").unwrap(), 2);\n}",
        ),
        (
            "arch_metal_59",
            "metal",
            "Implement `is_mlx_adapter_bundle_complete(files: &[&str]) -> bool` requiring both `adapter_config.json` and `adapters.safetensors`.",
            "pub fn is_mlx_adapter_bundle_complete(files: &[&str]) -> bool",
            "pub fn is_mlx_adapter_bundle_complete(files: &[&str]) -> bool {\n    files.contains(&\"adapter_config.json\") && files.contains(&\"adapters.safetensors\")\n}",
            "#[test]\nfn test_bundle_ok() {\n    assert!(is_mlx_adapter_bundle_complete(&[\"adapter_config.json\", \"adapters.safetensors\"]));\n    assert!(!is_mlx_adapter_bundle_complete(&[\"adapter_config.json\"]));\n}",
        ),
        (
            "arch_metal_60",
            "metal",
            "Implement `mcnemar_discordant_chi2(b: usize, c: usize) -> f64` computing continuity-corrected `(abs(b-c)-1)^2 / (b+c)`.",
            "pub fn mcnemar_discordant_chi2(b: usize, c: usize) -> f64",
            "pub fn mcnemar_discordant_chi2(b: usize, c: usize) -> f64 {\n    let sum = b + c;\n    if sum == 0 {\n        return 0.0;\n    }\n    let diff = (b as f64 - c as f64).abs();\n    let num = (diff - 1.0).max(0.0);\n    (num * num) / (sum as f64)\n}",
            "#[test]\nfn test_mcnemar() {\n    assert!(mcnemar_discordant_chi2(14, 2) > 3.841);\n}",
        ),
        (
            "arch_metal_61",
            "metal",
            "Write `check_eval_gate_regression(baseline_acc: f64, candidate_acc: f64, max_drop: f64) -> bool` for collateral preservation.",
            "pub fn check_eval_gate_regression(baseline_acc: f64, candidate_acc: f64, max_drop: f64) -> bool",
            "pub fn check_eval_gate_regression(baseline_acc: f64, candidate_acc: f64, max_drop: f64) -> bool {\n    candidate_acc + max_drop.max(0.0) >= baseline_acc\n}",
            "#[test]\nfn test_no_reg() {\n    assert!(check_eval_gate_regression(0.80, 0.80, 0.0));\n    assert!(!check_eval_gate_regression(0.80, 0.75, 0.0));\n}",
        ),
        (
            "arch_metal_62",
            "metal",
            "Write `omlx_engine_pool_adapter_arg(spoke_id: &str, adapter_dir: &str) -> String` formatting `spoke=path` EnginePool flags.",
            "pub fn omlx_engine_pool_adapter_arg(spoke_id: &str, adapter_dir: &str) -> String",
            "pub fn omlx_engine_pool_adapter_arg(spoke_id: &str, adapter_dir: &str) -> String {\n    format!(\"{}={}\", spoke_id.trim(), adapter_dir.trim())\n}",
            "#[test]\nfn test_pool_arg() {\n    assert_eq!(omlx_engine_pool_adapter_arg(\"vox-lang\", \"/models/vl\"), \"vox-lang=/models/vl\");\n}",
        ),
        (
            "arch_metal_63",
            "metal",
            "Write `compute_lora_scaling_factor(alpha: f64, rank: usize) -> Result<f64, &'static str>` guarding against rank=0 division.",
            "pub fn compute_lora_scaling_factor(alpha: f64, rank: usize) -> Result<f64, &'static str>",
            "pub fn compute_lora_scaling_factor(alpha: f64, rank: usize) -> Result<f64, &'static str> {\n    if rank == 0 {\n        return Err(\"LoRA rank must be >= 1\");\n    }\n    Ok(alpha / (rank as f64))\n}",
            "#[test]\nfn test_scale() {\n    assert!((compute_lora_scaling_factor(32.0, 16).unwrap() - 2.0).abs() < 1e-9);\n}",
        ),
        (
            "arch_metal_64",
            "metal",
            "Write `validate_hf_revision_pin(model_spec: &str) -> Result<(), &'static str>` requiring `org/repo@sha` pinned commits.",
            "pub fn validate_hf_revision_pin(model_spec: &str) -> Result<(), &'static str>",
            "pub fn validate_hf_revision_pin(model_spec: &str) -> Result<(), &'static str> {\n    let Some((repo, rev)) = model_spec.split_once('@') else {\n        return Err(\"model spec must include @revision commit pin\");\n    };\n    if !repo.contains('/') || rev.trim().is_empty() || rev == \"PLACEHOLDER\" {\n        return Err(\"invalid HF repo@sha pin\");\n    }\n    Ok(())\n}",
            "#[test]\nfn test_pin() {\n    assert!(validate_hf_revision_pin(\"Qwen/Qwen3-8B@b968826d\").is_ok());\n    assert!(validate_hf_revision_pin(\"Qwen/Qwen3-8B@PLACEHOLDER\").is_err());\n}",
        ),
    ];

    entries
        .into_iter()
        .map(
            |(id, family, prompt, signature, reference, hidden_tests)| RustArchBenchItem {
                id: id.into(),
                family: family.into(),
                prompt: prompt.into(),
                signature: signature.into(),
                hidden_tests: hidden_tests.into(),
                reference: reference.into(),
                training_eligible: false,
            },
        )
        .collect()
}

/// Build the 64 held-out polyglot UI interop benchmark items (`polyglot_ui_interop_bench`).
#[must_use]
pub fn build_polyglot_ui_interop_bench_items() -> Vec<PolyglotInteropBenchItem> {
    let mut out = Vec::with_capacity(64);

    // 1..=16: Svelte 5 Runes (forbidden Svelte 4 patterns)
    let svelte_specs: [(&str, &str, &str, &str, &str); 16] = [
        (
            "poly_svelte_01",
            "Migrate Svelte 4 `export let count = 0` + `$: doubled = count * 2` to Svelte 5 `$props()` and `$derived`.",
            "export let count = 0;\n$: doubled = count * 2;",
            "<script lang=\"ts\">\n  let { count = 0 }: { count?: number } = $props();\n  const doubled = $derived(count * 2);\n</script>\n<button type=\"button\">{doubled}</button>",
            "$props",
        ),
        (
            "poly_svelte_02",
            "Replace Svelte 4 `let open = false` reactive toggle with Svelte 5 `$state` rune and `onclick` handler.",
            "let open = false;\n<button on:click={() => open = !open}>",
            "<script lang=\"ts\">\n  let open = $state(false);\n</script>\n<button type=\"button\" onclick={() => { open = !open; }}>{open ? 'Open' : 'Closed'}</button>",
            "$state",
        ),
        (
            "poly_svelte_03",
            "Replace `createEventDispatcher` custom event forwarding with callback prop inside Svelte 5 `$props()`.",
            "const dispatch = createEventDispatcher(); dispatch('save', id);",
            "<script lang=\"ts\">\n  let { id, onSave }: { id: string; onSave: (id: string) => void } = $props();\n</script>\n<button type=\"button\" onclick={() => onSave(id)}>Save</button>",
            "onSave",
        ),
        (
            "poly_svelte_04",
            "Convert legacy `<slot name=\"header\" />` to Svelte 5 `{#snippet}` + `{@render header?.()}`.",
            "<header><slot name=\"header\" /></header>",
            "<script lang=\"ts\">\n  import type { Snippet } from 'svelte';\n  let { header }: { header?: Snippet } = $props();\n</script>\n<header>{@render header?.()}</header>",
            "{@render",
        ),
        (
            "poly_svelte_05",
            "Refactor Svelte 4 `$: console.log(query)` side effect into `$effect` rune in `<script lang=\"ts\">`.",
            "$: console.log(query);",
            "<script lang=\"ts\">\n  let { query }: { query: string } = $props();\n  $effect(() => {\n    void query.length;\n  });\n</script>",
            "$effect",
        ),
        (
            "poly_svelte_06",
            "Implement two-way bindable filter prop using `$bindable('')` in Svelte 5 runes.",
            "export let filter = '';",
            "<script lang=\"ts\">\n  let { filter = $bindable('') }: { filter?: string } = $props();\n</script>\n<input bind:value={filter} aria-label=\"Filter\" />",
            "$bindable",
        ),
        (
            "poly_svelte_07",
            "Compute multi-step summary metric via `$derived.by(() => ...)` in Svelte 5 instead of `$:`.",
            "$: total = items.reduce((a, b) => a + b, 0);",
            "<script lang=\"ts\">\n  let { items }: { items: number[] } = $props();\n  const total = $derived.by(() => items.reduce((a, b) => a + b, 0));\n</script>\n<span>{total}</span>",
            "$derived.by",
        ),
        (
            "poly_svelte_08",
            "Render typed list rows with Svelte 5 `{#each rows as row (row.id)}` and `onclick` action button.",
            "{#each rows as row}<button on:click={() => pick(row)}>Go</button>{/each}",
            "<script lang=\"ts\">\n  let { rows, pick }: { rows: { id: string }[]; pick: (r: { id: string }) => void } = $props();\n</script>\n{#each rows as row (row.id)}\n  <button type=\"button\" onclick={() => pick(row)}>{row.id}</button>\n{/each}",
            "onclick",
        ),
        (
            "poly_svelte_09",
            "Define a Svelte 5 `.svelte.ts` rune store module exposing reactive pass counter using `$state` and `$derived`.",
            "import { writable } from 'svelte/store';",
            "export function createPassStore() {\n  let passes = $state(1);\n  const capped = $derived(Math.min(5, passes));\n  return { get passes() { return passes; }, get capped() { return capped; }, inc() { passes += 1; } };\n}",
            "$state",
        ),
        (
            "poly_svelte_10",
            "Convert `on:keydown` event modifier `|preventDefault` to explicit Svelte 5 `onkeydown` handler.",
            "<input on:keydown|preventDefault={submit} />",
            "<script lang=\"ts\">\n  let { submit }: { submit: () => void } = $props();\n</script>\n<input aria-label=\"Prompt\" onkeydown={(e) => { if (e.key === 'Enter') { e.preventDefault(); submit(); } }} />",
            "onkeydown",
        ),
        (
            "poly_svelte_11",
            "Create a Svelte 5 `Snippet<[string]>` badge renderer invoked via `{@render badgeItem(label)}`.",
            "<slot item={label} />",
            "<script lang=\"ts\">\n  import type { Snippet } from 'svelte';\n  let { label, badgeItem }: { label: string; badgeItem: Snippet<[string]> } = $props();\n</script>\n{@render badgeItem(label)}",
            "Snippet",
        ),
        (
            "poly_svelte_12",
            "Use `$state.raw` for immutable telemetry array updates in Svelte 5 without deep proxy overhead.",
            "let frames = [];",
            "<script lang=\"ts\">\n  let frames = $state.raw<number[]>([]);\n  export function pushFrame(n: number) { frames = [...frames, n]; }\n</script>",
            "$state.raw",
        ),
        (
            "poly_svelte_13",
            "Handle dynamic component selection cleanly in Svelte 5 `<Component ... />` without `<svelte:component>`.",
            "<svelte:component this={View} />",
            "<script lang=\"ts\">\n  import type { Component } from 'svelte';\n  let { View }: { View: Component } = $props();\n</script>\n<View />",
            "$props",
        ),
        (
            "poly_svelte_14",
            "Migrate `$$restProps` forwarding on a button wrapper to `{ ...rest }` rest spread in Svelte 5 `$props()`.",
            "<button {...$$restProps}><slot /></button>",
            "<script lang=\"ts\">\n  import type { Snippet } from 'svelte';\n  let { children, ...rest }: { children?: Snippet } = $props();\n</script>\n<button type=\"button\" {...rest}>{@render children?.()}</button>",
            "{...rest}",
        ),
        (
            "poly_svelte_15",
            "Convert Svelte 4 `beforeUpdate` scroll restoration hook to `$effect.pre` in Svelte 5.",
            "beforeUpdate(() => { saved = el?.scrollTop ?? 0; });",
            "<script lang=\"ts\">\n  let el = $state<HTMLDivElement | null>(null);\n  $effect.pre(() => {\n    void el?.scrollHeight;\n  });\n</script>\n<div bind:this={el}></div>",
            "$effect.pre",
        ),
        (
            "poly_svelte_16",
            "Author a Svelte 5 async loader trigger using `$state` loading boolean and `@render` children snippet.",
            "export let onLoad; let busy = false;",
            "<script lang=\"ts\">\n  import type { Snippet } from 'svelte';\n  let { onLoad, children }: { onLoad: () => Promise<void>; children?: Snippet } = $props();\n  let busy = $state(false);\n</script>\n<button type=\"button\" disabled={busy} onclick={async () => { busy = true; try { await onLoad(); } finally { busy = false; } }}>{@render children?.()}</button>",
            "onclick",
        ),
    ];
    for (id, prompt, src, ref_code, req) in svelte_specs {
        out.push(PolyglotInteropBenchItem {
            id: id.into(),
            family: "svelte5_runes".into(),
            prompt: prompt.into(),
            source_content: src.into(),
            required_patterns: vec![req.into()],
            forbidden_patterns: vec![
                "export let ".into(),
                "createEventDispatcher".into(),
                "$: ".into(),
                "on:click".into(),
                "writable(".into(),
                "<svelte:component".into(),
            ],
            reference: ref_code.into(),
            training_eligible: false,
        });
    }

    // 17..=28: Tauri v2 Typed IPC, Channel<T> & ACL Capabilities (12)
    let tauri_specs: [(&str, &str, &str, &str, Vec<&str>); 12] = [
        (
            "poly_tauri_17",
            "Upgrade Tauri v1 `invoke` import from `@tauri-apps/api/tauri` to Tauri v2 `@tauri-apps/api/core`.",
            "import { invoke } from '@tauri-apps/api/tauri';",
            "import { invoke } from '@tauri-apps/api/core';\nexport async function getPosture(sessionId: string): Promise<unknown> {\n  return invoke('get_session_chat_posture', { sessionId });\n}",
            vec!["@tauri-apps/api/core"],
        ),
        (
            "poly_tauri_18",
            "Subscribe to Tauri v2 `Channel<string>` token stream using `@tauri-apps/api/core` `Channel` class.",
            "listen('token-stream', handler)",
            "import { Channel, invoke } from '@tauri-apps/api/core';\nexport async function streamChat(prompt: string, onToken: (t: string) => void): Promise<void> {\n  const onEvent = new Channel<string>();\n  onEvent.onmessage = onToken;\n  await invoke('stream_chat_turn', { prompt, onEvent });\n}",
            vec!["new Channel", "@tauri-apps/api/core"],
        ),
        (
            "poly_tauri_19",
            "Write a Tauri v2 `src-tauri/capabilities/default.json` permitting `core:default` and scoped read-only `fs:allow-read-text-file`.",
            "{ \"tauri\": { \"allowlist\": { \"all\": true } } }",
            "{\n  \"identifier\": \"default\",\n  \"windows\": [\"main\"],\n  \"permissions\": [\"core:default\", \"fs:allow-read-text-file\"]\n}",
            vec!["\"windows\": [\"main\"]", "\"permissions\""],
        ),
        (
            "poly_tauri_20",
            "Author a typed Tauri v2 Rust command `set_cv_mode` accepting validated string mode and returning `Result<u8, String>`.",
            "fn set_cv_mode(mode: String) -> u8",
            "#[tauri::command]\npub async fn set_cv_mode(mode: String) -> Result<u8, String> {\n    match mode.as_str() {\n        \"off\" | \"auto\" | \"dom\" | \"vlm\" | \"deep_audit\" => Ok(1),\n        other => Err(format!(\"invalid cv_mode `{other}`\")),\n    }\n}",
            vec!["#[tauri::command]"],
        ),
        (
            "poly_tauri_21",
            "Use `@tauri-apps/plugin-opener` instead of removed Tauri v1 `shell.open` allowlist for safe external URL opening.",
            "import { open } from '@tauri-apps/api/shell';",
            "import { openUrl } from '@tauri-apps/plugin-opener';\nexport async function openDocs(url: string): Promise<void> {\n  await openUrl(url);\n}",
            vec!["@tauri-apps/plugin-opener"],
        ),
        (
            "poly_tauri_22",
            "Implement Tauri v2 Rust streaming command accepting `on_event: tauri::ipc::Channel<String>`.",
            "app.emit_all(\"frame\", data)",
            "#[tauri::command]\npub async fn stream_cv_pass(on_event: tauri::ipc::Channel<String>) -> Result<(), String> {\n    on_event.send(\"stage1:ok\".to_string()).map_err(|e| e.to_string())\n}",
            vec!["tauri::ipc::Channel"],
        ),
        (
            "poly_tauri_23",
            "Upgrade `tauri.conf.json` snippet to Tauri v2 schema (`productName`, `identifier`, `app.windows`).",
            "{ \"package\": { \"productName\": \"Axis\" }, \"tauri\": { \"allowlist\": {} } }",
            "{\n  \"productName\": \"VoxAxis\",\n  \"identifier\": \"org.voxlang.axis\",\n  \"app\": {\n    \"windows\": [{ \"label\": \"main\", \"width\": 1280, \"height\": 800 }]\n  }\n}",
            vec!["\"productName\"", "\"app\""],
        ),
        (
            "poly_tauri_24",
            "Read active Tauri window handle in v2 using `getCurrentWindow()` from `@tauri-apps/api/window`.",
            "import { appWindow } from '@tauri-apps/api/window';",
            "import { getCurrentWindow } from '@tauri-apps/api/window';\nexport async function setAxisTitle(title: string): Promise<void> {\n  await getCurrentWindow().setTitle(title);\n}",
            vec!["getCurrentWindow"],
        ),
        (
            "poly_tauri_25",
            "Register Tauri v2 commands with `tauri::generate_handler![...]` and typed state injection `State<'_, AppState>`.",
            "Builder::default().invoke_handler(generate_handler!(run))",
            "pub fn wire_builder() -> tauri::Builder<tauri::Wry> {\n    tauri::Builder::default().invoke_handler(tauri::generate_handler![set_cv_mode])\n}",
            vec!["tauri::generate_handler!"],
        ),
        (
            "poly_tauri_26",
            "Scope Tauri v2 capability JSON `permissions` to read workspace logs without granting write-all FS.",
            "{ \"allowlist\": { \"fs\": { \"scope\": [\"**\"] } } }",
            "{\n  \"identifier\": \"logs-ro\",\n  \"windows\": [\"main\"],\n  \"permissions\": [\"core:default\", \"fs:allow-exists\", \"fs:allow-read-text-file\"]\n}",
            vec!["\"identifier\"", "\"permissions\""],
        ),
        (
            "poly_tauri_27",
            "Add typed error handling around `@tauri-apps/api/core` `invoke` without silent `catch { return null }`.",
            "try { return await invoke('cmd'); } catch { return null; }",
            "import { invoke } from '@tauri-apps/api/core';\nexport async function runSafeCommand<T>(name: string, args: Record<string, unknown>): Promise<{ ok: true; data: T } | { ok: false; error: string }> {\n  try {\n    const data = await invoke<T>(name, args);\n    return { ok: true, data };\n  } catch (err) {\n    return { ok: false, error: err instanceof Error ? err.message : String(err) };\n  }\n}",
            vec!["@tauri-apps/api/core"],
        ),
        (
            "poly_tauri_28",
            "Add Cargo dependency `tauri = { version = \"2\", features = [\"devtools\"] }` and `tauri-plugin-opener = \"2\"`.",
            "tauri = \"1.5\"",
            "[dependencies]\ntauri = { version = \"2\", features = [\"devtools\"] }\ntauri-plugin-opener = \"2\"",
            vec!["version = \"2\"", "tauri-plugin-opener"],
        ),
    ];
    for (id, prompt, src, ref_code, reqs) in tauri_specs {
        out.push(PolyglotInteropBenchItem {
            id: id.into(),
            family: "tauri_v2_ipc".into(),
            prompt: prompt.into(),
            source_content: src.into(),
            required_patterns: reqs.into_iter().map(str::to_string).collect(),
            forbidden_patterns: vec![
                "@tauri-apps/api/tauri".into(),
                "@tauri-apps/api/shell".into(),
                "allowlist".into(),
                "appWindow".into(),
                "\"tauri\":".into(),
            ],
            reference: ref_code.into(),
            training_eligible: false,
        });
    }

    // 29..=40: Tailwind v4 `@theme` & CSS-first design tokens (12)
    let tw4_specs: [(&str, &str, &str, &str, &str); 12] = [
        (
            "poly_tw4_29",
            "Define semantic arcane surface tokens in Tailwind v4 `@theme` replacing `tailwind.config.js`.",
            "module.exports = { theme: { extend: { colors: { bg: '#111' } } } };",
            "@import \"tailwindcss\";\n@theme {\n  --color-arcane-surface: #141210;\n  --color-arcane-brass: #d4a64a;\n}",
            "@theme",
        ),
        (
            "poly_tw4_30",
            "Add Tailwind v4 `@theme` slate theme token pair ensuring WCAG AAA ink contrast.",
            "colors: { ink: '#cbd5e1' }",
            "@import \"tailwindcss\";\n@theme {\n  --color-slate-surface: #181a1f;\n  --color-slate-ink: #f4f4f6;\n}",
            "--color-slate-ink",
        ),
        (
            "poly_tw4_31",
            "Define custom Tailwind v4 `@utility surface-panel` bevel rule using semantic variables.",
            ".surface-panel { border-radius: 0; }",
            "@import \"tailwindcss\";\n@utility surface-panel {\n  border-radius: 0.5rem;\n  border: 1px solid var(--color-arcane-brass);\n}",
            "@utility",
        ),
        (
            "poly_tw4_32",
            "Configure Tailwind v4 typography variables (`--font-sans`, `--font-mono`) inside `@theme` keeping <= 2 families.",
            "fontFamily: { display: ['Comic'], alt: ['Papyrus'] }",
            "@import \"tailwindcss\";\n@theme {\n  --font-sans: \"Inter\", ui-sans-serif, system-ui;\n  --font-mono: \"JetBrains Mono\", ui-monospace, monospace;\n}",
            "--font-mono",
        ),
        (
            "poly_tw4_33",
            "Define responsive container breakpoints in Tailwind v4 `@theme` without legacy JS plugin config.",
            "screens: { sm: '640px' }",
            "@import \"tailwindcss\";\n@theme {\n  --container-mobile: 23.4375rem;\n  --container-panel: 56.25rem;\n}",
            "--container-panel",
        ),
        (
            "poly_tw4_34",
            "Define explicit z-index overlay layers in Tailwind v4 `@theme` preventing modal/toast collisions.",
            "zIndex: { overlay: 9999 }",
            "@import \"tailwindcss\";\n@theme {\n  --z-popover: 40;\n  --z-modal: 60;\n  --z-toast: 80;\n}",
            "--z-toast",
        ),
        (
            "poly_tw4_35",
            "Implement semantic spacing scale in Tailwind v4 `@theme` aligned to 4pt touch-target multiples.",
            "spacing: { touch: '44px' }",
            "@import \"tailwindcss\";\n@theme {\n  --spacing-touch-min: 2.75rem;\n  --spacing-panel-pad: 1rem;\n}",
            "--spacing-touch-min",
        ),
        (
            "poly_tw4_36",
            "Declare `@custom-variant dark` selector in Tailwind v4 CSS for `[data-theme=\"arcane\"]`.",
            "darkMode: 'class'",
            "@import \"tailwindcss\";\n@custom-variant dark (&:where([data-theme=\"arcane\"], [data-theme=\"slate\"]));",
            "@custom-variant",
        ),
        (
            "poly_tw4_37",
            "Author Tailwind v4 `@theme` warning & error border tokens without banned `#38bdf8` sky-blue leak.",
            "borderColor: '#38bdf8'",
            "@import \"tailwindcss\";\n@theme {\n  --color-border-warn: #d97706;\n  --color-border-err: #dc2626;\n}",
            "--color-border-err",
        ),
        (
            "poly_tw4_38",
            "Write Tailwind v4 `@layer base` rule enforcing `box-sizing: border-box` and zero horizontal root overflow.",
            "body { margin: 0; }",
            "@import \"tailwindcss\";\n@layer base {\n  html, body {\n    box-sizing: border-box;\n    overflow-x: hidden;\n  }\n}",
            "@layer base",
        ),
        (
            "poly_tw4_39",
            "Define motion duration tokens in Tailwind v4 `@theme` alongside `prefers-reduced-motion` safety.",
            "transitionDuration: { fast: '120ms' }",
            "@import \"tailwindcss\";\n@theme {\n  --duration-snap: 120ms;\n  --duration-panel: 200ms;\n}",
            "--duration-panel",
        ),
        (
            "poly_tw4_40",
            "Export Tailwind v4 Vite plugin setup inside `vite.config.ts` with `@tailwindcss/vite`.",
            "plugins: [sveltekit()]",
            "import { defineConfig } from 'vite';\nimport tailwindcss from '@tailwindcss/vite';\nexport default defineConfig({ plugins: [tailwindcss()] });",
            "@tailwindcss/vite",
        ),
    ];
    for (id, prompt, src, ref_code, req) in tw4_specs {
        out.push(PolyglotInteropBenchItem {
            id: id.into(),
            family: "tailwind_v4_theme".into(),
            prompt: prompt.into(),
            source_content: src.into(),
            required_patterns: vec![req.into()],
            forbidden_patterns: vec![
                "module.exports".into(),
                "#38bdf8".into(),
                "border-radius: 0;".into(),
            ],
            reference: ref_code.into(),
            training_eligible: false,
        });
    }

    // 41..=52: `.mjs` Node ESM Guards (12)
    let mjs_specs: [(&str, &str, &str, &str, &str); 12] = [
        (
            "poly_mjs_41",
            "Convert CommonJS `.js` config loader into strict `.mjs` ESM using `import.meta.url` and `fileURLToPath`.",
            "const fs = require('fs'); const dir = __dirname;",
            "import fs from 'node:fs/promises';\nimport path from 'node:path';\nimport { fileURLToPath } from 'node:url';\nconst currentDir = path.dirname(fileURLToPath(import.meta.url));\nexport async function readManifest() {\n  return fs.readFile(path.join(currentDir, 'manifest.json'), 'utf8');\n}",
            "fileURLToPath",
        ),
        (
            "poly_mjs_42",
            "Write `.mjs` Starlight sidebar helper with explicit `.mjs` relative import extensions.",
            "const { sortDocs } = require('./sortDocs');",
            "import { sortDocs } from './sortDocs.mjs';\nexport function buildSidebar(pages) {\n  return sortDocs(pages);\n}",
            "./sortDocs.mjs",
        ),
        (
            "poly_mjs_43",
            "Author `.mjs` CLI script checking `node:process` exit codes cleanly without CJS `module.exports`.",
            "module.exports = function run() { process.exit(1); };",
            "import process from 'node:process';\nexport async function runCheck(ok) {\n  if (!ok) process.exitCode = 1;\n}",
            "node:process",
        ),
        (
            "poly_mjs_44",
            "Convert CJS JSON importer to ESM `.mjs` reading JSON via `node:fs/promises`.",
            "const pkg = require('./package.json');",
            "import { readFile } from 'node:fs/promises';\nexport async function loadPackageJson(url) {\n  return JSON.parse(await readFile(url, 'utf8'));\n}",
            "node:fs/promises",
        ),
        (
            "poly_mjs_45",
            "Implement deterministic ESM `.mjs` path resolver using `new URL('./schema.json', import.meta.url)`.",
            "path.join(__dirname, 'schema.json')",
            "export function resolveSchemaUrl() {\n  return new URL('./schema.json', import.meta.url);\n}",
            "import.meta.url",
        ),
        (
            "poly_mjs_46",
            "Write `.mjs` Astro config export using `export default` instead of `module.exports`.",
            "module.exports = { site: 'https://voxlang.org' };",
            "export default {\n  site: 'https://voxlang.org',\n  trailingSlash: 'ignore',\n};",
            "export default",
        ),
        (
            "poly_mjs_47",
            "Implement `.mjs` async directory walker exporting named `walkVoxFiles` with `node:path`.",
            "const path = require('path');",
            "import { readdir } from 'node:fs/promises';\nimport path from 'node:path';\nexport async function walkVoxFiles(dir) {\n  const entries = await readdir(dir, { withFileTypes: true });\n  return entries.filter((e) => e.isFile() && e.name.endsWith('.vox')).map((e) => path.join(dir, e.name));\n}",
            "export async function",
        ),
        (
            "poly_mjs_48",
            "Write `.mjs` frontmatter linter helper reading UTF-8 capped slices cleanly via ESM `node:fs/promises`.",
            "const fs = require('fs');",
            "import { readFile } from 'node:fs/promises';\nexport async function hasYamlFrontmatter(filePath) {\n  const text = await readFile(filePath, 'utf8');\n  return text.startsWith('---\\n');\n}",
            "hasYamlFrontmatter",
        ),
        (
            "poly_mjs_49",
            "Guard `.mjs` main entrypoint with `import.meta.filename === process.argv[1]` ESM check.",
            "if (require.main === module) main();",
            "import process from 'node:process';\nexport async function main() { return 0; }\nif (import.meta.filename === process.argv[1]) {\n  await main();\n}",
            "import.meta.filename",
        ),
        (
            "poly_mjs_50",
            "Write `.mjs` module re-exporting named helpers explicitly with `.mjs` extension.",
            "module.exports = { ...require('./tokens') };",
            "export { formatToken, validateContrast } from './tokens.mjs';",
            "./tokens.mjs",
        ),
        (
            "poly_mjs_51",
            "Author `.mjs` SHA-256 checksum helper importing `node:crypto` via `node:` built-in specifier.",
            "const crypto = require('crypto');",
            "import { createHash } from 'node:crypto';\nexport function sha256Hex(text) {\n  return createHash('sha256').update(text, 'utf8').digest('hex');\n}",
            "node:crypto",
        ),
        (
            "poly_mjs_52",
            "Write `.mjs` worker spawner importing `execFile` from `node:child_process` wrapped in `node:util` `promisify`.",
            "const { execFile } = require('child_process');",
            "import { execFile } from 'node:child_process';\nimport { promisify } from 'node:util';\nexport const execFileAsync = promisify(execFile);",
            "node:child_process",
        ),
    ];
    for (id, prompt, src, ref_code, req) in mjs_specs {
        out.push(PolyglotInteropBenchItem {
            id: id.into(),
            family: "mjs_esm_guards".into(),
            prompt: prompt.into(),
            source_content: src.into(),
            required_patterns: vec![req.into()],
            forbidden_patterns: vec![
                "require(".into(),
                "module.exports".into(),
                "__dirname".into(),
                "__filename".into(),
            ],
            reference: ref_code.into(),
            training_eligible: false,
        });
    }

    // 53..=64: TSX / Svelte 5 -> `.vox` VUV v2 Translation (12, ALL verified via verify_vox_admission!)
    let vox_lifts: [(&str, &str, &str, &str); 12] = [
        (
            "poly_lift_53",
            "Lift this TSX counter panel into a compiling `.vox` VUV v2 component on `surface=\"arcane\"`.",
            "export function CounterCard() { const [n, setN] = useState(0); return <div className=\"p-4 rounded\"><h2>Counter</h2><button onClick={() => setN(n+1)}>{n}</button></div>; }",
            r#"component CounterCard() {
    state n: int = 0
    view: panel(surface="arcane", pad="4", radius="md") {
        heading(level=2) { "Counter" }
        button(radius="md", on_click={fn() { n = n + 1 }}) { "Increment" }
    }
}"#,
        ),
        (
            "poly_lift_54",
            "Translate this Svelte 5 `$state` filter input component into `.vox` VUV v2 with `bind=query` and clear button.",
            "<script>let query = $state('');</script><input bind:value={query} /><button onclick={() => query = ''}>Clear</button>",
            r#"component SearchBarLift() {
    state query: str = ""
    view: row(wrap=true, gap="2", pad="3") {
        input(placeholder="Search...", bind=query)
        button(radius="md", on_click={fn() { query = "" }}) { "Clear" }
    }
}"#,
        ),
        (
            "poly_lift_55",
            "Lift this TSX status KPI card into `.vox` VUV v2 using `bento_card`, `stat_kpi`, and `badge`.",
            "export function StatusKpi() { return <div className=\"card\"><span>Latency</span><strong>12ms</strong><span>OK</span></div>; }",
            r#"component StatusKpiCard() {
    state pinned: bool = false
    view: bento_card(surface="slate", pad="4") {
        stat_kpi() {
            text(size="xs") { "Latency" }
            heading(level=3) { "12ms" }
            badge() { "OK" }
        }
        button(radius="md", on_click={fn() { pinned = not pinned }}) { "Pin KPI" }
    }
}"#,
        ),
        (
            "poly_lift_56",
            "Translate this Svelte 5 confirmation modal snippet into `.vox` VUV v2 with `modal(z=\"modal\")`.",
            "{#if open}<div class=\"modal\"><h3>Confirm</h3><button onclick={() => open=false}>Close</button></div>{/if}",
            r#"component ModalLiftPanel() {
    state open: bool = true
    view: column(gap="2") {
        if open {
            modal(z="modal", surface="arcane") {
                card(pad="4") {
                    heading(level=3) { "Confirm" }
                    button(radius="md", on_click={fn() { open = false }}) { "Close" }
                }
            }
        }
    }
}"#,
        ),
        (
            "poly_lift_57",
            "Lift this TSX mobile toolbar with overflow risk into `.vox` VUV v2 using `safe_area=\"all\"` and wrapping `row`.",
            "<footer className=\"flex flex-nowrap\"><button className=\"h-8\">Back</button><button className=\"h-8\">Next</button></footer>",
            r#"component MobileFooterLift() {
    state step: int = 1
    view: row(wrap=true, safe_area="all", gap="3", pad="3") {
        button(min_h="44px", radius="md", on_click={fn() { step = step - 1 }}) { "Back" }
        button(min_h="44px", radius="md", on_click={fn() { step = step + 1 }}) { "Next" }
    }
}"#,
        ),
        (
            "poly_lift_58",
            "Translate this TSX empty-state placeholder into `.vox` VUV v2 `empty_state` with primary CTA handler.",
            "export function EmptyList() { return <section><h2>Empty</h2><button>Add</button></section>; }",
            r#"component EmptyListLift() {
    state added: int = 0
    view: empty_state(surface="slate", pad="6") {
        heading(level=2) { "Empty Workspace" }
        button(radius="md", on_click={fn() { added = added + 1 }}) { "Add Item" }
    }
}"#,
        ),
        (
            "poly_lift_59",
            "Lift this Svelte 5 tabbed inspector into `.vox` VUV v2 using `tabs` and reactive `tab` buttons.",
            "<script>let mode = $state('overview');</script><div role=\"tablist\"><button onclick={() => mode='overview'}>Overview</button></div>",
            r#"component TabbedInspectorLift() {
    state mode: str = "overview"
    view: column(gap="3", pad="4") {
        tabs() {
            tab(on_click={fn() { mode = "overview" }}) { "Overview" }
            tab(on_click={fn() { mode = "metrics" }}) { "Metrics" }
        }
        text() { mode }
    }
}"#,
        ),
        (
            "poly_lift_60",
            "Translate this TSX raw `<select>` region picker into `.vox` VUV v2 `combobox` with accessible `aria_label`.",
            "<select value={env} onChange={e => setEnv(e.target.value)}><option>prod</option></select>",
            r#"component EnvPickerLift() {
    state env_name: str = "prod"
    view: panel(surface="arcane", pad="4") {
        combobox(aria_label="Environment selector", bind=env_name) {
            text() { env_name }
        }
    }
}"#,
        ),
        (
            "poly_lift_61",
            "Lift this Svelte 5 terminal log viewer into `.vox` VUV v2 `terminal_well` inside `scroll_area`.",
            "<pre class=\"bg-black text-white p-3\">{logs}</pre>",
            r#"component LogWellLift() {
    state cleared: bool = false
    view: column(gap="2", pad="3") {
        scroll_area(max_h="240px") {
            terminal_well(pad="3") {
                text() { "daemon ready" }
            }
        }
        button(radius="md", on_click={fn() { cleared = true }}) { "Clear" }
    }
}"#,
        ),
        (
            "poly_lift_62",
            "Translate this TSX settings toggle row into `.vox` VUV v2 `switch` with `aria_label`.",
            "<label><input type=\"checkbox\" checked={dark} onChange={() => setDark(!dark)} />Dark</label>",
            r#"component DarkToggleLift() {
    state dark_mode: bool = true
    view: row(wrap=true, gap="2", items="center") {
        text() { "Dark Surface" }
        switch(aria_label="Toggle dark surface", on_click={fn() { dark_mode = not dark_mode }}) { "Toggle" }
    }
}"#,
        ),
        (
            "poly_lift_63",
            "Lift this Svelte 5 Tauri command form into `.vox` `mutation` + `button(on_click=...)` avoiding raw `invoke(...)`.",
            "<script>import { invoke } from '@tauri-apps/api/core';</script><button onclick={() => invoke('sync_docs')}>Sync</button>",
            r#"mutation sync_workspace_docs(scope: str) to Result[str] {
    return Ok(scope)
}

component SyncDocsLift() {
    state scope: str = "all"
    view: panel(surface="slate", pad="4") {
        input(placeholder="Scope", bind=scope)
        button(radius="md", on_click={fn() { sync_workspace_docs(scope) }}) { "Sync Docs" }
    }
}"#,
        ),
        (
            "poly_lift_64",
            "Lift this TSX skeleton loading card into `.vox` VUV v2 `skeleton` with explicit `w` and `h` bounds.",
            "<div className=\"animate-pulse bg-muted\" />",
            r#"component BoundedSkeletonLift() {
    state retries: int = 0
    view: column(gap="2", pad="4") {
        skeleton(w="full", h="72px", loading_fallback=true) { text() { "Loading metrics" } }
        button(radius="md", on_click={fn() { retries = retries + 1 }}) { "Reload" }
    }
}"#,
        ),
    ];
    for (id, prompt, src, ref_code) in vox_lifts {
        out.push(PolyglotInteropBenchItem {
            id: id.into(),
            family: "ui_to_vox_lift".into(),
            prompt: prompt.into(),
            source_content: src.into(),
            required_patterns: vec!["component ".into(), "view:".into()],
            forbidden_patterns: vec![
                "className=".into(),
                "onClick=".into(),
                "$state(".into(),
                "invoke(".into(),
                "<select".into(),
            ],
            reference: ref_code.into(),
            training_eligible: false,
        });
    }

    out
}

/// Oracle-verify all `vuv_v2_bench` items (`vox_compiler` lex+parse+HIR+typeck+interp + uniqueness).
pub fn verify_vuv_v2_bench_items(items: &[VuvV2BenchItem]) -> anyhow::Result<()> {
    if items.len() < MIN_V11_SUITE_ITEMS {
        bail!(
            "vuv_v2_bench requires >= {} items, got {}",
            MIN_V11_SUITE_ITEMS,
            items.len()
        );
    }
    let mut ids = BTreeSet::new();
    let mut prompts = BTreeSet::new();
    let mut errors = Vec::new();
    for item in items {
        if item.training_eligible {
            bail!("{} must set training_eligible: false", item.id);
        }
        if !ids.insert(item.id.as_str()) {
            bail!("duplicate vuv_v2_bench id {}", item.id);
        }
        if !prompts.insert(item.prompt.as_str()) {
            bail!("duplicate vuv_v2_bench prompt on {}", item.id);
        }
        let receipt = verify_vox_admission(&item.reference);
        if !receipt.passed {
            errors.push(format!(
                "{} ({}): {:?}",
                item.id, receipt.stage, receipt.diagnostics
            ));
        }
    }
    if !errors.is_empty() {
        bail!(
            "vuv_v2_bench oracle failures ({}):\n{}",
            errors.len(),
            errors.join("\n")
        );
    }
    Ok(())
}

/// Oracle-verify all `vox_arch_rust_bench` items (`syn::parse_file`, `verify_rust_roundtrip`,
/// uniqueness, and real `rustc --test` compilation + execution of `reference + hidden_tests`).
pub fn verify_vox_arch_rust_bench_items(items: &[RustArchBenchItem]) -> anyhow::Result<()> {
    use std::sync::atomic::{AtomicU64, Ordering};
    static VERIFY_SEQ: AtomicU64 = AtomicU64::new(0);

    if items.len() < MIN_V11_SUITE_ITEMS {
        bail!(
            "vox_arch_rust_bench requires >= {} items, got {}",
            MIN_V11_SUITE_ITEMS,
            items.len()
        );
    }
    let mut ids = BTreeSet::new();
    let mut prompts = BTreeSet::new();
    let mut harness_src = String::new();
    for (idx, item) in items.iter().enumerate() {
        if item.training_eligible {
            bail!("{} must set training_eligible: false", item.id);
        }
        if !ids.insert(item.id.as_str()) || !prompts.insert(item.prompt.as_str()) {
            bail!("duplicate id or prompt in vox_arch_rust_bench: {}", item.id);
        }
        let combined = format!("{}\n{}", item.reference, item.hidden_tests);
        syn::parse_file(&combined)
            .with_context(|| format!("syn::parse_file failed for {}", item.id))?;
        let receipt = verify_rust_roundtrip(&item.id, &item.prompt, &item.reference);
        if !receipt.syntax_valid || !receipt.semantic_valid || !receipt.execution_passed {
            bail!(
                "vox_arch_rust_bench item {} failed verify_rust_roundtrip: {}",
                item.id,
                receipt.stdout_or_result
            );
        }
        harness_src.push_str(&format!(
            "mod case_{idx} {{\n{}\n{}\n}}\n\n",
            item.reference, item.hidden_tests
        ));
    }

    struct TempVerifyDir(std::path::PathBuf);
    impl Drop for TempVerifyDir {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    let seq = VERIFY_SEQ.fetch_add(1, Ordering::Relaxed);
    let tmp_dir = TempVerifyDir(std::env::temp_dir().join(format!(
        "vox_arch_rust_bench_verify_{}_{seq}",
        std::process::id()
    )));
    std::fs::create_dir_all(&tmp_dir.0)
        .with_context(|| format!("create temp dir {}", tmp_dir.0.display()))?;
    let src_path = tmp_dir.0.join("suite_harness.rs");
    let bin_name = if cfg!(windows) {
        "suite_harness.exe"
    } else {
        "suite_harness"
    };
    let bin_path = tmp_dir.0.join(bin_name);
    std::fs::write(&src_path, &harness_src)
        .with_context(|| format!("write {}", src_path.display()))?;

    let compile_out = std::process::Command::new("rustc")
        .arg("--test")
        .arg("--edition")
        .arg("2024")
        .arg(&src_path)
        .arg("-o")
        .arg(&bin_path)
        .output()
        .context("invoke rustc --test for vox_arch_rust_bench verification")?;
    if !compile_out.status.success() {
        bail!(
            "vox_arch_rust_bench rustc --test compilation failed:\n{}",
            String::from_utf8_lossy(&compile_out.stderr)
        );
    }

    let test_out = std::process::Command::new(&bin_path)
        .arg("--quiet")
        .output()
        .context("execute compiled vox_arch_rust_bench test binary")?;
    if !test_out.status.success() {
        bail!(
            "vox_arch_rust_bench hidden_tests execution failed:\n{}\n{}",
            String::from_utf8_lossy(&test_out.stdout),
            String::from_utf8_lossy(&test_out.stderr)
        );
    }

    Ok(())
}

/// Oracle-verify all `polyglot_ui_interop_bench` items (structural patterns, banned patterns, `.vox` compile gate).
pub fn verify_polyglot_interop_bench_items(
    items: &[PolyglotInteropBenchItem],
) -> anyhow::Result<()> {
    if items.len() < MIN_V11_SUITE_ITEMS {
        bail!(
            "polyglot_ui_interop_bench requires >= {} items, got {}",
            MIN_V11_SUITE_ITEMS,
            items.len()
        );
    }
    let mut ids = BTreeSet::new();
    let mut prompts = BTreeSet::new();
    for item in items {
        if item.training_eligible {
            bail!("{} must set training_eligible: false", item.id);
        }
        if !ids.insert(item.id.as_str()) || !prompts.insert(item.prompt.as_str()) {
            bail!(
                "duplicate id or prompt in polyglot_ui_interop_bench: {}",
                item.id
            );
        }
        for req in &item.required_patterns {
            if !item.reference.contains(req) {
                bail!(
                    "polyglot_ui_interop_bench {} reference missing required pattern `{req}`",
                    item.id
                );
            }
        }
        for forb in &item.forbidden_patterns {
            if item.reference.contains(forb) {
                bail!(
                    "polyglot_ui_interop_bench {} reference contains forbidden pattern `{forb}`",
                    item.id
                );
            }
        }
        if item.family == "ui_to_vox_lift" {
            let receipt = verify_vox_admission(&item.reference);
            if !receipt.passed {
                bail!(
                    "polyglot_ui_interop_bench {} `.vox` translation failed verify_vox_admission ({}): {:?}",
                    item.id,
                    receipt.stage,
                    receipt.diagnostics
                );
            }
        }
    }
    Ok(())
}

fn serialize_jsonl<T: Serialize>(items: &[T]) -> anyhow::Result<String> {
    let mut out = String::new();
    for item in items {
        out.push_str(&serde_json::to_string(item)?);
        out.push('\n');
    }
    Ok(out)
}

fn atomic_write_utf8(path: &Path, content: &str) -> anyhow::Result<()> {
    use std::sync::atomic::{AtomicU64, Ordering};
    static TMP_SEQ: AtomicU64 = AtomicU64::new(0);
    let parent = path.parent().unwrap_or_else(|| Path::new("."));
    std::fs::create_dir_all(parent).with_context(|| format!("create dir {}", parent.display()))?;
    let fname = path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("items.v1.jsonl");
    let seq = TMP_SEQ.fetch_add(1, Ordering::Relaxed);
    let tmp_path = parent.join(format!(".{fname}.tmp.{}.{seq}", std::process::id()));
    std::fs::write(&tmp_path, content)
        .with_context(|| format!("write temp {}", tmp_path.display()))?;
    if let Err(err) = std::fs::rename(&tmp_path, path) {
        let _ = std::fs::remove_file(&tmp_path);
        return Err(err).with_context(|| {
            format!("atomic rename {} -> {}", tmp_path.display(), path.display())
        });
    }
    Ok(())
}

/// Oracle-verify and atomically write all 3 `v11.0` frozen held-out JSONL suites under `repo_root`,
/// returning `(suite_id, rel_path, count, xxh3_128_digest)` tuples.
pub fn write_and_verify_v11_heldout_suites(
    repo_root: &Path,
) -> anyhow::Result<Vec<(String, String, usize, String)>> {
    let vuv = build_vuv_v2_bench_items();
    verify_vuv_v2_bench_items(&vuv)?;

    let arch = build_vox_arch_rust_bench_items();
    verify_vox_arch_rust_bench_items(&arch)?;

    let poly = build_polyglot_ui_interop_bench_items();
    verify_polyglot_interop_bench_items(&poly)?;

    let specs = [
        (
            "vuv_v2_bench",
            "mens/data/vuv_v2_bench/items.v1.jsonl",
            vuv.len(),
            serialize_jsonl(&vuv)?,
        ),
        (
            "vox_arch_rust_bench",
            "mens/data/vox_arch_rust_bench/items.v1.jsonl",
            arch.len(),
            serialize_jsonl(&arch)?,
        ),
        (
            "polyglot_ui_interop_bench",
            "mens/data/polyglot_ui_interop_bench/items.v1.jsonl",
            poly.len(),
            serialize_jsonl(&poly)?,
        ),
    ];

    let mut receipts = Vec::new();
    for (suite, rel, count, content) in specs {
        let abs = repo_root.join(rel);
        atomic_write_utf8(&abs, &content)?;
        let digest = HeldoutFirewall::compute_file_xxh3_128(&abs)?;
        receipts.push((suite.to_string(), rel.to_string(), count, digest));
    }
    Ok(receipts)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    fn repo_root() -> PathBuf {
        PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../..")
            .canonicalize()
            .expect("workspace root")
    }

    #[test]
    fn all_three_v11_heldout_suites_pass_oracle_and_match_frozen_disk_bytes_readonly() {
        let vuv = build_vuv_v2_bench_items();
        verify_vuv_v2_bench_items(&vuv).expect("vuv_v2_bench oracle passes");
        assert_eq!(vuv.len(), 64);

        let arch = build_vox_arch_rust_bench_items();
        verify_vox_arch_rust_bench_items(&arch).expect("vox_arch_rust_bench oracle passes");
        assert_eq!(arch.len(), 64);

        let poly = build_polyglot_ui_interop_bench_items();
        verify_polyglot_interop_bench_items(&poly)
            .expect("polyglot_ui_interop_bench oracle passes");
        assert_eq!(poly.len(), 64);

        // Read-only parity check against tracked repository files + frozen digest manifest
        // (never mutates tracked files under `mens/data/` during `cargo test`).
        let root = repo_root();
        let expected_files = [
            (
                "vuv_v2_bench",
                "mens/data/vuv_v2_bench/items.v1.jsonl",
                serialize_jsonl(&vuv).unwrap(),
            ),
            (
                "vox_arch_rust_bench",
                "mens/data/vox_arch_rust_bench/items.v1.jsonl",
                serialize_jsonl(&arch).unwrap(),
            ),
            (
                "polyglot_ui_interop_bench",
                "mens/data/polyglot_ui_interop_bench/items.v1.jsonl",
                serialize_jsonl(&poly).unwrap(),
            ),
        ];
        for (suite, rel, expected) in &expected_files {
            let on_disk =
                std::fs::read_to_string(root.join(rel)).expect("read tracked heldout suite");
            assert_eq!(
                &on_disk, expected,
                "tracked frozen suite `{suite}` ({rel}) drifted from canonical builder"
            );
        }
        let digests = HeldoutFirewall::verify_frozen_digests(&root)
            .expect("all frozen heldout digests must match heldout-digests.v1.json");
        for (suite, _, _) in &expected_files {
            assert!(
                digests.contains_key(*suite),
                "missing frozen digest verification for {suite}"
            );
        }

        // Exercise atomic temp+rename writer in an isolated tempdir only.
        let tmp = tempfile::tempdir().expect("tempdir");
        let receipts = write_and_verify_v11_heldout_suites(tmp.path())
            .expect("atomic materialize in isolated tempdir");
        assert_eq!(receipts.len(), 3);
        for (suite, _rel, count, digest) in &receipts {
            assert!(*count >= 60, "{suite} count < 60");
            assert_eq!(Some(digest), digests.get(suite));
        }
    }
}
