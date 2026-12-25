---
title: "Como fazer: Criar agentes de IA e ferramentas MCP"
description: "Expanda sua lógica Vox em ferramentas reutilizáveis para assistentes de IA, conecte agentes à Base de Conhecimento Federada do Vox e defina capacidades MCP."
category: "How-To Guides"
status: "current"
topic: "mcp-tools"
domain: "orchestration"
authorship: "llm-assisted"
authorship_model: "claude-opus-4-6"
schema_type: "HowTo"
keywords: ["MCP tools Vox", "AI agents tutorial", "Model Context Protocol programming", "build AI agents Rust"]
---

# Como fazer: construir agentes de IA e ferramentas MCP

<!-- kb:summary -->
Orienta desenvolvedores a expor funções tipadas do Vox como ferramentas do Model Context Protocol (MCP) usando a palavra-chave `tool`, compor a orquestração de agentes com guardrails `@require`, verificar endpoints via HTTP/MCP e conectar agentes à Base de Conhecimento Federada de 3 camadas do Vox (`vox_kb_search`, `vox_kb_cite`, `vox_repo_query_text`) e a pipelines OpenWiki com autorrecuperação.
<!-- /kb:summary -->

Vox é uma linguagem nativa de IA, o que significa que ela faz a ponte entre a lógica de negócios de alto nível e o Model Context Protocol (MCP) sem código de cola. Qualquer função Vox pode se tornar uma ferramenta MCP com uma única palavra-chave.

## 1. Criando ferramentas MCP

Qualquer função Vox pode ser exportada como uma ferramenta MCP usando a palavra-chave `tool`.

```vox
tool "Calculate the sum of two integers" sum(a: int, b: int) to int {
    return a + b
}
```

### Comparação com outras abordagens:
- **Segurança de Tipos**: Se sua função retornar um `Result[T, E]`, o Vox cuida do mapeamento da resposta de erro MCP para você.
- **Configuração Zero**: Sem manifestos para manter. A declaração `tool` é o manifesto.
- **Descoberta Automática**: As ferramentas são descobertas automaticamente pelo `vox-orchestrator` durante o desenvolvimento.

---

## 2. Definindo papéis de agentes

> [!NOTE]
> A declaração `agent` está marcada como tombstone — ela não faz parte da gramática ativa. Em vez disso, defina o comportamento do agente como uma função simples e exponha capacidades via declarações `tool`/`resource` para descoberta MCP.

```vox
fn assistant_greet(name: str) to str {
    return "Hello " + name + ", how can I assist you today?"
}
```

### Compondo o Comportamento do Agente
Como não há uma construção dedicada para agentes, os "handoffs" entre funções semelhantes a agentes são apenas chamadas de função comuns ou invocações de ferramentas MCP orquestradas por `vox-orchestrator`.

---

## 3. Descoberta e execução de ferramentas

Para expor suas ferramentas a um assistente de IA local (como Claude Desktop ou Cursor):

1. **Execute o servidor MCP**:
   ```bash
   vox run src/main.vox
   ```
2. **Observar Logs**: O orquestrador listará todas as ferramentas e recursos registrados.
3. **Conectar**: Adicione o endpoint gerado ao seu `claude_desktop_config.json`.

---

## 4. Testando suas ferramentas

Nunca adivinhe se uma ferramenta funciona. Verifique o registro de ferramentas e a paridade de superfície em relação ao servidor gerado usando `vox ci mcp-vox-surface-parity`.

```bash
# Test the 'search_docs' endpoint manually using standard tools
curl -X POST http://localhost:8080/api/tools/search_docs -d '{"query": "actors"}'
```

---

## 5. Segurança e Limites

Por padrão, uma `tool` tem as mesmas permissões que o seu binário Vox compilado. Use o decorador `@require` para adicionar proteções em runtime:

```vox
table User {
    name: str
}

tool "Delete user data"
@require(auth.is_admin(caller))
delete_data(id: Id[User]) to Result[str] {
    db.User.delete(id)
    return Ok("deleted")
}
```

Se a pré-condição falhar, a ferramenta MCP retorna um erro "Tool execution failed" ao modelo com o motivo específico da violação, impedindo o LLM de tentar ações não autorizadas.

---

## 6. Fundamentando agentes na base de conhecimento federada do Vox e no OpenWiki

Clientes MCP conectados ganham acesso automaticamente às ferramentas integradas de recuperação e inteligência de repositório do Vox (`vox_kb_search`, `vox_kb_cite`, `vox_kb_get`, `vox_repo_query_text` e `vox_repo_status`), permitindo que agentes busquem citações `#Lstart-Lend` ancoradas em linhas em toda a raiz de documentação do repositório (`docs/src/` no Vox) e em `~/.vox/library/` antes de escrever código.

Veja os guias práticos passo a passo:
- [Tutorial: Gerenciando bases de conhecimento, OpenWiki autorreparável e o Doc Studio](../tutorials/tut-knowledgebase-and-openwiki.mdx)
- [Tutorial: Pesquisa Profunda, Verificação Prévia de Conhecimento e Publicação Scientia](../tutorials/tut-deep-research-and-scientia.mdx)

---

**Referência relacionada**:
- [SSOT do Protocolo MCP](../reference/secrets-ssot.md)
- [Blueprint do Loop Agêntico](../explanation/why-vox-for-ai.md)
- [Referência da CLI: vox mcp](../reference/cli.md)


