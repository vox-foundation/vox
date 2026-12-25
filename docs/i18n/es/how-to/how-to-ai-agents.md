---
title: "Guía práctica: Crear agentes de IA y herramientas MCP"
description: "Expande tu lógica de Vox en herramientas reutilizables para asistentes de IA, conecta agentes a la Base de Conocimiento Federada de Vox y define capacidades de MCP."
category: "How-To Guides"
status: "current"
topic: "mcp-tools"
domain: "orchestration"
authorship: "llm-assisted"
authorship_model: "claude-opus-4-6"
schema_type: "HowTo"
keywords: ["MCP tools Vox", "AI agents tutorial", "Model Context Protocol programming", "build AI agents Rust"]
---

# Guía práctica: crear agentes de IA y herramientas MCP

<!-- kb:summary -->
Guía a los desarrolladores para exponer funciones tipadas de Vox como herramientas del Model Context Protocol (MCP) mediante la palabra clave `tool`, componer la orquestación de agentes con protecciones `@require`, verificar endpoints a través de HTTP/MCP y conectar agentes a la Base de Conocimientos Federada de 3 capas de Vox (`vox_kb_search`, `vox_kb_cite`, `vox_repo_query_text`) y a los pipelines autorreparables de OpenWiki.
<!-- /kb:summary -->

Vox es un lenguaje nativo de IA, lo que significa que cierra la brecha entre la lógica de negocio de alto nivel y el Model Context Protocol (MCP) sin código de enlace. Cualquier función de Vox puede convertirse en una herramienta MCP con una sola palabra clave.

## 1. Creación de herramientas MCP

Cualquier función de Vox se puede exportar como una herramienta MCP mediante la palabra clave `tool`.

```vox
tool "Calculate the sum of two integers" sum(a: int, b: int) to int {
    return a + b
}
```

### Comparación con otros enfoques:
- **Seguridad de tipos**: Si tu función devuelve un `Result[T, E]`, Vox gestiona el mapeo de la respuesta de error de MCP por ti.
- **Configuración cero**: No hay manifiestos que mantener. La declaración `tool` es el manifiesto.
- **Descubrimiento automático**: Las herramientas son descubiertas automáticamente por `vox-orchestrator` durante el desarrollo.

---

## 2. Definición de roles de agentes

> [!NOTE]
> La declaración `agent` está retirada (tombstoned) — no forma parte de la gramática activa. En su lugar, define el comportamiento del agente como una función normal y expón las capacidades mediante declaraciones `tool`/`resource` para el descubrimiento de MCP.

```vox
fn assistant_greet(name: str) to str {
    return "Hello " + name + ", how can I assist you today?"
}
```

### Composición del comportamiento del agente
Dado que no existe una construcción de agente dedicada, las "transferencias" entre funciones de tipo agente son simplemente llamadas a funciones ordinarias o invocaciones de herramientas MCP orquestadas por `vox-orchestrator`.

---

## 3. Descubrimiento y ejecución de herramientas

Para exponer tus herramientas a un asistente de IA local (como Claude Desktop o Cursor):

1. **Ejecutar el servidor MCP**:
   ```bash
   vox run src/main.vox
   ```
2. **Observar registros**: El orquestador listará todas las herramientas y recursos registrados.
3. **Conectar**: Añade el endpoint generado a tu `claude_desktop_config.json`.

---

## 4. Probar tus herramientas

Nunca adivines si una herramienta funciona. Verifica el registro de herramientas y la paridad de superficie con respecto al servidor generado usando `vox ci mcp-vox-surface-parity`.

```bash
# Test the 'search_docs' endpoint manually using standard tools
curl -X POST http://localhost:8080/api/tools/search_docs -d '{"query": "actors"}'
```

---

## 5. Seguridad y límites

De forma predeterminada, una `tool` tiene los mismos permisos que tu binario compilado de Vox. Usa el decorador `@require` para añadir protecciones en el entorno de ejecución:

```vox
table User {
    name: str
}

tool "Delete user data"
@require(auth.is_admin(caller))
delete_data(id: Id[User]) to Result[str] {
    db.User.delete(id)
    return Ok("deleted")
}
```

Si la precondición falla, la herramienta MCP devuelve un error "Tool execution failed" al modelo con el motivo específico de la violación, lo que impide que el LLM intente acciones no autorizadas.

---

## 6. Fundamentación de agentes en la base de conocimientos federada de Vox y OpenWiki

Los clientes MCP conectados obtienen acceso automáticamente a las herramientas integradas de recuperación e inteligencia de repositorio de Vox (`vox_kb_search`, `vox_kb_cite`, `vox_kb_get`, `vox_repo_query_text` y `vox_repo_status`), lo que permite a los agentes obtener citas `#Lstart-Lend` ancladas a líneas en la raíz de documentación del repositorio (`docs/src/` en Vox) y en `~/.vox/library/` antes de escribir código.

Consulta los recorridos prácticos:
- [Tutorial: Gestión de bases de conocimiento, OpenWiki autorreparable y el Doc Studio](../tutorials/tut-knowledgebase-and-openwiki.mdx)
- [Tutorial: Investigación profunda, verificación previa de conocimiento y publicación en Scientia](../tutorials/tut-deep-research-and-scientia.mdx)

---

**Referencia relacionada**:
- [SSOT del protocolo MCP](../reference/secrets-ssot.md)
- [Plano del bucle agéntico](../explanation/why-vox-for-ai.md)
- [Referencia de la CLI: vox mcp](../reference/cli.md)


