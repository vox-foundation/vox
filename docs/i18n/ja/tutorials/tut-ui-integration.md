---
title: "チュートリアル: VUV view-callsによるUIの構築"
description: "view-call (VUV) 記述構文を使用して Vox でモダンでリアクティブな UI を構築する方法を学びます — 関数呼び出し + トレーリングブロックの子要素 + 型付きスタイル kwargs。"
category: "Tutorials"
status: "current"
sort_order: 5
topic: "web-frontend"
domain: "gui"
authorship: "llm-assisted"
authorship_model: "claude-opus-4-6"
schema_type: "HowTo"
---
# チュートリアル: VUV view-calls で UI を構築する

<!-- kb:summary -->
`component` 宣言内で view-call (VUV) 構文を使用した、Vox におけるリアクティブなフロントエンドの記述方法を紹介します。型付きスタイルキーワード引数、コンポーネントの合成、末尾の子ブロック内での `.map(...)` による反復処理と条件分岐、`routes` の接続、`Id[T]` 行識別フィールドを用いた `mutation` ハンドラへの UI イベントの直接バインド、および `raw_class` エスケープハッチを実演します。
<!-- /kb:summary -->

> [!NOTE]
> 山括弧 JSX（`<row>...</row>`）は 2026-Q2 に廃止されました。すべてのビューは VUV のビュー呼び出し形式を使用します。完全なリファレンスについては、[`how-to-author-views.md`](../how-to/how-to-author-views.md) を参照してください。

## 1. `component` 宣言

Vox UI コンポーネントは `component` キーワードで宣言します。本体には状態、派生値、エフェクト、およびレンダリングされたツリーを生成する `view:` 式が含まれます。

```vox
component Profile(name: str, bio: str) {
    view: panel(pad=6, bg="white", shadow=true, radius="lg") {
        heading(level=2, size="xl", weight="bold") { name }
        text(color="gray.600") { bio }
    }
}
```

ビューは単一の式で、2 つの子要素を持つ `panel` ビュー呼び出しです。スタイルは一連の型付き名前付き引数（`pad=6`、`bg="white"`、`radius="lg"`）です。コンパイラはこれらを Tailwind クラスに解決します。

## 2. コンポーネントの構成

コンポーネントは互いに呼び出し合うことで構成されます。名前付き引数のみを持つ先頭が大文字の呼び出し先は、自動的に自己終了形式になります。子要素を含めるには、末尾にブロックを追加します。

```vox
component UserProfile() {
    view: column() {
        heading(level=1) { "User Profile" }
        Profile(name="Alice", bio="Developer")
    }
}

routes {
    "/profile" to UserProfile
}
```

## 3. 反復処理と条件分岐

末尾ブロックには、`if`/`else`、`match`、および `.map(...)` 式を含めることができます。それぞれビュー形状の値を生成する必要があります。

```vox
component UserList(users: list[str]) {
    view: list() {
        users.map(fn(user) {
            list_item(pad_y=2) { user }
        })
    }
}
```

条件付きレンダリング:

```vox
component MaybeBanner(show: bool) {
    view: column() {
        if show {
            panel(bg="amber.100", pad=3) {
                text() { "Heads up!" }
            }
        } else {
            text() { "" }
        }
    }
}
```

## 4. バックエンドロジックへのバインディング

UIイベントハンドラは、手書きのfetchラッパーなしで `mutation` または `server` 関数を直接呼び出します。スネークケースのイベントキーワード引数（`on_click`、`on_change`、`on_submit`）を使用してください。コンパイラは出力時にこれらをターゲットフレームワークのイベント構文にリネームします。

```vox
table Task {
    task_id: Id[Task]
    title:   str
    done:    bool
}

mutation complete_task(task_id: Id[Task]) to Result[str] {
    db.Task.delete(task_id)?
    return Ok("completed")
}

component TaskRow(t: Task) {
    view: row(items="center", gap=2) {
        input(
            attr_type="checkbox",
            checked=t.done,
            on_change={fn(_v) complete_task(t.task_id)}
        )
        text() { t.title }
    }
}
```

