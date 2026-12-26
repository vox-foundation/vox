---
title: "생태계 및 도구"
description: "vox CLI 컴파일러, 번들러, 패키지 관리자, 테스트 러너 및 LSP 도구 워크플로 개요."
category: "How-To Guides"
training_eligible: true

schema_type: "HowTo"
---
# 생태계 및 도구

> **참고:** 이 페이지는 **의도된** 개발자 경험을 설명합니다. **`crates/vox-cli`** 바이너리는 현재 명령의 **일부**만 구현하고 있습니다(`build`, `check`, `test`, `run`, `bundle`; `fmt` / `install`은 연결되기 전까지 실패; `lsp`). 현재 공식 플래그: **[`ref-cli.md`](../reference/cli.md)**.

Vox는 완전한 개발 툴체인을 기본 제공합니다: 컴파일러, 번들러, 테스트 러너, 포매터, 패키지 관리자, 언어 서버 — 이 모든 것이 기본 진입점인 **`vox`** CLI로 통합됩니다.

---

## CLI 명령어

### `vox build`

`.vox` 파일을 Rust 및 TypeScript로 컴파일:

```bash
# Basic build
vox build app.vox -o dist
```

감시 모드와 기타 플래그는 추후 추가될 수 있습니다. 바이너리가 **현재** 제공하는 항목은 `vox build --help` 및 [`ref-cli.md`](../reference/cli.md)에서 확인하세요.

**일반적인 출력 레이아웃 (최소 CLI)** — 파일 이름은 프로그램에 따라 다르며, Rust 코드는 `target/generated/` 아래에 생성됩니다:
```text
dist/
├── backend/      # Generated Rust (Axum server)
│   ├── src/
│   │   └── main.rs
│   └── Cargo.toml
└── frontend/     # Generated TypeScript (React)
    ├── src/
    │   └── App.tsx
    └── package.json
```

### `vox bundle`

프론트엔드 + 백엔드 + SQLite를 포함한 단일 정적 링크 바이너리 배포:

```bash
# Release build targeting Linux
vox bundle app.vox --release --target x86_64-unknown-linux-musl

# Debug build (default)
vox bundle app.vox
```

### `vox test`

`@test` 데코레이터가 적용된 함수 실행:

```bash
vox test tests.vox
```

이는 테스트 함수를 Rust `#[test]` 블록으로 컴파일하고 `cargo test`로 실행합니다.

### `vox fmt`

**현재 최소 바이너리:** `vox-fmt`가 현재 AST와 일치할 때까지 `vox fmt`는 **오류와 함께 종료됩니다**. 포매팅 작업은 `vox-fmt` 크레이트에 있습니다.

```bash
vox fmt app.vox
```

[`ref-cli.md`](../reference/cli.md)를 참조하세요.

### `vox lsp`

Language Server Protocol 서버 실행:

```bash
vox lsp
```

