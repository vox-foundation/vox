# Phase 749: "Everything Visible & Editable" Chat/Tab UX & VUV Guard Compliance - Context

**Gathered:** 2026-12-29
**Status:** Ready for planning
**Mode:** Smart Discuss recommended defaults (autonomous mode)

<domain>
## Phase Boundary

Enable full Project Tab CRUD (`+ New Project`, `display_name` rename preserving `slug`, priority tier `<VoxSelect>`, archive/unarchive), compact `ProjectRepoPopover` (`1..N` repo bindings CRUD, active target repo switcher, `scoped_instructions` & `pinned_kb_shards` inline editors), inline-editable session title/pins/compaction/posture/plan/task controls, live `compaction_audit` and `posture_audit` receipts replacing fake verification telemetry in `ChatExecutionRail`, and full Vitest UI/theme/budget guard compliance.
</domain>

<decisions>
## Implementation Decisions

### Repo Switcher & Capsule Editor Placement (Grey Area 2 Q2)
- Render a compact active-repo pill in the Chat top bar plus a sibling menu button **outside** `<button role="tab">` on the active tab opening `ProjectRepoPopover`, keeping `headerChromeHeightPx <= 56` and `composerToolbarRowCount === 1`.

### Honest Audit & Guard Hygiene
- Persist and display `compaction_audit` and `posture_audit` on assistant turns and `ChatExecutionRail`.
- Replace hardcoded `"All checks passing"` / `".vox Hooks: 3 active"` / `"Oracle: Ready"` / `"100% pass rate"` strings and static SVG curve in `ChatExecutionRail.tsx:1084-1127` with honest live state.
- Avoid `duplicateControlGroupCount` between `kb-context-inspector-toggle` and `execution-rail-context-pins`.
- Enforce `>= 11px` fonts, `arcane` + `slate`/`void` CSS tokens, `<VoxSelect>`/`<Slider>`, zero emojis/dingbats, zero retired copy (`Clutch`, `Loquela`, `Secretary`, `grounding`), and `<= 480` non-blank LOC per `src/transport/*.ts` file.
</decisions>

<code_context>
## Existing Code Insights

- `crates/vox-gui/ui/src/components/project-tabs/ProjectTabsBar.tsx:125-128` disables `+ New Project` because `AppShell.tsx:185` omits `onNewProject`.
- `crates/vox-gui/ui/src/transport/projectTabsRpc.ts` is already near the 480-LOC guard limit (`noPaperFallbackGuard.test.ts`); extract mutation helpers into a sibling transport file if needed.
</code_context>

<specifics>
## Specific Ideas

Never hand-edit `src/generated/vuv/*.tsx`. Keep sibling interactive controls outside `<button role="tab">` for WCAG 2.5.3 / Axe compliance.
</specifics>

<deferred>
## Deferred Ideas

None — scoped strictly to `VIS-01..05`.
</deferred>
