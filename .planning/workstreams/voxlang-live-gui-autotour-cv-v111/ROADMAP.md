# Roadmap: Milestone `v11.1` (`voxlang-live-gui-autotour-cv-v111`)

## Overview
Milestone `v11.1` eliminates static screenshot rot between `crates/vox-gui` and `voxlang.org` by wiring a BLAKE3 source-fingerprinted Playwright + Sharp WebP auto-tour pipeline into `docs-deploy.yml` and embedding an interactive **CV Flywheel Before/After `clip-path` wipe loupe** (`<VoxCvBeforeAfterLoupe />`) inline on `voxlang.org` backed by real Pass-1 → Stage-1-Digest → Pass-2 captures.

## Phases (`630–634`)

> **Status note (2026-12-16):** All five `v11.1` phases were superseded and delivered in `voxlang-roman-unification-autotour-v114` (Phases `641–645`).

- [x] **Phase 630: BLAKE3 Source-Fingerprinted GUI Auto-Tour Harness, WebP Encoder & `tour-manifest.v1.json`** (`AUTO-TOUR-02..05` — delivered via `v11.4` Phase 641)
- [x] **Phase 631: Real Pass-1/Pass-2 CV Flywheel Capture Pair & `<VoxCvBeforeAfterLoupe />` Inline Astro Island** (`CV-INLINE-01..05` — delivered via `v11.4` Phases 641 & 643)
- [x] **Phase 632: `docs-deploy.yml` GUI Path Triggers, CI Chromium Cache, Astro Build Guards & Cross-Repo Parity** (`AUTO-TOUR-01`, `DEPLOY-VERIFY-01`, `DOCS-SYNC-02..03` — delivered via `v11.4` Phases 641 & 645)
- [x] **Phase 633: Full Documentation, Tutorial & Guide Sync (`v11.0` + `v11.1`) & Doctest Verification** (`DOCS-SYNC-01`, `DOCS-SYNC-04` — delivered via `v11.4` Phase 644)
- [x] **Phase 634: Doubt-Driven Mutation Tests, Load-Time Budget Audit & Live `https://voxlang.org` Post-Deploy Verification** (`DEPLOY-VERIFY-02..04` — delivered via `v11.4` Phase 645)

---

## Phase Details

### Phase 630: BLAKE3 Source-Fingerprinted GUI Auto-Tour Harness, WebP Encoder & `tour-manifest.v1.json`
**Goal:** Deterministic 1-command regeneration of all `<VoxGuiTourCarousel />` `1280w`/`2560w` light & dark `.webp` slides, animated `axis_hero_tour.webp`, and `tour-manifest.v1.json` whenever `crates/vox-gui` changes.
**Requirements:** `AUTO-TOUR-02`, `AUTO-TOUR-03`, `AUTO-TOUR-04`, `AUTO-TOUR-05`
**Success Criteria:**
1. Computing the BLAKE3 GUI tree digest detects any `.vox`, `.tsx`, `.css`, or `contracts/gui/*.yaml` edit and triggers `frontpage-tour-capture.spec.ts` (`2880×1800` retina).
2. All frontpage tour slides capture cleanly in `arcane` and `slate` with `axeViolations === 0` and `outerOverflowPx === 0`, encode to `1280w`/`2560w` `.webp` + `axis_hero_tour.webp` (`<= 450 KiB`), and write `docs-astro/src/data/tour-manifest.v1.json`.

### Phase 631: Real Pass-1/Pass-2 CV Flywheel Capture Pair & `<VoxCvBeforeAfterLoupe />` Inline Astro Island
**Goal:** Show visitors on `voxlang.org` a real, interactive Before/After inline capture of Vox's CV Flywheel catching and repairing UI defects without horizontal image distortion.
**Depends on:** Phase 630
**Requirements:** `CV-INLINE-01`, `CV-INLINE-02`, `CV-INLINE-03`, `CV-INLINE-04`, `CV-INLINE-05`
**Success Criteria:**
1. `frontpage-tour-capture.spec.ts` exports real Pass-1 vs Pass-2 light/dark `1280w`/`2560w` WebP frames and `cv-before-after.v1.json` containing the genuine `<= 250`-token `cv_digest` JSON and metric deltas.
2. `<VoxCvBeforeAfterLoupe />` renders inline on `docs/src/index.mdx` and `how-to-axis-workbench.md` using `clip-path: inset(...)`, pointer/keyboard range scrubbing, Light/Dark sync, lazy loading, and `0` Axe violations.

### Phase 632: `docs-deploy.yml` GUI Path Triggers, CI Chromium Cache, Astro Build Guards & Cross-Repo Parity
**Goal:** Make `voxlang.org` update automatically on every `main` merge that touches `crates/vox-gui/**` or `contracts/gui/**`.
**Depends on:** Phases 630, 631
**Requirements:** `AUTO-TOUR-01`, `DEPLOY-VERIFY-01`, `DOCS-SYNC-02`, `DOCS-SYNC-03`
**Success Criteria:**
1. `.github/workflows/docs-deploy.yml` triggers on `crates/vox-gui/**` and `contracts/gui/**`, caches Playwright Chromium, and regenerates stale tour assets automatically before `pnpm --dir docs-astro build`.
2. `VoxCarousel.astro` and `VoxCvBeforeAfterLoupe.astro` fail `astro build` closed if any required `.webp` variant or manifest entry is missing, and `cross-repo-parity` tracks the manifest cleanly.

### Phase 633: Full Documentation, Tutorial & Guide Sync (`v11.0` + `v11.1`) & Doctest Verification
**Goal:** Ensure every tutorial, how-to guide, reference page, and frontpage section matches the shipped `v11.0` + `v11.1` codebase with zero doctest or link drift.
**Depends on:** Phase 631
**Requirements:** `DOCS-SYNC-01`, `DOCS-SYNC-04`
**Success Criteria:**
1. `vox-doc-pipeline --lint-only`, `scripts/docs/tutorial-verify.vox`, and `node --test docs-astro/tests/unit/*.test.mjs` pass with `0` errors.

### Phase 634: Doubt-Driven Mutation Tests, Load-Time Budget Audit & Live `https://voxlang.org` Post-Deploy Verification
**Goal:** Prove fail-closed CI guards, preserve `<350 ms` `10 Mbps` LCP & `CLS = 0`, and confirm live rendering on `https://voxlang.org` after push/merge.
**Depends on:** Phases 632, 633
**Requirements:** `DEPLOY-VERIFY-02`, `DEPLOY-VERIFY-03`, `DEPLOY-VERIFY-04`
**Success Criteria:**
1. `pnpm --dir docs-astro build` passes `starlight-links-validator` across all `930+` pages with `CLS === 0` and hero-only eager image transfer `<= 120 KiB`.
2. `docs-astro/tests/smoke.spec.ts` passes both locally and against live `https://voxlang.org` post-deploy, verifying HD tour frames, `tour-manifest` provenance badge, and interactive `<VoxCvBeforeAfterLoupe />` wipe scrubbing.
