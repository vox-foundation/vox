---
title: "방법: 통합 테스트"
description: "내장 테스트 프레임워크를 사용하여 Vox 함수, 워크플로 및 UI 테스트를 구성하는 방법."
category: "How-To Guides"
status: "current"
training_eligible: true

schema_type: "HowTo"
---

# 방법: 테스트 통합

Vox의 테스트는 `@test` 데코레이터를 사용한 단위 테스트와 범위가 제한된 통합 테스트에 중점을 둡니다(기본 단위 테스트 구조는 [How-To: 단위 테스트](how-to-unit-test.md) 참조). 참고로 레거시 `@mock` 및 `@fixture` 기능은 제거되었거나 v0.3의 향후 목표 범위에 포함되었습니다.

## 테스트 구조화

`@test` 어노테이션이 지정된 모든 함수는 `vox test` 호출 시 실행됩니다. `assert` 전역 내장 함수는 조건을 평가하는 데 사용됩니다.

```vox
fn calculate_total(subtotal: int, tax: int) to int {
    return subtotal + tax
}

@test
fn test_calculate_total() to Unit {
    let result = calculate_total(100, 10)
    assert(result is 110)
}
```

## `Result` 반환값 테스트

`Result[T, E]`를 반환하는 함수를 테스트할 때는 일반적으로 `match`를 사용하여 올바른 실행 분기를 단언합니다.

```vox
table Task {
    title: str
    owner: str
}

@test
fn test_database_insert_validation() to Unit {
    let invalid_data = { title: "", owner: "alice" }
    
    // Assuming db.Task.insert has a length requirement on title
    match db.Task.insert(invalid_data) {
        Ok(_) => assert(false) // Should fail
        Error(_) => assert(true) // Expected
    }
}
```

## 비동기 워크플로 테스트

워크플로가 종료되거나 체크포인트 한도에 도달할 때까지 실행 컨텍스트가 차단되므로, 테스터의 관점에서 워크플로와 액티비티는 순차적이고 동기적으로 평가됩니다.

```vox
workflow process_order(customer: str, amount: int) to Result[str] {
    if amount <= 0 {
        return Error("Invalid amount")
    }
    return Ok("tx_" + customer)
}

@test
fn test_order_workflow() to Unit {
    // Run the workflow natively
    let result = process_order("alice", 500)

    match result {
        Ok(tx) => assert(len(tx) > 0)
        Error(_) => assert(false)
    }
}
```

## 테스트 실행

Execute all tests in the workspace {

```bash
vox test
```

특정 모듈을 대상으로 테스트 실행:

```bash
vox test src/domain/tasks.vox
```

V0.3 컴파일러 파이프라인에서 출력되는 표준 오류 스택 트레이스를 통해 구체적인 실패 내역을 확인할 수 있습니다.
