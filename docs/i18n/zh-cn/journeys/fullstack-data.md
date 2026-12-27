---
title: "旅程：单文件全栈数据"
description: "如何在 Vox 中无需编写独立的 API 层即可发布数据库模型和 UI 组件。"
category: "Getting Started"
sort_order: 3

schema_type: "HowTo"
---

# 旅程：单文件全栈数据

## 现代 Web 开发的重复税

在大多数现代应用中，要构建一个简单的“待办事项列表”或显示一条数据库记录，你必须在三个不同的层级中重复定义数据结构：

1. **数据库**：SQL 迁移或 Prisma 模式（`table tasks...`）。
2. **后端 ORM**：桥接数据库与逻辑的结构逻辑（例如 Rust 结构体）。
3. **API 层**：用于将结构体序列化为 JSON 的 Express/Axum HTTP 端点。
4. **前端**：与查询输出相对应的 TypeScript `interface Task { id: string, title: string }`。

当单个字段发生变化时，这会带来极大的摩擦，破坏 API，并迫使开发者为了最微小的数据调整在五个文件之间来回跳转。

## Vox 范式：无 API 层

Vox 让你能够通过单一事实来源声明这一切。一个 `table` 定义会编译为正确的 Rust 结构体和 SQLite 绑定。一个 `server`/`query`/`mutation` 函数会创建一个 Axum 处理程序*以及*匹配的 TypeScript 序列化客户端（`vox-client.ts`）。随后，`component` 声明会直接调用该服务端函数，就像它是 React 客户端原生的函数一样。

你可以避免编写样板代码。在编译时，状态同步和类型检查会在整个垂直技术栈中安全进行。

## 核心代码片段：垂直切片

以下是一个完整、可运行的 React 前端和 Rust 后端，均位于单个 `.vox` 文件中。

```vox
// 1. DDL & Struct defined once entirely.
table Task {
    title: str
    done: bool
    owner: str
}

// 2. Server query and mutation automatically generated. Typed args enforce contract.
query list_tasks() to int {
    return len(db.Task.all())
}

mutation create_task(title: str, owner: str) to Result[str] {
    db.Task.insert({ title: title, done: false, owner: owner })?
    return Ok("created")
}

// 3. UI logic emitted as a plain React component (TSX) for the external frontend.
component TaskList() {
    state count: int = 0
    view: column(gap=2) {
        text() { "Tasks" }
    }
}

// Server Side Routing mapped directly to the UI elements.
routes {
    "/" to TaskList
}
```

## 运行进程

1. 将代码放入 `src/main.vox`。
2. 初始化并运行：

   ```bash
   vox build src/main.vox -o dist
   vox run src/main.vox
   ```

3. Vox 会立即将 `Task` 类型编译为 Rust 结构体，通过 Codex 自动创建 SQLite 表，启动 Axum 服务器，并编译 React 打包产物。

## 成熟度与局限性

- **成熟度：** `beta` — Web 技术栈和 Codex 绑定正处于活跃开发阶段；请对照所用编译器版本的黄金示例进行验证。
- **限制 ID：** [L-021](../../../contracts/journeys/limitations.v1.yaml)（如果环境变量路径设置错误，工作区本地存储与规范 Codex 存储可能会出现分歧）。

## 深入探讨

要检查编译器如何透明地处理这一点：

- **[编译器架构详情](../explanation/expl-architecture.md)**
- **[ADR 010 — TanStack 作为 Vox Web 主干](../adr/010-tanstack-web-spine.md)**：为何 Vox 生成的 React 组件在底层使用 TanStack Query，从而无需加载界面即可保持响应式状态。
- **[外部前端互操作计划 2026](../architecture/external-frontend-interop-plan-2026.md)**：外部 React 应用如何导入 Vox 输出的组件，并通过生成的 `vox-client.ts` 调用 Vox 端点。
- **[说明：Vox Web 架构与 TypeScript 互操作](../reference/vox-web-stack.md)**：阐述 Vox AST 与 `.tsx` 文件生成之间编译边界的单一事实来源（SSOT）。
