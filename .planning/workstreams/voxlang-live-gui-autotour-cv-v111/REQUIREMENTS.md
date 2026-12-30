# Milestone `v11.1` Requirements (`voxlang-live-gui-autotour-cv-v111`)

## v1 Requirements (`18` Total)

### 1. Dynamic GUI Auto-Tour Capture & WebP Synthesis (`AUTO-TOUR`)
- [ ] **AUTO-TOUR-01**: `.github/workflows/docs-deploy.yml` triggers on pushes to `main` touching `crates/vox-gui/ui/src/**`, `crates/vox-gui/vox_src/**`, `crates/vox-gui/ui/e2e/review/frontpage-tour-capture.spec.ts`, and `contracts/gui/**` in addition to `docs/**` and `docs-astro/**`.
- [ ] **AUTO-TOUR-02**: Deterministic GUI tree-hash tool computes a BLAKE3 fingerprint over `crates/vox-gui/vox_src/`, `crates/vox-gui/ui/src/`, and `contracts/gui/` and compares it against `docs-astro/src/data/tour-manifest.v1.json` so stale captures are detected and regenerated automatically during `build-docs`.
- [ ] **AUTO-TOUR-03**: `frontpage-tour-capture.spec.ts` captures all frontpage `<VoxGuiTourCarousel />` surfaces (including `v11.0` VUV v2 self-hosted decks, external-booking-app drag-snap sidebar, and `<ChatCvFlywheelReceipt>`) at `1440×900` (`deviceScaleFactor: 2` → `2880×1800`) across both `arcane` (light) and `slate` (dark) themes with `axeViolations === 0` and `outerOverflowPx === 0`.
- [ ] **AUTO-TOUR-04**: Automated Sharp/WebP encoder pipeline emits responsive `*-light-1280.webp`, `*-light-2560.webp`, `*-dark-1280.webp`, `*-dark-2560.webp` slides plus re-encoded animated `axis_hero_tour.webp` (`<= 450 KiB`) into `docs/src/assets/axis/` and `docs-astro/public/assets/axis/` from a single source run.
- [ ] **AUTO-TOUR-05**: `docs-astro/src/data/tour-manifest.v1.json` records per-slide BLAKE3 image digests, GUI source BLAKE3 fingerprint, git revision, capture dimensions, and `GuiDomAuditMetrics` / `vlmOverallScore` receipts, rendered as a verifiable provenance badge inside `<VoxCarousel />`.

### 2. Inline CV Flywheel Before/After Capture & Wipe Component (`CV-INLINE`)
- [ ] **CV-INLINE-01**: `frontpage-tour-capture.spec.ts` deterministically captures a real Pass-1 (seeded UI defect failing Stage 1 `audits.ts`) vs Pass-2 (CV-converged VUV v2 surface) `2880×1800` frame pair in both `light` and `dark` themes, exporting `cv-flywheel-before-{light,dark}-{1280,2560}.webp` and `cv-flywheel-after-{light,dark}-{1280,2560}.webp`.
- [ ] **CV-INLINE-02**: Capture pipeline serializes the real Pass-1 `<= 250`-token Stage 1 JSON repair digest (`cv_digest.rs`) and quantitative metric deltas (`minTextContrastRatio`, `whitespaceWasteRatio`, `outerOverflowPx`, `vlmOverallScore`) into `docs-astro/src/data/cv-before-after.v1.json` (zero hand-fabricated numbers).
- [ ] **CV-INLINE-03**: `docs-astro/src/components/VoxCvBeforeAfterLoupe.astro` renders an interactive Before/After wipe loupe using `clip-path: inset(0 calc(100% - var(--wipe-pct)) 0 0)` over aligned 100%-width `srcset` frames (zero horizontal image squishing), pointer drag + `<input type="range">` keyboard scrubbing (`ArrowLeft`/`ArrowRight`/`Home`/`End`), and Light/Dark toggle parity.
- [ ] **CV-INLINE-04**: `<VoxCvBeforeAfterLoupe />` displays the real Stage 1 `<250`-token repair digest (`$0` VLM spend) and Pass-1 → Pass-2 CV score badge (`FAILED -> CONVERGED >= 0.948`), embedded inline on `docs/src/index.mdx` and `docs/src/how-to/how-to-axis-workbench.md`.
- [ ] **CV-INLINE-05**: `<VoxCvBeforeAfterLoupe />` ships with lazy below-fold loading (`loading="lazy"`, `decoding="async"`), `not-content` Starlight margin isolation, WAI-ARIA slider labels, and zero Axe violations in both Starlight light and dark themes.

