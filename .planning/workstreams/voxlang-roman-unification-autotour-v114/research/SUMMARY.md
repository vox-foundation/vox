# Project Research Summary

**Project:** Vox (`Milestone v11.4` — `voxlang-roman-unification-autotour-v114`)
**Domain:** Programming Language Portal (`voxlang.org`), Desktop GUI Live Auto-Tour & CV Pipeline (`crates/vox-gui`), Classical Roman Polychrome Design System, and Cross-Repository Single-Truth Governance
**Researched:** 2026-12-09
**Confidence:** HIGH

## Executive Summary

Milestone `v11.4` resolves a systemic three-way split-brain across `origin/main`, the local `v11.0`/`v10.4`/`v10.5` workspace, and `voxlang.org` while replacing stale `Nov 19` screenshots, synthetic HTML mockups, cold neon-cyan SaaS chrome, and 7-way `"1 file -> 4 drifting copies"` repetition with an authentic, continuously self-refreshing Classical Roman Polychrome experience. Forensic audits across all 4 research lanes proved that `48 of 64` `.webp` captures in `docs/src/assets/axis/hd/` still date from `Nov 19` (predating `v10.1` external-booking-app drag-snap sidebar, `v10.4` Aurora Polychrome, `v10.5` Living Polychrome Rome, and `v11.0` `.vox` VUV v2 self-hosted views), `cv-flywheel-{before,after}-*` were fake standalone HTML mockups rather than real `vox-gui` renders, `VoxCarousel.astro` currently leaks `55+` unparsed raw backticks to live visitors, and `docs-astro` references `Cinzel` in CSS without shipping `Cinzel-SemiBold.woff2` or `EBGaramond-Italic.woff2`.

The recommended architecture sequences execution cleanly so zero CI workarounds or reverts ever recur: **first**, land the `v11.3` + `v11.0`/`v10.4`/`v10.5` strata onto `origin/main` from a clean worktree (never blindly merging `wip/v104-aurora-and-mens-v103`, which is 11 commits behind `origin/main` and would resurrect deleted `v9.10` files) and run all 10 `ssot-drift` generators; **second**, fix the two `frontpage-tour-capture.spec.ts` bugs (`TURN_EVENT_KINDS` event drop hiding `<ChatCvFlywheelReceipt>` and dark canvas backdrop decode races) and wire a zero-new-dependency `BLAKE3` (`vox_crypto`) + Playwright (`1440×900 @ DSF=2`) + `sharp@0.35.4` pipeline into `docs-deploy.yml` that captures every live Vox Axis view plus a genuine `#view=harness-health` Pass-1 defect vs. Pass-2 repair pair; **third**, unify `docs-astro` around Vox Axis's Imperial Carrara (`#FAF6EE` / `#D4AF37`) & Obsidian Basalt (`#0C0E10` / `#E2BE5B`) Roman tokens + self-hosted `Cinzel`/`EB Garamond`, collapse `<VoxGuiTourCarousel />`'s 4-field `<dl>` into one `<= 190`-char caption + pill bar, retire the redundant `## Why Vox` / `schema-fragmentation` section on `/` (`SYNCED_BLOCKS = &[]` in `vox-doc-pipeline`), and replace the duplicate `<VoxSubsystemsCarousel />` with `<VoxInsideCodex.astro>` (a 2×3 Roman Domain Tablet matrix + shared Obsidian Basalt Scriptorium Proof Well covering all 6 technical pillars); and **fourth**, craft unified Roman-esque plates/banners/tours and pass independent multi-agent adversarial editorial + multimodal VLM (`Visus`) before/after audits and live `https://voxlang.org` verification.

## Key Findings

### Recommended Stack

Full analysis: [`STACK.md`](./STACK.md). Every required tool is already pinned in the workspace (`0` new Cargo or npm dependencies, preserving `layers.toml` and `transport-providers.v1.json`).

