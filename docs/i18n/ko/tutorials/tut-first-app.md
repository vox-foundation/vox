---
title: "튜토리얼: 협업 작업 목록 만들기"
description: "Vox로 스키마 테이블, 쿼리, 뮤테이션, 반응형 컴포넌트, 라우팅, 실시간 실행을 갖춘 풀스택 Task 앱을 처음부터 끝까지 구축합니다."
category: "Tutorials"
status: "current"
sort_order: 2
topic: "code-generation"
domain: "language"
authorship: "llm-assisted"
authorship_model: "claude-opus-4-6"
schema_type: "HowTo"
---
# 튜토리얼: 협업 작업 목록 만들기

<!-- kb:summary -->
단일 `.vox` 모듈로 영속적인 작업 목록 애플리케이션을 구축하는 단계별 풀스택 튜토리얼입니다. `vox init`으로 워크스페이스 초기화, SQL 기반 `table Task` 스키마 선언, `Result[str]` 오류 전파를 포함한 `query` 및 `mutation` 엔드포인트 추가, 라우트 바인딩을 갖춘 반응형 UI `component` 구축, `vox check`, `vox build`, `vox run` 실행을 다룹니다.
<!-- /kb:summary -->

하나의 `.vox` 파일에서 `table`, `query`, `mutation`, `component`, 라우트로 풀스택 작업 목록을 만드는 방법을 알아보세요.

[시작하기 §2](tut-getting-started.md)의 스케치를 살펴본 뒤 여기에서 시작하세요. 컴파일러 출력을 나란히 비교한 내용은 [풀스택 워크스루](tut-fullstack-walkthrough.mdx)에서 확인할 수 있습니다. 설치 단계는 [Vox 설치](../reference/installation.md)에 있습니다.

![서버와 데이터베이스를 통해 하나의 작업 목록을 공유하는 두 대의 노트북](../assets/collaborative-task-list.png)

## 1. 프로젝트 초기화

새 디렉터리를 만들고 Vox 애플리케이션을 초기화하세요:

```bash
mkdir vox-task-list
cd vox-task-list
vox init
```

## 2. 데이터 모델 정의

`src/main.vox` 파일을 여세요. 먼저 "Task"가 무엇인지 정의하는 것부터 시작하겠습니다. `table` 키워드를 사용하여 영구 데이터베이스 테이블을 생성합니다.

```vox
table Task {
    title: str
    done: bool
}
```

## 3. 서버 로직 구현

다음으로 데이터베이스와 상호작용하기 위해 `mutation` 및 `query` 함수를 추가합니다.

```vox
query get_tasks() to int {
    return len(db.Task.all())
}

mutation create_task(title: str) to Result[str] {
    db.Task.insert({ title: title, done: false })?
    return Ok("created")
}
```

## 4. UI 구축

이제 `component` 선언을 사용하여 프론트엔드를 만들어 보겠습니다. Vox 컴포넌트는 JSX와 유사한 문법을 사용하며, 외부 프론트엔드에서 사용되는 일반 React/TSX 컴포넌트로 컴파일됩니다.

```vox
component TaskList() {
    view: text() { "Hello Vox" }
}
```

## 5. 하나로 연결하기

마지막으로, 라우트를 `TaskList` 컴포넌트에 매핑합니다.

```vox
routes {
    "/" to TaskList
}
```

## 6. 빌드 및 실행

앱을 컴파일하고 개발 서버를 시작하세요:

```bash
vox check src/main.vox
vox build src/main.vox
vox run src/main.vox
```

`http://localhost:3000`에 방문하여 협업 작업 목록이 실제로 작동하는 모습을 확인해 보세요!

---

**다음 단계**:
- [대화형 풀스택 둘러보기](tut-fullstack-walkthrough.mdx) — 생성된 SQL, Axum 및 React TSX 출력을 나란히 살펴보세요.
- [체크포인트 체크리스트](tut-first-vox-app-checkpoints.md) — 최소 컴파일 및 실행 파이프라인을 검증하세요.
- [Actor 기초](tut-actor-basics.md) — 공유 상태로 실시간 협업을 추가합니다.
- [내구성 워크플로](tut-workflow-durability.md) — 작업 알림을 자동화합니다.
- [지식베이스 및 자가 치유 OpenWiki 관리](tut-knowledgebase-and-openwiki.mdx) — 스키마와 라우트에서 5계층 OpenWiki 허브를 자동으로 생성합니다.
- [심층 연구 및 Scientia 출판](tut-deep-research-and-scientia.mdx) — 실증 벤치마크를 연구에서 출판으로 이어지는 플라이휠에 연결합니다.
