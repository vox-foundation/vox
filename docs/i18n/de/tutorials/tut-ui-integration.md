---
title: "Tutorial: UI mit VUV-View-Calls erstellen"
description: "Erfahre, wie du moderne, reaktive UIs in Vox mit der View-Call-Authoring-Syntax (VUV) erstellst – Funktionsaufrufe + Trailing-Block-Kindelemente + typisierte Style-kwargs."
category: "Tutorials"
status: "current"
sort_order: 5
topic: "web-frontend"
domain: "gui"
authorship: "llm-assisted"
authorship_model: "claude-opus-4-6"
schema_type: "HowTo"
---
# Tutorial: UI mit VUV-View-Aufrufen erstellen

<!-- kb:summary -->
Führt in die reaktive Frontend-Entwicklung in Vox mithilfe der View-Call-Syntax (VUV) innerhalb von `component`-Deklarationen ein. Demonstriert typisierte Style-Schlüsselwortargumente, Komponentenkomposition, `.map(...)`-Iteration und Bedingungen innerhalb nachgestellter Kind-Blöcke, `routes`-Verdrahtung, die direkte Bindung von UI-Ereignissen an `mutation`-Handler mit `Id[T]`-Zeilenidentitätsfeldern sowie `raw_class`-Escape-Hatches.
<!-- /kb:summary -->

> [!NOTE]
> JSX in spitzen Klammern (`<row>...</row>`) wurde in 2026-Q2 eingestellt. Alle Views verwenden die VUV-View-Aufrufform. Siehe [`how-to-author-views.md`](../how-to/how-to-author-views.md) für die vollständige Referenz.

## 1. Die `component`-Deklaration

Vox-UI-Komponenten werden mit dem Schlüsselwort `component` deklariert. Der Rumpf enthält Zustand, abgeleitete Werte, Effekte und einen `view:`-Ausdruck, der den gerenderten Baum erzeugt.

```vox
component Profile(name: str, bio: str) {
    view: panel(pad=6, bg="white", shadow=true, radius="lg") {
        heading(level=2, size="xl", weight="bold") { name }
        text(color="gray.600") { bio }
    }
}
```

Die View ist ein einzelner Ausdruck: ein `panel`-View-Aufruf mit zwei Kindern. Der Stil ist eine Reihe typisierter benannter Argumente – `pad=6`, `bg="white"`, `radius="lg"`. Der Compiler löst diese in Tailwind-Klassen auf.

## 2. Komponenten zusammensetzen

Komponenten setzen sich zusammen, indem sie einander aufrufen. Großgeschriebene Aufrufziele mit ausschließlich benannten Argumenten werden automatisch selbstschließend; fügen Sie einen nachgestellten Block für Kindelemente hinzu.

```vox
component UserProfile() {
    view: column() {
        heading(level=1) { "User Profile" }
        Profile(name="Alice", bio="Developer")
    }
}

routes {
    "/profile" to UserProfile
}
```

## 3. Iteration und Bedingungen

Ein nachgestellter Block kann `if`/`else`-, `match`- und `.map(...)`-Ausdrücke enthalten. Jeder muss View-förmige Werte erzeugen.

```vox
component UserList(users: list[str]) {
    view: list() {
        users.map(fn(user) {
            list_item(pad_y=2) { user }
        })
    }
}
```

Bedingtes Rendern:

```vox
component MaybeBanner(show: bool) {
    view: column() {
        if show {
            panel(bg="amber.100", pad=3) {
                text() { "Heads up!" }
            }
        } else {
            text() { "" }
        }
    }
}
```

## 4. Anbindung an die Backend-Logik

UI-Event-Handler rufen `mutation`- oder `server`-Funktionen direkt ohne handgeschriebene Fetch-Wrapper auf. Verwenden Sie Event-kwargs in snake_case (`on_click`, `on_change`, `on_submit`); der Compiler benennt sie bei der Ausgabe in die Event-Syntax des Ziel-Frameworks um.

```vox
table Task {
    task_id: Id[Task]
    title:   str
    done:    bool
}

mutation complete_task(task_id: Id[Task]) to Result[str] {
    db.Task.delete(task_id)?
    return Ok("completed")
}

component TaskRow(t: Task) {
    view: row(items="center", gap=2) {
        input(
            attr_type="checkbox",
            checked=t.done,
            on_change={fn(_v) complete_task(t.task_id)}
        )
        text() { t.title }
    }
}
```

