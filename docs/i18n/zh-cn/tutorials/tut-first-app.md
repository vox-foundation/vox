---
title: "教程：构建协作任务列表"
description: "使用 Vox 端到端构建全栈任务应用：涵盖 schema 表、查询、变更、响应式组件、路由与实时执行。"
category: "Tutorials"
status: "current"
sort_order: 2
topic: "code-generation"
domain: "language"
authorship: "llm-assisted"
authorship_model: "claude-opus-4-6"
schema_type: "HowTo"
---
# 教程：构建协作任务列表

<!-- kb:summary -->
在单个 `.vox` 模块中构建持久化任务列表应用的全栈分步教程。内容涵盖使用 `vox init` 初始化工作区、声明基于 SQL 的 `table Task` 模式、添加带有 `Result[str]` 错误传播的 `query` 和 `mutation` 端点、构建带有路由绑定的响应式 UI `component`，以及运行 `vox check`、`vox build` 和 `vox run`。
<!-- /kb:summary -->

学习如何在单个 `.vox` 文件中构建全栈任务列表：包括 `table`、`query`、`mutation`、`component` 和路由。

在[入门指南 §2](tut-getting-started.md)的草图之后，从这里开始。并排对照的编译器输出见[全栈演练](tut-fullstack-walkthrough.mdx)。安装步骤位于[安装 Vox](../reference/installation.md)。

![两台笔记本电脑通过服务器和数据库共享同一个任务列表](../assets/collaborative-task-list.png)

## 1. 项目初始化

创建一个新目录并初始化 Vox 应用：

```bash
mkdir vox-task-list
cd vox-task-list
vox init
```

## 2. 定义数据模型

打开 `src/main.vox`。我们先来定义什么是“Task”。使用 `table` 关键字，我们可以创建一个持久化数据库表。

```vox
table Task {
    title: str
    done: bool
}
```

## 3. 实现服务端逻辑

接下来，我们添加 `mutation` 和 `query` 函数来与数据库交互。

```vox
query get_tasks() to int {
    return len(db.Task.all())
}

mutation create_task(title: str) to Result[str] {
    db.Task.insert({ title: title, done: false })?
    return Ok("created")
}
```

## 4. 构建 UI

现在，我们将使用 `component` 声明来创建前端。Vox 组件使用类似 JSX 的语法，并编译为供外部前端使用的普通 React/TSX 组件。

```vox
component TaskList() {
    view: text() { "Hello Vox" }
}
```

## 5. 将其串联起来

最后，我们将一条路由映射到我们的 `TaskList` 组件。

```vox
routes {
    "/" to TaskList
}
```

## 6. 构建与运行

编译你的应用并启动开发服务器：

```bash
vox check src/main.vox
vox build src/main.vox
vox run src/main.vox
```

访问 `http://localhost:3000`，查看你的协作任务列表的运行效果！

---

**后续步骤**：
- [交互式全栈演练](tut-fullstack-walkthrough.mdx) — 并排查看生成的 SQL、Axum 和 React TSX 输出。
- [检查点清单](tut-first-vox-app-checkpoints.md) — 验证你的最小编译和运行流水线。
- [Actor 基础](tut-actor-basics.md) — 通过共享状态添加实时协作。
- [持久化工作流](tut-workflow-durability.md) — 自动化任务提醒。
- [管理知识库与自愈式 OpenWiki](tut-knowledgebase-and-openwiki.mdx) — 根据您的 schema 和路由自动生成 5 层 OpenWiki 中心。
- [深度研究与 Scientia 发布](tut-deep-research-and-scientia.mdx) — 将实证基准测试接入从研究到发布的飞轮。
