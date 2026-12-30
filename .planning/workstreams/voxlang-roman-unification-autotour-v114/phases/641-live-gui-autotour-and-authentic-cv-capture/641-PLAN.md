---
phase: 641-live-gui-autotour-and-authentic-cv-capture
plan: 01
type: execute
wave: 1
depends_on:
  - 640-mainline-convergence-and-doc-gates
files_modified:
  - crates/vox-gui/ui/e2e/review/frontpage-tour-capture.spec.ts
  - docs-astro/scripts/encode-axis-tour.mjs
  - docs-astro/src/data/tour-manifest.v1.json
  - docs-astro/src/data/cv-before-after.v1.json
  - docs/src/assets/axis/hd/*.webp
  - docs/src/assets/axis/*.webp
  - crates/vox-gui/assets/tours/axis_hero_tour.webp
  - crates/vox-gui/assets/screens/gsd.png
autonomous: true
requirements:
  - CAPTURE-01
  - CAPTURE-02
  - CAPTURE-03
---

# Phase 641 Plan: Live Vox Axis Playwright Capture, Authentic Pass-1/Pass-2 CV Repair Pair & Sharp BLAKE3 Encoder

## Objective

Eliminate all stale `Nov 19` screenshots and synthetic HTML CV mockups by capturing all 16 live Vox Axis surfaces (`10` primary `tour_slides` + `6` `extra_slides`) and an authentic `#view=harness-health` Pass-1 vs. Pass-2 Stage-1 CV repair pair directly from the running `crates/vox-gui/ui` React + VUV v2 application via Playwright Chromium at `1440×900` (`DSF=2` -> `2880×1800`, `--disable-partial-raster`, `--force-color-profile=srgb`), then downscaling via Sharp (`1280w`, `2560w`, and 5-stop animated `axis_hero_tour.webp` `<= 450 KiB`) with RFC-compliant BLAKE3 provenance matching `vox_crypto::secure_hash`.

## Capture & Provenance Contracts

| Artifact | Contract & Invariants |
| :--- | :--- |
| `crates/vox-gui/ui/e2e/review/frontpage-tour-capture.spec.ts` | `1440×900` @ `VOX_TOUR_DSF=2` (`2880×1800` master PNGs); `--disable-partial-raster` + `--force-color-profile=srgb`; standardized `<slug>-light.png` (`arcane`) and `<slug>-dark.png` (`slate`) filenames; deterministic `settleThemeAndCanvasPlates` barrier awaiting `document.fonts.ready`, Romanesque off-DOM `Image.decode()`, DOM `<img>` decode, `vox-loop-scrub` at `t=1000ms`, and `4` `requestAnimationFrame` ticks; valid `TURN_EVENT_KINDS` (`routing_decision`, `tool_receipt`, `receipt_claims`, `cv_flywheel_verdict`) rendering live `<ChatCvFlywheelReceipt>` inside `chat-multidock`; `32/32` surface frames gated on `axeViolations === 0`, `outerOverflowPx === 0`, and `skeletonCount === 0`. |
| Authentic Live-GUI Pass-1 / Pass-2 CV Pair (`#view=harness-health`) | Mounted once on live `#view=harness-health`; Pass 1 injects `<style id="vox-cv-pass1-seed">` scoped strictly inside `[aria-label="Harness Health and Static Audit Gatehouse"]` (keeping outer external-booking-app sidebar, top header bar, and bottom status bar pixel-identical), audits real `AxeBuilder` + `auditDomQualityInPage` defects (`clippedInteractiveCount > 0`, `axeViolations > 0`, `whitespaceWasteRatio > 0.30`), serializes compact `<= 250`-token `stage1_digest` (`cv_digest.rs` parity), removes `#vox-cv-pass1-seed` in-page, re-audits Pass 2 (`0` clips, `0` Axe violations, `58/42` Bento inspector), and writes `cv-before-after-measured.json`. |
| `docs-astro/scripts/encode-axis-tour.mjs` | Pure-JS RFC-compliant `blake3Hex` (self-tested against official BLAKE3 `0B`/`1B`/`1024B`/`1025B` vectors and bit-for-bit identical to `vox_crypto::secure_hash` + `gui_tour_parity.rs` Merkle format); encodes `72` HD `.webp` files (`18` slugs × `{light, dark}` × `{1280, 2560}`), refreshes `19` tutorial `.webp` screenshots in `docs/src/assets/axis/` + `crates/vox-gui/assets/screens/gsd.png`, encodes 5-stop animated `axis_hero_tour.webp` (`1280×800`, `6800ms/stop`, `<= 450 KiB`) to both `docs/src/assets/axis/` and `crates/vox-gui/assets/tours/`, and writes `tour-manifest.v1.json` + `cv-before-after.v1.json`. |

## Tasks

1. **Task 1 — Upgrade `frontpage-tour-capture.spec.ts` for 16 Live Surfaces & Valid `TURN_EVENT_KINDS` (`CAPTURE-01`):**
   - Configure top-level `test.use` with `1440×900`, `deviceScaleFactor: VOX_TOUR_DSF` (`2`), `--disable-partial-raster`, and `--force-color-profile=srgb`.
   - Implement `settleThemeAndCanvasPlates` to decode `-carrara.webp` / `-slate.webp` canvas plates and freeze `__VOX_DETERMINISTIC_LOOP_MS__ = 1000` before capturing.
   - Replace stale `chat_get_messages` event kinds with valid `TURN_EVENT_KINDS` (`routing_decision`, `tool_receipt`, `receipt_claims`, `cv_flywheel_verdict` with raster `data:image/png;base64` thumbnails) and expand `chat-trace-summary` so `<ChatCvFlywheelReceipt>` renders live in `chat-multidock`.
   - Capture all 10 `tour_slides` (`urbs-civilization`, `urbs-imperium-inspector`, `chat-multidock`, `harness`, `research`, `memory`, `doc-reader`, `publications`, `mens`, `gsd`) and 6 `extra_slides` (`theme`, `models`, `harness-health`, `vox-search`, `discovery`, `scientia`) in `arcane` (`light`) and `slate` (`dark`).
2. **Task 2 — Authentic In-App Pass-1 vs. Pass-2 `#view=harness-health` CV Capture (`CAPTURE-02`):**
   - Injectworkspace-scoped `#vox-cv-pass1-seed` on live `#view=harness-health`, measure real Stage-1 DOM/Axe/RGBA defects, emit `<= 250`-token `stage1_digest`, remove `#vox-cv-pass1-seed` in-page, verify Pass-2 `0` Axe / `0` clip convergence, and capture pixel-registered `cv-flywheel-{before,after}-{light,dark}.png`.
3. **Task 3 — Sharp `1280w`/`2560w` + Animated WebP Encoder & BLAKE3 Manifests (`CAPTURE-03`):**
   - Build `docs-astro/scripts/encode-axis-tour.mjs` using `docs-astro/node_modules/sharp` and pure-JS BLAKE3 matching `vox_cli_ci::gui_tour_parity::compute_gui_source_merkle_blake3`.
   - Run the full headless Chromium `2880×1800` capture + Sharp encode, inspect Light/Dark WebP frames visually, and verify `vox ci gui-tour-parity` equivalence.