**Core technologies:**
- **Clean `origin/main` Strata Transplant + 10-Generator `ssot-drift` Chain**: Transplants `vox-codegen-svelte`, VUV v2, `vox import-ui`/`import-types`, `gui-vuv-sync`, 7 `vox_src/*.vox` views, `ChatCvFlywheelReceipt`, `oMLX`/`spoke-scope-policy.v1.yaml`, and `v10.4`/`v10.5` Roman polychrome rigs onto `origin/main` without reviving deleted `v9.10` files.
- **Playwright Chromium (`1440×900 @ DSF=2` + `--disable-partial-raster`)**: Renders live `crates/vox-gui/ui` surfaces in Imperial Carrara (`arcane`) and Obsidian (`slate`/`void`), awaiting canvas backdrop image decode (`LudusSandbox.tsx`, `HarnessRiverPanel.tsx`) and valid `TURN_EVENT_KINDS` so `<ChatCvFlywheelReceipt>` and `VRBS ROMA` capture authentically.
- **`sharp@^0.35.4` (`docs-astro`) + `vox_crypto::secure_hash` (`BLAKE3` in `vox-cli-ci`)**: Encodes `1280w` & `2560w` static `.webp` frames, `6.5s–7.5s`/stop multi-frame animated `.webp` tours (`<= 480 KiB`), and fail-closed `BLAKE3` GUI source + per-asset manifests (`tour-manifest.v1.json`, `cv-before-after.v1.json`) inside `.github/workflows/docs-deploy.yml`.

### Expected Features

Full inventory across 138+ crates and 950+ docs: [`FEATURES.md`](./FEATURES.md).

**Must have (table stakes):**
- **Zero Split-Brain Across All 4 Surfaces (`UNIFY`)**: `origin/main`, `README.md`, `crates/vox-gui/README.md`, `docs-astro/README.md`, `docs/src/index.mdx`, tutorials, and how-to guides agree 100% on `VoxDb v100`, dual targets (`React 19 + Axum` and `Svelte 5 runes + Tauri 2 Channel<T>`), `424` MCP tools (`1,444` ops), `33` GUI views (`7` `.vox`-self-hosted), and CLI flags.
- **`SINGLE-DEMO-01` Deduplication**: Multi-target `.vox` projection is demonstrated **once** in `<VoxPlayground />` (*What the compiler produces*, upgraded with a Svelte 5 + Tauri 2 tab/example) and never repeated across `## Why Vox`, `schema-fragmentation.*`, `What is inside`, or multiple diagrams.
- **100% Fresh Live-GUI Captures & Authentic Pass-1/Pass-2 CV Pair (`CAPTURE`)**: Zero `Nov 19` screenshots remain; all tour slides (`Topology`, `Blast radius`, `Chat & CV`, `Harness`, `Research`, `Memory`, `Doc Studio`, `Publish`, `MENS & Models`, `GSD .vox`, `Themes`) and the Pass-1 vs. Pass-2 CV wipe capture render directly from the live `crates/vox-gui/ui` app and auto-refresh via `docs-deploy.yml`.

**Should have (differentiators):**
- **Collapsed Central Desktop Tour (`TOUR`)**: `<VoxGuiTourCarousel />` + `<VoxCvBeforeAfterLoupe />` form one cohesive Roman showcase right below `<VoxPlayground />`, collapsing the 4-row prose `<dl>` (`72%` vertical bloat reduction) and rendering inline `<code>` tokens cleanly (`0` raw backtick leaks).
- **Separately Styled `<VoxInsideCodex.astro>` (`CODEX`)**: A 2×3 Classical Roman Tablet Bento Grid + shared `col-span-full` Obsidian Basalt Scriptorium Proof Well surfacing all 6 under-advertised pillars:
  1. `I · FABRICA` — Capability/effect algebra (`@pure`, `@uses` → Tauri 2 ACLs, `--caps`), `Option[T]`/`Result[T]`/phantom `Id[T]`, `-63.7%` `Syntax-K`, 35-check VUV v2, `vox import-ui`, 57-rule ISO EBNF/`XGrammar-2`, `VoxDiagram`.
  2. `II · CONCILIVM` — Durable `VoxDbTracker` ordinal workflow replay (`ADR-019`), `#seq` + W3C `traceparent` `CausalSwarmStamp` & Iroh QUIC Populi mesh, `ADR-025` hopper locks, `ADR-029` `BLAKE3` MAC tool receipts, 3-breakpoint KV caching.
  3. `III · BIBLIOTHECA` — 3-layer federated `vox kb` (Tantivy 0.22 BM25 + dense vectors + HippoRAG Personalized PageRank & Leiden across 4 fail-closed trust tiers), 7-language `vox graph`, 2-tier AST self-healing `openwiki:auto`.
  4. `IV · SCIENTIA` — `Off | Auto | Fast | Deep` research continuum, Live KB Preflight, Socrates 3-tier NLI + Anti-Ouroboros taint gate, `+1 Wave` steering, dual-`ApprovalToken` 7-stage zero-stub `arXiv.org` LaTeX/BibTeX `.tar.gz` bundles.
  5. `V · MENS` — Pure-Rust Candle QLoRA (`0.8B–27B`, `--use-rslora`, `W-BFD` packing), AST Tabulation MinHash dedup, 16-suite `XXH3-128` `HeldoutFirewall` (`0` leaks), exact McNemar gates (`82.0% vs 68.0%`, $p=0.0031$), Apple Silicon `oMLX` LoRA serving (`1.56×` prefix-KV p50 speedup).
  6. `VI · SCRIPTORIVM & CLAVIS` — Sandboxed `256 MB` Polars/Arrow `std.{frame,array,plot,tensor}` (`vox py`), sub-ms 5-shell WebGL2 OSC-633 PTY (`!nu` + persistent `VoxReplSession`), multi-account OS-Keychain `Clavis` (`vox-secrets`), `#![forbid(unsafe_code)]` `vox-crypto`.
