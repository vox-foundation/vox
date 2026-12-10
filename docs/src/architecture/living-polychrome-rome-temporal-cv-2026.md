---
title: "Living Polychrome Rome: Seamless Loop, Perspective Scene Rigs & Temporal CV Flywheel (2026)"
description: "Architecture specification for Vox Axis Milestone v10.5: unified sidebar luminance polarity, integer-harmonic seamless loop closure, perspective-masked hydraulics, telemetry-proportional crowds, and temporal CV verification."
category: "Architecture SSOTs"
status: "current"
topic: "desktop-app"
domain: "gui"
authorship: "llm-generated"
authorship_model: "Gemini 4 Carbon"
training_eligible: false
code_anchors:
  - "crates/vox-gui/ui/src/components/fx/periodicLoopClock.ts"
  - "crates/vox-gui/ui/src/components/gamify/urbs/urbsSceneRig.v1.ts"
  - "crates/vox-gui/ui/src/components/surfaces/Harness/castellumSceneRig.v1.ts"
  - "crates/vox-gui/ui/src/components/gamify/LudusSandbox.tsx"
  - "crates/vox-gui/ui/src/components/surfaces/Harness/HarnessRiverPanel.tsx"
  - "crates/vox-gui/ui/src/components/layout/Sidebar.tsx"
  - "crates/vox-gui/ui/e2e/review/temporalCvMetrics.ts"
---

# Living Polychrome Rome: Seamless Loop, Perspective Scene Rigs & Temporal CV Flywheel (2026)

<!-- kb:summary -->
This architecture document specifies Milestone `v10.5` (`Phases 620–627`) for Vox Axis (`vox-gui`), resolving four visual and structural failures found after Milestone `v10.4`: dark/light sidebar polarity mismatch, unmasked water beams crossing dry stone roofs, static backdrop plates lacking seamless `firstFrame === lastFrame` animation, and disconnected ambient indicators. It defines integer-harmonic periodic loop closure (`T = 8000ms`), perspective `[u, v]` water clip masks, foreground building occlusion masks, telemetry-proportional street crowds and sky crows, functional per-monument animations, and a multi-frame temporal + counterfactual CV verification harness.
<!-- /kb:summary -->

## 1. Root-Cause Diagnosis Post-v10.4

| Defect | Observed Root Cause | Milestone v10.5 Resolution |
| :--- | :--- | :--- |
| **Sidebar Dark/Light Mode Split** | `tokens/semantic.json` (`arcane`) and `tokens/semantic.travertine.json` (`glacier`/`travertine`) hardcoded dark `#1c2431` / `#211c16` values for `color.nav.bg`, clashing with sunlit marble `main` surfaces. | Align `color.nav.*` tokens with each theme's luminance polarity (`#F5EFE2` / `#F4EEE1` light; `#0b1120` / `#000000` dark) while keeping WCAG AA contrast `>= 4.5:1`. |
| **Water Flying Out From Nowhere** | `LudusSandbox` floated a separate `<img>` (`object-cover`) behind the canvas (`computeSafePanoramaRect`) and `HarnessRiverPanel` stacked unmasked `<DiegeticFxStage>` beams + canvas sticker boxes over dry masonry. | Lock plate rendering inside `renderRiverFrame` / `LudusSandbox` canvas transforms, remove sticker boxes, and clip all hydraulic effects strictly inside calibrated `[u, v]` water polygons (`ctx.clip()`). |
| **Static Plates & Non-Periodic Loops** | Arbitrary float frequency multipliers (`phaseSec * 3.1`) prevented loop closure at a fixed period, and sky flocks / portus ships lacked closed periodic paths. | Drive every visual channel from `periodicLoopClock.ts` (`T = 8000ms`) with integer harmonic frequencies `k ∈ ℤ`, guaranteeing bit-exact `frame[0] === frame[8000]`. |
| **Uniform Activity Regardless of Load** | Crowd counts and smoke intensities were fixed constants detached from live compiler, MENS, orchestrator, and CI metrics. | Compute normalized district load `[0, 1]` from live telemetry (`agentTasks`, `buildings`, `harness`, `tok/s`, `queueLen`) and scale pedestrian counts, forge smoke, crane/lamp activity, and water flow velocity monotonically. |

## 2. Temporal Loop & Scene-Rig Architecture

