---
title: "여정: 복원력 있는 AI 에이전트 구축하기"
description: "Vox의 네이티브 MCP 통합, 벡터 메모리, 타입 안전성을 활용하여 쉽게 변형되는 LLM 오케스트레이션 계층 없이 신뢰할 수 있는 상태 저장 AI 에이전트를 구축하는 방법."
category: "Getting Started"
sort_order: 1

schema_type: "HowTo"
keywords: ["build resilient AI agents", "durable agentic workflows", "LLM programming guide", "MCP agent tools"]
---

# 여정: 복원력 있는 AI 에이전트 구축하기

## LLM 오케스트레이션의 망가진 현실

지능형 AI 에이전트를 구축하는 일은 일반적으로 언어 모델을 애플리케이션 상태에 임시방편으로 이어 붙이는 과정을 수반합니다. 이를 위해서는 쉽게 깨지는 Python 스크립트나 Langchain과 같은 복잡한 TypeScript 오케스트레이터를 작성해야 합니다.

에이전트가 도구를 안정적으로 실행하고, JSON 도구 호출 응답을 파싱하고, 실패 시 재시도하며, 상호작용의 상태 기반 메모리를 유지해야 하는 순간 인프라 복잡성이 폭발적으로 증가합니다. LLM은 인자를 환각으로 생성하고, 중첩된 필드를 누락하며, 애플리케이션 로직을 깨뜨립니다.

## Vox 패러다임: 내장형, 타입 안전 오케스트레이션

Vox는 명시적으로 AI 네이티브 프로그래밍 언어로 설계되었습니다. Vox가 Model Context Protocol(MCP) 도구 스키마를 네이티브로 생성하고 상태 저장 LLM 쿼리를 네이티브로 조율하므로, 에이전트를 구축하기 위해 외부 오케스트레이션 라이브러리가 필요하지 않습니다.

Vox에서는 생성형 모델의 혼돈이 컴파일러의 제로 널 보장(`Result` 및 `Option`)으로 제한됩니다. 엄격한 경계는 직접 정의하세요. 내부 배관 작업은 Vox가 처리합니다.

## 핵심 스니펫: 에이전트 도구 만들기

`tool`을 단독으로 선언하면 Vox는 독스트링, 타입, 반환 구조를 파싱하여 함수를 LLM에서 바로 실행할 수 있는 스키마로 변환합니다.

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

## 프로세스 실행

1. 위 스니펫을 `src/agent.vox`와 같은 진입점에 저장하세요.
2. 컴파일 및 실행:

   ```bash
   vox build src/agent.vox
   vox run src/agent.vox
   ```

3. Vox가 개발 서버를 시작합니다. 엔드포인트에 즉시 쿼리할 수 있게 되며, MCP 모드로 실행 중인 경우 에이전트 도구가 검색될 수 있도록 자동으로 브로드캐스트됩니다.

## 성숙도 및 제한 사항

- **성숙도:** `tool` 형태의 예제는 `beta` — 컴파일러 및 MCP 레지스트리 경로는 계속 변화하므로, 스니펫은 모든 필드가 배포된 스키마와 일치한다는 보장이 아닌 참고용으로 활용하세요.
- **제한 사항 ID:** [L-001](../../../contracts/journeys/limitations.v1.yaml) (문서가 부분적인 MCP 표면을 과장하여 설명할 수 있음), [L-023](../../../contracts/journeys/limitations.v1.yaml) (MCP 도구 레지스트리 동등성은 지속적으로 유지 관리 중임).

## 심층 분석

이 패턴을 진정으로 수평 확장하려면 Vox가 내부적으로 AI 오케스트레이션을 어떻게 구현하는지 살펴보세요:

- **[방법: AI 에이전트 및 MCP 도구 구축](../how-to/how-to-ai-agents.md)**: 더 복잡한 통합 루프를 살펴보세요.
- **[Vox 언어의 MCP 노출](../archive/research-2026-q1/mcp-vox-language-exposure.md)**: 데코레이터가 MCP JSON-Schema 사양으로 변환되는 방식을 설명하는 SSOT.
- **[Socrates 환각 방지 프로토콜](../adr/005-socrates-anti-hallucination-ssot.md)**: 잘못된 형식의 에이전트 출력이 실행 루프에 도달하기 전에 Vox가 이를 평가하고 거부하는 방법입니다.
