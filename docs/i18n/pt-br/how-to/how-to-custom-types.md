---
title: "Como fazer: Modelar Lógica de Domínio Complexa"
description: "Aprenda a usar o sistema de tipos expressivo do Vox."
category: "How-To Guides"
status: "current"
training_eligible: true

schema_type: "HowTo"
---
# Guia Prático: Modelar Lógica de Domínio Complexa

Aprenda a usar o sistema de tipos expressivo do Vox para modelar a lógica de domínio da sua aplicação de forma eficaz.

## 1. Tipos de Dados Algébricos (ADTs)

O Vox oferece suporte a ADTs (tipos soma) poderosos para representar um estado que pode ser uma de várias variantes.

```vox
type OrderStatus =
    | Pending
    | Processing(staff_id: str)
    | Shipped(tracking_number: str)
    | Delivered(timestamp: int)
```

## 2. Correspondência de Padrões

Use a expressão `match` para lidar com variantes de ADT com total segurança de tipos.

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

## 3. Compondo Structs

Agrupe dados relacionados em structs nomeadas.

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

## 4. Validação com `@require`

Adicione guardas de runtime aos seus tipos de dados usando o decorador `@require`.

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

## Resumo
- Descreva estados mutuamente exclusivos e variantes de dados de forma limpa usando ADTs (Sum Types).
- Evite estados inválidos com guardas de validação no construtor via `@require`.
- Faça correspondência de padrões para processar estritamente todas as possibilidades em tempo de compilação.

## Relacionados
- [Sintaxe da linguagem](../reference/ref-syntax.md) — Sintaxe completa do sistema de tipos.
- [Esquema de Banco de Dados](../reference/ref-db-surface.md) — Modelando o domínio com tabelas.
