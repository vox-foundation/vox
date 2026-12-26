---
title: "Vox 뷰(VUV) 작성 방법"
description: "뷰 호출(VUV) 작성 구문을 사용하여 Vox에서 UI를 작성하는 실용 가이드입니다. 프리미티브, 타입이 지정된 스타일 kwargs, 조건문, 컴포넌트, 이스케이프 해치를 다룹니다."
category: "How-To Guides"
status: "current"
training_eligible: true
training_rationale: "Canonical authoring guide for VUV — what MENS should learn to emit."
---

# Vox 뷰(VUV) 작성 방법

Vox UI는 **일반 함수 호출**로 구성됩니다. JSX, 클래스 문자열, 별도의 스타일링 DSL이 없습니다 — 뷰의 모든 부분은 타입이 지정된 Vox 표현식입니다.

이 가이드는 설계 근거인 [`gui-authoring-syntax-2026.md`](../architecture/gui-authoring-syntax-2026.md)의 실용적인 보완 문서입니다.

## 세 가지 규칙

1. **뷰는 표현식입니다.** 함수 호출로 구성됩니다. `component` 내부에서도, 최상위 `let`에서도, 함수에서 반환할 때도 동일한 문법을 사용합니다.
2. **후행 `{ … }` 블록은 호출의 자식입니다.** 블록 안의 문 위치에 있는 각 표현식은 하나의 자식입니다.
3. **스타일은 타입이 지정된 명명된 인수**이며, 클래스 문자열이 아닙니다. 컴파일러가 Tailwind/CSS를 출력합니다.

## 첫 번째 뷰

```vox
component Greeting(name: str) {
    view: column(pad=4, gap=2) {
        text(size="lg", weight="bold") { "Hello, " }
        text() { name }
    }
}
```

현재 상황:

- `column(pad=4, gap=2)`는 프리미티브입니다. `<div class="flex flex-col p-4 gap-2">`로 변환됩니다.
- `{ … }` 블록 안의 자식 요소: `text` 요소 두 개.
- `text(size="lg", weight="bold")`는 출력되는 클래스 목록에 `text-lg font-bold`를 추가합니다.
- `name` (단독 식별자)은 하나의 자식 — 매개변수의 런타임 값입니다.

## 자체 닫힘 형식

자식이 없는 뷰 호출에는 빈 블록이 필요하지 않습니다. 세 가지 트리거 형식은 모두 자체 닫힘 요소에 대한 신택틱 슈거입니다:

```vox
component SelfClosingCard() {
    view: panel(w=2, h=2, bg="zinc.600")
}

fn my_func() to str {
    return "ok"
}

fn wrap_some(x: str) to Option[str] {
    return Some(x)                       // capitalized + positional arg — enum constructor (regular call)
}

component CallFormsDemo() {
    state enabled: bool = false
    let _ = my_func()                    // bare lowercase, no args — regular function call
    view: column() {
        SelfClosingCard()                // capitalized — always a view-call
        panel(w=2, h=2, bg="zinc.600")   // recognized primitive — always a view-call
        input(attr_type="checkbox", bind=enabled) // lowercase + named-only args — view-call
    }
}
```

## 원시 집합

이들은 로워링 계층에서 UI 프리미티브로 인식됩니다. 고정된 HTML 태그와 기본 Tailwind 클래스 목록을 출력한 다음, 타입이 지정된 kwargs를 받습니다.

| 기본 요소 | HTML | 참고 |
|---|---|---|
| `stack`, `column` | `<div>` | flex, flex-col |
| `row` | `<div>` | flex, flex-row |
| `wrap` | `<div>` | flex, flex-wrap |
| `text` | `<p>` | `size`, `weight` 허용 |
| `heading` | `<h1>`–`<h6>` | `level` (1–6), `size`, `weight` 허용 |
| `link` | `<a>` | 호버 시 밑줄 스타일링 |
| `image` | `<img>` | `src` 및 `alt`는 HTML 속성으로 그대로 전달됨 |
| `button` | `<button>` | `variant: "default"|"outline"|"ghost"|"destructive"`, `size: "sm"|"lg"|"icon"` 허용 |
| `panel`, `card` | `<div>` | 토큰 쌍에 대해 `surface` 허용 |
| `list`, `list_item` | `<ul>` / `<li>` | |
| `route_outlet` | `<div>` | |
| `overlay`, `toast`, `drawer`, `modal` | `<div>` | `position`, `z` 허용 |

