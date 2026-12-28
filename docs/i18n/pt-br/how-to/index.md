---
title: "Guias Práticos"
description: "Guias orientados a objetivos e receitas práticas para construir com Vox, gerenciar Bases de Conhecimento Federadas e operar o Vox Axis."
category: "How-To Guides"
status: "current"
topic: "doc-governance"
domain: "documentation"
authorship: "llm-assisted"
authorship_model: "claude-opus-4-6"
---
# Guias Práticos

<!-- kb:summary -->
Serve como o diretório central para receitas orientadas a objetivos e guias práticos (how-to) em todo o ecossistema Vox. Cataloga os principais tutoriais passo a passo focados em tarefas, abrangendo desenvolvimento de aplicações full-stack, integração de agentes de IA via MCP, operações da Base de Conhecimento Federada e do OpenWiki autorreparável, preparação de publicações do Scientia, o workbench desktop Vox Axis, implantação e treinamento do MENS.
<!-- /kb:summary -->

Receitas orientadas a problemas e guias práticos passo a passo para construir aplicações, gerenciar bases de conhecimento e operar a infraestrutura Vox.

## Base de Conhecimento, OpenWiki, Pesquisa & Axis Workbench
- [Bancada Desktop Vox Axis e Controles Loquela](how-to-axis-workbench.md): Navegue pelas 32 visualizações do Axis, Estúdio de Documentos Multiformato não modal, superfícies de Memória/Pesquisa, `VRBS ROMA` e controles `Alt+1..4`
- [Publicar descobertas do Scientia](how-to-scientia-publication.md): Prepare, verifique previamente, aprove duplamente e coloque em staging pacotes de publicação em 7 estágios para `arXiv.org` e Zenodo
- [Tutorial — Pesquisa Profunda e Publicação Scientia](../tutorials/tut-deep-research-and-scientia.mdx): Estruture investigações com arquétipos estatísticos, direcione `+1 Wave Refinement` e publique descobertas
- [Tutorial — Bases de conhecimento, OpenWiki com autocura e Doc Studio](../tutorials/tut-knowledgebase-and-openwiki.mdx): Federe repositórios (`vox repo`), gere hubs OpenWiki de 5 camadas (`vox ci wiki-sync`) e execute a autocura Tier-1/Tier-2

## Principais fluxos de trabalho
- [Primeiro App Full-Stack](first-full-stack-app.md): Crie uma aplicação Vox de ponta a ponta
- [Agentes de IA e MCP](how-to-ai-agents.md): Crie e conecte ferramentas MCP e agentes de IA
- [Banco de Dados e Armazenamento](how-to-database.md): Configure o esquema de banco de dados e as consultas do Vox
- [Implantando o Vox](how-to-deploy.md): Padrões de implantação em produção
- [Testes e Integração](how-to-testing-integration.md): Teste componentes e fluxos de trabalho do Vox

## Receitas de Linguagem e Desenvolvimento
- [Tipos Personalizados e Modelos de Domínio](how-to-custom-types.md): Defina structs, enums e tipos de domínio personalizados em Vox
- [Tratamento de erros](how-to-error-handling.md): Lide com operações falíveis usando os padrões Result e Option
- [Testes unitários](how-to-unit-test.md): Escreva e execute testes unitários para módulos Vox
- [Escalando Atores e Fluxos de Trabalho](how-to-scale-actors.md): Escale atores com estado e tarefas em segundo plano
- [Compartilhamento e publicação de módulos](how-to-share.md): Empacote e distribua código e componentes Vox
- [OpenAPI e geração de clientes Python](python-client-from-vox-openapi.md): Gere clientes Python a partir de contratos de API do Vox
- [Exportação Clínica](clinical-export-from-vox-apps.md): Exporte logs de conformidade e auditoria clínica de aplicações Vox
- [Axis Workbench & OpenRouter E2E](how-to-axis-drive-openrouter-e2e.md): Execute condução multiagente de ponta a ponta com OpenRouter
- [Contas Axis, Relay de Autenticação e Verificação de Telemetria Pseudônima](axis-accounts-and-telemetry-live-verification.md): Configure PKCE do Google/GitHub, relay de autenticação por e-mail, sincronização criptografada e atribuição de telemetria `tsub_*`
- [Treinando Mens no macOS Metal](how-to-train-mens-macos-metal.md): Treine modelos locais Mens usando a aceleração Metal do Apple Silicon
