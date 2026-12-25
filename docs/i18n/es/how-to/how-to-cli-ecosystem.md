---
title: "Ecosistema y herramientas"
description: "Descripción general del flujo de trabajo del compilador, empaquetador, gestor de paquetes, ejecutor de pruebas y herramientas LSP de la CLI de vox."
category: "How-To Guides"
training_eligible: true

schema_type: "HowTo"
---
# Ecosistema y herramientas

> **Nota:** Esta página describe la experiencia de desarrollo **prevista**. El binario **`crates/vox-cli`** implementa actualmente un **subconjunto** de comandos (`build`, `check`, `test`, `run`, `bundle`; `fmt` / `install` fallan hasta que se conecten; `lsp`). Opciones actuales de referencia: **[`ref-cli.md`](../reference/cli.md)**.

Vox incluye una cadena completa de herramientas de desarrollo: compilador, empaquetador, ejecutor de pruebas, formateador, gestor de paquetes y servidor de lenguaje — que convergen en la CLI **`vox`** como punto de entrada principal.

---

## Comandos de la CLI

### `vox build`

Compila un archivo `.vox` a Rust y TypeScript:

```bash
# Basic build
vox build app.vox -o dist
```

El modo de observación y otras banderas pueden llegar más adelante; usa `vox build --help` y [`ref-cli.md`](../reference/cli.md) para ver lo que el binario expone **ahora**.

**Estructura típica de salida (CLI mínima)** — los nombres de archivo varían según el programa; Rust queda en `target/generated/`:
```text
dist/
├── backend/      # Generated Rust (Axum server)
│   ├── src/
│   │   └── main.rs
│   └── Cargo.toml
└── frontend/     # Generated TypeScript (React)
    ├── src/
    │   └── App.tsx
    └── package.json
```

### `vox bundle`

Distribuye un único binario enlazado estáticamente que contiene frontend + backend + SQLite:

```bash
# Release build targeting Linux
vox bundle app.vox --release --target x86_64-unknown-linux-musl

# Debug build (default)
vox bundle app.vox
```

### `vox test`

Ejecutar funciones decoradas con `@test`:

```bash
vox test tests.vox
```

Esto compila las funciones de prueba en bloques `#[test]` de Rust y las ejecuta con `cargo test`.

### `vox fmt`

**Binario mínimo hoy:** `vox fmt` **finaliza con un error** hasta que `vox-fmt` coincida con el AST actual. El trabajo de formateo reside en el crate `vox-fmt`.

```bash
vox fmt app.vox
```

Consulta [`ref-cli.md`](../reference/cli.md).

### `vox lsp`

Iniciar el servidor del Protocolo de Servidor de Lenguaje:

```bash
vox lsp
```

Consulta [Servidor de lenguaje](#language-server-lsp) a continuación para obtener más detalles.

### Gestión de paquetes (`vox add` / `vox sync` / `vox pm`)

**`vox install` se ha eliminado** (sin subcomando de CLI). Use **`vox add`**, **`vox lock`**, **`vox sync`** y **`vox pm`** según [`reference/cli.md`](../reference/cli.md); consulte la correspondencia completa en [`pm-migration-2026.md`](../reference/pm-migration-2026.md).

### `vox vendor`

Árboles sin conexión: usa **`vox pm vendor`**. Primero rellena `.vox_modules/dl/` con **`vox sync`**.

---

## Servidor de lenguaje (LSP)

El crate `vox-lsp` proporciona soporte para IDE mediante el [Language Server Protocol](https://microsoft.github.io/language-server-protocol/).

### Características actuales

| Característica | Estado |
|---------|--------|
| Diagnósticos de errores de sintaxis | ✅ Implementado |
| Diagnósticos de errores de tipo | ✅ Implementado |
| Ir a la definición | 🔜 Planificado |
| Completado | 🔜 Planificado |
| Info al pasar el cursor | 🔜 Planificado |

### Configuración

1. Compila el servidor LSP:
   ```bash
   cargo build --release -p vox-lsp
   ```

2. Configura tu editor:

**VS Code** (con la extensión `vox-vscode` o configuración manual):
   ```json
   "vox.lsp.serverPath": "/path/to/target/release/vox-lsp"
   ```

El servidor LSP integra el pipeline completo del compilador — al guardar un archivo, vuelve a ejecutar el analizador léxico, el analizador sintáctico y el verificador de tipos para proporcionar diagnósticos en tiempo real.

---

## Gestor de paquetes (`vox-package`)

El gestor de paquetes de Vox utiliza un **almacén direccionable por contenido (CAS)** respaldado por libSQL/Turso.

### Cómo funciona

```text
store(data) → SHA3-256 hash
get(hash)   → data
```

Todos los artefactos se almacenan según su hash de contenido:
- **Determinista** — el mismo contenido siempre produce el mismo hash
- **Deduplicación** — los artefactos idénticos comparten una única copia almacenada
- **Integridad** — el contenido se puede verificar frente a su hash en cualquier momento

### Backends de base de datos

| Modo | Caso de uso |
|------|----------|
| Remoto (Turso) | Producción — base de datos alojada en la nube |
| SQLite local | Desarrollo — almacenamiento en archivo local |
| En memoria | Pruebas — base de datos efímera |
| Réplica integrada | Híbrido — caché local con sincronización en la nube |

### Búsqueda semántica de código

El gestor de paquetes incluye un normalizador de **indexación de De Bruijn** que elimina los nombres de los identificadores de los nodos del AST y reemplaza las variables ligadas por índices posicionales. Esto permite detectar código semánticamente idéntico independientemente de las diferencias de nomenclatura.

```text
bind_name(namespace, name, hash)    # Map a name to content
lookup_name(namespace, name) → hash # Resolve a name to content
search_code_snippets(query, limit)  # Vector-similarity search
```

### Memoria del agente

El almacén también gestiona la memoria del agente para funciones impulsadas por IA:

```text
recall_async(agent, type, limit, min_importance)  # Query with relevance filtering
```

---

## Instalación

Página canónica: [Instalar Vox](../reference/installation.md).

### Desde el código fuente (funciona actualmente)

Requisitos previos: Rust **1.98.1** (`rust-toolchain.toml`), Node.js >= 18, compilador de C (gcc/clang/MSVC).

```bash
cargo install --locked --path crates/vox-cli
```

### Planificado: voxup

El comando de una línea al estilo de rustup **no está publicado**. No canalices `https://voxlang.org/voxup` a una shell hasta que [Instalar Vox](../reference/installation.md) marque ese canal como funcional. Desde una copia del repositorio, los scripts **no aceptan argumentos**:

```bash
sh scripts/install.sh        # Linux / macOS
.\scripts\install.ps1        # Windows (PowerShell)
```

> **Nota:** Node.js y npm son necesarios en el entorno de ejecución para `vox bundle` y `vox run` (andamiaje del frontend). Copia `.env.example` a `.env` para configurar claves de API opcionales.

---

## Desarrollo

### Compilación

```bash
cargo build --workspace
```

### Pruebas

```bash
cargo test --workspace
```

### Linting

```bash
cargo fmt --all -- --check    # Format check
cargo clippy --workspace      # Lint check
```

---

## Próximos pasos

- [Guía del lenguaje](../reference/ref-syntax.md) — Referencia completa de sintaxis y características
- [Arquitectura del compilador](../explanation/expl-architecture.md) — Detalles internos del pipeline
- [Actores y flujos de trabajo](../explanation/expl-actors-workflows.md) — Concurrencia y ejecución duradera
- [Ejemplos](examples-corpus.md) — Programas de ejemplo anotados

