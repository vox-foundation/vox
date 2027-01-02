---
title: "VUV v2 Compile-Time GUI Guarantees SSOT (2026)"
description: "Specifies the VUV v2 compile-time validation passes, thirty-primitive design vocabulary, mobile parity, and UI importer required to eliminate VoxAxis GUI defects statically."
category: "Architecture SSOTs"
status: "current"
domain: "language"
topic: "code-generation"
authorship: "llm-generated"
authorship_model: "gemini-4-carbon"
training_eligible: false
---

# VUV v2 Compile-Time GUI Guarantees SSOT (2026)

<!-- kb:summary -->
This document specifies VUV v2, the compile-time GUI guarantee engine for Vox. It maps every recurring VoxAxis defect recorded across thirty-five runtime DOM and computer-vision metrics into static WebIR validation passes and forbidden-corpus regression tests. Key additions include simultaneous four-theme WCAG and OKLCH palette matrix checks, hard z-tier and portal enforcement, desktop and mobile intrinsic box-budget solvers, handler and IPC totality checks, and a unified thirty-primitive vocabulary spanning unified React 19 plus Fine-Grained Signals (`--target=web`) and React Native mobile targets alongside a structural TSX and Svelte UI importer.
<!-- /kb:summary -->

## Purpose and Scope

Vox Axis (`crates/vox-gui`) accumulated 35 runtime DOM and pixel-level defect checks across milestones `v1.8` through `v10.0` in `crates/vox-gui/ui/e2e/review/audits.ts` (`GuiDomAuditMetrics`) and `vlmVisionFlywheel.ts`. Those milestones repeatedly fixed the same failure classes after code was written: multi-theme contrast regressions, digital sky-blue/emerald color leaks, z-fighting overlays, stacked headers, compact-viewport (`900x600`) overflow and button truncation, dead "paper" UI controls, untyped Tauri IPC calls, raw emojis/backticks, and font sprawl.

VUV v1 (`crates/vox-codegen/src/web_ir/`) proved the core thesis: `validate_palette.rs`, `validate_layer.rs`, `validate_a11y.rs`, and `validate_overlay.rs` already catch single-theme gray-on-white contrast, tier inversion, missing accessible names, and raw `z-index` escape hatches at compile time (`examples/forbidden/`). **VUV v2** closes the remaining gap so that any `.vox` UI program that compiles cleanly is structurally incapable of reproducing the VoxAxis defect ledger, across web/desktop (`Target::TypeScript` / `--target=web`, React 19 + Fine-Grained Signals) and mobile (`vox-rn-codegen`).

```vox-diagram
graph {
    direction: right
    node Source: "Vox VUV v2 / vox import-ui"
    node Hir: "HirModule + ProjectionBundle"
    node WebIr: "WebIrModule (30 Primitives)"
    node V1: "VUV v1 (A11y + Layer + Palette)"
    node V2a: "4-Theme Matrix + OKLCH Guard"
    node V2b: "Intrinsic Box Solver (900x600 / 375x812)"
    node V2c: "Handler + IPC Totality"
    node V2d: "Typography, Glyph & Portal Pass"
    node Emitters: "React 19 + Signals (--target=web) / RN + Tauri 2"
    Source -> Hir
    Hir -> WebIr
    WebIr -> V1
    V1 -> V2a
    V2a -> V2b
    V2b -> V2c
    V2c -> V2d
    V2d -> Emitters
}
```

---

## Forensic Mapping: VoxAxis Defect Ledger to Compile-Time Passes

Every runtime defect counter in `GuiDomAuditMetrics` maps either to a hard compile error (`Severity::Error`) or an explicit structural invariant enforced before target codegen runs:

