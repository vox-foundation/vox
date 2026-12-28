---
title: "快速入门：从 60 秒沙盒到全栈与 Axis IDE"
description: "60 秒内运行你的第一个 .vox 程序，5 分钟内构建单文件全栈应用，15 分钟内启动 Axis Agent 工作台。"
category: "Tutorials"
status: "current"
sort_order: 1
topic: "language-grammar"
domain: "language"
authorship: "llm-assisted"
authorship_model: "claude-opus-4-6"
schema_type: "HowTo"
keywords: ["Vox installation", "getting started Vox", "AI programming language tutorial", "Rust TypeScript compiler"]
code_anchors:
  - "examples/golden/getting_started.vox"
  - "crates/vox-cli/src/main.rs"
---

# 快速入门：从 60 秒沙箱到全栈与 Axis IDE

<!-- kb:summary -->
本快速入门将通过三个实践阶段带领开发者了解 Vox：第一，在 60 秒内无需等待构建，立即在浏览器编译器演练场或沙盒化的 `vox run` 解释器中运行 `.vox`；第二，在 5 分钟内编写一个结合了 `table`、`query`、`mutation`、`server`、`component` 和 `tool` 声明的单文件全栈应用；第三，在 15 分钟内从源码构建 `vox` CLI，以运行持久化的 `workflow`/`activity` 日志并启动 Vox Axis 桌面工作台。
<!-- /kb:summary -->

选择与你当前想构建的内容相匹配的起始深度：

```vox-diagram
graph {
    direction: right
    node T1: "60 Seconds: Zero-Install Playground & vox run"
    node T2: "5 Minutes: Single-File Full-Stack App"
    node T3: "15 Minutes: Source Build, Workflows & Axis GUI"
    T1 -> T2
    T2 -> T3
}
```

---

## 1. 60 秒零安装沙箱

