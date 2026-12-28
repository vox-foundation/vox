---
title: "Guide pratique : Tester l'intégration"
description: "Comment structurer les tests pour les fonctions, les flux de travail et l'interface utilisateur Vox à l'aide du framework de test intégré."
category: "How-To Guides"
status: "current"
training_eligible: true

schema_type: "HowTo"
---

# Guide pratique : Intégration des tests

Les tests dans Vox se concentrent sur les tests unitaires et les tests d'intégration bornés à l'aide du décorateur `@test` (voir [Guide pratique : Tests unitaires](how-to-unit-test.md) pour la structure de base d'un test unitaire). Notez que les fonctionnalités héritées `@mock` et `@fixture` ont été supprimées ou placées dans le périmètre souhaité pour la v0.3.

## Structurer un test

Toute fonction annotée avec `@test` sera exécutée lors d'un appel à `vox test`. La fonction intégrée globale `assert` est utilisée pour évaluer des conditions.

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

## Tester les retours `Result`

Lorsque vous testez des fonctions qui renvoient `Result[T, E]`, vous utilisez généralement `match` pour vérifier la bonne branche d'exécution.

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

## Tester les flux de travail asynchrones

Les flux de travail et les activités s'évaluent de manière séquentielle et synchrone du point de vue du testeur, car le contexte d'exécution bloque jusqu'à ce que le flux de travail se termine ou atteigne une limite de point de contrôle.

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

## Exécution des tests

Execute all tests in the workspace {

```bash
vox test
```

Exécuter les tests ciblant un module spécifique :

```bash
vox test src/domain/tasks.vox
```

Vous pouvez consulter les échecs spécifiques via les traces de pile sur la sortie d'erreur standard émises par le pipeline du compilateur V0.3.
