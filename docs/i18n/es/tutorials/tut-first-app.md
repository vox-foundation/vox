---
title: "Tutorial: Creación de una lista de tareas colaborativa"
description: "Crea una aplicación de tareas full-stack de principio a fin con Vox: tablas de esquema, consultas, mutaciones, componentes reactivos, enrutamiento y ejecución en vivo."
category: "Tutorials"
status: "current"
sort_order: 2
topic: "code-generation"
domain: "language"
authorship: "llm-assisted"
authorship_model: "claude-opus-4-6"
schema_type: "HowTo"
---
# Tutorial: Creación de una lista de tareas colaborativa

<!-- kb:summary -->
Tutorial full-stack paso a paso para crear una aplicación persistente de lista de tareas en un único módulo `.vox`. Abarca inicializar un espacio de trabajo con `vox init`, declarar un esquema `table Task` respaldado por SQL, añadir endpoints `query` y `mutation` con propagación de errores `Result[str]`, crear un `component` reactivo de interfaz de usuario con enlaces de ruta y ejecutar `vox check`, `vox build` y `vox run`.
<!-- /kb:summary -->

Aprende a crear una lista de tareas full-stack en un solo archivo `.vox`: una `table`, una `query`, una `mutation`, un `component` y una ruta.

Comienza aquí después del bosquejo en [Primeros pasos §2](tut-getting-started.md). La salida del compilador lado a lado es el [recorrido full-stack](tut-fullstack-walkthrough.mdx). Los pasos de instalación se encuentran en [Instalación de Vox](../reference/installation.md).

![Dos computadoras portátiles compartiendo una lista de tareas a través de un servidor y una base de datos](../assets/collaborative-task-list.png)

## 1. Inicialización del proyecto

Crea un nuevo directorio e inicializa una aplicación de Vox:

```bash
mkdir vox-task-list
cd vox-task-list
vox init
```

## 2. Definir el modelo de datos

Abre `src/main.vox`. Empezaremos definiendo qué es una "Tarea". Usando la palabra clave `table`, creamos una tabla persistente de base de datos.

```vox
table Task {
    title: str
    done: bool
}
```

## 3. Implementar la lógica del servidor

A continuación, agregamos funciones `mutation` y `query` para interactuar con la base de datos.

```vox
query get_tasks() to int {
    return len(db.Task.all())
}

mutation create_task(title: str) to Result[str] {
    db.Task.insert({ title: title, done: false })?
    return Ok("created")
}
```

## 4. Construir la interfaz de usuario

Ahora crearemos el frontend usando una declaración `component`. Los componentes de Vox usan una sintaxis similar a JSX y se compilan en componentes React/TSX simples consumidos por el frontend externo.

```vox
component TaskList() {
    view: text() { "Hello Vox" }
}
```

## 5. Conectándolo todo

Finalmente, mapeamos una ruta a nuestro componente `TaskList`.

```vox
routes {
    "/" to TaskList
}
```

## 6. Compilar y ejecutar

Compila tu aplicación e inicia el servidor de desarrollo:

```bash
vox check src/main.vox
vox build src/main.vox
vox run src/main.vox
```

¡Visita `http://localhost:3000` para ver tu lista de tareas colaborativa en acción!

---

**Próximos pasos**:
- [Recorrido interactivo full-stack](tut-fullstack-walkthrough.mdx) — Inspecciona la salida generada de SQL, Axum y React TSX lado a lado.
- [Lista de verificación de puntos de control](tut-first-vox-app-checkpoints.md) — Verifica tu canalización mínima de compilación y ejecución.
- [Conceptos básicos de actores](tut-actor-basics.md) — Añade colaboración en tiempo real con estado compartido.
- [Flujos de trabajo duraderos](tut-workflow-durability.md) — Automatiza los recordatorios de tareas.
- [Gestión de bases de conocimiento y OpenWiki autorreparable](tut-knowledgebase-and-openwiki.mdx) — Genera hubs de OpenWiki de 5 capas a partir de tu esquema y tus rutas automáticamente.
- [Investigación profunda y publicación en Scientia](tut-deep-research-and-scientia.mdx) — Conecta benchmarks empíricos al ciclo virtuoso de investigación a publicación.