你**无需**编译 Rust 工作区即可试用 Vox。你可以在[交互式 `.vox` 编译器演练场](../index.mdx#try-it)中立即运行 `.vox` 程序；或者，如果 `vox` 已在你的 `PATH` 中，也可以在基于能力沙盒的解释器中直接执行任意 `.vox` 脚本（`vox run --interp`）。

创建单个文件 `hello_tasks.vox`：

```vox
table Task {
    title: str
    done:  bool
}

query count_tasks() to int {
    return len(db.Task.all())
}

tool "Mark a task complete in the database" complete_task(id: Id[Task]) to Result[str] {
    db.Task.delete(id)?
    return Ok("done")
}

mutation seed_and_complete() to Result[str] {
    let id = db.Task.insert({ title: "Run Vox in 60 seconds", done: false })?
    print("Tasks queued: " + str(count_tasks()))
    let status = complete_task(id)?
    print("Tasks remaining: " + str(count_tasks()))
    return Ok(status)
}
```

立即在解释器中运行，无需 Rust 编译步骤：

```bash
vox run --interp hello_tasks.vox
```

那 22 行发生了什么：
- **`table Task { ... }`** 定义一个带有类型化主键（`Id[Task]`）的内存或 Turso/SQLite 表。
- **`query count_tasks() to int`** 声明一个只读数据库查询。
- **`tool "..." complete_task(...) to Result[str]`** 暴露一个可由 AI 调用的模型上下文协议（MCP）工具，该工具返回 `Result[str]`（`Ok` 或 `Error`），而不是抛出隐藏的异常。

---

## 2. 5 分钟单文件全栈应用

本节只是一个概览：一个文件、几个声明，然后执行 `vox check` 和 `vox run`。任务列表的构建请参见[第一个全栈应用](tut-first-app.md)。SQL、Axum 和 React 的并排输出请参见[全栈演练](tut-fullstack-walkthrough.mdx)。

当你准备好将脚本转化为全栈 Web 应用（数据库模式 + Rust Axum HTTP 端点 + React/TypeScript UI）时，可生成项目脚手架：

```bash
vox init my-app
cd my-app
```

打开 `src/main.vox`。一个 `.vox` 文件即可声明你的数据模型、后端服务端点、响应式 UI 组件和 HTTP 路由：

```vox
table Note {
    title: str
    content: str
    created_at: str
}

server add_note(title: str, content: str) to Result[str] {
    return Ok("Added: " + title)
}

server list_notes() to Result[str] {
    return Ok("[]")
}

component App() {
    view: column(raw_class="app") {
        heading(level=1) { "My Vox App" }
        text() { "Edit src/main.vox to get started" }
    }
}

routes {
    "/" to App
}
```

### 一个 `.vox` 文件如何编译为 4 个目标

![一个 .vox 文件展开为数据库、服务器和浏览器 UI](../assets/one-file-three-layers.png)

| 声明 | 用途 | `vox build` 输出的内容 |
|---|---|---|
| `table Note { ... }` | 数据的单一事实来源 | SQLite/Turso DDL + 迁移差异 + 类型化 Rust/TS 行结构体 |
| `server add_note(...)` | 后端写入端点 | 带有 `Result[T]` 错误传播的类型化 Rust Axum 路由处理器 |
| `server list_notes()` | 后端读取端点 | 类型化的 Rust Axum 路由处理器 + 生成的 TypeScript fetch 客户端 |
| `component App()` | 响应式浏览器 UI | TypeScript / React (`.tsx`) 组件 |
| `routes { "/" to App }` | URL 路由表 | 客户端和服务端路由器绑定 |

类型检查并运行你的应用程序：

```bash
vox check src/main.vox
vox run src/main.vox
```

---

## 3. 15 分钟 Agent 运行框架、持久化工作流与 Axis GUI

> [!NOTE]
> **从源码构建 `vox`：**1.0 之前的工作区构建会从源码编译 Rust 编译器、编排器和原生运行时 crate（`rust-toolchain.toml` 固定了工作区的 Rust 通道）。有关平台前置条件，请参阅[安装 Vox](../reference/installation.md)。

### 步骤 1：安装，然后验证

按照[安装 Vox](../reference/installation.md#quick-install-from-source)从源码安装。相同的克隆和 `cargo install` 命令也见于[仓库 README](https://github.com/vox-foundation/vox#trying-it)。本教程不再重复。然后确认工具链：

```bash
vox doctor
```

### 步骤 2：添加崩溃安全的持久化工作流

与服务器在请求中途重启时会丢失状态的普通函数不同，`activity` 和 `workflow` 块会将每个步骤序号记录到 SQLite/Turso 日志中，从而使中断的运行能够确定性地重放：

```vox
activity charge_card(amount_cents: int) to Result[str] {
    if amount_cents > 50000 {
        return Error("Amount exceeds single-charge limit")
    }
    return Ok("tx_verified_9001")
}

workflow process_subscription(amount_cents: int) to str {
    let res = charge_card(amount_cents)
    match res {
        Ok(tx) => "Charged receipt: " + tx
        Error(reason) => "Declined: " + reason
    }
}
```

### 步骤 3：启动 Vox Axis 桌面工作台

启动编排器守护进程并打开 [Vox Axis 桌面工作台](../how-to/how-to-axis-workbench.md)（`vox-gui`），以检查实时 MCP 工具调用、Loquela 风险/离合姿态控制（`Alt+1..4`）、非模态多格式文档工作室（`Read | Split | Edit`）以及 3D `VRBS ROMA` 架构图谱：

```bash
cargo run -p vox-gui
```

![Vox Axis 中停靠在记忆知识库视图右侧的非模态 Doc Studio](../assets/axis/doc-reader-arcane.webp)

### 步骤 4：查询你的知识库、OpenWiki 与深度研究循环

一旦 Vox 在你的项目中（或通过 `vox repo init` 接入的任意存量 Rust、TypeScript、Python 或 Go 仓库中）运行起来，你可以搜索 3 层联邦知识库、生成 5 层自愈式 OpenWiki，或运行经引用审计的深度综合：

```bash
vox kb status
vox ci wiki-sync --polyglot --status
vox research run "How do Vox durable workflows journal activity steps?" --lane fast --json
```

## 后续步骤

每个链接只负责一项工作。请留在该页面完成这项工作。

- **[深度研究、预检与 Scientia 发布](tut-deep-research-and-scientia.mdx)** — 使用统计原型构建调查框架，引导 `+1 Wave Refinement`，界定 `Index Now` 与隔离的范围，并暂存 7 阶段 `arXiv.org` 发布包。
- **[知识库、自愈式 OpenWiki 与 Doc Studio](tut-knowledgebase-and-openwiki.mdx)** — 联合 `vox_baseline` + `~/.vox/library/` + `docs/wiki/`，生成带受保护自动围栏的 5 层 OpenWiki 中心，运行 Tier-1/Tier-2 自愈，并编写多格式文档。
- **[第一个全栈应用](tut-first-app.md)** — 补全任务列表：变更（mutation）、组件和路由。
- **[交互式全栈演练](tut-fullstack-walkthrough.mdx)** — 将一个 `.vox` 文件与其生成的 SQL、Axum 和 React 进行对比。
- **[使用 VUV 视图调用构建 UI](tut-ui-integration.md)** — 组合 `component` 树、迭代和带类型的样式关键字参数。
- **[在 Vox 中使用 React 组件](use-a-react-component-from-vox.md)** — 导入现有的 React 组件。
- **[Actor](tut-actor-basics.md)** — 持久化 Actor 与身份。
- **[持久工作流](tut-workflow-durability.md)** — 可重放的活动、定时器和崩溃恢复。第 3 节中的简短工作流并非该课程。
- **[Vox Axis 桌面工作台](../how-to/how-to-axis-workbench.md)** — Loquela 姿态控制、`@kb` 固定项、非模态文档停靠栏及面板布局。
- **已发布的适配器** — [Qwen3 0.6B](https://huggingface.co/vox-foundation/vox-mens-qwen3-0.6b)、[1.7B](https://huggingface.co/vox-foundation/vox-mens-qwen3-1.7b)、[4B](https://huggingface.co/vox-foundation/vox-mens-qwen3-4b) 以及[索引](https://huggingface.co/vox-foundation/vox-mens-index)。当 `vox-ml-cli` 启用 `mens-hf-hub` 构建时，`vox mens hub download --repo vox-foundation/vox-mens-qwen3-4b --output-dir <dir>` 会获取卡片。8B 适配器未公开。
- **[语言语法参考](../reference/ref-syntax.md)** — 类型、模式匹配和装饰器。
