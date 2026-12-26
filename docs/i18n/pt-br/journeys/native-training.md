---
title: "Jornada: Treinamento Nativo de LLM em Rust"
description: "Como usar a cadeia de ferramentas de ML nativa do Vox para fazer ajuste fino de pesos abertos diretamente a partir dos dados da sua aplicação, sem mergulhar em ambientes Python."
category: "Getting Started"
sort_order: 4

schema_type: "HowTo"
---

# Jornada: Treinamento de LLM Nativo em Rust

## A Maldição dos Ambientes de ML em Python

Quando você tem dados de aplicação específicos de domínio armazenados em um backend em Rust ou estruturado típico e quer usá-los para fazer o ajuste fino de um modelo, você esbarra em uma enorme desconexão de ferramentas.

Você precisa extrair os dados diretamente de produção, despejá-los em arquivos JSONL, transferi-los, subir ambientes virtuais complexos (venv/Conda), gerenciar dependências aninhadas de PyTorch com CUDA e lutar contra ambientes multi-threading do Python em notebooks Jupyter. A lógica da sua aplicação se divorcia efetivamente da camada de operações de ML.

## O paradigma Vox: fine-tuning nativo sem Python

A cadeia de ferramentas Vox resolve essa tensão fornecendo ajuste fino **QLoRA** nativo acelerado por hardware via **MENS**: **`vox mens train`** despacha **Candle + qlora-rs** em **`vox-populi`** (pesos HF por meio do **Rust `hf-hub`**). **`vox-tensor`** fornece **`VoxTokenizer`**, carregamento de JSONL e o caminho do zero do **Burn** — uma via diferente do HF QLoRA.

Você pode extrair pares de corpus, montar **`train.jsonl`** e executar o treinamento **sem um loop de treinamento em Python**. Atualmente, a superfície do operador consiste na **CLI** e nos comandos de corpus; a orquestração na própria linguagem continua sendo uma direção de produto.

Mapa oficial do pipeline (fontes → compilador → goldens → corpus → Mens): [SSOT do pipeline de fontes Vox → Mens](../archive/research-2026-q1/vox-source-to-mens-pipeline-ssot.md). Contrato do conjunto de dados: [Contrato de dados de treinamento do Mens](../reference/mens-training-data-contract.md).

## Trecho ilustrativo (não é a CLI distribuída)

O **pseudocódigo em estilo Vox** a seguir esboça como o treinamento poderia ser expresso no código-fonte; o **caminho suportado hoje** é **`vox mens train`** (consulte [mens-training.md](../reference/mens-training.md)).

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

## Executando o processo (operador)

Em hardware NVIDIA, compile **`vox-cli`** com **`mens-candle-cuda`** (consulte [mens-training.md](../reference/mens-training.md) e as notas de compilação do workspace em `AGENTS.md`). Em seguida:

```bash
vox mens corpus pairs …   # produce target/dogfood/train.jsonl (see expl-ml-pipeline)
vox mens train --device cuda --data-dir target/dogfood --output-dir mens/runs/latest
```

`--backend qlora` e `--tokenizer hf` são **padrão**: os pesos são obtidos nativamente; **sem PyTorch** na stack de treinamento.

## Maturidade e limitações

- **Maturidade:** `stable` para o caminho da CLI **`vox mens train`** em predefinições suportadas; kernels de GPU exigem o alias de build CUDA documentado (consulte `AGENTS.md`).
- **IDs de limitação:** [L-005](../../../contracts/journeys/limitations.v1.yaml) (a compilação padrão do `vox-cli` pode omitir recursos de treinamento/serviço em GPU até ser recompilada com o conjunto de recursos Mens CUDA).

## Análises aprofundadas

- **[ADR 003 — Treinamento Nativo em Rust em Vez de Python](../adr/003-native-training-over-python.md)**: Por que o projeto deixou de usar Python/Unsloth no pipeline e como o **Candle QLoRA nativo** substituiu a suposição de “Python para QLoRA”.
- **[ADR 006 — Candle QLoRA de grafo completo do Mens com qlora-rs](../adr/006-mens-full-graph-qlora-qlora-rs.md)**: integração e escopo do qlora-rs.
- **[Pipeline Nativo de Treinamento de ML](../explanation/expl-ml-pipeline.md)**: Corpus → **`vox mens train`** → gates de avaliação.
- **[SSOT de treinamento nativo do Mens (Candle QLoRA)](../reference/mens-training.md)**: Contrato, pré-verificação, matriz de merge/serve e tabela-verdade da CLI.
