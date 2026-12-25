---
title: "模型路由与提供商级联"
description: "在 CLI、MCP 和 vox-orchestrator-d 中配置 Vox 的动态 OpenRouter 目录、BYOK 配额以及模型无关的提供商级联。"
category: "How-To Guides"
training_eligible: true

schema_type: "HowTo"
---

<!-- markdownlint-disable MD025 -->

# 模型路由与提供商级联

Vox 使用**动态 OpenRouter 目录**作为主要云端模型来源，在已发布接口中通过仓库内辅助工具（例如启用 `--features codex` 时的 `vox doctor`）强制执行**提供方策略**，并通过 **MCP / `vox-orchestrator-d`** 实现完整的多智能体路由。**`vox-orchestrator`** crate 是路由的单一事实来源（SSOT），同时提供 MCP 所使用的库以及 **`vox-orchestrator-d`** 守护进程二进制文件（参见 [`crates/vox-orchestrator/Cargo.toml`](../../../crates/vox-orchestrator/Cargo.toml)）。

在已接入的情况下，使用统计和 BYOK 风格的限制会持久化到 **Codex**（通过 `vox-package` / `vox-db` 使用 Turso）；旧版文档可能会将同一存储平面称为 `vox-arca`。

有关完整的运行时架构和运维上线细节，另请阅读：

- `crates/vox-cli/src/dei_daemon.rs` — 编排器守护进程使用的稳定 RPC **方法 ID** SSOT（文件名保留历史 `dei_` 前缀；守护进程二进制文件为 `vox-orchestrator-d`）
- `crates/vox-actor-runtime/src/model_resolution.rs` — 已发布运行时中兼容 OpenAI 的聊天路由解析
- `crates/vox-orchestrator/src/runtime.rs` — 实时库中的智能体集群、分发与路由元数据

## 动态目录

CLI / MCP 路径的目录刷新与规范化由 **`vox-orchestrator-d` 守护进程 + MCP 栈** 与 `vox-actor-runtime` / `vox_config` 推理辅助组件共同负责。从概念上讲，该流水线如下：

1. 从 `https://openrouter.ai/api/v1/models` **获取**模型（公开获取；API 密钥可选，但建议提供以确保一致的提供商策略行为）
2. 在消费端将每个条目**规范化**为能力元数据（视觉、成本、优势）
3. **缓存**，位于 `~/.vox/cache/` 下（如适用）
4. **回退**到缓存，然后在已实现处回退到静态允许列表

```text
API (if key) → Cache (if fresh) → Static fallback
```

## 提供商级联

```text
┌─────────────────────────────────────────────────┐
│              Model Selection (catalog-driven)     │
├─────────────────────────────────────────────────┤
│  Layer 1: Google AI Studio (direct)             │
│  └── google/gemini-* from catalog (auto-selected)│
│                                                  │
│  Layer 2: OpenRouter (requires free API key)     │
│  └── :free models from catalog (Devstral, Qwen…)  │
│                                                  │
│  Layer 3: OpenRouter Paid (premium)              │
│  └── SOTA models from catalog                   │
│                                                  │
│  Layer 0: Ollama (always available, zero-auth)   │
│  └── any locally pulled model                   │
└─────────────────────────────────────────────────┘
```

## 模型选择的工作原理

### `vox chat` (CLI)

最小 **`vox`** 二进制文件不附带历史上的交互式 `vox chat` 子树。对于聊天式流程，请使用 **Mens / MCP / `vox-orchestrator-d`**，或在显式特性后刻意接入新的聊天模块。当启用聊天栈时，级联在概念上仍为：

1. 刷新或加载目录 / 模型列表（守护进程或运行时）
2. 检查 Google AI Studio 密钥 → 若已配置，则优先使用 Gemini 系列路由
3. 检查 OpenRouter 密钥 → 在当前实现中遵循 **`--free` / 高效** 与付费路由策略
4. 检查 Ollama → 回退到本地推理（`vox_config::inference::local_ollama_populi_base_url`）
5. 无密钥 → 引导用户进行免费层级设置

### Mens / Ollama 基础 URL

