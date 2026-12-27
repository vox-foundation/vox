---
title: "はじめに: 60秒サンドボックスからフルスタック & Axis IDE まで"
description: "60秒で最初の .vox プログラムを実行し、5分で単一ファイルのフルスタックアプリを構築し、15分で Axis Agent Workbench を起動します。"
category: "Tutorials"
status: "current"
sort_order: 1
topic: "language-grammar"
domain: "language"
authorship: "llm-assisted"
authorship_model: "claude-opus-4-6"
schema_type: "HowTo"
keywords: ["Vox installation", "getting started Vox", "AI programming language tutorial", "Rust TypeScript compiler"]
code_anchors:
  - "examples/golden/getting_started.vox"
  - "crates/vox-cli/src/main.rs"
---

# はじめに: 60秒サンドボックスからフルスタック & Axis IDE まで

<!-- kb:summary -->
このクイックスタートでは、開発者向けに3つの実践的なステージでVoxを案内します。まず、ビルド待ち時間ゼロの60秒で、ブラウザのコンパイラプレイグラウンドまたはサンドボックス化された `vox run` インタープリタ上で `.vox` を即座に実行します。次に、`table`、`query`、`mutation`、`server`、`component`、`tool` の宣言を組み合わせて、5分で単一ファイルのフルスタックアプリケーションを作成します。最後に、15分でソースから `vox` CLIをビルドして、永続的な `workflow`/`activity` ジャーナルを実行し、Vox Axisデスクトップワークベンチを起動します。
<!-- /kb:summary -->

今すぐ作りたいものに合わせて、開始レベルを選んでください：

```vox-diagram
graph {
    direction: right
    node T1: "60 Seconds: Zero-Install Playground & vox run"
    node T2: "5 Minutes: Single-File Full-Stack App"
    node T3: "15 Minutes: Source Build, Workflows & Axis GUI"
    T1 -> T2
    T2 -> T3
}
```

---

## 1. 60秒・インストール不要のサンドボックス

