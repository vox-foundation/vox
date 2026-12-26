---
title: "生态系统与工具"
description: "vox CLI 编译器、打包工具、包管理器、测试运行器和 LSP 工具工作流概览。"
category: "How-To Guides"
training_eligible: true

schema_type: "HowTo"
---
# 生态系统与工具链

> **注意：** 本页描述的是**预期**的开发者体验。**`crates/vox-cli`** 二进制文件目前实现了命令的**子集**（`build`、`check`、`test`、`run`、`bundle`；`fmt` / `install` 在接入完成前会失败；`lsp`）。当前权威标志：**[`ref-cli.md`](../reference/cli.md)**。

Vox 自带完整的开发工具链：编译器、打包器、测试运行器、格式化工具、包管理器以及语言服务器——统一汇聚到作为主要入口的 **`vox`** CLI。

---

## CLI 命令

### `vox build`

将 `.vox` 文件编译为 Rust 和 TypeScript：

```bash
# Basic build
vox build app.vox -o dist
```

监视模式及其他标志可能会在后续加入；请使用 `vox build --help` 和 [`ref-cli.md`](../reference/cli.md) 查看该二进制文件**当前**公开的内容。

**典型输出布局（最简 CLI）**——文件名因程序而异；Rust 输出位于 `target/generated/` 下：
```text
dist/
├── backend/      # Generated Rust (Axum server)
│   ├── src/
│   │   └── main.rs
│   └── Cargo.toml
└── frontend/     # Generated TypeScript (React)
    ├── src/
    │   └── App.tsx
    └── package.json
```

### `vox bundle`

发布包含前端 + 后端 + SQLite 的单个静态链接二进制文件：

```bash
# Release build targeting Linux
vox bundle app.vox --release --target x86_64-unknown-linux-musl

# Debug build (default)
vox bundle app.vox
```

### `vox test`

运行 `@test` 装饰的函数：

```bash
vox test tests.vox
```

这会将测试函数编译为 Rust `#[test]` 块，并使用 `cargo test` 运行它们。

### `vox fmt`

**当前为最小化二进制文件：** `vox fmt` **会报错退出**，直到 `vox-fmt` 匹配当前 AST。格式化工作位于 `vox-fmt` crate 中。

```bash
vox fmt app.vox
```

参见 [`ref-cli.md`](../reference/cli.md)。

### `vox lsp`

启动语言服务器协议服务器：

```bash
vox lsp
```

详情请参阅下方的[语言服务器](#language-server-lsp)。

### 包管理（`vox add` / `vox sync` / `vox pm`）

**`vox install` 已移除**（无 CLI 子命令）。请根据 [`reference/cli.md`](../reference/cli.md) 使用 **`vox add`**、**`vox lock`**、**`vox sync`** 和 **`vox pm`**；完整映射参见 [`pm-migration-2026.md`](../reference/pm-migration-2026.md)。

### `vox vendor`

离线依赖树：使用 **`vox pm vendor`**。请先通过 **`vox sync`** 填充 `.vox_modules/dl/`。

---

## 语言服务器 (LSP)

`vox-lsp` crate 通过[语言服务器协议](https://microsoft.github.io/language-server-protocol/)提供 IDE 支持。

### 当前功能

| 功能 | 状态 |
|---------|--------|
| 语法错误诊断 | ✅ 已实现 |
| 类型错误诊断 | ✅ 已实现 |
| 转到定义 | 🔜 计划中 |
| 补全 | 🔜 计划中 |
| 悬停信息 | 🔜 计划中 |

### 设置

1. 构建 LSP 服务器：
   ```bash
   cargo build --release -p vox-lsp
   ```

2. 配置你的编辑器：

**VS Code**（使用 `vox-vscode` 扩展或手动配置）：
   ```json
   "vox.lsp.serverPath": "/path/to/target/release/vox-lsp"
   ```

LSP 服务器集成了完整的编译器管线——当你保存文件时，它会重新运行词法分析器、语法分析器和类型检查器，以提供实时诊断。

---

## 包管理器 (`vox-package`)

Vox 包管理器使用以 libSQL/Turso 为后端的**内容寻址存储（CAS）**。

### 工作原理

```text
store(data) → SHA3-256 hash
get(hash)   → data
```

所有产物均按其内容哈希存储：
- **确定性** — 相同的内容始终生成相同的哈希值
- **去重** — 相同的产物共享同一份存储副本
- **完整性** — 内容可随时根据其哈希值进行验证

### 数据库后端

| 模式 | 使用场景 |
|------|----------|
| 远程（Turso） | 生产环境——云托管数据库 |
| 本地 SQLite | 开发 — 本地文件存储 |
| 内存 | 测试 — 临时数据库 |
| 嵌入式副本 | 混合 — 本地缓存与云端同步 |

### 语义代码搜索

包管理器包含一个 **de Bruijn 索引**规范化器，可从 AST 节点中剥离标识符名称，并将绑定变量替换为位置索引。这样一来，无论命名有何差异，都能检测出语义相同的代码。

```text
bind_name(namespace, name, hash)    # Map a name to content
lookup_name(namespace, name) → hash # Resolve a name to content
search_code_snippets(query, limit)  # Vector-similarity search
```

### 智能体记忆

该存储还为 AI 驱动的功能管理智能体记忆：

```text
recall_async(agent, type, limit, min_importance)  # Query with relevance filtering
```

---

## 安装

规范页面：[安装 Vox](../reference/installation.md)。

### 从源码（目前可用）

前置条件：Rust **1.98.1**（`rust-toolchain.toml`）、Node.js >= 18、C 编译器（gcc/clang/MSVC）。

```bash
cargo install --locked --path crates/vox-cli
```

### 计划中：voxup

rustup 风格的单行命令**尚未发布**。在 [安装 Vox](../reference/installation.md) 将该渠道标记为可用之前，请勿将 `https://voxlang.org/voxup` 通过管道传递给 shell。在检出目录中，这些脚本**不接受任何参数**：

```bash
sh scripts/install.sh        # Linux / macOS
.\scripts\install.ps1        # Windows (PowerShell)
```

> **注意：** `vox bundle` 和 `vox run`（前端脚手架）在运行时需要 Node.js 和 npm。请将 `.env.example` 复制为 `.env` 以配置可选的 API 密钥。

---

## 开发

### 构建

```bash
cargo build --workspace
```

### 测试

```bash
cargo test --workspace
```

### Lint 检查

```bash
cargo fmt --all -- --check    # Format check
cargo clippy --workspace      # Lint check
```

---

## 后续步骤

- [语言指南](../reference/ref-syntax.md) — 完整语法与特性参考
- [编译器架构](../explanation/expl-architecture.md) — 流水线内部机制
- [Actor 与工作流](../explanation/expl-actors-workflows.md) — 并发与持久化执行
- [示例](examples-corpus.md) — 带注释的示例程序

