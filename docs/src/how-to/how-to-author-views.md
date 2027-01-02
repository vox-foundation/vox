---
title: "How to author Vox views (VUV)"
description: "Practical guide to writing UI in Vox using the view-call (VUV) authoring syntax. Covers primitives, typed style kwargs, conditionals, components, and escape hatches."
category: "How-To Guides"
status: "current"
training_eligible: true
training_rationale: "Canonical authoring guide for VUV — what MENS should learn to emit."
code_anchors:
  - "crates/vox-codegen-ts/src/hir_emit/compat.rs"
  - "crates/vox-rn-codegen/src/lib.rs"
  - "crates/vox-codegen/src/lib.rs"
  - "contracts/cli/command-registry.yaml"
---

# How to author Vox views (VUV)

Vox UI is built with **ordinary function calls**. There is no JSX, no class strings, and no separate styling DSL — every piece of a view is a typed Vox expression.

This guide is the practical companion to [`gui-authoring-syntax-2026.md`](../architecture/gui-authoring-syntax-2026.md), which is the design rationale.

## The three rules

1. **A view is an expression.** Built with function calls. Same syntax inside a `component`, in a top-level `let`, returned from a function.
2. **A trailing `{ … }` block is the call's children.** Each statement-position expression in the block is one child.
3. **Style is typed named arguments**, not class strings. The compiler emits Tailwind/CSS.

## Your first view

```vox
component Greeting(name: str) {
    view: column(pad=4, gap=2) {
        text(size="lg", weight="bold") { "Hello, " }
        text() { name }
    }
}
```

What's happening:

- `column(pad=4, gap=2)` is a primitive. It lowers to `<div class="flex flex-col p-4 gap-2">`.
- Children inside the `{ … }` block: two `text` elements.
- `text(size="lg", weight="bold")` adds `text-lg font-bold` to the emitted class list.
- `name` (a bare identifier) is one child — the runtime value of the parameter.

## Self-closing form

A view-call without children doesn't need an empty block. Three trigger forms all sugar to a self-closing element:

```vox
component SelfClosingCard() {
    view: panel(w=2, h=2, bg="zinc.600")
}

fn my_func() to str {
    return "ok"
}

fn wrap_some(x: str) to Option[str] {
    return Some(x)                       // capitalized + positional arg — enum constructor (regular call)
}

component CallFormsDemo() {
    state enabled: bool = false
    let _ = my_func()                    // bare lowercase, no args — regular function call
    view: column() {
        SelfClosingCard()                // capitalized — always a view-call
        panel(w=2, h=2, bg="zinc.600")   // recognized primitive — always a view-call
        input(attr_type="checkbox", bind=enabled) // lowercase + named-only args — view-call
    }
}
```

## The primitive set

These are recognized as UI primitives by the lowering layer. They emit a fixed HTML tag plus a base Tailwind class list, then accept your typed kwargs.

| Primitive | HTML | Notes |
|---|---|---|
| `stack`, `column` | `<div>` | flex, flex-col |
| `row` | `<div>` | flex, flex-row |
| `wrap` | `<div>` | flex, flex-wrap |
| `text` | `<p>` | accepts `size`, `weight` |
| `heading` | `<h1>`–`<h6>` | accepts `level` (1–6), `size`, `weight` |
| `link` | `<a>` | underline-on-hover styling |
| `image` | `<img>` | `src` and `alt` pass through as HTML attrs |
| `button` | `<button>` | accepts `variant: "default"|"outline"|"ghost"|"destructive"`, `size: "sm"|"lg"|"icon"` |
| `panel`, `card` | `<div>` | accept `surface` for token pairs |
| `list`, `list_item` | `<ul>` / `<li>` | |
| `route_outlet` | `<div>` | |
| `overlay`, `toast`, `drawer`, `modal` | `<div>` | accept `position`, `z` |

For anything not in the primitive set (raw HTML elements like `input`, `select`, `textarea`), the lowercase + named-args rule kicks in and the tag passes through verbatim.

## Universal style kwargs

Any primitive accepts these kwargs. Values resolve to Tailwind classes via a typed table; conflicts with primitive defaults on the same axis are auto-suppressed.

