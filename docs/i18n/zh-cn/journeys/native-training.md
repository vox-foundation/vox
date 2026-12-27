---
title: "旅程：原生 Rust LLM 训练"
description: "如何使用 Vox 的原生 ML 工具链直接从你的应用数据微调开放权重，而无需深入 Python 环境。"
category: "Getting Started"
sort_order: 4

schema_type: "HowTo"
---

# 历程：原生 Rust LLM 训练

## Python ML 环境的诅咒

当你的特定领域应用数据存放在 Rust 或典型的结构化后端中，并希望用它来微调模型时，你会遇到巨大的工具链断层。

你必须直接从生产环境拉取数据，将其转储为 JSONL 文件，传输这些文件，搭建复杂的虚拟环境（venv/Conda），管理嵌套的 CUDA PyTorch 依赖项，并在 Jupyter Notebook 中与 Python 多线程环境作斗争。你的应用逻辑实际上与 ML 运维层脱节。

## Vox 范式：零 Python 原生微调

Vox 工具链通过 **MENS** 提供原生硬件加速的 **QLoRA** 微调来解决这一矛盾：**`vox mens train`** 在 **`vox-populi`** 中调度 **Candle + qlora-rs**（通过 **Rust `hf-hub`** 获取 HF 权重）。**`vox-tensor`** 提供 **`VoxTokenizer`**、JSONL 加载以及 **Burn** 从头训练路径——这与 HF QLoRA 是两条不同的路线。

你可以提取语料对、组装 **`train.jsonl`**，并且**无需 Python 训练循环**即可运行训练。目前的操作界面是 **CLI** 和语料命令；语言内编排仍是产品方向。

权威流水线映射（源码 → 编译器 → 黄金样本 → 语料库 → Mens）：[Vox 源码 → Mens 流水线 SSOT](../archive/research-2026-q1/vox-source-to-mens-pipeline-ssot.md)。数据集契约：[Mens 训练数据契约](../reference/mens-training-data-contract.md)。

## 示例片段（非实际发布的 CLI）

以下 **Vox 风格伪代码** 概要展示了如何在源码中表达训练；**当前受支持的路径**是 **`vox mens train`**（详见 [mens-training.md](../reference/mens-training.md)）。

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

## 运行进程（运维人员）

在 NVIDIA 硬件上，使用 **`mens-candle-cuda`** 构建 **`vox-cli`**（请参阅 [mens-training.md](../reference/mens-training.md) 和 `AGENTS.md` 中的工作区构建说明）。然后：

```bash
vox mens corpus pairs …   # produce target/dogfood/train.jsonl (see expl-ml-pipeline)
vox mens train --device cuda --data-dir target/dogfood --output-dir mens/runs/latest
```

`--backend qlora` 和 `--tokenizer hf` 是**默认选项**：原生获取权重；**无需 PyTorch** 训练栈。

## 成熟度与限制

- **成熟度：** 在受支持的预设上，**`vox mens train`** CLI 路径为 `stable`；GPU 内核需要文档中说明的 CUDA 构建别名（请参阅 `AGENTS.md`）。
- **限制 ID：** [L-005](../../../contracts/journeys/limitations.v1.yaml)（默认的 `vox-cli` 构建可能会省略 GPU 训练/服务功能，直到使用 Mens CUDA 功能集重新构建）。

## 深入解析

- **[ADR 003 — 原生 Rust 训练替代 Python](../adr/003-native-training-over-python.md)**：项目为何在流水线中放弃 Python/Unsloth，以及**原生 Candle QLoRA** 如何取代“用 Python 进行 QLoRA”的假设。
- **[ADR 006 — 使用 qlora-rs 实现 Mens 全图 Candle QLoRA](../adr/006-mens-full-graph-qlora-qlora-rs.md)**：qlora-rs 集成与范围。
- **[原生 ML 训练流水线](../explanation/expl-ml-pipeline.md)**：语料库 → **`vox mens train`** → 评估门禁。
- **[Mens 原生训练 SSOT（Candle QLoRA）](../reference/mens-training.md)**：契约、预检、合并/服务矩阵以及 CLI 真值表。
