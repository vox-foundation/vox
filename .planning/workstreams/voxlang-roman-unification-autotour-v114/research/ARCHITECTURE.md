# Architecture, Layout & Classical Roman Polychrome Design System (`v11.4`)

**Milestone:** `v11.4` (`voxlang-roman-unification-autotour-v114`)  
**Date:** 2026-12-09  
**Scope:** Unifying `voxlang.org` (`docs-astro/` + `docs/src/index.mdx`) and the three public repository entrypoints (`README.md`, `crates/vox-gui/README.md`, `docs-astro/README.md`) around Vox Axis's shipped Classical Roman Polychrome design system, redesigning the frontpage narrative around `<VoxPlayground />` + live `<VoxGuiTourCarousel />` + `<VoxInsideCodex />`, and deduplicating every graphic asset across the 4-repository federation.

---

## Executive Diagnosis: Why `voxlang.org` Feels Split-Brained Today

Inspecting `crates/vox-gui/ui/src/` beside `docs-astro/src/` exposes four concrete architectural disconnects:

1. **Palette & Materiality Split-Brain:** Vox Axis (`crates/vox-gui/ui/src/styles/tokens.generated.css`, `tokens.slate.generated.css`, `index.css`) renders an unmistakable **Living Polychrome Rome** aesthetic — sunlit Imperial Carrara marble (`#FAF6EE` → `#E5D9C3`), deep sepia-espresso engraved ink (`#1C140C`), antique burnished brass (`#D4AF37` / `#C59B27` / `#B8860B`), laurel malachite (`#1B6B3A`), terracotta (`#8F4B0A`), and crimson wax-seal oxblood (`#9E2B25`), paired with obsidian basalt (`#0c0e10` → `#1f262b`) in dark mode. By contrast, `docs-astro/src/styles/reader-layout.css:23-69`, `VoxCarousel.astro:131-249`, and `VoxPlayground.astro:207-295` wrap those Roman screenshots inside **cold Tailwind SaaS slate-and-neon-cyan boxes** (`#0b0f19`, `#22d3ee`, `#38bdf8`, `rgba(34, 211, 238, 0.72)`).
2. **Missing Self-Hosted Roman Display Fonts on `voxlang.org`:** `docs-astro/src/styles/reader-layout.css:12` declares `--font-display: 'Cinzel', 'Palatino', ...`, yet `docs-astro/public/fonts/` only ships `arimo/*.woff2` for diagrams — it **never copies or declares `@font-face` for `Cinzel-SemiBold.woff2` (`24 KiB`) or `EBGaramond-Italic.woff2` (`18 KiB`)** from `crates/vox-gui/ui/public/fonts/`. Visitors without `Cinzel` installed locally never see Trajan epigraphic capitals on `voxlang.org`.
3. **Carousel Prose Bloat & Dual-Carousel Fatigue:** `docs/src/index.mdx` mounts `<VoxCarousel>` **twice** (`<VoxGuiTourCarousel />` with 10 tabs at line 126; `<VoxSubsystemsCarousel />` with 12 tabs at line 165 = **22 tiny carousel tabs on one page**). Worse, `VoxCarousel.astro:109-125` renders a 4-part prose block (`what` + a 3-row `<dl>` for `Why it is built this way`, `For AI-written code`, `For the person using it`) beneath every `16:10` screenshot, consuming ~260px of vertical height and stealing visual hierarchy from the live GUI capture.
4. **Triple-Repeated Single-Source Pitch:** `docs/src/index.mdx` lectures the reader on single-source `.vox` projection three separate times: in the `1 min` card (`lines 56-73`), `<VoxPlayground />` (`lines 116-120`), and `## Why Vox` + `schema-fragmentation.webp` (`lines 136-157`).

---

## 1. Authentic Classical Roman Polychrome Design System (Extracted from `vox-gui`)

All new frontpage Astro components (`reader-layout.css`, `VoxPlayground.astro`, `VoxCarousel.astro`, `VoxCvBeforeAfterLoupe.astro`, `VoxInsideCodex.astro`) and all regenerated graphics MUST draw exclusively from Vox Axis's audited token contract (`crates/vox-gui/ui/src/styles/tokens*.generated.css` and `crates/vox-gui/ui/src/index.css`). **Zero electric cyan (`#22d3ee` / `#06b6d4`) neon glow boxes** on frontpage chrome.

### 1.1 Canonical Dual-Polarity Color Tokens

Grounded in `crates/vox-gui/ui/src/styles/tokens.generated.css:2-73` (`arcane` Light) and `tokens.slate.generated.css:2-73` + `index.css:1090-1884` (`void`/`slate` Obsidian Dark, elevated with burnished brass borders so dark mode stays Roman rather than generic IDE slate):

| Semantic Role | Light Mode: **Imperial Carrara** (`:root[data-theme='light']` / `arcane`) | Dark Mode: **Obsidian Basalt & Brass** (`:root` default / `void` + `slate`) | Source Anchor in `crates/vox-gui/ui/src/` |
| :--- | :--- | :--- | :--- |
| **Page / Sanctuary Base** | `#FAF6EE` (`--color-carrara-50`) | `#0C0E10` (`--color-basalt-900`) | `tokens.generated.css:12,52`, `tokens.slate.generated.css:23,52` |
| **Card / Tablet Surface** | `#F5EFE2` (`--color-carrara-100`) | `#15191C` (`--color-basalt-800`) | `tokens.generated.css:13,53`, `tokens.slate.generated.css:21,53` |
| **Elevated / Cornice Band** | `#EFE6D5` → `#E5D9C3` (`--color-carrara-200..300`) | `#1F262B` (`--color-basalt-700`) | `tokens.generated.css:14-15,54`, `tokens.slate.generated.css:20,54` |
| **Recessed Code / PTY Well** | `#0F1318` (`linear-gradient(180deg, #141920, #0C1014)`) with `#F8ECC2` code ink | `#0A0C0D` (`--color-basalt-950`) with `#F3E5AB` / `#E2E8F0` code ink | `index.css:1864-1883` (`.vox-terminal-well`), `tokens.generated.css:24` |
| **Primary Engraved Ink** | `#1C140C` (`--color-carrara-ink`, `15.4:1` on `#FAF6EE`) | `#F5EFE2` / `#F1F5F9` (warm ivory / crisp parchment) | `tokens.generated.css:16,55`, `tokens.slate.generated.css:55` |
| **Secondary Body Ink** | `#3E2F1D` (`--color-carrara-ink-soft`, `10.6:1`) | `#D8CBB0` / `#CBD5E1` (aged vellum / ash) | `tokens.generated.css:17,56`, `index.css:1876` |
| **Muted Epigraphic Ink** | `#553D22` (`--color-carrara-ink-muted`, `7.8:1`) | `#A89D8E` / `#94A3B8` (`>= 4.8:1` AA) | `tokens.generated.css:18,57`, `index.css:267` |
| **Subtle Hairline / Seam** | `rgba(184, 134, 11, 0.34)` (`--color-border-subtle`) | `rgba(197, 155, 39, 0.32)` over `#2B343A` (`--color-basalt-600`) | `tokens.generated.css:58`, `index.css:1721,1808` |
| **Strong Cornice Border** | `#C59B27` / `#B88E28` (`rgba(184, 134, 11, 0.68)`) | `#B88E28` / `#9A7B2C` (`1.5px solid`) | `index.css:462,1409,1558,1867` |
| **Primary Accent (Roman Gold / Brass)** | `#7D5F20` text (`6.0:1` AA) · `#C59B27` / `#D4AF37` fill | `#E2BE5B` / `#E0C478` text (`10.2:1` AA) · `#D4AF37` border | `tokens.generated.css:32-36,60`, `index.css:1793-1798` |
| **Laurel / Malachite Pass** | `#1B6B3A` (`--color-emerald-600`) / `#14532D` text | `#228B4E` fill / `#79C8BA` (`--color-verdigris-300`) badge ink | `tokens.generated.css:37-43,48`, `index.css:1741-1753` |
| **Terracotta Warn / Kiln** | `#8F4B0A` (`--color-terracotta-600`) / `#D98B6A` (`-400`) | `#D98B6A` / `#E0C478` (`>= 5.4:1` AA) | `tokens.generated.css:44-45,50`, `pbrMaterials.ts:188` |
| **Oxblood / Wax-Seal Crimson** | `#9E2B25` (`--color-oxblood-600`) / `#7F1D1D` enameled | `#F87171` status text / `#7F1D1D` enameled seal | `tokens.generated.css:46-47,49`, `index.css:1755-1766` |
| **Travertine Daylight (Alt)** | `#F6F1E7` / `#F4EEE1` / `#ECE5D6` (`--color-travertine-50..200`) | — (used for nested subwells & ashlar stone courses) | `tokens.travertine.generated.css:25-31`, `pbrMaterials.ts:147` |

