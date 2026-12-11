---
phase: 643-collapsed-tour-and-inside-codex-frontpage
plan: 01
type: execute
wave: 1
depends_on:
  - 641-live-gui-autotour-and-authentic-cv-capture
  - 642-roman-polychrome-tokens-and-graphic-suite
files_modified:
  - docs-astro/public/fonts/Cinzel-SemiBold.woff2
  - docs-astro/public/fonts/EBGaramond-Italic.woff2
  - docs-astro/src/styles/reader-layout.css
  - docs-astro/src/components/VoxCarousel.astro
  - docs-astro/src/components/VoxGuiTourCarousel.astro
  - docs-astro/src/components/VoxCvBeforeAfterLoupe.astro
  - docs-astro/src/components/VoxPlayground.astro
  - docs-astro/src/components/VoxInsideCodex.astro
  - docs-astro/src/data/carousels.ts
  - docs-astro/src/data/inside-codex.ts
  - docs-astro/src/data/playground/presets.json
autonomous: true
requirements:
  - ROMAN-01
  - TOUR-01
  - TOUR-02
  - TOUR-03
  - TOUR-04
  - TOUR-05
  - CODEX-01
  - CODEX-02
  - CODEX-03
  - CODEX-04
---

# Phase 643 Plan: Classical Roman Polychrome UI Tokens, Collapsed Vox Axis Tour & `<VoxInsideCodex />`

## Objective

Unify `docs-astro` component and showcase styling around Vox Axis's Classical Roman Polychrome design system (`ROMAN-01`, self-hosted `Cinzel-SemiBold.woff2` + `EBGaramond-Italic.woff2`, Imperial Carrara Light + Obsidian Basalt Dark with opaque `>= 4.5:1` WCAG AA contrast pairs), upgrade `<VoxPlayground />` with authentic Svelte 5 runes + Tauri 2 IPC output (`TOUR-01`), collapse `<VoxCarousel.astro>` from a 4-row `<dl>` wall of text into a single `<= 190`-char inline-code-tokenized caption + 1-row Roman entablature pill bar (`TOUR-03`, `TOUR-04`) paired cleanly with `<VoxCvBeforeAfterLoupe />` (`TOUR-02`, `TOUR-05`), and build `<VoxInsideCodex.astro>` (`CODEX-01..04`) as a 2×3 Roman Domain Tablet Bento Grid driving a shared `col-span-full` Obsidian Basalt Scriptorium Proof Well.

## Component & Data Contracts

| File | Contract & Key Selectors | Verification Invariants |
| :--- | :--- | :--- |
| `docs-astro/public/fonts/{Cinzel-SemiBold,EBGaramond-Italic}.woff2` | Self-hosted Latin display & italic serif subsets copied from `crates/vox-gui/ui/public/fonts/` | `24 KiB` + `18 KiB`; `@font-face` (`font-display: swap`) at top of `reader-layout.css`; `0` external font requests |
| `docs-astro/src/styles/reader-layout.css` | Dual-polarity `:root` (`#0c0e10` / `#15191c` / `#e2be5b`) & `:root[data-theme='light']` (`#faf6ee` / `#f5efe2` / `#7d5f20`), `.vox-home-hero`, `.vox-progressive-tiers`, `.vox-axis-showcase-suite`, `.vox-benchmark-tablet`, `.vox-details-card` | Opaque `background-color` alongside every gradient (`effectiveBg` `>= 4.5:1` AA); single-row `.vox-home-actions a` (`top` & `height` delta `<= 2px`) at `1280×800` & `1440×900`; `0` neon-cyan hexes |
| `docs-astro/src/components/VoxCvBeforeAfterLoupe.astro` | `[data-testid="cv-flywheel-before-after-loupe"]`, `[data-loupe-before]`, `[data-loupe-after]`, `[data-loupe-divider]`, `[data-loupe-slider]`, `[data-loupe-set="100"\|"52"\|"0"]` | Safe `(gui_source_blake3 ?? gui_source_sha256 ?? '').slice(0, 12)` pin; `#d4af37` burnished-brass wipe line + SVG medallion knob; `clip-path: inset(...)` non-squished scrub |
| `docs-astro/src/components/VoxPlayground.astro` & `presets.json` | `[data-testid="vox-compiler-playground"]`, `4` `.playground-tab`, `6` `.target-tab` (`runtime`, `sql`, `rust`, `client`, `ui`, `mcp`), `0` `.secondary-tabs-bar`, `editor-line-gutter`, `code-highlight-layer`, `highlightCodeBlock` | Preset 4 (`vuv`) upgraded to `4. Svelte 5 + Tauri 2` (`$props`, `$state`, `$derived`, `#[tauri::command]`, `Channel<String>`, `@uses(fs)` ACLs); Roman brass/terracotta/malachite/verdigris SVG schematic; `renderInlineCode` on notes/provenance |
| `docs-astro/src/components/VoxCarousel.astro` & `carousels.ts` | `[data-testid="axis-tour-carousel"]`, `10` live `guiTour` slides (`urbs-civilization`, `urbs-imperium-inspector`, `chat-multidock`, `harness`, `research`, `memory`, `doc-reader`, `publications`, `mens`, `gsd`), `[data-carousel-caption]`, `[data-carousel-surface]`, `[data-carousel-cli]`, `[data-carousel-provenance]`, `[data-carousel-link]` | Single `<= 190`-char caption + 1-row entablature pill bar; deterministic HTML-escaping `renderInlineCode` in SSR + client (`rawBacktickCount === 0`); stub `subsystems = []` retained for unused `VoxSubsystemsCarousel.astro` |
| `docs-astro/src/components/VoxInsideCodex.astro` & `inside-codex.ts` | `[data-testid="vox-inside-codex"]`, `.vox-codex-grid` (`3×2` desktop, `2×3` tablet, `1×6` mobile), `6` `.vox-codex-tablet` (`I · FABRICA`, `II · CONCILIVM`, `III · BIBLIOTHECA`, `IV · SCIENTIA`, `V · MENS`, `VI · SCRIPTORIVM & CLAVIS`), `[data-codex-select]` (`aria-pressed`), `#vox-codex-proof-well` (`[data-codex-proof-well]`) | Equal row heights (`<= 2px` delta); `11px` brass corner ticks + polychrome architrave accents; roving `ArrowLeft`/`ArrowRight`/`Home`/`End` keyboard navigation; `0` AI-slop words, `0` multi-target CRUD or `82.0%` benchmark repeats, `0` raw backticks |

