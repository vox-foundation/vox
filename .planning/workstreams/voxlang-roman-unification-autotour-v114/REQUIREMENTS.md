# Requirements: Vox — Milestone `v11.4` (`voxlang-roman-unification-autotour-v114`)

**Defined:** 2026-12-09
**Core Value:** The compiler, orchestrator, runtime, knowledge base, desktop workbench (`Vox Axis`), and public documentation site (`voxlang.org`) build, stay verified, and pass CI from one unified truth with zero split-brain, 100% offline/standalone operation, and continuously self-refreshing visual & technical accuracy.

## v11.4 Requirements

### 1. Split-Brain Elimination & Single-Truth Sync (`UNIFY`)

- [ ] **UNIFY-01**: Operator and CI run against a single unified `origin/main` carrying the verified `v11.0` + `v10.4`/`v10.5` + `v11.3` workspace strata (transplanted cleanly from a fresh `origin/main` worktree without reviving deleted `v9.10` files) with all 10 `ssot-drift` generators green.
- [ ] **UNIFY-02**: `vox-doc-pipeline` retires the frontpage `why_vox` clone lock (`SYNCED_BLOCKS = &[]` in `crates/vox-doc-pipeline/src/pipeline/lint.rs:556`), allowing `docs/src/index.mdx` to imply *Why Vox* via `<VoxPlayground />` without breaking `README.md` or scoped doc lints.
- [ ] **UNIFY-03**: `README.md`, `crates/vox-gui/README.md`, `docs-astro/README.md`, `docs/src/index.mdx`, tutorials, and how-to guides report identical, verified facts (`VoxDb v100`, dual `React 19 + Axum` & `Svelte 5 + Tauri 2` targets, `424` MCP tools / `1,444` ops, `33` GUI views / `7` `.vox`-self-hosted) with `0` `ssot-drift` or `drift_gate` deficits.
- [ ] **UNIFY-04**: `README.md` retains `## The CLI` with literal `vox commands --recommended` (`command_compliance` green), avoids bare `` `vox-lang` `` crate collisions (`spoke:vox-lang` / `--spoke=vox-lang`), and keeps strict 4-grade honesty labels (`Working` / `Prototype` / `Research` / `Not started`).
- [ ] **UNIFY-05**: Every reader-facing tutorial, how-to, and reference route remains reachable via standard Markdown `[Label](/route/)` links (`0` `docs_orphan_pages`, `0` broken `lychee` offline links, `7/7` `tutorial-verify.vox` green).

### 2. Live-GUI Auto-Tour & Authentic Pass-1/Pass-2 CV Pipeline (`CAPTURE`)

- [ ] **CAPTURE-01**: `frontpage-tour-capture.spec.ts` fixes `TURN_EVENT_KINDS` and canvas backdrop `Image.decode()` synchronization (`--disable-partial-raster`), capturing **all** current Vox Axis tour slides (`Topology` Living Polychrome Rome + GigMe sidebar, `Blast radius`, `Chat & CV` with real `<ChatCvFlywheelReceipt>`, `Harness` `AQVAEDUCTUS`, `Research`, `Memory`, `Doc Studio`, `Publish`, `MENS & Models`, `GSD .vox`, `Themes`) at `2880×1800` across Light (`arcane`) and Dark (`slate`/`void`) with `axeViolations === 0` and `outerOverflowPx === 0`.
- [ ] **CAPTURE-02**: `frontpage-tour-capture.spec.ts` captures an **authentic live-GUI Pass-1 vs. Pass-2 CV repair pair** inside the real `crates/vox-gui/ui` app (`#view=harness-health` seeded defect in Pass 1 -> genuine `<= 250`-token Stage-1 `cv_digest` -> repaired VUV v2 deck in Pass 2), replacing the synthetic HTML mockups.
- [ ] **CAPTURE-03**: A deterministic Sharp encoder (`docs-astro/scripts/encode-axis-tour.mjs` + `scripts/docs/refresh-axis-tour.vox`) emits `1280w`/`2560w` Light & Dark `.webp` frames, refreshes `axis_hero_tour.webp` (`6.5s–7.5s`/stop, `<= 480 KiB`), and stamps per-asset `BLAKE3` digests into `tour-manifest.v1.json` and `cv-before-after.v1.json` (`0` stale `Nov 19` captures remaining).
- [ ] **CAPTURE-04**: `vox ci gui-tour-parity` fails closed whenever `crates/vox-gui/{ui/src,vox_src}/**` or `contracts/gui/**` `BLAKE3` digests diverge from `tour-manifest.v1.json` or when `carousels.ts` slide IDs diverge from the manifest.
- [ ] **CAPTURE-05**: `.github/workflows/docs-deploy.yml` detects GUI `BLAKE3` drift on `main`, automatically builds `crates/vox-gui/ui` and runs headless Playwright + Sharp to refresh tour & CV captures before `pnpm --dir docs-astro build`, and verifies `cross-repo-parity`.

