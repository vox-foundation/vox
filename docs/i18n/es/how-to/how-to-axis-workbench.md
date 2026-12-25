---
title: "Uso del banco de trabajo de escritorio de Vox Axis y los controles de Loquela"
description: "Navega por las 33 superficies GUI de Vox Axis, explora la metrópoli del código base VRBS ROMA y la cascada AQVAEDUCTUS, ajusta los controles de postura de Loquela y el enrutamiento oMLX de Apple Silicon, e inspecciona en vivo la reparación CV de pasada 1/pasada 2 y la procedencia BLAKE3 del recorrido."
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

# Uso del banco de trabajo de escritorio Vox Axis y los controles de Loquela

<!-- kb:summary -->
El Vox Axis Desktop Workbench (`vox-gui`, publicado en `vox-foundation/vox-axis`) es una consola de operador nativa en Tauri 2 y un simulador espacial de base de código que une chat multiagente (`Loquela`), la metrópolis isométrica de espacio de trabajo `VRBS ROMA`, la cascada de verificación hidráulica de 4 puertas `AQVAEDUCTUS`, un Doc Studio multiformato no modal (`DocReader`), enrutamiento local de modelos `MENS` en Rust puro y `oMLX` en Apple Silicon, y autorreparación visual en vivo de Etapa 1 en 33 superficies generadas por catálogo (7 compiladas directamente desde `.vox` mediante VUV v2).
<!-- /kb:summary -->

<div class="vox-media-frame">
  <img src="/assets/axis/axis_hero_tour.webp" alt="Animated WebP tour of Vox Axis: VRBS ROMA Codebase Simulator, Imperium Blast-Radius Inspector, Multi-Dock Chat, AQVAEDUCTUS Verification Cascade, Deep Research & Socrates NLI, Non-Modal Multi-Format Doc Studio, and Classical Roman Polychrome Themes" width="960" height="600" loading="lazy" decoding="async" />
  <div class="vox-media-caption">
<strong>Recorrido por el banco de trabajo insignia de Vox Axis (<a href="https://github.com/vox-foundation/vox-axis"><code>vox-foundation/vox-axis</code></a>)</strong>: <em>Cinco paradas pausadas por: [1] inspección del radio de impacto de <code>VRBS ROMA</code> &amp; <code>Imperium</code>, [2] chat Multi-Dock de <code>Loquela</code> + <code>AQVAEDUCTUS</code>, [3] 7 presentaciones VUV v2 compiladas con <code>.vox</code>, [4] el Doc Dock no modal junto a la memoria HippoRAG de 3 capas y [5] los 4 temas WCAG obligatorios.</em>
  </div>
</div>

## Arquitectura y distribución del banco de trabajo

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
<strong>Transporte de modo dual (<code>transport.ts</code>)</strong>: <em>Se ejecuta sin conexión en modo local mediante IPC en proceso de Tauri 2 con SQLite <code>VoxDb v100</code>, secretos <code>Clavis</code> en el llavero del sistema operativo y <code>oMLX (:8000/v1)</code> en loopback de Apple Silicon / Rust Candle QLoRA, o se conecta en modo remoto mediante TLS con fijación TOFU SPKI SHA-256.</em>
  </div>
</div>

## 1. Iniciar el Workbench

Ejecuta el shell de escritorio desde la raíz del espacio de trabajo mediante Cargo:

```bash
cargo run -p vox-cli --features gui -- gui
```

Pulsa **`Cmd+K`** (macOS) o **`Ctrl+K`** (Windows/Linux) para abrir la paleta universal de capacidades (`1,444` operaciones de catálogo, `424` herramientas MCP del entorno de ejecución) y saltar entre todas las **33 superficies registradas** organizadas en 5 dominios:
1. **Operar (12 vistas):** `dashboard`, `chat`, `tasks`, `sub-agents`, `flow`, `mesh`, `runs`, `needs-you`, `approvals` (`.vox`), `policies` (`.vox`), `mercatus`, `gsd` (`.vox`)
2. **Desarrollo (8 vistas):** `console` (`0.0061 ms` p50 PTY `OSC 633` de 5 shells + pipelines JSON `!nu`), `catalog` (`.vox`), `skills` (`.vox`), `harness` (`AQVAEDUCTUS`), `harness-health` (`.vox`), `repository`, `browser`, `coderabbit`
3. **Conocimiento y Puerta de Sócrates (6 vistas):** `vox-search`, `memory`, `activity`, `research`, `scientia`, `publications`
4. **Cómputo / MENS (4 vistas):** `mens`, `models` (`.vox`), `populi`, `oratio`
5. **Sistema y `VRBS ROMA` (3 vistas):** `settings`, `explorer`, `gamify` (Simulador de `VRBS ROMA`)

