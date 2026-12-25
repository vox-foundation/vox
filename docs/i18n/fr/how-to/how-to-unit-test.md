---
title: "Guide pratique : tester votre logique"
description: "Écrire des cas de test automatisés avec Vox."
category: "How-To Guides"
status: "current"
training_eligible: true

schema_type: "HowTo"
---
# Guide pratique : tester votre logique

Apprenez à écrire et à exécuter des tests automatisés pour votre application Vox à l'aide de l'exécuteur de tests intégré.

## 1. Écrire des tests unitaires

Utilisez le décorateur `@test` pour marquer des fonctions comme cas de test. Ces fonctions peuvent être exécutées avec la commande `vox test`.

```vox
@test 
fn test_addition() to Unit {
    assert(1 + 1 is 2)
}
```

## 2. Utilitaires d'initialisation faits maison (fixtures)

Plutôt que de la magie au niveau du langage, Vox encourage l'utilisation de fonctions simples et ordinaires pour la logique d'initialisation réutilisable d'un cas de test à l'autre.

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
> Les décorateurs historiques `@fixture` et `@mock` sont considérés comme des objectifs futurs. Utilisez plutôt des fonctions utilitaires standard pour initialiser l'état.

## 3. Écriture de propriétés avec `@forall`

Vox prend en charge les tests basés sur les propriétés. L'exécuteur de tests générera des entrées aléatoires pour votre fonction afin de trouver des cas limites où vos assertions échouent.

```vox
@forall
fn test_addition_commutative(a: int, b: int) to Unit {
    assert(a + b is b + a)
}
```

## 4. Fuzzing avec `@fuzz`

Pour des tests de sécurité et de stabilité plus approfondis, le décorateur `@fuzz` utilise le fuzzer natif du projet, basé sur LLVM, pour explorer les chemins d'exécution illégaux.

```vox
@fuzz
fn fuzz_parser(input: str) to Unit {
    let _result = std.json.parse(input) // Fuzzer tries to crash this
}
```

## 5. Exécution des tests et format de sortie

Utilisez la commande `vox test` pour exécuter votre suite.

```bash
vox test src/
```

**Exemple de sortie** :
```text
[PASS] tests::test_addition (1.2ms)
[PASS] tests::test_addition_commutative (100 iterations)
[FAIL] tests::fuzz_parser
       > Reason: Panic at core.vox:120 (division by zero)
       > Input: "{"a": 0}"
```

## Résumé
- Utilisez `@test` pour les tests unitaires standard.
- Utilisez `@forall` pour la validation de données basée sur les propriétés.
- Utilisez `@fuzz` pour les tests de sécurité et de résilience aux plantages.
- Écrivez explicitement des fonctions standard qui servent de setups, de fixtures et de mocks.
- Lancez `vox test <path>` pour exécuter les blocs marqués avec `@test`.

## Voir aussi
- [Référence CLI](../reference/cli.md) — options et configuration de `vox test`.
- [Flux de travail durables](../tutorials/tut-workflow-durability.md) — Comprendre les flux de travail testables.
