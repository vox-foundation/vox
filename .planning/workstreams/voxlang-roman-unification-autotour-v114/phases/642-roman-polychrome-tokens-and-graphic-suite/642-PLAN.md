---
phase: 642-roman-polychrome-tokens-and-graphic-suite
plan: 01
type: execute
wave: 1
depends_on:
  - 641-live-gui-autotour-and-authentic-cv-capture
files_modified:
  - docs/src/assets/vox_hero_banner.webp
  - docs/src/assets/vox_two_lanes_architecture.webp
  - docs/src/assets/vox_language_suite_tour.webp
  - docs/src/assets/axis/federated-kb-openwiki-arch.webp
  - docs/src/assets/axis/scientia-research-arxiv-flywheel.webp
  - docs/src/assets/axis/axis_dual_mode_architecture.webp
  - docs/src/assets/axis/axis_five_lanes_diagram.webp
  - crates/vox-gui/assets/diagrams/axis_hero_banner.webp
  - crates/vox-gui/assets/diagrams/axis_dual_mode_architecture.webp
  - crates/vox-gui/assets/diagrams/axis_five_lanes_diagram.webp
  - crates/vox-gui/assets/diagrams/axis_trust_tiers_diagram.webp
  - docs-astro/assets/diagrams/voxlang_hero_banner.webp
  - docs-astro/assets/diagrams/voxlang_pipeline_diagram.webp
  - docs-astro/assets/tours/voxlang_site_tour.webp
autonomous: true
requirements:
  - ROMAN-02
  - ROMAN-03
  - ROMAN-04
  - ROMAN-05
---

# Phase 642 Plan: Vitruvian Classical Roman Polychrome Graphic Suite & 5-Stop README Tours

## Objective

Replace every legacy dark-SaaS (`#0b0f19` / `#22d3ee`) banner, redundant `1 -> 4` diagram, and animated README tour across `vox`, `vox-axis`, and `voxlang.org` with a cohesive **Vitruvian Classical Roman Polychrome Graphic Suite** grounded in Vox Axis's Imperial Carrara (`#FAF6EE` / `#F4ECDC`), Obsidian Basalt (`#17130E` / `#15191C`), and Burnished Brass (`#C59B27` / `#7D5F20`) token contract, self-hosted `Cinzel-SemiBold` + `EBGaramond-Italic` epigraphy, zero story overlap (`SINGLE-DEMO-01`), and strict WAN byte budgets (`vox_hero_banner.webp <= 78 KiB`).

## Master Zero-Overlap Graphic Roster & Budgets

