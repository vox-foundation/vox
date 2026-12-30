---
gsd_state_version: "1.0"
milestone: v13.2
milestone_name: "Skills and MCP that actually run"
status: planning
last_updated: "2026-12-30T10:30:00.000Z"
last_activity: 2026-12-30
progress:
  total_phases: 6
  completed_phases: 0
  total_plans: 0
  completed_plans: 0
  percent: 0
---

# Project State

## Project Reference

See: `.planning/PROJECT.md` (shared; not changed by this workstream)
Workstream: `skills-mcp-reality-v132`

**Core value:** A user can add a skill or an MCP server from anywhere, the model is offered it, uses it under the user's permissions, and Vox can show that it happened.

## Current Position

Phase: 751 of 756 (not started)
Plan: none yet
Status: Roadmap approved, ready to plan Phase 751
Last activity: 2026-12-30. Milestone v13.2 created.

## Decisions

- 2026-12-30, user: milestone approved, including the change that a Rule-of-Two conflict on an external MCP call asks the user instead of refusing (MCP-03).
- 2026-12-30, user: v12.6 code is not ported unless a requirement here needs it.
- 2026-12-30, user: no cross-model second opinion on the plan.

## Blockers and Concerns

- Findings come from reading `main` and trying three local `vox` binaries. The chat and external-server paths have not been run live; Phase 751 exists to do that.
- v13.1 Phases 746-748 edit the same dispatch, catalog and schema files.
- The user must approve the brPrompts repository change (753) and a model and spending limit (756).

## Next Action

`/gsd-plan-phase 751 --ws skills-mcp-reality-v132`
