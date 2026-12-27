---
title: "Tutorial: Creación de interfaces de usuario con llamadas de vista de VUV"
description: "Aprende a crear interfaces de usuario modernas y reactivas en Vox usando la sintaxis de creación view-call (VUV) — llamadas a funciones + hijos en bloque final + kwargs de estilo tipados."
category: "Tutorials"
status: "current"
sort_order: 5
topic: "web-frontend"
domain: "gui"
authorship: "llm-assisted"
authorship_model: "claude-opus-4-6"
schema_type: "HowTo"
---
# Tutorial: Construcción de UI con llamadas de vista de VUV

<!-- kb:summary -->
Introduce la creación de frontend reactivo en Vox mediante la sintaxis de llamada de vista (VUV) dentro de declaraciones `component`. Demuestra argumentos de palabra clave de estilo tipados, composición de componentes, iteración con `.map(...)` y condicionales dentro de bloques hijos finales, conexión de `routes`, vinculación directa de eventos de UI a controladores `mutation` con campos de identidad de fila `Id[T]` y vías de escape `raw_class`.
<!-- /kb:summary -->

> [!NOTE]
> El JSX con corchetes angulares (`<row>...</row>`) se retiró en 2026-Q2. Todas las vistas usan la forma de llamada de vista de VUV. Consulta [`how-to-author-views.md`](../how-to/how-to-author-views.md) para ver la referencia completa.

## 1. La declaración `component`

Los componentes de interfaz de usuario de Vox se declaran con la palabra clave `component`. El cuerpo contiene estado, valores derivados, efectos y una expresión `view:` que produce el árbol renderizado.

```vox
component Profile(name: str, bio: str) {
    view: panel(pad=6, bg="white", shadow=true, radius="lg") {
        heading(level=2, size="xl", weight="bold") { name }
        text(color="gray.600") { bio }
    }
}
```

La vista es una única expresión: una llamada de vista `panel` con dos hijos. El estilo es una serie de argumentos tipados con nombre: `pad=6`, `bg="white"`, `radius="lg"`. El compilador los resuelve en clases de Tailwind.

## 2. Composición de componentes

Los componentes se componen llamándose entre sí. Los elementos invocados con mayúscula inicial que solo reciben argumentos con nombre pasan automáticamente a ser de autocierre; agrega un bloque final para los hijos.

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

## 3. Iteración y condicionales

Un bloque final puede contener expresiones `if`/`else`, `match` y `.map(...)`. Cada una debe producir valores con forma de vista.

```vox
component UserList(users: list[str]) {
    view: list() {
        users.map(fn(user) {
            list_item(pad_y=2) { user }
        })
    }
}
```

Renderizado condicional:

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

## 4. Vinculación a la lógica de backend

Los controladores de eventos de la interfaz de usuario llaman directamente a funciones `mutation` o `server` sin envoltorios fetch escritos a mano. Usa kwargs de eventos en snake_case (`on_click`, `on_change`, `on_submit`); el compilador los renombra a la sintaxis de eventos del framework de destino al emitir.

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

`table` siempre añade su propia clave primaria subrogada `_id`, que no se expone como fuente de Vox
field access (`t._id` does not typecheck). Any component referencing a row's
identidad, como el controlador de eliminación anterior, declara un campo `Id[Task]` explícito no literalmente
llamado `id` (que colisionaría con el `_id` añadido automáticamente y desencadenaría un compilador
advertencia en `crates/vox-compiler/src/typeck/ast_decl_lints.rs`).

El prefijo `attr_` en `attr_type` se elimina en tiempo de análisis para que el atributo HTML emitido sea `type="checkbox"` — es necesario porque `type` es una palabra clave de Vox.

## 5. Enrutamiento

Asigna las URL a componentes de nivel superior en el bloque `routes { }`:

```vox
component NewsletterForm() {
    view: text() { "Subscribe" }
}

routes {
    "/" to NewsletterForm
    "/profile" to UserProfile
}
```

## 6. Kwargs de estilo tipados

No escribirás cadenas de clases de Tailwind en el código fuente `.vox`. El estilo es una serie de argumentos con nombre. Los más comunes:

| Kwarg | Efecto |
|---|---|
| `pad`, `pad_x`, `pad_y` | relleno |
| `bg`, `color` | fondo, color de texto (`zinc.400` se convierte automáticamente en `zinc-400` con guion) |
| `radius` | radio de esquina (`xl`, `2xl`, `full`) |
| `border`, `border_color` | borde + color |
| `gap` | espaciado flex |
| `flex`, `shrink` | flex-1, shrink-0 |
| `case` | `upper`, `lower`, `normal` |
| `weight` | `normal`, `medium`, `semibold`, `bold` |

Los valores dinámicos (expresiones `if`) funcionan directamente:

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

Para escapes, usa `raw_class="…"` para insertar utilidades de Tailwind literalmente. Úsalo con moderación — el contenido de `raw_class` es invisible para el compilador.

## 7. Compilación para web o escritorio

Ejecuta `vox build` para emitir React 19 + Axum o runas de Svelte 5 + IPC de escritorio de Tauri 2 (ejecutando primero todas las 35 comprobaciones de VUV v2 WebIR):

```bash
# Default React 19 + Axum full-stack build:
vox build app.vox -o dist/web

# Svelte 5 runes + Tauri 2 native desktop build:
vox build app.vox --target svelte-ts --backend rust-tauri -o dist/desktop
```

Para la proyección de ACL de capacidades de Tauri 2 con `@uses(...)`, los enlaces `@live` `Stream[T]` `Channel<T>` y la referencia de VUV v2 de 30 primitivas, consulta [Cómo crear vistas en Vox](../how-to/how-to-author-views.md#capability-scoped-desktop-ipc--svelte-5-runes-projection-v114) y [`examples/golden/svelte_tauri_workbench/workbench.vox`](../../../examples/golden/svelte_tauri_workbench/workbench.vox).

---

**Próximos pasos**:
- [Cómo crear vistas de Vox (referencia completa de VUV v2 y `vox import-ui`)](../how-to/how-to-author-views.md)
- [Uso del banco de trabajo de escritorio Vox Axis, `oMLX` y autorreparación de CV en vivo](../how-to/how-to-axis-workbench.md)
- [Entrenar MENS en macOS Metal y Apple Silicon `oMLX`](../how-to/how-to-train-mens-macos-metal.md)
- [VUV v2: SSOT de garantías de GUI en tiempo de compilación](../architecture/vuv-v2-compile-time-gui-guarantees-ssot-2026.md)
- [SSOT de enrutamiento automático del flywheel de CV en el chat](../architecture/chat-auto-cv-flywheel-routing-ssot-2026.md)
- [Recorrido automático dinámico de GUI y pipeline de CV `BLAKE3`](../architecture/voxlang-dynamic-gui-autotour-cv-pipeline-2026.md)
- [Primera aplicación](tut-first-app.md): Aplica estos patrones de UI a una lista de tareas colaborativa.
- [Gestión de bases de conocimiento y OpenWiki autorreparable](tut-knowledgebase-and-openwiki.mdx): Mantén sincronizada la documentación de la superficie de la interfaz de usuario dentro de los delimitadores `openwiki:auto`.