`table` は常に独自のサロゲートプライマリキー `_id` を追加しますが、これは Vox ソースとしては公開されません
フィールドアクセス（`t._id` は型チェックに通りません）。行の〜を参照する任意のコンポーネント
識別子（上記の削除ハンドラーなど）は、文字通りではなく明示的な `Id[Task]` フィールドを宣言します
`id` という名前（自動追加される `_id` と衝突し、コンパイラ
`crates/vox-compiler/src/typeck/ast_decl_lints.rs` 内の警告）。

`attr_type` の `attr_` プレフィックスはパース時に除去されるため、出力される HTML 属性は `type="checkbox"` になります。これは `type` が Vox のキーワードであるために必要です。

## 5. ルーティング

`routes { }` ブロックで URL をトップレベルコンポーネントにマッピングします:

```vox
component NewsletterForm() {
    view: text() { "Subscribe" }
}

routes {
    "/" to NewsletterForm
    "/profile" to UserProfile
}
```

## 6. 型付きスタイル kwargs

`.vox` ソース内に Tailwind のクラス文字列は記述しません。スタイルは一連の名前付き引数です。よく使われるもの：

| キーワード引数 | 効果 |
|---|---|
| `pad`, `pad_x`, `pad_y` | パディング |
| `bg`, `color` | 背景、テキストカラー（`zinc.400` は自動的に `zinc-400` にハイフン変換） |
| `radius` | 角丸の半径 (`xl`, `2xl`, `full`) |
| `border`, `border_color` | ボーダー + 色 |
| `gap` | flex の間隔 |
| `flex`, `shrink` | flex-1, shrink-0 |
| `case` | `upper`, `lower`, `normal` |
| `weight` | `normal`, `medium`, `semibold`, `bold` |

動的な値（`if` 式）はそのまま動作します:

```vox
fn submit() {
    print("submitted")
}

component SubmitButton(is_primary: bool) {
    view: button(
        bg=if is_primary { "amber.700" } else { "zinc.800" },
        color=if is_primary { "white" } else { "zinc.300" },
        on_click={submit()}
    ) { "Send" }
}
```

エスケープ手段として、`raw_class="…"` を使用して Tailwind ユーティリティをそのまま挿入します。`raw_class` の内容はコンパイラから見えないため、使用は控えめにしてください。

## 7. Web またはデスクトップ向けのビルド

`vox build` を実行して、React 19 + Axum または Svelte 5 runes + Tauri 2 デスクトップ IPC のいずれかを出力します（最初に全 35 件の VUV v2 WebIR チェックを実行）:

```bash
# Default React 19 + Axum full-stack build:
vox build app.vox -o dist/web

# Svelte 5 runes + Tauri 2 native desktop build:
vox build app.vox --target svelte-ts --backend rust-tauri -o dist/desktop
```

`@uses(...)` の Tauri 2 ケイパビリティ ACL プロジェクション、`@live` `Stream[T]` `Channel<T>` バインディング、および 30 プリミティブの VUV v2 リファレンスについては、[Vox ビューの作成方法](../how-to/how-to-author-views.md#capability-scoped-desktop-ipc--svelte-5-runes-projection-v114) および [`examples/golden/svelte_tauri_workbench/workbench.vox`](../../../examples/golden/svelte_tauri_workbench/workbench.vox) を参照してください。

---

**次のステップ**:
- [Vox ビューの作成方法（完全な VUV v2 リファレンスと `vox import-ui`）](../how-to/how-to-author-views.md)
- [Vox Axis デスクトップワークベンチ、`oMLX`、およびライブ CV 自己修復の使い方](../how-to/how-to-axis-workbench.md)
- [macOS Metal および Apple Silicon `oMLX` で MENS をトレーニングする](../how-to/how-to-train-mens-macos-metal.md)
- [VUV v2 コンパイル時 GUI 保証 SSOT](../architecture/vuv-v2-compile-time-gui-guarantees-ssot-2026.md)
- [チャット内自動CVフライホイールルーティング SSOT](../architecture/chat-auto-cv-flywheel-routing-ssot-2026.md)
- [動的 GUI 自動ツアー & `BLAKE3` CV パイプライン](../architecture/voxlang-dynamic-gui-autotour-cv-pipeline-2026.md)
- [最初のアプリ](tut-first-app.md): これらの UI パターンを共同タスクリストに適用します。
- [ナレッジベースの管理と自己修復型 OpenWiki](tut-knowledgebase-and-openwiki.mdx): `openwiki:auto` フェンス内で UI サーフェスドキュメントを同期した状態に保ちます。
