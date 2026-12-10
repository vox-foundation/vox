---
phase: 643-collapsed-tour-and-inside-codex-frontpage
plan: 01
status: complete
completed_at: "2026-12-09T12:18:00Z"
requirements_completed:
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

# Phase 643 Summary: Classical Roman Polychrome UI, Collapsed Tour & `<VoxInsideCodex />`

## What Was Built

1. **Self-Hosted Classical Typography & Roman Polychrome CSS Unification (`ROMAN-01`):**
   - Copied `Cinzel-SemiBold.woff2` (`24 KiB`) and `EBGaramond-Italic.woff2` (`18 KiB`) from `crates/vox-gui/ui/public/fonts/` into `docs-astro/public/fonts/` and declared `@font-face` (`font-display: swap`) at the top of `docs-astro/src/styles/reader-layout.css`.
   - Unified `reader-layout.css` onto Vox Axis's dual-polarity Classical Roman Polychrome palette:
     - **Light (`:root[data-theme='light']`):** Sunlit Imperial Carrara marble (`#faf6ee` page, `#fcf9f2` / `#f5efe2` tablet, `#efe6d5` cornice), engraved sepia ink (`#1c140c` primary `16.48:1`, `#3e2f1d` body `11.15:1`, `#553d22` muted `9.53:1`), antique gold (`#7d5f20` `5.47:1–5.95:1` AA, `#5c4014` `8.5:1` on cornice headers), cast-brass plaques (`#dfc068` / `#8c6214` with `#1c140c` ink `10.14:1`), terracotta (`#8f4b0a` `6.61:1`), laurel malachite (`#1b6b3a` `6.55:1`), and oxblood (`#9e2b25` `7.03:1`).
     - **Dark (`:root` default):** Obsidian Basalt (`#0c0e10` base, `#15191c` tablet, `#1f262b` cornice, `#0a0c0d` Scriptorium code well), warm ivory ink (`#f5efe2` `14.5:1`, `#d8cbb0` `10.6:1`, `#a89d8e` `6.9:1`), and burnished brass (`#e2be5b` `9.83:1`, `#b88e28` / `#d4af37` borders).
   - Set explicit opaque `background-color` values alongside every CSS gradient so `getComputedStyle(el).backgroundColor` contrast checks pass `>= 4.5:1` without fallback traps, kept `.vox-home-actions a` single-row aligned (`height: 2.5rem`, `top`/`height` delta `0px`) at `1280×800` and `1440×900`, supported both legacy (`--cyan`/`--amber`/`--emerald`) and Roman (`--gold`/`--brass`/`--terracotta`/`--laurel`) tier-card modifier classes, and added `.vox-axis-showcase-suite` + `.vox-benchmark-tablet` architectural frames.

2. **Roman `<VoxCvBeforeAfterLoupe />` & Upgraded Svelte 5 + Tauri 2 `<VoxPlayground />` (`TOUR-01`, `TOUR-05`):**
   - Updated `docs-astro/src/components/VoxCvBeforeAfterLoupe.astro` to read `(tourManifest.gui_source_blake3 ?? tourManifest.gui_source_sha256 ?? '').slice(0, 12)` safely, styled the wipe line in burnished brass (`#d4af37`, `[data-loupe-divider]`) with a cast-brass Roman SVG double-chevron medallion grip, and preserved non-squished `clip-path: inset(...)` geometry + Light/Dark theme synchronization.
   - Upgraded preset 4 (`id: "vuv"`, `"4. Svelte 5 + Tauri 2"`) in `docs-astro/src/data/playground/presets.json` and `docs-astro/src/components/VoxPlayground.astro` with real compiler output from `examples/golden/svelte_tauri_workbench/workbench.vox` (`$props`, `$state`, `$derived` in `ui`; typed `#[tauri::command]` + `tauri::ipc::Channel<String>` + `@uses(fs)` `capabilities/default.json` in `rust`; typed `Channel<string>` + `invoke` in `client`), restyled the SVG schematic in Roman brass/terracotta/malachite/verdigris, added `renderInlineCode` on summary/note/provenance text so zero raw backticks leak, and preserved all 6 `.target-tab` IDs (`runtime`, `sql`, `rust`, `client`, `ui`, `mcp`), `4` `.playground-tab` buttons, `0` `.secondary-tabs-bar`, `editor-line-gutter`, `code-highlight-layer`, and `highlightCodeBlock`.

