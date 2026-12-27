---
title: "Ökosystem & Werkzeuge"
description: "Übersicht über den Workflow von vox-CLI-Compiler, Bundler, Paketmanager, Test-Runner und LSP-Werkzeugen."
category: "How-To Guides"
training_eligible: true

schema_type: "HowTo"
---
# Ökosystem & Werkzeuge

> **Hinweis:** Diese Seite beschreibt die **vorgesehene** Entwicklererfahrung. Die Binärdatei **`crates/vox-cli`** implementiert derzeit eine **Teilmenge** der Befehle (`build`, `check`, `test`, `run`, `bundle`; `fmt` / `install` schlagen fehl, bis sie angebunden sind; `lsp`). Maßgebliche aktuelle Flags: **[`ref-cli.md`](../reference/cli.md)**.

Vox wird mit einer vollständigen Entwicklungs-Toolchain ausgeliefert: Compiler, Bundler, Test-Runner, Formatter, Paketmanager und Language Server — die in der **`vox`**-CLI als primärem Einstiegspunkt zusammenlaufen.

---

## CLI-Befehle

### `vox build`

Eine `.vox`-Datei nach Rust und TypeScript kompilieren:

```bash
# Basic build
vox build app.vox -o dist
```

Der Watch-Modus und weitere Flags folgen möglicherweise später; verwenden Sie `vox build --help` und [`ref-cli.md`](../reference/cli.md), um zu sehen, was die Binärdatei **jetzt** bereitstellt.

**Typisches Ausgabelayout (minimale CLI)** — Dateinamen variieren je nach Programm; Rust landet unter `target/generated/`:
```text
dist/
├── backend/      # Generated Rust (Axum server)
│   ├── src/
│   │   └── main.rs
│   └── Cargo.toml
└── frontend/     # Generated TypeScript (React)
    ├── src/
    │   └── App.tsx
    └── package.json
```

### `vox bundle`

Eine einzelne statisch gelinkte Binärdatei mit Frontend + Backend + SQLite ausliefern:

```bash
# Release build targeting Linux
vox bundle app.vox --release --target x86_64-unknown-linux-musl

# Debug build (default)
vox bundle app.vox
```

### `vox test`

Mit `@test` dekorierte Funktionen ausführen:

```bash
vox test tests.vox
```

Dies kompiliert die Testfunktionen zu Rust-`#[test]`-Blöcken und führt sie mit `cargo test` aus.

### `vox fmt`

**Derzeit minimales Binary:** `vox fmt` **beendet sich mit einem Fehler**, bis `vox-fmt` dem aktuellen AST entspricht. Die Formatierungsarbeit findet im Crate `vox-fmt` statt.

```bash
vox fmt app.vox
```

Siehe [`ref-cli.md`](../reference/cli.md).

### `vox lsp`

Language Server Protocol-Server starten:

```bash
vox lsp
```