| Historical VoxAxis Defect (`audits.ts` / Milestone) | Root Cause in Hand-Authored TSX | VUV v2 Compile-Time Guarantee | Diagnostic Code & Target Pass |
|---|---|---|---|
| `lightThemeContrastLeakCount`, `digitalColorLeakCount`, `skyBlueBrassClashCount` (`v6.5`, `v7.4`, `v10.0`) | Hardcoded `sky-400`, `emerald-*`, `oklch(...)`, or light cream text over light Carrara cards | Multi-theme surface matrix verification across `arcane`, `slate`, `glacier`, `high-contrast`; raw palette hues banned on themed surfaces; isolated `terminal_well` contrast | `web_ir_validate.style.theme_matrix_contrast`, `web_ir_validate.style.digital_hue_leak` (`validate_palette.rs`) |
| `overlappingControlPairs`, z-fighting, `friezeHeaderCount > 1` (`v5.8`, `v8.6`, `v9.0`) | Duplicate `fixed` z-indexes, inline modals instead of portals, nested `<RomanSurfaceHeader>` in docks | Promote `duplicate_z` and `position_conflict` to hard errors; portalize `modal`/`drawer`/`toast`/`popover`/`sheet`; auto-elide nested `surface_header` inside `dock_shell`/`embedded` | `web_ir_validate.overlay.duplicate_z`, `web_ir_validate.overlay.position_conflict`, `vox/layer/nested-surface-header` (`validate_overlay.rs`, `validate_layer.rs`) |
| `outerOverflowPx`, `scrollHostOverflowPx`, `clippedInteractiveCount`, `composerToolbarRowCount > 1`, `statusBarClippedSegmentCount`, `sidebarTruncatedLabelCount` (`v6.3`, `v7.2`, `v10.0`) | Unbounded `nowrap` rows, fixed-width children inside narrow docks (`900x600`), unprioritized status bars | Static intrinsic min-width solver (`sum(child_min_w) + gaps <= container_min_w`); mandatory `collapse_priority` on `toolbar`/`status_bar`; single-line or explicit `ellipsis` policy on buttons | `web_ir_validate.layout.overflow_risk`, `web_ir_validate.layout.toolbar_wrap_risk`, `web_ir_validate.layout.touch_target_too_small` (`validate_layout.rs`) |
| `11` dead paper controls, `38` direct `invoke`/`listen` leaks (`v2.3`, `v7.4`) | Empty `onClick={() => {}}` placeholders; hand-written raw `invoke("...")` bypassing `transport.ts` | Interactive totality: `button`, `input`, `select`, `switch`, `slider`, `rotary_knob` must bind to a `state` mutator, `state_machine.send`, `link`/`routes`, or typed `@endpoint` RPC | `vox/vuv/paper-control`, `vox/vuv/untyped-ipc`, `vox/vuv/hollow-handler` (`validate_totality.rs`) |
| `rawEmojiCount`, `rawBacktickCount`, `bracketedLabelCount`, `jargonLeakCount` (`v6.4`, `v7.2`, `v7.4`, `v10.0`) | Unicode emojis, `` `cli` `` markdown ticks, `[Button]` literals in JSX text | Static text-node audit on UI labels: reject pictographic emojis/BMP dingbats (`icon(name=...)` required), reject bare backticks and `[Bracketed]` labels; optional jargon lint | `vox/vuv/banned-glyph`, `vox/vuv/raw-backtick-label`, `vox/vuv/bracketed-label` (`validate_typography.rs`) |
| `distinctFontFamilyCount > 2`, `distinctFontSizeCount > 5`, `unreadableSmallFontCount`, `hardUnbeveledEdgeCount` (`v6.4`, `v10.0`) | Ad-hoc `font-mono`, `text-[9px]`, `rounded-none` overrides | Surface typography budget (`<= 2` non-terminal font families, `<= 5` size steps, minimum `11px` / `xs` floor) and minimum bevel radius token on interactive cards/buttons | `web_ir_validate.style.font_budget_exceeded`, `web_ir_validate.style.sub_floor_font`, `web_ir_validate.style.unbeveled_control` (`validate_typography.rs`) |
| `skeletonCount > 0` (`v10.0`), `chartPanelFillRatio < 0.84` (`v7.2`) | Unbounded loading skeletons with no data fallback; fixed-px SVG charts | Require `loading_fallback` / `data_state` pairing on `skeleton` and `fill_parent` / responsive `ResizeObserver` container contract on `sparkline`/`area_chart` | `vox/vuv/unbounded-skeleton`, `vox/vuv/fixed-chart-size` (`validate_totality.rs`) |
| `unstyledNativeSelectCount` (`v7.4`) | Raw `<select>` instead of styled theme primitive | Raw `<select>` banned when `select(...)` VUV primitive lowers to Radix/Bits-UI themed combobox/select | `web_ir_validate.style.raw_native_select` (`validate_a11y.rs`) |

