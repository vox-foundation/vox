---
title: "Como fazer: testando a integração"
description: "Como estruturar testes para funções, fluxos de trabalho e UI do Vox usando o framework de testes integrado."
category: "How-To Guides"
status: "current"
training_eligible: true

schema_type: "HowTo"
---

# Guia prático: Testando a integração

Os testes no Vox concentram-se em testes unitários e testes de integração delimitados usando o decorador `@test` (consulte [Como Fazer: Testes Unitários](how-to-unit-test.md) para ver a estrutura básica de um teste unitário). Observe que os recursos legados `@mock` e `@fixture` foram removidos ou colocados no escopo aspiracional para a v0.3.

## Estruturando um teste

Qualquer função anotada com `@test` será executada durante uma invocação de `vox test`. O recurso integrado global `assert` é usado para avaliar condições.

```vox
fn calculate_total(subtotal: int, tax: int) to int {
    return subtotal + tax
}

@test
fn test_calculate_total() to Unit {
    let result = calculate_total(100, 10)
    assert(result is 110)
}
```

## Testando retornos `Result`

Ao testar funções que retornam `Result[T, E]`, você normalmente usa `match` para verificar o ramo de execução correto.

```vox
table Task {
    title: str
    owner: str
}

@test
fn test_database_insert_validation() to Unit {
    let invalid_data = { title: "", owner: "alice" }
    
    // Assuming db.Task.insert has a length requirement on title
    match db.Task.insert(invalid_data) {
        Ok(_) => assert(false) // Should fail
        Error(_) => assert(true) // Expected
    }
}
```

## Testando fluxos de trabalho assíncronos

Fluxos de trabalho e Atividades são avaliados de forma sequencial e síncrona da perspectiva do testador, porque o contexto de execução fica bloqueado até que o fluxo de trabalho seja concluído ou atinja um limite de checkpoint.

```vox
workflow process_order(customer: str, amount: int) to Result[str] {
    if amount <= 0 {
        return Error("Invalid amount")
    }
    return Ok("tx_" + customer)
}

@test
fn test_order_workflow() to Unit {
    // Run the workflow natively
    let result = process_order("alice", 500)

    match result {
        Ok(tx) => assert(len(tx) > 0)
        Error(_) => assert(false)
    }
}
```

## Executando testes

Execute all tests in the workspace {

```bash
vox test
```

Execute testes direcionados a um módulo específico:

```bash
vox test src/domain/tasks.vox
```

Você pode visualizar as falhas específicas por meio dos rastreamentos de pilha de erro padrão emitidos pelo pipeline do compilador V0.3.
