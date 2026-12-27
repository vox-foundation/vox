---
title: "使用 Vox Axis 桌面工作台与 Loquela 控件"
description: "浏览 33 个 Vox Axis GUI 界面，探索 VRBS ROMA 代码库大都会和 AQVAEDUCTUS 级联，调控 Loquela 姿态旋钮与 Apple Silicon oMLX 路由，并实时检视 Pass-1/Pass-2 CV 修复及 BLAKE3 导览溯源。"
category: "How-To Guides"
status: "current"
sort_order: 12
topic: "desktop-app"
domain: "gui"
authorship: "llm-assisted"
authorship_model: "claude-opus-4-6"
code_anchors:
  - "crates/vox-gui/ui/src/components/surfaces/Loquela/Loquela.tsx"
  - "crates/vox-gui/ui/src/components/surfaces/DocReader/DocReader.tsx"
  - "crates/vox-gui/ui/src/components/surfaces/Chat/ChatExecutionRail.tsx"
---

# 使用 Vox Axis 桌面工作台与 Loquela 控件

<!-- kb:summary -->
Vox Axis 桌面工作台（`vox-gui`，发布于 `vox-foundation/vox-axis`）是一款原生的 Tauri 2 操作控制台与空间代码库模拟器，集成了多智能体聊天（`Loquela`）、`VRBS ROMA` 等距工作区大都会、`AQVAEDUCTUS` 4 门水力验证级联、非模态多格式文档工作室（`DocReader`）、本地纯 Rust `MENS` 与 Apple Silicon `oMLX` 模型路由，以及覆盖 33 个目录生成界面（其中 7 个通过 VUV v2 直接从 `.vox` 编译）的实时 Stage-1 视觉自修复。
<!-- /kb:summary -->

<div class="vox-media-frame">
  <img src="/assets/axis/axis_hero_tour.webp" alt="Animated WebP tour of Vox Axis: VRBS ROMA Codebase Simulator, Imperium Blast-Radius Inspector, Multi-Dock Chat, AQVAEDUCTUS Verification Cascade, Deep Research & Socrates NLI, Non-Modal Multi-Format Doc Studio, and Classical Roman Polychrome Themes" width="960" height="600" loading="lazy" decoding="async" />
  <div class="vox-media-caption">
<strong>Vox Axis 旗舰工作台导览（<a href="https://github.com/vox-foundation/vox-axis"><code>vox-foundation/vox-axis</code></a>）</strong>：<em>五个循序渐进的站点，涵盖：[1] <code>VRBS ROMA</code> 与 <code>Imperium</code> 爆炸半径检查，[2] 多停靠栏 <code>Loquela</code> 聊天 + <code>AQVAEDUCTUS</code>，[3] 7 套由 <code>.vox</code> 编译的 VUV v2 演示文稿，[4] 位于 3 层 HippoRAG 记忆旁的非模态文档停靠栏，以及 [5] 4 套强制遵循 WCAG 标准的
  </div>
</div>

## 架构与工作台布局

```vox-diagram
graph {
    direction: right
    node omnibar: "Omnibar (Cmd/Ctrl+K)\nFederated Search & Slash Router"
    node dock: "DockWorkspaceShell\nMulti-Panel Split Docking"
    node loquela: "Loquela Chat & Posture Bar\n(Alt+1..4 Clutch & Risk Knobs)"
    node reader: "DocReader & Scientia\n(Pinned Architecture + RRF Search)"
    node rail: "ChatExecutionRail\n(Turn Receipts & CAS Task Ledger)"
    omnibar -> dock
    dock -> loquela
    dock -> reader
    dock -> rail
}
```

<div class="vox-media-frame">
  <img src="/assets/axis/axis_dual_mode_architecture.webp" alt="Vox Axis Dual-Mode Architecture: Offline Local Tauri 2 IPC and Apple Silicon oMLX vs SHA-256 Key-Pinned Remote TLS Daemon" width="1376" height="660" loading="lazy" decoding="async" />
  <div class="vox-media-caption">
