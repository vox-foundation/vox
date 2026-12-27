---
title: "トラブルシューティング FAQ"
description: "Vox CLI、MCP、LSP、ダッシュボード、およびコントリビューター環境の問題に関する運用トラブルシューティング。"
category: "How-To Guides"
status: "current"
training_eligible: true

schema_type: "HowTo"
---

# トラブルシューティング FAQ — Vox ↔ AI エージェント連携

このページは運用上の修正のためのものです。

製品やアーキテクチャに関する回答が必要な場合は、メインの [Vox FAQ](../explanation/faq.md) を参照してください。

## よくある問題と対処法

---

### `vox-orchestrator-mcp` 接続タイムアウト
**原因**: `vox-orchestrator-mcp` バイナリが見つからないか、想定されたパスにありません。AI エージェントは `vox-agent.json` からバイナリパスを読み取ります。

**修正**:
```bash
# Build the binary
cargo build -p vox-mcp

# Check it exists
ls target/debug/vox-mcp*

# Re-run doctor
vox doctor
```

リリースビルドを使用している場合は、`vox-agent.json` が `target/release/vox-mcp` を指していることを確認してください。

---

### `vox-lsp` が起動しない、または LSP がクラッシュする
**原因**: LSP バイナリがビルドされていないか、無効なプロジェクトで起動時にパニックが発生しています。

**修正**:
```bash
# Build the LSP binary
cargo build -p vox-lsp

# Run it manually to see errors
target/debug/vox-lsp --stdio 2>&1 | head -20
```

`target/debug/vox-lsp.stderr.log` が存在する場合は確認してください。

---

### `vox gui` でのポート競合
**原因**: ポート `8080`（デフォルト）は既に使用されています。

**修正**:
```bash
# Check what's using the port
netstat -ano | findstr :8080

# Kill the process by PID (Windows)
taskkill /PID <PID> /F

# Or launch on a different port
VOX_GUI_PORT=8090 vox gui
```

---

### シェル補完が動作しない
**修正**: お使いのシェルの補完スクリプトを生成して読み込んでください:

```bash
# Bash
vox completions bash > ~/.local/share/bash-completion/completions/vox

# Zsh
vox completions zsh > ~/.zfunc/_vox

# PowerShell
vox completions powershell >> $PROFILE
```

---

### `vox_map_agent_session` が失敗する
**原因**: セッション ID がすでにマッピングされているか、エージェントが存在しません。

**修正**: オーケストレーターランタイムで現在のセッションからエージェントへのマッピングを確認するか、MCP サーバーを再起動してください: `vox mcp`。

---

### 更新後のワークスペースのコンパイルエラー
**原因**: Vox の AST または HIR 構造体に新しい必須フィールド（例: `filter_fields`）が追加されました。

**修正**: `cargo check --workspace` を実行し、具体的な `E0063` フィールド不足エラーを確認してください。これらは Vox の型システムに対する構造的な変更であり、構築箇所で新しいフィールドを追加する必要があります。

---

### エージェントのスコープが誤ったファイルに設定されている
**原因**: `.vox/agents/<agent>.md` 内の `scope:` 行が編集されたファイルのパスと一致しません。

**修正**: `.vox/agents/<agent>.md` でエージェントの `scope:` フィールドを更新してください。

---

### GUI にエージェントが表示されない
**原因**: オーケストレーターにアクティブなエージェントがありません。エージェントはタスクが送信されたときにのみ生成されます。

**修正**: AIセッション経由でタスクを送信してエージェントを起動し、その後GUIを再読み込みしてください。
---

## コンパイラ診断とエラーコード

Vox コンパイラは、あなた（および AI エージェント）がコードを迅速に修正できるよう、構造化された診断コードを提供します。

### `E0001`: 引数の数の不一致
**メッセージ**: `Argument count mismatch: expected X arguments, found Y`
**原因**: 誤った数のパラメータで関数を呼び出しました。
**修正**: 関数シグネチャに合わせてください。省略可能な引数が必要な場合は、`Option[T]` を使用してください。

### `E0002`: タプルサイズの不一致
**メッセージ**: `Tuple size mismatch: expected X, found Y`
**原因**: 長さの異なるタプルを分解または代入しようとしています。

### `E0003`: 関数の引数の数の不一致
**メッセージ**: `Function arity mismatch: expected X, found Y`
**原因**: 高階関数の受け渡し時に、コールバックのシグネチャが期待されるパラメータ数と一致しない場合に発生します。

### `E0063`: 不足しているレコードフィールド
**メッセージ**: `Missing record fields: [field_name]`
**原因**: Option以外の必須フィールドをすべて指定せずに、構造体またはテーブルをインスタンス化しました。
**修正**: 不足しているフィールドを指定するか、`Option[T]` を使用するように型定義を更新してください。

### `E0101`: 不変変数への代入
**メッセージ**: `Cannot assign to immutable variable X`
**原因**: `mut` で宣言されていない変数を変更しようとしています。
**修正**: `let x = ...` を `let mut x = ...` に変更してください。

### `E0404`: モジュール検索の失敗
**メッセージ**: `Failed to resolve module X`
**原因**: インポートされたファイルまたはクレートが検索パスに見つかりません。
**修正**: `import` パスを確認し、依存関係がプロジェクト内にあるか、`vox.lock` に記載されていることを確認してください。

---

## その他の操作
- [Vox FAQ](../explanation/faq.md) — アーキテクチャと概念に関する Q&A。
- [`vox doctor`](../reference/cli.md#vox-doctor) — 環境検証を自動化します。
- [コントリビューターハブ](../contributors/contributor-hub.md) — コンパイラのバグを見つけた場合。


