---
title: "旅程：可靠的后台工作流"
description: "如何利用 Vox 原生的持久化执行摆脱脆弱的外部任务队列，提升微服务可靠性。"
category: "Getting Started"
sort_order: 2

schema_type: "HowTo"
---

# 旅程：可靠的后台工作流

## 作业队列的脆弱现实

当用户提交订单时，你的系统可能需要从信用卡扣款、预留库存并发送电子邮件。如果在预留库存和发送电子邮件之间服务器发生崩溃，会发生什么？

微服务开发者通常会求助于 Celery、Sidekiq、Temporal、AWS Step Functions 或 Kafka 等复杂的基础设施。仅仅为了确保任务可靠性，你就需要编写错综复杂的补偿逻辑、手动重试循环，并将小段代码拆分到不同的服务中。这会使你的业务逻辑碎片化。

## Vox 范式：原生持久化执行

Vox 通过普通的 `fn` 声明为你提供开箱即用的**持久化执行**——解释型运行时会自动处理日志记录。

你编写一个看起来像线性、同步代码的单个函数。在后台，Vox 会将每个 `activity` 的结果记录到持久化日志或 VoxDB 中。如果你的服务器在工作流执行中途被终止，重启后 Vox 会快速重放工作流状态，原生跳过已完成的步骤（无需重新运行），并从之前中断的确切代码行处恢复执行。

## 核心代码片段：在服务器崩溃后存活

```vox
activity charge_payment(amount: int, token: str) to Result[str] {
    if amount <= 0 {
        return Error("Invalid payment amount")
    }
    return Ok("tx_" + token)
}

activity send_email(user: str, message: str) to Result[str] {
    return Ok("sent to " + user + ": " + message)
}

workflow process_order(customer: str, amount: int, card_tok: str) to Result[str] {
    // 1. Charge via retryable activity.
    let payment = charge_payment(amount, card_tok) with { retries: 3, timeout: "30s", initial_backoff: "500ms" }

    // 2. Send email once payment succeeds.
    return match payment {
        Ok(payment_id) => send_email(customer, "Receipt for " + payment_id)
        Error(err) => Error(err)
    }
}
```

## 运行进程

1. 将该代码片段保存到你的项目中。
2. 编排器运行时需要本地状态存储来持久化工作流状态。运行：

   ```bash
   vox run server.vox
   ```

将自动启动映射到您本地存储的日志层。

## 成熟度与局限性

- **成熟度：** `spec_plus_runtime` — 持久化日志 v1 遵循契约优先原则；操作员 UX 以及每条语言关键字路径均应对照最新的 ADR 和编译器发行说明进行检查。
- **限制 ID：** [L-028](../../../contracts/journeys/limitations.v1.yaml)（完成度与骨架策略横跨多个 CI 命令，而非单一开关）。

## 深入探讨

如需进一步了解 Vox 持久化工作流的理论约束和架构布局：

- **[教程：工作流持久性](../tutorials/tut-workflow-durability.md)**：恢复机制的分步演练。
- **[说明：持久化执行](../explanation/expl-durable-execution.md)**：深入探讨 Vox 如何跟踪重放安全性并确保副作用的幂等性。
- **[持久化工作流日志契约 v1](../adr/019-durable-workflow-journal-contract-v1.md)**：规定已编译状态机的存储格式和约束条件的 ADR。
