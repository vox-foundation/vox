---
title: "エコシステムとツール"
description: "vox CLI のコンパイラ、バンドラー、パッケージマネージャー、テストランナー、および LSP ツールワークフローの概要。"
category: "How-To Guides"
training_eligible: true

schema_type: "HowTo"
---
# エコシステムとツール

> **注記:** このページでは、**意図された**開発者エクスペリエンスについて説明します。現在、**`crates/vox-cli`** バイナリはコマンドの**サブセット**を実装しています（`build`、`check`、`test`、`run`、`bundle`。`fmt` / `install` は接続されるまで失敗します。`lsp`）。現在の正式なフラグ: **[`ref-cli.md`](../reference/cli.md)**。

Vox には完全な開発ツールチェーンが同梱されています: コンパイラ、バンドラー、テストランナー、フォーマッター、パッケージマネージャー、言語サーバー — これらはすべて主要なエントリポイントである **`vox`** CLI に集約されています。

---

## CLI コマンド

### `vox build`

`.vox` ファイルを Rust と TypeScript にコンパイルします:

```bash
# Basic build
vox build app.vox -o dist
```

ウォッチモードやその他のフラグは今後追加される可能性があります。バイナリが**現在**公開している内容については、`vox build --help` および [`ref-cli.md`](../reference/cli.md) を参照してください。

**典型的な出力レイアウト（最小限のCLI）** — ファイル名はプログラムによって異なり、Rust は `target/generated/` 以下に出力されます:
```text
dist/
├── backend/      # Generated Rust (Axum server)
│   ├── src/
│   │   └── main.rs
│   └── Cargo.toml
└── frontend/     # Generated TypeScript (React)
    ├── src/
    │   └── App.tsx
    └── package.json
```

### `vox bundle`

フロントエンド + バックエンド + SQLite を含む単一の静的リンクバイナリを配布:

```bash
# Release build targeting Linux
vox bundle app.vox --release --target x86_64-unknown-linux-musl

# Debug build (default)
vox bundle app.vox
```

### `vox test`

`@test` でデコレートされた関数を実行:

```bash
vox test tests.vox
```

これにより、テスト関数が Rust の `#[test]` ブロックにコンパイルされ、`cargo test` で実行されます。

### `vox fmt`

**現在の最小限のバイナリ:** `vox-fmt` が現在の AST と一致するまで、`vox fmt` は**エラーで終了します**。フォーマット処理は `vox-fmt` クレートにあります。

```bash
vox fmt app.vox
```

[`ref-cli.md`](../reference/cli.md) を参照してください。

### `vox lsp`

Language Server Protocol サーバーを起動します:

```bash
vox lsp
```

詳細は以下の[言語サーバー](#language-server-lsp)を参照してください。

### パッケージ管理 (`vox add` / `vox sync` / `vox pm`)

**`vox install` は削除されました**（CLI サブコマンドはありません）。[`reference/cli.md`](../reference/cli.md) に従い、**`vox add`**、**`vox lock`**、**`vox sync`**、および **`vox pm`** を使用してください。完全な対応表は [`pm-migration-2026.md`](../reference/pm-migration-2026.md) を参照してください。

### `vox vendor`

オフラインツリー: **`vox pm vendor`** を使用してください。まず **`vox sync`** で `.vox_modules/dl/` に内容を配置してください。

---

## 言語サーバー (LSP)

`vox-lsp` クレートは、[Language Server Protocol](https://microsoft.github.io/language-server-protocol/) を介して IDE サポートを提供します。

### 現在の機能

| 機能 | ステータス |
|---------|--------|
| 構文エラー診断 | ✅ 実装済み |
| 型エラー診断 | ✅ 実装済み |
| 定義へ移動 | 🔜 計画中 |
| 補完 | 🔜 計画中 |
| ホバー情報 | 🔜 予定 |

### セットアップ

1. LSP サーバーをビルドします:
   ```bash
   cargo build --release -p vox-lsp
   ```

2. エディタを設定します:

**VS Code**（`vox-vscode` 拡張機能、または手動設定）:
   ```json
   "vox.lsp.serverPath": "/path/to/target/release/vox-lsp"
   ```

LSP サーバーはコンパイラパイプライン全体を統合しており、ファイルを保存すると字句解析器、構文解析器、型チェッカーを再実行してリアルタイムの診断を提供します。

---

## パッケージマネージャー (`vox-package`)

Vox パッケージマネージャーは、libSQL/Turso をバックエンドとする**コンテンツアドレッサブルストア (CAS)** を使用します。

### 仕組み

```text
store(data) → SHA3-256 hash
get(hash)   → data
```

すべてのアーティファクトはコンテンツハッシュごとに保存されます:
- **決定論的** — 同じコンテンツからは常に同じハッシュが生成される
- **重複排除** — 同一のアーティファクトは保存された単一のコピーを共有する
- **完全性** — コンテンツはいつでもハッシュと照合して検証できます

### データベースバックエンド

| モード | ユースケース |
|------|----------|
| リモート (Turso) | 本番環境 — クラウドホスト型データベース |
| ローカル SQLite | 開発 — ローカルファイルストレージ |
| インメモリ | テスト — 一時データベース |
| 組み込みレプリカ | ハイブリッド — クラウド同期付きローカルキャッシュ |

### セマンティックコード検索

パッケージマネージャーには、AST ノードから識別子名を除去し、束縛変数を位置インデックスに置き換える **de Bruijn インデックス付け**正規化器が含まれています。これにより、命名の違いにかかわらず意味的に同一のコードを検出できます。

```text
bind_name(namespace, name, hash)    # Map a name to content
lookup_name(namespace, name) → hash # Resolve a name to content
search_code_snippets(query, limit)  # Vector-similarity search
```

### エージェントメモリ

ストアは、AI搭載機能向けのエージェントメモリも管理します：

```text
recall_async(agent, type, limit, min_importance)  # Query with relevance filtering
```

---

## インストール

正規ページ: [Vox のインストール](../reference/installation.md)。

### ソースから（現在利用可能）

前提条件: Rust **1.98.1**（`rust-toolchain.toml`）、Node.js >= 18、C コンパイラ（gcc/clang/MSVC）。

```bash
cargo install --locked --path crates/vox-cli
```

### 予定: voxup

rustup スタイルのワンライナーは**公開されていません**。[Vox のインストール](../reference/installation.md) でそのチャネルが動作すると記載されるまで、`https://voxlang.org/voxup` をシェルにパイプしないでください。チェックアウトから実行する場合、スクリプトは**引数を受け取りません**:

```bash
sh scripts/install.sh        # Linux / macOS
.\scripts\install.ps1        # Windows (PowerShell)
```

> **注記:** `vox bundle` および `vox run`（フロントエンドのスキャフォールディング）では、ランタイムに Node.js と npm が必要です。オプションの API キーを設定するには、`.env.example` を `.env` にコピーしてください。

---

## 開発

### ビルド

```bash
cargo build --workspace
```

### テスト

```bash
cargo test --workspace
```

### リント

```bash
cargo fmt --all -- --check    # Format check
cargo clippy --workspace      # Lint check
```

---

## 次のステップ

- [言語ガイド](../reference/ref-syntax.md) — 構文と機能の完全なリファレンス
- [コンパイラアーキテクチャ](../explanation/expl-architecture.md) — パイプラインの内部構造
- [Actor とワークフロー](../explanation/expl-actors-workflows.md) — 並行性と永続的実行
- [例](examples-corpus.md) — 注釈付きのサンプルプログラム

