---
title: "Cómo crear vistas de Vox (VUV)"
description: "Guía práctica para escribir UI en Vox usando la sintaxis de creación view-call (VUV). Cubre primitivas, kwargs de estilo tipados, condicionales, componentes y vías de escape."
category: "How-To Guides"
status: "current"
training_eligible: true
training_rationale: "Canonical authoring guide for VUV — what MENS should learn to emit."
---

# Cómo crear vistas de Vox (VUV)

Vox UI se construye con **llamadas a funciones ordinarias**. No hay JSX, ni cadenas de clases, ni un DSL de estilos separado: cada parte de una vista es una expresión tipada de Vox.

Esta guía es el complemento práctico de [`gui-authoring-syntax-2026.md`](../architecture/gui-authoring-syntax-2026.md), que es la justificación del diseño.

## Las tres reglas

1. **Una vista es una expresión.** Construida con llamadas a funciones. Misma sintaxis dentro de un `component`, en un `let` de nivel superior o devuelta por una función.
2. **Un bloque `{ … }` al final son los hijos de la llamada.** Cada expresión en posición de sentencia en el bloque es un hijo.
3. **El estilo son argumentos con nombre tipados**, no cadenas de clases. El compilador emite Tailwind/CSS.

## Tu primera vista

```vox
component Greeting(name: str) {
    view: column(pad=4, gap=2) {
        text(size="lg", weight="bold") { "Hello, " }
        text() { name }
    }
}
```

Qué está ocurriendo:

- `column(pad=4, gap=2)` es una primitiva. Se reduce a `<div class="flex flex-col p-4 gap-2">`.
- Hijos dentro del bloque `{ … }`: dos elementos `text`.
- `text(size="lg", weight="bold")` añade `text-lg font-bold` a la lista de clases emitida.
- `name` (un identificador simple) es un hijo — el valor del parámetro en entorno de ejecución.

## Forma de autocierre

Una llamada a vista sin hijos no necesita un bloque vacío. Las tres formas de activación son azúcar sintáctico para un elemento autocerrado:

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

## El conjunto de primitivas

Estas son reconocidas como primitivas de UI por la capa de reducción. Emiten una etiqueta HTML fija más una lista base de clases de Tailwind y luego aceptan tus kwargs tipados.

| Primitiva | HTML | Notas |
|---|---|---|
| `stack`, `column` | `<div>` | flex, flex-col |
| `row` | `<div>` | flex, flex-row |
| `wrap` | `<div>` | flex, flex-wrap |
| `text` | `<p>` | acepta `size`, `weight` |
| `heading` | `<h1>`–`<h6>` | acepta `level` (1–6), `size`, `weight` |
| `link` | `<a>` | estilo de subrayado al pasar el cursor |
| `image` | `<img>` | `src` y `alt` pasan como atributos HTML |
| `button` | `<button>` | acepta `variant: "default"|"outline"|"ghost"|"destructive"`, `size: "sm"|"lg"|"icon"` |
| `panel`, `card` | `<div>` | aceptan `surface` para pares de tokens |
| `list`, `list_item` | `<ul>` / `<li>` | |
| `route_outlet` | `<div>` | |
| `overlay`, `toast`, `drawer`, `modal` | `<div>` | aceptan `position`, `z` |

Para todo lo que no esté en el conjunto de primitivas (elementos HTML en bruto como `input`, `select`, `textarea`), se activa la regla de minúsculas + argumentos con nombre y la etiqueta pasa tal cual.

## Kwargs de estilo universales

Cualquier primitiva acepta estos kwargs. Los valores se resuelven en clases de Tailwind mediante una tabla tipada; los conflictos con los valores predeterminados de la primitiva en el mismo eje se suprimen automáticamente.

| Kwarg(s) | Tailwind |
|---|---|
| `pad`, `pad_x`, `pad_y`, `pad_t`, `pad_b`, `pad_l`, `pad_r` | `p-N`, `px-N`, … |
| `mb`, `mt`, `ml`, `mr`, `mx`, `my` | `mb-N`, … |
| `w`, `h`, `min_w`, `min_h`, `max_w`, `max_h` | `w-N`, `max-w-N`, … |
| `bg`, `color` | `bg-…`, `text-…` (los valores con forma de token como `zinc.400` se convierten automáticamente con guion en `zinc-400`) |
| `border`, `border_x`/`y`/`t`/`b`/`l`/`r`, `border_color` | `border`, `border-x-N`, `border-{color}` |
| `radius`, `radius_t`/`b`/`l`/`r`/`tl`/`tr`/`bl`/`br` | `rounded`, `rounded-tl-N`, … |
| `overflow`, `overflow_x`, `overflow_y` | `overflow-…` |
| `flex`, `shrink`, `grow` | `flex-1`, `shrink-0`, … |
| `justify`, `items`, `gap`, `gap_x`, `gap_y` | `justify-X`, `items-X`, `gap-N` |
| `tracking`, `leading`, `case`, `italic`, `font_family` | `tracking-X`, `leading-X`, `uppercase`/`lowercase`, `italic`/`not-italic`, `font-mono`/`sans`/`serif` |
| `position`, `inset`, `top`, `bottom`, `left`, `right` | `absolute`/`relative`/`fixed`, `top-N`, … |
| `shadow`, `opacity` | `shadow`, `shadow-md`, `opacity-50` |
| `raw_class` | (vía de escape — el valor pasa literalmente) |

