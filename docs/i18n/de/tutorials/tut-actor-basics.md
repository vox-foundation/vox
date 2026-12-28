---
title: "Tutorial: Persistente Actors & Zustand"
description: "Meistern Sie zustandsbehaftete Nebenläufigkeit in Vox. Lernen Sie, Actor-Zustände zu definieren, zu erzeugen und über Systemneustarts hinweg zu persistieren."
category: "Tutorials"
status: "current"
sort_order: 4
topic: "actor-runtime"
domain: "runtime"
authorship: "llm-assisted"
authorship_model: "claude-opus-4-6"
schema_type: "HowTo"
---

# Tutorial: Persistente Actors & Zustand

<!-- kb:summary -->
Erklärt zustandsbehaftete Nebenläufigkeit in Vox mithilfe isolierter Actors, die durch dauerhafte Laufzeit-Checkpoints (`state_load` und `state_save`) gesichert sind. Führt durch isolierte Actor-Message-Handler, nicht blockierende asynchrone Messaging-Muster sowie Request-Response-Awaits und zeigt, wie `vox build` Actor-Deklarationen in `tokio::spawn`-Tasks und typisierte Rust-`<Actor>State`-Structs über `vox_actor_runtime` überführt.
<!-- /kb:summary -->

In Vox sind **Actors** die primäre Einheit für zustandsbehaftete Nebenläufigkeit. Im Gegensatz zu Standardfunktionen besitzt ein Actor eine **Identität** und einen **privaten Zustand**. Dieses Tutorial führt durch die Erstellung eines persistenten Zählers, der einen Systemabsturz überlebt.

## 1. Den Actor definieren

Ein Actor wird mit dem Schlüsselwort `actor` definiert. Sein interner Zustand ist privat und nur über Nachrichten-Handler zugänglich.

```vox
fn Counter_increment(current: int) to int {
    let count = current + 1
    print("Count is " + count)
    return count
}
```

*Quelle: examples/golden/ref_actors.vox*

## 2. Erzeugung und Identität

Um einen Actor zu verwenden, müssen Sie ihn **spawnen**. Dies gibt eine `ActorRef` zurück, die als Capability zum Senden von Nachrichten dient.

```vox
fn GlobalCounter_Increment(cur: int, amount: int) to int {
    return cur + amount
}

fn GlobalCounter_Get(cur: int) to int {
    return cur
}

fn demo_actors() to int {
    // Increment the counter by 5
    let next = GlobalCounter_Increment(0, 5)

    // Retrieve the current value
    let val = GlobalCounter_Get(next)

    return val
}
```

## 3. Der Lebenszyklus: Persistenz in Aktion

Vox-Actors existieren nicht nur im Arbeitsspeicher. Mit `state_load` und `state_save` bindest du die Lebensdauer des Actors an die **persistente Laufzeit**.

1. **Spawn**: Der Actor wird in der Mailbox-Registrierung der Laufzeit erstellt.
2. **Verarbeiten**: Eine Nachricht trifft ein; `state_load` ruft den neuesten Wert aus dem lokalen SQLite/Codex-Speicher ab.
3. **Speichern**: `state_save` stellt sicher, dass der Wert selbst dann sicher ist, wenn der Prozess mit `kill -9` beendet wird.
4. **Neustart**: Wenn der Prozess fortgesetzt und der Actor neu erzeugt oder über seine stabile ID adressiert wird, macht er genau dort weiter, wo er aufgehört hat.

## 4. Muster: Actor-Kommunikation

Actors können miteinander kommunizieren. Da jeder Actor eine eigene Mailbox hat, verarbeitet er Nachrichten **sequenziell**, läuft aber **parallel** zu anderen Actors.

```vox
fn LoggerActor_Log(msg: str) {
    print("[LOG]: " + msg)
}

fn WorkerActor_DoWork() {
    // Delegate logging to another actor
    LoggerActor_Log("Starting work...")
}
```

## 5. Hinter den Kulissen: Wie Actors kompiliert werden

Wenn Sie `vox build` ausführen, überführt der Compiler Actor-Deklarationen in strukturierten Rust-Backend-Code (`crates/vox-codegen/src/codegen_rust/emit/workflow.rs`). `emit_actor_state_structs` generiert ein privates State-Struct (`<Actor>State`), und `emit_fn_with_actor_handlers` erzeugt Handler-Funktionen, die `state: &mut <Actor>State` entgegennehmen. Die Laufzeitkoordination erfolgt über `vox_actor_runtime`:

| Vox-Konstrukt | Kompiliertes Rust-Äquivalent |
| :--- | :--- |
| `actor X` | `struct XState` + Handler-Funktionen, die `&mut XState` entgegennehmen |
| `state count: int` | Struct-Feld in `XState` |
| `spawn X()` | `tokio::spawn` + Task-Mailbox-Registrierung |
| `ref.send msg()` | `mpsc::Sender::send` / `SubscriptionManager` |
| `await ref.get()` | Anfrage/Antwort über Laufzeitkanal |
| `state_load(key)` | `Codex::get_actor_state(actor_id, key)` |
| `state_save(key, v)` | `Codex::put_actor_state(actor_id, key, v)` |

## 6. Zusammenfassungs-Checkliste

- [x] **Isolation**: Zustand wird niemals geteilt; zwischen Actors werden nur Nachrichten ausgetauscht.
- [x] **Persistenz**: Verwenden Sie `state_load`/`state_save` für dauerhaften Zustand.
- [x] **Nebenläufigkeit**: Verwende `spawn`, um unabhängige Arbeitseinheiten zu erstellen.
- [x] **Nicht blockierend**: Verwenden Sie `send` für asynchrone Benachrichtigungen.
- [x] **Request-Response**: Verwenden Sie `await ref.handler()` für synchrone Aufrufe.

---

**Nächste Schritte**:
- [Workflow-Dauerhaftigkeit](tut-workflow-durability.md) — Komplexe, mehrstufige, langlaufende Prozesse orchestrieren.
- [Erklärung zu Actors & Workflows](../explanation/expl-actors-workflows.md) — Tiefgehender Einblick in die Theorie.
- [Deep Research & Scientia-Publikation](tut-deep-research-and-scientia.mdx) — Wenden Sie dauerhafte Actor-/Workflow-Orchestrierung auf verifizierbare Forschung in mehreren Wellen an.
- [Wissensdatenbanken & selbstheilendes OpenWiki verwalten](tut-knowledgebase-and-openwiki.mdx) — Actor-/Workflow-Pipelines in Layer-5-OpenWiki-Hubs automatisch dokumentieren.
- [CLI-Referenz: vox run](../reference/cli.md#vox-run-file----args) — Führen Sie Ihre Actor-basierten Anwendungen aus.


