---
title: "So erstellen Sie Vox-Views (VUV)"
description: "Praktischer Leitfaden zum Schreiben von UI in Vox mit der View-Call-Autorensyntax (VUV). Behandelt Primitive, typisierte Style-kwargs, Bedingungen, Komponenten und Escape-Hatches."
category: "How-To Guides"
status: "current"
training_eligible: true
training_rationale: "Canonical authoring guide for VUV — what MENS should learn to emit."
---

# Vox-Views (VUV) erstellen

Vox UI wird mit **gewöhnlichen Funktionsaufrufen** aufgebaut. Es gibt kein JSX, keine Klassen-Strings und keine separate Styling-DSL – jeder Teil einer Ansicht ist ein typisierter Vox-Ausdruck.

Dieser Leitfaden ist die praktische Ergänzung zu [`gui-authoring-syntax-2026.md`](../architecture/gui-authoring-syntax-2026.md), das die Designbegründung darstellt.

## Die drei Regeln

1. **Eine View ist ein Ausdruck.** Erstellt mit Funktionsaufrufen. Dieselbe Syntax innerhalb einer `component`, in einem Top-Level-`let`, zurückgegeben von einer Funktion.
2. **Ein nachgestellter `{ … }`-Block bildet die Kinder des Aufrufs.** Jeder Ausdruck in Anweisungsposition im Block ist ein Kind.
3. **Style besteht aus typisierten benannten Argumenten**, nicht aus Klassen-Strings. Der Compiler erzeugt Tailwind/CSS.

## Deine erste Ansicht

```vox
component Greeting(name: str) {
    view: column(pad=4, gap=2) {
        text(size="lg", weight="bold") { "Hello, " }
        text() { name }
    }
}
```

Was passiert:

- `column(pad=4, gap=2)` ist ein Primitiv. Es wird zu `<div class="flex flex-col p-4 gap-2">` abgesenkt.
- Kindelemente innerhalb des `{ … }`-Blocks: zwei `text`-Elemente.
- `text(size="lg", weight="bold")` fügt der ausgegebenen Klassenliste `text-lg font-bold` hinzu.
- `name` (ein reiner Bezeichner) ist ein Kindelement — der Laufzeitwert des Parameters.

## Selbstschließende Form

Ein View-Aufruf ohne Kindelemente benötigt keinen leeren Block. Drei Trigger-Formen sind allesamt syntaktischer Zucker für ein selbstschließendes Element:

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

## Die Menge der Primitiven

Diese werden von der Lowering-Schicht als UI-Primitive erkannt. Sie emittieren ein festes HTML-Tag plus eine Basisliste von Tailwind-Klassen und akzeptieren anschließend Ihre typisierten kwargs.

| Primitiv | HTML | Hinweise |
|---|---|---|
| `stack`, `column` | `<div>` | flex, flex-col |
| `row` | `<div>` | flex, flex-row |
| `wrap` | `<div>` | flex, flex-wrap |
| `text` | `<p>` | akzeptiert `size`, `weight` |
| `heading` | `<h1>`–`<h6>` | akzeptiert `level` (1–6), `size`, `weight` |
| `link` | `<a>` | Styling mit Unterstreichung beim Hovern |
| `image` | `<img>` | `src` und `alt` werden als HTML-Attribute durchgereicht |
| `button` | `<button>` | akzeptiert `variant: "default"|"outline"|"ghost"|"destructive"`, `size: "sm"|"lg"|"icon"` |
| `panel`, `card` | `<div>` | akzeptieren `surface` für Token-Paare |
| `list`, `list_item` | `<ul>` / `<li>` | |
| `route_outlet` | `<div>` | |
| `overlay`, `toast`, `drawer`, `modal` | `<div>` | akzeptieren `position`, `z` |

Für alles, was nicht zur Menge der Primitiven gehört (rohe HTML-Elemente wie `input`, `select`, `textarea`), greift die Regel für Kleinschreibung + benannte Argumente, und das Tag wird unverändert durchgereicht.

## Universelle Stil-kwargs

