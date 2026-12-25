---
title: "Tutorial: Durabilidad del flujo de trabajo"
description: "Aprende a crear procesos resilientes y de larga duración usando flujos de trabajo y actividades de Vox respaldados por el diario duradero de VoxDb."
category: "Tutorials"
status: "current"
sort_order: 6
topic: "durable-workflows"
domain: "runtime"
authorship: "llm-assisted"
authorship_model: "claude-opus-4-6"
schema_type: "HowTo"
---
# Tutorial: Durabilidad del flujo de trabajo

<!-- kb:summary -->
Explica cómo construir procesos en segundo plano seguros ante fallos y reproducibles en Vox mediante declaraciones `activity` y `workflow` respaldadas por `VoxDbTracker`. Abarca ordinales de pasos duraderos, diseño de actividades idempotentes, opciones de reintento en bloques `with { ... }`, reproducción determinista entre reinicios y propagación explícita de errores `Result[T]` con `match`.
<!-- /kb:summary -->

> [!NOTE]
> **Lo que es cierto a partir de la Fase 6.** Los cuerpos de las actividades se ejecutan y registran en el diario real
> resultados. `workflow_wait` se suspende con una hora de reactivación persistida;
> `workflow_wait_signal` queda en espera hasta que llega la señal. `with { }` y
> `workflow.version` funcione. Los envoltorios generados por `vox build` usan el mismo
> motor `VoxDbTracker` como `vox mens workflow run`. Interp es Estable para
> el subconjunto con el cuerpo primero. Los flujos de trabajo anidados y la malla / `PopuliActivity` están
> no soportado (error explícito). Ver
> [Durabilidad real del flujo de trabajo](../architecture/true-workflow-durability-design-2026.md).

Aprende a construir procesos resilientes y de larga duración usando flujos de trabajo de Vox. Este tutorial explica el modelo de durabilidad que Vox admite actualmente: reproducción de flujos de trabajo interpretados, identificadores de actividad estables y actividades idempotentes.

> [!NOTE]
> `vox mens workflow ...` y los envoltorios de Rust generados comparten un único motor.
> Las llamadas anidadas a flujos de trabajo y la malla / `PopuliActivity` permanecen fuera del subconjunto.

## 1. El desafío de las tareas de larga duración

Las funciones asíncronas tradicionales pierden su estado si el servidor se reinicia o ocurre un error de red. Los flujos de trabajo de Vox lo resuelven persistiendo el ordinal y la salida de cada actividad completada en `VoxDbTracker`.

## 2. Definir un flujo de trabajo

Usa las palabras clave simples `activity` y `workflow` para describir la orquestación de larga duración con recuperación explícita mediante `Result[T]`:

```vox
{{#include ../../../examples/golden/getting_started.vox:logic}}
```

O combine la validación a nivel de dominio dentro de una canalización de verificación reproducible:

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

El bloque `with` proporciona opciones de ejecución para la actividad:
- `retries`: Número de intentos antes de que falle el paso del flujo de trabajo
- `timeout`: Duración máxima permitida para una sola ejecución
- `initial_backoff`: Retraso antes del primer reintento

## 3. Cómo funciona

1. **Seguimiento de pasos**: El entorno de ejecución interpretado registra el progreso de la actividad en las tablas de seguimiento de flujos de trabajo de Codex.
2. **Recuperación**: Si el flujo de trabajo se reinicia con la misma identidad de ejecución, el entorno de ejecución omite los pasos que se completaron correctamente leyendo su resultado del diario.
3. **Idempotencia**: Las actividades deben seguir siendo seguras de reintentar en caso de tiempo de espera agotado o fallo. La reproducción duradera de pasos no es lo mismo que una garantía universal de ejecución exactamente una vez.

## 4. Flujos de trabajo vs. tareas

| Característica | Tarea normal | Flujo de trabajo de Vox |
|---------|--------------|--------------|
| Supervivencia | Muere al reiniciar | El entorno de ejecución interpretado de flujos de trabajo reanuda los pasos |
| Reintento | `try/catch` manual| Soporte para `with { retries }` |
| Estado | En memoria | Seguimiento duradero de pasos |

## 5. Buenas prácticas

- **Idempotencia**: Las actividades deberían ser idempotentes, ya que podrían reintentarse tras un fallo.
- **Determinista**: La lógica del flujo de trabajo debe ser determinista. Evita usar `rand()` directamente dentro del cuerpo del flujo de trabajo; usa una actividad en su lugar.
- **ID de paso estables**: Usa valores `activity_id` explícitos para los pasos que esperas reanudar de forma segura entre reinicios. `with { id: "..." }` establece este valor.

---

**Próximos pasos**:
- [Investigación profunda y publicación en Scientia](tut-deep-research-and-scientia.mdx) — Orquesta pipelines de investigación en múltiples oleadas y de preparación para `arXiv.org`.
- [Bases de conocimiento, OpenWiki autorreparable y Doc Studio](tut-knowledgebase-and-openwiki.mdx) — Automatiza la sincronización y reparación de documentación de 5 capas en todo tu repositorio.
- [Sintaxis del lenguaje](../reference/ref-syntax.md) — Explora expresiones avanzadas de flujo de trabajo.
- [Primera aplicación](tut-first-app.md) — Integra un flujo de trabajo en tu lista de tareas.