<strong>双模传输（<code>transport.ts</code>）</strong>：<em>在本地模式下通过进程内 Tauri 2 IPC 离线运行，使用 <code>VoxDb v100</code> SQLite、操作系统密钥环 <code>Clavis</code> 机密和回环 Apple Silicon <code>oMLX (:8000/v1)</code> / Rust Candle QLoRA，或在远程模式下通过 TOFU SPKI SHA-256 固定 TLS 连接。</em>
  </div>
</div>

## 1. 启动工作台

从工作区根目录通过 Cargo 运行桌面 shell：

```bash
cargo run -p vox-cli --features gui -- gui
```

按 **`Cmd+K`**（macOS）或 **`Ctrl+K`**（Windows/Linux）打开通用能力面板（`1,444` 个目录操作，`424` 个运行时 MCP 工具），并在按 5 个领域组织的全部 **33 个已注册界面**之间跳转：
1. **操作（12 个视图）：** `dashboard`, `chat`, `tasks`, `sub-agents`, `flow`, `mesh`, `runs`, `needs-you`, `approvals`（`.vox`）, `policies`（`.vox`）, `mercatus`, `gsd`（`.vox`）
2. **开发（8 个视图）：**`console`（`0.0061 ms` p50 5-shell `OSC 633` PTY + `!nu` JSON 管道）、`catalog`（`.vox`）、`skills`（`.vox`）、`harness`（`AQVAEDUCTUS`）、`harness-health`（`.vox`）、`repository`、`browser`、`coderabbit`
3. **知识与苏格拉底门禁（6 个视图）：** `vox-search`、`memory`、`activity`、`research`、`scientia`、`publications`
4. **计算 / MENS（4 个视图）：** `mens`、`models`（`.vox`）、`populi`、`oratio`
5. **系统与 `VRBS ROMA`（3 个视图）：** `settings`、`explorer`、`gamify`（`VRBS ROMA` 模拟器）

