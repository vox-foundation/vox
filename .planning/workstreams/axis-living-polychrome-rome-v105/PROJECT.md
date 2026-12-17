# Milestone v10.5: Living Polychrome Rome, Seamless Loop, Telemetry-Proportional Activity & Unified Theme Polarity

**Workstream:** `axis-living-polychrome-rome-v105`
**Phases:** `620–627`
**Target:** `crates/vox-gui/ui` + `docs/src/architecture/`

## What This Is

Milestone `v10.5` upgrades **Vox Axis** (`vox-gui`) from static pre-rendered Polychrome Rome plates and theme-mismatched sidebar chrome to a **living, seamless looping, telemetry-proportional Roman ecosystem**:
1. **100% Unified Shell Luminance Polarity (`Sidebar.tsx` + Style Dictionary):** Eliminates dark-sidebar-in-light-mode (`arcane`/`travertine`/`glacier`) and light-sidebar-in-dark-mode (`void`/`slate`/`high-contrast`) mismatches via theme-adaptive `color.nav.*` tokens and a hard CV polarity gate (`sidebarMainPolarityMismatch === 0`). Also closes the remaining 5 Pass-2 `v10.4` contrast/clipping/crest-fallback defects (`0` hard defects across all 33 surfaces).
2. **Seamless First==Last Frame Periodic Loop (`frame[0] === frame[T]`):** Drives all hydraulic, crowd, smoke, torch, pennant, and sky-crow animations from an integer-harmonic periodic loop clock (`LIVING_ROME_LOOP_PERIOD_MS = 8000`) anchored over photorealistic `.webp` scenes (`PSNR(frame_0, frame_T) >= 42 dB`).
3. **Perspective-Clipped Hydraulics (`outOfMaskWaterFlowRatio === 0`):** Replaces unmasked isometric particle rays and flat horizontal ribbons with calibrated `[u, v]` `ctx.clip()` polygon masks on `URBS ROMA` (aqueduct trough, fountain basin, Portus harbor) and `Castellum Divisorium` (Cursus I–III sluice channels + foreground reservoir).
4. **Functional & Telemetry-Proportional Crowds & Monuments:** Depth-sorted, occlusion-masked Roman pedestrians (senators, couriers, artisans, scholars, legionaries), closed-loop wheeling sky crows, and monument-specific mechanisms (Acropolis compiler crane/braziers, MENS kiln fire & smoke, Celsus Library niche lamps, Colosseum velarium pennants, Portus harbor ripples/dockworkers) whose density and velocity scale monotonically with live Vox telemetry (`activity(highLoad) >= 1.8 * activity(idle)`).

## Locked Architectural Decisions

- **Pixel-Locked Single Canvas Plate:** On `Gamify` (`LudusSandbox.tsx`) and `Harness` (`HarnessRiverPanel.tsx`), render the scene plate inside the canvas coordinate system (`computeSafePanoramaRect`) so perspective water masks, street splines, and foreground building occlusion masks stay 100.0% aligned at every viewport and zoom level.
- **Literal `#RRGGBB` Theme-Adaptive `color.nav` Tokens:** Keep `tokens/semantic.json` and `tokens/semantic.travertine.json` light-Carrara/travertine and `tokens/semantic.slate.json` / `tokens/semantic.contrast.json` dark-slate/obsidian with literal hex strings for direct WCAG AA contrast testing (`contrast.test.ts`).
- **Deterministic Loop Injection Hook:** Support `globalThis.__VOX_DETERMINISTIC_LOOP_MS__` and `globalThis.__VOX_URBS_TELEMETRY_OVERRIDE__` so Playwright temporal CV can audit loop seam PSNR, out-of-mask water leakage, and counterfactual `idle` vs `highLoad` scaling deterministically.
