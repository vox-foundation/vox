---
title: "Primeiros Passos: Do Sandbox de 60 Segundos ao Full-Stack & Axis IDE"
description: "Execute seu primeiro programa .vox em 60 segundos, crie um app full-stack em um único arquivo em 5 minutos e inicie o Axis Agent Workbench em 15 minutos."
category: "Tutorials"
status: "current"
sort_order: 1
topic: "language-grammar"
domain: "language"
authorship: "llm-assisted"
authorship_model: "claude-opus-4-6"
schema_type: "HowTo"
keywords: ["Vox installation", "getting started Vox", "AI programming language tutorial", "Rust TypeScript compiler"]
code_anchors:
  - "examples/golden/getting_started.vox"
  - "crates/vox-cli/src/main.rs"
---

# Primeiros passos: do sandbox de 60 segundos ao Full-Stack e ao Axis IDE

<!-- kb:summary -->
Este guia rápido conduz os desenvolvedores pelo Vox em três etapas práticas: primeiro, executando `.vox` imediatamente no playground do compilador no navegador ou no interpretador `vox run` em sandbox, em 60 segundos e sem espera de build; segundo, criando uma aplicação full-stack de arquivo único em 5 minutos combinando declarações `table`, `query`, `mutation`, `server`, `component` e `tool`; e terceiro, compilando a CLI `vox` a partir do código-fonte em 15 minutos para executar diários duráveis de `workflow`/`activity` e iniciar a bancada de trabalho para desktop Vox Axis.
<!-- /kb:summary -->

Escolha a profundidade inicial que corresponde ao que você quer construir agora:

```vox-diagram
graph {
    direction: right
    node T1: "60 Seconds: Zero-Install Playground & vox run"
    node T2: "5 Minutes: Single-File Full-Stack App"
    node T3: "15 Minutes: Source Build, Workflows & Axis GUI"
    T1 -> T2
    T2 -> T3
}
```

---

## 1. Sandbox de 60 segundos sem instalação

