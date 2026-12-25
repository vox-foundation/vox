---
title: "방법: 데이터베이스 계층"
description: "Vox의 통합 데이터베이스 계층을 사용하여 CRUD 작업, 타입 안전 쿼리 및 인덱싱을 수행하는 방법입니다."
category: "How-To Guides"
status: "current"
training_eligible: true

schema_type: "HowTo"
---

# 방법: 데이터베이스 계층 사용하기

Vox는 Codex로 알려진 통합 스토리지 패러다임을 활용하며, 이는 타입 안전한 SQLite 데이터베이스 스키마와 Rust 구조체로 컴파일됩니다. 원시 마이그레이션을 작성할 필요가 전혀 없으며, 마이그레이션은 파일 구조에서 결정론적으로 파생됩니다.

## 테이블 정의하기

`table` 키워드로 선언된 모든 타입 구조체는 영속 데이터베이스 엔티티가 됩니다.

```vox
table Note {
    title: str
    content: str
}
```

### 성능을 위한 인덱싱

대규모 데이터셋에서 조회 속도를 높이려면 `index` 키워드를 사용하세요. Vox는 최적의 스토리지 엔진(B-Tree 또는 Hash)을 결정하고 SQL을 자동으로 생성합니다.

```vox
table Team {
    name: str
}

table User {
    email: str
    team_id: Id[Team]
}

// Index: speeds up email lookups
index User.unique_email on (email)

// Composite index: speeds up filtered team lookups
index User.by_team on (team_id, email)
```

> [!TIP]
> 자주 필터링하거나 조인할 계획이라면 외래 키(`Id[T]` 등)는 항상 인덱싱하세요.

## 기본 CRUD 접근자

내장 `db` 모듈은 코드 생성을 사용하여 모든 `table` 타입에 대한 정적 타입 접근자를 주입합니다.

- **생성**:
  ```vox
  table Task {
      title: str
      done: bool
      priority: int
      owner: str
  }

  mutation create_task() to Result[int] {
      let new_id = db.Task.insert({
          title: "Clean desk",
          done: false,
          priority: 1,
          owner: "alice"
      })?
      return Ok(new_id)
  }
  ```
- **읽기**:
  ```vox
  query read_task(task_id: int) to Result[str] {
      let found = db.Task.find(task_id)?
      return match found {
          Some(t) => Ok(t.title)
          None    => Ok("Not found")
      }
  }
  ```
- **업데이트**:
  ```vox
  mutation mark_task_done(task_id: int) to Result[Unit] {
      db.Task.update(task_id, {
          title: "Clean desk",
          done: true,
          priority: 1,
          owner: "alice"
      })?
      return Ok(Unit)
  }
  ```
- **삭제**:
  ```vox
  mutation remove_task(task_id: int) to Result[Unit] {
      db.Task.delete(task_id)?
      return Ok(Unit)
  }
  ```

## 고급 필터링

인젝션 공격을 방지하려면 원시 문자열 보간 대신 Vox의 정확한 리터럴 쿼리를 사용하세요.

// 단순 정확 일치 매개변수 가져오기
```vox
query tasks_for_alice() to Result[int] {
    let alice_tasks = db.Task.filter({ owner: "alice" })?
    return Ok(len(alice_tasks))
}
```

// 고급 술어-목적어 쿼리
```vox
query urgent_open_tasks() to Result[int] {
    let urgent_tasks = db.Task.where({ priority: 10, done: false })?
    return Ok(len(urgent_tasks))
}
```

### 쿼리 체이닝

체이닝을 통해 제한 및 다중 필드 정렬을 적용하고 특정 필드 프로젝션을 선택할 수 있습니다.

```vox
query top_priority_feed() to Result[int] {
    let feed = db.Task.where({ done: false }).order_by("priority", "desc").limit(10)?
    return Ok(len(feed))
}
```

## `query`와 `mutation`으로 읽기/쓰기 보호하기

보안을 위해 `db.*` 호출을 UI 아일랜드나 에이전트에 직접 노출하는 일은 가급적 피해야 합니다. 대신 데이터베이스 상호작용을 `query`(읽기 전용) 및 `mutation`(쓰기 가능) 함수로 감싸세요.

컴파일러는 `query` 함수가 `.insert`, `.update` 또는 `.delete` 작업을 포함하지 않는지 검증합니다.

### `mutation`을 통한 트랜잭션 무결성

`mutation`으로 선언된 모든 함수는 데이터베이스 트랜잭션으로 자동 래핑됩니다. 함수가 `Error`를 반환하거나 패닉이 발생하면 트랜잭션이 롤백됩니다.

```vox
table Account {
    balance: int
}

mutation transfer_funds(from_id: int, to_id: int, amount: int) to Result[Unit] {
    db.Account.update(from_id, { balance: 100 - amount })?
    db.Account.update(to_id, { balance: 100 + amount })?
    return Ok(Unit)
}
```

내부적으로 이는 `Codex::transaction`을 사용하여 로컬 SQLite 또는 분산 Turso 메시 전반에서 ACID 준수를 보장합니다.


## 행 개수 세기 및 집계

원시 SQL로 내려가는 대신(인젝션과 스키마 드리프트를 방지하기 위해 HIR 검증기가 이를 거부함), `.count()`나 `.all()` 같은 타입이 지정된 컬렉션 헬퍼를 사용하세요:

```vox
query total_task_count() to Result[int] {
    let total = db.Task.count()?
    return Ok(total)
}
```

## Codex에 대한 참고 사항

`vox-run`을 실행할 때, 기반 데이터 소스는 Local Codex Store(디스크상의 임베디드 SQLite 엔진)입니다. 엔터프라이즈 오케스트레이션 및 Populi GPU 메시의 경우, `.vox` 스키마 정의를 전혀 변경할 필요 없이 데이터베이스가 Turso 클라우드 동기화 클러스터로 원활하고 동적으로 승격됩니다!

---

**관련 주제**:
- [참조: 데이터베이스 표면](../reference/ref-db-surface.md)
- [튜토리얼: 첫 번째 앱](../tutorials/tut-first-app.md)
