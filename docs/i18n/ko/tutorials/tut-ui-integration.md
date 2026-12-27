---
title: "튜토리얼: VUV view-call로 UI 구축하기"
description: "뷰 호출(VUV) 작성 구문을 사용해 Vox에서 현대적인 반응형 UI를 구축하는 방법을 알아보세요 — 함수 호출 + 후행 블록 자식 + 타입이 지정된 스타일 kwargs."
category: "Tutorials"
status: "current"
sort_order: 5
topic: "web-frontend"
domain: "gui"
authorship: "llm-assisted"
authorship_model: "claude-opus-4-6"
schema_type: "HowTo"
---
# 튜토리얼: VUV view-call로 UI 구축하기

<!-- kb:summary -->
Vox에서 `component` 선언 내부의 뷰 호출(VUV) 구문을 사용한 반응형 프론트엔드 작성을 소개합니다. 타입이 지정된 스타일 키워드 인자, 컴포넌트 합성, 후행 자식 블록 내부의 `.map(...)` 반복 및 조건문, `routes` 연결, `Id[T]` 행 식별 필드로 UI 이벤트를 `mutation` 핸들러에 직접 바인딩하는 방법, 그리고 `raw_class` 탈출구를 보여줍니다.
<!-- /kb:summary -->

> [!NOTE]
> 꺾쇠괄호 JSX(`<row>...</row>`)는 2026-Q2에 지원이 종료되었습니다. 모든 뷰는 VUV 뷰 호출 형식을 사용합니다. 전체 레퍼런스는 [`how-to-author-views.md`](../how-to/how-to-author-views.md)를 참조하세요.

## 1. `component` 선언

Vox UI 컴포넌트는 `component` 키워드로 선언됩니다. 본문에는 상태, 파생 값, 이펙트, 그리고 렌더링된 트리를 생성하는 `view:` 표현식이 포함됩니다.

```vox
component Profile(name: str, bio: str) {
    view: panel(pad=6, bg="white", shadow=true, radius="lg") {
        heading(level=2, size="xl", weight="bold") { name }
        text(color="gray.600") { bio }
    }
}
```

뷰는 단일 표현식입니다: 두 개의 자식을 가진 `panel` 뷰 호출입니다. 스타일은 일련의 타입이 지정된 명명된 인수입니다 — `pad=6`, `bg="white"`, `radius="lg"`. 컴파일러는 이를 Tailwind 클래스로 해석합니다.

## 2. 컴포넌트 조합하기

컴포넌트는 서로를 호출하여 조합됩니다. 대문자로 시작하고 이름 지정 인자만 있는 호출 대상은 자동으로 자체 닫힘으로 처리됩니다. 자식 요소를 넣으려면 후행 블록을 추가하세요.

```vox
component UserProfile() {
    view: column() {
        heading(level=1) { "User Profile" }
        Profile(name="Alice", bio="Developer")
    }
}

routes {
    "/profile" to UserProfile
}
```

## 3. 반복과 조건문

후행 블록은 `if`/`else`, `match`, `.map(...)` 표현식을 포함할 수 있습니다. 각각 뷰 형태의 값을 생성해야 합니다.

```vox
component UserList(users: list[str]) {
    view: list() {
        users.map(fn(user) {
            list_item(pad_y=2) { user }
        })
    }
}
```

조건부 렌더링:

```vox
component MaybeBanner(show: bool) {
    view: column() {
        if show {
            panel(bg="amber.100", pad=3) {
                text() { "Heads up!" }
            }
        } else {
            text() { "" }
        }
    }
}
```

## 4. 백엔드 로직에 바인딩

UI 이벤트 핸들러는 수동으로 작성한 fetch 래퍼 없이 `mutation` 또는 `server` 함수를 직접 호출합니다. snake_case 이벤트 키워드 인수(`on_click`, `on_change`, `on_submit`)를 사용하세요. 컴파일러가 코드 생성 시 이를 대상 프레임워크의 이벤트 문법에 맞게 이름을 변경합니다.

```vox
table Task {
    task_id: Id[Task]
    title:   str
    done:    bool
}

mutation complete_task(task_id: Id[Task]) to Result[str] {
    db.Task.delete(task_id)?
    return Ok("completed")
}

component TaskRow(t: Task) {
    view: row(items="center", gap=2) {
        input(
            attr_type="checkbox",
            checked=t.done,
            on_change={fn(_v) complete_task(t.task_id)}
        )
        text() { t.title }
    }
}
```

