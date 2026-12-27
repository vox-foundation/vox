---
title: "教程：第一个 .vox 应用（检查点）"
description: "最小编译/运行路径的检查点"
category: "Tutorials"
status: "current"
sort_order: 3
schema_type: "HowTo"
---

# 首个 `.vox` 应用——检查点

请结合[构建协作任务列表](tut-first-app.md)和[黄金示例](../../../examples/golden/hello.vox)使用此检查清单。

## 检查点 A — 解析

- [ ] 创建包含顶层 `fn` 的 `app.vox`，或使用 `examples/golden/hello.vox`。
- [ ] `vox check app.vox` 以 **0** 退出（或修复解析诊断）。

## 检查点 B — 类型检查 + HIR

- [ ] `vox check app.vox` 未显示类型错误。
- [ ] 可选 JSON：`vox check app.vox --json`，并确认诊断在从共享管线发出时带有 `error_code` 和 `severity`。

## 检查点 C — 构建 / 运行（如适用）

- [ ] `vox build app.vox` 或项目文档中说明的构建入口。
- [ ] `vox run …` 用于脚本模式（请参阅 [CLI 参考](../reference/cli.md)）。

## 检查点 D — mens（可选）

- [ ] 启用 **`populi`** 特性时：`vox populi serve` 本地冒烟测试（需要安装启用了 `populi` 特性的 `vox-ml-cli`；参见 [CLI 之外](../reference/installation.md#beyond-the-cli) 和 [Populi SSOT](../reference/populi.md)）。

卡住时，捕获**完整**的诊断输出，并交叉核对[解析器清单](../reference/parser-ambiguity-inventory.md)和 [CLI 参考](../reference/cli.md)。


