---
title: "Guía práctica: Pruebas de integración"
description: "Cómo estructurar pruebas para funciones, flujos de trabajo e interfaz de usuario de Vox usando el framework de pruebas integrado."
category: "How-To Guides"
status: "current"
training_eligible: true

schema_type: "HowTo"
---

# Guía práctica: Integración de pruebas

Las pruebas en Vox se centran en pruebas unitarias y pruebas de integración acotadas mediante el decorador `@test` (consulta [Guía práctica: Pruebas unitarias](how-to-unit-test.md) para conocer la estructura básica de una prueba unitaria). Ten en cuenta que las características heredadas `@mock` y `@fixture` se han eliminado o se han incluido en el alcance aspiracional para v0.3.

## Estructurar una prueba

Cualquier función anotada con `@test` se ejecutará durante una invocación de `vox test`. La función integrada global `assert` se utiliza para evaluar condiciones.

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

## Probar retornos de `Result`

Al probar funciones que devuelven `Result[T, E]`, normalmente usas `match` para verificar la rama de ejecución correcta.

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

## Pruebas de flujos de trabajo asíncronos

Los flujos de trabajo y las actividades se evalúan de forma secuencial y síncrona desde la perspectiva de quien realiza las pruebas, porque el contexto de ejecución se bloquea hasta que el flujo de trabajo concluya o alcance un límite de punto de control.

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

## Ejecución de pruebas

Execute all tests in the workspace {

```bash
vox test
```

Ejecutar pruebas dirigidas a un módulo específico:

```bash
vox test src/domain/tasks.vox
```

Puedes ver los fallos específicos mediante las trazas de pila de error estándar emitidas por la canalización del compilador V0.3.
