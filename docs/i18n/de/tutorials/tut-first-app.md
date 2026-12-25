---
title: "Tutorial: Eine kollaborative Aufgabenliste erstellen"
description: "Erstellen Sie mit Vox durchgängig eine Full-Stack-Task-App: Schematabellen, Abfragen, Mutationen, reaktive Komponenten, Routing und Live-Ausführung."
category: "Tutorials"
status: "current"
sort_order: 2
topic: "code-generation"
domain: "language"
authorship: "llm-assisted"
authorship_model: "claude-opus-4-6"
schema_type: "HowTo"
---
# Tutorial: Eine kollaborative Aufgabenliste erstellen

<!-- kb:summary -->
Schritt-für-Schritt-Full-Stack-Tutorial zum Erstellen einer persistenten Aufgabenlisten-Anwendung in einem einzigen `.vox`-Modul. Behandelt das Initialisieren eines Arbeitsbereichs mit `vox init`, das Deklarieren eines SQL-gestützten `table Task`-Schemas, das Hinzufügen von `query`- und `mutation`-Endpunkten mit `Result[str]`-Fehlerweitergabe, das Erstellen einer reaktiven UI-`component` mit Routenbindungen sowie das Ausführen von `vox check`, `vox build` und `vox run`.
<!-- /kb:summary -->

Erfahren Sie, wie Sie eine Full-Stack-Aufgabenliste in einer einzigen `.vox`-Datei erstellen: eine `table`, eine `query`, eine `mutation`, eine `component` und eine Route.

Beginnen Sie hier nach der Skizze in [Erste Schritte §2](tut-getting-started.md). Die nebeneinander dargestellte Compiler-Ausgabe finden Sie im [Full-Stack-Walkthrough](tut-fullstack-walkthrough.mdx). Die Installationsschritte befinden sich unter [Vox installieren](../reference/installation.md).

![Zwei Laptops teilen sich eine Aufgabenliste über einen Server und eine Datenbank](../assets/collaborative-task-list.png)

## 1. Projektinitialisierung

Erstellen Sie ein neues Verzeichnis und initialisieren Sie eine Vox-Anwendung:

```bash
mkdir vox-task-list
cd vox-task-list
vox init
```

## 2. Datenmodell definieren

Öffne `src/main.vox`. Wir beginnen damit, zu definieren, was ein „Task“ ist. Mit dem Schlüsselwort `table` erstellen wir eine persistente Datenbanktabelle.

```vox
table Task {
    title: str
    done: bool
}
```

## 3. Serverlogik implementieren

Als Nächstes fügen wir `mutation`- und `query`-Funktionen hinzu, um mit der Datenbank zu interagieren.

```vox
query get_tasks() to int {
    return len(db.Task.all())
}

mutation create_task(title: str) to Result[str] {
    db.Task.insert({ title: title, done: false })?
    return Ok("created")
}
```

## 4. Die Benutzeroberfläche erstellen

Nun erstellen wir das Frontend mithilfe einer `component`-Deklaration. Vox-Komponenten verwenden eine JSX-ähnliche Syntax und werden zu einfachen React/TSX-Komponenten kompiliert, die vom externen Frontend genutzt werden.

```vox
component TaskList() {
    view: text() { "Hello Vox" }
}
```

## 5. Alles zusammenführen

Schließlich ordnen wir unserer `TaskList`-Komponente eine Route zu.

```vox
routes {
    "/" to TaskList
}
```

## 6. Erstellen und Ausführen

Kompilieren Sie Ihre App und starten Sie den Entwicklungsserver:

```bash
vox check src/main.vox
vox build src/main.vox
vox run src/main.vox
```

Besuchen Sie `http://localhost:3000`, um Ihre kollaborative Aufgabenliste in Aktion zu sehen!

---

**Nächste Schritte**:
- [Interaktiver Full-Stack-Walkthrough](tut-fullstack-walkthrough.mdx) — Untersuchen Sie die generierte SQL-, Axum- und React-TSX-Ausgabe nebeneinander.
- [Checkpoints-Checkliste](tut-first-vox-app-checkpoints.md) — Überprüfen Sie Ihre minimale Kompilierungs- und Ausführungspipeline.
- [Actor-Grundlagen](tut-actor-basics.md) — Echtzeit-Zusammenarbeit mit geteiltem Zustand hinzufügen.
- [Beständige Workflows](tut-workflow-durability.md) — Aufgabenerinnerungen automatisieren.
- [Wissensdatenbanken & selbstheilendes OpenWiki verwalten](tut-knowledgebase-and-openwiki.mdx) — Generieren Sie automatisch OpenWiki-Hubs mit 5 Schichten aus Ihrem Schema und Ihren Routen.
- [Deep Research & Scientia-Publikation](tut-deep-research-and-scientia.mdx) — Binden Sie empirische Benchmarks in das Schwungrad von der Forschung zur Publikation ein.
