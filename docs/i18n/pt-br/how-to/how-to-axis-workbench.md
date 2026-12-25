---
title: "Usando o Vox Axis Desktop Workbench e os Controles Loquela"
description: "Navegue pelas 33 superfícies de GUI do Vox Axis, explore a metrópole da base de código VRBS ROMA e a cascata AQVAEDUCTUS, ajuste os controles de postura do Loquela e o roteamento oMLX no Apple Silicon e inspecione o reparo de CV Pass-1/Pass-2 em tempo real e a proveniência do tour BLAKE3."
category: "How-To Guides"
status: "current"
sort_order: 12
topic: "desktop-app"
domain: "gui"
authorship: "llm-assisted"
authorship_model: "claude-opus-4-6"
code_anchors:
  - "crates/vox-gui/ui/src/components/surfaces/Loquela/Loquela.tsx"
  - "crates/vox-gui/ui/src/components/surfaces/DocReader/DocReader.tsx"
  - "crates/vox-gui/ui/src/components/surfaces/Chat/ChatExecutionRail.tsx"
---

# Usando a bancada de trabalho desktop Vox Axis e os controles Loquela

<!-- kb:summary -->
O Vox Axis Desktop Workbench (`vox-gui`, publicado em `vox-foundation/vox-axis`) é um console de operador Tauri 2 nativo e simulador espacial de base de código que une chat multiagente (`Loquela`), a metrópole isométrica de workspace `VRBS ROMA`, a cascata de verificação hidráulica de 4 portas `AQVAEDUCTUS`, um Doc Studio multiformato não modal (`DocReader`), roteamento local de modelos `MENS` em Rust puro e `oMLX` para Apple Silicon, e autorreparo visual em tempo real do Estágio 1 em 33 superfícies geradas por catálogo (7 compiladas diretamente de `.vox` via VUV v2).
<!-- /kb:summary -->

<div class="vox-media-frame">
  <img src="/assets/axis/axis_hero_tour.webp" alt="Animated WebP tour of Vox Axis: VRBS ROMA Codebase Simulator, Imperium Blast-Radius Inspector, Multi-Dock Chat, AQVAEDUCTUS Verification Cascade, Deep Research & Socrates NLI, Non-Modal Multi-Format Doc Studio, and Classical Roman Polychrome Themes" width="960" height="600" loading="lazy" decoding="async" />
  <div class="vox-media-caption">
<strong>Tour pelo Workbench Principal do Vox Axis (<a href="https://github.com/vox-foundation/vox-axis"><code>vox-foundation/vox-axis</code></a>)</strong>: <em>Cinco paradas cadenciadas por: [1] inspeção de raio de impacto do <code>VRBS ROMA</code> &amp; <code>Imperium</code>, [2] chat Multi-Dock <code>Loquela</code> + <code>AQVAEDUCTUS</code>, [3] 7 decks VUV v2 compilados a partir de <code>.vox</code>, [4] o Doc Dock não modal ao lado da memória HippoRAG de 3 camadas e [5] os 4 temas WCAG obrigatórios.</em>
  </div>
</div>

## Arquitetura e layout do Workbench

```vox-diagram
graph {
    direction: right
    node omnibar: "Omnibar (Cmd/Ctrl+K)\nFederated Search & Slash Router"
    node dock: "DockWorkspaceShell\nMulti-Panel Split Docking"
    node loquela: "Loquela Chat & Posture Bar\n(Alt+1..4 Clutch & Risk Knobs)"
    node reader: "DocReader & Scientia\n(Pinned Architecture + RRF Search)"
    node rail: "ChatExecutionRail\n(Turn Receipts & CAS Task Ledger)"
    omnibar -> dock
    dock -> loquela
    dock -> reader
    dock -> rail
}
```

<div class="vox-media-frame">
  <img src="/assets/axis/axis_dual_mode_architecture.webp" alt="Vox Axis Dual-Mode Architecture: Offline Local Tauri 2 IPC and Apple Silicon oMLX vs SHA-256 Key-Pinned Remote TLS Daemon" width="1376" height="660" loading="lazy" decoding="async" />
  <div class="vox-media-caption">
<strong>Transporte de Modo Duplo (<code>transport.ts</code>)</strong>: <em>Executa offline no Modo Local via IPC Tauri 2 em processo com SQLite <code>VoxDb v100</code>, segredos <code>Clavis</code> no chaveiro do sistema operacional e Apple Silicon <code>oMLX (:8000/v1)</code> em loopback / Rust Candle QLoRA, ou conecta no Modo Remoto via TLS com pinning TOFU SPKI SHA-256.</em>
  </div>