| Kwarg(s) | Tailwind |
|---|---|
| `pad`, `pad_x`, `pad_y`, `pad_t`, `pad_b`, `pad_l`, `pad_r` | `p-N`, `px-N`, … |
| `mb`, `mt`, `ml`, `mr`, `mx`, `my` | `mb-N`, … |
| `w`, `h`, `min_w`, `min_h`, `max_w`, `max_h` | `w-N`, `max-w-N`, … |
| `bg`, `color` | `bg-…`, `text-…` (token-shaped values like `zinc.400` auto-dash to `zinc-400`) |
| `border`, `border_x`/`y`/`t`/`b`/`l`/`r`, `border_color` | `border`, `border-x-N`, `border-{color}` |
| `radius`, `radius_t`/`b`/`l`/`r`/`tl`/`tr`/`bl`/`br` | `rounded`, `rounded-tl-N`, … |
| `overflow`, `overflow_x`, `overflow_y` | `overflow-…` |
| `flex`, `shrink`, `grow` | `flex-1`, `shrink-0`, … |
| `justify`, `items`, `gap`, `gap_x`, `gap_y` | `justify-X`, `items-X`, `gap-N` |
| `tracking`, `leading`, `case`, `italic`, `font_family` | `tracking-X`, `leading-X`, `uppercase`/`lowercase`, `italic`/`not-italic`, `font-mono`/`sans`/`serif` |
| `position`, `inset`, `top`, `bottom`, `left`, `right` | `absolute`/`relative`/`fixed`, `top-N`, … |
| `shadow`, `opacity` | `shadow`, `shadow-md`, `opacity-50` |
| `raw_class` | (escape hatch — value passes through verbatim) |

## Dynamic values

Style kwargs can take `if`/`else` expressions. The compiler lowers them to runtime ternaries inside `className`:

```vox
component Bubble(role: str) {
    view: panel(
        bg=if role is "user" { "amber.700/20" } else { "zinc.800" },
        radius_br=if role is "user" { "sm" } else { "2xl" }
    ) {
        text() { role }
    }
}
```

Lowers to (effectively):

```text
<div className={[
    (role === "user" ? "bg-amber-700/20" : "bg-zinc-800"),
    (role === "user" ? "rounded-br-sm" : "rounded-br-2xl"),
    /* primitive base classes */
].filter(Boolean).join(" ")}>
    <p>{role}</p>
</div>
```

Other expression shapes (function calls, complex computations) on a typed kwarg fall back to passthrough — fix the source so the value is a literal or `if`/`else`.

## Event handlers

Event kwargs use snake_case. The compiler renames to React-style camelCase at emit:

```vox
component CounterEvents() {
    state count: int = 0
    state draft: str = ""
    view: column(gap=2) {
        button(on_click={count = count + 1}) { "Increment" }
        input(attr_type="text", bind=draft)
    }
}
```

Supported events: `on_click`, `on_change`, `on_input`, `on_submit`, `on_keydown`, `on_keyup`, `on_mouseenter`, `on_mouseleave`. Add more in [`crates/vox-codegen-ts/src/hir_emit/compat.rs`](../../../crates/vox-codegen-ts/src/hir_emit/compat.rs).

## Reserved-keyword attribute names

HTML attributes whose names collide with Vox keywords (`type`, `for`, …) use the `attr_` prefix:

```vox
component KeywordAttrs() {
    state done: bool = false
    view: row(gap=2) {
        input(attr_type="checkbox", bind=done)
        label(attr_for="email") { "Email" }
    }
}
```

The parser strips `attr_` so the emitted HTML uses the bare attribute name.

## Children

Each statement-position expression inside a trailing block is one child. Expressions can be:

- **String literals** — `"Hello"`.
- **Bare identifiers / field access** — `name`, `t.title`.
- **Other view calls** — nested.
- **`if`/`else` expressions returning views** — branches must be view-shaped.
- **`match` expressions returning views** — each arm is a view.
- **`tasks.map(fn(t) { … })`** — list comprehensions.

```vox
component Dashboard(user: str) {
    view: text() { user }
}

component LoginForm() {
    view: text() { "Sign in" }
}

component AuthGate(logged_in: bool, current_user: str) {
    view: column() {
        if logged_in {
            Dashboard(user=current_user)
        } else {
            LoginForm()
        }
    }
}
```

## Calling React components

Capitalized callees + named-only args sugar to JSX self-closing. To call an existing React component, just call it:

```vox
import react { ComposerPanel, DataChart, ChatMessage } from "@acme/ui"

component ExternalReactDemo(msg: str) {
    view: column(gap=2) {
        ComposerPanel()
        DataChart(data=[1, 2, 3])
        ChatMessage(role="user", content=msg) {
            // children inside another view-call's block work too
            text() { "Reply" }
        }
    }
}
```

## Escape hatches

When typed kwargs don't cover what you need:

- **`raw_class="…"`** — Tailwind utilities verbatim. Use sparingly; everything in `raw_class` is invisible to the compiler.
- **Unknown kwargs** — pass through as raw HTML attributes (after kwarg-to-className resolution finds nothing).

## What's NOT supported

