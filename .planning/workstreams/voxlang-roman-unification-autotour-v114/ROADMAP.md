# Roadmap: Milestone `v11.4` (`voxlang-roman-unification-autotour-v114`)

## Overview

Milestone `v11.4` eliminates all three-way split-brain across `origin/main`, the `v11.0`/`v10.5` workspace, `README.md`, and `voxlang.org`; wires a fail-closed `BLAKE3` + Playwright + Sharp live-GUI capture pipeline that keeps every Vox Axis tour slide (`Topology`, `Blast radius`, `Chat & CV`, `Harness`, `Research`, `Memory`, `Doc Studio`, `Publish`, `MENS & Models`, `GSD .vox`, `Themes`) and an **authentic live-GUI Pass-1 vs. Pass-2 CV repair pair** continuously up to date; unifies `docs-astro` and all bespoke graphics under Vox Axis's Classical Roman Polychrome aesthetic (Imperial Carrara & Obsidian Basalt + self-hosted `Cinzel`/`EB Garamond`); simplifies `## Vox Axis, the desktop app` into a collapsed single-caption centerpiece (`SINGLE-DEMO-01`, retiring redundant `## Why Vox` / "4 drifting files" repeats); replaces `<VoxSubsystemsCarousel />` with a separately styled **`<VoxInsideCodex />` 2×3 Roman Domain Tablet Bento + Obsidian Scriptorium Proof Well** showcasing Vox's full 138-crate depth; and gates merge + live deployment on independent multi-agent adversarial editorial and multimodal VLM (`Visus`) before/after audits.

## Global Milestone Invariants

- **Truth Before Pixels:** No screenshot or Pass-1/Pass-2 CV comparison may use synthetic HTML mockups; every GUI frame must render directly from `crates/vox-gui/ui` via Playwright.
- **`SINGLE-DEMO-01` Deduplication:** Single-source multi-target projection is demonstrated **once** in `<VoxPlayground />` (*What the compiler produces*) and never repeated across `## Why Vox`, `schema-fragmentation.*`, `What is inside`, or multiple banners.
- **Zero New Dependencies:** Reuse workspace `vox_crypto::secure_hash` (`BLAKE3`), Playwright Chromium, and `docs-astro` `sharp@^0.35.4` (`layers.toml` & `transport-providers.v1.json` untouched).
- **Zero Raw Backticks & Strict Honesty:** Every rendered page and carousel slide asserts `rawBacktickCount === 0`, and every status table uses strictly `Working` / `Prototype` / `Research` / `Not started`.
- **Frontpage WAN Performance:** Preserve `10 Mbps` WAN `LCP <= 350 ms`, `CLS === 0`, `clsAfterScroll === 0`, and above-fold `eagerImageBytes <= 122_880` (`<= 85 KiB` target).

---

## Phases (`640–646`)

- [x] **Phase 640: Clean `v11.0`/`v10.5`/`v11.3` Mainline Convergence & Rust Doc-Gate Alignment** (`UNIFY-01..02`)
- [x] **Phase 641: BLAKE3 Live-GUI Auto-Tour Harness, Authentic Pass-1/Pass-2 CV Capture & `docs-deploy.yml` Automation** (`CAPTURE-01..05`)
- [x] **Phase 642: Classical Roman Polychrome Theme Unification, Self-Hosted Typography & Bespoke Roman Graphic Suite** (`ROMAN-01..05`)
- [x] **Phase 643: Collapsed Central Vox Axis Tour & Separately Styled `<VoxInsideCodex />` Frontpage Overhaul** (`TOUR-01..05`, `CODEX-01..04`)
- [x] **Phase 644: Cross-Repo READMEs, Flagship Tutorials & How-To Guide Deep Synchronization** (`UNIFY-03..05`, `CODEX-05`)
- [x] **Phase 645: Multi-Agent Adversarial Editorial + CV/VLM Audit Loop, WAN Perf Gate & Live `voxlang.org` Verification** (`AUDIT-01..05`)
- [ ] **Phase 646: High-Resolution Screenshot SSOT, Hero Recapture, Tutorial Axis Refresh & Autonomous Freshness** (`SHOT-01..05`)

### Phase 646: Screenshot SSOT and hi-res docs refresh

