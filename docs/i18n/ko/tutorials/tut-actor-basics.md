---
title: "튜토리얼: 영속 Actor 및 상태"
description: "Vox에서 상태 기반 동시성을 마스터하세요. 시스템 재시작 후에도 Actor 상태를 정의, 스폰 및 영속화하는 방법을 알아보세요."
category: "Tutorials"
status: "current"
sort_order: 4
topic: "actor-runtime"
domain: "runtime"
authorship: "llm-assisted"
authorship_model: "claude-opus-4-6"
schema_type: "HowTo"
---

# 튜토리얼: 영속 Actor 및 상태

<!-- kb:summary -->
내구성 있는 런타임 체크포인트(`state_load` 및 `state_save`)로 뒷받침되는 격리된 Actor를 사용하여 Vox의 상태 저장 동시성을 설명합니다. 격리된 Actor 메시지 핸들러, 논블로킹 비동기 메시징 패턴, 요청-응답 await, 그리고 `vox build`가 Actor 선언을 `vox_actor_runtime` 기반의 `tokio::spawn` 태스크와 타입이 지정된 Rust `<Actor>State` 구조체로 로어링하는 방법을 단계별로 살펴봅니다.
<!-- /kb:summary -->

Vox에서 **Actor**는 상태를 갖는 동시성의 기본 단위입니다. 일반 함수와 달리 Actor는 **식별자**와 **비공개 상태**를 가집니다. 이 튜토리얼에서는 시스템 충돌에도 유지되는 영속 카운터를 만드는 과정을 단계별로 안내합니다.

## 1. Actor 정의하기

Actor는 `actor` 키워드로 정의됩니다. 내부 상태는 비공개이며 메시지 핸들러를 통해서만 접근할 수 있습니다.

```vox
fn Counter_increment(current: int) to int {
    let count = current + 1
    print("Count is " + count)
    return count
}
```

*소스: examples/golden/ref_actors.vox*

## 2. 스폰 및 식별

Actor를 사용하려면 반드시 **spawn**해야 합니다. 이는 메시지를 보낼 수 있는 권한 역할을 하는 `ActorRef`를 반환합니다.

```vox
fn GlobalCounter_Increment(cur: int, amount: int) to int {
    return cur + amount
}

fn GlobalCounter_Get(cur: int) to int {
    return cur
}

fn demo_actors() to int {
    // Increment the counter by 5
    let next = GlobalCounter_Increment(0, 5)

    // Retrieve the current value
    let val = GlobalCounter_Get(next)

    return val
}
```

## 3. 수명 주기: 실제 동작하는 영속성

Vox Actor는 단순히 인메모리에만 존재하지 않습니다. `state_load`와 `state_save`를 사용하면 Actor의 생명주기를 **내구성 런타임**에 연결합니다.

1. **스폰(Spawn)**: Actor가 런타임의 메일박스 레지스트리에 생성됩니다.
2. **처리**: 메시지가 도착하면 `state_load`가 로컬 SQLite/Codex 저장소에서 최신 값을 가져옵니다.
3. **저장**: `state_save`는 `kill -9`로 프로세스를 종료하더라도 값이 안전하도록 보장합니다.
4. **재시작**: 프로세스가 재개되고 Actor가 다시 생성되거나 안정적인 ID로 지정되면, 중단된 지점부터 정확히 이어서 실행됩니다.

## 4. 패턴: Actor 통신

Actor들은 서로 대화할 수 있습니다. 각 Actor는 고유한 메일박스를 가지고 있으므로 메시지를 **순차적으로** 처리하지만, 다른 Actor와는 **병렬로** 실행됩니다.

```vox
fn LoggerActor_Log(msg: str) {
    print("[LOG]: " + msg)
}

fn WorkerActor_DoWork() {
    // Delegate logging to another actor
    LoggerActor_Log("Starting work...")
}
```

## 5. 내부 동작: Actor가 컴파일되는 방식

`vox build`를 실행하면 컴파일러가 Actor 선언을 구조화된 Rust 백엔드 코드(`crates/vox-codegen/src/codegen_rust/emit/workflow.rs`)로 로어링합니다. `emit_actor_state_structs`는 비공개 상태 구조체(`<Actor>State`)를 생성하고, `emit_fn_with_actor_handlers`는 `state: &mut <Actor>State`를 받는 핸들러 함수를 내보냅니다. 런타임 조정은 `vox_actor_runtime`을 통해 라우팅됩니다:

| Vox 구문 | 컴파일된 Rust 대응 코드 |
| :--- | :--- |
| `actor X` | `struct XState` + `&mut XState`를 받는 핸들러 함수 |
| `state count: int` | `XState`의 구조체 필드 |
| `spawn X()` | `tokio::spawn` + 태스크 메일박스 등록 |
| `ref.send msg()` | `mpsc::Sender::send` / `SubscriptionManager` |
| `await ref.get()` | 런타임 채널을 통한 요청/응답 |
| `state_load(key)` | `Codex::get_actor_state(actor_id, key)` |
| `state_save(key, v)` | `Codex::put_actor_state(actor_id, key, v)` |

## 6. 요약 체크리스트

- [x] **격리**: 상태는 절대 공유되지 않으며, Actor 간에는 메시지만 전달됩니다.
- [x] **영속성**: 영구 상태를 위해 `state_load`/`state_save`를 사용하세요.
- [x] **동시성**: `spawn`을 사용하여 독립적인 작업 단위를 생성하세요.
- [x] **논블로킹**: 비동기 알림에는 `send`를 사용합니다.
- [x] **요청-응답**: 동기 호출에는 `await ref.handler()`를 사용합니다.

---

**다음 단계**:
- [워크플로 내구성](tut-workflow-durability.md) — 복잡한 다단계 장기 실행 프로세스를 오케스트레이션합니다.
- [Actor 및 워크플로 설명](../explanation/expl-actors-workflows.md) — 이론에 대한 심층 분석.
- [심층 리서치 및 Scientia 출판](tut-deep-research-and-scientia.mdx) — 검증 가능한 다중 웨이브 리서치에 내구성 있는 Actor/워크플로 오케스트레이션을 적용합니다.
- [지식 베이스 관리 및 자가 치유 OpenWiki](tut-knowledgebase-and-openwiki.mdx) — Layer 5 OpenWiki 허브에서 Actor/워크플로 파이프라인을 자동 문서화합니다.
- [CLI 레퍼런스: vox run](../reference/cli.md#vox-run-file----args) — Actor 기반 애플리케이션을 실행합니다.