프리미티브 집합에 없는 항목(`input`, `select`, `textarea` 같은 원시 HTML 요소)의 경우 소문자 + named-args 규칙이 적용되어 태그가 그대로 통과합니다.

## 범용 스타일 kwargs

모든 프리미티브는 이러한 kwargs를 받습니다. 값은 타입이 지정된 테이블을 통해 Tailwind 클래스로 해석되며, 동일한 축에서 프리미티브 기본값과 충돌하는 항목은 자동으로 억제됩니다.

| 키워드 인수 | Tailwind |
|---|---|
| `pad`, `pad_x`, `pad_y`, `pad_t`, `pad_b`, `pad_l`, `pad_r` | `p-N`, `px-N`, … |
| `mb`, `mt`, `ml`, `mr`, `mx`, `my` | `mb-N`, … |
| `w`, `h`, `min_w`, `min_h`, `max_w`, `max_h` | `w-N`, `max-w-N`, … |
| `bg`, `color` | `bg-…`, `text-…` (`zinc.400` 같은 토큰 형태의 값은 `zinc-400`으로 자동 대시 변환됨) |
| `border`, `border_x`/`y`/`t`/`b`/`l`/`r`, `border_color` | `border`, `border-x-N`, `border-{color}` |
| `radius`, `radius_t`/`b`/`l`/`r`/`tl`/`tr`/`bl`/`br` | `rounded`, `rounded-tl-N`, … |
| `overflow`, `overflow_x`, `overflow_y` | `overflow-…` |
| `flex`, `shrink`, `grow` | `flex-1`, `shrink-0`, … |
| `justify`, `items`, `gap`, `gap_x`, `gap_y` | `justify-X`, `items-X`, `gap-N` |
| `tracking`, `leading`, `case`, `italic`, `font_family` | `tracking-X`, `leading-X`, `uppercase`/`lowercase`, `italic`/`not-italic`, `font-mono`/`sans`/`serif` |
| `position`, `inset`, `top`, `bottom`, `left`, `right` | `absolute`/`relative`/`fixed`, `top-N`, … |
| `shadow`, `opacity` | `shadow`, `shadow-md`, `opacity-50` |
| `raw_class` | (이스케이프 해치 — 값이 그대로 전달됨) |

## 동적 값

스타일 kwargs는 `if`/`else` 표현식을 받을 수 있습니다. 컴파일러는 이를 `className` 내부의 런타임 삼항 표현식으로 변환합니다:

```vox
component Bubble(role: str) {
    view: panel(
        bg=if role is "user" { "amber.700/20" } else { "zinc.800" },
        radius_br=if role is "user" { "sm" } else { "2xl" }
    ) {
        text() { role }
    }
}
```

실질적으로 다음으로 로우어링됨:

```text
<div className={[
    (role === "user" ? "bg-amber-700/20" : "bg-zinc-800"),
    (role === "user" ? "rounded-br-sm" : "rounded-br-2xl"),
    /* primitive base classes */
].filter(Boolean).join(" ")}>
    <p>{role}</p>
</div>
```

타입이 지정된 kwarg에 사용된 다른 표현식 형태(함수 호출, 복잡한 계산)는 패스스루로 폴백됩니다 — 값이 리터럴 또는 `if`/`else`가 되도록 소스를 수정하세요.

## 이벤트 핸들러

이벤트 kwargs는 snake_case를 사용합니다. 컴파일러는 emit 시 React 스타일의 camelCase로 이름을 변경합니다:

```vox
component CounterEvents() {
    state count: int = 0
    state draft: str = ""
    view: column(gap=2) {
        button(on_click={count = count + 1}) { "Increment" }
        input(attr_type="text", bind=draft)
    }
}
```