**Goal:** Every Vox Axis screenshot in docs and READMEs is generated from one deduplicated manifest covering all SURFACE_REGISTRY surfaces, at 2560px (2560px assets already meet the bar). Replace low-res images, starting with the docs home-page hero, and update tutorials that show stale pre-Axis UI. Regeneration runs autonomously (scheduled or on GUI change), and a drift check fails when a doc references an asset that is missing from the manifest or narrower than 2560px. Extend the v11.4 auto-tour pipeline rather than adding a parallel one.
**Requirements**: SHOT-01, SHOT-02, SHOT-03, SHOT-04, SHOT-05
**Depends on:** Phase 645
**Plans:** 3 plans

Plans:
- [ ] 646-01-PLAN.md — Manifest v2 covering all 33 SURFACE_REGISTRY surfaces + 2560 captures and 2560 hero assets
- [ ] 646-02-PLAN.md — Doc-reference drift check in `vox ci gui-tour-parity` (missing from manifest / under 2560 fails)
- [ ] 646-03-PLAN.md — Repoint hero, tutorials and READMEs to 2560 assets, delete duplicates, scheduled PR-based refresh

---

## Phase Details

### Phase 640: Clean `v11.0`/`v10.5`/`v11.3` Mainline Convergence & Rust Doc-Gate Alignment

**Goal:** Unify `origin/main` with the verified `v11.3` + `v11.0`/`v10.4`/`v10.5` codebase strata and retire the obsolete `why_vox` frontpage clone lock so docs, CLI, and GUI speak from one live truth without `ssot-drift` or `drift_gate` reverts.
**Depends on:** Current `origin/main` (`af0ec2dcd`)
**Execution Mode:** `[SEQUENTIAL]` clean worktree transplant (`0` resurrected `v9.10` deleted files).
**Requirements:** `UNIFY-01`, `UNIFY-02`
**Success Criteria:**
  1. A clean worktree cut from `origin/main` integrates `v11.3` + `v11.0`/`v10.4`/`v10.5` (`vox-codegen-svelte`, VUV v2, `vox import-ui`/`import-types`, `gui-vuv-sync`, 7 `vox_src/*.vox` views, `<ChatCvFlywheelReceipt>`, `oMLX`/`spoke-scope-policy.v1.yaml`, Living Polychrome Rome rig) with `0` resurrected `v9.10` files.
  2. `crates/vox-doc-pipeline/src/pipeline/lint.rs:556` sets `SYNCED_BLOCKS: &[&str] = &[]` (with unit tests updated), decoupling `/` from duplicating `README.md`'s `why_vox` prose.
  3. `vox-arch-check`, `gui-vuv-sync --check`, all 10 `ssot-drift` generators, `env CI=1 vox ci ssot-drift`, and `vox audit docs --check-drift` pass with `0` deficits and merge cleanly to `main`.

### Phase 641: BLAKE3 Live-GUI Auto-Tour Harness, Authentic Pass-1/Pass-2 CV Capture & `docs-deploy.yml` Automation

**Goal:** Replace every stale `Nov 19` screenshot and synthetic HTML CV mockup with authentic `2880×1800` Light & Dark captures rendered directly from `crates/vox-gui/ui`, backed by a fail-closed `BLAKE3` CI check and self-refreshing `docs-deploy.yml` pipeline.
**Depends on:** Phase 640
**Execution Mode:** Wave 1 `[PARALLEL-SAFE]`: `frontpage-tour-capture.spec.ts` fixes + Sharp encoder (`encode-axis-tour.mjs`), `vox ci gui-tour-parity` Rust BLAKE3 verifier. Wave 2 `[SEQUENTIAL]`: full headless Chromium capture run + `docs-deploy.yml` integration.
**Requirements:** `CAPTURE-01`, `CAPTURE-02`, `CAPTURE-03`, `CAPTURE-04`, `CAPTURE-05`
**Success Criteria:**
  1. `frontpage-tour-capture.spec.ts` uses valid `TURN_EVENT_KINDS`, awaits canvas backdrop `Image.decode()` under `--disable-partial-raster`, and captures all 11+ live tour slides (`Topology`, `Blast radius`, `Chat & CV` showing real `<ChatCvFlywheelReceipt>`, `Harness`, `Research`, `Memory`, `Doc Studio`, `Publish`, `MENS & Models`, `GSD .vox`, `Themes`) across `arcane` and `slate`/`void` with `axeViolations === 0` and `outerOverflowPx === 0`.
  2. `frontpage-tour-capture.spec.ts` captures a real `#view=harness-health` Pass-1 seeded layout/padding defect and Pass-2 converged VUV v2 repair inside the identical live Vox Axis shell, emitting pixel-registered `1280w`/`2560w` Light & Dark `.webp` frames plus genuine `<= 250`-token `cv_digest` JSON in `cv-before-after.v1.json`.
  3. `encode-axis-tour.mjs` / `refresh-axis-tour.vox` refreshes all `docs/src/assets/axis/hd/*.webp` files (`0` `Nov 19` files remaining), `axis_hero_tour.webp` (`6.5s–7.5s`/stop, `<= 480 KiB`), and `tour-manifest.v1.json` with per-file `BLAKE3` hashes.
  4. `vox ci gui-tour-parity` fails closed on mutated GUI source or mismatched `carousels.ts` slide IDs, and `.github/workflows/docs-deploy.yml` automatically rebuilds `vox-gui/ui` + regenerates captures whenever GUI `BLAKE3` hashes drift.