자세한 내용은 아래의 [언어 서버](#language-server-lsp)를 참조하세요.

### 패키지 관리 (`vox add` / `vox sync` / `vox pm`)

**`vox install`이 제거되었습니다** (CLI 하위 명령 없음). [`reference/cli.md`](../reference/cli.md)에 따라 **`vox add`**, **`vox lock`**, **`vox sync`**, **`vox pm`**을 사용하세요. 전체 매핑은 [`pm-migration-2026.md`](../reference/pm-migration-2026.md)를 참조하세요.

### `vox vendor`

오프라인 트리: **`vox pm vendor`**를 사용하세요. 먼저 **`vox sync`**로 `.vox_modules/dl/`을 채우세요.

---

## 언어 서버 (LSP)

`vox-lsp` 크레이트는 [Language Server Protocol](https://microsoft.github.io/language-server-protocol/)을 통해 IDE 지원을 제공합니다.

### 현재 기능

| 기능 | 상태 |
|---------|--------|
| 구문 오류 진단 | ✅ 구현됨 |
| 타입 오류 진단 | ✅ 구현됨 |
| 정의로 이동 | 🔜 예정됨 |
| 자동 완성 | 🔜 계획됨 |
| 호버 정보 | 🔜 계획됨 |

### 설정

1. LSP 서버 빌드:
   ```bash
   cargo build --release -p vox-lsp
   ```

2. 편집기 구성:

**VS Code** (`vox-vscode` 확장 또는 수동 구성):
   ```json
   "vox.lsp.serverPath": "/path/to/target/release/vox-lsp"
   ```

LSP 서버는 전체 컴파일러 파이프라인을 통합하며, 파일을 저장하면 렉서, 파서, 타입 체커를 다시 실행하여 실시간 진단을 제공합니다.

---

## 패키지 관리자 (`vox-package`)

Vox 패키지 관리자는 libSQL/Turso를 기반으로 하는 **콘텐츠 주소 지정 저장소(CAS)**를 사용합니다.

### 작동 방식

```text
store(data) → SHA3-256 hash
get(hash)   → data
```

모든 아티팩트는 콘텐츠 해시를 기준으로 저장됩니다:
- **결정론적** — 동일한 콘텐츠는 항상 동일한 해시를 생성합니다
- **중복 제거** — 동일한 아티팩트가 저장된 단일 사본을 공유
- **무결성** — 언제든지 해시와 대조하여 콘텐츠를 검증할 수 있습니다

### 데이터베이스 백엔드

| 모드 | 사용 사례 |
|------|----------|
| 원격 (Turso) | 프로덕션 — 클라우드 호스팅 데이터베이스 |
| 로컬 SQLite | 개발 — 로컬 파일 저장소 |
| 인메모리 | 테스트 — 임시 데이터베이스 |
| 임베디드 복제본 | 하이브리드 — 클라우드 동기화를 지원하는 로컬 캐시 |

### 시맨틱 코드 검색

패키지 관리자에는 AST 노드에서 식별자 이름을 제거하고 바인딩된 변수를 위치 인덱스로 대체하는 **de Bruijn 인덱싱** 정규화기가 포함되어 있습니다. 이를 통해 명명 차이와 관계없이 의미론적으로 동일한 코드를 탐지할 수 있습니다.

```text
bind_name(namespace, name, hash)    # Map a name to content
lookup_name(namespace, name) → hash # Resolve a name to content
search_code_snippets(query, limit)  # Vector-similarity search
```

### 에이전트 메모리

저장소는 AI 기반 기능을 위한 에이전트 메모리도 관리합니다:

```text
recall_async(agent, type, limit, min_importance)  # Query with relevance filtering
```

---

## 설치

표준 페이지: [Vox 설치](../reference/installation.md).

### 소스에서 (현재 사용 가능)

사전 요구 사항: Rust **1.98.1** (`rust-toolchain.toml`), Node.js >= 18, C 컴파일러 (gcc/clang/MSVC).

```bash
cargo install --locked --path crates/vox-cli
```

### 예정: voxup

rustup 스타일의 한 줄 명령어는 **게시되지 않았습니다**. [Vox 설치](../reference/installation.md)에서 해당 채널이 작동하는 것으로 표시할 때까지 `https://voxlang.org/voxup`을 셸로 파이프하지 마세요. 체크아웃에서 스크립트는 **인수를 받지 않습니다**:

```bash
sh scripts/install.sh        # Linux / macOS
.\scripts\install.ps1        # Windows (PowerShell)
```

> **참고:** `vox bundle` 및 `vox run`(프론트엔드 스캐폴딩)에는 런타임에 Node.js와 npm이 필요합니다. 선택적 API 키를 설정하려면 `.env.example`을 `.env`로 복사하세요.

---

## 개발

### 빌드

```bash
cargo build --workspace
```

### 테스트

```bash
cargo test --workspace
```

### 린팅

```bash
cargo fmt --all -- --check    # Format check
cargo clippy --workspace      # Lint check
```

---

## 다음 단계

- [언어 가이드](../reference/ref-syntax.md) — 전체 문법 및 기능 참조
- [컴파일러 아키텍처](../explanation/expl-architecture.md) — 파이프라인 내부 구조
- [Actor 및 워크플로](../explanation/expl-actors-workflows.md) — 동시성 및 내구성 있는 실행
- [예제](examples-corpus.md) — 주석이 달린 예제 프로그램

