---
title: "故障排除常见问题"
description: "Vox CLI、MCP、LSP、仪表盘及贡献者环境问题的运维故障排查。"
category: "How-To Guides"
status: "current"
training_eligible: true

schema_type: "HowTo"
---

# 故障排除常见问题 — Vox ↔ AI 智能体集成

本页面用于运维修复。

如需产品或架构方面的解答，请查阅主 [Vox FAQ](../explanation/faq.md)。

## 常见问题与修复

---

### `vox-orchestrator-mcp` 连接超时
**原因**：`vox-orchestrator-mcp` 二进制文件缺失或不在预期路径中。AI Agent 会从 `vox-agent.json` 读取该二进制文件路径。

**修复**：
```bash
# Build the binary
cargo build -p vox-mcp

# Check it exists
ls target/debug/vox-mcp*

# Re-run doctor
vox doctor
```

如果你使用的是发布构建，请确保 `vox-agent.json` 指向 `target/release/vox-mcp`。

---

### `vox-lsp` 无法启动或 LSP 崩溃
**原因**：LSP 二进制文件尚未构建，或在启动时因项目无效而触发 panic。

**修复**：
```bash
# Build the LSP binary
cargo build -p vox-lsp

# Run it manually to see errors
target/debug/vox-lsp --stdio 2>&1 | head -20
```

如果 `target/debug/vox-lsp.stderr.log` 存在，请检查该文件。

---

### `vox gui` 端口冲突
**原因**：端口 `8080`（默认）已被占用。

**修复**：
```bash
# Check what's using the port
netstat -ano | findstr :8080

# Kill the process by PID (Windows)
taskkill /PID <PID> /F

# Or launch on a different port
VOX_GUI_PORT=8090 vox gui
```

---

### Shell 补全无法工作
**修复**：为你的 shell 生成并加载补全脚本：

```bash
# Bash
vox completions bash > ~/.local/share/bash-completion/completions/vox

# Zsh
vox completions zsh > ~/.zfunc/_vox

# PowerShell
vox completions powershell >> $PROFILE
```

---

### `vox_map_agent_session` 失败
**原因**：会话 ID 已被映射，或智能体不存在。

**修复**：检查编排器运行时中当前的会话到智能体映射，或重启 MCP 服务器：`vox mcp`。

---

### 更新后的工作区编译错误
**原因**：Vox AST 或 HIR 结构体新增了一个必需字段（例如 `filter_fields`）。

**修复**：运行 `cargo check --workspace` 并查看具体的 `E0063` 缺失字段错误。这些是对 Vox 类型系统的结构性变更，需要在构造位置添加新字段。

---

### Agent 限定到了错误的文件
**原因**：`.vox/agents/<agent>.md` 中的 `scope:` 行与已编辑文件的路径不匹配。

**修复**：更新 `.vox/agents/<agent>.md` 以更新该代理的 `scope:` 字段。

---

### GUI 未显示任何代理
**原因**：编排器没有活跃的智能体。仅在提交任务时才会生成智能体。

**修复**：通过 AI 会话提交任务以生成智能体，然后重新加载 GUI。
---

## 编译器诊断与错误码

Vox 编译器提供结构化诊断代码，帮助你（以及 AI 智能体）快速修复代码。

### `E0001`：参数数量不匹配
**消息**：`Argument count mismatch: expected X arguments, found Y`
**原因**：调用函数时传入的参数数量错误。
**修复**：匹配函数签名。如果需要可选参数，请使用 `Option[T]`。

### `E0002`：元组大小不匹配
**消息**：`Tuple size mismatch: expected X, found Y`
**原因**：尝试解构或赋值长度不同的元组。

### `E0003`：函数参数数量不匹配
**消息**：`Function arity mismatch: expected X, found Y`
**原因**：在高阶函数传递期间，回调签名与预期的参数数量不匹配时发生。

### `E0063`：缺少记录字段
**消息**：`Missing record fields: [field_name]`
**原因**：你在实例化结构体或表时未提供所有必需的非 Option 字段。
**修复**：提供缺失的字段，或更新类型定义以使用 `Option[T]`。

### `E0101`: 不可变赋值
**消息**：`Cannot assign to immutable variable X`
**原因**：尝试修改未使用 `mut` 声明的变量。
**修复**：将 `let x = ...` 改为 `let mut x = ...`。

### `E0404`：模块搜索失败
**消息**：`Failed to resolve module X`
**原因**：导入的文件或 crate 不在搜索路径中。
**修复**：检查你的 `import` 路径，并确保该依赖位于你的项目中或已列在 `vox.lock` 中。

---

## 进一步操作
- [Vox 常见问题](../explanation/faq.md) — 架构与概念问答。
- [`vox doctor`](../reference/cli.md#vox-doctor) — 自动执行环境验证。
- [贡献者中心](../contributors/contributor-hub.md) — 如果你发现了编译器 bug。


