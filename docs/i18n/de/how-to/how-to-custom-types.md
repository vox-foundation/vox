---
title: "Anleitung: Komplexe Domänenlogik modellieren"
description: "Erfahren Sie, wie Sie das ausdrucksstarke Typsystem von Vox verwenden."
category: "How-To Guides"
status: "current"
training_eligible: true

schema_type: "HowTo"
---
# Anleitung: Komplexe Domänenlogik modellieren

Erfahren Sie, wie Sie das ausdrucksstarke Typsystem von Vox nutzen, um die Domänenlogik Ihrer Anwendung effektiv zu modellieren.

## 1. Algebraische Datentypen (ADTs)

Vox unterstützt leistungsstarke ADTs (Summentypen) zur Darstellung eines Zustands, der eine von mehreren Varianten sein kann.

```vox
type OrderStatus =
    | Pending
    | Processing(staff_id: str)
    | Shipped(tracking_number: str)
    | Delivered(timestamp: int)
```

## 2. Pattern-Matching

Verwenden Sie den `match`-Ausdruck, um ADT-Varianten mit voller Typsicherheit zu behandeln.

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

## 3. Structs zusammensetzen

Gruppieren Sie zusammengehörige Daten in benannten Structs.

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

## 4. Validierung mit `@require`

Fügen Sie Ihren Datentypen mit dem `@require`-Decorator Laufzeit-Guards hinzu.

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

## Zusammenfassung
- Sich gegenseitig ausschließende Zustände und Datenvarianten sauber mithilfe von ADTs (Summentypen) beschreiben.
- Ungültige Zustände durch Validierungs-Guards im Konstruktor über `@require` vermeiden.
- Pattern-Matching, um alle Möglichkeiten zur Kompilierzeit strikt zu verarbeiten.

## Verwandte Themen
- [Sprachsyntax](../reference/ref-syntax.md) — Vollständige Syntax des Typsystems.
- [Datenbankschema](../reference/ref-db-surface.md) — Modellierung der Domäne mit Tabellen.