### 3. Classical Roman Polychrome Design System & Graphic Suite (`ROMAN`)

- [ ] **ROMAN-01**: `docs-astro` self-hosts `Cinzel-SemiBold.woff2` (`24 KiB`) and `EBGaramond-Italic.woff2` (`18 KiB`) in `docs-astro/public/fonts/` and aligns frontpage showcase CSS tokens with Vox Axis's Classical Roman Polychrome palette (Imperial Carrara `#FAF6EE`/`#E5D9C3` + AA antique brass `#7D5F20` in Light; Obsidian Basalt `#0C0E10`/`#1F262B` + burnished brass `#E2BE5B` in Dark), removing cold neon-cyan `#22d3ee` SaaS chrome.
- [ ] **ROMAN-02**: Bespoke banners and architectural plates across `README.md`, `crates/vox-gui/README.md`, `docs-astro/README.md`, and `voxlang.org` use cohesive Classical Roman architectural relief & cartography styling with WCAG AA contrast and zero `.svg`/`srcset` violations in `README.md` or `index.mdx`.
- [ ] **ROMAN-03**: The 3 GitHub repository `README.md` files each feature a distinct, non-overlapping 5-stop animated `.webp` guided tour (`6.5s–7.5s` per stop, `<= 480 KiB`), with `2.95 MiB` of orphaned legacy `Nov 10` tours removed.
- [ ] **ROMAN-04**: Above-the-fold eager image payload on `voxlang.org` (`vox_hero_banner.webp` + `nathaniel_hawthorne_bust.webp`) stays `<= 85 KiB` (well below the `120 KiB` cap).
- [ ] **ROMAN-05**: Zero two graphics across `README.md` or `voxlang.org` repeat the `"1 file -> 4 drifting layers / hollow mockup button"` diagram; `schema-fragmentation.*` is retired from the frontpage.

### 4. Central Collapsed Vox Axis Tour & Single-Demo Deduplication (`TOUR`)

- [ ] **TOUR-01**: `<VoxPlayground />` (*What the compiler produces*, upgraded with a real Svelte 5 + Tauri 2 compiler capture alongside React 19 + Axum) serves as the **sole** frontpage demonstration of single-source multi-target compilation (`SINGLE-DEMO-01`), with the redundant `## Why Vox` section removed from `docs/src/index.mdx`.
- [ ] **TOUR-02**: `## Vox Axis, the desktop app` immediately follows `<VoxPlayground />` as the central anchor of `voxlang.org`, housing `<VoxGuiTourCarousel />` and the live-GUI `<VoxCvBeforeAfterLoupe />` inside one cohesive Roman architectural frame.
- [ ] **TOUR-03**: `VoxCarousel.astro` collapses the bloated 4-field prose block (`what` + `why` + `ai` + `users` `<dl>`) into **one** concise `<= 190`-char architectural caption plus a single compact metadata pill bar (`Surface` / `.vox VUV v2` badge + `$ <cli>` + `GUI BLAKE3` + cast-brass guide CTA).
- [ ] **TOUR-04**: `VoxCarousel.astro` and all HTML/MDX captions tokenize inline code spans into `<code>` elements (`rawBacktickCount === 0` across every slide and section on `/`).
- [ ] **TOUR-05**: `<VoxCvBeforeAfterLoupe />` scrubs the authentic live-GUI Pass-1 vs. Pass-2 frames via `clip-path: inset(...)` (`beforeRect.width === afterRect.width` across `0..100%`, keyboard + pointer accessible, synced with Light/Dark theme toggle).

### 5. Separately Styled `What is inside` Roman Codex & Deep Repo Coverage (`CODEX`)

