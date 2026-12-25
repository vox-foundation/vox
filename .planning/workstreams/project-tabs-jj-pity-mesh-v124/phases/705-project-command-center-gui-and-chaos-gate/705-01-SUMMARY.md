---
phase: 705-project-command-center-gui-and-chaos-gate
plan: "01"
status: complete
completed: 2026-12-25
---

# 705-01 Summary — Project-Tabs Command Center Components & RPC Layer

## Built
- [projectTabsRpc.ts](file:///Users/brbrainerd/dev/vox/crates/vox-gui/ui/src/transport/projectTabsRpc.ts) — Typed `voxTransport.invokeMcpTool` client (`listProjectCapsules`, `upsertProjectCapsule`, `fetchJjWorkspaceStatus`, `restoreJjCheckpoint`, `fetchPitySchedulerStatus`) with honest `preview_reason` read-only browser fallback (zero raw `invoke`/`listen`).
- [ProjectTabContext.tsx](file:///Users/brbrainerd/dev/vox/crates/vox-gui/ui/src/components/project-tabs/ProjectTabContext.tsx) — Single owner for `activeProjectId` (`ProjectTabProvider` + `useProjectTabs()`).
- [WhatWhyTooltip.tsx](file:///Users/brbrainerd/dev/vox/crates/vox-gui/ui/src/components/project-tabs/WhatWhyTooltip.tsx) — Accessible progressive-disclosure What & Why tooltip (vector `Info` icon, zero raw emojis/dingbats).
- [ProjectTabsBar.tsx](file:///Users/brbrainerd/dev/vox/crates/vox-gui/ui/src/components/project-tabs/ProjectTabsBar.tsx) — One-Tab-Per-Project tab strip with repo count, priority tier pill, conflict dot, and `+ New Project` trigger.
- [JjChangeGraphPanel.tsx](file:///Users/brbrainerd/dev/vox/crates/vox-gui/ui/src/components/project-tabs/JjChangeGraphPanel.tsx) — Per-repo `jj` Change-ID revision graph with protected Bookmark Firewall badges and clickable conflict-side inspection.
- [WorkspaceMatrixCard.tsx](file:///Users/brbrainerd/dev/vox/crates/vox-gui/ui/src/components/project-tabs/WorkspaceMatrixCard.tsx) — Managed workspace slot matrix with freshness badge, ephemeral port, build target slot, and confirm-gated 1-click `op restore`.
- [PitySchedulerTelemetryStrip.tsx](file:///Users/brbrainerd/dev/vox/crates/vox-gui/ui/src/components/project-tabs/PitySchedulerTelemetryStrip.tsx) — Live queue position, monotonic wait/pity aging bar, `T_ceiling` countdown, VRAM residency, and dispatch target badge.
- [ProjectCommandCenterPanel.tsx](file:///Users/brbrainerd/dev/vox/crates/vox-gui/ui/src/components/project-tabs/ProjectCommandCenterPanel.tsx) — Calm 4-zone bento composition tying all panels together with honest preview banner and `Toast` notifications.
- [ProjectCommandCenter.test.tsx](file:///Users/brbrainerd/dev/vox/crates/vox-gui/ui/src/components/project-tabs/ProjectCommandCenter.test.tsx) — Tab switching, confirm-gated `op restore`, What & Why tooltip triggers, and WCAG 2.5.3 label containment tests.

## Verification
- `vitest run src/guards/transportIpcGuard.test.ts` — 2/2 passed
- `vitest run src/guards/zeroEmojiAndDingbat.test.ts` — 2/2 passed
- `vitest run src/components/project-tabs/ProjectCommandCenter.test.tsx` — 3/3 passed (re-run after Toast fix below)
- `tsc --noEmit`: 0 errors in `project-tabs/` or `projectTabsRpc.ts` after fixing `Toast` fields (`tone`, `cause`); 17 pre-existing errors remain in unrelated sibling dirty files (`CommandCatalogForm.tsx`, `FreePoolRiskStrip.tsx`, `ApprovalsView.tsx`, `TaskCockpit.tsx`, `GsdStudioView.tsx`, `HarnessRiver.tsx`, `HarnessHealthView.tsx`, `ModelsView.tsx`, `PoliciesView.tsx`, `SkillsPluginsView.tsx`, `ParallelBatchConfirm.tsx`, `RomanSurfaceHeader.tsx`).
