---
title: "Recorrido: Flujos de trabajo fiables en segundo plano"
description: "Cómo escapar de las frágiles colas de trabajos externas usando la ejecución duradera nativa de Vox para la fiabilidad de los microservicios."
category: "Getting Started"
sort_order: 2

schema_type: "HowTo"
---

# Recorrido: Flujos de trabajo fiables en segundo plano

## La frágil realidad de las colas de trabajos

Cuando un usuario envía un pedido, es posible que tu sistema deba realizar un cargo en una tarjeta de crédito, reservar inventario y enviar un correo electrónico. ¿Qué sucede cuando el servidor se cae a mitad de camino entre reservar el inventario y enviar el correo electrónico?

Los desarrolladores de microservicios suelen recurrir a infraestructura compleja como Celery, Sidekiq, Temporal, AWS Step Functions o Kafka. Escribes lógica de compensación enrevesada, bucles de reintento manuales y separas pequeños fragmentos de código en distintos servicios solo para garantizar la fiabilidad de las tareas. Esto fragmenta tu lógica de negocio.

## El paradigma de Vox: ejecución duradera nativa

Vox te ofrece **Ejecución duradera** lista para usar mediante declaraciones `fn` simples — el entorno de ejecución interpretado gestiona automáticamente el registro en diario.

Escribes una única función que parece código lineal y síncrono. Entre bastidores, Vox registra el resultado de cada `activity` en un diario persistente o en VoxDB. Si tu servidor se detiene abruptamente a mitad de un flujo de trabajo, al reiniciarse Vox reproduce rápidamente el estado del flujo de trabajo, omite de forma nativa los pasos ya completados (sin volver a ejecutarlos) y reanuda la ejecución en la línea exacta de código donde se quedó.

## Fragmento esencial: sobrevivir a una caída del servidor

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

## Ejecución del proceso

1. Guarda el fragmento en tu proyecto.
2. El entorno de ejecución del orquestador requiere un almacén de estado local para persistir los estados de los flujos de trabajo. Ejecutando:

   ```bash
   vox run server.vox
   ```

Iniciará automáticamente la capa de diario asignada a tu almacenamiento local.

## Madurez y limitaciones

- **Madurez:** `spec_plus_runtime` — el diario duradero v1 prioriza el contrato; la UX del operador y cada ruta de palabra clave del lenguaje deben verificarse frente al último ADR y las notas de la versión del compilador.
- **Identificadores de limitación:** [L-028](../../../contracts/journeys/limitations.v1.yaml) (la política de completado y esqueleto abarca varios comandos de CI, no una sola opción).

## Análisis en profundidad

Para obtener más información sobre las restricciones teóricas y la estructura arquitectónica de los flujos de trabajo duraderos de Vox:

- **[Tutorial: Durabilidad del flujo de trabajo](../tutorials/tut-workflow-durability.md)**: Un recorrido paso a paso del mecanismo de recuperación.
- **[Explicación: Ejecución duradera](../explanation/expl-durable-execution.md)**: Análisis en profundidad de cómo Vox rastrea la seguridad de repetición y garantiza la idempotencia de los efectos secundarios.
- **[Contrato de diario de flujo de trabajo duradero v1](../adr/019-durable-workflow-journal-contract-v1.md)**: El ADR que dicta el formato de almacenamiento y las restricciones impuestas a las máquinas de estado compiladas.
