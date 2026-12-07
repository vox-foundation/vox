# Requirements: Milestone v10.4 (`axis-aurora-polychrome-v104`)

## Category 1: Adversarial CV Audit & Baseline (`CV-AUDIT`)
- [ ] **CV-AUDIT-01**: `audits.ts` and `cvFlywheel.ts` measure `hoveringTextBoxCount`, `genericFrescoOrDialCount`, `headerChromeHeightPx`, `aboveFoldContentRatio`, `whitespaceWasteRatio`, `crampedTextSpreadCount`, and `hasOneClickChatDock` deterministically in-page.
- [ ] **CV-AUDIT-02**: `vlmVisionFlywheel.ts` removes positive bonuses/directives for generic marble friezes, fluted pillars, and ornamental medallions, and penalizes hovering text boxes, generic frescos/dials, bloated top chrome (`> 52px`), dead whitespace (`> 25%`), and cramped text spread.
- [ ] **CV-AUDIT-03**: `v104-aurora-all-surfaces-flywheel.spec.ts` evaluates all `33` `SURFACE_REGISTRY` surfaces × `2` themes (`arcane`, `void`) at `1440×900`, multi-resolution sweeps (`1920×1080`, `1440×900`, `1280×800`, `960×640`), and universal Chat docking.
- [ ] **CV-AUDIT-04**: Authentic `CV_STAGE=before` baseline captures and JSON metrics are frozen before UI changes and archived under `baseline/before-summary.json`.

## Category 2: `40px` Architectural Top Bar & Chrome Purge (`CHROME`)
- [ ] **CHROME-01**: `BreadcrumbBar.tsx` renders a single `40px` (`h-10`) semantic-token top bar combining domain breadcrumb, sibling tabs, `#surface-topbar-kpis-slot`, `#surface-topbar-actions-slot`, and 1-click `Dock in Chat` (`data-testid="topbar-dock-in-chat"`).
- [ ] **CHROME-02**: `RomanSurfaceHeader.tsx` eliminates all `<RomanFlutedPillar>`, `<RomanBrassGauge>` dial SVGs, `.vox-roman-frieze-banner` textures, and decorative medallions/wax-seals, portaling inline KPI badges and actions into `BreadcrumbBar` while preserving `<HeadingTag className="sr-only">` for accessibility and unit tests.
- [ ] **CHROME-03**: `RomanBrassGauge` in `RomanTooltip.tsx` renders as a dial-free horizontal metric bar (`data-roman-gauge` removed), and `ChatSurface.tsx` (`chat-top-header-bar`) compresses to a single `h-9` non-fresco header row.
- [ ] **CHROME-04**: All surface mounts of `<RomanRotaryKnob>` (`OratioStudioView`, `PopuliDispatchWorkbench`, `WorkbenchPrimitivesPilotCard`, etc.) are replaced with `<Slider>` or compact inline controls while keeping `RomanRotaryKnob.tsx` exported for `ShadcnPrimitives.test.tsx`.

## Category 3: Photorealistic Polychrome Rome Asset Pipeline (`POLYCHROME`)
- [ ] **POLYCHROME-01**: Calm, non-distracting ambient workspace plates (`v104-polychrome-sanctuary-{carrara,slate}.webp`) are generated via `image-generator`, compressed to `.webp`, and visually verified.
- [ ] **POLYCHROME-02**: Photorealistic wide Living Polychrome Rome metropolis plates (`v104-urbs-polychrome-roma-{carrara,slate}.webp`) featuring painted statues (vermilion, ochre, Egyptian blue, gilded bronze) and clear landmark silhouettes are generated and visually verified.
- [ ] **POLYCHROME-03**: *Aurora Hills*-style shallow-DoF close-up inspection frame plates (`v104-closeup-architrave-tablet-{carrara,slate}.webp`) and *Castellum Divisorium* 3-channel sluice plates (`v104-aqueduct-castellum-{carrara,slate}.webp`) are generated and visually verified.
- [ ] **POLYCHROME-04**: `index.css` backdrop rules and `vlmVisionFlywheel.ts` `conceptArtPlateForSurface` resolve cleanly to the new `v104-*` `.webp` assets across all `routedViewKeys` and `chatDockPanelIds` (`themeContract.test.ts` green).

## Category 4: *Aurora Hills* Diegetic Scenes (`DIEGETIC`)
- [ ] **DIEGETIC-01**: `LudusSandbox.tsx` removes all hovering HTML text boxes (`MONUMENT_CALLOUTS` floating pills, `LEGIO-*` text tags, stacked canvas pill bars), achieving `hoveringTextBoxCount === 0`.
- [ ] **DIEGETIC-02**: `LudusSandbox.tsx` renders an accessible SVG `<polygon>` / `<ellipse>` hit-mask layer (`monument-hit-*`) over the photorealistic Polychrome Rome plate with warm architectural rim highlights and a single `36px` recessed bottom plinth bar (`data-diegetic-plinth-ledger="true"`).
- [ ] **DIEGETIC-03**: Clicking any monument transitions (`180ms`) to the shallow-DoF Close-Up Inspection Node (`v104-closeup-architrave-tablet-*`) embedding `ImperiumInspector` blast-radius DAG, `+LoC/-LoC` diffs, and 1-click actions with `← Back to Metropolis` and `Esc` return.
- [ ] **DIEGETIC-04**: `GamifyView.tsx` portals its mode tabs into the `40px` top bar (`92%+` canvas height) and `HarnessRiverPanel.tsx` renders 4 tactile bronze sluice gate controls over `v104-aqueduct-castellum-*` with dial-free inline readouts.