## Valores dinámicos

Los kwargs de estilo admiten expresiones `if`/`else`. El compilador los reduce a ternarios de entorno de ejecución dentro de `className`:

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

Se reduce a (en la práctica):

```text
<div className={[
    (role === "user" ? "bg-amber-700/20" : "bg-zinc-800"),
    (role === "user" ? "rounded-br-sm" : "rounded-br-2xl"),
    /* primitive base classes */
].filter(Boolean).join(" ")}>
    <p>{role}</p>
</div>
```

Otras formas de expresión (llamadas a funciones, cálculos complejos) en un kwarg tipado recurren a passthrough — corrige el código fuente para que el valor sea un literal o `if`/`else`.

## Controladores de eventos

Los kwargs de eventos usan snake_case. El compilador los renombra a camelCase al estilo de React al emitir:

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

Eventos admitidos: `on_click`, `on_change`, `on_input`, `on_submit`, `on_keydown`, `on_keyup`, `on_mouseenter`, `on_mouseleave`. Agrega más en [`crates/vox-codegen-ts/src/hir_emit/compat.rs`](../../../crates/vox-codegen-ts/src/hir_emit/compat.rs).

## Nombres de atributos con palabras clave reservadas

Los atributos HTML cuyos nombres colisionan con las palabras clave de Vox (`type`, `for`, …) usan el prefijo `attr_`:

```vox
component KeywordAttrs() {
    state done: bool = false
    view: row(gap=2) {
        input(attr_type="checkbox", bind=done)
        label(attr_for="email") { "Email" }
    }
}
```

El analizador elimina `attr_` para que el HTML emitido use el nombre de atributo sin prefijo.

## Hijos

Cada expresión en posición de sentencia dentro de un bloque final es un hijo. Las expresiones pueden ser:

- **Literales de cadena** — `"Hello"`.
- **Identificadores simples / acceso a campos** — `name`, `t.title`.
- **Otras llamadas a vistas** — anidadas.
- **expresiones `if`/`else` que devuelven vistas** — las ramas deben tener forma de vista.
- **expresiones `match` que devuelven vistas** — cada rama es una vista.
- **`tasks.map(fn(t) { … })`** — comprensiones de listas.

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

## Llamar a componentes de React

Los elementos invocados con mayúscula inicial + argumentos solo con nombre son azúcar sintáctico para JSX autocerrado. Para llamar a un componente de React existente, simplemente llámalo:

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

## Vías de escape

Cuando los kwargs tipados no cubren lo que necesitas:

- **`raw_class="…"`** — Utilidades de Tailwind tal cual. Úsalo con moderación; todo lo que está en `raw_class` es invisible para el compilador.
- **Kwargs desconocidos** — se pasan directamente como atributos HTML sin procesar (después de que la resolución de kwarg a className no encuentre nada).

## Qué NO se admite

- JSX con corchetes angulares (`<row>...</row>`) — retirado. `<` en posición de expresión es un error de análisis sintáctico.
- Cadenas de clase como la primitiva de estilo — reemplazadas por kwargs tipados.
- Argumentos posicionales en llamadas a vistas — las llamadas a vistas solo admiten argumentos con palabra clave por diseño.
- Atributos HTML cuyo nombre es una palabra clave de Vox *sin* el prefijo `attr_`.

## Patrones comunes

### Renderizado condicional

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

### Estilo de la pestaña activa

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

### Superficies (par de primer plano/fondo)

```vox
component SurfacePanel(mine: bool, content: str) {
    view: panel(surface=if mine { "chat.user" } else { "chat.assistant" }) {
        text() { content }
    }
}
```

El kwarg `surface` obtiene un par de primer plano/fondo registrado del registro de tokens; el validador VUV v2 comprueba el contraste WCAG en los 4 perfiles de tema (`arcane`, `glacier`, `slate`, `high-contrast`) en tiempo de compilación.

## Vocabulario de 30 primitivas de VUV v2 y garantías en tiempo de compilación (`v11.0`)

Además de las primitivas principales de diseño (`column`, `row`, `wrap`, `panel`, `card`, `button`, `text`, `heading`, `list`, `list_item`), VUV v2 proporciona primitivas semánticas de estudio, chrome, superposición y visualización de datos aplicadas de forma idéntica en React 19 (`Target::TypeScript`), Svelte 5 (`Target::SvelteTs`) y React Native (`vox-rn-codegen`):