- [ ] **CODEX-01**: `<VoxSubsystemsCarousel />` is replaced by `<VoxInsideCodex.astro>` — a visually distinct **2×3 Classical Roman Domain Tablet Bento Grid** (`I · FABRICA`, `II · CONCILIVM`, `III · BIBLIOTHECA`, `IV · SCIENTIA`, `V · MENS`, `VI · SCRIPTORIVM & CLAVIS`) pairing plain-English titles with classical subtitles and maintaining `<= 2px` row-height alignment across desktop viewports.
- [ ] **CODEX-02**: Selecting any of the 6 Roman Domain Tablets drives a **shared `col-span-full` Obsidian Basalt Scriptorium Proof Well** below the grid displaying real, compiler/CLI-verified `.vox` source, terminal output, crate names, and deep-dive doc links without shifting card heights.
- [ ] **CODEX-03**: `<VoxInsideCodex />` and `README.md` surface Vox's full 138-crate language & compiler differentiators beyond web CRUD: `@pure`/`@uses` → Tauri 2 ACLs & `--caps` sandbox, `Option`/`Result`/phantom `Id[T]`, `-63.7%` `Syntax-K`, 35-check VUV v2, `vox import-ui`, 57-rule ISO EBNF/`XGrammar-2`, and `VoxDiagram`.
- [ ] **CODEX-04**: `<VoxInsideCodex />` and `README.md` surface Vox's runtime, epistemic, and ML depth: `VoxDbTracker` ordinal workflow replay, `#seq` + `traceparent` Concilium & Iroh QUIC Populi mesh, `ADR-025` hopper locks, `ADR-029` `BLAKE3` tool receipts, 3-layer HippoRAG PageRank/Leiden KB + 4 trust tiers + 7-language `vox graph` + AST self-healing OpenWiki, Socrates 3-tier NLI → 7-stage `arXiv.org` `.tar.gz` Scientia bundles, pure-Rust Candle QLoRA (`W-BFD`, AST MinHash dedup, 16-suite `HeldoutFirewall`, McNemar $p=0.0031$) + `oMLX`, Polars/Arrow `std.frame`, sub-ms 5-shell OSC-633 PTY (`!nu`), and `Clavis` + `vox-crypto`.
- [ ] **CODEX-05**: Flagship tutorials and how-to guides (`how-to-axis-workbench.md`, `how-to-author-views.md`, `tut-ui-integration.md`, `expl-architecture.md`) cross-link cleanly from the 6 Codex pillars and reflect live `v11.4` screenshots and commands.

### 6. Multi-Agent Adversarial Editorial + CV/VLM Audits & Live Deployment (`AUDIT`)

- [ ] **AUDIT-01**: Independent adversarial editorial & systems-PL critic agents audit `README.md`, `crates/vox-gui/README.md`, `docs-astro/README.md`, and `docs/src/index.mdx` **after** authoring, verifying zero AI-slop clichés, zero multi-target repetition outside `<VoxPlayground />`, and high information density; all findings are remediated before merge.
- [ ] **AUDIT-02**: Independent multimodal VLM (`Visus`) & CV critic agents audit every newly rendered Roman graphic, animated tour stop, live GUI tour capture, and the rendered `voxlang.org` frontpage in Light & Dark modes (`>= 0.95` visual quality, `0` clipped text/controls, `0` contrast failures, cohesive Roman aesthetic) with a persisted Before/After scorecard.
- [ ] **AUDIT-03**: Automated Playwright frontpage gates verify `10 Mbps` WAN `LCP <= 350 ms`, `CLS === 0`, `clsAfterScroll === 0`, `eagerImageBytes <= 122_880`, `axeViolations === 0`, `rawBacktickCount === 0`, and `<= 2px` sibling card/button alignment.
- [ ] **AUDIT-04**: All PR CI checks (`Check, Build, and Test`, `Linux ssot-drift`, `Docs Quality`, `GUI UI`, `vox-audit`) pass `100%` green and merge cleanly to `main`.
- [ ] **AUDIT-05**: Post-merge `docs-deploy.yml` completes green and Playwright `smoke.spec.ts` + HTTP asset/manifest verification confirm the new live GUI captures, `<VoxCvBeforeAfterLoupe />`, `<VoxInsideCodex />`, and Roman graphics are live on `https://voxlang.org/`.

### Screenshots (Phase 646)

- [ ] **SHOT-01**: Axis tour and CV loupe HD assets are true-resolution (`*-2560.webp` >= 2560 px wide) from `1440x900@2x` captures; encoder refuses to upscale.
- [ ] **SHOT-02**: Frontpage hero uses a sharp live Vox Axis capture (light/dark) at >= 2x its display width.
- [ ] **SHOT-03**: A single screenshot SSOT manifest covers every docs/README screenshot; a CI gate fails on unlisted, orphaned, duplicate or under-resolution images.
- [ ] **SHOT-04**: Tutorials and how-tos showing Vox Axis use current SSOT captures with alt text; stale images removed.
- [ ] **SHOT-05**: Captures refresh autonomously on GUI hash drift (scheduled/`docs-deploy.yml` job opens or updates a PR), and the frontpage spec asserts naturalWidth >= 2x rendered width.

