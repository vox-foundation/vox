---
title: "Guía práctica: modelar lógica de dominio compleja"
description: "Aprende a usar el expresivo sistema de tipos de Vox."
category: "How-To Guides"
status: "current"
training_eligible: true

schema_type: "HowTo"
---
# Guía práctica: Modelar lógica de dominio compleja

Aprende a usar el expresivo sistema de tipos de Vox para modelar eficazmente la lógica de dominio de tu aplicación.

## 1. Tipos de datos algebraicos (ADT)

Vox admite potentes ADT (tipos suma) para representar un estado que puede ser una de varias variantes.

```vox
type OrderStatus =
    | Pending
    | Processing(staff_id: str)
    | Shipped(tracking_number: str)
    | Delivered(timestamp: int)
```

## 2. Coincidencia de patrones

Usa la expresión `match` para manejar variantes de ADT con total seguridad de tipos.

```vox
fn describe_status(status: OrderStatus) to str {
    return match status {
        Pending         => "Waiting for staff"
        Processing(id)  => "Being handled by " + id
        Shipped(track)  => "In transit: " + track
        Delivered(ts)   => "Package reached destination"
    }
}
```

## 3. Composición de structs

Agrupa datos relacionados en structs con nombre.

```vox
type Address {
    street: str
    city:   str
    zip:    int
}

type Customer {
    name:  str
    email: str
    shipping_address: Address
}
```

## 4. Validación con `@require`

Añade guardas en el entorno de ejecución a tus tipos de datos usando el decorador `@require`.

```vox
type UserAccount {
    username: str
    password: str
}

@require(len(password) > 8)
fn create_user_account(username: str, password: str) to UserAccount {
    return { username: username, password: password }
}
```

## Resumen
- Describir estados mutuamente excluyentes y variantes de datos de forma limpia usando ADT (tipos suma).
- Evita estados inválidos con guardas de validación en el constructor mediante `@require`.
- Usa coincidencia de patrones para procesar estrictamente todas las posibilidades en tiempo de compilación.

## Relacionado
- [Sintaxis del lenguaje](../reference/ref-syntax.md) — Sintaxis completa del sistema de tipos.
- [Esquema de base de datos](../reference/ref-db-surface.md) — Modelado del dominio con tablas.
