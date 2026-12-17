# Requirements: Milestone v10.5 (`axis-living-polychrome-rome-v105`)

## Category 1: Unified Theme Polarity & v10.4 Defect Closure (`POLARITY`)
- [x] **POLARITY-01**: `tokens/semantic.json` (`arcane`) and `tokens/semantic.travertine.json` (`glacier`/`travertine`) define light-Carrara/travertine `color.nav.*` tokens while `semantic.slate.json` (`slate`/`void`) and `semantic.contrast.json` (`high-contrast`) keep dark `color.nav.*` tokens, passing WCAG AA contrast in `contrast.test.ts`.
- [x] **POLARITY-02**: `Sidebar.tsx`, `SidebarAccountMenu.tsx`, `SessionSidebarSection.tsx`, `BackendStatusPill.tsx`, and shell chrome show `sidebarMainPolarityMismatch === 0` across all 4 theme tokens and 5 theme names (`arcane`, `travertine`, `void`, `slate`, `high-contrast`).
- [x] **POLARITY-03**: Remaining 5 Pass-2 `v10.4` defects are eliminated: `ContextWindowMeter.tsx` AA contrast, `ChatExecutionRail.tsx` `960×640` tab clipping, `Mens` `960×640` row/button clipping, and `RomanCrestPlate.tsx` `onError` clean fallback (`hardDefectCaptureCount === 0` across all 33 surfaces).

## Category 2: Multi-Frame Temporal & Counterfactual CV (`TEMPORAL-CV`)
- [x] **TEMPORAL-CV-01**: `temporalCvMetrics.ts` computes `loopClosurePsnrDb`, per-ROI motion MAD (`water`, `sky`, `streets`, `kiln`), `outOfMaskWaterFlowRatio`, `sidebarMainPolarityMismatch`, and `loadScalingRatio` deterministically from lossless frame captures.
- [x] **TEMPORAL-CV-02**: `v105-living-rome-temporal-flywheel.spec.ts` verifies `loopClosurePsnrDb >= 42 dB` between `t = 0` and `t = 8000` on `Gamify` and `Harness` (`arcane` and `void`).
- [x] **TEMPORAL-CV-03**: `outOfMaskWaterFlowRatio <= 0.003` proves zero hydraulic streaks/particles leak outside perspective aqueduct, fountain, harbor, and sluice channel clip masks.
- [x] **TEMPORAL-CV-04**: Counterfactual load injection proves `activityScore(highLoad) >= 1.8 * activityScore(idle)` on both `Gamify` and `Harness`.
- [x] **TEMPORAL-CV-05**: Diagnostic contact sheets (`t = 0, 2000, 4000, 8000` + `idle` vs `highLoad`) are visually inspected via `read_file` across iterative flywheel passes.

## Category 3: Deterministic Periodic Loop (`LOOP`)
- [x] **LOOP-01**: `periodicLoopClock.ts` provides `LIVING_ROME_LOOP_PERIOD_MS = 8000`, `resolvePeriodicPhase`, integer harmonics (`harmonicSin`, `harmonicCos`), `periodicProgress`, and `pingPong01` obeying `globalThis.__VOX_DETERMINISTIC_LOOP_MS__`.
- [x] **LOOP-02**: All ambient and telemetry-driven canvas animations in `LudusSandbox`, `diegeticEnvironment.ts`, `PhotorealisticCanvasFx.ts`, `HarnessRiverPanel.tsx`, and `riverCanvasRenderer.ts` evaluate identically at `t = 0` and `t = 8000`.
- [x] **LOOP-03**: Sky flocks (`renderPeriodicSkyCrows`) trace smooth closed periodic loops (`pos(0) === pos(8000)`) with natural wingbeat motion clear of rooftops.

## Category 4: Perspective-Clipped Hydraulics (`WATER-MASK`)
- [x] **WATER-MASK-01**: `urbsSceneRig.v1.ts` defines `[u, v]` perspective clip polygons for `aqueductTrough`, `fountainBasin`, and `portusHarborWater`, plus `evenodd` foreground occlusion polygons for roofs and aqueduct piers.
- [x] **WATER-MASK-02**: `LudusSandbox.tsx` eliminates the duplicate `<img object-cover>` plate overlay so the canvas base plate and `[u, v]` clip masks lock 1:1 with zero parallax split or floating green DOM pin stickers.
- [x] **WATER-MASK-03**: `castellumSceneRig.v1.ts` defines separate calibrated `[u, v]` sluice polygons (`cursusI`, `cursusII`, `cursusIII`, `lowerTrough`, `brazierTorches`) for `carrara` and `slate` plates.
- [x] **WATER-MASK-04**: `HarnessRiverPanel.tsx` removes unmasked `<DiegeticFxStage>` beams and floating white canvas sticker boxes, rendering water strictly inside sluice clip masks driven by `tok/s` and gate state.

## Category 5: Telemetry-Proportional Crowds & Functional Monuments (`CROWD-SCALE` / `MONUMENT-FN`)
- [x] **CROWD-SCALE-01**: `computeUrbsTelemetryProfile` derives normalized `[0, 1]` subsystem loads from real `agentTasks`, `buildings`, `harness`, and `treasuryUsd` telemetry.
- [x] **CROWD-SCALE-02**: Depth-sorted Roman pedestrians walk exclusively along calibrated street splines (`viaTemplum`, `gradusAcropolis`, `forumNymphaeum`, `plateaBibliotheca`, `viaAmphitheatrum`, `ripaPortus`) occluded by `URBS_FOREGROUND_OCCLUSION_POLYGONS`.
- [x] **MONUMENT-FN-01..06**: Acropolis crane/braziers (`compiler`), Forum dispatch couriers (`orchestrator`), Celsus Library lamps (`scientia`), MENS kiln fire & smoke plumes (`mens`), Colosseum velarium pennants & torches (`castrum`), and Portus ship mast pennants/quay ripples/dockworkers (`portus`) visibly animate their real roles in proportion to load.

## Category 6: Docked Live-Scene Parity (`DOCK-LIVE`)
- [x] **DOCK-LIVE-01**: Living looping scenes render reliably inside docked Chat panels (`<300px–900px` dock widths) with `<16ms` mean frame time.
- [x] **DOCK-LIVE-02**: Multi-resolution sweeps (`1920×1080`, `1440×900`, `1280×800`, `960×640`) pass with `0` overflow and `0` clipping.

## Traceability

| Requirement | Phase | Status |
|---|---|---|
| POLARITY-01..03 | 620 | Complete |
| TEMPORAL-CV-01..05 | 621, 627 | Complete |
| LOOP-01..03, WATER-MASK-01, WATER-MASK-03 | 622 | Complete |
| WATER-MASK-02, WATER-MASK-04 | 623 | Complete |
| CROWD-SCALE-01..02 | 624 | Complete |
| MONUMENT-FN-01..06 | 625 | Complete |
| DOCK-LIVE-01..02 | 626 | Complete |
