---
title: "在 Vox 中使用 React 组件"
description: "将外部 React（或 React Native）组件或 Hook 导入到 .vox 组件中并渲染——支持的导入形式、编译器输出的内容、自动注入的 CSS、Provider 指南以及当前限制。"
category: "Tutorials"
status: "current"
training_eligible: true
---

# 在 Vox 中使用 React 组件

Vox 将 `component` 声明编译为 TypeScript/React。你可以导入一个
来自任何 npm 包或本地 `.tsx` 文件的外部 React 组件或 Hook，并
在 Vox `view:` 中渲染它——它会编译为一个普通的 ES 导入加上一个 JSX
标签，无需 FFI 或编组。

## 导入形式

```vox
import react DefaultButton from "@acme/ui/Button"                    // default
import react { Dialog, DialogContent } from "@radix-ui/react-dialog" // named
import react { Button as AcmeButton } from "@acme/ui"                // aliased
import react * as RadixDialog from "@radix-ui/react-dialog"          // namespace
```

模块说明符会按原样输出——Vox 不执行路径重写；你的
打包工具的 `package.json` `exports` 解析会完成这项工作。

## 渲染

在 `view:` 中使用调用语法引用已导入的组件。它会降低为一个
JSX 标签：

```vox
import react { Button } from "@acme/ui"

component Page() {
  view: column() {
    Button()
  }
}
```

输出（Web 目标）：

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

编译器：

- 仅输出一次 ES 导入（命名导入按模块分组），
- 渲染 `Button()` → `<Button/>`（它*不会*被误认为是 HTML 元素，并且
**不会**得到虚假的同级 `./Button` 导入），
- 直接透传 props——props 是普通的 JS 对象。

在 **React Native** 目标上同样适用：会发出导入，并且
组件渲染为标签（RN 目标映射 Vox 原语，如 `column`/`text`
为 `View`/`Text`，但外部组件会原样透传）。

## 已为已知库处理所需的 CSS 和 Provider

Vox 维护一张常用组件库表
（[`external_libs.rs`](../../../crates/vox-codegen-ts/src/external_libs.rs)）。
当你导入一个时，发射器会：

- **自动注入所需的 CSS 文件。**导入 `@mantine/core` 会输出
为您 `import "@mantine/core/styles.css";`（Mantine 提供的是真正的 CSS，而非
运行时 CSS-in-JS）。
- **输出 Provider 设置指南**，用于强制要求顶层
提供程序。导入 `@mantine/core`、`@chakra-ui/react`、`react-native-paper`，
或 `tamagui` 会输出一条注释，提醒你挂载 `<MantineProvider>` /
`<ChakraProvider>` / `<PaperProvider>` / `<TamaguiProvider>` 位于应用根部。

无头库（Radix、Headless UI、React Aria）两者都不需要，而
发射器正确地没有为它们添加任何内容。

脚手架生成的 `vite.config.ts` 也设置了 `resolve.dedupe: ["react","react-dom"]`
以便应用和导入的库共享同一份 React 副本（重复副本
导致 React 的 "Invalid hook call" 错误）。

## 类型检查

Vox 将导入的组件视为不透明：它不会对你……的 props 进行类型检查
通过针对该库 `.d.ts` 的检查。该检查由下游
针对真实类型定义的 `tsc`——完全如同普通的 `.js` 导入


## 当前限制

- **命名空间成员标签不会被渲染为元素。** `import react * as
Dialog from "@radix-ui/react-dialog"` 会输出命名空间导入，但使用
成员作为标签（`Dialog.Root()`）会降级为调用表达式，而不是
`<Dialog.Root/>`。对于 Radix 风格的组件集，**使用命名形式**
（`import react { Dialog, DialogContent } from "@radix-ui/react-dialog"`），这
渲染为标签。
- **依赖项不会为你添加到 `package.json` 中。** 在应用模式下，
`package.json` 由你自行维护；安装该包及其对等依赖（
提供方指引注释会指明相关的对等方）。

## 另请参阅

- [第 5 阶段子规范：原生 React / React Native 组件互操作](../architecture/external-frontend-interop-phase5-component-interop-subspec-2026.md)
- [外部前端互操作计划 (2026)](../architecture/external-frontend-interop-plan-2026.md)
