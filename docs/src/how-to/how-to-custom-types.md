---
title: "How-To: Model Complex Domain Logic"
description: "Learn how to use Vox's expressive type system."
category: "How-To Guides"
status: "current"
training_eligible: true

schema_type: "HowTo"
code_anchors:
  - "crates/vox-compiler/src/lib.rs"
  - "examples/golden/nested_types.vox"
---
# How-To: Model Complex Domain Logic

Learn how to use Vox's expressive type system to model your application's domain logic effectively.

## 1. Algebraic Data Types (ADTs)

Vox supports powerful ADTs (sum types) for representing state that can be one of several variants.

```vox
type OrderStatus =
    | Pending
    | Processing(staff_id: str)
    | Shipped(tracking_number: str)
    | Delivered(timestamp: int)
```

## 2. Pattern Matching

Use the `match` expression to handle ADT variants with full type safety.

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

## 3. Composing Structs

Group related data into named structs.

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

## 4. Validation with `@require`

Add runtime guards to your data types using the `@require` decorator.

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

## Summary
- Describe mutually exclusive states and data variants cleanly using ADTs (Sum Types).
- Avoid invalid states with constructor validation guards via `@require`.
- Pattern match to strictly process all possibilities at compile time.

## Related
- [Language Syntax](../reference/ref-syntax.md) — Full type system syntax.
- [Database Schema](../reference/ref-db-surface.md) — Modeling domain with tables.

## Live Reference (Auto-Synced)

<!-- openwiki:auto:start id="crate-overview:vox-ast" -->
- **Crate:** `vox-ast` · **Layer:** `L0` · **Kind:** `library` · **Manifest:** [`crates/vox-ast/Cargo.toml`](../../../crates/vox-ast/Cargo.toml) · **API:** [`vox-ast`](../api/vox-ast.generated.md)
- **Description:** Pure-data Vox AST: declarations, expressions, statements, patterns, type-syntax, scalar mapping, and source spans. serde-only L0 leaf extracted from vox-compiler (re-exported there as `vox_compiler::ast`).
<!-- openwiki:auto:end -->