---

## Five New Compile-Time Validation Passes

### 1. Multi-Theme Palette Matrix & `terminal_well` Isolation (`validate_palette.rs`)

Current VUV checks a single resolved `bg`/`color` pair (`validate_palette.rs:188-261`) and checks `@tokens` light/dark pairs separately. In VoxAxis, controls repeatedly looked legible in `arcane` (light Carrara marble) while breaking in `slate`/`void` (dark) or vice versa, or leaked `#38bdf8` sky-blue onto brass borders.

VUV v2 introduces **Theme-Matrix Verification**:

1. `TokenRegistry` loads all declared active theme profiles (`arcane`, `slate`, `glacier`, `high-contrast`) from `contracts/tokens/tokens.v1.json` and project `vox.tokens.json`.
2. For every `DomNode::Element` carrying `data-vox-surface`, `data-vox-color`, `data-vox-bg`, or `data-vox-border-color`, `walk_contrast` evaluates `(fg, bg)` across **every** active theme profile. Failure in any single profile is a hard compile error (`web_ir_validate.style.theme_matrix_contrast`).
3. **Digital-Hue & Brass-Clash Guard:** Surface themes tagged `semantic_palette: warm_classic` forbid raw palette references in banned hue buckets (`sky.*`, `cyan.*`, `indigo.*`, `purple.*`, raw `oklch(...)` with high cyan/violet chroma) unless wrapped inside `terminal_well(...)` or an explicit chart series palette.
4. **Terminal Well Isolation:** A `terminal_well` primitive establishes an isolated dark/obsidian ANSI surface boundary where monospace font tokens and ANSI-16 color pairs are validated against `>= 4.5:1` (`>= 7.0:1` for `high-contrast`) without contaminating outer surface font/theme budgets.

### 2. Real Portals, Hard Overlay Errors & Embedded Header Elision (`validate_overlay.rs`, `validate_layer.rs`)

- **Hard Errors:** `web_ir_validate.overlay.duplicate_z` and `web_ir_validate.overlay.position_conflict` move from `is_advisory_diagnostic == true` (`validate.rs`) to **blocking errors**.
- **True Portal Lowering:** Currently `modal` and `toast` in `primitives/mod.rs:429-466` emit inline `fixed` elements, which break when placed inside a parent with `transform`, `filter`, or `overflow: hidden`. VUV v2 lowers `modal`, `drawer`, `toast`, `popover`, and `sheet` through a dedicated `<Portal>` / Tauri-window-root mount in the unified React 19 + Signals emitter (`--target=web`), paired with focus-trap and opener-focus-restoration semantics (preventing the Radix-no-trigger focus drop documented in project memory).
- **Embedded Header Elision:** When a `component` containing `surface_header(...)` is rendered inside a `dock_shell` pane or `embedded=true` container, `WebIR` lowering automatically suppresses the duplicate outer frieze header (`friezeHeaderCount <= 1` guaranteed statically).

### 3. Static Intrinsic Layout & Mobile Touch-Target Solver (`validate_layout.rs`)

VUV v2 introduces a lightweight abstract box-layout pass over `WebIrModule::view_roots` parameterized by target viewport constraints:

- **Desktop Compact Floor (`900x600`) & Mobile Floor (`375x812`):** Every primitive has a statically known intrinsic minimum width (`button` label chars × glyph estimate + `pad_x`, `input` min-width `120px`, `rotary_knob` `44px`, `sidebar_rail` `64px`).
- **Non-Wrapping Row Conservation:** A `row(wrap=false)` or `toolbar` whose children do not declare `shrink=true`, `ellipsis=true`, or `scroll="horizontal"` must satisfy `sum(child_min_w) + (n - 1) * gap <= enclosing_container_min_w`. Exceeding `900px` (or `375px` on mobile-targeted components) emits `web_ir_validate.layout.overflow_risk`.
- **Priority Compaction Contracts:** `status_bar` and `toolbar` primitives enforce `collapse_priority: 1..=5` on optional segments and reject multi-row uncollapsed toolbars (`composerToolbarRowCount == 1` invariant).
- **Mobile Touch-Target & Safe-Area Checks:** When targeting mobile (`vox-rn-codegen` or responsive mobile routes), interactive primitives (`button`, `switch`, `tab`, `list_item` clickable) with explicit `w`/`h` below `44` (`44pt`) trigger `web_ir_validate.layout.touch_target_too_small`, and screen roots require `safe_area` or `screen_inset` compliance.

