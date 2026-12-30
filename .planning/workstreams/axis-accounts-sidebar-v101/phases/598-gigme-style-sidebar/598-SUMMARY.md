# Phase 598: external-booking-app-Style Sidebar — Summary

**Completed:** 2026-12-06
**Requirements:** SIDE-01, SIDE-02, SIDE-03, SIDE-04, SIDE-05, E2E-01

## What Changed

- **Semantic Nav Theme Tokens (`SIDE-05`):** Added `color.nav` tokens (`bg`, `active`, `hover`, `text`, `text-dim`, `border`, `border-strong`, `accent`) to `tokens/semantic.json`, `semantic.slate.json`, `semantic.travertine.json`, and `semantic.contrast.json`, rebuilt generated CSS/TS tokens (`pnpm tokens:build`), scoped `.vox-sidebar-shell, .vox-sidebar-flyout` in `src/index.css` so nested components inherit theme tokens, removed `aside` from the legacy dark `!important` override, replaced the hardcoded gold ring in `BackendStatusPill.tsx`, and added AA contrast tests for all 4 themes in `src/styles/__tests__/contrast.test.ts`.
- **Persistence Contract & Mode Normalization (`SIDE-04`):** Updated `contracts/gui/shell-persistence.v1.yaml` (`vox_sidebar_mode` enum `[rail, full]`, default `full`), created `crates/vox-gui/ui/src/lib/sidebarMode.ts` (`normalizeSidebarMode`, `sidebarWidthForMode`, constants `56`/`220`/`138`), and updated `App.tsx` and `AppShell.tsx` to normalize legacy `'hidden'` → `'rail'` and `'default'|'wide'` → `'full'`, align `Mod+B` to `rail ↔ full`, and remove the `pl-32` offset.
- **external-booking-app-Style Sidebar & Drag Separator (`SIDE-01`, `SIDE-02`, `SIDE-03`, `SIDE-05`):** Rewrote `crates/vox-gui/ui/src/components/layout/Sidebar.tsx`:
  - Removed `'hidden'` mode, the 3-button header, X hide button, floating restore pill, `<Glass>` wrapper, Carrara stone JPEGs, and all hardcoded hex colors (`0` hex matches).
  - Implemented external-booking-app header toggle (`AxisMark` expands `rail` → `full`, `ChevronLeft` collapses `full` → `rail`), flat token-based nav rows with left accent indicator, portaled rail flyouts, and pinned `data-testid="sidebar-account-row"` footer slot with `Vox Axis · v...` brand text (fixing the pre-existing `Sidebar.branding.test.tsx` failure).
  - Added full-height 6px right-edge drag separator (`data-testid="sidebar-resize-handle"`, `role="separator"`, ARIA min/max/now, pointer capture + window listeners + `lostpointercapture`, rAF CSS var `--sidebar-width`) snapping between `56px` and `220px` at `138px`, with double-click and keyboard (`ArrowLeft`/`Home`/`ArrowRight`/`End`/`Enter`/`Space`) support.
- **Tests (`E2E-01`):** Updated `Sidebar.test.tsx`, `Sidebar.branding.test.tsx`, `Sidebar.landmarks.test.tsx`, `AppShell.narrow.test.tsx`, `AppShell.test.tsx`, `e2e/review/cv-flywheel.spec.ts`, and `e2e/lib/tauriMockShared.ts`; added `e2e/sidebar-external-booking-app.spec.ts`.