</div>

## 1. Iniciando o Workbench

Execute o shell de desktop a partir da raiz do workspace via Cargo:

```bash
cargo run -p vox-cli --features gui -- gui
```

Pressione **`Cmd+K`** (macOS) ou **`Ctrl+K`** (Windows/Linux) para abrir a Paleta Universal de Capacidades (`1,444` operações de catálogo, `424` ferramentas MCP de runtime) e navegar por todas as **33 superfícies registradas** organizadas em 5 domínios:
1. **Operar (12 visualizações):** `dashboard`, `chat`, `tasks`, `sub-agents`, `flow`, `mesh`, `runs`, `needs-you`, `approvals` (`.vox`), `policies` (`.vox`), `mercatus`, `gsd` (`.vox`)
2. **Desenvolver (8 visualizações):** `console` (`0.0061 ms` p50, PTY `OSC 633` de 5 shells + pipelines JSON `!nu`), `catalog` (`.vox`), `skills` (`.vox`), `harness` (`AQVAEDUCTUS`), `harness-health` (`.vox`), `repository`, `browser`, `coderabbit`
3. **Conhecimento e Socrates Gate (6 visualizações):** `vox-search`, `memory`, `activity`, `research`, `scientia`, `publications`
4. **Computação / MENS (4 visualizações):** `mens`, `models` (`.vox`), `populi`, `oratio`
5. **Sistema e `VRBS ROMA` (3 visualizações):** `settings`, `explorer`, `gamify` (Simulador `VRBS ROMA`)

