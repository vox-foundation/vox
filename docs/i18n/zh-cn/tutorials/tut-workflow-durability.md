---
title: "教程：工作流持久性"
description: "了解如何使用由持久化 VoxDb 日志支持的 Vox 工作流和活动，构建具有弹性且长时间运行的流程。"
category: "Tutorials"
status: "current"
sort_order: 6
topic: "durable-workflows"
domain: "runtime"
authorship: "llm-assisted"
authorship_model: "claude-opus-4-6"
schema_type: "HowTo"
---
# 教程：工作流持久性

<!-- kb:summary -->
说明如何在 Vox 中使用由 `VoxDbTracker` 支持的 `activity` 和 `workflow` 声明来构建崩溃安全、可重放的后台进程。内容涵盖持久化步骤序号、幂等活动设计、`with { ... }` 块中的重试选项、跨重启的确定性重放，以及使用 `match` 进行显式 `Result[T]` 错误传播。
<!-- /kb:summary -->

> [!NOTE]
> **截至第 6 阶段的实际情况。** 活动体运行并记录真实的
> 结果。`workflow_wait` 会以持久化的唤醒时间挂起；
> `workflow_wait_signal` 会挂起，直到信号到达。`with { }` 和
> `workflow.version` 工作。`vox build` 生成的包装器使用相同的
> 与 `vox mens workflow run` 相同的 `VoxDbTracker` 引擎。解释器处于稳定状态，适用于
> 主体优先的子集。嵌套工作流和网格 / `PopuliActivity` 是
> 不支持（显式错误）。参见
> [真正的工作流持久性](../architecture/true-workflow-durability-design-2026.md)。

学习如何使用 Vox 工作流构建具有弹性的长期运行流程。本教程将介绍 Vox 目前支持的持久化机制：解释型工作流重放、稳定的活动 ID 和幂等活动。

> [!NOTE]
> `vox mens workflow ...` 与生成的 Rust 包装器共享同一个引擎。
> 嵌套工作流调用和网格 / `PopuliActivity` 仍不在子集范围内。

## 1. 长时间运行任务的挑战

传统的异步函数在服务器重启或发生网络错误时会丢失状态。Vox 工作流通过将每个已完成活动的序号和输出持久化到 `VoxDbTracker` 中来解决这一问题。

## 2. 定义工作流

使用裸 `activity` 和 `workflow` 关键字来描述支持显式 `Result[T]` 恢复的长时间运行编排：

```vox
{{#include ../../../examples/golden/getting_started.vox:logic}}
```

或者在可重放的验证流水线中结合领域级验证：

```vox
activity verify_citation_hash(slug: str, hash_hex: str) to Result[str] {
    if len(hash_hex) < 8 {
        return Error("Digest too short for immutable journal")
    }
    return Ok("verified:" + slug + "@" + hash_hex)
}

workflow curate_research_entry(slug: str, hash_hex: str) to str {
    let outcome = verify_citation_hash(slug, hash_hex)
    match outcome {
        Ok(receipt) => "Persisted: " + receipt
        Error(reason) => "Quarantined: " + reason
    }
}
```

`with` 块为该活动提供执行选项：
- `retries`：工作流步骤失败前的尝试次数
- `timeout`：单次执行允许的最大持续时间
- `initial_backoff`：首次重试前的延迟

## 3. 工作原理

1. **步骤跟踪**：解释型运行时在 Codex 工作流跟踪表中记录活动进度。
2. **恢复**：如果使用相同的运行标识重启工作流，运行时会从日志中读取其结果，跳过已成功完成的步骤。
3. **幂等性**：活动在超时或失败时仍应可以安全重试。持久化步骤重放并不等同于通用的精确一次保证。

## 4. 工作流与任务

| 特性 | 常规任务 | Vox 工作流 |
|---------|--------------|--------------|
| 存活能力 | 重启即终止 | 解释型工作流运行时恢复步骤 |
| 重试 | 手动 `try/catch`| 支持 `with { retries }` |
| 状态 | 内存中 | 持久化步骤跟踪 |

## 5. 最佳实践

- **幂等性**：活动应具有幂等性，因为它们在失败后可能会被重试。
- **确定性**：工作流逻辑必须是确定性的。避免在工作流主体内直接使用 `rand()`；请改用活动。
- **稳定的步骤 ID**：对于预期在重启后能够安全恢复的步骤，请使用显式的 `activity_id` 值。使用 `with { id: "..." }` 设置该值。

---

**下一步**：
- [深度研究与 Scientia 发布](tut-deep-research-and-scientia.mdx) — 编排多波次研究与 `arXiv.org` 暂存流水线。
- [知识库、自愈式 OpenWiki 与 Doc Studio](tut-knowledgebase-and-openwiki.mdx) — 在整个仓库中自动化 5 层文档同步与修复。
- [语言语法](../reference/ref-syntax.md) — 探索高级工作流表达式。
- [第一个应用](tut-first-app.md) — 将工作流集成到你的任务列表中。
