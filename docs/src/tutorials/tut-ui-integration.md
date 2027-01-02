---
title: "Tutorial: Building UI with VUV view-calls"
description: "Learn how to build modern, reactive UIs in Vox using the view-call (VUV) authoring syntax — function calls + trailing-block children + typed style kwargs."
category: "Tutorials"
status: "current"
sort_order: 5
topic: "web-frontend"
domain: "gui"
authorship: "llm-assisted"
authorship_model: "claude-opus-4-6"
schema_type: "HowTo"
code_anchors:
  - "crates/vox-compiler/src/typeck/ast_decl_lints.rs"
  - "examples/golden/svelte_tauri_workbench/workbench.vox"
  - "contracts/cli/command-registry.yaml"
---
# Tutorial: Building UI with VUV view-calls

<!-- kb:summary -->
Introduces reactive frontend authoring in Vox using the view-call (VUV) syntax inside `component` declarations. Demonstrates typed style keyword arguments, component composition, `.map(...)` iteration and conditionals inside trailing child blocks, `routes` wiring, binding UI events directly to `mutation` handlers with `Id[T]` row identity fields, `raw_class` escape hatches, and building unified React 19 plus Fine-Grained Signals (`--target=web`) apps for Axum or Tauri 2 desktop targets.
<!-- /kb:summary -->

> [!NOTE]
> Angle-bracket JSX (`<row>...</row>`) was retired in 2026-Q2. All views use the VUV view-call form. See [`how-to-author-views.md`](../how-to/how-to-author-views.md) for the full reference.

## 1. The `component` declaration

Vox UI components are declared with the `component` keyword. The body holds state, derived values, effects, and a `view:` expression that produces the rendered tree.

```vox
component Profile(name: str, bio: str) {
    view: panel(pad=6, bg="white", shadow=true, radius="lg") {
        heading(level=2, size="xl", weight="bold") { name }
        text(color="gray.600") { bio }
    }
}
```

The view is a single expression: a `panel` view-call with two children. Style is a series of typed named arguments — `pad=6`, `bg="white"`, `radius="lg"`. The compiler resolves these to Tailwind classes.

## 2. Composing components

Components compose by calling each other. Capitalized callees with named-only args become self-closing automatically; add a trailing block for children.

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

## 3. Iteration and conditionals

A trailing block can contain `if`/`else`, `match`, and `.map(...)` expressions. Each must produce view-shaped values.

```vox
component UserList(users: list[str]) {
    view: list() {
        users.map(fn(user) {
            list_item(pad_y=2) { user }
        })
    }
}
```

Conditional render:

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

## 4. Binding to backend logic

UI event handlers call `mutation` or `server` functions directly without hand-written fetch wrappers. Use snake_case event kwargs (`on_click`, `on_change`, `on_submit`); the compiler renames them to the target framework's event syntax at emit.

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

`table` always adds its own surrogate `_id` primary key, which is not exposed as a Vox-source
field access (`t._id` does not typecheck). Any component referencing a row's
identity, such as the delete handler above, declares an explicit `Id[Task]` field not literally
named `id` (which would collide with the auto-added `_id` and trigger a compiler
warning in `crates/vox-compiler/src/typeck/ast_decl_lints.rs`).

The `attr_` prefix on `attr_type` strips at parse time so the emitted HTML attribute is `type="checkbox"` — needed because `type` is a Vox keyword.

## 5. Routing

Map URLs to top-level components in the `routes { }` block:

```vox
component NewsletterForm() {
    view: text() { "Subscribe" }
}

routes {
    "/" to NewsletterForm
    "/profile" to UserProfile
}
```

## 6. Typed style kwargs

You will not write Tailwind class strings in `.vox` source. Style is a series of named arguments. Common ones:

| Kwarg | Effect |
|---|---|
| `pad`, `pad_x`, `pad_y` | padding |
| `bg`, `color` | background, text color (`zinc.400` auto-dashes to `zinc-400`) |
| `radius` | corner radius (`xl`, `2xl`, `full`) |
| `border`, `border_color` | border + color |
| `gap` | flex gap |
| `flex`, `shrink` | flex-1, shrink-0 |
| `case` | `upper`, `lower`, `normal` |
| `weight` | `normal`, `medium`, `semibold`, `bold` |

Dynamic values (`if` expressions) work directly:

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

For escapes, use `raw_class="…"` to drop in Tailwind utilities verbatim. Use sparingly — `raw_class` content is invisible to the compiler.

## 7. Building for web or desktop

Run `vox build` to emit unified React 19 + Fine-Grained Signals (`--target=web`) with either Axum or Tauri 2 desktop IPC (running all 35 VUV v2 WebIR checks first):

```bash
# Default React 19 + Fine-Grained Signals + Axum full-stack build:
vox build app.vox --target=web -o dist/web

# React 19 + Fine-Grained Signals + Tauri 2 native desktop build:
vox build app.vox --target=web --backend=rust-tauri -o dist/desktop
```

For `@uses(...)` Tauri 2 capability ACL projection, `@live` `Stream[T]` `Channel<T>` bindings, and the 30-primitive VUV v2 reference, see [How to author Vox views](../how-to/how-to-author-views.md#capability-scoped-desktop-ipc--react-19-signals-projection-v140) and [`examples/golden/svelte_tauri_workbench/workbench.vox`](../../../examples/golden/svelte_tauri_workbench/workbench.vox).

---

**Next Steps**:
- [How to author Vox views (full VUV v2 reference & `vox import-ui`)](../how-to/how-to-author-views.md)
- [Using the Vox Axis Desktop Workbench, `oMLX` & Live CV Self-Repair](../how-to/how-to-axis-workbench.md)
- [Train MENS on macOS Metal & Apple Silicon `oMLX`](../how-to/how-to-train-mens-macos-metal.md)
- [VUV v2 Compile-Time GUI Guarantees SSOT](../architecture/vuv-v2-compile-time-gui-guarantees-ssot-2026.md)
- [In-Chat Auto CV Flywheel Routing SSOT](../architecture/chat-auto-cv-flywheel-routing-ssot-2026.md)
- [Dynamic GUI Auto-Tour & `BLAKE3` CV Pipeline](../architecture/voxlang-dynamic-gui-autotour-cv-pipeline-2026.md)
- [First App](tut-first-app.md): Apply these UI patterns to a collaborative task list.
- [Managing Knowledgebases & Self-Healing OpenWiki](tut-knowledgebase-and-openwiki.mdx): Keep UI surface documentation synchronized inside `openwiki:auto` fences.

## Live Reference (Auto-Synced)

<!-- openwiki:auto:start id="crate-overview:vox-codegen" -->
- **Crate:** `vox-codegen` · **Layer:** `L3` · **Kind:** `library` · **Manifest:** [`crates/vox-codegen/Cargo.toml`](../../../crates/vox-codegen/Cargo.toml) · **API:** [`vox-codegen`](../api/vox-codegen.generated.md)
- **Description:** Codegen + WebIR + hir_export extracted from vox-compiler. Consumes analysis types from vox-compiler.
<!-- openwiki:auto:end -->
