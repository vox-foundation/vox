---
phase: 642-roman-polychrome-tokens-and-graphic-suite
plan: 01
status: complete
completed_at: "2026-12-09T12:14:02Z"
requirements_completed:
  - ROMAN-02
  - ROMAN-03
  - ROMAN-04
  - ROMAN-05
---

# Phase 642 Summary: Vitruvian Classical Roman Polychrome Graphic Suite & 5-Stop README Tours

## What Was Built

1. **Bespoke Classical Roman Polychrome Relief & Elevation Spot Artworks (`scratch/roman_art/`):**
   - Generated 6 text-free Piranesi/Vitruvian polychrome marble, travertine, terracotta, malachite, oxblood wax-seal, and Corinthian bronze architectural relief illustrations via `image-generator`:
     - `acropolis_compiler_temple.jpg` (Carrara marble & travertine temple pediment + burnished brass keystone medallion)
     - `urbs_roma_aqueduct_panorama.jpg` (6-terrace `Vrbs Roma` metropolis + multi-tier `Castellum Aquae` verdigris sluices)
     - `celsus_library_codex_seals.jpg` (Celsus marble scroll archive niche + inlaid malachite laurel seal & oxblood wax seal)
     - `mens_forge_aerarium_medallion.jpg` (Obsidian basalt & Corinthian brass Aerarium roundel with Roman kiln & bronze anvil)
     - `portus_cursus_colonnade.jpg` (5-portico Roman Forum colonnade elevation + stone Portus lighthouse beacon)
     - `scriptorium_tabularium_desk.jpg` (Carved Roman Scriptorium desk with wax-sealed scrolls & brass Vitruvian dividers)

2. **`@2x` Playwright + Sharp + `img2webp` Vitruvian Renderer & Stage-1 DOM CV Gate (`scratch/render_v114_roman_plates.mjs`):**
   - Embedded `Cinzel-SemiBold.woff2`, `EBGaramond-Italic.woff2`, `Inter-Regular.woff2`, and `Inter-Medium.woff2` directly from `crates/vox-gui/ui/public/fonts/` as base64 `@font-face` rules so every plate renders authentic Trajan epigraphic capitals and classical book-serif mottos offline.
   - Framed every canvas in an obsidian-bronze (`#17130E`) + double burnished-brass (`#C59B27` / `#B88E28`) Vitruvian border over sunlit Imperial Carrara & travertine parchment (`#FAF6EE` → `#F2E8D5`) so every single `.webp` plate harmonizes on both GitHub Light and GitHub Dark without `<picture>` or `srcset`.
   - Enforced a fail-closed Stage-1 DOM CV audit across all 20 canvases (10 static plates + 10 animated tour stops): `textOverflowCount === 0`, `clippedPillCount === 0` (including `.plate-ground` scroll bounds and `.tour-step` non-empty label verification), `lowContrastCount === 0` (`>= 4.5:1` WCAG 2.1 AA), `digitalColorLeakCount === 0` (zero `#22d3ee`/`#38bdf8` neon cyan), `bannedSlopCount === 0`, `rawBacktickCount === 0`, and `rawEmojiCount === 0`.

3. **Direct Multimodal Visual Inspection & Self-Critique Fixes (`10` rendered outputs inspected via `read_file`):**
   - Caught and remediated three visual defects invisible to loose DOM checks before finalizing:
     1. Escaped `&lt;VoxPlayground /&gt;` in `voxlang_site_tour` Stop `II`'s architrave step tab (raw `<VoxPlayground />` had been swallowed as an unknown HTML custom tag) and added a `tour-step` non-empty text gate.
     2. Tightened vertical spacing on `axis_dual_mode_architecture.webp` and added `.plate-ground` `scrollHeight <= clientHeight` enforcement so the bottom plinth footer renders with full corner-tick clearance.
     3. Adjusted Sharp crop bounds and `object-fit: contain` framing on `acropolis_compiler_temple` and `portus_cursus_colonnade` so full triangular temple pediments and the Portus lighthouse lantern render completely uncropped.

