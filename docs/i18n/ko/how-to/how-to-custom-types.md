---
title: "방법: 복잡한 도메인 로직 모델링하기"
description: "Vox의 표현력 풍부한 타입 시스템을 사용하는 방법을 알아보세요."
category: "How-To Guides"
status: "current"
training_eligible: true

schema_type: "HowTo"
---
# 방법: 복잡한 도메인 로직 모델링

Vox의 표현력이 풍부한 타입 시스템을 사용하여 애플리케이션의 도메인 로직을 효과적으로 모델링하는 방법을 알아보세요.

## 1. 대수적 데이터 타입 (ADTs)

Vox는 여러 변형(variant) 중 하나가 될 수 있는 상태를 표현하기 위한 강력한 ADT(합 타입)를 지원합니다.

```vox
type OrderStatus =
    | Pending
    | Processing(staff_id: str)
    | Shipped(tracking_number: str)
    | Delivered(timestamp: int)
```

## 2. 패턴 매칭

완전한 타입 안전성을 보장하며 ADT 배리언트를 처리하려면 `match` 표현식을 사용하세요.

```vox
fn describe_status(status: OrderStatus) to str {
    return match status {
        Pending         => "Waiting for staff"
        Processing(id)  => "Being handled by " + id
        Shipped(track)  => "In transit: " + track
        Delivered(ts)   => "Package reached destination"
    }
}
```

## 3. 구조체 조합하기

관련 데이터를 명명된 구조체로 그룹화하세요.

```vox
type Address {
    street: str
    city:   str
    zip:    int
}

type Customer {
    name:  str
    email: str
    shipping_address: Address
}
```

## 4. `@require`를 사용한 검증

`@require` 데코레이터를 사용하여 데이터 타입에 런타임 가드를 추가하세요.

```vox
type UserAccount {
    username: str
    password: str
}

@require(len(password) > 8)
fn create_user_account(username: str, password: str) to UserAccount {
    return { username: username, password: password }
}
```

## 요약
- ADT(합 타입)를 사용하여 상호 배타적인 상태와 데이터 변형을 깔끔하게 기술합니다.
- `@require`를 통한 생성자 검증 가드로 유효하지 않은 상태를 방지하세요.
- 패턴 매칭으로 컴파일 타임에 모든 가능성을 엄격하게 처리합니다.

## 관련 항목
- [언어 구문](../reference/ref-syntax.md) — 전체 타입 시스템 구문.
- [데이터베이스 스키마](../reference/ref-db-surface.md) — 테이블로 도메인 모델링.