Para um catálogo visual completo, tela por tela, de todas as 33 visualizações, consulte o [**README do `vox-foundation/vox-axis`**](https://github.com/vox-foundation/vox-axis).

## 2. Explorando `VRBS ROMA` & a Cascata de Verificação `AQVAEDUCTUS`

<div class="vox-showcase-grid">
  <div class="vox-showcase-card">
    <img src="/assets/axis/hd/urbs-civilization-light-1280.webp" alt="VRBS ROMA 3D/2.5D Codebase Simulator" width="1280" height="800" loading="lazy" decoding="async" />
    <div class="vox-showcase-body">
<span class="vox-showcase-badge vox-showcase-badge--gold">gamificar · VRBS ROMA</span>
<h3 class="vox-showcase-title">Metrópole Policromática Viva de Roma &amp; Radar Forma Urbis</h3>
      <p class="vox-showcase-desc">
Calcula camadas topológicas de Kahn (<code>L0</code>–<code>L5</code>) e SCCs de Tarjan em <code>134</code> crates Rust e módulos poliglotas TypeScript, Python e Go, inflando distritos de alta rotatividade em silhar de travertino e relevo de terracota.
      </p>
    </div>
  </div>

  <div class="vox-showcase-card">
    <img src="/assets/axis/hd/urbs-imperium-inspector-light-1280.webp" alt="Imperium Prefecture Blast-Radius DAG Inspector" width="1280" height="800" loading="lazy" decoding="async" />
    <div class="vox-showcase-body">
<span class="vox-showcase-badge vox-showcase-badge--gold">ImperiumInspector.tsx</span>
<h3 class="vox-showcase-title">Inspetor de DAG de Raio de Impacto do Imperium</h3>
      <p class="vox-showcase-desc">
Selecione qualquer monumento para inspecionar provedores upstream, raio de impacto downstream, blocos de diff <code>+LoC / -LoC</code> por arquivo e disparo em 1 clique de <code>CHECK</code>, <code>TEST</code> e <code>TEST IMPACTED</code>.
      </p>
    </div>
  </div>
</div>

## 3. Controles de Postura Loquela e Atalhos de Teclado em Tempo Real

A barra de controle **Loquela** (`crates/vox-gui/ui/src/components/surfaces/Loquela/Loquela.tsx`) direciona como o harness do agente roteia modelos, armazena em cache prefixos de prompt, compacta o contexto e verifica mutações de UI a cada turno:

| Atalho | Controle | Efeito no turno do agente |
|---|---|---|
| `Alt+1` .. `Alt+4` | **Embreagem Cognitiva** | Alterna entre as cascatas de reparo multiturno `Free` (`MENS`/`oMLX` local), `Efficient`, `Balanced` e `Genius`. |
| `Alt+R` | **Postura de Risco** | Alterna entre os limites de aprovação de ferramentas `Conservative`, `Balanced` e `Autonomous` (recibos `BLAKE3/HMAC` registrados em todos os modos). |
| `Alt+C` | **Compactação e Cache KV** | Ajusta os orçamentos de tokens BPE `cl100k_base` (`2,400` / `4,000` / `8,000` tokens com preservação de 20% da âncora de objetivo) junto ao cache efêmero de prompt KV com 3 breakpoints. |
| `Alt+/` | **Sobreposição HUD de atalhos** | Alterna a sobreposição de referência de atalhos em tempo real (`loquela-keybind-hud-panel`). |
| **Loquela → CV Flywheel** | `cv_mode` & `cv_max_passes` (`0..=5`) | Controla a verificação visual automática pós-escrita (`off \| auto \| dom \| vlm \| deep_audit`); `free` gasta zero tokens pagos de visão, enquanto marchas mais altas escalam viewports, temas duplos e rotas `TaskCategory::Visus`. |

## 4. Policromia Romana Clássica e os 4 Perfis de Tema WCAG Obrigatórios

Abra **`Settings → Theme Contract`** (`settings`) para alternar em tempo real entre os 4 perfis de tema Style-Dictionary (fiscalizados pelo detector `vox/ui/theme-contract-drift` do `vox-code-audit` e pelos tokens de fonte auto-hospedados `Cinzel`, `EB Garamond`, `Inter` e `JetBrains Mono`):

<div class="vox-showcase-grid">
  <div class="vox-showcase-card">
    <img src="/assets/axis/hd/theme-light-1280.webp" alt="Imperial Carrara White and Gold Default Theme" width="1280" height="800" loading="lazy" decoding="async" />
    <div class="vox-showcase-body">
<span class="vox-showcase-badge vox-showcase-badge--gold">Claro · arcano &amp; geleira</span>
<h3 class="vox-showcase-title">Perfis Imperial Carrara Light &amp; Glacier</h3>
      <p class="vox-showcase-desc">
Base em mármore Carrara quente (fundo <code>#FAF6EE</code>, tinta gravada <code>#1C140C</code>, texto em latão envelhecido AA <code>#7D5F20</code>, selos de status em malaquita <code>#1B6B3A</code>) atendendo ao contraste WCAG AA <code>&gt;= 4.5:1</code>.
      </p>
    </div>
  </div>

  <div class="vox-showcase-card">
    <img src="/assets/axis/hd/theme-dark-1280.webp" alt="Obsidian Basalt and Slate Dark Theme" width="1280" height="800" loading="lazy" decoding="async" />
    <div class="vox-showcase-body">
<span class="vox-showcase-badge">Escuro · ardósia &amp; alto contraste</span>
<h3 class="vox-showcase-title">Perfis Obsidian Basalt Dark &amp; WCAG AAA</h3>
      <p class="vox-showcase-desc">
Superfícies de basalto obsidiana (<code>#0C0E10</code> / <code>#15191C</code> / <code>#1F262B</code>) realçadas com latão polido (<code>#E2BE5B</code>) e painéis de telemetria monoespaçados tabulares.
      </p>
    </div>
  </div>
</div>

## 5. Expondo ferramentas do projeto ao Workbench

Qualquer `tool` declarada em `.vox` é compilada tanto para uma função verificada na linguagem quanto para uma ferramenta MCP com recibo `BLAKE3/HMAC` descobrível no catálogo de capacidades do workbench:

```vox
table DeploymentTarget {
    env_name: str
    healthy:  bool
}

query healthy_targets() to int {
    return len(db.DeploymentTarget.all())
}

tool "Check deployment target health from the Axis Workbench" check_target(env_name: str) to Result[str] {
    return Ok("Target verified: " + env_name + " (" + str(healthy_targets()) + " active)")
}
```

## 6. Base de Conhecimento HippoRAG Federada, Estúdio de Documentação Não Modal e Pesquisa Profunda

O Vox Axis combina recuperação HippoRAG de 3 shards, sincronização automática de descoberta passiva e edição de documentação multiformato sem armadilhas de foco modal:

- **Dock de Documentos Multiformato Não Modal (`DocViewerDrawer` + `DocReader`):** Abre à direita com `aria-modal="false"` para que o canvas adjacente permaneça interativo. Alterne entre os modos **`Read | Split | Edit`** e as larguras **`Split | Wide | Full`** em Markdown, MDX, AsciiDoc, JSON/JSONL, YAML/TOML, CSV/TSV e código-fonte com numeração de linhas (`.vox`, `.rs`, `.ts`, `.tsx`, `.sql`), incluindo revisão de `kb_heal_proposals` Tier-2 para blocos delimitados OpenWiki com autorreparo via AST.
- **Memória Federada de 3 Camadas (`MemoryView`):** Consulte shards **`Repo-Local`**, **`Global Library` (`~/.vox/library/`)** e **`Vox Baseline`** em 4 níveis de confiança fail-closed (`Untrusted < Advisory < Trusted < SystemVerified`) fundindo Tantivy 0.22 BM25, vetores densos, arestas `vox graph` de 7 linguagens e **HippoRAG Personalized PageRank + comunidades de Leiden**.
- **Pesquisa Profunda e `Scientia` em 7 Etapas (`ResearchView`, `PublicationsView`):** Realiza pré-verificação de shards locais da KB antes de consultar `OpenAlex`/`arXiv`/`SearXNG`, pontua afirmações com Socrates NLI de 3 níveis + rastreamento de contaminação Anti-Ouroboros, oferece suporte ao direcionamento **`+1 Wave`** e vincula `ApprovalToken`s de revisão dupla a resumos de conteúdo `SHA3-256` para pacotes `.tar.gz` do `arXiv.org`.

<div class="vox-showcase-grid">
  <div class="vox-showcase-card">
    <img src="/assets/axis/hd/doc-reader-light-1280.webp" alt="Non-modal DocViewerDrawer docked on the right beside MemoryView with Read Split Edit modes" width="1280" height="800" loading="lazy" decoding="async" />
    <div class="vox-showcase-body">
<span class="vox-showcase-badge vox-showcase-badge--gold">Doc Dock · Dividido / Amplo / Completo</span>
<h3 class="vox-showcase-title">Estúdio de Docs Multiformato Não Modal</h3>
      <p class="vox-showcase-desc">
Edite Markdown, MDX, AsciiDoc, JSON, YAML, TOML, CSV e código nas larguras <code>Split | Wide | Full</code> enquanto <code>Memory</code> ou <code>Research</code> permanece ativo.
      </p>
    </div>
  </div>

  <div class="vox-showcase-card">
    <img src="/assets/axis/hd/memory-light-1280.webp" alt="MemoryView showing 3-layer Federated KB controls, Top-K Depth rotary dial, and provenance tags" width="1280" height="800" loading="lazy" decoding="async" />
    <div class="vox-showcase-body">
<span class="vox-showcase-badge vox-showcase-badge--gold">memória · HippoRAG KB</span>
<h3 class="vox-showcase-title">Recuperação em 3 Camadas &amp; <code>Open</code> no App</h3>
      <p class="vox-showcase-desc">
Filtre o cânone Repo-Local, da Biblioteca Global e de Baseline em 4 níveis de confiança fail-closed com encaminhamento em 1 clique via <code>Open</code> para o Doc Dock.
      </p>
    </div>
  </div>

  <div class="vox-showcase-card">
    <img src="/assets/axis/hd/research-light-1280.webp" alt="ResearchView with above-the-fold Synthesis Report, Domain Mode selector, and Edit in Doc Dock button" width="1280" height="800" loading="lazy" decoding="async" />
    <div class="vox-showcase-body">
<span class="vox-showcase-badge vox-showcase-badge--gold">pesquisa · Direcionamento Multionda</span>
<h3 class="vox-showcase-title">Pesquisa Profunda &amp; Quarentena Sócrates</h3>
      <p class="vox-showcase-desc">
Execute Arquétipos Estatísticos + Pré-verificação de KB ao Vivo, alterne entre os modos <code>General | CodeGen | Scholarly | Shopping</code> e direcione o refinamento <code>+1 Wave</code>.
      </p>
    </div>
  </div>

  <div class="vox-showcase-card">
    <img src="/assets/axis/hd/discovery-light-1280.webp" alt="Discovery chronicle view with passive Live auto-sync and direct jumps to Research, Memory, and Publications" width="1280" height="800" loading="lazy" decoding="async" />
    <div class="vox-showcase-body">
<span class="vox-showcase-badge">atividade · Flywheel de Descoberta</span>
<h3 class="vox-showcase-title">Crônica Passiva &amp; Saltos de Superfície</h3>
      <p class="vox-showcase-desc">
Rastreia sínteses candidatas, afirmações e eventos de publicação via <code>Live auto-sync</code> passivo com navegação entre superfícies em 1 clique.
      </p>
    </div>
  </div>
</div>

Tutoriais passo a passo e guias de verificação:
- **[Pesquisa Profunda, Pré-verificação de Conhecimento e Publicação Scientia](../tutorials/tut-deep-research-and-scientia.mdx)**
- **[Gerenciando Bases de Conhecimento, OpenWiki com Autorrecuperação e o Doc Studio](../tutorials/tut-knowledgebase-and-openwiki.mdx)**
- **[Verificação ao Vivo de Clavis Multiconta e Telemetria](axis-accounts-and-telemetry-live-verification.md)**

## 7. Reparo de CV do estágio 1 (passagem 1 → passagem 2) ao vivo em `#view=harness-health`

Sempre que um turno de chat modifica um arquivo de UI (`.vox`, `.tsx`, `.svelte`, `.jsx`), `agent_loop.rs` executa o CV Flywheel de 3 estágios configurado em **Loquela** ([`chat-auto-cv-flywheel-routing-ssot-2026.md`](../architecture/chat-auto-cv-flywheel-routing-ssot-2026.md)):

1. **Estágio 0 (Gate de Compilação VUV v2):** Executa `vox check` sem avisos e validação WebIR de 35 verificações em visualizações `.vox` com `0` tokens de LLM.
2. **Estágio 1 (Resumo de reparo Live-GUI DOM / Axe / RGBA de `$0`):** Renderiza a rota ativa `crates/vox-gui/ui` no Chromium headless e avalia layout, contraste WCAG, overflow, sobreposição e desperdício de espaço em branco (`audits.ts` + `computeRgbaFrameCvMetrics`). Em `#view=harness-health` (`HarnessHealthView.vox`), a Passagem 1 detecta uma barra de ferramentas com quebra de linha (`4` controles cortados), `1` violação de contraste WCAG AA e `whitespaceWasteRatio = 0.354` (`> 0.300`), emitindo um **`cv_digest` JSON de `221` tokens (orçamento `<= 250`)** (`cv_digest.rs`) com custo de visão de `$0` para que a Passagem 2 convirja para uma pontuação de rubrica de `0.936` (`0.000` de desperdício de espaço em branco, `0` controles cortados, `0` violações AA).
3. **Estágio 2 (VLM `Visus` em cache `BLAKE3` e `<ChatCvFlywheelReceipt>`):** Quando `cv_mode` habilita a inspeção por VLM, roteia via `TaskCategory::Visus` em cache `BLAKE3` (VLM local `oMLX` ou escalonamento para a nuvem) e monta um **`<ChatCvFlywheelReceipt>`** inline com uma lupa de varredura Antes/Depois `clip-path: inset(...)` sem achatamento (`+1 CV Pass`, `Promote Baseline`).

<div class="vox-showcase-grid">
  <div class="vox-showcase-card">
    <img src="/assets/axis/hd/cv-flywheel-before-light-1280.webp" alt="Live #view=harness-health Pass 1 Before Stage-1 CV Repair: 4 clipped controls, 1 AA contrast violation, and 0.354 whitespace waste" width="1280" height="800" loading="lazy" decoding="async" />
    <div class="vox-showcase-body">
<span class="vox-showcase-badge">Passagem 1 · Defeito ativo em #view=harness-health</span>
<h3 class="vox-showcase-title">Quebra de linha, corte e vazamento de contraste detectados na barra de ferramentas</h3>
      <p class="vox-showcase-desc">
Captura ao vivo do Vox Axis sinalizando <code>4</code> controles cortados, <code>1</code> violação de contraste WCAG AA e <code>whitespaceWasteRatio=0.354</code> (pontuação de rubrica <code>0.832</code>) em um resumo JSON de Estágio 1 com <code>221</code> tokens a um custo de visão de <code>$0</code>.
      </p>
    </div>
  </div>

  <div class="vox-showcase-card">
    <img src="/assets/axis/hd/cv-flywheel-after-light-1280.webp" alt="Live #view=harness-health Pass 2 After Stage-1 CV Repair: converged 0.936 rubric score with 0 clipped controls and 0 AA violations" width="1280" height="800" loading="lazy" decoding="async" />
    <div class="vox-showcase-body">
<span class="vox-showcase-badge vox-showcase-badge--gold">Passagem 2 · GUI ao Vivo Convergida (0 Violações)</span>
<h3 class="vox-showcase-title">Frame <code>HarnessHealthView.vox</code> convergido</h3>
      <p class="vox-showcase-desc">
Reparo ao vivo com registro pixel a pixel dentro do shell idêntico (<code>0.936</code> de pontuação de rubrica, <code>0.000</code> de desperdício de espaço em branco, <code>0</code> recortes, <code>0</code> violações de AA); percorra os quadros Claro &amp; Escuro na <a href="/#in-chat-visual-self-repair">lupa deslizante da página inicial</a>.
      </p>
    </div>
  </div>
</div>

## 8. `MENS` Studio em Rust puro, Firewall de 13 raios e serviço `oMLX` no Apple Silicon

As superfícies **`mens`** (`MensTrainingView`) e **`models`** (`ModelsView.vox`) supervisionam o treinamento local de adaptadores e a inferência de loopback de baixa latência sem wrappers de treinamento em Python ([`how-to-train-mens-macos-metal.md`](how-to-train-mens-macos-metal.md)):

- **Firewall de Treinamento de 13 Spokes (`spoke-scope-policy.v1.yaml`):** `vox ci spoke-policy-guard` permite o treinamento QLoRA em `spoke:vox-lang`, `harness`, `spoke:vox-arch` e `oratio` (além do `ui-interop` experimental), enquanto bloqueia 8 emissores determinísticos (`css`, `tailwind`, `sql`, `openapi`, `dockerfile`, `tauri-json`, `mermaid`, `visus-vlm`), apoiado por deduplicação de AST com **Tabulation MinHash de 64 permutações**, sequências empacotadas **`W-BFD`** e descontaminação por **`HeldoutFirewall` de 16 suítes** (`0` vazamentos).
- **Exportação `oMLX` para Apple Silicon e aceleração de Prefix-KV:** `export_candle_qlora_to_mlx` transpõe fatores QLoRA do Candle (`Qwen3.5/3.8 0.8B–27B`) em `adapters.safetensors` determinísticos em nível de byte para `mlx-lm` / `oMLX`, em conjunto com a exclusão mútua de memória unificada via `preflight_omlx_metal_residency`. O loopback `oMLX (:8000/v1)` reutiliza caches KV de prefixo híbridos Gated-DeltaNet + atenção completa para uma **aceleração de latência p50 de `1.56×` (`-35.89%`)** com `100%` de paridade gulosa (`12/12`), enquanto `vox mens serve` exige um `collateral_damage_report.json` `3×32` aprovado (queda de raciocínio `<= 5%`).

```bash
vox ci spoke-policy-guard
vox mens status
vox model list
```

## 9. Pipeline de auto-hospedagem `.vox` VUV v2 e tour automático de GUI ao vivo com `BLAKE3`

O Vox Axis faz dogfooding do VUV v2 diretamente dentro de `crates/vox-gui/vox_src/` em 7 decks do workbench (`ApprovalsView.vox`, `CommandCatalogForm.vox`, `GsdStudioView.vox`, `HarnessHealthView.vox`, `ModelsView.vox`, `PoliciesView.vox` e `SkillsPluginsView.vox`) e mantém `voxlang.org` visualmente sincronizado via [`voxlang-dynamic-gui-autotour-cv-pipeline-2026.md`](../architecture/voxlang-dynamic-gui-autotour-cv-pipeline-2026.md):

```bash
VOX_SECRETS_BACKEND=env_only cargo run -p vox-cli -- ci gui-vuv-sync --check
```

1. **`vox ci gui-vuv-sync --check`** confere a verificação de tipos sem avisos, a validação WebIR com 35 verificações, a paridade byte a byte com `crates/vox-gui/ui/src/generated/vuv/*VuvDeck.tsx` e a conexão ativa do host JSX.
2. **Manifesto de Tour e CV `BLAKE3` (`tour-manifest.v1.json` e `cv-before-after.v1.json`):** `frontpage-tour-capture.spec.ts` renderiza cada slide do tour e o par Pass-1/Pass-2 de `#view=harness-health` em `2880×1800` pixels físicos (`VOX_TOUR_DSF=2` com `--disable-partial-raster` e esperas de `Image.decode()` no canvas), codifica com Sharp os ativos `.webp` claros e escuros em `1280w` e `2560w` além de `axis_hero_tour.webp` (`<= 480 KiB`), e carimba digests `BLAKE3` por ativo verificados em `.github/workflows/docs-deploy.yml`.