如需查看全部 33 个视图的完整逐屏视觉目录，请参阅 [**`vox-foundation/vox-axis` README**](https://github.com/vox-foundation/vox-axis)。

## 2. 探索 `VRBS ROMA` 与 `AQVAEDUCTUS` 验证级联

<div class="vox-showcase-grid">
  <div class="vox-showcase-card">
    <img src="/assets/axis/hd/urbs-civilization-light-1280.webp" alt="VRBS ROMA 3D/2.5D Codebase Simulator" width="1280" height="800" loading="lazy" decoding="async" />
    <div class="vox-showcase-body">
<span class="vox-showcase-badge vox-showcase-badge--gold">游戏化 · VRBS ROMA</span>
<h3 class="vox-showcase-title">鲜活彩绘罗马大都会 &amp; Forma Urbis 雷达</h3>
      <p class="vox-showcase-desc">
在 <code>134</code> 个 Rust crate 以及多语言 TypeScript、Python 和 Go 模块上计算 Kahn 拓扑层（<code>L0</code>–<code>L5</code>）与 Tarjan 强连通分量（SCC），并以石灰华琢石与赤陶浮雕隆起呈现高变更街区。
      </p>
    </div>
  </div>

  <div class="vox-showcase-card">
    <img src="/assets/axis/hd/urbs-imperium-inspector-light-1280.webp" alt="Imperium Prefecture Blast-Radius DAG Inspector" width="1280" height="800" loading="lazy" decoding="async" />
    <div class="vox-showcase-body">
<span class="vox-showcase-badge vox-showcase-badge--gold">ImperiumInspector.tsx</span>
<h3 class="vox-showcase-title">Imperium 爆炸半径 DAG 检查器</h3>
      <p class="vox-showcase-desc">
选择任意纪念碑，即可查看上游提供方、下游影响范围、按文件划分的 <code>+LoC / -LoC</code> 差异块，并一键分派 <code>CHECK</code>、<code>TEST</code> 和 <code>TEST IMPACTED</code>。
      </p>
    </div>
  </div>
</div>

## 3. 实时 Loquela 姿态控制与按键绑定

**Loquela** 控制栏（`crates/vox-gui/ui/src/components/surfaces/Loquela/Loquela.tsx`）控制智能体运行框架在每一轮中如何路由模型、缓存提示词前缀、压缩上下文以及验证 UI 变更：

| 快捷键 | 控件 | 对 Agent 回合的影响 |
|---|---|---|
| `Alt+1` .. `Alt+4` | **认知离合器** | 在 `Free`（本地 `MENS`/`oMLX`）、`Efficient`、`Balanced` 和 `Genius` 多轮修复级联之间切换。 |
| `Alt+R` | **风险姿态** | 循环切换 `Conservative`、`Balanced` 和 `Autonomous` 工具审批边界（每种模式下均会记录 `BLAKE3/HMAC` 回执）。 |
| `Alt+C` | **压缩与 KV 缓存** | 调优 `cl100k_base` BPE token 预算（`2,400` / `4,000` / `8,000` token，保留 20% 的目标锚点），并配合 3 断点临时 KV 提示缓存。 |
| `Alt+/` | **按键绑定 HUD 浮层** | 切换实时快捷键参考浮层（`loquela-keybind-hud-panel`）。 |
| **Loquela → CV 飞轮** | `cv_mode` & `cv_max_passes` (`0..=5`) | 控制写入后的自动视觉验证（`off \| auto \| dom \| vlm \| deep_audit`）；`free` 不消耗任何付费视觉 token，而更高档位会升级视口、双主题和 `TaskCategory::Visus` 路由。 |

## 4. 古典罗马多色与 4 套强制执行的 WCAG 主题配置

打开 **`Settings → Theme Contract`**（`settings`），在 4 套 Style-Dictionary 主题配置之间实时切换（由 `vox-code-audit` 检测器 `vox/ui/theme-contract-drift` 以及自托管的 `Cinzel`、`EB Garamond`、`Inter` 和 `JetBrains Mono` 字体令牌管控）：

<div class="vox-showcase-grid">
  <div class="vox-showcase-card">
    <img src="/assets/axis/hd/theme-light-1280.webp" alt="Imperial Carrara White and Gold Default Theme" width="1280" height="800" loading="lazy" decoding="async" />
    <div class="vox-showcase-body">
<span class="vox-showcase-badge vox-showcase-badge--gold">浅色 · 奥术 &amp; 冰川</span>
<h3 class="vox-showcase-title">帝国卡拉拉浅色与冰川配置</h3>
      <p class="vox-showcase-desc">
暖色调卡拉拉大理石基底（<code>#FAF6EE</code> 画布、<code>#1C140C</code> 镌刻墨色、<code>#7D5F20</code> AA 级仿古黄铜色文本、<code>#1B6B3A</code> 孔雀石状态印记），符合 <code>&gt;= 4.5:1</code> WCAG AA 对比度标准。
      </p>
    </div>
  </div>

  <div class="vox-showcase-card">
    <img src="/assets/axis/hd/theme-dark-1280.webp" alt="Obsidian Basalt and Slate Dark Theme" width="1280" height="800" loading="lazy" decoding="async" />
    <div class="vox-showcase-body">
<span class="vox-showcase-badge">深色 · 石板灰与高对比度</span>
<h3 class="vox-showcase-title">黑曜石玄武岩深色与 WCAG AAA 配置方案</h3>
      <p class="vox-showcase-desc">
黑曜石玄武岩表面（<code>#0C0E10</code> / <code>#15191C</code> / <code>#1F262B</code>），辅以抛光黄铜（<code>#E2BE5B</code>）与等宽表格遥测槽点缀。
      </p>
    </div>
  </div>
</div>

## 5. 向工作台公开项目工具

在 `.vox` 中声明的任何 `tool` 都会同时编译为受检查的语言内函数，以及附带 `BLAKE3/HMAC` 回执且可在工作台能力目录中发现的 MCP 工具：

```vox
table DeploymentTarget {
    env_name: str
    healthy:  bool
}

query healthy_targets() to int {
    return len(db.DeploymentTarget.all())
}

tool "Check deployment target health from the Axis Workbench" check_target(env_name: str) to Result[str] {
    return Ok("Target verified: " + env_name + " (" + str(healthy_targets()) + " active)")
}
```

## 6. 联邦 HippoRAG 知识库、非模态文档工作室与深度研究

Vox Axis 结合了 3 分片 HippoRAG 检索、被动发现自动同步和多格式文档编辑，且无模态焦点陷阱：

- **非模态多格式文档停靠栏（`DocViewerDrawer` + `DocReader`）：** 在右侧以 `aria-modal="false"` 打开，使相邻画布保持可交互。可在 Markdown、MDX、AsciiDoc、JSON/JSONL、YAML/TOML、CSV/TSV 以及带行号的源代码（`.vox`、`.rs`、`.ts`、`.tsx`、`.sql`）中切换 **`Read | Split | Edit`** 模式与 **`Split | Wide | Full`** 宽度，并包含用于 AST 自愈 OpenWiki 围栏块的 Tier-2 `kb_heal_proposals` 审查。
- **3 层联邦记忆（`MemoryView`）：** 跨 4 个故障关闭的信任层级（`Untrusted < Advisory < Trusted < SystemVerified`）查询 **`Repo-Local`**、**`Global Library`（`~/.vox/library/`）** 和 **`Vox Baseline`** 分片，融合 Tantivy 0.22 BM25、稠密向量、7 种语言的 `vox graph` 边，以及 **HippoRAG Personalized PageRank + Leiden 社区**。
- **深度研究与 7 阶段 `Scientia`（`ResearchView`、`PublicationsView`）：**在查询 `OpenAlex`/`arXiv`/`SearXNG` 前预检本地 KB 分片，使用 3 层 Socrates NLI + Anti-Ouroboros 污点追踪对论断进行评分，支持 **`+1 Wave`** 引导，并将双审稿人 `ApprovalToken` 绑定到 `arXiv.org` `.tar.gz` 包的 `SHA3-256` 内容摘要。

<div class="vox-showcase-grid">
  <div class="vox-showcase-card">
    <img src="/assets/axis/hd/doc-reader-light-1280.webp" alt="Non-modal DocViewerDrawer docked on the right beside MemoryView with Read Split Edit modes" width="1280" height="800" loading="lazy" decoding="async" />
    <div class="vox-showcase-body">
<span class="vox-showcase-badge vox-showcase-badge--gold">文档停靠栏 · 分栏 / 宽幅 / 全宽</span>
<h3 class="vox-showcase-title">非模态多格式文档工作室</h3>
      <p class="vox-showcase-desc">
在 <code>Split | Wide | Full</code> 宽度下编辑 Markdown、MDX、AsciiDoc、JSON、YAML、TOML、CSV 和代码，同时保持 <code>Memory</code> 或 <code>Research</code> 实时运行。
      </p>
    </div>
  </div>

  <div class="vox-showcase-card">
    <img src="/assets/axis/hd/memory-light-1280.webp" alt="MemoryView showing 3-layer Federated KB controls, Top-K Depth rotary dial, and provenance tags" width="1280" height="800" loading="lazy" decoding="async" />
    <div class="vox-showcase-body">
<span class="vox-showcase-badge vox-showcase-badge--gold">记忆 · HippoRAG 知识库</span>
<h3 class="vox-showcase-title">3 层检索与应用内 <code>Open</code></h3>
      <p class="vox-showcase-desc">
跨 4 个失效关闭信任层级筛选仓库本地、全局库和基线规范，并支持一键 <code>Open</code> 移交至文档停靠栏。
      </p>
    </div>
  </div>

  <div class="vox-showcase-card">
    <img src="/assets/axis/hd/research-light-1280.webp" alt="ResearchView with above-the-fold Synthesis Report, Domain Mode selector, and Edit in Doc Dock button" width="1280" height="800" loading="lazy" decoding="async" />
    <div class="vox-showcase-body">
<span class="vox-showcase-badge vox-showcase-badge--gold">研究 · 多波次引导</span>
<h3 class="vox-showcase-title">深度研究 &amp; 苏格拉底隔离</h3>
      <p class="vox-showcase-desc">
运行统计原型 + 实时知识库预检，切换 <code>General | CodeGen | Scholarly | Shopping</code> 模式，并引导 <code>+1 Wave</code> 细化。
      </p>
    </div>
  </div>

  <div class="vox-showcase-card">
    <img src="/assets/axis/hd/discovery-light-1280.webp" alt="Discovery chronicle view with passive Live auto-sync and direct jumps to Research, Memory, and Publications" width="1280" height="800" loading="lazy" decoding="async" />
    <div class="vox-showcase-body">
<span class="vox-showcase-badge">活动 · 发现飞轮</span>
<h3 class="vox-showcase-title">被动编年史与界面跳转</h3>
      <p class="vox-showcase-desc">
通过被动式 <code>Live auto-sync</code> 跟踪候选综合结果、论断和发布事件，并支持一键跨界面导航。
      </p>
    </div>
  </div>
</div>

分步教程与验证指南：
- **[深度研究、知识预检与 Scientia 发布](../tutorials/tut-deep-research-and-scientia.mdx)**
- **[管理知识库、自愈式 OpenWiki 与 Doc Studio](../tutorials/tut-knowledgebase-and-openwiki.mdx)**
- **[多账户 Clavis 与遥测实时验证](axis-accounts-and-telemetry-live-verification.md)**

## 7. 实时 `#view=harness-health` Pass-1 → Pass-2 Stage-1 CV 修复

每当对话轮次修改 UI 文件（`.vox`、`.tsx`、`.svelte`、`.jsx`）时，`agent_loop.rs` 会执行在 **Loquela**（[`chat-auto-cv-flywheel-routing-ssot-2026.md`](../architecture/chat-auto-cv-flywheel-routing-ssot-2026.md)）中配置的 3 阶段 CV 飞轮：

1. **阶段 0（VUV v2 编译门禁）：** 对 `.vox` 视图运行零警告的 `vox check` 和 35 项 WebIR 验证，消耗 `0` 个 LLM token。
2. **阶段 1（`$0` 实时 GUI DOM / Axe / RGBA 修复摘要）：** 在无头 Chromium 中渲染实时 `crates/vox-gui/ui` 路由，并评估布局、WCAG 对比度、溢出、重叠及留白浪费（`audits.ts` + `computeRgbaFrameCvMetrics`）。在 `#view=harness-health`（`HarnessHealthView.vox`）上，第 1 轮检测到工具栏换行（`4` 个被裁剪控件）、`1` 项 WCAG AA 对比度违规以及 `whitespaceWasteRatio = 0.354`（`> 0.300`），从而以 `$0` 视觉成本输出 **`221` 个 token（预算 `<= 250`）的 JSON `cv_digest`**（`cv_digest.rs`），使第 2 轮收敛至 `0.936` 的评分（`0.000` 留白浪费、`0` 个被裁剪控件、`0` 项 AA 违规）。
3. **阶段 2（`BLAKE3` 缓存的 `Visus` VLM 与 `<ChatCvFlywheelReceipt>`）：** 当 `cv_mode` 启用 VLM 检查时，经由 `BLAKE3` 缓存的 `TaskCategory::Visus`（`oMLX` 本地 VLM 或云端升级）路由，并挂载内联 **`<ChatCvFlywheelReceipt>`**，附带无挤压的 `clip-path: inset(...)` 前后对比擦除放大镜（`+1 CV Pass`、`Promote Baseline`）。

<div class="vox-showcase-grid">
  <div class="vox-showcase-card">
    <img src="/assets/axis/hd/cv-flywheel-before-light-1280.webp" alt="Live #view=harness-health Pass 1 Before Stage-1 CV Repair: 4 clipped controls, 1 AA contrast violation, and 0.354 whitespace waste" width="1280" height="800" loading="lazy" decoding="async" />
    <div class="vox-showcase-body">
<span class="vox-showcase-badge">第 1 轮 · 实时 #view=harness-health 缺陷</span>
<h3 class="vox-showcase-title">检测到工具栏换行、裁切与对比度泄漏</h3>
      <p class="vox-showcase-desc">
实时 Vox Axis 捕获：在 <code>221</code> 个 token 的 Stage-1 JSON 摘要中标记出 <code>4</code> 个被裁剪的控件、<code>1</code> 处 WCAG AA 对比度违规以及 <code>whitespaceWasteRatio=0.354</code>（评分标准得分 <code>0.832</code>），视觉成本为 <code>$0</code>。
      </p>
    </div>
  </div>

  <div class="vox-showcase-card">
    <img src="/assets/axis/hd/cv-flywheel-after-light-1280.webp" alt="Live #view=harness-health Pass 2 After Stage-1 CV Repair: converged 0.936 rubric score with 0 clipped controls and 0 AA violations" width="1280" height="800" loading="lazy" decoding="async" />
    <div class="vox-showcase-body">
<span class="vox-showcase-badge vox-showcase-badge--gold">第 2 轮 · 已收敛的实时 GUI（0 项违规）</span>
<h3 class="vox-showcase-title">已收敛的 <code>HarnessHealthView.vox</code> 帧</h3>
      <p class="vox-showcase-desc">

      </p>
    </div>
  </div>
</div>

## 8. 纯 Rust `MENS` Studio、13 辐条防火墙与 Apple Silicon `oMLX` 服务

**`mens`**（`MensTrainingView`）和 **`models`**（`ModelsView.vox`）界面用于监督本地适配器训练和低延迟回环推理，无需 Python 训练包装器（[`how-to-train-mens-macos-metal.md`](how-to-train-mens-macos-metal.md)）：

- **13-Spoke 训练防火墙（`spoke-scope-policy.v1.yaml`）：** `vox ci spoke-policy-guard` 允许在 `spoke:vox-lang`、`harness`、`spoke:vox-arch` 和 `oratio`（以及实验性的 `ui-interop`）上进行 QLoRA 训练，同时拦截 8 个确定性发射器（`css`、`tailwind`、`sql`、`openapi`、`dockerfile`、`tauri-json`、`mermaid`、`visus-vlm`），底层采用 **64 置换 Tabulation MinHash** AST 去重、**`W-BFD`** 打包序列以及 **16 套件 `HeldoutFirewall`** 去污染（`0` 泄漏）。
- **Apple Silicon `oMLX` 导出与前缀 KV 加速：** `export_candle_qlora_to_mlx` 将 Candle QLoRA 因子（`Qwen3.5/3.8 0.8B–27B`）转置为字节确定性的 `mlx-lm` / `oMLX` `adapters.safetensors`，并配合 `preflight_omlx_metal_residency` 实现统一内存互斥。回环 `oMLX (:8000/v1)` 复用混合 Gated-DeltaNet + 全注意力前缀 KV 缓存，实现 **`1.56×` p50 延迟加速（`-35.89%`）** 并保持 `100%` 贪婪一致性（`12/12`）；同时，`vox mens serve` 强制要求通过 `3×32` `collateral_damage_report.json`（推理能力下降 `<= 5%`）。

```bash
vox ci spoke-policy-guard
vox mens status
vox model list
```

## 9. `.vox` VUV v2 自托管与 `BLAKE3` 实时 GUI 自动导览流水线

Vox Axis 在 `crates/vox-gui/vox_src/` 内的 7 个工作台面板（`ApprovalsView.vox`、`CommandCatalogForm.vox`、`GsdStudioView.vox`、`HarnessHealthView.vox`、`ModelsView.vox`、`PoliciesView.vox` 和 `SkillsPluginsView.vox`）中直接自用（dogfood）VUV v2，并通过 [`voxlang-dynamic-gui-autotour-cv-pipeline-2026.md`](../architecture/voxlang-dynamic-gui-autotour-cv-pipeline-2026.md) 保持 `voxlang.org` 的视觉同步：

```bash
VOX_SECRETS_BACKEND=env_only cargo run -p vox-cli -- ci gui-vuv-sync --check
```

1. **`vox ci gui-vuv-sync --check`** 验证零警告类型检查、35 项检查的 WebIR 校验、与 `crates/vox-gui/ui/src/generated/vuv/*VuvDeck.tsx` 的逐字节一致性，以及实时 JSX 宿主连接。
2. **`BLAKE3` 导览与 CV 清单（`tour-manifest.v1.json` 与 `cv-before-after.v1.json`）：** `frontpage-tour-capture.spec.ts` 以 `2880×1800` 物理像素渲染每张导览幻灯片以及 `#view=harness-health` Pass-1/Pass-2 对比图（`VOX_TOUR_DSF=2`，配合 `--disable-partial-raster` 和画布 `Image.decode()` 等待），使用 Sharp 编码 `1280w` 和 `2560w` 的浅色与深色 `.webp` 资源及 `axis_hero_tour.webp`（`<= 480 KiB`），并为每个资源写入 `BLAKE3` 摘要，在 `.github/workflows/docs-deploy.yml` 中进行校验。