지원되는 이벤트: `on_click`, `on_change`, `on_input`, `on_submit`, `on_keydown`, `on_keyup`, `on_mouseenter`, `on_mouseleave`. [`crates/vox-codegen-ts/src/hir_emit/compat.rs`](../../../crates/vox-codegen-ts/src/hir_emit/compat.rs)에서 더 추가하세요.

## 예약어 속성 이름

Vox 키워드(`type`, `for`, …)와 이름이 충돌하는 HTML 속성은 `attr_` 접두사를 사용합니다:

```vox
component KeywordAttrs() {
    state done: bool = false
    view: row(gap=2) {
        input(attr_type="checkbox", bind=done)
        label(attr_for="email") { "Email" }
    }
}
```

파서는 `attr_`를 제거하므로 출력되는 HTML에서는 접두사가 없는 속성 이름이 사용됩니다.

## 하위 항목

후행 블록 내부의 각 구문 위치 표현식은 하나의 자식입니다. 표현식은 다음과 같을 수 있습니다:

- **문자열 리터럴** — `"Hello"`.
- **단순 식별자 / 필드 접근** — `name`, `t.title`.
- **다른 뷰 호출** — 중첩됨.
- **뷰를 반환하는 `if`/`else` 표현식** — 분기는 뷰 형태여야 합니다.
- **뷰를 반환하는 `match` 표현식** — 각 분기는 뷰입니다.
- **`tasks.map(fn(t) { … })`** — 리스트 컴프리헨션.

```vox
component Dashboard(user: str) {
    view: text() { user }
}

component LoginForm() {
    view: text() { "Sign in" }
}

component AuthGate(logged_in: bool, current_user: str) {
    view: column() {
        if logged_in {
            Dashboard(user=current_user)
        } else {
            LoginForm()
        }
    }
}
```

## React 컴포넌트 호출

대문자로 시작하는 호출 대상 + 명명된 인자만 있는 호출은 JSX 자체 닫힘 태그로 변환되는 문법적 설탕입니다. 기존 React 컴포넌트를 호출하려면 그냥 호출하면 됩니다:

```vox
import react { ComposerPanel, DataChart, ChatMessage } from "@acme/ui"

component ExternalReactDemo(msg: str) {
    view: column(gap=2) {
        ComposerPanel()
        DataChart(data=[1, 2, 3])
        ChatMessage(role="user", content=msg) {
            // children inside another view-call's block work too
            text() { "Reply" }
        }
    }
}
```

## 탈출구

타입이 지정된 kwargs로 필요한 내용을 다루지 못할 때:

- **`raw_class="…"`** — Tailwind 유틸리티를 있는 그대로 적용합니다. 꼭 필요한 경우에만 사용하세요. `raw_class` 안의 모든 내용은 컴파일러에 보이지 않습니다.
- **알 수 없는 kwargs** — 원시 HTML 속성으로 그대로 전달됩니다(kwarg-to-className 해석에서 아무것도 찾지 못한 후).

## 지원되지 않는 항목

- 꺾쇠괄호 JSX(`<row>...</row>`) — 폐지됨. 표현식 위치의 `<`는 파싱 오류입니다.
- 스타일링 기본 요소로서의 클래스 문자열 — 타입 지정 kwargs로 대체됨.
- view 호출의 위치 인자 — view 호출은 설계상 키워드 전용입니다.
- 이름이 Vox 키워드이고 `attr_` 접두사가 *없는* HTML 속성.

## 일반적인 패턴

### 조건부 렌더링

```vox
component ItemRow(item: str) {
    view: list_item() { item }
}

component ItemList(has_no_items: bool) {
    view: column() {
        if has_no_items {
            text(color="zinc.500") { "Nothing here yet." }
        } else {
            list() {
                ItemRow(item="First item")
            }
        }
    }
}
```

### 활성 탭 스타일링

```vox
component ActiveTabButton() {
    state active_tab: str = "speak"
    view: button(
        raw_class="tab-btn",
        bg=if active_tab is "speak" { "amber.700" } else { "transparent" },
        on_click={active_tab = "speak"}
    ) { "LOQUELA" }
}
```

### 표면 (전경/배경 쌍)

```vox
component SurfacePanel(mine: bool, content: str) {
    view: panel(surface=if mine { "chat.user" } else { "chat.assistant" }) {
        text() { content }
    }
}
```

