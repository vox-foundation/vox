---
title: "Reise: Resiliente KI-Agenten entwickeln"
description: "So nutzen Sie die native MCP-Integration, den Vektorspeicher und die Typsicherheit von Vox, um zuverlässige, zustandsbehaftete KI-Agenten ohne fragile LLM-Orchestrierungsschichten zu erstellen."
category: "Getting Started"
sort_order: 1

schema_type: "HowTo"
keywords: ["build resilient AI agents", "durable agentic workflows", "LLM programming guide", "MCP agent tools"]
---

# Lernpfad: Resiliente KI-Agenten entwickeln

## Die kaputte Realität der LLM-Orchestrierung

Einen intelligenten KI-Agenten zu entwickeln bedeutet in der Regel, Sprachmodelle provisorisch an Ihren Anwendungszustand zu kleben. Dafür müssen Sie fragile Python-Skripte oder komplexe TypeScript-Orchestratoren wie Langchain schreiben.

Sobald Ihr Agent ein Werkzeug zuverlässig ausführen, JSON-Antworten von Werkzeugaufrufen parsen, Fehlversuche wiederholen und einen zustandsbehafteten Speicher der Interaktion pflegen muss, explodiert die Infrastrukturkomplexität. LLMs halluzinieren Argumente, lassen verschachtelte Felder weg und zerstören Ihre Anwendungslogik.

## Das Vox-Paradigma: Integrierte, typsichere Orchestrierung

Vox wurde explizit als KI-native Programmiersprache konzipiert. Sie benötigen keine externe Orchestrierungsbibliothek, um einen Agenten zu erstellen, da Vox nativ Werkzeugschemas für das Model Context Protocol (MCP) generiert und zustandsbehaftete LLM-Anfragen nativ koordiniert.

In Vox wird das Chaos generativer Modelle durch die Zero-Null-Garantien des Compilers (`Result` und `Option`) begrenzt. Sie definieren die festen Grenzen; Vox kümmert sich um die Infrastruktur.

## Kern-Snippet: Ein Agenten-Werkzeug erstellen

Indem du ein einfaches `tool` deklarierst, parst Vox den Docstring, die Typen und die Rückgabestruktur und verwandelt deine Funktion in ein sofort ausführbares Schema für dein LLM.

```vox
type SearchResult =
    | Found(text: str, score: int)
    | NotFound(query: str)

tool "search_knowledge: Search the knowledge base for documents matching the query" search_knowledge(query: str, max_results: int) to SearchResult {
    if max_results <= 0 {
        return NotFound(query)
    }
    return Found("Document matching " + query, 95)
}

server get_answer(user_question: str) to Result[str] {
    let hit = search_knowledge(user_question, 5)
    return match hit {
        Found(text, _score) => Ok(text)
        NotFound(q) => Error("No documents found for: " + q)
    }
}
```

## Ausführen des Prozesses

1. Speichern Sie das obige Snippet in einem Einstiegspunkt wie `src/agent.vox`.
2. Kompilieren und ausführen:

   ```bash
   vox build src/agent.vox
   vox run src/agent.vox
   ```

3. Vox startet den Entwicklungsserver. Die Endpunkte sind sofort abfragbar, und im MCP-Modus werden Ihre Agent-Werkzeuge automatisch zur Erkennung bekannt gemacht.

## Reifegrad und Einschränkungen

- **Reifegrad:** `beta` für `tool`-förmige Beispiele – Compiler- und MCP-Registry-Pfade entwickeln sich weiter; betrachten Sie Snippets als Orientierung, nicht als Garantie dafür, dass jedes Feld den ausgelieferten Schemas entspricht.
- **Einschränkungs-IDs:** [L-001](../../../contracts/journeys/limitations.v1.yaml) (die Dokumentation stellt partielle MCP-Oberflächen möglicherweise übertrieben dar), [L-023](../../../contracts/journeys/limitations.v1.yaml) (die Parität der MCP-Werkzeug-Registry ist eine fortlaufende Wartungsaufgabe).

## Vertiefende Einblicke

Um dieses Muster wirklich horizontal zu skalieren, sehen Sie sich an, wie Vox KI-Orchestrierung unter der Haube implementiert:

- **[Anleitung: KI-Agenten & MCP-Werkzeuge erstellen](../how-to/how-to-ai-agents.md)**: Erkunden Sie komplexere Integrationsschleifen.
- **[MCP-Bereitstellung aus der Vox-Sprache](../archive/research-2026-q1/mcp-vox-language-exposure.md)**: SSOT, die erklärt, wie Dekoratoren in die MCP-JSON-Schema-Spezifikation übersetzt werden.
- **[Socrates-Anti-Halluzinationsprotokoll](../adr/005-socrates-anti-hallucination-ssot.md)**: Wie Vox fehlerhaft aufgebaute Agentenausgaben bewertet und ablehnt, bevor sie Ihre Ausführungsschleife erreichen.
