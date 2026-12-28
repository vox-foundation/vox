---
title: "Como fazer: Teste sua lógica"
description: "Escreva casos de teste automatizados usando Vox."
category: "How-To Guides"
status: "current"
training_eligible: true

schema_type: "HowTo"
---
# Como fazer: Teste sua lógica

Aprenda a escrever e executar testes automatizados para sua aplicação Vox usando o executor de testes integrado.

## 1. Escrevendo testes unitários

Use o decorador `@test` para marcar funções como casos de teste. Essas funções podem ser executadas com o comando `vox test`.

```vox
@test 
fn test_addition() to Unit {
    assert(1 + 1 is 2)
}
```

## 2. Auxiliares de configuração manuais (Fixtures)

Em vez de mágica em nível de linguagem, Vox incentiva funções simples e diretas para a lógica de configuração que pode ser reutilizada entre casos de teste.

```vox
type TestFixture {
    seed_value: int
}

fn setup_mock_db() to TestFixture {
    return { seed_value: 1 }
}

@test
fn test_query() to Unit {
    let db_ctx = setup_mock_db()
    assert(db_ctx.seed_value is 1)
}
```

> [!WARNING]
> Os decoradores históricos `@fixture` e `@mock` são considerados aspiracionais. Em vez disso, use funções auxiliares padrão para a configuração de estado.

## 3. Escrita de propriedades com `@forall`

O Vox oferece suporte a testes baseados em propriedades. O executor de testes gerará entradas aleatórias para sua função a fim de encontrar casos extremos em que suas asserções falham.

```vox
@forall
fn test_addition_commutative(a: int, b: int) to Unit {
    assert(a + b is b + a)
}
```

## 4. Fuzzing com `@fuzz`

Para testes mais aprofundados de segurança e estabilidade, o decorador `@fuzz` usa o fuzzer nativo baseado em LLVM do projeto para explorar caminhos de execução ilegais.

```vox
@fuzz
fn fuzz_parser(input: str) to Unit {
    let _result = std.json.parse(input) // Fuzzer tries to crash this
}
```

## 5. Execução de testes e formato de saída

Use o comando `vox test` para executar sua suíte.

```bash
vox test src/
```

**Exemplo de saída**:
```text
[PASS] tests::test_addition (1.2ms)
[PASS] tests::test_addition_commutative (100 iterations)
[FAIL] tests::fuzz_parser
       > Reason: Panic at core.vox:120 (division by zero)
       > Input: "{"a": 0}"
```

## Resumo
- Use `@test` para testes unitários padrão.
- Use `@forall` para validação de dados baseada em propriedades.
- Use `@fuzz` para testes de segurança e resiliência a falhas.
- Escreva funções padrão que sirvam explicitamente como setups, fixtures e mocks.
- Execute `vox test <path>` para executar blocos marcados com `@test`.

## Relacionados
- [Referência da CLI](../reference/cli.md) — flags e configuração do `vox test`.
- [Fluxos de trabalho duráveis](../tutorials/tut-workflow-durability.md) — Entendendo fluxos de trabalho testáveis.
