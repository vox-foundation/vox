---
title: "ジャーニー: 信頼性の高いバックグラウンドワークフロー"
description: "Vox ネイティブの Durable Execution を使用して、壊れやすい外部ジョブキューから脱却し、マイクロサービスの信頼性を高める方法。"
category: "Getting Started"
sort_order: 2

schema_type: "HowTo"
---

# ジャーニー: 信頼性の高いバックグラウンドワークフロー

## ジョブキューの脆い現実

ユーザーが注文を送信すると、システムはクレジットカードへの請求、在庫の確保、メールの送信を行う必要があるかもしれません。在庫を確保してからメールを送信するまでの途中でサーバーがクラッシュすると、どうなるでしょうか？

マイクロサービス開発者は通常、Celery、Sidekiq、Temporal、AWS Step Functions、Kafka などの複雑なインフラストラクチャに頼ります。タスクの信頼性を確保するためだけに、入り組んだ補償ロジックや手動のリトライループを書き、小さなコード片を異なるサービスに分割することになります。その結果、ビジネスロジックが断片化してしまいます。

## Vox パラダイム: ネイティブ永続実行

Vox では、通常の `fn` 宣言を使用するだけで **Durable Execution** を標準で利用できます — インタプリタ型のランタイムがジャーナリングを自動的に処理します。

直線的で同期的なコードのように見える単一の関数を記述します。その裏側で、Vox は各 `activity` の結果を永続ジャーナルまたは VoxDB に記録します。ワークフローの途中でサーバーが強制終了されても、再起動時に Vox はワークフローの状態を高速にリプレイし、完了済みのステップをネイティブにスキップし（再実行せずに）、中断したまさにそのコード行から実行を再開します。

## コアスニペット: サーバークラッシュを乗り切る

```vox
activity charge_payment(amount: int, token: str) to Result[str] {
    if amount <= 0 {
        return Error("Invalid payment amount")
    }
    return Ok("tx_" + token)
}

activity send_email(user: str, message: str) to Result[str] {
    return Ok("sent to " + user + ": " + message)
}

workflow process_order(customer: str, amount: int, card_tok: str) to Result[str] {
    // 1. Charge via retryable activity.
    let payment = charge_payment(amount, card_tok) with { retries: 3, timeout: "30s", initial_backoff: "500ms" }

    // 2. Send email once payment succeeds.
    return match payment {
        Ok(payment_id) => send_email(customer, "Receipt for " + payment_id)
        Error(err) => Error(err)
    }
}
```

## プロセスの実行

1. スニペットをプロジェクトに保存します。
2. オーケストレーターのランタイムは、ワークフローの状態を永続化するためにローカルの状態ストアを必要とします。実行:

   ```bash
   vox run server.vox
   ```

ローカルストレージにマッピングされたジャーナルレイヤーを自動的に起動します。

## 成熟度と制限事項

- **成熟度:** `spec_plus_runtime` — 永続ジャーナル v1 はコントラクトファーストです。オペレーター UX およびすべての言語キーワードパスは、最新の ADR とコンパイラのリリースノートに照らして確認する必要があります。
- **制限事項 ID:** [L-028](../../../contracts/journeys/limitations.v1.yaml)（完了およびスケルトンポリシーは単一のスイッチではなく、複数の CI コマンドにまたがります）。

## 詳細解説

Voxの永続的ワークフローにおける理論的な制約とアーキテクチャ構成について詳しく知るには：

- **[チュートリアル: ワークフローの耐久性](../tutorials/tut-workflow-durability.md)**: リカバリ機構のステップバイステップの解説。
- **[解説: 永続実行](../explanation/expl-durable-execution.md)**: Vox がリプレイの安全性を追跡し、副作用のべき等性を保証する仕組みを詳しく解説します。
- **[永続ワークフロージャーナル契約 v1](../adr/019-durable-workflow-journal-contract-v1.md)**: コンパイル済みステートマシンに課されるストレージ形式と制約を規定するADR。
