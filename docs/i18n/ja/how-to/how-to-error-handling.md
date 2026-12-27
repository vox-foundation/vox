---
title: "ハウツー: エラーを適切に処理する"
description: "堅牢なアプリケーションを構築するための、Voxにおけるエラー管理のベストプラクティスを学びます。"
category: "How-To Guides"
status: "current"
training_eligible: true

schema_type: "HowTo"
---
# ハウツー: エラーを適切に処理する

堅牢で耐障害性の高いアプリケーションを構築するために、Voxにおけるエラー管理のベストプラクティスを学びましょう。

## 1. `Result` 型

Vox は、失敗する可能性のある操作に対して、標準的な例外ではなく関数型の `Result[T, E]` 型を使用します。

```vox
fn find_user(id: str) to Result[str] {
    if id is "" {
        return Error("Invalid ID")
    }
    return Ok(id)
}
```

## 2. `?` 演算子の使用

`?` 演算子は、使いやすいエラー伝播を提供します。式が `Error` に評価された場合、その式を囲む関数は直ちにそのエラーを返します。

```vox
fn process_order(id: str) to Result[bool] {
    let user = find_user(id)?
    // `check_balance` might also return a Result
    // let balance = check_balance(user)?
    return Ok(true)
}
```

## 3. エラー処理

Vox では、網羅的なパターンマッチングを使用して `Result` 型を直接処理できます。（UI でのエラー表示については、islands チュートリアルで説明しています）。

```vox
fn describe_user(id: str) to str {
    let result = find_user(id)

    return match result {
        Ok(user)   => "Found: " + user
        Error(msg) => "Failed: " + msg
    }
}
```

## 4. `Result[T, E]` によるエラーの変換

明示的なパターンマッチングまたはヘルパーラッパーを使用して、結果を変換できます。

```vox
fn get_user_name(id: str) to Result[str] {
    return match find_user(id) {
        Ok(user) => Ok(user)
        Error(e) => Error("User fetch failed: " + e)
    }
}
```

## 5. `@require` による事前条件

不変条件の安全性（値を構築する前に成り立つ必要があるアサーション）を確保するには、コンストラクタ関数に `@require` デコレータを使用します。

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

インスタンス化中に条件が満たされない場合、パニックが発生します（失敗可能なコンストラクタコンテキスト内で使用されている場合はエラーが返されます）。

---

## ベストプラクティス

1. **Result を早期に返す**: 本番環境の Web ルート内で `unwrap()` を試みたりパニックを起こしたりするのではなく、常に `Result` 型を返してください。
2. **エラーにコンテキストを付与する**: `.map_err()` を使用して、低レベルのエラーにコンテキストを追加します（例: "データベースエラー" -> "ユーザーの保存に失敗しました"）。
3. **フローに `?` を使用する**: `?` 演算子は、失敗可能性を扱いつつ「ハッピーパス」を維持するための推奨される方法です。

---

## 概要
- 適切に失敗できる操作には `Result` を使用してください。
- `?` を使用して、`Error` をコールスタックの上位に簡単に伝播できます。
- `match` ブロックによるパターンマッチングを使用して、分岐を安全にアンラップして検査します。

## 関連項目
- [言語構文](../reference/ref-syntax.md) — `match` と `?` の構文。
- [耐久性のあるワークフロー](../tutorials/tut-workflow-durability.md) — 長時間実行タスクの自動エラーリカバリ。
