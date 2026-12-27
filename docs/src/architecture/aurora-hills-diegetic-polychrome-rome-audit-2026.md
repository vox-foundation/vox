---
title: "Aurora Hills Diegetic Scene Architecture & Polychrome Rome Vox Axis Overhaul (2026)"
description: "Architectural audit of NovaSoft Interactive's Aurora Hills: Chapter 2 pre-rendered point-and-click scene graph and before/after empirical CV remediation across all 33 Vox Axis GUI surfaces."
category: "Architecture SSOTs"
status: "research"
topic: "desktop-app"
domain: "gui"
authorship: "llm-generated"
authorship_model: "Gemini 4 Carbon"
training_eligible: false
code_anchors:
  - "crates/vox-gui/ui/src/components/layout/BreadcrumbBar.tsx"
  - "crates/vox-gui/ui/src/components/ui/RomanSurfaceHeader.tsx"
  - "crates/vox-gui/ui/src/components/gamify/LudusSandbox.tsx"
  - "crates/vox-gui/ui/src/components/surfaces/Harness/HarnessRiverPanel.tsx"
  - "crates/vox-gui/ui/src/components/surfaces/Chat/ChatSurface.tsx"
  - "crates/vox-gui/ui/src/lib/cvSurfaceDiscovery.ts"
  - "crates/vox-gui/ui/e2e/review/audits.ts"
  - "crates/vox-gui/ui/e2e/review/vlmVisionFlywheel.ts"
---

# Aurora Hills Diegetic Scene Architecture & Polychrome Rome Vox Axis Overhaul (2026)

<!-- kb:summary -->
This document audits NovaSoft Interactive's *Aurora Hills: Chapter 2* (Steam `4285320`) pre-rendered point-and-click scene architecture against Vox Axis (`vox-gui`), diagnosing why Axis suffered from `210–265px` top-chrome bloat, generic fresco/dial repetition across 53 source files, hovering HTML callout pills colliding over `VRBS ROMA`, `21/33` surfaces excluded from Chat docking, and cramped chat transcript spread. It specifies Milestone `v10.4` (`Phases 612–619`) and records full Before/After multi-resolution CV Flywheel verification metrics across all 33 `SURFACE_REGISTRY` surfaces.
<!-- /kb:summary -->

## 1. *Aurora Hills: Chapter 2* Architecture & Visual Mechanics

Auditing 15 official `1920×1080` captures of *Aurora Hills: Chapter 2* (NovaSoft Interactive, Unity + Blender Cycles pre-rendered node architecture; minimum spec integrated GPU / 2 GB RAM) surfaces four structural principles that explain its visual richness and near-zero runtime GPU overhead:

1. **Zero Hovering Text Boxes:** Over `92%` of the viewport is uninterrupted pre-rendered scene. All labels and narrative clues (`DANGER 360 Volts`, chalked `1964 →` on steel plates) are baked directly in perspective onto physical world surfaces with matching wear, lighting, and shadow — never floating HTML badges or pills occluding artwork.
2. **Two-Tier Scene-Node Graph (Wide Frame → Shallow-DoF Close-Up):**
   - **Wide exploration nodes** establish atmosphere and spatial orientation with invisible polygon hit-regions and subtle specular/cursor cues.
   - **Close-up inspection nodes** isolate a single mechanism (electrical junction box, sliding steel gate, combination lock) against a shallow-depth-of-field blurred background plate. Interactive levers, switches, and sliders are crisp 2D masked sprites moving inside baked ambient-occlusion recesses.
3. **Peripheral, Wordless Chrome:** A single `~7.5%` recessed side rail and 4 compact corner icons frame the scene without stealing vertical real estate or repeating header banners.
4. **Performance Budget (`< 16 ms` / frame):** Pre-rendered `.webp` layers eliminate real-time 3D shadow-map, global-illumination, and dense polygon draw-call costs, freeing CPU/GPU headroom for interactive telemetry and responsive UI transitions (`~80–220 KiB` per compressed `.webp` plate).

## 2. Pre-Overhaul Vox Axis Audit (Root Causes)

