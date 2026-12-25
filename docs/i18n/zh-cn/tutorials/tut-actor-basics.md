---
title: "教程：持久化 Actor 与状态"
description: "掌握 Vox 中的有状态并发。学习定义、生成 Actor，并跨系统重启持久化其状态。"
category: "Tutorials"
status: "current"
sort_order: 4
topic: "actor-runtime"
domain: "runtime"
authorship: "llm-assisted"
authorship_model: "claude-opus-4-6"
schema_type: "HowTo"
---

# 教程：持久化 Actor 与状态

<!-- kb:summary -->
介绍 Vox 中通过隔离 Actor 实现的有状态并发，这些 Actor 由持久运行时检查点（`state_load` 和 `state_save`）提供支持。逐步讲解隔离 Actor 的消息处理程序、非阻塞异步消息传递模式、请求-响应等待，以及 `vox build` 如何将 Actor 声明降级为基于 `vox_actor_runtime` 的 `tokio::spawn` 任务和类型化的 Rust `<Actor>State` 结构体。
<!-- /kb:summary -->

在 Vox 中，**Actor** 是有状态并发的主要单元。与标准函数不同，Actor 具有**标识**和**私有状态**。本教程将逐步演示如何构建一个在系统崩溃后仍能保留状态的持久化计数器。

## 1. 定义 Actor

Actor 使用 `actor` 关键字定义。其内部状态是私有的，只能通过消息处理程序访问。

```vox
fn Counter_increment(current: int) to int {
    let count = current + 1
    print("Count is " + count)
    return count
}
```

*来源：examples/golden/ref_actors.vox*

## 2. 生成与标识

要使用 Actor，你必须**生成**它。这会返回一个 `ActorRef`，它作为发送消息的能力。

```vox
fn GlobalCounter_Increment(cur: int, amount: int) to int {
    return cur + amount
}

fn GlobalCounter_Get(cur: int) to int {
    return cur
}

fn demo_actors() to int {
    // Increment the counter by 5
    let next = GlobalCounter_Increment(0, 5)

    // Retrieve the current value
    let val = GlobalCounter_Get(next)

    return val
}
```

## 3. 生命周期：持久化实战

Vox Actor 并非仅存在于内存中。通过使用 `state_load` 和 `state_save`，你可以将 Actor 的生命周期与**持久化运行时**绑定。

1. **生成**：Actor 在运行时的邮箱注册表中创建。
2. **处理**：消息到达时，`state_load` 从本地 SQLite/Codex 存储中拉取最新值。
3. **保存**：`state_save` 可确保即使你使用 `kill -9` 终止进程，该值依然安全。
4. **重启**：当进程恢复且该 Actor 被重新生成或通过其稳定 ID 寻址时，它会精确地从上次中断的位置继续。

## 4. 模式：Actor 通信

Actor 之间可以相互通信。由于每个 Actor 都有自己的邮箱，它们会**按顺序**处理消息，但与其他 Actor **并行**运行。

```vox
fn LoggerActor_Log(msg: str) {
    print("[LOG]: " + msg)
}

fn WorkerActor_DoWork() {
    // Delegate logging to another actor
    LoggerActor_Log("Starting work...")
}
```

## 5. 幕后：Actor 如何编译

当你运行 `vox build` 时，编译器会将 Actor 声明降级为结构化的 Rust 后端代码（`crates/vox-codegen/src/codegen_rust/emit/workflow.rs`）。`emit_actor_state_structs` 会生成一个私有状态结构体（`<Actor>State`），`emit_fn_with_actor_handlers` 会生成接收 `state: &mut <Actor>State` 的处理函数。运行时协调通过 `vox_actor_runtime` 进行路由：

| Vox 语法结构 | 编译后的 Rust 等价代码 |
| :--- | :--- |
| `actor X` | `struct XState` + 接收 `&mut XState` 的处理函数 |
| `state count: int` | `XState` 中的结构体字段 |
| `spawn X()` | `tokio::spawn` + 任务邮箱注册 |
| `ref.send msg()` | `mpsc::Sender::send` / `SubscriptionManager` |
| `await ref.get()` | 通过运行时通道进行请求/响应 |
| `state_load(key)` | `Codex::get_actor_state(actor_id, key)` |
| `state_save(key, v)` | `Codex::put_actor_state(actor_id, key, v)` |

## 6. 总结清单

- [x] **隔离性**：状态从不共享；Actor 之间仅传递消息。
- [x] **持久化**：使用 `state_load`/`state_save` 维护持久状态。
- [x] **并发**：使用 `spawn` 创建独立的工作单元。
- [x] **非阻塞**：使用 `send` 进行异步通知。
- [x] **请求-响应**：使用 `await ref.handler()` 进行同步调用。

---

**下一步**：
- [工作流持久性](tut-workflow-durability.md) — 编排复杂、多步骤的长时间运行流程。
- [Actor 与工作流说明](../explanation/expl-actors-workflows.md) — 深入探讨理论。
- [深度研究与 Scientia 发表](tut-deep-research-and-scientia.mdx) — 将持久化 Actor/工作流编排应用于可验证的多波次研究。
- [管理知识库与自愈 OpenWiki](tut-knowledgebase-and-openwiki.mdx) — 在第 5 层 OpenWiki 中心中自动为 Actor/工作流流水线生成文档。
- [CLI 参考：vox run](../reference/cli.md#vox-run-file----args) — 运行基于 Actor 的应用程序。


