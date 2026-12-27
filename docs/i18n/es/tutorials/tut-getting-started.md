---
title: "Primeros pasos: del entorno de pruebas de 60 segundos a Full-Stack y Axis IDE"
description: "Ejecuta tu primer programa .vox en 60 segundos, crea una aplicación full-stack de un solo archivo en 5 minutos y lanza Axis Agent Workbench en 15 minutos."
category: "Tutorials"
status: "current"
sort_order: 1
topic: "language-grammar"
domain: "language"
authorship: "llm-assisted"
authorship_model: "claude-opus-4-6"
schema_type: "HowTo"
keywords: ["Vox installation", "getting started Vox", "AI programming language tutorial", "Rust TypeScript compiler"]
code_anchors:
  - "examples/golden/getting_started.vox"
  - "crates/vox-cli/src/main.rs"
---

# Primeros pasos: del sandbox de 60 segundos a full-stack y Axis IDE

<!-- kb:summary -->
Esta guía de inicio rápido lleva a los desarrolladores a través de Vox en tres etapas prácticas: primero, ejecutar `.vox` de inmediato en el entorno de pruebas del compilador en el navegador o en el intérprete aislado `vox run` en 60 segundos sin espera de compilación; segundo, crear en 5 minutos una aplicación full-stack de un solo archivo que combine declaraciones `table`, `query`, `mutation`, `server`, `component` y `tool`; y tercero, compilar la CLI `vox` desde el código fuente en 15 minutos para ejecutar registros duraderos de `workflow`/`activity` e iniciar el entorno de trabajo de escritorio Vox Axis.
<!-- /kb:summary -->

Elige la profundidad inicial que coincida con lo que quieres construir ahora mismo:

```vox-diagram
graph {
    direction: right
    node T1: "60 Seconds: Zero-Install Playground & vox run"
    node T2: "5 Minutes: Single-File Full-Stack App"
    node T3: "15 Minutes: Source Build, Workflows & Axis GUI"
    T1 -> T2
    T2 -> T3
}
```

---

## 1. Sandbox sin instalación en 60 segundos

