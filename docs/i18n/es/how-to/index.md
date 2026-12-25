---
title: "Guías prácticas"
description: "Guías orientadas a objetivos y recetas prácticas para desarrollar con Vox, gestionar bases de conocimiento federadas y operar Vox Axis."
category: "How-To Guides"
status: "current"
topic: "doc-governance"
domain: "documentation"
authorship: "llm-assisted"
authorship_model: "claude-opus-4-6"
---
# Guías prácticas

<!-- kb:summary -->
Sirve como directorio central de recetas orientadas a objetivos y guías prácticas en todo el ecosistema de Vox. Cataloga recorridos principales centrados en tareas que abarcan el desarrollo de aplicaciones full-stack, la integración de agentes de IA mediante MCP, las operaciones de la base de conocimiento federada y de OpenWiki autorreparable, la preparación de publicaciones de Scientia, el entorno de trabajo de escritorio Vox Axis, el despliegue y el entrenamiento de MENS.
<!-- /kb:summary -->

Recetas orientadas a problemas y guías prácticas paso a paso para crear aplicaciones, gestionar bases de conocimiento y operar la infraestructura de Vox.

## Base de conocimientos, OpenWiki, Investigación y Axis Workbench
- [Banco de trabajo de escritorio Vox Axis y controles Loquela](how-to-axis-workbench.md): Navega por las 32 vistas de Axis, el estudio de documentos multiformato no modal, las superficies de Memoria/Investigación, `VRBS ROMA` y los controles `Alt+1..4`
- [Publicar hallazgos de Scientia](how-to-scientia-publication.md): Prepara, valida previamente, aprueba de forma dual y pasa a staging paquetes de publicación de 7 etapas para `arXiv.org` y Zenodo
- [Tutorial — Investigación profunda y publicación en Scientia](../tutorials/tut-deep-research-and-scientia.mdx): Enmarca investigaciones con arquetipos estadísticos, guía `+1 Wave Refinement` y publica hallazgos
- [Tutorial — Bases de conocimiento, OpenWiki autorreparable y Doc Studio](../tutorials/tut-knowledgebase-and-openwiki.mdx): Federa repositorios (`vox repo`), genera hubs OpenWiki de 5 capas (`vox ci wiki-sync`) y ejecuta autorreparación Tier-1/Tier-2

## Flujos de trabajo principales
- [Primera aplicación full-stack](first-full-stack-app.md): Construye una aplicación Vox de extremo a extremo
- [Agentes de IA y MCP](how-to-ai-agents.md): Crea y conecta herramientas MCP y agentes de IA
- [Base de datos y almacenamiento](how-to-database.md): Configurar el esquema y las consultas de la base de datos de Vox
- [Desplegar Vox](how-to-deploy.md): Patrones de despliegue en producción
- [Pruebas e integración](how-to-testing-integration.md): Prueba componentes y flujos de trabajo de Vox

## Recetas de lenguaje y desarrollo
- [Tipos personalizados y modelos de dominio](how-to-custom-types.md): Define structs, enums y tipos de dominio personalizados en Vox
- [Manejo de errores](how-to-error-handling.md): Gestiona operaciones falibles con los patrones Result y Option
- [Pruebas unitarias](how-to-unit-test.md): Escribe y ejecuta pruebas unitarias para módulos de Vox
- [Escalado de actores y flujos de trabajo](how-to-scale-actors.md): Escala actores con estado y tareas en segundo plano
- [Compartir y publicar módulos](how-to-share.md): Empaqueta y distribuye código y componentes de Vox
- [OpenAPI y generación de clientes de Python](python-client-from-vox-openapi.md): Genera clientes de Python a partir de contratos de API de Vox
- [Exportación clínica](clinical-export-from-vox-apps.md): Exportar registros de cumplimiento y auditoría clínica desde aplicaciones Vox
- [Axis Workbench y OpenRouter E2E](how-to-axis-drive-openrouter-e2e.md): Ejecutar conducción multiagente de extremo a extremo con OpenRouter
- [Cuentas de Axis, relé de autenticación y verificación de telemetría seudónima](axis-accounts-and-telemetry-live-verification.md): Configura PKCE de Google/GitHub, el relé de autenticación por correo electrónico, la sincronización cifrada y la atribución de telemetría `tsub_*`
- [Entrenamiento de Mens en macOS Metal](how-to-train-mens-macos-metal.md): Entrena modelos locales de Mens usando la aceleración Metal de Apple Silicon
