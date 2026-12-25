---
title: "ハウツー: 統合テスト"
description: "組み込みのテストフレームワークを使用して、Vox の関数、ワークフロー、UI のテストを構造化する方法。"
category: "How-To Guides"
status: "current"
training_eligible: true

schema_type: "HowTo"
---

# ハウツー: 統合のテスト

Voxにおけるテストは、`@test` デコレータを使用した単体テストおよび範囲が限定された統合テストに焦点を当てています（基本的な単体テストの構造については、[ハウツー: 単体テスト](how-to-unit-test.md)を参照してください）。なお、レガシーな `@mock` および `@fixture` 機能は削除されているか、v0.3の目標スコープに移行されています。

## テストの構造化

`@test` アノテーションが付与された関数はすべて、`vox test` の呼び出し時に実行されます。条件の評価には、グローバル組み込みの `assert` が使用されます。

```vox
fn calculate_total(subtotal: int, tax: int) to int {
    return subtotal + tax
}

@test
fn test_calculate_total() to Unit {
    let result = calculate_total(100, 10)
    assert(result is 110)
}
```

## `Result` 戻り値のテスト

`Result[T, E]` を返す関数をテストする場合、通常は `match` を使用して正しい実行分岐をアサートします。

```vox
table Task {
    title: str
    owner: str
}

@test
fn test_database_insert_validation() to Unit {
    let invalid_data = { title: "", owner: "alice" }
    
    // Assuming db.Task.insert has a length requirement on title
    match db.Task.insert(invalid_data) {
        Ok(_) => assert(false) // Should fail
        Error(_) => assert(true) // Expected
    }
}
```

## 非同期ワークフローのテスト

実行コンテキストがワークフローの終了またはチェックポイントの上限に達するまでブロックするため、テスターの視点からはワークフローとアクティビティが順次かつ同期的に評価されます。

```vox
workflow process_order(customer: str, amount: int) to Result[str] {
    if amount <= 0 {
        return Error("Invalid amount")
    }
    return Ok("tx_" + customer)
}

@test
fn test_order_workflow() to Unit {
    // Run the workflow natively
    let result = process_order("alice", 500)

    match result {
        Ok(tx) => assert(len(tx) > 0)
        Error(_) => assert(false)
    }
}
```

## テストの実行

ワークスペース内のすべてのテストを実行

```bash
vox test
```

特定のモジュールを対象にテストを実行します:

```bash
vox test src/domain/tasks.vox
```

具体的な失敗内容は、V0.3 コンパイラパイプラインから出力される標準エラー出力のスタックトレースで確認できます。
