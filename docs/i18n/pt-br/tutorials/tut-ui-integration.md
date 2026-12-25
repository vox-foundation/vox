---
title: "Tutorial: Construindo UI com view-calls do VUV"
description: "Aprenda a criar UIs modernas e reativas em Vox usando a sintaxe de autoria view-call (VUV) — chamadas de função + filhos em bloco final + kwargs de estilo tipados."
category: "Tutorials"
status: "current"
sort_order: 5
topic: "web-frontend"
domain: "gui"
authorship: "llm-assisted"
authorship_model: "claude-opus-4-6"
schema_type: "HowTo"
---
# Tutorial: Construindo UI com view-calls do VUV

<!-- kb:summary -->
Apresenta a criação de frontend reativo no Vox usando a sintaxe view-call (VUV) dentro de declarações `component`. Demonstra argumentos nomeados de estilo tipados, composição de componentes, iteração com `.map(...)` e condicionais dentro de blocos filhos finais, conexão de `routes`, vinculação direta de eventos de UI a handlers `mutation` com campos de identidade de linha `Id[T]` e válvulas de escape `raw_class`.
<!-- /kb:summary -->

> [!NOTE]
> O JSX com colchetes angulares (`<row>...</row>`) foi descontinuado em 2026-Q2. Todas as views usam a forma de chamada de view do VUV. Consulte [`how-to-author-views.md`](../how-to/how-to-author-views.md) para obter a referência completa.

## 1. A declaração `component`

Os componentes de UI do Vox são declarados com a palavra-chave `component`. O corpo contém estado, valores derivados, efeitos e uma expressão `view:` que produz a árvore renderizada.

```vox
component Profile(name: str, bio: str) {
    view: panel(pad=6, bg="white", shadow=true, radius="lg") {
        heading(level=2, size="xl", weight="bold") { name }
        text(color="gray.600") { bio }
    }
}
```

A view é uma única expressão: uma chamada de view `panel` com dois filhos. O estilo é uma série de argumentos nomeados tipados — `pad=6`, `bg="white"`, `radius="lg"`. O compilador resolve esses argumentos em classes Tailwind.

## 2. Compondo componentes

Os componentes se compõem chamando uns aos outros. Chamadas com inicial maiúscula e apenas argumentos nomeados tornam-se autofecháveis automaticamente; adicione um bloco ao final para os filhos.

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

## 3. Iteração e condicionais

Um bloco final pode conter expressões `if`/`else`, `match` e `.map(...)`. Cada uma deve produzir valores com formato de view.

```vox
component UserList(users: list[str]) {
    view: list() {
        users.map(fn(user) {
            list_item(pad_y=2) { user }
        })
    }
}
```

Renderização condicional:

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

## 4. Vinculação à lógica de backend

Os manipuladores de eventos da UI chamam funções `mutation` ou `server` diretamente, sem wrappers de fetch escritos manualmente. Use kwargs de evento em snake_case (`on_click`, `on_change`, `on_submit`); o compilador os renomeia para a sintaxe de eventos do framework de destino na emissão.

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

`table` sempre adiciona sua própria chave primária substituta `_id`, que não é exposta como uma fonte Vox
acesso a campo (`t._id` não passa na verificação de tipos). Qualquer componente que referencie de uma linha
identidade, como o handler de exclusão acima, declara um campo `Id[Task]` explícito não literalmente
com o nome `id` (o que colidiria com o `_id` adicionado automaticamente e dispararia um compilador
aviso em `crates/vox-compiler/src/typeck/ast_decl_lints.rs`).

O prefixo `attr_` em `attr_type` é removido em tempo de análise sintática para que o atributo HTML emitido seja `type="checkbox"` — necessário porque `type` é uma palavra-chave do Vox.

## 5. Roteamento

Mapeie URLs para componentes de nível superior no bloco `routes { }`:

```vox
component NewsletterForm() {
    view: text() { "Subscribe" }
}

routes {
    "/" to NewsletterForm
    "/profile" to UserProfile
}
```

## 6. Kwargs de estilo tipados

Você não escreverá strings de classes do Tailwind no código-fonte `.vox`. O estilo é uma série de argumentos nomeados. Os mais comuns:

| Kwarg | Efeito |
|---|---|
| `pad`, `pad_x`, `pad_y` | preenchimento |
| `bg`, `color` | fundo, cor do texto (`zinc.400` é convertido automaticamente para `zinc-400`, com hífen) |
| `radius` | raio do canto (`xl`, `2xl`, `full`) |
| `border`, `border_color` | borda + cor |
| `gap` | espaçamento flex |
| `flex`, `shrink` | flex-1, shrink-0 |
| `case` | `upper`, `lower`, `normal` |
| `weight` | `normal`, `medium`, `semibold`, `bold` |

Valores dinâmicos (expressões `if`) funcionam diretamente:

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

Para escapes, use `raw_class="…"` para inserir utilitários do Tailwind literalmente. Use com moderação — o conteúdo de `raw_class` é invisível para o compilador.

## 7. Compilando para web ou desktop

Execute `vox build` para emitir React 19 + Axum ou Svelte 5 runes + IPC para desktop Tauri 2 (executando primeiro todas as 35 verificações WebIR do VUV v2):

```bash
# Default React 19 + Axum full-stack build:
vox build app.vox -o dist/web

# Svelte 5 runes + Tauri 2 native desktop build:
vox build app.vox --target svelte-ts --backend rust-tauri -o dist/desktop
```

Para a projeção de ACL de capacidades do Tauri 2 com `@uses(...)`, vinculações `@live` `Stream[T]` `Channel<T>` e a referência de 30 primitivas do VUV v2, consulte [Como criar views do Vox](../how-to/how-to-author-views.md#capability-scoped-desktop-ipc--svelte-5-runes-projection-v114) e [`examples/golden/svelte_tauri_workbench/workbench.vox`](../../../examples/golden/svelte_tauri_workbench/workbench.vox).

---

**Próximos passos**:
- [Como criar views do Vox (referência completa do VUV v2 e `vox import-ui`)](../how-to/how-to-author-views.md)
- [Usando o Vox Axis Desktop Workbench, `oMLX` e Autorreparo de CV ao Vivo](../how-to/how-to-axis-workbench.md)
- [Treinar MENS no macOS Metal e Apple Silicon `oMLX`](../how-to/how-to-train-mens-macos-metal.md)
- [SSOT de Garantias de GUI em Tempo de Compilação do VUV v2](../architecture/vuv-v2-compile-time-gui-guarantees-ssot-2026.md)
- [SSOT de roteamento automático do flywheel de CV no chat](../architecture/chat-auto-cv-flywheel-routing-ssot-2026.md)
- [Auto-Tour Dinâmico de GUI & Pipeline de CV `BLAKE3`](../architecture/voxlang-dynamic-gui-autotour-cv-pipeline-2026.md)
- [Primeiro App](tut-first-app.md): Aplique esses padrões de UI a uma lista de tarefas colaborativa.
- [Gerenciando bases de conhecimento e OpenWiki com autorrecuperação](tut-knowledgebase-and-openwiki.mdx): Mantenha a documentação da superfície de UI sincronizada dentro dos delimitadores `openwiki:auto`.
