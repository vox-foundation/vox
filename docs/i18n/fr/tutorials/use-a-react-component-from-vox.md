---
title: "Utiliser un composant React depuis Vox"
description: "Importer un composant ou un hook React (ou React Native) externe dans un composant .vox et effectuer son rendu — formes d'importation prises en charge, ce que le compilateur émet, CSS injecté automatiquement, conseils concernant les providers et limitations actuelles."
category: "Tutorials"
status: "current"
training_eligible: true
---

# Utiliser un composant React depuis Vox

Vox compile les déclarations `component` en TypeScript/React. Vous pouvez importer un
composant React ou hook externe provenant de n'importe quel paquet npm ou fichier `.tsx` local et
rendez-le à l'intérieur d'une `view:` Vox — il se compile en un import ES ordinaire plus un JSX
tag, sans FFI ni marshaling.

## Formes d'importation

```vox
import react DefaultButton from "@acme/ui/Button"                    // default
import react { Dialog, DialogContent } from "@radix-ui/react-dialog" // named
import react { Button as AcmeButton } from "@acme/ui"                // aliased
import react * as RadixDialog from "@radix-ui/react-dialog"          // namespace
```

Le spécificateur de module est émis tel quel — Vox n'effectue aucune réécriture de chemin ; votre
la résolution `exports` de `package.json` par le bundler fait le travail.

## Rendu

Référencez un composant importé dans un `view:` à l'aide de la syntaxe d'appel. Cela s'abaisse en un
Balise JSX :

```vox
import react { Button } from "@acme/ui"

component Page() {
  view: column() {
    Button()
  }
}
```

émet (cible web) :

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

Le compilateur :

- émet l'import ES une seule fois (regroupé par module pour les imports nommés),
- rend `Button()` → `<Button/>` (il n'est *pas* confondu avec un élément HTML et
ne reçoit **pas** d'import frère `./Button` parasite),
- transmet les props directement — les props sont un simple objet JS.

Il en va de même sur la cible **React Native** : l'import est émis et le
composant est rendu sous forme de balise (la cible RN mappe les primitives Vox comme `column`/`text`
en `View`/`Text`, mais les composants externes passent inchangés).

## Le CSS et les fournisseurs requis sont gérés pour les bibliothèques connues

Vox maintient une table des bibliothèques de composants courantes
([`external_libs.rs`](../../../crates/vox-codegen-ts/src/external_libs.rs)).
Lorsque vous en importez un, l'émetteur :

- **injecte automatiquement les fichiers CSS requis.** Importer `@mantine/core` émet
`import "@mantine/core/styles.css";` pour vous (Mantine fournit du vrai CSS, pas
runtime CSS-in-JS).
- **émet des instructions de configuration du fournisseur** pour les bibliothèques qui imposent au niveau supérieur un
fournisseur. L'importation de `@mantine/core`, `@chakra-ui/react`, `react-native-paper`,
ou `tamagui` émet un commentaire vous rappelant de monter `<MantineProvider>` /
`<ChakraProvider>` / `<PaperProvider>` / `<TamaguiProvider>` à la racine de votre application.

Les bibliothèques headless (Radix, Headless UI, React Aria) n'ont besoin ni de l'un ni de l'autre, et le
l'émetteur n'ajoute à juste titre rien pour eux.

Le fichier `vite.config.ts` généré définit également `resolve.dedupe: ["react","react-dom"]`
afin que l'application et la bibliothèque importée partagent une seule copie de React (les copies en double
provoquer l'erreur « Invalid hook call » de React).

## Vérification de types

Vox traite un composant importé comme opaque : il ne vérifie pas le type des props que vous
réussir par rapport au `.d.ts` de la bibliothèque. Cette vérification est effectuée en aval par le
`tsc` par rapport aux véritables définitions de types — exactement comme un simple import `.js`
se comporterait. Une prop mal orthographiée apparaît lorsque vous compilez le TypeScript émis.

## Limitations actuelles

- **Les balises de membres d'espace de noms ne sont pas rendues en tant qu'éléments.** `import react * as
Dialog from "@radix-ui/react-dialog"` émet l'import d'espace de noms, mais utiliser un
membre en tant que balise (`Dialog.Root()`) est abaissé en une expression d'appel, et non
`<Dialog.Root/>`. Pour les ensembles de composants de style Radix, **utilisez la forme nommée**
(`import react { Dialog, DialogContent } from "@radix-ui/react-dialog"`), qui
s'affiche sous forme de balises.
- **Les dépendances ne sont pas ajoutées à `package.json` à votre place.** En mode application, le
`package.json` vous appartient ; installez le paquet et ses dépendances paires (le
les commentaires d'orientation relatifs au fournisseur nomment les pairs pertinents).

## Voir aussi

- [Sous-spécification de la phase 5 : Interopérabilité native des composants React / React Native](../architecture/external-frontend-interop-phase5-component-interop-subspec-2026.md)
- [Plan d'interopérabilité du frontend externe (2026)](../architecture/external-frontend-interop-plan-2026.md)
