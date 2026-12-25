---
title: "가이드: 로직 테스트하기"
description: "Vox를 사용하여 자동화된 테스트 케이스를 작성합니다."
category: "How-To Guides"
status: "current"
training_eligible: true

schema_type: "HowTo"
---
# 방법: 로직 테스트하기

내장 테스트 러너를 사용하여 Vox 애플리케이션의 자동화된 테스트를 작성하고 실행하는 방법을 알아보세요.

## 1. 단위 테스트 작성

함수를 테스트 케이스로 표시하려면 `@test` 데코레이터를 사용하세요. 이러한 함수는 `vox test` 명령으로 실행할 수 있습니다.

```vox
@test 
fn test_addition() to Unit {
    assert(1 + 1 is 2)
}
```

## 2. 직접 작성한 설정 헬퍼 (픽스처)

언어 수준의 마법 대신, Vox는 테스트 케이스 전반에서 재사용할 수 있는 설정 로직을 위해 단순하고 일반적인 함수를 권장합니다.

```vox
type TestFixture {
    seed_value: int
}

fn setup_mock_db() to TestFixture {
    return { seed_value: 1 }
}

@test
fn test_query() to Unit {
    let db_ctx = setup_mock_db()
    assert(db_ctx.seed_value is 1)
}
```

> [!WARNING]
> 과거 데코레이터 `@fixture` 및 `@mock`은 지향하는 기능으로 간주됩니다. 대신 상태 설정에는 표준 헬퍼 함수를 사용하세요.

## 3. `@forall`을 사용한 속성 작성

Vox는 속성 기반 테스트를 지원합니다. 테스트 러너는 어설션이 실패하는 에지 케이스를 찾기 위해 함수에 무작위 입력을 생성합니다.

```vox
@forall
fn test_addition_commutative(a: int, b: int) to Unit {
    assert(a + b is b + a)
}
```

## 4. `@fuzz`를 사용한 퍼징

더 심층적인 보안 및 안정성 테스트를 위해 `@fuzz` 데코레이터는 프로젝트의 네이티브 LLVM 기반 퍼저를 사용하여 허용되지 않는 실행 경로를 탐색합니다.

```vox
@fuzz
fn fuzz_parser(input: str) to Unit {
    let _result = std.json.parse(input) // Fuzzer tries to crash this
}
```

## 5. 테스트 실행 및 출력 형식

`vox test` 명령을 사용하여 스위트를 실행하세요.

```bash
vox test src/
```

**출력 예시**:
```text
[PASS] tests::test_addition (1.2ms)
[PASS] tests::test_addition_commutative (100 iterations)
[FAIL] tests::fuzz_parser
       > Reason: Panic at core.vox:120 (division by zero)
       > Input: "{"a": 0}"
```

## 요약
- 표준 단위 테스트에는 `@test`를 사용하세요.
- 속성 기반 데이터 검증에는 `@forall`을 사용하세요.
- 보안 및 크래시 복원력 테스트에는 `@fuzz`를 사용하세요.
- 셋업, 픽스처, 모의 객체 역할을 하는 표준 함수를 명시적으로 작성하세요.
- `@test` 태그가 지정된 블록을 실행하려면 `vox test <path>`를 실행하세요.

## 관련 항목
- [CLI 레퍼런스](../reference/cli.md) — `vox test` 플래그 및 구성.
- [내구성 있는 워크플로](../tutorials/tut-workflow-durability.md) — 테스트 가능한 워크플로 이해하기.
