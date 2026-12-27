---
title: "여정: 네이티브 Rust LLM 학습"
description: "Python 환경을 깊이 파고들지 않고도 Vox의 네이티브 ML 툴체인을 사용하여 애플리케이션 데이터에서 직접 오픈 가중치를 미세 조정하는 방법입니다."
category: "Getting Started"
sort_order: 4

schema_type: "HowTo"
---

# 여정: 네이티브 Rust LLM 학습

## Python ML 환경의 저주

Rust나 일반적인 구조화된 백엔드에 저장된 도메인 특화 애플리케이션 데이터를 모델 미세 조정에 사용하려 하면, 도구 간의 심각한 단절에 직면하게 됩니다.

프로덕션에서 데이터를 직접 가져와 JSONL 파일로 덤프하고 전송한 다음, 복잡한 가상 환경(venv/Conda)을 구성하고 중첩된 CUDA PyTorch 종속성을 관리하며, Jupyter 노트북에서 Python 멀티스레딩 환경과 씨름해야 합니다. 애플리케이션 로직은 사실상 ML 운영 계층과 분리됩니다.

## Vox 패러다임: Python 없는 네이티브 파인튜닝

Vox 툴체인은 **MENS**를 통해 네이티브 하드웨어 가속 **QLoRA** 파인튜닝을 제공하여 이러한 상충 관계를 해결합니다: **`vox mens train`**은 **`vox-populi`**에서 **Candle + qlora-rs**를 디스패치합니다(**Rust `hf-hub`**를 통한 HF 가중치). **`vox-tensor`**는 **`VoxTokenizer`**, JSONL 로딩, **Burn** 스크래치 경로를 제공합니다 — HF QLoRA와는 다른 트랙입니다.

코퍼스 쌍을 추출하고 **`train.jsonl`**을 구성하여 **Python 학습 루프 없이** 학습을 실행할 수 있습니다. 현재 운영자 인터페이스는 **CLI**와 코퍼스 명령어이며, 언어 내 오케스트레이션은 제품 방향으로 남아 있습니다.

공식 파이프라인 맵(소스 → 컴파일러 → 골든 → 코퍼스 → Mens): [Vox 소스 → Mens 파이프라인 SSOT](../archive/research-2026-q1/vox-source-to-mens-pipeline-ssot.md). 데이터셋 계약: [Mens 학습 데이터 계약](../reference/mens-training-data-contract.md).

## 예시 스니펫 (배포된 CLI가 아님)

다음 **Vox 형태의 의사 코드**는 소스에서 학습이 어떻게 표현될 수 있는지 개략적으로 보여 주며, **현재 지원되는 경로**는 **`vox mens train`**([mens-training.md](../reference/mens-training.md) 참조)입니다.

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

## 프로세스 실행 (운영자)

NVIDIA 하드웨어에서는 **`mens-candle-cuda`**를 사용하여 **`vox-cli`**를 빌드하세요([mens-training.md](../reference/mens-training.md) 및 `AGENTS.md`의 워크스페이스 빌드 참고 사항 참조). 그런 다음:

```bash
vox mens corpus pairs …   # produce target/dogfood/train.jsonl (see expl-ml-pipeline)
vox mens train --device cuda --data-dir target/dogfood --output-dir mens/runs/latest
```

`--backend qlora`와 `--tokenizer hf`는 **기본값**입니다: 가중치는 네이티브로 가져옵니다; **PyTorch 없는** 학습 스택입니다.

## 성숙도 및 제한 사항

- **성숙도:** 지원되는 프리셋에서 **`vox mens train`** CLI 경로는 `stable`이며, GPU 커널에는 문서화된 CUDA 빌드 별칭이 필요합니다(`AGENTS.md` 참조).
- **제한 사항 ID:** [L-005](../../../contracts/journeys/limitations.v1.yaml) (기본 `vox-cli` 빌드는 Mens CUDA 기능 세트로 다시 빌드하기 전까지 GPU 학습/서빙 기능을 생략할 수 있습니다).

## 심층 분석

- **[ADR 003 — Python 대신 네이티브 Rust 학습](../adr/003-native-training-over-python.md)**: 프로젝트가 파이프라인에서 Python/Unsloth를 벗어난 이유와 **네이티브 Candle QLoRA**가 “QLoRA는 Python으로”라는 가정을 대체한 과정.
- **[ADR 006 — qlora-rs 기반 Mens 전체 그래프 Candle QLoRA](../adr/006-mens-full-graph-qlora-qlora-rs.md)**: qlora-rs 통합 및 범위.
- **[네이티브 ML 학습 파이프라인](../explanation/expl-ml-pipeline.md)**: 코퍼스 → **`vox mens train`** → 평가 게이트.
- **[Mens 네이티브 학습 SSOT (Candle QLoRA)](../reference/mens-training.md)**: 계약, 사전 점검, 병합/서빙 매트릭스 및 CLI 진리표.