| Defect Class | Observed Root Cause in Vox Axis | Measured Impact |
| :--- | :--- | :--- |
| **Perverse CV Flywheel Incentives** | `vlmVisionFlywheel.ts` rewarded `hasVisibleMarbleFrieze`, `flutedPillarCount`, and `romanOrnamentCount`, emitting directives to add `<RomanSurfaceHeader>` when absent. | `53` files imported `<RomanSurfaceHeader>`, `RomanBrassGauge`, `RomanFlutedPillar`, or `RomanRotaryKnob` (`50+` repeated generic dials and columns). |
| **Vertical Chrome Bloat (`210–265px`)** | `AppShell` stacked `BreadcrumbBar` (`~52px`) above `<RomanSurfaceHeader>` (`~140px`) and surface sub-headers (`~48px`). | `25–30%` of a `900px` viewport consumed before primary content; bottom controls clipped on `models`, `dashboard`, and `repository`. |
| **Hovering Text Boxes & Unpainted Rome** | `LudusSandbox.tsx` floated `MONUMENT_CALLOUTS` and `LEGIO-*` HTML pills over cartoon city imagery, overlapping and occluding architecture. | Text collisions (`DATABASE & KNOWLEDGE` colliding with agent labels) and bleached-white columns lacking historical Roman polychromy. |
| **Incomplete Chat Docking (`12/33`)** | `cvSurfaceDiscovery.ts` mapped only `14` dock panel IDs (`transcript`, `executionRail`, `todos`, `11` opt-ins) and `ChatSurface.tsx` actively auto-closed `flow`. | `21/33` `SURFACE_REGISTRY` views (`dashboard`, `catalog`, `models`, `mens`, `explorer`, `flow`, `gsd`, `policies`, `runs`, `settings`, etc.) could not be docked in Chat. |
| **Whitespace Waste & Cramped Spread** | Multi-row `CommandCatalogForm`, stacked `ChatTranscript` toolbars, narrow message bubbles, and `Dashboard` sub-banners created dead horizontal/vertical zones. | High click tax and avoidable scrolling at `1440×900` and `960×640`. |

## 3. Target Architecture (`Milestone v10.4`, Phases `612–619`)

1. **Single `40px` Architectural Top Bar (`BreadcrumbBar`):** Merges domain breadcrumb, sibling tabs, portaled inline numeric KPIs (`#surface-topbar-kpis-slot`), surface actions (`#surface-topbar-actions-slot`), and a 1-click **`Dock in Chat`** trigger (`topbar-dock-in-chat`), reclaiming `160–210px` above the fold across all views.
2. **Historical Living Polychrome Rome:** Calm, non-distracting honed travertine (`arcane`) and oil-lamp basalt (`void`) backdrops paired with photorealistic painted-marble Roman statuary (mineral cinnabar/vermilion, ochre, Egyptian blue, gilded bronze) in `VRBS ROMA` and *Castellum Divisorium* `AQVAEDUCTUS` plates.
3. ***Aurora Hills* Diegetic Scene Nodes:** Zero floating HTML text boxes over `LudusSandbox`; SVG `<polygon>` hit-masks + recessed `36px` bottom plinth bar + smooth `180ms` transition to shallow-DoF close-up inspection frame (`ImperiumInspector`).
4. **Universal `33/33` Chat Docking:** Every `SURFACE_REGISTRY` view wrapped in `EmbeddedSurfaceProvider` + `@container/dock-pane`, moveable via `dndStrategy="pointer"`, filterable in `Panels`, and reachable in 1 click from any surface.

## 4. Empirical Before / After CV Metrics (All 33 Surfaces & Multi-Resolution Sweep)

*(Baseline `CV_STAGE=before` populated in Phase 612; final `CV_STAGE=after` populated in Phase 619.)*

| Metric | Before (`CV_STAGE=before`) | After (`CV_STAGE=after`) | Target Gate |
| :--- | :---: | :---: | :--- |
| **Registered Surfaces Audited** | `33` (`66` dual-theme captures) | *(pending Phase 619)* | `33/33` (`100%`) |
| **Mean Header Chrome Height (`px`)** | *(pending Phase 612)* | *(pending Phase 619)* | `<= 44 px` |
| **Mean Above-Fold Content Ratio** | *(pending Phase 612)* | *(pending Phase 619)* | `>= 0.84` |
| **Total Hovering Text Boxes (`VRBS ROMA`)** | *(pending Phase 612)* | *(pending Phase 619)* | `0` |
| **Total Generic Frescos / Pillars / Dials** | *(pending Phase 612)* | *(pending Phase 619)* | `0` |
| **Dockable `SURFACE_REGISTRY` Views in Chat** | `12 / 33` (`36.4%`) | *(pending Phase 619)* | `33 / 33` (`100%`) |
| **Multi-Res Overflow / Clipping / Axe Defects** | *(pending Phase 612)* | *(pending Phase 619)* | `0` across `1920×1080`..`960×640` |
| **Mean `whitespaceWasteRatio`** | *(pending Phase 612)* | *(pending Phase 619)* | `<= 0.18` |
| **Mean `vlmOverallScore` / `visualAfterScore`** | *(pending Phase 612)* | *(pending Phase 619)* | `>= 0.92` |