### Phase 642: Classical Roman Polychrome Theme Unification, Self-Hosted Typography & Bespoke Roman Graphic Suite

**Goal:** Bring `voxlang.org` and all 3 public repository visual suites into cohesive Classical Roman Polychrome harmony (Imperial Carrara, Obsidian Basalt, burnished brass, self-hosted `Cinzel` & `EB Garamond`), eliminating neon-cyan SaaS chrome and all duplicate 1→4 diagrams.
**Depends on:** Phase 641
**Execution Mode:** Wave 1 `[PARALLEL-SAFE]`: self-hosted fonts + Roman CSS tokens in `docs-astro`, Vitruvian Roman hero banners & architectural plates + 3 distinct 5-stop README animated `.webp` tours. Wave 2 `[SEQUENTIAL]`: eager byte-budget & `readme-assets` verification + legacy `2.95 MiB` tour & `schema-fragmentation.*` cleanup.
**Requirements:** `ROMAN-01`, `ROMAN-02`, `ROMAN-03`, `ROMAN-04`, `ROMAN-05`
**Success Criteria:**
  1. `Cinzel-SemiBold.woff2` (`24 KiB`) and `EBGaramond-Italic.woff2` (`18 KiB`) load locally from `docs-astro/public/fonts/` (`0` external Google Font requests), and showcase surfaces in `reader-layout.css` use Imperial Carrara (`#FAF6EE`/`#E5D9C3`/`#7D5F20`) in Light mode and Obsidian Basalt (`#0C0E10`/`#1F262B`/`#E2BE5B`) in Dark mode (`>= 4.5:1` WCAG AA text contrast).
  2. Every bespoke banner, architectural plate, and 5-stop animated `.webp` README tour (`6.5s–7.5s`/stop, `<= 480 KiB` each across `vox`, `vox-axis`, and `voxlang.org`) uses Classical Roman polychrome relief/cartography styling with zero repeated 1→4 prisms and passes `vox ci readme-assets`.
  3. Above-fold `vox_hero_banner.webp` (`<= 78 KiB`) + `nathaniel_hawthorne_bust.webp` (`<= 6 KiB`) total `<= 85 KiB` eager transfer, and `2.95 MiB` of orphaned `Nov 10` tours + frontpage `schema-fragmentation.*` are retired.

### Phase 643: Collapsed Central Vox Axis Tour & Separately Styled `<VoxInsideCodex />` Frontpage Overhaul

**Goal:** Restructure `docs/src/index.mdx` so `<VoxPlayground />` demonstrates multi-target compilation once, a collapsed single-caption **Vox Axis Desktop Tour + Live CV Loupe** anchors the page, and a brand-new **`<VoxInsideCodex />` 2×3 Roman Domain Tablet Bento + Obsidian Scriptorium Proof Well** showcases Vox's 6 deep technical pillars.
**Depends on:** Phases 641, 642
**Execution Mode:** Wave 1 `[PARALLEL-SAFE]`: `VoxCarousel.astro` collapsed caption + `<code>` tokenizer + `<VoxCvBeforeAfterLoupe />` pairing; `<VoxInsideCodex.astro>` 6-tablet Roman bento + shared Scriptorium Proof Well; `<VoxPlayground />` Svelte 5 + Tauri 2 compiler capture upgrade. Wave 2 `[SEQUENTIAL]`: `docs/src/index.mdx` assembly + Playwright `suite-portal-showcase.spec.ts` / `v89-quality.spec.ts` updates.
**Requirements:** `TOUR-01`, `TOUR-02`, `TOUR-03`, `TOUR-04`, `TOUR-05`, `CODEX-01`, `CODEX-02`, `CODEX-03`, `CODEX-04`
**Success Criteria:**
  1. `docs/src/index.mdx` demonstrates multi-target output solely in `<VoxPlayground />` (including Svelte 5 + Tauri 2), omits `## Why Vox` / `schema-fragmentation`, and places `## Vox Axis, the desktop app` (`<VoxGuiTourCarousel />` + `<VoxCvBeforeAfterLoupe />`) directly below as the central interactive showcase.
  2. `VoxCarousel.astro` renders one concise `<= 190`-char caption + compact metadata/CLI/BLAKE3 pill bar (`~72%` footer height reduction) and tokenizes inline code spans into `<code>` tags (`rawBacktickCount === 0` across all slides).
  3. `<VoxInsideCodex.astro>` replaces `<VoxSubsystemsCarousel />` with 6 equal-height (`<= 2px` row delta) Roman Domain Tablets (`I · FABRICA`, `II · CONCILIVM`, `III · BIBLIOTHECA`, `IV · SCIENTIA`, `V · MENS`, `VI · SCRIPTORIVM & CLAVIS`) driving a shared `col-span-full` Obsidian Basalt Scriptorium Proof Well with real `.vox`/CLI artifacts across all 6 pillars.