**No** necesitas compilar el espacio de trabajo de Rust para probar Vox. Puedes ejecutar programas `.vox` de inmediato en el [Entorno de pruebas interactivo del compilador `.vox`](../index.mdx#try-it) o, si `vox` ya está en tu `PATH`, ejecutar cualquier script `.vox` directamente en el intérprete aislado por capacidades (`vox run --interp`).

Crea un único archivo `hello_tasks.vox`:

```vox
table Task {
    title: str
    done:  bool
}

query count_tasks() to int {
    return len(db.Task.all())
}

tool "Mark a task complete in the database" complete_task(id: Id[Task]) to Result[str] {
    db.Task.delete(id)?
    return Ok("done")
}

mutation seed_and_complete() to Result[str] {
    let id = db.Task.insert({ title: "Run Vox in 60 seconds", done: false })?
    print("Tasks queued: " + str(count_tasks()))
    let status = complete_task(id)?
    print("Tasks remaining: " + str(count_tasks()))
    return Ok(status)
}
```

Ejecútalo inmediatamente en el intérprete sin ningún paso de compilación de Rust:

```bash
vox run --interp hello_tasks.vox
```

Qué ocurre en esas 22 líneas:
- **`table Task { ... }`** define una tabla en memoria o en Turso/SQLite con una clave primaria tipada (`Id[Task]`).
- **`query count_tasks() to int`** declara una consulta de base de datos de solo lectura.
- **`tool "..." complete_task(...) to Result[str]`** expone una herramienta del Model Context Protocol (MCP) invocable por IA que devuelve `Result[str]` (`Ok` o `Error`) en lugar de lanzar excepciones ocultas.

---

## 2. Aplicación full-stack de un solo archivo en 5 minutos

Esta sección es solo el esbozo: un archivo, algunas declaraciones y luego `vox check` y `vox run`. La construcción de la lista de tareas está en [Primera aplicación full-stack](tut-first-app.md). La salida lado a lado de SQL, Axum y React está en el [recorrido full-stack](tut-fullstack-walkthrough.mdx).

Cuando estés listo para convertir un script en una aplicación web full-stack (esquema de base de datos + endpoints HTTP de Rust Axum + interfaz de usuario React/TypeScript), genera la estructura inicial de un proyecto:

```bash
vox init my-app
cd my-app
```

Abre `src/main.vox`. Un solo archivo `.vox` declara tu modelo de datos, los endpoints del servidor backend, el componente de interfaz reactiva y las rutas HTTP:

```vox
table Note {
    title: str
    content: str
    created_at: str
}

server add_note(title: str, content: str) to Result[str] {
    return Ok("Added: " + title)
}

server list_notes() to Result[str] {
    return Ok("[]")
}

component App() {
    view: column(raw_class="app") {
        heading(level=1) { "My Vox App" }
        text() { "Edit src/main.vox to get started" }
    }
}

routes {
    "/" to App
}
```

### Cómo un solo archivo `.vox` se compila a 4 destinos

![Un archivo .vox ramificándose en una base de datos, un servidor y una interfaz de navegador](../assets/one-file-three-layers.png)

| Declaración | Propósito | Qué emite `vox build` |
|---|---|---|
| `table Note { ... }` | Única fuente de verdad para los datos | DDL de SQLite/Turso + diff de migración + estructuras de fila tipadas en Rust/TS |
| `server add_note(...)` | Endpoint de escritura del backend | Controlador de ruta tipado de Rust Axum con propagación de errores `Result[T]` |
| `server list_notes()` | Endpoint de lectura del backend | Controlador de rutas tipado de Rust Axum + cliente fetch de TypeScript generado |
| `component App()` | Interfaz de usuario reactiva del navegador | Componente de TypeScript / React (`.tsx`) |
| `routes { "/" to App }` | Tabla de enrutamiento de URL | Enlaces del enrutador de cliente y servidor |

Verifica los tipos y ejecuta tu aplicación:

```bash
vox check src/main.vox
vox run src/main.vox
```

---

## 3. Arnés de agentes en 15 minutos, flujos de trabajo duraderos y GUI de Axis

> [!NOTE]
> **Compilación de `vox` desde el código fuente:** Las compilaciones del espacio de trabajo previas a la versión 1.0 compilan el compilador de Rust, el orquestador y los crates nativos del entorno de ejecución desde el código fuente (`rust-toolchain.toml` fija el canal de Rust del espacio de trabajo). Consulta [Instalación de Vox](../reference/installation.md) para ver los requisitos previos de la plataforma.

### Paso 1: Instalar y luego verificar

Instala desde el código fuente con [Instalar Vox](../reference/installation.md#quick-install-from-source). Los mismos comandos de clonación y `cargo install` están en el [README del repositorio](https://github.com/vox-foundation/vox#trying-it). Este tutorial no los repite. Luego confirma la cadena de herramientas:

```bash
vox doctor
```

### Paso 2: Añadir un flujo de trabajo duradero a prueba de fallos

A diferencia de las funciones ordinarias que pierden el estado si un servidor se reinicia a mitad de una solicitud, los bloques `activity` y `workflow` registran el ordinal de cada paso en SQLite/Turso para que las ejecuciones interrumpidas se reproduzcan de forma determinista:

```vox
activity charge_card(amount_cents: int) to Result[str] {
    if amount_cents > 50000 {
        return Error("Amount exceeds single-charge limit")
    }
    return Ok("tx_verified_9001")
}

workflow process_subscription(amount_cents: int) to str {
    let res = charge_card(amount_cents)
    match res {
        Ok(tx) => "Charged receipt: " + tx
        Error(reason) => "Declined: " + reason
    }
}
```

### Paso 3: Iniciar el entorno de trabajo de escritorio Vox Axis

Inicia el demonio del orquestador y abre [Vox Axis Desktop Workbench](../how-to/how-to-axis-workbench.md) (`vox-gui`) para inspeccionar llamadas en vivo a herramientas MCP, los controles de postura de riesgo/embrague de Loquela (`Alt+1..4`), el Estudio de Documentación Multiformato no modal (`Read | Split | Edit`) y el Atlas de Arquitectura 3D `VRBS ROMA`:

```bash
cargo run -p vox-gui
```

![Doc Studio no modal acoplado a la derecha junto a la vista de la base de conocimientos de memoria en Vox Axis](../assets/axis/doc-reader-arcane.webp)

### Paso 4: Consulta tu base de conocimiento, OpenWiki y el bucle de investigación profunda

Una vez que Vox esté ejecutándose en tu proyecto (o en cualquier repositorio existente de Rust, TypeScript, Python o Go incorporado mediante `vox repo init`), puedes buscar en tu base de conocimientos federada de 3 capas, generar una OpenWiki autorreparable de 5 capas o ejecutar una síntesis profunda auditada por citas:

```bash
vox kb status
vox ci wiki-sync --polyglot --status
vox research run "How do Vox durable workflows journal activity steps?" --lane fast --json
```

## Próximos pasos

Cada enlace se encarga de una sola tarea. Permanece en esa página para esa tarea.

- **[Investigación profunda, verificación previa y publicación Scientia](tut-deep-research-and-scientia.mdx)** — enmarcar investigaciones con arquetipos estadísticos, dirigir `+1 Wave Refinement`, delimitar `Index Now` frente a la cuarentena y preparar paquetes `arXiv.org` de 7 etapas.
- **[Bases de conocimiento, OpenWiki con autorreparación y Doc Studio](tut-knowledgebase-and-openwiki.mdx)** — federa `vox_baseline` + `~/.vox/library/` + `docs/wiki/`, genera hubs OpenWiki de 5 capas con delimitadores automáticos protegidos, ejecuta autorreparación de nivel 1/nivel 2 y redacta documentación multiformato.
- **[Primera aplicación full-stack](tut-first-app.md)** — completa la lista de tareas: mutaciones, componente y ruta.
- **[Recorrido interactivo full-stack](tut-fullstack-walkthrough.mdx)** — compara un archivo `.vox` con el SQL, Axum y React que emite.
- **[UI con llamadas de vista VUV](tut-ui-integration.md)** — componer árboles de `component`, iteración y kwargs de estilo tipados.
- **[Usar un componente de React desde Vox](use-a-react-component-from-vox.md)** — importar un componente de React existente.
- **[Actores](tut-actor-basics.md)** — actores persistentes e identidad.
- **[Flujos de trabajo duraderos](tut-workflow-durability.md)** — actividades reproducibles, temporizadores y recuperación ante fallos. El flujo de trabajo corto de la sección 3 no es esa lección.
- **[Banco de trabajo de escritorio de Vox Axis](../how-to/how-to-axis-workbench.md)** — controles de postura de Loquela, anclajes `@kb`, Doc Dock no modal y disposición de paneles.
- **Adaptadores publicados** — [Qwen3 0.6B](https://huggingface.co/vox-foundation/vox-mens-qwen3-0.6b), [1.7B](https://huggingface.co/vox-foundation/vox-mens-qwen3-1.7b), [4B](https://huggingface.co/vox-foundation/vox-mens-qwen3-4b) y el [índice](https://huggingface.co/vox-foundation/vox-mens-index). `vox mens hub download --repo vox-foundation/vox-mens-qwen3-4b --output-dir <dir>` obtiene una tarjeta cuando `vox-ml-cli` se compila con `mens-hf-hub`. El adaptador de 8B no es público.
- **[Referencia de sintaxis del lenguaje](../reference/ref-syntax.md)** — tipos, coincidencia de patrones y decoradores.
