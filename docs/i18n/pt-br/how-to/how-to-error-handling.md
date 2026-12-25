---
title: "Como fazer: Tratar erros de forma elegante"
description: "Aprenda as melhores práticas de gerenciamento de erros no Vox para criar aplicações robustas."
category: "How-To Guides"
status: "current"
training_eligible: true

schema_type: "HowTo"
---
# Como fazer: tratar erros de forma graciosa

Aprenda as melhores práticas de gerenciamento de erros em Vox para criar aplicações robustas e tolerantes a falhas.

## 1. O tipo `Result`

Vox usa o tipo funcional `Result[T, E]` para operações que podem falhar, em vez de exceções padrão.

```vox
fn find_user(id: str) to Result[str] {
    if id is "" {
        return Error("Invalid ID")
    }
    return Ok(id)
}
```

## 2. Usando o operador `?`

O operador `?` oferece propagação ergonômica de erros. Se uma expressão for avaliada como `Error`, a função que a envolve retorna esse erro imediatamente.

```vox
fn process_order(id: str) to Result[bool] {
    let user = find_user(id)?
    // `check_balance` might also return a Result
    // let balance = check_balance(user)?
    return Ok(true)
}
```

## 3. Tratamento de Erros

O Vox permite tratar tipos `Result` diretamente usando correspondência de padrões exaustiva. (A exibição de erros na UI é abordada no tutorial de ilhas).

```vox
fn describe_user(id: str) to str {
    let result = find_user(id)

    return match result {
        Ok(user)   => "Found: " + user
        Error(msg) => "Failed: " + msg
    }
}
```

## 4. Convertendo erros com `Result[T, E]`

Você pode transformar resultados usando correspondência de padrões explícita ou wrappers auxiliares.

```vox
fn get_user_name(id: str) to Result[str] {
    return match find_user(id) {
        Ok(user) => Ok(user)
        Error(e) => Error("User fetch failed: " + e)
    }
}
```

## 5. Pré-condições com `@require`

Para segurança de invariantes (asserções que devem ser verdadeiras antes de construir um valor), use o decorador `@require` na função construtora.

```vox
type Adult {
    name: str
    age: int
}

@require(age >= 18)
fn create_adult(name: str, age: int) to Adult {
    return { name: name, age: age }
}
```

Se a condição falhar durante a instanciação, um pânico é disparado (ou um erro é retornado se usado em um contexto de construtor falível).

---

## Boas práticas

1. **Exponha resultados cedo**: Sempre exponha o tipo `Result` em vez de tentar chamar `unwrap()` ou entrar em pânico em rotas web de produção.
2. **Contextualize erros**: Use `.map_err()` para adicionar contexto a erros de baixo nível (por exemplo, "Erro de banco de dados" -> "Falha ao salvar o usuário").
3. **Use `?` para fluxo**: O operador `?` é a forma preferida de manter um "caminho feliz" ao lidar com a falibilidade.

---

## Resumo
- Use `Result` para operações que podem falhar de forma controlada.
- Use `?` para propagar `Error` facilmente pela pilha de chamadas.
- Use correspondência de padrões com blocos `match` para desempacotar e inspecionar as ramificações com segurança.

## Relacionados
- [Sintaxe da linguagem](../reference/ref-syntax.md) — Sintaxe para `match` e `?`.
- [Fluxos de Trabalho Duráveis](../tutorials/tut-workflow-durability.md) — Recuperação automática de erros em tarefas de longa duração.
