---
title: "Guía práctica: La capa de base de datos"
description: "Cómo realizar operaciones CRUD, consultas con seguridad de tipos e indexación utilizando la capa de base de datos integrada de Vox."
category: "How-To Guides"
status: "current"
training_eligible: true

schema_type: "HowTo"
---

# Guía práctica: Usar la capa de base de datos

Vox utiliza un paradigma de almacenamiento unificado conocido como Codex, que se compila en esquemas de base de datos SQLite y structs de Rust con seguridad de tipos. Nunca necesitas escribir migraciones en bruto; se derivan de forma determinista a partir de las estructuras de tus archivos.

## Definición de una tabla

Cualquier tipo struct declarado con la palabra clave `table` se convierte en una entidad de base de datos persistente.

```vox
table Note {
    title: str
    content: str
}
```

### Indexación para el rendimiento

Para acelerar las búsquedas en conjuntos de datos grandes, utiliza la palabra clave `index`. Vox determina el motor de almacenamiento óptimo (B-Tree o Hash) y genera el SQL automáticamente.

```vox
table Team {
    name: str
}

table User {
    email: str
    team_id: Id[Team]
}

// Index: speeds up email lookups
index User.unique_email on (email)

// Composite index: speeds up filtered team lookups
index User.by_team on (team_id, email)
```

> [!TIP]
> Indexa siempre las claves foráneas (como `Id[T]`) si planeas filtrar o hacer join sobre ellas con frecuencia.

## Accesores CRUD básicos

El módulo integrado `db` utiliza generación de código para inyectar accesores de tipado estático para todos tus tipos `table`.

- **Crear**:
  ```vox
  table Task {
      title: str
      done: bool
      priority: int
      owner: str
  }

  mutation create_task() to Result[int] {
      let new_id = db.Task.insert({
          title: "Clean desk",
          done: false,
          priority: 1,
          owner: "alice"
      })?
      return Ok(new_id)
  }
  ```
- **Lectura**:
  ```vox
  query read_task(task_id: int) to Result[str] {
      let found = db.Task.find(task_id)?
      return match found {
          Some(t) => Ok(t.title)
          None    => Ok("Not found")
      }
  }
  ```
- **Actualización**:
  ```vox
  mutation mark_task_done(task_id: int) to Result[Unit] {
      db.Task.update(task_id, {
          title: "Clean desk",
          done: true,
          priority: 1,
          owner: "alice"
      })?
      return Ok(Unit)
  }
  ```
- **Eliminar**:
  ```vox
  mutation remove_task(task_id: int) to Result[Unit] {
      db.Task.delete(task_id)?
      return Ok(Unit)
  }
  ```

## Filtrado avanzado

En lugar de la interpolación de cadenas sin procesar, usa las consultas de literales exactos de Vox para evitar ataques de inyección.

// Obtener parámetros simples de coincidencia exacta
```vox
query tasks_for_alice() to Result[int] {
    let alice_tasks = db.Task.filter({ owner: "alice" })?
    return Ok(len(alice_tasks))
}
```

// Consultas avanzadas de predicado-objeto
```vox
query urgent_open_tasks() to Result[int] {
    let urgent_tasks = db.Task.where({ priority: 10, done: false })?
    return Ok(len(urgent_tasks))
}
```

### Encadenamiento de consultas

Puedes aplicar límites y ordenamiento por múltiples campos, y seleccionar proyecciones de campos específicas mediante encadenamiento.

```vox
query top_priority_feed() to Result[int] {
    let feed = db.Task.where({ done: false }).order_by("priority", "desc").limit(10)?
    return Ok(len(feed))
}
```

## Protección de lecturas/escrituras con `query` y `mutation`

Por seguridad, rara vez debes exponer llamadas `db.*` directamente a las islas de UI o a los agentes. En su lugar, envuelve tus interacciones con la base de datos en funciones `query` (de solo lectura) y `mutation` (con escritura habilitada).

El compilador verifica que una función `query` no contenga operaciones `.insert`, `.update` ni `.delete`.

### Integridad transaccional con `mutation`

Cada función declarada con `mutation` se envuelve automáticamente en una transacción de base de datos. Si la función devuelve un `Error` o entra en pánico, la transacción se revierte.

```vox
table Account {
    balance: int
}

mutation transfer_funds(from_id: int, to_id: int, amount: int) to Result[Unit] {
    db.Account.update(from_id, { balance: 100 - amount })?
    db.Account.update(to_id, { balance: 100 + amount })?
    return Ok(Unit)
}
```

Internamente, esto utiliza `Codex::transaction` para garantizar el cumplimiento de ACID en la malla local de SQLite o distribuida de Turso.


## Conteo y agregación de filas

En lugar de recurrir a SQL sin procesar (que el validador de HIR rechaza para evitar la inyección y la desviación del esquema), usa auxiliares de colección tipados como `.count()` o `.all()`:

```vox
query total_task_count() to Result[int] {
    let total = db.Task.count()?
    return Ok(total)
}
```

## Una nota sobre Codex

Al ejecutar `vox-run`, la fuente de datos de respaldo es el Local Codex Store (un motor SQLite integrado en disco). Para la orquestación empresarial y las mallas de GPU de Populi, la base de datos se promueve de forma transparente y dinámica a clústeres de sincronización en la nube de Turso, ¡sin requerir ningún cambio en tus definiciones de esquema `.vox`!

---

**Temas relacionados**:
- [Referencia: Superficie de base de datos](../reference/ref-db-surface.md)
- [Tutorial: Tu primera aplicación](../tutorials/tut-first-app.md)
