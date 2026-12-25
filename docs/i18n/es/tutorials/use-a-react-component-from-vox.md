---
title: "Usar un componente de React desde Vox"
description: "Importa un componente o hook externo de React (o React Native) en un componente .vox y renderízalo: formas de importación admitidas, qué emite el compilador, CSS inyectado automáticamente, guía sobre proveedores y limitaciones actuales."
category: "Tutorials"
status: "current"
training_eligible: true
---

# Usar un componente de React desde Vox

Vox compila las declaraciones `component` a TypeScript/React. Puedes importar un
componente o hook externo de React proveniente de cualquier paquete npm o archivo `.tsx` local y
renderízalo dentro de un `view:` de Vox — se compila a una importación ES normal más un JSX
etiqueta, sin FFI ni marshaling.

## Formas de importación

```vox
import react DefaultButton from "@acme/ui/Button"                    // default
import react { Dialog, DialogContent } from "@radix-ui/react-dialog" // named
import react { Button as AcmeButton } from "@acme/ui"                // aliased
import react * as RadixDialog from "@radix-ui/react-dialog"          // namespace
```

El especificador de módulo se emite literalmente — Vox no realiza reescritura de rutas; tu
la resolución del empaquetador de `exports` en `package.json` hace el trabajo.

## Renderizado

Haz referencia a un componente importado en una `view:` usando sintaxis de llamada. Se reduce a un
Etiqueta JSX:

```vox
import react { Button } from "@acme/ui"

component Page() {
  view: column() {
    Button()
  }
}
```

emite (objetivo web):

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

El compilador:

- emite la importación de ES una sola vez (agrupada por módulo para las importaciones con nombre),
- renderiza `Button()` → `<Button/>` (*no* se confunde con un elemento HTML y
**no** recibe una importación hermana espuria de `./Button`),
- pasa las props directamente — las props son un objeto JS plano.

Lo mismo funciona en el destino **React Native**: se emite la importación y el
componente se renderiza como una etiqueta (el destino RN asigna primitivas de Vox como `column`/`text`
a `View`/`Text`, pero los componentes externos pasan sin cambios).

## El CSS y los proveedores necesarios se gestionan para las bibliotecas conocidas

Vox mantiene una tabla de bibliotecas de componentes comunes
([`external_libs.rs`](../../../crates/vox-codegen-ts/src/external_libs.rs)).
Al importar uno, el emisor:

- **inyecta automáticamente los archivos CSS necesarios.** Importar `@mantine/core` emite
`import "@mantine/core/styles.css";` por ti (Mantine incluye CSS real, no
CSS-in-JS en entorno de ejecución).
- **emite orientación de configuración del proveedor** para bibliotecas que exigen, a nivel superior, un
proveedor. Importar `@mantine/core`, `@chakra-ui/react`, `react-native-paper`,
o `tamagui` emite un comentario que te recuerda montar `<MantineProvider>` /
`<ChakraProvider>` / `<PaperProvider>` / `<TamaguiProvider>` en la raíz de tu aplicación.

Las bibliotecas headless (Radix, Headless UI, React Aria) no necesitan ninguno de los dos, y el
el emisor correctamente no agrega nada para ellos.

El archivo `vite.config.ts` generado también establece `resolve.dedupe: ["react","react-dom"]`
para que la aplicación y la biblioteca importada compartan una única copia de React (copias duplicadas
causar el error "Invalid hook call" de React).

## Comprobación de tipos

Vox trata un componente importado como opaco: no comprueba los tipos de las props que
pasada contra el `.d.ts` de la biblioteca. Esa comprobación la realiza el posterior
`tsc` contra las definiciones de tipos genuinas — exactamente como una importación simple de `.js`
se comportaría. Una prop mal escrita se detecta cuando compilas el TypeScript emitido.

## Limitaciones actuales

- **Las etiquetas de miembros de espacio de nombres no se renderizan como elementos.** `import react * as
Dialog from "@radix-ui/react-dialog"` emite la importación de espacio de nombres, pero usar un
miembro como etiqueta (`Dialog.Root()`) se reduce a una expresión de llamada, no
`<Dialog.Root/>`. Para conjuntos de componentes de estilo Radix, **use la forma nombrada**
(`import react { Dialog, DialogContent } from "@radix-ui/react-dialog"`), que
se renderiza como etiquetas.
- **Las dependencias no se añaden a `package.json` por ti.** En el modo de aplicación, el
`package.json` te pertenece; instala el paquete y sus dependencias pares (el
los comentarios de orientación de proveedores nombran los pares relevantes).

## Véase también

- [Subespecificación de la fase 5: interoperabilidad nativa de componentes de React / React Native](../architecture/external-frontend-interop-phase5-component-interop-subspec-2026.md)
- [Plan de interoperabilidad de frontend externo (2026)](../architecture/external-frontend-interop-plan-2026.md)
