# Phase 598: external-booking-app-Style Sidebar - Context

**Gathered:** 2026-12-06
**Status:** Ready for planning

<domain>
## Phase Boundary

User has a external-booking-app-style sidebar that snaps between a 56px icon rail and ~220px full width, is never fully hidden, follows the theme, and remembers its state. Covers SIDE-01, SIDE-02, SIDE-03, SIDE-04, SIDE-05, E2E-01.

</domain>

<decisions>
## Implementation Decisions

### Palette & tokens
- external-booking-app-inspired dark `--color-nav-*` semantic tokens across all 4 themes (`arcane`, `slate`/`void`, `travertine`/`glacier`, `high-contrast`), zero hardcoded hex or Carrara JPEG backgrounds in `Sidebar.tsx`.

### Drag bar
- Right-edge 6px drag separator (`role="separator"`, ARIA values, keyboard `ArrowLeft`/`ArrowRight`/`Home`/`End`/`Enter`/`Space`, pointer capture + `lostpointercapture`, rAF CSS var `--sidebar-width`), snapping to `56px` (`rail`) or `220px` (`full`) at `138px` midpoint; double-click toggles.

### Header & toggle
- Single external-booking-app-style toggle button (logo expands `rail` → `full`; single `ChevronLeft` collapses `full` → `rail`); `Mod+B` toggles `rail` ↔ `full`; `hidden` mode, X button, floating restore pill, and `pl-32` offset removed.

### Persistence & footer
- Persistence key `vox_sidebar_mode` updated to `'rail' | 'full'` (default `'full'`) in `contracts/gui/shell-persistence.v1.yaml`; legacy `'hidden'` → `'rail'`, `'default' | 'wide'` → `'full'` migrated on read.
- Pinned footer retains `data-testid="sidebar-account-row"` slot (for Phase 600), `sidebar-orch-freshness-dot`, and `Vox Axis · v...` brand text.

### Git discipline
- Path-scoped commits only (shared dirty tree on `feat/v9.9-all-spokes-all-sizes`).

</decisions>

<code_context>
## Existing Code Insights

### Reusable Assets
- `crates/vox-gui/ui/tokens/semantic*.json` and `style-dictionary.config.mjs` generate all 4 theme CSS/TS files via `pnpm tokens:build`.
- `crates/vox-gui/ui/src/lib/shellPersistence.ts` and `useLocalStorage.ts` handle persisted shell chrome keys.

### Established Patterns
- `AppShell.tsx` passes `sidebarMode` down to `Sidebar.tsx` and handles narrow viewports (`<960px`) without overwriting stored preference.
- `App.tsx` manages `toggle-sidebar` (`Mod+B`) via `useKeybinds`.

### Integration Points
- `crates/vox-gui/ui/src/components/layout/Sidebar.tsx`, `AppShell.tsx`, `App.tsx`, `BackendStatusPill.tsx`, `index.css`, and `contracts/gui/shell-persistence.v1.yaml`.

</code_context>

<specifics>
## Specific Ideas

- Reference implementation: `~/dev/external-booking-app/app/components/AppNav.tsx` for clean flat nav styling, logo expand / chevron collapse, and pinned bottom account row.

</specifics>

<deferred>
## Deferred Ideas

- Account menu interactions and real identity wiring (Phase 600).

</deferred>
