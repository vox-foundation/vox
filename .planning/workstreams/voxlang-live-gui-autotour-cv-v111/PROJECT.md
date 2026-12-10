# Workstream Project: `voxlang-live-gui-autotour-cv-v111` (Milestone `v11.1`)

## Vision & Core Value
Keep `voxlang.org` continuously synchronized with the latest live VoxAxis desktop GUI (`crates/vox-gui` + `crates/vox-gui/vox_src`) so every merged GUI change automatically refreshes dual-theme `2880×1800` (`1280w`/`2560w`) tour captures, animated `axis_hero_tour.webp` reels, signed `tour-manifest.v1.json` provenance metadata, and an inline interactive **CV Flywheel Before/After `clip-path` wipe capture** on `voxlang.org` — verified live on `https://voxlang.org` post-deploy with zero Axe, overflow, or load-time (`10 Mbps` WAN `LCP <= 350 ms`, `CLS = 0`) regressions.

## Architectural SSOT
- [`docs/src/architecture/voxlang-dynamic-gui-autotour-cv-pipeline-2026.md`](../../../docs/src/architecture/voxlang-dynamic-gui-autotour-cv-pipeline-2026.md)
- [`docs/src/architecture/chat-auto-cv-flywheel-routing-ssot-2026.md`](../../../docs/src/architecture/chat-auto-cv-flywheel-routing-ssot-2026.md)
- [`docs/src/architecture/vuv-v2-compile-time-gui-guarantees-ssot-2026.md`](../../../docs/src/architecture/vuv-v2-compile-time-gui-guarantees-ssot-2026.md)

## Target Capabilities
1. **BLAKE3 Source-Fingerprinted GUI Auto-Tour Pipeline (`AUTO-TOUR`):** Trigger `docs-deploy.yml` whenever `crates/vox-gui/**` or `contracts/gui/**` changes; automatically run Playwright `frontpage-tour-capture.spec.ts` (`1440×900 @ 2x` -> `2880×1800`) when the GUI source BLAKE3 digest moves, emitting `1280w`/`2560w` light & dark `.webp` slides, animated `axis_hero_tour.webp`, and `docs-astro/src/data/tour-manifest.v1.json`.
2. **Inline Interactive CV Flywheel Before/After Wipe Capture (`CV-INLINE`):** Capture deterministic Pass-1 (seeded defect) vs Pass-2 (CV-converged VUV v2) `2880×1800` light/dark pairs alongside the real `<= 250`-token Stage 1 JSON repair digest (`cv_digest.rs`), and render `<VoxCvBeforeAfterLoupe />` inline on `voxlang.org` (`docs/src/index.mdx` & `how-to-axis-workbench.md`) with `clip-path: inset(...)` alignment (zero horizontal image squishing), pointer/keyboard scrubbing, and Light/Dark sync.
3. **Documentation, Tutorials & Cross-Repo Sync (`DOCS-SYNC`):** Keep `vox` and `voxlang.org` mirror contracts (`tour-manifest.v1.json`, `docs/src/assets/axis/hd/`, `docs-astro/public/assets/axis/hd/`) byte-identical under `vox ci cross-repo-parity`, and verify all guides/tutorials under `vox-doc-pipeline --lint-only` and `tutorial-verify.vox`.
4. **CI/CD & Live `voxlang.org` Post-Deploy Verification (`DEPLOY-VERIFY`):** Enforce `tour-manifest` freshness in CI, preserve `v9.0` load-time budgets (`LCP <= 350 ms`, `CLS = 0`), and extend `docs-astro/tests/smoke.spec.ts` to verify live `https://voxlang.org` carousel images, manifest SHA/digest badge, and interactive Before/After CV wipe loupe operation.
