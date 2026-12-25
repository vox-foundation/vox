---
title: "Anleitung: Fehler sauber behandeln"
description: "Lernen Sie die Best Practices für das Fehlermanagement in Vox kennen, um robuste Anwendungen zu erstellen."
category: "How-To Guides"
status: "current"
training_eligible: true

schema_type: "HowTo"
---
# Anleitung: Fehler sauber behandeln

Lernen Sie die Best Practices für das Fehlermanagement in Vox kennen, um robuste, fehlertolerante Anwendungen zu entwickeln.

## 1. Der `Result`-Typ

Vox verwendet den funktionalen Typ `Result[T, E]` für Operationen, die fehlschlagen können, anstelle von Standardausnahmen.

```vox
fn find_user(id: str) to Result[str] {
    if id is "" {
        return Error("Invalid ID")
    }
    return Ok(id)
}
```

## 2. Verwendung des `?`-Operators

Der `?`-Operator bietet eine ergonomische Fehlerweitergabe. Wenn ein Ausdruck zu `Error` ausgewertet wird, gibt die umschließende Funktion diesen Fehler sofort zurück.

```vox
fn process_order(id: str) to Result[bool] {
    let user = find_user(id)?
    // `check_balance` might also return a Result
    // let balance = check_balance(user)?
    return Ok(true)
}
```

## 3. Fehlerbehandlung

Vox ermöglicht es Ihnen, `Result`-Typen direkt mithilfe von erschöpfendem Pattern Matching zu behandeln. (Die Fehleranzeige in der UI wird im Islands-Tutorial erläutert.)

```vox
fn describe_user(id: str) to str {
    let result = find_user(id)

    return match result {
        Ok(user)   => "Found: " + user
        Error(msg) => "Failed: " + msg
    }
}
```

## 4. Fehler mit `Result[T, E]` konvertieren

Sie können Ergebnisse mit explizitem Pattern Matching oder Hilfs-Wrappern transformieren.

```vox
fn get_user_name(id: str) to Result[str] {
    return match find_user(id) {
        Ok(user) => Ok(user)
        Error(e) => Error("User fetch failed: " + e)
    }
}
```

## 5. Vorbedingungen mit `@require`

Für Invariantensicherheit (Zusicherungen, die vor der Konstruktion eines Werts gelten müssen) verwenden Sie den `@require`-Decorator an der Konstruktorfunktion.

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

Wenn die Bedingung während der Instanziierung fehlschlägt, wird eine Panic ausgelöst (oder bei Verwendung im Kontext eines fehlbaren Konstruktors ein Fehler zurückgegeben).

---

## Best Practices

1. **Results frühzeitig weitergeben**: Geben Sie den `Result`-Typ immer nach außen weiter, anstatt innerhalb produktiver Web-Routen zu versuchen, `unwrap()` aufzurufen, oder eine Panic auszulösen.
2. **Fehler kontextualisieren**: Verwenden Sie `.map_err()`, um Low-Level-Fehlern Kontext hinzuzufügen (z. B. "Datenbankfehler" -> "Benutzer konnte nicht gespeichert werden").
3. **`?` für den Kontrollfluss verwenden**: Der `?`-Operator ist die bevorzugte Möglichkeit, einen „Happy Path“ beizubehalten und gleichzeitig mögliche Fehler zu behandeln.

---

## Zusammenfassung
- Verwenden Sie `Result` für Operationen, die kontrolliert fehlschlagen können.
- Verwenden Sie `?`, um `Error` einfach im Aufrufstapel nach oben weiterzugeben.
- Verwenden Sie Pattern-Matching mit `match`-Blöcken, um die Zweige sicher zu entpacken und zu untersuchen.

## Verwandte Themen
- [Sprachsyntax](../reference/ref-syntax.md) — Syntax für `match` und `?`.
- [Dauerhafte Workflows](../tutorials/tut-workflow-durability.md) — Automatische Fehlerwiederherstellung bei langlaufenden Aufgaben.
