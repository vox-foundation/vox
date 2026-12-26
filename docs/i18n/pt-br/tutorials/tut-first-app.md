---
title: "Tutorial: Construindo uma lista de tarefas colaborativa"
description: "Construa um aplicativo de Tarefas full-stack de ponta a ponta com Vox: tabelas de esquema, consultas, mutações, componentes reativos, roteamento e execução ao vivo."
category: "Tutorials"
status: "current"
sort_order: 2
topic: "code-generation"
domain: "language"
authorship: "llm-assisted"
authorship_model: "claude-opus-4-6"
schema_type: "HowTo"
---
# Tutorial: Construindo uma Lista de Tarefas Colaborativa

<!-- kb:summary -->
Tutorial full-stack passo a passo para criar uma aplicação de lista de tarefas persistente em um único módulo `.vox`. Abrange a inicialização de um workspace com `vox init`, a declaração de um esquema `table Task` baseado em SQL, a adição de endpoints `query` e `mutation` com propagação de erros via `Result[str]`, a criação de um `component` de UI reativo com vinculações de rota e a execução de `vox check`, `vox build` e `vox run`.
<!-- /kb:summary -->

Aprenda a construir uma lista de tarefas full-stack em um único arquivo `.vox`: uma `table`, uma `query`, uma `mutation`, um `component` e uma rota.

Comece por aqui após o esboço em [Primeiros passos §2](tut-getting-started.md). A saída lado a lado do compilador é o [passo a passo full-stack](tut-fullstack-walkthrough.mdx). As etapas de instalação estão em [Instalando o Vox](../reference/installation.md).

![Dois laptops compartilhando uma lista de tarefas por meio de um servidor e um banco de dados](../assets/collaborative-task-list.png)

## 1. Inicialização do projeto

Crie um novo diretório e inicialize uma aplicação Vox:

```bash
mkdir vox-task-list
cd vox-task-list
vox init
```

## 2. Defina o modelo de dados

Abra `src/main.vox`. Começaremos definindo o que é uma "Task". Usando a palavra-chave `table`, criamos uma tabela persistente no banco de dados.

```vox
table Task {
    title: str
    done: bool
}
```

## 3. Implemente a lógica do servidor

Em seguida, adicionamos as funções `mutation` e `query` para interagir com o banco de dados.

```vox
query get_tasks() to int {
    return len(db.Task.all())
}

mutation create_task(title: str) to Result[str] {
    db.Task.insert({ title: title, done: false })?
    return Ok("created")
}
```

## 4. Construa a UI

Agora, vamos criar o frontend usando uma declaração `component`. Os componentes Vox usam uma sintaxe semelhante a JSX e são compilados para componentes React/TSX simples consumidos pelo frontend externo.

```vox
component TaskList() {
    view: text() { "Hello Vox" }
}
```

## 5. Conectando tudo

Por fim, mapeamos uma rota para o nosso componente `TaskList`.

```vox
routes {
    "/" to TaskList
}
```

## 6. Compilar e Executar

Compile seu aplicativo e inicie o servidor de desenvolvimento:

```bash
vox check src/main.vox
vox build src/main.vox
vox run src/main.vox
```

Visite `http://localhost:3000` para ver sua lista de tarefas colaborativa em ação!

---

**Próximos passos**:
- [Passo a passo interativo full-stack](tut-fullstack-walkthrough.mdx) — Inspecione a saída gerada em SQL, Axum e React TSX lado a lado.
- [Lista de verificação de checkpoints](tut-first-vox-app-checkpoints.md) — Verifique seu pipeline mínimo de compilação e execução.
- [Fundamentos de Atores](tut-actor-basics.md) — Adicione colaboração em tempo real com estado compartilhado.
- [Fluxos de trabalho duráveis](tut-workflow-durability.md) — Automatize lembretes de tarefas.
- [Gerenciando bases de conhecimento e OpenWiki autorreparável](tut-knowledgebase-and-openwiki.mdx) — Gere hubs OpenWiki de 5 camadas automaticamente a partir do seu esquema e das suas rotas.
- [Pesquisa Profunda e Publicação Scientia](tut-deep-research-and-scientia.mdx) — Conecte benchmarks empíricos ao flywheel de pesquisa para publicação.