> [!IMPORTANT]
> **WCAG 2.1 AA Contrast Gate (`>= 4.5:1`):** `docs-astro/tests/suite-portal-showcase.spec.ts:232-302` programmatically computes luminance contrast across every frontpage button, badge, tab, kicker, and title in both `light` and `dark` themes. Never place raw `#D4AF37` text directly on `#FAF6EE` (`2.1:1` — fails AA); always use `--color-gold-700` (`#7D5F20`, `6.0:1`) or `#5C4014` (`8.5:1`) for gold-accented text on Carrara light surfaces, and `#E2BE5B` / `#F3E5AB` (`>= 10.2:1`) on Obsidian basalt dark surfaces.

### 1.2 Border, Relief, Cornice & Plaque Rules

Do **not** use flat `1px solid rgba(71, 85, 105, 0.48)` dark-SaaS cards or blurry neon `box-shadow: 0 0 32px rgba(34, 211, 238, 0.25)`. Use Vox Axis's physical architectural relief rules from `crates/vox-gui/ui/src/index.css`:

1. **Chiseled Stone Tablets (`.vox-roman-tablet`, adapted from `.vox-marble-tablet` & `.vox-recessed-tablet`, `index.css:456-468, 1565-1584`):**
   - **Light (`Carrara`):** `background: linear-gradient(180deg, #FCF9F2 0%, #F4ECDC 100%)`; `border: 1.5px solid #C59B27`; `border-radius: 12px`; `box-shadow: 0 6px 18px rgba(28, 20, 12, 0.14), inset 0 1.5px 0 rgba(255, 255, 255, 0.92), inset 0 -1px 0 rgba(158, 123, 47, 0.35)`.
   - **Dark (`Obsidian`):** `background: linear-gradient(180deg, #171C21 0%, #101418 100%)`; `border: 1.5px solid rgba(197, 155, 39, 0.48)`; `box-shadow: 0 10px 26px rgba(0, 0, 0, 0.52), inset 0 1px 0 rgba(212, 175, 55, 0.22), inset 0 -1.5px 0 rgba(0, 0, 0, 0.7)`.
2. **Entablature / Cornice Header Strips (`index.css:403-408, 1402-1429`):**
   - **Light:** `background: linear-gradient(180deg, #F3ECE0 0%, #E2D5BE 100%)`; `border-bottom: 2px solid #B88E28`.
   - **Dark:** `background: linear-gradient(180deg, #1E242B 0%, #14181D 100%)`; `border-bottom: 1.5px solid rgba(184, 142, 40, 0.55)`.
3. **3D Cast-Brass Primary Plaques & Active Tabs (`.vox-brass-plaque-btn`, `index.css:384-392, 1598-1654`):**
   - **Light & Primary CTA:** `background: linear-gradient(180deg, #F8ECC2 0%, #E5C773 48%, #BE942A 100%)`; `border: 1.5px solid #8C6214`; `color: #1C140C !important`; `box-shadow: 0 2px 6px rgba(28, 20, 12, 0.24), inset 0 1px 0 rgba(255, 255, 255, 0.85), inset 0 -1.5px 0 rgba(120, 83, 18, 0.45)`.
   - **Dark Active Tab:** `background: linear-gradient(180deg, #3B3321 0%, #241E12 100%)`; `border: 1.5px solid #D4AF37`; `color: #FEF3C7`.
4. **Pipe-Segmented Cast-Brass Control Bars (`.vox-segmented-brass-bar`, `index.css:1669-1738`):**
   - Used for mode switches (`[Pass 1 | Split 50/50 | Pass 2]`, `[Light | Dark]`, compiler target tabs) with flush `1px solid rgba(140, 98, 20, 0.45)` vertical dividers instead of floating pill clutter.
5. **Corner Architectonic Ticks & Tapered Brass Rules (`.vox-tick-tl`, `.vox-tick-tr`, `.vox-rule`, `index.css:170-215`):**
   - `11px × 11px` L-shaped brass corner ticks (`top: 9px; left/right: 9px; border-top/left: 1px solid #C59B27`) on hero & codex tablets, plus `1px` tapered brass section rules (`linear-gradient(90deg, #C59B27, transparent)`), underlining section headers rather than capping them (`ds-section-head`, `index.css:223-237`).

### 1.3 Typography Pairings & Self-Hosted Font Fix

Copy `Cinzel-SemiBold.woff2` (`24 KiB`) and `EBGaramond-Italic.woff2` (`18 KiB`) from `crates/vox-gui/ui/public/fonts/` into `docs-astro/public/fonts/` and declare `@font-face` (`font-display: swap`) at the top of `docs-astro/src/styles/reader-layout.css` (matching `crates/vox-gui/ui/src/styles/fonts.css:4-24`).