- Angle-bracket JSX (`<row>...</row>`) — retired. `<` in expression position is a parse error.
- Class strings as the styling primitive — replaced by typed kwargs.
- Positional args in view calls — view calls are keyword-only by design.
- HTML attributes whose name is a Vox keyword *without* the `attr_` prefix.

## Common patterns

### Conditional rendering

```vox
component ItemRow(item: str) {
    view: list_item() { item }
}

component ItemList(has_no_items: bool) {
    view: column() {
        if has_no_items {
            text(color="zinc.500") { "Nothing here yet." }
        } else {
            list() {
                ItemRow(item="First item")
            }
        }
    }
}
```

### Active-tab styling

```vox
component ActiveTabButton() {
    state active_tab: str = "speak"
    view: button(
        raw_class="tab-btn",
        bg=if active_tab is "speak" { "amber.700" } else { "transparent" },
        on_click={active_tab = "speak"}
    ) { "LOQUELA" }
}
```

### Surfaces (foreground/background pair)

```vox
component SurfacePanel(mine: bool, content: str) {
    view: panel(surface=if mine { "chat.user" } else { "chat.assistant" }) {
        text() { content }
    }
}
```

The `surface` kwarg pulls a registered foreground/background pair from the token registry; the VUV v2 validator checks WCAG contrast across all 4 theme profiles (`arcane`, `glacier`, `slate`, `high-contrast`) at compile time.

## VUV v2 30-Primitive Vocabulary & Compile-Time Guarantees (`v11.0`)

In addition to core layout primitives (`column`, `row`, `wrap`, `panel`, `card`, `button`, `text`, `heading`, `list`, `list_item`), VUV v2 provides semantic studio, chrome, overlay, and data-viz primitives enforced identically across React 19 + Fine-Grained Signals (`Target::TypeScript` / `--target=web`) and React Native (`vox-rn-codegen`):

- **Workspace & Chrome:** `app_shell`, `dock_shell`, `surface_header`, `bento_grid`, `bento_card`, `toolbar`, `scroll_col`, `terminal_well`, `empty_state`, `skeleton`
- **Controls & Overlays:** `switch`, `select`, `tabs`, `tab`, `dropdown_menu`, `tooltip`, `modal`, `drawer`, `toast`, `overlay`, `badge`, `icon`
- **Telemetry & Data-Viz:** `stat_kpi`, `rotary_knob`, `sparkline`, `area_chart` (requires `fill_parent=true` responsive sizing)

Every `.vox` UI module runs five blocking compile-time WebIR passes before emitting `.tsx`:
1. **4-Theme Palette Matrix & Digital Hue Gate (`validate_palette`):** Blocks raw digital Tailwind hues (`sky.*`, `violet.*`), low-contrast combinations across `arcane`/`glacier`/`slate`/`high-contrast`, and ANSI colors outside `terminal_well`.
2. **Layer & Portal Discipline (`validate_layer`, `validate_overlay`):** Rejects duplicate overlay `z` tiers, position conflicts, and nested `surface_header` inside embedded panes.
3. **Intrinsic Box Layout & Touch Targets (`validate_layout`):** Rejects non-wrapping rows overflowing `900×600` desktop or `375×812` mobile (`safe_area="true"`), toolbars lacking `collapse_priority`, and `< 44px` interactive touch targets.
4. **Control Totality & Typed IPC (`validate_totality`):** Rejects paper `button`/`input`/`switch` elements without handlers/bindings, hollow `{}` handlers, untyped `invoke("...")` strings, and unbounded `skeleton` placeholders.
5. **Typography & Semiotics (`validate_typography`):** Rejects pictographic emojis (use `icon(name="...")`), raw backtick/`[TODO]` labels, `> 2` font families, sub-`11px` text, and `< 5px` unbeveled interactive corners.

## Capability-Scoped Desktop IPC & React 19 Signals Projection (`v14.0`)

A single VUV v2 `.vox` module compiles to either **React 19 + Fine-Grained Signals + Axum** (`vox build app.vox --target=web -o dist/web`) or **React 19 + Fine-Grained Signals + Tauri 2 native desktop IPC** (`vox build app.vox --target=web --backend=rust-tauri -o dist/desktop`). Static `@uses(...)` declarations on server/storage helpers project directly into least-privilege Tauri 2 `capabilities/default.json` ACLs (`crates/vox-codegen/src/tauri_codegen.rs`), while `state`, `derived`, `@live` `Stream[T]` queries, and `mutation(invalidates: [...])` lower to the zero-dependency `vox-signals.ts` runtime (`useVoxSignal`, `useVoxComputed`, `voxBatch`, `3,033 B` gzipped) and typed Tauri `Channel<T>` bindings:

