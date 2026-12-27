---
title: "Comment créer des vues Vox (VUV)"
description: "Guide pratique pour écrire des interfaces utilisateur dans Vox à l'aide de la syntaxe de création view-call (VUV). Couvre les primitives, les kwargs de style typés, les conditions, les composants et les échappatoires."
category: "How-To Guides"
status: "current"
training_eligible: true
training_rationale: "Canonical authoring guide for VUV — what MENS should learn to emit."
---

# Comment créer des vues Vox (VUV)

L'interface utilisateur Vox est construite avec des **appels de fonction ordinaires**. Il n'y a ni JSX, ni chaînes de classes, ni DSL de style séparé — chaque élément d'une vue est une expression Vox typée.

Ce guide est le complément pratique de [`gui-authoring-syntax-2026.md`](../architecture/gui-authoring-syntax-2026.md), qui expose la justification de la conception.

## Les trois règles

1. **Une vue est une expression.** Construite avec des appels de fonction. Même syntaxe à l'intérieur d'un `component`, dans un `let` de niveau supérieur, renvoyée par une fonction.
2. **Un bloc `{ … }` final constitue les enfants de l'appel.** Chaque expression en position d'instruction dans le bloc est un enfant.
3. **Le style repose sur des arguments nommés typés**, et non sur des chaînes de classes. Le compilateur émet du Tailwind/CSS.

## Votre première vue

```vox
component Greeting(name: str) {
    view: column(pad=4, gap=2) {
        text(size="lg", weight="bold") { "Hello, " }
        text() { name }
    }
}
```

Ce qui se passe :

- `column(pad=4, gap=2)` est une primitive. Elle s'abaisse en `<div class="flex flex-col p-4 gap-2">`.
- Enfants à l'intérieur du bloc `{ … }` : deux éléments `text`.
- `text(size="lg", weight="bold")` ajoute `text-lg font-bold` à la liste de classes émise.
- `name` (un identifiant nu) est un enfant — la valeur runtime du paramètre.

## Forme auto-fermante

Un appel de vue sans enfants n'a pas besoin d'un bloc vide. Trois formes de déclenchement sont toutes du sucre syntaxique pour un élément auto-fermant :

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

## L'ensemble des primitives

Ceux-ci sont reconnus comme des primitives UI par la couche d'abaissement. Ils émettent une balise HTML fixe ainsi qu'une liste de classes Tailwind de base, puis acceptent vos kwargs typés.

| Primitive | HTML | Notes |
|---|---|---|
| `stack`, `column` | `<div>` | flex, flex-col |
| `row` | `<div>` | flex, flex-row |
| `wrap` | `<div>` | flex, flex-wrap |
| `text` | `<p>` | accepte `size`, `weight` |
| `heading` | `<h1>`–`<h6>` | accepte `level` (1–6), `size`, `weight` |
| `link` | `<a>` | style de soulignement au survol |
| `image` | `<img>` | `src` et `alt` sont transmis comme attributs HTML |
| `button` | `<button>` | accepte `variant: "default"|"outline"|"ghost"|"destructive"`, `size: "sm"|"lg"|"icon"` |
| `panel`, `card` | `<div>` | acceptent `surface` pour les paires de tokens |
| `list`, `list_item` | `<ul>` / `<li>` | |
| `route_outlet` | `<div>` | |
| `overlay`, `toast`, `drawer`, `modal` | `<div>` | acceptent `position`, `z` |

Pour tout ce qui ne fait pas partie de l'ensemble des primitives (éléments HTML bruts comme `input`, `select`, `textarea`), la règle minuscules + arguments nommés entre en jeu et la balise passe telle quelle.

## kwargs de style universels

Toute primitive accepte ces kwargs. Les valeurs sont résolues en classes Tailwind via une table typée ; les conflits avec les valeurs par défaut de la primitive sur le même axe sont automatiquement supprimés.

| Argument(s) nommé(s) | Tailwind |
|---|---|
| `pad`, `pad_x`, `pad_y`, `pad_t`, `pad_b`, `pad_l`, `pad_r` | `p-N`, `px-N`, … |
| `mb`, `mt`, `ml`, `mr`, `mx`, `my` | `mb-N`, … |
| `w`, `h`, `min_w`, `min_h`, `max_w`, `max_h` | `w-N`, `max-w-N`, … |
| `bg`, `color` | `bg-…`, `text-…` (valeurs en forme de jeton comme `zinc.400` automatiquement converties avec un tiret en `zinc-400`) |
| `border`, `border_x`/`y`/`t`/`b`/`l`/`r`, `border_color` | `border`, `border-x-N`, `border-{color}` |
| `radius`, `radius_t`/`b`/`l`/`r`/`tl`/`tr`/`bl`/`br` | `rounded`, `rounded-tl-N`, … |
| `overflow`, `overflow_x`, `overflow_y` | `overflow-…` |
| `flex`, `shrink`, `grow` | `flex-1`, `shrink-0`, … |
| `justify`, `items`, `gap`, `gap_x`, `gap_y` | `justify-X`, `items-X`, `gap-N` |
| `tracking`, `leading`, `case`, `italic`, `font_family` | `tracking-X`, `leading-X`, `uppercase`/`lowercase`, `italic`/`not-italic`, `font-mono`/`sans`/`serif` |
| `position`, `inset`, `top`, `bottom`, `left`, `right` | `absolute`/`relative`/`fixed`, `top-N`, … |
| `shadow`, `opacity` | `shadow`, `shadow-md`, `opacity-50` |
| `raw_class` | (échappatoire — valeur transmise telle quelle) |

