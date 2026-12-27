---
title: "如何编写 Vox 视图（VUV）"
description: "在 Vox 中使用视图调用（VUV）创作语法编写 UI 的实用指南。涵盖原语、类型化样式关键字参数、条件分支、组件及逃生舱。"
category: "How-To Guides"
status: "current"
training_eligible: true
training_rationale: "Canonical authoring guide for VUV — what MENS should learn to emit."
---

# 如何编写 Vox 视图（VUV）

Vox UI 通过**普通函数调用**构建。没有 JSX，没有类名字符串，也没有独立的样式 DSL——视图的每一部分都是带类型的 Vox 表达式。

本指南是 [`gui-authoring-syntax-2026.md`](../architecture/gui-authoring-syntax-2026.md) 的配套实践指南，后者阐述了设计原理。

## 三条规则

1. **视图即表达式。**通过函数调用构建。在 `component` 内部、顶层 `let` 中以及从函数返回时，语法相同。
2. **尾随的 `{ … }` 块是该调用的子节点。** 块中每个位于语句位置的表达式都是一个子节点。
3. **样式是类型化的具名参数**，而不是类字符串。编译器会输出 Tailwind/CSS。

## 你的第一个视图

```vox
component Greeting(name: str) {
    view: column(pad=4, gap=2) {
        text(size="lg", weight="bold") { "Hello, " }
        text() { name }
    }
}
```

发生了什么：

- `column(pad=4, gap=2)` 是一个原语。它会降级为 `<div class="flex flex-col p-4 gap-2">`。
- `{ … }` 块内的子元素：两个 `text` 元素。
- `text(size="lg", weight="bold")` 会将 `text-lg font-bold` 添加到输出的类列表中。
- `name`（裸标识符）是一个子节点——参数的运行时值。

## 自闭合形式

没有子元素的视图调用不需要空块。三种触发形式都是自闭合元素的语法糖：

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

## 原语集

这些会被 lowering 层识别为 UI 原语。它们会输出一个固定的 HTML 标签和基础 Tailwind 类列表，然后接受你传入的带类型 kwargs。

| 原语 | HTML | 说明 |
|---|---|---|
| `stack`, `column` | `<div>` | flex, flex-col |
| `row` | `<div>` | flex, flex-row |
| `wrap` | `<div>` | flex, flex-wrap |
| `text` | `<p>` | 接受 `size`、`weight` |
| `heading` | `<h1>`–`<h6>` | 接受 `level`（1–6）、`size`、`weight` |
| `link` | `<a>` | 悬停显示下划线样式 |
| `image` | `<img>` | `src` 和 `alt` 作为 HTML 属性透传 |
| `button` | `<button>` | 接受 `variant: "default"|"outline"|"ghost"|"destructive"`、`size: "sm"|"lg"|"icon"` |
| `panel`, `card` | `<div>` | 接受 `surface` 用于令牌对 |
| `list`, `list_item` | `<ul>` / `<li>` | |
| `route_outlet` | `<div>` | |
| `overlay`, `toast`, `drawer`, `modal` | `<div>` | 接受 `position`、`z` |

对于不在基元集合中的任何内容（例如 `input`、`select`、`textarea` 等原始 HTML 元素），小写 + 命名参数规则将生效，该标签会原样透传。

## 通用样式 kwargs

任何原语都接受这些 kwargs。值通过类型化表解析为 Tailwind 类；同一轴上与原语默认值的冲突会自动抑制。

| 关键字参数 | Tailwind |
|---|---|
| `pad`, `pad_x`, `pad_y`, `pad_t`, `pad_b`, `pad_l`, `pad_r` | `p-N`, `px-N`, … |
| `mb`, `mt`, `ml`, `mr`, `mx`, `my` | `mb-N`, … |
| `w`, `h`, `min_w`, `min_h`, `max_w`, `max_h` | `w-N`, `max-w-N`, … |
| `bg`, `color` | `bg-…`, `text-…`（像 `zinc.400` 这样令牌形式的值会自动转为连字符形式 `zinc-400`） |
| `border`, `border_x`/`y`/`t`/`b`/`l`/`r`, `border_color` | `border`, `border-x-N`, `border-{color}` |
| `radius`, `radius_t`/`b`/`l`/`r`/`tl`/`tr`/`bl`/`br` | `rounded`, `rounded-tl-N`, … |
| `overflow`, `overflow_x`, `overflow_y` | `overflow-…` |
| `flex`, `shrink`, `grow` | `flex-1`, `shrink-0`, … |
| `justify`, `items`, `gap`, `gap_x`, `gap_y` | `justify-X`, `items-X`, `gap-N` |
| `tracking`, `leading`, `case`, `italic`, `font_family` | `tracking-X`, `leading-X`, `uppercase`/`lowercase`, `italic`/`not-italic`, `font-mono`/`sans`/`serif` |
| `position`, `inset`, `top`, `bottom`, `left`, `right` | `absolute`/`relative`/`fixed`, `top-N`, … |
| `shadow`, `opacity` | `shadow`, `shadow-md`, `opacity-50` |
| `raw_class` | （逃生通道——值原样透传） |

