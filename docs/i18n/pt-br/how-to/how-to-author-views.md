---
title: "Como criar views do Vox (VUV)"
description: "Guia prático para escrever UI em Vox usando a sintaxe de autoria view-call (VUV). Abrange primitivas, kwargs de estilo tipados, condicionais, componentes e válvulas de escape."
category: "How-To Guides"
status: "current"
training_eligible: true
training_rationale: "Canonical authoring guide for VUV — what MENS should learn to emit."
---

# Como criar views do Vox (VUV)

A UI do Vox é construída com **chamadas de função comuns**. Não há JSX, nem strings de classe, nem uma DSL de estilização separada — cada parte de uma view é uma expressão tipada do Vox.

Este guia é o complemento prático de [`gui-authoring-syntax-2026.md`](../architecture/gui-authoring-syntax-2026.md), que apresenta a justificativa de design.

## As três regras

1. **Uma view é uma expressão.** Construída com chamadas de função. A mesma sintaxe dentro de um `component`, em um `let` de nível superior, retornada de uma função.
2. **Um bloco `{ … }` ao final representa os filhos da chamada.** Cada expressão em posição de instrução no bloco é um filho.
3. **O estilo consiste em argumentos nomeados tipados**, não strings de classe. O compilador emite Tailwind/CSS.

## Sua primeira visualização

```vox
component Greeting(name: str) {
    view: column(pad=4, gap=2) {
        text(size="lg", weight="bold") { "Hello, " }
        text() { name }
    }
}
```

O que está acontecendo:

- `column(pad=4, gap=2)` é uma primitiva. Ela é reduzida para `<div class="flex flex-col p-4 gap-2">`.
- Filhos dentro do bloco `{ … }`: dois elementos `text`.
- `text(size="lg", weight="bold")` adiciona `text-lg font-bold` à lista de classes emitida.
- `name` (um identificador puro) é um filho — o valor em runtime do parâmetro.

## Forma de autofechamento

Uma chamada de view sem filhos não precisa de um bloco vazio. Três formas de gatilho funcionam todas como açúcar sintático para um elemento de autofechamento:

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

## O conjunto de primitivas

Estes são reconhecidos como primitivas de UI pela camada de lowering. Eles emitem uma tag HTML fixa mais uma lista base de classes Tailwind e, em seguida, aceitam seus kwargs tipados.

| Primitiva | HTML | Notas |
|---|---|---|
| `stack`, `column` | `<div>` | flex, flex-col |
| `row` | `<div>` | flex, flex-row |
| `wrap` | `<div>` | flex, flex-wrap |
| `text` | `<p>` | aceita `size`, `weight` |
| `heading` | `<h1>`–`<h6>` | aceita `level` (1–6), `size`, `weight` |
| `link` | `<a>` | estilo de sublinhado ao passar o mouse |
| `image` | `<img>` | `src` e `alt` passam diretamente como atributos HTML |
| `button` | `<button>` | aceita `variant: "default"|"outline"|"ghost"|"destructive"`, `size: "sm"|"lg"|"icon"` |
| `panel`, `card` | `<div>` | aceitam `surface` para pares de tokens |
| `list`, `list_item` | `<ul>` / `<li>` | |
| `route_outlet` | `<div>` | |
| `overlay`, `toast`, `drawer`, `modal` | `<div>` | aceitam `position`, `z` |

Para qualquer coisa que não esteja no conjunto de primitivos (elementos HTML brutos como `input`, `select`, `textarea`), a regra de minúsculas + argumentos nomeados entra em ação e a tag é repassada literalmente.

## Kwargs de estilo universais

Qualquer primitiva aceita estes kwargs. Os valores são resolvidos para classes Tailwind por meio de uma tabela tipada; conflitos com os padrões da primitiva no mesmo eixo são suprimidos automaticamente.

| Kwarg(s) | Tailwind |
|---|---|
| `pad`, `pad_x`, `pad_y`, `pad_t`, `pad_b`, `pad_l`, `pad_r` | `p-N`, `px-N`, … |
| `mb`, `mt`, `ml`, `mr`, `mx`, `my` | `mb-N`, … |
| `w`, `h`, `min_w`, `min_h`, `max_w`, `max_h` | `w-N`, `max-w-N`, … |
| `bg`, `color` | `bg-…`, `text-…` (valores em formato de token como `zinc.400` são convertidos automaticamente com hífen para `zinc-400`) |
| `border`, `border_x`/`y`/`t`/`b`/`l`/`r`, `border_color` | `border`, `border-x-N`, `border-{color}` |
| `radius`, `radius_t`/`b`/`l`/`r`/`tl`/`tr`/`bl`/`br` | `rounded`, `rounded-tl-N`, … |
| `overflow`, `overflow_x`, `overflow_y` | `overflow-…` |
| `flex`, `shrink`, `grow` | `flex-1`, `shrink-0`, … |
| `justify`, `items`, `gap`, `gap_x`, `gap_y` | `justify-X`, `items-X`, `gap-N` |
| `tracking`, `leading`, `case`, `italic`, `font_family` | `tracking-X`, `leading-X`, `uppercase`/`lowercase`, `italic`/`not-italic`, `font-mono`/`sans`/`serif` |
| `position`, `inset`, `top`, `bottom`, `left`, `right` | `absolute`/`relative`/`fixed`, `top-N`, … |
| `shadow`, `opacity` | `shadow`, `shadow-md`, `opacity-50` |
| `raw_class` | (válvula de escape — o valor é repassado literalmente) |

