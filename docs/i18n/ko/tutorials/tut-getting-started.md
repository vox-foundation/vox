---
title: "시작하기: 60초 샌드박스에서 풀스택 및 Axis IDE까지"
description: "60초 만에 첫 .vox 프로그램을 실행하고, 5분 만에 단일 파일 풀스택 앱을 빌드하며, 15분 만에 Axis Agent Workbench를 시작하세요."
category: "Tutorials"
status: "current"
sort_order: 1
topic: "language-grammar"
domain: "language"
authorship: "llm-assisted"
authorship_model: "claude-opus-4-6"
schema_type: "HowTo"
keywords: ["Vox installation", "getting started Vox", "AI programming language tutorial", "Rust TypeScript compiler"]
code_anchors:
  - "examples/golden/getting_started.vox"
  - "crates/vox-cli/src/main.rs"
---

# 시작하기: 60초 샌드박스에서 풀스택 및 Axis IDE까지

<!-- kb:summary -->
이 빠른 시작 가이드는 세 가지 실습 단계를 통해 개발자가 Vox를 익힐 수 있도록 안내합니다. 첫째, 빌드 대기 시간 없이 60초 만에 브라우저 컴파일러 플레이그라운드 또는 샌드박스화된 `vox run` 인터프리터에서 `.vox`를 즉시 실행합니다. 둘째, `table`, `query`, `mutation`, `server`, `component`, `tool` 선언을 결합해 5분 만에 단일 파일 풀스택 애플리케이션을 작성합니다. 셋째, 15분 만에 소스에서 `vox` CLI를 빌드하여 내구성 있는 `workflow`/`activity` 저널을 실행하고 Vox Axis 데스크톱 워크벤치를 시작합니다.
<!-- /kb:summary -->

지금 만들고 싶은 것에 맞는 시작 깊이를 선택하세요:

```vox-diagram
graph {
    direction: right
    node T1: "60 Seconds: Zero-Install Playground & vox run"
    node T2: "5 Minutes: Single-File Full-Stack App"
    node T3: "15 Minutes: Source Build, Workflows & Axis GUI"
    T1 -> T2
    T2 -> T3
}
```

---

## 1. 60초 무설치 샌드박스

