---
gsd_state_version: "1.0"
milestone: v13.2
current_phase: 751
current_phase_name: Proof harness, shipping and skill audit
status: planning
last_updated: "2026-12-30T11:33:51.457Z"
last_activity: 2026-12-30
state_head: 0f8c4dc056da0dabab4b9654275c162b855612bd
progress:
  total_phases: 6
  completed_phases: 0
  total_plans: 8
  completed_plans: 0
  percent: 0
milestone_name: Skills and MCP that actually run
---

# Project State

## Project Reference

See: `.planning/PROJECT.md` (shared; not changed by this workstream)
Workstream: `skills-mcp-reality-v132`

**Core value:** A user can add a skill or an MCP server from anywhere, the model is offered it, uses it under the user's permissions, and Vox can show that it happened.

## Current Position

Phase: 751 (Proof harness, shipping and skill audit) — READY TO EXECUTE
Plan: 0 of 8 done
Status: Phase 751 planned and checked, ready to execute. Open for the user: D-09 (skill keep, fix or drop)
Last activity: 2026-12-30. Phase 751 planned (8 plans).

## Decisions

- 2026-12-30, user: milestone approved, including the change that a Rule-of-Two conflict on an external MCP call asks the user instead of refusing (MCP-03).
- 2026-12-30, user: v12.6 code is not ported unless a requirement here needs it.
- 2026-12-30, user: no cross-model second opinion on the milestone. Replaced the same day for Phase 751: Codex reviews the plans, and doubt-driven review continues through execution.
- 2026-12-30, user: releases include `vox-orchestrator-d` (D-03; plans 751-05 and 751-07).

## Blockers and Concerns

- Findings come from reading `main` and trying three local `vox` binaries. The chat and external-server paths have not been run live; Phase 751 exists to do that.
- v13.1 Phases 746-748 edit the same dispatch, catalog and schema files.
- The user must approve the brPrompts repository change (753) and a model and spending limit (756).

## Next Action

`/gsd-plan-phase 751 --ws skills-mcp-reality-v132`