## Valores dinâmicos

Os kwargs de estilo podem receber expressões `if`/`else`. O compilador as reduz para ternários de runtime dentro de `className`:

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

Reduz para (na prática):

```text
<div className={[
    (role === "user" ? "bg-amber-700/20" : "bg-zinc-800"),
    (role === "user" ? "rounded-br-sm" : "rounded-br-2xl"),
    /* primitive base classes */
].filter(Boolean).join(" ")}>
    <p>{role}</p>
</div>
```

Outras formas de expressão (chamadas de função, cálculos complexos) em um kwarg tipado recaem em passthrough — corrija o código-fonte para que o valor seja um literal ou `if`/`else`.

## Manipuladores de eventos

Os kwargs de evento usam snake_case. O compilador renomeia para camelCase no estilo React na emissão:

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

Eventos suportados: `on_click`, `on_change`, `on_input`, `on_submit`, `on_keydown`, `on_keyup`, `on_mouseenter`, `on_mouseleave`. Adicione mais em [`crates/vox-codegen-ts/src/hir_emit/compat.rs`](../../../crates/vox-codegen-ts/src/hir_emit/compat.rs).

## Nomes de atributos com palavras-chave reservadas

Atributos HTML cujos nomes colidem com palavras-chave do Vox (`type`, `for`, …) usam o prefixo `attr_`:

```vox
component KeywordAttrs() {
    state done: bool = false
    view: row(gap=2) {
        input(attr_type="checkbox", bind=done)
        label(attr_for="email") { "Email" }
    }
}
```

O parser remove `attr_` para que o HTML emitido use apenas o nome do atributo.

## Filhos

Cada expressão em posição de instrução dentro de um bloco final é um filho. As expressões podem ser:

- **Literais de string** — `"Hello"`.
- **Identificadores simples / acesso a campos** — `name`, `t.title`.
- **Outras chamadas de view** — aninhadas.
- **expressões `if`/`else` que retornam views** — os ramos devem ter formato de view.
- **expressões `match` que retornam views** — cada ramo é uma view.
- **`tasks.map(fn(t) { … })`** — compreensões de lista.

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

## Chamando componentes React

Alvos de chamada com inicial maiúscula + argumentos apenas nomeados são açúcar sintático para JSX de fechamento automático. Para chamar um componente React existente, basta chamá-lo:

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

## Válvulas de escape

Quando kwargs tipados não cobrem o que você precisa:

- **`raw_class="…"`** — Utilitários Tailwind literais. Use com moderação; tudo em `raw_class` é invisível para o compilador.
- **Kwargs desconhecidos** — são repassados como atributos HTML brutos (após a resolução de kwarg para className não encontrar nada).

## O que NÃO é suportado

- JSX com colchetes angulares (`<row>...</row>`) — descontinuado. `<` em posição de expressão é um erro de análise sintática.
- Strings de classe como a primitiva de estilização — substituídas por kwargs tipados.
- Argumentos posicionais em chamadas de view — chamadas de view aceitam apenas argumentos nomeados por design.
- Atributos HTML cujo nome é uma palavra-chave do Vox *sem* o prefixo `attr_`.

## Padrões comuns

### Renderização condicional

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

### Estilização da aba ativa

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

### Superfícies (par de primeiro plano/plano de fundo)

```vox
component SurfacePanel(mine: bool, content: str) {
    view: panel(surface=if mine { "chat.user" } else { "chat.assistant" }) {
        text() { content }
    }
}
```

O kwarg `surface` obtém um par de primeiro plano/plano de fundo registrado no registro de tokens; o validador VUV v2 verifica o contraste WCAG em todos os 4 perfis de tema (`arcane`, `glacier`, `slate`, `high-contrast`) em tempo de compilação.

## Vocabulário de 30 Primitivas do VUV v2 e Garantias em Tempo de Compilação (`v11.0`)

Além das primitivas principais de layout (`column`, `row`, `wrap`, `panel`, `card`, `button`, `text`, `heading`, `list`, `list_item`), o VUV v2 fornece primitivas semânticas de estúdio, chrome, sobreposição e visualização de dados aplicadas de forma idêntica em React 19 (`Target::TypeScript`), Svelte 5 (`Target::SvelteTs`) e React Native (`vox-rn-codegen`):