Vox를 체험하기 위해 Rust 워크스페이스를 컴파일할 필요는 **없습니다**. [대화형 `.vox` 컴파일러 플레이그라운드](../index.mdx#try-it)에서 `.vox` 프로그램을 즉시 실행하거나, `vox`가 이미 `PATH`에 등록되어 있다면 권한 샌드박스가 적용된 인터프리터(`vox run --interp`)에서 모든 `.vox` 스크립트를 직접 실행할 수 있습니다.

단일 파일 `hello_tasks.vox`를 생성하세요:

```vox
table Task {
    title: str
    done:  bool
}

query count_tasks() to int {
    return len(db.Task.all())
}

tool "Mark a task complete in the database" complete_task(id: Id[Task]) to Result[str] {
    db.Task.delete(id)?
    return Ok("done")
}

mutation seed_and_complete() to Result[str] {
    let id = db.Task.insert({ title: "Run Vox in 60 seconds", done: false })?
    print("Tasks queued: " + str(count_tasks()))
    let status = complete_task(id)?
    print("Tasks remaining: " + str(count_tasks()))
    return Ok(status)
}
```

Rust 컴파일 단계 없이 인터프리터에서 즉시 실행하세요:

```bash
vox run --interp hello_tasks.vox
```

그 22줄에서 일어나는 일:
- **`table Task { ... }`**는 타입이 지정된 기본 키(`Id[Task]`)를 가진 인메모리 또는 Turso/SQLite 테이블을 정의합니다.
- **`query count_tasks() to int`**는 읽기 전용 데이터베이스 쿼리를 선언합니다.
- **`tool "..." complete_task(...) to Result[str]`**는 숨겨진 예외를 발생시키는 대신 `Result[str]`(`Ok` 또는 `Error`)를 반환하며, AI가 호출할 수 있는 Model Context Protocol (MCP) 도구를 노출합니다.

---

## 2. 5분 완성 단일 파일 풀스택 앱

이 섹션은 간단한 개요일 뿐입니다: 파일 하나, 몇 개의 선언, 그리고 `vox check`와 `vox run`. 작업 목록 빌드는 [첫 풀스택 앱](tut-first-app.md)에서 다룹니다. SQL, Axum, React 출력을 나란히 비교한 내용은 [풀스택 워크스루](tut-fullstack-walkthrough.mdx)에 있습니다.

스크립트를 풀스택 웹 애플리케이션(데이터베이스 스키마 + Rust Axum HTTP 엔드포인트 + React/TypeScript UI)으로 전환할 준비가 되면 프로젝트를 스캐폴딩하세요:

```bash
vox init my-app
cd my-app
```

`src/main.vox`를 여세요. 하나의 `.vox` 파일이 데이터 모델, 백엔드 서버 엔드포인트, 반응형 UI 컴포넌트 및 HTTP 라우트를 선언합니다:

```vox
table Note {
    title: str
    content: str
    created_at: str
}

server add_note(title: str, content: str) to Result[str] {
    return Ok("Added: " + title)
}

server list_notes() to Result[str] {
    return Ok("[]")
}

component App() {
    view: column(raw_class="app") {
        heading(level=1) { "My Vox App" }
        text() { "Edit src/main.vox to get started" }
    }
}

routes {
    "/" to App
}
```

### 하나의 `.vox` 파일이 4개의 타깃으로 컴파일되는 방식

![하나의 .vox 파일이 데이터베이스, 서버, 브라우저 UI로 뻗어 나가는 모습](../assets/one-file-three-layers.png)

| 선언 | 목적 | `vox build`가 생성하는 것 |
|---|---|---|
| `table Note { ... }` | 데이터의 단일 진실 공급원 | SQLite/Turso DDL + 마이그레이션 diff + 타입이 지정된 Rust/TS 행 구조체 |
| `server add_note(...)` | 백엔드 쓰기 엔드포인트 | `Result[T]` 오류 전파를 갖춘 타입 지정 Rust Axum 라우트 핸들러 |
| `server list_notes()` | 백엔드 읽기 엔드포인트 | 타입이 지정된 Rust Axum 라우트 핸들러 + 생성된 TypeScript fetch 클라이언트 |
| `component App()` | 반응형 브라우저 UI | TypeScript / React (`.tsx`) 컴포넌트 |
| `routes { "/" to App }` | URL 라우팅 테이블 | 클라이언트 및 서버 라우터 바인딩 |

애플리케이션을 타입 검사하고 실행하세요:

```bash
vox check src/main.vox
vox run src/main.vox
```

---

## 3. 15분 에이전트 하네스, 내구성 있는 워크플로 및 Axis GUI

> [!NOTE]
> **소스에서 `vox` 빌드하기:** 1.0 이전 워크스페이스 빌드는 Rust 컴파일러, 오케스트레이터, 네이티브 런타임 크레이트를 소스에서 컴파일합니다(`rust-toolchain.toml`이 워크스페이스 Rust 채널을 고정합니다). 플랫폼 사전 요구 사항은 [Vox 설치](../reference/installation.md)를 참조하세요.

### 1단계: 설치 후 확인

[Vox 설치](../reference/installation.md#quick-install-from-source)를 참고하여 소스에서 설치하세요. 동일한 클론 및 `cargo install` 명령은 [저장소 README](https://github.com/vox-foundation/vox#trying-it)에도 있습니다. 이 튜토리얼에서는 해당 명령을 반복하지 않습니다. 그런 다음 툴체인을 확인하세요:

```bash
vox doctor
```

### 2단계: 크래시에 안전한 내구성 워크플로 추가

요청 도중 서버가 재시작되면 상태를 잃는 일반 함수와 달리, `activity` 및 `workflow` 블록은 모든 단계 순번을 SQLite/Turso에 저널링하므로 중단된 실행이 결정론적으로 재생됩니다:

```vox
activity charge_card(amount_cents: int) to Result[str] {
    if amount_cents > 50000 {
        return Error("Amount exceeds single-charge limit")
    }
    return Ok("tx_verified_9001")
}

workflow process_subscription(amount_cents: int) to str {
    let res = charge_card(amount_cents)
    match res {
        Ok(tx) => "Charged receipt: " + tx
        Error(reason) => "Declined: " + reason
    }
}
```

### 3단계: Vox Axis 데스크톱 워크벤치 실행

오케스트레이터 데몬을 시작하고 [Vox Axis 데스크톱 워크벤치](../how-to/how-to-axis-workbench.md)(`vox-gui`)를 열어 실시간 MCP 도구 호출, Loquela 위험/클러치 포스처 제어(`Alt+1..4`), 비모달 다중 포맷 문서 스튜디오(`Read | Split | Edit`) 및 3D `VRBS ROMA` 아키텍처 아틀라스를 확인하세요:

```bash
cargo run -p vox-gui
```

![Vox Axis의 메모리 지식 베이스 뷰 옆 오른쪽에 도킹된 비모달 Doc Studio](../assets/axis/doc-reader-arcane.webp)

### 4단계: 지식 베이스 쿼리, OpenWiki 및 심층 리서치 루프

프로젝트(또는 `vox repo init`을 통해 온보딩된 모든 브라운필드 Rust, TypeScript, Python 또는 Go 저장소)에서 Vox가 실행되면 3계층 Federated KB를 검색하거나, 5계층 자가 치유 OpenWiki를 생성하거나, 인용 감사를 거친 심층 종합을 실행할 수 있습니다:

```bash
vox kb status
vox ci wiki-sync --polyglot --status
vox research run "How do Vox durable workflows journal activity steps?" --lane fast --json
```

## 다음 단계

각 링크는 한 가지 작업을 담당합니다. 해당 작업은 그 페이지에 머물며 진행하세요.

- **[심층 연구, 사전 점검 및 Scientia 출판](tut-deep-research-and-scientia.mdx)** — 통계적 아키타입으로 조사를 구성하고, `+1 Wave Refinement`를 조정하며, `Index Now`와 격리의 범위를 지정하고, 7단계 `arXiv.org` 번들을 스테이징합니다.
- **[지식베이스, 자가 치유 OpenWiki 및 Doc Studio](tut-knowledgebase-and-openwiki.mdx)** — `vox_baseline` + `~/.vox/library/` + `docs/wiki/`를 통합 연동하고, 보호된 자동 펜스를 갖춘 5계층 OpenWiki 허브를 생성하며, Tier-1/Tier-2 자가 치유를 실행하고, 다중 형식 문서를 작성합니다.
- **[첫 번째 풀스택 앱](tut-first-app.md)** — 작업 목록 채우기: 뮤테이션, 컴포넌트, 라우트.
- **[인터랙티브 풀스택 워크스루](tut-fullstack-walkthrough.mdx)** — `.vox` 파일 하나와 이 파일이 생성하는 SQL, Axum, React를 비교합니다.
- **[VUV 뷰 호출을 사용한 UI](tut-ui-integration.md)** — `component` 트리, 반복, 타입이 지정된 스타일 kwargs를 구성합니다.
- **[Vox에서 React 컴포넌트 사용하기](use-a-react-component-from-vox.md)** — 기존 React 컴포넌트를 가져옵니다.
- **[Actors](tut-actor-basics.md)** — 지속성 Actor와 정체성.
- **[내구성 워크플로](tut-workflow-durability.md)** — 재생 가능한 액티비티, 타이머, 크래시 복구. 섹션 3의 짧은 워크플로는 해당 레슨이 아닙니다.
- **[Vox Axis 데스크톱 워크벤치](../how-to/how-to-axis-workbench.md)** — Loquela 포스처 컨트롤, `@kb` 핀, 비모달 Doc Dock 및 패널 레이아웃.
- **게시된 어댑터** — [Qwen3 0.6B](https://huggingface.co/vox-foundation/vox-mens-qwen3-0.6b), [1.7B](https://huggingface.co/vox-foundation/vox-mens-qwen3-1.7b), [4B](https://huggingface.co/vox-foundation/vox-mens-qwen3-4b) 및 [인덱스](https://huggingface.co/vox-foundation/vox-mens-index). `vox-ml-cli`가 `mens-hf-hub`와 함께 빌드된 경우 `vox mens hub download --repo vox-foundation/vox-mens-qwen3-4b --output-dir <dir>` 명령으로 카드를 가져옵니다. 8B 어댑터는 공개되지 않았습니다.
- **[언어 문법 레퍼런스](../reference/ref-syntax.md)** — 타입, 패턴 매칭 및 데코레이터.
