---
title: "방법: 오류를 우아하게 처리하기"
description: "견고한 애플리케이션을 구축하기 위한 Vox의 오류 관리 모범 사례를 알아보세요."
category: "How-To Guides"
status: "current"
training_eligible: true

schema_type: "HowTo"
---
# 방법: 오류를 우아하게 처리하기

견고하고 내결함성 있는 애플리케이션을 구축하기 위한 Vox의 오류 관리 모범 사례를 알아보세요.

## 1. `Result` 타입

Vox는 실패할 수 있는 작업에 표준 예외 대신 함수형 `Result[T, E]` 타입을 사용합니다.

```vox
fn find_user(id: str) to Result[str] {
    if id is "" {
        return Error("Invalid ID")
    }
    return Ok(id)
}
```

## 2. `?` 연산자 사용하기

`?` 연산자는 간편한 오류 전파를 제공합니다. 표현식이 `Error`로 평가되면 이를 감싸는 함수는 해당 오류를 즉시 반환합니다.

```vox
fn process_order(id: str) to Result[bool] {
    let user = find_user(id)?
    // `check_balance` might also return a Result
    // let balance = check_balance(user)?
    return Ok(true)
}
```

## 3. 오류 처리

Vox에서는 철저한 패턴 매칭을 사용하여 `Result` 타입을 직접 처리할 수 있습니다. (UI에서의 오류 표시는 아일랜드 튜토리얼에서 다룹니다).

```vox
fn describe_user(id: str) to str {
    let result = find_user(id)

    return match result {
        Ok(user)   => "Found: " + user
        Error(msg) => "Failed: " + msg
    }
}
```

## 4. `Result[T, E]`로 오류 변환하기

명시적 패턴 매칭 또는 헬퍼 래퍼를 사용하여 결과를 변환할 수 있습니다.

```vox
fn get_user_name(id: str) to Result[str] {
    return match find_user(id) {
        Ok(user) => Ok(user)
        Error(e) => Error("User fetch failed: " + e)
    }
}
```

## 5. `@require`를 사용한 사전 조건

불변식 안전성(값을 생성하기 전에 반드시 성립해야 하는 어설션)을 위해 생성자 함수에 `@require` 데코레이터를 사용하세요.

```vox
type Adult {
    name: str
    age: int
}

@require(age >= 18)
fn create_adult(name: str, age: int) to Adult {
    return { name: name, age: age }
}
```

인스턴스화 중 조건이 실패하면 패닉이 발생합니다(또는 실패 가능한 생성자 컨텍스트 내에서 사용된 경우 오류가 반환됩니다).

---

## 모범 사례

1. **Result를 조기에 드러내기**: 프로덕션 웹 라우트 내부에서 `unwrap()`을 시도하거나 패닉을 일으키는 대신, 항상 `Result` 타입을 드러내세요.
2. **오류에 컨텍스트 추가**: `.map_err()`를 사용하여 저수준 오류에 컨텍스트를 추가하세요(예: "데이터베이스 오류" -> "사용자 저장 실패").
3. **흐름에 `?` 사용**: `?` 연산자는 실패 가능성을 처리하면서도 "정상 경로(happy path)"를 유지하는 데 권장되는 방식입니다.

---

## 요약
- 안전하게 실패할 수 있는 작업에는 `Result`를 사용하세요.
- `?`를 사용하여 `Error`를 호출 스택 위로 쉽게 전파하세요.
- `match` 블록의 패턴 매칭을 사용하여 분기를 안전하게 언래핑하고 검사하세요.

## 관련 항목
- [언어 문법](../reference/ref-syntax.md) — `match`와 `?`의 문법.
- [내구성 워크플로](../tutorials/tut-workflow-durability.md) — 장기 실행 작업의 자동 오류 복구.
