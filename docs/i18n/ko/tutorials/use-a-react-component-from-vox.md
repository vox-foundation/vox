---
title: "Vox에서 React 컴포넌트 사용하기"
description: "외부 React(또는 React Native) 컴포넌트나 훅을 .vox 컴포넌트로 가져와 렌더링하는 방법 — 지원되는 import 형식, 컴파일러가 생성하는 코드, 자동 주입 CSS, 프로바이더 안내 및 현재 제한 사항."
category: "Tutorials"
status: "current"
training_eligible: true
---

# Vox에서 React 컴포넌트 사용하기

Vox는 `component` 선언을 TypeScript/React로 컴파일합니다. 다음을 가져올 수 있습니다
임의의 npm 패키지나 로컬 `.tsx` 파일의 외부 React 컴포넌트 또는 훅 그리고
Vox `view:` 내부에 렌더링하세요 — 일반 ES import와 JSX로 컴파일됩니다
태그, FFI나 마셜링 없이.

## 가져오기 형식

```vox
import react DefaultButton from "@acme/ui/Button"                    // default
import react { Dialog, DialogContent } from "@radix-ui/react-dialog" // named
import react { Button as AcmeButton } from "@acme/ui"                // aliased
import react * as RadixDialog from "@radix-ui/react-dialog"          // namespace
```

모듈 지정자는 그대로 출력됩니다 — Vox는 경로를 재작성하지 않습니다; 사용자의
번들러의 `package.json` `exports` 해석이 그 작업을 수행합니다.

## 렌더링

호출 구문을 사용하여 `view:`에서 가져온 컴포넌트를 참조하세요. 이는 다음으로 낮춰집니다:
JSX 태그:

```vox
import react { Button } from "@acme/ui"

component Page() {
  view: column() {
    Button()
  }
}
```

출력 (웹 타깃):

```tsx
import { Button } from "@acme/ui";

export function Page(): React.ReactElement {
  return (
    <div>
      <Button />
    </div>
  );
}
```

컴파일러:

- ES import를 한 번만 출력하며(named import는 모듈별로 그룹화),
- `Button()` → `<Button/>`로 렌더링합니다 (HTML 요소로 오인되지 *않으며*
잘못된 형제 `./Button` import를 갖지 **않습니다**),
- props를 그대로 전달합니다 — props는 일반 JS 객체입니다.

**React Native** 타깃에서도 동일하게 동작합니다: import가 생성되고
컴포넌트는 태그로 렌더링됩니다 (RN 타깃은 `column`/`text`와 같은 Vox 프리미티브를 매핑
`View`/`Text`로, 하지만 외부 컴포넌트는 변경 없이 그대로 통과합니다).

## 알려진 라이브러리의 경우 필수 CSS와 프로바이더가 처리됩니다

Vox는 공통 컴포넌트 라이브러리 테이블을 유지합니다
([`external_libs.rs`](../../../crates/vox-codegen-ts/src/external_libs.rs)).
하나를 가져오면 이미터는:

- **필요한 CSS 파일을 자동으로 주입합니다.** `@mantine/core`를 가져오면 다음을 내보냅니다
`import "@mantine/core/styles.css";`를 대신 (Mantine은 실제 CSS를 제공하며, 다음이 아니라
런타임 CSS-in-JS).

프로바이더. `@mantine/core`, `@chakra-ui/react`, `react-native-paper` 가져오기,
또는 `tamagui`는 다음을 마운트하도록 안내하는 주석을 출력합니다: `<MantineProvider>` /
앱 루트에 `<ChakraProvider>` / `<PaperProvider>` / `<TamaguiProvider>`.

헤드리스 라이브러리(Radix, Headless UI, React Aria)는 둘 다 필요하지 않으며,
이미터는 이들에 대해 정상적으로 아무것도 추가하지 않습니다.

스캐폴딩된 `vite.config.ts`는 `resolve.dedupe: ["react","react-dom"]`도 설정합니다
앱과 가져온 라이브러리가 단일 React 사본을 공유하도록 (중복 사본
React의 "Invalid hook call" 오류를 발생시킵니다).

## 타입 검사

Vox는 가져온 컴포넌트를 불투명하게 취급합니다: 사용자가 전달하는 props의 타입을 검사하지 않습니다
라이브러리의 `.d.ts`를 기준으로 통과합니다. 해당 검사는 다운스트림
실제 타입 정의를 대상으로 한 `tsc` — 일반 `.js` import와 정확히 동일
동작할 것입니다. 철자가 틀린 prop은 출력된 TypeScript를 빌드할 때 드러납니다.

## 현재 제한 사항

- **네임스페이스 멤버 태그는 요소로 렌더링되지 않습니다.** `import react * as
Dialog from "@radix-ui/react-dialog"`는 네임스페이스 import를 생성하지만, 사용하는
태그로서의 멤버(`Dialog.Root()`)는 호출 표현식으로 하향 변환되며, 다음이 아닌
`<Dialog.Root/>`. Radix 스타일 컴포넌트 세트의 경우 **명명된 형식을 사용하세요**
(`import react { Dialog, DialogContent } from "@radix-ui/react-dialog"`), 이는
태그로 렌더링됩니다.
- **의존성이 `package.json`에 자동으로 추가되지 않습니다.** 앱 모드에서는
`package.json`은 직접 소유하고 관리하세요. 패키지와 피어 의존성을 설치하세요(
제공자 안내 주석은 관련 피어를 명시합니다).

## 함께 보기

- [Phase 5 하위 명세: 네이티브 React / React Native 컴포넌트 상호 운용](../architecture/external-frontend-interop-phase5-component-interop-subspec-2026.md)
- [외부 프론트엔드 상호운용성 계획 (2026)](../architecture/external-frontend-interop-plan-2026.md)
