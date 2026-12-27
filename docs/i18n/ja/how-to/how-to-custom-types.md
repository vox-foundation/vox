---
title: "ハウツー: 複雑なドメインロジックをモデル化する"
description: "Voxの表現力豊かな型システムの使い方を学びます。"
category: "How-To Guides"
status: "current"
training_eligible: true

schema_type: "HowTo"
---
# ハウツー: 複雑なドメインロジックをモデル化する

Voxの表現力豊かな型システムを使って、アプリケーションのドメインロジックを効果的にモデリングする方法を学びます。

## 1. 代数的データ型 (ADT)

Vox は、複数のバリアントのいずれかになり得る状態を表現するための強力な ADT（直和型）をサポートしています。

```vox
type OrderStatus =
    | Pending
    | Processing(staff_id: str)
    | Shipped(tracking_number: str)
    | Delivered(timestamp: int)
```

## 2. パターンマッチング

完全な型安全性を保ちながら ADT バリアントを処理するには、`match` 式を使用します。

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

## 3. 構造体の合成

関連するデータを名前付き構造体にまとめます。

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

## 4. `@require` による検証

`@require` デコレータを使用して、データ型にランタイムガードを追加します。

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

## 概要
- ADT（直和型）を使用して、互いに排他的な状態とデータバリアントを簡潔に記述する。
- `@require` によるコンストラクタの検証ガードで不正な状態を回避します。
- コンパイル時にすべての可能性を厳密に処理するため、パターンマッチを行います。

## 関連項目
- [言語構文](../reference/ref-syntax.md) — 型システムの完全な構文。
- [データベーススキーマ](../reference/ref-db-surface.md) — テーブルによるドメインのモデリング。
