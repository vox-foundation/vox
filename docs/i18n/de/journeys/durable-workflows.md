---
title: "Lernpfad: Zuverlässige Hintergrund-Workflows"
description: "So entkommen Sie fragilen externen Job-Queues mithilfe der nativen Durable Execution von Vox für zuverlässige Microservices."
category: "Getting Started"
sort_order: 2

schema_type: "HowTo"
---

# Reise: Zuverlässige Hintergrund-Workflows

## Die fragile Realität von Job-Queues

Wenn ein Benutzer eine Bestellung aufgibt, muss Ihr System möglicherweise eine Kreditkarte belasten, den Bestand reservieren und eine E-Mail versenden. Was passiert, wenn der Server auf halbem Weg zwischen dem Reservieren des Bestands und dem Versenden der E-Mail abstürzt?

Microservice-Entwickler greifen typischerweise zu komplexer Infrastruktur wie Celery, Sidekiq, Temporal, AWS Step Functions oder Kafka. Sie schreiben verworrene Kompensationslogik, manuelle Wiederholungsschleifen und verteilen kleine Code-Abschnitte auf verschiedene Dienste, nur um die Zuverlässigkeit von Aufgaben sicherzustellen. Das fragmentiert Ihre Geschäftslogik.

## Das Vox-Paradigma: Native dauerhafte Ausführung

Vox bietet dir von Haus aus **Durable Execution** mit einfachen `fn`-Deklarationen — die interpretierte Laufzeit übernimmt das Journaling automatisch.

Sie schreiben eine einzelne Funktion, die wie linearer, synchroner Code aussieht. Im Hintergrund zeichnet Vox das Ergebnis jeder `activity` in einem persistenten Journal oder in VoxDB auf. Wenn Ihr Server mitten in einem Workflow beendet wird, spielt Vox beim Neustart den Workflow-Zustand schnell erneut ab, überspringt die bereits abgeschlossenen Schritte nativ (ohne sie erneut auszuführen) und setzt die Ausführung genau in der Codezeile fort, an der sie unterbrochen wurde.

## Kern-Snippet: Einen Serverabsturz überstehen

```vox
activity charge_payment(amount: int, token: str) to Result[str] {
    if amount <= 0 {
        return Error("Invalid payment amount")
    }
    return Ok("tx_" + token)
}

activity send_email(user: str, message: str) to Result[str] {
    return Ok("sent to " + user + ": " + message)
}

workflow process_order(customer: str, amount: int, card_tok: str) to Result[str] {
    // 1. Charge via retryable activity.
    let payment = charge_payment(amount, card_tok) with { retries: 3, timeout: "30s", initial_backoff: "500ms" }

    // 2. Send email once payment succeeds.
    return match payment {
        Ok(payment_id) => send_email(customer, "Receipt for " + payment_id)
        Error(err) => Error(err)
    }
}
```

## Ausführen des Prozesses

1. Speichern Sie das Snippet in Ihrem Projekt.
2. Die Orchestrator-Laufzeit benötigt einen lokalen Zustandsspeicher, um Workflow-Zustände zu persistieren. Ausführen:

   ```bash
   vox run server.vox
   ```

Startet automatisch die Journal-Schicht, die Ihrem lokalen Speicher zugeordnet ist.

## Reifegrad und Einschränkungen

- **Reifegrad:** `spec_plus_runtime` — das dauerhafte Journal v1 ist Contract-First; Operator-UX und jeder Pfad für Sprachschlüsselwörter sollten anhand des neuesten ADR und der Compiler-Versionshinweise geprüft werden.
- **Einschränkungs-IDs:** [L-028](../../../contracts/journeys/limitations.v1.yaml) (Abschluss- und Skeleton-Richtlinien erstrecken sich über mehrere CI-Befehle, nicht über einen einzelnen Schalter).

## Vertiefungen

Um mehr über die theoretischen Einschränkungen und den architektonischen Aufbau der dauerhaften Workflows von Vox zu erfahren:

- **[Tutorial: Workflow-Dauerhaftigkeit](../tutorials/tut-workflow-durability.md)**: Eine Schritt-für-Schritt-Einführung in den Wiederherstellungsmechanismus.
- **[Erklärung: Dauerhafte Ausführung](../explanation/expl-durable-execution.md)**: Tiefer Einblick darin, wie Vox die Replay-Sicherheit verfolgt und die Idempotenz von Nebeneffekten sicherstellt.
- **[Vertrag für das dauerhafte Workflow-Journal v1](../adr/019-durable-workflow-journal-contract-v1.md)**: Der ADR, der das Speicherformat und die Einschränkungen für kompilierte Zustandsautomaten vorgibt.
