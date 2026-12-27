---
title: "문제 해결 FAQ"
description: "Vox CLI, MCP, LSP, 대시보드 및 기여자 환경 문제에 대한 운영 트러블슈팅."
category: "How-To Guides"
status: "current"
training_eligible: true

schema_type: "HowTo"
---

# 문제 해결 FAQ — Vox ↔ AI 에이전트 통합

이 페이지는 운영 수정 사항을 위한 페이지입니다.

제품이나 아키텍처에 대한 답변이 필요하다면 기본 [Vox FAQ](../explanation/faq.md)를 이용하세요.

## 자주 발생하는 문제 및 해결 방법

---

### `vox-orchestrator-mcp` 연결 시간 초과
**원인**: `vox-orchestrator-mcp` 바이너리가 없거나 예상 경로에 없습니다. AI 에이전트는 `vox-agent.json`에서 바이너리 경로를 읽습니다.

**해결 방법**:
```bash
# Build the binary
cargo build -p vox-mcp

# Check it exists
ls target/debug/vox-mcp*

# Re-run doctor
vox doctor
```

릴리스 빌드를 사용하는 경우 `vox-agent.json`이 `target/release/vox-mcp`를 가리키는지 확인하세요.

---

### `vox-lsp`가 시작되지 않거나 LSP가 충돌하는 경우
**원인**: LSP 바이너리가 빌드되지 않았거나, 유효하지 않은 프로젝트에서 시작 시 패닉이 발생합니다.

**해결 방법**:
```bash
# Build the LSP binary
cargo build -p vox-lsp

# Run it manually to see errors
target/debug/vox-lsp --stdio 2>&1 | head -20
```

`target/debug/vox-lsp.stderr.log` 파일이 있으면 확인하세요.

---

### `vox gui` 포트 충돌
**원인**: 포트 `8080`(기본값)이 이미 사용 중입니다.

**해결 방법**:
```bash
# Check what's using the port
netstat -ano | findstr :8080

# Kill the process by PID (Windows)
taskkill /PID <PID> /F

# Or launch on a different port
VOX_GUI_PORT=8090 vox gui
```

---

### 셸 자동 완성이 작동하지 않음
**해결 방법**: 사용 중인 셸의 자동 완성을 생성하고 source하세요:

```bash
# Bash
vox completions bash > ~/.local/share/bash-completion/completions/vox

# Zsh
vox completions zsh > ~/.zfunc/_vox

# PowerShell
vox completions powershell >> $PROFILE
```

---

### `vox_map_agent_session` 실패
**원인**: 세션 ID가 이미 매핑되어 있거나 에이전트가 존재하지 않습니다.

**해결 방법**: 오케스트레이터 런타임에서 현재 세션-에이전트 매핑을 확인하거나 MCP 서버를 다시 시작하세요: `vox mcp`.

---

### 업데이트 후 워크스페이스 컴파일 오류
**원인**: Vox AST 또는 HIR 구조체에 새 필수 필드(예: `filter_fields`)가 추가되었습니다.

**해결 방법**: `cargo check --workspace`를 실행하고 구체적인 `E0063` 필드 누락 오류를 확인하세요. 이는 Vox 타입 시스템의 구조적 변경 사항이므로 생성 위치에 새 필드를 추가해야 합니다.

---

### 잘못된 파일로 범위가 지정된 에이전트
**원인**: `.vox/agents/<agent>.md`의 `scope:` 줄이 편집된 파일의 경로와 일치하지 않습니다.

**수정**: `.vox/agents/<agent>.md`에서 에이전트의 `scope:` 필드를 업데이트하세요.

---

### GUI에 에이전트가 표시되지 않음
**원인**: 오케스트레이터에 활성 에이전트가 없습니다. 에이전트는 작업이 제출될 때만 생성됩니다.

**해결 방법**: AI 세션을 통해 작업을 제출하여 에이전트를 생성한 다음 GUI를 다시 로드하세요.
---

## 컴파일러 진단 및 오류 코드

Vox 컴파일러는 사용자(및 AI 에이전트)가 코드를 빠르게 수정할 수 있도록 구조화된 진단 코드를 제공합니다.

### `E0001`: 인수 개수 불일치
**메시지**: `Argument count mismatch: expected X arguments, found Y`
**원인**: 잘못된 개수의 매개변수로 함수를 호출했습니다.
**수정**: 함수 시그니처에 맞추세요. 선택적 인수가 필요하면 `Option[T]`를 사용하세요.

### `E0002`: 튜플 크기 불일치
**메시지**: `Tuple size mismatch: expected X, found Y`
**원인**: 길이가 다른 튜플을 구조 분해하거나 할당하려고 했습니다.

### `E0003`: 함수 인자 수 불일치
**메시지**: `Function arity mismatch: expected X, found Y`
**원인**: 고차 함수 전달 중 콜백 시그니처가 예상 매개변수 개수와 일치하지 않을 때 발생합니다.

### `E0063`: 레코드 필드 누락
**메시지**: `Missing record fields: [field_name]`
**원인**: 필수 non-Option 필드를 모두 제공하지 않고 구조체 또는 테이블을 인스턴스화했습니다.
**수정**: 누락된 필드를 제공하거나 `Option[T]`를 사용하도록 타입 정의를 업데이트하세요.

### `E0101`: 불변 할당
**메시지**: `Cannot assign to immutable variable X`
**원인**: `mut`로 선언되지 않은 변수를 변경하려고 시도했습니다.
**수정**: `let x = ...`을(를) `let mut x = ...`(으)로 변경하세요.

### `E0404`: 모듈 검색 실패
**메시지**: `Failed to resolve module X`
**원인**: 가져온 파일 또는 크레이트가 검색 경로에 없습니다.
**해결 방법**: `import` 경로를 점검하고 해당 의존성이 프로젝트에 있거나 `vox.lock`에 나열되어 있는지 확인하세요.

---

## 추가 작업
- [Vox FAQ](../explanation/faq.md) — 아키텍처 및 개념 Q&A.
- [`vox doctor`](../reference/cli.md#vox-doctor) — 환경 검증을 자동화합니다.
- [기여자 허브](../contributors/contributor-hub.md) — 컴파일러 버그를 발견한 경우.