## 动态值

样式关键字参数可以接受 `if`/`else` 表达式。编译器会将其降级为 `className` 中的运行时三元表达式：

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

降级为（实际上）：

```text
<div className={[
    (role === "user" ? "bg-amber-700/20" : "bg-zinc-800"),
    (role === "user" ? "rounded-br-sm" : "rounded-br-2xl"),
    /* primitive base classes */
].filter(Boolean).join(" ")}>
    <p>{role}</p>
</div>
```

带类型的关键字参数上的其他表达式形式（函数调用、复杂计算）会回退到透传——请修正源代码，使该值为字面量或 `if`/`else`。

## 事件处理器

事件 kwargs 使用 snake_case。编译器在输出时将其重命名为 React 风格的 camelCase：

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

支持的事件：`on_click`、`on_change`、`on_input`、`on_submit`、`on_keydown`、`on_keyup`、`on_mouseenter`、`on_mouseleave`。可在 [`crates/vox-codegen-ts/src/hir_emit/compat.rs`](../../../crates/vox-codegen-ts/src/hir_emit/compat.rs) 中添加更多事件。

## 保留关键字属性名

名称与 Vox 关键字（`type`、`for` 等）冲突的 HTML 属性使用 `attr_` 前缀：

```vox
component KeywordAttrs() {
    state done: bool = false
    view: row(gap=2) {
        input(attr_type="checkbox", bind=done)
        label(attr_for="email") { "Email" }
    }
}
```

解析器会去除 `attr_`，因此输出的 HTML 使用裸属性名。

## 子项

尾随块中的每个语句位置表达式都是一个子节点。表达式可以是：

- **字符串字面量** — `"Hello"`。
- **裸标识符 / 字段访问** — `name`, `t.title`。
- **其他视图调用**——嵌套。
- **返回视图的 `if`/`else` 表达式**——分支必须具有视图形状。
- **返回视图的 `match` 表达式** —— 每个分支都是一个视图。
- **`tasks.map(fn(t) { … })`** — 列表推导式。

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

## 调用 React 组件

首字母大写的被调用者 + 仅具名参数是 JSX 自闭合标签的语法糖。要调用现有的 React 组件，直接调用即可：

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

## 逃生舱

当类型化 kwargs 无法满足你的需求时：

- **`raw_class="…"`** — 原样传入的 Tailwind 工具类。请尽量少用；`raw_class` 中的所有内容对编译器均不可见。
- **未知 kwargs**——作为原始 HTML 属性透传（在 kwarg-to-className 解析未找到结果后）。

## 不支持的内容

- 尖括号 JSX（`<row>...</row>`）——已退役。表达式位置中的 `<` 是解析错误。
- 以类名字符串作为样式原语——已替换为类型化 kwargs。
- 视图调用中的位置参数——视图调用在设计上仅接受关键字参数。
- 名称为 Vox 关键字且*不带* `attr_` 前缀的 HTML 属性。

## 常见模式

### 条件渲染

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

### 活动标签页样式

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

### 表面（前景/背景配对）

```vox
component SurfacePanel(mine: bool, content: str) {
    view: panel(surface=if mine { "chat.user" } else { "chat.assistant" }) {
        text() { content }
    }
}
```

`surface` 关键字参数从令牌注册表中拉取已注册的前景色/背景色对；VUV v2 验证器会在编译时检查全部 4 个主题配置（`arcane`、`glacier`、`slate`、`high-contrast`）的 WCAG 对比度。

## VUV v2 30 原语词汇表与编译时保证（`v11.0`）

除了核心布局原语（`column`、`row`、`wrap`、`panel`、`card`、`button`、`text`、`heading`、`list`、`list_item`）外，VUV v2 还提供语义化的工作台（studio）、界面框架（chrome）、浮层（overlay）和数据可视化（data-viz）原语，并在 React 19（`Target::TypeScript`）、Svelte 5（`Target::SvelteTs`）和 React Native（`vox-rn-codegen`）中以完全一致的方式强制执行：

