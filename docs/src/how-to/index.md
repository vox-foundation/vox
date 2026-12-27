---
title: "How-To Guides"
description: "Goal-oriented guides and practical recipes for building with Vox, managing Federated Knowledge Bases, and operating Vox Axis."
category: "How-To Guides"
status: "current"
topic: "doc-governance"
domain: "documentation"
authorship: "llm-assisted"
authorship_model: "claude-opus-4-6"
code_anchors:
  - "contracts/cli/command-registry.yaml"
---
# How-To Guides

<!-- kb:summary -->
Serves as the central directory for goal-oriented recipes and practical how-to guides across the Vox ecosystem. Catalogs core task-focused walkthroughs spanning full-stack application development, AI agent integration via MCP, Federated Knowledge Base and self-healing OpenWiki operations, Scientia publication staging, the Vox Axis desktop workbench, deployment, and MENS training.
<!-- /kb:summary -->

Problem-oriented recipes and practical how-to guides for building applications, managing knowledge bases, and operating Vox infrastructure.

## Knowledge Base, OpenWiki, Research & Axis Workbench
- [Vox Axis Desktop Workbench & Loquela Controls](how-to-axis-workbench.md): Navigate the 32 Axis views, non-modal Multi-Format Doc Studio, Memory/Research surfaces, `VRBS ROMA`, and `Alt+1..4` controls
- [Publish Scientia Findings](how-to-scientia-publication.md): Prepare, preflight, dual-approve, and stage 7-stage `arXiv.org` & Zenodo publication bundles
- [Tutorial — Deep Research & Scientia Publication](../tutorials/tut-deep-research-and-scientia.mdx): Frame investigations with statistical archetypes, steer `+1 Wave Refinement`, and publish findings
- [Tutorial — Knowledgebases, Self-Healing OpenWiki & Doc Studio](../tutorials/tut-knowledgebase-and-openwiki.mdx): Federate repos (`vox repo`), generate 5-layer OpenWiki hubs (`vox ci wiki-sync`), and run Tier-1/Tier-2 self-healing

## Core Workflows
- [First Full-Stack App](first-full-stack-app.md): Build an end-to-end Vox application
- [AI Agents & MCP](how-to-ai-agents.md): Build and connect MCP tools and AI agents
- [Database & Storage](how-to-database.md): Configure Vox database schema and queries
- [Deploying Vox](how-to-deploy.md): Production deployment patterns
- [Testing & Integration](how-to-testing-integration.md): Test Vox components and workflows

## Language & Development Recipes
- [Custom Types & Domain Models](how-to-custom-types.md): Define custom structs, enums, and domain types in Vox
- [Error Handling](how-to-error-handling.md): Handle fallible operations with Result and Option patterns
- [Unit Testing](how-to-unit-test.md): Write and run unit tests for Vox modules
- [Scaling Actors & Workflows](how-to-scale-actors.md): Scale stateful actors and background tasks
- [Sharing & Publishing Modules](how-to-share.md): Package and distribute Vox code and components
- [OpenAPI & Python Client Generation](python-client-from-vox-openapi.md): Generate Python clients from Vox API contracts
- [Clinical Export](clinical-export-from-vox-apps.md): Export compliance and clinical audit logs from Vox applications
- [Axis Workbench & OpenRouter E2E](how-to-axis-drive-openrouter-e2e.md): Run end-to-end multi-agent driving with OpenRouter
- [Axis Accounts, Auth Relay & Pseudonymous Telemetry Verification](axis-accounts-and-telemetry-live-verification.md): Configure Google/GitHub PKCE, email auth relay, encrypted sync, and `tsub_*` telemetry attribution
- [Training Mens on macOS Metal](how-to-train-mens-macos-metal.md): Train Mens local models using Apple Silicon Metal acceleration
