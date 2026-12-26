---
title: "여정: 단일 파일 풀스택 데이터"
description: "Vox에서 별도의 API 계층을 작성하지 않고 데이터베이스 모델과 UI 컴포넌트를 배포하는 방법."
category: "Getting Started"
sort_order: 3

schema_type: "HowTo"
---

# 여정: 단일 파일 풀스택 데이터

## 현대 웹 개발의 중복 비용

대부분의 최신 앱에서 간단한 "할 일 목록"을 만들거나 데이터베이스 레코드를 표시하려면 세 개의 서로 다른 계층에 걸쳐 데이터 구조를 중복 정의해야 합니다:

1. **데이터베이스**: SQL 마이그레이션 또는 Prisma 스키마(`table tasks...`).
2. **백엔드 ORM**: DB와 로직을 연결하는 구조 로직(예: Rust 구조체).
3. **API 계층**: 구조체를 JSON으로 직렬화하는 Express/Axum HTTP 엔드포인트.
4. **프론트엔드**: 쿼리 출력을 반영하는 TypeScript `interface Task { id: string, title: string }`.

이로 인해 필드 하나만 변경되어도 극심한 마찰이 발생해 API가 깨지며, 아주 작은 데이터 조정에도 개발자가 다섯 개의 파일을 오가야만 합니다.

## Vox 패러다임: API 계층 없음

Vox를 사용하면 이를 단일 진실 공급원에서 선언할 수 있습니다. 하나의 `table` 정의가 올바른 Rust 구조체와 SQLite 바인딩으로 컴파일됩니다. 하나의 `server`/`query`/`mutation` 함수가 Axum 핸들러 *및* 이에 대응하는 TypeScript 직렬화 클라이언트(`vox-client.ts`)를 생성합니다. 그런 다음 `component` 선언은 마치 React 클라이언트의 네이티브 함수인 것처럼 서버 함수를 직접 호출합니다.

보일러플레이트 작성을 피할 수 있습니다. 상태 동기화와 타입 검사가 컴파일 시점에 수직 스택 전체에 걸쳐 안전하게 이루어집니다.

## 핵심 스니펫: 수직 슬라이스

아래는 단일 `.vox` 파일에 담긴 완전하고 정상 작동하는 React 프런트엔드와 Rust 백엔드입니다.

```vox
// 1. DDL & Struct defined once entirely.
table Task {
    title: str
    done: bool
    owner: str
}

// 2. Server query and mutation automatically generated. Typed args enforce contract.
query list_tasks() to int {
    return len(db.Task.all())
}

mutation create_task(title: str, owner: str) to Result[str] {
    db.Task.insert({ title: title, done: false, owner: owner })?
    return Ok("created")
}

// 3. UI logic emitted as a plain React component (TSX) for the external frontend.
component TaskList() {
    state count: int = 0
    view: column(gap=2) {
        text() { "Tasks" }
    }
}

// Server Side Routing mapped directly to the UI elements.
routes {
    "/" to TaskList
}
```

## 프로세스 실행

1. 코드를 `src/main.vox`에 넣으세요.
2. 초기화 및 실행:

   ```bash
   vox build src/main.vox -o dist
   vox run src/main.vox
   ```

3. Vox는 즉시 `Task` 타입을 Rust 구조체로 컴파일하고, Codex를 통해 SQLite 테이블을 자동으로 생성하며, Axum 서버를 실행하고 React 번들을 컴파일합니다.

## 성숙도 및 제한 사항

- **성숙도:** `beta` — 웹 스택과 Codex 바인딩은 활발히 개발 중인 영역입니다. 사용 중인 컴파일러 버전의 골든 예제와 대조하여 검증하세요.
- **제한 사항 ID:** [L-021](../../../contracts/journeys/limitations.v1.yaml) (환경 경로가 잘못 설정되면 워크스페이스 로컬과 정식 Codex 저장소가 서로 달라질 수 있음).

## 심층 분석

컴파일러가 이를 투명하게 처리하는 방식을 살펴보려면:

- **[컴파일러 아키텍처 세부 정보](../explanation/expl-architecture.md)**
- **[ADR 010 — Vox 웹의 중추로서의 TanStack](../adr/010-tanstack-web-spine.md)**: Vox가 생성한 React 컴포넌트가 로딩 화면 없이 반응형 상태를 유지하기 위해 내부적으로 TanStack Query를 사용하는 이유.
- **[외부 프론트엔드 상호운용성 계획 2026](../architecture/external-frontend-interop-plan-2026.md)**: 외부 React 앱이 Vox가 내보낸 컴포넌트를 가져오고 생성된 `vox-client.ts`를 통해 Vox 엔드포인트를 호출하는 방법.
- **[설명: Vox 웹 아키텍처 및 TypeScript 상호 운용성](../reference/vox-web-stack.md)**: Vox AST와 `.tsx` 파일 생성 간의 컴파일 경계를 설명하는 SSOT입니다.