```vox
@uses(fs)
fn storage_ready() to bool {
    return true
}

query list_tasks(filter: str) to list[str] {
    let _ready = storage_ready()
    return ["Audit VUV v2 contrast", "Verify Tauri Channel stream"]
}

mutation(invalidates: [list_tasks]) create_task(title: str) to Result[str] {
    if title is "" {
        return Error("Task title required")
    }
    return Ok(title)
}

@live
query watch_events(channel_name: str) to Stream[str] {
    return ["stream:connected"]
}

component WorkbenchDeck(items: list[str]) {
    state draft_title: str = ""
    derived has_draft = draft_title isnt ""
    view: column(gap=3) {
        surface_header() {
            heading(level=2) { "React 19 + Signals + Tauri 2 Workbench" }
        }
        card(pad=4, gap=2, radius="lg") {
            row(gap=2, items="center") {
                input(placeholder="New workbench task", bind=draft_title)
                button(on_click=@cancellable fn() {
                    let _ = create_task(draft_title)
                    draft_title = ""
                }) { "Create Task" }
            }
            for item in items key=item {
                row(gap=2) {
                    text() { item }
                    badge() { if has_draft { "Drafting" } else { "Queued" } }
                }
            }
        }
    }
}
```

## Typed `extern component` Bridges & `vox import-ui`

Use `extern component` (single-line parameter signature, zero `any`) to bridge existing React or Svelte 5 components with full prop type-checking:

```vox
extern component RomanSurfaceHeader(domainTag: str, title: str, subtitle: str, waxSealBadge: str) = "../../components/ui/RomanSurfaceHeader"

component PolicyDeckHeader(domain_tag: str, title: str, subtitle: str, wax_seal: str, cli_command: str) {
    view: column(gap="2") {
        RomanSurfaceHeader(domainTag=domain_tag, title=title, subtitle=subtitle, waxSealBadge=wax_seal)
        terminal_well(aria_label="Policy audit CLI command") {
            text(size="xs") { cli_command }
        }
    }
}
```

To lift external `.tsx`, `.svelte`, or `.html` files into VUV v2 `.vox` (`--check` fails clean on VUV v2 errors without writing broken files), or extract strict `extern component` declarations from `.d.ts`/`.tsx`/`.svelte` files:

```bash
vox import-ui path/to/Widget.tsx --out path/to/Widget.vox --check
vox import-types path/to/RomanSurfaceHeader.tsx --out path/to/header.vox
vox build app.vox --target=web --backend=rust-tauri -o dist/workbench
```

## Where to read more

- [Tutorial: Building UI with VUV view-calls](../tutorials/tut-ui-integration.md)
- [Using the Vox Axis Desktop Workbench & Loquela Controls](how-to-axis-workbench.md)
- [Train MENS on macOS Metal & Apple Silicon oMLX](how-to-train-mens-macos-metal.md)
- [VUV v2 Compile-Time GUI Guarantees SSOT](../architecture/vuv-v2-compile-time-gui-guarantees-ssot-2026.md)
- [In-Chat Auto CV Flywheel Routing SSOT](../architecture/chat-auto-cv-flywheel-routing-ssot-2026.md)
- [Dynamic GUI Auto-Tour & BLAKE3 CV Pipeline](../architecture/voxlang-dynamic-gui-autotour-cv-pipeline-2026.md)
- [Svelte 5 + Tauri 2 Full-Stack Codegen Research (superseded by Path A `v14.0-lean`)](../architecture/svelte5-tauri2-fullstack-codegen-research-2026.md)
- [Browser Deployment Beyond Dual TS+Rust Delegation Research](../architecture/browser-deployment-beyond-dual-delegation-research-2026.md)
- [Sovereign Browser Execution & Zero-Split-Brain Roadmap](../architecture/sovereign-browser-execution-roadmap-2026.md)
- [GUI Authoring Syntax 2026 (design rationale)](../architecture/gui-authoring-syntax-2026.md)
- [Token registry and contrast validation](../reference/token-system.md)

## Live Reference (Auto-Synced)

<!-- openwiki:auto:start id="crate-overview:vox-codegen" -->
- **Crate:** `vox-codegen` · **Layer:** `L3` · **Kind:** `library` · **Manifest:** [`crates/vox-codegen/Cargo.toml`](../../../crates/vox-codegen/Cargo.toml) · **API:** [`vox-codegen`](../api/vox-codegen.generated.md)
- **Description:** Codegen + WebIR + hir_export extracted from vox-compiler. Consumes analysis types from vox-compiler.
<!-- openwiki:auto:end -->