Jedes Primitiv akzeptiert diese kwargs. Werte werden über eine typisierte Tabelle zu Tailwind-Klassen aufgelöst; Konflikte mit den Standardwerten des Primitivs auf derselben Achse werden automatisch unterdrückt.

| Kwarg(s) | Tailwind |
|---|---|
| `pad`, `pad_x`, `pad_y`, `pad_t`, `pad_b`, `pad_l`, `pad_r` | `p-N`, `px-N`, … |
| `mb`, `mt`, `ml`, `mr`, `mx`, `my` | `mb-N`, … |
| `w`, `h`, `min_w`, `min_h`, `max_w`, `max_h` | `w-N`, `max-w-N`, … |
| `bg`, `color` | `bg-…`, `text-…` (Token-förmige Werte wie `zinc.400` werden automatisch mit Bindestrich zu `zinc-400` umgewandelt) |
| `border`, `border_x`/`y`/`t`/`b`/`l`/`r`, `border_color` | `border`, `border-x-N`, `border-{color}` |
| `radius`, `radius_t`/`b`/`l`/`r`/`tl`/`tr`/`bl`/`br` | `rounded`, `rounded-tl-N`, … |
| `overflow`, `overflow_x`, `overflow_y` | `overflow-…` |
| `flex`, `shrink`, `grow` | `flex-1`, `shrink-0`, … |
| `justify`, `items`, `gap`, `gap_x`, `gap_y` | `justify-X`, `items-X`, `gap-N` |
| `tracking`, `leading`, `case`, `italic`, `font_family` | `tracking-X`, `leading-X`, `uppercase`/`lowercase`, `italic`/`not-italic`, `font-mono`/`sans`/`serif` |
| `position`, `inset`, `top`, `bottom`, `left`, `right` | `absolute`/`relative`/`fixed`, `top-N`, … |
| `shadow`, `opacity` | `shadow`, `shadow-md`, `opacity-50` |
| `raw_class` | (Ausweg — Wert wird unverändert durchgereicht) |

## Dynamische Werte

Style-kwargs können `if`/`else`-Ausdrücke akzeptieren. Der Compiler überführt sie in ternäre Laufzeitausdrücke innerhalb von `className`:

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

Wird (effektiv) abgesenkt zu:

```text
<div className={[
    (role === "user" ? "bg-amber-700/20" : "bg-zinc-800"),
    (role === "user" ? "rounded-br-sm" : "rounded-br-2xl"),
    /* primitive base classes */
].filter(Boolean).join(" ")}>
    <p>{role}</p>
</div>
```

Andere Ausdrucksformen (Funktionsaufrufe, komplexe Berechnungen) bei einem typisierten kwarg fallen auf Passthrough zurück — korrigieren Sie den Quellcode, sodass der Wert ein Literal oder `if`/`else` ist.

## Event-Handler

Event-kwargs verwenden snake_case. Der Compiler benennt sie bei der Ausgabe in camelCase im React-Stil um:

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

Unterstützte Ereignisse: `on_click`, `on_change`, `on_input`, `on_submit`, `on_keydown`, `on_keyup`, `on_mouseenter`, `on_mouseleave`. Fügen Sie weitere in [`crates/vox-codegen-ts/src/hir_emit/compat.rs`](../../../crates/vox-codegen-ts/src/hir_emit/compat.rs) hinzu.

## Reservierte Schlüsselwörter als Attributnamen

HTML-Attribute, deren Namen mit Vox-Schlüsselwörtern kollidieren (`type`, `for`, …), verwenden das Präfix `attr_`:

```vox
component KeywordAttrs() {
    state done: bool = false
    view: row(gap=2) {
        input(attr_type="checkbox", bind=done)
        label(attr_for="email") { "Email" }
    }
}
```

Der Parser entfernt `attr_`, sodass das ausgegebene HTML den reinen Attributnamen verwendet.

## Kindelemente

Jeder Ausdruck in Anweisungsposition innerhalb eines nachgestellten Blocks ist ein Kind. Ausdrücke können sein:

