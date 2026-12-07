# Roadmap: Milestone v10.4 (`axis-aurora-polychrome-v104`)

**Goal:** Eliminate every hovering text box, generic fresco banner, fluted SVG column, and speedometer/rotary dial across Vox Axis; unify chrome into a single `40px` architectural bar; ship *Aurora Hills: Chapter 2*-inspired pre-rendered Polychrome Rome scene nodes (`VRBS ROMA` & `AQVAEDUCTUS`); make all `33/33` `SURFACE_REGISTRY` views dockable and moveable inside Chat; maximize screen real-estate & text spread while minimizing click tax; and prove all gains with Before/After multi-resolution CV verification.

## Phases

- [ ] **Phase 612: Adversarial CV Overhaul & `Before` Baseline** (`CV-AUDIT-01..04`) — Invert `vlmVisionFlywheel.ts` incentives, add real-estate/fresco/dial/hover-box detectors in `audits.ts`, and capture `CV_STAGE=before` baseline across 33 surfaces × themes × resolutions.
- [ ] **Phase 613: Single `40px` Top Bar & Fresco/Dial Purge** (`CHROME-01..04`) — Unify `BreadcrumbBar` (`h-10`) with portaled KPIs, actions, and 1-click `Dock in Chat`; strip all `<RomanSurfaceHeader>` friezes, pillars, medallions, and surface dials/knobs.
- [ ] **Phase 614: Photorealistic Living Polychrome Rome Assets** (`POLYCHROME-01..04`) — Generate and visually verify calm travertine/basalt workspace plates, painted-statue Polychrome Rome metropolis plates, shallow-DoF close-up frames, and *Castellum Divisorium* sluice plates via `image-generator`.
- [ ] **Phase 615: *Aurora Hills* Diegetic Scenes (`VRBS ROMA` & `AQVAEDUCTUS`)** (`DIEGETIC-01..04`) — Replace floating HTML pills with SVG polygon hit-masks, recessed `36px` bottom plinth ledger, smooth `180ms` close-up inspection node, and bronze aqueduct sluices.
- [ ] **Phase 616: Universal `33/33` Chat Docking & Moveable Layout** (`CHAT-DOCK-01..04`) — Enroll all `33` surfaces in `cvSurfaceDiscovery.ts` & `ChatSurface.tsx` (`renderDockableSurface`, `@container/dock-pane`, searchable domain `Panels` menu, `Dock in Chat` 1-click transition).
- [ ] **Phase 617: Operate Domain & Chat Text-Spread Optimization** (`UX-OPERATE-01..04`) — Widen chat transcript prose spread, merge transcript toolbars, rebalance `Dashboard` above the fold, and optimize all 12 Operate views.
- [ ] **Phase 618: Develop, Knowledge, Compute & System Domain Sweep** (`UX-DOMAIN-01..04`) — Compress `Catalog`/`CommandCatalogForm`, `RepositoryView`, `ModelsView`, `MensTrainingView`, and remaining 21 views across `280px–1920px`.
- [ ] **Phase 619: Multi-Resolution `After` CV Flywheel & Delta Closure** (`CV-CLOSURE-01..04`) — Run full static, unit, `vox audit code`, and `CV_STAGE=after` Playwright sweeps, visually inspect PNGs, and publish Before/After empirical delta report.

## Dependencies

```
612 (CV Audit + Before) ──> 613 (40px Chrome Purge) ──┐
                                                       ├──> 615 (Diegetic Scenes) ──┐
                        614 (Polychrome Assets) ───────┘                            ├──> 617 (Operate) ──> 618 (Domains II-V) ──> 619 (After CV + Report)
                                                       616 (33/33 Chat Docking) ───┘
```