`table` fügt immer seinen eigenen Surrogat-Primärschlüssel `_id` hinzu, der nicht als Vox-Quelle offengelegt wird
field access (`t._id` does not typecheck). Any component referencing a row's
Identität, wie der obige Lösch-Handler, deklariert ein explizites `Id[Task]`-Feld nicht wörtlich
namens `id` (was mit der automatisch hinzugefügten `_id` kollidieren und einen Compiler
Warnung in `crates/vox-compiler/src/typeck/ast_decl_lints.rs`).

Das Präfix `attr_` bei `attr_type` wird zur Parse-Zeit entfernt, sodass das ausgegebene HTML-Attribut `type="checkbox"` lautet – erforderlich, da `type` ein Vox-Schlüsselwort ist.

## 5. Routing

Ordnen Sie URLs Top-Level-Komponenten im `routes { }`-Block zu:

```vox
component NewsletterForm() {
    view: text() { "Subscribe" }
}

routes {
    "/" to NewsletterForm
    "/profile" to UserProfile
}
```

## 6. Typisierte Style-kwargs

Du schreibst keine Tailwind-Klassenstrings im `.vox`-Quellcode. Style ist eine Reihe benannter Argumente. Gängige sind:

| Kwarg | Wirkung |
|---|---|
| `pad`, `pad_x`, `pad_y` | Innenabstand |
| `bg`, `color` | Hintergrund, Textfarbe (`zinc.400` wird automatisch mit Bindestrich zu `zinc-400` umgewandelt) |
| `radius` | Eckenradius (`xl`, `2xl`, `full`) |
| `border`, `border_color` | Rahmen + Farbe |
| `gap` | Flex-Abstand |
| `flex`, `shrink` | flex-1, shrink-0 |
| `case` | `upper`, `lower`, `normal` |
| `weight` | `normal`, `medium`, `semibold`, `bold` |

Dynamische Werte (`if`-Ausdrücke) funktionieren direkt:

```vox
fn submit() {
    print("submitted")
}

component SubmitButton(is_primary: bool) {
    view: button(
        bg=if is_primary { "amber.700" } else { "zinc.800" },
        color=if is_primary { "white" } else { "zinc.300" },
        on_click={submit()}
    ) { "Send" }
}
```

Für Ausnahmefälle verwenden Sie `raw_class="…"`, um Tailwind-Utilities unverändert einzufügen. Sparsam verwenden – der Inhalt von `raw_class` ist für den Compiler unsichtbar.

## 7. Für Web oder Desktop erstellen

Führen Sie `vox build` aus, um entweder React 19 + Axum oder Svelte 5 Runes + Tauri 2 Desktop-IPC auszugeben (dabei werden zuerst alle 35 VUV v2 WebIR-Prüfungen ausgeführt):

```bash
# Default React 19 + Axum full-stack build:
vox build app.vox -o dist/web

# Svelte 5 runes + Tauri 2 native desktop build:
vox build app.vox --target svelte-ts --backend rust-tauri -o dist/desktop
```

Für die Tauri-2-Capability-ACL-Projektion über `@uses(...)`, `@live` `Stream[T]` `Channel<T>`-Bindungen und die Referenz der 30 VUV-v2-Primitive siehe [So erstellen Sie Vox-Views](../how-to/how-to-author-views.md#capability-scoped-desktop-ipc--svelte-5-runes-projection-v114) und [`examples/golden/svelte_tauri_workbench/workbench.vox`](../../../examples/golden/svelte_tauri_workbench/workbench.vox).

---

**Nächste Schritte**:
- [So erstellen Sie Vox-Views (vollständige VUV-v2-Referenz & `vox import-ui`)](../how-to/how-to-author-views.md)
- [Verwendung der Vox Axis Desktop-Workbench, `oMLX` & Live-CV-Selbstreparatur](../how-to/how-to-axis-workbench.md)
- [MENS auf macOS Metal & Apple Silicon `oMLX` trainieren](../how-to/how-to-train-mens-macos-metal.md)
- [VUV v2 SSOT für GUI-Garantien zur Kompilierzeit](../architecture/vuv-v2-compile-time-gui-guarantees-ssot-2026.md)
- [SSOT für automatisches In-Chat-CV-Flywheel-Routing](../architecture/chat-auto-cv-flywheel-routing-ssot-2026.md)
- [Dynamische GUI-Auto-Tour & `BLAKE3`-CV-Pipeline](../architecture/voxlang-dynamic-gui-autotour-cv-pipeline-2026.md)
- [Erste App](tut-first-app.md): Wenden Sie diese UI-Muster auf eine kollaborative Aufgabenliste an.
- [Wissensdatenbanken & selbstheilendes OpenWiki verwalten](tut-knowledgebase-and-openwiki.mdx): Dokumentation der UI-Oberfläche innerhalb von `openwiki:auto`-Blöcken synchron halten.