- **String-Literale** — `"Hello"`.
- **Einfache Bezeichner / Feldzugriff** — `name`, `t.title`.
- **Andere View-Aufrufe** — verschachtelt.
- **`if`/`else`-Ausdrücke, die Views zurückgeben** — Zweige müssen die Form einer View haben.
- **`match`-Ausdrücke, die Views zurückgeben** — jeder Zweig ist eine View.
- **`tasks.map(fn(t) { … })`** — List Comprehensions.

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

## React-Komponenten aufrufen

Großgeschriebene Aufrufziele + ausschließlich benannte Argumente sind Syntaxzucker für selbstschließendes JSX. Um eine bestehende React-Komponente aufzurufen, rufe sie einfach auf:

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

## Escape-Hatches

Wenn typisierte kwargs nicht abdecken, was du brauchst:

- **`raw_class="…"`** — Tailwind-Utilities unverändert. Sparsam verwenden; alles in `raw_class` ist für den Compiler unsichtbar.
- **Unbekannte kwargs** — werden als rohe HTML-Attribute durchgereicht (nachdem die kwarg-zu-className-Auflösung nichts gefunden hat).

## Was NICHT unterstützt wird

- Spitzklammer-JSX (`<row>...</row>`) — eingestellt. `<` in Ausdrucksposition ist ein Parse-Fehler.
- Klassen-Strings als Styling-Primitiv — ersetzt durch typisierte kwargs.
- Positionsargumente in View-Aufrufen — View-Aufrufe erlauben konzeptbedingt nur Schlüsselwortargumente.
- HTML-Attribute, deren Name ein Vox-Schlüsselwort *ohne* das Präfix `attr_` ist.

## Häufige Muster

### Bedingtes Rendering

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

### Styling des aktiven Tabs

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

### Oberflächen (Vordergrund-/Hintergrundpaar)

```vox
component SurfacePanel(mine: bool, content: str) {
    view: panel(surface=if mine { "chat.user" } else { "chat.assistant" }) {
        text() { content }
    }
}
```

Das Keyword-Argument `surface` ruft ein registriertes Vordergrund-/Hintergrundpaar aus der Token-Registry ab; der VUV-v2-Validator prüft zur Kompilierzeit den WCAG-Kontrast über alle 4 Theme-Profile (`arcane`, `glacier`, `slate`, `high-contrast`) hinweg.

## VUV v2: Vokabular mit 30 Primitiven & Compile-Zeit-Garantien (`v11.0`)

Zusätzlich zu den grundlegenden Layout-Primitiven (`column`, `row`, `wrap`, `panel`, `card`, `button`, `text`, `heading`, `list`, `list_item`) bietet VUV v2 semantische Studio-, Chrome-, Overlay- und Datenvisualisierungs-Primitive, die über React 19 (`Target::TypeScript`), Svelte 5 (`Target::SvelteTs`) und React Native (`vox-rn-codegen`) hinweg identisch durchgesetzt werden:

- **Arbeitsbereich & Chrome:** `app_shell`, `dock_shell`, `surface_header`, `bento_grid`, `bento_card`, `toolbar`, `scroll_col`, `terminal_well`, `empty_state`, `skeleton`
- **Steuerelemente & Overlays:** `switch`, `select`, `tabs`, `tab`, `dropdown_menu`, `tooltip`, `modal`, `drawer`, `toast`, `overlay`, `badge`, `icon`
- **Telemetrie & Datenvisualisierung:** `stat_kpi`, `rotary_knob`, `sparkline`, `area_chart` (erfordert responsive Größenanpassung mit `fill_parent=true`)

