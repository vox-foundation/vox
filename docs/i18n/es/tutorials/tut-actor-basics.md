---
title: "Tutorial: Actores persistentes y estado"
description: "Domina la concurrencia con estado en Vox. Aprende a definir, lanzar y persistir el estado de los actores entre reinicios del sistema."
category: "Tutorials"
status: "current"
sort_order: 4
topic: "actor-runtime"
domain: "runtime"
authorship: "llm-assisted"
authorship_model: "claude-opus-4-6"
schema_type: "HowTo"
---

# Tutorial: Actores persistentes y estado

<!-- kb:summary -->
Explica la concurrencia con estado en Vox mediante actores aislados respaldados por puntos de control duraderos del entorno de ejecución (`state_load` y `state_save`). Recorre los manejadores de mensajes de actores aislados, los patrones de mensajería asíncrona no bloqueante, las esperas de solicitud-respuesta y cómo `vox build` reduce las declaraciones de actores a tareas `tokio::spawn` y estructuras Rust tipadas `<Actor>State` sobre `vox_actor_runtime`.
<!-- /kb:summary -->

En Vox, los **actores** son la unidad principal de concurrencia con estado. A diferencia de las funciones estándar, un actor tiene **identidad** y **estado privado**. Este tutorial te guía paso a paso para crear un contador persistente que sobrevive a un fallo del sistema.

## 1. Definición del actor

Un actor se define con la palabra clave `actor`. Su estado interno es privado y solo es accesible mediante manejadores de mensajes.

```vox
fn Counter_increment(current: int) to int {
    let count = current + 1
    print("Count is " + count)
    return count
}
```

*Fuente: examples/golden/ref_actors.vox*

## 2. Creación e identidad

Para usar un actor, debes **lanzarlo**. Esto devuelve un `ActorRef`, que actúa como una capacidad para enviar mensajes.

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

## 3. El ciclo de vida: persistencia en acción

Los actores de Vox no están solo en memoria. Al usar `state_load` y `state_save`, vinculas la vida del actor al **entorno de ejecución duradero**.

1. **Generación**: El actor se crea en el registro de buzones del entorno de ejecución.
2. **Manejar**: Llega un mensaje; `state_load` obtiene el valor más reciente del almacén local SQLite/Codex.
3. **Guardar**: `state_save` garantiza que, incluso si finalizas el proceso con `kill -9`, el valor está a salvo.
4. **Reinicio**: Cuando el proceso se reanuda y el actor vuelve a instanciarse o se direcciona mediante su ID estable, continúa exactamente donde lo dejó.

## 4. Patrones: comunicación entre actores

Los actores pueden comunicarse entre sí. Como cada actor tiene su propio buzón, procesan los mensajes **secuencialmente**, pero se ejecutan en **paralelo** con otros actores.

```vox
fn LoggerActor_Log(msg: str) {
    print("[LOG]: " + msg)
}

fn WorkerActor_DoWork() {
    // Delegate logging to another actor
    LoggerActor_Log("Starting work...")
}
```

## 5. Entre bastidores: cómo se compilan los actores

Cuando ejecutas `vox build`, el compilador reduce las declaraciones de actor a código estructurado de backend en Rust (`crates/vox-codegen/src/codegen_rust/emit/workflow.rs`). `emit_actor_state_structs` genera una estructura de estado privada (`<Actor>State`) y `emit_fn_with_actor_handlers` emite funciones manejadoras que reciben `state: &mut <Actor>State`. La coordinación del entorno de ejecución se enruta a través de `vox_actor_runtime`:

| Construcción de Vox | Equivalente en Rust compilado |
| :--- | :--- |
| `actor X` | `struct XState` + funciones manejadoras que toman `&mut XState` |
| `state count: int` | Campo de estructura en `XState` |
| `spawn X()` | `tokio::spawn` + registro del buzón de la tarea |
| `ref.send msg()` | `mpsc::Sender::send` / `SubscriptionManager` |
| `await ref.get()` | Solicitud/respuesta a través del canal del entorno de ejecución |
| `state_load(key)` | `Codex::get_actor_state(actor_id, key)` |
| `state_save(key, v)` | `Codex::put_actor_state(actor_id, key, v)` |

## 6. Lista de verificación resumida

- [x] **Aislamiento**: El estado nunca se comparte; solo pasan mensajes entre actores.
- [x] **Persistencia**: Use `state_load`/`state_save` para el estado duradero.
- [x] **Concurrencia**: Usa `spawn` para crear unidades de trabajo independientes.
- [x] **No bloqueante**: Use `send` para notificaciones asíncronas.
- [x] **Solicitud-Respuesta**: Usa `await ref.handler()` para llamadas síncronas.

---

**Próximos pasos**:
- [Durabilidad del flujo de trabajo](tut-workflow-durability.md) — Orquesta procesos complejos de múltiples pasos y larga duración.
- [Explicación de actores y flujos de trabajo](../explanation/expl-actors-workflows.md) — Análisis en profundidad de la teoría.
- [Investigación profunda y publicación en Scientia](tut-deep-research-and-scientia.mdx) — Aplica la orquestación duradera de actores/flujos de trabajo a la investigación verificable en múltiples oleadas.
- [Gestión de bases de conocimiento y OpenWiki autorreparable](tut-knowledgebase-and-openwiki.mdx) — Documenta automáticamente canalizaciones de actor/flujo de trabajo en hubs OpenWiki de la capa 5.
- [Referencia de la CLI: vox run](../reference/cli.md#vox-run-file----args) — Ejecuta tus aplicaciones basadas en actores.