| # | Asset Path(s) | Dimensions | Max Budget | Unique Narrative Story (Zero Overlap) |
| :- | :--- | :--- | :--- | :--- |
| 1 | `docs/src/assets/vox_hero_banner.webp` | `1376×459` | `<= 78 KiB` | **Suite Triptych Masthead:** Sunlit Carrara marble & obsidian-brass entablature framing *(I)* `FABRICA` Acropolis Compiler (`Syntax-K` `-63.7%` + `35` VUV v2 checks), *(II)* `VRBS ROMA & AQVAEDUCTUS` Tauri 2 Workbench (`33` views, `7` in `.vox`), and *(III)* `SCIENTIA & MENS` Celsus HippoRAG Library + pure-Rust QLoRA Foundry (`0.8B–27B`). |
| 2 | `docs/src/assets/vox_two_lanes_architecture.webp` | `1600×720` | `<= 140 KiB` | **Bifurcated Via Execution Plate:** Single checked `HIR / WebIR` gatehouse (`57-rule` grammar + `@pure`/`@uses` capabilities) splitting into **Via I: `--caps` Sandboxed AST Interpreter** (`0ms` Cargo, `VoxDb v100`, `eval.voxlang.org`) and **Via II: Native `ProjectionBundle` Codegen** (`VoxDbTracker` SQLite ordinal workflow replay + `React 19 / Axum` or `Svelte 5 / Tauri 2`). |
| 3 | `docs/src/assets/vox_language_suite_tour.webp` | `1280×800` (`5×6.8s = 34.0s`) | `<= 450 KiB` | **5-Stop CLI & Compiler Suite Reel (`README.md`):** *(I)* `vox check` catching `vox/vuv/hollow-handler` → *(II)* Dual `vox build` (`React 19 + Axum` & `Svelte 5 + Tauri 2`) → *(III)* `$0` Stage-1 `<= 250`-token DOM/RGBA CV repair digest → *(IV)* `vox kb` 3-shard HippoRAG + `vox scientia` Socrates NLI verdicts → *(V)* `82.0% vs 68.0%` (`p = 0.0031`) benchmark caveat & `vox mens` → `oMLX`. |
| 4 | `docs/src/assets/axis/federated-kb-openwiki-arch.webp` | `1400×875` | `<= 110 KiB` | **Epistemic Diptych I — Celsus 3-Shard HippoRAG & OpenWiki Plate:** `Repo-Local`, `Global Library`, and `Vox Canon` (`VoxDb v100`) fusing Tantivy 0.22 BM25 + vectors + HippoRAG PageRank across 4 trust-quarantine tiers + 7-language `vox graph` AST self-healing `openwiki:auto` fences. |
| 5 | `docs/src/assets/axis/scientia-research-arxiv-flywheel.webp` | `1400×875` | `<= 110 KiB` | **Epistemic Diptych II — Scientia Socrates NLI & 7-Stage Preprint Plate:** Local KB preflight → `OpenAlex`/`arXiv`/`SearXNG` harvest → 3-tier Socrates NLI (`CORROBORATED` malachite vs `CONTESTED` oxblood + Anti-Ouroboros taint guard) → digest-bound human `ApprovalToken` → 7-stage `arXiv.org` `.tar.gz` bundle. |
| 6 | `crates/vox-gui/assets/diagrams/axis_dual_mode_architecture.webp` (+ `docs/src/assets/axis/` mirror) | `1600×760` | `<= 140 KiB` | **Portus & Cursus Publicus Dual-Transport Plate (`transport.ts`):** Single UI bundle switching cleanly between **Offline Local Tauri 2 IPC** (`oMLX :8000`, local `VoxDb v100`, `Clavis` OS keyring) and **Remote TOFU SPKI-Pinned TLS** (`RFC 7469` SHA-256 certificate key pin). |
| 7 | `crates/vox-gui/assets/diagrams/axis_five_lanes_diagram.webp` (+ `docs/src/assets/axis/` mirror) | `1600×900` | `<= 155 KiB` | **33-Surface Roman Forum Colonnade Elevation:** Five classical porticos (`Operate 12`, `Develop 8`, `Knowledge 6`, `Compute 4`, `System 3`) with burnished laurel seals distinguishing the **7 `.vox` VUV v2 self-hosted views**. |
| 8 | `crates/vox-gui/assets/diagrams/axis_hero_banner.webp` | `1600×533` | `<= 155 KiB` | **Vox Axis Desktop Workbench Panorama (`vox-axis`):** Elevated Roman engineering vista of `VRBS ROMA` `L0–L5` dependency metropolis, `AQVAEDUCTUS` 4-gate castellum, and `CONCILIVM` causal multi-agent workbench across `4` WCAG themes (`33` views, `7` in `.vox`). |
| 9 | `crates/vox-gui/assets/diagrams/axis_trust_tiers_diagram.webp` | `1600×760` | `<= 130 KiB` | **Dual Castellum Aquae Sluice & Quarantine Plate:** *Aqueduct A* (4-Tier RAG Prompt-Injection Quarantine: `Untrusted` oxblood → `SystemVerified` malachite) orthogonal to *Aqueduct B* (4-Gate Code Cascade + `ADR-029` `BLAKE3/HMAC` wax-seal tool receipts). |
| 10 | `docs-astro/assets/diagrams/voxlang_hero_banner.webp` | `1600×533` | `<= 135 KiB` | **Roman Scriptorium & Tabularium Masthead (`voxlang.org` repo):** Carved Carrara scriptorium desk, compiler-verified `.vox` doctest scrolls, W3C SKOS taxonomy tablets, and `BLAKE3`-verified `Vox Axis -> voxlang.org` auto-tour mirror. |
| 11 | `docs-astro/assets/diagrams/voxlang_pipeline_diagram.webp` | `1600×760` | `<= 120 KiB` | **Vitruvian Scriptorium-to-Beacon Publishing Pipeline Plate:** `docs/src` + `crates/vox-gui` (`BLAKE3` `tour-manifest.v1.json`) → `vox-doc-pipeline` (doctests + SKOS facets + `0` orphans) + Playwright `2880×1800` capture → Astro 7.4 / Starlight 0.42 → Cloudflare Pages (`voxlang.org`) & Coolify (`eval.voxlang.org`). |
| 12 | `docs-astro/assets/tours/voxlang_site_tour.webp` | `1280×800` (`5×6.8s = 34.0s`) | `<= 320 KiB` | **5-Stop Public Site & Verification Engine Tour (`docs-astro/README.md`):** *(I)* `vox-doc-pipeline` doctest & W3C SKOS facet lint → *(II)* `<VoxPlayground />` 6-target capture & `/v1/eval` sandbox → *(III)* `BLAKE3`-hashed `<VoxGuiTourCarousel />` compact entablature → *(IV)* `<VoxCvBeforeAfterLoupe />` wipe + `<VoxInsideCodex />` 2×3 Roman Bento → *(V)* `< 350ms` `10 Mbps` WAN LCP & Playwright WCAG AA contrast gate. |