`surface` kwarg는 토큰 레지스트리에서 등록된 전경/배경 쌍을 가져오며, VUV v2 검증기는 컴파일 시점에 4개의 테마 프로필(`arcane`, `glacier`, `slate`, `high-contrast`) 모두에서 WCAG 대비를 검사합니다.

## VUV v2 30개 프리미티브 어휘 및 컴파일 타임 보장 (`v11.0`)

핵심 레이아웃 프리미티브(`column`, `row`, `wrap`, `panel`, `card`, `button`, `text`, `heading`, `list`, `list_item`) 외에도, VUV v2는 React 19(`Target::TypeScript`), Svelte 5(`Target::SvelteTs`), React Native(`vox-rn-codegen`) 전반에 걸쳐 동일하게 강제되는 시맨틱 스튜디오, 크롬, 오버레이 및 데이터 시각화 프리미티브를 제공합니다:

- **작업 공간 및 크롬:** `app_shell`, `dock_shell`, `surface_header`, `bento_grid`, `bento_card`, `toolbar`, `scroll_col`, `terminal_well`, `empty_state`, `skeleton`
- **컨트롤 및 오버레이:** `switch`, `select`, `tabs`, `tab`, `dropdown_menu`, `tooltip`, `modal`, `drawer`, `toast`, `overlay`, `badge`, `icon`
- **텔레메트리 및 데이터 시각화:** `stat_kpi`, `rotary_knob`, `sparkline`, `area_chart` (`fill_parent=true` 반응형 크기 조정 필요)

모든 `.vox` UI 모듈은 `.tsx` 또는 `.svelte`를 생성하기 전에 5개의 블로킹 컴파일 타임 WebIR 패스를 실행합니다:
1. **4테마 팔레트 매트릭스 및 디지털 색조 게이트(`validate_palette`):** 원시 디지털 Tailwind 색조(`sky.*`, `violet.*`), `arcane`/`glacier`/`slate`/`high-contrast` 전반의 저대비 조합 및 `terminal_well` 외부의 ANSI 색상을 차단합니다.
2. **레이어 및 포털 규칙 (`validate_layer`, `validate_overlay`):** 중복된 오버레이 `z` 계층, 위치 충돌 및 임베디드 창 내부에 중첩된 `surface_header`를 거부합니다.
3. **내재적 박스 레이아웃 및 터치 타겟 (`validate_layout`):** `900×600` 데스크톱 또는 `375×812` 모바일(`safe_area="true"`)을 넘치는 줄바꿈되지 않는 행, `collapse_priority`가 없는 툴바, 그리고 `< 44px` 인터랙티브 터치 타겟을 거부합니다.
4. **제어 완전성 및 타입 지정 IPC (`validate_totality`):** 핸들러/바인딩이 없는 페이퍼 `button`/`input`/`switch` 요소, 비어 있는 `{}` 핸들러, 타입이 지정되지 않은 `invoke("...")` 문자열, 제한되지 않은 `skeleton` 플레이스홀더를 거부합니다.
5. **타이포그래피 및 기호학 (`validate_typography`):** 그림 이모지(`icon(name="...")` 사용), 원시 백틱/`[TODO]` 레이블, `> 2`개의 글꼴 패밀리, `11px` 미만 텍스트 및 베벨 처리되지 않은 `< 5px` 대화형 모서리를 거부합니다.

## 기능 범위 지정 데스크톱 IPC & Svelte 5 Runes 프로젝션 (`v11.4`)

단일 VUV v2 `.vox` 모듈은 **React 19 + Axum**(`vox build app.vox -o dist/web`) 또는 **Svelte 5 룬 + Tauri 2 네이티브 데스크톱 IPC**(`vox build app.vox --target=svelte-ts --backend=rust-tauri -o dist/desktop`) 중 하나로 컴파일됩니다. 서버/스토리지 헬퍼의 정적 `@uses(...)` 선언은 최소 권한 Tauri 2 `capabilities/default.json` ACL로 직접 투영되며(`vox-tauri-codegen`), `state`, `derived`, `@live` `Stream[T]` 쿼리 및 `mutation(invalidates: [...])`는 Svelte 5의 `$state`, `$derived`, `$props` 및 타입이 지정된 Tauri `Channel<T>` 바인딩으로 로어링됩니다(`vox-codegen-svelte`):

