---
title: "Vox ビュー (VUV) の作成方法"
description: "view-call (VUV) オーサリング構文を使って Vox で UI を記述するための実践ガイド。プリミティブ、型付きスタイル kwargs、条件分岐、コンポーネント、エスケープハッチを扱います。"
category: "How-To Guides"
status: "current"
training_eligible: true
training_rationale: "Canonical authoring guide for VUV — what MENS should learn to emit."
---

# Vox ビューの作成方法 (VUV)

Vox UI は**通常の関数呼び出し**で構築されます。JSX も、クラス文字列も、別個のスタイリング DSL もありません — ビューのすべての要素が型付きの Vox 式です。

このガイドは、設計根拠である [`gui-authoring-syntax-2026.md`](../architecture/gui-authoring-syntax-2026.md) と対になる実践的な手引きです。

## 3つのルール

1. **ビューは式です。** 関数呼び出しで構築されます。`component` 内でも、トップレベルの `let` でも、関数から返す場合でも同じ構文です。
2. **末尾の `{ … }` ブロックは呼び出しの子要素です。** ブロック内の文の位置にある各式が、1つの子要素になります。
3. **スタイルは型付きの名前付き引数**であり、クラス文字列ではありません。コンパイラが Tailwind/CSS を出力します。

## 最初のビュー

```vox
component Greeting(name: str) {
    view: column(pad=4, gap=2) {
        text(size="lg", weight="bold") { "Hello, " }
        text() { name }
    }
}
```

起きていること:

- `column(pad=4, gap=2)` はプリミティブです。`<div class="flex flex-col p-4 gap-2">` にローワリングされます。
- `{ … }` ブロック内の子要素: 2 つの `text` 要素。
- `text(size="lg", weight="bold")` は、出力されるクラスリストに `text-lg font-bold` を追加します。
- `name`（裸の識別子）は1つの子要素 — パラメータのランタイム値です。

## 自己終了形式

子要素を持たないビュー呼び出しに空のブロックは不要です。3 つのトリガー形式はすべて自己終了要素の糖衣構文となります：

```vox
component SelfClosingCard() {
    view: panel(w=2, h=2, bg="zinc.600")
}

fn my_func() to str {
    return "ok"
}

fn wrap_some(x: str) to Option[str] {
    return Some(x)                       // capitalized + positional arg — enum constructor (regular call)
}

component CallFormsDemo() {
    state enabled: bool = false
    let _ = my_func()                    // bare lowercase, no args — regular function call
    view: column() {
        SelfClosingCard()                // capitalized — always a view-call
        panel(w=2, h=2, bg="zinc.600")   // recognized primitive — always a view-call
        input(attr_type="checkbox", bind=enabled) // lowercase + named-only args — view-call
    }
}
```

## プリミティブセット

これらは lowering レイヤーによって UI プリミティブとして認識されます。固定の HTML タグとベースの Tailwind クラスリストを出力し、続いて型付きの kwargs を受け取ります。

| プリミティブ | HTML | 備考 |
|---|---|---|
| `stack`, `column` | `<div>` | flex, flex-col |
| `row` | `<div>` | flex, flex-row |
| `wrap` | `<div>` | flex, flex-wrap |
| `text` | `<p>` | `size`、`weight` を受け付ける |
| `heading` | `<h1>`–`<h6>` | `level` (1–6)、`size`、`weight` を受け付けます |
| `link` | `<a>` | ホバー時に下線を表示するスタイリング |
| `image` | `<img>` | `src` と `alt` は HTML 属性としてそのまま渡されます |
| `button` | `<button>` | `variant: "default"|"outline"|"ghost"|"destructive"`、`size: "sm"|"lg"|"icon"` を受け付けます |
| `panel`, `card` | `<div>` | トークンペア用に `surface` を受け付ける |
| `list`, `list_item` | `<ul>` / `<li>` | |
| `route_outlet` | `<div>` | |
| `overlay`, `toast`, `drawer`, `modal` | `<div>` | `position`、`z` を受け付ける |

