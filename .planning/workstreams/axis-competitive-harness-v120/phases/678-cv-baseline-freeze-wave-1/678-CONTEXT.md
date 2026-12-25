# Phase 678: CV Baseline Freeze (Wave −1) - Context

**Gathered:** 2026-12-21
**Status:** Ready for planning
**Mode:** Infrastructure (autonomous smart-discuss skip)

<domain>
## Phase Boundary

Capture an honest before-state for harness-critical Axis surfaces so later v12.0 claims are measurable. Deliver Wave −1 baseline tooling (`before` writes report; `after` refuses without baseline) and freeze `report.json` for the allowlisted harness surfaces. No product UX changes in this phase.

</domain>

<decisions>
## Implementation Decisions

### Claude's Discretion
- All implementation choices at Claude's discretion — pure infrastructure phase.
- Commit baseline JSON under `contracts/reports/axis-overhaul/` (root `/artifacts/` and `ui/artifacts/` are gitignored).
- Local PNG/work dirs may live under `crates/vox-gui/ui/artifacts/axis-overhaul/` (ignored).
- Harness-critical surface set locked to: chat, tasks, sub-agents, flow, runs, needs-you, harness (redirect/health), status chrome (sidebar/bottom bar).
- Static code metrics (button counts, dead handlers, jargon hits) always included; Playwright pixel capture optional when browser/app available.

</decisions>

<code_context>
## Existing Code Insights

### Reusable Assets
- `e2e/review/cv-flywheel.spec.ts` + `src/lib/cvFlywheel.ts`
- `docs/plans/vox-axis-ui-overhaul/01-*.md` Wave −1 contract
- Surface folders under `crates/vox-gui/ui/src/components/surfaces/*`

### Established Patterns
- CV_STAGE=before|after; reports under ui/artifacts/cv-flywheel
- contracts/reports/*.json for committed evidence

### Integration Points
- package.json script `review:cv-flywheel`
- evidence allowlist for png under ui/artifacts

</code_context>

<specifics>
## Specific Ideas

- CV-01: baseline report for harness-critical surfaces
- After-mode exit 2 without baseline
- No PNG force-commit

</specifics>

<deferred>
## Deferred Ideas

None — infrastructure phase.

</deferred>
