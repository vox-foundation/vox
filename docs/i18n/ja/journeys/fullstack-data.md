---
title: "ジャーニー: 1ファイルのフルスタックデータ"
description: "Voxで別のAPIレイヤーを書かずに、データベースモデルとUIコンポーネントをリリースする方法。"
category: "Getting Started"
sort_order: 3

schema_type: "HowTo"
---

# ジャーニー: 1ファイルのフルスタックデータ

## 現代のWeb開発における重複税

現代のほとんどのアプリでシンプルな「Todoリスト」を作成したり、データベースのレコードを表示したりするには、3つの異なるレイヤーにわたってデータ構造を重複させる必要があります：

1. **データベース**: SQL マイグレーションまたは Prisma スキーマ（`table tasks...`）。
2. **バックエンド ORM**: DB とロジックを橋渡しする構造ロジック（例: Rust の構造体）。
3. **API レイヤー**: 構造体を JSON にシリアライズする Express/Axum の HTTP エンドポイント。
4. **フロントエンド**: クエリ出力を反映する TypeScript の `interface Task { id: string, title: string }`。

これにより、1つのフィールドが変更されただけで極めて大きな摩擦が生じ、APIが破壊されるだけでなく、開発者はほんのわずかなデータ調整のために5つものファイルを行き来することを強いられます。

## Voxパラダイム: APIレイヤーなし

Vox では、これを単一の信頼できる情報源から宣言できます。1つの `table` 定義は、正しい Rust 構造体と SQLite バインディングにコンパイルされます。1つの `server`/`query`/`mutation` 関数は、Axum ハンドラー *および* 対応する TypeScript シリアライゼーションクライアント（`vox-client.ts`）を生成します。そして `component` 宣言は、まるで React クライアントにネイティブであるかのようにサーバー関数を直接呼び出します。

ボイラープレートを書かずに済みます。状態の同期と型チェックは、コンパイル時に垂直スタック全体にわたって安全に行われます。

## コアスニペット: 垂直スライス

以下は、単一の `.vox` ファイルに記述された、完全に動作する React フロントエンドと Rust バックエンドです。

```vox
// 1. DDL & Struct defined once entirely.
table Task {
    title: str
    done: bool
    owner: str
}

// 2. Server query and mutation automatically generated. Typed args enforce contract.
query list_tasks() to int {
    return len(db.Task.all())
}

mutation create_task(title: str, owner: str) to Result[str] {
    db.Task.insert({ title: title, done: false, owner: owner })?
    return Ok("created")
}

// 3. UI logic emitted as a plain React component (TSX) for the external frontend.
component TaskList() {
    state count: int = 0
    view: column(gap=2) {
        text() { "Tasks" }
    }
}

// Server Side Routing mapped directly to the UI elements.
routes {
    "/" to TaskList
}
```

## プロセスの実行

1. コードを `src/main.vox` に配置します。
2. 初期化して実行します:

   ```bash
   vox build src/main.vox -o dist
   vox run src/main.vox
   ```

3. Voxは即座に `Task` 型をRustの構造体にコンパイルし、Codex経由でSQLiteテーブルを自動作成し、Axumサーバーを起動してReactバンドルをコンパイルします。

## 成熟度と制限事項

- **成熟度:** `beta` — WebスタックとCodexバインディングは活発に開発中の領域です。お使いのコンパイラバージョンに対応するゴールデンサンプルと照合して検証してください。
- **制限 ID:** [L-021](../../../contracts/journeys/limitations.v1.yaml)（環境変数のパスが誤って設定されている場合、ワークスペースローカルと正規の Codex ストアが乖離する可能性があります）。

## 詳細解説

コンパイラがこれを透過的にどのように処理するかを調べるには：

- **[コンパイラアーキテクチャの詳細](../explanation/expl-architecture.md)**
- **[ADR 010 — Vox の Web 基盤としての TanStack](../adr/010-tanstack-web-spine.md)**: Vox が生成する React コンポーネントが、ローディング画面を表示せずにリアクティブな状態を維持するため、内部で TanStack Query を使用する理由。
- **[外部フロントエンド相互運用計画 2026](../architecture/external-frontend-interop-plan-2026.md)**: 外部 React アプリが、Vox が出力したコンポーネントをインポートし、生成された `vox-client.ts` を介して Vox エンドポイントを呼び出す方法。
- **[解説: Vox Web アーキテクチャと TypeScript 相互運用](../reference/vox-web-stack.md)**: Vox AST と `.tsx` ファイル出力間のコンパイル境界を説明する SSOT。
