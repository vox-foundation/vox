---
title: "操作指南"
description: "用于基于 Vox 构建、管理联邦知识库以及运维 Vox Axis 的目标导向指南与实用方案。"
category: "How-To Guides"
status: "current"
topic: "doc-governance"
domain: "documentation"
authorship: "llm-assisted"
authorship_model: "claude-opus-4-6"
---
# 操作指南

<!-- kb:summary -->
作为 Vox 生态系统中面向目标的实践方案和实用操作指南的中心目录。收录了以任务为导向的核心分步指南，涵盖全栈应用开发、基于 MCP 的 AI 智能体集成、联邦知识库与自愈式 OpenWiki 运维、Scientia 出版预发布、Vox Axis 桌面工作台、部署以及 MENS 训练。
<!-- /kb:summary -->

面向问题的实践方案与实用操作指南，用于构建应用程序、管理知识库以及运维 Vox 基础设施。

## 知识库、OpenWiki、研究与 Axis 工作台
- [Vox Axis 桌面工作台与 Loquela 控件](how-to-axis-workbench.md)：浏览 32 个 Axis 视图、非模态多格式文档工作室、记忆/研究界面、`VRBS ROMA` 以及 `Alt+1..4` 控制项
- [发布 Scientia 研究成果](how-to-scientia-publication.md)：准备、预检、双重审批并暂存 7 阶段 `arXiv.org` 与 Zenodo 发布包
- [教程 — 深度研究与 Scientia 发表](../tutorials/tut-deep-research-and-scientia.mdx)：使用统计原型构建调查框架，引导 `+1 Wave Refinement`，并发表研究发现
- [教程 — 知识库、自愈 OpenWiki 与 Doc Studio](../tutorials/tut-knowledgebase-and-openwiki.mdx)：联邦化仓库（`vox repo`）、生成 5 层 OpenWiki 中心（`vox ci wiki-sync`），并运行 Tier-1/Tier-2 自愈

## 核心工作流
- [第一个全栈应用](first-full-stack-app.md)：构建一个端到端的 Vox 应用
- [AI 智能体与 MCP](how-to-ai-agents.md)：构建并连接 MCP 工具和 AI 智能体
- [数据库与存储](how-to-database.md)：配置 Vox 数据库模式和查询
- [部署 Vox](how-to-deploy.md)：生产环境部署模式
- [测试与集成](how-to-testing-integration.md)：测试 Vox 组件和工作流

## 语言与开发实用指南
- [自定义类型与领域模型](how-to-custom-types.md)：在 Vox 中定义自定义结构体、枚举和领域类型
- [错误处理](how-to-error-handling.md)：使用 Result 和 Option 模式处理可能失败的操作
- [单元测试](how-to-unit-test.md)：为 Vox 模块编写并运行单元测试
- [扩展 Actor 与工作流](how-to-scale-actors.md)：扩展有状态 Actor 和后台任务
- [共享与发布模块](how-to-share.md)：打包并分发 Vox 代码与组件
- [OpenAPI 与 Python 客户端生成](python-client-from-vox-openapi.md)：从 Vox API 契约生成 Python 客户端
- [临床导出](clinical-export-from-vox-apps.md)：从 Vox 应用导出合规与临床审计日志
- [Axis Workbench 与 OpenRouter E2E](how-to-axis-drive-openrouter-e2e.md)：使用 OpenRouter 运行端到端多智能体驱动
- [Axis 账户、认证中继与假名遥测验证](axis-accounts-and-telemetry-live-verification.md)：配置 Google/GitHub PKCE、邮件认证中继、加密同步以及 `tsub_*` 遥测归因
- [在 macOS Metal 上训练 Mens](how-to-train-mens-macos-metal.md)：使用 Apple Silicon Metal 加速训练 Mens 本地模型