Você **não** precisa compilar o workspace Rust para experimentar o Vox. Você pode executar programas `.vox` imediatamente no [Playground Interativo do Compilador `.vox`](../index.mdx#try-it) ou, se `vox` já estiver no seu `PATH`, executar qualquer script `.vox` diretamente no interpretador com sandbox de capacidades (`vox run --interp`).

Crie um único arquivo `hello_tasks.vox`:

```vox
table Task {
    title: str
    done:  bool
}

query count_tasks() to int {
    return len(db.Task.all())
}

tool "Mark a task complete in the database" complete_task(id: Id[Task]) to Result[str] {
    db.Task.delete(id)?
    return Ok("done")
}

mutation seed_and_complete() to Result[str] {
    let id = db.Task.insert({ title: "Run Vox in 60 seconds", done: false })?
    print("Tasks queued: " + str(count_tasks()))
    let status = complete_task(id)?
    print("Tasks remaining: " + str(count_tasks()))
    return Ok(status)
}
```

Execute-o imediatamente no interpretador, sem nenhuma etapa de compilação em Rust:

```bash
vox run --interp hello_tasks.vox
```

O que acontece nessas 22 linhas:
- **`table Task { ... }`** define uma tabela em memória ou Turso/SQLite com uma chave primária tipada (`Id[Task]`).
- **`query count_tasks() to int`** declara uma consulta de banco de dados somente leitura.
- **`tool "..." complete_task(...) to Result[str]`** expõe uma ferramenta do Model Context Protocol (MCP) invocável por IA que retorna `Result[str]` (`Ok` ou `Error`) em vez de lançar exceções ocultas.

---

## 2. Aplicativo Full-Stack de Arquivo Único em 5 Minutos

Esta seção é apenas o esboço: um arquivo, algumas declarações e, depois, `vox check` e `vox run`. A construção da lista de tarefas é [Primeiro Aplicativo Full-Stack](tut-first-app.md). A saída lado a lado em SQL, Axum e React é o [passo a passo full-stack](tut-fullstack-walkthrough.mdx).

Quando estiver pronto para transformar um script em uma aplicação web full-stack (esquema de banco de dados + endpoints HTTP Rust Axum + UI React/TypeScript), crie a estrutura inicial de um projeto:

```bash
vox init my-app
cd my-app
```

Abra `src/main.vox`. Um único arquivo `.vox` declara seu modelo de dados, endpoints do servidor backend, componente de UI reativo e rotas HTTP:

```vox
table Note {
    title: str
    content: str
    created_at: str
}

server add_note(title: str, content: str) to Result[str] {
    return Ok("Added: " + title)
}

server list_notes() to Result[str] {
    return Ok("[]")
}

component App() {
    view: column(raw_class="app") {
        heading(level=1) { "My Vox App" }
        text() { "Edit src/main.vox to get started" }
    }
}

routes {
    "/" to App
}
```

### Como um único arquivo `.vox` é compilado para 4 alvos

![Um arquivo .vox se ramificando em um banco de dados, um servidor e uma interface de navegador](../assets/one-file-three-layers.png)

| Declaração | Finalidade | O que `vox build` emite |
|---|---|---|
| `table Note { ... }` | Fonte única da verdade para os dados | DDL SQLite/Turso + diff de migração + structs de linha tipadas em Rust/TS |
| `server add_note(...)` | Endpoint de escrita no backend | Manipulador de rota tipado em Rust Axum com propagação de erros `Result[T]` |
| `server list_notes()` | Endpoint de leitura do backend | Handler de rota Axum em Rust tipado + cliente fetch em TypeScript gerado |
| `component App()` | UI reativa de navegador | Componente TypeScript / React (`.tsx`) |
| `routes { "/" to App }` | Tabela de roteamento de URL | Vinculações de roteador do cliente e do servidor |

Verifique os tipos e execute sua aplicação:

```bash
vox check src/main.vox
vox run src/main.vox
```

---

## 3. Harness de Agentes, Fluxos de Trabalho Duráveis e GUI do Axis em 15 Minutos

> [!NOTE]
> **Compilando `vox` a partir do código-fonte:** Builds pré-1.0 do workspace compilam o compilador Rust, o orquestrador e os crates de runtime nativo a partir do código-fonte (`rust-toolchain.toml` fixa o canal Rust do workspace). Consulte [Instalando o Vox](../reference/installation.md) para ver os pré-requisitos da plataforma.

### Passo 1: Instale e depois verifique

Instale a partir do código-fonte com [Instalando o Vox](../reference/installation.md#quick-install-from-source). Os mesmos comandos de clone e `cargo install` estão no [README do repositório](https://github.com/vox-foundation/vox#trying-it). Este tutorial não os repete. Em seguida, confirme a toolchain:

```bash
vox doctor
```

### Passo 2: Adicione um fluxo de trabalho durável e seguro contra falhas

Diferentemente de funções comuns que perdem o estado se um servidor reiniciar no meio de uma requisição, os blocos `activity` e `workflow` registram em diário cada ordinal de etapa no SQLite/Turso para que execuções interrompidas sejam reproduzidas de forma determinística:

```vox
activity charge_card(amount_cents: int) to Result[str] {
    if amount_cents > 50000 {
        return Error("Amount exceeds single-charge limit")
    }
    return Ok("tx_verified_9001")
}

workflow process_subscription(amount_cents: int) to str {
    let res = charge_card(amount_cents)
    match res {
        Ok(tx) => "Charged receipt: " + tx
        Error(reason) => "Declined: " + reason
    }
}
```

### Passo 3: Inicie o Vox Axis Desktop Workbench

Inicie o daemon do orquestrador e abra o [Vox Axis Desktop Workbench](../how-to/how-to-axis-workbench.md) (`vox-gui`) para inspecionar chamadas de ferramenta MCP ao vivo, os controles de postura de risco/embreagem do Loquela (`Alt+1..4`), o Multi-Format Doc Studio não modal (`Read | Split | Edit`) e o Atlas de Arquitetura 3D `VRBS ROMA`:

```bash
cargo run -p vox-gui
```

![Doc Studio não modal acoplado à direita, ao lado da visualização da Base de Conhecimento de Memória no Vox Axis](../assets/axis/doc-reader-arcane.webp)

### Etapa 4: Consulte sua base de conhecimento, o OpenWiki e o loop de pesquisa aprofundada

Assim que o Vox estiver em execução no seu projeto (ou em qualquer repositório brownfield em Rust, TypeScript, Python ou Go integrado via `vox repo init`), você pode pesquisar sua KB Federada de 3 camadas, gerar uma OpenWiki autorreparável de 5 camadas ou executar uma síntese profunda auditada por citações:

```bash
vox kb status
vox ci wiki-sync --polyglot --status
vox research run "How do Vox durable workflows journal activity steps?" --lane fast --json
```

## Próximos passos

Cada link é responsável por uma tarefa. Permaneça nessa página para realizá-la.

- **[Pesquisa Profunda, Verificação Prévia e Publicação Scientia](tut-deep-research-and-scientia.mdx)** — estruture investigações com arquétipos estatísticos, direcione o `+1 Wave Refinement`, delimite o escopo de `Index Now` vs. quarentena e prepare pacotes `arXiv.org` de 7 etapas.
- **[Bases de conhecimento, OpenWiki com autorrecuperação e Doc Studio](tut-knowledgebase-and-openwiki.mdx)** — federe `vox_baseline` + `~/.vox/library/` + `docs/wiki/`, gere hubs OpenWiki de 5 camadas com auto-fences protegidas, execute autorrecuperação Tier-1/Tier-2 e crie documentação multiformato.
- **[Primeiro App Full-Stack](tut-first-app.md)** — preencha a lista de tarefas: mutações, componente e rota.
- **[Guia Interativo Full-Stack](tut-fullstack-walkthrough.mdx)** — compare um arquivo `.vox` com o SQL, Axum e React que ele emite.
- **[UI com chamadas de view VUV](tut-ui-integration.md)** — componha árvores de `component`, iteração e kwargs de estilo tipados.
- **[Usar um componente React a partir do Vox](use-a-react-component-from-vox.md)** — importar um componente React existente.
- **[Atores](tut-actor-basics.md)** — atores persistentes e identidade.
- **[Fluxos de Trabalho Duráveis](tut-workflow-durability.md)** — atividades reexecutáveis, temporizadores e recuperação de falhas. O fluxo de trabalho curto na seção 3 não é essa lição.
- **[Vox Axis Desktop Workbench](../how-to/how-to-axis-workbench.md)** — Controles de postura do Loquela, fixações `@kb`, Doc Dock não modal e layout de painéis.
- **Adaptadores publicados** — [Qwen3 0.6B](https://huggingface.co/vox-foundation/vox-mens-qwen3-0.6b), [1.7B](https://huggingface.co/vox-foundation/vox-mens-qwen3-1.7b), [4B](https://huggingface.co/vox-foundation/vox-mens-qwen3-4b) e o [índice](https://huggingface.co/vox-foundation/vox-mens-index). `vox mens hub download --repo vox-foundation/vox-mens-qwen3-4b --output-dir <dir>` busca um card quando `vox-ml-cli` é compilado com `mens-hf-hub`. O adaptador 8B não é público.
- **[Referência de Sintaxe da Linguagem](../reference/ref-syntax.md)** — tipos, correspondência de padrões e decoradores.