- **Espaço de trabalho e Chrome:** `app_shell`, `dock_shell`, `surface_header`, `bento_grid`, `bento_card`, `toolbar`, `scroll_col`, `terminal_well`, `empty_state`, `skeleton`
- **Controles e sobreposições:** `switch`, `select`, `tabs`, `tab`, `dropdown_menu`, `tooltip`, `modal`, `drawer`, `toast`, `overlay`, `badge`, `icon`
- **Telemetria e Visualização de Dados:** `stat_kpi`, `rotary_knob`, `sparkline`, `area_chart` (requer dimensionamento responsivo com `fill_parent=true`)

Todo módulo de UI `.vox` executa cinco passagens bloqueantes de WebIR em tempo de compilação antes de emitir `.tsx` ou `.svelte`:
1. **Matriz de Paletas de 4 Temas e Gate de Matizes Digitais (`validate_palette`):** Bloqueia matizes digitais brutos do Tailwind (`sky.*`, `violet.*`), combinações de baixo contraste em `arcane`/`glacier`/`slate`/`high-contrast` e cores ANSI fora de `terminal_well`.
2. **Disciplina de Camadas e Portais (`validate_layer`, `validate_overlay`):** Rejeita níveis `z` de sobreposição duplicados, conflitos de posição e `surface_header` aninhado dentro de painéis incorporados.
3. **Layout de Caixa Intrínseco e Alvos de Toque (`validate_layout`):** Rejeita linhas sem quebra que transbordam `900×600` em desktop ou `375×812` em dispositivos móveis (`safe_area="true"`), barras de ferramentas sem `collapse_priority` e alvos de toque interativos `< 44px`.
4. **Totalidade de controle e IPC tipado (`validate_totality`):** Rejeita elementos `button`/`input`/`switch` de fachada sem handlers/bindings, handlers `{}` vazios, strings `invoke("...")` não tipadas e placeholders `skeleton` sem limite.
5. **Tipografia e Semiótica (`validate_typography`):** Rejeita emojis pictográficos (use `icon(name="...")`), rótulos brutos com crase/`[TODO]`, `> 2` famílias de fontes, texto abaixo de `11px` e cantos interativos de `< 5px` sem chanfro.

## IPC de Desktop com Escopo de Capacidades & Projeção de Runes do Svelte 5 (`v11.4`)

Um único módulo VUV v2 `.vox` é compilado para **React 19 + Axum** (`vox build app.vox -o dist/web`) ou **runes do Svelte 5 + IPC nativo de desktop do Tauri 2** (`vox build app.vox --target=svelte-ts --backend=rust-tauri -o dist/desktop`). Declarações estáticas `@uses(...)` em auxiliares de servidor/armazenamento são projetadas diretamente em ACLs de privilégio mínimo `capabilities/default.json` do Tauri 2 (`vox-tauri-codegen`), enquanto `state`, `derived`, consultas `@live` `Stream[T]` e `mutation(invalidates: [...])` são convertidas para `$state`, `$derived`, `$props` do Svelte 5 e vínculos tipados `Channel<T>` do Tauri (`vox-codegen-svelte`):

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

## Pontes `extern component` tipadas & `vox import-ui`

Use `extern component` (assinatura de parâmetros em linha única, zero `any`) para integrar componentes React ou Svelte 5 existentes com verificação completa de tipos de props:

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

Para elevar arquivos externos `.tsx`, `.svelte` ou `.html` para VUV v2 `.vox` (`--check` falha de forma limpa em erros do VUV v2 sem gravar arquivos quebrados), ou extrair declarações `extern component` estritas de arquivos `.d.ts`/`.tsx`/`.svelte`:

```bash
vox import-ui path/to/Widget.tsx --out path/to/Widget.vox --check
vox import-types path/to/RomanSurfaceHeader.tsx --out path/to/header.vox
vox build app.vox --target=svelte-ts --backend=rust-tauri -o dist/workbench
```

## Onde ler mais

- [Tutorial: Construindo UI com chamadas de view do VUV](../tutorials/tut-ui-integration.md)
- [Usando o Vox Axis Desktop Workbench e os controles Loquela](how-to-axis-workbench.md)
- [Treinar MENS no macOS Metal e Apple Silicon oMLX](how-to-train-mens-macos-metal.md)
- [SSOT de Garantias de GUI em Tempo de Compilação do VUV v2](../architecture/vuv-v2-compile-time-gui-guarantees-ssot-2026.md)
- [SSOT de roteamento automático do flywheel de CV no chat](../architecture/chat-auto-cv-flywheel-routing-ssot-2026.md)
- [Auto-Tour Dinâmico de GUI & Pipeline de CV BLAKE3](../architecture/voxlang-dynamic-gui-autotour-cv-pipeline-2026.md)
- [Pesquisa sobre geração de código full-stack com Svelte 5 + Tauri 2](../architecture/svelte5-tauri2-fullstack-codegen-research-2026.md)
- [Sintaxe de Autoria de GUI 2026 (justificativa de design)](../architecture/gui-authoring-syntax-2026.md)
- [Registro de tokens e validação de contraste](../reference/token-system.md)