- **Unified Roman-Esque Graphics & Multi-Agent Adversarial Sign-Off (`ROMAN` & `AUDIT`)**: Cohesive Vitruvian Carrara/Obsidian/burnished-brass banners, 5-stop README tours, and architectural plates audited by independent adversarial copy + multimodal VLM critics.

**Defer (`v12.0+`):**
- Browser-compiled WASM live `.vox` execution inside `<VoxPlayground />` (currently backed by compiler-captured artifacts + `eval.voxlang.org/v1/eval`).
- Full `33/33` Vox Axis `.vox` VUV v2 self-hosting migration beyond the shipped `7` hybrid surfaces.

### Architecture Approach

Full specification: [`ARCHITECTURE.md`](./ARCHITECTURE.md). Unifies `docs-astro` visually with `vox-gui` by self-hosting `Cinzel-SemiBold.woff2` (`24 KiB`) and `EBGaramond-Italic.woff2` (`18 KiB`) in `docs-astro/public/fonts/`, replacing electric-cyan `#22d3ee`/`#38bdf8` SaaS accents on showcase surfaces with Imperial Carrara marble (`#FAF6EE` / `#E5D9C3` / `#7D5F20` AA brass) in Light mode and Obsidian Basalt (`#0C0E10` / `#1F262B` / `#E2BE5B` burnished brass) in Dark mode, and structuring `docs/src/index.mdx` into five non-overlapping acts: (1) Roman Hero + Hawthorne Epigraph + 3 Entry Tiers, (2) `<VoxPlayground />` (*What the compiler produces* — sole multi-target demonstration), (3) Central `<VoxGuiTourCarousel />` (collapsed 1-caption chrome) + authentic live-GUI `<VoxCvBeforeAfterLoupe />`, (4) Separately styled `<VoxInsideCodex />` (2×3 Roman Domain Tablets + shared Basalt Proof Well), and (5) Empirical McNemar Proof, Tradeoffs/Status `<details>`, and Markdown-linked Diátaxis Directory.

**Major components:**
1. **`vox ci gui-tour-parity` + `frontpage-tour-capture.spec.ts` + `encode-axis-tour.mjs`** — BLAKE3-fingerprinted live-GUI Playwright capture & Sharp encoder wired into `docs-deploy.yml`.
2. **`VoxCarousel.astro` / `VoxGuiTourCarousel.astro` + `VoxCvBeforeAfterLoupe.astro`** — Collapsed single-caption Roman showcase with inline `<code>` tokenizer (`0` raw backticks) and pixel-registered `clip-path: inset(...)` real-GUI Pass-1/Pass-2 wipe loupe.
3. **`VoxInsideCodex.astro`** — Purpose-built 2×3 Classical Roman Tablet Bento + shared Scriptorium Proof Well replacing `<VoxSubsystemsCarousel />`.
4. **Roman Polychrome Graphic Suite** — Non-overlapping Vitruvian relief banners, 5-stop `6.5s–7.5s` README `.webp` tours, and architectural plates across `vox`, `vox-axis`, and `voxlang.org`.