本地推理使用单一解析顺序：**`VOX_POPULI_LOCAL_OLLAMA_URL` → `POPULI_URL` → `OLLAMA_URL` →** 默认 `http://localhost:11434`，通过 **`vox_config::inference::local_ollama_populi_base_url()`** 公开（SSOT 位于 `crates/vox-config/src/inference.rs`）。Mens 客户端（`vox_actor_runtime::mens::MensConfig::from_env`）使用相同的优先级。

### Hugging Face Inference Providers（路由器）

如需针对 HF **Inference Providers** 路由器进行兼容 OpenAI 的聊天，请使用：

- **URL：** `https://router.huggingface.co/v1/chat/completions`（常量 `vox_actor_runtime::inference_env::HF_ROUTER_CHAT_COMPLETIONS_URL`）
- **令牌：** `HF_TOKEN` 或 `HUGGING_FACE_HUB_TOKEN`（通过 **`vox_config::inference::huggingface_hub_token()`**）
- **描述符：** `vox_actor_runtime::inference_env::resolve_huggingface_router("org/model")` 返回模型 ID、URL 和可选的 Bearer 令牌。
- **专用端点：** `vox_actor_runtime::inference_env::resolve_huggingface_dedicated("https://….hf.space/v1/chat/completions", "model-id")` 用于固定的 Inference Endpoints（使用相同的令牌环境变量）。
- **环境变量快捷方式（策略解析器）：**`HF_DEDICATED_CHAT_URL` + `HF_DEDICATED_CHAT_MODEL`（见 `vox_config::inference::hf_dedicated_chat_completions_url` / `hf_dedicated_chat_model`）由 [`vox_actor_runtime::model_resolution::RouteResolutionInput::default`] 读取，并在存在 HF 令牌时优先于共享路由器。

手动模型固定和任务覆盖仍优先于自动路由（参见下文优先级）。

### Hugging Face Hub 目录（text-generation）

`vox_actor_runtime::inference_env::fetch_hf_hub_text_generation_models(limit)` 调用 Hub 的 **`/api/models`** 列表（`pipeline_tag=text-generation`，按下载量排序），并使用 `parse_hf_hub_models_array` 规范化各行。对于需要最新允许列表且无需在业务逻辑中硬编码模型 ID 的适配器和工具，请使用此函数。

### 运行时 SSOT 解析器（兼容 OpenAI 的聊天）

`vox_actor_runtime::model_resolution::resolve_chat_provider_route` 采用固定优先级：**手动** → **Mens（优先 GPU）** → **HF 专用**（令牌 + 专用环境变量） → **HF 路由器**（令牌 + `HF_CHAT_MODEL`） → **OpenRouter**（密钥） → **任意 Mens** → **OpenRouter 引导**（`OPENROUTER_AUTO`）。在调用 `vox_actor_runtime::llm::llm_chat` 之前，请使用 `chat_route_to_llm_config` 映射结果。

### 统一四通道后端语义（编排器 / MCP / 运行时对话）

基于注册表的工作（`vox-orchestrator` `ModelSpec` + `route_backend_for_model`）和 HTTP 聊天路由共享**四条**规范化的后端通道，用于遥测和仪表盘：

| 通道 | 编排器（`ModelRouteBackend`） | 运行时对话（`ChatRouteBackend`） | 遥测 `(family, choice)` |
| --- | --- | --- | --- |
| Google 直连 | `GeminiDirect` | 当手动 `base_url` 包含 `generativelanguage.googleapis.com` 时为 `GeminiDirect`；在 MCP 中，注册表 `ProviderType::GoogleDirect` 映射到此处 | `("google", "direct")` |
| OpenRouter | `OpenRouter` | `OpenRouter`，用于 `ChatProviderRouteKind::OpenRouter` 以及不带 base 的手动模型 ID（OpenRouter ID） | `("openrouter", "openrouter")` |
| 本地 Ollama / Mens | `Ollama` | 用于 `PopuliLocal` 的 `Ollama` | `("mens", "populi_local")` |
| 级联 / 其他 | `CascadeFallback`（以及按 `route_backend_for_model` 规则路由的 Groq/Mistral/…） | `CascadeFallback` 用于 HF 路由器/专用端点、BYOK OpenAI 兼容的手动 URL（非 Google）以及其他非原生 HTTP 通道 | `("custom", "cascade")` |

