---
title: "チュートリアル: 永続的な Actor と状態"
description: "Voxにおけるステートフルな並行処理をマスターしましょう。Actorの状態を定義、スポーンし、システムの再起動をまたいで永続化する方法を学びます。"
category: "Tutorials"
status: "current"
sort_order: 4
topic: "actor-runtime"
domain: "runtime"
authorship: "llm-assisted"
authorship_model: "claude-opus-4-6"
schema_type: "HowTo"
---

# チュートリアル: 永続Actorと状態

<!-- kb:summary -->
永続的なランタイムチェックポイント（`state_load` と `state_save`）に支えられた分離 Actor を用いた、Vox のステートフルな並行性について説明します。分離 Actor のメッセージハンドラ、ノンブロッキングな非同期メッセージングパターン、リクエスト・レスポンスの await、さらに `vox build` が Actor 宣言を `vox_actor_runtime` 上の `tokio::spawn` タスクおよび型付き Rust `<Actor>State` 構造体へとロウアリングする仕組みを順を追って解説します。
<!-- /kb:summary -->

Voxでは、**Actor**はステートフルな並行処理の基本単位です。標準的な関数とは異なり、Actorは**アイデンティティ**と**プライベートな状態**を持ちます。このチュートリアルでは、システムクラッシュが発生しても失われない永続カウンターを構築する手順を紹介します。

## 1. Actorの定義

Actorは `actor` キーワードで定義されます。その内部状態はプライベートであり、メッセージハンドラ経由でのみアクセスできます。

```vox
fn Counter_increment(current: int) to int {
    let count = current + 1
    print("Count is " + count)
    return count
}
```

*ソース: examples/golden/ref_actors.vox*

## 2. スポーンとアイデンティティ

Actorを使用するには、**スポーン**する必要があります。これにより、メッセージを送信するためのケイパビリティとして機能する `ActorRef` が返されます。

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

## 3. ライフサイクル：永続性の実践

Vox Actor はインメモリにとどまりません。`state_load` と `state_save` を使用することで、Actor の寿命を**永続ランタイム**に結び付けます。

1. **スポーン**: Actorはランタイムのメールボックスレジストリに作成されます。
2. **処理**: メッセージが到着すると、`state_load` がローカルの SQLite/Codex ストアから最新の値を取得します。
3. **保存**: `state_save` により、プロセスを `kill -9` しても値が安全であることが保証されます。
4. **再起動**: プロセスが再開され、Actor が再スポーンされるか、安定した ID でアドレス指定されると、中断した地点からそのまま再開します。

## 4. パターン: Actor通信

Actorは互いに通信できます。各Actorは独自のメールボックスを持っているため、メッセージを**逐次的に**処理しますが、他のActorとは**並列に**実行されます。

```vox
fn LoggerActor_Log(msg: str) {
    print("[LOG]: " + msg)
}

fn WorkerActor_DoWork() {
    // Delegate logging to another actor
    LoggerActor_Log("Starting work...")
}
```

## 5. 舞台裏：Actor がコンパイルされる仕組み

`vox build` を実行すると、コンパイラは Actor 宣言を構造化された Rust バックエンドコードにローワリングします（`crates/vox-codegen/src/codegen_rust/emit/workflow.rs`）。`emit_actor_state_structs` はプライベートな状態構造体（`<Actor>State`）を生成し、`emit_fn_with_actor_handlers` は `state: &mut <Actor>State` を受け取るハンドラ関数を出力します。ランタイムの調整は `vox_actor_runtime` を経由します：

| Vox 構文 | コンパイル後の Rust 相当表現 |
| :--- | :--- |
| `actor X` | `struct XState` + `&mut XState` を受け取るハンドラー関数 |
| `state count: int` | `XState` の構造体フィールド |
| `spawn X()` | `tokio::spawn` + タスクメールボックスの登録 |
| `ref.send msg()` | `mpsc::Sender::send` / `SubscriptionManager` |
| `await ref.get()` | ランタイムチャネル経由のリクエスト/リプライ |
| `state_load(key)` | `Codex::get_actor_state(actor_id, key)` |
| `state_save(key, v)` | `Codex::put_actor_state(actor_id, key, v)` |

## 6. まとめチェックリスト

- [x] **分離**: 状態は決して共有されず、Actor間ではメッセージのみが受け渡されます。
- [x] **永続化**: 耐久性のある状態には `state_load`/`state_save` を使用します。
- [x] **並行性**: `spawn` を使用して独立した作業単位を作成します。
- [x] **ノンブロッキング**: 非同期通知には `send` を使用します。
- [x] **リクエスト・レスポンス**: 同期呼び出しには `await ref.handler()` を使用します。

---

**次のステップ**:
- [ワークフローの永続性](tut-workflow-durability.md) — 複雑で複数ステップにわたる長時間実行プロセスをオーケストレートします。
- [Actor とワークフローの解説](../explanation/expl-actors-workflows.md) — 理論を深く掘り下げます。
- [Deep Research & Scientia 出版](tut-deep-research-and-scientia.mdx) — 検証可能なマルチウェーブリサーチに永続的な Actor/ワークフローオーケストレーションを適用します。
- [ナレッジベースの管理と自己修復型 OpenWiki](tut-knowledgebase-and-openwiki.mdx) — Layer 5 OpenWiki ハブで Actor/ワークフローパイプラインを自動ドキュメント化します。
- [CLI リファレンス: vox run](../reference/cli.md#vox-run-file----args) — Actorベースのアプリケーションを実行します。


