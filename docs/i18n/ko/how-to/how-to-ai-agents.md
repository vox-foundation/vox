---
title: "방법: AI 에이전트 및 MCP 도구 구축하기"
description: "Vox 로직을 AI 어시스턴트용 재사용 가능한 도구로 확장하고, 에이전트를 Vox의 연합 지식 베이스에 연결하며, MCP 기능을 정의하세요."
category: "How-To Guides"
status: "current"
topic: "mcp-tools"
domain: "orchestration"
authorship: "llm-assisted"
authorship_model: "claude-opus-4-6"
schema_type: "HowTo"
keywords: ["MCP tools Vox", "AI agents tutorial", "Model Context Protocol programming", "build AI agents Rust"]
---

# 방법: AI 에이전트 및 MCP 도구 구축하기

<!-- kb:summary -->
개발자가 `tool` 키워드를 사용하여 타입이 지정된 Vox 함수를 Model Context Protocol (MCP) 도구로 노출하고, `@require` 가드레일로 에이전트 오케스트레이션을 구성하며, HTTP/MCP를 통해 엔드포인트를 검증하고, 에이전트를 Vox의 3계층 연합 지식 베이스(`vox_kb_search`, `vox_kb_cite`, `vox_repo_query_text`) 및 자가 치유 OpenWiki 파이프라인에 연결하도록 안내합니다.
<!-- /kb:summary -->

Vox는 AI 네이티브 언어로, 글루 코드 없이 상위 수준의 비즈니스 로직과 Model Context Protocol(MCP) 사이의 간극을 메워 줍니다. 어떤 Vox 함수든 키워드 하나로 MCP 도구가 될 수 있습니다.

## 1. MCP 도구 만들기

`tool` 키워드를 사용하여 모든 Vox 함수를 MCP 도구로 내보낼 수 있습니다.

```vox
tool "Calculate the sum of two integers" sum(a: int, b: int) to int {
    return a + b
}
```

### 다른 접근 방식과의 비교:
- **타입 안전성**: 함수가 `Result[T, E]`를 반환하면 Vox가 MCP 오류 응답 매핑을 대신 처리합니다.
- **설정 불필요**: 관리할 매니페스트가 없습니다. `tool` 선언이 곧 매니페스트입니다.
- **자동 탐색**: 개발 중 `vox-orchestrator`가 도구를 자동으로 탐색합니다.

---

## 2. 에이전트 역할 정의

> [!NOTE]
> `agent` 선언은 툼스톤(tombstoned) 처리되었습니다 — 활성 문법에 포함되어 있지 않습니다. 대신 에이전트 동작은 일반 함수로 정의하고, MCP 탐색을 위해 `tool`/`resource` 선언을 통해 기능을 노출하세요.

```vox
fn assistant_greet(name: str) to str {
    return "Hello " + name + ", how can I assist you today?"
}
```

### 에이전트 동작 조합하기
전용 에이전트 구문이 없으므로, 에이전트와 유사한 함수 간의 "핸드오프"는 `vox-orchestrator`가 오케스트레이션하는 일반 함수 호출 또는 MCP 도구 호출일 뿐입니다.

---

## 3. 도구 탐색 및 실행

로컬 AI 어시스턴트(예: Claude Desktop 또는 Cursor)에 도구를 노출하려면:

1. **MCP 서버 실행**:
   ```bash
   vox run src/main.vox
   ```
2. **로그 관찰**: 오케스트레이터는 등록된 모든 도구와 리소스를 나열합니다.
3. **연결**: 생성된 엔드포인트를 `claude_desktop_config.json`에 추가하세요.

---

## 4. 도구 테스트

도구가 작동하는지 절대 추측하지 마세요. `vox ci mcp-vox-surface-parity`를 사용하여 생성된 서버와 대조해 도구 등록 및 표면 패리티를 검증하세요.

```bash
# Test the 'search_docs' endpoint manually using standard tools
curl -X POST http://localhost:8080/api/tools/search_docs -d '{"query": "actors"}'
```

---

## 5. 보안 및 경계

기본적으로 `tool`은 컴파일된 Vox 바이너리와 동일한 권한을 가집니다. 런타임 가드레일을 추가하려면 `@require` 데코레이터를 사용하세요:

```vox
table User {
    name: str
}

tool "Delete user data"
@require(auth.is_admin(caller))
delete_data(id: Id[User]) to Result[str] {
    db.User.delete(id)
    return Ok("deleted")
}
```

사전 조건이 충족되지 않으면 MCP 도구는 구체적인 위반 사유와 함께 모델에 "Tool execution failed" 오류를 반환하여 LLM이 승인되지 않은 작업을 시도하지 못하도록 방지합니다.

---

## 6. Vox의 연합 지식 베이스 및 OpenWiki 기반 에이전트 그라운딩

연결된 MCP 클라이언트는 Vox의 내장 검색 및 저장소 인텔리전스 도구(`vox_kb_search`, `vox_kb_cite`, `vox_kb_get`, `vox_repo_query_text`, `vox_repo_status`)에 자동으로 접근할 수 있게 되어, 에이전트가 코드를 작성하기 전에 저장소의 문서 루트(Vox의 `docs/src/`)와 `~/.vox/library/` 전반에서 줄 앵커 기반 `#Lstart-Lend` 인용을 가져올 수 있습니다.

실습 단계별 가이드를 참조하세요:
- [튜토리얼: 지식베이스, 자가 치유 OpenWiki 및 Doc Studio 관리](../tutorials/tut-knowledgebase-and-openwiki.mdx)
- [튜토리얼: 심층 리서치, 지식 사전 점검 및 Scientia 출판](../tutorials/tut-deep-research-and-scientia.mdx)

---

**관련 참조**:
- [MCP 프로토콜 SSOT](../reference/secrets-ssot.md)
- [에이전틱 루프 청사진](../explanation/why-vox-for-ai.md)
- [CLI 레퍼런스: vox mcp](../reference/cli.md)


