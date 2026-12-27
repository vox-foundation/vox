---
title: "Erste Schritte: Von der 60-Sekunden-Sandbox zu Full-Stack & Axis IDE"
description: "Führen Sie Ihr erstes .vox-Programm in 60 Sekunden aus, erstellen Sie in 5 Minuten eine Full-Stack-App in einer einzigen Datei und starten Sie in 15 Minuten die Axis Agent Workbench."
category: "Tutorials"
status: "current"
sort_order: 1
topic: "language-grammar"
domain: "language"
authorship: "llm-assisted"
authorship_model: "claude-opus-4-6"
schema_type: "HowTo"
keywords: ["Vox installation", "getting started Vox", "AI programming language tutorial", "Rust TypeScript compiler"]
code_anchors:
  - "examples/golden/getting_started.vox"
  - "crates/vox-cli/src/main.rs"
---

# Erste Schritte: Von der 60-Sekunden-Sandbox bis zu Full-Stack & Axis IDE

<!-- kb:summary -->
Diese Schnellstartanleitung führt Entwickler in drei praxisorientierten Stufen durch Vox: erstens das sofortige Ausführen von `.vox` im Browser-Compiler-Playground oder im Sandbox-Interpreter `vox run` in 60 Sekunden ohne Build-Wartezeit; zweitens das Erstellen einer 5-minütigen Full-Stack-Anwendung in einer einzigen Datei, die `table`-, `query`-, `mutation`-, `server`-, `component`- und `tool`-Deklarationen kombiniert; und drittens das Kompilieren der `vox`-CLI aus dem Quellcode in 15 Minuten, um dauerhafte `workflow`/`activity`-Journale auszuführen und die Desktop-Workbench Vox Axis zu starten.
<!-- /kb:summary -->

Wähle die Einstiegstiefe, die zu dem passt, was du gerade erstellen möchtest:

```vox-diagram
graph {
    direction: right
    node T1: "60 Seconds: Zero-Install Playground & vox run"
    node T2: "5 Minutes: Single-File Full-Stack App"
    node T3: "15 Minutes: Source Build, Workflows & Axis GUI"
    T1 -> T2
    T2 -> T3
}
```

---

## 1. 60-Sekunden-Sandbox ohne Installation

