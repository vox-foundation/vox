---
title: "ジャーニー: ネイティブ Rust による LLM トレーニング"
description: "Python環境に深入りすることなく、VoxのネイティブMLツールチェーンを使用してアプリケーションデータから直接オープンウェイトをファインチューニングする方法。"
category: "Getting Started"
sort_order: 4

schema_type: "HowTo"
---

# ジャーニー: ネイティブ Rust による LLM トレーニング

## Python ML 環境の呪い

Rust や一般的な構造化バックエンドに格納されたドメイン固有のアプリケーションデータを用いてモデルをファインチューニングしたい場合、ツールの大きな断絶に直面します。

本番環境からデータを直接取得し、JSONL ファイルにダンプして転送し、複雑な仮想環境（venv/Conda）を立ち上げ、入れ子になった CUDA PyTorch の依存関係を管理し、Jupyter ノートブックで Python のマルチスレッド環境と格闘しなければなりません。アプリケーションロジックは、事実上 ML オペレーション層から切り離されてしまいます。

## Voxパラダイム：ゼロPythonネイティブファインチューニング

Vox ツールチェーンは、**MENS** を介してネイティブなハードウェアアクセラレーションによる **QLoRA** ファインチューニングを提供することで、このトレードオフを解消します： **`vox mens train`** は **`vox-populi`** 内の **Candle + qlora-rs** をディスパッチします（HF の重みは **Rust `hf-hub`** 経由）。 **`vox-tensor`** は **`VoxTokenizer`**、JSONL の読み込み、および **Burn** のスクラッチパスを提供します — これは HF QLoRA とは別のレーンです。

コーパスペアを抽出し、**`train.jsonl`** を組み立て、**Python のトレーニングループなしで**トレーニングを実行できます。現在の操作インターフェースは **CLI** とコーパスコマンドであり、言語内オーケストレーションは現時点では製品の方向性です。

正規のパイプラインマップ（ソース → コンパイラ → ゴールデン → コーパス → Mens）：[Vox ソース → Mens パイプライン SSOT](../archive/research-2026-q1/vox-source-to-mens-pipeline-ssot.md)。データセット契約：[Mens 学習データ契約](../reference/mens-training-data-contract.md)。

## 例示スニペット（出荷版の CLI ではありません）

以下の**Vox風の擬似コード**は、ソース内でトレーニングがどのように表現され得るかの概略を示しています。**現在サポートされている方法**は **`vox mens train`** です（[mens-training.md](../reference/mens-training.md) を参照）。

```vox
// We store high-quality agent queries and responses in a Codex table.
table AgentTelemetry {
    prompt_text: str
    optimal_response: str
}

type QloraConfig {
    r: int
    lora_alpha: int
    batch_size: int
    epochs: int
}

query telemetry_sample_count() to int {
    return len(db.AgentTelemetry.all())
}

mutation record_telemetry_pair(prompt_text: str, optimal_response: str) to Result[str] {
    db.AgentTelemetry.insert({
        prompt_text: prompt_text,
        optimal_response: optimal_response
    })?
    return Ok("recorded")
}

fn build_qlora_Run(base_model: str, cfg: QloraConfig) to Result[str] {
    if cfg.r <= 0 {
        return Error("LoRA rank must be positive")
    }
    return Ok("Configured QLoRA run for " + base_model)
}
```

## プロセスの実行（オペレーター）

NVIDIA ハードウェアでは、**`mens-candle-cuda`** を指定して **`vox-cli`** をビルドします（[mens-training.md](../reference/mens-training.md) および `AGENTS.md` のワークスペースのビルドメモを参照）。その後：

```bash
vox mens corpus pairs …   # produce target/dogfood/train.jsonl (see expl-ml-pipeline)
vox mens train --device cuda --data-dir target/dogfood --output-dir mens/runs/latest
```

`--backend qlora` と `--tokenizer hf` が**デフォルト**です: 重みはネイティブに取得され、**PyTorch の学習スタックは不要**です。

## 成熟度と制限事項

- **成熟度:** サポート対象のプリセットにおける **`vox mens train`** CLI パスについては `stable`。GPU カーネルにはドキュメントに記載された CUDA ビルドエイリアスが必要です（`AGENTS.md` を参照）。
- **制限事項 ID:** [L-005](../../../contracts/journeys/limitations.v1.yaml)（デフォルトの `vox-cli` ビルドでは、Mens CUDA 機能セットで再ビルドするまで GPU の学習/サーブ機能が省略される場合があります）。

## 詳細解説

- **[ADR 003 — PythonではなくネイティブRustでの学習](../adr/003-native-training-over-python.md)**: プロジェクトがパイプラインにおいてPython/Unslothを離れた理由と、**ネイティブCandle QLoRA**が「QLoRAにはPython」という前提に取って代わった経緯。
- **[ADR 006 — qlora-rs による Mens フルグラフ Candle QLoRA](../adr/006-mens-full-graph-qlora-qlora-rs.md)**: qlora-rs の統合とスコープ。
- **[ネイティブ ML トレーニングパイプライン](../explanation/expl-ml-pipeline.md)**: コーパス → **`vox mens train`** → 評価ゲート。
- **[Mens ネイティブ学習 SSOT (Candle QLoRA)](../reference/mens-training.md)**: コントラクト、プリフライト、マージ/サーブマトリクス、および CLI 真理値表。