1. **Deterministic Periodic Clock (`periodicLoopClock.ts`):** Every displacement, shimmer, smoke particle, crow orbit, and pedestrian stride computes from `phase01 ∈ [0, 1)` over `LIVING_ROME_LOOP_PERIOD_MS = 8000`. Evaluating `phase01(0)` and `phase01(8000)` produces `0` identically.
2. **Perspective Clipping & Foreground Occlusion (`urbsSceneRig.v1.ts`, `castellumSceneRig.v1.ts`):**
   - Water channels (`aqueductTrough`, `fountainBasin`, `portusHarborWater`, and Carrara/Slate `cursusI..III` + `lowerTrough`) use strict convex/concave `[u, v]` clip regions.
   - Street crowds (`viaTemplum`, `gradusAcropolis`, `forumNymphaeum`, `plateaBibliotheca`, `viaAmphitheatrum`, `ripaPortus`) are depth-sorted (`y` painter's order) inside an `evenodd` clip path subtracting foreground roofs and stone piers (`URBS_FOREGROUND_OCCLUSION_POLYGONS`).
3. **Functional Monument Emitters (`computeUrbsTelemetryProfile`):**
   - **Acropolis (`vox-compiler`):** Treadwheel crane hoist & altar braziers scale with compile/diagnostic load.
   - **Foundry (`vox-ml-cli`):** Kiln fire glow, sparks, and rising smoke plumes scale with MENS GPU/training load.
   - **Forum & Celsus Library (`vox-orchestrator`, `vox-scientia`):** Crimson dispatch couriers and warm portico reading lamps scale with agent & knowledge load.
   - **Colosseum & Portus Harbor (`castrum`, `portus`):** Velarium pennants, arcade torches, quay wakes, and dockworkers scale with CI runners & task queue length.
   - **Sky Flocks:** Closed Lissajous/elliptical crow flocks orbit cleanly over the Roman horizon (`v ∈ [0.035, 0.130]`).

## 3. Temporal & Counterfactual CV Flywheel Results

Empirical results captured from [`v105-living-rome-temporal-flywheel.spec.ts`](../../../crates/vox-gui/ui/e2e/review/v105-living-rome-temporal-flywheel.spec.ts) and [`all-33-pages-cv-audit.spec.ts`](../../../crates/vox-gui/ui/e2e/review/all-33-pages-cv-audit.spec.ts) (`CV_STAGE=after`, `96` captures across all `33` `SURFACE_REGISTRY` views and `4` viewports):

| Metric | Before (Post-`v10.4` Pass 2) | After (`v10.5` Final) | Gate Target |
| :--- | :--- | :--- | :--- |
| `sidebarMainPolarityMismatch` (`arcane`, `travertine`, `void`, `slate`, `high-contrast`) | Mixed (`arcane`/`travertine` dark `#1c2431` / `#211c16` nav on light marble) | `0` across all `5` themes (`#F5EFE2` / `#F4EEE1` light; `#0b1120` / `#000000` dark) | `0` |
| `Gamify` loop closure PSNR (`t=0ms` vs `t=8000ms`) | Static/non-periodic | `99 dB` (`arcane` & `void`) | `>= 42 dB` |
| `Harness` loop closure PSNR (`t=0ms` vs `t=8000ms`) | Non-periodic | `99 dB` (`arcane` & `void`) | `>= 42 dB` |
| `Gamify` `outOfMaskWaterFlowRatio` | Unmasked overlay (`0.7308` prior to mask/hue calibration) | `0` (`arcane` & `void`) | `<= 0.02` |
| `Harness` `outOfMaskWaterFlowRatio` | Unmasked `<DiegeticFxStage>` beams across stone piers | `0` (`arcane` & `void`) | `<= 0.025` |
| `Gamify` scene motion MAD / sky crows MAD | Static background | `0.3433` / `0.4698` (`arcane`); `0.3723` / `0.2717` (`void`) | `> 0.25` / `> 0.05` |
| `Harness` scene motion MAD | `—` | `0.2024` (`arcane`); `0.4562` (`void`) | `> 0.15` |
| Counterfactual load scaling (`highLoad / idle`) | Fixed ambient constants | `1.963x` (`0.3785 / 0.1928`) | `>= 1.65x` |
| Render blit cost (`__VOX_URBS_LAST_BLIT_MS__`) | `—` | `0.4 ms` (`arcane` & `void`) | `< 16 ms` |
| `v104` 33-surface `hardDefectCaptureCount` (`96` captures) | `5` (`Chat` contrast, `Chat`/`Mens` `960x640` clip) | `0` (`0` clipped, `0` axe, `0` hovering boxes, `0` dials) | `0` |
| Mean header height / above-fold content / whitespace waste (`96` captures) | `—` | `44.1042 px` / `0.9168` / `0.215` (`vlmOverall=0.9343`) | `<= 56 px` |
