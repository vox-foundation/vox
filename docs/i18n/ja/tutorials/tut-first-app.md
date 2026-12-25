---
title: "チュートリアル: 共同タスクリストの構築"
description: "VoxでフルスタックのTaskアプリをエンドツーエンドで構築：スキーマテーブル、クエリ、ミューテーション、リアクティブコンポーネント、ルーティング、ライブ実行。"
category: "Tutorials"
status: "current"
sort_order: 2
topic: "code-generation"
domain: "language"
authorship: "llm-assisted"
authorship_model: "claude-opus-4-6"
schema_type: "HowTo"
---
# チュートリアル: 共同タスクリストの構築

<!-- kb:summary -->
単一の `.vox` モジュールで永続的なタスクリストアプリケーションを構築するための、ステップバイステップのフルスタックチュートリアルです。`vox init` によるワークスペースの初期化、SQL をバックエンドとする `table Task` スキーマの宣言、`Result[str]` のエラー伝播を伴う `query` および `mutation` エンドポイントの追加、ルートバインディングを備えたリアクティブな UI `component` の構築、そして `vox check`、`vox build`、`vox run` の実行について解説します。
<!-- /kb:summary -->

1つの `.vox` ファイルでフルスタックのタスクリストを構築する方法を学びます：`table`、`query`、`mutation`、`component`、およびルート。

[はじめに §2](tut-getting-started.md) のスケッチのあと、ここから始めてください。コンパイラ出力を並べて示したものは [フルスタックウォークスルー](tut-fullstack-walkthrough.mdx) です。インストール手順は [Vox のインストール](../reference/installation.md) にあります。

![サーバーとデータベースを介して1つのタスクリストを共有する2台のノートパソコン](../assets/collaborative-task-list.png)

## 1. プロジェクトの初期化

新しいディレクトリを作成し、Vox アプリケーションを初期化します：

```bash
mkdir vox-task-list
cd vox-task-list
vox init
```

## 2. データモデルの定義

`src/main.vox` を開きます。まず、「Task」とは何かを定義するところから始めます。`table` キーワードを使用して、永続的なデータベーステーブルを作成します。

```vox
table Task {
    title: str
    done: bool
}
```

## 3. サーバーロジックを実装する

次に、データベースとやり取りするための `mutation` 関数と `query` 関数を追加します。

```vox
query get_tasks() to int {
    return len(db.Task.all())
}

mutation create_task(title: str) to Result[str] {
    db.Task.insert({ title: title, done: false })?
    return Ok("created")
}
```

## 4. UIを構築する

次に、`component` 宣言を使用してフロントエンドを作成します。Vox コンポーネントは JSX 風の構文を使用し、外部フロントエンドから利用されるプレーンな React/TSX コンポーネントにコンパイルされます。

```vox
component TaskList() {
    view: text() { "Hello Vox" }
}
```

## 5. 全体をつなぎ合わせる

最後に、ルートを `TaskList` コンポーネントにマッピングします。

```vox
routes {
    "/" to TaskList
}
```

## 6. ビルドと実行

アプリをコンパイルして開発サーバーを起動します:

```bash
vox check src/main.vox
vox build src/main.vox
vox run src/main.vox
```

`http://localhost:3000` にアクセスして、共同タスクリストの動作を確認してください！

---

**次のステップ**:
- [インタラクティブなフルスタックウォークスルー](tut-fullstack-walkthrough.mdx) — 生成された SQL、Axum、React TSX の出力を並べて確認します。
- [チェックポイント確認リスト](tut-first-vox-app-checkpoints.md) — 最小限のコンパイルおよび実行パイプラインを検証します。
- [Actor の基礎](tut-actor-basics.md) — 共有状態によるリアルタイムコラボレーションを追加します。
- [永続ワークフロー](tut-workflow-durability.md) — タスクのリマインダーを自動化します。
- [ナレッジベースと自己修復型OpenWikiの管理](tut-knowledgebase-and-openwiki.mdx) — スキーマとルートから5層のOpenWikiハブを自動生成します。
- [ディープリサーチ & Scientia 公開](tut-deep-research-and-scientia.mdx) — 実証ベンチマークを研究から公開へのフライホイールに接続します。
