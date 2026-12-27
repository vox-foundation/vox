---
title: "旅程：构建弹性 AI 智能体"
description: "如何使用 Vox 的原生 MCP 集成、向量记忆和类型安全，构建可靠且有状态的 AI 智能体，而无需松散脆弱的 LLM 编排层。"
category: "Getting Started"
sort_order: 1

schema_type: "HowTo"
keywords: ["build resilient AI agents", "durable agentic workflows", "LLM programming guide", "MCP agent tools"]
---

# 旅程：构建高弹性 AI 智能体

## 编排 LLM 的破碎现实

构建智能 AI Agent 通常需要将语言模型生硬地拼凑到你的应用状态中。这需要编写脆弱的 Python 脚本，或像 Langchain 这样复杂的 TypeScript 编排器。

一旦你的智能体需要可靠地执行工具、解析 JSON 工具调用响应、对失败进行重试，并维护交互的有状态记忆，基础设施复杂度便会激增。LLM 会产生参数幻觉、丢失嵌套字段，并破坏你的应用逻辑。

## Vox 范式：内置、类型安全的编排

Vox 被明确设计为一门 AI 原生编程语言。你无需外部编排库即可构建智能体，因为 Vox 原生生成模型上下文协议（MCP）工具 schema，并原生协调有状态的 LLM 查询。

在 Vox 中，生成式模型的混乱受到编译器零空值保证（`Result` 和 `Option`）的约束。你负责定义严格的边界；Vox 负责处理底层细节。

## 核心代码片段：创建 Agent 工具

通过声明一个裸 `tool`，Vox 会解析文档字符串、类型和返回值结构，将你的函数转换为可供 LLM 直接执行的 Schema。

```vox
type SearchResult =
    | Found(text: str, score: int)
    | NotFound(query: str)

tool "search_knowledge: Search the knowledge base for documents matching the query" search_knowledge(query: str, max_results: int) to SearchResult {
    if max_results <= 0 {
        return NotFound(query)
    }
    return Found("Document matching " + query, 95)
}

server get_answer(user_question: str) to Result[str] {
    let hit = search_knowledge(user_question, 5)
    return match hit {
        Found(text, _score) => Ok(text)
        NotFound(q) => Error("No documents found for: " + q)
    }
}
```

## 运行进程

1. 将上述代码片段保存到入口文件中，例如 `src/agent.vox`。
2. 编译并运行：

   ```bash
   vox build src/agent.vox
   vox run src/agent.vox
   ```

3. Vox 将启动开发服务器。端点将立即可供查询，如果以 MCP 模式运行，你的智能体工具会自动广播以供发现。

## 成熟度与局限性

- **成熟度：** `tool` 形态的示例处于 `beta` 阶段——编译器与 MCP 注册表路径仍在演进；请将代码片段视为参考指引，并不保证每个字段都与已发布的模式匹配。
- **限制 ID：** [L-001](../../../contracts/journeys/limitations.v1.yaml)（文档可能夸大部分 MCP 接口），[L-023](../../../contracts/journeys/limitations.v1.yaml)（MCP 工具注册表一致性需持续维护）。

## 深度解析

要真正横向扩展此模式，请参阅 Vox 在底层如何实现 AI 编排：

- **[操作指南：构建 AI 智能体与 MCP 工具](../how-to/how-to-ai-agents.md)**：探索更复杂的集成循环。
- **[Vox 语言的 MCP 暴露](../archive/research-2026-q1/mcp-vox-language-exposure.md)**：说明装饰器如何转换为 MCP JSON-Schema 规范的单一事实来源（SSOT）。
- **[Socrates 反幻觉协议](../adr/005-socrates-anti-hallucination-ssot.md)**：Vox 如何在格式不正确的智能体输出进入你的执行循环之前对其进行评估并拒绝。
