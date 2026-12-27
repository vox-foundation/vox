---
title: "Jornada: Construindo Agentes de IA Resilientes"
description: "Como usar a integração MCP nativa, a memória vetorial e a segurança de tipos do Vox para criar agentes de IA confiáveis e com estado sem camadas dúcteis de orquestração de LLM."
category: "Getting Started"
sort_order: 1

schema_type: "HowTo"
keywords: ["build resilient AI agents", "durable agentic workflows", "LLM programming guide", "MCP agent tools"]
---

# Jornada: Construindo Agentes de IA Resilientes

## A realidade quebrada da orquestração de LLMs

Construir um agente de IA inteligente geralmente envolve conectar modelos de linguagem ao estado da sua aplicação com gambiarras. Isso exige escrever scripts Python frágeis ou orquestradores TypeScript complexos como o Langchain.

Assim que seu agente precisa executar uma ferramenta de forma confiável, analisar respostas JSON de chamada de ferramenta, tentar novamente após falhas e manter uma memória com estado da interação, a complexidade da infraestrutura explode. LLMs alucinam argumentos, descartam campos aninhados e quebram a lógica da sua aplicação.

## O Paradigma Vox: Orquestração Integrada e com Segurança de Tipos

Vox foi explicitamente projetado como uma linguagem de programação nativa de IA. Você não precisa de uma biblioteca de orquestração externa para criar um agente, pois Vox gera nativamente esquemas de ferramentas do Model Context Protocol (MCP) e coordena nativamente consultas LLM com estado.

No Vox, o caos dos modelos generativos é contido pelas garantias de zero nulos do compilador (`Result` e `Option`). Você define os limites rígidos; o Vox cuida da infraestrutura.

## Trecho principal: Criando uma ferramenta de agente

Ao declarar uma `tool` simples, o Vox analisa a docstring, os tipos e a estrutura de retorno, transformando sua função em um esquema pronto para execução pelo seu LLM.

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

## Executando o processo

1. Salve o trecho acima em um ponto de entrada como `src/agent.vox`.
2. Compile e execute:

   ```bash
   vox build src/agent.vox
   vox run src/agent.vox
   ```

3. O Vox iniciará o servidor de desenvolvimento. Os endpoints tornam-se imediatamente consultáveis e, se estiver em execução no modo MCP, suas ferramentas de agente são anunciadas automaticamente para descoberta.

## Maturidade e limitações

- **Maturidade:** `beta` para exemplos no formato `tool` — os caminhos do compilador e do registro MCP evoluem; trate os trechos como orientação, não como uma garantia de que todos os campos correspondam aos esquemas distribuídos.
- **IDs de limitação:** [L-001](../../../contracts/journeys/limitations.v1.yaml) (a documentação pode superestimar superfícies MCP parciais), [L-023](../../../contracts/journeys/limitations.v1.yaml) (a paridade do registro de ferramentas MCP é uma manutenção contínua).

## Aprofundamentos

Para realmente escalar horizontalmente esse padrão, veja como o Vox implementa a orquestração de IA por baixo dos panos:

- **[Como fazer: construir agentes de IA e ferramentas MCP](../how-to/how-to-ai-agents.md)**: Explore loops de integração mais complexos.
- **[Exposição MCP da Linguagem Vox](../archive/research-2026-q1/mcp-vox-language-exposure.md)**: SSOT explicando como os decoradores são traduzidos para a especificação MCP JSON-Schema.
- **[Protocolo Antialucinação Socrates](../adr/005-socrates-anti-hallucination-ssot.md)**: Como o Vox avalia e rejeita saídas de agente formadas incorretamente antes que atinjam seu loop de execução.