Para ver un catálogo visual completo pantalla por pantalla de las 33 vistas, consulta el [**README de `vox-foundation/vox-axis`**](https://github.com/vox-foundation/vox-axis).

## 2. Explorando `VRBS ROMA` y la cascada de verificación `AQVAEDUCTUS`

<div class="vox-showcase-grid">
  <div class="vox-showcase-card">
    <img src="/assets/axis/hd/urbs-civilization-light-1280.webp" alt="VRBS ROMA 3D/2.5D Codebase Simulator" width="1280" height="800" loading="lazy" decoding="async" />
    <div class="vox-showcase-body">
<span class="vox-showcase-badge vox-showcase-badge--gold">gamificar · VRBS ROMA</span>
<h3 class="vox-showcase-title">Metrópoli viva de Roma policroma y radar Forma Urbis</h3>
      <p class="vox-showcase-desc">
Calcula capas topológicas de Kahn (<code>L0</code>–<code>L5</code>) y SCC de Tarjan en <code>134</code> crates de Rust y módulos políglotas de TypeScript, Python y Go, inflando distritos de alta rotación en sillería de travertino y relieve de terracota.
      </p>
    </div>
  </div>

  <div class="vox-showcase-card">
    <img src="/assets/axis/hd/urbs-imperium-inspector-light-1280.webp" alt="Imperium Prefecture Blast-Radius DAG Inspector" width="1280" height="800" loading="lazy" decoding="async" />
    <div class="vox-showcase-body">
<span class="vox-showcase-badge vox-showcase-badge--gold">ImperiumInspector.tsx</span>
<h3 class="vox-showcase-title">Inspector DAG del radio de impacto de Imperium</h3>
      <p class="vox-showcase-desc">
Selecciona cualquier monumento para inspeccionar los proveedores ascendentes, el radio de impacto descendente, los bloques de diferencias <code>+LoC / -LoC</code> por archivo y el envío con 1 clic de <code>CHECK</code>, <code>TEST</code> y <code>TEST IMPACTED</code>.
      </p>
    </div>
  </div>
</div>

## 3. Controles de postura y atajos de teclado de Loquela en tiempo real

La barra de control **Loquela** (`crates/vox-gui/ui/src/components/surfaces/Loquela/Loquela.tsx`) dirige cómo el arnés del agente enruta modelos, almacena en caché los prefijos de prompt, compacta el contexto y verifica las mutaciones de la UI en cada turno:

| Atajo | Control | Efecto en el turno del agente |
|---|---|---|
| `Alt+1` .. `Alt+4` | **Embrague cognitivo** | Cambia entre las cascadas de reparación de múltiples turnos `Free` (`MENS`/`oMLX` local), `Efficient`, `Balanced` y `Genius`. |
| `Alt+R` | **Postura de riesgo** | Alterna entre los límites de aprobación de herramientas `Conservative`, `Balanced` y `Autonomous` (se registran recibos `BLAKE3/HMAC` en cada modo). |
| `Alt+C` | **Compactación y caché KV** | Ajusta los presupuestos de tokens BPE de `cl100k_base` (`2,400` / `4,000` / `8,000` tokens con preservación del 20 % del anclaje de objetivo) junto con el almacenamiento en caché KV efímero de prompts de 3 puntos de interrupción. |
| `Alt+/` | **Superposición HUD de atajos** | Alterna la superposición de referencia de atajos en vivo (`loquela-keybind-hud-panel`). |
| **Volante de inercia Loquela → CV** | `cv_mode` y `cv_max_passes` (`0..=5`) | Controla la verificación visual automática posterior a la escritura (`off \| auto \| dom \| vlm \| deep_audit`); `free` no consume tokens de visión de pago, mientras que los niveles superiores escalan ventanas gráficas, temas duales y rutas de `TaskCategory::Visus`. |

## 4. Policromía romana clásica y los 4 perfiles de tema WCAG obligatorios

Abre **`Settings → Theme Contract`** (`settings`) para cambiar en vivo entre los 4 perfiles de tema de Style-Dictionary (supervisados por el detector `vox/ui/theme-contract-drift` de `vox-code-audit` y los tokens de fuente autoalojados `Cinzel`, `EB Garamond`, `Inter` y `JetBrains Mono`):

<div class="vox-showcase-grid">
  <div class="vox-showcase-card">
    <img src="/assets/axis/hd/theme-light-1280.webp" alt="Imperial Carrara White and Gold Default Theme" width="1280" height="800" loading="lazy" decoding="async" />
    <div class="vox-showcase-body">
<span class="vox-showcase-badge vox-showcase-badge--gold">Claro · arcano &amp; glaciar</span>
<h3 class="vox-showcase-title">Perfiles Imperial Carrara Light y Glacier</h3>
      <p class="vox-showcase-desc">
Base cálida de mármol de Carrara (lienzo <code>#FAF6EE</code>, tinta grabada <code>#1C140C</code>, texto en latón antiguo AA <code>#7D5F20</code>, sellos de estado en malaquita <code>#1B6B3A</code>) que cumple con el contraste WCAG AA <code>&gt;= 4.5:1</code>.
      </p>
    </div>
  </div>

  <div class="vox-showcase-card">
    <img src="/assets/axis/hd/theme-dark-1280.webp" alt="Obsidian Basalt and Slate Dark Theme" width="1280" height="800" loading="lazy" decoding="async" />
    <div class="vox-showcase-body">
<span class="vox-showcase-badge">Oscuro · pizarra y alto contraste</span>
<h3 class="vox-showcase-title">Perfiles Obsidian Basalt Dark y WCAG AAA</h3>
      <p class="vox-showcase-desc">
Superficies de basalto obsidiana (<code>#0C0E10</code> / <code>#15191C</code> / <code>#1F262B</code>) acentuadas con latón bruñido (<code>#E2BE5B</code>) y recuadros de telemetría monoespaciados tabulares.
      </p>
    </div>
  </div>
</div>

## 5. Exponer herramientas del proyecto al Workbench

Cualquier `tool` declarada en `.vox` se compila tanto en una función verificada en el propio lenguaje como en una herramienta MCP con recibo `BLAKE3/HMAC` descubrible en el catálogo de capacidades del entorno de trabajo:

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

## 6. Base de conocimiento federada HippoRAG, Doc Studio no modal e investigación profunda

Vox Axis combina recuperación HippoRAG de 3 fragmentos, sincronización automática de descubrimiento pasivo y edición de documentación multiformato sin trampas de foco modal:

- **Panel acoplable de documentación multiformato no modal (`DocViewerDrawer` + `DocReader`):** Se abre a la derecha con `aria-modal="false"` para que el lienzo adyacente permanezca interactivo. Cambia entre los modos **`Read | Split | Edit`** y los anchos **`Split | Wide | Full`** en Markdown, MDX, AsciiDoc, JSON/JSONL, YAML/TOML, CSV/TSV y código fuente con numeración de líneas (`.vox`, `.rs`, `.ts`, `.tsx`, `.sql`), incluida la revisión de nivel 2 de `kb_heal_proposals` para bloques delimitados de OpenWiki con autorreparación de AST.
- **Memoria federada de 3 capas (`MemoryView`):** Consulta fragmentos **`Repo-Local`**, **`Global Library` (`~/.vox/library/`)** y **`Vox Baseline`** en 4 niveles de confianza de fallo cerrado (`Untrusted < Advisory < Trusted < SystemVerified`) fusionando Tantivy 0.22 BM25, vectores densos, aristas de `vox graph` en 7 idiomas y **PageRank personalizado de HippoRAG + comunidades de Leiden**.
- **Investigación profunda y `Scientia` de 7 etapas (`ResearchView`, `PublicationsView`):** Realiza una verificación previa de los fragmentos locales de la base de conocimientos antes de consultar `OpenAlex`/`arXiv`/`SearXNG`, puntúa afirmaciones con NLI de Socrates de 3 niveles + seguimiento de contaminación Anti-Ouroboros, admite orientación **`+1 Wave`** y vincula los `ApprovalToken` de doble revisor a resúmenes de contenido `SHA3-256` para paquetes `.tar.gz` de `arXiv.org`.

<div class="vox-showcase-grid">
  <div class="vox-showcase-card">
    <img src="/assets/axis/hd/doc-reader-light-1280.webp" alt="Non-modal DocViewerDrawer docked on the right beside MemoryView with Read Split Edit modes" width="1280" height="800" loading="lazy" decoding="async" />
    <div class="vox-showcase-body">
<span class="vox-showcase-badge vox-showcase-badge--gold">Panel de documentación · Dividido / Ancho / Completo</span>
<h3 class="vox-showcase-title">Estudio de documentación multiformato no modal</h3>
      <p class="vox-showcase-desc">
Edita Markdown, MDX, AsciiDoc, JSON, YAML, TOML, CSV y código en anchos <code>Split | Wide | Full</code> mientras <code>Memory</code> o <code>Research</code> permanece activo.
      </p>
    </div>
  </div>

  <div class="vox-showcase-card">
    <img src="/assets/axis/hd/memory-light-1280.webp" alt="MemoryView showing 3-layer Federated KB controls, Top-K Depth rotary dial, and provenance tags" width="1280" height="800" loading="lazy" decoding="async" />
    <div class="vox-showcase-body">
<span class="vox-showcase-badge vox-showcase-badge--gold">memoria · HippoRAG KB</span>
<h3 class="vox-showcase-title">Recuperación en 3 capas y <code>Open</code> en la aplicación</h3>
      <p class="vox-showcase-desc">
Filtra el canon local del repositorio, de la biblioteca global y de la línea base a través de 4 niveles de confianza de cierre ante fallos, con transferencia en 1 clic mediante <code>Open</code> al Doc Dock.
      </p>
    </div>
  </div>

  <div class="vox-showcase-card">
    <img src="/assets/axis/hd/research-light-1280.webp" alt="ResearchView with above-the-fold Synthesis Report, Domain Mode selector, and Edit in Doc Dock button" width="1280" height="800" loading="lazy" decoding="async" />
    <div class="vox-showcase-body">
<span class="vox-showcase-badge vox-showcase-badge--gold">investigación · Dirección multioleada</span>
<h3 class="vox-showcase-title">Investigación profunda &amp; cuarentena de Sócrates</h3>
      <p class="vox-showcase-desc">
Ejecuta arquetipos estadísticos + verificación previa de KB en vivo, cambia entre los modos <code>General | CodeGen | Scholarly | Shopping</code> y dirige el refinamiento <code>+1 Wave</code>.
      </p>
    </div>
  </div>

  <div class="vox-showcase-card">
    <img src="/assets/axis/hd/discovery-light-1280.webp" alt="Discovery chronicle view with passive Live auto-sync and direct jumps to Research, Memory, and Publications" width="1280" height="800" loading="lazy" decoding="async" />
    <div class="vox-showcase-body">
<span class="vox-showcase-badge">actividad · Rueda de descubrimiento</span>
<h3 class="vox-showcase-title">Crónica pasiva y saltos de superficie</h3>
      <p class="vox-showcase-desc">
Rastrea síntesis candidatas, afirmaciones y eventos de publicación mediante <code>Live auto-sync</code> pasivo con navegación de 1 clic entre superficies.
      </p>
    </div>
  </div>
</div>

Tutoriales paso a paso y guías de verificación:
- **[Investigación profunda, verificación previa de conocimiento y publicación en Scientia](../tutorials/tut-deep-research-and-scientia.mdx)**
- **[Gestión de bases de conocimiento, OpenWiki autorreparable y el Doc Studio](../tutorials/tut-knowledgebase-and-openwiki.mdx)**
- **[Verificación en vivo de Clavis multicuenta y telemetría](axis-accounts-and-telemetry-live-verification.md)**

## 7. Reparación en vivo de CV de etapa 1 en `#view=harness-health` (pasada 1 → pasada 2)

Siempre que un turno de chat modifique un archivo de UI (`.vox`, `.tsx`, `.svelte`, `.jsx`), `agent_loop.rs` ejecuta el CV Flywheel de 3 etapas configurado en **Loquela** ([`chat-auto-cv-flywheel-routing-ssot-2026.md`](../architecture/chat-auto-cv-flywheel-routing-ssot-2026.md)):

1. **Etapa 0 (Puerta de compilación VUV v2):** Ejecuta `vox check` sin advertencias y la validación WebIR de 35 comprobaciones en vistas `.vox` con `0` tokens de LLM.
2. **Etapa 1 (Resumen de reparación DOM / Axe / RGBA de GUI en vivo de `$0`):** Renderiza la ruta en vivo `crates/vox-gui/ui` en Chromium sin interfaz gráfica y evalúa la disposición, el contraste WCAG, el desbordamiento, la superposición y el desperdicio de espacio en blanco (`audits.ts` + `computeRgbaFrameCvMetrics`). En `#view=harness-health` (`HarnessHealthView.vox`), la pasada 1 detecta una barra de herramientas con salto de línea (`4` controles recortados), `1` infracción de contraste WCAG AA y `whitespaceWasteRatio = 0.354` (`> 0.300`), emitiendo un **`cv_digest` JSON de `221` tokens (presupuesto `<= 250`)** (`cv_digest.rs`) con un coste de visión de `$0` para que la pasada 2 converja a una puntuación de rúbrica de `0.936` (`0.000` de desperdicio de espacio en blanco, `0` controles recortados, `0` infracciones AA).
3. **Etapa 2 (VLM `Visus` con caché `BLAKE3` y `<ChatCvFlywheelReceipt>`):** Cuando `cv_mode` habilita la inspección VLM, enruta a través de `TaskCategory::Visus` con caché `BLAKE3` (VLM local `oMLX` o escalación a la nube) y monta un **`<ChatCvFlywheelReceipt>`** en línea con una lupa de barrido Antes/Después `clip-path: inset(...)` sin deformación (`+1 CV Pass`, `Promote Baseline`).

<div class="vox-showcase-grid">
  <div class="vox-showcase-card">
    <img src="/assets/axis/hd/cv-flywheel-before-light-1280.webp" alt="Live #view=harness-health Pass 1 Before Stage-1 CV Repair: 4 clipped controls, 1 AA contrast violation, and 0.354 whitespace waste" width="1280" height="800" loading="lazy" decoding="async" />
    <div class="vox-showcase-body">
<span class="vox-showcase-badge">Pasada 1 · Defecto en vivo en #view=harness-health</span>
<h3 class="vox-showcase-title">Salto de línea, recorte y fuga de contraste detectados en la barra de herramientas</h3>
      <p class="vox-showcase-desc">
Captura en vivo de Vox Axis que señala <code>4</code> controles recortados, <code>1</code> infracción de contraste WCAG AA y <code>whitespaceWasteRatio=0.354</code> (puntuación de rúbrica <code>0.832</code>) en un resumen JSON de etapa 1 de <code>221</code> tokens con un costo de visión de <code>$0</code>.
      </p>
    </div>
  </div>

  <div class="vox-showcase-card">
    <img src="/assets/axis/hd/cv-flywheel-after-light-1280.webp" alt="Live #view=harness-health Pass 2 After Stage-1 CV Repair: converged 0.936 rubric score with 0 clipped controls and 0 AA violations" width="1280" height="800" loading="lazy" decoding="async" />
    <div class="vox-showcase-body">
<span class="vox-showcase-badge vox-showcase-badge--gold">Pasada 2 · GUI en vivo convergida (0 infracciones)</span>
<h3 class="vox-showcase-title">Marco convergido de <code>HarnessHealthView.vox</code></h3>
      <p class="vox-showcase-desc">
Reparación en vivo registrada píxel a píxel dentro del shell idéntico (<code>0.936</code> de puntuación de rúbrica, <code>0.000</code> de desperdicio de espacio en blanco, <code>0</code> recortes, <code>0</code> infracciones de AA); recorre los fotogramas Claro y Oscuro en la <a href="/#in-chat-visual-self-repair">lupa deslizante de la página principal</a>.
      </p>
    </div>
  </div>
</div>

## 8. Estudio `MENS` en Rust puro, cortafuegos de 13 radios y servicio `oMLX` en Apple Silicon

Las superficies **`mens`** (`MensTrainingView`) y **`models`** (`ModelsView.vox`) supervisan el entrenamiento local de adaptadores y la inferencia de bucle invertido de baja latencia sin envoltorios de entrenamiento en Python ([`how-to-train-mens-macos-metal.md`](how-to-train-mens-macos-metal.md)):

- **Firewall de entrenamiento de 13 radios (`spoke-scope-policy.v1.yaml`):** `vox ci spoke-policy-guard` permite el entrenamiento QLoRA en `spoke:vox-lang`, `harness`, `spoke:vox-arch` y `oratio` (además de `ui-interop` experimental), mientras bloquea 8 emisores deterministas (`css`, `tailwind`, `sql`, `openapi`, `dockerfile`, `tauri-json`, `mermaid`, `visus-vlm`), respaldado por deduplicación de AST mediante **Tabulation MinHash de 64 permutaciones**, secuencias empaquetadas **`W-BFD`** y descontaminación **`HeldoutFirewall` de 16 suites** (`0` fugas).
- **Exportación `oMLX` en Apple Silicon y aceleración de prefijo KV:** `export_candle_qlora_to_mlx` transpone los factores Candle QLoRA (`Qwen3.5/3.8 0.8B–27B`) en `adapters.safetensors` deterministas a nivel de byte para `mlx-lm` / `oMLX`, junto con la exclusión mutua de memoria unificada mediante `preflight_omlx_metal_residency`. El loopback `oMLX (:8000/v1)` reutiliza cachés KV de prefijo híbridas Gated-DeltaNet + atención completa para una **aceleración de latencia p50 de `1.56×` (`-35.89%`)** con `100%` de paridad voraz (`12/12`), mientras que `vox mens serve` exige un `collateral_damage_report.json` `3×32` aprobado (caída de razonamiento `<= 5%`).

```bash
vox ci spoke-policy-guard
vox mens status
vox model list
```

## 9. Canalización de autoalojamiento `.vox` VUV v2 y recorrido automático de GUI en vivo con `BLAKE3`

Vox Axis hace dogfooding de VUV v2 directamente dentro de `crates/vox-gui/vox_src/` en 7 paneles del banco de trabajo (`ApprovalsView.vox`, `CommandCatalogForm.vox`, `GsdStudioView.vox`, `HarnessHealthView.vox`, `ModelsView.vox`, `PoliciesView.vox` y `SkillsPluginsView.vox`) y mantiene `voxlang.org` sincronizado visualmente mediante [`voxlang-dynamic-gui-autotour-cv-pipeline-2026.md`](../architecture/voxlang-dynamic-gui-autotour-cv-pipeline-2026.md):

```bash
VOX_SECRETS_BACKEND=env_only cargo run -p vox-cli -- ci gui-vuv-sync --check
```

1. **`vox ci gui-vuv-sync --check`** verifica la comprobación de tipos sin advertencias, la validación WebIR de 35 comprobaciones, la paridad byte a byte con `crates/vox-gui/ui/src/generated/vuv/*VuvDeck.tsx` y el cableado en vivo del host JSX.
2. **Manifiesto de recorrido y CV `BLAKE3` (`tour-manifest.v1.json` y `cv-before-after.v1.json`):** `frontpage-tour-capture.spec.ts` renderiza cada diapositiva del recorrido y el par Pasada-1/Pasada-2 de `#view=harness-health` a `2880×1800` píxeles físicos (`VOX_TOUR_DSF=2` con `--disable-partial-raster` y esperas de `Image.decode()` del lienzo), codifica con Sharp los recursos `.webp` claros y oscuros de `1280w` y `2560w` además de `axis_hero_tour.webp` (`<= 480 KiB`), y estampa resúmenes `BLAKE3` por recurso verificados en `.github/workflows/docs-deploy.yml`.
