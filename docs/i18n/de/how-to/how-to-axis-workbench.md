---
title: "Verwendung der Vox Axis Desktop-Workbench & Loquela-Steuerelemente"
description: "Navigieren Sie durch die 33 GUI-Oberflächen von Vox Axis, erkunden Sie die Codebasis-Metropole VRBS ROMA und die AQVAEDUCTUS-Kaskade, steuern Sie die Loquela-Haltungsregler sowie das oMLX-Routing auf Apple Silicon und inspizieren Sie die Live-CV-Reparatur (Pass-1/Pass-2) und die BLAKE3-Tour-Provenienz."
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

# Vox Axis Desktop-Workbench und Loquela-Steuerelemente verwenden

<!-- kb:summary -->
The Vox Axis Desktop Workbench (`vox-gui`, published at `vox-foundation/vox-axis`) is a native Tauri 2 operator console and spatial codebase simulator uniting multi-agent chat (`Loquela`), the `VRBS ROMA` isometric workspace metropolis, the `AQVAEDUCTUS` 4-gate hydraulic verification cascade, a non-modal multi-format Doc Studio (`DocReader`), local pure-Rust `MENS` and Apple Silicon `oMLX` model routing, and live Stage-1 visual self-repair across 33 catalog-generated surfaces (7 compiled directly from `.vox` via VUV v2).
<!-- /kb:summary -->

<div class="vox-media-frame">
  <img src="/assets/axis/axis_hero_tour.webp" alt="Animated WebP tour of Vox Axis: VRBS ROMA Codebase Simulator, Imperium Blast-Radius Inspector, Multi-Dock Chat, AQVAEDUCTUS Verification Cascade, Deep Research & Socrates NLI, Non-Modal Multi-Format Doc Studio, and Classical Roman Polychrome Themes" width="960" height="600" loading="lazy" decoding="async" />
  <div class="vox-media-caption">
<strong>Vox Axis Flaggschiff-Workbench-Tour (<a href="https://github.com/vox-foundation/vox-axis"><code>vox-foundation/vox-axis</code></a>)</strong>: <em>Fünf getaktete Stationen durch: [1] Blast-Radius-Inspektion für <code>VRBS ROMA</code> &amp; <code>Imperium</code>, [2] Multi-Dock-Chat mit <code>Loquela</code> + <code>AQVAEDUCTUS</code>, [3] 7 mit <code>.vox</code> kompilierte VUV v2-Decks, [4] das nicht-
  </div>
</div>

## Architektur & Workbench-Layout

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
<strong>Dual-Mode-Transport (<code>transport.ts</code>)</strong>: <em>Läuft offline im lokalen Modus über prozessinterne Tauri-2-IPC mit <code>VoxDb v100</code>-SQLite, <code>Clavis</code>-Geheimnissen im OS-Schlüsselbund und Apple-Silicon-<code>oMLX (:8000/v1)</code> über Loop
  </div>
</div>

## 1. Starten der Workbench

Starten Sie die Desktop-Shell aus dem Workspace-Stammverzeichnis über Cargo:

```bash
cargo run -p vox-cli --features gui -- gui
```

Drücken Sie **`Cmd+K`** (macOS) oder **`Ctrl+K`** (Windows/Linux), um die Universelle Funktionspalette (`1,444` Katalogoperationen, `424` Laufzeit-MCP-Werkzeuge) zu öffnen und durch alle **33 registrierten Oberflächen** zu springen, die in 5 Domänen organisiert sind:
1. **Betrieb (12 Ansichten):** `dashboard`, `chat`, `tasks`, `sub-agents`, `flow`, `mesh`, `runs`, `needs-you`, `approvals` (`.vox`), `policies` (`.vox`), `mercatus`, `gsd` (`.vox`)
2. **Entwickeln (8 Ansichten):** `console` (`0.0061 ms` p50 5-Shell-`OSC 633`-PTY + `!nu`-JSON-Pipelines), `catalog` (`.vox`), `skills` (`.vox`), `harness` (`AQVAEDUCTUS`), `harness-health` (`.vox`), `repository`, `browser`, `coderabbit`
3. **Wissen & Sokrates-Gate (6 Ansichten):** `vox-search`, `memory`, `activity`, `research`, `scientia`, `publications`
4. **Compute / MENS (4 Ansichten):** `mens`, `models` (`.vox`), `populi`, `oratio`
5. **System & `VRBS ROMA` (3 Ansichten):** `settings`, `explorer`, `gamify` (`VRBS ROMA`-Simulator)

