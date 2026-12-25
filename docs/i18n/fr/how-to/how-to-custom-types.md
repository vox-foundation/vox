---
title: "Guide pratique : Modéliser une logique métier complexe"
description: "Apprenez à utiliser le système de types expressif de Vox."
category: "How-To Guides"
status: "current"
training_eligible: true

schema_type: "HowTo"
---
# Guide pratique : Modéliser une logique métier complexe

Apprenez à utiliser le système de types expressif de Vox pour modéliser efficacement la logique métier de votre application.

## 1. Types de données algébriques (ADT)

Vox prend en charge de puissants ADT (types somme) pour représenter un état pouvant correspondre à l'une de plusieurs variantes.

```vox
type OrderStatus =
    | Pending
    | Processing(staff_id: str)
    | Shipped(tracking_number: str)
    | Delivered(timestamp: int)
```

## 2. Filtrage par motif

Utilisez l'expression `match` pour gérer les variantes ADT avec une sûreté de typage complète.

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

## 3. Composer des structures

Regroupez les données associées dans des structures nommées.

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

## 4. Validation avec `@require`

Ajoutez des gardes au runtime à vos types de données à l'aide du décorateur `@require`.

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

## Résumé
- Décrivez proprement des états mutuellement exclusifs et des variantes de données à l'aide d'ADT (types somme).
- Évitez les états invalides avec des gardes de validation de constructeur via `@require`.
- Utiliser le filtrage par motif pour traiter strictement toutes les possibilités à la compilation.

## Voir aussi
- [Syntaxe du langage](../reference/ref-syntax.md) — Syntaxe complète du système de types.
- [Schéma de base de données](../reference/ref-db-surface.md) — Modélisation du domaine avec des tables.