| Token | Stack | Exact Frontpage Usage | Tracking / Numeric Rules |
| :--- | :--- | :--- | :--- |
| `--font-display` | `'Cinzel', 'Palatino', 'Palatino Linotype', 'Book Antiqua', Georgia, serif` | Hero `<h1>`, section `<h2>` headers, Roman numeral badges (`I`–`VI`), cast-brass CTA plaques, and Codex domain titles | `letter-spacing: 0.04em` on titles; `0.08em–0.12em` + `uppercase` on small `11px–12px` kickers/plaques (`index.css:218-221, 357-359`) |
| `--font-serif` | `'Palatino', 'Palatino Linotype', 'Book Antiqua', 'EB Garamond', Georgia, serif` | Hawthorne epigraph, architectural subtitles, and Codex domain mottos | `font-style: italic` on epigraphs/Latin tags; `line-height: 1.55` |
| `--font-sans` | `'Inter', system-ui, -apple-system, BlinkMacSystemFont, 'Segoe UI', sans-serif` | Dense technical prose, table cells, Diátaxis links, and Starlight doc body (retains fast technical scannability across 200+ doc pages) | `font-variant-numeric: tabular-nums` on benchmarks (`82.0% vs 68.0%`, `p = 0.0031`) |
| `--font-mono` | `'JetBrains Mono', 'Fira Code', ui-monospace, 'SFMono-Regular', monospace` | Strictly scoped to `.vox` / SQL / Rust / TS code editors, CLI command pills (`vox check`), and Stage-1 JSON digests | `font-variant-ligatures: none`, `font-size: 0.76rem–0.82rem` |

> [!WARNING]
> **Humanist Readability & `LEXICON` Discipline (`crates/vox-gui/ui/src/__tests__/englishVocabulary.test.ts`):** Never use pseudo-Latin `U → V` gimmicks (`BVILD`, `RVN`, `CLAVIS` with fake Vs) in UI prose or buttons. Classical epigraphic names (`VRBS ROMA`, `AQVAEDUCTUS`, `CONCILIVM`, `SCIENTIA`, `MENS`) appear ONLY as **secondary classical domain subtitles/badges** paired immediately with their plain-English `LEXICON` title (`crates/vox-gui/ui/src/lib/lexicon.ts:6-92`), e.g., **`I · Compiler & UI Totality`** *(Fabrica · `vox check`)*, **`III · Spatial Workbench & Verification`** *(Vrbs Roma & Aqvaeductus)*.

### 1.4 Canonical Roman Architectural Motifs Across the 6 Vox Domains

Extracted from `RomanIcons.tsx`, `RomanCrestPlate.tsx`, `RomanRotaryKnob.tsx`, `RomanSurfaceHeader.tsx`, `pbrMaterials.ts`, `urbsSceneRig.v1.ts`, and `HarnessRiverPanel.tsx`:

| Classical Domain | Vox Axis Surface & Code Anchor | Visual Motif & Semiotic Mechanics |
| :--- | :--- | :--- |
| **`VRBS ROMA`** *(Spatial Codebase Metropolis)* | `GamifyView.tsx`, `LudusSandbox.tsx`, `urbsSceneRig.v1.ts`, `ImperiumInspector.tsx`, `pbrMaterials.ts` | 6 Kahn dependency tiers (`L0` coastal foundations → `L5` Acropolis temple) rendered in pitted travertine ashlar & terracotta imbrex roof tiles (`pbrMaterials.ts:141-217`), `8000ms` periodic crowds/flocks (`periodicLoopClock.ts`), and `Imperium` blast-radius slabs. |
| **`AQVAEDUCTUS`** *(4-Gate Verification Cascade)* | `HarnessRiverPanel.tsx`, `castellumSceneRig.v1.ts`, `VerificationFunnelFooter.tsx`, `RomanIcon.aqueductArch` | Multi-tier stone aqueduct castellum routing local `MENS`/`oMLX` → hybrid → frontier channels through 4 bronze sluice gates (`AST Parse` → `Typecheck/VUV` → `TOESTUB` → `Tests`), clipped strictly inside `[u, v]` water troughs (`outOfMaskWaterFlowRatio = 0`). |
| **`CONCILIVM`** *(Causal Multi-Agent Senate)* | `ConciliumView.tsx`, `CausalSwimlanePanel.tsx`, `SharedSequenceBoard.tsx` | Parallel agent swimlanes ordered by `traceparent` + monotonic `#seq` bulletin stamps and SQLite hopper file locks (`ADR-025`) — styled as inlaid curia senatorial registers. |
| **`LOQVELA` & `VISUS`** *(Posture Bar & CV Self-Repair)* | `Loquela.tsx`, `DriveConsole.tsx`, `RomanRotaryKnob.tsx`, `ChatCvFlywheelReceipt` | Single-row posture console (`Free | Efficient | Balanced | Genius`, `Alt+1..4`), knurled cast-brass rotary detents (`RomanRotaryKnob.tsx:226-331`), `BLAKE3/HMAC` wax-seal receipts (`RomanWaxSealBadge`), and `$0` Stage-1 Before/After wipe loupe. |
| **`SCIENTIA`** *(HippoRAG KB & 7-Stage Preprints)* | `ScientiaSurface.tsx`, `MemoryView.tsx`, `DocViewerDrawer.tsx`, `RomanIcon.scrollTabula` | Celsus Library codex: 3 isolated shards (`Repo-Local`, `Global Library`, `Vox Canon`), 4-tier prompt-injection quarantine, enameled malachite (`CORROBORATED`, `#1B5E3A`) vs. oxblood (`CONTESTED`, `#7F1D1D`) Socrates NLI plaques, and `ApprovalToken` `arXiv` bundles. |
| **`MENS` & `CLAVIS`** *(Foundry QLoRA & Vault)* | `MensTrainingView.tsx`, `MensCorpusStudioPanel.tsx`, `SettingsView.tsx`, `RomanIcon.anvilForge` | Roman forge & aerarium treasury: pure-Rust Candle QLoRA kiln (`Qwen3.5/3.8 0.8B–27B`), byte-deterministic Apple Silicon `oMLX` LoRA export, 8-spoke `spoke-scope-policy` firewall, `Clavis` secret vault, and `vox-crypto` boundary. |

---

## 2. Frontpage Narrative & Section Architecture (`docs/src/index.mdx`)

### 2.1 Top-to-Bottom Information Architecture (Zero Redundancy)

Every concept appears **once**, in strict progressive order from *what it is* → *what the compiler emits* → *live desktop GUI proof* → *the 6 architectural subsystems inside* → *empirical evidence, honest tradeoffs & docs map*:

```mermaid
flowchart TD
    S1["1. Hero Sanctuary + Hawthorne Bust Epigraph + vox_hero_banner.webp + 3 Roman Entry Tablets"]
    S2["2. What the compiler produces — VoxPlayground.astro (1 .vox source -> 6 real outputs; replaces ## Why Vox)"]
    S3["3. Vox Axis, the desktop app — VoxGuiTourCarousel.astro (1-line caption + pill bar) + paired VoxCvBeforeAfterLoupe.astro"]
    S4["4. What is inside — NEW VoxInsideCodex.astro (6 Roman Polychrome Bento Tablets I-VI + basalt proof drawers)"]
    S5["5. Empirical Benchmark Tablet (82.0% vs 68.0%, p=0.0031) + Honest Tradeoffs/Status details + 4-Repo & Diataxis Map"]
    S1 --> S2 --> S3 --> S4 --> S5
```