### 4. Handler, Binding & IPC Totality (`validate_totality.rs`)

Zero-paper-code discipline moves directly into the Vox compiler for UI code:

- **No Dead Interactive Controls (`vox/vuv/paper-control`):** Every `button`, `switch`, `slider`, `rotary_knob`, `input`, `textarea`, and `select` must bind at least one live side effect: `bind=...` to a reactive `state`, `on_click`/`on_change` referencing a non-empty handler or `state_machine.send(...)`, `href`/`to` pointing to a validated `routes` target, or `disabled=true` with a documented `todo_reason` only in explicit `example` files.
- **No Hollow Handlers (`vox/vuv/hollow-handler`):** Empty lambda bodies `{}` or `() => {}` attached to interactive UI events are compile errors in production modules.
- **Typed IPC Only (`vox/vuv/untyped-ipc`):** `extern fn` or component expressions calling raw `window.__TAURI__`, `invoke("...")`, or `fetch("/api/...")` directly are rejected when a typed `@endpoint` or `command` binding exists, enforcing the single typed transport funnel (`vox-client.ts` / `commands.ts`).

### 5. Typography, Glyph & Copy Hygiene (`validate_typography.rs`)

- **Zero Unicode Emojis / Dingbats (`vox/vuv/banned-glyph`):** String literals in UI text positions (`text(...)`, `heading(...)`, `button(...)`, `tab(...)`) are scanned against the Unicode `Extended_Pictographic` and BMP dingbat ranges (`audits.ts:289`). Authors use typed `icon(name="check", stroke=1.5)` which lowers to Lucide / bespoke vector SVG paths.
- **Clean Label Copy:** Raw markdown backticks and `[Bracketed]` placeholder button text inside non-code UI controls fail compile (`vox/vuv/raw-backtick-label`, `vox/vuv/bracketed-label`).
- **Surface Typography & Bevel Budgets:** Per view root (excluding `terminal_well` subtrees), `validate_typography` counts distinct `font_family` tokens (max `2`), distinct `size` tokens (max `5`), enforces the `xs` (`>= 11px`) readability floor on interactive/body text, and enforces `radius >= sm` (`>= 5px`) on cards and buttons.

---

## Claude Design / `v0.dev`-Class Primitive Vocabulary (30 Primitives)

Expanding `crates/vox-codegen/src/web_ir/primitives/mod.rs` from 14 to **30 semantic primitives** lets LLMs compose rich desktop studios, SaaS dashboards, and mobile screens in low-K VUV calls without touching raw HTML/CSS or hand-rolling Radix/Bits-UI boilerplate:

| Category | Primitives | Target Lowering (React 19 + Signals / RN Mobile) |
|---|---|---|
| **Layout & Shells** | `stack`, `column`, `row`, `wrap`, `app_shell`, `dock_shell`, `split_pane`, `bento_grid`, `bento_card`, `scroll_area` | CSS Grid/Flex + `@container/surface` (`bento_grid`), Paneforge / `react-resizable-panels` (`split_pane`), `Dockview` / tabbed panes (`dock_shell`), RN `ScrollView`/`SafeAreaView` |
| **Typography & Media** | `text`, `heading`, `link`, `image`, `icon`, `badge`, `avatar` | Semantic HTML + typed `lucide` / `Icons` SVG (`icon`), required `alt`/`aria-hidden` (`image`), RN `Text`/`Image` |
| **Interactive Controls** | `button`, `input`, `textarea`, `select`, `combobox`, `switch`, `slider`, `rotary_knob` | Native + Bits-UI / Radix `data-slot` primitives; two-way `bind=` lowering; RN `Pressable`/`TextInput`/`Switch` |
| **Navigation & Overlays** | `tabs`, `command_palette`, `popover`, `dropdown_menu`, `dialog`, `modal`, `drawer`, `sheet`, `toast`, `overlay`, `route_outlet` | Portal-mounted Bits-UI / Radix overlays with focus-restore + `ZTier` stacking; RN `Modal`/BottomSheet/Stack navigator |
| **Data & Studio** | `panel`, `card`, `list`, `list_item`, `data_table`, `stat_kpi`, `sparkline`, `area_chart`, `terminal_well`, `empty_state`, `skeleton` | Virtualized TanStack Table (`data_table`), responsive container-filling SVG charts (`sparkline`/`area_chart`), isolated ANSI `xterm`/monospaced well (`terminal_well`), data-guarded `skeleton` |

