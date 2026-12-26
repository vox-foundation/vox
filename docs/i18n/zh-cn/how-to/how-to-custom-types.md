---
title: "操作指南：对复杂领域逻辑建模"
description: "了解如何使用 Vox 富有表现力的类型系统。"
category: "How-To Guides"
status: "current"
training_eligible: true

schema_type: "HowTo"
---
# 操作指南：为复杂领域逻辑建模

了解如何使用 Vox 富有表现力的类型系统有效地为应用程序的领域逻辑建模。

## 1. 代数数据类型 (ADTs)

Vox 支持强大的 ADT（和类型），用于表示可以是多个变体之一的状态。

```vox
type OrderStatus =
    | Pending
    | Processing(staff_id: str)
    | Shipped(tracking_number: str)
    | Delivered(timestamp: int)
```

## 2. 模式匹配

使用 `match` 表达式以完全类型安全的方式处理 ADT 变体。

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

## 3. 组合结构体

将相关数据分组为具名结构体。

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

## 4. 使用 `@require` 进行验证

使用 `@require` 装饰器为你的数据类型添加运行时守卫。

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

## 摘要
- 使用 ADT（和类型）清晰地描述互斥状态和数据变体。
- 通过 `@require` 构造函数验证守卫避免无效状态。
- 使用模式匹配在编译时严格处理所有可能性。

## 相关
- [语言语法](../reference/ref-syntax.md) — 完整的类型系统语法。
- [数据库模式](../reference/ref-db-surface.md) — 使用表对领域建模。
