---
title: "Recorrido: Construcción de agentes de IA resilientes"
description: "Cómo usar la integración MCP nativa de Vox, la memoria vectorial y la seguridad de tipos para crear agentes de IA fiables y con estado sin capas dúctiles de orquestación de LLM."
category: "Getting Started"
sort_order: 1

schema_type: "HowTo"
keywords: ["build resilient AI agents", "durable agentic workflows", "LLM programming guide", "MCP agent tools"]
---

# Recorrido: Construcción de agentes de IA resilientes

## La realidad rota de orquestar LLMs

Construir un agente de IA inteligente generalmente implica pegar con cinta adhesiva modelos de lenguaje al estado de tu aplicación. Esto requiere escribir scripts frágiles de Python u orquestadores complejos de TypeScript como Langchain.

En cuanto tu agente necesita ejecutar una herramienta de forma fiable, analizar respuestas JSON de llamadas a herramientas, reintentar fallos y mantener una memoria con estado de la interacción, la complejidad de la infraestructura se dispara. Los LLM alucinan argumentos, omiten campos anidados y rompen la lógica de tu aplicación.

## El paradigma Vox: orquestación integrada y con seguridad de tipos

Vox fue diseñado explícitamente como un lenguaje de programación nativo de IA. No necesitas una biblioteca de orquestación externa para crear un agente, porque Vox genera de forma nativa esquemas de herramientas de Model Context Protocol (MCP) y coordina de forma nativa consultas con estado a LLM.

En Vox, el caos de los modelos generativos está acotado por las garantías de cero nulos del compilador (`Result` y `Option`). Tú defines los límites rígidos; Vox se encarga de la fontanería.

## Fragmento principal: Crear una herramienta de agente

Al declarar una `tool` simple, Vox analiza el docstring, los tipos y la estructura de retorno, convirtiendo tu función en un esquema listo para ejecutar destinado a tu LLM.

```vox
type SearchResult =
    | Found(text: str, score: int)
    | NotFound(query: str)

tool "search_knowledge: Search the knowledge base for documents matching the query" search_knowledge(query: str, max_results: int) to SearchResult {
    if max_results <= 0 {
        return NotFound(query)
    }
    return Found("Document matching " + query, 95)
}

server get_answer(user_question: str) to Result[str] {
    let hit = search_knowledge(user_question, 5)
    return match hit {
        Found(text, _score) => Ok(text)
        NotFound(q) => Error("No documents found for: " + q)
    }
}
```

## Ejecución del proceso

1. Guarda el fragmento anterior en un punto de entrada como `src/agent.vox`.
2. Compilar y ejecutar:

   ```bash
   vox build src/agent.vox
   vox run src/agent.vox
   ```

3. Vox iniciará el servidor de desarrollo. Los endpoints pasan a ser consultables de inmediato y, si se ejecuta en modo MCP, las herramientas de tu agente se difunden automáticamente para su descubrimiento.

## Madurez y limitaciones

- **Madurez:** `beta` para ejemplos con forma de `tool` — las rutas del compilador y del registro MCP evolucionan; trata los fragmentos como orientación, no como una garantía de que cada campo coincida con los esquemas publicados.
- **ID de limitaciones:** [L-001](../../../contracts/journeys/limitations.v1.yaml) (la documentación puede exagerar las superficies MCP parciales), [L-023](../../../contracts/journeys/limitations.v1.yaml) (la paridad del registro de herramientas MCP es una tarea de mantenimiento continuo).

## Análisis en profundidad

Para escalar horizontalmente este patrón de verdad, consulta cómo Vox implementa la orquestación de IA internamente:

- **[Guía práctica: Crear agentes de IA y herramientas MCP](../how-to/how-to-ai-agents.md)**: Explora bucles de integración más complejos.
- **[Exposición de MCP desde el lenguaje Vox](../archive/research-2026-q1/mcp-vox-language-exposure.md)**: SSOT que explica cómo se traducen los decoradores a la especificación JSON-Schema de MCP.
- **[Protocolo Antialucinación de Sócrates](../adr/005-socrates-anti-hallucination-ssot.md)**: Cómo evalúa y rechaza Vox las salidas de agente mal formadas antes de que lleguen a tu bucle de ejecución.