## Verified Dimensions, Byte Budgets & Stage-1 CV Scorecard

| # | Asset Path(s) | Exact Dimensions | Actual Size (`Bytes` / `KiB`) | Budget Ceiling | Quality / Pacing | Stage-1 CV & Visual Audit |
| :- | :--- | :--- | :--- | :--- | :--- | :--- |
| 1 | `docs/src/assets/vox_hero_banner.webp` | `1376×459` | `75,608 B` (`73.8 KiB`) | `<= 78 KiB` | Sharp `q=82` | **PASS** (`73.8 + 25.7 = 99.5 KiB < 120 KiB` WAN eager budget) |
| 2 | `docs/src/assets/vox_two_lanes_architecture.webp` | `1600×720` | `129,084 B` (`126.1 KiB`) | `<= 140 KiB` | Sharp `q=84` | **PASS** (`0` defects) |
| 3 | `docs/src/assets/vox_language_suite_tour.webp` | `1280×800` (`5` stops) | `300,552 B` (`293.5 KiB`) | `<= 450 KiB` | `5 × 6,800 ms = 34.0s` (`q=80`) | **PASS** (`5/5` stops clean) |
| 4 | `docs/src/assets/axis/federated-kb-openwiki-arch.webp` | `1400×875` | `110,226 B` (`107.6 KiB`) | `<= 110 KiB` | Sharp `q=80` | **PASS** (`0` defects) |
| 5 | `docs/src/assets/axis/scientia-research-arxiv-flywheel.webp` | `1400×875` | `110,038 B` (`107.5 KiB`) | `<= 110 KiB` | Sharp `q=82` | **PASS** (`0` defects) |
| 6 | `crates/vox-gui/assets/diagrams/axis_dual_mode_architecture.webp` (+ `docs/src/assets/axis/` mirror) | `1600×760` | `106,294 B` (`103.8 KiB`) | `<= 140 KiB` | Sharp `q=84` | **PASS** (`0` defects) |
| 7 | `crates/vox-gui/assets/diagrams/axis_five_lanes_diagram.webp` (+ `docs/src/assets/axis/` mirror) | `1600×900` | `134,424 B` (`131.3 KiB`) | `<= 155 KiB` | Sharp `q=84` | **PASS** (`0` defects) |
| 8 | `crates/vox-gui/assets/diagrams/axis_hero_banner.webp` | `1600×533` | `136,378 B` (`133.2 KiB`) | `<= 155 KiB` | Sharp `q=86` | **PASS** (`0` defects) |
| 9 | `crates/vox-gui/assets/diagrams/axis_trust_tiers_diagram.webp` | `1600×760` | `122,116 B` (`119.3 KiB`) | `<= 130 KiB` | Sharp `q=84` | **PASS** (`0` defects) |
| 10 | `docs-astro/assets/diagrams/voxlang_hero_banner.webp` | `1600×533` | `95,528 B` (`93.3 KiB`) | `<= 135 KiB` | Sharp `q=84` | **PASS** (`0` defects) |
| 11 | `docs-astro/assets/diagrams/voxlang_pipeline_diagram.webp` | `1600×760` | `97,736 B` (`95.4 KiB`) | `<= 120 KiB` | Sharp `q=82` | **PASS** (`0` defects) |
| 12 | `docs-astro/assets/tours/voxlang_site_tour.webp` | `1280×800` (`5` stops) | `264,830 B` (`258.6 KiB`) | `<= 320 KiB` | `5 × 6,800 ms = 34.0s` (`q=78`) | **PASS** (`5/5` stops clean) |

## Scope & Hygiene Confirmation

- Untouched per multi-agent boundary: `docs/src/assets/axis/hd/*` and `crates/vox-gui/assets/tours/axis_hero_tour.webp` (reserved for Agent 2's live Playwright GUI capture).
- Zero git state mutations executed; zero repo files deleted.