### Critical Pitfalls

Full gate & line-number map: [`PITFALLS.md`](./PITFALLS.md).

1. **Blindly Merging Dirty `wip/v104-aurora-and-mens-v103`** — Resurrects files deleted in `v9.10` (`#760`). *Prevention:* Cut a clean worktree from `origin/main` and transplant only the verified `v11.3` + `v11.0`/`v10.4`/`v10.5` strata.
2. **Hard-Coded Rust & Playwright `why_vox` / `README.md` Gates** — `lint.rs:556` (`SYNCED_BLOCKS = &["why_vox"]`), `validators.rs:176-197` (`## The CLI` must contain `vox commands --recommended`), `docs_production_audit_e2e.rs:121-124` (`"## Three ways in"` / `"1 minute:"`), `readme_assets.rs:12-54` (bans `.svg`/`srcset`/`<source>` in `README.md` & `index.mdx`), and `suite-portal-showcase.spec.ts` (`#why-vox` & `1 / 12` assertions). *Prevention:* Update `lint.rs:556` (`SYNCED_BLOCKS = &[]`) and Playwright specs atomically with the layout refactor.
3. **55+ Raw Backticks in Carousel DOM & HTML Captions** — `el.textContent` in `VoxCarousel.astro` and Markdown backticks inside `<div align="center"><p>` leak literal `` ` `` characters. *Prevention:* Safe `<code>` tokenizer + `<code>` HTML tags + full-`<main>` backtick assertion across all slides (`rawBacktickCount === 0`).
4. **`vox-lang` Spoke ID vs. Retired `vox-lang` Crate Collision & `docs_orphan_pages` JSX Blind Spot** — Bare `` `vox-lang` `` trips `drift_gate` (`extractor.rs:14`), and `prune.rs:84` ignores `<a href>` HTML links. *Prevention:* Write `` `spoke:vox-lang` `` / `` `--spoke=vox-lang` `` in prose and keep the Diátaxis footer table in standard Markdown `[Label](/route/)` syntax.
5. **`120 KiB` Eager Image Cap & Canvas Dark-Plate Race** — Current eager transfer is `114.5 KiB` (`5.5 KiB` headroom), and `waitForTimeout(250)` races `-slate.webp` canvas decode. *Prevention:* Cap `vox_hero_banner.webp <= 78 KiB` + `nathaniel_hawthorne_bust.webp <= 6 KiB`, await `HTMLImageElement.decode()` + `--disable-partial-raster`, and assert `lcpMs <= 350` & `clsScore === 0`.

## Implications for Roadmap

Based on research dependencies, a **6-phase roadmap (`Phases 640–645`)** eliminates split-brain from the bottom up before touching visual presentation, then locks everything behind automated CI and adversarial audits:

### Phase 640: Clean `v11.0`/`v10.5`/`v11.3` Mainline Convergence & Rust Doc-Gate Alignment
**Rationale:** `voxlang.org` and `README.md` cannot truthfully document shipped capabilities without split-brain or `drift_gate` reverts until `origin/main` carries the verified `v11.0` + `v10.4`/`v10.5` + `v11.3` strata and `lint.rs:556` (`SYNCED_BLOCKS`) is updated.
**Delivers:** Clean `origin/main` convergence PR(s), 10-generator `ssot-drift` green run, `SYNCED_BLOCKS = &[]` retirement for frontpage `why_vox` deduplication, and `0` `drift_gate`/`ssot-drift` deficits.
**Addresses:** `UNIFY-01..05` | **Avoids:** Git topology resurrection trap, `vox-lang` spoke collision, `vox commands --recommended` compliance failure.

### Phase 641: BLAKE3 Live-GUI Auto-Tour Harness, Authentic Pass-1/Pass-2 CV Capture & `docs-deploy.yml` Automation
**Rationale:** Fresh, authentic GUI screenshots and Pass-1/Pass-2 CV captures must exist on disk (and be reproducible in CI) before wiring the new frontpage showcase and animated tours.
**Delivers:** Fixed `frontpage-tour-capture.spec.ts` (`TURN_EVENT_KINDS`, canvas decode await, `--disable-partial-raster`, 11+ live surfaces incl. `Topology`, `Blast radius`, `Chat & CV`, `MENS & Models`, `GSD`), authentic live `#view=harness-health` Pass-1 vs. Pass-2 CV capture + real `cv_digest` JSON, Sharp encoder (`1280w`/`2560w` + `axis_hero_tour.webp`), `vox ci gui-tour-parity` BLAKE3 gate, and self-refreshing `docs-deploy.yml` workflow.
**Addresses:** `CAPTURE-01..06` | **Avoids:** Stale `Nov 19` screenshots, fake HTML CV mockups, vacuous `fs.existsSync` CI check.

