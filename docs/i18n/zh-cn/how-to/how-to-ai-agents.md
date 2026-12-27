---
title: "操作指南：构建 AI 智能体与 MCP 工具"
description: "将你的 Vox 逻辑扩展为适用于 AI 助手的可复用工具，将智能体接入 Vox 的联邦知识库，并定义 MCP 能力。"
category: "How-To Guides"
status: "current"
topic: "mcp-tools"
domain: "orchestration"
authorship: "llm-assisted"
authorship_model: "claude-opus-4-6"
schema_type: "HowTo"
keywords: ["MCP tools Vox", "AI agents tutorial", "Model Context Protocol programming", "build AI agents Rust"]
---

# 操作指南：构建 AI 智能体与 MCP 工具

<!-- kb:summary -->
指导开发者使用 `tool` 关键字将带类型的 Vox 函数公开为模型上下文协议（MCP）工具，利用 `@require` 护栏构建智能体编排，通过 HTTP/MCP 验证端点，并将智能体连接到 Vox 的 3 层联邦知识库（`vox_kb_search`、`vox_kb_cite`、`vox_repo_query_text`）以及自愈式 OpenWiki 流水线。
<!-- /kb:summary -->

Vox 是一种 AI 原生语言，这意味着它无需胶水代码即可弥合高层业务逻辑与模型上下文协议 (MCP) 之间的鸿沟。只需一个关键字，任何 Vox 函数都可以成为 MCP 工具。

## 1. 创建 MCP 工具

任何 Vox 函数都可以使用 `tool` 关键字导出为 MCP 工具。

```vox
tool "Calculate the sum of two integers" sum(a: int, b: int) to int {
    return a + b
}
```

### 与其他方法的比较：
- **类型安全**：如果你的函数返回 `Result[T, E]`，Vox 会为你处理 MCP 错误响应映射。
- **零配置**：无需维护清单。`tool` 声明本身就是清单。
- **自动发现**：工具会在开发期间由 `vox-orchestrator` 自动发现。

---

## 2. 定义智能体角色

> [!NOTE]
> `agent` 声明已被标记为墓碑（已废弃）——它不在当前有效语法中。请改用普通函数定义 agent 行为，并通过 `tool`/`resource` 声明暴露能力，以供 MCP 发现。

```vox
fn assistant_greet(name: str) to str {
    return "Hello " + name + ", how can I assist you today?"
}
```

### 组合智能体行为
由于没有专用的智能体结构，类智能体函数之间的“交接”只是由 `vox-orchestrator` 编排的普通函数调用或 MCP 工具调用。

---

## 3. 工具发现与执行

要将你的工具暴露给本地 AI 助手（例如 Claude Desktop 或 Cursor）：

1. **运行 MCP 服务器**：
   ```bash
   vox run src/main.vox
   ```
2. **观察日志**：编排器将列出所有已注册的工具和资源。
3. **连接**：将生成的端点添加到你的 `claude_desktop_config.json` 中。

---

## 4. 测试你的工具

切勿猜测工具是否可用。使用 `vox ci mcp-vox-surface-parity` 对照生成的服务器验证工具注册和接口一致性。

```bash
# Test the 'search_docs' endpoint manually using standard tools
curl -X POST http://localhost:8080/api/tools/search_docs -d '{"query": "actors"}'
```

---

## 5. 安全与边界

默认情况下，`tool` 拥有与编译后的 Vox 二进制文件相同的权限。使用 `@require` 装饰器添加运行时防护：

```vox
table User {
    name: str
}

tool "Delete user data"
@require(auth.is_admin(caller))
delete_data(id: Id[User]) to Result[str] {
    db.User.delete(id)
    return Ok("deleted")
}
```

如果前置条件失败，MCP 工具会向模型返回 "Tool execution failed" 错误并附带具体的违规原因，从而防止 LLM 尝试执行未授权的操作。

---

## 6. 将智能体锚定于 Vox 的联邦知识库与 OpenWiki

已连接的 MCP 客户端会自动获得对 Vox 内置检索和仓库智能工具（`vox_kb_search`、`vox_kb_cite`、`vox_kb_get`、`vox_repo_query_text` 和 `vox_repo_status`）的访问权限，使智能体能够在编写代码前从仓库文档根目录（Vox 中为 `docs/src/`）和 `~/.vox/library/` 中拉取带行号锚点的 `#Lstart-Lend` 引用。

请参阅实操演练：
- [教程：管理知识库、自愈式 OpenWiki 与 Doc Studio](../tutorials/tut-knowledgebase-and-openwiki.mdx)
- [教程：深度研究、知识预检与 Scientia 发布](../tutorials/tut-deep-research-and-scientia.mdx)

---

**相关参考**：
- [MCP 协议 SSOT](../reference/secrets-ssot.md)
- [智能体循环蓝图](../explanation/why-vox-for-ai.md)
- [CLI 参考：vox mcp](../reference/cli.md)


