---
title: "ハウツーガイド"
description: "Vox での構築、フェデレーテッドナレッジベースの管理、および Vox Axis の運用のための目的別ガイドと実践的なレシピ。"
category: "How-To Guides"
status: "current"
topic: "doc-governance"
domain: "documentation"
authorship: "llm-assisted"
authorship_model: "claude-opus-4-6"
---
# ハウツーガイド

<!-- kb:summary -->
Vox エコシステム全体にわたる目的別のレシピと実践的なハウツーガイドの中央ディレクトリとして機能します。フルスタックアプリケーション開発、MCP 経由の AI エージェント統合、Federated Knowledge Base および自己修復型 OpenWiki の運用、Scientia の公開ステージング、Vox Axis デスクトップワークベンチ、デプロイ、MENS トレーニングに至るまで、タスクに焦点を当てた主要なウォークスルーを収録しています。
<!-- /kb:summary -->

アプリケーションの構築、ナレッジベースの管理、および Vox インフラストラクチャの運用のための、課題解決型のレシピと実践的なハウツーガイド。

## ナレッジベース、OpenWiki、リサーチ & Axis Workbench
- [Vox Axis デスクトップワークベンチ & Loquela コントロール](how-to-axis-workbench.md): 32個の Axis ビュー、非モーダルな Multi-Format Doc Studio、メモリ/リサーチサーフェス、`VRBS ROMA`、および `Alt+1..4` コントロールを操作します
- [Scientia の調査結果を公開する](how-to-scientia-publication.md): 7段階の `arXiv.org` および Zenodo 公開バンドルの準備、プリフライト、二重承認、ステージング
- [チュートリアル — ディープリサーチと Scientia パブリケーション](../tutorials/tut-deep-research-and-scientia.mdx): 統計的アーキタイプを用いて調査の枠組みを構築し、`+1 Wave Refinement` を制御して、調査結果を公開します
- [チュートリアル — ナレッジベース、自己修復 OpenWiki & Doc Studio](../tutorials/tut-knowledgebase-and-openwiki.mdx): リポジトリのフェデレーション（`vox repo`）、5 層 OpenWiki ハブの生成（`vox ci wiki-sync`）、および Tier-1/Tier-2 自己修復の実行

## コアワークフロー
- [初めてのフルスタックアプリ](first-full-stack-app.md): エンドツーエンドの Vox アプリケーションを構築する
- [AI エージェントと MCP](how-to-ai-agents.md): MCP ツールと AI エージェントを構築して接続する
- [データベースとストレージ](how-to-database.md): Vox データベースのスキーマとクエリを設定する
- [Vox のデプロイ](how-to-deploy.md): 本番環境のデプロイパターン
- [テストと統合](how-to-testing-integration.md): Vox のコンポーネントとワークフローをテストする

## 言語と開発のレシピ
- [カスタム型とドメインモデル](how-to-custom-types.md): Voxでカスタム構造体、列挙型、ドメイン型を定義する
- [エラーハンドリング](how-to-error-handling.md): Result および Option パターンで失敗する可能性のある操作を処理する
- [ユニットテスト](how-to-unit-test.md): Vox モジュールのユニットテストを作成して実行する
- [Actor とワークフローのスケーリング](how-to-scale-actors.md): ステートフルな Actor とバックグラウンドタスクをスケーリングする
- [モジュールの共有と公開](how-to-share.md): Voxのコードとコンポーネントをパッケージ化して配布する
- [OpenAPI と Python クライアントの生成](python-client-from-vox-openapi.md): Vox API 契約から Python クライアントを生成します
- [臨床エクスポート](clinical-export-from-vox-apps.md): Voxアプリケーションからコンプライアンスおよび臨床監査ログをエクスポートします
- [Axis Workbench & OpenRouter E2E](how-to-axis-drive-openrouter-e2e.md): OpenRouter を使用してエンドツーエンドのマルチエージェント駆動を実行する
- [Axis アカウント、認証リレー、仮名化テレメトリの検証](axis-accounts-and-telemetry-live-verification.md): Google/GitHub PKCE、メール認証リレー、暗号化同期、および `tsub_*` テレメトリの帰属を設定します
- [macOS Metal での Mens のトレーニング](how-to-train-mens-macos-metal.md): Apple Silicon の Metal アクセラレーションを使用して Mens のローカルモデルをトレーニングします