### Phase 642: Classical Roman Polychrome Theme Unification, Self-Hosted Typography & Bespoke Roman Graphic Suite
**Rationale:** Establishes the shared Carrara/Obsidian/burnished-brass visual tokens, self-hosted `Cinzel`/`EB Garamond` fonts, and non-overlapping Roman-esque banners, 5-stop README tours (`6.5s–7.5s`/stop), and architectural plates before assembling the frontpage and READMEs.
**Delivers:** `Cinzel-SemiBold.woff2` + `EBGaramond-Italic.woff2` in `docs-astro/public/fonts/`, Roman Polychrome CSS surface tokens in `reader-layout.css`, new Vitruvian Roman hero banners, 3 distinct 5-stop README `.webp` tours (`<= 480 KiB`), Roman architectural plates, and cleanup of `2.95 MiB` orphaned legacy tours + `schema-fragmentation.*`.
**Addresses:** `ROMAN-01..05` | **Avoids:** Cold neon-cyan SaaS clash, `> 120 KiB` eager hero payload, `readme-assets` `.svg`/`srcset` violations.

### Phase 643: Collapsed Central Vox Axis Tour & Separately Styled `<VoxInsideCodex />` Frontpage Overhaul
**Rationale:** With live captures and Roman tokens ready, restructures `docs/src/index.mdx` around `<VoxPlayground />` (upgraded with Svelte 5 + Tauri 2, sole multi-target demo), the collapsed-caption central `<VoxGuiTourCarousel />` + `<VoxCvBeforeAfterLoupe />`, and the brand-new 2×3 Roman Tablet `<VoxInsideCodex.astro>` + Obsidian Scriptorium Proof Well.
**Delivers:** Collapsed `VoxCarousel.astro` (`<= 190`-char single caption + inline `<code>` tokenizer + pill bar), cohesive Axis + CV Loupe container, `VoxInsideCodex.astro` covering all 6 technical pillars, retired frontpage `## Why Vox` repeat, and updated Playwright showcase specs.
**Addresses:** `TOUR-01..05`, `CODEX-01..05` | **Avoids:** 55+ raw backtick leaks, carousel fatigue, `<= 2px` bento row-height drift, orphaned Diátaxis links.

### Phase 644: Cross-Repo READMEs, Flagship Tutorials & How-To Guide Deep Synchronization
**Rationale:** Synchronizes `README.md`, `crates/vox-gui/README.md`, `docs-astro/README.md`, and reader guides (`how-to-axis-workbench.md`, `how-to-author-views.md`, `tut-ui-integration.md`, `expl-architecture.md`) with the new Roman visuals, live captures, and deduplicated 6-pillar narrative.
**Delivers:** Tight, human-voiced, non-repetitive 4-repo READMEs (`Working`/`Prototype`/`Research`/`Not started` 60-row matrix, `## The CLI` with `vox commands --recommended`), updated guides/tutorials, `0` doctest/link errors, and `vox ci cross-repo-parity`.
**Addresses:** `UNIFY-04..05`, `CODEX-05` | **Avoids:** Cross-README duplication, stale tutorial screenshots, broken `.vox` doctests.