プリミティブセットに含まれないもの（`input`、`select`、`textarea` などの生の HTML 要素）については、小文字 + 名前付き引数のルールが適用され、タグはそのまま通過します。

## 共通スタイル kwargs

すべてのプリミティブがこれらの kwargs を受け付けます。値は型付きテーブルを介して Tailwind クラスに解決され、同じ軸上のプリミティブのデフォルトとの競合は自動的に抑制されます。

| キーワード引数 | Tailwind |
|---|---|
| `pad`, `pad_x`, `pad_y`, `pad_t`, `pad_b`, `pad_l`, `pad_r` | `p-N`, `px-N`, … |
| `mb`, `mt`, `ml`, `mr`, `mx`, `my` | `mb-N`, … |
| `w`, `h`, `min_w`, `min_h`, `max_w`, `max_h` | `w-N`, `max-w-N`, … |
| `bg`, `color` | `bg-…`, `text-…`（`zinc.400` のようなトークン形式の値は自動で `zinc-400` にハイフン変換されます） |
| `border`, `border_x`/`y`/`t`/`b`/`l`/`r`, `border_color` | `border`, `border-x-N`, `border-{color}` |
| `radius`, `radius_t`/`b`/`l`/`r`/`tl`/`tr`/`bl`/`br` | `rounded`, `rounded-tl-N`, … |
| `overflow`, `overflow_x`, `overflow_y` | `overflow-…` |
| `flex`, `shrink`, `grow` | `flex-1`, `shrink-0`, … |
| `justify`, `items`, `gap`, `gap_x`, `gap_y` | `justify-X`, `items-X`, `gap-N` |
| `tracking`, `leading`, `case`, `italic`, `font_family` | `tracking-X`, `leading-X`, `uppercase`/`lowercase`, `italic`/`not-italic`, `font-mono`/`sans`/`serif` |
| `position`, `inset`, `top`, `bottom`, `left`, `right` | `absolute`/`relative`/`fixed`, `top-N`, … |
| `shadow`, `opacity` | `shadow`, `shadow-md`, `opacity-50` |
| `raw_class` | (エスケープハッチ — 値はそのまま渡されます) |

## 動的な値

スタイル kwargs には `if`/`else` 式を指定できます。コンパイラはこれらを `className` 内のランタイムの三項演算子に変換します：

```vox
component Bubble(role: str) {
    view: panel(
        bg=if role is "user" { "amber.700/20" } else { "zinc.800" },
        radius_br=if role is "user" { "sm" } else { "2xl" }
    ) {
        text() { role }
    }
}
```

実質的に以下に変換されます:

```text
<div className={[
    (role === "user" ? "bg-amber-700/20" : "bg-zinc-800"),
    (role === "user" ? "rounded-br-sm" : "rounded-br-2xl"),
    /* primitive base classes */
].filter(Boolean).join(" ")}>
    <p>{role}</p>
</div>
```

型付き kwarg におけるその他の式の形式（関数呼び出し、複雑な計算）はパススルーにフォールバックします — 値がリテラルまたは `if`/`else` になるようにソースを修正してください。

## イベントハンドラー

イベントの kwargs は snake_case を使用します。コンパイラは出力時に React スタイルの camelCase にリネームします:

```vox
component CounterEvents() {
    state count: int = 0
    state draft: str = ""
    view: column(gap=2) {
        button(on_click={count = count + 1}) { "Increment" }
        input(attr_type="text", bind=draft)
    }
}
```

サポートされているイベント: `on_click`, `on_change`, `on_input`, `on_submit`, `on_keydown`, `on_keyup`, `on_mouseenter`, `on_mouseleave`。さらに追加する場合は [`crates/vox-codegen-ts/src/hir_emit/compat.rs`](../../../crates/vox-codegen-ts/src/hir_emit/compat.rs) を編集してください。