### Phase 644: Cross-Repo READMEs, Flagship Tutorials & How-To Guide Deep Synchronization

**Goal:** Bring `README.md`, `crates/vox-gui/README.md`, `docs-astro/README.md`, and reader guides/tutorials into 100% factual, visual, and stylistic alignment with `v11.4` and the 6-pillar deep inventory.
**Depends on:** Phase 643
**Execution Mode:** Wave 1 `[PARALLEL-SAFE]`: `README.md` (with `## The CLI` + `vox commands --recommended` + 60-row matrix), `crates/vox-gui/README.md` + `docs-astro/README.md`, flagship how-to & tutorial updates (`how-to-axis-workbench.md`, `how-to-author-views.md`, `tut-ui-integration.md`, `expl-architecture.md`). Wave 2 `[SEQUENTIAL]`: `vox-doc-pipeline --lint-only`, `doctest-md --strict`, `tutorial-verify.vox`, `lychee` offline links, and `cross-repo-parity`.
**Requirements:** `UNIFY-03`, `UNIFY-04`, `UNIFY-05`, `CODEX-05`
**Success Criteria:**
  1. All 3 READMEs and updated tutorials/how-tos agree 100% on capabilities, numbers, Roman graphics, and strict 4-grade honesty labels, with zero duplicate tour animations and zero bare `` `vox-lang` `` crate collisions.
  2. `vox ci ssot-drift`, `vox audit docs --check-drift`, `vox-doc-pipeline --lint-only`, `vox ci doctest-md --strict`, `tutorial-verify.vox` (`7/7`), `docs_orphan_pages` (`0` orphans), and `lychee` offline link checks all pass with `0` errors.

### Phase 645: Multi-Agent Adversarial Editorial + CV/VLM Audit Loop, WAN Perf Gate & Live `voxlang.org` Verification

**Goal:** Critique all authored copy and rendered visuals via independent adversarial editorial, systems-PL, and multimodal VLM (`Visus`) critic agents, remediate every finding, prove before/after CV + WAN performance improvements, merge green CI to `main`, and confirm live deployment on `https://voxlang.org/`.
**Depends on:** Phase 644
**Execution Mode:** Wave 1 `[PARALLEL-SAFE]`: parallel adversarial editorial critic, systems-PL technical critic, and dual Light/Dark multimodal VLM (`Visus`) visual critics. Wave 2 `[SEQUENTIAL]`: remediation pass + full Playwright WAN perf/CV suite + PR merge + live `https://voxlang.org` `smoke.spec.ts` verification.
**Requirements:** `AUDIT-01`, `AUDIT-02`, `AUDIT-03`, `AUDIT-04`, `AUDIT-05`
**Success Criteria:**
  1. Independent post-write adversarial editorial and systems-PL critics confirm zero AI-slop phrasing, zero multi-target repetition outside `<VoxPlayground />`, and complete 6-pillar technical accuracy across `README.md` and `voxlang.org`.
  2. Independent multimodal VLM & CV critics confirm `>= 0.95` visual quality across all Roman graphics, animated tour stops, live GUI captures, and Light/Dark `voxlang.org` renders (`0` clipped elements, `0` contrast failures, persisted Before/After scorecard).
  3. Playwright verifies `10 Mbps` WAN `LCP <= 350 ms`, `CLS === 0`, `clsAfterScroll === 0`, `eagerImageBytes <= 122_880`, `axeViolations === 0`, `rawBacktickCount === 0`, and non-squished `clip-path` wipe scrubbing.
  4. PR merges with `100%` green GitHub Actions CI, `docs-deploy.yml` succeeds on `main`, and Playwright `smoke.spec.ts` + live HTTP checks confirm every updated capture, component, and graphic is live on `https://voxlang.org/`.