Sie müssen den Rust-Workspace **nicht** kompilieren, um Vox auszuprobieren. Sie können `.vox`-Programme sofort im [Interaktiven `.vox`-Compiler-Playground](../index.mdx#try-it) ausführen oder, falls `vox` bereits in Ihrem `PATH` liegt, jedes `.vox`-Skript direkt im Capability-gesandboxten Interpreter (`vox run --interp`) starten.

Erstelle eine einzelne Datei `hello_tasks.vox`:

```vox
table Task {
    title: str
    done:  bool
}

query count_tasks() to int {
    return len(db.Task.all())
}

tool "Mark a task complete in the database" complete_task(id: Id[Task]) to Result[str] {
    db.Task.delete(id)?
    return Ok("done")
}

mutation seed_and_complete() to Result[str] {
    let id = db.Task.insert({ title: "Run Vox in 60 seconds", done: false })?
    print("Tasks queued: " + str(count_tasks()))
    let status = complete_task(id)?
    print("Tasks remaining: " + str(count_tasks()))
    return Ok(status)
}
```

Sofort im Interpreter ganz ohne Rust-Kompilierungsschritt ausführen:

```bash
vox run --interp hello_tasks.vox
```

Was passiert in diesen 22 Zeilen:
- **`table Task { ... }`** definiert eine In-Memory- oder Turso/SQLite-Tabelle mit einem typisierten Primärschlüssel (`Id[Task]`).
- **`query count_tasks() to int`** deklariert eine schreibgeschützte Datenbankabfrage.
- **`tool "..." complete_task(...) to Result[str]`** stellt ein von KI aufrufbares Werkzeug für das Model Context Protocol (MCP) bereit, das `Result[str]` (`Ok` oder `Error`) zurückgibt, anstatt versteckte Ausnahmen auszulösen.

---

## 2. 5-Minuten-Full-Stack-App in einer einzigen Datei

Dieser Abschnitt ist nur eine Skizze: eine Datei, ein paar Deklarationen, dann `vox check` und `vox run`. Die Erstellung der Aufgabenliste beschreibt [Erste Full-Stack-App](tut-first-app.md). Die SQL-, Axum- und React-Ausgabe im direkten Vergleich zeigt der [Full-Stack-Walkthrough](tut-fullstack-walkthrough.mdx).

Wenn Sie bereit sind, ein Skript in eine Full-Stack-Webanwendung (Datenbankschema + Rust-Axum-HTTP-Endpunkte + React/TypeScript-UI) umzuwandeln, erstellen Sie ein Projektgerüst:

```bash
vox init my-app
cd my-app
```

Öffnen Sie `src/main.vox`. Eine `.vox`-Datei deklariert Ihr Datenmodell, Backend-Server-Endpunkte, eine reaktive UI-Komponente und HTTP-Routen:

```vox
table Note {
    title: str
    content: str
    created_at: str
}

server add_note(title: str, content: str) to Result[str] {
    return Ok("Added: " + title)
}

server list_notes() to Result[str] {
    return Ok("[]")
}

component App() {
    view: column(raw_class="app") {
        heading(level=1) { "My Vox App" }
        text() { "Edit src/main.vox to get started" }
    }
}

routes {
    "/" to App
}
```

### Wie eine einzelne `.vox`-Datei für 4 Ziele kompiliert wird

![Eine .vox-Datei, die sich in eine Datenbank, einen Server und eine Browser-UI auffächert](../assets/one-file-three-layers.png)

| Deklaration | Zweck | Was `vox build` ausgibt |
|---|---|---|
| `table Note { ... }` | Einzige Wahrheitsquelle für Daten | SQLite-/Turso-DDL + Migrations-Diff + typisierte Rust-/TS-Zeilen-Structs |
| `server add_note(...)` | Backend-Schreibendpunkt | Typisierter Rust-Axum-Route-Handler mit `Result[T]`-Fehlerpropagierung |
| `server list_notes()` | Backend-Lese-Endpunkt | Typisierter Rust-Axum-Route-Handler + generierter TypeScript-Fetch-Client |
| `component App()` | Reaktive Browser-UI | TypeScript-/React-Komponente (`.tsx`) |
| `routes { "/" to App }` | URL-Routing-Tabelle | Client- und Server-Router-Bindungen |

Typprüfung durchführen und Ihre Anwendung ausführen:

```bash
vox check src/main.vox
vox run src/main.vox
```

---

## 3. 15-Minuten-Agent-Harness, dauerhafte Workflows & Axis-GUI

> [!NOTE]
> **`vox` aus dem Quellcode erstellen:** Workspace-Builds vor 1.0 kompilieren den Rust-Compiler, den Orchestrator und die nativen Laufzeit-Crates aus dem Quellcode (`rust-toolchain.toml` fixiert den Rust-Kanal des Workspaces). Siehe [Vox installieren](../reference/installation.md) für die Plattformvoraussetzungen.

### Schritt 1: Installieren, dann überprüfen

Installieren Sie aus dem Quellcode mithilfe von [Vox installieren](../reference/installation.md#quick-install-from-source). Dieselben Befehle zum Klonen und für `cargo install` finden Sie in der [Repository-README](https://github.com/vox-foundation/vox#trying-it). Dieses Tutorial wiederholt sie nicht. Bestätigen Sie anschließend die Toolchain:

```bash
vox doctor
```

### Schritt 2: Absturzsicheren, dauerhaften Workflow hinzufügen

Im Gegensatz zu gewöhnlichen Funktionen, die ihren Zustand verlieren, wenn ein Server mitten in einer Anfrage neu startet, protokollieren `activity`- und `workflow`-Blöcke jede Schritt-Ordinalzahl in SQLite/Turso, sodass unterbrochene Ausführungen deterministisch erneut abgespielt werden:

```vox
activity charge_card(amount_cents: int) to Result[str] {
    if amount_cents > 50000 {
        return Error("Amount exceeds single-charge limit")
    }
    return Ok("tx_verified_9001")
}

workflow process_subscription(amount_cents: int) to str {
    let res = charge_card(amount_cents)
    match res {
        Ok(tx) => "Charged receipt: " + tx
        Error(reason) => "Declined: " + reason
    }
}
```

### Schritt 3: Vox Axis Desktop-Workbench starten

Starten Sie den Orchestrator-Daemon und öffnen Sie die [Vox Axis Desktop Workbench](../how-to/how-to-axis-workbench.md) (`vox-gui`), um Live-MCP-Werkzeugaufrufe, Loquela-Steuerungen für Risiko-/Clutch-Haltung (`Alt+1..4`), das nicht-modale Multi-Format Doc Studio (`Read | Split | Edit`) und den 3D-Architekturatlas `VRBS ROMA` zu inspizieren:

```bash
cargo run -p vox-gui
```

![Nicht-modales Doc Studio, rechts neben der Memory-Wissensdatenbank-Ansicht in Vox Axis angedockt](../assets/axis/doc-reader-arcane.webp)

### Schritt 4: Wissensdatenbank abfragen, OpenWiki & Deep-Research-Loop

Sobald Vox in Ihrem Projekt läuft (oder in einem beliebigen Rust-, TypeScript-, Python- oder Go-Brownfield-Repo, das über `vox repo init` eingebunden wurde), können Sie Ihre 3-schichtige Federated KB durchsuchen, ein 5-schichtiges, selbstheilendes OpenWiki generieren oder eine zitatgeprüfte Tiefensynthese ausführen:

```bash
vox kb status
vox ci wiki-sync --polyglot --status
vox research run "How do Vox durable workflows journal activity steps?" --lane fast --json
```

## Nächste Schritte

Jeder Link ist für genau eine Aufgabe zuständig. Bleiben Sie für diese Aufgabe auf dieser Seite.

- **[Deep Research, Preflight & Scientia-Publikation](tut-deep-research-and-scientia.mdx)** — Untersuchungen mit statistischen Archetypen strukturieren, `+1 Wave Refinement` steuern, `Index Now` vs. Quarantäne abgrenzen und 7-stufige `arXiv.org`-Bundles bereitstellen.
- **[Wissensdatenbanken, selbstheilendes OpenWiki & Doc Studio](tut-knowledgebase-and-openwiki.mdx)** — `vox_baseline` + `~/.vox/library/` + `docs/wiki/` föderieren, 5-schichtige OpenWiki-Hubs mit geschützten Auto-Fences generieren, Tier-1-/Tier-2-Selbstheilung ausführen und Multi-Format-Dokumentation erstellen.
- **[Erste Full-Stack-App](tut-first-app.md)** — die Aufgabenliste vervollständigen: Mutationen, Komponente und Route.
- **[Interaktiver Full-Stack-Walkthrough](tut-fullstack-walkthrough.mdx)** — vergleiche eine `.vox`-Datei mit dem SQL-, Axum- und React-Code, den sie erzeugt.
- **[UI mit VUV-View-Aufrufen](tut-ui-integration.md)** — `component`-Bäume, Iteration und typisierte Style-kwargs zusammenstellen.
- **[Eine React-Komponente aus Vox heraus verwenden](use-a-react-component-from-vox.md)** — eine vorhandene React-Komponente importieren.
- **[Actors](tut-actor-basics.md)** — persistente Actors und Identität.
- **[Dauerhafte Workflows](tut-workflow-durability.md)** — wiederabspielbare Aktivitäten, Timer und Absturzwiederherstellung. Der kurze Workflow in Abschnitt 3 ist nicht diese Lektion.
- **[Vox Axis Desktop Workbench](../how-to/how-to-axis-workbench.md)** — Loquela-Haltungssteuerelemente, `@kb`-Pins, nicht-modales Doc Dock und Panel-Layout.
- **Veröffentlichte Adapter** — [Qwen3 0.6B](https://huggingface.co/vox-foundation/vox-mens-qwen3-0.6b), [1.7B](https://huggingface.co/vox-foundation/vox-mens-qwen3-1.7b), [4B](https://huggingface.co/vox-foundation/vox-mens-qwen3-4b) und der [Index](https://huggingface.co/vox-foundation/vox-mens-index). `vox mens hub download --repo vox-foundation/vox-mens-qwen3-4b --output-dir <dir>` ruft eine Karte ab, wenn `vox-ml-cli` mit `mens-hf-hub` gebaut wird. Der 8B-Adapter ist nicht öffentlich.
- **[Sprachsyntax-Referenz](../reference/ref-syntax.md)** — Typen, Pattern Matching und Dekoratoren.