Details finden Sie weiter unten unter [Language Server](#language-server-lsp).

### Paketverwaltung (`vox add` / `vox sync` / `vox pm`)

**`vox install` wurde entfernt** (kein CLI-Unterbefehl). Verwenden Sie **`vox add`**, **`vox lock`**, **`vox sync`** und **`vox pm`** gemäß [`reference/cli.md`](../reference/cli.md); die vollständige Zuordnung finden Sie in [`pm-migration-2026.md`](../reference/pm-migration-2026.md).

### `vox vendor`

Offline-Verzeichnisbäume: Verwenden Sie **`vox pm vendor`**. Befüllen Sie `.vox_modules/dl/` zuerst mit **`vox sync`**.

---

## Language Server (LSP)

Das Crate `vox-lsp` bietet IDE-Unterstützung über das [Language Server Protocol](https://microsoft.github.io/language-server-protocol/).

### Aktuelle Funktionen

| Funktion | Status |
|---------|--------|
| Syntaxfehler-Diagnosen | ✅ Implementiert |
| Typfehler-Diagnosen | ✅ Implementiert |
| Gehe zu Definition | 🔜 Geplant |
| Vervollständigung | 🔜 Geplant |
| Hover-Info | 🔜 Geplant |

### Einrichtung

1. Den LSP-Server erstellen:
   ```bash
   cargo build --release -p vox-lsp
   ```

2. Konfigurieren Sie Ihren Editor:

**VS Code** (mit der `vox-vscode`-Erweiterung oder manueller Konfiguration):
   ```json
   "vox.lsp.serverPath": "/path/to/target/release/vox-lsp"
   ```

Der LSP-Server integriert die vollständige Compiler-Pipeline — wenn Sie eine Datei speichern, führt er den Lexer, Parser und Type-Checker erneut aus, um Echtzeit-Diagnosen bereitzustellen.

---

## Paketmanager (`vox-package`)

Der Vox-Paketmanager verwendet einen **Content-Addressable Store (CAS)** mit libSQL/Turso als Backend.

### So funktioniert es

```text
store(data) → SHA3-256 hash
get(hash)   → data
```

Alle Artefakte werden unter ihrem Inhalts-Hash gespeichert:
- **Deterministisch** — derselbe Inhalt erzeugt immer denselben Hash
- **Deduplizierung** — identische Artefakte teilen sich eine einzige gespeicherte Kopie
- **Integrität** — der Inhalt kann jederzeit anhand seines Hashes verifiziert werden

### Datenbank-Backends

| Modus | Anwendungsfall |
|------|----------|
| Remote (Turso) | Produktion — in der Cloud gehostete Datenbank |
| Lokales SQLite | Entwicklung — lokaler Dateispeicher |
| In-Memory | Tests — flüchtige Datenbank |
| Eingebettetes Replikat | Hybrid — lokaler Cache mit Cloud-Synchronisierung |

### Semantische Codesuche

Der Paketmanager enthält einen Normalisierer für **De-Bruijn-Indizierung**, der Bezeichnernamen aus AST-Knoten entfernt und gebundene Variablen durch Positionsindizes ersetzt. Dies ermöglicht die Erkennung von semantisch identischem Code unabhängig von Benennungsunterschieden.

```text
bind_name(namespace, name, hash)    # Map a name to content
lookup_name(namespace, name) → hash # Resolve a name to content
search_code_snippets(query, limit)  # Vector-similarity search
```

### Agentenspeicher

Der Store verwaltet außerdem den Agentenspeicher für KI-gestützte Funktionen:

```text
recall_async(agent, type, limit, min_importance)  # Query with relevance filtering
```

---

## Installation

Kanonische Seite: [Vox installieren](../reference/installation.md).

### Aus dem Quellcode (funktioniert heute)

Voraussetzungen: Rust **1.98.1** (`rust-toolchain.toml`), Node.js >= 18, C-Compiler (gcc/clang/MSVC).

```bash
cargo install --locked --path crates/vox-cli
```

### Geplant: voxup

Der Einzeiler im rustup-Stil ist **nicht veröffentlicht**. Leiten Sie `https://voxlang.org/voxup` nicht per Pipe in eine Shell weiter, bis [Vox installieren](../reference/installation.md) diesen Kanal als funktionsfähig markiert. Aus einem Checkout heraus nehmen die Skripte **keine Argumente** entgegen:

```bash
sh scripts/install.sh        # Linux / macOS
.\scripts\install.ps1        # Windows (PowerShell)
```

> **Hinweis:** Node.js und npm sind zur Laufzeit für `vox bundle` und `vox run` (Frontend-Scaffolding) erforderlich. Kopieren Sie `.env.example` nach `.env`, um optionale API-Schlüssel zu konfigurieren.

---

## Entwicklung

### Erstellen

```bash
cargo build --workspace
```

### Testen

```bash
cargo test --workspace
```

### Linting

```bash
cargo fmt --all -- --check    # Format check
cargo clippy --workspace      # Lint check
```

---

## Nächste Schritte

- [Sprachleitfaden](../reference/ref-syntax.md) — Vollständige Syntax- und Funktionsreferenz
- [Compiler-Architektur](../explanation/expl-architecture.md) — Pipeline-Interna
- [Actors & Workflows](../explanation/expl-actors-workflows.md) — Nebenläufigkeit und dauerhafte Ausführung
- [Beispiele](examples-corpus.md) — Kommentierte Beispielprogramme