**遥测字符串的单一事实来源（SSOT）：** `vox_actor_runtime::model_resolution::backend_telemetry_labels`。MCP `mcp_provider_telemetry_labels` 会委托给它，以确保标签不会漂移。

**残余差异（设计如此）：**

- **优先级与通道：** 当存在 HF 令牌时，运行时聊天解析仍会优先选择 HF 专用/路由（参见上文优先级）；在后端家族分类中，这些路由被标记为 **cascade**，而不是作为独立的 HF 枚举变体。
- **无 Generative Language URL 的 Gemini：** 仅通过 OpenRouter 提供的固定 Gemini 模型（OpenRouter 格式的 URL/模型 ID）会被标记为 **openrouter**，而非 **google/direct**，直到聊天栈使用 Google 直连端点 URL。
- **编排器 `route_backend_for_model` 细微差别：** 非 OpenRouter 第三方 `ProviderType` 会根据模型 ID 启发式规则（例如 `org/model` → OpenRouter 通道）映射到 `OpenRouter` 或 `CascadeFallback`；在为该调用构建具体的 `ChatProviderRouteKind` 之前，运行时聊天没有等效实现。

辅助函数：`route_backend_for_chat_route`、`route_telemetry_labels`（派生自后端）。来自路由器的结构化日志仍可能使用不同的 `tracing` 目标；请按你运行的二进制文件过滤 `RUST_LOG`。

### Mens 能力探测（GPU / 健康状态）

`vox_actor_runtime::inference_env::probe_populi_capabilities(base_url)`（以及 `PopuliClient::probe_capabilities`）调用兼容 Ollama 的 **`/api/tags`** 和 **`/api/version`**。仅当版本 JSON（字符串匹配）提示存在 CUDA、ROCm 或 Metal 时，`gpu_capable` 才为 `Some(true)`；否则在未知时为 `None`。

### 多智能体注册表（编排器守护进程）

完整的**多智能体模型注册表**行为（任务类别、复杂度区间、经济性与性能、研究阶段选型）位于 **`vox-orchestrator-d`** / MCP 平面中。仓库内的 **`vox-orchestrator`** crate 负责为 MCP 和 `vox live` 演示总线处理亲和性、路由元数据、注册表查找和会话布局。

### 任务推断（优先级）

对于附加到编排器的任务，将优先级视为 **任务覆盖 → 单代理配置 → 模式配置文件 / 环境变量 / `Vox.toml` → MCP 模型覆盖**，与 MCP `vox_submit_task` / `vox_set_model_override` 文档中说明的语义一致。

### MCP 对话 / 内联 / 幽灵文本覆盖

工具 `vox_set_active_model` 和 `vox_get_active_model` 将 `vox_chat_message`、`vox_inline_edit` 和 `vox_ghost_text` 使用的模型固定为**注册表** ID（必须存在于 `vox_list_models` 中）。向 `vox_set_active_model` 传入**空** `model_id` 可清除覆盖并恢复自动 `best_for_config` 解析（与未设置覆盖时的聊天路径相同）。

### 路由遥测

路由遥测的结构化日志由 **守护进程 / MCP** 实现输出；请使用文档中为你所运行的二进制文件（`vox-orchestrator-mcp`、`vox-orchestrator-d` 等）说明的 `RUST_LOG` 过滤器。

```text
# Pseudocode shape (concrete types live in the orchestrator daemon and MCP)
registry.resolve_for_task(task_category, complexity, cost_preference, inference_config)
```

## 升级链

如果模型失败（速率限制、错误），聊天形态界面会使用编排器路由层中目录驱动的回退列表进行**升级**。该链路是**目录驱动**的，而非 `vox-cli` 中硬编码的简短列表：

| 提供商 | 来源 |
| --- | --- |
| Google | 目录中的 `google/gemini-*` 模型，按能力排序 |
| OpenRouter | 目录中的免费代码生成模型 |
| Ollama | 本地模型（例如 llama3.2） |

## 目录刷新

强制刷新 OpenRouter 目录（例如在添加新模型后）：

```bash
vox status --refresh-catalog   # Refresh before showing provider status
```

编排器端注册表还会使用以下方式执行定期刷新合并：

- `VOX_OPENROUTER_CATALOG_MIN_REFRESH_INTERVAL_SECS`
- `VOX_OPENROUTER_CATALOG_REFRESH_JITTER_MS`

