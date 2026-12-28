---
title: "Eine React-Komponente aus Vox verwenden"
description: "Eine externe React- (oder React-Native-)Komponente oder einen Hook in eine .vox-Komponente importieren und rendern — unterstützte Importformen, was der Compiler erzeugt, automatisch injiziertes CSS, Hinweise zu Providern und aktuelle Einschränkungen."
category: "Tutorials"
status: "current"
training_eligible: true
---

# Eine React-Komponente aus Vox verwenden

Vox kompiliert `component`-Deklarationen nach TypeScript/React. Sie können ein
externe React-Komponente oder Hook aus einem beliebigen npm-Paket oder einer lokalen `.tsx`-Datei und
rendere es in einer Vox-`view:` — es wird zu einem gewöhnlichen ES-Import plus einem JSX kompiliert
Tag, ohne FFI oder Marshaling.

## Importformen

```vox
import react DefaultButton from "@acme/ui/Button"                    // default
import react { Dialog, DialogContent } from "@radix-ui/react-dialog" // named
import react { Button as AcmeButton } from "@acme/ui"                // aliased
import react * as RadixDialog from "@radix-ui/react-dialog"          // namespace
```

Der Modulspezifizierer wird unverändert ausgegeben — Vox schreibt keine Pfade um; Ihr
die `exports`-Auflösung in der `package.json` des Bundlers übernimmt die Arbeit.

## Rendering

Referenzieren Sie eine importierte Komponente in einem `view:` mithilfe der Aufrufsyntax. Es wird abgesenkt zu einem
JSX-Tag:

```vox
import react { Button } from "@acme/ui"

component Page() {
  view: column() {
    Button()
  }
}
```

erzeugt (Web-Ziel):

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

Der Compiler:

- gibt den ES-Import einmal aus (für benannte Imports pro Modul gruppiert),
- rendert `Button()` → `<Button/>` (es wird *nicht* mit einem HTML-Element verwechselt und
erhält **keinen** fälschlichen benachbarten `./Button`-Import),
- reicht Props direkt durch — Props sind ein einfaches JS-Objekt.

Dasselbe funktioniert beim **React Native**-Ziel: Der Import wird ausgegeben und der
Komponente wird als Tag gerendert (das RN-Ziel bildet Vox-Primitive wie `column`/`text`
zu `View`/`Text`, aber externe Komponenten werden unverändert durchgereicht).

## Erforderliches CSS und Provider werden für bekannte Bibliotheken übernommen

Vox führt eine Tabelle gängiger Komponentenbibliotheken
([`external_libs.rs`](../../../crates/vox-codegen-ts/src/external_libs.rs)).


- **injiziert automatisch erforderliche CSS-Dateien.** Das Importieren von `@mantine/core` erzeugt
`import "@mantine/core/styles.css";` für dich (Mantine liefert echtes CSS aus, nicht
Laufzeit-CSS-in-JS).

Provider. Das Importieren von `@mantine/core`, `@chakra-ui/react`, `react-native-paper`,
oder `tamagui` gibt einen Kommentar aus, der daran erinnert, `<MantineProvider>` einzubinden /
`<ChakraProvider>` / `<PaperProvider>` / `<TamaguiProvider>` im Root Ihrer App.

Headless-Bibliotheken (Radix, Headless UI, React Aria) benötigen keines von beidem, und die
Emitter fügt korrekterweise nichts für sie hinzu.

Die per Scaffolding erstellte `vite.config.ts` setzt außerdem `resolve.dedupe: ["react","react-dom"]`
damit die App und die importierte Bibliothek eine einzige React-Kopie gemeinsam nutzen (doppelte Kopien
Reacts Fehler "Invalid hook call" verursachen).

## Typprüfung

Vox behandelt eine importierte Komponente als opak: Es führt keine Typprüfung für die Props durch, die du
gegen die `.d.ts` der Bibliothek bestehen. Diese Prüfung wird vom nachgelagerten
`tsc` gegen die echten Typdefinitionen — genau wie ein einfacher `.js`-Import
verhalten würde. Eine falsch geschriebene Prop zeigt sich beim Erstellen des ausgegebenen TypeScript.

## Aktuelle Einschränkungen

- **Namespace-Member-Tags werden nicht als Elemente gerendert.** `import react * as
Dialog from "@radix-ui/react-dialog"` erzeugt den Namespace-Import, aber die Verwendung eines
Member als Tag (`Dialog.Root()`) wird zu einem Aufrufausdruck abgesenkt, nicht
`<Dialog.Root/>`. Für Komponentensätze im Radix-Stil **verwenden Sie die benannte Form**
(`import react { Dialog, DialogContent } from "@radix-ui/react-dialog"`), was
wird als Tags gerendert.
- **Abhängigkeiten werden nicht automatisch zu `package.json` hinzugefügt.** Im App-Modus
`package.json` verwalten Sie selbst; installieren Sie das Paket und seine Peers (die
Kommentare mit Provider-Hinweisen nennen die relevanten Peers).

## Siehe auch

- [Phase-5-Teilspezifikation: Native React-/React-Native-Komponenten-Interop](../architecture/external-frontend-interop-phase5-component-interop-subspec-2026.md)
- [Externer Frontend-Interop-Plan (2026)](../architecture/external-frontend-interop-plan-2026.md)
