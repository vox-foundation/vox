---
title: "教程：使用 VUV 视图调用构建 UI"
description: "了解如何在 Vox 中使用视图调用（VUV）编写语法构建现代、响应式的 UI——函数调用 + 尾随块子元素 + 类型化样式关键字参数。"
category: "Tutorials"
status: "current"
sort_order: 5
topic: "web-frontend"
domain: "gui"
authorship: "llm-assisted"
authorship_model: "claude-opus-4-6"
schema_type: "HowTo"
---
# 教程：使用 VUV 视图调用构建 UI

<!-- kb:summary -->
介绍如何在 Vox 的 `component` 声明内使用视图调用（VUV）语法编写响应式前端。演示带类型的样式关键字参数、组件组合、尾随子块中的 `.map(...)` 迭代与条件语句、`routes` 连接、使用 `Id[T]` 行标识字段将 UI 事件直接绑定到 `mutation` 处理程序，以及 `raw_class` 逃生舱。
<!-- /kb:summary -->

> [!NOTE]
> 尖括号 JSX（`<row>...</row>`）已于 2026-Q2 停用。所有视图均使用 VUV 视图调用形式。完整参考请参阅 [`how-to-author-views.md`](../how-to/how-to-author-views.md)。

## 1. `component` 声明

Vox UI 组件使用 `component` 关键字声明。其主体包含状态、派生值、副作用以及一个用于生成渲染树的 `view:` 表达式。

```vox
component Profile(name: str, bio: str) {
    view: panel(pad=6, bg="white", shadow=true, radius="lg") {
        heading(level=2, size="xl", weight="bold") { name }
        text(color="gray.600") { bio }
    }
}
```

视图是一个单一表达式：一个包含两个子元素的 `panel` 视图调用。样式是一系列带类型的命名参数——`pad=6`、`bg="white"`、`radius="lg"`。编译器会将其解析为 Tailwind 类。

## 2. 组合组件

组件通过相互调用来组合。首字母大写且仅使用命名参数的被调用方会自动变为自闭合；添加尾随块以传入子元素。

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

## 3. 迭代与条件

尾随块可以包含 `if`/`else`、`match` 和 `.map(...)` 表达式。每个表达式都必须生成视图形状的值。

```vox
component UserList(users: list[str]) {
    view: list() {
        users.map(fn(user) {
            list_item(pad_y=2) { user }
        })
    }
}
```

条件渲染：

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

## 4. 绑定到后端逻辑

UI 事件处理程序直接调用 `mutation` 或 `server` 函数，无需手写 fetch 包装器。使用 snake_case 事件关键字参数（`on_click`、`on_change`、`on_submit`）；编译器会在生成时将其重命名为目标框架的事件语法。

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

`table` 总是会添加其自身的代理主键 `_id`，不会作为 Vox 源码暴露
字段访问（`t._id` 无法通过类型检查）。任何组件若引用某行的
标识，例如上述删除处理程序，声明了一个显式的 `Id[Task]` 字段，并非字面上
命名为 `id`（这会与自动添加的 `_id` 冲突并触发编译器
`crates/vox-compiler/src/typeck/ast_decl_lints.rs` 中的警告）。

`attr_type` 上的 `attr_` 前缀会在解析时被剥离，因此输出的 HTML 属性为 `type="checkbox"`——之所以需要这样做，是因为 `type` 是 Vox 关键字。

## 5. 路由

在 `routes { }` 块中将 URL 映射到顶层组件：

```vox
component NewsletterForm() {
    view: text() { "Subscribe" }
}

routes {
    "/" to NewsletterForm
    "/profile" to UserProfile
}
```

## 6. 类型化样式 kwargs

你不会在 `.vox` 源码中编写 Tailwind 类名字符串。样式是一系列命名参数。常见的有：

| 关键字参数 | 效果 |
|---|---|
| `pad`, `pad_x`, `pad_y` | 内边距 |
| `bg`, `color` | 背景、文本颜色（`zinc.400` 会自动用连字符转换为 `zinc-400`） |
| `radius` | 圆角半径（`xl`、`2xl`、`full`） |
| `border`, `border_color` | 边框 + 颜色 |
| `gap` | flex 间距 |
| `flex`, `shrink` | flex-1, shrink-0 |
| `case` | `upper`, `lower`, `normal` |
| `weight` | `normal`, `medium`, `semibold`, `bold` |

动态值（`if` 表达式）可直接使用：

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

如需绕过限制，请使用 `raw_class="…"` 原样插入 Tailwind 工具类。请尽量少用——`raw_class` 的内容对编译器不可见。

## 7. 为 Web 或桌面端构建

运行 `vox build` 以生成 React 19 + Axum 或 Svelte 5 runes + Tauri 2 桌面端 IPC（先运行全部 35 项 VUV v2 WebIR 检查）：

```bash
# Default React 19 + Axum full-stack build:
vox build app.vox -o dist/web

# Svelte 5 runes + Tauri 2 native desktop build:
vox build app.vox --target svelte-ts --backend rust-tauri -o dist/desktop
```

有关 `@uses(...)` Tauri 2 能力 ACL 投影、`@live` `Stream[T]` `Channel<T>` 绑定以及 30 个原语的 VUV v2 参考，请参阅[如何编写 Vox 视图](../how-to/how-to-author-views.md#capability-scoped-desktop-ipc--svelte-5-runes-projection-v114)和 [`examples/golden/svelte_tauri_workbench/workbench.vox`](../../../examples/golden/svelte_tauri_workbench/workbench.vox)。

---

**下一步**：
- [如何编写 Vox 视图（完整 VUV v2 参考与 `vox import-ui`）](../how-to/how-to-author-views.md)
- [使用 Vox Axis 桌面工作台、`oMLX` 与实时 CV 自修复](../how-to/how-to-axis-workbench.md)
- [在 macOS Metal 与 Apple Silicon `oMLX` 上训练 MENS](../how-to/how-to-train-mens-macos-metal.md)
- [VUV v2 编译时 GUI 保证 SSOT](../architecture/vuv-v2-compile-time-gui-guarantees-ssot-2026.md)
- [对话内自动 CV 飞轮路由 SSOT](../architecture/chat-auto-cv-flywheel-routing-ssot-2026.md)
- [动态 GUI 自动导览与 `BLAKE3` CV 流水线](../architecture/voxlang-dynamic-gui-autotour-cv-pipeline-2026.md)
- [第一个应用](tut-first-app.md)：将这些 UI 模式应用于协作任务列表。
- [管理知识库与自愈 OpenWiki](tut-knowledgebase-and-openwiki.mdx)：在 `openwiki:auto` 围栏内保持 UI 界面文档同步。
