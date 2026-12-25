---
title: "Anleitung: Die Datenbankschicht"
description: "So führen Sie CRUD-Operationen, typsichere Abfragen und Indizierung mit der integrierten Datenbankschicht von Vox durch."
category: "How-To Guides"
status: "current"
training_eligible: true

schema_type: "HowTo"
---

# Anleitung: Die Datenbankschicht verwenden

Vox nutzt ein einheitliches Speicherparadigma namens Codex, das in typsichere SQLite-Datenbankschemata und Rust-Structs kompiliert wird. Sie müssen niemals rohe Migrationen schreiben; sie werden deterministisch aus Ihren Dateistrukturen abgeleitet.

## Eine Tabelle definieren

Jeder mit dem Schlüsselwort `table` deklarierte Strukturtyp wird zu einer persistenten Datenbankentität.

```vox
table Note {
    title: str
    content: str
}
```

### Indizierung für Performance

Um Suchvorgänge auf großen Datensätzen zu beschleunigen, verwenden Sie das Schlüsselwort `index`. Vox bestimmt die optimale Speicher-Engine (B-Tree oder Hash) und generiert das SQL automatisch.

```vox
table Team {
    name: str
}

table User {
    email: str
    team_id: Id[Team]
}

// Index: speeds up email lookups
index User.unique_email on (email)

// Composite index: speeds up filtered team lookups
index User.by_team on (team_id, email)
```

> [!TIP]
> Indizieren Sie Fremdschlüssel (wie `Id[T]`) immer, wenn Sie häufig nach ihnen filtern oder sie in Joins verwenden möchten.

## Grundlegende CRUD-Zugriffsmethoden

Das integrierte `db`-Modul verwendet Codegenerierung, um statisch typisierte Accessoren für alle Ihre `table`-Typen einzufügen.

- **Erstellen**:
  ```vox
  table Task {
      title: str
      done: bool
      priority: int
      owner: str
  }

  mutation create_task() to Result[int] {
      let new_id = db.Task.insert({
          title: "Clean desk",
          done: false,
          priority: 1,
          owner: "alice"
      })?
      return Ok(new_id)
  }
  ```
- **Lesen**:
  ```vox
  query read_task(task_id: int) to Result[str] {
      let found = db.Task.find(task_id)?
      return match found {
          Some(t) => Ok(t.title)
          None    => Ok("Not found")
      }
  }
  ```
- **Aktualisierung**:
  ```vox
  mutation mark_task_done(task_id: int) to Result[Unit] {
      db.Task.update(task_id, {
          title: "Clean desk",
          done: true,
          priority: 1,
          owner: "alice"
      })?
      return Ok(Unit)
  }
  ```
- **Löschen**:
  ```vox
  mutation remove_task(task_id: int) to Result[Unit] {
      db.Task.delete(task_id)?
      return Ok(Unit)
  }
  ```

## Erweiterte Filterung

Verwenden Sie anstelle roher String-Interpolation die exakte Literal-Abfrage von Vox, um Injection-Angriffe zu vermeiden.

// Einfache Parameter für exakte Übereinstimmung abrufen
```vox
query tasks_for_alice() to Result[int] {
    let alice_tasks = db.Task.filter({ owner: "alice" })?
    return Ok(len(alice_tasks))
}
```

// Erweiterte Prädikat-Objekt-Abfragen
```vox
query urgent_open_tasks() to Result[int] {
    let urgent_tasks = db.Task.where({ priority: 10, done: false })?
    return Ok(len(urgent_tasks))
}
```

### Abfrageverkettung

Sie können durch Verkettung Limits anwenden, nach mehreren Feldern sortieren und bestimmte Feldprojektionen auswählen.

```vox
query top_priority_feed() to Result[int] {
    let feed = db.Task.where({ done: false }).order_by("priority", "desc").limit(10)?
    return Ok(len(feed))
}
```

## Absichern von Lese-/Schreibzugriffen mit `query` und `mutation`

Aus Sicherheitsgründen sollten Sie `db.*`-Aufrufe nur selten direkt gegenüber UI-Islands oder Agenten offenlegen. Kapseln Sie Ihre Datenbankinteraktionen stattdessen in `query`-Funktionen (schreibgeschützt) und `mutation`-Funktionen (mit Schreibzugriff).

Der Compiler überprüft, dass eine `query`-Funktion keine `.insert`-, `.update`- oder `.delete`-Operationen enthält.

### Transaktionale Integrität mit `mutation`

Jede mit `mutation` deklarierte Funktion wird automatisch von einer Datenbanktransaktion umschlossen. Wenn die Funktion einen `Error` zurückgibt oder eine Panic auslöst, wird die Transaktion zurückgerollt.

```vox
table Account {
    balance: int
}

mutation transfer_funds(from_id: int, to_id: int, amount: int) to Result[Unit] {
    db.Account.update(from_id, { balance: 100 - amount })?
    db.Account.update(to_id, { balance: 100 + amount })?
    return Ok(Unit)
}
```

Unter der Haube verwendet dies `Codex::transaction`, um die ACID-Konformität über das lokale SQLite- oder das verteilte Turso-Mesh hinweg sicherzustellen.


## Zeilen zählen und aggregieren

Anstatt auf rohes SQL zurückzugreifen (was der HIR-Validator ablehnt, um Injection und Schema-Drift zu verhindern), verwenden Sie typisierte Collection-Hilfsfunktionen wie `.count()` oder `.all()`:

```vox
query total_task_count() to Result[int] {
    let total = db.Task.count()?
    return Ok(total)
}
```

## Ein Hinweis zu Codex

Beim Ausführen von `vox-run` ist die zugrunde liegende Datenquelle der Local Codex Store (eine eingebettete SQLite-Engine auf der Festplatte). Für Enterprise-Orchestrierung und Populi-GPU-Meshes wird die Datenbank nahtlos und dynamisch auf Turso-Cloud-Sync-Cluster hochgestuft, ohne dass Änderungen an Ihren `.vox`-Schemadefinitionen erforderlich sind!

---

**Verwandte Themen**:
- [Referenz: Datenbankoberfläche](../reference/ref-db-surface.md)
- [Tutorial: Ihre erste App](../tutorials/tut-first-app.md)