`table`은 항상 자체 대리 `_id` 기본 키를 추가하며, 이는 Vox 소스로 노출되지 않습니다
필드 접근(`t._id`는 타입 검사를 통과하지 못합니다). 행의 ...를 참조하는 모든 컴포넌트
식별자, 예를 들어 위의 삭제 핸들러처럼, 명시적인 `Id[Task]` 필드를 선언하며 문자 그대로
이름이 `id`인 (자동 추가되는 `_id`와 충돌하여 컴파일러
`crates/vox-compiler/src/typeck/ast_decl_lints.rs`의 경고).

`attr_type`의 `attr_` 접두사는 파싱 시점에 제거되어 출력되는 HTML 속성이 `type="checkbox"`가 됩니다 — `type`이 Vox 키워드이기 때문에 필요합니다.

## 5. 라우팅

`routes { }` 블록에서 URL을 최상위 컴포넌트에 매핑하세요:

```vox
component NewsletterForm() {
    view: text() { "Subscribe" }
}

routes {
    "/" to NewsletterForm
    "/profile" to UserProfile
}
```

## 6. 타입이 지정된 스타일 kwargs

`.vox` 소스에는 Tailwind 클래스 문자열을 작성하지 않습니다. 스타일은 일련의 명명된 인자로 구성됩니다. 자주 쓰이는 인자:

| 키워드 인자 | 효과 |
|---|---|
| `pad`, `pad_x`, `pad_y` | 패딩 |
| `bg`, `color` | 배경, 텍스트 색상 (`zinc.400`은 `zinc-400`으로 자동 대시 변환) |
| `radius` | 모서리 반경 (`xl`, `2xl`, `full`) |
| `border`, `border_color` | 테두리 + 색상 |
| `gap` | 플렉스 간격 |
| `flex`, `shrink` | flex-1, shrink-0 |
| `case` | `upper`, `lower`, `normal` |
| `weight` | `normal`, `medium`, `semibold`, `bold` |

동적 값(`if` 표현식)은 직접 작동합니다:

```vox
fn submit() {
    print("submitted")
}

component SubmitButton(is_primary: bool) {
    view: button(
        bg=if is_primary { "amber.700" } else { "zinc.800" },
        color=if is_primary { "white" } else { "zinc.300" },
        on_click={submit()}
    ) { "Send" }
}
```

이스케이프가 필요한 경우 `raw_class="…"`를 사용해 Tailwind 유틸리티를 그대로 삽입하세요. 최소한으로 사용하세요 — `raw_class` 내용은 컴파일러에 보이지 않습니다.

## 7. 웹 또는 데스크톱용 빌드

`vox build`를 실행하여 React 19 + Axum 또는 Svelte 5 룬 + Tauri 2 데스크톱 IPC를 생성하세요(먼저 35개의 VUV v2 WebIR 검사를 모두 실행):

```bash
# Default React 19 + Axum full-stack build:
vox build app.vox -o dist/web

# Svelte 5 runes + Tauri 2 native desktop build:
vox build app.vox --target svelte-ts --backend rust-tauri -o dist/desktop
```

`@uses(...)` Tauri 2 권한(capability) ACL 프로젝션, `@live` `Stream[T]` `Channel<T>` 바인딩, 30개 프리미티브 VUV v2 레퍼런스는 [Vox 뷰 작성 방법](../how-to/how-to-author-views.md#capability-scoped-desktop-ipc--svelte-5-runes-projection-v114) 및 [`examples/golden/svelte_tauri_workbench/workbench.vox`](../../../examples/golden/svelte_tauri_workbench/workbench.vox)를 참조하세요.

---

**다음 단계**:
- [Vox 뷰 작성 방법 (VUV v2 전체 레퍼런스 및 `vox import-ui`)](../how-to/how-to-author-views.md)
- [Vox Axis 데스크톱 워크벤치, `oMLX` 및 실시간 CV 자가 복구 사용하기](../how-to/how-to-axis-workbench.md)
- [macOS Metal 및 Apple Silicon `oMLX`에서 MENS 학습하기](../how-to/how-to-train-mens-macos-metal.md)
- [VUV v2 컴파일 타임 GUI 보장 SSOT](../architecture/vuv-v2-compile-time-gui-guarantees-ssot-2026.md)
- [채팅 내 자동 CV 플라이휠 라우팅 SSOT](../architecture/chat-auto-cv-flywheel-routing-ssot-2026.md)
- [동적 GUI 자동 투어 및 `BLAKE3` CV 파이프라인](../architecture/voxlang-dynamic-gui-autotour-cv-pipeline-2026.md)
- [첫 번째 앱](tut-first-app.md): 이러한 UI 패턴을 협업 작업 목록에 적용합니다.
- [지식 베이스 관리 및 자가 치유 OpenWiki](tut-knowledgebase-and-openwiki.mdx): `openwiki:auto` 펜스 내에서 UI 표면 문서를 동기화된 상태로 유지합니다.
