---
title: "チュートリアル: 最初の .vox アプリ（チェックポイント）"
description: "最小限のコンパイル/実行パスのチェックポイント"
category: "Tutorials"
status: "current"
sort_order: 3
schema_type: "HowTo"
---

# 初めての `.vox` アプリ — チェックポイント

このチェックリストは、[共同タスクリストの構築](tut-first-app.md)および[ゴールデン例](../../../examples/golden/hello.vox)と併せて使用してください。

## チェックポイント A — 構文解析

- [ ] トップレベルの `fn` を持つ `app.vox` を作成するか、`examples/golden/hello.vox` を使用します。
- [ ] `vox check app.vox` が **0** で終了する（または構文解析の診断を修正する）。

## チェックポイント B — 型チェック + HIR

- [ ] `vox check app.vox` で型エラーが表示されない。
- [ ] オプションの JSON: `vox check app.vox --json` を実行し、共有パイプラインから出力される際に診断に `error_code` と `severity` が含まれていることを確認する。

## チェックポイント C — ビルド / 実行（該当する場合）

- [ ] `vox build app.vox` またはプロジェクトのドキュメントに記載されたビルドエントリ。
- [ ] スクリプトモード用の `vox run …`（[CLI リファレンス](../reference/cli.md)を参照）。

## チェックポイント D — mens（任意）

- [ ] **`populi`** フィーチャー有効時: `vox populi serve` のローカルスモークテスト（`populi` フィーチャー付きでインストールされた `vox-ml-cli` が必要です。[CLI を超えて](../reference/installation.md#beyond-the-cli)および[Populi SSOT](../reference/populi.md)を参照）。

行き詰まったときは、**完全な**診断出力をキャプチャし、[パーサーインベントリ](../reference/parser-ambiguity-inventory.md)および [CLI リファレンス](../reference/cli.md)と照合してください。