- **Espacio de trabajo y marco:** `app_shell`, `dock_shell`, `surface_header`, `bento_grid`, `bento_card`, `toolbar`, `scroll_col`, `terminal_well`, `empty_state`, `skeleton`
- **Controles y superposiciones:** `switch`, `select`, `tabs`, `tab`, `dropdown_menu`, `tooltip`, `modal`, `drawer`, `toast`, `overlay`, `badge`, `icon`
- **Telemetría y visualización de datos:** `stat_kpi`, `rotary_knob`, `sparkline`, `area_chart` (requiere dimensionamiento responsivo con `fill_parent=true`)

Cada módulo de interfaz de usuario `.vox` ejecuta cinco pasadas bloqueantes de WebIR en tiempo de compilación antes de emitir `.tsx` o `.svelte`:
1. **Matriz de paletas de 4 temas y compuerta de matices digitales (`validate_palette`):** Bloquea matices digitales sin procesar de Tailwind (`sky.*`, `violet.*`), combinaciones de bajo contraste en `arcane`/`glacier`/`slate`/`high-contrast` y colores ANSI fuera de `terminal_well`.
2. **Disciplina de capas y portales (`validate_layer`, `validate_overlay`):** Rechaza niveles `z` de superposición duplicados, conflictos de posición y `surface_header` anidados dentro de paneles incrustados.
3. **Diseño de caja intrínseca y áreas táctiles (`validate_layout`):** Rechaza filas sin ajuste de línea que desborden `900×600` en escritorio o `375×812` en móvil (`safe_area="true"`), barras de herramientas sin `collapse_priority` y áreas táctiles interactivas de `< 44px`.
4. **Totalidad de controles e IPC tipado (`validate_totality`):** Rechaza elementos `button`/`input`/`switch` solo en papel sin controladores/enlaces, controladores `{}` vacíos, cadenas `invoke("...")` sin tipar y marcadores de posición `skeleton` sin límite.
5. **Tipografía y semiótica (`validate_typography`):** Rechaza emojis pictográficos (usa `icon(name="...")`), etiquetas con comillas invertidas/`[TODO]` sin procesar, `> 2` familias de fuentes, texto inferior a `11px` y esquinas interactivas sin biselar de `< 5px`.

## IPC de escritorio con ámbito de capacidades y proyección de runas de Svelte 5 (`v11.4`)

Un único módulo VUV v2 `.vox` se compila en **React 19 + Axum** (`vox build app.vox -o dist/web`) o en **runas de Svelte 5 + IPC nativo de escritorio de Tauri 2** (`vox build app.vox --target=svelte-ts --backend=rust-tauri -o dist/desktop`). Las declaraciones estáticas `@uses(...)` en las funciones auxiliares de servidor/almacenamiento se proyectan directamente en las ACL `capabilities/default.json` de privilegio mínimo de Tauri 2 (`vox-tauri-codegen`), mientras que `state`, `derived`, las consultas `@live` `Stream[T]` y `mutation(invalidates: [...])` se reducen a `$state`, `$derived` y `$props` de Svelte 5, y a enlaces tipados `Channel<T>` de Tauri (`vox-codegen-svelte`):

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

## Puentes `extern component` tipados y `vox import-ui`

Usa `extern component` (firma de parámetros de una sola línea, sin `any`) para conectar componentes existentes de React o Svelte 5 con verificación completa de tipos de props:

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

Para convertir archivos externos `.tsx`, `.svelte` o `.html` a `.vox` de VUV v2 (`--check` falla de forma limpia ante errores de VUV v2 sin escribir archivos dañados), o para extraer declaraciones estrictas `extern component` de archivos `.d.ts`/`.tsx`/`.svelte`:

```bash
vox import-ui path/to/Widget.tsx --out path/to/Widget.vox --check
vox import-types path/to/RomanSurfaceHeader.tsx --out path/to/header.vox
vox build app.vox --target=svelte-ts --backend=rust-tauri -o dist/workbench
```

## Dónde leer más

- [Tutorial: Creación de UI con llamadas de vista VUV](../tutorials/tut-ui-integration.md)
- [Uso del entorno de trabajo de escritorio Vox Axis y los controles Loquela](how-to-axis-workbench.md)
- [Entrenar MENS en macOS Metal y Apple Silicon oMLX](how-to-train-mens-macos-metal.md)
- [SSOT de garantías de GUI en tiempo de compilación de VUV v2](../architecture/vuv-v2-compile-time-gui-guarantees-ssot-2026.md)
- [SSOT de enrutamiento automático del volante de inercia de CV en el chat](../architecture/chat-auto-cv-flywheel-routing-ssot-2026.md)
- [Recorrido automático dinámico de GUI y pipeline de CV BLAKE3](../architecture/voxlang-dynamic-gui-autotour-cv-pipeline-2026.md)
- [Investigación de generación de código full-stack para Svelte 5 + Tauri 2](../architecture/svelte5-tauri2-fullstack-codegen-research-2026.md)
- [Sintaxis de creación de GUI 2026 (justificación del diseño)](../architecture/gui-authoring-syntax-2026.md)
- [Registro de tokens y validación de contraste](../reference/token-system.md)
