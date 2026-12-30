# Phase 598: external-booking-app-Style Sidebar — Execution Plan

**Requirements:** SIDE-01, SIDE-02, SIDE-03, SIDE-04, SIDE-05, E2E-01

## Tasks
1. **Semantic `--color-nav-*` Theme Tokens & Contrast Guards (SIDE-05):** Add `color.nav` tokens across `semantic.json`, `semantic.slate.json`, `semantic.travertine.json`, `semantic.contrast.json`; run `pnpm tokens:build`; scope `.vox-sidebar-shell, .vox-sidebar-flyout` in `index.css`; add AA contrast tests in `contrast.test.ts`; remove hardcoded hex from `BackendStatusPill.tsx`.
2. **Persistence Contract & Mode Normalization (SIDE-04):** Update `contracts/gui/shell-persistence.v1.yaml` for `[rail, full]`, create `src/lib/sidebarMode.ts` (`normalizeSidebarMode`, constants), wire migration and `Mod+B` in `App.tsx` and `AppShell.tsx`.
3. **Rewrite `Sidebar.tsx` on external-booking-app Pattern (SIDE-01, SIDE-02, SIDE-03, SIDE-05):** Remove `hidden` mode, 3-button header, `<Glass>`/stone JPEGs, and all hardcoded hex. Add single external-booking-app toggle, clean flat token styling, pinned `sidebar-account-row` slot, and right-edge 6px pointer-capture/keyboard/ARIA drag separator snapping `56px ↔ 220px` at `138px`.
4. **Tests & Playwright Coverage (E2E-01):** Update `Sidebar.test.tsx`, `Sidebar.branding.test.tsx`, `Sidebar.landmarks.test.tsx`, `AppShell.narrow.test.tsx`, `AppShell.test.tsx`, `cv-flywheel.spec.ts`; add `e2e/sidebar-external-booking-app.spec.ts`.
5. **Verification & Path-Scoped Commit:** Verify `tokens:build`, `typecheck`, zero hex in `Sidebar.tsx`, Vitest suite, Playwright `sidebar-external-booking-app.spec.ts`, contract diff size, write `598-SUMMARY.md` & `598-VERIFICATION.md`, update `ROADMAP.md` & `STATE.md`, and commit Phase 598 paths only.
