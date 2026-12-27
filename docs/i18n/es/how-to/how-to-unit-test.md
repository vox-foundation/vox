---
title: "Guía práctica: prueba tu lógica"
description: "Escribe casos de prueba automatizados usando Vox."
category: "How-To Guides"
status: "current"
training_eligible: true

schema_type: "HowTo"
---
# Guía práctica: Prueba tu lógica

Aprende a escribir y ejecutar pruebas automatizadas para tu aplicación Vox usando el ejecutor de pruebas integrado.

## 1. Escritura de pruebas unitarias

Usa el decorador `@test` para marcar funciones como casos de prueba. Estas funciones se pueden ejecutar con el comando `vox test`.

```vox
@test 
fn test_addition() to Unit {
    assert(1 + 1 is 2)
}
```

## 2. Auxiliares de configuración escritos a mano (fixtures)

En lugar de magia a nivel del lenguaje, Vox fomenta el uso de funciones simples y normales para la lógica de configuración que se puede reutilizar en distintos casos de prueba.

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
> Los decoradores históricos `@fixture` y `@mock` se consideran aspiracionales. En su lugar, utiliza funciones auxiliares estándar para configurar el estado.

## 3. Escritura de propiedades con `@forall`

Vox admite pruebas basadas en propiedades. El ejecutor de pruebas generará entradas aleatorias para tu función con el fin de encontrar casos límite en los que fallen tus aserciones.

```vox
@forall
fn test_addition_commutative(a: int, b: int) to Unit {
    assert(a + b is b + a)
}
```

## 4. Fuzzing con `@fuzz`

Para pruebas de seguridad y estabilidad más profundas, el decorador `@fuzz` utiliza el fuzzer nativo basado en LLVM del proyecto para explorar rutas de ejecución ilegales.

```vox
@fuzz
fn fuzz_parser(input: str) to Unit {
    let _result = std.json.parse(input) // Fuzzer tries to crash this
}
```

## 5. Ejecución de pruebas y formato de salida

Usa el comando `vox test` para ejecutar tu suite.

```bash
vox test src/
```

**Ejemplo de salida**:
```text
[PASS] tests::test_addition (1.2ms)
[PASS] tests::test_addition_commutative (100 iterations)
[FAIL] tests::fuzz_parser
       > Reason: Panic at core.vox:120 (division by zero)
       > Input: "{"a": 0}"
```

## Resumen
- Usa `@test` para pruebas unitarias estándar.
- Usa `@forall` para la validación de datos basada en propiedades.
- Usa `@fuzz` para pruebas de seguridad y resiliencia ante caídas.
- Escribe explícitamente funciones estándar que sirvan como configuraciones, fixtures y mocks.
- Ejecuta `vox test <path>` para ejecutar bloques etiquetados con `@test`.

## Relacionado
- [Referencia de la CLI](../reference/cli.md) — opciones y configuración de `vox test`.
- [Flujos de trabajo duraderos](../tutorials/tut-workflow-durability.md) — Comprender los flujos de trabajo comprobables.