## Valeurs dynamiques

Les kwargs de style peuvent prendre des expressions `if`/`else`. Le compilateur les abaisse en ternaires au runtime à l'intérieur de `className` :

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

Se réduit à (en pratique) :

```text
<div className={[
    (role === "user" ? "bg-amber-700/20" : "bg-zinc-800"),
    (role === "user" ? "rounded-br-sm" : "rounded-br-2xl"),
    /* primitive base classes */
].filter(Boolean).join(" ")}>
    <p>{role}</p>
</div>
```

D'autres formes d'expression (appels de fonction, calculs complexes) sur un kwarg typé basculent en mode passthrough — corrigez le code source pour que la valeur soit un littéral ou `if`/`else`.

## Gestionnaires d'événements

Les kwargs d'événement utilisent snake_case. Le compilateur les renomme en camelCase de style React lors de l'émission :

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

Événements pris en charge : `on_click`, `on_change`, `on_input`, `on_submit`, `on_keydown`, `on_keyup`, `on_mouseenter`, `on_mouseleave`. Ajoutez-en d'autres dans [`crates/vox-codegen-ts/src/hir_emit/compat.rs`](../../../crates/vox-codegen-ts/src/hir_emit/compat.rs).

## Noms d'attributs correspondant à des mots-clés réservés

Les attributs HTML dont les noms entrent en conflit avec les mots-clés Vox (`type`, `for`, …) utilisent le préfixe `attr_` :

```vox
component KeywordAttrs() {
    state done: bool = false
    view: row(gap=2) {
        input(attr_type="checkbox", bind=done)
        label(attr_for="email") { "Email" }
    }
}
```

L'analyseur syntaxique retire `attr_` afin que le HTML émis utilise le nom d'attribut nu.

## Enfants

Chaque expression en position d'instruction dans un bloc de fin est un enfant. Les expressions peuvent être :

- **Littéraux de chaîne** — `"Hello"`.
- **Identifiants nus / accès aux champs** — `name`, `t.title`.
- **Autres appels de vue** — imbriqués.
- **Expressions `if`/`else` renvoyant des vues** — les branches doivent avoir la forme d'une vue.
- **expressions `match` renvoyant des vues** — chaque branche est une vue.
- **`tasks.map(fn(t) { … })`** — compréhensions de liste.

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

## Appel de composants React

Les cibles d'appel commençant par une majuscule + arguments nommés uniquement sont du sucre syntaxique pour une balise JSX auto-fermante. Pour appeler un composant React existant, appelez-le simplement :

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

## Échappatoires

Lorsque les kwargs typés ne couvrent pas vos besoins :

- **`raw_class="…"`** — Utilitaires Tailwind tels quels. À utiliser avec parcimonie ; tout ce qui se trouve dans `raw_class` est invisible pour le compilateur.
- **kwargs inconnus** — transmis tels quels en tant qu'attributs HTML bruts (après que la résolution kwarg-to-className n'a rien trouvé).

## Ce qui n'est PAS pris en charge

- JSX à chevrons (`<row>...</row>`) — retiré. `<` en position d'expression est une erreur d'analyse syntaxique.
- Chaînes de classe comme primitive de style — remplacées par des kwargs typés.
- Arguments positionnels dans les appels de vue — les appels de vue n'acceptent que des arguments nommés par conception.
- Attributs HTML dont le nom est un mot-clé Vox *sans* le préfixe `attr_`.

## Modèles courants

### Rendu conditionnel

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

### Style de l'onglet actif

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

### Surfaces (paire premier plan/arrière-plan)

```vox
component SurfacePanel(mine: bool, content: str) {
    view: panel(surface=if mine { "chat.user" } else { "chat.assistant" }) {
        text() { content }
    }
}
```

L'argument nommé `surface` récupère une paire premier plan/arrière-plan enregistrée depuis le registre de jetons ; le validateur VUV v2 vérifie le contraste WCAG sur l'ensemble des 4 profils de thème (`arcane`, `glacier`, `slate`, `high-contrast`) à la compilation.

## VUV v2 : vocabulaire à 30 primitives et garanties à la compilation (`v11.0`)

En plus des primitives de mise en page de base (`column`, `row`, `wrap`, `panel`, `card`, `button`, `text`, `heading`, `list`, `list_item`), VUV v2 fournit des primitives sémantiques de studio, de chrome, de superposition et de visualisation de données appliquées de manière identique sur React 19 (`Target::TypeScript`), Svelte 5 (`Target::SvelteTs`) et React Native (`vox-rn-codegen`) :