Einen vollständigen visuellen Bildschirm-für-Bildschirm-Katalog aller 33 Ansichten finden Sie in der [**`vox-foundation/vox-axis`-README**](https://github.com/vox-foundation/vox-axis).

## 2. Erkundung von `VRBS ROMA` & der `AQVAEDUCTUS`-Verifikationskaskade

<div class="vox-showcase-grid">
  <div class="vox-showcase-card">
    <img src="/assets/axis/hd/urbs-civilization-light-1280.webp" alt="VRBS ROMA 3D/2.5D Codebase Simulator" width="1280" height="800" loading="lazy" decoding="async" />
    <div class="vox-showcase-body">
<span class="vox-showcase-badge vox-showcase-badge--gold">gamifizieren · VRBS ROMA</span>
<h3 class="vox-showcase-title">Lebendige, polychrome Metropole Rom &amp; Forma-Urbis-Radar</h3>
      <p class="vox-showcase-desc">
Berechnet topologische Kahn-Schichten (<code>L0</code>–<code>L5</code>) und Tarjan-SCCs über <code>134</code> Rust-Crates sowie polyglotte TypeScript-, Python- und Go-Module hinweg und lässt änderungsintensive Bezirke in Travertin-Quaderwerk und Terrakotta-Relief anschwellen.
      </p>
    </div>
  </div>

  <div class="vox-showcase-card">
    <img src="/assets/axis/hd/urbs-imperium-inspector-light-1280.webp" alt="Imperium Prefecture Blast-Radius DAG Inspector" width="1280" height="800" loading="lazy" decoding="async" />
    <div class="vox-showcase-body">
<span class="vox-showcase-badge vox-showcase-badge--gold">ImperiumInspector.tsx</span>
<h3 class="vox-showcase-title">Imperium Wirkungsradius-DAG-Inspektor</h3>
      <p class="vox-showcase-desc">

      </p>
    </div>
  </div>
</div>

## 3. Echtzeitsteuerung & Tastenbelegungen für die Loquela-Haltung

Die **Loquela**-Steuerleiste (`crates/vox-gui/ui/src/components/surfaces/Loquela/Loquela.tsx`) steuert, wie das Agent-Harness Modelle routet, Prompt-Präfixe zwischenspeichert, Kontext kompaktiert und UI-Mutationen in jedem Schritt überprüft:

| Tastenkombination | Steuerung | Auswirkung auf den Agent-Turn |
|---|---|---|
| `Alt+1` .. `Alt+4` | **Kognitive Kupplung** | Wechselt zwischen den Multi-Turn-Reparaturkaskaden `Free` (lokal: `MENS`/`oMLX`), `Efficient`, `Balanced` und `Genius`. |
| `Alt+R` | **Risikohaltung** | Wechselt zyklisch zwischen den Werkzeug-Genehmigungsgrenzen `Conservative`, `Balanced` und `Autonomous` (`BLAKE3/HMAC`-Belege werden in jedem Modus aufgezeichnet). |
| `Alt+C` | **Komprimierung & KV-Cache** | Passt `cl100k_base`-BPE-Token-Budgets (`2,400` / `4,000` / `8,000` Tokens bei 20 % Zielanker-Erhalt) sowie ephemeres KV-Prompt-Caching mit 3 Breakpoints an. |
| `Alt+/` | **Tastenbelegungs-HUD-Overlay** | Blendet das Live-Referenz-Overlay für Tastenkürzel ein oder aus (`loquela-keybind-hud-panel`). |
| **Loquela → CV-Flywheel** | `cv_mode` & `cv_max_passes` (`0..=5`) | Steuert die automatische visuelle Überprüfung nach dem Schreiben (`off \| auto \| dom \| vlm \| deep_audit`); `free` verbraucht keine kostenpflichtigen Vision-Tokens, während höhere Stufen Viewports, duale Themes und `TaskCategory::Visus`-Routen eskalieren. |

## 4. Klassische römische Polychromie & die 4 erzwungenen WCAG-Theme-Profile

Öffnen Sie **`Settings → Theme Contract`** (`settings`), um live zwischen den 4 Style-Dictionary-Theme-Profilen zu wechseln (überwacht durch den `vox-code-audit`-Detektor `vox/ui/theme-contract-drift` und selbst gehostete Font-Tokens für `Cinzel`, `EB Garamond`, `Inter` und `JetBrains Mono`):

<div class="vox-showcase-grid">
  <div class="vox-showcase-card">
    <img src="/assets/axis/hd/theme-light-1280.webp" alt="Imperial Carrara White and Gold Default Theme" width="1280" height="800" loading="lazy" decoding="async" />
    <div class="vox-showcase-body">
<span class="vox-showcase-badge vox-showcase-badge--gold">Hell · arkan &amp; Gletscher</span>
<h3 class="vox-showcase-title">Imperial Carrara Light &amp; Glacier-Profile</h3>
      <p class="vox-showcase-desc">
Warme Carrara-Marmor-Basis (Canvas <code>#FAF6EE</code>, gravierte Tinte <code>#1C140C</code>, AA-Antikmessing-Text <code>#7D5F20</code>, Malachit-Statussiegel <code>#1B6B3A</code>), die den WCAG-AA-Kontrast von <code>&gt;= 4.5:1</code> erfüllt.
      </p>
    </div>
  </div>

  <div class="vox-showcase-card">
    <img src="/assets/axis/hd/theme-dark-1280.webp" alt="Obsidian Basalt and Slate Dark Theme" width="1280" height="800" loading="lazy" decoding="async" />
    <div class="vox-showcase-body">
<span class="vox-showcase-badge">Dunkel · Schiefer &amp; hoher Kontrast</span>
<h3 class="vox-showcase-title">Obsidian Basalt Dark &amp; WCAG-AAA-Profile</h3>
      <p class="vox-showcase-desc">
Obsidian-Basaltoberflächen (<code>#0C0E10</code> / <code>#15191C</code> / <code>#1F262B</code>) mit Akzenten aus poliertem Messing (<code>#E2BE5B</code>) sowie Telemetriefeldern in tabellarischer Monospace-Schrift.
      </p>
    </div>
  </div>
</div>

## 5. Projektwerkzeuge für die Workbench bereitstellen

Jedes in `.vox` deklarierte `tool` wird sowohl zu einer geprüften sprachinternen Funktion als auch zu einem `BLAKE3/HMAC`-quittierten MCP-Werkzeug kompiliert, das im Fähigkeitskatalog der Workbench auffindbar ist:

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

## 6. Föderierte HippoRAG-Wissensdatenbank, nicht-modales Doc Studio & Deep Research

Vox Axis kombiniert 3-Shard-HippoRAG-Retrieval, Auto-Sync mit passiver Erkennung und Dokumentationsbearbeitung in mehreren Formaten ohne modale Fokusfallen:

- **Nicht-modales Multiformat-Dokumentendock (`DocViewerDrawer` + `DocReader`):** Öffnet sich rechts mit `aria-modal="false"`, sodass die angrenzende Arbeitsfläche interaktiv bleibt. Wechseln Sie zwischen den Modi **`Read | Split | Edit`** und den Breiten **`Split | Wide | Full`** für Markdown, MDX, AsciiDoc, JSON/JSONL, YAML/TOML, CSV/TSV und zeilennummerierten Quellcode (`.vox`, `.rs`, `.ts`, `.tsx`, `.sql`), einschließlich der Tier-2-Prüfung von `kb_heal_proposals` für selbstheilende AST-OpenWiki-Fences.
- **Föderierter 3-Schichten-Speicher (`MemoryView`):** Fragen Sie die Shards **`Repo-Local`**, **`Global Library` (`~/.vox/library/`)** und **`Vox Baseline`** über 4 Fail-Closed-Vertrauensstufen (`Untrusted < Advisory < Trusted < SystemVerified`) ab, wobei Tantivy 0.22 BM25, dichte Vektoren, `vox graph`-Kanten für 7 Sprachen und **HippoRAG Personalized PageRank + Leiden-Communities** zusammengeführt werden.
- **Deep Research & 7-stufige `Scientia` (`ResearchView`, `PublicationsView`):** Prüft lokale KB-Shards vorab, bevor `OpenAlex`/`arXiv`/`SearXNG` abgefragt werden, bewertet Aussagen mit 3-stufiger Socrates-NLI + Anti-Ouroboros-Taint-Tracking, unterstützt **`+1 Wave`**-Steuerung und bindet Dual-Reviewer-`ApprovalToken`s an `SHA3-256`-Inhalts-Digests für `arXiv.org`-`.tar.gz`-Pakete.

<div class="vox-showcase-grid">
  <div class="vox-showcase-card">
    <img src="/assets/axis/hd/doc-reader-light-1280.webp" alt="Non-modal DocViewerDrawer docked on the right beside MemoryView with Read Split Edit modes" width="1280" height="800" loading="lazy" decoding="async" />
    <div class="vox-showcase-body">
<span class="vox-showcase-badge vox-showcase-badge--gold">Doc Dock · Geteilt / Breit / Voll</span>
<h3 class="vox-showcase-title">Nicht-modales Multiformat-Dokumentenstudio</h3>
      <p class="vox-showcase-desc">
Bearbeiten Sie Markdown, MDX, AsciiDoc, JSON, YAML, TOML, CSV und Code in den Breiten <code>Split | Wide | Full</code>, während <code>Memory</code> oder <code>Research</code> live bleibt.
      </p>
    </div>
  </div>

  <div class="vox-showcase-card">
    <img src="/assets/axis/hd/memory-light-1280.webp" alt="MemoryView showing 3-layer Federated KB controls, Top-K Depth rotary dial, and provenance tags" width="1280" height="800" loading="lazy" decoding="async" />
    <div class="vox-showcase-body">
<span class="vox-showcase-badge vox-showcase-badge--gold">Speicher · HippoRAG KB</span>
<h3 class="vox-showcase-title">3-Ebenen-Retrieval &amp; <code>Open</code> in der App</h3>
      <p class="vox-showcase-desc">
Filtern Sie Repo-Local-, Global-Library- und Baseline-Kanon über 4 Fail-Closed-Vertrauensstufen mit 1-Klick-Übergabe per <code>Open</code> in das Doc Dock.
      </p>
    </div>
  </div>

  <div class="vox-showcase-card">
    <img src="/assets/axis/hd/research-light-1280.webp" alt="ResearchView with above-the-fold Synthesis Report, Domain Mode selector, and Edit in Doc Dock button" width="1280" height="800" loading="lazy" decoding="async" />
    <div class="vox-showcase-body">
<span class="vox-showcase-badge vox-showcase-badge--gold">Forschung · Multi-Wave-Steuerung</span>
<h3 class="vox-showcase-title">Deep Research &amp; Sokrates-Quarantäne</h3>
      <p class="vox-showcase-desc">
Statistische Archetypen + Live-KB-Preflight ausführen, zwischen den Modi <code>General | CodeGen | Scholarly | Shopping</code> wechseln und die <code>+1 Wave</code>-Verfeinerung steuern.
      </p>
    </div>
  </div>

  <div class="vox-showcase-card">
    <img src="/assets/axis/hd/discovery-light-1280.webp" alt="Discovery chronicle view with passive Live auto-sync and direct jumps to Research, Memory, and Publications" width="1280" height="800" loading="lazy" decoding="async" />
    <div class="vox-showcase-body">
<span class="vox-showcase-badge">Aktivität · Discovery-Schwungrad</span>
<h3 class="vox-showcase-title">Passive Chronik &amp; Oberflächensprünge</h3>
      <p class="vox-showcase-desc">
Verfolgt Kandidatensynthesen, Aussagen und Publikationsereignisse per passivem <code>Live auto-sync</code> mit oberflächenübergreifender 1-Klick-Navigation.
      </p>
    </div>
  </div>
</div>

Schritt-für-Schritt-Tutorials und Verifizierungsleitfäden:
- **[Deep Research, Wissens-Preflight & Scientia-Publikation](../tutorials/tut-deep-research-and-scientia.mdx)**
- **[Wissensdatenbanken, selbstheilendes OpenWiki und das Doc Studio verwalten](../tutorials/tut-knowledgebase-and-openwiki.mdx)**
- **[Live-Verifizierung für Multi-Account-Clavis & Telemetrie](axis-accounts-and-telemetry-live-verification.md)**

## 7. Live `#view=harness-health`: Durchlauf 1 → Durchlauf 2, Stufe-1-CV-Reparatur

Immer wenn ein Chat-Durchgang eine UI-Datei (`.vox`, `.tsx`, `.svelte`, `.jsx`) ändert, führt `agent_loop.rs` das in **Loquela** konfigurierte 3-stufige CV-Flywheel aus ([`chat-auto-cv-flywheel-routing-ssot-2026.md`](../architecture/chat-auto-cv-flywheel-routing-ssot-2026.md)):

1. **Stufe 0 (VUV v2 Compile-Gate):** Führt `vox check` ohne Warnungen und eine WebIR-Validierung mit 35 Prüfungen auf `.vox`-Views mit `0` LLM-Tokens aus.
2. **Stage 1 (`$0` Live-GUI DOM / Axe / RGBA Repair Digest):** Renders the live `crates/vox-gui/ui` route in headless Chromium and evaluates layout, WCAG contrast, overflow, overlap, and whitespace waste (`audits.ts` + `computeRgbaFrameCvMetrics`). On `#view=harness-health` (`HarnessHealthView.vox`), Pass 1 detects a wrapped toolbar (`4` clipped controls), `1` WCAG AA contrast violation, and `whitespaceWasteRatio = 0.354` (`> 0.300`), emitting a **`221`-token (`<= 250` budget) JSON `cv_digest`** (`cv_digest.rs`) at `$0` vision cost so Pass 2 converges to a `0.936` rubric score (`0.000` whitespace waste, `0` clipped controls, `0` AA violations).
3. **Stufe 2 (`BLAKE3`-gecachtes `Visus`-VLM & `<ChatCvFlywheelReceipt>`):** Wenn `cv_mode` die VLM-Inspektion aktiviert, erfolgt das Routing über die `BLAKE3`-gecachte `TaskCategory::Visus` (lokales `oMLX`-VLM oder Cloud-Eskalation), und **`<ChatCvFlywheelReceipt>`** wird inline mit einer nicht gestauchten `clip-path: inset(...)`-Vorher/Nachher-Wischlupe (`+1 CV Pass`, `Promote Baseline`) eingebunden.

<div class="vox-showcase-grid">
  <div class="vox-showcase-card">
    <img src="/assets/axis/hd/cv-flywheel-before-light-1280.webp" alt="Live #view=harness-health Pass 1 Before Stage-1 CV Repair: 4 clipped controls, 1 AA contrast violation, and 0.354 whitespace waste" width="1280" height="800" loading="lazy" decoding="async" />
    <div class="vox-showcase-body">
<span class="vox-showcase-badge">Durchlauf 1 · Live-Fehler #view=harness-health</span>
<h3 class="vox-showcase-title">Erkannt: Toolbar-Umbruch, Clipping &amp; Kontrastleck</h3>
      <p class="vox-showcase-desc">
Live-Erfassung mit Vox Axis, die <code>4</code> abgeschnittene Steuerelemente, <code>1</code> WCAG-AA-Kontrastverstoß und <code>whitespaceWasteRatio=0.354</code> (Rubrik-Score <code>0.832</code>) in einem Stage-1-JSON-Digest mit <code>221</code> Tokens bei <code>$0</code> Vision-Kosten meldet.
      </p>
    </div>
  </div>

  <div class="vox-showcase-card">
    <img src="/assets/axis/hd/cv-flywheel-after-light-1280.webp" alt="Live #view=harness-health Pass 2 After Stage-1 CV Repair: converged 0.936 rubric score with 0 clipped controls and 0 AA violations" width="1280" height="800" loading="lazy" decoding="async" />
    <div class="vox-showcase-body">
<span class="vox-showcase-badge vox-showcase-badge--gold">Durchlauf 2 · Konvergierte Live-GUI (0 Verstöße)</span>
<h3 class="vox-showcase-title">Konvergierter <code>HarnessHealthView.vox</code>-Frame</h3>
      <p class="vox-showcase-desc">

      </p>
    </div>
  </div>
</div>

## 8. `MENS`-Studio in reinem Rust, 13-Speichen-Firewall & `oMLX`-Serving auf Apple Silicon

Die Oberflächen **`mens`** (`MensTrainingView`) und **`models`** (`ModelsView.vox`) überwachen lokales Adapter-Training und Loopback-Inferenz mit niedriger Latenz ohne Python-Trainings-Wrapper ([`how-to-train-mens-macos-metal.md`](how-to-train-mens-macos-metal.md)):

- **13-Spoke-Trainings-Firewall (`spoke-scope-policy.v1.yaml`):** `vox ci spoke-policy-guard` erlaubt QLoRA-Training für `spoke:vox-lang`, `harness`, `spoke:vox-arch` und `oratio` (sowie experimentelles `ui-interop`), während 8 deterministische Emitter blockiert werden (`css`, `tailwind`, `sql`, `openapi`, `dockerfile`, `tauri-json`, `mermaid`, `visus-vlm`), gestützt auf **64-Permutationen-Tabulation-MinHash**-AST-Deduplizierung, gepackte **`W-BFD`**-Sequenzen und **16-Suite-`HeldoutFirewall`**-Dekontamination (`0` Leaks).
- **Apple Silicon `oMLX` Export & Prefix-KV Speedup:** `export_candle_qlora_to_mlx` transposes Candle QLoRA factors (`Qwen3.5/3.8 0.8B–27B`) into byte-deterministic `mlx-lm` / `oMLX` `adapters.safetensors`, paired with `preflight_omlx_metal_residency` unified-memory mutual exclusion. Loopback `oMLX (:8000/v1)` reuses hybrid Gated-DeltaNet + full-attention prefix KV caches for a **`1.56×` p50 latency speedup (`-35.89%`)** with `100%` greedy parity (`12/12`), while `vox mens serve` enforces a passing `3×32` `collateral_damage_report.json` (`<= 5%` reasoning drop).

```bash
vox ci spoke-policy-guard
vox mens status
vox model list
```

## 9. `.vox` VUV v2 Self-Hosting & `BLAKE3` Live-GUI-Auto-Tour-Pipeline

Vox Axis nutzt VUV v2 im Eigenbetrieb (Dogfooding) direkt in `crates/vox-gui/vox_src/` über 7 Workbench-Decks (`ApprovalsView.vox`, `CommandCatalogForm.vox`, `GsdStudioView.vox`, `HarnessHealthView.vox`, `ModelsView.vox`, `PoliciesView.vox` und `SkillsPluginsView.vox`) und hält `voxlang.org` über [`voxlang-dynamic-gui-autotour-cv-pipeline-2026.md`](../architecture/voxlang-dynamic-gui-autotour-cv-pipeline-2026.md) visuell synchron:

```bash
VOX_SECRETS_BACKEND=env_only cargo run -p vox-cli -- ci gui-vuv-sync --check
```

1. **`vox ci gui-vuv-sync --check`** überprüft warnungsfreie Typprüfung, WebIR-Validierung mit 35 Prüfungen, Byte-für-Byte-Parität mit `crates/vox-gui/ui/src/generated/vuv/*VuvDeck.tsx` und Live-JSX-Host-Anbindung.
2. **`BLAKE3`-Tour- & CV-Manifest (`tour-manifest.v1.json` & `cv-before-after.v1.json`):** `frontpage-tour-capture.spec.ts` rendert jede Tour-Folie und das Pass-1/Pass-2-Paar von `#view=harness-health` mit `2880×1800` physischen Pixeln (`VOX_TOUR_DSF=2` mit `--disable-partial-raster` und Wartezeiten auf Canvas-`Image.decode()`), kodiert mit Sharp `.webp`-Assets in `1280w` und `2560w` (Light & Dark) sowie `axis_hero_tour.webp` (`<= 480 KiB`) und versieht jedes Asset mit einem `BLAKE3`-Digest, der in `.github/workflows/docs-deploy.yml` geprüft wird.
