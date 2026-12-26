---
title: "ハウツー: AI エージェントと MCP ツールを構築する"
description: "VoxロジックをAIアシスタント向けの再利用可能なツールに拡張し、エージェントをVoxのフェデレーテッドナレッジベースに接続して、MCP機能を定義します。"
category: "How-To Guides"
status: "current"
topic: "mcp-tools"
domain: "orchestration"
authorship: "llm-assisted"
authorship_model: "claude-opus-4-6"
schema_type: "HowTo"
keywords: ["MCP tools Vox", "AI agents tutorial", "Model Context Protocol programming", "build AI agents Rust"]
---

# ハウツー: AI エージェントと MCP ツールの構築

<!-- kb:summary -->
開発者向けに、`tool` キーワードを使用して型付き Vox 関数を Model Context Protocol (MCP) ツールとして公開する手順から、`@require` ガードレールを用いたエージェントオーケストレーションの構成、HTTP/MCP 経由でのエンドポイントの検証、Vox の3層フェデレーテッドナレッジベース（`vox_kb_search`、`vox_kb_cite`、`vox_repo_query_text`）および自己修復型 OpenWiki パイプラインへのエージェント接続までを案内します。
<!-- /kb:summary -->

VoxはAIネイティブ言語であり、グルーコードなしで高レベルのビジネスロジックとModel Context Protocol (MCP) のギャップを埋めます。どのVox関数も、1つのキーワードでMCPツールにできます。

## 1. MCP ツールの作成

任意の Vox 関数は、`tool` キーワードを使用して MCP ツールとしてエクスポートできます。

```vox
tool "Calculate the sum of two integers" sum(a: int, b: int) to int {
    return a + b
}
```

### 他のアプローチとの比較：
- **型安全性**: 関数が `Result[T, E]` を返す場合、Vox が MCP エラーレスポンスのマッピングを処理します。
- **ゼロ構成**: 保守すべきマニフェストはありません。`tool` 宣言がそのままマニフェストになります。
- **自動検出**: ツールは開発中に `vox-orchestrator` によって自動的に検出されます。

---

## 2. エージェントロールの定義

> [!NOTE]
> `agent` 宣言はトゥームストーン化されています — 有効な文法には含まれていません。エージェントの振る舞いは通常の関数として定義し、代わりに MCP ディスカバリ向けの機能を `tool`/`resource` 宣言を通じて公開してください。

```vox
fn assistant_greet(name: str) to str {
    return "Hello " + name + ", how can I assist you today?"
}
```

### エージェントの振る舞いの構成
専用のエージェント構文は存在しないため、エージェントのような関数間の「ハンドオフ」は、`vox-orchestrator` によってオーケストレーションされる通常の関数呼び出しまたはMCPツールの呼び出しにすぎません。

---

## 3. ツールの検出と実行

ツールをローカル AI アシスタント（Claude Desktop や Cursor など）に公開するには:

1. **MCP サーバーを実行する**:
   ```bash
   vox run src/main.vox
   ```
2. **ログの確認**: オーケストレーターは、登録済みのすべてのツールとリソースを一覧表示します。
3. **接続**: 生成されたエンドポイントを `claude_desktop_config.json` に追加します。

---

## 4. ツールのテスト

ツールが動作するかどうかを決して推測しないでください。`vox ci mcp-vox-surface-parity` を使用して、生成されたサーバーに対するツールの登録とサーフェスパリティを検証してください。

```bash
# Test the 'search_docs' endpoint manually using standard tools
curl -X POST http://localhost:8080/api/tools/search_docs -d '{"query": "actors"}'
```

---

## 5. セキュリティと境界

デフォルトでは、`tool` はコンパイルされた Vox バイナリと同じ権限を持ちます。ランタイムのガードレールを追加するには、`@require` デコレータを使用します：

```vox
table User {
    name: str
}

tool "Delete user data"
@require(auth.is_admin(caller))
delete_data(id: Id[User]) to Result[str] {
    db.User.delete(id)
    return Ok("deleted")
}
```

事前条件が満たされない場合、MCP ツールは具体的な違反理由とともに "Tool execution failed" エラーをモデルに返し、LLM が権限のないアクションを試みるのを防ぎます。

---

## 6. Vox のフェデレーテッドナレッジベースと OpenWiki によるエージェントのグラウンディング

接続されたMCPクライアントは、Voxの組み込み検索およびリポジトリインテリジェンスツール（`vox_kb_search`、`vox_kb_cite`、`vox_kb_get`、`vox_repo_query_text`、`vox_repo_status`）に自動的にアクセスできるようになり、エージェントはコードを書く前にリポジトリのドキュメントルート（Voxでは`docs/src/`）と`~/.vox/library/`を横断して行アンカー付きの`#Lstart-Lend`引用を取得できます。

ハンズオンウォークスルーを参照してください:
- [チュートリアル: ナレッジベース、自己修復型 OpenWiki、および Doc Studio の管理](../tutorials/tut-knowledgebase-and-openwiki.mdx)
- [チュートリアル: ディープリサーチ、ナレッジプリフライトおよび Scientia 公開](../tutorials/tut-deep-research-and-scientia.mdx)

---

**関連リファレンス**:
- [MCP プロトコル SSOT](../reference/secrets-ssot.md)
- [エージェンティックループのブループリント](../explanation/why-vox-for-ai.md)
- [CLI リファレンス: vox mcp](../reference/cli.md)