Jedes `.vox`-UI-Modul durchläuft fünf blockierende WebIR-Passes zur Kompilierzeit, bevor `.tsx` oder `.svelte` ausgegeben wird:
1. **4-Theme-Palettenmatrix & Gate für digitale Farbtöne (`validate_palette`):** Blockiert rohe digitale Tailwind-Farbtöne (`sky.*`, `violet.*`), kontrastarme Kombinationen in `arcane`/`glacier`/`slate`/`high-contrast` sowie ANSI-Farben außerhalb von `terminal_well`.
2. **Layer- & Portal-Disziplin (`validate_layer`, `validate_overlay`):** Weist doppelte Overlay-`z`-Ebenen, Positionskonflikte und verschachtelte `surface_header` innerhalb eingebetteter Bereiche zurück.
3. **Intrinsisches Box-Layout & Touch-Ziele (`validate_layout`):** Lehnt nicht umbrechende Zeilen, die auf dem Desktop `900×600` oder mobil `375×812` (`safe_area="true"`) überschreiten, Symbolleisten ohne `collapse_priority` sowie interaktive Touch-Ziele mit `< 44px` ab.
4. **Steuerelement-Totalität & typisierte IPC (`validate_totality`):** Lehnt Attrappen-`button`/`input`/`switch`-Elemente ohne Handler/Bindings, leere `{}`-Handler, untypisierte `invoke("...")`-Strings und unbegrenzte `skeleton`-Platzhalter ab.
5. **Typografie & Semiotik (`validate_typography`):** Lehnt piktografische Emojis (`icon(name="...")` verwenden), rohe Backtick-/`[TODO]`-Labels, `> 2` Schriftfamilien, Text unter `11px` und nicht abgeschrägte interaktive Ecken `< 5px` ab.

## Capability-beschränkte Desktop-IPC & Svelte-5-Runes-Projektion (`v11.4`)

A single VUV v2 `.vox` module compiles to either **React 19 + Axum** (`vox build app.vox -o dist/web`) or **Svelte 5 runes + Tauri 2 native desktop IPC** (`vox build app.vox --target=svelte-ts --backend=rust-tauri -o dist/desktop`). Static `@uses(...)` declarations on server/storage helpers project directly into least-privilege Tauri 2 `capabilities/default.json` ACLs (`vox-tauri-codegen`), while `state`, `derived`, `@live` `Stream[T]` queries, and `mutation(invalidates: [...])` lower to Svelte 5 `$state`, `$derived`, `$props`, and typed Tauri `Channel<T>` bindings (`vox-codegen-svelte`):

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
            heading(level=2) { "Svelte 5 + Tauri 2 Workbench" }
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

## Typisierte `extern component`-Brücken & `vox import-ui`

Verwenden Sie `extern component` (einzeilige Parametersignatur, kein `any`), um bestehende React- oder Svelte-5-Komponenten mit vollständiger Prop-Typprüfung anzubinden:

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

Um externe `.tsx`-, `.svelte`- oder `.html`-Dateien in VUV v2 `.vox` zu überführen (`--check` schlägt bei Fehlern in VUV v2 sauber fehl, ohne fehlerhafte Dateien zu schreiben) oder strikte `extern component`-Deklarationen aus `.d.ts`/`.tsx`/`.svelte`-Dateien zu extrahieren:

```bash
vox import-ui path/to/Widget.tsx --out path/to/Widget.vox --check
vox import-types path/to/RomanSurfaceHeader.tsx --out path/to/header.vox
vox build app.vox --target=svelte-ts --backend=rust-tauri -o dist/workbench
```

## Weiterlesen

- [Tutorial: UI mit VUV-View-Calls erstellen](../tutorials/tut-ui-integration.md)
- [Verwendung der Vox Axis Desktop-Workbench & Loquela-Steuerelemente](how-to-axis-workbench.md)
- [MENS auf macOS Metal & Apple Silicon oMLX trainieren](how-to-train-mens-macos-metal.md)
- [VUV v2: GUI-Garantien zur Kompilierzeit (SSOT)](../architecture/vuv-v2-compile-time-gui-guarantees-ssot-2026.md)
- [SSOT für In-Chat-Auto-CV-Flywheel-Routing](../architecture/chat-auto-cv-flywheel-routing-ssot-2026.md)
- [Dynamische GUI-Auto-Tour & BLAKE3-CV-Pipeline](../architecture/voxlang-dynamic-gui-autotour-cv-pipeline-2026.md)
- [Svelte 5 + Tauri 2 Full-Stack-Codegen-Recherche](../architecture/svelte5-tauri2-fullstack-codegen-research-2026.md)
- [GUI-Authoring-Syntax 2026 (Entwurfsbegründung)](../architecture/gui-authoring-syntax-2026.md)
- [Token-Register und Kontrastvalidierung](../reference/token-system.md)
