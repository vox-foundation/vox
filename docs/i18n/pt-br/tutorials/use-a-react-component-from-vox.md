---
title: "Use um componente React a partir do Vox"
description: "Importe um componente ou hook externo do React (ou React Native) em um componente .vox e renderize-o — formas de importação suportadas, o que o compilador emite, CSS injetado automaticamente, orientações sobre providers e limitações atuais."
category: "Tutorials"
status: "current"
training_eligible: true
---

# Use um componente React a partir do Vox

Vox compila declarações `component` para TypeScript/React. Você pode importar um
componente ou hook React externo de qualquer pacote npm ou arquivo `.tsx` local e
renderize-o dentro de uma `view:` do Vox — ele é compilado para um import ES comum mais um JSX
tag, sem FFI nem marshaling.

## Formas de importação

```vox
import react DefaultButton from "@acme/ui/Button"                    // default
import react { Dialog, DialogContent } from "@radix-ui/react-dialog" // named
import react { Button as AcmeButton } from "@acme/ui"                // aliased
import react * as RadixDialog from "@radix-ui/react-dialog"          // namespace
```

O especificador de módulo é emitido literalmente — o Vox não faz reescrita de caminhos; seu
a resolução de `exports` do `package.json` do bundler faz o trabalho.

## Renderização

Referencie um componente importado em uma `view:` usando sintaxe de chamada. É rebaixado para um
Tag JSX:

```vox
import react { Button } from "@acme/ui"

component Page() {
  view: column() {
    Button()
  }
}
```

emite (alvo web):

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

O compilador:

- emite a importação ES uma vez (agrupada por módulo para importações nomeadas),
- renderiza `Button()` → `<Button/>` (*não* é confundido com um elemento HTML e
**não** recebe uma importação irmã espúria de `./Button`),
- repassa as props diretamente — as props são um objeto JS simples.

O mesmo funciona no alvo **React Native**: a importação é emitida e o
componente é renderizado como uma tag (o alvo RN mapeia primitivas do Vox como `column`/`text`
para `View`/`Text`, mas componentes externos passam inalterados).

## CSS e provedores necessários são tratados para bibliotecas conhecidas

Vox mantém uma tabela de bibliotecas de componentes comuns
([`external_libs.rs`](../../../crates/vox-codegen-ts/src/external_libs.rs)).
Quando você importa um, o emissor:

- **injeta automaticamente os arquivos CSS necessários.** Importar `@mantine/core` emite
`import "@mantine/core/styles.css";` para você (Mantine fornece CSS real, não
runtime CSS-in-JS).
- **emite orientações de configuração de provedor** para bibliotecas que exigem um de nível superior
provedor. Importar `@mantine/core`, `@chakra-ui/react`, `react-native-paper`,
ou `tamagui` emite um comentário lembrando você de montar `<MantineProvider>` /
`<ChakraProvider>` / `<PaperProvider>` / `<TamaguiProvider>` na raiz do seu aplicativo.

Bibliotecas headless (Radix, Headless UI, React Aria) não precisam de nenhum dos dois, e o
emissor corretamente não adiciona nada para eles.

O `vite.config.ts` gerado também define `resolve.dedupe: ["react","react-dom"]`
para que o aplicativo e a biblioteca importada compartilhem uma única cópia do React (cópias duplicadas
causar o erro "Invalid hook call" do React).

## Verificação de tipos

O Vox trata um componente importado como opaco: ele não verifica os tipos das props que você
passagem contra o `.d.ts` da biblioteca. Essa verificação é realizada pelo downstream
`tsc` contra as definições de tipo genuínas — exatamente como uma importação `.js` simples
se comportaria. Uma prop com erro de digitação aparece quando você compila o TypeScript emitido.

## Limitações atuais

- **Tags de membro de namespace não são renderizadas como elementos.** `import react * as
Dialog from "@radix-ui/react-dialog"` emite a importação de namespace, mas usar um
membro como tag (`Dialog.Root()`) é reduzido para uma expressão de chamada, não
`<Dialog.Root/>`. Para conjuntos de componentes no estilo Radix, **use a forma nomeada**
(`import react { Dialog, DialogContent } from "@radix-ui/react-dialog"`), que
renderiza como tags.
- **As dependências não são adicionadas ao `package.json` para você.** No modo app, o
`package.json` é seu para gerenciar; instale o pacote e suas dependências peer (o
comentários de orientação do provedor nomeiam os pares relevantes).

## Veja também

- [Subespecificação da Fase 5: Interoperabilidade Nativa de Componentes React / React Native](../architecture/external-frontend-interop-phase5-component-interop-subspec-2026.md)
- [Plano de Interoperabilidade de Frontend Externo (2026)](../architecture/external-frontend-interop-plan-2026.md)
