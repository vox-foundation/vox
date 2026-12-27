---
title: "여정: 신뢰할 수 있는 백그라운드 워크플로"
description: "마이크로서비스 안정성을 위해 Vox의 네이티브 내구성 실행(Durable Execution)을 사용하여 취약한 외부 작업 큐에서 벗어나는 방법."
category: "Getting Started"
sort_order: 2

schema_type: "HowTo"
---

# 여정: 신뢰할 수 있는 백그라운드 워크플로

## 작업 큐의 취약한 현실

사용자가 주문을 제출하면 시스템은 신용카드를 결제하고, 재고를 예약하며, 이메일을 발송해야 할 수 있습니다. 재고 예약과 이메일 발송 중간에 서버가 비정상 종료되면 어떻게 될까요?

마이크로서비스 개발자는 일반적으로 Celery, Sidekiq, Temporal, AWS Step Functions 또는 Kafka 같은 복잡한 인프라를 선택합니다. 작업 신뢰성을 보장하기 위해서만 복잡하게 얽힌 보상 로직과 수동 재시도 루프를 작성하고, 작은 코드 조각들을 서로 다른 서비스에 걸쳐 분리하게 됩니다. 이로 인해 비즈니스 로직이 파편화됩니다.

## Vox 패러다임: 네이티브 내구성 실행

Vox는 일반 `fn` 선언만으로 **내구성 실행(Durable Execution)**을 기본 제공합니다 — 인터프리터 런타임이 저널링을 자동으로 처리합니다.

선형적인 동기 코드처럼 보이는 단일 함수를 작성합니다. 내부적으로 Vox는 각 `activity`의 결과를 영구 저널 또는 VoxDB에 기록합니다. 워크플로 도중 서버가 강제 종료되면 재시작 시 Vox는 워크플로 상태를 빠르게 재생하고, 이미 완료된 단계는 (다시 실행하지 않고) 네이티브 방식으로 건너뛰며, 중단되었던 정확한 코드 줄에서 실행을 재개합니다.

## 핵심 스니펫: 서버 크래시에서 살아남기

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

## 프로세스 실행

1. 스니펫을 프로젝트에 저장하세요.
2. 오케스트레이터 런타임은 워크플로 상태를 영속적으로 저장하기 위해 로컬 상태 저장소가 필요합니다. 실행:

   ```bash
   vox run server.vox
   ```

로컬 스토리지에 매핑된 저널 계층을 자동으로 시작합니다.

## 성숙도 및 제한 사항

- **성숙도:** `spec_plus_runtime` — 내구성 저널 v1은 계약 우선입니다. 운영자 UX와 모든 언어 키워드 경로는 최신 ADR 및 컴파일러 릴리스 노트를 기준으로 확인해야 합니다.
- **제한 ID:** [L-028](../../../contracts/journeys/limitations.v1.yaml) (완료 및 스켈레톤 정책은 단일 스위치가 아니라 여러 CI 명령에 걸쳐 있습니다).

## 심층 분석

Vox의 내구성 있는 워크플로의 이론적 제약 사항과 아키텍처 구조에 대해 자세히 알아보려면:

- **[튜토리얼: 워크플로 내구성](../tutorials/tut-workflow-durability.md)**: 복구 메커니즘에 대한 단계별 안내.
- **[설명: 내구성 실행](../explanation/expl-durable-execution.md)**: Vox가 재실행 안전성을 추적하고 부수 효과의 멱등성을 보장하는 방법을 심층적으로 살펴봅니다.
- **[내구성 워크플로 저널 계약 v1](../adr/019-durable-workflow-journal-contract-v1.md)**: 컴파일된 상태 머신에 적용되는 저장 형식과 제약 조건을 규정하는 ADR.