## 予約語の属性名

名前が Vox のキーワード（`type`、`for`、…）と衝突する HTML 属性は、`attr_` プレフィックスを使用します：

```vox
component KeywordAttrs() {
    state done: bool = false
    view: row(gap=2) {
        input(attr_type="checkbox", bind=done)
        label(attr_for="email") { "Email" }
    }
}
```

パーサーは `attr_` を取り除くため、出力される HTML では素の属性名が使用されます。

## 子要素

トレーリングブロック内の文位置にある各式は1つの子になります。式は次のいずれかになります:

- **文字列リテラル** — `"Hello"`。
- **裸の識別子 / フィールドアクセス** — `name`、`t.title`。
- **その他のビュー呼び出し** — ネストされます。
- **ビューを返す `if`/`else` 式** — 各分岐はビューの形状である必要があります。
- **ビューを返す `match` 式** — 各アームはビューです。
- **`tasks.map(fn(t) { … })`** — リスト内包表記。

```vox
component Dashboard(user: str) {
    view: text() { user }
}

component LoginForm() {
    view: text() { "Sign in" }
}

component AuthGate(logged_in: bool, current_user: str) {
    view: column() {
        if logged_in {
            Dashboard(user=current_user)
        } else {
            LoginForm()
        }
    }
}
```

## React コンポーネントの呼び出し

先頭が大文字の呼び出し先と名前付き引数のみの組み合わせは、JSX の自己終了タグへの糖衣構文になります。既存の React コンポーネントを呼び出すには、そのまま呼び出してください:

```vox
import react { ComposerPanel, DataChart, ChatMessage } from "@acme/ui"

component ExternalReactDemo(msg: str) {
    view: column(gap=2) {
        ComposerPanel()
        DataChart(data=[1, 2, 3])
        ChatMessage(role="user", content=msg) {
            // children inside another view-call's block work too
            text() { "Reply" }
        }
    }
}
```

## エスケープハッチ

型付き kwargs では必要なものをカバーできない場合:

- **`raw_class="…"`** — Tailwind ユーティリティをそのまま記述します。使用は最小限にとどめてください。`raw_class` 内の記述はすべてコンパイラから見えなくなります。
- **未知のkwargs** — 生のHTML属性としてそのまま渡されます（kwargからclassNameへの解決で何も見つからなかった後）。

## サポートされていないもの

- 山括弧 JSX（`<row>...</row>`） — 廃止。式の位置にある `<` はパースエラーです。
- スタイリングプリミティブとしてのクラス文字列 — 型付き kwargs に置き換えられました。
- view 呼び出しでの位置引数 — view 呼び出しは設計上キーワード引数専用です。
- 名前が Vox キーワードであり、`attr_` プレフィックスが*ない* HTML 属性。

## 一般的なパターン

### 条件付きレンダリング

```vox
component ItemRow(item: str) {
    view: list_item() { item }
}

component ItemList(has_no_items: bool) {
    view: column() {
        if has_no_items {
            text(color="zinc.500") { "Nothing here yet." }
        } else {
            list() {
                ItemRow(item="First item")
            }
        }
    }
}
```

### アクティブタブのスタイル設定

```vox
component ActiveTabButton() {
    state active_tab: str = "speak"
    view: button(
        raw_class="tab-btn",
        bg=if active_tab is "speak" { "amber.700" } else { "transparent" },
        on_click={active_tab = "speak"}
    ) { "LOQUELA" }
}
```

### サーフェス（前景色/背景色のペア）

```vox
component SurfacePanel(mine: bool, content: str) {
    view: panel(surface=if mine { "chat.user" } else { "chat.assistant" }) {
        text() { content }
    }
}
```

