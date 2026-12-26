---
title: "Reise: Full-Stack-Daten in einer Datei"
description: "So liefern Sie in Vox ein Datenbankmodell und eine UI-Komponente aus, ohne eine separate API-Schicht zu schreiben."
category: "Getting Started"
sort_order: 3

schema_type: "HowTo"
---

# Reise: Full-Stack-Daten in einer Datei

## Die Duplizierungssteuer in der modernen Webentwicklung

Um in den meisten modernen Apps eine einfache „Todo-Liste“ zu erstellen oder einen Datenbankeintrag anzuzeigen, müssen Sie die Datenstruktur über drei getrennte Schichten hinweg duplizieren:

1. **Die Datenbank**: Eine SQL-Migration oder ein Prisma-Schema (`table tasks...`).
2. **Das Backend-ORM**: Die Strukturlogik, die eine Brücke zwischen der DB und der Logik bildet (z. B. ein Rust-Struct).
3. **Die API-Schicht**: Ein Express-/Axum-HTTP-Endpunkt zum Serialisieren des Structs in JSON.
4. **Das Frontend**: Ein TypeScript-`interface Task { id: string, title: string }`, das die Abfrageausgabe widerspiegelt.



## Das Vox-Paradigma: Keine API-Schicht

Vox ermöglicht es Ihnen, dies aus einer einzigen Quelle (Single Source of Truth) zu deklarieren. Eine einzelne `table`-Definition wird in das korrekte Rust-Struct und die SQLite-Bindings kompiliert. Eine einzelne `server`/`query`/`mutation`-Funktion erstellt einen Axum-Handler *und* den passenden TypeScript-Serialisierungsclient (`vox-client.ts`). Eine `component`-Deklaration ruft die Server-Funktion dann direkt auf, als wäre sie nativer Bestandteil des React-Clients.

Sie vermeiden das Schreiben von Boilerplate-Code. Zustandssynchronisierung und Typprüfung erfolgen zur Kompilierzeit sicher über den gesamten vertikalen Stack hinweg.

## Kern-Snippet: Der vertikale Schnitt

Nachfolgend ein vollständiges, funktionierendes React-Frontend und Rust-Backend in einer einzigen `.vox`-Datei.

```vox
// 1. DDL & Struct defined once entirely.
table Task {
    title: str
    done: bool
    owner: str
}

// 2. Server query and mutation automatically generated. Typed args enforce contract.
query list_tasks() to int {
    return len(db.Task.all())
}

mutation create_task(title: str, owner: str) to Result[str] {
    db.Task.insert({ title: title, done: false, owner: owner })?
    return Ok("created")
}

// 3. UI logic emitted as a plain React component (TSX) for the external frontend.
component TaskList() {
    state count: int = 0
    view: column(gap=2) {
        text() { "Tasks" }
    }
}

// Server Side Routing mapped directly to the UI elements.
routes {
    "/" to TaskList
}
```

## Prozess ausführen

1. Fügen Sie den Code in `src/main.vox` ein.
2. Initialisieren und ausführen:

   ```bash
   vox build src/main.vox -o dist
   vox run src/main.vox
   ```

3. Vox kompiliert den Typ `Task` sofort in ein Rust-Struct, erstellt die SQLite-Tabelle automatisch über Codex, startet den Axum-Server und kompiliert das React-Bundle.

## Reifegrad und Einschränkungen

- **Reifegrad:** `beta` — Web-Stack und Codex-Bindings sind aktive Entwicklungsbereiche; prüfen Sie dies anhand der Golden Examples für Ihre Compiler-Version.
- **Einschränkungs-IDs:** [L-021](../../../contracts/journeys/limitations.v1.yaml) (Workspace-lokale vs. kanonische Codex-Stores können voneinander abweichen, wenn Umgebungspfade falsch gesetzt sind).

## Vertiefende Einblicke

Um zu untersuchen, wie der Compiler dies transparent handhabt:

- **[Details zur Compiler-Architektur](../explanation/expl-architecture.md)**
- **[ADR 010 — TanStack als Web-Rückgrat von Vox](../adr/010-tanstack-web-spine.md)**: Warum von Vox generierte React-Komponenten unter der Haube TanStack Query verwenden, um einen reaktiven Zustand ohne Ladebildschirme aufrechtzuerhalten.
- **[Externer Frontend-Interop-Plan 2026](../architecture/external-frontend-interop-plan-2026.md)**: Wie eine externe React-App von Vox ausgegebene Komponenten importiert und Vox-Endpunkte über die generierte `vox-client.ts` aufruft.
- **[Erläuterung: Vox-Webarchitektur und TypeScript-Interop](../reference/vox-web-stack.md)**: SSOT, die die Kompilierungsgrenzen zwischen dem Vox-AST und der Ausgabe von `.tsx`-Dateien beschreibt.