- **工作区与界面框架：** `app_shell`, `dock_shell`, `surface_header`, `bento_grid`, `bento_card`, `toolbar`, `scroll_col`, `terminal_well`, `empty_state`, `skeleton`
- **控件与浮层：** `switch`、`select`、`tabs`、`tab`、`dropdown_menu`、`tooltip`、`modal`、`drawer`、`toast`、`overlay`、`badge`、`icon`
- **遥测与数据可视化：** `stat_kpi`、`rotary_knob`、`sparkline`、`area_chart`（需要 `fill_parent=true` 响应式尺寸）

每个 `.vox` UI 模块在输出 `.tsx` 或 `.svelte` 之前都会运行五个阻塞式编译时 WebIR pass：
1. **4 主题调色板矩阵与数字色相门禁（`validate_palette`）：** 拦截原始数字 Tailwind 色相（`sky.*`、`violet.*`）、`arcane`/`glacier`/`slate`/`high-contrast` 中的低对比度组合，以及 `terminal_well` 之外的 ANSI 颜色。
2. **图层与 Portal 规范（`validate_layer`、`validate_overlay`）：** 拒绝重复的叠加层 `z` 层级、位置冲突，以及嵌入窗格内嵌套的 `surface_header`。
3. **内在盒布局与触控目标（`validate_layout`）：** 拒绝溢出 `900×600` 桌面端或 `375×812` 移动端（`safe_area="true"`）的不换行的行、缺少 `collapse_priority` 的工具栏，以及 `< 44px` 的交互式触控目标。
4. **控件完备性与类型化 IPC（`validate_totality`）：** 拒绝缺少处理程序/绑定的纸面 `button`/`input`/`switch` 元素、空的 `{}` 处理程序、未类型化的 `invoke("...")` 字符串以及无界的 `skeleton` 占位符。
5. **排版与符号学（`validate_typography`）：** 拒绝象形表情符号（请使用 `icon(name="...")`）、原始反引号/`[TODO]` 标签、`> 2` 种字体族、小于 `11px` 的文本以及 `< 5px` 的未倒角交互边角。

## 基于能力作用域的桌面 IPC 与 Svelte 5 Runes 投影 (`v11.4`)

单个 VUV v2 `.vox` 模块可编译为 **React 19 + Axum**（`vox build app.vox -o dist/web`）或 **Svelte 5 runes + Tauri 2 原生桌面 IPC**（`vox build app.vox --target=svelte-ts --backend=rust-tauri -o dist/desktop`）。服务端/存储辅助函数上的静态 `@uses(...)` 声明会直接投影为最小权限的 Tauri 2 `capabilities/default.json` ACL（`vox-tauri-codegen`），而 `state`、`derived`、`@live` `Stream[T]` 查询和 `mutation(invalidates: [...])` 则会降级为 Svelte 5 的 `$state`、`$derived`、`$props` 以及类型化的 Tauri `Channel<T>` 绑定（`vox-codegen-svelte`）：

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

## 类型化 `extern component` 桥接与 `vox import-ui`

使用 `extern component`（单行参数签名，零 `any`）桥接现有的 React 或 Svelte 5 组件，并获得完整的 prop 类型检查：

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

要将外部 `.tsx`、`.svelte` 或 `.html` 文件提升为 VUV v2 `.vox`（遇到 VUV v2 错误时，`--check` 会干净地失败，不会写入损坏的文件），或从 `.d.ts`/`.tsx`/`.svelte` 文件中提取严格的 `extern component` 声明：

```bash
vox import-ui path/to/Widget.tsx --out path/to/Widget.vox --check
vox import-types path/to/RomanSurfaceHeader.tsx --out path/to/header.vox
vox build app.vox --target=svelte-ts --backend=rust-tauri -o dist/workbench
```

## 延伸阅读

- [教程：使用 VUV 视图调用构建 UI](../tutorials/tut-ui-integration.md)
- [使用 Vox Axis 桌面工作台与 Loquela 控件](how-to-axis-workbench.md)
- [在 macOS Metal 与 Apple Silicon oMLX 上训练 MENS](how-to-train-mens-macos-metal.md)
- [VUV v2 编译时 GUI 保证 SSOT](../architecture/vuv-v2-compile-time-gui-guarantees-ssot-2026.md)
- [对话内自动 CV 飞轮路由 SSOT](../architecture/chat-auto-cv-flywheel-routing-ssot-2026.md)
- [动态 GUI 自动导览与 BLAKE3 CV 流水线](../architecture/voxlang-dynamic-gui-autotour-cv-pipeline-2026.md)
- [Svelte 5 + Tauri 2 全栈代码生成研究](../architecture/svelte5-tauri2-fullstack-codegen-research-2026.md)
- [GUI 编写语法 2026（设计原理）](../architecture/gui-authoring-syntax-2026.md)
- [令牌注册表与对比度验证](../reference/token-system.md)