### `vox import-ui` — Structural TSX / Svelte / HTML to VUV v2 Lifter

Previously, `crates/vox-cli/src/v0_validate.rs` used regex heuristics over `v0.dev` TSX output and only emitted stderr warnings. VUV v2 replaces that paper guardrail with **`vox import-ui <file.tsx|file.svelte|file.html>`**:

1. Parses incoming TSX/JSX (via `oxc` or structured tag/attribute walker) or Svelte 5 templates into a draft `WebIrModule`.
2. Maps HTML + Tailwind utility classes (`flex flex-col gap-4 p-6 bg-zinc-900 text-zinc-100 rounded-xl`) back into canonical **VUV v2 primitives and token kwargs** (`card(pad=6, radius="xl", bg=zinc.900, color=zinc.100)`), converting `useState` / `$state` to `state`, `useMemo` / `$derived` to `derived`, and controlled inputs to `bind=`.
3. Runs full VUV v2 validation (`validate_palette_matrix`, `validate_layer`, `validate_layout`, `validate_totality`, `validate_typography`) and outputs clean, compiling `.vox` code plus deterministic repair diagnostics for any remaining contrast, overflow, or missing-handler gaps.

---

## Authoring Example (VUV v2 — Planned v11.0 Syntax)

```text
// Proposed v11.0 syntax (VUV v2 roadmap — not yet compiled by shipped voxc)
import std.ui

@tokens("arcane", "slate")
component PolicyToggleCard(policy_id: str, title: str, enabled: bool) {
    state active: bool = enabled
    state saving: bool = false

    @mutation fn toggle_policy(id: str, next: bool) to Result[bool]

    on change_toggle = fn(next: bool) {
        active = next
        saving = true
        let _ = toggle_policy(id: policy_id, next: next)
        saving = false
    }

    view: bento_card(surface="card.elevated", pad=4, radius="lg", gap=3) {
        row(justify="between", align="center", gap=3) {
            row(gap=2, align="center") {
                icon(name="shield-check", size="sm")
                heading(title, level=3, size="base", weight="semibold")
            }
            switch(bind=active, on_change=change_toggle, aria_label="Toggle policy", disabled=saving)
        }
        text("Enforced at compile and runtime.", size="sm", color="muted.fg")
    }
}
```

---

## Verification Matrix (TDD & Doubt-Driven)

1. **Forbidden Corpus (`examples/forbidden/`):** Expand `forbidden_corpus_test.rs` with >= 25 new `.vox` fixtures (`// expect-error: <code>`) covering every `GuiDomAuditMetrics` defect class (multi-theme contrast failure, `#38bdf8` brass clash, duplicate overlay `z`, inline `modal` inside `overflow="hidden"`, `900x600` non-shrinking row overflow, `<44pt` mobile touch target, empty `button` handler, raw Unicode emoji, raw backtick label, `>2` font families, unbounded `skeleton`, raw `invoke(...)`).
2. **Mutation Testing (Doubt-Driven):** Verify each VUV v2 validator test fails red before implementation and breaks if the corresponding validator branch is inverted or commented out.
3. **Cross-Target Parity:** Confirm identical `WebIrDiagnostic` blocking codes fire across web/desktop (`Target::TypeScript` / `--target=web`, React 19 + Fine-Grained Signals) and mobile (`vox-rn-codegen`).
