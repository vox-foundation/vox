---
title: "튜토리얼: 워크플로 내구성"
description: "내구성 있는 VoxDb 저널을 기반으로 하는 Vox 워크플로와 액티비티를 사용하여 복원력 있는 장기 실행 프로세스를 구축하는 방법을 알아보세요."
category: "Tutorials"
status: "current"
sort_order: 6
topic: "durable-workflows"
domain: "runtime"
authorship: "llm-assisted"
authorship_model: "claude-opus-4-6"
schema_type: "HowTo"
---
# 튜토리얼: 워크플로 내구성

<!-- kb:summary -->
`VoxDbTracker` 기반의 `activity` 및 `workflow` 선언을 사용하여 Vox에서 크래시에 안전하고 재실행 가능한 백그라운드 프로세스를 구축하는 방법을 설명합니다. 내구성 있는 단계 순서 번호, 멱등적 액티비티 설계, `with { ... }` 블록의 재시도 옵션, 재시작 전반의 결정론적 재실행, 그리고 `match`를 사용한 명시적 `Result[T]` 오류 전파를 다룹니다.
<!-- /kb:summary -->

> [!NOTE]
> **Phase 6 기준 사실.** Activity 본문은 실행되며
> 결과. `workflow_wait`는 영속화된 재개 시각과 함께 대기 상태로 전환됩니다;
> `workflow_wait_signal`은 신호가 도착할 때까지 대기합니다. `with { }` 및
> `workflow.version` 동작. `vox build`로 생성된 래퍼는 동일한
> `vox mens workflow run`과 동일한 `VoxDbTracker` 엔진. Interp는 다음에 대해 안정(Stable)입니다
> 본문 우선 부분집합. 중첩 워크플로 및 메시 / `PopuliActivity`는
> 지원되지 않음(명시적 오류). 참조:
> [진정한 워크플로 내구성](../architecture/true-workflow-durability-design-2026.md).

Vox 워크플로를 사용하여 복원력이 뛰어난 장기 실행 프로세스를 구축하는 방법을 알아보세요. 이 튜토리얼에서는 현재 Vox가 지원하는 내구성 방식을 설명합니다: 인터프리터 기반 워크플로 리플레이, 안정적인 액티비티 ID, 멱등 액티비티.

> [!NOTE]
> `vox mens workflow ...` 및 생성된 Rust 래퍼는 하나의 엔진을 공유합니다.
> 중첩 워크플로 호출과 메시 / `PopuliActivity`는 여전히 서브셋 범위 밖에 남아 있습니다.

## 1. 장기 실행 작업의 과제

기존의 비동기 함수는 서버가 재시작되거나 네트워크 오류가 발생하면 상태를 잃습니다. Vox 워크플로는 완료된 각 활동의 순번과 출력을 `VoxDbTracker`에 영구 저장하여 이 문제를 해결합니다.

## 2. 워크플로 정의하기

단독 `activity` 및 `workflow` 키워드를 사용하여 명시적인 `Result[T]` 복구가 포함된 장기 실행 오케스트레이션을 기술하세요:

```vox
{{#include ../../../examples/golden/getting_started.vox:logic}}
```

또는 재생 가능한 검증 파이프라인 내에서 도메인 수준 검증을 결합하세요:

```vox
activity verify_citation_hash(slug: str, hash_hex: str) to Result[str] {
    if len(hash_hex) < 8 {
        return Error("Digest too short for immutable journal")
    }
    return Ok("verified:" + slug + "@" + hash_hex)
}

workflow curate_research_entry(slug: str, hash_hex: str) to str {
    let outcome = verify_citation_hash(slug, hash_hex)
    match outcome {
        Ok(receipt) => "Persisted: " + receipt
        Error(reason) => "Quarantined: " + reason
    }
}
```

`with` 블록은 액티비티의 실행 옵션을 제공합니다:
- `retries`: 워크플로 단계를 실패로 처리하기 전 시도 횟수
- `timeout`: 단일 실행에 허용되는 최대 시간
- `initial_backoff`: 첫 번째 재시도 전 지연 시간

## 3. 동작 방식

1. **단계 추적**: 인터프리트 런타임은 Codex 워크플로 추적 테이블에 활동 진행 상황을 기록합니다.
2. **복구**: 동일한 실행 식별자로 워크플로가 다시 시작되면, 런타임은 저널에서 결과를 읽어 성공적으로 완료된 단계를 건너뜁니다.
3. **멱등성**: 액티비티는 타임아웃이나 실패 시에도 안전하게 재시도할 수 있어야 합니다. 내구성 있는 단계 재생은 보편적인 정확히 한 번(exactly-once) 보장과 동일한 것이 아닙니다.

## 4. 워크플로 vs. 태스크

| 기능 | 일반 작업 | Vox 워크플로 |
|---------|--------------|--------------|
| 생존성 | 재부팅 시 종료 | 인터프리트된 워크플로 런타임이 단계를 재개 |
| 재시도 | 수동 `try/catch`| `with { retries }` 지원 |
| 상태 | 인메모리 | 내구성 있는 단계 추적 |

## 5. 모범 사례

- **멱등성**: 액티비티는 실패 후 재시도될 수 있으므로 멱등성을 가져야 합니다.
- **결정론적**: 워크플로 로직은 결정론적이어야 합니다. 워크플로 본문 내에서 `rand()`를 직접 사용하지 말고, 대신 액티비티를 사용하세요.
- **안정적인 단계 ID**: 재시작 후에도 안전하게 재개하려는 단계에는 명시적인 `activity_id` 값을 사용하세요. `with { id: "..." }`로 이를 설정합니다.

---

**다음 단계**:
- [심층 연구 및 Scientia 출판](tut-deep-research-and-scientia.mdx) — 다중 웨이브 연구 및 `arXiv.org` 스테이징 파이프라인을 오케스트레이션합니다.
- [지식 베이스, 자가 복구 OpenWiki 및 Doc Studio](tut-knowledgebase-and-openwiki.mdx) — 리포지토리 전반의 5계층 문서 동기화 및 복구를 자동화합니다.
- [언어 구문](../reference/ref-syntax.md) — 고급 워크플로 표현식을 살펴보세요.
- [첫 번째 앱](tut-first-app.md) — 작업 목록에 워크플로를 통합합니다.
