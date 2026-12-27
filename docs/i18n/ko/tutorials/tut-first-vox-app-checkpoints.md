---
title: "튜토리얼: 첫 번째 .vox 앱 (체크포인트)"
description: "최소 컴파일/실행 경로를 위한 체크포인트"
category: "Tutorials"
status: "current"
sort_order: 3
schema_type: "HowTo"
---

# 첫 번째 `.vox` 앱 — 체크포인트

이 체크리스트를 [협업 작업 목록 만들기](tut-first-app.md) 및 [골든 예제](../../../examples/golden/hello.vox)와 함께 사용하세요.

## 체크포인트 A — 파싱

- [ ] 최상위 `fn`을 포함한 `app.vox`를 생성하거나 `examples/golden/hello.vox`를 사용하세요.
- [ ] `vox check app.vox`가 **0**으로 종료됨 (또는 구문 분석 진단 수정).

## 체크포인트 B — 타입 검사 + HIR

- [ ] `vox check app.vox`에서 타입 오류가 표시되지 않습니다.
- [ ] 선택적 JSON: `vox check app.vox --json`을 실행하고 공유 파이프라인에서 출력될 때 진단에 `error_code`와 `severity`가 포함되는지 확인합니다.

## 체크포인트 C — 빌드 / 실행 (해당하는 경우)

- [ ] `vox build app.vox` 또는 프로젝트에 문서화된 빌드 진입점.
- [ ] 스크립트 모드용 `vox run …` ([CLI 참조](../reference/cli.md) 참고).

## 체크포인트 D — mens (선택 사항)

- [ ] **`populi`** 기능 포함 시: `vox populi serve` 로컬 스모크 테스트(`populi` 기능으로 설치된 `vox-ml-cli` 필요; [CLI 그 이상](../reference/installation.md#beyond-the-cli) 및 [Populi SSOT](../reference/populi.md) 참조).

막힐 때는 **전체** 진단 출력을 캡처하고 [파서 인벤토리](../reference/parser-ambiguity-inventory.md)와 [CLI 참조](../reference/cli.md)를 교차 확인하세요.


