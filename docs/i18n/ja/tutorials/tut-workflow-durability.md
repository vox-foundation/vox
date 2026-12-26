---
title: "チュートリアル: ワークフローの耐久性"
description: "耐久性のある VoxDb ジャーナルに支えられた Vox ワークフローとアクティビティを使用して、耐障害性の高い長時間実行プロセスを構築する方法を学びます。"
category: "Tutorials"
status: "current"
sort_order: 6
topic: "durable-workflows"
domain: "runtime"
authorship: "llm-assisted"
authorship_model: "claude-opus-4-6"
schema_type: "HowTo"
---
# チュートリアル: ワークフローの耐久性

<!-- kb:summary -->
`VoxDbTracker` をバックエンドとした `activity` および `workflow` 宣言を使用して、Vox でクラッシュセーフかつリプレイ可能なバックグラウンドプロセスを構築する方法を説明します。永続的なステップ序数、冪等なアクティビティ設計、`with { ... }` ブロック内のリトライオプション、再起動をまたぐ決定論的なリプレイ、`match` による明示的な `Result[T]` エラー伝播について解説します。
<!-- /kb:summary -->

> [!NOTE]
> **フェーズ 6 時点で成立していること。** アクティビティ本体は実行され、ジャーナルに実際の
> 結果。`workflow_wait` は永続化された再開時刻で一時停止します;
> `workflow_wait_signal` はシグナルが到着するまで待機します。`with { }` および
> `workflow.version` が動作します。`vox build` で生成されたラッパーは同じ
> `vox mens workflow run` と同じ `VoxDbTracker` エンジンです。Interp は次の対象に対して Stable です
> body-first サブセット。ネストされたワークフローとメッシュ / `PopuliActivity` は
> 非対応（明示的なエラー）。参照:
> [真のワークフロー耐久性](../architecture/true-workflow-durability-design-2026.md)。

Vox ワークフローを使用して、回復力のある長時間実行プロセスを構築する方法を学びます。このチュートリアルでは、Vox が現在サポートしている耐久性の仕組み（インタプリタによるワークフローのリプレイ、安定したアクティビティ ID、冪等なアクティビティ）について説明します。

> [!NOTE]
> `vox mens workflow ...` と生成された Rust ラッパーは 1 つのエンジンを共有します。
> ネストされたワークフロー呼び出しおよびメッシュ / `PopuliActivity` は引き続きサブセットの対象外です。

## 1. 長時間実行タスクの課題

従来の非同期関数は、サーバーが再起動したりネットワークエラーが発生したりすると状態を失います。Voxワークフローは、完了した各アクティビティの順序番号と出力を `VoxDbTracker` に永続化することで、この問題を解決します。

## 2. ワークフローの定義

修飾なしの `activity` および `workflow` キーワードを使用して、明示的な `Result[T]` リカバリを備えた長時間実行のオーケストレーションを記述します:

```vox
{{#include ../../../examples/golden/getting_started.vox:logic}}
```

または、リプレイ可能な検証パイプライン内でドメインレベルの検証を組み合わせます：

```vox
activity verify_citation_hash(slug: str, hash_hex: str) to Result[str] {
    if len(hash_hex) < 8 {
        return Error("Digest too short for immutable journal")
    }
    return Ok("verified:" + slug + "@" + hash_hex)
}

workflow curate_research_entry(slug: str, hash_hex: str) to str {
    let outcome = verify_citation_hash(slug, hash_hex)
    match outcome {
        Ok(receipt) => "Persisted: " + receipt
        Error(reason) => "Quarantined: " + reason
    }
}
```

`with` ブロックは、アクティビティの実行オプションを提供します:
- `retries`: ワークフローステップが失敗するまでの試行回数
- `timeout`: 1回の実行に許可される最大時間
- `initial_backoff`: 初回の再試行までの遅延

## 3. 動作の仕組み

1. **ステップ追跡**: インタープリタ型ランタイムは、Codex ワークフロー追跡テーブルにアクティビティの進行状況を記録します。
2. **リカバリ**: 同じ実行識別子でワークフローが再起動された場合、ランタイムはジャーナルから結果を読み取り、正常に完了したステップをスキップします。
3. **べき等性**: アクティビティは、タイムアウトや失敗時にも引き続き安全に再試行できる必要があります。永続的なステップのリプレイは、普遍的な exactly-once 保証と同じものではありません。

## 4. ワークフロー vs. タスク

| 機能 | 通常のタスク | Vox ワークフロー |
|---------|--------------|--------------|
| 存続性 | 再起動時に終了する | インタプリタ型ワークフローランタイムがステップを再開する |
| リトライ | 手動 `try/catch`| `with { retries }` サポート |
| 状態 | インメモリ | 永続的なステップ追跡 |

## 5. ベストプラクティス

- **べき等性**: アクティビティは失敗後に再試行される可能性があるため、べき等であるべきです。
- **決定論的**: ワークフローのロジックは決定論的でなければなりません。ワークフロー本体内で `rand()` を直接使用するのは避け、代わりにアクティビティを使用してください。
- **安定したステップ ID**: 再起動をまたいで安全に再開したいステップには、明示的な `activity_id` の値を使用してください。これは `with { id: "..." }` で設定します。

---

**次のステップ**:
- [ディープリサーチ & Scientia 公開](tut-deep-research-and-scientia.mdx) — マルチウェーブリサーチおよび `arXiv.org` ステージングパイプラインをオーケストレーションします。
- [ナレッジベース、自己修復型 OpenWiki & Doc Studio](tut-knowledgebase-and-openwiki.mdx) — リポジトリ全体の 5 層ドキュメントの同期と修復を自動化します。
- [言語構文](../reference/ref-syntax.md) — 高度なワークフロー式について学びます。
- [最初のアプリ](tut-first-app.md) — ワークフローをタスクリストに統合します。
