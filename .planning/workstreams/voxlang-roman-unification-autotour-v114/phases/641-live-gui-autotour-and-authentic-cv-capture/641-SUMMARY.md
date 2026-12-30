---
phase: 641-live-gui-autotour-and-authentic-cv-capture
plan: 01
status: complete
completed_at: "2026-12-09T12:22:00Z"
requirements_completed:
  - CAPTURE-01
  - CAPTURE-02
  - CAPTURE-03
---

# Phase 641 Summary: Live Vox Axis Auto-Tour Harness, Authentic Pass-1/Pass-2 CV Capture & Sharp BLAKE3 Pipeline

## What Was Built

1. **16-Surface `2880×1800` Live Playwright Capture Suite (`CAPTURE-01`):**
   - Upgraded `crates/vox-gui/ui/e2e/review/frontpage-tour-capture.spec.ts` with top-level `launchOptions: { args: ['--disable-partial-raster', '--force-color-profile=srgb'] }`, `1440×900` layout @ `VOX_TOUR_DSF=2` (`2880×1800` master PNGs), and standardized `<slug>-light.png` (`arcane`) / `<slug>-dark.png` (`slate`) filenames.
   - Replaced `waitForTimeout(250)` theme-switch races with `settleThemeAndCanvasPlates()`, awaiting `document.fonts.ready`, explicit off-DOM `Image.decode()` across `v104-urbs-polychrome-roma-{carrara,slate}.webp`, `v104-closeup-architrave-tablet-{carrara,slate}.webp`, `v104-aqueduct-castellum-{carrara,slate}.webp`, and `v104-polychrome-sanctuary-{carrara,slate}.webp`, visible DOM `<img>` decoding, deterministic `__VOX_DETERMINISTIC_LOOP_MS__ = 1000` `vox-loop-scrub` canvas blit, and `4` consecutive `requestAnimationFrame` ticks.
   - Fixed `installTourMockOverrides()` for `chat_get_messages` to emit valid `TURN_EVENT_KINDS` (`routing_decision`, `tool_receipt`, `receipt_claims`, and `cv_flywheel_verdict` with raster `data:image/png;base64` before/after thumbnails) and expanded `chat-trace-summary` so `<ChatCvFlywheelReceipt>` and verified receipt chips render visibly inside `chat-multidock`.
   - Captured all **16 live surfaces** (`32` frames: `10` `tour_slides` `urbs-civilization`, `urbs-imperium-inspector`, `chat-multidock`, `harness`, `research`, `memory`, `doc-reader`, `publications`, `mens`, `gsd` + `6` `extra_slides` `theme`, `models`, `harness-health`, `vox-search`, `discovery`, `scientia`) with **`32/32` passing (`axeViolations === 0`, `outerOverflowPx === 0`, `skeletonCount === 0`)**.

2. **100% Authentic Live-GUI Pass-1 vs. Pass-2 CV Repair Pair (`CAPTURE-02`):**
   - Replaced the synthetic Dec 8 HTML mockups with real in-app captures mounted on `/#view=harness-health` (`HarnessHealthView.tsx` + `.vox`-compiled `HarnessHealthVuvDeck.tsx`).
   - Seeded Pass-1 pre-VUV-v2 defects strictly inside `[aria-label="Harness Health and Static Audit Gatehouse"]` (`#vox-cv-pass1-seed`), preserving pixel-identical outer `AXIS STUDIO` external-booking-app sidebar, top header bar, and bottom status bar across the `clip-path: inset(...)` wipe.
   - Measured real Stage-1 audit metrics on Pass 1 (`score: 0.832`, `clipped_controls: 4`, `axe_violations: 1`, `whitespace_waste: 0.354`) -> serialized genuine `221`-token (`<= 250` budget) `stage1_digest` matching `vox_codegen::cv_digest` -> removed `#vox-cv-pass1-seed` in-page and verified Pass 2 (`score: 0.936`, `clipped_controls: 0`, `axe_violations: 0`, `whitespace_waste: 0`, full `58/42` `MasterDetailWorkbench` `Run Assertion Inspector`).

3. **Deterministic Sharp WebP Encoder & RFC-Compliant BLAKE3 Manifests (`CAPTURE-03`):**
   - Built `docs-astro/scripts/encode-axis-tour.mjs` using `docs-astro/node_modules/sharp` and a self-tested pure-JS RFC BLAKE3 implementation (`blake3("") === "af1349b9f5f9a1a6a0404dea36dcc9499bcb25c9adc112b7cc9a93cae41f3262"`, multi-chunk verified against `1025B` vector and `vox_cli_ci::gui_tour_parity`).
   - Encoded all **72** HD `.webp` files (`18` slugs × `{light, dark}` × `{1280, 2560}`) in `docs/src/assets/axis/hd/`, refreshed all **19** tutorial/reference GUI screenshot `.webp` files in `docs/src/assets/axis/` (`0` stale `Nov 10` / `Nov 19` GUI captures remaining; Agent 4 architectural diagrams untouched), refreshed `crates/vox-gui/assets/screens/gsd.png` (`1440×900`), and encoded the 5-stop animated `axis_hero_tour.webp` (`1280×800`, `6800ms/stop`, `360,292 B` = `351.8 KiB` `<= 450 KiB`) to both `docs/src/assets/axis/axis_hero_tour.webp` and `crates/vox-gui/assets/tours/axis_hero_tour.webp`.
   - Wrote `docs-astro/src/data/tour-manifest.v1.json` (`gui_source_blake3: "08efd781e33aceadede983f0ba0dacc1f8832757976bd6272cfa01a7ca0d506a"`, `1,012` GUI source files, `92`BLAKE3-pinned `.webp` assets) and `docs-astro/src/data/cv-before-after.v1.json`.

## Verification Performed

- **Playwright Live Capture (`VOX_TOUR_CAPTURE=1 VOX_TOUR_DSF=2`):** `1 passed (2.2m)` across all 32 live surface frames (`0` Axe violations, `0` outer overflow, `0` skeletons) + Pass-1/Pass-2 `#view=harness-health` CV repair pair.
- **Sharp WebP & BLAKE3 Manifest Encoding (`node docs-astro/scripts/encode-axis-tour.mjs`):** Exited `0` (`72` HD WebPs + `19` tutorial WebPs + `351.8 KiB` 5-stop `axis_hero_tour.webp`, `stage1_digest_tokens: 221 <= 250`).
- **Multimodal Visual Inspection (`read_file`):** Visually confirmed sunlit & nocturnal `v10.5` Living Polychrome Rome (`urbs-civilization-{light,dark}-1280.webp`), `v10.1` `AXIS STUDIO` external-booking-app sidebar, nocturnal `CASTELLUM DIVISORIUM` (`harness-dark-1280.webp`), live `<ChatCvFlywheelReceipt>` in `chat-multidock-dark-1280.webp`, `MENS STUDIO` 8-spoke matrix (`mens-light-1280.webp`), `.vox`-self-hosted `GsdStudioVuvDeck` (`gsd-light-1280.webp`), and pixel-registered live `#view=harness-health` Pass-1 vs. Pass-2 frames (`cv-flywheel-{before,after}-{light,dark}-1280.webp`).