- **Espace de travail et habillage :** `app_shell`, `dock_shell`, `surface_header`, `bento_grid`, `bento_card`, `toolbar`, `scroll_col`, `terminal_well`, `empty_state`, `skeleton`
- **Contrôles et superpositions :** `switch`, `select`, `tabs`, `tab`, `dropdown_menu`, `tooltip`, `modal`, `drawer`, `toast`, `overlay`, `badge`, `icon`
- **Télémétrie et visualisation de données :** `stat_kpi`, `rotary_knob`, `sparkline`, `area_chart` (nécessite le dimensionnement réactif `fill_parent=true`)

Chaque module d'interface utilisateur `.vox` exécute cinq passes WebIR bloquantes à la compilation avant d'émettre `.tsx` ou `.svelte` :
1. **Matrice de palette à 4 thèmes et contrôle des teintes numériques (`validate_palette`) :** Bloque les teintes numériques brutes de Tailwind (`sky.*`, `violet.*`), les combinaisons à faible contraste sur `arcane`/`glacier`/`slate`/`high-contrast` et les couleurs ANSI en dehors de `terminal_well`.
2. **Discipline des couches et des portails (`validate_layer`, `validate_overlay`) :** Rejette les niveaux `z` de superposition en double, les conflits de position et les `surface_header` imbriqués dans des volets intégrés.
3. **Disposition par boîtes intrinsèques et cibles tactiles (`validate_layout`) :** Rejette les lignes sans retour à la ligne débordant d'un écran de bureau `900×600` ou d'un mobile `375×812` (`safe_area="true"`), les barres d'outils dépourvues de `collapse_priority` et les cibles tactiles interactives `< 44px`.
4. **Totalité des contrôles et IPC typé (`validate_totality`) :** Rejette les éléments `button`/`input`/`switch` de façade sans gestionnaires/liaisons, les gestionnaires `{}` vides, les chaînes `invoke("...")` non typées et les espaces réservés `skeleton` non bornés.
5. **Typographie et sémiotique (`validate_typography`) :** Rejette les émojis pictographiques (utilisez `icon(name="...")`), les libellés avec backticks bruts/`[TODO]`, `> 2` familles de polices, le texte inférieur à `11px` et les coins interactifs non biseautés `< 5px`.

## IPC de bureau limité par capacités et projection des runes Svelte 5 (`v11.4`)

Un seul module VUV v2 `.vox` se compile soit vers **React 19 + Axum** (`vox build app.vox -o dist/web`), soit vers **runes Svelte 5 + IPC de bureau natif Tauri 2** (`vox build app.vox --target=svelte-ts --backend=rust-tauri -o dist/desktop`). Les déclarations statiques `@uses(...)` sur les utilitaires serveur/stockage se projettent directement dans les ACL Tauri 2 à moindre privilège `capabilities/default.json` (`vox-tauri-codegen`), tandis que `state`, `derived`, les requêtes `@live` `Stream[T]` et `mutation(invalidates: [...])` s'abaissent en `$state`, `$derived`, `$props` de Svelte 5 et en liaisons Tauri typées `Channel<T>` (`vox-codegen-svelte`) :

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

## Ponts `extern component` typés et `vox import-ui`

Utilisez `extern component` (signature de paramètres sur une seule ligne, zéro `any`) pour relier des composants React ou Svelte 5 existants avec une vérification complète des types de props :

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

Pour convertir des fichiers externes `.tsx`, `.svelte` ou `.html` vers VUV v2 `.vox` (`--check` échoue proprement en cas d'erreurs VUV v2 sans écrire de fichiers corrompus), ou pour extraire des déclarations `extern component` strictes depuis des fichiers `.d.ts`/`.tsx`/`.svelte` :

```bash
vox import-ui path/to/Widget.tsx --out path/to/Widget.vox --check
vox import-types path/to/RomanSurfaceHeader.tsx --out path/to/header.vox
vox build app.vox --target=svelte-ts --backend=rust-tauri -o dist/workbench
```

## Pour en savoir plus

- [Tutoriel : Construire une interface utilisateur avec les appels de vue VUV](../tutorials/tut-ui-integration.md)
- [Utiliser l'atelier de bureau Vox Axis et les commandes Loquela](how-to-axis-workbench.md)
- [Entraîner MENS sur macOS Metal et Apple Silicon oMLX](how-to-train-mens-macos-metal.md)
- [SSOT des garanties GUI à la compilation de VUV v2](../architecture/vuv-v2-compile-time-gui-guarantees-ssot-2026.md)
- [SSOT de routage automatique du flywheel CV dans le chat](../architecture/chat-auto-cv-flywheel-routing-ssot-2026.md)
- [Auto-tour GUI dynamique et pipeline CV BLAKE3](../architecture/voxlang-dynamic-gui-autotour-cv-pipeline-2026.md)
- [Recherche sur la génération de code full-stack Svelte 5 + Tauri 2](../architecture/svelte5-tauri2-fullstack-codegen-research-2026.md)
- [Syntaxe de création d'interface graphique 2026 (justification de conception)](../architecture/gui-authoring-syntax-2026.md)
- [Registre de jetons et validation du contraste](../reference/token-system.md)
