---
title: "Recorrido: datos full-stack en un solo archivo"
description: "Cómo publicar un modelo de base de datos y un componente de interfaz de usuario sin escribir una capa de API separada en Vox."
category: "Getting Started"
sort_order: 3

schema_type: "HowTo"
---

# Recorrido: Datos full-stack en un solo archivo

## El impuesto de la duplicación en el desarrollo web moderno

Para crear una simple "lista de tareas" o mostrar un registro de base de datos en la mayoría de las aplicaciones modernas, debes duplicar la estructura de datos en tres capas distintas:

1. **La base de datos**: Una migración SQL o un esquema de Prisma (`table tasks...`).
2. **El ORM del backend**: La lógica estructural que sirve de puente entre la base de datos y la lógica (p. ej., un struct de Rust).
3. **La capa de API**: Un endpoint HTTP de Express/Axum para serializar la estructura a JSON.
4. **El frontend**: Una `interface Task { id: string, title: string }` de TypeScript que refleja la salida de la consulta.

Esto causa una fricción extrema cuando cambia un solo campo, rompiendo las API y obligando a los desarrolladores a saltar entre cinco archivos para el más mínimo ajuste de datos.

## El paradigma de Vox: sin capa de API

Vox te permite declarar esto desde una única fuente de verdad. Una sola definición `table` se compila en la estructura de Rust correcta y los enlaces de SQLite. Una sola función `server`/`query`/`mutation` crea un controlador de Axum *y* el cliente de serialización de TypeScript correspondiente (`vox-client.ts`). Luego, una declaración `component` llama directamente a la función del servidor como si fuera nativa del cliente de React.

Evitas escribir código repetitivo. La sincronización de estado y la comprobación de tipos ocurren de forma segura en toda la pila vertical en tiempo de compilación.

## Fragmento principal: El corte vertical

A continuación se muestra un frontend de React y un backend de Rust completos y funcionales en un solo archivo `.vox`.

```vox
// 1. DDL & Struct defined once entirely.
table Task {
    title: str
    done: bool
    owner: str
}

// 2. Server query and mutation automatically generated. Typed args enforce contract.
query list_tasks() to int {
    return len(db.Task.all())
}

mutation create_task(title: str, owner: str) to Result[str] {
    db.Task.insert({ title: title, done: false, owner: owner })?
    return Ok("created")
}

// 3. UI logic emitted as a plain React component (TSX) for the external frontend.
component TaskList() {
    state count: int = 0
    view: column(gap=2) {
        text() { "Tasks" }
    }
}

// Server Side Routing mapped directly to the UI elements.
routes {
    "/" to TaskList
}
```

## Ejecución del proceso

1. Coloca el código en `src/main.vox`.
2. Inicializar y ejecutar:

   ```bash
   vox build src/main.vox -o dist
   vox run src/main.vox
   ```

3. Vox compilará instantáneamente el tipo `Task` en un struct de Rust, creará automáticamente la tabla de SQLite mediante Codex, lanzará el servidor Axum y compilará el paquete de React.

## Madurez y limitaciones

- **Madurez:** `beta` — la pila web y los enlaces de Codex son superficies de desarrollo activo; verifica con los ejemplos de referencia para tu versión del compilador.
- **ID de limitaciones:** [L-021](../../../contracts/journeys/limitations.v1.yaml) (los almacenes de Codex locales del espacio de trabajo frente a los canónicos pueden divergir si las rutas de entorno están mal configuradas).

## Análisis en profundidad

Para examinar cómo el compilador maneja esto de forma transparente:

- **[Detalles de la arquitectura del compilador](../explanation/expl-architecture.md)**
- **[ADR 010 — TanStack como la columna vertebral web de Vox](../adr/010-tanstack-web-spine.md)**: Por qué los componentes de React generados por Vox usan TanStack Query por debajo para mantener el estado reactivo sin pantallas de carga.
- **[Plan de interoperabilidad con frontend externo 2026](../architecture/external-frontend-interop-plan-2026.md)**: Cómo una aplicación React externa importa componentes emitidos por Vox y llama a endpoints de Vox mediante el `vox-client.ts` generado.
- **[Explicación: Arquitectura web de Vox e interoperabilidad con TypeScript](../reference/vox-web-stack.md)**: SSOT que explica los límites de compilación entre el AST de Vox y la emisión de archivos `.tsx`.