### Phase 645: Multi-Agent Adversarial Editorial + CV/VLM Audit Loop, WAN Perf Gate & Live `voxlang.org` Verification
**Rationale:** Enforces "adversarially audit and critique after writing, confirmed before and after" — running independent editorial, systems-PL, and multimodal VLM (`Visus`) critics over the rendered DOM and every graphic, remediating findings, merging to `main`, and proving live `https://voxlang.org` parity.
**Delivers:** Before/After CV & WAN performance scorecard (`LCP <= 350 ms`, `CLS = 0`, `eagerImageBytes <= 120 KiB`, `axeViolations = 0`, `rawBacktickCount = 0`), multi-agent adversarial editorial + VLM remediation pass, green GitHub CI merge, and live `https://voxlang.org` Playwright `smoke.spec.ts` proof.
**Addresses:** `AUDIT-01..06` | **Avoids:** Unreviewed AI-sounding prose, unverified post-deploy 404/cache drift.

### Phase Ordering Rationale

- **Truth before pixels (`640 -> 641`):** Merging the `v11.0`/`v10.5` codebase truth and building the real Playwright capture harness first guarantees zero mocked UI and zero `ssot-drift` reverts.
- **Design tokens & assets before components (`642 -> 643 -> 644`):** Self-hosting `Cinzel`/`EB Garamond`, Roman CSS tokens, and Vitruvian graphics first prevents double-touching Astro components and READMEs.
- **Adversarial post-write gate (`645`):** Dedicated post-implementation critique and live `https://voxlang.org` smoke verification prevent shipping uncritiqued copy or stale CDN assets.

### Research Flags

- **Phases needing extra care during execution:** **Phase 640** (selective git strata transplant from clean `origin/main` worktree) and **Phase 641** (Playwright `--disable-partial-raster` + canvas image decode synchronization).
- **Phases with complete file-and-line blueprints (skip extra research-phase):** **Phases 642, 643, 644, 645** — exact CSS hex tokens, Astro props, Rust gate lines, and Playwright selectors are already pinned in `STACK.md`, `FEATURES.md`, `ARCHITECTURE.md`, and `PITFALLS.md`.

## Confidence Assessment

| Area | Confidence | Notes |
|------|------------|-------|
| Stack & Live Pipeline | HIGH | Verified against `docs-deploy.yml`, `frontpage-tour-capture.spec.ts`, `docs-astro/package.json` (`sharp@0.35.4`), and `vox-cli-ci` (`vox_crypto`). |
| Deep Repo Features | HIGH | Grounded in 138+ workspace crates, `where-things-live.md`, ADRs, and empirical benchmark JSONs. |
| Roman Architecture & Layout | HIGH | Extracted directly from `crates/vox-gui/ui/src/styles/tokens*.css`, `public/fonts/`, and `VoxCarousel.astro`. |
| Pitfalls & CI Gates | HIGH | Every Rust validator (`lint.rs`, `validators.rs`, `extractor.rs`, `prune.rs`, `readme_assets.rs`) and Playwright spec audited by line number. |

**Overall confidence:** HIGH

### Gaps to Address

- **Live `vox-gui` Tour Mock Data Completeness:** During Phase 641, ensure `installTourMockOverrides()` provides deterministic, realistic sample DTOs for any newly added slide (`mens`/`models`) so captures show rich, truthful telemetry with zero loading skeletons or error toasts.

## Sources

### Primary (HIGH confidence — In-Repo Ground Truth)
- `.planning/workstreams/voxlang-roman-unification-autotour-v114/research/{STACK,FEATURES,ARCHITECTURE,PITFALLS}.md`
- `crates/vox-gui/ui/e2e/review/frontpage-tour-capture.spec.ts`, `crates/vox-gui/ui/src/styles/tokens.generated.css`, `crates/vox-gui/ui/public/fonts/`
- `crates/vox-doc-pipeline/src/pipeline/lint.rs`, `crates/vox-cli/src/commands/ci/command_compliance/validators.rs`, `crates/vox-cli-ci/src/readme_assets.rs`
- `docs-astro/src/components/{VoxCarousel,VoxGuiTourCarousel,VoxSubsystemsCarousel,VoxCvBeforeAfterLoupe,VoxPlayground}.astro`
- `.github/workflows/docs-deploy.yml`, `docs-astro/tests/{suite-portal-showcase,frontpage-perf-and-cv-flywheel}.spec.ts`

---
*Research completed: 2026-12-09*
*Ready for roadmap: yes*