## Tasks

1. **Task 1 — Self-Hosted Roman Typography & Dual-Polarity Polychrome Stylesheet (`ROMAN-01`):**
   - Copy `Cinzel-SemiBold.woff2` and `EBGaramond-Italic.woff2` into `docs-astro/public/fonts/` and declare `@font-face` (`font-display: swap`) in `reader-layout.css`.
   - Refactor frontpage hero, onboarding tablets, details drawers, media frames, and `.vox-axis-showcase-suite` in `reader-layout.css` to Imperial Carrara (`light`) and Obsidian Basalt + Burnished Brass (`dark`) with opaque `background-color` guarantees.
2. **Task 2 — Roman Loupe Restyle & `<VoxPlayground />` Svelte 5 + Tauri 2 Upgrade (`TOUR-01`, `TOUR-05`):**
   - Update `VoxCvBeforeAfterLoupe.astro` with BLAKE3/SHA-256 fallback provenance, burnished-brass wipe divider + Roman SVG medallion grip, and Carrara/Basalt styling.
   - Upgrade preset 4 in `presets.json` + `VoxPlayground.astro` with real `workbench.vox` Svelte 5 runes + Tauri 2 `#[tauri::command]` / `Channel<String>` / `capabilities/default.json` compiler output, inline-code tokenization on notes/provenance, and Roman polychrome SVG schematic gradients.
3. **Task 3 — Collapsed `<VoxCarousel.astro>` Entablature & 10-Slide `carousels.ts` (`TOUR-02..04`):**
   - Update `guiTour` in `carousels.ts` to the 10 live captures (`urbs-civilization` through `gsd`, including `mens` at slide 9) with `<= 190`-char captions and `SURFACE_REGISTRY` keys.
   - Collapse `VoxCarousel.astro` footer to `[data-carousel-caption]` + `[data-carousel-surface]` / `[data-carousel-cli]` / `[data-carousel-provenance]` / `[data-carousel-link]` and tokenize inline code via `renderInlineCode` across SSR and client updates.
4. **Task 4 — `<VoxInsideCodex.astro>` 2×3 Roman Domain Tablet Bento & Scriptorium Proof Well (`CODEX-01..04`):**
   - Author `docs-astro/src/data/inside-codex.ts` covering all 6 non-overlapping pillars (`I · FABRICA` through `VI · SCRIPTORIVM & CLAVIS`) across Vox's 134 crates + 8 skill packages.
   - Build `docs-astro/src/components/VoxInsideCodex.astro` with equal-height polychrome tablets, `11px` brass corner ticks, `Cinzel` numeral medallions, `Working`/`Prototype` badges, and a shared `col-span-full` Obsidian Basalt Scriptorium Proof Well.
5. **Task 5 — Strict TypeScript, CSS, WCAG Contrast & `COPY-GATE-v114` Verification:**
   - Validate strict `tsc --noEmit` across data modules and extracted `.astro` `<script>` blocks, CSS brace balance, zero neon-cyan leaks, `>= 4.5:1` WCAG AA luminance ratios, and `COPY-GATE-v114` anti-slop / anti-redundancy / zero-raw-backtick invariants.
