---
phase: 705-project-command-center-gui-and-chaos-gate
plan: "02"
status: implemented_with_sibling_blockers
completed: 2026-12-25
---

# 705-02 Summary — Shell Integration & Playwright E2E Spec

## Completed
- [RepositoryProbeGrid.tsx](file:///Users/brbrainerd/dev/vox/crates/vox-gui/ui/src/components/surfaces/Repository/RepositoryProbeGrid.tsx) — Extracted probe-lane buttons, `.vox` script runner, and terminal output well from `RepositoryView.tsx`.
- [RepositoryView.tsx](file:///Users/brbrainerd/dev/vox/crates/vox-gui/ui/src/components/surfaces/Repository/RepositoryView.tsx) — Now **261 lines** (down from 459); embeds `<ProjectCommandCenterPanel activeProjectId={activeProjectId} pushToast={pushToast} />` fed by `useProjectTabs()`.
- [AppShell.tsx](file:///Users/brbrainerd/dev/vox/crates/vox-gui/ui/src/components/layout/AppShell.tsx) — Wraps inner tree in `<ProjectTabProvider>` and renders `{projectTabsBar ?? <ProjectTabsBar />}` above `<BreadcrumbBar />`.
- [project-tabs-command-center.spec.ts](file:///Users/brbrainerd/dev/vox/crates/vox-gui/ui/e2e/project-tabs-command-center.spec.ts) — Playwright E2E spec covering `1280x800` & `960x640` overflow checks, tab switching, Change-ID visibility, and confirm-gated `vox_jj_op_restore`.

## Verification
- `AppShell.test.tsx` — 4/4 passed
- `AppShell.narrow.test.tsx` — 2/2 passed
- `surfaceRegistryEscape.test.ts` — 4/4 passed
- `zeroEmojiAndDingbat.test.ts` — 2/2 passed
- `RepositoryView.test.tsx` — 1/7 passed; 6 failed on pre-existing bug in unrelated dirty sibling file `src/components/ui/RomanSurfaceHeader.tsx:119` (`ReferenceError: subtitle is not defined`, line 62 destructures `subtitle: _subtitle`).
- `playwright test e2e/project-tabs-command-center.spec.ts` — blocked at app boot by pre-existing bug in unrelated dirty sibling file `src/components/layout/FreePoolRiskStrip.tsx:12` (`SyntaxError: The requested module '/src/transport.ts' does not provide an export named 'explainRouting'`).

Neither sibling file was modified. Re-run `RepositoryView.test.tsx` and `project-tabs-command-center.spec.ts` once those two sibling edits land.
