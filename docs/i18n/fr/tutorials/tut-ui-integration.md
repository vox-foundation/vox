---
title: "Tutoriel : Construire une interface utilisateur avec les appels de vue VUV"
description: "Apprenez à créer des interfaces utilisateur modernes et réactives dans Vox à l'aide de la syntaxe d'écriture d'appels de vue (VUV) — appels de fonctions + enfants en bloc final + kwargs de style typés."
category: "Tutorials"
status: "current"
sort_order: 5
topic: "web-frontend"
domain: "gui"
authorship: "llm-assisted"
authorship_model: "claude-opus-4-6"
schema_type: "HowTo"
---
# Tutoriel : Construire une interface utilisateur avec des appels de vue VUV

<!-- kb:summary -->
Présente le développement frontend réactif dans Vox à l'aide de la syntaxe d'appel de vue (VUV) dans les déclarations `component`. Illustre les arguments nommés de style typés, la composition de composants, l'itération `.map(...)` et les conditions à l'intérieur des blocs enfants en fin d'appel, le câblage des `routes`, la liaison directe d'événements d'interface utilisateur aux gestionnaires `mutation` avec des champs d'identité de ligne `Id[T]`, ainsi que les échappatoires `raw_class`.
<!-- /kb:summary -->

> [!NOTE]
> La syntaxe JSX à chevrons (`<row>...</row>`) a été retirée au T2 2026. Toutes les vues utilisent la forme d'appel de vue VUV. Consultez [`how-to-author-views.md`](../how-to/how-to-author-views.md) pour la référence complète.

## 1. La déclaration `component`

Les composants UI de Vox sont déclarés avec le mot-clé `component`. Le corps contient l'état, les valeurs dérivées, les effets et une expression `view:` qui produit l'arbre rendu.

```vox
component Profile(name: str, bio: str) {
    view: panel(pad=6, bg="white", shadow=true, radius="lg") {
        heading(level=2, size="xl", weight="bold") { name }
        text(color="gray.600") { bio }
    }
}
```

La vue est une expression unique : un appel de vue `panel` avec deux enfants. Le style est une série d'arguments nommés typés — `pad=6`, `bg="white"`, `radius="lg"`. Le compilateur les résout en classes Tailwind.

## 2. Composition de composants

Les composants se composent en s'appelant les uns les autres. Les appelés commençant par une majuscule avec uniquement des arguments nommés deviennent automatiquement auto-fermants ; ajoutez un bloc final pour les enfants.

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

## 3. Itération et conditions

Un bloc de fin peut contenir des expressions `if`/`else`, `match` et `.map(...)`. Chacune doit produire des valeurs en forme de vue.

```vox
component UserList(users: list[str]) {
    view: list() {
        users.map(fn(user) {
            list_item(pad_y=2) { user }
        })
    }
}
```

Rendu conditionnel :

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

## 4. Liaison à la logique backend

Les gestionnaires d'événements UI appellent directement les fonctions `mutation` ou `server` sans wrappers fetch écrits à la main. Utilisez les kwargs d'événement en snake_case (`on_click`, `on_change`, `on_submit`) ; le compilateur les renomme selon la syntaxe d'événements du framework cible lors de l'émission.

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

`table` ajoute toujours sa propre clé primaire de substitution `_id`, qui n'est pas exposée en tant que source Vox
field access (`t._id` does not typecheck). Any component referencing a row's
identité, comme le gestionnaire de suppression ci-dessus, déclare un champ `Id[Task]` explicite qui n'est pas littéralement
nommé `id` (ce qui entrerait en collision avec le `_id` ajouté automatiquement et déclencherait un compilateur
avertissement dans `crates/vox-compiler/src/typeck/ast_decl_lints.rs`).

Le préfixe `attr_` sur `attr_type` est supprimé lors de l'analyse syntaxique afin que l'attribut HTML émis soit `type="checkbox"` — ce qui est nécessaire car `type` est un mot-clé Vox.

## 5. Routage

Associez les URL aux composants de niveau supérieur dans le bloc `routes { }` :

```vox
component NewsletterForm() {
    view: text() { "Subscribe" }
}

routes {
    "/" to NewsletterForm
    "/profile" to UserProfile
}
```

## 6. kwargs de style typés

Vous n'écrirez pas de chaînes de classes Tailwind dans le code source `.vox`. Le style est une série d'arguments nommés. Les plus courants :

| Kwarg | Effet |
|---|---|
| `pad`, `pad_x`, `pad_y` | marge interne |
| `bg`, `color` | arrière-plan, couleur du texte (`zinc.400` est automatiquement converti avec un tiret en `zinc-400`) |
| `radius` | rayon des coins (`xl`, `2xl`, `full`) |
| `border`, `border_color` | bordure + couleur |
| `gap` | espacement flex |
| `flex`, `shrink` | flex-1, shrink-0 |
| `case` | `upper`, `lower`, `normal` |
| `weight` | `normal`, `medium`, `semibold`, `bold` |

Les valeurs dynamiques (expressions `if`) fonctionnent directement :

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

Pour les échappements, utilisez `raw_class="…"` afin d'insérer des utilitaires Tailwind tels quels. À utiliser avec parcimonie — le contenu de `raw_class` est invisible pour le compilateur.

## 7. Compilation pour le web ou le bureau

Exécutez `vox build` pour générer soit React 19 + Axum, soit Svelte 5 runes + IPC de bureau Tauri 2 (en exécutant d'abord l'ensemble des 35 vérifications VUV v2 WebIR) :

```bash
# Default React 19 + Axum full-stack build:
vox build app.vox -o dist/web

# Svelte 5 runes + Tauri 2 native desktop build:
vox build app.vox --target svelte-ts --backend rust-tauri -o dist/desktop
```

Pour la projection ACL de capacités Tauri 2 `@uses(...)`, les liaisons `@live` `Stream[T]` `Channel<T>` et la référence des 30 primitives VUV v2, consultez [Comment créer des vues Vox](../how-to/how-to-author-views.md#capability-scoped-desktop-ipc--svelte-5-runes-projection-v114) et [`examples/golden/svelte_tauri_workbench/workbench.vox`](../../../examples/golden/svelte_tauri_workbench/workbench.vox).

---

**Prochaines étapes** :
- [Comment créer des vues Vox (référence complète VUV v2 et `vox import-ui`)](../how-to/how-to-author-views.md)
- [Utiliser Vox Axis Desktop Workbench, `oMLX` et l'auto-réparation CV en direct](../how-to/how-to-axis-workbench.md)
- [Entraîner MENS sur macOS Metal et Apple Silicon `oMLX`](../how-to/how-to-train-mens-macos-metal.md)
- [SSOT des garanties GUI à la compilation VUV v2](../architecture/vuv-v2-compile-time-gui-guarantees-ssot-2026.md)
- [SSOT du routage automatique du volant d'inertie CV dans le chat](../architecture/chat-auto-cv-flywheel-routing-ssot-2026.md)
- [Visite automatique dynamique de la GUI et pipeline CV `BLAKE3`](../architecture/voxlang-dynamic-gui-autotour-cv-pipeline-2026.md)
- [Première application](tut-first-app.md) : Appliquez ces modèles d'interface utilisateur à une liste de tâches collaborative.
- [Gestion des bases de connaissances et OpenWiki auto-réparateur](tut-knowledgebase-and-openwiki.mdx) : maintenez la documentation de l'interface utilisateur synchronisée dans les blocs délimités `openwiki:auto`.
