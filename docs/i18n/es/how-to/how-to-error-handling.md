---
title: "Guía práctica: Manejar errores de forma elegante"
description: "Aprende las mejores prácticas de gestión de errores en Vox para crear aplicaciones robustas."
category: "How-To Guides"
status: "current"
training_eligible: true

schema_type: "HowTo"
---
# Guía práctica: Manejar errores con elegancia

Aprende las mejores prácticas de gestión de errores en Vox para crear aplicaciones robustas y tolerantes a fallos.

## 1. El tipo `Result`

Vox utiliza el tipo funcional `Result[T, E]` para operaciones que pueden fallar, en lugar de excepciones estándar.

```vox
fn find_user(id: str) to Result[str] {
    if id is "" {
        return Error("Invalid ID")
    }
    return Ok(id)
}
```

## 2. Uso del operador `?`

El operador `?` proporciona una propagación de errores ergonómica. Si una expresión se evalúa como `Error`, la función contenedora devuelve ese error inmediatamente.

```vox
fn process_order(id: str) to Result[bool] {
    let user = find_user(id)?
    // `check_balance` might also return a Result
    // let balance = check_balance(user)?
    return Ok(true)
}
```

## 3. Manejo de errores

Vox te permite manejar tipos `Result` directamente mediante coincidencia de patrones exhaustiva. (La visualización de errores en la interfaz de usuario se cubre en el tutorial de islas).

```vox
fn describe_user(id: str) to str {
    let result = find_user(id)

    return match result {
        Ok(user)   => "Found: " + user
        Error(msg) => "Failed: " + msg
    }
}
```

## 4. Conversión de errores con `Result[T, E]`

Puedes transformar los resultados usando coincidencia de patrones explícita o envoltorios auxiliares.

```vox
fn get_user_name(id: str) to Result[str] {
    return match find_user(id) {
        Ok(user) => Ok(user)
        Error(e) => Error("User fetch failed: " + e)
    }
}
```

## 5. Precondiciones con `@require`

Para la seguridad de invariantes (aserciones que deben cumplirse antes de construir un valor), usa el decorador `@require` en la función constructora.

```vox
type Adult {
    name: str
    age: int
}

@require(age >= 18)
fn create_adult(name: str, age: int) to Adult {
    return { name: name, age: age }
}
```

Si la condición falla durante la instanciación, se desencadena un pánico (o se devuelve un error si se usa dentro de un contexto de constructor falible).

---

## Mejores prácticas

1. **Exponer resultados de forma temprana**: Expón siempre el tipo `Result` en lugar de intentar usar `unwrap()` o entrar en pánico dentro de las rutas web de producción.
2. **Contextualizar errores**: Usa `.map_err()` para añadir contexto a los errores de bajo nivel (p. ej., "Error de base de datos" -> "Error al guardar el usuario").
3. **Usa `?` para el flujo**: El operador `?` es la forma preferida de mantener un "camino feliz" al manejar la falibilidad.

---

## Resumen
- Usa `Result` para operaciones que pueden fallar de forma controlada.
- Usa `?` para propagar fácilmente `Error` hacia arriba por la pila de llamadas.
- Usa coincidencia de patrones con bloques `match` para desempaquetar e inspeccionar las ramas de forma segura.

## Relacionado
- [Sintaxis del lenguaje](../reference/ref-syntax.md) — Sintaxis para `match` y `?`.
- [Flujos de trabajo duraderos](../tutorials/tut-workflow-durability.md) — Recuperación automática de errores en tareas de larga duración.
