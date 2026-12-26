---
title: "Jornada: Dados Full-Stack em um Único Arquivo"
description: "Como entregar um modelo de banco de dados e um componente de UI sem escrever uma camada de API separada no Vox."
category: "Getting Started"
sort_order: 3

schema_type: "HowTo"
---

# Jornada: Dados Full-Stack em um Único Arquivo

## O Imposto da Duplicação no Desenvolvimento Web Moderno

Para criar uma simples "Lista de tarefas" ou exibir um registro de banco de dados na maioria dos aplicativos modernos, você precisa duplicar a estrutura de dados em três camadas distintas:

1. **O banco de dados**: Uma migração SQL ou esquema Prisma (`table tasks...`).
2. **O ORM do backend**: A lógica de estrutura que faz a ponte entre o banco de dados e a lógica (por exemplo, uma struct Rust).
3. **A Camada de API**: Um endpoint HTTP Express/Axum para serializar a struct em JSON.
4. **O Frontend**: Uma `interface Task { id: string, title: string }` em TypeScript espelhando a saída da consulta.

Isso causa atrito extremo quando um único campo muda, quebrando APIs e forçando os desenvolvedores a alternar entre cinco arquivos para o menor ajuste de dados.

## O Paradigma Vox: Sem Camada de API

O Vox permite que você declare isso a partir de uma única fonte da verdade. Uma definição `table` é compilada na struct Rust correta e nos bindings do SQLite. Uma função `server`/`query`/`mutation` cria um handler Axum *e* o cliente de serialização TypeScript correspondente (`vox-client.ts`). Uma declaração `component` então chama diretamente a função do servidor como se fosse nativa do cliente React.

Você evita escrever boilerplate. A sincronização de estado e a verificação de tipos ocorrem com segurança em toda a stack vertical em tempo de compilação.

## Trecho principal: a fatia vertical

Abaixo estão um frontend React e um backend Rust completos e funcionais em um único arquivo `.vox`.

```vox
// 1. DDL & Struct defined once entirely.
table Task {
    title: str
    done: bool
    owner: str
}

// 2. Server query and mutation automatically generated. Typed args enforce contract.
query list_tasks() to int {
    return len(db.Task.all())
}

mutation create_task(title: str, owner: str) to Result[str] {
    db.Task.insert({ title: title, done: false, owner: owner })?
    return Ok("created")
}

// 3. UI logic emitted as a plain React component (TSX) for the external frontend.
component TaskList() {
    state count: int = 0
    view: column(gap=2) {
        text() { "Tasks" }
    }
}

// Server Side Routing mapped directly to the UI elements.
routes {
    "/" to TaskList
}
```

## Executando o processo

1. Coloque o código em `src/main.vox`.
2. Inicialize e execute:

   ```bash
   vox build src/main.vox -o dist
   vox run src/main.vox
   ```

3. O Vox compilará instantaneamente o tipo `Task` em uma struct Rust, criará a tabela SQLite automaticamente via Codex, iniciará o servidor Axum e compilará o bundle React.

## Maturidade e limitações

- **Maturidade:** `beta` — a stack web e os bindings do Codex são superfícies de desenvolvimento ativo; verifique em relação aos exemplos golden para a versão do seu compilador.
- **IDs de limitação:** [L-021](../../../contracts/journeys/limitations.v1.yaml) (armazenamentos locais do workspace vs. canônicos do Codex podem divergir se os caminhos de ambiente estiverem definidos incorretamente).

## Aprofundamentos

Para examinar como o compilador lida com isso de forma transparente:

- **[Detalhes da Arquitetura do Compilador](../explanation/expl-architecture.md)**
- **[ADR 010 — TanStack como a espinha dorsal web do Vox](../adr/010-tanstack-web-spine.md)**: Por que os componentes React gerados pelo Vox usam o TanStack Query por baixo dos panos para manter o estado reativo sem telas de carregamento.
- **[Plano de Interoperabilidade de Frontend Externo 2026](../architecture/external-frontend-interop-plan-2026.md)**: Como um aplicativo React externo importa componentes emitidos pelo Vox e chama endpoints do Vox por meio do `vox-client.ts` gerado.
- **[Explicação: Arquitetura Web do Vox e Interoperabilidade com TypeScript](../reference/vox-web-stack.md)**: SSOT explicando os limites de compilação entre a AST do Vox e a emissão de arquivos `.tsx`.