### 3. Documentation, Guides & Cross-Repo Mirror Parity (`DOCS-SYNC`)
- [ ] **DOCS-SYNC-01**: All `v11.0`/`v11.1` user guides, tutorials, and reference pages (`docs/src/index.mdx`, `README.md`, `how-to-axis-workbench.md`, `how-to-author-views.md`, `how-to-train-mens-macos-metal.md`, `vox-web-stack.md`, `tut-ui-integration.md`) reflect VUV v2, Svelte 5 + Tauri 2, `oMLX`, Clutch-Aware Chat CV Flywheel, and the live auto-tour pipeline, passing `vox-doc-pipeline --lint-only` (`0` errors).
- [ ] **DOCS-SYNC-02**: `VoxCarousel.astro` build-time asset guard validates both `guiTour` HD WebP variants AND `tour-manifest.v1.json` + `cv-before-after.v1.json` schema integrity during `astro build`.
- [ ] **DOCS-SYNC-03**: `vox ci cross-repo-parity` (and satellite sync helper) keeps `tour-manifest.v1.json`, `cv-before-after.v1.json`, and `assets/axis/hd/*.webp` synchronized with `vox-foundation/voxlang.org` when present.
- [ ] **DOCS-SYNC-04**: `scripts/docs/tutorial-verify.vox` and `docs-astro` unit suites (`node --test tests/unit/*.test.mjs`) pass `100%` with new manifest and before/after loupe unit tests.

### 4. CI/CD Hardening & Live `voxlang.org` Post-Deploy Verification (`DEPLOY-VERIFY`)
- [ ] **DEPLOY-VERIFY-01**: `docs-deploy.yml` caches Playwright Chromium binaries cleanly on Ubuntu runners and executes auto-tour regeneration within the `30`-minute `build-docs` budget when GUI paths change.
- [ ] **DEPLOY-VERIFY-02**: Local & CI Astro build (`pnpm --dir docs-astro build`) compiles all pages cleanly with `0` broken links (`starlight-links-validator`) and preserves `v9.0` frontpage performance budgets (`CLS === 0`, eager hero-only transfer `<= 120 KiB`).
- [ ] **DEPLOY-VERIFY-03**: `docs-astro/tests/smoke.spec.ts` verifies on `BASE_URL` (local preview and live `https://voxlang.org`) that `#vox-axis-workbench` loads valid HD WebP images (`naturalWidth > 0`), renders the `tour-manifest` provenance badge, and scrubs `<VoxCvBeforeAfterLoupe />` from `50%` to `20%`/`80%` updating `clip-path` with `0` console/page errors.
- [ ] **DEPLOY-VERIFY-04**: Doubt-driven negative tests prove that deleting an expected `.webp` variant, corrupting `tour-manifest.v1.json`, or introducing an Axe/overflow defect in `frontpage-tour-capture.spec.ts` fails the build gate closed.

---

## Out of Scope
| Feature | Reason |
|---|---|
| Running a live stateful Tauri Rust daemon on Cloudflare Pages edge workers | `voxlang.org` is static Astro/Starlight on Cloudflare Pages paired with stateless `eval.voxlang.org`; GUI tour frames are deterministically rendered from live `crates/vox-gui` source in Playwright CI. |
| Auto-playing heavy uncompressed MP4/GIF video on frontpage load | Violates `v9.0` `-94.5%` WAN load-time budget; responsive lazy-loaded WebP + `<= 450 KiB` animated WebP preserves `<350 ms` LCP. |

---

## Traceability (`18 / 18` Mapped)
| Requirement | Phase | Status |
|---|---|---|
| AUTO-TOUR-02, AUTO-TOUR-03, AUTO-TOUR-04, AUTO-TOUR-05 | Phase 630 | Pending |
| CV-INLINE-01, CV-INLINE-02, CV-INLINE-03, CV-INLINE-04, CV-INLINE-05 | Phase 631 | Pending |
| AUTO-TOUR-01, DEPLOY-VERIFY-01, DOCS-SYNC-02, DOCS-SYNC-03 | Phase 632 | Pending |
| DOCS-SYNC-01, DOCS-SYNC-04 | Phase 633 | Pending |
| DEPLOY-VERIFY-02, DEPLOY-VERIFY-03, DEPLOY-VERIFY-04 | Phase 634 | Pending |