## Deferred Requirements (`v12.0+`)

- **WASM-01**: In-browser WASM live `.vox` evaluation inside `<VoxPlayground />` without hitting `eval.voxlang.org/v1/eval`.
- **VUV-33**: Migrating the remaining 26 TSX Vox Axis surfaces to `.vox` VUV v2 beyond the shipped `7` hybrid surfaces.

## Out of Scope

| Feature | Reason |
|---------|--------|
| Blindly merging `wip/v104-aurora-and-mens-v103` directly into `main` | Rooted 11 commits behind `origin/main`; resurrects files deleted in `v9.10` (`#760`). Use clean worktree strata transplant. |
| Synthetic HTML mockups for Vox Axis or CV Before/After screenshots | Violates visual honesty; every GUI and Pass-1/Pass-2 capture must render directly from `crates/vox-gui/ui` via Playwright. |
| Repeating "1 file -> 4 drifting copies / hollow mockup button" outside `<VoxPlayground />` | Wastes space and dilutes Vox's 6 deeper architectural pillars (`SINGLE-DEMO-01`). |
| Second `<VoxCarousel>` instance for `What is inside` | Causes 22-tab carousel fatigue; `What is inside` must be its own separately styled `<VoxInsideCodex />` section. |
| `.svg`, `srcset`, or `<source>` tags inside `README.md` or raw `docs/src/index.mdx` | Hard-banned by `vox ci readme-assets` (`crates/vox-cli-ci/src/readme_assets.rs`). |

## Traceability

| Requirement | Phase | Status |
|-------------|-------|--------|
| UNIFY-01 | Phase 640 | Pending |
| UNIFY-02 | Phase 640 | Pending |
| UNIFY-03 | Phase 644 | Pending |
| UNIFY-04 | Phase 644 | Pending |
| UNIFY-05 | Phase 644 | Pending |
| CAPTURE-01 | Phase 641 | Pending |
| CAPTURE-02 | Phase 641 | Pending |
| CAPTURE-03 | Phase 641 | Pending |
| CAPTURE-04 | Phase 641 | Pending |
| CAPTURE-05 | Phase 641 | Pending |
| ROMAN-01 | Phase 642 | Pending |
| ROMAN-02 | Phase 642 | Pending |
| ROMAN-03 | Phase 642 | Pending |
| ROMAN-04 | Phase 642 | Pending |
| ROMAN-05 | Phase 642 | Pending |
| TOUR-01 | Phase 643 | Pending |
| TOUR-02 | Phase 643 | Pending |
| TOUR-03 | Phase 643 | Pending |
| TOUR-04 | Phase 643 | Pending |
| TOUR-05 | Phase 643 | Pending |
| CODEX-01 | Phase 643 | Pending |
| CODEX-02 | Phase 643 | Pending |
| CODEX-03 | Phase 643 | Pending |
| CODEX-04 | Phase 643 | Pending |
| CODEX-05 | Phase 644 | Pending |
| AUDIT-01 | Phase 645 | Pending |
| AUDIT-02 | Phase 645 | Pending |
| AUDIT-03 | Phase 645 | Pending |
| AUDIT-04 | Phase 645 | Pending |
| AUDIT-05 | Phase 645 | Pending |
| SHOT-01 | Phase 646 | Pending |
| SHOT-02 | Phase 646 | Pending |
| SHOT-03 | Phase 646 | Pending |
| SHOT-04 | Phase 646 | Pending |
| SHOT-05 | Phase 646 | Pending |

**Coverage:**
- v11.4 requirements: `30` total
- Mapped to phases: `30` (`Phases 640–645`)
- Unmapped: `0` ✓

---
*Requirements defined: 2026-12-09*
*Last updated: 2026-12-09 after roadmap traceability mapping*

## Phase 646 — Screenshot SSOT

- [ ] **SHOT-01**: `tour-manifest.v1.json` is the single deduplicated screenshot manifest with an entry for every SURFACE_REGISTRY surface (live, or skip with a reason).
- [ ] **SHOT-02**: Every live surface has light+dark 2560w captures from the existing capture spec; hero banner and hero tour are 2560 wide.
- [ ] **SHOT-03**: `vox ci gui-tour-parity --check` fails when a doc/README references an Axis screenshot missing from the manifest or narrower than 2560px.
- [ ] **SHOT-04**: Docs home hero, tutorials and READMEs reference only 2560 manifest assets; legacy duplicates deleted.
- [ ] **SHOT-05**: Regeneration runs on a weekly schedule and on GUI change, delivered as a PR.
