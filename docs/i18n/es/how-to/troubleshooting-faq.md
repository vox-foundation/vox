---
title: "Preguntas frecuentes sobre solución de problemas"
description: "Solución de problemas operativos en la CLI de Vox, MCP, LSP, el panel de control y el entorno de colaboradores."
category: "How-To Guides"
status: "current"
training_eligible: true

schema_type: "HowTo"
---

# Preguntas frecuentes de solución de problemas — Vox ↔ Integración de agentes de IA

Esta página es para correcciones operativas.

Si quieres respuestas sobre el producto o la arquitectura, consulta las principales [preguntas frecuentes de Vox](../explanation/faq.md).

## Problemas comunes y soluciones

---

### Tiempo de espera de conexión agotado de `vox-orchestrator-mcp`
**Causa**: Falta el binario `vox-orchestrator-mcp` o no se encuentra en la ruta esperada. El agente de IA lee la ruta del binario desde `vox-agent.json`.

**Solución**:
```bash
# Build the binary
cargo build -p vox-mcp

# Check it exists
ls target/debug/vox-mcp*

# Re-run doctor
vox doctor
```

Si estás usando una compilación de lanzamiento, asegúrate de que `vox-agent.json` apunte a `target/release/vox-mcp`.

---

### `vox-lsp` no se inicia o el LSP se bloquea
**Causa**: El binario LSP no está compilado o entra en pánico al iniciar con un proyecto no válido.

**Solución**:
```bash
# Build the LSP binary
cargo build -p vox-lsp

# Run it manually to see errors
target/debug/vox-lsp --stdio 2>&1 | head -20
```

Comprueba `target/debug/vox-lsp.stderr.log` si existe.

---

### Conflicto de puerto en `vox gui`
**Causa**: El puerto `8080` (predeterminado) ya está en uso.

**Solución**:
```bash
# Check what's using the port
netstat -ano | findstr :8080

# Kill the process by PID (Windows)
taskkill /PID <PID> /F

# Or launch on a different port
VOX_GUI_PORT=8090 vox gui
```

---

### El autocompletado de shell no funciona
**Solución**: Genera y carga los autocompletados para tu shell:

```bash
# Bash
vox completions bash > ~/.local/share/bash-completion/completions/vox

# Zsh
vox completions zsh > ~/.zfunc/_vox

# PowerShell
vox completions powershell >> $PROFILE
```

---

### Fallo en `vox_map_agent_session`
**Causa**: El ID de sesión ya está mapeado o el agente no existe.

**Solución**: Comprueba las asignaciones actuales de sesión a agente en el entorno de ejecución del orquestador, o reinicia el servidor MCP: `vox mcp`.

---

### Errores de compilación del espacio de trabajo tras la actualización
**Causa**: Una estructura AST o HIR de Vox incorporó un nuevo campo obligatorio (p. ej., `filter_fields`).

**Solución**: Ejecuta `cargo check --workspace` y lee los errores específicos `E0063` de campo faltante. Estos son cambios estructurales en el sistema de tipos de Vox y requieren agregar el nuevo campo en el sitio de construcción.

---

### Agente con alcance en los archivos incorrectos
**Causa**: La línea `scope:` en `.vox/agents/<agent>.md` no coincide con la ruta del archivo editado.

**Corrección**: Actualiza `.vox/agents/<agent>.md` para actualizar el campo `scope:` del agente.

---

### La GUI no muestra agentes
**Causa**: El orquestador no tiene agentes activos. Los agentes solo se crean cuando se envían tareas.

**Corrección**: Envía una tarea mediante una sesión de IA para generar un agente y luego recarga la GUI.
---

## Diagnósticos del compilador y códigos de error

El compilador de Vox proporciona códigos de diagnóstico estructurados para ayudarte a ti (y a los agentes de IA) a corregir el código rápidamente.

### `E0001`: Discrepancia en el número de argumentos
**Mensaje**: `Argument count mismatch: expected X arguments, found Y`
**Causa**: Llamaste a una función con un número incorrecto de parámetros.
**Solución**: Haz coincidir la firma de la función. Si quieres argumentos opcionales, usa `Option[T]`.

### `E0002`: Discrepancia en el tamaño de la tupla
**Mensaje**: `Tuple size mismatch: expected X, found Y`
**Causa**: Se intenta desestructurar o asignar una tupla de diferentes longitudes.

### `E0003`: Discrepancia en la aridad de la función
**Mensaje**: `Function arity mismatch: expected X, found Y`
**Causa**: Ocurre durante el paso de funciones de orden superior cuando la firma del callback no coincide con el número de parámetros esperado.

### `E0063`: Faltan campos de registro
**Mensaje**: `Missing record fields: [field_name]`
**Causa**: Instanciaste un struct o una tabla sin proporcionar todos los campos obligatorios que no son Option.
**Solución**: Proporciona los campos faltantes o actualiza la definición de tipo para usar `Option[T]`.

### `E0101`: Asignación inmutable
**Mensaje**: `Cannot assign to immutable variable X`
**Causa**: Intento de mutar una variable no declarada con `mut`.
**Solución**: Cambia `let x = ...` por `let mut x = ...`.

### `E0404`: Fallo en la búsqueda de módulos
**Mensaje**: `Failed to resolve module X`
**Causa**: El archivo o crate importado no se encuentra en la ruta de búsqueda.
**Solución**: Comprueba tus rutas de `import` y asegúrate de que la dependencia esté en tu proyecto o listada en `vox.lock`.

---

## Operaciones adicionales
- [FAQ de Vox](../explanation/faq.md) — Preguntas y respuestas arquitectónicas y conceptuales.
- [`vox doctor`](../reference/cli.md#vox-doctor) — Automatiza la verificación del entorno.
- [Centro de colaboradores](../contributors/contributor-hub.md) — Si has encontrado un error en el compilador.