| Order | Heading / Anchor in `docs/src/index.mdx` | Component / Markup | Single Narrative Job (Why Nothing Below Repeats It) |
| :--- | :--- | :--- | :--- |
| **1a** | `<div class="vox-home-hero">` (`data-testid="vox-suite-portal-hero"`) | Hero + Hawthorne bust (`66×96`) + 3 cast-brass/marble CTAs + preloaded `vox_hero_banner.webp` (`1376×459`, `fetchpriority="high"`) | Establishes identity, pre-1.0 research honesty (`Workspace 0.6.0 · Apache-2.0`), classical literary lineage, and the 3-pillar visual panorama (`Syntax-K + VUV v2` · `Vox Axis` · `HippoRAG + MENS`) in `< 200 KB` eager bytes. |
| **1b** | `## Pick your starting point` (`data-testid="progressive-onboarding-tiers"`) | 3 equal-height Roman Stone Entry Tablets (`I · 1 min: Inspect compiler output`, `II · 5 min: Build web or Tauri 2`, `III · 15 min: Supervise agents in Axis`) | Routes 3 visitor personas cleanly with Carrara/Obsidian stone relief + gold, terracotta-bronze, and laurel-emerald top architrave accents (`<= 2px` row height alignment at `1280×800` and `1440×900`). |
| **2** | `<a id="try-it"></a>` `## What the compiler produces` | `<VoxPlayground />` (restyled in Obsidian basalt + burnished brass cornice + Roman schematic SVG palette) | **Demonstrates single-source `.vox` → 6 targets (`Run`, `SQL`, `Rust`, `TS Client`, `React UI`, `MCP`) interactively ONCE.** Completely eliminates the separate `## Why Vox` prose lecture and `schema-fragmentation.webp`! |
| **3** | `<a id="vox-axis-workbench"></a>` `## Vox Axis, the desktop app` | Compact `<VoxGuiTourCarousel />` (10 `16:10` live Light/Dark captures) + **integrated sub-panel** `<VoxCvBeforeAfterLoupe />` (`id="in-chat-visual-self-repair"`) | Makes the live `2880×1800` (`1280w`/`2560w`) Tauri 2 workbench screenshots the visual centerpiece, paired directly with the interactive Pass-1 → Pass-2 `$0` Stage-1 CV repair wipe loupe from the same GUI pipeline. |
| **4** | `<a id="what-is-inside"></a>` `## What is inside` | **NEW `<VoxInsideCodex />`** (`docs-astro/src/components/VoxInsideCodex.astro`, `data-testid="vox-inside-codex"`) | Replaces `<VoxSubsystemsCarousel />`. Presents Vox's 6 architectural pillars as a **2×3 Polychrome Roman Tablet Matrix (`I`–`VI`)** with domain crests, concrete metrics, and toggleable basalt CLI/`.vox` proof drawers. |
| **5** | `## Empirical benchmark, tradeoffs & documentation` | Roman Bronze Benchmark Callout (`82.0% vs 68.0%`, `McNemar p = 0.0031` + methodology caveat), 2 `<details class="vox-details-card">` drawers (Tradeoffs + 5-row Status Snapshot), compact 4-Repo Federation strip, and Diátaxis table | Preserves every factual benchmark caveat, pre-1.0 constraint (`VOX_REPO_ROOT`), 4-repo boundary, and Diátaxis entry point in a clean, scannable closing ledger. |

> [!CAUTION]
> **Two Hard CI Gates Must Update When Removing `## Why Vox` from `docs/src/index.mdx`:**
> 1. **Retire `"why_vox"` from `crates/vox-doc-pipeline/src/pipeline/lint.rs:556`:** Change `const SYNCED_BLOCKS: &[&str] = &["why_vox"];` to `const SYNCED_BLOCKS: &[&str] = &[];` (matching the 2026-07-23 retirement of `how_vox` and `tier_table` documented at `lint.rs:550-555`), and update the fixture test in `crates/vox-doc-pipeline/src/pipeline/mod.rs:859-885` so `README.md` keeps `## Why Vox` for GitHub readers without forcing `docs/src/index.mdx` to duplicate `<VoxPlayground />`.
> 2. **Update `docs-astro/tests/suite-portal-showcase.spec.ts:102-115, 205-210`:** Replace `#why-vox` and `schema-fragmentation.webp` assertions with `#what-is-inside` / `page.getByTestId('vox-inside-codex')` visibility, contrast, and `<= 2px` grid-row alignment assertions.

---

### 2.2 Central Anchor Redesign: Collapsing `<VoxCarousel>` Caption Bloat + Pairing `<VoxCvBeforeAfterLoupe>`

#### Problem Measured in `VoxCarousel.astro` Today
In `docs-astro/src/components/VoxCarousel.astro:109-125`, every slide renders:
- `.carousel-badge` (`22px`) + `.carousel-title` (`28px`) + `<p class="carousel-desc" data-carousel-what>` (`44px`)
- `<dl class="carousel-facts">` with **three stacked `<dt>` + `<dd>` pairs** (`Why it is built this way`, `For AI-written code`, `For the person using it`, `~155px`)
- `.carousel-actions` (`cli` + `link`, `36px`) + `.carousel-footnote` (`34px`)

Total chrome below the image: **~315px** — turning an interactive screenshot showcase into a wall of repetitive marketing text.

#### Exact Architectural Redesign of `VoxCarousel.astro` & `VoxGuiTourCarousel.astro`

1. **Data Contract Slimming (`docs-astro/src/data/carousels.ts`):**
   - Replace the 4 verbose fields (`what`, `why`, `ai`, `users`) on `CarouselSlide` with:
     - `caption: string` — **ONE crisp, high-signal architectural sentence (`<= 190` chars, max 2 lines on desktop)** stating mechanism + concrete guarantee (e.g., for `topology`: *"Maps workspace crates across dependency layers `L0–L5` (`vox graph`) with live git-churn heat so humans and agents inspect blast radius before editing."*).
     - `surfaceKey: string` — real `SURFACE_REGISTRY` key (e.g., `'gamify'`, `'chat'`, `'harness'`, `'gsd'`).
     - `vuvSelfHosted?: boolean` — `true` on `.vox`-compiled VUV v2 views (`gsd`).
     - Retain `badge`, `title`, `cli`, `linkHref`, `linkLabel`, and `image`.
   - Delete `export const subsystems` from `carousels.ts` and retire `VoxSubsystemsCarousel.astro` (superseded by `VoxInsideCodex.astro`).
