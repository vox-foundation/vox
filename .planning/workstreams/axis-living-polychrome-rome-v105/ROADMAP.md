# Roadmap: Milestone v10.5 (`axis-living-polychrome-rome-v105`)

**Goal:** Eliminate the dark/light sidebar polarity mismatch across all Axis themes, close all remaining Pass-2 `v10.4` contrast/960px defects, replace static plates and leaking particle rays with a seamless `firstFrame === lastFrame` looping 2.5D Living Polychrome Rome engine (`URBS ROMA` & `Castellum Divisorium`), rig perspective-clipped hydraulics + occlusion-masked crowds + closed-loop sky crows + functional monument activity that scales monotonically with live Vox telemetry, and verify every claim with multi-frame temporal + counterfactual CV flywheel convergence.

## Phases

- [x] **Phase 620: Unified Sidebar Theme Polarity & Remaining `v10.4` Defect Closure** (`POLARITY-01..03`) — Align `color.nav.*` tokens with each theme's luminance polarity, update `sidebar-external-booking-app.spec.ts`, and eliminate the 5 Pass-2 `Chat`/`Mens` contrast and `960×640` clipping defects plus `RomanCrestPlate` error fallback.
- [x] **Phase 621: Multi-Frame Temporal & Counterfactual CV Flywheel Harness** (`TEMPORAL-CV-01..05`) — Build `temporalCvMetrics.ts` and `v105-living-rome-temporal-flywheel.spec.ts` to measure `loopClosurePsnrDb`, `outOfMaskWaterFlowRatio`, ROI motion, `sidebarMainPolarityMismatch`, `highLoad / idle` scaling, and stitched diagnostic contact sheets.
- [x] **Phase 622: Periodic Loop Clock & Perspective UV Scene Rigs** (`LOOP-01..03`, `WATER-MASK-01`, `WATER-MASK-03`) — Ship `periodicLoopClock.ts` (`T = 8000ms`), `urbsSceneRig.v1.ts` (calibrated `URBS` water channels, foreground building occluders, street splines, sky crow tracks), and `castellumSceneRig.v1.ts` (`carrara` & `slate` sluice polygons).
- [x] **Phase 623: Perspective-Clipped Hydraulics & Single-Canvas Lock** (`WATER-MASK-02`, `WATER-MASK-04`) — Lock `LudusSandbox` and `HarnessRiverPanel` plates 1:1 inside canvas rendering, remove floating green pin DOM overlays and canvas sticker boxes, and clip all hydraulic shaders strictly inside registered stone channels (`outOfMaskWaterFlowRatio <= 0.003`).
- [x] **Phase 624: Occlusion-Masked Street Crowds & Closed-Loop Sky Crows** (`CROWD-SCALE-01..02`, `LOOP-03`) — Render depth-sorted Roman pedestrians along calibrated street splines behind foreground roof/pier occluders plus closed-loop sky crow flocks whose counts and speed scale with live district telemetry.
- [x] **Phase 625: Monument-Specific Functional Activity Rigging** (`MONUMENT-FN-01..06`) — Animate Acropolis compiler crane/braziers, MENS kiln fire & smoke, Forum dispatch couriers, Celsus Library lamps, Colosseum velarium pennants/torches, and Portus quay ripples/mast pennants proportionally to real district loads.
- [x] **Phase 626: Docked Chat Live-Scene Parity & `<16ms` Multi-Resolution Hardening** (`DOCK-LIVE-01..02`) — Verify docked living `Gamify` & `Harness` inside Chat at `1920×1080`, `1440×900`, `1280×800`, and `960×640` with `<16ms` frame times and zero layout clipping.
- [x] **Phase 627: Multi-Pass Critical CV Flywheel Convergence & All-33-Surfaces Verification** (`TEMPORAL-CV-05`) — Inspect contact sheets via `read_file`, fine-tune UV vertices across flywheel passes, and verify `hardDefectCaptureCount === 0` across all 96 `v10.4` + `v10.5` captures.

## Dependencies

```
620 (Polarity + 5 fixes) ──> 622 (Loop Clock + Rigs) ──> 623 (Clipped Water) ──┐
                                                                                 ├──> 625 (Monument Fx) ──> 626 (Docked/Perf) ──> 627 (Critical CV Convergence)
621 (Temporal CV Harness) ─────────────────────────────> 624 (Crowds + Crows) ──┘
```
