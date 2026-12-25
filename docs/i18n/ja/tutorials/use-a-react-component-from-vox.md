---
title: "Vox から React コンポーネントを使用する"
description: "外部の React（または React Native）コンポーネントやフックを .vox コンポーネントにインポートしてレンダリングする方法 — サポートされるインポート形式、コンパイラが出力する内容、自動注入される CSS、プロバイダに関するガイダンス、および現在の制限事項。"
category: "Tutorials"
status: "current"
training_eligible: true
---

# VoxからReactコンポーネントを使用する

Vox は `component` 宣言を TypeScript/React にコンパイルします。次をインポートできます
任意のnpmパッケージまたはローカルの`.tsx`ファイルからの外部Reactコンポーネントやフック、および
Vox の `view:` 内でレンダリングします — 通常の ES import と JSX にコンパイルされます
タグ（FFI やマーシャリングなし）。

## インポート形式

```vox
import react DefaultButton from "@acme/ui/Button"                    // default
import react { Dialog, DialogContent } from "@radix-ui/react-dialog" // named
import react { Button as AcmeButton } from "@acme/ui"                // aliased
import react * as RadixDialog from "@radix-ui/react-dialog"          // namespace
```

モジュール指定子はそのまま出力されます — Vox はパスの書き換えを行いません。あなたの
バンドラーの `package.json` の `exports` 解決がその処理を行います。

## レンダリング

呼び出し構文を使用して `view:` 内でインポートされたコンポーネントを参照します。ローワリング先は
JSX タグ:

```vox
import react { Button } from "@acme/ui"

component Page() {
  view: column() {
    Button()
  }
}
```

出力 (Web ターゲット):

```tsx
import { Button } from "@acme/ui";

export function Page(): React.ReactElement {
  return (
    <div>
      <Button />
    </div>
  );
}
```

コンパイラ:

- ESインポートを1回だけ出力し（名前付きインポートはモジュールごとにグループ化）、
- `Button()` → `<Button/>` とレンダリングします（HTML 要素と誤認*されず*、
余計な兄弟 `./Button` インポートが追加され**ない**）、
- props をそのまま渡します — props はプレーンな JS オブジェクトです。

**React Native** ターゲットでも同様に動作します：インポートが出力され、
コンポーネントはタグとしてレンダリングされます (RN ターゲットは `column`/`text` のような Vox プリミティブを
`View`/`Text` に、ただし外部コンポーネントは変更されずにそのまま通過します）。

## 既知のライブラリに必要な CSS とプロバイダーは処理されます

Voxは一般的なコンポーネントライブラリのテーブルを保持しています
（[`external_libs.rs`](../../../crates/vox-codegen-ts/src/external_libs.rs)）。
1つインポートすると、エミッタは：

- **必要な CSS ファイルを自動注入します。** `@mantine/core` をインポートすると以下が出力されます
`import "@mantine/core/styles.css";` をあなたの代わりに（Mantine は実際の CSS を同梱しており、
ランタイム CSS-in-JS）。
- **プロバイダーのセットアップガイダンスを出力** — トップレベルの
プロバイダー。`@mantine/core`、`@chakra-ui/react`、`react-native-paper` をインポート、
または `tamagui` は次をマウントするよう促すコメントを出力します: `<MantineProvider>` /
アプリのルートに `<ChakraProvider>` / `<PaperProvider>` / `<TamaguiProvider>` を配置します。

ヘッドレスライブラリ（Radix、Headless UI、React Aria）はどちらも必要とせず、
エミッターはそれらに対して正しく何も追加しません。

スキャフォールドされた `vite.config.ts` では `resolve.dedupe: ["react","react-dom"]` も設定されます
これにより、アプリとインポートされたライブラリが単一の React のコピーを共有するようになります（重複したコピー
Reactの"Invalid hook call"エラーを引き起こします)。

## 型チェック

Vox はインポートされたコンポーネントを不透明なものとして扱います。props の型チェックは行いません
ライブラリの `.d.ts` に対してパスします。そのチェックを実行するのは下流の
本物の型定義に対する `tsc` — 通常の `.js` インポートとまったく同じように
動作します。prop のスペルミスは、出力された TypeScript をビルドするときに表面化します。

## 現在の制限事項

- **名前空間メンバーのタグは要素としてレンダリングされません。** `import react * as
Dialog from "@radix-ui/react-dialog"` は名前空間インポートを出力しますが、
タグとしてのメンバー (`Dialog.Root()`) は呼び出し式にローワリングされ、以下ではありません
`<Dialog.Root/>`。Radix スタイルのコンポーネントセットでは、**名前付き形式を使用してください**
（`import react { Dialog, DialogContent } from "@radix-ui/react-dialog"`）、これは
タグとしてレンダリングされます。
- **依存関係は自動で `package.json` に追加されません。** アプリモードでは
`package.json` はあなたが管理します。パッケージとその peer 依存関係をインストールしてください（
プロバイダーガイダンスのコメントは関連するピアを明記しています）。

## 関連項目

- [フェーズ 5 サブ仕様: ネイティブ React / React Native コンポーネント相互運用](../architecture/external-frontend-interop-phase5-component-interop-subspec-2026.md)
- [外部フロントエンド相互運用計画 (2026)](../architecture/external-frontend-interop-plan-2026.md)