2. **Compact 2-Row Entablature Footer (`<= 88px` tall — 72% vertical bloat reduction):**
   - **Row 1 (Title + Architectural Caption):** Inline Roman numeral + `Cinzel` slide title (`III · Tile parallel agents, verify every tool claim`) followed by the single 1–2 line `<p class="carousel-caption" data-carousel-caption>{first.caption}</p>`.
   - **Row 2 (Compact Pill Bar):** Single horizontal flex bar (`min-height: 30px`, `gap: 0.45rem`) containing:
     1. **Surface Pill (`[data-carousel-surface]`):** Brass/marble chip showing `viewKey` + classical domain badge (e.g., `SURFACE: gamify · VRBS ROMA`, or `.vox VUV v2 · gsd` in laurel emerald when `vuvSelfHosted` is true).
     2. **CLI Pill (`<code class="carousel-cli" data-carousel-cli>`):** Recessed basalt command pill (`$ vox graph crate-map`) with 1-click copy button.
     3. ** Provenance Hash Pill:** `GUI SHA: b340ec9d5ba9` read directly from `docs-astro/src/data/tour-manifest.v1.json` (`48/48 CV · 0 Axe`).
     4. **Doc CTA Plaque (`<a class="carousel-link" data-carousel-link>`):** Cast-brass plaque button (`Workbench guide →`).
3. **Cohesive Architectural Pairing with `<VoxCvBeforeAfterLoupe />`:**
   - Wrap `<VoxGuiTourCarousel />` and `<VoxCvBeforeAfterLoupe />` inside one shared `<div class="vox-axis-showcase-suite">` container in `docs/src/index.mdx` under `## Vox Axis, the desktop app` (eliminating a separate top-level H2 break while keeping `<a id="in-chat-visual-self-repair"></a>` for deep links).
   - Restyle `VoxCarousel.astro` and `VoxCvBeforeAfterLoupe.astro` with matching Roman Carrara (`light`) / Obsidian Basalt (`dark`) frames, pipe-segmented cast-brass tab/preset bars (`.vox-segmented-brass-bar`), and a burnished brass wipe divider (`#D4AF37` line + knurled brass medallion knob replacing raw `#fbbf24`/`#0f172a` at `VoxCvBeforeAfterLoupe.astro:239-262`).
   - Update `docs-astro/tests/suite-portal-showcase.spec.ts:152-160` to assert `[data-carousel-caption]` (`length >= 40 && length <= 220`), `[data-carousel-surface]`, `[data-carousel-cli]`, and `[data-carousel-link]` across all 10 slides.

---

### 2.3 Brand-New Component Specification: `docs-astro/src/components/VoxInsideCodex.astro`

**Goal:** Replace `<VoxSubsystemsCarousel />` with an architectural showpiece that looks **nothing like a screenshot carousel** — a **Polychrome Roman Architectural Codex (2×3 Bento Tablet Matrix + Interactive Basalt Proof Drawers)** that presents all 12 former subsystem slides across **6 distinct domain tablets (`I`–`VI`)** visible at a glance without clicking 12 tabs.

#### Visual & Structural Blueprint (`VoxInsideCodex.astro`)

- **Layout Grid:**
  - Desktop (`>= 1024px`): `3 columns × 2 rows` CSS Grid (`grid-template-columns: repeat(3, minmax(0, 1fr)); gap: 1rem; align-items: stretch`).
  - Tablet (`640px–1023px`): `2 columns × 3 rows`.
  - Mobile (`< 640px`): `1 column × 6 rows`.
  - Enforces equal row card heights (`height: 100%; display: flex; flex-direction: column; justify-content: space-between`) so `checkCardGridRows('inside-codex', '.vox-codex-grid')` passes `suite-portal-showcase.spec.ts` within `<= 2px`.