## Category 5: Universal `33/33` Chat Docking (`CHAT-DOCK`)
- [ ] **CHAT-DOCK-01**: `cvSurfaceDiscovery.ts` includes every non-`chat` `SURFACE_REGISTRY` `viewKey` in `OPT_IN_DOCK_PANEL_IDS` (preserving `voxgraph`, `terminal`, `urbs` aliases), yielding `33/33` `isDockableInChat === true`.
- [ ] **CHAT-DOCK-02**: `surfaceComponents.tsx` passes `renderDockableSurface` wrapping `childRenderer(props, vk)` in `EmbeddedSurfaceProvider` + `@container/dock-pane`, and `ChatSurface.tsx` removes both `staleFlow` auto-close blocks so `flow` and all 32 other surfaces remain dockable and moveable via `dndStrategy="pointer"`.
- [ ] **CHAT-DOCK-03**: Clicking `Dock in Chat` (`topbar-dock-in-chat`) from any surface navigates to Chat and opens/focuses that surface inside `DockWorkspaceShell` in 1 click.
- [ ] **CHAT-DOCK-04**: Chat `Panels` popover (`[aria-label="Workspace panels"]`) groups all dockable surfaces by domain with live filter search while preserving `text-brass` checkboxes and `ALWAYS_CORE_DOCK_PANEL_IDS` test invariants.

## Category 6: Operate Domain Real Estate & Text Spread (`UX-OPERATE`)
- [ ] **UX-OPERATE-01**: `ChatTranscript.tsx` widens assistant turns (`max-w-[min(96%,88ch)] w-full`), merges verbosity + consensus/compare bars into a single `30px` strip, and converts per-turn actions into a clean hover/focus-within bar.
- [ ] **UX-OPERATE-02**: `Dashboard.tsx` removes the redundant `MISSION CONTROL` sub-banner and aligns KPIs + `VRBS ROMA` + side-by-side `Active Agents` / `System Alerts` cleanly above the fold (`1440×900`).
- [ ] **UX-OPERATE-03**: `TasksView`, `ConciliumView` (`sub-agents`), `AgentFlow` (`flow`), `MeshView`, and `RunsView` adopt `@container` grids and compact card padding with `0` overflow from `280px` dock width to `1920px`.
- [ ] **UX-OPERATE-04**: `NeedsYouSurface`, `ApprovalsView`, `PoliciesView`, `Mercatus`, and `GsdStudioView` remove duplicate inner headers and dead gutters while flattening primary actions to 1 click.

## Category 7: Develop, Knowledge, Compute & System Domain Sweep (`UX-DOMAIN`)
- [ ] **UX-DOMAIN-01**: `Catalog.tsx` + `CommandCatalogForm.tsx` render compact single-row command items, a multi-column `@container` parameter grid, and an inline `Run` + `Copy CLI` + `Open Console` preview bar.
- [ ] **UX-DOMAIN-02**: `RepositoryView.tsx`, `HarnessHealthView.tsx`, `ExplorerView.tsx`, `SkillsPluginsView.tsx`, `CodeRabbitView.tsx`, `BrowserView.tsx`, and `Console.tsx` eliminate duplicate banners, empty-state vertical bloat, and bottom clipping at `1440×900`.
- [ ] **UX-DOMAIN-03**: `ResearchView.tsx`, `ScientiaSurface.tsx`, `PublicationsView.tsx`, `DiscoverySurface.tsx`, `MemoryView.tsx`, and `VoxGraphStatusPanel.tsx` optimize above-fold density and responsive grid flow.
- [ ] **UX-DOMAIN-04**: `ModelsView.tsx`, `MensTrainingView.tsx` (replacing 6 dials with horizontal progress bars), `PopuliTopologyView.tsx`, `OratioStudioView.tsx`, and `SettingsView.tsx` fit cleanly above the fold with zero clipping or dead gutters.

## Category 8: Multi-Resolution `After` Verification & Reporting (`CV-CLOSURE`)
- [ ] **CV-CLOSURE-01**: TypeScript (`tsc --noEmit`), Vitest theme/discovery/guard/surface suites, and `vox audit code crates/vox-gui/ui` pass with `0` errors.
- [ ] **CV-CLOSURE-02**: `CV_STAGE=after` on `v104-aurora-all-surfaces-flywheel.spec.ts` and all 3 shards of `all-33-pages-cv-audit.spec.ts` pass with `0` hard defects (`hoveringTextBoxCount=0`, `genericFrescoOrDialCount=0`, `outerOverflowPx=0`, `scrollHostOverflowPx=0`, `clippedInteractiveCount=0`, `axeViolations=0`, `dockableSurfaceCount=33`).
- [ ] **CV-CLOSURE-03**: Direct visual inspection (`read_file`) of captured `after` PNGs across primary, close-up, docked, and `960×640` compact states confirms crisp Polychrome Rome craft and clean typography.
- [ ] **CV-CLOSURE-04**: Empirical Before/After delta tables and architectural findings are published in `docs/src/architecture/aurora-hills-diegetic-polychrome-rome-audit-2026.md` (`vox-doc-pipeline --lint-only` exit `0`) and `v10.4-MILESTONE-AUDIT.md`.

## Traceability

| Requirement | Phase | Status |
|---|---|---|
| CV-AUDIT-01..04 | 612 | Pending |
| CHROME-01..04 | 613 | Pending |
| POLYCHROME-01..04 | 614 | Pending |
| DIEGETIC-01..04 | 615 | Pending |
| CHAT-DOCK-01..04 | 616 | Pending |
| UX-OPERATE-01..04 | 617 | Pending |
| UX-DOMAIN-01..04 | 618 | Pending |
| CV-CLOSURE-01..04 | 619 | Pending |