`surface` キーワード引数は、トークンレジストリから登録済みの前景色/背景色のペアを取得します。VUV v2 バリデータは、コンパイル時に4つのテーマプロファイル（`arcane`、`glacier`、`slate`、`high-contrast`）すべてで WCAG コントラストをチェックします。

## VUV v2 30プリミティブ語彙とコンパイル時保証 (`v11.0`)

コアレイアウトプリミティブ（`column`、`row`、`wrap`、`panel`、`card`、`button`、`text`、`heading`、`list`、`list_item`）に加えて、VUV v2 は、React 19（`Target::TypeScript`）、Svelte 5（`Target::SvelteTs`）、および React Native（`vox-rn-codegen`）にわたって同一に適用されるセマンティックなスタジオ、クローム、オーバーレイ、データ可視化プリミティブを提供します：

- **ワークスペース & クローム:** `app_shell`, `dock_shell`, `surface_header`, `bento_grid`, `bento_card`, `toolbar`, `scroll_col`, `terminal_well`, `empty_state`, `skeleton`
- **コントロールとオーバーレイ:** `switch`, `select`, `tabs`, `tab`, `dropdown_menu`, `tooltip`, `modal`, `drawer`, `toast`, `overlay`, `badge`, `icon`
- **テレメトリとデータ可視化:** `stat_kpi`, `rotary_knob`, `sparkline`, `area_chart` (`fill_parent=true` によるレスポンシブサイズ調整が必要)

すべての `.vox` UI モジュールは、`.tsx` または `.svelte` を出力する前に、コンパイル時に 5 つのブロッキング WebIR パスを実行します:
1. **4テーマ・パレットマトリクス＆デジタル色相ゲート（`validate_palette`）:** 生のデジタル Tailwind 色相（`sky.*`、`violet.*`）、`arcane`/`glacier`/`slate`/`high-contrast` における低コントラストの組み合わせ、および `terminal_well` 外の ANSI カラーをブロックします。
2. **レイヤーとポータルの規律 (`validate_layer`, `validate_overlay`):** オーバーレイの `z` 階層の重複、位置の競合、および埋め込みペイン内のネストされた `surface_header` を拒否します。
3. **固有ボックスレイアウトとタッチターゲット（`validate_layout`）:** `900×600` のデスクトップまたは `375×812` のモバイル（`safe_area="true"`）からはみ出す折り返しなしの行、`collapse_priority` がないツールバー、および `< 44px` のインタラクティブなタッチターゲットを拒否します。
4. **コントロールの全域性と型付き IPC（`validate_totality`）:** ハンドラーやバインディングを持たない形だけの `button`/`input`/`switch` 要素、中身のない `{}` ハンドラー、型付けされていない `invoke("...")` 文字列、および境界のない `skeleton` プレースホルダーを拒否します。
5. **タイポグラフィと記号論 (`validate_typography`):** 絵文字（`icon(name="...")` を使用）、生のバッククォートや `[TODO]` ラベル、`> 2` 種類のフォントファミリー、`11px` 未満のテキスト、および面取りされていない `< 5px` のインタラクティブな角を拒否します。

## ケイパビリティスコープのデスクトップ IPC と Svelte 5 Runes プロジェクション (`v11.4`)

単一の VUV v2 `.vox` モジュールは、**React 19 + Axum**（`vox build app.vox -o dist/web`）または **Svelte 5 runes + Tauri 2 ネイティブデスクトップ IPC**（`vox build app.vox --target=svelte-ts --backend=rust-tauri -o dist/desktop`）のいずれかにコンパイルされます。サーバー／ストレージヘルパー上の静的な `@uses(...)` 宣言は最小権限の Tauri 2 `capabilities/default.json` ACL（`vox-tauri-codegen`）に直接射影され、`state`、`derived`、`@live` `Stream[T]` クエリ、`mutation(invalidates: [...])` は Svelte 5 の `$state`、`$derived`、`$props`、型付き Tauri `Channel<T>` バインディング（`vox-codegen-svelte`）にローワーリングされます：