## Tasks

1. **Task 1 — Bespoke Classical Roman Polychrome Relief Spot Artwork (`scratch/roman_art/`):**
   - Generate 6 text-free Classical Roman Carrara marble, travertine, terracotta, malachite, oxblood wax-seal, and Corinthian bronze architectural relief illustrations via `image-generator` on `#F4ECDC` warm parchment grounds (`acropolis_compiler_temple`, `urbs_roma_aqueduct_panorama`, `celsus_library_codex_seals`, `mens_forge_aerarium_medallion`, `portus_cursus_colonnade`, `scriptorium_tabularium_desk`).
2. **Task 2 — `@2x` Playwright + Sharp + `img2webp` Vitruvian Renderer & Fail-Closed Stage-1 DOM CV Audit (`scratch/render_v114_roman_plates.mjs`):**
   - Load `Cinzel-SemiBold.woff2`, `EBGaramond-Italic.woff2`, `Inter-Regular.woff2`, and `Inter-Medium.woff2` directly from `crates/vox-gui/ui/public/fonts/` as base64 `@font-face` rules.
   - Frame every plate in an authentic Vitruvian double-fillet obsidian-bronze (`#17130E`) + burnished-brass (`#C59B27`) architectural border over `#FAF6EE` / `#F4ECDC` travertine parchment so plates harmonize on both GitHub Light and GitHub Dark without `<picture>` or `srcset`.
   - Run an automated Stage-1 DOM CV audit on every static canvas and every animated tour stop (`textOverflowCount === 0`, `clippedPillCount === 0`, `lowContrastCount === 0` (`>= 4.5:1` WCAG AA), `digitalColorLeakCount === 0`, `bannedSlopCount === 0`).
3. **Task 3 — Exact Byte-Budget Verification & Direct Multimodal Visual Inspection:**
   - Encode static plates via `docs-astro/node_modules/sharp` WebP (`smartSubsample: true`, `effort: 6`) and 5-stop animated `.webp` tours via `img2webp` (`-d 6800` ms/stop = `34.0s` loop), verifying every byte budget (`vox_hero_banner.webp <= 78 KiB`) and visually inspecting rendered `.webp` outputs via `read_file`.