- **Per-Tablet Roman Polychrome Anatomy (Distinct Domain Accent Polychromy):**
  Each tablet `<article class="vox-codex-tablet" data-domain="...">` is a chiseled Carrara (`light`) / Obsidian Basalt (`dark`) stone card with `11px` brass corner ticks, a `3px` polychrome top architrave rule keyed to its Roman material, and four crisp zones:
  1. **Epigraphic Architrave Header:**
     - Left: Engraved Roman Numeral Medallion (`I`..`VI` in `Cinzel`, `26px × 26px` circular brass-rimmed seal) + Plain-English Title (`Compiler & VUV v2 UI Engine`).
     - Right: Classical Latin + Status Chip (`FABRICA · Working` in laurel emerald `#1B6B3A` or `Prototype` in antique gold `#7D5F20` / `#E2BE5B`).
  2. **Architectural Thesis (2 lines max) + 2 Fact Bullets:** Concrete, number-anchored facts covering what previously took 2 separate subsystem slides (zero adjectives, zero banned promotional words).
  3. **Crate & CLI Lineage Strip:** Monospace crate/contract tags (e.g., `vox-compiler` · `vox-codegen-svelte` · `35 WebIR rules`).
  4. **Interactive Basalt Proof Drawer (`<details class="vox-codex-proof">` or synced bottom Basalt Scriptorium Well):**
     - Clicking **`Inspect real CLI / .vox proof ▾`** expands a recessed Obsidian Basalt terminal well (`.vox-terminal-well`, `#0F1318`, `1.5px solid #B88E28`, `#F8ECC2` `JetBrains Mono`) showing real captured stdout or `.vox` diagnostics (preserving the verified terminal proofs from `carousels.ts:212-402` without forcing 12 blind tab clicks!).
     - Note on `<= 2px` row-height alignment: To ensure opening one `<details>` drawer never breaks sibling card height parity in `checkCardGridRows`, render the proof panel as a **shared full-width `col-span-full` Basalt Scriptorium Proof Well directly beneath the 2×3 tablet matrix** controlled by `[ Inspect Proof ]` buttons on each of the 6 tablets (defaulting to Tablet `I`'s real `vox/vuv/hollow-handler` diagnostic, with keyboard `ArrowLeft`/`ArrowRight` + WAI-ARIA `aria-pressed` support)! That gives instant 6-domain scanability **and** mathematical equal-height tablet rows at every viewport.

#### The 6 Canonical Codex Tablets (`docs-astro/src/data/inside-codex.ts`)

| Numeral & Plain-English Title | Classical Badge & Polychrome Accent | Consolidates Former Slides | Anchor Metrics & Real Basalt Proof Well Output | Doc Link |
| :--- | :--- | :--- | :--- | :--- |
| **`I` · Compiler, Dual Codegen & VUV v2** | `FABRICA` · Burnished Gold (`#C59B27`) · `Working / Prototype` | Slides 1 (`Syntax-K & VUV`) + 2 (`Web & Desktop`) | `63.7%` lower token surface; `Option[T]`/`Result[T]`/`Id[T]`; `35` WebIR UI guarantees; emits React 19 + Axum or Svelte 5 runes + Tauri 2, or runs in memory under `vox run --interp --caps`. Proof: real `error[vox/vuv/hollow-handler]` + `vox build --target=svelte-ts`. | `/architecture/vuv-v2-compile-time-gui-guarantees-ssot-2026/` |
| **`II` · Durable Workflows & Signed MCP** | `CONCILIVM` · Terracotta Bronze (`#8F4B0A` / `#D98B6A`) · `Prototype` | Slides 4 (`Workflows`) + 5 (`Signed MCP`) | `VoxDbTracker` SQLite replay journals (`ADR-019`) prevent duplicate external side effects on restart; `424` spoke-ranked MCP tools emit `BLAKE3/HMAC` execution receipts (`ADR-029`) + SQLite hopper locks (`ADR-025`). Proof: real `complete_task` signed receipt JSON. | `/tutorials/tut-workflow-durability/` |
| **`III` · In-Chat CV Self-Repair (`Visus`)** | `AQVAEDUCTUS` · Verdigris (`#2F7D6F` / `#79C8BA`) · `Prototype` | Slide 3 (`CV Flywheel`) | 3-stage UI loop: Stage 0 (`vox check`), Stage 1 (`$0` headless Chromium DOM + Axe + RGBA audit compressed to `<= 250` JSON tokens), and Stage 2 (`BLAKE3`-cached `oMLX` or cloud VLM). Proof: real `94`-token `vox/cv/toolbar-row-wrap` Stage-1 digest. | `/architecture/chat-auto-cv-flywheel-routing-ssot-2026/` |
| **`IV` · HippoRAG KB, Code Graph & OpenWiki** | `TABVLARIVM` · Laurel Malachite (`#1B6B3A`) · `Working` | Slides 6 (`KB`) + 7 (`OpenWiki`) + 9 (`Code graph`) | 3 isolated shards (`VoxDb v100`) fusing Tantivy 0.22 BM25 + vectors + HippoRAG PageRank across 4 trust tiers; polyglot 7-language AST symbol graph (`vox graph`); self-healing `openwiki:auto` fences. Proof: real `vox graph` + `vox-doc-pipeline --lint-only`. | `/tutorials/tut-knowledgebase-and-openwiki/` |
| **`V` · Deep Research & 7-Stage `Scientia`** | `SCIENTIA` · Imperial Oxblood (`#9E2B25`) · `Prototype` | Slide 8 (`Scientia`) | Preflights local KB shards before querying `OpenAlex`/`arXiv`/`SearXNG`; scores every claim with 3-tier Socrates NLI + Anti-Ouroboros taint tracking; binds human `ApprovalToken`s to content hashes for `arXiv.org` `.tar.gz` bundles. Proof: `vox scientia publication-preflight`. | `/tutorials/tut-deep-research-and-scientia/` |
| **`VI` · Pure-Rust `MENS`, `oMLX` & `Clavis`** | `AERARIVM & MENS` · Corinthian Bronze (`#7D5F20` / `#E0C478`) · `Working / Prototype` | Slides 10 (`Clavis & Crypto`) + 11 (`Model router`) + 12 (`MENS & oMLX`) | Vendor-neutral `vox_actor_runtime::llm` router + 8-spoke training firewall; pure-Rust Candle QLoRA (`0.8B–27B`) with Apple Silicon `oMLX` LoRA exporter & 16-suite McNemar gates; `Clavis` secret vault + `vox-crypto` boundary. Proof: `vox mens train` + `vox secrets doctor`. | `/how-to/how-to-train-mens-macos-metal/` |

---

## 3. Deduplicated Roman-Esque Graphic Roster Across All 4 Surfaces

### 3.1 Hard Technical & CI Invariants for All Graphics

1. **Zero `.svg`, `<source>`, or `srcset=` in `README.md` or `docs/src/index.mdx`:** Enforced by `crates/vox-cli-ci/src/readme_assets.rs:12-36` (`vox ci readme-assets`). Use single high-craft `.webp` rasters for banners, tours, and architectural plates (`srcset` is allowed ONLY inside `.astro` components like `VoxCarousel.astro` and `VoxCvBeforeAfterLoupe.astro`).
2. **Frontpage WAN Load & Layout-Shift Budget (`docs-astro/tests/frontpage-perf-and-cv-flywheel.spec.ts:384-405`):**
   - `vox_hero_banner.webp` (`1376×459`, `fetchpriority="high"`, preloaded in `index.mdx:9-15`) MUST stay **`<= 115 KiB`** so `vox_hero_banner.webp` + `nathaniel_hawthorne_bust.webp` (`26 KiB`) keep `eagerImageBytes < 200,000` (`200 KB`) and `eagerTotalBytes < 500,000`.
   - Every `<img>` MUST declare exact `width` and `height` matching `naturalWidth / naturalHeight` (`attrAspectDrift <= 0.03`), `object-fit: contain` (never `cover`), and `loading="lazy" decoding="async"` below the fold.
3. **Animated `.webp` Pacing & Byte Cap:** Exactly **one** 5-stop animated `.webp` tour per repository `README.md` (`6.5s–7.5s` dwell per stop = `32.5s–37.5s` loop, lossy animated WebP **`<= 480 KiB`**, zero strobing transitions). **Never embed an animated `.webp` on `docs/src/index.mdx`** (interactive `<VoxPlayground />`, `<VoxGuiTourCarousel />`, and `<VoxCvBeforeAfterLoupe />` serve that role interactively at higher fidelity).
4. **Classical Roman Polychrome Visual Grammar for Every Plate:** Replace dark cyber-blue flowcharts with **Vitruvian Architectural Plates** — warm travertine/parchment drafting ground (`#F4ECDC`) framed by an antique obsidian-bronze & burnished-brass border (`#17130E` + `#C59B27` double fillet) so every plate harmonizes on **both** GitHub Light and GitHub Dark backgrounds without needing `<picture>`/`srcset`! Use `Cinzel` Roman numerals/headers, engraved `Palatino` callouts, `JetBrains Mono` for exact CLI/file identifiers, fluted travertine piers, terracotta roofs, malachite pass seals, and oxblood quarantine gates.

### 3.2 Master Zero-Overlap Graphic Roster (`vox`, `vox-axis`, `voxlang.org` README, `voxlang.org` `/`)

Zero two graphics tell the same story across any of the four surfaces:

| Asset Path | Surface Owner | Format, Dimensions & Budget | Unique Narrative Story (Zero Overlap) | Action Required in `v11.4` |
| :--- | :--- | :--- | :--- | :--- |
| **`docs/src/assets/vox_hero_banner.webp`** | Shared masthead of `README.md` (`vox`) & `docs/src/index.mdx` (`/`) | Static `.webp` · `1376×459` (`3:1`) · **`<= 110 KiB`** (currently `89 KiB`) | **Suite Triptych Masthead:** Sunlit Carrara marble & obsidian-brass entablature framing the three pillars: *(Left)* Acropolis Compiler Temple (`Syntax-K` + `VUV v2`), *(Center)* `VRBS ROMA` & `AQVAEDUCTUS` workbench panorama, *(Right)* Celsus Library & `MENS` Foundry. | **Regenerate / Polish to `v11.4` Roman Polychrome standard** (eliminate any residual cool cyan glow; verify `Cinzel` epigraphy & `< 110 KiB` eager budget). |
| **`docs/src/assets/nathaniel_hawthorne_bust.webp`** | `README.md` (`vox`) & `docs/src/index.mdx` (`/`) | Static `.webp` · `288×418` (`66×96` CSS) · **`26 KiB`** | **Literary Epigraph Medallion:** Classical marble portrait bust beside *The House of the Seven Gables* (1851) quotation, framed in `1px solid rgba(212, 175, 55, 0.55)`. | **Retain as-is** (already classical sculpted Carrara marble at `26 KiB`). |
| **`docs/src/assets/vox_language_suite_tour.webp`** | `README.md` (`vox` ONLY) | 5-stop animated `.webp` · `1280×800` · `6.8s/stop` (`34.0s`) · **`<= 460 KiB`** (currently `327 KiB`) | **End-to-End CLI & Compiler Suite Reel (for GitHub visitors without JS islands):** *(I)* `vox check` catching `vox/vuv/hollow-handler` → *(II)* Dual `vox build` (`React/Axum` & `Svelte 5/Tauri 2`) → *(III)* `$0` Stage-1 `74`-token CV repair digest → *(IV)* `vox kb` + `vox scientia` NLI verdicts → *(V)* `82.0% vs 68.0%` McNemar table & `vox mens` → `oMLX`. | **Refresh frame chrome** to Roman Polychrome Carrara/Basalt + brass architrave step bar (`I`–`V`) so it matches `v11.4` tokens. |
| **`docs/src/assets/schema-fragmentation.webp`** | `README.md` (`vox` `## Why Vox` ONLY — **removed from `docs/src/index.mdx`**) | Static `.webp` · `1520×848` (`760×424` `@2x`) · **`<= 120 KiB`** (currently `90 KiB`) | **Fractured Polyglot Drift vs. Single `.vox` Keystone:** *(Left)* Cracked 4-file mortar (`SQL` / `Rust` / `JSON` / `UI` drifting out of alignment) vs. *(Right)* Single dressed `.vox` keystone block projecting 4 load-bearing Roman arches under `vox check` + `VUV v2`. | **Remove from `index.mdx`** (`<VoxPlayground />` shows it live); **re-render in Roman Vitruvian Stone-Plate palette** for `README.md` (retiring neon cyan/slate). |
| **`docs/src/assets/vox_two_lanes_architecture.webp`** | `README.md` (`vox` `## Code & Execution Lanes` ONLY) | Static `.webp` · `1600×720` · **`<= 145 KiB`** (currently `136 KiB`) | **Bifurcated Via Execution Plate:** Single checked `HIR/WebIR` gatehouse splitting into **Via I: `--caps` Sandboxed AST Interpreter** (`0ms` Cargo, `VoxDb v100`, `eval.voxlang.org`) and **Via II: Native `ProjectionBundle` Codegen** (`React 19 + Axum` or `Svelte 5 + Tauri 2`). | **Re-render as Vitruvian Architectural Drafting Plate** (travertine ground, brass medallions, terracotta/malachite lanes). |
| **`docs/src/assets/axis/federated-kb-openwiki-arch.webp`** & **`scientia-research-arxiv-flywheel.webp`** | `README.md` (`vox` `## Suite Architecture` side-by-side `48%` diptych) & KB/Scientia tutorials | Static `.webp` diptych · `1400×875` each · **`<= 110 KiB` each** (currently `64 KiB` & `58 KiB`) | **Epistemic Diptych:** *(Left Plate)* Celsus 3-Shard HippoRAG Library + 4-Tier Quarantine + AST OpenWiki healing; *(Right Plate)* KB Preflight → Socrates 3-Tier NLI → Digest-Bound `ApprovalToken` → 7-Stage `arXiv.org` `.tar.gz`. | **Re-render as matched Roman Scriptorium & Celsus Library Plates** with `Cinzel` headers and malachite/oxblood NLI seals. |
| **`crates/vox-gui/assets/diagrams/axis_hero_banner.webp`** | `crates/vox-gui/README.md` (`vox-axis` ONLY) | Static `.webp` · `1600×533` (`3:1`) · **`<= 165 KiB`** (currently `156 KiB`) | **Vox Axis Desktop Workbench Panorama:** Elevated Roman engineering vista of `VRBS ROMA` L0–L5 metropolis, `AQVAEDUCTUS` 4-gate castellum, and the live Tauri 2 workbench frame in Carrara & Slate split lighting. | **Refresh to `v11.4` Living Polychrome Rome** (`v10.5` perspective hydraulics + 7 `.vox` VUV v2 badge). |
| **`crates/vox-gui/assets/tours/axis_hero_tour.webp`** | `crates/vox-gui/README.md` (`vox-axis` ONLY) | 5-stop animated `.webp` · `1440×900` (`1280×800` encoded) · `6.7s/stop` (`33.5s`) · **`<= 480 KiB`** (currently `345 KiB`) | **Live Tauri 2 Operator Console Tour (auto-synthesized from Playwright captures):** *(I)* `VRBS ROMA` & `Imperium` `[TEST IMPACTED]` → *(II)* Multi-Dock Chat + `AQVAEDUCTUS` sluices → *(III)* 7 `.vox`-compiled VUV v2 decks (`GsdStudioView.vox`) → *(IV)* Non-Modal Doc Dock beside 3-shard Memory → *(V)* 4 WCAG themes (`arcane`/`slate`/`travertine`/`high-contrast`). | **Auto-encode from `frontpage-tour-capture.spec.ts`**, and **DELETE 4 orphaned Nov-10 bloated tours** in `crates/vox-gui/assets/tours/` (`axis_compute_system_tour.webp` `1.1M`, `axis_operate_lane_tour.webp` `984K`, `axis_develop_lane_tour.webp` `536K`, `axis_knowledge_hitl_tour.webp` `326K` = **2.95 MiB saved**). |
| **`crates/vox-gui/assets/diagrams/axis_dual_mode_architecture.webp`** | `crates/vox-gui/README.md` (`vox-axis` §Architecture 1) | Static `.webp` · `1600×760` · **`<= 140 KiB`** (currently `125 KiB`) | **Dual-Transport Engineering Plate (`transport.ts`):** Single UI bundle switching between **Offline Local Tauri 2 IPC** (`oMLX :8000`, `VoxDb`, `Clavis` OS keyring) and **Remote TOFU SPKI-Pinned TLS** (`RFC 7469` SHA-256 pin). | **Re-render as Roman Portus / Cursus Publicus Transport Plate** (Carrara/Bronze palette). |
| **`crates/vox-gui/assets/diagrams/axis_five_lanes_diagram.webp`** | `crates/vox-gui/README.md` (`vox-axis` §Architecture 2) | Static `.webp` · `1600×900` · **`<= 160 KiB`** (currently `147 KiB`) | **33-Surface Roman Forum Colonnade Map:** Five classical porticos (`Operate 12`, `Develop 8`, `Knowledge 6`, `Compute 4`, `System 3`) with gold laurel seals marking the **7 `.vox` VUV v2 self-hosted views**. | **Re-render as Vitruvian 5-Portico Forum Elevation Plate** (zero generic SaaS boxes). |
| **`crates/vox-gui/assets/diagrams/axis_trust_tiers_diagram.webp`** | `crates/vox-gui/README.md` (`vox-axis` §Architecture 3) | Static `.webp` · `1600×760` · **`<= 130 KiB`** (currently `110 KiB`) | **Orthogonal Roman Sluice & Quarantine Plate:** *Aqueduct A* (4-Tier RAG Prompt-Injection Quarantine: `Untrusted` oxblood → `SystemVerified` malachite) vs. *Aqueduct B* (4-Gate Code Verification + `BLAKE3/HMAC` wax-seal tool receipts). | **Re-render as Dual Castellum Aquae Sluice Plate**. |
| **`docs-astro/assets/diagrams/voxlang_hero_banner.webp`** | `docs-astro/README.md` (`voxlang.org` repo ONLY) | Static `.webp` · `1600×533` (`3:1`) · **`<= 140 KiB`** (currently `127 KiB`) | **Roman Scriptorium & Tabularium Masthead:** Carved Carrara scriptorium desk, wax-sealed `.vox` doctest scrolls, W3C SKOS taxonomy tablets, and live `VoxAxis → voxlang.org` auto-tour mirror. | **Re-render in Roman Scriptorium Carrara & Brass style** (distinct from `vox` and `vox-axis` banners). |
| **`docs-astro/assets/tours/voxlang_site_tour.webp`** | `docs-astro/README.md` (`voxlang.org` repo ONLY) | 5-stop animated `.webp` · `1280×800` · `6.7s/stop` (`33.5s`) · **`<= 320 KiB`** (currently `182 KiB`) | **Public Site & Verification Engine Tour:** *(I)* `vox-doc-pipeline` doctest & SKOS lint → *(II)* `<VoxPlayground />` & `/v1/eval` sandbox → *(III)* `BLAKE3`-hashed `<VoxGuiTourCarousel />` (1-line caption + pill bar) → *(IV)* `<VoxCvBeforeAfterLoupe />` wipe + `<VoxInsideCodex />` Bento tablets → *(V)* `< 350ms` WAN LCP & Playwright WCAG AA gate. | **Re-capture from live `v11.4` Astro build** after `<VoxInsideCodex />` & Roman theme unification land. |
| **`docs-astro/assets/diagrams/voxlang_pipeline_diagram.webp`** | `docs-astro/README.md` (`voxlang.org` repo ONLY) | Static `.webp` · `1600×760` · **`<= 120 KiB`** (currently `95 KiB`) | **Source-to-Edge Publishing & Auto-Tour Pipeline Plate:** `docs/src` + `crates/vox-gui` (`BLAKE3` `tour-manifest.v1.json`) → `vox-doc-pipeline` + Playwright `2880×1800` capture → Astro 7.4/Starlight 0.42 → Cloudflare Pages (`voxlang.org`) + Coolify (`eval.voxlang.org`). | **Re-render as Vitruvian Scriptorium-to-Beacon Pipeline Plate**. |
| **`docs/src/assets/axis/hd/*-{light,dark}-{1280,2560}.webp`** | `voxlang.org` `/` (`<VoxGuiTourCarousel />` 10 slides + `<VoxCvBeforeAfterLoupe />` 2 states = `48` files) | Live Playwright `.webp` captures · `1280×800` (`65–135 KiB`) & `2560×1600` (`160–310 KiB`), `loading="lazy"` | **100% Authentic Live GUI Captures (Zero Illustration):** Real rendered `vox-gui` surfaces in `arcane` (`light`) and `slate` (`dark`) themes pinned by `tour-manifest.v1.json`. | **Auto-regenerated by `frontpage-tour-capture.spec.ts`** whenever `crates/vox-gui/**` changes. |

---

## 4. Concrete Implementation Order & File Map for `v11.4` Planning

To keep commits atomic, green, and conflict-free across `crates/vox-doc-pipeline`, `docs-astro`, `docs/src`, and `crates/vox-gui`:

1. **Wave 1 — Roman Polychrome Token & Font Foundation (`docs-astro`):**
   - Copy `Cinzel-SemiBold.woff2` and `EBGaramond-Italic.woff2` from `crates/vox-gui/ui/public/fonts/` to `docs-astro/public/fonts/`.
   - Refactor `docs-astro/src/styles/reader-layout.css` to replace neon-cyan `#22d3ee`/`#38bdf8` frontpage hero, progressive tier cards, and details drawers with the Imperial Carrara (`:root[data-theme='light']`) and Obsidian Basalt + Burnished Brass (`:root`) token palette (§1.1–1.3), keeping `>= 4.5:1` WCAG AA contrast everywhere.
   - Restyle `VoxPlayground.astro` and `VoxCvBeforeAfterLoupe.astro` chrome + schematic SVG gradients (`glowBrass`, `glowTerracotta`, `glowMalachite`, `glowVeridigris`) to match the Roman Polychrome palette.
2. **Wave 2 — Compact `<VoxCarousel>` Redesign & New `<VoxInsideCodex />`:**
   - Slim `docs-astro/src/data/carousels.ts` (`CarouselSlide.caption`, `surfaceKey`, `vuvSelfHosted`; remove `subsystems`) and collapse `VoxCarousel.astro` footer from the 4-field `<dl>` to the 2-row architectural caption + pill bar (§2.2).
   - Build `docs-astro/src/data/inside-codex.ts` and `docs-astro/src/components/VoxInsideCodex.astro` (2×3 Polychrome Roman Bento Tablet Matrix `I`–`VI` + shared full-width Basalt Scriptorium Proof Well, §2.3); delete `VoxSubsystemsCarousel.astro`.
3. **Wave 3 — Frontpage Narrative Unification & `vox-doc-pipeline` Sync Retirement:**
   - Set `const SYNCED_BLOCKS: &[&str] = &[];` in `crates/vox-doc-pipeline/src/pipeline/lint.rs:556` and update `crates/vox-doc-pipeline/src/pipeline/mod.rs` tests.
   - Rewrite `docs/src/index.mdx` to the exact 5-part Roman flow (§2.1), removing `## Why Vox` / `schema-fragmentation.webp` and pairing `<VoxCvBeforeAfterLoupe />` directly inside the `## Vox Axis, the desktop app` showcase.
   - Update `docs-astro/tests/suite-portal-showcase.spec.ts` to test `[data-carousel-caption]`, `[data-testid="vox-inside-codex"]` row alignment (`<= 2px`), and WCAG `>= 4.5:1` contrast across both themes.
4. **Wave 4 — Deduplicated Roman-Esque Graphic Roster & Bloated Tour Cleanup:**
   - Delete the 4 orphaned `2.95 MiB` Nov-10 `.webp` tours in `crates/vox-gui/assets/tours/`.
   - Regenerate the Vitruvian Roman Polychrome banners, architectural plates, and 3 repository-specific 5-stop `.webp` tours (`<= 480 KiB`, `6.5s–7.5s/stop`) per §3.2, and verify `vox ci readme-assets`, `vox-doc-pipeline --lint-only`, `suite-portal-showcase.spec.ts`, and `frontpage-perf-and-cv-flywheel.spec.ts`.
