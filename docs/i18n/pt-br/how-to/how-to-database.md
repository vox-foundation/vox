---
title: "Guia prático: A camada de banco de dados"
description: "Como realizar operações CRUD, consultas com segurança de tipos e indexação usando a camada de banco de dados integrada do Vox."
category: "How-To Guides"
status: "current"
training_eligible: true

schema_type: "HowTo"
---

# Guia prático: usar a camada de banco de dados

O Vox utiliza um paradigma de armazenamento unificado conhecido como Codex, que compila em esquemas de banco de dados SQLite com segurança de tipos e structs Rust. Você nunca precisa escrever migrações brutas; elas são derivadas deterministicamente das suas estruturas de arquivos.

## Definindo uma Tabela

Qualquer struct de tipo declarada com a palavra-chave `table` torna-se uma entidade persistente de banco de dados.

```vox
table Note {
    title: str
    content: str
}
```

### Indexação para Desempenho

Para acelerar buscas em grandes conjuntos de dados, use a palavra-chave `index`. O Vox determina o mecanismo de armazenamento ideal (B-Tree ou Hash) e gera o SQL automaticamente.

```vox
table Team {
    name: str
}

table User {
    email: str
    team_id: Id[Team]
}

// Index: speeds up email lookups
index User.unique_email on (email)

// Composite index: speeds up filtered team lookups
index User.by_team on (team_id, email)
```

> [!TIP]
> Sempre indexe chaves estrangeiras (como `Id[T]`) se você planeja filtrar ou fazer join por elas com frequência.

## Acessadores CRUD básicos

O módulo integrado `db` usa geração de código para injetar acessadores estaticamente tipados para todos os seus tipos `table`.

- **Criar**:
  ```vox
  table Task {
      title: str
      done: bool
      priority: int
      owner: str
  }

  mutation create_task() to Result[int] {
      let new_id = db.Task.insert({
          title: "Clean desk",
          done: false,
          priority: 1,
          owner: "alice"
      })?
      return Ok(new_id)
  }
  ```
- **Leitura**:
  ```vox
  query read_task(task_id: int) to Result[str] {
      let found = db.Task.find(task_id)?
      return match found {
          Some(t) => Ok(t.title)
          None    => Ok("Not found")
      }
  }
  ```
- **Atualização**:
  ```vox
  mutation mark_task_done(task_id: int) to Result[Unit] {
      db.Task.update(task_id, {
          title: "Clean desk",
          done: true,
          priority: 1,
          owner: "alice"
      })?
      return Ok(Unit)
  }
  ```
- **Excluir**:
  ```vox
  mutation remove_task(task_id: int) to Result[Unit] {
      db.Task.delete(task_id)?
      return Ok(Unit)
  }
  ```

## Filtragem avançada

Em vez de interpolação bruta de strings, use a consulta literal exata do Vox para evitar ataques de injeção.

// Buscar parâmetros simples de correspondência exata
```vox
query tasks_for_alice() to Result[int] {
    let alice_tasks = db.Task.filter({ owner: "alice" })?
    return Ok(len(alice_tasks))
}
```

// Consultas avançadas de predicado-objeto
```vox
query urgent_open_tasks() to Result[int] {
    let urgent_tasks = db.Task.where({ priority: 10, done: false })?
    return Ok(len(urgent_tasks))
}
```

### Encadeamento de Consultas

Você pode aplicar limites, ordenação por múltiplos campos e selecionar projeções de campos específicos por encadeamento.

```vox
query top_priority_feed() to Result[int] {
    let feed = db.Task.where({ done: false }).order_by("priority", "desc").limit(10)?
    return Ok(len(feed))
}
```

## Protegendo leituras/escritas com `query` e `mutation`

Por segurança, você raramente deve expor chamadas `db.*` diretamente a ilhas de UI ou agentes. Em vez disso, envolva suas interações com o banco de dados em funções `query` (somente leitura) e `mutation` (com escrita habilitada).

O compilador verifica se uma função `query` não contém operações `.insert`, `.update` ou `.delete`.

### Integridade transacional com `mutation`

Toda função declarada com `mutation` é automaticamente envolvida em uma transação de banco de dados. Se a função retornar um `Error` ou entrar em pânico, a transação é revertida.

```vox
table Account {
    balance: int
}

mutation transfer_funds(from_id: int, to_id: int, amount: int) to Result[Unit] {
    db.Account.update(from_id, { balance: 100 - amount })?
    db.Account.update(to_id, { balance: 100 + amount })?
    return Ok(Unit)
}
```

Nos bastidores, isso usa `Codex::transaction` para garantir a conformidade ACID em todo o SQLite local ou na malha distribuída do Turso.


## Contando e agregando linhas

Em vez de recorrer a SQL bruto (que o validador HIR rejeita para evitar injeção e desvio de esquema), use auxiliares de coleção tipados como `.count()` ou `.all()`:

```vox
query total_task_count() to Result[int] {
    let total = db.Task.count()?
    return Ok(total)
}
```

## Uma nota sobre o Codex

Ao executar `vox-run`, a fonte de dados subjacente é o Local Codex Store (um mecanismo SQLite embutido em disco). Para orquestração corporativa e malhas de GPU Populi, o banco de dados é promovido dinamicamente e de forma transparente para clusters de sincronização em nuvem do Turso, sem exigir nenhuma alteração nas suas definições de esquema `.vox`!

---

**Tópicos relacionados**:
- [Referência: Superfície do Banco de Dados](../reference/ref-db-surface.md)
- [Tutorial: Seu primeiro app](../tutorials/tut-first-app.md)
