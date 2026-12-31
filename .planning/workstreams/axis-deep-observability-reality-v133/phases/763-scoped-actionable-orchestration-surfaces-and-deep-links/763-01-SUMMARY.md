---
phase: 763-scoped-actionable-orchestration-surfaces-and-deep-links
milestone: v13.3
stream: axis-deep-observability-reality-v133
plan: 763-01
status: partial
completed_reqs: [ORCH-SURF-01, ORCH-SURF-02]
pending_reqs: [ORCH-SURF-03, ORCH-SURF-04, ORCH-SURF-05, ORCH-SURF-06]
---

# Phase 763 Plan 01 Summary

- **`ApprovalsView.tsx`:** Replaced global `vox.approvals.permission_mode` `localStorage` bleed with per-project `gui.approvals.permission_mode.<project_id>` persisted via `vox_gui_preference_set` / `vox_gui_preference_get` (and project-keyed `localStorage` fallback), reloading automatically on project-tab switch.
- **`ActivitySurface.tsx`:** Added expandable `Details` toggle (`data-testid="activity-row-detail-toggle"`) rendering pretty-printed `detail_json` (`data-testid="activity-row-detail-json"`).
- **Verified:** `typecheck` exit `0`, `ApprovalsView.test.tsx` `6/6`, `ActivitySurface.test.tsx` `4/4`, `ActivitySurface.container.test.tsx` `2/2`.
