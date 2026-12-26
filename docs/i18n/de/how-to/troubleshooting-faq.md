---
title: "FAQ zur Fehlerbehebung"
description: "Betriebliche Fehlerbehebung bei Problemen mit Vox CLI, MCP, LSP, Dashboard und der Umgebung für Mitwirkende."
category: "How-To Guides"
status: "current"
training_eligible: true

schema_type: "HowTo"
---

# FAQ zur Fehlerbehebung — Vox ↔ KI-Agenten-Integration

Diese Seite ist für operative Korrekturen gedacht.

Wenn Sie Antworten zu Produkt oder Architektur suchen, nutzen Sie die zentralen [Vox FAQ](../explanation/faq.md).

## Häufige Probleme & Lösungen

---

### Verbindungs-Timeout bei `vox-orchestrator-mcp`
**Ursache**: Die Binärdatei `vox-orchestrator-mcp` fehlt oder befindet sich nicht im erwarteten Pfad. Der KI-Agent liest den Pfad zur Binärdatei aus `vox-agent.json`.

**Korrektur**:
```bash
# Build the binary
cargo build -p vox-mcp

# Check it exists
ls target/debug/vox-mcp*

# Re-run doctor
vox doctor
```

Wenn Sie ein Release-Build verwenden, stellen Sie sicher, dass `vox-agent.json` auf `target/release/vox-mcp` verweist.

---

### `vox-lsp` startet nicht oder LSP stürzt ab
**Ursache**: Die LSP-Binärdatei wurde nicht erstellt, oder sie löst beim Start mit einem ungültigen Projekt eine Panic aus.

**Korrektur**:
```bash
# Build the LSP binary
cargo build -p vox-lsp

# Run it manually to see errors
target/debug/vox-lsp --stdio 2>&1 | head -20
```

Prüfen Sie `target/debug/vox-lsp.stderr.log`, falls vorhanden.

---

### Portkonflikt bei `vox gui`
**Ursache**: Port `8080` (Standard) wird bereits verwendet.

**Korrektur**:
```bash
# Check what's using the port
netstat -ano | findstr :8080

# Kill the process by PID (Windows)
taskkill /PID <PID> /F

# Or launch on a different port
VOX_GUI_PORT=8090 vox gui
```

---

### Shell-Vervollständigungen funktionieren nicht
**Behebung**: Vervollständigungen für Ihre Shell erzeugen und laden:

```bash
# Bash
vox completions bash > ~/.local/share/bash-completion/completions/vox

# Zsh
vox completions zsh > ~/.zfunc/_vox

# PowerShell
vox completions powershell >> $PROFILE
```

---

### `vox_map_agent_session` schlägt fehl
**Ursache**: Die Sitzungs-ID ist bereits zugeordnet, oder der Agent existiert nicht.

**Behebung**: Überprüfen Sie die aktuellen Session-zu-Agent-Zuordnungen in der Orchestrator-Laufzeit oder starten Sie den MCP-Server neu: `vox mcp`.

---

### Kompilierungsfehler im Workspace nach dem Update
**Ursache**: Ein Vox-AST- oder -HIR-Struct hat ein neues Pflichtfeld erhalten (z. B. `filter_fields`).

**Behebung**: Führen Sie `cargo check --workspace` aus und lesen Sie die spezifischen `E0063`-Fehler zu fehlenden Feldern. Dabei handelt es sich um strukturelle Änderungen am Vox-Typsystem, die das Hinzufügen des neuen Feldes an der Erstellungsstelle erfordern.

---

### Agent auf die falschen Dateien beschränkt
**Ursache**: Die Zeile `scope:` in `.vox/agents/<agent>.md` stimmt nicht mit dem Pfad der bearbeiteten Datei überein.

**Behebung**: Aktualisieren Sie `.vox/agents/<agent>.md`, um das Feld `scope:` für den Agenten zu aktualisieren.

---

### GUI zeigt keine Agenten an
**Ursache**: Der Orchestrator hat keine aktiven Agenten. Agenten werden erst gestartet, wenn Aufgaben übermittelt werden.

**Behebung**: Übermitteln Sie eine Aufgabe über eine KI-Sitzung, um einen Agenten zu starten, und laden Sie anschließend die GUI neu.
---

## Compiler-Diagnosen & Fehlercodes

Der Vox-Compiler stellt strukturierte Diagnosecodes bereit, um Ihnen (und KI-Agenten) zu helfen, Code schnell zu korrigieren.

### `E0001`: Argumentanzahl stimmt nicht überein
**Meldung**: `Argument count mismatch: expected X arguments, found Y`
**Ursache**: Sie haben eine Funktion mit der falschen Anzahl von Parametern aufgerufen.
**Behebung**: Halten Sie die Funktionssignatur ein. Wenn Sie optionale Argumente möchten, verwenden Sie `Option[T]`.

### `E0002`: Unterschiedliche Tupelgröße
**Meldung**: `Tuple size mismatch: expected X, found Y`
**Ursache**: Versuch, ein Tupel unterschiedlicher Länge zu destrukturieren oder zuzuweisen.

### `E0003`: Abweichende Funktionsstelligkeit
**Meldung**: `Function arity mismatch: expected X, found Y`
**Ursache**: Tritt bei der Übergabe von Funktionen höherer Ordnung auf, wenn die Callback-Signatur nicht mit der erwarteten Parameteranzahl übereinstimmt.

### `E0063`: Fehlende Record-Felder
**Meldung**: `Missing record fields: [field_name]`
**Ursache**: Sie haben ein Struct oder eine Tabelle instanziiert, ohne alle erforderlichen Nicht-Option-Felder anzugeben.
**Behebung**: Geben Sie die fehlenden Felder an oder aktualisieren Sie die Typdefinition, um `Option[T]` zu verwenden.

### `E0101`: Unveränderliche Zuweisung
**Meldung**: `Cannot assign to immutable variable X`
**Ursache**: Versuch, eine Variable zu verändern, die nicht mit `mut` deklariert wurde.
**Behebung**: Ändern Sie `let x = ...` in `let mut x = ...`.

### `E0404`: Fehler bei der Modulsuche
**Meldung**: `Failed to resolve module X`
**Ursache**: Die importierte Datei oder Crate fehlt im Suchpfad.
**Behebung**: Überprüfen Sie Ihre `import`-Pfade und stellen Sie sicher, dass die Abhängigkeit in Ihrem Projekt vorhanden oder in `vox.lock` aufgeführt ist.

---

## Weitere Operationen
- [Vox FAQ](../explanation/faq.md) — Architektonische und konzeptionelle Fragen und Antworten.
- [`vox doctor`](../reference/cli.md#vox-doctor) — Automatisiert die Umgebungsprüfung.
- [Contributor Hub](../contributors/contributor-hub.md) — Wenn du einen Compiler-Bug gefunden hast.


