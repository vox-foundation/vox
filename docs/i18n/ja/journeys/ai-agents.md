---
title: "ジャーニー: レジリエントな AI エージェントの構築"
description: "Vox のネイティブ MCP 統合、ベクトルメモリ、型安全性を活用して、脆い LLM オーケストレーション層に頼らずに信頼性の高いステートフルな AI エージェントを構築する方法。"
category: "Getting Started"
sort_order: 1

schema_type: "HowTo"
keywords: ["build resilient AI agents", "durable agentic workflows", "LLM programming guide", "MCP agent tools"]
---

# ジャーニー: レジリエントな AI エージェントの構築

## LLMオーケストレーションの破綻した現実

インテリジェントなAIエージェントの構築には、通常、言語モデルをアプリケーションの状態に無理やりつなぎ合わせる作業が伴います。そのため、壊れやすいPythonスクリプトや、Langchainのような複雑なTypeScriptオーケストレーターを書く必要があります。

エージェントがツールを確実に実行し、JSONのツール呼び出しレスポンスをパースし、失敗時にリトライし、インタラクションのステートフルなメモリを維持する必要が生じた途端、インフラストラクチャの複雑さは爆発的に増大します。LLMは引数のハルシネーションを起こし、ネストされたフィールドを欠落させ、アプリケーションロジックを破壊します。

## Vox パラダイム: 組み込みの型安全なオーケストレーション

VoxはAIネイティブなプログラミング言語として明示的に設計されています。VoxはModel Context Protocol (MCP) のツールスキーマをネイティブに生成し、ステートフルなLLMクエリをネイティブに調整するため、エージェントの構築に外部のオーケストレーションライブラリは必要ありません。

Vox では、生成モデルのカオスはコンパイラのゼロ null 保証（`Result` と `Option`）によって制約されます。あなたが厳格な境界を定義し、下回りの処理は Vox が担います。

## コアスニペット: エージェントツールの作成

素の `tool` を宣言するだけで、Vox はドキュメント文字列、型、戻り値の構造を解析し、関数を LLM ですぐに実行できるスキーマに変換します。

```vox
type SearchResult =
    | Found(text: str, score: int)
    | NotFound(query: str)

tool "search_knowledge: Search the knowledge base for documents matching the query" search_knowledge(query: str, max_results: int) to SearchResult {
    if max_results <= 0 {
        return NotFound(query)
    }
    return Found("Document matching " + query, 95)
}

server get_answer(user_question: str) to Result[str] {
    let hit = search_knowledge(user_question, 5)
    return match hit {
        Found(text, _score) => Ok(text)
        NotFound(q) => Error("No documents found for: " + q)
    }
}
```

## プロセスの実行

1. 上記のスニペットを `src/agent.vox` のようなエントリポイントに保存します。
2. コンパイルして実行:

   ```bash
   vox build src/agent.vox
   vox run src/agent.vox
   ```

3. Vox が開発サーバーを起動します。エンドポイントは即座にクエリ可能になり、MCP モードで実行している場合は、エージェントツールが検出のために自動的にブロードキャストされます。

## 成熟度と制限事項

- **成熟度:** `tool` 形式の例は `beta` — コンパイラおよび MCP レジストリのパスは進化しているため、スニペットは指針として扱ってください。すべてのフィールドがリリース済みのスキーマと一致することを保証するものではありません。
- **制限ID:** [L-001](../../../contracts/journeys/limitations.v1.yaml)（ドキュメントが部分的な MCP サーフェスを過大に表現している可能性がある）、[L-023](../../../contracts/journeys/limitations.v1.yaml)（MCP ツールレジストリのパリティは継続的なメンテナンス対象である）。

## 詳細解説

このパターンを真にスケールアウトするには、Voxが内部でどのようにAIオーケストレーションを実装しているかをご覧ください：

- **[ハウツー: AI エージェントと MCP ツールの構築](../how-to/how-to-ai-agents.md)**: より複雑な統合ループを探ります。
- **[Vox 言語からの MCP 公開](../archive/research-2026-q1/mcp-vox-language-exposure.md)**: デコレータが MCP JSON-Schema 仕様にどのように変換されるかを説明する SSOT。
- **[Socrates ハルシネーション防止プロトコル](../adr/005-socrates-anti-hallucination-ssot.md)**: 不正な形式のエージェント出力が実行ループに到達する前に、Vox がそれを評価して拒否する仕組み。
