---
title: "Anleitung: KI-Agenten und MCP-Werkzeuge erstellen"
description: "Bauen Sie Ihre Vox-Logik zu wiederverwendbaren Werkzeugen für KI-Assistenten aus, binden Sie Agenten an die föderierte Wissensdatenbank von Vox an und definieren Sie MCP-Fähigkeiten."
category: "How-To Guides"
status: "current"
topic: "mcp-tools"
domain: "orchestration"
authorship: "llm-assisted"
authorship_model: "claude-opus-4-6"
schema_type: "HowTo"
keywords: ["MCP tools Vox", "AI agents tutorial", "Model Context Protocol programming", "build AI agents Rust"]
---

# Anleitung: KI-Agenten und MCP-Werkzeuge erstellen

<!-- kb:summary -->
Führt Entwickler durch die Bereitstellung typisierter Vox-Funktionen als Model Context Protocol (MCP)-Werkzeuge mithilfe des Schlüsselworts `tool`, das Zusammenstellen der Agenten-Orchestrierung mit `@require`-Guardrails, die Überprüfung von Endpunkten über HTTP/MCP sowie die Anbindung von Agenten an die 3-schichtige Federated Knowledge Base von Vox (`vox_kb_search`, `vox_kb_cite`, `vox_repo_query_text`) und an selbstheilende OpenWiki-Pipelines.
<!-- /kb:summary -->

Vox ist eine KI-native Sprache, was bedeutet, dass sie die Lücke zwischen High-Level-Geschäftslogik und dem Model Context Protocol (MCP) ohne Glue-Code schließt. Jede Vox-Funktion kann mit einem einzigen Schlüsselwort zu einem MCP-Werkzeug werden.

## 1. MCP-Werkzeuge erstellen

Jede Vox-Funktion kann mit dem Schlüsselwort `tool` als MCP-Werkzeug exportiert werden.

```vox
tool "Calculate the sum of two integers" sum(a: int, b: int) to int {
    return a + b
}
```

### Vergleich mit anderen Ansätzen:
- **Typsicherheit**: Wenn Ihre Funktion ein `Result[T, E]` zurückgibt, übernimmt Vox das Mapping der MCP-Fehlerantwort für Sie.
- **Keine Konfiguration**: Keine Manifeste zu pflegen. Die `tool`-Deklaration ist das Manifest.
- **Automatische Erkennung**: Werkzeuge werden während der Entwicklung automatisch vom `vox-orchestrator` erkannt.

---

## 2. Agentenrollen definieren

> [!NOTE]
> Die `agent`-Deklaration ist als Tombstone markiert – sie ist nicht in der aktiven Grammatik enthalten. Definieren Sie Agentenverhalten stattdessen als einfache Funktion und stellen Sie Fähigkeiten über `tool`-/`resource`-Deklarationen für die MCP-Erkennung bereit.

```vox
fn assistant_greet(name: str) to str {
    return "Hello " + name + ", how can I assist you today?"
}
```

### Agentenverhalten zusammensetzen
Da es kein dediziertes Agentenkonstrukt gibt, sind „Handoffs“ zwischen agentenähnlichen Funktionen lediglich gewöhnliche Funktionsaufrufe oder MCP-Werkzeugaufrufe, die von `vox-orchestrator` orchestriert werden.

---

## 3. Werkzeugerkennung und -ausführung

Um Ihre Werkzeuge für einen lokalen KI-Assistenten (wie Claude Desktop oder Cursor) bereitzustellen:

1. **MCP-Server starten**:
   ```bash
   vox run src/main.vox
   ```
2. **Logs beobachten**: Der Orchestrator listet alle registrierten Werkzeuge und Ressourcen auf.
3. **Verbinden**: Fügen Sie den generierten Endpunkt zu Ihrer `claude_desktop_config.json` hinzu.

---

## 4. Ihre Werkzeuge testen

Raten Sie niemals, ob ein Werkzeug funktioniert. Überprüfen Sie die Werkzeugregistrierung und Oberflächenparität anhand des generierten Servers mit `vox ci mcp-vox-surface-parity`.

```bash
# Test the 'search_docs' endpoint manually using standard tools
curl -X POST http://localhost:8080/api/tools/search_docs -d '{"query": "actors"}'
```

---

## 5. Sicherheit und Grenzen

Standardmäßig hat ein `tool` dieselben Berechtigungen wie Ihre kompilierte Vox-Binärdatei. Verwenden Sie den `@require`-Dekorator, um Laufzeit-Schutzmechanismen hinzuzufügen:

```vox
table User {
    name: str
}

tool "Delete user data"
@require(auth.is_admin(caller))
delete_data(id: Id[User]) to Result[str] {
    db.User.delete(id)
    return Ok("deleted")
}
```

Wenn die Vorbedingung fehlschlägt, gibt das MCP-Werkzeug einen "Tool execution failed"-Fehler mit dem spezifischen Grund des Verstoßes an das Modell zurück und verhindert so, dass das LLM unautorisierte Aktionen versucht.

---

## 6. Verankerung von Agenten in Vox' föderierter Wissensdatenbank & OpenWiki

Verbundene MCP-Clients erhalten automatisch Zugriff auf die integrierten Abruf- und Repository-Intelligenz-Werkzeuge von Vox (`vox_kb_search`, `vox_kb_cite`, `vox_kb_get`, `vox_repo_query_text` und `vox_repo_status`), sodass Agenten vor dem Schreiben von Code zeilenverankerte `#Lstart-Lend`-Zitate aus dem gesamten Dokumentations-Stammverzeichnis des Repositorys (`docs/src/` in Vox) und `~/.vox/library/` abrufen können.

Siehe die praktischen Anleitungen:
- [Tutorial: Wissensdatenbanken, selbstheilendes OpenWiki & das Doc Studio verwalten](../tutorials/tut-knowledgebase-and-openwiki.mdx)
- [Tutorial: Deep Research, Wissens-Preflight & Scientia-Publikation](../tutorials/tut-deep-research-and-scientia.mdx)

---

**Verwandte Referenz**:
- [MCP-Protokoll-SSOT](../reference/secrets-ssot.md)
- [Blaupause für den Agentic Loop](../explanation/why-vox-for-ai.md)
- [CLI-Referenz: vox mcp](../reference/cli.md)


