---
title: "Tutorial: Atores Persistentes e Estado"
description: "Domine a concorrência com estado em Vox. Aprenda a definir, iniciar e persistir o estado de atores entre reinicializações do sistema."
category: "Tutorials"
status: "current"
sort_order: 4
topic: "actor-runtime"
domain: "runtime"
authorship: "llm-assisted"
authorship_model: "claude-opus-4-6"
schema_type: "HowTo"
---

# Tutorial: Atores Persistentes e Estado

<!-- kb:summary -->
Explica a concorrência com estado em Vox usando atores isolados respaldados por checkpoints duráveis de runtime (`state_load` e `state_save`). Percorre manipuladores de mensagens de atores isolados, padrões de mensagens assíncronas não bloqueantes, esperas de requisição-resposta e como `vox build` rebaixa declarações de atores em tarefas `tokio::spawn` e structs Rust tipadas `<Actor>State` sobre `vox_actor_runtime`.
<!-- /kb:summary -->

No Vox, **Atores** são a unidade principal de concorrência com estado. Diferentemente de funções padrão, um ator tem **identidade** e **estado privado**. Este tutorial mostra passo a passo como construir um contador persistente que sobrevive a uma falha do sistema.

## 1. Definindo o ator

Um ator é definido com a palavra-chave `actor`. Seu estado interno é privado e acessível apenas por meio de manipuladores de mensagens.

```vox
fn Counter_increment(current: int) to int {
    let count = current + 1
    print("Count is " + count)
    return count
}
```

*Fonte: examples/golden/ref_actors.vox*

## 2. Criação e Identidade

Para usar um ator, você deve fazer **spawn** dele. Isso retorna um `ActorRef`, que atua como uma capacidade para enviar mensagens.

```vox
fn GlobalCounter_Increment(cur: int, amount: int) to int {
    return cur + amount
}

fn GlobalCounter_Get(cur: int) to int {
    return cur
}

fn demo_actors() to int {
    // Increment the counter by 5
    let next = GlobalCounter_Increment(0, 5)

    // Retrieve the current value
    let val = GlobalCounter_Get(next)

    return val
}
```

## 3. O ciclo de vida: persistência em ação

Os atores Vox não ficam apenas em memória. Ao usar `state_load` e `state_save`, você vincula a vida do ator ao **runtime durável**.

1. **Spawn**: O ator é criado no registro de caixas de correio do runtime.
2. **Tratar**: Uma mensagem chega, `state_load` busca o valor mais recente do armazenamento SQLite/Codex local.
3. **Salvar**: `state_save` garante que, mesmo que você encerre o processo com `kill -9`, o valor estará seguro.
4. **Reinício**: Quando o processo é retomado e o ator é recriado ou endereçado pelo seu ID estável, ele continua exatamente de onde parou.

## 4. Padrões: Comunicação entre Atores

Os atores podem conversar entre si. Como cada ator tem sua própria caixa de mensagens, eles processam mensagens **sequencialmente**, mas executam em **paralelo** com outros atores.

```vox
fn LoggerActor_Log(msg: str) {
    print("[LOG]: " + msg)
}

fn WorkerActor_DoWork() {
    // Delegate logging to another actor
    LoggerActor_Log("Starting work...")
}
```

## 5. Nos Bastidores: Como os Atores são Compilados

Quando você executa `vox build`, o compilador rebaixa as declarações de ator para código de backend Rust estruturado (`crates/vox-codegen/src/codegen_rust/emit/workflow.rs`). `emit_actor_state_structs` gera uma struct de estado privada (`<Actor>State`), e `emit_fn_with_actor_handlers` emite funções manipuladoras que recebem `state: &mut <Actor>State`. A coordenação de runtime é roteada por `vox_actor_runtime`:

| Construção Vox | Equivalente em Rust compilado |
| :--- | :--- |
| `actor X` | `struct XState` + funções handler que recebem `&mut XState` |
| `state count: int` | Campo de struct em `XState` |
| `spawn X()` | `tokio::spawn` + registro da caixa de correio da tarefa |
| `ref.send msg()` | `mpsc::Sender::send` / `SubscriptionManager` |
| `await ref.get()` | Requisição/resposta via canal de runtime |
| `state_load(key)` | `Codex::get_actor_state(actor_id, key)` |
| `state_save(key, v)` | `Codex::put_actor_state(actor_id, key, v)` |

## 6. Lista de verificação resumida

- [x] **Isolamento**: O estado nunca é compartilhado; apenas mensagens passam entre atores.
- [x] **Persistência**: Use `state_load`/`state_save` para estado durável.
- [x] **Concorrência**: Use `spawn` para criar unidades de trabalho independentes.
- [x] **Não bloqueante**: Use `send` para notificação assíncrona.
- [x] **Requisição-Resposta**: Use `await ref.handler()` para chamadas síncronas.

---

**Próximos Passos**:
- [Durabilidade de fluxo de trabalho](tut-workflow-durability.md) — Orquestre processos complexos, de várias etapas e de longa duração.
- [Explicação de Atores e Fluxos de Trabalho](../explanation/expl-actors-workflows.md) — Aprofundamento na teoria.
- [Pesquisa Profunda e Publicação Scientia](tut-deep-research-and-scientia.mdx) — Aplique orquestração durável de atores/fluxos de trabalho à pesquisa verificável em múltiplas ondas.
- [Gerenciando bases de conhecimento e OpenWiki autorreparável](tut-knowledgebase-and-openwiki.mdx) — Documente automaticamente pipelines de ator/fluxo de trabalho em hubs OpenWiki da Camada 5.
- [Referência da CLI: vox run](../reference/cli.md#vox-run-file----args) — Execute suas aplicações baseadas em atores.