Voxを試すためにRustワークスペースをコンパイルする必要は**ありません**。`.vox`プログラムは[インタラクティブ `.vox` コンパイラ プレイグラウンド](../index.mdx#try-it)ですぐに実行できるほか、`PATH`にすでに`vox`が通っている場合は、任意の`.vox`スクリプトをケーパビリティでサンドボックス化されたインタプリタ（`vox run --interp`）で直接実行できます。

単一のファイル `hello_tasks.vox` を作成します：

```vox
table Task {
    title: str
    done:  bool
}

query count_tasks() to int {
    return len(db.Task.all())
}

tool "Mark a task complete in the database" complete_task(id: Id[Task]) to Result[str] {
    db.Task.delete(id)?
    return Ok("done")
}

mutation seed_and_complete() to Result[str] {
    let id = db.Task.insert({ title: "Run Vox in 60 seconds", done: false })?
    print("Tasks queued: " + str(count_tasks()))
    let status = complete_task(id)?
    print("Tasks remaining: " + str(count_tasks()))
    return Ok(status)
}
```

Rust のコンパイルステップなしで、インタープリタですぐに実行できます：

```bash
vox run --interp hello_tasks.vox
```

その22行で何が起きているか：
- **`table Task { ... }`** は、型付き主キー（`Id[Task]`）を持つインメモリまたは Turso/SQLite テーブルを定義します。
- **`query count_tasks() to int`** は読み取り専用のデータベースクエリを宣言します。
- **`tool "..." complete_task(...) to Result[str]`** は、隠れた例外をスローする代わりに `Result[str]`（`Ok` または `Error`）を返す、AIから呼び出し可能な Model Context Protocol (MCP) ツールを公開します。

---

## 2. 5分で作る単一ファイルのフルスタックアプリ

このセクションは概要のみです。1つのファイル、いくつかの宣言、そして `vox check` と `vox run` です。タスクリストの構築は [最初のフルスタックアプリ](tut-first-app.md) を参照してください。SQL、Axum、Reactの出力を並べたものは [フルスタックウォークスルー](tut-fullstack-walkthrough.mdx) にあります。

スクリプトをフルスタック Web アプリケーション（データベーススキーマ + Rust Axum HTTP エンドポイント + React/TypeScript UI）に変換する準備ができたら、プロジェクトをスキャフォールドしてください:

```bash
vox init my-app
cd my-app
```

`src/main.vox` を開いてください。1 つの `.vox` ファイルで、データモデル、バックエンドサーバーのエンドポイント、リアクティブ UI コンポーネント、HTTP ルートを宣言します:

```vox
table Note {
    title: str
    content: str
    created_at: str
}

server add_note(title: str, content: str) to Result[str] {
    return Ok("Added: " + title)
}

server list_notes() to Result[str] {
    return Ok("[]")
}

component App() {
    view: column(raw_class="app") {
        heading(level=1) { "My Vox App" }
        text() { "Edit src/main.vox to get started" }
    }
}

routes {
    "/" to App
}
```

### 1つの `.vox` ファイルが4つのターゲットにコンパイルされる仕組み

![1つの .vox ファイルがデータベース、サーバー、ブラウザ UI に展開される様子](../assets/one-file-three-layers.png)

| 宣言 | 目的 | `vox build` の出力 |
|---|---|---|
| `table Note { ... }` | データの単一信頼源 | SQLite/Turso DDL + マイグレーション差分 + 型付き Rust/TS 行構造体 |
| `server add_note(...)` | バックエンドの書き込みエンドポイント | `Result[T]` エラー伝播を備えた型付き Rust Axum ルートハンドラ |
| `server list_notes()` | バックエンドの読み取りエンドポイント | 型付きの Rust Axum ルートハンドラー + 生成された TypeScript fetch クライアント |
| `component App()` | リアクティブなブラウザ UI | TypeScript / React (`.tsx`) コンポーネント |
| `routes { "/" to App }` | URLルーティングテーブル | クライアントおよびサーバーのルーターバインディング |

アプリケーションを型チェックして実行します:

```bash
vox check src/main.vox
vox run src/main.vox
```

---

## 3. 15分エージェントハーネス、耐久性ワークフロー、および Axis GUI

> [!NOTE]
> **ソースからの `vox` ビルド:** Pre-1.0 のワークスペースビルドでは、Rust コンパイラ、オーケストレータ、およびネイティブランタイムクレートをソースからコンパイルします（ワークスペースの Rust チャネルは `rust-toolchain.toml` で固定されています）。プラットフォームの前提条件については、[Vox のインストール](../reference/installation.md)を参照してください。

### ステップ 1: インストールして検証する

[Vox のインストール](../reference/installation.md#quick-install-from-source)の手順でソースからインストールしてください。同じクローンおよび `cargo install` コマンドは、[リポジトリの README](https://github.com/vox-foundation/vox#trying-it)に記載されています。このチュートリアルではそれらを繰り返しません。次に、ツールチェーンを確認してください:

```bash
vox doctor
```

### ステップ 2: クラッシュセーフな永続ワークフローを追加する

リクエスト処理中にサーバーが再起動すると状態を失う通常の関数とは異なり、`activity` および `workflow` ブロックはすべてのステップの序数を SQLite/Turso にジャーナル記録するため、中断された実行も決定論的にリプレイされます：

```vox
activity charge_card(amount_cents: int) to Result[str] {
    if amount_cents > 50000 {
        return Error("Amount exceeds single-charge limit")
    }
    return Ok("tx_verified_9001")
}

workflow process_subscription(amount_cents: int) to str {
    let res = charge_card(amount_cents)
    match res {
        Ok(tx) => "Charged receipt: " + tx
        Error(reason) => "Declined: " + reason
    }
}
```

### ステップ 3: Vox Axis デスクトップワークベンチの起動

オーケストレーターデーモンを起動し、[Vox Axis デスクトップワークベンチ](../how-to/how-to-axis-workbench.md)（`vox-gui`）を開いて、ライブ MCP ツール呼び出し、Loquela リスク/クラッチ姿勢制御（`Alt+1..4`）、非モーダルのマルチフォーマット Doc Studio（`Read | Split | Edit`）、および 3D `VRBS ROMA` アーキテクチャアトラスを確認してください：

```bash
cargo run -p vox-gui
```

![Vox Axis の Memory Knowledge Base ビューの右側にドッキングされた非モーダルの Doc Studio](../assets/axis/doc-reader-arcane.webp)

### ステップ 4: ナレッジベースのクエリ、OpenWiki、および Deep Research ループ

プロジェクト（または `vox repo init` でオンボーディングした既存の Rust、TypeScript、Python、または Go リポジトリ）で Vox が稼働すると、3 層の Federated KB を検索したり、5 層の自己修復型 OpenWiki を生成したり、引用監査付きのディープシンセシスを実行したりできます:

```bash
vox kb status
vox ci wiki-sync --polyglot --status
vox research run "How do Vox durable workflows journal activity steps?" --lane fast --json
```

## 次のステップ

各リンクは1つの役割を担います。その作業の間は、そのページにとどまってください。

- **[Deep Research、プリフライト、Scientia 公開](tut-deep-research-and-scientia.mdx)** — 統計的アーキタイプで調査の枠組みを構築し、`+1 Wave Refinement` を誘導し、`Index Now` と隔離の対象範囲を切り分け、7段階の `arXiv.org` バンドルをステージングします。
- **[ナレッジベース、自己修復 OpenWiki & Doc Studio](tut-knowledgebase-and-openwiki.mdx)** — `vox_baseline` + `~/.vox/library/` + `docs/wiki/` をフェデレートし、保護された自動フェンス付きの 5 層 OpenWiki ハブを生成し、Tier-1/Tier-2 の自己修復を実行して、マルチフォーマットのドキュメントを作成します。
- **[初めてのフルスタックアプリ](tut-first-app.md)** — タスクリストを実装する：ミューテーション、コンポーネント、ルート。
- **[インタラクティブ・フルスタック・ウォークスルー](tut-fullstack-walkthrough.mdx)** — 1 つの `.vox` ファイルを、そこから出力される SQL、Axum、React と比較します。
- **[VUV の view-call による UI](tut-ui-integration.md)** — `component` ツリー、反復処理、型付きスタイル kwargs を構成します。
- **[Vox から React コンポーネントを使用する](use-a-react-component-from-vox.md)** — 既存の React コンポーネントをインポートします。
- **[Actor](tut-actor-basics.md)** — 永続的な Actor とアイデンティティ。
- **[永続ワークフロー](tut-workflow-durability.md)** — リプレイ可能なアクティビティ、タイマー、クラッシュ復旧。セクション 3 の短いワークフローはそのレッスンではありません。
- **[Vox Axis デスクトップワークベンチ](../how-to/how-to-axis-workbench.md)** — Loquela ポスチャーコントロール、`@kb` ピン、非モーダル Doc Dock、およびパネルレイアウト。
- **公開済みアダプター** — [Qwen3 0.6B](https://huggingface.co/vox-foundation/vox-mens-qwen3-0.6b)、[1.7B](https://huggingface.co/vox-foundation/vox-mens-qwen3-1.7b)、[4B](https://huggingface.co/vox-foundation/vox-mens-qwen3-4b)、および [インデックス](https://huggingface.co/vox-foundation/vox-mens-index)。`vox-ml-cli` が `mens-hf-hub` 付きでビルドされている場合、`vox mens hub download --repo vox-foundation/vox-mens-qwen3-4b --output-dir <dir>` でカードを取得できます。8B アダプターは公開されていません。
- **[言語構文リファレンス](../reference/ref-syntax.md)** — 型、パターンマッチング、デコレーター。