### Phase 646: High-Resolution Screenshot SSOT, Hero Recapture, Tutorial Axis Refresh & Autonomous Freshness
**Goal:** Every screenshot on `voxlang.org` (frontpage hero, Axis tour, CV loupe, tutorials and how-tos) is sharp at 2x DPR, rendered from the live `crates/vox-gui/ui` harness, declared once in a single screenshot SSOT manifest, deduplicated, and refreshed autonomously when the GUI changes.
**Depends on:** Phase 645 (and PR #827 frontpage rewrite)
**Evidence (2026-12-18):** `docs/src/assets/axis/hd/*-2560.webp` files are actually `1024x640` (Phase 641 promised `2880x1800` sources), so they upscale ~1.6x at 642 CSS px on 2x displays; `vox_hero_banner.webp` (`1376x459`) is a collage whose embedded UI text is illegible at display size.
**Requirements:** `SHOT-01`, `SHOT-02`, `SHOT-03`, `SHOT-04`, `SHOT-05`
**Success Criteria:**
  1. All `hd/*-2560.webp` files have natural width `>= 2560` (and `*-1280` `>= 1280`), produced from `1440x900@2x` captures; the encoder fails closed instead of upscaling a smaller source.
  2. The frontpage hero shows a sharp live Vox Axis capture (natural width `>= 2x` its CSS display width at 1440 px viewport, light/dark variants) instead of the illegible collage.
  3. One screenshot SSOT manifest lists every docs screenshot (id, surface/route, theme, viewport, DPR, consumers); a gate finds every `<img>`/markdown image under `docs/src` and README files, fails on unlisted, orphaned, duplicate (same surface captured twice), or under-resolution images.
  4. Tutorials and how-tos that show Vox Axis use current captures from the SSOT (no stale pre-Axis or `Nov 19` images), with alt text.
  5. A scheduled/`docs-deploy.yml` job regenerates captures when GUI source hashes drift and opens or updates a PR automatically; the frontpage test asserts `naturalWidth >= 2 x rendered width` for content screenshots.
**Plans:** 7 plans (waves: 1 → 2 → 3 → 4 → 5 → 6 → 7)

Plans:
- [ ] 646-01-PLAN.md — Tracer: hero shot through manifest `shots[]` → DPR-2 capture → no-upscale crop encode → header-measured gate → `VoxHeroShot` on `/` and the GitHub README top image → decoded ≥ 2x test (`SHOT-01`, `SHOT-02`)
- [ ] 646-02-PLAN.md — Collapse every hand-copied shot list into `shots[]`; manifest-driven choreography table; `--only` refresh; full true-2x recapture; drop `cv-flywheel-after` dups (`SHOT-01`, `SHOT-03`)
- [ ] 646-03-PLAN.md — Consumer-scan gate (unlisted/orphan/duplicate/alt/relative-path/mirror, consumers recorded); repoint tutorials & how-tos to `hd/`; delete synthetic, duplicate and orphan images in the screenshot dirs (`SHOT-03`, `SHOT-04`)
- [ ] 646-04-PLAN.md — All 33 surfaces covered: 19 generic + 2 chrome shots captured at true 2x; gate fails on an uncovered registry view (`SHOT-03`)
- [ ] 646-05-PLAN.md — [decision: README screen format] vox-gui README screens become SSOT mirrors; per-(shot, theme) orphan rule; delete 44 MB of stale 1x PNGs (`SHOT-03`, `SHOT-04`)
- [ ] 646-06-PLAN.md — [decision: PR drift policy] Scheduled `Axis Tour Refresh` draft-PR bot; remove deploy-time uncommitted refresh; optional advisory freshness in the PR gate (`SHOT-05`)
- [ ] 646-07-PLAN.md — Manifest-driven `@shot-resolution` ≥ 2x test on `/` and every consumer page, wired into docs-quality CI; carousel `sizes` fix; SSOT docs; orphan cleanup outside the screenshot dirs (`SHOT-05`, `SHOT-04`)

