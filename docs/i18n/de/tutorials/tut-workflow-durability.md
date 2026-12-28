---
title: "Tutorial: Workflow-Dauerhaftigkeit"
description: "Erfahren Sie, wie Sie resiliente, langlaufende Prozesse mit Vox-Workflows und -Aktivitäten auf Basis des dauerhaften VoxDb-Journals erstellen."
category: "Tutorials"
status: "current"
sort_order: 6
topic: "durable-workflows"
domain: "runtime"
authorship: "llm-assisted"
authorship_model: "claude-opus-4-6"
schema_type: "HowTo"
---
# Tutorial: Workflow-Dauerhaftigkeit

<!-- kb:summary -->
Erklärt, wie man absturzsichere, replay-fähige Hintergrundprozesse in Vox mithilfe von `activity`- und `workflow`-Deklarationen auf Basis von `VoxDbTracker` erstellt. Behandelt dauerhafte Schritt-Ordinalzahlen, idempotentes Activity-Design, Retry-Optionen in `with { ... }`-Blöcken, deterministisches Replay über Neustarts hinweg sowie explizite `Result[T]`-Fehlerweitergabe mit `match`.
<!-- /kb:summary -->

> [!NOTE]
> **Was mit Stand Phase 6 gilt.** Activity-Rümpfe werden ausgeführt und protokollieren echte
> Ergebnisse. `workflow_wait` parkt mit einer persistierten Aufwachzeit;
> `workflow_wait_signal` parkt, bis das Signal eintrifft. `with { }` und
> `workflow.version` funktionieren. Von `vox build` generierte Wrapper verwenden dieselbe
> `VoxDbTracker`-Engine wie `vox mens workflow run`. Interp ist stabil für
> die Body-First-Teilmenge. Verschachtelte Workflows und Mesh / `PopuliActivity` sind
> nicht unterstützt (lauter Fehler). Siehe
> [Echte Workflow-Dauerhaftigkeit](../architecture/true-workflow-durability-design-2026.md).

Erfahren Sie, wie Sie resiliente, langlaufende Prozesse mit Vox-Workflows erstellen. Dieses Tutorial erklärt das Konzept der dauerhaften Ausführung, das Vox heute unterstützt: interpretiertes Workflow-Replay, stabile Aktivitäts-IDs und idempotente Aktivitäten.

> [!NOTE]
> `vox mens workflow ...` und generierte Rust-Wrapper teilen sich eine Engine.
> Verschachtelte Workflow-Aufrufe und Mesh / `PopuliActivity` bleiben außerhalb der Teilmenge.

## 1. Die Herausforderung langlaufender Aufgaben

Herkömmliche asynchrone Funktionen verlieren ihren Zustand, wenn der Server neu startet oder ein Netzwerkfehler auftritt. Vox-Workflows lösen dies, indem sie die Ordnungszahl und die Ausgabe jeder abgeschlossenen Aktivität in `VoxDbTracker` persistieren.

## 2. Einen Workflow definieren

Verwende die reinen Schlüsselwörter `activity` und `workflow`, um langlaufende Orchestrierung mit expliziter Wiederherstellung über `Result[T]` zu beschreiben:

```vox
{{#include ../../../examples/golden/getting_started.vox:logic}}
```

Oder kombinieren Sie Validierung auf Domänenebene innerhalb einer replayfähigen Verifizierungspipeline:

```vox
activity verify_citation_hash(slug: str, hash_hex: str) to Result[str] {
    if len(hash_hex) < 8 {
        return Error("Digest too short for immutable journal")
    }
    return Ok("verified:" + slug + "@" + hash_hex)
}

workflow curate_research_entry(slug: str, hash_hex: str) to str {
    let outcome = verify_citation_hash(slug, hash_hex)
    match outcome {
        Ok(receipt) => "Persisted: " + receipt
        Error(reason) => "Quarantined: " + reason
    }
}
```

Der `with`-Block stellt Ausführungsoptionen für die Aktivität bereit:
- `retries`: Anzahl der Versuche, bevor der Workflow-Schritt fehlschlägt
- `timeout`: Maximal zulässige Dauer für eine einzelne Ausführung
- `initial_backoff`: Verzögerung vor dem ersten Wiederholungsversuch

## 3. Wie es funktioniert

1. **Schrittverfolgung**: Die interpretierte Laufzeit zeichnet den Aktivitätsfortschritt in den Workflow-Verfolgungstabellen von Codex auf.
2. **Wiederherstellung**: Wenn der Workflow mit derselben Ausführungsidentität neu gestartet wird, überspringt die Laufzeit erfolgreich abgeschlossene Schritte, indem sie deren Ergebnis aus dem Journal liest.
3. **Idempotenz**: Aktivitäten sollten bei einem Timeout oder Fehler weiterhin sicher wiederholt werden können. Dauerhaftes Replay von Schritten ist nicht dasselbe wie eine universelle Exactly-Once-Garantie.

## 4. Workflows im Vergleich zu Tasks

| Funktion | Reguläre Aufgabe | Vox-Workflow |
|---------|--------------|--------------|
| Überleben | Wird bei Neustart beendet | Interpretierte Workflow-Laufzeit setzt Schritte fort |
| Wiederholung | Manuelles `try/catch`| `with { retries }`-Unterstützung |
| Zustand | Im Arbeitsspeicher | Dauerhafte Schrittverfolgung |

## 5. Best Practices

- **Idempotenz**: Aktivitäten sollten idempotent sein, da sie nach einem Fehler möglicherweise erneut ausgeführt werden.
- **Deterministisch**: Die Workflow-Logik muss deterministisch sein. Vermeiden Sie die direkte Verwendung von `rand()` im Workflow-Rumpf; verwenden Sie stattdessen eine Activity.
- **Stabile Schritt-IDs**: Verwenden Sie explizite `activity_id`-Werte für Schritte, die sicher über Neustarts hinweg fortgesetzt werden sollen. `with { id: "..." }` legt dies fest.

---

**Nächste Schritte**:
- [Deep Research & Scientia-Publikation](tut-deep-research-and-scientia.mdx) — Orchestrieren Sie mehrwellige Forschungs- und `arXiv.org`-Staging-Pipelines.
- [Wissensdatenbanken, selbstheilendes OpenWiki & Doc Studio](tut-knowledgebase-and-openwiki.mdx) — Automatisieren Sie die 5-Schichten-Synchronisierung und -Reparatur der Dokumentation in Ihrem gesamten Repository.
- [Sprachsyntax](../reference/ref-syntax.md) — Erkunden Sie fortgeschrittene Workflow-Ausdrücke.
- [Erste App](tut-first-app.md) — Integriere einen Workflow in deine Aufgabenliste.
