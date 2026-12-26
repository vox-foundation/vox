---
title: "Anleitung: Integration testen"
description: "So strukturieren Sie Tests für Vox-Funktionen, Workflows und UI mit dem integrierten Test-Framework."
category: "How-To Guides"
status: "current"
training_eligible: true

schema_type: "HowTo"
---

# Anleitung: Testintegration

Das Testen in Vox konzentriert sich auf Unit-Tests und begrenzte Integrationstests mithilfe des `@test`-Decorators (siehe [Anleitung: Unit-Tests](how-to-unit-test.md) für den grundlegenden Aufbau von Unit-Tests). Beachten Sie, dass die veralteten Funktionen `@mock` und `@fixture` entfernt oder in den angestrebten Umfang für v0.3 verschoben wurden.

## Einen Test strukturieren

Jede mit `@test` annotierte Funktion wird bei einem Aufruf von `vox test` ausgeführt. Das globale Built-in `assert` wird verwendet, um Bedingungen auszuwerten.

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

## `Result`-Rückgaben testen

Beim Testen von Funktionen, die `Result[T, E]` zurückgeben, wird typischerweise `match` verwendet, um den korrekten Ausführungszweig sicherzustellen.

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

## Asynchrone Workflows testen

Workflows und Activities werden aus Sicht des Testers sequenziell und synchron ausgewertet, da der Ausführungskontext blockiert, bis der Workflow abgeschlossen ist oder ein Checkpoint-Limit erreicht.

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

## Tests ausführen

Execute all tests in the workspace {

```bash
vox test
```

Tests gezielt für ein bestimmtes Modul ausführen:

```bash
vox test src/domain/tasks.vox
```

Sie können die spezifischen Fehlschläge über Standardfehler-Stacktraces einsehen, die von der V0.3-Compiler-Pipeline ausgegeben werden.