```vox
@uses(fs)
fn storage_ready() to bool {
    return true
}

query list_tasks(filter: str) to list[str] {
    let _ready = storage_ready()
    return ["Audit VUV v2 contrast", "Verify Tauri Channel stream"]
}

mutation(invalidates: [list_tasks]) create_task(title: str) to Result[str] {
    if title is "" {
        return Error("Task title required")
    }
    return Ok(title)
}

@live
query watch_events(channel_name: str) to Stream[str] {
    return ["stream:connected"]
}

component WorkbenchDeck(items: list[str]) {
    state draft_title: str = ""
    derived has_draft = draft_title isnt ""
    view: column(gap=3) {
        surface_header() {
            heading(level=2) { "Svelte 5 + Tauri 2 Workbench" }
        }
        card(pad=4, gap=2, radius="lg") {
            row(gap=2, items="center") {
                input(placeholder="New workbench task", bind=draft_title)
                button(on_click=@cancellable fn() {
                    let _ = create_task(draft_title)
                    draft_title = ""
                }) { "Create Task" }
            }
            for item in items key=item {
                row(gap=2) {
                    text() { item }
                    badge() { if has_draft { "Drafting" } else { "Queued" } }
                }
            }
        }
    }
}
```

## 타입이 지정된 `extern component` 브리지 & `vox import-ui`

기존 React 또는 Svelte 5 컴포넌트를 완전한 prop 타입 검사와 함께 연결하려면 `extern component`(한 줄 매개변수 시그니처, `any` 없음)를 사용하세요:

```vox
extern component RomanSurfaceHeader(domainTag: str, title: str, subtitle: str, waxSealBadge: str) = "../../components/ui/RomanSurfaceHeader"

component PolicyDeckHeader(domain_tag: str, title: str, subtitle: str, wax_seal: str, cli_command: str) {
    view: column(gap="2") {
        RomanSurfaceHeader(domainTag=domain_tag, title=title, subtitle=subtitle, waxSealBadge=wax_seal)
        terminal_well(aria_label="Policy audit CLI command") {
            text(size="xs") { cli_command }
        }
    }
}
```

외부 `.tsx`, `.svelte` 또는 `.html` 파일을 VUV v2 `.vox`로 변환하거나(`--check`는 VUV v2 오류 발생 시 손상된 파일을 작성하지 않고 깔끔하게 실패함), `.d.ts`/`.tsx`/`.svelte` 파일에서 엄격한 `extern component` 선언을 추출하려면:

```bash
vox import-ui path/to/Widget.tsx --out path/to/Widget.vox --check
vox import-types path/to/RomanSurfaceHeader.tsx --out path/to/header.vox
vox build app.vox --target=svelte-ts --backend=rust-tauri -o dist/workbench
```

## 더 읽어보기

- [튜토리얼: VUV 뷰 호출로 UI 구축하기](../tutorials/tut-ui-integration.md)
- [Vox Axis 데스크톱 워크벤치 및 Loquela 컨트롤 사용하기](how-to-axis-workbench.md)
- [macOS Metal 및 Apple Silicon oMLX에서 MENS 학습하기](how-to-train-mens-macos-metal.md)
- [VUV v2 컴파일 타임 GUI 보장 SSOT](../architecture/vuv-v2-compile-time-gui-guarantees-ssot-2026.md)
- [채팅 내 자동 CV 플라이휠 라우팅 SSOT](../architecture/chat-auto-cv-flywheel-routing-ssot-2026.md)
- [동적 GUI 자동 투어 & BLAKE3 CV 파이프라인](../architecture/voxlang-dynamic-gui-autotour-cv-pipeline-2026.md)
- [Svelte 5 + Tauri 2 풀스택 코드 생성 연구](../architecture/svelte5-tauri2-fullstack-codegen-research-2026.md)
- [GUI 작성 구문 2026 (설계 근거)](../architecture/gui-authoring-syntax-2026.md)
- [토큰 레지스트리 및 대비 검증](../reference/token-system.md)