3. **Collapsed `<VoxCarousel.astro>` & 10-Slide Live `carousels.ts` (`TOUR-02..04`):**
   - Updated `guiTour` in `docs-astro/src/data/carousels.ts` to the exact 10 live slide bases (`urbs-civilization`, `urbs-imperium-inspector`, `chat-multidock`, `harness`, `research`, `memory`, `doc-reader`, `publications`, `mens`, `gsd`) with `<= 190`-char architectural captions (`154..183` chars), verified `SURFACE_REGISTRY` keys (`gamify`, `chat`, `harness`, `research`, `memory`, `publications`, `mens`, `gsd`), `vuvSelfHosted: true` on `gsd`, and an empty `export const subsystems: CarouselSlide[] = []` stub so unused `VoxSubsystemsCarousel.astro` remains type-safe on disk.
   - Collapsed `docs-astro/src/components/VoxCarousel.astro`'s 4-row `<dl>` into one `[data-carousel-caption]` (`.carousel-desc`) + a 1-row Roman entablature pill bar (`[data-carousel-surface]`, `<code class="carousel-cli" data-carousel-cli>`, `[data-carousel-provenance]` `GUI BLAKE3`, and cast-brass `<a class="carousel-link" data-carousel-link>`), rendering all prose through deterministic HTML-escaping `renderInlineCode` in both SSR and client transitions (`rawBacktickCount === 0`).

4. **`<VoxInsideCodex.astro>` 2×3 Roman Domain Tablet Bento & Shared Scriptorium Proof Well (`CODEX-01..04`):**
   - Created `docs-astro/src/data/inside-codex.ts` and `docs-astro/src/components/VoxInsideCodex.astro` (`data-testid="vox-inside-codex"`).
   - Renders 6 equal-height (`height: 100%`, flex column space-between) Roman Domain Tablets (`3×2` at `>= 1024px`, `2×3` at `640px–1023px`, `1×6` at `< 640px`) with `11px` L-shaped brass corner ticks, polychrome top architrave accents, `Cinzel` Roman numeral medallions (`I`–`VI`), plain-English titles + classical subtitles (`FABRICA`, `CONCILIVM`, `BIBLIOTHECA`, `SCIENTIA`, `MENS`, `SCRIPTORIVM & CLAVIS`), strict `Working`/`Prototype` badges, 2-line theses, 3 metric-anchored bullets, crate lineage chips, and `Inspect Proof` (`aria-pressed`, `ArrowLeft`/`ArrowRight`/`Home`/`End`) buttons driving `#vox-codex-proof-well` (`[data-codex-proof-well]`) directly below the grid without altering row card heights.

## Verification Performed

- **Strict TypeScript (`tsc --noEmit --strict`):** Passed with `0` errors across `docs-astro/src/data/carousels.ts`, `docs-astro/src/data/inside-codex.ts`, and all 4 extracted `.astro` `<script>` client modules (`VoxCarousel`, `VoxCvBeforeAfterLoupe`, `VoxPlayground`, `VoxInsideCodex`).
- **CSS & Palette Hygiene:** Verified balanced CSS braces across `reader-layout.css` and all 4 `.astro` `<style>` blocks, and `0` remaining neon-cyan SaaS hexes (`#22d3ee`, `#38bdf8`, `#06b6d4`, `#0284c7`, `#0369a1`, `#0b0f19`, `#7dd3fc`, `#bae6fd`).
- **Programmatic WCAG 2.1 AA Contrast Audit:** Verified all 19 foreground/background token pairs across Light (`Carrara`) and Dark (`Obsidian Basalt`) exceed `>= 4.5:1` (`5.47:1` minimum up to `16.48:1`).
- **`COPY-GATE-v114` & `SINGLE-DEMO-01` Audit:** Verified `0` banned promotional words, `0` bare `` `vox-lang` `` crate collisions (`spoke:vox-lang` used), `0` duplicate `82.0%` or 4-file pitch claims in `carousels.ts` / `inside-codex.ts`, `0` `[ BRACKETED ]` button labels, and `0` unmatched raw backticks after `renderInlineCode`.