```vox
@uses(fs)
fn storage_ready() to bool {
    return true
}

query list_tasks(filter: str) to list[str] {
    let _ready = storage_ready()
    return ["Audit VUV v2 contrast", "Verify Tauri Channel stream"]
}

mutation(invalidates: [list_tasks]) create_task(title: str) to Result[str] {
    if title is "" {
        return Error("Task title required")
    }
    return Ok(title)
}

@live
query watch_events(channel_name: str) to Stream[str] {
    return ["stream:connected"]
}

component WorkbenchDeck(items: list[str]) {
    state draft_title: str = ""
    derived has_draft = draft_title isnt ""
    view: column(gap=3) {
        surface_header() {
            heading(level=2) { "Svelte 5 + Tauri 2 Workbench" }
        }
        card(pad=4, gap=2, radius="lg") {
            row(gap=2, items="center") {
                input(placeholder="New workbench task", bind=draft_title)
                button(on_click=@cancellable fn() {
                    let _ = create_task(draft_title)
                    draft_title = ""
                }) { "Create Task" }
            }
            for item in items key=item {
                row(gap=2) {
                    text() { item }
                    badge() { if has_draft { "Drafting" } else { "Queued" } }
                }
            }
        }
    }
}
```

## 型付き `extern component` ブリッジと `vox import-ui`

既存の React または Svelte 5 コンポーネントを完全な prop 型チェック付きでブリッジするには、`extern component`（単一行のパラメータシグネチャ、`any` なし）を使用します：

```vox
extern component RomanSurfaceHeader(domainTag: str, title: str, subtitle: str, waxSealBadge: str) = "../../components/ui/RomanSurfaceHeader"

component PolicyDeckHeader(domain_tag: str, title: str, subtitle: str, wax_seal: str, cli_command: str) {
    view: column(gap="2") {
        RomanSurfaceHeader(domainTag=domain_tag, title=title, subtitle=subtitle, waxSealBadge=wax_seal)
        terminal_well(aria_label="Policy audit CLI command") {
            text(size="xs") { cli_command }
        }
    }
}
```

外部の `.tsx`、`.svelte`、または `.html` ファイルを VUV v2 `.vox` にリフトしたり（`--check` は VUV v2 エラー時に破損したファイルを書き出さずにクリーンに失敗します）、`.d.ts`/`.tsx`/`.svelte` ファイルから厳密な `extern component` 宣言を抽出したりするには:

```bash
vox import-ui path/to/Widget.tsx --out path/to/Widget.vox --check
vox import-types path/to/RomanSurfaceHeader.tsx --out path/to/header.vox
vox build app.vox --target=svelte-ts --backend=rust-tauri -o dist/workbench
```

## さらに詳しく読む

- [チュートリアル: VUV view-calls による UI 構築](../tutorials/tut-ui-integration.md)
- [Vox Axis デスクトップワークベンチ & Loquela コントロールの使い方](how-to-axis-workbench.md)
- [macOS Metal & Apple Silicon oMLX で MENS をトレーニングする](how-to-train-mens-macos-metal.md)
- [VUV v2 コンパイル時 GUI 保証 SSOT](../architecture/vuv-v2-compile-time-gui-guarantees-ssot-2026.md)
- [チャット内自動 CV フライホイールルーティング SSOT](../architecture/chat-auto-cv-flywheel-routing-ssot-2026.md)
- [動的 GUI 自動ツアー & BLAKE3 CV パイプライン](../architecture/voxlang-dynamic-gui-autotour-cv-pipeline-2026.md)
- [Svelte 5 + Tauri 2 フルスタックコード生成調査](../architecture/svelte5-tauri2-fullstack-codegen-research-2026.md)
- [GUI オーサリング構文 2026（設計の根拠）](../architecture/gui-authoring-syntax-2026.md)
- [トークンレジストリとコントラスト検証](../reference/token-system.md)
