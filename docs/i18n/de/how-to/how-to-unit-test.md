---
title: "Anleitung: Testen Sie Ihre Logik"
description: "Automatisierte Testfälle mit Vox schreiben."
category: "How-To Guides"
status: "current"
training_eligible: true

schema_type: "HowTo"
---
# Anleitung: Deine Logik testen

Erfahren Sie, wie Sie mit dem integrierten Test-Runner automatisierte Tests für Ihre Vox-Anwendung schreiben und ausführen.

## 1. Unit-Tests schreiben

Verwenden Sie den Decorator `@test`, um Funktionen als Testfälle zu markieren. Diese Funktionen können mit dem Befehl `vox test` ausgeführt werden.

```vox
@test 
fn test_addition() to Unit {
    assert(1 + 1 is 2)
}
```

## 2. Selbstgeschriebene Setup-Helfer (Fixtures)

Anstelle von Magie auf Sprachebene fördert Vox einfache, schlichte Funktionen für Setup-Logik, die über Testfälle hinweg wiederverwendet werden kann.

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
> Die historischen Dekoratoren `@fixture` und `@mock` gelten als angestrebt. Verwenden Sie stattdessen Standard-Hilfsfunktionen für die Einrichtung des Zustands.

## 3. Eigenschaften mit `@forall` schreiben

Vox unterstützt eigenschaftsbasiertes Testen. Der Test-Runner generiert zufällige Eingaben für Ihre Funktion, um Grenzfälle zu finden, bei denen Ihre Assertions fehlschlagen.

```vox
@forall
fn test_addition_commutative(a: int, b: int) to Unit {
    assert(a + b is b + a)
}
```

## 4. Fuzzing mit `@fuzz`

Für tiefgehendere Sicherheits- und Stabilitätstests verwendet der `@fuzz`-Dekorator den nativen LLVM-basierten Fuzzer des Projekts, um unzulässige Ausführungspfade zu erkunden.

```vox
@fuzz
fn fuzz_parser(input: str) to Unit {
    let _result = std.json.parse(input) // Fuzzer tries to crash this
}
```

## 5. Ausführen von Tests und Ausgabeformat

Verwenden Sie den Befehl `vox test`, um Ihre Suite auszuführen.

```bash
vox test src/
```

**Ausgabebeispiel**:
```text
[PASS] tests::test_addition (1.2ms)
[PASS] tests::test_addition_commutative (100 iterations)
[FAIL] tests::fuzz_parser
       > Reason: Panic at core.vox:120 (division by zero)
       > Input: "{"a": 0}"
```

## Zusammenfassung
- Verwenden Sie `@test` für Standard-Unit-Tests.
- Verwenden Sie `@forall` für eigenschaftsbasierte Datenvalidierung.
- Verwenden Sie `@fuzz` für Sicherheits- und Absturzresilienztests.
- Schreiben Sie Standardfunktionen, die als Setups, Fixtures und Mocks dienen, explizit.
- Führen Sie `vox test <path>` aus, um mit `@test` markierte Blöcke auszuführen.

## Verwandte Themen
- [CLI-Referenz](../reference/cli.md) — Flags und Konfiguration für `vox test`.
- [Dauerhafte Workflows](../tutorials/tut-workflow-durability.md) — Testbare Workflows verstehen.