并在 Vox 配置目录中使用刷新标记，以避免过度频繁的拉取。

## 密钥管理

密钥通过统一的 `vox auth` 系统进行管理：

```bash
vox auth login --registry google YOUR_KEY      # Google AI Studio
vox auth login --registry openrouter YOUR_KEY  # OpenRouter

# Keys stored in ~/.vox/auth.json
# Also reads from env vars: GEMINI_API_KEY, OPENROUTER_API_KEY
```

## 成本跟踪

使用付费模型时，Vox 会在 **Codex** 中跟踪费用。你可以查看当前用量和当天的预估费用：

依赖已排除的树内 DeI crate 的配额汇总**未**随默认的 `vox` 二进制文件发布；在接入基于守护进程的配额 API 之前，请直接查看提供商仪表盘或 Codex 表。

在存在集成的情况下，成本数据仍可能作为特定于提供商的用量行持久化存储在 Codex（Turso 上的 Arca 模式）中。

## 仓库上下文控制（逐步推出）

在 `Vox.toml` 的 `[dei]` 下添加这些键，用于仓库感知的聊天/索引/A2A 行为。
（旧版：为向后兼容，也支持 `[orchestrator]`。）

```toml
[dei]
context_window_soft_ratio = 0.80
context_window_hard_ratio = 0.95
repo_index_max_files = 12000
repo_index_max_file_bytes = 262144
provider_tool_calls_enabled = true
provider_tool_calls_max_per_turn = 5
provider_tool_calls_read_only_mode = false
repo_index_incremental = false   # set true for monorepos (vox repo enables it)
context_window_chars_per_token = 4
a2a_context_packet_enabled = true
```

等效环境变量（优先使用 `vox_orchestrator_*`；`VOX_DEUS_*` 和 `VOX_ORCHESTRATOR_*` 为旧版）：

- `vox_orchestrator_CONTEXT_WINDOW_SOFT_RATIO`
- `vox_orchestrator_CONTEXT_WINDOW_HARD_RATIO`
- `vox_orchestrator_REPO_INDEX_MAX_FILES`
- `vox_orchestrator_REPO_INDEX_MAX_FILE_BYTES`
- `vox_orchestrator_PROVIDER_TOOL_CALLS_ENABLED`
- `vox_orchestrator_PROVIDER_TOOL_CALLS_MAX_PER_TURN`
- `vox_orchestrator_PROVIDER_TOOL_CALLS_READ_ONLY_MODE`
- `vox_orchestrator_A2A_CONTEXT_PACKET_ENABLED`

用于发布验证的运维 MCP 工具：

- `vox_repo_index_status` / `vox_repo_index_refresh`
- `vox_context_sources`
- `vox_context_budget_snapshot` / `vox_compaction_history`

## 迁移与环境兼容性

| 关注点 | 指导 |
| --- | --- |
| **Agent `model:`** | 在 `.vox/agents/*.md` 中为可选项。使用目录 ID（`openrouter/...`、`google/gemini-...`）。每次提交 MCP 任务时都会从该文件刷新推理配置，因此编辑后无需重新启动 Agent。 |
| **高效 / 仅免费** | `vox_orchestrator_MODE_PROFILE=efficient` 或 MCP `mode_profile: efficient` 保持 `free_only` 路由；当用量跟踪器使用 `free_only` 运行时，OpenRouter 默认保持在 free/auto。 |
| **本地 Ollama URL** | `vox_config::inference::local_ollama_populi_base_url()` — `VOX_POPULI_LOCAL_OLLAMA_URL` → `POPULI_URL` → `OLLAMA_URL` → `http://localhost:11434`。 |
| **OpenRouter 密钥** | `vox_config::inference::openrouter_api_key()`（环境变量 `OPENROUTER_API_KEY`）。 |
| **Hugging Face 令牌** | `vox_config::inference::huggingface_hub_token()`（`HF_TOKEN` / `HUGGING_FACE_HUB_TOKEN`）。 |
| **研究阶段模型** | 各阶段的默认值来自 `ModelRegistry::best_for_config`（`research::model_select::resolve_research_models`）。仅当注册表未返回任何候选时，才存在兜底的字符串回退。 |


