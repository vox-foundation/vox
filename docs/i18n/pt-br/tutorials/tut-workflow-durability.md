---
title: "Tutorial: Durabilidade do fluxo de trabalho"
description: "Aprenda a criar processos resilientes e de longa duração usando fluxos de trabalho e atividades do Vox apoiados pelo diário durável do VoxDb."
category: "Tutorials"
status: "current"
sort_order: 6
topic: "durable-workflows"
domain: "runtime"
authorship: "llm-assisted"
authorship_model: "claude-opus-4-6"
schema_type: "HowTo"
---
# Tutorial: Durabilidade de Fluxo de Trabalho

<!-- kb:summary -->
Explica como criar processos em segundo plano à prova de falhas e reproduzíveis no Vox usando declarações `activity` e `workflow` com suporte de `VoxDbTracker`. Abrange ordinais de etapa duráveis, design de atividades idempotentes, opções de nova tentativa em blocos `with { ... }`, reprodução determinística entre reinicializações e propagação explícita de erros `Result[T]` com `match`.
<!-- /kb:summary -->

> [!NOTE]

> resultados. `workflow_wait` estaciona com um horário de despertar persistido;
> `workflow_wait_signal` fica suspenso até que o sinal chegue. `with { }` e
> `workflow.version` funcionar. Os wrappers gerados por `vox build` usam o mesmo
> mecanismo `VoxDbTracker` como `vox mens workflow run`. Interp está Estável para
> o subconjunto body-first. Fluxos de trabalho aninhados e malha / `PopuliActivity` são
> não suportado (erro explícito). Veja
> [Durabilidade real de fluxo de trabalho](../architecture/true-workflow-durability-design-2026.md).

Aprenda a criar processos resilientes e de longa duração usando fluxos de trabalho do Vox. Este tutorial explica a abordagem de durabilidade que o Vox oferece hoje: replay interpretado de fluxo de trabalho, IDs de atividade estáveis e atividades idempotentes.

> [!NOTE]
> `vox mens workflow ...` e wrappers Rust gerados compartilham um único motor.
> Chamadas aninhadas de fluxo de trabalho e mesh / `PopuliActivity` permanecem fora do subconjunto.

## 1. O desafio das tarefas de longa duração

Funções assíncronas tradicionais perdem seu estado se o servidor reiniciar ou ocorrer um erro de rede. Os fluxos de trabalho do Vox resolvem isso persistindo o ordinal e a saída de cada atividade concluída em `VoxDbTracker`.

## 2. Definindo um fluxo de trabalho

Use as palavras-chave puras `activity` e `workflow` para descrever orquestração de longa duração com recuperação explícita via `Result[T]`:

```vox
{{#include ../../../examples/golden/getting_started.vox:logic}}
```

Ou combine validação em nível de domínio dentro de um pipeline de verificação reproduzível:

```vox
activity verify_citation_hash(slug: str, hash_hex: str) to Result[str] {
    if len(hash_hex) < 8 {
        return Error("Digest too short for immutable journal")
    }
    return Ok("verified:" + slug + "@" + hash_hex)
}

workflow curate_research_entry(slug: str, hash_hex: str) to str {
    let outcome = verify_citation_hash(slug, hash_hex)
    match outcome {
        Ok(receipt) => "Persisted: " + receipt
        Error(reason) => "Quarantined: " + reason
    }
}
```

O bloco `with` fornece opções de execução para a atividade:
- `retries`: Número de tentativas antes que a etapa do fluxo de trabalho falhe
- `timeout`: Duração máxima permitida para uma única execução
- `initial_backoff`: Atraso antes da primeira nova tentativa

## 3. Como funciona

1. **Rastreamento de etapas**: O runtime interpretado registra o progresso da atividade nas tabelas de rastreamento de fluxo de trabalho do Codex.
2. **Recuperação**: Se o fluxo de trabalho for reiniciado com a mesma identidade de execução, o runtime pula as etapas concluídas com sucesso lendo o resultado delas no diário.
3. **Idempotência**: As atividades ainda devem ser seguras para novas tentativas em caso de tempo limite ou falha. A reexecução durável de etapas não é a mesma coisa que uma garantia universal de execução exatamente uma vez.

## 4. Fluxos de trabalho vs. Tarefas

| Recurso | Tarefa Comum | Fluxo de Trabalho Vox |
|---------|--------------|--------------|
| Sobrevivência | Morre ao reiniciar | Runtime de fluxo de trabalho interpretado retoma as etapas |
| Nova tentativa | `try/catch` manual| Suporte a `with { retries }` |
| Estado | Em memória | Rastreamento durável de etapas |

## 5. Melhores práticas

- **Idempotência**: As atividades devem ser idempotentes, pois podem ser tentadas novamente após uma falha.
- **Determinístico**: A lógica do fluxo de trabalho deve ser determinística. Evite usar `rand()` diretamente no corpo do fluxo de trabalho; use uma atividade em vez disso.
- **IDs de etapa estáveis**: Use valores explícitos de `activity_id` para etapas que você espera retomar com segurança entre reinicializações. `with { id: "..." }` define isso.

---

**Próximos Passos**:
- [Pesquisa Profunda e Publicação Scientia](tut-deep-research-and-scientia.mdx) — Orquestre pipelines de pesquisa em múltiplas ondas e de preparação para o `arXiv.org`.
- [Bases de conhecimento, OpenWiki autorreparável e Doc Studio](tut-knowledgebase-and-openwiki.mdx) — Automatize a sincronização e o reparo de documentação em 5 camadas em todo o seu repositório.
- [Sintaxe da linguagem](../reference/ref-syntax.md) — Explore expressões avançadas de fluxo de trabalho.
- [Primeiro App](tut-first-app.md) — Integre um fluxo de trabalho à sua lista de tarefas.
