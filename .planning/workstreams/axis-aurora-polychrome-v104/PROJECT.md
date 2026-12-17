# Milestone v10.4: Aurora Hills Diegetic Polychrome Rome & Universal Axis UX Overhaul

**Workstream:** `axis-aurora-polychrome-v104`
**Phases:** `612–619`
**Target:** `crates/vox-gui/ui` + `docs/src/architecture/`

## What This Is

Milestone `v10.4` overhauls all `33` `SURFACE_REGISTRY` surfaces of **Vox Axis** (`vox-gui`) by combining:
1. ***Aurora Hills: Chapter 2* (NovaSoft Interactive, Steam `4285320`) pre-rendered 2.5D scene-node architecture:** wide architectural frames with invisible SVG `<polygon>` hit-masks + recessed `36px` plinth ledgers transitioning smoothly (`180ms`) into shallow-depth-of-field close-up inspection nodes — achieving high visual craft at `<16 ms` frame cost with **zero hovering HTML text boxes**.
2. **Historical Living Polychrome Rome materiality:** authentic painted Roman statuary (mineral vermilion, ochre, Egyptian blue, flesh tones, gilded bronze) over calm, honed sunlit travertine (`arcane`) and nocturnal oil-lamp basalt (`void`/`slate`) — photorealistic, grounded, and non-distracting behind code and telemetry.
3. **Zero generic frescos, fluted columns, or speedometer/rotary dials:** complete elimination of `<RomanSurfaceHeader>` decorative fresco banners (`140px+`), `<RomanFlutedPillar>`, `<RomanMedallion>`, `<RomanBrassGauge>`, and surface-mounted `<RomanRotaryKnob>` dials, consolidated into a **single `40px` (`h-10`) unified `BreadcrumbBar`** with portaled inline KPIs, actions, and 1-click **`Dock in Chat`**.
4. **Universal `33/33` Chat Docking & Real-Estate Optimization:** every `SURFACE_REGISTRY` view dockable, moveable (`dndStrategy="pointer"`), tabbable, and `@container`-responsive inside `ChatSurface.tsx` (`DockWorkspaceShell.tsx`), alongside fluid chat transcript text spread (`max-w-[min(96%,88ch)]`), zero dead whitespace gutters, and 1-click action paths across `1920×1080`, `1440×900`, `1280×800`, and `960×640`.

## Locked Architectural Decisions

- **Single `40px` Top Bar Everywhere:** Merge breadcrumb, sibling tabs, portaled inline numeric KPIs, surface actions, and 1-click `Dock in Chat` into `BreadcrumbBar.tsx` + `AppShell.tsx`.
- **Pre-Rendered Diegetic Scenes (`VRBS ROMA` & `AQVAEDUCTUS`):** Use compressed `.webp` plates + SVG `<polygon>` hit-masks + shallow-DoF close-up inspection frames (`ImperiumInspector`). Zero floating HTML pill callouts over artwork.
- **Keep `RomanRotaryKnob.tsx` on disk (unmounted from surfaces):** Preserve the exported primitive for `ShadcnPrimitives.test.tsx` while removing all surface mounts (`OratioStudioView`, `PopuliDispatchWorkbench`, `WorkbenchPrimitivesPilotCard`) in favor of `<Slider>`.
- **Preserve Theme & Chat Contracts:** Keep all 23 semantic CSS variables (`contracts/gui/theme-contract.v1.json`), keep `ALWAYS_CORE_DOCK_PANEL_IDS = ['transcript', 'executionRail']`, and remove `staleFlow` auto-close guards so `flow` and all 33 surfaces stay dockable.
