---
title: "ハウツー: ロジックをテストする"
description: "Voxを使用して自動テストケースを作成します。"
category: "How-To Guides"
status: "current"
training_eligible: true

schema_type: "HowTo"
---
# ハウツー: ロジックをテストする

組み込みのテストランナーを使用して、Vox アプリケーションの自動テストを作成および実行する方法を学びます。

## 1. ユニットテストの書き方

`@test` デコレータを使用して、関数をテストケースとしてマークします。これらの関数は `vox test` コマンドで実行できます。

```vox
@test 
fn test_addition() to Unit {
    assert(1 + 1 is 2)
}
```

## 2. 自前のセットアップヘルパー（フィクスチャ）

言語レベルのマジックではなく、Vox はテストケース間で再利用できるセットアップロジックにシンプルでプレーンな関数を推奨しています。

```vox
type TestFixture {
    seed_value: int
}

fn setup_mock_db() to TestFixture {
    return { seed_value: 1 }
}

@test
fn test_query() to Unit {
    let db_ctx = setup_mock_db()
    assert(db_ctx.seed_value is 1)
}
```

> [!WARNING]
> 歴史的なデコレータ `@fixture` および `@mock` は将来的な構想と見なされています。代わりに、状態のセットアップには標準のヘルパー関数を使用してください。

## 3. `@forall` によるプロパティの記述

Voxはプロパティベーステストをサポートしています。テストランナーは関数に対してランダムな入力を生成し、アサーションが失敗するエッジケースを見つけます。

```vox
@forall
fn test_addition_commutative(a: int, b: int) to Unit {
    assert(a + b is b + a)
}
```

## 4. `@fuzz` によるファジング

より深いセキュリティおよび安定性テストのために、`@fuzz` デコレータはプロジェクトのネイティブ LLVM ベースのファザーを使用して不正な実行パスを探索します。

```vox
@fuzz
fn fuzz_parser(input: str) to Unit {
    let _result = std.json.parse(input) // Fuzzer tries to crash this
}
```

## 5. テストの実行と出力形式

スイートを実行するには、`vox test` コマンドを使用してください。

```bash
vox test src/
```

**出力例**:
```text
[PASS] tests::test_addition (1.2ms)
[PASS] tests::test_addition_commutative (100 iterations)
[FAIL] tests::fuzz_parser
       > Reason: Panic at core.vox:120 (division by zero)
       > Input: "{"a": 0}"
```

## 概要
- 標準のユニットテストには `@test` を使用します。
- プロパティベースのデータ検証には `@forall` を使用します。
- セキュリティおよびクラッシュ耐性テストには `@fuzz` を使用します。
- セットアップ、フィクスチャ、モックとして機能する標準的な関数を明示的に記述してください。
- `@test` タグが付いたブロックを実行するには、`vox test <path>` を実行します。

## 関連項目
- [CLI リファレンス](../reference/cli.md) — `vox test` のフラグと設定。
- [永続ワークフロー](../tutorials/tut-workflow-durability.md) — テスト可能なワークフローを理解する。
